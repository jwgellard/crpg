//! T195a `Accepted` evidence: what the accepted tail records (ADR-0039 A1.5).

use super::*;

use crate::host::records::involved_entities;

fn u(n: u128) -> Ulid {
    Ulid::from_u128(n)
}

/// A1 (A-1): `UseAbility` keeps its target; `EndTurn` and `Stop` have none.
#[test]
fn combat_evidence_keeps_the_target_of_use_ability_only() {
    let strike = CombatAction::UseAbility {
        actor: eid(0),
        ability: u(603),
        target: eid(1),
    };
    assert_eq!(
        Accepted::from_combat(&strike, None),
        Accepted::Combat {
            actor: eid(0),
            target: Some(eid(1)),
            outcome: None,
        }
    );
    assert_eq!(
        Accepted::from_combat(&CombatAction::EndTurn { actor: eid(1) }, None),
        Accepted::Combat {
            actor: eid(1),
            target: None,
            outcome: None,
        }
    );
    assert_eq!(
        Accepted::from_combat(&CombatAction::Stop { actor: eid(2) }, None),
        Accepted::Combat {
            actor: eid(2),
            target: None,
            outcome: None,
        }
    );
}

/// A2 (A-2): actor, target when present, then the incoming active head.
#[test]
fn involved_entities_by_evidence() {
    let host = v2_host(false);
    let world = host.held().world();
    assert_eq!(
        world.combat().and_then(|combat| combat.active),
        Some(eid(0))
    );
    let set = |ids: &[u32]| -> BTreeSet<EntityId> { ids.iter().map(|i| eid(*i)).collect() };

    let with_target = Accepted::Combat {
        actor: eid(1),
        target: Some(eid(2)),
        outcome: None,
    };
    assert_eq!(involved_entities(world, &with_target), set(&[0, 1, 2]));
    let without_target = Accepted::Combat {
        actor: eid(1),
        target: None,
        outcome: None,
    };
    assert_eq!(involved_entities(world, &without_target), set(&[0, 1]));
    assert_eq!(
        involved_entities(world, &Accepted::Control { actor: eid(2) }),
        set(&[0, 2])
    );

    let bare = Host::new(
        0,
        HostConfig {
            protocol: ProtocolSelection::V2,
            incarnation: 1,
        },
        0,
    )
    .expect("an empty host");
    assert!(bare.held().world().combat().is_none());
    assert_eq!(
        involved_entities(bare.held().world(), &Accepted::Control { actor: eid(1) }),
        set(&[1])
    );
}

/// A3 (A-3): only combat evidence carries the returned outcome.
#[test]
fn only_combat_evidence_has_an_outcome() {
    let mut host = v2_host(false);
    let strike = CombatAction::UseAbility {
        actor: eid(0),
        ability: u(603),
        target: eid(1),
    };
    let outcome = host
        .with_area(|history| history.perform_action(&strike))
        .expect("the strike is legal for the head");
    assert!(outcome.is_some());
    let accepted = Accepted::from_combat(&strike, outcome.clone());
    assert_eq!(accepted.outcome(), outcome.as_ref());
    assert_eq!(Accepted::Control { actor: eid(0) }.outcome(), None);
}
