"""Unit tests for the CRPG Atlas whole-workspace analyzer (T220).

Small temporary fixtures only; never reads or indexes the live repository.
"""
import json
import sys
import tempfile
import threading
import unittest
from pathlib import Path

ANALYZER_DIR = Path(__file__).resolve().parents[1] / "analyzer"
if str(ANALYZER_DIR) not in sys.path:
    sys.path.insert(0, str(ANALYZER_DIR))

import atlas_index as ai  # noqa: E402
import lsp_client as lsp  # noqa: E402


class MarkdownLinkScanTests(unittest.TestCase):
    def test_local_target_resolution_and_scan(self):
        with tempfile.TemporaryDirectory() as td:
            repo = Path(td)
            (repo / "docs" / "architecture").mkdir(parents=True)
            (repo / "docs" / "adr").mkdir(parents=True)
            (repo / "tasks").mkdir(parents=True)
            (repo / "docs" / "adr" / "0001-one.md").write_text("# One\n", encoding="utf-8")
            (repo / "tasks" / "T001.md").write_text("# Task\n", encoding="utf-8")
            src = (
                "# Doc\n"
                "[ok](../adr/0001-one.md)\n"
                "[missing](../adr/9999-missing.md)\n"
                "[anchor](#section)\n"
                "[web](https://example.com/x.md)\n"
                "[frag](../../tasks/T001.md#part)\n"
                "[two](../../tasks/T001.md) and [task](../../tasks/T002.md)\n"
                "[esc](../../../tasks/T001.md)\n"
            )
            (repo / "docs" / "architecture" / "a.md").write_text(src, encoding="utf-8")
            links = ai.scan_markdown_links(repo, "docs/architecture/a.md")
            self.assertEqual([l["line"] for l in links], [2, 3, 6, 7, 7, 8])
            by_line = {l["line"]: l for l in links}
            self.assertEqual(by_line[2]["target"], "docs/adr/0001-one.md")
            self.assertTrue(by_line[2]["exists"])
            self.assertEqual(by_line[3]["target"], "docs/adr/9999-missing.md")
            self.assertFalse(by_line[3]["exists"])
            self.assertNotIn(4, by_line)  # anchor-only link is not a file link
            self.assertEqual(by_line[6]["href"], "../../tasks/T001.md#part")
            self.assertEqual(by_line[6]["target"], "tasks/T001.md")
            self.assertTrue(by_line[6]["exists"])
            self.assertEqual(by_line[7]["target"], "tasks/T002.md")
            self.assertFalse(by_line[7]["exists"])
            self.assertEqual(by_line[8]["target"], "../tasks/T001.md")  # escapes repo root
            self.assertFalse(by_line[8]["exists"])

    def test_local_link_target_ignores_external_and_anchor(self):
        self.assertIsNone(ai.local_link_target("tasks/T001.md", "#anchor"))
        self.assertIsNone(ai.local_link_target("tasks/T001.md", "https://example.com/a.md"))
        self.assertEqual(ai.local_link_target("docs/architecture/crpg-core.md", "../adr/0001.md#x"),
                         "docs/adr/0001.md")


class AtomicWriteTests(unittest.TestCase):
    def _schema(self, path):
        schema = {
            "type": "object",
            "required": ["ok", "nodes", "edges"],
            "additionalProperties": False,
            "properties": {
                "ok": {"const": True},
                "nodes": {"type": "array"},
                "edges": {"type": "array"},
            },
        }
        path.write_text(json.dumps(schema), encoding="utf-8")

    def test_failed_validation_leaves_old_file_untouched(self):
        with tempfile.TemporaryDirectory() as td:
            tmp = Path(td)
            schema = tmp / "schema.json"
            self._schema(schema)
            out = tmp / "graph.json"
            old = '{"old":"good"}\n'
            out.write_text(old, encoding="utf-8")
            bad = '{"ok":false,"nodes":[],"edges":[]}\n'
            errs = ai.atomic_write_validated(out, bad, schema)
            self.assertTrue(errs)
            self.assertEqual(out.read_text(encoding="utf-8"), old)
            self.assertEqual(list(tmp.glob("graph.json.*.tmp")), [])
            # malformed JSON is also a validation failure, not a crash
            errs = ai.atomic_write_validated(out, "{not json", schema)
            self.assertTrue(errs)
            self.assertEqual(out.read_text(encoding="utf-8"), old)
            self.assertEqual(list(tmp.glob("graph.json.*.tmp")), [])

    def test_success_validates_then_replaces(self):
        with tempfile.TemporaryDirectory() as td:
            tmp = Path(td)
            schema = tmp / "schema.json"
            self._schema(schema)
            out = tmp / "graph.json"
            out.write_text('{"old":1}\n', encoding="utf-8")
            good = '{"ok":true,"nodes":[],"edges":[]}\n'
            errs = ai.atomic_write_validated(out, good, schema)
            self.assertEqual(errs, [])
            self.assertEqual(out.read_text(encoding="utf-8"), good)
            self.assertEqual(list(tmp.glob("graph.json.*.tmp")), [])


class DeterministicSerializationTests(unittest.TestCase):
    def _graph(self, nodes, edges):
        return {
            "schema_version": "crpg-atlas-graph/0.2",
            "graph_revision": "sha256:" + "0" * 64,
            "snapshot": {"indexed_at": "2026-12-26T00:00:00Z", "commit": "a" * 40},
            "nodes": nodes,
            "edges": edges,
        }

    def test_same_graph_different_input_order_is_byte_identical(self):
        n1 = {"id": "file:a.rs", "kind": "file", "name": "a.rs", "path": "a.rs",
              "source_sha256": "0" * 64, "provenance": {"extractor": {"name": "x", "version": "1"}}}
        n2 = {"id": "file:b.rs", "kind": "file", "name": "b.rs", "path": "b.rs",
              "source_sha256": "0" * 64, "provenance": {"extractor": {"name": "x", "version": "1"}}}
        e1 = {"id": "contains:file:a.rs>file:b.rs", "kind": "contains", "from": "file:a.rs",
              "to": "file:b.rs", "direction": "from_to", "evidence_class": "observed_structural",
              "sources": [{"path": "b.rs", "start_line": 3, "end_line": 3},
                          {"path": "a.rs", "start_line": 1, "end_line": 1}],
              "extractor": {"name": "x", "version": "1"},
              "graph_revision": "sha256:" + "0" * 64}
        g1 = self._graph([n1, n2], [e1])
        e1_reordered = dict(e1, sources=list(reversed(e1["sources"])))
        g2 = self._graph([n2, n1], [e1_reordered])
        b1 = ai.dump_graph(g1).encode("utf-8")
        b2 = ai.dump_graph(g2).encode("utf-8")
        self.assertEqual(b1, b2)
        self.assertEqual(ai.dump_graph(g1).encode("utf-8"), b1)
        parsed = json.loads(b1)
        self.assertEqual([n["id"] for n in parsed["nodes"]], ["file:a.rs", "file:b.rs"])
        self.assertEqual(parsed["edges"][0]["sources"][0]["path"], "a.rs")
        self.assertTrue(b1.endswith(b"\n"))


class ParserAndGraphTests(unittest.TestCase):
    def test_parse_module_tree_nesting_visibility_cfg_and_ansi(self):
        text = (
            "crate demo\n"
            "\x1b[32m├── mod apply: pub(crate)\n\x1b[0m"
            "│   └── mod tests: pub(self) #[cfg(test)]\n"
            "└── mod shell: pub #[cfg(feature = \"engine\")]\n"
        )
        mods = ai.parse_module_tree(text)
        self.assertEqual([m["path"] for m in mods],
                         [["apply"], ["apply", "tests"], ["shell"]])
        self.assertEqual(mods[0]["vis"], "pub(crate)")
        self.assertEqual(mods[1]["cfg"], "#[cfg(test)]")
        self.assertEqual(mods[2]["cfg"], '#[cfg(feature = "engine")]')

    def test_graph_edge_unresolved_id_suffix_and_source_merge(self):
        g = ai.Graph()
        ex = {"name": "x", "version": "1"}
        e = g.edge("imports", "module:a#m", None, "unknown_or_unresolved", ex,
                   sources=[ai.span("a.rs", 2)], unresolved={"reason": "r", "candidates": []},
                   id_suffix="@a.rs:2")
        self.assertEqual(e["id"], "imports:module:a#m>unresolved@a.rs:2")
        self.assertIn("sources", e)
        self.assertNotIn("no_source_reason", e)
        self.assertEqual(e["unresolved"]["reason"], "r")

    def test_manifest_line_finds_dependency_tables(self):
        with tempfile.TemporaryDirectory() as td:
            repo = Path(td)
            (repo / "Cargo.toml").write_text(
                "[dependencies]\nserde = \"1\"\nfoo = { path = \"../foo\" }\n\n"
                "[dev-dependencies]\nproptest.workspace = true\n", encoding="utf-8")
            at = ai.Atlas(repo, repo / "target" / "atlas", repo / ".atlas" / "raw")
            self.assertEqual(at.manifest_line("Cargo.toml", "serde", None, None), 2)
            self.assertEqual(at.manifest_line("Cargo.toml", "foo", "normal", None), 3)
            self.assertEqual(at.manifest_line("Cargo.toml", "proptest", "dev", None), 6)
            self.assertIsNone(at.manifest_line("Cargo.toml", "missing", None, None))


class VisibilityAndPathAttrTests(unittest.TestCase):
    def test_vis_of_reads_pub_pubrestricted_and_private(self):
        with tempfile.TemporaryDirectory() as td:
            repo = Path(td)
            src = (
                "pub struct A;\n"
                "pub(crate) struct B;\n"
                "struct C;\n"
                "#[derive(Debug)]\npub enum D {}\n"
                "  pub   fn e() {}\n"
            )
            (repo / "a.rs").write_text(src, encoding="utf-8")
            at = ai.Atlas(repo, repo / "target", repo / ".atlas")
            self.assertEqual(at.vis_of("a.rs", 1), "pub")
            self.assertEqual(at.vis_of("a.rs", 2), "pub(crate)")
            self.assertEqual(at.vis_of("a.rs", 3), "private")
            self.assertEqual(at.vis_of("a.rs", 5), "pub")  # derive attribute on line 4
            self.assertEqual(at.vis_of("a.rs", 6), "pub")

    def test_path_attr_targets_are_surfaced(self):
        with tempfile.TemporaryDirectory() as td:
            repo = Path(td)
            (repo / "crates" / "demo" / "src").mkdir(parents=True)
            (repo / "crates" / "demo" / "src" / "lib.rs").write_text(
                '#[path = "core/v4/tests/a.rs"]\nmod tests_a;\n'
                '#[cfg(test)]\n#[path = "core/v4/tests/b.rs"]\nmod tests_b;\n',
                encoding="utf-8")
            at = ai.Atlas(repo, repo / "target", repo / ".atlas")
            at.crate_dirs = {"demo": "crates/demo"}
            at._dir_prefixes = [("crates/demo/", "demo")]
            self.assertEqual(at.path_attr_targets("demo"),
                             ["core/v4/tests/a.rs", "core/v4/tests/b.rs"])


class PathAttrOrphanTests(unittest.TestCase):
    def test_path_attr_resolved_resolves_relative_and_dedupes(self):
        with tempfile.TemporaryDirectory() as td:
            repo = Path(td)
            src = repo / "crates" / "demo" / "src"
            (src / "combat").mkdir(parents=True)
            (src / "combat" / "tests.rs").write_text(
                '#[path = "../../tests/support/mod.rs"]\nmod support;\n', encoding="utf-8")
            (src / "lib.rs").write_text(
                '#[path = "core/v4/tests/a.rs"]\nmod tests_a;\n', encoding="utf-8")
            (src / "more.rs").write_text(
                '#[path = "core/v4/tests/a.rs"]\nmod tests_a_again;\n', encoding="utf-8")
            at = ai.Atlas(repo, repo / "target", repo / ".atlas")
            at.crate_dirs = {"demo": "crates/demo"}
            self.assertEqual(
                at.path_attr_resolved("demo"),
                ["crates/demo/src/core/v4/tests/a.rs",
                 "crates/demo/tests/support/mod.rs"])

    def _orphan_atlas(self, td, path_attr_src, orphan_paths):
        repo = Path(td)
        src = repo / "crates" / "demo" / "src"
        (src / "combat").mkdir(parents=True)
        (src / "lib.rs").write_text("", encoding="utf-8")
        if path_attr_src:
            (src / "combat" / "tests.rs").write_text(path_attr_src, encoding="utf-8")
        at = ai.Atlas(repo, repo / "target", repo / ".atlas")
        at.member_names = {"demo"}
        at.crate_dirs = {"demo": "crates/demo"}
        at._dir_prefixes = [("crates/demo/", "demo")]
        at.features_for = lambda crate: []
        at.crate_targets = lambda crate: [
            ("lib", "demo", "crates/demo/src/lib.rs"),
            ("bin", "one", "crates/demo/src/bin/one.rs"),
            ("bin", "two", "crates/demo/src/bin/two.rs"),
        ]
        at.crate_modules = {}
        at.orphans = lambda crate, target_flag, features=None: (
            len(orphan_paths), list(orphan_paths))
        return at

    def test_check_orphans_mod_rs_target_explains_children(self):
        with tempfile.TemporaryDirectory() as td:
            orphan = "crates/demo/tests/support/history_schedule.rs"
            at = self._orphan_atlas(
                td, '#[path = "../../tests/support/mod.rs"]\nmod support;\n', [orphan])
            at.check_orphans()
            check = at.checks[-1]
            self.assertEqual(check["result"], "pass")
            self.assertIn("unexplained: 0", check["detail"])
            self.assertIn("demo:lib:demo=1", check["detail"])
            self.assertIn("demo:bin:one=1", check["detail"])
            self.assertIn("demo:bin:two=1", check["detail"])

    def test_check_orphans_exact_resolved_path_attr_target_is_explained(self):
        with tempfile.TemporaryDirectory() as td:
            orphan = "crates/demo/tests/support/mod.rs"
            at = self._orphan_atlas(
                td, '#[path = "../../tests/support/mod.rs"]\nmod support;\n', [orphan])
            at.check_orphans()
            check = at.checks[-1]
            self.assertEqual(check["result"], "pass")
            self.assertIn("unexplained: 0", check["detail"])

    def test_check_orphans_without_path_attr_lists_unexplained_once(self):
        with tempfile.TemporaryDirectory() as td:
            orphan = "crates/demo/tests/support/history_schedule.rs"
            at = self._orphan_atlas(td, "", [orphan])
            at.check_orphans()
            check = at.checks[-1]
            self.assertEqual(check["result"], "fail")
            self.assertIn("unexplained: 1", check["detail"])
            self.assertEqual(check["detail"].count(orphan), 1)

    def test_check_orphans_mod_rs_target_does_not_explain_sibling_dir(self):
        with tempfile.TemporaryDirectory() as td:
            orphan = "crates/demo/tests/sibling/other.rs"
            at = self._orphan_atlas(
                td, '#[path = "../../tests/support/mod.rs"]\nmod support;\n', [orphan])
            at.check_orphans()
            check = at.checks[-1]
            self.assertEqual(check["result"], "fail")
            self.assertIn("unexplained: 1", check["detail"])
            self.assertEqual(check["detail"].count(orphan), 1)


class DocsScanGraphTests(unittest.TestCase):
    def _fixture(self, td):
        repo = Path(td)
        for d in ("docs/architecture", "docs/adr", "tasks"):
            (repo / d).mkdir(parents=True, exist_ok=True)
        (repo / "docs" / "adr" / "0008-event-ownership.md").write_text(
            "# Event ownership\n", encoding="utf-8")
        (repo / "tasks" / "T014.md").write_text("# Task\n", encoding="utf-8")
        (repo / "docs" / "architecture" / "demo.md").write_text(
            "# Demo\n"
            "Owned per [ADR-0008](../adr/0008-event-ownership.md).\n"
            "Implemented in [T014](../../tasks/T014.md).\n"
            "See [missing](../adr/9999-nope.md) and [other](../../docs/other.md).\n",
            encoding="utf-8")
        at = ai.Atlas(repo, repo / "target" / "atlas", repo / ".atlas" / "raw")
        at.member_names = set()
        at.crate_dirs = {}
        at._dir_prefixes = []
        return at

    def test_documented_by_decided_by_and_broken_links(self):
        with tempfile.TemporaryDirectory() as td:
            at = self._fixture(td)
            at.build_docs_all()
            kinds = sorted(e["kind"] for e in at.g.edges.values())
            self.assertEqual(kinds, ["decided_by", "documented_by", "documented_by"])
            decided = [e for e in at.g.edges.values() if e["kind"] == "decided_by"]
            self.assertEqual(decided[0]["from"], "document:docs/architecture/demo.md")
            self.assertEqual(decided[0]["to"], "adr:docs/adr/0008-event-ownership.md")
            self.assertEqual(decided[0]["evidence_class"], "documented")
            self.assertEqual(decided[0]["sources"],
                             [{"path": "docs/architecture/demo.md", "start_line": 2,
                               "end_line": 2}])
            tasks = [e for e in at.g.edges.values()
                     if e["kind"] == "documented_by" and e["to"]]
            self.assertEqual(tasks[0]["to"], "task:tasks/T014.md")
            broken = [e for e in at.g.edges.values()
                      if e["kind"] == "documented_by" and e["to"] is None]
            self.assertEqual(len(broken), 1)  # one line anchor, both targets kept
            for e in broken:
                self.assertEqual(e["evidence_class"], "unknown_or_unresolved")
                self.assertIn("unresolved", e)
                self.assertIn("docs/adr/9999-nope.md", e["unresolved"]["reason"])
                self.assertIn("docs/other.md", e["unresolved"]["reason"])
                self.assertTrue(e["id"].endswith(
                    "@" + e["sources"][0]["path"] + ":" + str(e["sources"][0]["start_line"])))
            self.assertEqual(at.g.broken_doc_links, 2)
            for e in at.g.edges.values():
                self.assertNotEqual(e["kind"], "references")  # Phase 3 only
                self.assertEqual(("sources" in e) + ("no_source_reason" in e), 1)

    def test_doc_nodes_for_adr_task_and_document_kinds(self):
        with tempfile.TemporaryDirectory() as td:
            at = self._fixture(td)
            at.build_docs_all()
            kinds = {n["id"]: n["kind"] for n in at.g.nodes.values()}
            self.assertEqual(kinds["adr:docs/adr/0008-event-ownership.md"], "adr")
            self.assertEqual(kinds["task:tasks/T014.md"], "task")
            self.assertEqual(kinds["document:docs/architecture/demo.md"], "document")
            self.assertEqual(at.g.nodes["adr:docs/adr/0008-event-ownership.md"]["name"],
                             "Event ownership")
            self.assertIn("source_sha256", at.g.nodes["task:tasks/T014.md"])


class UnresolvedImportTests(unittest.TestCase):
    def test_unresolved_import_edge_shape(self):
        with tempfile.TemporaryDirectory() as td:
            repo = Path(td)
            at = ai.Atlas(repo, repo / "target" / "atlas", repo / ".atlas" / "raw")
            at.versions = {"rust-analyzer": "1.98.0"}
            at.add_unresolved_import("module:crates/d/src/lib.rs#d", "crates/d/src/lib.rs",
                                     7, "tok", "timeout: no reply to textDocument/definition "
                                              "within 600s")
            e = at.g.edges["imports:module:crates/d/src/lib.rs#d>unresolved@crates/d/src/lib.rs:7"]
            self.assertIsNone(e["to"])
            self.assertEqual(e["evidence_class"], "unknown_or_unresolved")
            self.assertIn("timeout", e["unresolved"]["reason"])
            self.assertEqual(e["unresolved"]["candidates"], [])
            self.assertEqual(e["sources"],
                             [{"path": "crates/d/src/lib.rs", "start_line": 7, "end_line": 7}])
            self.assertNotIn("no_source_reason", e)
            self.assertEqual(e["attrs"]["cargo_arc_symbol"], "tok")
            self.assertEqual(e["direction"], "from_to")
            self.assertEqual(e["graph_revision"], "")


class LspClientTests(unittest.TestCase):
    def _bare_client(self):
        ra = lsp.RustAnalyzer.__new__(lsp.RustAnalyzer)
        ra.next_id = 1
        ra.lock = threading.Lock()
        ra.pending = {}
        ra.sent = []
        ra._send = lambda obj: ra.sent.append(obj)
        return ra

    def test_request_timeout_becomes_error_marker(self):
        ra = self._bare_client()
        res = ra.request("textDocument/definition", {}, timeout=0.05)
        self.assertIn("__error__", res)
        self.assertIn("timeout", res["__error__"])
        self.assertEqual(ra.pending, {})  # nothing left hanging
        self.assertEqual(len(ra.sent), 1)

    def test_request_error_response_becomes_error_marker(self):
        ra = self._bare_client()
        out = {}

        def reply(obj):
            ra.sent.append(obj)
            with ra.lock:
                q = ra.pending.get(obj["id"])
            if q is not None:
                q.put({"jsonrpc": "2.0", "id": obj["id"],
                       "error": {"code": -32603, "message": "boom"}})

        ra._send = reply
        res = ra.request("textDocument/definition", {}, timeout=5)
        self.assertIn("__error__", res)
        self.assertIn("boom", str(res["__error__"]))

    def test_schema_contract_constants(self):
        self.assertEqual(ai.SCHEMA_VERSION, "crpg-atlas-graph/0.2")
        self.assertEqual(ai.MAX_TESTS_PER_SYMBOL, 8)  # tested_by cap, not coverage


if __name__ == "__main__":
    unittest.main()
