"""Whole-workspace CRPG Atlas graph extractor (Phase 1a, T220).

Python standard library only. Run with `python -I`:

    python -I tools/crpg-atlas/analyzer/atlas_index.py --repo <repo root> \
        [--out <repo>/.atlas/graph.json] \
        [--target-dir <repo>/target/atlas] \
        [--indexed-at 2026-12-26T00:00:00Z]

Everything written outside the repository checkout is limited to:
  - `--out` (default <repo>/.atlas/graph.json), written atomically after
    schema validation;
  - raw tool output under <repo>/.atlas/raw/;
  - cargo / rust-analyzer build output under `--target-dir` (default
    <repo>/target/atlas).

The repository is never modified. Source, docs and agent configuration are
read-only inputs. The analyzer itself is an adapted copy of the Phase 0 spike
(`tools/crpg-atlas/spike/`), which is left untouched as the Phase 0 record.

Coverage (Phase 1a): every `cargo metadata` workspace member and its lib and
bin targets; crate/package nodes and depends_on edges with dependency kinds;
module/file nodes and contains edges from cargo-modules (normal and
--cfg-test); public top-level symbols from rust-analyzer documentSymbol;
module-level imports from cargo-arc candidates arbitrated by rust-analyzer
definition; integration test nodes and tested_by edges via rust-analyzer
references; document/adr/task nodes and documented_by/decided_by edges from
the Markdown link scan; cargo feature nodes. There are no `references` edges
in this task (Phase 3) and no AI-generated text anywhere.
"""
import argparse
import glob
import hashlib
import importlib.util
import json
import os
import posixpath
import re
import subprocess
import sys
import tempfile
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from lsp_client import RustAnalyzer, path_to_uri, uri_to_path  # noqa: E402
import validate_graph  # noqa: E402

SCHEMA_VERSION = "crpg-atlas-graph/0.2"
ANALYZER_NAME = "crpg-atlas-analyzer"
ANALYZER_VERSION = "1.0.0"
SYMBOL_KINDS = {23: "struct", 10: "enum", 11: "trait", 12: "fn", 14: "const",
                26: "type_alias", 13: "static"}
ANSI = re.compile(r"\x1b\[[0-9;]*m")
LINK_RE = re.compile(r"\[[^\]]*\]\(([^)\s]+)\)")
MAX_TESTS_PER_SYMBOL = 8
# Cargo features enabled for cargo-modules on a crate, as measured in the
# Phase 0 spike: crpg-godot's `engine` feature gates `mod shell;` and shell.rs.
FEATURES_BY_CRATE = {"crpg-godot": ["engine"]}


# --------------------------------------------------------------------------
# pure helpers (unit-tested on small fixtures)
# --------------------------------------------------------------------------
def run(cmd, cwd, env_extra=None, timeout=900):
    env = dict(os.environ)
    env.update(env_extra or {})
    p = subprocess.run(cmd, cwd=str(cwd), env=env, capture_output=True, timeout=timeout)
    if p.returncode != 0:
        raise RuntimeError(f"{' '.join(cmd)} failed ({p.returncode}): "
                           f"{p.stderr.decode('utf-8', 'replace')[:400]}")
    return p.stdout.decode("utf-8", "replace")


def sha256_lf(path):
    data = Path(path).read_bytes().replace(b"\r\n", b"\n")
    return hashlib.sha256(data).hexdigest()


def read_lines(path):
    return Path(path).read_text(encoding="utf-8").replace("\r\n", "\n").split("\n")


def rel_posix(path, repo):
    return Path(path).resolve().relative_to(repo).as_posix()


def tool(name, version, method=None):
    t = {"name": name, "version": version}
    if method:
        t["method"] = method
    return t


def span(path, a, b=None):
    return {"path": path, "start_line": a, "end_line": b or a}


def parse_module_tree(output):
    """Parse `cargo modules structure --no-fns --no-types --no-traits` text."""
    mods, stack = [], []
    for line in ANSI.sub("", output).splitlines():
        if line.startswith("crate "):
            continue
        m = re.match(r"^((?:[│ ]   )*)(?:├── |└── )mod (\w+): (\S+)\s*(#\[.*\])?\s*$", line)
        if not m:
            continue
        depth = len(m.group(1)) // 4
        stack = stack[:depth] + [m.group(2)]
        mods.append({"path": list(stack), "vis": m.group(3), "cfg": m.group(4)})
    return mods


def local_link_target(source_rel, href):
    """Resolve a Markdown link href to a repo-relative POSIX path, or None.

    Anchors (#...) and URL schemes (https:, mailto:, ...) are not local file
    links. `#fragment` is stripped before resolution.
    """
    href = href.split("#")[0]
    if not href or re.match(r"^[a-z]+:", href):
        return None
    source_rel = source_rel.replace("\\", "/")
    base = posixpath.dirname(source_rel)
    return posixpath.normpath(posixpath.join(base, href))


def scan_markdown_links(repo, relpath):
    """Return local Markdown links in one file: line, href, target, exists."""
    repo = Path(repo)
    out = []
    for ln, text in enumerate(read_lines(repo / relpath), 1):
        for m in LINK_RE.finditer(text):
            href = m.group(1)
            target = local_link_target(relpath, href)
            if target is None:
                continue
            escapes = target == ".." or target.startswith("../") or target.startswith("/")
            exists = (not escapes) and (repo / target).exists()
            out.append({"line": ln, "href": href, "target": target, "exists": exists})
    return out


class Graph:
    def __init__(self):
        self.nodes = {}
        self.edges = {}
        self.unmapped_reference_sites = 0
        self.broken_doc_links = 0

    def node(self, **n):
        if n["id"] in self.nodes:
            return self.nodes[n["id"]]
        self.nodes[n["id"]] = n
        return n

    def edge(self, kind, frm, to, evidence, extractor, sources=None, no_source_reason=None,
             attrs=None, unresolved=None, id_suffix=""):
        eid = f"{kind}:{frm}>{to if to else 'unresolved'}{id_suffix}"
        if eid in self.edges:
            e = self.edges[eid]
            if sources:
                if "no_source_reason" in e:
                    del e["no_source_reason"]  # an explicit source beats "none exists"
                    e["evidence_class"] = evidence
                known = {(s["path"], s["start_line"], s["end_line"]) for s in e.get("sources", [])}
                for s in sources:
                    if (s["path"], s["start_line"], s["end_line"]) not in known:
                        e.setdefault("sources", []).append(s)
            if attrs:
                e.setdefault("attrs", {}).update(attrs)
            return e
        e = {"id": eid, "kind": kind, "from": frm, "to": to, "direction": "from_to",
             "evidence_class": evidence}
        if sources:
            e["sources"] = list(sources)
        else:
            e["no_source_reason"] = no_source_reason or "no reason recorded"
        e["extractor"] = extractor
        e["graph_revision"] = ""
        if unresolved:
            e["unresolved"] = unresolved
        if attrs:
            e["attrs"] = attrs
        self.edges[eid] = e
        return e


# --------------------------------------------------------------------------
# extraction
# --------------------------------------------------------------------------
class Atlas:
    def __init__(self, repo, target_dir, raw_dir):
        self.repo = Path(repo).resolve()
        self.target_dir = str(Path(target_dir).resolve())
        self.raw = Path(raw_dir).resolve()
        self.raw.mkdir(parents=True, exist_ok=True)
        self.g = Graph()
        self.env = {"CARGO_TARGET_DIR": self.target_dir, "CARGO_BUILD_JOBS": "6"}
        self.versions = {}
        self.file_cache = {}
        self.files_parsed = set()
        self.ra = None
        self.opened = set()
        self.docsym_cache = {}
        self.checks = []
        self.known_gaps = []
        self.crate_modules = {}
        self.module_decl_index = {}
        self.crate_cfg = {}
        self.working_tree = {"dirty": False, "changed_tracked_files": 0}
        self.crate_dirs = {}
        self.member_names = set()
        self.host = ""

    # ---- tool versions ---------------------------------------------------
    def collect_versions(self):
        v = self.versions
        v["cargo"] = run(["cargo", "--version"], self.repo).strip().split(" ", 1)[1]
        rv = run(["rustc", "-vV"], self.repo)
        v["rustc"] = re.search(r"release: (\S+)", rv).group(1)
        self.host = re.search(r"host: (\S+)", rv).group(1)
        v["rust-analyzer"] = run(["rust-analyzer", "--version"], self.repo).strip().split(" ", 1)[1]
        v["cargo-modules"] = run(["cargo", "modules", "--version"], self.repo).strip().split(" ")[-1]
        v["cargo-arc"] = run(["cargo", "arc", "--version"], self.repo).strip().split(" ")[-1]
        v["python"] = sys.version.split()[0]

    def t(self, name, method=None):
        if name == "atlas-analyzer":
            return tool(ANALYZER_NAME, ANALYZER_VERSION, method)
        key = {"cargo-metadata": "cargo", "cargo": "cargo"}.get(name, name)
        return tool(name if name != "cargo-metadata" else "cargo metadata",
                    self.versions[key], method)

    # ---- file access -----------------------------------------------------
    def lines(self, relpath):
        relpath = relpath.replace("\\", "/")
        if relpath not in self.file_cache:
            self.file_cache[relpath] = read_lines(self.repo / relpath)
            self.files_parsed.add(relpath)
        return self.file_cache[relpath]

    # ---- cargo metadata --------------------------------------------------
    def load_metadata(self):
        out = run(["cargo", "metadata", "--format-version", "1", "--locked"], self.repo, self.env)
        (self.raw / "metadata.json").write_text(out, encoding="utf-8")
        self.md = json.loads(out)
        self.pkgs = {p["id"]: p for p in self.md["packages"]}
        self.members = sorted((self.pkgs[i] for i in self.md["workspace_members"]),
                              key=lambda p: p["name"])
        self.member_names = {p["name"] for p in self.members}
        self.resolve = {n["id"]: n for n in self.md["resolve"]["nodes"]}
        for p in self.members:
            mp = Path(p["manifest_path"]).resolve()
            self.crate_dirs[p["name"]] = mp.parent.relative_to(self.repo).as_posix()
        self._dir_prefixes = sorted(((d + "/", n) for n, d in self.crate_dirs.items()),
                                    key=lambda x: (-len(x[0]), x[0]))

    def crate_dir(self, name):
        return self.crate_dirs[name]

    def crate_id(self, name):
        return f"crate:{self.crate_dir(name)}/Cargo.toml#{name}"

    def crate_targets(self, name):
        """[(kind, target_name, root_rel)] for the crate's lib and bin targets."""
        p = next(p for p in self.members if p["name"] == name)
        out = []
        for t in p["targets"]:
            kinds = t["kind"]
            root = rel_posix(t["src_path"], self.repo)
            if "lib" in kinds or any(k in kinds for k in ("cdylib", "rlib", "dylib", "proc-macro", "staticlib")):
                out.append(("lib", t["name"], root))
            elif "bin" in kinds:
                out.append(("bin", t["name"], root))
        out.sort(key=lambda x: (x[0] != "lib", x[1], x[2]))
        return out

    def features_for(self, crate):
        return sorted(FEATURES_BY_CRATE.get(crate, []))

    def manifest_line(self, manifest_rel, key, kind, target):
        """1-based line of dependency `key` in the right table of a manifest, or None."""
        section = {None: "dependencies", "normal": "dependencies", "dev": "dev-dependencies",
                   "build": "build-dependencies"}[kind]
        if target:
            section = f"target.{target}.{section}"
        want = {section}
        cur = None
        for i, line in enumerate(self.lines(manifest_rel), 1):
            m = re.match(r"^\[(.+?)\]\s*$", line)
            if m:
                cur = m.group(1).replace('"', "'")
                want_n = {w.replace('"', "'") for w in want}
                if cur == f"{section}.{key}" or cur in {f"{w}.{key}" for w in want_n}:
                    return i
                continue
            if cur and cur.replace('"', "'") in {w.replace('"', "'") for w in want}:
                if re.match(rf"^\s*{re.escape(key)}\s*(=|\.)", line):
                    return i
        return None

    def build_crates(self):
        g = self.g
        ex = self.t("cargo-metadata", "cargo metadata --format-version 1 --locked")
        for p in self.members:
            d = self.crate_dir(p["name"])
            mp = f"{d}/Cargo.toml"
            g.node(id=self.crate_id(p["name"]), kind="crate", name=p["name"], qualified_name=p["name"],
                   path=mp, source_sha256=sha256_lf(self.repo / mp),
                   provenance={"extractor": ex, "no_span_reason": "a crate is a whole manifest, not a line range"},
                   attrs={"workspace_member": True, "version": p["version"],
                          "targets": sorted({k for t in p["targets"] for k in t["kind"]}),
                          "slice": "deep"})
            self.lines(mp)
        ext_ids = set()
        for p in self.members:
            node = self.resolve[p["id"]]
            mp = f"{self.crate_dir(p['name'])}/Cargo.toml"
            for dep in node["deps"]:
                tgt = self.pkgs[dep["pkg"]]
                is_member = tgt["name"] in self.member_names
                if not is_member:
                    ext_ids.add(dep["pkg"])
                    to_id = f"package:crates.io/{tgt['name']}#{tgt['name']}@{tgt['version']}"
                else:
                    to_id = self.crate_id(tgt["name"])
                declared = [d for d in p["dependencies"] if d["name"] == tgt["name"]]
                sources, kinds = [], []
                for dk in dep["dep_kinds"]:
                    kind = dk["kind"] or "normal"
                    kinds.append({"kind": kind, "target": dk["target"]})
                    cands = [d for d in declared if (d["kind"] or "normal") == kind
                             and d.get("target") == dk["target"]]
                    key = (cands[0].get("rename") or cands[0]["name"]) if cands else tgt["name"]
                    ln = self.manifest_line(mp, key, None if kind == "normal" else kind, dk["target"])
                    if ln:
                        sources.append(span(mp, ln))
                # dedupe kinds deterministically (a dependency can list the same
                # kind/target pair once per resolve entry)
                uniq_kinds = []
                for k in sorted(kinds, key=lambda k: (k["kind"], str(k["target"]))):
                    if k not in uniq_kinds:
                        uniq_kinds.append(k)
                g.edge("depends_on", self.crate_id(p["name"]), to_id, "observed_structural", ex,
                       sources=sources or None,
                       no_source_reason=None if sources else "dependency is declared via a table form the line finder does not read",
                       attrs={"dep_kinds": uniq_kinds, "workspace_member": is_member})
        for pid in sorted(ext_ids):
            tgt = self.pkgs[pid]
            g.node(id=f"package:crates.io/{tgt['name']}#{tgt['name']}@{tgt['version']}", kind="package",
                   name=tgt["name"], qualified_name=f"{tgt['name']}@{tgt['version']}",
                   provenance={"extractor": ex, "no_span_reason": "external package; not a file in this repository"},
                   attrs={"workspace_member": False, "source": tgt["source"] or "unknown",
                          "version": tgt["version"]})

    def check_against_deps_py(self):
        spec = importlib.util.spec_from_file_location("deps_lint", self.repo / "tools/lint/deps.py")
        mod = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(mod)
        allowed = mod.ALLOWED
        actual = set()
        for p in self.members:
            for dep in self.resolve[p["id"]]["deps"]:
                tgt = self.pkgs[dep["pkg"]]["name"]
                if tgt in self.member_names:
                    actual.add((p["name"], tgt))
        bad, permitted = [], 0
        for a, b in sorted(actual):
            if a not in allowed:
                bad.append(f"{a} missing from ALLOWED")
                continue
            ok_set, excl = allowed[a]
            if (ok_set is None and b not in excl) or (ok_set is not None and b in ok_set):
                permitted += 1
            else:
                bad.append(f"{a} -> {b}")
        total_allowed = sum(len(v[0]) for v in allowed.values() if v[0] is not None)
        self.checks.append({
            "name": "cargo_metadata_edges_within_deps_py_ALLOWED",
            "result": "fail" if bad else "pass",
            "detail": (f"{len(actual)} workspace edges from cargo metadata (all dep kinds); "
                       f"{permitted} permitted by ALLOWED; violations: {bad or 'none'}. "
                       f"ALLOWED lists {total_allowed} explicit edges plus None-rows; it permits more than "
                       f"Cargo declares, e.g. crpg-rules -> crpg-data is allowed but not declared.")})

    def check_workspace_members(self):
        missing = [m for m in sorted(self.member_names) if self.crate_id(m) not in self.g.nodes]
        self.checks.append({
            "name": "workspace_members_covered",
            "result": "fail" if missing else "pass",
            "detail": f"{len(self.member_names)} cargo metadata workspace members; "
                      f"{len(self.member_names) - len(missing)} crate nodes; missing: {missing or 'none'}."})

    # ---- cargo-modules ---------------------------------------------------
    def module_tree(self, crate, target_flag, cfg_test, features=None):
        cmd = ["cargo", "modules", "structure", "--package", crate] + list(target_flag) + \
              ["--no-fns", "--no-types", "--no-traits"]
        if cfg_test:
            cmd.append("--cfg-test")
        if features:
            cmd += ["--features", ",".join(features)]
        out = ANSI.sub("", run(cmd, self.repo, self.env))
        tag = f"cm_structure_{crate}_{target_flag[-1]}{'_cfgtest' if cfg_test else ''}"
        if features:
            tag += "_" + "_".join(features)
        (self.raw / (tag.replace("/", "_") + ".txt")).write_text(out, encoding="utf-8")
        return parse_module_tree(out)

    def orphans(self, crate, target_flag, features=None):
        """(count, [paths]) of unlinked source files cargo-modules reports, read with --cfg-test."""
        cmd = ["cargo", "modules", "orphans", "--package", crate] + list(target_flag) + ["--cfg-test"]
        if features:
            cmd += ["--features", ",".join(features)]
        env = dict(os.environ)
        env.update(self.env)
        p = subprocess.run(cmd, cwd=str(self.repo), env=env, capture_output=True, timeout=900)
        text = ANSI.sub("", p.stdout.decode("utf-8", "replace") + p.stderr.decode("utf-8", "replace"))
        tag = f"cm_orphans_{crate}_{target_flag[-1]}"
        if features:
            tag += "_" + "_".join(features)
        (self.raw / (tag.replace("/", "_") + ".txt")).write_text(text, encoding="utf-8")
        paths = [p_.replace("\\", "/") for p_ in re.findall(r"orphaned module `\w+` at (\S+)", text)]
        if "No orphans found" in text:
            return 0, []
        return len(paths), paths

    def path_attr_targets(self, crate):
        """Values of #[path = "..."] attributes in a crate: files cargo-modules does not follow."""
        out = []
        for f in self.rs_files(crate):
            for line in self.lines(f):
                m = re.match(r'^\s*#\[path\s*=\s*"([^"]+)"\]', line)
                if m:
                    out.append(m.group(1))
        return out

    def path_attr_resolved(self, crate):
        """Repo-relative #[path = "..."] targets, resolved from the declaring file's directory."""
        out = set()
        for f in self.rs_files(crate):
            base = posixpath.dirname(f.replace("\\", "/"))
            for line in self.lines(f):
                m = re.match(r'^\s*#\[path\s*=\s*"([^"]+)"\]', line)
                if m:
                    target = m.group(1).replace("\\", "/")
                    out.add(posixpath.normpath(posixpath.join(base, target)))
        return sorted(out)

    # ---- rust-analyzer ---------------------------------------------------
    def start_ra(self):
        self.ra = RustAnalyzer(self.repo, Path(self.target_dir) / "ra", None)
        self.ra.initialize()
        self.ra.wait_quiescent()

    def ensure_open(self, relpath):
        if relpath not in self.opened:
            self.ra.open_file(str(self.repo / relpath))
            self.opened.add(relpath)

    def docsyms(self, relpath):
        relpath = relpath.replace("\\", "/")
        if relpath in self.docsym_cache:
            return self.docsym_cache[relpath]
        self.ensure_open(relpath)
        p = str(self.repo / relpath)
        res = self.ra.request("textDocument/documentSymbol", self.ra.at(p, 0, 0))
        self.files_parsed.add(relpath)
        syms = res if isinstance(res, list) else []
        self.docsym_cache[relpath] = syms
        return syms

    def ra_loc(self, res):
        out = []
        for r in res or []:
            if isinstance(r, dict) and "__error__" in r:
                continue
            if isinstance(r, dict) and "targetUri" in r:
                r = {"uri": r["targetUri"], "range": r["targetSelectionRange"]}
            if not isinstance(r, dict) or "uri" not in r:
                continue
            try:
                rp = rel_posix(uri_to_path(r["uri"]), self.repo)
            except ValueError:
                rp = None  # outside the repo (std, registry): not in the graph
            out.append({"path": rp, "line": r["range"]["start"]["line"] + 1,
                        "col": r["range"]["start"]["character"] + 1})
        return out

    def ra_query(self, method, relpath, line1, col1, extra=None):
        p = str(self.repo / relpath)
        self.ensure_open(relpath)
        params = self.ra.at(p, line1 - 1, col1 - 1)
        if extra:
            params.update(extra)
        return self.ra.request(method, params)

    def find_token(self, relpath, line1, token):
        """First whole-word `token` at or after line1 within the same `use` statement."""
        lines = self.lines(relpath)
        rx = re.compile(r"(?<![\w])" + re.escape(token) + r"(?![\w])")
        for i in range(line1 - 1, min(len(lines), line1 + 59)):
            m = rx.search(lines[i])
            if m:
                return i + 1, m.start() + 1
            if ";" in lines[i] and i >= line1 - 1 and not lines[i].rstrip().endswith("{"):
                break
        return None

    # ---- modules, files, symbols -----------------------------------------
    def vis_of(self, relpath, line1):
        text = self.lines(relpath)[min(line1, len(self.lines(relpath))) - 1]
        m = re.match(r"^\s*(?:#\[.*?\]\s*)*pub(?:\(([^)]*)\))?\s", text)
        if not m:
            return "private"
        return f"pub({m.group(1)})" if m.group(1) else "pub"

    def add_file(self, relpath, crate):
        relpath = relpath.replace("\\", "/")
        fid = f"file:{relpath}"
        if fid in self.g.nodes:
            return fid
        ls = self.lines(relpath)
        self.g.node(id=fid, kind="file", name=Path(relpath).name, path=relpath,
                    source_sha256=sha256_lf(self.repo / relpath),
                    provenance={"extractor": self.t("atlas-analyzer", "directory scan under the crate"),
                                "no_span_reason": "a file node is the whole file"},
                    attrs={"lines": len(ls), "crate": crate})
        self.g.edge("contains", self.crate_id(crate), fid, "observed_structural",
                    self.t("cargo-metadata", "crate source directory membership"),
                    no_source_reason="membership is by directory under the crate; no line states it")
        return fid

    def module_file(self, crate, parent, name):
        """Resolve a child module to ('file', relpath) or ('inline', parent_file)."""
        pfile = parent["file"]
        pp = Path(pfile)
        if pp.name in ("lib.rs", "main.rs", "mod.rs"):
            base = pp.parent
        else:
            base = pp.parent / pp.stem
        for cand in (base / f"{name}.rs", base / name / "mod.rs"):
            if (self.repo / cand).exists():
                return "file", cand.as_posix()
        return "inline", pfile

    def decl_line(self, relpath, name):
        rx = re.compile(r"^\s*(?:#\[.*?\]\s*)*(?:pub(?:\([^)]*\))?\s+)?mod\s+" + re.escape(name) + r"\b")
        for i, line in enumerate(self.lines(relpath), 1):
            if rx.match(line):
                return i
        return None

    def build_modules(self, crate, features=None):
        g = self.g
        features = features or []
        feat_txt = " --features " + ",".join(features) if features else ""
        cm = self.t("cargo-modules", "cargo modules structure --lib|--bin --no-fns --no-types --no-traits"
                    + (" --cfg-test" if False else "") + feat_txt)
        targets = self.crate_targets(crate)
        self.crate_cfg[crate] = {
            "targets": sorted(f"{kind}:{tname}" for kind, tname, _ in targets),
            "features": list(features),
            "cfg": sorted(
                ["cargo-modules: default", "cargo-modules: cfg(test)"]
                + [f"cargo-modules: feature = {f}" for f in features]
                + ["rust-analyzer: default features, default cfgs (cfg(test) on)"]),
        }
        for kind, tname, root_file in targets:
            target_flag = ["--lib"] if kind == "lib" else ["--bin", tname]
            cold = [("cargo-modules", "cargo modules structure " + " ".join(target_flag) + " --no-fns --no-types --no-traits" + feat_txt)]
            cm = self.t(*cold[0])
            sp = self.t("atlas-analyzer", "module-to-file resolution by Rust 2021 path rules + declaration scan")
            normal = self.module_tree(crate, target_flag, False, features)
            withtest = self.module_tree(crate, target_flag, True, features)
            base_names = {tuple(m["path"]) for m in normal}
            qn_root = tname.replace("-", "_")
            self.add_file(root_file, crate)
            mods = {(): {"file": root_file, "kind": "file", "id": None}}
            root_id = f"module:{root_file}#{qn_root}"
            total = len(self.lines(root_file))
            g.node(id=root_id, kind="module", name=qn_root, qualified_name=qn_root, path=root_file,
                   span=span(root_file, 1, total), source_sha256=sha256_lf(self.repo / root_file),
                   provenance={"extractor": cm}, attrs={"visibility": "pub", "inline": False, "cfg": None})
            g.edge("contains", self.crate_id(crate), root_id, "observed_structural",
                   self.t("cargo-metadata", f"{kind} target root"),
                   no_source_reason=f"crate root module is the {kind} target's entry file")
            mods[()]["id"] = root_id
            mods[()]["file_kind"] = "file"
            self._register_module(crate, {"id": root_id, "file": root_file, "kind": "file",
                                          "path": (), "span": (1, total), "root": True,
                                          "decl_file": None, "decl_line": None})
            for m in sorted(withtest, key=lambda x: (len(x["path"]), x["path"])):
                path = tuple(m["path"])
                if path not in mods and path[:-1] not in mods:
                    continue
                parent = mods[path[:-1]]
                name = path[-1]
                kind_f, f = self.module_file(crate, parent, name)
                qn = qn_root + "::" + "::".join(path)
                cfg = m["cfg"]
                if path not in base_names:
                    cfg = cfg or "#[cfg(test)]"
                decl = self.decl_line(parent["file"], name)
                if kind_f == "file":
                    self.add_file(f, crate)
                    sp_ = span(f, 1, len(self.lines(f)))
                    inline = False
                else:
                    inline = True
                    f = parent["file"]
                    sym = self.find_inline_module(f, name, decl)
                    sp_ = span(f, sym[0], sym[1]) if sym else span(f, decl or 1, decl or 1)
                mid = f"module:{f}#{qn}"
                g.node(id=mid, kind="module", name=name, qualified_name=qn, path=f, span=sp_,
                       source_sha256=sha256_lf(self.repo / f), provenance={"extractor": cm},
                       attrs={"visibility": m["vis"], "inline": inline,
                              "cfg": ANSI.sub("", cfg) if cfg else None})
                mods[path] = {"file": f, "kind": kind_f, "id": mid,
                              "span": (sp_["start_line"], sp_["end_line"])}
                self._register_module(crate, {
                    "id": mid, "file": f, "kind": kind_f, "path": path,
                    "span": (sp_["start_line"], sp_["end_line"]), "root": False,
                    "decl_file": parent["file"], "decl_line": decl})
                if decl:
                    self.module_decl_index[(parent["file"], decl)] = mid
                attrs = {"cfg": cfg} if cfg else None
                g.edge("contains", parent["id"], mid, "observed_structural", cm,
                       sources=[span(parent["file"], decl)] if decl else None,
                       no_source_reason=None if decl else "module declaration line not found by the scan",
                       attrs=attrs)

    def _register_module(self, crate, info):
        self.crate_modules.setdefault(crate, []).append(info)
        if info.get("decl_file") and info.get("decl_line"):
            self.module_decl_index[(info["decl_file"], info["decl_line"])] = info["id"]

    def find_inline_module(self, relpath, name, decl):
        """Line range of an inline `mod name { .. }` from rust-analyzer's document symbols."""
        def walk(syms):
            for s in syms:
                if s.get("kind") == 2 and s.get("name") == name:
                    sl = s["range"]["start"]["line"] + 1
                    el = s["range"]["end"]["line"] + 1
                    if decl is None or sl <= decl <= el or abs(sl - decl) <= 3:
                        return sl, el
                r = walk(s.get("children") or [])
                if r:
                    return r
            return None
        return walk(self.docsyms(relpath))

    def innermost_module(self, crate, relpath, line1):
        best = None
        for m in self.crate_modules.get(crate, []):
            if m["file"] != relpath:
                continue
            if m["kind"] == "file" or not m["path"]:
                lo, hi = 1, len(self.lines(relpath))
            else:
                lo, hi = m["span"]
            if lo <= line1 <= hi:
                width = hi - lo
                cand = (width, m["id"], m["id"])
                if best is None or cand < best:
                    best = cand
        return best[1] if best else None

    def module_for_file(self, crate, relpath):
        cands = [m for m in self.crate_modules.get(crate, [])
                 if m["file"] == relpath and (m["kind"] == "file" or not m["path"])]
        if not cands:
            return None
        return sorted(cands, key=lambda m: m["id"])[0]["id"]

    def module_of_file_line(self, relpath, line1):
        crate = self.crate_of(relpath)
        if crate is None or crate not in self.crate_modules:
            return None
        return self.innermost_module(crate, relpath, line1)

    def crate_of(self, relpath):
        relpath = relpath.replace("\\", "/")
        for prefix, name in self._dir_prefixes:
            if relpath.startswith(prefix):
                return name
        return None

    def top_symbols(self, relpath):
        """Top-level (file or inline-module level) items rust-analyzer lists, flattened."""
        out = []

        def walk(syms):
            for s in syms:
                if s.get("kind") == 2:  # module (inline): its items belong to it
                    walk(s.get("children") or [])
                elif s.get("kind") in SYMBOL_KINDS:
                    out.append(s)
        walk(self.docsyms(relpath))
        return out

    def symbol_for_public(self, relpath, line1, crate):
        """Public top-level symbol node whose range holds relpath:line1, or None."""
        for s in self.top_symbols(relpath):
            sl = s["range"]["start"]["line"] + 1
            el = s["range"]["end"]["line"] + 1
            if sl <= line1 <= el:
                sel = s["selectionRange"]["start"]["line"] + 1
                if self.vis_of(relpath, sel) != "pub":
                    return None
                return self.make_symbol(relpath, s, crate)
        return None

    def make_symbol(self, relpath, s, crate):
        sel_line = s["selectionRange"]["start"]["line"] + 1
        sl, el = s["range"]["start"]["line"] + 1, s["range"]["end"]["line"] + 1
        mod_id = self.innermost_module(crate, relpath, sel_line) if crate in self.crate_modules else None
        mod_qn = self.g.nodes[mod_id]["qualified_name"] if mod_id else crate.replace("-", "_")
        qn = "::".join([mod_qn, s["name"]])
        sid = f"symbol:{relpath}#{qn}"
        if sid in self.g.nodes:
            return sid
        vis = self.vis_of(relpath, sel_line)
        self.g.node(id=sid, kind="symbol", name=s["name"], qualified_name=qn, path=relpath,
                    span=span(relpath, sl, el), source_sha256=sha256_lf(self.repo / relpath),
                    provenance={"extractor": self.t("rust-analyzer", "textDocument/documentSymbol")},
                    attrs={"item_kind": SYMBOL_KINDS.get(s["kind"], str(s["kind"])),
                           "visibility": vis, "crate": crate})
        if mod_id:
            self.g.edge("contains", mod_id, sid, "observed_structural",
                        self.t("rust-analyzer", "textDocument/documentSymbol"),
                        sources=[span(relpath, sel_line)])
        return sid

    def build_public_symbols(self, crate):
        for f in sorted(self.rs_files(crate)):
            for s in self.top_symbols(f):
                sel = s["selectionRange"]["start"]["line"] + 1
                if self.vis_of(f, sel) == "pub":
                    self.make_symbol(f, s, crate)

    def rs_files(self, crate):
        d = self.repo / self.crate_dir(crate) / "src"
        if not d.exists():
            return []
        return sorted(rel_posix(p, self.repo) for p in d.rglob("*.rs"))

    # ---- imports ----------------------------------------------------------
    def use_lines(self, relpath):
        """Set of 1-based lines that belong to `use` declarations."""
        res, inside = set(), False
        for i, line in enumerate(self.lines(relpath), 1):
            if not inside and re.match(r"^\s*(?:pub(?:\([^)]*\))?\s+)?use\s", line):
                inside = True
            if inside:
                res.add(i)
                if ";" in line:
                    inside = False
        return res

    def load_arc(self):
        out_path = self.raw / "arc.svg"
        run(["cargo", "arc", "--no-volatility", "-o", str(out_path)], self.repo, self.env)
        s = out_path.read_text(encoding="utf-8")
        i = s.index("const STATIC_DATA = ") + len("const STATIC_DATA = ")
        self.arc, _ = json.JSONDecoder().raw_decode(s[i:])

    def resolve_import_target(self, tcrate, tpath, tline, tcol):
        """Return (node_id, kind, resolved_description) for an RA definition site."""
        mid = self.module_decl_index.get((tpath, tline))
        if mid:
            return mid, "module", f"{tpath}:{tline}"
        if tline <= 1 and tcol <= 1:
            mid = self.module_for_file(tcrate, tpath)
            if mid:
                return mid, "module", f"{tpath}:{tline}"
        sid = self.symbol_for_public(tpath, tline, tcrate)
        if sid:
            return sid, "symbol", f"{tpath}:{tline}"
        mid = self.innermost_module(tcrate, tpath, tline)
        if mid:
            return mid, "module_for_item", f"{tpath}:{tline}"
        return None, None, f"{tpath}:{tline}"

    def add_unresolved_import(self, from_id, relpath, line, token, reason):
        e = self.g.edge("imports", from_id, None, "unknown_or_unresolved",
                        self.t("rust-analyzer", "textDocument/definition at the imported name on the use line"),
                        sources=[span(relpath, line)],
                        unresolved={"reason": reason, "candidates": []},
                        id_suffix=f"@{relpath}:{line}",
                        attrs={"cargo_arc_symbol": token})
        # several symbols on one use line share the line anchor; keep every
        # reason rather than dropping one
        if reason not in e["unresolved"]["reason"]:
            e["unresolved"]["reason"] += " | " + reason

    def build_imports(self):
        g = self.g
        arc = self.arc
        nodes = arc["nodes"]
        ra_t = self.t("rust-analyzer", "textDocument/definition at the imported name on the use line")
        agree = disagree = unresolved = 0
        for key, a in sorted(arc["arcs"].items()):
            fr, to = nodes[a["from"]], nodes[a["to"]]
            for u in a["usages"]:
                for loc in u["locations"]:
                    f = loc["file"].replace("\\", "/")
                    line = loc["line"]
                    token = u["symbol"]
                    from_mod = self.module_of_file_line(f, line)
                    if from_mod is None:
                        g.unmapped_reference_sites += 1
                        crate = self.crate_of(f)
                        if crate is None:
                            continue
                        unresolved += 1
                        self.add_unresolved_import(
                            self.crate_id(crate), f, line, token,
                            f"cargo-arc cites a use of `{token}` at {f}:{line} but the file/line is not inside any module node")
                        continue
                    pos = self.find_token(f, line, token)
                    target = None
                    reason = None
                    if pos:
                        raw_res = self.ra_query("textDocument/definition", f, pos[0], pos[1])
                        if isinstance(raw_res, dict) and "__error__" in raw_res:
                            reason = (f"rust-analyzer textDocument/definition failed for `{token}` at "
                                      f"{f}:{line}: {str(raw_res['__error__'])[:200]}")
                        else:
                            res = self.ra_loc(raw_res)
                            if res:
                                target = res[0]
                            if target and target["path"] is None:
                                reason = (f"rust-analyzer resolved `{token}` at {f}:{line} to a location "
                                          f"outside this repository (std or external crate)")
                                target = None
                            elif not target:
                                reason = (f"rust-analyzer returned no definition for `{token}` at "
                                          f"{f}:{line}")
                    else:
                        reason = (f"cargo-arc cites `{token}` at {f}:{line} but no whole-word token was "
                                  f"found in a `use` declaration within 60 lines")
                    to_id = None
                    resolved_kind = None
                    resolved_at = None
                    if target:
                        tpath, tline, tcol = target["path"], target["line"], target["col"]
                        tcrate = self.crate_of(tpath)
                        if tcrate is None:
                            reason = (f"rust-analyzer resolved `{token}` at {f}:{line} to {tpath}:{tline}, "
                                      f"which is not inside a workspace member directory")
                        else:
                            to_id, resolved_kind, resolved_at = self.resolve_import_target(
                                tcrate, tpath, tline, tcol)
                            if to_id is None:
                                reason = (f"rust-analyzer resolved `{token}` at {f}:{line} to {tpath}:{tline}, "
                                          f"which is neither a module node nor a public top-level symbol and has "
                                          f"no enclosing module node")
                            want_mod = to["name"]
                            got_file = Path(tpath).stem
                            if (got_file in (want_mod, "mod", "lib", "main")
                                    or to.get("type") == "crate"
                                    or Path(tpath).parent.name == want_mod):
                                agree += 1
                            else:
                                disagree += 1
                    if to_id:
                        e = g.edge("imports", from_mod, to_id, "observed_exact", ra_t,
                                   sources=[span(f, pos[0] if pos else line)])
                        at_ = e.setdefault("attrs", {})
                        at_["cargo_arc_pairs"] = sorted(set(at_.get("cargo_arc_pairs", [])
                                                            + [f"{fr['name']}->{to['name']}"]))
                        if re.match(r"^\s*pub(?:\([^)]*\))?\s+use\s", self.lines(f)[line - 1]):
                            at_["reexport"] = True
                        if resolved_kind == "module_for_item":
                            at_["resolved_item"] = resolved_at
                    else:
                        unresolved += 1
                        g.unmapped_reference_sites += 1
                        self.add_unresolved_import(
                            from_mod, f, line, token,
                            reason or f"rust-analyzer could not resolve the import of `{token}` at {f}:{line}")
        self.checks.append({
            "name": "cargo_arc_import_target_vs_rust_analyzer_definition",
            "result": "pass" if disagree == 0 else "fail",
            "detail": f"for every cargo-arc `use` site in the workspace, rust-analyzer's definition lands in the module "
                      f"cargo-arc names: {agree} agree, {disagree} disagree, {unresolved} not mapped to a target node "
                      f"(emitted as unknown_or_unresolved imports)."})

    # ---- tests ------------------------------------------------------------
    def build_tests(self, crate):
        g = self.g
        ra_t = self.t("rust-analyzer", "textDocument/references from a #[test] fn body")
        tdir = self.crate_dir(crate) + "/tests/"
        for sid in sorted(n["id"] for n in g.nodes.values() if n["kind"] == "symbol"
                          and n["attrs"]["crate"] == crate and n["attrs"].get("visibility") == "pub"):
            n = g.nodes[sid]
            sel = None
            for s in self.top_symbols(n["path"]):
                if s["range"]["start"]["line"] + 1 == n["span"]["start_line"] and s["name"] == n["name"]:
                    sel = s["selectionRange"]["start"]
            if not sel:
                continue
            res = self.ra.request("textDocument/references", {
                "textDocument": {"uri": path_to_uri(self.repo / n["path"])},
                "position": sel, "context": {"includeDeclaration": False}})
            found = {}
            for loc in self.ra_loc(res):
                p = loc["path"]
                if not p or not p.startswith(tdir) or loc["line"] in self.use_lines(p):
                    continue
                fn = self.enclosing_test_fn(p, loc["line"])
                if fn:
                    found.setdefault((p, fn[0], fn[1], fn[2]), []).append(loc["line"])
            items = sorted(found.items())
            kept = items[:MAX_TESTS_PER_SYMBOL]
            for (p, name, sl, el), lines in kept:
                self.add_file(p, crate)
                tid = f"test:{p}#{Path(p).stem}::{name}"
                g.node(id=tid, kind="test", name=name, qualified_name=f"{Path(p).stem}::{name}", path=p,
                       span=span(p, sl, el), source_sha256=sha256_lf(self.repo / p),
                       provenance={"extractor": self.t("rust-analyzer", "textDocument/documentSymbol + #[test] attribute scan")},
                       attrs={"test_target": Path(p).stem, "crate": crate, "attribute": "#[test]"})
                g.edge("tested_by", sid, tid, "observed_exact", ra_t,
                       sources=[span(p, l) for l in sorted(set(lines))],
                       attrs={"meaning": "the test names the symbol directly; this is not coverage"})
            if len(items) > len(kept):
                g.nodes[sid].setdefault("attrs", {})["tested_by_truncated"] = len(items) - len(kept)

    def enclosing_test_fn(self, relpath, line1):
        lines = self.lines(relpath)
        for s in self.docsyms(relpath):
            if s.get("kind") != 12:
                continue
            sl, el = s["range"]["start"]["line"] + 1, s["range"]["end"]["line"] + 1
            if sl <= line1 <= el:
                sel = s["selectionRange"]["start"]["line"] + 1
                head = "\n".join(lines[sl - 1:sel])
                if re.search(r"#\[test\]", head):
                    return s["name"], sl, el
        return None

    # ---- documents --------------------------------------------------------
    def doc_node(self, relpath, kind, extractor=None):
        extractor = extractor or self.t(
            "atlas-analyzer", "markdown link scan: [text](relative/path.md#anchor)")
        nid = f"{kind}:{relpath}"
        if nid in self.g.nodes:
            return nid
        ls = self.lines(relpath)
        title = next((l[2:].strip() for l in ls if l.startswith("# ")), Path(relpath).name)
        self.g.node(id=nid, kind=kind, name=(title[:120] or Path(relpath).name), path=relpath,
                    source_sha256=sha256_lf(self.repo / relpath),
                    provenance={"extractor": extractor, "no_span_reason": "a document node is the whole file"},
                    attrs={"lines": len(ls)})
        return nid

    def build_docs_all(self):
        g = self.g
        scan = self.t("atlas-analyzer", "markdown link scan: [text](relative/path.md#anchor)")
        doc_files = set()
        for pat, kind in (("docs/architecture/*.md", "document"),
                          ("crates/*/AGENTS.md", "document"),
                          ("docs/adr/*.md", "adr"),
                          ("tasks/*.md", "task")):
            for p in sorted(glob.glob(str(self.repo / pat))):
                rel = rel_posix(p, self.repo)
                doc_files.add(rel)
                self.doc_node(rel, kind, scan)
        crate_by_doc = {}
        for name in sorted(self.member_names):
            agents = f"{self.crate_dir(name)}/AGENTS.md"
            if (self.repo / agents).exists():
                self.doc_node(agents, "document", scan)
                crate_by_doc[agents] = name
                doc_files.add(agents)  # a crate outside crates/ is not in the glob
                g.edge("documented_by", self.crate_id(name), f"document:{agents}",
                       "observed_structural", scan,
                       no_source_reason="the crate's own AGENTS.md is found by directory convention; no line states it")
            arch = f"docs/architecture/{name}.md"
            if (self.repo / arch).exists():
                crate_by_doc[arch] = name
                doc_files.add(arch)
        def kind_of(p):
            if p.startswith("docs/adr/"):
                return "adr"
            if p.startswith("tasks/"):
                return "task"
            return "document"
        for p in sorted(doc_files):
            owner = crate_by_doc.get(p)
            src_id = self.crate_id(owner) if owner else self.doc_node(p, kind_of(p), scan)
            for link in scan_markdown_links(self.repo, p):
                ln, target = link["line"], link["target"]
                if not link["exists"]:
                    g.broken_doc_links += 1
                    why = f"link target {target} does not exist in this repository at this commit"
                    e = g.edge("documented_by", src_id, None, "unknown_or_unresolved", scan,
                               sources=[span(p, ln)], id_suffix=f"@{p}:{ln}",
                               unresolved={"reason": why, "candidates": []})
                    # two missing links on one line share the line anchor; keep
                    # every target in the reason rather than dropping one
                    if why not in e["unresolved"]["reason"]:
                        e["unresolved"]["reason"] += "; " + why
                    continue
                if target.startswith("docs/adr/"):
                    tid = self.doc_node(target, "adr", scan)
                    g.edge("decided_by", src_id, tid, "documented", scan, sources=[span(p, ln)])
                elif target.startswith("tasks/"):
                    tid = self.doc_node(target, "task", scan)
                    g.edge("documented_by", src_id, tid, "documented", scan, sources=[span(p, ln)])
                elif (target.startswith("docs/") or target.startswith("crates/")
                      and target.endswith("/AGENTS.md")):
                    tid = self.doc_node(target, "document", scan)
                    g.edge("documented_by", src_id, tid, "documented", scan, sources=[span(p, ln)])

    # ---- cargo features ---------------------------------------------------
    def build_features_all(self):
        g = self.g
        ex = self.t("cargo-metadata", "packages[].features")
        for p in self.members:
            crate = p["name"]
            feats = p.get("features") or {}
            if not feats:
                continue
            mp = f"{self.crate_dir(crate)}/Cargo.toml"
            for feature in sorted(feats):
                ln = None
                in_feat = False
                for i, line in enumerate(self.lines(mp), 1):
                    if re.match(r"^\[features\]", line):
                        in_feat = True
                    elif re.match(r"^\[", line):
                        in_feat = False
                    elif in_feat and re.match(rf"^\s*{re.escape(feature)}\s*=", line):
                        ln = i
                fid = f"feature:{mp}#{feature}"
                default = feature == "default" or feature in (feats.get("default") or [])
                g.node(id=fid, kind="feature", name=feature, qualified_name=f"{crate}/{feature}", path=mp,
                       span=span(mp, ln) if ln else None, source_sha256=sha256_lf(self.repo / mp),
                       provenance={"extractor": ex},
                       attrs={"feature_kind": "cargo", "enables": feats[feature], "default": default})
                if not ln:
                    if "span" in g.nodes[fid]:
                        del g.nodes[fid]["span"]
                    g.nodes[fid]["provenance"]["no_span_reason"] = "feature table line not found"
                g.edge("contains", self.crate_id(crate), fid, "observed_structural", ex,
                       sources=[span(mp, ln)] if ln else None,
                       no_source_reason=None if ln else "feature line not found")
                for kind, tname, root_file in self.crate_targets(crate):
                    qn_root = tname.replace("-", "_")
                    lines = self.lines(root_file)
                    for i, line in enumerate(lines, 1):
                        if f'cfg(feature = "{feature}")' in line:
                            gated = lines[i] if i < len(lines) else ""
                            m = re.match(r"(?:\s*)(?:pub(?:\([^)]*\))?\s+)?mod\s+(\w+)\s*;", gated)
                            if m:
                                qn = qn_root + "::" + m.group(1)
                                for node in list(g.nodes.values()):
                                    if node["kind"] == "module" and node["qualified_name"] == qn:
                                        g.edge("depends_on", node["id"], fid, "observed_structural",
                                               self.t("atlas-analyzer", "cfg attribute scan on the module declaration"),
                                               sources=[span(root_file, i, i + 1)],
                                               attrs={"relation": "cfg_gated_by", "cfg": f'feature = "{feature}"'})

    # ---- orphans ----------------------------------------------------------
    def check_orphans(self):
        orphan_counts = {}
        explained_path_attr = []
        explained_other_target = []
        unexplained = set()
        targets_cache = {}
        for crate in sorted(self.member_names):
            features = self.features_for(crate)
            attrs = self.path_attr_targets(crate)
            resolved = self.path_attr_resolved(crate)
            mod_dirs = [posixpath.dirname(t) for t in resolved
                        if posixpath.basename(t) == "mod.rs"]
            loaded = {m["file"] for m in self.crate_modules.get(crate, [])}
            for kind, tname, _ in self.crate_targets(crate):
                target_flag = ["--lib"] if kind == "lib" else ["--bin", tname]
                n, paths = self.orphans(crate, target_flag, features)
                label = f"{crate}:{kind}:{tname}"
                orphan_counts[label] = n
                for path in paths:
                    under_mod = any(d == "" or path.startswith(d + "/") for d in mod_dirs)
                    if path in resolved or under_mod or any(path.endswith(a) for a in attrs):
                        explained_path_attr.append(path)
                    elif path in loaded:
                        explained_other_target.append(path)
                    else:
                        unexplained.add(path)
            targets_cache[crate] = attrs
        unexplained = sorted(unexplained)
        total = sum(orphan_counts.values())
        detail = ("run with --cfg-test (without it every `#[cfg(test)] mod tests;` file is reported as an orphan). "
                  "orphan files reported: "
                  + ", ".join(f"{k}={v}" for k, v in sorted(orphan_counts.items()) if v)
                  + (f" (total {total}). " if total else " (total 0). ")
                  + f"Explained by `#[path = \"..\"]` attributes: {len(explained_path_attr)}; "
                  + f"loaded by another lib/bin target of the same crate: {len(explained_other_target)}; "
                  + f"unexplained: {len(unexplained)}"
                  + (f" {sorted(unexplained)}." if unexplained else "."))
        path_attrs = {c: v for c, v in targets_cache.items() if v}
        if path_attrs:
            detail += " #[path] targets: " + "; ".join(
                f"{c}=" + ",".join(sorted(v)) for c, v in sorted(path_attrs.items())) + "."
        self.checks.append({"name": "cargo_modules_orphans",
                            "result": "pass" if not unexplained else "fail",
                            "detail": detail})

    # ---- git / finish -----------------------------------------------------
    def compute_working_tree(self):
        out = run(["git", "status", "--porcelain"], self.repo)
        lines = [l for l in out.splitlines() if l.strip()]
        tracked = [l for l in lines if not l.startswith("??")]
        self.working_tree = {"dirty": bool(lines), "changed_tracked_files": len(tracked)}

    def finish(self, indexed_at):
        g = self.g
        commit = run(["git", "rev-parse", "HEAD"], self.repo).strip()
        ref = run(["git", "rev-parse", "--abbrev-ref", "HEAD"], self.repo).strip()
        if ref == "HEAD":
            ref = "HEAD (detached)"
        counts = {}
        for e in g.edges.values():
            if e["evidence_class"] == "unknown_or_unresolved":
                counts[e["kind"]] = counts.get(e["kind"], 0) + 1
        skipped = []
        for c in sorted(self.member_names):
            n = sum(1 for f in self.rs_files(c) if f not in self.files_parsed)
            if n:
                skipped.append({"glob": f"{self.crate_dir(c)}/src/**/*.rs", "count": n,
                                "reason": "not opened by any extractor"})
        all_tests = sum(len(list((self.repo / self.crate_dir(c) / "tests").rglob("*.rs")))
                        for c in sorted(self.member_names)
                        if (self.repo / self.crate_dir(c) / "tests").exists())
        opened_tests = len([f for f in self.files_parsed
                            if re.match(r"^crates/[^/]+/tests/", f)])
        if all_tests > opened_tests:
            skipped.append({"glob": "crates/*/tests/**/*.rs", "count": all_tests - opened_tests,
                            "reason": "integration tests are opened only when rust-analyzer finds a reference in them"})
        examples = len(list(self.repo.glob("crates/*/examples/**/*.rs")))
        if examples:
            skipped.append({"glob": "crates/*/examples/**/*.rs", "count": examples,
                            "reason": "examples are not lib or bin targets and are outside Phase 1a coverage"})
        parsed = len(self.files_parsed)
        tools = [{"name": k, "version": v} for k, v in sorted(self.versions.items())]
        tools.append({"name": ANALYZER_NAME, "version": ANALYZER_VERSION})
        tools.sort(key=lambda t: t["name"])
        snapshot = {
            "commit": commit, "ref": ref, "indexed_at": indexed_at,
            "slice": {"deep_crates": sorted(self.member_names), "case_study_crates": [],
                      "why": ("whole-workspace Phase 1a index: every cargo metadata workspace member and its "
                              "lib and bin targets are covered; no slice was taken.")},
            "tools": tools,
            "cfg_context": {
                "target": self.host,
                "features": ("cargo-modules: default features for every crate, plus engine for crpg-godot; "
                             "cargo-arc and rust-analyzer: workspace default (no --features); see crate_cfg."),
                "cfg_test": ("cargo-modules structure and orphans read twice (normal and --cfg-test) per target; "
                             "rust-analyzer ran with default cfgs (cfg(test) on for workspace crates, feature engine off)."),
                "notes": ["debug_assertions/miri are rust-analyzer's default cfgs",
                          "module tree read per lib and bin target",
                          "no AI-generated text is present in the graph"],
            },
            "crate_cfg": self.crate_cfg,
            "working_tree": self.working_tree,
            "files": {"parsed": parsed, "skipped": skipped, "failed": []},
            "unresolved_counts": {"by_edge_kind": dict(sorted(counts.items())),
                                  "broken_doc_links": g.broken_doc_links,
                                  "unmapped_reference_sites": g.unmapped_reference_sites},
            "checks": self.checks, "known_gaps": self.known_gaps,
        }
        nodes = [g.nodes[k] for k in sorted(g.nodes)]
        edges = [g.edges[k] for k in sorted(g.edges)]
        for e in edges:
            e["graph_revision"] = ""
            if "sources" in e:
                e["sources"] = sorted(e["sources"], key=lambda s: (s["path"], s["start_line"], s["end_line"]))
        core = {"schema_version": SCHEMA_VERSION,
                "snapshot": dict(snapshot, indexed_at=""), "nodes": nodes, "edges": edges}
        digest = hashlib.sha256(json.dumps(core, sort_keys=True, separators=(",", ":")).encode()).hexdigest()
        rev = "sha256:" + digest
        for e in edges:
            e["graph_revision"] = rev
        return {"schema_version": SCHEMA_VERSION, "graph_revision": rev, "snapshot": snapshot,
                "nodes": nodes, "edges": edges}


def dump_graph(graph):
    """Deterministic compact layout: header, then one sorted node or edge per line."""
    def one(x):
        return json.dumps(x, ensure_ascii=True, separators=(",", ":"), sort_keys=True)
    nodes = sorted(graph["nodes"], key=lambda n: n["id"])
    edges = []
    for e in sorted(graph["edges"], key=lambda x: x["id"]):
        e = dict(e)
        if "sources" in e:
            e["sources"] = sorted(e["sources"],
                                  key=lambda s: (s["path"], s["start_line"], s["end_line"]))
        edges.append(e)
    head = json.dumps({k: graph[k] for k in ("schema_version", "graph_revision", "snapshot")},
                      indent=1, ensure_ascii=True, sort_keys=True)
    body = ",\n".join("  " + one(n) for n in nodes)
    ebody = ",\n".join("  " + one(e) for e in edges)
    return head[:-2] + ',\n "nodes": [\n' + body + '\n ],\n "edges": [\n' + ebody + "\n ]\n}\n"


def atomic_write_validated(out_path, text, schema_path):
    """Write text to a temp file beside out_path, validate, then os.replace.

    Returns a list of validation errors (empty means written). On any error the
    old out_path is left untouched and the temp file is removed.
    """
    out_path = Path(out_path)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    fd, tmp_name = tempfile.mkstemp(prefix=out_path.name + ".", suffix=".tmp",
                                     dir=str(out_path.parent))
    try:
        with os.fdopen(fd, "w", encoding="utf-8", newline="\n") as f:
            f.write(text)
        try:
            errs = validate_graph.validate_files(str(schema_path), tmp_name)
        except Exception as exc:  # malformed JSON or schema errors are validation failures
            errs = [f"validation failed to run: {exc}"]
        if errs:
            try:
                os.unlink(tmp_name)
            except OSError:
                pass
            return errs
        os.replace(tmp_name, out_path)
        return []
    except Exception:
        try:
            os.unlink(tmp_name)
        except OSError:
            pass
        raise


def main():
    ap = argparse.ArgumentParser(description="CRPG Atlas whole-workspace graph extractor (T220)")
    ap.add_argument("--repo", required=True)
    ap.add_argument("--out", default=None)
    ap.add_argument("--target-dir", default=None)
    ap.add_argument("--indexed-at", default=time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()))
    ap.add_argument("--raw-dir", default=None)
    ap.add_argument("--schema", default=None)
    a = ap.parse_args()
    repo = Path(a.repo).resolve()
    out = Path(a.out).resolve() if a.out else repo / ".atlas" / "graph.json"
    target_dir = Path(a.target_dir).resolve() if a.target_dir else repo / "target" / "atlas"
    raw_dir = Path(a.raw_dir).resolve() if a.raw_dir else repo / ".atlas" / "raw"
    if a.schema:
        schema = Path(a.schema).resolve()
    else:
        cand = repo / "docs" / "architecture-explorer" / "graph.schema.json"
        schema = cand if cand.exists() else Path(__file__).resolve().parents[3] / "docs/architecture-explorer/graph.schema.json"

    t0 = time.time()
    stages = {}

    def timed(name, fn):
        # stage name goes to stderr before the stage starts, so a hang names
        # itself; the stdout summary stays under its 40-line budget.
        print(f"stage {name} ...", file=sys.stderr, flush=True)
        s = time.time()
        r = fn()
        stages[name] = round(time.time() - s, 2)
        print(f"stage {name} done in {stages[name]}s", file=sys.stderr, flush=True)
        return r

    at = Atlas(repo, target_dir, raw_dir)
    timed("versions", at.collect_versions)
    timed("metadata", at.load_metadata)
    timed("crates", at.build_crates)
    timed("deps_crosscheck", at.check_against_deps_py)
    at.check_workspace_members()
    timed("rust_analyzer_start", at.start_ra)
    try:
        def modules():
            for c in sorted(at.member_names):
                at.build_modules(c, at.features_for(c))
        timed("modules", modules)

        def symbols():
            for c in sorted(at.member_names):
                at.build_public_symbols(c)
        timed("symbols", symbols)
        timed("cargo_arc", at.load_arc)
        timed("imports", at.build_imports)

        def tests():
            for c in sorted(at.member_names):
                at.build_tests(c)
        timed("tests", tests)
        timed("docs", at.build_docs_all)
        timed("features", at.build_features_all)
        timed("orphans", at.check_orphans)
    finally:
        s = time.time()
        if at.ra:
            at.ra.shutdown()
        stages["rust_analyzer_stop"] = round(time.time() - s, 2)
    at.known_gaps += [
        "trait impl blocks and macro-generated items (derive output, macro_rules! expansions) are not nodes; only the item that carries the derive is.",
        "only public (`pub`) top-level module items are symbol nodes; `pub(crate)`/private items, methods, fields, enum variants and impl members are not.",
        "imports are module-level and use cargo-arc's candidate list arbitrated by rust-analyzer definition; resolved imports to non-public items target the defining module with attrs.resolved_item, and an import rust-analyzer cannot resolve is unknown_or_unresolved with its reason.",
        "no references edges are produced in Phase 1a (T220); calls and references arrive later (Phase 3).",
        "tested_by means an integration test function in crates/*/tests names a public symbol (cap 8 tests per symbol); it is not coverage, and unit tests inside src are not test nodes.",
        "documents are linked only through Markdown links in docs/architecture/*.md, crates/*/AGENTS.md, docs/adr/*.md and tasks/*.md; prose mentions such as 'ADR-0006' without a link are not edges.",
        "external packages appear only as direct dependencies of workspace crates; transitive packages are not nodes.",
        "orphan files reported by cargo-modules are surfaced in snapshot.checks and are not module/file nodes unless cargo-modules maps them.",
        "examples are not indexed; only lib and bin targets are covered.",
    ]
    timed("git_state", at.compute_working_tree)
    graph = timed("finish", lambda: at.finish(a.indexed_at))
    text = dump_graph(graph)
    s = time.time()
    errs = atomic_write_validated(out, text, schema)
    stages["write_validate"] = round(time.time() - s, 2)

    nk, ek = {}, {}
    for n in graph["nodes"]:
        nk[n["kind"]] = nk.get(n["kind"], 0) + 1
    for e in graph["edges"]:
        ek[e["kind"]] = ek.get(e["kind"], 0) + 1
    ok = not errs
    print(("VERDICT: PASS" if ok else "VERDICT: FAIL") + f" (schema {graph['schema_version']})")
    if not ok:
        for e in errs[:20]:
            print("INVALID:", e)
    print(f"graph: {out}")
    if (out).exists():
        print(f"sha256: {hashlib.sha256(out.read_bytes()).hexdigest()}")
    print(f"nodes: {len(graph['nodes'])} " + " ".join(f"{k}={v}" for k, v in sorted(nk.items())))
    print(f"edges: {len(graph['edges'])} " + " ".join(f"{k}={v}" for k, v in sorted(ek.items())))
    uc = graph["snapshot"]["unresolved_counts"]
    print(f"unresolved: by_edge_kind={uc['by_edge_kind']} broken_doc_links={uc['broken_doc_links']} "
          f"unmapped_reference_sites={uc['unmapped_reference_sites']}")
    for chk in graph["snapshot"]["checks"]:
        print(f"check {chk['result']}: {chk['name']} - {chk['detail']}")
    print("stage seconds: " + " ".join(f"{k}={v}" for k, v in stages.items()))
    print(f"total seconds: {time.time() - t0:.2f}")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
