"""Build docs/architecture-explorer/sample-graph.json from real tool output.

CRPG Atlas Phase 0 spike (T218). Python stdlib only. Run with `python -I`.

    python -I build_sample_graph.py --repo <indexed clone> --target-dir <dir> \
        --out <sample-graph.json> [--indexed-at 2026-12-26T00:00:00Z]

The indexed clone is read-only input: cargo metadata, cargo-modules, cargo-arc
and rust-analyzer run against it and the script only reads its files. Raw tool
output is kept under <repo>/.atlas-raw/ so a reviewer can diff it.

Nothing in the graph is typed by hand. Every node and edge comes from a tool
or from a scan of a repository file, and carries its provenance.

Slice: crpg-core and crpg-rules in depth (modules, public symbols, imports,
references, tests, docs), the crate level of every workspace member (Cargo),
plus two small case studies for ambiguity and cfg: the generic trait call in
crpg-persist and the feature-gated module in crpg-godot.
"""
import argparse
import hashlib
import importlib.util
import json
import os
import re
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from lsp_client import RustAnalyzer, path_to_uri, uri_to_path  # noqa: E402
import validate_graph  # noqa: E402

SCHEMA_VERSION = "crpg-atlas-graph/0.1"
SPIKE_VERSION = "0.1.0"
DEEP = ("crpg-core", "crpg-rules")
CASE = ("crpg-persist", "crpg-godot")
SYMBOL_KINDS = {23: "struct", 10: "enum", 11: "trait", 12: "fn", 14: "const",
                26: "type_alias", 13: "static"}
ANSI = re.compile(r"\x1b\[[0-9;]*m")
MAX_TESTS_PER_SYMBOL = 8


# --------------------------------------------------------------------------
# helpers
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


def span(path, a, b=None):
    return {"path": path, "start_line": a, "end_line": b or a}


# --------------------------------------------------------------------------
# extraction
# --------------------------------------------------------------------------
class Atlas:
    def __init__(self, repo, target_dir, raw_dir):
        self.repo = Path(repo).resolve()
        self.target_dir = str(target_dir)
        self.raw = Path(raw_dir)
        self.raw.mkdir(parents=True, exist_ok=True)
        self.g = Graph()
        self.env = {"CARGO_TARGET_DIR": self.target_dir, "CARGO_BUILD_JOBS": "6"}
        self.versions = {}
        self.file_cache = {}
        self.files_parsed = set()
        self.ra = None
        self.docsym_cache = {}
        self.checks = []
        self.known_gaps = []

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
        key = {"cargo-metadata": "cargo", "cargo": "cargo"}.get(name, name)
        if name == "atlas-spike":
            return tool("crpg-atlas-spike", SPIKE_VERSION, method)
        return tool(name if name != "cargo-metadata" else "cargo metadata",
                    self.versions[key], method)

    # ---- file access -----------------------------------------------------
    def lines(self, relpath):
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
        self.members = [self.pkgs[i] for i in self.md["workspace_members"]]
        self.member_names = {p["name"] for p in self.members}
        self.resolve = {n["id"]: n for n in self.md["resolve"]["nodes"]}

    def crate_dir(self, name):
        p = next(p for p in self.members if p["name"] == name)
        return Path(p["manifest_path"]).resolve().parent.relative_to(self.repo).as_posix()

    def crate_id(self, name):
        return f"crate:{self.crate_dir(name)}/Cargo.toml#{name}"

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
                          "slice": "deep" if p["name"] in DEEP else
                                   ("case_study" if p["name"] in CASE else "crate_level_only")})
            self.lines(mp)
        ext_ids = set()
        for p in self.members:
            node = self.resolve[p["id"]]
            mp = f"{self.crate_dir(p['name'])}/Cargo.toml"
            for dep in node["deps"]:
                tgt = self.pkgs[dep["pkg"]]
                is_member = tgt["name"] in self.member_names
                if not is_member and p["name"] not in DEEP:
                    continue  # externals are listed only for the deep crates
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
                g.edge("depends_on", self.crate_id(p["name"]), to_id, "observed_structural", ex,
                       sources=sources or None,
                       no_source_reason=None if sources else "dependency is declared via a table form the line finder does not read",
                       attrs={"dep_kinds": sorted(kinds, key=lambda k: (k["kind"], str(k["target"]))),
                              "workspace_member": is_member})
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

    # ---- cargo-modules ---------------------------------------------------
    def module_tree(self, crate, cfg_test, features=None):
        cmd = ["cargo", "modules", "structure", "--package", crate, "--lib",
               "--no-fns", "--no-types", "--no-traits"]
        if cfg_test:
            cmd.append("--cfg-test")
        if features:
            cmd += ["--features", features]
        out = ANSI.sub("", run(cmd, self.repo, self.env))
        tag = f"cm_structure_{crate}{'_cfgtest' if cfg_test else ''}{'_' + features if features else ''}.txt"
        (self.raw / tag).write_text(out, encoding="utf-8")
        mods, stack = [], []
        for line in out.splitlines():
            m = re.match(r"^((?:[│ ]   )*)(?:├── |└── )mod (\w+): (\S+)\s*(#\[.*\])?\s*$", line)
            if line.startswith("crate "):
                continue
            if not m:
                continue
            depth = len(m.group(1)) // 4
            stack = stack[:depth] + [m.group(2)]
            mods.append({"path": list(stack), "vis": m.group(3), "cfg": m.group(4)})
        return mods

    def orphans(self, crate, features=None):
        """(count, [paths]) of unlinked source files cargo-modules reports, read with --cfg-test."""
        cmd = ["cargo", "modules", "orphans", "--package", crate, "--lib", "--cfg-test"]
        if features:
            cmd += ["--features", features]
        env = dict(os.environ)
        env.update(self.env)
        p = subprocess.run(cmd, cwd=str(self.repo), env=env, capture_output=True, timeout=900)
        text = ANSI.sub("", p.stdout.decode("utf-8", "replace") + p.stderr.decode("utf-8", "replace"))
        (self.raw / f"cm_orphans_{crate}{'_' + features if features else ''}.txt").write_text(text, encoding="utf-8")
        paths = re.findall(r"orphaned module `\w+` at (\S+)", text)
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

    # ---- rust-analyzer ---------------------------------------------------
    def start_ra(self):
        self.ra = RustAnalyzer(self.repo, Path(self.target_dir) / "ra", None)
        self.ra.initialize()
        self.ra.wait_quiescent()

    def docsyms(self, relpath):
        if relpath in self.docsym_cache:
            return self.docsym_cache[relpath]
        p = str(self.repo / relpath)
        self.ra.open_file(p)
        res = self.ra.request("textDocument/documentSymbol", self.ra.at(p, 0, 0))
        self.files_parsed.add(relpath)
        syms = res if isinstance(res, list) else []
        self.docsym_cache[relpath] = syms
        return syms

    def ra_loc(self, res):
        out = []
        for r in res or []:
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
        self.ra.open_file(p) if relpath not in self.docsym_cache else None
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
        text = self.lines(relpath)[line1 - 1]
        m = re.match(r"^\s*(?:#\[.*?\]\s*)*pub(\(([^)]*)\))?\s", text)
        if not m:
            return "private"
        return f"pub({m.group(2)})" if m.group(1) else "pub"

    def add_file(self, relpath, crate):
        fid = f"file:{relpath}"
        if fid in self.g.nodes:
            return fid
        ls = self.lines(relpath)
        self.g.node(id=fid, kind="file", name=Path(relpath).name, path=relpath,
                    source_sha256=sha256_lf(self.repo / relpath),
                    provenance={"extractor": self.t("atlas-spike", "directory scan under the crate"),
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
        cm = self.t("cargo-modules", "cargo modules structure --lib --no-fns --no-types --no-traits"
                    + (" --features " + features if features else ""))
        sp = self.t("atlas-spike", "module-to-file resolution by Rust 2021 path rules + declaration scan")
        normal = self.module_tree(crate, False, features)
        withtest = self.module_tree(crate, True, features)
        base_names = {tuple(m["path"]) for m in normal}
        root_file = f"{self.crate_dir(crate)}/src/lib.rs"
        qn_root = crate.replace("-", "_")
        self.add_file(root_file, crate)
        mods = {(): {"file": root_file, "kind": "file", "id": None}}
        root_id = f"module:{root_file}#{qn_root}"
        total = len(self.lines(root_file))
        g.node(id=root_id, kind="module", name=qn_root, qualified_name=qn_root, path=root_file,
               span=span(root_file, 1, total), source_sha256=sha256_lf(self.repo / root_file),
               provenance={"extractor": cm}, attrs={"visibility": "pub", "inline": False, "cfg": None})
        g.edge("contains", self.crate_id(crate), root_id, "observed_structural",
               self.t("cargo-metadata", "lib target root"), no_source_reason="crate root module is the lib target's entry file")
        mods[()]["id"] = root_id
        mods[()]["file_kind"] = "file"
        for m in sorted(withtest, key=lambda x: (len(x["path"]), x["path"])):
            path = tuple(m["path"])
            if crate not in DEEP and path not in base_names:
                continue  # case-study crates: cfg(test) modules are left out of the sample
            parent = mods[path[:-1]]
            name = path[-1]
            kind, f = self.module_file(crate, parent, name)
            qn = qn_root + "::" + "::".join(path)
            cfg = m["cfg"]
            if path not in base_names:
                cfg = cfg or "#[cfg(test)]"
            decl = self.decl_line(parent["file"], name)
            if kind == "file":
                self.add_file(f, crate)
                sp_ = span(f, 1, len(self.lines(f)))
                inline = False
            else:
                inline = True
                f = parent["file"]
                sym = self.find_inline_module(f, None, name, decl)
                sp_ = span(f, sym[0], sym[1]) if sym else span(f, decl or 1, decl or 1)
            mid = f"module:{f}#{qn}"
            g.node(id=mid, kind="module", name=name, qualified_name=qn, path=f, span=sp_,
                   source_sha256=sha256_lf(self.repo / f), provenance={"extractor": cm},
                   attrs={"visibility": m["vis"], "inline": inline,
                          "cfg": ANSI.sub("", cfg) if cfg else None})
            mods[path] = {"file": f, "kind": kind, "id": mid, "span": (sp_["start_line"], sp_["end_line"])}
            attrs = {"cfg": cfg} if cfg else None
            g.edge("contains", parent["id"], mid, "observed_structural", cm,
                   sources=[span(parent["file"], decl)] if decl else None,
                   no_source_reason=None if decl else "module declaration line not found by the scan",
                   attrs=attrs)
        self.module_index = getattr(self, "module_index", {})
        self.module_index[crate] = mods
        return mods

    def find_inline_module(self, relpath, _unused, name, decl):
        """Line range of an inline `mod name { .. }` from rust-analyzer's document symbols."""
        def walk(syms):
            for s in syms:
                if s["kind"] == 2 and s["name"] == name:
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
        for path, m in self.module_index[crate].items():
            if m["file"] != relpath:
                continue
            if m["kind"] == "file" or path == ():
                lo, hi = 1, len(self.lines(relpath))
                if path != () and m["kind"] == "file":
                    pass
            else:
                lo, hi = m["span"]
            if lo <= line1 <= hi:
                if best is None or (hi - lo) < (best[2] - best[1]):
                    best = (m["id"], lo, hi)
        return best[0] if best else None

    def module_of_file_line(self, relpath, line1):
        crate = self.crate_of(relpath)
        if crate is None or crate not in getattr(self, "module_index", {}):
            return None
        return self.innermost_module(crate, relpath, line1)

    def crate_of(self, relpath):
        m = re.match(r"crates/([^/]+)/", relpath)
        return m.group(1) if m else None

    def top_symbols(self, relpath):
        """Top-level (file or inline-module level) items rust-analyzer lists, flattened with module path."""
        out = []

        def walk(syms, depth):
            for s in syms:
                if s["kind"] == 2:  # module (inline): its items belong to it
                    walk(s.get("children") or [], depth + 1)
                elif s["kind"] in SYMBOL_KINDS:
                    out.append(s)
        walk(self.docsyms(relpath), 0)
        return out

    def symbol_for(self, relpath, line1, crate):
        """Symbol node (created on demand) for the top-level item whose range holds relpath:line1."""
        for s in self.top_symbols(relpath):
            sl, el = s["range"]["start"]["line"] + 1, s["range"]["end"]["line"] + 1
            if sl <= line1 <= el:
                return self.make_symbol(relpath, s, crate)
        return None

    def make_symbol(self, relpath, s, crate, parent_names=()):
        sel_line = s["selectionRange"]["start"]["line"] + 1
        sl, el = s["range"]["start"]["line"] + 1, s["range"]["end"]["line"] + 1
        mod_id = self.innermost_module(crate, relpath, sel_line) if crate in getattr(self, "module_index", {}) else None
        mod_qn = self.g.nodes[mod_id]["qualified_name"] if mod_id else crate.replace("-", "_")
        qn = "::".join([mod_qn, *parent_names, s["name"]])
        sid = f"symbol:{relpath}#{qn}"
        if sid in self.g.nodes:
            return sid
        vis = self.vis_of(relpath, sel_line)
        self.g.node(id=sid, kind="symbol", name=s["name"], qualified_name=qn, path=relpath,
                    span=span(relpath, sl, el), source_sha256=sha256_lf(self.repo / relpath),
                    provenance={"extractor": self.t("rust-analyzer", "textDocument/documentSymbol")},
                    attrs={"item_kind": SYMBOL_KINDS.get(s["kind"], "method" if s["kind"] == 6 else str(s["kind"])),
                           "visibility": vis, "crate": crate})
        if parent_names:
            owner = f"symbol:{relpath}#{'::'.join([mod_qn, *parent_names])}"
        else:
            owner = mod_id
        if owner:
            self.g.edge("contains", owner, sid, "observed_structural",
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
        return sorted(p.relative_to(self.repo).as_posix() for p in d.rglob("*.rs"))

    # ---- imports and references -------------------------------------------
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
        out = run(["cargo", "arc", "--no-volatility", "-o", str(self.raw / "arc.svg")], self.repo, self.env)
        s = (self.raw / "arc.svg").read_text(encoding="utf-8")
        i = s.index("const STATIC_DATA = ") + len("const STATIC_DATA = ")
        self.arc, _ = json.JSONDecoder().raw_decode(s[i:])

    def build_imports(self):
        g = self.g
        arc = self.arc
        nodes = arc["nodes"]
        ra_t = self.t("rust-analyzer", "textDocument/definition at the imported name on the use line")
        arc_t = self.t("cargo-arc", "embedded STATIC_DATA arcs[].usages[].locations")
        agree = disagree = unresolved = 0
        pairs = {}
        for key, a in sorted(arc["arcs"].items()):
            fr, to = nodes[a["from"]], nodes[a["to"]]
            fcrate = self.arc_crate(a["from"])
            if fcrate not in DEEP:
                continue
            for u in a["usages"]:
                for loc in u["locations"]:
                    f = loc["file"].replace("\\", "/")
                    pos = self.find_token(f, loc["line"], u["symbol"])
                    from_mod = self.module_of_file_line(f, loc["line"])
                    if from_mod is None:
                        g.unmapped_reference_sites += 1
                        continue
                    target = None
                    if pos:
                        res = self.ra_loc(self.ra_query("textDocument/definition", f, pos[0], pos[1]))
                        if res and res[0]["path"]:
                            target = res[0]
                    to_id = None
                    if target:
                        tcrate = self.crate_of(target["path"])
                        if tcrate in DEEP:
                            if target["line"] <= 1 and target["col"] <= 1:
                                to_id = self.module_for_file(tcrate, target["path"])
                            else:
                                to_id = self.symbol_for(target["path"], target["line"], tcrate)
                        want_mod = to["name"]
                        got_file = Path(target["path"]).stem
                        if got_file in (want_mod, "mod", "lib") or to["type"] == "crate":
                            agree += 1
                        else:
                            disagree += 1
                    if to_id:
                        e = g.edge("imports", from_mod, to_id, "observed_exact", ra_t,
                                   sources=[span(f, pos[0] if pos else loc["line"])])
                        at_ = e.setdefault("attrs", {})
                        at_["cargo_arc_pairs"] = sorted(set(at_.get("cargo_arc_pairs", []) + [f"{fr['name']}->{to['name']}"]))
                        if re.match(r"^\s*pub(\([^)]*\))?\s+use\s", self.lines(f)[loc["line"] - 1]):
                            at_["reexport"] = True
                    else:
                        unresolved += 1
                        g.unmapped_reference_sites += 1
        self.checks.append({"name": "cargo_arc_import_target_vs_rust_analyzer_definition", "result": "pass" if disagree == 0 else "fail",
                            "detail": f"for every cargo-arc `use` site in the deep crates, rust-analyzer's definition lands in the module "
                                      f"cargo-arc names: {agree} agree, {disagree} disagree, {unresolved} not mapped to a node."})

    def arc_crate(self, nid):
        n = self.arc["nodes"][nid]
        while n.get("parent") is not None:
            n = self.arc["nodes"][n["parent"]]
        return n["name"]

    def module_for_file(self, crate, relpath):
        for path, m in self.module_index[crate].items():
            if m["file"] == relpath and (m["kind"] == "file" or path == ()):
                return m["id"]
        return None

    def build_references(self, from_crate, to_crate):
        """references edges: module in from_crate -> symbol in to_crate, from rust-analyzer find-references."""
        g = self.g
        ra_t = self.t("rust-analyzer", "textDocument/references (includeDeclaration=false), use-declaration lines removed")
        targets = sorted({e["to"] for e in g.edges.values()
                          if e["kind"] == "imports" and g.nodes[e["to"]]["kind"] == "symbol"
                          and g.nodes[e["to"]]["attrs"]["crate"] == to_crate
                          and g.nodes[e["from"]]["path"].startswith(self.crate_dir(from_crate) + "/")})
        prefix = self.crate_dir(from_crate) + "/src/"
        for sid in targets:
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
            by_mod, total, outside = {}, 0, 0
            for loc in self.ra_loc(res):
                total += 1
                p = loc["path"]
                if not p or not p.startswith(prefix):
                    outside += 1
                    continue
                if loc["line"] in self.use_lines(p):
                    continue
                m = self.module_of_file_line(p, loc["line"])
                if not m:
                    g.unmapped_reference_sites += 1
                    continue
                by_mod.setdefault(m, set()).add((p, loc["line"]))
            for m, locs in sorted(by_mod.items()):
                srcs = [span(p, l) for p, l in sorted(locs)]
                g.edge("references", m, sid, "observed_exact", ra_t, sources=srcs,
                       attrs={"reference_sites": len(srcs)})

    # ---- tests ------------------------------------------------------------
    def build_tests(self, crate, module_suffix, symbol_filter):
        g = self.g
        ra_t = self.t("rust-analyzer", "textDocument/references from a #[test] fn body")
        tdir = self.crate_dir(crate) + "/tests/"
        for sid in sorted(n["id"] for n in g.nodes.values() if n["kind"] == "symbol"
                          and n["attrs"]["crate"] == crate and n["qualified_name"].startswith(
                              crate.replace("-", "_") + "::" + module_suffix + "::")
                          and symbol_filter(n)):
            n = g.nodes[sid]
            sel = None
            for s in self.top_symbols(n["path"]):
                if s["range"]["start"]["line"] + 1 == n["span"]["start_line"] and s["name"] == n["name"]:
                    sel = s["selectionRange"]["start"]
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
                fid = self.add_file(p, crate)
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
            if s["kind"] != 12:
                continue
            sl, el = s["range"]["start"]["line"] + 1, s["range"]["end"]["line"] + 1
            if sl <= line1 <= el:
                sel = s["selectionRange"]["start"]["line"] + 1
                head = "\n".join(lines[sl - 1:sel])
                if re.search(r"#\[test\]", head):
                    return s["name"], sl, el
        return None

    # ---- ambiguous dispatch ---------------------------------------------------
    def enclosing_path(self, relpath, line1):
        def walk(syms, trail):
            for s in syms:
                sl, el = s["range"]["start"]["line"] + 1, s["range"]["end"]["line"] + 1
                if sl <= line1 <= el:
                    inner = walk(s.get("children") or [], trail + [s["name"]])
                    return inner or trail + [s["name"]]
            return None
        return walk(self.docsyms(relpath), []) or []

    def build_ambiguous(self):
        g = self.g
        ra_t = self.t("rust-analyzer", "textDocument/definition + textDocument/implementation at the call site")
        # (1) call through a `&mut dyn FnMut` parameter, in the deep slice
        f = "crates/crpg-rules/src/derived.rs"
        line = next(i for i, l in enumerate(self.lines(f), 1) if "Expr::Stat(stat) => lookup(*stat)" in l)
        col = self.lines(f)[line - 1].index("lookup") + 1
        d = self.ra_loc(self.ra_query("textDocument/definition", f, line, col))
        impls = self.ra_loc(self.ra_query("textDocument/implementation", f, line, col))
        caller = self.symbol_for(f, line, "crpg-rules")
        sig_line = d[0]["line"] if d else None
        g.edge("references", caller, None, "unknown_or_unresolved", ra_t, sources=[span(f, line)],
               unresolved={"reason": ("call through the `lookup` parameter, a `&mut dyn FnMut(StatId) -> Result<..>` "
                                      f"declared at {f}:{sig_line}; the callee is whatever closure the caller passes, so "
                                      f"rust-analyzer resolves the name only to the parameter and reports "
                                      f"{len(impls)} implementations"),
                           "candidates": []},
               id_suffix=f"@{f}:{line}", attrs={"dispatch": "dyn_fn_trait_object"})
        # (2) trait method called through a generic bound, in the persist case study
        f = "crates/crpg-persist/src/walk.rs"
        line = next(i for i, l in enumerate(self.lines(f), 1) if "match fs.metadata(path)" in l)
        col = self.lines(f)[line - 1].index("metadata") + 1
        d = self.ra_loc(self.ra_query("textDocument/definition", f, line, col))
        impls = self.ra_loc(self.ra_query("textDocument/implementation", f, line, col))
        caller = self.symbol_for_any(f, line, "crpg-persist")
        trait_method = self.symbol_for_any(d[0]["path"], d[0]["line"], "crpg-persist") if d else None
        cands = []
        for im in sorted(impls, key=lambda x: (x["path"], x["line"])):
            trail = self.enclosing_path(im["path"], im["line"]) or ["?"]
            k = next((i for i, t_ in enumerate(trail) if t_.startswith("impl")), 0)
            trail = trail[k:]
            cands.append({"display": "::".join(trail),
                          "path": im["path"], "start_line": im["line"], "node_id": None})
        g.edge("references", caller, trait_method, "unknown_or_unresolved", ra_t, sources=[span(f, line)],
               unresolved={"reason": ("`fs.metadata(path)` is called on a value of generic type `F: WalkFs`; rust-analyzer "
                                      "resolves it to the trait method declaration, and the implementation that runs depends "
                                      f"on the caller. {len(cands)} candidate impls found across the workspace."),
                           "candidates": cands},
               attrs={"dispatch": "generic_trait_bound"})

    def symbol_for_any(self, relpath, line1, crate):
        """Like symbol_for, but also descends into trait members (case study)."""
        for s in self.docsyms(relpath):
            sl, el = s["range"]["start"]["line"] + 1, s["range"]["end"]["line"] + 1
            if not (sl <= line1 <= el):
                continue
            if s["kind"] == 11:  # trait: prefer the member
                for c in s.get("children") or []:
                    cl, ce = c["range"]["start"]["line"] + 1, c["range"]["end"]["line"] + 1
                    if cl <= line1 <= ce:
                        self.make_symbol(relpath, s, crate)
                        return self.make_symbol(relpath, c, crate, parent_names=(s["name"],))
                return self.make_symbol(relpath, s, crate)
            if s["kind"] in SYMBOL_KINDS:
                return self.make_symbol(relpath, s, crate)
        return None

    # ---- documents ------------------------------------------------------------
    def build_docs(self, crate):
        g = self.g
        scan = self.t("atlas-spike", "markdown link scan: [text](relative/path.md#anchor)")
        d = self.crate_dir(crate)
        agents = f"{d}/AGENTS.md"
        arch = f"docs/architecture/{crate}.md"
        docs = [p for p in (agents, arch) if (self.repo / p).exists()]
        for p in docs:
            self.doc_node(p, "document", scan)
        cid = self.crate_id(crate)
        if (self.repo / agents).exists():
            g.edge("documented_by", cid, f"document:{agents}", "observed_structural", scan,
                   no_source_reason="the crate's own AGENTS.md is found by directory convention; no line states it")
        for p in docs:
            for ln, text in enumerate(self.lines(p), 1):
                for m in re.finditer(r"\[[^\]]*\]\(([^)\s]+)\)", text):
                    href = m.group(1).split("#")[0]
                    if not href or re.match(r"^[a-z]+:", href):
                        continue
                    target = os.path.normpath(os.path.join(os.path.dirname(p), href)).replace("\\", "/")
                    if not (self.repo / target).exists():
                        g.broken_doc_links += 1
                        g.edge("documented_by", cid, None, "unknown_or_unresolved", scan,
                               sources=[span(p, ln)], id_suffix=f"@{p}:{ln}",
                               unresolved={"reason": f"link target {target} does not exist at this commit", "candidates": []})
                        continue
                    if target.startswith("docs/adr/"):
                        tid = self.doc_node(target, "adr", scan)
                        g.edge("decided_by", cid, tid, "documented", scan, sources=[span(p, ln)])
                    elif target.startswith("tasks/"):
                        tid = self.doc_node(target, "task", scan)
                        g.edge("documented_by", cid, tid, "documented", scan, sources=[span(p, ln)])
                    elif target in docs or target.startswith("docs/"):
                        tid = self.doc_node(target, "document", scan)
                        g.edge("documented_by", cid, tid, "documented", scan, sources=[span(p, ln)])

    def doc_node(self, relpath, kind, extractor):
        nid = f"{kind}:{relpath}"
        if nid in self.g.nodes:
            return nid
        ls = self.lines(relpath)
        title = next((l[2:].strip() for l in ls if l.startswith("# ")), Path(relpath).name)
        self.g.node(id=nid, kind=kind, name=title[:120], path=relpath, source_sha256=sha256_lf(self.repo / relpath),
                    provenance={"extractor": extractor, "no_span_reason": "a document node is the whole file"},
                    attrs={"lines": len(ls)})
        return nid

    # ---- cargo feature ----------------------------------------------------------
    def build_feature(self, crate, feature):
        g = self.g
        p = next(p for p in self.members if p["name"] == crate)
        mp = f"{self.crate_dir(crate)}/Cargo.toml"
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
        ex = self.t("cargo-metadata", "packages[].features")
        g.node(id=fid, kind="feature", name=feature, qualified_name=f"{crate}/{feature}", path=mp,
               span=span(mp, ln) if ln else None, source_sha256=sha256_lf(self.repo / mp),
               provenance={"extractor": ex},
               attrs={"feature_kind": "cargo", "enables": p["features"][feature], "default": False})
        if not ln:
            del g.nodes[fid]["span"]
            g.nodes[fid]["provenance"]["no_span_reason"] = "feature table line not found"
        g.edge("contains", self.crate_id(crate), fid, "observed_structural", ex,
               sources=[span(mp, ln)] if ln else None, no_source_reason=None if ln else "feature line not found")
        # the module gated by it
        lib = f"{self.crate_dir(crate)}/src/lib.rs"
        for i, line in enumerate(self.lines(lib), 1):
            if f'cfg(feature = "{feature}")' in line:
                gated = self.lines(lib)[i].strip()
                m = re.match(r"(?:pub(?:\([^)]*\))?\s+)?mod\s+(\w+)\s*;", gated)
                if m:
                    qn = crate.replace("-", "_") + "::" + m.group(1)
                    for node in list(g.nodes.values()):
                        if node["kind"] == "module" and node["qualified_name"] == qn:
                            g.edge("depends_on", node["id"], fid, "observed_structural",
                                   self.t("atlas-spike", "cfg attribute scan on the module declaration"),
                                   sources=[span(lib, i, i + 1)],
                                   attrs={"relation": "cfg_gated_by", "cfg": f'feature = "{feature}"'})

    # ---- finish -------------------------------------------------------------------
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
        skipped = {}
        for c in sorted(self.member_names):
            for f in self.rs_files(c):
                if f not in self.files_parsed:
                    skipped[c] = skipped.get(c, 0) + 1
        all_tests = sum(len(list((self.repo / self.crate_dir(c) / "tests").rglob("*.rs")))
                        for c in sorted(self.member_names) if (self.repo / self.crate_dir(c) / "tests").exists())
        opened_tests = len([f for f in self.files_parsed if "/tests/" in f])
        parsed = len(self.files_parsed)
        snapshot = {
            "commit": commit, "ref": ref, "indexed_at": indexed_at,
            "slice": {"deep_crates": list(DEEP), "case_study_crates": list(CASE),
                      "why": ("crpg-core and crpg-rules in depth: core is the base layer and rules imports from it, so the "
                              "cross-crate edge is real. crpg-rules does not declare crpg-data (ALLOWED permits it), so the "
                              "brief's crpg-data <- crpg-rules edge does not exist at this commit; crpg-data is covered at "
                              "crate level and in the tool evaluation. crpg-persist and crpg-godot are small case studies "
                              "for generic trait dispatch and a cargo-feature-gated module.")},
            "tools": [{"name": k, "version": v} for k, v in sorted(self.versions.items())],
            "cfg_context": {
                "target": self.host,
                "features": "workspace default: no --features, no --all-features; crpg-godot module tree additionally read with --features engine",
                "cfg_test": "module tree read twice (normal and --cfg-test); modules present only in the second carry attrs.cfg. "
                            "rust-analyzer ran with default cfgs (cfg(test) on for workspace crates, feature engine off).",
                "notes": ["debug_assertions/miri are rust-analyzer's default cfgs", "no build.rs in any deep crate"]},
            "files": {"parsed": parsed,
                      "skipped": [{"glob": f"crates/{c}/src/**/*.rs", "count": n,
                                   "reason": ("not opened: crate outside the Phase 0 slice, crate-level Cargo edges only"
                                              if c not in DEEP + CASE else
                                              "case-study crate: only the files holding the studied items were opened")}
                                  for c, n in sorted(skipped.items())]
                                 + [{"glob": "crates/*/tests/**/*.rs", "count": max(0, all_tests - opened_tests),
                                     "reason": "integration tests are opened only when rust-analyzer finds a reference in them"}],
                      "failed": []},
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
        core = {"schema_version": SCHEMA_VERSION, "snapshot": dict(snapshot, indexed_at=""), "nodes": nodes, "edges": edges}
        digest = hashlib.sha256(json.dumps(core, sort_keys=True, separators=(",", ":")).encode()).hexdigest()
        rev = "sha256:" + digest
        for e in edges:
            e["graph_revision"] = rev
        return {"schema_version": SCHEMA_VERSION, "graph_revision": rev, "snapshot": snapshot,
                "nodes": nodes, "edges": edges}


def dump_graph(graph):
    """Compact layout: header and snapshot indented, one node or edge per line (small, diff-friendly)."""
    def one(x):
        return json.dumps(x, ensure_ascii=True, separators=(",", ":"))
    head = json.dumps({k: graph[k] for k in ("schema_version", "graph_revision", "snapshot")}, indent=1, ensure_ascii=True)
    body = ",\n".join("  " + one(n) for n in graph["nodes"])
    ebody = ",\n".join("  " + one(e) for e in graph["edges"])
    return head[:-2] + ',\n "nodes": [\n' + body + '\n ],\n "edges": [\n' + ebody + "\n ]\n}\n"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--repo", required=True)
    ap.add_argument("--target-dir", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--schema", default=str(Path(__file__).resolve().parents[3] / "docs/architecture-explorer/graph.schema.json"))
    ap.add_argument("--raw-dir", default=None)
    ap.add_argument("--indexed-at", default=time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()))
    a = ap.parse_args()
    repo = Path(a.repo).resolve()
    at = Atlas(repo, a.target_dir, a.raw_dir or repo / ".atlas-raw")
    t0 = time.time()
    at.collect_versions()
    at.load_metadata()
    at.build_crates()
    at.check_against_deps_py()
    at.start_ra()
    try:
        for c in DEEP:
            at.build_modules(c)
        at.build_modules("crpg-persist")
        at.build_modules("crpg-godot", features="engine")
        for c in DEEP:
            at.build_public_symbols(c)
        at.load_arc()
        at.build_imports()
        at.build_references("crpg-rules", "crpg-core")
        at.build_tests("crpg-rules", "hooks", lambda n: n["attrs"]["visibility"] == "pub")
        at.build_ambiguous()
        for c in DEEP:
            at.build_docs(c)
        at.build_feature("crpg-godot", "engine")
        orph = {c: at.orphans(c, "engine" if c == "crpg-godot" else None) for c in DEEP + CASE}
        explained = unexplained = 0
        attrs = at.path_attr_targets("crpg-godot")
        for path in orph["crpg-godot"][1]:
            if any(path.endswith(a) for a in attrs):
                explained += 1
            else:
                unexplained += 1
        unexplained += sum(v[0] for c, v in orph.items() if c != "crpg-godot")
        at.checks.append({"name": "cargo_modules_orphans", "result": "pass" if unexplained == 0 else "fail",
                          "detail": ("run with --cfg-test (without it every `#[cfg(test)] mod tests;` file is reported as an orphan). "
                                     "orphan files reported: " + ", ".join(f"{c}={v[0]}" for c, v in orph.items())
                                     + f". All {explained} reported in crpg-godot are loaded by `#[path = \"..\"]` attributes "
                                       f"in v4.rs, which cargo-modules does not follow: false positives. "
                                       f"Unexplained: {unexplained}.")})
    finally:
        at.ra.shutdown()
    at.known_gaps += [
        "trait impl blocks and macro-generated items (derive output, macro_rules! expansions) are not nodes; only the item that carries the derive is.",
        "only top-level items of a module are symbols; methods, fields and enum variants are not (except trait members named in the case study).",
        "calls are not extracted: no `calls` edge kind exists in this schema version; the two unresolved edges mark where a call could not be resolved.",
        "tested_by means a #[test] function names the symbol; it is not line or branch coverage.",
        "crates other than the two deep crates and two case studies appear only as crates with Cargo depends_on edges.",
        "documents are linked only through markdown links in the crate's AGENTS.md and architecture doc; prose mentions such as 'ADR-0006' without a link are not edges.",
    ]
    graph = at.finish(a.indexed_at)
    Path(a.out).write_text(dump_graph(graph), encoding="utf-8", newline="\n")
    errs = validate_graph.validate_files(a.schema, a.out)
    for e in errs[:30]:
        print("INVALID:", e)
    kinds = {}
    for n in graph["nodes"]:
        kinds[n["kind"]] = kinds.get(n["kind"], 0) + 1
    ek = {}
    for e in graph["edges"]:
        ek[e["kind"]] = ek.get(e["kind"], 0) + 1
    print(f"nodes {len(graph['nodes'])} {kinds}\nedges {len(graph['edges'])} {ek}")
    print(f"unresolved {graph['snapshot']['unresolved_counts']}")
    print(f"revision {graph['graph_revision']}  seconds {time.time() - t0:.1f}")
    return 1 if errs else 0


if __name__ == "__main__":
    sys.exit(main())
