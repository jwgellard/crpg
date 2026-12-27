# T171a3 combat extras — contract draft B (reactions, damage routing, target stats)

> **Blind draft B** at base `8eeff2bb` (`mgr/session-160-batch`, 2026-12-27); no
> other `docs/reviews/T171a3-*-draft-*` file was read. An architect merges two
> drafts: current-code claims carry `file:line` at this base; where I am unsure
> I say so. Scope: data only, `crpg-data` only; F3 (`crpg-sim`) reads these
> shapes later. T171a1/T171a2 types are cited from their approved contracts
> (`tasks/T171a1.md`, `tasks/T171a2.md`); their code is not at this base.

## Readings

Decisions. Notation `Uxx`, fixture **S**, "R+" as T171a1's (`tasks/T171a1.md:15–24`).

1. **Rows 6.2 and K6, settled.** `DefenseWire::TargetStat` exists and runs
   (`crates/crpg-data/src/combat.rs:237–240`, check `:1727–1732`, semantic
   `crates/crpg-data/src/validation.rs:786–814`,
   `crates/crpg-sim/src/combat/plan.rs:156–166`,
   `crates/crpg-sim/src/combat/resolve.rs:174–176`,
   `campaigns/fixtures/combat_srd/abilities/heavy.json:25–30`), so ADR-0039's
   "actor-side stats only" (`docs/adr/0039-crpg-range-and-scope.md:1432`) and
   K6's "roll-under ignores target stats" (`docs/adr/0029-kernel-range-and-time-model.md:147`)
   are **stale**. What is left of "skill minus target defence" is one
   *composition*, and the answer to "can today's shapes say it with an actor
   stat on one side and a target stat on the other" is **no**: the achievable
   margin is `roll + actor bonus_stats − defence` (actor stats only add,
   `plan.rs:192–205`; target stats only subtract, `plan.rs:146–203`), roll-under
   needs `roll − skill + target_defence ≤ 0` — the same terms with the signs
   reversed — and bands are constants (`OutcomeBandWire.min_margin`,
   `combat.rs:707–715`). The least shape is one additive variant whose defence
   is `skill − target_defence` (item 15), lowered by F3 to the *computed*
   `Against::Dc` that already exists (`plan.rs:146–155` passes a queried stat
   as the DC): no `crpg-rules` concept (L5 `:292–295`), no K3 gap. Roll-under
   skill itself is already said (`ActorAttribute`, ADR-0029 `:145`).
2. **No new family; four optional members and one enum variant.**
   `Ability.reaction`, `DamageEntry.route`, `Ruleset.damage_routes`,
   `DefenseWire::AttributeMinusTarget`. Routes are named ruleset values like
   `slots`/`rests` (`tasks/T171a1.md:102–113`, `:136–154`); reactions hang off
   their ability. Counts stay 23 families, 25 schemas.
3. **D32c for every field** (`crates/crpg-data/AGENTS.md:45–60`): `Option`,
   `#[serde(default, skip_serializing_if = "Option::is_none")]`, appended after
   T171a2's last field of the struct; absence is exactly today; every existing
   document re-encodes byte for byte; no tag, no migration edge; explicit
   `null` reads as absent (T171a1 L4). In new structs members are required
   unless marked optional. The `DefenseWire` variant joins at the current tag
   (T136b's rule, same paragraph).
4. **A reaction is an optional block on an ordinary ability**, not a separate
   record. An ability may be **both** an ordinary action and a reaction (the
   mark adds a use). What it may target is a fixed rule, not data (Run-time 1):
   the trigger's counterpart or the reactor. **Costs are plain data** — the
   existing `cost`/`extra_costs` (`combat.rs:672`, `:674`) on ordinary pools
   with ordinary `RefreshWire` (`combat.rs:190–201`): "one reaction per round"
   is a pool `max: 1` `on_round_start` in `extra_costs`; "paid from action
   points" is `cost` on the AP pool. Nothing named `reaction` in the engine
   (A0(b) `docs/adr/0039-crpg-range-and-scope.md:564–568`).
5. **Trigger vocabulary closed and additive** (GD5 `:456–458`): `leaves_reach`
   and `targeted`; `after_attack` reserved. The wire copies `EngageTriggerWire`
   (`combat.rs:804–835`): adjacent `type`/`value`, hand-written `Deserialize`
   with exact key sets per variant, derived `Serialize`/`JsonSchema`, "new
   kinds are additive variants". Unknown and reserved kinds are refused in
   that decoder with distinct messages naming the kind (item 8).
6. **Who, reach, condition.** The reactor is the ability's holder; the
   *counterpart* is the mover (`leaves_reach`) or the user (`targeted`). The
   reach is authored on the kind (`reach`, raw fixed-point metres, the
   `Proximity { distance }` form, `combat.rs:810–816`); the answer's own `range`
   governs the answer. `ConditionWire` of T171a1 (`tasks/T171a1.md:234–250`,
   unchanged) may gate the reaction on the reactor. "An ally near the one
   targeted" is **not** in the first shape (L5; Open question 4). **GD6**: no
   rule reads a position — F3 turns movement into the event "left reach", as
   `engage` does (`combat.rs:795–798`).
7. **The choice (L4) is data; the window is F3.** `mode: ask` offers the answer
   to whoever controls the reactor (seat or AI, ADR-0029 T15) and applies
   `default` when none comes (`pass` = close, today's behaviour; `use` = take
   it); `mode: auto` decides from data. The window needs from data: `order`
   when several may react (ascending, ties by entity id) and `chain`, a limit
   on reactions answering reactions. How it runs in **both modes** is F3's
   (T171b; seam facts: `resolve_use` is synchronous
   `crates/crpg-sim/src/combat/resolve.rs:162–291`; RT's due list is
   snapshotted — fact pack `docs/reviews/F2-combat-extras-facts.md:96–97`).
8. **Damage routing: named routes on the ruleset, each outcome's entry names
   one, health is the default** (GD7 `:464–467`). `Ruleset.damage_routes` holds
   named ordered step lists; `DamageEntry.route` names one per outcome (two
   outcomes may route differently); absent = `[{health, all}]` = today's
   hard-coded landing (`resolve.rs:247–261`). Named routes beat inline entry
   lists because the hit-location seam needs *choosable* routes shared by every
   ability (Open question 7). Overflow walks the steps in order: each absorbs
   `min(take, remaining, capacity)`, `capacity` = the target's value above its
   **floor, 0 for every step**; the last step's remainder is lost. Targets are
   **stat or pool**: a stat is record state that persists and reads back
   through views (rows 7.2/8.5); a pool (`ActionPoolTemplate`,
   `combat.rs:220–228`) is the encounter buffer with `max`/`refresh` (row 7.7:
   full at start, `refresh: never`). Pools living only in an encounter
   (ADR-0029 `:127`) is no defect: damage lands in encounters, and a per-fight
   buffer is exactly a pool. **"Dead" is the health stat's transition alone** —
   `Combatant.health` to 0, exactly one `SimEvent::Died`
   (`resolve.rs:247–267`) — wherever the health step sits; a route with no
   health step never kills; the walk continues past the death step; damage
   never raises a value.
9. **Hit locations: only the seam** (GD7, row 6.8). "Which named route this
   damage walks" is the single choice a later location system replaces. No
   location roll, table or body part appears here.
10. **Damage types and resistance stay open.** Neither GD5 nor GD7 names them
    (fact pack `docs/reviews/F2-combat-extras-facts.md:56` found no quote), and
    leaving them out forces no break: a type word on a step or on `DamageEntry`
    and a resistance fold (the `EffectTargetWire` pattern, `combat.rs:282–292`)
    join additively at the current tag (T136b's growth). Left open: per-type
    routing as more steps or a `types` member; resistance as a fold or a step
    member; nothing assumes one damage kind. Not designed here.
11. **Where each rule runs** (T171a1 Reading 16's split, `tasks/T171a1.md:195–204`):
    same-document rules are read-time `Malformed` (route names and step targets
    inside the ruleset, trigger shape, reaction members); cross-document names
    are `validate` findings (`unknown_route` new, `unknown_stat` existing); no
    new generic reference (the reaction block holds no `Ulid`); a route step's
    pool is a `push_pool` occurrence (`/damage_routes/<i>/steps/<j>/target/value`),
    as T171a1 B-18 does. Orphan abilities keep only generic checks, so their
    `route` is unjudged.
12. **The reaction choice is an operation** (L4 `:285–290`): F3 adds
    `combat.react` (`combat` namespace exists, `crates/crpg-data/src/ir.rs:312–315`;
    `ENGINE_NAMESPACES` unchanged): actor the reactor, target the counterpart
    or absent, parameter `ability` `ObjectRef` required; **passing is no
    submission** and `default` decides. Proposed F3 refusal ids:
    `combat.react.{no_window,not_offered,chain,forbidden_target}` plus the
    ordinary admission refusals.
13. **GD12** (`:487–493`): this contract changes the **action economy** only
    (reaction pool spends). The window's timeline placement and advance policy
    is F3's declared timeline change (T171b; ADR-0029 T7 `:218–227`); the
    campaign clock is untouched; no rule reads two of the three.
14. **Limits and why.** `MAX_DAMAGE_ROUTES = 64` (the UI 64-family,
    `MAX_UI_SECTIONS` `crates/crpg-data/src/ui.rs:34`; the rulesets need 3);
    `MAX_DAMAGE_STEPS = 8` (research's deepest chain is three — zone armour,
    endurance, health; 8 bounds the overflow walk); `chain` 0..=8 (deeper
    nesting stalls one command in either mode). Nothing else is bounded: lists
    with no kernel bound stay unbounded (T016a rule, AGENTS.md).

### Parts (one ~20-minute worker run each, one crate)

| Part | Crate | Scope | S-set | ~min |
|---|---|---|---|---|
| a | `crpg-data` | module `damage`; `Ruleset.damage_routes`; `DamageEntry.route`; `unknown_route`; Behaviour 1–7; rows N14–N15 | **yes**: `ruleset`, `ability` | 25 |
| b | `crpg-data` | module `reaction`; `Ability.reaction`; Behaviour 8–14; row N16 | **yes**: `ability` | 25 |
| c | `crpg-data` | `DefenseWire::AttributeMinusTarget`; Behaviour 15–17; Examples; docs | **yes**: `ability` | 20 |
| d | `crpg-cli` | three `None` literals | no | 5 |
| e | `crpg-edit` | three `None` literals; one `diagnostic_hint` arm | no | 10 |
| f | `crpg-net` | two `None` test literals | no | 5 |
| g | `crpg-sim` | fifteen `None` test literals | no | 10 |

Order a→b→c, then d–g in any order after c; one batch, never merged apart. From
a on the workspace does not build until d–g land (structs gain fields); each
part's crate gates pass and the batch's `cargo check --workspace --all-targets
--locked` after d–g is the proof (`tasks/T171a1.md:48–54`).

## Interface

Derives unless stated: `Debug, Clone, PartialEq, Eq, Serialize, Deserialize,
JsonSchema`; structs `deny_unknown_fields`. Payload enums are adjacent
`#[serde(tag = "type", content = "value", rename_all = "snake_case",
deny_unknown_fields)]`: a variant with a payload decodes derived (the
`ExprWire`/`UiMeter` form); a variant without one gets a hand-written
`Deserialize` with exact key sets (the `OutcomeWire` form;
`tasks/T171a1.md:215–226`). Word enums are `Copy`, snake case, derived. `Ulid`
members carry `#[schemars(with = "crate::schema::UlidText")]` plus
`x-ref-kinds` from `POOL_REF_KINDS`; a fixed-point member `#[schemars(with =
"i32")]` and `x-fixed-point` (`combat.rs:812–815`). Each new module is `pub
mod` with `pub use` in `lib.rs`.

### `crates/crpg-data/src/damage.rs` (new) — part a

```rust
pub const MAX_DAMAGE_ROUTES: usize = 64;
pub const MAX_DAMAGE_STEPS: usize = 8;

/// One named damage route (GD7): ordered steps, overflow to the next step.
pub struct DamageRouteWire {
    pub route: String,              // 1..=32 bytes of is_id_part (ir.rs:369–379); unique per ruleset
    pub steps: Vec<DamageStepWire>, // 1..=MAX_DAMAGE_STEPS, authored order
}
pub struct DamageStepWire { pub target: DamageTargetWire, pub take: DamageTakeWire }
/// Derived adjacent decoding (both variants carry a payload), as T171a1's RecoveryTargetWire.
pub enum DamageTargetWire {
    Stat(String),   // the health stat or a declared non-derived `int` stat
    Pool(Ulid),     // a pool template of the owning ruleset (POOL_REF_KINDS)
}
/// Hand-written Deserialize, exact keys: {"type":"all"} and {"type":"flat","value":n}.
pub enum DamageTakeWire {
    All,       // absorbs what the target can hold; overflow passes on
    Flat(u32), // absorbs at most n of the incoming damage; overflow passes on
}
```

`combat.rs`: `DamageEntry { … dice, then: pub route: Option<String> }` (the
route this outcome's damage walks) and `Ruleset { … creation (T171a2), then:
pub damage_routes: Option<Vec<DamageRouteWire>> }`, both with D32c's serde rule.

### `crates/crpg-data/src/reaction.rs` (new) — part b

```rust
pub const MAX_REACTION_CHAIN: u32 = 8;

/// Adjacent type/value; hand-written Deserialize, exact keys per variant and a
/// reserved list (items 5, 8); Serialize/JsonSchema derived; additive kinds.
pub enum ReactionTriggerWire {
    /// A creature leaves `reach` raw metres of the reactor (GD5 "leaving reach").
    LeavesReach {
        #[schemars(with = "i32")]
        #[schemars(extend("x-fixed-point" = true))]
        reach: Fx16_16,             // raw metres, positive
    },
    /// The reactor is targeted by an ability use (GD5 "being targeted").
    Targeted,
}
pub const RESERVED_REACTION_TRIGGER_KINDS: [&str; 1] = ["after_attack"];

/// An ability's reaction block: when its holder may answer, and how.
pub struct ReactionWire {
    pub trigger: ReactionTriggerWire,
    pub mode: ReactionModeWire,                              // Ask | Auto
    /* optional */ pub default: Option<ReactionDefaultWire>, // Pass | Use; ask only; absent = pass
    /* optional */ pub requires: Option<ConditionWire>,      // on the reactor; absent = true
    /* optional */ pub order: Option<i16>,                   // several may react; absent = 0
    /* optional */ pub chain: Option<u32>,                   // 0..=8; absent = 0
}
pub enum ReactionModeWire { Ask, Auto }       // word enum
pub enum ReactionDefaultWire { Pass, Use }    // word enum
```

`combat.rs`: `Ability { … item_costs (T171a1), then: pub reaction:
Option<ReactionWire> }`, D32c's serde rule. Wire forms:
`{"type":"leaves_reach","value":{"reach":65536}}`, `{"type":"targeted"}` (exact
keys: `type`/`value` outer for the first, `type` alone for the second;
`{"type":"targeted","value":null}` fails), `"reaction": {"trigger": …, "mode":
"ask", "default": "pass", "requires": …, "order": 0, "chain": 0}`.

### `combat.rs` — part c

`DefenseWire` gains after `Opposed`: `AttributeMinusTarget { stat: String }` —
defence = the actor's checked attribute (`Ability.attribute`,
`combat.rs:663–664`) minus the target's `stat`, both read through the rules
view (A1.8); the stat obeys `TargetStat`'s rules ("never the health stat",
`combat.rs:236–240`). The hand decoder (`combat.rs:999–1060`) gains the
`attribute_minus_target` arm (`{"type":"attribute_minus_target","value":{"stat":"ward"}}`)
and its `unknown_variant` entry (T136b's three-place rule). Member names avoid
`id`/`slug` (the schema walk skips them).

## Behaviour

Read-time checks run in `validate_local`, first failure wins, in order, after
the type's existing checks: ruleset arm after T171a2's B-19
(`tasks/T171a2.md:394–396`), ability arm after the `range` check
(`combat.rs:1763–1765`) and T171a1's B-13. Messages are `Malformed`
(`crates/crpg-data/src/error.rs:110–113`); `{s:?}`/`{t:?}` Rust `Debug` of a
string, `{p}`/`{id}` `Ulid` `Display`, `{i}` 0-based index.

### Part a — damage routing

1. **Wire decode.** `DamageTargetWire`/`DamageTakeWire` decode and re-serialize
   exactly as the Interface says; an unknown `type`, a missing `value` on
   `flat`, an extra key, or `{"type":"all","value":1}` fails decoding.
2. **Route list** (ruleset arm): (1) `damage_routes` empty or above 64 (D1);
   per route: (2) `route` not `is_id_part` (D2); (3) `route` repeated (D3);
   (4) `steps` empty or above 8 (D4); per step: (5) `Stat` naming neither the
   health stat nor a declared non-derived `int` stat (D5); (6) `Pool` naming no
   pool of this ruleset (D6); (7) `Flat(0)` (D7).
3. **Entry shape** (ability arm): a present `route` that is empty (D8), per
   entry in order.
4. **Entry resolution (cross-document).** `validate`'s `walk_combat`, beside
   `unknown_pool`: each `route` of a ruleset-listed ability naming no declared
   route is one `Error` `unknown_route` at `/damage/<i>/route` (X1). Orphans
   unjudged.
5. **Absence and round trip.** Absent fields decode to `None` and write no key;
   present ones re-encode as authored; `"route": null` reads as absent.
6. **Rows.** `NOT_EXECUTED` gains N14, N15.
7. **Schemas.** `ruleset.schema.json` gains optional `damage_routes` and `$defs`
   `DamageRouteWire`, `DamageStepWire`, `DamageTargetWire`, `DamageTakeWire`;
   `ability.schema.json` gains `route` on `$defs/DamageEntry`.

### Part b — reactions

8. **Trigger decode.** The two kinds decode exactly. An unknown `type` fails
   `unknown reaction trigger kind {s:?}`; `after_attack` fails `reaction trigger
   kind "after_attack" is reserved (ADR-0039 GD5)`; key violations keep the
   crate's `exact_keys` text (`combat.rs:839`). Both are `de::Error::custom`, so
   `Malformed` carries them verbatim (T171a2 B-16's pattern).
9. **Trigger rules** (ability arm): `leaves_reach` `reach` raw below 1 (R1, the
   `ability range must be positive` form); `requires` runs T171a1's
   `check_condition(c, "ability {id} reaction", false)` so its C1–C4 fire.
10. **Reaction rules** (ability arm): `default` present with `mode: auto` (R2);
    `chain` above 8 (R3). `order` takes any `i16`.
11. **Condition stats (cross-document).** `validate` extends the declared-stat
    pass (`validation.rs:786–814`): a `stats()` name of `/reaction/requires`
    that is not a declared `int` stat of the owning ruleset is one `Error`
    `unknown_stat` there, naming the first offending leaf (X2). Health is
    readable (T171a1's whole-entity rule), unlike a defence stat.
12. **Both uses.** No check restricts a reaction-marked ability from ordinary
    use; every existing ability check runs unchanged.
13. **Absence and round trip.** Absent `reaction` decodes to `None` and writes
    no key; a present one re-encodes as authored.
14. **Rows and schema.** `NOT_EXECUTED` gains N16; `ability.schema.json` gains
    optional `reaction` and `$defs` `ReactionWire`, `ReactionTriggerWire`,
    `ReactionModeWire`, `ReactionDefaultWire`, and the reserved-kind note.

### Part c — defence variant

15. **`AttributeMinusTarget`.** The arm decodes exactly and joins
    `unknown_variant`; an empty `stat` is the existing `ability defense stat must
    be nonempty` (`combat.rs:1727–1732` gains the arm); the declared non-health
    `int` rule is the existing `validation.rs:786–814` (its match gains the
    variant).
16. **Two rulesets.** The Examples read, re-encode stably
    (`write(read(write(read(x)))) == write(read(x))`), and S with (i) added
    validates to `[]`.
17. **Existing findings unchanged.** `validate`/`validate_runnable` of S and
    `campaigns/demo/adventure` equal their values at the batch's base (T171a1
    D3's pattern).

### Run-time meaning (normative for F3; not built here)

1. **Reaction window.** On a firing trigger the window opens at depth 1 (an
   ordinary action use answered) or 1 + the answering window's depth.
   Candidates: live combatants holding a matching ability whose `requires`
   holds on them (rules view `has_tag`/`int`, A1.8 `:722–730`; an unreadable
   stat makes it false), ascending `(order, entity id)`, each with `chain` ≥
   depth − 1. `ask` offers the answer to the controller and applies `default`
   (`pass` close, `use` take); `auto` takes it unasked. The answer is
   `combat.react` naming one of the reactor's reaction abilities; its target
   must be the counterpart or the reactor, then the ability's
   `requires_target`/`allow_self_target`/`range` (`combat.rs:688–704`) and
   costs apply as an ordinary use. A marked ability may also be used
   ordinarily. **How the window waits in TB and RT is F3's timeline contract
   (T171b)**; the data is mode-agnostic.
2. **Damage walk.** The total is computed exactly as today (`damage_for`,
   `resolve.rs:293–312`), then walked through the entry's route (absent =
   `[{Stat(health), All}]`): each step absorbs `min(take, remaining, capacity)`
   (`take` = remaining for `All`, `n` for `Flat(n)`; `capacity` =
   `max(0, current − 0)`); `Stat(health)` writes `Combatant.health`, another
   stat the record's vector (`crates/crpg-sim/src/creature.rs:49–66`), `Pool`
   lowers that balance, all saturating at 0. Overflow passes on; the last
   step's remainder is discarded. Draw order unchanged (resolution dice, damage
   dice, cost spend; `crpg-sim/AGENTS.md` "Draw order").
3. **Death.** The health stat's positive-to-zero transition sets `dead` and
   pushes exactly one `SimEvent::Died` (`resolve.rs:252–267`) wherever the
   health step sits; no health step, no death; the walk continues past it.
4. **Stat or pool.** A stat is persistent record state readable by views (rows
   7.2/8.5); a pool is the encounter buffer (`max`, `refresh`, full at start;
   row 7.7). Both exist for exactly these two needs.
5. **Hit-location seam.** The only choice a location system replaces later is
   which named route the damage walks (today the entry's `route`, else health).
6. **`AttributeMinusTarget`.** F3 queries the attribute and the target stat and
   passes `Against::Dc { value: attr − stat, owner: target, modifier_target }`
   through the computed-DC path (`plan.rs:146–155`); DC fold modifiers apply on
   top as today; no `crpg-rules` change.

## Validation

Cross-document findings (everything else is read-time `Malformed`):

| Id | Code | Where | Message | Fix |
|---|---|---|---|---|
| X1 | `unknown_route` (**new**, Error) | ability file `/damage/<i>/route` | `unknown damage route {s:?} for ability: not a declared route of ruleset {id}` | `use one of the ruleset's damage routes, or omit the field for health` |
| X2 | `unknown_stat` (existing) | `/reaction/requires` | `unknown reaction condition stat {t:?} for ability: not a declared int stat of ruleset {id}` | `use a declared int stat of the ruleset` |

`DiagnosticCode::UnknownRoute` (`unknown_route`, `Error`) appends after
`MisplacedEffect` (T171a1 `tasks/T171a1.md:320–322`) with its `as_str` arm;
`crpg-edit`'s `diagnostic_hint` gains one arm (T171a1 F1's pattern). X2's
defence half is the existing `validation.rs:786–814` check widened by one
variant, its messages unchanged. **No new generic reference.** Introspection:
`push_pool` at `/damage_routes/<i>/steps/<j>/target/value`. No locale keys
(new shapes carry no `name`). **Deliberate non-finding**: a `leaves_reach`
reaction under a ruleset with no `movement` never fires and warns nothing —
`engage`'s `proximity` is the same (`combat.rs:1811–1825` reads shape only),
and a warning would fail the loaders that refuse on any finding (T186 trap).

## Example documents

(i) **`srd-lite`, an opportunity attack and a shield-like reaction to being
targeted, plain hit points.** S's ruleset `U16` gains one pool (the
one-reaction-per-round resource) and names two more abilities; no
`damage_routes` and no `route` anywhere — plain hit points on `health`, byte
for byte today:

```json
"pools": [{"id": "U1E", "max": 1, "refresh": {"type": "on_turn_start"}},
          {"id": "U1F", "max": 2, "refresh": {"type": "on_round_start"}},
          {"id": "U22", "max": 1, "refresh": {"type": "on_round_start"}}],
"abilities": ["U17", "U18", "U70", "U71"]
```

Added documents, whole (table `U19` is S's `outcome_tables/heavy_table.json`):

```json
{"schema": "crpg.ability/2", "id": "U70", "slug": "opportunity-attack", "name": "fixture.opp_attack",
 "dice": "2d6", "attribute": "might", "outcome_table": "U19",
 "damage": [{"outcome": {"type": "failure"}, "amount": 0}, {"outcome": {"type": "success"}, "amount": 3},
            {"outcome": {"type": "critical_success"}, "amount": 5}],
 "cost": 0, "extra_costs": [{"pool": "U22", "amount": 1}], "ends_turn": false,
 "defense": {"type": "target_stat", "value": {"stat": "ward"}}, "requires_target": true, "allow_self_target": false,
 "reaction": {"trigger": {"type": "leaves_reach", "value": {"reach": 65536}},
              "mode": "ask", "default": "pass", "requires": {"type": "has_tag", "value": "armed"}}}
{"schema": "crpg.ability/2", "id": "U71", "slug": "shield", "name": "fixture.shield",
 "dice": "2d6", "attribute": "resolve", "outcome_table": "U19", "damage": [{"outcome": {"type": "success"}, "amount": 0}],
 "cost": 0, "extra_costs": [{"pool": "U22", "amount": 1}], "ends_turn": false,
 "effect": "U74", "defense": {"type": "constant", "value": 10}, "requires_target": false, "allow_self_target": true,
 "reaction": {"trigger": {"type": "targeted"}, "mode": "ask", "default": "use"}}
{"schema": "crpg.effect/1", "id": "U74", "slug": "shielded", "name": "fixture.shielded",
 "aim": {"type": "slf"}, "mod_type": "shield", "policy": {"type": "stack_all"},
 "modifiers": [{"id": "U78", "target": {"type": "stat", "value": {"stat": "ward"}},
                "op": {"type": "add"}, "value": 2, "priority": 0, "name": null}], "duration_rounds": 1}
```

(ii) **Classless percentile, action points, armour before health in two zones.**
T171a1's (ii) ruleset `U50` (`tasks/T171a1.md:490–505`; T171a2's (ii) members
may stand beside these, not repeated), `stats` gaining `dodge`, plus:

```json
"pools": [{"id": "U51", "max": 6, "refresh": {"type": "on_turn_start"}},
          {"id": "U54", "max": 20, "refresh": {"type": "never"}},
          {"id": "U55", "max": 12, "refresh": {"type": "never"}}],
"abilities": ["U17", "U72", "U73"],
"damage_routes": [
 {"route": "body", "steps": [{"target": {"type": "pool", "value": "U54"}, "take": {"type": "all"}},
                             {"target": {"type": "stat", "value": "health"}, "take": {"type": "all"}}]},
 {"route": "head", "steps": [{"target": {"type": "pool", "value": "U55"}, "take": {"type": "flat", "value": 3}},
                             {"target": {"type": "stat", "value": "health"}, "take": {"type": "all"}}]},
 {"route": "fatigue", "steps": [{"target": {"type": "stat", "value": "fatigue"}, "take": {"type": "all"}},
                                {"target": {"type": "stat", "value": "health"}, "take": {"type": "all"}}]}]
```

```json
{"schema": "crpg.outcome-table/1", "id": "U75", "slug": "percentile-bands", "name": "fixture.hit_table",
 "bands": [{"min_margin": -9223372036854775808, "outcome": {"type": "success"}},
           {"min_margin": 1, "outcome": {"type": "failure"}}], "natural_rules": []}
{"schema": "crpg.ability/2", "id": "U72", "slug": "parting-shot", "name": "fixture.parting_shot",
 "dice": "1d100", "attribute": "stealth", "outcome_table": "U75",
 "damage": [{"outcome": {"type": "success"}, "amount": 6, "route": "body"}], "cost": 2,
 "extra_costs": [], "ends_turn": false, "defense": {"type": "target_stat", "value": {"stat": "dodge"}},
 "requires_target": true, "allow_self_target": false,
 "reaction": {"trigger": {"type": "leaves_reach", "value": {"reach": 131072}}, "mode": "auto", "chain": 1}}
{"schema": "crpg.ability/2", "id": "U73", "slug": "slash", "name": "fixture.slash",
 "dice": "1d100", "attribute": "stealth", "outcome_table": "U75",
 "damage": [{"outcome": {"type": "success"}, "amount": 8, "route": "body"},
            {"outcome": {"type": "critical_success"}, "amount": 12, "route": "head"}], "cost": 3,
 "extra_costs": [], "ends_turn": false, "defense": {"type": "attribute_minus_target", "value": {"stat": "dodge"}},
 "requires_target": true, "allow_self_target": false}
```

Locale keys (in memory only): `fixture.opp_attack`, `fixture.shield`,
`fixture.shielded`, `fixture.hit_table`, `fixture.parting_shot`, `fixture.slash`.
(i) shows `ask`, `targeted`, a tag condition and the one-reaction pool; `U70` is
also usable ordinarily. (ii) shows AP-paid reactions (`cost` on `U51`), `auto`,
`chain: 1`, per-zone armour pools before health (head absorbs at most 3 per hit
— `flat`), endurance before health (route `fatigue`), skill minus target
defence (`attribute_minus_target`: with `U75`'s bands margin ≤ 0 is
`roll ≤ stealth − dodge`) and a per-outcome route (criticals walk `head`).

Range rows, one line each: **6.1** unchanged, already S. **6.2** said (roll-under
skill as today; `attribute_minus_target` is "skill minus target defence").
**6.3** said (pools; a reaction's `cost` may be AP). **6.4** unchanged (= 4.5).
**6.5** said (vocabulary, answer mark, window data); the window run time is
F3/T171b. **6.6** left to the reserved `after_attack` kind plus the existing
answer shape; a later task adds the kind only. **6.7** left to pages on damage
and death plus effects (F5/F8). **6.8** seam only (named routes); the location
system is a later family. **7.1** said (absence = health). **7.2** said
(`fatigue` route); the knocked-out state is a later effect or page. **7.3** seam
only (a limb pool is a `Pool` step; the choice is the location seam). **7.4**
effects plus hit locations, later. **7.5** GD8, not here. **7.6** not here.
**7.7** said (`Pool` step before health). **8.5** said (routes `body`/`head`;
layers are T171a1's `capacity`; a route lists layer pools in order).

## Tests

Named functions, one per Behaviour item, each failing on any other value;
files `crates/crpg-data/tests/{damage_routes,reactions,defense_target}.rs`
(parts a, b, c); a two-keys writer per S-set part is the manager's call.

- **d1 `damage_take_wire_decodes_exactly`** (1): `{"type":"all"}` and `{"type":"flat","value":3}` round-trip; `{"type":"all","value":1}`, `{"type":"flat"}`, `{"type":"share","value":1}`, `{"type":"all","x":0}` fail.
- **d2 `damage_route_rules`** (2): R+ with (ii)'s routes reads; `[]` and 65 routes D1 naming 64; `"Body"`/`""`/33×`a` D2; `body` twice D3; `steps []` and 9 steps D4; `stat "health"` and `stat "dodge"` read, `stat "nope"` and a derived or `fixed` stat D5 naming it; `pool "U99"` D6; `flat 0` D7; 8 steps read. Precedence: `[]` plus a bad route gives D1.
- **d3 `damage_entry_route_rules`** (3, 4): `U73` reads and `validate(S+(i))` is `[]`; `route ""` D8 at entry 0; `route "nope"` gives exactly one `unknown_route` at `abilities/slash.json` `/damage/0/route` when listed, none when orphaned; `route null` absent; two entries naming `body`/`head` give one finding each when undeclared.
- **d4 `absent_routes_are_today`** (5): every non-lock file of S except `areas/start/placements.json` and every `rulesets/srd-lite/` file re-encodes to its input bytes; `"route": null` writes no key.
- **d5 `rows_n14_n15`** (6): exactly two new `NotExecuted` warnings at `/damage_routes` and `/damage/0/route`, `<status>; owner: F3` (`runnable.rs:723` form); S alone none; `NOT_EXECUTED.len()` 37 here, 50 after T171a1/T171a2.
- **d6 `damage_schemas`** (7): `damage_routes` not required; `$defs/DamageRouteWire` requires `route`,`steps`; `DamageTargetWire/oneOf` 2; `DamageTakeWire/oneOf` 2; `DamageEntry` has `route` not required.
- **r1 `reaction_trigger_decodes_exactly`** (8): the two kinds round-trip; `{"type":"after_attack"}` fails `reaction trigger kind "after_attack" is reserved (ADR-0039 GD5)`; `{"type":"volley"}` fails `unknown reaction trigger kind "volley"`; `{"type":"targeted","value":null}`, `{"type":"leaves_reach","value":{"reach":1,"x":0}}`, `{"type":"leaves_reach"}` fail (exact keys).
- **r2 `reaction_trigger_rules`** (9): `U70` reads; `reach 0`/`-65536` R1; `requires {"type":"has_tag","value":""}` gives T171a1's C2 with `what` `ability 00000000000000000000000070 reaction`; a `stat` leaf reads.
- **r3 `reaction_rules`** (10): `U71` `mode "ask"` + `default "use"` reads; `mode "auto"` + `default` R2; `chain 9` R3, `chain 8` reads; `order -32768` reads; `mode "maybe"` fails decoding. Precedence: auto+default+chain 9 → R2.
- **r4 `reaction_condition_stats`** (11): `requires` `stat "nope"` gives one `unknown_stat` at `/reaction/requires` naming `"nope"` and the ruleset; `stat "health"`/`"might"` none; a `fixed` stat gives one; S alone none.
- **r5 `both_uses_unrestricted`** (12): `U70` passes every existing ability check and `validate(S+(i))` is `[]`; removing `reaction` changes no check; `U17` plus a `reaction` keeps `ends_turn: true` and validates.
- **r6 `absent_reaction_is_today`** (13): S's files re-encode byte for byte; `"reaction": null` reads as absent and writes no key.
- **r7 `reaction_rows_and_schema`** (14): N16 at `/reaction`, `no run time offers or takes a reaction; owner: F3`; count 50 with N16 last; `reaction` not required; `$defs/ReactionTriggerWire` documents the reserved kind.
- **f1 `attribute_minus_target_rules`** (15): `U73` reads; `stat ""` gives the existing `ability defense stat must be nonempty`; `stat "health"`/`"nope"` give the existing `unknown_stat` messages at `/defense`; extra-key and missing-`value` wires fail decoding.
- **f2 `two_rulesets_read`** (16): both Examples read and `write(read(write(read(x)))) == write(read(x))`; S with (i) and its keys validates to `[]`.
- **f3 `existing_findings_unchanged`** (17): `validate`/`validate_runnable` of S and `campaigns/demo/adventure` equal their base values (run the base to record them; T171a1 D3's pattern).

## Owns

- **a:** `crates/crpg-data/src/{damage.rs,combat.rs,lib.rs,inventory.rs,validation.rs,runnable.rs}`, `schemas/{ruleset,ability}.schema.json`, `tests/damage_routes.rs`, authorised test edits (all `crates/crpg-data/` paths).
- **b:** `src/{reaction.rs,combat.rs,lib.rs,runnable.rs}`, `schemas/ability.schema.json`, `tests/reactions.rs`, edits.
- **c:** `src/combat.rs`, `src/validation.rs`, `tests/defense_target.rs`, `docs/architecture/crpg-data.md`, `crates/crpg-data/AGENTS.md` (surface, three optional-missing members, `not_executed` 50, trap: "a route step's floor is 0 and death is the health stat's transition alone").
- **d:** `crates/crpg-cli/src/main.rs`. **e:** `crates/crpg-edit/src/intent/{hints.rs,recipes.rs}`. **f:** `crates/crpg-net/tests/events_v2.rs`. **g:** `crates/crpg-sim/tests/{combat.rs,combat_multi.rs,combat_self_kill.rs,history.rs}`.

## Errors and limits

`Malformed` reads `malformed document at <path>: <message>`
(`crates/crpg-data/src/error.rs:110–113`):

| Code | Message |
|---|---|
| D1 | `ruleset damage_routes must list 1..=64 routes` |
| D2 | `ruleset damage route {s:?} must be 1-32 bytes of a-z, 0-9 and _ starting with a-z` |
| D3 | `ruleset damage route {s:?} appears twice` |
| D4 | `ruleset damage route {s:?} steps must list 1..=8 steps` |
| D5 | `ruleset damage route {s:?} step target stat {t:?} must be the health stat or a declared int stat that is not derived` |
| D6 | `ruleset damage route {s:?} step targets pool {p}, which this ruleset does not declare` |
| D7 | `ruleset damage route {s:?} step flat amount must be at least one` |
| D8 | `ability damage entry {i} route must be nonempty` |
| R1 | `reaction trigger reach must be positive` |
| R2 | `reaction default needs mode ask` |
| R3 | `reaction chain must be 0..=8` |
| R4 | `reaction trigger kind "after_attack" is reserved (ADR-0039 GD5)` |
| R5 | `unknown reaction trigger kind {s:?}` |

R4/R5 are `de::Error::custom` texts carried verbatim; `exact_keys` violations
keep the crate's text. `AttributeMinusTarget` adds no message (item 15).
Semantic findings X1/X2 in Validation. No other error type, variant, text or
precedence changes. Limits and why: 64 routes (the UI 64-family) and 8 steps
(bounded overflow walk; research's deepest chain is three) — Reading 14;
`chain` 0..=8 (nested windows stall one command); `reach` positive raw fixed
point (the `proximity`/`range` rule); `order` is `i16`; `flat` is `u32` ≥ 1 (D7,
matching `AbilityCost.amount`, `combat.rs:265–266`).

`not_executed` rows, `Condition::Present`, owner `F3`, appended after T171a2's
N13 (`runnable.rs:74–313`):

| Row | family | pattern | status |
|---|---|---|---|
| N14 | `crpg.ruleset` | `/damage_routes` | `no run time routes damage through a named route` |
| N15 | `crpg.ability` | `/damage/*/route` | `no run time reads a damage entry's route` |
| N16 | `crpg.ability` | `/reaction` | `no run time offers or takes a reaction` |

**Plus 3.** The table is 34 at this base (`tests/runnable.rs:1321`,
`tests/runnable_contract.rs:1046` pin 34), 37 with these rows at this base, 50
after T171a1's nine and T171a2's four land first.

## What must not change

- Every file under `campaigns/`, `rulesets/`, `crates/crpg-data/tests/fixtures/`, `crates/crpg-data/tests/snapshots/`; every golden (`crates/crpg-testkit/goldens/*`, `crates/crpg-sim/tests/goldens/*`); tags, migration registry, 23 families, 25 schemas; `ENGINE_NAMESPACES`, `EXECUTABLE_SET`.
- Schemas: only `ruleset`, `ability`, regenerated by `cargo run -p crpg-data --example generate_schemas -- schemas`.
- `AbilityCost`, `RefreshWire`, `RestId`, `ExprWire`, `ActionPoolTemplate`, `OutcomeWire`, `OutcomeBandWire`; every T171a1/T171a2 type, code and message; `misplaced_effect` gains no site; `validate`'s output for any input without the new fields.
- **Existing tests whose pinned values change:** `crates/crpg-data/tests/runnable.rs:1281` (the `[NotExecutedRow; 34]` array, rows appended) and `:1321` (`NOT_EXECUTED.len()`), `tests/runnable_contract.rs:1006` and `:1046` — 34 → 37 here, 50 after T171a1/T171a2. No golden moves.
- **Existing test lists edited** (T171a1's authorised pattern): `tests/schema_drift.rs:204–235` optional lists (`ruleset` `damage_routes`, `ability` `reaction`, and `DamageEntry`'s `route` if the walk lists nested properties) and `tests/rt_fields_contract.rs:390–445` key lists (same names); `tests/schema_annotations.rs:41` `EXPECTED` rows — *derived* pointers: `/$defs/DamageRouteWire/properties/route` `""`, `/$defs/DamageTargetWire/oneOf/{0,1}/properties/value` `""`/`"ref:pool"`, `/$defs/DamageEntry/properties/route` `""`, `/$defs/ReactionTriggerWire/…/reach` (its `x-fixed-point` row, spelled as the walk names it). I did not run the walk; if it names another pointer or kind, use the walk's and say so in the PR. Never add an `x-` keyword not named here.
- **Struct literals broken per field** (T171a1 Reading 17's grep form at this base; each gains `None`; a compiler error outside this list is a stop-and-report): `Ability.reaction` breaks **2** outside `crpg-data` (`crates/crpg-cli/src/main.rs:2124`, `crates/crpg-edit/src/intent/recipes.rs:1890`); `DamageEntry.route` breaks **19** (`crates/crpg-cli/src/main.rs:2132`, `crates/crpg-edit/src/intent/recipes.rs:1898`, `crates/crpg-net/tests/events_v2.rs:1571`,`:1576`, `crates/crpg-sim/tests/combat.rs:1002`,`:1007`,`:1346`,`:1351`, `combat_multi.rs:912`,`:917`,`:922`,`:1315`,`:1320`,`:1325`, `combat_self_kill.rs:26`,`:31`,`:212`, `history.rs:92`,`:97`); `Ruleset.damage_routes` breaks **2** (`crates/crpg-cli/src/main.rs:2159`, `crates/crpg-edit/src/intent/recipes.rs:1851`). Total 23 external (parts d–g). Inside `crpg-data`, 20 authorised `None` sites: `Ability` — `tests/combat_content.rs:775`, `tests/kernel_surface_contract.rs:1341`,`:1587`, `tests/round_trip.rs:284`, `tests/srd_content.rs:1162`, `tests/support/migration_gate.rs:435`; `DamageEntry` — `tests/combat_content.rs:783`, `tests/kernel_surface.rs:1439`, `tests/kernel_surface_contract.rs:1349`,`:1595`, `tests/round_trip.rs:293`,`:298`,`:303`,`:308`,`:313`, `tests/srd_content.rs:1170`, `tests/support/migration_gate.rs:443`, `tests/ui.rs:1829`; `Ruleset` — `tests/round_trip.rs:248`, `tests/support/migration_gate.rs:400`. `crpg-script`'s `ability_doc` builds from JSON and testkit's `moved_ruleset` clones, so neither breaks (`crates/crpg-script/tests/support/mod.rs:276`, `crates/crpg-testkit/tests/host_movement.rs:192`).
- Any other failing test is a stop-and-report (never weaken one).

## Used from T171a1 and T171a2

Unchanged, never redefined: `ConditionWire`, `CompareWire`,
`MAX_CONDITION_NODES`/`MAX_CONDITION_DEPTH`, `shape`/`stats`,
`check_condition(c, what, false)` (`tasks/T171a1.md:607–612`); `ItemCostWire`
and `Ability.item_costs` (`reaction` appends after it, `:296`);
`Ruleset.rests`, `options`, `choices`, `progressions`, `creation`
(`damage_routes` appends after `creation`, `tasks/T171a2.md:299`); the D32c and
read-time/semantic split readings (`tasks/T171a1.md:65–71`, `:195–204`);
`misplaced_effect` gains no site (nothing here grants an effect). Example (i)
extends fixture S, (ii) extends T171a1's (ii) `U50`; locale keys are added in
memory only (`:483–486`); no fixture file changes.

### What it assumes of the F0 contracts not yet written (D106)

- F3 (T171b) reads these shapes: the reaction window in both modes, the damage walk, the composed defence (Run-time 1–6), and declares the timeline change GD12 asks of it.
- F0a's rules view serves `int`/`has_tag` on a combatant (A1.8), which `requires` and the composed defence read through.
- F0b/F0j-2 take `combat.react` as a built-in when F3 adds it (Reading 12); `identity()` moves then, not here. F0g/F0h offer it to the controlling seat (A1.10). A contract already approved turns its line into a check, not a risk.

## Out of scope

Any run time (F3/T171b); the `after_attack` kind and counters (6.6); hit
locations and tables (6.8, 7.3, 7.4); damage types and resistance (Reading 10);
the knocked-out state (7.2); permadeath/resurrection (GD8); any `crpg-rules`
change (L5); a route naming another route; editor recipes or forms (an M6 row);
`crpgc new` templates (byte-identical); UI.

## Open questions for the architect

Options and my pick; **[user]** marks the ones only the user can decide.

1. **The 6.2 composition.** (a) `AttributeMinusTarget { stat }`, defence = checked attribute − target stat (my pick: K6 names "skill minus target defence"; one named stat is least); (b) `StatMinusStat { actor, target }` (general, one more name per ability); (c) no variant, F3 derives it (rejected: the data must say when defence is composed).
2. **Where the reaction lives.** (a) `Ability.reaction` (my pick: the answer is the ability; "can be both" is free); (b) a ruleset-level `reactions` list naming ability ids (separates when from what; an id space neither ruleset needs).
3. **Trigger wire form.** (a) Adjacent `type`/`value` with a hand-written exact-keys decoder (my pick: `EngageTriggerWire` is the crate's trigger vocabulary and GD5 says additive); (b) `kind`-tagged (`Trigger`/`Subject` form, `ir.rs:44–120`), which handles unit variants without a reserved list.
4. **Who reacts.** (a) The one left or the one targeted only (my pick: both rulesets need only this; L5); (b) also an ally within `n` of the one targeted (needs `who` and a second distance; wait for a ruleset that asks).
5. **What the answer may target.** (a) The counterpart or the reactor (my pick: covers opportunity attack and shield); (b) self-only for `targeted`, counterpart-only for `leaves_reach` (stricter, two rules).
6. **The take rule.** (a) `All` + `Flat(u32)` (my pick: covers buffers, endurance and per-hit caps; neither ruleset needs shares); (b) add `Share { numerator, denominator }` now (split damage; unused today).
7. **Route placement.** (a) Named routes on the ruleset, `DamageEntry.route` names one (my pick: the location seam needs choosable shared routes); (b) inline ordered lists on `DamageEntry` (GD7's literal wording; a location would then choose among several inline lists — the same shape one remove away).
8. **Stat or pool targets.** (a) Both (my pick: 7.2/8.5 want persistent stats, 7.7 a per-fight buffer with `max`/`refresh`); (b) stats only (simpler; buffers then need a stat plus a refill effect).
9. **Death when health is not last.** (a) The health stat's transition alone, the walk continuing (my pick: one position-independent death rule); (b) the walk stops at the death step (damage after death is lost).
10. **[user] The unanswered window's default.** (a) `pass` absent, `use` authored (my pick: absence is today's behaviour); (b) `use` absent (a reaction never silently fails — game-feel, e.g. controller play).
11. **[user] May a reaction-marked ability also act ordinarily.** (a) Always yes (my pick: the Battle Brothers opportunity attack is the ordinary attack); (b) an extra `action: Option<bool>` to forbid it (so a "shield" cannot waste a turn).
12. **[user] Reactions answering reactions.** (a) `chain` present, default 0 (my pick: the mechanism exists, data forbids it by default); (b) no `chain` at all — reactions never answer reactions (a later additive member restores it).

## Agent log

- 2026-12-27 (UTC) · opencode-go/mimo-v2.6-pro + T171a3-draft-b · Wrote blind contract draft B for T171a3's combat-extras data families (reactions, damage routing, target stats in a roll), `crpg-data` only, with the settled 6.2/K6 answer, the two-ruleset examples, per-item tests and twelve open questions, because the architect merges two independent drafts into the real contract.
