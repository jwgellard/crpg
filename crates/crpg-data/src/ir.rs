//! Serializable authored event IR; execution and scheduling are external.

use crate::{DataValue, ValueType, VarDecl};
use crpg_core::Ulid;
use schemars::JsonSchema;
use serde::{de, Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// An independently stored or aggregate-owned authored event graph.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EventGraph {
    /// Stable authored-object identity.
    #[schemars(with = "crate::schema::UlidText")]
    pub id: Ulid,
    /// Renameable human-facing slug.
    pub slug: String,
    /// Locale key for the display name.
    #[schemars(extend("x-locale-key" = true))]
    pub name: String,
    /// Preserved author annotation.
    #[serde(rename = "_note", default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Initiating trigger.
    pub entry: Trigger,
    /// First node identity.
    #[schemars(with = "crate::schema::UlidText")]
    #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_NODE)))]
    pub start: Ulid,
    /// Nodes in authored order.
    pub nodes: Vec<Node>,
    /// Connections in authored order.
    pub edges: Vec<Edge>,
    /// Graph-local declarations.
    pub locals: Vec<VarDecl>,
}

/// What a trigger is about (ADR-0038 R6): "When Grak dies".
///
/// Hand-written `Deserialize` with exact keys per variant, like [`Trigger`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Subject {
    /// This one placement: "When Grak dies".
    Placement {
        /// The placement.
        #[schemars(with = "crate::schema::UlidText")]
        #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_PLACEMENT)))]
        target: Ulid,
    },
    /// Any placement of this creature, item or prop: "When any Goblin dies".
    Prefab {
        /// The creature, item or prop.
        #[schemars(with = "crate::schema::UlidText")]
        #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_PREFAB)))]
        target: Ulid,
    },
    /// Anything carrying this tag: "When anything tagged wolfpack dies".
    Tag {
        /// The tag, matched exactly.
        tag: String,
    },
    /// Every death of a placed creature, chosen on purpose: "When anything
    /// dies". It references nothing.
    Any,
}

/// Declarative initiating event; symbolic custom ids are not object ids.
///
/// Deserialization rejects unknown fields for every variant, including unit
/// variants where serde's derived `deny_unknown_fields` would otherwise ignore
/// trailing fields on internally tagged enums.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Trigger {
    /// Entering an area.
    AreaEnter,
    /// Leaving an area.
    AreaExit,
    /// Interacting with an object.
    Interact,
    /// Entering a dialogue node.
    DialogueNode,
    /// Changing quest state.
    QuestStateChange {
        /// The quest that changed, when the page is about one quest.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[schemars(with = "Option<crate::schema::UlidText>")]
        #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_QUEST)))]
        quest: Option<Ulid>,
        /// The state it entered, when the page is about one state.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[schemars(with = "Option<crate::schema::UlidText>")]
        #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_QUEST_STATE)))]
        state: Option<Ulid>,
    },
    /// Relative tick timer.
    Timer {
        /// Relative ticks, including zero and the full unsigned range.
        ticks: u64,
    },
    /// Starting combat.
    CombatStart,
    /// Ending combat.
    CombatEnd,
    /// Death event.
    Death {
        /// What dies, when the page names it; absent is refused when pages run.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        subject: Option<Subject>,
    },
    /// Acquiring an item.
    ItemAcquired,
    /// Extension vocabulary trigger.
    Custom {
        /// Symbolic vocabulary key.
        id: String,
    },
}

/// Identified graph node.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Node {
    /// Stable node identity.
    #[schemars(with = "crate::schema::UlidText")]
    pub id: Ulid,
    /// Declarative operation.
    pub body: NodeBody,
}

/// Stored operation; expressions remain opaque until later compilation.
///
/// Deserialization rejects unknown fields for every variant, including unit
/// shapes, for the same internally tagged reason documented on [`Trigger`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum NodeBody {
    /// Evaluate a condition with true/false ports.
    Condition {
        /// Opaque expression.
        expr: String,
    },
    /// Invoke an action with a next port.
    Action {
        /// Symbolic action and arguments.
        call: ActionCall,
    },
    /// Branch through zero-based case ports.
    Branch {
        /// Opaque expression.
        expr: String,
        /// Cases in authored order.
        cases: Vec<DataValue>,
    },
    /// Ordered references to nodes in this graph.
    Sequence {
        /// Child node identities, in execution order.
        #[schemars(with = "Vec<crate::schema::UlidText>")]
        #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_NODE)))]
        nodes: Vec<Ulid>,
    },
    /// Wait a relative tick count; no absolute scheduling occurs here.
    Wait {
        /// Relative ticks, including zero and the full unsigned range.
        ticks: u64,
    },
    /// Call a script vocabulary entry.
    CallScript {
        /// Symbolic script key.
        script_id: String,
        /// Named tagged arguments.
        args: BTreeMap<String, DataValue>,
    },
    /// Call another authored graph.
    CallGraph {
        /// Authored graph identity.
        #[schemars(with = "crate::schema::UlidText")]
        #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_GRAPH)))]
        graph_id: Ulid,
        /// Named tagged arguments.
        args: BTreeMap<String, DataValue>,
    },
    /// Run a declared check; takes the `true` or `false` port.
    Check {
        /// Symbolic check and arguments.
        call: ActionCall,
    },
}

/// Output port of a graph node.
///
/// Deserialization rejects unknown fields for every variant, including unit
/// shapes, for the same internally tagged reason documented on [`Trigger`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Port {
    /// Sequential continuation.
    Next,
    /// Condition succeeds.
    True,
    /// Condition fails.
    False,
    /// Branch case.
    Case {
        /// Zero-based authored case position.
        index: u32,
    },
}

/// Ordered graph connection; endpoint validation is deferred to T011.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Edge {
    /// Source node identity.
    #[schemars(with = "crate::schema::UlidText")]
    #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_NODE)))]
    pub from: Ulid,
    /// Source output port.
    pub port: Port,
    /// Destination node identity.
    #[schemars(with = "crate::schema::UlidText")]
    #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_NODE)))]
    pub to: Ulid,
}

/// Declarative action invocation, without function pointers or a registry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ActionCall {
    /// Symbolic action vocabulary key.
    pub action_id: String,
    /// Named tagged arguments.
    pub args: BTreeMap<String, DataValue>,
}

/// Schema-able declaration of an action's parameter surface.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ActionSignature {
    /// Symbolic action vocabulary key.
    pub action_id: String,
    /// Parameters in declaration order.
    pub parameters: Vec<ActionParameter>,
}

/// Declarative action parameter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ActionParameter {
    /// Argument name.
    pub name: String,
    /// Accepted category.
    pub value_type: ValueType,
    /// Whether the caller must supply this argument.
    pub required: bool,
}

/// The page action that moves a quest: parameters `quest` then `state`.
pub const QUEST_SET: &str = "quest.set";
/// The page check that reads a quest: parameters `quest` then `state`.
pub const QUEST_IS: &str = "quest.is";

fn quest_state_signature(action_id: &str) -> ActionSignature {
    let parameter = |name: &str| ActionParameter {
        name: name.into(),
        value_type: ValueType::ObjectRef,
        required: true,
    };
    ActionSignature {
        action_id: action_id.into(),
        parameters: vec![parameter("quest"), parameter("state")],
    }
}

/// The engine's declared page actions: exactly `quest.set`, with parameters
/// `quest` then `state`, both `ValueType::ObjectRef` and required.
pub fn page_actions() -> Vec<ActionSignature> {
    vec![quest_state_signature(QUEST_SET)]
}

/// The engine's declared page checks: exactly `quest.is`, with the same two
/// parameters as [`page_actions`].
pub fn page_checks() -> Vec<ActionSignature> {
    vec![quest_state_signature(QUEST_IS)]
}

/// What this engine build's page interpreter runs (ADR-0039 A3.8). Each
/// list is sorted ascending; `crpg-script`'s pin test keeps it true.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExecutableSet {
    /// Trigger `kind` words that run.
    pub triggers: &'static [&'static str],
    /// Node body `kind` words that run.
    pub nodes: &'static [&'static str],
    /// Declared page action ids.
    pub actions: &'static [&'static str],
    /// Declared page check ids.
    pub checks: &'static [&'static str],
}

/// The page interpreter's executable set for this engine build (ADR-0039 A3.8).
pub const EXECUTABLE_SET: ExecutableSet = ExecutableSet {
    triggers: &["death", "quest_state_change"],
    nodes: &["action", "check", "wait"],
    actions: &[QUEST_SET],
    checks: &[QUEST_IS],
};

/// The engine's operation namespaces (ADR-0039 A1.2), sorted ascending.
pub const ENGINE_NAMESPACES: &[&str] = &[
    "area", "check", "combat", "create", "dialogue", "item", "level", "party", "quest", "rest",
    "var",
];

/// Most bytes of one namespace or name part (A1.1).
pub const MAX_ID_PART_BYTES: usize = 32;

/// Most bytes of an operation id (A1.1).
pub const MAX_OPERATION_ID_BYTES: usize = 64;

impl Trigger {
    /// The serde `kind` word. Exhaustive.
    pub fn kind_word(&self) -> &'static str {
        match self {
            Self::AreaEnter => "area_enter",
            Self::AreaExit => "area_exit",
            Self::Interact => "interact",
            Self::DialogueNode => "dialogue_node",
            Self::QuestStateChange { .. } => "quest_state_change",
            Self::Timer { .. } => "timer",
            Self::CombatStart => "combat_start",
            Self::CombatEnd => "combat_end",
            Self::Death { .. } => "death",
            Self::ItemAcquired => "item_acquired",
            Self::Custom { .. } => "custom",
        }
    }
}

impl NodeBody {
    /// The serde `kind` word. Exhaustive.
    pub fn kind_word(&self) -> &'static str {
        match self {
            Self::Condition { .. } => "condition",
            Self::Action { .. } => "action",
            Self::Branch { .. } => "branch",
            Self::Sequence { .. } => "sequence",
            Self::Wait { .. } => "wait",
            Self::CallScript { .. } => "call_script",
            Self::CallGraph { .. } => "call_graph",
            Self::Check { .. } => "check",
        }
    }
}

/// Text before the first `.`, or `None` when `id` has no `.`.
pub fn id_namespace(id: &str) -> Option<&str> {
    id.split_once('.').map(|(namespace, _)| namespace)
}

/// Whether `namespace` is in `ENGINE_NAMESPACES`.
pub fn is_engine_namespace(namespace: &str) -> bool {
    ENGINE_NAMESPACES.contains(&namespace)
}

/// A1.1 part: 1..=32 bytes, first `a-z`, then `a-z`, `0-9` or `_`.
pub fn is_id_part(part: &str) -> bool {
    let bytes = part.as_bytes();
    let Some((&first, rest)) = bytes.split_first() else {
        return false;
    };
    bytes.len() <= MAX_ID_PART_BYTES
        && first.is_ascii_lowercase()
        && rest
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'_')
}

/// A1.1 id: exactly one `.`, both sides `is_id_part`, at most 64 bytes.
pub fn is_operation_id(id: &str) -> bool {
    if id.len() > MAX_OPERATION_ID_BYTES {
        return false;
    }
    let Some((namespace, name)) = id.split_once('.') else {
        return false;
    };
    !name.contains('.') && is_id_part(namespace) && is_id_part(name)
}

fn exact_keys<'de, D: serde::Deserializer<'de>>(
    map: &BTreeMap<String, Value>,
    allowed: &'static [&'static str],
) -> Result<(), D::Error> {
    let expected: BTreeSet<&str> = allowed.iter().copied().collect();
    let actual: BTreeSet<&str> = map.keys().map(String::as_str).collect();
    if actual == expected {
        return Ok(());
    }
    for key in &actual {
        if !expected.contains(key) {
            return Err(de::Error::unknown_field(key, allowed));
        }
    }
    for key in &expected {
        if !actual.contains(key) {
            return Err(de::Error::missing_field(key));
        }
    }
    Ok(())
}

/// Like [`exact_keys`], but only `required` keys must be present; `allowed`
/// lists every key the object may carry.
fn keys_with_optional<'de, D: serde::Deserializer<'de>>(
    map: &BTreeMap<String, Value>,
    allowed: &'static [&'static str],
    required: &'static [&'static str],
) -> Result<(), D::Error> {
    for key in map.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(de::Error::unknown_field(key, allowed));
        }
    }
    for key in required {
        if !map.contains_key(*key) {
            return Err(de::Error::missing_field(key));
        }
    }
    Ok(())
}

/// An optional field: absent or `null` is `None`.
fn optional_field<'de, D: serde::Deserializer<'de>, T: serde::de::DeserializeOwned>(
    map: &BTreeMap<String, Value>,
    name: &'static str,
) -> Result<Option<T>, D::Error> {
    match map.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => serde_json::from_value(value.clone())
            .map(Some)
            .map_err(de::Error::custom),
    }
}

fn field<'de, D: serde::Deserializer<'de>, T: serde::de::DeserializeOwned>(
    map: &BTreeMap<String, Value>,
    name: &'static str,
) -> Result<T, D::Error> {
    map.get(name)
        .cloned()
        .ok_or_else(|| de::Error::missing_field(name))
        .and_then(|value| serde_json::from_value(value).map_err(de::Error::custom))
}

impl<'de> Deserialize<'de> for Trigger {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let map = BTreeMap::<String, Value>::deserialize(deserializer)?;
        let kind = map
            .get("kind")
            .and_then(Value::as_str)
            .ok_or_else(|| de::Error::missing_field("kind"))?;
        match kind {
            "area_enter" => {
                exact_keys::<D>(&map, &["kind"])?;
                Ok(Self::AreaEnter)
            }
            "area_exit" => {
                exact_keys::<D>(&map, &["kind"])?;
                Ok(Self::AreaExit)
            }
            "interact" => {
                exact_keys::<D>(&map, &["kind"])?;
                Ok(Self::Interact)
            }
            "dialogue_node" => {
                exact_keys::<D>(&map, &["kind"])?;
                Ok(Self::DialogueNode)
            }
            "quest_state_change" => {
                keys_with_optional::<D>(&map, &["kind", "quest", "state"], &["kind"])?;
                Ok(Self::QuestStateChange {
                    quest: optional_field::<D, Ulid>(&map, "quest")?,
                    state: optional_field::<D, Ulid>(&map, "state")?,
                })
            }
            "timer" => {
                exact_keys::<D>(&map, &["kind", "ticks"])?;
                Ok(Self::Timer {
                    ticks: field::<D, u64>(&map, "ticks")?,
                })
            }
            "combat_start" => {
                exact_keys::<D>(&map, &["kind"])?;
                Ok(Self::CombatStart)
            }
            "combat_end" => {
                exact_keys::<D>(&map, &["kind"])?;
                Ok(Self::CombatEnd)
            }
            "death" => {
                keys_with_optional::<D>(&map, &["kind", "subject"], &["kind"])?;
                Ok(Self::Death {
                    subject: optional_field::<D, Subject>(&map, "subject")?,
                })
            }
            "item_acquired" => {
                exact_keys::<D>(&map, &["kind"])?;
                Ok(Self::ItemAcquired)
            }
            "custom" => {
                exact_keys::<D>(&map, &["kind", "id"])?;
                Ok(Self::Custom {
                    id: field::<D, String>(&map, "id")?,
                })
            }
            other => Err(de::Error::unknown_variant(
                other,
                &[
                    "area_enter",
                    "area_exit",
                    "interact",
                    "dialogue_node",
                    "quest_state_change",
                    "timer",
                    "combat_start",
                    "combat_end",
                    "death",
                    "item_acquired",
                    "custom",
                ],
            )),
        }
    }
}

impl<'de> Deserialize<'de> for Subject {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let map = BTreeMap::<String, Value>::deserialize(deserializer)?;
        let kind = map
            .get("kind")
            .and_then(Value::as_str)
            .ok_or_else(|| de::Error::missing_field("kind"))?;
        match kind {
            "placement" => {
                exact_keys::<D>(&map, &["kind", "target"])?;
                Ok(Self::Placement {
                    target: field::<D, Ulid>(&map, "target")?,
                })
            }
            "prefab" => {
                exact_keys::<D>(&map, &["kind", "target"])?;
                Ok(Self::Prefab {
                    target: field::<D, Ulid>(&map, "target")?,
                })
            }
            "tag" => {
                exact_keys::<D>(&map, &["kind", "tag"])?;
                Ok(Self::Tag {
                    tag: field::<D, String>(&map, "tag")?,
                })
            }
            "any" => {
                exact_keys::<D>(&map, &["kind"])?;
                Ok(Self::Any)
            }
            other => Err(de::Error::unknown_variant(
                other,
                &["placement", "prefab", "tag", "any"],
            )),
        }
    }
}

impl<'de> Deserialize<'de> for NodeBody {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let map = BTreeMap::<String, Value>::deserialize(deserializer)?;
        let kind = map
            .get("kind")
            .and_then(Value::as_str)
            .ok_or_else(|| de::Error::missing_field("kind"))?;
        match kind {
            "condition" => {
                exact_keys::<D>(&map, &["kind", "expr"])?;
                Ok(Self::Condition {
                    expr: field::<D, String>(&map, "expr")?,
                })
            }
            "action" => {
                exact_keys::<D>(&map, &["kind", "call"])?;
                Ok(Self::Action {
                    call: field::<D, ActionCall>(&map, "call")?,
                })
            }
            "branch" => {
                exact_keys::<D>(&map, &["kind", "expr", "cases"])?;
                let cases = field::<D, Vec<DataValue>>(&map, "cases")?;
                let expr = field::<D, String>(&map, "expr")?;
                Ok(Self::Branch { expr, cases })
            }
            "sequence" => {
                exact_keys::<D>(&map, &["kind", "nodes"])?;
                Ok(Self::Sequence {
                    nodes: field::<D, Vec<Ulid>>(&map, "nodes")?,
                })
            }
            "wait" => {
                exact_keys::<D>(&map, &["kind", "ticks"])?;
                Ok(Self::Wait {
                    ticks: field::<D, u64>(&map, "ticks")?,
                })
            }
            "call_script" => {
                exact_keys::<D>(&map, &["kind", "script_id", "args"])?;
                let args = field::<D, BTreeMap<String, DataValue>>(&map, "args")?;
                let script_id = field::<D, String>(&map, "script_id")?;
                Ok(Self::CallScript { script_id, args })
            }
            "call_graph" => {
                exact_keys::<D>(&map, &["kind", "graph_id", "args"])?;
                let args = field::<D, BTreeMap<String, DataValue>>(&map, "args")?;
                let graph_id = field::<D, Ulid>(&map, "graph_id")?;
                Ok(Self::CallGraph { graph_id, args })
            }
            "check" => {
                exact_keys::<D>(&map, &["kind", "call"])?;
                Ok(Self::Check {
                    call: field::<D, ActionCall>(&map, "call")?,
                })
            }
            other => Err(de::Error::unknown_variant(
                other,
                &[
                    "condition",
                    "action",
                    "branch",
                    "sequence",
                    "wait",
                    "call_script",
                    "call_graph",
                    "check",
                ],
            )),
        }
    }
}

impl<'de> Deserialize<'de> for Port {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let map = BTreeMap::<String, Value>::deserialize(deserializer)?;
        let kind = map
            .get("kind")
            .and_then(Value::as_str)
            .ok_or_else(|| de::Error::missing_field("kind"))?;
        match kind {
            "next" => {
                exact_keys::<D>(&map, &["kind"])?;
                Ok(Self::Next)
            }
            "true" => {
                exact_keys::<D>(&map, &["kind"])?;
                Ok(Self::True)
            }
            "false" => {
                exact_keys::<D>(&map, &["kind"])?;
                Ok(Self::False)
            }
            "case" => {
                exact_keys::<D>(&map, &["kind", "index"])?;
                Ok(Self::Case {
                    index: field::<D, u32>(&map, "index")?,
                })
            }
            other => Err(de::Error::unknown_variant(
                other,
                &["next", "true", "false", "case"],
            )),
        }
    }
}
