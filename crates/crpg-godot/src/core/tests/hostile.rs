//! T042c2: the hostile-server suite at the bridge's own boundaries.
//!
//! HG1 proves a replica refusal fences exactly like BR-13's decode failure
//! (B10), HG2 proves a v4 `0x82` frame routes to the transfer pool and a pool
//! refusal is 53 (B11), and HG3 proves BR-8's hand-off stops at the first
//! transfer entry without sending it (B12). Nothing here is a production
//! change; every row is the contract's, with its control.

use std::rc::Rc;

use crpg_net::codec_v2::encode_delta;
use crpg_net::protocol::{SessionEpoch, LANE_COMBAT};
use crpg_net::protocol_transfer::CancelReason;
use crpg_net::protocol_v2::DeltaFrame;
use crpg_net::transfer_v3::{encode_down, TransferDown, TransferId};
use crpg_net::transport::Transport;
use crpg_server::host::{DeliveryEntry, DeliveryKind};

use super::*;
use crate::core::authority::hand_off;
use crate::core::client::PresentationTable;
use crate::core::client_v4::ClientV4;

fn entry(ordinal: u64, kind: DeliveryKind, bytes: &[u8]) -> DeliveryEntry {
    DeliveryEntry {
        ordinal,
        kind,
        bytes: bytes.to_vec(),
    }
}

fn cancel(epoch: [u8; 16]) -> Vec<u8> {
    encode_down(&TransferDown::Cancel {
        epoch,
        transfer: TransferId::new(1).expect("a nonzero transfer id"),
        reason: CancelReason::Aborted,
    })
    .expect("the cancel frame encodes")
}

/// HG1 / B10, F1-F4 and C-F: a replica refusal is 53, fences like BR-13,
/// keeps the view and the first text, and only `close` clears the fence.
#[test]
fn replica_refusal_fences_like_br13() {
    let mut core = BridgeCore::new();
    let link = open_and_poll(&mut core);
    let before = core.view();
    let rev = before.revision();
    let frame = encode_delta(&DeltaFrame {
        lane: LANE_COMBAT,
        server_tick: 0,
        event_seq: u64::MAX,
        ops: vec![],
    })
    .expect("F1: the delta frame encodes");
    let bytes = format!("{frame:02X?}");
    link.authority_end().send(&frame).expect("F1: room");
    assert_eq!(
        core.poll(10),
        BridgeCode::ReplicaRejected,
        "F1: {bytes} must fence as 53"
    );
    assert!(
        is_fenced(&core, BridgeCode::ReplicaRejected),
        "F1: {bytes} must leave the core fenced as ReplicaRejected"
    );
    assert!(
        Rc::ptr_eq(&before, &core.view()),
        "F1: {bytes} must keep the previous view Rc"
    );

    let fatal = core.last_error().to_string();
    assert!(
        fatal.starts_with("REPLICA_REJECTED: EventSeq at replica: expected "),
        "F2: last_error must name the replica refusal, got {fatal:?}"
    );
    assert!(
        fatal.ends_with(", got 18446744073709551615"),
        "F2: last_error must carry the offending seq, got {fatal:?}"
    );

    assert_eq!(
        core.poll(20),
        BridgeCode::ReplicaRejected,
        "F3: a repeating poll keeps the fence"
    );
    assert_eq!(
        core.submit_option(rev, 0),
        BridgeCode::ReplicaRejected,
        "F3: a fenced submit returns the fence"
    );
    assert_eq!(
        core.last_error(),
        fatal,
        "F3: a repeated fatal keeps the first text"
    );

    core.close();
    assert_eq!(core.view().revision(), 0, "F4: close resets the view");
    assert_eq!(
        core.last_error(),
        fatal,
        "F4: close keeps the last error text"
    );
    assert_eq!(
        core.poll(30),
        BridgeCode::NotOpen,
        "F4: a poll after close is NotOpen"
    );
    let dir = fixture_root();
    assert_eq!(
        core.open(dir.to_str().expect("F4: UTF-8 fixture path"), "", "", 1),
        BridgeCode::Ok,
        "F4: a fresh open after close succeeds"
    );
    assert_eq!(
        core.last_error(),
        "",
        "F4: a successful open clears the last error"
    );

    // C-F: the control is the same sequence with no hostile frame.
    let mut control = BridgeCore::new();
    open_and_poll(&mut control);
    assert_eq!(control.poll(10), BridgeCode::Ok, "C-F: a clean poll is Ok");
    assert!(
        !is_fenced(&control, BridgeCode::ReplicaRejected),
        "C-F: a clean poll is not fenced"
    );
}

/// HG2 / B11, V1 and C-V: a v4 `0x82` frame routes by its first byte to the
/// transfer pool; a pool refusal is 53 with the pool's own detail.
#[test]
fn v4_transfer_frames_route_to_the_pool() {
    let link = LocalLink::new(128);
    let mut end = link.client_end();
    let mut client = ClientV4::live_for_test(SessionEpoch([1; 16]), PresentationTable::default());
    let before = client.view();
    let frame = cancel([0xEE; 16]);
    let bytes = format!("{frame:02X?}");
    link.authority_end().send(&frame).expect("V1: room");
    let error = client
        .step(&mut end, &[], false, 0)
        .expect_err("V1: a foreign-epoch transfer is a pool refusal");
    assert_eq!(
        error.code,
        BridgeCode::ReplicaRejected,
        "V1: {bytes} must map to 53"
    );
    assert_eq!(
        error.detail, "WrongEpoch at transfer/pool",
        "V1: {bytes} must keep the pool's detail"
    );
    assert!(
        Rc::ptr_eq(&before, &client.view()),
        "V1: {bytes} must keep the previous view Rc"
    );
    assert_eq!(
        client.view().revision(),
        0,
        "V1: {bytes} must leave the revision at 0"
    );

    // C-V: the same frame with the session's own epoch is a clean no-op.
    let link = LocalLink::new(128);
    let mut end = link.client_end();
    let mut control = ClientV4::live_for_test(SessionEpoch([1; 16]), PresentationTable::default());
    let frame = cancel([1; 16]);
    let bytes = format!("{frame:02X?}");
    link.authority_end().send(&frame).expect("C-V: room");
    assert_eq!(
        control.step(&mut end, &[], false, 0),
        Ok(()),
        "C-V: {bytes} with the session epoch is accepted"
    );
    assert_eq!(
        control.view().revision(),
        0,
        "C-V: {bytes} leaves the revision at 0"
    );
}

/// HG3 / B12, B1-B2 and C-B: the hand-off queues deltas in order and stops at
/// the first transfer entry, which it never sends.
#[test]
fn transfer_entry_stops_the_hand_off_exactly() {
    let link = LocalLink::new(4);
    let mut end = link.authority_end();
    let entries = [
        entry(1, DeliveryKind::Delta, b"one"),
        entry(2, DeliveryKind::Transfer, b"two"),
        entry(3, DeliveryKind::Delta, b"three"),
    ];
    let error = hand_off(&entries, &mut end).expect_err("B1: a transfer entry is 54");
    assert_eq!(
        error.code,
        BridgeCode::UnexpectedTransfer,
        "B1: the transfer entry must be UnexpectedTransfer"
    );
    assert_eq!(error.detail, "transfer entry 2", "B1: the detail names it");
    assert_eq!(
        link.queued(),
        (0, 1),
        "B1: only the delta before the transfer is queued"
    );
    let mut client = link.client_end();
    assert_eq!(
        client.recv(),
        Some(b"one".to_vec()),
        "B1: the delta is queued"
    );
    assert_eq!(
        client.recv(),
        None,
        "B1: the transfer's bytes are not queued"
    );

    let link = LocalLink::new(4);
    let mut end = link.authority_end();
    let entries = [
        entry(1, DeliveryKind::Transfer, b"one"),
        entry(2, DeliveryKind::Delta, b"two"),
    ];
    let error = hand_off(&entries, &mut end).expect_err("B2: a leading transfer entry is 54");
    assert_eq!(
        error.code,
        BridgeCode::UnexpectedTransfer,
        "B2: the transfer entry must be UnexpectedTransfer"
    );
    assert_eq!(error.detail, "transfer entry 1", "B2: the detail names it");
    assert_eq!(
        link.queued(),
        (0, 0),
        "B2: nothing is queued before the transfer entry"
    );

    // C-B: three deltas all fit and the last ordinal is returned.
    let link = LocalLink::new(4);
    let mut end = link.authority_end();
    let entries = [
        entry(1, DeliveryKind::Delta, b"one"),
        entry(2, DeliveryKind::Delta, b"two"),
        entry(3, DeliveryKind::Delta, b"three"),
    ];
    assert_eq!(
        hand_off(&entries, &mut end),
        Ok(Some(3)),
        "C-B: the last accepted ordinal is 3"
    );
    assert_eq!(link.queued(), (0, 3), "C-B: all three deltas are queued");
}
