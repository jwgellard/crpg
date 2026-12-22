//! The rules view of one creature record outside an encounter (T181, ADR-0039 A1.8).

use std::collections::BTreeMap;

use crpg_core::{EntityId, Interners, Ulid};
use crpg_data::Ruleset;
use crpg_rules::{
    resolve, Against, DiceExpr, ModTypeId, ModifierPipeline, OutcomeTable, QueryContext,
    ResolutionContext, ResolutionRequest, RollRequest, RollSpec, RollTag, StackingPolicy, TagSet,
};

use crate::world::World;

use super::convert::{int_definitions, int_stats, query_int};
use super::definition::{COMBAT_BONUS_MOD_TYPE, COMBAT_ROLL_TAG, DERIVED_PRECONDITION};
use super::view::{bonus_modifiers, entity_view, EntityView, ViewSource};
use super::{Folds, ResolutionResult, RulesError};

/// One creature record's rules view outside an encounter (ADR-0039 A1.8).
/// Owns a scratch interner; nothing in it reaches the world.
#[derive(Debug, Clone)]
pub struct RulesView {
    entity: EntityId,
    scratch: Interners,
    pipeline: ModifierPipeline,
    roll_tag: RollTag,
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
        roll_tag,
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

/// The named RNG stream every check outside an encounter draws on (A1.8).
pub const CHECK_ROLL_STREAM: &str = "check.roll";

/// One check by a creature record: dice plus bonus stats against a
/// difficulty (A1.8; ADR-0039 G7 (b)).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordCheck {
    /// Recorded as the source of the bonus modifiers (the asking line or operation).
    pub source: Ulid,
    /// Rolled on [`CHECK_ROLL_STREAM`].
    pub dice: DiceExpr,
    /// The zero-based raw die whose face is the natural face, if any.
    pub natural_die: Option<u32>,
    /// `Int` stats of the record added to the roll, in order; a repeat adds twice.
    pub bonus_stats: Vec<String>,
    /// The difficulty the total is measured against.
    pub dc: i32,
    /// The table applied to the margin and the natural face.
    pub outcome_table: OutcomeTable,
}

/// Why a check is refused; the world is unchanged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CheckError {
    /// The record view or a bonus stat is refused.
    View(RulesViewError),
    /// `crpg-rules`' `resolve` refused the request.
    Resolution(RulesError),
}

impl std::fmt::Display for CheckError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::View(error) => write!(f, "{error}"),
            Self::Resolution(error) => write!(f, "Resolution at check: {error}"),
        }
    }
}

impl std::error::Error for CheckError {}

/// Resolves `check` for the creature record `entity` on [`CHECK_ROLL_STREAM`].
///
/// # Panics
/// As [`record_view`].
pub fn roll_check(
    world: &mut World,
    ruleset: &Ruleset,
    entity: EntityId,
    check: &RecordCheck,
) -> Result<ResolutionResult, CheckError> {
    let mut view = record_view(world, entity, ruleset).map_err(CheckError::View)?;
    let mut values = Vec::with_capacity(check.bonus_stats.len());
    for name in &check.bonus_stats {
        let value = view.int(name).map_err(CheckError::View)?;
        values.push(value);
    }
    let roll_tag = view.roll_tag;
    let synthetic = bonus_modifiers(check.source, &values, roll_tag, &view.view.modifiers);
    view.view.modifiers.extend(synthetic);
    let request = ResolutionRequest {
        roll: RollRequest {
            actor: entity,
            roll: RollSpec::Dice(check.dice.clone()),
            bonus_target: roll_tag,
            natural_die: check.natural_die,
            stream: CHECK_ROLL_STREAM.to_owned(),
            tags: TagSet::new(),
        },
        target: None,
        against: Against::Dc {
            value: check.dc,
            owner: entity,
            modifier_target: roll_tag,
        },
        outcome_table: check.outcome_table.id(),
    };
    let mut entities = BTreeMap::new();
    entities.insert(
        entity,
        QueryContext {
            entity,
            stats: &view.view.stats,
            tags: &view.view.tags,
            modifiers: &view.view.modifiers,
        },
    );
    let context = ResolutionContext {
        pipeline: &view.pipeline,
        entities: &entities,
        outcome_table: &check.outcome_table,
    };
    resolve(&request, &context, world.rng_mut()).map_err(CheckError::Resolution)
}
