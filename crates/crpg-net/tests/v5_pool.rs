//! T204r1 implementer suite: the protocol v5 receiver gate (`pool_v5`),
//! derived from `tasks/T204r.md` part T204r1, test N3, through the public API
//! only.
//!
//! `pool_v5.rs` is `pool_v4.rs` by T026p4's V-1 substitutions and nothing
//! else. The transliteration test is V-1's `diff -B` check in Rust: both files
//! are read at compile time, whole-line `//` comments and blank lines are
//! dropped, the substitutions are applied to the v4 lines, and the two line
//! lists must be equal. The isolation test shows that each pool refuses the
//! other's delta bytes, and one end-to-end test takes v5 bytes through the
//! pool into a `ReplicaWorldV5`.

use crpg_net::codec::CodecError;
use crpg_net::codec_v4::encode_delta as encode_delta_v4;
use crpg_net::codec_v5::encode_delta as encode_delta_v5;
use crpg_net::pool_v4::{GateMode, ReassemblyPoolV4, TransferError, TransferLimitsV3};
use crpg_net::pool_v5::{
    DeltaOutcome, PublicationV3, ReassemblyPoolV5, ReceiverIdV5, ReplicaUpdateV5, TransferOutcome,
};
use crpg_net::protocol_transfer::TransferId;
use crpg_net::protocol_v3::{DeltaOp as V3Op, EncounterFacts, FactSet};
use crpg_net::protocol_v4::{
    DeltaFrame as DeltaFrameV4, DeltaOp as DeltaOpV4, NetId, Point, PositionFact, SessionEpoch,
};
use crpg_net::protocol_v5::{DeltaFrame, DeltaOp, OperationResult, OperationStatus, RefusalCode};
use crpg_net::replica_v5::ReplicaWorldV5;
use crpg_net::transfer_v3::{plan_transfer, SnapshotBodyV3, SnapshotEntityV3};

const Z16: [u8; 16] = [0; 16];

const POOL_V4: &str = include_str!("../src/pool_v4.rs");
const POOL_V5: &str = include_str!("../src/pool_v5.rs");

fn id(n: u64) -> NetId {
    NetId::new(n).expect("fixture net id is nonzero")
}

fn tid(n: u64) -> TransferId {
    TransferId::new(n).expect("fixture transfer id is nonzero")
}

// ---------------------------------------------------------------------------
// N3 — `pool_v5_is_a_transliteration`.
// ---------------------------------------------------------------------------

/// V-1's filter: whole-line `//` comments and blank lines removed, line
/// endings normalised.
fn code_lines(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim_end)
        .filter(|line| !line.trim_start().starts_with("//"))
        .filter(|line| !line.trim().is_empty())
        .map(str::to_owned)
        .collect()
}

/// V-1's substitutions, in one pass over a line: `codec_v4` to `codec_v5`,
/// `protocol_v4` to `protocol_v5`, `V4` to `V5`, `v4` to `v5`.
fn substitute(line: &str) -> String {
    line.replace("codec_v4", "codec_v5")
        .replace("protocol_v4", "protocol_v5")
        .replace("V4", "V5")
        .replace("v4", "v5")
}

#[test]
fn pool_v5_is_a_transliteration() {
    let v4 = code_lines(POOL_V4);
    let v5 = code_lines(POOL_V5);
    assert!(v4.len() > 500, "the v4 pool's code was not read");

    // The substitutions are exactly the lines that differ, so nothing here is
    // an empty check.
    let differing: Vec<&String> = v4
        .iter()
        .filter(|line| substitute(line) != **line)
        .collect();
    assert!(
        differing.len() >= 30,
        "only {} lines carry a substitution",
        differing.len()
    );

    let substituted: Vec<String> = v4.iter().map(|line| substitute(line)).collect();
    // `diff -B` prints only the substitutions when this is equal; on a
    // difference, name the first line that differs.
    if substituted != v5 {
        let first = substituted
            .iter()
            .zip(v5.iter())
            .position(|(a, b)| a != b)
            .unwrap_or(substituted.len().min(v5.len()));
        panic!(
            "pool_v5.rs is not pool_v4.rs by the V-1 substitutions; first difference at code \
             line {}: expected {:?}, found {:?} (lengths {} and {})",
            first + 1,
            substituted.get(first),
            v5.get(first),
            substituted.len(),
            v5.len()
        );
    }

    // No v4 name is left behind in the code of the v5 pool.
    for line in &v5 {
        assert!(
            !line.contains("V4") && !line.contains("v4"),
            "a v4 name survives in pool_v5.rs: {line:?}"
        );
    }
    // Re-exported from v3 and never copied, as in the v4 pool.
    assert!(v5
        .iter()
        .any(|line| line == "pub use crate::pool_v3::{PublicationV3, ReceiverStatusV3};"));
    assert!(v5
        .iter()
        .any(|line| line == "use crate::codec_v5::decode_delta;"));
    assert!(v5
        .iter()
        .any(|line| line == "use crate::protocol_v5::DeltaFrame;"));
}

// ---------------------------------------------------------------------------
// Version isolation.
// ---------------------------------------------------------------------------

fn v4_frame(seq: u64) -> DeltaFrameV4 {
    DeltaFrameV4 {
        lane: 0,
        server_tick: 10,
        event_seq: seq,
        ops: vec![DeltaOpV4::V3(V3Op::EntityEnter { entity: id(1) })],
    }
}

fn v5_frame(seq: u64, ops: Vec<DeltaOp>) -> DeltaFrame {
    DeltaFrame {
        lane: 0,
        server_tick: 10,
        event_seq: seq,
        ops,
    }
}

#[test]
fn each_pool_refuses_the_others_delta() {
    let v4_bytes = encode_delta_v4(&v4_frame(1)).expect("a v4 frame encodes");
    let v5_bytes = encode_delta_v5(&v5_frame(
        1,
        vec![DeltaOp::V4(DeltaOpV4::V3(V3Op::EntityEnter {
            entity: id(1),
        }))],
    ))
    .expect("a v5 frame encodes");
    assert_eq!(v4_bytes[0], 4);
    assert_eq!(v5_bytes[0], 5);

    let mut pool4 = ReassemblyPoolV4::new(TransferLimitsV3::v3()).expect("v3 limits");
    let mut pool5 = ReassemblyPoolV5::new(TransferLimitsV3::v3()).expect("v3 limits");
    let r4 = pool4.add_receiver(Z16, GateMode::Live).expect("receiver");
    let r5 = pool5.add_receiver(Z16, GateMode::Live).expect("receiver");
    assert_eq!(r5.get(), 1);

    let unsupported = Err(TransferError::Codec(CodecError::UnsupportedVersion));
    let before4 = pool4.status(r4).expect("status");
    let before5 = pool5.status(r5).expect("status");
    assert_eq!(pool5.offer_delta(r5, &v4_bytes, 1_000), unsupported);
    assert_eq!(pool4.offer_delta(r4, &v5_bytes, 1_000), unsupported);
    // A refusal changes nothing.
    assert_eq!(pool4.status(r4).expect("status"), before4);
    assert_eq!(pool5.status(r5).expect("status"), before5);

    // Controls: each pool takes its own wire.
    assert_eq!(
        pool4.offer_delta(r4, &v4_bytes, 1_000),
        Ok(crpg_net::pool_v4::DeltaOutcome::Released { count: 1 })
    );
    assert_eq!(
        pool5.offer_delta(r5, &v5_bytes, 1_000),
        Ok(DeltaOutcome::Released { count: 1 })
    );

    // The older wires too: a v3 byte 0 is refused by the v5 pool.
    let mut v3_bytes = v5_bytes.clone();
    v3_bytes[0] = 3;
    assert_eq!(pool5.offer_delta(r5, &v3_bytes, 1_000), unsupported);
}

// ---------------------------------------------------------------------------
// The v5 pool, end to end into the v5 replica.
// ---------------------------------------------------------------------------

fn rows(ids: &[u64]) -> SnapshotBodyV3 {
    SnapshotBodyV3 {
        entities: ids
            .iter()
            .map(|n| SnapshotEntityV3 {
                entity: id(*n),
                health: None,
                facts: FactSet::default(),
            })
            .collect(),
        turn: None,
        encounter: EncounterFacts::default(),
        timeline: None,
    }
}

#[test]
fn a_v5_session_goes_through_the_pool_into_the_replica() {
    let mut pool = ReassemblyPoolV5::new(TransferLimitsV3::v3()).expect("v3 limits");
    let receiver: ReceiverIdV5 = pool.add_receiver(Z16, GateMode::Live).expect("receiver");

    let point = Point::new([0, 0, 0]).expect("a point");
    let d1 = v5_frame(
        1,
        vec![
            DeltaOp::V4(DeltaOpV4::V3(V3Op::EntityEnter { entity: id(1) })),
            DeltaOp::V4(DeltaOpV4::Position {
                entity: id(1),
                position: Some(PositionFact {
                    point,
                    moving: false,
                }),
            }),
        ],
    );
    let d2 = v5_frame(
        2,
        vec![DeltaOp::OperationResult(OperationResult {
            epoch: Z16,
            seq: 1,
            tick: 10,
            status: OperationStatus::Refused {
                code: RefusalCode::Authority,
                reason: None,
            },
        })],
    );
    let d3 = v5_frame(
        3,
        vec![DeltaOp::OperationResult(OperationResult {
            epoch: Z16,
            seq: 2,
            tick: 10,
            status: OperationStatus::Applied,
        })],
    );
    let bytes = |frame: &DeltaFrame| encode_delta_v5(frame).expect("a frame encodes");
    let body = rows(&[1]);
    let plan = plan_transfer(Z16, tid(1), 10, 3, 8, &body).expect("fixture plan");
    assert_eq!(plan.len(), 2);

    assert_eq!(
        pool.offer_delta(receiver, &bytes(&d1), 1_000),
        Ok(DeltaOutcome::Released { count: 1 })
    );
    // A frame out of order waits, then is released with the one before it.
    assert_eq!(
        pool.offer_delta(receiver, &bytes(&d3), 1_000),
        Ok(DeltaOutcome::Buffered)
    );
    assert_eq!(
        pool.offer_delta(receiver, &bytes(&d2), 1_000),
        Ok(DeltaOutcome::Released { count: 2 })
    );
    assert_eq!(
        pool.offer_transfer(receiver, &plan[0], 1_000),
        Ok(TransferOutcome::Begun)
    );
    let published = pool
        .offer_transfer(receiver, &plan[1], 1_000)
        .expect("the snapshot completes");
    assert!(
        matches!(published, TransferOutcome::Published { transfer, .. } if transfer == tid(1)),
        "unexpected outcome {published:?}"
    );

    let mut updates = Vec::new();
    while let Some(update) = pool.pop_update(receiver) {
        updates.push(update);
    }
    let publication = PublicationV3 {
        transfer: tid(1),
        base_tick: 10,
        cursor: 3,
        body,
    };
    assert_eq!(
        updates,
        vec![
            ReplicaUpdateV5::Delta(d1.clone()),
            ReplicaUpdateV5::Delta(d2.clone()),
            ReplicaUpdateV5::Delta(d3.clone()),
            ReplicaUpdateV5::Snapshot(publication.clone()),
        ]
    );

    let mut through_pool = ReplicaWorldV5::new(SessionEpoch(Z16));
    for update in &updates {
        match update {
            ReplicaUpdateV5::Snapshot(publication) => {
                assert_eq!(through_pool.apply_snapshot(publication), Ok(()));
            }
            ReplicaUpdateV5::Delta(frame) => {
                assert_eq!(through_pool.apply_delta(frame), Ok(()));
            }
        }
    }
    let mut direct = ReplicaWorldV5::new(SessionEpoch(Z16));
    for frame in [&d1, &d2, &d3] {
        assert_eq!(direct.apply_delta(frame), Ok(()));
    }
    assert_eq!(direct.apply_snapshot(&publication), Ok(()));
    assert_eq!(through_pool, direct);
    assert_eq!(through_pool.v4().v3().next_event_seq(), 4);
    assert_eq!(through_pool.v4().v3().len(), 1);
}
