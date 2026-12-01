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
