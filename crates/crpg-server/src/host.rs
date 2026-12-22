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
use crpg_net::codec::{self, CodecError};
use crpg_net::codec_resume;
use crpg_net::codec_transfer;
use crpg_net::codec_v2;
use crpg_net::codec_v3;
use crpg_net::codec_v4;
use crpg_net::facts_v3::{
    clock_op, host_facts_op, project_page, project_snapshot_v3, EncounterGrants, HostGrants,
    HostInput,
};
use crpg_net::interest::{EntityKey, InterestView};
use crpg_net::movement_v4;
use crpg_net::movement_v4::{MoveBody, MoveDown, MoveOutcome as MoveVerdict, MoveReceipt};
use crpg_net::positions_v4::{project_page_v4, project_samples, project_snapshot_v4, PositionView};
use crpg_net::projection_v2::{project_events, EventCandidate};
use crpg_net::projection_v3::{
    project_events as project_events_v3, EventCandidate as EventCandidateV3,
};
use crpg_net::projection_v4::{
    project_events as project_events_v4, EventCandidate as EventCandidateV4,
};
use crpg_net::protocol::{
    self, IntentBody, IntentFrame, NetId, ReceiptStatus, RejectionCode, LANE_COMBAT, MAX_DELTA_OPS,
    MAX_INTENT_FRAME_BYTES, MAX_VISIBLE_ENTITIES, POLICY_OBSERVED_TICK_WINDOW, POLICY_PROOF_PEERS,
    POLICY_RETRY_CACHE_BYTES_PER_PEER_LANE, POLICY_RETRY_CACHE_PER_PEER_LANE, SEQ_LAST,
};
use crpg_net::protocol_resume::{
    ConnectionFence, LaneProgress, ResumeAccepted, ResumeDown, ResumeProof, ResumeRejected,
    ResumeRejection, ResumeRequest, ResumeResult, ResumeTicket,
};
use crpg_net::protocol_transfer::{
    CancelReason, HealthFact, SnapshotBody, SnapshotEntity, TransferDown, TransferId, TransferUp,
    TurnFact,
};
use crpg_net::protocol_v2;
use crpg_net::protocol_v3::{
    AutoPauseToggles, AutoPauseTrigger, DeltaFrame as DeltaFrameV3, DeltaOp as DeltaOpV3,
    IntentBody as IntentBodyV3, IntentFrame as IntentFrameV3, PauseReason, PauseRights,
    ReceiptStatus as ReceiptV3, RejectionCode as CodeV3, POLICY_CLOCK_HEARTBEAT_TICKS,
};
use crpg_net::protocol_v4::{
    DeltaFrame as DeltaFrameV4, DeltaOp as DeltaOpV4, IntentBody as IntentBodyV4,
    IntentFrame as IntentFrameV4, Point, SessionEpoch,
};
use crpg_net::resume::{ResumeDecision, SessionFence};
use crpg_net::sim::{QueueCaps, RateCaps, TokenBucket};
use crpg_net::transfer_v3;
use crpg_sim::{
    history_hash, legal_actions, validate_action, validate_move, CombatAction, CombatError,
    EncounterMode, HistoryEnvelope, HistoryError, HistoryEvent, HistoryWorld, LegalActionsError,
    MoveError, MoveOutcome, MoveRoute, NavRevision, RouteTag, World, MAX_HISTORY_EVENTS,
    MAX_HISTORY_PAGE,
};

use crate::capture::{
    host_record_len, record_len, CaptureEntry, CapturedHealth, CapturedOutcome, CapturedRecord,
    CapturedTurn, CapturedView, HostOp, HostRecord, MAX_CAPTURE_BYTES, MAX_CAPTURE_PAGE,
    MAX_CAPTURE_RECORDS, MAX_CAPTURE_RECORD_BYTES, MAX_DELIVERY_BYTES_PER_COMMAND_PEER,
    MAX_DELIVERY_OPS_PER_COMMAND, MAX_HOST_RECORD_BYTES, MAX_HOST_RECORD_EVENTS,
    MAX_NEW_EVENTS_PER_COMMAND_RT,
};
use crate::checkpoint::{check_host_record, CheckpointError};
use crate::host_v3::{
    host_facts_image, key_of, net_mode, outbox_fits, read_world, sim_mode, Gate, OutboxEntry,
    PagePlan, Throttle, V3Session, V3Stage,
};
use crate::host_v4::{
    outbox_fits_v4, position_rows, MoveCacheEntry, MoveLane, MoveSlot, V4State,
    MAX_MOVE_RECEIPT_BYTES,
};
use crate::nav::{area_mesh, plan_route, HostNav, RouteRefusal};

mod ai;
pub use ai::{AiBudget, AiReport, AiStep, MVP_AI_BUDGET};
mod pages;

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

    /// Every action `peer` may currently request, in sim enumeration order
    /// and in `peer`'s replica ids (T047a, ADR-0033 §7).
    ///
    /// Empty without an active encounter, and when the active head is not
    /// this session's to control or disclose. Options are advisory and confer
    /// no authorization: execution revalidates epoch, sequence and state.
    pub fn legal_intents(&self, peer: PeerHandle) -> Result<Vec<LegalIntent>, HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        let session = self.sessions.get(&peer).ok_or(HostError::UnknownPeer)?;
        let Some(active) = self
            .history
            .world()
            .combat()
            .and_then(|combat| combat.active)
        else {
            return Ok(Vec::new());
        };
        if session.control.binary_search(&active).is_err() {
            return Ok(Vec::new());
        }
        let world = self.history.world();
        let net_of = |entity: EntityId| match &session.v3 {
            Some(v3) => v3.view.net_id(key_of(world, entity)),
            None => session.map.get(&entity).copied(),
        };
        let Some(actor_net) = net_of(active) else {
            return Ok(Vec::new());
        };
        let eligible = lookup(&session.grants, active)
            .is_some_and(|grant| grant.present && grant.action_actor);
        if !eligible {
            return Ok(Vec::new());
        }
        match legal_actions(self.history.world(), active) {
            Ok(list) => Ok(list
                .iter()
                .filter_map(|action| {
                    legal_body(&session.grants, &net_of, action).map(|body| LegalIntent {
                        actor: actor_net,
                        body,
                    })
                })
                .collect()),
            Err(LegalActionsError::Actor(_)) => Ok(Vec::new()),
            Err(LegalActionsError::TooManyOptions { .. }) => {
                Err(HostError::Invariant("legal options exceed their bound"))
            }
        }
    }

    /// Every real-time order `peer` may give now, in its replica ids (S-5).
    /// Empty outside a live real-time fight. Options confer no authorization.
    pub fn legal_orders(&self, peer: PeerHandle) -> Result<Vec<LegalIntent>, HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        let session = self.sessions.get(&peer).ok_or(HostError::UnknownPeer)?;
        let world = self.history.world();
        let Some(combat) = world.combat() else {
            return Ok(Vec::new());
        };
        let Some(clock) = combat.clock else {
            return Ok(Vec::new());
        };
        if combat.mode != EncounterMode::RealTime
            || clock.elapsed >= crpg_sim::RT_CLOCK_MAX
            || !crpg_sim::fight_is_live(world)
        {
            return Ok(Vec::new());
        }
        let net_of = |entity: EntityId| match &session.v3 {
            Some(v3) => v3.view.net_id(key_of(world, entity)),
            None => session.map.get(&entity).copied(),
        };
        let mut orders = Vec::new();
        for &entity in &session.control {
            let live = world
                .combatants()
                .get(entity)
                .is_some_and(|state| !state.dead());
            if !live {
                continue;
            }
            let Some(actor_net) = net_of(entity) else {
                continue;
            };
            let eligible = lookup(&session.grants, entity)
                .is_some_and(|grant| grant.present && grant.action_actor);
            if !eligible {
                continue;
            }
            match legal_actions(world, entity) {
                Ok(list) => orders.extend(list.iter().filter_map(|action| {
                    legal_body(&session.grants, &net_of, action).map(|body| LegalIntent {
                        actor: actor_net,
                        body,
                    })
                })),
                Err(LegalActionsError::Actor(_)) => {}
                Err(LegalActionsError::TooManyOptions { .. }) => {
                    return Err(HostError::Invariant("legal options exceed their bound"));
                }
            }
        }
        Ok(orders)
    }

    /// Every out-of-reach real-time strike `peer` may order now, in its
    /// replica ids (T166b B-1). Options confer no authorization.
    ///
    /// Empty unless the session is v4, a navmesh is bound, the encounter is a
    /// real-time fight with its clock below [`crpg_sim::RT_CLOCK_MAX`] and the
    /// fight is live. Each entry is the ordinary `DeclareAction` of a walk-up
    /// strike ([`ApproachIntent`]).
    pub fn approach_orders(&self, peer: PeerHandle) -> Result<Vec<LegalIntent>, HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        let session = self.sessions.get(&peer).ok_or(HostError::UnknownPeer)?;
        let v4 = session
            .v3
            .as_ref()
            .is_some_and(|session| session.v4.is_some());
        if !v4 || self.nav.is_none() {
            return Ok(Vec::new());
        }
        let world = self.history.world();
        let Some(combat) = world.combat() else {
            return Ok(Vec::new());
        };
        let Some(clock) = combat.clock else {
            return Ok(Vec::new());
        };
        if combat.mode != EncounterMode::RealTime
            || clock.elapsed >= crpg_sim::RT_CLOCK_MAX
            || !crpg_sim::fight_is_live(world)
        {
            return Ok(Vec::new());
        }
        let net_of = |entity: EntityId| match &session.v3 {
            Some(v3) => v3.view.net_id(key_of(world, entity)),
            None => session.map.get(&entity).copied(),
        };
        let mut abilities: Vec<Ulid> = combat
            .definition
            .abilities
            .iter()
            .map(|entry| entry.ability)
            .collect();
        abilities.sort_unstable();
        abilities.dedup();
        let mut targets: Vec<EntityId> = world.combatants().iter().map(|(id, _)| id).collect();
        targets.sort_unstable();
        let mut orders = Vec::new();
        for &entity in &session.control {
            let live = world
                .combatants()
                .get(entity)
                .is_some_and(|state| !state.dead());
            if !live {
                continue;
            }
            let Some(actor_net) = net_of(entity) else {
                continue;
            };
            let eligible = lookup(&session.grants, entity)
                .is_some_and(|grant| grant.present && grant.action_actor);
            if !eligible {
                continue;
            }
            for &ability in &abilities {
                for &target in &targets {
                    let action = CombatAction::UseAbility {
                        actor: entity,
                        ability,
                        target,
                    };
                    if !approachable(world, &action) {
                        continue;
                    }
                    let Some(body) = legal_body(&session.grants, &net_of, &action) else {
                        continue;
                    };
                    if orders.len() == crpg_sim::MAX_LEGAL_ACTIONS {
                        return Err(HostError::Invariant("approach options exceed their bound"));
                    }
                    orders.push(LegalIntent {
                        actor: actor_net,
                        body,
                    });
                }
            }
        }
        Ok(orders)
    }

    /// Every out-of-reach strike the turn head `peer` controls may walk to
    /// this turn, in its replica ids (T166e E-1). Options confer no
    /// authorization.
    ///
    /// Empty unless the session is v4, a navmesh is bound, the encounter is
    /// turn-based with an active head that this session controls, maps and may
    /// act with. Each entry is the ordinary `DeclareAction` of a walk-up
    /// strike: one admitted `DeclareMove` to the walk's point, then the strike
    /// as a host action once it is legal.
    pub fn approach_intents(&self, peer: PeerHandle) -> Result<Vec<LegalIntent>, HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        let session = self.sessions.get(&peer).ok_or(HostError::UnknownPeer)?;
        let v4 = session
            .v3
            .as_ref()
            .is_some_and(|session| session.v4.is_some());
        if !v4 || self.nav.is_none() {
            return Ok(Vec::new());
        }
        let world = self.history.world();
        let Some(combat) = world.combat() else {
            return Ok(Vec::new());
        };
        if combat.mode != EncounterMode::TurnBased {
            return Ok(Vec::new());
        }
        let Some(head) = combat.active else {
            return Ok(Vec::new());
        };
        if session.control.binary_search(&head).is_err() {
            return Ok(Vec::new());
        }
        let net_of = |entity: EntityId| match &session.v3 {
            Some(v3) => v3.view.net_id(key_of(world, entity)),
            None => session.map.get(&entity).copied(),
        };
        let Some(actor_net) = net_of(head) else {
            return Ok(Vec::new());
        };
        let eligible =
            lookup(&session.grants, head).is_some_and(|grant| grant.present && grant.action_actor);
        if !eligible {
            return Ok(Vec::new());
        }
        let mut abilities: Vec<Ulid> = combat
            .definition
            .abilities
            .iter()
            .map(|entry| entry.ability)
            .collect();
        abilities.sort_unstable();
        abilities.dedup();
        let mut targets: Vec<EntityId> = world.combatants().iter().map(|(id, _)| id).collect();
        targets.sort_unstable();
        let mut intents = Vec::new();
        for &ability in &abilities {
            for &target in &targets {
                let action = CombatAction::UseAbility {
                    actor: head,
                    ability,
                    target,
                };
                if self.turn_approach(&action).is_none() {
                    continue;
                }
                let Some(body) = legal_body(&session.grants, &net_of, &action) else {
                    continue;
                };
                if intents.len() == crpg_sim::MAX_LEGAL_ACTIONS {
                    return Err(HostError::Invariant("approach options exceed their bound"));
                }
                intents.push(LegalIntent {
                    actor: actor_net,
                    body,
                });
            }
        }
        Ok(intents)
    }

    /// E-2 (T166e): where a turn-based walk-up strike would move `action`'s
    /// actor, if it may walk there at all. It reads only; the caller checks
    /// the session, the mode and the mesh.
    fn turn_approach(&self, action: &CombatAction) -> Option<[Fx16_16; 3]> {
        if !approachable(self.history.world(), action) {
            return None;
        }
        let CombatAction::UseAbility {
            actor,
            ability,
            target,
        } = *action
        else {
            return None;
        };
        crpg_ai::approach_destination(
            self.history.world(),
            actor,
            ability,
            target,
            self.nav.as_ref().map(|nav| &nav.mesh),
        )
    }

    /// The approach `actor` is carrying out, if any (T166b B-6). Host state:
    /// never saved, empty after a restore.
    pub fn approach(&self, actor: EntityId) -> Option<ApproachIntent> {
        if self.closed {
            return None;
        }
        self.approaches.get(&actor).map(|entry| ApproachIntent {
            ability: entry.ability,
            target: entry.target,
        })
    }

    /// The replica id this session's last map installation minted for
    /// `entity`, or `None` when it was not granted, present and live then
    /// (T047a, ADR-0033 §7). The map is a snapshot, not a liveness query.
    pub fn replica_id(
        &self,
        peer: PeerHandle,
        entity: EntityId,
    ) -> Result<Option<NetId>, HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        let session = self.sessions.get(&peer).ok_or(HostError::UnknownPeer)?;
        if let Some(v3) = &session.v3 {
            return Ok(v3.view.net_id(key_of(self.history.world(), entity)));
        }
        Ok(session.map.get(&entity).copied())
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

    // -- bindings -----------------------------------------------------------

    /// Binds one already-authenticated peer with its control and disclosure
    /// facts, staging its first permitted state from delivery seq 1.
    pub fn bind_peer(
        &mut self,
        control: ControlGrant,
        grants: DisclosureGrants,
        now_ms: u64,
    ) -> Result<PeerHandle, HostError> {
        self.bind(control, grants, now_ms, false)
    }

    /// As [`bind_peer`](Self::bind_peer) (same precedence, errors and first
    /// delivery), but the session is a snapshot session (S§6.1): its delivery
    /// channel also carries the `0x81` transfer subprotocol in one total order
    /// with lane-0 frames.
    pub fn bind_snapshot_peer(
        &mut self,
        control: ControlGrant,
        grants: DisclosureGrants,
        now_ms: u64,
    ) -> Result<PeerHandle, HostError> {
        self.bind(control, grants, now_ms, true)
    }

    fn bind(
        &mut self,
        control: ControlGrant,
        grants: DisclosureGrants,
        now_ms: u64,
        snapshot: bool,
    ) -> Result<PeerHandle, HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        self.check_time(now_ms)?;
        let control = normalize_control(control)?;
        let grants = normalize_grants(grants)?;
        self.sweep_graces(now_ms);
        if self.sessions.len() + self.graces.len() >= MAX_PEERS {
            return Err(HostError::ServerBusy);
        }
        if self.next_handle == u64::MAX {
            return Err(HostError::CounterExhausted);
        }
        let handle = PeerHandle(self.next_handle);
        let epoch = self.session_epoch(handle);
        let (map, next_net) = plan_map(&BTreeMap::new(), 1, &grants, self.history.world())?;
        let mut session = self.blank_session(epoch, control, grants, snapshot);
        session.install_map(map, next_net);
        let frames = self.state_frames(&session)?;
        if !self.room(&session, &frames) {
            return Err(HostError::QueueFull);
        }
        push_frames(&mut self.egress_bytes, &mut session, frames)?;
        self.sessions.insert(handle, session);
        self.next_handle += 1;
        self.last_now_ms = now_ms;
        Ok(handle)
    }

    /// The epoch of `handle`: `incarnation` LE bytes then handle LE bytes.
    fn session_epoch(&self, handle: PeerHandle) -> [u8; 16] {
        let mut epoch = [0u8; 16];
        epoch[..8].copy_from_slice(&self.config.incarnation.to_le_bytes());
        epoch[8..].copy_from_slice(&handle.0.to_le_bytes());
        epoch
    }

    /// A session with nothing mapped, nothing logged and full rate budgets.
    fn blank_session(
        &self,
        epoch: [u8; 16],
        control: Vec<EntityId>,
        grants: DisclosureGrants,
        snapshot: bool,
    ) -> Session {
        Session {
            epoch,
            fence: SessionFence::new(epoch),
            proof: None,
            control,
            grants,
            map: BTreeMap::new(),
            reverse: BTreeMap::new(),
            next_net: 1,
            next_new_seq: protocol::SEQ_FIRST,
            cache: VecDeque::new(),
            cache_bytes: 0,
            intent_frames: TokenBucket::new(
                u64::from(self.rates.burst_frames),
                u64::from(self.rates.frames_per_sec),
            ),
            intent_bytes: TokenBucket::new(
                u64::from(self.rates.burst_bytes),
                u64::from(self.rates.bytes_per_sec),
            ),
            fail_frames: TokenBucket::new(
                u64::from(self.rates.burst_fail),
                u64::from(self.rates.fail_per_sec),
            ),
            fail_bytes: TokenBucket::new(
                u64::from(self.rates.burst_fail_bytes),
                u64::from(self.rates.fail_bytes_per_sec),
            ),
            ingress_frames: 0,
            ingress_bytes: 0,
            log: VecDeque::new(),
            log_bytes: 0,
            next_event_seq: 1,
            delivered: 0,
            generation: 0,
            resync_pending: false,
            snapshot,
            next_ordinal: 1,
            next_transfer: 1,
            in_flight: None,
            v3: None,
        }
    }

    /// Binds a protocol v3 session (T141c, C-1): always a snapshot session,
    /// whatever `HostConfig.protocol` says, with its first delivery a `0x82`
    /// transfer 1 at cursor 0 followed by one `[Clock, HostFacts]` delta.
    ///
    /// Precedence: [`Closed`](HostError::Closed),
    /// [`TimeRegression`](HostError::TimeRegression),
    /// [`InvalidControl`](HostError::InvalidControl), then
    /// [`InvalidGrants`](HostError::InvalidGrants) (the disclosure grants,
    /// then the fact grants), [`ServerBusy`](HostError::ServerBusy) and
    /// [`CounterExhausted`](HostError::CounterExhausted). It never returns
    /// [`QueueFull`](HostError::QueueFull): the staged plan waits in a paced
    /// outbox instead of needing egress room.
    pub fn bind_v3_peer(
        &mut self,
        control: ControlGrant,
        grants: DisclosureGrants,
        facts: FactGrants,
        rights: PauseRights,
        now_ms: u64,
    ) -> Result<PeerHandle, HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        self.check_time(now_ms)?;
        let control = normalize_control(control)?;
        let grants = normalize_grants(grants)?;
        let facts = normalize_fact_grants(facts)?;
        self.sweep_graces(now_ms);
        if self.sessions.len() + self.graces.len() >= MAX_PEERS {
            return Err(HostError::ServerBusy);
        }
        if self.next_handle == u64::MAX {
            return Err(HostError::CounterExhausted);
        }
        let handle = PeerHandle(self.next_handle);
        let epoch = self.session_epoch(handle);
        let mut session = self.blank_session(epoch, control, grants, true);
        session.v3 = Some(Box::new(V3Session::new(epoch, facts, rights)));
        let stage = self.plan_stage(&session, &session.grants, SnapshotCause::Resync)?;
        commit_v3_stage(
            &mut self.egress_bytes,
            &self.egress_caps,
            &mut session,
            stage,
            None,
        );
        self.sessions.insert(handle, session);
        self.next_handle += 1;
        self.last_now_ms = now_ms;
        Ok(handle)
    }

    /// Binds a protocol v4 session (T037b B-1): [`bind_v3_peer`](Self::bind_v3_peer)
    /// with lane-0 version 4 (the v4 codec) and lane 1, plus the session's
    /// position state. The same precedence and errors; its first delivery is
    /// the `0x82` transfer followed by the anchoring page.
    pub fn bind_v4_peer(
        &mut self,
        control: ControlGrant,
        grants: DisclosureGrants,
        facts: FactGrants,
        rights: PauseRights,
        now_ms: u64,
    ) -> Result<PeerHandle, HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        self.check_time(now_ms)?;
        let control = normalize_control(control)?;
        let grants = normalize_grants(grants)?;
        let facts = normalize_fact_grants(facts)?;
        self.sweep_graces(now_ms);
        if self.sessions.len() + self.graces.len() >= MAX_PEERS {
            return Err(HostError::ServerBusy);
        }
        if self.next_handle == u64::MAX {
            return Err(HostError::CounterExhausted);
        }
        let handle = PeerHandle(self.next_handle);
        let epoch = self.session_epoch(handle);
        let mut session = self.blank_session(epoch, control, grants, true);
        let mut v3 = V3Session::new(epoch, facts, rights);
        v3.v4 = Some(Box::new(V4State {
            positions: PositionView::new(SessionEpoch(epoch)),
            withheld: Vec::new(),
            samples: VecDeque::new(),
            lane: MoveLane::new(),
        }));
        session.v3 = Some(Box::new(v3));
        let stage = self.plan_stage(&session, &session.grants, SnapshotCause::Resync)?;
        commit_v3_stage(
            &mut self.egress_bytes,
            &self.egress_caps,
            &mut session,
            stage,
            None,
        );
        self.sessions.insert(handle, session);
        self.next_handle += 1;
        self.last_now_ms = now_ms;
        Ok(handle)
    }

    /// Replaces the entities whose position `peer` is not told (T037b B-8).
    ///
    /// Precedence: [`Closed`](HostError::Closed),
    /// [`UnknownPeer`](HostError::UnknownPeer),
    /// [`NotV4Peer`](HostError::NotV4Peer), then
    /// [`InvalidGrants`](HostError::InvalidGrants) for more than
    /// [`MAX_GRANT_IDENTITIES`] entries or a duplicate; the list is stored
    /// sorted and published to that session alone. An unchanged list publishes
    /// a page with no ops (no frame).
    pub fn set_position_withheld(
        &mut self,
        peer: PeerHandle,
        entities: Vec<EntityId>,
    ) -> Result<(), HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        let session = self.sessions.get(&peer).ok_or(HostError::UnknownPeer)?;
        if !session
            .v3
            .as_ref()
            .is_some_and(|session| session.v4.is_some())
        {
            return Err(HostError::NotV4Peer);
        }
        let mut entities = entities;
        if entities.len() > MAX_GRANT_IDENTITIES {
            return Err(HostError::InvalidGrants);
        }
        entities.sort();
        if entities.windows(2).any(|pair| pair[0] == pair[1]) {
            return Err(HostError::InvalidGrants);
        }
        let Some(blob) = self
            .sessions
            .get_mut(&peer)
            .and_then(|session| session.v3.as_mut())
            .and_then(|session| session.v4.as_mut())
        else {
            return Err(HostError::NotV4Peer);
        };
        blob.withheld = entities;
        self.publish_v3(Some(peer), &[]);
        Ok(())
    }

    /// The wire version byte of `peer`'s session: `1`, `2`, `3` or `4`. Not
    /// checked against shutdown: a closed host has no sessions, so it is
    /// [`UnknownPeer`](HostError::UnknownPeer).
    pub fn session_wire(&self, peer: PeerHandle) -> Result<u8, HostError> {
        let session = self.sessions.get(&peer).ok_or(HostError::UnknownPeer)?;
        Ok(if session.v3.as_ref().is_some_and(|v3| v3.v4.is_some()) {
            4
        } else if session.v3.is_some() {
            3
        } else {
            self.config.protocol.as_u8()
        })
    }

    /// Replaces a v3 session's fact grants (C-4) and publishes the change to
    /// that session alone (D-11). Precedence: [`Closed`](HostError::Closed),
    /// [`UnknownPeer`](HostError::UnknownPeer),
    /// [`NotV3Peer`](HostError::NotV3Peer), then
    /// [`InvalidGrants`](HostError::InvalidGrants).
    pub fn set_fact_grants(
        &mut self,
        peer: PeerHandle,
        facts: FactGrants,
    ) -> Result<(), HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        let session = self.sessions.get_mut(&peer).ok_or(HostError::UnknownPeer)?;
        let v3 = session.v3.as_mut().ok_or(HostError::NotV3Peer)?;
        v3.fact_grants = normalize_fact_grants(facts)?;
        self.publish_v3(Some(peer), &[]);
        Ok(())
    }

    /// Replaces a v3 session's own pause rights (C-4) and publishes them to
    /// that session alone (D-11); same precedence as
    /// [`set_fact_grants`](Self::set_fact_grants) minus the grant check.
    pub fn set_pause_rights(
        &mut self,
        peer: PeerHandle,
        rights: PauseRights,
    ) -> Result<(), HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        let session = self.sessions.get_mut(&peer).ok_or(HostError::UnknownPeer)?;
        session.v3.as_mut().ok_or(HostError::NotV3Peer)?.rights = rights;
        self.publish_v3(Some(peer), &[]);
        Ok(())
    }

    /// A v3 session's own pause rights. Not checked against shutdown (a
    /// closed host has no sessions): [`UnknownPeer`](HostError::UnknownPeer),
    /// then [`NotV3Peer`](HostError::NotV3Peer).
    pub fn pause_rights(&self, peer: PeerHandle) -> Result<PauseRights, HostError> {
        let session = self.sessions.get(&peer).ok_or(HostError::UnknownPeer)?;
        Ok(session.v3.as_ref().ok_or(HostError::NotV3Peer)?.rights)
    }

    /// Closes one binding (its handle and epoch retire forever) and discards
    /// its delivery log, cache, and map. Commands it already staged are
    /// refused as `SessionExpired` by the next pump, never executed. Unknown
    /// handles are a no-op. On a graced handle it drops the grace (G-12).
    pub fn unbind_peer(&mut self, peer: PeerHandle) {
        // A graced session holds no egress (its log was released when the
        // grace started), so dropping it changes no ledger.
        self.graces.remove(&peer);
        self.fence(peer);
    }

    fn fence(&mut self, peer: PeerHandle) {
        if let Some(session) = self.sessions.remove(&peer) {
            // A fence releases the session's lane-1 egress with it (C-7).
            let (_, lane1_bytes) = session.lane1_egress();
            self.egress_bytes -= session.log_bytes + lane1_bytes;
        }
    }

    /// Replaces a peer's disclosure grants.
    ///
    /// Narrowing (removing an entity, clearing any flag, removing an
    /// ability/encounter, clearing a global) discards the unacknowledged
    /// delivery log, restarts delivery at seq 1 with a fresh filtered state,
    /// and returns [`GrantUpdate::RebindRequired`]; if that state has no
    /// room it returns [`HostError::QueueFull`] with the new grants installed
    /// and the reset pending (staged by a later
    /// [`take_delivery`](Self::take_delivery)). Purely widening changes stage
    /// the newly permitted state and return [`GrantUpdate::Unchanged`]; with
    /// no room they fail with `QueueFull` and change nothing.
    ///
    /// Narrowing a *snapshot* session instead follows S§8: the unacknowledged
    /// entries are discarded and a snapshot transfer is staged under the new
    /// grants and map, returning [`GrantUpdate::SnapshotStaged`] with no reset
    /// of `event_seq`, ordinals or the transfer ledger (an S§7 failure changes
    /// nothing, grants included).
    pub fn set_grants(
        &mut self,
        peer: PeerHandle,
        grants: DisclosureGrants,
    ) -> Result<GrantUpdate, HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        if self
            .sessions
            .get(&peer)
            .ok_or(HostError::UnknownPeer)?
            .v3
            .is_some()
        {
            return self.set_v3_grants(peer, grants);
        }
        let (grants, map, next_net, narrowing, snapshot) = {
            let session = self.sessions.get(&peer).ok_or(HostError::UnknownPeer)?;
            let grants = normalize_grants(grants)?;
            let (map, next_net) = plan_map(
                &session.map,
                session.next_net,
                &grants,
                self.history.world(),
            )?;
            let narrowing = is_narrowing(&session.grants, &grants);
            let snapshot = session.snapshot;
            (grants, map, next_net, narrowing, snapshot)
        };
        if narrowing {
            if snapshot {
                self.stage_snapshot(peer, grants, map, next_net, SnapshotCause::Narrowed)?;
                return Ok(GrantUpdate::SnapshotStaged);
            }
            let session = self.sessions.get_mut(&peer).expect("checked above");
            session.grants = grants;
            session.install_map(map, next_net);
            self.egress_bytes -= session.log_bytes;
            session.log.clear();
            session.log_bytes = 0;
            session.generation += 1;
            session.next_event_seq = 1;
            session.next_ordinal = 1;
            session.delivered = 0;
            session.resync_pending = true;
            self.try_resync(peer)?;
            return Ok(GrantUpdate::RebindRequired);
        }
        let session = self.sessions.get(&peer).expect("checked above");
        let ops = if session.resync_pending {
            Vec::new()
        } else {
            let old = session.view();
            let new = PeerView {
                grants: &grants,
                map: &map,
            };
            widening_ops(self.history.world(), &old, &new)
        };
        let frames = self.chunk_frames(session, &ops)?;
        if !self.room(session, &frames) {
            return Err(HostError::QueueFull);
        }
        let session = self.sessions.get_mut(&peer).expect("checked above");
        session.grants = grants;
        session.install_map(map, next_net);
        push_frames(&mut self.egress_bytes, session, frames)?;
        Ok(GrantUpdate::Unchanged)
    }

    /// [`set_grants`](Self::set_grants) on a v3 session (C-8): the same
    /// precedence, minus the v2 id map, which a v3 session does not keep. A
    /// narrowing stages a fresh `0x82` snapshot (`Aborted`) under the new
    /// grants and changes nothing if the staging fails; anything else stores
    /// the grants, publishes the widening to that session (D-11) and returns
    /// `Unchanged`.
    fn set_v3_grants(
        &mut self,
        peer: PeerHandle,
        grants: DisclosureGrants,
    ) -> Result<GrantUpdate, HostError> {
        let grants = normalize_grants(grants)?;
        let session = self.sessions.get(&peer).ok_or(HostError::UnknownPeer)?;
        if !is_narrowing(&session.grants, &grants) {
            self.sessions.get_mut(&peer).expect("checked above").grants = grants;
            self.publish_v3(Some(peer), &[]);
            return Ok(GrantUpdate::Unchanged);
        }
        let stage = self.plan_stage(session, &grants, SnapshotCause::Narrowed)?;
        let session = self.sessions.get_mut(&peer).expect("checked above");
        commit_v3_stage(
            &mut self.egress_bytes,
            &self.egress_caps,
            session,
            stage,
            Some(grants),
        );
        Ok(GrantUpdate::SnapshotStaged)
    }

    /// Replaces a peer's control grant; affects future admission only and
    /// never resynchronizes delivery.
    pub fn set_control(
        &mut self,
        peer: PeerHandle,
        control: ControlGrant,
    ) -> Result<(), HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        if !self.sessions.contains_key(&peer) {
            return Err(HostError::UnknownPeer);
        }
        let control = normalize_control(control)?;
        self.sessions.get_mut(&peer).expect("checked above").control = control;
        // The `order` fact follows control (Reading 9): a v3 session is told.
        self.publish_v3(Some(peer), &[]);
        Ok(())
    }

    // -- ingress and admission ---------------------------------------------

    /// Byte-level admission: host open, time monotonic, peer bound, intent
    /// rate budgets, frame cap, then per-peer and host ingress room. Never
    /// decodes and never consumes lane sequence.
    pub fn ingest(
        &mut self,
        peer: PeerHandle,
        bytes: &[u8],
        now_ms: u64,
    ) -> Result<IngestDisposition, HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        self.check_time(now_ms)?;
        self.last_now_ms = now_ms;
        let refuse = |code| {
            Ok(IngestDisposition::Refused {
                status: ReceiptStatus::Rejected(code),
            })
        };
        let Some(session) = self.sessions.get_mut(&peer) else {
            return refuse(RejectionCode::Unauthenticated);
        };
        // Both budgets deduct per attempt, retries and invalid attempts
        // included, so neither short-circuits the other.
        let frames_ok = session.intent_frames.consume(now_ms, 1);
        let bytes_ok = session.intent_bytes.consume(now_ms, bytes.len() as u64);
        if !frames_ok || !bytes_ok {
            return refuse(RejectionCode::RateLimited);
        }
        if bytes.len() > MAX_INTENT_FRAME_BYTES {
            return refuse(RejectionCode::FrameTooLarge);
        }
        let caps = self.ingress_caps;
        if session.ingress_frames + 1 > caps.per_peer_frames
            || session.ingress_bytes + bytes.len() > caps.per_peer_bytes
            || self.ingress.len() + 1 > caps.host_frames
            || self.ingress_bytes + bytes.len() > caps.host_bytes
        {
            return refuse(RejectionCode::QueueFull);
        }
        session.ingress_frames += 1;
        session.ingress_bytes += bytes.len();
        self.ingress_bytes += bytes.len();
        self.ingress.push_back(StagedCommand {
            peer,
            bytes: bytes.to_vec(),
        });
        Ok(IngestDisposition::Staged)
    }

    /// Drains staged commands FIFO through the §3 pipeline, stopping at the
    /// first head whose reservation fails (it stays staged). After shutdown
    /// returns an empty summary.
    pub fn pump(&mut self, now_ms: u64) -> Result<PumpSummary, HostError> {
        let mut summary = PumpSummary::empty();
        if self.closed {
            return Ok(summary);
        }
        self.check_time(now_ms)?;
        self.last_now_ms = now_ms;
        self.sweep_graces(now_ms);
        while let Some(staged) = self.ingress.pop_front() {
            self.release_ingress(&staged);
            match self.admit(&staged, now_ms)? {
                Step::Removed { result, dropped } => {
                    summary.admitted += 1;
                    match result.status {
                        ReceiptStatus::Applied => summary.applied += 1,
                        ReceiptStatus::Rejected(_) => summary.rejected += 1,
                    }
                    if dropped {
                        summary.dropped_replies += 1;
                    }
                    summary.results.push(result);
                }
                Step::Blocked => {
                    let seq = self
                        .decode(staged.peer, &staged.bytes)
                        .ok()
                        .map(|frame| frame.seq);
                    summary.backpressured = 1;
                    summary.results.push(AdmissionResult {
                        peer: staged.peer,
                        seq,
                        status: ReceiptStatus::Rejected(RejectionCode::QueueFull),
                        cached: false,
                        retained_in_ingress: true,
                    });
                    self.restage_front(staged);
                    break;
                }
            }
        }
        Ok(summary)
    }

    fn release_ingress(&mut self, staged: &StagedCommand) {
        self.ingress_bytes -= staged.bytes.len();
        if let Some(session) = self.sessions.get_mut(&staged.peer) {
            session.ingress_frames -= 1;
            session.ingress_bytes -= staged.bytes.len();
        }
    }

    fn restage_front(&mut self, staged: StagedCommand) {
        self.ingress_bytes += staged.bytes.len();
        if let Some(session) = self.sessions.get_mut(&staged.peer) {
            session.ingress_frames += 1;
            session.ingress_bytes += staged.bytes.len();
        }
        self.ingress.push_front(staged);
    }

    /// Decodes with the session's codec: v4 for a session bound with
    /// `bind_v4_peer`, v3 for `bind_v3_peer`, else the host-wide v1/v2
    /// (T141d D-1, T037b B-2). A peer with no session decodes with the
    /// host-wide codec (and is then `SessionExpired`).
    fn decode(&self, peer: PeerHandle, bytes: &[u8]) -> Result<Frame, CodecError> {
        if let Some(session) = self.sessions.get(&peer) {
            if let Some(v3) = session.v3.as_ref() {
                if v3.v4.is_some() {
                    let frame = codec_v4::decode_intent(bytes)?;
                    return Ok(Frame {
                        epoch: frame.epoch,
                        seq: frame.seq,
                        observed_tick: frame.observed_tick,
                        actor: frame.actor,
                        body: frame.body,
                    });
                }
                let frame = codec_v3::decode_intent(bytes)?;
                return Ok(Frame {
                    epoch: frame.epoch,
                    seq: frame.seq,
                    observed_tick: frame.observed_tick,
                    actor: frame.actor,
                    body: frame.body.into(),
                });
            }
        }
        let frame = match self.config.protocol {
            ProtocolSelection::V1 => codec::decode_intent(bytes),
            ProtocolSelection::V2 => codec_v2::decode_intent(bytes),
        }?;
        Ok(Frame {
            epoch: frame.epoch,
            seq: frame.seq,
            observed_tick: frame.observed_tick,
            actor: frame.actor,
            body: match frame.body {
                IntentBody::DeclareAction { ability, target } => {
                    IntentBodyV4::DeclareAction { ability, target }
                }
                IntentBody::EndTurn => IntentBodyV4::EndTurn,
            },
        })
    }

    /// The canonical bytes of `frame` in its session's codec (D-1); the raw
    /// bytes when the frame cannot be re-encoded.
    fn canonical(&self, v3: bool, v4: bool, frame: &Frame, raw: &[u8]) -> Vec<u8> {
        let encoded = if v4 {
            codec_v4::encode_intent(&IntentFrameV4 {
                epoch: frame.epoch,
                lane: LANE_COMBAT,
                seq: frame.seq,
                observed_tick: frame.observed_tick,
                actor: frame.actor,
                body: frame.body,
            })
        } else if v3 {
            let Some(body) = body_v3(frame.body) else {
                return raw.to_vec();
            };
            codec_v3::encode_intent(&IntentFrameV3 {
                epoch: frame.epoch,
                lane: LANE_COMBAT,
                seq: frame.seq,
                observed_tick: frame.observed_tick,
                actor: frame.actor,
                body,
            })
        } else {
            let body = match frame.body {
                IntentBodyV4::DeclareAction { ability, target } => {
                    IntentBody::DeclareAction { ability, target }
                }
                IntentBodyV4::EndTurn => IntentBody::EndTurn,
                _ => return raw.to_vec(),
            };
            let legacy = IntentFrame {
                epoch: frame.epoch,
                lane: LANE_COMBAT,
                seq: frame.seq,
                observed_tick: frame.observed_tick,
                actor: frame.actor,
                body,
            };
            match self.config.protocol {
                ProtocolSelection::V1 => codec::encode_intent(&legacy),
                ProtocolSelection::V2 => codec_v2::encode_intent(&legacy),
            }
        };
        encoded.unwrap_or_else(|_| raw.to_vec())
    }

    /// The §3 pipeline for one removed head command.
    fn admit(&mut self, staged: &StagedCommand, now_ms: u64) -> Result<Step, HostError> {
        let peer = staged.peer;
        let removed = |seq, status, cached| Step::Removed {
            result: AdmissionResult {
                peer,
                seq,
                status,
                cached,
                retained_in_ingress: false,
            },
            dropped: false,
        };
        // 1. Decode with the session's codec; identity code map.
        let frame = match self.decode(peer, &staged.bytes) {
            Ok(frame) => frame,
            Err(error) => {
                return Ok(removed(
                    None,
                    ReceiptStatus::Rejected(map_codec(error)),
                    false,
                ));
            }
        };
        let seq = Some(frame.seq);
        // 2. Session epoch of the staged peer.
        let Some(session) = self.sessions.get(&peer) else {
            return Ok(removed(
                seq,
                ReceiptStatus::Rejected(RejectionCode::SessionExpired),
                false,
            ));
        };
        if frame.epoch != session.epoch {
            return Ok(removed(
                seq,
                ReceiptStatus::Rejected(RejectionCode::SessionExpired),
                false,
            ));
        }
        let v3 = session.v3.is_some();
        let v4 = session
            .v3
            .as_ref()
            .is_some_and(|session| session.v4.is_some());
        // 3. Seq/cache, cache-first.
        let canonical = self.canonical(v3, v4, &frame, &staged.bytes);
        if let Some(entry) = session.cache.iter().find(|entry| entry.seq == frame.seq) {
            if entry.canonical == canonical {
                return self.cache_hit(peer, frame.seq, now_ms);
            }
            self.fence(peer);
            return Ok(removed(
                seq,
                ReceiptStatus::Rejected(RejectionCode::SeqConflict),
                false,
            ));
        }
        if session.next_new_seq > SEQ_LAST {
            return Ok(removed(
                seq,
                ReceiptStatus::Rejected(RejectionCode::SeqExhausted),
                false,
            ));
        }
        if frame.seq > session.next_new_seq {
            return Ok(removed(
                seq,
                ReceiptStatus::Rejected(RejectionCode::SeqGap),
                false,
            ));
        }
        if frame.seq < session.next_new_seq {
            return Ok(removed(
                seq,
                ReceiptStatus::Rejected(RejectionCode::StaleSeq),
                false,
            ));
        }
        // 4. Freshness against the server tick.
        let server_tick = self.server_tick();
        let mut terminal: Option<(CodeV3, Option<CombatError>)> = None;
        if frame.observed_tick > server_tick {
            terminal = Some((RejectionCode::FutureTick.into(), None));
        } else if frame.observed_tick < server_tick.saturating_sub(POLICY_OBSERVED_TICK_WINDOW) {
            terminal = Some((RejectionCode::StaleTick.into(), None));
        }
        // 5. Mapping / ownership / disclosure-gated identity (D-2).
        let mut resolved = None;
        if terminal.is_none() {
            let found = match &session.v3 {
                Some(v3_session) => resolve_v3(self.history.world(), session, v3_session, &frame),
                None => resolve_action(session, &frame).ok_or(CodeV3::NotAuthorized),
            };
            match found {
                Ok(found) => resolved = Some(found),
                Err(code) => terminal = Some((code, None)),
            }
        }
        // Gameplay class through sim's single legality source (no copy).
        // B-3 (T166b): a v4 real-time strike whose only failure is
        // `OutOfRange` is an approach, not a refusal (D82a).
        // E-3 (T166e): a v4 turn-based one is one `DeclareMove` to the walk's
        // point, then the strike as a host action once it is legal.
        let mut approach: Option<CombatAction> = None;
        let mut turn_strike: Option<CombatAction> = None;
        let mut turned: Option<([Fx16_16; 3], CombatAction)> = None;
        if let Some(Resolved {
            intent: Intent::Action(action),
            ..
        }) = &resolved
        {
            if let Err(error) = validate_action(self.history.world(), action) {
                let window = self.history.world().combat().is_some_and(|combat| {
                    combat.mode == EncounterMode::RealTime
                        && combat
                            .clock
                            .is_some_and(|clock| clock.elapsed < crpg_sim::RT_CLOCK_MAX)
                });
                let turn_based = self
                    .history
                    .world()
                    .combat()
                    .is_some_and(|combat| combat.mode == EncounterMode::TurnBased);
                let walk = if v4 && turn_based && self.nav.is_some() {
                    self.turn_approach(action)
                } else {
                    None
                };
                if let Some(destination) = walk {
                    turned = Some((destination, *action));
                } else if v4
                    && window
                    && self.nav.is_some()
                    && approachable(self.history.world(), action)
                {
                    approach = Some(*action);
                } else {
                    terminal = Some((refusal_code(v3, &error), Some(error)));
                }
            }
        }
        if let Some((destination, action)) = turned {
            if let Some(resolved) = resolved.as_mut() {
                resolved.intent = Intent::Move(destination);
            }
            turn_strike = Some(action);
        }
        // C-2 (Reading 19): a `DeclareMove` checks the turn, then plans its
        // route, then validates the move; steps 2 and 3 leave
        // `last_combat_error` unchanged. Only an accepted class reaches the
        // reservation with the route kept for execution.
        let mut move_route: Option<MoveRoute> = None;
        if let Some(Resolved {
            actor,
            intent: Intent::Move(destination),
        }) = &resolved
        {
            let actor = *actor;
            match validate_action(self.history.world(), &CombatAction::EndTurn { actor }) {
                Err(error) => terminal = Some((code(&error), Some(error))),
                Ok(()) => match plan_route(
                    self.nav.as_ref(),
                    self.history.world(),
                    actor,
                    *destination,
                    RouteTag(frame.seq),
                ) {
                    Err(_) => terminal = Some((CodeV3::IllegalAction, None)),
                    Ok(route) => match validate_move(self.history.world(), actor, &route) {
                        Err(MoveError::Combat(error)) => {
                            terminal = Some((code(&error), Some(error)))
                        }
                        Err(_) => terminal = Some((CodeV3::IllegalAction, None)),
                        Ok(_) => move_route = Some(route),
                    },
                },
            }
        }
        // 6. Reservation, then 7–8 execution and commit.
        match (terminal, resolved) {
            (Some((code, error)), _) => {
                self.reject(peer, &frame, canonical, code, error, now_ms, !v3)
            }
            (None, Some(resolved)) => {
                if !self.accepted_room()? {
                    return Ok(Step::Blocked);
                }
                let before = self.history.last_sequence();
                // B-3 (T166b): an approach clears the actor's standing order
                // (Reading 7), keeps itself in host state, and commits with no
                // order given yet.
                if let Some(
                    action @ CombatAction::UseAbility {
                        actor,
                        ability,
                        target,
                    },
                ) = approach
                {
                    let standing = self
                        .history
                        .world()
                        .combatants()
                        .get(actor)
                        .is_some_and(|state| state.order().is_some());
                    if standing {
                        match self.history.perform_action(&CombatAction::Stop { actor }) {
                            Ok(_) => {}
                            Err(HistoryError::Combat(error)) => {
                                let code = refusal_code(v3, &error);
                                return self.reject(
                                    peer,
                                    &frame,
                                    canonical,
                                    code,
                                    Some(error),
                                    now_ms,
                                    false,
                                );
                            }
                            Err(_) => return Ok(Step::Blocked),
                        }
                    }
                    self.approaches.insert(
                        actor,
                        Approach {
                            peer,
                            ability,
                            target,
                            ordered: false,
                            moves_from: self.next_move_order,
                        },
                    );
                    self.commit_accepted(peer, &frame, canonical, &action, None, before)?;
                    return Ok(removed(seq, ReceiptStatus::Applied, false));
                }
                // The involved entities of a request that is no sim action are
                // the requester and the head, as for `Stop`.
                let evidence = match resolved.intent {
                    Intent::Action(action) => action,
                    _ => CombatAction::Stop {
                        actor: resolved.actor,
                    },
                };
                let outcome = match resolved.intent {
                    Intent::Action(action) => match self.history.perform_action(&action) {
                        Ok(outcome) => outcome,
                        // Unreachable after validate_action; committed under
                        // the accepted reservation, which is a superset.
                        Err(HistoryError::Combat(error)) => {
                            let code = refusal_code(v3, &error);
                            return self.reject(
                                peer,
                                &frame,
                                canonical,
                                code,
                                Some(error),
                                now_ms,
                                false,
                            );
                        }
                        // Sim capacity failures commit nothing: retryable.
                        Err(_) => return Ok(Step::Blocked),
                    },
                    // A mode request reserves the accepted class; the sim's
                    // refusal commits a rejection under that reservation (D-3).
                    Intent::Mode(mode) => match self.history.request_mode(mode) {
                        Ok(()) => None,
                        Err(HistoryError::Combat(error)) => {
                            let code = refusal_code(v3, &error);
                            return self.reject(
                                peer,
                                &frame,
                                canonical,
                                code,
                                Some(error),
                                now_ms,
                                false,
                            );
                        }
                        Err(_) => return Ok(Step::Blocked),
                    },
                    // C-3: an accepted turn-based move pays, journals its one
                    // `Moved` and clears the route; the record carries no
                    // returned outcome (`capture_outcome(None, ..)`).
                    Intent::Move(_) => {
                        let route = move_route.expect("a checked move keeps its route");
                        match self.history.perform_move(resolved.actor, &route) {
                            Ok(_) => None,
                            Err(HistoryError::Move(MoveError::Combat(error))) => {
                                let code = code(&error);
                                return self.reject(
                                    peer,
                                    &frame,
                                    canonical,
                                    code,
                                    Some(error),
                                    now_ms,
                                    false,
                                );
                            }
                            Err(HistoryError::Move(_)) => {
                                return self.reject(
                                    peer,
                                    &frame,
                                    canonical,
                                    CodeV3::IllegalAction,
                                    None,
                                    now_ms,
                                    false,
                                );
                            }
                            // Sim capacity failures commit nothing: retryable.
                            Err(_) => return Ok(Step::Blocked),
                        }
                    }
                    // Pause and unpause cannot fail (D-5).
                    Intent::Pause => {
                        if self.paused.is_none() {
                            self.set_paused(PauseReason::Player);
                        }
                        None
                    }
                    Intent::Unpause => {
                        if self.paused.take().is_some() {
                            self.resume_timer();
                        }
                        None
                    }
                };
                self.commit_accepted(peer, &frame, canonical, &evidence, outcome, before)?;
                // E-3 (T166e): the strike follows its move at once as a host
                // action, with its own record, only when the move brought it
                // into reach (D82b (a)). The entry cannot have survived the
                // rewrite, so it is removed explicitly.
                if let Some(strike) = turn_strike {
                    if validate_action(self.history.world(), &strike).is_ok() {
                        let _ = self.host_action(&strike);
                    }
                    self.approaches.remove(&resolved.actor);
                }
                // B-4 (a): any other accepted action ends its actor's approach,
                // unless it is the entry's own ability and target, which keeps
                // the chase (Reading 10).
                if let Intent::Action(action) = resolved.intent {
                    let same = self.approaches.get(&resolved.actor).is_some_and(|entry| {
                        matches!(action, CombatAction::UseAbility { ability, target, .. }
                            if entry.ability == ability && entry.target == target)
                    });
                    if same {
                        if let Some(entry) = self.approaches.get_mut(&resolved.actor) {
                            entry.ordered = true;
                        }
                    } else {
                        self.approaches.remove(&resolved.actor);
                    }
                }
                Ok(removed(seq, ReceiptStatus::Applied, false))
            }
            (None, None) => Err(HostError::Invariant("admission without action or terminal")),
        }
    }

    /// Commits a terminal rejection and builds its result. A v1/v2 session's
    /// receipt must fit its egress room (`block`, else the head stays staged);
    /// a v3 session never blocks: its receipt is logged when it fits and
    /// dropped otherwise, and the client's retry recovers it (Reading 12).
    #[allow(clippy::too_many_arguments)]
    fn reject(
        &mut self,
        peer: PeerHandle,
        frame: &Frame,
        canonical: Vec<u8>,
        code: CodeV3,
        error: Option<CombatError>,
        now_ms: u64,
        block: bool,
    ) -> Result<Step, HostError> {
        let server_tick = self.server_tick();
        let status = ReceiptV3::Rejected(code);
        let session = self.sessions.get(&peer).expect("bound by caller");
        let receipt = self.receipt_frame(session, frame.seq, server_tick, status)?;
        let fits = self.room(session, std::slice::from_ref(&receipt));
        let receipt = if session.v3.is_some() {
            // The throttle decides too (D-6, E-2): a receipt is one delta
            // frame, so it counts toward the in-flight allowance.
            let gate = receipt_gate(session, server_tick, receipt.bytes.len());
            if gate == Gate::Over {
                self.close_throttle(peer);
            }
            (fits && gate == Gate::Open).then_some(receipt)
        } else if block && !session.resync_pending && !fits {
            return Ok(Step::Blocked);
        } else {
            Some(receipt)
        };
        if let Some(error) = error {
            self.last_combat_error = Some(error);
        }
        let dropped =
            self.commit_rejection(peer, frame, canonical, status, server_tick, receipt, now_ms)?;
        Ok(Step::Removed {
            result: AdmissionResult {
                peer,
                seq: Some(frame.seq),
                status: trusted_status(status),
                cached: false,
                retained_in_ingress: false,
            },
            dropped,
        })
    }

    /// Cache hit: return the retained outcome without re-execution and make
    /// sure the receipt is deliverable.
    fn cache_hit(&mut self, peer: PeerHandle, seq: u64, now_ms: u64) -> Result<Step, HostError> {
        let session = self.sessions.get(&peer).expect("bound by caller");
        let entry = session
            .cache
            .iter()
            .find(|entry| entry.seq == seq)
            .expect("hit by caller");
        let status = entry.status;
        let deliverable = entry.receipt.is_some_and(|(generation, ordinal)| {
            generation == session.generation && ordinal > session.delivered
        });
        let mut dropped = false;
        if !deliverable && !session.resync_pending {
            let frame = self.receipt_frame(session, seq, entry.processed_tick, status)?;
            // Best effort under the egress caps: a cache hit reserves nothing,
            // and the sender's next identical retry recovers the receipt.
            // A v3 session's receipt is also a throttled delta frame (E-2).
            let gate = receipt_gate(session, self.server_tick(), frame.bytes.len());
            if gate == Gate::Over {
                self.close_throttle(peer);
            }
            let session = self.sessions.get(&peer).expect("bound by caller");
            if gate == Gate::Open && self.room(session, std::slice::from_ref(&frame)) {
                let tick = self.server_tick();
                let session = self.sessions.get_mut(&peer).expect("bound by caller");
                let spend = match status {
                    ReceiptV3::Applied => true,
                    ReceiptV3::Rejected(_) => {
                        try_consume_failure(session, now_ms, frame.bytes.len())
                    }
                };
                if spend {
                    let generation = session.generation;
                    let ordinal = session.next_ordinal;
                    let len = frame.bytes.len();
                    push_frames(&mut self.egress_bytes, session, vec![frame])?;
                    record_throttle(session, tick, len);
                    let entry = session
                        .cache
                        .iter_mut()
                        .find(|entry| entry.seq == seq)
                        .expect("hit by caller");
                    entry.receipt = Some((generation, ordinal));
                } else {
                    dropped = true;
                }
            }
        }
        Ok(Step::Removed {
            result: AdmissionResult {
                peer,
                seq: Some(seq),
                status: trusted_status(status),
                cached: true,
                retained_in_ingress: false,
            },
            dropped,
        })
    }

    /// Builds the originator's receipt-only frame at its next delivery seq,
    /// in the session's wire (v3 sessions carry the exact code).
    fn receipt_frame(
        &self,
        session: &Session,
        seq: u64,
        processed_tick: u64,
        status: ReceiptV3,
    ) -> Result<LoggedFrame, HostError> {
        let bytes = if session.v3.is_some() {
            let op = receipt_op_v3(session.epoch, seq, processed_tick, status);
            if session.v3.as_ref().is_some_and(|v3| v3.v4.is_some()) {
                codec_v4::encode_delta(&DeltaFrameV4 {
                    lane: LANE_COMBAT,
                    server_tick: self.server_tick(),
                    event_seq: session.next_event_seq,
                    ops: vec![DeltaOpV4::V3(op)],
                })
                .map_err(|_| HostError::Invariant(V3_ENCODE))?
            } else {
                codec_v3::encode_delta(&DeltaFrameV3 {
                    lane: LANE_COMBAT,
                    server_tick: self.server_tick(),
                    event_seq: session.next_event_seq,
                    ops: vec![op],
                })
                .map_err(|_| HostError::Invariant(V3_ENCODE))?
            }
        } else {
            let ops = vec![receipt_op(
                session.epoch,
                seq,
                processed_tick,
                trusted_status(status),
            )];
            encode_frame(
                self.config.protocol,
                self.server_tick(),
                session.next_event_seq,
                &ops,
            )?
        };
        Ok(LoggedFrame {
            ordinal: 0,
            event_seq: Some(session.next_event_seq),
            bytes,
        })
    }

    /// Commits a terminal rejection: sequence, cache, receipt subject to the
    /// failure budgets. `receipt` is `None` when a v3 session had no room for
    /// it. Returns whether the reply was dropped by a budget.
    #[allow(clippy::too_many_arguments)]
    fn commit_rejection(
        &mut self,
        peer: PeerHandle,
        frame: &Frame,
        canonical: Vec<u8>,
        status: ReceiptV3,
        processed_tick: u64,
        receipt: Option<LoggedFrame>,
        now_ms: u64,
    ) -> Result<bool, HostError> {
        let v3 = self
            .sessions
            .get(&peer)
            .is_some_and(|session| session.v3.is_some());
        let v4 = self
            .sessions
            .get(&peer)
            .and_then(|session| session.v3.as_ref())
            .is_some_and(|session| session.v4.is_some());
        let template =
            self.receipt_template_len(v3, v4, frame.epoch, frame.seq, processed_tick, status)?;
        let session = self.sessions.get_mut(&peer).expect("bound by caller");
        session.next_new_seq = frame.seq + 1;
        let mut entry = CacheEntry {
            seq: frame.seq,
            bytes: canonical.len() + template,
            canonical,
            status,
            processed_tick,
            receipt: None,
        };
        // A pending resync stages the fresh state first; the sender's retry
        // recovers this receipt afterwards (like the accepted path).
        let dropped = match receipt {
            _ if session.resync_pending => false,
            None => false,
            Some(receipt) => {
                if try_consume_failure(session, now_ms, receipt.bytes.len()) {
                    entry.receipt = Some((session.generation, session.next_ordinal));
                    let len = receipt.bytes.len();
                    push_frames(&mut self.egress_bytes, session, vec![receipt])?;
                    record_throttle(session, processed_tick, len);
                    false
                } else {
                    true
                }
            }
        };
        cache_insert(session, entry);
        Ok(dropped)
    }

    /// Commits an accepted command: capture, cache, sequence, per-peer
    /// delivery, then the sim acknowledgement through the captured range.
    ///
    /// After the sim has committed nothing undoes it (T141 Reading 5): the
    /// acknowledgement runs whether or not the capture steps succeeded, so a
    /// failed record leaves no unacknowledged evidence behind; the capture
    /// failure is then returned and the next checkpoint fails to load.
    fn commit_accepted(
        &mut self,
        peer: PeerHandle,
        frame: &impl IntentHeader,
        canonical: Vec<u8>,
        action: &CombatAction,
        outcome: Option<crpg_sim::ActionOutcome>,
        before: u64,
    ) -> Result<(), HostError> {
        let after = self.history.last_sequence();
        // Step 1 of the tail (S-3, A-1): auto-pause, then the turn timer.
        self.after_commit(before, after);
        let result = self.capture_accepted(peer, frame, canonical, action, outcome, before, after);
        // T168 B-2/B-5: the range's page events are read before the
        // acknowledgement, which is where the sim journal forgets them.
        let page_events = if self.pages.is_some() {
            Some(self.page_events(before, after))
        } else {
            None
        };
        let acknowledged = self
            .history
            .acknowledge(after)
            .map_err(|_| HostError::Invariant("sim acknowledgement failed"));
        let command = result.and(acknowledged);
        // T168 B-5: the pass runs after the command's own tail. Only a pass
        // that journaled gets a tail of its own (`HostOp::Action` over its
        // range); a quiet one adds no record, publication or after_commit.
        let pass = match page_events {
            None => Ok(pages::PassResult::NotRun),
            Some(Ok(events)) => self.run_page_pass(PageTrigger::PeerCommand, events),
            Some(Err(error)) => Err(error),
        };
        let pass = match pass {
            Ok(pages::PassResult::Ran { journaled: true }) => {
                self.finish_host_operation(HostOp::Action, after)
            }
            Ok(_) => Ok(()),
            Err(error) => Err(error),
        };
        // The command's error, if any, wins over the pass's.
        command.and(pass)
    }

    /// The fallible capture steps of [`commit_accepted`](Self::commit_accepted).
    ///
    /// Every v3 session's page is decided (read-only) before the record is
    /// built, so a fenced session contributes no view; nothing is delivered or
    /// appended unless the record is built (as for v1/v2 deliveries).
    #[allow(clippy::too_many_arguments)]
    fn capture_accepted(
        &mut self,
        peer: PeerHandle,
        frame: &impl IntentHeader,
        canonical: Vec<u8>,
        action: &CombatAction,
        outcome: Option<crpg_sim::ActionOutcome>,
        before: u64,
        after: u64,
    ) -> Result<(), HostError> {
        let (epoch, seq) = (frame.header_epoch(), frame.header_seq());
        let count = after - before;
        if count as usize > MAX_NEW_EVENTS_PER_COMMAND_RT {
            return Err(HostError::Invariant("command produced too many events"));
        }
        let events: Vec<HistoryEnvelope> = if count == 0 {
            Vec::new()
        } else {
            self.history
                .read_after(before, MAX_HISTORY_PAGE)
                .map_err(|_| HostError::Invariant("captured range unreadable"))?
        };
        if events.len() as u64 != count {
            return Err(HostError::Invariant("captured range incomplete"));
        }
        let captured_outcome = capture_outcome(outcome.as_ref(), &events)?;
        let world = self.history.world();
        let processed_tick = self.server_tick();
        let protocol = self.config.protocol;
        let involved = involved_entities(world, action);

        let mut deliveries: Vec<(PeerHandle, LoggedFrame)> = Vec::new();
        let mut views: Vec<CapturedView> = Vec::new();
        let mut receipt_ref = None;
        for (handle, session) in &self.sessions {
            // A v3 session never gets v2 frames; its page is decided below.
            if session.resync_pending || session.v3.is_some() {
                continue;
            }
            let view = session.view();
            let mut ops = Vec::new();
            if *handle == peer {
                ops.push(receipt_op(
                    session.epoch,
                    seq,
                    processed_tick,
                    ReceiptStatus::Applied,
                ));
            }
            if protocol == ProtocolSelection::V2 {
                let candidates: Vec<EventCandidate> = events
                    .iter()
                    .filter_map(|envelope| view.candidate(&envelope.payload))
                    .collect();
                let projected = project_events(&candidates)
                    .map_err(|_| HostError::Invariant("projection of sim vocabulary failed"))?;
                ops.extend(projected);
            }
            let health: Vec<CapturedHealth> = view.health_entries(world, &involved);
            let turn = view.turn(world);
            for entry in &health {
                ops.push(health_op(entry));
            }
            if let Some(turn) = &turn {
                ops.push(turn_op(turn));
            }
            if ops.is_empty() {
                continue;
            }
            if ops.len() > MAX_DELIVERY_OPS_PER_COMMAND {
                return Err(HostError::Invariant(
                    "delivery ops exceed the per-command bound",
                ));
            }
            let bytes = encode_frame(protocol, processed_tick, session.next_event_seq, &ops)?;
            if bytes.len() > MAX_DELIVERY_BYTES_PER_COMMAND_PEER {
                return Err(HostError::Invariant(
                    "delivery frame exceeds the per-command bound",
                ));
            }
            if *handle == peer {
                receipt_ref = Some((session.generation, session.next_ordinal));
            }
            deliveries.push((
                *handle,
                LoggedFrame {
                    ordinal: 0,
                    event_seq: Some(session.next_event_seq),
                    bytes,
                },
            ));
            views.push(CapturedView {
                epoch: session.epoch,
                health,
                turn,
            });
        }
        // v3 sessions (D-6 to D-10): each page is decided without changing
        // anything; a session that gets at least one frame adds its view.
        let decisions =
            self.decide_v3_pages(None, &events, Some((peer, seq)), Some(&involved), false);
        for (_, decision) in &decisions {
            if let V3Decision::Deliver(plan) = decision {
                if let (false, Some(view)) = (plan.frames.is_empty(), &plan.capture) {
                    views.push(view.clone());
                }
            }
        }
        views.sort_by_key(|view| view.epoch);
        let record = CapturedRecord {
            capture_seq: self.last_capture + 1,
            epoch,
            lane: LANE_COMBAT,
            seq,
            history_start: before,
            history_end: after,
            outcome: captured_outcome,
            processed_tick,
            events,
            views,
        };
        let len = record_len(&record);
        if len > MAX_CAPTURE_RECORD_BYTES {
            return Err(HostError::Invariant("capture record exceeds its bound"));
        }
        let v3_originator = self
            .sessions
            .get(&peer)
            .is_some_and(|session| session.v3.is_some());
        let v4_originator = self
            .sessions
            .get(&peer)
            .and_then(|session| session.v3.as_ref())
            .is_some_and(|session| session.v4.is_some());
        let template = self.receipt_template_len(
            v3_originator,
            v4_originator,
            epoch,
            seq,
            processed_tick,
            ReceiptV3::Applied,
        )?;

        // Infallible appends from here on (room reserved before execution).
        self.executions += 1;
        self.last_capture = record.capture_seq;
        self.capture_bytes += len;
        self.capture_lens.push_back(len);
        self.captures.push_back(CaptureEntry::Command(record));
        for (handle, logged) in deliveries {
            let session = self.sessions.get_mut(&handle).expect("iterated above");
            push_frames(&mut self.egress_bytes, session, vec![logged])?;
        }
        for (handle, decision) in decisions {
            let outcome = self.commit_v3(handle, decision);
            if handle == peer {
                receipt_ref = match outcome {
                    V3Outcome::Logged { receipt } => receipt,
                    V3Outcome::Staged | V3Outcome::Fenced => None,
                };
            }
        }
        // A fenced originator has no session to update (A-1): its staged
        // commands later fail `SessionExpired`.
        if let Some(session) = self.sessions.get_mut(&peer) {
            session.next_new_seq = seq + 1;
            cache_insert(
                session,
                CacheEntry {
                    seq,
                    bytes: canonical.len() + template,
                    canonical,
                    status: ReceiptV3::Applied,
                    processed_tick,
                    receipt: receipt_ref,
                },
            );
        }
        Ok(())
    }

    /// The retry-cache receipt-only template length (event_seq = 0), in the
    /// session wire's codec (D-1).
    #[allow(clippy::too_many_arguments)]
    fn receipt_template_len(
        &self,
        v3: bool,
        v4: bool,
        epoch: [u8; 16],
        seq: u64,
        processed_tick: u64,
        status: ReceiptV3,
    ) -> Result<usize, HostError> {
        if v3 {
            let op = receipt_op_v3(epoch, seq, processed_tick, status);
            let bytes = if v4 {
                codec_v4::encode_delta(&DeltaFrameV4 {
                    lane: LANE_COMBAT,
                    server_tick: processed_tick,
                    event_seq: 0,
                    ops: vec![DeltaOpV4::V3(op)],
                })
            } else {
                codec_v3::encode_delta(&DeltaFrameV3 {
                    lane: LANE_COMBAT,
                    server_tick: processed_tick,
                    event_seq: 0,
                    ops: vec![op],
                })
            };
            return Ok(bytes.map_err(|_| HostError::Invariant(V3_ENCODE))?.len());
        }
        let ops = vec![receipt_op(
            epoch,
            seq,
            processed_tick,
            trusted_status(status),
        )];
        Ok(encode_frame(self.config.protocol, processed_tick, 0, &ops)?.len())
    }
    /// Check-only worst-case room for one accepted command (§6).
    fn accepted_room(&self) -> Result<bool, HostError> {
        if self.last_capture >= u64::MAX - 1 {
            return Err(HostError::CounterExhausted);
        }
        // A bound command may be followed by a journaling pass, which needs
        // its own record (T168 B-6); an unbound host reserves one.
        let (records, bytes) = if self.pages.is_some() {
            (2, MAX_CAPTURE_RECORD_BYTES + MAX_HOST_RECORD_BYTES)
        } else {
            (1, MAX_CAPTURE_RECORD_BYTES)
        };
        if self.captures.len() + records > MAX_CAPTURE_RECORDS
            || self.capture_bytes + bytes > MAX_CAPTURE_BYTES
        {
            return Ok(false);
        }
        if self.history.pending_len() + MAX_NEW_EVENTS_PER_COMMAND_RT > MAX_HISTORY_EVENTS {
            return Ok(false);
        }
        let caps = self.egress_caps;
        let mut host = self.egress_bytes;
        for session in self.sessions.values() {
            if session.resync_pending || session.v3.is_some() {
                continue;
            }
            if session.log.len() + 1 > caps.per_peer_frames
                || session.log_bytes + MAX_DELIVERY_BYTES_PER_COMMAND_PEER > caps.per_peer_bytes
            {
                return Ok(false);
            }
            host += MAX_DELIVERY_BYTES_PER_COMMAND_PEER;
        }
        Ok(host <= caps.host_bytes)
    }

    /// Check-only egress room for `frames` on one session.
    fn room(&self, session: &Session, frames: &[LoggedFrame]) -> bool {
        let bytes: usize = frames.iter().map(|frame| frame.bytes.len()).sum();
        self.room_for(session, frames.len(), bytes)
    }

    /// Check-only egress room for `count` frames of `bytes` encoded bytes.
    /// A v4 session's lane-1 frames and bytes count beside its delivery log
    /// (C-7, Reading 23); a v1–v3 session counts zero.
    fn room_for(&self, session: &Session, count: usize, bytes: usize) -> bool {
        let caps = self.egress_caps;
        let (lane1_frames, lane1_bytes) = session.lane1_egress();
        session.log.len() + lane1_frames + count <= caps.per_peer_frames
            && session.log_bytes + lane1_bytes + bytes <= caps.per_peer_bytes
            && self.egress_bytes + bytes <= caps.host_bytes
    }

    /// Chunks `ops` into frames at the session's next delivery sequences.
    fn chunk_frames(
        &self,
        session: &Session,
        ops: &[protocol_v2::DeltaOp],
    ) -> Result<Vec<LoggedFrame>, HostError> {
        let mut frames = Vec::new();
        let mut event_seq = session.next_event_seq;
        for chunk in ops.chunks(MAX_DELTA_OPS) {
            let bytes = encode_frame(self.config.protocol, self.server_tick(), event_seq, chunk)?;
            frames.push(LoggedFrame {
                ordinal: 0,
                event_seq: Some(event_seq),
                bytes,
            });
            event_seq = event_seq
                .checked_add(1)
                .ok_or(HostError::CounterExhausted)?;
        }
        Ok(frames)
    }

    /// The fresh filtered state frames for one session.
    fn state_frames(&self, session: &Session) -> Result<Vec<LoggedFrame>, HostError> {
        let ops = session.view().full_state_ops(self.history.world());
        self.chunk_frames(session, &ops)
    }

    /// S§7: stages one snapshot transfer for `peer`, atomically. Steps 1–5
    /// only read; step 6 commits. `cause` picks the `Cancel` reason for an
    /// in-flight transfer (`Aborted` on narrowing, `Superseded` on `Resync`).
    fn stage_snapshot(
        &mut self,
        peer: PeerHandle,
        grants: DisclosureGrants,
        map: BTreeMap<EntityId, NetId>,
        next_net: u64,
        cause: SnapshotCause,
    ) -> Result<(), HostError> {
        // Steps 1–5: determine, reading only.
        let (transfer_id, cancel, frames) = {
            let session = self.sessions.get(&peer).ok_or(HostError::UnknownPeer)?;
            // 1. Transfer-id counter sentinel.
            if session.next_transfer == u64::MAX {
                return Err(HostError::CounterExhausted);
            }
            let transfer_id = session.next_transfer;
            let epoch = session.epoch;
            let cursor = session.last_event_seq();
            // 2. Cancel the in-flight transfer first, if any.
            let cancel: Option<Vec<u8>> =
                match session.in_flight {
                    Some(old) => {
                        let message = TransferDown::Cancel {
                            epoch,
                            transfer: TransferId::new(old).expect("in-flight id is nonzero"),
                            reason: cause.cancel_reason(),
                        };
                        Some(codec_transfer::encode_down(&message).map_err(|_| {
                            HostError::Invariant("snapshot transfer failed to encode")
                        })?)
                    }
                    None => None,
                };
            // 3. Body from the (current or new) grants and map.
            let view = PeerView {
                grants: &grants,
                map: &map,
            };
            let body = view.snapshot_body(self.history.world());
            // 4. Canonical `plan_transfer` bytes.
            let frames = codec_transfer::plan_transfer(
                epoch,
                TransferId::new(transfer_id).expect("nonzero by the step-1 check"),
                self.server_tick(),
                cursor,
                SNAPSHOT_SEGMENTS_PER_CHUNK,
                &body,
            )
            .map_err(|_| HostError::Invariant("snapshot transfer failed to encode"))?;
            // 5. Room against the cleared log; the ordinal counter must stay
            //    below `u64::MAX`.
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
            (transfer_id, cancel, frames)
        };

        // Step 6: commit (cannot fail).
        let session = self.sessions.get_mut(&peer).expect("checked above");
        if matches!(cause, SnapshotCause::Narrowed) {
            session.grants = grants;
            session.install_map(map, next_net);
        }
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

    /// The host's values for a viewer with `rights` (C-6): the remaining
    /// timer clamped to a `u32`.
    fn host_input(&self, rights: PauseRights) -> HostInput {
        HostInput {
            paused: self.paused,
            rights,
            auto_pause: self.settings.auto_pause,
            turn_timer_ms: self
                .turn_timer_remaining_ms()
                .map(|ms| u32::try_from(ms).unwrap_or(u32::MAX)),
        }
    }

    /// C-5 steps 1 to 4 for one session: reads only, so a failure changes
    /// nothing. Dispatches on the session's wire (B-7): a v4 session's staging
    /// page anchors its positions after the transfer, a v3 session's is the
    /// single `[Clock, HostFacts]` delta.
    fn plan_stage(
        &self,
        session: &Session,
        grants: &DisclosureGrants,
        cause: SnapshotCause,
    ) -> Result<V3Stage, HostError> {
        if session.v3.as_ref().is_some_and(|v3| v3.v4.is_some()) {
            self.plan_v4_stage(session, grants, cause)
        } else {
            self.plan_v3_stage(session, grants, cause)
        }
    }

    /// C-5 steps 1 to 4 for a v3 session.
    fn plan_v3_stage(
        &self,
        session: &Session,
        grants: &DisclosureGrants,
        cause: SnapshotCause,
    ) -> Result<V3Stage, HostError> {
        let v3 = session.v3.as_ref().ok_or(HostError::NotV3Peer)?;
        // 1. Transfer-id counter sentinel.
        if session.next_transfer == u64::MAX {
            return Err(HostError::CounterExhausted);
        }
        let transfer = session.next_transfer;
        let epoch = session.epoch;
        let tick = self.server_tick();
        // 2. Cancel the in-flight transfer first, if any.
        let cancel = match session.in_flight {
            Some(old) => Some(
                transfer_v3::encode_down(&TransferDown::Cancel {
                    epoch,
                    transfer: TransferId::new(old).expect("in-flight id is nonzero"),
                    reason: cause.cancel_reason(),
                })
                .map_err(|_| HostError::Invariant(V3_ENCODE))?,
            ),
            None => None,
        };
        // 3. The snapshot, projected on clones of the two views.
        let read = read_world(
            self.history.world(),
            tick,
            grants,
            &v3.fact_grants,
            &session.control,
        );
        let mut view = v3.view.clone();
        let mut facts = v3.facts.clone();
        let projection = project_snapshot_v3(
            &mut view,
            &mut facts,
            &read.viewer(epoch),
            &read.fact_context(),
        )
        .map_err(|_| HostError::Invariant("v3 snapshot projection failed"))?;
        // 4. The canonical plan, then C-6's host-facts delta.
        let frames = transfer_v3::plan_transfer(
            epoch,
            TransferId::new(transfer).expect("nonzero by the step-1 check"),
            tick,
            session.last_event_seq(),
            SNAPSHOT_SEGMENTS_PER_CHUNK,
            &projection.body,
        )
        .map_err(|_| HostError::Invariant(V3_ENCODE))?;
        let input = self.host_input(v3.rights);
        let clock = clock_op(&input, v3.fact_grants.host);
        let delta_seq = session.next_event_seq;
        let delta = codec_v3::encode_delta(&DeltaFrameV3 {
            lane: LANE_COMBAT,
            server_tick: tick,
            event_seq: delta_seq,
            ops: vec![clock.clone(), host_facts_op(&input, v3.fact_grants.host)],
        })
        .map_err(|_| HostError::Invariant(V3_ENCODE))?;
        let count = frames.len() + usize::from(cancel.is_some()) + 1;
        let bytes = frames.iter().map(Vec::len).sum::<usize>()
            + cancel.as_ref().map_or(0, Vec::len)
            + delta.len();
        let ordinal_room = (u64::MAX - 1).saturating_sub(session.next_ordinal);
        if count as u64 > ordinal_room || delta_seq == u64::MAX {
            return Err(HostError::CounterExhausted);
        }
        if !outbox_fits(count, bytes) {
            return Err(HostError::Invariant("v3 plan exceeds the outbox bound"));
        }
        Ok(V3Stage {
            view,
            facts,
            positions: None,
            cancel,
            frames,
            deltas: vec![(delta_seq, delta)],
            transfer,
            tick,
            clock,
            image: host_facts_image(
                v3.rights,
                self.settings.auto_pause,
                v3.fact_grants.host,
                self.timer_epoch(),
            ),
        })
    }

    /// C-5 steps 1 to 4 for a v4 session (B-7, HM-7): the same transfer, then
    /// the anchoring page on the same clones — `project_page_v4` with B-4's
    /// rows, then `[V3(Clock), V3(HostFacts)]` — cut by
    /// `codec_v4::frame_spans`, one `event_seq` per frame, within
    /// [`outbox_fits_v4`].
    fn plan_v4_stage(
        &self,
        session: &Session,
        grants: &DisclosureGrants,
        cause: SnapshotCause,
    ) -> Result<V3Stage, HostError> {
        const PAGE: &str = "v3 page projection failed";
        let v3 = session.v3.as_ref().ok_or(HostError::NotV3Peer)?;
        let blob = v3.v4.as_ref().ok_or(HostError::NotV4Peer)?;
        // 1. Transfer-id counter sentinel.
        if session.next_transfer == u64::MAX {
            return Err(HostError::CounterExhausted);
        }
        let transfer = session.next_transfer;
        let epoch = session.epoch;
        let tick = self.server_tick();
        // 2. Cancel the in-flight transfer first, if any.
        let cancel = match session.in_flight {
            Some(old) => Some(
                transfer_v3::encode_down(&TransferDown::Cancel {
                    epoch,
                    transfer: TransferId::new(old).expect("in-flight id is nonzero"),
                    reason: cause.cancel_reason(),
                })
                .map_err(|_| HostError::Invariant(V3_ENCODE))?,
            ),
            None => None,
        };
        // 3. The snapshot, projected on clones of the three views.
        let read = read_world(
            self.history.world(),
            tick,
            grants,
            &v3.fact_grants,
            &session.control,
        );
        let mut view = v3.view.clone();
        let mut facts = v3.facts.clone();
        let mut positions = blob.positions.clone();
        let projection = project_snapshot_v4(
            &mut view,
            &mut facts,
            &mut positions,
            &read.viewer(epoch),
            &read.fact_context(),
        )
        .map_err(|_| HostError::Invariant("v3 snapshot projection failed"))?;
        let frames = transfer_v3::plan_transfer(
            epoch,
            TransferId::new(transfer).expect("nonzero by the step-1 check"),
            tick,
            session.last_event_seq(),
            SNAPSHOT_SEGMENTS_PER_CHUNK,
            &projection.body,
        )
        .map_err(|_| HostError::Invariant(V3_ENCODE))?;
        // 4. The anchoring page, then C-6's two host ops.
        let rows = position_rows(self.history.world(), grants, &blob.withheld);
        let page = project_page_v4(
            &mut view,
            &mut facts,
            &mut positions,
            &read.viewer(epoch),
            &read.fact_context(),
            &rows,
        )
        .map_err(|_| HostError::Invariant(PAGE))?;
        let input = self.host_input(v3.rights);
        let clock = clock_op(&input, v3.fact_grants.host);
        let mut ops: Vec<DeltaOpV4> = page.ops;
        ops.push(DeltaOpV4::V3(clock.clone()));
        ops.push(DeltaOpV4::V3(host_facts_op(&input, v3.fact_grants.host)));
        let spans = codec_v4::frame_spans(&ops).map_err(|_| HostError::Invariant(V3_ENCODE))?;
        let mut deltas: Vec<(u64, Vec<u8>)> = Vec::new();
        let mut event_seq = session.next_event_seq;
        for span in spans {
            let bytes = codec_v4::encode_delta(&DeltaFrameV4 {
                lane: LANE_COMBAT,
                server_tick: tick,
                event_seq,
                ops: ops[span].to_vec(),
            })
            .map_err(|_| HostError::Invariant(V3_ENCODE))?;
            deltas.push((event_seq, bytes));
            event_seq = event_seq
                .checked_add(1)
                .ok_or(HostError::CounterExhausted)?;
        }
        let count = frames.len() + usize::from(cancel.is_some()) + deltas.len();
        let bytes = frames.iter().map(Vec::len).sum::<usize>()
            + cancel.as_ref().map_or(0, Vec::len)
            + deltas.iter().map(|(_, bytes)| bytes.len()).sum::<usize>();
        let ordinal_room = (u64::MAX - 1).saturating_sub(session.next_ordinal);
        if count as u64 > ordinal_room {
            return Err(HostError::CounterExhausted);
        }
        if !outbox_fits_v4(count, bytes) {
            return Err(HostError::Invariant("v4 plan exceeds the outbox bound"));
        }
        Ok(V3Stage {
            view,
            facts,
            positions: Some(positions),
            cancel,
            frames,
            deltas,
            transfer,
            tick,
            clock,
            image: host_facts_image(
                v3.rights,
                self.settings.auto_pause,
                v3.fact_grants.host,
                self.timer_epoch(),
            ),
        })
    }

    /// Ends a v3 session's deltas until its transfer ends (E-2): a frame the
    /// held-delta budget refused.
    fn close_throttle(&mut self, peer: PeerHandle) {
        if let Some(throttle) = self
            .sessions
            .get_mut(&peer)
            .and_then(|session| session.v3.as_mut())
            .and_then(|v3| v3.throttle.as_mut())
        {
            throttle.close();
        }
    }

    /// Moves `peer`'s outbox into its delivery log while the egress caps
    /// allow (C-7).
    fn pace(&mut self, peer: PeerHandle) {
        if let Some(session) = self.sessions.get_mut(&peer) {
            pace_session(&mut self.egress_bytes, &self.egress_caps, session);
        }
    }

    /// Stages a pending resync state if there is room.
    fn try_resync(&mut self, peer: PeerHandle) -> Result<(), HostError> {
        let session = self.sessions.get(&peer).ok_or(HostError::UnknownPeer)?;
        if !session.resync_pending {
            return Ok(());
        }
        let frames = self.state_frames(session)?;
        if !self.room(session, &frames) {
            return Err(HostError::QueueFull);
        }
        let session = self.sessions.get_mut(&peer).expect("checked above");
        push_frames(&mut self.egress_bytes, session, frames)?;
        session.resync_pending = false;
        Ok(())
    }

    // -- v3 publication (T141d) ----------------------------------------------

    /// One session's page for one operation, dispatching on its wire (B-5):
    /// a v3 session's is [`plan_v3_page`](Self::plan_v3_page), a v4 session's
    /// is [`plan_v4_page`](Self::plan_v4_page).
    fn plan_page(
        &self,
        session: &Session,
        events: &[HistoryEnvelope],
        receipt: Option<DeltaOpV3>,
        involved: Option<&BTreeSet<EntityId>>,
        heartbeat: bool,
    ) -> Result<PagePlan, HostError> {
        if session.v3.as_ref().is_some_and(|v3| v3.v4.is_some()) {
            self.plan_v4_page(session, events, receipt, involved, heartbeat)
        } else {
            self.plan_v3_page(session, events, receipt, involved, heartbeat)
        }
    }

    /// One v3 session's page for one operation (D-7), built on clones of its
    /// two views and so reading only: `[receipt?] ++ enters ++ events ++ rest
    /// of the page ++ [Clock?] ++ [HostFacts?]`, cut by `frame_spans` (H-6),
    /// one `event_seq` per span. `involved` (an accepted peer command's
    /// entities) asks for the session's capture view (D-10). `heartbeat` marks
    /// a running host's tick publication, which adds a due `Clock` (E-1).
    fn plan_v3_page(
        &self,
        session: &Session,
        events: &[HistoryEnvelope],
        receipt: Option<DeltaOpV3>,
        involved: Option<&BTreeSet<EntityId>>,
        heartbeat: bool,
    ) -> Result<PagePlan, HostError> {
        const PAGE: &str = "v3 page projection failed";
        let v3 = session.v3.as_ref().ok_or(HostError::NotV3Peer)?;
        let world = self.history.world();
        let tick = self.server_tick();
        let epoch = session.epoch;
        // (1) The contexts, with the `Despawned` events granted present and
        // despawn as the removals this page may read as `Despawned`.
        let mut despawned: Vec<EntityKey> = events
            .iter()
            .filter_map(|envelope| match &envelope.payload {
                HistoryEvent::Despawned { entity }
                    if lookup(&session.grants, *entity)
                        .is_some_and(|grant| grant.present && grant.despawn) =>
                {
                    Some(key_of(world, *entity))
                }
                _ => None,
            })
            .collect();
        despawned.sort();
        despawned.dedup();
        let read = read_world(
            world,
            tick,
            &session.grants,
            &v3.fact_grants,
            &session.control,
        )
        .with_despawned(despawned);
        // (2) The page, on clones of the two views.
        let mut view = v3.view.clone();
        let mut facts = v3.facts.clone();
        let page = project_page(
            &mut view,
            &mut facts,
            &read.viewer(epoch),
            &read.fact_context(),
        )
        .map_err(|_| HostError::Invariant(PAGE))?;
        // (3) The event ops: ids resolve against the ids live after the page
        // or, failing that, before it (D-8).
        let ids = id_map(world, &session.grants, &view, Some(&v3.view));
        let peer_view = PeerView {
            grants: &session.grants,
            map: &ids,
        };
        let candidates: Vec<EventCandidateV3> = events
            .iter()
            .filter_map(|envelope| {
                peer_view.candidate_v3(
                    &session.control,
                    v3.fact_grants.encounter.mode,
                    &envelope.payload,
                )
            })
            .collect();
        let mut event_ops: Vec<DeltaOpV3> = Vec::new();
        for chunk in candidates.chunks(MAX_DELTA_OPS) {
            event_ops.extend(project_events_v3(chunk).map_err(|_| HostError::Invariant(PAGE))?);
        }
        // (4) The host facts, current after auto-pause and the timer (D-12).
        let input = self.host_input(v3.rights);
        let clock = clock_op(&input, v3.fact_grants.host);
        let image = host_facts_image(
            v3.rights,
            self.settings.auto_pause,
            v3.fact_grants.host,
            self.timer_epoch(),
        );
        let heartbeat_due =
            heartbeat && tick.saturating_sub(v3.last_clock_tick) >= POLICY_CLOCK_HEARTBEAT_TICKS;
        let send_clock = heartbeat_due || v3.sent_clock.as_ref() != Some(&clock);
        let send_facts = v3.sent_host_facts != Some(image);
        let mut ops: Vec<DeltaOpV3> = Vec::new();
        ops.extend(receipt);
        ops.extend_from_slice(&page.ops[..page.enters]);
        ops.extend(event_ops);
        ops.extend_from_slice(&page.ops[page.enters..]);
        if send_clock {
            ops.push(clock.clone());
        }
        if send_facts {
            ops.push(host_facts_op(&input, v3.fact_grants.host));
        }
        // (5, 6) No ops: no frame. Else one frame per span.
        let mut frames: Vec<(u64, Vec<u8>)> = Vec::new();
        if !ops.is_empty() {
            let spans = codec_v3::frame_spans(&ops).map_err(|_| HostError::Invariant(V3_ENCODE))?;
            let mut event_seq = session.next_event_seq;
            for span in spans {
                let bytes = codec_v3::encode_delta(&DeltaFrameV3 {
                    lane: LANE_COMBAT,
                    server_tick: tick,
                    event_seq,
                    ops: ops[span].to_vec(),
                })
                .map_err(|_| HostError::Invariant(V3_ENCODE))?;
                frames.push((event_seq, bytes));
                event_seq = event_seq
                    .checked_add(1)
                    .ok_or(HostError::CounterExhausted)?;
            }
        }
        let capture = involved.filter(|_| !frames.is_empty()).map(|involved| {
            let after_ids = id_map(world, &session.grants, &view, None);
            let after = PeerView {
                grants: &session.grants,
                map: &after_ids,
            };
            CapturedView {
                epoch,
                health: after.health_entries(world, involved),
                turn: after.turn(world),
            }
        });
        Ok(PagePlan {
            view,
            facts,
            positions: None,
            frames,
            clock: send_clock.then_some(clock),
            image: send_facts.then_some(image),
            tick,
            capture,
        })
    }

    /// One v4 session's page for one operation (B-5, B-6): the v3 layout with
    /// `project_page_v4` on clones of the three views and B-4's rows, so the
    /// `Position` ops are the page's tail; a `Moved` event is disclosed only
    /// when the same page carries a granted row for its entity (Reading 17).
    fn plan_v4_page(
        &self,
        session: &Session,
        events: &[HistoryEnvelope],
        receipt: Option<DeltaOpV3>,
        involved: Option<&BTreeSet<EntityId>>,
        heartbeat: bool,
    ) -> Result<PagePlan, HostError> {
        const PAGE: &str = "v3 page projection failed";
        let v3 = session.v3.as_ref().ok_or(HostError::NotV3Peer)?;
        let blob = v3.v4.as_ref().ok_or(HostError::NotV4Peer)?;
        let world = self.history.world();
        let tick = self.server_tick();
        let epoch = session.epoch;
        let mut despawned: Vec<EntityKey> = events
            .iter()
            .filter_map(|envelope| match &envelope.payload {
                HistoryEvent::Despawned { entity }
                    if lookup(&session.grants, *entity)
                        .is_some_and(|grant| grant.present && grant.despawn) =>
                {
                    Some(key_of(world, *entity))
                }
                _ => None,
            })
            .collect();
        despawned.sort();
        despawned.dedup();
        let read = read_world(
            world,
            tick,
            &session.grants,
            &v3.fact_grants,
            &session.control,
        )
        .with_despawned(despawned);
        // (2) The page, on clones of the three views.
        let mut view = v3.view.clone();
        let mut facts = v3.facts.clone();
        let mut positions = blob.positions.clone();
        let rows = position_rows(world, &session.grants, &blob.withheld);
        let page = project_page_v4(
            &mut view,
            &mut facts,
            &mut positions,
            &read.viewer(epoch),
            &read.fact_context(),
            &rows,
        )
        .map_err(|_| HostError::Invariant(PAGE))?;
        // (3) The event ops: the v3 candidates wrapped, and `Moved` under the
        // post-page id and the page's position grant.
        let ids = id_map(world, &session.grants, &view, Some(&v3.view));
        let peer_view = PeerView {
            grants: &session.grants,
            map: &ids,
        };
        let candidates: Vec<EventCandidateV4> = events
            .iter()
            .filter_map(|envelope| match &envelope.payload {
                HistoryEvent::Moved { entity, points } => {
                    let mapped: Option<Vec<Point>> = points
                        .iter()
                        .map(|point| Point::new(point.map(|component| component.to_raw())))
                        .collect();
                    let key = key_of(world, *entity);
                    Some(EventCandidateV4::Moved {
                        entity: view.net_id(key),
                        points: mapped?,
                        disclose: rows.iter().any(|row| row.key == key && row.granted),
                    })
                }
                other => peer_view
                    .candidate_v3(&session.control, v3.fact_grants.encounter.mode, other)
                    .map(EventCandidateV4::V3),
            })
            .collect();
        let mut event_ops: Vec<DeltaOpV4> = Vec::new();
        for chunk in candidates.chunks(MAX_DELTA_OPS) {
            event_ops.extend(project_events_v4(chunk).map_err(|_| HostError::Invariant(PAGE))?);
        }
        // (4) The host facts, current after auto-pause and the timer (D-12).
        let input = self.host_input(v3.rights);
        let clock = clock_op(&input, v3.fact_grants.host);
        let image = host_facts_image(
            v3.rights,
            self.settings.auto_pause,
            v3.fact_grants.host,
            self.timer_epoch(),
        );
        let heartbeat_due =
            heartbeat && tick.saturating_sub(v3.last_clock_tick) >= POLICY_CLOCK_HEARTBEAT_TICKS;
        let send_clock = heartbeat_due || v3.sent_clock.as_ref() != Some(&clock);
        let send_facts = v3.sent_host_facts != Some(image);
        let mut ops: Vec<DeltaOpV4> = Vec::new();
        ops.extend(receipt.map(DeltaOpV4::V3));
        ops.extend_from_slice(&page.ops[..page.enters]);
        ops.extend(event_ops);
        ops.extend_from_slice(&page.ops[page.enters..]);
        if send_clock {
            ops.push(DeltaOpV4::V3(clock.clone()));
        }
        if send_facts {
            ops.push(DeltaOpV4::V3(host_facts_op(&input, v3.fact_grants.host)));
        }
        // (5, 6) No ops: no frame. Else one frame per span.
        let mut frames: Vec<(u64, Vec<u8>)> = Vec::new();
        if !ops.is_empty() {
            let spans = codec_v4::frame_spans(&ops).map_err(|_| HostError::Invariant(V3_ENCODE))?;
            let mut event_seq = session.next_event_seq;
            for span in spans {
                let bytes = codec_v4::encode_delta(&DeltaFrameV4 {
                    lane: LANE_COMBAT,
                    server_tick: tick,
                    event_seq,
                    ops: ops[span].to_vec(),
                })
                .map_err(|_| HostError::Invariant(V3_ENCODE))?;
                frames.push((event_seq, bytes));
                event_seq = event_seq
                    .checked_add(1)
                    .ok_or(HostError::CounterExhausted)?;
            }
        }
        let capture = involved.filter(|_| !frames.is_empty()).map(|involved| {
            let after_ids = id_map(world, &session.grants, &view, None);
            let after = PeerView {
                grants: &session.grants,
                map: &after_ids,
            };
            CapturedView {
                epoch,
                health: after.health_entries(world, involved),
                turn: after.turn(world),
            }
        });
        Ok(PagePlan {
            view,
            facts,
            positions: Some(positions),
            frames,
            clock: send_clock.then_some(clock),
            image: send_facts.then_some(image),
            tick,
            capture,
        })
    }

    /// What publication does for one v3 session (D-9), reading only: the page
    /// if its frames fit the egress room, else a restage, and a fence if
    /// either plan cannot be built. While the session's transfer is in flight
    /// the throttle decides first (E-2): too soon is [`V3Decision::Hold`]
    /// with nothing planned; an allowed page carries no event ops and no
    /// receipt, and one the held-delta budget refuses closes the session's
    /// deltas.
    fn decide_v3(
        &self,
        session: &Session,
        events: &[HistoryEnvelope],
        receipt: Option<DeltaOpV3>,
        involved: Option<&BTreeSet<EntityId>>,
        heartbeat: bool,
    ) -> V3Decision {
        let tick = self.server_tick();
        let throttle = session
            .v3
            .as_ref()
            .and_then(|v3| v3.throttle.as_ref())
            .filter(|_| session.in_flight.is_some());
        if let Some(throttle) = throttle {
            if throttle.gate(tick, 0, 0) != Gate::Open {
                return V3Decision::Hold { close: false };
            }
        }
        let (events, receipt) = if throttle.is_some() {
            (&[][..], None)
        } else {
            (events, receipt)
        };
        let Ok(plan) = self.plan_page(session, events, receipt, involved, heartbeat) else {
            return V3Decision::Fence;
        };
        let bytes: usize = plan.frames.iter().map(|(_, bytes)| bytes.len()).sum();
        if let Some(throttle) = throttle {
            if throttle.gate(tick, plan.frames.len(), bytes) != Gate::Open {
                return V3Decision::Hold { close: true };
            }
        }
        if self.room_for(session, plan.frames.len(), bytes) {
            return V3Decision::Deliver(plan);
        }
        match self.plan_stage(session, &session.grants, SnapshotCause::Resync) {
            Ok(stage) => V3Decision::Restage(stage),
            Err(_) => V3Decision::Fence,
        }
    }

    /// The decisions for every v3 session (`only` limits it to one), ascending
    /// handle. `origin` names the accepted command's originator, whose page
    /// leads with the `Applied` receipt.
    fn decide_v3_pages(
        &self,
        only: Option<PeerHandle>,
        events: &[HistoryEnvelope],
        origin: Option<(PeerHandle, u64)>,
        involved: Option<&BTreeSet<EntityId>>,
        heartbeat: bool,
    ) -> Vec<(PeerHandle, V3Decision)> {
        let tick = self.server_tick();
        self.sessions
            .iter()
            .filter(|(handle, session)| {
                session.v3.is_some() && only.is_none_or(|one| one == **handle)
            })
            .map(|(handle, session)| {
                let receipt = origin
                    .filter(|(originator, _)| originator == handle)
                    .map(|(_, seq)| receipt_op_v3(session.epoch, seq, tick, ReceiptV3::Applied));
                (
                    *handle,
                    self.decide_v3(session, events, receipt, involved, heartbeat),
                )
            })
            .collect()
    }

    /// Commits one decision: logs the page and installs its clones, stages the
    /// replacement snapshot, or fences the session (D-9).
    fn commit_v3(&mut self, handle: PeerHandle, decision: V3Decision) -> V3Outcome {
        match decision {
            V3Decision::Fence => {
                self.fence(handle);
                V3Outcome::Fenced
            }
            V3Decision::Hold { close } => {
                if close {
                    if let Some(throttle) = self
                        .sessions
                        .get_mut(&handle)
                        .and_then(|session| session.v3.as_mut())
                        .and_then(|v3| v3.throttle.as_mut())
                    {
                        throttle.close();
                    }
                }
                V3Outcome::Logged { receipt: None }
            }
            V3Decision::Restage(stage) => {
                let Some(session) = self.sessions.get_mut(&handle) else {
                    return V3Outcome::Fenced;
                };
                commit_v3_stage(
                    &mut self.egress_bytes,
                    &self.egress_caps,
                    session,
                    stage,
                    None,
                );
                V3Outcome::Staged
            }
            V3Decision::Deliver(plan) => {
                let Some(session) = self.sessions.get_mut(&handle) else {
                    return V3Outcome::Fenced;
                };
                let generation = session.generation;
                let first = session.next_ordinal;
                let frames: Vec<LoggedFrame> = plan
                    .frames
                    .into_iter()
                    .map(|(event_seq, bytes)| LoggedFrame {
                        ordinal: 0,
                        event_seq: Some(event_seq),
                        bytes,
                    })
                    .collect();
                let logged = !frames.is_empty();
                let logged_bytes: usize = frames.iter().map(|frame| frame.bytes.len()).sum();
                let logged_frames = frames.len();
                if push_frames(&mut self.egress_bytes, session, frames).is_err() {
                    self.fence(handle);
                    return V3Outcome::Fenced;
                }
                let v3 = session
                    .v3
                    .as_mut()
                    .expect("a v3 decision needs a v3 session");
                v3.view = plan.view;
                v3.facts = plan.facts;
                if let (Some(v4), Some(positions)) = (v3.v4.as_mut(), plan.positions) {
                    v4.positions = positions;
                }
                if let Some(throttle) = v3.throttle.as_mut() {
                    throttle.record(plan.tick, logged_frames, logged_bytes);
                }
                if let Some(clock) = plan.clock {
                    v3.sent_clock = Some(clock);
                    v3.last_clock_tick = plan.tick;
                }
                if let Some(image) = plan.image {
                    v3.sent_host_facts = Some(image);
                }
                V3Outcome::Logged {
                    receipt: logged.then_some((generation, first)),
                }
            }
        }
    }

    /// Publishes one operation to v3 sessions (`only` one, else every one,
    /// ascending by handle). A failure fences that session and never fails
    /// the operation, which has already committed (D-9).
    fn publish_v3(&mut self, only: Option<PeerHandle>, events: &[HistoryEnvelope]) {
        self.publish_v3_with(only, events, false);
    }

    /// [`publish_v3`](Self::publish_v3) for one operation; `heartbeat` marks
    /// a tick of a running host, whose page carries a due `Clock` (E-1).
    fn publish_v3_with(
        &mut self,
        only: Option<PeerHandle>,
        events: &[HistoryEnvelope],
        heartbeat: bool,
    ) {
        let decisions = self.decide_v3_pages(only, events, None, None, heartbeat);
        for (handle, decision) in decisions {
            self.commit_v3(handle, decision);
        }
    }

    /// Whether `op`'s publication is a running host's tick (E-1): only a tick
    /// of an unpaused host sends the heartbeat.
    fn heartbeat_for(&self, op: HostOp) -> bool {
        op == HostOp::Tick && self.paused.is_none()
    }

    // -- delivery ------------------------------------------------------------

    /// Every unacknowledged frame for `peer`, in delivery (ordinal) order;
    /// repeated calls return the same bytes until acknowledged. A snapshot
    /// session's log carries transfer frames in the same total order as its
    /// deltas. Stages a pending resync first ([`HostError::QueueFull`] when
    /// it still has no room). Callers that must route the two kinds apart use
    /// [`take_delivery_entries`](Self::take_delivery_entries).
    pub fn take_delivery(&mut self, peer: PeerHandle) -> Result<Vec<Vec<u8>>, HostError> {
        self.try_resync(peer)?;
        self.pace(peer);
        let session = self.sessions.get(&peer).ok_or(HostError::UnknownPeer)?;
        Ok(session
            .log
            .iter()
            .map(|frame| frame.bytes.clone())
            .collect())
    }

    /// As [`take_delivery`](Self::take_delivery), with each entry's ordinal
    /// and kind so an adapter picks a channel without reading frame bytes
    /// (T024 S§4).
    pub fn take_delivery_entries(
        &mut self,
        peer: PeerHandle,
    ) -> Result<Vec<DeliveryEntry>, HostError> {
        self.try_resync(peer)?;
        self.pace(peer);
        let session = self.sessions.get(&peer).ok_or(HostError::UnknownPeer)?;
        Ok(session
            .log
            .iter()
            .map(|frame| DeliveryEntry {
                ordinal: frame.ordinal,
                kind: if frame.event_seq.is_some() {
                    DeliveryKind::Delta
                } else {
                    DeliveryKind::Transfer
                },
                bytes: frame.bytes.clone(),
            })
            .collect())
    }

    /// Retires delivery entries through the delivery **ordinal** `through`.
    /// At or below the watermark is an idempotent no-op; past the last issued
    /// ordinal is [`HostError::FutureDeliveryCursor`]. In a `bind_peer`
    /// session every ordinal equals its entry's `event_seq`, so nothing
    /// changes there.
    pub fn acknowledge_delivery(
        &mut self,
        peer: PeerHandle,
        through: u64,
    ) -> Result<(), HostError> {
        let session = self.sessions.get_mut(&peer).ok_or(HostError::UnknownPeer)?;
        let last = session.next_ordinal - 1;
        if through > last {
            return Err(HostError::FutureDeliveryCursor {
                requested: through,
                last,
            });
        }
        if through <= session.delivered {
            return Ok(());
        }
        while session
            .log
            .front()
            .is_some_and(|frame| frame.ordinal <= through)
        {
            let frame = session.log.pop_front().expect("checked front");
            session.log_bytes -= frame.bytes.len();
            self.egress_bytes -= frame.bytes.len();
        }
        session.delivered = through;
        // The freed room lets a v3 session's outbox move on (C-7).
        pace_session(&mut self.egress_bytes, &self.egress_caps, session);
        Ok(())
    }

    /// The snapshot session's transfer ledger, or `Ok(None)` for a
    /// `bind_peer` session; `Err(UnknownPeer)` if unbound.
    pub fn transfer_state(&self, peer: PeerHandle) -> Result<Option<TransferState>, HostError> {
        let session = self.sessions.get(&peer).ok_or(HostError::UnknownPeer)?;
        if !session.snapshot {
            return Ok(None);
        }
        Ok(Some(TransferState {
            next_transfer: session.next_transfer,
            in_flight: session.in_flight,
        }))
    }

    // -- samples (T037c) -----------------------------------------------------

    /// The sample datagrams of the last committed tick not yet taken (C-6).
    ///
    /// Precedence: [`UnknownPeer`](HostError::UnknownPeer), then
    /// [`NotV4Peer`](HostError::NotV4Peer); taking them empties the queue and
    /// frees its egress. A closed host has no sessions, so it is
    /// `UnknownPeer`.
    pub fn take_samples(&mut self, peer: PeerHandle) -> Result<Vec<Vec<u8>>, HostError> {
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
        let taken: Vec<Vec<u8>> = v4.samples.drain(..).collect();
        let bytes: usize = taken.iter().map(Vec::len).sum();
        self.egress_bytes -= bytes;
        Ok(taken)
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
    /// One upstream transfer frame (S§9): `Published` or `Resync`, decoded by
    /// `crpg_net::codec_transfer::decode_up`. Refusals are a disposition and
    /// change nothing but the shared intent rate tokens; an honoured `Resync`
    /// stages a fresh snapshot transfer atomically.
    pub fn ingest_transfer(
        &mut self,
        peer: PeerHandle,
        bytes: &[u8],
        now_ms: u64,
    ) -> Result<TransferDisposition, HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        self.check_time(now_ms)?;
        self.last_now_ms = now_ms;

        enum Effect {
            Reply(TransferDisposition),
            Resync {
                grants: DisclosureGrants,
                map: BTreeMap<EntityId, NetId>,
                next_net: u64,
            },
            ResyncV3,
        }

        let effect = {
            let Some(session) = self.sessions.get_mut(&peer) else {
                return Ok(TransferDisposition::Refused(TransferRefusal::Unbound));
            };
            if !session.snapshot {
                return Ok(TransferDisposition::Refused(
                    TransferRefusal::NotSnapshotPeer,
                ));
            }
            // Both budgets deduct per attempt, so neither short-circuits the
            // other (exactly `ingest`'s rule).
            let frames_ok = session.intent_frames.consume(now_ms, 1);
            let bytes_ok = session.intent_bytes.consume(now_ms, bytes.len() as u64);
            if !frames_ok || !bytes_ok {
                return Ok(TransferDisposition::Refused(TransferRefusal::RateLimited));
            }
            // A v3 session speaks `0x82` only (C-9); a `0x81` frame is
            // malformed there, as a `0x82` frame is on a v2 snapshot session.
            let decoded = if session.v3.is_some() {
                transfer_v3::decode_up(bytes)
            } else {
                codec_transfer::decode_up(bytes)
            };
            let message = match decoded {
                Ok(message) => message,
                Err(_) => {
                    return Ok(TransferDisposition::Refused(TransferRefusal::Malformed));
                }
            };
            let epoch = match &message {
                TransferUp::Published { epoch, .. } | TransferUp::Resync { epoch, .. } => *epoch,
            };
            if epoch != session.epoch {
                return Ok(TransferDisposition::Refused(TransferRefusal::WrongEpoch));
            }
            match message {
                TransferUp::Published { transfer, .. } => {
                    let t = transfer.get();
                    let issued = session.next_transfer - 1;
                    if session.in_flight == Some(t) {
                        session.in_flight = None;
                        if let Some(v3) = session.v3.as_mut() {
                            v3.throttle = None;
                        }
                        Effect::Reply(TransferDisposition::Published)
                    } else if t <= issued {
                        Effect::Reply(TransferDisposition::Stale)
                    } else {
                        Effect::Reply(TransferDisposition::Refused(
                            TransferRefusal::UnknownTransfer,
                        ))
                    }
                }
                TransferUp::Resync { after, .. } => {
                    let issued = session.next_transfer - 1;
                    let a = after.map_or(0, TransferId::get);
                    if a > issued {
                        Effect::Reply(TransferDisposition::Refused(
                            TransferRefusal::UnknownTransfer,
                        ))
                    } else if session.v3.is_some() {
                        Effect::ResyncV3
                    } else {
                        Effect::Resync {
                            grants: session.grants.clone(),
                            map: session.map.clone(),
                            next_net: session.next_net,
                        }
                    }
                }
            }
        };

        match effect {
            Effect::Reply(reply) => Ok(reply),
            Effect::Resync {
                grants,
                map,
                next_net,
            } => {
                self.stage_snapshot(peer, grants, map, next_net, SnapshotCause::Resync)?;
                Ok(TransferDisposition::Resynced)
            }
            Effect::ResyncV3 => {
                let session = self.sessions.get(&peer).ok_or(HostError::UnknownPeer)?;
                let stage = self.plan_stage(session, &session.grants, SnapshotCause::Resync)?;
                let session = self.sessions.get_mut(&peer).expect("checked above");
                commit_v3_stage(
                    &mut self.egress_bytes,
                    &self.egress_caps,
                    session,
                    stage,
                    None,
                );
                Ok(TransferDisposition::Resynced)
            }
        }
    }

    /// The retained retry-cache status for `seq`, if still cached. It keeps
    /// the frozen v1 type: a v3 code `21..=29` reads `IllegalAction` and `30`
    /// reads `NotAuthorized` (T141 Reading 17); see
    /// [`cached_status_v3`](Self::cached_status_v3) for the exact code.
    pub fn cached_status(
        &self,
        peer: PeerHandle,
        seq: u64,
    ) -> Result<Option<ReceiptStatus>, HostError> {
        let session = self.sessions.get(&peer).ok_or(HostError::UnknownPeer)?;
        Ok(session
            .cache
            .iter()
            .find(|entry| entry.seq == seq)
            .map(|entry| trusted_status(entry.status)))
    }

    /// The retained retry-cache status for `seq` with its exact v3 code, if
    /// still cached (T141d D-4). Precedence: [`UnknownPeer`](HostError::UnknownPeer),
    /// then [`NotV3Peer`](HostError::NotV3Peer) for a v1/v2 session.
    pub fn cached_status_v3(
        &self,
        peer: PeerHandle,
        seq: u64,
    ) -> Result<Option<ReceiptV3>, HostError> {
        let session = self.sessions.get(&peer).ok_or(HostError::UnknownPeer)?;
        if session.v3.is_none() {
            return Err(HostError::NotV3Peer);
        }
        Ok(session
            .cache
            .iter()
            .find(|entry| entry.seq == seq)
            .map(|entry| entry.status))
    }

    // -- captures ------------------------------------------------------------

    /// The `Command` entries of the page
    /// [`read_capture_entries`](Self::read_capture_entries) returns for the
    /// same arguments, in order (a page may hold fewer than `limit` records
    /// when host records sit in it). Inert: advances nothing.
    pub fn read_captures(
        &self,
        after: u64,
        limit: usize,
    ) -> Result<Vec<CapturedRecord>, HostError> {
        Ok(self
            .read_capture_entries(after, limit)?
            .into_iter()
            .filter_map(|entry| match entry {
                CaptureEntry::Command(record) => Some(record),
                CaptureEntry::Host(_) => None,
            })
            .collect())
    }

    /// Up to `limit` cloned entries with `capture_seq > after`, in order: the
    /// same cursor rules and errors as [`read_captures`](Self::read_captures).
    /// Inert: advances nothing.
    pub fn read_capture_entries(
        &self,
        after: u64,
        limit: usize,
    ) -> Result<Vec<CaptureEntry>, HostError> {
        if limit == 0 || limit > MAX_CAPTURE_PAGE {
            return Err(HostError::InvalidPageLimit { limit });
        }
        if after < self.capture_acknowledged {
            return Err(HostError::StaleCaptureCursor {
                requested: after,
                acknowledged: self.capture_acknowledged,
            });
        }
        if after > self.last_capture {
            return Err(HostError::FutureCaptureCursor {
                requested: after,
                last: self.last_capture,
            });
        }
        let skip = (after - self.capture_acknowledged) as usize;
        Ok(self
            .captures
            .iter()
            .skip(skip)
            .take(limit)
            .cloned()
            .collect())
    }

    /// Advances the capture watermark through `through`, retiring the
    /// prefix and freeing capture bytes. At or below the watermark is an
    /// idempotent no-op; past the last capture is
    /// [`HostError::FutureCaptureCursor`].
    pub fn acknowledge_captures(&mut self, through: u64) -> Result<(), HostError> {
        if through > self.last_capture {
            return Err(HostError::FutureCaptureCursor {
                requested: through,
                last: self.last_capture,
            });
        }
        if through <= self.capture_acknowledged {
            return Ok(());
        }
        let drop = (through - self.capture_acknowledged) as usize;
        for _ in 0..drop {
            self.captures.pop_front();
            let len = self
                .capture_lens
                .pop_front()
                .expect("lengths track records");
            self.capture_bytes -= len;
        }
        self.capture_acknowledged = through;
        Ok(())
    }

    /// The capture acknowledgement watermark.
    pub fn capture_acknowledged(&self) -> u64 {
        self.capture_acknowledged
    }

    /// The last issued capture sequence (0 before the first).
    pub fn last_capture(&self) -> u64 {
        self.last_capture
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

    /// B-5 (T166b): one step of every admitted approach, after the lane-1
    /// window and before the timer, paused or not.
    ///
    /// Each actor's entry is dropped when the fight, a party or the entry's
    /// peer no longer supports it, or when its given order has ended; a
    /// surviving one either halts its walk and gives the standing order, or
    /// walks toward the AI's standoff point. Every host-operation error leaves
    /// the entry unchanged, and the step never returns an error.
    fn approach_step(&mut self) {
        if self.approaches.is_empty() {
            return;
        }
        let actors: Vec<EntityId> = self.approaches.keys().copied().collect();
        for actor in actors {
            let Some(entry) = self.approaches.get(&actor).copied() else {
                continue;
            };
            let drop = {
                let world = self.history.world();
                let running = world.combat().is_some_and(|combat| {
                    combat.mode == EncounterMode::RealTime
                        && combat
                            .clock
                            .is_some_and(|clock| clock.elapsed < crpg_sim::RT_CLOCK_MAX)
                        && crpg_sim::fight_is_live(world)
                });
                let parties = world
                    .combatants()
                    .get(actor)
                    .is_some_and(|state| !state.dead())
                    && world
                        .combatants()
                        .get(entry.target)
                        .is_some_and(|state| !state.dead());
                let controlled = self
                    .sessions
                    .get(&entry.peer)
                    .is_some_and(|session| session.control.binary_search(&actor).is_ok());
                let kept = !entry.ordered
                    || world
                        .combatants()
                        .get(actor)
                        .and_then(|state| state.order())
                        .is_some_and(|order| {
                            order.ability == entry.ability && order.target == entry.target
                        });
                !running || !parties || !controlled || !kept
            };
            if drop {
                self.approaches.remove(&actor);
                continue;
            }
            let action = CombatAction::UseAbility {
                actor,
                ability: entry.ability,
                target: entry.target,
            };
            match validate_action(self.history.world(), &action) {
                Ok(()) => {
                    let routed = {
                        let world = self.history.world();
                        world
                            .movers()
                            .get(actor)
                            .is_some_and(|mover| mover.route().is_some())
                    };
                    if routed {
                        let _ = self.halt(actor);
                    }
                    if !entry.ordered && self.host_action(&action).is_ok() {
                        if let Some(stored) = self.approaches.get_mut(&actor) {
                            stored.ordered = true;
                        }
                    }
                }
                Err(CombatError::OutOfRange) => {
                    let destination = {
                        let world = self.history.world();
                        let mesh = self.nav.as_ref().map(|nav| &nav.mesh);
                        crpg_ai::approach_destination(
                            world,
                            actor,
                            entry.ability,
                            entry.target,
                            mesh,
                        )
                    };
                    if let Some(destination) = destination {
                        let _ = self.move_to(actor, destination);
                    }
                }
                Err(_) => {}
            }
        }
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

// ---------------------------------------------------------------------------
// Helpers.
// ---------------------------------------------------------------------------

/// The identity codec-to-receipt map (§3 step 1).
fn map_codec(error: CodecError) -> RejectionCode {
    match error {
        CodecError::FrameTooLarge => RejectionCode::FrameTooLarge,
        CodecError::UnsupportedVersion => RejectionCode::UnsupportedVersion,
        CodecError::WrongDirection => RejectionCode::WrongDirection,
        CodecError::UnknownMessage => RejectionCode::UnknownMessage,
        CodecError::Malformed => RejectionCode::Malformed,
        CodecError::LimitExceeded => RejectionCode::LimitExceeded,
    }
}

/// The same map in v3's code vocabulary: lane 1's refusals carry exact v3
/// codes (T026p Reading 3 reuses them; no code is added).
fn move_codec_code(error: CodecError) -> CodeV3 {
    CodeV3::from_u8(map_codec(error).as_u8()).expect("every codec error has a v3 code")
}

fn receipt_op(
    epoch: [u8; 16],
    seq: u64,
    processed_tick: u64,
    status: ReceiptStatus,
) -> protocol_v2::DeltaOp {
    protocol_v2::DeltaOp::Legacy(protocol::DeltaOp::Receipt {
        epoch,
        lane: LANE_COMBAT,
        seq,
        processed_tick,
        status,
    })
}

fn health_op(entry: &CapturedHealth) -> protocol_v2::DeltaOp {
    protocol_v2::DeltaOp::Legacy(protocol::DeltaOp::Health {
        entity: entry.entity,
        health: entry.health,
        max_health: entry.max_health,
        dead: entry.dead,
    })
}

fn turn_op(turn: &CapturedTurn) -> protocol_v2::DeltaOp {
    protocol_v2::DeltaOp::Legacy(protocol::DeltaOp::Turn {
        active: turn.active,
        round: turn.round,
    })
}

/// Encodes one frame with the selected version's codec. A V1 host only ever
/// builds `Legacy` ops; anything else is an invariant failure.
fn encode_frame(
    protocol: ProtocolSelection,
    server_tick: u64,
    event_seq: u64,
    ops: &[protocol_v2::DeltaOp],
) -> Result<Vec<u8>, HostError> {
    let encoded = match protocol {
        ProtocolSelection::V1 => {
            let mut legacy = Vec::with_capacity(ops.len());
            for op in ops {
                match op {
                    protocol_v2::DeltaOp::Legacy(op) => legacy.push(op.clone()),
                    _ => return Err(HostError::Invariant("v2 event op on a v1 host")),
                }
            }
            codec::encode_delta(&protocol::DeltaFrame {
                lane: LANE_COMBAT,
                server_tick,
                event_seq,
                ops: legacy,
            })
        }
        ProtocolSelection::V2 => codec_v2::encode_delta(&protocol_v2::DeltaFrame {
            lane: LANE_COMBAT,
            server_tick,
            event_seq,
            ops: ops.to_vec(),
        }),
    };
    encoded.map_err(|_| HostError::Invariant("host frame failed to encode"))
}

fn push_frames(
    host_total: &mut usize,
    session: &mut Session,
    frames: Vec<LoggedFrame>,
) -> Result<(), HostError> {
    for mut frame in frames {
        frame.ordinal = session.next_ordinal;
        session.next_ordinal = session
            .next_ordinal
            .checked_add(1)
            .ok_or(HostError::CounterExhausted)?;
        if let Some(event_seq) = frame.event_seq {
            debug_assert_eq!(event_seq, session.next_event_seq);
            session.next_event_seq = session
                .next_event_seq
                .checked_add(1)
                .ok_or(HostError::CounterExhausted)?;
        }
        session.log_bytes += frame.bytes.len();
        *host_total += frame.bytes.len();
        session.log.push_back(frame);
    }
    Ok(())
}

/// What the in-flight throttle says of one receipt frame of `bytes` bytes at
/// `tick`: [`Gate::Open`] when the session is not a v3 session or its transfer
/// is not in flight (E-2).
fn receipt_gate(session: &Session, tick: u64, bytes: usize) -> Gate {
    session
        .v3
        .as_ref()
        .and_then(|v3| v3.throttle.as_ref())
        .filter(|_| session.in_flight.is_some())
        .map_or(Gate::Open, |throttle| throttle.gate(tick, 1, bytes))
}

/// Counts one logged receipt frame of `bytes` bytes at `tick` toward a v3
/// session's in-flight allowance (E-2).
fn record_throttle(session: &mut Session, tick: u64, bytes: usize) {
    if let Some(throttle) = session.v3.as_mut().and_then(|v3| v3.throttle.as_mut()) {
        throttle.record(tick, 1, bytes);
    }
}

/// The `Invariant` text of a v3 frame that failed to encode.
const V3_ENCODE: &str = "v3 frame failed to encode";

/// C-5 step 5: installs a planned staging on a v3 session. It cannot fail.
/// `grants`, when given, are a narrowing's new disclosure grants and are
/// installed first. The log is discarded (and acknowledged, so the ordinals
/// stay gapless), the outbox becomes `[Cancel?, Begin, Chunk..., deltas...]`,
/// and pacing (C-7) logs what the egress caps allow. A v4 staging's deltas are
/// the anchoring page's frames, in order (B-7, B-8).
fn commit_v3_stage(
    egress_bytes: &mut usize,
    caps: &QueueCaps,
    session: &mut Session,
    stage: V3Stage,
    grants: Option<DisclosureGrants>,
) {
    if let Some(grants) = grants {
        session.grants = grants;
    }
    *egress_bytes -= session.log_bytes;
    session.log.clear();
    session.log_bytes = 0;
    session.delivered = session.next_ordinal - 1;
    session.in_flight = Some(stage.transfer);
    session.next_transfer += 1;
    if let Some((last, _)) = stage.deltas.last() {
        session.next_event_seq = last.saturating_add(1);
    }
    let delta_frames = stage.deltas.len();
    let delta_bytes: usize = stage.deltas.iter().map(|(_, bytes)| bytes.len()).sum();
    let V3Stage {
        view,
        facts,
        positions,
        cancel,
        frames,
        deltas,
        tick,
        clock,
        image,
        ..
    } = stage;
    let v3 = session
        .v3
        .as_mut()
        .expect("a v3 staging needs a v3 session");
    v3.view = view;
    v3.facts = facts;
    if let (Some(v4), Some(positions)) = (v3.v4.as_mut(), positions) {
        v4.positions = positions;
    }
    v3.outbox.clear();
    let transfer_frames = cancel.into_iter().chain(frames);
    v3.outbox.extend(transfer_frames.map(|bytes| OutboxEntry {
        event_seq: None,
        bytes,
    }));
    v3.outbox
        .extend(deltas.into_iter().map(|(event_seq, bytes)| OutboxEntry {
            event_seq: Some(event_seq),
            bytes,
        }));
    v3.sent_clock = Some(clock);
    v3.sent_host_facts = Some(image);
    v3.last_clock_tick = tick;
    // A staging restarts the throttle; every staged delta frame counts toward
    // the budget (E-2).
    v3.throttle = Some(Throttle::new(tick, delta_frames, delta_bytes));
    pace_session(egress_bytes, caps, session);
}

/// C-7: moves a v3 session's outbox entries, front first, into its delivery
/// log while each fits the egress caps, assigning ordinals in order. It stops
/// at the first entry that does not fit. A delta's `event_seq` was taken when
/// it was built, so nothing here advances `next_event_seq`.
fn pace_session(egress_bytes: &mut usize, caps: &QueueCaps, session: &mut Session) {
    let Some(v3) = session.v3.as_mut() else {
        return;
    };
    // Lane-1 frames and bytes count beside the delivery log (C-7).
    let (lane1_frames, lane1_bytes) = v3.v4.as_ref().map_or((0, 0), |v4| v4.lane1_egress());
    while let Some(front) = v3.outbox.front() {
        let len = front.bytes.len();
        let fits = session.log.len() + lane1_frames < caps.per_peer_frames
            && session.log_bytes + lane1_bytes + len <= caps.per_peer_bytes
            && *egress_bytes + len <= caps.host_bytes;
        let Some(next) = session.next_ordinal.checked_add(1) else {
            break;
        };
        if !fits {
            break;
        }
        let entry = v3.outbox.pop_front().expect("checked front");
        session.log.push_back(LoggedFrame {
            ordinal: session.next_ordinal,
            event_seq: entry.event_seq,
            bytes: entry.bytes,
        });
        session.next_ordinal = next;
        session.log_bytes += len;
        *egress_bytes += len;
    }
}

/// C-5: one v4 session's sample datagrams for `tick`, or none for a session
/// that is not v4 or whose projection failed. Reads `World`, mutates only the
/// position memory.
fn project_session_samples(
    session: &mut Session,
    world: &World,
    tick: u64,
    refresh: bool,
) -> Vec<Vec<u8>> {
    let Session { grants, v3, .. } = session;
    let Some(v3) = v3.as_mut() else {
        return Vec::new();
    };
    let Some(v4) = v3.v4.as_mut() else {
        return Vec::new();
    };
    let rows = position_rows(world, grants, &v4.withheld);
    let Ok(entries) = project_samples(&v3.view, &mut v4.positions, &rows, refresh) else {
        return Vec::new();
    };
    // D-12: samples echo the highest lane-1 sequence receipted to this peer.
    movement_v4::sample_datagrams(tick, v4.lane.processed_seq, &entries).unwrap_or_default()
}

/// C-5/C-7: replaces a v4 session's sample queue with `datagrams`, freeing the
/// old queue's egress first and queueing the new datagrams only if all of them
/// fit the session's egress room beside its delivery log, released receipts
/// and slot reservations (T037d).
fn queue_samples(
    session: &mut Session,
    egress_bytes: &mut usize,
    caps: &QueueCaps,
    datagrams: Vec<Vec<u8>>,
) {
    let (log_frames, log_bytes) = (session.log.len(), session.log_bytes);
    let old: usize = session
        .v3
        .as_ref()
        .and_then(|v3| v3.v4.as_ref())
        .map_or(0, |v4| v4.samples.iter().map(Vec::len).sum());
    *egress_bytes -= old;
    let Some(v4) = session.v3.as_mut().and_then(|v3| v3.v4.as_mut()) else {
        return;
    };
    v4.samples.clear();
    // The lane's other frames and bytes (receipts, reservations) share the
    // same room.
    let (lane_frames, lane_bytes) = v4.lane.egress();
    let frames = datagrams.len();
    let bytes: usize = datagrams.iter().map(Vec::len).sum();
    if log_frames + lane_frames + frames > caps.per_peer_frames
        || log_bytes + lane_bytes + bytes > caps.per_peer_bytes
        || *egress_bytes + bytes > caps.host_bytes
    {
        return;
    }
    v4.samples = datagrams.into();
    *egress_bytes += bytes;
}

/// A fact-grant vector within its bound, sorted by entity, with no entity
/// twice (C-1, C-4).
pub(crate) fn normalize_fact_grants(facts: FactGrants) -> Result<FactGrants, HostError> {
    if facts.entities.len() > MAX_GRANT_IDENTITIES {
        return Err(HostError::InvalidGrants);
    }
    let mut facts = facts;
    facts.entities.sort_by_key(|grant| grant.entity);
    if facts
        .entities
        .windows(2)
        .any(|pair| pair[0].entity == pair[1].entity)
    {
        return Err(HostError::InvalidGrants);
    }
    Ok(facts)
}

/// Spends one failure response (both budgets deduct per attempt).
fn try_consume_failure(session: &mut Session, now_ms: u64, len: usize) -> bool {
    let frames_ok = session.fail_frames.consume(now_ms, 1);
    let bytes_ok = session.fail_bytes.consume(now_ms, len as u64);
    frames_ok && bytes_ok
}

/// Inserts one entry, evicting the oldest first to stay within the
/// 256-entry / 2-MiB ledger (the cache's retirement path).
fn cache_insert(session: &mut Session, entry: CacheEntry) {
    while session.cache.len() >= POLICY_RETRY_CACHE_PER_PEER_LANE
        || session.cache_bytes + entry.bytes > POLICY_RETRY_CACHE_BYTES_PER_PEER_LANE
    {
        match session.cache.pop_front() {
            Some(old) => session.cache_bytes -= old.bytes,
            None => break,
        }
    }
    session.cache_bytes += entry.bytes;
    session.cache.push_back(entry);
}

pub(crate) fn normalize_control(control: ControlGrant) -> Result<Vec<EntityId>, HostError> {
    if control.actors.len() > MAX_CONTROLLED_PER_PEER {
        return Err(HostError::InvalidControl);
    }
    let mut actors = control.actors;
    actors.sort();
    actors.dedup();
    Ok(actors)
}

pub(crate) fn normalize_grants(grants: DisclosureGrants) -> Result<DisclosureGrants, HostError> {
    if grants.entities.len() > MAX_GRANT_IDENTITIES
        || grants.abilities.len() > MAX_GRANT_IDENTITIES
        || grants.encounters.len() > MAX_GRANT_IDENTITIES
    {
        return Err(HostError::InvalidGrants);
    }
    let mut grants = grants;
    grants.entities.sort_by_key(|entry| entry.entity);
    grants.abilities.sort();
    grants.encounters.sort();
    let duplicate_entity = grants
        .entities
        .windows(2)
        .any(|pair| pair[0].entity == pair[1].entity);
    let duplicate_ability = grants.abilities.windows(2).any(|pair| pair[0] == pair[1]);
    let duplicate_encounter = grants.encounters.windows(2).any(|pair| pair[0] == pair[1]);
    if duplicate_entity || duplicate_ability || duplicate_encounter {
        return Err(HostError::InvalidGrants);
    }
    Ok(grants)
}

fn disclosure_flags(entry: &EntityDisclosure) -> [bool; 10] {
    [
        entry.present,
        entry.health,
        entry.spawn,
        entry.despawn,
        entry.died,
        entry.action_actor,
        entry.action_target,
        entry.action_outcome,
        entry.action_damage,
        entry.turn_start,
    ]
}

fn lookup(grants: &DisclosureGrants, entity: EntityId) -> Option<&EntityDisclosure> {
    grants
        .entities
        .binary_search_by_key(&entity, |entry| entry.entity)
        .ok()
        .map(|index| &grants.entities[index])
}

/// Whether `new` removes anything `old` permitted.
pub(crate) fn is_narrowing(old: &DisclosureGrants, new: &DisclosureGrants) -> bool {
    for entry in &old.entities {
        let before = disclosure_flags(entry);
        let after = lookup(new, entry.entity).map_or([false; 10], disclosure_flags);
        if before.iter().zip(after).any(|(was, now)| *was && !now) {
            return true;
        }
    }
    old.abilities
        .iter()
        .any(|id| new.abilities.binary_search(id).is_err())
        || old
            .encounters
            .iter()
            .any(|id| new.encounters.binary_search(id).is_err())
        || (old.turn_round && !new.turn_round)
        || (old.encounter_end && !new.encounter_end)
        || (old.turn_state && !new.turn_state)
}

/// The live entity map for `grants`: kept ids stay, newly present live
/// entities mint the next never-reused ids in ascending `EntityId` order,
/// revoked ids retire.
fn plan_map(
    current: &BTreeMap<EntityId, NetId>,
    mut next_net: u64,
    grants: &DisclosureGrants,
    world: &World,
) -> Result<(BTreeMap<EntityId, NetId>, u64), HostError> {
    let mut map = BTreeMap::new();
    for entry in &grants.entities {
        if !entry.present || !world.contains(entry.entity) {
            continue;
        }
        let net = match current.get(&entry.entity) {
            Some(net) => *net,
            None => {
                if next_net == u64::MAX {
                    return Err(HostError::CounterExhausted);
                }
                let net = NetId::new(next_net).ok_or(HostError::Invariant("zero NetId"))?;
                next_net += 1;
                net
            }
        };
        map.insert(entry.entity, net);
    }
    debug_assert!(map.len() <= MAX_MAPPED_PER_PEER);
    Ok((map, next_net))
}

/// §3 step 5: resolve actor/target through the peer's live map, disclosure
/// and control; `None` is the single public `NotAuthorized`.
fn resolve_action(session: &Session, frame: &Frame) -> Option<Resolved> {
    let actor = *session.reverse.get(&frame.actor)?;
    let actor_grant = lookup(&session.grants, actor)?;
    if !(actor_grant.present && actor_grant.action_actor) {
        return None;
    }
    if session.control.binary_search(&actor).is_err() {
        return None;
    }
    let action = match frame.body {
        IntentBodyV4::DeclareAction { ability, target } => {
            let target = *session.reverse.get(&target)?;
            let target_grant = lookup(&session.grants, target)?;
            if !(target_grant.present && target_grant.action_target) {
                return None;
            }
            CombatAction::UseAbility {
                actor,
                ability,
                target,
            }
        }
        IntentBodyV4::EndTurn => CombatAction::EndTurn { actor },
        _ => return None,
    };
    Some(Resolved {
        actor,
        intent: Intent::Action(action),
    })
}

/// D-2: resolves a v3 intent through the session's `InterestView`: the actor
/// must be mapped, granted present and `action_actor`, and controlled, else
/// `NotAuthorized`; then the body (`Pause` and `Unpause` need their right,
/// else `NoPauseRight`; `RequestMode` needs `pause`, else `NotAuthorized`).
fn resolve_v3(
    world: &World,
    session: &Session,
    v3: &V3Session,
    frame: &Frame,
) -> Result<Resolved, CodeV3> {
    let deny = CodeV3::NotAuthorized;
    let area = world.area().unwrap_or(HOST_UNBOUND_AREA);
    let entity_of = |net: NetId| {
        v3.view
            .entity(net)
            .filter(|key| key.area == area)
            .map(|key| key.entity)
    };
    let actor = entity_of(frame.actor).ok_or(deny)?;
    let grant = lookup(&session.grants, actor).ok_or(deny)?;
    if !(grant.present && grant.action_actor) || session.control.binary_search(&actor).is_err() {
        return Err(deny);
    }
    let intent = match frame.body {
        IntentBodyV4::DeclareAction { ability, target } => {
            let target = entity_of(target).ok_or(deny)?;
            let grant = lookup(&session.grants, target).ok_or(deny)?;
            if !(grant.present && grant.action_target) {
                return Err(deny);
            }
            Intent::Action(CombatAction::UseAbility {
                actor,
                ability,
                target,
            })
        }
        IntentBodyV4::EndTurn => Intent::Action(CombatAction::EndTurn { actor }),
        IntentBodyV4::Stop => Intent::Action(CombatAction::Stop { actor }),
        IntentBodyV4::Pause if v3.rights.pause => Intent::Pause,
        IntentBodyV4::Unpause if v3.rights.unpause => Intent::Unpause,
        IntentBodyV4::Pause | IntentBodyV4::Unpause => return Err(CodeV3::NoPauseRight),
        IntentBodyV4::RequestMode { mode } if v3.rights.pause => Intent::Mode(sim_mode(mode)),
        IntentBodyV4::RequestMode { .. } => return Err(deny),
        // B-2: `DeclareMove` resolves its actor as any other v4 intent and is
        // then a move request with the raw destination (C-1); a v3 session
        // can never decode it.
        IntentBodyV4::DeclareMove { destination } => {
            Intent::Move(destination.raw().map(Fx16_16::from_raw))
        }
    };
    Ok(Resolved { actor, intent })
}

/// D-2: resolves a lane-1 intent's actor through the session's `InterestView`
/// (T141 D-2's actor rule): mapped in this area, granted `present` and
/// `action_actor`, and controlled.
fn resolve_move_actor(world: &World, session: &Session, actor_net: NetId) -> Option<EntityId> {
    let v3 = session.v3.as_ref()?;
    let area = world.area().unwrap_or(HOST_UNBOUND_AREA);
    let entity = v3
        .view
        .entity(actor_net)
        .filter(|key| key.area == area)
        .map(|key| key.entity)?;
    let grant = lookup(&session.grants, entity)?;
    if !(grant.present && grant.action_actor) {
        return None;
    }
    session.control.binary_search(&entity).ok().map(|_| entity)
}

/// The lane-1 state of a v4 session.
fn lane_of(session: &Session) -> Option<&MoveLane> {
    session.v3.as_ref()?.v4.as_ref().map(|v4| &v4.lane)
}

/// The mutable lane-1 state of a v4 session.
fn lane_of_mut(session: &mut Session) -> Option<&mut MoveLane> {
    session.v3.as_mut()?.v4.as_mut().map(|v4| &mut v4.lane)
}

/// Reading 3: drop a v4 session's lane-1 slots, released receipts and queued
/// samples, free their egress, and move `next_seq` back to the first dropped
/// slot. A no-op for a session without v4 state.
fn reset_lane1(egress_bytes: &mut usize, session: &mut Session) {
    let freed = session.lane1_egress().1;
    let Some(v4) = session.v3.as_mut().and_then(|v3| v3.v4.as_mut()) else {
        return;
    };
    if let Some(front) = v4.lane.slots.front() {
        v4.lane.next_seq = front.seq;
    }
    v4.lane.slots.clear();
    v4.lane.receipts.clear();
    v4.samples.clear();
    *egress_bytes -= freed;
}

/// The ids a viewer's mapped entities hold: live after the page, else (when
/// `before` is given) live before it (D-8).
fn id_map(
    world: &World,
    grants: &DisclosureGrants,
    after: &InterestView,
    before: Option<&InterestView>,
) -> BTreeMap<EntityId, NetId> {
    grants
        .entities
        .iter()
        .filter_map(|grant| {
            let key = key_of(world, grant.entity);
            after
                .net_id(key)
                .or_else(|| before.and_then(|earlier| earlier.net_id(key)))
                .map(|net| (grant.entity, net))
        })
        .collect()
}

/// H-5: the v3 code of a sim refusal. The nine named variants take
/// `21..=29`; every other refusal is `IllegalAction`, as it is on v1/v2.
fn code(error: &CombatError) -> CodeV3 {
    match error {
        CombatError::ModeUnsupported => CodeV3::ModeUnsupported,
        CombatError::WrongMode { .. } => CodeV3::WrongMode,
        CombatError::StatEvaluation { .. } => CodeV3::StatEvaluation,
        CombatError::EncounterTerminal => CodeV3::EncounterTerminal,
        CombatError::RulesetMismatch { .. } => CodeV3::RulesetMismatch,
        CombatError::PlacementInUse { .. } => CodeV3::PlacementInUse,
        CombatError::NotCreature { .. } => CodeV3::NotCreature,
        CombatError::AlreadyParticipant { .. } => CodeV3::AlreadyParticipant,
        CombatError::NoEntrants => CodeV3::NoEntrants,
        _ => CodeV3::IllegalAction,
    }
}

/// The code a session's receipt carries for a sim refusal: exact for v3,
/// `IllegalAction` for v1/v2 (D-4).
fn refusal_code(v3: bool, error: &CombatError) -> CodeV3 {
    if v3 {
        code(error)
    } else {
        CodeV3::IllegalAction
    }
}

/// The trusted API's projection of a v3 code onto the frozen v1 type (T141
/// Reading 17): `21..=29` read `IllegalAction`, `30` reads `NotAuthorized`.
fn trusted_code(code: CodeV3) -> RejectionCode {
    match code {
        CodeV3::FrameTooLarge => RejectionCode::FrameTooLarge,
        CodeV3::QueueFull => RejectionCode::QueueFull,
        CodeV3::UnsupportedVersion => RejectionCode::UnsupportedVersion,
        CodeV3::WrongDirection => RejectionCode::WrongDirection,
        CodeV3::UnknownMessage => RejectionCode::UnknownMessage,
        CodeV3::Malformed => RejectionCode::Malformed,
        CodeV3::LimitExceeded => RejectionCode::LimitExceeded,
        CodeV3::RateLimited => RejectionCode::RateLimited,
        CodeV3::Unauthenticated => RejectionCode::Unauthenticated,
        CodeV3::SessionExpired => RejectionCode::SessionExpired,
        CodeV3::SeqConflict => RejectionCode::SeqConflict,
        CodeV3::SeqGap => RejectionCode::SeqGap,
        CodeV3::StaleSeq => RejectionCode::StaleSeq,
        CodeV3::SeqExhausted => RejectionCode::SeqExhausted,
        CodeV3::StaleTick => RejectionCode::StaleTick,
        CodeV3::FutureTick => RejectionCode::FutureTick,
        CodeV3::NotAuthorized | CodeV3::NoPauseRight => RejectionCode::NotAuthorized,
        CodeV3::IllegalAction
        | CodeV3::ModeUnsupported
        | CodeV3::WrongMode
        | CodeV3::StatEvaluation
        | CodeV3::EncounterTerminal
        | CodeV3::RulesetMismatch
        | CodeV3::PlacementInUse
        | CodeV3::NotCreature
        | CodeV3::AlreadyParticipant
        | CodeV3::NoEntrants => RejectionCode::IllegalAction,
        CodeV3::ServerBusy => RejectionCode::ServerBusy,
        CodeV3::SnapshotExpired => RejectionCode::SnapshotExpired,
    }
}

/// [`trusted_code`] for a whole receipt status.
fn trusted_status(status: ReceiptV3) -> ReceiptStatus {
    match status {
        ReceiptV3::Applied => ReceiptStatus::Applied,
        ReceiptV3::Rejected(code) => ReceiptStatus::Rejected(trusted_code(code)),
    }
}

/// One v3 `Receipt` op.
fn receipt_op_v3(epoch: [u8; 16], seq: u64, processed_tick: u64, status: ReceiptV3) -> DeltaOpV3 {
    DeltaOpV3::Receipt {
        epoch,
        lane: LANE_COMBAT,
        seq,
        processed_tick,
        status,
    }
}

/// The v3 form of one v4 intent body; `None` for `DeclareMove`, which a v3
/// session can never decode (B-2).
fn body_v3(body: IntentBodyV4) -> Option<IntentBodyV3> {
    match body {
        IntentBodyV4::DeclareAction { ability, target } => {
            Some(IntentBodyV3::DeclareAction { ability, target })
        }
        IntentBodyV4::EndTurn => Some(IntentBodyV3::EndTurn),
        IntentBodyV4::Stop => Some(IntentBodyV3::Stop),
        IntentBodyV4::Pause => Some(IntentBodyV3::Pause),
        IntentBodyV4::Unpause => Some(IntentBodyV3::Unpause),
        IntentBodyV4::RequestMode { mode } => Some(IntentBodyV3::RequestMode { mode }),
        IntentBodyV4::DeclareMove { .. } => None,
    }
}

/// B-2 (T166b): whether `action` is an approach twin — a `UseAbility` whose
/// only failure is [`CombatError::OutOfRange`], against an opposed combatant,
/// with a mover on both sides. It reads only; callers check the mesh.
fn approachable(world: &World, action: &CombatAction) -> bool {
    let CombatAction::UseAbility { actor, target, .. } = *action else {
        return false;
    };
    validate_action(world, action) == Err(CombatError::OutOfRange)
        && crpg_sim::opposed(world, actor, target)
        && world.movers().contains(actor)
        && world.movers().contains(target)
}

/// `resolve_action`'s mapping/ownership/disclosure test for one sim action;
/// `None` drops it. The actor is the L3-eligible `active`.
fn legal_body(
    grants: &DisclosureGrants,
    net_of: &dyn Fn(EntityId) -> Option<NetId>,
    action: &CombatAction,
) -> Option<IntentBody> {
    match *action {
        CombatAction::UseAbility {
            ability, target, ..
        } => {
            let target_net = net_of(target)?;
            let target_grant = lookup(grants, target)?;
            if !(target_grant.present && target_grant.action_target) {
                return None;
            }
            Some(IntentBody::DeclareAction {
                ability,
                target: target_net,
            })
        }
        CombatAction::EndTurn { .. } => Some(IntentBody::EndTurn),
        CombatAction::Stop { .. } => None,
    }
}

/// The entities whose state an accepted command may change: actor, target,
/// and the incoming active head.
fn involved_entities(world: &World, action: &CombatAction) -> BTreeSet<EntityId> {
    let mut involved = BTreeSet::new();
    match *action {
        CombatAction::UseAbility { actor, target, .. } => {
            involved.insert(actor);
            involved.insert(target);
        }
        CombatAction::EndTurn { actor } | CombatAction::Stop { actor } => {
            involved.insert(actor);
        }
    }
    if let Some(active) = world.combat().and_then(|combat| combat.active) {
        involved.insert(active);
    }
    involved
}

/// Captures the returned outcome's symbolic fields. The outcome text is
/// T020's own translation of the same operation (the `ActionResolved`
/// envelope it journaled), cross-checked field by field against the
/// returned `ActionOutcome`; nothing is re-inferred from later state.
/// Step 2 of the host-operation tail (T141s S-3): the record for one host
/// operation's envelopes, checked against the production bounds. A record
/// over a bound is `Invariant("host record exceeds its bound")`.
fn build_host_record(
    capture_seq: u64,
    op: HostOp,
    history_start: u64,
    history_end: u64,
    processed_tick: u64,
    events: Vec<HistoryEnvelope>,
) -> Result<HostRecord, HostError> {
    let record = HostRecord {
        capture_seq,
        op,
        history_start,
        history_end,
        processed_tick,
        events,
    };
    check_host_record(
        &record,
        processed_tick,
        history_end,
        MAX_HOST_RECORD_EVENTS,
        MAX_HOST_RECORD_BYTES,
    )
    .map_err(|_| HostError::Invariant("host record exceeds its bound"))?;
    Ok(record)
}

fn capture_outcome(
    outcome: Option<&crpg_sim::ActionOutcome>,
    events: &[HistoryEnvelope],
) -> Result<Option<CapturedOutcome>, HostError> {
    let resolved = events.iter().find_map(|envelope| match &envelope.payload {
        HistoryEvent::ActionResolved {
            actor,
            target,
            ability,
            outcome,
            damage,
        } => Some((*actor, *target, *ability, outcome.clone(), *damage)),
        _ => None,
    });
    match (outcome, resolved) {
        (None, None) => Ok(None),
        (Some(returned), Some((actor, target, ability, text, damage)))
            if returned.actor == actor
                && returned.target == target
                && returned.ability == ability
                && returned.damage == damage =>
        {
            Ok(Some(CapturedOutcome {
                actor,
                target,
                ability,
                outcome: text,
                damage,
            }))
        }
        _ => Err(HostError::Invariant(
            "returned outcome disagrees with its journaled resolution",
        )),
    }
}

/// One peer's disclosure facts, borrowed for projection.
struct PeerView<'a> {
    grants: &'a DisclosureGrants,
    map: &'a BTreeMap<EntityId, NetId>,
}

impl PeerView<'_> {
    /// The replica id when the entity is mapped and its `flag` is granted.
    fn net_if(&self, entity: EntityId, flag: impl Fn(&EntityDisclosure) -> bool) -> Option<NetId> {
        let grant = lookup(self.grants, entity)?;
        if !(grant.present && flag(grant)) {
            return None;
        }
        self.map.get(&entity).copied()
    }

    fn grant(&self, entity: EntityId) -> Option<&EntityDisclosure> {
        lookup(self.grants, entity)
    }

    /// Maps one history fact to a per-field projection candidate. Any
    /// missing field or grant is `None`/`false`. The five version 2 events
    /// are withheld (`None`) until T140/T141 give them a wire form.
    fn candidate(&self, event: &HistoryEvent) -> Option<EventCandidate> {
        match event {
            HistoryEvent::Spawned { entity } => Some(EventCandidate::Spawned {
                entity: self.net_if(*entity, |_| true),
                disclose: self.grant(*entity).is_some_and(|g| g.present && g.spawn),
            }),
            HistoryEvent::Despawned { entity } => Some(EventCandidate::Despawned {
                entity: self.net_if(*entity, |_| true),
                disclose: self.grant(*entity).is_some_and(|g| g.present && g.despawn),
            }),
            HistoryEvent::Died { entity } => Some(EventCandidate::Died {
                entity: self.net_if(*entity, |_| true),
                disclose: self.grant(*entity).is_some_and(|g| g.present && g.died),
            }),
            HistoryEvent::ActionResolved {
                actor,
                target,
                ability,
                outcome,
                damage,
            } => {
                let both = |flag: fn(&EntityDisclosure) -> bool| {
                    self.grant(*actor).is_some_and(flag) && self.grant(*target).is_some_and(flag)
                };
                Some(EventCandidate::ActionResolved {
                    actor: self.net_if(*actor, |g| g.action_actor),
                    target: self.net_if(*target, |g| g.action_target),
                    ability: self
                        .grants
                        .abilities
                        .binary_search(ability)
                        .is_ok()
                        .then_some(*ability),
                    outcome: both(|g| g.action_outcome).then(|| outcome.clone()),
                    damage: both(|g| g.action_damage).then_some(*damage),
                })
            }
            HistoryEvent::TurnStarted { actor, round } => Some(EventCandidate::TurnStarted {
                actor: self.net_if(*actor, |g| g.turn_start),
                round: self.grants.turn_round.then_some(*round),
            }),
            HistoryEvent::EncounterEnded { encounter, round } => {
                Some(EventCandidate::EncounterEnded {
                    encounter: self
                        .grants
                        .encounters
                        .binary_search(encounter)
                        .is_ok()
                        .then_some(*encounter),
                    round: self.grants.encounter_end.then_some(*round),
                })
            }
            HistoryEvent::RoundStarted { .. }
            | HistoryEvent::ModeChanged { .. }
            | HistoryEvent::OrderEnded { .. }
            | HistoryEvent::Joined { .. }
            | HistoryEvent::Left { .. }
            | HistoryEvent::Moved { .. } => None,
        }
    }

    /// Maps one history fact to a v3 candidate (D-8, H-3, H-4): the six v2
    /// events as `V2`; the five v3 events from the grants, `control` (the
    /// `OrderEnded` actor) and `mode_granted` (the `ModeChanged` mode);
    /// `Moved` stays withheld (H-4).
    fn candidate_v3(
        &self,
        control: &[EntityId],
        mode_granted: bool,
        event: &HistoryEvent,
    ) -> Option<EventCandidateV3> {
        match event {
            HistoryEvent::RoundStarted { round } => Some(EventCandidateV3::RoundStarted {
                round: self.grants.turn_round.then_some(*round),
            }),
            HistoryEvent::ModeChanged { mode, round } => Some(EventCandidateV3::ModeChanged {
                mode: mode_granted.then(|| net_mode(*mode)),
                round: self.grants.turn_round.then_some(*round),
            }),
            HistoryEvent::OrderEnded { actor } => Some(EventCandidateV3::OrderEnded {
                actor: control
                    .binary_search(actor)
                    .ok()
                    .and_then(|_| self.net_if(*actor, |_| true)),
            }),
            HistoryEvent::Joined { entity } => Some(EventCandidateV3::Joined {
                entity: self.net_if(*entity, |_| true),
                disclose: self.grant(*entity).is_some_and(|g| g.present && g.spawn),
            }),
            HistoryEvent::Left { entity } => Some(EventCandidateV3::Left {
                entity: self.net_if(*entity, |_| true),
                disclose: self.grant(*entity).is_some_and(|g| g.present && g.despawn),
            }),
            HistoryEvent::Moved { .. } => None,
            other => self.candidate(other).map(EventCandidateV3::V2),
        }
    }

    /// Permitted health of one entity, if mapped, health-granted, and a
    /// combatant.
    fn health(&self, world: &World, entity: EntityId) -> Option<CapturedHealth> {
        let net = self.net_if(entity, |g| g.health)?;
        let combatant = world.combatants().get(entity)?;
        Some(CapturedHealth {
            entity: net,
            health: combatant.health(),
            max_health: combatant.max_health(),
            dead: combatant.dead(),
        })
    }

    /// Permitted health of the involved entities, ascending `NetId`.
    fn health_entries(&self, world: &World, involved: &BTreeSet<EntityId>) -> Vec<CapturedHealth> {
        let mut entries: Vec<CapturedHealth> = involved
            .iter()
            .filter_map(|entity| self.health(world, *entity))
            .collect();
        entries.sort_by_key(|entry| entry.entity);
        entries
    }

    /// Permitted turn state: `turn_state` granted and an encounter exists;
    /// an undisclosed active head reads as `None`.
    fn turn(&self, world: &World) -> Option<CapturedTurn> {
        if !self.grants.turn_state {
            return None;
        }
        let combat = world.combat()?;
        Some(CapturedTurn {
            active: combat
                .active
                .and_then(|active| self.map.get(&active).copied()),
            round: u64::from(combat.round),
        })
    }

    /// The complete fresh filtered state: `EntityEnter` per mapped entity,
    /// then permitted `Health`, then permitted `Turn`, ascending `NetId`.
    fn full_state_ops(&self, world: &World) -> Vec<protocol_v2::DeltaOp> {
        let mut mapped: Vec<(NetId, EntityId)> = self
            .map
            .iter()
            .map(|(entity, net)| (*net, *entity))
            .collect();
        mapped.sort();
        let mut ops = Vec::new();
        for (net, _) in &mapped {
            ops.push(protocol_v2::DeltaOp::Legacy(
                protocol::DeltaOp::EntityEnter { entity: *net },
            ));
        }
        for (_, entity) in &mapped {
            if let Some(entry) = self.health(world, *entity) {
                ops.push(health_op(&entry));
            }
        }
        if let Some(turn) = self.turn(world) {
            ops.push(turn_op(&turn));
        }
        ops
    }

    /// The S§7.1 snapshot body: one [`SnapshotEntity`] per mapped entity,
    /// ascending `NetId`, plus the permitted turn, from the same predicates
    /// as [`full_state_ops`](Self::full_state_ops). Nothing else can enter.
    fn snapshot_body(&self, world: &World) -> SnapshotBody {
        let mut mapped: Vec<(NetId, EntityId)> = self
            .map
            .iter()
            .map(|(entity, net)| (*net, *entity))
            .collect();
        mapped.sort();
        let entities: Vec<SnapshotEntity> = mapped
            .iter()
            .map(|(net, entity)| SnapshotEntity {
                entity: *net,
                health: self.health(world, *entity).map(|entry| HealthFact {
                    health: entry.health,
                    max_health: entry.max_health,
                    dead: entry.dead,
                }),
            })
            .collect();
        let turn = self.turn(world).map(|turn| TurnFact {
            active: turn.active,
            round: turn.round,
        });
        SnapshotBody { entities, turn }
    }
}

/// The ops a purely widening grant change adds: `EntityEnter` for newly
/// mapped entities, `Health` where health became visible, `Turn` when
/// `turn_state` became granted.
fn widening_ops(
    world: &World,
    old: &PeerView<'_>,
    new: &PeerView<'_>,
) -> Vec<protocol_v2::DeltaOp> {
    let mut entered: Vec<NetId> = new
        .map
        .iter()
        .filter(|(entity, _)| !old.map.contains_key(entity))
        .map(|(_, net)| *net)
        .collect();
    entered.sort();
    let mut ops: Vec<protocol_v2::DeltaOp> = entered
        .iter()
        .map(|net| protocol_v2::DeltaOp::Legacy(protocol::DeltaOp::EntityEnter { entity: *net }))
        .collect();
    let mut health: Vec<CapturedHealth> = new
        .map
        .keys()
        .filter(|entity| old.health(world, **entity).is_none())
        .filter_map(|entity| new.health(world, *entity))
        .collect();
    health.sort_by_key(|entry| entry.entity);
    ops.extend(health.iter().map(health_op));
    if old.turn(world).is_none() {
        if let Some(turn) = new.turn(world) {
            ops.push(turn_op(&turn));
        }
    }
    ops
}

#[cfg(test)]
mod tests;
