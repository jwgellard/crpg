//! Round and turn rollover, mode switches, the clock and execution stages, ending an encounter (S1).

use crpg_core::{EntityId, Tick, Ulid};
use crpg_rules::{RefreshEvent, RefreshTrigger};

use crate::movement::{stop, MovementFact};
use crate::timeline::InitiativeKey;
use crate::world::World;

use super::definition::{
    opposition_stands, ActionOutcome, CombatAction, EncounterMode, EncounterSummary,
    ParticipantResult, RT_CLOCK_MAX,
};
use super::entry::exit_record;
use super::error::CombatError;
use super::plan::validate_action;
use super::resolve::resolve_use;
use super::view::ability_entry;

/// Branch-observed transition facts for the opt-in history wrapper.
///
/// Recorded by the controller branches that actually fire — never inferred
/// from changed actor ids or round arithmetic — so logical turn starts are
/// still reported when the same actor returns, including saturating `u32`
/// round rollover, and terminal transitions are reported exactly once on the
/// first active-`Some` to active-`None` edge (T020, ADR-0017).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct TransitionFacts {
    /// The new logical turn head with its round, when an advance branch
    /// refreshed one.
    pub turn_started: Option<(EntityId, u32)>,
    /// The naturally completed encounter with its round, on the first
    /// transition to terminal.
    pub encounter_ended: Option<(Ulid, u32)>,
    /// The mode now in force with the round the switch started, when a
    /// pending mode applied at a boundary or rollover (ADR-0029 T10).
    pub mode_changed: Option<(EncounterMode, u32)>,
    /// The real-time round that started (ADR-0029 T6), when one did.
    pub round_started: Option<u32>,
}

/// One stage-3 fact, in execution order (T138b).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TickEvent {
    /// One due order resolved through [`resolve_use`].
    Resolved(ActionOutcome),
    /// One due order failed validation and was cleared.
    OrderEnded {
        /// The combatant whose order ended.
        actor: EntityId,
    },
}

/// Everything one tick observed, for the history wrapper (T138b).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct TickFacts {
    /// The stage-2 transition and the terminal edge of stage 3.
    pub transitions: TransitionFacts,
    /// The stage-3 facts in execution order.
    pub events: Vec<TickEvent>,
    /// The stage-4 movement facts in ascending `EntityId` order (T036b).
    pub moves: Vec<MovementFact>,
}
/// The turn-based round start: `round + 1` (saturating), `RoundStart`
/// refresh of every alive combatant, attachment expiry, every alive
/// combatant (re)inserted at its stored initiative, one `TurnStart` refresh
/// for the head, and `active = Some(head)`. Returns the head and the new
/// round. The caller guarantees two or more living sides.
///
/// This is the rollover body of [`advance_tracked`] moved without change
/// (T138); the RT to TB switch runs it too (ADR-0029 T10).
fn tb_round_start(world: &mut World) -> (EntityId, u32) {
    let round = world
        .combat()
        .expect("the encounter is checked above")
        .round
        .saturating_add(1);
    for (_, state) in world.combatants_mut().iter_mut() {
        if !state.dead {
            state.action_pool.refresh(RefreshEvent::RoundStart);
            for pool in state.extra_pools.iter_mut() {
                pool.refresh(RefreshEvent::RoundStart);
            }
        }
    }
    for (_, state) in world.combatants_mut().iter_mut() {
        state.attached.retain(|item| item.expires_round > round);
    }
    let entries: Vec<(InitiativeKey, EntityId)> = world
        .combatants()
        .iter()
        .filter(|(_, state)| !state.dead)
        .map(|(id, state)| (InitiativeKey(state.initiative), id))
        .collect();
    for (key, id) in entries {
        world.timeline_mut().insert(key, id);
    }
    let head = world
        .timeline()
        .iter()
        .next()
        .expect("live participants are re-added above")
        .1;
    {
        let combatant = world
            .combatants_mut()
            .get_mut(head)
            .expect("scheduled entities are combatants");
        combatant.action_pool.refresh(RefreshEvent::TurnStart);
        for pool in combatant.extra_pools.iter_mut() {
            pool.refresh(RefreshEvent::TurnStart);
        }
    }
    world
        .combat_mut()
        .as_mut()
        .expect("the encounter is checked above")
        .active = Some(head);
    world
        .combat_mut()
        .as_mut()
        .expect("the encounter is checked above")
        .round = round;
    (head, round)
}

/// Settles the turn after the scheduled head left the timeline, reporting
/// the transition the branches actually took.
///
/// Crate-visible only: the tracked combat entry points and the history
/// wrapper consume the facts (T020, ADR-0017). The rule is one, owned here:
/// timeline nonempty with two or more living sides sets the new head with one
/// `TurnStart` refresh; timeline empty with two or more living sides rolls the round
/// over (`round + 1`, `RoundStart` refresh of all alive, re-add alive at
/// their initiative keys, head with `TurnStart`, expired attachments
/// dropped); otherwise terminal (`active = `None`). The caller has already
/// removed the departed entity from the timeline. Legacy behavior —
/// emissions, bytes and signatures — is unchanged; only the branch facts are
/// additionally reported.
///
/// It begins with the T139 B27 flush: every alive pending joiner is inserted at
/// its own key and `pending_joins` is cleared before the head is picked. An
/// empty list changes nothing.
pub(crate) fn advance_tracked(world: &mut World) -> TransitionFacts {
    // T139 B27: every alive pending joiner enters the timeline at its own key
    // before the head is picked; a dead one is dropped. An empty list changes
    // nothing.
    let pending = world
        .combat_mut()
        .as_mut()
        .map(|state| std::mem::take(&mut state.pending_joins))
        .unwrap_or_default();
    for id in pending {
        let key = world
            .combatants()
            .get(id)
            .filter(|state| !state.dead)
            .map(|state| InitiativeKey(state.initiative));
        if let Some(key) = key {
            world.timeline_mut().insert(key, id);
        }
    }
    let mut facts = TransitionFacts::default();
    if world.timeline().is_empty() {
        if opposition_stands(world) {
            let advanced = world
                .combat()
                .expect("the encounter is checked above")
                .clock
                .map(|clock| clock.round_ticks);
            if let Some(round_ticks) = advanced {
                // ADR-0029 T4: a TB rollover of an RT-capable encounter
                // advances the clock by one round, bounded.
                let combat = world
                    .combat_mut()
                    .as_mut()
                    .expect("the encounter is checked above");
                let clock = combat
                    .clock
                    .as_mut()
                    .expect("the clock presence is checked above");
                let old = clock.elapsed;
                let new = old.saturating_add(u64::from(round_ticks)).min(RT_CLOCK_MAX);
                clock.elapsed = new;
                let pending = combat.pending_mode.take();
                deliver_clock_advance(world, old, new);
                if pending == Some(EncounterMode::RealTime) {
                    let round = switch_to_real_time(world);
                    facts.mode_changed = Some((EncounterMode::RealTime, round));
                    facts.round_started = Some(round);
                    return facts;
                }
            }
            let (head, round) = tb_round_start(world);
            facts.turn_started = Some((head, round));
        } else {
            let ended = {
                let state = world.combat().expect("the encounter is checked above");
                (state.definition.encounter, state.round)
            };
            set_terminal(world);
            facts.encounter_ended = Some(ended);
        }
    } else {
        if opposition_stands(world) {
            let head = world
                .timeline()
                .iter()
                .next()
                .expect("the timeline is checked nonempty above")
                .1;
            {
                let combatant = world
                    .combatants_mut()
                    .get_mut(head)
                    .expect("scheduled entities are combatants");
                combatant.action_pool.refresh(RefreshEvent::TurnStart);
                for pool in combatant.extra_pools.iter_mut() {
                    pool.refresh(RefreshEvent::TurnStart);
                }
            }
            world
                .combat_mut()
                .as_mut()
                .expect("the encounter is checked above")
                .active = Some(head);
            let round = world
                .combat()
                .expect("the encounter is checked above")
                .round;
            facts.turn_started = Some((head, round));
        } else {
            let ended = {
                let state = world.combat().expect("the encounter is checked above");
                (state.definition.encounter, state.round)
            };
            set_terminal(world);
            facts.encounter_ended = Some(ended);
        }
    }
    facts
}

/// Makes the turn-based encounter terminal: no active turn, and no pending
/// joiner (T139 D45a, so a terminal save still satisfies the loader's Q1). The
/// two `advance_tracked` sites reach here after its B27 flush has already taken
/// the list, so the clear is a no-op there; the `UseAbility` kill that leaves
/// fewer than two living sides does not pass through `advance_tracked`, and relies on it.
pub(super) fn set_terminal(world: &mut World) {
    let state = world
        .combat_mut()
        .as_mut()
        .expect("the encounter is checked above");
    state.active = None;
    state.pending_joins.clear();
}

/// The ids of every alive combatant in ascending [`EntityId`] order.
fn alive_ids(world: &World) -> Vec<EntityId> {
    let mut ids: Vec<EntityId> = world
        .combatants()
        .iter()
        .filter(|(_, state)| !state.dead)
        .map(|(id, _)| id)
        .collect();
    ids.sort_unstable();
    ids
}

/// Host-authorized mode request (ADR-0029 T9): sets, replaces or clears
/// `pending_mode`; never changes `mode` immediately.
///
/// Checks `NoEncounter`, then `ModeUnsupported` when real time is requested
/// of an encounter without a clock. Requesting the mode already in force
/// clears the pending request; any other mode replaces it. The switch itself
/// happens only at the next boundary (RT to TB) or rollover (TB to RT), and
/// never in a terminal encounter. Nothing else changes and nothing is
/// emitted.
pub fn request_mode(world: &mut World, mode: EncounterMode) -> Result<(), CombatError> {
    let state = world
        .combat_mut()
        .as_mut()
        .ok_or(CombatError::NoEncounter)?;
    if mode == EncounterMode::RealTime && state.clock.is_none() {
        return Err(CombatError::ModeUnsupported);
    }
    state.pending_mode = if mode == state.mode { None } else { Some(mode) };
    Ok(())
}

/// Delivers one clock advance `old` to `new` to every `OnTick(p)` pool of
/// every alive combatant (ascending [`EntityId`], primary pool first, then
/// extras in template order): exactly one `Tick` refresh when `new / p >
/// old / p`, carrying the last multiple of `p` the advance crossed because
/// the kernel matches only ticks divisible by the period (T138 D14).
fn deliver_clock_advance(world: &mut World, old: u64, new: u64) {
    for id in alive_ids(world) {
        let combatant = world
            .combatants_mut()
            .get_mut(id)
            .expect("alive ids are combatants");
        let pools =
            std::iter::once(&mut combatant.action_pool).chain(combatant.extra_pools.iter_mut());
        for pool in pools {
            let RefreshTrigger::OnTick(period) = pool.refresh_trigger() else {
                continue;
            };
            if period != 0 && new / period > old / period {
                pool.refresh(RefreshEvent::Tick(Tick::new(new - new % period)));
            }
        }
    }
}

/// The real-time round start (ADR-0029 T6): `round + 1` (saturating), then
/// per alive combatant in ascending [`EntityId`] order a `RoundStart` and a
/// `TurnStart` refresh of its pools (primary first), then attachments keep
/// only `expires_round > round`. `active` stays `None`. Returns the new
/// round.
fn rt_round_start(world: &mut World) -> u32 {
    let round = world
        .combat()
        .expect("the encounter is checked above")
        .round
        .saturating_add(1);
    for id in alive_ids(world) {
        let combatant = world
            .combatants_mut()
            .get_mut(id)
            .expect("alive ids are combatants");
        for event in [RefreshEvent::RoundStart, RefreshEvent::TurnStart] {
            combatant.action_pool.refresh(event);
            for pool in combatant.extra_pools.iter_mut() {
                pool.refresh(event);
            }
        }
    }
    for (_, state) in world.combatants_mut().iter_mut() {
        state.attached.retain(|item| item.expires_round > round);
    }
    world
        .combat_mut()
        .as_mut()
        .expect("the encounter is checked above")
        .round = round;
    round
}

/// Applies a pending TB to RT switch at a TB rollover (ADR-0029 T10): the
/// mode flips, every alive combatant is keyed at the clock, `active` clears,
/// and the RT round start runs (no TB refresh, no `TurnStart` fact). Returns
/// the round the switch started.
fn switch_to_real_time(world: &mut World) -> u32 {
    let elapsed = {
        let combat = world
            .combat_mut()
            .as_mut()
            .expect("the encounter is checked above");
        combat.mode = EncounterMode::RealTime;
        combat.active = None;
        combat.clock.expect("a switch needs a clock").elapsed
    };
    let key = i32::try_from(elapsed).expect("the clock is bounded by the largest key");
    for id in alive_ids(world) {
        world.timeline_mut().insert(InitiativeKey(key), id);
    }
    rt_round_start(world)
}

/// Applies a pending RT to TB switch at an RT boundary (ADR-0029 T10): every
/// order clears, the mode flips, and the TB round start runs. Returns the new
/// turn head and the round the switch started.
fn switch_to_turn_based(world: &mut World) -> (EntityId, u32) {
    let ids: Vec<EntityId> = world.combatants().iter().map(|(id, _)| id).collect();
    for id in ids {
        world
            .combatants_mut()
            .get_mut(id)
            .expect("listed ids are combatants")
            .order = None;
        // T036 B-T4: every combatant, dead or alive, stops before the TB round.
        stop(world, id);
    }
    world
        .combat_mut()
        .as_mut()
        .expect("the encounter is checked above")
        .mode = EncounterMode::TurnBased;
    tb_round_start(world)
}

/// Whether stages 2 and 3 act on this world: an RT encounter with two or
/// more alive combatants and a clock below its bound (ADR-0029 T5, D4).
fn rt_running(world: &World) -> bool {
    let Some(combat) = world.combat() else {
        return false;
    };
    combat.mode == EncounterMode::RealTime
        && combat
            .clock
            .is_some_and(|clock| clock.elapsed < RT_CLOCK_MAX)
        && opposition_stands(world)
}

/// Tick stage 2 for an RT encounter (ADR-0029 T3, T6, T9, T10).
///
/// Advances the clock by one, delivers it to `OnTick` pools, and at a
/// boundary applies a pending RT to TB switch or runs the RT round start.
/// The tick that reaches [`RT_CLOCK_MAX`] does nothing else (D4).
pub(crate) fn clock_stage(world: &mut World, facts: &mut TickFacts) {
    if !rt_running(world) {
        return;
    }
    let (old, new, round_ticks) = {
        let clock = world
            .combat_mut()
            .as_mut()
            .and_then(|combat| combat.clock.as_mut())
            .expect("a running RT encounter has a clock");
        let old = clock.elapsed;
        clock.elapsed = old + 1;
        (old, clock.elapsed, clock.round_ticks)
    };
    if new == RT_CLOCK_MAX {
        return;
    }
    deliver_clock_advance(world, old, new);
    if new % u64::from(round_ticks) != 0 {
        return;
    }
    let pending = world
        .combat_mut()
        .as_mut()
        .expect("the encounter is checked above")
        .pending_mode
        .take();
    if pending == Some(EncounterMode::TurnBased) {
        let (head, round) = switch_to_turn_based(world);
        facts.transitions.mode_changed = Some((EncounterMode::TurnBased, round));
        facts.transitions.turn_started = Some((head, round));
    } else {
        facts.transitions.round_started = Some(rt_round_start(world));
    }
}

/// Tick stage 3 for an RT encounter (ADR-0029 T7).
///
/// Snapshots every entry whose key is at or below the clock in ascending
/// `(key, EntityId)` order before acting, then executes each stored order
/// through [`validate_action`] and [`resolve_use`]. A due order that fails
/// validation is cleared with no other effect, except one that fails
/// `OutOfRange`: it stays due, keeps its key and order, and is tried again on
/// every later tick (ADR-0036 X3). An actor that survives is
/// re-keyed at `min(elapsed + recovery, RT_CLOCK_MAX)`; a one-shot order
/// clears. A combatant without an order keeps its key and waits.
pub(crate) fn execution_stage(world: &mut World, facts: &mut TickFacts) {
    if !rt_running(world) {
        return;
    }
    let (elapsed, round_ticks) = {
        let clock = world
            .combat()
            .and_then(|combat| combat.clock)
            .expect("a running RT encounter has a clock");
        (clock.elapsed, clock.round_ticks)
    };
    let due: Vec<EntityId> = world
        .timeline()
        .iter()
        .filter(|(key, _)| u64::try_from(key.0).map_or(true, |key| key <= elapsed))
        .map(|(_, id)| id)
        .collect();
    for actor in due {
        if !opposition_stands(world) {
            break;
        }
        let Some(state) = world.combatants().get(actor) else {
            continue;
        };
        if state.dead || !world.timeline().contains(actor) {
            continue;
        }
        let Some(order) = state.order else {
            continue;
        };
        let action = CombatAction::UseAbility {
            actor,
            ability: order.ability,
            target: order.target,
        };
        match validate_action(world, &action) {
            Ok(()) => {}
            // ADR-0036 X3: out of range, the order stays due and nothing else
            // happens; it is tried again on every later tick.
            Err(CombatError::OutOfRange) => continue,
            Err(_) => {
                world
                    .combatants_mut()
                    .get_mut(actor)
                    .expect("the actor is a live combatant")
                    .order = None;
                facts.events.push(TickEvent::OrderEnded { actor });
                continue;
            }
        }
        let recovery = {
            let combat = world.combat().expect("the encounter is checked above");
            ability_entry(&combat.definition, order.ability)
                .expect("validation checks the ability is listed")
                .recovery_ticks
                .unwrap_or(round_ticks)
        };
        let resolved = resolve_use(world, actor, order.ability, order.target);
        facts.events.push(TickEvent::Resolved(resolved));
        let dead: Vec<EntityId> = world
            .combatants()
            .iter()
            .filter(|(_, state)| state.dead)
            .map(|(id, _)| id)
            .collect();
        for id in dead {
            world.timeline_mut().remove(id);
            world
                .combatants_mut()
                .get_mut(id)
                .expect("listed ids are combatants")
                .order = None;
        }
        let actor_alive = world
            .combatants()
            .get(actor)
            .is_some_and(|state| !state.dead);
        if actor_alive {
            let key = elapsed
                .saturating_add(u64::from(recovery))
                .min(RT_CLOCK_MAX);
            let key = i32::try_from(key).expect("the key is bounded by the largest key");
            world.timeline_mut().insert(InitiativeKey(key), actor);
            if !order.repeat {
                world
                    .combatants_mut()
                    .get_mut(actor)
                    .expect("the actor is a live combatant")
                    .order = None;
            }
        }
    }
    if !opposition_stands(world) {
        // The pass made the encounter terminal: the first, and only, end.
        let state = world.combat().expect("the encounter is checked above");
        facts.transitions.encounter_ended = Some((state.definition.encounter, state.round));
    }
}

/// Releases the active encounter, retaining its summary for authoritative
/// consumers.
///
/// `combat = None` fails as `NoEncounter` without mutation. Otherwise the
/// summary is built first and the operation cannot partially fail: combat
/// scheduling and components are stripped, every entity stays live, and no
/// event is emitted (deaths were already emitted exactly once at their
/// kills, so repeated cleanup emits nothing). Release is allowed any time
/// the encounter is active; aborting an in-progress fight is caller intent
/// and the summary reflects the moment of release.
pub fn end_encounter(world: &mut World) -> Result<EncounterSummary, CombatError> {
    let state = world.combat().ok_or(CombatError::NoEncounter)?;
    let summary = EncounterSummary {
        encounter: state.definition.encounter,
        ruleset: state.definition.ruleset,
        round: state.round,
        results: world
            .combatants()
            .iter()
            .map(|(id, combatant)| ParticipantResult {
                placement: combatant.placement(),
                entity: id,
                health: combatant.health(),
                dead: combatant.dead(),
            })
            .collect(),
    };
    let (round, ruleset, lifecycle) = (state.round, state.definition.ruleset, state.lifecycle);
    let ids: Vec<EntityId> = world.combatants().iter().map(|(id, _)| id).collect();
    for id in ids {
        world.timeline_mut().remove(id);
        let combatant = world
            .combatants_mut()
            .remove(id)
            .expect("listed ids are combatants");
        // T139 B16, B17: survivors and the dead become records.
        if let Some(record) = exit_record(&combatant, ruleset, round, lifecycle, true) {
            world.creatures_mut().insert(id, record);
        }
    }
    *world.combat_mut() = None;
    Ok(summary)
}
