//! Wire-to-runtime conversion: outcome and policy maps, refresh and stat reading, formula conversion (S1).

use std::collections::BTreeSet;

use crpg_core::{EntityId, Fx16_16, Interners};
use crpg_data::{
    Creature as AuthoredCreature, ExprWire, RefreshWire as AuthoredRefresh,
    Ruleset as AuthoredRuleset, StatKindWire, StatValueWire,
};
use crpg_rules::{
    Expr, ModifierPipeline, Outcome, QueryContext, RefreshTrigger, RestId as RulesRestId,
    StackingPolicy, StatBlock, StatDefinition, StatKind, StatValue,
};

use super::definition::{DerivedStat, IntFormula, DERIVED_PRECONDITION};
use super::error::CombatError;

/// Maps one authored outcome label to its runtime counterpart.
pub(super) fn map_outcome(outcome: crpg_data::OutcomeWire) -> Outcome {
    match outcome {
        crpg_data::OutcomeWire::CriticalSuccess => Outcome::CriticalSuccess,
        crpg_data::OutcomeWire::Success => Outcome::Success,
        crpg_data::OutcomeWire::Failure => Outcome::Failure,
        crpg_data::OutcomeWire::CriticalFailure => Outcome::CriticalFailure,
        crpg_data::OutcomeWire::Custom(byte) => Outcome::Custom(byte),
    }
}

/// Converts one authored refresh trigger to its runtime counterpart.
///
/// A zero tick period violates data's read-time validation, which owns
/// that invariant; encountering one here is a caller-contract breach.
pub(crate) fn convert_refresh(refresh: AuthoredRefresh) -> RefreshTrigger {
    match refresh {
        AuthoredRefresh::OnTurnStart => RefreshTrigger::OnTurnStart,
        AuthoredRefresh::OnRoundStart => RefreshTrigger::OnRoundStart,
        AuthoredRefresh::OnRest(rest) => RefreshTrigger::OnRest(RulesRestId(rest.0)),
        AuthoredRefresh::OnTick(period) => {
            assert!(
                period.0 != 0,
                "pool tick period is validated nonzero by data read-time checks"
            );
            RefreshTrigger::OnTick(period.0)
        }
        AuthoredRefresh::Never => RefreshTrigger::Never,
    }
}

/// The base stats and tags one prefab carries under one ruleset (T139 B3).
pub(crate) struct CreatureStats {
    /// Base non-health, non-derived `Int` stats in authored order.
    pub attributes: Vec<(String, i32)>,
    /// The health stat's value.
    pub health: u32,
    /// Non-derived `Fixed` values in authored order.
    pub fixed: Vec<(String, Fx16_16)>,
    /// Prefab tags, sorted and deduplicated.
    pub tags: Vec<String>,
}

/// Reads one prefab's stats and tags with start's per-creature errors in
/// start's order: `MissingStat`, `InvalidStatValue` and `ValueOverflow` for
/// each base `Int` stat in authored order, and `MissingStat` for an absent
/// base `Fixed` stat.
pub(crate) fn read_creature_stats(
    ruleset: &AuthoredRuleset,
    creature: &AuthoredCreature,
) -> Result<CreatureStats, CombatError> {
    use CombatError::{InvalidStatValue, MissingStat, ValueOverflow};

    let mut stats = Vec::with_capacity(ruleset.stats.len());
    let mut health = None;
    let mut fixed = Vec::new();
    for declaration in &ruleset.stats {
        if declaration.derived.is_some() {
            continue;
        }
        match &declaration.kind {
            StatKindWire::Int => {}
            StatKindWire::Fixed => {
                let value = creature.stats.get(&declaration.name).ok_or(MissingStat {
                    stat: declaration.name.clone(),
                })?;
                fixed.push((declaration.name.clone(), *value));
                continue;
            }
            _ => continue,
        }
        let authored = creature.stats.get(&declaration.name).ok_or(MissingStat {
            stat: declaration.name.clone(),
        })?;
        let raw = authored.to_raw();
        if raw % 65536 != 0 {
            return Err(InvalidStatValue {
                stat: declaration.name.clone(),
            });
        }
        let wide = i64::from(raw) / 65536;
        let value = i32::try_from(wide).map_err(|_| ValueOverflow)?;
        if declaration.name == ruleset.health_stat {
            if wide <= 0 {
                return Err(InvalidStatValue {
                    stat: declaration.name.clone(),
                });
            }
            let positive = u32::try_from(wide).map_err(|_| ValueOverflow)?;
            health = Some(positive);
        }
        stats.push((declaration.name.clone(), value));
    }
    let health = health.expect("the health stat names a declared stat");
    let mut tags = creature.tags.clone();
    tags.sort();
    tags.dedup();
    let mut attributes = Vec::with_capacity(stats.len());
    for (name, value) in &stats {
        if *name != ruleset.health_stat {
            attributes.push((name.clone(), *value));
        }
    }
    Ok(CreatureStats {
        attributes,
        health,
        fixed,
        tags,
    })
}

/// Maps one authored stacking policy to its runtime counterpart.
pub(super) fn map_policy(policy: crpg_data::PolicyWire) -> StackingPolicy {
    match policy {
        crpg_data::PolicyWire::StackAll => StackingPolicy::StackAll,
        crpg_data::PolicyWire::HighestBonusWorstPenalty => StackingPolicy::HighestBonusWorstPenalty,
        crpg_data::PolicyWire::HighestPriorityPerName => StackingPolicy::HighestPriorityPerName,
    }
}
/// A ruleset's `Int` stat layout (T137 B3, B4; A1.8).
pub(super) struct IntStats {
    /// Non-health, non-derived `Int` stat names in authored stat order.
    pub(super) attribute_names: Vec<String>,
    /// Derived `Int` stats in authored stat order.
    pub(super) derived: Vec<DerivedStat>,
}

/// Converts `ruleset.stats` as start always has (`start.rs:157–182`).
///
/// # Panics
/// With `DERIVED_PRECONDITION`'s text when a derived formula breaks data's
/// read-time rules, exactly as before.
pub(super) fn int_stats(ruleset: &AuthoredRuleset) -> IntStats {
    let int_names: BTreeSet<&str> = ruleset
        .stats
        .iter()
        .filter(|declaration| matches!(declaration.kind, StatKindWire::Int))
        .map(|declaration| declaration.name.as_str())
        .collect();
    let mut derived: Vec<DerivedStat> = Vec::new();
    for declaration in &ruleset.stats {
        if let (StatKindWire::Int, Some(formula)) = (&declaration.kind, &declaration.derived) {
            derived.push(DerivedStat {
                name: declaration.name.clone(),
                formula: convert_formula(formula, &int_names),
            });
        }
    }
    let attribute_names: Vec<String> = ruleset
        .stats
        .iter()
        .filter(|declaration| {
            matches!(declaration.kind, StatKindWire::Int)
                && declaration.derived.is_none()
                && declaration.name != ruleset.health_stat
        })
        .map(|declaration| declaration.name.clone())
        .collect();
    IntStats {
        attribute_names,
        derived,
    }
}

/// Converts one authored derived formula node for node (T137 B4).
///
/// Data owns two preconditions, asserted here: an `Int` formula holds only
/// `Int` literals, and it names only `Int` stats of the ruleset. A violation
/// panics with the data read-time text.
pub(super) fn convert_formula(expr: &ExprWire, int_names: &BTreeSet<&str>) -> IntFormula {
    let pair = |left: &ExprWire, right: &ExprWire| {
        (
            Box::new(convert_formula(left, int_names)),
            Box::new(convert_formula(right, int_names)),
        )
    };
    match expr {
        ExprWire::Literal(StatValueWire::Int(value)) => IntFormula::Literal(*value),
        ExprWire::Literal(_) => panic!("{DERIVED_PRECONDITION}"),
        ExprWire::Stat(name) => {
            if !int_names.contains(name.as_str()) {
                panic!("{DERIVED_PRECONDITION}");
            }
            IntFormula::Stat(name.clone())
        }
        ExprWire::Add { left, right } => {
            let (left, right) = pair(left, right);
            IntFormula::Add { left, right }
        }
        ExprWire::Subtract { left, right } => {
            let (left, right) = pair(left, right);
            IntFormula::Subtract { left, right }
        }
        ExprWire::Multiply { left, right } => {
            let (left, right) = pair(left, right);
            IntFormula::Multiply { left, right }
        }
        ExprWire::Divide { left, right } => {
            let (left, right) = pair(left, right);
            IntFormula::Divide { left, right }
        }
        ExprWire::Min { left, right } => {
            let (left, right) = pair(left, right);
            IntFormula::Min { left, right }
        }
        ExprWire::Max { left, right } => {
            let (left, right) = pair(left, right);
            IntFormula::Max { left, right }
        }
    }
}

/// Builds the kernel expression of one symbolic formula; every stat handle
/// comes from `scratch` (T137 D6).
fn formula_expr(formula: &IntFormula, scratch: &mut Interners) -> Expr {
    fn binary(
        left: &IntFormula,
        right: &IntFormula,
        scratch: &mut Interners,
    ) -> (Box<Expr>, Box<Expr>) {
        let left = formula_expr(left, scratch);
        let right = formula_expr(right, scratch);
        (Box::new(left), Box::new(right))
    }
    match formula {
        IntFormula::Literal(value) => Expr::Literal(StatValue::Int(*value)),
        IntFormula::Stat(name) => Expr::Stat(scratch.intern_stat(name)),
        IntFormula::Add { left, right } => {
            let (left, right) = binary(left, right, scratch);
            Expr::Add(left, right)
        }
        IntFormula::Subtract { left, right } => {
            let (left, right) = binary(left, right, scratch);
            Expr::Subtract(left, right)
        }
        IntFormula::Multiply { left, right } => {
            let (left, right) = binary(left, right, scratch);
            Expr::Multiply(left, right)
        }
        IntFormula::Divide { left, right } => {
            let (left, right) = binary(left, right, scratch);
            Expr::Divide(left, right)
        }
        IntFormula::Min { left, right } => {
            let (left, right) = binary(left, right, scratch);
            Expr::Min(left, right)
        }
        IntFormula::Max { left, right } => {
            let (left, right) = binary(left, right, scratch);
            Expr::Max(left, right)
        }
    }
}

/// The `Int` stat definitions of one operation (T137 B6): health and each
/// attribute as plain `Int`, then each derived stat with its formula. The
/// scratch interner issues handles in exactly that order.
pub(crate) fn int_definitions(
    health_stat: &str,
    attribute_names: &[String],
    derived: &[DerivedStat],
    scratch: &mut Interners,
) -> Vec<StatDefinition> {
    let mut definitions = Vec::with_capacity(1 + attribute_names.len() + derived.len());
    let health = scratch.intern_stat(health_stat);
    definitions.push(StatDefinition {
        id: health,
        kind: StatKind::Int,
        derived: None,
    });
    for name in attribute_names {
        let id = scratch.intern_stat(name);
        definitions.push(StatDefinition {
            id,
            kind: StatKind::Int,
            derived: None,
        });
    }
    let ids: Vec<_> = derived
        .iter()
        .map(|stat| scratch.intern_stat(&stat.name))
        .collect();
    for (stat, id) in derived.iter().zip(ids) {
        definitions.push(StatDefinition {
            id,
            kind: StatKind::Int,
            derived: Some(formula_expr(&stat.formula, scratch)),
        });
    }
    definitions
}

/// One combatant's base values (T137 B6): `health` holds the current health
/// and every attribute its stored value.
pub(super) fn base_block(
    health_stat: &str,
    health: u32,
    attributes: &[(String, i32)],
    scratch: &mut Interners,
) -> StatBlock {
    let mut block = StatBlock::new();
    let id = scratch.intern_stat(health_stat);
    block
        .insert(
            id,
            StatValue::Int(i32::try_from(health).unwrap_or(i32::MAX)),
        )
        .expect("combat stat counts are bounded");
    for (name, value) in attributes {
        let id = scratch.intern_stat(name);
        block
            .insert(id, StatValue::Int(*value))
            .expect("combat stat counts are bounded");
    }
    block
}

/// The fully modified `Int` value of one named stat, or `None` when the
/// kernel query fails (T137 D5).
pub(super) fn query_int(
    pipeline: &ModifierPipeline,
    entity: EntityId,
    name: &str,
    scratch: &Interners,
    context: &QueryContext<'_>,
) -> Option<i32> {
    let stat = scratch.stat(name)?;
    match pipeline.query(entity, stat, context) {
        Ok((StatValue::Int(value), _)) => Some(value),
        _ => None,
    }
}
