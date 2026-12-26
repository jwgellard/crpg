#!/usr/bin/env python3
"""CRPG Atlas agent query CLI (T221).

Answers architecture questions from a CRPG Atlas graph, with evidence and the
graph's freshness in every answer. Python standard library only and strictly
read-only: it never writes to the repository or anywhere else.

Usage:
    python tools/crpg-atlas/atlas.py [--graph PATH] [--repo PATH]
        [--json] [--full] [--strict] <command> ...

Commands:
    status                 graph summary, counts by kind and freshness
    where <text>           find nodes by name, qualified_name or path
    deps <node> [--kind K] out-edges and in-edges grouped by edge kind
    tests <node>           tested_by edges of the node and what it contains
    why <node>             decided_by/documented_by, including contains ancestors
    evidence <edge> [--source]  every field of one edge, optionally its source

Exit codes: 0 answered, 1 nothing found/ambiguous/stale under --strict,
2 usage or graph error.
"""

from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys
from collections import Counter, deque

SCHEMA_PREFIX = "crpg-atlas-graph/0."
ANALYZER_HINT = "run tools/crpg-atlas/analyzer/atlas_index.py to build the graph"
TOTAL_CAP = 40
WHERE_LIMIT = 10
CHANGED_LIST_CAP = 10
SOURCE_LINE_CAP = 12

NODE_KIND_ORDER = [
    "crate",
    "module",
    "file",
    "symbol",
    "test",
    "adr",
    "document",
    "task",
    "feature",
    "package",
]
EDGE_KIND_ORDER = [
    "contains",
    "depends_on",
    "imports",
    "references",
    "documented_by",
    "decided_by",
    "tested_by",
]
NODE_KIND_RANK = {kind: index for index, kind in enumerate(NODE_KIND_ORDER)}
EDGE_FIELD_ORDER = [
    "id",
    "kind",
    "from",
    "to",
    "direction",
    "evidence_class",
    "extractor",
    "sources",
    "no_source_reason",
    "graph_revision",
    "unresolved",
    "attrs",
]
CAVEAT_FALLBACK = "tested_by means a test directly names the symbol; it is not coverage."


class UsageError(Exception):
    """A condition that makes the tool exit 2 with a diagnostic."""


class GraphError(Exception):
    """A graph that is missing, unreadable or not an Atlas 0.* graph."""


def run_git(repo: str, args: list[str]) -> subprocess.CompletedProcess[str]:
    try:
        return subprocess.run(
            ["git", "-C", repo, *args],
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
        )
    except OSError as error:  # pragma: no cover - git is a prerequisite
        raise UsageError(f"cannot run git: {error}") from error


def find_repo_root(start: str) -> str:
    result = run_git(start, ["rev-parse", "--show-toplevel"])
    if result.returncode != 0 or not result.stdout.strip():
        raise UsageError("not inside a git checkout; pass --repo PATH")
    return result.stdout.strip()


def load_graph(path: str) -> dict:
    try:
        with open(path, encoding="utf-8") as handle:
            graph = json.load(handle)
    except OSError as error:
        raise GraphError(f"cannot read graph {path}: {error}") from error
    except json.JSONDecodeError as error:
        raise GraphError(f"cannot parse graph {path}: {error}") from error
    if not isinstance(graph, dict):
        raise GraphError(f"graph {path} is not a JSON object")
    version = graph.get("schema_version")
    if not isinstance(version, str) or not version.startswith(SCHEMA_PREFIX):
        raise GraphError(
            f"unsupported schema_version {version!r} in {path}; expected {SCHEMA_PREFIX}*"
        )
    snapshot = graph.get("snapshot")
    if not isinstance(snapshot, dict):
        raise GraphError(f"graph {path} has no snapshot object")
    if not isinstance(graph.get("nodes"), list) or not isinstance(graph.get("edges"), list):
        raise GraphError(f"graph {path} must carry nodes and edges arrays")
    if not isinstance(snapshot.get("commit"), str):
        raise GraphError(f"graph {path} has no snapshot.commit")
    for node in graph["nodes"]:
        if not isinstance(node, dict) or not isinstance(node.get("id"), str):
            raise GraphError(f"graph {path} contains a node without an id")
    for edge in graph["edges"]:
        if not isinstance(edge, dict) or not isinstance(edge.get("id"), str):
            raise GraphError(f"graph {path} contains an edge without an id")
    return graph


class Index:
    """Lookup tables over one graph."""

    def __init__(self, graph: dict) -> None:
        self.graph = graph
        self.nodes_by_id: dict[str, dict] = {}
        self.out_edges: dict[str, list[dict]] = {}
        self.in_edges: dict[str, list[dict]] = {}
        self.edges_by_id: dict[str, dict] = {}
        for node in graph["nodes"]:
            self.nodes_by_id[node["id"]] = node
        for edge in graph["edges"]:
            self.edges_by_id[edge["id"]] = edge
            source = edge.get("from")
            target = edge.get("to")
            if isinstance(source, str):
                self.out_edges.setdefault(source, []).append(edge)
            if isinstance(target, str):
                self.in_edges.setdefault(target, []).append(edge)


class Freshness:
    def __init__(
        self,
        fresh: bool,
        stale_reason: str | None,
        changed_files: list[str],
        changed_file_count: int,
        head: str | None = None,
        distance: int | None = None,
    ) -> None:
        self.fresh = fresh
        self.stale_reason = stale_reason
        self.changed_files = changed_files
        self.changed_file_count = changed_file_count
        self.head = head
        self.distance = distance


def is_relevant_change(path: str) -> bool:
    name = path.rsplit("/", 1)[-1]
    return path.endswith(".rs") or name == "Cargo.toml" or path.endswith(".md")


def compute_freshness(graph: dict, repo: str) -> Freshness:
    commit = graph["snapshot"].get("commit", "")
    head_result = run_git(repo, ["rev-parse", "HEAD"])
    if head_result.returncode != 0 or not head_result.stdout.strip():
        detail = head_result.stderr.strip() or "git rev-parse HEAD failed"
        return Freshness(False, f"cannot determine HEAD: {detail}", [], 0)
    head = head_result.stdout.strip()
    if head == commit:
        return Freshness(True, None, [], 0, head=head, distance=0)

    known = run_git(repo, ["rev-parse", "--verify", "--quiet", f"{commit}^{{commit}}"])
    if known.returncode != 0 or not known.stdout.strip():
        return Freshness(
            False,
            f"graph commit {commit} is unknown to git",
            [],
            0,
            head=head,
        )

    distance: int | None = None
    distance_result = run_git(repo, ["rev-list", "--count", f"{commit}..HEAD"])
    if distance_result.returncode == 0 and distance_result.stdout.strip().isdigit():
        distance = int(distance_result.stdout.strip())

    diff_result = run_git(repo, ["diff", "--name-only", commit])
    if diff_result.returncode != 0:
        detail = diff_result.stderr.strip() or "git diff failed"
        return Freshness(
            False,
            f"HEAD {head[:12]} differs from graph commit {commit[:12]}; {detail}",
            [],
            0,
            head=head,
            distance=distance,
        )
    all_changed = sorted(
        {line.strip() for line in diff_result.stdout.splitlines() if line.strip()}
    )
    changed = [path for path in all_changed if is_relevant_change(path)]
    count = len(changed)
    reason = f"HEAD {head[:12]} differs from graph commit {commit[:12]}"
    if distance is not None:
        reason += f" ({distance} commit(s) behind)"
    reason += f"; {count} changed file(s) since the graph commit"
    return Freshness(
        False,
        reason,
        changed[:CHANGED_LIST_CAP],
        count,
        head=head,
        distance=distance,
    )


def stale_line(freshness: Freshness) -> str:
    return f"STALE: {freshness.stale_reason}"


def with_stale(lines: list[str], freshness: Freshness) -> list[str]:
    if freshness.fresh:
        return lines
    return [stale_line(freshness)] + lines


def node_summary(node: dict) -> dict:
    return {
        "id": node.get("id"),
        "kind": node.get("kind"),
        "name": node.get("name"),
        "path": node.get("path"),
        "span": node.get("span"),
    }


def node_location(node: dict) -> str:
    span = node.get("span")
    if (
        isinstance(span, dict)
        and isinstance(span.get("path"), str)
        and span.get("start_line") is not None
    ):
        return f"{span['path']}:{span['start_line']}"
    path = node.get("path")
    return path if isinstance(path, str) and path else "-"


def node_text_line(node: dict) -> str:
    kind = node.get("kind")
    name = node.get("name")
    return f"{kind} {name} \u00b7 {node.get('id')} \u00b7 {node_location(node)}"


def edge_first_source(edge: dict) -> str:
    sources = edge.get("sources")
    if isinstance(sources, list) and sources:
        source = sources[0]
        if isinstance(source, dict):
            return f"{source.get('path')}:{source.get('start_line')}"
    reason = edge.get("no_source_reason")
    if isinstance(reason, str) and reason:
        return reason
    return "no source"


def edge_summary(edge: dict) -> dict:
    extractor = edge.get("extractor")
    if not isinstance(extractor, dict):
        extractor = {}
    sources = edge.get("sources")
    if not isinstance(sources, list):
        sources = []
    return {
        "id": edge.get("id"),
        "kind": edge.get("kind"),
        "from": edge.get("from"),
        "to": edge.get("to"),
        "evidence_class": edge.get("evidence_class"),
        "extractor": {
            "name": extractor.get("name"),
            "version": extractor.get("version"),
        },
        "sources": sources,
        "no_source_reason": edge.get("no_source_reason"),
    }


def is_subsequence(needle: str, haystack: str) -> bool:
    needle = needle.lower()
    haystack = haystack.lower()
    if not needle:
        return False
    position = 0
    for char in haystack:
        if char == needle[position]:
            position += 1
            if position == len(needle):
                return True
    return False


def match_tier(node: dict, query: str) -> int | None:
    """0 exact, 1 prefix, 2 substring, 3 case-insensitive subsequence."""
    if not query:
        return None
    best: int | None = None
    for field_name in ("name", "qualified_name", "path"):
        value = node.get(field_name)
        if not isinstance(value, str) or not value:
            continue
        if value == query:
            tier = 0
        elif value.startswith(query):
            tier = 1
        elif query in value:
            tier = 2
        elif is_subsequence(query, value):
            tier = 3
        else:
            continue
        if best is None or tier < best:
            best = tier
        if best == 0:
            break
    return best


def rank_nodes(index: Index, query: str) -> list[tuple[int, dict]]:
    matches: list[tuple[int, dict]] = []
    for node in index.graph["nodes"]:
        tier = match_tier(node, query)
        if tier is not None:
            matches.append((tier, node))
    matches.sort(
        key=lambda item: (
            item[0],
            NODE_KIND_RANK.get(item[1].get("kind"), len(NODE_KIND_ORDER)),
            str(item[1].get("id")),
        )
    )
    return matches


def resolve_node(index: Index, text: str) -> tuple[str, dict | list[dict]]:
    if text in index.nodes_by_id:
        return "ok", index.nodes_by_id[text]
    matches = rank_nodes(index, text)
    if not matches:
        return "not_found", []
    top_tier = matches[0][0]
    top = [node for tier, node in matches if tier == top_tier]
    if len(top) == 1:
        return "ok", top[0]
    top.sort(
        key=lambda node: (
            NODE_KIND_RANK.get(node.get("kind"), len(NODE_KIND_ORDER)),
            str(node.get("id")),
        )
    )
    return "ambiguous", top


def resolution_lines(status: str, text: str, payload: object, extra: list[str] | None = None) -> list[str]:
    if status == "not_found":
        lines = [f"NOT FOUND {text}"]
    else:
        nodes = payload if isinstance(payload, list) else []
        lines = [f"AMBIGUOUS {text}: {len(nodes)} candidates at top rank"]
        lines.extend(node_text_line(node) for node in nodes)
    if extra:
        lines.extend(extra)
    return lines


def ordered_kinds(counter: Counter, order: list[str]) -> list[str]:
    kinds = [kind for kind in order if counter.get(kind)]
    kinds.extend(sorted(kind for kind in counter if kind not in order and counter[kind]))
    return kinds


def ordered_edge_groups(edges: list[dict]) -> list[tuple[str, list[dict]]]:
    grouped: dict[str, list[dict]] = {}
    for edge in edges:
        grouped.setdefault(str(edge.get("kind")), []).append(edge)
    kinds = [kind for kind in EDGE_KIND_ORDER if kind in grouped]
    kinds.extend(sorted(kind for kind in grouped if kind not in EDGE_KIND_ORDER))
    result: list[tuple[str, list[dict]]] = []
    for kind in kinds:
        group = sorted(grouped[kind], key=lambda edge: str(edge.get("id")))
        result.append((kind, group))
    return result


def other_end_text(index: Index, edge: dict, direction: str) -> str:
    other_id = edge.get("to") if direction == "out" else edge.get("from")
    if other_id is None:
        return "(unresolved target)"
    node = index.nodes_by_id.get(other_id)
    if node:
        return f"{node.get('name')} [{other_id}]"
    return str(other_id)


def deps_entry_line(index: Index, edge: dict, direction: str) -> str:
    other = other_end_text(index, edge, direction)
    return (
        f"    {other} \u00b7 [{edge.get('evidence_class')}] "
        f"{edge_first_source(edge)} \u00b7 edge {edge.get('id')}"
    )


def graph_caveat(graph: dict) -> str:
    snapshot = graph.get("snapshot")
    if isinstance(snapshot, dict):
        gaps = snapshot.get("known_gaps")
        if isinstance(gaps, list):
            for gap in gaps:
                if isinstance(gap, str) and "tested_by" in gap:
                    return gap
    return CAVEAT_FALLBACK


def field_value_text(value: object) -> str:
    if value is None:
        return "null"
    if isinstance(value, bool):
        return "true" if value else "false"
    if isinstance(value, (dict, list)):
        return json.dumps(value, ensure_ascii=False)
    return str(value)


def source_status(repo: str, commit: str, path: str) -> tuple[bool | None, str]:
    result = run_git(repo, ["diff", "--quiet", commit, "--", path])
    if result.returncode == 0:
        return False, "unchanged"
    if result.returncode == 1:
        return True, "changed"
    return None, "unknown"


def read_source_block(repo: str, commit: str, source: dict) -> tuple[dict, list[str]]:
    path = source.get("path")
    start = source.get("start_line")
    end = source.get("end_line")
    if not isinstance(path, str):
        path = ""
    if not isinstance(start, int):
        start = 1
    if not isinstance(end, int):
        end = start
    changed, status = source_status(repo, commit, path) if path else (None, "unknown")
    text_lines: list[dict] = []
    text_out: list[str] = []
    error: str | None = None
    truncated = False
    file_path = os.path.join(repo, *path.split("/")) if path else ""
    try:
        with open(file_path, encoding="utf-8", errors="replace") as handle:
            file_lines = handle.read().splitlines()
    except OSError as exc:
        error = str(exc)
        file_lines = []
    if not error:
        last = min(end, len(file_lines))
        wanted = max(0, last - start + 1)
        if wanted > SOURCE_LINE_CAP:
            truncated = True
            last = start + SOURCE_LINE_CAP - 1
        for number in range(start, last + 1):
            if 1 <= number <= len(file_lines):
                entry = {"line": number, "text": file_lines[number - 1]}
                text_lines.append(entry)
                text_out.append(f"    {number:>4} | {file_lines[number - 1]}")
    block = {
        "path": path,
        "start_line": start,
        "end_line": end,
        "changed": changed,
        "status": status,
        "lines": text_lines,
        "truncated": truncated,
        "error": error,
    }
    header = f"source: {path}:{start}-{end} [{status}]"
    if error:
        header += f" (unreadable: {error})"
    elif truncated:
        header += f" (first {SOURCE_LINE_CAP} lines of range)"
    return block, [header] + text_out


def build_parser() -> argparse.ArgumentParser:
    def add_globals(parser: argparse.ArgumentParser, suppress: bool) -> None:
        graph_default = argparse.SUPPRESS if suppress else None
        flag_default = argparse.SUPPRESS if suppress else False
        parser.add_argument(
            "--graph",
            default=graph_default,
            help="graph JSON (default: <repo>/.atlas/graph.json)",
        )
        parser.add_argument(
            "--repo",
            default=graph_default,
            help="repository root (default: git top level of the current directory)",
        )
        parser.add_argument(
            "--json",
            action="store_true",
            default=flag_default,
            help="print one JSON object",
        )
        parser.add_argument(
            "--full",
            action="store_true",
            default=flag_default,
            help="lift the 40-line cap and the where top-10 cap",
        )
        parser.add_argument(
            "--strict",
            action="store_true",
            default=flag_default,
            help="exit 1 when the graph is stale (after printing the answer)",
        )

    parser = argparse.ArgumentParser(
        prog="atlas.py",
        description="Query the CRPG Atlas architecture graph; exit 0, 1 or 2.",
    )
    add_globals(parser, suppress=False)
    subparsers = parser.add_subparsers(dest="command", required=True)

    status_parser = subparsers.add_parser("status", help="graph summary and freshness")
    add_globals(status_parser, suppress=True)

    where_parser = subparsers.add_parser("where", help="find nodes by text")
    add_globals(where_parser, suppress=True)
    where_parser.add_argument("text", metavar="TEXT")

    deps_parser = subparsers.add_parser("deps", help="edges of a node grouped by kind")
    add_globals(deps_parser, suppress=True)
    deps_parser.add_argument("node", metavar="NODE")
    deps_parser.add_argument("--kind", metavar="K", default=None, help="filter by edge kind")

    tests_parser = subparsers.add_parser("tests", help="tested_by edges of a node")
    add_globals(tests_parser, suppress=True)
    tests_parser.add_argument("node", metavar="NODE")

    why_parser = subparsers.add_parser("why", help="decided_by/documented_by evidence")
    add_globals(why_parser, suppress=True)
    why_parser.add_argument("node", metavar="NODE")

    evidence_parser = subparsers.add_parser("evidence", help="every field of one edge")
    add_globals(evidence_parser, suppress=True)
    evidence_parser.add_argument("edge_id", metavar="EDGE_ID")
    evidence_parser.add_argument(
        "--source",
        action="store_true",
        default=False,
        help="print cited source lines and whether the file changed",
    )
    return parser


def emit(
    args: argparse.Namespace,
    graph: dict,
    freshness: Freshness,
    command: str,
    query: object,
    results: list,
    lines: list[str],
    code: int,
    truncated: bool = False,
) -> int:
    if args.json:
        snapshot = graph.get("snapshot", {})
        document = {
            "graph": {
                "schema_version": graph.get("schema_version"),
                "commit": snapshot.get("commit"),
                "indexed_at": snapshot.get("indexed_at"),
                "fresh": bool(freshness.fresh),
                "stale_reason": freshness.stale_reason,
            },
            "command": command,
            "query": query,
            "results": results,
            "truncated": bool(truncated),
        }
        print(json.dumps(document, ensure_ascii=False))
    else:
        if not args.full and len(lines) > TOTAL_CAP:
            lines = lines[:TOTAL_CAP]
        sys.stdout.write("\n".join(lines) + "\n")
    if not freshness.fresh and args.strict:
        return 1
    return code


def cmd_status(args: argparse.Namespace, graph: dict, freshness: Freshness) -> int:
    snapshot = graph.get("snapshot", {})
    node_counts = Counter(
        str(node.get("kind")) for node in graph["nodes"] if isinstance(node, dict)
    )
    edge_counts = Counter(
        str(edge.get("kind")) for edge in graph["edges"] if isinstance(edge, dict)
    )
    node_map = {kind: node_counts[kind] for kind in ordered_kinds(node_counts, NODE_KIND_ORDER)}
    edge_map = {kind: edge_counts[kind] for kind in ordered_kinds(edge_counts, EDGE_KIND_ORDER)}
    truncated = freshness.changed_file_count > len(freshness.changed_files)
    result = {
        "schema_version": graph.get("schema_version"),
        "commit": snapshot.get("commit"),
        "indexed_at": snapshot.get("indexed_at"),
        "fresh": bool(freshness.fresh),
        "stale_reason": freshness.stale_reason,
        "changed_file_count": freshness.changed_file_count,
        "changed_files": list(freshness.changed_files),
        "nodes": node_map,
        "edges": edge_map,
    }
    if freshness.fresh:
        lines = ["FRESH: graph commit matches HEAD"]
    else:
        lines = [stale_line(freshness)]
    lines.extend(
        [
            f"schema_version: {graph.get('schema_version')}",
            f"commit: {snapshot.get('commit')}",
            f"indexed_at: {snapshot.get('indexed_at')}",
            f"nodes: {sum(node_counts.values())} "
            f"({', '.join(f'{kind}={count}' for kind, count in node_map.items())})",
            f"edges: {sum(edge_counts.values())} "
            f"({', '.join(f'{kind}={count}' for kind, count in edge_map.items())})",
        ]
    )
    if not freshness.fresh:
        lines.append(f"changed files: {freshness.changed_file_count}")
        for path in freshness.changed_files:
            lines.append(f"  {path}")
        if truncated:
            lines.append(
                f"  ... +{freshness.changed_file_count - len(freshness.changed_files)} more"
            )
    return emit(args, graph, freshness, "status", None, [result], lines, 0, truncated)


def cmd_where(args: argparse.Namespace, graph: dict, freshness: Freshness, index: Index) -> int:
    query = args.text
    matches = rank_nodes(index, query)
    total = len(matches)
    limit = total if args.full else WHERE_LIMIT
    shown = matches[:limit]
    truncated = total > limit
    results = [node_summary(node) for _, node in shown]
    if not matches:
        lines = with_stale([f"NOT FOUND {query}"], freshness)
        return emit(args, graph, freshness, "where", query, [], lines, 1, False)
    lines = [
        f"WHERE {query}: {len(shown)} of {total} match(es)",
    ]
    lines.extend(node_text_line(node) for _, node in shown)
    return emit(
        args,
        graph,
        freshness,
        "where",
        query,
        results,
        with_stale(lines, freshness),
        0,
        truncated,
    )


def cmd_deps(args: argparse.Namespace, graph: dict, freshness: Freshness, index: Index) -> int:
    query = args.node
    status, payload = resolve_node(index, query)
    if status != "ok":
        results = [node_summary(node) for node in payload] if status == "ambiguous" else []
        lines = with_stale(resolution_lines(status, query, payload), freshness)
        return emit(args, graph, freshness, "deps", query, results, lines, 1, False)
    node = payload
    assert isinstance(node, dict)
    node_id = str(node["id"])
    kind_filter = args.kind
    out_edges = [
        edge
        for edge in index.out_edges.get(node_id, [])
        if kind_filter is None or edge.get("kind") == kind_filter
    ]
    in_edges = [
        edge
        for edge in index.in_edges.get(node_id, [])
        if kind_filter is None or edge.get("kind") == kind_filter
    ]
    out_groups = ordered_edge_groups(out_edges)
    in_groups = ordered_edge_groups(in_edges)

    lines = [f"DEPS {node.get('name')} ({node_id})"]
    if kind_filter is not None:
        lines[0] += f" [kind={kind_filter}]"
    lines.append("dependencies (out):")
    if not out_groups:
        lines.append("  none")
    for kind, group in out_groups:
        if kind == "contains":
            child_counts: Counter = Counter()
            for edge in group:
                target = edge.get("to")
                target_node = index.nodes_by_id.get(target) if isinstance(target, str) else None
                child_kind = str(target_node.get("kind")) if target_node else "unresolved"
                child_counts[child_kind] += 1
            summary = ", ".join(
                f"{child_kind}={child_counts[child_kind]}"
                for child_kind in ordered_kinds(child_counts, NODE_KIND_ORDER)
            )
            lines.append(f"  contains: {len(group)} children ({summary})")
        else:
            lines.append(f"  {kind} ({len(group)}):")
            lines.extend(deps_entry_line(index, edge, "out") for edge in group)
    lines.append("dependants (in):")
    if not in_groups:
        lines.append("  none")
    for kind, group in in_groups:
        lines.append(f"  {kind} ({len(group)}):")
        lines.extend(deps_entry_line(index, edge, "in") for edge in group)

    results = [
        edge_summary(edge)
        for _, group in out_groups
        for edge in group
    ] + [
        edge_summary(edge)
        for _, group in in_groups
        for edge in group
    ]
    return emit(
        args,
        graph,
        freshness,
        "deps",
        query,
        results,
        with_stale(lines, freshness),
        0,
        False,
    )


def cmd_tests(args: argparse.Namespace, graph: dict, freshness: Freshness, index: Index) -> int:
    query = args.node
    caveat = graph_caveat(graph)
    status, payload = resolve_node(index, query)
    if status != "ok":
        results = [node_summary(node) for node in payload] if status == "ambiguous" else []
        lines = with_stale(
            resolution_lines(status, query, payload, [f"NOTE: {caveat}"]), freshness
        )
        return emit(args, graph, freshness, "tests", query, results, lines, 1, False)
    node = payload
    assert isinstance(node, dict)
    seen_ids: set[str] = set()
    queue: deque[str] = deque([str(node["id"])])
    while queue:
        current = queue.popleft()
        if current in seen_ids:
            continue
        seen_ids.add(current)
        for edge in index.out_edges.get(current, []):
            if edge.get("kind") == "contains" and isinstance(edge.get("to"), str):
                queue.append(edge["to"])

    found: list[dict] = []
    seen_edges: set[str] = set()
    for current in sorted(seen_ids):
        for edge in index.out_edges.get(current, []):
            if edge.get("kind") != "tested_by":
                continue
            edge_id = str(edge.get("id"))
            if edge_id in seen_edges:
                continue
            seen_edges.add(edge_id)
            found.append(edge)
    found.sort(key=lambda edge: str(edge.get("id")))

    lines = [
        f"TESTS {node.get('name')} ({node.get('id')}): {len(found)} tested_by edge(s)",
        f"NOTE: {caveat}",
    ]
    if not found:
        lines.append("no tested_by edges")
    for edge in found:
        target = edge.get("to")
        test_node = index.nodes_by_id.get(target) if isinstance(target, str) else None
        if test_node:
            location = node_location(test_node)
            test_name = test_node.get("name")
            test_kind = test_node.get("kind")
        else:
            location = edge_first_source(edge)
            test_name = target if target is not None else "(unresolved test)"
            test_kind = "test"
        lines.append(
            f"  {test_kind} {test_name} \u00b7 {location} \u00b7 "
            f"from {edge.get('from')} \u00b7 [{edge.get('evidence_class')}] \u00b7 edge {edge.get('id')}"
        )
    results = [edge_summary(edge) for edge in found]
    return emit(
        args,
        graph,
        freshness,
        "tests",
        query,
        results,
        with_stale(lines, freshness),
        0,
        False,
    )


def cmd_why(args: argparse.Namespace, graph: dict, freshness: Freshness, index: Index) -> int:
    query = args.node
    status, payload = resolve_node(index, query)
    if status != "ok":
        results = [node_summary(node) for node in payload] if status == "ambiguous" else []
        lines = with_stale(resolution_lines(status, query, payload), freshness)
        return emit(args, graph, freshness, "why", query, results, lines, 1, False)
    node = payload
    assert isinstance(node, dict)
    why_kinds = ("decided_by", "documented_by")
    ancestors: list[str] = []
    direct_id = str(node["id"])
    queue: deque[str] = deque([direct_id])
    visited: set[str] = {direct_id}
    while queue:
        current = queue.popleft()
        for edge in index.in_edges.get(current, []):
            if edge.get("kind") != "contains":
                continue
            parent = edge.get("from")
            if isinstance(parent, str) and parent not in visited:
                visited.add(parent)
                ancestors.append(parent)
                queue.append(parent)

    entries: list[tuple[str | None, dict]] = []

    def collect(owner: str, inherited_from: str | None) -> None:
        edges = [
            edge
            for edge in index.out_edges.get(owner, [])
            if edge.get("kind") in why_kinds
        ]
        edges.sort(
            key=lambda edge: (
                why_kinds.index(str(edge.get("kind")))
                if edge.get("kind") in why_kinds
                else len(why_kinds),
                str(edge.get("id")),
            )
        )
        for edge in edges:
            entries.append((inherited_from, edge))

    collect(direct_id, None)
    for ancestor in ancestors:
        collect(ancestor, ancestor)

    lines = [f"WHY {node.get('name')} ({direct_id}): {len(entries)} edge(s)"]
    if not entries:
        lines.append("no decided_by or documented_by edges")
    for inherited_from, edge in entries:
        target = edge.get("to")
        target_node = index.nodes_by_id.get(target) if isinstance(target, str) else None
        target_text = (
            f"{target_node.get('name')} [{target}]" if target_node else str(target)
        )
        label = (
            f"inherited from {inherited_from}" if inherited_from else "direct"
        )
        lines.append(
            f"  {edge.get('kind')} {target_text} \u00b7 [{edge.get('evidence_class')}] "
            f"{edge_first_source(edge)} \u00b7 {label}"
        )
    results: list[dict] = []
    for inherited_from, edge in entries:
        summary = edge_summary(edge)
        summary["inherited_from"] = inherited_from
        results.append(summary)
    return emit(
        args,
        graph,
        freshness,
        "why",
        query,
        results,
        with_stale(lines, freshness),
        0,
        False,
    )


def cmd_evidence(
    args: argparse.Namespace,
    graph: dict,
    freshness: Freshness,
    index: Index,
    repo: str,
) -> int:
    edge_id = args.edge_id
    edge = index.edges_by_id.get(edge_id)
    if edge is None:
        lines = with_stale([f"NOT FOUND edge {edge_id}"], freshness)
        return emit(args, graph, freshness, "evidence", edge_id, [], lines, 1, False)

    keys = [key for key in EDGE_FIELD_ORDER if key in edge]
    keys.extend(sorted(key for key in edge if key not in EDGE_FIELD_ORDER))
    lines = [f"EVIDENCE {edge_id}"]
    for key in keys:
        lines.append(f"{key}: {field_value_text(edge[key])}")

    result = json.loads(json.dumps(edge, ensure_ascii=False))
    if not isinstance(result.get("sources"), list):
        result["sources"] = []
    if "no_source_reason" not in result:
        result["no_source_reason"] = None
    if args.source:
        commit = str(graph.get("snapshot", {}).get("commit", ""))
        sources = edge.get("sources")
        if not isinstance(sources, list):
            sources = []
        if not sources:
            reason = edge.get("no_source_reason")
            lines.append(f"source lookup: none ({reason or 'no sources cited'})")
        reads: list[dict] = []
        for source in sources:
            if not isinstance(source, dict):
                continue
            block, source_lines = read_source_block(repo, commit, source)
            reads.append(block)
            lines.extend(source_lines)
        result["source_reads"] = reads
    lines = with_stale(lines, freshness)
    return emit(args, graph, freshness, "evidence", edge_id, [result], lines, 0, False)


def main(argv: list[str] | None = None) -> int:
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
    if hasattr(sys.stderr, "reconfigure"):
        sys.stderr.reconfigure(encoding="utf-8")
    parser = build_parser()
    args = parser.parse_args(argv)
    try:
        if args.repo:
            if not os.path.isdir(args.repo):
                raise UsageError(f"repository path is not a directory: {args.repo}")
            repo = args.repo
        else:
            repo = find_repo_root(os.getcwd())
        graph_path = args.graph or os.path.join(repo, ".atlas", "graph.json")
        graph = load_graph(graph_path)
        index = Index(graph)
        freshness = compute_freshness(graph, repo)
    except UsageError as error:
        print(f"error: {error}", file=sys.stderr)
        return 2
    except GraphError as error:
        print(f"error: {error}; {ANALYZER_HINT}", file=sys.stderr)
        return 2
    if args.command == "status":
        return cmd_status(args, graph, freshness)
    if args.command == "where":
        return cmd_where(args, graph, freshness, index)
    if args.command == "deps":
        return cmd_deps(args, graph, freshness, index)
    if args.command == "tests":
        return cmd_tests(args, graph, freshness, index)
    if args.command == "why":
        return cmd_why(args, graph, freshness, index)
    if args.command == "evidence":
        return cmd_evidence(args, graph, freshness, index, repo)
    parser.error(f"unknown command {args.command}")  # pragma: no cover
    return 2


if __name__ == "__main__":
    sys.exit(main())
