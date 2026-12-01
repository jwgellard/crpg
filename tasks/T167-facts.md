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
- `PackageText` (`crates/crpg-data/src/schema.rs:21`), `PathText` (`:26`), `DigestText` (`:31`) — String adapters carrying the package-coordinate, logical-path and BLAKE3-hex patterns.
- `VersionText` (`crates/crpg-data/src/schema.rs:48`), `RequirementText` (`:52`) — Semver string adapters with descriptions and no pattern.
- `nullable_text` (`crates/crpg-data/src/schema.rs:56`) — `schema_with` helper rendering `Option<String>` so a required field keeps `null`; used at `crates/crpg-data/src/document.rs:99` and `crates/crpg-data/src/combat.rs:332`.
- `nullable_ulid` (`crates/crpg-data/src/schema.rs:60`) — `schema_with` helper rendering `Option<UlidText>`; used at `crates/crpg-data/src/document.rs:124` and `crates/crpg-data/src/document.rs:205`.
- `preview_max_cost_schema` (`crates/crpg-data/src/combat.rs:528`) — `schema_with` helper stating `1..=MAX_PREVIEW_COST` for `Ruleset.preview.max_cost` (`crates/crpg-data/src/combat.rs:546`).
- Inline surrogates — `Fx16_16` fields emit `i32` (`crates/crpg-data/src/types.rs:171`, `crates/crpg-data/src/combat.rs:104`, `crates/crpg-data/src/combat.rs:586`, `crates/crpg-data/src/combat.rs:694`), `[Fx16_16; 3]` emits `[i32; 3]` (`crates/crpg-data/src/types.rs:237` and siblings at `:240`, `:243`, `:252`, `:255`), and optional ULIDs emit `Option<UlidText>` (`crates/crpg-data/src/combat.rs:672`).
- Non-standard keyword — none found: across all 23 files the emitted key set is `$defs`, `$ref`, `$schema`, `additionalProperties`, `anyOf`, `const`, `default`, `description`, `enum`, `format`, `items`, `maxItems`, `maximum`, `minItems`, `minimum`, `oneOf`, `pattern`, `patternProperties`, `properties`, `required`, `title` and `type`, all standard draft 2020-12 keywords; the `format` values `int16`, `int32`, `int64`, `uint8`, `uint32` and `uint64` are not draft-2020-12 format names.
- `walk` (`crates/crpg-data/tests/schema_drift.rs:108`) — Rejects `$id` and any `$ref` not rooted at `#/$defs/`; the self-containment assertion is at `crates/crpg-data/tests/schema_drift.rs:168`.

## Field inventory

## Placements and prefabs

## Quests and dialogue

## Event IR

## Assets

## Versions and migrations

## Rules that bind it

## Agent log

- 2026-12-01 (UTC) · deepseek-v4.1-flash-free + T167 facts · Opened the fact sheet with every section heading before filling the citations.
