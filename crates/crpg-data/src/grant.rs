//! The closed grant vocabulary and authored options of a ruleset (ADR-0039
//! GD3; T171a2a).
//!
//! A grant changes the record of a creature: a stat, a tag, an ability, an
//! effect, items, a pool's size, a named choice, or the next level of another
//! progression. An option is a named package of grants; race, class,
//! background, perk and spell are all options and the shape has no such word.
//! No run time lives here: F3 applies grants in authored order.

use crate::{ConditionWire, DataError, ExprWire, Ruleset, StatKindWire, StatValueWire};
use crpg_core::Ulid;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Grants in one list.
pub const MAX_GRANTS: usize = 256;
/// Options in one ruleset.
pub const MAX_OPTIONS: usize = 1024;
/// Choices in one ruleset.
pub const MAX_CHOICES: usize = 1024;
/// Stats in one points choice.
pub const MAX_POINT_STATS: usize = 64;
/// Entries in one cost table.
pub const MAX_POINT_COSTS: usize = 256;

/// One grant (ADR-0039 GD3); grants apply in authored order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(
    tag = "type",
    content = "value",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum GrantWire {
    /// Changes a base `int` stat.
    Stat(StatGrantWire),
    /// Adds a tag to the record.
    Tag(String),
    /// Adds an ability of the ruleset to the record.
    Ability(
        #[schemars(with = "crate::schema::UlidText")]
        #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_ABILITY)))]
        Ulid,
    ),
    /// Attaches an effect whose lifetime is `permanent` or `until_rest`.
    Effect(
        #[schemars(with = "crate::schema::UlidText")]
        #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_EFFECT)))]
        Ulid,
    ),
    /// Adds items, some of them equipped.
    Items(ItemsGrantWire),
    /// Raises the size of a pool of this ruleset.
    Pool(PoolGrantWire),
    /// Asks a declared choice.
    Choice(String),
    /// Takes the next level of a declared progression.
    Advance(String),
}

/// A stat change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StatGrantWire {
    /// A declared base `int` stat.
    pub stat: String,
    /// How the value applies.
    pub op: GrantOpWire,
    /// The amount, or the new base value.
    pub value: i32,
}

/// How a stat grant applies its value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum GrantOpWire {
    /// Adds the value to the base value.
    Add,
    /// Replaces the base value.
    Set,
}

/// Items added to a record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ItemsGrantWire {
    /// Item prefabs added, in order; a repeat adds another instance.
    #[schemars(with = "Vec<crate::schema::UlidText>")]
    #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_ITEM)))]
    pub inventory: Vec<Ulid>,
    /// The part of `inventory` that is also equipped; absent means none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<Vec<crate::schema::UlidText>>")]
    #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_ITEM)))]
    pub equipped: Option<Vec<Ulid>>,
}

/// A pool's size raised.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PoolGrantWire {
    /// A pool template of this ruleset.
    #[schemars(with = "crate::schema::UlidText")]
    #[schemars(extend("x-ref-kinds" = crate::inventory::POOL_REF_KINDS))]
    pub pool: Ulid,
    /// How much the maximum rises; at least one.
    pub amount: u32,
}

/// One authored option: a package, class, perk, spell or lifepath answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OptionWire {
    /// The option's id, unique in the ruleset; a lowercase id part.
    pub id: String,
    /// Locale key for the display name.
    #[schemars(extend("x-locale-key" = true))]
    pub name: String,
    /// Selection tags a choice may offer options by; may be empty.
    pub tags: Vec<String>,
    /// Grants applied in authored order.
    pub grants: Vec<GrantWire>,
    /// Condition on the record, tags and stats; absent means none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requires: Option<ConditionWire>,
    /// Whether the option may be taken again; absent means false.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repeatable: Option<bool>,
}

/// One named choice: the answer key of a player's command (ADR-0039 L4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChoiceWire {
    /// The choice's id, unique in the ruleset; a lowercase id part.
    pub id: String,
    /// Locale key for the display name.
    #[schemars(extend("x-locale-key" = true))]
    pub name: String,
    /// What is chosen.
    pub kind: ChoiceKindWire,
}

/// What a choice asks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(
    tag = "type",
    content = "value",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum ChoiceKindWire {
    /// Pick options.
    Options(PickWire),
    /// Distribute points over stats.
    Points(PointsWire),
}

/// Pick `count` options from a source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PickWire {
    /// How many options are picked; at least one.
    pub count: u32,
    /// Where the offered options come from.
    pub from: OptionSourceWire,
}

/// The options a pick offers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(
    tag = "type",
    content = "value",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum OptionSourceWire {
    /// These option ids, in this order.
    List(Vec<String>),
    /// Every option holding this tag, in `options` order.
    Tagged(String),
}

/// Distribute points over stats under a budget.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PointsWire {
    /// How many points there are, read over the record before the points land.
    pub budget: ExprWire,
    /// The stats points may go to, in order.
    pub stats: Vec<PointStatWire>,
}

/// One stat of a points choice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PointStatWire {
    /// A declared base `int` stat.
    pub stat: String,
    /// The most points it takes; at least one.
    pub max: u32,
    /// The k-th point costs `costs[min(k, len - 1)]`; the last entry repeats.
    pub costs: Vec<u32>,
}

/// The names `check_grants` resolves against: the ids authored in `choices`
/// and `progressions`, and the progressions' `xp_stat`s.
pub(crate) struct GrantScope<'a> {
    /// The ruleset the grants belong to.
    pub ruleset: &'a Ruleset,
    /// Ids authored in `choices`.
    pub choices: BTreeSet<&'a str>,
    /// Ids authored in `progressions`.
    pub progressions: BTreeSet<&'a str>,
    /// The `xp_stat`s authored in `progressions`.
    pub xp_stats: BTreeSet<&'a str>,
}

impl<'a> GrantScope<'a> {
    /// The scope of `ruleset`.
    pub(crate) fn new(ruleset: &'a Ruleset) -> Self {
        GrantScope {
            ruleset,
            choices: ruleset
                .choices
                .iter()
                .flatten()
                .map(|choice| choice.id.as_str())
                .collect(),
            progressions: ruleset
                .progressions
                .iter()
                .flatten()
                .map(|progression| progression.id.as_str())
                .collect(),
            xp_stats: ruleset
                .progressions
                .iter()
                .flatten()
                .filter_map(|progression| progression.xp_stat.as_deref())
                .collect(),
        }
    }
}

fn malformed(message: impl std::fmt::Display) -> DataError {
    crate::error::malformed(message)
}

/// True when `name` is a declared `int` stat with no `derived` expression.
pub(crate) fn is_base_int_stat(ruleset: &Ruleset, name: &str) -> bool {
    ruleset.stats.iter().any(|decl| {
        decl.name == name && matches!(decl.kind, StatKindWire::Int) && decl.derived.is_none()
    })
}

/// True when `name` is a declared `int` stat, derived or not.
pub(crate) fn is_int_stat(ruleset: &Ruleset, name: &str) -> bool {
    ruleset
        .stats
        .iter()
        .any(|decl| decl.name == name && matches!(decl.kind, StatKindWire::Int))
}

/// Read-time rules of one grant list (B-2); `what` starts each message.
pub(crate) fn check_grants(
    grants: &[GrantWire],
    what: &str,
    scope: &GrantScope<'_>,
) -> Result<(), DataError> {
    if grants.len() > MAX_GRANTS {
        return Err(malformed(format!(
            "{what} grants must list at most {MAX_GRANTS} grants"
        )));
    }
    let ruleset = scope.ruleset;
    let mut choices: BTreeSet<&str> = BTreeSet::new();
    for grant in grants {
        match grant {
            GrantWire::Stat(stat) => {
                if !is_base_int_stat(ruleset, &stat.stat) {
                    return Err(malformed(format!(
                        "{what} grant stat {:?} must name a declared int stat that is not derived",
                        stat.stat
                    )));
                }
                if scope.xp_stats.contains(stat.stat.as_str()) {
                    return Err(malformed(format!(
                        "{what} grant stat {:?} is a progression's xp_stat; only level.award changes it",
                        stat.stat
                    )));
                }
            }
            GrantWire::Tag(tag) => {
                if tag.is_empty() {
                    return Err(malformed(format!("{what} grant tag must be nonempty")));
                }
            }
            GrantWire::Ability(ability) => {
                if !ruleset.abilities.contains(ability) {
                    return Err(malformed(format!(
                        "{what} grant ability {ability} is not in this ruleset's abilities"
                    )));
                }
            }
            GrantWire::Effect(_) => {}
            GrantWire::Items(items) => check_items(items, what)?,
            GrantWire::Pool(pool) => {
                if !ruleset
                    .pools
                    .iter()
                    .any(|template| template.id == pool.pool)
                {
                    return Err(malformed(format!(
                        "{what} grant pool {}, which this ruleset does not declare",
                        pool.pool
                    )));
                }
                if pool.amount == 0 {
                    return Err(malformed(format!(
                        "{what} grant pool amount must be at least one"
                    )));
                }
            }
            GrantWire::Choice(choice) => {
                if !scope.choices.contains(choice.as_str()) {
                    return Err(malformed(format!(
                        "{what} grant choice {choice:?}, which this ruleset does not declare"
                    )));
                }
                if !choices.insert(choice.as_str()) {
                    return Err(malformed(format!("{what} grants choice {choice:?} twice")));
                }
            }
            GrantWire::Advance(progression) => {
                if !scope.progressions.contains(progression.as_str()) {
                    return Err(malformed(format!(
                        "{what} grant advance {progression:?}, which this ruleset does not declare"
                    )));
                }
            }
        }
    }
    Ok(())
}

/// G5 to G7: the items of one grant; `equipped` is a sub-multiset of `inventory`.
fn check_items(items: &ItemsGrantWire, what: &str) -> Result<(), DataError> {
    if items.inventory.is_empty() {
        return Err(malformed(format!(
            "{what} grant items inventory must list at least one item"
        )));
    }
    let Some(equipped) = &items.equipped else {
        return Ok(());
    };
    if equipped.is_empty() {
        return Err(malformed(format!(
            "{what} grant items equipped must list at least one item"
        )));
    }
    let mut carried: BTreeMap<Ulid, usize> = BTreeMap::new();
    for item in &items.inventory {
        *carried.entry(*item).or_default() += 1;
    }
    let mut used: BTreeMap<Ulid, usize> = BTreeMap::new();
    for item in equipped {
        let times = used.entry(*item).or_default();
        *times += 1;
        let held = carried.get(item).copied().unwrap_or(0);
        if *times > held {
            return Err(malformed(format!(
                "{what} grant items equipped item {item} is not in its inventory: it holds it {held} times"
            )));
        }
    }
    Ok(())
}

/// Read-time rules of a ruleset's options (B-3); first failure wins.
pub(crate) fn validate_options_local(ruleset: &Ruleset) -> Result<(), DataError> {
    let Some(options) = &ruleset.options else {
        return Ok(());
    };
    if options.is_empty() || options.len() > MAX_OPTIONS {
        return Err(malformed(format!(
            "ruleset options must list 1..={MAX_OPTIONS} options"
        )));
    }
    let scope = GrantScope::new(ruleset);
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    for option in options {
        let id = &option.id;
        if !crate::ir::is_id_part(id) {
            return Err(malformed(format!(
                "ruleset option {id:?} id must be 1-32 bytes of a-z, 0-9 and _ starting with a-z"
            )));
        }
        if !seen.insert(id.as_str()) {
            return Err(malformed(format!("ruleset option {id:?} appears twice")));
        }
        if option.name.is_empty() {
            return Err(malformed(format!(
                "ruleset option {id:?} name must be nonempty"
            )));
        }
        let mut tags: BTreeSet<&str> = BTreeSet::new();
        if !option
            .tags
            .iter()
            .all(|tag| !tag.is_empty() && tags.insert(tag.as_str()))
        {
            return Err(malformed(format!(
                "ruleset option {id:?} tags must be distinct and nonempty"
            )));
        }
        let what = format!("ruleset option {id:?}");
        if let Some(requires) = &option.requires {
            crate::condition::check_condition(requires, &what, false)?;
            for stat in requires.stats() {
                if !is_int_stat(ruleset, stat) {
                    return Err(malformed(format!(
                        "ruleset option {id:?} condition reads {stat:?}, which is not a declared int stat"
                    )));
                }
            }
        }
        check_grants(&option.grants, &what, &scope)?;
    }
    Ok(())
}

/// Read-time rules of a ruleset's choices (B-7 to B-9); first failure wins.
pub(crate) fn validate_choices_local(ruleset: &Ruleset) -> Result<(), DataError> {
    let Some(choices) = &ruleset.choices else {
        return Ok(());
    };
    if choices.is_empty() || choices.len() > MAX_CHOICES {
        return Err(malformed(format!(
            "ruleset choices must list 1..={MAX_CHOICES} choices"
        )));
    }
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    for choice in choices {
        let id = &choice.id;
        if !crate::ir::is_id_part(id) {
            return Err(malformed(format!(
                "ruleset choice {id:?} id must be 1-32 bytes of a-z, 0-9 and _ starting with a-z"
            )));
        }
        if !seen.insert(id.as_str()) {
            return Err(malformed(format!("ruleset choice {id:?} appears twice")));
        }
        if choice.name.is_empty() {
            return Err(malformed(format!(
                "ruleset choice {id:?} name must be nonempty"
            )));
        }
        match &choice.kind {
            ChoiceKindWire::Options(pick) => check_pick(ruleset, id, pick)?,
            ChoiceKindWire::Points(points) => check_points(ruleset, id, points)?,
        }
    }
    Ok(())
}

/// B-8: an options choice.
fn check_pick(ruleset: &Ruleset, id: &str, pick: &PickWire) -> Result<(), DataError> {
    if pick.count == 0 {
        return Err(malformed(format!(
            "ruleset choice {id:?} count must be at least one"
        )));
    }
    let options = ruleset.options.as_deref().unwrap_or_default();
    let offered = match &pick.from {
        OptionSourceWire::List(list) => {
            let mut seen: BTreeSet<&str> = BTreeSet::new();
            let valid = !list.is_empty()
                && list.len() <= MAX_OPTIONS
                && list.iter().all(|name| {
                    seen.insert(name.as_str()) && options.iter().any(|option| option.id == *name)
                });
            if !valid {
                return Err(malformed(format!(
                    "ruleset choice {id:?} list must name 1..={MAX_OPTIONS} distinct declared options"
                )));
            }
            list.len()
        }
        OptionSourceWire::Tagged(tag) => {
            let held = options
                .iter()
                .filter(|option| option.tags.iter().any(|held| held == tag))
                .count();
            if tag.is_empty() || held == 0 {
                return Err(malformed(format!(
                    "ruleset choice {id:?} tag must be nonempty and held by a declared option"
                )));
            }
            held
        }
    };
    if pick.count as usize > offered {
        return Err(malformed(format!(
            "ruleset choice {id:?} count {} is more than the {offered} options it offers",
            pick.count
        )));
    }
    Ok(())
}

/// B-9: a points choice.
fn check_points(ruleset: &Ruleset, id: &str, points: &PointsWire) -> Result<(), DataError> {
    if points.stats.is_empty() || points.stats.len() > MAX_POINT_STATS {
        return Err(malformed(format!(
            "ruleset choice {id:?} points must list 1..={MAX_POINT_STATS} stats"
        )));
    }
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    for point in &points.stats {
        let stat = &point.stat;
        if !is_base_int_stat(ruleset, stat) {
            return Err(malformed(format!(
                "ruleset choice {id:?} points stat {stat:?} must name a declared int stat that is not derived"
            )));
        }
        if !seen.insert(stat.as_str()) {
            return Err(malformed(format!(
                "ruleset choice {id:?} points stat {stat:?} appears twice"
            )));
        }
        if point.max == 0 {
            return Err(malformed(format!(
                "ruleset choice {id:?} points stat {stat:?} max must be at least one"
            )));
        }
        if point.costs.is_empty() || point.costs.len() > MAX_POINT_COSTS {
            return Err(malformed(format!(
                "ruleset choice {id:?} points stat {stat:?} costs must list 1..={MAX_POINT_COSTS} entries"
            )));
        }
    }
    if crate::combat::expr_node_count(&points.budget).is_none() {
        return Err(malformed(format!(
            "ruleset choice {id:?} budget must be at most {} nodes and {} deep",
            crate::MAX_EXPR_NODES,
            crate::MAX_EXPR_DEPTH
        )));
    }
    let mut stack: Vec<&ExprWire> = vec![&points.budget];
    while let Some(node) = stack.pop() {
        match node {
            ExprWire::Literal(value) => {
                if !matches!(value, StatValueWire::Int(_)) {
                    return Err(malformed(format!(
                        "ruleset choice {id:?} budget literals must be int"
                    )));
                }
            }
            ExprWire::Stat(name) => {
                if !is_int_stat(ruleset, name) {
                    return Err(malformed(format!(
                        "ruleset choice {id:?} budget reads {name:?}, which is not a declared int stat"
                    )));
                }
            }
            other => {
                if let Some((left, right)) = crate::combat::binary_children(other) {
                    stack.push(right);
                    stack.push(left);
                }
            }
        }
    }
    Ok(())
}
