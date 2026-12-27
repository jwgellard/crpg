# T171a3 draft A: combat extras (reactions, damage routing, target stats in a roll)

Base: `mgr/session-160-batch`. Doc slot, no cargo, no code. Claims cite this base; T171a1/T171a2 are approved contracts whose code is not at this base (cite the task). `Uxx` means `000000000000000000000000xx` (uppercase hex); fixture **S** is `campaigns/fixtures/combat_srd` (`campaigns/fixtures/combat_srd/rulesets/srd-lite.json`).

## Readings

1. **Target stats in a roll exist today.** `DefenseWire::TargetStat { stat }` is at `crates/crpg-data/src/combat.rs:237-240`, decoded at `combat.rs:999-1060`, checked as a declared non-health `Int` stat at `crates/crpg-data/src/validation.rs:786-814`, planned as `Against::Stat { entity: target, .. }` at `crates/crpg-sim/src/combat/plan.rs:156-166`, interned at `crates/crpg-sim/src/combat/resolve.rs:174-176`, queried on the defender view at `crates/crpg-rules/src/resolution.rs:555-609`; margin is `actor_total - against` (`resolution.rs:699-703`). The ADR-0039 row 6.2 note (`docs/adr/0039-crpg-range-and-scope.md:1432`) is stale at this base. See B-1 for what remains of "skill minus target defence".
2. **What today's shapes can and cannot say.** `ActorStat { stat }` puts an actor stat on the against side, so `roll - skill` (roll-under with `min_margin` bands, `OutcomeTable` bands tested at `resolution.rs:702`) is expressible today. `TargetStat` puts one target stat on the against side; `bonus_stats` are actor-only (`combat.rs:249-254`, validated `validation.rs:816-830`, queried on the actor at `plan.rs:198-213`). No field adds a target stat to the actor total, and a `StatDecl.derived` expression reads no target (`combat.rs:82-90`, `:128-175`). So "d100 <= skill - target defence" is absent; "d20 + bonus >= target defence" is present. Least addition: one optional list `Ability.target_bonus_stats` (B-1).
3. **Reaction shapes are absent.** `grep -rnEi "reaction|opportunity|interrupt|riposte" crates/crpg-*/src` finds no hits (`docs/reviews/F2-combat-extras-facts.md:82`); `Trigger` (`crates/crpg-data/src/ir.rs:76-120`) and `EXECUTABLE_SET.triggers` (`ir.rs:305-310`) carry no combat-reaction kind; `Ability` (`combat.rs:649-705`) and `Ruleset` (`combat.rs:370-420`) have no reaction field. Pools (`combat.rs:220-228`) with `RefreshWire::OnRoundStart` (`combat.rs:194`) and `AbilityCost` (`combat.rs:257-267`) already express "one reaction per round" and "paid from action points" as plain data, with nothing named reaction in the engine.
4. **No reaction window runs today.** `resolve_use` rolls, applies damage, death and effects synchronously and advances only afterwards (`resolve.rs:107-149`, `:241-276`); there is no hook dispatcher (`crates/crpg-rules/src/resolution.rs:14-15`). Timing in both modes is F3's (ADR-0039 F3, `:1825`); this contract writes data only.
5. **Damage lands on health only.** `DamageEntry` has `outcome`, `amount`, optional `dice` (`combat.rs:636-644`); damage is `saturating_sub` on `Combatant.health` (`resolve.rs:247-267`, `:297-312`). Searches for damage types/resistance/routing/hit location return one comment only (`F2-combat-extras-facts.md:83`).
6. **Stat vs pool.** Creature stats persist on the record (`crates/crpg-data/src/document.rs:139-170`, `:154`) and are fixed point on the wire; pools exist only inside an encounter with an authored refresh (`combat.rs:190-228`; `F2-combat-extras-facts.md:152`).
7. **Reuse, do not redefine.** T171a1 owns `ConditionWire` (word/adjacent enums, `has_tag`, `stat`, `not`, `all`, `any`), `MAX_CONDITION_NODES` 256, `MAX_CONDITION_DEPTH` 32 and `check_condition` (`tasks/T171a1.md:72-87`, `:228-252`). T171a2 owns N10–N13 and pins 47 rows at its end (`tasks/T171a2.md:528-536`, `:789`); its types are not used here.
8. **Additive at the current tag (D32c).** Optional-missing fields join `/2` with no edge when absence equals today and old documents re-encode byte for byte (`crates/crpg-data/AGENTS.md`, "Wire and validation traps"; `tasks/T171a1.md:215-226`).
9. **Fixtures are read-only.** S is 17 files/14 indexed objects (`crates/crpg-data/tests/srd_content.rs:61`, `:72-75`); `srd-lite` ruleset U16 has pools U1E/U1F and stats might/guile/resolve/ward/health (S `rulesets/srd-lite.json`); `heavy` U17 uses `target_stat` `ward` (S `abilities/heavy.json`). The examples below add in-memory documents only.

## Interface

Derives unless stated: `Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema`. Structs carry `#[serde(deny_unknown_fields)]`. Payload enums are adjacent `tag="type"`, `content="value"`, `rename_all="snake_case"`, every variant carrying a payload (derived exact, the `ItemSelectWire`/`ExprWire` form, `tasks/T171a1.md:215-226`). Plain word enums are `Copy`, `rename_all="snake_case"` strings (the `ItemScopeWire` form). Every new `Option` is `#[serde(default, skip_serializing_if = "Option::is_none")]`: absent or `null` reads as `None` and writes no key (`crates/crpg-data/tests/kernel_surface.rs:411`); schema not required. New types live in `crates/crpg-data/src/combat.rs`; `lib.rs:31` (`pub use combat::*`) already re-exports them.

### `combat.rs` — reactions (on `Ability`)


```rust
pub const MAX_DAMAGE_ROUTES: usize = 8;

/// Trigger of a reaction. Closed; `after_attacked` is reserved (GD5), not a variant.
pub enum ReactionTriggerWire { LeaveReach, Targeted } // word enum

pub enum ReactionOfferWire { Offered, Automatic }       // word enum; absent = Offered
pub enum ReactionDefaultWire { Decline, Answer }        // word enum; absent = Decline
pub enum ReactionOrderWire { Authored, Initiative }     // word enum; absent = Authored
pub enum ReactionTargetWire { Source, Any }             // word enum; absent = Source

/// Reaction marker and authored choice data (GD5, L4).
pub struct ReactionWire {
    /// What offers the reaction (required).
    pub trigger: ReactionTriggerWire,
    /// Reach in raw fixed-point metres; required > 0 for leave_reach; absent on targeted = no limit.
    #[schemars(with = "Option<i32>")] #[schemars(extend("x-fixed-point" = true))]
    pub reach: Option<Fx16_16>,
    /// Reactor-side condition from T171a1 (tags and stats); absent = always.
    pub condition: Option<ConditionWire>,
    /// Asked of the owner (Offered) or answered by data (Automatic).
    pub offer: Option<ReactionOfferWire>,
    /// No-answer outcome for an offered reaction; refused with Automatic.
    pub default: Option<ReactionDefaultWire>,
    /// Order among reactors eligible for one trigger.
    pub order: Option<ReactionOrderWire>,
    /// What the answer may target.
    pub target: Option<ReactionTargetWire>,
    /// Whether this reaction may answer a reaction's consequence; absent = false.
    pub answer_reaction: Option<bool>,
}
```

`Ability` (`combat.rs:649-705`): append after T171a1's `item_costs` (which follows `range`, `tasks/T171a1.md:286-296`):

```rust
pub struct Ability { /* … range, item_costs, then: */
    /// Distinct non-health int stat names read from the target and added to this roll.
    pub target_bonus_stats: Option<Vec<String>>,
    /// Present marks this ability as a reaction (not offered as a turn action); absent = ordinary.
    pub reaction: Option<ReactionWire>,
}
```

### `combat.rs` — damage routing (on `DamageEntry`)

```rust
/// One routing entry's target: a declared stat or a ruleset pool template.
pub enum RouteTargetWire { // derived adjacent, both variants carry a payload
    Stat { stat: String },          // {"type":"stat","value":{"stat":"endurance"}}
    Pool { /* x-ref-kinds = POOL_REF_KINDS */ pool: Ulid }, // {"type":"pool","value":{"pool":"U71"}}
}

/// How much of the remaining damage one route entry absorbs; absent = All.
pub enum RouteTakeWire { // Serialize/JsonSchema derived; hand Deserialize (DefenseWire form, combat.rs:999-1060)
    All,                                  // {"type":"all"}
    Flat { amount: u32 },                 // {"type":"flat","value":{"amount":3}}
    Share { num: u32, den: u32 },         // {"type":"share","value":{"num":1,"den":2}}
}

/// One ordered routing entry; absent `take` means All.
pub struct RouteWire {
    pub target: RouteTargetWire,
    pub take: Option<RouteTakeWire>,
}
```

`DamageEntry` (`combat.rs:636-644`): append after `dice`:

```rust
pub struct DamageEntry { /* … outcome, amount, dice, then: */
    /// Ordered routing list; absent = one All entry on the ruleset's health stat.
    pub route: Option<Vec<RouteWire>>,
}
```

No new `Ruleset` field; reaction pools are ordinary `Ruleset.pools` templates (`combat.rs:394`). No new document family, no tag change, no migration edge.

## Behaviour

- **B-1 Target stats in a roll.** `DefenseWire::TargetStat` is unchanged and already satisfies roll-over "roll + bonus >= target defence" (Readings 1). What remains of rows 6.2 and K6 "skill minus target defence" is the roll-under case. `Ability.target_bonus_stats`, when present, is a nonempty list of distinct nonempty names; each must be a declared non-health `Int` stat of the owning ruleset (the `valid_stat` predicate, `validation.rs:753-759`). At run time F3 adds each named stat's value read from the target view to the actor's roll total in the same fold as `bonus_stats`, before margin (`resolution.rs:632-643`, `:699-703`); margin becomes `roll + actor bonus_stats + target target_bonus_stats - against`. With `defense: actor_stat skill`, `target_bonus_stats: ["dodge"]` and bands `[MIN -> success, 1 -> failure]` (the `focus-table` form, S `outcome_tables/focus_table.json`), a success is `roll <= skill - dodge`. The list is additive to every defense kind (no special case); because `Some([])` is refused (R5), it must be absent when the ability has no target: a nonempty list with `requires_target == false` is refused at read time (R6). Absent means today's roll exactly. No `DefenseWire` variant is added, so its hand decoder (`combat.rs:999-1060`) is untouched.
- **B-2 Reaction answers are ordinary abilities, marked.** `Ability.reaction` present marks the ability as a reaction: it is answered only through a reaction window (F3), never offered as a turn action. There is no separate reaction record and no separate flag; an ability cannot be both a turn ability and a reaction (write two abilities instead). Everything else on the ability (`dice`, `attribute`, `outcome_table`, `damage`, `effect`, `defense`, `bonus_stats`, `target_bonus_stats`, `requires_target`, `allow_self_target`) is unchanged and used as its own answer roll (F3).
- **B-3 Reaction triggers (GD5).** `ReactionWire.trigger` is a closed word enum with exactly `leave_reach` and `targeted`. `after_attacked` is reserved and not a variant: it is refused at read time like any other unknown trigger word (`Malformed` from decoding, naming the field path and the expected variants). Adding a later kind is an additive enum variant at the current tag (D32c). Trigger `leave_reach` means a creature leaves the reactor's reach; `targeted` means another ability chooses this creature as its target.
- **B-4 Who reacts, reach, condition.** The reactor is the trigger's subject: for `leave_reach`, the creature whose reach is being left; for `targeted`, the targeted creature. No field selects another reactor now (allied reactors are an additive field later; open question 3). `reach` is a raw positive fixed-point distance in the `Ability.range` form (`combat.rs:700-704`): required and `> 0` for `leave_reach`; for `targeted`, absent means no authored distance limit and present must be `> 0`. `condition`, when present, is a T171a1 `ConditionWire` evaluated on the reactor (tags and stats), checked by T171a1's `check_condition` (`tasks/T171a1.md:72-87`); absent means always true. Every reaction condition is evaluated before the window offers anything (F3).
- **B-5 Reaction answer and cost.** The answer targets: `target` absent or `source` = the trigger source (the creature that left reach; the creature that targeted the reactor); `any` = any legal target under the ability's existing `requires_target` and `allow_self_target` rules (F3 chooses/offers). The answer spends the ability's ordinary `cost` from `pools[0]` and `extra_costs` from named pools (`combat.rs:257-267`, `:671-674`), with ordinary refresh. "One reaction per round" is a pool with `max: 1` and `refresh: {"type":"on_round_start"}` spent by the reaction's cost; "reactions paid from action points" is a cost on the action-point pool. Nothing in the engine is named reaction. `answer_reaction` absent means false: a reaction may not answer a trigger caused by another reaction's consequence; true allows it (the chain is still bounded by pools).
- **B-6 Reaction choice (L4).** `offer` absent or `offered`: the server asks the reactor's controlling seat (L4, `docs/adr/0039-crpg-range-and-scope.md:285-290`); `automatic`: the authored data answers without asking. `default` absent or `decline`: no answer means no reaction; `answer`: no answer means the reaction is taken. `default` present with `automatic` is refused at read time. `order` absent or `authored`: when several reactions are eligible for one trigger they are offered in authored order (abilities list order, then reaction declaration order); `initiative`: in current timeline order (`docs/adr/0029-kernel-range-and-time-model.md:181-271`, T1–T16). What a window does with those data — timing in TB and RT, staging and commit, timeout, and the operation id that carries the answer (A1.1/A1.2) — is F3/F0, not here.
- **B-7 Damage routing list.** `DamageEntry.route` absent means exactly today: one `all` entry on the ruleset's `health_stat`. Present means an ordered list of 1..=8 entries applied in order to one damage total (B-8). Each entry names either `stat` (the ruleset's `health_stat` or a declared non-health `Int` stat, the `valid_stat` predicate plus health, `validation.rs:753-759`) or `pool` (a template id in the owning ruleset's `pools`, never the object index). A list target appears at most once. A `route` on `failure` or `critical_success` entries is allowed like any other outcome; F3 computes damage per outcome first (`resolve.rs:297-312`) then routes it.
- **B-8 How one route applies.** For each entry in order, `remaining` is the damage left; `available` is the target's current value (stat or pool current, floor 0). The absorbed amount is: `all` = `min(remaining, available)`; `flat{amount}` = `min(remaining, amount, available)`; `share{num,den}` = `min(remaining, floor(remaining * num / den), available)` computed in `u64` then clamped. The target drops by the absorbed amount, never below 0; `remaining -= absorbed`; the next entry receives `remaining`. After the last entry any remaining damage is discarded (no implicit health entry when a list is present). A stat's floor and a pool's current floor are 0; a pool's `max` and refresh are untouched by damage. **Death:** if the route targets `health_stat` and its value reaches 0 at any entry, the creature is dead (F3 sets the dead flag as today, `resolve.rs:252-267`); later entries are not applied and the remainder is discarded. A route that never lists `health_stat` cannot kill from damage. Everything here is the authored meaning F3 implements; no sim code changes in this task.
- **B-9 Plain-data compositions (GD7).** Armour before health: `[stat armour all, stat health all]`. Endurance before health: `[stat endurance all, stat health all]`. Per-zone armour: one list per zone stat, e.g. `[stat body_armour all, stat health all]` versus `[stat head_armour all, stat health all]` (Example ii). Flat armour buffer: `[stat armour flat N, stat health all]` or a pool `[pool armour_pool all, stat health all]` where the pool refreshes by `ActionPoolTemplate.refresh`. Why both stat and pool: stats persist on the creature record across encounters (`document.rs:154`) so armour/endurance damage persists and rests can recover it (T171a1 rest recovery targets stats); pools exist only inside an encounter and carry the only authored refresh (`combat.rs:190-228`), so turn/round buffers are pools.
- **B-10 Hit-location seam only.** No location field, tag vocabulary or selection rule is added. The seam is: a damage entry already owns a complete ordered route list independent of who calls it, so a later hit-location task adds one optional-missing field to `DamageEntry` (for example a list of `(zone tag, route list)` pairs, using existing tags, `document.rs:156`, `:190`) and selects a route list from it; `RouteWire`, `RouteTakeWire` and `RouteTargetWire` stay unchanged. Until then a statically chosen zone list (Example ii) is plain data.
- **B-11 Damage types and resistance left open.** Neither GD5 nor GD7 names them (`docs/adr/0039-crpg-range-and-scope.md:456-467`), and the fact pack finds no prior quote (`F2-combat-extras-facts.md:81-84`). No `damage_type` or `resistance` field is added. This does not force a later break: a type on `RouteWire` or `DamageEntry` and a resistance stat or table would each be a new optional-missing field or additive word-enum variant at the current tag (D32c), and absent still means untyped. `RouteWire` is a struct precisely so such fields append without changing existing fields.
- **B-12 Placement, serde and schema.** All fields live on existing tags: `Ability` `/2` (`combat.rs:649-705`) gains `target_bonus_stats`, `reaction`; `DamageEntry` (nested, no own tag, `combat.rs:636-644`) gains `route`; new types are in `combat`. No new family (`AGENTS.md`, D32c). Word enums derive string serde; `RouteTargetWire` derives adjacent payload serde; `RouteTakeWire` uses a hand `Deserialize` enforcing exact key sets per variant (`{"type":"flat","value":{"amount":1,"x":0}}` and missing keys fail); structs deny unknown fields. Schema: `ability.schema.json` is regenerated by the generator only and gains optional `target_bonus_stats`, `reaction` and `$defs` `ReactionWire`, `ReactionTriggerWire`, `ReactionOfferWire`, `ReactionDefaultWire`, `ReactionOrderWire`, `ReactionTargetWire`, `RouteWire`, `RouteTargetWire`, `RouteTakeWire`; `reach` carries `x-fixed-point`; the route pool field carries `x-ref-kinds` from `POOL_REF_KINDS`. `ruleset.schema.json` is unchanged.
- **B-13 Validation and references.** Read-time checks are `Malformed` in `validate_local` (`document.rs:633`, Ability arm `combat.rs:1690-1775`), appended as the new last checks in this order: `target_bonus_stats`; `reaction`; then `damage[i].route` in authored order. Cross-document findings are in `walk_combat` (`validation.rs:717`), reuse existing codes (`unknown_stat`, `unknown_pool`), and skip orphan abilities as today. The route pool is a reference in the one private inventory table with the pool-template policy (as `extra_costs`), resolved against the owning ruleset's `pools`; no second reference list. Tables and precedence are in Validation.
- **B-14 `not_executed` rows.** `runnable::NOT_EXECUTED` (`crates/crpg-data/src/runnable.rs:74-313`) gains four rows owned by `F3`, appended after T171a2's N13 (`tasks/T171a2.md:528-536`): N14–N17 in Validation. The count is 34 at this base, 47 after T171a1 and T171a2, and 47 + 4 = 51 after this task ("plus 4").
- **B-15 Compatibility and literal pins.** Absence of every new field means today's behaviour and today's bytes: no migration edge, no tag bump, existing documents (including S) re-encode byte for byte, no golden moves. The new public `Ability` fields (`target_bonus_stats`, `reaction`) break every `Ability { … }` struct literal: 21 at this base — 15 in `crpg-data` (src tests/helpers), 1 `crates/crpg-cli/src/main.rs`, 2 `crates/crpg-edit/src/intent/recipes.rs`, 3 `crpg-script` tests. The new `DamageEntry` field (`route`) breaks every `DamageEntry { … }` literal: 35 at this base — 16 in `crpg-data`, 1 `crpg-cli/src/main.rs`, 1 `crpg-edit/src/intent/recipes.rs`, 2 `crates/crpg-net/tests/events_v2.rs`, 15 in `crates/crpg-sim/tests/{combat,combat_multi,combat_self_kill,history}.rs`. No `Ruleset` literal breaks (no `Ruleset` field). Each literal gets `target_bonus_stats: None`, `reaction: None` or `route: None`; tests listed in "What must not change" whose pinned arrays/keys/counts change are edited in the same task.

## Validation

### Read-time (`Malformed`, positioned; first failure in the B-13 order)

| # | Rule | Message (names the kind) |
|---|---|---|
| R1 | `reaction.trigger` not `leave_reach`/`targeted` (incl. reserved `after_attacked`) | serde unknown-variant decode error naming the field and expected words |
| R2 | `leave_reach` without `reach`, or `reach` raw `< 1` on either trigger | `reaction trigger leave_reach requires a positive reach` / `ability reaction reach must be positive` |
| R3 | `reaction.default` present while `offer` is `automatic` | `reaction default needs an offered reaction` |
| R4 | `reaction.condition` violates T171a1 rules (limits 256 nodes/32 depth, empty tag, stat shape) | T171a1's `check_condition` messages, `what` = `ability reaction` |
| R5 | `target_bonus_stats` is `Some` but empty, has a blank or duplicate name | `ability target_bonus_stats must be a nonempty list of distinct nonempty names` (parallel to `combat.rs:1737-1742`) |
| R6 | nonempty `target_bonus_stats` with `requires_target == false` | `ability target_bonus_stats requires a target` |
| R7 | `route` present with 0 entries or more than `MAX_DAMAGE_ROUTES` (8) | `ability damage route must have 1 to 8 entries` |
| R8 | two route entries name the same stat or the same pool | `ability damage route target appears twice` |
| R9 | route stat name empty; `flat.amount == 0` | `damage route stat must be nonempty` / `damage route flat amount must be at least one` |
| R10 | `share` with `den == 0`, `num == 0`, or `num > den` | `damage route share needs 1 <= num <= den` |
| R11 | `RouteTakeWire` wrong/missing/extra key | serde strict decode error naming the variant; `pool` ULID syntax is the existing core decoder's error |

Limit rationale: 8 route entries because a route is an authored linear walk of a few buffers then health; it mirrors `MAX_ENGAGE_TRIGGERS = 8` (`combat.rs:802`) and keeps the route walk bounded. `target_bonus_stats` uses the existing unbounded-list convention of `bonus_stats` (`combat.rs:699`) with no new count.

### Semantic (`validate`, `walk_combat`; codes existing, none new)


| # | Finding | Pointer |
|---|---|---|
| V1 | `unknown_stat`: a `target_bonus_stats` name fails `valid_stat` (`validation.rs:753-759`) | `/target_bonus_stats/{i}` |
| V2 | `unknown_stat`: a `reaction.condition` stat leaf fails `valid_stat` (T171a1 condition stat rule applied to the reactor ruleset) | `/reaction/condition/...` |
| V3 | `unknown_stat`: route stat is neither `health_stat` nor a `valid_stat` declared non-health int stat | `/damage/{i}/route/{j}/target/value/stat` |
| V4 | `unknown_pool`: route pool is not a template id in the owning ruleset's `pools` | `/damage/{i}/route/{j}/target/value/pool` |

No new `DiagnosticCode`: every failure is either a single-document shape rule (`Malformed`, existing crate rule) or reuses `unknown_stat`/`unknown_pool` exactly as `bonus_stats`, `defense` and `extra_costs` do (`validation.rs:786-847` and the `unknown_pool` walk, `tasks/T171a1.md`-adjacent `crates/crpg-data/AGENTS.md` "Second-ruleset vocabulary"). Pointers are logical JSON pointers into the ability/product; one diagnostic per bad target. Orphan abilities (not listed by any ruleset) skip V1–V4 as they skip today's stat checks.

### `not_executed` rows (owner `F3`, `Condition::Present`, appended after N13)


| # | Family | Pointer | Status text (matches serialized shape) |
|---|---|---|---|
| N14 | `crpg.ability` | `/reaction` | `no run time opens a reaction window` |
| N15 | `crpg.ability` | `/reaction/condition` | `no run time reads a reaction's reactor condition` |
| N16 | `crpg.ability` | `/damage/*/route` | `no run time routes damage to a pool or stat` |
| N17 | `crpg.ability` | `/target_bonus_stats` | `no run time reads a target-side stat in a roll` |

`not_executed_findings` messages end `; owner: F3` by the existing form (`runnable.rs:723`). All four are `NotExecuted` warnings in `validate_runnable`, never in `validate`.

## Example documents

(i) **`srd-lite` (d20, plain hit points).** R+ is S's ruleset U16 with one pool appended to `pools`: `{"id":"U71","max":1,"refresh":{"type":"on_round_start"}}`, and its `abilities` extended with `U70`,`U73`; two ability documents added in memory (no fixture file changes); S's outcome tables U19/U1A are reused. Plain hit points: no damage entry carries `route`, so all damage lands on `health`. Reactor condition uses the T171a1 `has_tag` wire (`tasks/T171a1.md:228-252`).

```json
{"schema":"crpg.ability/2","id":"U70","slug":"opportunity","name":"fixture.opportunity",
 "dice":"2d6","attribute":"might","outcome_table":"U19",
 "damage":[{"outcome":{"type":"failure"},"amount":0},{"outcome":{"type":"success"},"amount":3},
           {"outcome":{"type":"critical_success"},"amount":5}],
 "cost":0,"extra_costs":[{"pool":"U71","amount":1}],"ends_turn":false,
 "defense":{"type":"target_stat","value":{"stat":"ward"}},
 "requires_target":true,"allow_self_target":false,
 "reaction":{"trigger":"leave_reach","reach":196608,
             "condition":{"type":"has_tag","value":"armed"},
             "offer":"offered","default":"decline","order":"authored","target":"source"}}
{"schema":"crpg.ability/2","id":"U73","slug":"shield_ward","name":"fixture.shield-ward",
 "dice":"2d6","attribute":"resolve","outcome_table":"U1A",
 "damage":[{"outcome":{"type":"success"},"amount":0},{"outcome":{"type":"failure"},"amount":0}],
 "cost":0,"extra_costs":[{"pool":"U71","amount":1}],"ends_turn":false,
 "defense":{"type":"constant","value":10},
 "requires_target":true,"allow_self_target":false,
 "reaction":{"trigger":"targeted","condition":{"type":"has_tag","value":"shield"},
             "offer":"automatic","target":"source","answer_reaction":false}}
```

`locale/en.json` gains `fixture.opportunity`, `fixture.shield-ward` in memory; each test that adds one adds its keys. S itself validates with no new findings. (ii) **Classless percentile with action points, armour before health in two zones** (read alone; new docs U74–U79, locale keys `fixture.percentile`, `fixture.percentile-table`, `fixture.strike`, `fixture.head-blow` added in memory). AP pool U75 max 3 on turn start; roll-under `1d100 <= skill - dodge` via `actor_stat skill` + `target_bonus_stats ["dodge"]` (B-1); success band `MIN -> 1` means `margin <= 0`; body and head zones are two route lists, body armour then health, head armour then health.


```json
{"schema":"crpg.ruleset/2","id":"U74","slug":"percentile","name":"fixture.percentile",
 "package":"percentile","version":"0.1.0","health_stat":"health","attributes":["agility"],
 "stats":[{"kind":"int","name":"agility"},{"kind":"int","name":"skill"},
          {"kind":"int","name":"dodge"},{"kind":"int","name":"body_armour"},
          {"kind":"int","name":"head_armour"},{"kind":"int","name":"health"}],
 "pools":[{"id":"U75","max":3,"refresh":{"type":"on_turn_start"}}],
 "abilities":["U78","U79"]}
{"schema":"crpg.outcome-table/1","id":"U77","slug":"percentile-table",
 "name":"fixture.percentile-table",
 "bands":[{"min_margin":-9223372036854775808,"outcome":{"type":"success"}},
          {"min_margin":1,"outcome":{"type":"failure"}}],"natural_rules":[]}
{"schema":"crpg.ability/2","id":"U78","slug":"strike","name":"fixture.strike",
 "dice":"1d100","attribute":"agility","outcome_table":"U77",
 "damage":[{"outcome":{"type":"failure"},"amount":0},
           {"outcome":{"type":"success"},"amount":6,
            "route":[{"target":{"type":"stat","value":{"stat":"body_armour"}},"take":{"type":"all"}},
                     {"target":{"type":"stat","value":{"stat":"health"}}}]}],
 "cost":2,"extra_costs":[],"ends_turn":true,
 "defense":{"type":"actor_stat","value":{"stat":"skill"}},"target_bonus_stats":["dodge"],
 "requires_target":true,"allow_self_target":false}
{"schema":"crpg.ability/2","id":"U79","slug":"head-blow","name":"fixture.head-blow",
 "dice":"1d100","attribute":"agility","outcome_table":"U77",
 "damage":[{"outcome":{"type":"failure"},"amount":0},
           {"outcome":{"type":"success"},"amount":6,
            "route":[{"target":{"type":"stat","value":{"stat":"head_armour"}},"take":{"type":"all"}},
                     {"target":{"type":"stat","value":{"stat":"health"}}}]}],
 "cost":2,"extra_costs":[],"ends_turn":true,
 "defense":{"type":"actor_stat","value":{"stat":"skill"}},"target_bonus_stats":["dodge"],
 "requires_target":true,"allow_self_target":false}
```

Range rows, one line each (ADR-0039 rows 6.1–6.8, 7.1–7.7, 8.5, `:1431-1454`, `:1465`): **6.1** untouched. **6.2** said: `TargetStat` already covers roll-over; `target_bonus_stats` closes roll-under "skill minus target defence" (percentile with `actor_stat`). **6.3** AP pools/costs unchanged, said (pool U75, costs 2). **6.4** initiative untouched (= 4.5). **6.5** reaction trigger/answer/choice data said; window timing in TB/RT left to F3. **6.6** counters: `leave_reach`/`targeted` data said, `answer_reaction` bounds chains; `after_attacked` reserved, window and the later trigger left to F3/a later task. **6.7** morale checks: damage routing makes damage observable; pages on damage/death and effects left to F3/F0. **6.8** hit locations: seam only (B-10); location selection left to a later task. **7.1** single HP said (default route is health; Example i). **7.2** split endurance/health said (`[endurance all, health all]`); knocked-out state left to effects/pages. **7.3** per-limb health: route lists can name any declared stat; limb selection is the B-10 seam, left to hook/location work. **7.4** crippled limbs left (effects plus hit locations). **7.5** permadeath not in these shapes. **7.6** resurrection not here. **7.7** armour as separate buffer said (stat or pool entry before health; flat or all). **8.5** per-zone armour said (Example ii, one route list per zone stat); layered clothing is T171a1's slot `capacity`.

## Tests

Files: `crates/crpg-data/tests/combat_extras.rs` (new; wire, read-time, findings, rows, schema, examples) and the named literals/keys edits below. Each test fails on any other value. "R+" is S's ruleset U16 with Example (i) members; P = Example (ii) documents.

- `extras_wire_decodes_exactly` (B-3, B-12). Decode by value: `ReactionWire` with each trigger word and each offer/default/order/target word decodes and re-serializes equal; `{"trigger":"after_attacked"}` and `{"trigger":"hit"}` fail; unknown `offer` word fails; `RouteTakeWire`: `{"type":"all"}`, `{"type":"flat","value":{"amount":2}}`, `{"type":"share","value":{"num":1,"den":3}}` round-trip; `{"type":"flat","value":{"amount":2,"x":0}}`, `{"type":"flat"}`, `{"type":"share","value":{"num":1}}` fail; `RouteTargetWire` both forms round-trip and `{"type":"pool","value":{"pool":"U71","x":0}}` fails; an unknown field `"type"` inside a `RouteWire` fails (B-11: types not accepted today). Null on every new `Option` reads as absent and writes no key.
- `reaction_local_rules` (B-2, B-3, B-4, B-5, B-6). On U70: `reach` absent or `0` or `-1` with `leave_reach` → R2; `reach: -1` with `targeted` → R2; `{"trigger":"leave_reach","reach":1}` reads; `offer:"automatic"` + `default:"decline"` → R3; `automatic` alone reads; all words of `order`/`target`/`answer_reaction` read; `condition` with `has_tag ""` → R4 (T171a1 message, `what` contains `ability reaction`); condition with 256 nodes reads and 257 → T171a1 limit; `leaves_turn`-style unknown field fails. U70 decodes twice to the same bytes (order of keys canonical): `reaction` after `target_bonus_stats`, both after `range`/`item_costs`.
- `target_bonus_stats_local_rules` (B-1). On U78 (and S heavy U17 + `"target_bonus_stats":[]`): empty `[]` → R5; `["dodge","dodge"]` → R5; `[""]` → R5; `["dodge"]` with `requires_target:false` → R6; `["dodge"]` with `requires_target:true` reads and re-encodes; absent writes no key; U17 with `["ward"]` reads (non-health stat). Precedence: `[]` with `requires_target:false` gives R5.
- `route_local_rules` (B-7, B-8). On U78's success entry: `route: []` and 9 entries → R7; duplicate stat target, duplicate pool target, stat `endurance` = pool template id? (a stat and a pool with the same text are distinct kinds and allowed); empty stat → R9; `flat 0` → R9; `share` `num 0`, `den 0`, `num > den`, each → R10; `share 1/2`, `flat 1`, `all`, absent `take` read; health and non-health declared stats are both accepted cross-document (V3 test).
- `walk_combat_extras_findings` (B-1, B-4, B-7, B-13). On documents with P: `target_bonus_stats ["missing"]` → one `unknown_stat` at `/target_bonus_stats/0`; `["health"]` → V1 (health is not valid for `bonus_stats`-like lists); `["dodge"]` clean. U70 `condition` stat `{"type":"stat","value":{"stat":"nope","op":"at_least","value":1}}` → V2 at `/reaction/condition/value/...`; valid `might` clean. U78 route stat `"nope"` → one `unknown_stat` at `/damage/{i}/route/{j}/target/value/stat`, route stat `"health"` clean; route pool `{"type":"pool","value":{"pool":"U70"}}` (a real ability id, not a pool template) → one `unknown_pool` at `/damage/{i}/route/{j}/target/value/pool`; U75 clean. An orphan ability (removed from `ruleset.abilities`) gives none of V1–V4.
- `extras_absent_is_today` (B-15). Every file of S re-encodes to its input bytes; every `Ability`/`DamageEntry` value without the new fields serializes with no new key. The four pinned counts change as stated below.
- `rows_n14_n17` (B-14). `not_executed_findings` over R+ finds N14 at `/reaction`, N15 at `/reaction/condition`, N16 at `/damage/0/route`; over P finds N17 at `/target_bonus_stats` (and none on S). `NOT_EXECUTED.len()` is 51, last row N17; statuses are the exact texts in Validation.
- `extras_schema_fields` (B-12). `ability.schema.json`: `target_bonus_stats` and `reaction` in properties, not in `required`; `$defs` holds `ReactionWire`, `RouteWire`, `RouteTargetWire`, `RouteTakeWire` and the five word enums; `/$defs/ReactionWire/properties/reach` carries `x-fixed-point`; the route pool field has `x-ref-kinds` equal to `POOL_REF_KINDS`.
- `srd_reaction_example` (B-4, B-5, B-6, B-10). R+ with U70/U73 and their locale keys reads with zero `validate` findings; U70 triggers `leave_reach`, reach `196608`; U73 is `automatic`, `targeted`, `target: source`; both spend pool U71 by `extra_costs`; all damage entries have no route.
- `percentile_route_example` (B-1, B-9, B-10). P validates with zero findings; U78/U79 carry `target_bonus_stats ["dodge"]` and `defense actor_stat skill`; U78 route is body_armour then health, U79 head_armour then health; U75 is the only pool.
- `hit_location_seam` (B-10). A `DamageEntry` with an unknown field `routes_by_location` fails decoding today (no location field), while its `route` list decodes and re-encodes unchanged when wrapped in any outer carrier; `RouteWire`/`RouteTakeWire` fields are exactly those in Interface.

Existing tests whose pinned value changes (edit literally):
- `crates/crpg-data/tests/runnable.rs:1281`, `:1321` and `crates/crpg-data/tests/runnable_contract.rs:1006`, `:1046`: `NOT_EXECUTED` length and array length 47 (T171a2 end, `tasks/T171a2.md:789`) → 51.
- `crates/crpg-data/tests/schema_drift.rs:205-212`: ability optional list gains `target_bonus_stats`, `reaction`.
- `crates/crpg-data/tests/schema_annotations.rs:41` `EXPECTED` and the ability key list (`:44`, `:56`): add rows for the new string/int/ref leaves — at least `("ability.schema.json", "/$defs/ReactionWire/properties/reach", "fixed")`, `("ability.schema.json", "/$defs/RouteTargetWire/oneOf/1/properties/value/properties/pool", "ref:pool")` and plain `""` rows for the new word/string fields; `rt_fields_contract.rs:425-445` ability key list gains `reaction`, `target_bonus_stats`.
- `Ability {` and `DamageEntry {` literals in `crpg-data` tests and helpers (B-15 counts) gain `None`; no other pinned value changes, no golden moves.

## Owns

Files this task edits: `crates/crpg-data/src/combat.rs` (types, fields, `validate_local` rules), `crates/crpg-data/src/validation.rs` (`walk_combat` V1–V4), `crates/crpg-data/src/inventory.rs` (add the route pool reference to the single reference table with the pool-template policy), `crates/crpg-data/src/runnable.rs` (N14–N17), `schemas/ability.schema.json` (regenerated), `crates/crpg-data/tests/combat_extras.rs` (new) and the pinned-key/literal edits above, the `crpg-data` AGENTS/architecture docs signed per rule, and `None`/`route: None` literal edits in the dependent crates. Not owned: `tasks/`, ADRs, fixture bytes, goldens, `crpg-sim` logic. Parts, one crate each, ~20 minutes each, in order:


| part | crate | scope | schema? | literal edits |
|---|---|---|---|---|
| a | `crpg-data` | reaction + `target_bonus_stats` types, fields, local rules, B-1–B-6 tests | no | 15 `Ability` + 16 `DamageEntry` in-crate |
| b | `crpg-data` | `RouteWire` family, `DamageEntry.route`, local + `walk_combat` V1–V4, `inventory`, rows N14–N17, schema regen + drift/annotation/rt key edits, examples/tests | yes | included in a's counts |
| c | `crpg-cli` | `None` in 1 `Ability` + 1 `DamageEntry` literal, `src/main.rs` | no | 2 |
| d | `crpg-edit` | `None` in 2 `Ability` + 1 `DamageEntry` literals, `src/intent/recipes.rs` | no | 3 |
| e | `crpg-net` | `route: None` in 2 `DamageEntry` literals, `tests/events_v2.rs` | no | 2 |
| f | `crpg-script` | `None` in 3 test `Ability` literals | no | 3 |
| g | `crpg-sim` | `route: None` in 15 test `DamageEntry` literals | no | 15 |

(After a/b, c–g are needed for the workspace to build; no `crpg-sim` production file changes.) The manager decides whether a two-keys writer is needed for the S-set example tests.

## Errors and limits

Read-time errors: R1–R11 in Validation (all `Malformed`, each positioned in the ability document and naming the kind and value). Semantic: V1–V4 using existing `unknown_stat` / `unknown_pool`; no new `DiagnosticCode`; no new warning. Limits: `MAX_DAMAGE_ROUTES = 8` (rationale in Validation); `reach` a positive raw `i32` fixed-point value (`range` form, `combat.rs:700-704`); `flat.amount >= 1`; `share` `1 <= num <= den`, `den >= 1`; route stat names nonempty; continuation bounds from T171a1's conditions (256 nodes, 32 depth) are reused unchanged. `target_bonus_stats` and other new lists have no added count limit (the existing `bonus_stats` convention); `target_bonus_stats`/`bonus_stats` duplicate and empty checks stay as today (`combat.rs:1737-1742`). No cost, damage or schema-size ceiling changes.

## What must not change

- Existing public items and field order/types on `Ability`, `DamageEntry`, `DefenseWire`, `AbilityCost`, `ActionPoolTemplate`, `RefreshWire`, `ConditionWire`; `AbilityCost` stays `Copy`; `DamageEntry` stays non-`Copy` (`combat.rs:634`, `:258`).
- No new `CombatAction` variant, protocol intent, host `Intent` or `World` field (A0(b), `docs/adr/0039-crpg-range-and-scope.md:564-568`); no operation id, no hook, no dispatcher, no UI/odds preview; no `reaction` semantics in engine code.
- No new document family, schema version bump, migration edge or migration fixture change; no hand-edited schema; S (`combat_srd`) and `combat_basic` fixture bytes read-only; no golden moves (goldens listed `F2-combat-extras-facts.md:138-140`).
- No new `DiagnosticCode`; no new dependency; no `HashMap`/`HashSet`; no floats; no `unsafe`; no OS branch; `crpg-data` still never depends on `crpg-rules`/`crpg-sim`.
- `validate_runnable`'s existing rows and order unchanged except appended N14–N17; state 34 rows at base, 47 at T171a2 end, 51 after this task.
- Nothing in `tasks/` or ADRs is edited; every `crpg-data` doc edit is signed in its commit.

## Used from T171a1 and T171a2

From **T171a1** (approved; code not at this base): `ConditionWire`, `CompareWire`, `MAX_CONDITION_NODES = 256`, `MAX_CONDITION_DEPTH = 32` and `check_condition` at the reaction's reactor condition (`tasks/T171a1.md:72-87`, `:228-252`, test L1–L3 shapes); the `Ability` field placement rule (`item_costs` after `range`, ours after it, `:286-296`); the optional-field/serde and test-literal conventions (`:215-226`, Reading 17). T171a1's `slots`/`capacity` are not used here except the range-row mention of layers (8.5). Its `not_executed` rows N1–N9 are not renumbered. From **T171a2** (approved; code not at this base): only the row numbering and count (N13 last, 47 at its end, `tasks/T171a2.md:528-536`, `:789`) and its schema/literal edit pattern (`:789`); none of its types (`GrantWire`, options, choices, progressions, creation) is used or changed. **F0 assumptions (D106).** Contracts not yet written are assumed to: (i) keep the reaction choice as an engine operation registered later without any change to these data shapes (A1.1, `:573-589`); (ii) read target stats through the one rules view that already serves combat's action plan (A1.8, `:722-730`), so F3 adds target-side reads without new data; (iii) keep the TB/RT timeline and any reaction window in F3, not in data (GD12, `:487-493`); (iv) add hit locations and damage types additively under D32c (B-10, B-11); (v) never require a new `CombatAction` variant for reactions (A0(b)). If any F0 contract instead requires a tag change or a variant on an existing hand-decoded enum, stop and report rather than work around it.



## Out of scope

Reaction window and timing in TB/RT, operation ids and staging, AI/policy for answers, timeouts, allied reactors, `after_attacked`; applying routed damage, death and pool refresh in `crpg-sim` (F3); stat/pool recovery on rest (T171a1); hit-location system and per-limb health; damage types and resistance tables; armour layers (T171a1 slots); morale, counters beyond GD5's triggers; UI, odds preview, protocol, logs; any new document family; any code, `tasks/` or ADR edit.

## Open questions for the architect

1. **Target-stat addition shape.** Options: (A) `Ability.target_bonus_stats` (one optional list, no decoder change); (B) a new `DefenseWire` variant pairing actor and target stats (edit `combat.rs:999-1060`, variant-specific validation); (C) do nothing (leave roll-under "skill minus defence" unimplemented). **Pick A.**
2. **Reaction marker vs record.** (A) optional `Ability.reaction` (no family; ability cannot be both); (B) `crpg.reaction/1` record naming ability, trigger and cost (second identity, extra family/schema/migration none needed at new family version but larger). **Pick A**; confirm that "an ability cannot be both" is intended.
3. **Allied reactors.** (A) defer: reactor is the trigger subject only; add an optional reactor selector later (additive); (B) add `ReactorWire { Subject, AllyNear }` now. **Pick A.**
4. **Offer default.** `offer` absent = `offered` (asked, default decline) vs `automatic`. **Pick offered** because L4 makes reaction choice a server operation; confirm `automatic` reactions need no operation. *Only the user can confirm the game-design default* (ask vs auto).
5. **Route position and default.** Route on `DamageEntry` (per outcome) vs one route on the ability; absent = health. **Pick on `DamageEntry`, absent = health** (GD7 "an outcome's damage"). Confirm a route list that omits health never kills (design choice).
6. **Death mid-route.** (A) health reaching 0 stops the route immediately and discards the remainder; (B) finish the route then check death. **Pick A.** Confirm the "cannot kill if health absent" consequence.
7. **Share rounding and leftovers.** Floor in `u64`; remainder after the last entry discarded (no implicit health). **Pick floor/discard.**
8. **Reserved trigger message.** (A) rely on serde's unknown-variant message (lists expected words); (B) hand `Deserialize` returning `reaction trigger after_attacked is reserved`. **Pick A** for one decoder rule; switch to B if the review wants the word "reserved" in the message.
9. **`target_bonus_stats` with `DefenseWire::TargetStat`.** Allowed additively (a target stat twice, e.g. threshold shifting) vs refused there at read time. **Pick allowed**; no special case.
10. **Stat vs pool execution in F3.** Data names both; F3 must decide how pool current lives inside encounters and how stat damage is written back to a creature record between encounters. **No data choice needed**; flag to F3.
11. **Damage types/resistance now?** (A) leave out, additive later (B-11); (B) add untyped `type` strings now. **Pick A**; confirm no later break is foreseen.
12. **Where the enum fields live.** Word enums (string words) for existing five reaction selectors, hand-decoded adjacent `RouteTakeWire`. **Pick as stated**; architect to confirm hand-written `Deserialize` for `RouteTakeWire` is acceptable alongside derived payload enums.

## Agent log

- 2026-12-27 (UTC) · opencode/deepseek-v4.1-flash-free + T171a3-draft-a · Drafted the blind T171a3 data-only contract for reactions, damage routing and target stats with least additive shapes, validation, two example rulesets, tests, rows and open questions.
