# T166 — fact sheet for F-rt-approach (click an enemy, walk into reach, strike)

## Requirements

- Spec §2.4 lists turn-based and real-time-with-pause combat at a 10–20 Hz tick rate (`docs/CRPG_ENGINE_SPEC.md:262`).
- Spec §3 says real-time-with-pause and turn-based are both a `Timeline` advancing every tick in real time or on `EndTurn` in turn-based (`docs/CRPG_ENGINE_SPEC.md:320`).
- Spec §4.3 says a real-time system uses per-ability cooldown pools refreshing on tick (`docs/CRPG_ENGINE_SPEC.md:386`).
- Spec §6.1 Stage 1 is "move to nearest hostile, use the first affordable ability" (`docs/CRPG_ENGINE_SPEC.md:698`).
- Spec §6.2 (1) says AI may only use the same action-legality API as a player (`docs/CRPG_ENGINE_SPEC.md:723`).
- Spec §6.2 (2) says AI is server-side, budgeted, time-sliced (`docs/CRPG_ENGINE_SPEC.md:724`).
- ADR-0029 T8 says `Combatant` carries `order: Option<StandingOrder { ability, target, repeat }>`; in RT `UseAbility` replaces an order and never executes at once, `Stop` clears it, `EndTurn` is `WrongMode`, and `legal_actions` in RT lists options for any live combatant (`docs/adr/0029-kernel-range-and-time-model.md:229`).
- ADR-0029 T15 says AI runs in the host between ticks and submits ordinary commands through `legal_actions`: in TB when an AI-controlled combatant becomes head, in RT when one is due with no order (`docs/adr/0029-kernel-range-and-time-model.md:266`).
- ADR-0029 Amendment 2 S5 says `fight_mode` is a host setting; a `RealTime` host makes no mode request and records that the fight has started (`docs/adr/0029-kernel-range-and-time-model.md:615`).
- ADR-0029 Amendment 2 S6 says in RT the host AI acts for a due AI-controlled combatant with or without a standing order, because an order held out of range under ADR-0036 X3 needs the AI to close in (`docs/adr/0029-kernel-range-and-time-model.md:623`).
- ADR-0036 X1 says an ability may declare `range: Fx16_16`; absent means unlimited (`docs/adr/0036-movement-and-navigation.md:468`).
- ADR-0036 X2 says `validate_action` checks, after target liveness, that the measured distance between actor and target is at most `range`; with no mover on either side the result is `OutOfRange`, and `legal_actions` omits out-of-range targets (`docs/adr/0036-movement-and-navigation.md:471`).
- ADR-0036 X3 says in RT a due order whose target is out of range neither executes nor ends; it stays due (`docs/adr/0036-movement-and-navigation.md:476`).
- ADR-0036 W6 says orders and routes are independent in v1: moving does not clear an RT standing order and an order does not stop a route (`docs/adr/0036-movement-and-navigation.md:269`).
- ADR-0036 W7 says AI moves through the same operations, submitted by the host (`docs/adr/0036-movement-and-navigation.md:272`).
- ADR-0033 says submission is by option index only; GDScript cannot name an ability, target or actor (`docs/adr/0033-godot-bridge.md:304`).
- ADR-0033 lists `CrpgSession.open`, `submit_option`, `declare_move` and `move_to` in its FFI surface (`docs/adr/0033-godot-bridge.md:264`, `docs/adr/0033-godot-bridge.md:267`, `docs/adr/0033-godot-bridge.md:675`).

## Simulation

- Ability definition carries `range: Option<Fx16_16>` (`crates/crpg-sim/src/combat.rs:520`).
- `CombatError::OutOfRange` variant (`crates/crpg-sim/src/combat.rs:1319`).
- `range_stage` checks an ability range after target liveness, requiring movers on both sides and a measured distance within range (`crates/crpg-sim/src/combat.rs:3817`).
- `within_range` compares `route_measure` against the range raw value (`crates/crpg-sim/src/movement.rs:373`).
- `StandingOrder { ability, target, repeat }` (`crates/crpg-sim/src/combat.rs:99`).
- `Combatant.order: Option<StandingOrder>` (`crates/crpg-sim/src/combat.rs:223`); accessor `Combatant::order()` (`crates/crpg-sim/src/combat.rs:298`).
- In RT, `validate_action` stores a `StandingOrder` for `UseAbility` and returns `Ok(None)` (`crates/crpg-sim/src/combat.rs:3689`).
- X3 behaviour: `execution_stage` continues on `CombatError::OutOfRange` without clearing the order; other validation failures clear it and push `OrderEnded` (`crates/crpg-sim/src/combat.rs:4729`).
- `execution_stage` re-keys a surviving actor at `elapsed + recovery_ticks` and clears a one-shot order while keeping a repeating one (`crates/crpg-sim/src/combat.rs:4729`).
- Terminal check after execution uses `live_sides(world) < 2` (`crates/crpg-sim/src/combat.rs:4784`).
- `set_route` rejects absent entities, non-movers, dead combatants, and TB combatants with an active head; RT encounter combatants, survivors of a finished TB encounter and non-participants may route (`crates/crpg-sim/src/movement.rs:772`).
- `clear_route` clears a mover's route and returns its tag (`crates/crpg-sim/src/movement.rs:811`).
- `TurnMovement { measure, pool, step_cost }` and `CombatDefinition.movement: Option<TurnMovement>` (`crates/crpg-sim/src/movement.rs:90`, `crates/crpg-sim/src/combat.rs:574`).
- `validate_move` wraps `validate_action(EndTurn { actor })` as `MoveError::Combat`, then checks mover, route, affordability (`crates/crpg-sim/src/movement.rs:859`).
- `perform_move` spends the movement pool, sets position to the route's last point, clears the route, writes the mirror, keeps the turn and draws no RNG (`crates/crpg-sim/src/movement.rs:893`).
- `route_cost` computes `ceil(measured / step) * step_cost` in `u64` and narrows to `u32` (`crates/crpg-sim/src/movement.rs:845`).
- `HistoryWorld::perform_move` journals `HistoryEvent::Moved { entity, points }` (`crates/crpg-sim/src/history.rs:565`).
- Movement stage 4 emits `MovementFact::Arrived { entity, tag }` or `MovementFact::Cancelled { entity, tag, reason: CancelReason::Dead }` (`crates/crpg-sim/src/movement.rs:148`).
- Stage 4 visits movers in ascending `EntityId` and does not touch pools, orders, timeline, RNG or events (`crates/crpg-sim/src/movement.rs:981`).
- Tick order is encounter clock, wait system, timeline system, movement system (`crates/crpg-sim/src/tick.rs:64`).
- Nothing in `movement.rs` reads or changes `Combatant.order` (`crates/crpg-sim/src/movement.rs:1`).

## AI

- Decision entry point `crpg_ai::decide(world, actor, sides, nav)` is read-only (`crates/crpg-ai/src/mvp.rs:40`).
- `decide` reads `legal_actions(world, actor)` first (M-1) (`crates/crpg-ai/src/mvp.rs:47`).
- The only TB/RT branch reads `combat.mode == EncounterMode::RealTime` (`crates/crpg-ai/src/mvp.rs:51`).
- In TB, fallback/no-intent decisions are `Decision::Act(CombatAction::EndTurn { actor })`; in RT they are `Decision::Halt` or `Decision::Hold` (`crates/crpg-ai/src/mvp.rs:54`).
- `host_route`, `point_along`, `AI_ROUTE_TAG` and `STANDOFF_MARGIN_RAW` are in `route.rs` (`crates/crpg-ai/src/route.rs:77`, `crates/crpg-ai/src/route.rs:108`, `crates/crpg-ai/src/route.rs:16`, `crates/crpg-ai/src/route.rs:19`).
- `STANDOFF_MARGIN_RAW` is `64` raw units (`crates/crpg-ai/src/route.rs:19`).
- `host_route` checks a bound revision, actor presence, mover presence, then mesh path from the mover's position to `nearest_on_mesh(snap(measure, destination))` (`crates/crpg-ai/src/route.rs:77`).
- `decide` M-5 probes `validate_action` for `OutOfRange` to choose an intended ability, then computes a standoff destination with `point_along` (`crates/crpg-ai/src/mvp.rs:1`).
- `decide` never executes or mutates; it takes `&World` (`crates/crpg-ai/src/mvp.rs:40`).
- `crpg-ai` may depend on `crpg-core`, `crpg-rules`, `crpg-sim`, `crpg-nav` (`tools/lint/deps.py:53`).
- Crates whose `ALLOWED` row is `None` (Every) and do not exclude `crpg-ai` may depend on it: `crpg-testkit`, `crpg-server`, `crpg-cli`, `crpg-godot` (`tools/lint/deps.py:68`).
- Actual manifests declare `crpg-ai` in `crates/crpg-godot/Cargo.toml:14`, `crates/crpg-server/Cargo.toml:23` and `crates/crpg-testkit/Cargo.toml:39`.

## Server host

- A player's lane-0 `UseAbility` arrives through `Host::ingest` (`crates/crpg-server/src/host.rs:1758`).
- A player's lane-1 move arrives through `Host::ingest_move` (`crates/crpg-server/src/host.rs:3782`), which resolves `MoveBody::MoveTo` by `plan_route` and `HistoryWorld::set_route` (`crates/crpg-server/src/host.rs:4140`).
- `Host::legal_intents` returns turn-head options for a peer in replica ids (`crates/crpg-server/src/host.rs:1112`).
- `Host::legal_orders` returns RT order options for every controlled live combatant in a live RT fight (`crates/crpg-server/src/host.rs:1160`).
- Both filter through `legal_actions`, so out-of-range targets are omitted (`crates/crpg-server/src/host.rs:1112`, `crates/crpg-server/src/host.rs:1160`).
- `Host::drive_ai` runs `crpg_ai::decide` and maps decisions through `host_action`, `host_move`, `move_to` or `halt` (`crates/crpg-server/src/host/ai.rs:85`, `crates/crpg-server/src/host/ai.rs:266`).
- `Host::ai_due` reports TB head or RT due alive combatants, gated by `fight_is_live` and engagement state (`crates/crpg-server/src/host.rs:4639`).
- `Host::engaged` is host state recording that a real-time fight has started (`crates/crpg-server/src/host.rs:4978`).
- `HostSettings.fight_mode` is `EncounterMode`, default `TurnBased` (`crates/crpg-server/src/host.rs:498`).
- The host routes an actor only through `move_to`, `host_move`, `halt` and lane-1 `ingest_move`; there is no automatic routing of a player-controlled actor (`crates/crpg-server/src/host.rs:4767`, `crates/crpg-server/src/host.rs:4812`, `crates/crpg-server/src/host.rs:3782`).

## Godot client

- `AdventureRt.gd` `_ready` opens with `session.open_v4_walk_rt(...)` (`apps/client/scripts/AdventureRt.gd:15`).
- `AdventureRt.gd` `walk_click` selects a controlled hero on click, otherwise calls `order(id)` for another proxy and `click_ground(point)` for the floor (`apps/client/scripts/AdventureRt.gd:43`).
- `AdventureRt.gd` `order` submits the selected hero's order against a target, showing `NO_ORDER` when none exists (`apps/client/scripts/AdventureRt.gd:68`).
- `AdventureRt.gd` `order_index` chooses the first option whose target and actor match (`apps/client/scripts/AdventureRt.gd:56`).
- `Adventure.gd` `walk_click` selects a controlled hero, calls `engage(id)` for another proxy, or `click_ground(point)` for the floor (`apps/client/scripts/Adventure.gd:84`).
- `Adventure.gd` `fight_click` selects a controlled hero, calls `Pick.attack(id)` for another proxy, or `step_to(point)` for the floor (`apps/client/scripts/Adventure.gd:119`).
- `Pick.attack` submits the first option against a target, showing `NO_OPTION` when the host offers none (`apps/client/scripts/Pick.gd:74`).
- `Walk.click_ground` calls `session.move_to(selected, ...)` (`apps/client/scripts/Walk.gd:86`).
- `Adventure.step_to` calls `session.declare_move(...)` (`apps/client/scripts/Adventure.gd:131`).
- `CrpgView.option_actors`, `option_targets` and `option_labels` are parallel arrays (`crates/crpg-godot/src/core/client.rs:127`, `docs/adr/0033-godot-bridge.md:264`).
- `adventure_rt.gd` asserts an order is offered and that clicking an enemy sends it (`apps/client/tests/adventure_rt.gd:351`, `apps/client/tests/adventure_rt.gd:360`).
- `adventure_rt.gd` asserts a click on a dead goblin shows `NO_ORDER` (`apps/client/tests/adventure_rt.gd:417`).
- `adventure_rt_session.gd` asserts `option_actors` is a method and parallels labels (`apps/client/tests/adventure_rt_session.gd:106`, `apps/client/tests/adventure_rt_session.gd:148`).
- `adventure.gd` asserts at least one strike by click and an "End turn" option (`apps/client/tests/adventure.gd:462`, `apps/client/tests/adventure.gd:368`).
- `adventure_session.gd` asserts `combat_basic` (no `round_ticks`) open returns code 25 `ModeUnsupported` (`apps/client/tests/adventure_session.gd:111`).

## Campaign data

- Strike ability `range` is `98304` raw fixed-point (`campaigns/demo/adventure/abilities/strike.json:1`).
- Strike has `recovery_ticks: 20` and `repeats_in_real_time: true` (`campaigns/demo/adventure/abilities/strike.json:1`).
- Ability schema fields `range: Option<Fx16_16>` (`crates/crpg-data/src/combat.rs:695`), `recovery_ticks: Option<u32>` (`crates/crpg-data/src/combat.rs:685`) and `repeats_in_real_time: Option<bool>` (`crates/crpg-data/src/combat.rs:688`).
- Ruleset `minimal-d6.json` has `round_ticks: 10` and a `movement` block with speed 6554, turn pool, step 65536 and `step_cost: 1` (`campaigns/demo/adventure/rulesets/minimal-d6.json:12`).
- Ruleset schema fields `round_ticks: Option<u32>` (`crates/crpg-data/src/combat.rs:397`) and `movement: Option<Box<MovementWire>>` (`crates/crpg-data/src/combat.rs:412`).
- Encounter `first-blood.json` has one `proximity` engage trigger with distance 262144 (`campaigns/demo/adventure/encounters/first-blood.json:2`).
- Encounter schema field `engage: Option<Vec<EngageTriggerWire>>` (`crates/crpg-data/src/combat.rs:785`).
- Hero spawn placement position is `[196608, 0, 327680]` (`campaigns/demo/adventure/areas/start/placements.json:1`).
- Goblin spawn placement position is `[786432, 0, 393216]` (`campaigns/demo/adventure/areas/start/placements.json:1`).
- Second hero spawn placement position is `[196608, 0, 458752]` (`campaigns/demo/adventure/areas/start/placements.json:1`).
- Creature schema field `faction: Option<Ulid>` (`crates/crpg-data/src/document.rs:125`).

## Open follow-ups

- `tasks/BACKLOG.md:146` — click-to-move in the Godot client: real-time v4 open, `controlled()`, `render_positions()`, `campaigns/demo/walk`, `Walk.tscn`.
- `tasks/T165.md:894` — Out of scope: "F-rt-pause: a pause key in `AdventureRt.tscn` (pause and give orders)."
- `tasks/T165.md:896` — Out of scope: "F-rt-first-strike: an order on an enemy from outside the trigger distance wakes its AI."
- `tasks/T165.md:898` — Out of scope: "F-rt-approach: clicking an enemy out of reach walks the hero there, then strikes."
- `tasks/T165.md:900` — Out of scope: "F-rt-stop: a lane-0 `Stop` body, so the player can cancel an order."
- `tasks/T157.md:1405` — Out of scope: "F-rt-ai: an enemy that fights in real time (its own `NpcDriver` gate)."
- `tasks/T157.md:1407` — Out of scope: "F-leave-fight: the player switching a live fight back to real time."

## Agent log

- 2026-11-29 (UTC) · opencode-go/beam-free + T166 facts · Fact sheet for F-rt-approach gathered from sim, AI, server, Godot client, campaign data and follow-ups.