//! The history event, envelope and error vocabulary (S2: moved out of `history.rs`, text unchanged).

use std::fmt;

use serde::Serialize;

use crpg_core::{EntityId, Fx16_16, Tick, Ulid};

use crate::combat::{CombatError, EncounterMode};
use crate::continuation::ContinuationError;
use crate::movement::MoveError;

/// One authoritative history fact, in the wrapper's own terms.
///
/// A separate sim-owned, core-closed vocabulary (T020, ADR-0017): structural
/// and death facts mirror the drained legacy queue one-for-one while the
/// richer variants carry only symbolic outcome strings, reported damage,
/// widened rounds, modes and entity references — never rolls, margins, DCs,
/// or interned handles. The last five variants are version 2 (T138b and
/// T139c, ADR-0029 N5); records never make a wrapper version 2 (T139 D12).
/// `Moved` is version 3 and `Operation` is version 4. Serializes with adjacent `type`/`value` tags in snake
/// case; deserialization requires `type` before `value` and rejects the
/// reverse order before decoding the value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum HistoryEvent {
    /// The wrapper spawned this entity.
    Spawned {
        /// The minted entity.
        entity: EntityId,
    },
    /// The wrapper despawned this entity.
    Despawned {
        /// The removed entity.
        entity: EntityId,
    },
    /// Combat killed this entity, translated from the drained legacy queue.
    Died {
        /// The combatant whose health reached zero.
        entity: EntityId,
    },
    /// One accepted ability use resolved, including legal failure.
    ActionResolved {
        /// The acting combatant.
        actor: EntityId,
        /// The targeted combatant.
        target: EntityId,
        /// The ability that was used.
        ability: Ulid,
        /// The symbolic outcome: `critical_success`, `success`, `failure`,
        /// `critical_failure`, or `custom:<n>` with decimal `n` and no
        /// leading zeros.
        outcome: String,
        /// The reported flat damage applied (zero on failure or unmapped
        /// outcomes; possibly overkill, never an inferred health delta).
        damage: u32,
    },
    /// One logical turn actually started, as observed by the controller
    /// branch that refreshed it.
    TurnStarted {
        /// The incoming turn head.
        actor: EntityId,
        /// The combat round widened from the persisted `u32` counter.
        round: u64,
    },
    /// The first transition to terminal, never an explicit release.
    EncounterEnded {
        /// The naturally completed encounter.
        encounter: Ulid,
        /// The closing combat round widened from the persisted counter.
        round: u64,
    },
    /// A round started in RT (ADR-0029 T6, D10).
    RoundStarted {
        /// The new round, widened from the persisted `u32`.
        round: u64,
    },
    /// A pending mode applied at a round boundary (ADR-0029 T10).
    ModeChanged {
        /// The mode now in force.
        mode: EncounterMode,
        /// The round the switch started, widened.
        round: u64,
    },
    /// A due order failed validation and was cleared (ADR-0029 T7, D11). An
    /// `OutOfRange` failure is not journaled: that order stays due (ADR-0036
    /// X3).
    OrderEnded {
        /// The combatant whose order ended.
        actor: EntityId,
    },
    /// A record-holding creature joined a live encounter (T139).
    Joined {
        /// The entrant.
        entity: EntityId,
    },
    /// A combatant left a live encounter without despawning (T139).
    Left {
        /// The leaver.
        entity: EntityId,
    },
    /// A turn-based move (ADR-0036 W4); version 3.
    Moved {
        /// The creature that moved.
        entity: EntityId,
        /// The route walked, start first; 2 to 64 points.
        points: Vec<[Fx16_16; 3]>,
    },
    /// One non-combat operation (ADR-0039 A1.6); version 4. A replay re-runs
    /// the handler from these fields; no handler output is kept.
    Operation {
        /// The operation id, `<namespace>.<name>`, at most 64 bytes (A1.1).
        id: String,
        /// The operation's actor.
        actor: EntityId,
        /// The operation's target, if any.
        target: Option<EntityId>,
        /// The canonical call text `write_call` produced for this operation,
        /// at most `MAX_OPERATION_CALL_BYTES` bytes.
        call: String,
    },
}

impl HistoryEvent {
    /// Whether this is one of the five version 2 variants (T138b, T139c).
    pub(super) fn is_v2(&self) -> bool {
        matches!(
            self,
            Self::RoundStarted { .. }
                | Self::ModeChanged { .. }
                | Self::OrderEnded { .. }
                | Self::Joined { .. }
                | Self::Left { .. }
        )
    }

    /// Whether this is the version 3 variant (T036c, ADR-0036 W4).
    pub(super) fn is_v3(&self) -> bool {
        matches!(self, Self::Moved { .. })
    }

    /// Whether this is the version 4 variant (ADR-0039 A1.6).
    pub(super) fn is_v4(&self) -> bool {
        matches!(self, Self::Operation { .. })
    }
}

/// One journaled event: its payload plus the coordinates that order it.
///
/// Field order is the canonical serialization order: tick, then sequence,
/// then payload. Deserialization is manual so duplicate keys fail instead
/// of silently keeping the last value; field order stays free on input.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HistoryEnvelope {
    /// The authoritative tick the operation ran under.
    pub tick: Tick,
    /// The journal sequence, assigned on commit from `1` upward.
    pub seq: u64,
    /// The event itself.
    pub payload: HistoryEvent,
}

/// Every history failure.
///
/// Gameplay errors arrive first as [`HistoryError::Combat`], which delegates
/// `Display` and `source`; every other display is `<VariantName> at
/// history`, without payloads or source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HistoryError {
    /// The staged gameplay operation failed; nothing was committed.
    Combat(CombatError),
    /// A read page asked for zero or more than 256 envelopes.
    InvalidPageLimit {
        /// The rejected page size.
        limit: usize,
    },
    /// A read named a sequence at or below the acknowledgement watermark.
    StaleCursor {
        /// The requested sequence.
        requested: u64,
        /// The acknowledgement watermark.
        acknowledged: u64,
    },
    /// A read or acknowledgement named a sequence past the last issued one.
    FutureCursor {
        /// The requested sequence.
        requested: u64,
        /// The last issued sequence.
        last: u64,
    },
    /// An emitting operation found no issuable sequence left; zero-event
    /// operations still succeed at exhaustion.
    SequenceExhausted,
    /// An emitting operation would retain more than 4096 envelopes.
    EventLimit,
    /// An emitting operation would retain more than one MiB of canonical
    /// envelope bytes.
    ByteLimit,
    /// A history string payload exceeds its bound: 256 bytes for an outcome,
    /// 64 for an operation id, `MAX_OPERATION_CALL_BYTES` for an operation
    /// call.
    StringLimit,
    /// The staged movement operation failed; nothing was committed (T036).
    Move(MoveError),
    /// A script-state operation was refused; nothing was committed (T052).
    Script(ContinuationError),
    /// A script batch changed more than script state; nothing was
    /// committed (T168).
    NotScriptChange,
}

impl fmt::Display for HistoryError {
    /// Renders the combat delegate or `<VariantName> at history`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Combat(error) => write!(f, "{error}"),
            Self::Move(error) => write!(f, "{error}"),
            Self::Script(error) => write!(f, "{error}"),
            Self::InvalidPageLimit { .. } => write!(f, "InvalidPageLimit at history"),
            Self::StaleCursor { .. } => write!(f, "StaleCursor at history"),
            Self::FutureCursor { .. } => write!(f, "FutureCursor at history"),
            Self::SequenceExhausted => write!(f, "SequenceExhausted at history"),
            Self::EventLimit => write!(f, "EventLimit at history"),
            Self::ByteLimit => write!(f, "ByteLimit at history"),
            Self::StringLimit => write!(f, "StringLimit at history"),
            Self::NotScriptChange => write!(f, "NotScriptChange at history"),
        }
    }
}

impl std::error::Error for HistoryError {
    /// The staged combat error, when this failure wraps one.
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Combat(error) => Some(error),
            Self::Move(error) => Some(error),
            Self::Script(error) => Some(error),
            _ => None,
        }
    }
}
