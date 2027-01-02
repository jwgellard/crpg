//! T195b the one operation entry: A1.3 steps 1–7 for any operation, and the
//! three combat call sites that now reach the sim only through it.

use super::*;

use crate::host::operation::{as_performed, OperationAuthority, OperationRejection};
use crate::host::records::involved_entities;
use crpg_sim::{
    Applied, HandlerRefusal, HistoryError, Operation, OperationRefusal, OperationRegistry, Store,
};

pub(super) fn u(n: u128) -> Ulid {
    Ulid::from_u128(n)
}

/// `Operation { id, actor, target, args: {} }`.
pub(super) fn op(id: &str, actor: EntityId, target: Option<EntityId>) -> Operation {
    Operation {
        id: id.into(),
        actor,
        target,
        args: std::collections::BTreeMap::new(),
    }
}

/// `rest.take` for `actor` with the rest object `rest_n`.
pub(super) fn rest(actor: EntityId, n: u128) -> Operation {
    let value = CombatAction::UseAbility {
        actor: eid(0),
        ability: u(n),
        target: eid(1),
    }
    .to_operation()
    .args
    .remove("ability")
    .unwrap();
    let mut operation = op("rest.take", actor, None);
    operation.args.insert("rest".to_owned(), value);
    operation
}

/// `rest(actor, n)` with a wrongly typed `rest` argument.
fn rest_wrong(actor: EntityId, n: u128) -> Operation {
    let mut operation = rest(actor, n);
    operation.args.insert(
        "rest".to_owned(),
        serde_json::from_str(r#"{"type":"unsigned","value":7}"#).unwrap(),
    );
    operation
}

type Snap = ([u8; 32], u64, usize, u64, u64, Option<CombatError>, Vec<u8>);

fn snap(host: &Host) -> Snap {
    (
        host.authority_hash(),
        host.held().last_sequence(),
        host.held().pending_len(),
        host.executions(),
        host.last_capture(),
        host.last_combat_error(),
        serde_json::to_vec(host.held()).unwrap(),
    )
}

/// TB: the three-combatant turn-based host with a peer controlling `eid(0)`.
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
        .expect("binds");
    (host, p)
}

/// Enters `operation`, asserts it refused and committed nothing, and returns
/// the rejection.
fn refused(
    host: &mut Host,
    authority: OperationAuthority,
    operation: &Operation,
) -> OperationRejection {
    let before = snap(host);
    let rejection = host
        .enter_operation(authority, operation)
        .expect_err("the entry refuses");
    assert_eq!(snap(host), before, "a refusal commits nothing");
    rejection
}

/// A history world loaded from the fixture and acknowledged: the oracle for
/// what the sim does with the same call.
fn mirror_of_fixture() -> HistoryWorld {
    let mut history: HistoryWorld =
        serde_json::from_value(host_fixture_value(false)).expect("fixture loads");
    history
        .acknowledge(history.last_sequence())
        .expect("acknowledges its own range");
    history
}

/// R's world: the fixture with entities 3 (a creature with two `on_rest`
/// pools) and 4 (no record), its encounter ended and acknowledged.
pub(super) fn r_world() -> HistoryWorld {
    let mut value = host_fixture_value(false);
    let slots = value["world"]["entities"]["slots"]
        .as_array_mut()
        .expect("slots");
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
    history.end_encounter().expect("ends the encounter");
    history
        .acknowledge(history.last_sequence())
        .expect("acknowledges its own range");
    history
}

pub(super) fn r_host() -> Host {
    Host::from_history(
        r_world(),
        HostConfig {
            protocol: ProtocolSelection::V2,
            incarnation: 1,
        },
        0,
    )
    .expect("wraps R")
}

fn strike_on_1() -> CombatAction {
    CombatAction::UseAbility {
        actor: eid(0),
        ability: u(603),
        target: eid(1),
    }
}

/// B1 (B-1, B-2, AT3): each single fault refuses at its own step.
#[test]
fn single_faults_refuse_at_their_step() {
    let (mut host, p) = tb();
    let peer = OperationAuthority::Peer(p);

    let r = refused(&mut host, peer, &op("game.nope", eid(0), None));
    assert_eq!(
        r,
        OperationRejection::Sim(OperationRefusal::UnknownOperation)
    );
    assert_eq!(r.step(), 1);

    let long = format!("{}.{}", "a".repeat(32), "b".repeat(32));
    assert_eq!(long.len(), 65);
    for id in ["no_dot", "Rest.take", long.as_str()] {
        let r = refused(&mut host, peer, &op(id, eid(0), None));
        assert_eq!(
            r,
            OperationRejection::Sim(OperationRefusal::BadOperationId),
            "{id}"
        );
        assert_eq!(r.step(), 1);
    }

    let r = refused(&mut host, peer, &rest_wrong(eid(0), 710));
    assert_eq!(r.step(), 2);
    match r {
        OperationRejection::Sim(OperationRefusal::Arguments(e)) => {
            assert_eq!(e.to_string(), "type_mismatch at /args/rest");
        }
        other => panic!("expected Arguments, got {other:?}"),
    }

    let r = refused(&mut host, peer, &rest(eid(0), 710));
    assert_eq!(
        r,
        OperationRejection::Sim(OperationRefusal::Precondition(HandlerRefusal::Rule(
            "rest.in_encounter"
        )))
    );
    assert_eq!(r.step(), 4);

    let r = refused(
        &mut host,
        peer,
        &CombatAction::EndTurn { actor: eid(1) }.to_operation(),
    );
    assert_eq!(r, OperationRejection::Authority);
    assert_eq!(r.step(), 3);

    // Reading 5: an unbound handle is `Authority`, not `UnknownPeer`.
    let q = host
        .bind_peer(
            ControlGrant {
                actors: vec![eid(0)],
            },
            full_grants(),
            0,
        )
        .expect("binds");
    host.unbind_peer(q);
    let r = refused(
        &mut host,
        OperationAuthority::Peer(q),
        &CombatAction::EndTurn { actor: eid(0) }.to_operation(),
    );
    assert_eq!(r, OperationRejection::Authority);
    assert_eq!(r.step(), 3);

    // Grants are disclosure, not authority: control alone passes step 3.
    let bare = host
        .bind_peer(
            ControlGrant {
                actors: vec![eid(0)],
            },
            DisclosureGrants {
                entities: Vec::new(),
                abilities: Vec::new(),
                encounters: Vec::new(),
                turn_round: false,
                encounter_end: false,
                turn_state: false,
            },
            0,
        )
        .expect("binds with empty grants");
    let r = refused(
        &mut host,
        OperationAuthority::Peer(bare),
        &rest(eid(0), 710),
    );
    assert_eq!(
        r,
        OperationRejection::Sim(OperationRefusal::Precondition(HandlerRefusal::Rule(
            "rest.in_encounter"
        )))
    );
    assert_eq!(r.step(), 4);
}

/// B2 (B-1, AT3): with two faults the earlier step is reported.
#[test]
fn two_faults_report_the_earlier_step() {
    let (mut host, p) = tb();
    let peer = OperationAuthority::Peer(p);

    let r = refused(&mut host, peer, &op("game.nope", eid(2), None));
    assert_eq!(
        r,
        OperationRejection::Sim(OperationRefusal::UnknownOperation)
    );
    assert_eq!(r.step(), 1);
    let r = refused(&mut host, peer, &rest_wrong(eid(2), 710));
    assert!(matches!(
        r,
        OperationRejection::Sim(OperationRefusal::Arguments(_))
    ));
    assert_eq!(r.step(), 2);
    let r = refused(&mut host, peer, &rest(eid(2), 710));
    assert_eq!(r, OperationRejection::Authority);
    assert_eq!(r.step(), 3);

    let server = OperationAuthority::Server;
    let r = refused(&mut host, server, &op("game.nope", eid(2), None));
    assert_eq!(r.step(), 1);
    let r = refused(&mut host, server, &rest_wrong(eid(2), 710));
    assert_eq!(r.step(), 2);
    let r = refused(&mut host, server, &rest(eid(2), 710));
    assert_eq!(
        r,
        OperationRejection::Sim(OperationRefusal::Precondition(HandlerRefusal::Rule(
            "rest.in_encounter"
        )))
    );
    assert_eq!(r.step(), 4);
}

/// B3 (B-1): step 2 checks the target rule and the arguments.
#[test]
fn step_two_checks_target_and_arguments() {
    let (mut host, p) = tb();
    let peer = OperationAuthority::Peer(p);

    let r = refused(
        &mut host,
        peer,
        &op("combat.end_turn", eid(0), Some(eid(1))),
    );
    assert_eq!(r, OperationRejection::Sim(OperationRefusal::Target));
    assert_eq!(r.step(), 2);

    let r = refused(
        &mut host,
        peer,
        &op("combat.use_ability", eid(0), Some(eid(1))),
    );
    assert_eq!(r.step(), 2);
    match r {
        OperationRejection::Sim(OperationRefusal::Arguments(e)) => {
            assert_eq!(e.to_string(), "missing_argument at /args/ability");
        }
        other => panic!("expected Arguments, got {other:?}"),
    }
}

/// B4 (B-1): an accepted combat built-in equals the sim's own call and runs
/// no tail.
#[test]
fn accepted_combat_matches_the_sim_and_runs_no_tail() {
    let (mut host, p) = tb();
    let mut mirror = mirror_of_fixture();
    let x = strike_on_1();
    let executions = host.executions();
    let last_capture = host.last_capture();
    let before = host.held().last_sequence();

    let accepted = host
        .enter_operation(OperationAuthority::Peer(p), &x.to_operation())
        .expect("legal for the head");
    let expected = mirror.perform_action(&x).expect("the sim performs it");
    assert!(expected.is_some());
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
    let events = host
        .held()
        .read_after(before, MAX_HISTORY_PAGE)
        .expect("reads the new range");
    assert!(!events.is_empty());
    assert!(!events
        .iter()
        .any(|envelope| matches!(envelope.payload, HistoryEvent::Operation { .. })));

    let (mut host, p) = tb();
    let mut mirror = mirror_of_fixture();
    let end = CombatAction::EndTurn { actor: eid(0) };
    let accepted = host
        .enter_operation(OperationAuthority::Peer(p), &end.to_operation())
        .expect("the head ends its turn");
    assert_eq!(mirror.perform_action(&end).expect("performs"), None);
    assert_eq!(
        accepted,
        Accepted::Combat {
            actor: eid(0),
            target: None,
            outcome: None,
        }
    );
    assert_eq!(host.authority_hash(), history_hash(&mirror));
}

/// B5 (B-1, B-7): a handler operation journals itself and is `Operation`.
#[test]
fn accepted_handler_operation_journals_itself() {
    let mut host = r_host();
    let mut m = r_world();
    let executions = host.executions();
    let last_capture = host.last_capture();
    let before = host.held().last_sequence();

    let accepted = host
        .enter_operation(OperationAuthority::Server, &rest(eid(3), 710))
        .expect("rest is legal outside an encounter");
    assert_eq!(
        accepted,
        Accepted::Operation {
            actor: eid(3),
            target: None,
        }
    );
    assert_eq!(
        m.apply_operation(&OperationRegistry::builtins(), &rest(eid(3), 710)),
        Ok(Applied::Done)
    );
    assert_eq!(host.authority_hash(), history_hash(&m));
    assert_eq!(host.held().version(), 4);
    let events = host
        .held()
        .read_after(before, MAX_HISTORY_PAGE)
        .expect("reads the new range");
    match &events.last().expect("the rest journaled").payload {
        HistoryEvent::Operation {
            id, actor, target, ..
        } => {
            assert_eq!(id, "rest.take");
            assert_eq!(*actor, eid(3));
            assert_eq!(*target, None);
        }
        other => panic!("expected an Operation event, got {other:?}"),
    }
    assert_eq!(host.executions(), executions);
    assert_eq!(host.last_capture(), last_capture);

    // A peer controlling the actor passes step 3 and gets the same result.
    let mut host = r_host();
    let q = host
        .bind_peer(
            ControlGrant {
                actors: vec![eid(3)],
            },
            full_grants(),
            0,
        )
        .expect("binds");
    let accepted = host
        .enter_operation(OperationAuthority::Peer(q), &rest(eid(3), 710))
        .expect("a controlling peer may rest");
    assert_eq!(
        accepted,
        Accepted::Operation {
            actor: eid(3),
            target: None,
        }
    );
    assert_eq!(host.authority_hash(), history_hash(&m));

    // An entity with no record refuses at step 4, committing nothing.
    let mut host = r_host();
    let r = refused(&mut host, OperationAuthority::Server, &rest(eid(4), 710));
    assert_eq!(
        r,
        OperationRejection::Sim(OperationRefusal::Precondition(HandlerRefusal::Rule(
            "rest.no_record"
        )))
    );
    assert_eq!(r.step(), 4);

    // B-7: `Operation` evidence names its actor and target.
    let (tb_host, _) = tb();
    let set = |ids: &[u32]| -> BTreeSet<EntityId> { ids.iter().map(|i| eid(*i)).collect() };
    assert_eq!(
        involved_entities(
            tb_host.held().world(),
            &Accepted::Operation {
                actor: eid(1),
                target: Some(eid(2)),
            }
        ),
        set(&[0, 1, 2])
    );
}

/// B6 (B-3): `as_performed` maps every refusal like `perform_action`.
#[test]
fn as_performed_maps_like_perform_action() {
    let combat = Accepted::Combat {
        actor: eid(0),
        target: Some(eid(1)),
        outcome: None,
    };
    assert_eq!(as_performed(Ok(combat.clone())), Ok(Ok(combat.clone())));
    assert_eq!(
        as_performed(Ok(Accepted::Operation {
            actor: eid(0),
            target: None
        })),
        Err(HostError::Invariant(
            "combat operation applied as another kind"
        ))
    );
    assert_eq!(
        as_performed(Ok(Accepted::Control { actor: eid(0) })),
        Err(HostError::Invariant(
            "combat operation applied as another kind"
        ))
    );

    let e = CombatError::OutOfRange;
    assert_eq!(
        as_performed(Err(OperationRejection::Sim(
            OperationRefusal::Precondition(HandlerRefusal::Combat(e.clone()))
        ))),
        Ok(Err(HistoryError::Combat(e.clone())))
    );
    assert_eq!(
        as_performed(Err(OperationRejection::Sim(OperationRefusal::Run(
            HandlerRefusal::Combat(e.clone())
        )))),
        Ok(Err(HistoryError::Combat(e)))
    );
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
    for other in [
        OperationRefusal::UnknownOperation,
        OperationRefusal::Precondition(HandlerRefusal::Rule("x")),
        OperationRefusal::Budget,
    ] {
        assert_eq!(
            as_performed(Err(OperationRejection::Sim(other))),
            Err(HostError::Invariant("combat operation failed the entry"))
        );
    }
}

/// B7 (B-5): `host_action` enters as the server and keeps its surface.
#[test]
fn host_action_enters_and_keeps_its_surface() {
    let (mut host, _) = tb();
    let mut mirror = mirror_of_fixture();
    let x = strike_on_1();
    let outcome = host.host_action(&x).expect("legal for the head");
    assert_eq!(
        Some(outcome.clone()),
        Some(mirror.perform_action(&x).expect("the sim performs it"))
    );
    assert!(outcome.is_some());
    assert_eq!(host.captures.len(), 1);
    assert!(matches!(
        host.captures.back(),
        Some(CaptureEntry::Host(record)) if matches!(record.op, HostOp::Action)
    ));
    assert_eq!(host.last_combat_error(), None);
    // The host's tail acknowledges the journal; the mirror does the same.
    mirror
        .acknowledge(mirror.last_sequence())
        .expect("acknowledges");
    assert_eq!(host.authority_hash(), history_hash(&mirror));

    let (mut host, _) = tb();
    let mut mirror = mirror_of_fixture();
    let end = CombatAction::EndTurn { actor: eid(1) };
    let before = snap(&host);
    let error = host.host_action(&end).expect_err("not the head");
    let expected = match mirror.perform_action(&end) {
        Err(HistoryError::Combat(e)) => e,
        other => panic!("expected a combat error, got {other:?}"),
    };
    assert_eq!(error, HostError::Combat(expected));
    assert_eq!(snap(&host), before);
    assert!(host.captures.is_empty());
}

/// B8 (B-5, B-6, AT1): only the entry calls `apply_operation`, and no
/// production file calls `perform_action`.
#[test]
fn no_production_file_calls_the_sim_directly() {
    let files: [(&str, &str); 36] = [
        ("host.rs", include_str!("../../host.rs")),
        ("host/accept.rs", include_str!("../accept.rs")),
        ("host/admission.rs", include_str!("../admission.rs")),
        ("host/ai.rs", include_str!("../ai.rs")),
        ("host/approach.rs", include_str!("../approach.rs")),
        ("host/bindings.rs", include_str!("../bindings.rs")),
        ("host/bootstrap.rs", include_str!("../bootstrap.rs")),
        ("host/delivery.rs", include_str!("../delivery.rs")),
        ("host/frames.rs", include_str!("../frames.rs")),
        ("host/grants.rs", include_str!("../grants.rs")),
        ("host/lane1.rs", include_str!("../lane1.rs")),
        ("host/movement.rs", include_str!("../movement.rs")),
        ("host/operation.rs", include_str!("../operation.rs")),
        ("host/ops.rs", include_str!("../ops.rs")),
        ("host/pacing.rs", include_str!("../pacing.rs")),
        ("host/pages.rs", include_str!("../pages.rs")),
        ("host/peer_view.rs", include_str!("../peer_view.rs")),
        ("host/read.rs", include_str!("../read.rs")),
        ("host/receipts.rs", include_str!("../receipts.rs")),
        ("host/reconnect.rs", include_str!("../reconnect.rs")),
        ("host/records.rs", include_str!("../records.rs")),
        ("host/replication.rs", include_str!("../replication.rs")),
        ("host/resolve.rs", include_str!("../resolve.rs")),
        ("host/transfer.rs", include_str!("../transfer.rs")),
        ("capture.rs", include_str!("../../capture.rs")),
        ("checkpoint.rs", include_str!("../../checkpoint.rs")),
        ("host_v3.rs", include_str!("../../host_v3.rs")),
        ("host_v4.rs", include_str!("../../host_v4.rs")),
        ("lib.rs", include_str!("../../lib.rs")),
        ("main.rs", include_str!("../../main.rs")),
        ("nav.rs", include_str!("../../nav.rs")),
        ("quic.rs", include_str!("../../quic.rs")),
        ("run.rs", include_str!("../../run.rs")),
        ("runner.rs", include_str!("../../runner.rs")),
        ("save.rs", include_str!("../../save.rs")),
        ("serve.rs", include_str!("../../serve.rs")),
    ];
    for (name, text) in &files {
        assert!(
            !text.contains(".perform_action("),
            "{name} calls perform_action directly"
        );
    }
    let callers: Vec<&str> = files
        .iter()
        .filter(|(_, text)| text.contains(".apply_operation("))
        .map(|(name, _)| *name)
        .collect();
    assert_eq!(callers, vec!["host/operation.rs"]);
}
