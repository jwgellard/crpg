//! T204r1 implementer suite: the protocol v5 client replica (`replica_v5`),
//! derived from `tasks/T204r.md` part T204r1, Behaviour N-1..N-3 and the tests
//! N1 and N2, through the public API only.
//!
//! N1 drives the scenarios of `tests/v4_replica.rs` (R2..R8 and the review-fix
//! survivors) on a `ReplicaWorldV4` fed the v4 frames and a `ReplicaWorldV5`
//! fed the same frames wrapped as `V4` ops, and compares the result of every
//! call, the whole v4 state after it, and (on a refusal) the pre-call clone.
//! The v4 replica is the oracle: no expectation of v4's is restated here
//! except as the result both replicas must give. N2 is the notice rule for an
//! `OperationResult`. The extra tests pin the order in which a frame's own
//! checks and ops run, and that a frame applies whole or not at all.

use crpg_core::Ulid;
use crpg_net::movement_v4::{MoveSample, SampleEntry};
use crpg_net::pool_v3::PublicationV3;
use crpg_net::protocol::{MAX_DELTA_OPS, SEQ_LAST};
use crpg_net::protocol_transfer::TransferId;
use crpg_net::protocol_v3::{DeltaOp as V3Op, EncounterFacts, FactSet, ReceiptStatus as V3Status};
use crpg_net::protocol_v4::{
    DeltaFrame as DeltaFrameV4, DeltaOp as DeltaOpV4, NetId, Point, PositionFact, SessionEpoch,
};
use crpg_net::protocol_v5::{
    DeltaFrame, DeltaOp, OperationResult, OperationStatus, ReasonId, RefusalCode,
};
use crpg_net::replica::ReplicaError;
use crpg_net::replica_v4::ReplicaWorldV4;
use crpg_net::replica_v5::ReplicaWorldV5;
use crpg_net::transfer_v3::{SnapshotBodyV3, SnapshotEntityV3};

// ---------------------------------------------------------------------------
// Fixtures.
// ---------------------------------------------------------------------------

const Z16: [u8; 16] = [0; 16];
const SEVEN: [u8; 16] = [7; 16];

fn id(n: u64) -> NetId {
    NetId::new(n).expect("fixture net id is nonzero")
}

fn tid(n: u64) -> TransferId {
    TransferId::new(n).expect("fixture transfer id is nonzero")
}

fn u(n: u128) -> Ulid {
    Ulid::from_u128(n)
}

fn p(x: i32, y: i32, z: i32) -> Point {
    Point::new([x, y, z]).expect("fixture point is within U3")
}

fn a() -> Point {
    p(0, 0, 0)
}

fn b() -> Point {
    p(65_536, 0, -131_072)
}

/// A v4 frame, the oracle's input.
fn f(seq: u64, tick: u64, ops: Vec<DeltaOpV4>) -> DeltaFrameV4 {
    DeltaFrameV4 {
        lane: 0,
        server_tick: tick,
        event_seq: seq,
        ops,
    }
}

/// The same frame as a v5 frame: every op wrapped in `V4`.
fn wrap(frame: &DeltaFrameV4) -> DeltaFrame {
    DeltaFrame {
        lane: frame.lane,
        server_tick: frame.server_tick,
        event_seq: frame.event_seq,
        ops: frame.ops.iter().cloned().map(DeltaOp::V4).collect(),
    }
}

/// A v5 frame of native v5 ops, on lane 0.
fn g(seq: u64, tick: u64, ops: Vec<DeltaOp>) -> DeltaFrame {
    DeltaFrame {
        lane: 0,
        server_tick: tick,
        event_seq: seq,
        ops,
    }
}

fn v3(op: V3Op) -> DeltaOpV4 {
    DeltaOpV4::V3(op)
}

fn enter(n: u64) -> DeltaOpV4 {
    v3(V3Op::EntityEnter { entity: id(n) })
}

fn leave(n: u64) -> DeltaOpV4 {
    v3(V3Op::EntityLeave { entity: id(n) })
}

fn despawned(n: u64) -> DeltaOpV4 {
    v3(V3Op::Despawned { entity: id(n) })
}

fn pos(entity: u64, point: Point, moving: bool) -> DeltaOpV4 {
    DeltaOpV4::Position {
        entity: id(entity),
        position: Some(PositionFact { point, moving }),
    }
}

fn forget(entity: u64) -> DeltaOpV4 {
    DeltaOpV4::Position {
        entity: id(entity),
        position: None,
    }
}

fn moved(entity: u64, points: Vec<Point>) -> DeltaOpV4 {
    DeltaOpV4::Moved {
        entity: id(entity),
        points,
    }
}

fn entry(entity: u64, point: Point, moving: bool) -> SampleEntry {
    SampleEntry {
        entity: id(entity),
        point,
        moving,
    }
}

fn sample(tick: u64, processed_seq: u64, entries: Vec<SampleEntry>) -> MoveSample {
    MoveSample {
        server_tick: tick,
        processed_seq,
        entries,
    }
}

fn e0() -> SnapshotBodyV3 {
    SnapshotBodyV3 {
        entities: vec![],
        turn: None,
        encounter: EncounterFacts::default(),
        timeline: None,
    }
}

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
        ..e0()
    }
}

fn snap(cursor: u64, base: u64, body: SnapshotBodyV3) -> PublicationV3 {
    PublicationV3 {
        transfer: tid(1),
        base_tick: base,
        cursor,
        body,
    }
}

fn applied(epoch: [u8; 16], seq: u64) -> DeltaOp {
    DeltaOp::OperationResult(OperationResult {
        epoch,
        seq,
        tick: 0,
        status: OperationStatus::Applied,
    })
}

// ---------------------------------------------------------------------------
// The twin: a v4 oracle and a v5 replica driven in step.
// ---------------------------------------------------------------------------

struct Twin {
    oracle: ReplicaWorldV4,
    replica: ReplicaWorldV5,
}

impl Twin {
    fn new() -> Self {
        Self::with_epoch(Z16)
    }

    fn with_epoch(epoch: [u8; 16]) -> Self {
        Self {
            oracle: ReplicaWorldV4::new(SessionEpoch(epoch)),
            replica: ReplicaWorldV5::new(SessionEpoch(epoch)),
        }
    }

    fn agree(&self) {
        assert_eq!(
            self.replica.v4(),
            &self.oracle,
            "the v5 replica's v4 state differs from the v4 oracle"
        );
    }

    /// One v4 frame on the oracle and the same frame wrapped on the replica:
    /// the same `Result`, the same state, and a refusal changes nothing.
    fn frame(&mut self, frame: DeltaFrameV4) -> Result<(), ReplicaError> {
        let before = self.replica.clone();
        let expected = self.oracle.apply_delta(&frame);
        let got = self.replica.apply_delta(&wrap(&frame));
        assert_eq!(got, expected, "the two replicas disagree on {frame:?}");
        self.agree();
        if got.is_err() {
            assert_eq!(self.replica, before, "a refusal changed the v5 replica");
        }
        got
    }

    fn snapshot(&mut self, publication: &PublicationV3) -> Result<(), ReplicaError> {
        let before = self.replica.clone();
        let expected = self.oracle.apply_snapshot(publication);
        let got = self.replica.apply_snapshot(publication);
        assert_eq!(got, expected, "the two replicas disagree on a publication");
        self.agree();
        if got.is_err() {
            assert_eq!(self.replica, before, "a refusal changed the v5 replica");
        }
        got
    }

    fn sample(&mut self, sample: &MoveSample) -> usize {
        let expected = self.oracle.apply_sample(sample);
        let got = self.replica.apply_sample(sample);
        assert_eq!(got, expected, "the two replicas disagree on a sample");
        self.agree();
        got
    }

    fn ok(&mut self, frame: DeltaFrameV4) {
        assert_eq!(self.frame(frame), Ok(()));
    }

    fn err(&mut self, frame: DeltaFrameV4, expected: ReplicaError) {
        assert_eq!(self.frame(frame), Err(expected));
    }
}

/// The contract's "anchors": two rows and a position for each.
fn anchored() -> Twin {
    let mut twin = Twin::new();
    twin.ok(f(
        1,
        100,
        vec![enter(1), enter(2), pos(1, a(), false), pos(2, b(), true)],
    ));
    twin
}

fn unknown(n: u64) -> ReplicaError {
    ReplicaError::UnknownEntity { entity: id(n) }
}

fn ev(seq: u64, tick: u64, ops: Vec<V3Op>) -> DeltaFrameV4 {
    f(seq, tick, ops.into_iter().map(DeltaOpV4::V3).collect())
}

// ---------------------------------------------------------------------------
// N1 — `v4_ops_differential`.
// ---------------------------------------------------------------------------

#[test]
fn n1_construction_is_v4s() {
    let replica = ReplicaWorldV5::new(SessionEpoch(SEVEN));
    assert_eq!(replica.v4(), &ReplicaWorldV4::new(SessionEpoch(SEVEN)));
    assert_eq!(replica.v4().v3().epoch(), SessionEpoch(SEVEN));
    assert_eq!(replica.v4().v3().next_event_seq(), 1);
    assert_eq!(replica.v4().v3().server_tick(), 0);
    assert_ne!(replica, ReplicaWorldV5::new(SessionEpoch(Z16)));
}

/// N1: every frame of `tests/v4_replica.rs`'s scenarios, wrapped as v5.
#[test]
fn v4_ops_differential() {
    n1_v4_ops_differential_v3_scenario();
    n1_v4_ops_differential_multi_fault_precedence();
    n1_v4_ops_differential_anchors_and_removal();
    n1_v4_ops_differential_moved_and_removers();
    n1_v4_ops_differential_samples_and_anchors();
    n1_v4_ops_differential_snapshot_clears_positions();
    n1_v4_ops_differential_mid_frame_failure_and_last_sequence();
}

/// `tests/v4_replica.rs` R2: every v3 op and every v3 refusal, a publication
/// in the middle, the row cap, and the last sequence.
fn n1_v4_ops_differential_v3_scenario() {
    let mut twin = Twin::new();

    // 1 — one mixed legal frame.
    let step1 = vec![
        V3Op::EntityEnter { entity: id(1) },
        V3Op::EntityEnter { entity: id(2) },
        V3Op::Health {
            entity: id(1),
            health: 3,
            max_health: 10,
            dead: false,
        },
        V3Op::Turn {
            active: Some(id(1)),
            round: 1,
        },
        V3Op::ActionResolved {
            actor: id(1),
            target: id(2),
            ability: u(1),
            outcome: "success".to_string(),
            damage: 0,
        },
        V3Op::TurnStarted {
            actor: id(1),
            round: 1,
        },
        V3Op::Receipt {
            epoch: Z16,
            lane: 0,
            seq: 1,
            processed_tick: 0,
            status: V3Status::Applied,
        },
        V3Op::Spawned { entity: id(2) },
        V3Op::Died { entity: id(2) },
    ];
    twin.ok(ev(1, 10, step1));
    assert_eq!(twin.replica.v4().v3().next_event_seq(), 2);
    assert_eq!(twin.replica.v4().v3().server_tick(), 10);
    // 2 — a stale sequence.
    twin.err(
        ev(1, 11, vec![]),
        ReplicaError::EventSeq {
            expected: 2,
            got: 1,
        },
    );
    // 3 — a foreign lane.
    let mut bad_lane = ev(2, 2, vec![]);
    bad_lane.lane = 1;
    twin.err(bad_lane, ReplicaError::WrongLane { got: 1 });
    // 4 — one op over the frame bound.
    let too_many = vec![V3Op::Spawned { entity: id(1) }; MAX_DELTA_OPS + 1];
    twin.err(ev(2, 2, too_many), ReplicaError::TooManyOps { got: 257 });
    // 5 — health for an unknown id.
    let health9 = V3Op::Health {
        entity: id(9),
        health: 1,
        max_health: 1,
        dead: false,
    };
    twin.err(ev(2, 2, vec![health9]), unknown(9));
    // 6 — a duplicate enter.
    twin.err(
        ev(2, 2, vec![V3Op::EntityEnter { entity: id(1) }]),
        ReplicaError::DuplicateEntity { entity: id(1) },
    );
    // 7 — a leave.
    twin.ok(ev(2, 12, vec![V3Op::EntityLeave { entity: id(2) }]));
    // 8 — a re-enter of a retired id.
    twin.err(
        ev(3, 3, vec![V3Op::EntityEnter { entity: id(2) }]),
        ReplicaError::ReusedEntityId { entity: id(2) },
    );
    // 9 — a receipt of another epoch.
    let foreign_receipt = V3Op::Receipt {
        epoch: [1; 16],
        lane: 0,
        seq: 1,
        processed_tick: 0,
        status: V3Status::Applied,
    };
    twin.err(ev(3, 3, vec![foreign_receipt]), ReplicaError::WrongEpoch);
    // 10 — an encounter end.
    twin.ok(ev(
        3,
        13,
        vec![V3Op::EncounterEnded {
            encounter: u(3),
            round: 1,
        }],
    ));
    // 11 — a publication.
    let body = SnapshotBodyV3 {
        entities: vec![
            SnapshotEntityV3 {
                entity: id(1),
                health: Some(crpg_net::protocol_transfer::HealthFact {
                    health: 5,
                    max_health: 10,
                    dead: false,
                }),
                facts: FactSet::default(),
            },
            SnapshotEntityV3 {
                entity: id(3),
                health: None,
                facts: FactSet::default(),
            },
        ],
        turn: Some(crpg_net::protocol_transfer::TurnFact {
            active: Some(id(3)),
            round: 2,
        }),
        encounter: EncounterFacts::default(),
        timeline: None,
    };
    assert_eq!(twin.snapshot(&snap(3, 20, body)), Ok(()));
    assert_eq!(twin.replica.v4().v3().next_event_seq(), 4);
    assert_eq!(twin.replica.v4().v3().server_tick(), 20);
    // 12 — a re-enter of a retired id.
    twin.err(
        ev(4, 4, vec![V3Op::EntityEnter { entity: id(2) }]),
        ReplicaError::ReusedEntityId { entity: id(2) },
    );
    // 13 — a fresh enter and a health.
    let health4 = V3Op::Health {
        entity: id(4),
        health: 1,
        max_health: 1,
        dead: true,
    };
    twin.ok(ev(
        4,
        21,
        vec![V3Op::EntityEnter { entity: id(4) }, health4],
    ));
    // 14 — a publication below the last applied sequence.
    assert_eq!(
        twin.snapshot(&snap(2, 20, e0())),
        Err(ReplicaError::SnapshotCursor { min: 4, got: 2 })
    );
    // 15 — notices for an unknown id, each in its own frame.
    for op in [
        V3Op::Spawned { entity: id(9) },
        V3Op::Died { entity: id(9) },
        V3Op::EntityLeave { entity: id(9) },
        V3Op::Despawned { entity: id(9) },
    ] {
        twin.err(ev(5, 5, vec![op]), unknown(9));
    }
    // 16 — a turn naming an unknown id.
    twin.err(
        ev(
            5,
            5,
            vec![V3Op::Turn {
                active: Some(id(9)),
                round: 3,
            }],
        ),
        unknown(9),
    );
    // 17 — an action resolution: actor first, then target.
    let resolved = |actor, target| V3Op::ActionResolved {
        actor: id(actor),
        target: id(target),
        ability: u(1),
        outcome: "success".to_string(),
        damage: 0,
    };
    twin.err(ev(5, 5, vec![resolved(9, 8)]), unknown(9));
    twin.err(ev(5, 5, vec![resolved(1, 8)]), unknown(8));
    // 18 — a turn start naming an unknown id.
    twin.err(
        ev(
            5,
            5,
            vec![V3Op::TurnStarted {
                actor: id(9),
                round: 3,
            }],
        ),
        unknown(9),
    );
    // 19 — a despawn of a live row.
    twin.ok(ev(5, 22, vec![V3Op::Despawned { entity: id(4) }]));
    // 20 — a second despawn.
    twin.err(
        ev(6, 6, vec![V3Op::Despawned { entity: id(4) }]),
        unknown(4),
    );
    // 21 — fill the replica to its row cap.
    let mut next = 5;
    for seq in 6..=13u64 {
        let count = if seq == 13 { 254 } else { 256 };
        let ops: Vec<V3Op> = (next..next + count)
            .map(|n| V3Op::EntityEnter { entity: id(n) })
            .collect();
        next += count;
        twin.ok(ev(seq, seq, ops));
    }
    assert_eq!(next, 2_051);
    assert_eq!(twin.replica.v4().v3().len(), 2_048);
    // 22 — one row over the cap.
    twin.err(
        ev(14, 14, vec![V3Op::EntityEnter { entity: id(2_051) }]),
        ReplicaError::TooManyEntities,
    );
    // 23 — a leave makes room for the enter.
    twin.ok(ev(
        14,
        14,
        vec![
            V3Op::EntityLeave { entity: id(1) },
            V3Op::EntityEnter { entity: id(2_051) },
        ],
    ));
    assert_eq!(twin.replica.v4().v3().len(), 2_048);
    // 24 — a publication at the last sequence closes the session.
    assert_eq!(twin.snapshot(&snap(SEQ_LAST, 30, e0())), Ok(()));
    assert_eq!(twin.replica.v4().v3().next_event_seq(), u64::MAX);
    // 25 — nothing more is accepted.
    twin.err(
        ev(u64::MAX, 31, vec![]),
        ReplicaError::EventSeq {
            expected: u64::MAX,
            got: u64::MAX,
        },
    );
    // The control for step 4: a frame at the bound is accepted.
    let mut fresh = Twin::new();
    fresh.ok(ev(1, 1, vec![V3Op::EntityEnter { entity: id(1) }]));
    fresh.ok(ev(
        2,
        2,
        vec![V3Op::Spawned { entity: id(1) }; MAX_DELTA_OPS],
    ));
}

/// The check order of a frame: lane, then op count, then sequence, then ops.
fn n1_v4_ops_differential_multi_fault_precedence() {
    let many = vec![V3Op::Spawned { entity: id(1) }; MAX_DELTA_OPS + 1];
    let mut lane1 = ev(7, 7, many.clone());
    lane1.lane = 1;
    // Lane 1, 257 ops and a wrong event_seq: the lane wins.
    Twin::new().err(lane1, ReplicaError::WrongLane { got: 1 });
    // Lane 0, 257 ops and a wrong event_seq: the count wins.
    Twin::new().err(ev(7, 7, many), ReplicaError::TooManyOps { got: 257 });
    // A wrong event_seq with an unknown-entity op: the sequence wins.
    let health9 = V3Op::Health {
        entity: id(9),
        health: 1,
        max_health: 1,
        dead: false,
    };
    let seq_first = ReplicaError::EventSeq {
        expected: 1,
        got: 7,
    };
    Twin::new().err(ev(7, 7, vec![health9]), seq_first);
    // On v4 ops: a wrong event_seq with a dangling position.
    let mut twin = Twin::new();
    twin.err(f(7, 7, vec![pos(9, a(), false)]), seq_first);
    // Lane 1 with a v4-only op, and 257 v4-only ops, keep the same order.
    let mut lane1 = f(7, 7, vec![moved(9, vec![a(), b()])]);
    lane1.lane = 1;
    twin.err(lane1, ReplicaError::WrongLane { got: 1 });
    twin.err(
        f(7, 7, vec![forget(9); MAX_DELTA_OPS + 1]),
        ReplicaError::TooManyOps { got: 257 },
    );
    // `event_seq` above `SEQ_LAST` is an EventSeq even when it is expected.
    twin.err(
        f(SEQ_LAST + 1, 7, vec![]),
        ReplicaError::EventSeq {
            expected: 1,
            got: SEQ_LAST + 1,
        },
    );
    // Controls: the right sequence reaches the op.
    twin.err(f(1, 7, vec![pos(9, a(), false)]), unknown(9));
    twin.ok(f(1, 7, vec![]));
    assert_eq!(twin.replica.v4().v3().next_event_seq(), 2);
}

/// R3: anchors, a forget, a leave and a despawn.
fn n1_v4_ops_differential_anchors_and_removal() {
    let mut twin = anchored();
    assert_eq!(twin.replica.v4().positions().len(), 2);
    twin.ok(f(2, 101, vec![forget(1)]));
    assert_eq!(twin.replica.v4().position(id(1)), None);
    assert!(twin.replica.v4().v3().entity(id(1)).is_some());
    twin.ok(f(3, 102, vec![leave(2)]));
    assert!(twin.replica.v4().positions().is_empty());
    assert!(twin.replica.v4().v3().entity(id(2)).is_none());
    twin.err(f(4, 103, vec![pos(9, a(), false)]), unknown(9));
    twin.err(f(4, 103, vec![forget(9)]), unknown(9));
    twin.err(f(4, 103, vec![pos(2, a(), false)]), unknown(2));
    twin.err(f(4, 103, vec![forget(2)]), unknown(2));
    twin.ok(f(4, 103, vec![enter(3), pos(3, a(), false), despawned(3)]));
    assert!(twin.replica.v4().positions().is_empty());
    twin.ok(f(5, 104, vec![forget(1)]));
    twin.ok(f(6, 105, vec![enter(4), pos(4, b(), true), leave(4)]));
    twin.ok(f(7, 106, vec![pos(1, b(), true)]));
    assert_eq!(twin.replica.v4().positions().len(), 1);
    assert_eq!(twin.replica.v4().position(id(1)).map(|s| s.tick), Some(106));
}

/// R4: `Moved` is an unchecked notice, and only a leave or a despawn removes
/// a position.
fn n1_v4_ops_differential_moved_and_removers() {
    let mut twin = Twin::new();
    twin.ok(f(1, 100, vec![enter(1)]));
    twin.ok(f(2, 101, vec![moved(1, vec![a(), b()])]));
    twin.ok(f(3, 102, vec![moved(9, vec![a(), b()])]));
    twin.ok(f(4, 103, vec![moved(5, vec![a(), b()]), enter(5)]));
    assert!(twin.replica.v4().positions().is_empty());
    twin.ok(f(5, 104, vec![pos(1, a(), true)]));
    twin.ok(f(6, 105, vec![moved(1, vec![b(), a()])]));
    assert_eq!(twin.replica.v4().position(id(1)).map(|s| s.tick), Some(104));
    let far = p(3 * 65_536, 65_536, 7 * 65_536);
    twin.ok(f(
        7,
        106,
        vec![enter(6), moved(1, vec![far, b()]), pos(6, b(), true)],
    ));

    let mut twin = anchored();
    let health = V3Op::Health {
        entity: id(1),
        health: 3,
        max_health: 10,
        dead: false,
    };
    for (n, op) in [
        v3(V3Op::Died { entity: id(1) }),
        v3(V3Op::Spawned { entity: id(1) }),
        v3(health),
    ]
    .into_iter()
    .enumerate()
    {
        let seq = 2 + n as u64;
        twin.ok(f(seq, 100 + seq, vec![op]));
        assert_eq!(twin.replica.v4().positions().len(), 2, "op {n}");
    }
    twin.ok(f(5, 105, vec![despawned(1)]));
    assert_eq!(twin.replica.v4().positions().len(), 1);
    twin.ok(f(6, 106, vec![leave(2)]));
    assert!(twin.replica.v4().positions().is_empty());
}

/// R5 and R8: samples and anchors, newest wins.
fn n1_v4_ops_differential_samples_and_anchors() {
    let mut twin = anchored();
    twin.ok(f(2, 101, vec![enter(3)]));
    assert_eq!(
        twin.sample(&sample(100, 1, vec![entry(1, p(1, 0, 0), true)])),
        0
    );
    let two = sample(
        101,
        2,
        vec![
            entry(1, p(1, 0, 0), true),
            entry(2, p(2, 0, 0), true),
            entry(3, a(), false),
            entry(9, a(), false),
        ],
    );
    assert_eq!(twin.sample(&two), 2);
    assert_eq!(twin.sample(&sample(99, 3, vec![entry(1, a(), false)])), 0);
    assert_eq!(twin.sample(&sample(102, 4, vec![])), 0);
    let twice = sample(
        103,
        5,
        vec![entry(2, p(5, 0, 0), false), entry(2, p(6, 0, 0), true)],
    );
    assert_eq!(twin.sample(&twice), 1);

    let mut twin = anchored();
    assert_eq!(
        twin.sample(&sample(105, 1, vec![entry(1, p(1, 0, 0), true)])),
        1
    );
    assert_eq!(
        twin.sample(&sample(105, 7, vec![entry(1, p(3, 0, 0), true)])),
        0
    );
    twin.ok(f(2, 104, vec![pos(1, a(), false)]));
    twin.ok(f(3, 105, vec![pos(1, a(), false)]));
    twin.ok(f(4, 106, vec![pos(1, b(), true)]));
    twin.ok(f(5, 90, vec![forget(2)]));
    twin.ok(f(6, 80, vec![pos(2, a(), false)]));
    assert_eq!(twin.replica.v4().position(id(2)).map(|s| s.tick), Some(80));
}

/// R6: a snapshot clears positions; a refused one changes nothing.
fn n1_v4_ops_differential_snapshot_clears_positions() {
    let mut twin = anchored();
    assert_eq!(
        twin.sample(&sample(101, 2, vec![entry(1, p(1, 0, 0), true)])),
        1
    );
    assert_eq!(
        twin.snapshot(&snap(0, 50, rows(&[1, 2]))),
        Err(ReplicaError::SnapshotCursor { min: 1, got: 0 })
    );
    assert_eq!(
        twin.snapshot(&snap(1, 50, rows(&[2, 1]))),
        Err(ReplicaError::SnapshotOrder { entity: id(1) })
    );
    assert_eq!(twin.replica.v4().positions().len(), 2);
    assert_eq!(twin.snapshot(&snap(1, 50, rows(&[1, 2]))), Ok(()));
    assert!(twin.replica.v4().positions().is_empty());
    assert_eq!(twin.replica.v4().v3().next_event_seq(), 2);
    assert_eq!(twin.replica.v4().v3().server_tick(), 50);
    twin.ok(f(2, 102, vec![pos(1, b(), true)]));
    assert_eq!(twin.snapshot(&snap(2, 60, rows(&[2]))), Ok(()));
    assert!(twin.replica.v4().positions().is_empty());
    assert!(twin.replica.v4().v3().entity(id(1)).is_none());
}

/// R7 and the review-fix survivor: a mid-frame failure changes nothing, and
/// `event_seq` above `SEQ_LAST` wins over an op error.
fn n1_v4_ops_differential_mid_frame_failure_and_last_sequence() {
    let mut twin = anchored();
    twin.err(
        f(2, 101, vec![pos(1, b(), true), leave(2), forget(9)]),
        unknown(9),
    );
    twin.err(
        f(2, 101, vec![forget(1), enter(1)]),
        ReplicaError::DuplicateEntity { entity: id(1) },
    );
    twin.err(
        f(
            2,
            101,
            vec![enter(3), pos(3, a(), true), forget(2), pos(9, a(), true)],
        ),
        unknown(9),
    );
    assert!(twin.replica.v4().v3().entity(id(3)).is_none());
    twin.ok(f(2, 101, vec![pos(1, b(), true), leave(2)]));

    let mut twin = anchored();
    assert_eq!(twin.snapshot(&snap(SEQ_LAST, 50, rows(&[1, 2]))), Ok(()));
    let expected = ReplicaError::EventSeq {
        expected: u64::MAX,
        got: u64::MAX,
    };
    twin.err(f(u64::MAX, 51, vec![pos(9, a(), false)]), expected);
    twin.err(f(u64::MAX, 51, vec![forget(9)]), expected);
    twin.err(f(u64::MAX, 51, vec![leave(9)]), expected);
    twin.err(f(u64::MAX, 51, vec![pos(1, b(), true)]), expected);
    twin.err(f(u64::MAX, 51, vec![]), expected);
}

// ---------------------------------------------------------------------------
// N-1 — one frame applies whole or not at all, ops in frame order.
// ---------------------------------------------------------------------------

/// A refusal late in a frame discards the whole frame, including v4 ops
/// that had already applied on the working copy.
#[test]
fn n1_a_failed_frame_leaves_the_replica_as_it_was() {
    let mut replica = ReplicaWorldV5::new(SessionEpoch(SEVEN));
    assert_eq!(
        replica.apply_delta(&g(
            1,
            10,
            vec![DeltaOp::V4(enter(1)), DeltaOp::V4(pos(1, a(), false))]
        )),
        Ok(())
    );
    let before = replica.clone();

    // A wrong-epoch result after ops that applied.
    let frame = g(
        2,
        20,
        vec![
            DeltaOp::V4(enter(2)),
            DeltaOp::V4(pos(2, b(), true)),
            DeltaOp::V4(leave(1)),
            applied(Z16, 1),
        ],
    );
    assert_eq!(replica.apply_delta(&frame), Err(ReplicaError::WrongEpoch));
    assert_eq!(replica, before);
    assert!(replica.v4().v3().entity(id(2)).is_none());
    assert!(replica.v4().v3().entity(id(1)).is_some());
    assert_eq!(replica.v4().position(id(1)).map(|s| s.tick), Some(10));

    // An op error after a result that was fine.
    let frame = g(
        2,
        20,
        vec![
            DeltaOp::V4(enter(2)),
            applied(SEVEN, 1),
            DeltaOp::V4(forget(9)),
        ],
    );
    assert_eq!(replica.apply_delta(&frame), Err(unknown(9)));
    assert_eq!(replica, before);

    // The control: the frame without the bad op commits whole.
    let frame = g(
        2,
        20,
        vec![
            DeltaOp::V4(enter(2)),
            applied(SEVEN, 1),
            DeltaOp::V4(pos(2, b(), true)),
            DeltaOp::V4(leave(1)),
        ],
    );
    assert_eq!(replica.apply_delta(&frame), Ok(()));
    assert!(replica.v4().v3().entity(id(2)).is_some());
    assert!(replica.v4().v3().entity(id(1)).is_none());
    assert_eq!(replica.v4().positions().len(), 1);
    assert_eq!(replica.v4().position(id(2)).map(|s| s.tick), Some(20));
    assert_eq!(replica.v4().v3().next_event_seq(), 3);
    assert_eq!(replica.v4().v3().server_tick(), 20);
}

/// Ops run in frame order, so the first fault wins: a v4 op before a bad
/// result, and a bad result before a v4 op.
#[test]
fn n1_the_first_faulty_op_wins() {
    let mut replica = ReplicaWorldV5::new(SessionEpoch(SEVEN));
    let bad_result_second = g(1, 1, vec![DeltaOp::V4(forget(9)), applied(Z16, 1)]);
    assert_eq!(replica.apply_delta(&bad_result_second), Err(unknown(9)));
    let bad_result_first = g(1, 1, vec![applied(Z16, 1), DeltaOp::V4(forget(9))]);
    assert_eq!(
        replica.apply_delta(&bad_result_first),
        Err(ReplicaError::WrongEpoch)
    );
    assert_eq!(replica, ReplicaWorldV5::new(SessionEpoch(SEVEN)));
}

/// A frame's own checks run before any op, in v4's order, with a result in it.
#[test]
fn n1_frame_checks_come_before_the_ops() {
    let mut replica = ReplicaWorldV5::new(SessionEpoch(SEVEN));
    let bad = applied(Z16, 1);

    let mut lane1 = g(7, 7, vec![bad.clone(); MAX_DELTA_OPS + 1]);
    lane1.lane = 1;
    assert_eq!(
        replica.apply_delta(&lane1),
        Err(ReplicaError::WrongLane { got: 1 })
    );
    assert_eq!(
        replica.apply_delta(&g(7, 7, vec![bad.clone(); MAX_DELTA_OPS + 1])),
        Err(ReplicaError::TooManyOps { got: 257 })
    );
    assert_eq!(
        replica.apply_delta(&g(7, 7, vec![bad.clone()])),
        Err(ReplicaError::EventSeq {
            expected: 1,
            got: 7
        })
    );
    assert_eq!(
        replica.apply_delta(&g(SEQ_LAST + 1, 7, vec![])),
        Err(ReplicaError::EventSeq {
            expected: 1,
            got: SEQ_LAST + 1
        })
    );
    assert_eq!(
        replica.apply_delta(&g(1, 7, vec![bad])),
        Err(ReplicaError::WrongEpoch)
    );
    assert_eq!(replica, ReplicaWorldV5::new(SessionEpoch(SEVEN)));
    // At the bound, with results only, a frame of 256 results is accepted.
    assert_eq!(
        replica.apply_delta(&g(1, 7, vec![applied(SEVEN, 1); MAX_DELTA_OPS])),
        Ok(())
    );
}

// ---------------------------------------------------------------------------
// N2 — `result_is_a_notice`.
// ---------------------------------------------------------------------------

fn result(epoch: [u8; 16], seq: u64, status: OperationStatus) -> DeltaOp {
    DeltaOp::OperationResult(OperationResult {
        epoch,
        seq,
        tick: 0,
        status,
    })
}

#[test]
fn result_is_a_notice() {
    let mut replica = ReplicaWorldV5::new(SessionEpoch(SEVEN));
    // Give the replica some state so that "nothing is stored" can show.
    assert_eq!(
        replica.apply_delta(&g(
            1,
            4,
            vec![DeltaOp::V4(enter(1)), DeltaOp::V4(pos(1, a(), true))]
        )),
        Ok(())
    );

    // Another epoch: WrongEpoch, the replica unchanged.
    let before = replica.clone();
    let foreign = result(Z16, 1, OperationStatus::Applied);
    assert_eq!(
        replica.apply_delta(&g(2, 9, vec![foreign])),
        Err(ReplicaError::WrongEpoch)
    );
    assert_eq!(replica, before);

    // Its own epoch: applies, and the v4 replica moves only in the next
    // sequence (+1) and the tick.
    let mut expected = before.v4().clone();
    assert_eq!(expected.apply_delta(&f(2, 9, vec![])), Ok(()));
    let own = result(SEVEN, 1, OperationStatus::Applied);
    assert_eq!(replica.apply_delta(&g(2, 9, vec![own])), Ok(()));
    assert_eq!(replica.v4(), &expected);
    assert_eq!(
        replica.v4().v3().next_event_seq(),
        before.v4().v3().next_event_seq() + 1
    );
    assert_eq!(replica.v4().v3().server_tick(), 9);
    assert_eq!(replica.v4().v3().entities(), before.v4().v3().entities());
    assert_eq!(replica.v4().positions(), before.v4().positions());
    assert_eq!(replica.v4().sample_clock(), before.v4().sample_clock());
}

/// The fresh-replica form of N2, as the contract states it, and the refused
/// statuses: no status is stored, and the epoch alone decides.
#[test]
fn n2_result_on_a_fresh_replica_and_every_status() {
    let mut replica = ReplicaWorldV5::new(SessionEpoch(SEVEN));
    let fresh = replica.clone();
    let contract = DeltaOp::OperationResult(OperationResult {
        epoch: Z16,
        seq: 1,
        tick: 0,
        status: OperationStatus::Applied,
    });
    assert_eq!(
        replica.apply_delta(&g(1, 0, vec![contract])),
        Err(ReplicaError::WrongEpoch)
    );
    assert_eq!(replica, fresh);
    assert_eq!(
        replica.apply_delta(&g(1, 0, vec![applied(SEVEN, 1)])),
        Ok(())
    );
    let mut moved_only = fresh.v4().clone();
    assert_eq!(moved_only.apply_delta(&f(1, 0, vec![])), Ok(()));
    assert_eq!(replica.v4(), &moved_only);
    assert_eq!(replica.v4().v3().next_event_seq(), 2);
    assert_eq!(replica.v4().v3().server_tick(), 0);

    // Every refusal code, with and without a reason, by epoch alone.
    let reason = ReasonId::new("rest.in_encounter").expect("a reason id");
    for (n, code) in (1u8..=11).map(|c| (c, RefusalCode::from_u8(c).expect("a code"))) {
        let reason = if code == RefusalCode::Precondition || code == RefusalCode::Run {
            Some(reason.clone())
        } else {
            None
        };
        let status = OperationStatus::Refused { code, reason };
        let seq = 2;
        let mut own = replica.clone();
        let mut oracle = own.v4().clone();
        assert_eq!(
            own.apply_delta(&g(seq, 0, vec![result(SEVEN, 1, status.clone())])),
            Ok(()),
            "code {n}"
        );
        assert_eq!(oracle.apply_delta(&f(seq, 0, vec![])), Ok(()));
        assert_eq!(own.v4(), &oracle, "code {n}");
        let mut foreign = replica.clone();
        assert_eq!(
            foreign.apply_delta(&g(seq, 0, vec![result(Z16, 1, status)])),
            Err(ReplicaError::WrongEpoch),
            "code {n}"
        );
        assert_eq!(foreign, replica, "code {n}");
    }
}

/// N-3: a snapshot and a sample are v4's, and a result changes neither.
#[test]
fn n3_snapshot_and_sample_are_v4s() {
    let mut replica = ReplicaWorldV5::new(SessionEpoch(Z16));
    let mut oracle = ReplicaWorldV4::new(SessionEpoch(Z16));
    assert_eq!(
        replica.apply_delta(&g(
            1,
            100,
            vec![
                DeltaOp::V4(enter(1)),
                DeltaOp::V4(pos(1, a(), false)),
                applied(Z16, 1)
            ]
        )),
        Ok(())
    );
    assert_eq!(
        oracle.apply_delta(&f(1, 100, vec![enter(1), pos(1, a(), false)])),
        Ok(())
    );
    let s = sample(101, 2, vec![entry(1, p(1, 0, 0), true)]);
    assert_eq!(replica.apply_sample(&s), 1);
    assert_eq!(oracle.apply_sample(&s), 1);
    assert_eq!(replica.v4(), &oracle);
    let refused = snap(0, 50, rows(&[1]));
    let before = replica.clone();
    assert_eq!(
        replica.apply_snapshot(&refused),
        Err(ReplicaError::SnapshotCursor { min: 1, got: 0 })
    );
    assert_eq!(replica, before);
    let good = snap(1, 50, rows(&[1]));
    assert_eq!(replica.apply_snapshot(&good), Ok(()));
    assert_eq!(oracle.apply_snapshot(&good), Ok(()));
    assert_eq!(replica.v4(), &oracle);
    assert!(replica.v4().positions().is_empty());
}
