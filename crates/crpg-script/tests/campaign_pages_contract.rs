//! T168c two-keys contract tests: the campaign page builder.
//!
//! Written from `tasks/T168.md` (T168c, Readings 15-17, C-1..C-3) through the
//! public `crpg-script` API only. Every expected value is hand-authored from
//! the contract text; none is read from running the code.

#[allow(dead_code)]
mod support;

use std::collections::BTreeMap;
use std::error::Error;

use crpg_core::Ulid;
use crpg_data::{
    read_document, Document, LoadedCampaign, Placement, PlacementsDocument, Quest, SourcePath,
    Subject, Trigger, TriggersDocument,
};
use crpg_script::{
    campaign_interpreter, campaign_placement_facts, AdvanceReport, CampaignPagesError,
    DuplicatePlacement, Interpreter, Limits, PageProblem, PageVocabulary, PlacementFacts,
    ProblemCode, ScriptEvent, SliceCause, SliceOutcome, SliceReport, SubjectIndex,
};
use crpg_sim::{StagedState, World};
use serde_json::json;
use support::{edge, node, page_with_trigger, quest, set, stage, uid, wait};

// ---------------------------------------------------------------------------
// Fixtures
// ---------------------------------------------------------------------------

fn key(path: &str) -> SourcePath {
    path.parse().expect("a valid logical path")
}

fn doc(bytes: &[u8]) -> Document {
    read_document(bytes).expect("a valid fixture document")
}

/// `combat_basic`'s placements, hero and goblin, plus `quests/main.json`.
fn base_docs() -> BTreeMap<SourcePath, Document> {
    let mut docs = BTreeMap::new();
    docs.insert(
        key("areas/start/placements.json"),
        doc(include_bytes!(
            "../../../campaigns/fixtures/combat_basic/areas/start/placements.json"
        )),
    );
    docs.insert(
        key("creatures/hero.json"),
        doc(include_bytes!(
            "../../../campaigns/fixtures/combat_basic/creatures/hero.json"
        )),
    );
    docs.insert(
        key("creatures/goblin.json"),
        doc(include_bytes!(
            "../../../campaigns/fixtures/combat_basic/creatures/goblin.json"
        )),
    );
    docs.insert(
        key("quests/main.json"),
        Document::Quest(quest(70, 71, &[(71, &[72]), (72, &[])])),
    );
    docs
}

fn camp(documents: BTreeMap<SourcePath, Document>) -> LoadedCampaign {
    LoadedCampaign {
        documents,
        index: BTreeMap::new(),
    }
}

fn triggers(graphs: Vec<crpg_data::EventGraph>) -> Document {
    Document::Triggers(TriggersDocument {
        area: uid(13),
        graphs,
        note: None,
    })
}

fn with_triggers(graphs: Vec<crpg_data::EventGraph>) -> LoadedCampaign {
    let mut docs = base_docs();
    docs.insert(key("areas/start/triggers.json"), triggers(graphs));
    camp(docs)
}

/// The hero's placement of `combat_basic` (`u(14)`, prefab `u(16)`).
fn hero_placement() -> Placement {
    match doc(include_bytes!(
        "../../../campaigns/fixtures/combat_basic/areas/start/placements.json"
    )) {
        Document::Placements(p) => p.placements[0].clone(),
        other => panic!("not a placements document: {other:?}"),
    }
}

fn placement(id: u128, prefab: u128, tags: &[&str]) -> Placement {
    let mut p = hero_placement();
    p.id = uid(id);
    p.prefab = uid(prefab);
    p.tags = tags.iter().map(|t| (*t).to_owned()).collect();
    p
}

fn placements_doc(area: u128, placements: Vec<Placement>) -> Document {
    Document::Placements(PlacementsDocument {
        area: uid(area),
        placements,
        note: None,
    })
}

fn creature_doc(id: u128, tags: &[&str]) -> Document {
    Document::Creature(
        serde_json::from_value(json!({
            "id": uid(id),
            "slug": format!("c-{id}"),
            "name": format!("fixture.c-{id}"),
            "stats": {},
            "tags": tags,
            "faction": null,
            "inventory": [],
        }))
        .expect("a valid creature"),
    )
}

fn item_doc(id: u128, tags: &[&str]) -> Document {
    Document::Item(
        serde_json::from_value(json!({
            "id": uid(id),
            "slug": format!("i-{id}"),
            "name": format!("fixture.i-{id}"),
            "stats": {},
            "tags": tags,
        }))
        .expect("a valid item"),
    )
}

fn prop_doc(id: u128, tags: &[&str]) -> Document {
    Document::Prop(
        serde_json::from_value(json!({
            "id": uid(id),
            "slug": format!("p-{id}"),
            "name": format!("fixture.p-{id}"),
            "tags": tags,
        }))
        .expect("a valid prop"),
    )
}

fn facts(placement: u128, prefab: u128, tags: &[&str]) -> PlacementFacts {
    PlacementFacts {
        placement: uid(placement),
        prefab: uid(prefab),
        tags: tags.iter().map(|t| (*t).to_owned()).collect(),
    }
}

fn death_of(placement: u128) -> Trigger {
    Trigger::Death {
        subject: Some(Subject::Placement {
            target: uid(placement),
        }),
    }
}

fn death_of_tag(tag: &str) -> Trigger {
    Trigger::Death {
        subject: Some(Subject::Tag {
            tag: tag.to_owned(),
        }),
    }
}

/// `M`: "when the goblin's placement dies, set quest 70 to 71, then 72".
fn mvp_page() -> crpg_data::EventGraph {
    page_with_trigger(
        1,
        death_of(15),
        vec![node(101, set(70, 71)), node(102, set(70, 72))],
        vec![edge(101, crpg_data::Port::Next, 102)],
    )
}

/// A page the interpreter refuses (`area_enter`), at `/entry/kind`.
fn unsupported_page(id: u128) -> crpg_data::EventGraph {
    page_with_trigger(id, Trigger::AreaEnter, vec![node(id + 1, wait(1))], vec![])
}

fn build(c: &LoadedCampaign) -> Interpreter {
    campaign_interpreter(c, PageVocabulary::builtin()).expect("the campaign builds")
}

fn refusal(c: &LoadedCampaign) -> CampaignPagesError {
    campaign_interpreter(c, PageVocabulary::builtin()).expect_err("the campaign is refused")
}

fn problem(object: u128, pointer: &str, code: ProblemCode) -> PageProblem {
    PageProblem {
        object: uid(object),
        pointer: pointer.to_owned(),
        code,
    }
}

/// `advance` on a fresh world with one `Died` event on placement `p`.
fn run(i: &Interpreter, p: u128) -> (AdvanceReport, StagedState) {
    let mut staged = stage(World::new(1));
    let report = i.advance_staged(
        &mut staged,
        &[ScriptEvent::Died {
            entity: support::eid(9),
            placement: uid(p),
        }],
        Limits::DEFAULT,
    );
    (report, staged)
}

fn completed(graph: u128, dispatches: u32, units: u32) -> SliceReport {
    SliceReport {
        graph: uid(graph),
        cause: SliceCause::Event { index: 0 },
        outcome: SliceOutcome::Completed,
        dispatches,
        units,
    }
}

fn graphs_run(report: &AdvanceReport) -> Vec<Ulid> {
    report.slices.iter().map(|s| s.graph).collect()
}

// ---------------------------------------------------------------------------
// C-2: build and run
// ---------------------------------------------------------------------------

#[test]
fn the_mvp_page_runs_on_the_right_placement_only() {
    let c = with_triggers(vec![mvp_page()]);
    let i = build(&c);

    let (report, staged) = run(&i, 15);
    assert_eq!(report.slices, vec![completed(1, 2, 4)]);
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
    assert_eq!(staged.quest_state(uid(70)), Some(uid(72)));

    // Control: the hero's placement and an unknown placement run nothing.
    for other in [14, 99] {
        let (report, staged) = run(&i, other);
        assert!(report.slices.is_empty(), "placement {other}");
        assert!(report.raised.is_empty());
        assert_eq!(staged.quest_state(uid(70)), None);
    }
}

#[test]
fn only_trigger_documents_hold_pages() {
    // A `crpg.graph/1` document, even an invalid page, even one sharing the
    // trigger page's id, contributes nothing (Reading 15).
    let mut c = with_triggers(vec![mvp_page()]);
    c.documents.insert(
        key("scripts/graphs/x.json"),
        Document::Graph(page_with_trigger(
            9,
            Trigger::AreaEnter,
            vec![node(10, wait(1))],
            vec![],
        )),
    );
    c.documents.insert(
        key("scripts/graphs/y.json"),
        Document::Graph(page_with_trigger(
            1,
            death_of(99),
            vec![node(11, wait(1))],
            vec![],
        )),
    );
    let i = build(&c);
    let (report, _) = run(&i, 15);
    assert_eq!(report.slices, vec![completed(1, 2, 4)]);

    // Control: the same invalid graph inside a triggers document is refused.
    let c = with_triggers(vec![
        mvp_page(),
        page_with_trigger(9, Trigger::AreaEnter, vec![node(10, wait(1))], vec![]),
    ]);
    assert_eq!(
        refusal(&c),
        CampaignPagesError::Pages(vec![problem(
            9,
            "/entry/kind",
            ProblemCode::UnsupportedTrigger
        )])
    );

    // A graph document that would fire is never run either.
    let mut c = camp(base_docs());
    c.documents.insert(
        key("scripts/graphs/z.json"),
        Document::Graph(page_with_trigger(
            2,
            death_of(15),
            vec![node(21, set(70, 71))],
            vec![],
        )),
    );
    let i = build(&c);
    let (report, staged) = run(&i, 15);
    assert!(report.slices.is_empty());
    assert_eq!(staged.quest_state(uid(70)), None);
}

#[test]
fn an_empty_campaign_builds_and_runs_nothing() {
    let c = camp(BTreeMap::new());
    assert_eq!(campaign_placement_facts(&c), Vec::<PlacementFacts>::new());
    let i = build(&c);
    let (report, staged) = run(&i, 15);
    assert!(report.slices.is_empty());
    assert!(report.raised.is_empty());
    assert_eq!(staged.quest_state(uid(70)), None);
}

#[test]
fn campaigns_without_pages_or_with_empty_trigger_documents_build() {
    // Placements and quests but no trigger document.
    let i = build(&camp(base_docs()));
    assert!(run(&i, 15).0.slices.is_empty());
    // A trigger document with no graphs.
    let i = build(&with_triggers(vec![]));
    assert!(run(&i, 15).0.slices.is_empty());
    // A trigger document and nothing else: no placements, no quests.
    let mut docs = BTreeMap::new();
    docs.insert(key("areas/start/triggers.json"), triggers(vec![]));
    assert!(campaign_interpreter(&camp(docs), PageVocabulary::builtin()).is_ok());
}

#[test]
fn pages_and_quests_come_from_every_document() {
    let mut c = with_triggers(vec![page_with_trigger(
        30,
        death_of(15),
        vec![node(301, set(70, 71))],
        vec![],
    )]);
    // A second triggers document, a second quest document.
    c.documents.insert(
        key("areas/yard/triggers.json"),
        triggers(vec![page_with_trigger(
            10,
            death_of(15),
            vec![node(101, set(80, 81))],
            vec![],
        )]),
    );
    c.documents.insert(
        key("quests/side.json"),
        Document::Quest(quest(80, 81, &[(81, &[])])),
    );
    let i = build(&c);
    let (report, staged) = run(&i, 15);
    // Matching pages run in ascending page id (T053 B-5).
    assert_eq!(graphs_run(&report), vec![uid(10), uid(30)]);
    assert!(report
        .slices
        .iter()
        .all(|s| s.outcome == SliceOutcome::Completed));
    assert_eq!(staged.quest_state(uid(70)), Some(uid(71)));
    assert_eq!(staged.quest_state(uid(80)), Some(uid(81)));
}

#[test]
fn without_the_quest_document_the_page_is_refused() {
    let mut c = with_triggers(vec![mvp_page()]);
    c.documents.remove(&key("quests/main.json"));
    let err = refusal(&c);
    let CampaignPagesError::Pages(v) = &err else {
        panic!("expected Pages, got {err:?}");
    };
    assert_eq!(
        v[0],
        problem(
            1,
            "/nodes/0/body/call/args/quest",
            ProblemCode::UnknownQuest
        )
    );
    // Equal to the interpreter's own answer for the same inputs.
    let subjects = SubjectIndex::new(campaign_placement_facts(&c)).expect("unique");
    let own = Interpreter::new(vec![mvp_page()], &[], subjects, PageVocabulary::builtin())
        .expect_err("refused");
    assert_eq!(v, &own);
}

// ---------------------------------------------------------------------------
// C-1: facts
// ---------------------------------------------------------------------------

#[test]
fn facts_are_every_placement_with_its_effective_tags() {
    let c = camp(base_docs());
    assert_eq!(
        campaign_placement_facts(&c),
        vec![facts(14, 16, &["fixture"]), facts(15, 17, &["fixture"])]
    );

    // The yard: own tags merged with the prefab's, sorted, de-duplicated; a
    // prefab with no document gives only the placement's own tags.
    let mut docs = base_docs();
    docs.insert(
        key("areas/yard/placements.json"),
        placements_doc(
            13,
            vec![
                placement(80, 17, &["boss", "fixture"]),
                placement(81, 99, &["zed", "alpha", "zed"]),
            ],
        ),
    );
    let c = camp(docs);
    assert_eq!(
        campaign_placement_facts(&c),
        vec![
            facts(14, 16, &["fixture"]),
            facts(15, 17, &["fixture"]),
            facts(80, 17, &["boss", "fixture"]),
            facts(81, 99, &["alpha", "zed"]),
        ]
    );
}

#[test]
fn facts_merge_prefab_tags_and_dedupe_in_sorted_order() {
    let mut docs = base_docs();
    docs.insert(
        key("areas/yard/placements.json"),
        placements_doc(
            13,
            vec![
                // own tags ["m", "fixture", "m"], prefab ["fixture"].
                placement(82, 17, &["m", "fixture", "m"]),
                // no own tags, no prefab document.
                placement(83, 98, &[]),
            ],
        ),
    );
    assert_eq!(
        campaign_placement_facts(&camp(docs)),
        vec![
            facts(14, 16, &["fixture"]),
            facts(15, 17, &["fixture"]),
            facts(82, 17, &["fixture", "m"]),
            facts(83, 98, &[]),
        ]
    );
}

#[test]
fn facts_follow_document_key_order_then_authored_order() {
    let mut docs = base_docs();
    // Sorts before `areas/start`, ids descending in authored order.
    docs.insert(
        key("areas/aaa/placements.json"),
        placements_doc(60, vec![placement(95, 17, &[]), placement(94, 16, &[])]),
    );
    // Sorts after it, the lowest id of all.
    docs.insert(
        key("areas/zzz/placements.json"),
        placements_doc(61, vec![placement(3, 99, &[])]),
    );
    assert_eq!(
        campaign_placement_facts(&camp(docs)),
        vec![
            facts(95, 17, &["fixture"]),
            facts(94, 16, &["fixture"]),
            facts(14, 16, &["fixture"]),
            facts(15, 17, &["fixture"]),
            facts(3, 99, &[]),
        ]
    );
}

#[test]
fn facts_take_tags_from_the_first_prefab_document_in_key_order() {
    let mut docs = BTreeMap::new();
    // Creature before prop in key order: the creature wins.
    docs.insert(
        key("creatures/dup.json"),
        creature_doc(200, &["from-creature"]),
    );
    docs.insert(key("props/dup.json"), prop_doc(200, &["from-prop"]));
    // Item before creature in key order: the item wins.
    docs.insert(key("items/x.json"), item_doc(201, &["from-item"]));
    docs.insert(
        key("zcreatures/x.json"),
        creature_doc(201, &["from-creature"]),
    );
    // A prop alone.
    docs.insert(key("props/only.json"), prop_doc(202, &["from-prop", "a"]));
    docs.insert(
        key("areas/yard/placements.json"),
        placements_doc(
            50,
            vec![
                placement(91, 200, &[]),
                placement(92, 201, &[]),
                placement(93, 202, &["m", "a"]),
            ],
        ),
    );
    assert_eq!(
        campaign_placement_facts(&camp(docs)),
        vec![
            facts(91, 200, &["from-creature"]),
            facts(92, 201, &["from-item"]),
            facts(93, 202, &["a", "from-prop", "m"]),
        ]
    );
}

#[test]
fn facts_keep_repeated_placements() {
    let mut docs = base_docs();
    docs.insert(
        key("areas/yard/placements.json"),
        placements_doc(13, vec![placement(14, 17, &["x"]), placement(14, 17, &[])]),
    );
    assert_eq!(
        campaign_placement_facts(&camp(docs)),
        vec![
            facts(14, 16, &["fixture"]),
            facts(15, 17, &["fixture"]),
            facts(14, 17, &["fixture", "x"]),
            facts(14, 17, &["fixture"]),
        ]
    );
}

#[test]
fn pages_may_name_placements_outside_the_first_area_and_match_by_prefab_and_tag() {
    let mut c = with_triggers(vec![
        // By a placement of another area.
        page_with_trigger(2, death_of(80), vec![node(21, set(70, 71))], vec![]),
        // By prefab `u(17)`: the goblin's and the yard's placement.
        page_with_trigger(
            3,
            Trigger::Death {
                subject: Some(Subject::Prefab { target: uid(17) }),
            },
            vec![node(31, set(80, 81))],
            vec![],
        ),
        // By tag: only the yard's own tag.
        page_with_trigger(4, death_of_tag("boss"), vec![node(41, set(82, 83))], vec![]),
    ]);
    c.documents.insert(
        key("areas/yard/placements.json"),
        placements_doc(50, vec![placement(80, 17, &["boss"])]),
    );
    c.documents.insert(
        key("quests/side.json"),
        Document::Quest(quest(80, 81, &[(81, &[])])),
    );
    c.documents.insert(
        key("quests/third.json"),
        Document::Quest(quest(82, 83, &[(83, &[])])),
    );
    let i = build(&c);

    let (report, _) = run(&i, 80);
    assert_eq!(graphs_run(&report), vec![uid(2), uid(3), uid(4)]);

    let (report, _) = run(&i, 15);
    assert_eq!(graphs_run(&report), vec![uid(3)]);

    let (report, _) = run(&i, 14);
    assert!(report.slices.is_empty());
}

// ---------------------------------------------------------------------------
// C-3: errors
// ---------------------------------------------------------------------------

#[test]
fn page_problems_refuse_the_build_with_every_problem() {
    let pages = vec![
        unsupported_page(6),
        page_with_trigger(8, death_of(99), vec![node(9, wait(1))], vec![]),
    ];
    let c = with_triggers(pages.clone());
    let err = refusal(&c);
    let expected = vec![
        problem(6, "/entry/kind", ProblemCode::UnsupportedTrigger),
        problem(8, "/entry/subject/target", ProblemCode::UnknownPlacement),
    ];
    assert_eq!(err, CampaignPagesError::Pages(expected.clone()));

    // Equal to `Interpreter::new`'s own error for the same inputs.
    let quests: Vec<Quest> = vec![quest(70, 71, &[(71, &[72]), (72, &[])])];
    let subjects = SubjectIndex::new(campaign_placement_facts(&c)).expect("unique");
    let own =
        Interpreter::new(pages, &quests, subjects, PageVocabulary::builtin()).expect_err("refused");
    assert_eq!(own, expected);

    assert_eq!(
        err.to_string(),
        "event pages refused: 00000000000000000000000006 unsupported_trigger at /entry/kind; \
         00000000000000000000000008 unknown_placement at /entry/subject/target"
    );
    assert!(err.source().is_none());

    // Control: the MVP page builds.
    assert!(
        campaign_interpreter(&with_triggers(vec![mvp_page()]), PageVocabulary::builtin()).is_ok()
    );
}

#[test]
fn problems_are_returned_in_the_interpreters_order_not_the_authored_one() {
    // Authored `[8, 6]`; `Interpreter::new` orders problems by object.
    let c = with_triggers(vec![unsupported_page(8), unsupported_page(6)]);
    assert_eq!(
        refusal(&c),
        CampaignPagesError::Pages(vec![
            problem(6, "/entry/kind", ProblemCode::UnsupportedTrigger),
            problem(8, "/entry/kind", ProblemCode::UnsupportedTrigger),
        ])
    );
}

#[test]
fn problems_across_documents_and_quests_are_all_reported() {
    // Page 5 twice (two documents) -> one DuplicateGraph; page 3 has a
    // missing start; quest 70 twice (two quest documents) -> DuplicateQuest.
    let mut broken = page_with_trigger(3, death_of(15), vec![node(31, wait(1))], vec![]);
    broken.start = uid(999);
    let valid5 = || page_with_trigger(5, death_of(15), vec![node(51, wait(1))], vec![]);
    let mut c = with_triggers(vec![valid5(), broken.clone()]);
    c.documents
        .insert(key("areas/yard/triggers.json"), triggers(vec![valid5()]));
    c.documents.insert(
        key("quests/dup.json"),
        Document::Quest(quest(70, 71, &[(71, &[])])),
    );
    let expected = vec![
        problem(3, "/start", ProblemCode::MissingStart),
        problem(5, "", ProblemCode::DuplicateGraph),
        problem(70, "", ProblemCode::DuplicateQuest),
    ];
    let err = refusal(&c);
    assert_eq!(err, CampaignPagesError::Pages(expected));
    assert_eq!(
        err.to_string(),
        "event pages refused: 00000000000000000000000003 missing_start at /start; \
         00000000000000000000000005 duplicate_graph at /; \
         00000000000000000000000026 duplicate_quest at /"
    );
}

#[test]
fn a_repeated_placement_is_refused_before_any_page_problem() {
    let mut c = with_triggers(vec![unsupported_page(6)]);
    c.documents.insert(
        key("areas/yard/placements.json"),
        placements_doc(13, vec![placement(14, 16, &[])]),
    );
    let err = refusal(&c);
    assert_eq!(
        err,
        CampaignPagesError::DuplicatePlacement(DuplicatePlacement { placement: uid(14) })
    );
    assert_eq!(err.to_string(), "DuplicatePlacement at script/subjects");
    let source = err.source().expect("the duplicate is the source");
    assert_eq!(source.to_string(), "DuplicatePlacement at script/subjects");
    assert_eq!(
        source.downcast_ref::<DuplicatePlacement>(),
        Some(&DuplicatePlacement { placement: uid(14) })
    );

    // Control: with the clone's id changed, the page problem shows instead.
    let mut c = with_triggers(vec![unsupported_page(6)]);
    c.documents.insert(
        key("areas/yard/placements.json"),
        placements_doc(13, vec![placement(80, 16, &[])]),
    );
    assert_eq!(
        refusal(&c),
        CampaignPagesError::Pages(vec![problem(
            6,
            "/entry/kind",
            ProblemCode::UnsupportedTrigger
        )])
    );
}

#[test]
fn the_reported_repeat_is_the_subject_indexs_own() {
    // Both `u(14)` and `u(15)` repeat; the yard sorts first in key order and
    // repeats `u(15)` first. `SubjectIndex::new`'s error names `u(14)`.
    let mut docs = base_docs();
    docs.insert(
        key("areas/aaa/placements.json"),
        placements_doc(60, vec![placement(15, 17, &[]), placement(14, 16, &[])]),
    );
    let c = camp(docs);
    let own = SubjectIndex::new(campaign_placement_facts(&c)).expect_err("repeated");
    assert_eq!(own, DuplicatePlacement { placement: uid(14) });
    assert_eq!(refusal(&c), CampaignPagesError::DuplicatePlacement(own));

    // A repeat inside one document counts too.
    let mut docs = base_docs();
    docs.insert(
        key("areas/yard/placements.json"),
        placements_doc(13, vec![placement(80, 16, &[]), placement(80, 17, &[])]),
    );
    assert_eq!(
        refusal(&camp(docs)),
        CampaignPagesError::DuplicatePlacement(DuplicatePlacement { placement: uid(80) })
    );
}

#[test]
fn error_text_and_sources_follow_c3_for_constructed_values() {
    let dup = DuplicatePlacement { placement: uid(1) };
    let err = CampaignPagesError::DuplicatePlacement(dup);
    assert_eq!(err.to_string(), dup.to_string());
    assert_eq!(err.to_string(), "DuplicatePlacement at script/subjects");
    assert_eq!(err.source().map(ToString::to_string), Some(dup.to_string()));

    // One problem: no separator; the root pointer shows as `/`.
    let one = CampaignPagesError::Pages(vec![problem(33, "", ProblemCode::MissingStart)]);
    assert_eq!(
        one.to_string(),
        "event pages refused: 00000000000000000000000011 missing_start at /"
    );
    assert!(one.source().is_none());

    // Three problems join with `; ` in the vector's order, not sorted.
    let three = CampaignPagesError::Pages(vec![
        problem(2, "/edges/0", ProblemCode::DanglingEdge),
        problem(1, "/start", ProblemCode::MissingStart),
        problem(33, "/entry/quest", ProblemCode::UnknownQuest),
    ]);
    assert_eq!(
        three.to_string(),
        "event pages refused: 00000000000000000000000002 dangling_edge at /edges/0; \
         00000000000000000000000001 missing_start at /start; \
         00000000000000000000000011 unknown_quest at /entry/quest"
    );
    assert!(three.source().is_none());

    // No problems: the prefix alone.
    assert_eq!(
        CampaignPagesError::Pages(vec![]).to_string(),
        "event pages refused: "
    );
    assert!(CampaignPagesError::Pages(vec![]).source().is_none());
}

#[test]
fn a_problem_with_its_own_source_still_gives_no_error_source() {
    // A call that fails its signature: the problem carries a source, the
    // campaign error does not expose it.
    let mut bad = mvp_page();
    bad.nodes[0] = node(
        101,
        crpg_data::NodeBody::Action {
            call: crpg_data::ActionCall {
                action_id: crpg_data::QUEST_SET.to_owned(),
                args: BTreeMap::new(),
            },
        },
    );
    let err = refusal(&with_triggers(vec![bad]));
    let CampaignPagesError::Pages(v) = &err else {
        panic!("expected Pages, got {err:?}");
    };
    assert_eq!(v.len(), 1);
    assert_eq!(v[0].object, uid(1));
    assert!(matches!(v[0].code, ProblemCode::Call(_)));
    assert!(err.source().is_none());
}
