#!/usr/bin/env python3
"""Tests for tools/agents/brief.py (A0-5).

Unit tests call the parser and builder directly on synthetic text; CLI tests
copy the two scripts into a throwaway git repository so the tool's own-checkout
root resolves there, then run it as a real process and inspect text and JSON.
The size-property test iterates the real `tasks/` directory.
"""

from __future__ import annotations

import json
import os
import shutil
import subprocess
import sys
import tempfile
import textwrap
import unittest
from pathlib import Path
from unittest import mock

HERE = Path(__file__).resolve().parent
TOOLS = HERE.parent
AGENTS = TOOLS / "agents"
REPO = TOOLS.parent
FIXTURE = HERE / "fixtures" / "brief" / "T900.md"

sys.path.insert(0, str(AGENTS))
import brief  # noqa: E402
import recall  # noqa: E402

BRIEF_PY = AGENTS / "brief.py"
RECALL_PY = AGENTS / "recall.py"


def run_git(root: Path, *args: str) -> subprocess.CompletedProcess:
    return subprocess.run(
        ["git", "-C", str(root), *args],
        capture_output=True,
        text=True,
        encoding="utf-8",
    )


class TempRepo:
    """A temp git repo with copies of the scripts under tools/agents."""

    def __init__(self) -> None:
        self.tmp = Path(tempfile.mkdtemp(prefix="brief_"))
        self.root = self.tmp / "repo"
        (self.root / "tools" / "agents").mkdir(parents=True)
        for source in (BRIEF_PY, RECALL_PY):
            shutil.copy(source, self.root / "tools" / "agents" / source.name)
        subprocess.run(["git", "init", "-q", str(self.root)], check=True)

    def close(self) -> None:
        shutil.rmtree(self.tmp, True)

    def write_task(self, task_id: str, text: str) -> Path:
        path = self.root / "tasks" / f"{task_id}.md"
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8", newline="")
        return path

    def run_brief(self, *args: str) -> subprocess.CompletedProcess:
        return subprocess.run(
            [sys.executable, str(self.root / "tools" / "agents" / "brief.py"), *args],
            capture_output=True,
            text=True,
            encoding="utf-8",
            cwd=str(self.root),
        )


class Classification(unittest.TestCase):
    CONTRACT = [
        "Exact contract — 2026-10-05 (UTC)",
        "Re-contract — 2026-10-04 (UTC): the `crpg-net-quic` crate",
        "Contract amendment — 2026-10-06 (UTC): stall cases",
        "Amendment — 2026-01-01 (UTC)",
        "Task",
        "Task / Crate(s) / Purpose",
        "Crate(s)",
        "Purpose",
        "Purpose (as recorded in spec §24 and the backlog)",
        "Interface",
        "Interface — exact transfer/version gate",
        "2. Interface (exact public Rust)",
        "Behaviour",
        "Behaviour to preserve in the later executable contract",
        "Behaviour / suites (`crates/crpg-net/tests/conformance.rs` + support)",
        "Constraints",
        "Constraints on all children",
        "Test",
        "Test — requirements for the executable contract, not runnable today",
        "Tests",
        "Tests (`crates/crpg-data/tests/combat_content.rs`; reserved by T016)",
        "Tests (reserved by T016: `combat` and `combat_persistence`)",
        "C§8. Tests (`crates/crpg-net-quic/tests/quic.rs`, public API only)",
        "7. Test",
        "10. Definition of done",
        "Definition of done",
        "Definition of done — later implementation",
        "11. Out of scope",
        "Out of scope (later work; do not expand into it)",
        "Read first",
        "Read first (all children)",
        "Decision",
        "What must not change",
        "1. Decisions this contract makes",
    ]
    HISTORY = [
        "Agent log",
        "Amendment decisions — 2026-10-06 (UTC)",
        "Decisions — 2026-10-05 (UTC)",
        "Decisions on the revised questions — 2026-10-04 (UTC)",
        "Reading decisions",
        "Implementation blocker and decision — 2026-10-05 (UTC)",
        "Completion record — 2026-10-06 (UTC)",
        "CI follow-up — 2026-10-05 (UTC): Windows relay timing",
        "Open questions (revised) — 2026-10-04",
        "Next contract needs",
        "Downstream — 2026-10-04 (UTC): the `crpg-net-quic` split",
        "History",
        "Dependency record and approval request (H-dep)",
        "3. Host save payload v1 layout (normative)",
        "5. Determinism and the gate-10 claim",
        "Whatever unknown heading",
    ]

    # Every `##` section of the fixture, so a wrong kind anywhere fails.
    FIXTURE_KINDS = {
        "Task / Crate(s) / Purpose": "contract",
        "Crate(s)": "contract",
        "Purpose": "contract",
        "2. Interface (exact public Rust)": "contract",
        "4. Behaviour": "contract",
        "5. Determinism and the gate-10 claim": "history",
        "7. Test": "contract",
        "Tests": "contract",
        "10. Definition of done": "contract",
        "11. Out of scope": "contract",
        "12. Open questions for the user": "history",
        "Agent log": "history",
        "Exact contract — 2026-10-05 (UTC)": "contract",
        "Decisions — 2026-10-05 (UTC)": "history",
        "Re-contract — 2026-10-06 (UTC): the second contract": "contract",
        "Contract amendment — 2026-10-07 (UTC)": "contract",
        "Amendment decisions — 2026-10-07 (UTC)": "history",
        "Reading decisions": "history",
        "Implementation blocker — 2026-10-07 (UTC)": "history",
        "Completion record — 2026-10-07 (UTC)": "history",
        "CI follow-up — 2026-10-07 (UTC): timing": "history",
        "Open questions (revised) — 2026-10-04": "history",
        "Next contract needs": "history",
        "Downstream — 2026-10-04 (UTC): the split": "history",
        "History": "history",
        "Dependency record — 2026-10-05 (UTC)": "history",
        "Whatever unknown heading": "history",
    }

    def test_every_contract_heading(self) -> None:
        for heading in self.CONTRACT:
            self.assertEqual(brief.classify_heading(heading), "contract", heading)

    def test_every_history_heading(self) -> None:
        for heading in self.HISTORY:
            self.assertEqual(brief.classify_heading(heading), "history", heading)

    def test_fixture_sections_are_classified(self) -> None:
        text = FIXTURE.read_text(encoding="utf-8")
        _, sections, _ = brief.parse(text)
        kinds = {section["text"]: brief.classify_heading(section["text"]) for section in sections}
        self.assertEqual(kinds, self.FIXTURE_KINDS)

    def test_plural_tests_in_the_real_task_files(self) -> None:
        # `## Tests` became a contract heading in review item 1; these two
        # real lines are the manager's examples.
        root = Path(recall.find_repo_root())
        for name, number in (("T009c.md", 254), ("T016a.md", 379)):
            lines = (root / "tasks" / name).read_text(encoding="utf-8").splitlines()
            heading = lines[number - 1]
            self.assertTrue(heading.startswith("## Tests"), f"{name}:{number}: {heading!r}")
            self.assertEqual(brief.classify_heading(heading[3:].strip()), "contract", heading)


class DecisionSections(unittest.TestCase):
    """The narrowed decision rule of A0-3b attempt 2.

    `Decision` (exactly), `Decisions this contract makes…` and
    `What must not change…` are base contract; every other `…decision…`
    heading stays history, so a task's decision log is not mistaken for its
    contract.
    """

    CONTRACT = (
        "Decision",
        "What must not change",
        "1. Decisions this contract makes",
        "Decision: the journal cache",
        "What must not change (ADR-0017)",
    )
    HISTORY = (
        "Decision already made",
        "Decision output",
        "Decision to make",
        "Decisions — 2026-10-04 (UTC)",
        "Decisions (D19–D26)",
        "Amendment decisions",
        "Amendment decisions — 2026-10-06 (UTC)",
        "Reading decisions",
        "Implementation blocker and decision — 2026-10-05 (UTC)",
    )

    def test_narrow_rule_pins_the_headings(self) -> None:
        for heading in self.CONTRACT:
            self.assertEqual(brief.classify_heading(heading), "contract", heading)
        for heading in self.HISTORY:
            self.assertEqual(brief.classify_heading(heading), "history", heading)

    def test_t097_brief_names_both_sections_in_file_order(self) -> None:
        root = recall.find_repo_root()
        with open(Path(root) / "tasks" / "T097.md", encoding="utf-8", newline="") as handle:
            text = handle.read()
        headings, sections, _ = brief.parse(text)
        current = brief.select_current(sections)
        by_line = {section["line"]: section for section in current}
        self.assertIn(44, by_line, [section["text"] for section in current])
        self.assertIn(63, by_line)

        built, document = brief.build("T097", text, root)
        contract_line = next(line for line in built.splitlines() if line.startswith("Contract:"))
        decision = brief.section_reference("T097", by_line[44])
        unchanged = brief.section_reference("T097", by_line[63])
        self.assertIn(decision, contract_line)
        self.assertIn(unchanged, contract_line)
        self.assertLess(contract_line.index(decision), contract_line.index(unchanged))
        self.assertIn(f"- {decision}", built)
        self.assertIn(f"- {unchanged}", built)
        self.assertLess(built.index(f"- {decision}"), built.index(f"- {unchanged}"))
        for section in document["sections"]:
            if section["heading"] in ("Decision", "What must not change"):
                self.assertEqual(section["kind"], "contract")
                self.assertTrue(section["current"])


class CurrentContract(unittest.TestCase):
    TEXT = textwrap.dedent(
        """\
        # T900 — fixture

        ## Task

        base task

        ## Exact contract — 2026-01-01 (UTC)

        old exact

        ## Amendment — 2026-01-02 (UTC)

        old amendment

        ## Re-contract — 2026-01-03 (UTC): second

        new exact

        ## Contract amendment — 2026-01-04 (UTC)

        new amendment

        ## Agent log

        history
        """
    )

    def test_last_exact_wins_and_only_later_amendments_join(self) -> None:
        _, sections, _ = brief.parse(self.TEXT)
        current = [section["text"] for section in brief.select_current(sections)]
        self.assertEqual(
            current,
            ["Re-contract — 2026-01-03 (UTC): second", "Contract amendment — 2026-01-04 (UTC)"],
        )

    def test_base_sections_fallback(self) -> None:
        text = textwrap.dedent(
            """\
            # T900 — base fixture

            ## Task

            base task

            ## Interface

            base interface

            ## Behaviour

            base behaviour

            ## Agent log

            history

            ## Decisions — 2026-01-01 (UTC)

            history
            """
        )
        _, sections, _ = brief.parse(text)
        current = [section["text"] for section in brief.select_current(sections)]
        self.assertEqual(current, ["Task", "Interface", "Behaviour"])

    def test_fixture_current_is_last_exact_plus_amendment(self) -> None:
        text = FIXTURE.read_text(encoding="utf-8")
        _, sections, _ = brief.parse(text)
        current = [section["text"] for section in brief.select_current(sections)]
        self.assertEqual(
            current,
            ["Re-contract — 2026-10-06 (UTC): the second contract", "Contract amendment — 2026-10-07 (UTC)"],
        )


class InterfaceExtraction(unittest.TestCase):
    def setUp(self) -> None:
        self.text = FIXTURE.read_text(encoding="utf-8")
        self.headings, self.sections, _ = brief.parse(self.text)
        self.current = brief.select_current(self.sections)

    def test_interface_is_byte_exact_and_amendment_appended(self) -> None:
        interface = brief.build_interface(self.text, self.headings, self.current)
        self.assertTrue(
            interface.startswith("\n```rust\npub fn demo1() -> i32 { 11 }\n```\n\n"),
            repr(interface[:120]),
        )
        self.assertIn("From Contract amendment — 2026-10-07 (UTC):\n", interface)
        self.assertTrue(
            interface.endswith("\n```rust\npub fn demo2() -> i32 { 2 }\n```\n\n"),
            repr(interface[-120:]),
        )
        # The earlier, superseded Exact contract's Interface must not appear.
        self.assertNotIn("pub fn demo() -> i32 { 1 }", interface)

    def test_brief_copies_the_rust_block(self) -> None:
        built, _ = brief.build("T900", self.text, str(REPO))
        self.assertIn("```rust\npub fn demo1() -> i32 { 11 }\n```", built)

    def test_no_interface_placeholder(self) -> None:
        text = "# T900 — x\n\n## Task\n\nbase task\n"
        headings, sections, _ = brief.parse(text)
        current = brief.select_current(sections)
        self.assertEqual(
            brief.build_interface(text, headings, current),
            "<MANAGER: no Interface section found>",
        )

    def test_only_an_amendment_appends_an_interface(self) -> None:
        # Base sections are the current contract here, and `## Behaviour`
        # carries an `Interface` subsection: it must not be appended.
        text = textwrap.dedent(
            """\
            # T900 — append fixture

            ## Interface

            ```rust
            pub fn base() -> i32 { 0 }
            ```

            ## Behaviour

            ### Loader integration (V Interface)

            prose

            ## Tests

            ```text
            cargo test -p crpg-demo --locked
            ```

            ## Agent log

            history
            """
        )
        headings, sections, _ = brief.parse(text)
        current = brief.select_current(sections)
        interface = brief.build_interface(text, headings, current)
        self.assertIn("pub fn base() -> i32 { 0 }", interface)
        self.assertNotIn("From ", interface)
        self.assertNotIn("Loader integration", interface)

    def test_t012_brief_does_not_append_a_base_section(self) -> None:
        root = recall.find_repo_root()
        with open(Path(root) / "tasks" / "T012.md", encoding="utf-8", newline="") as handle:
            text = handle.read()
        built, _ = brief.build("T012", text, root)
        self.assertNotIn("From Behaviour:", built)
        self.assertNotIn("Loader integration and authority", built)


class AcceptanceExtraction(unittest.TestCase):
    def test_commands_dedup_and_preflight(self) -> None:
        text = FIXTURE.read_text(encoding="utf-8")
        headings, sections, _ = brief.parse(text)
        current = brief.select_current(sections)
        body = brief.extract_acceptance(text, headings, current, "crpg-demo")
        self.assertEqual(
            body.splitlines(),
            [
                "- cargo clippy -p crpg-demo --all-targets --locked -- -D warnings",
                "- python tools/lint/deps.py",
                "- bash tools/preflight.sh --crate crpg-demo   "
                "(Windows: tools/preflight.ps1 -Crate crpg-demo)",
                "Passing the tests that exist is not done. Done is the contract's "
                "Behaviour, with a",
                "test for each numbered item.",
            ],
        )
        self.assertNotIn("git diff --check", body)
        self.assertNotIn("host_quic", body)

    def test_no_commands_placeholder_keeps_preflight(self) -> None:
        text = "# T900 — x\n\n## Task\n\nbase task\n\n## Test\n\nno fence here\n"
        headings, sections, _ = brief.parse(text)
        current = brief.select_current(sections)
        body = brief.extract_acceptance(text, headings, current, None)
        self.assertTrue(body.startswith("- <MANAGER: acceptance commands>\n"), body)
        self.assertIn("bash tools/preflight.sh --crate <crate>", body)

    def test_t023c_nested_tests_subsection(self) -> None:
        # `#### C§8.7 Commands` sits under `### C§8. Tests` inside the exact
        # contract; both need a numbered/lettered prefix to be recognised.
        root = recall.find_repo_root()
        with open(Path(root) / "tasks" / "T023c.md", encoding="utf-8", newline="") as handle:
            text = handle.read()
        built, _ = brief.build("T023c", text, root)
        self.assertNotIn("<MANAGER: acceptance commands>", built)
        self.assertIn("- cargo test -p crpg-net-quic --test quic --locked\n", built)
        self.assertIn("- python tools/lint/deps.py\n", built)
        self.assertIn("bash tools/preflight.sh --crate crpg-net-quic", built)

    def test_definition_of_done_subsection_with_bash_and_pwsh(self) -> None:
        text = (HERE / "fixtures" / "brief" / "T901.md").read_text(encoding="utf-8")
        headings, sections, _ = brief.parse(text)
        current = brief.select_current(sections)
        body = brief.extract_acceptance(text, headings, current, "crpg-demo")
        lines = body.splitlines()
        self.assertNotIn("- <MANAGER: acceptance commands>", lines)
        # The lettered-prefix `Definition of done` subsection.
        self.assertIn("- bash tools/preflight.sh --crate crpg-demo", lines)
        self.assertIn("- pwsh -File tools/preflight.ps1 -Crate crpg-demo", lines)
        # A plural `Tests` heading and the commands nested inside it.
        self.assertIn("- cargo test -p crpg-demo --locked", lines)
        self.assertIn("- python tools/lint/deps.py", lines)
        self.assertEqual(lines.count("- cargo test -p crpg-demo --locked"), 1)
        self.assertNotIn("- git diff --check", lines)
        self.assertNotIn("- pub fn demo() -> i32 { 9 }", lines)


class Placeholders(unittest.TestCase):
    @staticmethod
    def section_body(built: str, heading: str) -> str:
        lines = built.splitlines()
        body: list[str] = []
        for line in lines[lines.index(heading) + 1 :]:
            if line.startswith("## "):
                break
            body.append(line)
        while body and not body[-1].strip():
            body.pop()
        return "\n".join(body)

    def test_placeholders_present_and_no_invented_goal(self) -> None:
        text = FIXTURE.read_text(encoding="utf-8")
        built, _ = brief.build("T900", text, str(REPO))
        for heading in ("## Goal", "## Files you own", "## Out of scope", "## Size budget"):
            self.assertIn(heading, built)
        self.assertIn("## Example to follow (follow-on tasks)", built)
        self.assertEqual(self.section_body(built, "## Goal"), "<MANAGER: goal>")

    def test_placeholder_bodies_are_exact_and_distinct(self) -> None:
        text = FIXTURE.read_text(encoding="utf-8")
        built, _ = brief.build("T900", text, str(REPO))
        self.assertEqual(self.section_body(built, "## Files you own"), "<MANAGER: files you own>")
        self.assertEqual(
            self.section_body(built, "## Example to follow (follow-on tasks)"),
            "<MANAGER: example to follow>",
        )
        self.assertEqual(self.section_body(built, "## Out of scope"), "<MANAGER: out of scope>")
        self.assertEqual(self.section_body(built, "## Size budget"), "<MANAGER: size budget>")
        self.assertEqual(self.section_body(built, "## Goal"), "<MANAGER: goal>")

    def test_fixed_sections_substitute_the_id(self) -> None:
        text = FIXTURE.read_text(encoding="utf-8")
        built, _ = brief.build("T900", text, str(REPO))
        self.assertIn("commit once as `T900: <summary>`", built)
        self.assertIn("Reply with the report format in docs/agents/TEMPLATES.md §2", built)
        self.assertIn("crpg-godot · an edit to crpg-contracts or rust-toolchain.toml.", built)


class RelatedMemory(unittest.TestCase):
    def test_title_words_are_deduplicated_case_insensitively(self) -> None:
        text = "# T900 — Zebra zebra memory\n\n## Task\n\nbase task\n"
        captured: list[list[str]] = []

        def fake_search(words, root):  # type: ignore[no-untyped-def]
            captured.append(list(words))
            return []

        with mock.patch.object(brief.recall, "search", side_effect=fake_search):
            brief.build("T900", text, str(REPO))
        self.assertEqual(captured[0], ["Zebra", "memory"])


class CliBehaviour(unittest.TestCase):
    def setUp(self) -> None:
        self.repo = TempRepo()
        self.addCleanup(self.repo.close)
        self.fixture_text = FIXTURE.read_text(encoding="utf-8")
        self.repo.write_task("T900", self.fixture_text)

    def test_generates_a_brief(self) -> None:
        result = self.repo.run_brief("T900")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertTrue(result.stdout.startswith("# Brief — T900 · synthetic brief fixture"))
        self.assertIn('§"Re-contract — 2026-10-06 (UTC): the second contract"', result.stdout)

    def test_read_first_points_at_the_atlas(self) -> None:
        # T225: workers ask the CRPG Atlas before grep, at the checkout's graph.
        result = self.repo.run_brief("T900")
        self.assertEqual(result.returncode, 0, result.stderr)
        read_first = result.stdout.split("## Read first", 1)[1].split("\n## ", 1)[0]
        self.assertIn("python tools/crpg-atlas/atlas.py --graph ", read_first)
        self.assertIn("/.atlas/graph.json where|deps|tests|why <text>", read_first)
        self.assertNotIn("\\", read_first)

    def test_out_writes_the_file(self) -> None:
        target = self.repo.tmp / "out.md"
        result = self.repo.run_brief("T900", "--out", str(target))
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout, "")
        self.assertTrue(target.read_text(encoding="utf-8").startswith("# Brief — T900"))

    def test_missing_task_is_no_task_exit_two(self) -> None:
        result = self.repo.run_brief("T999")
        self.assertEqual(result.returncode, 2, result.stdout + result.stderr)
        self.assertIn("no-task", result.stdout)

    def test_json_shape(self) -> None:
        result = self.repo.run_brief("T900", "--json")
        self.assertEqual(result.returncode, 0, result.stderr)
        document = json.loads(result.stdout)
        self.assertEqual(document["tool"], "brief")
        self.assertEqual(document["version"], 1)
        self.assertEqual(document["task"], "T900")
        self.assertEqual(document["bytes_in"], len(self.fixture_text.encode("utf-8")))
        self.assertGreater(document["bytes_out"], 0)
        by_heading = {section["heading"]: section for section in document["sections"]}
        for section in document["sections"]:
            self.assertEqual(set(section), {"heading", "start", "end", "kind", "current"})
            self.assertIn(section["kind"], ("contract", "history"))
            self.assertIsInstance(section["current"], bool)
            self.assertLessEqual(section["start"], section["end"])
        self.assertTrue(by_heading["Exact contract — 2026-10-05 (UTC)"]["kind"] == "contract")
        self.assertFalse(by_heading["Exact contract — 2026-10-05 (UTC)"]["current"])
        self.assertTrue(by_heading["Contract amendment — 2026-10-07 (UTC)"]["current"])
        self.assertEqual(by_heading["Agent log"]["kind"], "history")

    def test_json_missing_task(self) -> None:
        result = self.repo.run_brief("T999", "--json")
        self.assertEqual(result.returncode, 2, result.stdout + result.stderr)
        document = json.loads(result.stdout)
        self.assertEqual(document["error"], "no-task")
        self.assertEqual(document["task"], "T999")


class SizeProperty(unittest.TestCase):
    def test_brief_is_small_against_the_real_task_files(self) -> None:
        root = recall.find_repo_root()
        tasks = sorted((Path(root) / "tasks").glob("T*.md"))
        self.assertTrue(tasks, "no task files found")
        checked = 0
        for path in tasks:
            size = path.stat().st_size
            if size <= 40 * 1024:
                continue
            checked += 1
            with open(path, encoding="utf-8", newline="") as handle:
                text = handle.read()
            heads, sections, _ = brief.parse(text)
            current = brief.select_current(sections)
            interface = brief.build_interface(text, heads, current)
            built, document = brief.build(path.stem, text, root)
            full = document["bytes_out"]
            skeleton = len(built.encode("utf-8")) - len(interface.encode("utf-8"))
            if full < size / 4:
                continue
            # A base-sections task may copy an Interface section that is itself
            # over a quarter (T010); the generated skeleton must still be small.
            self.assertLess(skeleton, size / 4, f"{path.name} skeleton too large")
        self.assertGreater(checked, 5)

    def test_t023b_full_brief_is_under_a_quarter(self) -> None:
        root = recall.find_repo_root()
        with open(Path(root) / "tasks" / "T023b.md", encoding="utf-8", newline="") as handle:
            text = handle.read()
        _, document = brief.build("T023b", text, root)
        size = (Path(root) / "tasks" / "T023b.md").stat().st_size
        self.assertLess(document["bytes_out"], size / 4)

    def test_t023b_reference_matches_the_documented_example(self) -> None:
        fixture = HERE / "fixtures" / "brief" / "T023b.md"
        with open(fixture, encoding="utf-8", newline="") as handle:
            text = handle.read()
        root = recall.find_repo_root()
        built, document = brief.build("T023b", text, root)
        self.assertIn(
            'tasks/T023b.md §"Exact contract — 2026-10-05 (UTC)" (lines 125–1401)',
            built,
        )
        self.assertIn(
            'tasks/T023b.md §"Contract amendment — 2026-10-06 (UTC): stall cases on '
            'T023c windows" (lines 1454–2056)',
            built,
        )
        self.assertEqual(document["bytes_in"], 125054)


class DecisionSectionsPinned(unittest.TestCase):
    """Pins the narrowed decision rule of A0-3b (manager's fixture headings)."""

    def test_contract_headings(self) -> None:
        for heading in ("Decision", "What must not change", "1. Decisions this contract makes"):
            self.assertEqual(brief.classify_heading(heading), "contract", heading)

    def test_history_headings(self) -> None:
        for heading in (
            "Decision already made",
            "Decision output",
            "Decision to make",
            "Decisions — 2026-10-04 (UTC)",
            "Decisions (D19–D26)",
            "Amendment decisions",
        ):
            self.assertEqual(brief.classify_heading(heading), "history", heading)




ATLAS_PY = REPO / "tools" / "crpg-atlas" / "atlas.py"


def _git_run(root: Path, *args: str) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        ["git", "-C", str(root), *args],
        capture_output=True,
        text=True,
        encoding="utf-8",
    )


def _base_graph_nodes() -> list[dict]:
    lib = "crates/demo/src/lib.rs"
    other = "crates/demo/src/other.rs"

    def symbol(node_id: str, name: str, path: str, line: int) -> dict:
        return {
            "id": node_id,
            "kind": "symbol",
            "name": name,
            "qualified_name": f"demo::{name}",
            "path": path,
            "span": {"path": path, "start_line": line, "end_line": line + 1},
        }

    def module(name: str, path: str) -> dict:
        return {
            "id": f"module:{path}#{name}",
            "kind": "module",
            "name": name,
            "qualified_name": name,
            "path": path,
            "span": {"path": path, "start_line": 1, "end_line": 1},
        }

    def test_node(name: str) -> dict:
        return {
            "id": f"test:crates/demo/tests/demo_tests.rs#demo_tests::{name}",
            "kind": "test",
            "name": name,
            "qualified_name": f"demo_tests::{name}",
            "path": "crates/demo/tests/demo_tests.rs",
        }

    nodes = [
        symbol(f"symbol:{lib}#demo::DemoThing", "DemoThing", lib, 10),
        symbol(f"symbol:{other}#demo_other::DemoThing", "DemoThing", other, 7),
        symbol(f"symbol:{lib}#demo::DemoThingExtra", "DemoThingExtra", lib, 20),
        symbol(f"symbol:{other}#demo_other::OtherThing", "OtherThing", other, 30),
        symbol(f"symbol:{lib}#demo::Plain", "Plain", lib, 40),
        symbol(f"symbol:{lib}#demo::Popular", "Popular", lib, 50),
        module("demo_mod", lib),
        module("alpha", "crates/demo/src/alpha.rs"),
        module("beta", "crates/demo/src/beta.rs"),
        {
            "id": "crate:crates/demo/Cargo.toml#crpg-demo",
            "kind": "crate",
            "name": "crpg-demo",
            "path": "crates/demo/Cargo.toml",
        },
        {
            "id": "crate:crates/demo-other/Cargo.toml#crpg-other",
            "kind": "crate",
            "name": "crpg-other",
            "path": "crates/demo-other/Cargo.toml",
        },
        {"id": f"file:{lib}", "kind": "file", "name": "lib.rs", "path": lib},
        {"id": f"file:{other}", "kind": "file", "name": "other.rs", "path": other},
        test_node("t_one"),
        test_node("t_two"),
        {
            "id": "task:tasks/T999.md",
            "kind": "task",
            "name": "DemoThing",
            "path": "tasks/T999.md",
        },
        {
            "id": "document:docs/guide.md",
            "kind": "document",
            "name": "guide",
            "path": "docs/guide.md",
        },
    ]
    for index in range(4):
        nodes.append(symbol(f"symbol:{lib}#demo::many_{index + 1}", "Many", lib, 60 + index))
    for index in range(6):
        letter = "abcdef"[index]
        nodes.append(module(f"use_{letter}", f"crates/demo/src/use_{letter}.rs"))
    for index in range(5):
        letter = "abcde"[index]
        nodes.append(test_node(f"test_{letter}"))
    return nodes


def _base_graph_edges() -> list[dict]:
    lib = "crates/demo/src/lib.rs"
    edges: list[dict] = []

    def add(kind: str, source: str, target: str) -> None:
        edges.append(
            {
                "id": f"{kind}:{source}>{target}",
                "kind": kind,
                "from": source,
                "to": target,
            }
        )

    demo_thing = f"symbol:{lib}#demo::DemoThing"
    add("imports", "module:crates/demo/src/alpha.rs#alpha", demo_thing)
    add("imports", "module:crates/demo/src/beta.rs#beta", demo_thing)
    add("tested_by", demo_thing, "test:crates/demo/tests/demo_tests.rs#demo_tests::t_one")
    add("tested_by", demo_thing, "test:crates/demo/tests/demo_tests.rs#demo_tests::t_two")
    add(
        "depends_on",
        "crate:crates/demo-other/Cargo.toml#crpg-other",
        "crate:crates/demo/Cargo.toml#crpg-demo",
    )
    popular = f"symbol:{lib}#demo::Popular"
    for letter in "abcdef":
        add("imports", f"module:crates/demo/src/use_{letter}.rs#use_{letter}", popular)
    for letter in "abcde":
        add(
            "tested_by",
            popular,
            f"test:crates/demo/tests/demo_tests.rs#demo_tests::test_{letter}",
        )
    return edges


class AtlasRepo:
    """A throwaway git checkout with atlas.py, brief.py, recall.py and a small graph."""

    def __init__(self, stale: bool = False) -> None:
        self.tmp = Path(tempfile.mkdtemp(prefix="brief_atlas_"))
        self.root = self.tmp / "repo"
        (self.root / "tools" / "agents").mkdir(parents=True)
        (self.root / "tools" / "crpg-atlas").mkdir(parents=True)
        for source in (BRIEF_PY, RECALL_PY):
            shutil.copy(source, self.root / "tools" / "agents" / source.name)
        shutil.copy(ATLAS_PY, self.root / "tools" / "crpg-atlas" / "atlas.py")
        (self.root / "crates" / "demo" / "src").mkdir(parents=True)
        (self.root / "crates" / "demo" / "src" / "lib.rs").write_text(
            "pub struct DemoThing;\n", encoding="utf-8"
        )
        (self.root / "crates" / "demo" / "src" / "other.rs").write_text(
            "pub struct OtherThing;\n", encoding="utf-8"
        )
        subprocess.run(["git", "init", "-q", str(self.root)], check=True)
        self.first = self._commit("first", ["crates"])
        self.head = self.first
        if stale:
            lib = self.root / "crates" / "demo" / "src" / "lib.rs"
            lib.write_text("pub struct DemoThing;\n// second\n", encoding="utf-8")
            self._commit("second", ["crates/demo/src/lib.rs"])
            lib.write_text("pub struct DemoThing;\n// third\n", encoding="utf-8")
            self._commit("third", ["crates/demo/src/lib.rs"])
            self.head = self._git("rev-parse", "HEAD").stdout.strip()
        self.graph_path = self.root / ".atlas" / "graph.json"
        self.graph_path.parent.mkdir(parents=True, exist_ok=True)
        self.write_graph(self.first if stale else self.head)

    def close(self) -> None:
        shutil.rmtree(self.tmp, True)

    def _git(self, *args: str) -> subprocess.CompletedProcess[str]:
        return _git_run(self.root, *args)

    def _commit(self, message: str, paths: list[str]) -> str:
        added = self._git("add", *paths)
        assert added.returncode == 0, added.stderr
        committed = self._git(
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "commit",
            "-q",
            "-m",
            message,
        )
        assert committed.returncode == 0, committed.stderr
        return self._git("rev-parse", "HEAD").stdout.strip()

    def write_graph(
        self,
        commit: str,
        extra_nodes: list[dict] | None = None,
        extra_edges: list[dict] | None = None,
    ) -> None:
        graph = {
            "schema_version": "crpg-atlas-graph/0.2",
            "snapshot": {"commit": commit, "indexed_at": "2026-12-27T00:00:00Z"},
            "nodes": _base_graph_nodes() + list(extra_nodes or []),
            "edges": _base_graph_edges() + list(extra_edges or []),
        }
        self.graph_path.write_text(json.dumps(graph), encoding="utf-8")

    def write_task(self, task_id: str, text: str) -> Path:
        path = self.root / "tasks" / f"{task_id}.md"
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8", newline="")
        return path

    def run_brief(self, *args: str) -> subprocess.CompletedProcess[str]:
        return subprocess.run(
            [sys.executable, str(self.root / "tools" / "agents" / "brief.py"), *args],
            capture_output=True,
            text=True,
            encoding="utf-8",
            cwd=str(self.root),
        )


class AtlasNames(unittest.TestCase):
    def test_sources_order_dedup_and_filter(self) -> None:
        text = textwrap.dedent(
            """\
            # T910 — extraction

            ## Task

            base

            ## Interface

            `KeepMe` `Type::method` `module::Short` `Vec` `u8` `bool` `Item` `KeepMe`.

            ```rust
            pub struct StructName { field: u64 }
            pub enum EnumName { A }
            pub fn function_name() -> Result<(), String> {}
            pub trait TraitName {}
            pub type AliasName = Option<Box<Vec<String>>>;
            pub const CONST_NAME: u32 = 1;
            mod module_name;
            struct struct-ignored {}
            ```

            ### 2. Files you own

            - `crates/demo/src/lib.rs` and `crates/demo/src/other.rs`
            - `tools-baseline.txt`
            - `world.areas`, `crpg-edit`, `--flag`

            ```
            crates/demo/src/fenced.rs
            ```
            """
        )
        headings, sections, _ = brief.parse(text)
        current = brief.select_current(sections)
        self.assertEqual(
            brief.atlas_names(text, headings, current),
            [
                "KeepMe",
                "method",
                "Short",
                "Item",
                "StructName",
                "EnumName",
                "function_name",
                "TraitName",
                "AliasName",
                "CONST_NAME",
                "module_name",
                "crates/demo/src/lib.rs",
                "crates/demo/src/other.rs",
                "tools-baseline.txt",
                "crates/demo/src/fenced.rs",
            ],
        )

    def test_at_most_sixteen_names(self) -> None:
        names = " ".join(f"`Name{index:02d}`" for index in range(20))
        text = f"# T911 — cap\n\n## Task\n\n## Interface\n\n{names}\n"
        headings, sections, _ = brief.parse(text)
        current = brief.select_current(sections)
        found = brief.atlas_names(text, headings, current)
        self.assertEqual(len(found), 16)
        self.assertEqual(found[0], "Name00")
        self.assertEqual(found[-1], "Name15")

    def test_attempt2_reads_every_interface_and_owns_heading_in_file_order(self) -> None:
        # Attempt 2 item 1: per-part `### Interface`/`### Owns` headings live
        # under history sections, so `build_interface` alone sees none of them.
        text = textwrap.dedent(
            """\
            # T912 — per-part headings

            ## Task

            base

            ## Shared interface

            `SharedType`

            ## Part A

            ### Interface

            `AlphaType` `shared_name`

            ### Owns

            `crates/demo/src/a.rs`

            ## Part B

            ### Interface

            `BetaType`

            #### Owns

            `crates/demo/src/b.rs`
            """
        )
        headings, sections, _ = brief.parse(text)
        current = brief.select_current(sections)
        self.assertEqual(
            brief.atlas_names(text, headings, current),
            [
                "SharedType",
                "AlphaType",
                "shared_name",
                "crates/demo/src/a.rs",
                "BetaType",
                "crates/demo/src/b.rs",
            ],
        )


class AtlasSection(unittest.TestCase):
    def setUp(self) -> None:
        self.repo = AtlasRepo()
        self.addCleanup(self.repo.close)

    def names(self, *names: str) -> list[str]:
        return brief.atlas_section(list(names), str(self.repo.graph_path), str(self.repo.root))

    def test_a1_only_exact_matches_count(self) -> None:
        lines = self.names("DemoThing")
        matched = [line for line in lines if line.startswith("`DemoThing`")]
        self.assertEqual(len(matched), 2)
        self.assertTrue(all("(symbol)" in line for line in matched))
        self.assertFalse(any("DemoThingExtra" in line for line in lines))
        self.assertNotIn("(task)", "\n".join(lines))
        self.assertEqual(
            self.names("Demo"),
            ["Not in the index (new, private, or added since it was built): Demo"],
        )
        self.assertEqual(
            self.names("t_one"),
            ["Not in the index (new, private, or added since it was built): t_one"],
        )
        self.assertEqual(
            self.names("docs/guide.md"),
            ["Not in the index (new, private, or added since it was built): docs/guide.md"],
        )
        self.assertEqual(
            self.names("crates/demo/src/other.rs"),
            ["`crates/demo/src/other.rs` (file) crates/demo/src/other.rs"],
        )

    def test_a2_line_format_caps_sorting_and_empty_parts(self) -> None:
        lines = self.names("DemoThing", "crpg-demo", "Popular", "Plain", "Many")
        self.assertEqual(
            lines,
            [
                "`DemoThing` (symbol) crates/demo/src/lib.rs:10 · used by: alpha, beta · "
                "tests: demo_tests::t_one, demo_tests::t_two",
                "`DemoThing` (symbol) crates/demo/src/other.rs:7",
                "`crpg-demo` (crate) crates/demo/Cargo.toml · used by: crpg-other",
                "`Popular` (symbol) crates/demo/src/lib.rs:50 · "
                "used by: use_a, use_b, use_c, use_d (+2) · "
                "tests: demo_tests::test_a, demo_tests::test_b, demo_tests::test_c (+2)",
                "`Plain` (symbol) crates/demo/src/lib.rs:40",
                "`Many` (symbol) crates/demo/src/lib.rs:60",
                "`Many` (symbol) crates/demo/src/lib.rs:61",
                "`Many` (symbol) crates/demo/src/lib.rs:62",
            ],
        )
        self.assertEqual(
            self.names("DemoThing", "Plain"), lines[:2] + lines[4:5]
        )
        self.assertEqual(
            self.names("DemoThing", "crpg-demo", "Popular", "Plain", "Many"), lines
        )

    def test_a3_unmatched_names_share_one_last_line(self) -> None:
        lines = self.names("DemoThing", "ZetaMissing", "AlphaMissing")
        self.assertEqual(len(lines), 3)
        self.assertEqual(
            lines[-1],
            "Not in the index (new, private, or added since it was built): "
            "AlphaMissing, ZetaMissing",
        )
        self.assertNotIn("does not exist", "\n".join(lines))
        self.assertEqual(
            sum(1 for line in lines if line.startswith("Not in the index")), 1
        )

    def test_a4_stale_first_line_and_starred_changed_paths(self) -> None:
        repo = AtlasRepo(stale=True)
        self.addCleanup(repo.close)
        lines = brief.atlas_section(
            ["DemoThing", "OtherThing"], str(repo.graph_path), str(repo.root)
        )
        self.assertEqual(
            lines[0],
            "Index is 2 commits behind; lines marked * point at files changed since: "
            "check those by hand.",
        )
        self.assertIn(
            "* `DemoThing` (symbol) crates/demo/src/lib.rs:10 · used by: alpha, beta · "
            "tests: demo_tests::t_one, demo_tests::t_two",
            lines,
        )
        self.assertIn("`DemoThing` (symbol) crates/demo/src/other.rs:7", lines)
        self.assertIn("`OtherThing` (symbol) crates/demo/src/other.rs:30", lines)
        self.assertFalse(any(line.startswith("* `OtherThing`") for line in lines))

    def test_a5_over_forty_lines_truncates_with_count(self) -> None:
        extras = []
        for index in range(41):
            extras.append(
                {
                    "id": f"symbol:crates/demo/src/lib.rs#extra::ExtraName{index:02d}",
                    "kind": "symbol",
                    "name": f"ExtraName{index:02d}",
                    "path": "crates/demo/src/lib.rs",
                    "span": {
                        "path": "crates/demo/src/lib.rs",
                        "start_line": 100 + index,
                    },
                }
            )
        self.repo.write_graph(self.repo.head, extra_nodes=extras)
        names = [f"ExtraName{index:02d}" for index in range(41)]
        lines = self.names(*names)
        self.assertEqual(len(lines), 40)
        self.assertEqual(lines[0], "`ExtraName00` (symbol) crates/demo/src/lib.rs:100")
        self.assertEqual(lines[-2], "`ExtraName38` (symbol) crates/demo/src/lib.rs:138")
        self.assertEqual(lines[-1], "… 2 more names not shown")
        forty = self.names(*names[:40])
        self.assertEqual(len(forty), 40)
        self.assertEqual(forty[-1], "`ExtraName39` (symbol) crates/demo/src/lib.rs:139")

    def test_a6_missing_unreadable_refused_and_no_names_one_line_exit_zero(self) -> None:
        missing = brief.atlas_section(
            ["DemoThing"], str(self.repo.root / "no-graph.json"), str(self.repo.root)
        )
        self.assertEqual(len(missing), 1)
        self.assertIn("No Atlas graph", missing[0])

        unreadable_path = self.repo.root / "broken.json"
        unreadable_path.write_text("{not json", encoding="utf-8")
        unreadable = brief.atlas_section(
            ["DemoThing"], str(unreadable_path), str(self.repo.root)
        )
        self.assertEqual(len(unreadable), 1)
        self.assertIn("unreadable", unreadable[0])

        refused_path = self.repo.root / "refused.json"
        refused_path.write_text(
            json.dumps({"schema_version": "other/1", "nodes": [], "edges": []}),
            encoding="utf-8",
        )
        refused = brief.atlas_section(
            ["DemoThing"], str(refused_path), str(self.repo.root)
        )
        self.assertEqual(len(refused), 1)
        self.assertIn("schema refused", refused[0])

        no_names = brief.atlas_section(
            [], str(self.repo.graph_path), str(self.repo.root)
        )
        self.assertEqual(len(no_names), 1)
        self.assertIn("No names", no_names[0])
        for line in missing + unreadable + refused + no_names:
            self.assertNotIn("\n", line)

        self.repo.write_task("T900", FIXTURE.read_text(encoding="utf-8"))
        self.repo.graph_path.write_text(
            json.dumps({"schema_version": "other/1", "nodes": [], "edges": []}),
            encoding="utf-8",
        )
        result = self.repo.run_brief("T900")
        self.assertEqual(result.returncode, 0, result.stderr)
        section = result.stdout.split("## What the Atlas knows (pre-answered)\n", 1)[1]
        self.assertTrue(section.startswith("Atlas graph schema refused: "))
        self.assertEqual(section.split("\n## ", 1)[0].strip().count("\n"), 0)
        self.repo.graph_path.unlink()
        result = self.repo.run_brief("T900")
        self.assertEqual(result.returncode, 0, result.stderr)
        section = result.stdout.split("## What the Atlas knows (pre-answered)\n", 1)[1]
        self.assertTrue(section.startswith("No Atlas graph"))
        self.repo.write_task("T902", "# T902 — none\n\n## Task\n\nbase\n")
        result = self.repo.run_brief("T902")
        self.assertEqual(result.returncode, 0, result.stderr)
        section = result.stdout.split("## What the Atlas knows (pre-answered)\n", 1)[1]
        self.assertTrue(section.startswith("No names"))

    def test_a7_other_sections_are_byte_identical(self) -> None:
        text = textwrap.dedent(
            """\
            # T901 — section stability

            ## Task

            base task

            ## Interface

            ```rust
            pub fn retained() -> i32 { 0 }
            ```

            ## Behaviour

            - **B1** stays.

            ## Test

            ```text
            python -m unittest
            ```

            ## Agent log

            - none
            """
        )
        with mock.patch.object(
            brief,
            "atlas_section",
            return_value=[
                "`DemoThing` (symbol) crates/demo/src/lib.rs:10",
                "… 1 more names not shown",
            ],
        ) as mocked:
            built, document = brief.build("T901", text, "/no-such-repo-root")
            self.assertEqual(mocked.call_count, 1)
        marker = "## What the Atlas knows (pre-answered)\n"
        next_heading = "## Example to follow (follow-on tasks)"
        self.assertIn(marker, built)
        before, rest = built.split(marker, 1)
        self.assertTrue(before.endswith("```\n\n"))
        self.assertTrue(
            rest.startswith("`DemoThing` (symbol) crates/demo/src/lib.rs:10\n")
        )
        _, after = rest.split(next_heading, 1)
        stripped = before + next_heading + after
        self.assertEqual(stripped, BASELINE_T901)
        self.assertEqual(document["atlas_lines"], 2)

    def test_json_reports_atlas_lines(self) -> None:
        self.repo.write_task("T900", FIXTURE.read_text(encoding="utf-8"))
        result = self.repo.run_brief("T900", "--json")
        self.assertEqual(result.returncode, 0, result.stderr)
        document = json.loads(result.stdout)
        self.assertIsInstance(document["atlas_lines"], int)
        self.assertGreaterEqual(document["atlas_lines"], 1)

    def test_attempt2_plain_backtick_words_are_skipped(self) -> None:
        # Attempt 2 item 2: a bare lowercase backticked word is a command word,
        # not a type; it is neither asked about nor listed as unmatched.
        world = {
            "id": "module:crates/demo/src/world.rs#world",
            "kind": "module",
            "name": "world",
            "qualified_name": "world",
            "path": "crates/demo/src/world.rs",
            "span": {"path": "crates/demo/src/world.rs", "start_line": 1, "end_line": 1},
        }
        self.repo.write_graph(self.repo.head, extra_nodes=[world])
        text = textwrap.dedent(
            """\
            # T913 — plain words

            ## Task

            base

            ## Interface

            `DemoThing` `world` `area` `ability` `ruleset` `actions` `parse`
            `Type::method` `entry_area` `AreaType` `module::plain` `Vec`.

            ```rust
            pub struct plainthing {}
            pub mod othercase;
            ```
            """
        )
        headings, sections, _ = brief.parse(text)
        current = brief.select_current(sections)
        self.assertEqual(
            brief.atlas_names(text, headings, current),
            [
                "DemoThing",
                "method",
                "entry_area",
                "AreaType",
                "plain",
                "plainthing",
                "othercase",
            ],
        )
        self.repo.write_task("T913", text)
        result = self.repo.run_brief("T913")
        self.assertEqual(result.returncode, 0, result.stderr)
        section = result.stdout.split("## What the Atlas knows (pre-answered)\n", 1)[1]
        section = section.split("\n## ", 1)[0]
        self.assertIn("`DemoThing` (symbol)", section)
        for skipped in ("world", "area", "ability", "ruleset", "actions", "parse"):
            self.assertNotRegex(section, rf"(?<![A-Za-z0-9_]){skipped}(?![A-Za-z0-9_])")
        self.assertIn(
            "Not in the index (new, private, or added since it was built): "
            "AreaType, entry_area, method, othercase, plain, plainthing",
            section,
        )


class OwnedFileFacts(unittest.TestCase):
    """T229b: file_facts and owned-path entries in the Atlas section."""

    OWNED_FILE = "\n".join(
        [
            "// leading comment",
            "pub struct Alpha<T> { value: T }",
            "pub(crate) enum Beta { A, B }",
            "pub(super) fn gamma() -> u8 { 0 }",
            'pub async unsafe extern "C" fn delta() {}',
            "pub const fn epsilon() -> u8 { 0 }",
            "const LIMIT: usize = 3;",
            "static mut COUNTER: u8 = 0;",
            "type Alias = u8;",
            "trait Shape {}",
            "mod helper;",
            "macro_rules! mac { () => {} }",
            "impl<T> Shape for Alpha<T> {}",
            "impl<T> Alpha<T> { }",
            "    fn indented() {}",
            "#[cfg(test)]",
            "mod tests {",
            "    fn inner() {}",
            "}",
            "pub fn after_tests() {}",
        ]
    ) + "\n"

    @staticmethod
    def owned_names(*paths: str, interface: str = "") -> list[str]:
        lines = ["# T950 — owned facts", "", "## Task", "", "base", ""]
        if interface:
            lines += ["## Interface", "", interface, ""]
        lines += ["### Files you own", ""]
        lines += [f"- `{path}`" for path in paths]
        text = "\n".join(lines) + "\n"
        headings, sections, _ = brief.parse(text)
        current = brief.select_current(sections)
        return brief.atlas_names(text, headings, current)

    def setUp(self) -> None:
        self.repo = AtlasRepo()
        self.addCleanup(self.repo.close)
        self.atlas = brief._import_atlas(str(self.repo.root))

    def facts(self, path: str, nodes: list[dict] | None = None, edges: list[dict] | None = None) -> list[str]:
        if nodes is not None or edges is not None:
            self.repo.write_graph(self.repo.head, extra_nodes=nodes, extra_edges=edges)
        graph = self.atlas.load_graph(str(self.repo.graph_path))
        index = self.atlas.Index(graph)
        return brief.file_facts(self.atlas, index, path, str(self.repo.root))

    def write_extra(self, path: str, content: str) -> None:
        target = self.repo.root / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(content, encoding="utf-8", newline="")

    @staticmethod
    def node(node_id: str, kind: str, name: str, path: str, line: int | None = None) -> dict:
        node = {"id": node_id, "kind": kind, "name": name, "path": path}
        if line is not None:
            node["span"] = {"path": path, "start_line": line, "end_line": line}
        return node

    @staticmethod
    def edge(kind: str, source: str, target: str) -> dict:
        return {
            "id": f"{kind}:{source}>{target}",
            "kind": kind,
            "from": source,
            "to": target,
        }

    def test_b1_outline_and_cap(self) -> None:
        path = "crates/demo/src/owned.rs"
        self.write_extra(path, self.OWNED_FILE)
        facts = self.facts(path)
        self.assertEqual(
            facts[0],
            "`crates/demo/src/owned.rs` · 20 lines · items: Alpha:2, Beta:3, gamma:4, "
            "delta:5, epsilon:6, LIMIT:7, COUNTER:8, Alias:9, Shape:10, helper:11, "
            "mac:12, impl Shape for Alpha:13, impl Alpha:14, tests mod:17",
        )
        many = "crates/demo/src/many.rs"
        self.write_extra(many, "".join(f"pub fn f{index}() {{}}\n" for index in range(43)))
        self.assertEqual(
            self.facts(many)[0],
            "`crates/demo/src/many.rs` · 43 lines · items: "
            + ", ".join(f"f{index}:{index + 1}" for index in range(40))
            + " (+3)",
        )

    def test_b2_uses_line(self) -> None:
        path = "crates/demo/src/facts.rs"
        self.write_extra(path, "pub fn anchor() {}\n")
        own_module = self.node("module:facts#facts", "module", "facts", path, 1)
        anchor = self.node("symbol:facts#Anchor", "symbol", "Anchor", path, 1)
        nodes = [own_module, anchor]
        edges = [self.edge("imports", own_module["id"], anchor["id"])]
        for index in range(14):
            target_path = f"crates/demo/src/dep_{index:02d}.rs"
            target = self.node(
                f"symbol:dep{index}#Target{index:02d}",
                "symbol",
                f"Target{index:02d}",
                target_path,
                10 + index,
            )
            nodes.append(target)
            edges.append(self.edge("imports", own_module["id"], target["id"]))
        facts = self.facts(path, nodes, edges)
        expected = ", ".join(
            f"Target{index:02d} crates/demo/src/dep_{index:02d}.rs:{10 + index}"
            for index in range(12)
        )
        self.assertIn(f"  uses: {expected} (+2)", facts)
        self.assertFalse(any("Anchor" in line for line in facts))

    def test_b3_used_by_line(self) -> None:
        path = "crates/demo/src/facts.rs"
        self.write_extra(path, "pub fn anchor() {}\n")
        own_module = self.node("module:facts#facts", "module", "facts", path, 1)
        anchor = self.node("symbol:facts#Anchor", "symbol", "Anchor", path, 1)
        same_module = self.node("module:facts#same", "module", "same", path, 1)
        nodes = [own_module, anchor, same_module]
        edges = [
            self.edge("imports", same_module["id"], anchor["id"]),
        ]
        for index in range(14):
            source_path = f"crates/demo/src/src_{index:02d}.rs"
            source = self.node(
                f"module:src{index}#Source{index:02d}",
                "module",
                f"Source{index:02d}",
                source_path,
                1,
            )
            nodes.append(source)
            edges.append(self.edge("imports", source["id"], own_module["id"]))
            if index == 0:
                edges.append(self.edge("imports", source["id"], anchor["id"]))
        facts = self.facts(path, nodes, edges)
        expected = ", ".join(f"Source{index:02d}" for index in range(12))
        self.assertIn(f"  used by: {expected} (+2)", facts)
        self.assertNotIn("same", " ".join(facts))

    def test_b4_tests_line_and_tests_mod_fallback(self) -> None:
        path = "crates/demo/src/facts.rs"
        self.write_extra(path, "pub fn anchor() {}\n")
        own_module = self.node("module:facts#facts", "module", "facts", path, 1)
        anchor = self.node("symbol:facts#Anchor", "symbol", "Anchor", path, 1)
        beta = self.node("symbol:facts#Beta", "symbol", "Beta", path, 2)
        nodes = [own_module, anchor, beta]
        edges: list[dict] = []

        def add_tests(target_id: str, test_path: str, names: list[str]) -> None:
            for name in names:
                test_id = f"test:{test_path}#{name}"
                nodes.append(
                    self.node(test_id, "test", name, test_path)
                )
                edges.append(self.edge("tested_by", target_id, test_id))

        add_tests(anchor["id"], "crates/demo/tests/gamma_tests.rs", ["g1", "g2", "g3"])
        add_tests(beta["id"], "crates/demo/tests/gamma_tests.rs", ["g1"])
        add_tests(anchor["id"], "crates/demo/tests/alpha_tests.rs", ["a1", "a2"])
        add_tests(beta["id"], "crates/demo/tests/alpha_tests.rs", ["a1"])
        add_tests(own_module["id"], "crates/demo/tests/beta_tests.rs", ["b1"])
        for stem in ("delta", "epsilon", "eta", "zeta"):
            add_tests(
                beta["id"],
                f"crates/demo/tests/{stem}_tests.rs",
                [f"{stem}_1"],
            )
        facts = self.facts(path, nodes, edges)
        self.assertIn(
            "  tests: crates/demo/tests/gamma_tests.rs (3), "
            "crates/demo/tests/alpha_tests.rs (2), "
            "crates/demo/tests/beta_tests.rs (1), "
            "crates/demo/tests/delta_tests.rs (1), "
            "crates/demo/tests/epsilon_tests.rs (1), "
            "crates/demo/tests/eta_tests.rs (1) (+1)",
            facts,
        )
        fallback = "crates/demo/src/fallback.rs"
        self.write_extra(fallback, "pub fn only() {}\n#[cfg(test)]\nmod tests {\n}\n")
        fallback_facts = self.facts(fallback, [], [])
        self.assertIn("  tests: none in the index (it cannot see tests that run a binary); the module's own tests mod:3", fallback_facts)

    def test_b5_empty_lines_omitted_and_graph_lacking_file(self) -> None:
        path = "crates/demo/src/hidden.rs"
        self.write_extra(path, "pub fn hidden() {}\n")
        names = self.owned_names(path, interface="`NoSuchName`")
        lines = brief.atlas_section(names, str(self.repo.graph_path), str(self.repo.root))
        self.assertIn("`crates/demo/src/hidden.rs` · 1 lines · items: hidden:1", lines)
        self.assertNotIn("crates/demo/src/hidden.rs", "\n".join(
            line for line in lines if line.startswith("Not in the index")
        ))
        self.assertIn(
            "Not in the index (new, private, or added since it was built): NoSuchName",
            lines,
        )
        self.assertEqual(len(lines), 2)
        # A graph file with only a uses line omits the empty used by and tests lines.
        uses_path = "crates/demo/src/uses_only.rs"
        self.write_extra(uses_path, "pub fn u() {}\n")
        module = self.node("module:uses#uses", "module", "uses", uses_path, 1)
        target = self.node("symbol:target#T", "symbol", "T", "crates/demo/src/t.rs", 4)
        graph_facts = self.facts(
            uses_path, [module, target], [self.edge("imports", module["id"], target["id"])]
        )
        self.assertEqual(
            graph_facts,
            [
                "`crates/demo/src/uses_only.rs` · 1 lines · items: u:1",
                "  uses: T crates/demo/src/t.rs:4",
            ],
        )

    def test_b6_other_paths_and_new_files_line(self) -> None:
        self.write_extra("docs/owned.md", "# doc\n")
        self.write_extra("schemas/thing.json", "{}\n")
        new_a = "crates/demo/src/new_a.rs"
        new_b = "crates/demo/src/new_b.rs"
        names = self.owned_names(
            "docs/owned.md",
            "schemas/thing.json",
            new_b,
            new_a,
            interface="`NoSuchSymbol`",
        )
        lines = brief.atlas_section(names, str(self.repo.graph_path), str(self.repo.root))
        text = "\n".join(lines)
        self.assertNotIn("docs/owned.md", text)
        self.assertNotIn("schemas/thing.json", text)
        new_line = "New files (do not exist yet): " + ", ".join(sorted([new_a, new_b]))
        self.assertIn(new_line, lines)
        not_index = next(line for line in lines if line.startswith("Not in the index"))
        self.assertIn("NoSuchSymbol", not_index)
        self.assertLess(lines.index(new_line), lines.index(not_index))
        self.assertNotIn(new_a, not_index)
        self.assertNotIn(new_b, not_index)

    def test_b7_stale_mark_and_whole_block_cap(self) -> None:
        stale = AtlasRepo(stale=True)
        self.addCleanup(stale.close)
        names = self.owned_names("crates/demo/src/lib.rs")
        lines = brief.atlas_section(names, str(stale.graph_path), str(stale.root))
        self.assertTrue(lines[0].startswith("Index is 2 commits behind;"))
        self.assertTrue(lines[1].startswith("`crates/demo/src/lib.rs` · 2 lines · items: DemoThing:1"))
        self.assertFalse(lines[1].startswith("* "))
        self.assertEqual(
            lines[2],
            "*   used by: alpha, beta, use_a, use_b, use_c, use_d, use_e, use_f",
        )
        self.assertEqual(lines[3], "  tests: crates/demo/tests/demo_tests.rs (7)")
        # A changed file with only line 1 gets no star.
        only = stale.root / "crates" / "demo" / "src" / "only.rs"
        only.write_text("pub fn only() {}\n", encoding="utf-8")
        stale._git("add", "crates/demo/src/only.rs")
        stale._git("-c", "user.name=Test", "-c", "user.email=test@example.com", "commit", "-q", "-m", "only")
        only_names = self.owned_names("crates/demo/src/only.rs")
        only_lines = brief.atlas_section(only_names, str(stale.graph_path), str(stale.root))
        only_outline = [line for line in only_lines if line.startswith("`crates/demo/src/only.rs`")]
        self.assertEqual(len(only_outline), 1)
        self.assertFalse(only_outline[0].startswith("* "))
        self.assertFalse(any("only.rs" in line and line.startswith("* ") for line in only_lines))

        # The cap keeps or drops a file block whole.
        extras = []
        for index in range(39):
            extras.append(
                {
                    "id": f"symbol:crates/demo/src/lib.rs#extra::ExtraName{index:02d}",
                    "kind": "symbol",
                    "name": f"ExtraName{index:02d}",
                    "path": "crates/demo/src/lib.rs",
                    "span": {
                        "path": "crates/demo/src/lib.rs",
                        "start_line": 100 + index,
                    },
                }
            )
        self.repo.write_graph(self.repo.head, extra_nodes=extras)
        capped = "crates/demo/src/capped.rs"
        self.write_extra(capped, "pub fn capped() {}\n#[cfg(test)]\nmod tests {\n}\n")
        all_names = brief._AtlasNames(
            [f"ExtraName{index:02d}" for index in range(39)] + [capped], [capped]
        )
        capped_lines = brief.atlas_section(all_names, str(self.repo.graph_path), str(self.repo.root))
        self.assertEqual(len(capped_lines), 40)
        self.assertEqual(capped_lines[-1], "… 1 more names not shown")
        self.assertNotIn(f"`{capped}`", "\n".join(capped_lines))
        self.assertNotIn("only the module's own tests", "\n".join(capped_lines))
        few_names = brief._AtlasNames(
            [f"ExtraName{index:02d}" for index in range(35)] + [capped], [capped]
        )
        kept_lines = brief.atlas_section(few_names, str(self.repo.graph_path), str(self.repo.root))
        self.assertEqual(len(kept_lines), 37)
        self.assertIn(f"`{capped}` · 4 lines · items: capped:1, tests mod:3", kept_lines)
        self.assertIn("  tests: none in the index (it cannot see tests that run a binary); the module's own tests mod:3", kept_lines)

    def test_b8_brace_groups_expand_and_globs_skip(self) -> None:
        body = (
            "- `crates/demo/src/{alpha,beta}.rs`\n"
            "- `crates/demo/src/*.rs`\n"
            "- `crates/demo/src/gamma.rs`\n"
        )
        self.assertEqual(
            brief._owns_paths(body),
            [
                "crates/demo/src/alpha.rs",
                "crates/demo/src/beta.rs",
                "crates/demo/src/gamma.rs",
            ],
        )
        names = self.owned_names(
            "crates/demo/src/{one,two}.rs",
            "crates/demo/src/*.rs",
            "crates/demo/src/three.rs",
        )
        self.assertEqual(
            names,
            [
                "crates/demo/src/one.rs",
                "crates/demo/src/two.rs",
                "crates/demo/src/three.rs",
            ],
        )


BASELINE_T901 = '# Brief \u2014 T901 \xb7 section stability\nRoute: <MANAGER: role> on <MANAGER: model> \xb7 Slot <MANAGER> \xb7 Branch task/T901-<MANAGER: slug> \xb7 Attempt 1\nContract: tasks/T901.md \xa7"Task" (lines 3\u20136) and tasks/T901.md \xa7"Interface" (lines 7\u201312) and tasks/T901.md \xa7"Behaviour" (lines 13\u201316) and tasks/T901.md \xa7"Test" (lines 17\u201322). The contract wins over this brief.\n\n## Goal\n<MANAGER: goal>\n\n## Files you own\n<MANAGER: files you own>\n\n## Read first, and nothing else unless you must\n- AGENTS.md\n- tasks/T901.md \xa7"Task" (lines 3\u20136)\n- tasks/T901.md \xa7"Interface" (lines 7\u201312)\n- tasks/T901.md \xa7"Behaviour" (lines 13\u201316)\n- tasks/T901.md \xa7"Test" (lines 17\u201322)\n- Architecture questions (where is X, what uses Y, which ADR or doc governs Z): ask the CRPG Atlas first, `python tools/crpg-atlas/atlas.py --graph /no-such-repo-root/.atlas/graph.json where|deps|tests|why <text>`. Its answers cite sources; a `STALE` first line lists files changed since the index, so check those by hand. Grep only for what it cannot answer.\n\n## Interface\n\n```rust\npub fn retained() -> i32 { 0 }\n```\n\n## Example to follow (follow-on tasks)\n<MANAGER: example to follow>\n\n## Related memory\nNone found.\n\n## Acceptance \u2014 your stopping condition\n- python -m unittest\n- bash tools/preflight.sh --crate <crate>   (Windows: tools/preflight.ps1 -Crate <crate>)\nPassing the tests that exist is not done. Done is the contract\'s Behaviour, with a\ntest for each numbered item.\n\n## Out of scope\n<MANAGER: out of scope>\n\n## Stop and report instead of working around if\nthe contract is ambiguous \xb7 a second crate is needed \xb7 a dependency is missing \xb7\na golden would change \xb7 a test would have to be weakened \xb7 `unsafe` outside\ncrpg-godot \xb7 an edit to crpg-contracts or rust-toolchain.toml.\n\n## Size budget\n<MANAGER: size budget>\n\n## Commit\n`git add` your files and commit once as `T901: <summary>`. Never push, merge,\nrebase or switch branches.\n\n## Report\nReply with the report format in docs/agents/TEMPLATES.md \xa72, at most 40 lines.\n'


if __name__ == "__main__":
    unittest.main()
