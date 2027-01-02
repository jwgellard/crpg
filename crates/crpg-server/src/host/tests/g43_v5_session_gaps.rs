//! T204r2 review gaps: tests the review of T204r2 found missing (V-5a's
//! combat-id grants, Reading 5's order, V-7's capacity and tick, V-5's values
//! and V-6's mapping).

use super::*;

use std::collections::BTreeMap;

use super::g21_operation_entry::{r_host, u};
use crpg_net::codec_v5;
use crpg_net::protocol::LANE_COMBAT as LANE;
use crpg_net::protocol_v3::DeltaOp as OpV3;
use crpg_net::protocol_v4::DeltaOp as OpV4;
use crpg_net::protocol_v5::{
    Call, DeltaFrame as FrameV5, DeltaOp as OpV5, IntentBody as BodyV5, IntentFrame as IntentV5,
    OperationResult, OperationStatus, RefusalCode, WireValue,
};
use crpg_sim::{
    CombatError, HandlerBinding, HandlerRefusal, HistoryError, Operation, OperationContext,
    OperationHandler, OperationRefusal, OperationRegistry, Store, StoreSet, TargetRule, World,
};
use serde_json::json;

const RIGHTS: PauseRights = PauseRights {
    pause: true,
    unpause: true,
};

fn settle(host: &mut Host, peer: PeerHandle) {
    ack_all(host, peer);
    let session = host.sessions.get_mut(&peer).expect("bound");
    session.in_flight = None;
    if let Some(v3) = session.v3.as_mut() {
        v3.throttle = None;
    }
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

fn fact_grants(max: u32) -> FactGrants {
    let mut facts = v3_facts();
    let template = facts.entities[0];
    facts.entities = (0..=max)
        .map(|index| EntityFactGrant {
            entity: eid(index),
            ..template
        })
        .collect();
    facts
}

fn bind_v5_with(
    host: &mut Host,
    actors: Vec<EntityId>,
    grants: DisclosureGrants,
    facts: FactGrants,
) -> PeerHandle {
    let peer = host
        .bind_v5_peer(
            ControlGrant { actors },
            grants,
            facts,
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

fn v5_intent(
    host: &Host,
    peer: PeerHandle,
    seq: u64,
    actor: NetId,
    call: Call,
    preview: bool,
) -> Vec<u8> {
    codec_v5::encode_intent(&IntentV5 {
        epoch: host.epoch(peer).expect("bound"),
        lane: LANE,
        seq,
        observed_tick: host.server_tick(),
        actor,
        body: BodyV5::Operation { call, preview },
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
    v5_intent(host, peer, seq, actor, call, preview)
}

fn pump_one(host: &mut Host, peer: PeerHandle, bytes: &[u8]) -> AdmissionResult {
    let now = host.last_now_ms + 1_000;
    assert_eq!(host.ingest(peer, bytes, now), Ok(IngestDisposition::Staged));
    let summary = host.pump(now).expect("pumps");
    assert_eq!(summary.results.len(), 1, "{summary:?}");
    summary.results[0].clone()
}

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

fn the_result(frames: &[FrameV5]) -> OperationResult {
    let results = results_of(frames);
    assert!(receipts_of(frames).is_empty(), "{frames:?}");
    assert_eq!(results.len(), 1, "{frames:?}");
    results[0].clone()
}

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

fn combat_call(id: &str, target: Option<NetId>, ability: Option<Ulid>) -> Call {
    Call {
        id: id.to_owned(),
        target,
        args: ability
            .map(|ability| BTreeMap::from([("ability".to_owned(), WireValue::ObjectRef(ability))]))
            .unwrap_or_default(),
    }
}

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

// -- group 1: V-5a (d) combat ids and their grants ---------------------------

/// V-5a (d): `combat.use_ability` and `combat.end_turn` from an uncontrolled,
/// a hidden, an unminted or a controlled-but-not-`action_actor` actor all
/// answer `[1, 6, 0]`, frames equal but `seq`.
#[test]
fn combat_actor_refusals_are_uniform() {
    let mut host = v2_host(false);
    let peer = bind_v5_with(&mut host, vec![eid(0)], full_grants(), v3_facts());
    let controlled = id_of(&host, peer, 0);
    let uncontrolled = id_of(&host, peer, 1);
    let target = id_of(&host, peer, 2);
    let use_call = || combat_call("combat.use_ability", Some(target), Some(u(603)));
    let end_call = || combat_call("combat.end_turn", None, None);
    let mut seq = 0u64;
    let mut ask = |host: &mut Host, actor: NetId, call: Call| -> Vec<FrameV5> {
        seq += 1;
        let (_, frames) = send(host, peer, seq, actor, call);
        let answer = the_result(&frames);
        assert_eq!(status_bytes(&answer.status), vec![1, 6, 0], "seq {seq}");
        assert_eq!(answer.seq, seq);
        sans_seq(&frames)
    };
    let mut answers = Vec::new();
    // A visible, uncontrolled creature.
    answers.push(ask(&mut host, uncontrolled, use_call()));
    answers.push(ask(&mut host, uncontrolled, end_call()));
    // Controlled, present, but its grant lacks `action_actor`.
    let mut grants = full_grants();
    grants.entities[0].action_actor = false;
    host.set_grants(peer, grants).expect("narrows");
    settle(&mut host, peer);
    answers.push(ask(&mut host, controlled, use_call()));
    answers.push(ask(&mut host, controlled, end_call()));
    // A hidden creature, addressed by its last-known NetId.
    let mut grants = full_grants();
    grants.entities[1].present = false;
    host.set_grants(peer, grants).expect("narrows");
    settle(&mut host, peer);
    answers.push(ask(&mut host, uncontrolled, use_call()));
    answers.push(ask(&mut host, uncontrolled, end_call()));
    // A never-minted NetId.
    let unminted = NetId::new(900).unwrap();
    answers.push(ask(&mut host, unminted, use_call()));
    answers.push(ask(&mut host, unminted, end_call()));
    assert_eq!(answers.len(), 8);
    assert!(answers.windows(2).all(|pair| pair[0] == pair[1]));
}

/// V-5a (d): a combat target granted `action_target` but not `present` is a
/// missing target, `[1, 5, 0]`.
#[test]
fn combat_target_granted_but_hidden_refuses_as_target() {
    let mut host = v2_host(false);
    let peer = bind_v5_with(&mut host, vec![eid(0)], full_grants(), v3_facts());
    let actor = id_of(&host, peer, 0);
    let target = id_of(&host, peer, 2);
    let mut grants = full_grants();
    assert!(grants.entities[2].action_target);
    grants.entities[2].present = false;
    host.set_grants(peer, grants).expect("narrows");
    settle(&mut host, peer);
    let (_, frames) = send(
        &mut host,
        peer,
        1,
        actor,
        combat_call("combat.use_ability", Some(target), Some(u(603))),
    );
    assert_eq!(status_bytes(&the_result(&frames).status), vec![1, 5, 0]);
}

// -- group 2: Reading 5 order, target before actor ---------------------------

fn accept_pre(_: &World, _: &Operation) -> Result<(), HandlerRefusal> {
    Ok(())
}

fn accept_run(_: &mut OperationContext<'_>, _: &Operation) -> Result<(), HandlerRefusal> {
    Ok(())
}

fn targeted_registry() -> OperationRegistry {
    let signature = serde_json::from_value(json!({
        "action_id": "t204.allow_target",
        "parameters": []
    }))
    .expect("signature");
    OperationRegistry::new(
        u(0),
        vec![signature],
        vec![HandlerBinding {
            id: "t204.allow_target".to_owned(),
            handler: OperationHandler {
                target: TargetRule::Optional,
                changes: StoreSet::EMPTY,
                precondition: accept_pre,
                run: accept_run,
            },
        }],
    )
    .expect("the test registry is valid")
}

/// Reading 5: a hidden target with an uncontrolled actor is code 5, not 6,
/// for a combat id and for a test handler that allows a target.
#[test]
fn hidden_target_precedes_uncontrolled_actor() {
    let mut host = v2_host(false);
    host.registry = targeted_registry();
    let peer = bind_v5_with(&mut host, vec![eid(0)], full_grants(), v3_facts());
    let actor = id_of(&host, peer, 1);
    let target = id_of(&host, peer, 2);
    let allow_target = || Call {
        id: "t204.allow_target".to_owned(),
        target: Some(target),
        args: BTreeMap::new(),
    };
    // Control: the target is visible and the actor is merely uncontrolled.
    let (_, frames) = send(&mut host, peer, 1, actor, allow_target());
    assert_eq!(status_bytes(&the_result(&frames).status), vec![1, 6, 0]);
    // Hide the target: step (b) beats step (d) on both paths.
    let mut grants = full_grants();
    grants.entities[2].present = false;
    host.set_grants(peer, grants).expect("narrows");
    settle(&mut host, peer);
    let (_, frames) = send(&mut host, peer, 2, actor, allow_target());
    assert_eq!(status_bytes(&the_result(&frames).status), vec![1, 5, 0]);
    let (_, frames) = send(
        &mut host,
        peer,
        3,
        actor,
        combat_call("combat.use_ability", Some(target), Some(u(603))),
    );
    assert_eq!(status_bytes(&the_result(&frames).status), vec![1, 5, 0]);
}

// -- group 4: V-5 values reach the handler unchanged -------------------------

fn values_registry() -> OperationRegistry {
    let parameters = [
        ("flag", "bool"),
        ("imin", "integer"),
        ("imax", "integer"),
        ("umax", "unsigned"),
        ("neg_fixed", "fixed"),
        ("text", "text"),
        ("oref", "object_ref"),
        ("list_empty", "list"),
        ("list_nested", "list"),
        ("map_empty", "map"),
        ("map_nested", "map"),
    ]
    .into_iter()
    .map(|(name, value_type)| {
        json!({"name": name, "value_type": value_type, "required": true})
    })
    .collect::<Vec<_>>();
    let signature = serde_json::from_value(json!({
        "action_id": "t204.values",
        "parameters": parameters,
    }))
    .expect("signature");
    OperationRegistry::new(
        u(0),
        vec![signature],
        vec![HandlerBinding {
            id: "t204.values".to_owned(),
            handler: OperationHandler {
                target: TargetRule::Forbidden,
                changes: StoreSet::EMPTY,
                precondition: accept_pre,
                run: accept_run,
            },
        }],
    )
    .expect("the values registry is valid")
}

/// V-5: every `WireValue` kind reaches the handler as its `DataValue` of the
/// same kind, edge literals included, as the journaled canonical call shows.
#[test]
fn operation_values_reach_the_handler_exactly() {
    let mut host = r_host();
    host.registry = values_registry();
    let peer = bind_v5_with(
        &mut host,
        vec![eid(3)],
        disclosure(&[0, 1, 2, 3]),
        fact_grants(3),
    );
    let actor = id_of(&host, peer, 3);
    let list_nested = WireValue::List(vec![
        WireValue::List(vec![WireValue::Integer(1)]),
        WireValue::Map(BTreeMap::from([(
            "k".to_owned(),
            WireValue::Text("v".to_owned()),
        )])),
    ]);
    let map_nested = WireValue::Map(BTreeMap::from([(
        "a".to_owned(),
        WireValue::List(vec![
            WireValue::Bool(false),
            WireValue::Map(BTreeMap::from([("b".to_owned(), WireValue::Integer(-2))])),
        ]),
    )]));
    let args = BTreeMap::from([
        ("flag".to_owned(), WireValue::Bool(true)),
        ("imin".to_owned(), WireValue::Integer(i64::MIN)),
        ("imax".to_owned(), WireValue::Integer(i64::MAX)),
        ("umax".to_owned(), WireValue::Unsigned(u64::MAX)),
        ("neg_fixed".to_owned(), WireValue::Fixed(-65_536)),
        ("text".to_owned(), WireValue::Text("hello".to_owned())),
        ("oref".to_owned(), WireValue::ObjectRef(u(603))),
        ("list_empty".to_owned(), WireValue::List(Vec::new())),
        ("list_nested".to_owned(), list_nested),
        ("map_empty".to_owned(), WireValue::Map(BTreeMap::new())),
        ("map_nested".to_owned(), map_nested),
    ]);
    let (_, frames) = send(
        &mut host,
        peer,
        1,
        actor,
        Call {
            id: "t204.values".to_owned(),
            target: None,
            args,
        },
    );
    assert_eq!(status_bytes(&the_result(&frames).status), vec![0]);
    let Some(CaptureEntry::Command(record)) = host.retained_captures().back() else {
        panic!("the operation made a command record");
    };
    let call = record
        .events
        .iter()
        .find_map(|envelope| match &envelope.payload {
            HistoryEvent::Operation { id, call, .. } if id == "t204.values" => Some(call.clone()),
            _ => None,
        })
        .expect("the operation journaled its call");
    let call: serde_json::Value = serde_json::from_str(&call).expect("canonical JSON");
    assert_eq!(call["action_id"], json!("t204.values"));
    assert_eq!(
        call["args"],
        json!({
            "flag": {"type": "bool", "value": true},
            "imin": {"type": "integer", "value": -9223372036854775808i64},
            "imax": {"type": "integer", "value": 9223372036854775807i64},
            "umax": {"type": "unsigned", "value": 18446744073709551615u64},
            "neg_fixed": {"type": "fixed", "value": -65536i64},
            "text": {"type": "text", "value": "hello"},
            "oref": {"type": "object_ref", "value": "000000000000000000000000JV"},
            "list_empty": {"type": "list", "value": []},
            "list_nested": {"type": "list", "value": [
                {"type": "list", "value": [{"type": "integer", "value": 1}]},
                {"type": "map", "value": {"k": {"type": "text", "value": "v"}}},
            ]},
            "map_empty": {"type": "map", "value": {}},
            "map_nested": {"type": "map", "value": {
                "a": {"type": "list", "value": [
                    {"type": "bool", "value": false},
                    {"type": "map", "value": {"b": {"type": "integer", "value": -2}}},
                ]},
            }},
        })
    );
}

// -- group 5: V-6 refusal mapping (T203 Reading 10) --------------------------

/// V-6: the rest of T203 Reading 10's table maps to its literal wire codes.
#[test]
fn refusal_mapping_covers_every_step() {
    let mut rule_reason = vec![1, 8, 1, 7];
    rule_reason.extend_from_slice(b"my.rule");
    let cases = [
        (OperationRefusal::CallTooLarge, vec![1, 4, 0]),
        (OperationRefusal::Budget, vec![1, 9, 0]),
        (
            OperationRefusal::NotAllowedChange {
                store: Store::Transforms,
            },
            vec![1, 10, 0],
        ),
        (
            OperationRefusal::Commit(HistoryError::SequenceExhausted),
            vec![1, 11, 0],
        ),
        (
            OperationRefusal::Run(HandlerRefusal::Rule("my.rule")),
            rule_reason,
        ),
        (
            OperationRefusal::Run(HandlerRefusal::Combat(CombatError::NoEncounter)),
            vec![1, 8, 0],
        ),
    ];
    for (refusal, expected) in cases {
        let status = v5::status_of_refusal(&refusal);
        assert_eq!(
            status_bytes(&status),
            expected,
            "{refusal:?} mapped to {status:?}"
        );
    }
    // The reason is carried as a parsed reason id on the Run code.
    assert_eq!(
        v5::status_of_refusal(&OperationRefusal::Run(HandlerRefusal::Rule("my.rule"))),
        OperationStatus::Refused {
            code: RefusalCode::Run,
            reason: Some(crpg_net::protocol_v5::ReasonId::new("my.rule").expect("valid")),
        }
    );
}

// -- group 3: V-7 capacity ---------------------------------------------------

fn assert_blocked_no_answer(host: &mut Host, peer: PeerHandle, seq: u64) {
    let frames = take_frames(host, peer);
    assert!(
        results_of(&frames).is_empty(),
        "blocked operation answered: {frames:?}"
    );
    assert!(
        receipts_of(&frames).is_empty(),
        "blocked operation receipted: {frames:?}"
    );
    assert_eq!(host.cached_status_v3(peer, seq), Ok(None));
}

/// V-7: an operation refused for capture room answers and caches nothing,
/// stays staged, and applies once with one `[0]` when room returns, for a
/// non-combat id and a combat id.
#[test]
fn capacity_blocked_operation_answers_nothing_and_applies_once() {
    // A non-combat id: rest.take on R's record.
    let mut host = r_host();
    let peer = bind_v5_with(
        &mut host,
        vec![eid(3)],
        disclosure(&[0, 1, 2, 3]),
        fact_grants(3),
    );
    let actor = id_of(&host, peer, 3);
    let room = host.capture_bytes;
    host.capture_bytes = MAX_CAPTURE_BYTES;
    let bytes = operation_bytes(&host, peer, 1, actor, rest_call(710), false);
    let now = host.last_now_ms + 1_000;
    assert_eq!(host.ingest(peer, &bytes, now), Ok(IngestDisposition::Staged));
    let summary = host.pump(now).expect("pumps");
    assert_eq!(summary.backpressured, 1);
    assert_eq!(summary.results.len(), 1);
    assert_eq!(
        summary.results[0].status,
        ReceiptStatus::Rejected(RejectionCode::QueueFull)
    );
    assert!(summary.results[0].retained_in_ingress);
    assert_eq!(host.executions(), 0);
    assert_blocked_no_answer(&mut host, peer, 1);
    assert_eq!(pools_of(&host, 3), vec![(u(105), 0, 4), (u(106), 1, 3)]);

    host.capture_bytes = room;
    let now2 = now + 1_000;
    let summary = host.pump(now2).expect("pumps");
    assert_eq!(summary.results.len(), 1);
    assert_eq!(summary.results[0].status, ReceiptStatus::Applied);
    assert!(!summary.results[0].retained_in_ingress);
    assert_eq!(host.executions(), 1);
    let frames = take_frames(&mut host, peer);
    let answer = the_result(&frames);
    assert_eq!(answer.seq, 1);
    assert_eq!(status_bytes(&answer.status), vec![0]);
    assert_eq!(pools_of(&host, 3), vec![(u(105), 4, 4), (u(106), 1, 3)]);
    assert!(host
        .pump(now2 + 1_000)
        .expect("pumps")
        .results
        .is_empty());

    // A combat id: combat.use_ability on the three-combatant fixture.
    let mut host = v2_host(false);
    let peer = bind_v5_with(&mut host, vec![eid(0)], full_grants(), v3_facts());
    let actor = id_of(&host, peer, 0);
    let target = id_of(&host, peer, 1);
    let room = host.capture_bytes;
    host.capture_bytes = MAX_CAPTURE_BYTES;
    let bytes = operation_bytes(
        &host,
        peer,
        1,
        actor,
        combat_call("combat.use_ability", Some(target), Some(u(603))),
        false,
    );
    let now = host.last_now_ms + 1_000;
    assert_eq!(host.ingest(peer, &bytes, now), Ok(IngestDisposition::Staged));
    let summary = host.pump(now).expect("pumps");
    assert_eq!(summary.backpressured, 1);
    assert_eq!(summary.results.len(), 1);
    assert_eq!(
        summary.results[0].status,
        ReceiptStatus::Rejected(RejectionCode::QueueFull)
    );
    assert!(summary.results[0].retained_in_ingress);
    assert_eq!(host.executions(), 0);
    assert_blocked_no_answer(&mut host, peer, 1);

    host.capture_bytes = room;
    let now2 = now + 1_000;
    let summary = host.pump(now2).expect("pumps");
    assert_eq!(summary.results.len(), 1);
    assert_eq!(summary.results[0].status, ReceiptStatus::Applied);
    assert!(!summary.results[0].retained_in_ingress);
    assert_eq!(host.executions(), 1);
    let frames = take_frames(&mut host, peer);
    let answer = the_result(&frames);
    assert_eq!(answer.seq, 1);
    assert_eq!(status_bytes(&answer.status), vec![0]);
    assert!(host
        .pump(now2 + 1_000)
        .expect("pumps")
        .results
        .is_empty());
}

// -- group 6: V-7 refused result tick ----------------------------------------

/// V-7: a refused `OperationResult` at a server tick above 0 carries that
/// tick.
#[test]
fn refused_operation_result_carries_server_tick() {
    let mut host = r_host();
    let peer = bind_v5_with(
        &mut host,
        vec![eid(3)],
        disclosure(&[0, 1, 2, 3]),
        fact_grants(3),
    );
    for _ in 0..5 {
        host.tick().expect("ticks");
    }
    settle(&mut host, peer);
    let tick = host.server_tick();
    assert!(tick > 0, "the fixture must have advanced the server tick");
    let actor = id_of(&host, peer, 3);
    let (_, frames) = send(&mut host, peer, 1, actor, call("rest.take"));
    let answer = the_result(&frames);
    assert_eq!(status_bytes(&answer.status), vec![1, 3, 0]);
    assert_eq!(answer.tick, tick);
    assert!(answer.tick > 0);
}
