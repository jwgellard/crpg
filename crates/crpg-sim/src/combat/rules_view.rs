//! The rules view of one creature record outside an encounter (T181, ADR-0039 A1.8).

use std::collections::BTreeMap;

use crpg_core::{EntityId, Interners};
use crpg_data::Ruleset;
use crpg_rules::{ModTypeId, ModifierPipeline, QueryContext, RollTag, StackingPolicy};

use crate::world::World;

use super::convert::{int_definitions, int_stats, query_int};
use super::definition::{COMBAT_BONUS_MOD_TYPE, COMBAT_ROLL_TAG, DERIVED_PRECONDITION};
use super::view::{entity_view, EntityView, ViewSource};
use super::Folds;

/// One creature record's rules view outside an encounter (ADR-0039 A1.8).
/// Owns a scratch interner; nothing in it reaches the world.
#[derive(Debug, Clone)]
pub struct RulesView {
    entity: EntityId,
    scratch: Interners,
    pipeline: ModifierPipeline,
    view: EntityView,
    declared: Vec<String>,
}

impl RulesView {
    /// The entity this view describes.
    pub fn entity(&self) -> EntityId {
        self.entity
    }

    /// The fully modified value of `stat`: the health stat, a base
    /// attribute or a derived `Int` stat of the ruleset.
    pub fn int(&self, stat: &str) -> Result<i32, RulesViewError> {
        if !self.declared.iter().any(|name| name == stat) {
            return Err(RulesViewError::UnknownStat {
                stat: stat.to_owned(),
            });
        }
        let context = QueryContext {
            entity: self.entity,
            stats: &self.view.stats,
            tags: &self.view.tags,
            modifiers: &self.view.modifiers,
        };
        match query_int(&self.pipeline, self.entity, stat, &self.scratch, &context) {
            Some(value) => Ok(value),
            None => Err(RulesViewError::StatEvaluation {
                stat: stat.to_owned(),
            }),
        }
    }

    /// Whether the view's tag projection holds `tag`.
    pub fn has_tag(&self, tag: &str) -> bool {
        self.scratch
            .tag(tag)
            .is_some_and(|handle| self.view.tags.contains(&handle))
    }
}

/// Builds the rules view of the creature record `entity` under `ruleset`.
///
/// # Panics
/// With `DERIVED_PRECONDITION`'s text when `ruleset`'s derived formulas
/// break data's read-time rules, as `start_encounter` does.
pub fn record_view(
    world: &World,
    entity: EntityId,
    ruleset: &Ruleset,
) -> Result<RulesView, RulesViewError> {
    if world.combatants().get(entity).is_some() {
        return Err(RulesViewError::Combatant { entity });
    }
    let Some(record) = world.creatures().get(entity) else {
        return Err(RulesViewError::NoRecord { entity });
    };
    let layout = int_stats(ruleset);
    let names_agree = record.attributes.len() == layout.attribute_names.len()
        && record
            .attributes
            .iter()
            .zip(&layout.attribute_names)
            .all(|((name, _), declared)| name == declared);
    if record.ruleset != ruleset.id || !names_agree {
        return Err(RulesViewError::RulesetMismatch { entity });
    }
    let mut scratch = world.interners().clone();
    let definitions = int_definitions(
        &ruleset.health_stat,
        &layout.attribute_names,
        &layout.derived,
        &mut scratch,
    );
    let mut policies = BTreeMap::new();
    policies.insert(
        ModTypeId(COMBAT_BONUS_MOD_TYPE.to_owned()),
        StackingPolicy::StackAll,
    );
    let pipeline = ModifierPipeline::new(definitions, policies)
        .unwrap_or_else(|_| panic!("{DERIVED_PRECONDITION}"));
    let roll_tag = RollTag(scratch.intern_tag(COMBAT_ROLL_TAG));
    let view = entity_view(
        &ruleset.health_stat,
        &ViewSource::record(record),
        roll_tag,
        Folds {
            roll: true,
            dc: true,
        },
        &mut scratch,
    );
    let mut declared = vec![ruleset.health_stat.clone()];
    declared.extend(layout.attribute_names);
    declared.extend(layout.derived.iter().map(|stat| stat.name.clone()));
    Ok(RulesView {
        entity,
        scratch,
        pipeline,
        view,
        declared,
    })
}

/// Why a record view or one of its stats is refused (A1.8).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RulesViewError {
    /// `entity` is a combatant; the encounter's action plan is its view.
    Combatant {
        /// The combatant entity.
        entity: EntityId,
    },
    /// `entity` holds no creature record.
    NoRecord {
        /// The entity without a record.
        entity: EntityId,
    },
    /// The record's ruleset id or attribute names differ from the ruleset's.
    RulesetMismatch {
        /// The record entity.
        entity: EntityId,
    },
    /// `stat` is not the health stat, an attribute or a derived `Int` stat.
    UnknownStat {
        /// The unknown stat name.
        stat: String,
    },
    /// The kernel query of `stat` failed (a zero divisor).
    StatEvaluation {
        /// The stat whose query failed.
        stat: String,
    },
}

impl std::fmt::Display for RulesViewError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Combatant { .. } => write!(f, "Combatant at rules_view/entity"),
            Self::NoRecord { .. } => write!(f, "NoRecord at rules_view/entity"),
            Self::RulesetMismatch { .. } => write!(f, "RulesetMismatch at rules_view/ruleset"),
            Self::UnknownStat { .. } => write!(f, "UnknownStat at rules_view/stat"),
            Self::StatEvaluation { .. } => write!(f, "StatEvaluation at rules_view/stat"),
        }
    }
}

impl std::error::Error for RulesViewError {}
