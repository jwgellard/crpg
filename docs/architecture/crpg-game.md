# crpg-game architecture

## Purpose

`crpg-game` is the crate that turns a campaign's in-memory document set into
one immutable game definition: a pure, I/O-free `compile` whose result the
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

## Modules

| Module | Contents |
|---|---|
| `src/lib.rs` | Re-exports for callers without a `crpg-data` edge and `ENGINE_VERSION`. |
| `src/compile.rs` | `compile`, `CompileError`, `Compiled`: the six stages and entry consistency. |
| `src/definition.rs` | `GameDefinition`, `GameIdentity`, `Entry`, `PageSet`: the immutable definition. |
| `src/digest.rs` | `CONTENT_DIGEST_TAG` and the framed `content_digest`. |

## What exists today

The T193a skeleton plus T193b's compile. `src/lib.rs` re-exports, from
`crpg-data`, `campaign_document_path`, `CampaignLimits`, `CAMPAIGN_LIMITS`,
`SourcePath`, `Digest`, `DataError`, `Diagnostic`, `DiagnosticCode` and
`Severity`, re-exports `CampaignPagesError` from `crpg-script`, exports the
T193b items (`compile`, `CompileError`, `Compiled`, `Entry`, `GameDefinition`,
`GameIdentity`, `PageSet`, `CONTENT_DIGEST_TAG`), and defines `ENGINE_VERSION`
(this build's `CARGO_PKG_VERSION`). There is no `build.rs` and no binary.
Tests: `tests/reexports.rs` (five of the re-exports, by name, and the limits'
values), `tests/source_guard.rs` (no I/O names in `src/`), `tests/compile.rs`
(C1–C13 over byte-copied fixtures `tests/fixtures/basic` and
`tests/fixtures/pages`, read from disk only by `tests/support/mod.rs`) and the
unit test in `src/digest.rs` covering all 23 document kinds (through
`include_bytes!` where a fixture file exists, a struct literal otherwise).

## Compile stages

`compile(files, engine_version)` is pure, deterministic and I/O-free: `files`
is the walker's output and `engine_version` is the engine text hosts pass
(Reading 1). Stages run in order and the first failure returns:

1. Parse `engine_version` with `engine_version.parse()`; the type is inferred
   from `load_campaign`, so the crate needs no `semver` edge. A parse failure
   is `CompileError::EngineVersion { text }`.
2. `crpg_data::load_campaign(files, &version)`; its error is
   `CompileError::Load(e)` unchanged. The version is parsed before loading,
   `load_campaign`'s error unchanged, and nothing is built before stage 6.
3. `crpg_data::validate` then `crpg_data::validate_runnable`; let `d` be both
   lists concatenated, each in its own order. Any `Error` in `d` returns
   `Invalid(d)`. Otherwise compile's own stage-4 findings `c` are appended:
   if `c` is non-empty, `Invalid(d ++ c)`. On success `Compiled.findings` is
   `d`, every warning of the two passes (Reading 3).
4. `compile`'s own whole-definition checks. Entry consistency (Reading 5):
   on the manifest at its path, `entry.area` must be in the `areas` of the
   `Document::World` whose id is `entry.world`, else a `ForeignReference`
   error at `/entry/area` (`entry area {area} is not an area of world
   {world}`); and `entry.spawn` must be a placement of a
   `Document::Placements` whose `area` is `entry.area`, else a
   `ForeignReference` error at `/entry/spawn` (`entry spawn {spawn} is not a
   placement of area {area}`). Both may be reported, in that order. Refusals
   reuse existing `crpg-data` diagnostic codes (Reading 4); T193c adds its
   absent-stat and unusable-stat checks here.
5. `crpg_script::campaign_interpreter(&loaded,
   PageVocabulary::builtin())`; its error is `CompileError::Pages(e)`, and
   the interpreter is dropped. No operation table, operation-id check or
   `World`/`Graph` use check exists yet (Reading 2; F0j-2 adds them). Pages
   are judged with the built-in vocabulary, so a page calling an unknown
   action is refused here (Reading 15).
6. Build the `GameDefinition`: identity and digest, entry (the three ids and
   the spawn placement's authored transform), variables, the page set, area
   bounds, the loaded campaign and a clone of the manifest.

`CompileError`'s `Display` is pinned: `EngineVersion { text }` renders
`engine version {text:?} does not parse`; `Load(e)` and `Pages(e)` render the
inner error's text; `Invalid(d)` renders `campaign refused: {n} error(s);
first: {f}` where `n` counts only `Error`s and `f` is the first `Error`'s
`Display`.

## The definition

`GameDefinition` is immutable: constructed once by `compile` through a
crate-private constructor, private fields, getters only, no `&mut self`
method and no reassignable public field. It holds:

- `identity: GameIdentity { campaign, version, digest }`, where `campaign` is
  the manifest id and `version` is the manifest's `version.to_string()` text
  (Reading 7).
- `campaign: LoadedCampaign`, the validated loaded campaign, and `manifest`:
  a clone of its `Document::Campaign`.
- `variables`: every `VarDecl` of every `Document::Variables` and
  `Document::World`, in document key order then authored order (Reading 16).
- `pages: PageSet`: the graphs of every `Document::Triggers` and every
  `Document::Quest` in document key order then authored order, and
  `SubjectIndex::new(campaign_placement_facts(&loaded))`; exactly
  `campaign_interpreter`'s inputs (Reading 15).
- `entry: Entry { world, area, spawn, transform }`, copied at stage 6 from
  the manifest and the spawn placement.
- `area_bounds`: every `Document::Area`'s id mapped to its authored `Bounds`.

## The digest

`GameIdentity.digest` is `asset_digest` over this framing (Reading 6):

```
CONTENT_DIGEST_TAG = b"crpg.content-digest/1\n"
for each included (path, document) of loaded.documents in ascending SourcePath order:
    (path.as_str().len() as u64).to_le_bytes()
    path bytes
    (files[path].len() as u64).to_le_bytes()
    files[path]                       // the raw input bytes, never re-serialized
```

`in_content_digest` is one exhaustive `match` on `Document` naming all 23
variants, with no `_` arm. It is `false` for `Locale`, `AssetsLock`, `Ui` and
`CampaignLock`, and `true` for the other 19. The framing copies the documents
once (at most 256 MiB, A3.1's total); there is no incremental hasher without a
`blake3` edge. Locale is outside the digest, so two definitions with equal
digests may present differently (F0l takes presentation from the attaching
definition). The framing is durable once F0l puts this digest in saves:
changing what it covers or how it is framed needs a version bump and a
reviewed re-baseline.

## What is planned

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
- 2026-12-23 (UTC) · opencode-go/deepseek-v4.1-flash + T193b · Added the module table, the compile stages, the immutable definition and the framed content digest, and recorded the T193b fixtures and tests.
- 2026-12-23 (UTC) · claude-code/opus-5.5 (manager) + T193b review fix · Corrected how the digest unit test builds its 23 kinds (nine are struct literals, not `include_bytes!`), as the Claude reviewer found.
