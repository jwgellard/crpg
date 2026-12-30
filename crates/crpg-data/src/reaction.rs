//! Reactions: an ability a holder may use out of turn (ADR-0039 GD5; T171a3c).
//!
//! A reaction is an optional block on an ordinary ability: when it may fire
//! (`trigger`), how it is chosen (`choice`, `unanswered`) and what the reactor
//! must satisfy (`requires`). No run time lives here: F3 opens the window.

use crate::combat::{exact_keys, field};
use crate::{ConditionWire, DataError};
use crpg_core::Fx16_16;
use schemars::JsonSchema;
use serde::de;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// Defined trigger kinds and the reserved ones (GD5), in that order.
pub const REACTION_TRIGGER_KINDS: [&str; 2] = ["leaves_reach", "targeted"];
/// Trigger kinds a later task will define; named so an author learns they are planned.
pub const RESERVED_REACTION_TRIGGER_KINDS: [&str; 1] = ["attacked"];

/// When a reaction may fire. Adjacent `type`/`value`, snake case; the
/// `Deserialize` is hand-written so a reserved kind gets its own message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum ReactionTriggerWire {
    /// An opposed creature leaves `reach` of the reactor.
    LeavesReach {
        /// Raw fixed-point metres, positive.
        #[schemars(with = "i32")]
        #[schemars(extend("x-fixed-point" = true))]
        reach: Fx16_16,
    },
    /// An opposed creature's ability use names the reactor as its target.
    Targeted,
}

impl<'de> Deserialize<'de> for ReactionTriggerWire {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = Value::deserialize(deserializer)?;
        let kind = value
            .as_object()
            .and_then(|object| object.get("type"))
            .and_then(Value::as_str)
            .map(str::to_owned);
        let Some(kind) = kind else {
            return Err(de::Error::custom(
                "ability reaction trigger must be an object with a string type",
            ));
        };
        if RESERVED_REACTION_TRIGGER_KINDS.contains(&kind.as_str()) {
            return Err(de::Error::custom(format!(
                "ability reaction trigger kind {kind:?} is reserved"
            )));
        }
        if !REACTION_TRIGGER_KINDS.contains(&kind.as_str()) {
            return Err(de::Error::custom(format!(
                "unknown ability reaction trigger kind {kind:?}"
            )));
        }
        let map: BTreeMap<String, Value> =
            serde_json::from_value(value).map_err(de::Error::custom)?;
        match kind.as_str() {
            "leaves_reach" => {
                exact_keys::<D>(&map, &["type", "value"])?;
                let inner: BTreeMap<String, Value> = field::<D, _>(&map, "value")?;
                exact_keys::<D>(&inner, &["reach"])?;
                let reach: Fx16_16 = field::<D, _>(&inner, "reach")?;
                Ok(ReactionTriggerWire::LeavesReach { reach })
            }
            _ => {
                exact_keys::<D>(&map, &["type"])?;
                Ok(ReactionTriggerWire::Targeted)
            }
        }
    }
}

/// Whether a reaction is offered to its controller or taken at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ReactionChoiceWire {
    /// Offered to whoever controls the reactor.
    Ask,
    /// Taken whenever it can be.
    Auto,
}

/// What silence means for an `ask` reaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ReactionUnansweredWire {
    /// The reaction is skipped.
    Pass,
    /// The reaction is taken.
    Use,
}

/// When the holder of this ability may use it out of turn, and how it is chosen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReactionWire {
    /// What opens the window.
    pub trigger: ReactionTriggerWire,
    /// Whether the reaction is asked or automatic.
    pub choice: ReactionChoiceWire,
    /// `ask` only; absent means pass.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unanswered: Option<ReactionUnansweredWire>,
    /// A condition on the reactor, tags and stats; absent means none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requires: Option<ConditionWire>,
}

fn malformed(message: impl std::fmt::Display) -> DataError {
    crate::error::malformed(message)
}

/// Read-time rules of an ability's reaction (B-14); first failure wins.
pub(crate) fn validate_reaction_local(ability: &crate::Ability) -> Result<(), DataError> {
    let Some(reaction) = &ability.reaction else {
        return Ok(());
    };
    if let ReactionTriggerWire::LeavesReach { reach } = &reaction.trigger {
        if reach.to_raw() < 1 {
            return Err(malformed("ability reaction reach must be positive"));
        }
        if ability
            .range
            .is_some_and(|range| reach.to_raw() > range.to_raw())
        {
            return Err(malformed(
                "ability reaction reach must not exceed the ability's range",
            ));
        }
    }
    if reaction.unanswered.is_some() && reaction.choice == ReactionChoiceWire::Auto {
        return Err(malformed("ability reaction unanswered needs choice ask"));
    }
    if let Some(requires) = &reaction.requires {
        crate::condition::check_condition(requires, "ability reaction", false)?;
    }
    Ok(())
}
