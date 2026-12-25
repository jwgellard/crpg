#![forbid(unsafe_code)]
#![warn(missing_docs)]
//! The game definition (ADR-0039 A3.1, A3.2): one pure, I/O-free compile of
//! a campaign's document set into an immutable definition that the hosts,
//! the CLI and tests share. This crate does no I/O: the walker is
//! `crpg-persist`'s, and callers pass it the classifier and limits below.

mod compile;
mod definition;
mod digest;
mod operations;
mod placed;
mod presentation;
mod relations;
mod seats;

pub use compile::{compile, CompileError, Compiled};
pub use crpg_data::{
    campaign_document_path, CampaignLimits, DataError, Diagnostic, DiagnosticCode, Digest,
    Severity, SourcePath, CAMPAIGN_LIMITS,
};
pub use crpg_script::CampaignPagesError;
pub use definition::{Entry, EntryEncounter, GameDefinition, GameIdentity, PageSet};
pub use digest::CONTENT_DIGEST_TAG;
pub use operations::{OperationEntry, OperationSource, OperationTable};
pub use placed::{PlacedCreature, SpecTables};
pub use presentation::Presentation;
pub use relations::{Relations, HOSTILE_BELOW};
pub use seats::{Seat, Seats, IMPLICIT_SLOT};

/// This build's engine version text: what hosts pass to `compile`.
pub const ENGINE_VERSION: &str = env!("CARGO_PKG_VERSION");
