#!/usr/bin/env python3
"""Brief skeleton generator (A0-5) for the agent-team loop.

Turns ``tasks/<ID>.md`` into the `docs/agents/TEMPLATES.md` §1 skeleton. It
selects the task's *current contract* -- the last Exact contract/Re-contract
section plus every Contract amendment after it, or the base sections when there
is none -- and points at Behaviour and Test by line range, copying only the
Interface byte-exact. Stdlib only; no network.

Usage:
    python tools/agents/brief.py ID [--out PATH] [--json]

Exit 0 on success, 2 on a usage error or a missing task file (`no-task`).
--json prints one object instead of the brief, describing every `##` section.
"""

from __future__ import annotations

import argparse
import importlib.util
import json
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import recall  # noqa: E402  (sibling module, same checkout)

HEADING_RE = re.compile(r"^(#{1,6})[ \t]+(.*?)[ \t]*$")
DATE_RE = re.compile(r"\s*[—–]\s*\d{4}-\d{2}-\d{2}\s*\(UTC\).*$", re.IGNORECASE)
# A numbered or lettered prefix: `2. `, `B§14. `, `C§8.7 `.
PREFIX_RE = re.compile(r"^(?:[a-z]?§?[0-9]+(?:\.[0-9]+)*[.)]?\s+)+")
TITLE_ID_RE_TEMPLATE = r"^{id}\b[ \t]*[—–-][ \t]*(.*)$"
CRATE_RE = re.compile(r"crpg-[a-z0-9]+(?:-[a-z0-9]+)*")

BASE_SECTIONS = (
    "task",
    "crate(s)",
    "purpose",
    "interface",
    "behaviour",
    "constraints",
    "test",
    "definition of done",
    "out of scope",
    "read first",
)

EXACT_PREFIXES = ("exact contract", "re-contract")
AMENDMENT_PREFIXES = ("contract amendment", "amendment")

# Decision-shaped base sections (A0-3b). Deliberately narrow: after prefix
# stripping, a heading is contract only when its normalised name is exactly
# `decision`, or starts with one of these tails. `Decisions — 2026-10-05 (UTC)`,
# `Decisions (D19–D26)` and `Amendment decisions …` stay history.
DECISION_PREFIXES = ("decisions this contract makes", "what must not change")

ACCEPT_PREFIXES = ("cargo ", "python ", "bash ", "pwsh ")

STOP_TEXT = (
    "the contract is ambiguous · a second crate is needed · a dependency is missing ·\n"
    "a golden would change · a test would have to be weakened · `unsafe` outside\n"
    "crpg-godot · an edit to crpg-contracts or rust-toolchain.toml."
)
REPORT_TEXT = "Reply with the report format in docs/agents/TEMPLATES.md §2, at most 40 lines."

FIXED_SECTIONS = [
    ("Goal", "<MANAGER: goal>"),
    ("Files you own", "<MANAGER: files you own>"),
    ("Example to follow (follow-on tasks)", "<MANAGER: example to follow>"),
    ("Out of scope", "<MANAGER: out of scope>"),
    ("Size budget", "<MANAGER: size budget>"),
]

ATLAS_HEADING = "## What the Atlas knows (pre-answered)"
ATLAS_MAX_NAMES = 16
ATLAS_MAX_LINES = 40
ATLAS_MAX_MATCHES = 3
ATLAS_MAX_USED_BY = 4
ATLAS_MAX_TESTS = 3

RUST_KEYWORDS = frozenset(
    """
    as async await break const continue crate dyn else enum extern false fn for
    if impl in let loop match mod move mut pub ref return self Self static
    struct super trait true type unsafe use where while yield try abstract
    become box do final macro override priv typeof unsized virtual union
    """.split()
)
PRIMITIVE_TYPES = frozenset(
    """
    bool char str i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize f16 f32
    f64 f128
    """.split()
)
STD_NAMES = frozenset(
    """
    Vec Option String Result BTreeMap BTreeSet HashMap HashSet Box Arc Rc Cell
    RefCell Cow Path PathBuf OsStr OsString Ordering Duration Instant
    SystemTime Iterator IntoIterator Default Clone Copy Debug Display
    PartialEq Eq PartialOrd Ord Hash Some None Ok Err Send Sync Sized Unpin
    AsRef From Into TryFrom TryInto ToString ToOwned Drop Fn FnMut FnOnce
    Mutex RwLock MutexGuard OnceLock MaybeUninit NonNull PhantomData
    ManuallyDrop Range RangeInclusive Read Write BufRead BufReader BufWriter
    File Stdin Stdout Stderr Error TypeId Any Future Pin Context Waker Poll
    Weak VecDeque BinaryHeap LinkedList Slice
    """.split()
)
ATLAS_IGNORED_NAMES = RUST_KEYWORDS | PRIMITIVE_TYPES | STD_NAMES

IDENT_RE = re.compile(r"^[A-Za-z_][A-Za-z0-9_]*$")
INTERFACE_TOKEN_RE = re.compile(
    r"`([^`\n]+)`|\b(?:struct|enum|fn|trait|type|const|mod)\s+([A-Za-z_][A-Za-z0-9_]*)"
)
INLINE_CODE_RE = re.compile(r"`([^`\n]+)`")
PATH_TOKEN_RE = re.compile(r"^[A-Za-z0-9_.+/\[\]{},*?-]+$")
PATH_EXTENSIONS = (
    ".rs",
    ".md",
    ".py",
    ".json",
    ".toml",
    ".txt",
    ".ps1",
    ".sh",
    ".yml",
    ".yaml",
)


# --------------------------------------------------------------------------
# classification


def normalize_heading(text: str) -> str:
    """Lowercase a heading, dropping a trailing `— <date> (UTC)` and a colon tail."""
    norm = text.strip()
    norm = DATE_RE.sub("", norm)
    norm = norm.split(":", 1)[0]
    return norm.strip().lower()


def _strip_prefix(norm: str) -> str:
    """Drop a leading `2. `, `B§14. ` or `C§8.7 ` prefix from a normalised name."""
    return PREFIX_RE.sub("", norm).strip()


def _matches_base(name: str, base: str) -> bool:
    """True when `name` is `base`, or starts with it as a whole word.

    The rest of the name must be empty or start with a non-alphanumeric
    delimiter (` `, `(`, `—`, `:`, `/`, …), so `Tasks` is not the `Task`
    base section but `Behaviour / suites` (tasks/T018c.md:37) is the
    `Behaviour` one. `Test` alone also accepts a plain plural: `Tests`,
    `Tests (…)`.
    """
    if not name.startswith(base):
        return False
    rest = name[len(base):]
    if rest == "" or not rest[0].isalnum():
        return True
    return base == "test" and rest.startswith("s")


def _starts_with_base(name: str) -> bool:
    return any(_matches_base(name, base) for base in BASE_SECTIONS)


def _decision_name(text: str) -> str:
    """A decision-relevant normalised name that keeps any date/parenthetical
    suffix, so dated `Decisions — 2026-…` headings stay distinguishable from
    the bare `Decisions` base section (which is contract)."""
    norm = text.strip()
    norm = norm.split(":", 1)[0]
    norm = PREFIX_RE.sub("", norm).strip()
    return norm.lower()


def _is_decision_base(name: str) -> bool:
    """True for the decision-shaped base sections (`tasks/T097.md:44`, `:63`).

    `name` is the date-stripped normalised name; the bare-word check uses the
    raw heading text passed separately, so this helper is only a fallback.
    """
    return name == "decision" or name.startswith(DECISION_PREFIXES)


def classify_heading(text: str) -> str:
    """`contract` or `history` for one `##` heading, per the A0-5 rules."""
    norm = _strip_prefix(normalize_heading(text))
    if norm.startswith("amendment decisions"):
        return "history"
    if norm.startswith(EXACT_PREFIXES) or norm.startswith("contract amendment"):
        return "contract"
    if norm.startswith("amendment"):
        return "contract"
    if _starts_with_base(norm):
        return "contract"
    decision = _decision_name(text)
    if decision == "decision" or decision == "decisions" or decision.startswith(DECISION_PREFIXES):
        return "contract"
    return "history"


def is_exact(text: str) -> bool:
    return _strip_prefix(normalize_heading(text)).startswith(EXACT_PREFIXES)


def is_amendment(text: str) -> bool:
    norm = _strip_prefix(normalize_heading(text))
    if norm.startswith("amendment decisions"):
        return False
    return norm.startswith(AMENDMENT_PREFIXES)


def select_current(sections: list[dict]) -> list[dict]:
    """The current contract: the last Exact/Re-contract plus later amendments."""
    exact = [index for index, section in enumerate(sections) if is_exact(section["text"])]
    if exact:
        start = exact[-1]
        current = [sections[start]]
        current += [s for s in sections[start + 1 :] if is_amendment(s["text"])]
        return current
    return [s for s in sections if classify_heading(s["text"]) == "contract"]


# --------------------------------------------------------------------------
# structure


def parse(text: str) -> tuple[list[dict], list[dict], int]:
    """Return (all headings, level-2 sections, total line count) with offsets."""
    raw_lines = text.split("\n")
    offsets = [0]
    for raw in raw_lines:
        offsets.append(offsets[-1] + len(raw) + 1)
    total_lines = len(raw_lines) - 1 if raw_lines and raw_lines[-1] == "" else len(raw_lines)

    headings: list[dict] = []
    inside_fence = False
    for index, raw in enumerate(raw_lines):
        line = raw.rstrip("\r")
        if line.strip().startswith("```") or line.strip().startswith("~~~"):
            inside_fence = not inside_fence
            continue
        if inside_fence:
            continue
        match = HEADING_RE.match(line)
        if not match:
            continue
        headings.append(
            {
                "level": len(match.group(1)),
                "text": match.group(2).strip(),
                "line": index + 1,
                "start": offsets[index],
                "body": min(offsets[index] + len(raw) + 1, len(text)),
                "end": len(text),
            }
        )
    for first in range(len(headings)):
        end = len(text)
        end_line = total_lines
        for later in range(first + 1, len(headings)):
            if headings[later]["level"] <= headings[first]["level"]:
                end = headings[later]["start"]
                end_line = headings[later]["line"] - 1
                break
        headings[first]["end"] = end
        headings[first]["end_line"] = end_line

    sections = [heading for heading in headings if heading["level"] == 2]
    return headings, sections, total_lines


def extract_title(text: str, task_id: str) -> str:
    pattern = re.compile(TITLE_ID_RE_TEMPLATE.format(id=re.escape(task_id)), re.IGNORECASE)
    inside_fence = False
    for raw in text.split("\n"):
        line = raw.rstrip("\r")
        if line.strip().startswith("```") or line.strip().startswith("~~~"):
            inside_fence = not inside_fence
            continue
        if inside_fence:
            continue
        match = HEADING_RE.match(line)
        if not match:
            continue
        heading = match.group(2).strip()
        titled = pattern.match(heading)
        return titled.group(1).strip() if titled else heading
    return task_id


def extract_crates(text: str, sections: list[dict]) -> list[str]:
    names: list[str] = []
    for section in sections:
        name = _strip_prefix(normalize_heading(section["text"]))
        if not (name.startswith("task") or name.startswith("crate(s)")):
            continue
        for crate in CRATE_RE.findall(text[section["body"] : section["end"]]):
            if crate not in names:
                names.append(crate)
    return names


def _section_interface(text: str, headings: list[dict], section: dict) -> tuple[dict, str] | None:
    if "interface" in normalize_heading(section["text"]):
        return section, text[section["body"] : section["end"]]
    for heading in headings:
        if heading["level"] in (3, 4) and section["start"] <= heading["start"] < section["end"]:
            if "interface" in normalize_heading(heading["text"]):
                return heading, text[heading["body"] : heading["end"]]
    return None


def build_interface(text: str, headings: list[dict], current: list[dict]) -> str:
    found_index = None
    content = None
    for index, section in enumerate(current):
        found = _section_interface(text, headings, section)
        if found is not None:
            found_index, content = index, found[1]
            break
    if content is None:
        return "<MANAGER: no Interface section found>"
    parts = [content]
    for section in current[found_index + 1 :]:
        # Only an amendment may revise the Interface; a later base section
        # (e.g. `## Behaviour … (V Interface)`) must not be appended.
        if not is_amendment(section["text"]):
            continue
        found = _section_interface(text, headings, section)
        if found is None:
            continue
        if not parts[-1].endswith("\n"):
            parts.append("\n")
        parts.append(f"From {section['text']}:\n")
        parts.append(found[1])
    return "".join(parts)


def _is_test_or_dod(text: str) -> bool:
    name = _strip_prefix(normalize_heading(text))
    return _matches_base(name, "test") or _matches_base(name, "definition of done")


def _scope_headings(section: dict, headings: list[dict]) -> list[dict]:
    """`section` followed by every heading nested inside it, in document order."""
    return [section] + [
        heading
        for heading in headings
        if heading["level"] > section["level"]
        and section["start"] <= heading["start"] < section["end"]
    ]


def acceptance_headings(section: dict, headings: list[dict]) -> list[dict]:
    """The subsections of `section` whose fenced blocks carry its commands.

    A `Test`/`Tests` or `Definition of done` subsection counts at any level
    and with any numbered/lettered prefix, and so does every heading nested
    inside one, because the commands sit in the deepest fence:
    `#### C§8.7 Commands` under `### C§8. Tests (`tasks/T023c.md`).
    """
    levels: list[int] = []
    found: list[dict] = []
    for heading in _scope_headings(section, headings):
        while levels and heading["level"] <= levels[-1]:
            levels.pop()
        if _is_test_or_dod(heading["text"]):
            levels.append(heading["level"])
        if levels:
            found.append(heading)
    return found


def _fenced_lines(body: str) -> list[str]:
    inside = False
    lines: list[str] = []
    for raw in body.split("\n"):
        line = raw.rstrip("\r")
        stripped = line.strip()
        if stripped.startswith("```") or stripped.startswith("~~~"):
            inside = not inside
            continue
        if inside:
            lines.append(stripped)
    return lines


def extract_acceptance(text: str, headings: list[dict], current: list[dict], crate: str | None) -> str:
    commands: list[str] = []
    for section in current:
        for heading in acceptance_headings(section, headings):
            for line in _fenced_lines(text[heading["body"] : heading["end"]]):
                if line.startswith(ACCEPT_PREFIXES) and line not in commands:
                    commands.append(line)
    if not commands:
        commands = ["<MANAGER: acceptance commands>"]
    target = crate if crate else "<crate>"
    commands.append(
        f"bash tools/preflight.sh --crate {target}   "
        f"(Windows: tools/preflight.ps1 -Crate {target})"
    )
    body = "\n".join(f"- {command}" for command in commands)
    return (
        body
        + "\nPassing the tests that exist is not done. Done is the contract's "
        "Behaviour, with a\ntest for each numbered item."
    )


def section_reference(task_id: str, section: dict) -> str:
    return f'tasks/{task_id}.md §"{section["text"]}" (lines {section["line"]}–{section["end_line"]})'


# --------------------------------------------------------------------------
# CRPG Atlas pre-answers (T229, D105)


def _name_from_backtick(span: str) -> tuple[str, bool] | None:
    """The identifier a backticked span names, and whether it was `::`-qualified."""
    token = span.strip()
    qualified = "::" in token
    if qualified:
        token = token.rsplit("::", 1)[-1]
    if not IDENT_RE.match(token):
        return None
    return token, qualified


def _plain_backtick_word(name: str) -> bool:
    """True for a bare lowercase word with no underscore (e.g. a command word)."""
    return "_" not in name and not any("A" <= char <= "Z" for char in name)


def _looks_like_path(token: str) -> bool:
    token = token.strip()
    if not token or any(char.isspace() for char in token):
        return False
    if not PATH_TOKEN_RE.match(token):
        return False
    if "/" in token:
        return True
    return token.lower().endswith(PATH_EXTENSIONS)


class _AtlasNames(list):
    """Contract names plus the subset that were owned paths (T229b)."""

    def __init__(self, items: list[str], owned: list[str] | set[str] | None = None) -> None:
        super().__init__(items)
        self.owned_paths = set(owned or ())


def _is_glob(token: str) -> bool:
    return any(char in token for char in "*?[]")


def _expand_braces(token: str) -> list[str]:
    """Expand `{a,b}` groups in `token` to concrete strings."""
    start = token.find("{")
    if start == -1:
        return [token]
    depth = 0
    end = -1
    for index in range(start, len(token)):
        if token[index] == "{":
            depth += 1
        elif token[index] == "}":
            depth -= 1
            if depth == 0:
                end = index
                break
    if end == -1:
        return [token]
    prefix = token[:start]
    body = token[start + 1 : end]
    suffix = token[end + 1 :]
    options: list[str] = []
    depth = 0
    last = 0
    for index, char in enumerate(body):
        if char == "{":
            depth += 1
        elif char == "}":
            depth -= 1
        elif char == "," and depth == 0:
            options.append(body[last:index])
            last = index + 1
    options.append(body[last:])
    expanded: list[str] = []
    for option in options:
        expanded.extend(_expand_braces(prefix + option + suffix))
    return expanded


def _owned_token_expansions(token: str) -> list[str]:
    """Concrete owned paths from one backticked token: groups expand, globs vanish."""
    return [path for path in _expand_braces(token) if not _is_glob(path)]


def _owns_paths(body: str) -> list[str]:
    """Backticked paths in an Owns section body (inline code and fences)."""
    paths: list[str] = []
    inside_fence = False
    for raw in body.split("\n"):
        line = raw.rstrip("\r")
        stripped = line.strip()
        if stripped.startswith("```") or stripped.startswith("~~~"):
            inside_fence = not inside_fence
            continue
        if inside_fence:
            token = stripped.split()[0] if stripped.split() else ""
            while token.startswith(("-", "*")):
                token = token[1:]
            if _looks_like_path(token):
                for path in _owned_token_expansions(token):
                    if path not in paths:
                        paths.append(path)
            continue
        for match in INLINE_CODE_RE.finditer(line):
            token = match.group(1).strip()
            if _looks_like_path(token):
                for path in _owned_token_expansions(token):
                    if path not in paths:
                        paths.append(path)
    return paths


def _owns_headings(headings: list[dict]) -> list[dict]:
    found: list[dict] = []
    for heading in headings:
        if heading["level"] not in (2, 3, 4):
            continue
        name = _strip_prefix(normalize_heading(heading["text"]))
        if name.startswith("owns") or name.startswith("files you own"):
            found.append(heading)
    found.sort(key=lambda heading: heading["line"])
    return found


def atlas_names(text: str, headings: list[dict], current: list[dict]) -> list[str]:
    """Names from every Interface and Owns heading (levels 2 to 4), in file order."""
    names: list[str] = []
    owned: list[str] = []
    seen: set[str] = set()

    def add(name: str | None) -> None:
        if name is None or len(name) < 4:
            return
        if name in ATLAS_IGNORED_NAMES or name in seen:
            return
        if len(names) >= ATLAS_MAX_NAMES:
            return
        seen.add(name)
        names.append(name)

    owns = {id(heading) for heading in _owns_headings(headings)}
    selected: list[tuple[int, str, dict]] = []
    for heading in headings:
        if heading["level"] not in (2, 3, 4):
            continue
        if id(heading) in owns:
            selected.append((heading["line"], "owns", heading))
        elif "interface" in normalize_heading(heading["text"]):
            selected.append((heading["line"], "interface", heading))
    selected.sort(key=lambda item: item[0])

    for _, kind, heading in selected:
        body = text[heading["body"] : heading["end"]]
        if kind == "owns":
            for path in _owns_paths(body):
                before = len(names)
                add(path)
                if len(names) > before:
                    owned.append(path)
            continue
        for match in INTERFACE_TOKEN_RE.finditer(body):
            if match.group(1) is not None:
                parsed = _name_from_backtick(match.group(1))
                if parsed is None:
                    continue
                name, qualified = parsed
                if not qualified and _plain_backtick_word(name):
                    continue
                add(name)
            else:
                add(match.group(2))
    return _AtlasNames(names, owned)


def _one_line(text: object) -> str:
    return " ".join(str(text).split())


def _import_atlas(root: str) -> object:
    path = os.path.join(root, "tools", "crpg-atlas", "atlas.py")
    spec = importlib.util.spec_from_file_location("_crpg_atlas_brief", path)
    if spec is None or spec.loader is None:
        raise ImportError(f"cannot load {path}")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def _node_path(node: dict) -> str:
    span = node.get("span")
    if isinstance(span, dict) and isinstance(span.get("path"), str):
        return span["path"]
    path = node.get("path")
    return path if isinstance(path, str) else ""


def _exact_matches(atlas: object, index: object, name: str) -> list[dict]:
    matches: list[dict] = []
    for node in index.graph.get("nodes", []):
        if not isinstance(node, dict):
            continue
        kind = node.get("kind")
        if kind in ("symbol", "module", "crate") and node.get("name") == name:
            matches.append(node)
        elif kind == "file" and node.get("path") == name:
            matches.append(node)
    rank = getattr(atlas, "NODE_KIND_RANK", {})
    matches.sort(
        key=lambda node: (
            rank.get(node.get("kind"), len(rank)),
            str(node.get("id")),
        )
    )
    return matches


def _used_by(index: object, node: dict) -> str:
    edge_kind = "depends_on" if node.get("kind") == "crate" else "imports"
    sources: set[str] = set()
    for edge in index.in_edges.get(node.get("id"), []):
        if edge.get("kind") != edge_kind:
            continue
        source_id = edge.get("from")
        source_node = index.nodes_by_id.get(source_id) if isinstance(source_id, str) else None
        name = source_node.get("name") if isinstance(source_node, dict) else source_id
        if isinstance(name, str) and name:
            sources.add(name)
    ordered = sorted(sources)
    if not ordered:
        return ""
    text = ", ".join(ordered[:ATLAS_MAX_USED_BY])
    if len(ordered) > ATLAS_MAX_USED_BY:
        text += f" (+{len(ordered) - ATLAS_MAX_USED_BY})"
    return text


def _tests(index: object, node: dict) -> str:
    targets: set[str] = set()
    for edge in index.out_edges.get(node.get("id"), []):
        if edge.get("kind") != "tested_by":
            continue
        target_id = edge.get("to")
        target = index.nodes_by_id.get(target_id) if isinstance(target_id, str) else None
        label: object = None
        if isinstance(target, dict):
            label = target.get("qualified_name")
            if not isinstance(label, str) or not label:
                label = target.get("name")
            if (not isinstance(label, str) or not label) and isinstance(target.get("path"), str):
                stem = os.path.splitext(os.path.basename(target["path"]))[0]
                label = f"{stem}::{target.get('name')}"
        if label is None:
            label = target_id
        if isinstance(label, str) and label:
            targets.add(label)
    ordered = sorted(targets)
    if not ordered:
        return ""
    text = ", ".join(ordered[:ATLAS_MAX_TESTS])
    if len(ordered) > ATLAS_MAX_TESTS:
        text += f" (+{len(ordered) - ATLAS_MAX_TESTS})"
    return text


def _atlas_match_line(atlas: object, index: object, node: dict, name: str) -> str:
    parts = [f"`{name}` ({node.get('kind')}) {atlas.node_location(node)}"]
    used = _used_by(index, node)
    if used:
        parts.append(f"used by: {used}")
    tests = _tests(index, node)
    if tests:
        parts.append(f"tests: {tests}")
    return " · ".join(parts)


# --------------------------------------------------------------------------
# owned-file facts (T229b)


_OUTLINE_VIS = r"(?:pub(?:\((?:crate|super)\))?\s+)?"
_OUTLINE_FN_RE = re.compile(
    r"^" + _OUTLINE_VIS + r"(?:(?:async|const|unsafe|extern\s+\"[^\"]*\")\s+)*"
    r"fn\s+([A-Za-z_][A-Za-z0-9_]*)"
)
_OUTLINE_KEYWORD_RES = [
    re.compile(r"^" + _OUTLINE_VIS + r"struct\s+([A-Za-z_][A-Za-z0-9_]*)"),
    re.compile(r"^" + _OUTLINE_VIS + r"enum\s+([A-Za-z_][A-Za-z0-9_]*)"),
    re.compile(r"^" + _OUTLINE_VIS + r"trait\s+([A-Za-z_][A-Za-z0-9_]*)"),
    re.compile(r"^" + _OUTLINE_VIS + r"type\s+([A-Za-z_][A-Za-z0-9_]*)"),
    re.compile(r"^" + _OUTLINE_VIS + r"const\s+(?:mut\s+)?([A-Za-z_][A-Za-z0-9_]*)"),
    re.compile(r"^" + _OUTLINE_VIS + r"static\s+(?:mut\s+)?([A-Za-z_][A-Za-z0-9_]*)"),
    re.compile(r"^" + _OUTLINE_VIS + r"mod\s+([A-Za-z_][A-Za-z0-9_]*)"),
    re.compile(r"^" + _OUTLINE_VIS + r"macro_rules!\s*([A-Za-z_][A-Za-z0-9_]*)"),
]
_OUTLINE_TESTS_MOD_RE = re.compile(
    r"^" + _OUTLINE_VIS + r"mod\s+tests\b"
)


def _drop_generics(text: str) -> str:
    out: list[str] = []
    depth = 0
    for char in text:
        if char == "<":
            depth += 1
        elif char == ">":
            if depth > 0:
                depth -= 1
            else:
                out.append(char)
        elif depth == 0:
            out.append(char)
    return "".join(out)


def _outline_impl_name(line: str) -> str | None:
    match = re.match(r"^" + _OUTLINE_VIS + r"impl\b(.*)$", line)
    if match is None:
        return None
    rest = match.group(1)
    for separator in ("{", ";"):
        position = rest.find(separator)
        if position != -1:
            rest = rest[:position]
    where = re.search(r"\bwhere\b", rest)
    if where is not None:
        rest = rest[: where.start()]
    rest = _drop_generics(rest)
    rest = " ".join(rest.split())
    if not rest:
        return None
    pieces = rest.split(" for ", 1)
    if len(pieces) == 2 and pieces[0].strip() and pieces[1].strip():
        return f"impl {pieces[0].strip()} for {pieces[1].strip()}"
    return f"impl {rest}"


def _outline_item_name(line: str) -> str | None:
    if not line or line[0].isspace():
        return None
    match = _OUTLINE_FN_RE.match(line)
    if match is not None:
        return match.group(1)
    for pattern in _OUTLINE_KEYWORD_RES:
        match = pattern.match(line)
        if match is not None:
            return match.group(1)
    return _outline_impl_name(line)


def _outline_items(lines: list[str]) -> tuple[list[tuple[str, int]], int | None]:
    """Top-level items as (name, line), plus the cfg(test) mod tests line."""
    items: list[tuple[str, int]] = []
    tests_mod_line: int | None = None
    index = 0
    count = len(lines)
    while index < count:
        line = lines[index]
        lineno = index + 1
        if line.startswith("#[cfg(test)]"):
            rest = line[len("#[cfg(test)]") :].strip()
            if rest and _OUTLINE_TESTS_MOD_RE.match(rest):
                items.append(("tests mod", lineno))
                tests_mod_line = lineno
                break
            lookahead = index + 1
            while lookahead < count:
                candidate = lines[lookahead].strip()
                if not candidate or (candidate.startswith("#[") and candidate.endswith("]")):
                    lookahead += 1
                    continue
                break
            if lookahead < count and _OUTLINE_TESTS_MOD_RE.match(lines[lookahead]):
                items.append(("tests mod", lookahead + 1))
                tests_mod_line = lookahead + 1
                break
            index += 1
            continue
        item = _outline_item_name(line)
        if item is not None:
            items.append((item, lineno))
        index += 1
    return items, tests_mod_line


def _file_nodes(index: object, path: str) -> tuple[list[dict], list[dict]]:
    modules: list[dict] = []
    symbols: list[dict] = []
    for node in index.graph.get("nodes", []):
        if not isinstance(node, dict):
            continue
        if _node_path(node) != path:
            continue
        kind = node.get("kind")
        if kind == "module":
            modules.append(node)
        elif kind == "symbol":
            symbols.append(node)
    return modules, symbols


def _capped_join(items: list[str], cap: int) -> str:
    text = ", ".join(items[:cap])
    if len(items) > cap:
        text += f" (+{len(items) - cap})"
    return text


def _file_uses(atlas: object, index: object, path: str, modules: list[dict]) -> str:
    targets: dict[str, tuple[str, str, str]] = {}
    for module in modules:
        module_id = module.get("id")
        if not isinstance(module_id, str):
            continue
        for edge in index.out_edges.get(module_id, []):
            if edge.get("kind") != "imports":
                continue
            target_id = edge.get("to")
            if not isinstance(target_id, str):
                continue
            target = index.nodes_by_id.get(target_id)
            if not isinstance(target, dict):
                continue
            target_path = _node_path(target)
            if target_path == path:
                continue
            name = target.get("name")
            if not isinstance(name, str) or not name:
                continue
            targets[target_id] = (target_path, name, atlas.node_location(target))
    ordered = sorted(targets.values(), key=lambda item: (item[0], item[1], item[2]))
    if not ordered:
        return ""
    return _capped_join([f"{name} {location}" for _, name, location in ordered], 12)


def _file_used_by(index: object, path: str, nodes: list[dict]) -> str:
    names: set[str] = set()
    for node in nodes:
        node_id = node.get("id")
        if not isinstance(node_id, str):
            continue
        for edge in index.in_edges.get(node_id, []):
            if edge.get("kind") != "imports":
                continue
            source_id = edge.get("from")
            if not isinstance(source_id, str):
                continue
            source = index.nodes_by_id.get(source_id)
            if not isinstance(source, dict):
                continue
            if source.get("kind") != "module":
                continue
            if _node_path(source) == path:
                continue
            name = source.get("name")
            if isinstance(name, str) and name:
                names.add(name)
    if not names:
        return ""
    return _capped_join(sorted(names), 12)


def _file_tests(index: object, nodes: list[dict]) -> str:
    files: dict[str, set[str]] = {}
    for node in nodes:
        node_id = node.get("id")
        if not isinstance(node_id, str):
            continue
        for edge in index.out_edges.get(node_id, []):
            if edge.get("kind") != "tested_by":
                continue
            target_id = edge.get("to")
            if not isinstance(target_id, str):
                continue
            target = index.nodes_by_id.get(target_id)
            if not isinstance(target, dict):
                continue
            target_path = _node_path(target)
            if not target_path:
                continue
            files.setdefault(target_path, set()).add(target_id)
    if not files:
        return ""
    ordered = sorted(files.items(), key=lambda item: (-len(item[1]), item[0]))
    return _capped_join(
        [f"{path} ({len(test_ids)})" for path, test_ids in ordered], 6
    )


def file_facts(atlas: object, index: object, path: str, root: str) -> list[str]:
    """The pre-answered lines for one owned `.rs` file (B1 to B5)."""
    full_path = os.path.join(root, *path.split("/"))
    try:
        with open(full_path, encoding="utf-8", errors="replace") as handle:
            text = handle.read()
    except OSError:
        return [f"`{path}` · 0 lines · items:"]
    lines = text.splitlines()
    items, tests_mod_line = _outline_items(lines)
    shown = [f"{name}:{lineno}" for name, lineno in items[:40]]
    item_text = ", ".join(shown)
    extra = len(items) - 40
    if extra > 0:
        item_text += f" (+{extra})"
    outline = f"`{path}` · {len(lines)} lines · items: {item_text}".rstrip()
    result = [outline]
    modules, symbols = _file_nodes(index, path)
    uses = _file_uses(atlas, index, path, modules)
    if uses:
        result.append(f"  uses: {uses}")
    used_by = _file_used_by(index, path, modules + symbols)
    if used_by:
        result.append(f"  used by: {used_by}")
    tests = _file_tests(index, modules + symbols)
    if tests:
        result.append(f"  tests: {tests}")
    elif tests_mod_line is not None:
        result.append(f"  tests: none in the index (it cannot see tests that run a binary); the module's own tests mod:{tests_mod_line}")
    return result


def _path_exists(root: str, path: str) -> bool:
    try:
        return os.path.isfile(os.path.join(root, *path.split("/")))
    except OSError:
        return False


def _graph_has_path(index: object, path: str) -> bool:
    for node in index.graph.get("nodes", []):
        if isinstance(node, dict) and _node_path(node) == path:
            return True
    return False


def _mark_file_block(lines: list[str]) -> list[str]:
    marked = list(lines)
    for position in (1, 2, 3):
        if position < len(marked):
            marked[position] = "* " + marked[position]
            break
    return marked


def atlas_section(names: list[str], graph_path: str, root: str) -> list[str]:
    """The pre-answered Atlas lines for `names`, at most 40 lines."""
    if not names:
        return ["No names in the contract's Interface or Owns sections to look up in the Atlas."]
    if not graph_path or not os.path.isfile(graph_path):
        return [
            f"No Atlas graph at {graph_path}; build it with "
            "tools/crpg-atlas/analyzer/atlas_index.py."
        ]
    try:
        atlas = _import_atlas(root)
    except Exception as error:
        return [f"Atlas unavailable: {_one_line(error)}"]
    try:
        graph = atlas.load_graph(graph_path)
    except atlas.GraphError as error:
        message = _one_line(error)
        if message.startswith("cannot read graph") or message.startswith("cannot parse graph"):
            return [f"Atlas graph unreadable: {message}"]
        return [f"Atlas graph schema refused: {message}"]
    except Exception as error:
        return [f"Atlas graph unreadable: {_one_line(error)}"]
    try:
        index = atlas.Index(graph)
        freshness = atlas.compute_freshness(graph, root)
    except Exception as error:
        return [f"Atlas graph unreadable: {_one_line(error)}"]

    changed = set(freshness.changed_files) if not freshness.fresh else set()
    owned_paths = getattr(names, "owned_paths", None)
    explicit_ownership = owned_paths is not None
    normalised: list[tuple[str, bool]] = []
    for original in names:
        if _looks_like_path(original):
            for expanded in _owned_token_expansions(original):
                if explicit_ownership:
                    owned = expanded in owned_paths or original in owned_paths
                else:
                    owned = False
                normalised.append((expanded, owned))
        else:
            normalised.append((original, False))

    entries: list[tuple[list[str], list[str]]] = []
    if not freshness.fresh:
        behind = freshness.distance if isinstance(freshness.distance, int) else 0
        entries.append(
            (
                [
                    f"Index is {behind} commits behind; lines marked * point at files "
                    "changed since: check those by hand."
                ],
                [],
            )
        )

    unmatched: list[str] = []
    new_files: list[str] = []

    def append_matches(name: str) -> bool:
        matches = _exact_matches(atlas, index, name)
        if not matches:
            return False
        for node in matches[:ATLAS_MAX_MATCHES]:
            line = _atlas_match_line(atlas, index, node, name)
            if not freshness.fresh and _node_path(node) in changed:
                line = "* " + line
            entries.append(([line], [name]))
        return True

    for name, owned in normalised:
        path_like = _looks_like_path(name)
        if path_like:
            exists = _path_exists(root, name)
            is_rs = name.endswith(".rs")
            if owned:
                if exists and is_rs:
                    block = file_facts(atlas, index, name, root)
                    if not freshness.fresh and name in changed:
                        block = _mark_file_block(block)
                    entries.append((block, [name]))
                    continue
                if exists:
                    append_matches(name)
                    continue
                new_files.append(name)
                append_matches(name)
                continue
            if exists and is_rs:
                matches = _exact_matches(atlas, index, name)
                modules, symbols = _file_nodes(index, name)
                if (
                    not matches
                    or modules
                    or not symbols
                    or (not freshness.fresh and name in changed)
                ):
                    block = file_facts(atlas, index, name, root)
                    if not freshness.fresh and name in changed:
                        block = _mark_file_block(block)
                    entries.append((block, [name]))
                    continue
                if append_matches(name):
                    continue
            elif exists:
                append_matches(name)
                continue
            elif is_rs or not _graph_has_path(index, name):
                new_files.append(name)
                append_matches(name)
                continue
        if not append_matches(name):
            unmatched.append(name)

    if new_files:
        ordered_new = sorted(set(new_files))
        entries.append(
            (
                ["New files (do not exist yet): " + ", ".join(ordered_new)],
                list(ordered_new),
            )
        )
    if unmatched:
        entries.append(
            (
                [
                    "Not in the index (new, private, or added since it was built): "
                    + ", ".join(sorted(unmatched))
                ],
                list(unmatched),
            )
        )
    total_lines = sum(len(block) for block, _ in entries)
    if total_lines <= ATLAS_MAX_LINES:
        return [line for block, _ in entries for line in block]
    limit = ATLAS_MAX_LINES - 1
    kept: list[str] = []
    hidden: set[str] = set()
    used = 0
    cut = False
    for block, entry_names in entries:
        if not cut and used + len(block) <= limit:
            kept.extend(block)
            used += len(block)
        else:
            cut = True
            hidden.update(entry_names)
    kept.append(f"… {len(hidden)} more names not shown")
    return kept


# --------------------------------------------------------------------------
# build


def build(task_id: str, text: str, root: str) -> tuple[str, dict]:
    headings, sections, _ = parse(text)
    current = select_current(sections)
    current_lines = {section["line"] for section in current}
    crates = extract_crates(text, sections)
    title = extract_title(text, task_id)
    crate = crates[0] if len(crates) == 1 else None

    route = (
        f"Route: <MANAGER: role> on <MANAGER: model> · Slot <MANAGER> · "
        f"Branch task/{task_id}-<MANAGER: slug> · Attempt 1"
    )
    references = " and ".join(section_reference(task_id, section) for section in current)
    contract = f"Contract: {references}. The contract wins over this brief."

    read_first = ["- AGENTS.md"]
    read_first += [f"- crates/{name}/AGENTS.md" for name in crates]
    read_first += [f"- {section_reference(task_id, section)}" for section in current]
    # T225: point workers at the CRPG Atlas before grep (the graph lives in
    # the main checkout's gitignored `.atlas/`; a slot has none of its own).
    graph = os.path.join(root, ".atlas", "graph.json").replace("\\", "/")
    read_first.append(
        "- Architecture questions (where is X, what uses Y, which ADR or doc governs Z): "
        f"ask the CRPG Atlas first, `python tools/crpg-atlas/atlas.py --graph {graph} "
        "where|deps|tests|why <text>`. Its answers cite sources; a `STALE` first line "
        "lists files changed since the index, so check those by hand. Grep only for "
        "what it cannot answer."
    )

    interface = build_interface(text, headings, current)
    atlas_lines = atlas_section(atlas_names(text, headings, current), graph, root)

    # Title words, deduplicated case-insensitively: `Zebra zebra` must score
    # like `zebra` in recall, not double it.
    title_words: list[str] = []
    seen: set[str] = set()
    for word in re.findall(r"[0-9A-Za-z_]+", title):
        key = word.lower()
        if key in seen:
            continue
        seen.add(key)
        title_words.append(word)
    related_lines = [recall.format_hit(hit) for hit in recall.search(title_words, root)[:10]]
    related = "\n".join(related_lines) if related_lines else "None found."

    acceptance = extract_acceptance(text, headings, current, crate)

    blocks: list[str] = [
        f"# Brief — {task_id} · {title}",
        route,
        contract,
        "",
        "## Goal",
        FIXED_SECTIONS[0][1],
        "",
        "## Files you own",
        FIXED_SECTIONS[1][1],
        "",
        "## Read first, and nothing else unless you must",
        "\n".join(read_first),
        "",
        "## Interface",
        interface.rstrip("\n") if interface.endswith("\n") else interface,
        "",
        ATLAS_HEADING,
        "\n".join(atlas_lines),
        "",
        "## Example to follow (follow-on tasks)",
        FIXED_SECTIONS[2][1],
        "",
        "## Related memory",
        related,
        "",
        "## Acceptance — your stopping condition",
        acceptance,
        "",
        "## Out of scope",
        FIXED_SECTIONS[3][1],
        "",
        "## Stop and report instead of working around if",
        STOP_TEXT,
        "",
        "## Size budget",
        FIXED_SECTIONS[4][1],
        "",
        "## Commit",
        f"`git add` your files and commit once as `{task_id}: <summary>`. Never push, merge,\n"
        "rebase or switch branches.",
        "",
        "## Report",
        REPORT_TEXT,
    ]
    brief = "\n".join(blocks) + "\n"

    document = {
        "tool": "brief",
        "version": 1,
        "task": task_id,
        "sections": [
            {
                "heading": section["text"],
                "start": section["line"],
                "end": section["end_line"],
                "kind": classify_heading(section["text"]),
                "current": section["line"] in current_lines,
            }
            for section in sections
        ],
        "bytes_in": len(text.encode("utf-8")),
        "bytes_out": len(brief.encode("utf-8")),
        "atlas_lines": len(atlas_lines),
    }
    return brief, document


# --------------------------------------------------------------------------
# driver


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        prog="brief.py",
        description="Write the TEMPLATES §1 brief skeleton for a task; exit 0 or 2.",
    )
    parser.add_argument("task", metavar="ID", help="the task ID, e.g. T023b")
    parser.add_argument("--out", metavar="PATH", help="write the brief to PATH instead of stdout")
    parser.add_argument("--json", action="store_true", help="print one JSON object")
    return parser


def main(argv: list[str] | None = None) -> int:
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
    args = build_parser().parse_args(argv)
    task_id = args.task
    try:
        root = recall.find_repo_root()
    except recall.UsageError as error:
        print(f"error: {error}", file=sys.stderr)
        return 2

    path = os.path.join(root, "tasks", task_id + ".md")
    if not os.path.isfile(path):
        if args.json:
            print(
                json.dumps(
                    {
                        "tool": "brief",
                        "version": 1,
                        "task": task_id,
                        "error": "no-task",
                        "sections": [],
                        "bytes_in": 0,
                        "bytes_out": 0,
                        "atlas_lines": 0,
                    }
                )
            )
        else:
            print("no-task")
        return 2

    with open(path, encoding="utf-8", newline="") as handle:
        text = handle.read()

    try:
        brief, document = build(task_id, text, root)
    except recall.UsageError as error:
        print(f"error: {error}", file=sys.stderr)
        return 2

    if args.out:
        with open(args.out, "w", encoding="utf-8", newline="") as handle:
            handle.write(brief)
    if args.json:
        print(json.dumps(document))
    elif not args.out:
        sys.stdout.write(brief)
    return 0


if __name__ == "__main__":
    sys.exit(main())
