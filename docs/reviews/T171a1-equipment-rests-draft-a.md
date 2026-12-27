# T171a1 equipment and rests — contract draft A

> Blind draft, slot 4, doc-only. Base `mgr/session-157-batch`. Written from
> `docs/reviews/F2-equipment-rests-facts.md` (facts; base `c88399bc`),
> `docs/reviews/F2-rest-kinds-research.md`, ADR-0039 GD5/GD7/GD9/GD10/GD12,
> A1.1/A1.6/A1.8, rows 8.1–8.8 and A.1–A.5, and the code cited below.
> `crpg-data` only; no run time. `T171a1` settles equipment and rests.

## Readings

1. **Scope.** Data shapes, read-time rules, cross-document validation and
   schemas for conditions, effect lifetimes, equipment, item costs, item stats
   in expressions, rests and the `equip.*`/`rest.take` signatures. F3
   (`crpg-sim`) reads them later. T171a2 owns grants/choices/prerequisites and
   creation/progression; T171a3 owns combat extras.
2. **Conditions.** One closed shape, `ConditionWire`, covers tag and stat
   conditions. `HasTag`/`Not`/`All`/`Any` map 1:1 to `crpg-rules`'
   `ConditionExpr` (`crates/crpg-rules/src/modifier.rs:97-106`); `Stat` is the
   one addition (`ConditionExpr` has no stat variant). Limits mirror the rules
   kernel (`MAX_CONDITION_NODES` 256, `MAX_CONDITION_DEPTH` 32,
   `crates/crpg-rules/AGENTS.md` limits). Used in this part only on
   `EffectModifierWire.condition` and `RestKindWire.condition`.
3. **Effect lifetime.** `Effect.duration_rounds: u32` stays required and keeps
   its type and byte encoding (`crates/crpg-data/src/combat.rs:360-361`); the
   optional-missing `lifetime` says `permanent`, `while_equipped` or
   `until_rest`. Absent `lifetime` is today's rounds behaviour
   (`duration_rounds >= 1`); a non-round lifetime requires `duration_rounds: 0`
   (no round lifetime). Existing documents have no `lifetime`, so they decode
   and re-encode byte for byte and `crpg-sim`'s reader
   (`crates/crpg-sim/src/combat/start.rs:496`) still rejects 0 until F3.
   `until_rest` serves the research note's point 8.
4. **Equipment.** Slots live on `Ruleset.equipment` (symbolic `tag`, display
   `name`, optional `layers >= 1` guard for row 8.5). An item declares an
   optional `equip` block: `slot_tags` it fits, `hands` 1 or 2 (either hand =
   one slot tag with two hand slots; two-handed = `hands: 2`), optional `layer`,
   while-equipped `effects` and granted `abilities`. Items are ruleset-neutral
   prefabs, so slot tags are symbolic strings and are not cross-checked against
   one ruleset. Starting equipment on a creature is **not** authored here:
   `Creature.inventory` stays as today (`document.rs:163-165`), equipment is
   F3 runtime (A1.10 v6) and creation loadouts belong to T171a2.
5. **Item instance (GD9).** No new document. A prefab is the `Item`; an
   instance delta carries only changes (`stats` overrides, `charges_remaining`);
   an unchanged instance stores no delta. The wire shape is F3/F5's (not a
   campaign document, no schema file); `Item.max_charges` and consume/charge
   costs are data here.
6. **Item as ability cost.** `AbilityCost` (`combat.rs:257-267`) is left
   unchanged because it is a pool-pair and is `Copy`; the smallest addition is
   an optional-missing sibling `Ability.item_costs`, each entry selecting an
   item by id or tag, an `amount >= 1`, and mode `consume` or `charge`.
7. **Item stats in expressions.** `ExprWire` (`combat.rs:128-175`) gains the
   additive variant `item_stat` (a new variant is D32c-additive, T136b): sum of
   the named declared stat across `carried` or `equipped` items (row 8.2).
8. **Rests.** `RestId` (`combat.rs:203-208`) stays an opaque ULID on the wire;
   `Ruleset.rests: Option<Vec<RestKindWire>>` declares the ruleset's rest kinds
   by that ULID. `RefreshWire::OnRest(RestId)` then resolves against the
   owning ruleset's `rests` when present; with `rests` absent, today's
   unvalidated behaviour is kept. The campaign clock unit is the **game
   minute** (`CAMPAIGN_CLOCK_MINUTE`): GD10's campaign-scope counter only;
   rest never advances the encounter timeline or encounter action economy
   (GD12). Rest pool costs use the existing `AbilityCost` shape.
9. **Operation signatures.** Engine operations stay in `crpg-sim`'s built-in
   table (`crates/crpg-sim/src/operation/builtins.rs:193`), as `rest.take` is
   today (`:223-238`), **not** in `crpg.actions/1`: that document is a
   package's own namespace and rejects engine namespaces
   (`crates/crpg-data/src/actions.rs:105-109`). Signatures: `equip.item`,
   `equip.unequip`, and `rest.take` with optional `units`. `equip` joins
   `ENGINE_NAMESPACES` (`crates/crpg-data/src/ir.rs:312-315`).
10. **Where the data lives.** Every addition is an optional-missing field at a
    current tag (D32c, `crates/crpg-data/AGENTS.md:55-60`) or an additive enum
    variant; **no new document family**. No identity, cross-document reference
    or size needs a family: slots and rest kinds are scoped to one ruleset,
    rest ids are referenced only by that ruleset's pools and other rest kinds,
    and items/effects/abilities already have identities. Cost: regenerate five
    existing schemas, extend `EXPECTED`/representative literals, add
    `not_executed` rows; family/schema counts stay 23/25 (no ~20-file count
    sweep, no loader/index/digest/edit-recipe arm). Item references are added to
    the one private reference inventory (`inventory.rs`) as every typed field is.
11. **Overrides.** `tests/placement_overrides.rs:736`
    (`override_table_covers_prefab_fields`) forces every new `Item` property to
    join `inventory::override_field`; `Item.equip` joins as a map field and
    `Item.max_charges` as a positive-count field. `Creature` gains no field
    (Reading 4).
12. **Parts and order.** Three tasks, one worker run each, one batch:
    (a) `T171a1a` — `ConditionWire`, effect lifetime/condition, `Item.equip`,
    `Item.max_charges`, `Ruleset.equipment`, `Ability.item_costs`,
    `ExprWire::ItemStat`, read-time rules, inventory references, overrides,
    `equip` namespace, schemas, tests B-1..B-9/B-13/B-16..B-19; (b) `T171a1b` —
    `RestKindWire` and rest validation, `OnRest` resolution, new codes,
    `not_executed` rows, tests B-10..B-12/B-14/B-15; (c) `T171a1c` — mechanical
    `field: None` literal updates in other crates (see "What must not change"),
    docs, and the two-ruleset fixtures. They merge together. No runtime work.

## Interface

New public module `equipment` (re-exported at the crate root), plus changes in
`combat.rs` and `document.rs`. Every new enum is adjacent `type`/`value`,
snake_case, with hand-written `Deserialize` enforcing exact keys per variant
(the crate trap, `crates/crpg-data/AGENTS.md:77-82`); `Serialize`/`JsonSchema`
stay derived. All new fields are optional-missing
`#[serde(default, skip_serializing_if = "Option::is_none")]` and schema
optional (not `required`).

```rust
// crates/crpg-data/src/equipment.rs (new; pub mod equipment; pub use equipment::*;)

pub const MAX_CONDITION_NODES: usize = 256; // mirrors crpg-rules
pub const MAX_CONDITION_DEPTH: usize = 32;  // mirrors crpg-rules
pub const MAX_EQUIP_LAYERS: u32 = 16;
pub const CAMPAIGN_CLOCK_UNIT: &str = "minute"; // GD10 game minutes

/// Closed tag/stat condition (A1.8, A4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum ConditionWire {
    /// {"type":"has_tag","value":"<tag>"} -> ConditionExpr::HasTag.
    HasTag(String),
    /// {"type":"stat","value":{"stat":"<name>","op":"ge","value":<StatValueWire>}}
    /// The one addition; read through the rules view (A1.8).
    Stat { stat: String, op: CompareOpWire, value: StatValueWire },
    /// {"type":"not","value":<condition>}.
    Not { condition: Box<ConditionWire> },
    /// {"type":"all","value":[<condition>,...]} (empty is true).
    All { conditions: Vec<ConditionWire> },
    /// {"type":"any","value":[<condition>,...]} (empty is false).
    Any { conditions: Vec<ConditionWire> },
}

/// Plain snake_case string enum, hand-written Deserialize: lt/le/eq/ne/ge/gt.
pub enum CompareOpWire { Lt, Le, Eq, Ne, Ge, Gt }

/// Plain string enum, hand-written Deserialize: permanent/while_equipped/until_rest.
pub enum EffectLifetimeWire { Permanent, WhileEquipped, UntilRest }

/// Plain string enum, hand-written Deserialize: carried/equipped.
pub enum ItemScopeWire { Carried, Equipped }

/// Ruleset slot list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RulesetEquipmentWire {
    /// Nonempty, at most one per tag.
    pub slots: Vec<EquipSlotWire>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EquipSlotWire {
    /// Symbolic slot tag, `is_id_part` grammar, unique in the list.
    pub tag: String,
    /// Locale key for the slot name.
    #[schemars(extend("x-locale-key" = true))]
    pub name: String,
    /// Items this slot holds; absent means 1; 1..=MAX_EQUIP_LAYERS.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layers: Option<u32>,
}

/// Item's equip block.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ItemEquipWire {
    /// Slot tags it fits: nonempty, unique, each `is_id_part`.
    pub slot_tags: Vec<String>,
    /// Slots occupied at once: 1 or 2; absent means 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hands: Option<u32>,
    /// 0-based layer index; absent means any; 0..=MAX_EQUIP_LAYERS-1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layer: Option<u32>,
    /// While-equipped Effect ids (distinct), typed ref ALLOWED_EFFECT.
    #[schemars(with = "Vec<crate::schema::UlidText>")]
    #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_EFFECT)))]
    pub effects: Vec<Ulid>,
    /// Granted Ability ids (distinct), typed ref ALLOWED_ABILITY.
    #[schemars(with = "Vec<crate::schema::UlidText>")]
    #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_ABILITY)))]
    pub abilities: Vec<Ulid>,
}

/// Ability item-cost entry (sibling of cost/extra_costs).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AbilityItemCostWire {
    pub selector: ItemSelectorWire,
    pub amount: u32, // >= 1
    pub mode: ItemCostModeWire,
}
/// {"type":"item","value":"<ulid>"} | {"type":"tag","value":"<tag>"}.
pub enum ItemSelectorWire { Item(Ulid), Tag(String) }
/// Plain string enum, hand-written Deserialize: consume/charge.
pub enum ItemCostModeWire { Consume, Charge }

/// GD9 instance delta wire (F3/F5; not a document, no schema, no tag).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ItemInstanceDeltaWire {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub stats: BTreeMap<String, Fx16_16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub charges_remaining: Option<u32>,
}

/// Declared rest kind inside a ruleset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestKindWire {
    #[schemars(with = "crate::schema::UlidText")]
    pub id: Ulid,             // RestId identity, unique in Ruleset.rests
    pub slug: String,         // nonempty
    #[schemars(extend("x-locale-key" = true))]
    pub name: String,         // nonempty
    #[serde(rename = "_note", default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Campaign-clock cost in game minutes (GD10, GD12).
    pub clock: RestClockWire,
    /// Pool cost (research 5), unique pools, amount >= 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost: Option<Vec<AbilityCost>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recovery: Option<Vec<RestRecoveryWire>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item_cost: Option<RestItemCostWire>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub condition: Option<ConditionWire>,
    /// Effects attached on rest, typed ref ALLOWED_EFFECT.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<Vec<crate::schema::UlidText>>")]
    #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_EFFECT)))]
    pub grants: Option<Vec<Ulid>>,
    /// Effects a rest removes, typed ref ALLOWED_EFFECT.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<Vec<crate::schema::UlidText>>")]
    #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_EFFECT)))]
    pub removes: Option<Vec<Ulid>>,
    /// Rest kinds this one also gives (local rest ids).
    #[schemars(with = "Option<Vec<crate::schema::UlidText>>")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub includes: Option<Vec<Ulid>>,
}
/// {"type":"fixed","value":480} | {"type":"chosen","value":
/// {"unit_minutes":360,"min_units":1,"max_units":8}} — minutes game time.
pub enum RestClockWire { Fixed(u32), Chosen(RestChosenClockWire) }
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestChosenClockWire {
    pub unit_minutes: u32, // >= 1
    pub min_units: u32,    // >= 1
    pub max_units: u32,    // >= min_units
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestRecoveryWire {
    pub target: RestRecoveryTargetWire,
    pub amount: RecoveryAmountWire,
}
/// {"type":"pool","value":{"pool":"<ulid>"}} | {"type":"stat","value":{"stat":"health"}}.
pub enum RestRecoveryTargetWire { Pool { pool: Ulid }, Stat { stat: String } }
/// {"type":"full"} | {"type":"fixed","value":5} | {"type":"stat","value":"healing_rate"}.
pub enum RecoveryAmountWire { Full, Fixed(u32), Stat(String) }
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestItemCostWire {
    pub selector: ItemSelectorWire,
    pub amount: u32, // >= 1
    pub mode: ItemCostModeWire,
    /// Absent means Refused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_missing: Option<RestMissingWire>,
}
/// {"type":"refused"} | {"type":"fallback","value":"<rest ulid>"}.
pub enum RestMissingWire { Refused, Fallback(Ulid) }
```

Changed types (all new fields optional-missing, appended last, `skip` when
`None`):

```rust
// combat.rs
Effect { /* unchanged */ pub duration_rounds: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lifetime: Option<EffectLifetimeWire> }
EffectModifierWire { /* unchanged */ pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub condition: Option<ConditionWire> }
Ability { /* unchanged, last */ 
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item_costs: Option<Vec<AbilityItemCostWire>> }
ExprWire { /* existing variants */,
    /// {"type":"item_stat","value":{"stat":"weight","scope":"carried"}}
    ItemStat { stat: String, scope: ItemScopeWire } }
// document.rs
Item { /* unchanged, last */ 
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub equip: Option<ItemEquipWire>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_charges: Option<u32> }
Ruleset { /* unchanged, last */
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub equipment: Option<RulesetEquipmentWire>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rests: Option<Vec<RestKindWire>> }
```

Operation signatures (specified here for F3's `builtin_table`, builtins.rs:193;
no `crpg.actions/1` entry): `equip.item` — actor is a creature record, target
`Forbidden`, args `item: ObjectRef` required (Item id in the actor's inventory),
`slot: Text` optional (slot tag; absent means F3 picks the first fitting free
slot); `equip.unequip` — target `Forbidden`, args `item: ObjectRef` required;
`rest.take` — target `Forbidden` (unchanged), args `rest: ObjectRef` required,
`units: Integer` optional (the chosen count for `RestClockWire::Chosen`; absent
or refused on `Fixed` as F3 decides). `equip` joins `ENGINE_NAMESPACES` sorted
between `"dialogue"` and `"item"` (`ir.rs:312-315`).

## Behaviour

- **B-1 Conditions.** `ConditionWire` has the five variants above; hand-written
  exact keys; unknown variant or extra key is `Malformed`. Empty `All` true,
  empty `Any` false (matches `modifier.rs:93-95`).
- **B-2 Condition limits.** After iterative counting, nodes `<= 256` and depth
  `<= 32` (root = depth 1) per condition tree, checked before recursion;
  crossing either is `Malformed`.
- **B-3 Effect lifetime.** `duration_rounds` is still required `u32`. With
  `lifetime` absent, `duration_rounds >= 1` (today's message). With `lifetime`
  present (`permanent`, `while_equipped`, `until_rest`), `duration_rounds` must
  be `0`; otherwise `Malformed`. Unknown lifetime spelling is `Malformed`.
- **B-4 Effect condition.** `EffectModifierWire.condition` is optional;
  absent is true (today). Present it obeys B-1/B-2.
- **B-5 Ruleset equipment.** `equipment.slots` nonempty; `tag` unique and
  `is_id_part`; `name` nonempty; `layers` 1..=`MAX_EQUIP_LAYERS` when present.
- **B-6 Item equip.** `slot_tags` nonempty, unique, each `is_id_part`; `hands`
  1 or 2 when present; `layer` `<= 15` when present; `effects` and `abilities`
  distinct ids. `max_charges >= 1` when present.
- **B-7 Item costs.** `Ability.item_costs`, when present, is nonempty; each
  `amount >= 1`; `Item` selector has the `Item`/`Tag` form, `Tag` nonempty;
  `mode` is `consume` or `charge`. The read-time "ability must spend something"
  rule accepts `cost > 0` or nonempty `extra_costs` or nonempty `item_costs`
  (message unchanged when all are empty, `combat.rs:1722-1726`).
- **B-8 Item stat expression.** `ExprWire::ItemStat.stat` must name a declared
  `Int` or `Fixed` stat of that ruleset (same rule as `ExprWire::Stat`); it
  counts as one node in the existing expression node/depth walk; its expression
  kind is that stat's kind so derived kind checks are unchanged; `scope` is
  `carried` or `equipped`.
- **B-9 Rest kinds (single-document).** `rests` ids unique ULIDs; `slug`/`name`
  nonempty; `clock` valid (fixed any u32 minutes; chosen `unit_minutes >= 1`,
  `min_units >= 1`, `max_units >= min_units`); `cost` amounts `>= 1` with
  unique pool ids; each recovery target stat nonempty, fixed amount any u32;
  `item_cost` amount `>= 1`; `condition` obeys B-1/B-2 and its `Stat` names
  must be declared in this ruleset; every `includes` and `on_missing.fallback`
  id names a rest in the same `rests` list, not itself; the directed graph of
  `includes` and fallback edges is acyclic; `grants`/`removes` lists distinct.
- **B-10 RestId resolution.** When a ruleset has `rests: Some`, every pool
  `refresh: OnRest(id)` must name one of its rest ids (`unknown_rest`); when
  `rests` is absent, no finding (today's behaviour).
- **B-11 Cross-document findings.** Typed references use the one inventory
  (`dangling_reference`/`wrong_reference_kind`) for `Item.equip.effects`,
  `Item.equip.abilities`, `Ability.item_costs[*].selector` `Item` variant,
  `RestKindWire.grants`/`removes`, `RestKindWire.item_cost.selector`
  `Item` variant. New `equipped_effect_lifetime` fires for an item effect whose
  `lifetime` is not `while_equipped`. Rest cost/recovery pools resolve against
  the owning ruleset (`unknown_pool`, `invalid_cost` over pool max); recovery
  stats and `RecoveryAmountWire::Stat` names must be declared
  (`unknown_stat`; amount stat must be a non-health `Int`).
- **B-12 Item overrides.** `override_field` accepts `Item /equip` as a map and
  `Item /max_charges` as a positive integer, so the coverage test passes and
  mismatch messages name the expected words ("object", "positive integer").
- **B-13 `equip` namespace.** `ENGINE_NAMESPACES` includes `"equip"` in sorted
  order; `is_engine_namespace("equip")` is true; an actions document with
  namespace `"equip"` is `Malformed` (existing engine-namespace message).
- **B-14 New `not_executed` rows.** The seven rows in "What must not change"
  are appended to `NOT_EXECUTED` (34 → 41); absent fields produce none.
- **B-15 Compatibility.** Existing documents decode to the same values and
  re-encode byte for byte; shipped campaigns and fixtures keep their findings
  except new warnings only where a new field is present (none shipped).
- **B-16 Schemas.** Count stays 25 files / 23 families; `creature`, `item`,
  `ruleset`, `ability`, `effect` schemas regenerate with the new optional
  properties and defs; no function file changes; `effect` still requires
  `duration_rounds`.
- **B-17 Closed placement.** Only `EffectModifierWire` and `RestKindWire`
  carry `ConditionWire`; no other existing document gains a condition field.
- **B-18 Two rulesets.** The example documents in both shapes read to zero
  `validate` findings and zero errors; the classless one needs no level/class.
- **B-19 Instance delta.** `ItemInstanceDeltaWire` with no fields serializes
  as `{}` and is not a `Document` variant; no tag/schema is added.

## Validation

Read-time, first failure wins, returned as `DataError::Malformed` at the
document path (diagnostic code `malformed`, message names the kind):
all rules B-1..B-9 above. Cross-document in `validate` (one finding per
pointer, sorted as today): typed references via the private inventory
(`inventory.rs` reference list and `walk_combat`/new `walk_equipment_rests`);
`equipped_effect_lifetime`; `unknown_rest`; `unknown_pool`, `invalid_cost`,
`unknown_stat` reused for rest costs/recovery. Appended after
`UnsupportedVariableScope` (`validation.rs:157`), with `as_str` rows after
`:222`: `EquippedEffectLifetime` (`equipped_effect_lifetime`, Error) and
`UnknownRest` (`unknown_rest`, Error).

## Example documents

(i) `srd-lite` (levels/classes/spell slots per rest) — ruleset excerpt with
slots and two rest kinds; long rest includes short, a short-rest-use pool is
refreshed only by the long rest, and `spell_slots` is an `on_rest` pool:

```json
{"schema":"crpg.ruleset/2","id":"00000000000000000000000016","slug":"srd-lite","name":"fixture.srd-lite",
 "package":"srd-lite","version":"0.1.0","health_stat":"health",
 "stats":[{"name":"might","kind":"int"},{"name":"guile","kind":"int"},{"name":"resolve","kind":"int"},{"name":"ward","kind":"int"},{"name":"health","kind":"int"},{"name":"spell_slots","kind":"int"}],
 "attributes":["might","guile","resolve"],
 "pools":[{"id":"0000000000000000000000001E","max":1,"refresh":{"type":"on_turn_start"}},
          {"id":"0000000000000000000000001F","max":2,"refresh":{"type":"on_round_start"}},
          {"id":"00000000000000000000000020","max":3,"refresh":{"type":"on_rest","value":"00000000000000000000000031"}},
          {"id":"00000000000000000000000032","max":2,"refresh":{"type":"on_rest","value":"00000000000000000000000031"}}],
 "abilities":["00000000000000000000000017","00000000000000000000000018"],
 "equipment":{"slots":[{"tag":"hand","name":"ui.slot.hand"},{"tag":"hand","name":"ui.slot.hand.off"},{"tag":"body","name":"ui.slot.body","layers":2}]},
 "rests":[
  {"id":"00000000000000000000000030","slug":"short-rest","name":"ui.rest.short","clock":{"type":"fixed","value":60},
   "cost":[{"pool":"00000000000000000000000032","amount":1}],
   "recovery":[{"target":{"type":"pool","value":{"pool":"0000000000000000000000001F"}},"amount":{"type":"full"}}],
   "condition":{"type":"has_tag","value":"safe"}},
  {"id":"00000000000000000000000031","slug":"long-rest","name":"ui.rest.long","clock":{"type":"fixed","value":480},
   "includes":["00000000000000000000000030"],
   "recovery":[{"target":{"type":"stat","value":{"stat":"health"}},"amount":{"type":"full"}}],
   "grants":["00000000000000000000000040"]}]}
```

Item with while-equipped effect and granted ability; the effect uses `lifetime`:

```json
{"schema":"crpg.item/2","id":"00000000000000000000000041","slug":"longsword","name":"ui.item.longsword",
 "stats":{"weight":196608},"tags":["weapon","two_handed"],
 "equip":{"slot_tags":["hand"],"hands":2,"effects":["00000000000000000000000040"],"abilities":["00000000000000000000000017"]}}
{"schema":"crpg.effect/1","id":"00000000000000000000000040","slug":"flaming-blade","name":"ui.effect.flaming",
 "aim":{"type":"slf"},"mod_type":"focus","policy":{"type":"stack_all"},
 "modifiers":[{"id":"00000000000000000000000042","target":{"type":"stat","value":{"stat":"might"}},"op":{"type":"add"},"value":1,"priority":0,"name":null,"condition":{"type":"has_tag","value":"raging"}}],
 "duration_rounds":0,"lifetime":"while_equipped"}
```

(ii) Classless percentile/action-point/point-buy/perk ruleset (T109 shape): no
levels, classes or spell slots; percentile skills are `Int` stats, action
points are a pool, weight is a derived stat over carried item stats, a short
breather refills action points and costs its own limited pool, a long sleep
heals by the `healing_rate` stat, needs food by tag with a poorer fallback kind:

```json
{"schema":"crpg.ruleset/2","id":"00000000000000000000000050","slug":"t109","name":"ui.ruleset.t109",
 "package":"t109","version":"0.1.0","health_stat":"health",
 "stats":[{"name":"body","kind":"int"},{"name":"reflex","kind":"int"},{"name":"mind","kind":"int"},
          {"name":"healing_rate","kind":"int"},{"name":"health","kind":"int"},{"name":"weight","kind":"fixed","derived":{"type":"item_stat","value":{"stat":"weight","scope":"carried"}}}],
 "attributes":["body","reflex","mind"],
 "pools":[{"id":"00000000000000000000000051","max":6,"refresh":{"type":"on_rest","value":"00000000000000000000000060"}},
          {"id":"00000000000000000000000052","max":3,"refresh":{"type":"on_rest","value":"00000000000000000000000061"}}],
 "abilities":["00000000000000000000000053"],
 "equipment":{"slots":[{"tag":"hand","name":"ui.slot.hand"},{"tag":"hand","name":"ui.slot.hand.off"},{"tag":"body","name":"ui.slot.body","layers":3},{"tag":"head","name":"ui.slot.head"}]},
 "rests":[
  {"id":"00000000000000000000000060","slug":"breather","name":"ui.rest.breather",
   "clock":{"type":"chosen","value":{"unit_minutes":10,"min_units":1,"max_units":6}},
   "cost":[{"pool":"00000000000000000000000052","amount":1}],
   "recovery":[{"target":{"type":"pool","value":{"pool":"00000000000000000000000051"}},"amount":{"type":"full"}}]},
  {"id":"00000000000000000000000061","slug":"sleep","name":"ui.rest.sleep","clock":{"type":"fixed","value":480},
   "recovery":[{"target":{"type":"stat","value":{"stat":"health"}},"amount":{"type":"stat","value":"healing_rate"}}],
   "item_cost":{"selector":{"type":"tag","value":"food"},"amount":1,"mode":"consume","on_missing":{"type":"fallback","value":"00000000000000000000000062"}},
   "removes":["00000000000000000000000063"]},
  {"id":"00000000000000000000000062","slug":"poor-sleep","name":"ui.rest.poor_sleep","clock":{"type":"fixed","value":240}}]}
```

Ability item-cost fragment (pool `cost`/`extra_costs` stay as today):
`{"item_costs":[{"selector":{"type":"tag","value":"grenade"},"amount":1,"mode":"consume"}]}`
with `"cost":0` and `"extra_costs":[]`.

Range-table rows this part names, one line each:
- 8.1 Equipment slots: said by `Ruleset.equipment` + `Item.equip.slot_tags`/`hands`; F3 runs equip.
- 8.2 Weight/encumbrance: said by `ExprWire::ItemStat` (`carried` sum); F3 evaluates.
- 8.3 Durability/repair (tier 3): `ItemInstanceDeltaWire.stats` + hooks; hooks left to later.
- 8.4 Containers/shared stash: left to plan T076/M8; no shape here.
- 8.5 Per-zone armour/layered clothing: guarded by slot `layers > 1` and item `layer`; damage routing is T171a3.
- 8.6 Grid inventory (tier 3): left to later; item size may use existing `Item.stats`.
- 8.7 Items granting abilities: said by `ItemEquipWire.abilities`; F3 grants.
- 8.8 Item use/consume/combine: consume/charges said by `Ability.item_costs`, `Item.max_charges`, delta; combining left to hooks.
- A.2 Rests/per-rest pools: `RestKindWire` + `OnRest` resolution; F3 refreshes.
- A.4 Conditions read tags: `ConditionWire` in effect modifiers and rests; F3 reads via A1.8 view.
- A.5 Permanent/while-equipped effects: `Effect.lifetime`; F3 applies.
- 11.1 Food/water/sleep: rest item-cost tag + clock; schedules/survival later (F17/F4).
- GD10/GD12: `RestClockWire` advances only the campaign clock in game minutes; encounter timeline untouched (rest refused in encounter, `builtins.rs:142-144`).
- GD9: `Item.max_charges` + delta; unchanged instance stores no delta.

## Tests

File `crates/crpg-data/tests/equipment_rests.rs` (new; implementer), plus the
two-ruleset fixtures there. Each B item has a named test here; a wrong shape or
branch fails it.

- `condition_shape_and_exact_keys` (B-1): each of five variants round-trips; extra key, missing `value`, unknown type are `Malformed`; empty All/Any stay.
- `condition_node_and_depth_limits` (B-2): 256-node/32-deep accepted; 257-node and 33-deep `Malformed`; each in effect modifier and rest condition.
- `effect_lifetime_rules` (B-3): absent+1 ok, absent+0 today's message; `while_equipped`+0, `permanent`+0, `until_rest`+0 ok; `permanent`+1 `Malformed`; `"forever"` `Malformed`.
- `effect_modifier_condition_round_trip` (B-4): modifier with/without condition; old `{"duration_rounds":2}` JSON unchanged bytes.
- `ruleset_equipment_rules` (B-5): slots ok; duplicate tag, bad tag, empty name, `layers:0`, `layers:17` `Malformed`; absent ok.
- `item_equip_rules` (B-6): `hands:1/2`, `layer:15` ok; empty/duplicate `slot_tags`, `hands:3`, `layer:16`, duplicate effect, `max_charges:0` `Malformed`.
- `ability_item_costs_rules` (B-7): tag/item selectors, consume/charge; `amount:0`, empty tag, `cost:0` with empty pools and item cost ok; empty item list/lists `Malformed`; all-empty spend still `Malformed` with old message.
- `expr_item_stat_rules` (B-8): `weight` Fixed derived over carried/equipped ok; undeclared stat, non-numeric stat, `scope:"held"` `Malformed`.
- `rest_kind_rules` (B-9): two rests with includes/fallback ok; duplicate id, self-include, include cycle, fallback to self, unknown include, `unit_minutes:0`, `min_units:0`, `max_units<min_units`, `cost.amount:0`, undeclared condition stat, duplicate grant `Malformed`.
- `rest_ids_resolve` (B-10): ruleset with rests and pool `on_rest` declared -> clean; to undeclared -> one `unknown_rest` at `/pools/<i>/refresh/value`; rests absent + `on_rest` arbitrary -> clean (today).
- `cross_document_findings` (B-11): dangling/wrong-kind item effect/ability, ability item cost item, rest grant/remove/item selector; non-while-equipped effect in `Item.equip.effects` -> `equipped_effect_lifetime`; rest cost over pool max -> `invalid_cost`; unknown pool -> `unknown_pool`; recovery unknown/non-int-stat -> `unknown_stat`.
- `item_override_fields` (B-12): `/equip` map and `/max_charges` accepted; wrong value kinds -> `override_type_mismatch` naming "object"/"positive integer"; coverage test `placement_overrides.rs:736` still passes.
- `equip_namespace_is_engine` (B-13): `ENGINE_NAMESPACES` contains sorted `"equip"`; actions document namespace `"equip"` `Malformed`.
- `new_not_executed_rows` (B-14): `NOT_EXECUTED.len()==41`; fixture with each new field emits its row; existing fixture emits none of them.
- `existing_campaigns_and_bytes_unchanged` (B-15): A/B/shipped `validate` findings equal; `campaigns/demo`, `rulesets/srd-lite`, `minimal-d6` bytes unchanged.
- `schemas_and_counts` (B-16): `schema_versions().len()==23`, `generated_schemas().len()==25`; changed files' new optional props; effect `required` still has `duration_rounds`.
- `conditions_closed_placement` (B-17): generated schemas show no condition property on other documents.
- `two_rulesets_load_clean` (B-18): both example ruleset JSONs read and `validate` with zero findings.
- `item_instance_delta_shape` (B-19): empty delta writes `{}`; delta with stats/charges round-trips; `ItemInstanceDeltaWire` is not a `Document`.

## Owns

- `crates/crpg-data/src/equipment.rs` (new), `src/lib.rs` exports, `src/combat.rs`,
  `src/document.rs`, `src/validation.rs`, `src/inventory.rs`, `src/runnable.rs`,
  `src/ir.rs`.
- `schemas/{creature,item,ruleset,ability,effect}.schema.json` (regenerated
  only; no new schema file).
- `crates/crpg-data/tests/equipment_rests.rs` (new), and the pinned updates in
  "What must not change".
- Mechanical `field: None` companion (`T171a1c`) in the crates whose struct
  literals name the changed types, e.g. `crates/crpg-edit/src/intent/recipes.rs:817`,
  `crates/crpg-edit/tests/intent_recipes.rs:537,1330`,
  `crates/crpg-game/src/digest.rs:189`, and `crates/crpg-sim` test literals
  (`crates/crpg-sim/src/combat/tests.rs:313`); extend `crpg-edit` hints only if
  a new code needs one (`EquippedEffectLifetime`, `UnknownRest`).
- `crates/crpg-data/AGENTS.md` and `docs/architecture/crpg-data.md` contract
  sections (with agent-log signature).
- Nothing in `crpg-rules`, `crpg-sim` runtime, `crpg-game` digest logic,
  `crpg-edit` recipes, `tasks/`, ADRs.

## Errors and limits

| Case | Kind/code | Position | Message (exact words) |
|---|---|---|---|
| B-1 unknown/missing keys | `Malformed` | document | existing serde text (`unknown variant`, `missing field`) |
| B-2 over limit | `Malformed` | document | `condition must be at most 256 nodes and 32 deep` |
| B-3 0 without lifetime | `Malformed` | document | `effect duration must be at least one round` (unchanged) |
| B-3 lifetime with rounds | `Malformed` | document | `effect lifetime requires duration_rounds to be zero` |
| B-3 bad lifetime | `Malformed` | document | `effect lifetime must be permanent, while_equipped or until_rest` |
| B-5 equip slot | `Malformed` | document | `ruleset equipment slots must be nonempty with unique tags, names and layers 1..=16` |
| B-6 item equip | `Malformed` | document | `item equip slot_tags must be distinct slot tags, hands 1..=2, layer 0..=15` |
| B-6 charges | `Malformed` | document | `item max_charges must be at least one` |
| B-7 item costs | `Malformed` | document | `ability item costs must be a nonempty list of amount >= 1 entries` |
| B-8 item stat | `Malformed` | document | existing derived expression messages (`combat.rs:1324-1331`) |
| B-9 rest shape | `Malformed` | document | messages naming `rest <slug>`: `clock`, `cost`, `recovery`, `item_cost`, `includes`, `condition` |
| B-9 rest graph | `Malformed` | document | `rest <slug> includes or falls back to an unknown rest or a cycle` |
| B-10/B-11 | `unknown_rest` | `/pools/<i>/refresh/value` | `rest <id> is not declared by this ruleset` |
| B-11 | `equipped_effect_lifetime` | `/equip/effects/<i>` | `effect <id> granted by item <id> must have lifetime while_equipped` |
| B-11 | `unknown_pool`, `invalid_cost`, `unknown_stat` | field pointer | existing texts |
| B-12 | `override_type_mismatch` | `/placements/<i>/overrides/...` | existing text with `object` / `positive integer` |

Limits with numbers and why: `MAX_CONDITION_NODES = 256` and
`MAX_CONDITION_DEPTH = 32` mirror the rules kernel so data never exceeds
`ConditionExpr`'s bounds (`crates/crpg-rules/AGENTS.md` limits);
`MAX_EQUIP_LAYERS = 16` is a small bounded slot depth guard for F3 allocation
(not a gameplay constant); `hands` 1..=2 because a creature has two hands;
`duration_rounds >= 1` is today's round lifetime, `0` only with a non-round
lifetime (absent is today); list lengths follow the T016a rule (no kernel bound,
so unbounded here; the 16 MiB `CAMPAIGN_LIMITS` bounds documents,
`loader.rs:22-23`); rest minute values, layers per item and `max_charges` are
bounded by `u32` only.

## What must not change

- Every existing tag, migration edge, migration fixture, golden, and bytes
  under `campaigns/`, `rulesets/`, `crates/crpg-data/tests/fixtures/`.
- `MAX_EFFECT_MODIFIERS`, existing effect/config error precedence and messages,
  `Read-time` validation order (new checks appended after existing ones within
  their type arm), `immune` empty-spend message, `RestId` wire (`combat.rs:203-208`),
  `AbilityCost`, `RefreshWire`, all existing codes and texts.
- Existing schema files other than the five regenerated ones; family count 23
  and schema count 25 (no count-pin changes in the ~20 files listed in
  `tasks/T189.md:329-354`).
- `crpg-sim`'s `CombatDefinition`/`EffectDefinition` types and golden-hashed
  bytes; no `crpg-sim` behaviour change in this part.

Authorised existing-test updates (each a one-line `None`/row edit):
- `NOT_EXECUTED` 34 → 41 with seven rows, appended to `runnable.rs:74-313`
  (exact order in the table): `crpg.ruleset /equipment Present "no run time reads the ruleset's equipment slots" F3`;
  `crpg.item /equip Present "no run time equips items or applies while-equipped effects" F3`;
  `crpg.item /max_charges Present "no run time consumes item charges" F3`;
  `crpg.ruleset /rests Present "no run time reads declared rest kinds" F3`;
  `crpg.effect /lifetime Present "no run time reads an effect lifetime" F3`;
  `crpg.effect /modifiers/*/condition Present "no rule reads an effect modifier condition" F3`;
  `crpg.ability /item_costs Present "no run time spends item costs" F3`.
  Pin sites: `tests/runnable_contract.rs:1006` (`[NotExecutedRow; 34]` →
  `; 41]` plus rows), `:1046` (`34` → `41`), `tests/runnable.rs:1281`
  (same array), `:1321` (`34` → `41`), `crates/crpg-data/AGENTS.md:598` (`34`
  → `41`).
- `tests/schema_annotations.rs:41` `EXPECTED` gains the new plain/locale/ref
  sites the closed walk reports for the five regenerated schemas (e.g.
  `effect.schema.json /$defs/ConditionWire/...`, `item.schema.json /$defs/ItemEquipWire/...`,
  `ruleset.schema.json /$defs/RestKindWire/...`, `ability.schema.json
  /$defs/AbilityItemCostWire/...`); `:726` `s.len()` stays 25.
- `tests/support/migration_gate.rs:337,400,435,493,501` and every workspace
  struct literal of `Item`/`Ruleset`/`Ability`/`Effect`/`EffectModifierWire`
  gains the new `None` fields (e.g. `round_trip.rs:151,248,284,340,348,615`;
  `combat_content.rs:639,775`; `kernel_surface_contract.rs:1341,1385,1395,1587`;
  `srd_content.rs:1077,1085,1143,1151,1162`; `introspection.rs:171`;
  `placement_overrides.rs:96`; `props.rs:200`; `ui.rs:2330`; `validation.rs:329`;
  `seat_plan.rs:354,626`; `seat_plan_keys.rs:519`; `runnable.rs:738`;
  `runnable_contract.rs:640`). No `assert_eq!(effect.duration_rounds, 2)`
  (`srd_content.rs:364`, `crpg-testkit/tests/srd_replay.rs:481`) changes: the
  field is still `u32`.

## Assumed of the other part

- **T171a2** owns grants, choices, prerequisites, creation steps/budgets/packages/pre-mades
  and progression. Its prerequisite/condition field reuses `ConditionWire`
  unchanged; its creation starting-equipment loadouts reference `Item` ids and
  symbolic slot tags (not designed here); it does not extend `RestKindWire` or
  `ItemEquipWire`.

## Out of scope

Runtime (F3): equip state, inventory instances, item charges, pool/health/stat
recovery, clock advancement, condition evaluation, item-stat evaluation,
operation handlers. F0b/F0a/F1/F0i/F0j contracts not yet written (D106) are
assumed as: operation registry/built-in table accepts the three signatures and
`equip` namespace; rules view (A1.8) reads stats/tags and item stats;
`ConditionExpr` gains stat comparison or F3 lowers `ConditionWire::Stat`;
campaign scope holds the minute clock (today `CampaignState` has only
variables, `crates/crpg-sim/src/campaign.rs:31-39`); item instances/replication
v6 (A1.10); creation starting equipment (T171a2); reactions, damage routing,
target stats in a roll (T171a3); durability/grid/containers; combining;
interruption/watches/camp activities/random encounters (research 9, run-time).

## Open questions for the architect

1. **Effect lifetime encoding** (architect): keep `duration_rounds: u32` and
   require `0` with a non-round `lifetime` (pick; zero type break, minimal
   schema) vs changing `duration_rounds` to `Option<u32>` (cleaner JSON, breaks
   `crpg-sim` `start.rs:496`). Pick: current form.
2. **`until_rest` lifetime** (user): include it for research point 8 (pick) vs
   only permanent/while_equipped and express "ends at next rest" by rest
   `removes`. Pick: include `until_rest`.
3. **Condition stat extension** (architect): keep `ConditionWire::Stat` in data
   and add/enable stat comparison in `crpg-rules` `ConditionExpr` (or F3 view)
   vs tag-only conditions now. Pick: include `Stat`.
4. **Clock unit** (user): name the campaign clock unit `minute` (pick), vs
   `second` or an abstract `tick`. Pick: game minute.
5. **`equip.*` namespace** (architect): `equip.item`/`equip.unequip` and add
   `"equip"` to `ENGINE_NAMESPACES` (pick) vs `item.equip`/`item.unequip` under
   the existing `item` namespace. Pick: `equip.*`.
6. **Item cost shape** (architect): sibling `Ability.item_costs` leaving
   `AbilityCost` untouched (pick) vs making `AbilityCost` a tagged pool/item
   enum (breaking existing struct literals). Pick: sibling list.
7. **Rest item-cost failure** (user): allow both `refused` and `fallback` to a
   poorer rest kind (pick; models BG3 partial rest) vs `refused` only. Pick:
   both.
8. **Starting equipment** (user): no creature equipment field here; F3 runtime
   + T171a2 loadouts (pick) vs optional `Creature.equipped` list here. Pick:
   defer.
9. **Item slot tags** (architect): symbolic strings matched to a ruleset's
   slot tags with no cross-document check (pick) vs item references to ruleset
   slot ids (couples items to one ruleset). Pick: symbolic.
10. **Override coverage** (architect): add `Item /equip` map and
    `/max_charges` count override fields (pick) vs removing item-equip fields
    from override coverage. Pick: add.

## Agent log

- 2026-12-27 (UTC) · opencode-go/deepseek-v4.1-flash + T171a1-draft-a · Drafted the data-only equipment/rests contract from the F2 fact pack and rest research, settling shapes, validation, compatibility and open questions for the architect's merge with draft B.
