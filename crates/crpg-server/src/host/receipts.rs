//! Receipt codes, throttle accounting and retry-cache helpers (F0d-1: moved out of `host.rs`, text unchanged).

use crpg_net::protocol::{
    ReceiptStatus, RejectionCode, LANE_COMBAT, POLICY_RETRY_CACHE_BYTES_PER_PEER_LANE,
    POLICY_RETRY_CACHE_PER_PEER_LANE,
};
use crpg_net::protocol_v3::{
    DeltaOp as DeltaOpV3, ReceiptStatus as ReceiptV3, RejectionCode as CodeV3,
};
use crpg_net::{protocol, protocol_v2};
use crpg_sim::CombatError;

use crate::host_v3::Gate;

use super::{CacheEntry, Session};

pub(super) fn receipt_op(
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

/// What the in-flight throttle says of one receipt frame of `bytes` bytes at
/// `tick`: [`Gate::Open`] when the session is not a v3 session or its transfer
/// is not in flight (E-2).
pub(super) fn receipt_gate(session: &Session, tick: u64, bytes: usize) -> Gate {
    session
        .v3
        .as_ref()
        .and_then(|v3| v3.throttle.as_ref())
        .filter(|_| session.in_flight.is_some())
        .map_or(Gate::Open, |throttle| throttle.gate(tick, 1, bytes))
}

/// Counts one logged receipt frame of `bytes` bytes at `tick` toward a v3
/// session's in-flight allowance (E-2).
pub(super) fn record_throttle(session: &mut Session, tick: u64, bytes: usize) {
    if let Some(throttle) = session.v3.as_mut().and_then(|v3| v3.throttle.as_mut()) {
        throttle.record(tick, 1, bytes);
    }
}

/// Spends one failure response (both budgets deduct per attempt).
pub(super) fn try_consume_failure(session: &mut Session, now_ms: u64, len: usize) -> bool {
    let frames_ok = session.fail_frames.consume(now_ms, 1);
    let bytes_ok = session.fail_bytes.consume(now_ms, len as u64);
    frames_ok && bytes_ok
}

/// Inserts one entry, evicting the oldest first to stay within the
/// 256-entry / 2-MiB ledger (the cache's retirement path).
pub(super) fn cache_insert(session: &mut Session, entry: CacheEntry) {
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

/// H-5: the v3 code of a sim refusal. The nine named variants take
/// `21..=29`; every other refusal is `IllegalAction`, as it is on v1/v2.
pub(super) fn code(error: &CombatError) -> CodeV3 {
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
pub(super) fn refusal_code(v3: bool, error: &CombatError) -> CodeV3 {
    if v3 {
        code(error)
    } else {
        CodeV3::IllegalAction
    }
}

/// The trusted API's projection of a v3 code onto the frozen v1 type (T141
/// Reading 17): `21..=29` read `IllegalAction`, `30` reads `NotAuthorized`.
pub(super) fn trusted_code(code: CodeV3) -> RejectionCode {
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
pub(super) fn trusted_status(status: ReceiptV3) -> ReceiptStatus {
    match status {
        ReceiptV3::Applied => ReceiptStatus::Applied,
        ReceiptV3::Rejected(code) => ReceiptStatus::Rejected(trusted_code(code)),
    }
}

/// One v3 `Receipt` op.
pub(super) fn receipt_op_v3(
    epoch: [u8; 16],
    seq: u64,
    processed_tick: u64,
    status: ReceiptV3,
) -> DeltaOpV3 {
    DeltaOpV3::Receipt {
        epoch,
        lane: LANE_COMBAT,
        seq,
        processed_tick,
        status,
    }
}
