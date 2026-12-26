//! Explicit v5 lane-0 wire vocabulary: the operation intent and its result
//! (T203a, ADR-0039 F0g part a).
//!
//! v1 to v4 ([`crate::protocol`], [`crate::protocol_v2`],
//! [`crate::protocol_v3`], [`crate::protocol_v4`]) and the `0x81`, `0x82`,
//! `0x91` and `0xA1` subprotocols are frozen: their bytes are untouched. v5 is
//! a new, explicitly selected lane-0 version (first byte 5); there is no
//! negotiation or downgrade.
//!
//! A v5 delta carries every v4 op by exactly its v4 bytes, wrapped in
//! [`DeltaOp::V4`] (tags 0..=22, decoded only by the v4 codec), plus
//! [`DeltaOp::OperationResult`] (tag 23). A v5 intent re-declares the four
//! v4 control bodies at their v4 tags (3..=6) and adds one
//! [`IntentBody::Operation`] (tag 7); tags 0..=2 are retired and never
//! reused. No rejection code is added: a frame-level refusal is still a
//! wrapped `Receipt` with a [`RejectionCode`], and a refusal of an
//! operation that reached the rules is a [`RefusalCode`] naming the A1.3
//! step.
//!
//! The codec checks shape, not meaning: the id grammar, the signature and
//! the target are the host's steps 1 and 2. Nothing here reads `World`,
//! mints replica ids or authorises anything.

use std::collections::BTreeMap;

use crate::codec::CodecError;

pub use crate::protocol::{NetId, SessionEpoch};
pub use crate::protocol_v3::{EncounterMode, ReceiptStatus, RejectionCode};
pub use crate::protocol_v4::Point;

/// Wire protocol version for explicitly selected v5 lane-0 frames.
pub const PROTOCOL_VERSION: u8 = 5;
/// [`IntentBody::Operation`] tag; 3..=6 are v3 and v4's `INTENT_TAG_*`.
pub const INTENT_TAG_OPERATION: u8 = 7;
/// [`DeltaOp::OperationResult`] tag; 0..=22 are [`DeltaOp::V4`].
pub const DELTA_TAG_OPERATION_RESULT: u8 = 23;

/// Most bytes of one encoded [`Call`] (id, target and arguments): the frozen
/// intent frame of 4,096 bytes less the 50-byte worst header.
pub const MAX_CALL_BYTES: usize = 4_046;
/// Most arguments of one [`Call`]; equals `MAX_WIRE_COLLECTION`.
pub const MAX_CALL_ARGS: usize = 256;
/// Deepest [`WireValue`] nesting, the argument root being depth 1; equals
/// `crpg_data::MAX_ACTION_VALUE_DEPTH`.
pub const MAX_VALUE_DEPTH: usize = 32;
/// Most [`WireValue`] nodes of one call or one value; equals
/// `crpg_data::MAX_ACTION_VALUE_NODES`.
pub const MAX_VALUE_NODES: usize = 4_096;
/// Most bytes of one text value or map key; equals
/// `crpg_data::MAX_ACTION_VALUE_STRING_BYTES`.
pub const MAX_VALUE_STRING_BYTES: usize = 4_096;
/// Most bytes of a [`ReasonId`]; equals `crpg_data::MAX_OPERATION_ID_BYTES`.
pub const MAX_REASON_BYTES: usize = 64;

/// One argument value of a [`Call`] (tags 0..=7 in this order).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WireValue {
    /// A boolean (tag 0).
    Bool(bool),
    /// A signed integer (tag 1, zigzag varint).
    Integer(i64),
    /// An unsigned integer (tag 2, varint).
    Unsigned(u64),
    /// A raw `Fx16_16` fixed-point value (tag 3, zigzag varint).
    Fixed(i32),
    /// Text of at most [`MAX_VALUE_STRING_BYTES`] bytes (tag 4).
    Text(String),
    /// An authored object identity (tag 5, canonical ULID text).
    ObjectRef(crpg_core::Ulid),
    /// An ordered list (tag 6).
    List(Vec<WireValue>),
    /// A map with strictly ascending keys (tag 7).
    Map(BTreeMap<String, WireValue>),
}

/// One operation call: an id, an optional target and named arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    /// The operation id; its grammar is the host's step 1, not the codec's.
    pub id: String,
    /// The optional single target replica entity.
    pub target: Option<NetId>,
    /// The named arguments, names strictly ascending.
    pub args: BTreeMap<String, WireValue>,
}

/// Closed v5 intent vocabulary: the four v4 controls plus one operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IntentBody {
    /// Ask the host to pause (tag 3).
    Pause,
    /// Ask the host to unpause (tag 4).
    Unpause,
    /// Ask the host to change the encounter mode (tag 5, then the mode byte).
    RequestMode {
        /// The requested mode.
        mode: EncounterMode,
    },
    /// Move the header's actor to `destination` in turn-based mode (tag 6).
    DeclareMove {
        /// Where the actor is to move.
        destination: Point,
    },
    /// One operation call (tag 7): a mode byte (0 apply, 1 preview), then the
    /// call.
    Operation {
        /// The call.
        call: Call,
        /// Whether this asks for a preview and not an application.
        preview: bool,
    },
}

/// One versioned, lane-tagged v5 client command frame.
///
/// The header is the v3 header. `actor` is nonzero.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntentFrame {
    /// Session generation this command belongs to.
    pub epoch: [u8; 16],
    /// Must equal [`LANE_COMBAT`](crate::protocol::LANE_COMBAT).
    pub lane: u8,
    /// Per-lane command identity, `SEQ_FIRST..=SEQ_LAST`.
    pub seq: u64,
    /// Last authoritative tick this client acknowledges; advisory only.
    pub observed_tick: u64,
    /// Acting replica entity.
    pub actor: NetId,
    /// The closed verb.
    pub body: IntentBody,
}

/// Why an operation was refused: the A1.3 step that refused it, as a wire
/// code. 1..=11; 0 and 12..=255 are not codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RefusalCode {
    /// The id breaks the grammar (step 1).
    BadOperationId = 1,
    /// No such operation (step 1).
    UnknownOperation = 2,
    /// The arguments do not match the signature (step 2).
    Arguments = 3,
    /// The canonical call is over the sim's bound (step 2).
    CallTooLarge = 4,
    /// The target is missing, unsuitable or not visible (step 2).
    Target = 5,
    /// The actor is not the seat's to command (step 3).
    Authority = 6,
    /// A precondition refused (step 4).
    Precondition = 7,
    /// The run refused (step 5).
    Run = 8,
    /// The run exhausted its budget (step 5).
    Budget = 9,
    /// The run changed what it may not (step 6).
    NotAllowedChange = 10,
    /// The commit refused (step 7).
    Commit = 11,
}

impl RefusalCode {
    /// Returns the wire value (`1..=11`).
    pub fn as_u8(self) -> u8 {
        self as u8
    }

    /// Maps a wire byte to its code, or [`None`] for 0 and 12..=255.
    pub fn from_u8(raw: u8) -> Option<Self> {
        match raw {
            1 => Some(Self::BadOperationId),
            2 => Some(Self::UnknownOperation),
            3 => Some(Self::Arguments),
            4 => Some(Self::CallTooLarge),
            5 => Some(Self::Target),
            6 => Some(Self::Authority),
            7 => Some(Self::Precondition),
            8 => Some(Self::Run),
            9 => Some(Self::Budget),
            10 => Some(Self::NotAllowedChange),
            11 => Some(Self::Commit),
            _ => None,
        }
    }

    /// Returns the A1.3 step this code names: 1, 1, 2, 2, 2, 3, 4, 5, 5, 6, 7.
    pub fn step(self) -> u8 {
        match self {
            Self::BadOperationId | Self::UnknownOperation => 1,
            Self::Arguments | Self::CallTooLarge | Self::Target => 2,
            Self::Authority => 3,
            Self::Precondition => 4,
            Self::Run | Self::Budget => 5,
            Self::NotAllowedChange => 6,
            Self::Commit => 7,
        }
    }

    /// Reports whether a result with this code may carry a [`ReasonId`]
    /// (codes 7 and 8 only).
    pub(crate) fn may_carry_reason(self) -> bool {
        matches!(self, Self::Precondition | Self::Run)
    }
}

/// A handler author's rule id in A1.1's grammar: two parts of 1 to 32 bytes
/// of `a-z`, `0-9` and `_`, each starting with a letter, joined by one dot.
/// At most [`MAX_REASON_BYTES`] bytes, so it can carry no world text.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ReasonId(String);

impl ReasonId {
    /// Checks `text`: over [`MAX_REASON_BYTES`] bytes is
    /// [`CodecError::LimitExceeded`], else a text outside the grammar is
    /// [`CodecError::Malformed`].
    pub fn new(text: &str) -> Result<Self, CodecError> {
        if text.len() > MAX_REASON_BYTES {
            return Err(CodecError::LimitExceeded);
        }
        if !is_reason_grammar(text) {
            return Err(CodecError::Malformed);
        }
        Ok(Self(text.to_owned()))
    }

    /// Returns the id text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Reports whether `text` is two dot-joined parts of 1..=32 bytes of
/// `a-z0-9_`, each starting with a letter.
fn is_reason_grammar(text: &str) -> bool {
    let mut parts = text.split('.');
    let (Some(first), Some(second), None) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    [first, second].iter().all(|part| {
        let bytes = part.as_bytes();
        (1..=32).contains(&bytes.len())
            && bytes[0].is_ascii_lowercase()
            && bytes
                .iter()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'_')
    })
}

/// The outcome of an applied operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OperationStatus {
    /// The operation was applied (status tag 0).
    Applied,
    /// The operation was refused (status tag 1).
    Refused {
        /// The step that refused it.
        code: RefusalCode,
        /// The handler's rule id; only on codes 7 and 8.
        reason: Option<ReasonId>,
    },
}

/// The one terminal answer to an apply-mode operation (delta tag 23).
///
/// Carries the request's `epoch` and `seq`; the codec checks shape only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OperationResult {
    /// The session epoch of the request.
    pub epoch: [u8; 16],
    /// The request's `seq`, `SEQ_FIRST..=SEQ_LAST`.
    pub seq: u64,
    /// The authoritative tick the answer was produced at.
    pub tick: u64,
    /// Applied, or refused at an A1.3 step.
    pub status: OperationStatus,
}

/// One versioned v5 lane-0 server delta frame.
///
/// `lane` must equal [`LANE_COMBAT`](crate::protocol::LANE_COMBAT).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeltaFrame {
    /// Must equal [`LANE_COMBAT`](crate::protocol::LANE_COMBAT).
    pub lane: u8,
    /// Authoritative tick this delta was produced at.
    pub server_tick: u64,
    /// Per-client delivery sequence, gapless per peer.
    pub event_seq: u64,
    /// Filtered replica operations for this frame, in order.
    pub ops: Vec<DeltaOp>,
}

/// Closed v5 delta vocabulary: every v4 op by its v4 bytes, plus the
/// operation result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeltaOp {
    /// A v4 op (tags 0..=22), with exactly its v4 bytes.
    V4(crate::protocol_v4::DeltaOp),
    /// The answer to one apply-mode operation (tag 23).
    OperationResult(OperationResult),
}

impl From<crate::protocol_v4::DeltaOp> for DeltaOp {
    fn from(op: crate::protocol_v4::DeltaOp) -> Self {
        Self::V4(op)
    }
}

/// Checks one bare value: text and map key bytes, depth and nodes (the root
/// counts as one node, as a declared fact's value does).
///
/// Errors are [`CodecError::LimitExceeded`] only; the same checks, in the
/// same order, run when a value is encoded.
pub fn check_value(value: &WireValue) -> Result<(), CodecError> {
    crate::codec_v5::value_len(value).map(|_| ())
}

/// Checks one call: id, argument count, argument names, each value, then the
/// encoded call against [`MAX_CALL_BYTES`]. Errors are
/// [`CodecError::LimitExceeded`] only.
pub fn check_call(call: &Call) -> Result<(), CodecError> {
    crate::codec_v5::call_len(call).map(|_| ())
}
