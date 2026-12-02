#![forbid(unsafe_code)]
#![warn(missing_docs)]
//! Headless editor document model: an open, always structurally valid
//! campaign, the closed `EditCommand` set, atomic apply with receipts,
//! bounded byte-exact undo and redo, `crpg-data` validation, a pure save
//! plan, and the `intent` operation layer above `EditCommand` with the
//! `crpg.plan/1` codec. Callers own all I/O and supply every new object id.

pub mod command;
pub mod document;
pub mod error;
pub mod intent;
pub mod plan;

mod history;

pub use command::{EditCommand, EditTarget};
pub use document::{
    CampaignDocument, ChangeKind, CommandReceipt, PathChange, SavePlan, MAX_BATCH_COMMANDS,
    MAX_DOCUMENT_BYTES, MAX_HISTORY_BYTES, MAX_POINTER_BYTES, MAX_UNDO_ENTRIES, MAX_VALUE_BYTES,
};
pub use error::{EditError, EditLimit};
pub use intent::{
    apply_ops, compile, diagnostic_hint, AddOp, Compiled, ConnectOp, CreateOp, DeleteOp, ImportOp,
    MoveOp, OnOp, Op, OpCode, OpError, OpReceipt, PageCall, PageStep, PageTrigger, PlaceOp, Ref,
    RemoveOp, RenameOp, SetOp, StartOp, TextOp, OP_NAMES,
};
pub use plan::{parse_plan, write_plan, PLAN_SCHEMA};
