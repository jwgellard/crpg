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

Design decisions this contract makes. Each needs approval with the contract.

1. **Six serial parts, one per D item, all `crpg-data`, all S-set.** Every D
   item touches generated schema bytes and d/e touch migration fixtures, and
   `docs/IMPLEMENTATION_PLAN.md:98` marks schema versions and migrations in
   `crpg-data` as the serialized S-set. One part per D item keeps each goldens
   line to the schemas that part actually changes. Order a→f is dependency
   order (Task/Parts). *Rejected:* one large part — its `What must not change`
   would name all 23 schemas at once and hide which part a review must
   re-baseline; two parts (D1+D2+D3, D5+D6+D7) — D6's override validation
   reads D1's annotations and D2's prop, so D1 must land before D6 anyway.

2. **D1's keywords are three custom `x-` JSON Schema keywords.** Draft 2020-12
   allows `x-` extension keywords and the emitted key set today is entirely
   standard (`crates/crpg-data/tests/schema_drift.rs:155` asserts one closed
   shape but no `$id`); the fact sheet's keyword inventory found none. The
   three are: `x-fixed-point: true` (an integer field/array/map-value that is
   raw `Fx16_16`; C6 parses it with `Fx16_16::from_str`, positions in metres,
   `docs/adr/0038-authoring-ux.md:280`), `x-locale-key: true` (a string edited
   in the current locale, V2's "Text", `:162`), and `x-reference: {"kinds":
   ["creature","item",…]}` (a ULID string naming specific `ObjectKind`s, read
   by C4's `<kind>:<slug>`/`@name`/ULID resolution and `wrong_ref_kind`,
   `:259`). Kind spellings are `diagnostic_kind_name`'s snake_case words
   (`crates/crpg-data/src/inventory.rs:56`). *Rejected:* `format` values —
   `format` is an annotation with no acceptance constraint and is already
   overloaded by `integer_bounds`; a `$defs`-based per-kind reference type per
   field — changes `$defs` names and breaks `roots_are_single_tagged_closed…`;
   hand-written forms (I4 forbids them for schema-describable fields).
   **U-D1-1 walks the Rust shapes through the generated schema bytes**
   (`generated_schemas`, which are schemars' reflection of the structs) and
   asserts a *closed, exhaustive* classification: every leaf property in all 23
   schemas falls into exactly one of {fixed-point, locale-key, reference(kinds),
   plain} and the whole table equals a checked-in expectation. A new field of
   any type changes the table and fails the equality until the author annotates
   it and records it; an un-annotated fixed-point/locale/reference field fails
   because its property is classified "plain" in the recorded table but the
   expectation marks it one of the three. The reference half is *derived* from
   the production inventory (no second reference list, `crates/crpg-data/AGENTS.md:85`);
   fixed-point and locale are closed hand-authored lists. See Behaviour D-1 and
   Tests A1.

3. **Version bumps: exactly two, one edge each, on the existing machinery.** D5
   bumps `crpg.quest/1 → /2` and D6 `crpg.placements/1 → /2`; every other
   change (D1 marks, D3 `model`, D7 `tags`, D2's new `crpg.prop/1`) joins at the
   current tag with no edge — D32c's additive rule (`crates/crpg-data/AGENTS.md:41`):
   each new field is optional-missing (`model`, `tags`) or a brand-new family
   (`prop`), so every existing document decodes and re-encodes byte-for-byte.
   Each bump edits the registry row and edge list
   (`crates/crpg-data/src/migrations/mod.rs:77`), a private step module (as
   `crates/crpg-data/src/migrations/item.rs:11`), the `Document` tag
   (`crates/crpg-data/src/document.rs:423`), a `migrations.json` manifest row +
   golden + `migration_steps/<type>/1-to-2.json` immediate oracle
   (`crates/crpg-data/AGENTS.md:99`), the generated schema, and the trap list.
   *Rejected:* bumping creature/item/prop for D3/D7 — D32c says absence must
   equal today's behaviour, which `model: None`/`tags: []` satisfy; bumping
   placements for D7 separately from D6 — D7 rides e's `/2`.

4. **Typed overrides are `BTreeMap<String, OverrideValue>` on `Placement.overrides`.** A
   new public `OverrideValue` (Reading in Interface) is the plain, untagged,
   integer-only, `Eq` sibling of `DataValue`; its key is an object-relative
   RFC 6901 pointer (`/stats/might`, R5/C7's pointer,
   `docs/adr/0038-authoring-ux.md:761`). A map keeps one override per field and
   canonical JSON sorts it. Validation is a new `walk_placement_overrides` that
   resolves each pointer against the prefab kind's typed shape and emits
   `unknown_override_field` (pointer names no field of creature/item/prop) and
   `override_type_mismatch` (value shape ≠ field's schema), and for
   reference-typed values reuses `dangling_reference`/`wrong_reference_kind`.
   *Rejected:* `Vec<{pointer,value}>` — allows two overrides of one field with
   no benefit and breaks canonical-key sorting; keeping `DataValue` — its
   `type`/`value` envelope is exactly the "untyped" shape R5 removes and it
   cannot be checked "against that field's schema"; `serde_json::Value` — kills
   `Placement`'s `Eq` derive. The ten placements in `campaigns/` all carry empty
   `overrides` (`tasks/T167-facts.md`), so the `/1 → /2` migration's real input
   is `{}` and its non-empty arm (key `k` → pointer `/k`, `DataValue` unwrapped
   to plain value) is pinned only by a synthetic oracle — flag as Open question.

5. **D6 is the one cross-crate consequence, and it is test-only.** No production
   reader of `Placement.overrides` exists in `crpg-sim`, `crpg-script`,
   `crpg-cli`, `crpg-edit` or `crpg-godot`; only `crpg-edit` and `crpg-sim`
   tests *set* non-empty overrides as `DataValue`
   (`crates/crpg-edit/tests/{commands,command_sequences,mvp_authoring,save}.rs`,
   `crates/crpg-sim/tests/combat.rs:432`). T167e therefore edits those typed
   setters to the new `OverrideValue`, and every `"overrides": {}` fixture string
   (including `crates/crpg-net/tests/support/fixture.rs:180`) stays byte-identical
   because an empty map serializes as `{}` under either type. *Rejected:*
   declaring the typed setters out of scope and letting the workspace break
   (the root rule "finish only when the stated command passes" forbids landing a
   broken workspace); a same-task `crpg-edit` part (one task = one crate).

6. **R4(b)'s check splits: the data invariant here, the action-resolution in
   T054.** After D5 a quest's allowed moves are exactly its transitions
   (`docs/adr/0038-authoring-ux.md:726`), and `walk_quest_completion`
   (`crates/crpg-data/src/validation.rs:2244`) keeps working on `transition.target`
   alone. But "an authored action whose source and target states are fixed and
   whose move is not allowed" (`:729`) requires resolving an `ActionCall` to a
   "set quest <q> to <state>" action and statically fixing its source state,
   and `crpg-data` has no quest-move action vocabulary today (no production
   reader of `QuestTransition.condition`; `ActionCall.action_id` is a symbolic
   string). T167d therefore *declares* the `quest_move_not_allowed` diagnostic
   (code, `as_str`, message, pointer at the action) and pins the data-side
   reachability, and T054 *emits* it when it defines the action. This mirrors
   the T142a-declares/T142b-emits split. *Rejected:* emitting it in T167d — it
   would have to invent the action id and a source-state static analysis that
   T053/T054 own.

7. **D7's trigger-subject half is T053's, not this contract's.** R6 gives the
   three subject shapes (placement / any-of-kind / tag) and says the IR's
   triggers "gain the subject" while E2(b) still decides only *where* it is
   stored (`docs/adr/0038-authoring-ux.md:773`, `:387`). T053 is the parallel
   event-interpreter contract that owns `Trigger`'s runtime semantics
   (`tasks/T101.md` row 7, "unblocks T053"); `Trigger::Death` has no subject
   today (`crates/crpg-data/src/ir.rs:64`). T167f delivers the *data* the
   subject needs — `tags` on creature/item/prop/placement — so T053 can add the
   subject variant against real fields. *Rejected:* adding the `Trigger` subject
   here — it would pin a `crpg-data` wire shape for an interpreter semantics
   that is not yet contracted, and R6/E2(b) explicitly leave the storage site
   open.

## Interface

## Behaviour

## Errors

## Tests

## What must not change

## Dependency edges

## Out of scope

## Open questions

## Agent log
