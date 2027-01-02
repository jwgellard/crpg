//! T204r2: host v5 sessions (tests V1 to V7, V9, V10). A v5 session is a v4
//! session whose lane-0 frames are v5's: it sends an operation, the server
//! decides, and one `OperationResult` goes back. Nothing tells the player of a
//! hidden creature.

use super::*;

use std::collections::BTreeMap;

use super::g21_operation_entry::rest;
use crate::host::operation::OperationAuthority;
use crpg_net::codec_v5;
use crpg_net::protocol::LANE_COMBAT as LANE;
use crpg_net::protocol_v3::{DeltaOp as OpV3, ReceiptStatus as StatusV3, RejectionCode as RejV3};
use crpg_net::protocol_v4::DeltaOp as OpV4;
use crpg_net::protocol_v5::{
    Call, DeltaFrame as FrameV5, DeltaOp as OpV5, IntentBody as BodyV5, IntentFrame as IntentV5,
    OperationResult, OperationStatus, WireValue,
};
use crpg_sim::{
    HandlerBinding, HandlerRefusal, Operation, OperationContext, OperationHandler,
    OperationRegistry, StoreSet, TargetRule, World,
};
use serde_json::{json, Value};

pub(super) fn u(n: u128) -> Ulid {
    Ulid::from_u128(n)
}

/// One creature record with `pools` as `(id, max, current, refresh rest)`.
fn creature(placement: u128, pools: &[(u128, u32, u32, u128)]) -> Value {
    let pools: Vec<Value> = pools
        .iter()
        .map(|(id, max, current, rest)| {
            json!({
                "id": u(*id).to_string(),
                "max": max,
                "current": current,
                "refresh": {"type": "on_rest", "value": u(*rest).to_string()}
            })
        })
        .collect();
    json!({
        "placement": u(placement).to_string(),
        "ruleset": u(602).to_string(),
        "attributes": [["beta", 5]],
        "fixed": [["reach", 65_536]],
        "health": 4,
        "max_health": 6,
        "pools": pools,
        "tags": ["x"]
    })
}

/// R's world (`g21`'s) with two more records: entity 3 (`u(105)` 0/4 refresh
/// `u(710)`, `u(106)` 1/3 refresh `u(711)`), entity 4 (`u(107)` 2/5 refresh
/// `u(712)`) and entity 5 (`u(108)` 0/2 refresh `u(713)`). `held` keeps the
/// fixture's encounter, else it is ended as R's is.
fn world_of(held: bool) -> HistoryWorld {
    let mut value = host_fixture_value(false);
    let slots = value["world"]["entities"]["slots"]
        .as_array_mut()
        .expect("slots");
    for _ in 0..3 {
        slots.push(json!({"generation": 1, "value": {}}));
    }
    value["world"]["creatures"] = json!([
        [
            {"index": 3, "generation": 1},
            creature(700, &[(105, 4, 0, 710), (106, 3, 1, 711)])
        ],
        [
            {"index": 4, "generation": 1},
            creature(701, &[(107, 5, 2, 712)])
        ],
        [
            {"index": 5, "generation": 1},
            creature(702, &[(108, 2, 0, 713)])
        ]
    ]);
    let mut history: HistoryWorld = serde_json::from_value(value).expect("the world loads");
    if !held {
        history.end_encounter().expect("ends the encounter");
    }
    history
        .acknowledge(history.last_sequence())
        .expect("acknowledges its own range");
    history
}

fn host_of(held: bool) -> Host {
    Host::from_history(
        world_of(held),
        HostConfig {
            protocol: ProtocolSelection::V2,
            incarnation: 1,
        },
        0,
    )
    .expect("wraps the world")
}

fn disclosure(present: &[u32]) -> DisclosureGrants {
    let mut grants = full_grants();
    let template = grants.entities[0].clone();
    grants.entities = present
        .iter()
        .map(|index| EntityDisclosure {
            entity: eid(*index),
            ..template.clone()
        })
        .collect();
    grants
}

fn fact_grants() -> FactGrants {
    let mut facts = v3_facts();
    let template = facts.entities[0];
    facts.entities = (0..=5)
        .map(|index| EntityFactGrant {
            entity: eid(index),
            ..template
        })
        .collect();
    facts
}

const RIGHTS: PauseRights = PauseRights {
    pause: true,
    unpause: true,
};

/// Clears the throttle a staging sets, as `g11`'s `bind_v4_with` does, after
/// acknowledging what was delivered.
fn settle(host: &mut Host, peer: PeerHandle) {
    ack_all(host, peer);
    let session = host.sessions.get_mut(&peer).expect("bound");
    session.in_flight = None;
    if let Some(v3) = session.v3.as_mut() {
        v3.throttle = None;
    }
}

/// A v5 session controlling entity 3, granted entities 0 to 5.
fn bind_v5(host: &mut Host) -> PeerHandle {
    let peer = host
        .bind_v5_peer(
            ControlGrant {
                actors: vec![eid(3)],
            },
            disclosure(&[0, 1, 2, 3, 4, 5]),
            fact_grants(),
            RIGHTS,
            0,
        )
        .expect("binds");
    settle(host, peer);
    peer
}

fn id_of(host: &Host, peer: PeerHandle, entity: u32) -> NetId {
    host.replica_id(peer, eid(entity))
        .expect("bound")
        .expect("a mapped entity")
}

/// `rest.take` with `rest = ObjectRef(n)`.
fn rest_call(n: u128) -> Call {
    Call {
        id: "rest.take".to_owned(),
        target: None,
        args: BTreeMap::from([("rest".to_owned(), WireValue::ObjectRef(u(n)))]),
    }
}

fn call(id: &str) -> Call {
    Call {
        id: id.to_owned(),
        target: None,
        args: BTreeMap::new(),
    }
}

fn intent(host: &Host, peer: PeerHandle, seq: u64, actor: NetId, body: BodyV5) -> Vec<u8> {
    codec_v5::encode_intent(&IntentV5 {
        epoch: host.epoch(peer).expect("bound"),
        lane: LANE,
        seq,
        observed_tick: host.server_tick(),
        actor,
        body,
    })
    .expect("encodes")
}

fn operation_bytes(
    host: &Host,
    peer: PeerHandle,
    seq: u64,
    actor: NetId,
    call: Call,
    preview: bool,
) -> Vec<u8> {
    intent(host, peer, seq, actor, BodyV5::Operation { call, preview })
}

/// Stages and pumps `bytes` one second after the last call (so the failure
/// budget refills); returns the one admission result.
fn pump_one(host: &mut Host, peer: PeerHandle, bytes: &[u8]) -> AdmissionResult {
    let now = host.last_now_ms + 1_000;
    assert_eq!(host.ingest(peer, bytes, now), Ok(IngestDisposition::Staged));
    let summary = host.pump(now).expect("pumps");
    assert_eq!(summary.results.len(), 1, "{summary:?}");
    summary.results[0].clone()
}

/// Takes, decodes and acknowledges everything `peer` has to receive.
fn take_frames(host: &mut Host, peer: PeerHandle) -> Vec<FrameV5> {
    let entries = host.take_delivery_entries(peer).expect("bound");
    let frames = entries
        .iter()
        .map(|entry| codec_v5::decode_delta(&entry.bytes).expect("a v5 delta"))
        .collect();
    if let Some(last) = entries.last() {
        host.acknowledge_delivery(peer, last.ordinal).expect("acks");
    }
    frames
}

/// Sends one apply-mode call and returns what the peer then receives.
fn send(
    host: &mut Host,
    peer: PeerHandle,
    seq: u64,
    actor: NetId,
    call: Call,
) -> (AdmissionResult, Vec<FrameV5>) {
    let bytes = operation_bytes(host, peer, seq, actor, call, false);
    let result = pump_one(host, peer, &bytes);
    (result, take_frames(host, peer))
}

fn results_of(frames: &[FrameV5]) -> Vec<OperationResult> {
    frames
        .iter()
        .flat_map(|frame| frame.ops.iter())
        .filter_map(|op| match op {
            OpV5::OperationResult(result) => Some(result.clone()),
            OpV5::V4(_) => None,
        })
        .collect()
}

fn receipts_of(frames: &[FrameV5]) -> Vec<OpV3> {
    frames
        .iter()
        .flat_map(|frame| frame.ops.iter())
        .filter_map(|op| match op {
            OpV5::V4(OpV4::V3(receipt @ OpV3::Receipt { .. })) => Some(receipt.clone()),
            _ => None,
        })
        .collect()
}

/// The one result of `frames`, which has no other answer.
fn the_result(frames: &[FrameV5]) -> OperationResult {
    let results = results_of(frames);
    assert!(receipts_of(frames).is_empty(), "{frames:?}");
    assert_eq!(results.len(), 1, "{frames:?}");
    results[0].clone()
}

/// The contract's status bytes: 0, or 1 code reason-flag [len reason].
fn status_bytes(status: &OperationStatus) -> Vec<u8> {
    match status {
        OperationStatus::Applied => vec![0],
        OperationStatus::Refused { code, reason } => {
            let mut bytes = vec![1, code.as_u8()];
            match reason {
                None => bytes.push(0),
                Some(reason) => {
                    bytes.push(1);
                    bytes.push(reason.as_str().len() as u8);
                    bytes.extend_from_slice(reason.as_str().as_bytes());
                }
            }
            bytes
        }
    }
}

/// `frames` with every `event_seq` and the results' `seq` zeroed: the bytes
/// two answers to different requests may differ in.
fn sans_seq(frames: &[FrameV5]) -> Vec<FrameV5> {
    frames
        .iter()
        .cloned()
        .map(|mut frame| {
            frame.event_seq = 0;
            for op in &mut frame.ops {
                match op {
                    OpV5::OperationResult(result) => result.seq = 0,
                    OpV5::V4(OpV4::V3(OpV3::Receipt { seq, .. })) => *seq = 0,
                    OpV5::V4(_) => {}
                }
            }
            frame
        })
        .collect()
}

fn pools_of(host: &Host, entity: u32) -> Vec<(Ulid, u32, u32)> {
    host.held()
        .world()
        .creatures()
        .get(eid(entity))
        .expect("a record")
        .pools()
        .iter()
        .map(|pool| (pool.id().0, pool.current(), pool.max()))
        .collect()
}

/// Hides entity `entity` from `peer` by narrowing its grants.
fn hide(host: &mut Host, peer: PeerHandle, entity: u32) {
    let keep: Vec<u32> = (0..=5).filter(|index| *index != entity).collect();
    host.set_grants(peer, disclosure(&keep)).expect("narrows");
    settle(host, peer);
}

// -- a test registry with handlers that refuse in every way ------------------

fn precondition_rule(_: &World, _: &Operation) -> Result<(), HandlerRefusal> {
    Err(HandlerRefusal::Rule("my.rule"))
}
fn precondition_budget(_: &World, _: &Operation) -> Result<(), HandlerRefusal> {
    Err(HandlerRefusal::Budget)
}
fn accept(_: &World, _: &Operation) -> Result<(), HandlerRefusal> {
    Ok(())
}
fn run_bad_reason(_: &mut OperationContext<'_>, _: &Operation) -> Result<(), HandlerRefusal> {
    Err(HandlerRefusal::Rule("My.Reason"))
}
fn run_budget(_: &mut OperationContext<'_>, _: &Operation) -> Result<(), HandlerRefusal> {
    Err(HandlerRefusal::Budget)
}
fn run_ok(_: &mut OperationContext<'_>, _: &Operation) -> Result<(), HandlerRefusal> {
    Ok(())
}

fn with_test_handlers(host: &mut Host) {
    let binding =
        |id: &str,
         precondition: fn(&World, &Operation) -> Result<(), HandlerRefusal>,
         run: fn(&mut OperationContext<'_>, &Operation) -> Result<(), HandlerRefusal>| {
            HandlerBinding {
                id: id.to_owned(),
                handler: OperationHandler {
                    target: TargetRule::Forbidden,
                    changes: StoreSet::EMPTY,
                    precondition,
                    run,
                },
            }
        };
    let ids = [
        "t204.rule",
        "t204.pre_budget",
        "t204.bad_reason",
        "t204.run_budget",
    ];
    let signatures = ids
        .iter()
        .map(|id| serde_json::from_value(json!({"action_id": id, "parameters": []})))
        .collect::<Result<Vec<_>, _>>()
        .expect("signatures");
    host.registry = OperationRegistry::new(
        u(0),
        signatures,
        vec![
            binding("t204.rule", precondition_rule, run_ok),
            binding("t204.pre_budget", precondition_budget, run_ok),
            binding("t204.bad_reason", accept, run_bad_reason),
            binding("t204.run_budget", accept, run_budget),
        ],
    )
    .expect("the test registry is valid");
}

// -- tests --------------------------------------------------------------------

/// V1: `rest(own, u(710))` is applied and only the matching pool refills.
#[test]
fn rest_applies() {
    let mut host = host_of(false);
    let peer = bind_v5(&mut host);
    let me = id_of(&host, peer, 3);
    let (result, frames) = send(&mut host, peer, 1, me, rest_call(710));
    assert_eq!(result.status, ReceiptStatus::Applied);
    let answer = the_result(&frames);
    assert_eq!((answer.seq, answer.epoch), (1, host.epoch(peer).unwrap()));
    assert_eq!(status_bytes(&answer.status), vec![0]);
    assert_eq!(
        pools_of(&host, 3),
        vec![(u(105), 4, 4), (u(106), 1, 3)],
        "only `u(710)` matches"
    );
    let facts: Vec<_> = frames
        .iter()
        .flat_map(|frame| frame.ops.iter())
        .filter_map(|op| match op {
            OpV5::V4(OpV4::V3(OpV3::EntityFacts { entity, facts })) if *entity == me => {
                facts.pools.clone()
            }
            _ => None,
        })
        .collect();
    assert_eq!(facts.len(), 1, "{frames:?}");
    let shown: Vec<_> = facts[0]
        .iter()
        .map(|pool| (pool.pool, pool.current, pool.max))
        .collect();
    assert_eq!(shown, vec![(u(105), 4, 4), (u(106), 1, 3)]);
}

/// V2: every refusal maps by T203 Reading 10, status bytes.
#[test]
fn refusal_mapping() {
    // An encounter is held.
    let mut held = host_of(true);
    let peer = bind_v5(&mut held);
    let me = id_of(&held, peer, 3);
    let (_, frames) = send(&mut held, peer, 1, me, rest_call(710));
    let mut expected = vec![1, 7, 1, 17];
    expected.extend_from_slice(b"rest.in_encounter");
    assert_eq!(status_bytes(&the_result(&frames).status), expected);

    let mut host = host_of(false);
    with_test_handlers(&mut host);
    let peer = bind_v5(&mut host);
    let me = id_of(&host, peer, 3);
    let other = id_of(&host, peer, 1);
    let mut seq = 0;
    let mut status = |host: &mut Host, call: Call| {
        seq += 1;
        let (_, frames) = send(host, peer, seq, me, call);
        status_bytes(&the_result(&frames).status)
    };
    assert_eq!(status(&mut host, call("rest.take")), vec![1, 3, 0]);
    assert_eq!(status(&mut host, call("No.Such")), vec![1, 1, 0]);
    assert_eq!(status(&mut host, call("no.such")), vec![1, 2, 0]);
    let mut with_target = rest_call(710);
    with_target.target = Some(other);
    assert_eq!(status(&mut host, with_target), vec![1, 5, 0]);
    assert_eq!(status(&mut host, call("t204.bad_reason")), vec![1, 8, 0]);
    assert_eq!(status(&mut host, call("t204.pre_budget")), vec![1, 7, 0]);
    assert_eq!(status(&mut host, call("t204.run_budget")), vec![1, 9, 0]);
    // A precondition's rule id that is a valid reason travels with the code.
    let mut expected = vec![1, 7, 1, 7];
    expected.extend_from_slice(b"my.rule");
    assert_eq!(status(&mut host, call("t204.rule")), expected);
}

/// V3: a hidden and a never-issued target are one refusal.
#[test]
fn hidden_target_refusal() {
    let mut host = host_of(false);
    let peer = bind_v5(&mut host);
    let me = id_of(&host, peer, 3);
    let last_known = id_of(&host, peer, 5);
    hide(&mut host, peer, 5);
    assert_eq!(host.replica_id(peer, eid(5)), Ok(None));
    let mut answers = Vec::new();
    for (seq, target) in [(1, last_known), (2, NetId::new(900).unwrap())] {
        let mut aimed = rest_call(710);
        aimed.target = Some(target);
        let (_, frames) = send(&mut host, peer, seq, me, aimed);
        assert_eq!(status_bytes(&the_result(&frames).status), vec![1, 5, 0]);
        answers.push(sans_seq(&frames));
    }
    assert_eq!(answers[0], answers[1]);
}

/// V4: an uncontrolled, a hidden and a never-issued actor are one refusal,
/// and the uncontrolled creature's pools move no byte.
#[test]
fn actor_no_disclosure() {
    let mut host = host_of(false);
    let peer = bind_v5(&mut host);
    let uncontrolled = id_of(&host, peer, 4);
    let last_known = id_of(&host, peer, 5);
    hide(&mut host, peer, 5);
    let mut answers = Vec::new();
    let mut seq = 0;
    let mut ask = |host: &mut Host, actor: NetId| {
        seq += 1;
        let (_, frames) = send(host, peer, seq, actor, rest_call(712));
        assert_eq!(status_bytes(&the_result(&frames).status), vec![1, 6, 0]);
        sans_seq(&frames)
    };
    answers.push(ask(&mut host, uncontrolled));
    // The uncontrolled creature's own pools change (the server rests it).
    let before = host.held().last_sequence();
    host.enter_operation(OperationAuthority::Server, &rest(eid(4), 712))
        .expect("the server rests it");
    host.complete_host_op(HostOp::Action, before)
        .expect("the tail completes");
    assert_eq!(pools_of(&host, 4), vec![(u(107), 5, 5)]);
    ack_all(&mut host, peer);
    answers.push(ask(&mut host, uncontrolled));
    answers.push(ask(&mut host, last_known));
    answers.push(ask(&mut host, NetId::new(900).unwrap()));
    assert!(
        answers.windows(2).all(|pair| pair[0] == pair[1]),
        "{answers:?}"
    );
}

/// V5: a preview is one rejected `UnknownMessage` receipt whatever it names,
/// and commits nothing.
#[test]
fn preview_unsupported() {
    let mut host = host_of(false);
    let peer = bind_v5(&mut host);
    let me = id_of(&host, peer, 3);
    let uncontrolled = id_of(&host, peer, 4);
    let last_known = id_of(&host, peer, 5);
    hide(&mut host, peer, 5);
    let seen = |host: &Host| {
        (
            host.authority_hash(),
            host.held().last_sequence(),
            host.last_capture(),
            host.executions(),
        )
    };
    let before = seen(&host);
    let mut aimed = rest_call(710);
    aimed.target = Some(last_known);
    let cases = [
        (me, rest_call(710)),
        (uncontrolled, rest_call(710)),
        (last_known, rest_call(710)),
        (NetId::new(900).unwrap(), aimed.clone()),
        (me, aimed),
    ];
    let mut answers = Vec::new();
    for (index, (actor, call)) in cases.into_iter().enumerate() {
        let bytes = operation_bytes(&host, peer, index as u64 + 1, actor, call, true);
        let result = pump_one(&mut host, peer, &bytes);
        assert_eq!(
            result.status,
            ReceiptStatus::Rejected(RejectionCode::UnknownMessage)
        );
        let frames = take_frames(&mut host, peer);
        assert!(results_of(&frames).is_empty(), "{frames:?}");
        let receipts = receipts_of(&frames);
        assert_eq!(receipts.len(), 1, "{frames:?}");
        assert!(matches!(
            receipts[0],
            OpV3::Receipt {
                status: StatusV3::Rejected(RejV3::UnknownMessage),
                ..
            }
        ));
        answers.push(sans_seq(&frames));
    }
    assert!(answers.windows(2).all(|pair| pair[0] == pair[1]));
    assert_eq!(seen(&host), before);
}

/// V6: sixteen mixed frames are sixteen answers, each naming its own `seq`.
#[test]
fn one_answer() {
    let mut host = host_of(false);
    with_test_handlers(&mut host);
    let peer = bind_v5(&mut host);
    let me = id_of(&host, peer, 3);
    let uncontrolled = id_of(&host, peer, 4);
    let last_known = id_of(&host, peer, 5);
    hide(&mut host, peer, 5);
    let mut aimed = rest_call(710);
    aimed.target = Some(last_known);
    let script: Vec<(NetId, Call, bool)> = vec![
        (me, rest_call(710), false),
        (me, call("rest.take"), false),
        (uncontrolled, rest_call(710), false),
        (me, aimed.clone(), false),
        (me, rest_call(711), true),
        (me, call("No.Such"), false),
        (last_known, rest_call(710), false),
        (me, call("t204.bad_reason"), false),
        (me, rest_call(711), false),
        (me, call("no.such"), true),
        (NetId::new(900).unwrap(), rest_call(710), false),
        (me, call("t204.pre_budget"), false),
        (me, call("t204.run_budget"), false),
        (me, aimed, true),
        (me, rest_call(710), false),
        (me, call("t204.rule"), false),
    ];
    assert_eq!(script.len(), 16);
    for (index, (actor, call, preview)) in script.into_iter().enumerate() {
        let seq = index as u64 + 1;
        let bytes = operation_bytes(&host, peer, seq, actor, call, preview);
        pump_one(&mut host, peer, &bytes);
        let frames = take_frames(&mut host, peer);
        let (results, receipts) = (results_of(&frames), receipts_of(&frames));
        assert_eq!(results.len() + receipts.len(), 1, "seq {seq}: {frames:?}");
        match (results.first(), receipts.first()) {
            (Some(result), None) => assert_eq!((result.seq, preview), (seq, false)),
            (None, Some(OpV3::Receipt { seq: named, .. })) => {
                assert_eq!((*named, preview), (seq, true));
            }
            other => panic!("{other:?}"),
        }
    }
}

/// V7: an equal resend runs nothing and re-sends the same answer once; a
/// different frame at the same `seq` is a `SeqConflict`.
#[test]
fn resend() {
    let mut host = host_of(false);
    let peer = bind_v5(&mut host);
    let me = id_of(&host, peer, 3);
    let bytes = operation_bytes(&host, peer, 1, me, rest_call(710), false);
    let refused = operation_bytes(&host, peer, 2, me, call("rest.take"), false);
    let first = pump_one(&mut host, peer, &bytes);
    assert!(!first.cached);
    let refused_first = pump_one(&mut host, peer, &refused);
    assert!(!refused_first.cached);
    let executions = host.executions();
    let hash = host.authority_hash();

    // Before delivery: the answer frames are still undelivered, so nothing
    // new is sent.
    assert!(pump_one(&mut host, peer, &bytes).cached);
    assert!(pump_one(&mut host, peer, &refused).cached);
    let delivered = take_frames(&mut host, peer);
    let sent = results_of(&delivered);
    assert_eq!(sent.iter().map(|r| r.seq).collect::<Vec<_>>(), vec![1, 2]);
    assert_eq!(
        (host.executions(), host.authority_hash()),
        (executions, hash)
    );

    // After delivery was acknowledged: one new frame per resend, equal bytes.
    for (resend, original) in [(&bytes, &sent[0]), (&refused, &sent[1])] {
        assert!(pump_one(&mut host, peer, resend).cached);
        let frames = take_frames(&mut host, peer);
        assert_eq!(frames.len(), 1, "{frames:?}");
        assert_eq!(the_result(&frames), *original);
    }
    assert_eq!(pools_of(&host, 3), vec![(u(105), 4, 4), (u(106), 1, 3)]);
    assert_eq!(
        (host.executions(), host.authority_hash()),
        (executions, hash)
    );

    // Different bytes at a used `seq`.
    let other = operation_bytes(&host, peer, 1, me, rest_call(711), false);
    assert_eq!(
        pump_one(&mut host, peer, &other).status,
        ReceiptStatus::Rejected(RejectionCode::SeqConflict)
    );
}

/// V9: `session_wire` is 4 for a v4 session and 5 for a v5 one, and a v5
/// session's frames are `0x82` transfers and v5 deltas.
#[test]
fn v4_unchanged() {
    let mut host = host_of(false);
    let four = host
        .bind_v4_peer(
            ControlGrant {
                actors: vec![eid(3)],
            },
            disclosure(&[0, 1, 2, 3, 4, 5]),
            fact_grants(),
            RIGHTS,
            0,
        )
        .expect("binds");
    let five = host
        .bind_v5_peer(
            ControlGrant {
                actors: vec![eid(3)],
            },
            disclosure(&[0, 1, 2, 3, 4, 5]),
            fact_grants(),
            RIGHTS,
            0,
        )
        .expect("binds");
    assert_eq!(host.session_wire(four), Ok(4));
    assert_eq!(host.session_wire(five), Ok(5));
    let first_bytes = |host: &Host, peer| -> Vec<u8> {
        logged(host, peer).iter().map(|(_, byte)| *byte).collect()
    };
    let (v4_bytes, v5_bytes) = (first_bytes(&host, four), first_bytes(&host, five));
    assert_eq!(v4_bytes.len(), v5_bytes.len());
    for (a, b) in v4_bytes.iter().zip(&v5_bytes) {
        assert_eq!(
            (*a, *b),
            match *a {
                4 => (4, 5),
                other => (other, other),
            }
        );
    }
    assert!(v5_bytes.contains(&0x82) && v5_bytes.contains(&5));
}
