//! T204r2 independent contract tests for protocol v5 host sessions
//! (tasks/T204r.md V-1..V-9, V-5a). Written from the contract alone.

use super::*;

use super::g21_operation_entry::{r_host, u};
use crpg_net::codec_v5;
use crpg_net::facts_v3::{EncounterGrants, HostGrants};
use crpg_net::protocol_v3::{
    FactSet, PoolFact, ReceiptStatus as V3ReceiptStatus, RejectionCode as V3Code,
};
use crpg_net::protocol_v5::{
    Call, DeltaFrame as DeltaFrameV5, DeltaOp as DeltaOpV5, EncounterMode as WireMode,
    IntentBody as IntentBodyV5, IntentFrame as IntentFrameV5, OperationResult, OperationStatus,
    WireValue,
};
use crpg_sim::{
    HandlerBinding, HandlerRefusal, Operation, OperationContext, OperationHandler,
    OperationRegistry, StoreSet, TargetRule, World,
};

// ---------------------------------------------------------------------------
// Fixtures and small helpers.
// ---------------------------------------------------------------------------

fn entity_disclosure(index: u32) -> EntityDisclosure {
    EntityDisclosure {
        entity: eid(index),
        present: true,
        health: true,
        spawn: true,
        despawn: true,
        died: true,
        action_actor: true,
        action_target: true,
        action_outcome: true,
        action_damage: true,
        turn_start: true,
    }
}

fn disclosure_for(ids: &[u32]) -> DisclosureGrants {
    DisclosureGrants {
        entities: ids.iter().map(|&i| entity_disclosure(i)).collect(),
        abilities: vec![u(603), u(604), u(605)],
        encounters: vec![u(601)],
        turn_round: true,
        encounter_end: true,
        turn_state: true,
    }
}

fn hide_entity(mut grants: DisclosureGrants, index: u32) -> DisclosureGrants {
    let entity = eid(index);
    let row = grants
        .entities
        .iter_mut()
        .find(|row| row.entity == entity)
        .expect("the entity is granted");
    row.present = false;
    grants
}

fn pools_for(ids: &[u32]) -> FactGrants {
    FactGrants {
        entities: ids
            .iter()
            .map(|&i| EntityFactGrant {
                entity: eid(i),
                pools: true,
                effects: false,
                stats: false,
                tags: false,
            })
            .collect(),
        encounter: EncounterGrants::default(),
        host: HostGrants::default(),
    }
}

fn settle(host: &mut Host, peer: PeerHandle) {
    host.sessions.get_mut(&peer).expect("bound").in_flight = None;
    if let Some(v3) = host.sessions.get_mut(&peer).expect("bound").v3.as_mut() {
        v3.throttle = None;
    }
    let entries = host.take_delivery_entries(peer).expect("bound");
    if let Some(last) = entries.last() {
        host.acknowledge_delivery(peer, last.ordinal).expect("acks");
    }
}

fn bind_v5_ready(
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
            PauseRights {
                pause: true,
                unpause: true,
            },
            0,
        )
        .expect("binds v5");
    settle(host, peer);
    peer
}

fn r_v5(handlers: bool) -> (Host, PeerHandle) {
    let mut host = r_host();
    if handlers {
        host.registry = handler_registry();
    }
    let peer = bind_v5_ready(
        &mut host,
        vec![eid(3)],
        disclosure_for(&[0, 1, 2, 3]),
        pools_for(&[3]),
    );
    (host, peer)
}

fn tb_v5(grants: DisclosureGrants, facts: FactGrants, handlers: bool) -> (Host, PeerHandle) {
    let mut host = v2_host(false);
    if handlers {
        host.registry = handler_registry();
    }
    let peer = bind_v5_ready(&mut host, vec![eid(0)], grants, facts);
    (host, peer)
}

fn tb_v5_with_handlers() -> (Host, PeerHandle) {
    tb_v5(full_grants(), v3_facts(), true)
}

fn ok_precondition(_: &World, _: &Operation) -> Result<(), HandlerRefusal> {
    Ok(())
}

fn budget_precondition(_: &World, _: &Operation) -> Result<(), HandlerRefusal> {
    Err(HandlerRefusal::Budget)
}

fn ok_run(_: &mut OperationContext<'_>, _: &Operation) -> Result<(), HandlerRefusal> {
    Ok(())
}

fn bad_reason_run(_: &mut OperationContext<'_>, _: &Operation) -> Result<(), HandlerRefusal> {
    Err(HandlerRefusal::Rule("My.Reason"))
}

fn budget_run(_: &mut OperationContext<'_>, _: &Operation) -> Result<(), HandlerRefusal> {
    Err(HandlerRefusal::Budget)
}

fn handler_registry() -> OperationRegistry {
    let template = OperationRegistry::builtins()
        .signature("rest.take")
        .expect("rest.take is a built-in")
        .clone();
    let signature = |id: &str| {
        let mut spec = template.clone();
        spec.action_id = id.to_owned();
        spec.parameters.clear();
        spec
    };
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
    OperationRegistry::new(
        Ulid::from_u128(0),
        vec![
            signature("test.pre_budget"),
            signature("test.reason"),
            signature("test.run_budget"),
        ],
        vec![
            binding("test.pre_budget", budget_precondition, ok_run),
            binding("test.reason", ok_precondition, bad_reason_run),
            binding("test.run_budget", ok_precondition, budget_run),
        ],
    )
    .expect("the test registry is valid")
}

fn net_of(host: &Host, peer: PeerHandle, entity: EntityId) -> NetId {
    host.replica_id(peer, entity)
        .expect("reads the map")
        .expect("visible")
}

fn op_frame(
    host: &Host,
    peer: PeerHandle,
    seq: u64,
    observed_tick: u64,
    actor: NetId,
    call: Call,
    preview: bool,
) -> Vec<u8> {
    codec_v5::encode_intent(&IntentFrameV5 {
        epoch: host.epoch(peer).expect("bound"),
        lane: LANE_COMBAT,
        seq,
        observed_tick,
        actor,
        body: IntentBodyV5::Operation { call, preview },
    })
    .expect("encodes")
}

fn rest_call(n: u128) -> Call {
    Call {
        id: "rest.take".to_owned(),
        target: None,
        args: BTreeMap::from([("rest".to_owned(), WireValue::ObjectRef(u(n)))]),
    }
}

fn rest_call_on(n: u128, target: NetId) -> Call {
    let mut call = rest_call(n);
    call.target = Some(target);
    call
}

fn empty_call(id: &str) -> Call {
    Call {
        id: id.to_owned(),
        target: None,
        args: BTreeMap::new(),
    }
}

fn cat(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}

fn drain_delta(host: &mut Host, peer: PeerHandle) -> Vec<Vec<u8>> {
    let Ok(entries) = host.take_delivery_entries(peer) else {
        return Vec::new();
    };
    if let Some(last) = entries.last() {
        host.acknowledge_delivery(peer, last.ordinal).expect("acks");
    }
    entries
        .into_iter()
        .filter(|entry| entry.kind == DeliveryKind::Delta)
        .map(|entry| entry.bytes)
        .collect()
}

fn exchange_summary(
    host: &mut Host,
    peer: PeerHandle,
    bytes: &[u8],
) -> (PumpSummary, Vec<Vec<u8>>) {
    let now = host.last_now_ms + 1_000;
    assert_eq!(host.ingest(peer, bytes, now), Ok(IngestDisposition::Staged));
    let summary = host.pump(now).expect("pumps");
    let frames = drain_delta(host, peer);
    (summary, frames)
}

fn exchange(host: &mut Host, peer: PeerHandle, bytes: &[u8]) -> Vec<Vec<u8>> {
    exchange_summary(host, peer, bytes).1
}

fn pump_manual(host: &mut Host, peer: PeerHandle, bytes: &[u8]) -> PumpSummary {
    let now = host.last_now_ms + 1_000;
    assert_eq!(host.ingest(peer, bytes, now), Ok(IngestDisposition::Staged));
    host.pump(now).expect("pumps")
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Answer {
    Operation(OperationResult),
    Receipt {
        epoch: [u8; 16],
        lane: u8,
        seq: u64,
        processed_tick: u64,
        status: V3ReceiptStatus,
    },
}

impl Answer {
    fn seq(&self) -> u64 {
        match self {
            Self::Operation(result) => result.seq,
            Self::Receipt { seq, .. } => *seq,
        }
    }
}

fn collect_answers(frames: &[Vec<u8>]) -> Vec<Answer> {
    let mut answers = Vec::new();
    for bytes in frames {
        let frame = codec_v5::decode_delta(bytes).expect("a v5 delta frame");
        for op in frame.ops {
            match op {
                DeltaOpV5::OperationResult(result) => answers.push(Answer::Operation(result)),
                DeltaOpV5::V4(DeltaOpV4::V3(DeltaOpV3::Receipt {
                    epoch,
                    lane,
                    seq,
                    processed_tick,
                    status,
                })) => answers.push(Answer::Receipt {
                    epoch,
                    lane,
                    seq,
                    processed_tick,
                    status,
                }),
                _ => {}
            }
        }
    }
    answers
}

fn one_answer(answers: &[Answer]) -> &Answer {
    assert_eq!(answers.len(), 1, "exactly one answer: {answers:?}");
    &answers[0]
}

fn varint(mut value: u64) -> Vec<u8> {
    let mut out = Vec::new();
    loop {
        let mut byte = (value & 0x7F) as u8;
        value >>= 7;
        if value != 0 {
            byte |= 0x80;
        }
        out.push(byte);
        if value == 0 {
            break out;
        }
    }
}

/// The wire bytes of an `OperationStatus` in the v5 delta layout (tag 0
/// applied; tag 1 refused, code, reason flag, optional reason string).
fn status_bytes(status: &OperationStatus) -> Vec<u8> {
    match status {
        OperationStatus::Applied => vec![0],
        OperationStatus::Refused { code, reason } => {
            let mut out = vec![1, code.as_u8()];
            match reason {
                None => out.push(0),
                Some(reason) => {
                    out.push(1);
                    let text = reason.as_str().as_bytes();
                    out.extend(varint(text.len() as u64));
                    out.extend_from_slice(text);
                }
            }
            out
        }
    }
}

/// An `OperationResult`'s wire bytes without its delta tag.
fn result_payload(result: &OperationResult) -> Vec<u8> {
    let mut out = result.epoch.to_vec();
    out.extend(varint(result.seq));
    out.extend(varint(result.tick));
    out.extend(status_bytes(&result.status));
    out
}

fn latest_entity_facts(frames: &[Vec<u8>], wanted: NetId) -> Option<FactSet> {
    let mut found = None;
    for bytes in frames {
        let frame = codec_v5::decode_delta(bytes).expect("a v5 delta frame");
        for op in frame.ops {
            if let DeltaOpV5::V4(DeltaOpV4::V3(DeltaOpV3::EntityFacts { entity, facts })) = op {
                if entity == wanted {
                    found = Some(facts);
                }
            }
        }
    }
    found
}

fn assert_no_operation_result(frames: &[Vec<u8>]) {
    for bytes in frames {
        let frame = codec_v5::decode_delta(bytes).expect("a v5 delta frame");
        assert!(
            frame
                .ops
                .iter()
                .all(|op| !matches!(op, DeltaOpV5::OperationResult(_))),
            "a v4 Receipt frame must carry no OperationResult"
        );
    }
}

fn normalized_frame(bytes: &[u8]) -> DeltaFrameV5 {
    let mut frame = codec_v5::decode_delta(bytes).expect("a v5 delta frame");
    frame.event_seq = 0;
    for op in &mut frame.ops {
        match op {
            DeltaOpV5::OperationResult(result) => result.seq = 0,
            DeltaOpV5::V4(DeltaOpV4::V3(DeltaOpV3::Receipt { seq, .. })) => *seq = 0,
            _ => {}
        }
    }
    frame
}

fn assert_frames_equal_but_seq(first: &[Vec<u8>], second: &[Vec<u8>]) {
    assert_eq!(first.len(), 1, "one frame in the first answer");
    assert_eq!(second.len(), 1, "one frame in the second answer");
    assert_eq!(
        normalized_frame(&first[0]),
        normalized_frame(&second[0]),
        "answer frames differ beyond seq"
    );
}

fn world_snap(host: &Host) -> ([u8; 32], u64, usize, u64, u64, Vec<u8>) {
    (
        host.authority_hash(),
        host.held().last_sequence(),
        host.held().pending_len(),
        host.last_capture(),
        host.executions(),
        serde_json::to_vec(host.held()).expect("the held world serializes"),
    )
}

fn check_operation(
    host: &mut Host,
    peer: PeerHandle,
    seq: u64,
    actor: NetId,
    call: Call,
    expected: Vec<u8>,
) -> OperationResult {
    let bytes = op_frame(host, peer, seq, host.server_tick(), actor, call, false);
    let frames = exchange(host, peer, &bytes);
    let answers = collect_answers(&frames);
    let result = match one_answer(&answers) {
        Answer::Operation(result) => result.clone(),
        other => panic!("expected an OperationResult, got {other:?}"),
    };
    assert_eq!(result.epoch, host.epoch(peer).expect("bound"));
    assert_eq!(result.seq, seq);
    assert_eq!(result.tick, host.server_tick());
    assert_eq!(status_bytes(&result.status), expected, "seq {seq}");
    result
}

// ---------------------------------------------------------------------------
// Group 1: V-1, V-2, V-7.
// ---------------------------------------------------------------------------

/// V1: `rest(own, u(710))` applies and only `u(710)`'s pool refills.
#[test]
fn v1_rest_applies() {
    let (mut host, peer) = r_v5(false);
    let epoch = host.epoch(peer).expect("bound");
    let actor = net_of(&host, peer, eid(3));
    let bytes = op_frame(
        &host,
        peer,
        1,
        host.server_tick(),
        actor,
        rest_call(710),
        false,
    );
    let frames = exchange(&mut host, peer, &bytes);
    let answers = collect_answers(&frames);
    let result = match one_answer(&answers) {
        Answer::Operation(result) => result.clone(),
        other => panic!("expected an OperationResult, got {other:?}"),
    };
    assert_eq!(result.epoch, epoch);
    assert_eq!(result.seq, 1);
    assert_eq!(result.tick, host.server_tick());
    assert_eq!(status_bytes(&result.status), vec![0]);

    let creature = net_of(&host, peer, eid(3));
    let facts = latest_entity_facts(&frames, creature).expect("the record's EntityFacts");
    assert_eq!(
        facts.pools,
        Some(vec![
            PoolFact {
                pool: u(105),
                current: 4,
                max: 4,
            },
            PoolFact {
                pool: u(106),
                current: 1,
                max: 3,
            },
        ])
    );
}

/// V2: every listed refusal maps to the contract's literal status bytes.
#[test]
fn v2_refusal_mapping() {
    let (mut host, peer) = tb_v5_with_handlers();
    let actor = net_of(&host, peer, eid(0));
    let target = net_of(&host, peer, eid(1));
    const ENCOUNTER_HELD: [u8; 4] = [1, 7, 1, 17];
    check_operation(
        &mut host,
        peer,
        1,
        actor,
        rest_call(710),
        cat(&[&ENCOUNTER_HELD, b"rest.in_encounter"]),
    );
    check_operation(
        &mut host,
        peer,
        2,
        actor,
        empty_call("rest.take"),
        vec![1, 3, 0],
    );
    check_operation(
        &mut host,
        peer,
        3,
        actor,
        empty_call("No.Such"),
        vec![1, 1, 0],
    );
    check_operation(
        &mut host,
        peer,
        4,
        actor,
        empty_call("no.such"),
        vec![1, 2, 0],
    );
    check_operation(
        &mut host,
        peer,
        5,
        actor,
        rest_call_on(710, target),
        vec![1, 5, 0],
    );
    check_operation(
        &mut host,
        peer,
        6,
        actor,
        empty_call("test.reason"),
        vec![1, 8, 0],
    );
    check_operation(
        &mut host,
        peer,
        7,
        actor,
        empty_call("test.pre_budget"),
        vec![1, 7, 0],
    );
    check_operation(
        &mut host,
        peer,
        8,
        actor,
        empty_call("test.run_budget"),
        vec![1, 9, 0],
    );
}

/// V7 (V-8): undelivered resend adds no frame; delivered resend repeats the
/// OperationResult bytes; pools stay 4/4; refused frame likewise; unequal
/// bytes at one seq is `SeqConflict`.
#[test]
fn v7_resend() {
    let (mut host, peer) = r_v5(false);
    let epoch = host.epoch(peer).expect("bound");
    let actor = net_of(&host, peer, eid(3));
    let creature = net_of(&host, peer, eid(3));
    let bytes = op_frame(
        &host,
        peer,
        1,
        host.server_tick(),
        actor,
        rest_call(710),
        false,
    );
    let _ = pump_manual(&mut host, peer, &bytes);
    let after_apply_hash = host.authority_hash();

    let entries = host.take_delivery_entries(peer).expect("bound");
    assert_eq!(entries.len(), 1, "one answer frame");
    let first_frame = entries[0].bytes.clone();
    let first_ordinal = entries[0].ordinal;
    let first_answers = collect_answers(std::slice::from_ref(&first_frame));
    let first_result = match one_answer(&first_answers) {
        Answer::Operation(result) => result.clone(),
        other => panic!("expected an OperationResult, got {other:?}"),
    };
    assert_eq!(first_result.epoch, epoch);
    assert_eq!(first_result.seq, 1);
    assert_eq!(status_bytes(&first_result.status), vec![0]);
    let facts = latest_entity_facts(std::slice::from_ref(&first_frame), creature)
        .expect("facts after rest");
    assert_eq!(
        facts.pools,
        Some(vec![
            PoolFact {
                pool: u(105),
                current: 4,
                max: 4,
            },
            PoolFact {
                pool: u(106),
                current: 1,
                max: 3,
            },
        ])
    );

    // Resend before delivery acknowledged: no new frame.
    let _ = pump_manual(&mut host, peer, &bytes);
    let still_pending = host.take_delivery_entries(peer).expect("bound");
    assert_eq!(
        still_pending.len(),
        1,
        "an undelivered answer adds no frame"
    );
    assert_eq!(still_pending[0].bytes, first_frame);
    assert_eq!(host.authority_hash(), after_apply_hash);

    // After acknowledgement: one new frame with equal OperationResult bytes.
    host.acknowledge_delivery(peer, first_ordinal)
        .expect("acks");
    let _ = pump_manual(&mut host, peer, &bytes);
    let resent_frames = {
        let mut frames = Vec::new();
        let entries = host.take_delivery_entries(peer).expect("bound");
        if let Some(last) = entries.last() {
            host.acknowledge_delivery(peer, last.ordinal).expect("acks");
        }
        for entry in entries {
            if entry.kind == DeliveryKind::Delta {
                frames.push(entry.bytes);
            }
        }
        frames
    };
    assert_eq!(resent_frames.len(), 1);
    let resent_answers = collect_answers(&resent_frames);
    let resent_result = match one_answer(&resent_answers) {
        Answer::Operation(result) => result.clone(),
        other => panic!("expected an OperationResult, got {other:?}"),
    };
    assert_eq!(
        result_payload(&resent_result),
        result_payload(&first_result)
    );
    assert_eq!(resent_result.seq, 1);
    assert_eq!(status_bytes(&resent_result.status), vec![0]);
    assert!(
        latest_entity_facts(&resent_frames, creature).is_none(),
        "a resend enters nothing"
    );
    assert_eq!(host.authority_hash(), after_apply_hash, "pools stay 4/4");

    // A refused V2 frame likewise.
    let target = net_of(&host, peer, eid(0));
    let refused_bytes = op_frame(
        &host,
        peer,
        2,
        host.server_tick(),
        actor,
        rest_call_on(710, target),
        false,
    );
    let _ = pump_manual(&mut host, peer, &refused_bytes);
    let refused_entries = host.take_delivery_entries(peer).expect("bound");
    assert_eq!(refused_entries.len(), 1);
    let refused_frame = refused_entries[0].bytes.clone();
    let refused_ordinal = refused_entries[0].ordinal;
    let refused_answers = collect_answers(std::slice::from_ref(&refused_frame));
    let refused_result = match one_answer(&refused_answers) {
        Answer::Operation(result) => result.clone(),
        other => panic!("expected an OperationResult, got {other:?}"),
    };
    assert_eq!(status_bytes(&refused_result.status), vec![1, 5, 0]);

    let _ = pump_manual(&mut host, peer, &refused_bytes);
    let refused_still = host.take_delivery_entries(peer).expect("bound");
    assert_eq!(refused_still.len(), 1);
    assert_eq!(refused_still[0].bytes, refused_frame);

    host.acknowledge_delivery(peer, refused_ordinal)
        .expect("acks");
    let _ = pump_manual(&mut host, peer, &refused_bytes);
    let refused_resent_frames = {
        let mut frames = Vec::new();
        let entries = host.take_delivery_entries(peer).expect("bound");
        if let Some(last) = entries.last() {
            host.acknowledge_delivery(peer, last.ordinal).expect("acks");
        }
        for entry in entries {
            if entry.kind == DeliveryKind::Delta {
                frames.push(entry.bytes);
            }
        }
        frames
    };
    assert_eq!(refused_resent_frames.len(), 1);
    let refused_resent_answers = collect_answers(&refused_resent_frames);
    let refused_resent_result = match one_answer(&refused_resent_answers) {
        Answer::Operation(result) => result.clone(),
        other => panic!("expected an OperationResult, got {other:?}"),
    };
    assert_eq!(
        result_payload(&refused_resent_result),
        result_payload(&refused_result)
    );
    assert_eq!(status_bytes(&refused_resent_result.status), vec![1, 5, 0]);
    assert_eq!(host.authority_hash(), after_apply_hash);

    // Different bytes at the same seq -> SeqConflict receipt.
    let conflict_bytes = op_frame(
        &host,
        peer,
        2,
        host.server_tick(),
        actor,
        rest_call_on(711, target),
        false,
    );
    let summary = pump_manual(&mut host, peer, &conflict_bytes);
    assert_eq!(summary.results.len(), 1);
    assert_eq!(
        summary.results[0].status,
        ReceiptStatus::Rejected(RejectionCode::SeqConflict)
    );
    assert_eq!(host.session_wire(peer), Err(HostError::UnknownPeer));
}

// ---------------------------------------------------------------------------
// Group 2: V-3, V-4, V-5, V-6.
// ---------------------------------------------------------------------------

/// V3: a hidden creature's last-known NetId and an unminted NetId both refuse
/// `[1, 5, 0]`, frames equal but seq.
#[test]
fn v3_hidden_target_refusal() {
    let (mut host, peer) = r_v5(false);
    let hidden = net_of(&host, peer, eid(1));
    let grants = hide_entity(disclosure_for(&[0, 1, 2, 3]), 1);
    assert_eq!(
        host.set_grants(peer, grants),
        Ok(GrantUpdate::SnapshotStaged)
    );
    settle(&mut host, peer);
    assert_eq!(host.replica_id(peer, eid(1)), Ok(None));
    let actor = net_of(&host, peer, eid(3));

    let first_bytes = op_frame(
        &host,
        peer,
        1,
        host.server_tick(),
        actor,
        rest_call_on(710, hidden),
        false,
    );
    let first_frames = exchange(&mut host, peer, &first_bytes);
    let first_answers = collect_answers(&first_frames);
    let first = match one_answer(&first_answers) {
        Answer::Operation(result) => result.clone(),
        other => panic!("expected an OperationResult, got {other:?}"),
    };
    assert_eq!(status_bytes(&first.status), vec![1, 5, 0]);
    assert_eq!(first.seq, 1);
    assert_eq!(first.tick, host.server_tick());

    let second_bytes = op_frame(
        &host,
        peer,
        2,
        host.server_tick(),
        actor,
        rest_call_on(710, net(900)),
        false,
    );
    let second_frames = exchange(&mut host, peer, &second_bytes);
    let second_answers = collect_answers(&second_frames);
    let second = match one_answer(&second_answers) {
        Answer::Operation(result) => result.clone(),
        other => panic!("expected an OperationResult, got {other:?}"),
    };
    assert_eq!(status_bytes(&second.status), vec![1, 5, 0]);
    assert_eq!(second.seq, 2);
    assert_eq!(second.tick, host.server_tick());
    assert_frames_equal_but_seq(&first_frames, &second_frames);
}

/// V4: a visible uncontrolled creature, a hidden last-known id and NetId(900)
/// all refuse `[1, 6, 0]`; changing the creature's pools moves no byte.
#[test]
fn v4_actor_no_disclosure() {
    let (mut host, peer) = r_v5(false);
    let actor = net_of(&host, peer, eid(3));
    let hidden = net_of(&host, peer, eid(1));

    // Fill u(105) to 4/4 while the seat controls the creature.
    let bytes = op_frame(
        &host,
        peer,
        1,
        host.server_tick(),
        actor,
        rest_call(710),
        false,
    );
    let frames = exchange(&mut host, peer, &bytes);
    let answers = collect_answers(&frames);
    match one_answer(&answers) {
        Answer::Operation(result) => assert_eq!(status_bytes(&result.status), vec![0]),
        other => panic!("expected an OperationResult, got {other:?}"),
    }

    // Clear control: the creature is visible and uncontrolled with 4/4, 1/3.
    host.set_control(peer, ControlGrant { actors: Vec::new() })
        .expect("clears control");
    settle(&mut host, peer);
    let bytes_a = op_frame(
        &host,
        peer,
        2,
        host.server_tick(),
        actor,
        rest_call(710),
        false,
    );
    let frames_a = exchange(&mut host, peer, &bytes_a);
    let answers_a = collect_answers(&frames_a);
    let answer_a = match one_answer(&answers_a) {
        Answer::Operation(result) => result.clone(),
        other => panic!("expected an OperationResult, got {other:?}"),
    };
    assert_eq!(status_bytes(&answer_a.status), vec![1, 6, 0]);
    assert_eq!(answer_a.seq, 2);

    // Change the creature's u(106) pool to 3/3, then clear control again.
    host.set_control(
        peer,
        ControlGrant {
            actors: vec![eid(3)],
        },
    )
    .expect("grants control");
    settle(&mut host, peer);
    let change_bytes = op_frame(
        &host,
        peer,
        3,
        host.server_tick(),
        actor,
        rest_call(711),
        false,
    );
    let change_frames = exchange(&mut host, peer, &change_bytes);
    let change_answers = collect_answers(&change_frames);
    match one_answer(&change_answers) {
        Answer::Operation(result) => assert_eq!(status_bytes(&result.status), vec![0]),
        other => panic!("expected an OperationResult, got {other:?}"),
    }
    host.set_control(peer, ControlGrant { actors: Vec::new() })
        .expect("clears control");
    settle(&mut host, peer);
    let bytes_b = op_frame(
        &host,
        peer,
        4,
        host.server_tick(),
        actor,
        rest_call(710),
        false,
    );
    let frames_b = exchange(&mut host, peer, &bytes_b);
    let answers_b = collect_answers(&frames_b);
    let answer_b = match one_answer(&answers_b) {
        Answer::Operation(result) => result.clone(),
        other => panic!("expected an OperationResult, got {other:?}"),
    };
    assert_eq!(status_bytes(&answer_b.status), vec![1, 6, 0]);
    assert_eq!(answer_b.seq, 4);
    assert_frames_equal_but_seq(&frames_a, &frames_b);

    // Hide entity 1 (keeping its last-known NetId) and try the other actors.
    let grants = hide_entity(disclosure_for(&[0, 1, 2, 3]), 1);
    assert_eq!(
        host.set_grants(peer, grants),
        Ok(GrantUpdate::SnapshotStaged)
    );
    settle(&mut host, peer);
    let bytes_c = op_frame(
        &host,
        peer,
        5,
        host.server_tick(),
        hidden,
        rest_call(710),
        false,
    );
    let frames_c = exchange(&mut host, peer, &bytes_c);
    let answers_c = collect_answers(&frames_c);
    let answer_c = match one_answer(&answers_c) {
        Answer::Operation(result) => result.clone(),
        other => panic!("expected an OperationResult, got {other:?}"),
    };
    assert_eq!(status_bytes(&answer_c.status), vec![1, 6, 0]);
    assert_eq!(answer_c.seq, 5);

    let bytes_d = op_frame(
        &host,
        peer,
        6,
        host.server_tick(),
        net(900),
        rest_call(710),
        false,
    );
    let frames_d = exchange(&mut host, peer, &bytes_d);
    let answers_d = collect_answers(&frames_d);
    let answer_d = match one_answer(&answers_d) {
        Answer::Operation(result) => result.clone(),
        other => panic!("expected an OperationResult, got {other:?}"),
    };
    assert_eq!(status_bytes(&answer_d.status), vec![1, 6, 0]);
    assert_eq!(answer_d.seq, 6);

    assert_frames_equal_but_seq(&frames_a, &frames_c);
    assert_frames_equal_but_seq(&frames_a, &frames_d);
}

/// V5 (V-4 Reading 4): a preview is one Receipt rejected with code 5 for every
/// actor and target, equal but seq; journal and captures are unchanged.
#[test]
fn v5_preview_unsupported() {
    let (mut host, peer) = r_v5(false);
    let hidden = net_of(&host, peer, eid(1));
    let visible_uncontrolled = net_of(&host, peer, eid(0));
    let grants = hide_entity(disclosure_for(&[0, 1, 2, 3]), 1);
    assert_eq!(
        host.set_grants(peer, grants),
        Ok(GrantUpdate::SnapshotStaged)
    );
    settle(&mut host, peer);
    let epoch = host.epoch(peer).expect("bound");
    let before = world_snap(&host);
    let captures_before = (host.last_capture(), host.captures.len());

    let actors = [visible_uncontrolled, hidden, net(900)];
    let targets = [hidden, net(900)];
    let mut seq = 0u64;
    let mut first_frames: Option<Vec<Vec<u8>>> = None;
    for target in targets {
        for actor in actors {
            seq += 1;
            let bytes = op_frame(
                &host,
                peer,
                seq,
                host.server_tick(),
                actor,
                rest_call_on(710, target),
                true,
            );
            let frames = exchange(&mut host, peer, &bytes);
            let answers = collect_answers(&frames);
            match one_answer(&answers) {
                Answer::Receipt {
                    epoch: reported,
                    lane,
                    seq: answered_seq,
                    processed_tick,
                    status,
                } => {
                    assert_eq!(*reported, epoch);
                    assert_eq!(*lane, LANE_COMBAT);
                    assert_eq!(*answered_seq, seq);
                    assert_eq!(*processed_tick, host.server_tick());
                    assert_eq!(status, &V3ReceiptStatus::Rejected(V3Code::UnknownMessage));
                }
                other => panic!("expected a v4 Receipt, got {other:?}"),
            }
            match &first_frames {
                None => first_frames = Some(frames),
                Some(first) => assert_frames_equal_but_seq(first, &frames),
            }
        }
    }
    assert_eq!(seq, 6);
    assert_eq!(world_snap(&host), before);
    assert_eq!(
        (host.last_capture(), host.captures.len()),
        captures_before,
        "a preview captures nothing"
    );
}

/// V6: 16 mixed frames from V1 to V5 give exactly 16 answers, each naming its
/// own seq.
#[test]
fn v6_one_answer() {
    #[derive(Debug)]
    enum Expected {
        Status(Vec<u8>),
        Receipt,
    }
    struct Case {
        actor: NetId,
        call: Call,
        preview: bool,
        expected: Expected,
    }

    let (mut host, peer) = r_v5(true);
    let hidden = net_of(&host, peer, eid(1));
    let uncontrolled = net_of(&host, peer, eid(0));
    let grants = hide_entity(disclosure_for(&[0, 1, 2, 3]), 1);
    assert_eq!(
        host.set_grants(peer, grants),
        Ok(GrantUpdate::SnapshotStaged)
    );
    settle(&mut host, peer);
    let actor = net_of(&host, peer, eid(3));
    let epoch = host.epoch(peer).expect("bound");
    let unminted = net(900);
    let cases = vec![
        Case {
            actor,
            call: rest_call(710),
            preview: false,
            expected: Expected::Status(vec![0]),
        },
        Case {
            actor,
            call: rest_call(711),
            preview: false,
            expected: Expected::Status(vec![0]),
        },
        Case {
            actor,
            call: empty_call("rest.take"),
            preview: false,
            expected: Expected::Status(vec![1, 3, 0]),
        },
        Case {
            actor,
            call: empty_call("No.Such"),
            preview: false,
            expected: Expected::Status(vec![1, 1, 0]),
        },
        Case {
            actor,
            call: empty_call("no.such"),
            preview: false,
            expected: Expected::Status(vec![1, 2, 0]),
        },
        Case {
            actor,
            call: rest_call_on(710, uncontrolled),
            preview: false,
            expected: Expected::Status(vec![1, 5, 0]),
        },
        Case {
            actor,
            call: rest_call_on(710, hidden),
            preview: false,
            expected: Expected::Status(vec![1, 5, 0]),
        },
        Case {
            actor,
            call: rest_call_on(710, unminted),
            preview: false,
            expected: Expected::Status(vec![1, 5, 0]),
        },
        Case {
            actor: uncontrolled,
            call: rest_call(710),
            preview: false,
            expected: Expected::Status(vec![1, 6, 0]),
        },
        Case {
            actor: hidden,
            call: rest_call(710),
            preview: false,
            expected: Expected::Status(vec![1, 6, 0]),
        },
        Case {
            actor: unminted,
            call: rest_call(710),
            preview: false,
            expected: Expected::Status(vec![1, 6, 0]),
        },
        Case {
            actor,
            call: empty_call("test.reason"),
            preview: false,
            expected: Expected::Status(vec![1, 8, 0]),
        },
        Case {
            actor,
            call: empty_call("test.pre_budget"),
            preview: false,
            expected: Expected::Status(vec![1, 7, 0]),
        },
        Case {
            actor,
            call: empty_call("test.run_budget"),
            preview: false,
            expected: Expected::Status(vec![1, 9, 0]),
        },
        Case {
            actor,
            call: rest_call_on(710, hidden),
            preview: true,
            expected: Expected::Receipt,
        },
        Case {
            actor: uncontrolled,
            call: rest_call_on(710, unminted),
            preview: true,
            expected: Expected::Receipt,
        },
    ];
    assert_eq!(cases.len(), 16);
    let mut answers = Vec::new();
    for (index, case) in cases.iter().enumerate() {
        let seq = index as u64 + 1;
        let bytes = op_frame(
            &host,
            peer,
            seq,
            host.server_tick(),
            case.actor,
            case.call.clone(),
            case.preview,
        );
        let (summary, frames) = exchange_summary(&mut host, peer, &bytes);
        assert_eq!(summary.results.len(), 1, "seq {seq}: {summary:?}");
        assert_eq!(summary.dropped_replies, 0, "seq {seq}");
        let frame_answers = collect_answers(&frames);
        let answer = one_answer(&frame_answers).clone();
        match (&case.expected, &answer) {
            (Expected::Status(expected), Answer::Operation(result)) => {
                assert_eq!(result.epoch, epoch);
                assert_eq!(result.seq, seq);
                assert_eq!(result.tick, host.server_tick());
                assert_eq!(&status_bytes(&result.status), expected, "seq {seq}");
            }
            (
                Expected::Receipt,
                Answer::Receipt {
                    epoch: reported,
                    lane,
                    seq: answered_seq,
                    processed_tick,
                    status,
                },
            ) => {
                assert_eq!(*reported, epoch);
                assert_eq!(*lane, LANE_COMBAT);
                assert_eq!(*answered_seq, seq);
                assert_eq!(*processed_tick, host.server_tick());
                assert_eq!(status, &V3ReceiptStatus::Rejected(V3Code::UnknownMessage));
            }
            (expected, answer) => panic!("seq {seq}: expected {expected:?}, got {answer:?}"),
        }
        answers.push(answer);
    }
    assert_eq!(answers.len(), 16, "one answer each");
    let seqs: Vec<u64> = answers.iter().map(Answer::seq).collect();
    assert_eq!(seqs, (1..=16).collect::<Vec<u64>>());
}

// ---------------------------------------------------------------------------
// Group 3: V-9, V-10's second half (and V-1/V-9 wrapping).
// ---------------------------------------------------------------------------

/// V9 (V-1, V-9): `session_wire` is 4 for a v4 session and 5 for a v5 one;
/// the v5 first delivery is the `0x82` transfer; its delta frames of only v4
/// ops are the v4 delta with byte 0 changed 4 -> 5.
#[test]
fn v9_v4_unchanged() {
    let mut host = r_host();
    let grants = disclosure_for(&[0, 1, 2, 3]);
    let facts = pools_for(&[3]);
    let v4 = host
        .bind_v4_peer(
            ControlGrant {
                actors: vec![eid(3)],
            },
            grants.clone(),
            facts.clone(),
            PauseRights {
                pause: true,
                unpause: true,
            },
            0,
        )
        .expect("binds v4");
    let v4_initial = host.take_delivery_entries(v4).expect("bound");
    let v5 = host
        .bind_v5_peer(
            ControlGrant {
                actors: vec![eid(3)],
            },
            grants,
            facts,
            PauseRights {
                pause: true,
                unpause: true,
            },
            0,
        )
        .expect("binds v5");
    let v5_initial = host.take_delivery_entries(v5).expect("bound");

    assert_eq!(host.session_wire(v4), Ok(4));
    assert_eq!(host.session_wire(v5), Ok(5));

    // V-1: the first delivery is the 0x82 transfer followed by the anchor page.
    let first_v5 = v5_initial.first().expect("an initial delivery");
    assert_eq!(first_v5.kind, DeliveryKind::Transfer);
    assert_eq!(first_v5.bytes[0], 0x82);
    let first_v4 = v4_initial.first().expect("an initial delivery");
    assert_eq!(first_v4.kind, DeliveryKind::Transfer);
    assert_eq!(first_v4.bytes[0], 0x82);
    assert_eq!(
        v5_initial.last().expect("an initial delivery").kind,
        DeliveryKind::Delta
    );

    // V-1: a v5 session has the v4 positions channel.
    assert_eq!(host.set_position_withheld(v5, Vec::new()), Ok(()));

    // V-9 derived: every v5 delta frame of only V4 ops equals the v4 frame
    // with byte 0 changed from 4 to 5.
    let v4_deltas: Vec<Vec<u8>> = v4_initial
        .iter()
        .filter(|entry| entry.kind == DeliveryKind::Delta)
        .map(|entry| entry.bytes.clone())
        .collect();
    let v5_deltas: Vec<Vec<u8>> = v5_initial
        .iter()
        .filter(|entry| entry.kind == DeliveryKind::Delta)
        .map(|entry| entry.bytes.clone())
        .collect();
    assert_eq!(v4_deltas.len(), v5_deltas.len());
    assert!(!v5_deltas.is_empty(), "an anchor page follows the transfer");
    for (four, five) in v4_deltas.iter().zip(&v5_deltas) {
        assert_eq!(four[0], 4);
        assert_eq!(five[0], 5);
        let mut expected = four.clone();
        expected[0] = 5;
        assert_eq!(five, &expected);
    }
}

/// V10 second half (V-5a b): a combat target without `action_target` refuses
/// `[1, 5, 0]`.
#[test]
fn v10_combat_target_needs_action_target() {
    let mut grants = full_grants();
    let target_row = grants
        .entities
        .iter_mut()
        .find(|row| row.entity == eid(1))
        .expect("entity 1 is granted");
    assert!(target_row.present);
    target_row.action_target = false;
    let (mut host, peer) = tb_v5(grants, FactGrants::default(), false);
    let actor = net_of(&host, peer, eid(0));
    let target = net_of(&host, peer, eid(1));
    let call = Call {
        id: "combat.use_ability".to_owned(),
        target: Some(target),
        args: BTreeMap::from([("ability".to_owned(), WireValue::ObjectRef(u(603)))]),
    };
    check_operation(&mut host, peer, 1, actor, call, vec![1, 5, 0]);
}

// ---------------------------------------------------------------------------
// Group 4: contract-implied cases.
// ---------------------------------------------------------------------------

/// Reading 5: one call wrong in two ways reports the first failing step.
#[test]
fn check_order_first_failing_step() {
    let (mut host, peer) = r_v5(false);
    let actor = net_of(&host, peer, eid(3));
    let uncontrolled = net_of(&host, peer, eid(0));

    // (a) unknown id beats (b) the bad target.
    check_operation(
        &mut host,
        peer,
        1,
        actor,
        Call {
            id: "no.such".to_owned(),
            target: Some(net(900)),
            args: BTreeMap::new(),
        },
        vec![1, 2, 0],
    );
    // (b) the bad target beats (c) the wrong argument.
    check_operation(
        &mut host,
        peer,
        2,
        actor,
        Call {
            id: "rest.take".to_owned(),
            target: Some(net(900)),
            args: BTreeMap::new(),
        },
        vec![1, 5, 0],
    );
    // (c) the wrong argument beats (d) the uncontrolled actor.
    check_operation(
        &mut host,
        peer,
        3,
        uncontrolled,
        empty_call("rest.take"),
        vec![1, 3, 0],
    );
}

/// V-2: a v5 session sending the re-declared v4 control bodies (tags 3..=6)
/// still gets the v4 `Receipt`, never an `OperationResult`.
#[test]
fn v5_session_control_bodies_get_v4_receipt() {
    let (mut host, peer) = r_v5(false);
    let epoch = host.epoch(peer).expect("bound");
    let actor = net_of(&host, peer, eid(3));
    let bodies = [
        IntentBodyV5::Pause,
        IntentBodyV5::Unpause,
        IntentBodyV5::RequestMode {
            mode: WireMode::RealTime,
        },
        IntentBodyV5::DeclareMove {
            destination: Point::new([0, 0, 0]).expect("within the wire bound"),
        },
    ];
    for (index, body) in bodies.into_iter().enumerate() {
        let seq = index as u64 + 1;
        let bytes = codec_v5::encode_intent(&IntentFrameV5 {
            epoch,
            lane: LANE_COMBAT,
            seq,
            observed_tick: host.server_tick(),
            actor,
            body,
        })
        .expect("encodes");
        let frames = exchange(&mut host, peer, &bytes);
        assert_no_operation_result(&frames);
        let answers = collect_answers(&frames);
        match one_answer(&answers) {
            Answer::Receipt {
                epoch: reported,
                lane,
                seq: answered_seq,
                processed_tick,
                ..
            } => {
                assert_eq!(*reported, epoch, "body tag {}", index + 3);
                assert_eq!(*lane, LANE_COMBAT);
                assert_eq!(*answered_seq, seq);
                assert_eq!(*processed_tick, host.server_tick());
            }
            other => panic!("expected a v4 Receipt, got {other:?}"),
        }
    }
}

/// V-2: a codec error on a v5 session is today's wrapped `Receipt`.
#[test]
fn v2_codec_error_is_a_receipt() {
    let (mut host, peer) = r_v5(false);
    let epoch = host.epoch(peer).expect("bound");
    let actor = net_of(&host, peer, eid(3));
    let mut bytes = codec_v5::encode_intent(&IntentFrameV5 {
        epoch,
        lane: LANE_COMBAT,
        seq: 1,
        observed_tick: host.server_tick(),
        actor,
        body: IntentBodyV5::Pause,
    })
    .expect("encodes");
    *bytes.last_mut().expect("a body tag") = 0; // retired v5 body tag
    let (summary, frames) = exchange_summary(&mut host, peer, &bytes);
    assert_no_operation_result(&frames);
    assert_eq!(summary.results.len(), 1);
    assert_eq!(
        summary.results[0].status,
        ReceiptStatus::Rejected(RejectionCode::UnknownMessage)
    );
    assert!(
        collect_answers(&frames).is_empty(),
        "today's codec-error path sends no delta answer"
    );
}

fn ticked_r_v5() -> (Host, PeerHandle) {
    let (mut host, peer) = r_v5(false);
    for _ in 0..201 {
        host.tick().expect("ticks");
    }
    settle(&mut host, peer);
    (host, peer)
}

/// V-3, V-7: a stale `observed_tick` and a future one on an `Operation`
/// answer with the v4 session's `Receipt` and enter nothing.
#[test]
fn stale_and_future_tick_receipt_and_no_entry() {
    for (observed, expected_code) in [(0u64, V3Code::StaleTick), (202u64, V3Code::FutureTick)] {
        let (mut host, peer) = ticked_r_v5();
        let epoch = host.epoch(peer).expect("bound");
        let tick = host.server_tick();
        assert!(tick >= 201, "the fixture must have advanced the tick");
        let observed = match expected_code {
            V3Code::StaleTick => observed,
            _ => tick + 1,
        };
        let actor = net_of(&host, peer, eid(3));
        let before = world_snap(&host);
        let bytes = op_frame(&host, peer, 1, observed, actor, rest_call(710), false);
        let frames = exchange(&mut host, peer, &bytes);
        assert_no_operation_result(&frames);
        let answers = collect_answers(&frames);
        match one_answer(&answers) {
            Answer::Receipt {
                epoch: reported,
                lane,
                seq,
                processed_tick,
                status,
            } => {
                assert_eq!(*reported, epoch);
                assert_eq!(*lane, LANE_COMBAT);
                assert_eq!(*seq, 1);
                assert_eq!(*processed_tick, host.server_tick());
                assert_eq!(status, &V3ReceiptStatus::Rejected(expected_code));
            }
            other => panic!("expected a tick Receipt, got {other:?}"),
        }
        assert_eq!(world_snap(&host), before, "a tick refusal enters nothing");
    }
}

/// V-3: the sequence check precedes the tick window check.
#[test]
fn seq_check_precedes_tick() {
    let (mut host, peer) = ticked_r_v5();
    let actor = net_of(&host, peer, eid(3));
    let bytes = op_frame(&host, peer, 2, 0, actor, rest_call(710), false);
    let (summary, frames) = exchange_summary(&mut host, peer, &bytes);
    assert_no_operation_result(&frames);
    assert_eq!(summary.results.len(), 1);
    assert_eq!(
        summary.results[0].status,
        ReceiptStatus::Rejected(RejectionCode::SeqGap)
    );
}

/// A refused operation leaves the world digest and the sim journal unchanged.
#[test]
fn refused_operation_leaves_world_and_journal_unchanged() {
    let (mut host, peer) = tb_v5_with_handlers();
    let actor = net_of(&host, peer, eid(0));
    const ENCOUNTER_HELD: [u8; 4] = [1, 7, 1, 17];
    let before = world_snap(&host);
    check_operation(
        &mut host,
        peer,
        1,
        actor,
        rest_call(710),
        cat(&[&ENCOUNTER_HELD, b"rest.in_encounter"]),
    );
    assert_eq!(world_snap(&host), before);
    let before_handler = world_snap(&host);
    check_operation(
        &mut host,
        peer,
        2,
        actor,
        empty_call("test.reason"),
        vec![1, 8, 0],
    );
    assert_eq!(world_snap(&host), before_handler);
}
