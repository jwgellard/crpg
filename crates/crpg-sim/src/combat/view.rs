//! Ability and pool helpers and the modifier views folded for one combatant (S1).

use std::collections::BTreeSet;

use crpg_core::{Interners, Ulid};
use crpg_rules::{
    ModOp, ModTypeId, Modifier, ModifierTarget, RollTag, SourceRef, StatBlock, StatValue, TagSet,
};

use crate::creature::CreatureState;

use super::convert::base_block;
use super::definition::{
    AbilityDefinition, CombatDefinition, EffectDefinition, EffectModifier, EffectOp, EffectTarget,
    BONUS_SOURCE_KIND, COMBAT_BONUS_MOD_TYPE, EFFECT_SOURCE_KIND,
};
use super::{Combatant, Folds};

/// Looks up one ability entry by identity, scanning in ascending order.
pub(crate) fn ability_entry(
    definition: &CombatDefinition,
    ability: Ulid,
) -> Option<&AbilityDefinition> {
    definition
        .abilities
        .iter()
        .find(|entry| entry.ability == ability)
}

/// Looks up one effect entry by identity, scanning in ascending order.
pub(super) fn effect_entry(
    definition: &CombatDefinition,
    effect: Ulid,
) -> Option<&EffectDefinition> {
    definition
        .effects
        .iter()
        .find(|entry| entry.effect == effect)
}

/// Returns the balance of one template pool on one combatant.
pub(crate) fn pool_balance(combatant: &Combatant, pool: Ulid) -> Option<u32> {
    if combatant.action_pool.id().0 == pool {
        return Some(combatant.action_pool.current());
    }
    combatant
        .extra_pools
        .iter()
        .find(|entry| entry.id().0 == pool)
        .map(|entry| entry.current())
}

/// Spends `amount` from one template pool of one combatant: the primary pool
/// when `pool` is its id, else the matching extra pool (T036c B-C4). Returns
/// whether a pool was found and paid; a failure changes nothing.
pub(crate) fn spend_pool(combatant: &mut Combatant, pool: Ulid, amount: u32) -> bool {
    let target = if combatant.action_pool.id().0 == pool {
        Some(&mut combatant.action_pool)
    } else {
        combatant
            .extra_pools
            .iter_mut()
            .find(|entry| entry.id().0 == pool)
    };
    target.is_some_and(|entry| entry.spend(amount).is_ok())
}
/// Rebuilds one kernel modifier from one persisted entry; a `Stat` target's
/// handle comes from `scratch` (T137 B18).
fn rebuild_modifier(
    effect: Ulid,
    mod_type: &str,
    entry: &EffectModifier,
    tag: RollTag,
    scratch: &mut Interners,
) -> Modifier {
    let target = match &entry.target {
        EffectTarget::Roll => ModifierTarget::Roll(tag),
        EffectTarget::Dc => ModifierTarget::Dc(tag),
        EffectTarget::Stat { stat } => ModifierTarget::Stat(scratch.intern_stat(stat)),
    };
    let op = match entry.op {
        EffectOp::Add => ModOp::Add(StatValue::Int(entry.value)),
        EffectOp::Set => ModOp::Set(StatValue::Int(entry.value)),
    };
    Modifier {
        id: entry.id,
        source: SourceRef {
            kind: EFFECT_SOURCE_KIND.to_owned(),
            id: effect,
        },
        target,
        op,
        mod_type: ModTypeId(mod_type.to_owned()),
        name: entry.name.clone(),
        condition: None,
        priority: entry.priority,
    }
}
/// What one entity brings to its rules view (ADR-0039 A1.8).
pub(super) struct ViewSource<'a> {
    /// The health stat's base value: current health.
    pub(super) health: u32,
    /// Base non-health, non-derived `Int` stats in authored stat order.
    pub(super) attributes: &'a [(String, i32)],
    /// The entity's own tags, ascending and distinct.
    pub(super) tags: &'a [String],
    /// Active effects in attachment order.
    pub(super) effects: Vec<&'a EffectDefinition>,
}

impl<'a> ViewSource<'a> {
    /// A combatant's source: its health, attributes and tags, and the
    /// effect of each attachment with `expires_round > round` that
    /// `definition` lists, in attachment order (T137 B8, B19).
    pub(super) fn combatant(
        definition: &'a CombatDefinition,
        combatant: &'a Combatant,
        round: u32,
    ) -> Self {
        let mut effects = Vec::new();
        for attached in &combatant.attached {
            if attached.expires_round <= round {
                continue;
            }
            if let Some(entry) = effect_entry(definition, attached.effect) {
                effects.push(entry);
            }
        }
        Self {
            health: combatant.health,
            attributes: &combatant.attributes,
            tags: &combatant.tags,
            effects,
        }
    }

    /// A record's source: its health, attributes and tags; no active
    /// effects, and suspended attachments are ignored (Reading 7).
    pub(super) fn record(record: &'a CreatureState) -> Self {
        Self {
            health: record.health,
            attributes: &record.attributes,
            tags: &record.tags,
            effects: Vec::new(),
        }
    }
}

/// One entity's rules view (A1.8).
#[derive(Debug, Clone)]
pub(super) struct EntityView {
    /// Base values: the health stat, then each attribute.
    pub(super) stats: StatBlock,
    /// Own tags, then each active effect's grants, as `scratch` handles.
    pub(super) tags: TagSet,
    /// Each active effect's kept modifiers, effect order then authored order.
    pub(super) modifiers: Vec<Modifier>,
}

/// One source's tag projection: its own tags in order, then the grants of
/// each active effect, effect order then authored order, as handles of
/// `scratch`.
fn source_tags(source: &ViewSource<'_>, scratch: &mut Interners) -> TagSet {
    let mut tags = TagSet::new();
    for name in source.tags {
        tags.insert(scratch.intern_tag(name));
    }
    for effect in &source.effects {
        for name in &effect.grants {
            tags.insert(scratch.intern_tag(name));
        }
    }
    tags
}

/// Builds one entity's rules view (A1.8): the one function combat's action
/// plan and the record view both call.
pub(super) fn entity_view(
    health_stat: &str,
    source: &ViewSource<'_>,
    roll_tag: RollTag,
    folds: Folds,
    scratch: &mut Interners,
) -> EntityView {
    let stats = base_block(health_stat, source.health, source.attributes, scratch);
    let tags = source_tags(source, scratch);
    let mut modifiers = Vec::new();
    for effect in &source.effects {
        for modifier in &effect.modifiers {
            let wanted = match modifier.target {
                EffectTarget::Roll => folds.roll,
                EffectTarget::Dc => folds.dc,
                EffectTarget::Stat { .. } => true,
            };
            if wanted {
                modifiers.push(rebuild_modifier(
                    effect.effect,
                    &effect.mod_type,
                    modifier,
                    roll_tag,
                    scratch,
                ));
            }
        }
    }
    EntityView {
        stats,
        tags,
        modifiers,
    }
}

/// One combatant's tag projection (T137 B19): its placement tags plus the
/// grants of every unexpired attachment, as handles of `scratch`.
#[cfg(test)]
pub(super) fn combatant_tags(
    definition: &CombatDefinition,
    combatant: &Combatant,
    round: u32,
    scratch: &mut Interners,
) -> TagSet {
    source_tags(
        &ViewSource::combatant(definition, combatant, round),
        scratch,
    )
}

/// The synthetic `Roll` modifiers of one view's bonus stats (T137 B14), one
/// per value in authored order. The k-th takes the k-th smallest `Ulid`
/// from `1` that no modifier already in `view` uses.
pub(super) fn bonus_modifiers(
    ability: Ulid,
    values: &[i32],
    tag: RollTag,
    view: &[Modifier],
) -> Vec<Modifier> {
    let used: BTreeSet<Ulid> = view.iter().map(|modifier| modifier.id).collect();
    let mut next: u128 = 1;
    let mut out = Vec::with_capacity(values.len());
    for value in values {
        while used.contains(&Ulid::from_u128(next)) {
            next += 1;
        }
        out.push(Modifier {
            id: Ulid::from_u128(next),
            source: SourceRef {
                kind: BONUS_SOURCE_KIND.to_owned(),
                id: ability,
            },
            target: ModifierTarget::Roll(tag),
            op: ModOp::Add(StatValue::Int(*value)),
            mod_type: ModTypeId(COMBAT_BONUS_MOD_TYPE.to_owned()),
            name: None,
            condition: None,
            priority: 0,
        });
        next += 1;
    }
    out
}
