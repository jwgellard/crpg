//! Ability and pool helpers and the modifier views folded for one combatant (S1).

use std::collections::BTreeSet;

use crpg_core::{Interners, Ulid};
use crpg_rules::{
    ModOp, ModTypeId, Modifier, ModifierTarget, RollTag, SourceRef, StatValue, TagSet,
};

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
/// Collects one combatant's unexpired modifiers of the wanted kinds, in
/// attachment order and then authored modifier order (T137 B8). `Stat`
/// modifiers always belong to the view.
pub(super) fn view_modifiers(
    definition: &CombatDefinition,
    combatant: &Combatant,
    round: u32,
    tag: RollTag,
    scratch: &mut Interners,
    folds: Folds,
) -> Vec<Modifier> {
    let mut out = Vec::new();
    for attached in &combatant.attached {
        if attached.expires_round <= round {
            continue;
        }
        let Some(entry) = effect_entry(definition, attached.effect) else {
            continue;
        };
        for modifier in &entry.modifiers {
            let wanted = match modifier.target {
                EffectTarget::Roll => folds.roll,
                EffectTarget::Dc => folds.dc,
                EffectTarget::Stat { .. } => true,
            };
            if wanted {
                out.push(rebuild_modifier(
                    entry.effect,
                    &entry.mod_type,
                    modifier,
                    tag,
                    scratch,
                ));
            }
        }
    }
    out
}

/// One combatant's tag projection (T137 B19): its placement tags plus the
/// grants of every unexpired attachment, as handles of `scratch`.
pub(super) fn combatant_tags(
    definition: &CombatDefinition,
    combatant: &Combatant,
    round: u32,
    scratch: &mut Interners,
) -> TagSet {
    let mut tags = TagSet::new();
    for name in &combatant.tags {
        tags.insert(scratch.intern_tag(name));
    }
    for attached in &combatant.attached {
        if attached.expires_round <= round {
            continue;
        }
        let Some(entry) = effect_entry(definition, attached.effect) else {
            continue;
        };
        for name in &entry.grants {
            tags.insert(scratch.intern_tag(name));
        }
    }
    tags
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
