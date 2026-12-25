//! T195c: the host `Intent` vocabulary (ADR-0039 A1.9, AT20 host half) and
//! the resolvers that build it (tasks/T195.md C-1, C-7).

use super::*;

use crate::host::resolve::{resolve_action, resolve_v3};
use crpg_sim::Operation;

fn strike() -> Ulid {
    Ulid::from_u128(603)
}

fn frame(host: &Host, peer: PeerHandle, actor: u64, body: IntentBodyV4) -> Frame {
    Frame {
        epoch: host.epoch(peer).expect("bound"),
        seq: 1,
        observed_tick: 0,
        actor: net(actor),
        body,
    }
}

fn operation_of(resolved: &Resolved) -> &Operation {
    match &resolved.intent {
        Intent::Operation(operation) => operation,
        other => panic!("expected an operation, got {other:?}"),
    }
}

/// C1: exactly four controls and one operation; the `match` has no wildcard.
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
    let end_turn = CombatAction::EndTurn { actor: eid(0) }.to_operation();
    assert_eq!(kind(&Intent::Operation(end_turn)), 1);
    assert_eq!(kind(&Intent::Pause), 2);
    assert_eq!(kind(&Intent::Unpause), 3);
    assert_eq!(kind(&Intent::Mode(EncounterMode::RealTime)), 4);
    assert_eq!(kind(&Intent::Move([Fx16_16::from_raw(0); 3])), 5);
}

/// C2: v1/v2 verbs resolve to a combat operation and the mapped action.
#[test]
fn v1_verbs_resolve_to_combat_operations() {
    let mut host = v2_host(false);
    let peer = host
        .bind_peer(all_actors(), full_grants(), 0)
        .expect("binds");
    let session = host.sessions.get(&peer).expect("bound");
    for (n, entity) in [(1, 0), (2, 1), (3, 2)] {
        assert_eq!(session.reverse.get(&net(n)), Some(&eid(entity)));
    }

    let declare = frame(
        &host,
        peer,
        1,
        IntentBodyV4::DeclareAction {
            ability: strike(),
            target: net(2),
        },
    );
    let resolved = resolve_action(session, &declare).expect("resolves");
    let action = CombatAction::UseAbility {
        actor: eid(0),
        ability: strike(),
        target: eid(1),
    };
    assert_eq!(resolved.actor, eid(0));
    assert_eq!(resolved.combat, Some(action));
    assert_eq!(*operation_of(&resolved), action.to_operation());

    let end = frame(&host, peer, 1, IntentBodyV4::EndTurn);
    let resolved = resolve_action(session, &end).expect("resolves");
    let action = CombatAction::EndTurn { actor: eid(0) };
    assert_eq!(resolved.actor, eid(0));
    assert_eq!(resolved.combat, Some(action));
    assert_eq!(*operation_of(&resolved), action.to_operation());

    let stop = frame(&host, peer, 1, IntentBodyV4::Stop);
    assert!(resolve_action(session, &stop).is_none());

    let unmapped = frame(
        &host,
        peer,
        1,
        IntentBodyV4::DeclareAction {
            ability: strike(),
            target: net(99),
        },
    );
    assert!(resolve_action(session, &unmapped).is_none());
}

/// C3: v3/v4 verbs resolve to operations or to the four controls.
#[test]
fn v3_verbs_resolve_to_operations_or_controls() {
    let (host, peer) = drained_v3_host();
    let session = host.sessions.get(&peer).expect("bound");
    let v3 = session.v3.as_ref().expect("v3 session");
    let area = host.history.world().area().unwrap_or(HOST_UNBOUND_AREA);
    for (n, entity) in [(1, 0), (2, 1), (3, 2)] {
        let key = v3.view.entity(net(n)).expect("mapped");
        assert_eq!((key.area, key.entity), (area, eid(entity)));
    }
    let resolve = |actor: u64, body: IntentBodyV4| {
        resolve_v3(
            host.history.world(),
            session,
            v3,
            &frame(&host, peer, actor, body),
        )
    };

    let combat = [
        (
            IntentBodyV4::DeclareAction {
                ability: strike(),
                target: net(2),
            },
            CombatAction::UseAbility {
                actor: eid(0),
                ability: strike(),
                target: eid(1),
            },
        ),
        (
            IntentBodyV4::EndTurn,
            CombatAction::EndTurn { actor: eid(0) },
        ),
        (IntentBodyV4::Stop, CombatAction::Stop { actor: eid(0) }),
    ];
    for (body, action) in combat {
        let resolved = resolve(1, body).expect("resolves");
        assert_eq!(resolved.actor, eid(0));
        assert_eq!(resolved.combat, Some(action));
        assert_eq!(*operation_of(&resolved), action.to_operation());
    }

    let resolved = resolve(1, IntentBodyV4::Pause).expect("resolves");
    assert!(matches!(resolved.intent, Intent::Pause));
    assert_eq!((resolved.actor, resolved.combat), (eid(0), None));
    let resolved = resolve(1, IntentBodyV4::Unpause).expect("resolves");
    assert!(matches!(resolved.intent, Intent::Unpause));
    assert_eq!((resolved.actor, resolved.combat), (eid(0), None));
    let resolved = resolve(
        1,
        IntentBodyV4::RequestMode {
            mode: crpg_net::protocol_v3::EncounterMode::RealTime,
        },
    )
    .expect("resolves");
    assert!(matches!(
        resolved.intent,
        Intent::Mode(crpg_sim::EncounterMode::RealTime)
    ));
    assert_eq!((resolved.actor, resolved.combat), (eid(0), None));
    let resolved = resolve(
        1,
        IntentBodyV4::DeclareMove {
            destination: Point::new([0, 0, 0]).expect("a point"),
        },
    )
    .expect("resolves");
    match resolved.intent {
        Intent::Move(destination) => assert_eq!(destination, [Fx16_16::from_raw(0); 3]),
        other => panic!("expected a move, got {other:?}"),
    }
    assert_eq!((resolved.actor, resolved.combat), (eid(0), None));

    // `net(2)` is `eid(1)`, which the peer does not control.
    for body in [
        IntentBodyV4::DeclareAction {
            ability: strike(),
            target: net(1),
        },
        IntentBodyV4::EndTurn,
        IntentBodyV4::Stop,
        IntentBodyV4::Pause,
        IntentBodyV4::Unpause,
        IntentBodyV4::RequestMode {
            mode: crpg_net::protocol_v3::EncounterMode::RealTime,
        },
        IntentBodyV4::DeclareMove {
            destination: Point::new([0, 0, 0]).expect("a point"),
        },
    ] {
        assert!(matches!(resolve(2, body), Err(CodeV3::NotAuthorized)));
    }
}
