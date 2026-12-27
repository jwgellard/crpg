//! Declared rest kinds of a ruleset and their read-time rules (ADR-0039 F2;
//! T171a1d).
//!
//! A rest kind names its clock cost in game seconds, the kinds it also
//! delivers, what the resting actor must satisfy, what it costs, what it
//! recovers, and which effects it gives and removes. No run time lives here:
//! F3 delivers a kind.

use crate::{
    AbilityCost, ConditionWire, DataError, ItemCostWire, RefreshWire, RestId, Ruleset, StatKindWire,
};
use crpg_core::Ulid;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// One declared rest kind.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestKindWire {
    /// The kind's identity, named by `on_rest` pools and `rest.take`.
    pub id: RestId,
    /// Locale key for the display name.
    #[schemars(extend("x-locale-key" = true))]
    pub name: String,
    /// Campaign clock cost in game seconds; zero is allowed.
    pub seconds: u32,
    /// Kinds also delivered; absent means none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub includes: Option<Vec<RestId>>,
    /// Condition on the resting actor, tags and stats; absent means none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requires: Option<ConditionWire>,
    /// Pool costs, from this ruleset's pools; absent means none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub costs: Option<Vec<AbilityCost>>,
    /// Item costs; absent means none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item_costs: Option<Vec<ItemCostWire>>,
    /// Pools and stats recovered; absent means none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recovers: Option<Vec<RecoveryWire>>,
    /// Effects given; absent means none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<Vec<crate::schema::UlidText>>")]
    #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_EFFECT)))]
    pub grants: Option<Vec<Ulid>>,
    /// Effects removed; absent means none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<Vec<crate::schema::UlidText>>")]
    #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_EFFECT)))]
    pub removes: Option<Vec<Ulid>>,
}

/// One recovery of a rest kind.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RecoveryWire {
    /// What recovers.
    pub target: RecoveryTargetWire,
    /// How much; absent means in full.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amount: Option<RecoveryAmountWire>,
}

/// What a recovery refills or changes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(
    tag = "type",
    content = "value",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum RecoveryTargetWire {
    /// A pool template of this ruleset.
    Pool(
        #[schemars(with = "crate::schema::UlidText")]
        #[schemars(extend("x-ref-kinds" = crate::inventory::POOL_REF_KINDS))]
        Ulid,
    ),
    /// A declared `int` stat.
    Stat(String),
}

/// How much a recovery adds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(
    tag = "type",
    content = "value",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum RecoveryAmountWire {
    /// A fixed whole amount; negative lowers.
    Fixed(i32),
    /// The value of a declared `int` stat.
    Stat(String),
}

fn malformed(message: impl std::fmt::Display) -> DataError {
    crate::error::malformed(message)
}

/// Read-time rules of a ruleset's rest kinds (B-14 to B-17); first failure wins.
pub(crate) fn validate_rests_local(ruleset: &Ruleset) -> Result<(), DataError> {
    let Some(rests) = &ruleset.rests else {
        return Ok(());
    };
    if rests.is_empty() {
        return Err(malformed("ruleset rests must list at least one rest kind"));
    }
    let mut declared: BTreeSet<RestId> = BTreeSet::new();
    for rest in rests {
        if !declared.insert(rest.id) {
            return Err(malformed(format!(
                "duplicate ruleset rest id {}",
                rest.id.0
            )));
        }
    }
    let int_stat = |name: &str| {
        ruleset
            .stats
            .iter()
            .any(|decl| decl.name == name && matches!(decl.kind, StatKindWire::Int))
    };
    let pools: BTreeMap<Ulid, u32> = ruleset
        .pools
        .iter()
        .map(|pool| (pool.id, pool.max))
        .collect();
    for rest in rests {
        check_rest(rest, &declared, &int_stat, &pools, &ruleset.health_stat)?;
    }
    for rest in rests {
        if reaches_itself(rest, rests) {
            return Err(malformed(format!(
                "ruleset rests include each other in a cycle through {}",
                rest.id.0
            )));
        }
    }
    for pool in &ruleset.pools {
        if let RefreshWire::OnRest(rest) = pool.refresh {
            if !declared.contains(&rest) {
                return Err(malformed(format!(
                    "ruleset pool {} refreshes on rest {}, which this ruleset does not declare",
                    pool.id, rest.0
                )));
            }
        }
    }
    Ok(())
}

/// True when `ids` is nonempty with no repeat.
fn distinct_nonempty(ids: &[Ulid]) -> bool {
    let mut seen = BTreeSet::new();
    !ids.is_empty() && ids.iter().all(|id| seen.insert(*id))
}

fn check_rest(
    rest: &RestKindWire,
    declared: &BTreeSet<RestId>,
    int_stat: &dyn Fn(&str) -> bool,
    pools: &BTreeMap<Ulid, u32>,
    health_stat: &str,
) -> Result<(), DataError> {
    let id = rest.id.0;
    if rest.name.is_empty() {
        return Err(malformed(format!("rest {id} name must be nonempty")));
    }
    if let Some(includes) = &rest.includes {
        if includes.is_empty() {
            return Err(malformed(format!(
                "rest {id} includes must list at least one rest"
            )));
        }
        let mut seen = BTreeSet::new();
        for included in includes {
            if *included == rest.id {
                return Err(malformed(format!("rest {id} includes itself")));
            }
            if !declared.contains(included) {
                return Err(malformed(format!(
                    "rest {id} includes {}, which this ruleset does not declare",
                    included.0
                )));
            }
            if !seen.insert(*included) {
                return Err(malformed(format!(
                    "rest {id} includes {} twice",
                    included.0
                )));
            }
        }
    }
    if let Some(requires) = &rest.requires {
        crate::condition::check_condition(requires, &format!("rest {id}"), false)?;
        for stat in requires.stats() {
            if !int_stat(stat) {
                return Err(malformed(format!(
                    "rest {id} condition reads {stat:?}, which is not a declared int stat"
                )));
            }
        }
    }
    if let Some(costs) = &rest.costs {
        if costs.is_empty() {
            return Err(malformed(format!(
                "rest {id} costs must list at least one cost"
            )));
        }
        for cost in costs {
            let Some(max) = pools.get(&cost.pool) else {
                return Err(malformed(format!(
                    "rest {id} costs pool {}, which this ruleset does not declare",
                    cost.pool
                )));
            };
            if cost.amount == 0 || cost.amount > *max {
                return Err(malformed(format!(
                    "rest {id} cost for pool {} must be 1..={max}",
                    cost.pool
                )));
            }
        }
    }
    if let Some(costs) = &rest.item_costs {
        if costs.is_empty() {
            return Err(malformed(format!(
                "rest {id} item_costs must list at least one cost"
            )));
        }
        for cost in costs {
            crate::equipment::check_item_cost(cost, &format!("rest {id}"))?;
        }
    }
    if let Some(recovers) = &rest.recovers {
        if recovers.is_empty() {
            return Err(malformed(format!(
                "rest {id} recovers must list at least one recovery"
            )));
        }
        for recovery in recovers {
            match &recovery.target {
                RecoveryTargetWire::Pool(pool) => {
                    if !pools.contains_key(pool) {
                        return Err(malformed(format!(
                            "rest {id} recovers pool {pool}, which this ruleset does not declare"
                        )));
                    }
                }
                RecoveryTargetWire::Stat(stat) => {
                    if !int_stat(stat) {
                        return Err(malformed(format!(
                            "rest {id} recovers stat {stat:?}, which is not a declared int stat"
                        )));
                    }
                    if recovery.amount.is_none() && stat != health_stat {
                        return Err(malformed(format!(
                            "rest {id} recovers stat {stat:?} with no amount; only a pool or the health stat fills in full"
                        )));
                    }
                }
            }
            match &recovery.amount {
                Some(RecoveryAmountWire::Fixed(0)) => {
                    return Err(malformed(format!(
                        "rest {id} recovery amount must be nonzero"
                    )));
                }
                Some(RecoveryAmountWire::Stat(stat)) if !int_stat(stat) => {
                    return Err(malformed(format!(
                        "rest {id} recovery amount reads {stat:?}, which is not a declared int stat"
                    )));
                }
                _ => {}
            }
        }
    }
    if let Some(grants) = &rest.grants {
        if !distinct_nonempty(grants) {
            return Err(malformed(format!(
                "rest {id} grants must be a nonempty list of distinct ids"
            )));
        }
    }
    if let Some(removes) = &rest.removes {
        if !distinct_nonempty(removes) {
            return Err(malformed(format!(
                "rest {id} removes must be a nonempty list of distinct ids"
            )));
        }
    }
    Ok(())
}

/// Whether `rest` reaches itself through `includes`.
fn reaches_itself(rest: &RestKindWire, rests: &[RestKindWire]) -> bool {
    let by_id: BTreeMap<RestId, &RestKindWire> = rests.iter().map(|r| (r.id, r)).collect();
    let mut seen: BTreeSet<RestId> = BTreeSet::new();
    let mut stack: Vec<RestId> = rest.includes.iter().flatten().copied().collect();
    while let Some(next) = stack.pop() {
        if next == rest.id {
            return true;
        }
        if seen.insert(next) {
            if let Some(kind) = by_id.get(&next) {
                stack.extend(kind.includes.iter().flatten().copied());
            }
        }
    }
    false
}
