# crpg-data architecture

## Scope

T010 implements the headless campaign-format crate. The implementation contract is
[T010](../../tasks/T010.md); verification status belongs to the task record.
The only internal dependency is `crpg-core`.

## Module flow

- `types` holds typed values, fixed-point transforms, variable declarations,
  validated package coordinates, logical source paths, and digests.
- `ir` holds authored graphs and declarative action signatures.
- `document` holds entities, explicit aggregates, and the versioned document union.
- `canonical` supplies duplicate-rejecting integer JSON parsing and canonical bytes.
- `package` resolves a supplied flat semver catalog and owns byte-oriented lock APIs.
- `loader` accepts a logical path-to-bytes map and derives the complete object index.
- `pointer_edit` applies one RFC 6901 edit to a typed document at its current tag.
- `schema` generates 17 self-contained draft-2020-12 schemas from Rust shapes.
- `error` exposes fail-fast structural errors, without collected diagnostics.
- `migrations` owns the single production registry, pure per-type chains and the
  public `SchemaVersion` view consumed by the byte reader and the coverage gate.

Document reading passes through canonical parsing, envelope checks, current-or-
migrated schema selection, typed decoding, then lock-local checks. Loading adds
layout, engine compatibility, object indexing, package coverage and assets-lock
digest checks. Serialization shares those checks except engine compatibility and
derives identity independently of the mutable index. Callers own filesystem I/O.

## Authorities and consumers

Object ULIDs, immutable package ids, and logical source paths are separate domains.
The index includes roots and identified nested entries; aggregates have explicit
owners rather than invented ids. Core primitive serde remains authoritative and
data-local schema adapters describe its wire forms.

[E016](../../tasks/E016-campaign-envelope.md) assigns source hashes/import settings
to assets.lock, package versions/checksums plus one assets-lock digest to
campaign.lock, and future packaged-byte authority to a separate manifest.
[ADR-0008](../adr/0008-event-ownership.md) and
[ADR-0011](../adr/0011-event-payload-fields.md) assign authored IR here. Waits are
relative integer ticks; no execution or live-event dispatch belongs here.

Future rules conversion, editor, script and CLI consumers inherit portable source
bytes and typed references, never persisted interned handles. T012a migrations
are implemented as described below; T013 wrappers and T014 conversion remain
separate work.

## Semantic validation (T011a)

`validation` adds the collected pass that T010 defers: `validate` rebuilds
occurrence and ownership tables from `documents` in lexical-path, authored
order — never trusting the caller-mutable index — checks every typed ULID
reference at its exact pointer (dangling, wrong kind, foreign owner),
aggregate owners against sibling/root ids, slug uniqueness within kind,
variable default types, graph edge ports plus duplicate ports and
start reachability, dialogue reachability, quest completion, locale coverage
per referring field and table, and assets-lock membership for ambience. Object
references inside tagged values are walked recursively, including asset import
settings, and positioned at their `/value` member with RFC 6901 escaping.
`validate_files` calls `load_campaign` once and unifies the two outcomes:
one structural diagnostic from `diagnostic_for_data_error`, or the semantic
vector. `campaign_document_path` is the data-owned classifier between a
caller's directory walk and the loader layout predicates, which share one
implementation. Diagnostics serialize as six-field snake_case objects with
explicit nulls; `Display` is single-pathed and `Warning` stays non-fatal.
The `broken_references` fixture with its 14-diagnostic canonical snapshot and
the data-owned `expected.json` gate manifest pin the contract; T011b consumes
both generically without a same-task CLI edit.
`tests/fixtures/compile_expected.json` and the `*.compile.json` snapshots are
what `crpgc validate` (compile) prints per root (T199b); `expected.json` stays
`validate_files`' manifest and the migration gate's.

- **Duplicate faction relations (T211a).** `walk_relations` scans every
  `crpg.faction/1` document in lexical path order and its `relations` in
  authored order, emitting `duplicate_relation` (`Error`) at the later
  duplicate's `/relations/{i}/faction` and naming the first index. Duplicates
  are judged by target `faction` alone, within one document only, and generic
  reference findings stay independent. `unsupported_variable_scope` (T194a)
  is declared after `duplicate_relation`; no `crpg-data` pass emits it,
  `crpg-game`'s compile does (ADR-0039 A2.2).
- 2026-12-24 (UTC) · opencode-go/deepseek-v4.1-flash + T211a · Documented the `duplicate_relation` code and its per-faction duplicate scope beside the validation rules.
- 2026-12-25 (UTC) · opencode-go/deepseek-v4.1-flash + T194a · Named the `unsupported_variable_scope` code beside `duplicate_relation` and recorded that only `crpg-game`'s compile emits it.
- 2026-12-26 (UTC) · opencode-go/deepseek-v4.1-flash (implementer) + T199b · Named the compile manifest and `*.compile.json` snapshots beside `expected.json` and recorded what `crpgc validate` prints per root.

## Implementation notes

`Trigger`, `NodeBody`, `Port`, and `DialogueBody` keep their derived
`Serialize`/`JsonSchema` shapes but use hand-written `Deserialize` impls that
enforce exact key sets per `kind`: serde's derived `deny_unknown_fields`
silently ignores trailing fields on internally tagged unit variants such as
`{"kind":"end","extra":0}`, which the round-trip suite pins as rejected. The
17 checked-in schemas and the ten-file `one_area_one_creature` fixture are
byte-stable through the production writer; the fixture's assets-lock digest is
`957bc137f1abb3cde6cee277d10c099b1dcd2f8814a5fd0e29b1df3506ee44fb`.

## Schema authoring and gate 7

The explicit `generate_schemas` example writes the baseline. Ordinary compilation
and tests never write it. The read-only `schema_drift` integration test compares
the entire 17-file set and exact bytes in the existing Windows/Linux workspace
test jobs. Scoped attributes pin schema and fixture bytes to LF.

## Migrations (T012a)

`migrations` holds one sorted fifteen-family registry backing both the
dispatcher and `schema_versions`; only `crpg.item` is at version 2 behind a
tag-only `1 -> 2` edge, while the other fourteen families and both locks stay
at version 1 with no edges. `read_document` keeps syntax and envelope phases,
then migrates a complete historical chain in memory before strict typed decode
and lock-local checks, preserving syntax-over-unsupported-over-typed precedence
and per-file lexical order; `load_campaign` runs those migrated reads inside
its lexical-read phase before layout, engine, index, coverage and digest
phases, never erasing engine requirements. Locks are covered without edges and
never repaired: resolutions, checksums and the assets-lock digest stay with
their T010 authorities. The eleven-file `migration_v1/campaign` fixture pins
ten byte-identical `one_area_one_creature` files plus one `crpg.item/1` item,
its `migration_v1/expected.json` golden maps every path to current canonical
text with only the item tag advanced, `migrations.json` carries the single
edge, and the three-root gate manifest lets T011b validate the old campaign to
`[]` read-only. Immediate-edge oracles for superseded edges would live under
`migration_steps/<type>/<from>-to-<to>.json`; latest edges use their campaign
goldens. The unignored `migrations` and `migration_coverage` suites prove the
golden, registry, schema and serde agreement plus every prescribed failure on
in-memory copies without touching tracked files.

## Introspection (T013a)

`introspection` exposes the data-owned `explain_object` query for the future
CLI-only `crpgc explain`: one object plus its inbound and outbound typed
references as canonical JSON bytes with one final LF. The report carries `id`,
`kind`, `file`, `pointer`, the current serialized `object` subtree, and
lexically ordered `inbound`/`outbound` occurrence arrays; each occurrence
carries `file`, `pointer`, nullable `source`, `target`, and nullable
`target_location`. Kind spellings are the report words (`dialogue_node`,
`quest_state`), distinct from validation's message words. Top-level objects
retain their schema envelope; nested objects retain their actual nested shape.

The structural-versus-semantic boundary matches the writer: layout, duplicate
identities, local lock validity, package coverage, and assets-lock digest are
checked via the loader's shared structural check with writer precedence, and
structural failure wins over unknown id. Semantic findings never block
introspection. Locations are rebuilt from documents via the private shared
`inventory`, never trusting the caller-mutable index. The inventory is the
single authority for identity locations, typed traversal, and pointer
construction (campaign entry, world areas, neighbours, faction/inventory,
relations, prefab, dialogue/quest/graph sites, edge endpoints, recursive
`ObjectRef` in defaults/args/overrides/imports including branch cases and
locals, and aggregate owners); validation consumes it for generic checks and
specialized ownership while retaining its messages, precedence, reachability,
and sort policy. Sources name the nearest enclosing object (null outside any
identified object); outbound uses component-boundary subtree matching so
`/nodes/1` never absorbs `/nodes/10`. Ordering is `(file, pointer, target)`
lexically with ULID order. The CLI owns process/I/O treatment; data owns
object and reference semantics.

## Combat vocabulary (T016a)

`combat` holds four generic authored families added for the T016
headless-combat proof: `Ruleset` (stat declarations, health designation,
attribute list, one action-pool template, ability references, package
self-identity), `Ability` (dice string, checked attribute name,
outcome-table reference, per-outcome flat damage, action cost, targeting
flags), `OutcomeTable` (margin bands plus natural-face rules), and
`Encounter` (ruleset reference plus placement/initiative participants).
Schemas, layout families, migration registry entries (version 1, no edges),
index kinds, inventory occurrences, slug/locale participation, and
introspection spellings all extend the existing authorities; nothing is
duplicated. Document-local invariants fail at read time; cross-document
stat membership, pool affordability, and participant creature coverage fail
as collected `unknown_stat`/`invalid_cost`/`missing_stat`/
`invalid_stat_value` diagnostics. `Creature.stats` keeps its fixed-point
wire meaning: only an encounter participant's declared stats convert, and
only when whole, so existing campaigns are unaffected and the adapter can
never truncate silently. The canonical `rulesets/minimal-d6/` source and
its byte-identical `combat_basic` campaign copies keep one truth with a
test-enforced parity check; the campaign stays out of the gate-8 fixture
inventory by explicit decision.

## Second-ruleset vocabulary (T017a)

`combat` gains the effect family and the plural-pool/cost/defense/turn
vocabulary that lets a second ruleset vary behavior through content alone:
`Effect` (self/target aim, one shared `mod_type` with one effect-scoped
`PolicyWire`, ordered `EffectModifierWire` entries with `i32` values and
`i16` priorities, `duration_rounds >= 1` when `lifetime` is absent), `Ruleset.pools` (ordered
templates replacing the single `action_pool`), and `Ability` with retained
primary-pool `cost` plus `extra_costs`, `ends_turn`, optional `effect`,
`DefenseWire`, and optional `natural_die` index. `crpg.effect/1` is the
22nd schema; `crpg.ruleset/2` and `crpg.ability/2` carry the new shapes
with clone-then-publish `/1 → /2` edges supplying all-local defaults.
Schemas stay count-agnostic; the srd-lite content pins two pools, two
abilities, two bands-plus-natural versus two bands, one effect, and
duration 2. The canonical `rulesets/srd-lite/` source and its
byte-identical `combat_srd` campaign copies keep one truth with a
test-enforced parity check; the campaign stays out of the gate-8 fixture
inventory by explicit decision. Pool balances are values inside the
ruleset, never indexed objects, so the extra-pool walk resolves against
the owning ruleset's templates.

As-built: `MAX_EFFECT_MODIFIERS` is 4096 (mirroring T014); pools stay
unbounded beyond nonempty/unique. Empty spend fails at both layers
(`Malformed` on file load preserving the T016a zero-cost test,
`invalid_cost` on in-memory validation pinning the code). Migration oracles
for the two new edges share the existing `migration_v1/campaign` root with
three new files/keys; existing keys are byte-identical. The breaking
`pools` replacement breaks downstream `crpg-sim` compilation until B3; the
blocker with options is recorded in `tasks/T017a.md`.

### Real-time fields (T136a)

`Ruleset.round_ticks` (`u32`) and `Ability.recovery_ticks` (`u32`) and
`repeats_in_real_time` (`bool`) are optional-missing at the current
`crpg.ruleset/2` and `crpg.ability/2` tags, with no migration edge. Absence is
turn-based-only, today's only mode, so every existing document decodes and
encodes unchanged. Read time rejects a zero `round_ticks` or `recovery_ticks`
as `Malformed`, as the last check of its arm. `validate` only warns when they
appear under a ruleset with no `round_ticks` (T136b); defaulting
`recovery_ticks` to `round_ticks` is the sim's (T138). The fields are unchanged
by T136b, which adds no version bump (D32c).

- 2026-10-23 (UTC) · claude-code/sonnet-5.5 + T136a · Documented the three optional real-time fields added at the current tags, their read-time zero checks, and that semantics stay with the sim.

### Kernel-range surface (T136b)

D32c: no version bump, no migration and no fixture change. Every addition is
optional-missing or an additive variant at `crpg.ruleset/2`, `crpg.ability/2`
and `crpg.effect/1`, so each existing document decodes to today's value and
re-encodes byte-for-byte. The sim cannot execute any of it yet; T136c makes it
reject each feature with `UnsupportedAuthored` until T137 maps it.

- Stats: `StatKindWire` gains `Fixed`, `Bool`, `Enum{enum_id, variants}`,
  `Tags`, `Dice` (externally tagged, hand-written `Deserialize`);
  `StatDecl.derived` holds an `ExprWire` (adjacent `type`/`value`, six binary
  operators plus `Literal`/`Stat`) over `StatValueWire` literals.
- Resolution: `Ability.bonus_stats`, `DefenseWire::{Constant, ActorStat,
  Opposed}`, `DamageEntry.dice`, `Ruleset.initiative` (`InitiativeWire`).
- Effects: `EffectTargetWire::Stat{stat}` and `Effect.grants`.
- Read time (`Malformed`): enum domains, `health_stat` a non-derived `Int`,
  `attributes` `Int`, expression node/depth/total bounds, literals, references,
  cycles, chain length and kinds are all judged inside one ruleset, in the
  order the contract lists; `crpg-data` never depends on `crpg-rules`.
  Bounds are `MAX_EXPR_NODES` and its siblings in `combat.rs`, mirroring the kernel.
- Semantic: `unknown_stat` also covers `bonus_stats`, `ActorStat`, `Opposed`
  and effect `Stat` targets (valid means a declared, non-health `Int` stat);
  `missing_stat` applies to non-derived `Int`/`Fixed` stats and the whole-number
  check to `Int` only. `real_time_fields_without_round_ticks` is the crate's
  first `Warning`: an ability with `recovery_ticks` or `repeats_in_real_time ==
  Some(true)` under a ruleset with no `round_ticks`.

- 2026-10-23 (UTC) · claude-code/sonnet-5.5 + T136b · Documented the kernel-range surface added at the current tags, its read-time and semantic rules, and the first warning; the T136a line that `validate` has no rule for the real-time fields is superseded by the new warning.

### Creature lifecycle fields (T139d)

Four optional-missing fields join at the current tags, `crpg.ruleset/2` and
`crpg.encounter/1`, with no version bump, no migration edge and no fixture
change (D32c): `Ruleset.creature_persistence`
(`CreaturePersistenceWire`: `survivors`, `registered`), `Ruleset.late_join`
(`LateJoinWire`: `next_round`, `after_active`), `Ruleset.effects_on_exit`
(`EffectsOnExitWire`: `suspend`, `strip`, `strip_at_release`) and
`Encounter.respawns` (`bool`). Each is the last field of its struct. Absence
means today's behaviour, so every existing document decodes and re-encodes
byte for byte; an explicit `null` reads as absent and is never written back,
while an explicit default (`"survivors"`, `false`) is kept.

The three enums hand-write `Deserialize` in the `StatKindWire` string style:
a non-string fails `<key> must be a policy name` and an unknown string fails
`unknown variant` listing every variant. They add no read-time rule and no
diagnostic for any value or mix: the fields are hooks that the sim reads
(T139a, T139b). The `ruleset` and `encounter` schemas are regenerated, with
the enums as `$defs` string schemas and `respawns` as `boolean|null`.

- 2026-10-30 (UTC) · claude-code/sonnet-5.5 (implementer) + T139d · Documented the four optional creature-lifecycle fields and three wire enums added at the current tags, their decode and encode rules, and that no rule reads them in this crate.

## Agent log

- 2026-09-10 (UTC) · opencode/gpt-6-astra + T010 crate opening · Established approved module and authority boundaries before source implementation. This opening record does not claim completed implementation or passing gates.
- 2026-09-10 (UTC) · opencode/muse-spark + T010 implementation · Reconciled the opening record with the verified implementation, documenting the hand-written kind-tag deserializers and the checked-in schema/fixture bytes.
- 2026-09-13 (UTC) · opencode/muse-spark + T011a implementation · Documented the collected semantic-validation flow, the diagnostic and classifier authorities shared with the loader, and the broken snapshot plus gate-manifest consumers owned for T011b.
- 2026-09-17 (UTC) · opencode/muse-spark + T012a implementation · Documented the single-registry migration flow, the item-only current tags, the historical golden and coverage gate, superseding the migrations-deferred line without copying ADR rationale.

## Migration gate hardening after review

The test-only `tests/support/migration_gate.rs` now supplies shared validation
for immutable fixture snapshots, strict manifest rows, registry/schema/serde
agreement, contiguous edge coverage, full campaign output maps and immediate
oracle inventory. Both positive gates and negative mutation tests call these
validators. This replaces the initial negative checks that only compared
changed values or exercised JSON parsing independently of the gate.

Private registry tests compare actual registered edges with manifest rows and
execute each edge directly against its checked-in source/destination oracle.
Historical destinations use the conventional step file; current destinations
use the named document in their campaign golden. Inventory comparison rejects
extra files as well as missing ones. A two-edge private test demonstrates that
whole-chain output cannot substitute for an earlier immediate destination.
Only tests include this support module; production loading remains pure and
the public API, Item-only version bump and lock authorities are unchanged.

- 2026-09-17 (UTC) · opencode/gpt-6-astra + T012a review fixes · Documented the shared hard gate and direct registered-edge oracle checks, superseding the initial claim that all prescribed negative checks were already proven. Wider manifest numbers now fail strict u32 decoding instead of truncating into valid edges.
- 2026-09-18 (UTC) · opencode/muse-spark + T013a implementation · Documented the data-owned introspection report, the writer-shared structural boundary, the single inventory authority with ownership/subtree/ordering rules, and the data/CLI consumer split for the future explain command.
- 2026-09-26 (UTC) · opencode/muse-spark + T016a crate opening · Documented the four generic combat families, the read-time versus semantic validation split, the checked whole-number conversion preserving existing fixed-point meaning, and the canonical-source versus campaign-copy content ownership before source implementation.
- 2026-09-27 (UTC) · opencode/muse-spark + T017a crate opening · Documented the effect family with effect-scoped policy, the plural-pool primary-cost convention with all-local migration defaults, and the canonical-source parity for the second ruleset before source implementation.
- 2026-09-27 (UTC) · opencode/muse-spark + T017a implementation · Aligned the document with the as-built modifier bound, dual-layer empty-spend rule, shared-root migration oracles, and the downstream sim blocker recorded in tasks/T017a.md.

## Action-signature declarations (T029a)

Public module `action_signatures` (root re-export) is a declaration-only
store for IR action vocabulary under D16. `ActionSignatureStore::new` takes
caller-supplied, trusted `ActionSignature` values keyed by exact action id
(BTreeMap, lexical iteration), preserves parameter declaration order, and
derives an `ActionBundleIdentity`: the caller's bundle ULID plus a BLAKE3
revision over the canonical JSON of `{version, bundle, actions}`. Identity is
exact; there is no semver or additive compatibility. The bundle reader and
writer (`read_action_signatures` / `write_action_signatures`) use the crate's
strict integer JSON with duplicate-key rejection and a 32 MiB byte ceiling;
the reader recomputes the revision and refuses disagreement.
`validate_call` / `read_call` / `write_call` check an `ActionCall` against the
store in one pinned first-failure order: identity, identifiers, argument
count, depth/node/string budgets (iterative, before any recursive serde
walk), counted 64 KiB canonical size, unknown action, extra arguments, then
parameters in declaration order. Errors carry a stable code and logical JSON
pointer. The store holds no runtime implementation, registers no handler and
grants no authority to install one; T029b binds trusted handlers to this
identity. No schema, document family, migration or fixture changed.

- 2026-09-30 (UTC) · claude-code + T029a implementation · Documented the declaration-only store, content-derived bundle identity, strict bundle/call boundaries and first-failure order, stating that declarations carry no execution authority.

## Pointer edits and in-memory index (T058a)

Public module `pointer_edit` (root re-export) and one `loader` function give
the future `crpg-edit` its only JSON-level primitives, so the editor needs no
JSON pointer code, second parser, index builder or `serde_json`/`semver` edge
of its own. The contract is [T058a](../../tasks/T058a.md).

`edit_document(&Document, &PointerEdit)` is pure: it borrows the input, never
changes it, reads no clock, environment or randomness, and returns the same
result for the same inputs. Its flow, first failure wins:

1. `pointer_tokens` decodes the pointer: the 8,192-byte bound
   (`MAX_EDIT_POINTER_BYTES`), then RFC 6901 syntax with one left-to-right
   `~0`/`~1` pass.
2. The empty pointer (`RootPointer`) and a first token of `schema`
   (`SchemaTag`) are refused, so no edit can replace a whole document or
   touch its tag.
3. The new value text, if any, goes through the crate's strict parser
   (`Value`).
4. The document is serialized with its existing serde shape and walked on
   the owned value. Array tokens are checked only when an array is reached:
   `0` or `[1-9][0-9]*` is an index; `-` and indices too large for `usize`
   name nothing (`NotFound`); other spellings are `InvalidPointer`. `Set`
   replaces a member or element, or adds an absent member. `Insert` needs an
   array parent and an index `0..=len` or `-`. `Remove` needs an existing
   target.
5. The edited value is decoded at the tag it already carries, with local
   invariants, and then written once with the canonical writer (`Document`).

The edit is current-tag only: no migration runs and the variant cannot
change, so every `Ok` carries the current tag of its family. Every `Ok` is
also canonical: `write_document` succeeds on it and a strict re-read gives
it back. Normalisation is the typed round trip that loading and writing
files already apply (`Set /_note null` drops the note). Identity is not
policed here; the caller decides which ids may change.

`campaign_index(&BTreeMap<SourcePath, Document>)` is the writer's existing
private structural check, now returning the index it already built: case
collisions and required files, layout, local invariants, `build_index`, then
lock coverage and the assets-lock digest. `serialize_campaign` and
`explain_object` call the same function and discard the index, so all three
share one acceptance and one precedence. On success the index equals the one
`load_campaign` derives for the same documents, which the test suite checks
over every campaign fixture. It never sees an engine version, never migrates
and never runs semantic validation. Its precedence is the writer's, which
reports layout before local invariants where the loader's read phase does
the reverse; `load_campaign` is unchanged.

- 2026-10-04 (UTC) · claude-code + T058a implementation · Documented the pointer-edit flow and precedence, the current-tag-only, canonical and purity guarantees, and `campaign_index` as the writer's structural check returning its index, so the editor's primitives have one owner here.

## Ruleset UI document (T142)

Module `ui` holds `crpg.ui/1`, a presentation-only document a ruleset may ship
and a campaign copies to `ui/<package>.json` (layout family `ui/`, shared
`family` predicate, also in `campaign_document_path`). The registry now has 21
families and `generated_schemas` 23 files; `crpg.ui` enters at version 1 with
no edge. The document has no `id`, `slug` or `name`: it names its ruleset in a
required `ruleset` field, and nothing references it, so it has no `ObjectKind`
and is not in the object index. The library reads it only in `validate`, the
reference inventory and `UiSource`/`effective_ui`; no loader, lock, index or
migration path reads its fields, and `crpg-sim` never sees it.

- **Tolerant read (D5, U6).** Six closed sets (screen kind, section type, stat
  format, pool style, target hint, sort) decode an unknown spelling to an
  `Unknown` arm that re-encodes byte-identically, `value` included. A misspelt
  kind therefore fails campaign validation (`unknown_kind`) but never
  `load_campaign`, which is the server path. Every other structural defect
  (bad JSON, unknown field, wrong type, a bound broken, a selector or meter
  `type` that does not exist) stays `Malformed`. The constants in `ui.rs` are
  the only spelling lists; the JSON Schema lists the known values only.
- **Binding identities (D3, D10).** Stats bind by name, pools by template ULID,
  abilities and effects by ULID, outcomes by label text. "Resolves in the same
  ruleset" means: the stat is declared, the pool is a template, the ability is
  listed, the effect is applied by a listed ability, the outcome is produced by
  a listed ability's table or damage entries. An ability tag is declared by an
  `abilities` entry of the same document; an item tag is checked against the
  campaign and is only a warning.
- **Defaults (U5).** `UiSource` borrows the ruleset, its resolvable abilities,
  and the effects and tables they name. `generated_ui` and `effective_ui` are
  pure over it; an authored entry is never reordered, filled in or dropped.
- **Reference inventory.** `reference_occurrences` enumerates the ruleset,
  pool, ability and effect sites of a UI document (pools as `PoolTemplate`,
  resolved by `walk_ui` against the owning ruleset, never the object index).
- **Validation (T142b).** `walk_ui` runs right after `walk_combat`, one UI
  document at a time in path order. "R" is the document's `ruleset` resolving to
  a `Ruleset` in the shared identity table; with no R only the generic `/ruleset`
  finding appears, and every (R) check (undeclared stat, non-template pool,
  unlisted ability, unapplied effect, unproduced outcome, enum variant, meter
  and format-kind checks) is skipped, while duplicate, unknown-kind, reserved-kind
  and tag/group checks always run. Each pointer carries at most one finding, in
  the order generic reference, `duplicate_binding`, then the (R) resolution. The
  eight codes are emitted as:
  `unknown_kind` (an `Unknown` arm of the six tolerant sets), `reserved_kind`
  (`level_up`, `character_creation` screens, whose sections are then not walked,
  and `choice_steps` sections), `duplicate_binding` (ruleset per UI file, stat,
  pool, ability, effect, outcome, enum variant, category tag, known screen kind,
  and per screen the explicit stat, pool and ability ids; `all`, `group` and `tag`
  selectors are never compared), `unknown_outcome`, `unknown_tag` (an ability tag
  no `abilities` entry declares: error; an item tag no campaign item carries:
  warning), `unknown_group`, `unknown_variant` and `format_mismatch` (a format that
  does not suit the stat's kind, or a `fraction` stat meter that is not `int` or
  `fixed`). Existing codes are reused with UI messages: `unknown_stat`,
  `unknown_pool`, `foreign_reference`. Labels (stat label, short label,
  description and group, enum variant labels, pool, ability, effect and outcome
  labels) go through the shared locale coverage pass; icons of pools, abilities
  and effects are checked against `assets.lock` as `missing_asset`.
- **State.** T142a shipped the model, read-time checks, layout, schema, registry,
  inventory, `UiSource` and the defaults, and appended the eight variants; T142b
  emits them. Known gap (contract B31 against B30, B27 and B5): `effective_ui`
  never drops an authored entry, so an authored list at its bound, 64 screens
  plus defaults, or a ruleset name over 128 bytes can make the effective document
  fail its own read-time checks.

- 2026-11-07 (UTC) · claude-code/claude-sonnet-5-5 (implementer) + T142a · Documented the `ui` module, the tolerant-read rule for the six closed sets, the binding identities, the defaults and the inventory sites; `walk_ui` and the eight codes' emission remain T142b.
- 2026-11-08 (UTC) · claude-code/claude-sonnet-5-5 (implementer) + T142b · Documented `walk_ui`, the R rule, the one-finding-per-pointer order and where each of the eight codes is emitted, and recorded the B31 bound gap.

## Ruleset movement block (T148)

`Ruleset.movement` is an optional `MovementWire` on `crpg.ruleset/2`: no version
bump and no migration edge, because absence means nothing moves and every
existing document decodes and re-encodes unchanged (D32c, user decision D47).
Four wire types live in `combat.rs`: `MovementWire { speed, measure, turn }`,
`TurnMovementWire { pool, step, step_cost }`, `LengthWire` (a raw `Fx16_16`
constant or the name of a fixed stat, adjacent `type`/`value` shape) and
`MeasureWire` (closed, one value `euclidean`, also the default when absent).
`MAX_SPEED_PER_TICK_RAW` (`1 << 18`, 4 m per tick) is the one data-side speed
bound; `crpg-sim` (T036) should import it rather than declare another.

- Read-time (`Malformed`, run after the kernel checks, first failure wins): a
  constant speed within `1..=MAX_SPEED_PER_TICK_RAW`, a stat speed or step naming
  a declared `Fixed` stat (derived allowed), `turn.pool` equal to the `id` of one
  of the ruleset's pool templates, a positive constant step, then
  `step_cost >= 1`. A step constant has no upper bound.
- Introspection lists the pool as a pool-template edge at
  `/movement/turn/pool`; validation ignores pool-template sites, so it adds no
  finding.
- Semantic (`walk_combat`, per encounter creature stat, after the health check):
  a creature whose value for the speed stat is outside the speed bound, or for
  the step stat is not positive, gets `invalid_stat_value`; the speed finding
  wins when one stat serves both. Derived and missing stats get no movement
  finding.
- This crate gives the block no runtime meaning: resolving speed and step and
  computing cost belong to `crpg-sim`.

- 2026-11-08 (UTC) · claude-code/sonnet-5.5 (implementer) + T148 · Documented the optional ruleset movement block, its read-time and creature-value rules, and that it joins `crpg.ruleset/2` without a version bump (D32c, D47).

## Ability range (T149a)

`Ability.range` is an optional `Option<Fx16_16>` on `crpg.ability/2`, added at
the current tag with no version bump, no migration edge and no fixture change
(D32c, D50): absence means unlimited and writes nothing, so every existing
document decodes to the same value and re-encodes byte for byte. The wire is
the raw `i32` (a constant only, not T148's constant-or-stat `LengthWire`); an
explicit `null` reads as absent and is never written back.

- Read-time (`Malformed`, last check of the `Ability` arm): a raw below `1`
  fails `ability range must be positive`; there is no upper bound.
- Semantic (`walk_combat`, per listed ability, directly after the real-time
  warning): a range under a ruleset with no `movement` is
  `range_without_movement`, a `Warning` at `/range`; it never fails
  validation. With `movement` present there is no finding.
- `crpg-data` gives the field no runtime meaning: X2's admission check, the
  `within_range` formula and X3's retained order belong to `crpg-sim` (T149b).

- 2026-11-09 (UTC) · opencode-go/deepseek-v4.1-flash (implementer) + T149a · Documented the optional ability range, its raw `i32` wire, the positive read-time rule, the current-tag addition under D32c and the movement-less warning.

## Ruleset preview policy (T143a)
`Ruleset.preview: Option<PreviewWire>` is the ruleset's odds-preview policy
(ADR-0029 U9). `PreviewWire` holds `when` (`PreviewWhenWire`: `never`,
`actionable` or `planning`, hand-written decoder, the same shape as
`LateJoinWire`) and an optional `max_cost`. `MAX_PREVIEW_COST` = 16,777,216 is
the engine's ceiling and the largest declarable `max_cost`; an absent
`max_cost` means the ceiling. The one read-time rule, in
`validate_combat_local`'s ruleset arm, rejects a declared `max_cost` outside
`1..=16777216` with `ruleset preview max_cost must be 1..=16777216`. The schema
states the bound itself (`minimum` 1, `maximum` 16777216) through a
`schema_with` function, because the generator widens every `uint64` format to
the full `u64` range and would overwrite a `range` attribute.

Absence means `never`, not `actionable` (D3, the user's answer of 2026-11-14):
it keeps the current-tag rule (absent field, old behaviour, no version bump),
matches `show_odds` defaulting to false, and leaks nothing about hidden DCs
from an existing ruleset. This crate only decodes the policy; no rule reads it
here. The sim maps it (T143c).

- 2026-11-14 (UTC) · claude-code/claude-sonnet-5-5 (implementer) + T143a · Documented the optional ruleset `preview` policy, `MAX_PREVIEW_COST`, the read-time bound and why absence means `never` (D3).

## Authoring annotations (T167a)

The generated schemas carry four `x-` keywords that tell the M6 editor how to
show a field (ADR-0038 D1). They are annotations only: no keyword changes
decoding, validation or canonical document bytes, and `schemas/` changes by
added `x-` members alone.

| Keyword | Value | Meaning |
|---|---|---|
| `x-fixed-point` | `true` | An `int32` leaf is raw `Fx16_16` (65536 = 1.0). |
| `x-locale-key` | `true` | A string leaf is a locale key. |
| `x-asset` | `true` | A string leaf is an `assets.lock` key. |
| `x-ref-kinds` | array of kind words | A `UlidText` leaf references one of these kinds; `["pool"]` alone means a pool-template id of the owning ruleset. |

A keyword sits on the property's own schema node and describes the value
there or, through one `items`, object `additionalProperties` or non-null
`anyOf` step, each item, map value or the non-null branch. Kind words are
`inventory::kind_word`, the spelling `explain_object` reports; `"pool"` is not
an `ObjectKind` and is only the constant `POOL_REF_KINDS`. Each reference
field takes its list from the same `inventory::ALLOWED_*` constant its
`push_generic` call passes (`ref_kinds(ALLOWED_X)`), so no second reference
list exists. The four aggregate-owner fields (`PlacementsDocument.area`,
`TriggersDocument.area`, `LocaleDocument.campaign`, `VariablesDocument.campaign`)
read `ALLOWED_AREA` and the annotation-only `ALLOWED_CAMPAIGN`; no validation
path reads them.

Emission is schemars' field `extend`, also on tuple-variant payloads
(`DataValue::Fixed`, `UiPoolSelect::Ids`), so no schema transform exists.

`tests/schema_annotations.rs` walks every `properties` member of every
generated file and compares each candidate (an int32, string or id leaf not
named `id`, `slug`, `_note` or `schema`) with its checked-in `EXPECTED` table,
so a new field of those shapes fails until it is classified. `action-signature`
and `campaign-lock` hold no keyword. A later part or task that adds a site adds
its row; the table spells the kind words itself.

- 2026-12-02 (UTC) · claude-code/claude-sonnet-5-5 (implementer) + T167a · Documented the four D1 schema keywords, their single reference list in the inventory and the closed walk test that classifies every candidate site.

## Props and model assets (T167b)

`Prop` is a placeable scenery prefab (`crpg.prop/1`, `Document::Prop`,
`ObjectKind::Prop`) stored at `props/<stem>.json`, the same `family` predicate
in `check_layout` and `campaign_document_path`. Its fields are `id`, `slug`,
`name` (a locale key), `_note`, required `tags` and optional `model`; it has no
stats. Slugs are unique per kind, so a prop and a creature may share one.

`model` is an optional-missing `assets.lock` key on `Creature`, `Item` and
`Prop`, added at their current tags with no migration edge (absence reads and
writes exactly as before). A present key that is not in `assets.lock` is one
`missing_asset` at `/model`, from the one `check_model` helper in `validation.rs`
(the same message as `Area.ambience`). The schema carries `x-asset` on it.

`Placement.prefab` accepts a creature, item or prop: `inventory::ALLOWED_PREFAB`
(`ALLOWED_CREATURE_ITEM` renamed, now three kinds) drives validation, the
`wrong_reference_kind` message ("expected creature or item or prop") and the
`x-ref-kinds` of `Placement.prefab`. `ALL_KINDS` gains `Prop` last (19), so the
`DataValue::ObjectRef` payload keyword lists 19 words. The encounter-prefab
rule in `walk_combat` is unchanged: an encounter participant still needs a
creature.

The registry has 22 families and the generator writes 24 schemas, including
`prop.schema.json`.

- 2026-12-02 (UTC) · claude-code/claude-sonnet-5-5 (implementer) + T167b · Documented the prop kind, the optional `model` asset key on creature, item and prop, and the widened prefab kind set.

## Quest moves (T167c)

`crpg.quest` is at version 2 behind one `1 -> 2` edge (`migrations/quest.rs`).
A `QuestTransition` is `{target, _note?}`: the old opaque `condition` string is
gone (a `condition` member at `/2` is `Malformed`), because a quest's allowed
moves carry no condition (ADR-0038 D5). The step removes each transition's
`condition`; a non-empty text is kept as the new `_note`, prefixed
`condition (removed in crpg.quest/2): `, an empty one adds nothing, and a
non-string condition or an existing `_note` (never valid at `/1`) fails the
step. A failed step reaches `migrate_document` and `read_document` only as
`Malformed` "migration step failed" (`dispatch` hides step messages); the
step's own messages are pinned by the unit test beside it. The loader still
reads old quests through the edge, so no checked-in campaign changes.

`Quest::allows_move(from, to)` is the one definition of an allowed move in the
workspace: `None` is "not started" and moves only to `entry`; `Some(from)`
moves to the target of one of that state's transitions; `to` must be one of the
quest's states in both cases, and there are no implicit self-moves. Later
checks (the T053 diagnostic, start-up problem and run-time refusal) call it and
define no move rule of their own. `walk_quest_completion` is unchanged.

The only golden schema that changes is `quest.schema.json`; the migration
fixture root gains `quests/migrated.json` (ids 52 to 54), one manifest row and
one `expected.json` entry.

- 2026-12-02 (UTC) · claude-code/claude-sonnet-5-5 (implementer) + T167c · Documented `crpg.quest/2`, the condition-to-note migration and the single `Quest::allows_move` rule.

## Typed overrides and placement tags (T167d)

`crpg.placements` is at version 2 behind one `1 -> 2` edge
(`migrations/placements.rs`). A `Placement`'s `overrides` are
`BTreeMap<String, OverrideValue>`: the key is an object-relative RFC 6901
pointer into the prefab's own shape (`/stats/health`, `/faction`,
`/inventory`, `/model`) and the value is plain JSON in that field's shape, so
"Revert" is removing the key (ADR-0038 D6, R5). `OverrideValue` is untagged;
an integer decodes as `Integer` when it fits `i64` and as `Unsigned` only
above that, so every number the old format held survives. The step rewrites
each old tagged `DataValue` losslessly under key `"/" + escape(k)`; a value
that is not a tagged `DataValue` fails the step, and a key or value that means
nothing becomes a visible `unknown_override_field` or `override_type_mismatch`
finding rather than a load failure.

Reading 9 divides every prefab field into exactly two groups. The placement's
own fields (`id`, `slug`, `name`, `_note`, `tags`) are changed on the placement
itself; every other field is overridden. `inventory::override_field` is the one
table of overridable pointers: creature `/stats/<key>` (any key, so a stat the
prefab lacks may be added), `/faction`, `/inventory`, `/model`; item
`/stats/<key>`, `/model`; prop `/model`. `override_table_covers_prefab_fields`
fails when a prefab property is in neither group. Overrides are judged only
when `inventory::prefab_document` resolves the prefab to a creature, item or
prop. Reference-valued overrides are ordinary `Generic` occurrences ("placement
override") at `/placements/<i>/overrides/<escape(k)>[/<j>]`, so `check_ref` and
`explain_object` needed no change; `walk_overrides` reports the unknown pointer,
the wrong value shape and the missing asset.

`Placement.tags` is optional-missing (absent reads `[]`, `[]` is not written),
so JSON-built placements elsewhere keep working. `Placement::effective_tags`
is the one rule for R6's "own tags plus the prefab's".

The `combat_basic` and `combat_srd` fixture campaigns stay at `placements/1`;
their tests assert that serialization differs from the source only by the
retagged schema (their overrides are `{}`). Only `placement.schema.json` and
`placements.schema.json` change among the schemas: `OverrideValue` replaces
`DataValue` there and `tags` is added.

- 2026-12-02 (UTC) · claude-code/claude-sonnet-5-5 (implementer) + T167d · Documented typed overrides, placement tags, the single override field table and `crpg.placements/2`; also corrected the snapshot count to 14.

## Event pages (T053a)

An event page is one `EventGraph`: a trigger that names its subject, zero or
more `check` nodes, then `action` and `wait` nodes (ADR-0038 E1 to E4). T053a
gives the IR what that needs; T053b (`crpg-script`) runs it.

- **Subjects (B-1a).** `Subject` is `placement`, `prefab`, `tag` or `any`.
  `Trigger::Death { subject }` and `Trigger::QuestStateChange { quest, state }`
  carry optional fields, written only when present (absent and `null` both read
  as `None`), so every earlier document decodes and re-encodes unchanged and
  the fields join at the current tag. The id field of a subject is `target`,
  never `id`, because the schema walk treats a property named `id` as an
  identity. `any` ("When anything dies") is a deliberate choice and references
  nothing; a missing subject is not the same value and is refused when pages
  run, not by the schema. `Subject` has a hand-written `Deserialize` like
  `Trigger`; `Trigger`'s two changed arms use a key check that allows the
  optional keys.
- **Checks (B-2a).** `NodeBody::Check { call }` takes the `true` and `false`
  ports. The inventory records a `placement` or `prefab` subject at
  `<g>/entry/subject/target` (`trigger subject`; prefab accepts creature, item
  or prop), `quest` at `<g>/entry/quest` (`trigger quest`), `state` at
  `<g>/entry/state` (`trigger quest state`), and a `check`'s arguments like an
  `action`'s. So `validate` and `explain_object` see a page's references and
  the generated schemas carry `x-ref-kinds` on them. A tag and `any` are not
  references and record nothing.
- **Vocabulary (B-3a).** `page_actions()` is exactly `quest.set` and
  `page_checks()` exactly `quest.is`, each with required `ObjectRef`
  parameters `quest` then `state`. They live here, not in `crpg-script`,
  because the editor builds forms from signatures and `crpg-edit` cannot depend
  on `crpg-script`. `SignatureErrorCode::as_str` is public so a host can
  spell an error's code.
- **`quest_move_not_allowed` (B-4a).** A `quest.set` whose quest resolves to a
  root quest and whose state is not a state of it, or that no state ordering
  could ever allow (`Quest::allows_move`, the one move rule), is a finding on
  `<g>/nodes/<j>/body/call/args/state`. The walk from the graph's start tracks
  only what the page itself proves in one atomic run: a passed `quest.is`, or
  its own earlier `quest.set`. Any other action or a `wait` forgets, because
  other pages run meanwhile. A `QuestStateChange` trigger never fixes a source:
  another page on the same event may move the quest first, so a finding there
  would be a false problem.
- **`invalid_action_call` (B-5a).** A `quest.set` action or `quest.is` check
  is judged against the engine's own signatures (an `action` node against
  `page_actions()`, a `check` node against `page_checks()`, each in a store
  built with `Ulid::NIL`). Any other action id is not judged here: trusted
  extras exist only in the host's vocabulary, and `Interpreter::new` judges
  every call with it at startup.
- 2026-12-02 (UTC) · claude-code/sonnet-5.5 (implementer) + T053a · Documented the event-page IR (subjects, optional trigger fields, `check`, page vocabulary) and the two page diagnostics, including why a trigger never fixes a quest source.

## Public JSON reader (T103a)

`canonical` adds `JsonValue` and `parse_json` beside the document reader. A plan
(`crpg-edit`, W2) needs the strictness documents already get — unique object
keys, no exponent, no negative zero, integers within `i64`/`u64` — plus a number
with a fraction kept as the exact source text, because C6 hands that text to
`Fx16_16::from_str` and a `serde_json` `f64` would round past 15 digits. The
reader is therefore a hand-written recursive-descent scanner over validated
UTF-8: no new dependency, no float conversion, no `unsafe`, and one error shape
(`Malformed { path: None, message }`, whose `Display` is `malformed document:
<message>`). A fraction is `JsonValue::Decimal`, which serializes as a string,
so `canonical_json` of it writes the quoted form.

- **The document reader is untouched.** `parse` and `canonical_json` are not
  edited, so `read_document`, every document file and every canonical encoding
  still refuse `1.5` and every other fraction or exponent. Only the plan path
  reads through `parse_json`; a canonical document read by it re-encodes to the
  same bytes, and the two readers agree on every integer-only input.
- **Bounds are the document reader's.** Nesting is capped at 127 open
  containers (the 128th bracket is `nesting deeper than 127`, exactly where
  `serde_json`'s recursion limit of 128 refuses), the stack is bounded by that
  cap, escapes are the RFC 8259 set with surrogate pairs joined and a lone
  surrogate refused, and object keys must be unique after unescaping. Offsets in
  messages are byte offsets; input that is not UTF-8 reports the standard
  library's own text unchanged.
- `ObjectKind::word` / `from_word` delegate to the private `inventory`'s
  `kind_word` and `ALL_KINDS`, so `crpg-edit` has no second kind table: the
  report spelling `explain_object` and `x-ref-kinds` use is the only one.

- 2026-12-02 (UTC) · opencode-go/deepseek-v4.1-flash (implementer) + T103a · Documented the public strict scanner, its separate-from-documents rule, the shared 127-deep bound and `Decimal` as the plan's fraction text, because `crpg-edit` reads plans through it and must not gain a second number or kind table.

## Source asset digest (T059a)

`package::asset_digest(bytes) -> Digest` is the crate's one BLAKE3 hash of
arbitrary bytes: the `AssetRecord.hash` a host records for an imported source
file. `assets_lock_digest` calls it on the canonical lock bytes, so the lock
digest and a source file's digest are the same function and cannot diverge.
It is pure: no filesystem, clock, environment or state, and callers own the
read of the bytes. It adds no schema, document, migration or fixture.

- 2026-12-02 (UTC) · opencode-go/deepseek-v4.1-flash (implementer) + T059a · Added `asset_digest` beside `assets_lock_digest` and recorded that the lock digest now reuses it, so an imported asset's hash and the assets-lock digest are one hash.

## Seat plan and replication flag (T186)

ADR-0039 A3.5 and A1.10 add two optional members at the current tags (D32c):
`Campaign.players` (`Option<Vec<PlayerSlot>>`, each slot `{ slot, controls }`)
and `VarDecl.replicated` (`Option<bool>`; `is_replicated` is true only for
`Some(true)`). Both skip serialising when `None`, so every existing document
re-encodes to its own bytes and no tag or migration edge changes. The flag is
`Option<bool>` rather than a skip-if-false `bool` so an authored `false` is
kept and an editor `set` then `remove` at the pointer reverts cleanly. What a
flag means on a world, graph or local declaration is later work (F0g, F4).

Single-document rules are read-time `Malformed` (list not empty, at most 64
slots, slot grammar and length, unique slots, at most 1024 controls, no
placement in two slots), checked per slot in authored order so the first
failure wins; an empty `controls` is allowed (D87). Cross-document rules are
`validate`'s: each `controls` entry is a typed reference in the private
inventory's one reference list (so introspection lists the edge), and a
placement whose prefab is an item or prop is `seat_not_creature`.

The seat source is one public rule, module `runnable`: the manifest is the
first campaign document in key order; a placement's area is the `area` of the
first placements document that lists it; an encounter's area is its first
participant's; the start encounter is the first entry-area encounter whose
`engage` is absent; and `seat_plan` is `Authored` when `players` is present,
else `Implicit` on the start encounter (or the first entry-area encounter) or
`Missing`. Data names the encounter, not the side: the side rule needs the
ruleset and creature factions and belongs to `crpg-game`.

`validate_runnable` is a separate pass, not part of `validate`. Several callers
treat any `validate` finding, warnings included, as failure (the Godot open,
`crpgc play`/`demo`/`combat replay`, testkit loaders), and `implicit_seat_plan`
fires on every shipped campaign; a second pass breaks none of them and still
lives in `crpg-data`, where the editor can read it without linking `crpg-game`.
Both seat findings sit at the manifest's `/players`, where the fix goes.

- 2026-12-18 (UTC) · claude-code/sonnet-5.5 (implementer) + T186 · Documented the seat plan and replication flag, the readings that shape them and why the runnable findings are a separate pass from `validate`.

## Executable set and not_executed (T187)

`ir.rs` declares beside `page_actions` the page interpreter's executable
surface: `ExecutableSet`, `EXECUTABLE_SET`, `ENGINE_NAMESPACES`,
`MAX_ID_PART_BYTES`, `MAX_OPERATION_ID_BYTES`, `Trigger::kind_word`,
`NodeBody::kind_word`, `id_namespace`, `is_engine_namespace`, `is_id_part` and
`is_operation_id`. `runnable` adds `Condition`, `NotExecutedRow`,
`NOT_EXECUTED` (50 rows) and `not_executed_findings`, and extends
`validate_runnable` with the five positioned page and encounter errors, the
`several_start_encounters` warning and the table warnings, sorted once. Seven
`DiagnosticCode` variants join after T186's three.

- **Where (Reading 1).** The set, namespaces and id grammar live in `ir.rs`
  beside `page_actions`; the findings and table live in `runnable.rs`, never
  in `validate`, for the T186 reason that callers refuse on any `validate`
  finding.
- **The set is words (Reading 2).** Trigger and node kinds are the serde
  `kind` words (`snake_case`), exposed by exhaustive `kind_word` methods.
  The private `body_name` in `validation.rs` delegates to `NodeBody::kind_word`
  rather than keeping a second table.
- **Pages are `crpg.triggers/1` graphs only (Reading 3).** A standalone
  `crpg.graph/1` gets no page error, only the `not_executed` warning at row 30.
- **`unknown_action` is limited (Reading 4).** An `Action` or `Check` id is
  known when declared in `EXECUTABLE_SET` or when its namespace (text before
  the first `.`) is in `ENGINE_NAMESPACES`; arguments of `quest.*` stay
  `validate`'s `invalid_action_call`, other engine-namespace ids belong to
  `compile`, and an id with no `.` is unknown.
- **`missing_subject` covers both checked trigger kinds (Reading 5).** A
  `death` without `subject` and a `quest_state_change` without `quest` or
  `state` are reported at the interpreter's pointers; both missing on one page
  yields two collected findings.
- **`mixed_area_encounter` uses `placement_area` (Reading 6).** Every
  participant after the first whose placement has a different area is one
  finding at `/participants/<i>/placement`; a dangling participant (no area)
  is skipped because `validate` reports it.
- **`several_start_encounters` (Reading 7).** Among entry-area encounters with
  `engage == None`, each after the first in key order warns at its own
  `/engage`; the first remains T186's `start_encounter`.
- **Namespaces and id grammar are pinned for F0b (Reading 8).**
  `ENGINE_NAMESPACES` is the sorted A1.2 list; `is_id_part` and
  `is_operation_id` implement A1.1 (`<namespace>.<name>`, one dot, each part
  1..=32 bytes starting `a-z` then `a-z`/`0-9`/`_`, at most 64 bytes). The
  T187 findings themselves read only `id_namespace` and `is_engine_namespace`.
- **The table is data a generic matcher reads (Reading 9).** Each row is
  `(family, pattern, condition, status, owner)`. The matcher serializes each
  typed document of that family with `serde_json::to_value` (the current
  shape, the same root `validate`'s pointers use) and walks the pattern.
- **Rows beyond A3.8's list (Reading 10).** A placement's `/stats/<k>`
  override on item placements (owner F0j-1; `PlacementPrefabIn` narrows the
  row, as T193c applies creature `/stats/<k>` and `/faction` overrides),
  `Campaign`/`Area` variable declarations (owner F4),
  `Faction.relations` (F0l, deleted by T196i) and the whole `crpg.ui/1` document (F9) have no
  reader at this merge. Tags and `Campaign.entry` are deliberately absent.
- **The `on`-written page (Reading 11).** T103 B-E3 writes a standalone graph
  with no `area`; row 30 warns on it. Whether `on` should stop writing
  standalone pages is Open question 1; T103 is unchanged.
- **Owners (Reading 12).** Owners are ADR-0039 row ids, a plan id such as
  `T057`, or `none` when no row reads the surface. When a wiring task merges,
  the manager schedules the row's deletion; the wiring task never deletes it.

### Matcher grammar

A document's family is its schema type without the version (the serialized
`schema` member before `/`). Documents are visited in document key order; the
first document of a family in key order is remembered for `AfterFirst`. A
pattern is split on `/` after its leading slash; `""` is the document root and
yields no tokens. Tokens are compared with `inventory::escape_segment` of
object keys (`~` -> `~0`, `/` -> `~1`) and with array indices. A token `*`
matches any object member or array index; a token ending in `*` matches object
members whose escaped key starts with the text before the `*`; any other token
matches the escaped key or index text literally. A scalar stops the walk.

`Present` holds whenever the pointer exists; `NonEmpty` holds for a non-empty
array or object or a non-empty string; `In` and `NotIn` compare the value's
compact JSON text (`serde_json::to_string`) against the row's texts; `RefersTo`
parses a ULID string and resolves it through the first-occurrence table
`validate` builds (`inventory::object_occurrences`); `AfterFirst` holds when
the document is not the first of its family in key order; T211b's
`PlacementPrefabIn` holds when the concrete pointer is under
`/placements/<i>` and placement `i`'s root `prefab` resolves by first
occurrence to one of its kinds. Every holding match
emits one `not_executed` Warning at `(path, concrete escaped pointer)` with
message `{status}; owner: {owner}` and the fix `keep it for a later engine
version, or remove it`; two rows matching one pointer give two findings.

**Deletion rule.** Deleting a row removes its warning and nothing else: no row
has code of its own, so the one-line deletion leaves no dead code behind.

- 2026-12-22 (UTC) · opencode/deepseek-v4.1-flash-free (implementer) + T187a · Documented the executable set, id grammar, page and encounter runnable findings, the `not_executed` table, the matcher grammar and the rule that a wiring task never deletes its own row.
- 2026-12-24 (UTC) · opencode-go/deepseek-v4.1-flash + T211b · Recorded `PlacementPrefabIn`, the deleted placement `/faction` row, the item-only `/stats/*` row and the `F0l` owner on `Faction.relations`, reducing the table to 34 rows.
- 2026-12-25 (UTC) · opencode-go/deepseek-v4.1-flash + T212 · Corrected the campaign variable rows' owner to `F4` (owner line above) now that campaign variables have a store.
- 2026-12-30 (UTC) · opencode-go/deepseek-v4.1-flash (implementer) + T196i · Deleted the `Faction.relations` `/relations` row and corrected the table count to 50, because the host reads relations since T196g.

## Content limits (T188)

`loader` gains `CampaignLimits` (`file_bytes: u64`, `entries: usize`,
`depth: usize`, `total_bytes: u64`), `CAMPAIGN_LIMITS`, `ContentLimit`
(`FileBytes`, `Entries`, `Depth`, `TotalBytes`, with `word` returning
`file_bytes`, `entries`, `depth` or `total_bytes`) and
`load_campaign_with_limits`. `load_campaign` keeps its signature and delegates
with `&CAMPAIGN_LIMITS`.

- **The numbers (Reading 1, ADR-0039 A3.1).** 16 MiB per document
  (16,777,216) equals the save payload cap (`MAX_PAYLOAD_BYTES`) and the
  checkpoint cap (`MAX_CHECKPOINT_BYTES`), both read bounded at cap + 1; the
  largest authored document is 1,457 bytes today, a margin above 10,000×.
  65,536 entries is far above today's 65 files and leaves room for a large
  CRPG's thousands of documents. 128 directories deep matches the JSON
  reader's 128-level nesting bound and A3.3's walker. 256 MiB in all
  (268,435,456) is the summed length of every document, every kind counted.
  A contract may lower a number; raising one amends A3.1.
- **Phase (Reading 2).** The limits phase runs first in
  `load_campaign_with_limits`, over the whole input in key order, before any
  document is parsed: a refused set parses nothing and yields the same error
  whichever document is large. Precedence is limits; case collisions and
  required files; reads; layout; engine; index; locks. On success the rest is
  `load_campaign`'s body unchanged.
- **Per path (Readings 3–4).** In `BTreeMap` key order, first failure wins:
  (1) `entries`, this path being the `(entries + 1)`-th; (2) `depth`, the
  number of `/` in the path exceeding `depth` (directories below the root:
  `campaign.json` is 0, `areas/start/area.json` is 2); (3) `file_bytes`, the
  document's byte length exceeding it; (4) `total_bytes`, the running `u64`
  sum including it exceeding it.
- **Errors (Reading 7).** One `DataError::Limit { limit, max, path }` with
  Display `content limit {word} of {max} exceeded at {path}`; `entries` and
  `depth` widen with `as u64`. `DiagnosticCode::ContentLimit`
  (`content_limit`), a structural code with no editor hint, is reported at
  the crossing path with pointer `""`, `Error`, the Display as its message
  and no fix, so `validate_files` yields that one diagnostic. A set equal to
  every limit loads; only exceeding fails.

- 2026-12-22 (UTC) · opencode/deepseek-v4.1-flash-free + T188 · Documented the content limits surface, its four A3.1 numbers and why they hold, the whole-input limits phase and per-path precedence.

## Package actions document (T189)

ADR-0039 X5 and row F13a add one document family, `crpg.actions/1`, at
`actions/<name>.json`: a package's declared extension surface in its own
namespace. Module `actions` holds `ActionsDocument` (`_note`, `namespace`,
`actions`, `checks`, `operations`, `triggers`), `OperationSignature`
(`action_id`, `target`, `parameters`), `OperationTarget` (`none`, `optional`,
`required`) and `TriggerDeclaration` (`trigger_id`). It is declarations only:
no handler and no code. The registry now holds 23 families and the generator
writes 25 schemas, including `actions.schema.json`; this supersedes the counts
in the sections above.

The readings behind the shape:

1. It is a `Document` variant, not an identified object: no `id`, `slug`,
   `name` or `ObjectKind` (like `crpg.locale/1` and the locks), so it loads,
   migrates, lays out and digests like any other campaign document and adds
   nothing to the index, introspection or the editor's kind tables. One
   document declares one namespace; a campaign may hold several documents with
   different namespaces.
2. Ids follow A1.1 and stay in the package's namespace (A1.2): every declared
   action, check, operation and trigger id passes `is_operation_id` and its
   namespace is the document's. The namespace passes `is_id_part` and is not an
   engine namespace.
3. Single-document rules are read-time `Malformed`, first failure wins:
   namespace grammar, engine namespace, more than 1024 entries in a list, each
   id's grammar then namespace (lists in the order `actions`, `checks`,
   `operations`, `triggers`), a repeated id, then the signature checks. The
   cross-document rule is `validate`'s: every document after the first in key
   order with one namespace is `duplicate_namespace`, naming the first.
4. Signatures reuse `ActionSignature` and are checked by
   `ActionSignatureStore::new`, so `validate_call` takes them unchanged
   (`OperationSignature::action_signature` for operations). One id is declared
   once across actions, checks and operations; trigger ids are a separate list,
   since a trigger is not called.
5. An operation also declares its target rule, because a form and an offer
   need to know whether a target is asked for.
6. A handler's declared change set (A1.4) and a Lua handler's entry point (F15)
   are not here. Each may join `OperationSignature` later as an
   optional-missing field at `crpg.actions/1` (D32c). Custom trigger payloads
   likewise.
7. `validate_runnable`'s `unknown_action` is per declared id: an id whose
   namespace a document declares (the first in key order) is known only if that
   document declares it in one of the three signature lists. Its kind is left
   to `compile`. Other ids follow the T187 rules.
8. Custom triggers stay `unsupported_trigger` while `custom` is not in
   `EXECUTABLE_SET.triggers`; the row that runs them adds the check that the id
   is declared.
9. An actions document is a campaign document, so the 16 MiB content limit
   bounds it. The declaration-bundle format (`read_action_signatures`) is
   unchanged, has no campaign path and keeps its own identity rules.
10. `loader` and `campaign_document_path` share `family(path, "actions/")`.
11. The document is authoritative, so A3.1's digest covers it.
12. F13's host build will build an `ActionsDocument` from its registry and
    write it with `write_document`; F15 declares Lua actions, checks and
    operations here; `crpg-game` (F0j-2) reads `operations` into the operation
    table and `actions`/`checks` into the page vocabulary.

- 2026-12-22 (UTC) · claude-code/sonnet-5.6 (implementer) + T189 · Documented the `crpg.actions/1` shape, the readings behind it and the new family and schema counts.

## Equipment and rests (T171a1)

ADR-0039 F2 adds the data shapes F3 needs for equipment and rests, all
optional-missing at the current tags (D32c): no tag, migration edge, new
family or count pin changes. Three new public modules are re-exported at the
root: `condition` (`ConditionWire`, `CompareWire`, `MAX_CONDITION_NODES`,
`MAX_CONDITION_DEPTH`); `equipment` (the item half
`ItemEquipWire` with `Item.equip` and `Creature.equipped`, the ruleset half
`SlotWire`, `ItemTotalWire`, `ItemScopeWire`, `ItemSelectWire`, `ItemCostWire`
with `Ruleset.slots`, `Ruleset.item_totals` and `Ability.item_costs`); and
`rest` (`RestKindWire`, `RecoveryWire`, `RecoveryTargetWire`,
`RecoveryAmountWire` with `Ruleset.rests`). `Effect.lifetime`
(`EffectLifetimeWire`: `permanent`, `while_equipped`, `until_rest`) and
`EffectModifierWire.condition` join `crpg.effect/1`; the five touched schemas
(`effect`, `item`, `creature`, `ruleset`, `ability`) were regenerated by the
example.

- **Conditions (Reading 3).** `ConditionWire` is closed: `has_tag`, `stat`,
  `not`, `all`, `any`; the four tag nodes map one to one onto the kernel's
  `ConditionExpr`, so no `crpg-rules` change is needed and this crate still
  depends on nothing above `crpg-core`. A `stat` leaf is read only at a
  whole-entity site (an item's equip requirement, a rest's requirement,
  T171a2's prerequisites) through the rules view's `int` and `has_tag`, never
  inside the modifier pipeline. A modifier's `condition` is tags only
  (`tags_only = true`), because a stat-gated modifier could gate on the stat
  it changes. Limits `256` nodes and depth `32` mirror the kernel constants;
  comparisons are `at_least`/`at_most` on an `i32`.
- **Effect lifetime (Reading 5).** `Effect.lifetime` present requires
  `duration_rounds == 0`; absent keeps today's at-least-one rule. A
  non-round effect uses `0` rather than `1`, so combat start's existing
  zero-round refusal fails closed instead of running one round, and
  `duration_rounds` keeps its type for its existing readers. `until_rest`
  covers a rest's granted effect or any other source.
- **Equipment (Reading 7).** A ruleset lists `slots` (`slot` name and
  optional `capacity`, absent meaning 1). An item's `equip` says `fits`,
  optional `takes` (two-handed), `requires`, `effects` and `abilities`.
  Either hand is `fits: ["main_hand", "off_hand"]`; two-handed is
  `fits: ["main_hand"], takes: ["off_hand"]`; layers are a slot capacity above
  1. Slot names pass `is_id_part`; the member is `slot`, not `id`/`slug`,
  because the schema walk skips those names. Whether a slot exists is a
  run-time question: items are ruleset-neutral and creatures name no ruleset.
- **Starting equipment (Reading 8).** `Creature.equipped` lists item ids
  starting equipped; as a multiset it must lie inside `inventory` (read
  time). It names no slot: F3 places each item in authored order by the same
  rule as `item.equip` without a `slot`. A T171a2 pre-made is a creature and
  uses the same pair.
- **Item instances and costs (Readings 9, 10).** No instance data type is
  added: authored data names prefabs, charges are an item stat (a cost's
  `charge`), and the instance wire is v6 with F5. `Ability.item_costs` and a
  rest's `item_costs` share `ItemCostWire` (prefab or tag, amount at least 1,
  optional charge stat) instead of widening `AbilityCost`, which stays `Copy`
  and pool-bound; an item-cost ability still spends a pool.
- **Item totals (Reading 11).** `Ruleset.item_totals` declares a base `Int`
  stat that F3 keeps equal to the sum of an item stat over carried or equipped
  items. Formulas read it with today's `ExprWire::Stat`, so no new `ExprWire`
  variant or kernel node is needed.
- **Rest kinds (Reading 12).** `Ruleset.rests` holds `RestKindWire` entries
  named by `RestId`, so `RefreshWire::OnRest` and `rest.take` name them
  unchanged: `id`, locale-key `name`, `seconds`, then optional `includes`,
  `requires`, `costs`, `item_costs`, `recovers`, `grants` and `removes`.
  `RecoveryWire` targets a pool or `int` stat, with an optional fixed or stat
  amount (absent fills a pool or the health stat). With `rests` present every
  `on_rest` pool must name a declared kind; absent, ids stay unvalidated as
  today. The nine research points (several kinds, fixed time in seconds, pool
  or stat recovery, includes, reset via a pool refreshed by another kind, item
  cost by tag, requirement over tags and stats, granted/removed effects,
  interruption left to F3/F15) are covered by these members.
- **Clock and economy (Reading 13).** The campaign clock counts game seconds
  (D107), one fixed unit for every ruleset: F3 adds one `u64` of seconds in
  campaign scope. That changes the campaign clock (a rest's `seconds`) and the
  action economy (a rest's pool and item costs, an ability's item costs), not
  the encounter timeline (`rest.take` stays refused in an encounter); no rule
  here reads two timelines.
- **Operations (Reading 14).** Signatures stay in the built-in table, never
  `crpg.actions/1` (which refuses engine namespaces), so `ENGINE_NAMESPACES`
  does not change. F3 adds `item.equip`, `item.unequip` and keeps `rest.take`'s
  signature, so no registry identity moves here.
- **Overrides (Reading 15).** Creature `/equipped` joins `override_table_covers_prefab_fields`
  as `OverrideField::RefList(ALLOWED_ITEM)`, exactly as `/inventory`. Item
  `/equip` is not overridable (a different equip block is a different
  prefab): `override_table_covers_prefab_fields` takes a closed `PREFAB_ONLY`
  list whose names must exist in their schema and be neither own nor
  overridable, and `PREFAB_ONLY = [("item.schema.json", "equip")]`; a new
  prefab property still fails until someone decides.
- **Where rules run (Reading 16).** Same-document rules, including references
  to the ruleset's own stats, pools and rest kinds, are read-time `Malformed`
  in `condition.rs`, `equipment.rs` and `rest.rs`. References to other
  documents join the one `inventory` list (`item /equip/effects/<i>`,
  `/equip/abilities/<i>`, creature `/equipped/<i>`, ability
  `/item_costs/<i>/item/value`, rest `grants`/`removes`/`item_costs`), so
  `dangling_reference` and `wrong_reference_kind` come from the generic check
  and introspection lists the edges; pool references inside the ruleset are
  `push_pool` occurrences (`/rests/<i>/costs/<j>/pool`,
  `/rests/<i>/recovers/<j>/target/value`). A rest's `name` joins locale
  coverage at `/rests/<i>/name`.
- **`misplaced_effect` (Reading 6, B-20).** One new `Error` code,
  `DiagnosticCode::MisplacedEffect`, emitted by a `validate` pass after
  `walk_combat`: an item's equip effect that is not `while_equipped` (M1) and
  an ability's `effect` or a rest's `grants` effect that is `while_equipped`
  (M2), one finding per site, only when the id resolves to an `Effect`; `removes`
  is never judged.
- **Run-time meaning (normative for F3; not built here).** (1) A tag-only
  condition lowers to the kernel; any other condition is evaluated over the
  rules view of its subject (`has_tag` by `has_tag`, `stat` by `int`), and an
  unreadable stat makes it false. (2) `item_totals` recomputes the declared
  stat as the floor of the saturating sum of each instance's effective
  `item_stat` (absent is 0) over carried (equipped included) or equipped
  items. (3) `permanent` ends only when removed (a rest's `removes`, death);
  `while_equipped` attaches with its item instance and detaches at unequip;
  `until_rest` ends at the bearer's next completed `rest.take`. (4) Equip needs
  a prefab with `equip` and an unequipped carried instance: the slot is the
  named one (which must be in `fits`) or, with no `slot`, the first of
  `fits` the ruleset declares with room, every `takes` slot must be declared
  with room, `requires` must hold, then effects attach and abilities are
  granted; starting equipment uses the same rule in authored order, and an
  effective `equipped` outside the effective `inventory` or fitting no free
  slot is F3's typed refusal. (5) Item costs take `Prefab` instances or any
  `Tag` instances in inventory order; without `charge` `amount` instances are
  destroyed, with it one instance's `charge` stat drops by `amount` without
  going below 0; anything short refuses before any change. (6) `rest.take` on
  a ruleset with `rests` refuses an undeclared kind, a failed `requires` or an
  unpayable cost with nothing changed; then it pays costs, advances the clock
  by `seconds`, ends every `until_rest` effect, and delivers the kind then its
  `includes` breadth-first in authored order once each: per delivered kind
  `removes`, `on_rest` pools, `recovers` in order (full fills a pool or health
  to its maximum; others add with caps) and `grants`; included kinds'
  `seconds`, costs and `requires` do not apply. With no `rests`, behaviour and
  clock are unchanged.

- 2026-12-27 (UTC) · opencode-go/deepseek-v4.1-flash (implementer) + T171a1e · Documented the condition, equipment and rest shapes, the readings behind them, `misplaced_effect` and the normative F3 run-time meaning.
- 2026-12-27 (UTC) · opencode-go/deepseek-v4.1-flash (implementer) + T171a1j · Corrected the `check_condition` re-export, `NOT_EXECUTED` row count and the `duration_rounds` rule without `lifetime`.

## Creation and progression (T171a2)

ADR-0039 F2 adds the data shapes F3 needs for character creation and
progression. All four new `Ruleset` members are optional-missing at
`crpg.ruleset/2` (D32c): `options`, `choices`, `progressions` and `creation`,
in that order after `rests`. Absence means exactly the behaviour before, so no
tag, migration edge, family or schema count moves (23 families, 25 schemas),
and every existing document re-encodes byte for byte. A present list is
nonempty; inside new structs members are required unless marked optional.
`NOT_EXECUTED` ends with the four F3 rows N10–N13 (`/options`, `/choices`,
`/progressions`, `/creation`), 47 rows total.

### Shapes

Three public modules are re-exported at the root:

- `grant`: `GrantWire` (`stat`, `tag`, `ability`, `effect`, `items`, `pool`,
  `choice`, `advance`), `StatGrantWire`/`GrantOpWire` (`add`, `set`),
  `ItemsGrantWire`, `PoolGrantWire`, `OptionWire`, `ChoiceWire`,
  `ChoiceKindWire` (`options`, `points`), `PickWire`, `OptionSourceWire`
  (`list`, `tagged`), `PointsWire`, `PointStatWire`, and the limits
  `MAX_GRANTS` 256, `MAX_OPTIONS` 1024, `MAX_CHOICES` 1024,
  `MAX_POINT_STATS` 64, `MAX_POINT_COSTS` 256. `GrantScope` supplies the
  declared choice ids, progression ids and `xp_stat`s; `check_grants`,
  `validate_options_local` and `validate_choices_local` enforce the read-time
  rules. Ability and pool references are checked against the ruleset; effects,
  items and pre-made creatures are typed references in the one inventory list.
  `push_grant_refs` emits every grant reference at `<base>/<j>/value` for the
  three grant sites, so they cannot drift.
- `progression`: `ProgressionWire` (`id`, `name`, optional `xp_stat`,
  `levels`), `LevelWire` (optional `threshold`, `grants`) and the limits
  `MAX_PROGRESSIONS` 64, `MAX_LEVELS` 256; `validate_progressions_local`
  requires a threshold exactly when `xp_stat` is present, strictly rising
  thresholds, and refuses an `xp_stat` that is not a base `int` stat or is
  health.
- `creation`: `CreationWire` (hand-written `Deserialize`, derived
  `Serialize`/`JsonSchema`), `CreationStepWire` (`choose`, `grant`),
  `PremadeWire`, `AnswerWire` (`options`, `points`), the constants
  `MAX_CREATION_STEPS` 64, `MAX_PREMADES` 64, `CREATION_STEP_KINDS` and
  `RESERVED_CREATION_STEP_KINDS`, and `validate_creation_local`. The
  hand-written decoder reads each step's `type` first so an unknown or
  reserved kind fails with its own message naming the kind and its pointer.
  Pre-mades reference creatures through `inventory::ALLOWED_CREATURE`, beside
  `ALLOWED_ITEM`. Names join locale coverage (`/options/<i>/name`,
  `/choices/<i>/name`, `/progressions/<i>/name`).

### Readings 3–12

3. **One grant vocabulary, eight kinds.** `GrantWire` is shared by options,
   progression levels, creation `grant` steps and the `level.grant` operation.
   Grants apply in authored order, one at a time; repetition is legal and means
   what it says. `Effect.grants` (tags held while an effect is attached) is
   unrelated and unchanged.
4. **Options are one flat ruleset list.** An option has an id, locale name,
   selection tags, optional `requires` and grants; race, class, background,
   perk, spell and lifepath answer are all options and the shape has no such
   word. One option can be offered at creation and at a level and named by
   `level.grant`.
5. **Choices are named once.** `Ruleset.choices` holds the answer keys a
   player's command answers; the server re-checks. An `options` choice picks
   `count` options from a list or from a tag; a `points` choice distributes
   points over stats under a budget. One choice can be reused at every level.
6. **Prerequisites are `ConditionWire` unchanged.** `requires` runs the same
   whole-entity condition (`check_condition(..., false)`). "Option taken" and
   "level reached" are not new leaves: grants give the record a tag or raise a
   stat, and the condition reads it.
7. **Readable rising costs, one spend mechanism.** Each stat of a `points`
   choice lists `max` and `costs`; the k-th point costs
   `costs[min(k, len - 1)]` with the last entry repeating. `budget` is an
   `ExprWire` read over the record before any points land; spent must not
   exceed it. Derived `int` stats may be read by a budget.
8. **Progressions.** A progression is a list of levels of grants. With
   `xp_stat` it is XP-gated: strictly increasing thresholds and `level.up`
   takes the next level once the stat reaches it. Without one it is advanced:
   only an `advance` grant takes its next level. Multiclassing is an XP-gated
   `character` progression whose levels grant a `class` choice; several
   progressions run at once. No progression data means no progression.
9. **XP is an ordinary base `int` stat** named by `xp_stat`, changed only by
   `level.award`. A `stat` grant or a `points` choice naming an `xp_stat` is
   refused at read time (G13, L9), so no second path moves XP.
10. **Creation steps: `choose` and `grant` are defined; `roll` is reserved.**
    An unknown or reserved kind fails in `CreationWire`'s hand-written
    `Deserialize` naming the kind and pointer. Pre-mades are an authored
    creature plus authored answers: the record is reseeded from the creature
    and the steps run with those answers, giving a pre-made the same
    progression state as a hand-made one.
11. **The actor exists.** `create.commit` acts on the record already registered
    for the seat member; there is no sentinel actor and no `ruleset` argument.
12. **Operation signatures stay built-in.** `create.commit`, `level.up`,
    `level.award` and `level.grant` live in the built-in table, never in
    `crpg.actions/1`; `ENGINE_NAMESPACES` is unchanged. Answers fit as one
    `Map` argument keyed by choice id. `level.award` and `level.grant` are
    server-only: F3 adds `OperationRegistry::is_server_only` and the host's
    step 3 refuses a `Peer` call with `Authority`, while `Server` and the page
    path are unchanged.

### Effect grants (`misplaced_effect`)

B-21 extends the `misplaced_effect` pass to every `effect` grant at the
options, progression-level and creation-grant-step sites (`<base>/<j>/value`):
`while_equipped` is M2 with site `grant of ruleset {id}`, and a rounds effect
(no lifetime) is the new M3; `permanent` and `until_rest` give no finding, and
unresolved ids get only the generic dangling finding. No new diagnostic code is
added.

### Run-time meaning (normative for F3; not built here)

1. **Grants** apply in order to the actor's record: `stat` `add` (saturating
   `i32`) or `set` on the base value, on health changing maximum and current
   together (current not below 0); `tag` adds it if absent; `ability` joins the
   record's granted abilities (shared with equip abilities); `effect` attaches
   with its lifetime; `items` adds the instances in order and equips
   `equipped`; `pool` raises that pool's maximum and current by `amount`
   (saturating); `choice` answers it; `advance` takes the next level.
2. **A choice** reads `answers[choice id]`; a choice reached twice in one call
   is refused. `options`: offered options are the list in order or the options
   holding the tag in `options` order whose `requires` holds now and that are
   `repeatable` or not yet taken; the answer is distinct offered ids, exactly
   `min(count, offered)`; each answered option in answer order applies its
   grants and is recorded as taken. `points`: each key is a stat of the choice
   with points at most its `max`; spent is the sum of the k-th cost entries
   over stats (saturating `u64`); `budget` is evaluated on the record before
   any points (an `int`); spent must be at most budget (a negative budget
   admits only zero); then each stat gains its points in the choice's stat
   order.
3. **`create.commit`**: the actor's record, no encounter held, its ruleset has
   `creation`, and it is not yet created. With `premade`: it names a pre-made
   and `answers` is absent; the record is reseeded from that creature (stats,
   tags, inventory, equipped), keeping its entity and placement, then the
   steps run with the pre-made's answers. Without: the steps run with
   `answers` (absent is empty). Every answer key must be used. Then the record
   is marked created and keeps `name` (1..=64 UTF-8 bytes). Any refusal changes
   nothing.
4. **`level.up`**: a record, no encounter; `progression` declared and XP-gated;
   it has a next level; the record's `xp_stat` value reaches that level's
   threshold. Its grants apply with `answers`; the levels taken rise by one;
   every answer key must be used. An `advance` grant takes the next level of
   any progression ignoring thresholds and is refused when the table is
   exhausted.
5. **`level.award`**: a record, no encounter; `stat` is an `xp_stat` of a
   progression of the record's ruleset; `amount` is 1..=`i32::MAX`; the stat
   rises by it (saturating).
6. **`level.grant`**: a record, no encounter; `option` declared; its `requires`
   holds; it is repeatable or not yet taken; its grants apply with `answers`;
   it is recorded as taken.
7. With no `creation`, `create.commit` is refused; with no `progressions`,
   `level.*` are refused; nothing else changes.

- 2026-12-28 (UTC) · opencode-go/deepseek-v4.1-flash (implementer) + T171a2e · Documented the T171a2 grant, choice, progression and creation shapes, readings 3–12, the effect-grant `misplaced_effect` extension and the F3 run-time meaning.
- 2026-12-28 (UTC) · opencode-go/deepseek-v4.1-flash (implementer) + T171a2h · Corrected the T187 `NOT_EXECUTED` count to 47 rows, the total after T171a2's N10–N13 rows, so the architecture doc agrees with the table and tests.

## Combat extras (T171a3)

ADR-0039 F2 adds the data shapes F3 needs for three combat extras, all
optional-missing at the current tags (D32c): a target's stats added to a roll,
named damage routes, and a reaction block on an ability. No tag, migration
edge, family or schema count moves (23 families, 25 schemas), and every
existing document re-encodes byte for byte. `NOT_EXECUTED` ends with the four
F3 rows N14–N17 (`/target_bonus_stats`, `/damage_routes`, `/damage/*/route`,
`/reaction`), 50 rows total. Two new public modules are re-exported at the
root: `damage` (T171a3b) and `reaction` (T171a3c).

### Shapes

- **Target stats on a roll (T171a3a).** `Ability.target_bonus_stats:
  Option<Vec<String>>` appends after `item_costs`: distinct nonempty names of
  non-health `int` stats read from the target and added to this roll. Its
  read-time rule is B1 (`Malformed`); each unresolved name is one
  `unknown_stat` at `/target_bonus_stats/<i>` for a listed (non-orphan)
  ability. A present list must be nonempty and distinct; absent means none.
- **Damage routes (T171a3b).** `Ruleset.damage_routes:
  Option<Vec<DamageRouteWire>>` appends after `creation`.
  `DamageRouteWire { route, steps }` has a route name (`is_id_part`, unique
  per ruleset) and 1..=8 `DamageStepWire { target }`, where
  `DamageTargetWire` is `pool` (a pool template of the ruleset) or `stat`
  (the health stat or a declared non-derived `int` stat), adjacent
  `type`/`value` with derived decoding. Limits `MAX_DAMAGE_ROUTES` 64 and
  `MAX_DAMAGE_STEPS` 8. `DamageEntry.route: Option<String>` names the route
  an outcome's damage walks, `is_id_part` at read time; absent means health.
  Read-time rules live in `validate_damage_routes_local` (D1–D7; D8 on the
  ability arm); each unresolved route is one `unknown_damage_route`
  (`DiagnosticCode::UnknownDamageRoute`, after `MisplacedEffect`) at
  `/damage/<i>/route`. Each `Pool` step also emits a `push_pool` reference
  at `/damage_routes/<i>/steps/<j>/target/value`.
- **Reactions (T171a3c).** `Ability.reaction: Option<ReactionWire>` appends
  after `target_bonus_stats`. `ReactionWire { trigger, choice, unanswered?,
  requires? }` carries `ReactionTriggerWire` (`leaves_reach` with a positive
  raw fixed-point `reach`, or `targeted`), `ReactionChoiceWire` (`ask`,
  `auto`), `ReactionUnansweredWire` (`pass`, `use`; `ask` only) and an
  optional whole-entity `ConditionWire` on the reactor.
  `REACTION_TRIGGER_KINDS` is `leaves_reach`, `targeted`;
  `RESERVED_REACTION_TRIGGER_KINDS` is `attacked`; the trigger's
  hand-written `Deserialize` reads `type` first so the reserved kind and
  unknown kinds get their own messages, then enforces exact keys. Read-time
  rules live in `validate_reaction_local` (R3–R5 plus `check_condition` with
  `what` `"ability reaction"` and `tags_only` false); the first unknown
  condition stat is one `unknown_stat` at `/reaction/requires`.

### Readings

1. **A target stat already runs as a defence; what is missing is a target
   stat on the roll.** `DefenseWire` is unchanged: `target_stat` and
   `actor_stat` already give roll-over and `target_stat` checks. Roll-under
   "skill minus target defence" is said by `ActorStat` plus
   `target_bonus_stats` and a roll-under outcome table (one stat on each
   side, the target's on the roll side). No new `DefenseWire` variant, so
   `crpg-sim`'s exhaustive matches keep compiling.
3. **Damage routes are named on the ruleset; an outcome's entry names one.**
   Per-zone armour and hit locations choose the route per hit, so one route
   can serve many abilities. Absent `route` is today's landing on health.
4. **A step takes all it can; nothing else yet.** A step's capacity is its
   target's current value above 0; it absorbs `min(remaining, capacity)` and
   the rest overflows to the next step; what remains after the last step is
   lost. No `flat` or `share` take; a later optional member on
   `DamageStepWire` appends with no break.
5. **Death is health's transition alone; the walk always completes.** After
   the walk the target dies exactly when health was above 0 before and is 0
   after, with one `SimEvent::Died`; a route with no health step never kills.
6. **Two zones need no location system.** `body` and `head` are two routes
   named by an ability's entries. A later optional ruleset member may map a
   rolled location to a route name; with that member absent, absent `route`
   stays health.
7. **A route to a pool and a route to a stat.** A pool step lowers the
   combatant's balance, persistent between fights until the pool's `refresh`
   or a rest's `recovers` refills it (never above `max`). A stat step lowers
   the base value (health or a base `int` stat), with no maximum or refresh;
   it returns only through a rest, grant or effect. F3 adds no stored field
   for either.
9. **A reaction is an optional block on an ordinary ability.** The answer is
   the ability with its own roll, damage, effect and costs; costs are plain
   data on ordinary pools (one reaction per round is a pool with max 1,
   `on_round_start`, spent by `extra_costs`). Nothing named reaction, armour,
   shield or action point enters the engine beyond the trigger vocabulary.
10. **Triggers: closed and additive.** `leaves_reach` and `targeted` are
    defined; `attacked` is reserved, with its own message saying it is
    planned. The hand-written decoder is the trigger wire form.
11. **Who, what, when — fixed rules, not data.** The reactor is the holder;
    the counterpart is the mover or user and must be opposed; the answer
    always targets the counterpart. `requires` gates the reactor; `ask`
    offers the choice and `unanswered` says what silence means (absent is
    pass); `auto` takes it whenever it can. Ordering, nested windows and how
    a window waits are F3's.

The two example rulesets are exercised in `tests/combat_extras.rs`: S3
(`srd-lite` with `opportunity`, `brace` and `braced`) validates clean and
adds two N17 warnings, and the classless percentile ruleset
(`percentile`, `U75`/`U76`/`U78` and `U77`) reads alone with routes, a pool
step, a stat step and target stats.

### Seam for F3

F3 executes the shapes above; no run time lives here. Target stats append
roll modifiers from the target view after `bonus_stats` and are preflighted
like `bonus_stats`. The damage walk computes the total as today, spends the
costs, walks the entry's route (absent: health) saturating each target at 0,
then applies the death rule. `leaves_reach` opens on an opposed move beyond
a live reactor's reach (resolving with the mover at its last position
within reach); `targeted` opens before the roll of an admitted use naming an
opposed reactor. Candidates hold a matching ability whose `requires` holds
and whose costs are payable; per reactor the first `auto` in ruleset
`abilities` order is taken, else its `ask` candidates are offered together,
with `unanswered` resolving silence. The choice operation `combat.react`
takes actor, `None` target and optional `ability` `ObjectRef`; one window is
open at a time in the first version, stored as an ordered list so nested
reactions can follow without shape changes. A ruleset with no reaction
blocks opens no window and plays exactly as today.

- 2026-12-30 (UTC) · opencode-go/deepseek-v4.1-flash (implementer) + T171a3d · Documented the T171a3 combat-extras shapes, readings 1 and 3–7, 9–11, and the F3 seam so later work reads one account of target stats, damage routes and reactions.
