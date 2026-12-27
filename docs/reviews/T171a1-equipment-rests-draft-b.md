# T171a1 draft (b): equipment and rests — data contract, `crpg-data` only

Blind draft (no other `T171a*-draft-*` read), 2026-12-27 (UTC), this tree.
A second draft and a Claude architect turn this into the contract. Every
claim about current code cites file:line; where something is absent I say what
I ran. `u(n)` = `Ulid::from_u128(n)`. "optional-missing" = the D32c rule
(`crates/crpg-data/AGENTS.md:55-60`): joins its family at the current tag, no
migration edge, absence = today's behaviour, byte-for-byte re-encode.

## Readings

Read in the brief's order: `docs/reviews/F2-equipment-rests-facts.md` and
`docs/reviews/F2-rest-kinds-research.md` (both whole); ADR-0039 GD5/GD7/GD9/
GD10/GD12 (`docs/adr/0039-crpg-range-and-scope.md:456-493`), A1.1 (`:573-582`),
A1.6 (`:679-697`), A1.8 (`:722-730`), rows 8.1-8.8 (`:1459-1468`), A.1-A.5
(`:1568-1572`), L5 (`:292-299`); `crpg-data/src/combat.rs`, `document.rs:139-197`,
`actions.rs`, `runnable.rs:74-352`, `crpg-rules/src/modifier.rs:85-144`,
`crpg-sim/src/operation/builtins.rs`, `tasks/T186.md`, `tasks/T189.md`,
`crpg-data/AGENTS.md:45-60`. Decisions below are approved with the contract.

1. **All optional fields on existing documents; no new family.** Slots and
   rest kinds are ruleset *values* (like `pools`, `combat.rs:220-228`), not
   indexed objects: rest kinds need identity (`RestId`, `combat.rs:208`) but
   every reference is inside the same ruleset (`OnRest`, `includes`,
   `recovers`, `costs`) or a run-time argument (`rest.take`'s `rest`). A
   `crpg.rest/1` family would cost the T189 list (`tasks/T189.md:304-352`):
   loader path (`loader.rs:246`), index arm (`inventory.rs:1351`), a
   `crpg-game` digest arm, a `crpg-edit` recipe, ~20 count pins. Pick: none.
2. **Conditions (A.4).** One closed `ConditionWire` (Interface) for tag and
   stat conditions, read through the rules view (A1.8). It maps onto
   `ConditionExpr` (`crpg-rules/src/modifier.rs:97-106`) for
   `has_tag`/`not`/`all`/`any` exactly, and adds **one** kernel leaf for stat
   comparison (Q2). Nodes <= 256, depth <= 32, mirroring `crpg-rules`'
   `MAX_CONDITION_NODES`/`MAX_CONDITION_DEPTH` (its AGENTS Limits) so authored
   data fits the kernel constructors; counted iteratively before recursion
   (T136b rule, `crpg-data/AGENTS.md` "Kernel-range vocabulary").
3. **Condition sites in this part:** exactly `EffectModifierWire.when` (A.4
   cites `combat.rs:317-335`) and `RestKind.requires`. Subject = the
   modifier's bearer (`EffectAimWire`, `combat.rs:272-277`) or the resting
   actor. Item-equip requirements are out (no D86 Q8 ruleset needs one; the
   field joins later at `crpg.item/2`, Q7).
4. **Effect lifetime (A.5).** Additive `Effect.lifetime` (`permanent` |
   `while_equipped`); `duration_rounds` keeps its type, its `>= 1` rule and
   its meaning ("rounds, today, unchanged", `combat.rs:360-361`, check
   `:1842`). Where `lifetime` is present it governs and `duration_rounds`
   must be exactly 1 (checked, so no document says two things). Only design
   changing no existing field and breaking no downstream crate: `crpg-sim`
   reads `authored.duration_rounds: u32` (`crpg-sim/src/combat/start.rs:679`,
   `crpg-game/src/digest.rs:189`, `crpg-edit/src/intent/recipes.rs:817`) and
   keeps compiling (Q1).
5. **Lifetime semantics (F3's, named so data is unambiguous).** `permanent`:
   no self-expiry; only explicit removal (unequip of the granting item, a
   rest's `removes`, death). `while_equipped`: active exactly while its
   source item is equipped. `while_equipped` is legal **only** inside
   `Item.while_equipped`, which names only such effects; any other pairing is
   the one new `DiagnosticCode`, `misplaced_effect`, needing one `crpg-edit`
   hint arm batched as its own part (the T186a/T186b pattern,
   `tasks/T186.md:35-45`).
6. **Equipment.** Ruleset slots (`slots`), item fit list (`slot_tags`), extra
   occupied slots (`takes`, two-handed), slot `capacity >= 1` for layers
   (8.5). A slot tag **is** a `SlotDecl.id`: one vocabulary,
   `[a-z0-9]+(-[a-z0-9]+)*`, 1..=32 bytes (T186's slot grammar,
   `tasks/T186.md:83-84`). "Either hand" lists both ids; no tag hierarchy (Q6).
7. **Fit and capacity are F3's.** A creature names no ruleset
   (`document.rs:139-170`), so slot existence and fit are unknowable at read
   time; F3 refuses a bad fit when the creature meets its ruleset
   (`crpg-sim/src/creature.rs`). Data checks shape (B-8..B-10) and generic
   references only.
8. **Starting equipment is data.** `Creature.equipped` names slot, item and
   (GD9) an optional stat-delta map. `inventory` stays `Vec<Ulid>`
   (`document.rs:163-165`) and means carried, equipped included: each
   `equipped` item is an `inventory` entry, count-matched in authored order
   (same document, read-time). GD9 "an instance with no changes stores
   nothing extra" is `changes` absent-skipped; the prefab/instance overlay is
   F3's read rule.
9. **Item as ability cost: a sibling list on the ability**, not a widening of
   `AbilityCost` (`combat.rs:258-267`): `Ability.item_costs` with `destroy`
   (consume) and `decrement` (charges). `AbilityCost` is `Copy` and its `pool`
   is a required typed reference with `x-ref-kinds` and the
   `RefPolicy::PoolTemplate` walk (`crpg-data/AGENTS.md`, T171a
   clarifications); making `pool` nullable costs the `Copy`, a nullable-ref
   helper and walk changes, and buys nothing — one entry is paid entirely in
   pools or entirely in items (Q3).
10. **Item stats in expressions (8.2): left out.** `ExprWire` unchanged
    (`combat.rs:128-175`). A carried-items sum needs a node the kernel
    expression tree lacks (`crpg-rules/src/stats.rs` `Expr`), and L5 permits no
    new `crpg-rules` concept outside ADR-0029 K3's gaps (`:292-299`). 8.2 is
    tier 1 (`:1462`) and neither example ruleset needs it. Smallest later
    shape: one `ItemsSum { stat, scope }` node plus its kernel twin, with
    F3's `record_view` widening (Q4).
11. **Rest kinds live on the ruleset** (`rests`): clock cost, includes,
    recoveries, costs, a condition, effects granted and stripped. With `rests`
    absent everything is today: an `OnRest` id is an unvalidated ULID
    (`combat.rs:196`; `grep -rn -E "RestId|OnRest" crates/crpg-data/src/validation.rs
    crates/crpg-data/src/inventory.rs` at this base: no hits) and `rest.take`
    refreshes any id (`crpg-sim/src/operation/builtins.rs:152-160`). With
    `rests` present, every `OnRest` id of that ruleset names a declared kind
    (same document, read-time).
12. **Clock cost is the campaign clock only (GD10, GD12); the unit is one
    game-time minute.** The clock is one `u64` of game-time minutes in
    campaign scope (A2.1, `:788-793`); `CampaignState` has none yet
    (`crpg-sim/src/campaign.rs:31-39`), so this draft names the unit and F3
    adds the field. Minutes divide 5e's 1-hour short rest and PF2's 10-minute
    refocus; hours do not. Nothing here touches the encounter timeline or the
    action economy (GD12): this part changes the campaign clock only. A rest's
    cost is clock minutes plus optional pools and items; recovery never reads
    the clock.
13. **Engine signatures go in the code's built-in table, not `crpg.actions/1`**:
    that document refuses engine namespaces at read time
    (`crpg-data/src/actions.rs:105-109`) and `item`/`rest` are engine
    namespaces (`crpg-data/src/ir.rs:312-315`). `item.equip`, `item.unequip`
    and the extended `rest.take` are rows of `builtin_table`
    (`crpg-sim/src/operation/builtins.rs:193`), as `rest.take` is today
    (`:223-238`). This part writes the signatures down; F3's sim task adds
    them (this part is data only).
14. **Build order** (one task = one ~20-minute run): (a) conditions + effect
    lifetime, `crpg-edit` hint part batched; (b) equipment + starting
    equipment + GD9 deltas; (c) item costs; (d) rests + `not_executed` rows
    + docs.

### The nine rest points (research note), said or refused

1. Several kinds per ruleset, none built in; none = today: `rests` optional. **Said.**
2. Time, fixed or per unit of a chosen length: `ClockCostWire::fixed` / `per_unit { unit_minutes, max_units }`; chosen length = `unit_minutes`, run-time `units` on `rest.take`; per-block *healing* progression is F3's, not designed and not shut out. **Said.**
3. Recovery: pools through `OnRest` (`combat.rs:190-201`, plus `includes`) and health/stats through `recovers`, each `full`, `fixed` or `from_stat` (Healing Rate). **Said.**
4. One kind including another: `includes` delivers the included kinds' `OnRest` events and `recovers`, and pays none of their `costs` (the including kind's cost list is the one source of cost). **Said.**
5. A count limit another kind resets: a counter pool (`ActionPoolTemplate.max`, `refresh: OnRest(<resetter>)`) spent as a `costs` pool entry — the research note's own answer. **Said.**
6. Item cost by tag, and without it: `costs: item` with `ItemCostWire`; without it `rest.take` is refused at step 4 (F3); a "poorer kind" (BG3 partial long rest) is a second declared kind. **Said.**
7. Place or state condition: `requires: ConditionWire` over projected tags and int stats ("camp" is a tag; "enemies near" a projected tag, GD6 `:460-462`); not-projectable rules are refused by construction (conditions read the rules view only, A1.8). **Said (via projection).**
8. An effect the rest gives, ending at the next rest, and effects a rest removes: `grants` with the site rule "removed at the actor's next `rest.take`", plus `removes`. **Said** (alternative `UntilRest`, Q5).
9. Interruption, watches, camp activities, random encounters: run-time or script matters (F3/F8), not F2 data. **Refused by design.**

## Interface

New fields are optional-missing unless stated; lists keep authored order;
strings are 1..=128 UTF-8 bytes unless stated. Types live in
`crpg-data/src/combat.rs` unless named otherwise.

### Conditions

```rust
/// One closed condition node (ADR-0039 A.4). Every variant carries a
/// payload, so derived adjacent `type`/`value` decoding with
/// `deny_unknown_fields` is safe (the `ExprWire` shape, `combat.rs:121-128`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", content = "value", rename_all = "snake_case", deny_unknown_fields)]
pub enum ConditionWire {
    HasTag(String),                                // subject's projected tags
    Stat { stat: String, op: CompareOp, value: i32 }, // int stat via rules view
    Not(Box<ConditionWire>),                       // negation
    All(Vec<ConditionWire>),                       // left to right; empty true
    Any(Vec<ConditionWire>),                       // left to right; empty false
}

/// Derived snake-case string enum (the `actions.rs:52-61` shape).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CompareOp { AtLeast, AtMost }
```
No `always` (empty `All` is true) and no `equals`
(`All([at_least(v), at_most(v)])`). Kernel mapping: `HasTag` ->
`ConditionExpr::HasTag`, `Not`/`All`/`Any` -> same, `Stat` -> the one added
leaf `ConditionExpr::StatCmp { stat, op, value }` (kernel `ConditionExpr` is
tags-only, `modifier.rs:97-106`; `QueryContext` already carries stat values).
Read time: unknown variant `Malformed`; nodes <= 256, depth <= 32, counted
before recursion.

### Effect lifetime and modifier conditions

```rust
/// Derived snake-case string enum (ADR-0039 A.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LifetimeWire { Permanent, WhileEquipped }

pub struct Effect {
    // ... every existing field unchanged; duration_rounds: u32 unchanged ...
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lifetime: Option<LifetimeWire>,  // absent: `duration_rounds` rounds (today)
}

pub struct EffectModifierWire {
    // ... every existing field unchanged ...
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<ConditionWire>,    // tag/stat gate; absent means true (A.4)
}
```
Read time (`validate_local`, `Malformed`): `lifetime: Some` requires
`duration_rounds == 1`; `duration_rounds == 0` stays `Malformed`
(`combat.rs:1842`). Round-lifetime effects are bit-identical to today.

### Equipment

```rust
/// One equipment slot declared by a ruleset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SlotDecl {
    /// Slot tag: `[a-z0-9]+(-[a-z0-9]+)*`, 1..=32 bytes, unique in the list.
    pub id: String,
    /// Items that fit at once (layers, 8.5); at least one.
    pub capacity: u32,
}

pub struct Ruleset {
    // ... existing fields, then: ...
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slots: Option<Vec<SlotDecl>>,   // absent: no slots
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rests: Option<Vec<RestKind>>,   // absent: today's bare `RestId` behaviour
}

/// How an item equips (rows 8.1, 8.5, 8.7).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EquipWire {
    /// Slot tags the item may be placed in; it lands in exactly one.
    pub slot_tags: Vec<String>,
    /// Slot tags also occupied while equipped (two-handed); absent means none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub takes: Option<Vec<String>>,
}

pub struct Item {
    // ... existing fields, then: ...
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub equip: Option<EquipWire>,                 // absent: cannot be equipped
    #[schemars(with = "Vec<crate::schema::UlidText>")]
    #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_EFFECT)))]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub while_equipped: Option<Vec<Ulid>>,        // effects; each `while_equipped`
    #[schemars(with = "Vec<crate::schema::UlidText>")]
    #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_ABILITY)))]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub abilities: Option<Vec<Ulid>>,             // granted while equipped (8.7)
}

/// One equipped item of starting equipment (GD9).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EquipEntry {
    /// Slot tag (a `SlotDecl.id` of some ruleset).
    pub slot: String,
    /// Item prefab, also present in `inventory`.
    #[schemars(with = "crate::schema::UlidText")]
    #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_ITEM)))]
    pub item: Ulid,
    /// Instance stat deltas over the prefab's `stats`; absent means no
    /// changes and stores nothing extra (GD9).
    #[schemars(with = "Option<BTreeMap<String, i32>>")]
    #[schemars(extend("x-fixed-point" = true))]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changes: Option<BTreeMap<String, Fx16_16>>,
}

pub struct Creature {
    // ... existing fields, then: ...
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub equipped: Option<Vec<EquipEntry>>, // slot, item, deltas; absent none
}
```
Read time: `SlotDecl.id` grammar/unique, `capacity >= 1`; `slot_tags`
nonempty/unique; `takes` unique and disjoint from `slot_tags`; each
`EquipEntry.item` is an `inventory` entry of the same creature,
count-matched in authored order. Effective instance stat = prefab `stats`
overlaid by `changes` (F3).

### Item as ability cost

```rust
/// One item cost beside a pool cost (rows 8.8, 8.2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ItemCostWire {
    #[schemars(with = "Option<crate::schema::UlidText>")]
    #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_ITEM)))]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<Ulid>,       // prefab; exactly one of `item`/`tag`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,      // any carried item with this tag
    pub amount: u32,              // units paid, >= 1 (as AbilityCost.amount)
    pub consume: ConsumeWire,     // what paying does to the instance
}

/// Unit variant `destroy`, so `Deserialize` is hand-written with exact key
/// sets per variant (the unit-variant trap, `crpg-data/AGENTS.md` T016a);
/// `Serialize`/`JsonSchema` stay derived.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum ConsumeWire {
    Destroy,                      // the instance is destroyed
    Decrement { stat: String },   // `amount` units of an instance stat drop (charges)
}

pub struct Ability {
    // ... existing fields, then: ...
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item_costs: Option<Vec<ItemCostWire>>, // absent: no item cost
}
```
Read time: exactly one of `item`/`tag`; `amount >= 1`; `decrement` stat
nonempty. `ExprWire` is **not** extended (Reading 10).

### Rests

```rust
/// One declared rest kind, a ruleset value carrying its `RestId`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestKind {
    #[schemars(with = "crate::schema::UlidText")]
    pub id: Ulid,                 // named by OnRest and rest.take's `rest`
    #[schemars(extend("x-locale-key" = true))]
    pub name: String,             // locale key ("Short rest")
    #[serde(rename = "_note", default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,     // preserved author annotation
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clock: Option<ClockCostWire>,          // campaign-clock cost; none absent
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub includes: Option<Vec<RestId>>,         // kinds also delivered; none absent
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recovers: Option<Vec<RecoveryWire>>,   // else only OnRest refreshes
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub costs: Option<Vec<RestCostWire>>,      // what taking this spends
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requires: Option<ConditionWire>,       // on the resting actor; else always
    #[schemars(with = "Vec<crate::schema::UlidText>")]
    #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_EFFECT)))]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grants: Option<Vec<Ulid>>,   // effects applied, each removed at the next rest
    #[schemars(with = "Vec<crate::schema::UlidText>")]
    #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_EFFECT)))]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub removes: Option<Vec<Ulid>>,  // effects stripped here
}

/// Campaign-clock cost (GD10, GD12); both variants carry a payload, so
/// derived adjacent decoding is safe (the `LengthWire` rule).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum ClockCostWire {
    Fixed(u32),                                  // game-time minutes
    PerUnit { unit_minutes: u32, max_units: u32 }, // units chosen at call time
}

/// What a rest gives back; derived (payloads only).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum RecoveryWire {
    Pool { pool: Ulid, amount: RefillWire },     // one pool template of this ruleset
    Stat { stat: String, amount: RefillWire },   // one stat; the health stat allowed
}

/// Unit variant `full`, so `Deserialize` is hand-written (exact key sets).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum RefillWire {
    Full,                    // fill to maximum
    Fixed(i32),              // fixed signed amount ("lose 2" is a design right)
    FromStat(String),        // a named non-health int stat's value (Healing Rate)
}

/// What a rest spends; derived (payloads only).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum RestCostWire {
    Pool { pool: Ulid, amount: u32 }, // the "two short rests per long" counter
    Item(ItemCostWire),               // BG3's camp supplies
}
```
Read time (`Malformed`): `rests`/`slots` ids unique; `includes` names kinds of
the same ruleset and the include graph is acyclic (self-inclusion included);
each `recovers.pool`/`costs.pool` names a pool template of the same ruleset;
`recovers.stat` a declared int stat (health allowed), `from_stat` sources
declared non-health int stats; **one mechanism per (kind, pool)** — a pool
named by `recovers` for kind K must not carry `refresh: OnRest(K)`; amounts
`>= 1`; when `rests` is present every `OnRest` id of the ruleset names a
kind, when absent they stay unvalidated (today). Cross-document refs
(`grants`, `removes`, `ItemCostWire.item`) are generic references (Validation).

### Operation signatures (for F3's `builtin_table`, `crpg-sim`)

| id | target | arguments | declares |
|---|---|---|---|
| `item.equip` | `Forbidden` | `item` (`ObjectRef`, required), `slot` (`Text`, optional; absent = first fitting slot with room, ruleset order) | `Creatures` |
| `item.unequip` | `Forbidden` | `item` (`ObjectRef`, required) | `Creatures` |
| `rest.take` | `Forbidden` (unchanged) | `rest` (`ObjectRef`, required) plus `units` (`Unsigned`, optional; legal only on `per_unit` kinds, default 1) | `Creatures` |

`ValueType` is `crpg-data/src/types.rs:211-228`. Ids are engine namespaces
(`ir.rs:312-315`), so they live in `builtin_table`
(`crpg-sim/src/operation/builtins.rs:193`), never `crpg.actions/1`
(`actions.rs:105-109`). Adding `units` changes every registry `identity()`
(the `crpg-sim` AGENTS trap on `builtin_table`) and touches
`operation::tests::the_table_is_ascending_and_complete` and `crpg-game`'s
`OperationTable` (`crpg-game/src/operations.rs:50`).

## Behaviour

- **B-1 Absence.** Every existing document decodes and re-encodes to its input bytes with every new field at its absence value.
- **B-2 Round trip.** Each new field keeps its authored value; `changes: {}` writes as absent (GD9 "nothing extra").
- **B-3 Conditions decode.** Unknown variant or extra key is `Malformed`; `All([])` (true) and `Any([])` (false) decode.
- **B-4 Condition limits.** 256 nodes and depth 32 accept; 257 and 33 are `Malformed`, counted iteratively.
- **B-5 Condition mapping.** `has_tag`/`not`/`all`/`any` map to `ConditionExpr` unchanged; `stat` maps to the one added kernel leaf (Q2).
- **B-6 Lifetime.** Absent + `duration_rounds: n` behaves as today; present requires `duration_rounds: 1`; present + `2`, and `duration_rounds: 0`, are `Malformed`.
- **B-7 `misplaced_effect`.** Each bad pairing of lifetime x reference site (`Ability.effect`, `RestKind.grants`, `Item.while_equipped`) gives exactly one `misplaced_effect`; good pairings give none.
- **B-8 Slots.** Bad or duplicate slot id, `capacity: 0` are `Malformed`.
- **B-9 Equip block.** Empty/duplicate `slot_tags`, `takes` overlapping or duplicated are `Malformed`; `slot_tags:["main_hand"], takes:["off_hand"]` (two-handed) and `["main_hand","off_hand"]` (either hand) accept.
- **B-10 Starting equipment.** An `equipped` item absent from `inventory`, or more often than `inventory` holds it, is `Malformed`; matching counts accept; `changes` overlays `stats` key by key.
- **B-11 Item grants.** `while_equipped`/`abilities` entries are generic references (existing dangling/wrong-kind codes).
- **B-12 Item costs.** Both or neither of `item`/`tag`, `amount: 0`, empty `decrement` stat are `Malformed`; `destroy` and `decrement` accept.
- **B-13 Rest kinds.** Duplicate kind ids, `includes` self/cycle/undeclared are `Malformed`; an acyclic chain accepts.
- **B-14 Recovery.** `stat: health` accepts; `from_stat: health`, unknown pool/stat, and the double `(kind, pool)` recovery are `Malformed`.
- **B-15 Clock.** `fixed: 0`, `unit_minutes: 0`, `max_units: 0` are `Malformed`; `fixed: 480` and `{360, 4}` accept.
- **B-16 Absence = today.** With no `rests`, an `OnRest` id naming nothing decodes and validates exactly as at this base.
- **B-17 Signatures.** The three rows are as the Interface table, in the built-in table; a `crpg.actions/1` document declaring `item.equip` is still refused by the existing rule.
- **B-18 `not_executed`.** Each new field warns exactly as in Errors, owner `F3`; no existing row changes (a wiring task deletes none).
- **B-19 No finding on old data.** `validate`, `validate_files`, `validate_runnable` over the shipped campaigns and fixtures return exactly their pre-T171a1 lists.
- **B-20 Examples.** Both example rulesets below decode, validate to zero findings and re-encode byte for byte.

## Validation

Read time (`validate_local`, `Malformed`, first failure wins; dispatch
`crpg-data/src/document.rs:597-643`) covers B-3, B-4, B-6, B-8..B-10,
B-12..B-15 — single-document rules only, each message naming the offending
value (`malformed document at <path>: <message>`, `error.rs:101-104`), forms
as in `tasks/T186.md:285-293` (e.g. `effect lifetime while_equipped requires
duration_rounds 1`, `rest kind {id} includes itself`, `equipped item {item}
is not an inventory entry of this creature`).

Cross-document findings (`validate`; one per reference):

| Case | Code | Position | Severity |
|---|---|---|---|
| `grants`/`removes`/`while_equipped`/`abilities`/`item_costs.item` dangling or wrong kind | existing `dangling_reference` / `wrong_reference_kind` (generic walk; `inventory.rs` one reference list) | the reference pointer | Error |
| lifetime x site pairing (B-7) | **new** `misplaced_effect`, appended after `UnsupportedVariableScope` (`validation.rs:157`, `as_str` `:222`) | the offending effect reference | Error |
| `when`/`recovers.stat`/`from_stat` names (ruleset context only, as `EffectTargetWire::Stat` today) | existing `unknown_stat`, `missing_stat` | the name | Error |
| `ItemCostWire.tag` matching no item | none — inert (item packs may ship wider than their users) | — | — |

One `crpg-edit` part follows the code: a `diagnostic_hint` arm
(`crpg-edit/src/intent/hints.rs`, exhaustive match, no wildcard) and one test
row. No other new `DiagnosticCode`.

## Example documents

### (i) `srd-lite`, extended (levels, classes, spell slots per rest)

`rulesets/srd-lite/ruleset.json` gains (existing `pools`/`stats` blocks stay
as `rulesets/srd-lite/ruleset.json:1-48`):

```json
"slots": [ { "id": "main_hand", "capacity": 1 }, { "id": "off_hand", "capacity": 1 },
           { "id": "body", "capacity": 2 } ],
"rests": [
  { "id": "00000000000000000000000201", "name": "fixture.rest.short",
    "clock": { "type": "fixed", "value": 60 },
    "recovers": [ { "type": "pool", "value": { "pool": "0000000000000000000000001F", "amount": { "type": "full" } } } ] },
  { "id": "00000000000000000000000202", "name": "fixture.rest.long",
    "clock": { "type": "fixed", "value": 480 }, "includes": ["00000000000000000000000201"],
    "recovers": [ { "type": "stat", "value": { "stat": "health", "amount": { "type": "full" } } } ],
    "costs": [ { "type": "item", "value": { "tag": "ration", "amount": 1, "consume": { "type": "destroy" } } },
               { "type": "pool", "value": { "pool": "00000000000000000000000203", "amount": 1 } } ] }
]
```
`00000000000000000000000203` is a `short_rests` counter pool (`max: 2`,
`refresh: {"type":"on_rest","value":"00000000000000000000000202"}`) — the
research note's point 5.

```json
{ "schema": "crpg.effect/1", "id": "00000000000000000000000210",
  "slug": "sharp", "name": "fixture.effect.sharp",
  "aim": { "type": "self" }, "mod_type": "gear", "policy": "stack_all",
  "modifiers": [ { "id": "00000000000000000000000211", "target": { "type": "roll" },
                  "op": "add", "value": 1, "priority": 0, "name": null,
                  "when": { "type": "stat", "value": { "stat": "might", "op": "at_least", "value": 11 } } } ],
  "duration_rounds": 1, "lifetime": "while_equipped" }
```
```json
{ "schema": "crpg.item/2", "id": "00000000000000000000000212",
  "slug": "longsword", "name": "fixture.item.longsword",
  "stats": { "weight": 196608 }, "tags": ["metal"],
  "equip": { "slot_tags": ["main_hand"], "takes": ["off_hand"] },
  "while_equipped": ["00000000000000000000000210"], "abilities": ["00000000000000000000000017"] }
```
Costs and starting equipment (fragments): `"item_costs": [{ "item":
"00000000000000000000000213", "amount": 1, "consume": { "type": "destroy" } }]`;
`"inventory": ["00000000000000000000000212"], "equipped": [{ "slot":
"main_hand", "item": "00000000000000000000000212" }]` (two equipped copies
need two `inventory` copies).

### (ii) Classless percentile, action points, point-buy, perks

`rulesets/percentile/ruleset.json` (new; T109 shape):

```json
"stats": [ { "kind": "int", "name": "stealth" }, { "kind": "int", "name": "healing_rate" },
           { "kind": "int", "name": "fatigue" }, { "kind": "int", "name": "health" } ],
"pools": [ { "id": "00000000000000000000000301", "max": 6, "refresh": { "type": "on_turn_start" } } ],
"slots": [ { "id": "main_hand", "capacity": 1 }, { "id": "body", "capacity": 2 } ],
"rests": [ { "id": "00000000000000000000000302", "name": "fixture.rest.sleep",
    "clock": { "type": "per_unit", "value": { "unit_minutes": 360, "max_units": 4 } },
    "requires": { "type": "not", "value": { "type": "has_tag", "value": "enemies_near" } },
    "recovers": [ { "type": "stat", "value": { "stat": "health", "amount": { "type": "from_stat", "value": "healing_rate" } } },
                  { "type": "stat", "value": { "stat": "fatigue", "amount": { "type": "fixed", "value": -2 } } } ],
    "removes": ["00000000000000000000000303"] } ]
```
Charges: `"item_costs": [{ "tag": "oil", "amount": 1, "consume": { "type":
"decrement", "value": { "stat": "charges" } } }]` with `"changes": {
"charges": 65536 }` (1.0 fixed) on an `EquipEntry`. Perks (T171a2) reuse
`ConditionWire` as prerequisites (`stealth at_least 50`). Both rulesets rest,
equip, grant abilities and pay items; only `srd-lite` uses `includes` and
`fixed` clock, only the percentile set `per_unit`, `from_stat` and `when` —
the shape is not one-ruleset narrow.

### Range-table rows this part names, one line each

- 8.1 Equipment slots (1A): **said** — `slots`, `Item.equip`,
  `Creature.equipped`, `item.equip`/`item.unequip`.
- 8.2 Weight/encumbrance (1): **left to** the `ItemsSum` node task beside F3
  (Reading 10); `Item.stats.weight` data exists (`document.rs:190`).
- 8.3 Durability/repair (3): **left to** its own task; this part gives only
  GD9's `changes`.
- 8.4 Containers/stash (1): **not this part** (plan T076).
- 8.5 Per-zone armour, layers (2): **guard only** — slot `capacity`,
  multi-slot `takes`; zone routing is GD7 (T171a3).
- 8.6 Grid inventory (3): **out of scope** (X4/X1/X3).
- 8.7 Items granting abilities (1A): **said** — `Item.abilities`.
- 8.8 Item use/consume/combine (2): **said** for use/consume (`item_costs`);
  combining stays a hook (L6).
- A.1 Stats outside fights (1A): data **said** (conditions via rules view);
  execution is F3/T171b.
- A.2 Rests and per-rest pools (1A): **said** — `rests`, `OnRest`, `includes`.
- A.3 Abilities outside fights (1A): run-time only (T171b).
- A.4 Conditions over tags (1A): **said** — `ConditionWire`, `when`,
  `requires`.
- A.5 Permanent and while-equipped (1A): **said** — `lifetime`.
- D86 north-star steps 1 (starting equipment), 5 (equip changes a stat), 6
  (rest recovers a resource): expressible — B-10, the `sharp` example,
  `recovers`.

## Tests

Named functions in `crpg-data/tests/equipment_rests.rs`, one per Behaviour
item, each failing when the code is wrong.

- `b01_absence_reencodes_bytes`: fixture and shipped-campaign files re-encode to their input bytes (B-1).
- `b02_round_trips_new_fields`: hold every new field; encode/decode/encode gives identical bytes, `changes: {}` written absent (B-2).
- `b03_condition_decode_rejects`: `{"type":"has_tag","value":"x","extra":1}` and `{"type":"equals"}` are `Malformed`; `All([])`/`Any([])` decode (B-3).
- `b04_condition_limits`: 256/257 nodes and depth 32/33 give ok / `Malformed` naming the bound (B-4).
- `b05_condition_maps_to_kernel`: per node, combinators map unchanged and `Stat` is the one new leaf (B-5).
- `b06_lifetime_rules`: `(None, 1)`, `(permanent, 1)`, `(permanent, 2)`, `(while_equipped, 0)` give ok, ok, `Malformed`, `Malformed` (B-6).
- `b07_misplaced_effect`: every lifetime x site pairing gives exactly one `misplaced_effect` per bad pairing, none otherwise (B-7).
- `b08_slot_decl_rules`: `id: "Main"`, duplicate id, `capacity: 0` are `Malformed` each (B-8).
- `b09_equip_wire_rules`: `slot_tags: []`, `["hand","hand"]`, `takes` equal to `slot_tags` are `Malformed`; two-handed and either-hand accept (B-9).
- `b10_starting_equipment`: `inventory: [A]`, `equipped: [A, A]` is `Malformed`; `[A]` ok; `changes` overlays `stats` (B-10).
- `b11_grant_refs_are_generic`: `abilities: [u(999)]` is `dangling_reference` at that pointer (B-11).
- `b12_item_cost_rules`: both `item` and `tag`, `amount: 0`, `decrement` with `stat: ""` are `Malformed` each (B-12).
- `b13_rest_include_rules`: `includes: [self]`, a->b->a, unknown id are `Malformed`; acyclic chain ok (B-13).
- `b14_recovery_rules`: `stat: health` ok; `from_stat: health`, unknown pool/stat, double `(kind, pool)` recovery are `Malformed` (B-14).
- `b15_clock_rules`: `fixed: 0`, `unit_minutes: 0`, `max_units: 0` are `Malformed`; `fixed: 480`, `{360, 4}` ok (B-15).
- `b16_absent_rests_is_today`: `OnRest(u(9))` with no `rests` decodes and validates exactly as at this base (B-16).
- `b17_builtin_signatures`: the three rows' ids, targets, parameters (in `crpg-sim`'s registry test when F3 adds them); here the standing `crpg.actions/1` refusal (`actions.rs:105-109`) (B-17).
- `b18_not_executed_rows`: `not_executed_findings` per new field gives exactly its row's warning; `EXPECTED_NOT_EXECUTED` holds the new count (B-18).
- `b19_shipped_campaigns_unchanged`: `validate`, `validate_files`, `validate_runnable` over A, B and the four shipped campaigns equal the recorded pre-T171a1 lists (the `actions_document.rs:593` pattern) (B-19).
- `b20_examples_validate`: both example rulesets round-trip and validate to zero findings (B-20).

## Owns

`crpg-data/src/combat.rs` (the types), `document.rs` (`validate_local` arm for
`Creature`), `validation.rs` (`misplaced_effect`, cross-document rows),
`runnable.rs` (`NOT_EXECUTED` rows), `inventory.rs` (reference rows for
`while_equipped`, `abilities`, `item_costs.item`, `grants`, `removes`),
generated `schemas/{ruleset,item,creature,effect,ability}.schema.json`,
`tests/equipment_rests.rs`; batched, one part per crate: `crpg-edit`'s one
hint arm. Signed docs: `docs/architecture/crpg-data.md`,
`crates/crpg-data/AGENTS.md` (surface, optional-missing list, override-table
note).

## Errors and limits

| Limit | Number | Why |
|---|---|---|
| Condition nodes / depth | 256 / 32 | mirror `crpg-rules` `MAX_CONDITION_NODES`/`MAX_CONDITION_DEPTH`; depth bounded before recursion (T136b) |
| `duration_rounds` | `>= 1` (unchanged), exactly 1 under `lifetime` | whole-round effects (`combat.rs:361`); no two answers |
| `SlotDecl.id` | 1..=32 bytes, `[a-z0-9]+(-[a-z0-9]+)*` | T186's grammar and `MAX_SLOT_ID_BYTES = 32` precedent |
| `SlotDecl.capacity`, `RestKind` count, `fits`/`takes` lengths | `capacity >= 1`, rest unbounded | "lists with no kernel bound stay unbounded in data" (`crpg-data/AGENTS.md`, T016a); widest documented design is 3 kinds, 16 slots |
| Cost/recovery `amount` | `>= 1` (`fixed` may be negative) | `AbilityCost.amount` rule (`combat.rs:266`) |
| Clock minutes | `u32` per entry; `units * unit_minutes` must fit `u64` at run time or F3 refuses before advancing | the clock is one `u64` of minutes (Reading 12) |
| Condition stat values | `i32` | kernel `StatValue::Int` |

`not_executed` rows to add (`runnable.rs:74-313`; owner `F3` on each):

| family | pattern | condition | status |
|---|---|---|---|
| `crpg.effect` | `/lifetime` | `Present` | `no run time applies a permanent or while-equipped lifetime` |
| `crpg.effect` | `/modifiers/*/when` | `Present` | `no run time reads a modifier's condition` |
| `crpg.item` | `/equip` | `Present` | `no run time fits an item to a slot` |
| `crpg.item` | `/while_equipped` | `NonEmpty` | `no run time applies a while-equipped effect` |
| `crpg.item` | `/abilities` | `NonEmpty` | `no run time grants an item's abilities` |
| `crpg.creature` | `/equipped` | `NonEmpty` | `no run time reads a creature's equipped items` |
| `crpg.ability` | `/item_costs` | `NonEmpty` | `no run time pays an ability's item cost` |
| `crpg.ruleset` | `/slots` | `NonEmpty` | `no run time uses equipment slots` |
| `crpg.ruleset` | `/rests` | `NonEmpty` | `no run time reads a declared rest kind's recovery or clock cost` |

Nine rows move the count pin 34 -> 43 (`crpg-data/tests/runnable.rs:1281`
`EXPECTED_NOT_EXECUTED: [NotExecutedRow; 34]`, `:1321`
`assert_eq!(NOT_EXECUTED.len(), 34)`, and `crpg-data/AGENTS.md` "34 rows after
T211b"). A wiring task never deletes an existing row.

## What must not change

Absence means exactly today's behaviour (B-1, B-16, B-19); every existing
document re-encodes byte for byte; no golden moves (nothing under
`crates/crpg-testkit/goldens/`, `crates/crpg-sim/tests/goldens/`, `campaigns/`,
`rulesets/`, `crpg-data/tests/fixtures/`); tags `crpg.item/2`,
`crpg.creature/1`, `crpg.effect/1`, `crpg.ability/2`, `crpg.ruleset/2` unchanged
with no migration edge (`crpg-data/AGENTS.md:55-60`); `schema_versions()` stays
23 families (`migrations/mod.rs:79-103`) and `generated_schemas()` 25 files
(`schema.rs:90`).

Existing pinned values that change: `crpg-data/tests/runnable.rs:1281`
(`[NotExecutedRow; 34]` -> `[NotExecutedRow; 43]`, plus the nine array rows)
and `:1321` (`34` -> `43`). That is all I could establish by search (no cargo
runs in this doc slot). Generated schema files gain `properties` entries (and
`effect`'s `lifetime`) — S-set human review, not a pinned test value. Existing
type literals gain `None` fields (the T143a four-list rule: `round_trip.rs:281`,
`tests/support/migration_gate.rs:433`, `schema_drift.rs`, and field lists in
`rt_fields_contract.rs`/`preview_fields.rs`/`lifecycle_fields.rs`). Searches
run: `grep -rn "duration_rounds" crates` (35 hits, all decode unchanged under
my pick), `grep -rn "NOT_EXECUTED" crates/crpg-data/tests` (the two pins),
`grep -rn "preview: None," crates/crpg-data` (the two construction sites). If
Q1-B is chosen instead, `crpg-sim/src/combat/definition.rs:442,712`,
`start.rs:679`, `crpg-game/src/digest.rs:189`,
`crpg-edit/src/intent/recipes.rs:817` and ~15 test literals move too.

## Assumed of the other part

T171a2 may assume: `ConditionWire` is the prerequisite shape (subject = the
candidate creature); grants refer to `crpg.effect` under the same lifetime
rules (`misplaced_effect` extends to a grant site); pre-mades are creatures
with `equipped`. This part assumes of T171a2 and does not design: grants and
choices name effects and abilities by ULID; no grant site attaches
`while_equipped` effects; a step that equips reuses `EquipEntry`. Assumed of
the unwritten F0 contracts (D106, `tasks/DECISIONS-D106.md:5`): F0b's registry
accepts the `rest.take` signature change and republishes `identity()`; F0q's
`ENGINE_NAMESPACES` (`ir.rs:312-315`) holds `item`/`rest` and stays closed;
A2.1/F3 add the campaign clock as `u64` game-time minutes (`CampaignState`,
`crpg-sim/src/campaign.rs:31-39`, has none today); item instances reach the
protocol at v6 with F5 (`docs/adr/0039-crpg-range-and-scope.md:766-771`), so
`EquipEntry.changes` is data-only until then.

## Out of scope

Any code, `tasks/` or ADR edit (doc slot); `crpg-sim` run time (F3: equip
handlers, rest recovery, clock advance, effect attach/detach); reactions and
damage routing (T171a3); creation/progression shapes (T171a2); containers
(8.4), grid (8.6), durability (8.3), encumbrance math (8.2); the `crpg-rules`
change itself (Q2); the two rulesets' full authoring (T171f); per-unit healing
progression; interruption and watches.

## Open questions for the architect

1. **Q1 Effect lifetime mechanism (user only: changes an existing field's
   contract).** (A) additive `lifetime` + `duration_rounds == 1` convention;
   (B) `duration_rounds` required-nullable and exclusive with `lifetime`
   (cleaner, breaks `crpg-sim`/`crpg-game`/`crpg-edit` at compile time — the
   T017a precedent); (C) `crpg.effect/2` tag bump (migration edge, fixture
   bytes move). Pick: **A**.
2. **Q2 The stat condition's kernel leaf.** (A) add `ConditionExpr::StatCmp`
   (needs an L5 waiver); (B) tag-only conditions now (fails "tag and stat");
   (C) evaluate stats outside the kernel in F3 (two evaluators). Pick: **A**.
3. **Q3 Item costs location.** (A) `Ability.item_costs`; (B) widen
   `AbilityCost` with nullable `pool` (one ordered list, loses `Copy`).
   Pick: **A**.
4. **Q4 Item stats in expressions (8.2).** (A) leave `ExprWire` alone;
   (B) `ItemsSum { stat, scope }` now plus its kernel twin. Pick: **A**.
5. **Q5 "Until the next rest".** (A) site rule on `RestKind.grants` plus
   `removes`; (B) `LifetimeWire::UntilRest`. Pick: **A**.
6. **Q6 Slot vocabulary.** (A) literal slot ids as slot tags; (B) a two-level
   tag vocabulary for "any hand". Pick: **A**.
7. **Q7 Item equip requirements.** (A) leave out; (B) add `Item.requires`
   now. Pick: **A**.
8. **Q8 Placement overrides (user only: changes the override surface).** New
   creature/item fields must join `inventory::override_field`
   (`inventory.rs:452`) or `override_table_covers_prefab_fields`
   (`tests/placement_overrides.rs:736`) fails. (A) join all five and add
   `/placements/*/overrides/*` rows as `/inventory` has (`runnable.rs:82-88`);
   (B) teach the test a non-overridable list (weakens a drift guard).
   Pick: **A**.
9. **Q9 `misplaced_effect` vs no code.** (A) one code + one `crpg-edit` hint
   arm; (B) no check, F3 refuses at attach time (silent bad data). Pick: **A**.
10. **Q10 Build split (user only: sets worker runs).** Four runs (Reading 14);
    one run per field group; not one run for all. Pick: **A**.

## Agent log

- 2026-12-27 (UTC) · opencode-go/mimo-v2.6-pro + T171a1-draft-b · Wrote the blind equipment-and-rests contract draft (conditions, lifetimes, slots, item costs, rest kinds, operation signatures) with file:line cites, two ruleset examples, tests per behaviour and ten open questions, so the architect can merge it with the second draft.
