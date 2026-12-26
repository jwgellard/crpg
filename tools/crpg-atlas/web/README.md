# CRPG Atlas web browser (Phase 1c)

Offline, read-only browser for a CRPG Atlas graph (`crpg-atlas-graph/0.2`).
React 18 + React Flow + ELK are bundled by esbuild; the built page loads no
network resources.

## Build and test

Run npm from this directory only:

```sh
npm ci
npm run build
npm test
```

`npm run build` writes `dist/atlas.js`, `dist/atlas.css` and `dist/index.html`
(deterministic, no timestamps). `npm test` runs `node --test test/` against
`src/graph.js`, the read-only `docs/architecture-explorer/sample-graph.json`
and the hand-built 0.2 fixture in `test/fixture-0.2.json`.

## Serve

From the repository root:

```sh
python tools/crpg-atlas/serve.py [--graph PATH] [--repo PATH] [--port 8765] [--no-browser]
```

The server binds `127.0.0.1` only, serves `tools/crpg-atlas/web/dist/` at `/`,
and adds `/graph.json`, `/status.json` (freshness from `atlas.py`
`compute_freshness`) and `/source?path=...&start=N&end=M` (cited lines and
whether the file changed since the graph commit). It writes nothing. If the
page cannot fetch `/graph.json`, it offers a file picker that parses a chosen
graph in memory; freshness then shows `freshness unknown`.

## Source layout

- `src/graph.js`: pure graph queries, no React or React Flow import. Exports
  `buildIndex`, `overview`, `crateView`, `neighbours`, `search`, `why`,
  `testsOf`, `edgesOf`, `dimensionsFor`, `labelStyleFor` (plus `matchTier`,
  `graphCaveat` and ordering constants).
- `src/main.jsx` and `src/atlas.css`: rendering only (header, overview, crate
  view with collapsible modules and folded/grouped imports, selection,
  side/evidence panels, search, status bar).
- `build.mjs`: esbuild bundle and HTML copy.
- `test/*.test.js`: `node --test` tests.

## Agent log

- 2026-12-26 (UTC) · opencode/deepseek-v4.1-flash + T222 · Added the bundled offline React Flow + ELK browser, its pure graph-query module, tests and README so the owner can explore the Atlas graph locally without network access.
- 2026-12-26 (UTC) · opencode/deepseek-v4.1-flash + T227 · Listed the new `dimensionsFor` and `labelStyleFor` exports so the source-layout note matches the larger, readable labels added for fit-zoom overview.
