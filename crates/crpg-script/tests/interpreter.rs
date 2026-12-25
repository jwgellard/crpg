//! Public acceptance for the event-page interpreter (T053b).
//!
//! Every assertion goes through public APIs: real authored IR (`crpg-data`),
//! real quest rules and a real `crpg-sim` `World`, and the `Interpreter`
//! built from the fixture in `support`. Expected values are written out from
//! the T053 contract, never read back from a running slice.

use std::collections::BTreeMap;

use crpg_core::Ulid;
use crpg_data::{
    page_actions, page_checks, ActionCall, ActionParameter, ActionSignature, DataValue, Edge,
    EventGraph, Node, NodeBody, Port, SignatureError, SignatureErrorCode, Subject, Trigger,
    ValueType,
};
use crpg_script::{
    CheckBinding, DuplicatePlacement, EffectBinding, Fault, HandlerError, Interpreter, Limits,
    PageContext, PageEffect, PageProblem, PageVocabulary, PlacementFacts, ScriptEvent, SliceCause,
    SliceOutcome, SliceReport, SubjectIndex, VocabularyError,
};
use crpg_sim::{
    state_hash, tick, CampaignState, EntityMeta, QuestProgress, ScriptContinuation, SimEvent,
    StagedState, World,
};

mod support;
use support::*;

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn snapshot(world: &World) -> (Vec<u8>, [u8; 32]) {
    (
        serde_json::to_vec(world).expect("the world serializes"),
        state_hash(world),
    )
}

fn assert_unchanged(staged: &StagedState, before: &(Vec<u8>, [u8; 32]), context: &str) {
    assert_eq!(
        *before,
        snapshot(staged.world()),
        "world changed: {context}"
    );
    assert_eq!(
        serde_json::to_vec(&camp(staged)).expect("the campaign serializes"),
        serde_json::to_vec(&CampaignState::new()).expect("the campaign serializes"),
        "campaign changed: {context}"
    );
}

fn qp(quest: u128, state: u128) -> QuestProgress {
    QuestProgress {
        quest: uid(quest),
        state: uid(state),
    }
}

fn death_placement(target: u128) -> Trigger {
    Trigger::Death {
        subject: Some(Subject::Placement {
            target: uid(target),
        }),
    }
}

fn death_prefab(target: u128) -> Trigger {
    Trigger::Death {
        subject: Some(Subject::Prefab {
            target: uid(target),
        }),
    }
}

fn death_tag(tag: &str) -> Trigger {
    Trigger::Death {
        subject: Some(Subject::Tag {
            tag: tag.to_owned(),
        }),
    }
}

fn death_any() -> Trigger {
    Trigger::Death {
        subject: Some(Subject::Any),
    }
}

fn death_none() -> Trigger {
    Trigger::Death { subject: None }
}

fn quest_change(quest: Option<u128>, state: Option<u128>) -> Trigger {
    Trigger::QuestStateChange {
        quest: quest.map(uid),
        state: state.map(uid),
    }
}

fn call(action_id: &str, args: Vec<(&str, DataValue)>) -> ActionCall {
    ActionCall {
        action_id: action_id.to_owned(),
        args: args
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value))
            .collect(),
    }
}

fn object_ref_arg(call: &ActionCall, name: &str) -> Result<Ulid, HandlerError> {
    match call.args.get(name) {
        Some(DataValue::ObjectRef(id)) => Ok(*id),
        _ => Err(HandlerError::Refused),
    }
}

// ---------------------------------------------------------------------------
// Extra trusted handlers (P8, P8b, P17)
// ---------------------------------------------------------------------------

fn test_many(
    _context: &PageContext<'_>,
    call: &ActionCall,
) -> Result<Vec<PageEffect>, HandlerError> {
    let count = match call.args.get("count") {
        Some(DataValue::Unsigned(count)) => *count,
        _ => return Err(HandlerError::Refused),
    };
    Ok((0..count)
        .map(|_| PageEffect::SetQuestState {
            quest: uid(Q),
            state: uid(S1),
        })
        .collect())
}

fn test_no(_context: &PageContext<'_>, _call: &ActionCall) -> Result<bool, HandlerError> {
    Err(HandlerError::Refused)
}

fn test_raw(
    _context: &PageContext<'_>,
    call: &ActionCall,
) -> Result<Vec<PageEffect>, HandlerError> {
    Ok(vec![PageEffect::SetQuestState {
        quest: object_ref_arg(call, "quest")?,
        state: object_ref_arg(call, "state")?,
    }])
}

fn no_effects(
    _context: &PageContext<'_>,
    _call: &ActionCall,
) -> Result<Vec<PageEffect>, HandlerError> {
    Ok(Vec::new())
}

fn always_true(_context: &PageContext<'_>, _call: &ActionCall) -> Result<bool, HandlerError> {
    Ok(true)
}

/// A vocabulary with the `test.many` effect and `test.no` check.
fn vocab_many_no() -> PageVocabulary {
    PageVocabulary::new(
        vec![EffectBinding {
            signature: signature("test.many", vec![("count", ValueType::Unsigned)]),
            handler: test_many,
        }],
        vec![CheckBinding {
            signature: signature("test.no", vec![]),
            handler: test_no,
        }],
    )
    .expect("valid vocabulary")
}

/// A vocabulary with the `test.raw` effect.
fn vocab_raw() -> PageVocabulary {
    PageVocabulary::new(
        vec![EffectBinding {
            signature: signature(
                "test.raw",
                vec![
                    ("quest", ValueType::ObjectRef),
                    ("state", ValueType::ObjectRef),
                ],
            ),
            handler: test_raw,
        }],
        vec![],
    )
    .expect("valid vocabulary")
}

/// Two different `SetQuestState` effects, applied in the authored order.
fn test_order(
    _context: &PageContext<'_>,
    _call: &ActionCall,
) -> Result<Vec<PageEffect>, HandlerError> {
    Ok(vec![
        PageEffect::SetQuestState {
            quest: uid(Q2),
            state: uid(S4),
        },
        PageEffect::SetQuestState {
            quest: uid(Q),
            state: uid(S1),
        },
    ])
}

/// A vocabulary with the `test.order` effect.
fn vocab_order() -> PageVocabulary {
    PageVocabulary::new(
        vec![EffectBinding {
            signature: signature("test.order", vec![]),
            handler: test_order,
        }],
        vec![],
    )
    .expect("valid vocabulary")
}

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
// P1
// ---------------------------------------------------------------------------

#[test]
fn mvp_page_completes_the_quest_on_death() {
    let mut staged = stage(World::new(1));
    staged.set_quest_state(uid(Q), uid(S1));
    let interp = interpreter(vec![page(1, vec![node(101, set(Q, S2))], vec![])], quests());

    let report = interp.advance_staged(&mut staged, &[died(P)], Limits::DEFAULT);
    assert_eq!(
        report.slices,
        vec![SliceReport {
            graph: uid(1),
            cause: SliceCause::Event { index: 0 },
            outcome: SliceOutcome::Completed,
            dispatches: 1,
            units: 2,
        }]
    );
    assert_eq!(
        report.raised,
        vec![ScriptEvent::QuestEntered {
            quest: uid(Q),
            state: uid(S2),
        }]
    );
    assert_eq!(staged.quests(), &[qp(Q, S2)]);
    assert_eq!(report.skipped_firings, 0);
    assert_eq!(report.deferred_resumes, 0);

    // Control: a non-matching placement and an empty event list run nothing.
    let mut other = stage(World::new(1));
    other.set_quest_state(uid(Q), uid(S1));
    let before = snapshot(other.world());
    let report = interp.advance_staged(&mut other, &[died(P2)], Limits::DEFAULT);
    assert!(report.slices.is_empty());
    assert_unchanged(&other, &before, "died(P2)");
    let report = interp.advance_staged(&mut other, &[], Limits::DEFAULT);
    assert!(report.slices.is_empty());
    assert_unchanged(&other, &before, "no events");
}

// ---------------------------------------------------------------------------
// P2
// ---------------------------------------------------------------------------

#[test]
fn subjects_match_placement_prefab_and_tag() {
    let g1 = page_with_trigger(1, death_placement(P), vec![node(101, set(Q, S1))], vec![]);
    let g2 = page_with_trigger(
        2,
        death_prefab(PREFAB_BOSS),
        vec![node(101, set(Q, S1))],
        vec![],
    );
    let g3 = page_with_trigger(3, death_tag("boss"), vec![node(101, set(Q, S1))], vec![]);

    let mut staged = stage(World::new(1));
    let interp = interpreter(vec![g1, g2, g3], quests());
    let report = interp.advance_staged(&mut staged, &[died(P)], Limits::DEFAULT);
    assert_eq!(
        report
            .slices
            .iter()
            .map(|slice| (slice.graph, slice.outcome.clone()))
            .collect::<Vec<_>>(),
        vec![
            (uid(1), SliceOutcome::Completed),
            (uid(2), SliceOutcome::Completed),
            (uid(3), SliceOutcome::Completed),
        ]
    );
    assert!(report
        .slices
        .iter()
        .all(|slice| slice.dispatches == 1 && slice.units == 2));
    assert_eq!(
        report.raised,
        vec![ScriptEvent::QuestEntered {
            quest: uid(Q),
            state: uid(S1),
        }]
    );

    // Non-matching placements and an unindexed placement run nothing.
    for event in [died(P2), died(13)] {
        let mut staged = stage(World::new(1));
        let report = interp.advance_staged(&mut staged, &[event], Limits::DEFAULT);
        assert!(report.slices.is_empty(), "event {event:?}");
    }

    // Control: a tag page for "wolfpack" fires on P2 only.
    let g3 = page_with_trigger(
        3,
        death_tag("wolfpack"),
        vec![node(101, set(Q, S1))],
        vec![],
    );
    let mut staged = stage(World::new(1));
    let interp = interpreter(vec![g3], quests());
    let report = interp.advance_staged(&mut staged, &[died(P2)], Limits::DEFAULT);
    assert_eq!(
        report
            .slices
            .iter()
            .map(|slice| slice.graph)
            .collect::<Vec<_>>(),
        vec![uid(3)]
    );

    // Pages and facts passed reversed give the same report.
    let g1 = page_with_trigger(1, death_placement(P), vec![node(101, set(Q, S1))], vec![]);
    let g2 = page_with_trigger(
        2,
        death_prefab(PREFAB_BOSS),
        vec![node(101, set(Q, S1))],
        vec![],
    );
    let g3 = page_with_trigger(3, death_tag("boss"), vec![node(101, set(Q, S1))], vec![]);
    let mut staged = stage(World::new(1));
    let forward = interpreter(vec![g1.clone(), g2.clone(), g3.clone()], quests());
    let forward = forward.advance_staged(&mut staged, &[died(P)], Limits::DEFAULT);
    let reversed_facts = SubjectIndex::new(vec![
        PlacementFacts {
            placement: uid(P2),
            prefab: uid(PREFAB_WOLF),
            tags: vec!["wolfpack".to_owned()],
        },
        PlacementFacts {
            placement: uid(P),
            prefab: uid(PREFAB_BOSS),
            tags: vec!["boss".to_owned()],
        },
    ])
    .expect("index");
    let reversed = Interpreter::new(
        vec![g3, g2, g1],
        &quests(),
        reversed_facts,
        PageVocabulary::builtin(),
    )
    .expect("pages");
    let mut staged = stage(World::new(1));
    let reversed = reversed.advance_staged(&mut staged, &[died(P)], Limits::DEFAULT);
    assert_eq!(forward.slices, reversed.slices);
    assert_eq!(forward.raised, reversed.raised);
}

// ---------------------------------------------------------------------------
// P2b
// ---------------------------------------------------------------------------

#[test]
fn any_subject_matches_every_death() {
    let g1 = page_with_trigger(1, death_any(), vec![node(101, set(Q, S1))], vec![]);

    for placement in [P, P2, 13] {
        let mut staged = stage(World::new(1));
        let interp = interpreter(vec![g1.clone()], quests());
        let report = interp.advance_staged(&mut staged, &[died(placement)], Limits::DEFAULT);
        assert_eq!(
            report.slices,
            vec![SliceReport {
                graph: uid(1),
                cause: SliceCause::Event { index: 0 },
                outcome: SliceOutcome::Completed,
                dispatches: 1,
                units: 2,
            }]
        );
        assert_eq!(
            report.raised,
            vec![ScriptEvent::QuestEntered {
                quest: uid(Q),
                state: uid(S1),
            }]
        );
    }

    let mut staged = stage(World::new(1));
    let interp = interpreter(vec![g1.clone()], quests());
    let report = interp.advance_staged(&mut staged, &[died(P), died(P2)], Limits::DEFAULT);
    assert_eq!(
        report
            .slices
            .iter()
            .map(|slice| slice.cause)
            .collect::<Vec<_>>(),
        vec![
            SliceCause::Event { index: 0 },
            SliceCause::Event { index: 1 }
        ]
    );
    assert_eq!(
        report.raised,
        vec![ScriptEvent::QuestEntered {
            quest: uid(Q),
            state: uid(S1),
        }]
    );
    assert_eq!(staged.quests(), &[qp(Q, S1)]);

    // Controls: a quest event and an empty list run nothing.
    let mut staged = stage(World::new(1));
    let report = interp.advance_staged(
        &mut staged,
        &[ScriptEvent::QuestEntered {
            quest: uid(Q),
            state: uid(S1),
        }],
        Limits::DEFAULT,
    );
    assert!(report.slices.is_empty());
    let report = interp.advance_staged(&mut staged, &[], Limits::DEFAULT);
    assert!(report.slices.is_empty());

    // An empty subject is refused at startup.
    let no_subject = page_with_trigger(1, death_none(), vec![node(101, set(Q, S1))], vec![]);
    let err = Interpreter::new(
        vec![no_subject],
        &quests(),
        subject_index(),
        PageVocabulary::builtin(),
    )
    .expect_err("a missing subject is refused");
    assert_eq!(err.len(), 1);
    assert_eq!(err[0].to_string(), "missing_subject at /entry/subject");
}

// ---------------------------------------------------------------------------
// P3
// ---------------------------------------------------------------------------

#[test]
fn quest_trigger_runs_on_raised_and_fed_events() {
    let g1 = page(1, vec![node(101, set(Q, S1))], vec![]);
    let g2 = page_with_trigger(
        2,
        quest_change(Some(Q), Some(S1)),
        vec![node(102, set(Q2, S4))],
        vec![],
    );
    let mut staged = stage(World::new(1));
    let interp = interpreter(vec![g1, g2], quests());
    let report = interp.advance_staged(&mut staged, &[died(P)], Limits::DEFAULT);
    assert_eq!(
        report
            .slices
            .iter()
            .map(|slice| (slice.graph, slice.cause))
            .collect::<Vec<_>>(),
        vec![
            (uid(1), SliceCause::Event { index: 0 }),
            (uid(2), SliceCause::Event { index: 1 }),
        ]
    );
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
    assert_eq!(staged.quests(), &[qp(Q, S1), qp(Q2, S4)]);

    // Control: feeding the quest event directly runs only G2.
    let g2 = page_with_trigger(
        2,
        quest_change(Some(Q), Some(S1)),
        vec![node(102, set(Q2, S4))],
        vec![],
    );
    let mut staged = stage(World::new(1));
    let interp = interpreter(vec![g2], quests());
    let report = interp.advance_staged(
        &mut staged,
        &[ScriptEvent::QuestEntered {
            quest: uid(Q),
            state: uid(S1),
        }],
        Limits::DEFAULT,
    );
    assert_eq!(
        report
            .slices
            .iter()
            .map(|slice| (slice.graph, slice.cause))
            .collect::<Vec<_>>(),
        vec![(uid(2), SliceCause::Event { index: 0 })]
    );
    assert_eq!(staged.quests(), &[qp(Q2, S4)]);
}

// ---------------------------------------------------------------------------
// P4
// ---------------------------------------------------------------------------

#[test]
fn checks_and_authored_order() {
    // is(Q,S1) -true-> set(Q,S2), world Q = S1.
    let n1 = node(101, is(Q, S1));
    let n2 = node(102, set(Q, S2));
    let page_1 = page(1, vec![n1, n2], vec![edge(101, Port::True, 102)]);
    let mut staged = stage(World::new(1));
    staged.set_quest_state(uid(Q), uid(S1));
    let interp = interpreter(vec![page_1], quests());
    let report = interp.advance_staged(&mut staged, &[died(P)], Limits::DEFAULT);
    assert_eq!(report.slices.len(), 1);
    assert_eq!(report.slices[0].outcome, SliceOutcome::Completed);
    assert_eq!(
        (report.slices[0].dispatches, report.slices[0].units),
        (2, 3)
    );
    assert_eq!(staged.quest_state(uid(Q)), Some(uid(S2)));

    // Control: Q unset -> the check fails, no true edge -> Completed 1, 1.
    let n1 = node(101, is(Q, S1));
    let n2 = node(102, set(Q, S2));
    let page_1 = page(1, vec![n1, n2], vec![edge(101, Port::True, 102)]);
    let mut staged = stage(World::new(1));
    let interp = interpreter(vec![page_1], quests());
    let report = interp.advance_staged(&mut staged, &[died(P)], Limits::DEFAULT);
    assert_eq!(report.slices[0].outcome, SliceOutcome::Completed);
    assert_eq!(
        (report.slices[0].dispatches, report.slices[0].units),
        (1, 1)
    );
    assert!(staged.quests().is_empty());

    // Adding a false edge: Q unset -> set(Q2,S4).
    let n1 = node(101, is(Q, S1));
    let n2 = node(102, set(Q, S2));
    let n3 = node(103, set(Q2, S4));
    let page_1 = page(
        1,
        vec![n1, n2, n3],
        vec![edge(101, Port::True, 102), edge(101, Port::False, 103)],
    );
    let mut staged = stage(World::new(1));
    let interp = interpreter(vec![page_1], quests());
    let report = interp.advance_staged(&mut staged, &[died(P)], Limits::DEFAULT);
    assert_eq!(report.slices[0].outcome, SliceOutcome::Completed);
    assert_eq!(
        (report.slices[0].dispatches, report.slices[0].units),
        (2, 3)
    );
    assert_eq!(staged.quests(), &[qp(Q2, S4)]);

    // Two actions in authored order.
    let n1 = node(101, set(Q, S1));
    let n2 = node(102, set(Q, S2));
    let page_2 = page(2, vec![n1, n2], vec![edge(101, Port::Next, 102)]);
    let mut staged = stage(World::new(1));
    let interp = interpreter(vec![page_2], quests());
    let report = interp.advance_staged(&mut staged, &[died(P)], Limits::DEFAULT);
    assert_eq!(report.slices[0].outcome, SliceOutcome::Completed);
    assert_eq!(
        (report.slices[0].dispatches, report.slices[0].units),
        (2, 4)
    );
    assert_eq!(
        report.raised,
        vec![
            ScriptEvent::QuestEntered {
                quest: uid(Q),
                state: uid(S1),
            },
            ScriptEvent::QuestEntered {
                quest: uid(Q),
                state: uid(S2),
            },
        ]
    );

    // Swapped: the first move is refused.
    let n1 = node(101, set(Q, S2));
    let n2 = node(102, set(Q, S1));
    let page_3 = page(3, vec![n1, n2], vec![edge(101, Port::Next, 102)]);
    let mut staged = stage(World::new(1));
    let interp = interpreter(vec![page_3], quests());
    let report = interp.advance_staged(&mut staged, &[died(P)], Limits::DEFAULT);
    assert_eq!(
        report.slices[0].outcome,
        SliceOutcome::Faulted(Fault::QuestMoveRefused {
            node: uid(101),
            quest: uid(Q),
            from: None,
            to: uid(S2),
        })
    );
    assert_eq!(
        (report.slices[0].dispatches, report.slices[0].units),
        (1, 2)
    );
    assert!(staged.quests().is_empty());
}

// ---------------------------------------------------------------------------
// P5
// ---------------------------------------------------------------------------

#[test]
fn a_refused_move_discards_the_whole_slice() {
    let n1 = node(101, set(Q2, S4));
    let n2 = node(102, set(Q, S2));
    let page_1 = page(1, vec![n1, n2], vec![edge(101, Port::Next, 102)]);
    let mut staged = stage(World::new(1));
    let before = snapshot(staged.world());
    let interp = interpreter(vec![page_1], quests());
    let report = interp.advance_staged(&mut staged, &[died(P)], Limits::DEFAULT);
    assert_eq!(
        report.slices[0].outcome,
        SliceOutcome::Faulted(Fault::QuestMoveRefused {
            node: uid(102),
            quest: uid(Q),
            from: None,
            to: uid(S2),
        })
    );
    assert_eq!(
        (report.slices[0].dispatches, report.slices[0].units),
        (2, 4)
    );
    assert!(report.raised.is_empty());
    assert_unchanged(&staged, &before, "faulted slice");

    // Control: Q = S1 lets both moves succeed.
    let n1 = node(101, set(Q2, S4));
    let n2 = node(102, set(Q, S2));
    let page_1 = page(1, vec![n1, n2], vec![edge(101, Port::Next, 102)]);
    let mut staged = stage(World::new(1));
    staged.set_quest_state(uid(Q), uid(S1));
    let interp = interpreter(vec![page_1], quests());
    let report = interp.advance_staged(&mut staged, &[died(P)], Limits::DEFAULT);
    assert_eq!(report.slices[0].outcome, SliceOutcome::Completed);
    assert_eq!(
        (report.slices[0].dispatches, report.slices[0].units),
        (2, 4)
    );
    assert_eq!(staged.quests(), &[qp(Q, S2), qp(Q2, S4)]);
}

// ---------------------------------------------------------------------------
// P6
// ---------------------------------------------------------------------------

#[test]
fn budgets_abort_exactly_at_the_limit() {
    // 1024 checks chained by true complete at the dispatch limit.
    let checks: Vec<Node> = (0..1024).map(|i| node(101 + i, is(Q, S1))).collect();
    let edges: Vec<Edge> = (0..1023)
        .map(|i| edge(101 + i, Port::True, 102 + i))
        .collect();
    let mut staged = stage(World::new(1));
    staged.set_quest_state(uid(Q), uid(S1));
    let interp = interpreter(vec![page(1, checks, edges)], quests());
    let report = interp.advance_staged(&mut staged, &[died(P)], Limits::DEFAULT);
    assert_eq!(report.slices[0].outcome, SliceOutcome::Completed);
    assert_eq!(
        (report.slices[0].dispatches, report.slices[0].units),
        (1024, 1024)
    );

    // 1025 checks abort on the 1025th dispatch.
    let checks: Vec<Node> = (0..1025).map(|i| node(101 + i, is(Q, S1))).collect();
    let edges: Vec<Edge> = (0..1024)
        .map(|i| edge(101 + i, Port::True, 102 + i))
        .collect();
    let mut staged = stage(World::new(1));
    staged.set_quest_state(uid(Q), uid(S1));
    let before = snapshot(staged.world());
    let interp = interpreter(vec![page(1, checks, edges)], quests());
    let report = interp.advance_staged(&mut staged, &[died(P)], Limits::DEFAULT);
    assert_eq!(
        report.slices[0].outcome,
        SliceOutcome::Faulted(Fault::Budget {
            node: uid(1125),
            limit: crpg_script::BudgetLimit::NodeDispatches,
        })
    );
    assert_eq!(
        (report.slices[0].dispatches, report.slices[0].units),
        (1025, 1024)
    );
    assert_unchanged(&staged, &before, "dispatch budget fault");

    // Execution units: 5 set actions fit 10 units; the 6th trips it.
    let limits = Limits::lowered(1024, 10, 256).expect("valid lowered limits");
    let sets: Vec<Node> = (0..5).map(|i| node(101 + i, set(Q, S1))).collect();
    let edges: Vec<Edge> = (0..4).map(|i| edge(101 + i, Port::Next, 102 + i)).collect();
    let mut staged = stage(World::new(1));
    staged.set_quest_state(uid(Q), uid(S1));
    let interp = interpreter(vec![page(1, sets, edges)], quests());
    let report = interp.advance_staged(&mut staged, &[died(P)], limits);
    assert_eq!(report.slices[0].outcome, SliceOutcome::Completed);
    assert_eq!(
        (report.slices[0].dispatches, report.slices[0].units),
        (5, 10)
    );

    let sets: Vec<Node> = (0..6).map(|i| node(101 + i, set(Q, S1))).collect();
    let edges: Vec<Edge> = (0..5).map(|i| edge(101 + i, Port::Next, 102 + i)).collect();
    let mut staged = stage(World::new(1));
    staged.set_quest_state(uid(Q), uid(S1));
    let interp = interpreter(vec![page(1, sets, edges)], quests());
    let report = interp.advance_staged(&mut staged, &[died(P)], limits);
    assert_eq!(
        report.slices[0].outcome,
        SliceOutcome::Faulted(Fault::Budget {
            node: uid(106),
            limit: crpg_script::BudgetLimit::ExecutionUnits,
        })
    );
    assert_eq!(
        (report.slices[0].dispatches, report.slices[0].units),
        (6, 11)
    );

    // lowered() bounds.
    assert_eq!(Limits::lowered(1024, 100_000, 256), Some(Limits::DEFAULT));
    assert_eq!(Limits::lowered(1025, 1, 1), None);
    assert_eq!(Limits::lowered(1, 100_001, 1), None);
    assert_eq!(Limits::lowered(1, 1, 257), None);
    assert_eq!(Limits::lowered(0, 1, 1), None);
}

// ---------------------------------------------------------------------------
// P7
// ---------------------------------------------------------------------------

#[test]
fn a_fault_touches_only_its_slice() {
    let g1 = page(1, vec![node(101, set(Q2, S4))], vec![]);
    let g2 = page(
        2,
        vec![node(102, is(Q, S1))],
        vec![edge(102, Port::True, 102)],
    );
    let g3 = page(3, vec![node(103, set(Q, S2))], vec![]);
    let mut staged = stage(World::new(1));
    staged.set_quest_state(uid(Q), uid(S1));
    let interp = interpreter(vec![g1, g2, g3], quests());
    let report = interp.advance_staged(&mut staged, &[died(P)], Limits::DEFAULT);
    assert_eq!(report.slices.len(), 3);
    assert_eq!(report.slices[0].outcome, SliceOutcome::Completed);
    assert_eq!(
        report.slices[1].outcome,
        SliceOutcome::Faulted(Fault::Budget {
            node: uid(102),
            limit: crpg_script::BudgetLimit::NodeDispatches,
        })
    );
    assert_eq!(
        (report.slices[1].dispatches, report.slices[1].units),
        (1025, 1024)
    );
    assert_eq!(report.slices[2].outcome, SliceOutcome::Completed);
    assert_eq!(staged.quests(), &[qp(Q, S2), qp(Q2, S4)]);
}

// ---------------------------------------------------------------------------
// P8
// ---------------------------------------------------------------------------

#[test]
fn handler_errors_and_the_effect_limit() {
    let count_page = |count: u64| {
        page(
            1,
            vec![node(
                101,
                NodeBody::Action {
                    call: call("test.many", vec![("count", DataValue::Unsigned(count))]),
                },
            )],
            vec![],
        )
    };

    // 32 effects fit exactly.
    let mut staged = stage(World::new(1));
    staged.set_quest_state(uid(Q), uid(S1));
    let interp = Interpreter::new(
        vec![count_page(32)],
        &quests(),
        subject_index(),
        vocab_many_no(),
    )
    .expect("pages");
    let report = interp.advance_staged(&mut staged, &[died(P)], Limits::DEFAULT);
    assert_eq!(report.slices[0].outcome, SliceOutcome::Completed);
    assert_eq!(
        (report.slices[0].dispatches, report.slices[0].units),
        (1, 33)
    );

    // 33 effects are over the limit.
    let mut staged = stage(World::new(1));
    staged.set_quest_state(uid(Q), uid(S1));
    let interp = Interpreter::new(
        vec![count_page(33)],
        &quests(),
        subject_index(),
        vocab_many_no(),
    )
    .expect("pages");
    let report = interp.advance_staged(&mut staged, &[died(P)], Limits::DEFAULT);
    assert_eq!(
        report.slices[0].outcome,
        SliceOutcome::Faulted(Fault::EffectLimit { node: uid(101) })
    );
    assert_eq!(
        (report.slices[0].dispatches, report.slices[0].units),
        (1, 1)
    );

    // test.no refuses.
    let no_page = page(
        1,
        vec![node(
            101,
            NodeBody::Check {
                call: call("test.no", vec![]),
            },
        )],
        vec![],
    );
    let mut staged = stage(World::new(1));
    staged.set_quest_state(uid(Q), uid(S1));
    let interp = Interpreter::new(vec![no_page], &quests(), subject_index(), vocab_many_no())
        .expect("pages");
    let report = interp.advance_staged(&mut staged, &[died(P)], Limits::DEFAULT);
    assert_eq!(
        report.slices[0].outcome,
        SliceOutcome::Faulted(Fault::Handler {
            node: uid(101),
            error: HandlerError::Refused,
        })
    );
    assert_eq!(
        (report.slices[0].dispatches, report.slices[0].units),
        (1, 1)
    );
}

// ---------------------------------------------------------------------------
// P8b
// ---------------------------------------------------------------------------

#[test]
fn unknown_quest_and_stale_state_effects_are_refused() {
    let raw_page = |quest: u128, state: u128| {
        page(
            1,
            vec![node(
                101,
                NodeBody::Action {
                    call: call(
                        "test.raw",
                        vec![
                            ("quest", DataValue::ObjectRef(uid(quest))),
                            ("state", DataValue::ObjectRef(uid(state))),
                        ],
                    ),
                },
            )],
            vec![],
        )
    };

    // No rule for u(99).
    let mut staged = stage(World::new(1));
    staged.set_quest_state(uid(Q), uid(S1));
    let before = snapshot(staged.world());
    let interp = Interpreter::new(
        vec![raw_page(99, S1)],
        &quests(),
        subject_index(),
        vocab_raw(),
    )
    .expect("pages");
    let report = interp.advance_staged(&mut staged, &[died(P)], Limits::DEFAULT);
    assert_eq!(
        report.slices[0].outcome,
        SliceOutcome::Faulted(Fault::QuestMoveRefused {
            node: uid(101),
            quest: uid(99),
            from: None,
            to: uid(S1),
        })
    );
    assert_eq!(
        (report.slices[0].dispatches, report.slices[0].units),
        (1, 2)
    );
    assert_unchanged(&staged, &before, "unknown quest");

    // Q set directly to a non-state: the state-not-in-states arm.
    let mut staged = stage(World::new(1));
    staged.set_quest_state(uid(Q), uid(98));
    let before = snapshot(staged.world());
    let interp = Interpreter::new(
        vec![raw_page(Q, 98)],
        &quests(),
        subject_index(),
        vocab_raw(),
    )
    .expect("pages");
    let report = interp.advance_staged(&mut staged, &[died(P)], Limits::DEFAULT);
    assert_eq!(
        report.slices[0].outcome,
        SliceOutcome::Faulted(Fault::QuestMoveRefused {
            node: uid(101),
            quest: uid(Q),
            from: Some(uid(98)),
            to: uid(98),
        })
    );
    assert_eq!(
        (report.slices[0].dispatches, report.slices[0].units),
        (1, 2)
    );
    assert_unchanged(&staged, &before, "state not in states");

    // Controls: a no-op and an allowed move.
    let mut staged = stage(World::new(1));
    staged.set_quest_state(uid(Q), uid(S1));
    let before = snapshot(staged.world());
    let interp = Interpreter::new(
        vec![raw_page(Q, S1)],
        &quests(),
        subject_index(),
        vocab_raw(),
    )
    .expect("pages");
    let report = interp.advance_staged(&mut staged, &[died(P)], Limits::DEFAULT);
    assert_eq!(report.slices[0].outcome, SliceOutcome::Completed);
    assert_eq!(
        (report.slices[0].dispatches, report.slices[0].units),
        (1, 2)
    );
    assert!(report.raised.is_empty());
    assert_unchanged(&staged, &before, "no-op move");

    let mut staged = stage(World::new(1));
    staged.set_quest_state(uid(Q), uid(S1));
    let interp = Interpreter::new(
        vec![raw_page(Q, S2)],
        &quests(),
        subject_index(),
        vocab_raw(),
    )
    .expect("pages");
    let report = interp.advance_staged(&mut staged, &[died(P)], Limits::DEFAULT);
    assert_eq!(report.slices[0].outcome, SliceOutcome::Completed);
    assert_eq!(
        report.raised,
        vec![ScriptEvent::QuestEntered {
            quest: uid(Q),
            state: uid(S2),
        }]
    );
}

// ---------------------------------------------------------------------------
// P9
// ---------------------------------------------------------------------------

#[test]
fn wait_suspends_commits_and_resumes() {
    let n1 = node(101, set(Q, S1));
    let n2 = node(102, wait(3));
    let n3 = node(103, set(Q, S2));
    let page_1 = page(
        1,
        vec![n1, n2, n3],
        vec![edge(101, Port::Next, 102), edge(102, Port::Next, 103)],
    );
    let mut staged = stage(World::new(1));
    for _ in 0..5 {
        restage(&mut staged, |w, _| tick(w));
    }
    let interp = interpreter(vec![page_1], quests());
    let report = interp.advance_staged(&mut staged, &[died(P)], Limits::DEFAULT);
    assert_eq!(
        report.slices[0].outcome,
        SliceOutcome::Suspended {
            holder: eid(0),
            remaining: 3,
        }
    );
    assert_eq!(
        (report.slices[0].dispatches, report.slices[0].units),
        (2, 3)
    );
    assert_eq!(staged.quests(), &[qp(Q, S1)]);
    assert_eq!(
        staged.world().continuations().get(eid(0)),
        Some(&ScriptContinuation {
            graph: uid(1),
            node: uid(102),
            remaining: 3,
        })
    );

    // Not due until after tick 8.
    for _ in 0..2 {
        restage(&mut staged, |w, _| tick(w));
        let report = interp.advance_staged(&mut staged, &[], Limits::DEFAULT);
        assert!(report.slices.is_empty(), "resumed too early");
    }
    restage(&mut staged, |w, _| tick(w));
    let report = interp.advance_staged(&mut staged, &[], Limits::DEFAULT);
    assert_eq!(report.slices.len(), 1);
    assert_eq!(
        report.slices[0].cause,
        SliceCause::Resume { holder: eid(0) }
    );
    assert_eq!(report.slices[0].outcome, SliceOutcome::Completed);
    assert_eq!(
        (report.slices[0].dispatches, report.slices[0].units),
        (1, 2)
    );
    assert_eq!(staged.quest_state(uid(Q)), Some(uid(S2)));
    assert!(staged.world().continuations().is_empty());
    assert!(!staged.world().contains(eid(0)));
}

// ---------------------------------------------------------------------------
// P10
// ---------------------------------------------------------------------------

#[test]
fn wait_zero_and_a_second_wait_keep_one_holder() {
    let n1 = node(101, wait(0));
    let n2 = node(102, wait(2));
    let n3 = node(103, set(Q, S1));
    let page_1 = page(
        1,
        vec![n1, n2, n3],
        vec![edge(101, Port::Next, 102), edge(102, Port::Next, 103)],
    );
    let mut staged = stage(World::new(1));
    let interp = interpreter(vec![page_1], quests());
    let report = interp.advance_staged(&mut staged, &[died(P)], Limits::DEFAULT);
    assert_eq!(report.slices.len(), 1);
    assert_eq!(
        report.slices[0].outcome,
        SliceOutcome::Suspended {
            holder: eid(0),
            remaining: 0,
        }
    );
    assert_eq!(
        (report.slices[0].dispatches, report.slices[0].units),
        (1, 1)
    );

    restage(&mut staged, |w, _| tick(w));
    let report = interp.advance_staged(&mut staged, &[], Limits::DEFAULT);
    assert_eq!(
        report.slices[0].outcome,
        SliceOutcome::Suspended {
            holder: eid(0),
            remaining: 2,
        }
    );
    assert_eq!(
        report.slices[0].cause,
        SliceCause::Resume { holder: eid(0) }
    );
    assert_eq!(
        (report.slices[0].dispatches, report.slices[0].units),
        (1, 1)
    );
    let len = staged.world().len();
    assert_eq!(staged.world().continuations().len(), 1);

    restage(&mut staged, |w, _| tick(w));
    restage(&mut staged, |w, _| tick(w));
    let report = interp.advance_staged(&mut staged, &[], Limits::DEFAULT);
    assert_eq!(report.slices[0].outcome, SliceOutcome::Completed);
    assert_eq!(
        (report.slices[0].dispatches, report.slices[0].units),
        (1, 2)
    );
    assert_eq!(staged.quest_state(uid(Q)), Some(uid(S1)));
    assert!(staged.world().continuations().is_empty());
    assert_eq!(staged.world().len(), len - 1, "the holder is despawned");
}

// ---------------------------------------------------------------------------
// P11
// ---------------------------------------------------------------------------

#[test]
fn a_faulted_resume_ends_its_continuation() {
    let n1 = node(101, wait(1));
    let n2 = node(102, set(Q, S2));
    let page_1 = page(1, vec![n1, n2], vec![edge(101, Port::Next, 102)]);
    let mut staged = stage(World::new(1));
    let interp = interpreter(vec![page_1], quests());
    let _ = interp.advance_staged(&mut staged, &[died(P)], Limits::DEFAULT);
    restage(&mut staged, |w, _| tick(w));
    let report = interp.advance_staged(&mut staged, &[], Limits::DEFAULT);
    assert_eq!(
        report.slices[0].outcome,
        SliceOutcome::Faulted(Fault::QuestMoveRefused {
            node: uid(102),
            quest: uid(Q),
            from: None,
            to: uid(S2),
        })
    );
    assert_eq!(
        (report.slices[0].dispatches, report.slices[0].units),
        (1, 2)
    );
    assert!(staged.world().continuations().is_empty());

    // Control: Q = S1 lets the resumed slice complete.
    let n1 = node(101, wait(1));
    let n2 = node(102, set(Q, S2));
    let page_1 = page(1, vec![n1, n2], vec![edge(101, Port::Next, 102)]);
    let mut staged = stage(World::new(1));
    staged.set_quest_state(uid(Q), uid(S1));
    let interp = interpreter(vec![page_1], quests());
    let _ = interp.advance_staged(&mut staged, &[died(P)], Limits::DEFAULT);
    restage(&mut staged, |w, _| tick(w));
    let report = interp.advance_staged(&mut staged, &[], Limits::DEFAULT);
    assert_eq!(report.slices[0].outcome, SliceOutcome::Completed);
    assert_eq!(
        (report.slices[0].dispatches, report.slices[0].units),
        (1, 2)
    );
}

// ---------------------------------------------------------------------------
// P12
// ---------------------------------------------------------------------------

#[test]
fn stale_continuations_are_removed_and_reported() {
    let n1 = node(101, set(Q, S1));
    let n2 = node(102, wait(3));
    let n3 = node(103, set(Q, S2));
    let page_1 = page(
        1,
        vec![n1, n2, n3],
        vec![edge(101, Port::Next, 102), edge(102, Port::Next, 103)],
    );
    let interp = interpreter(vec![page_1.clone()], quests());

    // An unknown graph.
    let mut staged = stage(World::new(1));
    let holder = staged.spawn_continuation(ScriptContinuation {
        graph: uid(99),
        node: uid(98),
        remaining: 0,
    });
    let report = interp.advance_staged(&mut staged, &[], Limits::DEFAULT);
    assert_eq!(
        report.slices,
        vec![SliceReport {
            graph: uid(99),
            cause: SliceCause::Resume { holder },
            outcome: SliceOutcome::Faulted(Fault::StaleContinuation { holder }),
            dispatches: 0,
            units: 0,
        }]
    );
    assert!(!staged.world().contains(holder));

    // An action node (not a wait).
    let mut staged = stage(World::new(1));
    let holder = staged.spawn_continuation(ScriptContinuation {
        graph: uid(1),
        node: uid(101),
        remaining: 0,
    });
    let report = interp.advance_staged(&mut staged, &[], Limits::DEFAULT);
    assert_eq!(
        report.slices[0].outcome,
        SliceOutcome::Faulted(Fault::StaleContinuation { holder })
    );
    assert!(!staged.world().contains(holder));

    // Control: a valid wait record resumes.
    let mut staged = stage(World::new(1));
    staged.set_quest_state(uid(Q), uid(S1));
    let holder = staged.spawn_continuation(ScriptContinuation {
        graph: uid(1),
        node: uid(102),
        remaining: 0,
    });
    let report = interp.advance_staged(&mut staged, &[], Limits::DEFAULT);
    assert_eq!(report.slices[0].cause, SliceCause::Resume { holder });
    assert_eq!(report.slices[0].outcome, SliceOutcome::Completed);
    assert_eq!(
        (report.slices[0].dispatches, report.slices[0].units),
        (1, 2)
    );
    assert_eq!(staged.quest_state(uid(Q)), Some(uid(S2)));
}

// ---------------------------------------------------------------------------
// P13
// ---------------------------------------------------------------------------

#[test]
fn save_and_load_mid_wait_is_identical() {
    let n1 = node(101, set(Q, S1));
    let n2 = node(102, wait(3));
    let n3 = node(103, set(Q, S2));
    let page_1 = page(
        1,
        vec![n1, n2, n3],
        vec![edge(101, Port::Next, 102), edge(102, Port::Next, 103)],
    );

    let mut left = stage(World::new(1));
    for _ in 0..5 {
        restage(&mut left, |w, _| tick(w));
    }
    let interp = interpreter(vec![page_1.clone()], quests());
    let _ = interp.advance_staged(&mut left, &[died(P)], Limits::DEFAULT);

    // Round-trip both halves and rebuild an identical interpreter.
    let (left_world, left_camp) = left.clone().into_parts();
    let world_bytes = serde_json::to_vec(&left_world).expect("serializes");
    let camp_bytes = serde_json::to_vec(&left_camp).expect("serializes");
    let world: World = serde_json::from_slice(&world_bytes).expect("loads");
    let camp_state: CampaignState = serde_json::from_slice(&camp_bytes).expect("loads");
    let mut right = StagedState::new(world, camp_state);
    assert_eq!(state_hash(left.world()), state_hash(right.world()));
    assert_eq!(
        serde_json::to_vec(&camp(&left)).expect("serializes"),
        serde_json::to_vec(&camp(&right)).expect("serializes")
    );
    let interp2 = interpreter(vec![page_1], quests());

    for _ in 0..3 {
        restage(&mut left, |w, _| tick(w));
        restage(&mut right, |w, _| tick(w));
        let l = interp.advance_staged(&mut left, &[], Limits::DEFAULT);
        let r = interp2.advance_staged(&mut right, &[], Limits::DEFAULT);
        assert_eq!(l, r);
        assert_eq!(state_hash(left.world()), state_hash(right.world()));
        assert_eq!(
            serde_json::to_vec(&camp(&left)).expect("serializes"),
            serde_json::to_vec(&camp(&right)).expect("serializes")
        );
    }
    assert_eq!(left.quest_state(uid(Q)), Some(uid(S2)));
}

// ---------------------------------------------------------------------------
// P14
// ---------------------------------------------------------------------------

#[test]
fn events_before_resumes_and_the_cap() {
    let limits = Limits::lowered(1024, 100_000, 3).expect("valid");
    let g4 = page_with_trigger(
        4,
        death_placement(P2),
        vec![node(140, wait(1)), node(141, set(Q, S1))],
        vec![edge(140, Port::Next, 141)],
    );
    let g1 = page(1, vec![node(101, set(Q2, S4))], vec![]);
    let g2 = page(2, vec![node(102, set(Q2, S4))], vec![]);

    let mut staged = stage(World::new(1));
    let e0 = staged.spawn_continuation(ScriptContinuation {
        graph: uid(4),
        node: uid(140),
        remaining: 0,
    });
    let e1 = staged.spawn_continuation(ScriptContinuation {
        graph: uid(4),
        node: uid(140),
        remaining: 0,
    });
    let interp = interpreter(vec![g1, g2, g4], quests());
    let report = interp.advance_staged(&mut staged, &[died(P), died(P)], limits);
    assert_eq!(
        report
            .slices
            .iter()
            .map(|slice| (slice.graph, slice.cause))
            .collect::<Vec<_>>(),
        vec![
            (uid(1), SliceCause::Event { index: 0 }),
            (uid(2), SliceCause::Event { index: 0 }),
            (uid(1), SliceCause::Event { index: 1 }),
        ]
    );
    assert!(report
        .slices
        .iter()
        .all(|slice| slice.outcome == SliceOutcome::Completed));
    assert_eq!(
        report.raised,
        vec![ScriptEvent::QuestEntered {
            quest: uid(Q2),
            state: uid(S4),
        }]
    );
    assert_eq!(report.skipped_firings, 1);
    assert_eq!(report.deferred_resumes, 2);
    assert!(staged.world().continuations().contains(e0));
    assert!(staged.world().continuations().contains(e1));

    // Then the two holders resume.
    let report = interp.advance_staged(&mut staged, &[], limits);
    assert_eq!(
        report
            .slices
            .iter()
            .map(|slice| (slice.cause, slice.outcome.clone()))
            .collect::<Vec<_>>(),
        vec![
            (SliceCause::Resume { holder: e0 }, SliceOutcome::Completed),
            (SliceCause::Resume { holder: e1 }, SliceOutcome::Completed),
        ]
    );
    assert_eq!(
        report.raised,
        vec![ScriptEvent::QuestEntered {
            quest: uid(Q),
            state: uid(S1),
        }]
    );

    // Default cap: 257 pages, 256 run, one firing skipped.
    let pages: Vec<EventGraph> = (0..257)
        .map(|i| page(10_001 + i, vec![node(101, set(Q, S1))], vec![]))
        .collect();
    let mut staged = stage(World::new(1));
    let interp = interpreter(pages, quests());
    let report = interp.advance_staged(&mut staged, &[died(P)], Limits::DEFAULT);
    assert_eq!(report.slices.len(), 256);
    assert_eq!(report.slices[0].graph, uid(10_001));
    assert_eq!(report.slices[255].graph, uid(10_256));
    assert_eq!(report.skipped_firings, 1);
}

// ---------------------------------------------------------------------------
// P14b
// ---------------------------------------------------------------------------

#[test]
fn faulted_and_stale_slices_count_against_the_cap() {
    let limits = Limits::lowered(1024, 100_000, 2).expect("valid");
    let g1 = page(1, vec![node(101, set(Q, S2))], vec![]);
    let g2 = page(2, vec![node(102, set(Q, S2))], vec![]);
    let g3 = page(3, vec![node(103, set(Q, S2))], vec![]);

    let mut staged = stage(World::new(1));
    let before = snapshot(staged.world());
    let interp = interpreter(vec![g1, g2, g3], quests());
    let report = interp.advance_staged(&mut staged, &[died(P)], limits);
    assert_eq!(report.slices.len(), 2);
    assert_eq!(
        report.slices[0].outcome,
        SliceOutcome::Faulted(Fault::QuestMoveRefused {
            node: uid(101),
            quest: uid(Q),
            from: None,
            to: uid(S2),
        })
    );
    assert_eq!(
        report.slices[1].outcome,
        SliceOutcome::Faulted(Fault::QuestMoveRefused {
            node: uid(102),
            quest: uid(Q),
            from: None,
            to: uid(S2),
        })
    );
    assert_eq!(report.skipped_firings, 1);
    assert!(report.raised.is_empty());
    assert_unchanged(&staged, &before, "faulted slices");

    // Stale slices also count: three holders, two resumed, one deferred.
    let mut staged = stage(World::new(1));
    let mut holders = Vec::new();
    for _ in 0..3 {
        holders.push(staged.spawn_continuation(ScriptContinuation {
            graph: uid(99),
            node: uid(98),
            remaining: 0,
        }));
    }
    let interp = interpreter(vec![], quests());
    let report = interp.advance_staged(&mut staged, &[], limits);
    assert_eq!(
        report
            .slices
            .iter()
            .map(|slice| (slice.cause, slice.outcome.clone()))
            .collect::<Vec<_>>(),
        vec![
            (
                SliceCause::Resume { holder: holders[0] },
                SliceOutcome::Faulted(Fault::StaleContinuation { holder: holders[0] })
            ),
            (
                SliceCause::Resume { holder: holders[1] },
                SliceOutcome::Faulted(Fault::StaleContinuation { holder: holders[1] })
            ),
        ]
    );
    assert_eq!(report.deferred_resumes, 1);
    assert!(staged.world().continuations().contains(holders[2]));
    assert!(!staged.world().continuations().contains(holders[0]));
    assert!(!staged.world().continuations().contains(holders[1]));
}

// ---------------------------------------------------------------------------
// P15
// ---------------------------------------------------------------------------

#[test]
fn a_runaway_quest_chain_stops_at_the_cap() {
    let g1 = page_with_trigger(
        1,
        quest_change(Some(Q3), Some(S5)),
        vec![node(101, set(Q3, S6))],
        vec![],
    );
    let g2 = page_with_trigger(
        2,
        quest_change(Some(Q3), Some(S6)),
        vec![node(102, set(Q3, S5))],
        vec![],
    );
    let mut staged = stage(World::new(1));
    staged.set_quest_state(uid(Q3), uid(S5));
    let interp = interpreter(vec![g1, g2], quests());
    let report = interp.advance_staged(
        &mut staged,
        &[ScriptEvent::QuestEntered {
            quest: uid(Q3),
            state: uid(S5),
        }],
        Limits::DEFAULT,
    );
    assert_eq!(report.slices.len(), 256);
    for (k, slice) in report.slices.iter().enumerate() {
        assert_eq!(slice.cause, SliceCause::Event { index: k });
        assert_eq!(slice.graph, uid(if k % 2 == 0 { 1 } else { 2 }));
        assert_eq!(slice.outcome, SliceOutcome::Completed);
    }
    assert_eq!(report.raised.len(), 256);
    assert_eq!(report.skipped_firings, 1);
    assert_eq!(staged.quest_state(uid(Q3)), Some(uid(S5)));
}

// ---------------------------------------------------------------------------
// P16
// ---------------------------------------------------------------------------

#[test]
fn startup_problems_are_collected_with_pointers() {
    let mut pages: Vec<EventGraph> = vec![
        // 201: missing subject.
        page_with_trigger(201, death_none(), vec![node(101, set(Q, S2))], vec![]),
        // 202: unknown placement.
        page_with_trigger(
            202,
            death_placement(13),
            vec![node(101, set(Q, S2))],
            vec![],
        ),
        // 203: unsupported trigger.
        page_with_trigger(
            203,
            Trigger::Timer { ticks: 1 },
            vec![node(101, set(Q, S2))],
            vec![],
        ),
        // 204: quest trigger missing state.
        page_with_trigger(
            204,
            quest_change(Some(Q), None),
            vec![node(101, set(Q, S2))],
            vec![],
        ),
        // 205: unknown quest.
        page_with_trigger(
            205,
            quest_change(Some(99), Some(S1)),
            vec![node(101, set(Q, S2))],
            vec![],
        ),
        // 206: unknown quest state.
        page_with_trigger(
            206,
            quest_change(Some(Q), Some(S4)),
            vec![node(101, set(Q, S2))],
            vec![],
        ),
        // 207: condition node.
        page_with_trigger(
            207,
            death_placement(P),
            vec![node(101, NodeBody::Condition { expr: "x".into() })],
            vec![],
        ),
        // 208: quest.set missing state at node 1.
        page_with_trigger(
            208,
            death_placement(P),
            vec![
                node(101, set(Q, S2)),
                node(
                    102,
                    NodeBody::Action {
                        call: call("quest.set", vec![("quest", DataValue::ObjectRef(uid(Q)))]),
                    },
                ),
            ],
            vec![],
        ),
        // 209: a check calling quest.set.
        page_with_trigger(
            209,
            death_placement(P),
            vec![node(
                101,
                NodeBody::Check {
                    call: set_call(Q, S2),
                },
            )],
            vec![],
        ),
        // 210: set(Q, S3) never allowed.
        page_with_trigger(210, death_placement(P), vec![node(101, set(Q, S3))], vec![]),
        // 211: is(Q, S4) unknown state.
        page_with_trigger(211, death_placement(P), vec![node(101, is(Q, S4))], vec![]),
    ];
    // 212: missing start.
    let mut p212 = page_with_trigger(212, death_placement(P), vec![node(101, set(Q, S2))], vec![]);
    p212.start = uid(999);
    pages.push(p212);
    // 213: duplicate node (node 1 repeats node 0's id), start also missing.
    let mut p213 = page_with_trigger(
        213,
        death_placement(P),
        vec![node(101, set(Q, S2)), node(101, set(Q, S2))],
        vec![],
    );
    p213.start = uid(999);
    pages.push(p213);
    // 214: dangling edge.
    pages.push(page_with_trigger(
        214,
        death_placement(P),
        vec![node(101, set(Q, S2))],
        vec![edge(101, Port::Next, 998)],
    ));
    // 215: an action's true edge.
    pages.push(page_with_trigger(
        215,
        death_placement(P),
        vec![node(101, set(Q, S2)), node(102, set(Q, S2))],
        vec![edge(101, Port::True, 102)],
    ));
    // 216: two next edges from one action.
    pages.push(page_with_trigger(
        216,
        death_placement(P),
        vec![
            node(101, set(Q, S2)),
            node(102, set(Q, S2)),
            node(103, set(Q, S2)),
        ],
        vec![edge(101, Port::Next, 102), edge(101, Port::Next, 103)],
    ));
    // 217: duplicate graph (twice).
    pages.push(page(217, vec![node(101, set(Q, S2))], vec![]));
    pages.push(page(217, vec![node(101, set(Q, S2))], vec![]));
    // 218..221: unsupported node bodies.
    pages.push(page_with_trigger(
        218,
        death_placement(P),
        vec![node(
            101,
            NodeBody::Branch {
                expr: "x".into(),
                cases: vec![],
            },
        )],
        vec![],
    ));
    pages.push(page_with_trigger(
        219,
        death_placement(P),
        vec![node(101, NodeBody::Sequence { nodes: vec![] })],
        vec![],
    ));
    pages.push(page_with_trigger(
        220,
        death_placement(P),
        vec![node(
            101,
            NodeBody::CallScript {
                script_id: "x".into(),
                args: BTreeMap::new(),
            },
        )],
        vec![],
    ));
    pages.push(page_with_trigger(
        221,
        death_placement(P),
        vec![node(
            101,
            NodeBody::CallGraph {
                graph_id: uid(1),
                args: BTreeMap::new(),
            },
        )],
        vec![],
    ));
    // 222: set(u(99), S1) unknown quest.
    pages.push(page_with_trigger(
        222,
        death_placement(P),
        vec![node(101, set(99, S1))],
        vec![],
    ));
    // 223, 224: quest trigger missing quest.
    pages.push(page_with_trigger(
        223,
        quest_change(None, Some(S1)),
        vec![node(101, set(Q, S2))],
        vec![],
    ));
    pages.push(page_with_trigger(
        224,
        quest_change(None, None),
        vec![node(101, set(Q, S2))],
        vec![],
    ));
    // 225, 226: unsupported triggers.
    pages.push(page_with_trigger(
        225,
        Trigger::AreaEnter,
        vec![node(101, set(Q, S2))],
        vec![],
    ));
    pages.push(page_with_trigger(
        226,
        Trigger::Custom { id: "x".into() },
        vec![node(101, set(Q, S2))],
        vec![],
    ));

    let err = Interpreter::new(pages, &quests(), subject_index(), PageVocabulary::builtin())
        .expect_err("every page is broken");
    let displays: Vec<String> = err.iter().map(|p| p.to_string()).collect();
    assert_eq!(
        displays,
        vec![
            "missing_subject at /entry/subject",
            "unknown_placement at /entry/subject/target",
            "unsupported_trigger at /entry/kind",
            "missing_subject at /entry/state",
            "unknown_quest at /entry/quest",
            "unknown_quest_state at /entry/state",
            "unsupported_node at /nodes/0/body/kind",
            "missing_argument at /nodes/1/body/call/args/state",
            "unknown_action at /nodes/0/body/call/action_id",
            "quest_move_never_allowed at /nodes/0/body/call/args/state",
            "unknown_quest_state at /nodes/0/body/call/args/state",
            "missing_start at /start",
            "duplicate_node at /nodes/1/id",
            "dangling_edge at /edges/0",
            "port_mismatch at /edges/0/port",
            "duplicate_port at /edges/1/port",
            "duplicate_graph at /",
            "unsupported_node at /nodes/0/body/kind",
            "unsupported_node at /nodes/0/body/kind",
            "unsupported_node at /nodes/0/body/kind",
            "unsupported_node at /nodes/0/body/kind",
            "unknown_quest at /nodes/0/body/call/args/quest",
            "missing_subject at /entry/quest",
            "missing_subject at /entry/quest",
            "unsupported_trigger at /entry/kind",
            "unsupported_trigger at /entry/kind",
        ]
    );

    // A Timer trigger beats a condition node.
    let err = Interpreter::new(
        vec![page_with_trigger(
            200,
            Trigger::Timer { ticks: 1 },
            vec![node(101, NodeBody::Condition { expr: "x".into() })],
            vec![],
        )],
        &quests(),
        subject_index(),
        PageVocabulary::builtin(),
    )
    .expect_err("broken");
    assert_eq!(err.len(), 1);
    assert_eq!(err[0].to_string(), "unsupported_trigger at /entry/kind");

    // A duplicated quest alone.
    let err = Interpreter::new(
        vec![],
        &[quest_q(), quest_q()],
        subject_index(),
        PageVocabulary::builtin(),
    )
    .expect_err("duplicated quest");
    assert_eq!(
        err,
        vec![PageProblem {
            object: uid(Q),
            pointer: String::new(),
            code: crpg_script::ProblemCode::DuplicateQuest,
        }]
    );

    // A duplicated quest plus a page referencing it.
    let err = Interpreter::new(
        vec![page(1, vec![node(101, set(Q, S2))], vec![])],
        &[quest_q(), quest_q()],
        subject_index(),
        PageVocabulary::builtin(),
    )
    .expect_err("duplicated quest");
    assert_eq!(
        err,
        vec![
            PageProblem {
                object: uid(1),
                pointer: "/nodes/0/body/call/args/quest".to_owned(),
                code: crpg_script::ProblemCode::UnknownQuest,
            },
            PageProblem {
                object: uid(Q),
                pointer: String::new(),
                code: crpg_script::ProblemCode::DuplicateQuest,
            },
        ]
    );

    // Control: P1's page alone is ok.
    Interpreter::new(
        vec![page(1, vec![node(101, set(Q, S2))], vec![])],
        &quests(),
        subject_index(),
        PageVocabulary::builtin(),
    )
    .expect("a valid page starts");
}

// ---------------------------------------------------------------------------
// P17
// ---------------------------------------------------------------------------

#[test]
fn vocabulary_and_index_startup() {
    // builtin() stores iterate exactly page_actions()/page_checks().
    let builtin = PageVocabulary::builtin();
    assert_eq!(
        builtin
            .actions()
            .iter()
            .map(|(id, sig)| (id.to_owned(), sig.clone()))
            .collect::<Vec<_>>(),
        page_actions()
            .into_iter()
            .map(|sig| (sig.action_id.clone(), sig))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        builtin
            .checks()
            .iter()
            .map(|(id, sig)| (id.to_owned(), sig.clone()))
            .collect::<Vec<_>>(),
        page_checks()
            .into_iter()
            .map(|sig| (sig.action_id.clone(), sig))
            .collect::<Vec<_>>()
    );

    // Binding quest.set again is a duplicate action.
    let quest_set_sig = page_actions().into_iter().next().expect("quest.set");
    let err = PageVocabulary::new(
        vec![EffectBinding {
            signature: quest_set_sig,
            handler: no_effects,
        }],
        vec![],
    )
    .expect_err("duplicate action");
    assert_eq!(
        err,
        VocabularyError::Actions(SignatureError {
            code: SignatureErrorCode::DuplicateAction,
            pointer: "/actions/quest.set".to_owned(),
        })
    );

    // Binding quest.is again is a duplicate check.
    let quest_is_sig = page_checks().into_iter().next().expect("quest.is");
    let err = PageVocabulary::new(
        vec![],
        vec![CheckBinding {
            signature: quest_is_sig,
            handler: always_true,
        }],
    )
    .expect_err("duplicate check");
    assert_eq!(
        err,
        VocabularyError::Checks(SignatureError {
            code: SignatureErrorCode::DuplicateAction,
            pointer: "/actions/quest.is".to_owned(),
        })
    );

    // A repeated placement is refused.
    let err = SubjectIndex::new(vec![
        PlacementFacts {
            placement: uid(P),
            prefab: uid(PREFAB_BOSS),
            tags: vec!["boss".to_owned()],
        },
        PlacementFacts {
            placement: uid(P2),
            prefab: uid(PREFAB_WOLF),
            tags: vec!["wolfpack".to_owned()],
        },
        PlacementFacts {
            placement: uid(P),
            prefab: uid(PREFAB_BOSS),
            tags: vec!["boss".to_owned()],
        },
    ])
    .expect_err("duplicate placement");
    assert_eq!(err, DuplicatePlacement { placement: uid(P) });

    // Control: extras bind.
    PageVocabulary::new(
        vec![EffectBinding {
            signature: signature("test.many", vec![("count", ValueType::Unsigned)]),
            handler: test_many,
        }],
        vec![CheckBinding {
            signature: signature("test.no", vec![]),
            handler: test_no,
        }],
    )
    .expect("extras bind");
}

// ---------------------------------------------------------------------------
// P18
// ---------------------------------------------------------------------------

#[test]
fn from_sim_reads_stores_never_the_queue() {
    let fixture = CombatFixture::new();

    let (world, a, _b) = fixture.started(1);
    assert_eq!(
        ScriptEvent::from_sim(&SimEvent::Died { entity: a }, &world),
        Some(ScriptEvent::Died {
            entity: a,
            placement: uid(111),
        })
    );
    assert_eq!(
        ScriptEvent::from_sim(&SimEvent::Spawned { entity: a }, &world),
        None
    );
    assert_eq!(
        ScriptEvent::from_sim(&SimEvent::Despawned { entity: a }, &world),
        None
    );
    let mut bare_world = World::new(1);
    let bare_id = bare_world.spawn(EntityMeta {});
    assert_eq!(
        ScriptEvent::from_sim(&SimEvent::Died { entity: bare_id }, &bare_world),
        None
    );

    // A creature record.
    let mut world2 = World::new(1);
    let x = fixture.register_111(&mut world2);
    assert_eq!(
        ScriptEvent::from_sim(&SimEvent::Died { entity: x }, &world2),
        Some(ScriptEvent::Died {
            entity: x,
            placement: uid(111),
        })
    );

    // Control: the interpreter never reads the queue.
    let mut staged = stage(World::new(1));
    staged.set_quest_state(uid(Q), uid(S1));
    let interp = interpreter(vec![page(1, vec![node(101, set(Q, S2))], vec![])], quests());
    let tick_now = staged.world().tick();
    restage(&mut staged, |w, _| {
        w.events_mut()
            .push(tick_now, SimEvent::Died { entity: eid(1) });
    });
    let len = staged.world().events().len();
    let report = interp.advance_staged(&mut staged, &[], Limits::DEFAULT);
    assert!(report.slices.is_empty());
    assert_eq!(staged.world().events().len(), len);
}

// ---------------------------------------------------------------------------
// P19
// ---------------------------------------------------------------------------

#[test]
fn no_page_runs_without_its_event() {
    let n1 = node(101, is(Q, S1));
    let n2 = node(102, set(Q, S2));
    let page_1 = page(1, vec![n1, n2], vec![edge(101, Port::True, 102)]);
    let mut staged = stage(World::new(1));
    staged.set_quest_state(uid(Q), uid(S1));
    let interp = interpreter(vec![page_1], quests());
    for _ in 0..3 {
        restage(&mut staged, |w, _| tick(w));
        let report = interp.advance_staged(&mut staged, &[], Limits::DEFAULT);
        assert!(report.slices.is_empty());
    }
    assert_eq!(staged.quest_state(uid(Q)), Some(uid(S1)));
}

// ---------------------------------------------------------------------------
// P20
// ---------------------------------------------------------------------------

#[test]
fn displays_and_sources() {
    use std::error::Error as _;

    let fault = Fault::Budget {
        node: uid(101),
        limit: crpg_script::BudgetLimit::NodeDispatches,
    };
    assert_eq!(fault.to_string(), "Budget at script/page");
    assert!(fault.source().is_none());

    let fault = Fault::Handler {
        node: uid(101),
        error: HandlerError::Refused,
    };
    assert_eq!(fault.to_string(), "Handler at script/page");
    assert_eq!(fault.source().expect("source").to_string(), "Refused");

    let fault = Fault::EffectLimit { node: uid(101) };
    assert_eq!(fault.to_string(), "EffectLimit at script/page");
    assert!(fault.source().is_none());

    let fault = Fault::QuestMoveRefused {
        node: uid(101),
        quest: uid(Q),
        from: None,
        to: uid(S2),
    };
    assert_eq!(fault.to_string(), "QuestMoveRefused at script/page");
    assert!(fault.source().is_none());

    let fault = Fault::StaleContinuation { holder: eid(0) };
    assert_eq!(fault.to_string(), "StaleContinuation at script/page");
    assert!(fault.source().is_none());

    assert_eq!(
        crpg_script::BudgetLimit::NodeDispatches.to_string(),
        "NodeDispatches"
    );
    assert_eq!(
        crpg_script::BudgetLimit::ExecutionUnits.to_string(),
        "ExecutionUnits"
    );

    // VocabularyError Display and source delegate.
    let err = VocabularyError::Actions(SignatureError {
        code: SignatureErrorCode::DuplicateAction,
        pointer: "/actions/quest.set".to_owned(),
    });
    assert_eq!(err.to_string(), "duplicate_action at /actions/quest.set");
    assert_eq!(err.source().expect("source").to_string(), err.to_string());

    // DuplicatePlacement Display.
    assert_eq!(
        DuplicatePlacement { placement: uid(P) }.to_string(),
        "DuplicatePlacement at script/subjects"
    );

    // PageProblem source: Some for Call, None otherwise.
    let call = PageProblem {
        object: uid(208),
        pointer: "/nodes/1/body/call/args/state".to_owned(),
        code: crpg_script::ProblemCode::Call(SignatureError {
            code: SignatureErrorCode::MissingArgument,
            pointer: "/args/state".to_owned(),
        }),
    };
    assert_eq!(
        call.source().expect("source").to_string(),
        "missing_argument at /args/state"
    );
    let no_source = PageProblem {
        object: uid(201),
        pointer: "/entry/subject".to_owned(),
        code: crpg_script::ProblemCode::MissingSubject,
    };
    assert!(no_source.source().is_none());
}

// ---------------------------------------------------------------------------
// T053b fix A — the 13 mutant-run survivors
// ---------------------------------------------------------------------------
// Each test pins one contract sentence the T053b mutant run found untested.

#[test]
fn limits_lowering_refuses_zero_units() {
    // D17: `Limits::lowered` refuses any value of 0; `units == 0` was only
    // untested because P6 pins `(0,1,1)` (dispatches) and `(1,1,257)` (slices).
    assert_eq!(Limits::lowered(1, 0, 1), None);
}

#[test]
fn limits_lowering_refuses_zero_slices() {
    // D17: `slices == 0` is refused too; a zero cap would run nothing.
    assert_eq!(Limits::lowered(1, 1, 0), None);
}

#[test]
fn a_duplicated_page_is_not_checked_further() {
    // B-2: pages sharing an id give one DuplicateGraph and are not checked
    // further, so a duplicated page that is also broken (missing subject)
    // reports only the duplicate, never its own problem.
    let broken = page_with_trigger(1, death_none(), vec![node(101, set(Q, S2))], vec![]);
    let err = Interpreter::new(
        vec![broken.clone(), broken],
        &quests(),
        subject_index(),
        PageVocabulary::builtin(),
    )
    .expect_err("a duplicated page is refused");
    let displays: Vec<String> = err.iter().map(|problem| problem.to_string()).collect();
    assert_eq!(displays, vec!["duplicate_graph at /"]);
}

#[test]
fn quest_is_is_not_judged_as_a_move() {
    // B-2 item 4 / B-4a item 1: `QuestMoveNeverAllowed` judges `quest.set`
    // only; an `is(Q, S3)` check (S3 has no move into it) reads state and is
    // not a problem.
    let page_1 = page(1, vec![node(101, is(Q, S3))], vec![]);
    Interpreter::new(
        vec![page_1],
        &quests(),
        subject_index(),
        PageVocabulary::builtin(),
    )
    .expect("is(Q,S3) reads state, it does not move");
}

#[test]
fn a_check_node_with_a_next_edge_is_refused() {
    // B-2 item 5: a check takes only `true` and `false`; a `next` edge from it
    // is a PortMismatch at /edges/<i>/port.
    let page_1 = page(
        1,
        vec![node(101, is(Q, S1)), node(102, set(Q, S2))],
        vec![edge(101, Port::Next, 102)],
    );
    let err = Interpreter::new(
        vec![page_1],
        &quests(),
        subject_index(),
        PageVocabulary::builtin(),
    )
    .expect_err("a check takes no next edge");
    let displays: Vec<String> = err.iter().map(|problem| problem.to_string()).collect();
    assert_eq!(displays, vec!["port_mismatch at /edges/0/port"]);
}

#[test]
fn tag_match_is_exact_and_case_sensitive() {
    // B-3: a tag matches exactly; "Boss" does not match placement P's "boss".
    let g = page_with_trigger(1, death_tag("Boss"), vec![node(101, set(Q, S1))], vec![]);
    let interp = interpreter(vec![g], quests());
    let mut staged = stage(World::new(1));
    let report = interp.advance_staged(&mut staged, &[died(P)], Limits::DEFAULT);
    assert!(report.slices.is_empty(), "Boss != boss");

    // Control: the exact tag matches.
    let g = page_with_trigger(1, death_tag("boss"), vec![node(101, set(Q, S1))], vec![]);
    let interp = interpreter(vec![g], quests());
    let report = interp.advance_staged(&mut staged, &[died(P)], Limits::DEFAULT);
    assert_eq!(report.slices.len(), 1);
}

#[test]
fn a_quest_trigger_needs_the_same_quest_and_state() {
    // B-3: `QuestEntered` matches equal quest AND equal state; the same state
    // on another quest does not fire.
    let g = page_with_trigger(
        2,
        quest_change(Some(Q), Some(S1)),
        vec![node(102, set(Q2, S4))],
        vec![],
    );
    let interp = interpreter(vec![g], quests());
    let mut staged = stage(World::new(1));
    let report = interp.advance_staged(
        &mut staged,
        &[ScriptEvent::QuestEntered {
            quest: uid(Q2),
            state: uid(S1),
        }],
        Limits::DEFAULT,
    );
    assert!(report.slices.is_empty(), "Q2 != Q, so no match");

    // Control: the matching quest and state fires.
    let mut staged = stage(World::new(1));
    let report = interp.advance_staged(
        &mut staged,
        &[ScriptEvent::QuestEntered {
            quest: uid(Q),
            state: uid(S1),
        }],
        Limits::DEFAULT,
    );
    assert_eq!(report.slices.len(), 1);
}

#[test]
fn a_resumed_slices_events_fire_pages_in_the_same_advance() {
    // B-5/B-8: a resumed slice's committed quest event is queued and fires the
    // matching page in the same `advance` call.
    let g4 = page_with_trigger(
        4,
        death_placement(P2),
        vec![node(140, wait(1)), node(141, set(Q, S1))],
        vec![edge(140, Port::Next, 141)],
    );
    let watcher = page_with_trigger(
        2,
        quest_change(Some(Q), Some(S1)),
        vec![node(102, set(Q2, S4))],
        vec![],
    );
    let mut staged = stage(World::new(1));
    let holder = staged.spawn_continuation(ScriptContinuation {
        graph: uid(4),
        node: uid(140),
        remaining: 0,
    });
    let interp = interpreter(vec![g4, watcher], quests());
    let report = interp.advance_staged(&mut staged, &[], Limits::DEFAULT);
    assert_eq!(
        report
            .slices
            .iter()
            .map(|slice| (slice.graph, slice.cause, slice.outcome.clone()))
            .collect::<Vec<_>>(),
        vec![
            (
                uid(4),
                SliceCause::Resume { holder },
                SliceOutcome::Completed
            ),
            (
                uid(2),
                SliceCause::Event { index: 0 },
                SliceOutcome::Completed,
            ),
        ]
    );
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
}

#[test]
fn the_skip_count_includes_events_still_queued_at_the_cap() {
    // B-5: each remaining (event, matching page) pair adds 1 to
    // `skipped_firings`, including events still in the FIFO when the cap is
    // reached.
    let g1 = page(1, vec![node(101, set(Q2, S4))], vec![]);
    let interp = interpreter(vec![g1], quests());
    let limits = Limits::lowered(1024, 100_000, 1).expect("a cap of one slice");
    let mut staged = stage(World::new(1));
    let report = interp.advance_staged(&mut staged, &[died(P), died(P), died(P)], limits);
    assert_eq!(report.slices.len(), 1);
    assert_eq!(report.skipped_firings, 2);
}

#[test]
fn a_handlers_effects_apply_in_order() {
    // B-6: effects apply in order; two different effects whose order is
    // observable via `raised`.
    let page_1 = page(
        1,
        vec![node(
            101,
            NodeBody::Action {
                call: call("test.order", vec![]),
            },
        )],
        vec![],
    );
    let interp =
        Interpreter::new(vec![page_1], &quests(), subject_index(), vocab_order()).expect("pages");
    let mut staged = stage(World::new(1));
    let report = interp.advance_staged(&mut staged, &[died(P)], Limits::DEFAULT);
    assert_eq!(report.slices[0].outcome, SliceOutcome::Completed);
    assert_eq!(
        (report.slices[0].dispatches, report.slices[0].units),
        (1, 3)
    );
    assert_eq!(
        report.raised,
        vec![
            ScriptEvent::QuestEntered {
                quest: uid(Q2),
                state: uid(S4),
            },
            ScriptEvent::QuestEntered {
                quest: uid(Q),
                state: uid(S1),
            },
        ]
    );
    assert_eq!(staged.quest_state(uid(Q2)), Some(uid(S4)));
    assert_eq!(staged.quest_state(uid(Q)), Some(uid(S1)));
}

#[test]
fn a_refused_move_out_of_a_state_reports_that_state() {
    // B-7: an `allows_move` refusal reports `from: Some(current state)` when
    // the quest has one.
    let page_1 = page(1, vec![node(101, set(Q, S2))], vec![]);
    let interp = interpreter(vec![page_1], quests());
    let mut staged = stage(World::new(1));
    staged.set_quest_state(uid(Q), uid(S3));
    let report = interp.advance_staged(&mut staged, &[died(P)], Limits::DEFAULT);
    assert_eq!(
        report.slices[0].outcome,
        SliceOutcome::Faulted(Fault::QuestMoveRefused {
            node: uid(101),
            quest: uid(Q),
            from: Some(uid(S3)),
            to: uid(S2),
        })
    );
    assert_eq!(
        (report.slices[0].dispatches, report.slices[0].units),
        (1, 2)
    );
}

#[test]
fn a_faulted_resume_drops_the_events_it_committed_before_the_fault() {
    // B-8: a fault drops the staged world and the held events; a faulted
    // resumed slice reports nothing raised.
    let page_1 = page(
        1,
        vec![
            node(101, wait(1)),
            node(102, set(Q2, S4)),
            node(103, set(Q, S2)),
        ],
        vec![edge(101, Port::Next, 102), edge(102, Port::Next, 103)],
    );
    let mut staged = stage(World::new(1));
    let interp = interpreter(vec![page_1], quests());
    let _ = interp.advance_staged(&mut staged, &[died(P)], Limits::DEFAULT);
    restage(&mut staged, |w, _| tick(w));
    let report = interp.advance_staged(&mut staged, &[], Limits::DEFAULT);
    assert_eq!(
        report.slices[0].outcome,
        SliceOutcome::Faulted(Fault::QuestMoveRefused {
            node: uid(103),
            quest: uid(Q),
            from: None,
            to: uid(S2),
        })
    );
    assert_eq!(
        (report.slices[0].dispatches, report.slices[0].units),
        (2, 4)
    );
    assert!(report.raised.is_empty(), "the held Q2 write is dropped");
    assert_eq!(staged.quest_state(uid(Q2)), None);
    assert_eq!(staged.quest_state(uid(Q)), None);
    assert!(staged.world().continuations().is_empty());
}

#[test]
fn a_resumed_wait_with_no_next_edge_completes_and_ends_its_holder() {
    // B-8: a `wait` with no `next` edge completes on resume and despawns its
    // holder, so it is not retried.
    let page_1 = page(1, vec![node(101, wait(1))], vec![]);
    let mut staged = stage(World::new(1));
    let interp = interpreter(vec![page_1], quests());
    let report = interp.advance_staged(&mut staged, &[died(P)], Limits::DEFAULT);
    assert_eq!(
        report.slices[0].outcome,
        SliceOutcome::Suspended {
            holder: eid(0),
            remaining: 1,
        }
    );
    restage(&mut staged, |w, _| tick(w));
    let report = interp.advance_staged(&mut staged, &[], Limits::DEFAULT);
    assert_eq!(
        report.slices[0].cause,
        SliceCause::Resume { holder: eid(0) }
    );
    assert_eq!(report.slices[0].outcome, SliceOutcome::Completed);
    assert_eq!(
        (report.slices[0].dispatches, report.slices[0].units),
        (0, 0)
    );
    assert!(staged.world().continuations().is_empty());
    assert!(!staged.world().contains(eid(0)));
}
