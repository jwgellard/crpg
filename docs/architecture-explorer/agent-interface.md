# CRPG Atlas agent query CLI (T221)

`tools/crpg-atlas/atlas.py` answers an agent's architecture questions from one
CRPG Atlas graph, always carrying the evidence (`sources` or
`no_source_reason`, `evidence_class`) and the graph's freshness. It follows the
`tools/agents/*.py` style: verdict first, at most 40 lines of text unless
`--full`, `--json` for one machine-readable object, and exit codes 0/1/2.
Python standard library only; it never writes anywhere.

The graph contract is `docs/architecture-explorer/graph.schema.json` (0.1);
see `docs/architecture-explorer/data-model.md` for field meanings.

## Invocation

```text
python tools/crpg-atlas/atlas.py [--graph PATH] [--repo PATH]
    [--json] [--full] [--strict] <command> ...

  status
  where <text>
  deps <node> [--kind K]
  tests <node>
  why <node>
  evidence <edge-id> [--source]
```

- `--graph` defaults to `<repo>/.atlas/graph.json`. A missing, unreadable,
  malformed or non-0.* graph exits 2 with a one-line error and a hint to run
  `tools/crpg-atlas/analyzer/atlas_index.py`.
- Any `schema_version` matching `crpg-atlas-graph/0.*` is accepted; unknown
  fields are ignored by queries and preserved by `evidence`.
- `--repo` defaults to the git top level of the current directory. A directory
  that is not a git checkout (when no `--repo` is passed) is a usage error (2).
- `--json` prints exactly one object with keys `graph`, `command`, `query`,
  `results`, `truncated`. `graph` has exactly `schema_version`, `commit`,
  `indexed_at`, `fresh`, `stale_reason` (`null` when fresh).
- `--full` lifts the 40-line text cap, the `where` top-10 cap, and the
  changed-file list cap.
- `--strict` makes a stale graph exit 1 after the answer is printed.

### Node argument resolution

A `<node>` argument is an exact node id, or text that `where` resolves to
exactly one best match. When several nodes tie for the top rank, the tool
lists them and exits 1. An exact id always resolves directly. A text argument
with no match exits 1.

### Staleness (freshness)

Freshness compares `snapshot.commit` with `git rev-parse HEAD`:

- Equal: `fresh: true`, `stale_reason: null`.
- Different and the graph commit is known to git: stale. Changed files are
  `git diff --name-only <commit>` (which covers committed changes and working
  tree edits) filtered to `.rs`, `Cargo.toml` and `.md`. The reason includes
  the commit distance (`git rev-list --count <commit>..HEAD`) and the changed
  file count.
- A commit unknown to git: stale with reason
  `graph commit <sha> is unknown to git`.

In text output on a stale graph, the first line starts with `STALE:` and
carries the reason; `status` starts with `FRESH:` when fresh. Under `--strict`
a stale graph returns 1 after printing the answer.

## Output contract

Every node result in JSON carries `id`, `kind`, `name`, `path`, `span`
(`path` and `span` are `null` when the graph has none, e.g. packages).

Every edge result carries `id`, `kind`, `from`, `to`, `evidence_class`,
`extractor {name, version}`, `sources`, `no_source_reason` (`null` when absent,
`sources` is `[]` when absent). `evidence` additionally returns every field of
the raw edge (`direction`, `graph_revision`, `unresolved`, `attrs`, unknown
fields). There is no confidence number: `evidence_class` is the confidence.

Text cap: without `--full`, text output is truncated to 40 lines (the `STALE`
line and the `tests` caveat are always in the first lines). `truncated` in JSON
reports result truncation: `where` beyond 10 (unless `--full`) and the capped
changed-file list in `status`.

Exit codes:

| Code | Meaning |
| --- | --- |
| 0 | answered (including an empty answer for `deps`, `tests`, `why`, `evidence` never empty unless missing) |
| 1 | nothing found for `where` or node/edge resolution, ambiguous node, or stale under `--strict` |
| 2 | usage error or missing/unreadable/invalid graph |

## Commands

### status

Prints schema version, graph commit, `indexed_at`, node and edge counts by
kind, and freshness. Stale output also lists the changed relevant files
(capped at 10, with `+N more`). JSON `results` is a single object with the same
fields plus `nodes`, `edges`, `changed_file_count`, `changed_files`.

Text example from `sample-graph.json` (stale in this checkout):

```text
STALE: HEAD b66683836a75 differs from graph commit 8c9e0899c941 (37 commit(s) behind); 23 changed file(s) since the graph commit
schema_version: crpg-atlas-graph/0.1
commit: 8c9e0899c9414b96723169a36bd03d020c221898
indexed_at: 2026-12-26T07:00:00Z
nodes: 214 (crate=17, module=34, file=34, symbol=104, test=8, adr=5, document=4, task=2, feature=1, package=5)
edges: 428 (contains=173, depends_on=64, imports=144, references=24, documented_by=6, decided_by=6, tested_by=11)
changed files: 23
  crates/crpg-data/AGENTS.md
  crates/crpg-data/tests/compile_manifest.rs
  crates/crpg-edit/AGENTS.md
  crates/crpg-edit/src/intent/pages.rs
  crates/crpg-edit/tests/intent_pages.rs
  docs/PROJECT_STATE.md
  docs/architecture-explorer/data-model.md
  docs/architecture-explorer/handoff.md
  docs/architecture-explorer/tool-evaluation.md
  docs/architecture/crpg-data.md
  ... +13 more
```

JSON example (`status --json`), result object shown:

```json
{
  "graph": {
    "schema_version": "crpg-atlas-graph/0.1",
    "commit": "8c9e0899c9414b96723169a36bd03d020c221898",
    "indexed_at": "2026-12-26T07:00:00Z",
    "fresh": false,
    "stale_reason": "HEAD b66683836a75 differs from graph commit 8c9e0899c941 (37 commit(s) behind); 23 changed file(s) since the graph commit"
  },
  "command": "status",
  "query": null,
  "results": [{
    "schema_version": "crpg-atlas-graph/0.1",
    "commit": "8c9e0899c9414b96723169a36bd03d020c221898",
    "indexed_at": "2026-12-26T07:00:00Z",
    "fresh": false,
    "stale_reason": "HEAD b66683836a75 differs from graph commit 8c9e0899c941 (37 commit(s) behind); 23 changed file(s) since the graph commit",
    "changed_file_count": 23,
    "changed_files": ["crates/crpg-data/AGENTS.md", "crates/crpg-data/tests/compile_manifest.rs", "crates/crpg-edit/AGENTS.md", "crates/crpg-edit/src/intent/pages.rs", "crates/crpg-edit/tests/intent_pages.rs", "docs/PROJECT_STATE.md", "docs/architecture-explorer/data-model.md", "docs/architecture-explorer/handoff.md", "docs/architecture-explorer/tool-evaluation.md", "docs/architecture/crpg-data.md"],
    "nodes": {"crate": 17, "module": 34, "file": 34, "symbol": 104, "test": 8, "adr": 5, "document": 4, "task": 2, "feature": 1, "package": 5},
    "edges": {"contains": 173, "depends_on": 64, "imports": 144, "references": 24, "documented_by": 6, "decided_by": 6, "tested_by": 11}
  }],
  "truncated": true
}
```

### where `<text>`

Searches nodes by `name`, `qualified_name` and `path`. Ranking: exact name /
qualified name / path, then prefix, then substring (case-sensitive), then
case-insensitive subsequence; ties by kind order (crate, module, file, symbol,
test, adr, document, task, feature, package) then id. Top 10 (all with
`--full`). Each text line shows kind, name, id and `path:start_line` (or
`path` when there is no span, `-` when there is no path). Exit 1 with
`NOT FOUND` when nothing matches.

Text example (`where dice`):

```text
STALE: HEAD b66683836a75 differs from graph commit 8c9e0899c941 (37 commit(s) behind); 23 changed file(s) since the graph commit
WHERE dice: 10 of 23 match(es)
module dice · module:crates/crpg-rules/src/dice.rs#crpg_rules::dice · crates/crpg-rules/src/dice.rs:1
file dice.rs · file:crates/crpg-rules/src/dice.rs · crates/crpg-rules/src/dice.rs
symbol DiceExpr · symbol:crates/crpg-rules/src/dice.rs#crpg_rules::dice::DiceExpr · crates/crpg-rules/src/dice.rs:45
symbol DiceRoll · symbol:crates/crpg-rules/src/dice.rs#crpg_rules::dice::DiceRoll · crates/crpg-rules/src/dice.rs:485
symbol DiceSelection · symbol:crates/crpg-rules/src/dice.rs#crpg_rules::dice::DiceSelection · crates/crpg-rules/src/dice.rs:24
symbol DieResult · symbol:crates/crpg-rules/src/dice.rs#crpg_rules::dice::DieResult · crates/crpg-rules/src/dice.rs:473
symbol check_stream · symbol:crates/crpg-rules/src/dice.rs#crpg_rules::dice::check_stream · crates/crpg-rules/src/dice.rs:173
symbol find_cycle · symbol:crates/crpg-rules/src/derived.rs#crpg_rules::derived::find_cycle · crates/crpg-rules/src/derived.rs:225
symbol int_scale · symbol:crates/crpg-rules/src/derived.rs#crpg_rules::derived::int_scale · crates/crpg-rules/src/derived.rs:49
symbol MAX_DICE_COUNT · symbol:crates/crpg-rules/src/lib.rs#crpg_rules::MAX_DICE_COUNT · crates/crpg-rules/src/lib.rs:65
```

JSON excerpt (`where dice --json`; 10 results, `truncated: true`):

```json
{
  "graph": {
    "schema_version": "crpg-atlas-graph/0.1",
    "commit": "8c9e0899c9414b96723169a36bd03d020c221898",
    "indexed_at": "2026-12-26T07:00:00Z",
    "fresh": false,
    "stale_reason": "HEAD b66683836a75 differs from graph commit 8c9e0899c941 (37 commit(s) behind); 23 changed file(s) since the graph commit"
  },
  "command": "where",
  "query": "dice",
  "results": [
    {"id": "module:crates/crpg-rules/src/dice.rs#crpg_rules::dice", "kind": "module", "name": "dice", "path": "crates/crpg-rules/src/dice.rs", "span": {"path": "crates/crpg-rules/src/dice.rs", "start_line": 1, "end_line": 495}},
    {"id": "file:crates/crpg-rules/src/dice.rs", "kind": "file", "name": "dice.rs", "path": "crates/crpg-rules/src/dice.rs", "span": null}
  ],
  "truncated": true
}
```

### deps `<node>` [--kind K]

Shows the node's out-edges (dependencies) and in-edges (dependants) grouped by
edge kind, each entry with the other end, `evidence_class`, and the first
source `path:line` or `no_source_reason` (plus the edge id for `evidence`).
Out-edge `contains` children are summarised as counts by target kind. `--kind K`
filters both directions. Empty answer exits 0. A `to: null` unresolved edge is
shown as `(unresolved target)`. JSON `results` is the flat list of matching
edge results (out groups then in groups, sorted by kind order then id).

Text excerpt (`deps crpg-rules`):

```text
DEPS crpg-rules (crate:crates/crpg-rules/Cargo.toml#crpg-rules)
dependencies (out):
  contains: 12 children (module=1, file=11)
  depends_on (5):
    crpg-core [crate:crates/crpg-core/Cargo.toml#crpg-core] · [observed_structural] crates/crpg-rules/Cargo.toml:8 · edge depends_on:crate:crates/crpg-rules/Cargo.toml#crpg-rules>crate:crates/crpg-core/Cargo.toml#crpg-core
    indexmap [package:crates.io/indexmap#indexmap@2.14.2] · [observed_structural] crates/crpg-rules/Cargo.toml:9 · edge depends_on:crate:crates/crpg-rules/Cargo.toml#crpg-rules>package:crates.io/indexmap#indexmap@2.14.2
    ...
  documented_by (4):
    ...
dependants (in):
  depends_on (3):
    crpg-edit [crate:crates/crpg-edit/Cargo.toml#crpg-edit] · [observed_structural] crates/crpg-edit/Cargo.toml:10 · edge depends_on:crate:crates/crpg-edit/Cargo.toml#crpg-edit>crate:crates/crpg-rules/Cargo.toml#crpg-rules
    ...
```

JSON excerpt (`deps crpg-rules --kind depends_on --json`; one result):

```json
{
  "graph": {"schema_version": "crpg-atlas-graph/0.1", "commit": "8c9e0899c9414b96723169a36bd03d020c221898", "indexed_at": "2026-12-26T07:00:00Z", "fresh": false, "stale_reason": "HEAD b66683836a75 differs from graph commit 8c9e0899c941 (37 commit(s) behind); 23 changed file(s) since the graph commit"},
  "command": "deps",
  "query": "crpg-rules",
  "results": [{
    "id": "depends_on:crate:crates/crpg-rules/Cargo.toml#crpg-rules>crate:crates/crpg-core/Cargo.toml#crpg-core",
    "kind": "depends_on",
    "from": "crate:crates/crpg-rules/Cargo.toml#crpg-rules",
    "to": "crate:crates/crpg-core/Cargo.toml#crpg-core",
    "evidence_class": "observed_structural",
    "extractor": {"name": "cargo metadata", "version": "1.98.0 (797e8a9bc 2026-08-05)"},
    "sources": [{"path": "crates/crpg-rules/Cargo.toml", "start_line": 8, "end_line": 8}],
    "no_source_reason": null
  }],
  "truncated": false
}
```

### tests `<node>`

Collects `tested_by` edges of the node and of everything it transitively
`contains`, each test with path and `start_line`. Always prints the graph's
caveat that `tested_by` means a test names the symbol, not coverage (the
`known_gaps` entry mentioning `tested_by`; fallback wording if absent). Empty
answer still exits 0 and still prints the caveat.

Text excerpt (`tests module:crates/crpg-rules/src/hooks.rs#crpg_rules::hooks`):

```text
TESTS hooks (module:crates/crpg-rules/src/hooks.rs#crpg_rules::hooks): 11 tested_by edge(s)
NOTE: tested_by means a #[test] function names the symbol; it is not line or branch coverage.
  test direct_handlers_return_ordered_proposals_or_errors · crates/crpg-rules/tests/hooks.rs:142 · from symbol:crates/crpg-rules/src/hooks.rs#crpg_rules::hooks::HookHandler · [observed_exact] · edge tested_by:symbol:crates/crpg-rules/src/hooks.rs#crpg_rules::hooks::HookHandler>test:crates/crpg-rules/tests/hooks.rs#hooks::direct_handlers_return_ordered_proposals_or_errors
  ...
```

JSON excerpt (one result; top-level keys unchanged):

```json
{
  "graph": {"schema_version": "crpg-atlas-graph/0.1", "commit": "8c9e0899c9414b96723169a36bd03d020c221898", "indexed_at": "2026-12-26T07:00:00Z", "fresh": false, "stale_reason": "HEAD b66683836a75 differs from graph commit 8c9e0899c941 (37 commit(s) behind); 23 changed file(s) since the graph commit"},
  "command": "tests",
  "query": "module:crates/crpg-rules/src/hooks.rs#crpg_rules::hooks",
  "results": [{
    "id": "tested_by:symbol:crates/crpg-rules/src/hooks.rs#crpg_rules::hooks::HookHandler>test:crates/crpg-rules/tests/hooks.rs#hooks::direct_handlers_return_ordered_proposals_or_errors",
    "kind": "tested_by",
    "from": "symbol:crates/crpg-rules/src/hooks.rs#crpg_rules::hooks::HookHandler",
    "to": "test:crates/crpg-rules/tests/hooks.rs#hooks::direct_handlers_return_ordered_proposals_or_errors",
    "evidence_class": "observed_exact",
    "extractor": {"name": "rust-analyzer", "version": "1.98.0 (88d9e12a 2026-08-18)"},
    "sources": [{"path": "crates/crpg-rules/tests/hooks.rs", "start_line": 146, "end_line": 146}],
    "no_source_reason": null
  }],
  "truncated": false
}
```

### why `<node>`

Shows `decided_by` and `documented_by` edges of the node, then those of its
transitive `contains` ancestors. Inherited entries are labelled with the
ancestor they came from in text and carry `inherited_from` (ancestor id, or
`null` for direct edges) in JSON. Empty answer exits 0.

Text excerpt (`why module:crates/crpg-rules/src/hooks.rs#crpg_rules::hooks`):

```text
WHY hooks (module:crates/crpg-rules/src/hooks.rs#crpg_rules::hooks): 8 edge(s)
  decided_by ADR-0006: crpg-core primitive semantics [adr:docs/adr/0006-crpg-core-primitives.md] · [documented] docs/architecture/crpg-rules.md:69 · inherited from crate:crates/crpg-rules/Cargo.toml#crpg-rules
  decided_by ADR-0008: event ownership — substrate in core, vocabularies above [adr:docs/adr/0008-event-ownership.md] · [documented] docs/architecture/crpg-rules.md:75 · inherited from crate:crates/crpg-rules/Cargo.toml#crpg-rules
  ...
```

JSON excerpt (one result):

```json
{
  "graph": {"schema_version": "crpg-atlas-graph/0.1", "commit": "8c9e0899c9414b96723169a36bd03d020c221898", "indexed_at": "2026-12-26T07:00:00Z", "fresh": false, "stale_reason": "HEAD b66683836a75 differs from graph commit 8c9e0899c941 (37 commit(s) behind); 23 changed file(s) since the graph commit"},
  "command": "why",
  "query": "module:crates/crpg-rules/src/hooks.rs#crpg_rules::hooks",
  "results": [{
    "id": "decided_by:crate:crates/crpg-rules/Cargo.toml#crpg-rules>adr:docs/adr/0006-crpg-core-primitives.md",
    "kind": "decided_by",
    "from": "crate:crates/crpg-rules/Cargo.toml#crpg-rules",
    "to": "adr:docs/adr/0006-crpg-core-primitives.md",
    "evidence_class": "documented",
    "extractor": {"name": "crpg-atlas-spike", "version": "0.1.0"},
    "sources": [{"path": "docs/architecture/crpg-rules.md", "start_line": 69, "end_line": 69}],
    "no_source_reason": null,
    "inherited_from": "crate:crates/crpg-rules/Cargo.toml#crpg-rules"
  }],
  "truncated": false
}
```

### evidence `<edge-id>` [--source]

Prints every field of the edge. With `--source`, for each cited source it
prints at most 12 lines from the repository, says whether the file has changed
since the graph's commit (`git diff --quiet <commit> -- <path>`:
`unchanged` / `changed` / `unknown`), and adds `source_reads` to the JSON
result (each containing `path`, `start_line`, `end_line`, `changed`, `status`,
`lines [{line, text}]`, `truncated`, `error`). A missing edge exits 1.

Text excerpt (`evidence <imports edge> --source`):

```text
EVIDENCE imports:module:crates/crpg-core/src/entity.rs#crpg_core::entity>symbol:crates/crpg-core/src/error.rs#crpg_core::error::CoreError
id: imports:module:crates/crpg-core/src/entity.rs#crpg_core::entity>symbol:crates/crpg-core/src/error.rs#crpg_core::error::CoreError
kind: imports
from: module:crates/crpg-core/src/entity.rs#crpg_core::entity
to: symbol:crates/crpg-core/src/error.rs#crpg_core::error::CoreError
direction: from_to
evidence_class: observed_exact
extractor: {"name": "rust-analyzer", "version": "1.98.0 (88d9e12a 2026-08-18)", "method": "textDocument/definition at the imported name on the use line"}
sources: [{"path": "crates/crpg-core/src/entity.rs", "start_line": 13, "end_line": 13}]
graph_revision: sha256:1fbcc75a9ce71c8ece9afc4c0ef5e6b05547826b0ddd742e01d1bc2b493a2cf3
attrs: {"cargo_arc_pairs": ["entity->error"]}
source: crates/crpg-core/src/entity.rs:13-13 [unchanged]
      13 | use crate::error::CoreError;
```

JSON excerpt (`evidence <edge-id> --json`; without `--source` there is no
`source_reads`):

```json
{
  "graph": {"schema_version": "crpg-atlas-graph/0.1", "commit": "8c9e0899c9414b96723169a36bd03d020c221898", "indexed_at": "2026-12-26T07:00:00Z", "fresh": false, "stale_reason": "HEAD b66683836a75 differs from graph commit 8c9e0899c941 (37 commit(s) behind); 23 changed file(s) since the graph commit"},
  "command": "evidence",
  "query": "imports:module:crates/crpg-core/src/entity.rs#crpg_core::entity>symbol:crates/crpg-core/src/error.rs#crpg_core::error::CoreError",
  "results": [{
    "id": "imports:module:crates/crpg-core/src/entity.rs#crpg_core::entity>symbol:crates/crpg-core/src/error.rs#crpg_core::error::CoreError",
    "kind": "imports",
    "from": "module:crates/crpg-core/src/entity.rs#crpg_core::entity",
    "to": "symbol:crates/crpg-core/src/error.rs#crpg_core::error::CoreError",
    "direction": "from_to",
    "evidence_class": "observed_exact",
    "sources": [{"path": "crates/crpg-core/src/entity.rs", "start_line": 13, "end_line": 13}],
    "extractor": {"name": "rust-analyzer", "version": "1.98.0 (88d9e12a 2026-08-18)", "method": "textDocument/definition at the imported name on the use line"},
    "graph_revision": "sha256:1fbcc75a9ce71c8ece9afc4c0ef5e6b05547826b0ddd742e01d1bc2b493a2cf3",
    "attrs": {"cargo_arc_pairs": ["entity->error"]},
    "no_source_reason": null
  }],
  "truncated": false
}
```

## How an agent should use this

1. Run `status` first (or read line 1 of any answer). If it starts with
   `STALE`, treat the graph as a hint, not proof: the listed changed files are
   where re-indexing (or reading the source) matters. Under `--strict` stale
   becomes exit 1.
2. Use `where` to turn a name into an exact node id; copy the id into later
   commands to avoid ambiguity. On an ambiguous `AMBIGUOUS` answer, pick one
   listed id.
3. Use `deps` for structure and `why` for decision/document links. Treat an
   empty answer as "not found in the graph", not "none exists" (see
   `snapshot.known_gaps` and `checks` in the graph).
4. Use `tests` only as "this test names the symbol" — never as coverage.
5. Before relying on a claim or quoting a decision, run
   `evidence <edge-id> --source` and confirm the cited lines still exist and
   the source file is `unchanged`; otherwise read the changed code and re-index.
6. Prefer `--json` when chaining tools; `evidence_class` and `sources` /
   `no_source_reason` are the confidence, and there is no numeric confidence.

## Agent log

- 2026-12-26 (UTC) · opencode/deepseek-v4.1-flash + T221 · Documented the agent query CLI commands, text and JSON shapes, exit codes and freshness rules so agents can query the graph with evidence before the browser exists.
