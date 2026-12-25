#![forbid(unsafe_code)]
//! T053b two-keys contract suite for the event-page interpreter.
//!
//! Written from the contract text alone (`tasks/T053.md`, Behaviour B-1..B-11
//! and the Errors table; fixture block and P1..P20 give the exact ids,
//! counts and strings). Expected values are contract literals or hand
//! arithmetic over them; nothing here was read off the implementation.
//! Test names carry the contract item they prove.

mod support;

use std::collections::BTreeMap;

use crpg_core::{EntityId, Ulid};
use crpg_data::{
    page_actions, page_checks, ActionCall, ActionParameter, ActionSignature, DataValue, Edge,
    EventGraph, Node, NodeBody, Port, Quest, SignatureErrorCode, Subject, Trigger, ValueType,
    QUEST_IS, QUEST_SET,
};
use crpg_script::{
    AdvanceReport, BudgetLimit, CheckBinding, DuplicatePlacement, EffectBinding, Fault,
    HandlerError, Interpreter, Limits, PageContext, PageEffect, PageVocabulary, PlacementFacts,
    ProblemCode, ScriptEvent, SliceCause, SliceOutcome, SubjectIndex, MAX_EXECUTION_UNITS,
    MAX_NODE_DISPATCHES, MAX_PAGE_EFFECTS, MAX_SLICES_PER_ADVANCE,
};
use crpg_sim::{
    state_hash, tick, CampaignState, EntityMeta, ScriptContinuation, SimEvent, StagedState, World,
};
use serde_json::json;

use support::{
    camp, died, edge, eid, is, node, page, page_with_trigger, quest_q, quest_q2, quest_q3, quests,
    restage, set, set_call, stage, subject_index, uid, wait, CombatFixture, P, P2, PREFAB_BOSS,
    PREFAB_WOLF, Q, Q2, Q3, S1, S2, S3, S4, S5, S6,
};

// ---------------------------------------------------------------------------
// Small builders local to this suite (support builders cover the common cases)
// ---------------------------------------------------------------------------

fn graph_page(id: u128, entry: Trigger, nodes: Vec<Node>, edges: Vec<Edge>) -> EventGraph {
    page_with_trigger(id, entry, nodes, edges)
}

fn death_placement(placement: u128) -> Trigger {
    Trigger::Death {
        subject: Some(Subject::Placement {
            target: uid(placement),
        }),
    }
}

fn death_any() -> Trigger {
    Trigger::Death {
        subject: Some(Subject::Any),
    }
}

fn quest_change(quest: Option<u128>, state: Option<u128>) -> Trigger {
    Trigger::QuestStateChange {
        quest: quest.map(uid),
        state: state.map(uid),
    }
}

fn world_with_quests(pairs: &[(u128, u128)]) -> StagedState {
    let mut staged = stage(World::new(1));
    for (quest, state) in pairs {
        staged.set_quest_state(uid(*quest), uid(*state));
    }
    staged
}

fn advance_now(
    interpreter: &Interpreter,
    staged: &mut StagedState,
    events: &[ScriptEvent],
    limits: Limits,
) -> AdvanceReport {
    interpreter.advance_staged(staged, events, limits)
}

fn completed(report: &AdvanceReport, index: usize) -> bool {
    matches!(
        report.slices.get(index).map(|slice| &slice.outcome),
        Some(SliceOutcome::Completed)
    )
}

// ---------------------------------------------------------------------------
// B-1: vocabulary
// ---------------------------------------------------------------------------

#[test]
fn b1_builtin_binds_exactly_quest_set_and_quest_is() {
    assert_eq!(QUEST_SET, "quest.set");
    assert_eq!(QUEST_IS, "quest.is");
    assert_eq!(MAX_PAGE_EFFECTS, 32);

    let actions = page_actions();
    let checks = page_checks();
    assert_eq!(actions.len(), 1);
    assert_eq!(checks.len(), 1);
    assert_eq!(actions[0].action_id, "quest.set");
    assert_eq!(checks[0].action_id, "quest.is");
    for signature in actions.iter().chain(checks.iter()) {
        let names: Vec<&str> = signature
            .parameters
            .iter()
            .map(|parameter| parameter.name.as_str())
            .collect();
        assert_eq!(names, vec!["quest", "state"]);
        for parameter in &signature.parameters {
            assert_eq!(parameter.value_type, ValueType::ObjectRef);
            assert!(parameter.required);
        }
    }

    let builtin = PageVocabulary::builtin();
    let fresh = PageVocabulary::new(Vec::new(), Vec::new()).expect("empty extras bind");
    let builtin_actions: Vec<String> = builtin
        .actions()
        .iter()
        .map(|(id, _)| (*id).to_owned())
        .collect();
    let fresh_actions: Vec<String> = fresh
        .actions()
        .iter()
        .map(|(id, _)| (*id).to_owned())
        .collect();
    let builtin_checks: Vec<String> = builtin
        .checks()
        .iter()
        .map(|(id, _)| (*id).to_owned())
        .collect();
    let fresh_checks: Vec<String> = fresh
        .checks()
        .iter()
        .map(|(id, _)| (*id).to_owned())
        .collect();
    assert_eq!(builtin_actions, vec!["quest.set".to_owned()]);
    assert_eq!(fresh_actions, builtin_actions);
    assert_eq!(builtin_checks, vec!["quest.is".to_owned()]);
    assert_eq!(fresh_checks, builtin_checks);
}

fn dummy_effect(
    _context: &PageContext,
    _call: &ActionCall,
) -> Result<Vec<PageEffect>, HandlerError> {
    Ok(Vec::new())
}

fn dummy_check(_context: &PageContext, _call: &ActionCall) -> Result<bool, HandlerError> {
    Ok(true)
}

#[test]
fn b1_reserved_ids_are_duplicate_action() {
    let quest_set = page_actions().remove(0);
    let quest_is = page_checks().remove(0);
    let error = PageVocabulary::new(
        vec![EffectBinding {
            signature: quest_set,
            handler: dummy_effect,
        }],
        Vec::new(),
    )
    .expect_err("a second quest.set is refused");
    match error {
        crpg_script::VocabularyError::Actions(error) => {
            assert_eq!(error.code, SignatureErrorCode::DuplicateAction);
            assert_eq!(error.pointer, "/actions/quest.set");
            assert_eq!(error.to_string(), "duplicate_action at /actions/quest.set");
        }
        other => panic!("expected Actions, not {other:?}"),
    }
    let error = PageVocabulary::new(
        Vec::new(),
        vec![CheckBinding {
            signature: quest_is,
            handler: dummy_check,
        }],
    )
    .expect_err("a second quest.is is refused");
    match error {
        crpg_script::VocabularyError::Checks(error) => {
            assert_eq!(error.code, SignatureErrorCode::DuplicateAction);
            assert_eq!(error.pointer, "/actions/quest.is");
        }
        other => panic!("expected Checks, not {other:?}"),
    }
}

#[test]
fn b1_handlers_read_and_write_quest_state() {
    // quest.is is true only for the staged world's current state.
    let pages = vec![page_with_trigger(
        1,
        death_placement(P),
        vec![node(101, is(Q, S1)), node(102, set(Q, S2))],
        vec![edge(101, Port::True, 102)],
    )];
    let interp = support::interpreter(pages, vec![quest_q()]);
    let mut staged = world_with_quests(&[(Q, S1)]);
    let report = advance_now(&interp, &mut staged, &[died(P)], Limits::DEFAULT);
    assert_eq!(report.slices.len(), 1);
    assert!(completed(&report, 0));
    assert_eq!(staged.quest_state(uid(Q)), Some(uid(S2)));

    // Control: the check is false on an empty world, so nothing is written.
    let pages = vec![page_with_trigger(
        1,
        death_placement(P),
        vec![node(101, is(Q, S1)), node(102, set(Q, S2))],
        vec![edge(101, Port::True, 102)],
    )];
    let interp = support::interpreter(pages, vec![quest_q()]);
    let mut staged = stage(World::new(1));
    let before = state_hash(staged.world());
    let before_camp = serde_json::to_vec(&camp(&staged)).expect("serializes");
    let report = advance_now(&interp, &mut staged, &[died(P)], Limits::DEFAULT);
    assert_eq!(report.slices.len(), 1);
    assert!(completed(&report, 0));
    assert_eq!(report.slices[0].dispatches, 1);
    assert_eq!(report.slices[0].units, 1);
    assert_eq!(staged.quest_state(uid(Q)), None);
    assert_eq!(state_hash(staged.world()), before);
    assert_eq!(
        serde_json::to_vec(&camp(&staged)).expect("serializes"),
        before_camp
    );
}

// ---------------------------------------------------------------------------
// B-2: startup problems (P16)
// ---------------------------------------------------------------------------

#[allow(clippy::vec_init_then_push)]
fn startup_pages() -> (Vec<EventGraph>, Vec<Quest>) {
    let quests = vec![quest_q(), quest_q2(), quest_q3()];
    let n1 = uid(801);
    let n2 = uid(802);
    let mut pages = Vec::new();
    // 201: no subject.
    pages.push(graph_page(
        201,
        Trigger::Death { subject: None },
        vec![Node {
            id: n1,
            body: set(Q, S2),
        }],
        Vec::new(),
    ));
    // 202: unknown placement.
    pages.push(graph_page(
        202,
        death_placement(13),
        vec![Node {
            id: n1,
            body: set(Q, S2),
        }],
        Vec::new(),
    ));
    // 203: unsupported trigger.
    pages.push(graph_page(
        203,
        Trigger::Timer { ticks: 1 },
        vec![Node {
            id: n1,
            body: set(Q, S2),
        }],
        Vec::new(),
    ));
    // 204: quest trigger missing state.
    pages.push(graph_page(
        204,
        quest_change(Some(Q), None),
        vec![Node {
            id: n1,
            body: set(Q, S2),
        }],
        Vec::new(),
    ));
    // 205: unknown quest in trigger.
    pages.push(graph_page(
        205,
        quest_change(Some(99), Some(S1)),
        vec![Node {
            id: n1,
            body: set(Q, S2),
        }],
        Vec::new(),
    ));
    // 206: unknown quest state in trigger.
    pages.push(graph_page(
        206,
        quest_change(Some(Q), Some(S4)),
        vec![Node {
            id: n1,
            body: set(Q, S2),
        }],
        Vec::new(),
    ));
    // 207: unsupported node.
    pages.push(graph_page(
        207,
        death_placement(P),
        vec![Node {
            id: n1,
            body: NodeBody::Condition { expr: "x".into() },
        }],
        Vec::new(),
    ));
    // 208: node 1 quest.set without state.
    pages.push(graph_page(
        208,
        death_placement(P),
        vec![
            Node {
                id: n1,
                body: set(Q, S2),
            },
            Node {
                id: n2,
                body: NodeBody::Action {
                    call: ActionCall {
                        action_id: QUEST_SET.to_owned(),
                        args: BTreeMap::from([("quest".to_owned(), DataValue::ObjectRef(uid(Q)))]),
                    },
                },
            },
        ],
        Vec::new(),
    ));
    // 209: a check calling quest.set.
    pages.push(graph_page(
        209,
        death_placement(P),
        vec![Node {
            id: n1,
            body: NodeBody::Check {
                call: set_call(Q, S2),
            },
        }],
        Vec::new(),
    ));
    // 210: quest can never move to S3.
    pages.push(graph_page(
        210,
        death_placement(P),
        vec![Node {
            id: n1,
            body: set(Q, S3),
        }],
        Vec::new(),
    ));
    // 211: is(Q, S4) names another quest's state.
    pages.push(graph_page(
        211,
        death_placement(P),
        vec![Node {
            id: n1,
            body: is(Q, S4),
        }],
        Vec::new(),
    ));
    // 212: start names no node.
    let mut page212 = graph_page(
        212,
        death_placement(P),
        vec![Node {
            id: n1,
            body: set(Q, S2),
        }],
        Vec::new(),
    );
    page212.start = uid(999);
    pages.push(page212);
    // 213: duplicate node wins over the dangling start.
    let mut page213 = graph_page(
        213,
        death_placement(P),
        vec![
            Node {
                id: n1,
                body: set(Q, S2),
            },
            Node {
                id: n1,
                body: set(Q, S2),
            },
        ],
        Vec::new(),
    );
    page213.start = uid(999);
    pages.push(page213);
    // 214: an edge to a missing node.
    pages.push(graph_page(
        214,
        death_placement(P),
        vec![Node {
            id: n1,
            body: set(Q, S2),
        }],
        vec![Edge {
            from: n1,
            port: Port::Next,
            to: uid(998),
        }],
    ));
    // 215: an action's true edge.
    pages.push(graph_page(
        215,
        death_placement(P),
        vec![Node {
            id: n1,
            body: set(Q, S2),
        }],
        vec![Edge {
            from: n1,
            port: Port::True,
            to: n1,
        }],
    ));
    // 216: two next edges from one action.
    pages.push(graph_page(
        216,
        death_placement(P),
        vec![Node {
            id: n1,
            body: set(Q, S2),
        }],
        vec![
            Edge {
                from: n1,
                port: Port::Next,
                to: n1,
            },
            Edge {
                from: n1,
                port: Port::Next,
                to: n1,
            },
        ],
    ));
    // 217 twice: the same id two times.
    for _ in 0..2 {
        pages.push(graph_page(
            217,
            death_placement(P),
            vec![Node {
                id: n1,
                body: set(Q, S2),
            }],
            Vec::new(),
        ));
    }
    // 218..221: the other refused node kinds.
    pages.push(graph_page(
        218,
        death_placement(P),
        vec![Node {
            id: n1,
            body: NodeBody::Branch {
                expr: "x".into(),
                cases: Vec::new(),
            },
        }],
        Vec::new(),
    ));
    pages.push(graph_page(
        219,
        death_placement(P),
        vec![Node {
            id: n1,
            body: NodeBody::Sequence { nodes: vec![n1] },
        }],
        Vec::new(),
    ));
    pages.push(graph_page(
        220,
        death_placement(P),
        vec![Node {
            id: n1,
            body: NodeBody::CallScript {
                script_id: "s".into(),
                args: BTreeMap::new(),
            },
        }],
        Vec::new(),
    ));
    pages.push(graph_page(
        221,
        death_placement(P),
        vec![Node {
            id: n1,
            body: NodeBody::CallGraph {
                graph_id: n1,
                args: BTreeMap::new(),
            },
        }],
        Vec::new(),
    ));
    // 222: unknown quest in a call.
    pages.push(graph_page(
        222,
        death_placement(P),
        vec![Node {
            id: n1,
            body: set(99, S1),
        }],
        Vec::new(),
    ));
    // 223, 224: quest is checked before state.
    pages.push(graph_page(
        223,
        quest_change(None, Some(S1)),
        vec![Node {
            id: n1,
            body: set(Q, S2),
        }],
        Vec::new(),
    ));
    pages.push(graph_page(
        224,
        quest_change(None, None),
        vec![Node {
            id: n1,
            body: set(Q, S2),
        }],
        Vec::new(),
    ));
    // 225, 226: the other refused triggers.
    pages.push(graph_page(
        225,
        Trigger::AreaEnter,
        vec![Node {
            id: n1,
            body: set(Q, S2),
        }],
        Vec::new(),
    ));
    pages.push(graph_page(
        226,
        Trigger::Custom { id: "x".into() },
        vec![Node {
            id: n1,
            body: set(Q, S2),
        }],
        Vec::new(),
    ));
    (pages, quests)
}

#[test]
fn b2_startup_problems_are_collected_with_pointers() {
    let (pages, quests) = startup_pages();
    let error = Interpreter::new(pages, &quests, subject_index(), PageVocabulary::builtin())
        .expect_err("the broken pages are refused");
    let displays: Vec<String> = error.iter().map(|problem| problem.to_string()).collect();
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
        .into_iter()
        .map(String::from)
        .collect::<Vec<_>>()
    );
    // The trigger wins over a bad node: only the trigger problem is reported.
    let pages = vec![EventGraph {
        id: uid(300),
        slug: "page-300".into(),
        name: "fixture.page-300".into(),
        note: None,
        entry: Trigger::Timer { ticks: 1 },
        start: uid(801),
        nodes: vec![Node {
            id: uid(801),
            body: NodeBody::Condition { expr: "x".into() },
        }],
        edges: Vec::new(),
        locals: Vec::new(),
    }];
    let error = Interpreter::new(pages, &quests, subject_index(), PageVocabulary::builtin())
        .expect_err("the trigger is refused first");
    assert_eq!(error.len(), 1);
    assert_eq!(error[0].to_string(), "unsupported_trigger at /entry/kind");

    // Control: P1's page alone is accepted.
    let pages = vec![page(1, vec![node(101, set(Q, S2))], Vec::new())];
    assert!(Interpreter::new(pages, &quests, subject_index(), PageVocabulary::builtin()).is_ok());
}

#[test]
fn b2_duplicate_quests_are_left_out_of_the_rules() {
    let quests = vec![quest_q(), quest_q()];
    let error = Interpreter::new(
        Vec::new(),
        &quests,
        subject_index(),
        PageVocabulary::builtin(),
    )
    .expect_err("a duplicated quest is a problem");
    assert_eq!(error.len(), 1);
    assert_eq!(error[0].object, uid(Q));
    assert_eq!(error[0].pointer, "");
    assert!(matches!(error[0].code, ProblemCode::DuplicateQuest));

    // With P1's page, the duplicated quest is left out, so its call is unknown.
    let pages = vec![page(1, vec![node(101, set(Q, S2))], Vec::new())];
    let error = Interpreter::new(pages, &quests, subject_index(), PageVocabulary::builtin())
        .expect_err("the quest rules are gone");
    assert_eq!(error.len(), 2);
    assert_eq!(error[0].object, uid(1));
    assert_eq!(error[0].pointer, "/nodes/0/body/call/args/quest");
    assert!(matches!(error[0].code, ProblemCode::UnknownQuest));
    assert_eq!(error[1].object, uid(Q));
    assert_eq!(error[1].pointer, "");
    assert!(matches!(error[1].code, ProblemCode::DuplicateQuest));
}

// ---------------------------------------------------------------------------
// B-3: triggers and subjects (P2, P2b, P3)
// ---------------------------------------------------------------------------

#[test]
fn b3_subjects_match_placement_prefab_and_tag() {
    let placement_page = page_with_trigger(
        1,
        death_placement(P),
        vec![node(101, set(Q, S1))],
        Vec::new(),
    );
    let prefab_page = page_with_trigger(
        2,
        Trigger::Death {
            subject: Some(Subject::Prefab {
                target: uid(PREFAB_BOSS),
            }),
        },
        vec![node(102, set(Q, S1))],
        Vec::new(),
    );
    let tag_page = page_with_trigger(
        3,
        Trigger::Death {
            subject: Some(Subject::Tag { tag: "boss".into() }),
        },
        vec![node(103, set(Q, S1))],
        Vec::new(),
    );
    // Pages and facts passed reversed run in the same ascending-id order.
    for pages in [
        vec![
            placement_page.clone(),
            prefab_page.clone(),
            tag_page.clone(),
        ],
        vec![
            tag_page.clone(),
            prefab_page.clone(),
            placement_page.clone(),
        ],
    ] {
        let interp = support::interpreter(pages, vec![quest_q()]);
        let mut staged = stage(World::new(1));
        let report = advance_now(&interp, &mut staged, &[died(P)], Limits::DEFAULT);
        let graphs: Vec<Ulid> = report.slices.iter().map(|slice| slice.graph).collect();
        assert_eq!(graphs, vec![uid(1), uid(2), uid(3)]);
        assert!(report
            .slices
            .iter()
            .all(|slice| completed(&report, 0) || slice.dispatches == 1));
        assert_eq!(
            report.raised,
            vec![ScriptEvent::QuestEntered {
                quest: uid(Q),
                state: uid(S1)
            }]
        );
    }

    // An unindexed placement matches no prefab or tag page.
    let interp = support::interpreter(vec![prefab_page.clone(), tag_page.clone()], vec![quest_q()]);
    let mut staged = stage(World::new(1));
    let report = advance_now(&interp, &mut staged, &[died(13)], Limits::DEFAULT);
    assert!(report.slices.is_empty());

    // Control: Tag "wolfpack" runs on P2.
    let wolfpack = page_with_trigger(
        3,
        Trigger::Death {
            subject: Some(Subject::Tag {
                tag: "wolfpack".into(),
            }),
        },
        vec![node(103, set(Q, S1))],
        Vec::new(),
    );
    let interp = support::interpreter(vec![wolfpack], vec![quest_q()]);
    let mut staged = stage(World::new(1));
    let report = advance_now(&interp, &mut staged, &[died(P2)], Limits::DEFAULT);
    assert_eq!(report.slices.len(), 1);
    assert_eq!(report.slices[0].graph, uid(3));
}

#[test]
fn b3_any_subject_matches_every_death() {
    let pages = vec![page_with_trigger(
        1,
        death_any(),
        vec![node(101, set(Q, S1))],
        Vec::new(),
    )];
    for placement in [P, P2, 13] {
        let interp = support::interpreter(pages.clone(), vec![quest_q()]);
        let mut staged = stage(World::new(1));
        let report = advance_now(&interp, &mut staged, &[died(placement)], Limits::DEFAULT);
        assert_eq!(report.slices.len(), 1);
        assert_eq!(report.slices[0].graph, uid(1));
        assert!(completed(&report, 0));
        assert_eq!(
            report.raised,
            vec![ScriptEvent::QuestEntered {
                quest: uid(Q),
                state: uid(S1)
            }]
        );
    }
    // Two deaths in one call run the page twice; the second set is a no-op.
    let interp = support::interpreter(pages.clone(), vec![quest_q()]);
    let mut staged = stage(World::new(1));
    let report = advance_now(&interp, &mut staged, &[died(P), died(P2)], Limits::DEFAULT);
    assert_eq!(report.slices.len(), 2);
    assert_eq!(report.slices[0].cause, SliceCause::Event { index: 0 });
    assert_eq!(report.slices[1].cause, SliceCause::Event { index: 1 });
    assert_eq!(staged.quest_state(uid(Q)), Some(uid(S1)));

    // Controls: Any never fires on a quest event or an empty intake.
    let interp = support::interpreter(pages, vec![quest_q(), quest_q2()]);
    let mut staged = stage(World::new(1));
    let report = advance_now(
        &interp,
        &mut staged,
        &[ScriptEvent::QuestEntered {
            quest: uid(Q),
            state: uid(S1),
        }],
        Limits::DEFAULT,
    );
    assert!(report.slices.is_empty());
    let mut staged = stage(World::new(1));
    let report = advance_now(&interp, &mut staged, &[], Limits::DEFAULT);
    assert!(report.slices.is_empty());

    // An empty subject is still refused at startup.
    let pages = vec![page_with_trigger(
        1,
        Trigger::Death { subject: None },
        vec![node(101, set(Q, S1))],
        Vec::new(),
    )];
    let error = Interpreter::new(
        pages,
        &[quest_q()],
        subject_index(),
        PageVocabulary::builtin(),
    )
    .expect_err("a missing subject is refused");
    assert_eq!(error.len(), 1);
    assert_eq!(error[0].to_string(), "missing_subject at /entry/subject");
}

#[test]
fn b3_quest_trigger_runs_on_raised_and_fed_events() {
    let setter = page_with_trigger(
        1,
        death_placement(P),
        vec![node(101, set(Q, S1))],
        Vec::new(),
    );
    let watcher = page_with_trigger(
        2,
        quest_change(Some(Q), Some(S1)),
        vec![node(102, set(Q2, S4))],
        Vec::new(),
    );
    let interp = support::interpreter(vec![setter, watcher], vec![quest_q(), quest_q2()]);
    let mut staged = stage(World::new(1));
    let report = advance_now(&interp, &mut staged, &[died(P)], Limits::DEFAULT);
    assert_eq!(report.slices.len(), 2);
    assert_eq!(report.slices[0].graph, uid(1));
    assert_eq!(report.slices[1].graph, uid(2));
    assert_eq!(
        report.raised,
        vec![
            ScriptEvent::QuestEntered {
                quest: uid(Q),
                state: uid(S1)
            },
            ScriptEvent::QuestEntered {
                quest: uid(Q2),
                state: uid(S4)
            },
        ]
    );
    assert_eq!(staged.quest_state(uid(Q)), Some(uid(S1)));
    assert_eq!(staged.quest_state(uid(Q2)), Some(uid(S4)));

    // Control: feeding the quest event alone runs only the watcher.
    let setter = page_with_trigger(
        1,
        death_placement(P),
        vec![node(101, set(Q, S1))],
        Vec::new(),
    );
    let watcher = page_with_trigger(
        2,
        quest_change(Some(Q), Some(S1)),
        vec![node(102, set(Q2, S4))],
        Vec::new(),
    );
    let interp = support::interpreter(vec![setter, watcher], vec![quest_q(), quest_q2()]);
    let mut staged = stage(World::new(1));
    let report = advance_now(
        &interp,
        &mut staged,
        &[ScriptEvent::QuestEntered {
            quest: uid(Q),
            state: uid(S1),
        }],
        Limits::DEFAULT,
    );
    assert_eq!(report.slices.len(), 1);
    assert_eq!(report.slices[0].graph, uid(2));
    assert_eq!(staged.quest_state(uid(Q2)), Some(uid(S4)));
}

// ---------------------------------------------------------------------------
// B-4: intake and from_sim (P18, P19)
// ---------------------------------------------------------------------------

#[test]
fn b4_from_sim_reads_stores_never_the_queue() {
    let fixture = CombatFixture::new();
    let (world, a, b) = fixture.started(7);
    let placed_a = world.combatants().get(a).expect("combatant").placement();
    let placed_b = world.combatants().get(b).expect("combatant").placement();
    assert_eq!(placed_a, uid(111));
    assert_eq!(placed_b, uid(112));
    assert_eq!(
        ScriptEvent::from_sim(&SimEvent::Died { entity: a }, &world),
        Some(ScriptEvent::Died {
            entity: a,
            placement: uid(111)
        })
    );

    let mut second = World::new(7);
    let x = fixture.register_111(&mut second);
    assert_eq!(
        ScriptEvent::from_sim(&SimEvent::Died { entity: x }, &second),
        Some(ScriptEvent::Died {
            entity: x,
            placement: uid(111)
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
    let mut bare_world = World::new(3);
    let bare = bare_world.spawn(EntityMeta {});
    assert_eq!(
        ScriptEvent::from_sim(&SimEvent::Died { entity: bare }, &bare_world),
        None
    );

    // Control: a queued event is never read; an empty intake runs nothing.
    let pages = vec![page(1, vec![node(101, set(Q, S2))], Vec::new())];
    let interp = support::interpreter(pages, vec![quest_q()]);
    let mut staged = stage(World::new(1));
    staged.spawn_continuation(ScriptContinuation {
        graph: uid(1),
        node: uid(101),
        remaining: 5,
    });
    let queued = staged.world().events().len();
    assert!(queued > 0, "the queue holds the spawn");
    let before = state_hash(staged.world());
    let before_camp = serde_json::to_vec(&camp(&staged)).expect("serializes");
    let report = advance_now(&interp, &mut staged, &[], Limits::DEFAULT);
    assert!(report.slices.is_empty());
    assert_eq!(staged.world().events().len(), queued);
    assert_eq!(state_hash(staged.world()), before);
    assert_eq!(
        serde_json::to_vec(&camp(&staged)).expect("serializes"),
        before_camp
    );
}

#[test]
fn b4_no_page_runs_without_its_event() {
    let pages = vec![page_with_trigger(
        1,
        death_placement(P),
        vec![node(101, is(Q, S1)), node(102, set(Q, S2))],
        vec![edge(101, Port::True, 102)],
    )];
    let interp = support::interpreter(pages, vec![quest_q()]);
    let mut staged = world_with_quests(&[(Q, S1)]);
    for _ in 0..3 {
        restage(&mut staged, |w, _| tick(w));
        let report = advance_now(&interp, &mut staged, &[], Limits::DEFAULT);
        assert!(report.slices.is_empty(), "a check runs only inside a slice");
    }
    assert_eq!(staged.quest_state(uid(Q)), Some(uid(S1)));
}

// ---------------------------------------------------------------------------
// B-5: scheduling, caps, chains (P14, P14b, P15)
// ---------------------------------------------------------------------------

#[test]
fn b5_events_before_resumes_and_the_cap() {
    let suspended = page_with_trigger(
        4,
        Trigger::Death {
            subject: Some(Subject::Placement { target: uid(P2) }),
        },
        vec![node(140, wait(1)), node(141, set(Q, S1))],
        vec![edge(140, Port::Next, 141)],
    );
    let setter = |id: u128| page(id, vec![node(150 + id, set(Q2, S4))], Vec::new());
    let pages = vec![setter(1), setter(2), suspended];
    let interp = support::interpreter(pages, vec![quest_q(), quest_q2()]);
    let mut staged = stage(World::new(1));
    staged.spawn_continuation(ScriptContinuation {
        graph: uid(4),
        node: uid(140),
        remaining: 0,
    });
    staged.spawn_continuation(ScriptContinuation {
        graph: uid(4),
        node: uid(140),
        remaining: 0,
    });
    let limits = Limits::lowered(1024, 100_000, 3).expect("a lowered cap");
    let report = advance_now(&interp, &mut staged, &[died(P), died(P)], limits);
    assert_eq!(report.slices.len(), 3);
    assert_eq!(
        report
            .slices
            .iter()
            .map(|slice| slice.graph)
            .collect::<Vec<_>>(),
        vec![uid(1), uid(2), uid(1)]
    );
    assert!(report
        .slices
        .iter()
        .all(|slice| completed(&report, 0) || slice.dispatches == 1));
    assert_eq!(
        report.raised,
        vec![ScriptEvent::QuestEntered {
            quest: uid(Q2),
            state: uid(S4)
        }]
    );
    assert_eq!(report.skipped_firings, 1);
    assert_eq!(report.deferred_resumes, 2);

    let report = advance_now(&interp, &mut staged, &[], Limits::DEFAULT);
    assert_eq!(report.slices.len(), 2);
    assert_eq!(
        report.raised,
        vec![ScriptEvent::QuestEntered {
            quest: uid(Q),
            state: uid(S1)
        }]
    );
}

#[test]
fn b5_default_cap_skips_the_257th_firing() {
    let pages: Vec<EventGraph> = (10_001..=10_257)
        .map(|id| page(id, vec![node(900_000 + id, set(Q, S1))], Vec::new()))
        .collect();
    let interp = support::interpreter(pages, vec![quest_q()]);
    let mut staged = stage(World::new(1));
    let report = advance_now(&interp, &mut staged, &[died(P)], Limits::DEFAULT);
    assert_eq!(report.slices.len(), 256);
    assert_eq!(report.slices[0].graph, uid(10_001));
    assert_eq!(report.slices[255].graph, uid(10_256));
    assert_eq!(report.skipped_firings, 1);
    assert_eq!(report.deferred_resumes, 0);
}

#[test]
fn b5_faulted_and_stale_slices_count_against_the_cap() {
    let pages: Vec<EventGraph> = [1, 2, 3]
        .into_iter()
        .map(|id| page(id, vec![node(500 + id, set(Q, S2))], Vec::new()))
        .collect();
    let interp = support::interpreter(pages, vec![quest_q()]);
    let mut staged = stage(World::new(1));
    let limits = Limits::lowered(1024, 100_000, 2).expect("a lowered cap");
    let report = advance_now(&interp, &mut staged, &[died(P)], limits);
    assert_eq!(report.slices.len(), 2);
    for slice in &report.slices {
        assert!(matches!(
            slice.outcome,
            SliceOutcome::Faulted(Fault::QuestMoveRefused { .. })
        ));
        assert_eq!((slice.dispatches, slice.units), (1, 2));
    }
    assert_eq!(report.skipped_firings, 1);
    assert!(report.raised.is_empty());
    assert_eq!(staged.quest_state(uid(Q)), None);

    // Stale slices count too; the third holder is left for the next call.
    let interp = support::interpreter(Vec::new(), Vec::new());
    let mut staged = stage(World::new(1));
    for _ in 0..3 {
        staged.spawn_continuation(ScriptContinuation {
            graph: uid(99),
            node: uid(98),
            remaining: 0,
        });
    }
    let stale = advance_now(&interp, &mut staged, &[], limits);
    assert_eq!(stale.slices.len(), 2);
    assert!(matches!(
        stale.slices[0].outcome,
        SliceOutcome::Faulted(Fault::StaleContinuation { .. })
    ));
    assert_eq!(stale.deferred_resumes, 1);
    assert!(!staged.world().contains(eid(0)));
    assert!(!staged.world().contains(eid(1)));
    assert!(staged.world().contains(eid(2)));
}

#[test]
fn b5_a_runaway_quest_chain_stops_at_the_cap() {
    let up = page_with_trigger(
        1,
        quest_change(Some(Q3), Some(S5)),
        vec![node(101, set(Q3, S6))],
        Vec::new(),
    );
    let down = page_with_trigger(
        2,
        quest_change(Some(Q3), Some(S6)),
        vec![node(102, set(Q3, S5))],
        Vec::new(),
    );
    let interp = support::interpreter(vec![up, down], vec![quest_q3()]);
    let mut staged = world_with_quests(&[(Q3, S5)]);
    let report = advance_now(
        &interp,
        &mut staged,
        &[ScriptEvent::QuestEntered {
            quest: uid(Q3),
            state: uid(S5),
        }],
        Limits::DEFAULT,
    );
    assert_eq!(report.slices.len(), 256);
    for (position, slice) in report.slices.iter().enumerate() {
        assert_eq!(slice.cause, SliceCause::Event { index: position });
        let odd = (position + 1) % 2 == 1;
        let expected = if odd { uid(1) } else { uid(2) };
        assert_eq!(slice.graph, expected, "odd slices run G1, even G2");
    }
    assert_eq!(report.raised.len(), 256);
    assert_eq!(report.skipped_firings, 1);
    assert_eq!(staged.quest_state(uid(Q3)), Some(uid(S5)));
}

// ---------------------------------------------------------------------------
// B-6: a slice (P4, P6, P7, P8)
// ---------------------------------------------------------------------------

#[test]
fn b6_mvp_page_completes_on_death() {
    let pages = vec![page(1, vec![node(101, set(Q, S2))], Vec::new())];
    let interp = support::interpreter(pages, vec![quest_q()]);
    let mut staged = world_with_quests(&[(Q, S1)]);
    let report = advance_now(&interp, &mut staged, &[died(P)], Limits::DEFAULT);
    assert_eq!(report.slices.len(), 1);
    let slice = &report.slices[0];
    assert_eq!(slice.graph, uid(1));
    assert_eq!(slice.cause, SliceCause::Event { index: 0 });
    assert!(matches!(slice.outcome, SliceOutcome::Completed));
    assert_eq!((slice.dispatches, slice.units), (1, 2));
    assert_eq!(
        report.raised,
        vec![ScriptEvent::QuestEntered {
            quest: uid(Q),
            state: uid(S2)
        }]
    );
    assert_eq!(staged.quest_state(uid(Q)), Some(uid(S2)));
    assert_eq!(report.skipped_firings, 0);
    assert_eq!(report.deferred_resumes, 0);

    // Controls: another placement and an empty intake run nothing.
    let pages = vec![page(1, vec![node(101, set(Q, S2))], Vec::new())];
    let interp = support::interpreter(pages, vec![quest_q()]);
    for events in [vec![died(P2)], Vec::new()] {
        let mut staged = world_with_quests(&[(Q, S1)]);
        let before = state_hash(staged.world());
        let before_camp = serde_json::to_vec(&camp(&staged)).expect("serializes");
        let report = advance_now(&interp, &mut staged, &events, Limits::DEFAULT);
        assert!(report.slices.is_empty());
        assert!(report.raised.is_empty());
        assert_eq!(state_hash(staged.world()), before);
        assert_eq!(
            serde_json::to_vec(&camp(&staged)).expect("serializes"),
            before_camp
        );
    }
}

#[test]
fn b6_checks_gate_and_authored_order_decides_moves() {
    // A passing check runs the action; a failing one ends the slice.
    let pages = vec![page_with_trigger(
        1,
        death_placement(P),
        vec![node(101, is(Q, S1)), node(102, set(Q, S2))],
        vec![edge(101, Port::True, 102)],
    )];
    let interp = support::interpreter(pages, vec![quest_q()]);
    let mut staged = world_with_quests(&[(Q, S1)]);
    let report = advance_now(&interp, &mut staged, &[died(P)], Limits::DEFAULT);
    assert_eq!(
        (report.slices[0].dispatches, report.slices[0].units),
        (2, 3)
    );
    assert_eq!(staged.quest_state(uid(Q)), Some(uid(S2)));

    let pages = vec![page_with_trigger(
        1,
        death_placement(P),
        vec![node(101, is(Q, S1)), node(102, set(Q, S2))],
        vec![edge(101, Port::True, 102)],
    )];
    let interp = support::interpreter(pages, vec![quest_q()]);
    let mut staged = stage(World::new(1));
    let report = advance_now(&interp, &mut staged, &[died(P)], Limits::DEFAULT);
    assert_eq!(
        (report.slices[0].dispatches, report.slices[0].units),
        (1, 1)
    );
    assert!(completed(&report, 0));
    assert_eq!(staged.quest_state(uid(Q)), None);

    // A false edge runs its own action.
    let pages = vec![page_with_trigger(
        1,
        death_placement(P),
        vec![
            node(101, is(Q, S1)),
            node(102, set(Q, S2)),
            node(103, set(Q2, S4)),
        ],
        vec![edge(101, Port::True, 102), edge(101, Port::False, 103)],
    )];
    let interp = support::interpreter(pages, vec![quest_q(), quest_q2()]);
    let mut staged = stage(World::new(1));
    let report = advance_now(&interp, &mut staged, &[died(P)], Limits::DEFAULT);
    assert_eq!(
        (report.slices[0].dispatches, report.slices[0].units),
        (2, 3)
    );
    assert_eq!(staged.quest_state(uid(Q2)), Some(uid(S4)));

    // Authored order decides: S1 then S2 commits both; S2 then S1 refuses.
    let pages = vec![page(
        1,
        vec![node(101, set(Q, S1)), node(102, set(Q, S2))],
        vec![edge(101, Port::Next, 102)],
    )];
    let interp = support::interpreter(pages, vec![quest_q()]);
    let mut staged = stage(World::new(1));
    let report = advance_now(&interp, &mut staged, &[died(P)], Limits::DEFAULT);
    assert_eq!(
        (report.slices[0].dispatches, report.slices[0].units),
        (2, 4)
    );
    assert_eq!(
        report.raised,
        vec![
            ScriptEvent::QuestEntered {
                quest: uid(Q),
                state: uid(S1)
            },
            ScriptEvent::QuestEntered {
                quest: uid(Q),
                state: uid(S2)
            },
        ]
    );

    let pages = vec![page(
        1,
        vec![node(101, set(Q, S2)), node(102, set(Q, S1))],
        vec![edge(101, Port::Next, 102)],
    )];
    let interp = support::interpreter(pages, vec![quest_q()]);
    let mut staged = stage(World::new(1));
    let report = advance_now(&interp, &mut staged, &[died(P)], Limits::DEFAULT);
    assert!(matches!(
        report.slices[0].outcome,
        SliceOutcome::Faulted(Fault::QuestMoveRefused { .. })
    ));
    assert_eq!(
        (report.slices[0].dispatches, report.slices[0].units),
        (1, 2)
    );
    assert_eq!(staged.quest_state(uid(Q)), None);
}

#[test]
fn b6_budgets_abort_exactly_at_the_limit() {
    assert_eq!(MAX_NODE_DISPATCHES, 1024);
    assert_eq!(MAX_EXECUTION_UNITS, 100_000);
    assert_eq!(MAX_SLICES_PER_ADVANCE, 256);
    assert_eq!(Limits::DEFAULT.dispatches(), 1024);
    assert_eq!(Limits::DEFAULT.units(), 100_000);
    assert_eq!(Limits::DEFAULT.slices(), 256);

    // 1024 chained checks complete; the 1025th entry aborts the slice.
    for (count, expected) in [(1024, true), (1025, false)] {
        let nodes: Vec<Node> = (0..count)
            .map(|index| node(1000 + index, is(Q, S1)))
            .collect();
        let edges: Vec<Edge> = (0..count - 1)
            .map(|index| edge(1000 + index, Port::True, 1000 + index + 1))
            .collect();
        let pages = vec![page_with_trigger(1, death_placement(P), nodes, edges)];
        let interp = support::interpreter(pages, vec![quest_q()]);
        let mut staged = world_with_quests(&[(Q, S1)]);
        let report = advance_now(&interp, &mut staged, &[died(P)], Limits::DEFAULT);
        assert_eq!(report.slices.len(), 1);
        if expected {
            assert!(completed(&report, 0));
            assert_eq!(
                (report.slices[0].dispatches, report.slices[0].units),
                (1024, 1024)
            );
        } else {
            assert!(matches!(
                report.slices[0].outcome,
                SliceOutcome::Faulted(Fault::Budget { .. })
            ));
            assert_eq!(
                (report.slices[0].dispatches, report.slices[0].units),
                (1025, 1024)
            );
        }
    }

    // Units count every effect: five sets fit ten units, the sixth exceeds it.
    let pages = |count: u128| {
        let nodes: Vec<Node> = (0..count)
            .map(|index| node(2000 + index, set(Q, S1)))
            .collect();
        let edges: Vec<Edge> = (0..count - 1)
            .map(|index| edge(2000 + index, Port::Next, 2000 + index + 1))
            .collect();
        vec![page_with_trigger(1, death_placement(P), nodes, edges)]
    };
    let limits = Limits::lowered(1024, 10, 256).expect("a lowered unit budget");
    let interp = support::interpreter(pages(5), vec![quest_q()]);
    let mut staged = stage(World::new(1));
    let report = advance_now(&interp, &mut staged, &[died(P)], limits);
    assert!(completed(&report, 0));
    assert_eq!(
        (report.slices[0].dispatches, report.slices[0].units),
        (5, 10)
    );
    let interp = support::interpreter(pages(6), vec![quest_q()]);
    let mut staged = stage(World::new(1));
    let report = advance_now(&interp, &mut staged, &[died(P)], limits);
    assert!(matches!(
        report.slices[0].outcome,
        SliceOutcome::Faulted(Fault::Budget {
            limit: BudgetLimit::ExecutionUnits,
            ..
        })
    ));
    assert_eq!(
        (report.slices[0].dispatches, report.slices[0].units),
        (6, 11)
    );

    assert_eq!(Limits::lowered(1024, 100_000, 256), Some(Limits::DEFAULT));
    assert_eq!(Limits::lowered(1025, 1, 1), None);
    assert_eq!(Limits::lowered(1, 100_001, 1), None);
    assert_eq!(Limits::lowered(1, 1, 257), None);
    assert_eq!(Limits::lowered(0, 1, 1), None);
}

#[test]
fn b6_a_fault_touches_only_its_slice() {
    let looping = page_with_trigger(
        2,
        death_placement(P),
        vec![node(201, is(Q, S1))],
        vec![edge(201, Port::True, 201)],
    );
    let pages = vec![
        page(1, vec![node(101, set(Q2, S4))], Vec::new()),
        looping,
        page(3, vec![node(301, set(Q, S2))], Vec::new()),
    ];
    let interp = support::interpreter(pages, vec![quest_q(), quest_q2()]);
    let mut staged = world_with_quests(&[(Q, S1)]);
    let report = advance_now(&interp, &mut staged, &[died(P)], Limits::DEFAULT);
    assert_eq!(report.slices.len(), 3);
    assert!(completed(&report, 0));
    assert!(matches!(
        report.slices[1].outcome,
        SliceOutcome::Faulted(Fault::Budget { .. })
    ));
    assert!(completed(&report, 2));
    assert_eq!(staged.quest_state(uid(Q)), Some(uid(S2)));
    assert_eq!(staged.quest_state(uid(Q2)), Some(uid(S4)));
}

fn many_handler(context: &PageContext, call: &ActionCall) -> Result<Vec<PageEffect>, HandlerError> {
    let count = match call.args.get("count") {
        Some(DataValue::Unsigned(count)) => *count,
        _ => return Err(HandlerError::Refused),
    };
    let world = context.world();
    let _ = world;
    Ok((0..count)
        .map(|_| PageEffect::SetQuestState {
            quest: uid(Q),
            state: uid(S1),
        })
        .collect())
}

fn no_handler(_context: &PageContext, _call: &ActionCall) -> Result<bool, HandlerError> {
    Err(HandlerError::Refused)
}

fn raw_handler(context: &PageContext, call: &ActionCall) -> Result<Vec<PageEffect>, HandlerError> {
    let quest = match call.args.get("quest") {
        Some(DataValue::ObjectRef(quest)) => *quest,
        _ => return Err(HandlerError::Refused),
    };
    let state = match call.args.get("state") {
        Some(DataValue::ObjectRef(state)) => *state,
        _ => return Err(HandlerError::Refused),
    };
    let _ = context.world();
    Ok(vec![PageEffect::SetQuestState { quest, state }])
}

fn many_signature() -> ActionSignature {
    ActionSignature {
        action_id: "test.many".into(),
        parameters: vec![ActionParameter {
            name: "count".into(),
            value_type: ValueType::Unsigned,
            required: true,
        }],
    }
}

fn no_signature() -> ActionSignature {
    ActionSignature {
        action_id: "test.no".into(),
        parameters: Vec::new(),
    }
}

fn raw_signature() -> ActionSignature {
    ActionSignature {
        action_id: "test.raw".into(),
        parameters: vec![
            ActionParameter {
                name: "quest".into(),
                value_type: ValueType::ObjectRef,
                required: true,
            },
            ActionParameter {
                name: "state".into(),
                value_type: ValueType::ObjectRef,
                required: true,
            },
        ],
    }
}

fn vocab_many_no() -> PageVocabulary {
    PageVocabulary::new(
        vec![EffectBinding {
            signature: many_signature(),
            handler: many_handler,
        }],
        vec![CheckBinding {
            signature: no_signature(),
            handler: no_handler,
        }],
    )
    .expect("the extras bind")
}

fn vocab_raw() -> PageVocabulary {
    PageVocabulary::new(
        vec![EffectBinding {
            signature: raw_signature(),
            handler: raw_handler,
        }],
        Vec::new(),
    )
    .expect("the raw extra binds")
}

fn unsigned_call(action_id: &str, count: u64) -> ActionCall {
    ActionCall {
        action_id: action_id.into(),
        args: BTreeMap::from([("count".to_owned(), DataValue::Unsigned(count))]),
    }
}

#[test]
fn b6_handler_errors_and_the_effect_limit() {
    let vocabulary = vocab_many_no();
    let pages = vec![page(
        1,
        vec![Node {
            id: uid(101),
            body: NodeBody::Action {
                call: unsigned_call("test.many", 32),
            },
        }],
        Vec::new(),
    )];
    let interp = Interpreter::new(pages, &[quest_q()], subject_index(), vocabulary)
        .expect("the extra page is valid");
    let mut staged = world_with_quests(&[(Q, S1)]);
    let report = advance_now(&interp, &mut staged, &[died(P)], Limits::DEFAULT);
    assert!(completed(&report, 0));
    assert_eq!(
        (report.slices[0].dispatches, report.slices[0].units),
        (1, 33)
    );

    let vocabulary = vocab_many_no();
    let pages = vec![page(
        1,
        vec![Node {
            id: uid(101),
            body: NodeBody::Action {
                call: unsigned_call("test.many", 33),
            },
        }],
        Vec::new(),
    )];
    let interp = Interpreter::new(pages, &[quest_q()], subject_index(), vocabulary)
        .expect("the extra page is valid");
    let mut staged = world_with_quests(&[(Q, S1)]);
    let report = advance_now(&interp, &mut staged, &[died(P)], Limits::DEFAULT);
    assert!(matches!(
        report.slices[0].outcome,
        SliceOutcome::Faulted(Fault::EffectLimit { node }) if node == uid(101)
    ));
    assert_eq!(
        (report.slices[0].dispatches, report.slices[0].units),
        (1, 1)
    );

    let vocabulary = vocab_many_no();
    let pages = vec![page(
        1,
        vec![Node {
            id: uid(101),
            body: NodeBody::Check {
                call: ActionCall {
                    action_id: "test.no".into(),
                    args: BTreeMap::new(),
                },
            },
        }],
        Vec::new(),
    )];
    let interp = Interpreter::new(pages, &[quest_q()], subject_index(), vocabulary)
        .expect("the extra page is valid");
    let mut staged = world_with_quests(&[(Q, S1)]);
    let report = advance_now(&interp, &mut staged, &[died(P)], Limits::DEFAULT);
    assert!(matches!(
        report.slices[0].outcome,
        SliceOutcome::Faulted(Fault::Handler { .. })
    ));
    assert_eq!(
        (report.slices[0].dispatches, report.slices[0].units),
        (1, 1)
    );
}

// ---------------------------------------------------------------------------
// B-7: quest moves (P5, P8b)
// ---------------------------------------------------------------------------

#[test]
fn b7_a_refused_move_discards_the_whole_slice() {
    // Startup already refuses the never-allowed S2-from-nothing move; the
    // run-time refusal here is the S1-fixed-then-S2 attempt after Q2's write.
    let pages = vec![page(
        1,
        vec![node(101, set(Q2, S4)), node(102, set(Q, S2))],
        vec![edge(101, Port::Next, 102)],
    )];
    let interp = support::interpreter(pages, vec![quest_q(), quest_q2()]);
    let mut staged = stage(World::new(1));
    let before = state_hash(staged.world());
    let before_camp = serde_json::to_vec(&camp(&staged)).expect("serializes");
    let report = advance_now(&interp, &mut staged, &[died(P)], Limits::DEFAULT);
    assert_eq!(report.slices.len(), 1);
    assert!(matches!(
        report.slices[0].outcome,
        SliceOutcome::Faulted(Fault::QuestMoveRefused { .. })
    ));
    assert_eq!(
        (report.slices[0].dispatches, report.slices[0].units),
        (2, 4)
    );
    assert!(report.raised.is_empty());
    assert_eq!(staged.quest_state(uid(Q)), None);
    assert_eq!(staged.quest_state(uid(Q2)), None);
    assert_eq!(state_hash(staged.world()), before);
    assert_eq!(
        serde_json::to_vec(&camp(&staged)).expect("serializes"),
        before_camp
    );

    // Control: from S1 the same slice commits both writes.
    let pages = vec![page(
        1,
        vec![node(101, set(Q2, S4)), node(102, set(Q, S2))],
        vec![edge(101, Port::Next, 102)],
    )];
    let interp = support::interpreter(pages, vec![quest_q(), quest_q2()]);
    let mut staged = world_with_quests(&[(Q, S1)]);
    let report = advance_now(&interp, &mut staged, &[died(P)], Limits::DEFAULT);
    assert!(completed(&report, 0));
    assert_eq!(
        (report.slices[0].dispatches, report.slices[0].units),
        (2, 4)
    );
    assert_eq!(staged.quest_state(uid(Q)), Some(uid(S2)));
    assert_eq!(staged.quest_state(uid(Q2)), Some(uid(S4)));
}

#[test]
fn b7_unknown_quest_and_stale_state_are_refused() {
    let vocabulary = vocab_raw();
    let raw = |quest: u128, state: u128| NodeBody::Action {
        call: ActionCall {
            action_id: "test.raw".into(),
            args: BTreeMap::from([
                ("quest".to_owned(), DataValue::ObjectRef(uid(quest))),
                ("state".to_owned(), DataValue::ObjectRef(uid(state))),
            ]),
        },
    };
    // No rule for u(99): the slice faults and nothing is raised.
    let pages = vec![page(1, vec![node(101, raw(99, S1))], Vec::new())];
    let interp = Interpreter::new(pages, &[quest_q()], subject_index(), vocabulary).expect("valid");
    let mut staged = world_with_quests(&[(Q, S1)]);
    let before = state_hash(staged.world());
    let before_camp = serde_json::to_vec(&camp(&staged)).expect("serializes");
    let report = advance_now(&interp, &mut staged, &[died(P)], Limits::DEFAULT);
    assert!(matches!(
        report.slices[0].outcome,
        SliceOutcome::Faulted(Fault::QuestMoveRefused {
            node,
            quest,
            from: None,
            to,
        }) if node == uid(101) && quest == uid(99) && to == uid(S1)
    ));
    assert_eq!(
        (report.slices[0].dispatches, report.slices[0].units),
        (1, 2)
    );
    assert!(report.raised.is_empty());
    assert_eq!(state_hash(staged.world()), before);
    assert_eq!(
        serde_json::to_vec(&camp(&staged)).expect("serializes"),
        before_camp
    );

    // A state outside the quest's states faults even when it equals `from`.
    let vocabulary = vocab_raw();
    let pages = vec![page(1, vec![node(101, raw(Q, 98))], Vec::new())];
    let interp = Interpreter::new(pages, &[quest_q()], subject_index(), vocabulary).expect("valid");
    let mut staged = stage(World::new(1));
    staged.set_quest_state(uid(Q), uid(98));
    let before = state_hash(staged.world());
    let before_camp = serde_json::to_vec(&camp(&staged)).expect("serializes");
    let report = advance_now(&interp, &mut staged, &[died(P)], Limits::DEFAULT);
    assert!(matches!(
        report.slices[0].outcome,
        SliceOutcome::Faulted(Fault::QuestMoveRefused { .. })
    ));
    assert_eq!(state_hash(staged.world()), before);
    assert_eq!(
        serde_json::to_vec(&camp(&staged)).expect("serializes"),
        before_camp
    );

    // Controls: setting the current state changes nothing; moving forward raises.
    let vocabulary = vocab_raw();
    let pages = vec![page(1, vec![node(101, raw(Q, S1))], Vec::new())];
    let interp = Interpreter::new(pages, &[quest_q()], subject_index(), vocabulary).expect("valid");
    let mut staged = world_with_quests(&[(Q, S1)]);
    let bytes = serde_json::to_vec(staged.world()).expect("serializes");
    let camp_bytes = serde_json::to_vec(&camp(&staged)).expect("serializes");
    let report = advance_now(&interp, &mut staged, &[died(P)], Limits::DEFAULT);
    assert!(completed(&report, 0));
    assert!(report.raised.is_empty());
    assert_eq!(
        serde_json::to_vec(staged.world()).expect("serializes"),
        bytes
    );
    assert_eq!(
        serde_json::to_vec(&camp(&staged)).expect("serializes"),
        camp_bytes
    );

    let vocabulary = vocab_raw();
    let pages = vec![page(1, vec![node(101, raw(Q, S2))], Vec::new())];
    let interp = Interpreter::new(pages, &[quest_q()], subject_index(), vocabulary).expect("valid");
    let mut staged = world_with_quests(&[(Q, S1)]);
    let report = advance_now(&interp, &mut staged, &[died(P)], Limits::DEFAULT);
    assert!(completed(&report, 0));
    assert_eq!(
        report.raised,
        vec![ScriptEvent::QuestEntered {
            quest: uid(Q),
            state: uid(S2)
        }]
    );
}

// ---------------------------------------------------------------------------
// B-8: commit, suspend, resume, fault (P11, P12)
// ---------------------------------------------------------------------------

#[test]
fn b8_a_faulted_resume_ends_its_continuation() {
    let pages = vec![page(
        1,
        vec![node(101, wait(1)), node(102, set(Q, S2))],
        vec![edge(101, Port::Next, 102)],
    )];
    let interp = support::interpreter(pages, vec![quest_q()]);
    let mut staged = stage(World::new(1));
    let report = advance_now(&interp, &mut staged, &[died(P)], Limits::DEFAULT);
    assert!(matches!(
        report.slices[0].outcome,
        SliceOutcome::Suspended { remaining: 1, .. }
    ));
    restage(&mut staged, |w, _| tick(w));
    let report = advance_now(&interp, &mut staged, &[], Limits::DEFAULT);
    assert!(matches!(
        report.slices[0].outcome,
        SliceOutcome::Faulted(Fault::QuestMoveRefused { .. })
    ));
    assert_eq!(
        (report.slices[0].dispatches, report.slices[0].units),
        (1, 2)
    );
    assert!(staged.world().continuations().is_empty());

    // Control: from S1 the resumed move commits.
    let pages = vec![page(
        1,
        vec![node(101, wait(1)), node(102, set(Q, S2))],
        vec![edge(101, Port::Next, 102)],
    )];
    let interp = support::interpreter(pages, vec![quest_q()]);
    let mut staged = stage(World::new(1));
    let report = advance_now(&interp, &mut staged, &[died(P)], Limits::DEFAULT);
    assert!(matches!(
        report.slices[0].outcome,
        SliceOutcome::Suspended { .. }
    ));
    staged.set_quest_state(uid(Q), uid(S1));
    restage(&mut staged, |w, _| tick(w));
    let report = advance_now(&interp, &mut staged, &[], Limits::DEFAULT);
    assert!(completed(&report, 0));
    assert!(staged.world().continuations().is_empty());
}

#[test]
fn b8_stale_continuations_are_removed_and_reported() {
    // G1 is P9's page: set(Q,S1) -> wait 3 -> set(Q,S2).
    let pages = vec![page(
        1,
        vec![
            node(101, set(Q, S1)),
            node(102, wait(3)),
            node(103, set(Q, S2)),
        ],
        vec![edge(101, Port::Next, 102), edge(102, Port::Next, 103)],
    )];
    let interp = support::interpreter(pages, vec![quest_q()]);
    let mut staged = stage(World::new(1));
    staged.spawn_continuation(ScriptContinuation {
        graph: uid(99),
        node: uid(98),
        remaining: 0,
    });
    let report = advance_now(&interp, &mut staged, &[], Limits::DEFAULT);
    assert_eq!(report.slices.len(), 1);
    assert_eq!(report.slices[0].graph, uid(99));
    assert_eq!(
        report.slices[0].cause,
        SliceCause::Resume { holder: eid(0) }
    );
    assert!(matches!(
        report.slices[0].outcome,
        SliceOutcome::Faulted(Fault::StaleContinuation { holder }) if holder == eid(0)
    ));
    assert_eq!(
        (report.slices[0].dispatches, report.slices[0].units),
        (0, 0)
    );
    assert!(!staged.world().contains(eid(0)));

    // The same for a live graph at an action node.
    let pages = vec![page(
        1,
        vec![
            node(101, set(Q, S1)),
            node(102, wait(3)),
            node(103, set(Q, S2)),
        ],
        vec![edge(101, Port::Next, 102), edge(102, Port::Next, 103)],
    )];
    let interp = support::interpreter(pages, vec![quest_q()]);
    let mut staged = stage(World::new(1));
    staged.spawn_continuation(ScriptContinuation {
        graph: uid(1),
        node: uid(101),
        remaining: 0,
    });
    let report = advance_now(&interp, &mut staged, &[], Limits::DEFAULT);
    assert!(matches!(
        report.slices[0].outcome,
        SliceOutcome::Faulted(Fault::StaleContinuation { .. })
    ));

    // Control: the wait node resumes and completes from S1.
    let pages = vec![page(
        1,
        vec![
            node(101, set(Q, S1)),
            node(102, wait(3)),
            node(103, set(Q, S2)),
        ],
        vec![edge(101, Port::Next, 102), edge(102, Port::Next, 103)],
    )];
    let interp = support::interpreter(pages, vec![quest_q()]);
    let mut staged = world_with_quests(&[(Q, S1)]);
    staged.spawn_continuation(ScriptContinuation {
        graph: uid(1),
        node: uid(102),
        remaining: 0,
    });
    let report = advance_now(&interp, &mut staged, &[], Limits::DEFAULT);
    assert!(completed(&report, 0));
    assert_eq!(
        (report.slices[0].dispatches, report.slices[0].units),
        (1, 2)
    );
    assert_eq!(staged.quest_state(uid(Q)), Some(uid(S2)));
}

// ---------------------------------------------------------------------------
// B-9: wait timing (P9, P10)
// ---------------------------------------------------------------------------

#[test]
fn b9_wait_suspends_commits_and_resumes() {
    let pages = vec![page(
        1,
        vec![
            node(101, set(Q, S1)),
            node(102, wait(3)),
            node(103, set(Q, S2)),
        ],
        vec![edge(101, Port::Next, 102), edge(102, Port::Next, 103)],
    )];
    let interp = support::interpreter(pages, vec![quest_q()]);
    let mut staged = stage(World::new(1));
    for _ in 0..5 {
        restage(&mut staged, |w, _| tick(w));
    }
    assert_eq!(staged.world().tick().get(), 5);
    let report = advance_now(&interp, &mut staged, &[died(P)], Limits::DEFAULT);
    assert_eq!(report.slices.len(), 1);
    assert_eq!(report.slices[0].graph, uid(1));
    assert!(matches!(
        report.slices[0].outcome,
        SliceOutcome::Suspended { holder, remaining: 3 } if holder == eid(0)
    ));
    assert_eq!(
        (report.slices[0].dispatches, report.slices[0].units),
        (2, 3)
    );
    assert_eq!(staged.quest_state(uid(Q)), Some(uid(S1)));
    assert_eq!(
        staged.world().continuations().get(eid(0)),
        Some(&ScriptContinuation {
            graph: uid(1),
            node: uid(102),
            remaining: 3
        })
    );

    restage(&mut staged, |w, _| tick(w));
    let report = advance_now(&interp, &mut staged, &[], Limits::DEFAULT);
    assert!(report.slices.is_empty(), "tick 6 is not due yet");
    restage(&mut staged, |w, _| tick(w));
    let report = advance_now(&interp, &mut staged, &[], Limits::DEFAULT);
    assert!(report.slices.is_empty(), "tick 7 is not due yet");
    restage(&mut staged, |w, _| tick(w));
    assert_eq!(staged.world().tick().get(), 8);
    let report = advance_now(&interp, &mut staged, &[], Limits::DEFAULT);
    assert_eq!(report.slices.len(), 1);
    assert_eq!(
        report.slices[0].cause,
        SliceCause::Resume { holder: eid(0) }
    );
    assert!(completed(&report, 0));
    assert_eq!(
        (report.slices[0].dispatches, report.slices[0].units),
        (1, 2)
    );
    assert_eq!(staged.quest_state(uid(Q)), Some(uid(S2)));
    assert!(staged.world().continuations().is_empty());
    assert!(!staged.world().contains(eid(0)));
}

#[test]
fn b9_wait_zero_and_a_second_wait_keep_one_holder() {
    let pages = vec![page(
        1,
        vec![
            node(101, wait(0)),
            node(102, wait(2)),
            node(103, set(Q, S1)),
        ],
        vec![edge(101, Port::Next, 102), edge(102, Port::Next, 103)],
    )];
    let interp = support::interpreter(pages, vec![quest_q()]);
    let mut staged = stage(World::new(1));
    let before_len = staged.world().len();
    let report = advance_now(&interp, &mut staged, &[died(P)], Limits::DEFAULT);
    assert_eq!(report.slices.len(), 1);
    assert!(matches!(
        report.slices[0].outcome,
        SliceOutcome::Suspended { holder, remaining: 0 } if holder == eid(0)
    ));
    assert_eq!(
        (report.slices[0].dispatches, report.slices[0].units),
        (1, 1)
    );

    restage(&mut staged, |w, _| tick(w));
    let during_len = staged.world().len();
    let report = advance_now(&interp, &mut staged, &[], Limits::DEFAULT);
    assert_eq!(report.slices.len(), 1);
    assert_eq!(
        report.slices[0].cause,
        SliceCause::Resume { holder: eid(0) }
    );
    assert!(matches!(
        report.slices[0].outcome,
        SliceOutcome::Suspended { holder, remaining: 2 } if holder == eid(0)
    ));
    assert_eq!(
        (report.slices[0].dispatches, report.slices[0].units),
        (1, 1)
    );
    assert_eq!(staged.world().len(), during_len);
    assert_eq!(staged.world().len(), before_len + 1);

    restage(&mut staged, |w, _| tick(w));
    restage(&mut staged, |w, _| tick(w));
    let report = advance_now(&interp, &mut staged, &[], Limits::DEFAULT);
    assert!(completed(&report, 0));
    assert_eq!(
        (report.slices[0].dispatches, report.slices[0].units),
        (1, 2)
    );
    assert_eq!(staged.quest_state(uid(Q)), Some(uid(S1)));
    assert!(!staged.world().contains(eid(0)));
}

// ---------------------------------------------------------------------------
// B-10: the E1 page shape
// ---------------------------------------------------------------------------

#[test]
fn b10_e1_pages_run_checks_then_actions_in_order() {
    // C1..Ck then A1..Am; the first false check ends the page.
    let pages = vec![page(
        1,
        vec![
            node(101, is(Q, S1)),
            node(102, is(Q3, S5)),
            node(103, set(Q, S2)),
            node(104, set(Q2, S4)),
        ],
        vec![
            edge(101, Port::True, 102),
            edge(102, Port::True, 103),
            edge(103, Port::Next, 104),
        ],
    )];
    let interp = support::interpreter(pages, vec![quest_q(), quest_q2(), quest_q3()]);
    let mut staged = world_with_quests(&[(Q, S1), (Q3, S5)]);
    let report = advance_now(&interp, &mut staged, &[died(P)], Limits::DEFAULT);
    assert!(completed(&report, 0));
    assert_eq!(
        (report.slices[0].dispatches, report.slices[0].units),
        (4, 6)
    );
    assert_eq!(staged.quest_state(uid(Q)), Some(uid(S2)));
    assert_eq!(staged.quest_state(uid(Q2)), Some(uid(S4)));

    // The second check fails: the actions never run.
    let pages = vec![page(
        1,
        vec![
            node(101, is(Q, S1)),
            node(102, is(Q3, S6)),
            node(103, set(Q, S2)),
        ],
        vec![edge(101, Port::True, 102), edge(102, Port::True, 103)],
    )];
    let interp = support::interpreter(pages, vec![quest_q(), quest_q3()]);
    let mut staged = world_with_quests(&[(Q, S1), (Q3, S5)]);
    let report = advance_now(&interp, &mut staged, &[died(P)], Limits::DEFAULT);
    assert!(completed(&report, 0));
    assert_eq!(
        (report.slices[0].dispatches, report.slices[0].units),
        (2, 2)
    );
    assert_eq!(staged.quest_state(uid(Q)), Some(uid(S1)));
}

// ---------------------------------------------------------------------------
// B-11: determinism and replay (P13)
// ---------------------------------------------------------------------------

#[test]
fn b11_save_and_load_mid_wait_is_identical() {
    let pages = vec![page(
        1,
        vec![
            node(101, set(Q, S1)),
            node(102, wait(3)),
            node(103, set(Q, S2)),
        ],
        vec![edge(101, Port::Next, 102), edge(102, Port::Next, 103)],
    )];
    let build = || support::interpreter(pages.clone(), vec![quest_q()]);
    let interp = build();
    let mut staged = stage(World::new(1));
    for _ in 0..5 {
        restage(&mut staged, |w, _| tick(w));
    }
    let report = advance_now(&interp, &mut staged, &[died(P)], Limits::DEFAULT);
    assert!(matches!(
        report.slices[0].outcome,
        SliceOutcome::Suspended { remaining: 3, .. }
    ));

    let (world_half, camp_half) = staged.clone().into_parts();
    let json = serde_json::to_string(&world_half).expect("the world serializes");
    let camp_json = serde_json::to_string(&camp_half).expect("the campaign serializes");
    let loaded_world: World = serde_json::from_str(&json).expect("the save loads");
    let loaded_camp: CampaignState = serde_json::from_str(&camp_json).expect("the save loads");
    let mut loaded = StagedState::new(loaded_world, loaded_camp);
    assert_eq!(state_hash(loaded.world()), state_hash(staged.world()));
    assert_eq!(
        serde_json::to_vec(loaded.world()).expect("serializes"),
        serde_json::to_vec(staged.world()).expect("serializes")
    );
    assert_eq!(
        serde_json::to_vec(&camp(&loaded)).expect("serializes"),
        serde_json::to_vec(&camp(&staged)).expect("serializes")
    );

    let second = build();
    for _ in 0..3 {
        restage(&mut staged, |w, _| tick(w));
        restage(&mut loaded, |w, _| tick(w));
    }
    let left = advance_now(&interp, &mut staged, &[], Limits::DEFAULT);
    let right = advance_now(&second, &mut loaded, &[], Limits::DEFAULT);
    assert_eq!(format!("{left:?}"), format!("{right:?}"));
    assert_eq!(state_hash(loaded.world()), state_hash(staged.world()));
    assert_eq!(
        serde_json::to_vec(&camp(&loaded)).expect("serializes"),
        serde_json::to_vec(&camp(&staged)).expect("serializes")
    );
    assert_eq!(staged.quest_state(uid(Q)), Some(uid(S2)));
    assert_eq!(loaded.quest_state(uid(Q)), Some(uid(S2)));
}

#[test]
fn b11_equal_inputs_give_equal_reports_and_bytes() {
    let pages = vec![page(1, vec![node(101, set(Q, S2))], Vec::new())];
    let first = support::interpreter(pages.clone(), vec![quest_q()]);
    let second = support::interpreter(pages, vec![quest_q()]);
    let mut left = world_with_quests(&[(Q, S1)]);
    let mut right = world_with_quests(&[(Q, S1)]);
    let left_report = advance_now(&first, &mut left, &[died(P)], Limits::DEFAULT);
    let right_report = advance_now(&second, &mut right, &[died(P)], Limits::DEFAULT);
    assert_eq!(format!("{left_report:?}"), format!("{right_report:?}"));
    assert_eq!(state_hash(left.world()), state_hash(right.world()));
    assert_eq!(
        serde_json::to_vec(left.world()).expect("serializes"),
        serde_json::to_vec(right.world()).expect("serializes")
    );
    assert_eq!(
        serde_json::to_vec(&camp(&left)).expect("serializes"),
        serde_json::to_vec(&camp(&right)).expect("serializes")
    );
}

// ---------------------------------------------------------------------------
// Vocabulary and index startup (P17)
// ---------------------------------------------------------------------------

#[test]
fn b17_vocabulary_and_index_startup() {
    let builtin = PageVocabulary::builtin();
    let action_ids: Vec<String> = builtin
        .actions()
        .iter()
        .map(|(id, _)| (*id).to_owned())
        .collect();
    assert_eq!(action_ids, vec!["quest.set".to_owned()]);
    let check_ids: Vec<String> = builtin
        .checks()
        .iter()
        .map(|(id, _)| (*id).to_owned())
        .collect();
    assert_eq!(check_ids, vec!["quest.is".to_owned()]);

    let error = PageVocabulary::new(
        vec![EffectBinding {
            signature: page_actions().remove(0),
            handler: dummy_effect,
        }],
        Vec::new(),
    )
    .expect_err("quest.set is reserved");
    assert_eq!(error.to_string(), "duplicate_action at /actions/quest.set");
    let error = PageVocabulary::new(
        Vec::new(),
        vec![CheckBinding {
            signature: page_checks().remove(0),
            handler: dummy_check,
        }],
    )
    .expect_err("quest.is is reserved");
    assert_eq!(error.to_string(), "duplicate_action at /actions/quest.is");

    let duplicate = SubjectIndex::new(vec![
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
            tags: Vec::new(),
        },
    ])
    .expect_err("P repeats");
    assert_eq!(duplicate, DuplicatePlacement { placement: uid(P) });
    assert_eq!(
        duplicate.to_string(),
        "DuplicatePlacement at script/subjects"
    );

    // Control: fresh extras bind.
    assert!(PageVocabulary::new(
        vec![EffectBinding {
            signature: many_signature(),
            handler: many_handler,
        }],
        vec![CheckBinding {
            signature: no_signature(),
            handler: no_handler,
        }],
    )
    .is_ok());
}

// ---------------------------------------------------------------------------
// Displays and sources (P20)
// ---------------------------------------------------------------------------

#[test]
fn b20_displays_and_sources() {
    assert_eq!(
        Fault::Budget {
            node: uid(101),
            limit: BudgetLimit::NodeDispatches
        }
        .to_string(),
        "Budget at script/page"
    );
    assert_eq!(
        Fault::Handler {
            node: uid(101),
            error: HandlerError::Refused
        }
        .to_string(),
        "Handler at script/page"
    );
    assert_eq!(
        Fault::EffectLimit { node: uid(101) }.to_string(),
        "EffectLimit at script/page"
    );
    assert_eq!(
        Fault::QuestMoveRefused {
            node: uid(101),
            quest: uid(Q),
            from: None,
            to: uid(S2)
        }
        .to_string(),
        "QuestMoveRefused at script/page"
    );
    assert_eq!(
        Fault::StaleContinuation { holder: eid(0) }.to_string(),
        "StaleContinuation at script/page"
    );
    let handler: Fault = Fault::Handler {
        node: uid(101),
        error: HandlerError::Refused,
    };
    assert_eq!(
        std::error::Error::source(&handler).map(|source| source.to_string()),
        Some("Refused".to_owned())
    );
    for fault in [
        Fault::Budget {
            node: uid(101),
            limit: BudgetLimit::NodeDispatches,
        },
        Fault::EffectLimit { node: uid(101) },
        Fault::QuestMoveRefused {
            node: uid(101),
            quest: uid(Q),
            from: None,
            to: uid(S2),
        },
        Fault::StaleContinuation { holder: eid(0) },
    ] {
        assert!(std::error::Error::source(&fault).is_none());
    }
    assert_eq!(BudgetLimit::NodeDispatches.to_string(), "NodeDispatches");
    assert_eq!(BudgetLimit::ExecutionUnits.to_string(), "ExecutionUnits");

    let actions_error = PageVocabulary::new(
        vec![EffectBinding {
            signature: page_actions().remove(0),
            handler: dummy_effect,
        }],
        Vec::new(),
    )
    .expect_err("reserved");
    assert_eq!(
        actions_error.to_string(),
        "duplicate_action at /actions/quest.set"
    );
    assert_eq!(
        std::error::Error::source(&actions_error).map(|source| source.to_string()),
        Some("duplicate_action at /actions/quest.set".to_owned())
    );
    let checks_error = PageVocabulary::new(
        Vec::new(),
        vec![CheckBinding {
            signature: page_checks().remove(0),
            handler: dummy_check,
        }],
    )
    .expect_err("reserved");
    assert_eq!(
        checks_error.to_string(),
        "duplicate_action at /actions/quest.is"
    );

    assert_eq!(
        DuplicatePlacement { placement: uid(P) }.to_string(),
        "DuplicatePlacement at script/subjects"
    );

    // PageProblem sources: Call carries its SignatureError, others carry none.
    let (pages, quests) = startup_pages();
    let error = Interpreter::new(pages, &quests, subject_index(), PageVocabulary::builtin())
        .expect_err("broken pages");
    let missing_arg = error
        .iter()
        .find(|problem| problem.pointer == "/nodes/1/body/call/args/state")
        .expect("page 208");
    assert!(matches!(missing_arg.code, ProblemCode::Call(_)));
    assert_eq!(
        std::error::Error::source(missing_arg).map(|source| source.to_string()),
        Some("missing_argument at /args/state".to_owned())
    );
    let missing_subject = error
        .iter()
        .find(|problem| problem.pointer == "/entry/subject")
        .expect("page 201");
    assert!(std::error::Error::source(missing_subject).is_none());
}

// ---------------------------------------------------------------------------
// Contract glue: every suite input used above is exactly the T053 fixture
// ---------------------------------------------------------------------------

#[test]
fn fixtures_match_the_contract_block() {
    assert_eq!((P, P2), (11, 12));
    assert_eq!((PREFAB_BOSS, PREFAB_WOLF), (21, 22));
    assert_eq!((Q, S1, S2, S3), (7, 5, 6, 8));
    assert_eq!((Q2, S4), (9, 10));
    assert_eq!((Q3, S5, S6), (30, 31, 32));
    assert_eq!(quest_q().id, uid(Q));
    assert_eq!(quest_q2().id, uid(Q2));
    assert_eq!(quest_q3().id, uid(Q3));
    assert_eq!(quests().len(), 3);
    let _ = json!({"fixture": "checked"});
    let _: EntityId = eid(9);
}
