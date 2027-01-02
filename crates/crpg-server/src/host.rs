//! Authority, admission, delivery, and lifecycle (T022 §1–§6; ADR-0022).
//!
//! One serial [`Host`] privately owns one `HistoryWorld`. Lane-0 intent bytes
//! enter through [`Host::ingest`] (byte-level admission only: open, time,
//! binding, rate, frame cap, queue room) and are executed FIFO by
//! [`Host::pump`], which runs the §3 pipeline per staged command:
//! decode → session epoch → per-peer seq/cache → freshness → mapping /
//! ownership / disclosure → *reservation* → execution through the one
//! operation entry (`Host::enter_operation`, ADR-0039 A1.3) → commit. Every
//! outcome is determined before any ledger mutates, worst-case room for that
//! outcome class is checked without mutating, and only then is the outcome
//! committed; reservation failure leaves the command staged (retryable
//! head-of-line `QueueFull`).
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

use std::collections::{BTreeMap, VecDeque};
use std::fmt;

use crpg_core::{EntityId, Fx16_16, Ulid};
use crpg_net::facts_v3::{EncounterGrants, HostGrants};
use crpg_net::protocol::{
    self, IntentBody, IntentFrame, NetId, ReceiptStatus, MAX_VISIBLE_ENTITIES, POLICY_PROOF_PEERS,
};
use crpg_net::protocol_resume::{ResumeAccepted, ResumeProof, ResumeRejected, ResumeResult};
use crpg_net::protocol_transfer::CancelReason;
use crpg_net::protocol_v3::{
    AutoPauseToggles, PauseReason, ReceiptStatus as ReceiptV3, RejectionCode as CodeV3,
};
use crpg_net::protocol_v4::IntentBody as IntentBodyV4;
use crpg_net::protocol_v5::OperationStatus;
use crpg_net::resume::SessionFence;
use crpg_net::sim::{QueueCaps, RateCaps, TokenBucket};
use crpg_sim::{
    CombatAction, CombatError, EncounterMode, HistoryWorld, MoveError, NavRevision, Operation,
    OperationRegistry, RouteTag,
};

use crate::capture::CaptureEntry;
use crate::host_v3::{PagePlan, V3Session, V3Stage};
use crate::nav::HostNav;

mod ai;
pub use ai::{AiBudget, AiReport, AiStep, MVP_AI_BUDGET};
pub use bootstrap::{Bootstrap, BootstrapError, SeatGrant};
mod accept;
mod admission;
mod approach;
mod bindings;
mod bootstrap;
mod delivery;
mod frames;
mod grants;
mod lane1;
mod movement;
mod operation;
mod ops;
mod pacing;
mod pages;
mod peer_view;
mod read;
mod receipts;
mod reconnect;
mod records;
mod replication;
mod resolve;
mod transfer;
mod v5;

use self::bootstrap::Attachment;
pub(crate) use self::grants::{
    is_narrowing, normalize_control, normalize_fact_grants, normalize_grants,
};
use self::peer_view::PeerView;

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
    /// The host was restored from a save that carries a definition digest and
    /// has not been attached yet (T196e E-5).
    NotAttached,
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
            Self::NotAttached => "NotAttached",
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
    /// The v5 answer of an operation frame (T204r2 V-7): `Some` when the
    /// entry's one reply is an `OperationResult` with this status, `None` when
    /// it is a `Receipt` whose status is `status`.
    answer: Option<OperationStatus>,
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

/// One lane-0 frame as decoded by its session's codec: a v1 to v4 verb as a
/// [`Frame`], or a v5 operation (T204r2 V-2).
#[derive(Debug, Clone)]
enum Decoded {
    /// A v1 to v5 control or combat verb in the v4 vocabulary.
    V4(Frame),
    /// A v5 operation call.
    Operation(v5::OperationFrame),
}

/// The header fields the capture steps read from an intent, so that the
/// v1/v2, the v3 and the v5 frame feed one commit.
trait IntentHeader {
    fn header_epoch(&self) -> [u8; 16];
    fn header_seq(&self) -> u64;
    /// Whether this frame's one reply is an `OperationResult` (T204r2 V-7).
    fn header_answers(&self) -> bool {
        false
    }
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

impl IntentHeader for v5::OperationFrame {
    fn header_epoch(&self) -> [u8; 16] {
        self.epoch
    }
    fn header_seq(&self) -> u64 {
        self.seq
    }
    fn header_answers(&self) -> bool {
        // A mode-1 frame is a preview: it gets the wrapped `Receipt`.
        !self.preview
    }
}

impl IntentHeader for Decoded {
    fn header_epoch(&self) -> [u8; 16] {
        match self {
            Self::V4(frame) => frame.header_epoch(),
            Self::Operation(frame) => frame.header_epoch(),
        }
    }
    fn header_seq(&self) -> u64 {
        match self {
            Self::V4(frame) => frame.header_seq(),
            Self::Operation(frame) => frame.header_seq(),
        }
    }
    fn header_answers(&self) -> bool {
        match self {
            Self::V4(frame) => frame.header_answers(),
            Self::Operation(frame) => frame.header_answers(),
        }
    }
}

impl Decoded {
    fn observed_tick(&self) -> u64 {
        match self {
            Self::V4(frame) => frame.observed_tick,
            Self::Operation(frame) => frame.observed_tick,
        }
    }
}

/// What a resolved intent asks of the host (D-2; ADR-0039 A1.9): one
/// operation or one of the four closed controls.
#[derive(Debug, Clone)]
enum Intent {
    /// One operation (A1.1): a v1–v4 combat verb mapped by
    /// `CombatAction::to_operation` (A1.5); from F0h, a v5 operation.
    Operation(Operation),
    /// `Pause`: needs the `pause` right.
    Pause,
    /// `Unpause`: needs the `unpause` right.
    Unpause,
    /// `RequestMode`: needs the `pause` right.
    Mode(EncounterMode),
    /// `DeclareMove`: a turn-based move to the raw destination (C-1).
    Move([Fx16_16; 3]),
}

/// An intent resolved against one session: the acting entity, the request,
/// and the v1–v4 combat action it was mapped from.
#[derive(Debug, Clone)]
struct Resolved {
    actor: EntityId,
    intent: Intent,
    /// `Some` exactly for a mapped v1–v4 combat verb; classification and the
    /// approach bookkeeping read it (Reading 11).
    combat: Option<CombatAction>,
}

impl Resolved {
    /// A v1–v4 combat verb: `Intent::Operation(action.to_operation())` with
    /// `combat: Some(action)`. `actor` is the action's actor.
    fn combat(actor: EntityId, action: CombatAction) -> Self {
        Self {
            actor,
            intent: Intent::Operation(action.to_operation()),
            combat: Some(action),
        }
    }

    /// A control: `combat: None`; `intent` is never `Intent::Operation`.
    fn control(actor: EntityId, intent: Intent) -> Self {
        Self {
            actor,
            intent,
            combat: None,
        }
    }
}

/// One accepted command's evidence (ADR-0039 A1.5): what the accepted tail
/// records. It replaces the synthetic `CombatAction::Stop` that stood in for
/// pause, mode and move.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Accepted {
    /// A combat built-in: its actor, its target (`UseAbility` only) and the
    /// sim's returned outcome.
    Combat {
        actor: EntityId,
        target: Option<EntityId>,
        outcome: Option<crpg_sim::ActionOutcome>,
    },
    /// A closed control (A1.9): `Pause`, `Unpause`, `RequestMode` or a
    /// lane-0 `DeclareMove`.
    Control { actor: EntityId },
    /// A non-combat operation (A1.6): it journaled one `HistoryEvent::Operation`.
    Operation {
        actor: EntityId,
        target: Option<EntityId>,
    },
}

impl Accepted {
    /// `Combat` for `action`: `UseAbility` keeps its target, `EndTurn` and
    /// `Stop` have none.
    fn from_combat(action: &CombatAction, outcome: Option<crpg_sim::ActionOutcome>) -> Self {
        match *action {
            CombatAction::UseAbility { actor, target, .. } => Accepted::Combat {
                actor,
                target: Some(target),
                outcome,
            },
            CombatAction::EndTurn { actor } | CombatAction::Stop { actor } => Accepted::Combat {
                actor,
                target: None,
                outcome,
            },
        }
    }

    /// The returned outcome: `Combat`'s, else `None`.
    fn outcome(&self) -> Option<&crpg_sim::ActionOutcome> {
        match self {
            Accepted::Combat { outcome, .. } => outcome.as_ref(),
            Accepted::Control { .. } | Accepted::Operation { .. } => None,
        }
    }

    /// The returned outcome by value: `Combat`'s, else `None`.
    fn into_outcome(self) -> Option<crpg_sim::ActionOutcome> {
        match self {
            Accepted::Combat { outcome, .. } => outcome,
            Accepted::Control { .. } | Accepted::Operation { .. } => None,
        }
    }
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

/// The panic text of every arm a one-area host cannot reach (T200a).
const HELD: &str = "the host holds exactly one area";

/// The panic text of `CampaignApplied::Travel` in a one-area host (T200b): with
/// one held area every destination is either not held or the same area, both
/// refused before the travel runs.
const TRAVEL: &str = "travel committed in a one-area host";

/// The host's one area; a free function so a site can borrow `self.campaign`
/// apart from the other fields (T200a).
fn held_area(campaign: &crpg_sim::Campaign) -> &HistoryWorld {
    campaign.areas().next().expect(HELD)
}

/// The serial authoritative host: one privately owned `HistoryWorld` plus
/// bounded admission, capture, and delivery ledgers.
///
/// Neither `Clone` nor `Copy`; every method is a trusted authority/adapter
/// API, never a client object.
#[derive(Debug)]
pub struct Host {
    config: HostConfig,
    /// The campaign (ADR-0039 A2.3): campaign-scope state and the host's one
    /// loaded area, exactly one until F11 (T200a). Replaces `history`.
    campaign: crpg_sim::Campaign,
    /// The one operation registry (A1.2): `assemble` installs the builtins; the
    /// first `attach` installs the definition's registry once, never changed
    /// after, never saved.
    registry: OperationRegistry,
    /// The definition binding of an attached host (T196b): host state, never
    /// saved.
    attached: Option<Attachment>,
    /// The definition digest a version 2 save carried (T196e), set only by
    /// `decode_host_save`; while it is set and the host is not attached, the
    /// operating entries refuse with `NotAttached`. Host state, never saved
    /// by the checkpoint.
    saved_digest: Option<crpg_game::Digest>,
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
        Ok(Self::assemble(
            config,
            crpg_sim::Campaign::new(HistoryWorld::new(seed)),
            now_ms,
        ))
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
        Ok(Self::assemble(
            config,
            crpg_sim::Campaign::new(history),
            now_ms,
        ))
    }

    fn assemble(config: HostConfig, campaign: crpg_sim::Campaign, now_ms: u64) -> Self {
        Self {
            config,
            campaign,
            registry: OperationRegistry::builtins(),
            attached: None,
            saved_digest: None,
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
        campaign: crpg_sim::Campaign,
        captures: Vec<CaptureEntry>,
        capture_acknowledged: u64,
        now_ms: u64,
    ) -> Self {
        let mut host = Self::assemble(config, campaign, now_ms);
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
        self.held().world().tick().get()
    }

    /// Accepted commands executed by this host lifetime (accepted `EndTurn`
    /// included); cached retries never move it.
    pub fn executions(&self) -> u64 {
        self.executions
    }

    /// `campaign_hash` of the owned authority; with empty campaign state it is
    /// `history_hash` of the held area (AT10).
    pub fn authority_hash(&self) -> [u8; 32] {
        crpg_sim::campaign_hash(&self.campaign)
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
        self.held().world().quest_state(quest)
    }

    /// How many quests have a recorded state in the authority (F0x). A host-side
    /// read like [`quest_state`](Self::quest_state), on any host.
    pub fn quest_count(&self) -> usize {
        self.held().world().quests().len()
    }

    /// The typed cause behind the last `IllegalAction`.
    pub fn last_combat_error(&self) -> Option<CombatError> {
        self.last_combat_error.clone()
    }

    /// Whether [`shutdown`](Self::shutdown) has run.
    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// The held area's wrapper, for trusted oracles and checkpoint encoding
    /// (T200a; replaces `history()`).
    pub(crate) fn held(&self) -> &HistoryWorld {
        held_area(&self.campaign)
    }

    /// The campaign, for the checkpoint encoder (T200b).
    pub(crate) fn campaign(&self) -> &crpg_sim::Campaign {
        &self.campaign
    }

    /// The held area's key, `None` for an unbound world (T200a).
    fn area_key(&self) -> Option<Ulid> {
        self.held().world().area()
    }

    /// One typed mutation of the held area (T200a).
    fn with_area<R>(&mut self, change: impl FnOnce(&mut HistoryWorld) -> R) -> R {
        let key = self.area_key();
        self.campaign.area_mut(key, change).expect(HELD)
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
}

#[cfg(test)]
mod tests;
