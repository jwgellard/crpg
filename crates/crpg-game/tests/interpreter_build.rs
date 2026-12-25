//! T194d contract tests: the per-host page interpreter build (B1–B4).

mod support;

use std::str::FromStr;

use crpg_core::{GenerationalArena, Ulid};
use crpg_data::{ActionCall, ActionSignature};
use crpg_script::{
    campaign_interpreter, AdvanceReport, CheckBinding, EffectBinding, HandlerError, Interpreter,
    Limits, PageContext, PageEffect, PageVocabulary, ScriptEvent,
};
use crpg_sim::{CampaignState, StagedState, World};
use support::{fixture, loaded, ok, u};

const Q000: &str = "0000000000000000000000Q000";

fn died() -> ScriptEvent {
    let mut arena = GenerationalArena::<()>::new();
    let entity = arena.insert(());
    ScriptEvent::Died {
        entity,
        placement: u(15),
    }
}

fn run(interpreter: &Interpreter) -> (AdvanceReport, StagedState) {
    let mut staged = StagedState::new(World::new(7), CampaignState::new());
    let report = interpreter.advance_staged(&mut staged, &[died()], Limits::DEFAULT);
    (report, staged)
}

fn q000() -> Ulid {
    Ulid::from_str(Q000).expect("Q000 is a ulid")
}

fn sig(id: &str) -> ActionSignature {
    ActionSignature {
        action_id: id.to_owned(),
        parameters: Vec::new(),
    }
}

fn no_effects(_: &PageContext<'_>, _: &ActionCall) -> Result<Vec<PageEffect>, HandlerError> {
    Ok(Vec::new())
}

fn always(_: &PageContext<'_>, _: &ActionCall) -> Result<bool, HandlerError> {
    Ok(true)
}

// B1
#[test]
fn the_host_interpreter_runs_like_campaign_interpreter() {
    let pages = fixture("pages");
    let host = ok(&pages)
        .definition
        .build_interpreter(PageVocabulary::builtin())
        .expect("host interpreter builds");
    let reference = campaign_interpreter(&loaded(&pages), PageVocabulary::builtin())
        .expect("campaign interpreter builds");
    let (host_report, host_staged) = run(&host);
    let (reference_report, reference_staged) = run(&reference);
    assert_eq!(host_report, reference_report);
    assert!(!host_report.slices.is_empty());
    assert_eq!(
        host_staged.quest_state(q000()),
        reference_staged.quest_state(q000())
    );
    assert!(host_staged.quest_state(q000()).is_some());
}

// B2
#[test]
fn each_call_builds_a_fresh_interpreter() {
    let pages = fixture("pages");
    let compiled = ok(&pages);
    let first = compiled
        .definition
        .build_interpreter(PageVocabulary::builtin())
        .expect("first interpreter builds");
    let second = compiled
        .definition
        .build_interpreter(PageVocabulary::builtin())
        .expect("second interpreter builds");
    assert_eq!(format!("{first:?}"), format!("{second:?}"));

    let reference = campaign_interpreter(&loaded(&pages), PageVocabulary::builtin())
        .expect("campaign interpreter builds");
    let (expected_report, expected_staged) = run(&reference);
    let (first_report, first_staged) = run(&first);
    let (second_report, second_staged) = run(&second);
    assert_eq!(first_report, expected_report);
    assert_eq!(second_report, expected_report);
    assert_eq!(
        first_staged.quest_state(q000()),
        expected_staged.quest_state(q000())
    );
    assert_eq!(
        second_staged.quest_state(q000()),
        expected_staged.quest_state(q000())
    );
}

// B3
#[test]
fn host_extras_extend_the_vocabulary() {
    let vocabulary = PageVocabulary::new(
        vec![EffectBinding {
            signature: sig("mygame.open_door"),
            handler: no_effects,
        }],
        vec![CheckBinding {
            signature: sig("mygame.is_open"),
            handler: always,
        }],
    )
    .expect("vocabulary builds");

    let pages = fixture("pages");
    let interpreter = ok(&pages)
        .definition
        .build_interpreter(vocabulary)
        .expect("interpreter builds with host extras");
    let reference = campaign_interpreter(&loaded(&pages), PageVocabulary::builtin())
        .expect("campaign interpreter builds");
    let (actual_report, actual_staged) = run(&interpreter);
    let (expected_report, expected_staged) = run(&reference);
    assert_eq!(actual_report, expected_report);
    assert_eq!(
        actual_staged.quest_state(q000()),
        expected_staged.quest_state(q000())
    );
}

// B4
#[test]
fn a_campaign_without_pages_builds_an_empty_interpreter() {
    let basic = fixture("basic");
    let interpreter = ok(&basic)
        .definition
        .build_interpreter(PageVocabulary::builtin())
        .expect("empty interpreter builds");
    assert_eq!(
        format!("{interpreter:?}"),
        "Interpreter { pages: [], quests: [], .. }"
    );
}
