//! T155a: lane-1 reset at grace and resume (U1) (F0d-1).

use super::*;

// -- T155a: lane-1 reset at grace and resume (U1) ----------------------

/// A v4 session holding one released untaken receipt (seq 1), one
/// admitted slot (seq 2) and a queued sample, with a ticket stored.
fn lane1_loaded_host() -> (Host, PeerHandle, [u8; 16]) {
    use crpg_net::movement_v4::{encode_intent, MoveBody, MoveIntent};
    let (mut host, peer) = v4_host_with_log(0);
    let epoch = host.epoch(peer).expect("bound");
    host.issue_resume_ticket(peer, resume_proof(0xA5))
        .expect("a v4 session takes a ticket");
    let halt = |seq: u64| {
        encode_intent(&MoveIntent {
            epoch,
            seq,
            actor: net(1),
            body: MoveBody::Halt,
        })
        .expect("encodes")
    };
    assert_eq!(
        host.ingest_move(peer, &halt(1), 5),
        Ok(MoveAdmission::Admitted { seq: 1 })
    );
    host.advance(5).expect("advances");
    assert_eq!(
        host.ingest_move(peer, &halt(2), 6),
        Ok(MoveAdmission::Admitted { seq: 2 })
    );
    let caps = host.egress_caps;
    {
        let session = host.sessions.get_mut(&peer).expect("bound");
        queue_samples(session, &mut host.egress_bytes, &caps, vec![vec![3u8; 10]]);
    }
    let session = host.sessions.get(&peer).expect("bound");
    let lane = super::lane_of(session).expect("v4");
    assert_eq!(lane.slots.len(), 1);
    assert_eq!(lane.receipts.len(), 1);
    let receipt_len = lane.receipts[0].1.len();
    assert_eq!(
        session.lane1_egress(),
        (3, 60 + receipt_len + 10),
        "one slot, one receipt, one sample"
    );
    (host, peer, epoch)
}

/// U1: a grace and a resume (graced or live) release the lane-1 egress
/// exactly once and roll `next_seq` back to the first dropped slot; what
/// the cache and `processed_seq` hold is untouched.
#[test]
fn u1_grace_and_resume_release_lane1_egress() {
    // Graced.
    let (mut host, peer, epoch) = lane1_loaded_host();
    assert_eq!(host.begin_grace(peer, 100), Ok(30_100));
    assert_eq!(host.egress_bytes, 0, "the grace frees log and lane 1");
    {
        let grace = host.graces.get(&peer).expect("held");
        assert_eq!(grace.session.lane1_egress(), (0, 0));
        let lane = super::lane_of(&grace.session).expect("v4");
        assert_eq!(lane.next_seq, 2, "the first dropped slot's seq");
        assert_eq!(lane.processed_seq, 1);
        assert_eq!(lane.cache.len(), 1, "the cache survives");
    }
    assert!(matches!(
        host.resume_peer(&resume_request(epoch, 1, resume_proof(0xA5)), 200),
        Ok(ResumeAnswer::Accepted { peer: p, .. }) if p == peer
    ));
    let graced_end = {
        let session = host.sessions.get(&peer).expect("live");
        assert_eq!(session.lane1_egress(), (0, 0));
        assert_eq!(host.egress_bytes, session.log_bytes);
        let lane = super::lane_of(session).expect("v4");
        assert_eq!(lane.next_seq, lane.processed_seq + 1);
        (host.egress_bytes, lane.next_seq, lane.cache.len())
    };
    // A live resume ends the same.
    let (mut host, peer, epoch) = lane1_loaded_host();
    assert!(matches!(
        host.resume_peer(&resume_request(epoch, 1, resume_proof(0xA5)), 200),
        Ok(ResumeAnswer::Accepted { peer: p, .. }) if p == peer
    ));
    let session = host.sessions.get(&peer).expect("live");
    assert_eq!(session.lane1_egress(), (0, 0));
    assert_eq!(host.egress_bytes, session.log_bytes);
    let lane = super::lane_of(session).expect("v4");
    assert_eq!(lane.next_seq, lane.processed_seq + 1);
    assert_eq!(
        (host.egress_bytes, lane.next_seq, lane.cache.len()),
        graced_end
    );
    // A refused resume (wrong proof) resets nothing.
    let (mut host, peer, epoch) = lane1_loaded_host();
    let before = host.sessions.get(&peer).expect("live").lane1_egress();
    assert_eq!(
        host.resume_peer(&resume_request(epoch, 1, resume_proof(0xB7)), 200),
        resume_denied(epoch)
    );
    assert_eq!(
        host.sessions.get(&peer).expect("live").lane1_egress(),
        before
    );
}

/// What H-2 says a refusal must leave alone: the lane-1 egress, `next_seq`,
/// the unanswered slots' seqs, the released receipts, the queued samples,
/// `processed_seq`, the cache length and the host's egress counter.
#[derive(Debug, PartialEq)]
struct Lane1Image {
    egress: (usize, usize),
    next_seq: u64,
    slot_seqs: Vec<u64>,
    receipts: Vec<(u64, Vec<u8>)>,
    samples: Vec<Vec<u8>>,
    processed_seq: u64,
    cache_len: usize,
    host_egress: usize,
}

fn lane1_image(host: &Host, peer: PeerHandle) -> Lane1Image {
    let session = host.sessions.get(&peer).expect("live");
    let v4 = session
        .v3
        .as_ref()
        .and_then(|v3| v3.v4.as_ref())
        .expect("v4");
    Lane1Image {
        egress: session.lane1_egress(),
        next_seq: v4.lane.next_seq,
        slot_seqs: v4.lane.slots.iter().map(|slot| slot.seq).collect(),
        receipts: v4.lane.receipts.iter().cloned().collect(),
        samples: v4.samples.iter().cloned().collect(),
        processed_seq: v4.lane.processed_seq,
        cache_len: v4.lane.cache.len(),
        host_egress: host.egress_bytes,
    }
}

/// The loaded fixture's lane-1 state, from the contract's own words (seq 1
/// released and untaken, seq 2 admitted, one 10-byte sample).
fn assert_lane1_loaded(host: &Host, peer: PeerHandle) -> Lane1Image {
    let image = lane1_image(host, peer);
    assert_eq!(image.slot_seqs, vec![2]);
    assert_eq!(image.next_seq, 3);
    assert_eq!(image.receipts.len(), 1);
    assert_eq!(image.receipts[0].0, 1);
    assert_eq!(image.samples, vec![vec![3u8; 10]]);
    assert_eq!(image.processed_seq, 1);
    assert_eq!(image.cache_len, 1);
    assert_eq!(image.egress.0, 3);
    image
}

/// U2 (H-4, M8c): a live resume refused by the fence check
/// (`UnknownFence`: fence 2 against a current fence of 1) answers `Denied`
/// and leaves the unanswered lane-1 state exactly as it was. Control: the
/// state is loaded (an unanswered slot, a receipt, a sample) before the
/// refusal, and the same request at fence 1 is accepted and does reset it.
#[test]
fn u2_a_fence_refused_live_resume_resets_nothing() {
    let (mut host, peer, epoch) = lane1_loaded_host();
    let before = assert_lane1_loaded(&host, peer);
    assert_eq!(
        host.resume_peer(&resume_request(epoch, 2, resume_proof(0xA5)), 200),
        resume_denied(epoch)
    );
    assert_eq!(lane1_image(&host, peer), before);

    // Control: the accepted resume does reset the same state.
    assert!(matches!(
        host.resume_peer(&resume_request(epoch, 1, resume_proof(0xA5)), 300),
        Ok(ResumeAnswer::Accepted { peer: p, .. }) if p == peer
    ));
    let after = lane1_image(&host, peer);
    assert_eq!(after.egress, (0, 0));
    assert_eq!(after.next_seq, 2);
    assert_eq!(after.slot_seqs, Vec::<u64>::new());
}

/// U3 (H-3, M20): `begin_grace` refused as `NotResumable` (a v4 session
/// holding lane-1 state and no stored ticket) changes nothing. Control: the
/// state is loaded before the refusal, and once a ticket is stored the same
/// grace is accepted and does reset it.
#[test]
fn u3_a_not_resumable_grace_resets_nothing() {
    let (mut host, peer, _epoch) = lane1_loaded_host();
    host.sessions.get_mut(&peer).expect("live").proof = None;
    let before = assert_lane1_loaded(&host, peer);
    assert_eq!(host.begin_grace(peer, 100), Err(HostError::NotResumable));
    assert_eq!(lane1_image(&host, peer), before);
    assert_eq!(host.grace_deadline(peer), None);

    // Control: with a ticket the grace is accepted and resets lane 1.
    host.issue_resume_ticket(peer, resume_proof(0xA5))
        .expect("a v4 session takes a ticket");
    assert_eq!(host.begin_grace(peer, 100), Ok(30_100));
    let grace = host.graces.get(&peer).expect("held");
    assert_eq!(grace.session.lane1_egress(), (0, 0));
    let lane = super::lane_of(&grace.session).expect("v4");
    assert_eq!(lane.next_seq, 2);
}
