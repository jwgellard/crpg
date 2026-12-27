//! A closed tag and stat condition shape (ADR-0039 A.4; T171a1).
//!
//! `has_tag`, `not`, `all` and `any` map one to one onto the rules kernel's
//! tag condition; `stat` reads an `int` stat of a whole entity and is judged
//! only where the contract allows it. No run time lives here, and this crate
//! never depends on `crpg-rules`: the two limits below mirror the kernel's
//! `MAX_CONDITION_NODES` and `MAX_CONDITION_DEPTH`.

use crate::DataError;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Nodes in one condition, mirroring `crpg_rules::MAX_CONDITION_NODES`.
pub const MAX_CONDITION_NODES: usize = 256;
/// Depth of one condition (root is 1), mirroring `crpg_rules::MAX_CONDITION_DEPTH`.
pub const MAX_CONDITION_DEPTH: usize = 32;

/// A closed tag and stat condition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(
    tag = "type",
    content = "value",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum ConditionWire {
    /// The subject holds the tag.
    HasTag(String),
    /// The subject's `int` stat compares true against a constant.
    Stat {
        /// Declared `int` stat name.
        stat: String,
        /// The comparison.
        op: CompareWire,
        /// The constant compared against.
        value: i32,
    },
    /// True when the inner condition is false.
    Not(Box<ConditionWire>),
    /// True when every inner condition is true; empty is true.
    All(Vec<ConditionWire>),
    /// True when any inner condition is true; empty is false.
    Any(Vec<ConditionWire>),
}

/// How a stat leaf compares with its constant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CompareWire {
    /// The stat is greater than or equal to the constant.
    AtLeast,
    /// The stat is less than or equal to the constant.
    AtMost,
}

impl ConditionWire {
    /// `(nodes, depth)` of this condition; the root has depth 1. Counted with
    /// an explicit stack, so no input recurses.
    pub fn shape(&self) -> (usize, usize) {
        let mut nodes = 0usize;
        let mut depth = 0usize;
        let mut stack: Vec<(&ConditionWire, usize)> = vec![(self, 1)];
        while let Some((node, at)) = stack.pop() {
            nodes += 1;
            depth = depth.max(at);
            match node {
                ConditionWire::HasTag(_) | ConditionWire::Stat { .. } => {}
                ConditionWire::Not(inner) => stack.push((inner, at + 1)),
                ConditionWire::All(items) | ConditionWire::Any(items) => {
                    stack.extend(items.iter().map(|item| (item, at + 1)));
                }
            }
        }
        (nodes, depth)
    }

    /// The `stat` leaves' names in pre-order, repeats kept.
    pub fn stats(&self) -> Vec<&str> {
        let mut names = Vec::new();
        let mut stack: Vec<&ConditionWire> = vec![self];
        while let Some(node) = stack.pop() {
            match node {
                ConditionWire::HasTag(_) => {}
                ConditionWire::Stat { stat, .. } => names.push(stat.as_str()),
                ConditionWire::Not(inner) => stack.push(inner),
                ConditionWire::All(items) | ConditionWire::Any(items) => {
                    stack.extend(items.iter().rev());
                }
            }
        }
        names
    }
}

/// Read-time checks of one condition (B-1); `what` starts each message and
/// `tags_only` refuses `stat` leaves.
pub(crate) fn check_condition(
    condition: &ConditionWire,
    what: &str,
    tags_only: bool,
) -> Result<(), DataError> {
    let (nodes, depth) = condition.shape();
    if nodes > MAX_CONDITION_NODES || depth > MAX_CONDITION_DEPTH {
        return Err(crate::error::malformed(format!(
            "{what} condition has more than {MAX_CONDITION_NODES} nodes or is deeper than {MAX_CONDITION_DEPTH}"
        )));
    }
    let mut stack: Vec<&ConditionWire> = vec![condition];
    while let Some(node) = stack.pop() {
        match node {
            ConditionWire::HasTag(tag) => {
                if tag.is_empty() {
                    return Err(crate::error::malformed(format!(
                        "{what} condition tag must be nonempty"
                    )));
                }
            }
            ConditionWire::Stat { stat, .. } => {
                if tags_only {
                    return Err(crate::error::malformed(format!(
                        "{what} condition may read tags only"
                    )));
                }
                if stat.is_empty() {
                    return Err(crate::error::malformed(format!(
                        "{what} condition stat must be nonempty"
                    )));
                }
            }
            ConditionWire::Not(inner) => stack.push(inner),
            ConditionWire::All(items) | ConditionWire::Any(items) => {
                stack.extend(items.iter().rev());
            }
        }
    }
    Ok(())
}
