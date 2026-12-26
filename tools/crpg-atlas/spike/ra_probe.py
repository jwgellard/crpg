"""Run the Phase 0 rust-analyzer query battery against a repo (T218).

usage: python -I ra_probe.py <repo> <target_dir> <out.json>

Positions are found by searching for a token on a line, so the probe does not
hard-code columns. Everything is read-only: the repo is only opened as text.
"""
import json
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from lsp_client import RustAnalyzer, uri_to_path  # noqa: E402


def main():
    repo = Path(sys.argv[1]).resolve()
    target, out = sys.argv[2], sys.argv[3]
    ra = RustAnalyzer(repo, target)
    t0 = time.time()
    ra.initialize()
    ra.wait_quiescent()
    load_s = round(time.time() - t0, 1)
    results = {"load_seconds": load_s, "queries": {}}

    def rel(uri):
        p = Path(uri_to_path(uri)).resolve()
        try:
            return p.relative_to(repo).as_posix()
        except ValueError:
            return p.as_posix()

    def locs(res):
        if not res or isinstance(res, dict) and "__error__" in res:
            return res
        out_l = []
        for r in res:
            if "targetUri" in r:
                r = {"uri": r["targetUri"], "range": r["targetSelectionRange"]}
            out_l.append({"file": rel(r["uri"]), "line": r["range"]["start"]["line"] + 1,
                          "col": r["range"]["start"]["character"] + 1})
        return out_l

    def find(file, line, token, nth=0):
        """1-based line; returns (path, 0-based line, 0-based col)."""
        p = repo / file
        text = p.read_text(encoding="utf-8").splitlines()[line - 1]
        col = -1
        for _ in range(nth + 1):
            col = text.index(token, col + 1)
        return str(p), line - 1, col

    opened = set()

    def q(name, method, file, line, token, extra=None, nth=0):
        p, l, c = find(file, line, token, nth)
        if p not in opened:
            ra.open_file(p)
            opened.add(p)
        params = ra.at(p, l, c)
        if extra:
            params.update(extra)
        t = time.time()
        res = ra.request(method, params)
        dt = round(time.time() - t, 2)
        results["queries"][name] = {"method": method, "at": f"{file}:{line}", "token": token,
                                    "seconds": dt, "raw_count": None if res is None else
                                    (len(res) if isinstance(res, list) else 1)}
        return res, results["queries"][name]

    # Q1 workspace symbols
    for name in ("WalkFs", "KernelHook", "EntityId", "text_serde"):
        t = time.time()
        res = ra.request("workspace/symbol", {"query": name})
        results["queries"]["workspace_symbol:" + name] = {
            "method": "workspace/symbol", "seconds": round(time.time() - t, 2),
            "result": [{"name": s["name"], "kind": s["kind"],
                        "container": s.get("containerName"),
                        "file": rel(s["location"]["uri"]),
                        "line": s["location"]["range"]["start"]["line"] + 1} for s in (res or [])]}

    # Q2 cross-crate `use`: definition of EntityId from rules' import
    res, meta = q("def_cross_crate_use", "textDocument/definition",
                  "crates/crpg-rules/src/hooks.rs", 13, "EntityId")
    meta["result"] = locs(res)

    # Q3 references of EntityId declaration
    ent_line = next(i for i, ln in enumerate(
        (repo / "crates/crpg-core/src/entity.rs").read_text(encoding="utf-8").splitlines(), 1)
        if ln.startswith("pub struct EntityId"))
    res, meta = q("refs_entityid", "textDocument/references",
                  "crates/crpg-core/src/entity.rs", ent_line, "EntityId",
                  {"context": {"includeDeclaration": True}})
    r = locs(res) or []
    by_crate = {}
    for x in r:
        parts = x["file"].split("/")
        k = parts[1] if parts[0] == "crates" else parts[0]
        by_crate[k] = by_crate.get(k, 0) + 1
    meta["by_crate"] = by_crate
    meta["total"] = len(r)
    meta["sample"] = r[:5]

    # Q4 trait implementations
    res, meta = q("impl_walkfs", "textDocument/implementation",
                  "crates/crpg-persist/src/walk.rs", 32, "WalkFs")
    meta["result"] = locs(res)

    # Q5 definition of a trait-method call through a generic bound
    res, meta = q("def_generic_trait_call", "textDocument/definition",
                  "crates/crpg-persist/src/walk.rs", 242, "metadata")
    meta["result"] = locs(res)
    res, meta = q("impl_generic_trait_call", "textDocument/implementation",
                  "crates/crpg-persist/src/walk.rs", 242, "metadata")
    meta["result"] = locs(res)

    # Q6 call hierarchy for the function that makes that call
    prep, meta = q("callh_prepare", "textDocument/prepareCallHierarchy",
                   "crates/crpg-persist/src/walk.rs", 241, "check_root_path")
    meta["result"] = [{"name": i["name"], "uri": rel(i["uri"])} for i in prep or []]
    if prep:
        for dirn, mth in (("outgoing", "callHierarchy/outgoingCalls"),
                          ("incoming", "callHierarchy/incomingCalls")):
            t = time.time()
            rr = ra.request(mth, {"item": prep[0]})
            key = "callh_" + dirn
            results["queries"][key] = {"method": mth, "seconds": round(time.time() - t, 2),
                                       "result": [{"name": (c.get("to") or c.get("from"))["name"],
                                                   "file": rel((c.get("to") or c.get("from"))["uri"]),
                                                   "line": (c.get("to") or c.get("from"))["range"]["start"]["line"] + 1}
                                                  for c in rr or []]}

    # Q7 closure call through `dyn FnMut`
    res, meta = q("def_dyn_fnmut_call", "textDocument/definition",
                  "crates/crpg-rules/src/derived.rs", 171, "lookup")
    meta["result"] = locs(res)
    res, meta = q("impl_dyn_fnmut_call", "textDocument/implementation",
                  "crates/crpg-rules/src/derived.rs", 171, "lookup")
    meta["result"] = locs(res)

    # Q8 macro_rules-generated impls and derives
    ra.open_file(str(repo / "crates/crpg-data/src/types.rs"))
    syms = ra.request("textDocument/documentSymbol",
                      ra.at(str(repo / "crates/crpg-data/src/types.rs"), 0, 0))
    flat = []

    def walk(ss, depth=0):
        for s in ss or []:
            flat.append((depth, s["name"], s["kind"], s["range"]["start"]["line"] + 1))
            walk(s.get("children"), depth + 1)
    walk(syms)
    results["queries"]["docsym_types_rs"] = {
        "method": "textDocument/documentSymbol", "count": len(flat),
        "impl_symbols": [f for f in flat if f[1].startswith("impl")][:20]}
    for name, file, line, tok in (("expand_macro_rules", "crates/crpg-data/src/types.rs", 147, "text_serde"),
                                  ("expand_derive", "crates/crpg-rules/src/hooks.rs", 24, "Serialize")):
        p, l, c = find(file, line, tok)
        ra.open_file(p) if p not in opened else None
        opened.add(p)
        t = time.time()
        res = ra.request("rust-analyzer/expandMacro", ra.at(p, l, c))
        results["queries"][name] = {"method": "rust-analyzer/expandMacro", "at": f"{file}:{line}",
                                    "seconds": round(time.time() - t, 2),
                                    "result": res if not isinstance(res, dict) else
                                    {"name": res.get("name"), "expansion": (res.get("expansion") or "")[:600]}}

    # Q9 definition of a macro-generated impl's method target (Digest -> impl)
    res, meta = q("impl_digest_serialize", "textDocument/implementation",
                  "crates/crpg-data/src/types.rs", 147, "Digest")
    meta["result"] = locs(res)

    # Q10 cfg(test) module and feature-gated module
    ra.open_file(str(repo / "crates/crpg-core/src/entity.rs"))
    syms = ra.request("textDocument/documentSymbol", ra.at(str(repo / "crates/crpg-core/src/entity.rs"), 0, 0))
    names = [s["name"] for s in syms or []]
    results["queries"]["docsym_core_entity_top"] = {"top_level": names, "has_tests_mod": "tests" in names}
    shell = repo / "crates/crpg-godot/src/shell.rs"
    ra.open_file(str(shell))
    syms = ra.request("textDocument/documentSymbol", ra.at(str(shell), 0, 0))
    results["queries"]["docsym_godot_shell_inactive"] = {
        "symbol_count": len(syms or []) if not isinstance(syms, dict) else syms,
        "note": "shell.rs is behind #[cfg(feature = \"engine\")], feature off"}
    ra.open_file(str(repo / "crates/crpg-godot/src/lib.rs"))
    time.sleep(8)
    inactive = {}
    for uri, diags in ra.diagnostics.items():
        if "crpg-godot" in uri:
            inactive[rel(uri)] = [{"line": d["range"]["start"]["line"] + 1, "msg": d["message"][:120],
                                   "code": d.get("code")} for d in diags][:5]
    results["queries"]["diagnostics_godot"] = inactive

    # Q11 fn-pointer alias use
    res, meta = q("def_fnptr_alias_use", "textDocument/definition",
                  "crates/crpg-rules/tests/hooks.rs", 146, "HookHandler")
    meta["result"] = locs(res)

    results["status_log_tail"] = [s for _, s in ra.status_log[-3:]]
    results["stderr_warn_count"] = len([x for x in ra.stderr_lines if "WARN" in x])
    results["stderr_error_count"] = len([x for x in ra.stderr_lines if "ERROR" in x])
    results["stderr_error_sample"] = [x[:200] for x in ra.stderr_lines if "ERROR" in x][:5]
    ra.shutdown()
    Path(out).write_text(json.dumps(results, indent=1, sort_keys=True), encoding="utf-8")
    print("wrote", out, "load_s", load_s)


if __name__ == "__main__":
    main()
