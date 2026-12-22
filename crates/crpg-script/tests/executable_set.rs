#![forbid(unsafe_code)]
//! T187b pin test: `crpg-script`'s interpreter executes exactly
//! `crpg_data::EXECUTABLE_SET`, and `PAGES_CALL_OPERATIONS` is `false`
//! (T187 B-9, B-10; S12).

#[allow(dead_code)]
mod support;

use std::collections::BTreeMap;

use crpg_data::{EventGraph, NodeBody, Subject, Trigger, EXECUTABLE_SET};
use crpg_script::{Interpreter, PageProblem, PageVocabulary, ProblemCode, PAGES_CALL_OPERATIONS};
use support::{is, node, page_with_trigger, quests, set, subject_index, uid, wait, P, Q, S1, S2};

/// The trigger `kind` word for every `Trigger` variant, with no wildcard so a
/// new IR variant fails to compile here until this test decides about it.
fn classify(t: &Trigger) -> &'static str {
    match t {
        Trigger::AreaEnter => "area_enter",
        Trigger::AreaExit => "area_exit",
        Trigger::Interact => "interact",
        Trigger::DialogueNode => "dialogue_node",
        Trigger::QuestStateChange { .. } => "quest_state_change",
        Trigger::Timer { .. } => "timer",
        Trigger::CombatStart => "combat_start",
        Trigger::CombatEnd => "combat_end",
        Trigger::Death { .. } => "death",
        Trigger::ItemAcquired => "item_acquired",
        Trigger::Custom { .. } => "custom",
    }
}

/// The node body `kind` word for every `NodeBody` variant, with no wildcard so
/// a new IR variant fails to compile here until this test decides about it.
fn classify_node(b: &NodeBody) -> &'static str {
    match b {
        NodeBody::Condition { .. } => "condition",
        NodeBody::Action { .. } => "action",
        NodeBody::Branch { .. } => "branch",
        NodeBody::Sequence { .. } => "sequence",
        NodeBody::Wait { .. } => "wait",
        NodeBody::CallScript { .. } => "call_script",
        NodeBody::CallGraph { .. } => "call_graph",
        NodeBody::Check { .. } => "check",
    }
}

fn start(pages: Vec<EventGraph>) -> Result<Interpreter, Vec<PageProblem>> {
    Interpreter::new(pages, &quests(), subject_index(), PageVocabulary::builtin())
}

fn death_placement() -> Trigger {
    Trigger::Death {
        subject: Some(Subject::Placement { target: uid(P) }),
    }
}

#[test]
fn executable_set_matches_the_interpreter() {
    let triggers = [
        Trigger::AreaEnter,
        Trigger::AreaExit,
        Trigger::Interact,
        Trigger::DialogueNode,
        Trigger::QuestStateChange {
            quest: Some(uid(Q)),
            state: Some(uid(S1)),
        },
        Trigger::Timer { ticks: 1 },
        Trigger::CombatStart,
        Trigger::CombatEnd,
        death_placement(),
        Trigger::ItemAcquired,
        Trigger::Custom {
            id: "pkg.event".to_owned(),
        },
    ];
    for (i, trigger) in triggers.iter().enumerate() {
        let word = classify(trigger);
        assert_eq!(
            word,
            trigger.kind_word(),
            "classify guards the trigger list"
        );
        let graph = page_with_trigger(
            100 + i as u128,
            trigger.clone(),
            vec![node(200 + i as u128, wait(1))],
            Vec::new(),
        );
        let result = start(vec![graph]);
        let expected = EXECUTABLE_SET.triggers.contains(&word);
        assert_eq!(result.is_ok(), expected, "trigger {word}");
        if !expected {
            let problems = result.expect_err("an unsupported trigger is refused");
            assert_eq!(problems.len(), 1, "trigger {word} has one problem");
            assert_eq!(
                problems[0].code,
                ProblemCode::UnsupportedTrigger,
                "trigger {word}"
            );
        }
    }

    let bodies = [
        NodeBody::Condition {
            expr: "x".to_owned(),
        },
        set(Q, S2),
        NodeBody::Branch {
            expr: "x".to_owned(),
            cases: Vec::new(),
        },
        NodeBody::Sequence { nodes: Vec::new() },
        wait(1),
        NodeBody::CallScript {
            script_id: "s".to_owned(),
            args: BTreeMap::new(),
        },
        NodeBody::CallGraph {
            graph_id: uid(99),
            args: BTreeMap::new(),
        },
        is(Q, S1),
    ];
    for (i, body) in bodies.iter().enumerate() {
        let word = classify_node(body);
        assert_eq!(word, body.kind_word(), "classify_node guards the node list");
        let graph = page_with_trigger(
            300 + i as u128,
            death_placement(),
            vec![node(400 + i as u128, body.clone())],
            Vec::new(),
        );
        let result = start(vec![graph]);
        let expected = EXECUTABLE_SET.nodes.contains(&word);
        assert_eq!(result.is_ok(), expected, "node {word}");
        if !expected {
            let problems = result.expect_err("an unsupported node is refused");
            assert_eq!(problems.len(), 1, "node {word} has one problem");
            assert_eq!(
                problems[0].code,
                ProblemCode::UnsupportedNode,
                "node {word}"
            );
        }
    }

    let vocabulary = PageVocabulary::builtin();
    let actions: Vec<&str> = vocabulary
        .actions()
        .iter()
        .map(|(id, _signature)| id)
        .collect();
    assert_eq!(actions.as_slice(), EXECUTABLE_SET.actions);
    let checks: Vec<&str> = vocabulary
        .checks()
        .iter()
        .map(|(id, _signature)| id)
        .collect();
    assert_eq!(checks.as_slice(), EXECUTABLE_SET.checks);

    assert!(!std::hint::black_box(PAGES_CALL_OPERATIONS));
}
