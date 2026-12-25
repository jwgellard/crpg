#![forbid(unsafe_code)]
#![warn(missing_docs)]
//! Scripting: trusted action bindings and the event-page interpreter.
//!
//! Two slices exist today. The T029b synchronous slice ([`bindings`], D17)
//! pairs each T029a action declaration with a trusted Rust handler and
//! dispatches one validated call into bounded `CombatAction` proposals over
//! the legacy [`World`](crpg_sim::World). The T053b slice ([`pages`],
//! [`interpreter`]) runs authored event pages over
//! [`StagedState`](crpg_sim::StagedState): it
//! matches the events the host hands it, executes the page's
//! `check`/`action`/`wait` nodes inside D17's budgets, commits each slice
//! atomically against a staged state, and suspends at `wait` into T052's
//! world-owned continuations, resuming them when due. The T168c builder
//! ([`campaign`]) turns a loaded campaign into that interpreter. The Lua 5.4
//! sandbox and serialized script frames are still later tasks.

pub mod bindings;
pub mod campaign;
pub mod interpreter;
pub mod pages;

pub use bindings::{
    ActionBinding, ActionBindings, ActionHandler, BindingError, HandlerError, InvocationContext,
    MAX_BINDING_PROPOSALS,
};
pub use campaign::{campaign_interpreter, campaign_placement_facts, CampaignPagesError};
pub use interpreter::{
    AdvanceReport, BudgetLimit, DuplicatePlacement, Fault, Interpreter, Limits, PageProblem,
    PlacementFacts, ProblemCode, ScriptEvent, SliceCause, SliceOutcome, SliceReport, SubjectIndex,
    MAX_EXECUTION_UNITS, MAX_NODE_DISPATCHES, MAX_SLICES_PER_ADVANCE,
};
pub use pages::{
    CheckBinding, CheckHandler, EffectBinding, EffectHandler, PageContext, PageEffect,
    PageVocabulary, VocabularyError, MAX_PAGE_EFFECTS, PAGES_CALL_OPERATIONS,
};
