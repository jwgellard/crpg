# T167-draft-b — blind contract draft for M6 authoring data prerequisites (`crpg-data`)

Status: **draft, blind, not approved.** A Claude architect writes the final contract; the user approves it. Nothing here is approved.

## Task

Give `crpg-data` the data prerequisites ADR-0038 §D (`docs/adr/0038-authoring-ux.md:454–477`)
requires before the M6 editor tasks, in five small parts (T167a–T167e) in this
order: D1 authoring annotations in the generated schemas; D2 a placeable `prop`
kind (Q1 recommended, accepted `tasks/T101.md:3`); D3 an optional model asset
reference on creature, item and prop; D5 `QuestTransition` loses `condition`
with a migration; D6 typed per-placement overrides with a migration; D7 tags on
placements (creatures and items already carry them,
`crates/crpg-data/src/document.rs:121`, `crates/crpg-data/src/document.rs:149`)
while the IR trigger subject half is T053's. Terrain (D4) stays T063's. Every
part is `crpg-data` only; no new dependency (`tools/lint/deps.py:48`); schema
versions and migrations are S-set (`docs/IMPLEMENTATION_PLAN.md:94`). Nothing
here is approved: a Claude architect writes the final contract and the user
approves it.

## Parts

Five parts, each one crate (`crpg-data`), in dependency order. Small beats
large: each part re-baselines only its own schema and fixture bytes, so review
(H-golden) sees one change at a time. S-set marks the serialized
version-and-migration set (`docs/IMPLEMENTATION_PLAN.md:94`); the rest joins at
the current tag under the additive rule (`crates/crpg-data/AGENTS.md:41`).

| Part | D item | Scope | S-set | goldens: |
|---|---|---|---|---|
| T167a | D1 annotations | keyword emission in `schema.rs`, all 23 schemas re-baselined, walk test | **yes** (all 23 `schemas/*.schema.json` change at once) | `schemas/*.schema.json` (23 files) |
| T167b | D2 prop kind | `Prop` shape, `crpg.prop/1`, `ObjectKind::Prop`, prefab widening, `props/` layout | **yes** (registry + new family) | `schemas/prop.schema.json` (new), `placement.schema.json`, `placements.schema.json` |
| T167c | D3 model refs | optional `model` on creature, item, prop + `missing_asset` check | no (optional-missing, current tag) | `schemas/creature.schema.json`, `schemas/item.schema.json`, `schemas/prop.schema.json` |
| T167d | D5 quest moves | `condition` removed, `crpg.quest/1→2` migration, `quest_moves` helper | **yes** (version bump + edge) | `schemas/quest.schema.json`, `tests/fixtures/migrations.json` + golden |
| T167e | D6+D7 overrides+tags | typed overrides, required placement `tags`, `crpg.placements/1→2` migration | **yes** (version bump + edge) | `schemas/placement.schema.json`, `schemas/placements.schema.json`, `tests/fixtures/migrations.json` + golden |

Order: T167a, then T167b, then T167c, then T167d, then T167e. T167e is last
because override validation reads the D1 keywords (T167a) and the prop field
shapes (T167b); T167c precedes T167e so the `model` field exists before the
override pointer table is pinned. T167d is independent of T167b/T167c and may
run between them only if no other S-set part is in flight.

### T167a owns
- `crates/crpg-data/src/schema.rs` (keyword emission only)
- `schemas/*.schema.json` (all 23, re-baselined)
- `crates/crpg-data/tests/schema_drift.rs` (walk-test extension)
- goldens: the 23 schema files above.

### T167b owns
- `crates/crpg-data/src/document.rs` (`Prop` struct, `Document::Prop` arm)
- `crates/crpg-data/src/inventory.rs` (`ObjectKind::Prop`, `ALL_KINDS`, prefab kind set)
- `crates/crpg-data/src/validation.rs`, `introspection` (prop occurrences, slug/locale participation)
- `crates/crpg-data/src/migrations/mod.rs` (`crpg.prop/1`, no edge), `loader.rs`/`campaign_document_path` (`props/` family)
- `schemas/prop.schema.json` (new), `schemas/placement.schema.json`, `schemas/placements.schema.json`
- goldens: the three schema files above.

### T167c owns
- `crates/crpg-data/src/document.rs` (`model` field ×3), `validation.rs` (one `asset_known` site)
- `schemas/creature.schema.json`, `schemas/item.schema.json`, `schemas/prop.schema.json`
- goldens: the three schema files above.

### T167d owns
- `crates/crpg-data/src/document.rs` (`QuestTransition` without `condition`), `validation.rs` (reachability unchanged)
- `crates/crpg-data/src/migrations/quest.rs` (new step), `migrations/mod.rs` (`crpg.quest/2` + edge), `Document` tag
- `schemas/quest.schema.json`, `tests/fixtures/migrations.json` (new row) + golden
- goldens: `schemas/quest.schema.json`, the quest migration golden.

### T167e owns
- `crates/crpg-data/src/document.rs` (`PlacementOverride`, `Placement::overrides`, `Placement::tags`)
- `crates/crpg-data/src/migrations/placements.rs` (new step), `migrations/mod.rs` (`crpg.placements/2` + edge), `validation.rs` (two new codes)
- `schemas/placement.schema.json`, `schemas/placements.schema.json`, `tests/fixtures/migrations.json` (new row) + golden
- goldens: the two schema files, the placements migration golden.

## Readings

Design decisions this draft makes. Each needs the architect's confirmation.

1. **Five parts in T167a→T167e order, not one large task.** One large task
   would re-baseline all 23 schemas plus two migrations in a single review;
   small parts keep each H-golden review to one change. *Rejected:* a single
   T167 (unreviewable baseline churn) and per-D-item parts for D6/D7-placement
   (one family cannot bump twice without a wasted `2→3` edge).
2. **D1 keywords are custom `x-` keywords: `x-fixed-point`, `x-locale-key`,
   `x-ref-kinds`.** The emitted set today is standard draft 2020-12 only
   (`tasks/T167-facts.md:51`); no standard keyword names fixed-point, locale
   key or kind-filtered ULID, so a standard keyword would lie to third-party
   validators. *Rejected:* `format` names (the `format` values `int16`/`uint8`
   are already non-draft names, `tasks/T167-facts.md:51`, and overloading them
   collides with real formats) and `description` tagging (unmachineable prose
   I4 cannot branch on).
3. **D2 is a new `Prop` kind (Q1(a)), not items-as-props.** Accepted as
   recommended (`tasks/T101.md:3`); items-as-props would show scenery among
   pick-up-able things (`tasks/T101.md:79–82`).
4. **D3 `model` is `Option<String>` assets.lock key, optional-missing, like
   `UiPool.icon` (`crates/crpg-data/src/ui.rs:161`).** Absence means none;
   presence is checked by the one reference check `asset_known`
   (`crates/crpg-data/src/validation.rs:1012`)
   and fails as `missing_asset` at `/model`, exactly as ambience and icons
   do (`crates/crpg-data/src/validation.rs:1740`, `crates/crpg-data/src/validation.rs:1922`). *Rejected:*
   a ULID reference (assets are lock entries keyed by path, not objects).
5. **D5 migration refuses non-empty `condition`; empty `condition` migrates
   silently.** No JSON under `campaigns/`, `rulesets/` or fixtures carries a
   non-empty quest `condition` (`tasks/T167-facts.md:174`), so refusal loses
   nothing real and silently dropping an authored condition would destroy
   intent. *Rejected:* silent drop of non-empty conditions.
6. **D6 overrides are a `Vec<PlacementOverride>` of `{pointer, value}` in
   authored order, validated against the prefab kind's schema.** R5 owns this
   shape (`docs/adr/0038-authoring-ux.md:759`); the untyped map
   (`crates/crpg-data/src/document.rs:334`) cannot say which field a value
   targets. *Rejected:* keeping `BTreeMap<String, DataValue>` with a
   parallel type table (a second reference-field list, i.e. the drift defect
   `crates/crpg-data/AGENTS.md:85` forbids).
7. **D7 trigger subject belongs to T053, not to any T167 part.** The subject
   needs interpreter semantics (which trigger kinds accept which of the three
   subject forms, R6 `docs/adr/0038-authoring-ux.md:773`); data has no such
   reader today (`Trigger` carries no subject, `crates/crpg-data/src/ir.rs:44`,
   and `subject` matches nowhere per `tasks/T167-facts.md:180`). A data-only
   subject field would be an unread shape. T167 only adds the tag vocabulary
   the subject ranges over. *Rejected:* adding `subject` here.
8. **R4(b) authored-move check is T053/T054's, over data's `quest_moves()`
   helper.** "Source and target both fixed" spans a trigger (source) and an
   action (target), e.g. trigger "quest q enters S1" plus action "set q to
   S2"; triggers and actions are the interpreter's (`tasks/T167-facts.md:185`,
   `tasks/T167-facts.md:188`). Data owns the moves table; the check and its
   diagnostic live where actions are read. U-R4-1's "problem" is therefore
   proven by a T053 test. *Rejected:* a data-side scan of action args
   (action-id vocabulary without the interpreter drifts from it).

## Interface

Exact Rust types and signatures. All paths are `crates/crpg-data/src/`.

```rust
// document.rs — D2: new prefab kind beside Creature (crates/crpg-data/src/document.rs:103) and Item.
pub struct Prop {
    pub id: Ulid,                                   // UlidText schema, identity (not a reference)
    pub slug: String,
    pub name: String,                               // locale key (x-locale-key)
    pub note: Option<String>,                       // `_note`, optional-missing
    pub stats: BTreeMap<String, Fx16_16>,           // fixed-point map values (x-fixed-point)
    pub tags: Vec<String>,                          // author-defined words, authored order
    pub model: Option<String>,                       // D3: assets.lock key, optional-missing; None = none
}
// document.rs — D3: one field appended last to Creature (crates/crpg-data/src/document.rs:106) and Item (crates/crpg-data/src/document.rs:134):
pub model: Option<String>,   // assets.lock key, optional-missing; absent = today's behaviour

// document.rs — D5: QuestTransition (crates/crpg-data/src/document.rs:277) keeps only its target:
pub struct QuestTransition { pub target: Ulid }     // QuestState reference (crates/crpg-data/src/document.rs:282, crates/crpg-data/src/inventory.rs:1004)

// document.rs — D6+D7: Placement (crates/crpg-data/src/document.rs:317) changes two fields:
pub struct PlacementOverride { pub pointer: String, pub value: DataValue }
pub overrides: Vec<PlacementOverride>,  // was BTreeMap<String, DataValue> (crates/crpg-data/src/document.rs:334); authored order
pub tags: Vec<String>,                   // required; migration defaults []; author's own tags

// validation.rs — two new DiagnosticCode variants (beside crates/crpg-data/src/validation.rs:84 QuestNoCompletionPath):
UnknownOverridePointer,   // wire "unknown_override_pointer"
OverrideTypeMismatch,     // wire "override_type_mismatch"

// migrations — one new step module each (shape of crates/crpg-data/src/migrations/item.rs:11):
pub(crate) fn v1_to_v2(value: &mut serde_json::Value) -> Result<(), DataError>  // migrations/quest.rs
pub(crate) fn v1_to_v2(value: &mut serde_json::Value) -> Result<(), DataError>  // migrations/placements.rs

// document.rs (or validation.rs) — R4(b) helper owned by data, checked by T053/T054:
pub fn quest_moves(quest: &Quest) -> BTreeSet<(Ulid, Ulid)>  // (from_state, to_state) over owned states
```

Schema keywords (D1, T167a) — emitted on the field's schema object:
- `"x-fixed-point": true` on every `Fx16_16` payload, `[Fx16_16; 3]` array,
  fixed-point map value and composite (`crates/crpg-data/src/types.rs:171`, `crates/crpg-data/src/types.rs:238`, `crates/crpg-data/src/types.rs:241`,
  `crates/crpg-data/src/types.rs:244`, `crates/crpg-data/src/types.rs:253`, `crates/crpg-data/src/types.rs:256`; `crates/crpg-data/src/document.rs:119`, `crates/crpg-data/src/document.rs:147`; `crates/crpg-data/src/combat.rs:104`,
  `crates/crpg-data/src/combat.rs:586`, `crates/crpg-data/src/combat.rs:695`, `crates/crpg-data/src/combat.rs:801`).
- `"x-locale-key": true` on every locale-key string (`crates/crpg-data/src/document.rs:24`,
  `crates/crpg-data/src/document.rs:67`, `crates/crpg-data/src/document.rs:88`, `crates/crpg-data/src/document.rs:113`, `crates/crpg-data/src/document.rs:141`, `crates/crpg-data/src/document.rs:162`, `crates/crpg-data/src/document.rs:198`, `crates/crpg-data/src/document.rs:211`, `crates/crpg-data/src/document.rs:246`, `crates/crpg-data/src/document.rs:265`,
  `crates/crpg-data/src/document.rs:295`, `crates/crpg-data/src/document.rs:324`; `crates/crpg-data/src/combat.rs:346`, `crates/crpg-data/src/combat.rs:375`, `crates/crpg-data/src/combat.rs:651`, `crates/crpg-data/src/combat.rs:739`, `crates/crpg-data/src/combat.rs:770`;
  `crates/crpg-data/src/ui.rs:125`, `crates/crpg-data/src/ui.rs:128`, `crates/crpg-data/src/ui.rs:131`, `crates/crpg-data/src/ui.rs:134`, `crates/crpg-data/src/ui.rs:147`, `crates/crpg-data/src/ui.rs:158`, `crates/crpg-data/src/ui.rs:178`, `crates/crpg-data/src/ui.rs:181`,
  `crates/crpg-data/src/ui.rs:204`, `crates/crpg-data/src/ui.rs:220`; `crates/crpg-data/src/ir.rs:20`).
- `"x-ref-kinds": [<kind>…]` on every ULID reference with the inventoried
  target kind(s) (`crates/crpg-data/src/inventory.rs:37–53` sets, `crates/crpg-data/src/inventory.rs:676` checks); identity `id`
  fields and `RestId` (`crates/crpg-data/src/combat.rs:208`) carry no keyword.

Pointers: override diagnostics point at `/overrides/<index>/pointer`
(`UnknownOverridePointer`) and `/overrides/<index>/value`
(`OverrideTypeMismatch`); `model` failures at `/model` (`MissingAsset`,
existing code, `crates/crpg-data/src/validation.rs:1740` pattern).

## Behaviour

1. T167a emits `x-fixed-point: true` on every fixed-point schema site in the
   Interface list; a generated schema missing one fails `schema_drift`.
2. T167a emits `x-locale-key: true` on every locale-key schema site in the
   Interface list (U-D1-1, `docs/adr/0038-authoring-ux.md:641`).
3. T167a emits `x-ref-kinds` naming exactly the inventoried target kind(s)
   on every reference site; pool-template references name their owning
   ruleset scope the same way `UiPool.pool` does (`crates/crpg-data/src/ui.rs:156`).
4. T167a emits no keyword on identity `id` fields, on `RestId`
   (`crates/crpg-data/src/combat.rs:208`), or on non-reference strings; `walk`
   (`crates/crpg-data/tests/schema_drift.rs:108`) still rejects `$id` and non-`#/$defs/` refs.
5. T167b accepts `crpg.prop/1` documents: new `Prop` decodes, validates,
   introspects and round-trips; slug uniqueness and locale coverage treat it
   like creature/item.
6. T167b lets `Placement.prefab` name a creature, an item **or a prop**;
   a prefab naming any other kind is `wrong_ref_kind` at `/prefab` through
   the generic walk (`crates/crpg-data/src/validation.rs:1940`, `crates/crpg-data/src/inventory.rs:1042`).
7. T167c decodes a missing `model` as `None` on creature, item and prop and
   re-encodes it as missing (current-tag rule, `crates/crpg-data/AGENTS.md:41`); an explicit
   `null` reads as absent and is never written back (T149a precedent,
   `crates/crpg-data/AGENTS.md:464`).
8. T167c reports a `model` naming no `assets.lock` entry as `missing_asset`
   at `/model`; a `model` naming an entry validates clean.
9. T167d migrates `crpg.quest/1 → 2`: empty `condition` is dropped and the
   tag retagged; a transition with non-empty `condition` refuses with
   `UnsupportedSchema` and nothing is published (`crates/crpg-data/src/migrations/mod.rs:302`
   clone-then-publish).
10. T167d migration is idempotent: migrating a `/2` quest is a no-op success,
    and the golden's canonical bytes equal a hand-written `condition`-free
    quest at `/2`.
11. T167d keeps `walk_quest_completion` (`crates/crpg-data/src/validation.rs:2244`) green on
    condition-free quests: reachability from `entry` (`crates/crpg-data/src/validation.rs:2259`) over owned
    targets (`crates/crpg-data/src/validation.rs:2267`) to a terminal state (`crates/crpg-data/src/validation.rs:2273`), else
    `quest_no_completion_path` at `/entry` (`crates/crpg-data/src/validation.rs:2281`).
12. T167d `quest_moves()` returns exactly the owned
    `(from_state, to_state)` pairs in ascending order; a transition whose
    target is not owned by the same quest contributes nothing.
13. T167e migrates `crpg.placements/1 → 2`: each `overrides` map entry
    becomes `{pointer: "/<key>", value: <DataValue>}` in lexically sorted
    key order, `tags` defaults to `[]`, and the tag is retagged; the ten
    `campaigns/` placements (all with empty `overrides`,
    `tasks/T167-facts.md:157`) migrate to `"overrides": []` with no other
    byte change.
14. T167e refuses an override whose pointer names no field of the prefab
    kind's shape with `unknown_override_pointer` at
    `/overrides/<index>/pointer`; an unknown pointer never blocks other
    findings (collected, positioned, `crates/crpg-data/AGENTS.md:75`).
15. T167e refuses an override whose value fails the pointed-to field's
    schema (wrong JSON type, fixed-point non-integer, locale-key without a
    table entry where coverage applies) with `override_type_mismatch` at
    `/overrides/<index>/value`; at most one finding per override index.
16. T167e placement `tags` behave like creature/item `tags`: author's own
    words in authored order; a placement's effective tags are its own plus
    its prefab's (R6, `docs/adr/0038-authoring-ux.md:779`); no finding reads
    a tag's spelling.
17. T167a–T167e keep every consumer working: `crpgc schema` prints all
    stems including `prop` (W6, `docs/adr/0038-authoring-ux.md:348`); `crpgc validate` accepts the
    migrated `campaigns/`; `explain_object` lists prop/prefab edges with no
    new shape; `pointer_edit` still refuses the `schema` first token.
18. After T167d no quest document carries a condition and after T167e no
    placements document carries the untyped map (U-R4-1 first half,
    `docs/adr/0038-authoring-ux.md:665`); `migrate_document`
    (`crates/crpg-data/src/migrations/mod.rs:302`) publishes only on success.

## Errors

All errors are collected diagnostics (never fail-fast) except migration
refusals, which are `DataError` and publish nothing.

| Code (wire) | Pointer | When |
|---|---|---|
| `unknown_override_pointer` | `/overrides/<index>/pointer` | pointer names no field of the prefab kind's shape (B14) |
| `override_type_mismatch` | `/overrides/<index>/value` | value fails the pointed-to field's schema (B15) |
| `missing_asset` (existing) | `/model` | model key absent from `assets.lock` (B8; `crates/crpg-data/src/validation.rs:1740`/`crates/crpg-data/src/validation.rs:1922` pattern) |
| `wrong_ref_kind` (existing) | `/prefab` | prefab names a non-placeable kind (B6; `crates/crpg-data/src/validation.rs:1940` walk) |
| `quest_no_completion_path` (existing) | `/entry` | no reachable terminal state after D5 (B11; `crates/crpg-data/src/validation.rs:2281`) |
| `UnsupportedSchema` (`DataError`) | — | `crpg.quest/1` with non-empty `condition` (B9); any below-current chain gap (`crates/crpg-data/src/migrations/mod.rs:188`, `crates/crpg-data/src/migrations/mod.rs:224`) |
| `Malformed` (`DataError`) | `/tags`, `/overrides` | wrong JSON type at read time (existing typed-decode path, `crates/crpg-data/src/document.rs:481`) |

## Tests

Notation: `u(n)` is the ULID parsed from 25 `0`s plus digit `n` (T052
convention, `tasks/T052.md:18`). Each case names its control and its tripwire.

- T-a1 `keywords_present_on_fixed_locale_ref`: control — generate all
  schemas; assert `creature.stats` items carry `"x-fixed-point": true`,
  `creature.name` carries `"x-locale-key": true`, and `placement.prefab`
  carries `"x-ref-kinds": ["creature", "item", "prop"]`. Fails if any of the
  three keywords is missing.
- T-a2 `no_keyword_on_identity_or_opaque`: control — assert no `id` field
  schema, no `RestId`, and no `DialogueBody` `conditions` entry carries any
  `x-` keyword. Fails if annotation leaks onto non-annotated sites (B4).
- T-a3 `annotated_pointer_set_pinned`: control — exact expected map of
  142 field-inventory rows (`tasks/T167-facts.md:58–142`) to keywords is
  asserted against the generated schemas; adding a field without extending
  the map fails the test (this is the "new un-annotated field fails" guard,
  U-D1-1).
- T-b1 `prop_round_trip`: control — a `Prop` with two stats, one tag and no
  model writes and re-reads byte-identical at `crpg.prop/1`. Fails if any
  field is dropped or reordered (B5).
- T-b2 `prefab_accepts_prop`: control — a placement whose prefab is the
  T-b1 prop validates to zero diagnostics. Fails if prop is rejected (B6).
- T-b3 `prefab_rejects_faction`: control — the same placement with prefab
  retargeted at a faction validates to exactly one `wrong_ref_kind` at
  `/prefab`. Fails if the kind set is not enforced (B6).
- T-c1 `model_absent_is_none`: control — creature/item/prop without `model`
  decode to `None` and re-encode without the member. Fails if absence
  appears as `null` (B7).
- T-c2 `model_missing_asset`: control — `model: "assets/models/ghost.glb"`
  with no lock entry validates to exactly one `missing_asset` at `/model`;
  adding the entry yields zero diagnostics (B8).
- T-d1 `quest_migration_drops_empty_condition`: control — a `/1` quest with
  two states and `"condition": ""` migrates to canonical bytes identical to
  the same quest authored at `/2`. Fails on any other byte change (B9–B10).
- T-d2 `quest_migration_refuses_nonempty_condition`: control — a `/1`
  quest with `"condition": "has_key"` refuses `migrate_document` with
  `UnsupportedSchema` and the input value is unchanged. Fails if it
  migrates or mutates (B9).
- T-d3 `quest_moves_table`: control — Started `u(5)` → Completed `u(6)`
  yields exactly `{(u(5), u(6))}`; a transition targeting a foreign quest's
  state contributes nothing. Fails on any extra or missing pair (B12).
- T-d4 `quest_completion_survives_d5`: control — the T-d1 golden validates
  `quest_no_completion_path`-free; deleting the terminal flag yields exactly
  one such diagnostic at `/entry` (B11).
- T-e1 `placements_migration_empties`: control — each of the four
  `campaigns/` `placements.json` files (10 placements, all `"overrides":
  {}`) migrates to `"overrides": []` plus `"tags": []` with no other byte
  change. Fails on any further diff (B13).
- T-e2 `override_round_trip`: control — overrides
  `[{pointer: "/stats/might", value: {type: "fixed", value: 393216}},
  {pointer: "/tags", value: {type: "list", value: []}}]` re-read
  byte-identical. Fails if order or encoding shifts (B13; `393216` = 6 in
  `Fx16_16`, the hero's might,
  `campaigns/fixtures/combat_basic/creatures/hero.json`).
- T-e3 `unknown_pointer`: control — pointer `"/stats/flying"` on a creature
  prefab yields exactly one `unknown_override_pointer` at
  `/overrides/0/pointer` and validation still reports a second file's
  findings (B14).
- T-e4 `override_wrong_type`: control — `{pointer: "/stats/might", value:
  {type: "text", value: "strong"}}` yields exactly one
  `override_type_mismatch` at `/overrides/0/value` (B15).
- T-e5 `placement_tags_effective`: control — placement tags `["wolfpack"]`
  on a prefab with `["forest"]` report effective `["forest", "wolfpack"]`
  (sorted, deduplicated) in `explain_object` edges. Fails if the prefab's
  tags are lost (B16).
- T-x1 `consumers_keep_working`: control — `crpgc schema prop` prints the
  new stem; `crpgc validate` on the migrated demo campaigns exits 0 with no
  `malformed`; `explain_object` on a placement shows the prop edge. Fails
  if any consumer errors (B17).

## What must not change

- Existing goldens, schemas, fixtures and suites keep passing; only the
  listed parts re-baseline their listed files: T167a re-baselines all 23
  `schemas/*.schema.json` (keyword-only diffs); T167b adds
  `schemas/prop.schema.json` and re-baselines the two placement schemas;
  T167c re-baselines the creature/item/prop schemas; T167d the quest schema
  plus one new `tests/fixtures/migrations.json` row and golden; T167e the
  placement schemas plus one new manifest row and golden.
- `crpg.item/2` and its tag-only edge (`crates/crpg-data/src/migrations/mod.rs:89`), and the
  `migration_v1` fixture root (`crates/crpg-data/tests/fixtures/migrations.json:1`,
  `crates/crpg-data/tests/migration_coverage.rs:72`) stay byte-identical; new edges share that root
  (T017a precedent, `crates/crpg-data/AGENTS.md:251`).
- The `Document` envelope stays a closed serde tag per family
  (`crates/crpg-data/src/document.rs:402`); no part adds a second object per document or a
  caller-registered edge (`crates/crpg-data/AGENTS.md:31–33`).
- No filesystem access in the library and no baseline rewrite by any build
  or test (`crates/crpg-data/AGENTS.md:67`); drift still compares exact bytes
  (`crates/crpg-data/tests/schema_drift.rs:52–53`).
- `Trigger`, `NodeBody`, `Port`, `DialogueBody` keep hand-written
  `Deserialize` impls with exact key sets (`crates/crpg-data/AGENTS.md:69`); T167 adds no
  variant and changes no key set.
- Dialogue `conditions` (`crates/crpg-data/src/document.rs:200`, `crates/crpg-data/src/document.rs:213`) are untouched: opaque
  strings today, typed calls are T054's (E3, `docs/adr/0038-authoring-ux.md:398`).
- The 15-diagnostic `broken_references` snapshot and gate-8's three-root
  `expected.json` (`crates/crpg-data/AGENTS.md:95–105`) gain no new findings from existing
  fixtures: no checked-in fixture carries a condition (`tasks/T167-facts.md:174` fact), a
  non-empty override map (`tasks/T167-facts.md:157` fact) or a prop prefab.

## Dependency edges

No new dependency. `crpg-data` keeps its single internal edge to
`crpg-core` and no dev-dependencies (`tools/lint/deps.py:48`); the five
parts add no crate, no external package and no I/O-owning import
(`IO_FREE_CRATES`, `tools/lint/deps.py:81`). `crpg-data` stays outside the
determinism lint's crate list (`tools/lint/determinism.py:67`), so the
`both` rules (notably `no-float`, still needed for raw-`i32` fixed-point
wires) are unchanged.

## Out of scope

Terrain (D4, `docs/adr/0038-authoring-ux.md:464`): T063's storage decision,
including the one-stroke undo caps. The event interpreter and quest engine
(T053/T054): trigger subjects (Reading 7), authored-move refusal at run time
(R4, `docs/adr/0038-authoring-ux.md:729–733`), typed dialogue conditions (E3, `docs/adr/0038-authoring-ux.md:398`). The quest tab,
placements panel, hooks-in-context and sidecars (`apps/editor`, R2/R3/R7/R8).
The editor UI and any other crate: every part here is `crpg-data` unless the
architect's final contract shows a part cannot be. Portrait references (with
T057). Objectives and counters (R4(h), `docs/adr/0038-authoring-ux.md:756`). No re-baseline beyond each
part's own goldens line.

## Open questions (each with a recommendation)

1. Is T167a S-set, given it changes no version or migration? Recommend yes:
   it rewrites all 23 schema baselines at once, so it serializes against
   every other schema-changing part; the architect confirms.
2. Should placement `tags` be required (`Vec<String>`, riding the `1→2`
   bump) or optional-missing at the current tag? Recommend required: it
   matches the creature/item shape (`crates/crpg-data/src/document.rs:121`, `crates/crpg-data/src/document.rs:149`) and the bump
   exists anyway for overrides.
3. Does `x-ref-kinds` need the pool-template scope form, or is naming the
   owning ruleset's pool vocabulary in prose enough? Recommend the same
   keyword with a `"ruleset-pool"` marker value; the architect picks the
   spelling.
4. Where does the R4(b) authored-move diagnostic live — T053's own
   diagnostic type or a new `crpg-data` code? Recommend T053's: data owns
   only the `quest_moves()` table (Reading 8).
5. Should the T-e1 migration also fill `tags` from a prefab's tags, or
   always `[]`? Recommend always `[]`: effective tags already union the
   prefab's (B16), so copying would double-report.

## Agent log

- 2026-12-01 (UTC) · opencode-go/muse-spark-1.3-contributor + T167 draft b · Skeleton with every section heading so the draft can be filled one section per edit.
- 2026-12-01 (UTC) · opencode-go/muse-spark-1.3-contributor + T167 draft b · Filled all sections: five ordered parts (T167a–e, S-set marked), D1 `x-` keywords, D2 prop kind, D3 optional model key, D5/D6 migrations with refusal and idempotence, D7 tags with the trigger subject assigned to T053, and the R4(b) check as T053's over data's `quest_moves()` helper.
- 2026-12-01 (UTC) · opencode-go/muse-spark-1.3-contributor + T167 draft b · Expanded every bare `:line` shorthand to a full `path:line` citation and re-verified each target exists, so the acceptance citation check passes.
