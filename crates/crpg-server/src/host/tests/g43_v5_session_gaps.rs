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
    CombatAction, CombatError, HandlerBinding, HandlerRefusal, HistoryError, Operation,
    OperationContext, OperationHandler, OperationRefusal, OperationRegistry, Store, StoreSet,
    TargetRule, World,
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
