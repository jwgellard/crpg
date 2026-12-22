# F0b facts: operation path in the sim

Facts only about the code at the base commit. Every claim cites `file:line`.

## 1. Header

- Base commit: `bc951c651d999c63c00560c5f0f15cf106ea67db` (`git rev-parse HEAD`)
- Date: 2026-12-22 (UTC)
- `wc -l` of every file under `crates/crpg-sim/src/` (recursive):

| file | lines |
|---|---:|
| `crates/crpg-sim/src/area.rs` | 254 |
| `crates/crpg-sim/src/combat/convert.rs` | 349 |
| `crates/crpg-sim/src/combat/definition.rs` | 965 |
| `crates/crpg-sim/src/combat/entry.rs` | 319 |
| `crates/crpg-sim/src/combat/error.rs` | 308 |
| `crates/crpg-sim/src/combat/mod.rs` | 171 |
| `crates/crpg-sim/src/combat/plan.rs` | 547 |
| `crates/crpg-sim/src/combat/resolve.rs` | 372 |
| `crates/crpg-sim/src/combat/rounds.rs` | 597 |
| `crates/crpg-sim/src/combat/rules_view.rs` | 268 |
| `crates/crpg-sim/src/combat/start.rs` | 1185 |
| `crates/crpg-sim/src/combat/tests.rs` | 791 |
| `crates/crpg-sim/src/combat/view.rs` | 260 |
| `crates/crpg-sim/src/continuation.rs` | 103 |
| `crates/crpg-sim/src/creature.rs` | 243 |
| `crates/crpg-sim/src/event.rs` | 46 |
| `crates/crpg-sim/src/hash.rs` | 49 |
| `crates/crpg-sim/src/history.rs` | 2490 |
| `crates/crpg-sim/src/history/tests.rs` | 1099 |
| `crates/crpg-sim/src/lib.rs` | 73 |
| `crates/crpg-sim/src/movement.rs` | 1015 |
| `crates/crpg-sim/src/preview/count.rs` | 464 |
| `crates/crpg-sim/src/preview/dist.rs` | 775 |
| `crates/crpg-sim/src/preview/mod.rs` | 471 |
| `crates/crpg-sim/src/store.rs` | 113 |
| `crates/crpg-sim/src/tick.rs` | 96 |
| `crates/crpg-sim/src/timeline.rs` | 131 |
| `crates/crpg-sim/src/transform.rs` | 31 |
| `crates/crpg-sim/src/world.rs` | 1489 |
| **total** | **15074** |

## 2. Combat's command path today

### `CombatAction` — definition verbatim

`crates/crpg-sim/src/combat/definition.rs:921-943` (re-exported at `crates/crpg-sim/src/lib.rs:43`):

```rust
/// One player/authoritative action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CombatAction {
    /// Use one listed ability from `actor` onto `target`.
    UseAbility {
        /// The acting combatant; must hold the active turn.
        actor: EntityId,
        /// The ability to use; must be one listed ability.
        ability: Ulid,
        /// The targeted combatant.
        target: EntityId,
    },
    /// Complete the active turn without spending, drawing, damage, or effect.
    EndTurn {
        /// The acting combatant; must hold the active turn.
        actor: EntityId,
    },
    /// Clear `actor`'s RT standing order (ADR-0029 T8). RT only.
    Stop {
        /// The combatant whose order is cleared.
        actor: EntityId,
    },
}
```

Exactly three variants: `UseAbility` (`definition.rs:925-932`), `EndTurn` (`definition.rs:934-937`), `Stop` (`definition.rs:939-942`).

### The non-history sim path (free functions, mutate `World` in place)

Validation-before-mutation is the transaction mechanism; there is no staged clone on this path (`resolve.rs:41-46`, `plan.rs:227-242`).

1. **`perform_action`** — `crates/crpg-sim/src/combat/resolve.rs:41-46`:

```rust
pub fn perform_action(
    world: &mut World,
    action: &CombatAction,
) -> Result<Option<ActionOutcome>, CombatError> {
    perform_action_tracked(world, action).map(|(outcome, _)| outcome)
}
```

2. **`perform_action_tracked`** — `crates/crpg-sim/src/combat/resolve.rs:55-152`:

```rust
pub(crate) fn perform_action_tracked(
    world: &mut World,
    action: &CombatAction,
) -> Result<(Option<ActionOutcome>, TransitionFacts), CombatError> {
```

   - First line: `validate_action(world, action)?;` (`resolve.rs:59`).
   - `match *action` (`resolve.rs:60-151`): three arms, no wildcard.
   - `Stop`: sets `Combatant.order = None` through `world.combatants_mut()` (`resolve.rs:61-68`).
   - `EndTurn`: collects dead combatant ids, removes them from `world.timeline_mut()` (`resolve.rs:70-78`), calls `end_turn(world)` (`resolve.rs:79`; `tick.rs:47-52`), then `advance_tracked(world)` (`resolve.rs:81`; `rounds.rs:144-242`).
   - `UseAbility` in `EncounterMode::RealTime`: writes `StandingOrder { ability, target, repeat }` on the actor (`resolve.rs:90-106`), no resolve/spend/draw.
   - `UseAbility` in turn-based: `resolve_use(world, actor, ability, target)` (`resolve.rs:107`; `resolve.rs:162-291`), then dead-id timeline removal (`resolve.rs:114-122`), `live_sides` (`resolve.rs:123`), and one of: terminal (`set_terminal`, `resolve.rs:126-132`; `rounds.rs:249-256`), `advance_tracked` when the actor died (`resolve.rs:133-134`), `end_turn` + `advance_tracked` when `ends_turn` (`resolve.rs:135-138`), or `combat.active = Some(actor)` (`resolve.rs:139-147`).
   - Reads: `world.combat()` (definition, round, mode, active, clock/round_ticks), `world.combatants()`, `world.timeline()`, `world.contains`, `world.interners`, `world.movers` (range stage), `world.entities` via phases. Writes: `combatants` (health/dead/action_pool/extra_pools/attached/order), `timeline`, `combat` (round, active, mode, clock, pending_mode, pending_joins, deleted end state), `interners` (a `TargetStat` stat via `resolve_use` at `resolve.rs:174-176`), `rng` (`combat.roll` via `resolve` and `damage_for`), `events` (`SimEvent::Died` push at `resolve.rs:262-267`). World fields are `world.rs:71-125`; accessors `world.rs:1188-1298`.

3. **`validate_action` / `admit` / `range_stage`**:
   - `plan.rs:252-254`:

```rust
pub fn validate_action(world: &World, action: &CombatAction) -> Result<(), CombatError> {
    admit(world, action, Admission::Execute)
}
```

   - `admit` — `crates/crpg-sim/src/combat/plan.rs:270-447`:

```rust
pub(crate) fn admit(
    world: &World,
    action: &CombatAction,
    admission: Admission,
) -> Result<(), CombatError> {
```

     Reads `world.combat()`, `world.combatants()`, `world.contains`, `world.timeline()` (through `live_sides`), `world.movers()` (`range_stage`, `plan.rs:452-471`), `world.interners()` (clone passed to `action_plan` at `plan.rs:442`). No writes (`plan.rs:227-242`). Pinned stage order documented `plan.rs:230-249`; `match *action` at `plan.rs:282-445` (three arms, no wildcard). If `definition.derived` is non-empty the last stage runs `action_plan` (`plan.rs:440-443`).
   - `action_plan` — `plan.rs:47-223` (`pub(crate) fn action_plan(world: &World, mut scratch: Interners, entry: &AbilityDefinition, actor: EntityId, target: EntityId) -> Result<ActionPlan, CombatError>`); reads-only, all interning into `scratch` (`plan.rs:43-46`, `25-26`).
   - `range_stage` — `plan.rs:452-471`: if `entry.range` is `Some`, requires movers for actor and target (`world.movers().get(..)`), else `CombatError::OutOfRange`. No transform read; `grep transforms|Transform` in `crates/crpg-sim/src/combat` finds only a doc comment at `entry.rs:280`.

4. **`resolve_use`** — `crates/crpg-sim/src/combat/resolve.rs:162-291`:

```rust
pub(crate) fn resolve_use(
    world: &mut World,
    actor: EntityId,
    ability: Ulid,
    target: EntityId,
) -> ActionOutcome {
```

   Reads `world.combat()` (clones definition, reads round), `world.interners()`; writes a `TargetStat` defence name into `world.interners_mut()` (`resolve.rs:174-176`), calls `action_plan` (`resolve.rs:177-179`), builds `ResolutionRequest` on stream `COMBAT_ROLL_STREAM` (`resolve.rs:191-203`), calls `resolve(&request, &context, world.rng_mut())` (`resolve.rs:218`, `resolve.rs:241`), `damage_for` (`resolve.rs:244`; `297-312`), `spend_costs` (`resolve.rs:246`; `315-337`), writes target health/dead and pushes `SimEvent::Died` at tick (`resolve.rs:247-267`), `attach_effect` on success (`resolve.rs:268-275`; `340-372`), returns `ActionOutcome` (`resolve.rs:278-290`; struct `definition.rs:945-965`).

5. **`legal_actions`** — `plan.rs:496-546`:

```rust
pub fn legal_actions(
    world: &World,
    actor: EntityId,
) -> Result<Vec<CombatAction>, LegalActionsError> {
```

   Read-only; calls `validate_action` on the closing action and every candidate (`plan.rs:506-543`), bounded by `MAX_LEGAL_ACTIONS = 4096` (`definition.rs:25`; `plan.rs:524-530`).

6. **RT tick replay of stored orders** — `execution_stage` `rounds.rs:456-563` constructs `CombatAction::UseAbility` from `Combatant.order` (`rounds.rs:487-491`), calls `validate_action` (`rounds.rs:491`) and `resolve_use` (`rounds.rs:513`); `OutOfRange` leaves the order due (`rounds.rs:492-494`).

### The history-wrapped path (the only journaled path)

7. **`HistoryWorld::perform_action`** — `crates/crpg-sim/src/history.rs:1056-1077`:

```rust
pub fn perform_action(
    &mut self,
    action: &CombatAction,
) -> Result<Option<ActionOutcome>, HistoryError> {
```

   - `let mut world = self.world.clone();` (`history.rs:1060`).
   - `perform_action_tracked(&mut world, action)` (`history.rs:1061`); gameplay error returns `HistoryError::Combat(error)` (`history.rs:1063`) and drops the clone.
   - Drains `world.events_mut()` (`history.rs:1065`), reads `world.tick()` (`history.rs:1066`).
   - Event order: `resolved_event(produced)` first if `Some` (`history.rs:1068-1070`; `1321-1331`), then each drained legacy event translated (`history.rs:1071-1073`; `translate_legacy` `1312-1320`), then `push_transition(&mut events, &facts)` (`history.rs:1074`; `1350-1369`, plus `push_lead` `1333-1349`).
   - `self.commit(world, events, tick)?` (`history.rs:1075`; `1214-1277`). Commit is the only writer of `self.world`, `self.pending`, `self.next_seq`, `self.version` (`history.rs:1273-1275`, doc `591-592`, `408-411`).

8. **`HistoryWorld::commit`** — `crates/crpg-sim/src/history.rs:1214-1277`: validates `ActionResolved` outcome length and vocabulary (`1220-1230`), sequence range (`1231-1235`), retained count `MAX_HISTORY_EVENTS` (`1236-1243`), canonical bytes per new envelope `MAX_HISTORY_BYTES` (`1244-1260`), assigns version (`1261-1272`), replaces world and appends to `Journal` (`1273-1275`). A failure returns before `self.world = world` (`history.rs:1273`), so the staged clone is dropped.

9. **Other journaled combat entry points** (same clone/drain/commit shape): `start_encounter` `929-934`, `start_encounter_in_mode` `936-967`, `start_encounter_with_members` `969-999`, `join_encounter` `1001-1025`, `leave_encounter` `1027-1054`, `tick` `873-879` / `tick_with_movement` `881-927`, `end_encounter` `1083-1103`, `request_mode` `1105-1116`, `perform_move` `569-589`.

### Every `match` on `CombatAction` in the workspace

| file:line | scrutinee | arms (patterns) | wildcard? |
|---|---|---|---|
| `crates/crpg-sim/src/combat/plan.rs:282` | `match *action` (`admit`) | 3: `Stop`, `EndTurn`, `UseAbility` | no |
| `crates/crpg-sim/src/combat/resolve.rs:60` | `match *action` (`perform_action_tracked`) | 3: `Stop`, `EndTurn`, `UseAbility` | no |
| `crates/crpg-script/src/bindings.rs:299` | `match *action` (`proposal_actor`) | 1 arm, 3 alternate patterns (`UseAbility \| EndTurn \| Stop`) | no |
| `crates/crpg-cli/src/combat_apply.rs:111` | `match *action` (actor) | 1 arm, 3 alternate patterns | no |
| `crates/crpg-cli/src/combat_apply.rs:119` | `match *action` (`perform`) | 3: `UseAbility`, `EndTurn`, `Stop` | no |
| `crates/crpg-cli/src/play.rs:187` | `match *option` (`option_text`) | 3: `UseAbility`, `EndTurn`, `Stop` | no |
| `crates/crpg-cli/tests/play.rs:366` | `match *option` | 1 arm + `_ => false` | yes |
| `crates/crpg-godot/src/core/tests.rs:625` | `match action` | 1 arm + `_ => false` | yes |
| `crates/crpg-server/src/host/records.rs:19` | `match *action` (`involved_entities`) | 2: `UseAbility`, `EndTurn \| Stop` | no |
| `crates/crpg-server/src/host/resolve.rs:186` | `match *action` (`legal_body`) | 3: `UseAbility`, `EndTurn`, `Stop` | no |
| `crates/crpg-server/tests/host_ai.rs:522` | `match action` (`action_actor`) | 1 arm, 3 alternate patterns | no |
| `crates/crpg-server/tests/host_legal.rs:309` | `match x` | 3: `UseAbility`, `EndTurn`, `Stop` | no |
| `crates/crpg-sim/tests/legal_actions.rs:568` | `match option` | 3: `UseAbility`, `EndTurn`, `Stop` | no |
| `crates/crpg-sim/tests/rt_orders.rs:474` | `match option` | 3: `UseAbility`, `Stop`, `EndTurn` | no |

`matches!` uses (not `match` expressions): `crates/crpg-server/src/host.rs:2640`, `crates/crpg-sim/tests/legal_actions.rs:644`, `crates/crpg-sim/tests/rt_contract.rs:899`, `:927`, `crates/crpg-sim/tests/rt_orders.rs:544`, `:599`, `:630`, `crates/crpg-sim/tests/surface_stats_contract.rs:888`, `crates/crpg-testkit/tests/ai_mvp.rs:44`. `let ... else` / `if let` on `CombatAction`: `crates/crpg-ai/src/mvp.rs:96` (`let CombatAction::UseAbility`), `:121` (`if let`), `crates/crpg-server/src/host/resolve.rs:170` (`approachable`).

### Callers outside `crpg-sim`

`crpg-server`:
- Intent-to-`CombatAction`: `crates/crpg-server/src/host/resolve.rs:26-41` (v4 body -> `CombatAction`), `:71-95` (v4 body -> `Intent::Action(CombatAction)` at `:78-85`); `Intent::Action(CombatAction)` at `crates/crpg-server/src/host.rs:921-925`.
- Pre-checks with `validate_action`: `host.rs:2405` (gameplay class before reservation), `:2452` (`EndTurn` for move planning), `:2630` (turn approach), `:5068` (`run_host_action`), `:5330` (`legal_intents` guard), `:5686` (approach); `host/resolve.rs:173` (`approachable`, compares `Err(OutOfRange)`).
- Apply/commit via `HistoryWorld::perform_action`: `host.rs:2500` (`Stop` to clear a standing order), `:2539` (accepted `Intent::Action`), `:5070` (`run_host_action`); `host/ai.rs:201` builds `CombatAction::EndTurn`; `host/ai.rs:266-275` (`Decision::Act(action)` -> `host_action`); `host.rs:5867-5868` (turn timer `EndTurn` -> `run_host_action`).
- `legal_actions`: `host.rs:1266` (`legal_intents`), `:1324` (`legal_orders`).
- Matches/capture: `host/records.rs:17-31` (`involved_entities`), `host/resolve.rs:181-203` (`legal_body`), `host/records.rs:68-100` (`capture_outcome` reads `HistoryEvent::ActionResolved`), `checkpoint.rs:436-445` (`outcome_matches` reads `ActionResolved`).

`crpg-ai`:
- `crates/crpg-ai/src/mvp.rs:40-47`: `decide(world: &World, actor, sides, nav)` calls `legal_actions(world, actor)?` (read-only; crate doc `crates/crpg-ai/src/lib.rs:6-10` says it never mutates or calls a host operation).
- `mvp.rs:147`: `validate_action(world, &probe) == Err(CombatError::OutOfRange)`.
- Constructs `CombatAction` only: `mvp.rs:61`, `:66`, `:83`, `:85`, `:96`, `:121`, `:142`; `Decision::Act(CombatAction)` at `mvp.rs:20`.
- No `perform_action`, no `HistoryWorld` in `crates/crpg-ai/src`.

`crpg-script`:
- `crates/crpg-script/src/bindings.rs:37`: imports `perform_action, validate_action, ActionOutcome, CombatAction, CombatError, World`.
- `ActionBindings::dispatch` `bindings.rs:409-451`: `validate_action(world, &CombatAction::EndTurn { actor })` at `:419` (actor validation); handler returns `Result<Vec<CombatAction>, HandlerError>` (`bindings.rs:48-49`); `proposal_actor` match at `:299-303`; stages `let mut staged = world.clone()` at `:441`, applies each proposal through `perform_action(&mut staged, proposal)` at `:444-445`, publishes `*world = staged` at `:446`.
- `pages.rs` has no `CombatAction`: `PageEffect` is only `SetQuestState` (`crates/crpg-script/src/pages.rs:36-44`), `PAGES_CALL_OPERATIONS: bool = false` (`pages.rs:30-32`).

`crpg-testkit`:
- `tests/support/combat.rs:555` (`perform_action`), `tests/support/srd.rs:669` (`perform_action`), `:729` (`perform_action`); `tests/support/headless.rs:1054`, `:1060` (`HistoryWorld::perform_action`).
- `tests/ai_mvp.rs`: `legal_actions` at `:72`, `:146`, `:177`, `:487`, `:530`, `:572`, `:596`, `:657`, `:690`, `:781`, `:795`, `:820`, `:845`, `:885`, `:965`, `:1080`, `:1120`, `:1296`; `validate_action` at `:534`, `:542`, `:849`; `perform_action` at `:366`, `:670`, `:698`, `:728`, `:736`, `:787`, `:796`, `:824`, `:1010`, `:1032`, `:1050`, `:1089`, `:1102`; helper `use_ability` builds `CombatAction::UseAbility` at `tests/ai_fixture/mod.rs:116-118`.

Also outside those four crates: `crates/crpg-cli/src/combat_apply.rs:117`, `:347`, `:371` (`perform_action`); `crates/crpg-cli/src/play.rs:110` (`legal_actions`); `crates/crpg-godot/src/core/tests.rs:595`, `:636` (`perform_action` oracle), `:617` (`legal_actions`); `crates/crpg-net/tests/support/driver.rs:533` (`perform_action` in the simulated driver).

## 3. History and journal

### `HistoryEvent` — definition verbatim

`crates/crpg-sim/src/history.rs:78-173` (enum starts `:88-90`; re-exported at `lib.rs:56`):

```rust
/// One authoritative history fact, in the wrapper's own terms.
///
/// A separate sim-owned, core-closed vocabulary (T020, ADR-0017): structural
/// and death facts mirror the drained legacy queue one-for-one while the
/// richer variants carry only symbolic outcome strings, reported damage,
/// widened rounds, modes and entity references — never rolls, margins, DCs,
/// or interned handles. The last five variants are version 2 (T138b and
/// T139c, ADR-0029 N5); records never make a wrapper version 2 (T139 D12). Serializes with adjacent `type`/`value` tags in snake
/// case; deserialization requires `type` before `value` and rejects the
/// reverse order before decoding the value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum HistoryEvent {
    /// The wrapper spawned this entity.
    Spawned {
        /// The minted entity.
        entity: EntityId,
    },
    /// The wrapper despawned this entity.
    Despawned {
        /// The removed entity.
        entity: EntityId,
    },
    /// Combat killed this entity, translated from the drained legacy queue.
    Died {
        /// The combatant whose health reached zero.
        entity: EntityId,
    },
    /// One accepted ability use resolved, including legal failure.
    ActionResolved {
        /// The acting combatant.
        actor: EntityId,
        /// The targeted combatant.
        target: EntityId,
        /// The ability that was used.
        ability: Ulid,
        /// The symbolic outcome: `critical_success`, `success`, `failure`,
        /// `critical_failure`, or `custom:<n>` with decimal `n` and no
        /// leading zeros.
        outcome: String,
        /// The reported flat damage applied (zero on failure or unmapped
        /// outcomes; possibly overkill, never an inferred health delta).
        damage: u32,
    },
    /// One logical turn actually started, as observed by the controller
    /// branch that refreshed it.
    TurnStarted {
        /// The incoming turn head.
        actor: EntityId,
        /// The combat round widened from the persisted `u32` counter.
        round: u64,
    },
    /// The first transition to terminal, never an explicit release.
    EncounterEnded {
        /// The naturally completed encounter.
        encounter: Ulid,
        /// The closing combat round widened from the persisted counter.
        round: u64,
    },
    /// A round started in RT (ADR-0029 T6, D10).
    RoundStarted {
        /// The new round, widened from the persisted `u32`.
        round: u64,
    },
    /// A pending mode applied at a round boundary (ADR-0029 T10).
    ModeChanged {
        /// The mode now in force.
        mode: EncounterMode,
        /// The round the switch started, widened.
        round: u64,
    },
    /// A due order failed validation and was cleared (ADR-0029 T7, D11). An
    /// `OutOfRange` failure is not journaled: that order stays due (ADR-0036
    /// X3).
    OrderEnded {
        /// The combatant whose order ended.
        actor: EntityId,
    },
    /// A record-holding creature joined a live encounter (T139).
    Joined {
        /// The entrant.
        entity: EntityId,
    },
    /// A combatant left a live encounter without despawning (T139).
    Left {
        /// The leaver.
        entity: EntityId,
    },
    /// A turn-based move (ADR-0036 W4); version 3.
    Moved {
        /// The creature that moved.
        entity: EntityId,
        /// The route walked, start first; 2 to 64 points.
        points: Vec<[Fx16_16; 3]>,
    },
}
```

Variant lines: `Spawned` 92-95, `Despawned` 97-100, `Died` 102-105, `ActionResolved` 107-121, `TurnStarted` 124-129, `EncounterEnded` 131-136, `RoundStarted` 138-141, `ModeChanged` 143-148, `OrderEnded` 152-155, `Joined` 157-160, `Left` 162-165, `Moved` 167-172. Version predicates: `is_v2` (`history.rs:175-186`: the five v2 variants), `is_v3` (`history.rs:188-192`: only `Moved`). Wrapper version constants: `HISTORY_VERSION = 3` (`:72`), `HISTORY_VERSION_V1 = 1` (`:74`), `HISTORY_VERSION_V2 = 2` (`:76`).

### Append, encode, hash, load/replay

- **Envelope**: `HistoryEnvelope { tick: Tick, seq: u64, payload: HistoryEvent }`, canonical field order declared at `history.rs:200-207`; serde Serialize derived (`:199`); custom Deserialize via `EnvelopeVisitor` (`:209-276`) rejecting duplicate/unknown/missing keys.
- **Append**: `HistoryWorld::commit` constructs one envelope per event with `tick` and sequential `seq` (`history.rs:1247-1252`), encodes each exactly once through `envelope_len` (`:1253`; `1427-1433`), adds its length to the cached journal total and fails `ByteLimit` over `MAX_HISTORY_BYTES` (`:1253-1257`), assigns `next_seq = end` (`:1231-1235`, `1275`), and calls `Journal::append(envelopes, bytes)` (`:1274`; `399-406`). `Journal` is `Vec<HistoryEnvelope>` plus a non-persisted cached byte total (`:350-364`); `Serialize` writes only the envelope sequence (`:438-447`); `drain_prefix` subtracts removed bytes on `acknowledge` (`:412-428`; `acknowledge` `:1189-1208`).
- **Encode**: events use serde adjacent tags `type`/`value` snake_case (`:88-90`); `envelope_len` calls `serde_json::to_vec(envelope).len()` (`:1427-1433`); in test builds a `thread_local!` `ENCODINGS` counter records each call (`:1414-1418`). Three encoding sites are pinned: `envelope_len`, `history_hash` and `PendingSeqVisitor::visit_seq` (`history/tests.rs:1049-1083`; see section 8).
- **Decode**: `PayloadVisitor` requires `type` then `value` before decoding the value and dispatches by tag string (`history.rs:2100-2226`, exhaustive tag match `2132-2220`, with `"unknown history event type"` at `:2219`); per-variant field structs/visitors with duplicate/unknown/missing rejection are `history.rs:1440-2099`; `ActionResolved.outcome` is bounded to `MAX_HISTORY_STRING_BYTES` and checked against the outcome vocabulary during decode (`:1512-1674`, `:2151-2158`; `is_valid_outcome` `:1383-1405`); `Moved.points` bounded 2..=64 (`:1971-2015`, errors `:2008`, `:2011`). `WrapperVisitor` (`:2247-2374`) requires exact keys, accepts versions 1/2/3 (`:2319-2324`), rejects a v1 journal holding a v2 event or RT-capable encounter (`:2325-2341`), rejects a v3 event below version 3 (`:2342-2351`), requires `next_seq != 0`, `acknowledged < next_seq`, empty inner legacy queue (`:2352-2361`), and `validate_journal` checks contiguous sequences and monotone ticks not after the world tick (`:2378-2418`). Loader bounds retained count/bytes before/while decoding through `PendingSeqVisitor` and `CappedSeed` (`:2435-2489`).
- **Hash**:
  - `state_hash(world) -> [u8; 32]` (`crates/crpg-sim/src/hash.rs:37-49`): checks every transform position/velocity is finite, then BLAKE3 over canonical JSON of the whole `World`. Field list is `world.rs:71-125`; no exclusions (`hash.rs:10-16`).
  - `history_hash(world: &HistoryWorld) -> [u8; 32]` (`crates/crpg-sim/src/history.rs:1297-1309`): finite-transform check, then BLAKE3 over canonical JSON of the whole wrapper. `HistoryWorld` Serialize fields in declaration order are `version`, `world`, `acknowledged`, `next_seq`, `pending` (`:457-469`), and `pending` serializes as the envelope list alone (`:438-447`). Doc: covers “every serialized authoritative field, including pending history and acknowledgement state, with no exclusions” (`:16-20`, `:1287-1296`).
  - Authority hash: `Host::authority_hash(&self) -> [u8; 32]` returns `history_hash(&self.history)` (`crates/crpg-server/src/host.rs:1176-1179`).
- **Replay**: `history.rs` has no replay/re-application function (`grep replay` finds no match). Replay in the repo is input replay through `crpg-testkit`: `play_replay` (`crates/crpg-testkit/src/replay.rs:371`), `play_and_verify` (`:442-462`) applies caller `ApplyInput` payloads to a `World`, ticks, and records `state_hash`; `run_hash_sequence` (`harness.rs:186-195`) does the same with `ScriptStep`. `HistoryWorld` exposes `read_after` (`history.rs:1149-1187`) for consumers (host capture/dispatch, `host.rs:5429-5448`, `5797`) and `HistoryWorld::deserialize` is the only load path; the host checkpoint embeds it (`checkpoint.rs:105-128`, `:130-165`, `:476`, `:594-597`). ADR A1.6 says future replay re-runs the handler (`docs/adr/0039-crpg-range-and-scope.md:684-691`); no such sim replay exists at this base.

### Size / count bounds on event payloads today

- Sim journal constants (`history.rs:63-70`): `MAX_HISTORY_EVENTS = 4096`, `MAX_HISTORY_BYTES = 1_048_576` canonical envelope bytes, `MAX_HISTORY_PAGE = 256`, `MAX_HISTORY_STRING_BYTES = 256` UTF-8 bytes. `StringLimit` is checked only on `ActionResolved.outcome` in `commit` (`:1220-1230`); `EventLimit` (`:1236-1243`), `ByteLimit` (`:1253-1257`), `SequenceExhausted` (`:1231-1235`, `:1259`). Commit check order is documented `history.rs:1206-1213` and validated by `history/tests.rs:709`.
- Per-payload bounds: `ActionResolved.outcome` <= 256 bytes and closed vocabulary (`:1220-1229`, `:1512-1674`, `:2151-2158`); `Moved.points` 2..=64 points of `[Fx16_16; 3]` (`:1971-2015`, `MAX_ROUTE_POINTS` from `movement.rs`); `HistoryEnvelope.tick` is `Tick` (`u64`) and `seq` is `u64` (`:200-206`). No separate per-event byte cap exists beyond the journal's cumulative `MAX_HISTORY_BYTES` (`:1244-1257`).
- Server capture bounds that assume sim journal event shapes (`crates/crpg-server/src/capture.rs`): `MAX_CAPTURE_RECORDS = 4096` (`:37`), `MAX_CAPTURE_BYTES = 8 MiB` (`:38`), `MAX_CAPTURE_RECORD_BYTES = 16 KiB` (`:41`), `MAX_CAPTURE_PAGE = 256` (`:43`), `MAX_NEW_EVENTS_PER_COMMAND = 3` (`:44-48`, assumed `ActionResolved + Died + TurnStarted|EncounterEnded`), `MAX_NEW_EVENTS_PER_COMMAND_RT = 4` (`:49-51`, adds `ModeChanged + RoundStarted`), `MAX_HOST_RECORD_EVENTS = MAX_HISTORY_EVENTS` (`:52-53`), `MAX_HOST_RECORD_BYTES = MAX_HISTORY_BYTES + 65_536` (`:54-59`), `MAX_OUTCOME_BYTES = 256` (`:71-72`), `check_host_record` called at `host/records.rs:57-64`.

### Existing goldens / tests that pin `HistoryEvent` encoding

- `crates/crpg-sim/tests/goldens/history_v1.x86_64-{pc-windows-msvc,unknown-linux-gnu}.txt` (18 lines each): read by `history_golden` (`crates/crpg-sim/tests/history_golden.rs:184`; path `:190`), oracle `assert_oracle` `:55-175`; written by `examples/generate_history_golden.rs` from `tests/support/history_schedule.rs`.
- `crates/crpg-sim/tests/goldens/history_v2.x86_64-{pc-windows-msvc,unknown-linux-gnu}.txt` (31 lines each): read by `history_v2_golden` (`crates/crpg-sim/tests/history_v2_golden.rs:186`; path `:192`); written by `examples/generate_history_v2_golden.rs` from `tests/support/history_v2_schedule.rs` (`GOLDEN_STEPS = 31` at `:38`).
- `crates/crpg-sim/tests/goldens/history_v3.x86_64-{pc-windows-msvc,unknown-linux-gnu}.txt` (11 lines each): read by `history_v3_golden` (`crates/crpg-sim/tests/history_v3_golden.rs:170`; path `:176`), oracle `assert_oracle` `:69-135` (asserts exact journal payloads at `:76-104` and versions at `:106-112`); written by `examples/generate_history_v3_golden.rs` from `tests/support/history_v3_schedule.rs` (`GOLDEN_STEPS = 11` at `:28`).
- Exact-encoding unit/contract tests: `history_v2.rs:81 r16_exact_encodings`, `history_v2.rs:149 r16_key_faults`; `history_v2_contract.rs:58 h1_payload_encodings_and_round_trip`, `:102 h1_payload_load_faults`; `history_join.rs:262` / `history_join_contract.rs:201 b35_payload_bytes_and_round_trips` (joined/left payload bytes); `movement_turn.rs:772`, `:856` and `movement_turn_contract.rs:813` (moved encoding); `history.rs:1054 oversized_outcome_fails_before_later_fields`; `history/tests.rs:709 commit_check_order_and_rollback`, `:754`, `:819`, `:865` encoding-count tests, `:1036 journal_debug_matches_the_envelope_sequence`, `:1049 every_envelope_encoding_site_is_accounted_for`.
- Server fixture with encoded events: `crates/crpg-server/tests/fixtures/three_combatants.json:326-...` (`"type": "spawned"`, `"turn_started"`) loaded by `crates/crpg-server/tests/host_capture.rs:17`, `:54`, `host_ai.rs:11`, `:31`, and others; not under a `goldens/` directory.
- `HISTORY_VERSION == 3` pins: `history_v2_contract.rs:468`, `history_v2.rs:623`, `history_v3_golden.rs:112`, `history_join.rs:822`, `movement_turn.rs:1138`, `movement_turn_contract.rs:647`; `is_v3` only `Moved` asserted by `movement_turn.rs:966 c5_is_v3_is_only_moved`.

## 4. Staging and commit today

### Staged clones / transactions

| site | stages | commit | abort/rollback | clone cost |
|---|---|---|---|---|
| `HistoryWorld::perform_action` (`history.rs:1056-1077`) and every other `HistoryWorld` mutating op | `self.world.clone()` at `history.rs:1060` (`519,533,546,557,574,637,654,674,689,703,714,728,736,752,802,825,849,882,941,975,1002,1028,1060,1084,1106`) | `commit` sets `self.world = world` (`history.rs:1273`) | any error returns before `commit`; clone dropped; journal/seq/version unchanged (`history.rs:1214-1277`) | one whole `World` clone per call |
| `HistoryWorld::run_script` (`history.rs:748-790`) | `let mut staged = self.world.clone()` (`:752`) | `commit(staged, events, tick)` (`:788`) | `NotScriptChange` unless events are only `Spawned/Despawned`, holder liveness matches, and `self.world.script_only_change(&staged)` (`:757-781`); errors drop staged | one whole `World` clone |
| `crpg-script` `ActionBindings::dispatch` (`bindings.rs:409-451`) | `let mut staged = world.clone()` (`:441`) | `*world = staged` (`:446`) | first failing `perform_action` returns `Apply` and drops staged (`:444-445`) | one whole `World` clone |
| `crpg-script` interpreter fresh slice (`interpreter.rs:863-891`) | `let mut staged = world.clone()` (`:870`) | `*world = staged` on Completed/Suspended (`:875`, `:879`) | Faulted drops staged (`:888`) | one whole `World` clone per slice (called inside `HistoryWorld::run_script`, so two clones per page pass) |
| interpreter resume (`interpreter.rs:894-969`) | clone at `:928` (no-next), `:933` (`execute` clones no `World`; the three clone sites are `:870`, `:928`, `:933`) | `*world = staged` at `:930`, `:939`, `:946` | stale holder despawned on live world (`:916`, `:901`); Faulted despawns holder on live world (`:959`) and returns fault | one whole `World` clone per resume |
| `crpg-sim` `transfer_entity` (`area.rs:219-254` partial, `183-209`) | `staged_source = source.clone()`, `staged_destination = destination.clone()` (`:191-192`) | `*source = staged_source; *destination = staged_destination` (`:206-207`) | preflight before clones (`:183`, `:224`); otherwise errors drop both | two whole `World` clones |
| `transfer_history_entity` (`area.rs:219-254`) | `source.clone()`, `destination.clone()` (both `HistoryWorld`, `:236-237`) | `*source = staged_source; *destination = staged_destination` (`:251-252`) | `SourceHistory` then `DestinationHistory` before publish (`:238-244`); failures publish neither | two whole `HistoryWorld` clones (each includes `World` + journal) |
| `crpg-rules` `resolve` (`resolution.rs:480-712`) | `let mut staged = rng.clone()` (`:614`) | `*rng = staged` only when `rolled` (`:705-707`) | else RNG unchanged | clone of the whole `DeterministicRng` (seed + stream map, `rng.rs:116-120`) |
| free combat functions (`perform_action`, `perform_action_tracked`, etc.) | none | mutate `world` in place after `validate_action` (`resolve.rs:59`; `plan.rs:227-242`) | validation-before-mutation; any post-validation `expect` is a contract panic (`resolve.rs:64-65`, `181-182`, `218-219`) | no clone |
| host (`crpg-server`) | no own `World` clone found (`grep world.clone` in `host.rs`/`host/*.rs` none; only view/session clones); uses `HistoryWorld` ops and `HistoryWorld::run_script` (`host/pages.rs:94-115`) | inside sim's `commit` | sim commit rejection (`HistoryError`) mapped to `HostError::Invariant` (`host/pages.rs:110-114`, `host.rs:5069-5074`) | delegates to sim |

`World` derives `Clone` and `PartialEq` (`world.rs:70`) and contains arena, transforms, timeline, events, `rng`, tick, combatants, `combat: Option<CombatState>` (whose `definition` is a `CombatDefinition`, `definition.rs:831-854`), interners, area, creatures, movers, nav, continuations, dialogues, quests (`world.rs:71-125`). `HistoryWorld` derives `Clone` too (`history.rs:457-469`).

### Declared writes / store-scope notion (A1.4, A2.1)

- No `notion` of handler-declared writes exists: `grep -rn "declared_change\|declared writes\|DeclaredChange\|allowed_stores\|NotAllowedChange\|store_scope" crates/ --include=*.rs` returns no match. The only comparable guard is `World::script_only_change(&self, staged: &World) -> bool` (`crates/crpg-sim/src/world.rs:1441-1481`), crate-private, called only by `HistoryWorld::run_script` (`history.rs:780`). It compares `transforms, timeline, rng, tick, combatants, combat, interners, area, creatures, movers, nav, dialogues` for equality (`world.rs:1452-1464`) and checks entity liveness against continuation holders (`:1468-1479`); `quests`, continuations of ids live in both, arena free list/generations and `events` are deliberately not compared (`:1448-1451`).
- Scope names in code: `PreviewScope { Actionable, Planning }` is preview admission scope, unrelated to stores (`crates/crpg-sim/src/preview/mod.rs:39-45`); `VariableScope { Campaign, World, Area, Graph }` is authored variable scope in data (`crates/crpg-data/src/types.rs:233-242`); data marks `World`/`Graph`/campaign/area variables as having no store (`crates/crpg-data/src/runnable.rs:136-194`).
- Store abstraction: `ComponentStore<T>` is one typed `IndexMap<EntityId, T>` (`crates/crpg-sim/src/store.rs:1-14`, `32-95`), with `insert`, `remove`, `get`, `get_mut`, `contains`, `len`, `is_empty`, `clear`, `iter`, `iter_mut`. `World` holds separate typed `ComponentStore` fields (`transforms` `world.rs:73`, `combatants` `:85`, `creatures` `:106`, `movers` `:111`, `continuations` `:119`, `dialogues` `:122`) plus non-store fields; there is no store enum, registry, or scope tag in `crpg-sim`.
- Mutability: most component mutators are `pub(crate)` (`combatants_mut` `world.rs:1242`, `creatures_mut` `:1252`, `movers_mut` `:1263`, `continuations_mut` `:1286`, `combat_mut` `:1422`, `interners_mut` `:1437`), while `transforms_mut` (`:1200`), `timeline_mut` (`:1210`), `events_mut` (`:1221`) and `rng_mut` (`:1227`) are public.

## 5. Rest and pools

- Authored side: `RefreshWire::OnRest(RestId)` (`crates/crpg-data/src/combat.rs:190-197`, variant `:196`) and data `RestId(pub Ulid)` (`combat.rs:208`, transparent serde; wire decode at `combat.rs:949-950`). Runtime side: `RefreshTrigger::OnRest(RestId)` (`crates/crpg-rules/src/resource.rs:33-51`, variant `:46`), `RestId(pub Ulid)` (`resource.rs:30-31`), `RefreshEvent::Rest(RestId)` (`resource.rs:61-72`, variant `:69`); re-exported `crates/crpg-rules/src/lib.rs:35`. Conversion authored -> runtime: `convert_refresh` maps `AuthoredRefresh::OnRest(rest) => RefreshTrigger::OnRest(RulesRestId(rest.0))` (`crates/crpg-sim/src/combat/convert.rs:33-42`, specifically `:37`).
- Pool type: `ResourcePool { id, max, current, refresh, refill: Option<NonZeroU32> }` (`crates/crpg-rules/src/resource.rs:74-88`); `spend(amount) -> Result<(), RulesError>` subtracts after checking `amount <= current` (`:184-193`); `refresh(event) -> bool` matches `(refresh_trigger, event)`, full refill resets to `max`, partial adds `refill` saturating to `max` (`:206-229`); `RefreshTrigger::OnRest(expected)` matches only `RefreshEvent::Rest(actual) == expected` (`:210`).
- Where pools live: combatants have `action_pool: ResourcePool` and `extra_pools: Vec<ResourcePool>` (`crates/crpg-sim/src/combat/mod.rs:68-71`, accessors `:127-134`); creature records have `pools: Vec<ResourcePool>` (`crates/crpg-sim/src/creature.rs:57`, accessor `:105-107`), in ruleset template order, primary first (`creature.rs:105`, `entry.rs:45-46`, `start.rs:321-328`). Pools are created full at creature registration (`creature.rs:208-221`) and at encounter start (`start.rs:321-328` template conversion; `start.rs:964-981` pooled objects for spawned participants; `convert_refresh` used at `creature.rs:217`, `start.rs:326`). Entry from a record keeps balances with no refresh (`entry.rs:24-71`, doc `24-26`, `action_pool`/`extra_pools` `:45-46`, `:62-63`); exit copies them back into the record (`entry.rs:107-109`).
- How pools are spent today: combat costs in `spend_costs` (`crates/crpg-sim/src/combat/resolve.rs:315-337`); movement cost via `spend_pool` (`combat/view.rs:56-68`, used `movement.rs:907`); affordability reads `pool_balance` (`view.rs:42-53`, used `plan.rs:404,429`, `movement.rs:879`). Validation itself is read-only (`plan.rs:391-438`).
- How pools are refreshed today: only combatant pools are refreshed, at TB round start (`rounds.rs:72-124`, calls at `:80,82`), TB turn head (`rounds.rs:109,111`), start's initial head (`start.rs:1037-1039`), TB advance turn start (`rounds.rs:217,219`), RT round start (`rounds.rs:320-336`, calls at `:332,334`), and `OnTick` delivery in clock advance (`rounds.rs:296-313`, call `:309`). `grep "\.refresh("` finds no call on `CreatureState.pools`; `creature.rs:5-8` states nothing happens to a creature outside an encounter, and `docs/architecture/crpg-sim.md` (Persistent creature records, “Time”) says the tick leaves the store alone.
- Existing rest code: none. `RefreshEvent::Rest` is constructed/delivered nowhere outside `crates/crpg-rules/src/resource.rs` and its test `crates/crpg-rules/tests/resources.rs` (lines `85-94`, `196-202`, `261`); `crpg-data/src/runnable.rs:203-209` marks `/pools/*/refresh/type = "on_rest"` as `not_executed` with status “no rest refreshes this pool yet” (owner `F0b`). The only `"rest"` operation mentions in `crpg-cli` / `crpg-testkit` are rejected unknown replay ops in tests (`crates/crpg-cli/src/combat_apply.rs:806`, `crates/crpg-testkit/tests/srd_replay.rs:1180`), not a sim operation. `ENGINE_NAMESPACES` already contains `"rest"` (`crates/crpg-data/src/ir.rs:312-315`) and `rest.take` is already an accepted operation id in data tests (`crates/crpg-data/tests/runnable.rs:329,337`; `runnable_contract.rs:236,241`).
- `RestId` existence: two distinct types, `crpg_rules::RestId(pub Ulid)` (`crates/crpg-rules/src/resource.rs:31`) and `crpg_data::RestId(pub Ulid)` (`crates/crpg-data/src/combat.rs:208`); `crpg-sim` imports the rules one as `RulesRestId` in `combat/convert.rs:11`.

## 6. Registries to copy

### `ActionBindings::new` — fault handling verbatim

`crates/crpg-script/src/bindings.rs:323-380` (table fields `declarations: ActionSignatureStore`, `handlers: BTreeMap<String, ActionHandler>` at `:157-160`; `ActionBindings::new` signature `:323-327`):

```rust
    pub fn new(
        declarations: ActionSignatureStore,
        identity: ActionBundleIdentity,
        bindings: Vec<ActionBinding>,
    ) -> Result<Self, BindingError> {
        if identity != *declarations.identity() {
            return Err(BindingError::BundleMismatch);
        }
        if bindings.len() > MAX_ACTION_SIGNATURES {
            return Err(BindingError::TooManyBindings);
        }
        let mut order: Vec<&ActionBinding> = bindings.iter().collect();
        order.sort_by(|left, right| left.signature.action_id.cmp(&right.signature.action_id));
        for pair in order.windows(2) {
            if pair[0].signature.action_id == pair[1].signature.action_id {
                return Err(BindingError::DuplicateBinding {
                    action_id: pair[0].signature.action_id.clone(),
                });
            }
        }
        for binding in &order {
            if declarations.get(&binding.signature.action_id).is_none() {
                return Err(BindingError::UnknownBinding {
                    action_id: binding.signature.action_id.clone(),
                });
            }
        }
        // Bindings are now unique and all declared, so `order` and the
        // store's lexical iteration align exactly when nothing is missing.
        let mut bound = order.iter().peekable();
        for (action_id, _) in declarations.iter() {
            match bound.peek() {
                Some(binding) if binding.signature.action_id == action_id => {
                    bound.next();
                }
                _ => {
                    return Err(BindingError::MissingBinding {
                        action_id: action_id.to_owned(),
                    });
                }
            }
        }
        for (binding, (action_id, declared)) in order.iter().zip(declarations.iter()) {
            if binding.signature != *declared {
                return Err(BindingError::SignatureMismatch {
                    action_id: action_id.to_owned(),
                });
            }
        }
        let handlers: BTreeMap<String, ActionHandler> = bindings
            .into_iter()
            .map(|binding| (binding.signature.action_id, binding.handler))
            .collect();
        Ok(Self {
            declarations,
            handlers,
        })
    }
```

Fault order and variants: doc `bindings.rs:307-322`; `BindingError` enum `:202-252` (`BundleMismatch`, `TooManyBindings`, `DuplicateBinding`, `UnknownBinding`, `MissingBinding`, `SignatureMismatch`, then dispatch variants `Call`, `Actor`, `Handler`, `ProposalLimit`, `ForeignActor`, `Apply`); `Display` `:254-274`; `HandlerError` `:176-184`. `MAX_ACTION_SIGNATURES` is imported from `crpg-data` (`bindings.rs:35`; value 1024 at `action_signatures.rs:35`). This table checks duplicate/unknown/missing/signature mismatch, not engine namespaces and not “handler without signature” as a separate error (binding carries its signature, `bindings.rs:137-142`).

### `ActionSignatureStore` and `validate_call`

- Struct, fields private (`identity: ActionBundleIdentity`, `signatures: BTreeMap<String, ActionSignature>`), no mutator/unrestricted `Deserialize` (`crates/crpg-data/src/action_signatures.rs:61-70`). `ActionBundleIdentity { bundle: Ulid, revision: Digest }` (`:52-59`). Limits (`:33-49`): `ACTION_BUNDLE_VERSION = 1`, `MAX_ACTION_SIGNATURES = 1024`, `MAX_ACTION_PARAMETERS = 32`, `MAX_ACTION_ID_BYTES = 128`, `MAX_ACTION_CALL_BYTES = 65_536`, `MAX_ACTION_BUNDLE_BYTES = 33_554_432`, `MAX_ACTION_VALUE_DEPTH = 32`, `MAX_ACTION_VALUE_NODES = 4096`, `MAX_ACTION_VALUE_STRING_BYTES = 4096`.
- Signature verbatim (`action_signatures.rs:553`):

```rust
    pub fn new(bundle: Ulid, signatures: Vec<ActionSignature>) -> Result<Self, SignatureError> {
```

- Signature verbatim (`action_signatures.rs:605-609`):

```rust
    pub fn validate_call(
        &self,
        identity: &ActionBundleIdentity,
        call: &ActionCall,
    ) -> Result<&ActionSignature, SignatureError> {
```

  Checks in order documented `:594-604`: identity match (`:610-612`), identifier length 1..=128 for action id and args (`valid_identifier` `:201-203`, checks `:613-626`), <=32 args (`:627-633`), `check_value_budgets` depth/nodes/string (`:465-539`, called `:634`), canonical call bytes <=65,536 counted not retained (`:635-642`), unknown action (`:643-648`), extra args lexical (`:649-657`), declared params declaration order missing/type mismatch (`:659-683`), exact categories from `category(value)` (`:205-217`, no coercion). `valid_identifier` does NOT enforce A1.1's `<namespace>.<name>` grammar; it only checks non-empty and `<= MAX_ACTION_ID_BYTES` (`:201-203`).
- Related signatures: `identity(&self) -> &ActionBundleIdentity` `:567`, `get(&self, action_id: &str) -> Option<&ActionSignature>` `:583`, `iter(&self) -> impl Iterator<Item = (&str, &ActionSignature)> + '_` `:588`, `read_call(&self, identity: &ActionBundleIdentity, bytes: &[u8]) -> Result<ActionCall, SignatureError>` `:692-712`, `write_call(&self, identity: &ActionBundleIdentity, call: &ActionCall) -> Result<Vec<u8>, SignatureError>` `:716-725` (calls `validate_call` then `capped_bytes(call, MAX_ACTION_CALL_BYTES)`; canonical encoder used by `capped_bytes`/`capped_canonical` at `:263-282`).
- `ActionCall { action_id: String, args: BTreeMap<String, DataValue> }` (`crates/crpg-data/src/ir.rs:228-236`); `ActionSignature { action_id, parameters: Vec<ActionParameter> }` (`ir.rs:239-246`); `ActionParameter { name, value_type, required }` (`ir.rs:249-258`); `DataValue` variants (`crates/crpg-data/src/types.rs:155-186`); `OperationSignature`/`OperationTarget` for packages (`crates/crpg-data/src/actions.rs:42-68`).

### `ENGINE_NAMESPACES`, `is_operation_id`, `id_namespace`

- `crates/crpg-data/src/ir.rs:311-315`:

```rust
/// The engine's operation namespaces (ADR-0039 A1.2), sorted ascending.
pub const ENGINE_NAMESPACES: &[&str] = &[
    "area", "check", "combat", "create", "dialogue", "item", "level", "party", "quest", "rest",
    "var",
];
```

- `MAX_ID_PART_BYTES = 32` (`ir.rs:317-318`); `MAX_OPERATION_ID_BYTES = 64` (`:320-321`).
- `id_namespace` — `ir.rs:358-361`:

```rust
pub fn id_namespace(id: &str) -> Option<&str> {
    id.split_once('.').map(|(namespace, _)| namespace)
}
```

- `is_engine_namespace` — `ir.rs:363-366` (`ENGINE_NAMESPACES.contains(&namespace)`).
- `is_id_part` — `ir.rs:368-379` (1..=32 bytes, first ASCII lowercase, then lowercase/digit/`_`).
- `is_operation_id` — `ir.rs:381-390`:

```rust
pub fn is_operation_id(id: &str) -> bool {
    if id.len() > MAX_OPERATION_ID_BYTES {
        return false;
    }
    let Some((namespace, name)) = id.split_once('.') else {
        return false;
    };
    !name.contains('.') && is_id_part(namespace) && is_id_part(name)
}
```

  These reject a space, no dot, an uppercase letter and a 65-byte id before any registry lookup (AT18). Data's package document uses the same checks (`crates/crpg-data/src/actions.rs:146-151`). `crpg_data` re-exports all modules at crate root (`crates/crpg-data/src/lib.rs:28-44`).

### What `crpg-sim` already depends on

- `crates/crpg-sim/Cargo.toml:7-15`: dependencies are `blake3`, `crpg-core`, `crpg-data`, `crpg-rules`, `indexmap`, `serde`, `serde_json`; dev-dependency `proptest` (`:17-19`). `crpg-data` is already a normal dependency (`Cargo.toml:10`) and is used in `combat/convert.rs:6`, `combat/definition.rs:8`, `combat/rules_view.rs:6`, `combat/start.rs:6`, `combat/tests.rs:84,164,607` and test support.
- `tools/lint/deps.py:46-54` `ALLOWED`: `crpg-sim` -> `{crpg-core, crpg-data, crpg-rules}` (`:50`); `crpg-script` -> `{crpg-core, crpg-data, crpg-rules, crpg-sim}` (`:52`). `crpg-sim` has no dependency edge to `crpg-script`, so `ActionBindings`, `ActionSignatureStore` usage in `crpg-script`, `PageVocabulary` and `crpg_script::Limits` are not importable from `crpg-sim`; the `crpg-data` types (`ActionSignatureStore`, `ActionCall`, `ActionBundleIdentity`, `DataValue`, `ENGINE_NAMESPACES`, `is_operation_id`, `id_namespace`, `is_id_part`, `is_engine_namespace`, `write_call`) are importable.

## 7. Budgets and determinism

### Existing step / unit budgets

- `crpg-script`:
  - `MAX_NODE_DISPATCHES: u32 = 1024` (`crates/crpg-script/src/interpreter.rs:28-29`); `MAX_EXECUTION_UNITS: u32 = 100_000` (`:30-31`); `MAX_SLICES_PER_ADVANCE: u32 = 256` (`:32-33`).
  - `Limits { dispatches, units, slices }` (`:35-44`); `Limits::DEFAULT` (`:46-52`); `Limits::lowered` accepts only 0 < v <= default, else `None` (`:54-71`); accessors `dispatches(self) -> u32` `:74-76`, `units(self) -> u32` `:79-81`, `slices(self) -> u32` `:84-86`.
  - `Fault::Budget { node, limit }` (`:455-462`); `BudgetLimit { NodeDispatches, ExecutionUnits }` (`:493-500`).
  - Enforcement in `execute`: dispatch increment and check (`:986-997`), unit increment and check (`:998-1009`), per-effect unit increment and check (`:1064-1076`). A faulted slice drops the staged clone (`:887-889`, `:958-966`). D17's unit limit is therefore the constant `MAX_EXECUTION_UNITS = 100_000` in `crpg-script`; there is no copy of it in `crpg-sim` or `crpg-data`.
- `crpg-sim`: no per-action/step unit budget on `perform_action` (`resolve.rs:41-46`), `perform_action_tracked` (`resolve.rs:55-58`) or `validate_action` (`plan.rs:252`). Existing sim bounds: `MAX_LEGAL_ACTIONS = 4096` output cap on `legal_actions` (`definition.rs:25`; `plan.rs:524-530`); preview cost budget `MAX_PREVIEW_COST: u64 = 16_777_216` (re-exported `preview/mod.rs:35`; defined `crates/crpg-data/src/combat.rs:501`), effective limit `min(rules.max_cost, MAX_PREVIEW_COST)` (`preview/mod.rs:339`), charged by `check_limit` in part order before any work (`preview/mod.rs:203-261`, `:340`), refusal `PreviewError::TooLarge { part, cost, limit }` (`:121-133`); history caps (`MAX_HISTORY_EVENTS/BYTES`, section 3) are retention bounds, not execution budgets; `MAX_COMBATANTS = 1024` and `MAX_COMBAT_STATS = 1024` (`definition.rs:20-23`).
- `crpg-ai`: no budget in the crate (`crates/crpg-ai/src/mvp.rs:40-45` takes no budget; only pure decision). The host drives it under `AiBudget { decisions_per_turn: u32, actors_per_drive: u32 }` (`crates/crpg-server/src/host/ai.rs:19-24`), `MVP_AI_BUDGET` 16 decisions / 8 creatures (`:27-31`), turn cap check at `:199-207`, per-call actor cap at `:236-240`.

### RNG streams and staged state

- Streams are a `BTreeMap<String, Pcg32>` on `DeterministicRng { seed: u64, streams }` (`crates/crpg-core/src/rng.rs:112-120`); `stream(name)` lazily inserts `derive_stream(seed, name)` (`:163-172`); streams are pure functions of `(seed, name)` (`:185-193`); `has_stream` `:175`, `stream_names` `:180`, `from_seed` `:151`; deserialization requires `inc == derive_stream(seed, name).inc` (`:129-147`). `World.rng` is at `world.rs:76`, accessor `rng_mut` at `world.rs:1227`. `World::script_only_change` compares `rng` exactly (`world.rs:1455`).
- Combat draws on `COMBAT_ROLL_STREAM = "combat.roll"` (`crates/crpg-sim/src/combat/definition.rs:26-27`) at: start initiative participants `start.rs:904-907`, start initiative members `start.rs:934-937`, join entry key `entry.rs:224-228`, main attack `ResolutionRequest.roll.stream` `resolve.rs:191-203` via `resolve` (`resolution.rs:614-621` and `:654-657`), damage dice `resolve.rs:297-312` (`dice.evaluate(rng, COMBAT_ROLL_STREAM)` at `:307-309`).
- `check.roll`: `CHECK_ROLL_STREAM = "check.roll"` (`crates/crpg-sim/src/combat/rules_view.rs:175-176`); `roll_check(world: &mut World, ruleset, entity, check)` (`rules_view.rs:220-268`) builds `RecordCheck` (`:178-194`), `record_view` on a scratch interner (`:226`), request with `stream: CHECK_ROLL_STREAM.to_owned()` (`:235-242`), and calls `resolve(&request, &context, world.rng_mut())` (`:266-268`). It mutates `World.rng` directly (creates/advances only the `check.roll` stream) and nothing else; tests `rules_view.rs:389 a_check_draws_only_check_roll`, `rules_view_contract.rs:349`.
- A staged clone copies the whole `DeterministicRng` because `World` derives `Clone` (`world.rs:70`, `rng.rs:116`); draws made on the clone live only in the clone until `commit` assigns `self.world = world` (`history.rs:1273`). Refusal drops the clone (e.g. `history.rs:1063`, `1214-1277`), so draws on either stream are discarded. Both `state_hash` and `history_hash` serialize the full `World` including `rng.streams` (`hash.rs:37-49`; `history.rs:1297-1309`), so merely creating a stream entry moves both hashes.

## 8. Goldens and tests that must stay identical (AT1)

### Golden files

`crates/crpg-sim/tests/goldens/` (all lines are `<step> <64-hex>`; 18 = history_v1, 31 = history_v2, 11 = history_v3, 16 = movement_v1, 10 = surface_v1):

| golden file | written by | read by (test / path line) | hashes |
|---|---|---|---:|
| `history_v1.x86_64-pc-windows-msvc.txt`, `history_v1.x86_64-unknown-linux-gnu.txt` | `examples/generate_history_golden.rs` via `tests/support/history_schedule.rs:260` (prints stdout; baseline files are checked in from independent native runs) | `history_golden` (`tests/history_golden.rs:184`, path `:190`) | `history_hash` |
| `history_v2.x86_64-pc-windows-msvc.txt`, `history_v2.x86_64-unknown-linux-gnu.txt` | `examples/generate_history_v2_golden.rs` via `tests/support/history_v2_schedule.rs:282` | `history_v2_golden` (`tests/history_v2_golden.rs:186`, path `:192`) | `history_hash` |
| `history_v3.x86_64-pc-windows-msvc.txt`, `history_v3.x86_64-unknown-linux-gnu.txt` | `examples/generate_history_v3_golden.rs` via `tests/support/history_v3_schedule.rs:82` | `history_v3_golden` (`tests/history_v3_golden.rs:170`, path `:176`) | `history_hash` |
| `movement_v1.x86_64-pc-windows-msvc.txt`, `movement_v1.x86_64-unknown-linux-gnu.txt` | `examples/generate_movement_golden.rs` via `tests/support/movement_schedule.rs:197` | `movement_golden` (`tests/movement_golden.rs:164`, path `:170`) | `state_hash` |
| `surface_v1.x86_64-pc-windows-msvc.txt`, `surface_v1.x86_64-unknown-linux-gnu.txt` | `examples/generate_surface_golden.rs` via `tests/support/surface_schedule.rs:342` | `surface_golden` (`tests/surface_golden.rs:76`, path `:81`) | `state_hash` |

`crates/crpg-testkit/goldens/` (2 header lines + hash lines; `write_golden` is `crates/crpg-testkit/src/harness.rs:199-217`, `verify_golden` `:227`; no committed generator binary/example exists in `crpg-testkit`, checked-in files are independent native runs):

| golden file | read by (test / path helper) | hashes |
|---|---|---:|
| `combat_basic_rust-1.98.0_x86_64-pc-windows-msvc_test-default.golden`, `..._x86_64-unknown-linux-gnu_...golden` | `crates/crpg-testkit/tests/combat_replay.rs:1015 native_target_golden_replay` via `tests/support/combat.rs:62-79`; CLI tests `crates/crpg-cli/tests/combat_replay.rs:302 combat_matches_native_golden_with_explicit_paths` (`:99`, `:110`), `crates/crpg-cli/tests/srd_replay.rs` same-command run (`:144`, `:155`), `crates/crpg-cli/tests/demo.rs:860,869` | 11 `state_hash` (13 file lines) |
| `replay_basic_rust-1.98.0_x86_64-pc-windows-msvc_test-default.golden`, `..._x86_64-unknown-linux-gnu_...golden` | `crates/crpg-testkit/tests/replay_golden.rs:28 native_target_golden_replay` via `tests/support/mod.rs:33-50`; CLI tests `crates/crpg-cli/tests/replay.rs:141,162` (`:54`, `:69`), `crates/crpg-cli/tests/combat_replay.rs:476 legacy_reference_still_passes_without_campaign` (`:142`, `:153`) | 8 `state_hash` (10 file lines) |
| `srd_lite_rust-1.98.0_x86_64-pc-windows-msvc_test-default.golden`, `..._x86_64-unknown-linux-gnu_...golden` | `crates/crpg-testkit/tests/srd_replay.rs:1123 native_target_golden_replay` via `tests/support/srd.rs:65-82`; CLI tests `crates/crpg-cli/tests/srd_replay.rs` (`:101`, `:112`) | 14 `state_hash` (16 file lines) |

All testkit paths are `CARGO_MANIFEST_DIR/goldens/...` (`support/combat.rs:62-79`, `support/mod.rs:33-50`, `support/srd.rs:65-82`) or CLI sibling paths (`crates/crpg-cli/tests/combat_replay.rs:89-170`, `replay.rs:42-90`, `srd_replay.rs:91-175`). `play_and_verify` is `crates/crpg-testkit/src/replay.rs:442-462`; `play_replay` `:371`; `run_hash_sequence` `harness.rs:186`. Target gates are compile-time cfg on Windows/MSVC and Linux/GNU under `debug_assertions` only (e.g. `history_golden.rs:30-55`; `combat_replay.rs:1000-1023`).

### Sim test files that exercise combat end to end

Nonzero `start_encounter` / `perform_action` occurrences in `crates/crpg-sim/tests/*.rs` (count from grep):

`rt_tick.rs` 54, `combat.rs` 53, `rt_contract.rs` 48, `combat_multi.rs` 46, `history.rs` 25, `history_v2.rs` 22, `legal_actions.rs` 22, `ability_range_contract.rs` 20, `combat_costs.rs` 20, `creature_join.rs` 20, `rt_orders.rs` 20, `sides.rs` 19, `combat_persistence.rs` 18, `surface_stats_contract.rs` 18, `rt_mode.rs` 16, `movement_turn.rs` 14, `history_v2_contract.rs` 13, `ability_range.rs` 12, `rt_persistence.rs` 10, `rt_switch.rs` 10, `history_join_contract.rs` 9, `interest_facts.rs` 9, `combat_self_kill.rs` 8, `creature_exit.rs` 8, `creature_lifecycle.rs` 8, `history_join.rs` 8, `movement_tick.rs` 8, `movement_tick_contract.rs` 8, `movement_turn_contract.rs` 8, `source_walk.rs` 8, `engage.rs` 7, `entry_contract.rs` 7, `movement_core_contract.rs` 6, `preview.rs` 5, `surface_resolution.rs` 5, `creature_entry.rs` 4, `movement_core.rs` 4, `creature_state.rs` 2, `surface_draws.rs` 2, `surface_draws_contract.rs` 2, `history_end_encounter.rs` 3, `surface_stats.rs` 3, `creature_contract.rs` 1, `script_batch.rs` 1, `script_batch_contract.rs` 1. Golden-driver suites: `surface_golden.rs` (`tests/support/surface_schedule.rs:421,446`), `history_golden.rs` (schedule `tests/support/history_schedule.rs:315-373`), `history_v2_golden.rs` (schedule `history_v2_schedule.rs:339-414`), `history_v3_golden.rs` (schedule `history_v3_schedule.rs:137`), `movement_golden.rs` (`tests/support/movement_schedule.rs`).

## 9. `history.rs` structure

Not split today: `crates/crpg-sim/src/history.rs` is a single 2490-line file with child `history/tests.rs` (`history.rs:2489-2490`; `history/tests.rs` is 1099 lines). Top-level sections in file order (start-end from item boundaries):

| lines | contents |
|---|---|
| 1-36 | module doc: `HistoryWorld` staging/authority contract, bounds, honest parsing |
| 38-61 | imports (`std`, `serde`, `crpg_core`, `crpg_rules`, `crate::combat`, `continuation`, `creature`, `event`, `movement`, `transform`, `world`) |
| 63-76 | journal/version constants (`MAX_HISTORY_EVENTS` `:64`, `MAX_HISTORY_BYTES` `:66`, `MAX_HISTORY_PAGE` `:68`, `MAX_HISTORY_STRING_BYTES` `:70`, `HISTORY_VERSION` `:72`, V1 `:74`, V2 `:76`) |
| 78-192 | `HistoryEvent` enum (`:90-173`) and `impl HistoryEvent { is_v2, is_v3 }` (`:175-192`) |
| 194-276 | `HistoryEnvelope` (`:200-207`), custom `Deserialize` (`:209-217`), `EnvelopeVisitor` (`:220-276`) |
| 277-358 | `HistoryError` (`:277-317`), `Display` (`:318-336`), `Error` (`:337-358`) |
| 350-457 | `Journal` struct (`:359-364`), `impl Journal` (`:366-430`), `Debug` (`:431-437`), `Serialize` (`:438-447`); doc starts `:350` |
| 449-470 | `HistoryWorld` struct (`:458-469`) and docs |
| 471-1279 | `impl HistoryWorld` (810 lines), in this order: `new` `:474`, `new_in_area` `:486`, `attach_transform` `:497`, `attach_mover` `:506`, `bind_nav` `:515`, `place` `:528`, `set_route` `:541`, `clear_route` `:556`, `perform_move` `:569`, `version` `:593`, `world` `:628`, `spawn` `:636`, `spawn_continuation` `:653`, `set_continuation` `:669`, `open_dialogue` `:684`, `set_dialogue_node` `:698`, `close_dialogue` `:713`, `set_quest_state` `:723`, `remove_quest` `:735`, `run_script` `:748`, `commit_script` `:793`, `register_creature` `:801`, `spawn_with_creature` `:820`, `despawn` `:848`, `tick` `:873`, `tick_with_movement` `:881`, `start_encounter` `:929`, `start_encounter_in_mode` `:936`, `start_encounter_with_members` `:969`, `join_encounter` `:1001`, `leave_encounter` `:1027`, `perform_action` `:1056`, `end_encounter` `:1083`, `request_mode` `:1105`, `acknowledged` `:1118`, `last_sequence` `:1123`, `pending_len` `:1129`, `pending_bytes` `:1137`, `read_after` `:1149`, `acknowledge` `:1189`, `commit` `:1214` |
| 1280-1296 | `Default for HistoryWorld` (`new(0)`) |
| 1297-1311 | `history_hash` |
| 1312-1405 | event translators/helpers: `translate_legacy` `:1312`, `resolved_event` `:1321`, `push_lead` `:1333`, `push_transition` `:1350`, `outcome_text` `:1370`, `is_valid_outcome` `:1383` |
| 1407-1439 | test-only `ENCODINGS` thread_local (`:1414-1418`) and `envelope_len` (`:1427-1433`) |
| 1440-2099 | hand-written payload field decoders: `EntityRef` `:1440`, `EntityRefVisitor` `:1457`, `ActionResolvedFields` `:1497`, `BoundedOutcome` `:1512`, `ActionResolvedVisitor` `:1535`, `deserialize_bounded_outcome` `:1623`, `TurnStartedFields` `:1675`, `TurnStartedVisitor` `:1693`, `EncounterEndedFields` `:1738`, `EncounterEndedVisitor` `:1756`, `RoundStartedFields` `:1804`, `RoundStartedVisitor` `:1820`, `ModeChangedFields` `:1857`, `ModeChangedVisitor` `:1875`, `OrderEndedFields` `:1921`, `OrderEndedVisitor` `:1937`, `MovePoints` `:1971`, `MovePointsVisitor` `:1985`, `MovedFields` `:2023`, `MovedVisitor` `:2041` |
| 2081-2226 | `impl Deserialize for HistoryEvent` (`:2081-2097`) and `PayloadVisitor` (`:2100-2226`) |
| 2228-2374 | `impl Deserialize for HistoryWorld` (`:2228-2244`) and `WrapperVisitor` (`:2247-2374`) |
| 2376-2418 | `validate_journal` (sequences, monotone ticks) |
| 2420-2489 | bounded loader: `PendingSeed` `:2421`, `PendingSeqVisitor` `:2435`, `CappedSeed` `:2469` |
| 2490 | `mod tests;` |

Split-related guards: `crates/crpg-sim/tests/source_walk.rs:118-140 the_real_tree_keeps_the_guards_honest` walks `src/history` with the shared helper `tests/support/source_walk.rs:32-55` (accepts `history.rs` or `history/mod.rs`; `history/tests.rs` walked when `TestFiles::Include`); `crates/crpg-sim/src/history/tests.rs:1049-1083 every_envelope_encoding_site_is_accounted_for` walks `src/history` with `TestFiles::Exclude`, asserts the source contains `history.rs` or `history/mod.rs`, and asserts exactly three `serde_json::to_` sites sit in `envelope_len`, `history_hash` and `visit_seq` (plus the bare `thread_local!` counter). R5's already-written S2 split proposal is `docs/reviews/architecture-2026-12/R5-code-structure.md:275-291`; it is not applied on this base (files above).

## 10. Risks

- Adding `HistoryEvent::Operation` must update the tag match in `PayloadVisitor` (`history.rs:2132-2220`), classify it in `is_v2`/`is_v3` (`:175-192`), the lazy-upgrade condition in `commit` (`:1261-1272`), and the wrapper loader's version checks (`:2319-2351`); a wrong classification can accept a stale wrapper or move the version of existing saves.
- Existing tests pin `HISTORY_VERSION == 3` and `is_v3 == Moved` (`history_v2_contract.rs:468`, `history_v2.rs:623`, `history_v3_golden.rs:112`, `movement_turn.rs:966,1138`, `movement_turn_contract.rs:647`); a new variant that raises the written version changes those pins.
- Combat built-ins must journal exactly today's event sequence (`ActionResolved` -> drained `Died` -> `ModeChanged`/`RoundStarted`/`TurnStarted|EncounterEnded`, `history.rs:1067-1074`, `1350-1369`); any extra `Operation` envelope changes `history_hash` (`history.rs:1297-1309`) and breaks `history_v1/v2/v3` goldens (`history_golden.rs:190`, `history_v2_golden.rs:192`, `history_v3_golden.rs:176`).
- Server capture constants assume 3 TB / 4 RT new envelopes per command and cap records at 16 KiB (`crates/crpg-server/src/capture.rs:41,44-51`); an extra event on a combat command would exceed `MAX_NEW_EVENTS_PER_COMMAND`/`MAX_NEW_EVENTS_PER_COMMAND_RT` or the record bound.
- `HistoryEvent` is public with no `#[non_exhaustive]` (`history.rs:88-90`; `lib.rs:56`); all current external matches on it use wildcards (`checkpoint.rs:436-445`, `host/records.rs:72-81`, `host/pages.rs:56-61`, `host.rs:3661-3670`, `:3799-3808`, `:3842-3866`, `:5804-5812`), so a new variant compiles now but any exhaustive external match later breaks.
- `commit` enforces `MAX_HISTORY_STRING_BYTES = 256` only on `ActionResolved.outcome` (`history.rs:1220-1230`), while canonical call bytes may be up to `MAX_ACTION_CALL_BYTES = 65_536` (`action_signatures.rs:41`) and call values up to 4096 bytes per string / 4096 nodes / depth 32 (`:45-49`); a stored canonical payload must carry and enforce its own bound or it falls back to the 1 MiB journal cap (`history.rs:66,1253-1257`).
- `Operation` arguments as `BTreeMap<String, DataValue>` (`ir.rs:231-236`; `types.rs:185`) are an open tree unless reduced to the bounded canonical call bytes from `ActionSignatureStore::write_call` (`action_signatures.rs:716-725`); A1.6 requires the bounded canonical form (`docs/adr/0039-crpg-range-and-scope.md:684-691`).
- `ActionSignatureStore::validate_call` accepts any non-empty identifier up to 128 bytes (`action_signatures.rs:201-203,613-626`), so A1.1's id grammar must be checked with `crpg_data::is_operation_id` (`ir.rs:382-390`) before calling lookup/validate; otherwise AT18's ids are not refused before lookup.
- `validate_call` also requires an `ActionBundleIdentity` matching the store (`action_signatures.rs:610-612`); the sim has no bundle identity of its own and `ActionSignatureStore` has no constructor without a `bundle: Ulid` (`action_signatures.rs:553-559`).
- The registry cannot reuse `crpg_script::ActionBindings` or `PageVocabulary` because `crpg-sim` has no `crpg-script` dependency (`Cargo.toml:7-15`; `tools/lint/deps.py:50`); only the `crpg-data` store/signature/grammar types are available.
- `ActionBindings::new` has faults for bundle mismatch, too many, duplicate, unknown, missing, signature mismatch (`bindings.rs:323-380`); it has no engine-namespace fault and no separate handler-without-signature/signature-without-handler error (`ActionBinding` always pairs signature + handler, `bindings.rs:137-142`); A1.2's four typed faults (`docs/adr/0039-crpg-range-and-scope.md:591-605`) need new error variants and checks against `ENGINE_NAMESPACES` (`ir.rs:312-315`).
- Every `HistoryWorld` operation clones the entire `World` (`history.rs:1060`; `world.rs:71-125` includes the whole `CombatDefinition` inside `CombatState.definition`, `definition.rs:831-854`); a generic Operation layer that clones again (as `bindings.rs:441` and `interpreter.rs:870,933` do) doubles clone cost, and `transfer_history_entity` clones two full wrappers (`area.rs:236-237`).
- `World` has no hash exclusions (`hash.rs:10-16`), so any registry/operation state added as a `World` field (even skipped when empty) changes `WorldRepr`/`state_hash` and risks moving existing `state_hash` goldens and loads (`world.rs:133-165`; `hash.rs:37-49`).
- Staged RNG copies the whole `DeterministicRng` (`rng.rs:116-120`); `roll_check` takes `&mut World` and mutates the live RNG directly (`rules_view.rs:220-268`), so an operation handler must not call it on the authority outside a staged world, and creating any new stream name moves both `state_hash` and `history_hash` (`hash.rs:37-49`; `history.rs:1297-1309`).
- `CombatAction` has exactly three variants (`definition.rs:923-943`) and non-wildcard matches in `plan.rs:282` and `resolve.rs:60` (plus script/server/CLI/tests, section 2); adding a variant breaks those and AT2a expects a no-wildcard `CombatAction` match with three arms. `crpg-ai` stays on `CombatAction` and only reads world (`crates/crpg-ai/src/lib.rs:6-10`, `mvp.rs:20,40-47`).
- `perform_action_tracked` relies on `validate_action` front-loading every check (`resolve.rs:59`, `plan.rs:227-242`) and then uses `expect` on prevalidated state (`resolve.rs:64-65,89,178-179,218-219,241-242,246`); routing through a generic operation stage must keep the exact validation order (`plan.rs:230-249,270-447`) and keep `legal_actions` on the same `admit` path (`plan.rs:496-546`) or rejection precedence/panics change.
- AT7 (combatants without transforms): the combat action path never reads `Transform` (only movers in `range_stage`, `plan.rs:452-471`; grep hits only a doc comment at `entry.rs:280`), so an adapter must not introduce a transform precondition to satisfy the operation context.
- `rest.take` has no existing implementation: `RefreshEvent::Rest` is never delivered outside rules tests (`crates/crpg-rules/src/resource.rs:69`; `runnable.rs:203-209` marks `on_rest` not executed), record pools are private `Vec<ResourcePool>` (`creature.rs:57`, accessor only `:105-107`, mutator `creatures_mut` is `pub(crate)` `world.rs:1252`), and entrance explicitly does not refresh (`entry.rs:24-26`); mutation of a record's pool must be added inside `crpg-sim` or live outside its public API (`world.rs:1247-1254`).
- `HistoryEvent`'s `ActionResolved` decoder checks outcome length/vocabulary during field decoding (`history.rs:1512-1674`) and `commit` re-checks it (`:1220-1230`); a new variant added without both a decode bound and a commit check relies only on the cumulative 1 MiB journal cap (`history.rs:66`), and loader error precedence (`history.rs:1220-1260`, `history/tests.rs:709`) is pinned.
- `World::script_only_change` (`world.rs:1452-1481`) is the only existing whole-world guard and is hard-coded to the script-state field list; using it as the A1.4 declared-change check would reject every combat/creature/mover/interner change (it compares `combatants`, `combat`, `interners`, `creatures`, `movers`, `rng`, `tick`, `timeline` at `:1453-1464`).
- `World::despawn`/`HistoryWorld::run_script` spawn/despawn bookkeeping checks `spawned == live_staged_only` etc. (`history.rs:766-781`) and `run_script` emits only `Spawned`/`Despawned` (`:757-763`); a new operation path that commits through `run_script` cannot stage combat/creature/op changes without `NotScriptChange`.
- `crpg-script` `ActionBindings::dispatch` stages a clone and applies proposals through `perform_action` (`bindings.rs:441-446`), and `HistoryWorld::run_script` stages the interpreter's own clone (`history.rs:752`, `interpreter.rs:870,933`), so page-called operations cannot call `perform_action` on the live world; the future F0i bridge is constrained by these two staging layers (`docs/adr/0039-crpg-range-and-scope.md:697-718`).

## Agent log

- 2026-12-22 (UTC) · opencode-go/deepseek-v4.1-flash + T182-facts · Recorded the F0b operation-path fact pack at base `bc951c6` so the T182 contract writer has exact file:line facts for the combat command path, history/journal, staging, rest/pools, registries, budgets, goldens, `history.rs` layout and risks.
