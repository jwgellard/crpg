//! The closed grant vocabulary and authored options of a ruleset (ADR-0039
//! GD3; T171a2a).
//!
//! A grant changes the record of a creature: a stat, a tag, an ability, an
//! effect, items, a pool's size, a named choice, or the next level of another
//! progression. An option is a named package of grants; race, class,
//! background, perk and spell are all options and the shape has no such word.
//! No run time lives here: F3 applies grants in authored order.

use crate::{ConditionWire, DataError, Ruleset, StatKindWire};
use crpg_core::Ulid;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Grants in one list.
pub const MAX_GRANTS: usize = 256;
/// Options in one ruleset.
pub const MAX_OPTIONS: usize = 1024;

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

/// The names `check_grants` resolves against; part b fills `choices`, part c
/// the other two.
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
            choices: BTreeSet::new(),
            progressions: BTreeSet::new(),
            xp_stats: BTreeSet::new(),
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
