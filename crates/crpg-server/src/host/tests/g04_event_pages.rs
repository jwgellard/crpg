//! T168b event pages: reservations, a refused pass, `Send` (F0d-1).

use super::*;

// -- T168b event pages: reservations, a refused pass, `Send` ------------

/// The `Q` (entry `S`, move to `D`) the page tests run against.
fn pages_quest() -> serde_json::Value {
    let u = |n: u128| crpg_core::Ulid::from_u128(n).to_string();
    serde_json::json!([{
        "id": u(70),
        "slug": "main",
        "name": "fixture.quest-main",
        "entry": u(71),
        "states": [
            {
                "id": u(71),
                "name": "fixture.quest-main-started",
                "terminal": false,
                "on_enter": [],
                "transitions": [{"target": u(72)}],
            },
            {
                "id": u(72),
                "name": "fixture.quest-main-completed",
                "terminal": true,
                "on_enter": [],
                "transitions": [],
            },
        ],
    }])
}

/// `G2` of H3: `Death{Placement u(633)}` → `wait 3` → `set(Q, D)`.
fn pages_g2() -> serde_json::Value {
    let u = |n: u128| crpg_core::Ulid::from_u128(n).to_string();
    serde_json::json!([{
        "id": u(2),
        "slug": "page-2",
        "name": "fixture.page-2",
        "entry": {"kind": "death", "subject": {"kind": "placement", "target": u(633)}},
        "start": u(101),
        "nodes": [
            {"id": u(101), "body": {"kind": "wait", "ticks": 3}},
            {"id": u(102), "body": {"kind": "action", "call": {
                "action_id": "quest.set",
                "args": {
                    "quest": {"type": "object_ref", "value": u(70)},
                    "state": {"type": "object_ref", "value": u(72)},
                },
            }}},
        ],
        "edges": [{"from": u(101), "port": {"kind": "next"}, "to": u(102)}],
        "locals": [],
    }])
}

fn pages_interpreter(graphs: serde_json::Value) -> crpg_script::Interpreter {
    let pages = serde_json::from_value(graphs).expect("pages parse");
    let quests: Vec<_> = serde_json::from_value(pages_quest()).expect("quests parse");
    let facts = vec![crpg_script::PlacementFacts {
        placement: crpg_core::Ulid::from_u128(633),
        prefab: crpg_core::Ulid::from_u128(641),
        tags: Vec::new(),
    }];
    crpg_script::Interpreter::new(
        pages,
        &quests,
        crpg_script::SubjectIndex::new(facts).expect("distinct placements"),
        crpg_script::PageVocabulary::builtin(),
    )
    .expect("the pages compile")
}

/// B-6: a bound tick reserves a record, and a bound command reserves room
/// for two; an unbound host is unchanged.
#[test]
fn bound_ticks_and_commands_reserve_the_pass_record() {
    // A bound turn-based tick needs room; an unbound one does not.
    let mut unbound = v2_host(false);
    unbound.capture_bytes = MAX_CAPTURE_BYTES;
    assert_eq!(unbound.tick(), Ok(()));
    assert_eq!(unbound.server_tick(), 1);

    let mut bound = v2_host(false);
    bound
        .bind_event_pages(pages_interpreter(pages_g2()), crpg_script::Limits::DEFAULT)
        .expect("binds");
    bound.capture_bytes = MAX_CAPTURE_BYTES;
    let hash = bound.authority_hash();
    assert_eq!(bound.tick(), Err(HostError::CaptureFull));
    assert_eq!(bound.server_tick(), 0);
    assert_eq!(bound.authority_hash(), hash);

    // Bytes: an unbound command needs one record, a bound one two.
    let mut unbound = v2_host(false);
    unbound.capture_bytes = MAX_CAPTURE_BYTES - MAX_CAPTURE_RECORD_BYTES;
    assert_eq!(unbound.accepted_room(), Ok(true));
    let mut bound = v2_host(false);
    bound
        .bind_event_pages(pages_interpreter(pages_g2()), crpg_script::Limits::DEFAULT)
        .expect("binds");
    bound.capture_bytes = MAX_CAPTURE_BYTES - MAX_CAPTURE_RECORD_BYTES;
    assert_eq!(bound.accepted_room(), Ok(false));
    bound.capture_bytes = MAX_CAPTURE_BYTES - MAX_CAPTURE_RECORD_BYTES - MAX_HOST_RECORD_BYTES;
    assert_eq!(bound.accepted_room(), Ok(true));

    // Entries: the same one-record versus two-record difference.
    let filler = CaptureEntry::Host(HostRecord {
        capture_seq: 1,
        op: HostOp::Tick,
        history_start: 4,
        history_end: 5,
        processed_tick: 0,
        events: vec![round_started(5)],
    });
    let mut unbound = v2_host(false);
    for _ in 0..MAX_CAPTURE_RECORDS - 1 {
        unbound.captures.push_back(filler.clone());
    }
    assert_eq!(unbound.accepted_room(), Ok(true));
    let mut bound = v2_host(false);
    bound
        .bind_event_pages(pages_interpreter(pages_g2()), crpg_script::Limits::DEFAULT)
        .expect("binds");
    for _ in 0..MAX_CAPTURE_RECORDS - 1 {
        bound.captures.push_back(filler.clone());
    }
    assert_eq!(bound.accepted_room(), Ok(false));
    bound.captures.pop_back();
    assert_eq!(bound.accepted_room(), Ok(true));
}

/// B-3: a pass the history refuses is an invariant after the tail, with
/// nothing committed and no run kept.
#[test]
fn a_refused_pass_is_an_invariant() {
    let mut host = v2_host(false);
    host.bind_event_pages(pages_interpreter(pages_g2()), crpg_script::Limits::DEFAULT)
        .expect("binds");
    let holder = host
        .with_area(|history| {
            history.spawn_continuation(crpg_sim::ScriptContinuation {
                graph: crpg_core::Ulid::from_u128(2),
                node: crpg_core::Ulid::from_u128(101),
                remaining: 0,
            })
        })
        .expect("fits the journal");
    for _ in 1..MAX_HISTORY_EVENTS {
        host.with_area(|history| history.spawn(crpg_sim::EntityMeta::default()))
            .expect("fits the journal");
    }
    assert_eq!(host.held().pending_len(), MAX_HISTORY_EVENTS);
    assert_eq!(
        host.tick(),
        Err(HostError::Invariant("page pass refused by the history"))
    );
    assert_eq!(host.server_tick(), 1);
    assert_eq!(
        host.held()
            .world()
            .continuations()
            .get(holder)
            .copied()
            .map(|record| record.remaining),
        Some(0),
        "the due holder is unchanged"
    );
    assert_eq!(host.quest_state(crpg_core::Ulid::from_u128(70)), None);
    assert_eq!(host.take_page_runs(), vec![]);
}

/// `Host` stays `Send` with its binding (T168 Interface).
#[test]
fn a_bound_host_is_send() {
    fn is_send<T: Send>() {}
    is_send::<Host>();
}

pub(super) fn timer_settings(ms: Option<u32>) -> HostSettings {
    HostSettings {
        turn_timer_ms: ms,
        ..HostSettings::multiplayer()
    }
}

/// The timer epoch counts arm, disarm, freeze and resume of an armed
/// timer only (B-9): pausing or unpausing with none armed, an unchanged
/// setting and a repeated pause or unpause change nothing.
#[test]
fn timer_epoch_counts_arm_disarm_freeze_and_resume() {
    let mut host = v2_host(false);
    assert_eq!(host.timer_epoch(), 0);
    // No timer armed: pause and unpause leave the epoch alone.
    host.pause(1).expect("pauses");
    host.unpause(1).expect("unpauses");
    assert_eq!(host.timer_epoch(), 0);
    // Arm.
    host.set_settings(timer_settings(Some(1000)), 2)
        .expect("sets");
    assert_eq!(host.timer_epoch(), 1);
    // The same setting again: unchanged.
    host.set_settings(timer_settings(Some(1000)), 3)
        .expect("sets");
    assert_eq!(host.timer_epoch(), 1);
    // Freeze, a repeated pause (no-op), resume, a repeated unpause.
    host.pause(4).expect("pauses");
    assert_eq!(host.timer_epoch(), 2);
    host.pause(5).expect("pauses");
    assert_eq!(host.timer_epoch(), 2);
    host.unpause(6).expect("unpauses");
    assert_eq!(host.timer_epoch(), 3);
    host.unpause(7).expect("unpauses");
    assert_eq!(host.timer_epoch(), 3);
    // A changed length disarms and re-arms: two events.
    host.set_settings(timer_settings(Some(2000)), 8)
        .expect("sets");
    assert_eq!(host.timer_epoch(), 5);
    // A new head re-arms: a host action ends A's turn (the old timer is
    // replaced, one event).
    host.host_action(&CombatAction::EndTurn { actor: eid(0) })
        .expect("ends the turn");
    assert_eq!(host.timer_epoch(), 6);
    // Off disarms (one event); off again changes nothing.
    host.set_settings(timer_settings(None), 9).expect("sets");
    assert_eq!(host.timer_epoch(), 7);
    host.set_settings(timer_settings(None), 10).expect("sets");
    assert_eq!(host.timer_epoch(), 7);
}

/// B-8, "any other `Err` disarms": an expiry whose `EndTurn` the sim
/// refuses (here, a stale armed head, unreachable through the public API
/// because observation keeps the key current) disarms the timer, is not
/// returned, changes nothing else, and the tick still runs. The tick's
/// own tail then observes the real head and arms a fresh timer (B-7: no
/// timer armed), from this call's time. The control is the same expiry
/// with the right head.
#[test]
fn timer_expiry_with_a_refused_end_turn_disarms() {
    let stale = |head: EntityId| {
        let mut host = v2_host(false);
        host.set_settings(timer_settings(Some(1000)), 0)
            .expect("sets");
        host.timer.as_mut().expect("armed").head = head;
        host
    };

    let mut host = stale(eid(2));
    let hash = host.authority_hash();
    let epoch = host.timer_epoch();
    assert_eq!(
        host.advance(1000),
        Ok(AdvanceReport {
            ticked: true,
            timer_ended_turn: None,
            paused: None,
        })
    );
    // Disarm, then the tick's observation arms for the real head (A).
    assert_eq!(host.timer_epoch(), epoch + 2);
    assert_eq!(host.timer.map(|timer| timer.head), Some(eid(0)));
    assert_eq!(host.turn_timer_remaining_ms(), Some(1000));
    assert_eq!(host.last_capture(), 0);
    assert_eq!(host.held().last_sequence(), 4);
    assert_eq!(host.server_tick(), 1);
    assert_ne!(host.authority_hash(), hash, "the tick ran");
    // The fresh timer is not due until 2000.
    assert_eq!(host.advance(1999).map(|r| r.timer_ended_turn), Ok(None));
    assert_eq!(
        host.advance(2000).map(|r| r.timer_ended_turn),
        Ok(Some(eid(0)))
    );

    let mut host = stale(eid(0));
    assert_eq!(
        host.advance(1000),
        Ok(AdvanceReport {
            ticked: true,
            timer_ended_turn: Some(eid(0)),
            paused: None,
        })
    );
    assert_eq!(host.last_capture(), 1);
    assert_eq!(host.turn_timer_remaining_ms(), Some(1000));
}
