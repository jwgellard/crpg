//! reconnect grace (T025b-i fix round 2a: mutants F2, F5, F7) (F0d-1).

use super::*;

// -- reconnect grace (T025b-i fix round 2a: mutants F2, F5, F7) --------

pub(super) fn empty_control() -> ControlGrant {
    ControlGrant { actors: Vec::new() }
}

pub(super) fn resume_proof(seed: u8) -> ResumeProof {
    ResumeProof::new(vec![seed; 32]).expect("valid proof")
}

pub(super) fn resume_request(epoch: [u8; 16], fence: u64, proof: ResumeProof) -> ResumeRequest {
    ResumeRequest {
        epoch,
        fence: ConnectionFence::new(fence).expect("nonzero fence"),
        proof,
        claims: vec![crpg_net::protocol_resume::LaneClaim {
            lane: LANE_COMBAT,
            receipted_through: 0,
        }],
    }
}

/// F2 (K10): `session_count` counts a held grace and loses the seat only
/// when the sweep expires it. A mutant that counts live sessions only
/// reports 1 during the grace.
#[test]
fn session_count_counts_held_graces() {
    let mut host = fixture_host();
    let graced = host
        .bind_snapshot_peer(empty_control(), full_grants(), 0)
        .expect("binds");
    let _live = host
        .bind_peer(empty_control(), full_grants(), 0)
        .expect("binds");
    assert_eq!(host.session_count(), 2);
    host.issue_resume_ticket(graced, resume_proof(0xA5))
        .expect("ticket");
    assert_eq!(host.begin_grace(graced, 100), Ok(30_100));
    assert_eq!(host.session_count(), 2, "a grace keeps its seat");
    assert_eq!(host.pump(30_099).expect("pump").results.len(), 0);
    assert_eq!(host.session_count(), 2, "an unexpired grace keeps its seat");
    assert_eq!(host.pump(30_100).expect("pump").results.len(), 0);
    assert_eq!(host.session_count(), 1, "expiry retires the seat");
}

/// F5 (B10, B11, B12): the purge releases the host `ingress_bytes`, the
/// host `ingress_frames` and the session's `ingress_bytes`, so the full
/// per-peer and host caps are available again after resume. A mutant that
/// keeps any one counter refuses the first frame after the resume.
#[test]
fn grace_purges_ingress_counters_and_resume_refills_no_cap() {
    let mut host = fixture_host();
    let q = host
        .bind_snapshot_peer(empty_control(), full_grants(), 0)
        .expect("binds");
    host.issue_resume_ticket(q, resume_proof(0xA5))
        .expect("ticket");
    let epoch = host.epoch(q).expect("bound");
    ack_all(&mut host, q);
    host.ingress_caps = QueueCaps {
        per_peer_frames: 4,
        per_peer_bytes: 4,
        host_frames: 4,
        host_bytes: 4,
    };
    for _ in 0..4 {
        assert_eq!(
            host.ingest(q, &[0x00], 100),
            Ok(IngestDisposition::Staged),
            "the cap is exactly four frames"
        );
    }
    assert_eq!(
        host.ingest(q, &[0x00], 100),
        Ok(IngestDisposition::Refused {
            status: ReceiptStatus::Rejected(RejectionCode::QueueFull),
        })
    );
    assert_eq!(host.begin_grace(q, 100), Ok(30_100));
    let summary = host.pump(100).expect("pump");
    assert_eq!(
        summary.results.len(),
        0,
        "G-5: purged commands answer nothing"
    );
    assert_eq!(summary.admitted, 0);
    assert!(matches!(
        host.resume_peer(&resume_request(epoch, 1, resume_proof(0xA5)), 100),
        Ok(ResumeAnswer::Accepted { peer, .. }) if peer == q
    ));
    for _ in 0..4 {
        assert_eq!(
            host.ingest(q, &[0x00], 100),
            Ok(IngestDisposition::Staged),
            "the purge released every ingress counter"
        );
    }
    assert_eq!(
        host.ingest(q, &[0x00], 100),
        Ok(IngestDisposition::Refused {
            status: ReceiptStatus::Rejected(RejectionCode::QueueFull),
        }),
        "no counter leaked past the exact cap"
    );
}

/// F7 (B4): `begin_grace` runs G-5's sweep itself. At `t + grace + 1`,
/// `begin_grace(B)` alone expires `A`: no pump or bind runs in between,
/// yet `A`'s deadline is gone and its seat is free.
#[test]
fn begin_grace_sweeps_expired_graces_before_holding_a_new_one() {
    let mut host = fixture_host();
    let a_peer = host
        .bind_snapshot_peer(empty_control(), full_grants(), 0)
        .expect("binds");
    let b_peer = host
        .bind_snapshot_peer(empty_control(), full_grants(), 0)
        .expect("binds");
    host.issue_resume_ticket(a_peer, resume_proof(1))
        .expect("ticket");
    host.issue_resume_ticket(b_peer, resume_proof(2))
        .expect("ticket");
    assert_eq!(host.begin_grace(a_peer, 100), Ok(30_100));
    assert_eq!(host.session_count(), 2);
    assert_eq!(host.begin_grace(b_peer, 30_101), Ok(60_101));
    assert_eq!(host.grace_deadline(a_peer), None);
    assert_eq!(host.grace_deadline(b_peer), Some(60_101));
    assert_eq!(host.session_count(), 1, "the expired grace's seat is free");
}
