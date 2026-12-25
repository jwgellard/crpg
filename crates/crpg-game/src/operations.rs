//! The operation signature table and compile's page-call checks (ADR-0039 A1.2,
//! A2.2, A3.8; T194).

use std::collections::{BTreeMap, BTreeSet};

use crpg_data::{
    id_namespace, is_engine_namespace, ActionSignature, ActionsDocument, DataValue, Diagnostic,
    DiagnosticCode, Document, LoadedCampaign, NodeBody, Severity, SourcePath, VarDecl,
    VariableScope, QUEST_IS, QUEST_SET,
};
use crpg_sim::OperationRegistry;

use crate::compile::escape_segment;

/// Where one operation of the table comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OperationSource {
    /// An engine built-in, read from `crpg_sim::OperationRegistry::builtins()`.
    Builtin,
    /// An `operations` entry of a `crpg.actions/1` document.
    Declared {
        /// The declaring document.
        file: SourcePath,
        /// Its declared target rule.
        target: crpg_data::OperationTarget,
    },
}

/// One operation of the table: its signature and its source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OperationEntry {
    signature: ActionSignature,
    source: OperationSource,
}

impl OperationEntry {
    /// The operation's id and typed parameters.
    pub fn signature(&self) -> &ActionSignature {
        &self.signature
    }
    /// Built-in or declared.
    pub fn source(&self) -> &OperationSource {
        &self.source
    }
}

/// The definition's operations (ADR-0039 A1.2): the engine's built-ins and
/// every declared operation, by id. Built only by `compile`; immutable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OperationTable {
    entries: BTreeMap<String, OperationEntry>,
}

impl OperationTable {
    /// The table of one validated campaign (stage 4).
    pub(crate) fn from_loaded(loaded: &LoadedCampaign) -> Self {
        let declared = loaded
            .documents
            .iter()
            .filter_map(|(path, document)| match document {
                Document::Actions(actions) => Some((path, actions)),
                _ => None,
            });
        Self::build(declared)
    }
    /// The built-ins, then each document's `operations` in order (O-1).
    fn build<'a>(
        declared: impl IntoIterator<Item = (&'a SourcePath, &'a ActionsDocument)>,
    ) -> Self {
        let mut entries = BTreeMap::new();
        let builtins = OperationRegistry::builtins();
        for id in builtins.ids() {
            let signature = builtins
                .signature(id)
                .expect("an id of the built-ins has a signature");
            entries.entry(id.to_owned()).or_insert(OperationEntry {
                signature: signature.clone(),
                source: OperationSource::Builtin,
            });
        }
        for (path, document) in declared {
            for operation in &document.operations {
                entries
                    .entry(operation.action_id.clone())
                    .or_insert(OperationEntry {
                        signature: operation.action_signature(),
                        source: OperationSource::Declared {
                            file: path.clone(),
                            target: operation.target,
                        },
                    });
            }
        }
        Self { entries }
    }
    /// The operation `id`, built-in or declared.
    pub fn get(&self, id: &str) -> Option<&OperationEntry> {
        self.entries.get(id)
    }
    /// Every operation id, ascending.
    pub fn ids(&self) -> impl Iterator<Item = &str> + '_ {
        self.entries.keys().map(String::as_str)
    }
    /// The declared operations' signatures, ascending by id: what a host
    /// passes to `OperationRegistry::new` (which adds the built-ins itself).
    pub fn declared_signatures(&self) -> Vec<ActionSignature> {
        self.entries
            .values()
            .filter(|entry| matches!(entry.source, OperationSource::Declared { .. }))
            .map(|entry| entry.signature.clone())
            .collect()
    }
}

/// Compile's stage-4 page checks: call ids and variable uses (O-3–O-7).
pub(crate) fn page_findings(
    loaded: &LoadedCampaign,
    operations: &OperationTable,
    pages_call_operations: bool,
) -> Vec<Diagnostic> {
    let unusable = unusable_variables(loaded);
    let mut out = Vec::new();
    for (path, document) in &loaded.documents {
        let Document::Triggers(triggers) = document else {
            continue;
        };
        for (g, graph) in triggers.graphs.iter().enumerate() {
            for (j, node) in graph.nodes.iter().enumerate() {
                let (step, call) = match &node.body {
                    NodeBody::Action { call } => (Step::Action, call),
                    NodeBody::Check { call } => (Step::Check, call),
                    _ => continue,
                };
                if let Some(fault) =
                    judge_call(operations, step, &call.action_id, pages_call_operations)
                {
                    let (message, suggested_fix) = match fault {
                        CallFault::Unknown => (
                            format!(
                                "page {} node {} calls {:?}, which no engine operation or page action provides",
                                graph.id, node.id, call.action_id
                            ),
                            "call an engine operation such as rest.take, or a page action such as quest.set",
                        ),
                        CallFault::NotAllowed => (
                            format!(
                                "page {} node {} calls operation {:?}; pages cannot call operations in this engine build",
                                graph.id, node.id, call.action_id
                            ),
                            "remove the call, or call a page action such as quest.set",
                        ),
                        CallFault::CheckStep => (
                            format!(
                                "page {} node {} calls operation {:?} from a check step; only an action step can call an operation",
                                graph.id, node.id, call.action_id
                            ),
                            "move the call to an action step",
                        ),
                    };
                    out.push(Diagnostic {
                        file: Some(path.clone()),
                        pointer: format!("/graphs/{g}/nodes/{j}/body/call/action_id"),
                        severity: Severity::Error,
                        code: DiagnosticCode::UnknownAction,
                        message,
                        suggested_fix: Some(suggested_fix.to_owned()),
                    });
                }
                for (key, value) in &call.args {
                    let mut seen = BTreeSet::new();
                    let mut stack = vec![value];
                    while let Some(current) = stack.pop() {
                        match current {
                            DataValue::List(items) => {
                                for item in items.iter().rev() {
                                    stack.push(item);
                                }
                            }
                            DataValue::Map(map) => {
                                for item in map.values().rev() {
                                    stack.push(item);
                                }
                            }
                            DataValue::Text(text) => {
                                if !seen.insert(text.as_str()) {
                                    continue;
                                }
                                if let Some(scope) = unusable.get(text.as_str()) {
                                    let word = if *scope == VariableScope::World {
                                        "world"
                                    } else {
                                        "graph"
                                    };
                                    out.push(Diagnostic {
                                        file: Some(path.clone()),
                                        pointer: format!(
                                            "/graphs/{g}/nodes/{j}/body/call/args/{}",
                                            escape_segment(key)
                                        ),
                                        severity: Severity::Error,
                                        code: VARIABLE_USE_CODE,
                                        message: format!(
                                            "page {} node {} argument {key} names {word} variable {text:?}, which has no store",
                                            graph.id, node.id
                                        ),
                                        suggested_fix: Some(
                                            "declare the variable with campaign or area scope, or remove the argument that names it"
                                                .to_owned(),
                                        ),
                                    });
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
    }
    out
}

/// The code of a `World`/`Graph` variable use (Reading 8, Decision 1).
const VARIABLE_USE_CODE: DiagnosticCode = DiagnosticCode::UnsupportedVariableScope;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Action,
    Check,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CallFault {
    Unknown,
    NotAllowed,
    CheckStep,
}

/// Reading 7's judgement of one call id.
fn judge_call(
    operations: &OperationTable,
    step: Step,
    id: &str,
    pages_call_operations: bool,
) -> Option<CallFault> {
    if id == QUEST_SET || id == QUEST_IS {
        return None;
    }
    if operations.get(id).is_some() {
        if !pages_call_operations {
            return Some(CallFault::NotAllowed);
        }
        if step == Step::Check {
            return Some(CallFault::CheckStep);
        }
        return None;
    }
    if id_namespace(id).is_some_and(is_engine_namespace) {
        return Some(CallFault::Unknown);
    }
    None
}

/// Every unusable name and the scope of its first World/Graph declaration.
fn unusable_variables(loaded: &LoadedCampaign) -> BTreeMap<String, VariableScope> {
    let mut out = BTreeMap::new();
    {
        let mut record = |declarations: &[VarDecl]| {
            for declaration in declarations {
                if matches!(
                    declaration.scope,
                    VariableScope::World | VariableScope::Graph
                ) {
                    out.entry(declaration.name.clone())
                        .or_insert_with(|| declaration.scope.clone());
                }
            }
        };
        for document in loaded.documents.values() {
            match document {
                Document::Variables(document) => record(&document.variables),
                Document::World(world) => record(&world.variables),
                Document::Triggers(triggers) => {
                    for graph in &triggers.graphs {
                        record(&graph.locals);
                    }
                }
                _ => {}
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use std::str::FromStr;

    use crpg_data::{
        ActionParameter, ActionSignature, ActionsDocument, OperationSignature, OperationTarget,
        SourcePath, ValueType,
    };

    use super::*;

    fn package_a() -> ActionsDocument {
        let parameter = |name: &str, value_type: ValueType, required: bool| ActionParameter {
            name: name.to_owned(),
            value_type,
            required,
        };
        ActionsDocument {
            note: None,
            namespace: "mygame".to_owned(),
            actions: vec![ActionSignature {
                action_id: "mygame.say".to_owned(),
                parameters: vec![
                    parameter("a", ValueType::Text, false),
                    parameter("text", ValueType::Text, true),
                ],
            }],
            checks: vec![ActionSignature {
                action_id: "mygame.is_rich".to_owned(),
                parameters: vec![],
            }],
            operations: vec![
                OperationSignature {
                    action_id: "mygame.open".to_owned(),
                    target: OperationTarget::Required,
                    parameters: vec![],
                },
                OperationSignature {
                    action_id: "mygame.teleport".to_owned(),
                    target: OperationTarget::None,
                    parameters: vec![parameter("destination", ValueType::Text, true)],
                },
            ],
            triggers: vec![],
        }
    }

    // U1
    #[test]
    fn judge_call_follows_reading_7() {
        let path = SourcePath::from_str("actions/mygame.json").expect("source path");
        let document = package_a();
        let table = OperationTable::build([(&path, &document)]);
        let rows = [
            (Step::Action, "rest.take"),
            (Step::Action, "mygame.open"),
            (Step::Check, "combat.stop"),
            (Step::Check, "mygame.open"),
            (Step::Action, "combat.no_such_operation"),
            (Step::Check, "quest.no_such_check"),
            (Step::Action, "quest.set"),
            (Step::Action, "quest.is"),
            (Step::Check, "quest.is"),
            (Step::Action, "mygame.say"),
            (Step::Action, "mygame.no_such_action"),
            (Step::Check, "mygame.is_rich"),
            (Step::Action, "nonamespace"),
        ];
        let expected = [
            (Some(CallFault::NotAllowed), None),
            (Some(CallFault::NotAllowed), None),
            (Some(CallFault::NotAllowed), Some(CallFault::CheckStep)),
            (Some(CallFault::NotAllowed), Some(CallFault::CheckStep)),
            (Some(CallFault::Unknown), Some(CallFault::Unknown)),
            (Some(CallFault::Unknown), Some(CallFault::Unknown)),
            (None, None),
            (None, None),
            (None, None),
            (None, None),
            (None, None),
            (None, None),
            (None, None),
        ];
        for ((step, id), (when_false, when_true)) in rows.into_iter().zip(expected) {
            assert_eq!(
                judge_call(&table, step, id, false),
                when_false,
                "{step:?} {id} when the gate is shut"
            );
            assert_eq!(
                judge_call(&table, step, id, true),
                when_true,
                "{step:?} {id} when the gate is open"
            );
        }
    }

    // U2
    #[test]
    fn build_with_no_documents_is_the_builtins() {
        let table = OperationTable::build(std::iter::empty::<(&SourcePath, &ActionsDocument)>());
        let builtins = OperationRegistry::builtins();
        let ids: Vec<&str> = table.ids().collect();
        let expected: Vec<&str> = builtins.ids().collect();
        assert_eq!(ids, expected);
        assert!(table.declared_signatures().is_empty());
    }
}
