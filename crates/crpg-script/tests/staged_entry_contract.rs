//! Two keys for the T190a staged entry: rows V1–V5 of `tasks/T190.md`'s Tests
//! section, written from the contract's Notation, Shared interface, Behaviour
//! and Tests alone.
//!
//! Every assertion goes through the public API and `tests/support`: the
//! transitional `&mut World` adapter `advance`, the staged entry
//! `advance_staged`, and the `StagedState` reads. Expected values are written
//! out from the contract, never read back from a running slice. Rows V1 and V2
//! keep their `adapter_` prefix so F0c-2b2 can delete exactly them.

use std::panic::{catch_unwind, AssertUnwindSafe};

use crpg_core::{EntityId, Tick};
use crpg_data::{
    ActionCall, ActionParameter, ActionSignature, DataValue, EventGraph, NodeBody, Port, Trigger,
    ValueType,
};
use crpg_script::{
    AdvanceReport, BudgetLimit, CheckBinding, EffectBinding, Fault, HandlerError, Interpreter,
    Limits, PageContext, PageEffect, PageVocabulary, ScriptEvent, SliceCause, SliceOutcome,
    MAX_EXECUTION_UNITS, MAX_SLICES_PER_ADVANCE,
};
use crpg_sim::{
    state_hash, tick, CampaignState, QuestProgress, ScriptContinuation, StagedState, World,
};

#[allow(dead_code)]
mod support;
use support::*;

// ---------------------------------------------------------------------------
// Notation helpers (T190's Notation)
// ---------------------------------------------------------------------------

/// `snapshot(w)`: the world's JSON bytes and its `state_hash`.
fn snapshot(world: &World) -> (Vec<u8>, [u8; 32]) {
    (
        serde_json::to_vec(world).expect("the world serializes"),
        state_hash(world),
    )
}

/// `qp(q, s)`.
fn qp(quest: u128, state: u128) -> QuestProgress {
    QuestProgress {
        quest: uid(quest),
        state: uid(state),
    }
}

/// `st`: `CampaignState::new()` after
/// `set_variable("test.flag", DataValue::Bool(true))`.
fn st() -> CampaignState {
    let mut state = CampaignState::new();
    state.set_variable("test.flag", DataValue::Bool(true));
    state
}

/// A call with the given arguments.
fn call(action_id: &str, args: Vec<(&str, DataValue)>) -> ActionCall {
    ActionCall {
        action_id: action_id.to_owned(),
        args: args
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value))
            .collect(),
    }
}

/// An `action id` node body with no arguments.
fn action(id: &str) -> NodeBody {
    NodeBody::Action {
        call: call(id, vec![]),
    }
}

/// A `check id` node body with no arguments.
fn check(id: &str) -> NodeBody {
    NodeBody::Check {
        call: call(id, vec![]),
    }
}

/// A signature with the given required parameters.
fn signature(action_id: &str, parameters: Vec<(&str, ValueType)>) -> ActionSignature {
    ActionSignature {
        action_id: action_id.to_owned(),
        parameters: parameters
            .into_iter()
            .map(|(name, value_type)| ActionParameter {
                name: name.to_owned(),
                value_type,
                required: true,
            })
            .collect(),
    }
}

// ---------------------------------------------------------------------------
// V1's arms (Tests V1 (i)–(viii))
// ---------------------------------------------------------------------------

/// One `advance`/`advance_staged` call in an arm's sequence.
struct Step {
    /// The ticks run between the previous call and this one (between calls,
    /// `tick(&mut w)` and `restage(&mut s, |w, _| tick(w))`).
    ticks_before: u64,
    events: Vec<ScriptEvent>,
    limits: Limits,
}

/// The arms (i)–(vii) of V1; arm (viii) reuses every arm's pages.
#[derive(Debug, Clone, Copy)]
enum Arm {
    One,
    Two,
    Three,
    Four,
    Five,
    Six,
    Seven,
}

impl Arm {
    const ALL: [Arm; 7] = [
        Arm::One,
        Arm::Two,
        Arm::Three,
        Arm::Four,
        Arm::Five,
        Arm::Six,
        Arm::Seven,
    ];

    fn pages(self) -> Vec<EventGraph> {
        match self {
            // (i) `page(1, [node(101, set(Q, S1))])`.
            Arm::One => vec![page(1, vec![node(101, set(Q, S1))], vec![])],
            // (ii) `page(1, [101 wait(3) →Next 102 set(Q, S1)])`.
            Arm::Two => vec![page(
                1,
                vec![node(101, wait(3)), node(102, set(Q, S1))],
                vec![edge(101, Port::Next, 102)],
            )],
            // (iii) `page(1, [101 set(Q, S2)])`.
            Arm::Three => vec![page(1, vec![node(101, set(Q, S2))], vec![])],
            // (iv) no page is named; the stale holder's graph `uid(99)` is not
            // a page here, so arm (i)'s page set stands in and (viii) still
            // sees an empty report for it.
            Arm::Four => vec![page(1, vec![node(101, set(Q, S1))], vec![])],
            // (v) `page(1, [101 wait(1) →Next 102 set(Q, S2)])`.
            Arm::Five => vec![page(
                1,
                vec![node(101, wait(1)), node(102, set(Q, S2))],
                vec![edge(101, Port::Next, 102)],
            )],
            // (vi) `page(1, [101 set(Q, S1) →Next 102 wait(1)])`.
            Arm::Six => vec![page(
                1,
                vec![node(101, set(Q, S1)), node(102, wait(1))],
                vec![edge(101, Port::Next, 102)],
            )],
            // (vii) `page(1, [101 set(Q, S1)])` plus
            // `page_with_trigger(2, QuestStateChange { quest: Some(Q), state:
            // Some(S1) }, [201 set(Q2, S4)])`.
            Arm::Seven => vec![
                page(1, vec![node(101, set(Q, S1))], vec![]),
                page_with_trigger(
                    2,
                    Trigger::QuestStateChange {
                        quest: Some(uid(Q)),
                        state: Some(uid(S1)),
                    },
                    vec![node(201, set(Q2, S4))],
                    vec![],
                ),
            ],
        }
    }

    /// The arm's setup on `w0 = World::new(1)`, returning the holder it spawns,
    /// if any.
    fn setup(self, w0: &mut World) -> Option<EntityId> {
        match self {
            // (iv) `w0.spawn_continuation(ScriptContinuation { graph: uid(99),
            // node: uid(1), remaining: 0 })`.
            Arm::Four => Some(w0.spawn_continuation(ScriptContinuation {
                graph: uid(99),
                node: uid(1),
                remaining: 0,
            })),
            _ => None,
        }
    }

    fn steps(self) -> Vec<Step> {
        let call_on_death = Step {
            ticks_before: 0,
            events: vec![died(P)],
            limits: Limits::DEFAULT,
        };
        match self {
            Arm::One | Arm::Three | Arm::Seven => vec![call_on_death],
            // (ii) `[died(P)]`, then three ticks and `[]`.
            Arm::Two => vec![
                call_on_death,
                Step {
                    ticks_before: 3,
                    events: vec![],
                    limits: Limits::DEFAULT,
                },
            ],
            // (iv) `[]`.
            Arm::Four => vec![Step {
                ticks_before: 0,
                events: vec![],
                limits: Limits::DEFAULT,
            }],
            // (v) `[died(P)]`, then one tick and `[]`.
            Arm::Five => vec![
                call_on_death,
                Step {
                    ticks_before: 1,
                    events: vec![],
                    limits: Limits::DEFAULT,
                },
            ],
            // (vi) the arm names only its page and its lowered limits; the
            // page triggers on `died(P)`, so that is the call's event.
            Arm::Six => vec![Step {
                ticks_before: 0,
                events: vec![died(P)],
                limits: Limits::lowered(1, MAX_EXECUTION_UNITS, MAX_SLICES_PER_ADVANCE)
                    .expect("valid lowered limits"),
            }],
        }
    }
}

// ---------------------------------------------------------------------------
// V1/V4 runners
// ---------------------------------------------------------------------------

/// One call's observable result: its report, the world half's snapshot, and
/// the staged state's campaign half after the call.
struct CallResult {
    report: AdvanceReport,
    world: (Vec<u8>, [u8; 32]),
    /// `CampaignState::new()` on the adapter side: it has no campaign half.
    camp: CampaignState,
}

/// `w0 = World::new(1)` plus the arm's setup, and the holder that setup spawns.
fn w0(arm: Arm) -> (World, Option<EntityId>) {
    let mut world = World::new(1);
    let holder = arm.setup(&mut world);
    (world, holder)
}

/// The arm's calls with `advance_staged` on
/// `s = StagedState::new(w0, campaign)`, ticking `restage` between calls.
fn run_staged(arm: Arm, w0: World, campaign: CampaignState) -> (Vec<CallResult>, StagedState) {
    let interp = interpreter(arm.pages(), quests());
    let mut staged = StagedState::new(w0, campaign);
    let mut results = Vec::new();
    for step in arm.steps() {
        for _ in 0..step.ticks_before {
            restage(&mut staged, |w, _| tick(w));
        }
        let report = interp.advance_staged(&mut staged, &step.events, step.limits);
        results.push(CallResult {
            report,
            world: snapshot(staged.world()),
            camp: camp(&staged),
        });
    }
    (results, staged)
}

/// The arm's calls with the `advance` adapter on `w = w0`, ticking `w` between
/// calls.
fn run_adapter(arm: Arm, w0: World) -> Vec<CallResult> {
    let interp = interpreter(arm.pages(), quests());
    let mut world = w0;
    let mut results = Vec::new();
    for step in arm.steps() {
        for _ in 0..step.ticks_before {
            tick(&mut world);
        }
        let report = interp.advance(&mut world, &step.events, step.limits);
        results.push(CallResult {
            report,
            world: snapshot(&world),
            camp: CampaignState::new(),
        });
    }
    results
}

/// The outcome V1 names for each arm, plus each arm's holder checks.
fn assert_named(arm: Arm, holder: Option<EntityId>, results: &[CallResult], s: &StagedState) {
    match arm {
        // (i) `Completed`.
        Arm::One => {
            assert_eq!(results.len(), 1);
            assert_eq!(results[0].report.slices.len(), 1);
            assert_eq!(results[0].report.slices[0].outcome, SliceOutcome::Completed);
        }
        // (ii) `Suspended { remaining: 3 }`, then a `Resume` slice `Completed`
        // with the holder gone.
        Arm::Two => {
            assert_eq!(results.len(), 2);
            let holder = match &results[0].report.slices[0].outcome {
                SliceOutcome::Suspended {
                    remaining: 3,
                    holder,
                } => *holder,
                other => panic!("arm (ii) call 1: expected a 3-tick suspension, got {other:?}"),
            };
            let resumed = &results[1].report;
            assert_eq!(resumed.slices.len(), 1);
            assert_eq!(resumed.slices[0].cause, SliceCause::Resume { holder });
            assert_eq!(resumed.slices[0].outcome, SliceOutcome::Completed);
            assert!(!s.world().contains(holder), "arm (ii): the holder is gone");
        }
        // (iii) `Faulted(QuestMoveRefused { node: 101, quest: Q, from: None,
        // to: S2 })`.
        Arm::Three => {
            assert_eq!(results.len(), 1);
            assert_eq!(results[0].report.slices.len(), 1);
            assert_eq!(
                results[0].report.slices[0].outcome,
                SliceOutcome::Faulted(Fault::QuestMoveRefused {
                    node: uid(101),
                    quest: uid(Q),
                    from: None,
                    to: uid(S2),
                })
            );
        }
        // (iv) `Faulted(StaleContinuation { holder })`.
        Arm::Four => {
            let holder = holder.expect("arm (iv) spawns a holder");
            assert_eq!(results.len(), 1);
            assert_eq!(results[0].report.slices.len(), 1);
            assert_eq!(
                results[0].report.slices[0].outcome,
                SliceOutcome::Faulted(Fault::StaleContinuation { holder })
            );
        }
        // (v) `Suspended { remaining: 1 }`, then the resume faults
        // `QuestMoveRefused` and the holder is gone.
        Arm::Five => {
            assert_eq!(results.len(), 2);
            let holder = match &results[0].report.slices[0].outcome {
                SliceOutcome::Suspended {
                    remaining: 1,
                    holder,
                } => *holder,
                other => panic!("arm (v) call 1: expected a 1-tick suspension, got {other:?}"),
            };
            let resumed = &results[1].report;
            assert_eq!(resumed.slices.len(), 1);
            assert_eq!(resumed.slices[0].cause, SliceCause::Resume { holder });
            assert_eq!(
                resumed.slices[0].outcome,
                SliceOutcome::Faulted(Fault::QuestMoveRefused {
                    node: uid(102),
                    quest: uid(Q),
                    from: None,
                    to: uid(S2),
                })
            );
            assert!(!s.world().contains(holder), "arm (v): the holder is gone");
        }
        // (vi) `Faulted(Budget { node: 102, limit: NodeDispatches })`.
        Arm::Six => {
            assert_eq!(results.len(), 1);
            assert_eq!(results[0].report.slices.len(), 1);
            assert_eq!(
                results[0].report.slices[0].outcome,
                SliceOutcome::Faulted(Fault::Budget {
                    node: uid(102),
                    limit: BudgetLimit::NodeDispatches,
                })
            );
        }
        // (vii) two `Completed` slices, with `raised == [QuestEntered(Q, S1),
        // QuestEntered(Q2, S4)]`.
        Arm::Seven => {
            assert_eq!(results.len(), 1);
            let slices = &results[0].report.slices;
            assert_eq!(slices.len(), 2);
            assert!(
                slices
                    .iter()
                    .all(|slice| slice.outcome == SliceOutcome::Completed),
                "arm (vii): both slices complete"
            );
            assert_eq!(
                results[0].report.raised,
                vec![
                    ScriptEvent::QuestEntered {
                        quest: uid(Q),
                        state: uid(S1),
                    },
                    ScriptEvent::QuestEntered {
                        quest: uid(Q2),
                        state: uid(S4),
                    },
                ]
            );
        }
    }
}

// ---------------------------------------------------------------------------
// V1
// ---------------------------------------------------------------------------

/// V1 `adapter_and_staged_entry_give_equal_reports_and_worlds` (B-1, B-2).
#[test]
fn adapter_and_staged_entry_give_equal_reports_and_worlds() {
    for arm in Arm::ALL {
        let (w0, holder) = w0(arm);
        let adapter = run_adapter(arm, w0.clone());
        let (staged, s) = run_staged(arm, w0, CampaignState::new());
        assert_eq!(adapter.len(), staged.len(), "arm {arm:?}: the call count");
        for (call, (a, b)) in adapter.iter().zip(&staged).enumerate() {
            assert_eq!(
                a.report, b.report,
                "arm {arm:?} call {call}: the reports differ"
            );
            assert_eq!(
                a.world, b.world,
                "arm {arm:?} call {call}: the world halves differ"
            );
            assert_eq!(
                b.camp,
                CampaignState::new(),
                "arm {arm:?} call {call}: the campaign half moved"
            );
        }
        assert_named(arm, holder, &staged, &s);
    }

    // (viii) Any arm's pages with `[]` and no holder: an empty report.
    for arm in Arm::ALL {
        let interp = interpreter(arm.pages(), quests());
        let mut world = World::new(1);
        let mut staged = stage(World::new(1));
        let on_world = interp.advance(&mut world, &[], Limits::DEFAULT);
        let on_staged = interp.advance_staged(&mut staged, &[], Limits::DEFAULT);
        assert!(
            on_world.slices.is_empty() && on_world.raised.is_empty(),
            "arm {arm:?}: the adapter report is not empty"
        );
        assert!(
            on_staged.slices.is_empty() && on_staged.raised.is_empty(),
            "arm {arm:?}: the staged report is not empty"
        );
        assert_eq!(on_world, on_staged, "arm {arm:?}: the reports differ");
        assert_eq!(
            snapshot(&world),
            snapshot(staged.world()),
            "arm {arm:?}: the world halves differ"
        );
        assert_eq!(camp(&staged), CampaignState::new());
    }
}

// ---------------------------------------------------------------------------
// V2
// ---------------------------------------------------------------------------

/// The trusted `test.boom` effect (no parameters): its handler panics.
fn test_boom(
    _context: &PageContext<'_>,
    _call: &ActionCall,
) -> Result<Vec<PageEffect>, HandlerError> {
    panic!("test.boom panics");
}

/// A vocabulary with the `test.boom` effect.
fn vocab_boom() -> PageVocabulary {
    PageVocabulary::new(
        vec![EffectBinding {
            signature: signature("test.boom", vec![]),
            handler: test_boom,
        }],
        vec![],
    )
    .expect("valid vocabulary")
}

/// V2 `adapter_leaves_the_world_unchanged_when_a_page_panics` (B-2).
#[test]
fn adapter_leaves_the_world_unchanged_when_a_page_panics() {
    let interp = Interpreter::new(
        vec![
            page(1, vec![node(101, set(Q, S1))], vec![]),
            page(2, vec![node(201, action("test.boom"))], vec![]),
        ],
        &quests(),
        subject_index(),
        vocab_boom(),
    )
    .expect("the fixture pages are valid");
    let mut w = World::new(1);
    let before = snapshot(&w);

    let panicked = catch_unwind(AssertUnwindSafe(|| {
        interp.advance(&mut w, &[died(P)], Limits::DEFAULT);
    }));
    assert!(panicked.is_err(), "the panicking page unwinds");
    assert_eq!(snapshot(&w), before, "a panic leaves `*w` unchanged");

    // The control drops page 2: the call returns one `Completed` slice, and
    // `snapshot(&w) != before`.
    let control = Interpreter::new(
        vec![page(1, vec![node(101, set(Q, S1))], vec![])],
        &quests(),
        subject_index(),
        PageVocabulary::builtin(),
    )
    .expect("the fixture pages are valid");
    let report = control.advance(&mut w, &[died(P)], Limits::DEFAULT);
    assert_eq!(report.slices.len(), 1);
    assert_eq!(report.slices[0].outcome, SliceOutcome::Completed);
    assert_ne!(snapshot(&w), before, "the control changes the world");
}

// ---------------------------------------------------------------------------
// V3
// ---------------------------------------------------------------------------

/// V3 `a_panicking_page_keeps_earlier_slices_in_the_staged_state` (B-1).
#[test]
fn a_panicking_page_keeps_earlier_slices_in_the_staged_state() {
    let interp = Interpreter::new(
        vec![
            page(1, vec![node(101, set(Q, S1))], vec![]),
            page(2, vec![node(201, action("test.boom"))], vec![]),
        ],
        &quests(),
        subject_index(),
        vocab_boom(),
    )
    .expect("the fixture pages are valid");
    let mut s = stage(World::new(1));

    let panicked = catch_unwind(AssertUnwindSafe(|| {
        interp.advance_staged(&mut s, &[died(P)], Limits::DEFAULT);
    }));
    assert!(panicked.is_err(), "the panicking page unwinds");
    assert_eq!(
        s.quest_state(uid(Q)),
        Some(uid(S1)),
        "page 1's slice was published before page 2 panicked"
    );
}

// ---------------------------------------------------------------------------
// V4
// ---------------------------------------------------------------------------

/// V4 `every_slice_outcome_keeps_the_campaign_variables` (B-1). Runs V1's
/// arms (i)–(v) with `advance_staged` on `StagedState::new(w0.clone(), st.clone())`.
#[test]
fn every_slice_outcome_keeps_the_campaign_variables() {
    let st = st();
    for arm in [Arm::One, Arm::Two, Arm::Three, Arm::Four, Arm::Five] {
        let (w0, _) = w0(arm);
        let (with_st, _s) = run_staged(arm, w0.clone(), st.clone());
        // V1's staged side for that call: the same run on an empty campaign.
        let (v1_side, _s1) = run_staged(arm, w0, CampaignState::new());
        assert_eq!(with_st.len(), v1_side.len(), "arm {arm:?}: the call count");
        for (call, (a, b)) in with_st.iter().zip(&v1_side).enumerate() {
            assert_eq!(
                a.camp, st,
                "arm {arm:?} call {call}: the campaign variables are gone"
            );
            assert_eq!(
                a.report, b.report,
                "arm {arm:?} call {call}: the report differs from V1's staged side"
            );
            assert_eq!(
                a.world, b.world,
                "arm {arm:?} call {call}: the world half differs from V1's staged side"
            );
        }
    }
}

// ---------------------------------------------------------------------------
// V5
// ---------------------------------------------------------------------------

/// The trusted `test.sees` check (no parameters): true while the slice's
/// staged state holds `Q = S1` and its world is at `Tick::ZERO`.
fn test_sees(context: &PageContext<'_>, _call: &ActionCall) -> Result<bool, HandlerError> {
    Ok(context.quest_state(uid(Q)) == Some(uid(S1)) && context.world().tick() == Tick::ZERO)
}

/// A vocabulary with the `test.sees` check.
fn vocab_sees() -> PageVocabulary {
    PageVocabulary::new(
        vec![],
        vec![CheckBinding {
            signature: signature("test.sees", vec![]),
            handler: test_sees,
        }],
    )
    .expect("valid vocabulary")
}

/// V5 `a_check_sees_the_slices_staged_quest_and_world` (B-3). The page is
/// `page(1, [101 set(Q, S1) →Next 102 check test.sees; 102 →True 103 set(Q2,
/// S4); 102 →False 104 set(Q3, S5)])` on `[died(P)]`, with the noted edits.
#[test]
fn a_check_sees_the_slices_staged_quest_and_world() {
    // (a) On `stage(World::new(1))`.
    let interp = Interpreter::new(
        sees_pages(check("test.sees")),
        &quests(),
        subject_index(),
        vocab_sees(),
    )
    .expect("the fixture pages are valid");
    let mut s = stage(World::new(1));
    let report = interp.advance_staged(&mut s, &[died(P)], Limits::DEFAULT);
    assert_eq!(s.quests(), &[qp(Q, S1), qp(Q2, S4)]);
    assert_eq!(
        report.raised,
        vec![
            ScriptEvent::QuestEntered {
                quest: uid(Q),
                state: uid(S1),
            },
            ScriptEvent::QuestEntered {
                quest: uid(Q2),
                state: uid(S4),
            },
        ]
    );

    // (b) On a world ticked twice before `stage`.
    let interp = Interpreter::new(
        sees_pages(check("test.sees")),
        &quests(),
        subject_index(),
        vocab_sees(),
    )
    .expect("the fixture pages are valid");
    let mut w = World::new(1);
    tick(&mut w);
    tick(&mut w);
    let mut s = stage(w);
    let _ = interp.advance_staged(&mut s, &[died(P)], Limits::DEFAULT);
    assert_eq!(s.quests(), &[qp(Q, S1), qp(Q3, S5)]);

    // (c) With node 102 replaced by the built-in `is(Q, S1)`, on a fresh
    // stage: as (a).
    let interp = interpreter(sees_pages(is(Q, S1)), quests());
    let mut s = stage(World::new(1));
    let report = interp.advance_staged(&mut s, &[died(P)], Limits::DEFAULT);
    assert_eq!(s.quests(), &[qp(Q, S1), qp(Q2, S4)]);
    assert_eq!(
        report.raised,
        vec![
            ScriptEvent::QuestEntered {
                quest: uid(Q),
                state: uid(S1),
            },
            ScriptEvent::QuestEntered {
                quest: uid(Q2),
                state: uid(S4),
            },
        ]
    );

    // (d) With `test.sees` but no node 101 (the page starts at 102), on a
    // fresh stage.
    let interp = Interpreter::new(
        sees_pages_without_101(check("test.sees")),
        &quests(),
        subject_index(),
        vocab_sees(),
    )
    .expect("the fixture pages are valid");
    let mut s = stage(World::new(1));
    let _ = interp.advance_staged(&mut s, &[died(P)], Limits::DEFAULT);
    assert_eq!(s.quests(), &[qp(Q3, S5)]);
}

/// `page(1, [101 set(Q, S1) →Next 102 <at 102>; 102 →True 103 set(Q2, S4);
/// 102 →False 104 set(Q3, S5)])` with node 102's body chosen by the caller.
fn sees_pages(at_102: NodeBody) -> Vec<EventGraph> {
    vec![page(
        1,
        vec![
            node(101, set(Q, S1)),
            node(102, at_102),
            node(103, set(Q2, S4)),
            node(104, set(Q3, S5)),
        ],
        vec![
            edge(101, Port::Next, 102),
            edge(102, Port::True, 103),
            edge(102, Port::False, 104),
        ],
    )]
}

/// The same page without node 101: it starts at 102.
fn sees_pages_without_101(at_102: NodeBody) -> Vec<EventGraph> {
    vec![page(
        1,
        vec![
            node(102, at_102),
            node(103, set(Q2, S4)),
            node(104, set(Q3, S5)),
        ],
        vec![edge(102, Port::True, 103), edge(102, Port::False, 104)],
    )]
}
