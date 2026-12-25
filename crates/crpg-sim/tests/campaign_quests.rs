//! T185: the campaign quest API, the staged state and the campaign script
//! batch (ADR-0039 A2.5, A2.6; tasks/T185.md Q1 to Q10).

use crpg_core::Ulid;
use crpg_data::DataValue;
use crpg_sim::{
    campaign_hash, history_hash, Campaign, CampaignQuestError, CampaignState, ContinuationError,
    EntityMeta, HistoryError, HistoryEvent, HistoryWorld, QuestProgress, ScriptContinuation,
    SimEvent, StagedState, World, MAX_HISTORY_EVENTS,
};

fn u(n: u128) -> Ulid {
    Ulid::from_u128(n)
}

fn a() -> Ulid {
    u(41)
}

fn b() -> Ulid {
    u(42)
}

fn q() -> Ulid {
    u(800)
}

fn s1() -> Ulid {
    u(801)
}

fn s2() -> Ulid {
    u(802)
}

/// `H(seed, area)`.
fn h(seed: u64, area: Ulid) -> HistoryWorld {
    HistoryWorld::new_in_area(seed, area)
}

/// `bare(seed)`.
fn bare(seed: u64) -> HistoryWorld {
    HistoryWorld::new(seed)
}

/// `k(n)`.
fn k(remaining: u64) -> ScriptContinuation {
    ScriptContinuation {
        graph: u(300),
        node: u(301),
        remaining,
    }
}

fn bytes<T: serde::Serialize>(value: &T) -> Vec<u8> {
    serde_json::to_vec(value).unwrap()
}

/// `snap(&campaign)`: the campaign's bytes and hash.
fn snap(campaign: &Campaign) -> (Vec<u8>, [u8; 32]) {
    (bytes(campaign), campaign_hash(campaign))
}

/// `fixture()`: a plain entity `x` and a continuation holder `y` in area `a`.
fn fixture() -> (HistoryWorld, crpg_core::EntityId, crpg_core::EntityId) {
    let mut h = h(7, a());
    let x = h.spawn(EntityMeta {}).unwrap();
    let y = h.spawn_continuation(k(0)).unwrap();
    (h, x, y)
}

/// Replaces a staged state through the public surface only.
fn restage(s: &mut StagedState, change: impl FnOnce(&mut World, &mut CampaignState)) {
    let placeholder = StagedState::new(World::new(0), CampaignState::new());
    let (mut world, mut state) = std::mem::replace(s, placeholder).into_parts();
    change(&mut world, &mut state);
    *s = StagedState::new(world, state);
}

/// Q6 helper: after every batch the area and the twin agree, the state is
/// empty and the campaign hash equals the area's history hash (AT10).
fn assert_same(c: &Campaign, twin: &HistoryWorld, step: &str) {
    let area = c.area(Some(a())).expect("a is held");
    assert_eq!(bytes(area), bytes(twin), "wrapper bytes at {step}");
    assert_eq!(campaign_hash(c), history_hash(twin), "hashes at {step}");
    assert_eq!(
        area.last_sequence(),
        twin.last_sequence(),
        "last_sequence at {step}"
    );
    assert_eq!(area.version(), twin.version(), "version at {step}");
    assert!(c.state().is_empty(), "state at {step}");
}

/// Q1 `staged_state_holds_and_returns_its_parts` (Q-1).
#[test]
fn staged_state_holds_and_returns_its_parts() {
    let mut w = World::new(7);
    w.spawn(EntityMeta {});
    let mut st = CampaignState::new();
    st.set_variable("test.a", DataValue::Integer(1));
    let s = StagedState::new(w.clone(), st.clone());
    assert_eq!(s.world(), &w);
    assert_eq!(s.clone().into_parts(), (w.clone(), st.clone()));
    assert_eq!(s, StagedState::new(w.clone(), st.clone()));
    let mut t = s.clone();
    assert_eq!(t.set_quest_state(q(), s1()), None);
    assert_eq!(s.quest_state(q()), None);
    assert_eq!(t.quest_state(q()), Some(s1()));
    assert_ne!(s, t);
}

/// Q2 `staged_methods_match_the_world` (Q-2).
#[test]
fn staged_methods_match_the_world() {
    let mut w = World::new(7);
    let e = w.spawn(EntityMeta {});
    let mut twin = w.clone();
    let mut s = StagedState::new(w, CampaignState::new());

    assert_eq!(s.set_quest_state(q(), s1()), None);
    assert_eq!(twin.set_quest_state(q(), s1()), None);
    assert_eq!(s.world(), &twin);

    assert_eq!(s.set_quest_state(q(), s2()), Some(s1()));
    assert_eq!(twin.set_quest_state(q(), s2()), Some(s1()));
    assert_eq!(s.world(), &twin);

    assert_eq!(s.set_quest_state(u(799), u(803)), None);
    assert_eq!(twin.set_quest_state(u(799), u(803)), None);
    assert_eq!(s.world(), &twin);

    let keys: Vec<Ulid> = s.quests().iter().map(|entry| entry.quest).collect();
    assert_eq!(keys, vec![u(799), q()]);
    assert_eq!(twin.quests(), s.quests());
    assert_eq!(s.world(), &twin);

    assert_eq!(s.remove_quest(u(799)), Some(u(803)));
    assert_eq!(twin.remove_quest(u(799)), Some(u(803)));
    assert_eq!(s.remove_quest(u(799)), None);
    assert_eq!(twin.remove_quest(u(799)), None);
    assert_eq!(s.world(), &twin);

    let hid = s.spawn_continuation(k(3));
    assert_eq!(twin.spawn_continuation(k(3)), hid);
    assert_eq!(s.world(), &twin);

    assert_eq!(s.set_continuation(hid, k(4)), Ok(k(3)));
    assert_eq!(twin.set_continuation(hid, k(4)), Ok(k(3)));
    assert_eq!(s.world(), &twin);

    assert_eq!(
        s.set_continuation(e, k(4)),
        Err(ContinuationError::NotContinuation { entity: e })
    );
    assert_eq!(
        twin.set_continuation(e, k(4)),
        Err(ContinuationError::NotContinuation { entity: e })
    );
    assert_eq!(s.world(), &twin);

    assert!(s.despawn(hid));
    assert!(twin.despawn(hid));
    assert_eq!(s.world(), &twin);

    assert!(!s.despawn(hid));
    assert!(!twin.despawn(hid));
    assert_eq!(s.world(), &twin);
}

/// Q3 `quest_reads_use_the_sole_area` (Q-3).
#[test]
fn quest_reads_use_the_sole_area() {
    let mut world = h(7, a());
    assert_eq!(world.set_quest_state(s2(), u(803)), Ok(None));
    assert_eq!(world.set_quest_state(q(), s1()), Ok(None));
    let c = Campaign::new(world);
    let before = snap(&c);
    assert_eq!(c.quest_state(q()), Ok(Some(s1())));
    assert_eq!(c.quest_state(u(999)), Ok(None));
    assert_eq!(
        c.quests(),
        Ok(&[
            QuestProgress {
                quest: q(),
                state: s1(),
            },
            QuestProgress {
                quest: s2(),
                state: u(803),
            },
        ][..])
    );
    assert_eq!(snap(&c), before);

    let c0 = Campaign::new(bare(5));
    assert_eq!(c0.quests(), Ok(&[] as &[QuestProgress]));
    assert_eq!(c0.quest_state(q()), Ok(None));
}

/// Q4 `quest_reads_refuse_several_areas` (Q-3).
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
    assert_eq!(snap(&c), before);

    let restored = Campaign::restore(CampaignState::new(), vec![bare(5), h(7, a())]).unwrap();
    assert_eq!(restored.quests(), Err(CampaignQuestError::SeveralAreas));
    assert_eq!(
        restored.quest_state(q()),
        Err(CampaignQuestError::SeveralAreas)
    );
}

/// Q5 `an_unheld_area_runs_nothing` (Q-4).
#[test]
fn an_unheld_area_runs_nothing() {
    let mut c = Campaign::new(h(7, a()));
    let before = snap(&c);
    assert!(c
        .run_script(Some(b()), |_: &mut StagedState| -> u8 { panic!("not run") })
        .is_none());
    assert!(c
        .run_script(None, |_: &mut StagedState| -> u8 { panic!("not run") })
        .is_none());
    assert_eq!(snap(&c), before);
}

/// Q6 `a_campaign_batch_equals_the_bare_batch` (Q-5, AT10).
#[test]
fn a_campaign_batch_equals_the_bare_batch() {
    let (h, _x, y) = fixture();
    let mut c = Campaign::new(h.clone());
    let mut twin = h;

    // (i) set_quest_state: zero envelopes.
    let seq = c.area(Some(a())).unwrap().last_sequence();
    assert_eq!(
        c.run_script(Some(a()), |s| s.set_quest_state(q(), s1())),
        Some(Ok(None))
    );
    assert_eq!(twin.run_script(|w| w.set_quest_state(q(), s1())), Ok(None));
    assert_eq!(c.area(Some(a())).unwrap().last_sequence() - seq, 0);
    assert!(c
        .area(Some(a()))
        .unwrap()
        .read_after(seq, 16)
        .unwrap()
        .is_empty());
    assert_same(&c, &twin, "(i)");

    // (ii) spawn_continuation: the same id, one new envelope.
    let seq = c.area(Some(a())).unwrap().last_sequence();
    let id = c
        .run_script(Some(a()), |s| s.spawn_continuation(k(3)))
        .unwrap()
        .unwrap();
    let twin_id = twin.run_script(|w| w.spawn_continuation(k(3))).unwrap();
    assert_eq!(id, twin_id);
    assert_eq!(c.area(Some(a())).unwrap().last_sequence() - seq, 1);
    let new_envelopes = c.area(Some(a())).unwrap().read_after(seq, 16).unwrap();
    assert_eq!(new_envelopes.len(), 1);
    assert_eq!(
        new_envelopes[0].payload,
        HistoryEvent::Spawned { entity: id }
    );
    assert_eq!(new_envelopes, twin.read_after(seq, 16).unwrap());
    assert_same(&c, &twin, "(ii)");

    // (iii) set_continuation: zero envelopes.
    let seq = c.area(Some(a())).unwrap().last_sequence();
    assert_eq!(
        c.run_script(Some(a()), |s| s.set_continuation(id, k(4))),
        Some(Ok(Ok(k(3))))
    );
    assert_eq!(
        twin.run_script(|w| w.set_continuation(id, k(4))),
        Ok(Ok(k(3)))
    );
    assert_eq!(c.area(Some(a())).unwrap().last_sequence() - seq, 0);
    assert!(c
        .area(Some(a()))
        .unwrap()
        .read_after(seq, 16)
        .unwrap()
        .is_empty());
    assert_same(&c, &twin, "(iii)");

    // (iv) two holders spawned and one despawned: drain order across holders.
    let seq = c.area(Some(a())).unwrap().last_sequence();
    let through_campaign = c.run_script(Some(a()), |s| {
        let p = s.spawn_continuation(k(5));
        let r = s.spawn_continuation(k(6));
        (p, r, s.despawn(y))
    });
    let through_twin = twin
        .run_script(|w| {
            let p = w.spawn_continuation(k(5));
            let r = w.spawn_continuation(k(6));
            (p, r, w.despawn(y))
        })
        .expect("the bare batch commits");
    assert_eq!(through_campaign, Some(Ok(through_twin)));
    let (p, r, despawned) = through_twin;
    assert!(despawned);
    assert_eq!(c.area(Some(a())).unwrap().last_sequence() - seq, 3);
    let new_envelopes = c.area(Some(a())).unwrap().read_after(seq, 16).unwrap();
    assert_eq!(
        new_envelopes
            .iter()
            .map(|envelope| envelope.payload.clone())
            .collect::<Vec<_>>(),
        vec![
            HistoryEvent::Spawned { entity: p },
            HistoryEvent::Spawned { entity: r },
            HistoryEvent::Despawned { entity: y },
        ]
    );
    for (index, envelope) in new_envelopes.iter().enumerate() {
        assert_eq!(envelope.seq, seq + 1 + index as u64);
    }
    let tick = c.area(Some(a())).unwrap().world().tick();
    assert!(new_envelopes.iter().all(|envelope| envelope.tick == tick));
    assert_eq!(new_envelopes, twin.read_after(seq, 16).unwrap());
    assert_same(&c, &twin, "(iv)");

    // (v) no change: zero envelopes.
    let seq = c.area(Some(a())).unwrap().last_sequence();
    assert_eq!(c.run_script(Some(a()), |_| 5), Some(Ok(5)));
    assert_eq!(twin.run_script(|_| 5), Ok(5));
    assert_eq!(c.area(Some(a())).unwrap().last_sequence() - seq, 0);
    assert!(c
        .area(Some(a()))
        .unwrap()
        .read_after(seq, 16)
        .unwrap()
        .is_empty());
    assert_same(&c, &twin, "(v)");
}

/// Q7 helper: one refusal leaves everything byte-identical and drops the
/// staged quest and variable.
fn assert_refused(
    c: &mut Campaign,
    before: &(Vec<u8>, [u8; 32]),
    body: impl FnOnce(&mut StagedState),
) {
    let result = c.run_script(Some(a()), |s| {
        s.set_quest_state(q(), s1());
        body(s);
    });
    assert_eq!(result, Some(Err(HistoryError::NotScriptChange)));
    assert_eq!(snap(c), before.clone());
    assert_eq!(c.area(Some(a())).unwrap().world().quest_state(q()), None);
    assert_eq!(c.state().variable("test.flag"), None);
}

/// Q7 `a_refused_batch_changes_nothing` (Q-6, AT26 for scripts).
#[test]
fn a_refused_batch_changes_nothing() {
    let (h, x, _) = fixture();
    let mut c = Campaign::new(h);
    let before = snap(&c);

    // r1: a non-Spawned/Despawned drained payload.
    assert_refused(&mut c, &before, |s| {
        restage(s, |w, _| {
            let t = w.tick();
            w.events_mut().push(t, SimEvent::Died { entity: x });
        });
    });
    // r2: a holder spawned and despawned inside one batch.
    assert_refused(&mut c, &before, |s| {
        let id = s.spawn_continuation(k(1));
        s.despawn(id);
    });
    // r3: a plain entity despawned.
    assert_refused(&mut c, &before, |s| {
        s.despawn(x);
    });
    // r4: a tick.
    assert_refused(&mut c, &before, |s| {
        restage(s, |w, _| crpg_sim::tick(w));
    });
    // r5: a campaign variable staged.
    assert_refused(&mut c, &before, |s| {
        restage(s, |_, st| {
            st.set_variable("test.flag", DataValue::Bool(true));
        });
    });
    // r6: a tick and a campaign variable together.
    assert_refused(&mut c, &before, |s| {
        restage(s, |w, st| {
            crpg_sim::tick(w);
            st.set_variable("test.flag", DataValue::Bool(true));
        });
    });
    // r7: a replaced world.
    assert_refused(&mut c, &before, |s| {
        restage(s, |w, _| *w = World::new(99));
    });

    // r8: a panicking slice propagates and leaves the campaign byte-identical.
    let panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        c.run_script(Some(a()), |s: &mut StagedState| -> u8 {
            s.set_quest_state(q(), s1());
            panic!("slice fault")
        })
    }));
    assert!(panic.is_err());
    assert_eq!(snap(&c), before);
    assert_eq!(c.area(Some(a())).unwrap().world().quest_state(q()), None);

    // Control: a script-only batch commits.
    assert_eq!(
        c.run_script(Some(a()), |s| s.set_quest_state(q(), s1())),
        Some(Ok(None))
    );
    assert_eq!(c.quest_state(q()), Ok(Some(s1())));
}

/// Q8 `a_commit_refusal_is_returned_unchanged` (Q-6).
#[test]
fn a_commit_refusal_is_returned_unchanged() {
    let mut c = Campaign::new(h(7, a()));
    for _ in 0..MAX_HISTORY_EVENTS {
        let _ = c.area_mut(Some(a()), |area| area.spawn(EntityMeta {}).unwrap());
    }
    let before = snap(&c);
    assert_eq!(
        c.run_script(Some(a()), |s| {
            s.set_quest_state(q(), s1());
            s.spawn_continuation(k(1))
        }),
        Some(Err(HistoryError::EventLimit))
    );
    assert_eq!(snap(&c), before);
    assert_eq!(
        c.run_script(Some(a()), |s| s.set_quest_state(q(), s1())),
        Some(Ok(None))
    );
    assert_eq!(
        c.area(Some(a())).unwrap().last_sequence(),
        MAX_HISTORY_EVENTS as u64
    );
}

/// Q9 `a_batch_touches_only_its_area` (Q-7).
#[test]
fn a_batch_touches_only_its_area() {
    let mut c = Campaign::restore(CampaignState::new(), vec![h(7, a()), h(8, b())]).unwrap();
    let other = bytes(c.area(Some(b())).unwrap());
    assert!(matches!(
        c.run_script(Some(a()), |s| {
            s.set_quest_state(q(), s1());
            s.spawn_continuation(k(2))
        }),
        Some(Ok(_))
    ));
    assert_eq!(bytes(c.area(Some(b())).unwrap()), other);
    assert_eq!(
        c.area(Some(a())).unwrap().world().quest_state(q()),
        Some(s1())
    );
    assert_eq!(c.area(Some(b())).unwrap().world().quest_state(q()), None);
    assert_eq!(c.quest_state(q()), Err(CampaignQuestError::SeveralAreas));
    assert!(c.state().is_empty());
}

/// Q10 `a_batch_keeps_the_campaign_variables` (Q-5, Q-6).
#[test]
fn a_batch_keeps_the_campaign_variables() {
    let mut st = CampaignState::new();
    st.set_variable("test.flag", DataValue::Bool(true));
    let mut c = Campaign::restore(st.clone(), vec![h(7, a())]).unwrap();
    let mut twin = h(7, a());

    // (i) a quest batch succeeds and preserves the state.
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
    assert_ne!(campaign_hash(&c), history_hash(c.area(Some(a())).unwrap()));

    // (ii) a no-change batch succeeds and changes nothing.
    let before = snap(&c);
    assert_eq!(c.run_script(Some(a()), |_| 5), Some(Ok(5)));
    assert_eq!(snap(&c), before);
    assert_eq!(c.state(), &st);

    // (iii) each staged state change is refused and nothing publishes.
    let changes: [fn(&mut World, &mut CampaignState); 2] = [
        |_, t| {
            t.set_variable("test.flag", DataValue::Bool(false));
        },
        |_, t| *t = CampaignState::new(),
    ];
    for change in changes {
        let result = c.run_script(Some(a()), |s| {
            s.set_quest_state(q(), s2());
            restage(s, change);
        });
        assert_eq!(result, Some(Err(HistoryError::NotScriptChange)));
        assert_eq!(snap(&c), before);
        assert_eq!(c.state(), &st);
        assert_eq!(c.quest_state(q()), Ok(Some(s1())));
    }
}
