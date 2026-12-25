//! T185 two keys: the campaign-level quest API, `StagedState` and the
//! campaign's script batch (`tasks/T185.md` "Notation", "Shared interface",
//! "Behaviour" and "Tests"), written from the contract alone through the
//! public API. One test per contract row Q1 to Q10, named for its row. Every
//! expected value below is written by hand from the contract; none is read
//! from a run.

use crpg_core::{EntityId, Ulid};
use crpg_data::DataValue;
use crpg_sim::{
    campaign_hash, history_hash, Campaign, CampaignQuestError, CampaignState, ContinuationError,
    EntityMeta, HistoryError, HistoryEvent, HistoryWorld, QuestProgress, ScriptContinuation,
    SimEvent, StagedState, World, MAX_HISTORY_EVENTS,
};

/// `u(n)`.
fn u(n: u128) -> Ulid {
    Ulid::from_u128(n)
}

/// `a`.
fn a() -> Ulid {
    u(41)
}

/// `b`.
fn b() -> Ulid {
    u(42)
}

/// `q`.
fn q() -> Ulid {
    u(800)
}

/// `s1`.
fn s1() -> Ulid {
    u(801)
}

/// `s2`.
fn s2() -> Ulid {
    u(802)
}

/// `k(n)`.
fn k(remaining: u64) -> ScriptContinuation {
    ScriptContinuation {
        graph: u(300),
        node: u(301),
        remaining,
    }
}

/// `H(s, x)`.
fn h(seed: u64, area: Ulid) -> HistoryWorld {
    HistoryWorld::new_in_area(seed, area)
}

/// `bare(s)`.
fn bare(seed: u64) -> HistoryWorld {
    HistoryWorld::new(seed)
}

/// `bytes(v)`.
fn bytes<T: serde::Serialize>(value: &T) -> Vec<u8> {
    serde_json::to_vec(value).unwrap()
}

/// `snap(&c)`.
fn snap(campaign: &Campaign) -> (Vec<u8>, [u8; 32]) {
    (bytes(campaign), campaign_hash(campaign))
}

/// `fixture()`: `(h, x, y)` with `x` a plain entity and `y` a holder.
fn fixture() -> (HistoryWorld, EntityId, EntityId) {
    let mut held = h(7, a());
    let x = held.spawn(EntityMeta {}).unwrap();
    let y = held.spawn_continuation(k(0)).unwrap();
    (held, x, y)
}

/// `restage(s, change)`: replaces a staged state through the public surface.
fn restage(s: &mut StagedState, change: impl FnOnce(&mut World, &mut CampaignState)) {
    let placeholder = StagedState::new(World::new(0), CampaignState::new());
    let (mut world, mut state) = std::mem::replace(s, placeholder).into_parts();
    change(&mut world, &mut state);
    *s = StagedState::new(world, state);
}

/// Q1 (`staged_state_holds_and_returns_its_parts`): Q-1, staged values.
#[test]
fn staged_state_holds_and_returns_its_parts() {
    let mut w = World::new(7);
    let _ = w.spawn(EntityMeta {});
    let mut st = CampaignState::new();
    st.set_variable("test.a", DataValue::Integer(1));
    let s = StagedState::new(w.clone(), st.clone());

    assert_eq!(s.world(), &w, "world() is &w");
    assert_eq!(s.clone().into_parts(), (w.clone(), st.clone()));
    assert_eq!(s, StagedState::new(w.clone(), st.clone()));

    let mut t = s.clone();
    assert_eq!(t.set_quest_state(q(), s1()), None);
    assert_eq!(s.quest_state(q()), None, "a clone is independent");
    assert_eq!(t.quest_state(q()), Some(s1()));
    assert_ne!(s, t, "== compares both halves");
}

/// Q2 (`staged_methods_match_the_world`): Q-2, staged delegation. Each step
/// runs on `s` and on `twin`, asserting equal returns and `s.world() == &twin`
/// after each.
#[test]
fn staged_methods_match_the_world() {
    let mut w = World::new(7);
    let e = w.spawn(EntityMeta {});
    let mut twin = w.clone();
    let mut s = StagedState::new(w, CampaignState::new());

    let got = s.set_quest_state(q(), s1());
    let ran = twin.set_quest_state(q(), s1());
    assert_eq!(got, ran);
    assert_eq!(got, None);
    assert_eq!(s.world(), &twin);

    let got = s.set_quest_state(q(), s2());
    let ran = twin.set_quest_state(q(), s2());
    assert_eq!(got, ran);
    assert_eq!(got, Some(s1()));
    assert_eq!(s.world(), &twin);

    let got = s.set_quest_state(u(799), u(803));
    let ran = twin.set_quest_state(u(799), u(803));
    assert_eq!(got, ran);
    assert_eq!(got, None);
    assert_eq!(s.world(), &twin);

    let got = s.quest_state(q());
    let ran = twin.quest_state(q());
    assert_eq!(got, ran);
    assert_eq!(got, Some(s2()));
    assert_eq!(s.world(), &twin);

    let got = s.quest_state(u(999));
    let ran = twin.quest_state(u(999));
    assert_eq!(got, ran);
    assert_eq!(got, None);
    assert_eq!(s.world(), &twin);

    let keys: Vec<Ulid> = s.quests().iter().map(|p| p.quest).collect();
    let ran: Vec<Ulid> = twin.quests().iter().map(|p| p.quest).collect();
    assert_eq!(keys, ran);
    assert_eq!(keys, vec![u(799), q()], "ascending by quest");
    assert_eq!(s.world(), &twin);

    let got = s.remove_quest(u(799));
    let ran = twin.remove_quest(u(799));
    assert_eq!(got, ran);
    assert_eq!(got, Some(u(803)));
    assert_eq!(s.world(), &twin);

    let got = s.remove_quest(u(799));
    let ran = twin.remove_quest(u(799));
    assert_eq!(got, ran);
    assert_eq!(got, None);
    assert_eq!(s.world(), &twin);

    let got = s.spawn_continuation(k(3));
    let ran = twin.spawn_continuation(k(3));
    assert_eq!(got, ran);
    let hid = got;
    assert_eq!(s.world(), &twin);

    let got = s.set_continuation(hid, k(4));
    let ran = twin.set_continuation(hid, k(4));
    assert_eq!(got, ran);
    assert_eq!(got, Ok(k(3)));
    assert_eq!(s.world(), &twin);

    let got = s.set_continuation(e, k(4));
    let ran = twin.set_continuation(e, k(4));
    assert_eq!(got, ran);
    assert_eq!(
        got,
        Err(ContinuationError::NotContinuation { entity: e }),
        "a non-holder is NotContinuation and nothing changes"
    );
    assert_eq!(s.world(), &twin);

    let got = s.despawn(hid);
    let ran = twin.despawn(hid);
    assert_eq!(got, ran);
    assert!(got);
    assert_eq!(s.world(), &twin);

    let got = s.despawn(hid);
    let ran = twin.despawn(hid);
    assert_eq!(got, ran);
    assert!(!got);
    assert_eq!(s.world(), &twin);
}

/// Q3 (`quest_reads_use_the_sole_area`): Q-3, campaign quest reads with one
/// held area, bound or unbound.
#[test]
fn quest_reads_use_the_sole_area() {
    let mut held = h(7, a());
    assert_eq!(held.set_quest_state(s2(), u(803)), Ok(None));
    assert_eq!(held.set_quest_state(q(), s1()), Ok(None));
    let c = Campaign::new(held);
    let before = snap(&c);

    assert_eq!(c.quest_state(q()), Ok(Some(s1())));
    assert_eq!(c.quest_state(u(999)), Ok(None));
    assert_eq!(
        c.quests(),
        Ok(&[
            QuestProgress {
                quest: q(),
                state: s1()
            },
            QuestProgress {
                quest: s2(),
                state: u(803)
            },
        ][..])
    );
    assert_eq!(snap(&c), before, "reads change no byte");

    let c0 = Campaign::new(bare(5));
    assert_eq!(c0.quests(), Ok(&[][..]), "an unbound area still holds one");
    assert_eq!(c0.quest_state(q()), Ok(None));
}

/// Q4 (`quest_reads_refuse_several_areas`): Q-3, more than one held area.
#[test]
fn quest_reads_refuse_several_areas() {
    let mut c = Campaign::new(h(7, a()));
    assert_eq!(c.insert_area(h(8, b())), Ok(()));
    let before = snap(&c);

    assert_eq!(c.quests(), Err(CampaignQuestError::SeveralAreas));
    assert_eq!(c.quest_state(q()), Err(CampaignQuestError::SeveralAreas));
    assert_eq!(
        CampaignQuestError::SeveralAreas.to_string(),
        "SeveralAreas at campaign"
    );
    assert!(std::error::Error::source(&CampaignQuestError::SeveralAreas).is_none());
    assert_eq!(snap(&c), before, "reads change no byte");

    let restored = Campaign::restore(CampaignState::new(), vec![bare(5), h(7, a())]).unwrap();
    assert_eq!(restored.quests(), Err(CampaignQuestError::SeveralAreas));
    assert_eq!(
        restored.quest_state(q()),
        Err(CampaignQuestError::SeveralAreas)
    );
}

/// Q5 (`an_unheld_area_runs_nothing`): Q-4, `run_script` on an area the
/// campaign does not hold.
#[test]
fn an_unheld_area_runs_nothing() {
    let mut c = Campaign::new(h(7, a()));
    let before = snap(&c);

    let result = c.run_script(Some(b()), |_: &mut StagedState| -> u8 { panic!("not run") });
    assert_eq!(
        result, None,
        "an unheld area is None, the closure never runs"
    );
    let result = c.run_script(None, |_: &mut StagedState| -> u8 { panic!("not run") });
    assert_eq!(result, None, "the unbound area is not held");
    assert_eq!(snap(&c), before);
}

/// Q6 (`a_campaign_batch_equals_the_bare_batch`): Q-5, five batches run on the
/// campaign and on a twin through the bare batch, byte identity after each.
#[test]
fn a_campaign_batch_equals_the_bare_batch() {
    let (held, _x, y) = fixture();
    let mut c = Campaign::new(held.clone());
    let mut twin = held;
    let same = |c: &Campaign, twin: &HistoryWorld, step: &str| {
        assert_eq!(
            bytes(c.area(Some(a())).unwrap()),
            bytes(twin),
            "wrapper bytes at {step}"
        );
        assert_eq!(
            campaign_hash(c),
            history_hash(twin),
            "campaign_hash == history_hash at {step}"
        );
        assert_eq!(
            c.area(Some(a())).unwrap().last_sequence(),
            twin.last_sequence(),
            "last_sequence at {step}"
        );
        assert_eq!(
            c.area(Some(a())).unwrap().version(),
            twin.version(),
            "version at {step}"
        );
        assert!(c.state().is_empty(), "the state stays empty at {step}");
    };

    // (i) set_quest_state: zero envelopes.
    let seq_before = twin.last_sequence();
    let got = c.run_script(Some(a()), |s| s.set_quest_state(q(), s1()));
    let ran = twin.run_script(|w| w.set_quest_state(q(), s1()));
    assert_eq!(got, Some(Ok(None)));
    assert_eq!(ran, Ok(None));
    same(&c, &twin, "set_quest_state");
    assert_eq!(twin.last_sequence() - seq_before, 0);

    // (ii) spawn_continuation: the same id, one envelope.
    let seq_before = twin.last_sequence();
    let got = c.run_script(Some(a()), |s| s.spawn_continuation(k(3)));
    let ran = twin.run_script(|w| w.spawn_continuation(k(3)));
    let hid = ran.expect("commits");
    assert_eq!(got, Some(Ok(hid)));
    same(&c, &twin, "spawn_continuation");
    assert_eq!(twin.last_sequence() - seq_before, 1);

    // (iii) set_continuation on the new holder: the old record, no envelope.
    let seq_before = twin.last_sequence();
    let got = c.run_script(Some(a()), |s| s.set_continuation(hid, k(4)));
    let ran = twin.run_script(|w| w.set_continuation(hid, k(4)));
    assert_eq!(got, Some(Ok(Ok(k(3)))));
    assert_eq!(ran, Ok(Ok(k(3))));
    same(&c, &twin, "set_continuation");
    assert_eq!(twin.last_sequence() - seq_before, 0);

    // (iv) two spawns and the fixture holder's despawn: three envelopes in
    // drain order across holders.
    let seq_before = twin.last_sequence();
    let got = c.run_script(Some(a()), |s| {
        let p = s.spawn_continuation(k(5));
        let r = s.spawn_continuation(k(6));
        (p, r, s.despawn(y))
    });
    let ran = twin.run_script(|w| {
        let p = w.spawn_continuation(k(5));
        let r = w.spawn_continuation(k(6));
        (p, r, w.despawn(y))
    });
    let (p, r, despawned) = ran.expect("commits");
    assert_eq!(got, Some(Ok((p, r, true))));
    assert!(despawned);
    same(&c, &twin, "spawn, spawn, despawn");
    assert_eq!(twin.last_sequence() - seq_before, 3);
    let on_twin = twin.read_after(seq_before, 16).expect("reads");
    let on_campaign = c
        .area(Some(a()))
        .unwrap()
        .read_after(seq_before, 16)
        .expect("reads");
    assert_eq!(on_campaign, on_twin, "read_after on each side");
    assert_eq!(on_twin.len(), 3);
    assert_eq!(on_twin[0].payload, HistoryEvent::Spawned { entity: p });
    assert_eq!(on_twin[1].payload, HistoryEvent::Spawned { entity: r });
    assert_eq!(on_twin[2].payload, HistoryEvent::Despawned { entity: y });
    assert_eq!(on_twin[0].seq, seq_before + 1);
    assert_eq!(on_twin[1].seq, seq_before + 2);
    assert_eq!(on_twin[2].seq, seq_before + 3);
    assert_eq!(on_twin[0].tick, on_twin[1].tick);
    assert_eq!(on_twin[1].tick, on_twin[2].tick, "one tick");

    // (v) no change at all.
    let seq_before = twin.last_sequence();
    let got = c.run_script(Some(a()), |_| 5);
    let ran = twin.run_script(|_| 5);
    assert_eq!(got, Some(Ok(5)));
    assert_eq!(ran, Ok(5));
    same(&c, &twin, "no change");
    assert_eq!(twin.last_sequence() - seq_before, 0);
}

/// Runs one Q7 body and asserts the four things every refusal must leave.
fn assert_refused(
    c: &mut Campaign,
    before: &(Vec<u8>, [u8; 32]),
    what: &str,
    body: impl FnOnce(&mut StagedState),
) {
    let result = c.run_script(Some(a()), body);
    assert_eq!(
        result,
        Some(Err(HistoryError::NotScriptChange)),
        "{what}: Reading 5 steps 3-6 return NotScriptChange"
    );
    assert_eq!(&snap(c), before, "{what}: the campaign is byte-identical");
    assert_eq!(
        c.area(Some(a())).unwrap().world().quest_state(q()),
        None,
        "{what}: a staged quest is unset"
    );
    assert_eq!(
        c.state().variable("test.flag"),
        None,
        "{what}: a staged variable is absent"
    );
}

/// Q7 (`a_refused_batch_changes_nothing`): Q-6, refusals all or nothing.
#[test]
fn a_refused_batch_changes_nothing() {
    let (held, x, _y) = fixture();
    let mut c = Campaign::new(held);
    let before = snap(&c);

    // (r1) a forged non-holder payload.
    assert_refused(&mut c, &before, "r1", |s| {
        s.set_quest_state(q(), s1());
        restage(s, |w, _| {
            let t = w.tick();
            w.events_mut().push(t, SimEvent::Died { entity: x });
        });
    });
    // (r2) a holder spawned and despawned inside the batch.
    assert_refused(&mut c, &before, "r2", |s| {
        s.set_quest_state(q(), s1());
        let id = s.spawn_continuation(k(1));
        s.despawn(id);
    });
    // (r3) the plain entity's despawn is not a holder change.
    assert_refused(&mut c, &before, "r3", |s| {
        s.set_quest_state(q(), s1());
        s.despawn(x);
    });
    // (r4) a tick.
    assert_refused(&mut c, &before, "r4", |s| {
        s.set_quest_state(q(), s1());
        restage(s, |w, _| crpg_sim::tick(w));
    });
    // (r5) a campaign variable.
    assert_refused(&mut c, &before, "r5", |s| {
        s.set_quest_state(q(), s1());
        restage(s, |_, st| {
            st.set_variable("test.flag", DataValue::Bool(true));
        });
    });
    // (r6) a tick and a variable in one restage.
    assert_refused(&mut c, &before, "r6", |s| {
        s.set_quest_state(q(), s1());
        restage(s, |w, st| {
            crpg_sim::tick(w);
            st.set_variable("test.flag", DataValue::Bool(true));
        });
    });
    // (r7) a whole fresh world.
    assert_refused(&mut c, &before, "r7", |s| {
        s.set_quest_state(q(), s1());
        restage(s, |w, _| *w = World::new(99));
    });

    // (r8) a panicking closure propagates and commits nothing.
    let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        c.run_script(Some(a()), |s: &mut StagedState| -> u8 {
            s.set_quest_state(q(), s1());
            panic!("slice fault")
        })
    }));
    assert!(panicked.is_err(), "r8: the panic propagates");
    assert_eq!(&snap(&c), &before, "r8: the campaign is byte-identical");
    assert_eq!(
        c.area(Some(a())).unwrap().world().quest_state(q()),
        None,
        "r8: a staged quest is unset"
    );

    // Control: the quest-only batch commits.
    assert_eq!(
        c.run_script(Some(a()), |s| s.set_quest_state(q(), s1())),
        Some(Ok(None))
    );
    assert_eq!(c.quest_state(q()), Ok(Some(s1())));
}

/// Q8 (`a_commit_refusal_is_returned_unchanged`): Q-6, `commit`'s own
/// refusals come back unchanged and commit nothing.
#[test]
fn a_commit_refusal_is_returned_unchanged() {
    let mut c = Campaign::new(h(7, a()));
    for _ in 0..MAX_HISTORY_EVENTS {
        let _ = c.area_mut(Some(a()), |held| held.spawn(EntityMeta {}).unwrap());
    }
    let before = snap(&c);

    assert_eq!(
        c.run_script(Some(a()), |s| {
            s.set_quest_state(q(), s1());
            s.spawn_continuation(k(1))
        }),
        Some(Err(HistoryError::EventLimit)),
        "a commit refusal is returned unchanged"
    );
    assert_eq!(&snap(&c), &before, "a refused commit changes nothing");

    assert_eq!(
        c.run_script(Some(a()), |s| s.set_quest_state(q(), s1())),
        Some(Ok(None)),
        "zero events fit even in a full journal"
    );
    assert_eq!(
        c.area(Some(a())).unwrap().last_sequence(),
        MAX_HISTORY_EVENTS as u64
    );
}

/// Q9 (`a_batch_touches_only_its_area`): Q-7, one batch leaves the other
/// area's wrapper byte-identical.
#[test]
fn a_batch_touches_only_its_area() {
    let mut c = Campaign::restore(CampaignState::new(), vec![h(7, a()), h(8, b())]).unwrap();
    let other = bytes(c.area(Some(b())).unwrap());

    let result = c.run_script(Some(a()), |s| {
        s.set_quest_state(q(), s1());
        s.spawn_continuation(k(2))
    });
    assert!(matches!(result, Some(Ok(_))), "the batch commits");
    assert_eq!(
        bytes(c.area(Some(b())).unwrap()),
        other,
        "area b's wrapper is byte-identical"
    );
    assert_eq!(
        c.area(Some(a())).unwrap().world().quest_state(q()),
        Some(s1())
    );
    assert_eq!(c.area(Some(b())).unwrap().world().quest_state(q()), None);
    assert_eq!(c.quest_state(q()), Err(CampaignQuestError::SeveralAreas));
    assert!(c.state().is_empty());
}

/// Q10 (`a_batch_keeps_the_campaign_variables`): Q-5 and Q-6, the batch
/// stages a clone of the campaign's own state, judges against it and, on
/// success, still holds it unchanged; a staged change to it is refused.
#[test]
fn a_batch_keeps_the_campaign_variables() {
    let mut st = CampaignState::new();
    st.set_variable("test.flag", DataValue::Bool(true));
    let mut c = Campaign::restore(st.clone(), vec![h(7, a())]).unwrap();
    let mut twin = h(7, a());

    // (i) the quest write commits and keeps the state.
    assert_eq!(
        c.run_script(Some(a()), |s| s.set_quest_state(q(), s1())),
        Some(Ok(None))
    );
    assert_eq!(twin.set_quest_state(q(), s1()), Ok(None));
    let want = Campaign::restore(st.clone(), vec![twin.clone()]).unwrap();
    assert_eq!(c.state(), &st);
    assert_eq!(
        c.state().variable("test.flag"),
        Some(&DataValue::Bool(true))
    );
    assert_eq!(bytes(&c), bytes(&want));
    assert_eq!(campaign_hash(&c), campaign_hash(&want));
    assert_ne!(
        campaign_hash(&c),
        history_hash(c.area(Some(a())).unwrap()),
        "the state is framed into the stream"
    );

    // (ii) no change at all.
    let before = snap(&c);
    assert_eq!(c.run_script(Some(a()), |_| 5), Some(Ok(5)));
    assert_eq!(&snap(&c), &before);
    assert_eq!(c.state(), &st);

    // (iii) a staged change to the campaign half is refused, and the quest
    // staged beside it goes with it.
    assert_eq!(
        c.run_script(Some(a()), |s| {
            s.set_quest_state(q(), s2());
            restage(s, |_, t| {
                t.set_variable("test.flag", DataValue::Bool(false));
            });
        }),
        Some(Err(HistoryError::NotScriptChange))
    );
    assert_eq!(&snap(&c), &before);
    assert_eq!(c.state(), &st);
    assert_eq!(c.quest_state(q()), Ok(Some(s1())));

    assert_eq!(
        c.run_script(Some(a()), |s| {
            s.set_quest_state(q(), s2());
            restage(s, |_, t| *t = CampaignState::new());
        }),
        Some(Err(HistoryError::NotScriptChange))
    );
    assert_eq!(&snap(&c), &before);
    assert_eq!(c.state(), &st);
    assert_eq!(c.quest_state(q()), Ok(Some(s1())));
}

/// Q-8 (`script_only_change_accepts_exactly_the_equal_state`): the A2.6 site
/// is true exactly when the two states are equal, observed through
/// `Campaign::run_script` (`script_only_change` is crate-private; its unit
/// row is U1 and its guard row is G1, neither in this file).
#[test]
fn script_only_change_accepts_exactly_the_equal_state() {
    let mut st = CampaignState::new();
    st.set_variable("test.flag", DataValue::Bool(true));
    st.set_variable("test.other", DataValue::Integer(2));
    let mut c = Campaign::restore(st.clone(), vec![h(7, a())]).unwrap();

    // Equal: rewriting the same values stages an equal state, and the batch
    // commits.
    assert_eq!(
        c.run_script(Some(a()), |s| {
            s.set_quest_state(q(), s1());
            restage(s, |_, t| {
                t.set_variable("test.flag", DataValue::Bool(true));
                t.set_variable("test.other", DataValue::Integer(2));
            });
        }),
        Some(Ok(()))
    );
    assert_eq!(c.state(), &st);
    assert_eq!(c.quest_state(q()), Ok(Some(s1())));
    let before = snap(&c);

    // Not equal, one way at a time: each is refused and commits nothing.
    assert_eq!(
        c.run_script(Some(a()), |s| {
            s.set_quest_state(q(), s2());
            restage(s, |_, t| {
                t.set_variable("test.flag", DataValue::Bool(false));
            });
        }),
        Some(Err(HistoryError::NotScriptChange)),
        "a changed value is not the equal state"
    );
    assert_eq!(&snap(&c), &before);
    assert_eq!(
        c.run_script(Some(a()), |s| {
            s.set_quest_state(q(), s2());
            restage(s, |_, t| {
                t.remove_variable("test.other");
            });
        }),
        Some(Err(HistoryError::NotScriptChange)),
        "a removed variable is not the equal state"
    );
    assert_eq!(&snap(&c), &before);
    assert_eq!(
        c.run_script(Some(a()), |s| {
            s.set_quest_state(q(), s2());
            restage(s, |_, t| {
                t.set_variable("test.added", DataValue::Unsigned(3));
            });
        }),
        Some(Err(HistoryError::NotScriptChange)),
        "an added variable is not the equal state"
    );
    assert_eq!(&snap(&c), &before);
    assert_eq!(c.state(), &st);
    assert_eq!(c.quest_state(q()), Ok(Some(s1())));
}

/// Q-9 (`the_bare_batch_is_unchanged`): `HistoryWorld::run_script` keeps its
/// signature, order, events and bytes (its keeper rows are
/// `tests/script_batch.rs` and `tests/script_batch_contract.rs`, unedited).
#[test]
fn the_bare_batch_is_unchanged() {
    // Events and bytes: the bare batch equals the typed methods on a twin.
    let mut held = HistoryWorld::new(7);
    let y = held.spawn_continuation(k(0)).unwrap();
    let mut twin = held.clone();
    let got = held.run_script(|w| {
        w.set_quest_state(q(), s1());
        let p = w.spawn_continuation(k(3));
        let r = w.spawn_continuation(k(4));
        (p, r, w.despawn(y))
    });
    assert_eq!(twin.set_quest_state(q(), s1()).unwrap(), None);
    let p = twin.spawn_continuation(k(3)).unwrap();
    let r = twin.spawn_continuation(k(4)).unwrap();
    assert!(twin.despawn(y).unwrap());
    let (gp, gr, gd) = got.unwrap();
    assert_eq!((gp, gr, gd), (p, r, true));
    assert_eq!(bytes(&held), bytes(&twin), "wrapper bytes");
    assert_eq!(history_hash(&held), history_hash(&twin), "history_hash");
    assert_eq!(
        held.read_after(0, 256).unwrap(),
        twin.read_after(0, 256).unwrap(),
        "journal events in drain order"
    );

    // Order: a body that fails the guard and would fail commit is refused by
    // the guard first (Reading 5 steps 3-6 before step 7).
    let mut full = HistoryWorld::new(7);
    for _ in 0..MAX_HISTORY_EVENTS {
        full.spawn(EntityMeta {}).unwrap();
    }
    let before = bytes(&full);
    assert_eq!(
        full.run_script(|w| {
            crpg_sim::tick(w);
            w.spawn_continuation(k(1))
        }),
        Err(HistoryError::NotScriptChange)
    );
    assert_eq!(bytes(&full), before);
    assert_eq!(
        full.run_script(|w| w.spawn_continuation(k(1))),
        Err(HistoryError::EventLimit),
        "step 7's refusal is returned unchanged"
    );
    assert_eq!(bytes(&full), before);

    // The campaign batch shares the tail, so it orders the same way.
    let mut c = Campaign::new(h(7, a()));
    for _ in 0..MAX_HISTORY_EVENTS {
        let _ = c.area_mut(Some(a()), |held| held.spawn(EntityMeta {}).unwrap());
    }
    let before = snap(&c);
    assert_eq!(
        c.run_script(Some(a()), |s| {
            restage(s, |w, _| crpg_sim::tick(w));
            s.spawn_continuation(k(1));
        }),
        Some(Err(HistoryError::NotScriptChange))
    );
    assert_eq!(&snap(&c), &before);
}
