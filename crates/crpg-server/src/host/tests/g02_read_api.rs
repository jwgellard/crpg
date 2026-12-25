//! T047a read API smoke cases (the full suite is tests/host_legal.rs) (F0d-1).

use super::*;

// -- T047a read API smoke cases (the full suite is tests/host_legal.rs) --

pub(super) fn net(value: u64) -> NetId {
    NetId::new(value).expect("nonzero")
}

#[test]
fn host_read_api_smoke() {
    let mut host = fixture_host();
    let peer = host
        .bind_peer(
            ControlGrant {
                actors: vec![eid(0)],
            },
            full_grants(),
            0,
        )
        .expect("binds");
    assert_eq!(host.replica_id(peer, eid(0)), Ok(Some(net(1))));
    assert_eq!(host.replica_id(peer, eid(1)), Ok(Some(net(2))));
    assert_eq!(host.replica_id(peer, eid(2)), Ok(Some(net(3))));
    assert_eq!(host.replica_id(peer, eid(99)), Ok(None));

    let intents = host.legal_intents(peer).expect("reads");
    assert_eq!(intents.len(), 7);
    assert!(intents.iter().all(|intent| intent.actor == net(1)));
    assert_eq!(
        intents[0].body,
        IntentBody::DeclareAction {
            ability: Ulid::from_u128(603),
            target: net(2),
        }
    );
    assert_eq!(intents[6].body, IntentBody::EndTurn);

    // No encounter: no active head, nothing to map.
    let mut empty = Host::new(
        7,
        HostConfig {
            protocol: ProtocolSelection::V2,
            incarnation: 1,
        },
        0,
    )
    .expect("empty host");
    let empty_peer = empty
        .bind_peer(ControlGrant { actors: vec![] }, full_grants(), 0)
        .expect("binds");
    assert_eq!(empty.legal_intents(empty_peer), Ok(Vec::new()));
    assert_eq!(empty.replica_id(empty_peer, eid(0)), Ok(None));

    // Shutdown clears sessions first, so Closed wins over UnknownPeer.
    host.shutdown();
    assert_eq!(host.legal_intents(peer), Err(HostError::Closed));
    assert_eq!(host.replica_id(peer, eid(0)), Err(HostError::Closed));
}
