//! T141c: v3 outbox pacing and staging bounds (C9, C-5, C-11) (F0d-1).

use super::*;

// -- T141c: v3 outbox pacing and staging bounds (C9, C-5, C-11) ----------

pub(super) fn v3_facts() -> FactGrants {
    FactGrants {
        entities: (0..3)
            .map(|index| EntityFactGrant {
                entity: eid(index),
                pools: true,
                effects: true,
                stats: true,
                tags: true,
            })
            .collect(),
        encounter: EncounterGrants {
            mode: true,
            pending_mode: true,
            clock: true,
            timeline: true,
        },
        host: DEFAULT_HOST_GRANTS,
    }
}

/// A v3 session on a turn-based `V2` host, its first delivery drained and
/// acknowledged, so its log and egress are empty.
pub(super) fn drained_v3_host() -> (Host, PeerHandle) {
    let mut host = v2_host(false);
    let peer = host
        .bind_v3_peer(
            ControlGrant {
                actors: vec![eid(0)],
            },
            full_grants(),
            v3_facts(),
            PauseRights {
                pause: true,
                unpause: true,
            },
            0,
        )
        .expect("binds");
    ack_all(&mut host, peer);
    assert_eq!(host.egress_bytes, 0);
    (host, peer)
}

/// Replaces the outbox with `count` transfer-kind entries of `len` bytes,
/// each filled with its own index so order is checkable.
fn load_outbox(host: &mut Host, peer: PeerHandle, count: usize, len: usize) {
    let session = host.sessions.get_mut(&peer).expect("bound");
    let outbox = &mut session.v3.as_mut().expect("v3").outbox;
    outbox.clear();
    for index in 0..count {
        outbox.push_back(OutboxEntry {
            event_seq: None,
            bytes: vec![index as u8; len],
        });
    }
}

pub(super) fn logged(host: &Host, peer: PeerHandle) -> Vec<(u64, u8)> {
    let session = host.sessions.get(&peer).expect("bound");
    session
        .log
        .iter()
        .map(|frame| (frame.ordinal, frame.bytes[0]))
        .collect()
}

pub(super) fn outbox_len(host: &Host, peer: PeerHandle) -> usize {
    let session = host.sessions.get(&peer).expect("bound");
    session.v3.as_ref().expect("v3").outbox.len()
}

/// C9, part 1: pacing moves entries in order, consecutive ordinals, while
/// the per-peer frame and byte caps and the host byte cap allow.
#[test]
fn pacing_respects_every_cap_in_order() {
    // 200 entries of 20,000 bytes: 104 fit 2,097,152 (104 x 20,000 =
    // 2,080,000; a 105th would make 2,100,000).
    let (mut host, peer) = drained_v3_host();
    let start = host.sessions.get(&peer).expect("bound").next_ordinal;
    load_outbox(&mut host, peer, 200, 20_000);
    host.pace(peer);
    let log = logged(&host, peer);
    assert_eq!(log.len(), 104);
    assert_eq!(host.egress_bytes, 2_080_000);
    for (position, (ordinal, first)) in log.iter().enumerate() {
        assert_eq!(*ordinal, start + position as u64);
        assert_eq!(*first, position as u8);
    }
    assert_eq!(outbox_len(&host, peer), 96);
    // Acknowledging 10 frees 200,000 bytes: exactly 10 more move.
    host.acknowledge_delivery(peer, start + 9).expect("acks");
    let log = logged(&host, peer);
    assert_eq!(log.len(), 104);
    assert_eq!(log[0], (start + 10, 10));
    assert_eq!(log[103], (start + 113, 113));
    assert_eq!(outbox_len(&host, peer), 86);

    // 130 entries of 100 bytes: the 128-frame cap stops at 128.
    let (mut host, peer) = drained_v3_host();
    let start = host.sessions.get(&peer).expect("bound").next_ordinal;
    load_outbox(&mut host, peer, 130, 100);
    host.pace(peer);
    assert_eq!(logged(&host, peer).len(), 128);
    assert_eq!(outbox_len(&host, peer), 2);
    host.acknowledge_delivery(peer, start).expect("acks one");
    let log = logged(&host, peer);
    assert_eq!(log.len(), 128);
    assert_eq!(log[127], (start + 128, 128));
    assert_eq!(outbox_len(&host, peer), 1);

    // Host egress at 16,727,216: 50,000 bytes of host room, so 2 entries.
    let (mut host, peer) = drained_v3_host();
    load_outbox(&mut host, peer, 10, 20_000);
    host.egress_bytes = 16_727_216;
    host.pace(peer);
    assert_eq!(logged(&host, peer).len(), 2);
    assert_eq!(host.egress_bytes, 16_727_216 + 40_000);
    assert_eq!(outbox_len(&host, peer), 8);
}

/// The T140 D5 body: 1,024 fully disclosed entities, every bound at its
/// maximum (as in `crates/crpg-net/tests/v3_snapshot.rs`).
fn largest_body() -> crpg_net::transfer_v3::SnapshotBodyV3 {
    use crpg_net::protocol_v3::{
        ClockFact, EffectFact, EncounterFacts, FactSet, NetId as Net, OrderFact, PoolFact,
        StatFact, StatValue, TimelineEntry,
    };
    use crpg_net::transfer_v3::{SnapshotBodyV3, SnapshotEntityV3};
    let net = |raw: u64| Net::new(raw).expect("nonzero");
    let base = 1u64 << 63;
    let entities = (0..1024u64)
        .map(|i| SnapshotEntityV3 {
            entity: net(base + i),
            health: Some(HealthFact {
                health: u32::MAX,
                max_health: u32::MAX,
                dead: true,
            }),
            facts: FactSet {
                pools: Some(
                    (1..=16u128)
                        .map(|n| PoolFact {
                            pool: Ulid::from_u128(n),
                            current: u32::MAX,
                            max: u32::MAX,
                        })
                        .collect(),
                ),
                effects: Some(
                    (1..=16u128)
                        .map(|n| EffectFact {
                            effect: Ulid::from_u128(n),
                            expires_round: u64::MAX,
                        })
                        .collect(),
                ),
                order: Some(Some(OrderFact {
                    ability: Ulid::from_u128(1),
                    target: net(base),
                    repeat: true,
                })),
                stats: Some(
                    (0..32)
                        .map(|n| StatFact {
                            name: format!("{n:032}"),
                            value: StatValue::Int(i32::MIN),
                        })
                        .collect(),
                ),
                tags: Some((0..8).map(|n| format!("{n:032}")).collect()),
            },
        })
        .collect();
    SnapshotBodyV3 {
        entities,
        turn: Some(TurnFact {
            active: Some(net(base)),
            round: u64::MAX,
        }),
        encounter: EncounterFacts {
            mode: Some(crpg_net::protocol_v3::EncounterMode::RealTime),
            pending_mode: Some(Some(crpg_net::protocol_v3::EncounterMode::TurnBased)),
            clock: Some(Some(ClockFact {
                round_ticks: u32::MAX,
                elapsed: 2_147_483_647,
            })),
        },
        timeline: Some(
            (0..1024u64)
                .map(|i| TimelineEntry {
                    key: i32::MIN,
                    entity: net(base + i),
                })
                .collect(),
        ),
    }
}

/// C9, part 2: the D5 plan (88 frames, 2,851,124 bytes) exceeds the 2 MiB
/// per-peer egress, so pacing logs the longest prefix that fits and the
/// rest after acknowledgements, never skipping or reordering a frame.
#[test]
fn pacing_moves_the_d5_plan_in_order() {
    let frames = transfer_v3::plan_transfer(
        [1; 16],
        TransferId::new(1).expect("nonzero"),
        0,
        0,
        SNAPSHOT_SEGMENTS_PER_CHUNK,
        &largest_body(),
    )
    .expect("plans");
    assert_eq!(frames.len(), 88);
    assert_eq!(frames.iter().map(Vec::len).sum::<usize>(), 2_851_124);

    let (mut host, peer) = drained_v3_host();
    let start = host.sessions.get(&peer).expect("bound").next_ordinal;
    {
        let session = host.sessions.get_mut(&peer).expect("bound");
        let outbox = &mut session.v3.as_mut().expect("v3").outbox;
        outbox.clear();
        outbox.extend(frames.iter().map(|bytes| OutboxEntry {
            event_seq: None,
            bytes: bytes.clone(),
        }));
    }
    host.pace(peer);
    // The 30-byte Begin plus 63 chunks of 32,806 bytes: 2,066,808; a 64th
    // chunk would make 2,099,614, over 2,097,152.
    let session = host.sessions.get(&peer).expect("bound");
    assert_eq!(session.log.len(), 64);
    assert_eq!(session.log_bytes, 2_066_808);
    assert_eq!(outbox_len(&host, peer), 24);
    // Drain in rounds: every frame appears once, in plan order.
    let mut seen: Vec<Vec<u8>> = Vec::new();
    for _ in 0..4 {
        let entries = host.take_delivery_entries(peer).expect("bound");
        let Some(last) = entries.last().map(|entry| entry.ordinal) else {
            break;
        };
        seen.extend(entries.into_iter().map(|entry| entry.bytes));
        host.acknowledge_delivery(peer, last).expect("acks");
    }
    assert_eq!(seen, frames);
    assert_eq!(outbox_len(&host, peer), 0);
    assert_eq!(
        host.sessions.get(&peer).expect("bound").next_ordinal,
        start + 88
    );
}

/// C-11: the outbox bound is exactly 90 entries and 2,852,148 bytes.
#[test]
fn outbox_bound_is_exact() {
    assert!(outbox_fits(90, 2_852_148));
    assert!(outbox_fits(0, 0));
    assert!(outbox_fits(89, 2_852_148));
    assert!(outbox_fits(90, 0));
    assert!(!outbox_fits(91, 100));
    assert!(!outbox_fits(10, 2_852_149));
    assert!(!outbox_fits(91, 2_852_149));
}

/// C-1, C-7, C-11: a bind never needs egress room. With the host's egress
/// full the plan waits in the outbox (not counted as egress), and a later
/// take logs it once there is room; a narrowing replaces the outbox; an
/// unbind discards it.
#[test]
fn bind_never_blocks_on_egress_and_outbox_is_replaced() {
    let mut host = v2_host(false);
    let full = host.egress_caps.host_bytes;
    host.egress_bytes = full;
    let peer = host
        .bind_v3_peer(
            ControlGrant {
                actors: vec![eid(0)],
            },
            full_grants(),
            v3_facts(),
            PauseRights::default(),
            0,
        )
        .expect("binds without egress room");
    assert_eq!(host.egress_bytes, full, "the outbox is not egress");
    assert_eq!(outbox_len(&host, peer), 3);
    assert_eq!(host.take_delivery_entries(peer), Ok(Vec::new()));
    // A narrowing replaces the plan: Cancel (transfer 1 is in flight),
    // Begin, Chunk and a delta that took event_seq 2.
    let mut narrow = full_grants();
    narrow.entities.pop();
    assert_eq!(
        host.set_grants(peer, narrow),
        Ok(GrantUpdate::SnapshotStaged)
    );
    assert_eq!(outbox_len(&host, peer), 4);
    let session = host.sessions.get(&peer).expect("bound");
    let v3 = session.v3.as_ref().expect("v3");
    assert!(matches!(
        transfer_v3::decode_down(&v3.outbox[0].bytes),
        Ok(TransferDown::Cancel { .. })
    ));
    assert_eq!(v3.outbox[3].event_seq, Some(2));
    assert_eq!(session.next_event_seq, 3);
    assert_eq!(host.take_delivery_entries(peer), Ok(Vec::new()));
    // Room appears: the whole plan is logged, in order, from ordinal 1.
    host.egress_bytes = 0;
    let entries = host.take_delivery_entries(peer).expect("bound");
    let ordinals: Vec<u64> = entries.iter().map(|entry| entry.ordinal).collect();
    assert_eq!(ordinals, vec![1, 2, 3, 4]);
    assert_eq!(entries[3].kind, DeliveryKind::Delta);
    assert_eq!(outbox_len(&host, peer), 0);

    // Unbind discards the outbox without touching egress.
    let mut host = v2_host(false);
    host.egress_bytes = full;
    let peer = host
        .bind_v3_peer(
            ControlGrant { actors: vec![] },
            full_grants(),
            v3_facts(),
            PauseRights::default(),
            0,
        )
        .expect("binds");
    assert_eq!(outbox_len(&host, peer), 3);
    host.unbind_peer(peer);
    assert!(host.sessions.is_empty());
    assert_eq!(host.egress_bytes, full);
}

/// The comparable state of one v3 session after a refused staging.
#[derive(Debug, PartialEq)]
pub(super) struct StagingEvidence {
    log: Vec<(u64, Option<u64>, Vec<u8>)>,
    outbox: Vec<(Option<u64>, Vec<u8>)>,
    next_ordinal: u64,
    delivered: u64,
    next_transfer: u64,
    in_flight: Option<u64>,
    next_event_seq: u64,
    egress_bytes: usize,
    views: (
        crpg_net::interest::InterestView,
        crpg_net::facts_v3::FactView,
    ),
}

pub(super) fn staging_evidence(host: &Host, peer: PeerHandle) -> StagingEvidence {
    let session = host.sessions.get(&peer).expect("bound");
    let v3 = session.v3.as_ref().expect("v3");
    StagingEvidence {
        log: session
            .log
            .iter()
            .map(|frame| (frame.ordinal, frame.event_seq, frame.bytes.clone()))
            .collect(),
        outbox: v3
            .outbox
            .iter()
            .map(|entry| (entry.event_seq, entry.bytes.clone()))
            .collect(),
        next_ordinal: session.next_ordinal,
        delivered: session.delivered,
        next_transfer: session.next_transfer,
        in_flight: session.in_flight,
        next_event_seq: session.next_event_seq,
        egress_bytes: host.egress_bytes,
        views: (v3.view.clone(), v3.facts.clone()),
    }
}

/// B8: a v4 staging queues every delta frame in order after the transfer
/// frames, moves `next_event_seq` past the last and restarts the throttle
/// with all of them counted; the v3 shape is one frame.
#[test]
fn b8_staging_counts_every_frame() {
    fn stage_for(host: &Host, peer: PeerHandle, deltas: Vec<(u64, Vec<u8>)>) -> V3Stage {
        let session = host.sessions.get(&peer).expect("bound");
        let v3 = session.v3.as_ref().expect("v3");
        let input = host.host_input(v3.rights);
        V3Stage {
            view: v3.view.clone(),
            facts: v3.facts.clone(),
            positions: v3.v4.as_ref().map(|v4| v4.positions.clone()),
            cancel: None,
            frames: vec![vec![0xA5; 3]],
            deltas,
            transfer: session.next_transfer,
            tick: host.server_tick(),
            clock: clock_op(&input, v3.fact_grants.host),
            image: host_facts_image(
                v3.rights,
                host.settings.auto_pause,
                v3.fact_grants.host,
                host.timer_epoch(),
            ),
        }
    }
    fn commit(host: &mut Host, peer: PeerHandle, stage: V3Stage) {
        // No egress room: pacing leaves the whole plan in the outbox, so
        // its order is observable (C-7's own pattern).
        host.egress_bytes = host.egress_caps.host_bytes;
        let caps = host.egress_caps;
        let session = host.sessions.get_mut(&peer).expect("bound");
        commit_v3_stage(&mut host.egress_bytes, &caps, session, stage, None);
    }
    // A v4 session: two deltas of 100 and 40 bytes.
    let mut host = v2_host(false);
    let peer = host
        .bind_v4_peer(
            ControlGrant {
                actors: vec![eid(0)],
            },
            full_grants(),
            v3_facts(),
            PauseRights::default(),
            0,
        )
        .expect("binds");
    ack_all(&mut host, peer);
    let stage = stage_for(&host, peer, vec![(5, vec![1u8; 100]), (6, vec![2u8; 40])]);
    commit(&mut host, peer, stage);
    {
        let session = host.sessions.get(&peer).expect("bound");
        let v3 = session.v3.as_ref().expect("v3");
        let outbox: Vec<(Option<u64>, usize)> = v3
            .outbox
            .iter()
            .map(|entry| (entry.event_seq, entry.bytes.len()))
            .collect();
        assert_eq!(outbox, vec![(None, 3), (Some(5), 100), (Some(6), 40)]);
        assert_eq!(session.next_event_seq, 7);
        let throttle = v3.throttle.as_ref().expect("a staging restarts it");
        assert_eq!((throttle.frames(), throttle.bytes()), (2, 140));
    }
    // The v3 shape: one delta gives one frame and its length.
    let (mut host, peer) = drained_v3_host();
    let stage = stage_for(&host, peer, vec![(5, vec![3u8; 100])]);
    commit(&mut host, peer, stage);
    let session = host.sessions.get(&peer).expect("bound");
    let v3 = session.v3.as_ref().expect("v3");
    let outbox: Vec<(Option<u64>, usize)> = v3
        .outbox
        .iter()
        .map(|entry| (entry.event_seq, entry.bytes.len()))
        .collect();
    assert_eq!(outbox, vec![(None, 3), (Some(5), 100)]);
    assert_eq!(session.next_event_seq, 6);
    let throttle = v3.throttle.as_ref().expect("a staging restarts it");
    assert_eq!((throttle.frames(), throttle.bytes()), (1, 100));
}

/// C-5 steps 1 and 4: a staging at a counter sentinel, or without ordinal
/// room for its whole plan, is `CounterExhausted` and changes nothing; one
/// ordinal inside the bound it commits.
#[test]
fn v3_staging_counters_are_checked_before_anything_changes() {
    let resync = |host: &Host, peer: PeerHandle| {
        transfer_v3::encode_up(&TransferUp::Resync {
            epoch: host.epoch(peer).expect("bound"),
            after: None,
            reason: crpg_net::protocol_transfer::ResyncReason::Overflow,
        })
        .expect("encodes")
    };
    // (a) the transfer-id sentinel.
    let (mut host, peer) = drained_v3_host();
    host.sessions.get_mut(&peer).expect("bound").next_transfer = u64::MAX;
    let before = staging_evidence(&host, peer);
    let bytes = resync(&host, peer);
    assert_eq!(
        host.ingest_transfer(peer, &bytes, 0),
        Err(HostError::CounterExhausted)
    );
    let mut narrow = full_grants();
    narrow.entities.pop();
    assert_eq!(
        host.set_grants(peer, narrow.clone()),
        Err(HostError::CounterExhausted)
    );
    assert_eq!(staging_evidence(&host, peer), before);
    host.sessions.get_mut(&peer).expect("bound").next_transfer = u64::MAX - 1;
    assert_eq!(
        host.set_grants(peer, narrow),
        Ok(GrantUpdate::SnapshotStaged)
    );
    let session = host.sessions.get(&peer).expect("bound");
    assert_eq!(session.next_transfer, u64::MAX);
    assert_eq!(session.in_flight, Some(u64::MAX - 1));

    // (b) ordinal room: transfer 1 is still in flight, so the plan is a
    // Cancel, a Begin, a Chunk and the host-facts delta: 4 entries.
    let (mut host, peer) = drained_v3_host();
    {
        let session = host.sessions.get_mut(&peer).expect("bound");
        session.next_ordinal = u64::MAX - 4;
        session.delivered = u64::MAX - 5;
    }
    let before = staging_evidence(&host, peer);
    let bytes = resync(&host, peer);
    assert_eq!(
        host.ingest_transfer(peer, &bytes, 0),
        Err(HostError::CounterExhausted)
    );
    assert_eq!(staging_evidence(&host, peer), before);
    {
        let session = host.sessions.get_mut(&peer).expect("bound");
        session.next_ordinal = u64::MAX - 5;
        session.delivered = u64::MAX - 6;
    }
    let bytes = resync(&host, peer);
    assert_eq!(
        host.ingest_transfer(peer, &bytes, 0),
        Ok(TransferDisposition::Resynced)
    );
    let session = host.sessions.get(&peer).expect("bound");
    assert_eq!(session.next_ordinal, u64::MAX - 1);
    let ordinals: Vec<u64> = session.log.iter().map(|frame| frame.ordinal).collect();
    assert_eq!(
        ordinals,
        vec![u64::MAX - 5, u64::MAX - 4, u64::MAX - 3, u64::MAX - 2]
    );
}

/// C-5, C-6: a v3 staging's delta takes the next `event_seq` when it is
/// built, so the delivery sequence stays gapless across stagings.
#[test]
fn v3_staging_takes_one_event_seq_per_plan() {
    let (mut host, peer) = drained_v3_host();
    assert_eq!(host.sessions.get(&peer).expect("bound").next_event_seq, 2);
    let mut narrow = full_grants();
    narrow.entities.pop();
    assert_eq!(
        host.set_grants(peer, narrow),
        Ok(GrantUpdate::SnapshotStaged)
    );
    assert_eq!(host.sessions.get(&peer).expect("bound").next_event_seq, 3);
    let entries = host.take_delivery_entries(peer).expect("bound");
    let delta = entries.last().expect("a delta");
    assert_eq!(delta.kind, DeliveryKind::Delta);
    let frame = crpg_net::codec_v3::decode_delta(&delta.bytes).expect("decodes");
    assert_eq!(frame.event_seq, 2);
    assert_eq!(frame.server_tick, 0);
}

/// D-9 (kept from T141c): v3 sessions take no part in `accepted_room`, so a
/// full v3 log never blocks admission, while an equally full v2 log does.
#[test]
fn accepted_room_skips_v3_sessions() {
    let fill = |host: &mut Host, peer: PeerHandle| {
        let session = host.sessions.get_mut(&peer).expect("bound");
        for index in 0..host.egress_caps.per_peer_frames {
            session.log.push_back(LoggedFrame {
                ordinal: 1_000 + index as u64,
                event_seq: None,
                bytes: vec![0],
            });
        }
    };
    let (mut host, peer) = drained_v3_host();
    fill(&mut host, peer);
    assert_eq!(host.accepted_room(), Ok(true));
    // Control: the same fill on a v2 session blocks.
    let v2 = host
        .bind_peer(all_actors(), full_grants(), 0)
        .expect("binds");
    assert_eq!(host.accepted_room(), Ok(true));
    fill(&mut host, v2);
    assert_eq!(host.accepted_room(), Ok(false));
}

/// A v2 peer's command reaches a v3 session only as a v3 page, never as v2
/// bytes, and a v2-format intent from a v3 session is refused as an
/// unsupported version with no frame, sequence or execution. T141c pinned
/// the interim "no page at all" rule here; T141d (D-6) replaced that half
/// with the page, whose ops `tests/host_v3_publish.rs` D1 pins.
#[test]
fn v3_sessions_are_not_served_v2_bytes() {
    let mut host = v2_host(false);
    let v = host
        .bind_peer(all_actors(), full_grants(), 0)
        .expect("binds");
    let p = host
        .bind_v3_peer(
            all_actors(),
            full_grants(),
            v3_facts(),
            PauseRights::default(),
            0,
        )
        .expect("binds");
    ack_all(&mut host, v);
    ack_all(&mut host, p);
    // E-2 and the T141c/T141d test rules: end the transfer first, so the throttle does not hold the page.
    host.sessions.get_mut(&p).expect("bound").in_flight = None;
    let bytes = intent(&host, v, 1, 1, IntentBody::EndTurn);
    assert_eq!(host.ingest(v, &bytes, 1), Ok(IngestDisposition::Staged));
    let summary = host.pump(1).expect("pump");
    assert_eq!(summary.applied, 1);
    assert_eq!(host.executions(), 1);
    assert!(!host.take_delivery(v).expect("bound").is_empty());
    // V's own frame is 43 bytes of the host's egress total; P's log holds
    // exactly one frame, a v3 delta that no v2 decoder reads.
    let before = staging_evidence(&host, p);
    assert_eq!(before.log.len(), 1);
    let (_, event_seq, page) = &before.log[0];
    assert_eq!(*event_seq, Some(2));
    assert!(crpg_net::codec_v3::decode_delta(page).is_ok());
    assert!(codec_v2::decode_delta(page).is_err());
    assert_eq!(before.egress_bytes, 43 + page.len());

    // The v3 session's own v2-format intent.
    let bytes = intent(&host, p, 1, 1, IntentBody::EndTurn);
    assert_eq!(host.ingest(p, &bytes, 2), Ok(IngestDisposition::Staged));
    let summary = host.pump(2).expect("pump");
    assert_eq!(summary.rejected, 1);
    assert_eq!(
        summary.results[0].status,
        ReceiptStatus::Rejected(RejectionCode::UnsupportedVersion)
    );
    assert_eq!(host.executions(), 1);
    assert_eq!(host.cached_status(p, 1), Ok(None));
    assert_eq!(staging_evidence(&host, p), before);
}
