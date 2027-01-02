# CRPG Atlas Phase 0: tool evaluation

This is the report `handoff.md` section 8 asks for. It records what each extraction tool produced on the real repository, where it was missing or wrong, what it cost to run, and which tools the Atlas should build on. Every number below was measured in this spike; where something was not measured, it says so.

## 1. What was tested

| Item | Value |
| --- | --- |
| Repository commit indexed | `8c9e0899c9414b96723169a36bd03d020c221898` (public `master`, detached HEAD in a disposable clone) |
| Machine | Windows 11, `x86_64-pc-windows-msvc`, `CARGO_BUILD_JOBS=6`, one Rust build at a time |
| cargo / rustc | 1.98.0 (797e8a9bc 2026-08-05) / 1.98.0 (pinned by `rust-toolchain.toml`) |
| rust-analyzer | 1.98.0 (88d9e12a 2026-08-18) |
| cargo-modules | 0.28.0 |
| cargo-arc | 0.6.2 |
| GitNexus | npm package `gitnexus` 1.6.12, run with `npx`, Node v24.19.0 |
| Python | 3.12.10, standard library only for every script |

The clone is a separate checkout so tools could write anywhere. The engine repository, AGENTS.md and agent configuration were never touched.

**Slice.** The brief named the `crpg-data <- crpg-rules` edge. At this commit `crpg-rules` does not depend on `crpg-data`: its manifest lists only `crpg-core`. `tools/lint/deps.py` `ALLOWED` permits the edge, but Cargo does not declare it. So the deep slice is `crpg-core` plus `crpg-rules` (a real cross-crate `use crpg_core::...` edge). `crpg-data` was tested at crate level and for macros (`text_serde!`). The tooling brief's other cases needed two small extras: `crpg-persist` (trait `WalkFs`, generic dispatch) and `crpg-godot` (a Cargo feature, `engine`, gating a module). `crpg-rules` defines no trait of its own; its closest case is a `dyn FnMut` parameter and a `fn` type alias.

## 2. Commands, durations and what each produced

Run from the clone root. `T` = wall time as logged in `.atlas-raw/timings.log` or by the scripts.

| # | Command | Time | Result |
| --- | --- | --- | --- |
| 1 | `cargo metadata --format-version 1 --locked` | 0.3 s | 147 packages, 17 workspace members, full resolve graph. 770 KB of JSON. |
| 2 | `cargo modules structure --package crpg-rules --lib` | 17.3 s cold, 2 to 5 s warm | Module/item tree, 167 lines, ANSI colour codes in the text. |
| 2b | `cargo modules structure --package crpg-core --lib --cfg-test` | about 2 s | Adds `mod tests #[cfg(test)]` and the `#[test]` functions. |
| 2c | `cargo modules structure --package crpg-godot --lib --features engine --no-fns --no-types --no-traits` | 19.3 s (5.3 s without the feature) | With the feature, `mod shell: pub(crate) #[cfg(feature = "engine")]` appears; without it, it is absent. |
| 3 | `cargo modules dependencies --package crpg-rules --lib --no-sysroot` | 2.2 s | Graphviz DOT, 721 lines: `owns` (structure) and `uses` (import) edges. No source lines. |
| 4 | `cargo modules orphans --package <crate> --lib [--cfg-test] [--features engine]` | 2 to 5 s | Core, rules, data, persist: none. See 3.2 for false positives. |
| 5 | `cargo arc -o arc.svg` (also `--no-volatility`, `--expand-level 0`) | 1.7 to 1.8 s | 1.66 MB interactive SVG (identical size at every expand level). It embeds a JSON blob (`const STATIC_DATA`) with 218 nodes, 1,256 module arcs and, per arc, symbol plus file plus line of every use. |
| 6 | `cargo arc check` | 1.7 s, exit 1 | With no `arc-rules.toml`: default rule `no-cycles` reports 8 module-level cycle groups. Wrote no files. |
| 7 | `npx --yes gitnexus@1.6.12 analyze --index-only -v .` | 101 s wall (64 s reported by the tool), plus one-time 35 s package fetch and native grammar build | 39,185 nodes, 114,356 edges, 1,498 files, 1,484 communities, 551 flows, in a 334 MB local index. |
| 8 | rust-analyzer over LSP (`lsp_client.py`, `ra_probe.py`) | initial load 45 s (cold), 8.3 s (warm); single queries under 0.1 s; one references query returning 1,491 sites 7.6 s | Symbols, definition, references, implementation, call hierarchy, `rust-analyzer/expandMacro`. |

The graph build (`build_sample_graph.py`) runs all of these end to end in about 95 s and gives a byte-identical file on a second run (checked).

## 3. Which tool produced which facts

### 3.1 Capability matrix (measured)

| Fact needed | cargo metadata | cargo-modules | cargo-arc | rust-analyzer (LSP) | GitNexus 1.6.12 |
| --- | --- | --- | --- | --- | --- |
| Workspace members, versions, targets | exact | no | crates only (16 of 17; `crpg-contracts` has no items) | no | none (no crate or Cargo concept) |
| Crate to crate edges with dep kind, target, optional, rename | exact | no | yes, but only counted when the code actually names the crate | no | none: 0 file-level cross-crate IMPORTS |
| Module tree | no | exact, with visibility and `#[cfg]` text | file-backed modules only (202); inline modules such as `mod tests {}` are not nodes | `documentSymbol` lists inline modules and ranges | `Module` nodes (526), no cfg |
| Source line for an edge | manifest only through our line finder | none | yes: file and line for every use | yes | node start line (0-based) |
| `use` across crates | n/a | no (single crate) | yes, with line | `definition` is exact | not as IMPORTS |
| Trait and its impls | no | traits listed, impls flattened | no | `implementation` is exact (3 of 3) | 1 of 3 for the persist trait, 2 of 2 for the godot trait |
| Call through generic bound or `dyn` | no | no | no | resolves to the declaration and lists candidates; never claims the runtime callee | drops the call, or links by name or value-flow heuristic |
| Macro-generated items | no | not shown | no | `expandMacro` works for `macro_rules!` and derives | macro definition and use only; generated impls absent |
| `cfg(test)` and feature-gated items | features table | `--cfg-test`, `--features` change the tree and print the cfg | `--include-tests`, `--features` (not exercised) | `#[cfg(test)]` on by default; features need `cargo.features` (not exercised) | indexes everything unconditionally |
| Docs and ADR links | no | no | no | no | indexes Markdown (`Section` nodes) and records links as File to File IMPORTS |
| Machine-readable | JSON | text tree (ANSI) and DOT | JSON inside the SVG | JSON-RPC | Cypher over a local graph DB, JSON on stdout |

### 3.2 Missing and false-positive cases

**cargo metadata.** No false cases found. Limits: it states what manifests declare, not what code uses. Example: `crpg-edit` declares `crpg-rules`, but cargo-arc finds zero uses (`crates/crpg-edit/src` never names `crpg_rules`): a declared-but-unused edge, a real finding. It also cannot say which module needs a dependency.

**cargo-modules.**
- `orphans` without `--cfg-test` reports every `#[cfg(test)] mod tests;` file as an orphan (9 in `crpg-godot` with default features, 8 with `--features engine`).
- With `--cfg-test` and `--features engine`, 7 orphans remain in `crpg-godot` (`core/authority/v4/tests/*.rs`). All 7 are loaded by `#[path = "..."]` attributes in `v4.rs`, which the tool does not follow: false positives. Core, rules, data and persist report none.
- Methods of trait impls are shown as `pub(self)` (for example `DiceExpr::serialize`, `deserialize`), which is wrong: the trait makes them public. Impl blocks are not shown, so a trait impl method cannot be told from an inherent one.
- `dependencies` edges carry no file or line. They are use-based (`uses`) and structural (`owns`), so they need another source for provenance.
- Operates on one crate at a time and builds the whole project model each run (2 to 17 s).

**cargo-arc.**
- `crpg-contracts` is absent (it has no module items); intra-crate cycles are found, which cargo-modules does not report.
- `cargo arc check` with default rules reports 8 cycle groups. One is a path-qualified call without a `use` (`crate::document::decode_current` at `crates/crpg-data/src/migrations/mod.rs:310`): a real cycle between `document` and `migrations` in `crpg-data` that GitNexus's cycle check missed.
- Output is a 1.66 MB SVG for the workspace; the useful data is the embedded JSON. That blob is an undocumented internal format of version 0.6.2, so the integration is fragile. We rely on it only in the spike script and verify each edge against rust-analyzer: 144 of 144 cited `use` sites resolved to the module cargo-arc names.
- It cites the first line of a multi-line `use`; the exact token line has to be recovered separately (done in the script).

**rust-analyzer.**
- Zero false positives in the cases tested, but the output is only as complete as the project load: features that are not enabled are invisible. `crates/crpg-godot/src/shell.rs` (behind `engine`) could be opened and its symbols listed (8), yet LSP diagnostics did not mark the code inactive, so a client cannot tell from RA output that the file is compiled out. Running with `cargo.features = ["engine"]` was not tried, because it would build the `godot` crate.
- `implementation` on a macro-generated type (`Digest`, from `text_serde!`) returns 12 locations, mixed across the macro body (lines 72 to 124) and the call site (line 147): the origin is the macro, and a consumer must map it back.
- `references` for a heavily used type (`EntityId`, 1,491 sites in 11 crates) takes 7.6 s: acceptable offline, too slow per click.
- stderr noise: 5 warnings ("watch path is neither a file nor a directory") and 2 errors in a run; neither affected results.

**GitNexus.**
- *False positive.* `Vec::with_capacity` in `crates/crpg-rules/src/dice.rs:151` is linked to `with_capacity` in `crates/crpg-core/src/entity.rs:218` (an unrelated method of `GenerationalArena`) by a `global-name-fallback` CALLS edge. The tool reports 4,209 such name-based call sites (and refuses 7,028).
- *Missing.* `fs.metadata(path)` in `crates/crpg-persist/src/walk.rs:242` (call through `F: WalkFs`): the only CALLS edge of `check_root_path` is `io_kind`; the trait call is dropped without any note, so the gap is invisible.
- *Missing.* Trait impls: for the persist `WalkFs`, only `RealFs` is linked. `impl crpg_persist::WalkFs for FakeFs` (`crpg-cli/src/main.rs:3332`, path-qualified) and the test fake in `crates/crpg-persist/tests/walk.rs:106` are not. Same-named trait in `crpg-godot` is kept apart correctly.
- *Missing.* Cross-crate imports: `use crpg_core::{EntityId, ...}` in `hooks.rs` produces no IMPORTS edge (0 cross-crate file IMPORTS in the whole index). Cross-crate links appear only as CALLS.
- *Missing.* Macro-generated impls (`text_serde!`, derives); `text_serde` is a `Macro` node with a file-level USES edge.
- *No cfg model.* `shell.rs` (feature `engine`, off by default) is indexed like live code, together with all `#[cfg(test)]` code.
- *Self-reported gaps (good).* The run printed warnings: `callable-value-flow: candidate set exceeded the cap` (33 candidates, cap 32; no partial edges emitted) for six call sites in `crpg-sim`; `[processes] ... 2261 of 2461 candidate entry points never ranked in`; 137 property sites with fields defined elsewhere; and the BM25 full-text extension could not be downloaded (HTTP 404), so keyword search is disabled. `check --cycles` agrees with cargo-arc for three crates.
- *Dyn call.* `eval_expr` (the `lookup(*stat)` call, `derived.rs:171`) gets a `callable-value-flow` edge, confidence 0.8, to a function called `lookup` in `modifier.rs`. That may be a legitimate closure that is passed in; it is a heuristic, so the Atlas would have to class it `inferred`.

## 4. GitNexus: what it wrote and where

Checked with `git status --short --ignored` before and after, and `git diff --stat`, in the clone.

- **In the repository clone.** A new directory `.gitnexus/` (334 MB: `lbug` graph database, parse caches, `meta.json`, `gitnexus.json`, `run.cjs`). It also appended `.gitnexus/` to the clone's `.git/info/exclude`, which is why `git status` stays clean. No tracked file changed; `AGENTS.md`, `CLAUDE.md`, `.claude/` and `opencode.json` are untouched because `--index-only` skips all instruction-file and skill injection. `meta.json` embeds absolute paths, including the user's home directory, so an index must never be committed.
- **Global folders.** By default the tool writes `~/.gitnexus/registry.json` (the list of indexed repositories) and `~/.lbdb/extension/` (database extensions). To keep this out of the owner's profile, the run set `HOME` and `USERPROFILE` to a folder inside the clone. The registry and extension folders ended up there (`.atlas-home/.gitnexus`, `.atlas-home/.lbdb`), and the real home directory was left untouched (checked: no `~/.gitnexus`).
- **Package cache.** `npx` stored the package in the standard npm cache (`%LOCALAPPDATA%\npm-cache\_npx\...`, about 230 MB unpacked). This is the normal npm location, not GitNexus configuration.
- **Not run:** `setup`, `mcp`, hooks, `serve`, `wiki`, `embeddings`, `--skills`, `publish`, `update`. `setup` writes to editors' global configuration.
- **Other constraints.** License is PolyForm Noncommercial 1.0.0 (noncommercial use only: review before relying on it). The package's `postinstall` compiles tree-sitter grammars natively. The handoff names `nxpatterns/gitnexus`; the npm package `gitnexus` points at `abhigyanpatwari/GitNexus`. That mismatch was not investigated further. Node 24 and a C toolchain were enough here.

## 5. Install and runtime constraints

| Tool | Install | Runtime | Offline? | Windows | Stability risk |
| --- | --- | --- | --- | --- | --- |
| cargo metadata | part of cargo | 0.3 s | yes | native | stable, documented JSON |
| cargo-modules 0.28.0 | `cargo install --locked` (minutes) | 2 to 20 s per crate | yes | works (needs the pinned toolchain) | text/DOT output is not a contract; ANSI colours must be stripped; known gaps above |
| cargo-arc 0.6.2 | `cargo install --locked` (minutes) | under 2 s | yes | works | young tool; the embedded JSON is internal to the SVG |
| rust-analyzer 1.98.0 | `rustup component add rust-analyzer` | 8 s warm to 45 s cold load, plus memory (not measured) | yes | works | documented LSP plus a few `rust-analyzer/*` extensions; version pinned with the toolchain |
| GitNexus 1.6.12 | `npx` (35 s, 230 MB), native build | 64 s index, 334 MB on disk | after install; FTS extension needs a one-time download that failed (404) | worked | noncommercial license; writes into the repo and the home directory by default; heuristics with cap warnings |

Programmatic use: cargo metadata (JSON), rust-analyzer (LSP JSON-RPC, scripted in `lsp_client.py`), GitNexus (Cypher CLI), cargo-arc (JSON extracted from the SVG), cargo-modules (parse text or DOT). No tool exposes line ranges for every relationship; that is why the graph records provenance per edge and why rust-analyzer is used to re-check cargo-arc's import sites.

## 6. Recommendation per extractor

| Layer | Recommendation | Why |
| --- | --- | --- |
| Workspace and crate edges | **Use cargo metadata** as the only source. | Exact; compare it with `tools/lint/deps.py` `ALLOWED` in every index run (done in the sample: 54 workspace edges, all permitted). |
| Module tree | **Use cargo-modules `structure`, run twice** (normal and `--cfg-test`; plus `--features` where a crate has them). Parse the ANSI text, or drive rust-analyzer `documentSymbol` for inline modules. | Only tool that carries cfg text and visibility. Treat `orphans` as advisory (false positives for `#[path]`). |
| `use` imports with lines | **cargo-arc JSON as the candidate list, rust-analyzer `definition` as the arbiter.** | cargo-arc gives file and line cheaply; RA resolves the exact target. 144 of 144 agreed in the sample. A second source avoids betting on cargo-arc's internal format. |
| Symbols, references, implementations | **rust-analyzer over LSP**, one long-lived process per index run. | Exact where it answers, honest about generic dispatch. Report what it cannot resolve as `unknown_or_unresolved`. |
| Macros and derives | rust-analyzer `expandMacro` on demand; do not model generated impls in the MVP. | Works; the output is noisy at call-site level. |
| Docs, ADR and task links | **Our own Markdown link scan** (as in the sample). | Cheap and deterministic. GitNexus's doc IMPORTS show the same idea, but pulling in its index buys nothing else we need. |
| Whole-repository call graph, flows, communities | **Do not build on GitNexus** for the MVP. Keep it as an optional comparison oracle. | Name-based false positives, invisible gaps, no cfg model, noncommercial license, writes to the repo and home. Its honest warnings and cycle check are worth studying. |
| Tree-sitter fallback, rustdoc JSON, `rust-code-analysis` | Not evaluated; not needed so far. | No gap found that blocks the MVP (handoff section 8: do not build a parser first). |

**Smallest reliable stack:** cargo metadata, cargo-modules (structure), rust-analyzer LSP, cargo-arc (candidates only), plus a Markdown link scan. Each fact in the graph carries the name and version of the tool that made it.

## 7. Graph size and renderer

Measured, not rendered (no front end was built or benchmarked in Phase 0, so no frame rate was measured):

| Graph | Nodes | Edges |
| --- | --- | --- |
| Crates only (17 members, direct edges incl. dev) | 17 (+5 external packages in the sample) | 54 workspace edges (64 including the five externals) |
| Module level, whole workspace (cargo-arc) | 218 (16 crates, 202 modules) | 1,256 module arcs |
| Sample graph: 2 deep crates, 2 case studies, 17 crate nodes | 214 | 428 |
| Full symbol graph (GitNexus, all languages and docs) | 39,185 | 114,356 |

The default view and any focused view (a crate, a feature, a path) stay in the tens to low hundreds of nodes; the whole-workspace module view (about 220 nodes, 1,256 arcs) is the largest view a user is expected to open. **Recommendation: React Flow with ELK layout** for the overview, crate explorer and curated flows, as the handoff favours. Cytoscape.js is the fallback if the full module arc graph must be drawn in one canvas with hover highlighting. Sigma.js/WebGL is only justified if symbol-level data (tens of thousands of nodes) is ever shown at once, which the plan says not to do. This has to be confirmed in a one-day rendering spike on `sample-graph.json` at the start of Phase 1.

## 8. Test commit and reproducibility

- Indexed commit: `8c9e0899c9414b96723169a36bd03d020c221898`.
- Scripts: `tools/crpg-atlas/spike/` (`lsp_client.py`, `ra_load.py`, `ra_probe.py`, `build_sample_graph.py`, `validate_graph.py`, `verify_sample_graph.py`).
- Raw outputs of each tool run live under `.atlas-raw/` in the (disposable) clone and are not committed: `metadata.json` (770 KB) and `arc.svg` (1.66 MB) are over the size limit for this repository folder.
- The sample graph was generated twice; the two files are byte-identical.

## 9. Rendering spike (T219)

Throwaway, build-free spike at the start of Phase 1, to confirm or overturn the section 7 recommendation (React Flow + ELK, Cytoscape.js as fallback). Two static HTML pages under `tools/crpg-atlas/spike/render/`, no npm, no `package.json`, no build step; both load the real `sample-graph.json` (214 nodes, 428 edges, schema `crpg-atlas-graph/0.1`) by relative `fetch` when served from the repository root, or through an `<input type="file">` picker without a server. See `tools/crpg-atlas/spike/render/README.md` for how to open them.

### 9.1 What was built

- **`atlas-reactflow.html`** (React Flow + ELK, React without JSX via `htm`):
  - Header: `schema_version`, short `snapshot.commit` (full SHA in tooltip), `snapshot.ref`, `snapshot.indexed_at` and the `snapshot.slice` note (deep crates, case-study crates, `why`).
  - View A (default): only `crate` and `package` nodes and `depends_on` edges, ELK `layered` top-down; 22 nodes, 63 drawable edges. Workspace crates and external packages have distinct styles.
  - View B: crate drill-down reached by clicking a crate in A or via a crate dropdown. Shows the crate node, `module` and `file` nodes via transitive `contains`, `contains` edges, and `imports` edges folded onto the shown module/file/symbol endpoints (parallel imports grouped, with every original edge listed on click). Symbols are collapsed by default; a checkbox adds `symbol` nodes and re-runs ELK. "Back to overview" returns to A.
  - View C: whole graph, every node and every drawable edge, ELK `layered` top-down. The single edge with `to: null` is counted separately and its evidence is inspectable (it has no target to draw).
  - Selection: click a node to highlight it plus direct dependencies and dependants and dim the rest without re-laying out; side panel shows node fields and in/out edges. Click an edge for its evidence (kind, `evidence_class`, extractor name/version/method, `sources` path and line range or `no_source_reason`, plus `unresolved`/`attrs` when present). Edges are styled by `evidence_class` with a legend (observed solid blue/grey, documented dotted, reviewed_manual long-dash, inferred dashed orange, unknown_or_unresolved dashed red).
  - Search: case-insensitive subsequence match on node name or path (also qualified name), selects and centres the hit, switching view (and enabling symbols) if needed.
  - Measurements on screen for each view: node count, edge count (plus grouped source-edge count and null-target count where relevant) and ELK layout time in ms via `performance.now()` around `elk.layout`.
- **`atlas-cytoscape.html`** (Cytoscape.js): view C only with the built-in `cose` layout (ships with Cytoscape.js; no extension), click-to-pin and hover neighbour highlighting with the rest dimmed, node/edge counts and layout time in ms via `performance.now()` around `cy.layout(...).run()`. The built-in `breadthfirst` layout was tried first and dropped: it put the 214 nodes in one row about 1,500 px wide, which is unreadable.
- **Known gap:** offline operation is a Phase 1 requirement, not met here: the libraries load from public CDNs at page load because npm/bundling/vendoring were out of scope for this spike.

### 9.2 Pinned library versions

Every CDN URL carries an exact version; no `@latest` and no bare majors.

| Library | Version | URL(s) |
| --- | --- | --- |
| React | 18.3.1 | `https://esm.sh/react@18.3.1`, `https://esm.sh/react@18.3.1/jsx-runtime` |
| React DOM | 18.3.1 | `https://esm.sh/react-dom@18.3.1?external=react`, `https://esm.sh/react-dom@18.3.1/client?external=react` |
| @xyflow/react | 12.3.5 | `https://esm.sh/@xyflow/react@12.3.5?external=react,react-dom` |
| @xyflow/react stylesheet | 12.3.5 | `https://cdn.jsdelivr.net/npm/@xyflow/react@12.3.5/dist/style.css` |
| elkjs | 0.9.3 | `https://esm.sh/elkjs@0.9.3/lib/elk.bundled.js` |
| htm | 3.1.1 | `https://esm.sh/htm@3.1.1` |
| Cytoscape.js | 3.30.2 | `https://esm.sh/cytoscape@3.30.2` |

All URLs in the table returned HTTP 200 when checked with `curl`; the earlier `?external=react,react-dom,react/jsx-runtime` variant of the `@xyflow/react` URL returned 404 and was removed.

### 9.3 Field names the pages rely on

All are real fields from `graph.schema.json` / `data-model.md`; no invented fields.

- Root: `schema_version`, `graph_revision` (not displayed), `snapshot`, `nodes`, `edges`.
- Snapshot: `snapshot.commit`, `snapshot.ref`, `snapshot.indexed_at`, `snapshot.slice.deep_crates`, `snapshot.slice.case_study_crates`, `snapshot.slice.why`.
- Node: `id`, `kind`, `name`, `qualified_name`, `path`, `span.path`, `span.start_line`, `span.end_line`, `provenance.extractor.name`, `provenance.extractor.version`, `provenance.extractor.method`, `provenance.no_span_reason`, `attrs`.
- Edge: `id`, `kind`, `from`, `to`, `direction`, `evidence_class`, `sources[].path`, `sources[].start_line`, `sources[].end_line`, `sources[].text`, `no_source_reason`, `extractor.name`, `extractor.version`, `extractor.method`, `unresolved.reason`, `unresolved.candidates[].display`, `unresolved.candidates[].path`, `unresolved.candidates[].start_line`, `unresolved.candidates[].node_id`, `attrs`.

Note: `evidence_class` is an edge field in schema 0.1, not a node field; the node side panel shows the classes of the node's incident edges and says so.

### 9.4 Results (to be measured in a browser)

No browser was available to the agent. **No frame rate or layout time was measured by the agent**, and no interaction feel or verdict was observed. The rows are left for the manager and user to fill in by opening both pages; "not measured: needs a browser" is the literal placeholder.

Measured by the user in a desktop browser on 2026-12-26 (layout ms as shown on each page; interaction feel was not reported row by row). Node and edge counts for A, B and C are from the manager's headless-Chrome run of the same pages.

| View | Nodes | Edges | Layout ms | Interaction feel | Verdict |
| --- | --- | --- | --- | --- | --- |
| React Flow A (crate overview) | 22 | 63 | about 30–40 | readable layered overview | keep |
| React Flow B (`crpg-rules`, symbols off) | 21 | 43 (from 124 graph edges) | about 30–40 | readable | keep |
| React Flow B (`crpg-rules`, symbols on) | 106 (21 + 85 symbols) | not recorded | 205 | not reported | keep |
| React Flow C (whole graph) | 214 | 427 drawn (+1 null-target) | 326 | renders, too wide to read at fit zoom | acceptable as a stress view, not a default |
| Cytoscape C (whole graph, built-in `cose`) | 214 | 427 drawn | about 600 | "a mess" (user) | drop |

**Decision:** React Flow + ELK is confirmed for Phase 1 (section 7 stands). Cytoscape.js is dropped as the fallback: it was slower on the same graph (about 600 ms against 326 ms) and its layout was harder to read. Layout cost stays well under a second for every view, so the renderer is not the constraint; readability is, which supports overview-first with drill-down and keeps the whole graph out of the default screens.

Known data-side counts for orientation only (from static inspection of the JSON, not a render measurement): View A selects 17 crates + 5 packages and 63 `depends_on` edges among them; View C has 214 nodes and 428 edges in the file, of which 427 have a non-null target and can be drawn; `crpg-core` drill-down has 11 modules, 9 files and 16 symbols, `crpg-rules` has 9 modules, 11 files and 85 symbols.

## Agent log

- 2026-12-26 (UTC) · claude-code/sonnet-5.5 (implementer) + T218 · Recorded the Phase 0 tool comparison with commands, versions, durations, per-tool misses and false positives, and GitNexus's footprint, so Phase 1 can pick extractors from measurements.
- 2026-12-26 (UTC) · opencode/deepseek-v4.1-flash-free + T219 · Recorded the throwaway React Flow + ELK and Cytoscape.js renderer spike, its pinned library versions, the real schema field names used and an unmeasured results table, so the manager can fill it in from a browser and confirm the Phase 1 renderer.
- 2026-12-26 (UTC) · opencode/deepseek-v4.1-flash-free + T219 attempt 2 · Recorded the corrected @xyflow/react CDN URL (the jsx-runtime external variant 404s) and the switch of the Cytoscape view to built-in `cose` after `breadthfirst` put all 214 nodes in one unreadable row, from the manager's browser check.
- 2026-12-26 (UTC) · claude-code/opus-5.5 (manager) + T219 results · Filled the §9.4 table with the user's browser layout times and recorded the decision: React Flow + ELK confirmed, Cytoscape dropped.

- 2026-12-31 (UTC) · Codex/GPT-6 + privacy review · Kept the toolchain and parallelism settings without a machine inventory.
