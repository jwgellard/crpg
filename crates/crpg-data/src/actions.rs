//! `crpg.actions/1`: one package's declared extension surface (ADR-0039 X5,
//! T189).
//!
//! Declarations only: page action, page check and operation signatures and
//! custom trigger ids, all in the package's own namespace. No handler and no
//! code. Single-document rules are read-time `Malformed`; two documents
//! declaring one namespace is `validate`'s `duplicate_namespace`.

use std::collections::BTreeSet;

use crpg_core::Ulid;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{
    id_namespace, is_engine_namespace, is_id_part, is_operation_id, ActionParameter,
    ActionSignature, ActionSignatureStore, DataError, MAX_ACTION_SIGNATURES,
};

/// One package's declared extension surface: `crpg.actions/1` (ADR-0039 X5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ActionsDocument {
    /// Preserved author annotation.
    #[serde(rename = "_note", default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// The package's namespace (A1.1 part, not an engine namespace).
    pub namespace: String,
    /// Page actions, in authored order.
    pub actions: Vec<ActionSignature>,
    /// Page checks, in authored order.
    pub checks: Vec<ActionSignature>,
    /// Operations, in authored order.
    pub operations: Vec<OperationSignature>,
    /// Custom trigger ids, in authored order.
    pub triggers: Vec<TriggerDeclaration>,
}

/// A declared operation (A1.1): its id, target rule and typed parameters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OperationSignature {
    /// The operation id, `<namespace>.<name>`.
    pub action_id: String,
    /// Whether a target entity is asked for.
    pub target: OperationTarget,
    /// Parameters in declaration order.
    pub parameters: Vec<ActionParameter>,
}

/// Whether an operation takes a target entity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum OperationTarget {
    /// No target is asked for.
    None,
    /// A target may be given.
    Optional,
    /// A target must be given.
    Required,
}

/// A declared custom trigger id (`Trigger::Custom { id }`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TriggerDeclaration {
    /// The trigger id, `<namespace>.<name>`.
    pub trigger_id: String,
}

impl OperationSignature {
    /// Its id and parameters as an `ActionSignature`, for `validate_call`.
    pub fn action_signature(&self) -> ActionSignature {
        ActionSignature {
            action_id: self.action_id.clone(),
            parameters: self.parameters.clone(),
        }
    }
}

impl ActionsDocument {
    /// Whether `id` is declared in `actions`, `checks` or `operations`.
    pub fn declares(&self, id: &str) -> bool {
        self.actions
            .iter()
            .chain(&self.checks)
            .any(|signature| signature.action_id == id)
            || self
                .operations
                .iter()
                .any(|operation| operation.action_id == id)
    }
}

/// Single-document rules (T189 B-1), called from `validate_local`: the first
/// failure wins.
pub(crate) fn validate_actions_local(document: &ActionsDocument) -> Result<(), DataError> {
    let bad = |message: String| -> Result<(), DataError> { Err(crate::error::malformed(message)) };
    let namespace = document.namespace.as_str();
    if !is_id_part(namespace) {
        return bad(format!(
            "actions namespace {namespace:?} must be 1-32 bytes of a-z, 0-9 and _ starting with a-z"
        ));
    }
    if is_engine_namespace(namespace) {
        return bad(format!(
            "actions namespace {namespace:?} is an engine namespace"
        ));
    }

    for (list, len) in [
        ("actions", document.actions.len()),
        ("checks", document.checks.len()),
        ("operations", document.operations.len()),
        ("triggers", document.triggers.len()),
    ] {
        if len > MAX_ACTION_SIGNATURES {
            return bad(format!(
                "actions document lists more than {MAX_ACTION_SIGNATURES} {list}"
            ));
        }
    }

    // The callable ids of the three signature lists, in list then entry order.
    let callable = || {
        document
            .actions
            .iter()
            .chain(&document.checks)
            .map(|signature| signature.action_id.as_str())
            .chain(
                document
                    .operations
                    .iter()
                    .map(|operation| operation.action_id.as_str()),
            )
    };
    let triggers = || {
        document
            .triggers
            .iter()
            .map(|trigger| trigger.trigger_id.as_str())
    };

    for id in callable().chain(triggers()) {
        if !is_operation_id(id) {
            return bad(format!(
                "declared id {id:?} is not <namespace>.<name> as A1.1 requires"
            ));
        }
        if id_namespace(id) != Some(namespace) {
            return bad(format!(
                "declared id {id:?} is not in namespace {namespace:?}"
            ));
        }
    }

    let mut called = BTreeSet::new();
    let mut triggered = BTreeSet::new();
    let repeated = callable()
        .find(|id| !called.insert(*id))
        .or_else(|| triggers().find(|id| !triggered.insert(*id)));
    if let Some(id) = repeated {
        return bad(format!("declared id {id:?} appears twice"));
    }

    let operations = document
        .operations
        .iter()
        .map(OperationSignature::action_signature)
        .collect();
    for (list, signatures) in [
        ("actions", document.actions.clone()),
        ("checks", document.checks.clone()),
        ("operations", operations),
    ] {
        // Only the constructor's checks are wanted; the store is dropped.
        if let Err(error) = ActionSignatureStore::new(Ulid::NIL, signatures) {
            return bad(format!("{list} declarations: {error}"));
        }
    }
    Ok(())
}
