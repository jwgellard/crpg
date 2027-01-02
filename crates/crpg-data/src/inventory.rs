//! Shared typed identity and reference enumeration for validation and introspection.
//!
//! This private module is the single authority for which object identities exist,
//! where they live, and which typed fields carry object references. Both
//! [`validate`](crate::validate) and
//! [`explain_object`](crate::explain_object) consume these helpers so the two
//! consumers cannot grow independent field lists. Validation retains its
//! diagnostic messages, precedence, reachability, and sort policy; introspection
//! retains its report shape, subtree, and ordering rules.

use crate::{DataValue, Document, EventGraph, ObjectKind, OverrideValue, SourcePath};
use crpg_core::Ulid;
use std::collections::BTreeMap;

/// Every indexed object kind; untyped object references accept any of them.
pub(crate) const ALL_KINDS: [ObjectKind; 19] = [
    ObjectKind::Campaign,
    ObjectKind::World,
    ObjectKind::Area,
    ObjectKind::Creature,
    ObjectKind::Item,
    ObjectKind::Dialogue,
    ObjectKind::Quest,
    ObjectKind::Faction,
    ObjectKind::Placement,
    ObjectKind::Graph,
    ObjectKind::Node,
    ObjectKind::DialogueNode,
    ObjectKind::QuestState,
    ObjectKind::Ruleset,
    ObjectKind::Ability,
    ObjectKind::OutcomeTable,
    ObjectKind::Encounter,
    ObjectKind::Effect,
    ObjectKind::Prop,
];

pub(crate) static ALLOWED_WORLD: &[ObjectKind] = &[ObjectKind::World];
pub(crate) static ALLOWED_AREA: &[ObjectKind] = &[ObjectKind::Area];
/// Annotation-only: the four aggregate-owner sites carry no validation kind set.
pub(crate) static ALLOWED_CAMPAIGN: &[ObjectKind] = &[ObjectKind::Campaign];
pub(crate) static ALLOWED_PLACEMENT: &[ObjectKind] = &[ObjectKind::Placement];
pub(crate) static ALLOWED_FACTION: &[ObjectKind] = &[ObjectKind::Faction];
pub(crate) static ALLOWED_ITEM: &[ObjectKind] = &[ObjectKind::Item];
pub(crate) static ALLOWED_CREATURE: &[ObjectKind] = &[ObjectKind::Creature];
pub(crate) static ALLOWED_PREFAB: &[ObjectKind] =
    &[ObjectKind::Creature, ObjectKind::Item, ObjectKind::Prop];
pub(crate) static ALLOWED_CREATURE_PLACEMENT: &[ObjectKind] =
    &[ObjectKind::Creature, ObjectKind::Placement];
pub(crate) static ALLOWED_DIALOGUE_NODE: &[ObjectKind] = &[ObjectKind::DialogueNode];
pub(crate) static ALLOWED_DIALOGUE: &[ObjectKind] = &[ObjectKind::Dialogue];
pub(crate) static ALLOWED_QUEST: &[ObjectKind] = &[ObjectKind::Quest];
pub(crate) static ALLOWED_QUEST_STATE: &[ObjectKind] = &[ObjectKind::QuestState];
pub(crate) static ALLOWED_NODE: &[ObjectKind] = &[ObjectKind::Node];
pub(crate) static ALLOWED_GRAPH: &[ObjectKind] = &[ObjectKind::Graph];
pub(crate) static ALLOWED_ABILITY: &[ObjectKind] = &[ObjectKind::Ability];
pub(crate) static ALLOWED_TABLE: &[ObjectKind] = &[ObjectKind::OutcomeTable];
pub(crate) static ALLOWED_RULESET: &[ObjectKind] = &[ObjectKind::Ruleset];
pub(crate) static ALLOWED_EFFECT: &[ObjectKind] = &[ObjectKind::Effect];
pub(crate) static ALLOWED_OBJECT: &[ObjectKind] = &ALL_KINDS;

/// Report spelling of an object kind, shared by `explain_object` and the schema keywords.
pub(crate) fn kind_word(kind: ObjectKind) -> &'static str {
    match kind {
        ObjectKind::Campaign => "campaign",
        ObjectKind::World => "world",
        ObjectKind::Area => "area",
        ObjectKind::Creature => "creature",
        ObjectKind::Item => "item",
        ObjectKind::Dialogue => "dialogue",
        ObjectKind::Quest => "quest",
        ObjectKind::Faction => "faction",
        ObjectKind::Placement => "placement",
        ObjectKind::Graph => "graph",
        ObjectKind::Node => "node",
        ObjectKind::DialogueNode => "dialogue_node",
        ObjectKind::QuestState => "quest_state",
        ObjectKind::Ruleset => "ruleset",
        ObjectKind::Ability => "ability",
        ObjectKind::OutcomeTable => "outcome_table",
        ObjectKind::Encounter => "encounter",
        ObjectKind::Effect => "effect",
        ObjectKind::Prop => "prop",
    }
}

/// `x-ref-kinds` value for an allowed kind set, in the set's order.
pub(crate) fn ref_kinds(allowed: &[ObjectKind]) -> Vec<&'static str> {
    allowed.iter().map(|kind| kind_word(*kind)).collect()
}

/// `x-ref-kinds` value of a pool-template id resolved in the owning ruleset (Reading 2).
pub(crate) const POOL_REF_KINDS: [&str; 1] = ["pool"];

/// Stable lowercase kind word used inside diagnostic messages.
pub(crate) fn diagnostic_kind_name(kind: ObjectKind) -> &'static str {
    match kind {
        ObjectKind::Campaign => "campaign",
        ObjectKind::World => "world",
        ObjectKind::Area => "area",
        ObjectKind::Creature => "creature",
        ObjectKind::Item => "item",
        ObjectKind::Dialogue => "dialogue",
        ObjectKind::Quest => "quest",
        ObjectKind::Faction => "faction",
        ObjectKind::Placement => "placement",
        ObjectKind::Graph => "graph",
        ObjectKind::Node => "node",
        ObjectKind::DialogueNode => "dialogue node",
        ObjectKind::QuestState => "quest state",
        ObjectKind::Ruleset => "ruleset",
        ObjectKind::Ability => "ability",
        ObjectKind::OutcomeTable => "outcome table",
        ObjectKind::Encounter => "encounter",
        ObjectKind::Effect => "effect",
        ObjectKind::Prop => "prop",
    }
}

/// Escapes one RFC 6901 reference-token segment.
pub(crate) fn escape_segment(segment: &str) -> String {
    let mut out = String::with_capacity(segment.len());
    for c in segment.chars() {
        match c {
            '~' => out.push_str("~0"),
            '/' => out.push_str("~1"),
            _ => out.push(c),
        }
    }
    out
}

/// One authored identity with its rebuilt location.
pub(crate) struct ObjectOccurrence {
    /// Authored identity.
    pub id: Ulid,
    /// Object category.
    pub kind: ObjectKind,
    /// Logical source file.
    pub path: SourcePath,
    /// RFC 6901 pointer to the object, not its id field.
    pub pointer: String,
}

/// Enumerates every identified object in loader order.
///
/// Lexical document paths, root entity first, then identified array entries in
/// authored order (graph before its nodes, dialogue before nodes, quest before
/// states; placements or graphs followed by each graph's nodes).
pub(crate) fn object_occurrences(
    documents: &BTreeMap<SourcePath, Document>,
) -> Vec<ObjectOccurrence> {
    let mut out = Vec::new();
    for (path, document) in documents {
        let root = match document {
            Document::Campaign(v) => Some((v.id, ObjectKind::Campaign)),
            Document::World(v) => Some((v.id, ObjectKind::World)),
            Document::Area(v) => Some((v.id, ObjectKind::Area)),
            Document::Creature(v) => Some((v.id, ObjectKind::Creature)),
            Document::Item(v) => Some((v.id, ObjectKind::Item)),
            Document::Prop(v) => Some((v.id, ObjectKind::Prop)),
            Document::Dialogue(v) => Some((v.id, ObjectKind::Dialogue)),
            Document::Quest(v) => Some((v.id, ObjectKind::Quest)),
            Document::Faction(v) => Some((v.id, ObjectKind::Faction)),
            Document::Graph(v) => Some((v.id, ObjectKind::Graph)),
            Document::Ruleset(v) => Some((v.id, ObjectKind::Ruleset)),
            Document::Ability(v) => Some((v.id, ObjectKind::Ability)),
            Document::OutcomeTable(v) => Some((v.id, ObjectKind::OutcomeTable)),
            Document::Encounter(v) => Some((v.id, ObjectKind::Encounter)),
            Document::Effect(v) => Some((v.id, ObjectKind::Effect)),
            _ => None,
        };
        if let Some((id, kind)) = root {
            out.push(ObjectOccurrence {
                id,
                kind,
                path: path.clone(),
                pointer: String::new(),
            });
        }
        match document {
            Document::Placements(v) => {
                for (i, p) in v.placements.iter().enumerate() {
                    out.push(ObjectOccurrence {
                        id: p.id,
                        kind: ObjectKind::Placement,
                        path: path.clone(),
                        pointer: format!("/placements/{i}"),
                    });
                }
            }
            Document::Triggers(v) => {
                for (i, graph) in v.graphs.iter().enumerate() {
                    out.push(ObjectOccurrence {
                        id: graph.id,
                        kind: ObjectKind::Graph,
                        path: path.clone(),
                        pointer: format!("/graphs/{i}"),
                    });
                    for (j, node) in graph.nodes.iter().enumerate() {
                        out.push(ObjectOccurrence {
                            id: node.id,
                            kind: ObjectKind::Node,
                            path: path.clone(),
                            pointer: format!("/graphs/{i}/nodes/{j}"),
                        });
                    }
                }
            }
            Document::Graph(v) => {
                for (i, node) in v.nodes.iter().enumerate() {
                    out.push(ObjectOccurrence {
                        id: node.id,
                        kind: ObjectKind::Node,
                        path: path.clone(),
                        pointer: format!("/nodes/{i}"),
                    });
                }
            }
            Document::Dialogue(v) => {
                for (i, node) in v.nodes.iter().enumerate() {
                    out.push(ObjectOccurrence {
                        id: node.id,
                        kind: ObjectKind::DialogueNode,
                        path: path.clone(),
                        pointer: format!("/nodes/{i}"),
                    });
                }
            }
            Document::Quest(v) => {
                for (i, state) in v.states.iter().enumerate() {
                    out.push(ObjectOccurrence {
                        id: state.id,
                        kind: ObjectKind::QuestState,
                        path: path.clone(),
                        pointer: format!("/states/{i}"),
                    });
                }
            }
            _ => {}
        }
    }
    out
}

/// Ownership tables mapping local child ids to their owning container id.
///
/// First occurrence wins in the same lexical-path, authored order as identity
/// enumeration.
pub(crate) fn ownership_tables(
    documents: &BTreeMap<SourcePath, Document>,
) -> (
    BTreeMap<Ulid, Ulid>,
    BTreeMap<Ulid, Ulid>,
    BTreeMap<Ulid, Ulid>,
) {
    let mut node_owner: BTreeMap<Ulid, Ulid> = BTreeMap::new();
    let mut dnode_owner: BTreeMap<Ulid, Ulid> = BTreeMap::new();
    let mut state_owner: BTreeMap<Ulid, Ulid> = BTreeMap::new();
    for document in documents.values() {
        match document {
            Document::Triggers(v) => {
                for graph in &v.graphs {
                    for node in &graph.nodes {
                        node_owner.entry(node.id).or_insert(graph.id);
                    }
                }
            }
            Document::Graph(v) => {
                for node in &v.nodes {
                    node_owner.entry(node.id).or_insert(v.id);
                }
            }
            Document::Dialogue(v) => {
                for node in &v.nodes {
                    dnode_owner.entry(node.id).or_insert(v.id);
                }
            }
            Document::Quest(v) => {
                for state in &v.states {
                    state_owner.entry(state.id).or_insert(v.id);
                }
            }
            _ => {}
        }
    }
    (node_owner, dnode_owner, state_owner)
}

/// Local-ownership expectation for one generic reference check.
pub(crate) struct OwnerExpectation {
    /// Owner recorded for the target id, if it is an identified local child.
    pub found: Option<Ulid>,
    /// Id of the container holding the reference.
    pub mine: Ulid,
    /// Kind word of the container used inside messages.
    pub container: &'static str,
}

/// How one enumerated reference participates in validation.
pub(crate) enum RefPolicy {
    /// A typed reference checked generically by validation.
    Generic {
        /// Allowed target kinds.
        allowed: &'static [ObjectKind],
        /// Local-ownership expectation, when the target must live in this container.
        owner: Option<OwnerExpectation>,
        /// Human-readable field description used inside messages.
        what: &'static str,
    },
    /// A pool-template identity carried as a value inside its owning
    /// ruleset, never as an indexed object. Validation resolves these
    /// against the owning ruleset's templates (diagnosing `unknown_pool`),
    /// never against the object index; introspection still inventories
    /// them as outbound edges with null locations when unresolved.
    PoolTemplate {
        /// Human-readable field description used inside messages.
        what: &'static str,
    },
    /// An aggregate owner field: introspection inventories it, validation
    /// reports it through its specialized ownership check instead.
    AggregateOwner {
        /// Human-readable aggregate description used inside messages.
        what: &'static str,
    },
    /// A graph edge endpoint: introspection inventories it, validation judges
    /// only its port and reachability from resolved endpoints.
    EdgeEndpoint,
}

/// One typed authored ULID reference occurrence.
pub(crate) struct RefOccurrence {
    /// Logical source file containing the reference value.
    pub file: SourcePath,
    /// RFC 6901 pointer to the reference value.
    pub pointer: String,
    /// Nearest enclosing authored object, or `None` outside any identified object.
    pub source: Option<Ulid>,
    /// Authored target identity.
    pub target: Ulid,
    /// Validation participation for this site.
    pub policy: RefPolicy,
}

#[allow(clippy::too_many_arguments)]
fn push_generic(
    out: &mut Vec<RefOccurrence>,
    file: &SourcePath,
    pointer: String,
    source: Option<Ulid>,
    target: Ulid,
    allowed: &'static [ObjectKind],
    owner: Option<OwnerExpectation>,
    what: &'static str,
) {
    out.push(RefOccurrence {
        file: file.clone(),
        pointer,
        source,
        target,
        policy: RefPolicy::Generic {
            allowed,
            owner,
            what,
        },
    });
}

fn push_owner(
    out: &mut Vec<RefOccurrence>,
    file: &SourcePath,
    pointer: &str,
    target: Ulid,
    what: &'static str,
) {
    out.push(RefOccurrence {
        file: file.clone(),
        pointer: pointer.into(),
        source: None,
        target,
        policy: RefPolicy::AggregateOwner { what },
    });
}

fn push_pool(
    out: &mut Vec<RefOccurrence>,
    file: &SourcePath,
    pointer: String,
    source: Option<Ulid>,
    target: Ulid,
    what: &'static str,
) {
    out.push(RefOccurrence {
        file: file.clone(),
        pointer,
        source,
        target,
        policy: RefPolicy::PoolTemplate { what },
    });
}

/// The references of one grant list at `<base>/<j>/value` (T171a2): abilities,
/// effects, items and pools. Options, progression levels and creation steps
/// all call this, so the sites cannot drift.
pub(crate) fn push_grant_refs(
    out: &mut Vec<RefOccurrence>,
    file: &SourcePath,
    base: &str,
    source: Ulid,
    grants: &[crate::GrantWire],
) {
    for (j, grant) in grants.iter().enumerate() {
        match grant {
            crate::GrantWire::Ability(ability) => push_generic(
                out,
                file,
                format!("{base}/{j}/value"),
                Some(source),
                *ability,
                ALLOWED_ABILITY,
                None,
                "ruleset grant ability",
            ),
            crate::GrantWire::Effect(effect) => push_generic(
                out,
                file,
                format!("{base}/{j}/value"),
                Some(source),
                *effect,
                ALLOWED_EFFECT,
                None,
                "ruleset grant effect",
            ),
            crate::GrantWire::Items(items) => {
                for (k, item) in items.inventory.iter().enumerate() {
                    push_generic(
                        out,
                        file,
                        format!("{base}/{j}/value/inventory/{k}"),
                        Some(source),
                        *item,
                        ALLOWED_ITEM,
                        None,
                        "ruleset grant item",
                    );
                }
                for (k, item) in items.equipped.iter().flatten().enumerate() {
                    push_generic(
                        out,
                        file,
                        format!("{base}/{j}/value/equipped/{k}"),
                        Some(source),
                        *item,
                        ALLOWED_ITEM,
                        None,
                        "ruleset grant item",
                    );
                }
            }
            crate::GrantWire::Pool(pool) => push_pool(
                out,
                file,
                format!("{base}/{j}/value/pool"),
                Some(source),
                pool.pool,
                "ruleset grant pool",
            ),
            crate::GrantWire::Stat(_)
            | crate::GrantWire::Tag(_)
            | crate::GrantWire::Choice(_)
            | crate::GrantWire::Advance(_) => {}
        }
    }
}

fn push_edge(
    out: &mut Vec<RefOccurrence>,
    file: &SourcePath,
    pointer: String,
    source: Ulid,
    target: Ulid,
) {
    out.push(RefOccurrence {
        file: file.clone(),
        pointer,
        source: Some(source),
        target,
        policy: RefPolicy::EdgeEndpoint,
    });
}

/// How one placement override value must look for a prefab pointer (Reading 9).
pub(crate) enum OverrideField {
    /// A fixed-point stat: an integer in `i32`.
    Fixed,
    /// An `assets.lock` key.
    AssetKey,
    /// An object id of the allowed kinds, or null.
    NullableRef(&'static [ObjectKind]),
    /// A list of object ids of the allowed kinds, as one value.
    RefList(&'static [ObjectKind]),
}

/// First-occurrence root document with this id, if it is a creature, item or prop.
///
/// Uses the identity order of [`object_occurrences`], so a prefab id first
/// declared by something else, or by a non-prefab kind, resolves to nothing.
pub(crate) fn prefab_document(
    documents: &BTreeMap<SourcePath, Document>,
    id: Ulid,
) -> Option<&Document> {
    let first = object_occurrences(documents)
        .into_iter()
        .find(|occurrence| occurrence.id == id)?;
    if !first.pointer.is_empty() {
        return None;
    }
    documents.get(&first.path).filter(|document| {
        matches!(
            document,
            Document::Creature(_) | Document::Item(_) | Document::Prop(_)
        )
    })
}

/// Reading 9's override table; `None` for every other pointer, including invalid RFC 6901 text.
pub(crate) fn override_field(prefab: &Document, pointer: &str) -> Option<OverrideField> {
    let tokens = crate::pointer_tokens(pointer).ok()?;
    let tokens: Vec<&str> = tokens.iter().map(String::as_str).collect();
    match (prefab, tokens.as_slice()) {
        (Document::Creature(_) | Document::Item(_), ["stats", _]) => Some(OverrideField::Fixed),
        (Document::Creature(_), ["faction"]) => Some(OverrideField::NullableRef(ALLOWED_FACTION)),
        (Document::Creature(_), ["inventory"]) => Some(OverrideField::RefList(ALLOWED_ITEM)),
        (Document::Creature(_), ["equipped"]) => Some(OverrideField::RefList(ALLOWED_ITEM)),
        (Document::Creature(_) | Document::Item(_) | Document::Prop(_), ["model"]) => {
            Some(OverrideField::AssetKey)
        }
        _ => None,
    }
}

/// Words naming what an override field expects, for `override_type_mismatch`.
pub(crate) fn override_expected(field: &OverrideField) -> &'static str {
    match field {
        OverrideField::Fixed => "fixed",
        OverrideField::AssetKey => "asset key",
        OverrideField::NullableRef(_) => "object id or null",
        OverrideField::RefList(_) => "list of object ids",
    }
}

/// Words naming an override value's variant, for `override_type_mismatch`.
fn override_variant(value: &OverrideValue) -> &'static str {
    match value {
        OverrideValue::Null => "null",
        OverrideValue::Bool(_) => "bool",
        OverrideValue::Integer(_) | OverrideValue::Unsigned(_) => "integer",
        OverrideValue::Text(_) => "text",
        OverrideValue::List(_) => "list",
        OverrideValue::Map(_) => "map",
    }
}

/// Reads an override text as an object id with core's ULID parser.
fn override_id(value: &OverrideValue) -> Option<Ulid> {
    match value {
        OverrideValue::Text(text) => text.parse().ok(),
        _ => None,
    }
}

/// Judges one override value against its field.
///
/// `Err` carries the `found` words of the mismatch message.
pub(crate) fn override_fit(
    field: &OverrideField,
    value: &OverrideValue,
) -> Result<(), &'static str> {
    match field {
        OverrideField::Fixed => match value {
            OverrideValue::Integer(v) if i32::try_from(*v).is_ok() => Ok(()),
            OverrideValue::Integer(_) | OverrideValue::Unsigned(_) => Err("integer out of range"),
            other => Err(override_variant(other)),
        },
        OverrideField::AssetKey => match value {
            OverrideValue::Text(_) => Ok(()),
            other => Err(override_variant(other)),
        },
        OverrideField::NullableRef(_) => match value {
            OverrideValue::Null => Ok(()),
            OverrideValue::Text(_) => override_id(value)
                .map(|_| ())
                .ok_or("text that is not an object id"),
            other => Err(override_variant(other)),
        },
        OverrideField::RefList(_) => match value {
            OverrideValue::List(items) => {
                if items.iter().all(|item| override_id(item).is_some()) {
                    Ok(())
                } else {
                    Err("list with an item that is not an object id")
                }
            }
            other => Err(override_variant(other)),
        },
    }
}

/// The object ids a fitting override value holds, with each id's pointer suffix.
///
/// A suffix is empty for a nullable reference and `/<j>` for list item `j`.
/// A value that does not fit its field holds none.
pub(crate) fn override_ids(
    field: &OverrideField,
    value: &OverrideValue,
) -> Vec<(String, Ulid, &'static [ObjectKind])> {
    if override_fit(field, value).is_err() {
        return Vec::new();
    }
    match (field, value) {
        (OverrideField::NullableRef(allowed), value) => override_id(value)
            .map(|id| (String::new(), id, *allowed))
            .into_iter()
            .collect(),
        (OverrideField::RefList(allowed), OverrideValue::List(items)) => items
            .iter()
            .enumerate()
            .filter_map(|(j, item)| override_id(item).map(|id| (format!("/{j}"), id, *allowed)))
            .collect(),
        _ => Vec::new(),
    }
}

/// Recursively inventories object references inside one tagged value.
///
/// The occurrence sits at the tagged value's `/value` member; list and map
/// segments extend the base pointer with escaping, matching validation.
fn inventory_value(
    out: &mut Vec<RefOccurrence>,
    file: &SourcePath,
    base: String,
    value: &DataValue,
    source: Option<Ulid>,
) {
    match value {
        DataValue::ObjectRef(id) => {
            let mut pointer = base;
            pointer.push_str("/value");
            push_generic(
                out,
                file,
                pointer,
                source,
                *id,
                ALLOWED_OBJECT,
                None,
                "object",
            );
        }
        DataValue::List(items) => {
            for (i, item) in items.iter().enumerate() {
                inventory_value(out, file, format!("{base}/value/{i}"), item, source);
            }
        }
        DataValue::Map(entries) => {
            for (key, item) in entries {
                inventory_value(
                    out,
                    file,
                    format!("{base}/value/{}", escape_segment(key)),
                    item,
                    source,
                );
            }
        }
        _ => {}
    }
}

/// Inventories one named argument map of tagged values.
fn inventory_args(
    out: &mut Vec<RefOccurrence>,
    file: &SourcePath,
    base: String,
    args: &BTreeMap<String, DataValue>,
    source: Option<Ulid>,
) {
    for (key, value) in args {
        inventory_value(
            out,
            file,
            format!("{base}/{}", escape_segment(key)),
            value,
            source,
        );
    }
}

/// Inventories nested references inside one variable default.
fn inventory_var(
    out: &mut Vec<RefOccurrence>,
    file: &SourcePath,
    base: String,
    default: &DataValue,
    source: Option<Ulid>,
) {
    let mut at_default = base;
    at_default.push_str("/default");
    inventory_value(out, file, at_default, default, source);
}

/// Inventories references for one event graph at its object pointer.
///
/// `gbase` is the graph object's pointer within its file (empty for a
/// standalone graph document, `/graphs/{i}` when embedded in triggers).
fn inventory_graph(
    out: &mut Vec<RefOccurrence>,
    file: &SourcePath,
    gbase: String,
    graph: &EventGraph,
    node_owner: &BTreeMap<Ulid, Ulid>,
) {
    push_generic(
        out,
        file,
        format!("{gbase}/start"),
        Some(graph.id),
        graph.start,
        ALLOWED_NODE,
        Some(OwnerExpectation {
            found: node_owner.get(&graph.start).copied(),
            mine: graph.id,
            container: "graph",
        }),
        "graph start",
    );
    match &graph.entry {
        crate::Trigger::Death {
            subject: Some(crate::Subject::Placement { target }),
        } => push_generic(
            out,
            file,
            format!("{gbase}/entry/subject/target"),
            Some(graph.id),
            *target,
            ALLOWED_PLACEMENT,
            None,
            "trigger subject",
        ),
        crate::Trigger::Death {
            subject: Some(crate::Subject::Prefab { target }),
        } => push_generic(
            out,
            file,
            format!("{gbase}/entry/subject/target"),
            Some(graph.id),
            *target,
            ALLOWED_PREFAB,
            None,
            "trigger subject",
        ),
        crate::Trigger::QuestStateChange { quest, state } => {
            if let Some(quest) = quest {
                push_generic(
                    out,
                    file,
                    format!("{gbase}/entry/quest"),
                    Some(graph.id),
                    *quest,
                    ALLOWED_QUEST,
                    None,
                    "trigger quest",
                );
            }
            if let Some(state) = state {
                push_generic(
                    out,
                    file,
                    format!("{gbase}/entry/state"),
                    Some(graph.id),
                    *state,
                    ALLOWED_QUEST_STATE,
                    None,
                    "trigger quest state",
                );
            }
        }
        _ => {}
    }
    for (i, decl) in graph.locals.iter().enumerate() {
        inventory_var(
            out,
            file,
            format!("{gbase}/locals/{i}"),
            &decl.default,
            Some(graph.id),
        );
    }
    for (j, node) in graph.nodes.iter().enumerate() {
        let nbase = format!("{gbase}/nodes/{j}");
        match &node.body {
            crate::NodeBody::Condition { .. } | crate::NodeBody::Wait { .. } => {}
            crate::NodeBody::Action { call } | crate::NodeBody::Check { call } => {
                inventory_args(
                    out,
                    file,
                    format!("{nbase}/body/call/args"),
                    &call.args,
                    Some(node.id),
                );
            }
            crate::NodeBody::Branch { cases, .. } => {
                for (k, case) in cases.iter().enumerate() {
                    inventory_value(
                        out,
                        file,
                        format!("{nbase}/body/cases/{k}"),
                        case,
                        Some(node.id),
                    );
                }
            }
            crate::NodeBody::Sequence { nodes } => {
                for (k, child) in nodes.iter().enumerate() {
                    push_generic(
                        out,
                        file,
                        format!("{nbase}/body/nodes/{k}"),
                        Some(node.id),
                        *child,
                        ALLOWED_NODE,
                        Some(OwnerExpectation {
                            found: node_owner.get(child).copied(),
                            mine: graph.id,
                            container: "graph",
                        }),
                        "sequence child",
                    );
                }
            }
            crate::NodeBody::CallScript { args, .. } => {
                inventory_args(out, file, format!("{nbase}/body/args"), args, Some(node.id));
            }
            crate::NodeBody::CallGraph { graph_id, args } => {
                push_generic(
                    out,
                    file,
                    format!("{nbase}/body/graph_id"),
                    Some(node.id),
                    *graph_id,
                    ALLOWED_GRAPH,
                    None,
                    "graph call",
                );
                inventory_args(out, file, format!("{nbase}/body/args"), args, Some(node.id));
            }
        }
    }
    for (i, edge) in graph.edges.iter().enumerate() {
        push_edge(
            out,
            file,
            format!("{gbase}/edges/{i}/from"),
            graph.id,
            edge.from,
        );
        push_edge(
            out,
            file,
            format!("{gbase}/edges/{i}/to"),
            graph.id,
            edge.to,
        );
    }
}

/// Inventories the references of one UI document (B10), all with a `None` source.
///
/// Sections inside reserved or unknown screens are enumerated too. The
/// `Unknown` payload is never scanned for ULIDs.
fn inventory_ui(out: &mut Vec<RefOccurrence>, path: &SourcePath, ui: &crate::UiDocument) {
    use crate::{UiAbilitySelect, UiFormat, UiMeter, UiPoolSelect, UiSection};
    push_generic(
        out,
        path,
        "/ruleset".into(),
        None,
        ui.ruleset,
        ALLOWED_RULESET,
        None,
        "ui ruleset",
    );
    for (i, stat) in ui.stats.iter().flatten().enumerate() {
        if let Some(UiFormat::Fraction(UiMeter::Pool(pool))) = &stat.format {
            push_pool(
                out,
                path,
                format!("/stats/{i}/format/value/value"),
                None,
                *pool,
                "ui pool",
            );
        }
    }
    for (i, pool) in ui.pools.iter().flatten().enumerate() {
        push_pool(
            out,
            path,
            format!("/pools/{i}/pool"),
            None,
            pool.pool,
            "ui pool",
        );
    }
    for (i, ability) in ui.abilities.iter().flatten().enumerate() {
        push_generic(
            out,
            path,
            format!("/abilities/{i}/ability"),
            None,
            ability.ability,
            ALLOWED_ABILITY,
            None,
            "ui ability",
        );
    }
    for (i, effect) in ui.effects.iter().flatten().enumerate() {
        push_generic(
            out,
            path,
            format!("/effects/{i}/effect"),
            None,
            effect.effect,
            ALLOWED_EFFECT,
            None,
            "ui effect",
        );
    }
    for (i, screen) in ui.screens.iter().flatten().enumerate() {
        for (j, section) in screen.sections.iter().enumerate() {
            let base = format!("/screens/{i}/sections/{j}");
            match section {
                UiSection::PoolGroup(UiPoolSelect::Ids(ids)) => {
                    for (k, id) in ids.iter().enumerate() {
                        push_pool(
                            out,
                            path,
                            format!("{base}/value/value/{k}"),
                            None,
                            *id,
                            "ui pool",
                        );
                    }
                }
                UiSection::AbilityList(list) => {
                    if let UiAbilitySelect::Ids(ids) = &list.select {
                        for (k, id) in ids.iter().enumerate() {
                            push_generic(
                                out,
                                path,
                                format!("{base}/value/select/value/{k}"),
                                None,
                                *id,
                                ALLOWED_ABILITY,
                                None,
                                "ui ability",
                            );
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

/// Collects every typed authored ULID reference occurrence.
///
/// Coverage is every typed object-reference field in the current documents,
/// including valid, dangling, wrong-kind, and foreign-owner edges, aggregate
/// ownership fields, graph edge endpoints, and recursively nested
/// `DataValue::ObjectRef` values. Identity declarations, containment itself,
/// package coordinates, digests, asset paths, locale keys, tags, notes, opaque
/// conditions, symbolic names, and ordinary strings are never edges. Null
/// optional references contribute no occurrence. Documents iterate in lexical
/// path order with authored array order preserved.
pub(crate) fn reference_occurrences(
    documents: &BTreeMap<SourcePath, Document>,
) -> Vec<RefOccurrence> {
    let (node_owner, dnode_owner, state_owner) = ownership_tables(documents);
    let mut out = Vec::new();
    for (path, document) in documents {
        match document {
            Document::Campaign(v) => {
                push_generic(
                    &mut out,
                    path,
                    "/entry/world".into(),
                    Some(v.id),
                    v.entry.world,
                    ALLOWED_WORLD,
                    None,
                    "entry world",
                );
                push_generic(
                    &mut out,
                    path,
                    "/entry/area".into(),
                    Some(v.id),
                    v.entry.area,
                    ALLOWED_AREA,
                    None,
                    "entry area",
                );
                push_generic(
                    &mut out,
                    path,
                    "/entry/spawn".into(),
                    Some(v.id),
                    v.entry.spawn,
                    ALLOWED_PLACEMENT,
                    None,
                    "entry spawn",
                );
                if let Some(players) = &v.players {
                    for (s, slot) in players.iter().enumerate() {
                        for (c, placement) in slot.controls.iter().enumerate() {
                            push_generic(
                                &mut out,
                                path,
                                format!("/players/{s}/controls/{c}"),
                                Some(v.id),
                                *placement,
                                ALLOWED_PLACEMENT,
                                None,
                                "player slot placement",
                            );
                        }
                    }
                }
            }
            Document::World(v) => {
                for (i, area) in v.areas.iter().enumerate() {
                    push_generic(
                        &mut out,
                        path,
                        format!("/areas/{i}"),
                        Some(v.id),
                        *area,
                        ALLOWED_AREA,
                        None,
                        "world area",
                    );
                }
                for (i, decl) in v.variables.iter().enumerate() {
                    inventory_var(
                        &mut out,
                        path,
                        format!("/variables/{i}"),
                        &decl.default,
                        Some(v.id),
                    );
                }
            }
            Document::Area(v) => {
                for (i, neighbour) in v.neighbours.iter().enumerate() {
                    push_generic(
                        &mut out,
                        path,
                        format!("/neighbours/{i}"),
                        Some(v.id),
                        *neighbour,
                        ALLOWED_AREA,
                        None,
                        "area neighbour",
                    );
                }
            }
            Document::Creature(v) => {
                if let Some(faction) = v.faction {
                    push_generic(
                        &mut out,
                        path,
                        "/faction".into(),
                        Some(v.id),
                        faction,
                        ALLOWED_FACTION,
                        None,
                        "creature faction",
                    );
                }
                for (i, item) in v.inventory.iter().enumerate() {
                    push_generic(
                        &mut out,
                        path,
                        format!("/inventory/{i}"),
                        Some(v.id),
                        *item,
                        ALLOWED_ITEM,
                        None,
                        "creature inventory item",
                    );
                }
                for (i, item) in v.equipped.iter().flatten().enumerate() {
                    push_generic(
                        &mut out,
                        path,
                        format!("/equipped/{i}"),
                        Some(v.id),
                        *item,
                        ALLOWED_ITEM,
                        None,
                        "creature equipped item",
                    );
                }
            }
            Document::Item(v) => {
                if let Some(equip) = &v.equip {
                    for (i, effect) in equip.effects.iter().flatten().enumerate() {
                        push_generic(
                            &mut out,
                            path,
                            format!("/equip/effects/{i}"),
                            Some(v.id),
                            *effect,
                            ALLOWED_EFFECT,
                            None,
                            "item equip effect",
                        );
                    }
                    for (i, ability) in equip.abilities.iter().flatten().enumerate() {
                        push_generic(
                            &mut out,
                            path,
                            format!("/equip/abilities/{i}"),
                            Some(v.id),
                            *ability,
                            ALLOWED_ABILITY,
                            None,
                            "item equip ability",
                        );
                    }
                }
            }
            Document::Prop(_) => {}
            Document::Ruleset(v) => {
                for (i, ability) in v.abilities.iter().enumerate() {
                    push_generic(
                        &mut out,
                        path,
                        format!("/abilities/{i}"),
                        Some(v.id),
                        *ability,
                        ALLOWED_ABILITY,
                        None,
                        "ruleset ability",
                    );
                }
                if let Some(m) = &v.movement {
                    push_pool(
                        &mut out,
                        path,
                        "/movement/turn/pool".into(),
                        Some(v.id),
                        m.turn.pool,
                        "ruleset movement pool",
                    );
                }
                for (i, route) in v.damage_routes.iter().flatten().enumerate() {
                    for (j, step) in route.steps.iter().enumerate() {
                        if let crate::DamageTargetWire::Pool(pool) = &step.target {
                            push_pool(
                                &mut out,
                                path,
                                format!("/damage_routes/{i}/steps/{j}/target/value"),
                                Some(v.id),
                                *pool,
                                "ruleset damage route pool",
                            );
                        }
                    }
                }
                for (i, rest) in v.rests.iter().flatten().enumerate() {
                    for (j, cost) in rest.costs.iter().flatten().enumerate() {
                        push_pool(
                            &mut out,
                            path,
                            format!("/rests/{i}/costs/{j}/pool"),
                            Some(v.id),
                            cost.pool,
                            "rest cost pool",
                        );
                    }
                    for (j, cost) in rest.item_costs.iter().flatten().enumerate() {
                        if let crate::ItemSelectWire::Prefab(item) = &cost.item {
                            push_generic(
                                &mut out,
                                path,
                                format!("/rests/{i}/item_costs/{j}/item/value"),
                                Some(v.id),
                                *item,
                                ALLOWED_ITEM,
                                None,
                                "rest item cost item",
                            );
                        }
                    }
                    for (j, recovery) in rest.recovers.iter().flatten().enumerate() {
                        if let crate::RecoveryTargetWire::Pool(pool) = &recovery.target {
                            push_pool(
                                &mut out,
                                path,
                                format!("/rests/{i}/recovers/{j}/target/value"),
                                Some(v.id),
                                *pool,
                                "rest recovery pool",
                            );
                        }
                    }
                    for (j, effect) in rest.grants.iter().flatten().enumerate() {
                        push_generic(
                            &mut out,
                            path,
                            format!("/rests/{i}/grants/{j}"),
                            Some(v.id),
                            *effect,
                            ALLOWED_EFFECT,
                            None,
                            "rest granted effect",
                        );
                    }
                    for (j, effect) in rest.removes.iter().flatten().enumerate() {
                        push_generic(
                            &mut out,
                            path,
                            format!("/rests/{i}/removes/{j}"),
                            Some(v.id),
                            *effect,
                            ALLOWED_EFFECT,
                            None,
                            "rest removed effect",
                        );
                    }
                }
                for (i, option) in v.options.iter().flatten().enumerate() {
                    push_grant_refs(
                        &mut out,
                        path,
                        &format!("/options/{i}/grants"),
                        v.id,
                        &option.grants,
                    );
                }
                if let Some(creation) = &v.creation {
                    for (i, step) in creation.steps.iter().enumerate() {
                        if let crate::CreationStepWire::Grant(grants) = step {
                            push_grant_refs(
                                &mut out,
                                path,
                                &format!("/creation/steps/{i}/value"),
                                v.id,
                                grants,
                            );
                        }
                    }
                    for (p, premade) in creation.premades.iter().flatten().enumerate() {
                        push_generic(
                            &mut out,
                            path,
                            format!("/creation/premades/{p}/creature"),
                            Some(v.id),
                            premade.creature,
                            ALLOWED_CREATURE,
                            None,
                            "ruleset premade creature",
                        );
                    }
                }
                for (i, progression) in v.progressions.iter().flatten().enumerate() {
                    for (k, level) in progression.levels.iter().enumerate() {
                        push_grant_refs(
                            &mut out,
                            path,
                            &format!("/progressions/{i}/levels/{k}/grants"),
                            v.id,
                            &level.grants,
                        );
                    }
                }
            }
            Document::Ability(v) => {
                push_generic(
                    &mut out,
                    path,
                    "/outcome_table".into(),
                    Some(v.id),
                    v.outcome_table,
                    ALLOWED_TABLE,
                    None,
                    "ability outcome table",
                );
                if let Some(effect) = v.effect {
                    push_generic(
                        &mut out,
                        path,
                        "/effect".into(),
                        Some(v.id),
                        effect,
                        ALLOWED_EFFECT,
                        None,
                        "ability effect",
                    );
                }
                for (i, cost) in v.extra_costs.iter().enumerate() {
                    push_pool(
                        &mut out,
                        path,
                        format!("/extra_costs/{i}/pool"),
                        Some(v.id),
                        cost.pool,
                        "ability extra pool",
                    );
                }
                for (i, cost) in v.item_costs.iter().flatten().enumerate() {
                    if let crate::ItemSelectWire::Prefab(item) = &cost.item {
                        push_generic(
                            &mut out,
                            path,
                            format!("/item_costs/{i}/item/value"),
                            Some(v.id),
                            *item,
                            ALLOWED_ITEM,
                            None,
                            "ability item cost item",
                        );
                    }
                }
            }
            Document::OutcomeTable(_) => {}
            Document::Encounter(v) => {
                push_generic(
                    &mut out,
                    path,
                    "/ruleset".into(),
                    Some(v.id),
                    v.ruleset,
                    ALLOWED_RULESET,
                    None,
                    "encounter ruleset",
                );
                for (i, participant) in v.participants.iter().enumerate() {
                    push_generic(
                        &mut out,
                        path,
                        format!("/participants/{i}/placement"),
                        Some(v.id),
                        participant.placement,
                        ALLOWED_PLACEMENT,
                        None,
                        "encounter participant",
                    );
                }
            }
            Document::Dialogue(v) => {
                push_generic(
                    &mut out,
                    path,
                    "/entry".into(),
                    Some(v.id),
                    v.entry,
                    ALLOWED_DIALOGUE_NODE,
                    Some(OwnerExpectation {
                        found: dnode_owner.get(&v.entry).copied(),
                        mine: v.id,
                        container: "dialogue",
                    }),
                    "dialogue entry",
                );
                for (i, node) in v.nodes.iter().enumerate() {
                    let nbase = format!("/nodes/{i}");
                    let owned = |id: &Ulid| OwnerExpectation {
                        found: dnode_owner.get(id).copied(),
                        mine: v.id,
                        container: "dialogue",
                    };
                    match &node.body {
                        crate::DialogueBody::NpcLine {
                            speaker,
                            on_enter,
                            next,
                            ..
                        } => {
                            push_generic(
                                &mut out,
                                path,
                                format!("{nbase}/body/speaker"),
                                Some(node.id),
                                *speaker,
                                ALLOWED_CREATURE_PLACEMENT,
                                None,
                                "dialogue speaker",
                            );
                            for (a, call) in on_enter.iter().enumerate() {
                                inventory_args(
                                    &mut out,
                                    path,
                                    format!("{nbase}/body/on_enter/{a}/args"),
                                    &call.args,
                                    Some(node.id),
                                );
                            }
                            if let Some(next) = next {
                                push_generic(
                                    &mut out,
                                    path,
                                    format!("{nbase}/body/next"),
                                    Some(node.id),
                                    *next,
                                    ALLOWED_DIALOGUE_NODE,
                                    Some(owned(next)),
                                    "dialogue next",
                                );
                            }
                        }
                        crate::DialogueBody::PlayerChoice {
                            on_select, next, ..
                        } => {
                            for (a, call) in on_select.iter().enumerate() {
                                inventory_args(
                                    &mut out,
                                    path,
                                    format!("{nbase}/body/on_select/{a}/args"),
                                    &call.args,
                                    Some(node.id),
                                );
                            }
                            push_generic(
                                &mut out,
                                path,
                                format!("{nbase}/body/next"),
                                Some(node.id),
                                *next,
                                ALLOWED_DIALOGUE_NODE,
                                Some(owned(next)),
                                "dialogue choice next",
                            );
                        }
                        crate::DialogueBody::Jump { target } => {
                            push_generic(
                                &mut out,
                                path,
                                format!("{nbase}/body/target"),
                                Some(node.id),
                                *target,
                                ALLOWED_DIALOGUE_NODE,
                                Some(owned(target)),
                                "dialogue jump",
                            );
                        }
                        crate::DialogueBody::Link { target } => {
                            push_generic(
                                &mut out,
                                path,
                                format!("{nbase}/body/target"),
                                Some(node.id),
                                *target,
                                ALLOWED_DIALOGUE,
                                None,
                                "dialogue link",
                            );
                        }
                        crate::DialogueBody::End => {}
                    }
                }
            }
            Document::Quest(v) => {
                push_generic(
                    &mut out,
                    path,
                    "/entry".into(),
                    Some(v.id),
                    v.entry,
                    ALLOWED_QUEST_STATE,
                    Some(OwnerExpectation {
                        found: state_owner.get(&v.entry).copied(),
                        mine: v.id,
                        container: "quest",
                    }),
                    "quest entry",
                );
                for (i, state) in v.states.iter().enumerate() {
                    let sbase = format!("/states/{i}");
                    for (a, call) in state.on_enter.iter().enumerate() {
                        inventory_args(
                            &mut out,
                            path,
                            format!("{sbase}/on_enter/{a}/args"),
                            &call.args,
                            Some(state.id),
                        );
                    }
                    for (j, transition) in state.transitions.iter().enumerate() {
                        push_generic(
                            &mut out,
                            path,
                            format!("{sbase}/transitions/{j}/target"),
                            Some(state.id),
                            transition.target,
                            ALLOWED_QUEST_STATE,
                            Some(OwnerExpectation {
                                found: state_owner.get(&transition.target).copied(),
                                mine: v.id,
                                container: "quest",
                            }),
                            "quest transition",
                        );
                    }
                }
            }
            Document::Faction(v) => {
                for (i, relation) in v.relations.iter().enumerate() {
                    push_generic(
                        &mut out,
                        path,
                        format!("/relations/{i}/faction"),
                        Some(v.id),
                        relation.faction,
                        ALLOWED_FACTION,
                        None,
                        "faction relation",
                    );
                }
            }
            Document::Placements(v) => {
                push_owner(&mut out, path, "/area", v.area, "placements");
                for (i, placement) in v.placements.iter().enumerate() {
                    let pbase = format!("/placements/{i}");
                    push_generic(
                        &mut out,
                        path,
                        format!("{pbase}/prefab"),
                        Some(placement.id),
                        placement.prefab,
                        ALLOWED_PREFAB,
                        None,
                        "placement prefab",
                    );
                    if placement.overrides.is_empty() {
                        continue;
                    }
                    // Overrides are judged only when the prefab resolves to a
                    // creature, item or prop (O4).
                    let Some(prefab) = prefab_document(documents, placement.prefab) else {
                        continue;
                    };
                    for (key, value) in &placement.overrides {
                        let Some(field) = override_field(prefab, key) else {
                            continue;
                        };
                        for (suffix, id, allowed) in override_ids(&field, value) {
                            push_generic(
                                &mut out,
                                path,
                                format!("{pbase}/overrides/{}{suffix}", escape_segment(key)),
                                Some(placement.id),
                                id,
                                allowed,
                                None,
                                "placement override",
                            );
                        }
                    }
                }
            }
            Document::Triggers(v) => {
                push_owner(&mut out, path, "/area", v.area, "triggers");
                for (i, graph) in v.graphs.iter().enumerate() {
                    inventory_graph(&mut out, path, format!("/graphs/{i}"), graph, &node_owner);
                }
            }
            Document::Graph(v) => {
                inventory_graph(&mut out, path, String::new(), v, &node_owner);
            }
            Document::Locale(v) => {
                push_owner(&mut out, path, "/campaign", v.campaign, "locale");
            }
            Document::Variables(v) => {
                push_owner(&mut out, path, "/campaign", v.campaign, "variables");
                for (i, decl) in v.variables.iter().enumerate() {
                    inventory_var(
                        &mut out,
                        path,
                        format!("/variables/{i}"),
                        &decl.default,
                        None,
                    );
                }
            }
            Document::Effect(_) => {}
            Document::Ui(v) => inventory_ui(&mut out, path, v),
            // Declarations hold no typed reference.
            Document::Actions(_) => {}
            Document::CampaignLock(_) | Document::AssetsLock(_) => {}
        }
    }
    for (path, document) in documents {
        if let Document::AssetsLock(lock) = document {
            for (asset, record) in &lock.assets {
                inventory_args(
                    &mut out,
                    path,
                    format!("/assets/{}/import", escape_segment(asset.as_str())),
                    &record.import,
                    None,
                );
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ref_kinds_follow_the_allowed_set_order() {
        assert_eq!(ref_kinds(ALLOWED_PREFAB), ["creature", "item", "prop"]);
        assert_eq!(ref_kinds(ALLOWED_CAMPAIGN), ["campaign"]);
        assert_eq!(ref_kinds(&[]), Vec::<&str>::new());
        let all = ref_kinds(&ALL_KINDS);
        assert_eq!(all.len(), ALL_KINDS.len());
        assert_eq!(all.first(), Some(&"campaign"));
        assert_eq!(all.last(), Some(&"prop"));
        assert_eq!(POOL_REF_KINDS, ["pool"]);
    }
}
