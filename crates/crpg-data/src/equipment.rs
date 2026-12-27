//! Item equipment shapes and their read-time rules (ADR-0039 F2; T171a1b).
//!
//! An item's equip block says which slots it fits, which more it takes, what a
//! wearer must satisfy, and what it attaches while equipped. A creature lists
//! the items it starts with equipped. Whether a slot exists is a run-time
//! question (F3): items are ruleset-neutral and a creature names no ruleset.
//! No run time lives here.

use crate::{ConditionWire, Creature, DataError, Item};
use crpg_core::Ulid;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// An item's equip block.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ItemEquipWire {
    /// Slot names; the item lands in one of them.
    pub fits: Vec<String>,
    /// Slot names also occupied while equipped (two-handed); absent means none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub takes: Option<Vec<String>>,
    /// Condition on the wearer, tags and stats; absent means none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requires: Option<ConditionWire>,
    /// Effects attached while equipped; absent means none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<Vec<crate::schema::UlidText>>")]
    #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_EFFECT)))]
    pub effects: Option<Vec<Ulid>>,
    /// Abilities granted while equipped; absent means none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<Vec<crate::schema::UlidText>>")]
    #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_ABILITY)))]
    pub abilities: Option<Vec<Ulid>>,
}

fn malformed(message: impl std::fmt::Display) -> DataError {
    crate::error::malformed(message)
}

/// True when `ids` holds no repeat.
fn distinct(ids: &[Ulid]) -> bool {
    let mut seen = BTreeSet::new();
    ids.iter().all(|id| seen.insert(*id))
}

/// Read-time rules of an item's equip block (B-7); first failure wins.
pub(crate) fn validate_item_local(item: &Item) -> Result<(), DataError> {
    let Some(equip) = &item.equip else {
        return Ok(());
    };
    if equip.fits.is_empty() {
        return Err(malformed("item equip fits must name at least one slot"));
    }
    if equip.takes.as_ref().is_some_and(Vec::is_empty) {
        return Err(malformed("item equip takes must name at least one slot"));
    }
    let mut seen = BTreeSet::new();
    for slot in equip.fits.iter().chain(equip.takes.iter().flatten()) {
        if !crate::ir::is_id_part(slot) {
            return Err(malformed(format!(
                "item equip slot {slot:?} must be 1-32 bytes of a-z, 0-9 and _ starting with a-z"
            )));
        }
        if !seen.insert(slot.as_str()) {
            return Err(malformed(format!("item equip slot {slot:?} appears twice")));
        }
    }
    if let Some(requires) = &equip.requires {
        crate::condition::check_condition(requires, "item equip", false)?;
    }
    if let Some(effects) = &equip.effects {
        if effects.is_empty() || !distinct(effects) {
            return Err(malformed(
                "item equip effects must be a nonempty list of distinct ids",
            ));
        }
    }
    if let Some(abilities) = &equip.abilities {
        if abilities.is_empty() || !distinct(abilities) {
            return Err(malformed(
                "item equip abilities must be a nonempty list of distinct ids",
            ));
        }
    }
    Ok(())
}

/// Read-time rules of a creature's starting equipment (B-8); first failure wins.
pub(crate) fn validate_creature_local(creature: &Creature) -> Result<(), DataError> {
    let Some(equipped) = &creature.equipped else {
        return Ok(());
    };
    if equipped.is_empty() {
        return Err(malformed("creature equipped must list at least one item"));
    }
    let mut carried: BTreeMap<Ulid, usize> = BTreeMap::new();
    for item in &creature.inventory {
        *carried.entry(*item).or_default() += 1;
    }
    let mut used: BTreeMap<Ulid, usize> = BTreeMap::new();
    for item in equipped {
        let times = used.entry(*item).or_default();
        *times += 1;
        let held = carried.get(item).copied().unwrap_or(0);
        if *times > held {
            return Err(malformed(format!(
                "creature equipped item {item} is not carried: inventory holds it {held} times"
            )));
        }
    }
    Ok(())
}
