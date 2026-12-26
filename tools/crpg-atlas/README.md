# CRPG Atlas

CRPG Atlas is a source-grounded architecture explorer for this repository. The graph is one
versioned JSON snapshot of an indexed commit; every node and every edge carries its
evidence, its source range (or an explicit reason none exists), and the name and version
of the extractor that produced it. Prose explanation lives in
`docs/architecture-explorer/` (`handoff.md`, `data-model.md`, `tool-evaluation.md`);
`graph.schema.json` is the formal 0.2 contract.

## Indexing (Phase 1a)

Requirements: Python 3.11+ (standard library only — no pip, npm or new dependency), the
pinned Rust toolchain, rust-analyzer, cargo-modules 0.28.0 and cargo-arc 0.6.2. Run from
the repository root, one Rust build at a time, with one analyzer process per run:

```text
python -I tools/crpg-atlas/analyzer/atlas_index.py --repo <repo root> \
    [--out <repo>/.atlas/graph.json] \
    [--target-dir <repo>/target/atlas] \
    [--indexed-at 2026-12-26T00:00:00Z]
```

Defaults: `--out <repo>/.atlas/graph.json`, `--target-dir <repo>/target/atlas`,
`--indexed-at` is the current UTC time, raw tool output goes to `<repo>/.atlas/raw/`, and
the schema is `<repo>/docs/architecture-explorer/graph.schema.json`. The graph is written to
a temporary file in the output folder, validated against the schema, then moved into place
with `os.replace`, so a failed run leaves the previous good graph untouched. Two runs with
the same `--indexed-at` on an unchanged tree are byte-identical; sorts and the 0.1 id
scheme make ordering deterministic.

`.atlas/` is gitignored and must never be committed (raw tool output includes absolute
paths and is large). `target/atlas` is already under the ignored `target/`.

## What is covered

- Every `cargo metadata` workspace member as a `crate` node; `depends_on` edges for every
  dependency kind (normal, dev, build, target-specific) with `attrs.dep_kinds`; direct
  external dependencies as `package` nodes. Each run cross-checks workspace edges against
  `tools/lint/deps.py` `ALLOWED` and prints the result.
- `module` and `file` nodes and `contains` edges from `cargo modules structure
  --no-fns --no-types --no-traits` (normal and `--cfg-test`) for every lib and bin target,
  including `src/bin/*.rs`. `cargo modules orphans --cfg-test` results and `#[path]`
  targets are surfaced in `snapshot.checks`; `#[path]` targets are resolved relative to
  their declaring file, and a target named `mod.rs` also explains orphan files under
  its directory, matching cargo-modules' unfollowed child modules.
- Strict `pub` top-level `symbol` nodes (struct, enum, trait, fn, const, type alias,
  static) from rust-analyzer `textDocument/documentSymbol`, with spans.
- Module-level `imports` edges: cargo-arc arcs/usages are the candidate list and
  rust-analyzer `textDocument/definition` is the arbiter. An import that cannot be resolved
  is `unknown_or_unresolved` with its reason; a resolved import of a non-public item targets
  the defining module with `attrs.resolved_item`.
- `test` nodes and `tested_by` edges for integration tests under `crates/*/tests/`, by
  rust-analyzer `textDocument/references` from public symbols, capped at 8 tests per
  symbol. `tested_by` means a test names the symbol directly; it is **not** coverage.
- `document`, `adr` and `task` nodes and `documented_by`/`decided_by` edges from the
  Markdown link scan over `docs/architecture/*.md`, `crates/*/AGENTS.md`, `docs/adr/*.md`
  and `tasks/*.md`. A link to a missing file is counted in `broken_doc_links` and kept as
  an unresolved edge.
- Cargo `feature` nodes for features declared in workspace manifests (currently
  `crpg-godot`'s `engine`) and cfg-gated module `depends_on` edges.
- Snapshot metadata: commit, ref, `indexed_at`, tool versions, cfg context, per-crate
  `crate_cfg`, `working_tree` (dirty flag plus changed tracked file count), files
  parsed/skipped/failed, unresolved counts, checks and known gaps.
- No `references` edges (Phase 3), no AI-generated text anywhere.

## What is not covered

- Private or `pub(crate)` items, impl members, methods, fields, enum variants, trait impl
  blocks and macro-generated items are not nodes.
- No `calls` or `references` edges exist in this phase; ambiguity around dispatch is not
  modelled here (Phase 3).
- Unit tests inside `src/` (`#[cfg(test)] mod tests`) are not test nodes; only integration
  test functions found through references to public symbols are.
- Transitive external packages, examples, benches and non-lib/bin targets are not indexed;
  orphan files are reported in checks, not turned into nodes.
- `crpg-contracts` has no items, so cargo-arc emits no arcs for it; its crate node and
  Cargo edges still exist.
- Prose mentions of ADRs/documents without a Markdown link are not edges. The Phase 0
  `tools/crpg-atlas/spike/` scripts and `sample-graph.json` (0.1) are kept as the Phase 0
  record and are not updated.
- The browser UI and the agent query CLI (`tools/crpg-atlas/atlas.py`, T221) are separate
  tasks and not part of this extractor.

## Browser UI (Phase 1c)

`tools/crpg-atlas/web/` is an offline, read-only React Flow + ELK browser over
the graph, bundled with esbuild (no CDN, no network after `npm ci`). Build it
from `tools/crpg-atlas/web/` with `npm ci && npm run build`, then serve it from
the repository root:

```text
python tools/crpg-atlas/serve.py [--graph PATH] [--repo PATH] [--port 8765] [--no-browser]
```

The server binds `127.0.0.1` only and serves the built page plus `/graph.json`,
`/status.json` (freshness via `atlas.py` `compute_freshness`) and `/source`
(cited lines and change status). It writes nothing. See
`tools/crpg-atlas/web/README.md` for the page views and `src/graph.js` exports.

## Agent log

- 2026-12-26 (UTC) · opencode/deepseek-v4.1-flash-free + T220 · Added the Phase 1a whole-workspace analyzer README with the indexing command, output locations, coverage and non-coverage so Phase 1b/1c consumers know what the graph guarantees.
- 2026-12-26 (UTC) · opencode/deepseek-v4.1-flash + T222 · Documented the Phase 1c offline browser and `serve.py` routes so the owner can build and serve the local Atlas page from the repository root.
- 2026-12-26 (UTC) · opencode/deepseek-v4.1-flash + T226 · Documented that resolved `#[path]` targets and `mod.rs` directories explain orphan files in `snapshot.checks`, matching the updated orphan check.
