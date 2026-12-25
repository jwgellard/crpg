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
| `src/definition.rs` | `GameDefinition`, `GameIdentity`, `Entry`, `EntryEncounter`, `PageSet`: the immutable definition. |
| `src/operations.rs` | `OperationTable`, `OperationEntry`, `OperationSource` and compile's stage-4 page-call checks. |
| `src/digest.rs` | `CONTENT_DIGEST_TAG` and the framed `content_digest`. |
| `src/placed.rs` | `PlacedCreature` (overrides applied) and `SpecTables` for one encounter spec. |
| `src/relations.rs` | `Relations`, `HOSTILE_BELOW`: the faction disposition table and side predicate. |
| `src/seats.rs` | `Seat`, `Seats`, `IMPLICIT_SLOT`: the seat plan. |
| `src/presentation.rs` | `Presentation`: merged locale strings, combatant names and sides, ability names. |

## What exists today

The T193a skeleton plus T193b's compile, T193c's placed creatures, specs,
relations, seats and presentation, T194c's operation table and stage-4 page
checks, T194d's per-host interpreter build, and T196a's entry encounters and
ruleset ids. `src/lib.rs` re-exports, from
`crpg-data`, `campaign_document_path`, `CampaignLimits`, `CAMPAIGN_LIMITS`,
`SourcePath`, `Digest`, `DataError`, `Diagnostic`, `DiagnosticCode` and
`Severity`, re-exports `CampaignPagesError` from `crpg-script`, exports the
T193b items (`compile`, `CompileError`, `Compiled`, `Entry`, `GameDefinition`,
`GameIdentity`, `PageSet`, `CONTENT_DIGEST_TAG`) and the T193c items
(`PlacedCreature`, `SpecTables`, `Presentation`, `Relations`, `HOSTILE_BELOW`,
`Seat`, `Seats`, `IMPLICIT_SLOT`), exports `EntryEncounter` (T196a), and
defines `ENGINE_VERSION` (this build's `CARGO_PKG_VERSION`). There is no
`build.rs` and no binary.
Tests: `tests/reexports.rs` (five of the re-exports, by name, and the limits'
values), `tests/source_guard.rs` (no I/O names in `src/`), `tests/compile.rs`
(C1–C13 over byte-copied fixtures `tests/fixtures/basic` and
`tests/fixtures/pages`, read from disk only by `tests/support/mod.rs`),
`tests/overrides.rs` (O1–O7), `tests/tables.rs` (T1–T4), `tests/operations.rs`
(O1–O14), which build their Q2, faction, prop and package additions in
memory, `tests/interpreter_build.rs` (B1–B4), `tests/entry_encounters.rs`
(A1–A3), and the unit tests in
`src/digest.rs` covering all 23 document kinds (through `include_bytes!`
where a fixture file exists, a struct literal otherwise) and in
`src/operations.rs` (U1, U2).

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
   absent-stat (`UnknownOverrideField`, P-2) and unusable-stat
   (`InvalidStatValue`, P-3) checks after the entry checks, in that order.
   P-2 refuses a `/stats/<k>` override whose `k` is not a key of the prefab's
   `stats`; P-3 refuses a stat the prefab has when the first ruleset declaring
   it as a base `Int` stat cannot use the raw value (fractional, or health
   outside 1..), whether or not the placement is in an encounter. After the
   entry and override checks, stage 4 builds the operation table
   (`OperationTable::from_loaded`) and appends `page_findings`: page call ids
   and `World`/`Graph` variable uses are judged per Readings 7–11 (see
   "Operations"). Findings are ordered entry, override, page, and all are
   collected, never fail-fast.
5. `crpg_script::campaign_interpreter(&loaded,
   PageVocabulary::builtin())`; its error is `CompileError::Pages(e)`, and
   the interpreter is dropped. F0j-2 added the operation table, operation-id
   check and `World`/`Graph` use check at stage 4 (T194c; Reading 2). Pages
   are judged with the built-in vocabulary, so a page calling an unknown
   action is refused here (Reading 15; O7).
6. Build the `GameDefinition`: identity and digest, entry (the three ids and
   the spawn placement's authored transform), variables, the page set, area
   bounds, the placed creatures with overrides applied, relations, seats,
   presentation, the loaded campaign and a clone of the manifest.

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
- `placed`: each creature placement's `PlacedCreature` by placement id (P-1,
  Reading 8).
- `relations`: the first-wins faction disposition table (P-6).
- `seats`: the authored or implicit seat plan (P-7).
- `presentation`: the merged locale, combatant and ability tables (P-8).
- `operations`: the stage-4 `OperationTable`: the sim's built-ins plus every
  `crpg.actions/1` document's `operations`, by id (O-1, O-2).
- Getters: `placed_creatures`, `placed_creature`, `creature_spec`,
  `spec_tables`, `relations`, `seats`, `presentation`, `operations`,
  `entry_encounters`, `rulesets`.

`entry_encounters()` maps `crpg_data::entry_area_encounters(&campaign)` field
for field, in document key order, to `EntryEncounter { id, ruleset, engage }`
where `engage: Option<usize>` is the authored trigger count (`None` absent,
`Some(0)` never). `rulesets()` lists every `Document::Ruleset` id in document
key order, duplicates as they occur. Both are pure reads (T196a A-1–A-3) and
let a host without a `crpg-data` edge read the entry encounters and ruleset
ids (ADR-0039 A3.4).

## Operations

`OperationTable` is the definition's operation surface (A1.2): `from_loaded`
collects every `Document::Actions` in document key order and `build` first
inserts the built-ins read from `crpg_sim::OperationRegistry::builtins()`
(`OperationSource::Builtin`), then each document's `operations` in authored
order (`OperationSource::Declared { file, target }`, from
`operation.action_signature()`); first wins, and `actions`, `checks` and
`triggers` add nothing (O-1). Rows are a `BTreeMap` by id; `get` looks one up,
`ids` ascends, and `declared_signatures` returns the declared signatures
ascending by id for `OperationRegistry::new` (O-2). The table is immutable and
part of the definition; the content digest does not move (O-8, Reading 12).

Stage 4's `page_findings` walks every `crpg.triggers/1` graph's action and
check nodes in document key order, graphs then nodes (O-7). For each call id
(Reading 7, 9): `quest.set` and `quest.is` pass; a table operation is refused
while `crpg_script::PAGES_CALL_OPERATIONS` is false (`NotAllowed`) or from a
check step (`CheckStep`); an id in an engine namespace that is not in the
table is refused (`Unknown`); any other id is left to stage 5, and compile
never repeats `validate_runnable`'s `unknown_action` (O-3). All three faults
emit `DiagnosticCode::UnknownAction` at
`/graphs/{g}/nodes/{j}/body/call/action_id` with the messages of O-4.

Each call's argument values are walked in pre-order (lists by index, maps by
ascending key, map keys not inspected); a `DataValue::Text` equal to the name
of any `World`- or `Graph`-scoped `VarDecl` of a `crpg.variables/1`,
`crpg.world/1` or a triggers graph's `locals` (standalone graphs excluded) is
refused as `UnsupportedVariableScope` at the argument key's escaped pointer,
once per (node, key, name), with the word of the first such declaration in
key then authored order (O-5, O-6, Reading 11). Declarations stay valid and
keep their `not_executed` warning (O-8). A node's call finding comes before
its use findings; one node can give both (O-6, O-7).

## The host interpreter

`GameDefinition::build_interpreter(&self, vocabulary: PageVocabulary) ->
Result<Interpreter, Vec<PageProblem>>` builds a fresh page interpreter for
one host (ADR-0039 A3.4, Reading 13): it passes the compiled `PageSet`'s
pages, quests and subject index to `Interpreter::new` with the host's
vocabulary (the built-ins plus its trusted extras) and nothing else. It
parses and validates no document, does no I/O and keeps no interpreter; every
call builds a new one and the definition is unchanged (I-1, I-3). `PageSet`
holds exactly `campaign_interpreter`'s inputs, so the result is `Ok` for
every compiled definition and every vocabulary `PageVocabulary::builtin` or
`PageVocabulary::new` builds, and it runs the pages as `campaign_interpreter`
on the same campaign and vocabulary does; the `Err` arm stays fail-closed
and returns `PageProblem`s, never a panic (I-2). A host calls it at every
`attach` because `Interpreter` is not `Clone` and `Host::restore` leaves pages
unbound.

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

## Placed creatures and specs

For every placement whose `prefab` is a `Document::Creature`'s id, in
document key order then authored order, `PlacedCreature` holds the owning
`area`, the authored `placement`, a `keyed` copy whose `prefab` is the
placement's own id, and the effective `creature` (P-1, Reading 8). The
effective creature is the prefab clone with each override in key order
applied when its `crpg_data::pointer_tokens` are `["stats", k]` with an
integer `v` (`stats[k] = Fx16_16::from_raw(v as i32)`) or `["faction"]` with
null (no faction) or text (a parsed id); every other override is left
unapplied. Overrides are replace-only: compile refuses (P-2) a `/stats/<k>`
that names no key of the prefab and (P-3) a raw value no declaring ruleset
can use (not a multiple of 65536, or non-positive health), because the sim
refuses both at start and at registration and a placement outside every
encounter can still become a record.

`SpecTables` is built from the definition (P-4, Reading 10): its rulesets,
encounters, abilities, outcome tables and effects map each document's id to
it (first in key order); its placements map every placement id to a
`PlacementAndArea` whose placement is the `keyed` copy for a creature
placement and the authored placement otherwise; its creatures map only each
creature placement's id to its effective creature; its `hostility` borrows
the definition's `Relations::hostility()` table. `encounter(id)` borrows
those maps into an `EncounterSpec` with `hostility: Some(self.hostility)`,
or `None` for no such encounter or an absent ruleset. Because the spec is
keyed by placement id, two placements of one prefab with different overrides
never collide; start reads
`placement.prefab` only for that lookup and stores neither it nor the
creature's id. Records take the caller's ruleset: `creature_spec(placement,
ruleset)` (P-5, Reading 11) is `None` unless both exist, and otherwise
carries the authored placement, its area and the effective creature.

## Relations

`Relations` wraps `crpg_sim::Hostility`: `from_loaded` collects every
`Document::Faction`'s relations in document key order and authored order into
`(faction.id, relation.faction, disposition)` entries and builds the sim
table with `Hostility::new`, whose first entry for a pair wins (P-6, Reading
12, F-1). `disposition`, `regards_hostile` and `opposed` delegate to the
sim's methods; `hostility()` exposes the table, and `HOSTILE_BELOW` is a
re-export of `crpg_sim::HOSTILE_BELOW` (one threshold, F-3).
`regards_hostile(a, b)` is true when the disposition is absent or below
`HOSTILE_BELOW` (0). `opposed(a, b)` is false for one side, for two factions
it is either side regarding the other hostile, and otherwise true, so an
`Alone` side opposes every other side. With no relations this matches today's
`side_a != side_b`. Every spec built from the definition carries the
definition's table in `EncounterSpec.hostility` (F-2), so a start from
`GameDefinition::spec_tables()` honours the authored relations; a definition
with no relations carries the empty table and starts byte-identically.

## Seats

The seat source is `crpg_data::seat_plan` (P-7, Reading 13). `Authored`
slots are copied unchanged with no implicit encounter. `Implicit`
encounters give one slot named `IMPLICIT_SLOT` (`"player"`) whose controls
are the encounter's participants in authored order without repeats that have
a placed creature on the first participant's side: when the first
participant's effective faction is `Some(f)`, same effective faction `f`;
when it is `None`, no faction and the same authored prefab as the first
creature (open question 1 B). No placed creature for the first participant
gives empty controls. `Missing` or `None` gives no slots.

## Presentation

`Presentation` merges every `Document::Locale`'s strings in key order, a later
key replacing an earlier, and resolves each ability id to its localized name
(P-8, Reading 14). For every placement, a creature placement's name is the
effective creature's localized name and its side is the effective faction's
localized name, else the effective creature's name; a non-creature placement
uses its own localized name for both. An unknown combatant is `(id, id)` as
text. Locale is outside the content digest, so equal digests may present
differently; F0l takes presentation from the attaching definition.

## What is planned

- T193d: cross-layer tests in `crpg-testkit` over the shipped campaigns.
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
- 2026-12-23 (UTC) · opencode-go/deepseek-v4.1-flash + T193c · Added the four T193c modules, "Placed creatures and specs", "Relations", "Seats" and "Presentation", the stage-4 override refusals, and the definition's new fields and getters (Readings 8–14).
- 2026-12-24 (UTC) · opencode-go/deepseek-v4.1-flash + T183f · Recorded that `Relations` wraps `crpg_sim::Hostility` with one re-exported threshold and that `SpecTables` carries the definition's table into every `EncounterSpec`, so specs honour authored relations.
- 2026-12-25 (UTC) · opencode-go/deepseek-v4.1-flash + T194c · Added `src/operations.rs`, the stage-4 page checks, the definition's `operations` field and the Operations section (O-1–O-8, Readings 7–12).
- 2026-12-25 (UTC) · opencode-go/deepseek-v4.1-flash + T194d · Added "The host interpreter" section for `GameDefinition::build_interpreter`, the `tests/interpreter_build.rs` fixtures and the T194d status in "What exists today" and "What is planned".
- 2026-12-25 (UTC) · opencode-go/deepseek-v4.1-flash + T196a · Added `EntryEncounter`, `GameDefinition::entry_encounters` and `rulesets`, the `tests/entry_encounters.rs` suite and the definition getters so a host can read the entry encounters and ruleset ids without a `crpg-data` edge.
