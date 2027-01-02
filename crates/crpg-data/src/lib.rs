#![forbid(unsafe_code)]
#![warn(missing_docs)]
//! Portable campaign documents, canonical bytes, package locks and authored IR.
//!
//! Callers own I/O. Structural acceptance is fail-fast; semantic diagnostics,
//! migration, runtime conversion and graph execution belong to later tasks.

pub mod action_signatures;
pub mod actions;
pub mod canonical;
pub mod combat;
pub mod condition;
pub mod creation;
pub mod damage;
pub mod document;
pub mod equipment;
pub mod error;
pub mod grant;
pub mod introspection;
pub mod ir;
pub mod loader;
pub mod migrations;
pub mod package;
pub mod pointer_edit;
pub mod progression;
pub mod reaction;
pub mod rest;
pub mod runnable;
pub mod schema;
pub mod types;
pub mod ui;
pub mod validation;

mod inventory;

pub use action_signatures::*;
pub use actions::*;
pub use canonical::*;
pub use combat::*;
pub use condition::*;
pub use creation::*;
pub use damage::*;
pub use document::*;
pub use equipment::*;
pub use error::*;
pub use grant::*;
pub use introspection::*;
pub use ir::*;
pub use loader::*;
pub use migrations::*;
pub use package::*;
pub use pointer_edit::*;
pub use progression::*;
pub use reaction::*;
pub use rest::*;
pub use runnable::*;
pub use schema::*;
pub use types::*;
pub use ui::*;
pub use validation::*;
