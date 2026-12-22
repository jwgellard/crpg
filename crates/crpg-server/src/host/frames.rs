//! Frame encoding, staging commits and egress pacing helpers (F0d-1: moved out of `host.rs`, text unchanged).

use crpg_net::codec::CodecError;
use crpg_net::movement_v4;
use crpg_net::positions_v4::project_samples;
use crpg_net::protocol::{RejectionCode, LANE_COMBAT};
use crpg_net::protocol_v3::RejectionCode as CodeV3;
use crpg_net::sim::QueueCaps;
use crpg_net::{codec, codec_v2, protocol, protocol_v2};
use crpg_sim::World;

use crate::capture::{CapturedHealth, CapturedTurn};
use crate::host_v3::{OutboxEntry, Throttle, V3Stage};
use crate::host_v4::position_rows;

use super::{DisclosureGrants, HostError, LoggedFrame, ProtocolSelection, Session};

/// The identity codec-to-receipt map (§3 step 1).
pub(super) fn map_codec(error: CodecError) -> RejectionCode {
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
pub(super) fn move_codec_code(error: CodecError) -> CodeV3 {
    CodeV3::from_u8(map_codec(error).as_u8()).expect("every codec error has a v3 code")
}

pub(super) fn health_op(entry: &CapturedHealth) -> protocol_v2::DeltaOp {
    protocol_v2::DeltaOp::Legacy(protocol::DeltaOp::Health {
        entity: entry.entity,
        health: entry.health,
        max_health: entry.max_health,
        dead: entry.dead,
    })
}

pub(super) fn turn_op(turn: &CapturedTurn) -> protocol_v2::DeltaOp {
    protocol_v2::DeltaOp::Legacy(protocol::DeltaOp::Turn {
        active: turn.active,
        round: turn.round,
    })
}

/// Encodes one frame with the selected version's codec. A V1 host only ever
/// builds `Legacy` ops; anything else is an invariant failure.
pub(super) fn encode_frame(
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

pub(super) fn push_frames(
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

/// The `Invariant` text of a v3 frame that failed to encode.
pub(super) const V3_ENCODE: &str = "v3 frame failed to encode";

/// C-5 step 5: installs a planned staging on a v3 session. It cannot fail.
/// `grants`, when given, are a narrowing's new disclosure grants and are
/// installed first. The log is discarded (and acknowledged, so the ordinals
/// stay gapless), the outbox becomes `[Cancel?, Begin, Chunk..., deltas...]`,
/// and pacing (C-7) logs what the egress caps allow. A v4 staging's deltas are
/// the anchoring page's frames, in order (B-7, B-8).
pub(super) fn commit_v3_stage(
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
pub(super) fn pace_session(egress_bytes: &mut usize, caps: &QueueCaps, session: &mut Session) {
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
pub(super) fn project_session_samples(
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
pub(super) fn queue_samples(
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
