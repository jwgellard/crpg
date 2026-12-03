//! Two-keys contract tests for T168a: `HistoryWorld::run_script`.
//!
//! Written from `tasks/T168.md` §Behaviour "T168a" (B-1a, B-2a, B-3a) and the
//! T168a rows of §Errors alone. Each test names the behaviour item it proves.
//! The implementer's own suite is `script_batch.rs`; this file shares only the
//! fixture module.

#[allow(dead_code)]
mod support;

use crpg_core::{EntityId, Tick, Ulid};
use crpg_sim::{
    end_encounter, end_turn, history_hash, tick, EncounterMode, EntityMeta, HistoryEnvelope,
    HistoryError, HistoryEvent, HistoryWorld, InitiativeKey, NavRevision, OpenDialogue,
    ScriptContinuation, SimEvent, Transform, World, MAX_HISTORY_EVENTS, MAX_HISTORY_PAGE,
};

use support::Fixture;

/// A canonical ULID for fixture identities.
fn u(value: u128) -> Ulid {
    Ulid::from_u128(value)
}

/// The contract's `k(r)` fixture continuation.
fn k(remaining: u64) -> ScriptContinuation {
    ScriptContinuation {
        graph: u(1),
        node: u(2),
        remaining,
    }
}

/// The four wrapper observables a refusal must leave unchanged (B-1a, B-2a).
#[derive(Debug, PartialEq, Eq)]
struct Snapshot {
    bytes: Vec<u8>,
    hash: [u8; 32],
    last_sequence: u64,
    version: u32,
}

fn snapshot(history: &HistoryWorld) -> Snapshot {
    Snapshot {
        bytes: serde_json::to_vec(history).expect("the wrapper serializes"),
        hash: history_hash(history),
        last_sequence: history.last_sequence(),
        version: history.version(),
    }
}

/// Runs one batch that must be refused and proves the wrapper is unchanged.
fn assert_refused(history: &mut HistoryWorld, mutate: impl FnOnce(&mut World)) {
    let before = snapshot(history);
    let error = history
        .run_script(mutate)
        .expect_err("the batch must be refused");
    assert_eq!(error, HistoryError::NotScriptChange);
    assert_eq!(
        snapshot(history),
        before,
        "a refused batch must change nothing"
    );
}

/// A wrapper at tick zero holding one plain entity and one holder.
fn plain_base() -> (HistoryWorld, EntityId, EntityId) {
    let mut history = HistoryWorld::new(1);
    let plain = history.spawn(EntityMeta {}).expect("a plain entity");
    let holder = history
        .spawn_continuation(k(0))
        .expect("a continuation holder");
    (history, plain, holder)
}

/// B-3a: the wrapper driven by `run_script` equals the one driven by the typed
/// method, in bytes, hash and journal.
fn assert_twins(history: &HistoryWorld, typed: &HistoryWorld) {
    assert_eq!(snapshot(history), snapshot(typed), "wrapper bytes and hash");
    assert_eq!(
        history
            .read_after(0, MAX_HISTORY_PAGE)
            .expect("the journal is readable"),
        typed
            .read_after(0, MAX_HISTORY_PAGE)
            .expect("the journal is readable"),
        "the journals must match"
    );
}

/// B-1a: holder changes are journaled once each, in drain order, at the
/// world's tick; the batch is one commit; the closure's value comes back.
#[test]
fn batch_journals_holders_in_drain_order_at_the_world_tick() {
    let mut history = HistoryWorld::new(1);
    let old = history
        .spawn_continuation(k(0))
        .expect("the first holder spawns");
    assert_eq!(history.last_sequence(), 1);

    for _ in 0..5 {
        history.tick().expect("the tick commits");
    }
    assert_eq!(history.world().tick(), Tick::new(5));

    let value = history
        .run_script(|w| {
            let first = w.spawn_continuation(k(4));
            assert!(w.despawn(old), "the old holder is live");
            let second = w.spawn_continuation(k(5));
            assert_eq!(w.set_quest_state(u(7), u(5)), None);
            (first, second, "returned unchanged".to_owned())
        })
        .expect("a script-only batch is accepted");

    let (first, second, returned) = value;
    assert_eq!(returned, "returned unchanged");
    assert_eq!(history.world().quest_state(u(7)), Some(u(5)));
    assert!(history.world().continuations().contains(first));
    assert!(history.world().continuations().contains(second));
    assert!(!history.world().contains(old));
    assert_eq!(history.last_sequence(), 4, "one commit, four envelopes");

    // Drain order (push order at one tick), not grouped by payload kind and
    // not sorted by id: Spawned first, Despawned old, Spawned second.
    assert_eq!(
        history
            .read_after(0, MAX_HISTORY_PAGE)
            .expect("the journal is readable"),
        vec![
            HistoryEnvelope {
                tick: Tick::new(0),
                seq: 1,
                payload: HistoryEvent::Spawned { entity: old },
            },
            HistoryEnvelope {
                tick: Tick::new(5),
                seq: 2,
                payload: HistoryEvent::Spawned { entity: first },
            },
            HistoryEnvelope {
                tick: Tick::new(5),
                seq: 3,
                payload: HistoryEvent::Despawned { entity: old },
            },
            HistoryEnvelope {
                tick: Tick::new(5),
                seq: 4,
                payload: HistoryEvent::Spawned { entity: second },
            },
        ]
    );
}

/// B-1a: a script-state-only batch with no holder change commits its state and
/// journals no envelope (the "one journaled operation" may be empty).
#[test]
fn zero_event_batch_commits_script_state_with_no_envelope() {
    let mut history = HistoryWorld::new(1);
    history.spawn_continuation(k(0)).expect("a holder spawns");
    let sequence = history.last_sequence();
    let hash = history_hash(&history);

    assert_eq!(
        history
            .run_script(|w| w.set_quest_state(u(7), u(5)))
            .expect("the quest change is accepted"),
        None
    );
    assert_eq!(history.last_sequence(), sequence);
    assert_eq!(history.version(), 1);
    assert_eq!(history.world().quest_state(u(7)), Some(u(5)));
    assert_ne!(history_hash(&history), hash, "the new state is committed");
}

/// B-1a: any drained payload other than `Spawned`/`Despawned` is a refusal.
#[test]
fn refuses_drained_payloads_that_are_not_holder_events() {
    let (mut history, plain, holder) = plain_base();

    assert_refused(&mut history, |w| {
        let now = w.tick();
        w.events_mut().push(now, SimEvent::Died { entity: holder });
    });
    assert_refused(&mut history, |w| {
        let now = w.tick();
        w.events_mut().push(now, SimEvent::Died { entity: plain });
    });
}

/// B-1a: a forged or duplicated holder event is refused, and so is a forged
/// despawn of an id that is live in neither world.
#[test]
fn refuses_forged_duplicated_and_absent_holder_events() {
    // A `Spawned` for a holder the batch never created.
    let (mut history, _plain, holder) = plain_base();
    assert_refused(&mut history, |w| {
        let now = w.tick();
        w.events_mut()
            .push(now, SimEvent::Spawned { entity: holder });
    });

    // A `Despawned` for a holder that is still live.
    assert_refused(&mut history, |w| {
        let now = w.tick();
        w.events_mut()
            .push(now, SimEvent::Despawned { entity: holder });
    });

    // A genuine spawn plus a second `Spawned` of the same id.
    assert_refused(&mut history, |w| {
        let id = w.spawn_continuation(k(1));
        let now = w.tick();
        w.events_mut().push(now, SimEvent::Spawned { entity: id });
    });

    // A genuine despawn plus a second `Despawned` of the same id.
    assert_refused(&mut history, |w| {
        assert!(w.despawn(holder));
        let now = w.tick();
        w.events_mut()
            .push(now, SimEvent::Despawned { entity: holder });
    });

    // A forged `Despawned` of an id live in neither world.
    let mut history = HistoryWorld::new(1);
    let gone = history.spawn_continuation(k(0)).expect("the holder spawns");
    assert!(history.despawn(gone).expect("the holder despawns"));
    assert!(!history.world().contains(gone));
    assert_refused(&mut history, |w| {
        let now = w.tick();
        w.events_mut()
            .push(now, SimEvent::Despawned { entity: gone });
    });
}

/// B-1a: a holder spawned and despawned inside one batch is refused even
/// though the wrapper's live state, free list and generations are unchanged.
#[test]
fn refuses_a_holder_spawned_and_despawned_in_one_batch() {
    let mut history = HistoryWorld::new(1);
    assert_refused(&mut history, |w| {
        let id = w.spawn_continuation(k(0));
        assert!(w.despawn(id));
    });
    // Beside a genuine, otherwise accepted quest change.
    assert_refused(&mut history, |w| {
        let id = w.spawn_continuation(k(0));
        assert!(w.despawn(id));
        w.set_quest_state(u(7), u(5));
    });
}

/// B-2a: each compared field reachable from a plain base has a refused case.
#[test]
fn refuses_each_compared_field_reachable_from_a_plain_base() {
    let (mut history, plain, _holder) = plain_base();

    // transforms
    assert_refused(&mut history, |w| {
        w.transforms_mut().insert(plain, Transform::default());
    });
    // timeline
    assert_refused(&mut history, |w| {
        w.timeline_mut().insert(InitiativeKey(99), plain);
    });
    // rng
    assert_refused(&mut history, |w| {
        w.rng_mut().stream("script_batch.contract").next_u64();
    });
    // tick
    assert_refused(&mut history, |w| {
        tick(w);
    });
    // nav
    assert_refused(&mut history, |w| {
        w.bind_nav(NavRevision([7; 32]));
    });
    // dialogues
    assert_refused(&mut history, |w| {
        w.open_dialogue(
            plain,
            OpenDialogue {
                dialogue: u(4),
                node: u(5),
            },
        )
        .expect("the dialogue opens");
    });
}

/// B-2a: the world's area is compared; an otherwise identical replacement
/// world differing only in its bound area is refused.
#[test]
fn refuses_an_area_change() {
    let mut history = HistoryWorld::new(1);
    assert_refused(&mut history, |w| {
        *w = World::new_in_area(1, u(9));
    });
}

/// B-1a/B-2a: spawning or despawning an entity that holds no continuation is
/// a non-script change, even though its drained event matches the live diff.
#[test]
fn refuses_entities_without_continuations() {
    let (mut history, plain, _holder) = plain_base();

    assert_refused(&mut history, |w| {
        w.spawn(EntityMeta {});
    });
    assert_refused(&mut history, |w| {
        assert!(w.despawn(plain));
    });
}

/// B-2a: `combat`, `combatants`, `creatures`, `interners`, `timeline` and
/// `transforms` changes made through the public encounter calls S5 names are
/// refused.
#[test]
fn refuses_encounter_changes() {
    let fixture = Fixture::standard();
    let (mut history, ids) = fixture
        .start_history(1, EncounterMode::TurnBased)
        .expect("the standard fixture starts");
    assert!(!ids.is_empty());
    history.spawn(EntityMeta {}).expect("a plain entity");

    // The timeline (and the active turn) move.
    assert_refused(&mut history, |w| {
        assert!(end_turn(w).is_some());
    });

    // `combat`, `combatants` and `creatures` are stripped and written back.
    assert_refused(&mut history, |w| {
        end_encounter(w).expect("the encounter releases");
    });

    // `combatants`, `combat`, `interners`, `timeline`, `transforms` and new
    // non-holder entities are published.
    let (mut plain_history, _plain, _holder) = plain_base();
    assert_refused(&mut plain_history, |w| {
        fixture
            .with_spec(|spec| crpg_sim::start_encounter(w, spec))
            .expect("the encounter starts in the staged world");
    });
}

/// B-2a: quests and the continuations of ids live in both worlds are accepted.
#[test]
fn accepts_quests_and_continuations_of_ids_live_in_both_worlds() {
    let (mut history, _plain, holder) = plain_base();
    let sequence = history.last_sequence();

    assert_eq!(
        history
            .run_script(|w| w.set_quest_state(u(7), u(5)))
            .expect("the quest change is accepted"),
        None
    );
    assert_eq!(
        history
            .run_script(|w| w.set_quest_state(u(7), u(9)))
            .expect("the quest change is accepted"),
        Some(u(5))
    );
    assert_eq!(history.world().quest_state(u(7)), Some(u(9)));
    assert_eq!(
        history
            .run_script(|w| w.remove_quest(u(7)))
            .expect("the quest removal is accepted"),
        Some(u(9))
    );
    assert_eq!(history.world().quest_state(u(7)), None);

    assert_eq!(
        history
            .run_script(|w| {
                w.set_continuation(holder, k(2))
                    .expect("the holder is live in both worlds")
            })
            .expect("the holder change is accepted"),
        k(0)
    );
    assert_eq!(history.world().continuations().get(holder), Some(&k(2)));

    assert_eq!(
        history.last_sequence(),
        sequence,
        "script state commits no envelope"
    );
}

/// B-1a: a holder spawn and a holder despawn are each accepted and journaled
/// exactly once.
#[test]
fn accepts_a_holder_spawn_and_a_holder_despawn() {
    let mut history = HistoryWorld::new(1);

    let holder = history
        .run_script(|w| w.spawn_continuation(k(1)))
        .expect("the holder spawns");
    assert!(history.world().continuations().contains(holder));

    assert!(history
        .run_script(|w| w.despawn(holder))
        .expect("the holder despawns"));
    assert!(!history.world().contains(holder));

    assert_eq!(
        history
            .read_after(0, MAX_HISTORY_PAGE)
            .expect("the journal is readable"),
        vec![
            HistoryEnvelope {
                tick: Tick::new(0),
                seq: 1,
                payload: HistoryEvent::Spawned { entity: holder },
            },
            HistoryEnvelope {
                tick: Tick::new(0),
                seq: 2,
                payload: HistoryEvent::Despawned { entity: holder },
            },
        ]
    );
}

/// B-3a: each typed method's change made through `run_script` leaves a wrapper
/// byte-identical to the typed twin, step for step, and returns the same value.
#[test]
fn script_batches_match_the_typed_methods() {
    let mut history = HistoryWorld::new(1);
    let mut typed = HistoryWorld::new(1);

    // set_quest_state
    let got = history
        .run_script(|w| w.set_quest_state(u(7), u(5)))
        .expect("the quest change is accepted");
    assert_eq!(got, None);
    assert_eq!(
        got,
        typed.set_quest_state(u(7), u(5)).expect("the twin accepts")
    );
    assert_twins(&history, &typed);

    // spawn_continuation
    let holder = history
        .run_script(|w| w.spawn_continuation(k(3)))
        .expect("the holder spawns");
    assert_eq!(
        holder,
        typed.spawn_continuation(k(3)).expect("the twin spawns")
    );
    assert_twins(&history, &typed);

    // set_continuation
    let got = history
        .run_script(|w| {
            w.set_continuation(holder, k(1))
                .expect("the holder is live")
        })
        .expect("the holder change is accepted");
    assert_eq!(
        got,
        typed
            .set_continuation(holder, k(1))
            .expect("the twin accepts")
    );
    assert_eq!(got, k(3));
    assert_twins(&history, &typed);

    // remove_quest
    let got = history
        .run_script(|w| w.remove_quest(u(7)))
        .expect("the quest removal is accepted");
    assert_eq!(got, typed.remove_quest(u(7)).expect("the twin accepts"));
    assert_eq!(got, Some(u(5)));
    assert_twins(&history, &typed);

    // despawn of a holder
    let got = history
        .run_script(|w| w.despawn(holder))
        .expect("the holder despawns");
    assert_eq!(got, typed.despawn(holder).expect("the twin despawns"));
    assert!(got);
    assert_twins(&history, &typed);

    assert_eq!(history.version(), typed.version());
    assert_eq!(
        history
            .read_after(0, MAX_HISTORY_PAGE)
            .expect("the journal is readable"),
        vec![
            HistoryEnvelope {
                tick: Tick::new(0),
                seq: 1,
                payload: HistoryEvent::Spawned { entity: holder },
            },
            HistoryEnvelope {
                tick: Tick::new(0),
                seq: 2,
                payload: HistoryEvent::Despawned { entity: holder },
            },
        ]
    );
}

/// B-3a: the refusal's exact text and absent source.
#[test]
fn not_script_change_displays_and_has_no_source() {
    let mut history = HistoryWorld::new(1);
    let error = history
        .run_script(|w| {
            w.spawn(EntityMeta {});
        })
        .expect_err("the batch is refused");

    assert_eq!(error, HistoryError::NotScriptChange);
    assert_eq!(error.to_string(), "NotScriptChange at history");
    assert!(std::error::Error::source(&error).is_none());
}

/// B-1a and §Errors: a commit refusal is returned unchanged and commits
/// nothing; a zero-envelope batch still fits at the event limit.
#[test]
fn a_commit_refusal_is_returned_unchanged_and_commits_nothing() {
    let mut history = HistoryWorld::new(1);
    for _ in 0..MAX_HISTORY_EVENTS {
        history.spawn(EntityMeta {}).expect("the spawn fits");
    }
    assert_eq!(history.last_sequence(), MAX_HISTORY_EVENTS as u64);

    let before = snapshot(&history);
    let error = history
        .run_script(|w| {
            w.spawn_continuation(k(1));
        })
        .expect_err("the batch is refused");
    assert_eq!(error, HistoryError::EventLimit);
    assert_eq!(snapshot(&history), before);
    assert_eq!(history.last_sequence(), MAX_HISTORY_EVENTS as u64);

    // Control: a quest-only batch fits because it journals nothing.
    assert_eq!(
        history
            .run_script(|w| w.set_quest_state(u(7), u(5)))
            .expect("the quest change is accepted"),
        None
    );
    assert_eq!(history.world().quest_state(u(7)), Some(u(5)));
    assert_eq!(history.last_sequence(), MAX_HISTORY_EVENTS as u64);
}
