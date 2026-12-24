//! T195c independent contract tests for the host `Intent` vocabulary
//! (C-1..C-7, AT20 host half).

use super::*;

use crate::host::resolve::{resolve_action, resolve_v3};

fn u(n: u128) -> Ulid {
    Ulid::from_u128(n)
}

fn frame(epoch: [u8; 16], actor: u64, body: IntentBodyV4) -> Frame {
    Frame {
        epoch,
        seq: 1,
        observed_tick: 0,
        actor: net(actor),
        body,
    }
}

fn assert_v1_map(session: &Session) {
    for index in 0..3u32 {
        assert_eq!(
            session.reverse.get(&net(index as u64 + 1)),
            Some(&eid(index)),
            "net({}) must map to eid({index})",
            index + 1
        );
    }
}

fn assert_v3_map(host: &Host, peer: PeerHandle) {
    let session = host.sessions.get(&peer).expect("bound");
    let v3 = session.v3.as_ref().expect("v3 session");
    for index in 0..3u32 {
        let key = v3
            .view
            .entity(net(index as u64 + 1))
            .expect("mapped entity");
        assert_eq!(
            key.entity,
            eid(index),
            "net({}) must map to eid({index})",
            index + 1
        );
    }
}

fn assert_combat_operation(resolved: Resolved, action: CombatAction) {
    let actor = match action {
        CombatAction::UseAbility { actor, .. }
        | CombatAction::EndTurn { actor }
        | CombatAction::Stop { actor } => actor,
    };
    assert_eq!(resolved.actor, actor);
    assert_eq!(resolved.combat, Some(action));
    let Intent::Operation(operation) = &resolved.intent else {
        panic!("expected Intent::Operation, got {:?}", resolved.intent);
    };
    assert_eq!(operation, &action.to_operation());
    match action {
        CombatAction::UseAbility {
            actor: _,
            ability,
            target: _,
        } => {
            let obj = |n: u128| {
                CombatAction::UseAbility {
                    actor: eid(0),
                    ability: u(n),
                    target: eid(1),
                }
                .to_operation()
                .args
                .remove("ability")
                .unwrap()
            };
            assert_eq!(operation.id, "combat.use_ability");
            assert_eq!(operation.target, Some(eid(1)));
            assert_eq!(operation.args.len(), 1);
            assert_eq!(operation.args.get("ability"), Some(&obj(603)));
            assert_eq!(ability, u(603));
        }
        CombatAction::EndTurn { .. } => {
            assert_eq!(operation.id, "combat.end_turn");
            assert_eq!(operation.target, None);
            assert!(operation.args.is_empty());
        }
        CombatAction::Stop { .. } => {
            assert_eq!(operation.id, "combat.stop");
            assert_eq!(operation.target, None);
            assert!(operation.args.is_empty());
        }
    }
}

fn assert_control_has_no_combat(resolved: &Resolved, actor: EntityId) {
    assert_eq!(resolved.actor, actor);
    assert!(resolved.combat.is_none());
}

/// C1 (C-7, AT20): `Intent` has exactly the four controls and one operation.
#[test]
fn intent_lists_four_controls_and_one_operation() {
    fn kind(intent: &Intent) -> u8 {
        match intent {
            Intent::Operation(_) => 1,
            Intent::Pause => 2,
            Intent::Unpause => 3,
            Intent::Mode(_) => 4,
            Intent::Move(_) => 5,
        }
    }
    assert_eq!(
        kind(&Intent::Operation(
            CombatAction::EndTurn { actor: eid(0) }.to_operation()
        )),
        1
    );
    assert_eq!(kind(&Intent::Pause), 2);
    assert_eq!(kind(&Intent::Unpause), 3);
    assert_eq!(kind(&Intent::Mode(EncounterMode::RealTime)), 4);
    assert_eq!(kind(&Intent::Move([Fx16_16::from_raw(0); 3])), 5);
}

/// Extra case 2 (C-7): an exhaustive `match` on `Intent` with exactly the
/// five variants compiles and covers each payload.
#[test]
fn intent_match_is_exhaustive_over_exactly_five_variants() {
    fn describe(intent: &Intent) -> String {
        match intent {
            Intent::Operation(operation) => {
                format!("op:{}:{}", operation.id, operation.actor.index())
            }
            Intent::Pause => "pause".to_owned(),
            Intent::Unpause => "unpause".to_owned(),
            Intent::Mode(mode) => format!("mode:{mode:?}"),
            Intent::Move(point) => format!("move:{:?}", point[0].to_raw()),
        }
    }
    assert_eq!(
        describe(&Intent::Operation(
            CombatAction::EndTurn { actor: eid(0) }.to_operation()
        )),
        "op:combat.end_turn:0"
    );
    assert_eq!(describe(&Intent::Pause), "pause");
    assert_eq!(describe(&Intent::Unpause), "unpause");
    assert_eq!(
        describe(&Intent::Mode(crpg_sim::EncounterMode::RealTime)),
        "mode:RealTime"
    );
    assert_eq!(describe(&Intent::Move([Fx16_16::from_raw(0); 3])), "move:0");
}

/// C2 (C-1): the v1/v2 resolver builds `Resolved::combat` for its two
/// accepted verbs and refuses `Stop` and unmapped targets with `None`.
#[test]
fn v1_verbs_resolve_to_combat_operations() {
    let mut host = v2_host(false);
    let peer = host
        .bind_peer(all_actors(), full_grants(), 0)
        .expect("binds");
    let epoch = host.epoch(peer).expect("bound");
    let session = host.sessions.get(&peer).expect("bound");
    assert_v1_map(session);

    let strike = u(603);
    let action = CombatAction::UseAbility {
        actor: eid(0),
        ability: strike,
        target: eid(1),
    };
    let resolved = resolve_action(
        session,
        &frame(
            epoch,
            1,
            IntentBodyV4::DeclareAction {
                ability: strike,
                target: net(2),
            },
        ),
    )
    .expect("DeclareAction resolves");
    assert_combat_operation(resolved, action);

    let action = CombatAction::EndTurn { actor: eid(0) };
    let resolved =
        resolve_action(session, &frame(epoch, 1, IntentBodyV4::EndTurn)).expect("EndTurn resolves");
    assert_combat_operation(resolved, action);

    assert!(resolve_action(session, &frame(epoch, 1, IntentBodyV4::Stop)).is_none());
    assert!(resolve_action(
        session,
        &frame(
            epoch,
            1,
            IntentBodyV4::DeclareAction {
                ability: strike,
                target: net(99),
            },
        ),
    )
    .is_none());
}

/// C3 (C-1): the v3 resolver maps its three combat verbs to operations and
/// its four controls to controls with no combat action; an uncontrolled
/// actor is `NotAuthorized` for every v3 verb.
#[test]
fn v3_verbs_resolve_to_operations_or_controls() {
    let (host, peer) = drained_v3_host();
    assert_v3_map(&host, peer);
    let epoch = host.epoch(peer).expect("bound");
    let session = host.sessions.get(&peer).expect("bound");
    let v3 = session.v3.as_ref().expect("v3 session");
    let world = host.history.world();
    let resolve = |actor: u64, body: IntentBodyV4| -> Result<Resolved, CodeV3> {
        resolve_v3(world, session, v3, &frame(epoch, actor, body))
    };

    let strike = u(603);
    let declared = resolve(
        1,
        IntentBodyV4::DeclareAction {
            ability: strike,
            target: net(2),
        },
    )
    .expect("DeclareAction resolves");
    assert_combat_operation(
        declared,
        CombatAction::UseAbility {
            actor: eid(0),
            ability: strike,
            target: eid(1),
        },
    );

    let ended = resolve(1, IntentBodyV4::EndTurn).expect("EndTurn resolves");
    assert_combat_operation(ended, CombatAction::EndTurn { actor: eid(0) });

    let stopped = resolve(1, IntentBodyV4::Stop).expect("Stop resolves");
    assert_combat_operation(stopped, CombatAction::Stop { actor: eid(0) });

    let paused = resolve(1, IntentBodyV4::Pause).expect("Pause resolves");
    assert_control_has_no_combat(&paused, eid(0));
    assert!(matches!(paused.intent, Intent::Pause));

    let unpaused = resolve(1, IntentBodyV4::Unpause).expect("Unpause resolves");
    assert_control_has_no_combat(&unpaused, eid(0));
    assert!(matches!(unpaused.intent, Intent::Unpause));

    let requested = resolve(
        1,
        IntentBodyV4::RequestMode {
            mode: crpg_net::protocol_v3::EncounterMode::RealTime,
        },
    )
    .expect("RequestMode resolves");
    assert_control_has_no_combat(&requested, eid(0));
    assert!(matches!(
        requested.intent,
        Intent::Mode(crpg_sim::EncounterMode::RealTime)
    ));

    let moved = resolve(
        1,
        IntentBodyV4::DeclareMove {
            destination: Point::new([0, 0, 0]).expect("within the wire bound"),
        },
    )
    .expect("DeclareMove resolves");
    assert_control_has_no_combat(&moved, eid(0));
    assert!(matches!(
        moved.intent,
        Intent::Move(point) if point == [Fx16_16::from_raw(0); 3]
    ));

    for body in [
        IntentBodyV4::DeclareAction {
            ability: strike,
            target: net(3),
        },
        IntentBodyV4::EndTurn,
        IntentBodyV4::Stop,
        IntentBodyV4::Pause,
        IntentBodyV4::Unpause,
        IntentBodyV4::RequestMode {
            mode: crpg_net::protocol_v3::EncounterMode::RealTime,
        },
        IntentBodyV4::DeclareMove {
            destination: Point::new([0, 0, 0]).expect("within the wire bound"),
        },
    ] {
        assert!(matches!(resolve(2, body), Err(CodeV3::NotAuthorized)));
    }
}

/// Extra case 1 (C-1): every v1 and v3 verb the resolvers accept resolves
/// to the contract's operation id and arguments, with `Resolved.combat`
/// equal to the mapped action, and `None` for every control.
#[test]
fn accepted_verbs_name_their_operation_ids_and_arguments() {
    let mut v1 = v2_host(false);
    let v1_peer = v1.bind_peer(all_actors(), full_grants(), 0).expect("binds");
    let v1_epoch = v1.epoch(v1_peer).expect("bound");
    {
        let session = v1.sessions.get(&v1_peer).expect("bound");
        assert_v1_map(session);
        let strike = u(603);
        let declared = resolve_action(
            session,
            &frame(
                v1_epoch,
                1,
                IntentBodyV4::DeclareAction {
                    ability: strike,
                    target: net(2),
                },
            ),
        )
        .expect("DeclareAction resolves");
        assert_combat_operation(
            declared,
            CombatAction::UseAbility {
                actor: eid(0),
                ability: strike,
                target: eid(1),
            },
        );
        let ended = resolve_action(session, &frame(v1_epoch, 1, IntentBodyV4::EndTurn))
            .expect("EndTurn resolves");
        assert_combat_operation(ended, CombatAction::EndTurn { actor: eid(0) });
    }

    let (v3_host, v3_peer) = drained_v3_host();
    assert_v3_map(&v3_host, v3_peer);
    let v3_epoch = v3_host.epoch(v3_peer).expect("bound");
    let session = v3_host.sessions.get(&v3_peer).expect("bound");
    let v3 = session.v3.as_ref().expect("v3 session");
    let world = v3_host.history.world();
    let resolve = |actor: u64, body: IntentBodyV4| -> Result<Resolved, CodeV3> {
        resolve_v3(world, session, v3, &frame(v3_epoch, actor, body))
    };
    let strike = u(603);
    assert_combat_operation(
        resolve(
            1,
            IntentBodyV4::DeclareAction {
                ability: strike,
                target: net(2),
            },
        )
        .expect("DeclareAction resolves"),
        CombatAction::UseAbility {
            actor: eid(0),
            ability: strike,
            target: eid(1),
        },
    );
    assert_combat_operation(
        resolve(1, IntentBodyV4::EndTurn).expect("EndTurn resolves"),
        CombatAction::EndTurn { actor: eid(0) },
    );
    assert_combat_operation(
        resolve(1, IntentBodyV4::Stop).expect("Stop resolves"),
        CombatAction::Stop { actor: eid(0) },
    );
    assert_control_has_no_combat(
        &resolve(1, IntentBodyV4::Pause).expect("Pause resolves"),
        eid(0),
    );
    assert_control_has_no_combat(
        &resolve(1, IntentBodyV4::Unpause).expect("Unpause resolves"),
        eid(0),
    );
    assert_control_has_no_combat(
        &resolve(
            1,
            IntentBodyV4::RequestMode {
                mode: crpg_net::protocol_v3::EncounterMode::RealTime,
            },
        )
        .expect("RequestMode resolves"),
        eid(0),
    );
    assert_control_has_no_combat(
        &resolve(
            1,
            IntentBodyV4::DeclareMove {
                destination: Point::new([0, 0, 0]).expect("within the wire bound"),
            },
        )
        .expect("DeclareMove resolves"),
        eid(0),
    );
}

/// An approach-capable turn-based fixture: `mv_value` with every ability in
/// reach at 98,304 and both pools at max 2.
fn approach_host() -> Host {
    let mut value = mv_value();
    for ability in value["world"]["combat"]["definition"]["abilities"]
        .as_array_mut()
        .expect("abilities")
    {
        ability["range"] = serde_json::json!(98304);
    }
    value["world"]["combat"]["definition"]["pool_max"] = serde_json::json!(2);
    value["world"]["combat"]["definition"]["pools"][0]["max"] = serde_json::json!(2);
    for combatant in value["world"]["combatants"]
        .as_array_mut()
        .expect("combatants")
    {
        combatant[1]["action_pool"]["max"] = serde_json::json!(2);
        combatant[1]["action_pool"]["current"] = serde_json::json!(2);
    }
    let mut history: HistoryWorld = serde_json::from_value(value).expect("fixture loads");
    history
        .acknowledge(history.last_sequence())
        .expect("acknowledges its own range");
    Host::from_history(
        history,
        HostConfig {
            protocol: ProtocolSelection::V2,
            incarnation: 1,
        },
        0,
    )
    .expect("wraps an acknowledged authority")
}

/// A v4 binding controlling `actors`, drained so later intents are admitted.
fn bind_contract_v4(host: &mut Host, actors: Vec<EntityId>) -> PeerHandle {
    let peer = host
        .bind_v4_peer(
            ControlGrant { actors },
            full_grants(),
            v3_facts(),
            PauseRights {
                pause: true,
                unpause: true,
            },
            0,
        )
        .expect("binds");
    host.sessions.get_mut(&peer).expect("bound").in_flight = None;
    if let Some(v3) = host.sessions.get_mut(&peer).expect("bound").v3.as_mut() {
        v3.throttle = None;
    }
    ack_all(host, peer);
    peer
}

fn v4_intent_bytes(
    host: &Host,
    peer: PeerHandle,
    seq: u64,
    actor: u64,
    body: IntentBodyV4,
) -> Vec<u8> {
    codec_v4::encode_intent(&IntentFrameV4 {
        epoch: host.epoch(peer).expect("bound"),
        lane: LANE_COMBAT,
        seq,
        observed_tick: host.server_tick(),
        actor: net(actor),
        body,
    })
    .expect("encodes")
}

/// Extra case 3a (C-3): the turn-approach rewrite keeps today's refusal
/// code when no route can be planned, and applies a viable turn-based
/// approach as a move (clearing `Resolved.combat`).
#[test]
fn turn_approach_rewrite_keeps_todays_refusal_code() {
    // No navmesh: the far declare stays `IllegalAction`/`OutOfRange`.
    let mut host = approach_host();
    let peer = bind_contract_v4(&mut host, vec![eid(0)]);
    assert_v3_map(&host, peer);
    let far = u(605);
    let bytes = v4_intent_bytes(
        &host,
        peer,
        1,
        1,
        IntentBodyV4::DeclareAction {
            ability: far,
            target: net(3),
        },
    );
    assert_eq!(host.ingest(peer, &bytes, 1), Ok(IngestDisposition::Staged));
    let summary = host.pump(1).expect("pumps");
    assert_eq!(summary.results.len(), 1);
    assert_eq!(
        summary.results[0].status,
        ReceiptStatus::Rejected(RejectionCode::IllegalAction)
    );
    assert_eq!(host.last_combat_error(), Some(CombatError::OutOfRange));

    // With `M10` bound, the same far declare is the turn-based approach:
    // applied as a `Moved` event, not a refused combat action.
    let mut host = approach_host();
    let mesh = area_mesh(
        [Fx16_16::ZERO, Fx16_16::ZERO, Fx16_16::ZERO],
        [Fx16_16::from_int(10), Fx16_16::ZERO, Fx16_16::from_int(10)],
    )
    .expect("bakes");
    host.bind_nav_mesh(mesh).expect("binds");
    let peer = bind_contract_v4(&mut host, vec![eid(0)]);
    assert_v3_map(&host, peer);
    let bytes = v4_intent_bytes(
        &host,
        peer,
        1,
        1,
        IntentBodyV4::DeclareAction {
            ability: far,
            target: net(3),
        },
    );
    assert_eq!(host.ingest(peer, &bytes, 1), Ok(IngestDisposition::Staged));
    let summary = host.pump(1).expect("pumps");
    assert_eq!(summary.results.len(), 1);
    assert_eq!(summary.results[0].status, ReceiptStatus::Applied);
    let entries = host.read_capture_entries(0, 256).expect("readable");
    let moved = entries.iter().any(|entry| match entry {
        CaptureEntry::Command(record) => record.events.iter().any(|envelope| {
            matches!(
                envelope.payload,
                HistoryEvent::Moved { entity, .. } if entity == eid(0)
            )
        }),
        CaptureEntry::Host(record) => record.events.iter().any(|envelope| {
            matches!(
                envelope.payload,
                HistoryEvent::Moved { entity, .. } if entity == eid(0)
            )
        }),
    });
    assert!(moved, "{entries:?}");
}

/// Extra case 3b (C-4): out of turn, `DeclareMove` keeps today's refusal
/// code (`IllegalAction` with `OutOfTurn`) despite `Resolved`'s new field.
#[test]
fn declare_move_check_keeps_todays_refusal_code() {
    let mut host = approach_host();
    let peer = bind_contract_v4(&mut host, vec![eid(0), eid(1)]);
    assert_v3_map(&host, peer);
    let bytes = v4_intent_bytes(
        &host,
        peer,
        1,
        2,
        IntentBodyV4::DeclareMove {
            destination: Point::new([262144, 0, 65536]).expect("within the wire bound"),
        },
    );
    assert_eq!(host.ingest(peer, &bytes, 1), Ok(IngestDisposition::Staged));
    let summary = host.pump(1).expect("pumps");
    assert_eq!(summary.results.len(), 1);
    assert_eq!(
        summary.results[0].status,
        ReceiptStatus::Rejected(RejectionCode::IllegalAction)
    );
    assert_eq!(
        host.cached_status_v3(peer, 1),
        Ok(Some(ReceiptV3::Rejected(CodeV3::IllegalAction)))
    );
    assert_eq!(
        host.last_combat_error(),
        Some(CombatError::OutOfTurn {
            actor: eid(1),
            active: Some(eid(0)),
        })
    );
}
