//! T195b: independent contract tests for the one operation entry
//! (ADR-0039 A1.3; tasks/T195.md B-1..B-7).

use super::*;

use crate::host::operation::{as_performed, OperationAuthority, OperationRejection};
use crate::host::records::involved_entities;
use crpg_sim::{
    Applied, HandlerRefusal, HistoryError, HistoryEvent, Operation, OperationRefusal,
    OperationRegistry, Store, REST_TAKE,
};

type Snap = ([u8; 32], u64, usize, u64, u64, Option<CombatError>, Vec<u8>);

fn u(n: u128) -> Ulid {
    Ulid::from_u128(n)
}

/// The contract's "nothing committed" observation (Notation, T195.md).
fn snap(host: &Host) -> Snap {
    (
        host.authority_hash(),
        host.history.last_sequence(),
        host.history.pending_len(),
        host.executions(),
        host.last_capture(),
        host.last_combat_error(),
        serde_json::to_vec(&host.history).expect("history serializes"),
    )
}

fn op(id: &str, actor: EntityId, target: Option<EntityId>) -> Operation {
    Operation {
        id: id.to_owned(),
        actor,
        target,
        args: BTreeMap::new(),
    }
}

/// `rest.take` with `rest = ObjectRef(n)` (the `obj(n)` of the Notation block).
fn rest(actor: EntityId, n: u128) -> Operation {
    let value = CombatAction::UseAbility {
        actor: eid(0),
        ability: u(n),
        target: eid(1),
    }
    .to_operation()
    .args
    .remove("ability")
    .expect("use_ability carries its ability argument");
    let mut operation = op(REST_TAKE, actor, None);
    operation.args.insert("rest".to_owned(), value);
    operation
}

/// `rest.take` with `rest = wrong()`, the unsigned 7 of the Notation block.
fn rest_with_wrong(actor: EntityId, n: u128) -> Operation {
    let mut operation = rest(actor, n);
    let wrong =
        serde_json::from_str(r#"{"type":"unsigned","value":7}"#).expect("the wrong value parses");
    operation.args.insert("rest".to_owned(), wrong);
    operation
}

/// Fixture TB: `v2_host(false)` with `p` controlling `eid(0)` and full grants.
fn tb() -> (Host, PeerHandle) {
    let mut host = v2_host(false);
    let p = host
        .bind_peer(
            ControlGrant {
                actors: vec![eid(0)],
            },
            full_grants(),
            0,
        )
        .expect("TB binds");
    (host, p)
}

/// A standalone mirror of `v2_host(false)`'s HistoryWorld, acknowledged.
fn acknowledged_fixture() -> HistoryWorld {
    let mut history: HistoryWorld =
        serde_json::from_value(host_fixture_value(false)).expect("fixture loads");
    history
        .acknowledge(history.last_sequence())
        .expect("acknowledges its own range");
    history
}

/// Fixture R as a HistoryWorld: two extra slots, one creature record for
/// `eid(3)`, then the encounter released and the journal acknowledged.
fn r_history() -> HistoryWorld {
    let mut value = host_fixture_value(false);
    let slots = value["world"]["entities"]["slots"]
        .as_array_mut()
        .expect("entity slots");
    slots.push(serde_json::json!({"generation": 1, "value": {}}));
    slots.push(serde_json::json!({"generation": 1, "value": {}}));
    value["world"]["creatures"] = serde_json::json!([[
        {"index": 3, "generation": 1},
        {
            "placement": u(700).to_string(),
            "ruleset": u(602).to_string(),
            "attributes": [["beta", 5]],
            "fixed": [["reach", 65_536]],
            "health": 4,
            "max_health": 6,
            "pools": [
                {
                    "id": u(105).to_string(),
                    "max": 4,
                    "current": 0,
                    "refresh": {"type": "on_rest", "value": u(710).to_string()}
                },
                {
                    "id": u(106).to_string(),
                    "max": 3,
                    "current": 1,
                    "refresh": {"type": "on_rest", "value": u(711).to_string()}
                }
            ],
            "tags": ["x", "y"]
        }
    ]]);
    let mut history: HistoryWorld = serde_json::from_value(value).expect("R loads");
    history.end_encounter().expect("releases the encounter");
    history
        .acknowledge(history.last_sequence())
        .expect("acknowledges its own range");
    history
}

fn r_host() -> Host {
    Host::from_history(
        r_history(),
        HostConfig {
            protocol: ProtocolSelection::V2,
            incarnation: 1,
        },
        0,
    )
    .expect("wraps R")
}

fn assert_refusal(
    host: &mut Host,
    authority: OperationAuthority,
    operation: &Operation,
    expected: OperationRejection,
    step: u8,
) {
    let before = snap(host);
    let result = host.enter_operation(authority, operation);
    let reported = result.as_ref().err().map(OperationRejection::step);
    assert_eq!(reported, Some(step), "step for {operation:?}: {result:?}");
    assert_eq!(result, Err(expected), "operation {operation:?}");
    assert_eq!(snap(host), before, "nothing committed for {operation:?}");
}

/// B1 (B-1, B-2, AT3): each single fault refuses at its own step, nothing
/// committed; Reading 5's unbound and grant-less peers and server authority.
#[test]
fn single_faults_refuse_at_their_step() {
    let (mut host, p) = tb();
    let peer = OperationAuthority::Peer(p);

    // Step 1: unknown and malformed ids.
    assert_refusal(
        &mut host,
        peer,
        &op("game.nope", eid(0), None),
        OperationRejection::Sim(OperationRefusal::UnknownOperation),
        1,
    );
    let long = format!("{}.{}", "a".repeat(32), "b".repeat(32));
    assert_eq!(long.len(), 65);
    for id in ["no_dot", "Rest.take", long.as_str()] {
        assert_refusal(
            &mut host,
            peer,
            &op(id, eid(0), None),
            OperationRejection::Sim(OperationRefusal::BadOperationId),
            1,
        );
    }

    // Step 2: argument category mismatch, with its exact text.
    let before = snap(&host);
    let result = host.enter_operation(peer, &rest_with_wrong(eid(0), 710));
    assert_eq!(snap(&host), before);
    assert_eq!(
        result.as_ref().err().map(OperationRejection::step),
        Some(2),
        "{result:?}"
    );
    let Err(OperationRejection::Sim(OperationRefusal::Arguments(error))) = result else {
        panic!("expected an Arguments refusal, got {result:?}");
    };
    assert_eq!(error.to_string(), "type_mismatch at /args/rest");

    // Step 4: the handler's precondition on the live encounter.
    assert_refusal(
        &mut host,
        peer,
        &rest(eid(0), 710),
        OperationRejection::Sim(OperationRefusal::Precondition(HandlerRefusal::Rule(
            "rest.in_encounter",
        ))),
        4,
    );

    // Step 3: a bound peer that does not control the actor.
    assert_refusal(
        &mut host,
        peer,
        &CombatAction::EndTurn { actor: eid(1) }.to_operation(),
        OperationRejection::Authority,
        3,
    );

    // Reading 5: an unbound handle is Authority at step 3, never UnknownPeer.
    let q = host
        .bind_peer(
            ControlGrant {
                actors: vec![eid(0)],
            },
            full_grants(),
            0,
        )
        .expect("q binds");
    host.unbind_peer(q);
    assert_refusal(
        &mut host,
        OperationAuthority::Peer(q),
        &CombatAction::EndTurn { actor: eid(0) }.to_operation(),
        OperationRejection::Authority,
        3,
    );

    // Reading 5: every grant list empty does not fail step 3.
    let (mut grants_host, _) = tb();
    let g = grants_host
        .bind_peer(
            ControlGrant {
                actors: vec![eid(0)],
            },
            DisclosureGrants::default(),
            0,
        )
        .expect("grant-less peer binds");
    assert_refusal(
        &mut grants_host,
        OperationAuthority::Peer(g),
        &rest(eid(0), 710),
        OperationRejection::Sim(OperationRefusal::Precondition(HandlerRefusal::Rule(
            "rest.in_encounter",
        ))),
        4,
    );

    // Server authority passes step 3 even for an actor no peer controls.
    assert_refusal(
        &mut host,
        OperationAuthority::Server,
        &rest(eid(2), 710),
        OperationRejection::Sim(OperationRefusal::Precondition(HandlerRefusal::Rule(
            "rest.in_encounter",
        ))),
        4,
    );

    // Errors table row: a combat precondition (not the head) is step 4.
    let (mut combat_host, _) = tb();
    let before = snap(&combat_host);
    let result = combat_host.enter_operation(
        OperationAuthority::Server,
        &CombatAction::EndTurn { actor: eid(1) }.to_operation(),
    );
    assert_eq!(snap(&combat_host), before);
    assert_eq!(
        result.as_ref().err().map(OperationRejection::step),
        Some(4),
        "{result:?}"
    );
    assert!(
        matches!(
            result,
            Err(OperationRejection::Sim(OperationRefusal::Precondition(
                HandlerRefusal::Combat(_)
            )))
        ),
        "{result:?}"
    );

    // Errors table row: a history commit refusal is step 7.
    let (mut capped_host, p) = tb();
    for _ in 0..MAX_HISTORY_EVENTS {
        capped_host
            .history
            .spawn(crpg_sim::EntityMeta::default())
            .expect("fits the journal");
    }
    let before = snap(&capped_host);
    let result = capped_host.enter_operation(
        OperationAuthority::Peer(p),
        &CombatAction::EndTurn { actor: eid(0) }.to_operation(),
    );
    assert_eq!(snap(&capped_host), before);
    assert_eq!(
        result.as_ref().err().map(OperationRejection::step),
        Some(7),
        "{result:?}"
    );
    assert_eq!(
        result,
        Err(OperationRejection::Sim(OperationRefusal::Commit(
            HistoryError::EventLimit
        )))
    );
}

/// B2 (B-1, AT3): two faults report the earlier step, peer and server.
#[test]
fn two_faults_report_the_earlier_step() {
    let (mut host, p) = tb();
    let peer = OperationAuthority::Peer(p);
    let actor = eid(2);

    assert_refusal(
        &mut host,
        peer,
        &op("game.nope", actor, None),
        OperationRejection::Sim(OperationRefusal::UnknownOperation),
        1,
    );
    let before = snap(&host);
    let wrong = host.enter_operation(peer, &rest_with_wrong(actor, 710));
    assert_eq!(snap(&host), before);
    assert_eq!(
        wrong.as_ref().err().map(OperationRejection::step),
        Some(2),
        "{wrong:?}"
    );
    assert!(
        matches!(
            wrong,
            Err(OperationRejection::Sim(OperationRefusal::Arguments(_)))
        ),
        "{wrong:?}"
    );
    assert_refusal(
        &mut host,
        peer,
        &rest(actor, 710),
        OperationRejection::Authority,
        3,
    );

    // The same three with Server pass step 3 and reach steps 1, 2 and 4.
    assert_refusal(
        &mut host,
        OperationAuthority::Server,
        &op("game.nope", actor, None),
        OperationRejection::Sim(OperationRefusal::UnknownOperation),
        1,
    );
    let before = snap(&host);
    let wrong = host.enter_operation(OperationAuthority::Server, &rest_with_wrong(actor, 710));
    assert_eq!(snap(&host), before);
    assert_eq!(
        wrong.as_ref().err().map(OperationRejection::step),
        Some(2),
        "{wrong:?}"
    );
    assert!(
        matches!(
            wrong,
            Err(OperationRejection::Sim(OperationRefusal::Arguments(_)))
        ),
        "{wrong:?}"
    );
    assert_refusal(
        &mut host,
        OperationAuthority::Server,
        &rest(actor, 710),
        OperationRejection::Sim(OperationRefusal::Precondition(HandlerRefusal::Rule(
            "rest.in_encounter",
        ))),
        4,
    );
}

/// B3 (B-1): step 2 enforces the target rule and required arguments.
#[test]
fn step_two_checks_target_and_arguments() {
    let (mut host, p) = tb();
    let peer = OperationAuthority::Peer(p);

    assert_refusal(
        &mut host,
        peer,
        &op("combat.end_turn", eid(0), Some(eid(1))),
        OperationRejection::Sim(OperationRefusal::Target),
        2,
    );

    let before = snap(&host);
    let result = host.enter_operation(peer, &op("combat.use_ability", eid(0), Some(eid(1))));
    assert_eq!(snap(&host), before);
    assert_eq!(
        result.as_ref().err().map(OperationRejection::step),
        Some(2),
        "{result:?}"
    );
    let Err(OperationRejection::Sim(OperationRefusal::Arguments(error))) = result else {
        panic!("expected an Arguments refusal, got {result:?}");
    };
    assert_eq!(error.to_string(), "missing_argument at /args/ability");

    let mut extra = rest(eid(0), 710);
    let value = rest(eid(0), 711)
        .args
        .get("rest")
        .cloned()
        .expect("rest carries its argument");
    extra.args.insert("extra".to_owned(), value);
    let before = snap(&host);
    let result = host.enter_operation(peer, &extra);
    assert_eq!(snap(&host), before);
    assert_eq!(
        result.as_ref().err().map(OperationRejection::step),
        Some(2),
        "{result:?}"
    );
    let Err(OperationRejection::Sim(OperationRefusal::Arguments(error))) = result else {
        panic!("expected an Arguments refusal, got {result:?}");
    };
    assert_eq!(error.to_string(), "extra_argument at /args/extra");
}

/// B4 (B-1): accepted combat equals the sim, preserves the hash, and runs no
/// tail (no execution, capture, combat-error or operation-event change).
#[test]
fn accepted_combat_matches_the_sim_and_runs_no_tail() {
    let (mut host, p) = tb();
    let mut mirror = acknowledged_fixture();
    let strike = CombatAction::UseAbility {
        actor: eid(0),
        ability: u(603),
        target: eid(1),
    };
    let executions = host.executions();
    let last_capture = host.last_capture();
    let last_error = host.last_combat_error();
    let before = host.history.last_sequence();

    let expected = mirror.perform_action(&strike).expect("the strike is legal");
    let accepted = host
        .enter_operation(OperationAuthority::Peer(p), &strike.to_operation())
        .expect("the strike is accepted");
    assert_eq!(
        accepted,
        Accepted::Combat {
            actor: eid(0),
            target: Some(eid(1)),
            outcome: expected,
        }
    );
    assert_eq!(host.authority_hash(), history_hash(&mirror));
    assert_eq!(host.executions(), executions);
    assert_eq!(host.last_capture(), last_capture);
    assert_eq!(host.last_combat_error(), last_error);
    let events = host
        .history
        .read_after(before, MAX_HISTORY_PAGE)
        .expect("page above the old last sequence");
    assert!(
        events
            .iter()
            .all(|envelope| !matches!(envelope.payload, HistoryEvent::Operation { .. })),
        "a combat action must journal no Operation envelope: {events:?}"
    );

    // A fresh pair: EndTurn journals no outcome and matches the sim's hash.
    let (mut fresh_host, fresh_peer) = tb();
    let mut fresh_mirror = acknowledged_fixture();
    let end_turn = CombatAction::EndTurn { actor: eid(0) };
    let fresh_executions = fresh_host.executions();
    let fresh_capture = fresh_host.last_capture();
    let fresh_before = fresh_host.history.last_sequence();
    assert_eq!(
        fresh_mirror
            .perform_action(&end_turn)
            .expect("the turn ends"),
        None
    );
    let accepted = fresh_host
        .enter_operation(
            OperationAuthority::Peer(fresh_peer),
            &end_turn.to_operation(),
        )
        .expect("the turn is accepted");
    assert_eq!(
        accepted,
        Accepted::Combat {
            actor: eid(0),
            target: None,
            outcome: None,
        }
    );
    assert_eq!(fresh_host.authority_hash(), history_hash(&fresh_mirror));
    assert_eq!(fresh_host.executions(), fresh_executions);
    assert_eq!(fresh_host.last_capture(), fresh_capture);
    let fresh_events = fresh_host
        .history
        .read_after(fresh_before, MAX_HISTORY_PAGE)
        .expect("page above the old last sequence");
    assert!(
        fresh_events
            .iter()
            .all(|envelope| !matches!(envelope.payload, HistoryEvent::Operation { .. })),
        "EndTurn must journal no Operation envelope: {fresh_events:?}"
    );
}

/// B5 (B-1, B-7): an accepted handler operation journals itself, matches the
/// sim, leaves the version at 4 and runs no tail; both authorities agree.
#[test]
fn accepted_handler_operation_journals_itself() {
    let mut host = r_host();
    let mut mirror = r_history();
    let executions = host.executions();
    let last_capture = host.last_capture();
    let before = host.history.last_sequence();

    let accepted = host
        .enter_operation(OperationAuthority::Server, &rest(eid(3), 710))
        .expect("rest.take is accepted");
    assert_eq!(
        accepted,
        Accepted::Operation {
            actor: eid(3),
            target: None,
        }
    );
    assert_eq!(
        mirror.apply_operation(&OperationRegistry::builtins(), &rest(eid(3), 710)),
        Ok(Applied::Done)
    );
    assert_eq!(host.authority_hash(), history_hash(&mirror));
    assert_eq!(host.history.version(), 4);
    assert_eq!(host.executions(), executions);
    assert_eq!(host.last_capture(), last_capture);
    let events = host
        .history
        .read_after(before, MAX_HISTORY_PAGE)
        .expect("page above the old last sequence");
    let last = events.last().expect("rest.take journals an envelope");
    match &last.payload {
        HistoryEvent::Operation {
            id,
            actor,
            target: None,
            ..
        } => {
            assert_eq!(id, REST_TAKE);
            assert_eq!(*actor, eid(3));
        }
        other => panic!("expected an Operation envelope, got {other:?}"),
    }

    // A fresh R with a bound peer controlling eid(3) gives the same result.
    let mut peer_host = r_host();
    let mut peer_mirror = r_history();
    let q = peer_host
        .bind_peer(
            ControlGrant {
                actors: vec![eid(3)],
            },
            full_grants(),
            0,
        )
        .expect("a peer controlling eid(3) binds");
    let accepted = peer_host
        .enter_operation(OperationAuthority::Peer(q), &rest(eid(3), 710))
        .expect("rest.take is accepted by the peer");
    assert_eq!(
        accepted,
        Accepted::Operation {
            actor: eid(3),
            target: None,
        }
    );
    assert_eq!(
        peer_mirror.apply_operation(&OperationRegistry::builtins(), &rest(eid(3), 710)),
        Ok(Applied::Done)
    );
    assert_eq!(peer_host.authority_hash(), history_hash(&peer_mirror));

    // On R, eid(4) has a slot but no creature record.
    let mut bare_host = r_host();
    assert_refusal(
        &mut bare_host,
        OperationAuthority::Server,
        &rest(eid(4), 710),
        OperationRejection::Sim(OperationRefusal::Precondition(HandlerRefusal::Rule(
            "rest.no_record",
        ))),
        4,
    );

    // B-7: involved_entities includes an Operation's actor and target, then
    // the active head.
    let (tb_host, _) = tb();
    let set = |ids: &[u32]| -> BTreeSet<EntityId> { ids.iter().map(|i| eid(*i)).collect() };
    assert_eq!(
        involved_entities(
            tb_host.history.world(),
            &Accepted::Operation {
                actor: eid(1),
                target: Some(eid(2)),
            }
        ),
        set(&[0, 1, 2])
    );
}

/// B6 (B-3): every row of `as_performed`, with exact `Invariant` texts.
#[test]
fn as_performed_maps_like_perform_action() {
    let combat = Accepted::Combat {
        actor: eid(0),
        target: None,
        outcome: None,
    };
    assert_eq!(as_performed(Ok(combat.clone())), Ok(Ok(combat)));

    for other in [
        Accepted::Operation {
            actor: eid(0),
            target: None,
        },
        Accepted::Control { actor: eid(0) },
    ] {
        assert_eq!(
            as_performed(Ok(other)),
            Err(HostError::Invariant(
                "combat operation applied as another kind"
            ))
        );
    }

    let error = CombatError::OutOfRange;
    for refusal in [
        OperationRefusal::Precondition(HandlerRefusal::Combat(error.clone())),
        OperationRefusal::Run(HandlerRefusal::Combat(error.clone())),
    ] {
        assert_eq!(
            as_performed(Err(OperationRejection::Sim(refusal))),
            Ok(Err(HistoryError::Combat(error.clone())))
        );
    }

    assert_eq!(
        as_performed(Err(OperationRejection::Sim(OperationRefusal::Commit(
            HistoryError::EventLimit
        )))),
        Ok(Err(HistoryError::EventLimit))
    );

    assert_eq!(
        as_performed(Err(OperationRejection::Sim(
            OperationRefusal::NotAllowedChange { store: Store::Rng }
        ))),
        Err(HostError::Invariant(
            "combat built-in changed an undeclared store"
        ))
    );

    assert_eq!(
        as_performed(Err(OperationRejection::Authority)),
        Err(HostError::Invariant(
            "resolved actor failed operation authority"
        ))
    );

    for refusal in [
        OperationRefusal::UnknownOperation,
        OperationRefusal::Precondition(HandlerRefusal::Rule("x")),
        OperationRefusal::Budget,
    ] {
        assert_eq!(
            as_performed(Err(OperationRejection::Sim(refusal))),
            Err(HostError::Invariant("combat operation failed the entry"))
        );
    }
}

/// B7 (B-5): `host_action` enters through the entry with server authority and
/// keeps its outcome, record and error surface.
#[test]
fn host_action_enters_and_keeps_its_surface() {
    let (mut host, _) = tb();
    let mut mirror = acknowledged_fixture();
    let strike = CombatAction::UseAbility {
        actor: eid(0),
        ability: u(603),
        target: eid(1),
    };
    let expected = mirror.perform_action(&strike).expect("the strike is legal");
    let outcome = host.host_action(&strike).expect("the host action runs");
    assert_eq!(outcome, expected);
    assert_eq!(host.captures.len(), 1);
    let CaptureEntry::Host(record) = &host.captures[0] else {
        panic!("a host action records a host record");
    };
    assert_eq!(record.op, HostOp::Action);
    assert_eq!(host.last_combat_error(), None);

    let (mut host, _) = tb();
    let mut mirror = acknowledged_fixture();
    let end_turn = CombatAction::EndTurn { actor: eid(1) };
    let before = snap(&host);
    let result = host.host_action(&end_turn);
    assert_eq!(snap(&host), before);
    assert!(host.captures.is_empty());
    let expected = mirror
        .perform_action(&end_turn)
        .expect_err("eid(1) is not the active head");
    let HistoryError::Combat(error) = expected else {
        panic!("expected a combat error, got {expected:?}");
    };
    assert_eq!(result, Err(HostError::Combat(error)));
}
