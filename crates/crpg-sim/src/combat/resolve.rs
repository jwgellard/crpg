//! Performing one action: costs, damage, effects and the tracked variant (S1).

use std::collections::BTreeMap;

use crpg_core::{DeterministicRng, EntityId, Ulid};
use crpg_rules::{
    resolve, Outcome, QueryContext, ResolutionContext, ResolutionRequest, ResourcePoolId,
    RollRequest, RollSpec, TagSet,
};

use crate::event::SimEvent;
use crate::tick::end_turn;
use crate::world::World;

use super::definition::{
    opposition_stands, AbilityDefense, AbilityDefinition, ActionOutcome, AttachedEffect,
    CombatAction, CombatDefinition, EffectAim, EncounterMode, StandingOrder, COMBAT_ROLL_STREAM,
};
use super::error::CombatError;
use super::plan::{action_plan, validate_action, ActionPlan};
use super::rounds::{advance_tracked, set_terminal, TransitionFacts};
use super::view::{ability_entry, effect_entry};

/// Applies one validated action transactionally; rejected actions leave
/// `world` unchanged (resources, RNG, events, and event sequence included).
///
/// Validation runs in pinned precedence order before any mutation,
/// including before any RNG stream is created. An accepted attack then
/// runs one fixed order: kernel resolution over the world-owned
/// [`COMBAT_ROLL_STREAM`] with the interned [`COMBAT_ROLL_TAG`], cost
/// spending, saturating nonnegative damage with exactly-once death, effect
/// attachment on success, and turn advance (next head plus `TurnStart`
/// refresh, round rollover, or terminal; a non-ending turn keeps the active
/// head with no refresh). An accepted `EndTurn` advances with no spend, no
/// draw, no damage, and no effect. A valid failed attack consumes its
/// action; an invalid action consumes nothing.
///
/// In a real-time encounter (T138, ADR-0029 T8) an accepted `UseAbility`
/// only stores the actor's standing order and returns `Ok(None)`; `Stop`
/// clears it. Due orders resolve inside [`tick`](crate::tick).
pub fn perform_action(
    world: &mut World,
    action: &CombatAction,
) -> Result<Option<ActionOutcome>, CombatError> {
    perform_action_tracked(world, action).map(|(outcome, _)| outcome)
}

/// Applies one validated action transactionally, reporting the turn or
/// terminal transition the advance branches actually took.
///
/// Crate-visible only: [`perform_action`] delegates here and discards the
/// facts, so legacy emissions, bytes and signatures are unchanged; the
/// history wrapper consumes the facts to journal its trailing `TurnStarted`
/// or `EncounterEnded` (T020, ADR-0017).
pub(crate) fn perform_action_tracked(
    world: &mut World,
    action: &CombatAction,
) -> Result<(Option<ActionOutcome>, TransitionFacts), CombatError> {
    validate_action(world, action)?;
    match *action {
        CombatAction::Stop { actor } => {
            world
                .combatants_mut()
                .get_mut(actor)
                .expect("validation checks the actor is a live combatant")
                .order = None;
            Ok((None, TransitionFacts::default()))
        }
        CombatAction::EndTurn { actor } => {
            let dead: Vec<EntityId> = world
                .combatants()
                .iter()
                .filter(|(_, state)| state.dead)
                .map(|(id, _)| id)
                .collect();
            for id in dead {
                world.timeline_mut().remove(id);
            }
            let popped = end_turn(world);
            debug_assert_eq!(popped.map(|(_, id)| id), Some(actor));
            let facts = advance_tracked(world);
            Ok((None, facts))
        }
        CombatAction::UseAbility {
            actor,
            ability,
            target,
        } => {
            let combat = world.combat().expect("validation checks the encounter");
            if combat.mode == EncounterMode::RealTime {
                // ADR-0029 T8: an RT admission stores the order; it
                // resolves nothing, spends nothing and draws nothing.
                let repeat = ability_entry(&combat.definition, ability)
                    .expect("validation checks the ability is listed")
                    .repeats_in_real_time;
                world
                    .combatants_mut()
                    .get_mut(actor)
                    .expect("validation checks the actor is a live combatant")
                    .order = Some(StandingOrder {
                    ability,
                    target,
                    repeat,
                });
                return Ok((None, TransitionFacts::default()));
            }
            let outcome = resolve_use(world, actor, ability, target);
            let (encounter, round, ends_turn) = {
                let combat = world.combat().expect("validation checks the encounter");
                let entry = ability_entry(&combat.definition, ability)
                    .expect("validation checks the ability is listed");
                (combat.definition.encounter, combat.round, entry.ends_turn)
            };
            let dead: Vec<EntityId> = world
                .combatants()
                .iter()
                .filter(|(_, state)| state.dead)
                .map(|(id, _)| id)
                .collect();
            for id in dead {
                world.timeline_mut().remove(id);
            }
            let opposition = opposition_stands(world);
            let mut facts = TransitionFacts::default();
            let actor_dead = !world.timeline().contains(actor);
            if !opposition {
                if world.timeline().contains(actor) {
                    let popped = end_turn(world);
                    debug_assert_eq!(popped.map(|(_, id)| id), Some(actor));
                }
                set_terminal(world);
                facts.encounter_ended = Some((encounter, round));
            } else if actor_dead {
                facts = advance_tracked(world);
            } else if ends_turn {
                let popped = end_turn(world);
                debug_assert_eq!(popped.map(|(_, id)| id), Some(actor));
                facts = advance_tracked(world);
            } else {
                let head = world.timeline().iter().next().map(|(_, id)| id);
                debug_assert_eq!(head, Some(actor));
                world
                    .combat_mut()
                    .as_mut()
                    .expect("the encounter is checked above")
                    .active = Some(actor);
            }

            Ok((Some(outcome), facts))
        }
    }
}

/// The resolution half of an accepted `UseAbility`: kernel resolution on
/// `combat.roll`, cost spend, damage with exactly-once `Died`, and effect
/// attachment on success (T138, ADR-0029 T6, T7).
///
/// Extracted unchanged from [`perform_action_tracked`] so that turn-based
/// and real-time execution share one resolution, cost, damage and effect
/// pipeline and one draw order. The caller must have validated the action
/// and owns everything after it: scheduling, order bookkeeping and advance.
pub(crate) fn resolve_use(
    world: &mut World,
    actor: EntityId,
    ability: Ulid,
    target: EntityId,
) -> ActionOutcome {
    let combat = world.combat().expect("validation checks the encounter");
    let definition = combat.definition.clone();
    let round = combat.round;
    let entry = ability_entry(&definition, ability)
        .expect("validation checks the ability is listed")
        .clone();
    if let AbilityDefense::TargetStat { stat } = &entry.defense {
        world.interners_mut().intern_stat(stat);
    }
    let scratch = world.interners().clone();
    let plan = action_plan(world, scratch, &entry, actor, target)
        .expect("validation checks the stat evaluation stage");
    let ActionPlan {
        pipeline,
        roll_tag,
        actor_stats,
        target_stats,
        actor_tags,
        target_tags,
        actor_mods,
        target_mods,
        against,
    } = plan;
    let request = ResolutionRequest {
        roll: RollRequest {
            actor,
            roll: RollSpec::Dice(entry.dice.clone()),
            bonus_target: roll_tag,
            natural_die: entry.natural_die,
            stream: COMBAT_ROLL_STREAM.to_owned(),
            tags: TagSet::new(),
        },
        target: Some(target),
        against,
        outcome_table: entry.outcome_table.id(),
    };
    let outcome = if actor == target {
        let view = QueryContext {
            entity: actor,
            stats: &actor_stats,
            tags: &actor_tags,
            modifiers: &actor_mods,
        };
        let mut entities = BTreeMap::new();
        entities.insert(actor, view);
        let context = ResolutionContext {
            pipeline: &pipeline,
            entities: &entities,
            outcome_table: &entry.outcome_table,
        };
        resolve(&request, &context, world.rng_mut())
            .expect("combat preflight guarantees resolution success")
    } else {
        let actor_view = QueryContext {
            entity: actor,
            stats: &actor_stats,
            tags: &actor_tags,
            modifiers: &actor_mods,
        };
        let target_view = QueryContext {
            entity: target,
            stats: &target_stats,
            tags: &target_tags,
            modifiers: &target_mods,
        };
        let mut entities = BTreeMap::new();
        entities.insert(actor, actor_view);
        entities.insert(target, target_view);
        let context = ResolutionContext {
            pipeline: &pipeline,
            entities: &entities,
            outcome_table: &entry.outcome_table,
        };
        resolve(&request, &context, world.rng_mut())
            .expect("combat preflight guarantees resolution success")
    };
    let damage = damage_for(&entry, outcome.decision.outcome, world.rng_mut());

    spend_costs(world, actor, &entry.costs).expect("affordability is checked above");
    let target_died = if damage > 0 {
        let target_state = world
            .combatants_mut()
            .get_mut(target)
            .expect("the target is a live combatant");
        target_state.health = target_state.health.saturating_sub(damage);
        if target_state.health == 0 {
            target_state.dead = true;
            true
        } else {
            false
        }
    } else {
        false
    };
    if target_died {
        let tick = world.tick();
        world
            .events_mut()
            .push(tick, SimEvent::Died { entity: target });
    }
    let success = matches!(
        outcome.decision.outcome,
        Outcome::Success | Outcome::CriticalSuccess
    );
    if success {
        if let Some(effect) = entry.effect {
            attach_effect(world, &definition, effect, actor, target, round);
        }
    }

    ActionOutcome {
        actor,
        target,
        ability,
        roll: outcome
            .actor
            .roll
            .expect("combat always rolls its dice expression"),
        margin: outcome.margin,
        outcome: outcome.decision.outcome,
        damage,
        target_died,
    }
}

/// The damage of one decided outcome (T137 B16): the first flat entry for
/// the outcome, or zero, plus the outcome's damage dice when authored. The
/// sum is taken in `i64` and clamped once into `0..=u32::MAX`; an outcome
/// without dice draws nothing.
fn damage_for(entry: &AbilityDefinition, outcome: Outcome, rng: &mut DeterministicRng) -> u32 {
    let flat = entry
        .damage
        .iter()
        .find(|(kind, _)| *kind == outcome)
        .map(|(_, amount)| *amount)
        .unwrap_or(0);
    let Some((_, dice)) = entry.damage_dice.iter().find(|(kind, _)| *kind == outcome) else {
        return flat;
    };
    let rolled = dice
        .evaluate(rng, COMBAT_ROLL_STREAM)
        .expect("the combat stream name is valid");
    let total = i64::from(flat) + i64::from(rolled.total);
    u32::try_from(total.clamp(0, i64::from(u32::MAX))).expect("clamped into u32")
}

/// Spends every pool cost after an accepted resolution.
fn spend_costs(
    world: &mut World,
    actor: EntityId,
    costs: &[(ResourcePoolId, u32)],
) -> Result<(), ()> {
    let combatant = world
        .combatants_mut()
        .get_mut(actor)
        .expect("the actor is a live combatant");
    for (pool, amount) in costs {
        if combatant.action_pool.id() == *pool {
            combatant.action_pool.spend(*amount).map_err(|_| ())?;
        } else {
            let entry = combatant
                .extra_pools
                .iter_mut()
                .find(|candidate| candidate.id() == *pool)
                .expect("cost pools resolve above");
            entry.spend(*amount).map_err(|_| ())?;
        }
    }
    Ok(())
}

/// Attaches one effect on success, refreshing any existing entry in place.
fn attach_effect(
    world: &mut World,
    definition: &CombatDefinition,
    effect: Ulid,
    actor: EntityId,
    target: EntityId,
    round: u32,
) {
    let Some(entry) = effect_entry(definition, effect) else {
        return;
    };
    let holder = match entry.aim {
        EffectAim::Slf => actor,
        EffectAim::Target => target,
    };
    let expires_round = round.saturating_add(entry.duration_rounds);
    let Some(combatant) = world.combatants_mut().get_mut(holder) else {
        return;
    };
    if let Some(existing) = combatant
        .attached
        .iter_mut()
        .find(|item| item.effect == effect)
    {
        existing.expires_round = expires_round;
    } else {
        combatant.attached.push(AttachedEffect {
            effect,
            expires_round,
        });
        combatant.attached.sort_by_key(|item| item.effect);
    }
}
