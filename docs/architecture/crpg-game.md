# crpg-game architecture

## Purpose

`crpg-game` is the crate that will turn a campaign's in-memory document set
into one immutable game definition: a pure, I/O-free `compile` whose result the
hosts, the CLI and tests share, so that no host re-derives what a campaign
means (ADR-0039 A3.1). It does no I/O. Walking a campaign directory is
`crpg-persist`'s job; this crate takes the walker's output as bytes.

## Position in the graph

It sits below `crpg-server` and above `crpg-script` (ADR-0039 A3.2). Its
`ALLOWED` row in `tools/lint/deps.py` is exactly `crpg-core`, `crpg-data`,
`crpg-rules`, `crpg-sim` and `crpg-script`; the manifest uses four of them
(`crpg-core`, `crpg-data`, `crpg-sim`, `crpg-script`) and not `crpg-rules`,
because nothing here needs it. It is not allowed `crpg-nav` (the host bakes at
attach), `crpg-ai`, the net crates, `crpg-persist`, `crpg-server`, `crpg-edit`,
`crpg-godot`, `crpg-cli` or `crpg-testkit`. `crpg-server`, `crpg-cli` and
`crpg-godot` will depend on it. It is in `IO_FREE_CRATES`, so no I/O crate may
appear in its dependencies, and `crpg-script` joined that set for the same
reason.

It carries `crpg-sim`'s determinism rules: no `HashMap`/`HashSet`, no `f64`,
`f32` for spatial values only. `tools/lint/determinism.py` scans it through
`CRATES` and `NO_F64_CRATES`.

## What exists today

The T193a skeleton only: `src/lib.rs` re-exports, from `crpg-data`,
`campaign_document_path`, `CampaignLimits`, `CAMPAIGN_LIMITS`, `SourcePath`,
`Digest`, `DataError`, `Diagnostic`, `DiagnosticCode` and `Severity`, and
defines `ENGINE_VERSION` (this build's `CARGO_PKG_VERSION`). There is no
`build.rs` and no binary. Tests: `tests/reexports.rs` (five of the re-exports,
by name, and the limits' values) and `tests/source_guard.rs` (no I/O names in `src/`).

## What is planned

- T193b: `compile` (its stages and `CompileError`), the identity and
  authoritative-content digest, the entry, variables, the page set and area
  bounds.
- T193c: placed creatures with `/stats/<k>` and `/faction` overrides applied,
  the encounter and record specs built from them, the faction relation table
  and hostility predicate, the seat plan and the presentation tables.
- T193d: cross-layer tests in `crpg-testkit` over the shipped campaigns.
- F0j-2: operations.
- Callers: F0l (host `start`/`attach`, grants, the save digest), F0m-1 (the
  bridge), F0n (`crpgc validate`/`play`) and F0r (hostility in the sim and AI).

## What consumers inherit

The re-exports above, so a caller without a `crpg-data` edge can name the
walker's classifier and limits. `CampaignLimits` here is not
`crpg_persist::WalkLimits`, and neither crate can convert to the other (no
edge): a caller copies the four same-named fields (`file_bytes`, `entries`,
`depth`, `total_bytes`) into the walker's limits (T193 Reading 17).

## Governing decisions

- [ADR-0039](../adr/0039-crpg-range-and-scope.md) A3.1–A3.8, row F0j-1.
- [T193](../../tasks/T193.md), the contract for this crate.

## Agent log

- 2026-12-23 (UTC) · claude-code/sonnet-5.5 (implementer) + T193a · Opened the doc with the crate's place below the server, the re-exports that exist today, the planned compile and callers, and what consumers inherit.
- 2026-12-23 (UTC) · claude-code/opus-5.5 (manager) + T193a review fix · Narrowed the description of `tests/reexports.rs` to the five names it pins, as the Claude reviewer found.
