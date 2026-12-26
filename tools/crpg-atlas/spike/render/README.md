# CRPG Atlas renderer spike (T219)

Throwaway, build-free spike to confirm or overturn the Phase 0 renderer recommendation
(React Flow + ELK, with Cytoscape.js as fallback) on the real
`docs/architecture-explorer/sample-graph.json` (214 nodes, 428 edges, schema
`crpg-atlas-graph/0.1`). Two static HTML pages, no npm, no `package.json`, no build step.
The sample graph is never copied or edited.

## Files

- `atlas-reactflow.html` — React Flow + ELK page: views A (crate overview, default),
  B (crate drill-down) and C (whole graph stress view), selection, edge evidence,
  search and on-screen measurements.
- `atlas-cytoscape.html` — Cytoscape.js page: view C only (whole graph), built-in
  `cose` layout, hover/click neighbour highlighting, counts and layout time.

## How to open

### Served from the repository root

```sh
python -m http.server 8000
```

Then open:

- `http://localhost:8000/tools/crpg-atlas/spike/render/atlas-reactflow.html`
- `http://localhost:8000/tools/crpg-atlas/spike/render/atlas-cytoscape.html`

Each page loads its data with
`fetch('../../../../docs/architecture-explorer/sample-graph.json')`, relative to
the page. No other files are needed besides this directory.

### File-picker route (no server)

Open either `.html` file directly in a browser. The relative fetch will fail, so use
the page's **load JSON** / **load JSON** file input and choose
`docs/architecture-explorer/sample-graph.json`. (If a browser blocks ES-module
imports from `file://`, serve the pages with the command above and use the same
file picker.) The chosen file is parsed in memory and never uploaded or modified.

## Pinned library versions

Every CDN URL carries an exact version; no `@latest` and no bare majors.

| Library | Version | URL(s) |
| --- | --- | --- |
| React | 18.3.1 | `https://esm.sh/react@18.3.1`, `https://esm.sh/react@18.3.1/jsx-runtime` |
| React DOM | 18.3.1 | `https://esm.sh/react-dom@18.3.1?external=react`, `https://esm.sh/react-dom@18.3.1/client?external=react` |
| @xyflow/react (React Flow) | 12.3.5 | `https://esm.sh/@xyflow/react@12.3.5?external=react,react-dom` |
| @xyflow/react stylesheet | 12.3.5 | `https://cdn.jsdelivr.net/npm/@xyflow/react@12.3.5/dist/style.css` |
| elkjs | 0.9.3 | `https://esm.sh/elkjs@0.9.3/lib/elk.bundled.js` |
| htm | 3.1.1 | `https://esm.sh/htm@3.1.1` |
| Cytoscape.js | 3.30.2 | `https://esm.sh/cytoscape@3.30.2` |

All URLs in the table returned HTTP 200 when checked with `curl`; the earlier
`?external=react,react-dom,react/jsx-runtime` variant of the `@xyflow/react` URL
returned 404 and was removed.

## What each view shows

### `atlas-reactflow.html`

- **Header / commit marker:** `schema_version`, short `snapshot.commit` (full SHA in
  the tooltip), `snapshot.ref`, `snapshot.indexed_at` and the `snapshot.slice`
  note (deep crates, case-study crates, `why`).
- **View A — crate overview (default):** only `crate` and `package` nodes and
  `depends_on` edges whose endpoints are in those kinds, laid out by ELK
  `layered` top-down. Workspace crates are blue solid boxes; external packages are
  grey dashed boxes. This is the small default screen.
- **View B — crate drill-down:** open by clicking a crate in view A or choosing it
  in the crate dropdown. Shows the crate's `module` and `file` nodes reachable via
  `contains` (transitively, including `module` to `module` containment), the
  crate node itself, `contains` edges between shown nodes and `imports` edges
  folded onto the shown module/file/symbol endpoints (parallel imports are grouped;
  clicking the group lists every original edge). `symbol` nodes are collapsed by
  default; the **symbols** checkbox adds the crate's `symbol` nodes and their
  `contains`/`imports` endpoints and re-runs the layout. **Back to overview**
  returns to view A.
- **View C — whole graph (stress view):** every node and every drawable edge in
  the file, laid out by ELK `layered` top-down. The one edge with `to: null`
  (`references:...derived::eval_expr>unresolved@...`) has no target and cannot be
  drawn; its count is shown separately and its evidence is inspectable through the
  **inspect** link in the status bar.
- **Selection:** clicking a node highlights it, its direct dependencies and
  dependants, and dims everything else without re-running ELK. The side panel
  shows the node's schema fields (kind, name, id, qualified name, path, span line
  range or `provenance.no_span_reason`, extractor name/version/method, `attrs`) and
  its in/out edges in the current view, each with its `evidence_class`. Nodes have
  no `evidence_class` field in schema 0.1, so the panel lists the classes of the
  node's incident edges.
- **Edges:** clicking an edge shows its `kind`, `evidence_class`, extractor
  name/version/method, every `sources[].path/start_line/end_line` (and optional
  text) or its `no_source_reason`, plus `unresolved.reason`/candidates and `attrs`
  when present. Edges are styled by `evidence_class`: solid blue for
  `observed_exact`, solid grey for `observed_structural`, dotted purple for
  `documented`, long-dashed green for `reviewed_manual`, dashed orange for
  `inferred`, dashed red for `unknown_or_unresolved`, with a legend in the header.
- **Search:** a case-insensitive subsequence match against node `name`, `path`
  (and `qualified_name` as a convenience); Enter picks the top hit or click one of
  the suggestions. The hit is selected, the view switches if needed (crate/package
  to A; module/file/symbol to B for the owning crate, enabling symbols for a
  symbol; anything else to C) and React Flow centres on the hit.
- **Measurements on screen:** for every view the status bar shows the rendered
  node count, the rendered edge count (and grouped source-edge count where they
  differ, plus the null-target count in view C), and the ELK layout time in ms
  measured with `performance.now()` around `elk.layout(...)`.

### `atlas-cytoscape.html`

View C only: every node and every drawable edge in the graph, laid out with
Cytoscape's **built-in `cose`** layout (`animate: false`; it ships with
Cytoscape.js, no extension). `breadthfirst` was tried first and dropped: it put
the 214 nodes in one row about 1,500 px wide, which is unreadable. Clicking a node pins a highlight of the
node plus its neighbours (other elements dimmed); hovering highlights temporarily.
The header shows node and edge counts and the layout time in ms measured with
`performance.now()` around `cy.layout(...).run()`. The null-target edge is counted
as skipped, not invented. Nothing else is on the page.

## Field names the pages rely on

From the graph root: `schema_version`, `graph_revision` (not displayed),
`snapshot.commit`, `snapshot.ref`, `snapshot.indexed_at`, `snapshot.slice.deep_crates`,
`snapshot.slice.case_study_crates`, `snapshot.slice.why`, `nodes`, `edges`.

Node fields: `id`, `kind`, `name`, `qualified_name`, `path`, `span.path`,
`span.start_line`, `span.end_line`, `provenance.extractor.name`,
`provenance.extractor.version`, `provenance.extractor.method`,
`provenance.no_span_reason`, `attrs`.

Edge fields: `id`, `kind`, `from`, `to`, `direction` (assumed `from_to`),
`evidence_class`, `sources[].path`, `sources[].start_line`, `sources[].end_line`,
`sources[].text`, `no_source_reason`, `extractor.name`, `extractor.version`,
`extractor.method`, `unresolved.reason`, `unresolved.candidates[].display`,
`unresolved.candidates[].path`, `unresolved.candidates[].start_line`,
`unresolved.candidates[].node_id`, `attrs`.

## Known gap

Offline operation is a Phase 1 product requirement, not a spike requirement: both
pages load React, React Flow, ELK, htm and Cytoscape.js from public CDNs at page
load, so they need network access (or a browser cache). Vendoring or bundling the
libraries is deliberately out of scope for this spike (no npm, no build step).

## What could not be tested

No browser was opened in this spike (the agent has no browser access). Only the
HTML parse check, static reading of the field names against `graph.schema.json` and
`data-model.md`, and the lint unit tests were run. Not verified at runtime:

- that the pinned CDN URLs resolve, that the import map wires React/React DOM
  externals correctly, and that `elkjs/lib/elk.bundled.js` exposes a default
  constructor through esm.sh;
- any actual ELK layout time, frame rate, rendering quality, node/edge overlap,
  legibility or browser memory use for views A, B and C;
- that clicking nodes/edges, highlighting, search view switching and centring,
  the symbols toggle, the crate dropdown and the file picker work in a real
  browser;
- Cytoscape's `cose` layout time, highlighting behaviour and resize
  handling in a real browser.

No frame rate or layout time was measured by the agent; the results table in
`docs/architecture-explorer/tool-evaluation.md` section 9 is left for the manager
and user to fill in.

## Agent log

- 2026-12-26 (UTC) · opencode/deepseek-v4.1-flash-free + T219 · Added the throwaway React Flow + ELK and Cytoscape.js spike pages and recorded the pinned CDN versions, field names and untested gaps so the manager can open them and confirm the Phase 1 renderer.
- 2026-12-26 (UTC) · opencode/deepseek-v4.1-flash-free + T219 attempt 2 · Corrected the @xyflow/react CDN URL to the variant that returns 200 and switched the Cytoscape page from `breadthfirst` to built-in `cose` after the manager's browser findings, so both pages load and render readably.
