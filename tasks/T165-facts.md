# T165 — fact sheet for F-rt-ai (an enemy that fights in real time)

## Requirements

- `CRPG_ENGINE_SPEC.md` §2.4/§6.1 states tick rate 10–20 Hz and turn-based plus real-time-with-pause combat (`docs/CRPG_ENGINE_SPEC.md:262`).
- Spec §3 says real-time-with-pause and turn-based are both a `Timeline`, advancing every tick in real time and on `EndTurn` in turn-based (`docs/CRPG_ENGINE_SPEC.md:320`).
- Spec §4.3 says a real-time system uses per-ability cooldown pools refreshing on tick (`docs/CRPG_ENGINE_SPEC.md:386`).
- Spec §6.1 Stage 1 is "move to nearest hostile, use the first affordable ability" (`docs/CRPG_ENGINE_SPEC.md:698`).
- Spec §6.2 (1) says AI may only use the same action-legality API as a player (`docs/CRPG_ENGINE_SPEC.md:723`).
- Spec §6.2 (2) says AI is server-side, budgeted, time-sliced (`docs/CRPG_ENGINE_SPEC.md:724`).
- ADR-0029 T1 says mode is per encounter, no per-world/area/campaign mode, and outside an encounter every entity is in real time (`docs/adr/0029-kernel-range-and-time-model.md:181`).
- ADR-0029 T2 says an encounter whose ruleset declares no `round_ticks` is TB-only and an RT request is rejected `ModeUnsupported` (`docs/adr/0029-kernel-range-and-time-model.md:186`).
- ADR-0029 T8 says in RT `UseAbility` from any live combatant replaces its order and never executes at once; `EndTurn` is rejected `WrongMode`; `legal_actions` in RT lists options for any live combatant (`docs/adr/0029-kernel-range-and-time-model.md:229`).
- ADR-0029 T15 says AI runs in the host between ticks and submits ordinary commands through `legal_actions`: in TB when an AI-controlled combatant becomes head, in RT when one is due with no order (`docs/adr/0029-kernel-range-and-time-model.md:266`).
- ADR-0029 Amendment S4 says the host AI is still handed its sides by the caller (`Host::drive_ai`); deriving them from S1 is the follow-up (`docs/adr/0029-kernel-range-and-time-model.md:600`).
- ADR-0033 (context) notes `crpg-ai` was an empty crate at the time and neither host nor wire had a driver (`docs/adr/0033-godot-bridge.md:40`).
- ADR-0036 W7 says AI moves through the same operations, submitted by the host (ADR-0029 T15) (`docs/adr/0036-movement-and-navigation.md:272`).

## Simulation

- `EncounterMode` enum with `TurnBased` (default) and `RealTime` (`crates/crpg-sim/src/combat.rs:76`).
- `RT_CLOCK_MAX` constant `2_147_483_647` (`crates/crpg-sim/src/combat.rs:86`).
- `EncounterClock { round_ticks: u32, elapsed: u64 }` (`crates/crpg-sim/src/combat.rs:90`).
- `StandingOrder { ability: Ulid, target: EntityId, repeat: bool }` (`crates/crpg-sim/src/combat.rs:99`).
- `Combatant.order: Option<StandingOrder>` (`crates/crpg-sim/src/combat.rs:223`); accessor `Combatant::order()` (`crates/crpg-sim/src/combat.rs:298`).
- Ability definition `recovery_ticks: Option<u32>` (`crates/crpg-sim/src/combat.rs:505`) and `repeats_in_real_time: bool` (`crates/crpg-sim/src/combat.rs:509`).
- `CombatState.mode`, `clock: Option<EncounterClock>`, `pending_mode` (`crates/crpg-sim/src/combat.rs:986`).
- `start_encounter` is TB; `start_encounter_in_mode` publishes RT with every key 0 and `active = None` (`crates/crpg-sim/src/combat.rs:1613`).
- `CombatAction::Stop` clears an order; `EndTurn` is `WrongMode` in RT (`crates/crpg-sim/src/combat.rs:3662`).
- `validate_action` in RT stores a `StandingOrder` and returns `Ok(None)` (`crates/crpg-sim/src/combat.rs:3689`).
- `request_mode(world, mode)` sets `pending_mode` only (`crates/crpg-sim/src/combat.rs:4515`).
- `clock_stage` advances the clock +1, delivers `OnTick`, applies boundary (pending RT-to-TB or RT round start) (`crates/crpg-sim/src/combat.rs:4646`).
- `execution_stage` runs due orders through `validate_action` and shared `resolve_use`; re-keys actor to `clock + recovery_ticks`; clears one-shot, keeps repeating (`crates/crpg-sim/src/combat.rs:4692`).
- `TickEvent::OrderEnded { actor }` pushed when a due order fails validation (`crates/crpg-sim/src/combat.rs:1410`).
- When an RT order's target dies, the dead combatant's timeline entry is removed and its order cleared (`crates/crpg-sim/src/combat.rs:4757`).
- When an RT order fails validation (incl. out-of-range except `OutOfRange`), the order is cleared and `OrderEnded` journaled (`crates/crpg-sim/src/combat.rs:4732`).
- `live_sides(world) < 2` terminates the encounter (`crates/crpg-sim/src/combat.rs:4784`).
- RT running gate `rt_running(world)` (`crates/crpg-sim/src/combat.rs:4634`).
- Tick order: `encounter_clock_system`, `wait_system`, `timeline_system`, `movement_system` (`crates/crpg-sim/src/tick.rs:64`).
- `set_route` blocks only TB combatants with an active head; RT encounter combatants may route (`crates/crpg-sim/src/movement.rs:786`).
- `World::tick` delegates movement and discards facts (`crates/crpg-sim/src/tick.rs:23`).

## AI

- Decision entry point `crpg_ai::decide(world, actor, sides, nav)` (`crates/crpg-ai/src/mvp.rs:40`).
- Route helpers `host_route`, `point_along` and constants `AI_ROUTE_TAG`, `STANDOFF_MARGIN_RAW` (`crates/crpg-ai/src/route.rs:77`, `crates/crpg-ai/src/route.rs:108`).
- Sides type `Sides`, `SideId`, `SidesError` with `Sides::new`, `side`, `hostile` (`crates/crpg-ai/src/sides.rs:55`).
- `decide` reads `legal_actions(world, actor)` first (M-1) (`crates/crpg-ai/src/mvp.rs:47`).
- `decide` reads combat mode via `combat.mode == EncounterMode::RealTime` (the only TB/RT branch) (`crates/crpg-ai/src/mvp.rs:51`).
- In TB, fallback/no-intent decisions are `Decision::Act(CombatAction::EndTurn { actor })`; in RT they are `Decision::Halt`/`Decision::Hold` (`crates/crpg-ai/src/mvp.rs:54`).
- `decide` never executes or mutates: takes `&World`, reads only (`crates/crpg-ai/src/mvp.rs:40`).
- No explicit `EncounterMode::TurnBased` check elsewhere in `crpg-ai/src` (grep returned only line 51) (`crates/crpg-ai/src/mvp.rs:51`).

## Server host

- `Host::drive_ai(sides, actors, budget)` in `crates/crpg-server/src/host/ai.rs:85`.
- `drive_ai` returns early with empty report when no combat (`crates/crpg-server/src/host/ai.rs:109`).
- In TB, `drive_ai` plans only if `combat.active` is `Some(head)` and `ctl.contains(&head)` (`crates/crpg-server/src/host/ai.rs:117`).
- In RT, `drive_ai` checks `fight_is_live(world)` and `clock.elapsed < RT_CLOCK_MAX`, then filters controlled alive combatants (`crates/crpg-server/src/host/ai.rs:136`).
- `drive_real_time` rotates candidates by `server_tick() % n` when `n > k` (`crates/crpg-server/src/host/ai.rs:233`).
- `Host::awaiting_orders()` returns TB head or RT due alive combatants with no order (`crates/crpg-server/src/host.rs:4537`).
- `Host::request_mode(mode)` delegates to `request_mode_op` (`crates/crpg-server/src/host.rs:4509`).
- Engagement runs in `advance()` after a successful tick via `engagement_due` -> `request_mode_op(TurnBased)` (`crates/crpg-server/src/host.rs:4975`).
- Pause is host state; `tick()` ignores pause, `advance()` honours it (`crates/crpg-server/src/host.rs:4949`).
- `QuicHost::drive_ai` is a trusted pass-through to `Host::drive_ai` (`crates/crpg-server/src/quic.rs:2737`).
- `run.rs` `Hosting` trait declares `drive_ai(&mut self, now_ms)` (`crates/crpg-server/src/run.rs:46`).
- `crpg-server` does not store `Sides`; caller supplies them (`crates/crpg-server/src/host.rs:4531`).
- AI-controlled set is caller's fact (`crates/crpg-server/src/host.rs:4531`).

## Godot client

- `NpcDriver` enum with `Peer` and `ServerAi` variants (`crates/crpg-godot/src/core/mod.rs:146`).
- Matches on `NpcDriver`: `open_v4_guarded` sets `npc_actors` (`crates/crpg-godot/src/core/mod.rs:696`); `ai_hook` construction matches `(NpcDriver::ServerAi, Some(npc_actors))` (`crates/crpg-godot/src/core/mod.rs:748`).
- `ServerAiHook` struct with `run` draining NPC delivery, gating on NPC peer legal options, pacing by `AiPacer` (`crates/crpg-godot/src/core/authority/v4.rs:173`).
- `AiPacer::step(now_ms, ai_turn)` arms/fires with `AI_STEP_DELAY_MS = 600` (`crates/crpg-godot/src/core/authority/v4.rs:128`).
- `ai_sides(rows)` numbers side strings ascending into `Sides` (`crates/crpg-godot/src/core/authority/v4.rs:155`).
- `open_v4` uses `EncounterMode::TurnBased`, `NpcDriver::Peer` (`crates/crpg-godot/src/core/mod.rs:216`).
- `open_v4_rt` uses `EncounterMode::RealTime`, `NpcDriver::Peer` (`crates/crpg-godot/src/core/mod.rs:256`).
- `open_v4_ai` uses `EncounterMode::TurnBased`, `NpcDriver::ServerAi` (`crates/crpg-godot/src/core/mod.rs:296`).
- `open_v4_walk` uses `EncounterMode::RealTime`, `NpcDriver::ServerAi`, `WALK_RIGHTS`, pools fact grant (`crates/crpg-godot/src/core/mod.rs:337`).
- `Adventure.gd` opens with `session.open_v4_walk(...)` in real time (`apps/client/scripts/Adventure.gd:28`).
- `Adventure.gd` `engage(id)` calls `session.request_mode(MODE_TURN_BASED)` (0) (`apps/client/scripts/Adventure.gd:100`).
- In `Adventure.gd` the enemy is played by server AI during turn-based turns; in real time the enemy does nothing (server AI waits) (`apps/client/scripts/Adventure.gd:1`).
- `enemy_ai.gd` asserts the Goblin acts once via server AI about 600 ms after open and the Hero then gets options (`apps/client/tests/enemy_ai.gd:178`).
- `adventure_session.gd` asserts `combat_basic` (no `round_ticks`) open returns 25 `ModeUnsupported` (`apps/client/tests/adventure_session.gd:111`).
- `adventure.gd` asserts the open is `open_v4_walk` and the view starts with `active() == 0` (`apps/client/tests/adventure.gd:291`, `apps/client/tests/adventure.gd:314`).
- Trap: `open_v4_ai` is turn-based only; a real-time AI open needs a new `NpcDriver` variant (`crates/crpg-godot/AGENTS.md:238`).

## Campaign data

- Ruleset `minimal-d6.json` has `round_ticks: 10` (`campaigns/demo/adventure/rulesets/minimal-d6.json:22`).
- Ruleset has `movement` block with speed 6554 and turn pool with step_cost 1 (`campaigns/demo/adventure/rulesets/minimal-d6.json:12`).
- Ruleset schema field `round_ticks: Option<u32>` (`crates/crpg-data/src/combat.rs:397`).
- Ability `strike.json` has no `recovery_ticks` or `repeats_in_real_time` (`campaigns/demo/adventure/abilities/strike.json:1`).
- Ability schema fields `recovery_ticks: Option<u32>` (`crates/crpg-data/src/combat.rs:685`) and `repeats_in_real_time: Option<bool>` (`crates/crpg-data/src/combat.rs:688`).
- Encounter `first-blood.json` has `engage` with one `proximity` trigger distance 262144 (`campaigns/demo/adventure/encounters/first-blood.json:2`).
- Encounter schema field `engage: Option<Vec<EngageTriggerWire>>` (`crates/crpg-data/src/combat.rs:785`).
- Creature `goblin.json` has `faction` (goblins) and no AI fields (`campaigns/demo/adventure/creatures/goblin.json:2`).
- Creature `hero.json` has `faction` (heroes) (`campaigns/demo/adventure/creatures/hero.json:2`).
- Creature schema field `faction: Option<Ulid>` (`crates/crpg-data/src/document.rs:125`).
- Faction documents `goblins.json`/`heroes.json` define two opposed factions (`campaigns/demo/adventure/factions/goblins.json:1`, `campaigns/demo/adventure/factions/heroes.json:1`).
- No `ai` field exists in `crpg-data` creature or ruleset documents (grep `ai` in `crates/crpg-data/src/document.rs` returned none) (`crates/crpg-data/src/document.rs:1`).

## Open follow-ups

- `tasks/BACKLOG.md:169` — proposed: "(crpg-server) the server derives AI sides from campaign data, so hosts (the Godot bridge included) pass no `crpg_ai::Sides`; then drop `ai_sides` from `crpg-godot` (D78a, the user's long-term choice)".
- `tasks/BACKLOG.md:146` — T050 row: click-to-move real-time v4 open.
- `tasks/BACKLOG.md:151` — T156a row: `open_v4_ai`, `ServerAiHook`, `AiPacer`, `ai_sides`, `crpg-godot → crpg-ai` edge (D78a).
- `tasks/BACKLOG.md:369` — proposed: "(crpg-ai) T141: AI driver for real-time."
- `tasks/BACKLOG.md:367` — proposed: "(crpg-script) T141: real-time proposals."
- `tasks/BACKLOG.md:173` — proposed: "(crpg-testkit) lane-1 mirror for T041 D4: exactly-once moves against an independent authority in real time (low)".
- `tasks/T157.md:1405` — Out of scope: "F-rt-ai: an enemy that fights in real time (its own `NpcDriver` gate)."
- `tasks/T157.md:1407` — Out of scope: "F-leave-fight: the player switching a live fight back to real time."
- `tasks/T157.md:1397` — Out of scope: "F-ai-sides: the host derives AI sides from the sim (backlog row `tasks/BACKLOG.md:156`); then the bridge drops `ai_sides`."
- `tasks/T157.md:340` — fact 5: "an enemy that fights in real time is F-rt-ai."
- `tasks/T157.md:346` — F-ai-sides unblocked by T157a sides work.
- `tasks/T157.md:702` — S-D1 gates `awaiting_orders` and `drive_ai`'s real-time plan replace `alive < 2` with `fight_is_live`.

## Agent log

- 2026-11-29 (UTC) · opencode-go/beam-free + T165 facts · Fact sheet for F-rt-ai gathered from sim, AI, server, Godot client, campaign data and follow-ups.