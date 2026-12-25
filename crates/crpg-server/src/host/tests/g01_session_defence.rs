//! snapshot-session defence-in-depth unit cases (S§11 cases 12–13) (F0d-1).

use super::*;

// -- snapshot-session defence-in-depth unit cases (S§11 cases 12–13) ----

pub(super) fn eid(index: u32) -> EntityId {
    serde_json::from_value(serde_json::json!({ "index": index, "generation": 1 }))
        .expect("valid entity id")
}

pub(super) fn full_grants() -> DisclosureGrants {
    let full = |index: u32| EntityDisclosure {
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
    };
    DisclosureGrants {
        entities: vec![full(0), full(1), full(2)],
        abilities: vec![
            Ulid::from_u128(603),
            Ulid::from_u128(604),
            Ulid::from_u128(605),
        ],
        encounters: vec![Ulid::from_u128(601)],
        turn_round: true,
        encounter_end: true,
        turn_state: true,
    }
}

pub(super) fn hide_b(mut grants: DisclosureGrants) -> DisclosureGrants {
    grants.entities[1].present = false;
    grants
}

pub(super) fn fixture_host() -> Host {
    let mut history: HistoryWorld = serde_json::from_str(include_str!(
        "../../../tests/fixtures/three_combatants.json"
    ))
    .expect("fixture loads");
    history
        .acknowledge(history.last_sequence())
        .expect("acknowledges its own range");
    Host::from_history(
        history,
        HostConfig {
            protocol: ProtocolSelection::V1,
            incarnation: 1,
        },
        0,
    )
    .expect("wraps an acknowledged authority")
}

pub(super) fn ack_all(host: &mut Host, peer: PeerHandle) {
    let entries = host.take_delivery_entries(peer).expect("bound");
    if let Some(last) = entries.last() {
        host.acknowledge_delivery(peer, last.ordinal).expect("acks");
    }
}

/// The S§7 no-change field list (rate buckets excluded; the caller checks
/// those separately when a `Resync` spends them).
#[derive(Debug, PartialEq, Eq)]
struct SessionEvidence {
    grants: DisclosureGrants,
    map: BTreeMap<EntityId, NetId>,
    log: Vec<(u64, Option<u64>, Vec<u8>)>,
    log_bytes: usize,
    delivered: u64,
    next_ordinal: u64,
    next_transfer: u64,
    in_flight: Option<u64>,
    egress_bytes: usize,
}

fn session_evidence(host: &Host, peer: PeerHandle) -> SessionEvidence {
    let session = host.sessions.get(&peer).expect("bound");
    SessionEvidence {
        grants: session.grants.clone(),
        map: session.map.clone(),
        log: session
            .log
            .iter()
            .map(|frame| (frame.ordinal, frame.event_seq, frame.bytes.clone()))
            .collect(),
        log_bytes: session.log_bytes,
        delivered: session.delivered,
        next_ordinal: session.next_ordinal,
        next_transfer: session.next_transfer,
        in_flight: session.in_flight,
        egress_bytes: host.egress_bytes,
    }
}

#[test]
fn snapshot_staging_without_room_changes_nothing() {
    let mut host = fixture_host();
    let peer = host
        .bind_snapshot_peer(ControlGrant { actors: vec![] }, full_grants(), 0)
        .expect("binds");
    let caps = host.egress_caps;
    let original_egress = host.egress_bytes;
    host.egress_bytes = caps.host_bytes + 1;
    let before = session_evidence(&host, peer);
    assert_eq!(
        host.set_grants(peer, hide_b(full_grants())),
        Err(HostError::QueueFull)
    );
    assert_eq!(session_evidence(&host, peer), before);

    let resync = codec_transfer::encode_up(&TransferUp::Resync {
        epoch: host.epoch(peer).expect("bound"),
        after: None,
        reason: crpg_net::protocol_transfer::ResyncReason::Overflow,
    })
    .expect("encodes");
    assert_eq!(
        host.ingest_transfer(peer, &resync, 0),
        Err(HostError::QueueFull)
    );
    assert_eq!(session_evidence(&host, peer), before);

    // Control: with egress restored, both succeed.
    host.egress_bytes = original_egress;
    assert_eq!(
        host.set_grants(peer, hide_b(full_grants())),
        Ok(GrantUpdate::SnapshotStaged)
    );
    assert_eq!(
        host.ingest_transfer(peer, &resync, 1),
        Ok(TransferDisposition::Resynced)
    );
}

#[test]
fn snapshot_counter_exhaustion_changes_nothing() {
    // (a) next_transfer sentinel.
    {
        let mut host = fixture_host();
        let peer = host
            .bind_snapshot_peer(ControlGrant { actors: vec![] }, full_grants(), 0)
            .expect("binds");
        ack_all(&mut host, peer);
        host.sessions.get_mut(&peer).expect("bound").next_transfer = u64::MAX;
        let before = session_evidence(&host, peer);
        assert_eq!(
            host.set_grants(peer, hide_b(full_grants())),
            Err(HostError::CounterExhausted)
        );
        assert_eq!(session_evidence(&host, peer), before);
        let resync = codec_transfer::encode_up(&TransferUp::Resync {
            epoch: host.epoch(peer).expect("bound"),
            after: None,
            reason: crpg_net::protocol_transfer::ResyncReason::Overflow,
        })
        .expect("encodes");
        assert_eq!(
            host.ingest_transfer(peer, &resync, 0),
            Err(HostError::CounterExhausted)
        );
        assert_eq!(session_evidence(&host, peer), before);
        // Control: u64::MAX − 1 stages Begin for that id and advances.
        host.sessions.get_mut(&peer).expect("bound").next_transfer = u64::MAX - 1;
        assert_eq!(
            host.set_grants(peer, hide_b(full_grants())),
            Ok(GrantUpdate::SnapshotStaged)
        );
        let session = host.sessions.get(&peer).expect("bound");
        assert_eq!(session.next_transfer, u64::MAX);
        assert_eq!(session.in_flight, Some(u64::MAX - 1));
    }
    // (b) next_ordinal bound.
    {
        let mut host = fixture_host();
        let peer = host
            .bind_snapshot_peer(ControlGrant { actors: vec![] }, full_grants(), 0)
            .expect("binds");
        ack_all(&mut host, peer);
        {
            let session = host.sessions.get_mut(&peer).expect("bound");
            session.next_ordinal = u64::MAX - 2;
            session.delivered = u64::MAX - 3;
        }
        let before = session_evidence(&host, peer);
        assert_eq!(
            host.set_grants(peer, hide_b(full_grants())),
            Err(HostError::CounterExhausted)
        );
        assert_eq!(session_evidence(&host, peer), before);
        let resync = codec_transfer::encode_up(&TransferUp::Resync {
            epoch: host.epoch(peer).expect("bound"),
            after: None,
            reason: crpg_net::protocol_transfer::ResyncReason::Overflow,
        })
        .expect("encodes");
        assert_eq!(
            host.ingest_transfer(peer, &resync, 0),
            Err(HostError::CounterExhausted)
        );
        assert_eq!(session_evidence(&host, peer), before);
        // Control: u64::MAX − 3 stages at u64::MAX − 3 and u64::MAX − 2.
        {
            let session = host.sessions.get_mut(&peer).expect("bound");
            session.next_ordinal = u64::MAX - 3;
            session.delivered = u64::MAX - 4;
        }
        assert_eq!(
            host.set_grants(peer, hide_b(full_grants())),
            Ok(GrantUpdate::SnapshotStaged)
        );
        let session = host.sessions.get(&peer).expect("bound");
        assert_eq!(session.next_ordinal, u64::MAX - 1);
        let entries = host.take_delivery_entries(peer).expect("bound");
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].ordinal, u64::MAX - 3);
        assert_eq!(entries[1].ordinal, u64::MAX - 2);
    }
}
