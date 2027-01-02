//! Progression tables of a ruleset (ADR-0039 GD3; T171a2c).
//!
//! A progression is a list of levels of grants. With an `xp_stat` it is
//! XP-gated: each level has a strictly increasing `threshold`. Without one it
//! is advanced: only an `advance` grant takes its next level. No run time lives
//! here: F3 takes the levels.

use crate::grant::{check_grants, is_base_int_stat, GrantScope};
use crate::{DataError, GrantWire, Ruleset};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Progressions in one ruleset.
pub const MAX_PROGRESSIONS: usize = 64;
/// Levels in one progression.
pub const MAX_LEVELS: usize = 256;

/// One progression table; several run at once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProgressionWire {
    /// The progression's id, unique in the ruleset; a lowercase id part.
    pub id: String,
    /// Locale key for the display name.
    #[schemars(extend("x-locale-key" = true))]
    pub name: String,
    /// The base `int` stat that gates the levels; absent means advanced.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub xp_stat: Option<String>,
    /// The levels in order; level k is `levels[k - 1]`.
    pub levels: Vec<LevelWire>,
}

/// One level of a progression.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LevelWire {
    /// The `xp_stat` value that unlocks the level; present exactly when the
    /// progression has an `xp_stat`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub threshold: Option<i32>,
    /// Grants applied in authored order.
    pub grants: Vec<GrantWire>,
}

fn malformed(message: impl std::fmt::Display) -> DataError {
    crate::error::malformed(message)
}

/// Read-time rules of a ruleset's progressions (B-12 to B-14); first failure
/// wins.
pub(crate) fn validate_progressions_local(ruleset: &Ruleset) -> Result<(), DataError> {
    let Some(progressions) = &ruleset.progressions else {
        return Ok(());
    };
    if progressions.is_empty() || progressions.len() > MAX_PROGRESSIONS {
        return Err(malformed(format!(
            "ruleset progressions must list 1..={MAX_PROGRESSIONS} progressions"
        )));
    }
    let scope = GrantScope::new(ruleset);
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    for progression in progressions {
        let id = &progression.id;
        if !crate::ir::is_id_part(id) {
            return Err(malformed(format!(
                "ruleset progression {id:?} id must be 1-32 bytes of a-z, 0-9 and _ starting with a-z"
            )));
        }
        if !seen.insert(id.as_str()) {
            return Err(malformed(format!(
                "ruleset progression {id:?} appears twice"
            )));
        }
        if progression.name.is_empty() {
            return Err(malformed(format!(
                "ruleset progression {id:?} name must be nonempty"
            )));
        }
        if let Some(xp) = &progression.xp_stat {
            if !is_base_int_stat(ruleset, xp) || *xp == ruleset.health_stat {
                return Err(malformed(format!(
                    "ruleset progression {id:?} xp_stat {xp:?} must name a declared int stat that is neither health nor derived"
                )));
            }
        }
        if progression.levels.is_empty() || progression.levels.len() > MAX_LEVELS {
            return Err(malformed(format!(
                "ruleset progression {id:?} levels must list 1..={MAX_LEVELS} levels"
            )));
        }
        let mut before: Option<i32> = None;
        for (index, level) in progression.levels.iter().enumerate() {
            let k = index + 1;
            if level.threshold.is_some() != progression.xp_stat.is_some() {
                return Err(malformed(format!(
                    "ruleset progression {id:?} level {k} must have a threshold exactly when the progression has an xp_stat"
                )));
            }
            if let Some(threshold) = level.threshold {
                if before.is_some_and(|previous| threshold <= previous) {
                    return Err(malformed(format!(
                        "ruleset progression {id:?} level {k} threshold must be greater than the level before"
                    )));
                }
                before = Some(threshold);
            }
            check_grants(
                &level.grants,
                &format!("ruleset progression {id:?} level {k}"),
                &scope,
            )?;
        }
    }
    for choice in ruleset.choices.iter().flatten() {
        let crate::ChoiceKindWire::Points(points) = &choice.kind else {
            continue;
        };
        for point in &points.stats {
            if scope.xp_stats.contains(point.stat.as_str()) {
                return Err(malformed(format!(
                    "ruleset choice {:?} points stat {:?} is a progression's xp_stat; only level.award changes it",
                    choice.id, point.stat
                )));
            }
        }
    }
    Ok(())
}
