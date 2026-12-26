"""Independent audit of sample-graph.json against the indexed checkout (T218).

Uses different code paths from the generator on purpose: tomllib for manifests,
regex scans for module declarations and cited lines. Stdlib only.

usage: python -I verify_sample_graph.py <repo> <sample-graph.json>
"""
import hashlib
import json
import re
import sys
import tomllib
from pathlib import Path


def lines_of(repo, rel):
    return (repo / rel).read_text(encoding="utf-8").replace("\r\n", "\n").split("\n")


def main():
    repo = Path(sys.argv[1]).resolve()
    g = json.load(open(sys.argv[2], encoding="utf-8"))
    N = {n["id"]: n for n in g["nodes"]}
    fails, checks = [], 0

    def check(ok, msg):
        nonlocal checks
        checks += 1
        if not ok:
            fails.append(msg)

    # 1. every node hash matches the file now on disk
    for n in g["nodes"]:
        if "source_sha256" in n:
            data = (repo / n["path"]).read_bytes().replace(b"\r\n", b"\n")
            check(hashlib.sha256(data).hexdigest() == n["source_sha256"], f"stale hash {n['id']}")
        if "span" in n:
            check(n["span"]["end_line"] <= len(lines_of(repo, n["span"]["path"])), f"span past EOF {n['id']}")

    # 2. crate depends_on edges == Cargo.toml dependency tables (workspace members only)
    members = {}
    for m in sorted((repo / "crates").glob("*/Cargo.toml")):
        d = tomllib.loads(m.read_text(encoding="utf-8"))
        members[d["package"]["name"]] = d
    want = set()
    for name, d in members.items():
        tables = [d.get(k, {}) for k in ("dependencies", "dev-dependencies", "build-dependencies")]
        for tgt in d.get("target", {}).values():
            tables += [tgt.get(k, {}) for k in ("dependencies", "dev-dependencies", "build-dependencies")]
        for t in tables:
            for key, spec in t.items():
                pkg = spec.get("package", key) if isinstance(spec, dict) else key
                if pkg in members:
                    want.add((name, pkg))
    got = set()
    for e in g["edges"]:
        if e["kind"] == "depends_on" and e["from"].startswith("crate:") and e["to"] and e["to"].startswith("crate:"):
            got.add((N[e["from"]]["name"], N[e["to"]]["name"]))
    check(want == got, f"workspace crate edges differ: only in Cargo.toml {sorted(want - got)}, only in graph {sorted(got - want)}")

    # 3. every cited line exists, and means what the edge says it means
    for e in g["edges"]:
        for s in e.get("sources", []):
            ls = lines_of(repo, s["path"])
            check(1 <= s["start_line"] <= s["end_line"] <= len(ls), f"{e['id']}: cited range outside file")
            text = "\n".join(ls[s["start_line"] - 1:s["end_line"]])
            tgt = N.get(e["to"]) if e["to"] else None
            if e["kind"] in ("imports", "references") and tgt and e["evidence_class"] == "observed_exact":
                check(re.search(r"(?<!\w)" + re.escape(tgt["name"]) + r"(?!\w)", text) is not None,
                      f"{e['id']}: line {s['path']}:{s['start_line']} does not mention {tgt['name']}")
            if e["kind"] == "tested_by":
                src = N[e["from"]]
                check(re.search(r"(?<!\w)" + re.escape(src["name"]) + r"(?!\w)", text) is not None,
                      f"{e['id']}: test line does not mention {src['name']}")
                t = N[e["to"]]
                check(t["span"]["start_line"] <= s["start_line"] <= t["span"]["end_line"], f"{e['id']}: line outside the test fn")
                check("#[test]" in "\n".join(lines_of(repo, t["path"])[t["span"]["start_line"] - 1:t["span"]["start_line"] + 3]),
                      f"{e['id']}: no #[test] attribute at {t['id']}")
            if e["kind"] in ("documented_by", "decided_by") and tgt and e["evidence_class"] == "documented":
                check(Path(tgt["path"]).name in text, f"{e['id']}: link line does not name {tgt['path']}")
            if e["kind"] == "depends_on" and e["from"].startswith("crate:"):
                key = (N[e["to"]]["name"] if N[e["to"]]["kind"] in ("crate", "package") else "")
                check(key in text or "workspace" in text or key.replace("-", "_") in text, f"{e['id']}: manifest line lacks {key}")
            if e["kind"] == "contains" and tgt and tgt["kind"] == "module":
                check(re.search(r"\bmod\s+" + re.escape(tgt["name"]) + r"\b", text) is not None,
                      f"{e['id']}: declaration line lacks `mod {tgt['name']}`")

    # 4. module tree in the deep crates == `mod` declarations found by a text scan
    for crate in g["snapshot"]["slice"]["deep_crates"]:
        mods = {n["qualified_name"] for n in g["nodes"] if n["kind"] == "module" and n["qualified_name"].startswith(crate.replace("-", "_"))}
        scanned = {crate.replace("-", "_")}
        for f in sorted((repo / "crates" / crate / "src").rglob("*.rs")):
            rel = f.relative_to(repo / "crates" / crate / "src").as_posix()
            parts = rel[:-3].split("/")
            if parts[-1] in ("lib", "mod"):
                parts = parts[:-1]
            if f.name != "lib.rs":
                scanned.add(crate.replace("-", "_") + "::" + "::".join(parts))
            base = crate.replace("-", "_") + ("::" + "::".join(parts) if parts else "")
            depth_stack = []
            for ln in f.read_text(encoding="utf-8").replace("\r\n", "\n").split("\n"):
                m = re.match(r"^(\s*)(?:#\[.*?\]\s*)*(?:pub(?:\([^)]*\))?\s+)?mod\s+(\w+)\s*\{", ln)
                if m and len(m.group(1)) == 0:
                    scanned.add(base + "::" + m.group(2))
        check(mods == scanned, f"{crate}: module nodes differ from filesystem+inline scan: "
                               f"graph-only {sorted(mods - scanned)}, scan-only {sorted(scanned - mods)}")

    # 5. every edge has a source range or a reason; unresolved edges name a reason
    for e in g["edges"]:
        check(bool(e.get("sources")) != bool(e.get("no_source_reason")), f"{e['id']}: provenance missing or doubled")
        if e["evidence_class"] == "unknown_or_unresolved":
            check(bool(e["unresolved"]["reason"]), f"{e['id']}: unresolved edge has no reason")

    for f in fails[:40]:
        print("FAIL:", f)
    print(f"{checks} checks, {len(fails)} failures")
    return 1 if fails else 0


if __name__ == "__main__":
    sys.exit(main())
