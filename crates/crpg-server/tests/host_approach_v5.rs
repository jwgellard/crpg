//! T204r2 acceptance (`tasks/T204r.md`, tests V11 to V13): a strike sent as
//! `combat.use_ability` on a v5 session walks into reach exactly as the same
//! strike sent as a v4 `DeclareAction`, and a hidden target is a missing one.
//!
//! Each case runs two identical hosts, one with a v4 session and one with a v5
//! session, through the same script; every step compares the two. The
//! fixtures are copied from `host_approach_tb.rs` and `host_approach_rt.rs`
//! (`at`, `atf`, `ats`, `ar`, `arf`), which are not edited: the three
//! combatants A at (1,1), B at (3,1), C at (1,5), every ability at range
//! 98,304, so B and C are out of reach.

mod support;
use support::full_grants_for as full_grants;
use support::{a, b, c, history_of, mv3_value, mv3rt_value};

use std::collections::BTreeMap;

use crpg_core::{EntityId, Fx16_16, Ulid};
use crpg_nav::{bake_box, NavMesh, NavRect};
use crpg_net::codec_v4;
use crpg_net::codec_v5;
use crpg_net::facts_v3::EncounterGrants;
use crpg_net::protocol::{NetId, ReceiptStatus, RejectionCode, LANE_COMBAT};
use crpg_net::protocol_transfer::{TransferId, TransferUp};
use crpg_net::protocol_v3::{DeltaOp as OpV3, PauseRights, ReceiptStatus as ReceiptV3};
use crpg_net::protocol_v4::{IntentBody as IntentBodyV4, IntentFrame as IntentFrameV4};
use crpg_net::protocol_v5::{
    Call, DeltaOp as OpV5, IntentBody as IntentBodyV5, IntentFrame as IntentFrameV5,
    OperationResult, OperationStatus, RefusalCode, WireValue,
};
use crpg_net::transfer_v3;
use crpg_server::capture::CaptureEntry;
use crpg_server::host::{
    AdmissionResult, ControlGrant, DeliveryKind, EntityFactGrant, FactGrants, Host, HostConfig,
    IngestDisposition, PeerHandle, ProtocolSelection, TransferDisposition, DEFAULT_HOST_GRANTS,
};
use crpg_sim::HistoryEvent;
use serde_json::{json, Value};

// ---------------------------------------------------------------------------
// Identities, geometry and fixtures.
// ---------------------------------------------------------------------------

fn f1() -> Ulid {
    Ulid::from_u128(131)
}
fn f2() -> Ulid {
    Ulid::from_u128(132)
}
/// The fixture's always-failing 0-damage ability.
fn jx() -> Ulid {
    Ulid::from_u128(605)
}
fn n(raw: u64) -> NetId {
    NetId::new(raw).expect("nonzero")
}
/// A whole-metre floor point `[x, 0, z]`.
fn m(x: i32, z: i32) -> [Fx16_16; 3] {
    [Fx16_16::from_int(x), Fx16_16::ZERO, Fx16_16::from_int(z)]
}

fn m10() -> NavMesh {
    let rect = NavRect {
        min_x: Fx16_16::ZERO,
        min_z: Fx16_16::ZERO,
        max_x: Fx16_16::from_int(10),
        max_z: Fx16_16::from_int(10),
    };
    bake_box(Fx16_16::ZERO, rect, &[]).expect("bakes")
}

/// `value` with every ability at range 98,304 and both pools at `pool_max`.
fn range_and_pool(mut value: Value, pool_max: u32) -> Value {
    for ability in value["world"]["combat"]["definition"]["abilities"]
        .as_array_mut()
        .expect("abilities")
    {
        ability["range"] = json!(98304);
    }
    value["world"]["combat"]["definition"]["pool_max"] = json!(pool_max);
    value["world"]["combat"]["definition"]["pools"][0]["max"] = json!(pool_max);
    for combatant in value["world"]["combatants"]
        .as_array_mut()
        .expect("combatants")
    {
        combatant[1]["action_pool"]["max"] = json!(pool_max);
        combatant[1]["action_pool"]["current"] = json!(pool_max);
    }
    value
}

fn factions(mut value: Value) -> Value {
    value["world"]["combatants"][0][1]["faction"] = json!(f1().to_string());
    value["world"]["combatants"][1][1]["faction"] = json!(f1().to_string());
    value["world"]["combatants"][2][1]["faction"] = json!(f2().to_string());
    value
}

/// `ATF`: turn-based, A and B on `F1`, C on `F2`, pools at 2.
fn atf() -> Value {
    factions(range_and_pool(mv3_value(), 2))
}

/// `ATS`: `AT` with A's mover step at 1 m, so a walk ends short.
fn ats() -> Value {
    let mut value = range_and_pool(mv3_value(), 2);
    value["world"]["movers"][0][1]["step"] = json!(65536);
    value
}

/// `AR`: real time with every ability at range 98,304 and pools at 2.
fn ar() -> Value {
    range_and_pool(mv3rt_value(), 2)
}

/// `ARF`: `AR` with A and B on `F1` and C on `F2`.
fn arf() -> Value {
    factions(ar())
}

fn facts() -> FactGrants {
    let flags = |entity: EntityId| EntityFactGrant {
        entity,
        pools: true,
        effects: true,
        stats: true,
        tags: true,
    };
    FactGrants {
        entities: vec![flags(a()), flags(b()), flags(c())],
        encounter: EncounterGrants {
            mode: true,
            pending_mode: true,
            clock: true,
            timeline: true,
        },
        host: DEFAULT_HOST_GRANTS,
    }
}

const RIGHTS: PauseRights = PauseRights {
    pause: true,
    unpause: true,
};

// ---------------------------------------------------------------------------
// One side: a host, its v4 or v5 session and the client's counters.
// ---------------------------------------------------------------------------

/// One frame a side received: its bytes and its ops as text, the answer op
/// (a v4 `Applied` receipt or a v5 `OperationResult`) spelled `ANSWER`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Seen {
    bytes: Vec<u8>,
    tick: u64,
    event_seq: u64,
    ops: Vec<String>,
    answer: Option<OperationResult>,
}

struct Side {
    host: Host,
    peer: PeerHandle,
    v5: bool,
    seq: u64,
    now: u64,
    seen: Vec<Seen>,
    /// The bytes of the last strike sent, for an exact resend.
    last_sent: Vec<u8>,
}

impl Side {
    fn new(value: &Value, v5: bool, present: &[EntityId]) -> Self {
        let mut host = Host::from_history(
            history_of(value),
            HostConfig {
                protocol: ProtocolSelection::V2,
                incarnation: 1,
            },
            0,
        )
        .expect("wraps");
        let cleared = host.bind_nav_mesh(m10()).expect("binds");
        assert_eq!(cleared.cleared, Vec::new());
        let control = ControlGrant { actors: vec![a()] };
        let peer = if v5 {
            host.bind_v5_peer(control, full_grants(present), facts(), RIGHTS, 0)
        } else {
            host.bind_v4_peer(control, full_grants(present), facts(), RIGHTS, 0)
        }
        .expect("binds");
        let mut side = Self {
            host,
            peer,
            v5,
            seq: 0,
            now: 0,
            seen: Vec::new(),
            last_sent: Vec::new(),
        };
        side.publish();
        side
    }

    /// Takes the bind's delivery and tells the host the snapshot was
    /// published, so later pages are not throttled.
    fn publish(&mut self) {
        self.take();
        let transfer = self
            .host
            .transfer_state(self.peer)
            .expect("bound")
            .expect("a snapshot session")
            .in_flight
            .expect("a staged transfer");
        let bytes = transfer_v3::encode_up(&TransferUp::Published {
            epoch: self.host.epoch(self.peer).expect("bound"),
            transfer: TransferId::new(transfer).expect("nonzero"),
        })
        .expect("encodes");
        assert_eq!(
            self.host.ingest_transfer(self.peer, &bytes, self.now),
            Ok(TransferDisposition::Published)
        );
        self.seen.clear();
    }

    /// Takes and acknowledges the delivery, recording what it carried.
    fn take(&mut self) -> Vec<Seen> {
        let entries = self.host.take_delivery_entries(self.peer).expect("bound");
        let mut frames = Vec::new();
        for entry in entries
            .iter()
            .filter(|entry| entry.kind == DeliveryKind::Delta)
        {
            frames.push(if self.v5 {
                let frame = codec_v5::decode_delta(&entry.bytes).expect("a v5 delta");
                let mut answer = None;
                let ops = frame
                    .ops
                    .iter()
                    .map(|op| match op {
                        OpV5::OperationResult(result) => {
                            answer = Some(result.clone());
                            "ANSWER".to_owned()
                        }
                        OpV5::V4(op) => format!("{op:?}"),
                    })
                    .collect();
                Seen {
                    bytes: entry.bytes.clone(),
                    tick: frame.server_tick,
                    event_seq: frame.event_seq,
                    ops,
                    answer,
                }
            } else {
                let frame = codec_v4::decode_delta(&entry.bytes).expect("a v4 delta");
                let ops = frame
                    .ops
                    .iter()
                    .map(|op| match op {
                        crpg_net::protocol_v4::DeltaOp::V3(OpV3::Receipt {
                            status: ReceiptV3::Applied,
                            ..
                        }) => "ANSWER".to_owned(),
                        op => format!("{op:?}"),
                    })
                    .collect();
                Seen {
                    bytes: entry.bytes.clone(),
                    tick: frame.server_tick,
                    event_seq: frame.event_seq,
                    ops,
                    answer: None,
                }
            });
        }
        if let Some(last) = entries.last() {
            self.host
                .acknowledge_delivery(self.peer, last.ordinal)
                .expect("acks");
        }
        self.seen.extend(frames.clone());
        frames
    }

    fn send(&mut self, bytes: &[u8]) -> AdmissionResult {
        assert_eq!(
            self.host.ingest(self.peer, bytes, self.now),
            Ok(IngestDisposition::Staged)
        );
        let summary = self.host.pump(self.now).expect("pump");
        assert_eq!(summary.results.len(), 1, "{summary:?}");
        summary.results[0].clone()
    }

    /// The bytes of one strike at `seq`: a v4 `DeclareAction` or a v5
    /// `combat.use_ability` (`actor` and `target` are replica ids).
    fn strike_bytes(&self, seq: u64, actor: u64, ability: Ulid, target: u64) -> Vec<u8> {
        let epoch = self.host.epoch(self.peer).expect("bound");
        let observed_tick = self.host.server_tick();
        if self.v5 {
            codec_v5::encode_intent(&IntentFrameV5 {
                epoch,
                lane: LANE_COMBAT,
                seq,
                observed_tick,
                actor: n(actor),
                body: IntentBodyV5::Operation {
                    call: Call {
                        id: "combat.use_ability".to_owned(),
                        target: Some(n(target)),
                        args: BTreeMap::from([(
                            "ability".to_owned(),
                            WireValue::ObjectRef(ability),
                        )]),
                    },
                    preview: false,
                },
            })
        } else {
            codec_v4::encode_intent(&IntentFrameV4 {
                epoch,
                lane: LANE_COMBAT,
                seq,
                observed_tick,
                actor: n(actor),
                body: IntentBodyV4::DeclareAction {
                    ability,
                    target: n(target),
                },
            })
        }
        .expect("encodes")
    }

    /// Sends one strike at the next `seq`.
    fn strike(&mut self, ability: Ulid, target: u64) -> AdmissionResult {
        self.seq += 1;
        let bytes = self.strike_bytes(self.seq, 1, ability, target);
        self.last_sent = bytes.clone();
        let result = self.send(&bytes);
        self.take();
        result
    }

    fn advance(&mut self) {
        self.now += 50;
        self.host.advance(self.now).expect("advances");
        self.take();
    }

    fn entries(&self) -> Vec<CaptureEntry> {
        let mut all = Vec::new();
        let mut after = self.host.capture_acknowledged();
        loop {
            let page = self
                .host
                .read_capture_entries(after, 256)
                .expect("readable");
            if page.is_empty() {
                return all;
            }
            after = page.last().expect("non-empty").capture_seq();
            all.extend(page);
        }
    }

    /// The capture list with each session's epoch replaced by a fixed value.
    fn captures(&self) -> Vec<CaptureEntry> {
        self.entries()
            .into_iter()
            .map(|entry| match entry {
                CaptureEntry::Command(mut record) => {
                    record.epoch = [0; 16];
                    for view in &mut record.views {
                        view.epoch = [0; 16];
                    }
                    CaptureEntry::Command(record)
                }
                other => other,
            })
            .collect()
    }

    fn answers(&self) -> Vec<OperationResult> {
        self.seen
            .iter()
            .filter_map(|seen| seen.answer.clone())
            .collect()
    }

    /// Whether A's strike on C has been resolved in a capture.
    fn landed(&self) -> bool {
        self.entries().iter().any(|entry| {
            let events = match entry {
                CaptureEntry::Command(record) => &record.events,
                CaptureEntry::Host(record) => &record.events,
            };
            events.iter().any(|envelope| {
                matches!(&envelope.payload, HistoryEvent::ActionResolved { actor, target, .. }
                    if *actor == a() && *target == c())
            })
        })
    }
}

/// A v4 side and a v5 side over the same world.
struct Pair {
    v4: Side,
    v5: Side,
}

impl Pair {
    fn new(value: &Value) -> Self {
        let present = [a(), b(), c()];
        Self {
            v4: Side::new(value, false, &present),
            v5: Side::new(value, true, &present),
        }
    }

    /// V11's comparison after one step: captures, frames, digests and
    /// approach entries.
    fn compare(&self, step: &str) {
        assert_eq!(self.v4.captures(), self.v5.captures(), "{step}: captures");
        assert_eq!(
            self.v4.host.authority_hash(),
            self.v5.host.authority_hash(),
            "{step}: digest"
        );
        assert_eq!(
            self.v4.host.approach(a()),
            self.v5.host.approach(a()),
            "{step}: approach"
        );
        assert_eq!(self.v4.seen.len(), self.v5.seen.len(), "{step}: frames");
        for (four, five) in self.v4.seen.iter().zip(&self.v5.seen) {
            assert_eq!(
                (four.tick, four.event_seq, &four.ops),
                (five.tick, five.event_seq, &five.ops),
                "{step}: frame ops"
            );
            let has_answer = four.ops.iter().any(|op| op == "ANSWER");
            assert_eq!(has_answer, five.answer.is_some(), "{step}: the answer");
            if !has_answer {
                assert_eq!((four.bytes[0], five.bytes[0]), (4, 5), "{step}");
                assert_eq!(four.bytes[1..], five.bytes[1..], "{step}: bytes but byte 0");
            }
        }
    }

    /// Runs `strike` on both sides, then advances both until the strike lands
    /// or 50 advances, comparing after every step.
    fn play(&mut self, ability: Ulid, target: u64) -> (AdmissionResult, AdmissionResult) {
        let four = self.v4.strike(ability, target);
        let five = self.v5.strike(ability, target);
        assert_eq!(four.status, five.status);
        self.compare("the strike");
        for step in 1..=50 {
            if self.v5.landed() {
                break;
            }
            self.v4.advance();
            self.v5.advance();
            self.compare(&format!("advance {step}"));
        }
        (four, five)
    }
}

/// One of V11's cases.
struct Case {
    name: &'static str,
    value: Value,
    /// Whether A first holds a standing order on B.
    order_on_b: bool,
}

fn cases() -> Vec<Case> {
    let case = |name, value, order_on_b| Case {
        name,
        value,
        order_on_b,
    };
    vec![
        case("turn-based walk ends in reach", atf(), false),
        case("turn-based walk ends short", ats(), false),
        case("real-time approach, no standing order", arf(), false),
        case("real-time approach, a standing order", ar(), true),
    ]
}

/// One case's whole script; returns the pair after it.
fn run(case: &Case) -> Pair {
    let mut pair = Pair::new(&case.value);
    if case.order_on_b {
        // An in-reach order on B first, so the far strike stops a standing order.
        for side in [&mut pair.v4, &mut pair.v5] {
            side.host.place(a(), m(3, 2)).expect("places");
            let result = side.strike(jx(), 2);
            assert_eq!(result.status, ReceiptStatus::Applied);
            side.host.place(a(), m(1, 1)).expect("places");
        }
        pair.compare("the standing order");
    }
    pair.play(jx(), 3);
    pair
}

/// V11: the same out-of-range strike, as a v4 `DeclareAction` and as a v5
/// `combat.use_ability`, does the same thing step by step.
#[test]
fn approach_parity() {
    for case in cases() {
        let pair = run(&case);
        let walked = pair.v5.entries().iter().any(|entry| match entry {
            CaptureEntry::Command(record) => record
                .events
                .iter()
                .any(|e| matches!(e.payload, HistoryEvent::Moved { .. })),
            CaptureEntry::Host(_) => false,
        });
        match case.name {
            "turn-based walk ends in reach" => {
                assert!(walked && pair.v5.landed(), "{}", case.name);
            }
            "turn-based walk ends short" => assert!(walked && !pair.v5.landed(), "{}", case.name),
            _ => assert!(pair.v5.landed(), "{}", case.name),
        }
    }
}

/// V12: exactly one `OperationResult`, `[0]`, stamped with the processed tick
/// of the move or approach; a resend is one equal frame and moves nothing;
/// a strike off its turn is `Rejected` on v4 and `[1, 7, 0]` on v5.
#[test]
fn approach_answer() {
    for case in cases() {
        let mut pair = run(&case);
        // One answer per frame sent: the standing-order case sent two.
        let all = pair.v5.answers();
        assert_eq!(all.len() as u64, pair.v5.seq, "{}: {all:?}", case.name);
        let answers: Vec<OperationResult> = all
            .into_iter()
            .filter(|answer| answer.seq == pair.v5.seq)
            .collect();
        assert_eq!(answers.len(), 1, "{}: {answers:?}", case.name);
        let commands: Vec<u64> = pair
            .v5
            .entries()
            .iter()
            .filter_map(|entry| match entry {
                CaptureEntry::Command(record) if record.seq == pair.v5.seq => {
                    Some(record.processed_tick)
                }
                _ => None,
            })
            .collect();
        assert_eq!(commands.len(), 1, "{}", case.name);
        assert_eq!(answers[0].status, OperationStatus::Applied, "{}", case.name);
        assert_eq!(answers[0].tick, commands[0], "{}", case.name);
        assert_eq!(answers[0].seq, pair.v5.seq, "{}", case.name);

        // A resend after delivery: one frame, the same answer, nothing run.
        let entries = pair.v5.entries();
        let approach = pair.v5.host.approach(a());
        let hash = pair.v5.host.authority_hash();
        let again = pair.v5.last_sent.clone();
        let result = pair.v5.send(&again);
        assert!(result.cached, "{}", case.name);
        let frames = pair.v5.take();
        assert_eq!(frames.len(), 1, "{}: {frames:?}", case.name);
        assert_eq!(
            frames[0].answer.as_ref(),
            Some(&answers[0]),
            "{}",
            case.name
        );
        assert_eq!(pair.v5.entries(), entries, "{}", case.name);
        assert_eq!(pair.v5.host.approach(a()), approach, "{}", case.name);
        assert_eq!(pair.v5.host.authority_hash(), hash, "{}", case.name);
    }

    // A strike off its turn: A's strike ended A's turn, so B holds it.
    let mut pair = run(&cases()[0]);
    let before = (pair.v4.captures(), pair.v5.captures());
    let seq = pair.v5.seq + 1;
    pair.v4.seq = seq;
    pair.v5.seq = seq;
    let four = pair.v4.send(&pair.v4.strike_bytes(seq, 1, jx(), 3));
    let five = pair.v5.send(&pair.v5.strike_bytes(seq, 1, jx(), 3));
    assert_eq!(
        four.status,
        ReceiptStatus::Rejected(RejectionCode::IllegalAction)
    );
    assert_eq!(five.status, four.status);
    pair.v4.take();
    pair.v5.take();
    let refused = pair
        .v5
        .answers()
        .into_iter()
        .find(|answer| answer.seq == seq)
        .expect("one answer");
    assert_eq!(
        refused.status,
        OperationStatus::Refused {
            code: RefusalCode::Precondition,
            reason: None
        }
    );
    assert_eq!(before, (pair.v4.captures(), pair.v5.captures()));
    assert_eq!(pair.v4.host.authority_hash(), pair.v5.host.authority_hash());
}

/// V13: a hidden out-of-range target, and a never-issued id, are both
/// `[1, 5, 0]` with frames equal but `seq`; nothing moves, no approach entry
/// and no capture entry is made.
#[test]
fn approach_hidden_target() {
    for value in [atf(), arf()] {
        let mut side = Side::new(&value, true, &[a(), b(), c()]);
        let last_known = side
            .host
            .replica_id(side.peer, c())
            .expect("bound")
            .expect("mapped")
            .get();
        // Narrow the session's grants: C is now hidden.
        side.host
            .set_grants(side.peer, full_grants(&[a(), b()]))
            .expect("narrows");
        side.publish();
        assert_eq!(side.host.replica_id(side.peer, c()), Ok(None));
        let hash = side.host.authority_hash();
        let captures = side.entries();
        let mut answers = Vec::new();
        for target in [last_known, 900] {
            let result = side.strike(jx(), target);
            assert_eq!(
                result.status,
                ReceiptStatus::Rejected(RejectionCode::NotAuthorized)
            );
            let answer = side.answers().pop().expect("one answer");
            assert_eq!(
                answer.status,
                OperationStatus::Refused {
                    code: RefusalCode::Target,
                    reason: None
                }
            );
            assert_eq!(answer.seq, side.seq);
            let mut frames = side.seen.clone();
            for frame in &mut frames {
                frame.event_seq = 0;
                frame.bytes.clear();
                frame.answer = frame.answer.take().map(|mut a| {
                    a.seq = 0;
                    a
                });
            }
            answers.push(frames);
            side.seen.clear();
            assert_eq!(side.host.approach(a()), None);
            assert_eq!(side.host.authority_hash(), hash);
            assert_eq!(side.entries(), captures);
        }
        assert_eq!(answers[0], answers[1]);
    }
}
