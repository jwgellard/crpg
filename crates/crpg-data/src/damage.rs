//! Named damage routes of a ruleset (ADR-0039 GD7; T171a3b).
//!
//! A route is a list of steps; an outcome's damage names one route and walks
//! its steps in order, each taking what it can and passing the overflow on.
//! Absent route means health. No run time lives here: F3 walks the steps.

use crate::{DataError, Ruleset, StatKindWire};
use crpg_core::Ulid;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Routes on one ruleset.
pub const MAX_DAMAGE_ROUTES: usize = 64;
/// Steps in one route.
pub const MAX_DAMAGE_STEPS: usize = 8;

/// One named damage route (ADR-0039 GD7): steps in order, overflow to the next.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DamageRouteWire {
    /// Route name, 1-32 bytes of `a-z`, `0-9` and `_` starting with `a-z`; unique per ruleset.
    pub route: String,
    /// Steps in order, 1..=8.
    pub steps: Vec<DamageStepWire>,
}

/// One step of a route; a later optional `take` member appends here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DamageStepWire {
    /// What this step lowers.
    pub target: DamageTargetWire,
}

/// What a damage step lowers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(
    tag = "type",
    content = "value",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum DamageTargetWire {
    /// A pool template of this ruleset.
    Pool(
        #[schemars(with = "crate::schema::UlidText")]
        #[schemars(extend("x-ref-kinds" = crate::inventory::POOL_REF_KINDS))]
        Ulid,
    ),
    /// The health stat or a base `int` stat.
    Stat(String),
}

fn malformed(message: impl std::fmt::Display) -> DataError {
    crate::error::malformed(message)
}

/// Read-time rules of a ruleset's damage routes (B-6); first failure wins.
pub(crate) fn validate_damage_routes_local(ruleset: &Ruleset) -> Result<(), DataError> {
    let Some(routes) = &ruleset.damage_routes else {
        return Ok(());
    };
    if routes.is_empty() || routes.len() > MAX_DAMAGE_ROUTES {
        return Err(malformed("ruleset damage_routes must list 1..=64 routes"));
    }
    let mut seen_routes: BTreeSet<&str> = BTreeSet::new();
    for route in routes {
        let name = &route.route;
        if !crate::ir::is_id_part(name) {
            return Err(malformed(format!(
                "ruleset damage route {name:?} must be 1-32 bytes of a-z, 0-9 and _ starting with a-z"
            )));
        }
        if !seen_routes.insert(name.as_str()) {
            return Err(malformed(format!(
                "ruleset damage route {name:?} appears twice"
            )));
        }
        if route.steps.is_empty() || route.steps.len() > MAX_DAMAGE_STEPS {
            return Err(malformed(format!(
                "ruleset damage route {name:?} must list 1..=8 steps"
            )));
        }
        let mut stats: BTreeSet<&str> = BTreeSet::new();
        let mut pools: BTreeSet<Ulid> = BTreeSet::new();
        for (j, step) in route.steps.iter().enumerate() {
            match &step.target {
                DamageTargetWire::Stat(stat) => {
                    let valid = *stat == ruleset.health_stat
                        || ruleset.stats.iter().any(|decl| {
                            decl.name == *stat
                                && decl.kind == StatKindWire::Int
                                && decl.derived.is_none()
                        });
                    if !valid {
                        return Err(malformed(format!(
                            "ruleset damage route {name:?} step {j} names stat {stat:?}, which is neither the health stat nor a declared int stat without derived"
                        )));
                    }
                    if !stats.insert(stat.as_str()) {
                        return Err(malformed(format!(
                            "ruleset damage route {name:?} step {j} repeats an earlier step's target"
                        )));
                    }
                }
                DamageTargetWire::Pool(pool) => {
                    if !ruleset.pools.iter().any(|template| template.id == *pool) {
                        return Err(malformed(format!(
                            "ruleset damage route {name:?} step {j} names pool {pool}, which this ruleset does not declare"
                        )));
                    }
                    if !pools.insert(*pool) {
                        return Err(malformed(format!(
                            "ruleset damage route {name:?} step {j} repeats an earlier step's target"
                        )));
                    }
                }
            }
        }
    }
    Ok(())
}
