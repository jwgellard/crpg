//! Public acceptance for the campaign page builder (T168c).
//!
//! Every assertion goes through public APIs: real authored documents read from
//! the checked-in `combat_basic` fixture, the `support` page and quest
//! builders, and a real `crpg_sim` `World`. Expected values are written out
//! from the T168 contract, never read back from a running build.

use std::collections::BTreeMap;
use std::error::Error;
use std::str::FromStr;

use crpg_data::{
    read_document, Document, EventGraph, LoadedCampaign, Placement, PlacementsDocument, Port,
    SourcePath, Subject, Trigger, TriggersDocument,
};
use crpg_script::{
    campaign_interpreter, campaign_placement_facts, CampaignPagesError, DuplicatePlacement,
    Interpreter, Limits, PageProblem, PageVocabulary, PlacementFacts, ProblemCode, ScriptEvent,
    SliceCause, SliceOutcome, SliceReport, SubjectIndex,
};
use crpg_sim::{StagedState, World};

#[allow(dead_code)]
mod support;
use support::*;

// ---------------------------------------------------------------------------
// Fixtures
// ---------------------------------------------------------------------------

fn path(text: &str) -> SourcePath {
    SourcePath::from_str(text).expect("a valid logical path")
}

/// The three `combat_basic` documents the builder reads.
fn fixture_documents() -> BTreeMap<SourcePath, Document> {
    let fixtures: [(&str, &[u8]); 3] = [
        (
            "areas/start/placements.json",
            include_bytes!("../../../campaigns/fixtures/combat_basic/areas/start/placements.json"),
        ),
        (
            "creatures/hero.json",
            include_bytes!("../../../campaigns/fixtures/combat_basic/creatures/hero.json"),
        ),
        (
            "creatures/goblin.json",
            include_bytes!("../../../campaigns/fixtures/combat_basic/creatures/goblin.json"),
        ),
    ];
    let mut documents = BTreeMap::new();
    for (source, bytes) in fixtures {
        documents.insert(
            path(source),
            read_document(bytes).expect("a fixture document"),
        );
    }
    documents
}

/// Quest `Q = u(70)`: entry `S = u(71)`; `S` moves to `D = u(72)`, `D` none.
fn main_quest() -> crpg_data::Quest {
    quest(70, 71, &[(71, &[72]), (72, &[])])
}

fn triggers(area: u128, graphs: Vec<EventGraph>) -> Document {
    Document::Triggers(TriggersDocument {
        area: uid(area),
        graphs,
        note: None,
    })
}

/// `docs`: the fixture documents, `quests/main.json` and one triggers document
/// holding `graphs`.
fn docs(graphs: Vec<EventGraph>) -> BTreeMap<SourcePath, Document> {
    let mut documents = fixture_documents();
    documents.insert(path("quests/main.json"), Document::Quest(main_quest()));
    documents.insert(path("areas/start/triggers.json"), triggers(13, graphs));
    documents
}

/// A loaded campaign over `documents` with no index (the builder never reads it).
fn camp(documents: BTreeMap<SourcePath, Document>) -> LoadedCampaign {
    LoadedCampaign {
        documents,
        index: BTreeMap::new(),
    }
}

/// `M`: the MVP page "when the goblin dies, complete the quest".
fn mvp_page() -> EventGraph {
    page_with_trigger(
        1,
        Trigger::Death {
            subject: Some(Subject::Placement { target: uid(15) }),
        },
        vec![node(101, set(70, 71)), node(102, set(70, 72))],
        vec![edge(101, Port::Next, 102)],
    )
}

fn building(campaign: &LoadedCampaign) -> Interpreter {
    campaign_interpreter(campaign, PageVocabulary::builtin()).expect("the campaign pages build")
}

fn refused(campaign: &LoadedCampaign) -> CampaignPagesError {
    campaign_interpreter(campaign, PageVocabulary::builtin())
        .expect_err("the campaign pages are refused")
}

/// `run(i, p)`: one death of placement `u(p)` on a fresh `World::new(1)`.
fn run_world(
    interpreter: &Interpreter,
    placement: u128,
) -> (StagedState, crpg_script::AdvanceReport) {
    let mut staged = stage(World::new(1));
    let report = interpreter.advance_staged(&mut staged, &[died(placement)], Limits::DEFAULT);
    (staged, report)
}

fn run(interpreter: &Interpreter, placement: u128) -> crpg_script::AdvanceReport {
    run_world(interpreter, placement).1
}

/// One placement cloned out of `areas/start/placements.json` by id.
fn start_placement(id: u128) -> Placement {
    let documents = fixture_documents();
    let Document::Placements(start) = documents
        .get(&path("areas/start/placements.json"))
        .expect("the fixture placements")
    else {
        panic!("the fixture placements document");
    };
    start
        .placements
        .iter()
        .find(|placement| placement.id == uid(id))
        .cloned()
        .expect("the fixture placement")
}

/// Adds `areas/yard/placements.json` to `documents`.
fn with_yard(
    mut documents: BTreeMap<SourcePath, Document>,
    placements: Vec<Placement>,
) -> BTreeMap<SourcePath, Document> {
    documents.insert(
        path("areas/yard/placements.json"),
        Document::Placements(PlacementsDocument {
            area: uid(13),
            placements,
            note: None,
        }),
    );
    documents
}

fn fact(placement: u128, prefab: u128, tags: &[&str]) -> PlacementFacts {
    PlacementFacts {
        placement: uid(placement),
        prefab: uid(prefab),
        tags: tags.iter().map(|tag| (*tag).to_owned()).collect(),
    }
}

fn completed_slice(graph: u128, dispatches: u32, units: u32) -> SliceReport {
    SliceReport {
        graph: uid(graph),
        cause: SliceCause::Event { index: 0 },
        outcome: SliceOutcome::Completed,
        dispatches,
        units,
    }
}

// ---------------------------------------------------------------------------
// C1
// ---------------------------------------------------------------------------

/// C-1, C-2: the MVP page builds from a campaign and runs on the goblin only.
#[test]
fn the_mvp_page_builds_from_a_campaign_and_runs() {
    let campaign = camp(docs(vec![mvp_page()]));
    let interpreter = building(&campaign);

    let (staged, report) = run_world(&interpreter, 15);
    assert_eq!(
        report.slices,
        vec![completed_slice(1, 2, 4)],
        "one fresh slice of M, two dispatches and four units"
    );
    assert_eq!(
        report.raised,
        vec![
            ScriptEvent::QuestEntered {
                quest: uid(70),
                state: uid(71)
            },
            ScriptEvent::QuestEntered {
                quest: uid(70),
                state: uid(72)
            },
        ]
    );
    assert_eq!(report.skipped_firings, 0);
    assert_eq!(report.deferred_resumes, 0);
    assert_eq!(staged.quest_state(uid(70)), Some(uid(72)));

    let (control, control_report) = run_world(&interpreter, 14);
    assert!(
        control_report.slices.is_empty(),
        "the hero's death matches no page"
    );
    assert!(control_report.raised.is_empty());
    assert_eq!(control.quest_state(uid(70)), None);
}

// ---------------------------------------------------------------------------
// C2
// ---------------------------------------------------------------------------

/// C-1: every placement with its prefab's effective tags, in key then
/// authored order, covering a placement outside the open encounter.
#[test]
fn facts_are_every_placement_with_its_effective_tags() {
    let campaign = camp(docs(vec![mvp_page()]));
    assert_eq!(
        campaign_placement_facts(&campaign),
        vec![fact(14, 16, &["fixture"]), fact(15, 17, &["fixture"])]
    );

    let mut boss = start_placement(14);
    boss.id = uid(80);
    boss.prefab = uid(17);
    boss.tags = vec!["boss".to_owned(), "fixture".to_owned()];
    let mut unknown = start_placement(14);
    unknown.id = uid(81);
    unknown.prefab = uid(99);
    unknown.tags = vec!["zed".to_owned(), "alpha".to_owned(), "zed".to_owned()];

    let boss_page = page_with_trigger(
        2,
        Trigger::Death {
            subject: Some(Subject::Tag {
                tag: "boss".to_owned(),
            }),
        },
        vec![node(201, set(70, 71))],
        Vec::new(),
    );
    let campaign = camp(with_yard(docs(vec![boss_page]), vec![boss, unknown]));

    assert_eq!(
        campaign_placement_facts(&campaign),
        vec![
            fact(14, 16, &["fixture"]),
            fact(15, 17, &["fixture"]),
            fact(80, 17, &["boss", "fixture"]),
            fact(81, 99, &["alpha", "zed"]),
        ],
        "yard placements append in key order; the unknown prefab has no tags"
    );

    let interpreter = building(&campaign);
    let report = run(&interpreter, 80);
    assert_eq!(report.slices, vec![completed_slice(2, 1, 2)]);
    assert!(
        run(&interpreter, 15).slices.is_empty(),
        "the goblin has no boss tag"
    );
}

// ---------------------------------------------------------------------------
// C3
// ---------------------------------------------------------------------------

/// C-2, C-3: every page problem is returned unchanged and reworded once.
#[test]
fn page_problems_refuse_the_build_with_every_problem() {
    let graphs = vec![
        page_with_trigger(6, Trigger::AreaEnter, vec![node(7, wait(1))], Vec::new()),
        page_with_trigger(
            8,
            Trigger::Death {
                subject: Some(Subject::Placement { target: uid(99) }),
            },
            vec![node(9, wait(1))],
            Vec::new(),
        ),
    ];
    let campaign = camp(docs(graphs.clone()));
    let error = refused(&campaign);

    let expected = vec![
        PageProblem {
            object: uid(6),
            pointer: "/entry/kind".to_owned(),
            code: ProblemCode::UnsupportedTrigger,
        },
        PageProblem {
            object: uid(8),
            pointer: "/entry/subject/target".to_owned(),
            code: ProblemCode::UnknownPlacement,
        },
    ];
    assert_eq!(error, CampaignPagesError::Pages(expected.clone()));

    let subjects = SubjectIndex::new(campaign_placement_facts(&campaign)).expect("each id once");
    let own = Interpreter::new(graphs, &[main_quest()], subjects, PageVocabulary::builtin())
        .expect_err("the same problems");
    assert_eq!(error, CampaignPagesError::Pages(own));

    assert_eq!(
        error.to_string(),
        "event pages refused: 00000000000000000000000006 unsupported_trigger at /entry/kind; \
         00000000000000000000000008 unknown_placement at /entry/subject/target"
    );
    assert!(error.source().is_none());

    assert!(campaign_interpreter(&camp(docs(vec![mvp_page()])), PageVocabulary::builtin()).is_ok());
}

// ---------------------------------------------------------------------------
// C4
// ---------------------------------------------------------------------------

/// C-2, C-3: a repeated placement is refused before any page problem.
#[test]
fn a_repeated_placement_is_refused_first() {
    let duplicate = start_placement(14);
    let bad_page = page_with_trigger(6, Trigger::AreaEnter, vec![node(7, wait(1))], Vec::new());

    let campaign = camp(with_yard(docs(vec![bad_page]), vec![duplicate]));
    let error = refused(&campaign);
    assert_eq!(
        error,
        CampaignPagesError::DuplicatePlacement(DuplicatePlacement { placement: uid(14) })
    );
    assert_eq!(error.to_string(), "DuplicatePlacement at script/subjects");
    let source = error.source().expect("the duplicate is the source");
    assert_eq!(source.to_string(), "DuplicatePlacement at script/subjects");

    let mut renamed = start_placement(14);
    renamed.id = uid(80);
    let control = refused(&camp(with_yard(
        docs(vec![page_with_trigger(
            6,
            Trigger::AreaEnter,
            vec![node(7, wait(1))],
            Vec::new(),
        )]),
        vec![renamed],
    )));
    assert_eq!(
        control,
        CampaignPagesError::Pages(vec![PageProblem {
            object: uid(6),
            pointer: "/entry/kind".to_owned(),
            code: ProblemCode::UnsupportedTrigger,
        }])
    );
}

// ---------------------------------------------------------------------------
// C5
// ---------------------------------------------------------------------------

/// C-2, Reading 15: only `crpg.triggers/1` documents hold pages.
#[test]
fn only_trigger_documents_hold_pages() {
    let loose_graph = page_with_trigger(9, Trigger::AreaEnter, vec![node(10, wait(1))], Vec::new());

    let mut documents = docs(vec![mvp_page()]);
    documents.insert(
        path("scripts/graphs/x.json"),
        Document::Graph(loose_graph.clone()),
    );
    let campaign = camp(documents);
    let interpreter = building(&campaign);
    assert_eq!(run(&interpreter, 15).slices, vec![completed_slice(1, 2, 4)]);

    let empty = camp(BTreeMap::new());
    let interpreter = building(&empty);
    let report = run(&interpreter, 15);
    assert!(report.slices.is_empty());
    assert!(report.raised.is_empty());

    let control = refused(&camp(docs(vec![loose_graph])));
    assert_eq!(
        control,
        CampaignPagesError::Pages(vec![PageProblem {
            object: uid(9),
            pointer: "/entry/kind".to_owned(),
            code: ProblemCode::UnsupportedTrigger,
        }])
    );
}
