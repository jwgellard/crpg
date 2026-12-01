# T167 facts — M6 authoring data prerequisites (`crpg-data`)

Fact sheet only: no recommendations, no proposed types, no opinions. Every
citation was opened and its line checked.

## Requirements

- `D1` (`docs/adr/0038-authoring-ux.md:454`) — Requires authoring annotations in the generated schemas: which integer fields are fixed-point, which string fields are locale keys, and which ULID fields reference which kinds; forms (I4), author units (C6), reference resolution (C4) and `wrong_ref_kind` read them, and keyword names are the contract's.
- `D2` (`docs/adr/0038-authoring-ux.md:459`) — Requires a placeable scenery kind `prop` (Q1, recommended) or items as props; either way placements may reference it.
- `D3` (`docs/adr/0038-authoring-ux.md:462`) — Requires an optional model asset reference on creature, item and prop, and the portrait reference when T057 needs it.
- `D5` (`docs/adr/0038-authoring-ux.md:470`) — Requires `QuestTransition` to lose `condition`, with a migration.
- `D6` (`docs/adr/0038-authoring-ux.md:473`) — Requires typed placement overrides replacing the untyped map, with a migration.
- `D7` (`docs/adr/0038-authoring-ux.md:476`) — Requires tags on creatures, items, props and placements and a subject on the IR's triggers; the IR half may be T053's.
- `R4(a)` (`docs/adr/0038-authoring-ux.md:726`) — A quest is named states plus allowed moves, a move carries no condition, and `QuestTransition.condition` (`crates/crpg-data/src/document.rs:279`) is removed by D5.
- `R4(b)` (`docs/adr/0038-authoring-ux.md:729`) — Only actions change a quest's state (an event page's action or a dialogue node's `on_enter`/`on_select`), and an authored action whose source and target states are fixed and whose move is not allowed is a validation problem.
- `R4(d)` (`docs/adr/0038-authoring-ux.md:738`) — A trigger "quest <q> enters <state>" exists as the IR's `QuestStateChange`, with its subject per R6.
- `R5` (`docs/adr/0038-authoring-ux.md:759`) — A placement may override any field of its creature, item or prop; each override is an object-relative pointer plus a value checked against that field's schema, an unknown pointer or wrongly typed value is a diagnostic, and typed overrides replace the untyped `Placement.overrides` (`crates/crpg-data/src/document.rs:335`).
- `R6` (`docs/adr/0038-authoring-ux.md:773`) — A trigger's subject is a placement, a creature/item/prop, or a tag; tags are author-defined words on creatures, items, props and placements, a placement carries its own tags plus its prefab's, and `Trigger::Death` carries no subject today (`crates/crpg-data/src/ir.rs:64`).
- `C4` (`docs/adr/0038-authoring-ux.md:259`) — A reference in an operation or reference-typed value may be `@name`, `<kind>:<slug>` (exactly one match or `unknown_ref`/`ambiguous_ref`), or a 26-character ULID; stored data always holds the ULID.
- `C6` (`docs/adr/0038-authoring-ux.md:280`) — A value written to a D1-marked fixed-point field is a decimal number in the author's unit parsed with `Fx16_16::from_str` (exact, never through a float); positions are metres (ADR-0036 U1).
- `I4` (`docs/adr/0038-authoring-ux.md:190`) — Properties are generated from the schema using the D1 annotations: a reference field is a picker filtered by kind, a text field edits the string in the current locale, and a fixed-point field is a decimal box; no hand-written form exists for a field a schema can describe.
- `V2` (`docs/adr/0038-authoring-ux.md:155`) — The data-to-author term table: placement, locale key + `locale/en.json` string, `Fx16_16` value as a decimal number, `assets.lock` entry, and `prefab` never shown.
- `U-D1-1` (`docs/adr/0038-authoring-ux.md:641`) — Every fixed-point, locale-key and reference field in the 23 schemas is annotated, and a test walks the Rust shapes.
- `U-R4-1` (`docs/adr/0038-authoring-ux.md:665`) — No quest document carries a condition after D5's migration, and an authored move that is not allowed is a problem.
- `Q1` (`tasks/T101.md:76`) — Asks whether props are their own kind; recommendation (a) is a new "Prop" kind with its own explorer list, "one more schema kind"; accepted as recommended (`tasks/T101.md:3`).
- `D83d` (`tasks/DECISIONS-D83.md:27`) — The user's answer: events drive quests, so quest moves lose their conditions, quest styles are templates, and the engine knows only states and moves.
- `D83f` (`tasks/DECISIONS-D83.md:35`) — Per-placement overrides are typed, any field, with "differs from" and Revert in the panel.
- `D83g` (`tasks/DECISIONS-D83.md:37`) — Hook subjects put all three in M6: a placement, any of a kind, or a tag.
- `Spec §11.4 Properties` (`docs/CRPG_ENGINE_SPEC.md:1039`) — The right PROPERTIES region is "generated from schema; never hand-written".
- `Spec §11.4 commitment 3` (`docs/CRPG_ENGINE_SPEC.md:1059`) — "Property forms are generated from schemas. Adding a field to a creature adds it to the editor with zero UI work."
- `Spec §11.4 quest editor` (`docs/CRPG_ENGINE_SPEC.md:1068`) — The quest editor shows states and transitions, each transition showing what triggers it and what it updates, with a reachability analysis from the start state.

## Schema generation today

- `generated_schemas` (`crates/crpg-data/src/schema.rs:94`) — Returns a `BTreeMap<String, Vec<u8>>` of exactly 23 filename-to-canonical-byte schemas with no filesystem I/O.
- `document_schema!` (`crates/crpg-data/src/schema.rs:96`) — Declares one local single-variant `Envelope` enum per document root, internally tagged `"schema"` with `deny_unknown_fields`, then stores `root::<Envelope>(...)`.
- `root` (`crates/crpg-data/src/schema.rs:81`) — Builds each root with `SchemaSettings::draft2020_12()`, inserts `title`, applies `integer_bounds`, and renders through `canonical_json`.
- `integer_bounds` (`crates/crpg-data/src/schema.rs:64`) — Rewrites schemars integer `format` annotations into exact `minimum`/`maximum` bounds recursively.
- Embedded roots (`crates/crpg-data/src/schema.rs:144`) — `placement.schema.json` and `action-signature.schema.json` are generated from `Placement` and `ActionSignature` directly, not through `document_schema!`.
- Generated files — 23 files named after `document_schema!`'s filename argument live in `schemas/`, for example `schemas/quest.schema.json:1`.
- `generate_schemas` (`crates/crpg-data/examples/generate_schemas.rs:15`) — The explicit authoring example iterates `generated_schemas()` and writes each file into an existing directory; ordinary builds never invoke it.
- `schema_drift_exact_filename_set_and_bytes` (`crates/crpg-data/tests/schema_drift.rs:52`) — Compares the entire generated filename set and exact bytes against the `schemas/` directory (`crates/crpg-data/tests/schema_drift.rs:53`), failing on missing, extra, changed or CRLF bytes.
- `roots_are_single_tagged_closed_shapes_and_self_contained` (`crates/crpg-data/tests/schema_drift.rs:155`) — Asserts draft 2020-12 `$schema`, one `oneOf` variant per document root, `additionalProperties: false`, and no `$id`.
- `UlidText` (`crates/crpg-data/src/schema.rs:20`) — String adapter with the ULID pattern and description, used through `#[schemars(with = "crate::schema::UlidText")]`.
- `PackageText` (`crates/crpg-data/src/schema.rs:21`), `PathText` (`crates/crpg-data/src/schema.rs:26`), `DigestText` (`crates/crpg-data/src/schema.rs:31`) — String adapters carrying the package-coordinate, logical-path and BLAKE3-hex patterns.
- `VersionText` (`crates/crpg-data/src/schema.rs:48`), `RequirementText` (`crates/crpg-data/src/schema.rs:52`) — Semver string adapters with descriptions and no pattern.
- `nullable_text` (`crates/crpg-data/src/schema.rs:56`) — `schema_with` helper rendering `Option<String>` so a required field keeps `null`; used at `crates/crpg-data/src/document.rs:99` and `crates/crpg-data/src/combat.rs:332`.
- `nullable_ulid` (`crates/crpg-data/src/schema.rs:60`) — `schema_with` helper rendering `Option<UlidText>`; used at `crates/crpg-data/src/document.rs:124` and `crates/crpg-data/src/document.rs:205`.
- `preview_max_cost_schema` (`crates/crpg-data/src/combat.rs:528`) — `schema_with` helper stating `1..=MAX_PREVIEW_COST` for `Ruleset.preview.max_cost` (`crates/crpg-data/src/combat.rs:546`).
- Inline surrogates — `Fx16_16` fields emit `i32` (`crates/crpg-data/src/types.rs:171`, `crates/crpg-data/src/combat.rs:104`, `crates/crpg-data/src/combat.rs:586`, `crates/crpg-data/src/combat.rs:694`), `[Fx16_16; 3]` emits `[i32; 3]` (`crates/crpg-data/src/types.rs:237` and siblings at `crates/crpg-data/src/types.rs:240`, `crates/crpg-data/src/types.rs:243`, `crates/crpg-data/src/types.rs:252`, `crates/crpg-data/src/types.rs:255`), and optional ULIDs emit `Option<UlidText>` (`crates/crpg-data/src/combat.rs:672`).
- Non-standard keyword — none found: across all 23 files the emitted key set is `$defs`, `$ref`, `$schema`, `additionalProperties`, `anyOf`, `const`, `default`, `description`, `enum`, `format`, `items`, `maxItems`, `maximum`, `minItems`, `minimum`, `oneOf`, `pattern`, `patternProperties`, `properties`, `required`, `title` and `type`, all standard draft 2020-12 keywords; the `format` values `int16`, `int32`, `int64`, `uint8`, `uint32` and `uint64` are not draft-2020-12 format names.
- `walk` (`crates/crpg-data/tests/schema_drift.rs:108`) — Rejects `$id` and any `$ref` not rooted at `#/$defs/`; the self-containment assertion is at `crates/crpg-data/tests/schema_drift.rs:168`.

## Field inventory

Rows list only fields that are fixed-point, locale keys or ULID references. Identity `id` fields are not references and are not listed. Reference targets are the checks in `crates/crpg-data/src/inventory.rs:676`; the `ALLOWED_*` kind sets are at `crates/crpg-data/src/inventory.rs:37` through `crates/crpg-data/src/inventory.rs:53`.

| Type | Field | Category | Target kind(s) | path:line |
|---|---|---|---|---|
| `Campaign` | `name` | locale key | — | `crates/crpg-data/src/document.rs:24` |
| `EntryPoint` | `world` | ULID reference | `World` | `crates/crpg-data/src/document.rs:48` |
| `EntryPoint` | `area` | ULID reference | `Area` | `crates/crpg-data/src/document.rs:51` |
| `EntryPoint` | `spawn` | ULID reference | `Placement` | `crates/crpg-data/src/document.rs:54` |
| `World` | `name` | locale key | — | `crates/crpg-data/src/document.rs:67` |
| `World` | `areas` | ULID reference (list) | `Area` | `crates/crpg-data/src/document.rs:73` |
| `Area` | `name` | locale key | — | `crates/crpg-data/src/document.rs:88` |
| `Area` | `bounds` | fixed-point (composite) | — | `crates/crpg-data/src/document.rs:93` |
| `Area` | `neighbours` | ULID reference (list) | `Area` | `crates/crpg-data/src/document.rs:96` |
| `Creature` | `name` | locale key | — | `crates/crpg-data/src/document.rs:113` |
| `Creature` | `stats` | fixed-point (map value) | — | `crates/crpg-data/src/document.rs:119` |
| `Creature` | `faction` | ULID reference (optional) | `Faction` | `crates/crpg-data/src/document.rs:125` |
| `Creature` | `inventory` | ULID reference (list) | `Item` | `crates/crpg-data/src/document.rs:128` |
| `Item` | `name` | locale key | — | `crates/crpg-data/src/document.rs:141` |
| `Item` | `stats` | fixed-point (map value) | — | `crates/crpg-data/src/document.rs:147` |
| `Dialogue` | `name` | locale key | — | `crates/crpg-data/src/document.rs:162` |
| `Dialogue` | `entry` | ULID reference | `DialogueNode` (owned) | `crates/crpg-data/src/document.rs:168` |
| `DialogueBody::NpcLine` | `speaker` | ULID reference | `Creature`, `Placement` | `crates/crpg-data/src/document.rs:196` |
| `DialogueBody::NpcLine` | `text_key` | locale key | — | `crates/crpg-data/src/document.rs:198` |
| `DialogueBody::NpcLine` | `next` | ULID reference (optional) | `DialogueNode` (owned) | `crates/crpg-data/src/document.rs:206` |
| `DialogueBody::PlayerChoice` | `text_key` | locale key | — | `crates/crpg-data/src/document.rs:211` |
| `DialogueBody::PlayerChoice` | `next` | ULID reference | `DialogueNode` (owned) | `crates/crpg-data/src/document.rs:218` |
| `DialogueBody::Jump` | `target` | ULID reference | `DialogueNode` (owned) | `crates/crpg-data/src/document.rs:224` |
| `DialogueBody::Link` | `target` | ULID reference | `Dialogue` | `crates/crpg-data/src/document.rs:230` |
| `Quest` | `name` | locale key | — | `crates/crpg-data/src/document.rs:246` |
| `Quest` | `entry` | ULID reference | `QuestState` (owned) | `crates/crpg-data/src/document.rs:252` |
| `QuestState` | `name` | locale key | — | `crates/crpg-data/src/document.rs:265` |
| `QuestTransition` | `target` | ULID reference | `QuestState` (owned) | `crates/crpg-data/src/document.rs:282` |
| `Faction` | `name` | locale key | — | `crates/crpg-data/src/document.rs:295` |
| `FactionRelation` | `faction` | ULID reference | `Faction` | `crates/crpg-data/src/document.rs:309` |
| `Placement` | `name` | locale key | — | `crates/crpg-data/src/document.rs:324` |
| `Placement` | `prefab` | ULID reference | `Creature`, `Item` | `crates/crpg-data/src/document.rs:330` |
| `Placement` | `transform` | fixed-point (composite) | — | `crates/crpg-data/src/document.rs:332` |
| `PlacementsDocument` | `area` | ULID reference (aggregate owner) | `Area` | `crates/crpg-data/src/document.rs:343` |
| `TriggersDocument` | `area` | ULID reference (aggregate owner) | `Area` | `crates/crpg-data/src/document.rs:357` |
| `LocaleDocument` | `campaign` | ULID reference (aggregate owner) | `Campaign` | `crates/crpg-data/src/document.rs:371` |
| `VariablesDocument` | `campaign` | ULID reference (aggregate owner) | `Campaign` | `crates/crpg-data/src/document.rs:387` |
| `Effect` | `name` | locale key | — | `crates/crpg-data/src/combat.rs:346` |
| `Ruleset` | `name` | locale key | — | `crates/crpg-data/src/combat.rs:375` |
| `Ruleset` | `abilities` | ULID reference (list) | `Ability` | `crates/crpg-data/src/combat.rs:394` |
| `AbilityCost` | `pool` | ULID reference | pool template in the owning ruleset | `crates/crpg-data/src/combat.rs:263` |
| `TurnMovementWire` | `pool` | ULID reference | pool template in the owning ruleset | `crates/crpg-data/src/combat.rs:569` |
| `Ability` | `name` | locale key | — | `crates/crpg-data/src/combat.rs:651` |
| `Ability` | `outcome_table` | ULID reference | `OutcomeTable` | `crates/crpg-data/src/combat.rs:661` |
| `Ability` | `effect` | ULID reference (optional) | `Effect` | `crates/crpg-data/src/combat.rs:673` |
| `Ability` | `range` | fixed-point (optional) | — | `crates/crpg-data/src/combat.rs:695` |
| `OutcomeTable` | `name` | locale key | — | `crates/crpg-data/src/combat.rs:739` |
| `EncounterParticipant` | `placement` | ULID reference | `Placement` | `crates/crpg-data/src/combat.rs:755` |
| `Encounter` | `name` | locale key | — | `crates/crpg-data/src/combat.rs:770` |
| `Encounter` | `ruleset` | ULID reference | `Ruleset` | `crates/crpg-data/src/combat.rs:776` |
| `StatValueWire::Fixed` | payload | fixed-point | — | `crates/crpg-data/src/combat.rs:104` |
| `LengthWire::Constant` | payload | fixed-point | — | `crates/crpg-data/src/combat.rs:586` |
| `EngageTriggerWire::Proximity` | `distance` | fixed-point | — | `crates/crpg-data/src/combat.rs:801` |
| `UiDocument` | `ruleset` | ULID reference | `Ruleset` | `crates/crpg-data/src/ui.rs:94` |
| `UiStat` | `label` | locale key | — | `crates/crpg-data/src/ui.rs:125` |
| `UiStat` | `short_label` | locale key (optional) | — | `crates/crpg-data/src/ui.rs:128` |
| `UiStat` | `description` | locale key (optional) | — | `crates/crpg-data/src/ui.rs:131` |
| `UiStat` | `group` | locale key (optional) | — | `crates/crpg-data/src/ui.rs:134` |
| `UiEnumLabel` | `label` | locale key | — | `crates/crpg-data/src/ui.rs:147` |
| `UiPool` | `pool` | ULID reference | pool template in the owning ruleset | `crates/crpg-data/src/ui.rs:156` |
| `UiPool` | `label` | locale key | — | `crates/crpg-data/src/ui.rs:158` |
| `UiAbility` | `ability` | ULID reference | `Ability` | `crates/crpg-data/src/ui.rs:176` |
| `UiAbility` | `label` | locale key | — | `crates/crpg-data/src/ui.rs:178` |
| `UiAbility` | `description` | locale key (optional) | — | `crates/crpg-data/src/ui.rs:181` |
| `UiEffect` | `effect` | ULID reference | `Effect` | `crates/crpg-data/src/ui.rs:202` |
| `UiEffect` | `label` | locale key | — | `crates/crpg-data/src/ui.rs:204` |
| `UiOutcome` | `label` | locale key | — | `crates/crpg-data/src/ui.rs:220` |
| `UiMeter::Pool` | payload | ULID reference | pool template in the owning ruleset | `crates/crpg-data/src/ui.rs:256` |
| `UiPoolSelect::Ids` | payload | ULID reference (list) | pool templates in the owning ruleset | `crates/crpg-data/src/ui.rs:358` |
| `UiAbilitySelect::Ids` | payload | ULID reference (list) | `Ability` | `crates/crpg-data/src/ui.rs:373` |
| `EventGraph` | `name` | locale key | — | `crates/crpg-data/src/ir.rs:20` |
| `EventGraph` | `start` | ULID reference | `Node` (owned) | `crates/crpg-data/src/ir.rs:28` |
| `NodeBody::Sequence` | `nodes` | ULID reference (list) | `Node` (owned) | `crates/crpg-data/src/ir.rs:114` |
| `NodeBody::CallGraph` | `graph_id` | ULID reference | `Graph` | `crates/crpg-data/src/ir.rs:132` |
| `Edge` | `from` | ULID reference | `Node` (edge endpoint) | `crates/crpg-data/src/ir.rs:164` |
| `Edge` | `to` | ULID reference | `Node` (edge endpoint) | `crates/crpg-data/src/ir.rs:169` |
| `DataValue::ObjectRef` | payload | ULID reference | any object kind | `crates/crpg-data/src/types.rs:175` |
| `DataValue::Fixed` | payload | fixed-point | — | `crates/crpg-data/src/types.rs:171` |
| `Transform` | `position` | fixed-point (array) | — | `crates/crpg-data/src/types.rs:238` |
| `Transform` | `rotation` | fixed-point (array) | — | `crates/crpg-data/src/types.rs:241` |
| `Transform` | `scale` | fixed-point (array) | — | `crates/crpg-data/src/types.rs:244` |
| `Bounds` | `min` | fixed-point (array) | — | `crates/crpg-data/src/types.rs:253` |
| `Bounds` | `max` | fixed-point (array) | — | `crates/crpg-data/src/types.rs:256` |

- Nested `DataValue::ObjectRef` values are inventoried recursively at `crates/crpg-data/src/inventory.rs:388`, covering `VarDecl.default` (`crates/crpg-data/src/inventory.rs:479`), action `on_enter`/`on_select` arguments (`crates/crpg-data/src/inventory.rs:901`), graph action/script arguments (`crates/crpg-data/src/inventory.rs:492`), placement `overrides` (`crates/crpg-data/src/inventory.rs:1046`) and `AssetRecord.import` (`crates/crpg-data/src/inventory.rs:1089`).
- `RestId` (`crates/crpg-data/src/combat.rs:208`) is a ULID-shaped opaque rest identity, not an object reference, and is not inventoried.
- `ActionPoolTemplate.id` (`crates/crpg-data/src/combat.rs:223`) and `EffectModifierWire.id` (`crates/crpg-data/src/combat.rs:321`) are identity declarations, not references.

## Placements and prefabs

- `Placement` (`crates/crpg-data/src/document.rs:317`) — Identified placed prefab instance with `id`, `slug`, locale-key `name` (`crates/crpg-data/src/document.rs:324`), `_note`, `prefab` ULID (`crates/crpg-data/src/document.rs:330`), `transform` (`crates/crpg-data/src/document.rs:332`) and `overrides: BTreeMap<String, DataValue>` (`crates/crpg-data/src/document.rs:334`).
- `PlacementsDocument` (`crates/crpg-data/src/document.rs:340`) — Explicit area-owned aggregate with an `area` owner ULID (`crates/crpg-data/src/document.rs:343`), `placements` in authored order (`crates/crpg-data/src/document.rs:345`) and `_note`.
- `Transform` (`crates/crpg-data/src/types.rs:235`) — Authored fixed-point `position`, `rotation` and `scale`, each `[Fx16_16; 3]` (`crates/crpg-data/src/types.rs:238`, `crates/crpg-data/src/types.rs:241`, `crates/crpg-data/src/types.rs:244`) and each schema-written as `[i32; 3]`.
- `DataValue` (`crates/crpg-data/src/types.rs:163`) — Adjacent `type`/`value` tagged enum `Bool`, `Integer`, `Unsigned`, `Fixed` (`crates/crpg-data/src/types.rs:171`), `Text`, `ObjectRef` (`crates/crpg-data/src/types.rs:175`), `List` and `Map`; this is the untyped override value today.
- `prefab` target kinds — Only `ObjectKind::Creature` and `ObjectKind::Item` (`crates/crpg-data/src/inventory.rs:42`), used by the placement `prefab` occurrence at `crates/crpg-data/src/inventory.rs:1042`; `check_ref` (`crates/crpg-data/src/validation.rs:486`) reports a wrong kind through the generic occurrence walk (`crates/crpg-data/src/validation.rs:1940`). No `prop` kind exists in `ObjectKind` (`crates/crpg-data/src/inventory.rs:16`).
- `Placement.overrides` production reader — `inventory.rs` is the only non-serde production reader: `crates/crpg-data/src/inventory.rs:1046` walks every entry with `inventory_value`, which emits a reference occurrence for each nested `DataValue::ObjectRef` at `/overrides/<key>/value…` (`crates/crpg-data/src/inventory.rs:388`).
- `Placement.overrides` other workspace uses — The serde derives on `Placement` (`crates/crpg-data/src/document.rs:315`) decode and re-encode the map, and `pointer_edit` treats it as ordinary JSON; tests set or inspect it at `crates/crpg-data/tests/round_trip.rs:421`, `crates/crpg-data/tests/validation.rs:800`, `crates/crpg-data/tests/introspection.rs:791`, `crates/crpg-data/tests/pointer_edit.rs:570`, `crates/crpg-data/tests/campaign_index.rs:146`, `crates/crpg-edit/tests/commands.rs:71`, `crates/crpg-edit/tests/command_sequences.rs:142`, `crates/crpg-edit/tests/mvp_authoring.rs:85`, `crates/crpg-edit/tests/save.rs:191` and `crates/crpg-sim/tests/combat.rs:432`. No production reader exists in `crpg-sim`, `crpg-script`, `crpg-cli`, `crpg-edit` or `crpg-godot`; their `"overrides": {}` strings are fixture JSON, for example `crates/crpg-net/tests/support/fixture.rs:180`.
- Counts — `campaigns/` has four `placements.json` files and ten placements: `campaigns/demo/adventure/areas/start/placements.json:7` (3 placements), `campaigns/demo/walk/areas/start/placements.json:7` (3), `campaigns/fixtures/combat_basic/areas/start/placements.json:7` (2) and `campaigns/fixtures/combat_srd/areas/start/placements.json:7` (2). None carries a non-empty `overrides`; `rulesets/` contains no `placements.json` (none found).

## Quests and dialogue

- `Quest` (`crates/crpg-data/src/document.rs:239`) — Identified quest with `id`, `slug`, locale-key `name` (`crates/crpg-data/src/document.rs:246`), `_note`, `entry` state ULID (`crates/crpg-data/src/document.rs:252`) and `states` in authored order.
- `QuestState` (`crates/crpg-data/src/document.rs:260`) — Identified state with locale-key `name` (`crates/crpg-data/src/document.rs:265`), `terminal: bool` (`crates/crpg-data/src/document.rs:267`), `on_enter: Vec<ActionCall>` (`crates/crpg-data/src/document.rs:269`) and `transitions` in authored order (`crates/crpg-data/src/document.rs:271`).
- `QuestTransition` (`crates/crpg-data/src/document.rs:277`) — Two fields only: `condition: String` (`crates/crpg-data/src/document.rs:279`) and `target: Ulid` (`crates/crpg-data/src/document.rs:282`), which is inventoried as a `QuestState` reference at `crates/crpg-data/src/inventory.rs:1004`.
- `QuestTransition.condition` readers — none found beyond serde: no `.condition` production access exists in `crpg-data` (validation walks only the target), `crpg-sim`, `crpg-script`, `crpg-cli` or `crpg-godot`; the only construction outside the data crate is a test at `crates/crpg-edit/tests/mvp_authoring.rs:213`, and the field is otherwise only decoded and re-encoded.
- `Dialogue` (`crates/crpg-data/src/document.rs:155`) — Identified dialogue with `entry` node ULID (`crates/crpg-data/src/document.rs:168`) and `nodes` in authored order (`crates/crpg-data/src/document.rs:170`).
- `DialogueBody` (`crates/crpg-data/src/document.rs:191`) — Internally `kind`-tagged enum with `NpcLine`, `PlayerChoice`, `Jump`, `Link` and `End`; a hand-written `Deserialize` (`crates/crpg-data/src/document.rs:547`) enforces exact key sets per variant.
- `DialogueBody::NpcLine` `conditions` (`crates/crpg-data/src/document.rs:200`) — `Vec<String>` of opaque conditions, decoded by `body_field` at `crates/crpg-data/src/document.rs:567`.
- `DialogueBody::PlayerChoice` `conditions` (`crates/crpg-data/src/document.rs:213`) — Same `Vec<String>`, decoded at `crates/crpg-data/src/document.rs:585`.
- Dialogue `conditions` readers — none found beyond serde: no production crate reads them (not `crpg-data` validation, `crpg-sim`, `crpg-script`, `crpg-cli` or `crpg-godot`); they are set only by tests at `crates/crpg-data/tests/round_trip.rs:165`, `crates/crpg-data/tests/introspection.rs:287` and `crates/crpg-edit/tests/mvp_authoring.rs:164`.
- `walk_dialogue_reachability` (`crates/crpg-data/src/validation.rs:2185`) — Walks `NpcLine.next`, `PlayerChoice.next` and `Jump.target` from `entry` and reports `unreachable_node` for every node not reached (`crates/crpg-data/src/validation.rs:2232`).
- `quest_no_completion_path` (`crates/crpg-data/src/validation.rs:149`) — Diagnostic text for `DiagnosticCode::QuestNoCompletionPath` (`crates/crpg-data/src/validation.rs:84`), emitted by `walk_quest_completion` (`crates/crpg-data/src/validation.rs:2244`) from the quest arm at `crates/crpg-data/src/validation.rs:1809`.
- `walk_quest_completion` reachability (`crates/crpg-data/src/validation.rs:2244`) — Depth-first walk starting from `quest.entry` (`crates/crpg-data/src/validation.rs:2259`) over transitions whose target is owned by the same quest (`crates/crpg-data/src/validation.rs:2267`); it succeeds if any reachable state has `terminal == true` (`crates/crpg-data/src/validation.rs:2273`), otherwise it pushes `quest_no_completion_path` at `/entry` (`crates/crpg-data/src/validation.rs:2281`).
- Quest files — none found under `campaigns/` or `rulesets/`; the three quest-shaped JSON inputs are `crates/crpg-data/tests/fixtures/broken_references/quests/broken.json:1`, `crates/crpg-cli/tests/inputs/llm-trials/quest.json:1` and `crates/crpg-cli/tests/inputs/llm-trials-r2/quest.json:1`.
- Non-empty `condition` / `conditions` counts — zero: no JSON document under `campaigns/`, `rulesets/` or the fixture directories carries a non-empty quest `condition` or a non-empty dialogue `conditions`; the only dialogue fixture occurrence is the empty list at `crates/crpg-data/tests/fixtures/broken_references/dialogue/broken.json:8`.

## Event IR

- `EventGraph` (`crates/crpg-data/src/ir.rs:13`) — Independently stored or aggregate-owned graph with `id`, `slug`, locale-key `name` (`crates/crpg-data/src/ir.rs:20`), `_note`, `entry: Trigger` (`crates/crpg-data/src/ir.rs:25`), `start` node ULID (`crates/crpg-data/src/ir.rs:28`), `nodes`, `edges` and `locals`.
- `Trigger` (`crates/crpg-data/src/ir.rs:44`) — Internally `kind`-tagged enum of `area_enter`, `area_exit`, `interact`, `dialogue_node`, `quest_state_change`, `timer`, `combat_start`, `combat_end`, `death`, `item_acquired` and `custom`; a hand-written `Deserialize` (`crates/crpg-data/src/ir.rs:236`) enforces exact key sets per variant.
- `Trigger` triggering data — The only payloads are `Timer.ticks` (`crates/crpg-data/src/ir.rs:56`) and `Custom.id` (`crates/crpg-data/src/ir.rs:69`), a symbolic vocabulary key; no variant carries a subject, and `subject` matches nowhere in `crates/crpg-data/src`, `crates/crpg-sim/src` or `crates/crpg-script`.
- `Node` (`crates/crpg-data/src/ir.rs:78`) — Identified graph node with `id` and `body`.
- `NodeBody` (`crates/crpg-data/src/ir.rs:92`) — `condition{expr}`, `action{call}`, `branch{expr,cases}`, `sequence{nodes}`, `wait{ticks}`, `call_script{script_id,args}` and `call_graph{graph_id,args}`; hand-written `Deserialize` at `crates/crpg-data/src/ir.rs:312`.
- `Port` (`crates/crpg-data/src/ir.rs:144`) — `next`, `true`, `false` and `case{index}`; hand-written `Deserialize` at `crates/crpg-data/src/ir.rs:378`.
- `Edge` (`crates/crpg-data/src/ir.rs:161`) — `from` node ULID (`crates/crpg-data/src/ir.rs:164`), `port` (`crates/crpg-data/src/ir.rs:166`) and `to` node ULID (`crates/crpg-data/src/ir.rs:169`).
- `ActionCall` (`crates/crpg-data/src/ir.rs:175`) — Symbolic `action_id` plus named tagged `args`; no function pointer or registry.
- `ActionSignature` (`crates/crpg-data/src/ir.rs:185`) — `action_id` plus `parameters` in declaration order.
- `ActionParameter` (`crates/crpg-data/src/ir.rs:195`) — `name`, `value_type: ValueType` and `required`.
- `ActionSignatureStore` (`crates/crpg-data/src/action_signatures.rs:67`) — In-memory declaration store with `get` (`crates/crpg-data/src/action_signatures.rs:583`), `iter` (`crates/crpg-data/src/action_signatures.rs:588`) and `read_call`/`write_call` (`crates/crpg-data/src/action_signatures.rs:692`, `crates/crpg-data/src/action_signatures.rs:716`).
- `validate_call` (`crates/crpg-data/src/action_signatures.rs:605`) — Checks bundle identity, identifier byte lengths, argument count, value budgets, canonical size, unknown action, extra arguments and declared parameters, in the documented first-failure order (`crates/crpg-data/src/action_signatures.rs:596`).
- `creature tags` (`crates/crpg-data/src/document.rs:121`) — `Creature.tags: Vec<String>` of symbolic tags in authored order.
- `item tags` (`crates/crpg-data/src/document.rs:149`) — `Item.tags: Vec<String>`, the same shape.
- `category_tags` (`crates/crpg-data/src/ui.rs:187`) — Optional `UiAbility.category_tags` display grouping, the only tag-like field in `ui.rs`.
- `StatKindWire::Tags` (`crates/crpg-data/src/combat.rs:74`) and `StatValueWire::Tags` (`crates/crpg-data/src/combat.rs:115`) — Ruleset stat-kind and stat-value tag vocabularies, bounded by `MAX_TAGS` (`crates/crpg-data/src/combat.rs:52`).
- `Effect.grants` (`crates/crpg-data/src/combat.rs:362`) — Optional `Vec<String>` of distinct tag names granted while attached, validated at `crates/crpg-data/src/combat.rs:1836`.
- Tag-less documents — `Placement` (`crates/crpg-data/src/document.rs:317`) and `Area` (`crates/crpg-data/src/document.rs:81`) carry no tag field, and no `prop` kind exists in `ALL_KINDS` (`crates/crpg-data/src/inventory.rs:16`); none found.

## Assets

- `Area.ambience` (`crates/crpg-data/src/document.rs:100`) — Required-nullable `Option<String>` asset key; `deserialize_with = required_nullable` (`crates/crpg-data/src/document.rs:98`) and required-nullable schema (`crates/crpg-data/src/document.rs:99`).
- `UiPool.icon` (`crates/crpg-data/src/ui.rs:161`) — Optional-missing `assets.lock` key of a pool icon; absent means none.
- `UiAbility.icon` (`crates/crpg-data/src/ui.rs:184`) — Optional-missing `assets.lock` key of an ability icon.
- `UiEffect.icon` (`crates/crpg-data/src/ui.rs:207`) — Optional-missing `assets.lock` key of an effect icon.
- Other content asset references — none found: apart from those four fields, no field in `document.rs`, `combat.rs`, `ir.rs` or `ui.rs` names an asset.
- `AssetRecord` (`crates/crpg-data/src/package.rs:82`) — `hash: Digest` of the source asset plus `import: BTreeMap<String, DataValue>` of tagged import settings; `Document` never reads the source file.
- `AssetsLock` (`crates/crpg-data/src/package.rs:92`) — `assets: BTreeMap<SourcePath, AssetRecord>` plus `_note`; the record paths are the reference authority (`crates/crpg-data/src/package.rs:94`).
- `validate_assets_lock` (`crates/crpg-data/src/package.rs:200`) — Requires every lock path to start with `assets/`, rejects `assets/assets.lock` (`crates/crpg-data/src/package.rs:204`) and rejects case collisions (`crates/crpg-data/src/package.rs:207`).
- Required loader file (`crates/crpg-data/src/loader.rs:85`) — `assets/assets.lock` is one of three required campaign files, and the loader checks the digest recorded in `campaign.lock` against `assets_lock_digest` (`crates/crpg-data/src/loader.rs:241`).
- `asset_known` (`crates/crpg-data/src/validation.rs:1012`) — The only reference check: exact string membership in the campaign's `AssetsLock` keys; it does not check the `assets/` prefix, a file extension or a kind.
- `missing_asset` (`crates/crpg-data/src/validation.rs:150`) — Diagnostic text of `DiagnosticCode::MissingAsset` (`crates/crpg-data/src/validation.rs:86`), emitted for `Area.ambience` at `crates/crpg-data/src/validation.rs:1740` and for UI icons at `crates/crpg-data/src/validation.rs:1922`.

## Versions and migrations

- `migrations` module (`crates/crpg-data/src/migrations/mod.rs:1`) — In-memory per-document-type upgrade chains; old documents become current values on load without touching the filesystem or gameplay.
- `SchemaVersion` (`crates/crpg-data/src/migrations/mod.rs:31`) — Public `schema_type`/`current` pair; `schema_versions` returns the immutable view (`crates/crpg-data/src/migrations/mod.rs:105`).
- `Step` (`crates/crpg-data/src/migrations/mod.rs:39`) — `fn(&mut Value) -> Result<(), DataError>`; `Edge` holds `from`, `to` (`to == from + 1`) and the step (`crates/crpg-data/src/migrations/mod.rs:42`).
- `define_registry!` (`crates/crpg-data/src/migrations/mod.rs:61`) — One sorted `REGISTRY` backs both dispatch and `schema_versions`; the 21 rows are at `crates/crpg-data/src/migrations/mod.rs:77`, including `"crpg.quest" => 1` with no edges (`crates/crpg-data/src/migrations/mod.rs:93`).
- `parse_tag` (`crates/crpg-data/src/migrations/mod.rs:144`) — Parses `<type>/<version>`: exactly one slash (`crates/crpg-data/src/migrations/mod.rs:149`), a registered type, ASCII digits only, no leading zero and no overflow, and version zero is rejected (`crates/crpg-data/src/migrations/mod.rs:176`); any failure is `UnsupportedSchema` with the original tag.
- `validate_family` (`crates/crpg-data/src/migrations/mod.rs:188`) — Rejects duplicate, branching, wrapping, zero or beyond-current edges before anything is applied.
- `dispatch` (`crates/crpg-data/src/migrations/mod.rs:224`) — Rejects non-integer numbers (`crates/crpg-data/src/migrations/mod.rs:225`), selects the family, applies every step in order and checks the tag postcondition after each.
- `migrate_to_current` (`crates/crpg-data/src/migrations/mod.rs:289`) — The reader's internal entry point; `migrate_document` (`crates/crpg-data/src/migrations/mod.rs:302`) is the public one, cloning, dispatching, decoding current and publishing only on success.
- `read_document` (`crates/crpg-data/src/document.rs:489`) — Parses, calls `migrate_to_current` (`crates/crpg-data/src/document.rs:491`) then `decode_current`; the documented phase order is at `crates/crpg-data/src/document.rs:481`.
- `Document` envelope (`crates/crpg-data/src/document.rs:402`) — The `schema` tag is a closed serde enum tag; `crpg.quest/1` maps to `Quest` at `crates/crpg-data/src/document.rs:423`, so an unregistered tag is a typed decode failure as well as a `parse_tag` failure.
- `item::v1_to_v2` (`crates/crpg-data/src/migrations/item.rs:11`) — An existing example: verifies the source tag (`crates/crpg-data/src/migrations/item.rs:19`) and rewrites only `schema` to `crpg.item/2` (`crates/crpg-data/src/migrations/item.rs:24`).
- `ruleset::v1_to_v2` (`crates/crpg-data/src/migrations/ruleset.rs:14`) — The only payload-changing example: moves `action_pool` into `pools: [action_pool]` (`crates/crpg-data/src/migrations/ruleset.rs:27`) and retags to `crpg.ruleset/2` (`crates/crpg-data/src/migrations/ruleset.rs:31`).
- Migration fixtures (`crates/crpg-data/tests/fixtures/migrations.json:1`) — Three manifest rows (`crpg.ability`, `crpg.item`, `crpg.ruleset`, each `1 -> 2`) naming a document under the `migration_v1/campaign` root and the `migration_v1/expected.json` golden; `migration_coverage.rs` reads them at `crates/crpg-data/tests/migration_coverage.rs:72`.
- Last migration commit (`13486ce`, T142a) — `git log -- crates/crpg-data/src/migrations` reports only `13486ce` and the merge `08ddeae` on this branch; `git show --stat 13486ce` touches 23 files: `crates/crpg-data/AGENTS.md`, the nine sources `crates/crpg-data/src/{combat,document,inventory,lib,loader,schema,ui,validation}.rs` plus `crates/crpg-data/src/migrations/mod.rs`, eleven files under `crates/crpg-data/tests/` (including `migration_coverage.rs`, `schema_drift.rs`, `support/migration_gate.rs` and `ui.rs`), `docs/architecture/crpg-data.md` and `schemas/ui.schema.json`. That commit added `crpg.ui` at version 1 with no edge (`crates/crpg-data/src/migrations/mod.rs:96`), so it bumped no version.
- Version-bump surface — A bump edits the registry row and edge list (`crates/crpg-data/src/migrations/mod.rs:78`), the private step module (`crates/crpg-data/src/migrations/item.rs:11`), the `Document` tag (`crates/crpg-data/src/document.rs:417`), a manifest row and golden (`crates/crpg-data/tests/fixtures/migrations.json:1`), the generated schema (`schemas/ui.schema.json:1`) and the trap list (`crates/crpg-data/AGENTS.md:29`).

## Rules that bind it

- `§1.4 Concurrency` (`docs/IMPLEMENTATION_PLAN.md:86`) — Up to two implementers and one spec/architect agent; the serialized, human-reviewed set is listed at `docs/IMPLEMENTATION_PLAN.md:92` and includes "schema versions and migrations in `crpg-data`" (`docs/IMPLEMENTATION_PLAN.md:94`).
- `§1.4 supersession` (`docs/IMPLEMENTATION_PLAN.md:84`) — Records that "§§1.3–1.4 are replaced by `docs/AGENT_TEAM_PLAN.md` §§4–6; the rest of §1 stands".
- `S-set membership` (`docs/IMPLEMENTATION_PLAN.md:98`) — "Packages marked **S** in §3 are in this serialized set"; T136 and T142 in that table are marked `C, S` (`docs/IMPLEMENTATION_PLAN.md:211`, `docs/IMPLEMENTATION_PLAN.md:217`).
- `ALLOWED` (`tools/lint/deps.py:46`) — The authoritative edge table; the `crpg-data` row (`tools/lint/deps.py:48`) permits only `crpg-core` and no dev-dependencies, for normal, dev and build targets in any block.
- `IO_FREE_CRATES` (`tools/lint/deps.py:81`) — `crpg-data` is one of the crates that may not depend on an I/O-owning crate.
- `determinism scope` (`tools/lint/determinism.py:67`) — The lint's `CRATES` list is `crpg-core`, `crpg-rules`, `crpg-sim`, `crpg-nav` and `crpg-ai`; `crpg-data` is absent, so none of its files are scanned.
- `float scopes` (`tools/lint/determinism.py:69`) — `NO_FLOAT_CRATES` likewise omits `crpg-data`, and `check_file` applies only `both` to a crate outside both lists (`tools/lint/determinism.py:272`).
- `wire and validation traps` (`crates/crpg-data/AGENTS.md:29`) — One schema-tagged object per document, then the traps in order: optional-missing list (`crates/crpg-data/AGENTS.md:34`), current-tag addition rule (`crates/crpg-data/AGENTS.md:41`), ULID/fixed-point surrogate rule (`crates/crpg-data/AGENTS.md:47`), ordered arrays (`crates/crpg-data/AGENTS.md:50`), canonical JSON (`crates/crpg-data/AGENTS.md:51`), read order (`crates/crpg-data/AGENTS.md:54`).
- `no filesystem / no baseline rewrite` (`crates/crpg-data/AGENTS.md:67`) — The library never touches the filesystem and no build or test may rewrite schema or fixture baselines; drift compares exact bytes.
- `hand-written deserializers` (`crates/crpg-data/AGENTS.md:69`) — `kind`-tagged enums keep manual `Deserialize` impls enforcing exact key sets, because derived `deny_unknown_fields` ignores extras on unit variants; `Serialize`/`JsonSchema` stay derived.
- `semantic validation` (`crates/crpg-data/AGENTS.md:75`) — Collected and positioned, never fail-fast; sorted findings, one diagnostic per reference, and no judgement from an unresolved endpoint.
- `single inventory` (`crates/crpg-data/AGENTS.md:85`) — Introspection, validation and the loader share one private `inventory`; a second reference-field list is a drift defect.
- `schema bound trap` (`crates/crpg-data/AGENTS.md:484`) — Never `#[schemars(range(..))]` on a `uint64` field, because `schema::integer_bounds` overwrites it; state the bound with `schema_with` (`crates/crpg-data/src/combat.rs:528`).
- `tolerant UI sets` (`crates/crpg-data/AGENTS.md:426`) — Unknown spellings in the six UI categories decode to `Unknown` and write back byte for byte; a new kind needs `crpg.ui/2` and a registered edge.

## Agent log

- 2026-12-01 (UTC) · deepseek-v4.1-flash-free + T167 facts · Opened the fact sheet with every section heading before filling the citations.
- 2026-12-01 (UTC) · deepseek-v4.1-flash-free + T167 facts · Completed the quest/dialogue, event IR, assets, migration and binding-rule sections from opened sources; recorded that no production reader consumes quest or dialogue conditions today.
