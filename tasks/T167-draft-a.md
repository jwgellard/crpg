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

Additions only. Every public item is documented (`#![warn(missing_docs)]`). No
new dependency and no new public operation; `generated_schemas`,
`read_document`, `write_document`, `validate`, `explain_object`,
`migrate_document` and `schema_versions` keep their signatures.

### T167a — `crates/crpg-data/src/schema.rs` (keyword contract)

The emitted keyword values are the contract; the helper names are an
implementation detail. Three private `schema_with` helpers mirror
`nullable_ulid` (`crates/crpg-data/src/schema.rs:60`) and are applied
per-field with `#[schemars(schema_with = "…")]`:

```rust
/// `x-fixed-point: true` on an integer schema (raw `Fx16_16`; C6 parses it as a
/// decimal in the author's unit, positions are metres, ADR-0036 U1).
pub(crate) fn fixed_point_schema(generator: &mut SchemaGenerator) -> Schema;
/// `x-locale-key: true` on a string schema (V2's "Text"; I4 edits it in the
/// current locale).
pub(crate) fn locale_key_schema(generator: &mut SchemaGenerator) -> Schema;
/// `x-reference: {"kinds": […]}` on a ULID string schema; `kinds` are the
/// `ObjectKind` snake_case words the same field is checked against in the
/// inventory (`crates/crpg-data/src/inventory.rs:37–53`).
pub(crate) fn reference_schema(kinds: &'static [ObjectKind])
    -> impl Fn(&mut SchemaGenerator) -> Schema;
```

`integer_bounds` (`schema.rs:64`) still runs after the helper; a fixed-point
field keeps its `int32` bounds. The mark is on the field, not on `Fx16_16`
itself, because `FactionRelation.disposition` (`document.rs:311`) is a plain
`i32`, not fixed-point. Where a fixed-point field already carries
`#[schemars(with = "i32")]` (e.g. `Creature.stats` at `document.rs:118`), the
helper must reproduce the `with` type plus the keyword; flag the `with` vs
`schema_with` interplay as Open question 1.

### T167b — `crates/crpg-data/src/document.rs`, `loader.rs`

```rust
/// Authored placeable scenery prefab; a placement's `prefab` may name one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Prop {
    /// Stable authored-object identity.
    #[schemars(with = "crate::schema::UlidText")]
    pub id: Ulid,
    /// Renameable human-facing slug.
    pub slug: String,
    /// Locale key for the display name.
    pub name: String,
    /// Preserved author annotation.
    #[serde(rename = "_note", default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    // `tags` joins in T167f; `model` joins in T167c.
}
```

`Document` gains `Prop(Prop)` at `crpg.prop/1` (`document.rs:403`); `ObjectKind`
gains `Prop` after `Effect` (`loader.rs:10`); `ALL_KINDS` 18 → 19 and
`ALLOWED_CREATURE_ITEM` becomes `ALLOWED_CREATURE_ITEM_PROP = &[Creature, Item,
Prop]` (`inventory.rs:16`, `:42`); `diagnostic_kind_name` gains `Prop => "prop"`
(`inventory.rs:56`); registry gains `"crpg.prop" => 1, edges: &[]`
(`migrations/mod.rs:77`); `generated_schemas` gains
`document_schema!(Prop, "crpg.prop/1", "prop.schema.json")` (`schema.rs:96`).

### T167c — `crates/crpg-data/src/document.rs`

`Creature`, `Item` and `Prop` each gain, as their last field (no bump, D32c):

```rust
    /// Optional model asset (`assets.lock`) key; absent means no authored model.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
```

The portrait reference ("when T057 needs it", `docs/adr/0038-authoring-ux.md:463`)
is out of scope. Validation emits `missing_asset` at `/model` for a present
`model` absent from `AssetsLock`, reusing the `asset_known` check
(`crates/crpg-data/src/validation.rs:1012`). Open question 2 covers the field
name (`model` vs the flow's `/appearance`).

### T167d — `crates/crpg-data/src/document.rs`, `migrations/quest.rs`

`QuestTransition` becomes one field (`document.rs:277`):

```rust
pub struct QuestTransition {
    /// Destination state identity.
    #[schemars(with = "crate::schema::UlidText")]
    pub target: Ulid,
}
```

`Document::Quest` retags to `crpg.quest/2`. The private step (as
`item::v1_to_v2` at `migrations/item.rs:11`):

```rust
// migrations/quest.rs
pub(crate) fn v1_to_v2(value: &mut Value) -> Result<(), DataError>;
// verifies value["schema"] == "crpg.quest/1"; deletes "condition" from every
// states[*].transitions[*] object (idempotent: deleting an absent key is a
// no-op); sets value["schema"] = "crpg.quest/2".
```

`DiagnosticCode` gains `QuestMoveNotAllowed` (`validation.rs:38`), `as_str`
`"quest_move_not_allowed"`, message `quest move from <source> to <target> is
not allowed`, pointer at the authored action. Declared here; emitted by T054
(Reading 6).

### T167e — `crates/crpg-data/src/types.rs`, `document.rs`, `migrations/placements.rs`

```rust
/// Plain, untagged, integer-only authored value (the "wire" sibling of
/// `DataValue` without its `type`/`value` envelope), used for typed override
/// values so a value is checked against its field's schema rather than carried
/// as an opaque tagged value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum OverrideValue {
    /// Boolean.
    Bool(bool),
    /// Signed integer.
    Integer(i64),
    /// Unsigned integer.
    Unsigned(u64),
    /// Raw fixed-point integer on the wire.
    Fixed(#[schemars(with = "i32")] Fx16_16),
    /// Literal text.
    Text(String),
    /// Authored-object reference (kind checked against the field's schema).
    ObjectRef(#[schemars(with = "crate::schema::UlidText")] Ulid),
    /// Ordered plain values.
    List(Vec<OverrideValue>),
    /// Lexically keyed plain values.
    Map(BTreeMap<String, OverrideValue>),
}
```

`Placement.overrides` becomes `BTreeMap<String, OverrideValue>` (the key is an
object-relative RFC 6901 pointer; `document.rs:334`). `PlacementsDocument`
retags to `crpg.placements/2`. The private step:

```rust
// migrations/placements.rs
pub(crate) fn v1_to_v2(value: &mut Value) -> Result<(), DataError>;
// verifies value["schema"] == "crpg.placements/1"; for each
// placements[*].overrides entry {name: {"type": T, "value": V}} rewrites to
// {"/<name>": unwrap(V)} where unwrap drops the tagged envelope and recurses
// through list/map; sets value["schema"] = "crpg.placements/2".
```

`DiagnosticCode` gains `UnknownOverrideField` (`"unknown_override_field"`,
`unknown override field <pointer> for <kind>`), `OverrideTypeMismatch`
(`"override_type_mismatch"`, `override value for <pointer> does not match the
field`), both at the override pointer `/overrides/<pointer>` (RFC 6901-escaped).
`inventory`'s override walk (`inventory.rs:1046`) changes from `ALLOWED_OBJECT`
to a kind-resolved `RefPolicy::OverrideValue` (T017a's `PoolTemplate` pattern,
`crates/crpg-data/AGENTS.md:265`): enumerated for introspection outbound edges,
skipped by generic `check_ref`, resolved in `walk_placement_overrides`.

### T167f — `crates/crpg-data/src/document.rs`

`Prop` and `Placement` each gain, as their last field (no bump: prop is at
`/1`, placements already `/2`):

```rust
    /// Symbolic tags in authored order (R6; a placement's effective tags are
    /// its own plus its prefab's, computed by the consumer, not stored).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
```

`Creature.tags` (`document.rs:121`) and `Item.tags` (`document.rs:149`) already
exist and are unchanged. No `Trigger` change here (Reading 7).

## Behaviour

Normative; each item names the tests that prove it. First failure wins in every
ordered list. Nothing here touches the filesystem, reads a clock, or changes a
document outside a migration edge.

### D1 annotations (T167a)
D-1. **Every fixed-point field carries `x-fixed-point: true`.** The marked
integer fields are exactly the `Fx16_16` wire fields (fact-sheet inventory):
`Area.bounds` (`document.rs:93`), `Creature.stats`/`Item.stats` map values
(`:119`, `:147`), `Placement.transform` (`:332`), `Transform.position/rotation/scale`
(`types.rs:238/241/244`), `Bounds.min/max` (`:253/256`), `Ability.range`
(`combat.rs:695`), `StatValueWire::Fixed.payload` (`combat.rs:104`),
`LengthWire::Constant.payload` (`combat.rs:586`),
`EngageTriggerWire::Proximity.distance` (`combat.rs:801`),
`DataValue::Fixed.payload` (`types.rs:171`). A plain integer such as
`FactionRelation.disposition` (`document.rs:311`) carries no keyword. *Tests:* A1.
D-2. **Every locale-key field carries `x-locale-key: true`.** The marked string
fields are exactly the locale-key fields in the fact sheet (e.g. `Campaign.name`
`:24`, every `name`, every `text_key`, `short_label`, `label`, `description`,
`group`, `Effect.name` …). `slug`, `_note`, `locale`, `condition`/`conditions`
(until D5/D54) and other non-locale strings carry no keyword. *Tests:* A1.
D-3. **Every reference field carries `x-reference: {"kinds":[…]}` whose `kinds`
equal that field's `ALLOWED_*` set.** For example `EntryPoint.world` →
`["world"]`, `Creature.faction` → `["faction"]`, `Placement.prefab` →
`["creature","item","prop"]` (after T167b), `DialogueBody::NpcLine.speaker` →
`["creature","placement"]`. The list is derived from the inventory, so no second
reference list exists. *Tests:* A1.

### D2 prop (T167b)
D-4. **`Prop` is a full document kind.** `crpg.prop/1` decodes and re-encodes
byte-for-byte; `ObjectKind::Prop` joins `ALL_KINDS` (19 variants);
`Placement.prefab` may reference a prop (`wrong_reference_kind` no longer fires
for a prop prefab); `generated_schemas` returns 24 files; `schema_versions`
returns 22 families. The `props/` layout family joins the shared `family`
predicate so `campaign_document_path` follows. *Tests:* B1, B2.

### D3 appearance (T167c)
D-5. **`model` is optional-missing on creature, item and prop.** Absence means
no authored model; a present `model` is a string checked by `asset_known`
(`validation.rs:1012`) and reported `missing_asset` at `/model` when absent from
`AssetsLock`. No version bump (D32c): every existing creature/item decodes and
re-encodes byte-for-byte. *Tests:* C1, C2.

### D5 quest moves (T167d)
D-6. **`QuestTransition` has only `target`.** `crpg.quest/2` rejects a
`condition` member (`deny_unknown_fields`); `walk_quest_completion`
(`validation.rs:2244`) walks `transition.target` unchanged. *Tests:* Q1.
D-7. **Migration `crpg.quest/1 → /2`.** Input: a `/1` quest whose transitions
carry `condition` (and one whose do not). Output: `crpg.quest/2` with every
`states[*].transitions[*].condition` key deleted and every other byte preserved;
the target ULID is untouched. Idempotence: `migrate_document` on a `/2` value is
a no-op (current version → no steps); running twice gives the same bytes.
Refusal: a future tag (`crpg.quest/3`) is `UnsupportedSchema`; a `/1` input whose
envelope is not an object/string is `Malformed` (existing `dispatch`,
`migrations/mod.rs:224`). *Tests:* Q2, Q3.
D-8. **R4(b) allowed-move invariant (declared).** After D5 the allowed moves are
exactly the quest's transitions. `quest_move_not_allowed` is declared with the
message and pointer in Errors; its emission (resolving an authored `ActionCall`
to source/target and checking the transition exists) is T054's (Reading 6). The
data-side reachability check (`quest_no_completion_path`) still fires on a quest
with no reachable terminal state. *Tests:* Q4 (the existing reachability test).

### D6 typed overrides (T167e)
D-9. **`Placement.overrides` is `BTreeMap<String, OverrideValue>`.** An empty
map serializes as `{}` and is byte-identical to the old form; a non-empty map
has object-relative pointer keys and plain (untagged) values. *Tests:* O1.
D-10. **Migration `crpg.placements/1 → /2`.** Input: a `/1` placements document
with `overrides: {}` (the real case) and, for the synthetic oracle, a non-empty
map `{"stats": {"type":"fixed","value":393216}}`. Output: `crpg.placements/2`
with `{}` unchanged, and the non-empty entry rewritten to
`{"/stats": 393216}` (envelope dropped). Idempotence: `/2` input is a no-op;
twice gives the same bytes. Refusal: `crpg.placements/3` → `UnsupportedSchema`.
*Tests:* O2, O3.
D-11. **Override validation.** `walk_placement_overrides` runs after the prefab
reference resolves (R rule, as `walk_ui`'s, `docs/architecture/crpg-data.md:398`).
Per placement whose `prefab` resolves to a creature/item/prop, and per override
`(pointer, value)`, in map order: (1) `pointer` names no field of the prefab
kind's shape → `unknown_override_field` at `/overrides/<pointer>`; (2) `value`'s
JSON shape does not match the field's schema → `override_type_mismatch` at
`/overrides/<pointer>`; (3) a reference-typed field whose `value` is an
`ObjectRef` is then checked through `check_ref` for
`dangling_reference`/`wrong_reference_kind` against that field's allowed kinds
(not `ALLOWED_OBJECT`). A dangling or wrong-kind prefab suppresses (1)–(3) for
that placement, as unresolved endpoints are never judged (`AGENTS.md:79`). One
finding per pointer, in the order above. *Tests:* O4, O5, O6.
D-12. **Inventory and introspection.** The override walk is a kind-resolved
`RefPolicy::OverrideValue` (Reading 4): `explain_object` still lists override
`ObjectRef` values as outbound edges at `/overrides/<pointer>`, but generic
`check_ref` skips them (they are resolved in `walk_placement_overrides`).
*Tests:* O7.

### D7 tags (T167f)
D-13. **`tags` on prop and placement, optional-missing.** `Prop.tags` and
`Placement.tags` decode `[]` on absence and re-encode empty lists away
(`skip_serializing_if = "Vec::is_empty"`); `Creature.tags`/`Item.tags` are
unchanged. A placement's effective tags (its own plus its prefab's) are a
consumer derivation, never stored. No version bump. *Tests:* T1.
D-14. **Trigger subject is unchanged here.** `Trigger` keeps its eleven variants
with no `subject` member; the subject half of D7 is T053's (Reading 7). *Tests:*
the existing `Trigger` unknown-field tests keep passing.

### Consumers that must keep working
D-15. **`crpgc` and the editor read through the unchanged surface.**
`generated_schemas` (forms, I4), `explain_object` (references, I5), `validate`
(Problems, I6), `read_document`/`write_document` and `migrate_document`
(`crpgc migrate`) all keep their signatures; `crpgc schema`'s stem list must
grow `prop` (24 files) — a T059/`crpg-cli` obligation, out of scope here but
named so it is not forgotten. The ten `campaigns/` placements (empty
`overrides`, no tags) load, validate to `[]`, and re-serialize byte-identically
through every part. *Tests:* the existing `round_trip`, `validation`, `loader`,
`campaign_index`, `pointer_edit`, `introspection`, `migration_coverage` suites,
plus `crpg-cli`'s `validate`/`migrate`, all green at the end of each part.

## Errors

New diagnostic codes only (appended to `DiagnosticCode`, `validation.rs:38`,
with `as_str` and a message in the existing table). No new `DataError` variant;
the migrations fail through the existing `UnsupportedSchema`/`Malformed`
(Reading 3).

| Code | `as_str` | Pointer | Message | Emitted by |
|---|---|---|---|---|
| `QuestMoveNotAllowed` | `quest_move_not_allowed` | the authored action | `quest move from <source> to <target> is not allowed` | T054 (declared in T167d) |
| `UnknownOverrideField` | `unknown_override_field` | `/overrides/<pointer>` | `unknown override field <pointer> for <kind>` | T167e |
| `OverrideTypeMismatch` | `override_type_mismatch` | `/overrides/<pointer>` | `override value for <pointer> does not match the field` | T167e |

`<pointer>` is RFC 6901-escaped (as `escape_segment`, `inventory.rs:80`).
Reference errors inside an override value reuse `DanglingReference` /
`WrongReferenceKind` with the existing messages and the same pointer. `model`
reuses `MissingAsset` (`missing_asset`) at `/model`.

## Tests

Exact values throughout; every case has a control that changes one input and
the opposite expectation. The two-keys writer authors
`schema_annotations.rs` and the migration oracles from this contract alone.

### T167a — `crates/crpg-data/tests/schema_annotations.rs`
- **A1 `annotations_are_exhaustive_and_closed`.** Call `generated_schemas()`,
  walk every leaf property of all 23 files, classify each as
  `{fixed-point, locale-key, reference(kinds), plain}`, and compare the whole
  `(file, pointer, class, keyword)` table against the checked-in expectation.
  Pinned values: `creature.schema.json` `/stats` (map value) is
  `x-fixed-point: true`; `/name` is `x-locale-key: true`; `/faction` is
  `x-reference: {"kinds":["faction"]}`; `/inventory` is
  `x-reference: {"kinds":["item"]}`. `faction.schema.json` `/relations/0/disposition`
  is plain (no keyword). *Control:* delete one keyword from the expectation →
  fail; add a synthetic field to the expectation not in the schema → fail.
  *Fails if:* an un-annotated fixed-point/locale/reference field is present (it
  classifies `plain` but the expectation says otherwise), or a keyword names a
  kind the inventory does not allow for that field.

### T167b — `crates/crpg-data/tests/*`
- **B1 `prop_round_trip`.** A `crpg.prop/1` document with id
  `0000000000000000000000000A`, slug `barrel`, name `prop.barrel` decodes and
  re-encodes byte-for-byte through `read_document`/`write_document`. *Control:*
  a `crpg.prop/1` with an unknown field `{"weight": 1}` → `Malformed`.
  *Fails if:* the prop is not indexed, or the schema count stays 23.
- **B2 `prop_is_a_prefab_target`.** A placement whose `prefab` is the prop's id
  validates with no `wrong_reference_kind`. *Control:* a placement whose
  `prefab` is a `ruleset` id → `wrong_reference_kind` naming "creature or item
  or prop". *Fails if:* `ALLOWED_CREATURE_ITEM` is not widened, or
  `ALL_KINDS` stays 18.

### T167c — `crates/crpg-data/tests/*`
- **C1 `model_optional_missing`.** A creature with no `model` and one with
  `"model": "assets/models/goblin.glb"` both decode; the absent one re-encodes
  without `model`. *Control:* `"model": null` reads as absent. *Fails if:*
  absence fails, or a present model is dropped.
- **C2 `model_checked_against_assets_lock`.** A campaign whose `assets.lock`
  lacks `assets/models/goblin.glb` validates a creature with that `model` to a
  single `missing_asset` at `/model`. *Control:* adding the key to `assets.lock`
  clears the finding. *Fails if:* the finding is missing, or fires for an
  absent `model`.

### T167d — `crates/crpg-data/tests/*` and `migration_coverage.rs`
- **Q1 `transition_rejects_condition`.** `{"schema":"crpg.quest/2","states":[…
  "transitions":[{"target":"…","condition":"x"}]}]}` → `Malformed`
  (`deny_unknown_fields`). *Control:* without `condition` → `Ok`. *Fails if:*
  the extra member is silently ignored.
- **Q2 `quest_migration_drops_condition`.** Input (in-memory `Value`):
  `{"schema":"crpg.quest/1","id":"0000000000000000000000000Q","slug":"q",
  "name":"q","entry":"0000000000000000000000000S","states":[{"id":"…0S",
  "name":"started","terminal":false,"on_enter":[],"transitions":[{"condition":
  "x","target":"0000000000000000000000000T"}]},{"id":"…0T","name":"done",
  "terminal":true,"on_enter":[],"transitions":[]}]}` →
  `crpg.quest/2`, `transitions` `[{"target":"0000000000000000000000000T"}]`,
  every other member byte-preserved. *Control:* a `/1` transition already
  without `condition` → the same target-only output (deleting an absent key is
  a no-op). *Fails if:* the target ULID is touched, or a `/1` without the field
  fails.
- **Q3 `quest_migration_idempotent_and_refusal`.** `migrate_document` on the Q2
  `/2` output returns the identical bytes; `"crpg.quest/3"` →
  `UnsupportedSchema` with the original tag; a non-object `{"schema":1}` →
  `Malformed`. *Fails if:* a second migration changes bytes, or a future tag is
  accepted.
- **Q4 `quest_reachability_kept`.** The existing
  `quest_no_completion_path` case (a quest whose terminal state is unreachable)
  still reports `quest_no_completion_path` at `/entry` after D5. *Fails if:*
  removing `condition` breaks the transition-target walk.

### T167e — `crates/crpg-data/tests/*` and `migration_coverage.rs`
- **O1 `override_empty_map_is_byte_identical`.** A placement with
  `"overrides": {}` re-encodes `{}` under the new type, and the ten
  `campaigns/` placements (all `{}`) are unchanged. *Control:* a non-empty
  override map round-trips its pointer/value pairs. *Fails if:* `{}` serializes
  differently, or the map order is not canonical.
- **O2 `override_migration_empty`.** `crpg.placements/1` with `"overrides": {}`
  → `crpg.placements/2`, `"overrides": {}`, nothing else changed (the real
  case). *Fails if:* the empty map is rewritten to anything but `{}`.
- **O3 `override_migration_unwraps`.** `crpg.placements/1` with
  `"overrides": {"stats": {"type":"fixed","value":393216}}` →
  `crpg.placements/2` with `"overrides": {"/stats": 393216}` (the tagged
  envelope dropped; 393216 is the raw fixed-point of 6). *Control:*
  `{"name":{"type":"text","value":"Grak"}}` → `{"/name": "Grak"}`. *Fails if:*
  the envelope survives, or the pointer key is not `/stats`.
- **O4 `override_unknown_field`.** A creature prefab (fields `id, slug, name,
  _note, stats, tags, faction, inventory, model`) with an override pointer
  `/nonesuch` → one `unknown_override_field` at `/overrides/nonesuch`.
  *Control:* `/stats/might` → no such finding. *Fails if:* an unknown pointer is
  accepted, or a known pointer is reported.
- **O5 `override_type_mismatch`.** Override `/stats/might` (fixed-point, raw
  `i32`) with `"text"` value → `override_type_mismatch` at
  `/overrides/stats/might`. *Control:* the value `393216` → no finding. *Fails
  if:* a string is accepted for a fixed-point field, or the integer is refused.
- **O6 `override_reference_kind`.** Override `/faction` (kind `faction`) with an
  `item` ULID → `wrong_reference_kind` at `/overrides/faction`; with a missing
  ULID → `dangling_reference`. *Control:* a `faction` ULID → no finding. *Fails
  if:* the kind is not checked against `faction`, or `ALLOWED_OBJECT` is still
  applied.
- **O7 `override_introspection_edge`.** `explain_object` of the placement lists
  the override's `ObjectRef` as an outbound edge at `/overrides/faction`, and
  generic `check_ref` does not double-report it. *Fails if:* the edge is lost,
  or reported twice (once generic, once resolved).

### T167f — `crates/crpg-data/tests/*`
- **T1 `tags_optional_missing`.** A prop and a placement with no `tags` decode
  as `[]` and re-encode without `tags`; with `"tags": ["Wolfpack"]` they keep
  the list in authored order. *Control:* `"tags": []` re-encodes without the
  field. *Fails if:* absence fails, or `[]` is kept when it should be dropped.

## What must not change

- **Re-baseline surface, per part (the only schemas/fixtures any part rewrites):**
  a → all 23 `schemas/*.schema.json` (keyword-only); b → adds
  `schemas/prop.schema.json`; c → `schemas/{creature,item,prop}.schema.json`; d →
  `schemas/quest.schema.json` + `migrations.json` + `migration_v1/expected.json` +
  `migration_steps/crpg.quest/1-to-2.json`; e → `schemas/{placements,placement}.schema.json`
  + `migrations.json` + `migration_v1/expected.json` +
  `migration_steps/crpg.placements/1-to-2.json`; f → `schemas/{prop,placements,placement}.schema.json`.
- **Byte-stable and untouched by every part:** the `one_area_one_creature` and
  `broken_references` fixtures and their 15-diagnostic snapshot
  (`crates/crpg-data/tests/fixtures/`), the three-root `expected.json` gate
  manifest for T011b, the `migration_v1/campaign` root and its existing item/
  ruleset/ability keys, the canonical `rulesets/{minimal-d6,srd-lite}/` sources
  and their `combat_basic`/`combat_srd` campaign copies, every
  `campaigns/**/placements.json` (ten placements, empty `overrides`, no `tags`),
  and all existing `crpg-data` test binaries not named below.
- **Every line of** `crpg-core`, `crpg-rules`, `crpg-sim` (except
  `crates/crpg-sim/tests/combat.rs:432`, T167e's named typed-setter edit),
  `crpg-nav`, `crpg-net`, `crpg-server`, `crpg-ai`, `tools/lint/*`,
  `crpg-contracts`, `rust-toolchain.toml`.
- **`crates/crpg-edit`** production code is untouched; only its four test files
  (`tests/{commands,command_sequences,mvp_authoring,save}.rs`) change their
  non-empty typed `overrides` to `OverrideValue` in T167e.
- The existing `#![forbid(unsafe_code)]` root, the `no-float`/`no-f64`/hash
  bans (crpg-data is outside the determinism lint's crate list,
  `tools/lint/determinism.py:67`, but keeps its own AGENTS.md rules), and the
  `ALLOWED` dependency row for `crpg-data` (core only, no dev-dependencies,
  `tools/lint/deps.py:48`).

## Dependency edges

No new crate and no new external dependency. `crpg-data` still depends only on
`crpg-core` for normal/dev/build targets (`tools/lint/deps.py:48`); schemars,
serde, serde_json, semver and blake3 remain the approved external set
(`crates/crpg-data/AGENTS.md:110`). No `ALLOWED` change.

## Out of scope

- **T063 terrain** (D4) and its one-stroke-per-undo cap.
- **T053 event interpreter** — the `Trigger` subject variant, E2(b)'s storage
  decision, and every runtime meaning of tags/subjects (Reading 7).
- **T054 quest/dialogue engine** — the "set quest to state" action vocabulary,
  the emission of `quest_move_not_allowed`, and typed dialogue conditions (E3).
- **The editor UI** (`apps/editor`, `crpg-godot`): forms, the placements panel,
  Problems, explorer — they consume this crate's outputs but change nothing here.
- **T059/`crpg-cli`** — `crpgc schema` stems (W6), `crpgc apply`, `new campaign`;
  the `prop` stem growth is named as a consumer obligation, not done here.
- **The portrait reference** ("when T057 needs it",
  `docs/adr/0038-authoring-ux.md:463`).
- Any crate other than `crpg-data` (and T167e's named `crpg-edit`/`crpg-sim`
  test-setter edits, Reading 5).

## Open questions

1. **Emission mechanism for D1 keywords on already-surrogated fixed-point
   fields.** `Creature.stats` already uses `#[schemars(with = "BTreeMap<String,
   i32>")]`; `with` and `schema_with` conflict on one field, so the
   fixed-point helper must reproduce the `with` type plus `x-fixed-point`.
   *Recommend:* a `#[schemars(schema_with = "crate::schema::fixed_map")]`-style
   helper that emits `{type:"object", additionalProperties:{type:"integer",
   format:"int32", minimum:-2147483648, maximum:2147483647, x-fixed-point:true}}`;
   flag if schemars 1.x forbids composing `with` and an extension, in which case
   the keyword is added by a post-pass in `root()` keyed by a marker. The
   architect should confirm the schemars 1.x attribute before the final
   contract.

2. **The D3 field name.** D3 says "model asset reference" and A1's asset class
   is `model`, but F16's gesture writes `/appearance`
   (`docs/adr/0038-authoring-ux.md:560`). *Recommend:* `model`, matching D3/A1;
   rename the flow's `/appearance` reference to `/model` in the final contract.

3. **The untyped `overrides` map's key convention** was never exercised by real
   content (all ten placements are empty). The D6 migration maps old key `k` to
   pointer `/k`; if the old keys were already full pointers or dotted paths,
   this is wrong. *Recommend:* confirm from history that keys were bare field
   names; if not, the migration maps them verbatim and the synthetic oracle
   records the actual convention.

4. **Whether `OverrideValue` should reuse `DataValue`'s variants** (dropping the
   envelope) versus a separate enum. *Recommend:* a separate `OverrideValue` so
   `DataValue`'s `type`/`value` wire (used by var defaults, branch cases, script
   args) is untouched and the override value is genuinely plain.

5. **Should `QuestMoveNotAllowed` be declared in T167d at all**, given it is
   emitted by T054? *Recommend:* yes (declare/emit split as T142a/b); if the
   architect prefers the code to live wholly in T054, move it out of T167d and
   keep only the data-side reachability.

## Agent log

- 2026-12-01 (UTC) · deepseek-v4-pro + T167 draft a · Wrote the blind contract draft for T167: six serial S-set parts (D1 annotations, D2 prop, D3 appearance, D5 quest moves, D6 typed overrides, D7 tags) with the three `x-` schema keywords, a closed U-D1-1 walk, exactly two version bumps (`crpg.quest/2`, `crpg.placements/2`), a plain `OverrideValue` representation, and the trigger-subject half deferred to T053.
