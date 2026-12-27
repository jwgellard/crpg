//! Item equipment shapes and their read-time rules (ADR-0039 F2; T171a1b).
//!
//! An item's equip block says which slots it fits, which more it takes, what a
//! wearer must satisfy, and what it attaches while equipped. A creature lists
//! the items it starts with equipped. Whether a slot exists is a run-time
//! question (F3): items are ruleset-neutral and a creature names no ruleset.
//! No run time lives here.

use crate::{ConditionWire, Creature, DataError, Item, Ruleset, StatKindWire};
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

/// One equipment slot of a ruleset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SlotWire {
    /// Slot name, a lowercase id part.
    pub slot: String,
    /// Items the slot holds at once; absent means one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capacity: Option<u32>,
}

/// A base `int` stat kept equal to a sum over items' stats.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ItemTotalWire {
    /// The declared stat that receives the sum.
    pub stat: String,
    /// The item stat summed; an item without it counts as zero.
    pub item_stat: String,
    /// Which items are summed.
    pub scope: ItemScopeWire,
}

/// Which of a creature's items an item total sums over.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ItemScopeWire {
    /// Every carried item, equipped ones included.
    Carried,
    /// Equipped items only.
    Equipped,
}

/// Which items a cost takes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(
    tag = "type",
    content = "value",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum ItemSelectWire {
    /// Instances of one item prefab.
    Prefab(
        #[schemars(with = "crate::schema::UlidText")]
        #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_ITEM)))]
        Ulid,
    ),
    /// Instances of any prefab holding the tag.
    Tag(String),
}

/// An item cost of an ability or a rest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ItemCostWire {
    /// Which items are taken.
    pub item: ItemSelectWire,
    /// How many instances, or how many units of `charge`; at least one.
    pub amount: u32,
    /// Item stat drained by `amount`; absent means `amount` instances are destroyed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub charge: Option<String>,
}

/// Read-time rules of one item cost (B-13); `what` starts each message.
pub(crate) fn check_item_cost(cost: &ItemCostWire, what: &str) -> Result<(), DataError> {
    if cost.amount == 0 {
        return Err(malformed(format!(
            "{what} item cost amount must be at least one"
        )));
    }
    if matches!(&cost.item, ItemSelectWire::Tag(tag) if tag.is_empty()) {
        return Err(malformed(format!("{what} item cost tag must be nonempty")));
    }
    if cost.charge.as_deref() == Some("") {
        return Err(malformed(format!(
            "{what} item cost charge stat must be nonempty"
        )));
    }
    Ok(())
}

/// Read-time rules of a ruleset's slots and item totals (B-11, B-12).
pub(crate) fn validate_ruleset_equipment(ruleset: &Ruleset) -> Result<(), DataError> {
    if let Some(slots) = &ruleset.slots {
        if slots.is_empty() {
            return Err(malformed("ruleset slots must list at least one slot"));
        }
        let mut seen = BTreeSet::new();
        for slot in slots {
            let name = &slot.slot;
            if !crate::ir::is_id_part(name) {
                return Err(malformed(format!(
                    "ruleset slot {name:?} must be 1-32 bytes of a-z, 0-9 and _ starting with a-z"
                )));
            }
            if !seen.insert(name.as_str()) {
                return Err(malformed(format!("ruleset slot {name:?} appears twice")));
            }
            if slot.capacity == Some(0) {
                return Err(malformed(format!(
                    "ruleset slot {name:?} capacity must be at least one"
                )));
            }
        }
    }
    if let Some(totals) = &ruleset.item_totals {
        if totals.is_empty() {
            return Err(malformed(
                "ruleset item_totals must list at least one total",
            ));
        }
        let mut seen = BTreeSet::new();
        for total in totals {
            let name = &total.stat;
            let valid = *name != ruleset.health_stat
                && ruleset.stats.iter().any(|decl| {
                    decl.name == *name
                        && matches!(decl.kind, StatKindWire::Int)
                        && decl.derived.is_none()
                });
            if !valid {
                return Err(malformed(format!(
                    "ruleset item total {name:?} must name a declared int stat that is neither health nor derived"
                )));
            }
            if !seen.insert(name.as_str()) {
                return Err(malformed(format!(
                    "ruleset item total {name:?} appears twice"
                )));
            }
            if total.item_stat.is_empty() {
                return Err(malformed(format!(
                    "ruleset item total {name:?} must name a nonempty item stat"
                )));
            }
        }
    }
    Ok(())
}
