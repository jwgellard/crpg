//! Operations: the one authoritative command path (ADR-0039 A1).
//!
//! T182b holds the vocabulary and A1.3 steps 1 and 2: the [`Operation`], the
//! stores and scopes a handler declares, the handler's context type, and the
//! [`OperationRegistry`] with its faults and [`OperationRegistry::admit`].
//! T182c adds the context's unit budget and [`Applied`]; the staged apply of
//! steps 4–7 is `HistoryWorld::apply_operation` in `history/apply.rs`, because
//! it needs the wrapper's private fields. T182d adds the combat built-ins and
//! the `CombatAction` adapter (`builtins.rs`); T182e adds `rest.take`, the first
//! handler built-in; T184d adds `area.travel`, run by `Campaign::apply_operation`
//! over two wrappers. Nothing in this module mutates a world itself.

mod builtins;
mod context;
mod registry;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

use crpg_core::EntityId;
use crpg_data::{ActionCall, DataValue, SignatureError};

use crate::combat::{ActionOutcome, CombatError};
use crate::history::HistoryError;

pub(crate) use self::builtins::{
    travel_destination, travel_refusal, AREA_NO_CAMPAIGN, AREA_SAME_AREA, AREA_UNKNOWN_DESTINATION,
    COMBAT_CHANGES,
};
pub use self::context::{OperationContext, Scope, Store, StoreSet};
pub(crate) use self::registry::Entry;
pub use self::registry::{
    HandlerBinding, OperationHandler, OperationRegistry, RegistryError, TargetRule,
};

/// The built-in travel operation: moves the actor to another area of the
/// campaign under a new id (ADR-0039 A2.4).
pub const AREA_TRAVEL: &str = "area.travel";

/// The combat built-in for `CombatAction::UseAbility`.
pub const COMBAT_USE_ABILITY: &str = "combat.use_ability";
/// The combat built-in for `CombatAction::EndTurn`.
pub const COMBAT_END_TURN: &str = "combat.end_turn";
/// The combat built-in for `CombatAction::Stop`.
pub const COMBAT_STOP: &str = "combat.stop";
/// The built-in that closes an ended encounter (T204r3): server-only, journaled
/// as one `Operation`, refused while the fight still runs.
pub const COMBAT_RELEASE: &str = "combat.release";

/// The operation ids only the server may enter, ascending (T204r3 S-4). The
/// registry answers [`OperationRegistry::is_server_only`] from this list.
pub const SERVER_ONLY: [&str; 1] = [COMBAT_RELEASE];

/// The built-in rest operation: refreshes a record's `OnRest` pools (T182e).
pub const REST_TAKE: &str = "rest.take";

/// One call's unit budget: D17's per-slice limit (ADR-0039 A1.3).
pub const MAX_OPERATION_UNITS: u32 = 100_000;

/// One game-rule command (A1.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Operation {
    /// `<namespace>.<name>`; checked at step 1, not here.
    pub id: String,
    /// The entity issuing the operation.
    pub actor: EntityId,
    /// The entity the operation is aimed at, when its target rule allows one.
    pub target: Option<EntityId>,
    /// Typed arguments, checked against the id's signature at step 2.
    pub args: BTreeMap<String, DataValue>,
}

impl Operation {
    /// `ActionCall { action_id: self.id.clone(), args: self.args.clone() }`.
    pub fn call(&self) -> ActionCall {
        ActionCall {
            action_id: self.id.clone(),
            args: self.args.clone(),
        }
    }
}

/// What an applied operation returns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Applied {
    /// A combat built-in: `perform_action`'s value (T182d).
    Combat(Option<ActionOutcome>),
    /// Any other operation; it journaled one `HistoryEvent::Operation`.
    Done,
}

/// A handler's own refusal (steps 4 and 5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HandlerRefusal {
    /// A combat built-in's refusal: today's error, unchanged.
    Combat(CombatError),
    /// A rule refusal with its namespaced reason id, e.g. `rest.in_encounter`.
    Rule(&'static str),
    /// A context call past the unit budget.
    Budget,
}

impl fmt::Display for HandlerRefusal {
    /// The combat error's own text, `Rule at operation: <reason>` or `Budget at operation`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Combat(error) => write!(f, "{error}"),
            Self::Rule(reason) => write!(f, "Rule at operation: {reason}"),
            Self::Budget => write!(f, "Budget at operation"),
        }
    }
}

impl Error for HandlerRefusal {
    /// The combat error, when this refusal wraps one.
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Combat(error) => Some(error),
            Self::Rule(_) | Self::Budget => None,
        }
    }
}

/// Why `admit` or `apply_operation` refused; [`step`](Self::step) names the A1.3 step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OperationRefusal {
    /// The id is not `<namespace>.<name>` in the A1.1 grammar (step 1).
    BadOperationId,
    /// The id is well formed but no handler is registered for it (step 1).
    UnknownOperation,
    /// The arguments do not match the id's signature (step 2).
    Arguments(SignatureError),
    /// The canonical call text exceeds `MAX_OPERATION_CALL_BYTES` (step 2).
    CallTooLarge,
    /// The target breaks the handler's target rule (step 2).
    Target,
    /// The handler's precondition refused on the live world (step 4).
    Precondition(HandlerRefusal),
    /// The handler's run refused on the staged world (step 5).
    Run(HandlerRefusal),
    /// The run exhausted its unit budget (step 5).
    Budget,
    /// The run changed a store it did not declare (step 6).
    NotAllowedChange {
        /// The first undeclared store that changed.
        store: Store,
    },
    /// The history commit refused the staged result (step 7).
    Commit(HistoryError),
}

impl OperationRefusal {
    /// The A1.3 step that refused: 1, 2, 4, 5, 6 or 7.
    pub fn step(&self) -> u8 {
        match self {
            Self::BadOperationId | Self::UnknownOperation => 1,
            Self::Arguments(_) | Self::CallTooLarge | Self::Target => 2,
            Self::Precondition(_) => 4,
            Self::Run(_) | Self::Budget => 5,
            Self::NotAllowedChange { .. } => 6,
            Self::Commit(_) => 7,
        }
    }

    /// The variant's name, as `Display` spells it.
    fn name(&self) -> &'static str {
        match self {
            Self::BadOperationId => "BadOperationId",
            Self::UnknownOperation => "UnknownOperation",
            Self::Arguments(_) => "Arguments",
            Self::CallTooLarge => "CallTooLarge",
            Self::Target => "Target",
            Self::Precondition(_) => "Precondition",
            Self::Run(_) => "Run",
            Self::Budget => "Budget",
            Self::NotAllowedChange { .. } => "NotAllowedChange",
            Self::Commit(_) => "Commit",
        }
    }
}

impl fmt::Display for OperationRefusal {
    /// Renders `<Variant> at operation/<step>`, e.g. `Budget at operation/5`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} at operation/{}", self.name(), self.step())
    }
}

impl Error for OperationRefusal {
    /// The wrapped signature, handler or history error, when there is one.
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Arguments(error) => Some(error),
            Self::Precondition(refusal) | Self::Run(refusal) => Some(refusal),
            Self::Commit(error) => Some(error),
            _ => None,
        }
    }
}
