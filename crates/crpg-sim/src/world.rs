//! The simulation skeleton: [`World`] and [`EntityMeta`].
//!
//! `World` owns one loaded area's worth of state: the entity arena (identity,
//! inherited from `crpg-core` with all five arena invariants), one component
//! store per engine component type, the timeline container, the live event
//! queue, the deterministic RNG, and the tick counter. Systems are ordinary
//! functions over `&mut World` called in a fixed hand-written order — but
//! that order, and the `tick` function that runs it, belong to T008, not
//! here. This module builds the data structure and its spawn/despawn/query
//! surface; it advances nothing.
//!
//! Serde covers the skeleton plus the T016b combat layer (E014):
//! entities, stores, timeline, event queue, RNG, tick, combatants,
//! encounter state, and the issuing interner. Stat references in combat
//! state persist as symbolic strings through the explicit conversion the
//! adapter performs — never a derived `Serialize` on a map with `StatId`
//! keys. If a struct in this module ever holds an interned handle, that
//! struct does not derive serde; it converts.
//!
//! Loading is validated: component and timeline ids must address live
//! entities, duplicate timeline entities are rejected alongside the
//! [`Timeline`](crate::Timeline) guard, and encounter state must agree
//! with its combatant store (no dangling combatants, no encounter without
//! combatants or vice versa, no dangling active turn). Combat saves carry
//! the full coherence check (T016e): the interned roll tag, definition
//! attribute/cost declarations, per-combatant health/dead/maximum agreement
//! with pool/attribute/placement identity, and active/timeline scheduling
//! against live non-dead combatants.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crpg_core::{DeterministicRng, EntityId, EventQueue, GenerationalArena, Interners, Tick, Ulid};

use crate::combat::{
    int_definitions, AbilityDefense, CombatState, Combatant, EffectTarget, EncounterMode,
    TransitionFacts, COMBAT_BONUS_MOD_TYPE, COMBAT_ROLL_TAG, RT_CLOCK_MAX,
};
use crate::continuation::{ContinuationError, OpenDialogue, QuestProgress, ScriptContinuation};
use crate::creature::CreatureState;
use crate::event::SimEvent;
use crate::movement::{load_failure, Mover, NavRevision};
use crate::operation::{Store, StoreSet};
use crate::store::ComponentStore;
use crate::timeline::{InitiativeKey, Timeline};
use crate::transform::Transform;

/// Per-entity metadata: reserved for now.
///
/// The arena needs a value type per slot, and the spec sketch names this one,
/// but no consumer exists yet — no areas, no persistence, no authority model
/// — so any fields would be fiction a later task has to contradict. It is
/// passed explicitly at [`spawn`](World::spawn) so the call signature is
/// already stable for the day areas give it fields.
///
/// Deliberately a *braced* empty struct rather than a unit struct: the arena
/// stores slots as `Option<T>`, and in JSON a unit struct serializes as
/// `null` — indistinguishable from `None`. Every occupied slot would load as
/// vacant and the arena guard would reject its own save as corrupt (which is
/// exactly how this was found). `{}` and `null` stay distinct.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntityMeta {}

/// One loaded area's simulation state.
///
/// Areas simulate independently (spec §2.4): cross-area effects travel
/// through a message queue on the `Campaign` object, which does not exist
/// yet. Likewise single-player runs this same struct in-process (spec §2.1);
/// there is no second world type for it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct World {
    entities: GenerationalArena<EntityMeta>,
    transforms: ComponentStore<Transform>,
    timeline: Timeline,
    events: EventQueue<SimEvent>,
    rng: DeterministicRng,
    tick: Tick,
    /// Authoritative per-combatant encounter state (T016b, ADR-0013).
    ///
    /// Absent (empty) in non-combat worlds, so those serialize
    /// byte-identically to the T007/T008a skeleton. This is a
    /// compatibility shape, not a hash exclusion: when combat is active
    /// every field hashes.
    #[serde(default, skip_serializing_if = "ComponentStore::is_empty")]
    combatants: ComponentStore<Combatant>,
    /// Encounter-level state; `None` when no encounter is active.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    combat: Option<CombatState>,
    /// The issuing interner (T016b, ADR-0013).
    ///
    /// Persists as its ordered string list, so no interned handle is ever
    /// serialized (E014). Empty in worlds that never started an encounter.
    #[serde(default, skip_serializing_if = "interners_empty")]
    interners: Interners,
    /// The authored area this world simulates (T027a, ADR-0020).
    ///
    /// Immutable after construction; `None` for legacy unbound worlds, which
    /// omit the field and serialize byte-identically. An absence
    /// compatibility shape, not a hash exclusion: a present area hashes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    area: Option<Ulid>,
    /// Persistent out-of-encounter creature state (T139 D1). Absent (empty)
    /// in worlds that hold no record, so those serialize byte-identically;
    /// a compatibility shape, not a hash exclusion.
    #[serde(default, skip_serializing_if = "ComponentStore::is_empty")]
    creatures: ComponentStore<CreatureState>,
    /// Authoritative movement state (T036, ADR-0036 M1). Absent (empty) in
    /// worlds without a mover, so those serialize byte-identically; a
    /// compatibility shape, not a hash exclusion.
    #[serde(default, skip_serializing_if = "ComponentStore::is_empty")]
    movers: ComponentStore<Mover>,
    /// The bound navmesh revision routes are validated against (T036); absent
    /// until the host binds one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    nav: Option<NavRevision>,
    /// Running graphs paused in `Wait` (T052). Skipped when empty; a
    /// compatibility shape, not a hash exclusion.
    #[serde(default, skip_serializing_if = "ComponentStore::is_empty")]
    continuations: ComponentStore<ScriptContinuation>,
    /// Open dialogues by participant (T052). Skipped when empty.
    #[serde(default, skip_serializing_if = "ComponentStore::is_empty")]
    dialogues: ComponentStore<OpenDialogue>,
    /// Quest states, strictly ascending by quest (T052). Skipped when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    quests: Vec<QuestProgress>,
}

/// Reports whether an interner holds no strings in either namespace.
fn interners_empty(interners: &Interners) -> bool {
    interners.stats().is_empty() && interners.tags().is_empty()
}

/// Serialized shape of [`World`], in field order. Deserialization goes
/// through this shape and then validates cross-field invariants before
/// constructing a `World`, so persisted state cannot introduce dangling
/// component or timeline references.
#[derive(Deserialize)]
struct WorldRepr {
    entities: GenerationalArena<EntityMeta>,
    transforms: ComponentStore<Transform>,
    timeline: Timeline,
    events: EventQueue<SimEvent>,
    rng: DeterministicRng,
    tick: Tick,
    #[serde(default = "ComponentStore::new")]
    combatants: ComponentStore<Combatant>,
    #[serde(default)]
    combat: Option<CombatState>,
    #[serde(default)]
    interners: Interners,
    #[serde(default)]
    area: Option<Ulid>,
    #[serde(default = "ComponentStore::new")]
    creatures: ComponentStore<CreatureState>,
    #[serde(default = "ComponentStore::new")]
    movers: ComponentStore<Mover>,
    #[serde(default)]
    nav: Option<NavRevision>,
    #[serde(default = "ComponentStore::new")]
    continuations: ComponentStore<ScriptContinuation>,
    #[serde(default = "ComponentStore::new")]
    dialogues: ComponentStore<OpenDialogue>,
    #[serde(default)]
    quests: Vec<QuestProgress>,
}

impl<'de> Deserialize<'de> for World {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let repr = WorldRepr::deserialize(deserializer)?;
        for (id, _) in repr.transforms.iter() {
            if !repr.entities.contains(id) {
                return Err(serde::de::Error::custom(format!(
                    "dangling transform for non-live {id:?}"
                )));
            }
        }
        for (id, _) in repr.combatants.iter() {
            if !repr.entities.contains(id) {
                return Err(serde::de::Error::custom(format!(
                    "dangling combatant for non-live {id:?}"
                )));
            }
        }
        for (_, id) in repr.timeline.iter() {
            if !repr.entities.contains(id) {
                return Err(serde::de::Error::custom(format!(
                    "dangling timeline entry for non-live {id:?}"
                )));
            }
        }
        // T139 K1-K12: the creature store is coherent.
        for (id, _) in repr.creatures.iter() {
            if !repr.entities.contains(id) {
                return Err(serde::de::Error::custom(format!(
                    "dangling creature for non-live {id:?}"
                )));
            }
        }
        for (id, _) in repr.creatures.iter() {
            if repr.combatants.contains(id) {
                return Err(serde::de::Error::custom("creature state for a combatant"));
            }
        }
        {
            let mut placements = BTreeSet::new();
            for (_, record) in repr.creatures.iter() {
                if record.max_health() == 0 {
                    return Err(serde::de::Error::custom(
                        "creature with a nonpositive maximum",
                    ));
                }
                if record.health() > record.max_health() {
                    return Err(serde::de::Error::custom(
                        "creature health exceeds its maximum",
                    ));
                }
                if record.pools().is_empty() {
                    return Err(serde::de::Error::custom("creature declares no pools"));
                }
                {
                    let mut seen = BTreeSet::new();
                    for pool in record.pools() {
                        if !seen.insert(pool.id()) {
                            return Err(serde::de::Error::custom(
                                "creature declares a duplicate pool",
                            ));
                        }
                    }
                }
                {
                    let mut seen = BTreeSet::new();
                    let names = record
                        .attributes()
                        .iter()
                        .map(|(name, _)| name)
                        .chain(record.fixed().iter().map(|(name, _)| name));
                    for name in names {
                        if !seen.insert(name) {
                            return Err(serde::de::Error::custom("creature stats repeat a name"));
                        }
                    }
                }
                if record
                    .suspended()
                    .windows(2)
                    .any(|pair| pair[0].effect >= pair[1].effect)
                {
                    return Err(serde::de::Error::custom(
                        "creature attachments break ascending order",
                    ));
                }
                if record
                    .suspended()
                    .iter()
                    .any(|entry| entry.remaining_rounds == 0)
                {
                    return Err(serde::de::Error::custom(
                        "creature attachment carries no remaining rounds",
                    ));
                }
                if !placements.insert(record.placement()) {
                    return Err(serde::de::Error::custom(
                        "creatures share a placement identity",
                    ));
                }
                if record.tags().windows(2).any(|pair| pair[0] >= pair[1]) {
                    return Err(serde::de::Error::custom(
                        "creature tags break ascending order",
                    ));
                }
                if record.tags().len() > crpg_rules::MAX_TAGS {
                    return Err(serde::de::Error::custom("creature tags exceed their bound"));
                }
            }
        }
        // T036 L1-L12: the mover store is coherent, in store order.
        for (id, mover) in repr.movers.iter() {
            if !repr.entities.contains(id) {
                return Err(serde::de::Error::custom(format!(
                    "dangling mover for non-live {id:?}"
                )));
            }
            if let Some(text) = load_failure(mover, repr.transforms.get(id), repr.nav) {
                return Err(serde::de::Error::custom(text));
            }
        }
        match &repr.combat {
            Some(state) => {
                if repr.combatants.is_empty() {
                    return Err(serde::de::Error::custom(
                        "encounter state with an empty combatant store",
                    ));
                }
                if let Some(active) = state.active {
                    if !repr.entities.contains(active) || !repr.combatants.contains(active) {
                        return Err(serde::de::Error::custom(format!(
                            "dangling active turn entity {active:?}"
                        )));
                    }
                }
                // Combat coherence (T016e): the controller expects the
                // interned roll tag, the declared checked attribute, fitting
                // costs, and scheduled live combatants, so a save breaking
                // any of them fails here instead of publishing a World that
                // panics or deadlocks on its next action.
                if repr.interners.tag(COMBAT_ROLL_TAG).is_none() {
                    return Err(serde::de::Error::custom(
                        "combat encounter without its interned roll tag",
                    ));
                }
                let definition = &state.definition;
                // T137 B23: the usable stat names are the base attributes
                // plus the derived names.
                let usable = |name: &String| {
                    definition.attribute_names.contains(name)
                        || definition.derived.iter().any(|entry| entry.name == *name)
                };
                if definition.attribute_names.is_empty() && definition.derived.is_empty() {
                    return Err(serde::de::Error::custom(
                        "combat definition declares no attributes",
                    ));
                }
                {
                    let mut seen = BTreeSet::new();
                    for name in &definition.attribute_names {
                        if !seen.insert(name) {
                            return Err(serde::de::Error::custom(
                                "combat definition declares a duplicate attribute",
                            ));
                        }
                    }
                }
                if !usable(&definition.attribute) {
                    return Err(serde::de::Error::custom(
                        "combat definition names an undeclared checked attribute",
                    ));
                }
                if definition.health_stat.is_empty()
                    || definition.attribute_names.contains(&definition.health_stat)
                {
                    return Err(serde::de::Error::custom(
                        "combat definition misdeclares its health stat",
                    ));
                }
                // L1: a derived name is nonempty, unique, and neither the
                // health stat nor an attribute.
                {
                    let mut seen = BTreeSet::new();
                    for entry in &definition.derived {
                        if entry.name.is_empty()
                            || entry.name == definition.health_stat
                            || definition.attribute_names.contains(&entry.name)
                            || !seen.insert(&entry.name)
                        {
                            return Err(serde::de::Error::custom(
                                "combat derived stat is misdeclared",
                            ));
                        }
                    }
                }
                // L2: the kernel accepts the derived formulas.
                {
                    let mut fresh = Interners::new();
                    let definitions = int_definitions(
                        &definition.health_stat,
                        &definition.attribute_names,
                        &definition.derived,
                        &mut fresh,
                    );
                    if crpg_rules::ModifierPipeline::new(definitions, BTreeMap::new()).is_err() {
                        return Err(serde::de::Error::custom(
                            "combat derived stats fail their kernel validation",
                        ));
                    }
                }
                if let Some(rule) = &definition.initiative {
                    if rule.bonus_stats.iter().any(|name| !usable(name)) {
                        return Err(serde::de::Error::custom(
                            "combat bonus stat names no declared int stat",
                        ));
                    }
                }
                if definition.pools.is_empty() {
                    return Err(serde::de::Error::custom(
                        "combat definition declares no pools",
                    ));
                }
                if definition.abilities.is_empty() {
                    return Err(serde::de::Error::custom(
                        "combat definition declares no abilities",
                    ));
                }
                {
                    let mut seen = BTreeSet::new();
                    for template in &definition.pools {
                        if !seen.insert(template.id) {
                            return Err(serde::de::Error::custom(
                                "combat definition declares a duplicate pool",
                            ));
                        }
                    }
                }
                if let Some(movement) = &definition.movement {
                    if !definition
                        .pools
                        .iter()
                        .any(|template| template.id == movement.pool)
                    {
                        return Err(serde::de::Error::custom(
                            "combat movement pool outside its pools",
                        ));
                    }
                    if movement.step_cost == 0 {
                        return Err(serde::de::Error::custom(
                            "combat movement step cost is zero",
                        ));
                    }
                }
                for pair in definition.abilities.windows(2) {
                    if pair[0].ability >= pair[1].ability {
                        return Err(serde::de::Error::custom(
                            "combat definition abilities break ascending order",
                        ));
                    }
                }
                for pair in definition.effects.windows(2) {
                    if pair[0].effect >= pair[1].effect {
                        return Err(serde::de::Error::custom(
                            "combat definition effects break ascending order",
                        ));
                    }
                }
                if definition.pool_id != definition.pools[0].id
                    || definition.pool_max != definition.pools[0].max
                    || definition.pool_refresh != definition.pools[0].refresh
                {
                    return Err(serde::de::Error::custom(
                        "combat definition primary pool disagrees with its templates",
                    ));
                }
                if definition.cost > definition.pool_max {
                    return Err(serde::de::Error::custom(
                        "combat definition cost exceeds its pool maximum",
                    ));
                }
                {
                    let Some(first) = definition
                        .abilities
                        .iter()
                        .find(|entry| entry.ability == definition.ability)
                    else {
                        return Err(serde::de::Error::custom(
                            "combat definition legacy ability outside its abilities",
                        ));
                    };
                    if first.dice != definition.dice
                        || first.attribute != definition.attribute
                        || first.damage != definition.damage
                        || first.requires_target != definition.requires_target
                        || first.allow_self_target != definition.allow_self_target
                        || first.outcome_table != definition.outcome_table
                    {
                        return Err(serde::de::Error::custom(
                            "combat definition legacy ability disagrees with its abilities",
                        ));
                    }
                    let primary_cost = first
                        .costs
                        .iter()
                        .find(|(pool, _)| pool.0 == definition.pool_id)
                        .map(|(_, amount)| *amount)
                        .unwrap_or(0);
                    if primary_cost != definition.cost {
                        return Err(serde::de::Error::custom(
                            "combat definition legacy cost disagrees with its abilities",
                        ));
                    }
                }
                for ability in &definition.abilities {
                    if !usable(&ability.attribute) {
                        return Err(serde::de::Error::custom(
                            "combat ability names an undeclared checked attribute",
                        ));
                    }
                    if ability.bonus_stats.iter().any(|name| !usable(name)) {
                        return Err(serde::de::Error::custom(
                            "combat bonus stat names no declared int stat",
                        ));
                    }
                    if ability.costs.is_empty() {
                        return Err(serde::de::Error::custom("combat ability declares no costs"));
                    }
                    for (pool, amount) in &ability.costs {
                        let Some(template) =
                            definition.pools.iter().find(|entry| entry.id == pool.0)
                        else {
                            return Err(serde::de::Error::custom(
                                "combat ability costs draw outside its pools",
                            ));
                        };
                        if *amount == 0 || *amount > template.max {
                            return Err(serde::de::Error::custom(
                                "combat ability cost exceeds its pool maximum",
                            ));
                        }
                    }
                    if let AbilityDefense::TargetStat { stat }
                    | AbilityDefense::ActorStat { stat } = &ability.defense
                    {
                        if *stat == definition.health_stat || !usable(stat) {
                            return Err(serde::de::Error::custom(
                                "combat ability names an undeclared defense stat",
                            ));
                        }
                    }
                    if let AbilityDefense::Opposed { bonus_stats, .. } = &ability.defense {
                        if bonus_stats.iter().any(|name| !usable(name)) {
                            return Err(serde::de::Error::custom(
                                "combat bonus stat names no declared int stat",
                            ));
                        }
                    }
                    if let Some(effect) = ability.effect {
                        if !definition
                            .effects
                            .iter()
                            .any(|entry| entry.effect == effect)
                        {
                            return Err(serde::de::Error::custom(
                                "combat ability effect resolves outside its effects",
                            ));
                        }
                    }
                    if let Some(index) = ability.natural_die {
                        if index >= ability.dice.count() {
                            return Err(serde::de::Error::custom(
                                "combat ability natural selector names no drawn die",
                            ));
                        }
                    }
                }
                for effect in &definition.effects {
                    if effect.duration_rounds == 0
                        || effect.modifiers.is_empty()
                        || effect.mod_type.is_empty()
                    {
                        return Err(serde::de::Error::custom(
                            "combat effect carries an empty shape",
                        ));
                    }
                    if effect.mod_type == COMBAT_BONUS_MOD_TYPE
                        && definition
                            .abilities
                            .iter()
                            .any(|ability| !ability.bonus_stats.is_empty())
                    {
                        return Err(serde::de::Error::custom(
                            "combat effect uses the reserved bonus modifier type",
                        ));
                    }
                    for modifier in &effect.modifiers {
                        if let EffectTarget::Stat { stat } = &modifier.target {
                            if !usable(stat) {
                                return Err(serde::de::Error::custom(
                                    "combat effect stat target names no declared int stat",
                                ));
                            }
                        }
                        let nameless = modifier.name.is_none();
                        let is_set = matches!(modifier.op, crate::combat::EffectOp::Set);
                        if is_set
                            && matches!(
                                effect.policy,
                                crpg_rules::StackingPolicy::HighestBonusWorstPenalty
                            )
                        {
                            return Err(serde::de::Error::custom(
                                "combat effect carries an operation its policy rejects",
                            ));
                        }
                        if nameless
                            && matches!(
                                effect.policy,
                                crpg_rules::StackingPolicy::HighestPriorityPerName
                            )
                        {
                            return Err(serde::de::Error::custom(
                                "combat effect carries an operation its policy rejects",
                            ));
                        }
                    }
                }
                {
                    let mut ordered: Vec<crpg_core::Ulid> = Vec::new();
                    for effect in &definition.effects {
                        for modifier in &effect.modifiers {
                            ordered.push(modifier.id);
                        }
                    }
                    ordered.sort();
                    for pair in ordered.windows(2) {
                        if pair[0] == pair[1] {
                            return Err(serde::de::Error::custom(
                                "combat effects share a modifier identity",
                            ));
                        }
                    }
                }
                {
                    let mut by_type: BTreeMap<&str, crpg_rules::StackingPolicy> = BTreeMap::new();
                    for effect in &definition.effects {
                        match by_type.get(effect.mod_type.as_str()) {
                            None => {
                                by_type.insert(effect.mod_type.as_str(), effect.policy);
                            }
                            Some(kept) if *kept != effect.policy => {
                                return Err(serde::de::Error::custom(
                                    "combat effects disagree on one modifier type",
                                ));
                            }
                            Some(_) => {}
                        }
                    }
                }
                {
                    let mut placements = BTreeSet::new();
                    for (_, combatant) in repr.combatants.iter() {
                        if combatant.max_health() == 0 {
                            return Err(serde::de::Error::custom(
                                "combatant with a nonpositive maximum",
                            ));
                        }
                        if combatant.health() > combatant.max_health() {
                            return Err(serde::de::Error::custom(
                                "combatant health exceeds its maximum",
                            ));
                        }
                        if combatant.dead() != (combatant.health() == 0) {
                            return Err(serde::de::Error::custom(
                                "combatant health disagrees with its dead flag",
                            ));
                        }
                        if combatant.action_pool().id().0 != definition.pool_id {
                            return Err(serde::de::Error::custom(
                                "combatant pool identity disagrees with its definition",
                            ));
                        }
                        if combatant.action_pool().max() != definition.pool_max {
                            return Err(serde::de::Error::custom(
                                "combatant pool maximum disagrees with its definition",
                            ));
                        }
                        if combatant.action_pool().refresh_trigger() != definition.pool_refresh {
                            return Err(serde::de::Error::custom(
                                "combatant pool refresh disagrees with its definition",
                            ));
                        }
                        let names: Vec<&str> = combatant
                            .attributes()
                            .iter()
                            .map(|(name, _)| name.as_str())
                            .collect();
                        let declared: Vec<&str> = definition
                            .attribute_names
                            .iter()
                            .map(String::as_str)
                            .collect();
                        if names != declared {
                            return Err(serde::de::Error::custom(
                                "combatant attributes disagree with their definition",
                            ));
                        }
                        if combatant.extra_pools().len() + 1 != definition.pools.len() {
                            return Err(serde::de::Error::custom(
                                "combatant pool count disagrees with its definition",
                            ));
                        }
                        for (index, pool) in combatant.extra_pools().iter().enumerate() {
                            let template = &definition.pools[index + 1];
                            if pool.id().0 != template.id
                                || pool.max() != template.max
                                || pool.refresh_trigger() != template.refresh
                            {
                                return Err(serde::de::Error::custom(
                                    "combatant pool disagrees with its definition",
                                ));
                            }
                        }
                        for pair in combatant.attached().windows(2) {
                            if pair[0].effect >= pair[1].effect {
                                return Err(serde::de::Error::custom(
                                    "combatant attachments break ascending order",
                                ));
                            }
                        }
                        {
                            let mut seen = BTreeSet::new();
                            for attached in combatant.attached() {
                                if !seen.insert(attached.effect) {
                                    return Err(serde::de::Error::custom(
                                        "combatant attaches one effect twice",
                                    ));
                                }
                                if !definition
                                    .effects
                                    .iter()
                                    .any(|entry| entry.effect == attached.effect)
                                {
                                    return Err(serde::de::Error::custom(
                                        "combatant attachment resolves outside its effects",
                                    ));
                                }
                                if attached.expires_round <= state.round {
                                    return Err(serde::de::Error::custom(
                                        "combatant attachment carries no future expiry",
                                    ));
                                }
                            }
                        }
                        // L6 (T137): the combatant's tags and every grant of
                        // the definition's effects fit the kernel bound.
                        {
                            let mut union: BTreeSet<&str> =
                                combatant.tags().iter().map(String::as_str).collect();
                            for effect in &definition.effects {
                                union.extend(effect.grants.iter().map(String::as_str));
                            }
                            if union.len() > crpg_rules::MAX_TAGS {
                                return Err(serde::de::Error::custom(
                                    "combatant tags exceed their bound",
                                ));
                            }
                        }
                        if !placements.insert(combatant.placement()) {
                            return Err(serde::de::Error::custom(
                                "combatants share a placement identity",
                            ));
                        }
                        // P1 (T139): no stat name repeats across the
                        // combatant's attributes and `Fixed` stats.
                        {
                            let mut seen = BTreeSet::new();
                            let names = combatant
                                .attributes()
                                .iter()
                                .map(|(name, _)| name)
                                .chain(combatant.fixed().iter().map(|(name, _)| name));
                            for name in names {
                                if !seen.insert(name) {
                                    return Err(serde::de::Error::custom(
                                        "combatant fixed stats repeat a name",
                                    ));
                                }
                            }
                        }
                    }
                }
                for (_, id) in repr.timeline.iter() {
                    match repr.combatants.get(id) {
                        Some(combatant) if !combatant.dead() => {}
                        _ => {
                            return Err(serde::de::Error::custom(
                                "combat timeline schedules a non-combatant",
                            ));
                        }
                    }
                }
                if let Some(active) = state.active {
                    let head = repr.timeline.iter().next().map(|(_, id)| id);
                    let scheduled = matches!(
                        repr.combatants.get(active),
                        Some(combatant) if !combatant.dead()
                    );
                    if !scheduled || head != Some(active) {
                        return Err(serde::de::Error::custom(
                            "combat active turn is not the scheduled head",
                        ));
                    }
                }
                // Pending joins (T139 B33): Q1-Q5. A pending joiner is an
                // alive-at-join combatant of a first turn-based round that
                // holds no timeline entry and sorts before the active head.
                if !state.pending_joins.is_empty() {
                    if state.mode != EncounterMode::TurnBased
                        || state.round != 0
                        || state.active.is_none()
                    {
                        return Err(serde::de::Error::custom(
                            "combat pending joins outside a first turn-based round",
                        ));
                    }
                    let mut seen = BTreeSet::new();
                    if !state.pending_joins.iter().all(|id| seen.insert(*id)) {
                        return Err(serde::de::Error::custom(
                            "combat pending joins repeat an entity",
                        ));
                    }
                    let head = repr.timeline.iter().next();
                    for id in &state.pending_joins {
                        let Some(combatant) = repr.combatants.get(*id) else {
                            return Err(serde::de::Error::custom(
                                "combat pending join names a non-combatant",
                            ));
                        };
                        if repr.timeline.contains(*id) {
                            return Err(serde::de::Error::custom(
                                "combat pending join is scheduled",
                            ));
                        }
                        let sorts_before = head.is_some_and(|head| {
                            (InitiativeKey(combatant.initiative()), *id) < head
                        });
                        if !sorts_before {
                            return Err(serde::de::Error::custom(
                                "combat pending join sorts after the active head",
                            ));
                        }
                    }
                }
                // Real-time coherence (T138, ADR-0029 T16): L1-L5. The
                // sim's stages `expect` these, so an incoherent save fails
                // here instead of at action time. An order's target is not
                // checked: a despawned or dead target fails at due time.
                match state.clock {
                    None => {
                        if state.mode == EncounterMode::RealTime {
                            return Err(serde::de::Error::custom(
                                "combat real-time mode without a clock",
                            ));
                        }
                        if state.pending_mode.is_some() {
                            return Err(serde::de::Error::custom(
                                "combat pending mode without a clock",
                            ));
                        }
                        if definition.abilities.iter().any(|ability| {
                            ability.recovery_ticks.is_some() || ability.repeats_in_real_time
                        }) {
                            return Err(serde::de::Error::custom(
                                "combat ability carries real-time fields without a clock",
                            ));
                        }
                    }
                    Some(clock) => {
                        if clock.round_ticks == 0 {
                            return Err(serde::de::Error::custom(
                                "combat clock declares zero round ticks",
                            ));
                        }
                        if clock.elapsed > RT_CLOCK_MAX {
                            return Err(serde::de::Error::custom("combat clock exceeds its bound"));
                        }
                        if definition
                            .abilities
                            .iter()
                            .any(|ability| ability.recovery_ticks == Some(0))
                        {
                            return Err(serde::de::Error::custom(
                                "combat ability declares zero recovery ticks",
                            ));
                        }
                    }
                }
                if state.pending_mode == Some(state.mode) {
                    return Err(serde::de::Error::custom(
                        "combat pending mode equals its mode",
                    ));
                }
                if state.mode == EncounterMode::RealTime {
                    if state.active.is_some() {
                        return Err(serde::de::Error::custom(
                            "real-time combat holds an active turn",
                        ));
                    }
                    let alive = repr
                        .combatants
                        .iter()
                        .filter(|(_, combatant)| !combatant.dead())
                        .count();
                    let scheduled = repr
                        .timeline
                        .iter()
                        .filter(|(_, id)| repr.combatants.contains(*id))
                        .count();
                    if scheduled != alive || repr.timeline.len() != alive {
                        return Err(serde::de::Error::custom(
                            "real-time timeline disagrees with its live combatants",
                        ));
                    }
                    if repr.timeline.iter().any(|(key, _)| key.0 < 0) {
                        return Err(serde::de::Error::custom(
                            "real-time timeline key is negative",
                        ));
                    }
                }
                for (_, combatant) in repr.combatants.iter() {
                    let Some(order) = combatant.order() else {
                        continue;
                    };
                    if state.mode == EncounterMode::TurnBased {
                        return Err(serde::de::Error::custom(
                            "turn-based combatant holds a standing order",
                        ));
                    }
                    if combatant.dead() {
                        return Err(serde::de::Error::custom(
                            "dead combatant holds a standing order",
                        ));
                    }
                    let Some(ability) = definition
                        .abilities
                        .iter()
                        .find(|entry| entry.ability == order.ability)
                    else {
                        return Err(serde::de::Error::custom(
                            "standing order names an unknown ability",
                        ));
                    };
                    if order.repeat != ability.repeats_in_real_time {
                        return Err(serde::de::Error::custom(
                            "standing order repeat disagrees with its ability",
                        ));
                    }
                }
            }
            None => {
                if !repr.combatants.is_empty() {
                    return Err(serde::de::Error::custom(
                        "combatant store without encounter state",
                    ));
                }
            }
        }
        // T052 L1-L3: the script, dialogue and quest state is coherent.
        for (id, _) in repr.continuations.iter() {
            if !repr.entities.contains(id) {
                return Err(serde::de::Error::custom(format!(
                    "dangling continuation for non-live {id:?}"
                )));
            }
        }
        for (id, _) in repr.dialogues.iter() {
            if !repr.entities.contains(id) {
                return Err(serde::de::Error::custom(format!(
                    "dangling dialogue for non-live {id:?}"
                )));
            }
        }
        if repr
            .quests
            .windows(2)
            .any(|pair| pair[0].quest >= pair[1].quest)
        {
            return Err(serde::de::Error::custom(
                "quest progress breaks ascending order",
            ));
        }
        Ok(Self {
            entities: repr.entities,
            transforms: repr.transforms,
            timeline: repr.timeline,
            events: repr.events,
            rng: repr.rng,
            tick: repr.tick,
            combatants: repr.combatants,
            combat: repr.combat,
            interners: repr.interners,
            area: repr.area,
            creatures: repr.creatures,
            movers: repr.movers,
            nav: repr.nav,
            continuations: repr.continuations,
            dialogues: repr.dialogues,
            quests: repr.quests,
        })
    }
}

impl World {
    /// A new, empty world: tick zero, RNG seeded from `seed`.
    ///
    /// Same seed in, same world out — the seed is the first input the
    /// determinism story depends on.
    pub fn new(seed: u64) -> Self {
        Self {
            entities: GenerationalArena::new(),
            transforms: ComponentStore::new(),
            timeline: Timeline::new(),
            events: EventQueue::new(),
            rng: DeterministicRng::from_seed(seed),
            tick: Tick::ZERO,
            combatants: ComponentStore::new(),
            combat: None,
            interners: Interners::new(),
            area: None,
            creatures: ComponentStore::new(),
            movers: ComponentStore::new(),
            nav: None,
            continuations: ComponentStore::new(),
            dialogues: ComponentStore::new(),
            quests: Vec::new(),
        }
    }

    /// A new, empty world bound to the authored `area` (T027a, ADR-0020).
    ///
    /// Otherwise identical to [`new`](Self::new). The area is immutable: there
    /// is no setter and no late binding of an unbound world. Sim cannot check
    /// that `area` names an authored area; the host that loads content does.
    pub fn new_in_area(seed: u64, area: Ulid) -> Self {
        Self {
            area: Some(area),
            ..Self::new(seed)
        }
    }

    /// The authored area this world simulates, or `None` when unbound.
    pub fn area(&self) -> Option<Ulid> {
        self.area
    }

    /// The area `entity` is present in: this world's area iff the full,
    /// generation-bearing id is live here, otherwise `None`.
    ///
    /// Death is not despawn, so a dead, retained combatant is still present.
    /// Across worlds, identity is `(area, EntityId)`: two worlds can mint
    /// equal ids.
    pub fn area_of(&self, entity: EntityId) -> Option<Ulid> {
        if self.contains(entity) {
            self.area
        } else {
            None
        }
    }

    /// The metadata of one live entity. Crate-visible only: the area transfer
    /// copies it to the destination.
    pub(crate) fn entity_meta(&self, entity: EntityId) -> Option<EntityMeta> {
        self.entities.get(entity).copied()
    }

    /// Mints an entity holding `meta` and enqueues `Spawned` at the current
    /// tick.
    ///
    /// Identity comes from the arena untouched: generations from 1, the
    /// `u32::MAX` tombstone never issued, ascending-index iteration. See the
    /// `crpg-core` contract, which this method inherits rather than restates.
    pub fn spawn(&mut self, meta: EntityMeta) -> EntityId {
        let id = self.entities.insert(meta);
        self.events
            .push(self.tick, SimEvent::Spawned { entity: id });
        id
    }

    /// Removes `id`, strips its component and timeline entries, and enqueues
    /// `Despawned`.
    ///
    /// Returns `false` — and enqueues nothing — for a dead id. After a
    /// successful despawn no store key and no timeline entry addresses `id`;
    /// maintaining that is this method's whole job, because the stores
    /// themselves do no liveness checking. Combat cleanup (T016b, T016f)
    /// rides along: the combatant component is stripped with the rest;
    /// removing the active combatant advances (new head, rollover, or
    /// terminal) through the shared combat helper, removing any other
    /// leaves the turn, and removing the last releases the encounter
    /// (`combat` back to `None`). Despawning never emits `Died`.
    /// Interners, events, RNG, and tick are retained either way.
    pub fn despawn(&mut self, id: EntityId) -> bool {
        self.despawn_tracked(id).0
    }

    /// Removes `id` like [`despawn`](Self::despawn), reporting the turn or
    /// terminal transition the removal actually caused.
    ///
    /// Crate-visible only: [`despawn`](Self::despawn) delegates here and
    /// discards the facts, so legacy emissions, bytes and signatures are
    /// unchanged; the history wrapper consumes the facts to journal its
    /// trailing `TurnStarted` or `EncounterEnded` (T020, ADR-0017). The
    /// encounter and round behind an implicit last-participant release are
    /// captured before the removal; releasing an already terminal encounter
    /// reports no second end.
    pub(crate) fn despawn_tracked(&mut self, id: EntityId) -> (bool, TransitionFacts) {
        if self.entities.remove(id).is_none() {
            return (false, TransitionFacts::default());
        }
        self.transforms.remove(id);
        self.creatures.remove(id);
        self.continuations.remove(id);
        self.dialogues.remove(id);
        self.movers.remove(id);
        let (_, facts) = self.remove_combatant_tracked(id);
        self.events
            .push(self.tick, SimEvent::Despawned { entity: id });
        (true, facts)
    }

    /// Removes `id`'s combatant, timeline entry and pending-join entry, and
    /// settles the encounter exactly as [`despawn`](Self::despawn) does
    /// (T139 D11): the active combatant leaving advances the turn, the last
    /// combatant leaving releases the encounter, and an RT encounter whose
    /// living-side count drops from two or more to below two ends. The entity stays
    /// live; nothing is enqueued.
    ///
    /// Crate-visible only. [`despawn_tracked`](Self::despawn_tracked) and
    /// `leave_encounter_tracked` share it, so a leave and a despawn settle the
    /// encounter identically. Returns the removed combatant, if any, and the
    /// transition the removal caused.
    pub(crate) fn remove_combatant_tracked(
        &mut self,
        id: EntityId,
    ) -> (Option<Combatant>, TransitionFacts) {
        let prior = self
            .combat
            .as_ref()
            .map(|state| (state.definition.encounter, state.round, state.active));
        // The mode and whether two living combatants stand opposed are
        // captured before the removal: an RT removal ends the encounter when
        // it leaves no two living combatants opposed (T138b, H2; ADR-0039 A3.6).
        let prior_rt_sides = self.combat.as_ref().and_then(|state| {
            (state.mode == EncounterMode::RealTime).then(|| crate::combat::opposition_stands(self))
        });
        let removed = self.combatants.remove(id);
        self.timeline.remove(id);
        if let Some(state) = self.combat.as_mut() {
            state.pending_joins.retain(|entry| *entry != id);
        }
        let mut facts = TransitionFacts::default();
        if self.combatants.is_empty() {
            self.combat = None;
            if let Some((encounter, round, active)) = prior {
                if active.is_some() {
                    facts.encounter_ended = Some((encounter, round));
                }
            }
        } else if self.combat.is_some()
            && self
                .combat
                .as_ref()
                .expect("combat presence is checked above")
                .active
                == Some(id)
        {
            facts = crate::combat::advance_tracked(&mut *self);
        }
        if let (Some(before), Some((encounter, round, _))) = (prior_rt_sides, prior) {
            let after = crate::combat::opposition_stands(self);
            if before && !after {
                facts.encounter_ended = Some((encounter, round));
            }
        }
        (removed, facts)
    }

    /// Whether `id` names a live entity.
    pub fn contains(&self, id: EntityId) -> bool {
        self.entities.contains(id)
    }

    /// The number of live entities.
    pub fn len(&self) -> usize {
        self.entities.len()
    }

    /// Whether no entities are live.
    pub fn is_empty(&self) -> bool {
        self.entities.is_empty()
    }

    /// Every live id, in ascending index order (inherited arena invariant).
    pub fn ids(&self) -> impl Iterator<Item = EntityId> + '_ {
        self.entities.ids()
    }

    /// The world's current tick. Getter only: advancing time — the tick
    /// loop, systems, event-graph runs — is T008.
    pub fn tick(&self) -> Tick {
        self.tick
    }

    /// Advances the tick counter by one, saturating at `u64::MAX`.
    ///
    /// Crate-visible only: the [`tick`](crate::tick) loop calls it; no outer
    /// code sets time, so there is deliberately no public setter (see the
    /// crate contract). Saturation is unreachable-by-construction — 2^64
    /// ticks is not a workload — exactly as the event `seq` counter in
    /// `crpg-core`, and for the same reason it saturates rather than wraps:
    /// wrapping would silently reorder time.
    pub(crate) fn advance_tick(&mut self) {
        self.tick = self.tick.saturating_add(1);
    }

    /// The transform store. No liveness check: check
    /// [`contains`](Self::contains) first, or keep the id you spawned.
    pub fn transforms(&self) -> &ComponentStore<Transform> {
        &self.transforms
    }

    /// Mutably, the transform store (same caveat as
    /// [`transforms`](Self::transforms)).
    pub fn transforms_mut(&mut self) -> &mut ComponentStore<Transform> {
        &mut self.transforms
    }

    /// The timeline container. Advance policy is T008's, not this type's.
    pub fn timeline(&self) -> &Timeline {
        &self.timeline
    }

    /// Mutably, the timeline container.
    pub fn timeline_mut(&mut self) -> &mut Timeline {
        &mut self.timeline
    }

    /// The live event queue. Draining it is T008's tick loop's job; reading
    /// it is anyone's.
    pub fn events(&self) -> &EventQueue<SimEvent> {
        &self.events
    }

    /// Mutably, the live event queue.
    pub fn events_mut(&mut self) -> &mut EventQueue<SimEvent> {
        &mut self.events
    }

    /// The world's deterministic RNG. Callers name their stream explicitly;
    /// streams they do not name they do not disturb.
    pub fn rng_mut(&mut self) -> &mut DeterministicRng {
        &mut self.rng
    }

    /// The authoritative combatant store (T016b, ADR-0013).
    ///
    /// Insertion order is authored participant order, giving the
    /// deterministic placement-to-entity mapping.
    pub fn combatants(&self) -> &ComponentStore<Combatant> {
        &self.combatants
    }

    /// Mutably, the combatant store. Crate-visible only: the combat
    /// controller owns combat mutation; outer code reads through
    /// [`combatants`](Self::combatants).
    pub(crate) fn combatants_mut(&mut self) -> &mut ComponentStore<Combatant> {
        &mut self.combatants
    }

    /// The persistent creature store (T139).
    pub fn creatures(&self) -> &ComponentStore<CreatureState> {
        &self.creatures
    }

    /// Mutably, the creature store. Crate-visible only.
    pub(crate) fn creatures_mut(&mut self) -> &mut ComponentStore<CreatureState> {
        &mut self.creatures
    }

    /// The authoritative mover store (T036, ADR-0036 M1).
    pub fn movers(&self) -> &ComponentStore<Mover> {
        &self.movers
    }

    /// Mutably, the mover store. Crate-visible only: movement code owns
    /// mover mutation and the transform mirror that goes with it.
    pub(crate) fn movers_mut(&mut self) -> &mut ComponentStore<Mover> {
        &mut self.movers
    }

    /// The bound navmesh revision, or `None` until the host binds one.
    pub fn nav(&self) -> Option<NavRevision> {
        self.nav
    }

    /// Records the bound revision. Crate-visible only:
    /// [`bind_nav`](Self::bind_nav) is the one way in.
    pub(crate) fn set_nav(&mut self, revision: NavRevision) {
        self.nav = Some(revision);
    }

    /// The continuation store, read-only (T052).
    pub fn continuations(&self) -> &ComponentStore<ScriptContinuation> {
        &self.continuations
    }

    /// Mutably, the continuation store. Crate-visible only: the wait
    /// countdown is the one writer of `remaining`; public writes are the
    /// validating operations below.
    pub(crate) fn continuations_mut(&mut self) -> &mut ComponentStore<ScriptContinuation> {
        &mut self.continuations
    }

    /// The open-dialogue store, read-only (T052).
    pub fn dialogues(&self) -> &ComponentStore<OpenDialogue> {
        &self.dialogues
    }

    /// Quest states, strictly ascending by quest (T052).
    /// Transitional (ADR-0039 A2.5): F0c-2d moves quest progress into campaign
    /// state and removes this accessor; read through `Campaign` and stage
    /// through `StagedState`.
    pub fn quests(&self) -> &[QuestProgress] {
        &self.quests
    }

    /// One quest's state, if set.
    /// Transitional (ADR-0039 A2.5): F0c-2d moves quest progress into campaign
    /// state and removes this accessor; read through `Campaign` and stage
    /// through `StagedState`.
    pub fn quest_state(&self, quest: Ulid) -> Option<Ulid> {
        self.quests
            .binary_search_by_key(&quest, |entry| entry.quest)
            .ok()
            .map(|index| self.quests[index].state)
    }

    /// Holders with `remaining == 0`, in ascending [`EntityId`] (not store
    /// order: a reused index makes the two differ).
    pub fn due_continuations(&self) -> Vec<EntityId> {
        let mut due: Vec<EntityId> = self
            .continuations
            .iter()
            .filter(|(_, record)| record.remaining == 0)
            .map(|(entity, _)| entity)
            .collect();
        due.sort();
        due
    }

    /// Mints an entity holding `c` and enqueues one `Spawned` (via
    /// [`spawn`](Self::spawn)). The entity holds no other component.
    pub fn spawn_continuation(&mut self, c: ScriptContinuation) -> EntityId {
        let id = self.spawn(EntityMeta {});
        self.continuations.insert(id, c);
        id
    }

    /// Replaces a holder's record, returning the old one. A non-holder is
    /// `NotContinuation` and the world is unchanged; nothing is enqueued.
    pub fn set_continuation(
        &mut self,
        entity: EntityId,
        c: ScriptContinuation,
    ) -> Result<ScriptContinuation, ContinuationError> {
        match self.continuations.get_mut(entity) {
            Some(record) => Ok(std::mem::replace(record, c)),
            None => Err(ContinuationError::NotContinuation { entity }),
        }
    }

    /// Opens `d` for a live participant with none open. Not live is
    /// `NotLive`, one already open is `DialogueOpen`; nothing is enqueued.
    pub fn open_dialogue(
        &mut self,
        participant: EntityId,
        d: OpenDialogue,
    ) -> Result<(), ContinuationError> {
        if !self.contains(participant) {
            return Err(ContinuationError::NotLive {
                entity: participant,
            });
        }
        if self.dialogues.contains(participant) {
            return Err(ContinuationError::DialogueOpen {
                entity: participant,
            });
        }
        self.dialogues.insert(participant, d);
        Ok(())
    }

    /// Moves an open dialogue to `node`, returning the old node. None open is
    /// `NoDialogue`.
    pub fn set_dialogue_node(
        &mut self,
        participant: EntityId,
        node: Ulid,
    ) -> Result<Ulid, ContinuationError> {
        match self.dialogues.get_mut(participant) {
            Some(open) => Ok(std::mem::replace(&mut open.node, node)),
            None => Err(ContinuationError::NoDialogue {
                entity: participant,
            }),
        }
    }

    /// Closes the participant's dialogue, returning it. None open is
    /// `NoDialogue`.
    pub fn close_dialogue(
        &mut self,
        participant: EntityId,
    ) -> Result<OpenDialogue, ContinuationError> {
        self.dialogues
            .remove(participant)
            .ok_or(ContinuationError::NoDialogue {
                entity: participant,
            })
    }

    /// Sets a quest's state, keeping the ascending order; returns the
    /// previous state. Liveness is not involved and nothing is enqueued.
    /// Transitional (ADR-0039 A2.5): F0c-2d moves quest progress into campaign
    /// state and removes this accessor; read through `Campaign` and stage
    /// through `StagedState`.
    pub fn set_quest_state(&mut self, quest: Ulid, state: Ulid) -> Option<Ulid> {
        match self
            .quests
            .binary_search_by_key(&quest, |entry| entry.quest)
        {
            Ok(index) => Some(std::mem::replace(&mut self.quests[index].state, state)),
            Err(index) => {
                self.quests.insert(index, QuestProgress { quest, state });
                None
            }
        }
    }

    /// Removes a quest's entry, returning its state.
    /// Transitional (ADR-0039 A2.5): F0c-2d moves quest progress into campaign
    /// state and removes this accessor; read through `Campaign` and stage
    /// through `StagedState`.
    pub fn remove_quest(&mut self, quest: Ulid) -> Option<Ulid> {
        let index = self
            .quests
            .binary_search_by_key(&quest, |entry| entry.quest)
            .ok()?;
        Some(self.quests.remove(index).state)
    }

    /// Encounter-level state, or `None` when no encounter is active.
    pub fn combat(&self) -> Option<&CombatState> {
        self.combat.as_ref()
    }

    /// Mutably, the encounter state. Crate-visible only, same owner as
    /// [`combatants_mut`](Self::combatants_mut).
    pub(crate) fn combat_mut(&mut self) -> &mut Option<CombatState> {
        &mut self.combat
    }

    /// The issuing interner (T016b, ADR-0013).
    ///
    /// The world interned the resolution roll tag here at encounter start;
    /// combat state resolves it by name on every use, so differently
    /// ordered interners preserve symbol meaning (E014).
    pub fn interners(&self) -> &Interners {
        &self.interners
    }

    /// Mutably, the issuing interner. Crate-visible only, same owner as
    /// [`combatants_mut`](Self::combatants_mut).
    pub(crate) fn interners_mut(&mut self) -> &mut Interners {
        &mut self.interners
    }

    /// Whether `staged` differs from `self` in script state only (T168a B-2a):
    /// quest progress, the continuation records of ids live in both, and the
    /// spawn or despawn of continuation holders, and in the stores `declared`
    /// names (a page's operations, F0i-1); `StoreSet::EMPTY` is the bare
    /// batch's guard.
    ///
    /// True iff every compared field — `transforms`, `timeline`, `rng`, `tick`,
    /// `combatants`, `combat`, `interners`, `area`, `creatures`, `movers`,
    /// `nav` and `dialogues` — is equal or declared, and, unless `Entities` is
    /// declared, every id live in exactly one of the two worlds holds a
    /// continuation there. `quests`, the continuations of ids live in both,
    /// the arena's free list and generations, and `events` are deliberately
    /// not compared: a script batch may only rewrite script state and journal
    /// the holders it spawns or despawns.
    pub(crate) fn script_only_change(&self, staged: &World, declared: StoreSet) -> bool {
        let World {
            // Compared through the holder loops below.
            entities: _,
            transforms,
            timeline,
            // Drained, never compared.
            events: _,
            rng,
            tick,
            combatants,
            combat,
            interners,
            area,
            creatures,
            movers,
            nav,
            continuations,
            dialogues,
            // Script state: free to change.
            quests: _,
        } = self;
        let kept = |store: Store, same: bool| same || declared.contains(store);
        if !(kept(Store::Transforms, *transforms == staged.transforms)
            && kept(Store::Timeline, *timeline == staged.timeline)
            && kept(Store::Rng, *rng == staged.rng)
            && kept(Store::Tick, *tick == staged.tick)
            && kept(Store::Combatants, *combatants == staged.combatants)
            && kept(Store::Combat, *combat == staged.combat)
            && kept(Store::Interners, *interners == staged.interners)
            && kept(Store::Area, *area == staged.area)
            && kept(Store::Creatures, *creatures == staged.creatures)
            && kept(Store::Movers, *movers == staged.movers)
            && kept(Store::Nav, *nav == staged.nav)
            && kept(Store::Dialogues, *dialogues == staged.dialogues))
        {
            return false;
        }
        if declared.contains(Store::Entities) {
            return true;
        }
        // Every id live in exactly one world must hold a continuation there:
        // the only entities a script batch may mint or remove are holders.
        for id in self.ids() {
            if !staged.entities.contains(id) && !continuations.contains(id) {
                return false;
            }
        }
        for id in staged.ids() {
            if !self.entities.contains(id) && !staged.continuations.contains(id) {
                return false;
            }
        }
        true
    }
}

/// What one entity holds in the per-entity stores the transfer preflight
/// reads (ADR-0039 A2.4, A2.6). Crate-private.
pub(crate) struct TransferHolds<'a> {
    pub(crate) live: bool,
    pub(crate) combatant: bool,
    pub(crate) scheduled: bool,
    pub(crate) transform: Option<&'a Transform>,
    pub(crate) record: Option<&'a CreatureState>,
    pub(crate) script_state: bool,
}

impl World {
    /// The transfer classification of every field (A2.6): names each field,
    /// so a new one fails to build here until travel moves, refuses or keeps it.
    pub(crate) fn transfer_holds(&self, entity: EntityId) -> TransferHolds<'_> {
        let World {
            // Moved: a fresh id in the destination.
            entities,
            // Moved when present.
            transforms,
            // Refused: ScheduledEntity.
            timeline,
            // Not per-entity: drained at every boundary.
            events: _,
            // Not per-entity: stay with the area.
            rng: _,
            tick: _,
            // Refused: CombatParticipant.
            combatants,
            // Encounter-level: stays with the area.
            combat: _,
            interners: _,
            // The area identity: read through `area()`.
            area: _,
            // Moved when present; PlacementInUse against the destination.
            creatures,
            // Moved without its route by the transfer itself.
            movers: _,
            nav: _,
            // Refused: ScriptState.
            continuations,
            dialogues,
            // Campaign scope (A2.1): never moves with an entity.
            quests: _,
        } = self;
        TransferHolds {
            live: entities.contains(entity),
            combatant: combatants.contains(entity),
            scheduled: timeline.contains(entity),
            transform: transforms.get(entity),
            record: creatures.get(entity),
            script_state: continuations.contains(entity) || dialogues.contains(entity),
        }
    }
}

impl World {
    /// Whether `store`'s field differs between `self` and `staged`; `false` for a
    /// store `World` does not hold (A1.4). The scope table of A2.6: it names
    /// every field, so a new field fails to build here until it has a store.
    pub(crate) fn store_differs(&self, staged: &World, store: Store) -> bool {
        let World {
            entities,
            transforms,
            timeline,
            // Drained at every boundary; never a store (A1.4).
            events: _,
            rng,
            tick,
            combatants,
            combat,
            interners,
            area,
            creatures,
            movers,
            nav,
            continuations,
            dialogues,
            quests,
        } = self;
        match store {
            Store::Entities => *entities != staged.entities,
            Store::Transforms => *transforms != staged.transforms,
            Store::Timeline => *timeline != staged.timeline,
            Store::Rng => *rng != staged.rng,
            Store::Tick => *tick != staged.tick,
            Store::Combatants => *combatants != staged.combatants,
            Store::Combat => *combat != staged.combat,
            Store::Interners => *interners != staged.interners,
            Store::Area => *area != staged.area,
            Store::Creatures => *creatures != staged.creatures,
            Store::Movers => *movers != staged.movers,
            Store::Nav => *nav != staged.nav,
            Store::Continuations => *continuations != staged.continuations,
            Store::Dialogues => *dialogues != staged.dialogues,
            Store::Quests => *quests != staged.quests,
            Store::CampaignVariables => false,
        }
    }

    /// The first store of [`Store::ALL`] that `declared` does not hold and
    /// whose field differs between `self` and `staged` (A1.4).
    ///
    /// Compares each store by `==` through `store_differs`, in `Store::ALL`
    /// order, skipping the declared ones; the drained event queue is never
    /// compared. A new `World` field joins `Store` and `store_differs` in the
    /// same change.
    pub(crate) fn undeclared_change(&self, staged: &World, declared: StoreSet) -> Option<Store> {
        Store::ALL
            .into_iter()
            .filter(|store| !declared.contains(*store))
            .find(|store| self.store_differs(staged, *store))
    }
}

impl Default for World {
    /// `new(0)`: for tests and tooling that need a world but own no seed.
    fn default() -> Self {
        Self::new(0)
    }
}

#[cfg(test)]
mod tests;
