//! Authority, admission, delivery, and lifecycle (T022 §1–§6; ADR-0022).
//!
//! One serial [`Host`] privately owns one `HistoryWorld`. Lane-0 intent bytes
//! enter through [`Host::ingest`] (byte-level admission only: open, time,
//! binding, rate, frame cap, queue room) and are executed FIFO by
//! [`Host::pump`], which runs the §3 pipeline per staged command:
//! decode → session epoch → per-peer seq/cache → freshness → mapping /
//! ownership / disclosure → *reservation* → execution through the public
//! `HistoryWorld::perform_action` → commit. Every outcome is determined
//! before any ledger mutates, worst-case room for that outcome class is
//! checked without mutating, and only then is the outcome committed;
//! reservation failure leaves the command staged (retryable head-of-line
//! `QueueFull`).
//!
//! Each accepted command runs execute → capture → project → cache →
//! acknowledge to completion before the next one starts, so the returned
//! `ActionOutcome` and every peer's permitted post-state are captured before
//! any later mutation (see [`crate::capture`]). Receipts go to the
//! originator only; permitted events (V2) and state ops fan out to every
//! bound peer, each with its own replica ids and delivery sequence.
//!
//! Every method here is a trusted authority/adapter API. The client-facing
//! capability is a copyable [`PeerHandle`] plus the adapter's byte channel;
//! no client ever receives `&Host`, `&mut HistoryWorld`, or capture access.
//! Authentication of bindings happens above this layer (T023/T023b); this
//! host takes already-authenticated facts.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

use crpg_core::{EntityId, Fx16_16, Ulid};
use crpg_net::codec_resume;
use crpg_net::codec_transfer;
use crpg_net::facts_v3::{EncounterGrants, HostGrants};
use crpg_net::movement_v4;
use crpg_net::movement_v4::{MoveBody, MoveDown, MoveOutcome as MoveVerdict, MoveReceipt};
use crpg_net::protocol::{
    self, IntentBody, IntentFrame, NetId, ReceiptStatus, RejectionCode, LANE_COMBAT,
    MAX_INTENT_FRAME_BYTES, MAX_VISIBLE_ENTITIES, POLICY_PROOF_PEERS, SEQ_LAST,
};
use crpg_net::protocol_resume::{
    ConnectionFence, LaneProgress, ResumeAccepted, ResumeDown, ResumeProof, ResumeRejected,
    ResumeRejection, ResumeRequest, ResumeResult, ResumeTicket,
};
use crpg_net::protocol_transfer::{CancelReason, TransferDown, TransferId};
use crpg_net::protocol_v3::{
    AutoPauseToggles, AutoPauseTrigger, PauseReason, ReceiptStatus as ReceiptV3,
    RejectionCode as CodeV3,
};
use crpg_net::protocol_v4::IntentBody as IntentBodyV4;
use crpg_net::resume::{ResumeDecision, SessionFence};
use crpg_net::sim::{QueueCaps, RateCaps, TokenBucket};
use crpg_sim::{
    history_hash, validate_action, validate_move, CombatAction, CombatError, EncounterMode,
    HistoryEnvelope, HistoryError, HistoryEvent, HistoryWorld, MoveError, MoveOutcome, MoveRoute,
    NavRevision, RouteTag, MAX_HISTORY_EVENTS, MAX_HISTORY_PAGE,
};

use crate::capture::{
    host_record_len, CaptureEntry, HostOp, HostRecord, MAX_CAPTURE_BYTES, MAX_CAPTURE_RECORDS,
    MAX_HOST_RECORD_BYTES, MAX_HOST_RECORD_EVENTS,
};
use crate::checkpoint::CheckpointError;
use crate::host_v3::{PagePlan, V3Session, V3Stage};
use crate::host_v4::{MoveCacheEntry, MoveSlot, MAX_MOVE_RECEIPT_BYTES};
use crate::nav::{area_mesh, plan_route, HostNav, RouteRefusal};

mod ai;
pub use ai::{AiBudget, AiReport, AiStep, MVP_AI_BUDGET};
mod accept;
mod admission;
mod approach;
mod bindings;
mod delivery;
mod frames;
mod grants;
mod pages;
mod peer_view;
mod read;
mod receipts;
mod records;
mod replication;
mod resolve;
mod transfer;

use self::frames::{
    commit_v3_stage, move_codec_code, project_session_samples, push_frames, queue_samples,
};
pub(crate) use self::grants::{
    is_narrowing, normalize_control, normalize_fact_grants, normalize_grants,
};
use self::peer_view::PeerView;
use self::receipts::try_consume_failure;
use self::records::build_host_record;
use self::resolve::{lane_of, lane_of_mut, reset_lane1, resolve_move_actor};

// ---------------------------------------------------------------------------
// Constants (§2).
// ---------------------------------------------------------------------------

/// Per-peer live entity map bound (references
/// [`MAX_VISIBLE_ENTITIES`](crpg_net::protocol::MAX_VISIBLE_ENTITIES)).
pub const MAX_MAPPED_PER_PEER: usize = MAX_VISIBLE_ENTITIES;
/// [`ControlGrant`] bound (references the same constant).
pub const MAX_CONTROLLED_PER_PEER: usize = MAX_VISIBLE_ENTITIES;
/// Bound for each [`DisclosureGrants`] vector (1024).
pub const MAX_GRANT_IDENTITIES: usize = MAX_VISIBLE_ENTITIES;
/// Bound peers per host (aliases
/// [`POLICY_PROOF_PEERS`](crpg_net::protocol::POLICY_PROOF_PEERS), 8).
pub const MAX_PEERS: usize = POLICY_PROOF_PEERS;

/// The tag of every route a trusted host operation sets (Reading 7).
///
/// Lane-0 and lane-1 intent sequences start at 1, so a peer's `RouteTag(seq)`
/// never collides with it. It is hashed with the route, so it must be
/// deterministic; a host counter would not survive a checkpoint.
pub const HOST_ROUTE_TAG: RouteTag = RouteTag(0);

/// Ticks between full position refreshes in samples (ADR-0036 H4, Reading
/// 20; T037c). One second at 20 Hz (spec §2.5). Policy, never wire.
pub const POLICY_SAMPLE_REFRESH_TICKS: u64 = 20;

/// D12: how long a disconnected session is held, in injected milliseconds
/// (`tasks/POST-T018-DECISIONS.md:294`). Policy, never wire.
pub const POLICY_RECONNECT_GRACE_MS: u64 = 30_000;

/// Segments packed into each snapshot-transfer chunk (S§7). Every valid v1
/// body fits in one chunk, so a transfer is one `Begin` plus one `Chunk`.
const SNAPSHOT_SEGMENTS_PER_CHUNK: u8 = 8;

// ---------------------------------------------------------------------------
// Public value types (§1).
// ---------------------------------------------------------------------------

/// The explicitly selected wire version; there is no negotiation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProtocolSelection {
    /// Frozen v1: receipts plus permitted legacy state ops.
    V1,
    /// v2: receipts plus permitted legacy/event ops plus state ops.
    V2,
}

impl ProtocolSelection {
    /// The wire version byte: `1` or `2`.
    pub fn as_u8(self) -> u8 {
        match self {
            Self::V1 => 1,
            Self::V2 => 2,
        }
    }

    /// The selection for a wire version byte, or `None`.
    pub(crate) fn from_u8(raw: u8) -> Option<Self> {
        match raw {
            1 => Some(Self::V1),
            2 => Some(Self::V2),
            _ => None,
        }
    }
}

/// Trusted host construction facts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostConfig {
    /// The wire version every binding of this host speaks.
    pub protocol: ProtocolSelection,
    /// Strictly increasing per host of one authority (including restores);
    /// the high half of every session epoch.
    pub incarnation: u64,
}

/// Opaque, copyable, never-reused peer binding handle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PeerHandle(u64);

impl PeerHandle {
    /// The raw handle value (from 1 within one host lifetime).
    pub fn get(self) -> u64 {
        self.0
    }
}

/// Which entities a peer may act as. Stored sorted ascending and deduped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControlGrant {
    /// At most [`MAX_CONTROLLED_PER_PEER`] entries (checked before dedup).
    pub actors: Vec<EntityId>,
}

/// Per-entity, per-field disclosure for one peer. Unknown fields are denied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntityDisclosure {
    /// The whole entity id (generation included).
    pub entity: EntityId,
    /// The entity is visible and receives a replica id.
    pub present: bool,
    /// Health state may be delivered.
    pub health: bool,
    /// Spawn notices may be delivered.
    pub spawn: bool,
    /// Despawn notices may be delivered.
    pub despawn: bool,
    /// Death notices may be delivered.
    pub died: bool,
    /// The entity may appear as an action's actor (and be named as one).
    pub action_actor: bool,
    /// The entity may appear as an action's target (and be named as one).
    pub action_target: bool,
    /// Action outcomes involving this entity may be disclosed.
    pub action_outcome: bool,
    /// Action damage involving this entity may be disclosed.
    pub action_damage: bool,
    /// Turn starts of this entity may be disclosed.
    pub turn_start: bool,
}

/// Everything one peer may learn. `Default` is empty: everything denied.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DisclosureGrants {
    /// At most [`MAX_GRANT_IDENTITIES`] unique whole entity ids.
    pub entities: Vec<EntityDisclosure>,
    /// At most [`MAX_GRANT_IDENTITIES`] unique disclosable ability ids.
    pub abilities: Vec<Ulid>,
    /// At most [`MAX_GRANT_IDENTITIES`] unique disclosable encounter ids.
    pub encounters: Vec<Ulid>,
    /// Turn-start rounds may be disclosed.
    pub turn_round: bool,
    /// Natural encounter ends may be disclosed.
    pub encounter_end: bool,
    /// The `Turn` state op may be delivered.
    pub turn_state: bool,
}

/// `World::area()` for an unbound world in every v3 `EntityKey` (T141
/// Reading 8).
pub const HOST_UNBOUND_AREA: Ulid = Ulid::from_u128(0);

/// The host-fact grants a v3 session gets unless the operator says otherwise:
/// all three (D52, T140 Question 3).
pub const DEFAULT_HOST_GRANTS: HostGrants = HostGrants {
    pause_reason: true,
    auto_pause: true,
    turn_timer: true,
};

/// While a v3 session's transfer is in flight it gets at most one delta page
/// per this many ticks (T141e, H-8, D54). Policy, never wire.
pub const POLICY_V3_THROTTLE_TICKS: u64 = 10;
/// Delta frames one v3 session may receive while its transfer is in flight:
/// the receiver's held-delta budget (`TransferLimitsV3::v3()`, T140e).
pub const POLICY_V3_IN_FLIGHT_FRAMES: usize = protocol::POLICY_EGRESS_FRAMES_PER_PEER;
/// Delta bytes one v3 session may receive while its transfer is in flight:
/// the receiver's held-delta budget (`TransferLimitsV3::v3()`, T140e).
pub const POLICY_V3_IN_FLIGHT_BYTES: usize = protocol::POLICY_EGRESS_BYTES_PER_PEER;

/// One entity's v3 fact grants. There is no `order` flag: the standing order
/// follows control (T141 Reading 9, N2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntityFactGrant {
    /// The whole entity id (generation included).
    pub entity: EntityId,
    /// The entity's pools may be disclosed.
    pub pools: bool,
    /// The entity's attached effects may be disclosed.
    pub effects: bool,
    /// The entity's stat values may be disclosed.
    pub stats: bool,
    /// The entity's record tags may be disclosed.
    pub tags: bool,
}

/// A v3 session's fact grants. `Default` denies everything.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FactGrants {
    /// At most [`MAX_GRANT_IDENTITIES`] entries, unique `entity`.
    pub entities: Vec<EntityFactGrant>,
    /// What the viewer may see of the encounter.
    pub encounter: EncounterGrants,
    /// What the viewer may see of the host's pause and timer.
    pub host: HostGrants,
}

/// What a delivery entry carries, so an adapter picks the channel without
/// reading bytes (T024 S§4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeliveryKind {
    /// A lane-0 delta frame (the host's `ProtocolSelection`, or v3 in a
    /// session bound with `bind_v3_peer`).
    Delta,
    /// A snapshot-transfer frame (`crpg_net::codec_transfer`, first byte 0x81,
    /// or `0x82` in a v3 session).
    Transfer,
}

/// One unacknowledged delivery entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeliveryEntry {
    /// Position in this session's delivery order, from 1, never reused
    /// within the session (S§6).
    pub ordinal: u64,
    /// Delta or transfer frame.
    pub kind: DeliveryKind,
    /// The encoded frame.
    pub bytes: Vec<u8>,
}

/// One action `peer` may request now, in that peer's replica ids.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LegalIntent {
    /// The acting entity, in `peer`'s replica ids.
    pub actor: NetId,
    /// The wire verb and its ids, ready for `IntentFrame.body`.
    pub body: IntentBody,
}

/// One player approach as [`Host::approach`] reports it (T166b B-6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ApproachIntent {
    /// The ability the approach ends in.
    pub ability: Ulid,
    /// The combatant it walks to.
    pub target: EntityId,
}

/// The delivery effect of [`Host::set_grants`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GrantUpdate {
    /// Purely widening (or identical): delivery continuity preserved.
    Unchanged,
    /// Narrowing: the unacknowledged log was discarded and delivery restarted
    /// at 1 with a fresh filtered state; the adapter must fence bytes it
    /// already took.
    RebindRequired,
    /// Narrowing of a snapshot session: unacknowledged entries were
    /// discarded and a snapshot transfer staged; delivery continuity kept.
    SnapshotStaged,
}

/// The outcome of [`Host::ingest_transfer`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransferDisposition {
    /// `Published` for the in-flight transfer: it is retired.
    Published,
    /// `Resync`: a fresh snapshot transfer was staged.
    Resynced,
    /// `Published` for an issued transfer that is no longer in flight.
    Stale,
    /// Refused; nothing changed (rate tokens aside, S§9.2).
    Refused(TransferRefusal),
}

/// Why [`Host::ingest_transfer`] refused a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransferRefusal {
    /// The handle is not bound.
    Unbound,
    /// The session was bound with `bind_peer` (no transfer channel).
    NotSnapshotPeer,
    /// The session's intent rate budget is spent.
    RateLimited,
    /// `crpg_net::codec_transfer::decode_up` failed.
    Malformed,
    /// The frame's epoch is not the session's.
    WrongEpoch,
    /// The frame names a transfer id this session never issued.
    UnknownTransfer,
}

/// What one navigation binding did (H1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NavBinding {
    /// BLAKE3 of the mesh's canonical bytes (R2).
    pub revision: NavRevision,
    /// Routes the binding cleared, ascending `EntityId`; empty when the
    /// revision was already bound.
    pub cleared: Vec<(EntityId, RouteTag)>,
    /// Movers placed at `nearest_on_mesh`, ascending `EntityId`.
    pub placed: Vec<EntityId>,
}

/// A snapshot session's transfer ledger.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransferState {
    /// The id the next staged transfer will take (1 at bind).
    pub next_transfer: u64,
    /// The issued transfer not yet answered by `Published` or cancelled.
    pub in_flight: Option<u64>,
}

/// What `Host::resume_peer` decided. Never carries a proof.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResumeAnswer {
    /// `peer` is live again; `accepted` is the `0x31` result to send.
    Accepted {
        /// The resumed handle.
        peer: PeerHandle,
        /// The `0x31` result to send.
        accepted: ResumeAccepted,
    },
    /// Refused; nothing changed but the recorded time and the sweep (G-6).
    Rejected(ResumeRejected),
}

impl ResumeAnswer {
    /// `ResumeResult::Accepted(accepted)` or `ResumeResult::Rejected(r)`.
    pub fn result(&self) -> ResumeResult {
        match self {
            Self::Accepted { accepted, .. } => ResumeResult::Accepted(accepted.clone()),
            Self::Rejected(rejected) => ResumeResult::Rejected(*rejected),
        }
    }
}

/// The byte-level outcome of [`Host::ingest`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IngestDisposition {
    /// Staged for the next [`Host::pump`].
    Staged,
    /// Ingress-level refusal: nothing staged, no sequence consumed, empty
    /// reply.
    Refused {
        /// The fail-closed wire status.
        status: ReceiptStatus,
    },
}

/// One [`Host::pump`] or [`Host::shutdown`] per-command result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdmissionResult {
    /// The submitting binding.
    pub peer: PeerHandle,
    /// The decoded command sequence, when decoding got that far.
    pub seq: Option<u64>,
    /// The terminal or retryable status.
    pub status: ReceiptStatus,
    /// Answered from the retry cache without re-execution.
    pub cached: bool,
    /// The command stayed staged (head-of-line `QueueFull`).
    pub retained_in_ingress: bool,
}

/// What one [`Host::pump`] did.
///
/// `admitted == applied + rejected` (commands removed from the staged
/// queue); `backpressured` is 0 or 1 (head-of-line stop; the command stays
/// staged); `dropped_replies` counts failure-budget drops (terminal outcome
/// retained, empty reply).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PumpSummary {
    /// Commands removed from the staged queue.
    pub admitted: usize,
    /// Removed commands whose status is `Applied` (cached retries included).
    pub applied: usize,
    /// Removed commands whose status is `Rejected`.
    pub rejected: usize,
    /// 1 when the pump stopped at a retained head, else 0.
    pub backpressured: usize,
    /// Rejection receipts dropped by the failure-response budgets.
    pub dropped_replies: usize,
    /// One result per removed command, plus the retained head (if any).
    pub results: Vec<AdmissionResult>,
}

impl PumpSummary {
    fn empty() -> Self {
        Self {
            admitted: 0,
            applied: 0,
            rejected: 0,
            backpressured: 0,
            dropped_replies: 0,
            results: Vec::new(),
        }
    }
}

/// The single-player auto-pause toggles (ADR-0029 P6): `EncounterStarted`,
/// `OrderEnded` and `PartyMemberDied` (bits 0, 3 and 4).
pub const SINGLE_PLAYER_AUTO_PAUSE_BITS: u8 = 0x19;

/// Operator-owned session settings (ADR-0029 T11, P6, P8). Never in `World`,
/// the journal or the checkpoint: a restored host starts with
/// [`HostSettings::multiplayer`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HostSettings {
    /// The mode T040's `start_encounter` will publish (T11); stored only.
    pub initial_mode: EncounterMode,
    /// Which auto-pause triggers are on (P6).
    pub auto_pause: AutoPauseToggles,
    /// Turn-timer length in milliseconds; `None` is off (P8). `Some(0)` is
    /// refused by [`Host::set_settings`].
    pub turn_timer_ms: Option<u32>,
    /// The mode a fight started by the engagement rule plays in (T165a, S-1):
    /// `TurnBased` asks for the switch (T157d); `RealTime` keeps the
    /// encounter in real time and marks the fight started.
    pub fight_mode: EncounterMode,
}

impl HostSettings {
    /// `{ TurnBased, SINGLE_PLAYER_AUTO_PAUSE_BITS, None, TurnBased }`.
    pub fn single_player() -> Self {
        Self {
            initial_mode: EncounterMode::TurnBased,
            auto_pause: AutoPauseToggles::from_bits(SINGLE_PLAYER_AUTO_PAUSE_BITS)
                .expect("the single-player bits are defined toggles"),
            turn_timer_ms: None,
            fight_mode: EncounterMode::TurnBased,
        }
    }

    /// `{ TurnBased, bits 0, None, TurnBased }`.
    pub fn multiplayer() -> Self {
        Self {
            initial_mode: EncounterMode::TurnBased,
            auto_pause: AutoPauseToggles::default(),
            turn_timer_ms: None,
            fight_mode: EncounterMode::TurnBased,
        }
    }
}

impl Default for HostSettings {
    fn default() -> Self {
        Self::multiplayer()
    }
}

/// What one [`Host::advance`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdvanceReport {
    /// A world tick ran.
    pub ticked: bool,
    /// The head whose turn the timer ended this call, if any.
    pub timer_ended_turn: Option<EntityId>,
    /// The pause state after the call.
    pub paused: Option<PauseReason>,
}

/// Most page runs the host keeps for [`Host::take_page_runs`] (T168).
pub const MAX_PAGE_RUNS: usize = 64;

/// What started a page pass (T168).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageTrigger {
    /// [`Host::tick`], or [`Host::advance`]'s tick.
    Tick,
    /// Any other host operation (host action, turn timer).
    HostOperation,
    /// An accepted peer command.
    PeerCommand,
}

/// One page pass's report (T168). Host state, never saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageRun {
    /// [`Host::server_tick`] when the pass ran.
    pub tick: u64,
    /// What started it.
    pub trigger: PageTrigger,
    /// The interpreter's report, unchanged.
    pub report: crpg_script::AdvanceReport,
}

/// What [`Host::ingest_move`] did with one lane-1 frame (D-1, D-2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveAdmission {
    /// Admitted: the sequence is consumed; the receipt follows the next
    /// decision window.
    Admitted {
        /// The consumed lane-1 sequence.
        seq: u64,
    },
    /// Admitted and refused at once (HM-2 step 9): the sequence is consumed
    /// and a `Rejected(code)` receipt is queued.
    Rejected {
        /// The consumed lane-1 sequence.
        seq: u64,
        /// The receipt's refusal code.
        code: CodeV3,
    },
    /// Identical bytes of an intent already admitted: nothing new is decided;
    /// `resent` is true when its released receipt was queued again.
    Duplicate {
        /// The repeated lane-1 sequence.
        seq: u64,
        /// Whether the cached receipt was queued again (D-4).
        resent: bool,
    },
    /// Refused before admission: no sequence consumed, no receipt.
    Refused {
        /// The frame's sequence, when decoding got that far.
        seq: Option<u64>,
        /// The refusal code.
        code: CodeV3,
    },
}

/// Every trusted host API failure. `Display` is `<VariantName> at
/// host/admission`; there is no source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostError {
    /// The host was shut down.
    Closed,
    /// `now_ms` was earlier than the last accepted `now_ms`.
    TimeRegression,
    /// The handle is not currently bound.
    UnknownPeer,
    /// [`MAX_PEERS`] bindings already exist.
    ServerBusy,
    /// Delivery room for a trusted op (bind/grant state) is exhausted.
    QueueFull,
    /// The control grant exceeds its bound.
    InvalidControl,
    /// A grant vector exceeds its bound or holds duplicates.
    InvalidGrants,
    /// `from_history` was given a non-empty sim journal.
    PendingHistory,
    /// A monotonic counter reached its reserved sentinel.
    CounterExhausted,
    /// A capture page limit outside `1..=MAX_CAPTURE_PAGE`.
    InvalidPageLimit {
        /// The rejected limit.
        limit: usize,
    },
    /// A capture read below the acknowledgement watermark.
    StaleCaptureCursor {
        /// The requested cursor.
        requested: u64,
        /// The watermark.
        acknowledged: u64,
    },
    /// A capture read/ack past the last issued capture.
    FutureCaptureCursor {
        /// The requested cursor.
        requested: u64,
        /// The last issued capture sequence.
        last: u64,
    },
    /// A delivery ack past the last issued delivery sequence.
    FutureDeliveryCursor {
        /// The requested cursor.
        requested: u64,
        /// The last issued delivery sequence.
        last: u64,
    },
    /// An internal invariant failed (unreachable by construction).
    Invariant(&'static str),
    /// The capture journal has no room for a host record; the trusted
    /// consumer must `acknowledge_captures` first.
    CaptureFull,
    /// The sim refused a host operation; nothing changed.
    Combat(CombatError),
    /// `HostSettings.turn_timer_ms` is `Some(0)`.
    InvalidSettings,
    /// The call needs a session bound with `bind_v3_peer`.
    NotV3Peer,
    /// `bind_area_bounds` could not bake the bounds.
    NavBake(crpg_nav::BakeError),
    /// No navigation mesh is bound to this host.
    NoNavMesh,
    /// Navigation found no route.
    NoPath(crpg_nav::NavError),
    /// The sim refused a movement operation; nothing changed.
    Move(MoveError),
    /// The call needs a session bound with `bind_v4_peer`.
    NotV4Peer,
    /// The session cannot be held through a grace (G-2, G-3).
    NotResumable,
    /// A frame's connection fence is not the session's current one (G-1).
    SessionFenced,
}

impl fmt::Display for HostError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::Closed => "Closed",
            Self::TimeRegression => "TimeRegression",
            Self::UnknownPeer => "UnknownPeer",
            Self::ServerBusy => "ServerBusy",
            Self::QueueFull => "QueueFull",
            Self::InvalidControl => "InvalidControl",
            Self::InvalidGrants => "InvalidGrants",
            Self::PendingHistory => "PendingHistory",
            Self::CounterExhausted => "CounterExhausted",
            Self::InvalidPageLimit { .. } => "InvalidPageLimit",
            Self::StaleCaptureCursor { .. } => "StaleCaptureCursor",
            Self::FutureCaptureCursor { .. } => "FutureCaptureCursor",
            Self::FutureDeliveryCursor { .. } => "FutureDeliveryCursor",
            Self::Invariant(_) => "Invariant",
            Self::CaptureFull => "CaptureFull",
            Self::Combat(_) => "Combat",
            Self::InvalidSettings => "InvalidSettings",
            Self::NotV3Peer => "NotV3Peer",
            Self::NavBake(_) => "NavBake",
            Self::NoNavMesh => "NoNavMesh",
            Self::NoPath(_) => "NoPath",
            Self::Move(_) => "Move",
            Self::NotV4Peer => "NotV4Peer",
            Self::NotResumable => "NotResumable",
            Self::SessionFenced => "SessionFenced",
        };
        write!(f, "{name} at host/admission")
    }
}

impl std::error::Error for HostError {}

// ---------------------------------------------------------------------------
// Private state.
// ---------------------------------------------------------------------------

/// One staged ingress command with its submitting binding.
#[derive(Debug)]
struct StagedCommand {
    peer: PeerHandle,
    bytes: Vec<u8>,
}

/// Fixed-size retry-cache metadata plus the canonical intent bytes.
#[derive(Debug)]
struct CacheEntry {
    seq: u64,
    canonical: Vec<u8>,
    /// The exact v3 status for every session (a v1/v2 status converts by
    /// `From`, losslessly); the trusted API reports its v1 projection.
    status: ReceiptV3,
    processed_tick: u64,
    /// `(delivery generation, ordinal)` of the most recently issued
    /// receipt frame, if any.
    receipt: Option<(u64, u64)>,
    /// Ledger bytes: canonical intent plus the receipt-only template.
    bytes: usize,
}

/// One unacknowledged delivery frame. `event_seq` is `Some` for a lane-0
/// delta and `None` for a snapshot-transfer frame; `ordinal` is assigned by
/// [`push_frames`] when the entry enters the log.
#[derive(Debug)]
struct LoggedFrame {
    ordinal: u64,
    event_seq: Option<u64>,
    bytes: Vec<u8>,
}

/// Why a snapshot is being staged: the cancel reason it emits for an
/// in-flight transfer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SnapshotCause {
    /// Narrowing grants: `Cancel(Aborted)`.
    Narrowed,
    /// Upstream `Resync`: `Cancel(Superseded)`.
    Resync,
    /// Resume: `Cancel(Superseded)`.
    Resume,
}

impl SnapshotCause {
    fn cancel_reason(self) -> CancelReason {
        match self {
            Self::Narrowed => CancelReason::Aborted,
            Self::Resync | Self::Resume => CancelReason::Superseded,
        }
    }
}

/// One binding's session state.
#[derive(Debug)]
struct Session {
    epoch: [u8; 16],
    /// The session's connection fence (T025b G-1): `SessionFence::new(epoch)`
    /// at bind, kept for the session's life and never re-created. Only a
    /// resume moves it.
    fence: SessionFence,
    /// The stored resume proof (T025b G-2), if a ticket was issued.
    proof: Option<ResumeProof>,
    control: Vec<EntityId>,
    grants: DisclosureGrants,
    map: BTreeMap<EntityId, NetId>,
    reverse: BTreeMap<NetId, EntityId>,
    next_net: u64,
    next_new_seq: u64,
    cache: VecDeque<CacheEntry>,
    cache_bytes: usize,
    intent_frames: TokenBucket,
    intent_bytes: TokenBucket,
    fail_frames: TokenBucket,
    fail_bytes: TokenBucket,
    ingress_frames: usize,
    ingress_bytes: usize,
    log: VecDeque<LoggedFrame>,
    log_bytes: usize,
    next_event_seq: u64,
    delivered: u64,
    generation: u64,
    resync_pending: bool,
    /// Whether the session carries the transfer subprotocol (`bind_snapshot_peer`).
    snapshot: bool,
    /// The next delivery ordinal (starts at 1; advances per pushed entry).
    next_ordinal: u64,
    /// The id the next staged transfer will take (1 at bind).
    next_transfer: u64,
    /// The issued transfer not yet `Published` or cancelled.
    in_flight: Option<u64>,
    /// The v3 state of a session bound with `bind_v3_peer` (T141c).
    v3: Option<Box<V3Session>>,
}

impl Session {
    fn install_map(&mut self, map: BTreeMap<EntityId, NetId>, next_net: u64) {
        self.reverse = map.iter().map(|(entity, net)| (*net, *entity)).collect();
        self.map = map;
        self.next_net = next_net;
    }

    fn view(&self) -> PeerView<'_> {
        PeerView {
            grants: &self.grants,
            map: &self.map,
        }
    }

    fn last_event_seq(&self) -> u64 {
        self.next_event_seq - 1
    }

    /// The session's lane-1 egress, `(frames, bytes)` (C-7): samples, released
    /// receipts and one reservation per unreleased lane-1 slot (T037d). A
    /// v1–v3 session counts zero.
    fn lane1_egress(&self) -> (usize, usize) {
        self.v3
            .as_ref()
            .and_then(|v3| v3.v4.as_ref())
            .map_or((0, 0), |v4| v4.lane1_egress())
    }
}

/// How an armed turn timer counts (B-9).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TimerClock {
    /// Running: expires when `now_ms >= deadline`.
    Running { deadline: u64 },
    /// Frozen by a pause: this many milliseconds remain.
    Frozen { remaining: u64 },
}

/// The armed turn timer: the head and round it was armed for (B-7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct TurnTimer {
    head: EntityId,
    round: u32,
    clock: TimerClock,
}

/// One decoded intent in the pipeline's common form: a v1/v2/v3 verb maps
/// into the v4 vocabulary (T141d D-1, T037b B-2).
#[derive(Debug, Clone, Copy)]
struct Frame {
    epoch: [u8; 16],
    seq: u64,
    observed_tick: u64,
    actor: NetId,
    body: IntentBodyV4,
}

/// The two header fields the capture steps read from an intent, so that both
/// the v1/v2 and the v3 frame feed one commit.
trait IntentHeader {
    fn header_epoch(&self) -> [u8; 16];
    fn header_seq(&self) -> u64;
}

impl IntentHeader for Frame {
    fn header_epoch(&self) -> [u8; 16] {
        self.epoch
    }
    fn header_seq(&self) -> u64 {
        self.seq
    }
}

impl IntentHeader for IntentFrame {
    fn header_epoch(&self) -> [u8; 16] {
        self.epoch
    }
    fn header_seq(&self) -> u64 {
        self.seq
    }
}

/// What a resolved intent asks of the host (D-2).
#[derive(Debug, Clone, Copy)]
enum Intent {
    /// A sim action, validated by `validate_action`.
    Action(CombatAction),
    /// `Pause`: needs the `pause` right.
    Pause,
    /// `Unpause`: needs the `unpause` right.
    Unpause,
    /// `RequestMode`: needs the `pause` right.
    Mode(EncounterMode),
    /// `DeclareMove`: a turn-based move to the raw destination (C-1).
    Move([Fx16_16; 3]),
}

/// An intent resolved against one session: the acting entity and the request.
#[derive(Debug, Clone, Copy)]
struct Resolved {
    actor: EntityId,
    intent: Intent,
}

/// What one operation decided for one v3 session's publication (D-9).
#[derive(Debug)]
enum V3Decision {
    /// Log the page's frames (possibly none) and install its clones.
    Deliver(PagePlan),
    /// The page did not fit: stage a snapshot instead and drop the page.
    Restage(V3Stage),
    /// The page or the restage could not be built: fence the session.
    Fence,
    /// The in-flight throttle logs nothing (T141e, E-2) and changes no view;
    /// `close` ends the session's deltas until its transfer ends (a page the
    /// held-delta budget refused).
    Hold { close: bool },
}

/// What committing one [`V3Decision`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum V3Outcome {
    /// The page was committed; `receipt` is the `(generation, ordinal)` of its
    /// first frame, if it had one.
    Logged { receipt: Option<(u64, u64)> },
    /// A snapshot was staged instead of the page.
    Staged,
    /// The session was fenced.
    Fenced,
}

/// One step of the §3 pipeline for the head command.
enum Step {
    /// The command was removed from the queue with this result.
    Removed {
        result: AdmissionResult,
        dropped: bool,
    },
    /// Reservation failed: the command stays staged.
    Blocked,
}

/// A disconnected session held through its grace (T025b G-3).
#[derive(Debug)]
struct Grace {
    session: Session,
    deadline_ms: u64,
}

/// One admitted real-time approach (T166b B-3): host state, never saved.
#[derive(Debug, Clone, Copy)]
struct Approach {
    /// The peer that ordered it; its control of the actor keeps it alive.
    peer: PeerHandle,
    /// The ability the approach ends in.
    ability: Ulid,
    /// The combatant it walks to.
    target: EntityId,
    /// Whether the standing order has been given (Reading 10): a re-click on
    /// the same target keeps the chase.
    ordered: bool,
    /// The host-wide lane-1 admission order in force when B-3 inserted the
    /// entry (T166b B-4 (b) amendment): only a slot admitted at or after it
    /// may end the approach, so an earlier floor click decided after the
    /// admission leaves the walk in place.
    moves_from: u64,
}

// ---------------------------------------------------------------------------
// The host.
// ---------------------------------------------------------------------------

/// The serial authoritative host: one privately owned `HistoryWorld` plus
/// bounded admission, capture, and delivery ledgers.
///
/// Neither `Clone` nor `Copy`; every method is a trusted authority/adapter
/// API, never a client object.
#[derive(Debug)]
pub struct Host {
    config: HostConfig,
    history: HistoryWorld,
    closed: bool,
    last_now_ms: u64,
    next_handle: u64,
    sessions: BTreeMap<PeerHandle, Session>,
    /// Disconnected sessions held through their grace (T025b G-3): each holds
    /// one `MAX_PEERS` slot and no egress. A graced handle is not bound.
    graces: BTreeMap<PeerHandle, Grace>,
    ingress: VecDeque<StagedCommand>,
    ingress_bytes: usize,
    egress_bytes: usize,
    executions: u64,
    last_combat_error: Option<CombatError>,
    captures: VecDeque<CaptureEntry>,
    capture_lens: VecDeque<usize>,
    capture_bytes: usize,
    capture_acknowledged: u64,
    last_capture: u64,
    ingress_caps: QueueCaps,
    egress_caps: QueueCaps,
    rates: RateCaps,
    settings: HostSettings,
    paused: Option<PauseReason>,
    timer: Option<TurnTimer>,
    timer_epoch: u64,
    /// The bound navigation mesh (T037a); `None` before a binding and after a
    /// restore (Reading 3).
    nav: Option<HostNav>,
    /// The AI driver's turn-based decision count (T153 Reading 5); host
    /// state, never checkpointed.
    ai_turn: Option<ai::AiTurn>,
    /// Whether the engagement rule has started a real-time fight in this
    /// host's lifetime (T165a S-2); host state, never checkpointed.
    engaged: bool,
    /// The admitted real-time approaches by actor (T166b B-3/B-5); host
    /// state, never checkpointed, empty after a restore.
    approaches: BTreeMap<EntityId, Approach>,
    /// The host-wide lane-1 admission order (T037d Reading 13): the next slot
    /// to admit takes it and it never repeats.
    next_move_order: u64,
    /// The bound campaign pages and their limits (T168 B-1); host state,
    /// never saved, `None` after a restore.
    pages: Option<pages::BoundPages>,
    /// The kept page-pass reports (T168 B-3), oldest first; host state,
    /// never saved.
    page_runs: VecDeque<PageRun>,
}

impl Host {
    /// An empty authority with no encounter; gameplay needs the
    /// [`from_history`](Self::from_history) path.
    pub fn new(seed: u64, config: HostConfig, now_ms: u64) -> Result<Self, HostError> {
        Ok(Self::assemble(config, HistoryWorld::new(seed), now_ms))
    }

    /// Wraps an embedding-choreographed authority. The sim journal must be
    /// empty ([`HostError::PendingHistory`] otherwise): the embedding may not
    /// smuggle uncaptured evidence past the wrap.
    pub fn from_history(
        history: HistoryWorld,
        config: HostConfig,
        now_ms: u64,
    ) -> Result<Self, HostError> {
        if history.pending_len() != 0 {
            return Err(HostError::PendingHistory);
        }
        Ok(Self::assemble(config, history, now_ms))
    }

    fn assemble(config: HostConfig, history: HistoryWorld, now_ms: u64) -> Self {
        Self {
            config,
            history,
            closed: false,
            last_now_ms: now_ms,
            next_handle: 1,
            sessions: BTreeMap::new(),
            graces: BTreeMap::new(),
            ingress: VecDeque::new(),
            ingress_bytes: 0,
            egress_bytes: 0,
            executions: 0,
            last_combat_error: None,
            captures: VecDeque::new(),
            capture_lens: VecDeque::new(),
            capture_bytes: 0,
            capture_acknowledged: 0,
            last_capture: 0,
            ingress_caps: QueueCaps::v1(),
            egress_caps: QueueCaps::v1_egress(),
            rates: RateCaps::v1(),
            settings: HostSettings::multiplayer(),
            paused: None,
            timer: None,
            timer_epoch: 0,
            nav: None,
            ai_turn: None,
            engaged: false,
            approaches: BTreeMap::new(),
            next_move_order: 0,
            pages: None,
            page_runs: VecDeque::new(),
        }
    }

    /// Rebuilds a host from validated checkpoint parts (fresh sessions).
    pub(crate) fn restore(
        config: HostConfig,
        history: HistoryWorld,
        captures: Vec<CaptureEntry>,
        capture_acknowledged: u64,
        now_ms: u64,
    ) -> Self {
        let mut host = Self::assemble(config, history, now_ms);
        // A restored host starts paused (P5): the operator unpauses it.
        host.paused = Some(PauseReason::Restore);
        for entry in captures {
            let len = entry.json_len();
            host.capture_bytes += len;
            host.capture_lens.push_back(len);
            host.captures.push_back(entry);
        }
        host.capture_acknowledged = capture_acknowledged;
        host.last_capture = capture_acknowledged + host.captures.len() as u64;
        host
    }

    /// The selected wire version.
    pub fn protocol(&self) -> ProtocolSelection {
        self.config.protocol
    }

    /// This host's incarnation.
    pub fn incarnation(&self) -> u64 {
        self.config.incarnation
    }

    /// The bound session epoch: `incarnation` LE bytes then handle LE bytes.
    /// A graced handle is [`UnknownPeer`](HostError::UnknownPeer).
    pub fn epoch(&self, peer: PeerHandle) -> Result<[u8; 16], HostError> {
        self.sessions
            .get(&peer)
            .map(|session| session.epoch)
            .ok_or(HostError::UnknownPeer)
    }

    /// The authoritative tick (`history.world().tick().get()`).
    pub fn server_tick(&self) -> u64 {
        self.history.world().tick().get()
    }

    /// Accepted commands executed by this host lifetime (accepted `EndTurn`
    /// included); cached retries never move it.
    pub fn executions(&self) -> u64 {
        self.executions
    }

    /// `history_hash` of the owned authority.
    pub fn authority_hash(&self) -> [u8; 32] {
        history_hash(&self.history)
    }

    /// Binds the campaign's compiled pages and their limits, replacing any
    /// binding (T168 B-1). `Closed` on a shut-down host, with nothing changed.
    /// The kept runs are untouched, and nothing is saved.
    pub fn bind_event_pages(
        &mut self,
        interpreter: crpg_script::Interpreter,
        limits: crpg_script::Limits,
    ) -> Result<(), HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        self.pages = Some(pages::BoundPages {
            interpreter,
            limits,
        });
        Ok(())
    }

    /// Whether pages are bound (T168 B-1).
    pub fn event_pages_bound(&self) -> bool {
        self.pages.is_some()
    }

    /// Drains the kept page runs, oldest first (T168 B-3).
    pub fn take_page_runs(&mut self) -> Vec<PageRun> {
        self.page_runs.drain(..).collect()
    }

    /// The authoritative state of `quest`; `None` when not started (T168
    /// B-12). A host-side read on any host, bound or not, open or closed.
    pub fn quest_state(&self, quest: Ulid) -> Option<Ulid> {
        self.history.world().quest_state(quest)
    }

    /// How many quests have a recorded state in the authority (F0x). A host-side
    /// read like [`quest_state`](Self::quest_state), on any host.
    pub fn quest_count(&self) -> usize {
        self.history.world().quests().len()
    }

    /// The typed cause behind the last `IllegalAction`.
    pub fn last_combat_error(&self) -> Option<CombatError> {
        self.last_combat_error.clone()
    }

    /// Whether [`shutdown`](Self::shutdown) has run.
    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// Immutable view of the owned authority, for trusted oracles and
    /// checkpoint encoding.
    pub(crate) fn history(&self) -> &HistoryWorld {
        &self.history
    }

    pub(crate) fn has_staged_ingress(&self) -> bool {
        !self.ingress.is_empty()
    }

    /// Live bindings plus held graces (T023b `start`'s `HostInUse` check;
    /// T025b G-4, G-12: a graced session holds its `MAX_PEERS` slot).
    pub(crate) fn session_count(&self) -> usize {
        self.sessions.len() + self.graces.len()
    }

    /// The last accepted `now_ms` (T023b `start`'s `TimeRegression` check).
    pub(crate) fn last_now_ms(&self) -> u64 {
        self.last_now_ms
    }

    pub(crate) fn retained_captures(&self) -> &VecDeque<CaptureEntry> {
        &self.captures
    }

    fn check_time(&self, now_ms: u64) -> Result<(), HostError> {
        if now_ms < self.last_now_ms {
            Err(HostError::TimeRegression)
        } else {
            Ok(())
        }
    }

    // -- lane 1 (T037d) -------------------------------------------------------

    /// One lane-1 intent frame (HM-2, HM-3; D-1, D-2).
    ///
    /// Order: [`Closed`](HostError::Closed),
    /// [`TimeRegression`](HostError::TimeRegression) (then `now_ms` is
    /// recorded), an unbound handle (`Refused { None, Unauthenticated }`), both
    /// shared intent buckets (`RateLimited`), the frame cap (`FrameTooLarge`),
    /// then per-peer and host ingress room (`QueueFull`; nothing is staged).
    /// After that the session must be v4 (`UnsupportedVersion`), the frame must
    /// decode, its epoch must match (`SessionExpired`), it must not repeat an
    /// admitted or cached `seq` with different bytes (a fence and `SeqConflict`,
    /// D-4) and its `seq` must be next (`SeqExhausted`, `SeqGap`, `StaleSeq`).
    /// The lane-1 move bucket (`RateLimited`) and the in-flight window with the
    /// session's egress reservation (`QueueFull`) come last, then actor
    /// resolution: without one the sequence is consumed and a
    /// `Rejected(NotAuthorized)` slot is queued ([`MoveAdmission::Rejected`]);
    /// otherwise the slot waits for the next decision window
    /// ([`MoveAdmission::Admitted`]).
    ///
    /// Steps 1 to 8 consume no sequence and queue no receipt; the buckets of
    /// step 4 and the move bucket keep what they spent.
    pub fn ingest_move(
        &mut self,
        peer: PeerHandle,
        bytes: &[u8],
        now_ms: u64,
    ) -> Result<MoveAdmission, HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        self.check_time(now_ms)?;
        self.last_now_ms = now_ms;
        // D-1: byte-level admission, before the lane-1 header is read.
        let Some(session) = self.sessions.get_mut(&peer) else {
            return Ok(MoveAdmission::Refused {
                seq: None,
                code: CodeV3::Unauthenticated,
            });
        };
        // Both budgets deduct per attempt, like lane 0's `ingest`.
        let frames_ok = session.intent_frames.consume(now_ms, 1);
        let bytes_ok = session.intent_bytes.consume(now_ms, bytes.len() as u64);
        if !frames_ok || !bytes_ok {
            return Ok(MoveAdmission::Refused {
                seq: None,
                code: CodeV3::RateLimited,
            });
        }
        if bytes.len() > MAX_INTENT_FRAME_BYTES {
            return Ok(MoveAdmission::Refused {
                seq: None,
                code: CodeV3::FrameTooLarge,
            });
        }
        let caps = self.ingress_caps;
        if session.ingress_frames + 1 > caps.per_peer_frames
            || session.ingress_bytes + bytes.len() > caps.per_peer_bytes
            || self.ingress.len() + 1 > caps.host_frames
            || self.ingress_bytes + bytes.len() > caps.host_bytes
        {
            return Ok(MoveAdmission::Refused {
                seq: None,
                code: CodeV3::QueueFull,
            });
        }
        // D-2 step 1: only a v4 session speaks lane 1.
        if !session.v3.as_ref().is_some_and(|v3| v3.v4.is_some()) {
            return Ok(MoveAdmission::Refused {
                seq: None,
                code: CodeV3::UnsupportedVersion,
            });
        }
        let intent = match movement_v4::decode_intent(bytes) {
            Ok(intent) => intent,
            Err(error) => {
                return Ok(MoveAdmission::Refused {
                    seq: None,
                    code: move_codec_code(error),
                });
            }
        };
        let seq = intent.seq;
        let canonical = movement_v4::encode_intent(&intent)
            .map_err(|_| HostError::Invariant("lane-1 intent failed to encode"))?;
        // D-2 step 2.
        if intent.epoch != session.epoch {
            return Ok(MoveAdmission::Refused {
                seq: Some(seq),
                code: CodeV3::SessionExpired,
            });
        }
        // D-2 step 3: duplicates are answered before the sequence range, so a
        // resend below `next_seq` is never `StaleSeq`.
        if let Some(identical) = self.move_duplicate_kind(peer, seq, &canonical) {
            if identical {
                return self.move_duplicate(peer, seq, now_ms);
            }
            self.fence(peer);
            return Ok(MoveAdmission::Refused {
                seq: Some(seq),
                code: CodeV3::SeqConflict,
            });
        }
        // D-2 steps 4 to 6.
        {
            let session = self.sessions.get(&peer).expect("bound above");
            let lane = lane_of(session).expect("v4 session");
            let code = if lane.next_seq > SEQ_LAST {
                Some(CodeV3::SeqExhausted)
            } else if seq > lane.next_seq {
                Some(CodeV3::SeqGap)
            } else if seq < lane.next_seq {
                Some(CodeV3::StaleSeq)
            } else {
                None
            };
            if let Some(code) = code {
                return Ok(MoveAdmission::Refused {
                    seq: Some(seq),
                    code,
                });
            }
        }
        // D-2 step 7.
        {
            let session = self.sessions.get_mut(&peer).expect("bound above");
            let lane = lane_of_mut(session).expect("v4 session");
            if !lane.bucket.consume(now_ms, 1) {
                return Ok(MoveAdmission::Refused {
                    seq: Some(seq),
                    code: CodeV3::RateLimited,
                });
            }
        }
        // D-2 step 8: the in-flight window and the receipt reservation.
        {
            let session = self.sessions.get(&peer).expect("bound above");
            let lane = lane_of(session).expect("v4 session");
            if lane.unreceipted() + 1 > movement_v4::POLICY_MOVE_IN_FLIGHT
                || !self.room_for(session, 1, MAX_MOVE_RECEIPT_BYTES)
            {
                return Ok(MoveAdmission::Refused {
                    seq: Some(seq),
                    code: CodeV3::QueueFull,
                });
            }
        }
        // D-2 step 9: the actor rule of T141 D-2.
        let actor = {
            let session = self.sessions.get(&peer).expect("bound above");
            resolve_move_actor(self.history.world(), session, intent.actor)
        };
        let tick = self.server_tick();
        let order = self.next_move_order;
        self.next_move_order = self.next_move_order.saturating_add(1);
        let Some(actor) = actor else {
            let session = self.sessions.get_mut(&peer).expect("bound above");
            let lane = lane_of_mut(session).expect("v4 session");
            lane.next_seq = seq + 1;
            lane.slots.push_back(MoveSlot {
                seq,
                order,
                canonical,
                actor_net: intent.actor,
                actor: None,
                body: intent.body,
                decided: Some((MoveVerdict::Rejected(CodeV3::NotAuthorized), tick)),
            });
            self.egress_bytes += MAX_MOVE_RECEIPT_BYTES;
            // The slot is decided, so a decided front releases at once (D-3);
            // behind an undecided slot its receipt waits for the window.
            self.release_move_receipts(peer);
            return Ok(MoveAdmission::Rejected {
                seq,
                code: CodeV3::NotAuthorized,
            });
        };
        let session = self.sessions.get_mut(&peer).expect("bound above");
        let lane = lane_of_mut(session).expect("v4 session");
        lane.next_seq = seq + 1;
        lane.slots.push_back(MoveSlot {
            seq,
            order,
            canonical,
            actor_net: intent.actor,
            actor: Some(actor),
            body: intent.body,
            decided: None,
        });
        self.egress_bytes += MAX_MOVE_RECEIPT_BYTES;
        Ok(MoveAdmission::Admitted { seq })
    }

    /// Every released lane-1 receipt not yet taken, in release order; taking
    /// them hands them to the reliable stream and frees their egress (D-9).
    ///
    /// Precedence: [`UnknownPeer`](HostError::UnknownPeer), then
    /// [`NotV4Peer`](HostError::NotV4Peer). A closed host has no sessions, so
    /// it is `UnknownPeer`.
    pub fn take_move_receipts(&mut self, peer: PeerHandle) -> Result<Vec<Vec<u8>>, HostError> {
        let session = self.sessions.get(&peer).ok_or(HostError::UnknownPeer)?;
        if !session.v3.as_ref().is_some_and(|v3| v3.v4.is_some()) {
            return Err(HostError::NotV4Peer);
        }
        let session = self.sessions.get_mut(&peer).expect("checked above");
        let v4 = session
            .v3
            .as_mut()
            .and_then(|v3| v3.v4.as_mut())
            .expect("checked above");
        let taken: Vec<Vec<u8>> = v4.lane.receipts.drain(..).map(|(_, bytes)| bytes).collect();
        let bytes: usize = taken.iter().map(Vec::len).sum();
        self.egress_bytes -= bytes;
        Ok(taken)
    }

    /// D-4: whether `seq` is a slot or a cache entry, and whether its canonical
    /// bytes are `canonical`. `None` when the sequence is new here.
    fn move_duplicate_kind(&self, peer: PeerHandle, seq: u64, canonical: &[u8]) -> Option<bool> {
        let session = self.sessions.get(&peer)?;
        let lane = lane_of(session)?;
        if let Some(slot) = lane.slots.iter().find(|slot| slot.seq == seq) {
            return Some(slot.canonical == canonical);
        }
        lane.cache
            .iter()
            .find(|entry| entry.seq == seq)
            .map(|entry| entry.canonical == canonical)
    }

    /// D-4: one identical resend. A pending or held slot, or a cached entry
    /// whose receipt is still queued, resends nothing; a cached entry's receipt
    /// is queued again when the egress room holds it, spending the failure
    /// buckets for a rejection but never dropped by them.
    fn move_duplicate(
        &mut self,
        peer: PeerHandle,
        seq: u64,
        now_ms: u64,
    ) -> Result<MoveAdmission, HostError> {
        let session = self.sessions.get(&peer).expect("bound by caller");
        let lane = lane_of(session).expect("v4 session");
        if lane.slots.iter().any(|slot| slot.seq == seq) {
            return Ok(MoveAdmission::Duplicate { seq, resent: false });
        }
        let Some(receipt) = lane
            .cache
            .iter()
            .find(|entry| entry.seq == seq)
            .map(|entry| entry.receipt.clone())
        else {
            return Ok(MoveAdmission::Duplicate { seq, resent: false });
        };
        if lane.receipts.iter().any(|(released, _)| *released == seq) {
            return Ok(MoveAdmission::Duplicate { seq, resent: false });
        }
        if !self.room_for(session, 1, receipt.len()) {
            return Ok(MoveAdmission::Duplicate { seq, resent: false });
        }
        let rejected = matches!(
            movement_v4::decode_down(&receipt),
            Ok(MoveDown::Receipt(MoveReceipt {
                outcome: MoveVerdict::Rejected(_),
                ..
            }))
        );
        let len = receipt.len();
        let session = self.sessions.get_mut(&peer).expect("bound by caller");
        if rejected {
            let _ = try_consume_failure(session, now_ms, len);
        }
        let lane = lane_of_mut(session).expect("v4 session");
        lane.receipts.push_back((seq, receipt));
        self.egress_bytes += len;
        Ok(MoveAdmission::Duplicate { seq, resent: true })
    }

    /// D-5 to D-7: the decision window of one `advance` call, at
    /// `server_tick()`. Every pending slot of every v4 session is taken in
    /// host-wide admission order; for each actor only the last wins and every
    /// earlier one is `Superseded` (Reading 13).
    fn decide_move_window(&mut self) {
        let mut pending: Vec<(u64, PeerHandle, u64)> = Vec::new();
        for (handle, session) in &self.sessions {
            let Some(lane) = lane_of(session) else {
                continue;
            };
            for slot in &lane.slots {
                if slot.decided.is_none() {
                    pending.push((slot.order, *handle, slot.seq));
                }
            }
        }
        if pending.is_empty() {
            return;
        }
        pending.sort_unstable();
        let mut winners: BTreeMap<EntityId, u64> = BTreeMap::new();
        for (order, handle, seq) in &pending {
            if let Some(actor) = self.move_slot_actor(*handle, *seq) {
                winners.insert(actor, *order);
            }
        }
        let tick = self.server_tick();
        let mut touched: Vec<PeerHandle> = Vec::new();
        for (order, handle, seq) in pending {
            let winner = self
                .move_slot_actor(handle, seq)
                .is_some_and(|actor| winners.get(&actor) == Some(&order));
            self.decide_move_slot(handle, seq, winner, tick);
            if !touched.contains(&handle) {
                touched.push(handle);
            }
        }
        for handle in touched {
            self.release_move_receipts(handle);
        }
    }

    /// The resolved actor of one queued slot.
    fn move_slot_actor(&self, handle: PeerHandle, seq: u64) -> Option<EntityId> {
        let session = self.sessions.get(&handle)?;
        let lane = lane_of(session)?;
        lane.slots
            .iter()
            .find(|slot| slot.seq == seq)
            .and_then(|slot| slot.actor)
    }

    /// D-7: one slot's outcome, applied to the world (a winner only).
    fn decide_move_slot(&mut self, handle: PeerHandle, seq: u64, winner: bool, tick: u64) {
        let Some(session) = self.sessions.get(&handle) else {
            return;
        };
        let Some(lane) = lane_of(session) else {
            return;
        };
        let Some(slot) = lane.slots.iter().find(|slot| slot.seq == seq) else {
            return;
        };
        let Some(actor) = slot.actor else {
            return;
        };
        let body = slot.body;
        let order = slot.order;
        let outcome = if winner {
            self.decide_move_outcome(actor, seq, body, order, tick)
        } else {
            MoveVerdict::Superseded
        };
        let Some(session) = self.sessions.get_mut(&handle) else {
            return;
        };
        if let Some(slot) =
            lane_of_mut(session).and_then(|lane| lane.slots.iter_mut().find(|slot| slot.seq == seq))
        {
            slot.decided = Some((outcome, tick));
        }
    }

    /// D-7: HM-4's outcome for one winning slot, in its stated order.
    ///
    /// `order` is the slot's lane-1 admission order: B-4 (b) removes the
    /// actor's approach only for a slot admitted at or after it (T166b
    /// amendment), so an earlier floor click decided after the admission
    /// cannot end the walk.
    fn decide_move_outcome(
        &mut self,
        actor: EntityId,
        seq: u64,
        body: MoveBody,
        order: u64,
        tick: u64,
    ) -> MoveVerdict {
        // (1) Lane 1 is the real-time and exploration lane (Reading 14). A
        // finished turn-based fight holds no one (T157d).
        let world = self.history.world();
        let head_held = world.combat().is_some_and(|combat| {
            combat.mode == EncounterMode::TurnBased && combat.active.is_some()
        });
        if head_held && world.combatants().get(actor).is_some() {
            return MoveVerdict::Rejected(CodeV3::WrongMode);
        }
        match body {
            MoveBody::MoveTo { destination } => {
                let destination = destination.raw().map(Fx16_16::from_raw);
                let route = match plan_route(
                    self.nav.as_ref(),
                    self.history.world(),
                    actor,
                    destination,
                    RouteTag(seq),
                ) {
                    Ok(route) => route,
                    Err(_) => return MoveVerdict::Rejected(CodeV3::IllegalAction),
                };
                match self.history.set_route(actor, route) {
                    Ok(_) => {
                        // B-4 (b): an accepted lane-1 move ends the actor's
                        // approach (D82c (a)), but only a slot admitted after
                        // the entry (T166b amendment).
                        if self
                            .approaches
                            .get(&actor)
                            .is_some_and(|entry| order >= entry.moves_from)
                        {
                            self.approaches.remove(&actor);
                        }
                        MoveVerdict::Accepted {
                            start_tick: tick + 1,
                        }
                    }
                    Err(HistoryError::Move(MoveError::TurnBased { .. })) => {
                        MoveVerdict::Rejected(CodeV3::WrongMode)
                    }
                    Err(_) => MoveVerdict::Rejected(CodeV3::IllegalAction),
                }
            }
            MoveBody::Halt => match self.history.clear_route(actor) {
                Ok(_) => {
                    // B-4 (b): an accepted lane-1 halt ends the actor's
                    // approach (D82c (a)), but only a slot admitted after the
                    // entry (T166b amendment).
                    if self
                        .approaches
                        .get(&actor)
                        .is_some_and(|entry| order >= entry.moves_from)
                    {
                        self.approaches.remove(&actor);
                    }
                    MoveVerdict::Accepted {
                        start_tick: tick + 1,
                    }
                }
                Err(_) => MoveVerdict::Rejected(CodeV3::IllegalAction),
            },
        }
    }

    /// D-3: releases a session's decided slots from the front, one receipt
    /// each in `seq` order: the reservation becomes the receipt's own length,
    /// the receipt is queued, `processed_seq` advances and the slot enters the
    /// duplicate cache. A `Rejected` receipt spends the failure buckets.
    fn release_move_receipts(&mut self, handle: PeerHandle) {
        let now = self.last_now_ms;
        let Some(session) = self.sessions.get_mut(&handle) else {
            return;
        };
        let epoch = session.epoch;
        let (delta, spends) = {
            let Some(v3) = session.v3.as_mut() else {
                return;
            };
            let Some(v4) = v3.v4.as_mut() else {
                return;
            };
            let lane = &mut v4.lane;
            let mut delta: i64 = 0;
            let mut spends: Vec<usize> = Vec::new();
            while let Some(front) = lane.slots.front() {
                let Some((outcome, processed_tick)) = front.decided else {
                    break;
                };
                let seq = front.seq;
                let actor = front.actor_net;
                let Ok(bytes) = movement_v4::encode_down(&MoveDown::Receipt(MoveReceipt {
                    epoch,
                    seq,
                    actor,
                    processed_tick,
                    outcome,
                })) else {
                    break;
                };
                let slot = lane.slots.pop_front().expect("the front was decided");
                let len = bytes.len();
                lane.processed_seq = seq;
                lane.receipts.push_back((seq, bytes.clone()));
                lane.cache_insert(MoveCacheEntry {
                    seq,
                    canonical: slot.canonical,
                    receipt: bytes,
                });
                if matches!(outcome, MoveVerdict::Rejected(_)) {
                    spends.push(len);
                }
                delta += len as i64 - MAX_MOVE_RECEIPT_BYTES as i64;
            }
            (delta, spends)
        };
        for len in spends {
            let _ = try_consume_failure(session, now, len);
        }
        self.egress_bytes = (self.egress_bytes as i64 + delta) as usize;
    }

    /// C-5: after one committed tick, every v4 session's sample queue becomes
    /// this tick's datagrams, refreshed every
    /// [`POLICY_SAMPLE_REFRESH_TICKS`] ticks. A projection failure empties the
    /// queue (unreachable: rows are at most one per key, entries ascend).
    fn project_tick_samples(&mut self) {
        let tick = self.server_tick();
        let refresh = tick.is_multiple_of(POLICY_SAMPLE_REFRESH_TICKS);
        let handles: Vec<PeerHandle> = self.sessions.keys().copied().collect();
        for handle in handles {
            let world = self.history.world();
            let Some(session) = self.sessions.get_mut(&handle) else {
                continue;
            };
            let datagrams = project_session_samples(session, world, tick, refresh);
            let Some(session) = self.sessions.get_mut(&handle) else {
                continue;
            };
            queue_samples(
                session,
                &mut self.egress_bytes,
                &self.egress_caps,
                datagrams,
            );
        }
    }

    // -- trusted ops and lifecycle -------------------------------------------

    /// One trusted `HistoryWorld::tick`, the first host operation (T141s).
    ///
    /// A real-time tick journals its events, so it first reserves journal
    /// room ([`HostError::CaptureFull`]) and then records them as a
    /// [`HostRecord`] (`HostOp::Tick`) before the sim acknowledgement. A
    /// turn-based, turn-based-only or no-encounter tick reserves nothing and
    /// journals nothing. It is never a peer command: no sequence, no receipt,
    /// `executions()` unmoved, and no frame for v1/v2 sessions.
    pub fn tick(&mut self) -> Result<(), HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        // A bound tick's pass may journal a holder's `Despawned` (T168 B-6);
        // an unbound turn-based tick still reserves nothing.
        if self.is_real_time() || self.pages.is_some() {
            self.reserve_host_record()?;
        }
        let before = self.history.last_sequence();
        self.history
            .tick()
            .map_err(|_| HostError::Invariant("tick refused by the history caps"))?;
        // C-5: the committed tick samples every v4 session, whether or not the
        // tail that records and publishes it returned an `Invariant`.
        let result = self.complete_host_op(HostOp::Tick, before);
        self.project_tick_samples();
        result
    }

    /// One trusted host action (T141a, A-2): the AI's decision for a
    /// combatant, validated by [`validate_action`], journaled, recorded as a
    /// [`HostOp::Action`] [`HostRecord`] when it journaled any event, and
    /// returned with the sim's outcome.
    ///
    /// It reserves journal room first ([`HostError::CaptureFull`]), then
    /// maps any sim refusal to [`HostError::Combat`] with nothing changed.
    /// It is never a peer command: no sequence, no receipt, no
    /// [`executions`](Self::executions) move, no
    /// [`last_combat_error`](Self::last_combat_error), and no frame for a
    /// v1/v2 session. Pause does not stop it (ADR-0029 P2).
    pub fn host_action(
        &mut self,
        action: &CombatAction,
    ) -> Result<Option<crpg_sim::ActionOutcome>, HostError> {
        self.run_host_action(HostOp::Action, action)
    }

    /// The body of [`host_action`](Self::host_action), recorded as `op`.
    fn run_host_action(
        &mut self,
        op: HostOp,
        action: &CombatAction,
    ) -> Result<Option<crpg_sim::ActionOutcome>, HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        self.reserve_host_record()?;
        validate_action(self.history.world(), action).map_err(HostError::Combat)?;
        let before = self.history.last_sequence();
        let outcome = match self.history.perform_action(action) {
            Ok(outcome) => outcome,
            Err(HistoryError::Combat(error)) => return Err(HostError::Combat(error)),
            Err(_) => return Err(HostError::Invariant("history refused a host operation")),
        };
        self.complete_host_op(op, before)?;
        Ok(outcome)
    }

    /// The operator's mode request (T141a, A-3; ADR-0029 T9):
    /// [`HistoryWorld::request_mode`], applied at the next round boundary.
    ///
    /// A sim refusal (`NoEncounter`, `ModeUnsupported`) is
    /// [`HostError::Combat`] with nothing changed. A request journals no
    /// event, so it makes no record and reserves no room.
    pub fn request_mode(&mut self, mode: EncounterMode) -> Result<(), HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        self.request_mode_op(mode)
    }

    /// The body of [`request_mode`](Self::request_mode): the history call and
    /// its `HostOp::Action` tail. T157d's `advance` reuses it to engage.
    fn request_mode_op(&mut self, mode: EncounterMode) -> Result<(), HostError> {
        let before = self.history.last_sequence();
        match self.history.request_mode(mode) {
            Ok(()) => {}
            Err(HistoryError::Combat(error)) => return Err(HostError::Combat(error)),
            Err(_) => return Err(HostError::Invariant("history refused a host operation")),
        }
        self.complete_host_op(HostOp::Action, before)
    }

    /// The combatants the AI must decide for now (T141a, A-4), in order.
    ///
    /// Reads the world only. Turn-based: the active head. Real-time (T15): when
    /// the fight is live ([`crpg_sim::fight_is_live`]: two or more sides stand)
    /// and the clock is below its maximum, every timeline entry due at the
    /// clock (`key <= elapsed`) whose combatant is alive and has no standing
    /// order, in timeline order. A closed host or no encounter: empty. Which
    /// combatants are AI-controlled is the caller's fact; this lists everyone
    /// that has no order.
    pub fn awaiting_orders(&self) -> Vec<EntityId> {
        if self.closed {
            return Vec::new();
        }
        let world = self.history.world();
        let Some(combat) = world.combat() else {
            return Vec::new();
        };
        match combat.mode {
            EncounterMode::TurnBased => combat.active.into_iter().collect(),
            EncounterMode::RealTime => {
                let Some(clock) = combat.clock else {
                    return Vec::new();
                };
                if !crpg_sim::fight_is_live(world) || clock.elapsed >= crpg_sim::RT_CLOCK_MAX {
                    return Vec::new();
                }
                world
                    .timeline()
                    .iter()
                    .filter(|(key, _)| i64::from(key.0) <= clock.elapsed as i64)
                    .filter(|(_, entity)| {
                        world
                            .combatants()
                            .get(*entity)
                            .is_some_and(|state| !state.dead() && state.order().is_none())
                    })
                    .map(|(_, entity)| entity)
                    .collect()
            }
        }
    }

    /// Whether [`drive_ai`](Self::drive_ai) would act for one of `actors` now
    /// (S-4). Reads only.
    pub fn ai_due(&self, actors: &[EntityId]) -> bool {
        if self.closed {
            return false;
        }
        let world = self.history.world();
        let Some(combat) = world.combat() else {
            return false;
        };
        match combat.mode {
            EncounterMode::TurnBased => combat.active.is_some_and(|head| actors.contains(&head)),
            EncounterMode::RealTime => {
                let Some(clock) = combat.clock else {
                    return false;
                };
                if clock.elapsed >= crpg_sim::RT_CLOCK_MAX
                    || !crpg_sim::fight_is_live(world)
                    || (!combat.definition.engage.is_empty() && !self.engaged)
                {
                    return false;
                }
                world.timeline().iter().any(|(key, entity)| {
                    i64::from(key.0) <= clock.elapsed as i64
                        && actors.contains(&entity)
                        && world
                            .combatants()
                            .get(entity)
                            .is_some_and(|state| !state.dead())
                })
            }
        }
    }

    // -- navigation and trusted movement (T037a) ---------------------------

    /// Binds `mesh` as this host's navigation mesh (H1) and reports what the
    /// binding did.
    ///
    /// Precedence: [`Closed`](HostError::Closed). The revision is BLAKE3 of
    /// the mesh's canonical bytes; [`HistoryWorld::bind_nav`] clears every
    /// route computed on another revision (an `Err` is
    /// `Invariant("nav binding refused")`), then every mover whose position
    /// `locate`s to no polygon is placed at its `nearest_on_mesh`, ascending
    /// [`EntityId`] (`Invariant("nav placement refused")`). The host keeps the
    /// mesh and its revision, replacing any earlier one. Zero events: no
    /// record and no publication (Reading 21).
    pub fn bind_nav_mesh(&mut self, mesh: crpg_nav::NavMesh) -> Result<NavBinding, HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        let revision = NavRevision::of_bytes(&mesh.to_canonical_bytes());
        let cleared = self
            .history
            .bind_nav(revision)
            .map_err(|_| HostError::Invariant("nav binding refused"))?;
        let mut off_mesh: Vec<(EntityId, [Fx16_16; 3])> = self
            .history
            .world()
            .movers()
            .iter()
            .filter(|(_, mover)| mesh.locate(mover.position()).is_none())
            .map(|(entity, mover)| (entity, mesh.nearest_on_mesh(mover.position())))
            .collect();
        off_mesh.sort_by_key(|(entity, _)| *entity);
        let mut placed = Vec::with_capacity(off_mesh.len());
        for (entity, position) in off_mesh {
            self.history
                .place(entity, position)
                .map_err(|_| HostError::Invariant("nav placement refused"))?;
            placed.push(entity);
        }
        self.nav = Some(HostNav { mesh, revision });
        Ok(NavBinding {
            revision,
            cleared,
            placed,
        })
    }

    /// Binds the mesh H1 bakes from an area's two bounds (Reading 2).
    ///
    /// Precedence: [`Closed`](HostError::Closed), then
    /// [`NavBake`](HostError::NavBake) for bounds that do not bake, refused
    /// with nothing changed; then [`bind_nav_mesh`](Self::bind_nav_mesh).
    pub fn bind_area_bounds(
        &mut self,
        min: [Fx16_16; 3],
        max: [Fx16_16; 3],
    ) -> Result<NavBinding, HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        let mesh = area_mesh(min, max).map_err(HostError::NavBake)?;
        self.bind_nav_mesh(mesh)
    }

    /// The bound mesh's revision; `None` before a binding and after a restore
    /// (Reading 3: the mesh is host state, never checkpointed).
    pub fn nav_revision(&self) -> Option<NavRevision> {
        self.nav.as_ref().map(|nav| nav.revision)
    }

    /// M6: a trusted placement (area arrival, a later spawn).
    ///
    /// Precedence: [`Closed`](HostError::Closed), then the sim's
    /// `AbsentEntity`, `NotMover` and `OutOfBounds { index: 0 }` as
    /// [`Move`](HostError::Move), refused; any other history refusal is
    /// `Invariant("history refused a host operation")`. Clears the mover's
    /// route and needs no mesh.
    pub fn place(&mut self, entity: EntityId, position: [Fx16_16; 3]) -> Result<(), HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        match self.history.place(entity, position) {
            Ok(()) => Ok(()),
            Err(HistoryError::Move(error)) => Err(HostError::Move(error)),
            Err(_) => Err(HostError::Invariant("history refused a host operation")),
        }
    }

    /// W7: a trusted real-time or exploration route to `destination`.
    ///
    /// Precedence: [`Closed`](HostError::Closed), then
    /// [`plan_route`](crate::nav)'s refusals ([`NoNavMesh`](HostError::NoNavMesh),
    /// [`Move`](HostError::Move), [`NoPath`](HostError::NoPath)), then the
    /// sim's `set_route` refusals (`DeadCombatant`, `TurnBased`, a route
    /// check) as [`Move`](HostError::Move); a refusal changes nothing. Returns
    /// the tag of the route it replaced. Tagged [`HOST_ROUTE_TAG`]; zero
    /// events, no record, no publication.
    pub fn move_to(
        &mut self,
        actor: EntityId,
        destination: [Fx16_16; 3],
    ) -> Result<Option<RouteTag>, HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        let route = self.host_route(actor, destination)?;
        match self.history.set_route(actor, route) {
            Ok(replaced) => Ok(replaced),
            Err(HistoryError::Move(error)) => Err(HostError::Move(error)),
            Err(_) => Err(HostError::Invariant("history refused a host operation")),
        }
    }

    /// W7: clears `actor`'s route and returns its tag.
    ///
    /// Precedence: [`Closed`](HostError::Closed), then the sim's
    /// `AbsentEntity` and `NotMover` as [`Move`](HostError::Move), refused.
    /// Zero events, no record, no publication.
    pub fn halt(&mut self, actor: EntityId) -> Result<Option<RouteTag>, HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        match self.history.clear_route(actor) {
            Ok(cleared) => Ok(cleared),
            Err(HistoryError::Move(error)) => Err(HostError::Move(error)),
            Err(_) => Err(HostError::Invariant("history refused a host operation")),
        }
    }

    /// W7: a trusted turn-based move (W4), recorded as a `HostOp::Action`
    /// host record.
    ///
    /// Checks in order: [`Closed`](HostError::Closed), the host-record
    /// reservation ([`CaptureFull`](HostError::CaptureFull)), the turn through
    /// `validate_action(EndTurn { actor })`
    /// ([`Combat`](HostError::Combat)), [`plan_route`](crate::nav) as
    /// [`move_to`](Self::move_to), `validate_move` (a `Combat(_)` refusal is
    /// [`Combat`](HostError::Combat), any other [`Move`](HostError::Move)),
    /// then `HistoryWorld::perform_move`. Steps 1 to 6 are refused on failure.
    /// The T141 tail records the one `Moved` envelope as one host record and
    /// publishes it to v3 sessions; the sim's outcome is returned. It never
    /// moves `executions()` and delivers nothing to a v1/v2 session.
    pub fn host_move(
        &mut self,
        actor: EntityId,
        destination: [Fx16_16; 3],
    ) -> Result<MoveOutcome, HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        self.reserve_host_record()?;
        validate_action(self.history.world(), &CombatAction::EndTurn { actor })
            .map_err(HostError::Combat)?;
        let route = self.host_route(actor, destination)?;
        match validate_move(self.history.world(), actor, &route) {
            Ok(_) => {}
            Err(MoveError::Combat(error)) => return Err(HostError::Combat(error)),
            Err(error) => return Err(HostError::Move(error)),
        }
        let before = self.history.last_sequence();
        let outcome = match self.history.perform_move(actor, &route) {
            Ok(outcome) => outcome,
            Err(HistoryError::Move(error)) => return Err(HostError::Move(error)),
            Err(_) => return Err(HostError::Invariant("history refused a host operation")),
        };
        self.complete_host_op(HostOp::Action, before)?;
        Ok(outcome)
    }

    /// A-7 step 2: the one route computation with its refusals mapped.
    fn host_route(
        &self,
        actor: EntityId,
        destination: [Fx16_16; 3],
    ) -> Result<MoveRoute, HostError> {
        plan_route(
            self.nav.as_ref(),
            self.history.world(),
            actor,
            destination,
            HOST_ROUTE_TAG,
        )
        .map_err(|refusal| match refusal {
            RouteRefusal::NoNavMesh => HostError::NoNavMesh,
            RouteRefusal::Move(error) => HostError::Move(error),
            RouteRefusal::Nav(error) => HostError::NoPath(error),
        })
    }

    /// Whether the encounter is in real-time mode, the only mode whose ticks
    /// journal events.
    fn is_real_time(&self) -> bool {
        self.history
            .world()
            .combat()
            .is_some_and(|combat| combat.mode == EncounterMode::RealTime)
    }
    /// Check-only worst-case room for one host record (S-4 step 2).
    fn reserve_host_record(&self) -> Result<(), HostError> {
        if self.last_capture >= u64::MAX - 1 {
            return Err(HostError::CounterExhausted);
        }
        if self.captures.len() + 1 > MAX_CAPTURE_RECORDS
            || self.capture_bytes + MAX_HOST_RECORD_BYTES > MAX_CAPTURE_BYTES
        {
            return Err(HostError::CaptureFull);
        }
        Ok(())
    }

    /// The tail of a host operation whose sim call committed at
    /// `history.last_sequence()`, with `before` the sequence before the call
    /// (S-3). A zero-event operation makes no record.
    ///
    /// A bound host first runs the operation's page pass over its own range
    /// (T168 B-4), so the one record holds the operation's envelopes then the
    /// pass's. A refused pass commits nothing; its invariant is returned
    /// after the tail unless the tail failed first.
    fn complete_host_op(&mut self, op: HostOp, before: u64) -> Result<(), HostError> {
        let trigger = match op {
            HostOp::Tick => PageTrigger::Tick,
            HostOp::Action | HostOp::TurnTimer => PageTrigger::HostOperation,
        };
        let pass = self.run_page_pass_range(trigger, before);
        let tail = self.finish_host_operation(op, before);
        match tail {
            Err(error) => Err(error),
            Ok(()) => pass.map(|_| ()),
        }
    }

    /// [`complete_host_op`](Self::complete_host_op)'s tail, without a page
    /// pass: auto-pause and the timer, then the record, publication and
    /// acknowledgement.
    fn finish_host_operation(&mut self, op: HostOp, before: u64) -> Result<(), HostError> {
        let after = self.history.last_sequence();
        // Step 1 of the tail (S-3): auto-pause, then the turn timer, for
        // every committed operation, recorded or not.
        self.after_commit(before, after);
        if after == before {
            // A zero-event operation makes no record but still publishes: an
            // RT order, a pending mode or a tick's clock changes v3 state.
            self.publish_v3_with(None, &[], self.heartbeat_for(op));
            return Ok(());
        }
        let record = self.read_host_record(op, before, after);
        self.finish_host_op(op, before, record)
    }

    /// The envelopes of `(before, after]`, read from the sim journal.
    fn read_events(&self, before: u64, after: u64) -> Result<Vec<HistoryEnvelope>, HostError> {
        let mut events: Vec<HistoryEnvelope> = Vec::with_capacity(
            usize::try_from(after - before)
                .unwrap_or(0)
                .min(MAX_HISTORY_EVENTS),
        );
        let mut cursor = before;
        while cursor < after {
            let page = self
                .history
                .read_after(cursor, MAX_HISTORY_PAGE)
                .map_err(|_| HostError::Invariant("captured range unreadable"))?;
            if page.is_empty() {
                return Err(HostError::Invariant("captured range incomplete"));
            }
            cursor += page.len() as u64;
            events.extend(page);
        }
        Ok(events)
    }

    /// Step 2 of the tail: reads the operation's envelopes and builds its
    /// record.
    fn read_host_record(
        &self,
        op: HostOp,
        before: u64,
        after: u64,
    ) -> Result<HostRecord, HostError> {
        if after - before > MAX_HOST_RECORD_EVENTS as u64 {
            return Err(HostError::Invariant("host record exceeds its bound"));
        }
        let events = self.read_events(before, after)?;
        build_host_record(
            self.last_capture + 1,
            op,
            before,
            after,
            self.server_tick(),
            events,
        )
    }

    /// Steps 3 to 5 of the tail (S-3): publication to v3 sessions (a failure
    /// fences that session only), the append, then the sim acknowledgement,
    /// which always runs. A `record` that could not be built is returned only
    /// after the acknowledgement, with nothing appended: evidence is then
    /// missing, so the next checkpoint fails to load, visibly. v3 sessions
    /// still get their page: the sim has committed.
    fn finish_host_op(
        &mut self,
        op: HostOp,
        before: u64,
        record: Result<HostRecord, HostError>,
    ) -> Result<(), HostError> {
        let after = self.history.last_sequence();
        let events = self.read_events(before, after).unwrap_or_default();
        self.publish_v3_with(None, &events, self.heartbeat_for(op));
        let appended = record.map(|record| {
            debug_assert_eq!(record.op, op);
            debug_assert_eq!(record.history_start, before);
            debug_assert_eq!(record.history_end, after);
            let len = host_record_len(&record);
            self.last_capture = record.capture_seq;
            self.capture_bytes += len;
            self.capture_lens.push_back(len);
            self.captures.push_back(CaptureEntry::Host(record));
        });
        let acknowledged = self
            .history
            .acknowledge(after)
            .map_err(|_| HostError::Invariant("sim acknowledgement failed"));
        appended.and(acknowledged)
    }

    // -- pause, settings and the turn timer (T141b) -------------------------

    /// Whether the engagement rule has started a real-time fight in this
    /// host's lifetime (S-2). Host state: never saved, `false` after a restore.
    pub fn engaged(&self) -> bool {
        self.engaged
    }

    /// The operator's session settings.
    pub fn settings(&self) -> HostSettings {
        self.settings
    }

    /// Replaces the operator's settings and records `now_ms` (B-1).
    ///
    /// Precedence: [`Closed`](HostError::Closed),
    /// [`TimeRegression`](HostError::TimeRegression), then
    /// [`InvalidSettings`](HostError::InvalidSettings) for a zero timer
    /// length. A changed timer length disarms the timer and observes the
    /// encounter again, so the new length takes effect at once.
    pub fn set_settings(&mut self, settings: HostSettings, now_ms: u64) -> Result<(), HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        self.check_time(now_ms)?;
        if settings.turn_timer_ms == Some(0) {
            return Err(HostError::InvalidSettings);
        }
        self.last_now_ms = now_ms;
        let timer_changed = settings.turn_timer_ms != self.settings.turn_timer_ms;
        self.settings = settings;
        if timer_changed {
            self.disarm_timer();
            self.observe_timer();
        }
        self.publish_v3(None, &[]);
        Ok(())
    }

    /// The pause state: `None` when running (P1).
    pub fn paused(&self) -> Option<PauseReason> {
        self.paused
    }

    /// The operator's pause (reason `Operator`); a no-op when already paused,
    /// and the reason stays (B-2).
    pub fn pause(&mut self, now_ms: u64) -> Result<(), HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        self.check_time(now_ms)?;
        self.last_now_ms = now_ms;
        if self.paused.is_none() {
            self.set_paused(PauseReason::Operator);
        }
        self.publish_v3(None, &[]);
        Ok(())
    }

    /// The operator's unpause, whatever the reason; a no-op when running
    /// (B-2).
    pub fn unpause(&mut self, now_ms: u64) -> Result<(), HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        self.check_time(now_ms)?;
        self.last_now_ms = now_ms;
        if self.paused.take().is_some() {
            self.resume_timer();
        }
        self.publish_v3(None, &[]);
        Ok(())
    }

    /// The pause-aware tick driver (B-3): the turn timer, then one
    /// [`tick`](Self::tick) unless the host is paused.
    ///
    /// Precedence: [`Closed`](HostError::Closed),
    /// [`TimeRegression`](HostError::TimeRegression); `now_ms` is then
    /// recorded. A timer `EndTurn` stays committed even if the tick then
    /// fails. One call ticks at most once and ends at most one turn. After a
    /// successful tick it also asks for the turn-based fight when the sim's
    /// [`crpg_sim::engagement_due`] says two opposed combatants met (T157d);
    /// [`tick`](Self::tick) itself never engages.
    pub fn advance(&mut self, now_ms: u64) -> Result<AdvanceReport, HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        self.check_time(now_ms)?;
        self.last_now_ms = now_ms;
        // D-5: the lane-1 decision window runs before the timer, paused or
        // running; `tick` never decides.
        self.decide_move_window();
        // B-5 (T166b): the approach step runs after the window (so a floor
        // click decided in it wins) and before the timer, paused or not.
        self.approach_step();
        let timer_ended_turn = if self.paused.is_none() {
            self.expire_timer(now_ms)
        } else {
            None
        };
        if self.paused.is_some() {
            return Ok(AdvanceReport {
                ticked: false,
                timer_ended_turn,
                paused: self.paused,
            });
        }
        self.tick()?;
        // T157d/T165a S-2: engagement runs only after a successful tick,
        // never while paused and never from `tick`; the sim decides, the host
        // requests turn-based play or latches the real-time fight.
        if crpg_sim::engagement_due(self.history.world()) {
            match self.settings.fight_mode {
                EncounterMode::TurnBased => self.request_mode_op(EncounterMode::TurnBased)?,
                EncounterMode::RealTime => self.engaged = true,
            }
        }
        Ok(AdvanceReport {
            ticked: true,
            timer_ended_turn,
            paused: self.paused,
        })
    }

    /// Remaining turn-timer milliseconds at the last accepted `now_ms`:
    /// frozen while paused, `None` when no timer is armed (B-9).
    pub fn turn_timer_remaining_ms(&self) -> Option<u64> {
        self.timer.map(|timer| match timer.clock {
            TimerClock::Running { deadline } => deadline.saturating_sub(self.last_now_ms),
            TimerClock::Frozen { remaining } => remaining,
        })
    }

    /// Counts the armed timer's arm, disarm, freeze and resume events (B-9).
    /// The host-facts image reads it (D-12), so that the countdown alone never
    /// re-sends `HostFacts`.
    pub(crate) fn timer_epoch(&self) -> u64 {
        self.timer_epoch
    }

    /// Pauses with `reason` and freezes the armed timer (B-9). The caller
    /// checked that the host is running.
    fn set_paused(&mut self, reason: PauseReason) {
        self.paused = Some(reason);
        let now = self.last_now_ms;
        if let Some(timer) = &mut self.timer {
            if let TimerClock::Running { deadline } = timer.clock {
                timer.clock = TimerClock::Frozen {
                    remaining: deadline.saturating_sub(now),
                };
                self.timer_epoch += 1;
            }
        }
    }

    /// Resumes a frozen timer from the last accepted `now_ms` (B-9).
    fn resume_timer(&mut self) {
        let now = self.last_now_ms;
        if let Some(timer) = &mut self.timer {
            if let TimerClock::Frozen { remaining } = timer.clock {
                timer.clock = TimerClock::Running {
                    deadline: now.saturating_add(remaining),
                };
                self.timer_epoch += 1;
            }
        }
    }

    fn disarm_timer(&mut self) {
        if self.timer.take().is_some() {
            self.timer_epoch += 1;
        }
    }

    /// Step 1 of the post-commit tail for an operation whose sim call
    /// committed `(before, after]` (S-3, A-1): auto-pause, then the timer.
    /// Infallible, so nothing can fail between the sim commit and the record.
    fn after_commit(&mut self, before: u64, after: u64) {
        self.auto_pause(before, after);
        self.observe_timer();
    }

    /// Auto-pause (B-5): the first journaled event, in order, that maps to a
    /// trigger whose toggle is on pauses a running host. The party is the
    /// union of every bound session's control list.
    fn auto_pause(&mut self, before: u64, after: u64) {
        if self.paused.is_some() || after <= before || self.settings.auto_pause.bits() == 0 {
            return;
        }
        let party: BTreeSet<EntityId> = self
            .sessions
            .values()
            .flat_map(|session| session.control.iter().copied())
            .collect();
        let mut cursor = before;
        while cursor < after {
            let Ok(page) = self.history.read_after(cursor, MAX_HISTORY_PAGE) else {
                return;
            };
            if page.is_empty() {
                return;
            }
            for envelope in &page {
                let trigger = match &envelope.payload {
                    HistoryEvent::RoundStarted { .. } => Some(AutoPauseTrigger::RoundStarted),
                    HistoryEvent::ModeChanged { .. } => Some(AutoPauseTrigger::ModeChanged),
                    HistoryEvent::OrderEnded { .. } => Some(AutoPauseTrigger::OrderEnded),
                    HistoryEvent::Died { entity } if party.contains(entity) => {
                        Some(AutoPauseTrigger::PartyMemberDied)
                    }
                    _ => None,
                };
                if let Some(trigger) = trigger {
                    if self.settings.auto_pause.get(trigger) {
                        self.set_paused(PauseReason::Auto(trigger));
                        return;
                    }
                }
            }
            cursor += page.len() as u64;
        }
    }

    /// Timer observation (B-7): disarms when the timer is off or no
    /// turn-based head exists; arms with the full length when no timer is
    /// armed or the armed head or round differs.
    fn observe_timer(&mut self) {
        let key = self.history.world().combat().and_then(|combat| {
            if combat.mode == EncounterMode::TurnBased {
                combat.active.map(|head| (head, combat.round))
            } else {
                None
            }
        });
        let (Some(length), Some((head, round))) = (self.settings.turn_timer_ms, key) else {
            self.disarm_timer();
            return;
        };
        if self
            .timer
            .is_some_and(|timer| timer.head == head && timer.round == round)
        {
            return;
        }
        let length = u64::from(length);
        let clock = if self.paused.is_some() {
            TimerClock::Frozen { remaining: length }
        } else {
            TimerClock::Running {
                deadline: self.last_now_ms.saturating_add(length),
            }
        };
        self.timer = Some(TurnTimer { head, round, clock });
        self.timer_epoch += 1;
    }

    /// Timer expiry (B-8), `advance` step 3: ends the armed head's turn as a
    /// [`HostOp::TurnTimer`] host action. Returns the head whose turn ended.
    fn expire_timer(&mut self, now_ms: u64) -> Option<EntityId> {
        let timer = self.timer?;
        let TimerClock::Running { deadline } = timer.clock else {
            return None;
        };
        if now_ms < deadline {
            return None;
        }
        let action = CombatAction::EndTurn { actor: timer.head };
        match self.run_host_action(HostOp::TurnTimer, &action) {
            Ok(_) => Some(timer.head),
            // No journal room: stay armed and retry on the next call.
            Err(HostError::CaptureFull) => None,
            Err(_) => {
                self.disarm_timer();
                None
            }
        }
    }

    /// Encodes the checkpoint (§7); fails with `PendingIngress` unless
    /// staged ingress is empty.
    pub fn save_checkpoint(&self) -> Result<Vec<u8>, CheckpointError> {
        crate::checkpoint::encode(self)
    }

    /// Idempotent synchronous fence: refuses every staged command as
    /// `SessionExpired` (FIFO, no execution, no sequence), then closes every
    /// binding and discards its queues, caches, and maps. Authority,
    /// captures, capture reads/acks, and save stay available.
    pub fn shutdown(&mut self) -> Vec<AdmissionResult> {
        if self.closed {
            return Vec::new();
        }
        let results = self
            .ingress
            .drain(..)
            .map(|staged| AdmissionResult {
                peer: staged.peer,
                seq: None,
                status: ReceiptStatus::Rejected(RejectionCode::SessionExpired),
                cached: false,
                retained_in_ingress: false,
            })
            .collect();
        self.ingress_bytes = 0;
        self.sessions.clear();
        self.graces.clear();
        self.egress_bytes = 0;
        self.closed = true;
        results
    }

    // -- reconnect grace (T025b) ----------------------------------------------

    /// G-2: store `proof` for a resumable session and return its ticket bytes.
    ///
    /// Precedence: [`Closed`](HostError::Closed), then
    /// [`UnknownPeer`](HostError::UnknownPeer) for no live session (a graced
    /// handle included), then [`NotResumable`](HostError::NotResumable) for a
    /// `bind_peer` session. The proof replaces any earlier one. An encode failure is `Invariant("resume ticket failed to encode")`.
    pub fn issue_resume_ticket(
        &mut self,
        peer: PeerHandle,
        proof: ResumeProof,
    ) -> Result<Vec<u8>, HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        let epoch = self
            .sessions
            .get(&peer)
            .ok_or(HostError::UnknownPeer)?
            .epoch;
        if !Self::resumable_kind(self.sessions.get(&peer).expect("checked above")) {
            return Err(HostError::NotResumable);
        }
        let ticket_proof = proof.clone();
        self.sessions.get_mut(&peer).expect("checked above").proof = Some(proof);
        codec_resume::encode_down(&ResumeDown::Ticket(ResumeTicket {
            epoch,
            proof: ticket_proof,
        }))
        .map_err(|_| HostError::Invariant("resume ticket failed to encode"))
    }

    /// G-3: hold `peer`'s disconnected session through its grace.
    ///
    /// Precedence: [`Closed`](HostError::Closed), then
    /// [`TimeRegression`](HostError::TimeRegression) (nothing changes), then
    /// the recorded `now_ms` and the sweep, then
    /// [`UnknownPeer`](HostError::UnknownPeer) for no live session, then
    /// [`NotResumable`](HostError::NotResumable) for a non-snapshot session or
    /// one with no stored proof. Commits by purging the peer's staged
    /// commands, discarding its delivery log exactly as `stage_snapshot`'s
    /// commit does, un-admitting a v4 session's unanswered lane-1 intents
    /// (`reset_lane1`, T155 H-3), and moving the session to the grace map
    /// with `deadline_ms = now_ms.saturating_add(POLICY_RECONNECT_GRACE_MS)`.
    /// Returns the grace deadline. Nothing else in the session changes.
    pub fn begin_grace(&mut self, peer: PeerHandle, now_ms: u64) -> Result<u64, HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        self.check_time(now_ms)?;
        self.last_now_ms = now_ms;
        self.sweep_graces(now_ms);
        if !self.sessions.contains_key(&peer) {
            return Err(HostError::UnknownPeer);
        }
        let resumable = {
            let session = self.sessions.get(&peer).expect("checked above");
            Self::resumable_kind(session) && session.proof.is_some()
        };
        if !resumable {
            return Err(HostError::NotResumable);
        }
        // Purge the peer's staged commands in place, releasing the host and
        // session ingress counters with no result and no sequence consumed.
        let mut kept = VecDeque::new();
        while let Some(staged) = self.ingress.pop_front() {
            if staged.peer == peer {
                self.ingress_bytes -= staged.bytes.len();
                if let Some(session) = self.sessions.get_mut(&peer) {
                    session.ingress_frames -= 1;
                    session.ingress_bytes -= staged.bytes.len();
                }
            } else {
                kept.push_back(staged);
            }
        }
        self.ingress = kept;
        // Discard the delivery log exactly as `stage_snapshot`'s commit does.
        {
            let session = self.sessions.get_mut(&peer).expect("checked above");
            self.egress_bytes -= session.log_bytes;
            session.log.clear();
            session.log_bytes = 0;
            session.delivered = session.next_ordinal - 1;
            reset_lane1(&mut self.egress_bytes, session);
        }
        let deadline_ms = now_ms.saturating_add(POLICY_RECONNECT_GRACE_MS);
        let session = self.sessions.remove(&peer).expect("checked above");
        self.graces.insert(
            peer,
            Grace {
                session,
                deadline_ms,
            },
        );
        Ok(deadline_ms)
    }

    /// G-5: `Some(deadline)` while `peer`'s grace is held (a past deadline
    /// included until a sweep), else `None` (`None` on a closed host).
    pub fn grace_deadline(&self, peer: PeerHandle) -> Option<u64> {
        if self.closed {
            return None;
        }
        self.graces.get(&peer).map(|grace| grace.deadline_ms)
    }

    /// G-6, G-7: decide one resume request, fencing and snapshotting on
    /// acceptance.
    ///
    /// Precedence: [`Closed`](HostError::Closed), then
    /// [`TimeRegression`](HostError::TimeRegression) (nothing changes), then
    /// the recorded `now_ms` and the sweep; every later refusal is
    /// `Ok(ResumeAnswer::Rejected(..))` with `request.epoch` and no state
    /// change but the recorded time and the sweep. In order: no live or
    /// graced session with `request.epoch` is `Denied`; no stored proof or a
    /// proof mismatch is `Denied`; `fence.check_request(request)` failing is
    /// `Denied`; planning the resume snapshot reading only is `Busy` on
    /// `QueueFull`, `Denied` on `CounterExhausted` and `Err` on `Invariant`;
    /// `fence.resolve` failing after a passed check is
    /// `Invariant("resume resolve after check")`. Commit (G-7) returns
    /// `Accepted`.
    pub fn resume_peer(
        &mut self,
        request: &ResumeRequest,
        now_ms: u64,
    ) -> Result<ResumeAnswer, HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        self.check_time(now_ms)?;
        self.last_now_ms = now_ms;
        self.sweep_graces(now_ms);
        let denied = |epoch: [u8; 16]| {
            Ok(ResumeAnswer::Rejected(ResumeRejected {
                epoch,
                reason: ResumeRejection::Denied,
            }))
        };
        // (4) Find the session by epoch, live or graced.
        let live = self
            .sessions
            .iter()
            .find(|(_, session)| session.epoch == request.epoch)
            .map(|(handle, _)| *handle);
        let graced = if live.is_none() {
            self.graces
                .iter()
                .find(|(_, grace)| grace.session.epoch == request.epoch)
                .map(|(handle, _)| *handle)
        } else {
            None
        };
        let (peer, is_graced) = match (live, graced) {
            (Some(peer), _) => (peer, false),
            (None, Some(peer)) => (peer, true),
            (None, None) => return denied(request.epoch),
        };
        // (5) Proof.
        let proof_ok = if is_graced {
            self.graces
                .get(&peer)
                .and_then(|grace| grace.session.proof.as_ref())
                .is_some_and(|stored| request.proof.ct_eq(stored.as_bytes()))
        } else {
            self.sessions
                .get(&peer)
                .and_then(|session| session.proof.as_ref())
                .is_some_and(|stored| request.proof.ct_eq(stored.as_bytes()))
        };
        if !proof_ok {
            return denied(request.epoch);
        }
        // (6) Fence check.
        let check = if is_graced {
            self.graces
                .get(&peer)
                .expect("found above")
                .session
                .fence
                .check_request(request)
        } else {
            self.sessions
                .get(&peer)
                .expect("found above")
                .fence
                .check_request(request)
        };
        if check.is_err() {
            return denied(request.epoch);
        }
        // (7) Plan the resume snapshot, reading only.
        let snapshot_v3 = if is_graced {
            self.graces
                .get(&peer)
                .expect("found above")
                .session
                .v3
                .is_some()
        } else {
            self.sessions.get(&peer).expect("found above").v3.is_some()
        };
        if snapshot_v3 {
            let stage = {
                let (session, grants) = if is_graced {
                    let grace = self.graces.get(&peer).expect("found above");
                    (&grace.session, grace.session.grants.clone())
                } else {
                    let session = self.sessions.get(&peer).expect("found above");
                    (session, session.grants.clone())
                };
                self.plan_stage(session, &grants, SnapshotCause::Resume)
            };
            let stage = match stage {
                Ok(stage) => stage,
                Err(HostError::QueueFull) => {
                    return Ok(ResumeAnswer::Rejected(ResumeRejected {
                        epoch: request.epoch,
                        reason: ResumeRejection::Busy,
                    }));
                }
                Err(HostError::CounterExhausted) => return denied(request.epoch),
                Err(error) => return Err(error),
            };
            let _ = stage;
        } else {
            match self.plan_resume_snapshot(peer, is_graced) {
                Ok(()) => {}
                Err(HostError::QueueFull) => {
                    return Ok(ResumeAnswer::Rejected(ResumeRejected {
                        epoch: request.epoch,
                        reason: ResumeRejection::Busy,
                    }));
                }
                Err(HostError::CounterExhausted) => return denied(request.epoch),
                Err(error) => return Err(error),
            }
        }
        // The retained ledger's per-lane progress: lane 0 finalized through
        // the last new sequence.
        let finalized_through = if is_graced {
            self.graces
                .get(&peer)
                .expect("found above")
                .session
                .next_new_seq
                .saturating_sub(1)
        } else {
            self.sessions
                .get(&peer)
                .expect("found above")
                .next_new_seq
                .saturating_sub(1)
        };
        let progress = vec![LaneProgress {
            lane: LANE_COMBAT,
            finalized_through,
        }];
        // (8) Resolve.
        let granted = {
            let fence = if is_graced {
                &mut self
                    .graces
                    .get_mut(&peer)
                    .expect("found above")
                    .session
                    .fence
            } else {
                &mut self.sessions.get_mut(&peer).expect("found above").fence
            };
            match fence.resolve(
                request,
                &ResumeDecision::Accept {
                    progress: progress.clone(),
                },
            ) {
                Ok(ResumeResult::Accepted(accepted)) => accepted.granted,
                Ok(ResumeResult::Rejected(_)) => {
                    return Err(HostError::Invariant("resume resolve after check"));
                }
                Err(_) => {
                    return Err(HostError::Invariant("resume resolve after check"));
                }
            }
        };
        // (9) Commit (G-7).
        if is_graced {
            let grace = self.graces.remove(&peer).expect("found above");
            self.sessions.insert(peer, grace.session);
        }
        // H-4: a live or a graced session alike holds no lane-1 slot, receipt
        // or sample after `Accepted`; the client resends its pending intents.
        reset_lane1(
            &mut self.egress_bytes,
            self.sessions.get_mut(&peer).expect("live above"),
        );
        let epoch = self.sessions.get(&peer).expect("live above").epoch;
        if snapshot_v3 {
            let stage = {
                let session = self.sessions.get(&peer).expect("live above");
                let grants = session.grants.clone();
                self.plan_stage(session, &grants, SnapshotCause::Resume)
                    .map_err(|_| HostError::Invariant("resume resolve after check"))?
            };
            let session = self.sessions.get_mut(&peer).expect("live above");
            commit_v3_stage(
                &mut self.egress_bytes,
                &self.egress_caps,
                session,
                stage,
                None,
            );
        } else {
            self.commit_resume_snapshot(peer)?;
        }
        Ok(ResumeAnswer::Accepted {
            peer,
            accepted: ResumeAccepted {
                epoch,
                granted,
                progress,
            },
        })
    }

    /// G-1 (H2): check one frame's connection fence before routing it.
    ///
    /// Precedence: [`Closed`](HostError::Closed), then
    /// [`UnknownPeer`](HostError::UnknownPeer) for no live session (a graced
    /// handle included), then [`SessionFenced`](HostError::SessionFenced)
    /// when the tag is not the session's current fence. `Ok(())` confirms
    /// the tag.
    pub fn check_frame(&mut self, peer: PeerHandle, tag: ConnectionFence) -> Result<(), HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        let session = self.sessions.get_mut(&peer).ok_or(HostError::UnknownPeer)?;
        session
            .fence
            .check_frame(tag)
            .map_err(|_| HostError::SessionFenced)
    }

    /// G-5: remove every grace with `deadline_ms <= now`. A removed session is
    /// gone as by `unbind_peer` (its handle and epoch retire for ever).
    fn sweep_graces(&mut self, now_ms: u64) {
        let expired: Vec<PeerHandle> = self
            .graces
            .iter()
            .filter(|(_, grace)| grace.deadline_ms <= now_ms)
            .map(|(handle, _)| *handle)
            .collect();
        for handle in expired {
            self.graces.remove(&handle);
        }
    }

    /// Whether a session kind can ever hold a grace: a live snapshot session
    /// (`bind_snapshot_peer`, `bind_v3_peer` or `bind_v4_peer`), never a
    /// `bind_peer` session.
    fn resumable_kind(session: &Session) -> bool {
        session.snapshot
    }

    /// G-6 step 7 for a lane-0 snapshot session: `stage_snapshot` steps 1–5
    /// reading only. `Ok(())` means the commit would succeed.
    fn plan_resume_snapshot(&self, peer: PeerHandle, is_graced: bool) -> Result<(), HostError> {
        let session = if is_graced {
            &self
                .graces
                .get(&peer)
                .ok_or(HostError::UnknownPeer)?
                .session
        } else {
            self.sessions.get(&peer).ok_or(HostError::UnknownPeer)?
        };
        if session.next_transfer == u64::MAX {
            return Err(HostError::CounterExhausted);
        }
        let transfer_id = session.next_transfer;
        let epoch = session.epoch;
        let cursor = session.next_event_seq - 1;
        let cancel: Option<Vec<u8>> = match session.in_flight {
            Some(old) => {
                let message = TransferDown::Cancel {
                    epoch,
                    transfer: TransferId::new(old).expect("in-flight id is nonzero"),
                    reason: SnapshotCause::Resume.cancel_reason(),
                };
                Some(
                    codec_transfer::encode_down(&message)
                        .map_err(|_| HostError::Invariant("snapshot transfer failed to encode"))?,
                )
            }
            None => None,
        };
        let view = PeerView {
            grants: &session.grants,
            map: &session.map,
        };
        let body = view.snapshot_body(self.history.world());
        let frames = codec_transfer::plan_transfer(
            epoch,
            TransferId::new(transfer_id).expect("nonzero by the step-1 check"),
            self.server_tick(),
            cursor,
            SNAPSHOT_SEGMENTS_PER_CHUNK,
            &body,
        )
        .map_err(|_| HostError::Invariant("snapshot transfer failed to encode"))?;
        let count = frames.len() + usize::from(cancel.is_some());
        let bytes: usize =
            frames.iter().map(Vec::len).sum::<usize>() + cancel.as_ref().map_or(0, Vec::len);
        let caps = self.egress_caps;
        let ordinal_room = (u64::MAX - 1).saturating_sub(session.next_ordinal);
        if count as u64 > ordinal_room {
            return Err(HostError::CounterExhausted);
        }
        if count + session.lane1_egress().0 > caps.per_peer_frames
            || bytes + session.lane1_egress().1 > caps.per_peer_bytes
            || self.egress_bytes - session.log_bytes + bytes > caps.host_bytes
        {
            return Err(HostError::QueueFull);
        }
        Ok(())
    }

    /// G-7 for a lane-0 snapshot session: `stage_snapshot`'s step 6 for the
    /// current grants, map and `next_net` with cause `Resume`.
    fn commit_resume_snapshot(&mut self, peer: PeerHandle) -> Result<(), HostError> {
        let (transfer_id, cancel, frames) = {
            let session = self.sessions.get(&peer).ok_or(HostError::UnknownPeer)?;
            if session.next_transfer == u64::MAX {
                return Err(HostError::Invariant("resume resolve after check"));
            }
            let transfer_id = session.next_transfer;
            let epoch = session.epoch;
            let cursor = session.next_event_seq - 1;
            let cancel: Option<Vec<u8>> =
                match session.in_flight {
                    Some(old) => {
                        let message = TransferDown::Cancel {
                            epoch,
                            transfer: TransferId::new(old).expect("in-flight id is nonzero"),
                            reason: SnapshotCause::Resume.cancel_reason(),
                        };
                        Some(codec_transfer::encode_down(&message).map_err(|_| {
                            HostError::Invariant("snapshot transfer failed to encode")
                        })?)
                    }
                    None => None,
                };
            let view = PeerView {
                grants: &session.grants,
                map: &session.map,
            };
            let body = view.snapshot_body(self.history.world());
            let frames = codec_transfer::plan_transfer(
                epoch,
                TransferId::new(transfer_id).expect("nonzero by the step-1 check"),
                self.server_tick(),
                cursor,
                SNAPSHOT_SEGMENTS_PER_CHUNK,
                &body,
            )
            .map_err(|_| HostError::Invariant("snapshot transfer failed to encode"))?;
            (transfer_id, cancel, frames)
        };
        let session = self.sessions.get_mut(&peer).expect("checked above");
        self.egress_bytes -= session.log_bytes;
        session.log.clear();
        session.log_bytes = 0;
        session.delivered = session.next_ordinal - 1;
        let mut entries = Vec::new();
        if let Some(cancel) = cancel {
            entries.push(LoggedFrame {
                ordinal: 0,
                event_seq: None,
                bytes: cancel,
            });
        }
        for bytes in frames {
            entries.push(LoggedFrame {
                ordinal: 0,
                event_seq: None,
                bytes,
            });
        }
        push_frames(&mut self.egress_bytes, session, entries)?;
        session.in_flight = Some(transfer_id);
        session.next_transfer += 1;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
