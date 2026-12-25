//! T190a staged-entry tests: the staged entry, the transitional adapter,
//! `PageContext` over `StagedState`, and the campaign half across slices.

use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};

use crpg_core::{EntityId, Tick};
use crpg_data::{ActionCall, ActionSignature, DataValue, EventGraph, NodeBody, Port, Trigger};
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
use support::{
    camp, died, edge, eid, interpreter, is, node, page, page_with_trigger, quests, restage, set,
    stage, subject_index, uid, wait, P, Q, Q2, Q3, S1, S2, S4, S5,
};

const D: Limits = Limits::DEFAULT;

type Snapshot = (Vec<u8>, [u8; 32]);

type CallSeen = (AdvanceReport, Snapshot);

fn snapshot(world: &World) -> Snapshot {
    (
        serde_json::to_vec(world).expect("the world serializes"),
        state_hash(world),
    )
}

fn action_call(action_id: &str) -> ActionCall {
    ActionCall {
        action_id: action_id.to_owned(),
        args: BTreeMap::new(),
    }
}

fn no_param_signature(action_id: &str) -> ActionSignature {
    ActionSignature {
        action_id: action_id.to_owned(),
        parameters: Vec::new(),
    }
}

enum Setup {
    None,
    StaleHolder,
}

fn setup_world(setup: &Setup) -> World {
    let mut world = World::new(1);
    if let Setup::StaleHolder = setup {
        world.spawn_continuation(ScriptContinuation {
            graph: uid(99),
            node: uid(1),
            remaining: 0,
        });
    }
    world
}

#[derive(Clone)]
enum Step {
    Call {
        events: Vec<ScriptEvent>,
        limits: Limits,
        outcomes: Vec<SliceOutcome>,
        causes: Option<Vec<SliceCause>>,
        raised: Option<Vec<ScriptEvent>>,
        holders_gone: Vec<EntityId>,
    },
    Ticks(u32),
}

fn call(events: Vec<ScriptEvent>, limits: Limits, outcomes: Vec<SliceOutcome>) -> Step {
    Step::Call {
        events,
        limits,
        outcomes,
        causes: None,
        raised: None,
        holders_gone: Vec::new(),
    }
}

fn expect_causes(step: Step, causes: Vec<SliceCause>) -> Step {
    match step {
        Step::Call {
            events,
            limits,
            outcomes,
            raised,
            holders_gone,
            ..
        } => Step::Call {
            events,
            limits,
            outcomes,
            causes: Some(causes),
            raised,
            holders_gone,
        },
        other => other,
    }
}

fn expect_raised(step: Step, raised_events: Vec<ScriptEvent>) -> Step {
    match step {
        Step::Call {
            events,
            limits,
            outcomes,
            causes,
            holders_gone,
            ..
        } => Step::Call {
            events,
            limits,
            outcomes,
            causes,
            raised: Some(raised_events),
            holders_gone,
        },
        other => other,
    }
}

fn expect_holder_gone(step: Step, holder: EntityId) -> Step {
    match step {
        Step::Call {
            events,
            limits,
            outcomes,
            causes,
            raised,
            mut holders_gone,
        } => {
            holders_gone.push(holder);
            Step::Call {
                events,
                limits,
                outcomes,
                causes,
                raised,
                holders_gone,
            }
        }
        other => other,
    }
}

struct Arm {
    interp: Interpreter,
    setup: Setup,
    steps: Vec<Step>,
}

fn arms() -> Vec<Arm> {
    let lowered = Limits::lowered(1, MAX_EXECUTION_UNITS, MAX_SLICES_PER_ADVANCE)
        .expect("the lowered dispatch limit is valid");
    vec![
        // (i) a completed slice.
        Arm {
            interp: interpreter(vec![page(1, vec![node(101, set(Q, S1))], vec![])], quests()),
            setup: Setup::None,
            steps: vec![call(vec![died(P)], D, vec![SliceOutcome::Completed])],
        },
        // (ii) a wait suspends, then three ticks resume and complete.
        Arm {
            interp: interpreter(
                vec![page(
                    1,
                    vec![node(101, wait(3)), node(102, set(Q, S1))],
                    vec![edge(101, Port::Next, 102)],
                )],
                quests(),
            ),
            setup: Setup::None,
            steps: vec![
                call(
                    vec![died(P)],
                    D,
                    vec![SliceOutcome::Suspended {
                        holder: eid(0),
                        remaining: 3,
                    }],
                ),
                Step::Ticks(3),
                expect_holder_gone(
                    expect_causes(
                        call(vec![], D, vec![SliceOutcome::Completed]),
                        vec![SliceCause::Resume { holder: eid(0) }],
                    ),
                    eid(0),
                ),
            ],
        },
        // (iii) a refused quest move faults the slice.
        Arm {
            interp: interpreter(vec![page(1, vec![node(101, set(Q, S2))], vec![])], quests()),
            setup: Setup::None,
            steps: vec![call(
                vec![died(P)],
                D,
                vec![SliceOutcome::Faulted(Fault::QuestMoveRefused {
                    node: uid(101),
                    quest: uid(Q),
                    from: None,
                    to: uid(S2),
                })],
            )],
        },
        // (iv) a due stale holder faults.
        Arm {
            interp: interpreter(vec![], quests()),
            setup: Setup::StaleHolder,
            steps: vec![call(
                vec![],
                D,
                vec![SliceOutcome::Faulted(Fault::StaleContinuation {
                    holder: eid(0),
                })],
            )],
        },
        // (v) a resume faults and ends its holder.
        Arm {
            interp: interpreter(
                vec![page(
                    1,
                    vec![node(101, wait(1)), node(102, set(Q, S2))],
                    vec![edge(101, Port::Next, 102)],
                )],
                quests(),
            ),
            setup: Setup::None,
            steps: vec![
                call(
                    vec![died(P)],
                    D,
                    vec![SliceOutcome::Suspended {
                        holder: eid(0),
                        remaining: 1,
                    }],
                ),
                Step::Ticks(1),
                expect_holder_gone(
                    call(
                        vec![],
                        D,
                        vec![SliceOutcome::Faulted(Fault::QuestMoveRefused {
                            node: uid(102),
                            quest: uid(Q),
                            from: None,
                            to: uid(S2),
                        })],
                    ),
                    eid(0),
                ),
            ],
        },
        // (vi) a lowered dispatch budget faults at node 102.
        Arm {
            interp: interpreter(
                vec![page(
                    1,
                    vec![node(101, set(Q, S1)), node(102, wait(1))],
                    vec![edge(101, Port::Next, 102)],
                )],
                quests(),
            ),
            setup: Setup::None,
            steps: vec![call(
                vec![died(P)],
                lowered,
                vec![SliceOutcome::Faulted(Fault::Budget {
                    node: uid(102),
                    limit: BudgetLimit::NodeDispatches,
                })],
            )],
        },
        // (vii) two completed slices with raised quest events.
        Arm {
            interp: interpreter(
                vec![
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
                quests(),
            ),
            setup: Setup::None,
            steps: vec![expect_raised(
                call(
                    vec![died(P)],
                    D,
                    vec![SliceOutcome::Completed, SliceOutcome::Completed],
                ),
                vec![
                    ScriptEvent::QuestEntered {
                        quest: uid(Q),
                        state: uid(S1),
                    },
                    ScriptEvent::QuestEntered {
                        quest: uid(Q2),
                        state: uid(S4),
                    },
                ],
            )],
        },
        // (viii) no events and no holder gives an empty report.
        Arm {
            interp: interpreter(vec![page(1, vec![node(101, set(Q, S1))], vec![])], quests()),
            setup: Setup::None,
            steps: vec![call(vec![], D, vec![])],
        },
    ]
}

fn check_call_report(report: &AdvanceReport, step: &Step) -> Vec<EntityId> {
    let Step::Call {
        outcomes,
        causes,
        raised,
        holders_gone,
        ..
    } = step
    else {
        return Vec::new();
    };
    if outcomes.is_empty() {
        assert_eq!(
            *report,
            AdvanceReport {
                slices: Vec::new(),
                raised: Vec::new(),
                skipped_firings: 0,
                deferred_resumes: 0,
            }
        );
    } else {
        let actual: Vec<SliceOutcome> = report
            .slices
            .iter()
            .map(|slice| slice.outcome.clone())
            .collect();
        assert_eq!(&actual, outcomes);
    }
    if let Some(causes) = causes {
        let actual: Vec<SliceCause> = report.slices.iter().map(|slice| slice.cause).collect();
        assert_eq!(&actual, causes);
    }
    if let Some(raised) = raised {
        assert_eq!(&report.raised, raised);
    }
    holders_gone.clone()
}

/// V1 `adapter_and_staged_entry_give_equal_reports_and_worlds` (B-1, B-2).
/// This test is deleted with the adapter by F0c-2b2.
#[test]
fn adapter_and_staged_entry_give_equal_reports_and_worlds() {
    for arm in arms() {
        let mut w = setup_world(&arm.setup);
        let mut s = stage(w.clone());
        for step in &arm.steps {
            match step {
                Step::Ticks(count) => {
                    for _ in 0..*count {
                        tick(&mut w);
                        restage(&mut s, |world, _| tick(world));
                    }
                }
                Step::Call { events, limits, .. } => {
                    let adapter = arm.interp.advance(&mut w, events, *limits);
                    let staged = arm.interp.advance_staged(&mut s, events, *limits);
                    assert_eq!(adapter, staged);
                    assert_eq!(snapshot(&w), snapshot(s.world()));
                    assert_eq!(camp(&s), CampaignState::new());
                    let gone = check_call_report(&staged, step);
                    for holder in gone {
                        assert!(!w.contains(holder));
                        assert!(!s.world().contains(holder));
                    }
                }
            }
        }
    }
}

fn test_boom(
    _context: &PageContext<'_>,
    _call: &ActionCall,
) -> Result<Vec<PageEffect>, HandlerError> {
    panic!("test.boom");
}

fn boom_interpreter(pages: Vec<EventGraph>) -> Interpreter {
    let vocabulary = PageVocabulary::new(
        vec![EffectBinding {
            signature: no_param_signature("test.boom"),
            handler: test_boom,
        }],
        Vec::new(),
    )
    .expect("the boom vocabulary is valid");
    Interpreter::new(pages, &quests(), subject_index(), vocabulary)
        .expect("the boom pages are valid")
}

fn boom_pages() -> Vec<EventGraph> {
    vec![
        page(1, vec![node(101, set(Q, S1))], vec![]),
        page(
            2,
            vec![node(
                201,
                NodeBody::Action {
                    call: action_call("test.boom"),
                },
            )],
            vec![],
        ),
    ]
}

/// V2 `adapter_leaves_the_world_unchanged_when_a_page_panics` (B-2).
/// This test is deleted with the adapter by F0c-2b2.
#[test]
fn adapter_leaves_the_world_unchanged_when_a_page_panics() {
    let interp = boom_interpreter(boom_pages());
    let mut w = World::new(1);
    let before = snapshot(&w);

    let result = catch_unwind(AssertUnwindSafe(|| interp.advance(&mut w, &[died(P)], D)));
    assert!(result.is_err());
    assert_eq!(snapshot(&w), before);

    // Control: dropping page 2 completes one slice and changes the world.
    let control = boom_interpreter(vec![page(1, vec![node(101, set(Q, S1))], vec![])]);
    let report = control.advance(&mut w, &[died(P)], D);
    let outcomes: Vec<SliceOutcome> = report
        .slices
        .iter()
        .map(|slice| slice.outcome.clone())
        .collect();
    assert_eq!(outcomes, vec![SliceOutcome::Completed]);
    assert_ne!(snapshot(&w), before);
}

/// V3 `a_panicking_page_keeps_earlier_slices_in_the_staged_state` (B-1).
#[test]
fn a_panicking_page_keeps_earlier_slices_in_the_staged_state() {
    let interp = boom_interpreter(boom_pages());
    let mut s = stage(World::new(1));
    let result = catch_unwind(AssertUnwindSafe(|| {
        interp.advance_staged(&mut s, &[died(P)], D)
    }));
    assert!(result.is_err());
    assert_eq!(s.quest_state(uid(Q)), Some(uid(S1)));
}

fn test_campaign_state() -> CampaignState {
    let mut st = CampaignState::new();
    assert_eq!(st.set_variable("test.flag", DataValue::Bool(true)), None);
    st
}

fn run_staged_arm(arm: &Arm, campaign: CampaignState) -> Vec<CallSeen> {
    let w0 = setup_world(&arm.setup);
    let mut s = StagedState::new(w0, campaign.clone());
    let mut seen = Vec::new();
    for step in &arm.steps {
        match step {
            Step::Ticks(count) => {
                for _ in 0..*count {
                    restage(&mut s, |world, _| tick(world));
                }
            }
            Step::Call { events, limits, .. } => {
                let report = arm.interp.advance_staged(&mut s, events, *limits);
                assert_eq!(camp(&s), campaign);
                seen.push((report, snapshot(s.world())));
            }
        }
    }
    seen
}

/// V4 `every_slice_outcome_keeps_the_campaign_variables` (B-1).
#[test]
fn every_slice_outcome_keeps_the_campaign_variables() {
    let st = test_campaign_state();
    for arm in arms().into_iter().take(5) {
        let baseline = run_staged_arm(&arm, CampaignState::new());
        let with_campaign = run_staged_arm(&arm, st.clone());
        assert_eq!(baseline.len(), with_campaign.len());
        for (bare, carried) in baseline.iter().zip(with_campaign.iter()) {
            assert_eq!(bare.0, carried.0);
            assert_eq!(bare.1, carried.1);
        }
    }
}

fn test_sees(context: &PageContext<'_>, _call: &ActionCall) -> Result<bool, HandlerError> {
    Ok(context.quest_state(uid(Q)) == Some(uid(S1)) && context.world().tick() == Tick::ZERO)
}

fn sees_vocabulary() -> PageVocabulary {
    PageVocabulary::new(
        Vec::new(),
        vec![CheckBinding {
            signature: no_param_signature("test.sees"),
            handler: test_sees,
        }],
    )
    .expect("the sees vocabulary is valid")
}

fn check_page(check: NodeBody, start_at_101: bool) -> EventGraph {
    let mut nodes = Vec::new();
    let mut edges = Vec::new();
    if start_at_101 {
        nodes.push(node(101, set(Q, S1)));
        edges.push(edge(101, Port::Next, 102));
    }
    nodes.push(node(102, check));
    nodes.push(node(103, set(Q2, S4)));
    nodes.push(node(104, set(Q3, S5)));
    edges.push(edge(102, Port::True, 103));
    edges.push(edge(102, Port::False, 104));
    page(1, nodes, edges)
}

fn sees_check() -> NodeBody {
    NodeBody::Check {
        call: action_call("test.sees"),
    }
}

fn qp(quest: u128, state: u128) -> QuestProgress {
    QuestProgress {
        quest: uid(quest),
        state: uid(state),
    }
}

/// V5 `a_check_sees_the_slices_staged_quest_and_world` (B-3).
#[test]
fn a_check_sees_the_slices_staged_quest_and_world() {
    let raised = vec![
        ScriptEvent::QuestEntered {
            quest: uid(Q),
            state: uid(S1),
        },
        ScriptEvent::QuestEntered {
            quest: uid(Q2),
            state: uid(S4),
        },
    ];

    // (a) a fresh stage: the check sees node 101's staged quest and zero tick.
    let interp = Interpreter::new(
        vec![check_page(sees_check(), true)],
        &quests(),
        subject_index(),
        sees_vocabulary(),
    )
    .expect("the sees page is valid");
    let mut s = stage(World::new(1));
    let report = interp.advance_staged(&mut s, &[died(P)], D);
    assert_eq!(s.quests(), &[qp(Q, S1), qp(Q2, S4)]);
    assert_eq!(report.raised, raised);

    // (b) a world ticked twice before staging: the check takes the false edge.
    let mut world = World::new(1);
    tick(&mut world);
    tick(&mut world);
    let mut s = stage(world);
    interp.advance_staged(&mut s, &[died(P)], D);
    assert_eq!(s.quests(), &[qp(Q, S1), qp(Q3, S5)]);

    // (c) the built-in is(Q, S1) takes the true edge as in (a).
    let builtin = interpreter(vec![check_page(is(Q, S1), true)], quests());
    let mut s = stage(World::new(1));
    let report = builtin.advance_staged(&mut s, &[died(P)], D);
    assert_eq!(s.quests(), &[qp(Q, S1), qp(Q2, S4)]);
    assert_eq!(report.raised, raised);

    // (d) without node 101 the check is false on a fresh stage.
    let interp = Interpreter::new(
        vec![check_page(sees_check(), false)],
        &quests(),
        subject_index(),
        sees_vocabulary(),
    )
    .expect("the sees page is valid");
    let mut s = stage(World::new(1));
    interp.advance_staged(&mut s, &[died(P)], D);
    assert_eq!(s.quests(), &[qp(Q3, S5)]);
}
