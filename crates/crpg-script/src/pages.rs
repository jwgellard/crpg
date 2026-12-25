//! Event-page effects, handlers and the trusted page vocabulary (T053b).
//!
//! An authored event page (ADR-0038) runs as a sequence of `check`, `action`
//! and `wait` nodes. This module declares the vocabulary of *effects* a page
//! action may propose, the read-only context a handler sees, and the
//! [`PageVocabulary`] that pairs the engine's built-ins (`quest.set`,
//! `quest.is`) with their trusted Rust handlers, plus any trusted extras the
//! host supplies.
//!
//! Only the interpreter applies effects: a handler proposes
//! [`PageEffect`]s against a read-only [`PageContext`], and the interpreter
//! validates and applies them against its staged world, exactly as T029b's
//! [`crate::bindings`] splits proposal from application.

use std::collections::BTreeMap;
use std::fmt;

use crpg_core::Ulid;
use crpg_data::{
    page_actions, page_checks, ActionCall, ActionSignature, ActionSignatureStore, DataValue,
    SignatureError, QUEST_IS, QUEST_SET,
};
use crpg_sim::{StagedState, World};

use crate::bindings::HandlerError;

/// Most effects one action handler call may return.
pub const MAX_PAGE_EFFECTS: usize = 32;

/// Whether a page action may call an operation (ADR-0039 A3.8). `false`
/// until F0i; `crpg-game`'s compile reads it (F0j-2).
pub const PAGES_CALL_OPERATIONS: bool = false;

/// A world change a handler proposes; only the interpreter applies it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageEffect {
    /// Move `quest` to `state` (R4(b)); the interpreter judges the move.
    SetQuestState {
        /// The quest to move.
        quest: Ulid,
        /// The state it enters.
        state: Ulid,
    },
}

/// Read-only view of the running slice's staged state. Private fields;
/// only the interpreter constructs it.
#[derive(Debug, Clone, Copy)]
pub struct PageContext<'a> {
    staged: &'a StagedState,
}

impl<'a> PageContext<'a> {
    /// The staged area world as it stood before this invocation, read-only.
    pub fn world(&self) -> &'a World {
        self.staged.world()
    }

    /// `quest`'s staged state as it stood before this invocation, if set.
    pub fn quest_state(&self, quest: Ulid) -> Option<Ulid> {
        self.staged.quest_state(quest)
    }

    /// Constructs a context around `staged`. Crate-visible only: the
    /// interpreter is the only constructor, so no handler or caller can forge
    /// a context around a state it should not see.
    pub(crate) fn new(staged: &'a StagedState) -> Self {
        Self { staged }
    }
}

/// A trusted implementation of one page action: it proposes effects from its
/// validated call and read-only context alone.
pub type EffectHandler =
    for<'a> fn(&PageContext<'a>, &ActionCall) -> Result<Vec<PageEffect>, HandlerError>;

/// A trusted implementation of one page check: it answers a boolean from its
/// validated call and read-only context alone.
pub type CheckHandler = for<'a> fn(&PageContext<'a>, &ActionCall) -> Result<bool, HandlerError>;

/// One trusted startup pairing of an action declaration with its handler.
pub struct EffectBinding {
    /// The declaration this handler implements.
    pub signature: ActionSignature,
    /// The trusted implementation.
    pub handler: EffectHandler,
}

impl fmt::Debug for EffectBinding {
    /// Shows the signature only; function addresses are not semantic.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EffectBinding")
            .field("signature", &self.signature)
            .finish_non_exhaustive()
    }
}

/// One trusted startup pairing of a check declaration with its handler.
pub struct CheckBinding {
    /// The declaration this handler implements.
    pub signature: ActionSignature,
    /// The trusted implementation.
    pub handler: CheckHandler,
}

impl fmt::Debug for CheckBinding {
    /// Shows the signature only; function addresses are not semantic.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CheckBinding")
            .field("signature", &self.signature)
            .finish_non_exhaustive()
    }
}

/// Engine built-ins plus trusted extras; immutable.
///
/// Constructed only by [`PageVocabulary::builtin`] or
/// [`PageVocabulary::new`]; there is no mutator, no late registration and no
/// deserialization.
pub struct PageVocabulary {
    actions: ActionSignatureStore,
    checks: ActionSignatureStore,
    effect_handlers: BTreeMap<String, EffectHandler>,
    check_handlers: BTreeMap<String, CheckHandler>,
}

impl fmt::Debug for PageVocabulary {
    /// Shows the declared ids only; never function addresses.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PageVocabulary")
            .field(
                "actions",
                &self.actions.iter().map(|(id, _)| id).collect::<Vec<_>>(),
            )
            .field(
                "checks",
                &self.checks.iter().map(|(id, _)| id).collect::<Vec<_>>(),
            )
            .finish_non_exhaustive()
    }
}

/// Why the vocabulary could not be built.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VocabularyError {
    /// The action store rejected its declarations.
    Actions(SignatureError),
    /// The check store rejected its declarations.
    Checks(SignatureError),
}

impl fmt::Display for VocabularyError {
    /// Delegates to the wrapped [`SignatureError`].
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Actions(error) => fmt::Display::fmt(error, f),
            Self::Checks(error) => fmt::Display::fmt(error, f),
        }
    }
}

impl std::error::Error for VocabularyError {
    /// The wrapped [`SignatureError`].
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Actions(error) | Self::Checks(error) => Some(error),
        }
    }
}

/// Reads the `ObjectRef` named `name`, or refuses.
fn object_ref(call: &ActionCall, name: &str) -> Result<Ulid, HandlerError> {
    match call.args.get(name) {
        Some(DataValue::ObjectRef(id)) => Ok(*id),
        _ => Err(HandlerError::Refused),
    }
}

/// The built-in `quest.set` action: move `quest` to `state`.
fn set_quest(
    _context: &PageContext<'_>,
    call: &ActionCall,
) -> Result<Vec<PageEffect>, HandlerError> {
    Ok(vec![PageEffect::SetQuestState {
        quest: object_ref(call, "quest")?,
        state: object_ref(call, "state")?,
    }])
}

/// The built-in `quest.is` check: is `quest` currently in `state`?
fn is_quest(context: &PageContext<'_>, call: &ActionCall) -> Result<bool, HandlerError> {
    let quest = object_ref(call, "quest")?;
    let state = object_ref(call, "state")?;
    Ok(context.quest_state(quest) == Some(state))
}

impl PageVocabulary {
    /// The engine's built-in vocabulary: `quest.set` and `quest.is` only.
    pub fn builtin() -> Self {
        Self::new(Vec::new(), Vec::new()).expect("the built-in vocabulary is valid")
    }

    /// Validates and freezes one vocabulary: the built-ins followed by the
    /// supplied trusted extras.
    ///
    /// The action store is built from [`page_actions`] followed by the extra
    /// action signatures, the check store from [`page_checks`] followed by the
    /// extra check signatures; a failure is [`VocabularyError::Actions`]
    /// (checked first) or [`VocabularyError::Checks`], with the error
    /// unchanged. Re-declaring `quest.set` or `quest.is` is therefore
    /// `duplicate_action` at `/actions/<id>`.
    pub fn new(
        actions: Vec<EffectBinding>,
        checks: Vec<CheckBinding>,
    ) -> Result<Self, VocabularyError> {
        let mut action_signatures = page_actions();
        action_signatures.extend(actions.iter().map(|binding| binding.signature.clone()));
        let action_store = ActionSignatureStore::new(Ulid::NIL, action_signatures)
            .map_err(VocabularyError::Actions)?;

        let mut check_signatures = page_checks();
        check_signatures.extend(checks.iter().map(|binding| binding.signature.clone()));
        let check_store = ActionSignatureStore::new(Ulid::NIL, check_signatures)
            .map_err(VocabularyError::Checks)?;

        let mut effect_handlers = BTreeMap::new();
        effect_handlers.insert(QUEST_SET.to_owned(), set_quest as EffectHandler);
        for binding in actions {
            effect_handlers.insert(binding.signature.action_id, binding.handler);
        }
        let mut check_handlers = BTreeMap::new();
        check_handlers.insert(QUEST_IS.to_owned(), is_quest as CheckHandler);
        for binding in checks {
            check_handlers.insert(binding.signature.action_id, binding.handler);
        }

        Ok(Self {
            actions: action_store,
            checks: check_store,
            effect_handlers,
            check_handlers,
        })
    }

    /// The immutable action declarations.
    pub fn actions(&self) -> &ActionSignatureStore {
        &self.actions
    }

    /// The immutable check declarations.
    pub fn checks(&self) -> &ActionSignatureStore {
        &self.checks
    }

    /// The handler for a declared action id.
    pub(crate) fn effect_handler(&self, action_id: &str) -> EffectHandler {
        *self
            .effect_handlers
            .get(action_id)
            .expect("startup binds every declared action")
    }

    /// The handler for a declared check id.
    pub(crate) fn check_handler(&self, action_id: &str) -> CheckHandler {
        *self
            .check_handlers
            .get(action_id)
            .expect("startup binds every declared check")
    }
}
