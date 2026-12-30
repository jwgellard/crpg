#![forbid(unsafe_code)]
//! T187a executable set, page runnable errors, encounter findings, and the
//! table-driven `not_executed` warnings (crpg-data).
mod support;

use crpg_core::{Fx16_16, Ulid};
use crpg_data::{
    id_namespace, is_engine_namespace, is_id_part, is_operation_id, load_campaign,
    not_executed_findings, page_actions, page_checks, validate, validate_runnable, ActionCall,
    Area, Condition, DataValue, Diagnostic, DiagnosticCode, Document, Encounter,
    EncounterParticipant, EventGraph, ExecutableSet, Faction, FactionRelation, Item,
    LoadedCampaign, Node, NodeBody, NotExecutedRow, ObjectKind, OverrideValue, Prop, Quest,
    QuestState, Severity, SourcePath, StatKindWire, Subject, Trigger, TriggersDocument, ValueType,
    VarDecl, VariableScope, ENGINE_NAMESPACES, EXECUTABLE_SET, NOT_EXECUTED, QUEST_IS, QUEST_SET,
};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn id(n: u128) -> Ulid {
    Ulid::from_u128(n)
}

fn path(text: &str) -> SourcePath {
    text.parse().unwrap()
}

fn engine() -> semver::Version {
    "0.1.0".parse().unwrap()
}

fn repo(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join(relative)
}

fn read_tree(root: &Path) -> BTreeMap<SourcePath, Vec<u8>> {
    fn walk(dir: &Path, root: &Path, out: &mut BTreeMap<SourcePath, Vec<u8>>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let entry = entry.unwrap();
            let file = entry.path();
            let kind = entry.file_type().unwrap();
            if kind.is_dir() {
                walk(&file, root, out);
            } else if kind.is_file() {
                if file.file_name().unwrap() == ".gitattributes" {
                    continue;
                }
                let relative = file
                    .strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                out.insert(relative.parse().unwrap(), std::fs::read(&file).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}

fn load_tree(relative: &str) -> LoadedCampaign {
    let files = read_tree(&repo(relative));
    load_campaign(&files, &engine()).expect("campaign loads")
}

fn fixture_a() -> LoadedCampaign {
    load_campaign(&support::fixture_files(), &engine()).unwrap()
}

fn fixture_b() -> LoadedCampaign {
    load_tree("campaigns/fixtures/combat_basic")
}

fn placements_mut<'a>(
    loaded: &'a mut LoadedCampaign,
    file: &str,
) -> &'a mut crpg_data::PlacementsDocument {
    match loaded.documents.get_mut(&path(file)).unwrap() {
        Document::Placements(placements) => placements,
        _ => panic!("placements"),
    }
}

fn world_mut(loaded: &mut LoadedCampaign) -> &mut crpg_data::World {
    match loaded
        .documents
        .get_mut(&path("worlds/world.json"))
        .unwrap()
    {
        Document::World(world) => world,
        _ => panic!("world"),
    }
}

fn area_mut<'a>(loaded: &'a mut LoadedCampaign, file: &str) -> &'a mut Area {
    match loaded.documents.get_mut(&path(file)).unwrap() {
        Document::Area(area) => area,
        _ => panic!("area"),
    }
}

fn encounter_mut<'a>(loaded: &'a mut LoadedCampaign, file: &str) -> &'a mut Encounter {
    match loaded.documents.get_mut(&path(file)).unwrap() {
        Document::Encounter(encounter) => encounter,
        _ => panic!("encounter"),
    }
}

fn call(action_id: &str) -> ActionCall {
    ActionCall {
        action_id: action_id.into(),
        args: BTreeMap::new(),
    }
}

fn page(page_id: u128, entry: Trigger, nodes: Vec<(u128, NodeBody)>) -> EventGraph {
    let nodes: Vec<Node> = nodes
        .into_iter()
        .map(|(node_id, body)| Node {
            id: id(node_id),
            body,
        })
        .collect();
    let start = nodes[0].id;
    EventGraph {
        id: id(page_id),
        slug: format!("p{page_id}"),
        name: "fixture.hero".into(),
        note: None,
        entry,
        start,
        nodes,
        edges: vec![],
        locals: vec![],
    }
}

fn add_pages(loaded: &mut LoadedCampaign, graphs: Vec<EventGraph>) {
    loaded.documents.insert(
        path("areas/start/triggers.json"),
        Document::Triggers(TriggersDocument {
            area: id(13),
            graphs,
            note: None,
        }),
    );
}

fn not_executed(diagnostics: Vec<Diagnostic>) -> Vec<Diagnostic> {
    diagnostics
        .into_iter()
        .filter(|d| d.code == DiagnosticCode::NotExecuted)
        .collect()
}

/// S5's second area and placement at `u(80)` and `u(81)`.
fn with_other_area(mut b: LoadedCampaign) -> LoadedCampaign {
    let mut other_area = area_mut(&mut b, "areas/start/area.json").clone();
    other_area.id = id(80);
    other_area.slug = "other".into();
    b.documents
        .insert(path("areas/other/area.json"), Document::Area(other_area));

    let mut placements = placements_mut(&mut b, "areas/start/placements.json").clone();
    placements.area = id(80);
    placements.placements.truncate(1);
    placements.placements[0].id = id(81);
    placements.placements[0].slug = "g2".into();
    placements.placements[0].prefab = id(17);
    b.documents.insert(
        path("areas/other/placements.json"),
        Document::Placements(placements),
    );
    b
}

/// S6's second entry-area encounter `u(90)`.
fn with_second_encounter(
    mut b: LoadedCampaign,
    engage: Option<Vec<crpg_data::EngageTriggerWire>>,
) -> LoadedCampaign {
    let mut second = encounter_mut(&mut b, "encounters/first-blood.json").clone();
    second.id = id(90);
    second.slug = "second".into();
    second.participants.truncate(1);
    second.participants[0].placement = id(15);
    second.engage = engage;
    b.documents
        .insert(path("encounters/second.json"), Document::Encounter(second));
    b
}

/// S1 (B-1).
#[test]
fn set_and_words_are_pinned() {
    assert_eq!(
        EXECUTABLE_SET,
        ExecutableSet {
            triggers: &["death", "quest_state_change"],
            nodes: &["action", "check", "wait"],
            actions: &[QUEST_SET],
            checks: &[QUEST_IS],
        }
    );
    for list in [
        EXECUTABLE_SET.triggers,
        EXECUTABLE_SET.nodes,
        EXECUTABLE_SET.actions,
        EXECUTABLE_SET.checks,
    ] {
        assert!(list.windows(2).all(|w| w[0] < w[1]), "{list:?}");
    }
    assert_eq!(
        EXECUTABLE_SET.actions,
        page_actions()
            .iter()
            .map(|s| s.action_id.as_str())
            .collect::<Vec<_>>()
    );
    assert_eq!(
        EXECUTABLE_SET.checks,
        page_checks()
            .iter()
            .map(|s| s.action_id.as_str())
            .collect::<Vec<_>>()
    );

    let trigger_words = [
        "area_enter",
        "area_exit",
        "interact",
        "dialogue_node",
        "quest_state_change",
        "timer",
        "combat_start",
        "combat_end",
        "death",
        "item_acquired",
        "custom",
    ];
    let triggers = [
        Trigger::AreaEnter,
        Trigger::AreaExit,
        Trigger::Interact,
        Trigger::DialogueNode,
        Trigger::QuestStateChange {
            quest: Some(id(1)),
            state: Some(id(2)),
        },
        Trigger::Timer { ticks: 1 },
        Trigger::CombatStart,
        Trigger::CombatEnd,
        Trigger::Death {
            subject: Some(Subject::Any),
        },
        Trigger::ItemAcquired,
        Trigger::Custom {
            id: "pkg.event".into(),
        },
    ];
    assert_eq!(triggers.len(), trigger_words.len());
    for (trigger, word) in triggers.iter().zip(trigger_words) {
        assert_eq!(trigger.kind_word(), word);
        let value = serde_json::to_value(trigger).unwrap();
        assert_eq!(value["kind"].as_str(), Some(word), "{word}");
    }

    let node_words = [
        "condition",
        "action",
        "branch",
        "sequence",
        "wait",
        "call_script",
        "call_graph",
        "check",
    ];
    let nodes = [
        NodeBody::Condition { expr: "x".into() },
        NodeBody::Action {
            call: call("quest.set"),
        },
        NodeBody::Branch {
            expr: "x".into(),
            cases: vec![],
        },
        NodeBody::Sequence { nodes: vec![] },
        NodeBody::Wait { ticks: 1 },
        NodeBody::CallScript {
            script_id: "s".into(),
            args: BTreeMap::new(),
        },
        NodeBody::CallGraph {
            graph_id: id(99),
            args: BTreeMap::new(),
        },
        NodeBody::Check {
            call: call("quest.is"),
        },
    ];
    assert_eq!(nodes.len(), node_words.len());
    for (body, word) in nodes.iter().zip(node_words) {
        assert_eq!(body.kind_word(), word);
        let value = serde_json::to_value(body).unwrap();
        assert_eq!(value["kind"].as_str(), Some(word), "{word}");
    }
}

/// S2 (B-2).
#[test]
fn namespaces_and_grammar() {
    assert_eq!(
        ENGINE_NAMESPACES,
        &[
            "area", "check", "combat", "create", "dialogue", "item", "level", "party", "quest",
            "rest", "var",
        ]
    );
    assert!(ENGINE_NAMESPACES.windows(2).all(|w| w[0] < w[1]));
    assert!(is_engine_namespace("quest"));
    assert!(!is_engine_namespace("Quest"));
    assert!(!is_engine_namespace("mygame"));

    let long_ok = format!("{}.{}", "a".repeat(31), "b".repeat(32));
    assert_eq!(long_ok.len(), 64);
    for ok in ["rest.take", "a.b", "a_1.b_2", &long_ok] {
        assert!(is_operation_id(ok), "{ok:?}");
    }
    let long_part = format!("{}.b", "a".repeat(33));
    let too_long = format!("{}.{}", "a".repeat(32), "b".repeat(32));
    assert_eq!(too_long.len(), 65);
    for bad in [
        "rest take",
        "rest",
        "Rest.take",
        "rest.Take",
        "rest.take.now",
        ".take",
        "rest.",
        "1rest.take",
        "rest.1take",
        &long_part,
        &too_long,
    ] {
        assert!(!is_operation_id(bad), "{bad:?}");
    }

    assert!(is_id_part("a"));
    assert!(is_id_part(&"a".repeat(32)));
    assert!(is_id_part("a_1"));
    for bad in ["", "A", "1a", "a-b", &"a".repeat(33)] {
        assert!(!is_id_part(bad), "{bad:?}");
    }

    assert_eq!(id_namespace("quest.set"), Some("quest"));
    assert_eq!(id_namespace("a.b.c"), Some("a"));
    assert_eq!(id_namespace("explode"), None);
}

/// S3 (B-3).
#[test]
fn page_errors_at_their_positions() {
    let mut b = fixture_b();
    let pages = vec![
        page(
            60,
            Trigger::AreaEnter,
            vec![(61, NodeBody::Wait { ticks: 1 })],
        ),
        page(
            62,
            Trigger::Death {
                subject: Some(Subject::Placement { target: id(15) }),
            },
            vec![(63, NodeBody::Condition { expr: "x".into() })],
        ),
        page(
            64,
            Trigger::Death {
                subject: Some(Subject::Any),
            },
            vec![(
                65,
                NodeBody::Action {
                    call: call("explode"),
                },
            )],
        ),
        page(
            66,
            Trigger::Death { subject: None },
            vec![(67, NodeBody::Wait { ticks: 1 })],
        ),
        page(
            68,
            Trigger::Death {
                subject: Some(Subject::Any),
            },
            vec![
                (
                    69,
                    NodeBody::Action {
                        call: call("combat.anything"),
                    },
                ),
                (
                    70,
                    NodeBody::Check {
                        call: call("mygame.is_open"),
                    },
                ),
            ],
        ),
        page(
            71,
            Trigger::QuestStateChange {
                quest: None,
                state: None,
            },
            vec![(72, NodeBody::Wait { ticks: 1 })],
        ),
        page(
            73,
            Trigger::Death {
                subject: Some(Subject::Any),
            },
            vec![
                (
                    74,
                    NodeBody::Action {
                        call: call("quest.set"),
                    },
                ),
                (
                    75,
                    NodeBody::Check {
                        call: call("quest.set"),
                    },
                ),
            ],
        ),
        page(
            76,
            Trigger::QuestStateChange {
                quest: Some(id(1)),
                state: None,
            },
            vec![(77, NodeBody::Wait { ticks: 1 })],
        ),
        page(
            78,
            Trigger::QuestStateChange {
                quest: None,
                state: Some(id(2)),
            },
            vec![(79, NodeBody::Wait { ticks: 1 })],
        ),
    ];
    add_pages(&mut b, pages);
    let findings: Vec<Diagnostic> = validate_runnable(&b)
        .into_iter()
        .filter(|d| d.file == Some(path("areas/start/triggers.json")))
        .collect();
    let expected = [
        (
            DiagnosticCode::UnsupportedTrigger,
            "/graphs/0/entry/kind",
            format!(
                "page {} has a area_enter trigger; this engine runs only death and quest_state_change pages",
                id(60)
            ),
            "set the trigger to death or quest_state_change, or remove the page",
        ),
        (
            DiagnosticCode::UnsupportedNode,
            "/graphs/1/nodes/0/body/kind",
            format!(
                "page {} node {} is a condition step; this engine runs only action, check and wait steps",
                id(62),
                id(63)
            ),
            "remove the step, or replace it with an action, check or wait",
        ),
        (
            DiagnosticCode::UnknownAction,
            "/graphs/2/nodes/0/body/call/action_id",
            format!(
                "page {} node {} calls \"explode\", which no engine namespace or declared package provides",
                id(64),
                id(65)
            ),
            "call an engine action such as quest.set, or a declared package's",
        ),
        (
            DiagnosticCode::MissingSubject,
            "/graphs/3/entry/subject",
            format!("page {} has a death trigger with no subject", id(66)),
            "set what the page is about",
        ),
        (
            DiagnosticCode::UnknownAction,
            "/graphs/4/nodes/1/body/call/action_id",
            format!(
                "page {} node {} calls \"mygame.is_open\", which no engine namespace or declared package provides",
                id(68),
                id(70)
            ),
            "call an engine action such as quest.set, or a declared package's",
        ),
        (
            DiagnosticCode::MissingSubject,
            "/graphs/5/entry/quest",
            format!(
                "page {} has a quest_state_change trigger with no quest",
                id(71)
            ),
            "set what the page is about",
        ),
        (
            DiagnosticCode::MissingSubject,
            "/graphs/5/entry/state",
            format!(
                "page {} has a quest_state_change trigger with no state",
                id(71)
            ),
            "set what the page is about",
        ),
        (
            DiagnosticCode::MissingSubject,
            "/graphs/7/entry/state",
            format!(
                "page {} has a quest_state_change trigger with no state",
                id(76)
            ),
            "set what the page is about",
        ),
        (
            DiagnosticCode::MissingSubject,
            "/graphs/8/entry/quest",
            format!(
                "page {} has a quest_state_change trigger with no quest",
                id(78)
            ),
            "set what the page is about",
        ),
    ];
    assert_eq!(findings.len(), expected.len(), "{findings:?}");
    for (found, (code, pointer, message, fix)) in findings.iter().zip(expected) {
        assert_eq!(found.code, code);
        assert_eq!(found.severity, Severity::Error);
        assert_eq!(found.pointer, pointer);
        assert_eq!(found.message, message);
        assert_eq!(found.suggested_fix.as_deref(), Some(fix));
    }
}

/// S4 (Reading 3, B-6).
#[test]
fn standalone_graphs_get_no_page_errors() {
    let mut b = fixture_b();
    let graph = page(
        60,
        Trigger::AreaEnter,
        vec![(61, NodeBody::Wait { ticks: 1 })],
    );
    b.documents
        .insert(path("scripts/graphs/p60.json"), Document::Graph(graph));
    let findings = validate_runnable(&b);
    assert!(findings
        .iter()
        .all(|d| d.code != DiagnosticCode::UnsupportedTrigger));
    let warns = not_executed(findings);
    assert_eq!(warns.len(), 1, "{warns:?}");
    assert_eq!(warns[0].file, Some(path("scripts/graphs/p60.json")));
    assert_eq!(warns[0].pointer, "");
    assert_eq!(warns[0].severity, Severity::Warning);
    assert_eq!(
        warns[0].message,
        "a standalone graph never runs; pages run only from an area's triggers; owner: F15"
    );
    assert_eq!(
        warns[0].suggested_fix.as_deref(),
        Some("keep it for a later engine version, or remove it")
    );
}

/// S5 (B-4).
#[test]
fn mixed_area_encounter() {
    let mut b = with_other_area(fixture_b());
    {
        let encounter = encounter_mut(&mut b, "encounters/first-blood.json");
        encounter.participants = [(14u128, 10), (81, 9), (15, 8)]
            .into_iter()
            .map(|(placement, initiative)| EncounterParticipant {
                placement: id(placement),
                initiative,
            })
            .collect();
    }
    let found: Vec<Diagnostic> = validate_runnable(&b)
        .into_iter()
        .filter(|d| d.code == DiagnosticCode::MixedAreaEncounter)
        .collect();
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].file, Some(path("encounters/first-blood.json")));
    assert_eq!(found[0].pointer, "/participants/1/placement");
    assert_eq!(found[0].severity, Severity::Error);
    assert_eq!(
        found[0].message,
        format!(
            "encounter {} participant {} is in area {}, but its first participant is in area {}",
            id(21),
            id(81),
            id(80),
            id(13)
        )
    );
    assert_eq!(
        found[0].suggested_fix.as_deref(),
        Some("move the participants into one area, or split the encounter")
    );

    let mut dangling = b;
    encounter_mut(&mut dangling, "encounters/first-blood.json").participants[1].placement = id(999);
    let none: Vec<Diagnostic> = validate_runnable(&dangling)
        .into_iter()
        .filter(|d| d.code == DiagnosticCode::MixedAreaEncounter)
        .collect();
    assert!(none.is_empty(), "{none:?}");
}

/// S6 (B-5).
#[test]
fn several_start_encounters() {
    let starts = |loaded: &LoadedCampaign| -> Vec<Diagnostic> {
        validate_runnable(loaded)
            .into_iter()
            .filter(|d| d.code == DiagnosticCode::SeveralStartEncounters)
            .collect()
    };
    let b = with_second_encounter(fixture_b(), None);
    let found = starts(&b);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].file, Some(path("encounters/second.json")));
    assert_eq!(found[0].pointer, "/engage");
    assert_eq!(found[0].severity, Severity::Warning);
    assert_eq!(
        found[0].message,
        format!(
            "encounter {} would also start at the campaign start; only {} starts",
            id(90),
            id(21)
        )
    );
    assert_eq!(
        found[0].suggested_fix.as_deref(),
        Some("set engage on this encounter, or move it out of the entry area")
    );

    let b = with_second_encounter(fixture_b(), Some(vec![]));
    assert!(starts(&b).is_empty());

    // Three start encounters: the second and third warn, the first does not.
    let mut b = with_second_encounter(fixture_b(), None);
    let mut third = encounter_mut(&mut b, "encounters/first-blood.json").clone();
    third.id = id(91);
    third.slug = "third".into();
    third.participants.truncate(1);
    third.participants[0].placement = id(15);
    third.engage = None;
    b.documents
        .insert(path("encounters/third.json"), Document::Encounter(third));
    let found = starts(&b);
    assert_eq!(found.len(), 2, "{found:?}");
    for (finding, (encounter, file)) in found.iter().zip([
        (90u128, "encounters/second.json"),
        (91u128, "encounters/third.json"),
    ]) {
        assert_eq!(finding.file, Some(path(file)));
        assert_eq!(finding.pointer, "/engage");
        assert_eq!(finding.severity, Severity::Warning);
        assert_eq!(finding.code, DiagnosticCode::SeveralStartEncounters);
        assert_eq!(
            finding.message,
            format!(
                "encounter {} would also start at the campaign start; only {} starts",
                id(encounter),
                id(21)
            )
        );
        assert_eq!(
            finding.suggested_fix.as_deref(),
            Some("set engage on this encounter, or move it out of the entry area")
        );
    }
    assert!(found
        .iter()
        .all(|d| d.file != Some(path("encounters/first-blood.json"))));

    let mut b = with_other_area(fixture_b());
    let mut second = encounter_mut(&mut b, "encounters/first-blood.json").clone();
    second.id = id(90);
    second.slug = "second".into();
    second.participants.truncate(1);
    second.participants[0].placement = id(81);
    second.engage = None;
    b.documents
        .insert(path("encounters/second.json"), Document::Encounter(second));
    assert!(starts(&b).is_empty());
}

fn assert_single_warning(
    loaded: &LoadedCampaign,
    expected_file: &str,
    expected_pointer: &str,
    expected_message: &str,
) {
    let found = not_executed(validate_runnable(loaded));
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].file, Some(path(expected_file)));
    assert_eq!(found[0].pointer, expected_pointer);
    assert_eq!(found[0].severity, Severity::Warning);
    assert_eq!(found[0].message, expected_message);
    assert_eq!(
        found[0].suggested_fix.as_deref(),
        Some("keep it for a later engine version, or remove it")
    );
}

fn fixture_with_item_placement() -> LoadedCampaign {
    let mut b = fixture_b();
    b.documents.insert(
        path("items/potion.json"),
        Document::Item(Item {
            id: id(50),
            slug: "potion".into(),
            name: "fixture.hero".into(),
            note: None,
            stats: BTreeMap::new(),
            tags: vec![],
            model: None,
            equip: None,
        }),
    );
    let mut placement = placements_mut(&mut b, "areas/start/placements.json").placements[0].clone();
    placement.id = id(51);
    placement.slug = "item-spawn".into();
    placement.name = "fixture.hero-spawn".into();
    placement.prefab = id(50);
    placements_mut(&mut b, "areas/start/placements.json")
        .placements
        .push(placement);
    b
}

/// R1 (B-5).
#[test]
fn placement_faction_override_no_longer_warns() {
    let mut b = fixture_b();
    placements_mut(&mut b, "areas/start/placements.json").placements[0]
        .overrides
        .insert("/faction".into(), OverrideValue::Null);
    assert!(not_executed(validate_runnable(&b)).is_empty());
}

/// R2 (B-7).
#[test]
fn stats_row_matches_item_placements_only() {
    // (a) Creature placement: no warning.
    let mut b = fixture_b();
    placements_mut(&mut b, "areas/start/placements.json").placements[0]
        .overrides
        .insert("/stats/health".into(), OverrideValue::Integer(655360));
    let found = not_executed(validate_runnable(&b));
    assert!(found.is_empty(), "{found:?}");
    assert!(found.iter().all(|d| !d.message.contains("stat override")));

    // (b) Item placement: exactly the stat and prefab warnings, in pointer order.
    let mut b = fixture_with_item_placement();
    placements_mut(&mut b, "areas/start/placements.json").placements[2]
        .overrides
        .insert("/stats/health".into(), OverrideValue::Integer(655360));
    assert_eq!(
        not_executed(validate_runnable(&b)),
        vec![
            Diagnostic {
                file: Some(path("areas/start/placements.json")),
                pointer: "/placements/2/overrides/~1stats~1health".into(),
                severity: Severity::Warning,
                code: DiagnosticCode::NotExecuted,
                message: "no run time applies a placement's stat override; owner: F0j-1".into(),
                suggested_fix: Some("keep it for a later engine version, or remove it".into()),
            },
            Diagnostic {
                file: Some(path("areas/start/placements.json")),
                pointer: "/placements/2/prefab".into(),
                severity: Severity::Warning,
                code: DiagnosticCode::NotExecuted,
                message: "a placed item creates no entity; owner: F3".into(),
                suggested_fix: Some("keep it for a later engine version, or remove it".into()),
            },
        ]
    );

    // (c) The creature override adds nothing to the item fixture's two findings.
    placements_mut(&mut b, "areas/start/placements.json").placements[0]
        .overrides
        .insert("/stats/health".into(), OverrideValue::Integer(655360));
    let found = not_executed(validate_runnable(&b));
    assert_eq!(found.len(), 2, "{found:?}");
    assert_eq!(
        found.iter().map(|d| d.pointer.as_str()).collect::<Vec<_>>(),
        vec![
            "/placements/2/overrides/~1stats~1health",
            "/placements/2/prefab",
        ]
    );
}

/// R3 (B-6).
#[test]
fn placement_prefab_in_condition() {
    let rows = |pattern: &'static str, condition: Condition| {
        [NotExecutedRow {
            family: "crpg.placements",
            pattern,
            condition,
            status: "s",
            owner: "T",
        }]
    };
    let pointers =
        |found: Vec<Diagnostic>| -> Vec<String> { found.into_iter().map(|d| d.pointer).collect() };

    const CREATURE_KINDS: &[ObjectKind] = &[ObjectKind::Creature];
    const ITEM_KINDS: &[ObjectKind] = &[ObjectKind::Item];
    const PROP_KINDS: &[ObjectKind] = &[ObjectKind::Prop];
    const ITEM_AND_CREATURE_KINDS: &[ObjectKind] = &[ObjectKind::Item, ObjectKind::Creature];

    let mut b = fixture_with_item_placement();
    for index in [0, 2] {
        placements_mut(&mut b, "areas/start/placements.json").placements[index]
            .overrides
            .insert("/stats/health".into(), OverrideValue::Integer(655360));
    }
    let pattern = "/placements/*/overrides/~1stats~1*";
    let item_row = rows(pattern, Condition::PlacementPrefabIn(ITEM_KINDS));
    assert_eq!(
        pointers(not_executed_findings(&b, &item_row)),
        vec!["/placements/2/overrides/~1stats~1health"]
    );
    let creature_row = rows(pattern, Condition::PlacementPrefabIn(CREATURE_KINDS));
    assert_eq!(
        pointers(not_executed_findings(&b, &creature_row)),
        vec!["/placements/0/overrides/~1stats~1health"]
    );
    let both_row = rows(
        pattern,
        Condition::PlacementPrefabIn(ITEM_AND_CREATURE_KINDS),
    );
    assert_eq!(
        pointers(not_executed_findings(&b, &both_row)),
        vec![
            "/placements/0/overrides/~1stats~1health",
            "/placements/2/overrides/~1stats~1health",
        ]
    );
    let prop_row = rows(pattern, Condition::PlacementPrefabIn(PROP_KINDS));
    assert!(not_executed_findings(&b, &prop_row).is_empty());

    // Dangling prefab never matches any kind.
    let mut dangling = fixture_with_item_placement();
    let placements = placements_mut(&mut dangling, "areas/start/placements.json");
    placements.placements[2].prefab = id(999);
    placements.placements[2]
        .overrides
        .insert("/stats/x".into(), OverrideValue::Integer(0));
    for kinds in [CREATURE_KINDS, ITEM_KINDS, PROP_KINDS] {
        let row = rows(
            "/placements/2/overrides/~1stats~1*",
            Condition::PlacementPrefabIn(kinds),
        );
        assert!(not_executed_findings(&dangling, &row).is_empty());
    }

    // A duplicated id resolves by first occurrence: creature first, prop later.
    let mut b = fixture_b();
    let mut duplicate = match b.documents.get(&path("creatures/hero.json")).unwrap() {
        Document::Creature(creature) => creature.clone(),
        _ => panic!("creature"),
    };
    duplicate.id = id(46);
    b.documents
        .insert(path("creatures/zz-dup.json"), Document::Creature(duplicate));
    b.documents.insert(
        path("props/dup.json"),
        Document::Prop(Prop {
            id: id(46),
            slug: "dup".into(),
            name: "fixture.hero".into(),
            note: None,
            tags: vec![],
            model: None,
        }),
    );
    {
        let placements = placements_mut(&mut b, "areas/start/placements.json");
        placements.placements[0].prefab = id(46);
        placements.placements[0]
            .overrides
            .insert("/stats/x".into(), OverrideValue::Integer(0));
    }
    let dup_pattern = "/placements/0/overrides/~1stats~1*";
    let creature_only = rows(dup_pattern, Condition::PlacementPrefabIn(CREATURE_KINDS));
    assert_eq!(
        pointers(not_executed_findings(&b, &creature_only)),
        vec!["/placements/0/overrides/~1stats~1x"]
    );
    for kinds in [ITEM_KINDS, PROP_KINDS] {
        let row = rows(dup_pattern, Condition::PlacementPrefabIn(kinds));
        assert!(not_executed_findings(&b, &row).is_empty());
    }

    // Outside `/placements/<i>`: placements `/area` and area `/neighbours`.
    let all_kinds =
        Condition::PlacementPrefabIn(&[ObjectKind::Creature, ObjectKind::Item, ObjectKind::Prop]);
    let area_row = rows("/area", all_kinds);
    assert!(not_executed_findings(&fixture_b(), &area_row).is_empty());
    let mut b = fixture_b();
    area_mut(&mut b, "areas/start/area.json")
        .neighbours
        .push(id(13));
    let neighbours_row = [NotExecutedRow {
        family: "crpg.area",
        pattern: "/neighbours",
        condition: all_kinds,
        status: "s",
        owner: "T",
    }];
    assert!(not_executed_findings(&b, &neighbours_row).is_empty());
}

/// R6 (B-4).
#[test]
fn faction_relations_row_owner() {
    let mut b = fixture_b();
    b.documents.insert(
        path("factions/red.json"),
        Document::Faction(Faction {
            id: id(60),
            slug: "red".into(),
            name: "fixture.hero".into(),
            note: None,
            relations: vec![FactionRelation {
                faction: id(60),
                disposition: 0,
            }],
        }),
    );
    assert_single_warning(
        &b,
        "factions/red.json",
        "/relations",
        "no run time reads faction relations yet; owner: F0l",
    );

    let mut b = fixture_b();
    b.documents.insert(
        path("factions/red.json"),
        Document::Faction(Faction {
            id: id(60),
            slug: "red".into(),
            name: "fixture.hero".into(),
            note: None,
            relations: Vec::new(),
        }),
    );
    assert!(not_executed(validate_runnable(&b)).is_empty());
}

/// S7 (B-6).
#[test]
fn not_executed_conditions() {
    // Row 4: placement model override (Present).
    let mut b = fixture_b();
    placements_mut(&mut b, "areas/start/placements.json").placements[0]
        .overrides
        .insert("/model".into(), OverrideValue::Text("hero.glb".into()));
    assert_single_warning(
        &b,
        "areas/start/placements.json",
        "/placements/0/overrides/~1model",
        "no client loads a placement's model override; owner: none",
    );

    // Row 10: world/graph variable scope (In).
    let mut b = fixture_b();
    world_mut(&mut b).variables.push(VarDecl {
        name: "g".into(),
        value_type: ValueType::Bool,
        default: DataValue::Bool(true),
        scope: VariableScope::Graph,
        replicated: None,
    });
    assert_single_warning(
        &b,
        "worlds/world.json",
        "/variables/0/scope",
        "world and graph variables have no store; owner: none",
    );

    // Row 19: non-int ruleset stat (NotIn).
    let mut b = fixture_b();
    match b
        .documents
        .get_mut(&path("rulesets/minimal-d6.json"))
        .unwrap()
    {
        Document::Ruleset(ruleset) => ruleset.stats[0].kind = StatKindWire::Fixed,
        _ => panic!("ruleset"),
    }
    assert_single_warning(
        &b,
        "rulesets/minimal-d6.json",
        "/stats/0/kind",
        "no rule reads a stat that is not int; owner: F3",
    );

    // Row 6: placement prefab is a prop (RefersTo).
    let mut b = fixture_b();
    b.documents.insert(
        path("props/crate.json"),
        Document::Prop(Prop {
            id: id(40),
            slug: "crate".into(),
            name: "fixture.hero".into(),
            note: None,
            tags: vec![],
            model: None,
        }),
    );
    let placements = placements_mut(&mut b, "areas/start/placements.json");
    let mut placement = placements.placements[0].clone();
    placement.id = id(41);
    placement.slug = "prop-spawn".into();
    placement.name = "fixture.hero-spawn".into();
    placement.prefab = id(40);
    placements.placements.push(placement);
    assert_single_warning(
        &b,
        "areas/start/placements.json",
        "/placements/2/prefab",
        "a placed prop creates no entity; owner: none",
    );

    // Row 33: the second locale (AfterFirst).
    let mut b = fixture_b();
    let mut fr = match b.documents.get(&path("locale/en.json")).unwrap() {
        Document::Locale(locale) => locale.clone(),
        _ => panic!("locale"),
    };
    fr.locale = "fr".into();
    b.documents
        .insert(path("locale/fr.json"), Document::Locale(fr));
    assert_single_warning(
        &b,
        "locale/fr.json",
        "",
        "only one locale is read; owner: none",
    );
    assert!(not_executed(validate_runnable(&b))
        .iter()
        .all(|d| d.file != Some(path("locale/en.json"))));

    // Row 7: nonzero placement rotation (NotIn).
    let mut b = fixture_b();
    placements_mut(&mut b, "areas/start/placements.json").placements[0]
        .transform
        .rotation = [
        Fx16_16::from_raw(0),
        Fx16_16::from_raw(65536),
        Fx16_16::from_raw(0),
    ];
    assert_single_warning(
        &b,
        "areas/start/placements.json",
        "/placements/0/transform/rotation",
        "no run time reads a placement's rotation; owner: none",
    );

    // Row 29: area neighbours (NonEmpty).
    let mut b = fixture_b();
    area_mut(&mut b, "areas/start/area.json")
        .neighbours
        .push(id(13));
    assert_single_warning(
        &b,
        "areas/start/area.json",
        "/neighbours",
        "no run time travels to a neighbour; owner: F11",
    );
}

/// B-6 matcher edge cases the contract's named cases leave open.
#[test]
fn matcher_edge_cases() {
    // Two rows matching one pointer give two findings, sorted by message.
    let mut b = fixture_b();
    placements_mut(&mut b, "areas/start/placements.json").placements[0]
        .overrides
        .insert("/model".into(), OverrideValue::Text("hero.glb".into()));
    let two_rows = [
        NotExecutedRow {
            family: "crpg.placements",
            pattern: "/placements/0/overrides/~1model",
            condition: Condition::Present,
            status: "first reason",
            owner: "T1",
        },
        NotExecutedRow {
            family: "crpg.placements",
            pattern: "/placements/0/overrides/~1model",
            condition: Condition::Present,
            status: "second reason",
            owner: "T2",
        },
    ];
    let found = not_executed_findings(&b, &two_rows);
    assert_eq!(found.len(), 2, "{found:?}");
    let messages: Vec<&str> = found.iter().map(|d| d.message.as_str()).collect();
    assert_eq!(
        messages,
        ["first reason; owner: T1", "second reason; owner: T2"]
    );
    assert!(found.iter().all(|d| {
        d.file == Some(path("areas/start/placements.json"))
            && d.pointer == "/placements/0/overrides/~1model"
            && d.code == DiagnosticCode::NotExecuted
            && d.severity == Severity::Warning
    }));

    // A scalar stops the walk.
    let scalar_rows = [NotExecutedRow {
        family: "crpg.area",
        pattern: "/neighbours/*/x",
        condition: Condition::Present,
        status: "past a scalar",
        owner: "T",
    }];
    let mut b = fixture_b();
    area_mut(&mut b, "areas/start/area.json")
        .neighbours
        .push(id(13));
    assert!(not_executed_findings(&b, &scalar_rows).is_empty());

    // RefersTo resolves through the first occurrence when an id is duplicated.
    const CREATURE: Condition = Condition::RefersTo(&[ObjectKind::Creature]);
    const PROP_ONLY: Condition = Condition::RefersTo(&[ObjectKind::Prop]);
    let mut b = fixture_b();
    let mut duplicate = match b.documents.get(&path("creatures/hero.json")).unwrap() {
        Document::Creature(creature) => creature.clone(),
        _ => panic!("creature"),
    };
    duplicate.id = id(46);
    b.documents
        .insert(path("creatures/zz-dup.json"), Document::Creature(duplicate));
    b.documents.insert(
        path("props/dup.json"),
        Document::Prop(Prop {
            id: id(46),
            slug: "dup".into(),
            name: "fixture.hero".into(),
            note: None,
            tags: vec![],
            model: None,
        }),
    );
    placements_mut(&mut b, "areas/start/placements.json").placements[0].prefab = id(46);
    let creature_row = [NotExecutedRow {
        family: "crpg.placements",
        pattern: "/placements/0/prefab",
        condition: CREATURE,
        status: "first occurrence is a creature",
        owner: "T",
    }];
    let prop_row = [NotExecutedRow {
        family: "crpg.placements",
        pattern: "/placements/0/prefab",
        condition: PROP_ONLY,
        status: "first occurrence is a prop",
        owner: "T",
    }];
    let creature_found = not_executed_findings(&b, &creature_row);
    assert_eq!(creature_found.len(), 1, "{creature_found:?}");
    assert_eq!(creature_found[0].pointer, "/placements/0/prefab");
    assert_eq!(
        creature_found[0].message,
        "first occurrence is a creature; owner: T"
    );
    assert!(not_executed_findings(&b, &prop_row).is_empty());

    // NonEmpty fires on a non-empty string and a non-empty object.
    let non_empty_rows = [
        NotExecutedRow {
            family: "crpg.area",
            pattern: "/ambience",
            condition: Condition::NonEmpty,
            status: "nonempty string",
            owner: "T",
        },
        NotExecutedRow {
            family: "crpg.area",
            pattern: "/bounds",
            condition: Condition::NonEmpty,
            status: "nonempty object",
            owner: "T",
        },
    ];
    let mut b = fixture_b();
    area_mut(&mut b, "areas/start/area.json").ambience = Some("wind.ogg".into());
    let found = not_executed_findings(&b, &non_empty_rows);
    assert_eq!(found.len(), 2, "{found:?}");
    assert_eq!(found[0].file, Some(path("areas/start/area.json")));
    assert_eq!(found[0].pointer, "/ambience");
    assert_eq!(found[0].message, "nonempty string; owner: T");
    assert_eq!(found[1].file, Some(path("areas/start/area.json")));
    assert_eq!(found[1].pointer, "/bounds");
    assert_eq!(found[1].message, "nonempty object; owner: T");

    // In compares compact JSON for non-string values: quest `terminal` true.
    let mut b = fixture_b();
    b.documents.insert(
        path("quests/q.json"),
        Document::Quest(Quest {
            id: id(70),
            slug: "q".into(),
            name: "fixture.hero".into(),
            note: None,
            entry: id(71),
            states: vec![
                QuestState {
                    id: id(71),
                    name: "fixture.hero".into(),
                    terminal: true,
                    on_enter: vec![],
                    transitions: vec![],
                },
                QuestState {
                    id: id(72),
                    name: "fixture.hero".into(),
                    terminal: false,
                    on_enter: vec![],
                    transitions: vec![],
                },
            ],
        }),
    );
    let warns = not_executed(validate_runnable(&b));
    assert_eq!(warns.len(), 1, "{warns:?}");
    assert_eq!(warns[0].file, Some(path("quests/q.json")));
    assert_eq!(warns[0].pointer, "/states/0/terminal");
    assert_eq!(
        warns[0].message,
        "no run time reads terminal; only validation does; owner: T057"
    );
}

const P: Condition = Condition::Present;
const NE: Condition = Condition::NonEmpty;
const WG: Condition = Condition::In(&["\"world\"", "\"graph\""]);
const CAMP: Condition = Condition::In(&["\"campaign\""]);
const AREA_SCOPE: Condition = Condition::In(&["\"area\""]);
const ITEM: Condition = Condition::RefersTo(&[crpg_data::ObjectKind::Item]);
const PROP: Condition = Condition::RefersTo(&[crpg_data::ObjectKind::Prop]);
const ITEM_PREFAB: Condition = Condition::PlacementPrefabIn(&[crpg_data::ObjectKind::Item]);

#[rustfmt::skip]
const EXPECTED_NOT_EXECUTED: [NotExecutedRow; 51] = [
    NotExecutedRow { family: "crpg.placements", pattern: "/placements/*/overrides/~1stats~1*", condition: ITEM_PREFAB, status: "no run time applies a placement's stat override", owner: "F0j-1" },
    NotExecutedRow { family: "crpg.placements", pattern: "/placements/*/overrides/~1inventory", condition: P, status: "no run time reads a placement's inventory override", owner: "F3" },
    NotExecutedRow { family: "crpg.placements", pattern: "/placements/*/overrides/~1model", condition: P, status: "no client loads a placement's model override", owner: "none" },
    NotExecutedRow { family: "crpg.placements", pattern: "/placements/*/prefab", condition: ITEM, status: "a placed item creates no entity", owner: "F3" },
    NotExecutedRow { family: "crpg.placements", pattern: "/placements/*/prefab", condition: PROP, status: "a placed prop creates no entity", owner: "none" },
    NotExecutedRow { family: "crpg.placements", pattern: "/placements/*/transform/rotation", condition: Condition::NotIn(&["[0,0,0]"]), status: "no run time reads a placement's rotation", owner: "none" },
    NotExecutedRow { family: "crpg.placements", pattern: "/placements/*/transform/scale", condition: Condition::NotIn(&["[65536,65536,65536]"]), status: "no run time reads a placement's scale", owner: "none" },
    NotExecutedRow { family: "crpg.dialogue", pattern: "", condition: P, status: "no engine plays dialogue", owner: "F8" },
    NotExecutedRow { family: "crpg.world", pattern: "/variables/*/scope", condition: WG, status: "world and graph variables have no store", owner: "none" },
    NotExecutedRow { family: "crpg.variables", pattern: "/variables/*/scope", condition: WG, status: "world and graph variables have no store", owner: "none" },
    NotExecutedRow { family: "crpg.triggers", pattern: "/graphs/*/locals/*/scope", condition: WG, status: "world and graph variables have no store", owner: "none" },
    NotExecutedRow { family: "crpg.world", pattern: "/variables/*/scope", condition: CAMP, status: "campaign variables are not read or written until var.set", owner: "F4" },
    NotExecutedRow { family: "crpg.variables", pattern: "/variables/*/scope", condition: CAMP, status: "campaign variables are not read or written until var.set", owner: "F4" },
    NotExecutedRow { family: "crpg.triggers", pattern: "/graphs/*/locals/*/scope", condition: CAMP, status: "campaign variables are not read or written until var.set", owner: "F4" },
    NotExecutedRow { family: "crpg.world", pattern: "/variables/*/scope", condition: AREA_SCOPE, status: "area variables have no store yet", owner: "F4" },
    NotExecutedRow { family: "crpg.variables", pattern: "/variables/*/scope", condition: AREA_SCOPE, status: "area variables have no store yet", owner: "F4" },
    NotExecutedRow { family: "crpg.triggers", pattern: "/graphs/*/locals/*/scope", condition: AREA_SCOPE, status: "area variables have no store yet", owner: "F4" },
    NotExecutedRow { family: "crpg.ruleset", pattern: "/stats/*/kind", condition: Condition::NotIn(&["\"int\""]), status: "no rule reads a stat that is not int", owner: "F3" },
    NotExecutedRow { family: "crpg.ruleset", pattern: "/pools/*/refresh/type", condition: Condition::In(&["\"on_rest\""]), status: "no rest refreshes this pool yet", owner: "F0i" },
    NotExecutedRow { family: "crpg.ruleset", pattern: "/preview", condition: P, status: "no host answers an odds preview yet", owner: "F0h" },
    NotExecutedRow { family: "crpg.effect", pattern: "/grants", condition: P, status: "no rule reads the tags an effect grants", owner: "F3" },
    NotExecutedRow { family: "crpg.creature", pattern: "/inventory", condition: NE, status: "no run time reads a creature's inventory", owner: "F3" },
    NotExecutedRow { family: "crpg.item", pattern: "/stats", condition: NE, status: "no run time reads an item's stats", owner: "F3" },
    NotExecutedRow { family: "crpg.creature", pattern: "/model", condition: P, status: "no client loads this model", owner: "none" },
    NotExecutedRow { family: "crpg.item", pattern: "/model", condition: P, status: "no client loads this model", owner: "none" },
    NotExecutedRow { family: "crpg.prop", pattern: "/model", condition: P, status: "no client loads this model", owner: "none" },
    NotExecutedRow { family: "crpg.area", pattern: "/ambience", condition: Condition::NotIn(&["null"]), status: "no client plays ambience", owner: "none" },
    NotExecutedRow { family: "crpg.area", pattern: "/neighbours", condition: NE, status: "no run time travels to a neighbour", owner: "F11" },
    NotExecutedRow { family: "crpg.graph", pattern: "", condition: P, status: "a standalone graph never runs; pages run only from an area's triggers", owner: "F15" },
    NotExecutedRow { family: "crpg.quest", pattern: "/states/*/on_enter", condition: NE, status: "no run time runs a quest state's on_enter calls", owner: "F8" },
    NotExecutedRow { family: "crpg.quest", pattern: "/states/*/terminal", condition: Condition::In(&["true"]), status: "no run time reads terminal; only validation does", owner: "T057" },
    NotExecutedRow { family: "crpg.locale", pattern: "", condition: Condition::AfterFirst, status: "only one locale is read", owner: "none" },
    NotExecutedRow { family: "crpg.faction", pattern: "/relations", condition: NE, status: "no run time reads faction relations yet", owner: "F0l" },
    NotExecutedRow { family: "crpg.ui", pattern: "", condition: P, status: "no client draws the ruleset UI document yet", owner: "F9" },
    NotExecutedRow { family: "crpg.effect", pattern: "/lifetime", condition: P, status: "no run time applies a permanent, while-equipped or until-rest lifetime", owner: "F3" },
    NotExecutedRow { family: "crpg.effect", pattern: "/modifiers/*/condition", condition: P, status: "no rule reads a modifier's condition", owner: "F3" },
    NotExecutedRow { family: "crpg.item", pattern: "/equip", condition: P, status: "no run time equips an item", owner: "F3" },
    NotExecutedRow { family: "crpg.creature", pattern: "/equipped", condition: P, status: "no run time equips a creature's starting items", owner: "F3" },
    NotExecutedRow { family: "crpg.placements", pattern: "/placements/*/overrides/~1equipped", condition: P, status: "no run time reads a placement's equipped override", owner: "F3" },
    NotExecutedRow { family: "crpg.ruleset", pattern: "/slots", condition: P, status: "no run time uses equipment slots", owner: "F3" },
    NotExecutedRow { family: "crpg.ruleset", pattern: "/item_totals", condition: P, status: "no run time sums item stats into a stat", owner: "F3" },
    NotExecutedRow { family: "crpg.ability", pattern: "/item_costs", condition: P, status: "no run time pays an ability's item cost", owner: "F3" },
    NotExecutedRow { family: "crpg.ruleset", pattern: "/rests", condition: P, status: "no run time reads a declared rest kind", owner: "F3" },
    NotExecutedRow { family: "crpg.ruleset", pattern: "/options", condition: P, status: "no run time applies a ruleset option's grants", owner: "F3" },
    NotExecutedRow { family: "crpg.ruleset", pattern: "/choices", condition: P, status: "no run time asks a ruleset choice", owner: "F3" },
    NotExecutedRow { family: "crpg.ruleset", pattern: "/progressions", condition: P, status: "no run time advances a progression", owner: "F3" },
    NotExecutedRow { family: "crpg.ruleset", pattern: "/creation", condition: P, status: "no run time runs character creation", owner: "F3" },
    NotExecutedRow { family: "crpg.ability", pattern: "/target_bonus_stats", condition: P, status: "no rule adds a target's stat to a roll", owner: "F3" },
    NotExecutedRow { family: "crpg.ruleset", pattern: "/damage_routes", condition: P, status: "no run time routes damage through a declared route", owner: "F3" },
    NotExecutedRow { family: "crpg.ability", pattern: "/damage/*/route", condition: P, status: "no run time reads a damage entry's route", owner: "F3" },
    NotExecutedRow { family: "crpg.ability", pattern: "/reaction", condition: P, status: "no run time offers or takes a reaction", owner: "F3" },
];

/// S8 (B-8).
#[test]
fn table_is_the_contract() {
    assert_eq!(NOT_EXECUTED.len(), 51);
    assert_eq!(NOT_EXECUTED, EXPECTED_NOT_EXECUTED.as_slice());
}
/// S9 (Reading 9).
#[test]
fn deleting_a_row_removes_only_its_warning() {
    let mut b = fixture_b();
    placements_mut(&mut b, "areas/start/placements.json").placements[0]
        .overrides
        .insert("/model".into(), OverrideValue::Text("hero.glb".into()));
    // A second unrelated warning makes "only its warning" observable.
    world_mut(&mut b).variables.push(VarDecl {
        name: "g".into(),
        value_type: ValueType::Bool,
        default: DataValue::Bool(true),
        scope: VariableScope::Graph,
        replicated: None,
    });
    let all = not_executed_findings(&b, NOT_EXECUTED);
    assert_eq!(all.len(), 2, "{all:?}");
    let without_row4: Vec<NotExecutedRow> = NOT_EXECUTED
        .iter()
        .copied()
        .enumerate()
        .filter(|(i, _)| *i != 2)
        .map(|(_, row)| row)
        .collect();
    assert_eq!(without_row4.len(), 50);
    let remaining = not_executed_findings(&b, &without_row4);
    assert_eq!(remaining.len(), 1, "{remaining:?}");
    assert_eq!(
        remaining[0],
        all.iter()
            .find(|d| d.pointer == "/variables/0/scope")
            .expect("world warning stays")
            .clone()
    );
    assert!(all
        .iter()
        .any(|d| d.pointer == "/placements/0/overrides/~1model"));
}

/// S10.
#[test]
fn shipped_and_fixture_outcomes() {
    for (root, encounter) in [
        ("campaigns/demo/adventure", 21),
        ("campaigns/demo/walk", 21),
        ("campaigns/fixtures/combat_basic", 21),
        ("campaigns/fixtures/combat_srd", 44),
    ] {
        let loaded = load_tree(root);
        assert_eq!(validate(&loaded), vec![], "{root}");
        assert_eq!(
            validate_runnable(&loaded),
            vec![Diagnostic {
                file: Some(path("campaign.json")),
                pointer: "/players".into(),
                severity: Severity::Warning,
                code: DiagnosticCode::ImplicitSeatPlan,
                message: format!(
                    "no players: one slot controls the side of encounter {}'s first participant",
                    id(encounter)
                ),
                suggested_fix: Some("set players to choose what each player controls".into()),
            }],
            "{root}"
        );
    }

    let a = fixture_a();
    assert_eq!(validate(&a), vec![]);
    assert_eq!(
        validate_runnable(&a),
        vec![
            Diagnostic {
                file: Some(path("areas/start/triggers.json")),
                pointer: "/graphs/0/entry/kind".into(),
                severity: Severity::Error,
                code: DiagnosticCode::UnsupportedTrigger,
                message: format!(
                    "page {} has a area_enter trigger; this engine runs only death and quest_state_change pages",
                    id(6)
                ),
                suggested_fix: Some(
                    "set the trigger to death or quest_state_change, or remove the page".into()
                ),
            },
            Diagnostic {
                file: Some(path("campaign.json")),
                pointer: "/players".into(),
                severity: Severity::Error,
                code: DiagnosticCode::MissingSeatPlan,
                message: format!(
                    "no players, and entry area {} has no encounter to take the party from",
                    id(3)
                ),
                suggested_fix: Some(
                    "set players: the slots and the creature placements each controls".into()
                ),
            },
        ]
    );
}

/// S11 (B-7).
#[test]
fn validate_unchanged() {
    assert_eq!(validate(&fixture_a()), vec![]);
    let b = fixture_b();
    assert_eq!(validate(&b), vec![]);
    assert!(validate(&b).iter().all(|d| !matches!(
        d.code,
        DiagnosticCode::ImplicitSeatPlan
            | DiagnosticCode::NotExecuted
            | DiagnosticCode::SeveralStartEncounters
    )));
}
