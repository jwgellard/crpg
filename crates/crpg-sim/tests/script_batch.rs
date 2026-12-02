//! T168a: the checked script batch, `HistoryWorld::run_script` (Behaviour
//! B-1a, B-2a, B-3a; cases S1 to S5 of the contract).
//!
//! Notation (the contract's): `u(n)` is the ULID of 25 `0`s then the digit
//! `n`; `k(r)` is a continuation on graph `u(1)`, node `u(2)` with `remaining
//! = r`; `e(i)` is the entity of index `i`, generation 1. Every expected value
//! below is written by hand from the contract; none is read from a run.

#[allow(dead_code)]
mod support;

use crpg_core::{EntityId, Tick, Ulid};
use crpg_sim::{
    history_hash, EncounterMode, EntityMeta, HistoryEnvelope, HistoryError, HistoryEvent,
    HistoryWorld, InitiativeKey, NavRevision, OpenDialogue, ScriptContinuation, SimEvent,
    Transform, World, MAX_HISTORY_EVENTS,
};
use serde_json::json;
use support::Fixture;

fn u(n: u8) -> Ulid {
    format!("{}{n}", "0".repeat(25))
        .parse()
        .expect("26 characters of a valid ULID")
}

fn k(remaining: u64) -> ScriptContinuation {
    ScriptContinuation {
        graph: u(1),
        node: u(2),
        remaining,
    }
}

fn e(index: u32) -> EntityId {
    serde_json::from_value(json!({"index": index, "generation": 1})).unwrap()
}

fn bytes(history: &HistoryWorld) -> Vec<u8> {
    serde_json::to_vec(history).expect("the wrapper serializes")
}

/// Everything a refusal must leave as it found it.
fn state(history: &HistoryWorld) -> ([u8; 32], u64, u32, Vec<u8>) {
    (
        history_hash(history),
        history.last_sequence(),
        history.version(),
        bytes(history),
    )
}

/// Runs `script` and asserts it is `NotScriptChange` with nothing changed.
fn assert_refused<R>(history: &mut HistoryWorld, script: impl FnOnce(&mut World) -> R) {
    let before = state(history);
    let result = history.run_script(script);
    assert!(
        matches!(result, Err(HistoryError::NotScriptChange)),
        "the batch must be refused as NotScriptChange"
    );
    assert_eq!(state(history), before, "a refused batch changes nothing");
}

fn assert_same(h: &HistoryWorld, t: &HistoryWorld, step: &str) {
    assert_eq!(history_hash(h), history_hash(t), "history_hash at {step}");
    assert_eq!(
        h.read_after(0, 256).expect("reads"),
        t.read_after(0, 256).expect("reads"),
        "read_after at {step}"
    );
    assert_eq!(bytes(h), bytes(t), "wrapper bytes at {step}");
}

fn env(seq: u64, payload: HistoryEvent) -> HistoryEnvelope {
    HistoryEnvelope {
        tick: Tick::ZERO,
        seq,
        payload,
    }
}

/// A fresh wrapper holding one acknowledged plain entity `x`.
fn with_plain_entity() -> (HistoryWorld, EntityId) {
    let mut h = HistoryWorld::new(1);
    let x = h.spawn(EntityMeta {}).expect("spawns");
    h.acknowledge(h.last_sequence()).expect("acknowledges");
    (h, x)
}

#[test]
fn batches_equal_the_typed_methods() {
    let mut h = HistoryWorld::new(1);
    let mut t = HistoryWorld::new(1);
    assert_same(&h, &t, "start");

    // 1. set_quest_state, a fresh quest: `None`.
    let r = h.run_script(|w| w.set_quest_state(u(7), u(5)));
    assert_eq!(r.expect("commits"), None);
    assert_eq!(t.set_quest_state(u(7), u(5)).expect("commits"), None);
    assert_same(&h, &t, "set_quest_state");

    // 2. spawn_continuation: `e(0)`.
    let r = h.run_script(|w| w.spawn_continuation(k(3)));
    assert_eq!(r.expect("commits"), e(0));
    assert_eq!(t.spawn_continuation(k(3)).expect("commits"), e(0));
    assert_same(&h, &t, "spawn_continuation");

    // 3. set_continuation: the old record.
    let r = h.run_script(|w| w.set_continuation(e(0), k(1)));
    assert_eq!(r.expect("commits"), Ok(k(3)));
    assert_eq!(t.set_continuation(e(0), k(1)).expect("commits"), k(3));
    assert_same(&h, &t, "set_continuation");

    // 4. remove_quest: the old state.
    let r = h.run_script(|w| w.remove_quest(u(7)));
    assert_eq!(r.expect("commits"), Some(u(5)));
    assert_eq!(t.remove_quest(u(7)).expect("commits"), Some(u(5)));
    assert_same(&h, &t, "remove_quest");

    // 5. despawn of the holder: `true`.
    let r = h.run_script(|w| w.despawn(e(0)));
    assert!(r.expect("commits"));
    assert!(t.despawn(e(0)).expect("commits"));
    assert_same(&h, &t, "despawn");

    assert_eq!(
        h.read_after(0, 256).expect("reads"),
        vec![
            env(1, HistoryEvent::Spawned { entity: e(0) }),
            env(2, HistoryEvent::Despawned { entity: e(0) }),
        ]
    );
}

#[test]
fn non_script_changes_are_refused() {
    let mut h = HistoryWorld::new(1);
    let x = h.spawn(EntityMeta {}).expect("spawns");
    let y = h.spawn_continuation(k(0)).expect("spawns");

    assert_refused(&mut h, |w| w.spawn(EntityMeta {}));
    assert_refused(&mut h, |w| w.despawn(x));
    assert_refused(&mut h, crpg_sim::tick);
    assert_refused(&mut h, |w| {
        w.open_dialogue(
            x,
            OpenDialogue {
                dialogue: u(4),
                node: u(5),
            },
        )
        .expect("opens")
    });
    assert_refused(&mut h, |w| {
        let tick = w.tick();
        w.events_mut().push(tick, SimEvent::Died { entity: x });
    });
    // Forged holder payloads, each with no matching change.
    assert_refused(&mut h, |w| {
        let tick = w.tick();
        w.events_mut().push(tick, SimEvent::Spawned { entity: y });
    });
    assert_refused(&mut h, |w| {
        let tick = w.tick();
        w.events_mut().push(tick, SimEvent::Despawned { entity: y });
    });
    assert_refused(&mut h, |w| {
        let tick = w.tick();
        w.events_mut()
            .push(tick, SimEvent::Despawned { entity: e(77) });
    });
    // A real spawn followed by a second `Spawned` of the id it returned.
    assert_refused(&mut h, |w| {
        let id = w.spawn_continuation(k(1));
        let tick = w.tick();
        w.events_mut().push(tick, SimEvent::Spawned { entity: id });
    });

    // `Display` and `source` of the refusal.
    assert_eq!(
        HistoryError::NotScriptChange.to_string(),
        "NotScriptChange at history"
    );
    assert!(std::error::Error::source(&HistoryError::NotScriptChange).is_none());

    // Controls: a holder's despawn and a holder's spawn commit.
    assert!(matches!(h.run_script(|w| w.despawn(y)), Ok(true)));
    assert!(h.run_script(|w| w.spawn_continuation(k(1))).is_ok());
}

#[test]
fn every_compared_field_is_refused() {
    // Base `h`, with a plain entity `x`.
    let (mut h, x) = with_plain_entity();
    assert_refused(&mut h, |w| {
        w.transforms_mut().insert(x, Transform::default());
    }); // transforms
    assert_refused(&mut h, |w| w.timeline_mut().insert(InitiativeKey(99), x)); // timeline
    assert_refused(&mut h, |w| {
        w.rng_mut().stream("t168a").next_u64();
    }); // rng
    assert_refused(&mut h, crpg_sim::tick); // tick
    assert_refused(&mut h, |w| {
        w.bind_nav(NavRevision([7; 32]));
    }); // nav
    assert_refused(&mut h, |w| {
        w.open_dialogue(
            x,
            OpenDialogue {
                dialogue: u(4),
                node: u(5),
            },
        )
        .expect("opens");
    }); // dialogues

    // area: a world with no plain entity, replaced by one in an area.
    let mut fresh = HistoryWorld::new(1);
    assert_refused(&mut fresh, |w| {
        *w = World::new_in_area(1, u(9));
    });

    // Combat fields, on `E` (a turn-based encounter plus a plain entity).
    let (mut e_base, _) = Fixture::standard()
        .start_history(1, EncounterMode::TurnBased)
        .expect("the fixture starts");
    let _ = e_base.spawn(EntityMeta {}).expect("spawns");
    e_base
        .acknowledge(e_base.last_sequence())
        .expect("acknowledges");
    assert_refused(&mut e_base, |w| {
        assert!(crpg_sim::end_turn(w).is_some());
    }); // combat, timeline
    assert_refused(&mut e_base, |w| {
        crpg_sim::end_encounter(w).unwrap();
    }); // combat, combatants, creatures

    // `E`'s spec applied to `h`: combatants, combat, interners, timeline,
    // transforms and new non-holder entities.
    assert_refused(&mut h, |w| {
        Fixture::standard().with_spec(|spec| crpg_sim::start_encounter(w, spec).unwrap());
    });
}

#[test]
fn no_change_is_byte_identical() {
    let mut h = HistoryWorld::new(1);
    h.spawn_continuation(k(2)).expect("spawns");
    h.acknowledge(h.last_sequence()).expect("acknowledges");
    let before = state(&h);
    assert_eq!(h.run_script(|_| 5).expect("commits"), 5);
    assert_eq!(state(&h), before);
}

#[test]
fn refused_commits_change_nothing() {
    let mut h = HistoryWorld::new(1);
    for _ in 0..MAX_HISTORY_EVENTS {
        h.spawn(EntityMeta {}).expect("spawns");
    }
    let before = state(&h);
    let result = h.run_script(|w| w.spawn_continuation(k(1)));
    assert!(matches!(result, Err(HistoryError::EventLimit)));
    assert_eq!(state(&h), before);

    // Control: zero events fit even in a full journal.
    let result = h.run_script(|w| w.set_quest_state(u(7), u(5)));
    assert!(matches!(result, Ok(None)));
}
