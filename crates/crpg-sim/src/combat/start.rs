//! Starting an encounter: the `start_encounter` family and the checks only starting uses (S1).

use std::collections::{BTreeMap, BTreeSet};

use crpg_core::{EntityId, Fx16_16, GenerationalArena, Ulid};
use crpg_data::{
    Ability as AuthoredAbility, CreaturePersistenceWire, EffectsOnExitWire, LateJoinWire,
    StatKindWire,
};
use crpg_rules::{
    DiceExpr, ModifierPipeline, NaturalEffect, NaturalRule, Outcome, OutcomeBand, OutcomeTable,
    OutcomeTableId, QueryContext, RefreshEvent, ResourcePool, ResourcePoolId, StackingPolicy,
    TagSet, MAX_TAGS,
};

use crate::creature::{CreatureState, Entrant};
use crate::movement::{build_mover, stop, write_mirror, Measure, TurnMovement};
use crate::timeline::InitiativeKey;
use crate::world::{EntityMeta, World};

use super::convert::{
    base_block, convert_formula, convert_refresh, int_definitions, map_outcome, map_policy,
    query_int, read_creature_stats, CreatureStats,
};
use super::definition::{
    AbilityDefense, AbilityDefinition, CombatDefinition, CombatState, DerivedStat, EffectAim,
    EffectDefinition, EffectModifier, EffectOp, EffectTarget, EffectsOnExit, EncounterClock,
    EncounterMode, EncounterSpec, EngageRule, InitiativeRule, Lifecycle, PoolTemplate,
    COMBAT_BONUS_MOD_TYPE, COMBAT_ROLL_STREAM, COMBAT_ROLL_TAG, DERIVED_PRECONDITION,
    MAX_COMBATANTS, MAX_COMBAT_STATS,
};
use super::entry::enter_combatant;
use super::error::CombatError;
use super::Combatant;

/// Initial-turn facts one encounter start actually published.
///
/// The incoming turn head with its round (always round zero), when the
/// timeline scheduled one (T020, ADR-0017).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct StartFacts {
    /// The initial turn head with its round, when scheduled.
    pub initial_turn: Option<(EntityId, u32)>,
}
/// Validates and publishes one encounter into `world`, all-or-nothing.
///
/// Every check below runs before any entity is spawned or any state is
/// published; any error leaves `world` unchanged (no entities, no combat,
/// empty timeline, empty events, unchanged RNG streams).
///
/// Check order (pinned): an already-active encounter; collection bounds; each
/// participant's placement, then single-area agreement, then each placement's
/// creature; per creature, per ruleset stat in authored order, presence,
/// wholeness, and health positivity with checked conversion (only base `Int`
/// stats are read; a base `Fixed` stat must be present, T137); the initiative
/// rule's dice and bonus names; the derived-stat preflight (`InvalidStatValue`
/// naming the derived stat); pool templates carried in order; per
/// ruleset-listed ability in authored order, the spec-map entry,
/// declared-attribute, dice, outcome-table, per-pool costs in template order,
/// defense (an `Opposed` defense's dice, then its bonus names), bonus-stat,
/// damage-dice, effect, and natural checks; global effect checks in
/// ascending effect order (reserved bonus type, then per modifier the policy
/// checks and the `Stat` target name); duplicate modifiers; policy conflicts;
/// the tag bound (`TooManyTags`); then, when the ruleset declares `movement`,
/// each participant's `InvalidPosition`, `InvalidSpeed` and `InvalidStep` in
/// authored order (T036 B-L4); then publication, whose first draws are the
/// rolled initiative keys. A spawned participant gets its mover at publication.
///
/// Data-owned preconditions (enforced at data read time, asserted here):
/// participants and the ruleset ability list are nonempty.
pub fn start_encounter(world: &mut World, spec: &EncounterSpec<'_>) -> Result<(), CombatError> {
    start_encounter_tracked(world, spec).map(|_| ())
}

/// Validates and publishes one encounter in the host-chosen `mode`
/// (ADR-0029 T11); otherwise identical to [`start_encounter`].
///
/// `RealTime` on a ruleset without `round_ticks` fails `ModeUnsupported`
/// after `EncounterActive` and before every other check, leaving `world`
/// unchanged. A real-time publication keys every combatant at `0`, holds no
/// active turn and refreshes no pool.
pub fn start_encounter_in_mode(
    world: &mut World,
    spec: &EncounterSpec<'_>,
    mode: EncounterMode,
) -> Result<(), CombatError> {
    start_encounter_in_mode_tracked(world, spec, mode).map(|_| ())
}

/// Validates and publishes one encounter into `world`, reporting the initial
/// turn the publication actually scheduled.
///
/// Crate-visible only: [`start_encounter`] delegates here and discards the
/// facts, so legacy emissions, bytes and signatures are unchanged; the
/// history wrapper consumes the facts to journal its initial `TurnStarted`
/// (T020, ADR-0017).
pub(crate) fn start_encounter_tracked(
    world: &mut World,
    spec: &EncounterSpec<'_>,
) -> Result<StartFacts, CombatError> {
    start_encounter_in_mode_tracked(world, spec, EncounterMode::TurnBased)
}

/// [`start_encounter_tracked`] in the host-chosen `mode` (ADR-0029 T11).
///
/// Crate-visible only. The turn-based wrapper above keeps its two-argument
/// signature because `src/history/tests.rs` holds a second caller.
pub(crate) fn start_encounter_in_mode_tracked(
    world: &mut World,
    spec: &EncounterSpec<'_>,
    mode: EncounterMode,
) -> Result<StartFacts, CombatError> {
    start_encounter_with_members_tracked(world, spec, mode, &[])
}

/// [`start_encounter_in_mode`] plus record-holding members (T139 D4, B21-B22).
///
/// Each member is an [`Entrant`]: a live entity holding a record, keyed by its
/// base initiative (plus, under an initiative rule, a draw after every
/// participant's). Members compete for the first turn as authored
/// participants do, are not spawned and enqueue nothing. An empty `members` is
/// exactly [`start_encounter_in_mode`].
///
/// The member checks run after every start check and S1-S3, in this order: M0
/// `TooManyParticipants` (`participants + members > MAX_COMBATANTS`); then, for
/// each member in slice order, M1 `AbsentActor` and M2 `AlreadyParticipant`;
/// then, for each member in slice order, M3 `NotCreature`, M4 `DeadActor`, M5
/// `RulesetMismatch`, M6 `PlacementInUse`, M7 `InvalidStatValue` and M8
/// `TooManyTags`; then S4 `NoEntrants`. Any failure leaves `world` unchanged.
pub fn start_encounter_with_members(
    world: &mut World,
    spec: &EncounterSpec<'_>,
    mode: EncounterMode,
    members: &[Entrant],
) -> Result<(), CombatError> {
    start_encounter_with_members_tracked(world, spec, mode, members).map(|_| ())
}

/// [`start_encounter_with_members`] reporting the initial turn the
/// publication scheduled; `start_encounter_in_mode_tracked` delegates here with
/// `&[]`.
pub(crate) fn start_encounter_with_members_tracked(
    world: &mut World,
    spec: &EncounterSpec<'_>,
    mode: EncounterMode,
    members: &[Entrant],
) -> Result<StartFacts, CombatError> {
    use CombatError::{
        DuplicateModifier, EncounterActive, InvalidCost, InvalidDice, InvalidEffect,
        InvalidNaturalDie, InvalidOutcomeTable, InvalidStatValue, MissingCreature, MissingEffect,
        MissingPlacement, MissingPool, MissingStat, MixedArea, PolicyConflict, TooManyParticipants,
        TooManyStats, TooManyTags, UnknownAbility,
    };

    let encounter = spec.encounter;
    let ruleset = spec.ruleset;

    if world.combat().is_some() {
        return Err(EncounterActive);
    }
    if mode == EncounterMode::RealTime && ruleset.round_ticks.is_none() {
        return Err(CombatError::ModeUnsupported);
    }
    if encounter.participants.len() > MAX_COMBATANTS {
        return Err(TooManyParticipants);
    }
    if ruleset.stats.len() > MAX_COMBAT_STATS {
        return Err(TooManyStats);
    }
    if encounter.participants.is_empty() {
        panic!("encounter participants are validated nonempty by data read-time checks");
    }
    if ruleset.abilities.is_empty() {
        panic!("ruleset abilities are validated nonempty by data read-time checks");
    }
    if ruleset.round_ticks == Some(0) {
        panic!("ruleset round_ticks is validated nonzero by data read-time checks");
    }
    if ruleset.round_ticks.is_some() {
        for ability_id in &ruleset.abilities {
            if let Some(ability) = spec.abilities.get(ability_id) {
                if ability.recovery_ticks == Some(0) {
                    panic!("ability recovery_ticks is validated nonzero by data read-time checks");
                }
            }
        }
    }
    // T137 B3, B4: the base usable stats and the derived `Int` formulas.
    let int_names: BTreeSet<&str> = ruleset
        .stats
        .iter()
        .filter(|declaration| matches!(declaration.kind, StatKindWire::Int))
        .map(|declaration| declaration.name.as_str())
        .collect();
    let mut derived: Vec<DerivedStat> = Vec::new();
    for declaration in &ruleset.stats {
        if let (StatKindWire::Int, Some(formula)) = (&declaration.kind, &declaration.derived) {
            derived.push(DerivedStat {
                name: declaration.name.clone(),
                formula: convert_formula(formula, &int_names),
            });
        }
    }
    let attribute_names: Vec<String> = ruleset
        .stats
        .iter()
        .filter(|declaration| {
            matches!(declaration.kind, StatKindWire::Int)
                && declaration.derived.is_none()
                && declaration.name != ruleset.health_stat
        })
        .map(|declaration| declaration.name.clone())
        .collect();
    let usable = |name: &str| {
        attribute_names.iter().any(|entry| entry == name)
            || derived.iter().any(|entry| entry.name == name)
    };
    let clock = ruleset.round_ticks.map(|round_ticks| EncounterClock {
        round_ticks,
        elapsed: 0,
    });

    let mut areas = Vec::with_capacity(encounter.participants.len());
    let mut placements = Vec::with_capacity(encounter.participants.len());
    for participant in &encounter.participants {
        let resolved = spec
            .placements
            .get(&participant.placement)
            .ok_or(MissingPlacement {
                placement: participant.placement,
            })?;
        areas.push(resolved.area);
        placements.push((participant, resolved));
    }
    let first_area = areas[0];
    for area in areas.iter().skip(1) {
        if *area != first_area {
            return Err(MixedArea {
                area_a: first_area,
                area_b: *area,
            });
        }
    }
    if let Some(expected) = world.area() {
        if expected != first_area {
            return Err(CombatError::AreaMismatch {
                expected,
                found: first_area,
            });
        }
    }

    struct Pending {
        placement: Ulid,
        initiative: i32,
        attributes: Vec<(String, i32)>,
        health: u32,
        tags: Vec<String>,
        fixed: Vec<(String, Fx16_16)>,
        faction: Option<Ulid>,
    }

    let mut pending = Vec::with_capacity(encounter.participants.len());
    for (participant, resolved) in &placements {
        let creature = spec
            .creatures
            .get(&resolved.placement.prefab)
            .ok_or(MissingCreature {
                prefab: resolved.placement.prefab,
            })?;
        let CreatureStats {
            attributes,
            health,
            tags,
            fixed,
        } = read_creature_stats(ruleset, creature)?;
        pending.push(Pending {
            placement: resolved.placement.id,
            initiative: participant.initiative,
            attributes,
            health,
            tags,
            fixed,
            faction: creature.faction,
        });
    }

    // T137 B17 checks: the initiative rule's dice, then each bonus name.
    let initiative_rule = match &ruleset.initiative {
        Some(wire) => {
            let dice: DiceExpr = wire.dice.parse().map_err(|_| InvalidDice)?;
            for name in &wire.bonus_stats {
                if !usable(name) {
                    return Err(MissingStat { stat: name.clone() });
                }
            }
            Some(InitiativeRule {
                dice,
                bonus_stats: wire.bonus_stats.clone(),
            })
        }
        None => None,
    };

    if !derived.is_empty() {
        let mut scratch = world.interners().clone();
        let definitions = int_definitions(
            &ruleset.health_stat,
            &attribute_names,
            &derived,
            &mut scratch,
        );
        let pipeline = ModifierPipeline::new(definitions, BTreeMap::new())
            .unwrap_or_else(|_| panic!("{DERIVED_PRECONDITION}"));
        let mut probe_arena: GenerationalArena<()> = GenerationalArena::new();
        let probe = probe_arena.insert(());
        let no_tags = TagSet::new();
        for member in &pending {
            let block = base_block(
                &ruleset.health_stat,
                member.health,
                &member.attributes,
                &mut scratch,
            );
            let context = QueryContext {
                entity: probe,
                stats: &block,
                tags: &no_tags,
                modifiers: &[],
            };
            for stat in &derived {
                if query_int(&pipeline, probe, &stat.name, &scratch, &context).is_none() {
                    return Err(InvalidStatValue {
                        stat: stat.name.clone(),
                    });
                }
            }
        }
    }

    if ruleset.pools.is_empty() {
        panic!("ruleset pools are validated nonempty by data read-time checks");
    }
    let mut templates = Vec::with_capacity(ruleset.pools.len());
    for template in &ruleset.pools {
        templates.push(PoolTemplate {
            id: template.id,
            max: template.max,
            refresh: convert_refresh(template.refresh),
        });
    }
    let template_index = |pool: Ulid| templates.iter().position(|entry| entry.id == pool);
    let template_max = |pool: Ulid| {
        templates
            .iter()
            .find(|entry| entry.id == pool)
            .map(|entry| entry.max)
    };

    struct ValidatedAbility<'a> {
        id: Ulid,
        authored: &'a AuthoredAbility,
        dice: DiceExpr,
        table: OutcomeTable,
        costs: Vec<(ResourcePoolId, u32)>,
        opposed: Option<DiceExpr>,
        damage_dice: Vec<(Outcome, DiceExpr)>,
    }

    let mut validated: Vec<ValidatedAbility<'_>> = Vec::with_capacity(ruleset.abilities.len());
    for ability_id in &ruleset.abilities {
        let ability = spec.abilities.get(ability_id).ok_or(UnknownAbility {
            ability: *ability_id,
        })?;
        if !ruleset
            .attributes
            .iter()
            .any(|name| name == &ability.attribute)
            || !usable(&ability.attribute)
        {
            return Err(MissingStat {
                stat: ability.attribute.clone(),
            });
        }
        let dice: DiceExpr = ability.dice.parse().map_err(|_| InvalidDice)?;
        let authored = spec
            .outcome_tables
            .get(&ability.outcome_table)
            .ok_or(InvalidOutcomeTable)?;
        let bands = authored
            .bands
            .iter()
            .map(|band| OutcomeBand {
                min_margin: band.min_margin,
                outcome: map_outcome(band.outcome),
            })
            .collect();
        let natural_rules = authored
            .natural_rules
            .iter()
            .map(|rule| NaturalRule {
                face: rule.face,
                effect: match rule.effect {
                    crpg_data::NaturalEffectWire::Shift(steps) => NaturalEffect::Shift(steps),
                    crpg_data::NaturalEffectWire::Override(outcome) => {
                        NaturalEffect::Override(map_outcome(outcome))
                    }
                },
            })
            .collect();
        let table = OutcomeTable::new(OutcomeTableId(authored.id), bands, natural_rules)
            .map_err(|_| InvalidOutcomeTable)?;
        let mut costs = Vec::new();
        if ability.cost > 0 {
            costs.push((ResourcePoolId(templates[0].id), ability.cost));
        }
        let mut ordered_extra: Vec<(usize, Ulid, u32)> =
            Vec::with_capacity(ability.extra_costs.len());
        for entry in &ability.extra_costs {
            match template_index(entry.pool) {
                Some(index) => ordered_extra.push((index, entry.pool, entry.amount)),
                None => {
                    return Err(MissingPool { pool: entry.pool });
                }
            }
        }
        ordered_extra.sort_by_key(|(index, _, _)| *index);
        for (_, pool, amount) in ordered_extra {
            costs.push((ResourcePoolId(pool), amount));
        }
        if costs.is_empty() {
            return Err(InvalidCost {
                cost: 0,
                max: templates[0].max,
            });
        }
        for (pool, amount) in &costs {
            let max = template_max(pool.0).expect("cost pools resolve above");
            if *amount == 0 || *amount > max {
                return Err(InvalidCost { cost: *amount, max });
            }
        }
        let mut opposed = None;
        match &ability.defense {
            crpg_data::DefenseWire::TargetStat { stat }
            | crpg_data::DefenseWire::ActorStat { stat } => {
                if !usable(stat) {
                    return Err(MissingStat { stat: stat.clone() });
                }
            }
            crpg_data::DefenseWire::Opposed { dice, bonus_stats } => {
                opposed = Some(dice.parse::<DiceExpr>().map_err(|_| InvalidDice)?);
                for name in bonus_stats {
                    if !usable(name) {
                        return Err(MissingStat { stat: name.clone() });
                    }
                }
            }
            crpg_data::DefenseWire::ActorAttribute | crpg_data::DefenseWire::Constant(_) => {}
        }
        for name in ability.bonus_stats.iter().flatten() {
            if !usable(name) {
                return Err(MissingStat { stat: name.clone() });
            }
        }
        let mut damage_dice = Vec::new();
        for entry in &ability.damage {
            if let Some(text) = &entry.dice {
                let parsed: DiceExpr = text.parse().map_err(|_| InvalidDice)?;
                damage_dice.push((map_outcome(entry.outcome), parsed));
            }
        }
        if let Some(effect) = ability.effect {
            if !spec.effects.contains_key(&effect) {
                return Err(MissingEffect { effect });
            }
        }
        if let Some(index) = ability.natural_die {
            if index >= dice.count() {
                return Err(InvalidNaturalDie { index });
            }
        }
        validated.push(ValidatedAbility {
            id: *ability_id,
            authored: ability,
            dice,
            table,
            costs,
            opposed,
            damage_dice,
        });
    }

    let mut referenced: Vec<Ulid> = Vec::new();
    for entry in &validated {
        if let Some(effect) = entry.authored.effect {
            if !referenced.contains(&effect) {
                referenced.push(effect);
            }
        }
    }
    referenced.sort();
    let carries_bonus_stats = validated.iter().any(|entry| {
        entry
            .authored
            .bonus_stats
            .as_ref()
            .is_some_and(|names| !names.is_empty())
            || matches!(
                &entry.authored.defense,
                crpg_data::DefenseWire::Opposed { bonus_stats, .. } if !bonus_stats.is_empty()
            )
    });
    for effect in &referenced {
        let authored = spec
            .effects
            .get(effect)
            .expect("effect references resolve above");
        if authored.duration_rounds == 0
            || authored.modifiers.is_empty()
            || authored.mod_type.is_empty()
        {
            return Err(InvalidEffect { effect: *effect });
        }
        if carries_bonus_stats && authored.mod_type == COMBAT_BONUS_MOD_TYPE {
            return Err(InvalidEffect { effect: *effect });
        }
        let policy = map_policy(authored.policy);
        for modifier in &authored.modifiers {
            let nameless = modifier.name.is_none();
            let is_set = matches!(modifier.op, crpg_data::EffectOpWire::Set);
            if is_set && matches!(policy, StackingPolicy::HighestBonusWorstPenalty) {
                return Err(InvalidEffect { effect: *effect });
            }
            if nameless && matches!(policy, StackingPolicy::HighestPriorityPerName) {
                return Err(InvalidEffect { effect: *effect });
            }
            if let crpg_data::EffectTargetWire::Stat { stat } = &modifier.target {
                if !usable(stat) {
                    return Err(MissingStat { stat: stat.clone() });
                }
            }
        }
    }
    {
        let mut ordered_ids: Vec<Ulid> = Vec::new();
        for effect in &referenced {
            let authored = spec
                .effects
                .get(effect)
                .expect("effect references resolve above");
            for modifier in &authored.modifiers {
                ordered_ids.push(modifier.id);
            }
        }
        ordered_ids.sort();
        let mut duplicate: Option<Ulid> = None;
        for pair in ordered_ids.windows(2) {
            if pair[0] == pair[1] {
                duplicate = Some(pair[0]);
                break;
            }
        }
        if let Some(id) = duplicate {
            return Err(DuplicateModifier { id });
        }
    }
    {
        let mut by_type: BTreeMap<&str, StackingPolicy> = BTreeMap::new();
        let mut conflicts: Vec<String> = Vec::new();
        for effect in &referenced {
            let authored = spec
                .effects
                .get(effect)
                .expect("effect references resolve above");
            let policy = map_policy(authored.policy);
            match by_type.get(authored.mod_type.as_str()) {
                None => {
                    by_type.insert(authored.mod_type.as_str(), policy);
                }
                Some(kept) if *kept != policy => {
                    if !conflicts.contains(&authored.mod_type) {
                        conflicts.push(authored.mod_type.clone());
                    }
                }
                Some(_) => {}
            }
        }
        conflicts.sort();
        if let Some(mod_type) = conflicts.into_iter().next() {
            return Err(PolicyConflict { mod_type });
        }
    }

    // T137 B20, T139 D5: every combatant carries its creature's tags; the
    // bound holds with or without grants.
    let mut granted: BTreeSet<&str> = BTreeSet::new();
    for effect in &referenced {
        if let Some(grants) = spec
            .effects
            .get(effect)
            .and_then(|item| item.grants.as_ref())
        {
            granted.extend(grants.iter().map(String::as_str));
        }
    }
    for member in &pending {
        let mut union = granted.clone();
        union.extend(member.tags.iter().map(String::as_str));
        if union.len() > MAX_TAGS {
            return Err(TooManyTags);
        }
    }

    let mut abilities: Vec<AbilityDefinition> = Vec::with_capacity(validated.len());
    for entry in &validated {
        let defense = match &entry.authored.defense {
            crpg_data::DefenseWire::ActorAttribute => AbilityDefense::ActorAttribute,
            crpg_data::DefenseWire::TargetStat { stat } => {
                AbilityDefense::TargetStat { stat: stat.clone() }
            }
            crpg_data::DefenseWire::Constant(value) => AbilityDefense::Constant(*value),
            crpg_data::DefenseWire::ActorStat { stat } => {
                AbilityDefense::ActorStat { stat: stat.clone() }
            }
            crpg_data::DefenseWire::Opposed { bonus_stats, .. } => AbilityDefense::Opposed {
                dice: entry
                    .opposed
                    .clone()
                    .expect("an opposed defense parses its dice above"),
                bonus_stats: bonus_stats.clone(),
            },
        };
        let damage = entry
            .authored
            .damage
            .iter()
            .map(|item| (map_outcome(item.outcome), item.amount))
            .collect();
        abilities.push(AbilityDefinition {
            ability: entry.id,
            dice: entry.dice.clone(),
            attribute: entry.authored.attribute.clone(),
            defense,
            outcome_table: entry.table.clone(),
            damage,
            costs: entry.costs.clone(),
            ends_turn: entry.authored.ends_turn,
            effect: entry.authored.effect,
            natural_die: entry.authored.natural_die,
            requires_target: entry.authored.requires_target,
            allow_self_target: entry.authored.allow_self_target,
            recovery_ticks: if clock.is_some() {
                entry.authored.recovery_ticks
            } else {
                None
            },
            repeats_in_real_time: clock.is_some()
                && entry.authored.repeats_in_real_time.unwrap_or(false),
            bonus_stats: entry.authored.bonus_stats.clone().unwrap_or_default(),
            damage_dice: entry.damage_dice.clone(),
            range: entry.authored.range,
        });
    }
    abilities.sort_by_key(|entry| entry.ability);
    let mut effects: Vec<EffectDefinition> = Vec::with_capacity(referenced.len());
    for effect in &referenced {
        let authored = spec
            .effects
            .get(effect)
            .expect("effect references resolve above");
        let modifiers = authored
            .modifiers
            .iter()
            .map(|item| EffectModifier {
                id: item.id,
                target: match &item.target {
                    crpg_data::EffectTargetWire::Roll => EffectTarget::Roll,
                    crpg_data::EffectTargetWire::Dc => EffectTarget::Dc,
                    crpg_data::EffectTargetWire::Stat { stat } => {
                        EffectTarget::Stat { stat: stat.clone() }
                    }
                },
                op: match item.op {
                    crpg_data::EffectOpWire::Add => EffectOp::Add,
                    crpg_data::EffectOpWire::Set => EffectOp::Set,
                },
                value: item.value,
                priority: item.priority,
                name: item.name.clone(),
            })
            .collect();
        effects.push(EffectDefinition {
            effect: authored.id,
            aim: match authored.aim {
                crpg_data::EffectAimWire::Slf => EffectAim::Slf,
                crpg_data::EffectAimWire::Target => EffectAim::Target,
            },
            mod_type: authored.mod_type.clone(),
            policy: map_policy(authored.policy),
            modifiers,
            duration_rounds: authored.duration_rounds,
            grants: authored.grants.clone().unwrap_or_default(),
        });
    }
    effects.sort_by_key(|entry| entry.effect);

    let first_id = ruleset.abilities[0];
    let first = validated
        .iter()
        .find(|entry| entry.id == first_id)
        .expect("the first-listed ability validates above");
    let primary = &templates[0];
    let first_damage = first
        .authored
        .damage
        .iter()
        .map(|item| (map_outcome(item.outcome), item.amount))
        .collect();
    // T036c B-C2: the turn-based movement rules; checked after the movers below.
    let turn_movement = ruleset.movement.as_deref().map(|movement| TurnMovement {
        measure: match movement.measure {
            None | Some(crpg_data::MeasureWire::Euclidean) => Measure::Euclidean,
        },
        pool: movement.turn.pool,
        step_cost: movement.turn.step_cost,
    });
    // T157c S-C1: one arm per data variant, so a new kind cannot compile
    // until it is resolved. The distance is checked after S4 below.
    let engage: Vec<EngageRule> = encounter
        .engage
        .as_deref()
        .unwrap_or_default()
        .iter()
        .map(|trigger| match trigger {
            crpg_data::EngageTriggerWire::Proximity { distance } => EngageRule::Proximity {
                distance: *distance,
            },
        })
        .collect();
    let definition = CombatDefinition {
        encounter: encounter.id,
        ruleset: ruleset.id,
        ability: first.id,
        dice: first.dice.clone(),
        attribute: first.authored.attribute.clone(),
        health_stat: ruleset.health_stat.clone(),
        attribute_names,
        damage: first_damage,
        cost: first.authored.cost,
        requires_target: first.authored.requires_target,
        allow_self_target: first.authored.allow_self_target,
        outcome_table: first.table.clone(),
        pool_id: primary.id,
        pool_max: primary.max,
        pool_refresh: primary.refresh,
        abilities,
        pools: templates,
        effects,
        derived,
        initiative: initiative_rule,
        movement: turn_movement,
        engage,
    };

    // T139 B11: the lifecycle rules this encounter runs under.
    let lifecycle = Lifecycle {
        respawns: encounter.respawns == Some(true)
            || ruleset.creature_persistence == Some(CreaturePersistenceWire::Registered),
        effects_on_exit: match ruleset.effects_on_exit {
            None | Some(EffectsOnExitWire::Suspend) => EffectsOnExit::Suspend,
            Some(EffectsOnExitWire::Strip) => EffectsOnExit::Strip,
            Some(EffectsOnExitWire::StripAtRelease) => EffectsOnExit::StripAtRelease,
        },
        join_after_active: ruleset.late_join == Some(LateJoinWire::AfterActive),
    };

    // T036 B-L4: each authored participant's mover, in authored order, after
    // the lifecycle and before the resolution loop so every existing check
    // still wins. Nothing here mutates the world.
    let mut movers = Vec::with_capacity(pending.len());
    for (member, (_, resolved)) in pending.iter().zip(&placements) {
        movers.push(build_mover(ruleset, resolved.placement, &member.fixed)?);
    }
    // T036c B-C2: the movement pool is a template and a step costs something.
    if let Some(movement) = &definition.movement {
        let Some(template) = definition
            .pools
            .iter()
            .find(|template| template.id == movement.pool)
        else {
            return Err(MissingPool {
                pool: movement.pool,
            });
        };
        if movement.step_cost == 0 {
            return Err(InvalidCost {
                cost: 0,
                max: template.max,
            });
        }
    }

    // T139 B13: each participant spawns, enters from its record, or is
    // skipped. Nothing here mutates the world.
    let mut sources: Vec<Source> = Vec::with_capacity(pending.len());
    for member in pending.iter_mut() {
        if lifecycle.respawns {
            sources.push(Source::Spawn);
            continue;
        }
        let found = world
            .creatures()
            .iter()
            .find(|(_, record)| record.placement == member.placement);
        let Some((entity, record)) = found else {
            sources.push(Source::Spawn);
            continue;
        };
        if record.dead() {
            sources.push(Source::Skip);
            continue;
        }
        check_entry(world, &definition, &granted, entity, record)?;
        member.health = record.health;
        member.attributes = record.attributes.clone();
        sources.push(Source::Enter(entity));
    }
    // T139 B21: the member checks, after every start check and S1-S3.
    // M0.
    if pending.len() + members.len() > MAX_COMBATANTS {
        return Err(TooManyParticipants);
    }
    // M1 and M2 run over every member before any record is read, so that a
    // second listing of a bare entity fails M2, not M3 (E2's pair).
    for (position, entrant) in members.iter().enumerate() {
        if !world.contains(entrant.entity) {
            return Err(CombatError::AbsentActor {
                actor: entrant.entity,
            });
        }
        if members[..position]
            .iter()
            .any(|earlier| earlier.entity == entrant.entity)
        {
            return Err(CombatError::AlreadyParticipant {
                entity: entrant.entity,
            });
        }
    }
    let mut seats: Vec<MemberSeat> = Vec::with_capacity(members.len());
    for entrant in members {
        let entity = entrant.entity;
        // M3.
        let Some(record) = world.creatures().get(entity) else {
            return Err(CombatError::NotCreature { entity });
        };
        // M4.
        if record.dead() {
            return Err(CombatError::DeadActor { actor: entity });
        }
        // M5.
        check_ruleset(&definition, entity, record)?;
        // M6.
        let placement = record.placement;
        if pending.iter().any(|item| item.placement == placement)
            || seats.iter().any(|seat| seat.placement == placement)
        {
            return Err(CombatError::PlacementInUse { placement });
        }
        // M7, M8.
        check_stats_and_tags(world, &definition, &granted, record)?;
        seats.push(MemberSeat {
            entity,
            placement,
            initiative: entrant.initiative,
            health: record.health,
            attributes: record.attributes.clone(),
        });
    }
    // S4.
    if members.is_empty() && sources.iter().all(|source| matches!(source, Source::Skip)) {
        return Err(CombatError::NoEntrants);
    }
    // T157c S-C1: the engagement distances, after every existing start check.
    if !definition.engage.iter().all(EngageRule::is_valid) {
        return Err(CombatError::InvalidEngage);
    }

    // T137 B17: roll each participant's key in authored order, after every
    // check and before the spawn loop. A skipped participant draws nothing.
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
        for (member, source) in pending.iter_mut().zip(&sources) {
            if matches!(source, Source::Skip) {
                continue;
            }
            let block = base_block(
                &definition.health_stat,
                member.health,
                &member.attributes,
                &mut scratch,
            );
            let context = QueryContext {
                entity: probe,
                stats: &block,
                tags: &no_tags,
                modifiers: &[],
            };
            let mut bonus: i32 = 0;
            for name in &rule.bonus_stats {
                let value = query_int(&pipeline, probe, name, &scratch, &context)
                    .expect("the start preflight guarantees the stat evaluates");
                bonus = bonus.saturating_add(value);
            }
            let rolled = rule
                .dice
                .evaluate(world.rng_mut(), COMBAT_ROLL_STREAM)
                .expect("the combat stream name is valid");
            member.initiative = rolled
                .total
                .saturating_add(bonus)
                .saturating_add(member.initiative);
        }
        // T139 B25: member keys draw after every participant's, in slice
        // order, from the member's record.
        for seat in seats.iter_mut() {
            let block = base_block(
                &definition.health_stat,
                seat.health,
                &seat.attributes,
                &mut scratch,
            );
            let context = QueryContext {
                entity: probe,
                stats: &block,
                tags: &no_tags,
                modifiers: &[],
            };
            let mut bonus: i32 = 0;
            for name in &rule.bonus_stats {
                let value = query_int(&pipeline, probe, name, &scratch, &context)
                    .expect("the member checks guarantee the stat evaluates");
                bonus = bonus.saturating_add(value);
            }
            let rolled = rule
                .dice
                .evaluate(world.rng_mut(), COMBAT_ROLL_STREAM)
                .expect("the combat stream name is valid");
            seat.initiative = rolled
                .total
                .saturating_add(bonus)
                .saturating_add(seat.initiative);
        }
    }

    for ((member, source), mover) in pending.into_iter().zip(sources).zip(movers) {
        let id = match source {
            Source::Skip => continue,
            Source::Enter(entity) => {
                let record = world
                    .creatures_mut()
                    .remove(entity)
                    .expect("the resolution above found this record");
                let entered = enter_combatant(&definition, record, 0, member.initiative);
                world.combatants_mut().insert(entity, entered);
                let key = match mode {
                    EncounterMode::TurnBased => member.initiative,
                    EncounterMode::RealTime => 0,
                };
                world.timeline_mut().insert(InitiativeKey(key), entity);
                continue;
            }
            Source::Spawn => world.spawn(EntityMeta {}),
        };
        let mut extra = Vec::new();
        for template in definition.pools.iter().skip(1) {
            let pool = ResourcePool::new(
                ResourcePoolId(template.id),
                template.max,
                template.max,
                template.refresh,
            )
            .expect("pool templates carry validated data values");
            extra.push(pool);
        }
        let pool = ResourcePool::new(
            ResourcePoolId(definition.pool_id),
            definition.pool_max,
            definition.pool_max,
            definition.pool_refresh,
        )
        .expect("the pool template carries validated data values");
        world.combatants_mut().insert(
            id,
            Combatant {
                placement: member.placement,
                initiative: member.initiative,
                attributes: member.attributes,
                health: member.health,
                max_health: member.health,
                dead: false,
                action_pool: pool,
                extra_pools: extra,
                attached: Vec::new(),
                order: None,
                tags: member.tags,
                fixed: member.fixed,
                entered: false,
                faction: member.faction,
            },
        );
        let key = match mode {
            EncounterMode::TurnBased => member.initiative,
            EncounterMode::RealTime => 0,
        };
        world.timeline_mut().insert(InitiativeKey(key), id);
        // T036 B-L4: only a spawned participant gets a new mover.
        if let Some(mover) = mover {
            write_mirror(world, id, &mover);
            world.movers_mut().insert(id, mover);
        }
    }
    // T139 B22: members enter after the participants, in slice order, at
    // round zero. They are not spawned and enqueue nothing.
    for seat in seats {
        let record = world
            .creatures_mut()
            .remove(seat.entity)
            .expect("the member checks found this record");
        let entered = enter_combatant(&definition, record, 0, seat.initiative);
        world.combatants_mut().insert(seat.entity, entered);
        let key = match mode {
            EncounterMode::TurnBased => seat.initiative,
            EncounterMode::RealTime => 0,
        };
        world.timeline_mut().insert(InitiativeKey(key), seat.entity);
    }
    world.interners_mut().intern_tag(COMBAT_ROLL_TAG);
    let active = match mode {
        EncounterMode::TurnBased => world.timeline().iter().next().map(|(_, id)| id),
        EncounterMode::RealTime => None,
    };
    if let Some(head) = active {
        let combatant = world
            .combatants_mut()
            .get_mut(head)
            .expect("scheduled entities are combatants");
        combatant.action_pool.refresh(RefreshEvent::TurnStart);
        for pool in combatant.extra_pools.iter_mut() {
            pool.refresh(RefreshEvent::TurnStart);
        }
    }
    *world.combat_mut() = Some(CombatState {
        definition,
        round: 0,
        active,
        mode,
        clock,
        pending_mode: None,
        lifecycle,
        pending_joins: Vec::new(),
    });
    // T036 B-T2: a turn-based start stops every combatant; an RT start, none.
    if mode == EncounterMode::TurnBased {
        let ids: Vec<EntityId> = world.combatants().iter().map(|(id, _)| id).collect();
        for id in ids {
            stop(world, id);
        }
    }
    Ok(StartFacts {
        initial_turn: active.map(|actor| (actor, 0)),
    })
}

/// Where one authored participant's combatant comes from (T139 B13).
enum Source {
    /// A fresh entity built from the prefab.
    Spawn,
    /// The live entity holding the participant's alive record.
    Enter(EntityId),
    /// The participant's record is dead, so it is not an entrant.
    Skip,
}

/// Evaluates the definition's derived stats on one base block, naming the
/// first that fails (T139 S2); `None` when all evaluate or none is derived.
fn derived_failure(
    world: &World,
    definition: &CombatDefinition,
    health: u32,
    attributes: &[(String, i32)],
) -> Option<String> {
    if definition.derived.is_empty() {
        return None;
    }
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
    let block = base_block(&definition.health_stat, health, attributes, &mut scratch);
    let context = QueryContext {
        entity: probe,
        stats: &block,
        tags: &no_tags,
        modifiers: &[],
    };
    definition
        .derived
        .iter()
        .find(|stat| query_int(&pipeline, probe, &stat.name, &scratch, &context).is_none())
        .map(|stat| stat.name.clone())
}

/// One member's validated seat in the start (T139 B21): its record's values
/// the key draw and the publication read.
struct MemberSeat {
    /// The member's entity.
    entity: EntityId,
    /// The record's placement, for M6.
    placement: Ulid,
    /// The base key, then the drawn key (B25).
    initiative: i32,
    /// The record's health, for the initiative bonus.
    health: u32,
    /// The record's attributes, for the initiative bonus.
    attributes: Vec<(String, i32)>,
}

/// The entry checks of one alive record against the definition (T139 S1-S3):
/// `RulesetMismatch`, `InvalidStatValue`, then `TooManyTags`.
fn check_entry(
    world: &World,
    definition: &CombatDefinition,
    granted: &BTreeSet<&str>,
    entity: EntityId,
    record: &CreatureState,
) -> Result<(), CombatError> {
    check_ruleset(definition, entity, record)?;
    check_stats_and_tags(world, definition, granted, record)
}

/// S1 and M5: the record's ruleset, attribute names and pools agree with the
/// definition's.
pub(super) fn check_ruleset(
    definition: &CombatDefinition,
    entity: EntityId,
    record: &CreatureState,
) -> Result<(), CombatError> {
    let names_agree = record.attributes.len() == definition.attribute_names.len()
        && record
            .attributes
            .iter()
            .zip(&definition.attribute_names)
            .all(|((name, _), declared)| name == declared);
    let pools_agree = record.pools.len() == definition.pools.len()
        && record
            .pools
            .iter()
            .zip(&definition.pools)
            .all(|(pool, template)| {
                pool.id().0 == template.id
                    && pool.max() == template.max
                    && pool.refresh_trigger() == template.refresh
            });
    if record.ruleset != definition.ruleset || !names_agree || !pools_agree {
        return Err(CombatError::RulesetMismatch { entity });
    }
    Ok(())
}

/// S2 then S3 (M7 then M8): the derived-stat preflight on the record's
/// values, then the tag bound against the definition's grants.
pub(super) fn check_stats_and_tags(
    world: &World,
    definition: &CombatDefinition,
    granted: &BTreeSet<&str>,
    record: &CreatureState,
) -> Result<(), CombatError> {
    if let Some(stat) = derived_failure(world, definition, record.health, &record.attributes) {
        return Err(CombatError::InvalidStatValue { stat });
    }
    let mut union = granted.clone();
    union.extend(record.tags.iter().map(String::as_str));
    if union.len() > MAX_TAGS {
        return Err(CombatError::TooManyTags);
    }
    Ok(())
}
