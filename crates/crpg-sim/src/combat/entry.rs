//! Joining and leaving a running encounter (S1).

use std::collections::{BTreeMap, BTreeSet};

use crpg_core::{EntityId, GenerationalArena, Ulid};
use crpg_rules::{ModifierPipeline, QueryContext, TagSet};

use crate::creature::{CreatureState, Entrant, SuspendedEffect};
use crate::movement::stop;
use crate::timeline::InitiativeKey;
use crate::world::World;

use super::convert::{base_block, int_definitions, query_int};
use super::definition::{
    opposition_stands, AttachedEffect, CombatDefinition, EffectsOnExit, EncounterMode, Lifecycle,
    COMBAT_ROLL_STREAM, DERIVED_PRECONDITION, MAX_COMBATANTS,
};
use super::error::CombatError;
use super::rounds::TransitionFacts;
use super::start::{check_ruleset, check_stats_and_tags};
use super::view::effect_entry;
use super::Combatant;

/// The `Combatant` one record becomes on entry at `round` (T139 B14). Pools
/// keep their balances, a suspended effect the definition knows resumes as
/// `round + remaining_rounds`, and no refresh applies.
pub(super) fn enter_combatant(
    definition: &CombatDefinition,
    record: CreatureState,
    round: u32,
    initiative: i32,
) -> Combatant {
    let CreatureState {
        placement,
        attributes,
        fixed,
        health,
        max_health,
        pools,
        suspended,
        tags,
        faction,
        ..
    } = record;
    let mut pools = pools.into_iter();
    let action_pool = pools.next().expect("a record declares at least one pool");
    let attached = suspended
        .iter()
        .filter(|entry| effect_entry(definition, entry.effect).is_some())
        .map(|entry| AttachedEffect {
            effect: entry.effect,
            expires_round: round.saturating_add(entry.remaining_rounds),
        })
        .collect();
    Combatant {
        placement,
        initiative,
        attributes,
        health,
        max_health,
        dead: false,
        action_pool,
        extra_pools: pools.collect(),
        attached,
        order: None,
        tags,
        fixed,
        entered: true,
        faction,
    }
}

/// The record one exiting combatant becomes, when one is due (T139 B16): it
/// entered from a record, or its encounter does not respawn. `round` is the
/// round the exit happens in; `release` is false for a leave.
pub(super) fn exit_record(
    combatant: &Combatant,
    ruleset: Ulid,
    round: u32,
    lifecycle: Lifecycle,
    release: bool,
) -> Option<CreatureState> {
    if !(combatant.entered || !lifecycle.respawns) {
        return None;
    }
    let keeps_effects = match lifecycle.effects_on_exit {
        EffectsOnExit::Suspend => true,
        EffectsOnExit::Strip => false,
        EffectsOnExit::StripAtRelease => !release,
    };
    let suspended = if keeps_effects {
        combatant
            .attached
            .iter()
            .filter(|attached| attached.expires_round > round)
            .map(|attached| SuspendedEffect {
                effect: attached.effect,
                remaining_rounds: attached.expires_round - round,
            })
            .collect()
    } else {
        Vec::new()
    };
    let mut tags = combatant.tags.clone();
    tags.sort();
    tags.dedup();
    let mut pools = Vec::with_capacity(1 + combatant.extra_pools.len());
    pools.push(combatant.action_pool.clone());
    pools.extend(combatant.extra_pools.iter().cloned());
    Some(CreatureState {
        placement: combatant.placement,
        ruleset,
        attributes: combatant.attributes.clone(),
        fixed: combatant.fixed.clone(),
        health: combatant.health,
        max_health: combatant.max_health,
        pools,
        suspended,
        tags,
        faction: combatant.faction,
    })
}

/// Joins one record-holding creature to the live encounter (ADR-0029 T13,
/// T14; T139 B23-B28).
///
/// Checks, in order: J1 `NoEncounter`; J2 `EncounterTerminal` (TB with no
/// active turn, or RT with fewer than two sides alive); J3 `TooManyParticipants`; J4
/// `AbsentActor`; J5 `AlreadyParticipant`; J6 `NotCreature`; J7 `DeadActor`; J8
/// `RulesetMismatch`; J9 `PlacementInUse` (a current combatant, dead or alive,
/// holds the record's placement); J10 `InvalidStatValue`; J11 `TooManyTags`.
/// Any failure leaves `world` unchanged.
///
/// Then the entry key is computed (B25: one `combat.roll` draw under an
/// initiative rule), the record becomes a [`Combatant`] at the current round
/// (no refresh, no event, `active` unchanged, nothing interned), and it is
/// scheduled. TB, round 0, key after the head: inserted at once. TB, round 0,
/// otherwise: appended to `pending_joins` under the ruleset's `late_join:
/// after_active`, else it waits for the next rollover (no timeline entry). TB,
/// round 1 or later: it waits. RT: keyed at `elapsed` with no order.
pub fn join_encounter(world: &mut World, joiner: &Entrant) -> Result<(), CombatError> {
    let entity = joiner.entity;
    // J1.
    let state = world.combat().ok_or(CombatError::NoEncounter)?;
    // J2.
    let terminal = match state.mode {
        EncounterMode::TurnBased => state.active.is_none(),
        EncounterMode::RealTime => !opposition_stands(world),
    };
    if terminal {
        return Err(CombatError::EncounterTerminal);
    }
    // J3.
    if world.combatants().len() + 1 > MAX_COMBATANTS {
        return Err(CombatError::TooManyParticipants);
    }
    // J4.
    if !world.contains(entity) {
        return Err(CombatError::AbsentActor { actor: entity });
    }
    // J5.
    if world.combatants().contains(entity) {
        return Err(CombatError::AlreadyParticipant { entity });
    }
    // J6.
    let Some(record) = world.creatures().get(entity) else {
        return Err(CombatError::NotCreature { entity });
    };
    // J7.
    if record.dead() {
        return Err(CombatError::DeadActor { actor: entity });
    }
    let definition = &state.definition;
    // J8.
    check_ruleset(definition, entity, record)?;
    // J9.
    let placement = record.placement;
    if world
        .combatants()
        .iter()
        .any(|(_, combatant)| combatant.placement == placement)
    {
        return Err(CombatError::PlacementInUse { placement });
    }
    // J10, J11.
    let granted: BTreeSet<&str> = definition
        .effects
        .iter()
        .flat_map(|effect| effect.grants.iter().map(String::as_str))
        .collect();
    check_stats_and_tags(world, definition, &granted, record)?;

    // B25: the entry key. The draw is the first mutation; nothing after it
    // can fail.
    let definition = definition.clone();
    let (health, attributes) = (record.health, record.attributes.clone());
    let mut key = joiner.initiative;
    if let Some(rule) = &definition.initiative {
        let mut scratch = world.interners().clone();
        let definitions = int_definitions(
            &definition.health_stat,
            &definition.attribute_names,
            &definition.derived,
            &mut scratch,
        );
        let pipeline = ModifierPipeline::new(definitions, BTreeMap::new())
            .unwrap_or_else(|_| panic!("{DERIVED_PRECONDITION}"));
        let mut probe_arena: GenerationalArena<()> = GenerationalArena::new();
        let probe = probe_arena.insert(());
        let no_tags = TagSet::new();
        let block = base_block(&definition.health_stat, health, &attributes, &mut scratch);
        let context = QueryContext {
            entity: probe,
            stats: &block,
            tags: &no_tags,
            modifiers: &[],
        };
        let mut bonus: i32 = 0;
        for name in &rule.bonus_stats {
            let value = query_int(&pipeline, probe, name, &scratch, &context)
                .expect("the join checks guarantee the stat evaluates");
            bonus = bonus.saturating_add(value);
        }
        let rolled = rule
            .dice
            .evaluate(world.rng_mut(), COMBAT_ROLL_STREAM)
            .expect("the combat stream name is valid");
        key = rolled.total.saturating_add(bonus).saturating_add(key);
    }

    // B24: the record becomes a combatant at the current round.
    let (round, mode, lifecycle, clock) = {
        let state = world.combat().expect("the encounter is checked above");
        (state.round, state.mode, state.lifecycle, state.clock)
    };
    let record = world
        .creatures_mut()
        .remove(entity)
        .expect("the join checks found this record");
    let entered = enter_combatant(&definition, record, round, key);
    world.combatants_mut().insert(entity, entered);
    // T036 B-T3: a joiner of a turn-based encounter stops; an RT join, nobody.
    if mode == EncounterMode::TurnBased {
        stop(world, entity);
    }

    // B26, B28: scheduling.
    match mode {
        EncounterMode::TurnBased => {
            let head = world.timeline().iter().next();
            if round == 0 && head.is_some_and(|head| (InitiativeKey(key), entity) > head) {
                world.timeline_mut().insert(InitiativeKey(key), entity);
            } else if round == 0 && lifecycle.join_after_active {
                world
                    .combat_mut()
                    .as_mut()
                    .expect("the encounter is checked above")
                    .pending_joins
                    .push(entity);
            }
        }
        EncounterMode::RealTime => {
            let elapsed = clock.expect("a real-time encounter has a clock").elapsed;
            let slot = i32::try_from(elapsed).expect("the clock is bounded by the largest key");
            world.timeline_mut().insert(InitiativeKey(slot), entity);
        }
    }
    Ok(())
}

/// Removes one live combatant from the live encounter without despawning it
/// (T139 B29-B31).
///
/// Checks, in the actor order of [`validate_action`]: V1 `NoEncounter`; V2
/// `NotParticipant` (live, not a combatant); V3 `AbsentActor`; V4 `DeadActor`
/// (the dead await release or despawn). Any failure leaves `world` unchanged.
///
/// The combatant, its timeline entry and its pending-join entry are removed,
/// and the encounter settles as a despawn would settle it, enqueuing neither
/// `Died` nor `Despawned`. The entity stays live with its `Transform`, and
/// becomes a record when its encounter keeps survivors or it entered from one.
pub fn leave_encounter(world: &mut World, entity: EntityId) -> Result<(), CombatError> {
    leave_encounter_tracked(world, entity).map(|_| ())
}

/// [`leave_encounter`] reporting the transition the leave actually took.
///
/// Crate-visible only: the history wrapper journals the facts after `Left`.
pub(crate) fn leave_encounter_tracked(
    world: &mut World,
    entity: EntityId,
) -> Result<TransitionFacts, CombatError> {
    // V1.
    let state = world.combat().ok_or(CombatError::NoEncounter)?;
    // V2.
    if world.contains(entity) && !world.combatants().contains(entity) {
        return Err(CombatError::NotParticipant { entity });
    }
    // V3.
    if !world.contains(entity) {
        return Err(CombatError::AbsentActor { actor: entity });
    }
    // V4.
    let combatant = world
        .combatants()
        .get(entity)
        .expect("the entity is a live combatant");
    if combatant.dead {
        return Err(CombatError::DeadActor { actor: entity });
    }
    // B30: the encounter's values are captured before the removal.
    let (round, ruleset, lifecycle) = (state.round, state.definition.ruleset, state.lifecycle);
    let (removed, facts) = world.remove_combatant_tracked(entity);
    let combatant = removed.expect("the entity was a combatant above");
    if let Some(record) = exit_record(&combatant, ruleset, round, lifecycle, false) {
        world.creatures_mut().insert(entity, record);
    }
    Ok(facts)
}
