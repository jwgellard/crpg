#!/usr/bin/env python3
"""Tests for tools/crpg-atlas/atlas.py (T221)."""

from __future__ import annotations

import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
ATLAS = ROOT / "tools" / "crpg-atlas" / "atlas.py"
SAMPLE = ROOT / "docs" / "architecture-explorer" / "sample-graph.json"
FIXTURE = Path(__file__).resolve().parent / "fixtures" / "edge_cases.json"

TOP_KEYS = {"graph", "command", "query", "results", "truncated"}
GRAPH_KEYS = {"schema_version", "commit", "indexed_at", "fresh", "stale_reason"}
NODE_KEYS = {"id", "kind", "name", "path", "span"}
EDGE_KEYS = {
    "id",
    "kind",
    "from",
    "to",
    "evidence_class",
    "extractor",
    "sources",
    "no_source_reason",
}


def run_raw(args: list[str], cwd: Path | None = None) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [sys.executable, str(ATLAS), *args],
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        cwd=str(cwd or ROOT),
    )


def run_atlas(
    args: list[str],
    graph: Path | None = None,
    repo: Path | None = None,
    cwd: Path | None = None,
) -> subprocess.CompletedProcess[str]:
    prefix: list[str] = []
    if graph is not None:
        prefix.extend(["--graph", str(graph)])
    if repo is not None:
        prefix.extend(["--repo", str(repo)])
    return run_raw(prefix + args, cwd=cwd)


def run_sample(args: list[str]) -> subprocess.CompletedProcess[str]:
    return run_atlas(args, graph=SAMPLE)


def body_lines(proc: subprocess.CompletedProcess[str]) -> list[str]:
    lines = proc.stdout.splitlines()
    if lines and lines[0].startswith("STALE"):
        lines = lines[1:]
    return lines


def json_doc(proc: subprocess.CompletedProcess[str]) -> dict:
    return json.loads(proc.stdout)


def has_confidence_key(value: object) -> bool:
    if isinstance(value, dict):
        for key, item in value.items():
            if "confidence" in str(key).lower():
                return True
            if has_confidence_key(item):
                return True
    elif isinstance(value, list):
        for item in value:
            if has_confidence_key(item):
                return True
    return False


def git(repo: Path, *args: str) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        ["git", "-C", str(repo), *args],
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
    )


def must_git(repo: Path, *args: str) -> str:
    result = git(repo, *args)
    if result.returncode != 0:
        raise AssertionError(f"git {' '.join(args)} failed: {result.stderr}")
    return result.stdout.strip()


def init_repo(repo: Path) -> str:
    must_git(repo, "init", "-q")
    must_git(repo, "config", "user.email", "test@example.com")
    must_git(repo, "config", "user.name", "Test User")
    must_git(repo, "config", "commit.gpgsign", "false")
    return ""


def commit_all(repo: Path, message: str) -> str:
    must_git(repo, "add", "-A")
    must_git(repo, "commit", "-q", "-m", message)
    return must_git(repo, "rev-parse", "HEAD")


def load_fixture_with_commit(commit: str, indexed_at: str | None = None) -> dict:
    graph = json.loads(FIXTURE.read_text(encoding="utf-8"))
    graph["snapshot"]["commit"] = commit
    if indexed_at is not None:
        graph["snapshot"]["indexed_at"] = indexed_at
    return graph


def write_temp_graph(directory: Path, graph: dict, name: str = "graph.json") -> Path:
    path = directory / name
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(graph), encoding="utf-8")
    return path


class TestGraphLoading(unittest.TestCase):
    def test_missing_graph_exits_2_with_hint(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            missing = Path(tmp) / "nope.json"
            proc = run_atlas(["status"], graph=missing)
            self.assertEqual(proc.returncode, 2)
            combined = proc.stdout + proc.stderr
            self.assertIn("atlas_index.py", combined)
            self.assertEqual(len(proc.stderr.strip().splitlines()), 1)

    def test_malformed_graph_exits_2_with_hint(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            broken = Path(tmp) / "broken.json"
            broken.write_text("{not json", encoding="utf-8")
            proc = run_atlas(["status"], graph=broken)
            self.assertEqual(proc.returncode, 2)
            self.assertIn("atlas_index.py", proc.stderr)

    def test_unsupported_schema_version_exits_2(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            graph = load_fixture_with_commit("0" * 40)
            graph["schema_version"] = "crpg-atlas-graph/1.0"
            path = write_temp_graph(Path(tmp), graph)
            proc = run_atlas(["status"], graph=path)
            self.assertEqual(proc.returncode, 2)
            self.assertIn("atlas_index.py", proc.stderr)

    def test_accepts_any_0_star_schema_and_ignores_unknown_fields(self) -> None:
        proc = run_atlas(["status", "--json"], graph=FIXTURE)
        self.assertEqual(proc.returncode, 0)
        doc = json_doc(proc)
        self.assertEqual(doc["graph"]["schema_version"], "crpg-atlas-graph/0.9")
        self.assertEqual(set(doc.keys()), TOP_KEYS)
        self.assertEqual(set(doc["graph"].keys()), GRAPH_KEYS)

    def test_default_graph_path_is_repo_dot_atlas(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp)
            init_repo(repo)
            (repo / "x.rs").write_text("fn x() {}\n", encoding="utf-8")
            commit = commit_all(repo, "init")
            graph_path = repo / ".atlas" / "graph.json"
            graph_path.parent.mkdir()
            graph_path.write_text(json.dumps(load_fixture_with_commit(commit)), encoding="utf-8")
            proc = run_atlas(["status"], repo=repo)
            self.assertEqual(proc.returncode, 0)
            self.assertTrue(proc.stdout.splitlines()[0].startswith("FRESH"))

    def test_usage_error_bad_repo_and_missing_command_exit_2(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            proc = run_atlas(["status"], graph=FIXTURE, repo=Path(tmp) / "missing")
            self.assertEqual(proc.returncode, 2)
        proc = run_raw([])
        self.assertEqual(proc.returncode, 2)
        proc = run_sample(["not-a-command"])
        self.assertEqual(proc.returncode, 2)


class TestFreshness(unittest.TestCase):
    def _make_repo(self, tmp: str) -> tuple[Path, str]:
        repo = Path(tmp) / "repo"
        repo.mkdir()
        init_repo(repo)
        (repo / "a.rs").write_text("fn a() {}\n", encoding="utf-8")
        (repo / "b.rs").write_text("fn b() {}\n", encoding="utf-8")
        (repo / "Cargo.toml").write_text("[package]\nname = \"a\"\n", encoding="utf-8")
        (repo / "README.md").write_text("# readme\n", encoding="utf-8")
        (repo / "notes.txt").write_text("not tracked as source\n", encoding="utf-8")
        (repo / "src").mkdir()
        (repo / "src" / "big.rs").write_text(
            "".join(f"line {index}\n" for index in range(1, 31)), encoding="utf-8"
        )
        commit = commit_all(repo, "initial")
        return repo, commit

    def test_fresh_graph_against_head(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            repo, commit = self._make_repo(tmp)
            graph_path = Path(tmp) / "graph.json"
            write_temp_graph(Path(tmp), load_fixture_with_commit(commit))
            proc = run_atlas(["status"], graph=graph_path, repo=repo)
            self.assertEqual(proc.returncode, 0)
            self.assertTrue(proc.stdout.splitlines()[0].startswith("FRESH"))
            doc = json_doc(run_atlas(["status", "--json"], graph=graph_path, repo=repo))
            self.assertTrue(doc["graph"]["fresh"])
            self.assertIsNone(doc["graph"]["stale_reason"])
            self.assertEqual(doc["results"][0]["changed_file_count"], 0)
            # Fresh commands have no STALE prefix and --strict still exits 0.
            where = run_atlas(["--strict", "where", "foo"], graph=graph_path, repo=repo)
            self.assertEqual(where.returncode, 0)
            self.assertTrue(where.stdout.startswith("WHERE"))

    def test_stale_by_commit_counts_only_rs_cargo_md_and_working_tree(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            repo, commit = self._make_repo(tmp)
            (repo / "a.rs").write_text("fn a() { let x = 1; }\n", encoding="utf-8")
            (repo / "Cargo.toml").write_text("[package]\nname = \"b\"\n", encoding="utf-8")
            (repo / "README.md").write_text("# readme changed\n", encoding="utf-8")
            (repo / "notes.txt").write_text("changed but irrelevant\n", encoding="utf-8")
            commit_all(repo, "second")
            # Working-tree change not committed is covered by git diff <commit>.
            (repo / "b.rs").write_text("fn b() { let y = 2; }\n", encoding="utf-8")
            graph_path = Path(tmp) / "graph.json"
            write_temp_graph(Path(tmp), load_fixture_with_commit(commit))
            proc = run_atlas(["status"], graph=graph_path, repo=repo)
            self.assertEqual(proc.returncode, 0)
            lines = proc.stdout.splitlines()
            self.assertTrue(lines[0].startswith("STALE"))
            self.assertIn("4 changed file(s)", lines[0])
            self.assertIn("a.rs", proc.stdout)
            self.assertIn("Cargo.toml", proc.stdout)
            self.assertIn("README.md", proc.stdout)
            self.assertIn("b.rs", proc.stdout)
            self.assertNotIn("notes.txt", proc.stdout)
            doc = json_doc(run_atlas(["status", "--json"], graph=graph_path, repo=repo))
            self.assertFalse(doc["graph"]["fresh"])
            self.assertIsNotNone(doc["graph"]["stale_reason"])
            result = doc["results"][0]
            self.assertEqual(result["changed_file_count"], 4)
            self.assertEqual(
                result["changed_files"], ["Cargo.toml", "README.md", "a.rs", "b.rs"]
            )
            self.assertFalse(doc["truncated"])
            # Normal stale command still exits 0; --strict exits 1 after printing.
            where = run_atlas(["where", "foo"], graph=graph_path, repo=repo)
            self.assertEqual(where.returncode, 0)
            self.assertTrue(where.stdout.splitlines()[0].startswith("STALE"))
            self.assertIn("WHERE foo", where.stdout)
            strict = run_atlas(["--strict", "where", "foo"], graph=graph_path, repo=repo)
            self.assertEqual(strict.returncode, 1)
            self.assertTrue(strict.stdout.splitlines()[0].startswith("STALE"))
            self.assertIn("WHERE foo", strict.stdout)

    def test_unknown_commit_is_stale_with_reason(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            repo, _ = self._make_repo(tmp)
            graph_path = Path(tmp) / "graph.json"
            write_temp_graph(Path(tmp), load_fixture_with_commit("f" * 40))
            proc = run_atlas(["status"], graph=graph_path, repo=repo)
            self.assertEqual(proc.returncode, 0)
            self.assertTrue(proc.stdout.splitlines()[0].startswith("STALE"))
            self.assertIn("unknown to git", proc.stdout.splitlines()[0])
            doc = json_doc(run_atlas(["status", "--json"], graph=graph_path, repo=repo))
            self.assertFalse(doc["graph"]["fresh"])
            self.assertIn("unknown", doc["graph"]["stale_reason"])
            self.assertEqual(doc["results"][0]["changed_file_count"], 0)
            strict = run_atlas(["--strict", "status"], graph=graph_path, repo=repo)
            self.assertEqual(strict.returncode, 1)
            self.assertTrue(strict.stdout.startswith("STALE"))

    def test_changed_file_list_is_capped(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp) / "repo"
            repo.mkdir()
            init_repo(repo)
            for index in range(12):
                (repo / f"f{index:02d}.rs").write_text("fn x() {}\n", encoding="utf-8")
            commit = commit_all(repo, "init 12")
            for index in range(12):
                (repo / f"f{index:02d}.rs").write_text("fn x() { let a = 1; }\n", encoding="utf-8")
            commit_all(repo, "change 12")
            graph_path = Path(tmp) / "graph.json"
            write_temp_graph(Path(tmp), load_fixture_with_commit(commit))
            proc = run_atlas(["status"], graph=graph_path, repo=repo)
            self.assertEqual(proc.returncode, 0)
            self.assertIn("12 changed file(s)", proc.stdout.splitlines()[0])
            self.assertIn("+2 more", proc.stdout)
            doc = json_doc(run_atlas(["status", "--json"], graph=graph_path, repo=repo))
            self.assertTrue(doc["truncated"])
            self.assertEqual(doc["results"][0]["changed_file_count"], 12)
            self.assertEqual(len(doc["results"][0]["changed_files"]), 10)


class TestSampleCommands(unittest.TestCase):
    def test_sample_is_read_only(self) -> None:
        before = SAMPLE.read_bytes()
        before_mtime = SAMPLE.stat().st_mtime_ns
        for args in (
            ["status"],
            ["where", "dice"],
            ["deps", "crpg-rules"],
            ["tests", "crpg-rules"],
            ["why", "crpg-rules"],
        ):
            self.assertIn(run_sample(args).returncode, (0, 1))
        self.assertEqual(SAMPLE.read_bytes(), before)
        self.assertEqual(SAMPLE.stat().st_mtime_ns, before_mtime)

    def test_status_text_and_json(self) -> None:
        proc = run_sample(["status"])
        self.assertEqual(proc.returncode, 0)
        self.assertIn("crpg-atlas-graph/0.1", proc.stdout)
        self.assertIn("8c9e0899c9414b96723169a36bd03d020c221898", proc.stdout)
        self.assertIn("2026-12-26T07:00:00Z", proc.stdout)
        self.assertIn("nodes: 214", proc.stdout)
        self.assertIn("symbol=104", proc.stdout)
        self.assertIn("edges: 428", proc.stdout)
        self.assertIn("imports=144", proc.stdout)
        doc = json_doc(run_sample(["status", "--json"]))
        self.assertEqual(set(doc.keys()), TOP_KEYS)
        self.assertEqual(set(doc["graph"].keys()), GRAPH_KEYS)
        result = doc["results"][0]
        self.assertEqual(result["nodes"]["symbol"], 104)
        self.assertEqual(result["edges"]["imports"], 144)

    def test_where_dice_ranking_truncation_and_full(self) -> None:
        proc = run_sample(["where", "dice"])
        self.assertEqual(proc.returncode, 0)
        body = body_lines(proc)
        self.assertTrue(body[0].startswith("WHERE dice:"))
        self.assertIn("module dice", body[1])
        self.assertIn("module:crates/crpg-rules/src/dice.rs#crpg_rules::dice", body[1])
        self.assertIn("crates/crpg-rules/src/dice.rs:1", body[1])
        self.assertIn("file dice.rs", body[2])
        doc = json_doc(run_sample(["where", "dice", "--json"]))
        self.assertEqual(set(doc.keys()), TOP_KEYS)
        self.assertEqual(doc["command"], "where")
        self.assertEqual(doc["query"], "dice")
        self.assertTrue(doc["truncated"])
        self.assertEqual(len(doc["results"]), 10)
        for result in doc["results"]:
            self.assertEqual(set(result.keys()), NODE_KEYS)
        self.assertEqual(doc["results"][0]["kind"], "module")
        self.assertEqual(doc["results"][0]["name"], "dice")
        self.assertEqual(doc["results"][1]["kind"], "file")

        full = json_doc(run_sample(["where", "dice", "--full", "--json"]))
        self.assertFalse(full["truncated"])
        self.assertGreater(len(full["results"]), 10)
        full_text = body_lines(run_sample(["where", "dice", "--full"]))
        self.assertEqual(len(full_text), 1 + len(full["results"]))

    def test_where_no_match_exits_1(self) -> None:
        proc = run_sample(["where", "zzzz-no-such-node"])
        self.assertEqual(proc.returncode, 1)
        self.assertIn("NOT FOUND", proc.stdout)
        doc = json_doc(run_sample(["where", "zzzz-no-such-node", "--json"]))
        self.assertEqual(doc["results"], [])
        self.assertFalse(doc["truncated"])

    def test_where_node_summary_handles_package_without_path(self) -> None:
        proc = run_sample(["where", "serde", "--json"])
        self.assertEqual(proc.returncode, 0)
        doc = json_doc(proc)
        package = next(
            result for result in doc["results"] if result["kind"] == "package"
        )
        self.assertIsNone(package["path"])
        self.assertIsNone(package["span"])

    def test_deps_crpg_rules_groups_and_kind_filter(self) -> None:
        proc = run_sample(["deps", "crpg-rules"])
        self.assertEqual(proc.returncode, 0)
        body = body_lines(proc)
        self.assertTrue(body[0].startswith("DEPS crpg-rules"))
        text = proc.stdout
        self.assertIn("dependencies (out):", text)
        self.assertIn("dependants (in):", text)
        self.assertIn("depends_on (5):", text)
        self.assertIn("contains: 12 children", text)
        self.assertIn("file=11", text)
        self.assertIn("module=1", text)
        self.assertIn("crpg-core [crate:crates/crpg-core/Cargo.toml#crpg-core]", text)
        self.assertIn("[observed_structural]", text)
        self.assertIn("crates/crpg-rules/Cargo.toml:", text)
        self.assertIn("crpg-edit", text)
        self.assertIn("no line states it", text)

        doc = json_doc(run_sample(["deps", "crpg-rules", "--json"]))
        self.assertEqual(doc["command"], "deps")
        self.assertEqual(doc["query"], "crpg-rules")
        self.assertFalse(doc["truncated"])
        self.assertFalse(has_confidence_key(doc))
        self.assertGreater(len(doc["results"]), 0)
        for result in doc["results"]:
            self.assertTrue(EDGE_KEYS.issubset(result.keys()))
            self.assertEqual(set(result["extractor"].keys()), {"name", "version"})
            self.assertIsInstance(result["sources"], list)
        kinds = {result["kind"] for result in doc["results"]}
        self.assertIn("depends_on", kinds)
        self.assertIn("contains", kinds)
        self.assertIn("decided_by", kinds)

        filtered = json_doc(run_sample(["deps", "crpg-rules", "--kind", "depends_on", "--json"]))
        self.assertTrue(filtered["results"])
        self.assertTrue(all(item["kind"] == "depends_on" for item in filtered["results"]))
        self.assertEqual(len(filtered["results"]), 8)
        filtered_text = run_sample(["deps", "crpg-rules", "--kind", "depends_on"])
        self.assertNotIn("decided_by", filtered_text.stdout)
        self.assertIn("depends_on", filtered_text.stdout)

        empty = run_sample(["deps", "crpg-rules", "--kind", "no_such_kind"])
        self.assertEqual(empty.returncode, 0)
        empty_json = json_doc(run_sample(["deps", "crpg-rules", "--kind", "no_such_kind", "--json"]))
        self.assertEqual(empty_json["results"], [])

    def test_deps_to_null_unresolved_edge(self) -> None:
        node_id = "symbol:crates/crpg-rules/src/derived.rs#crpg_rules::derived::eval_expr"
        edge_id = (
            "references:symbol:crates/crpg-rules/src/derived.rs#crpg_rules::derived::eval_expr"
            ">unresolved@crates/crpg-rules/src/derived.rs:171"
        )
        proc = run_sample(["deps", node_id, "--kind", "references"])
        self.assertEqual(proc.returncode, 0)
        self.assertIn("(unresolved target)", proc.stdout)
        self.assertIn("unknown_or_unresolved", proc.stdout)
        self.assertIn("crates/crpg-rules/src/derived.rs:171", proc.stdout)
        doc = json_doc(run_sample(["deps", node_id, "--kind", "references", "--json"]))
        self.assertEqual(len(doc["results"]), 1)
        result = doc["results"][0]
        self.assertIsNone(result["to"])
        self.assertEqual(result["id"], edge_id)
        self.assertEqual(result["evidence_class"], "unknown_or_unresolved")
        self.assertIsNone(result["no_source_reason"])
        self.assertEqual(result["sources"][0]["path"], "crates/crpg-rules/src/derived.rs")

    def test_deps_empty_answer_exits_0(self) -> None:
        node = "crate:crates/crpg-contracts/Cargo.toml#crpg-contracts"
        proc = run_sample(["deps", node])
        self.assertEqual(proc.returncode, 0)
        self.assertIn("none", proc.stdout)
        doc = json_doc(run_sample(["deps", node, "--json"]))
        self.assertEqual(doc["results"], [])

    def test_node_not_found_exits_1(self) -> None:
        proc = run_sample(["deps", "zzzz-no-such-node"])
        self.assertEqual(proc.returncode, 1)
        self.assertIn("NOT FOUND", proc.stdout)
        doc = json_doc(run_sample(["deps", "zzzz-no-such-node", "--json"]))
        self.assertEqual(doc["results"], [])

    def test_tests_crate_transitive_contains_and_caveat(self) -> None:
        proc = run_sample(["tests", "crpg-rules"])
        self.assertEqual(proc.returncode, 0)
        body = body_lines(proc)
        self.assertTrue(body[0].startswith("TESTS crpg-rules"))
        self.assertIn("not line or branch coverage", body[1])
        self.assertIn("crates/crpg-rules/tests/hooks.rs:", proc.stdout)
        self.assertIn("crates/crpg-rules/tests/audit_gaps.rs:", proc.stdout)
        doc = json_doc(run_sample(["tests", "crpg-rules", "--json"]))
        self.assertEqual(doc["command"], "tests")
        self.assertEqual(len(doc["results"]), 11)
        for result in doc["results"]:
            self.assertTrue(EDGE_KEYS.issubset(result.keys()))
            self.assertEqual(result["kind"], "tested_by")
            self.assertTrue(result["id"].startswith("tested_by:"))

    def test_tests_single_symbol_and_empty_answer_always_prints_caveat(self) -> None:
        symbol = "symbol:crates/crpg-rules/src/hooks.rs#crpg_rules::hooks::HookHandler"
        proc = run_sample(["tests", symbol])
        self.assertEqual(proc.returncode, 0)
        self.assertIn("not line or branch coverage", proc.stdout)
        self.assertIn("hooks::direct_handlers_return_ordered_proposals_or_errors", proc.stdout)
        doc = json_doc(run_sample(["tests", symbol, "--json"]))
        self.assertEqual(len(doc["results"]), 2)

        empty = run_sample(["tests", "package:crates.io/serde#serde@1.0.230"])
        self.assertEqual(empty.returncode, 0)
        self.assertIn("not line or branch coverage", empty.stdout)
        self.assertIn("0 tested_by edge(s)", empty.stdout)
        empty_doc = json_doc(run_sample(["tests", "package:crates.io/serde#serde@1.0.230", "--json"]))
        self.assertEqual(empty_doc["results"], [])

    def test_why_direct_and_inherited_from_ancestor(self) -> None:
        crate = "crate:crates/crpg-rules/Cargo.toml#crpg-rules"
        direct = run_sample(["why", "crpg-rules"])
        self.assertEqual(direct.returncode, 0)
        self.assertIn("decided_by", direct.stdout)
        self.assertIn("documented_by", direct.stdout)
        self.assertIn("direct", direct.stdout)
        direct_doc = json_doc(run_sample(["why", crate, "--json"]))
        self.assertEqual(len(direct_doc["results"]), 8)
        self.assertTrue(all(item["inherited_from"] is None for item in direct_doc["results"]))

        module = "module:crates/crpg-rules/src/hooks.rs#crpg_rules::hooks"
        inherited = run_sample(["why", module])
        self.assertEqual(inherited.returncode, 0)
        self.assertIn(f"inherited from {crate}", inherited.stdout)
        inherited_doc = json_doc(run_sample(["why", module, "--json"]))
        self.assertEqual(len(inherited_doc["results"]), 8)
        self.assertTrue(all(item["inherited_from"] == crate for item in inherited_doc["results"]))
        self.assertTrue(all("inherited_from" in item for item in inherited_doc["results"]))

    def test_why_empty_answer_exits_0(self) -> None:
        proc = run_sample(["why", "package:crates.io/serde#serde@1.0.230"])
        self.assertEqual(proc.returncode, 0)
        doc = json_doc(run_sample(["why", "package:crates.io/serde#serde@1.0.230", "--json"]))
        self.assertEqual(doc["results"], [])

    def test_evidence_imports_edge_every_field_and_source(self) -> None:
        graph = json.loads(SAMPLE.read_text(encoding="utf-8"))
        edge = next(item for item in graph["edges"] if item["kind"] == "imports")
        proc = run_sample(["evidence", edge["id"]])
        self.assertEqual(proc.returncode, 0)
        self.assertTrue(proc.stdout.splitlines()[1].startswith(f"EVIDENCE {edge['id']}"))
        for key in edge:
            self.assertIn(f"{key}:", proc.stdout)
        doc = json_doc(run_sample(["evidence", edge["id"], "--json"]))
        self.assertEqual(doc["command"], "evidence")
        self.assertEqual(doc["query"], edge["id"])
        self.assertEqual(len(doc["results"]), 1)
        result = doc["results"][0]
        for key, value in edge.items():
            self.assertEqual(result[key], value)
        self.assertTrue(EDGE_KEYS.issubset(result.keys()))
        self.assertIsNone(result["no_source_reason"])

        sourced = run_atlas(
            ["evidence", edge["id"], "--source"], graph=SAMPLE, repo=ROOT
        )
        self.assertEqual(sourced.returncode, 0)
        self.assertIn("use crate::error::CoreError;", sourced.stdout)
        self.assertRegex(sourced.stdout, r"source: crates/crpg-core/src/entity\.rs:13-13 \[(changed|unchanged)\]")
        sourced_doc = json_doc(
            run_atlas(["evidence", edge["id"], "--source", "--json"], graph=SAMPLE, repo=ROOT)
        )
        result = sourced_doc["results"][0]
        self.assertEqual(result["sources"], edge["sources"])
        self.assertIn("source_reads", result)
        read = result["source_reads"][0]
        self.assertEqual(read["path"], "crates/crpg-core/src/entity.rs")
        self.assertIn(read["changed"], (True, False))
        self.assertTrue(any("CoreError" in item["text"] for item in read["lines"]))

    def test_evidence_missing_edge_exits_1(self) -> None:
        proc = run_sample(["evidence", "no:such:edge"])
        self.assertEqual(proc.returncode, 1)
        self.assertIn("NOT FOUND", proc.stdout)
        doc = json_doc(run_sample(["evidence", "no:such:edge", "--json"]))
        self.assertEqual(doc["results"], [])

    def test_every_json_command_is_one_object_with_shape(self) -> None:
        commands = [
            ["status", "--json"],
            ["where", "dice", "--json"],
            ["deps", "crpg-rules", "--json"],
            ["tests", "crpg-rules", "--json"],
            ["why", "crpg-rules", "--json"],
        ]
        graph = json.loads(SAMPLE.read_text(encoding="utf-8"))
        edge = next(item for item in graph["edges"] if item["kind"] == "imports")
        commands.append(["evidence", edge["id"], "--json"])
        for args in commands:
            proc = run_sample(args)
            self.assertEqual(proc.returncode, 0, args)
            lines = [line for line in proc.stdout.splitlines() if line.strip()]
            self.assertEqual(len(lines), 1, args)
            doc = json.loads(lines[0])
            self.assertEqual(set(doc.keys()), TOP_KEYS)
            self.assertEqual(set(doc["graph"].keys()), GRAPH_KEYS)
            self.assertIsInstance(doc["results"], list)
            self.assertIsInstance(doc["truncated"], bool)
            self.assertFalse(has_confidence_key(doc))
            for result in doc["results"]:
                if args[0] == "where":
                    self.assertEqual(set(result.keys()), NODE_KEYS)
                elif args[0] != "status":
                    self.assertTrue(EDGE_KEYS.issubset(result.keys()))


class TestFixtureEdgeCases(unittest.TestCase):
    def test_where_ranking_tiers_and_kind_tie_break(self) -> None:
        proc = run_atlas(["where", "foo", "--json"], graph=FIXTURE)
        self.assertEqual(proc.returncode, 0)
        doc = json_doc(proc)
        names = [item["name"] for item in doc["results"]]
        self.assertEqual(names, ["foo", "foobar", "my_foo_thing", "check_foo", "f_o_o_x"])
        self.assertFalse(doc["truncated"])

        tie = json_doc(run_atlas(["where", "tie", "--json"], graph=FIXTURE))
        self.assertEqual([item["kind"] for item in tie["results"]], ["symbol", "test"])
        self.assertTrue(all(item["name"] == "tie" for item in tie["results"]))

        prefix_text = body_lines(run_atlas(["where", "foo"], graph=FIXTURE))
        self.assertTrue(prefix_text[0].startswith("WHERE foo: 5 of 5"))

    def test_ambiguous_node_resolution_lists_candidates_and_exits_1(self) -> None:
        proc = run_atlas(["deps", "dup"], graph=FIXTURE)
        self.assertEqual(proc.returncode, 1)
        self.assertIn("AMBIGUOUS dup: 2 candidates", proc.stdout)
        self.assertIn("symbol:crates/alpha/src/lib.rs#alpha::dup", proc.stdout)
        self.assertIn("symbol:crates/alpha/src/other.rs#alpha::dup", proc.stdout)
        doc = json_doc(run_atlas(["deps", "dup", "--json"], graph=FIXTURE))
        self.assertEqual(doc["command"], "deps")
        self.assertEqual(doc["query"], "dup")
        self.assertEqual(len(doc["results"]), 2)
        self.assertEqual({item["kind"] for item in doc["results"]}, {"symbol"})
        ambiguous_where = run_atlas(["where", "dup", "--json"], graph=FIXTURE)
        self.assertEqual(ambiguous_where.returncode, 0)
        self.assertEqual(len(json_doc(ambiguous_where)["results"]), 2)

    def test_exact_node_id_resolves_and_unique_text_resolves(self) -> None:
        exact = run_atlas(
            ["deps", "symbol:crates/alpha/src/other.rs#alpha::solo"], graph=FIXTURE
        )
        self.assertEqual(exact.returncode, 0)
        self.assertIn("DEPS solo", exact.stdout)
        unique = run_atlas(["deps", "solo"], graph=FIXTURE)
        self.assertEqual(unique.returncode, 0)
        doc = json_doc(run_atlas(["deps", "solo", "--json"], graph=FIXTURE))
        self.assertEqual(doc["results"], [])
        for command in ("tests", "why"):
            empty = run_atlas([command, "solo"], graph=FIXTURE)
            self.assertEqual(empty.returncode, 0)
            if command == "tests":
                self.assertIn("not line or branch coverage", empty.stdout)

    def test_fixture_tests_why_and_unresolved_edge(self) -> None:
        tests = run_atlas(["tests", "crate:crates/alpha/Cargo.toml#alpha", "--json"], graph=FIXTURE)
        self.assertEqual(tests.returncode, 0)
        test_doc = json_doc(tests)
        self.assertEqual(len(test_doc["results"]), 1)
        self.assertTrue(test_doc["results"][0]["to"].endswith("tests::check_foo"))
        tests_text = run_atlas(["tests", "crate:crates/alpha/Cargo.toml#alpha"], graph=FIXTURE)
        self.assertIn("crates/alpha/tests/a.rs:4", tests_text.stdout)
        self.assertIn("not line or branch coverage", tests_text.stdout)

        why = run_atlas(["why", "symbol:crates/alpha/src/lib.rs#alpha::foo"], graph=FIXTURE)
        self.assertEqual(why.returncode, 0)
        self.assertIn("inherited from crate:crates/alpha/Cargo.toml#alpha", why.stdout)
        why_doc = json_doc(
            run_atlas(["why", "symbol:crates/alpha/src/lib.rs#alpha::foo", "--json"], graph=FIXTURE)
        )
        self.assertEqual(len(why_doc["results"]), 2)
        self.assertTrue(
            all(
                item["inherited_from"] == "crate:crates/alpha/Cargo.toml#alpha"
                for item in why_doc["results"]
            )
        )

        edge_id = "references:symbol:crates/alpha/src/lib.rs#alpha::foo>unresolved@crates/alpha/src/lib.rs:5"
        evidence = run_atlas(["evidence", edge_id], graph=FIXTURE)
        self.assertEqual(evidence.returncode, 0)
        self.assertIn("to: null", evidence.stdout)
        self.assertIn("unresolved:", evidence.stdout)
        self.assertIn("call through a closure parameter", evidence.stdout)
        evidence_doc = json_doc(run_atlas(["evidence", edge_id, "--json"], graph=FIXTURE))
        self.assertIsNone(evidence_doc["results"][0]["to"])

    def test_fixture_unknown_fields_are_ignored_and_preserved_in_evidence(self) -> None:
        status = run_atlas(["status"], graph=FIXTURE)
        self.assertEqual(status.returncode, 0)
        edge_id = "imports:module:crates/alpha/src/lib.rs#alpha>symbol:crates/alpha/src/other.rs#alpha::dup"
        evidence = run_atlas(["evidence", edge_id], graph=FIXTURE)
        self.assertEqual(evidence.returncode, 0)
        self.assertIn("future_edge_field: keep me", evidence.stdout)
        doc = json_doc(run_atlas(["evidence", edge_id, "--json"], graph=FIXTURE))
        self.assertEqual(doc["results"][0]["future_edge_field"], "keep me")

    def test_evidence_no_source_reason_with_source_flag(self) -> None:
        edge_id = "contains:crate:crates/alpha/Cargo.toml#alpha>module:crates/alpha/src/lib.rs#alpha"
        proc = run_atlas(["evidence", edge_id, "--source"], graph=FIXTURE)
        self.assertEqual(proc.returncode, 0)
        self.assertIn("membership is by directory under the crate", proc.stdout)
        self.assertIn("source lookup: none", proc.stdout)
        doc = json_doc(run_atlas(["evidence", edge_id, "--source", "--json"], graph=FIXTURE))
        self.assertEqual(doc["results"][0]["source_reads"], [])


class TestEvidenceSourceFreshness(unittest.TestCase):
    def test_source_lines_capped_at_12_and_changed_status(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp) / "repo"
            repo.mkdir()
            init_repo(repo)
            for path in ("a.rs", "b.rs", "Cargo.toml", "README.md", "notes.txt"):
                (repo / path).write_text("placeholder\n", encoding="utf-8")
            (repo / "src").mkdir()
            (repo / "src" / "big.rs").write_text(
                "".join(f"source line {index}\n" for index in range(1, 31)),
                encoding="utf-8",
            )
            commit = commit_all(repo, "initial")
            graph_path = Path(tmp) / "graph.json"
            write_temp_graph(Path(tmp), load_fixture_with_commit(commit))
            edge_id = (
                "imports:module:crates/alpha/src/lib.rs#alpha"
                ">symbol:crates/alpha/src/other.rs#alpha::dup"
            )
            proc = run_atlas(["evidence", edge_id, "--source"], graph=graph_path, repo=repo)
            self.assertEqual(proc.returncode, 0)
            self.assertIn("src/big.rs:1-30 [unchanged]", proc.stdout)
            source_lines = [
                line for line in proc.stdout.splitlines() if "|" in line and "source line" in line
            ]
            self.assertEqual(len(source_lines), 12)
            self.assertIn("source line 1", source_lines[0])
            self.assertNotIn("source line 13", proc.stdout)
            doc = json_doc(
                run_atlas(["evidence", edge_id, "--source", "--json"], graph=graph_path, repo=repo)
            )
            read = doc["results"][0]["source_reads"][0]
            self.assertFalse(read["changed"])
            self.assertEqual(read["status"], "unchanged")
            self.assertEqual(len(read["lines"]), 12)
            self.assertTrue(read["truncated"])

            (repo / "src" / "big.rs").write_text(
                "changed line 1\n" + "".join(f"source line {i}\n" for i in range(2, 31)),
                encoding="utf-8",
            )
            changed = run_atlas(["evidence", edge_id, "--source"], graph=graph_path, repo=repo)
            self.assertEqual(changed.returncode, 0)
            self.assertIn("src/big.rs:1-30 [changed]", changed.stdout)
            changed_doc = json_doc(
                run_atlas(["evidence", edge_id, "--source", "--json"], graph=graph_path, repo=repo)
            )
            self.assertTrue(changed_doc["results"][0]["source_reads"][0]["changed"])

    def test_source_status_unknown_for_unknown_commit(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp) / "repo"
            repo.mkdir()
            init_repo(repo)
            (repo / "a.rs").write_text("fn a() {}\n", encoding="utf-8")
            commit_all(repo, "initial")
            graph_path = Path(tmp) / "graph.json"
            write_temp_graph(Path(tmp), load_fixture_with_commit("e" * 40))
            edge_id = (
                "imports:module:crates/alpha/src/lib.rs#alpha"
                ">symbol:crates/alpha/src/other.rs#alpha::dup"
            )
            proc = run_atlas(["evidence", edge_id, "--source"], graph=graph_path, repo=repo)
            self.assertEqual(proc.returncode, 0)
            self.assertIn("[unknown]", proc.stdout)
            doc = json_doc(
                run_atlas(["evidence", edge_id, "--source", "--json"], graph=graph_path, repo=repo)
            )
            self.assertIsNone(doc["results"][0]["source_reads"][0]["changed"])


if __name__ == "__main__":
    unittest.main()
