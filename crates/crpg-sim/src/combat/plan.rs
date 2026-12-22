//! Action planning, admission and the legal-action query (S1).

use std::collections::BTreeMap;

use crpg_core::{EntityId, Interners, Ulid};
use crpg_rules::{
    Against, ModTypeId, Modifier, ModifierPipeline, QueryContext, RollRequest, RollSpec, RollTag,
    StackingPolicy, StatBlock, TagSet,
};

use crate::movement::{within_range, Measure};
use crate::world::World;

use super::convert::{base_block, int_definitions, query_int};
use super::definition::{
    live_sides, AbilityDefense, AbilityDefinition, CombatAction, CombatDefinition, EncounterMode,
    COMBAT_BONUS_MOD_TYPE, COMBAT_ROLL_STREAM, COMBAT_ROLL_TAG, MAX_LEGAL_ACTIONS,
};
use super::error::{CombatError, LegalActionsError};
use super::view::{ability_entry, bonus_modifiers, combatant_tags, pool_balance, view_modifiers};
use super::Folds;

/// The pipeline, views and defence one action resolves with (T137 B15).
///
/// Built from a scratch interner, so no handle in it reaches the world.
/// Shared by the validation stage and by execution, which cannot disagree.
pub(crate) struct ActionPlan {
    pub(crate) pipeline: ModifierPipeline,
    pub(crate) roll_tag: RollTag,
    pub(crate) actor_stats: StatBlock,
    pub(crate) target_stats: StatBlock,
    /// The actor's tag projection (T137 B19).
    pub(crate) actor_tags: TagSet,
    /// The target's tag projection.
    pub(crate) target_tags: TagSet,
    /// The actor's modifiers; the one combined view when self-targeted.
    pub(crate) actor_mods: Vec<Modifier>,
    /// The target's modifiers; empty when self-targeted.
    pub(crate) target_mods: Vec<Modifier>,
    pub(crate) against: Against,
}

/// Builds one action's plan, querying in the B15 order: the defence-side
/// stat, the actor's bonus stats, then an `Opposed` defence's bonus stats on
/// the target. The first failed query is
/// `StatEvaluation` naming that stat. Reads the world, writes nothing.
pub(crate) fn action_plan(
    world: &World,
    mut scratch: Interners,
    entry: &AbilityDefinition,
    actor: EntityId,
    target: EntityId,
) -> Result<ActionPlan, CombatError> {
    let combat = world.combat().expect("validation checks the encounter");
    let definition = &combat.definition;
    let round = combat.round;
    let combatants = world.combatants();
    let actor_state = combatants
        .get(actor)
        .expect("validation checks the actor is a live combatant");
    let target_state = combatants
        .get(target)
        .expect("validation checks the target is a live combatant");
    let roll_tag = RollTag(
        world
            .interners()
            .tag(COMBAT_ROLL_TAG)
            .expect("the roll tag is interned at encounter start"),
    );
    let definitions = int_definitions(
        &definition.health_stat,
        &definition.attribute_names,
        &definition.derived,
        &mut scratch,
    );
    let mut policies: BTreeMap<ModTypeId, StackingPolicy> = BTreeMap::new();
    for effect in &definition.effects {
        policies.insert(ModTypeId(effect.mod_type.clone()), effect.policy);
    }
    let opposing_bonus: &[String] = match &entry.defense {
        AbilityDefense::Opposed { bonus_stats, .. } => bonus_stats,
        _ => &[],
    };
    if !entry.bonus_stats.is_empty() || !opposing_bonus.is_empty() {
        policies.insert(
            ModTypeId(COMBAT_BONUS_MOD_TYPE.to_owned()),
            StackingPolicy::StackAll,
        );
    }
    let pipeline = ModifierPipeline::new(definitions, policies)
        .expect("combat preflight guarantees pipeline success");
    let actor_stats = base_block(
        &definition.health_stat,
        actor_state.health,
        &actor_state.attributes,
        &mut scratch,
    );
    let target_stats = base_block(
        &definition.health_stat,
        target_state.health,
        &target_state.attributes,
        &mut scratch,
    );
    let self_targeted = actor == target;
    let actor_tags = combatant_tags(definition, actor_state, round, &mut scratch);
    let target_tags = if self_targeted {
        actor_tags.clone()
    } else {
        combatant_tags(definition, target_state, round, &mut scratch)
    };
    let actor_folds = Folds {
        roll: true,
        dc: self_targeted || matches!(entry.defense, AbilityDefense::ActorStat { .. }),
    };
    let mut actor_mods = view_modifiers(
        definition,
        actor_state,
        round,
        roll_tag,
        &mut scratch,
        actor_folds,
    );
    let mut target_mods = if self_targeted {
        Vec::new()
    } else {
        view_modifiers(
            definition,
            target_state,
            round,
            roll_tag,
            &mut scratch,
            Folds {
                roll: matches!(entry.defense, AbilityDefense::Opposed { .. }),
                dc: true,
            },
        )
    };
    let fail = |stat: &str| CombatError::StatEvaluation {
        stat: stat.to_owned(),
    };
    let actor_context = QueryContext {
        entity: actor,
        stats: &actor_stats,
        tags: &actor_tags,
        modifiers: &actor_mods,
    };
    let target_context = if self_targeted {
        QueryContext {
            entity: target,
            stats: &actor_stats,
            tags: &actor_tags,
            modifiers: &actor_mods,
        }
    } else {
        QueryContext {
            entity: target,
            stats: &target_stats,
            tags: &target_tags,
            modifiers: &target_mods,
        }
    };
    let against = match &entry.defense {
        AbilityDefense::ActorAttribute => {
            let value = query_int(&pipeline, actor, &entry.attribute, &scratch, &actor_context)
                .ok_or_else(|| fail(&entry.attribute))?;
            Against::Dc {
                value,
                owner: target,
                modifier_target: roll_tag,
            }
        }
        AbilityDefense::TargetStat { stat } => {
            query_int(&pipeline, target, stat, &scratch, &target_context)
                .ok_or_else(|| fail(stat))?;
            Against::Stat {
                entity: target,
                stat: scratch
                    .stat(stat)
                    .expect("the defense stat is interned with the definitions"),
                modifier_target: roll_tag,
            }
        }
        AbilityDefense::Constant(value) => Against::Dc {
            value: *value,
            owner: target,
            modifier_target: roll_tag,
        },
        AbilityDefense::ActorStat { stat } => {
            query_int(&pipeline, actor, stat, &scratch, &actor_context)
                .ok_or_else(|| fail(stat))?;
            Against::Stat {
                entity: actor,
                stat: scratch
                    .stat(stat)
                    .expect("the defense stat is interned with the definitions"),
                modifier_target: roll_tag,
            }
        }
        AbilityDefense::Opposed { dice, .. } => Against::Opposed(RollRequest {
            actor: target,
            roll: RollSpec::Dice(dice.clone()),
            bonus_target: roll_tag,
            natural_die: None,
            stream: COMBAT_ROLL_STREAM.to_owned(),
            tags: TagSet::new(),
        }),
    };
    let mut bonus_values = Vec::with_capacity(entry.bonus_stats.len());
    for name in &entry.bonus_stats {
        let value = query_int(&pipeline, actor, name, &scratch, &actor_context)
            .ok_or_else(|| fail(name))?;
        bonus_values.push(value);
    }
    let mut opposing_values = Vec::with_capacity(opposing_bonus.len());
    for name in opposing_bonus {
        let value = query_int(&pipeline, target, name, &scratch, &target_context)
            .ok_or_else(|| fail(name))?;
        opposing_values.push(value);
    }
    let synthetic = bonus_modifiers(entry.ability, &bonus_values, roll_tag, &actor_mods);
    actor_mods.extend(synthetic);
    if self_targeted {
        // One view: the opposing list takes the next ids after the actor's.
        let opposing = bonus_modifiers(entry.ability, &opposing_values, roll_tag, &actor_mods);
        actor_mods.extend(opposing);
    } else {
        let opposing = bonus_modifiers(entry.ability, &opposing_values, roll_tag, &target_mods);
        target_mods.extend(opposing);
    }
    Ok(ActionPlan {
        pipeline,
        roll_tag,
        actor_stats,
        target_stats,
        actor_tags,
        target_tags,
        actor_mods,
        target_mods,
        against,
    })
}

/// Checks one action against the authoritative admission rules without
/// mutating anything (T028, ADR-0018).
///
/// This is the single pre-mutation validation path: [`perform_action`] runs
/// it first, and [`legal_actions`] filters candidates through it, so the two
/// can never disagree. The pinned precedence is unchanged. `UseAbility`:
/// `NoEncounter`; live nonparticipant actor; live nonparticipant target;
/// `AbsentActor`; `AbsentTarget`; `DeadActor`; `DeadTarget`; `OutOfTurn`;
/// `UnknownAbility`; `SelfTarget`; then per-pool affordability in template
/// order (checked sums, `ValueOverflow`/`InsufficientAction`, T019); the
/// derived-stat evaluation; then the range stage (`OutOfRange`, ADR-0036
/// X2).
/// `EndTurn`: `NoEncounter`; live nonparticipant actor; `AbsentActor`;
/// `DeadActor`; `OutOfTurn`. Validation stops before interning, creating RNG
/// streams, resolving, spending, or advancing. `Ok` is not a lease: state can
/// change before execution, which always revalidates.
///
/// In a real-time encounter (T138, ADR-0029 T8) only the turn stage changes:
/// `UseAbility` and `Stop` meet the terminal gate (`OutOfTurn` with no
/// active, fewer than two living sides) where turn-based play checks the head,
/// `EndTurn` fails `WrongMode`, and `Stop` in turn-based play fails
/// `WrongMode`. `Stop` checks `NoEncounter`; live nonparticipant actor;
/// `AbsentActor`; `DeadActor`; then the mode stage.
///
/// This is [`admit`] with [`Admission::Execute`], the one legality source.
pub fn validate_action(world: &World, action: &CombatAction) -> Result<(), CombatError> {
    admit(world, action, Admission::Execute)
}

/// Which admission stages run (T143 B2). Crate-private.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Admission {
    /// Every stage: what execution and enumeration use.
    Execute,
    /// The preview's planning scope: no turn or affordability stage.
    Plan,
}

/// The one legality source; [`validate_action`] is `admit(…, Execute)`.
///
/// `Plan` differs in exactly two places, both for `UseAbility`: the turn
/// stage becomes the terminal gate (fewer than two living sides is `OutOfTurn` with
/// no active) in both modes, and the affordability loops are skipped.
pub(crate) fn admit(
    world: &World,
    action: &CombatAction,
    admission: Admission,
) -> Result<(), CombatError> {
    use CombatError::{
        AbsentActor, AbsentTarget, DeadActor, DeadTarget, InsufficientAction, NoEncounter,
        NotParticipant, OutOfTurn, SelfTarget, UnknownAbility, ValueOverflow, WrongMode,
    };

    let combat = world.combat().ok_or(NoEncounter)?;
    let combatants = world.combatants();
    match *action {
        CombatAction::Stop { actor } => {
            if world.contains(actor) && !combatants.contains(actor) {
                return Err(NotParticipant { entity: actor });
            }
            if !world.contains(actor) {
                return Err(AbsentActor { actor });
            }
            let actor_state = combatants
                .get(actor)
                .expect("the actor is a live combatant");
            if actor_state.dead {
                return Err(DeadActor { actor });
            }
            match combat.mode {
                EncounterMode::TurnBased => Err(WrongMode {
                    mode: EncounterMode::TurnBased,
                }),
                EncounterMode::RealTime => {
                    if live_sides(world) < 2 {
                        return Err(OutOfTurn {
                            actor,
                            active: None,
                        });
                    }
                    Ok(())
                }
            }
        }
        CombatAction::EndTurn { actor } => {
            if world.contains(actor) && !combatants.contains(actor) {
                return Err(NotParticipant { entity: actor });
            }
            if !world.contains(actor) {
                return Err(AbsentActor { actor });
            }
            let actor_state = combatants
                .get(actor)
                .expect("the actor is a live combatant");
            if actor_state.dead {
                return Err(DeadActor { actor });
            }
            if combat.mode == EncounterMode::RealTime {
                return Err(WrongMode {
                    mode: EncounterMode::RealTime,
                });
            }
            if combat.active != Some(actor) {
                return Err(OutOfTurn {
                    actor,
                    active: combat.active,
                });
            }
            Ok(())
        }
        CombatAction::UseAbility {
            actor,
            ability,
            target,
        } => {
            let definition = &combat.definition;
            if world.contains(actor) && !combatants.contains(actor) {
                return Err(NotParticipant { entity: actor });
            }
            if world.contains(target) && !combatants.contains(target) {
                return Err(NotParticipant { entity: target });
            }
            if !world.contains(actor) {
                return Err(AbsentActor { actor });
            }
            if !world.contains(target) {
                return Err(AbsentTarget { target });
            }
            let actor_state = combatants
                .get(actor)
                .expect("the actor is a live combatant");
            let target_state = combatants
                .get(target)
                .expect("the target is a live combatant");
            if actor_state.dead {
                return Err(DeadActor { actor });
            }
            if target_state.dead {
                return Err(DeadTarget { target });
            }
            match (admission, combat.mode) {
                (Admission::Execute, EncounterMode::TurnBased) => {
                    if combat.active != Some(actor) {
                        return Err(OutOfTurn {
                            actor,
                            active: combat.active,
                        });
                    }
                }
                (Admission::Execute, EncounterMode::RealTime) | (Admission::Plan, _) => {
                    if live_sides(world) < 2 {
                        return Err(OutOfTurn {
                            actor,
                            active: None,
                        });
                    }
                }
            }
            let Some(entry) = ability_entry(definition, ability) else {
                return Err(UnknownAbility { ability });
            };
            if target == actor && !entry.allow_self_target {
                return Err(SelfTarget);
            }
            if admission == Admission::Execute {
                for template in &definition.pools {
                    let mut total: u32 = 0;
                    let mut present = false;
                    for (pool, amount) in &entry.costs {
                        if pool.0 == template.id {
                            present = true;
                            total = total.checked_add(*amount).ok_or(ValueOverflow)?;
                        }
                    }
                    if !present {
                        continue;
                    }
                    let current = pool_balance(actor_state, template.id).unwrap_or(0);
                    if current < total {
                        return Err(InsufficientAction {
                            pool: template.id,
                            cost: total,
                            current,
                        });
                    }
                }
                let mut unknown: Vec<Ulid> = Vec::new();
                for (pool, _) in &entry.costs {
                    if definition.pools.iter().any(|item| item.id == pool.0) {
                        continue;
                    }
                    if !unknown.contains(&pool.0) {
                        unknown.push(pool.0);
                    }
                }
                for pool_id in unknown {
                    let mut summed: u32 = 0;
                    for (other, amount) in &entry.costs {
                        if other.0 == pool_id {
                            summed = summed.checked_add(*amount).ok_or(ValueOverflow)?;
                        }
                    }
                    let current = pool_balance(actor_state, pool_id).unwrap_or(0);
                    if current < summed {
                        return Err(InsufficientAction {
                            pool: pool_id,
                            cost: summed,
                            current,
                        });
                    }
                }
            }
            // T137 B15: a derived formula can fail mid-fight (a zero
            // divisor), so the last stage runs the action's stat queries.
            if !definition.derived.is_empty() {
                action_plan(world, world.interners().clone(), entry, actor, target)?;
            }
            range_stage(world, definition, entry, actor, target)
        }
    }
}

/// X2, the last admission stage (ADR-0036): an ability with a range needs a
/// mover on both sides and a measured distance within it. Reads only fixed
/// positions, interns nothing, draws nothing and changes nothing.
fn range_stage(
    world: &World,
    definition: &CombatDefinition,
    entry: &AbilityDefinition,
    actor: EntityId,
    target: EntityId,
) -> Result<(), CombatError> {
    let Some(range) = entry.range else {
        return Ok(());
    };
    let measure = definition
        .movement
        .map_or(Measure::Euclidean, |m| m.measure);
    let (Some(from), Some(to)) = (world.movers().get(actor), world.movers().get(target)) else {
        return Err(CombatError::OutOfRange);
    };
    if within_range(measure, range, from.position(), to.position()) {
        Ok(())
    } else {
        Err(CombatError::OutOfRange)
    }
}
/// Enumerates every action `actor` could currently execute, read-only
/// (T028, ADR-0018).
///
/// `EndTurn { actor }` is validated first; its failure is returned as
/// [`LegalActionsError::Actor`]. Otherwise every listed ability in ascending
/// ULID order is paired with every current combatant in ascending
/// [`EntityId`] order, and exactly the `UseAbility` candidates accepted by
/// [`validate_action`] are kept (a candidate's own failure, `ValueOverflow`
/// included, only excludes that candidate); `EndTurn` comes last. Every
/// `UseAbility` names a live combatant target, whatever the ability's
/// `requires_target` flag; `allow_self_target` alone governs self-targets.
/// A target beyond the ability's range (or without a mover) fails the last
/// admission stage, `OutOfRange`, and is therefore omitted (ADR-0036 X2).
///
/// In a real-time encounter (T138, ADR-0029 T8) `Stop { actor }` takes the
/// place of `EndTurn { actor }` at both ends: it is validated first and it
/// closes the list, and `EndTurn` is never listed.
///
/// The result is bounded by [`MAX_LEGAL_ACTIONS`], `EndTurn` included: the
/// query fails as a whole with `TooManyOptions` rather than truncating. The
/// bound limits output size, not running time. Options confer no
/// authorization and go stale when state changes; execution revalidates.
pub fn legal_actions(
    world: &World,
    actor: EntityId,
) -> Result<Vec<CombatAction>, LegalActionsError> {
    let real_time = world
        .combat()
        .is_some_and(|state| state.mode == EncounterMode::RealTime);
    let closing = if real_time {
        CombatAction::Stop { actor }
    } else {
        CombatAction::EndTurn { actor }
    };
    validate_action(world, &closing).map_err(LegalActionsError::Actor)?;
    let combat = world
        .combat()
        .expect("the closing action's validation checks the encounter");
    let mut abilities: Vec<Ulid> = combat
        .definition
        .abilities
        .iter()
        .map(|entry| entry.ability)
        .collect();
    abilities.sort_unstable();
    abilities.dedup();
    let mut targets: Vec<EntityId> = world.combatants().iter().map(|(id, _)| id).collect();
    targets.sort_unstable();

    let mut options: Vec<CombatAction> = Vec::new();
    let mut push = |option: CombatAction| {
        if options.len() == MAX_LEGAL_ACTIONS {
            return Err(LegalActionsError::TooManyOptions {
                limit: MAX_LEGAL_ACTIONS,
            });
        }
        options.push(option);
        Ok(())
    };
    for &ability in &abilities {
        for &target in &targets {
            let candidate = CombatAction::UseAbility {
                actor,
                ability,
                target,
            };
            if validate_action(world, &candidate).is_ok() {
                push(candidate)?;
            }
        }
    }
    push(closing)?;
    Ok(options)
}
