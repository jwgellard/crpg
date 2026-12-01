# T167 — M6 authoring data prerequisites (`crpg-data`; D1–D3, D5–D7)

**Status: draft (blind draft a). Nothing here is approved; a Claude architect
writes the final contract and the user approves it.**
Written by the Go DeepSeek V4 Pro architect from the accepted ADR-0038
(`docs/adr/0038-authoring-ux.md` D1–D3, D5–D7, R4–R6, C4, C6, I4, V2, U-D1-1,
U-R4-1), `tasks/DECISIONS-D83.md` (D83d, D83f, D83g), `tasks/T101.md` Q1
(props are their own kind, accepted) and the merged `crates/crpg-data`. Every
fact was re-checked on `task/T167-draft-a-d1`; where a fact is uncertain it is
an Open question. Nothing written here is approved.

## Task

Give the M6 editor the `crpg-data` changes ADR-0038's data prerequisites
demand before any editor task: D1 authoring annotations in the generated
schemas (which integer fields are fixed-point, which string fields are locale
keys, which ULID fields reference which kinds), D2 a placeable `prop` kind, D3
an optional model asset reference on creature, item and prop, D5
`QuestTransition` losing `condition` with a migration, D6 typed per-placement
overrides (an object-relative pointer plus a value checked against that
field's schema) replacing the untyped `BTreeMap<String, DataValue>`, with a
migration, and D7 tags on creatures, items, props and placements. D4 terrain
is T063's, not this contract's. The schema bytes and migration fixtures are
S-set (`docs/IMPLEMENTATION_PLAN.md:98`), so every part is S-set and each part
re-baselines its own `schemas/*.schema.json` and, where it bumps a version, the
`crates/crpg-data/tests/fixtures/migrations.json` manifest and golden.

Six serial parts, one per D item, all in `crates/crpg-data`, on one branch
landing in one PR (as T056a/b did): **T167a** D1 annotations; **T167b** D2
prop kind; **T167c** D3 appearance; **T167d** D5 quest moves without
conditions; **T167e** D6 typed overrides; **T167f** D7 tags (the trigger-subject
half is recommended to T053 — Reading 7). Today `generated_schemas` returns
exactly 23 schemas (`crates/crpg-data/src/schema.rs:94`), the migration
registry has 21 families (`crates/crpg-data/src/migrations/mod.rs:77`),
`ObjectKind` has 18 variants (`crates/crpg-data/src/loader.rs:10`), a
placement's `prefab` may be only a creature or item
(`crates/crpg-data/src/inventory.rs:42`), `Placement.overrides` is the untyped
map (`crates/crpg-data/src/document.rs:334`) and `QuestTransition.condition` is
an opaque string (`crates/crpg-data/src/document.rs:279`).

## Parts

Order: **serial**, a → b → c → d → e → f, on one branch landing in one PR.
Each part is `crpg-data` only, S-set (schema bytes and, for d/e, migration
fixtures change). The serial order is dependency order: D1's annotations are
what D6's typed-override validation reads (Reading 4) and what U-D1-1's walk
pins; D2's `prop` kind is a target of D3's `model`, D6's overrides and D7's
tags; D3 rides on D2's prop; D5 and D6 are the two version bumps and are
independent of one another, ordered d before e only because d is smaller and
unblocks U-R4-1 first.

| Part | Crate | Scope | S-set | Re-baselines |
|---|---|---|---|---|
| T167a | `crpg-data` | D1 annotations + U-D1-1 walk | yes | the 23 `schemas/*.schema.json` (keyword-only additions) |
| T167b | `crpg-data` | D2 `Prop` kind, `crpg.prop/1`, `ObjectKind::Prop`, layout | yes | `schemas/prop.schema.json` (new) |
| T167c | `crpg-data` | D3 `model` on creature/item/prop (optional-missing, no bump) | yes | `schemas/{creature,item,prop}.schema.json` |
| T167d | `crpg-data` | D5 drop `QuestTransition.condition`; `crpg.quest/1 → /2`; R4(b) code | yes | `schemas/quest.schema.json`, `migrations.json` + golden, `migration_steps/crpg.quest/1-to-2.json` |
| T167e | `crpg-data` | D6 typed overrides; `crpg.placements/1 → /2`; override validation | yes | `schemas/{placements,placement}.schema.json`, `migrations.json` + golden, `migration_steps/crpg.placements/1-to-2.json` |
| T167f | `crpg-data` | D7 `tags` on prop and placement (trigger subject → T053) | yes | `schemas/{prop,placements,placement}.schema.json` |

### T167a owns
- `crates/crpg-data/src/schema.rs` (new `x-fixed-point`/`x-locale-key`/
  `x-reference` emission helpers and the per-field `#[schemars(schema_with =
  ...)]` marks; `integer_bounds` unchanged)
- `crates/crpg-data/src/{document,combat,types,ui}.rs` (the per-field schema
  marks only; no wire change)
- `crates/crpg-data/tests/schema_annotations.rs` (new, the U-D1-1 walk)
- goldens: re-baselines the 23 `schemas/*.schema.json` (keyword additions only;
  no `$defs` name, type or bound changes)

### T167b owns
- `crates/crpg-data/src/document.rs` (`Prop`, `Document::Prop` at
  `crpg.prop/1`), `crates/crpg-data/src/loader.rs` (`ObjectKind::Prop`),
  `crates/crpg-data/src/inventory.rs` (`ALL_KINDS` 18→19, `ALLOWED_CREATURE_ITEM`
  → `ALLOWED_CREATURE_ITEM_PROP`, prop occurrence, `diagnostic_kind_name`),
  `crates/crpg-data/src/schema.rs` (`document_schema!(Prop, "crpg.prop/1",
  "prop.schema.json")`), `crates/crpg-data/src/migrations/mod.rs` (registry
  21 → 22, `"crpg.prop" => 1, edges: &[]`)
- `crates/crpg-data/tests/support/migration_gate.rs` (one prop representative)
- goldens: `schemas/prop.schema.json` new; the 23 existing schemas unchanged
  (prop is its own root, so no existing `$defs` grow)

### T167c owns
- `crates/crpg-data/src/document.rs` (`Creature.model`, `Item.model`,
  `Prop.model`, optional-missing), `crates/crpg-data/src/validation.rs`
  (`missing_asset` emission for the three `model` fields, reusing the
  `Area.ambience`/UI-icon pattern at `crates/crpg-data/src/validation.rs:1922`)
- goldens: `schemas/{creature,item,prop}.schema.json` (add an optional
  `model` string; no version bump, D32c)

### T167d owns
- `crates/crpg-data/src/document.rs` (`QuestTransition` loses `condition`;
  `Document::Quest` retag to `crpg.quest/2`),
  `crates/crpg-data/src/migrations/mod.rs` (quest row `1 → 2`, private step),
  `crates/crpg-data/src/migrations/quest.rs` (new, `v1_to_v2`),
  `crates/crpg-data/src/validation.rs` (declare `quest_move_not_allowed`)
- goldens: `schemas/quest.schema.json`; `migrations.json` manifest row +
  `migration_v1/expected.json` golden key + `migration_steps/crpg.quest/1-to-2.json`

### T167e owns
- `crates/crpg-data/src/types.rs` (`OverrideValue`),
  `crates/crpg-data/src/document.rs` (`Placement.overrides` type),
  `crates/crpg-data/src/migrations/mod.rs` (placements row `1 → 2`),
  `crates/crpg-data/src/migrations/placements.rs` (new, `v1_to_v2`),
  `crates/crpg-data/src/inventory.rs` (override occurrences become a
  kind-resolved `RefPolicy`, Reading 6), `crates/crpg-data/src/validation.rs`
  (`walk_placement_overrides`, `unknown_override_field`, `override_type_mismatch`)
- downstream typed setters (Reading 5, the one cross-crate consequence):
  `crates/crpg-edit/tests/{commands,command_sequences,mvp_authoring,save}.rs`,
  `crates/crpg-sim/tests/combat.rs` (their non-empty `overrides` become
  `OverrideValue`; empty `{}` fixtures are unchanged)
- goldens: `schemas/{placements,placement}.schema.json`; `migrations.json` +
  `migration_v1/expected.json` + `migration_steps/crpg.placements/1-to-2.json`

### T167f owns
- `crates/crpg-data/src/document.rs` (`Prop.tags`, `Placement.tags`, both
  `#[serde(default)]` optional-missing)
- goldens: `schemas/{prop,placements,placement}.schema.json` (add `tags` to two
  shapes; no version bump — prop is at `/1`, placements already `/2` from e)

## Readings

## Interface

## Behaviour

## Errors

## Tests

## What must not change

## Dependency edges

## Out of scope

## Open questions

## Agent log
