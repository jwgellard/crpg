//! Character creation of a ruleset (ADR-0039 GD1, GD3; T171a2d).
//!
//! Creation is an ordered list of steps, each a `choose` of a named choice or a
//! `grant` of fixed grants, plus pre-mades: an authored creature and authored
//! answers. The reserved `roll` step kind is refused with its own message. No
//! run time lives here: F3 runs the steps.

use crate::combat::field;
use crate::grant::{check_grants, GrantScope};
use crate::{ChoiceKindWire, DataError, GrantWire, OptionSourceWire, Ruleset};
use crpg_core::Ulid;
use schemars::JsonSchema;
use serde::de;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// Steps in one creation list.
pub const MAX_CREATION_STEPS: usize = 64;
/// Pre-mades in one ruleset.
pub const MAX_PREMADES: usize = 64;
/// The defined step kinds.
pub const CREATION_STEP_KINDS: [&str; 2] = ["choose", "grant"];
/// The reserved step kinds (GD1): named, never accepted.
pub const RESERVED_CREATION_STEP_KINDS: [&str; 1] = ["roll"];

/// Character creation: steps in order and optional pre-mades. `Deserialize` is
/// hand-written so an unknown or reserved step kind fails with a message naming
/// the kind and its pointer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreationWire {
    /// The steps, in order.
    pub steps: Vec<CreationStepWire>,
    /// Ready-made characters; absent means none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub premades: Option<Vec<PremadeWire>>,
}

/// One creation step.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(
    tag = "type",
    content = "value",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum CreationStepWire {
    /// Asks a declared choice.
    Choose(String),
    /// Applies fixed grants.
    Grant(Vec<GrantWire>),
}

/// A ready-made character: an authored creature and authored answers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PremadeWire {
    /// The creature the record is reseeded from.
    #[schemars(with = "crate::schema::UlidText")]
    #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_CREATURE)))]
    pub creature: Ulid,
    /// Choice id to answer; may be empty.
    pub answers: BTreeMap<String, AnswerWire>,
}

/// One answer to a choice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(
    tag = "type",
    content = "value",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum AnswerWire {
    /// Option ids, for an `options` choice.
    Options(Vec<String>),
    /// Stat name to points, for a `points` choice.
    Points(BTreeMap<String, u32>),
}

impl<'de> Deserialize<'de> for CreationWire {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut map = BTreeMap::<String, Value>::deserialize(deserializer)?;
        if let Some(key) = map
            .keys()
            .find(|key| !["steps", "premades"].contains(&key.as_str()))
        {
            return Err(de::Error::unknown_field(key, &["steps", "premades"]));
        }
        let Value::Array(raw) = field::<D, Value>(&map, "steps")? else {
            return Err(de::Error::custom("creation steps must be an array"));
        };
        let mut steps = Vec::with_capacity(raw.len());
        for (i, step) in raw.into_iter().enumerate() {
            let kind = step
                .as_object()
                .and_then(|object| object.get("type"))
                .and_then(Value::as_str)
                .map(str::to_owned);
            let Some(kind) = kind else {
                return Err(de::Error::custom(format!(
                    "creation step at /creation/steps/{i} must be an object with a string type"
                )));
            };
            if RESERVED_CREATION_STEP_KINDS.contains(&kind.as_str()) {
                return Err(de::Error::custom(format!(
                    "creation step kind {kind:?} at /creation/steps/{i} is reserved"
                )));
            }
            if !CREATION_STEP_KINDS.contains(&kind.as_str()) {
                return Err(de::Error::custom(format!(
                    "unknown creation step kind {kind:?} at /creation/steps/{i}"
                )));
            }
            let step = serde_json::from_value::<CreationStepWire>(step).map_err(|e| {
                de::Error::custom(format!("creation step at /creation/steps/{i}: {e}"))
            })?;
            steps.push(step);
        }
        let premades = match map.remove("premades") {
            None => None,
            Some(value) => Some(serde_json::from_value(value).map_err(de::Error::custom)?),
        };
        Ok(CreationWire { steps, premades })
    }
}

fn malformed(message: impl std::fmt::Display) -> DataError {
    crate::error::malformed(message)
}

/// Read-time rules of a ruleset's creation (B-17, B-18); first failure wins.
pub(crate) fn validate_creation_local(ruleset: &Ruleset) -> Result<(), DataError> {
    let Some(creation) = &ruleset.creation else {
        return Ok(());
    };
    if creation.steps.is_empty() || creation.steps.len() > MAX_CREATION_STEPS {
        return Err(malformed(format!(
            "ruleset creation steps must list 1..={MAX_CREATION_STEPS} steps"
        )));
    }
    let scope = GrantScope::new(ruleset);
    let mut chosen: BTreeSet<&str> = BTreeSet::new();
    for (i, step) in creation.steps.iter().enumerate() {
        match step {
            CreationStepWire::Choose(choice) => {
                if !scope.choices.contains(choice.as_str()) {
                    return Err(malformed(format!(
                        "creation step {i} chooses {choice:?}, which this ruleset does not declare"
                    )));
                }
                if !chosen.insert(choice.as_str()) {
                    return Err(malformed(format!(
                        "creation step {i} chooses {choice:?}, which an earlier step chooses"
                    )));
                }
            }
            CreationStepWire::Grant(grants) => {
                if grants.is_empty() {
                    return Err(malformed(format!(
                        "creation step {i} grant must list at least one grant"
                    )));
                }
                check_grants(grants, &format!("creation step {i}"), &scope)?;
            }
        }
    }
    let Some(premades) = &creation.premades else {
        return Ok(());
    };
    if premades.is_empty() || premades.len() > MAX_PREMADES {
        return Err(malformed(format!(
            "ruleset creation premades must list 1..={MAX_PREMADES} pre-mades"
        )));
    }
    let mut seen: BTreeSet<Ulid> = BTreeSet::new();
    for premade in premades {
        let id = premade.creature;
        if !seen.insert(id) {
            return Err(malformed(format!(
                "ruleset creation premade {id} appears twice"
            )));
        }
        for (key, answer) in &premade.answers {
            check_answer(ruleset, id, key, answer)?;
        }
    }
    Ok(())
}

/// B-18 (3) to (6): one answer of a pre-made.
fn check_answer(
    ruleset: &Ruleset,
    id: Ulid,
    key: &str,
    answer: &AnswerWire,
) -> Result<(), DataError> {
    let choice = ruleset
        .choices
        .iter()
        .flatten()
        .find(|choice| choice.id == key);
    let Some(choice) = choice else {
        return Err(malformed(format!(
            "ruleset creation premade {id} answers choice {key:?}, which this ruleset does not declare"
        )));
    };
    match (&choice.kind, answer) {
        (ChoiceKindWire::Options(pick), AnswerWire::Options(ids)) => {
            let options = ruleset.options.as_deref().unwrap_or_default();
            let offers = |name: &str| match &pick.from {
                OptionSourceWire::List(list) => list.iter().any(|offered| offered == name),
                OptionSourceWire::Tagged(tag) => options
                    .iter()
                    .any(|option| option.id == name && option.tags.contains(tag)),
            };
            let mut seen: BTreeSet<&str> = BTreeSet::new();
            let valid = !ids.is_empty()
                && ids.len() <= pick.count as usize
                && ids
                    .iter()
                    .all(|name| seen.insert(name.as_str()) && offers(name));
            if !valid {
                return Err(malformed(format!(
                    "ruleset creation premade {id} answers choice {key:?} with options that are not 1..={} distinct options it offers",
                    pick.count
                )));
            }
            Ok(())
        }
        (ChoiceKindWire::Points(points), AnswerWire::Points(given)) => {
            let valid = given.iter().all(|(stat, spent)| {
                points
                    .stats
                    .iter()
                    .any(|point| point.stat == *stat && *spent <= point.max)
            });
            if !valid {
                return Err(malformed(format!(
                    "ruleset creation premade {id} answers choice {key:?} with a stat it does not list or above its max"
                )));
            }
            Ok(())
        }
        _ => Err(malformed(format!(
            "ruleset creation premade {id} answers choice {key:?} with the wrong answer kind"
        ))),
    }
}
