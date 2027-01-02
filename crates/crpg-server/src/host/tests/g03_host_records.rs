//! T141s host records: the tail's private seams (S7) and bounds (F0d-1).

use super::*;

// -- T141s host records: the tail's private seams (S7) and bounds -------

/// `TB3` (`real_time: false`) or `RT3` saved-game JSON, as in
/// `tests/host_records.rs`.
pub(super) fn host_fixture_value(real_time: bool) -> serde_json::Value {
    let mut value: serde_json::Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/three_combatants.json"
    ))
    .expect("fixture parses");
    if real_time {
        value["version"] = serde_json::json!(2);
        value["world"]["combat"]["clock"] = serde_json::json!({"round_ticks": 4, "elapsed": 0});
        value["world"]["combat"]["mode"] = serde_json::json!("real_time");
        value["world"]["combat"]["active"] = serde_json::Value::Null;
        for entry in value["world"]["timeline"].as_array_mut().expect("timeline") {
            entry[0] = serde_json::json!(0);
        }
    }
    value
}

pub(super) fn v2_host(real_time: bool) -> Host {
    let mut history: HistoryWorld =
        serde_json::from_value(host_fixture_value(real_time)).expect("fixture loads");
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

pub(super) fn all_actors() -> ControlGrant {
    ControlGrant {
        actors: vec![eid(0), eid(1), eid(2)],
    }
}

pub(super) fn intent(
    host: &Host,
    peer: PeerHandle,
    seq: u64,
    actor: u64,
    body: IntentBody,
) -> Vec<u8> {
    codec_v2::encode_intent(&IntentFrame {
        epoch: host.epoch(peer).expect("bound"),
        lane: LANE_COMBAT,
        seq,
        observed_tick: host.server_tick(),
        actor: net(actor),
        body,
    })
    .expect("encodes")
}

/// `RT3` with `V` bound and A's standing order (A strikes B) set through
/// a real command: entry 1, history `(4, 4]`.
fn rt3_with_order() -> (Host, PeerHandle) {
    let mut host = v2_host(true);
    let peer = host
        .bind_peer(all_actors(), full_grants(), 0)
        .expect("binds");
    let bytes = intent(
        &host,
        peer,
        1,
        1,
        IntentBody::DeclareAction {
            ability: Ulid::from_u128(603),
            target: net(2),
        },
    );
    assert_eq!(
        host.ingest(peer, &bytes, 100),
        Ok(IngestDisposition::Staged)
    );
    let summary = host.pump(100).expect("pumps");
    assert_eq!(summary.results[0].status, ReceiptStatus::Applied);
    assert_eq!(host.last_capture(), 1);
    (host, peer)
}

pub(super) fn round_started(seq: u64) -> HistoryEnvelope {
    serde_json::from_value(serde_json::json!({
        "tick": 0,
        "seq": seq,
        "payload": {"type": "round_started", "value": {"round": 1}}
    }))
    .expect("envelope parses")
}

pub(super) const RECORD_BOUND: HostError = HostError::Invariant("host record exceeds its bound");

#[test]
fn tail_acknowledges_even_when_the_record_fails() {
    let (mut host, _peer) = rt3_with_order();
    host.with_area(|history| history.tick())
        .expect("the sim commits the tick");
    assert_eq!(host.held().last_sequence(), 5);
    assert_eq!(host.held().pending_len(), 1);
    let bytes = host.capture_bytes;
    assert_eq!(
        host.finish_host_op(HostOp::Tick, 4, Err(RECORD_BOUND)),
        Err(RECORD_BOUND)
    );
    assert_eq!(host.held().acknowledged(), 5);
    assert_eq!(host.held().pending_len(), 0);
    assert_eq!(host.last_capture(), 1);
    assert_eq!(host.captures.len(), 1);
    assert_eq!(host.capture_bytes, bytes);
    assert_eq!(host.capture_lens.len(), 1);

    // Control: the same state with a built record appends and acknowledges.
    let (mut host, _peer) = rt3_with_order();
    host.with_area(|history| history.tick())
        .expect("the sim commits the tick");
    let record = host.read_host_record(HostOp::Tick, 4, 5);
    let built = record.clone().expect("builds");
    assert_eq!(host.finish_host_op(HostOp::Tick, 4, record), Ok(()));
    assert_eq!(host.held().acknowledged(), 5);
    assert_eq!(host.last_capture(), 2);
    assert_eq!(
        host.captures.back(),
        Some(&CaptureEntry::Host(built.clone()))
    );
    assert_eq!(built.capture_seq, 2);
    assert_eq!(built.processed_tick, 1);
    assert_eq!((built.history_start, built.history_end), (4, 5));
    assert_eq!(built.events.len(), 1);
    assert_eq!(host.capture_bytes, host.capture_lens.iter().sum::<usize>());
}

#[test]
fn build_host_record_applies_the_production_bounds() {
    let one = vec![round_started(5)];
    let record = build_host_record(2, HostOp::Tick, 4, 5, 1, one.clone()).expect("builds");
    assert_eq!(
        record,
        HostRecord {
            capture_seq: 2,
            op: HostOp::Tick,
            history_start: 4,
            history_end: 5,
            processed_tick: 1,
            events: one,
        }
    );
    let many = |count: u64| -> Vec<HistoryEnvelope> { (1..=count).map(round_started).collect() };
    let at_bound = build_host_record(2, HostOp::Action, 0, 4096, 1, many(4096));
    assert_eq!(at_bound.expect("4,096 events build").events.len(), 4096);
    assert_eq!(
        build_host_record(2, HostOp::Action, 0, 4097, 1, many(4097)),
        Err(RECORD_BOUND)
    );
    // An empty range, a width that disagrees with the events, and a gap
    // in the envelope sequences are each over the bound.
    assert_eq!(
        build_host_record(2, HostOp::Tick, 5, 5, 1, Vec::new()),
        Err(RECORD_BOUND)
    );
    assert_eq!(
        build_host_record(2, HostOp::Tick, 4, 6, 1, vec![round_started(5)]),
        Err(RECORD_BOUND)
    );
    assert_eq!(
        build_host_record(2, HostOp::Tick, 4, 5, 1, vec![round_started(6)]),
        Err(RECORD_BOUND)
    );
}

/// A peer command that journals more events than the real-time bound
/// (four) is `Invariant`, and the sim acknowledgement still runs; four is
/// the bound and is captured (A-1).
#[test]
fn command_tail_acknowledges_even_when_the_record_fails() {
    for (turns, accepted) in [(5usize, false), (4, true)] {
        let mut host = v2_host(false);
        let peer = host
            .bind_peer(all_actors(), full_grants(), 0)
            .expect("binds");
        for index in 0..turns {
            host.with_area(|history| {
                history.perform_action(&CombatAction::EndTurn {
                    actor: eid((index % 3) as u32),
                })
            })
            .expect("the sim accepts the turn");
        }
        let after = host.held().last_sequence();
        assert_eq!(after, 4 + turns as u64);
        let frame = IntentFrame {
            epoch: host.epoch(peer).expect("bound"),
            lane: LANE_COMBAT,
            seq: 1,
            observed_tick: 0,
            actor: net(1),
            body: IntentBody::EndTurn,
        };
        let result = host.commit_accepted(
            peer,
            &frame,
            Vec::new(),
            &Accepted::Combat {
                actor: eid(0),
                target: None,
                outcome: None,
            },
            4,
        );
        assert_eq!(host.held().acknowledged(), after, "{turns} events");
        assert_eq!(host.held().pending_len(), 0);
        if accepted {
            assert_eq!(result, Ok(()));
            assert_eq!(host.executions(), 1);
            assert_eq!(host.last_capture(), 1);
            let CaptureEntry::Command(record) = &host.captures[0] else {
                panic!("a command entry");
            };
            assert_eq!(record.events.len(), 4);
        } else {
            assert_eq!(
                result,
                Err(HostError::Invariant("command produced too many events"))
            );
            assert_eq!(host.executions(), 0);
            assert_eq!(host.last_capture(), 0);
            assert!(host.captures.is_empty());
            assert_eq!(host.capture_bytes, 0);
        }
    }
}

#[test]
fn host_record_reservation_bounds() {
    let mut host = v2_host(true);
    // Bytes: room for exactly one worst-case host record is room.
    host.capture_bytes = MAX_CAPTURE_BYTES - MAX_HOST_RECORD_BYTES;
    assert_eq!(host.reserve_host_record(), Ok(()));
    host.capture_bytes += 1;
    assert_eq!(host.reserve_host_record(), Err(HostError::CaptureFull));
    // A real-time tick is refused and changes nothing; a turn-based tick
    // reserves nothing.
    let hash = host.authority_hash();
    assert_eq!(host.tick(), Err(HostError::CaptureFull));
    assert_eq!(host.server_tick(), 0);
    assert_eq!(host.authority_hash(), hash);
    let mut tb = v2_host(false);
    tb.capture_bytes = MAX_CAPTURE_BYTES;
    assert_eq!(tb.tick(), Ok(()));
    assert_eq!(tb.server_tick(), 1);
    // Entries: the count at the bound is full, one below is room.
    let mut host = v2_host(true);
    let filler = CaptureEntry::Host(HostRecord {
        capture_seq: 1,
        op: HostOp::Tick,
        history_start: 4,
        history_end: 5,
        processed_tick: 0,
        events: vec![round_started(5)],
    });
    for _ in 0..MAX_CAPTURE_RECORDS - 1 {
        host.captures.push_back(filler.clone());
    }
    assert_eq!(host.reserve_host_record(), Ok(()));
    host.captures.push_back(filler);
    assert_eq!(host.reserve_host_record(), Err(HostError::CaptureFull));
    // The counter sentinel.
    let mut host = v2_host(true);
    host.last_capture = u64::MAX - 2;
    assert_eq!(host.reserve_host_record(), Ok(()));
    host.last_capture = u64::MAX - 1;
    assert_eq!(host.reserve_host_record(), Err(HostError::CounterExhausted));
}

/// A tick the history caps refuse commits nothing and is `Invariant`.
#[test]
fn tick_refused_by_the_history_caps_changes_nothing() {
    for (spawns, refused) in [(MAX_HISTORY_EVENTS, true), (MAX_HISTORY_EVENTS - 1, false)] {
        let (mut host, _peer) = rt3_with_order();
        for _ in 0..spawns {
            host.with_area(|history| history.spawn(crpg_sim::EntityMeta::default()))
                .expect("fits the journal");
        }
        let hash = host.authority_hash();
        let last = host.last_capture();
        let result = host.tick();
        if refused {
            assert_eq!(
                result,
                Err(HostError::Invariant("tick refused by the history caps"))
            );
            assert_eq!(host.server_tick(), 0);
            assert_eq!(host.authority_hash(), hash);
            assert_eq!(host.last_capture(), last);
            assert_eq!(host.held().pending_len(), spawns);
        } else {
            assert_eq!(result, Ok(()));
            assert_eq!(host.server_tick(), 1);
            assert_eq!(host.last_capture(), last + 1);
            assert_eq!(host.held().pending_len(), 0);
        }
    }
}

/// A host action the history caps refuse after validation commits nothing
/// and is `Invariant`; one event below the cap is accepted (A-2 step 4).
#[test]
fn host_action_refused_by_the_history_caps_changes_nothing() {
    for (spawns, refused) in [(MAX_HISTORY_EVENTS, true), (MAX_HISTORY_EVENTS - 1, false)] {
        let mut host = v2_host(false);
        for _ in 0..spawns {
            host.with_area(|history| history.spawn(crpg_sim::EntityMeta::default()))
                .expect("fits the journal");
        }
        let hash = host.authority_hash();
        let result = host.host_action(&CombatAction::EndTurn { actor: eid(0) });
        if refused {
            assert_eq!(
                result,
                Err(HostError::Invariant("history refused a host operation"))
            );
            assert_eq!(host.authority_hash(), hash);
            assert_eq!(host.last_capture(), 0);
            assert!(host.captures.is_empty());
            assert_eq!(host.held().pending_len(), spawns);
        } else {
            assert_eq!(result, Ok(None));
            assert_ne!(host.authority_hash(), hash);
            assert_eq!(host.last_capture(), 1);
            assert_eq!(host.held().pending_len(), 0);
            assert_eq!(host.held().acknowledged(), host.held().last_sequence());
        }
        assert_eq!(host.executions(), 0);
        assert_eq!(host.last_combat_error(), None);
    }
}

/// One ledger for both entry kinds: the byte total is the sum of the
/// entries' compact lengths, and acknowledging retires both kinds.
#[test]
fn capture_ledger_counts_both_entry_kinds() {
    let (mut host, _peer) = rt3_with_order();
    host.tick().expect("ticks");
    assert_eq!(host.captures.len(), 2);
    let lengths: Vec<usize> = host.captures.iter().map(CaptureEntry::json_len).collect();
    assert_eq!(
        host.capture_lens.iter().copied().collect::<Vec<_>>(),
        lengths
    );
    assert_eq!(host.capture_bytes, lengths.iter().sum::<usize>());
    let CaptureEntry::Host(record) = &host.captures[1] else {
        panic!("the tick's record");
    };
    assert_eq!(
        lengths[1],
        serde_json::to_vec(record).expect("encodes").len()
    );
    host.acknowledge_captures(2).expect("acks");
    assert_eq!(host.capture_bytes, 0);
    assert!(host.captures.is_empty());
    assert!(host.capture_lens.is_empty());
    assert_eq!(host.capture_acknowledged(), 2);
    assert_eq!(host.last_capture(), 2);
}

#[test]
fn capture_full_displays_and_has_no_source() {
    assert_eq!(
        HostError::CaptureFull.to_string(),
        "CaptureFull at host/admission"
    );
    assert!(std::error::Error::source(&HostError::CaptureFull).is_none());
}

/// A peer command reserves history room for four events (S-7).
#[test]
fn accepted_room_reserves_four_history_events() {
    let mut host = v2_host(false);
    for _ in 0..MAX_HISTORY_EVENTS - MAX_NEW_EVENTS_PER_COMMAND_RT {
        host.with_area(|history| history.spawn(crpg_sim::EntityMeta::default()))
            .expect("fits the journal");
    }
    assert_eq!(host.held().pending_len(), 4092);
    assert_eq!(host.accepted_room(), Ok(true));
    host.with_area(|history| history.spawn(crpg_sim::EntityMeta::default()))
        .expect("fits the journal");
    assert_eq!(host.held().pending_len(), 4093);
    assert_eq!(host.accepted_room(), Ok(false));
}
