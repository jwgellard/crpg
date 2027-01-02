//! The operation registry and its construction faults (ADR-0039 A1.2, A1.3 steps 1–2).

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;
use std::sync::Arc;

use crpg_core::Ulid;
use crpg_data::{
    id_namespace, is_engine_namespace, is_operation_id, ActionBundleIdentity, ActionSignature,
    ActionSignatureStore, SignatureError, MAX_ACTION_SIGNATURES,
};

use crate::catalog::RulesCatalog;
use crate::history::MAX_OPERATION_CALL_BYTES;
use crate::operation::builtins::{builtin_table, CombatVerb};
use crate::operation::context::{OperationContext, StoreSet};
use crate::operation::{HandlerRefusal, Operation, OperationRefusal, SERVER_ONLY};
use crate::world::World;

/// Whether an operation takes a target (A1.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetRule {
    /// The operation has no target.
    Forbidden,
    /// The operation needs a target.
    Required,
    /// The target may be present or absent.
    Optional,
}

/// A trusted Rust handler (Reading 5): a target rule, a declared change set, a
/// precondition on the live world and a run on the staged clone.
#[derive(Debug, Clone, Copy)]
pub struct OperationHandler {
    /// Whether the call carries a target.
    pub target: TargetRule,
    /// Every store the run may change (A1.4).
    pub changes: StoreSet,
    /// Step 4: read-only, on the live world, outside the unit budget.
    pub precondition: fn(&World, &Operation) -> Result<(), HandlerRefusal>,
    /// Step 5: on the staged clone, through the context.
    pub run: fn(&mut OperationContext<'_>, &Operation) -> Result<(), HandlerRefusal>,
}

/// One handler filed under its operation id.
#[derive(Debug, Clone)]
pub struct HandlerBinding {
    /// The operation id the handler serves.
    pub id: String,
    /// The handler.
    pub handler: OperationHandler,
}

/// What one registered id runs: an engine combat built-in or a game's handler.
#[derive(Debug, Clone)]
pub(crate) enum Entry {
    /// A combat built-in (T182d): `HistoryWorld::apply_combat`, no handler.
    Combat(CombatVerb),
    /// A trusted handler (Reading 5).
    Handler(OperationHandler),
    /// `area.travel` (T184d): run by `Campaign::apply_operation` over two
    /// wrappers, with no handler and no staged world of its own.
    Travel,
}

impl Entry {
    /// The entry's target rule.
    fn target_rule(&self) -> TargetRule {
        match self {
            Self::Combat(verb) => verb.target_rule(),
            Self::Handler(handler) => handler.target,
            Self::Travel => TargetRule::Forbidden,
        }
    }
}

/// The host's one registry (A1.2): built once, never changed.
#[derive(Debug, Clone)]
pub struct OperationRegistry {
    store: ActionSignatureStore,
    entries: BTreeMap<String, Entry>,
    rules: Arc<RulesCatalog>,
}

impl OperationRegistry {
    /// Builds the registry from a bundle id, the game's signatures and its
    /// handlers, refusing a bad set with one typed error per fault.
    ///
    /// First failure, in order: more than `MAX_ACTION_SIGNATURES` operations
    /// (`TooManyOperations`); a signature id then a handler id, in input order,
    /// outside the id grammar (`BadOperationId`); in the same order, an id in
    /// an engine namespace (`EngineNamespace`); the lexically first id declared
    /// twice among signatures, then among handlers (`DuplicateId`); the
    /// lexically first handler id with no signature
    /// (`HandlerWithoutSignature`); the lexically first signature id with no
    /// handler (`SignatureWithoutHandler`); the signature store's own refusal
    /// (`Signature`). The engine's built-ins (the three combat operations,
    /// T182d) come first in the store and in the entries, count toward the
    /// limit, and their namespaces are refused to the game.
    pub fn new(
        bundle: Ulid,
        signatures: Vec<ActionSignature>,
        handlers: Vec<HandlerBinding>,
    ) -> Result<Self, RegistryError> {
        let builtins = builtin_table();
        if builtins.len() + signatures.len() > MAX_ACTION_SIGNATURES {
            return Err(RegistryError::TooManyOperations);
        }
        let ids: Vec<&str> = signatures
            .iter()
            .map(|signature| signature.action_id.as_str())
            .chain(handlers.iter().map(|binding| binding.id.as_str()))
            .collect();
        if let Some(id) = ids.iter().find(|id| !is_operation_id(id)) {
            return Err(RegistryError::BadOperationId {
                id: (*id).to_owned(),
            });
        }
        if let Some(id) = ids
            .iter()
            .find(|id| id_namespace(id).is_some_and(is_engine_namespace))
        {
            return Err(RegistryError::EngineNamespace {
                id: (*id).to_owned(),
            });
        }
        let signature_ids: Vec<&str> = signatures
            .iter()
            .map(|signature| signature.action_id.as_str())
            .collect();
        let handler_ids: Vec<&str> = handlers.iter().map(|binding| binding.id.as_str()).collect();
        for list in [&signature_ids, &handler_ids] {
            if let Some(id) = first_duplicate(list) {
                return Err(RegistryError::DuplicateId { id: id.to_owned() });
            }
        }
        let declared: BTreeSet<&str> = signature_ids.iter().copied().collect();
        let bound: BTreeSet<&str> = handler_ids.iter().copied().collect();
        if let Some(id) = bound.difference(&declared).next() {
            return Err(RegistryError::HandlerWithoutSignature {
                id: (*id).to_owned(),
            });
        }
        if let Some(id) = declared.difference(&bound).next() {
            return Err(RegistryError::SignatureWithoutHandler {
                id: (*id).to_owned(),
            });
        }
        let mut all_signatures = Vec::with_capacity(builtins.len() + signatures.len());
        let mut entries = BTreeMap::new();
        for (signature, entry) in builtins {
            entries.insert(signature.action_id.clone(), entry);
            all_signatures.push(signature);
        }
        all_signatures.extend(signatures);
        let store =
            ActionSignatureStore::new(bundle, all_signatures).map_err(RegistryError::Signature)?;
        entries.extend(
            handlers
                .into_iter()
                .map(|binding| (binding.id, Entry::Handler(binding.handler))),
        );
        Ok(Self {
            store,
            entries,
            rules: Arc::new(RulesCatalog::empty()),
        })
    }

    /// `new(Ulid::from_u128(0), vec![], vec![])`: the built-ins alone.
    pub fn builtins() -> Self {
        Self::new(Ulid::from_u128(0), Vec::new(), Vec::new())
            .expect("the built-ins alone are a valid registry")
    }

    /// Attaches the campaign's rules catalog; `identity()` and `ids()` do not
    /// change (Reading 2).
    pub fn with_rules(mut self, rules: RulesCatalog) -> Self {
        self.rules = Arc::new(rules);
        self
    }

    /// The rules catalog handlers read through their context (Reading 2).
    pub fn rules(&self) -> &RulesCatalog {
        &self.rules
    }

    /// The signature store's identity: the bundle id and the derived revision.
    pub fn identity(&self) -> &ActionBundleIdentity {
        self.store.identity()
    }

    /// Whether `id` is one only the server may enter: true exactly for the ids
    /// in [`SERVER_ONLY`], registered or not (T204r3 S-4).
    pub fn is_server_only(&self, id: &str) -> bool {
        SERVER_ONLY.contains(&id)
    }

    /// The declared signature of `id`, if registered.
    pub fn signature(&self, id: &str) -> Option<&ActionSignature> {
        self.store.get(id)
    }

    /// Every registered id, built-ins included, in lexical order.
    pub fn ids(&self) -> impl Iterator<Item = &str> + '_ {
        self.store.iter().map(|(id, _)| id)
    }

    /// Steps 1–2 of A1.3, read-only; the first failure wins.
    ///
    /// Order: the id grammar (`BadOperationId`); a registered handler
    /// (`UnknownOperation`); the call against the signature, written under this
    /// registry's own identity (`Arguments`); the call text within
    /// `MAX_OPERATION_CALL_BYTES` (`CallTooLarge`); the handler's target rule
    /// (`Target`). Nothing else is read.
    pub fn admit(&self, operation: &Operation) -> Result<(), OperationRefusal> {
        self.check(operation).map(|_| ())
    }

    /// Steps 1–2 as [`admit`](Self::admit) runs them; on success, the entry
    /// and the canonical call text `apply_operation` journals (T182c).
    pub(crate) fn check(
        &self,
        operation: &Operation,
    ) -> Result<(&Entry, String), OperationRefusal> {
        if !is_operation_id(&operation.id) {
            return Err(OperationRefusal::BadOperationId);
        }
        let Some(entry) = self.entries.get(&operation.id) else {
            return Err(OperationRefusal::UnknownOperation);
        };
        let bytes = self
            .store
            .write_call(self.store.identity(), &operation.call())
            .map_err(OperationRefusal::Arguments)?;
        if bytes.len() > MAX_OPERATION_CALL_BYTES {
            return Err(OperationRefusal::CallTooLarge);
        }
        match (entry.target_rule(), operation.target) {
            (TargetRule::Forbidden, Some(_)) | (TargetRule::Required, None) => {
                Err(OperationRefusal::Target)
            }
            _ => {
                let call = String::from_utf8(bytes)
                    .expect("canonical call text is UTF-8: it is serde_json output");
                Ok((entry, call))
            }
        }
    }
}

/// The lexically first id that appears more than once.
fn first_duplicate<'a>(ids: &[&'a str]) -> Option<&'a str> {
    let mut sorted = ids.to_vec();
    sorted.sort_unstable();
    sorted
        .windows(2)
        .find(|pair| pair[0] == pair[1])
        .map(|pair| pair[0])
}

/// Why [`OperationRegistry::new`] refused a set; one variant per fault (A1.2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegistryError {
    /// More than `MAX_ACTION_SIGNATURES` operations, built-ins included.
    TooManyOperations,
    /// An id outside the `<namespace>.<name>` grammar.
    BadOperationId {
        /// The offending id.
        id: String,
    },
    /// A game id in an engine namespace.
    EngineNamespace {
        /// The offending id.
        id: String,
    },
    /// An id declared twice among signatures or among handlers.
    DuplicateId {
        /// The duplicated id.
        id: String,
    },
    /// A handler whose id has no signature.
    HandlerWithoutSignature {
        /// The handler's id.
        id: String,
    },
    /// A signature whose id has no handler.
    SignatureWithoutHandler {
        /// The signature's id.
        id: String,
    },
    /// The signature store refused the declarations.
    Signature(SignatureError),
}

impl fmt::Display for RegistryError {
    /// Renders `<Variant> at operation_registry`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::TooManyOperations => "TooManyOperations",
            Self::BadOperationId { .. } => "BadOperationId",
            Self::EngineNamespace { .. } => "EngineNamespace",
            Self::DuplicateId { .. } => "DuplicateId",
            Self::HandlerWithoutSignature { .. } => "HandlerWithoutSignature",
            Self::SignatureWithoutHandler { .. } => "SignatureWithoutHandler",
            Self::Signature(_) => "Signature",
        };
        write!(f, "{name} at operation_registry")
    }
}

impl Error for RegistryError {
    /// The signature store's error, when this failure wraps one.
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Signature(error) => Some(error),
            _ => None,
        }
    }
}
