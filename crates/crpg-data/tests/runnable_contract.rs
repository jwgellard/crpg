#![forbid(unsafe_code)]
//! T187a contract cases written from the task's Tests and Interface sections:
//! pinned words and grammar, page and encounter findings, the 35-row table,
//! the deletion rule, and the shipped outcomes.
use crpg_core::{Fx16_16, Ulid};
use crpg_data::{
    id_namespace, is_engine_namespace, is_operation_id, load_campaign, not_executed_findings,
    page_actions, page_checks, validate, validate_runnable, ActionCall, Condition, DataValue,
    Diagnostic, DiagnosticCode, Document, Encounter, EncounterParticipant, EventGraph,
    ExecutableSet, Item, LoadedCampaign, Node, NodeBody, NotExecutedRow, ObjectKind, OverrideValue,
    Prop, Quest, QuestState, Severity, SourcePath, StatKindWire, Subject, Trigger,
    TriggersDocument, ValueType, VarDecl, VariableScope, ENGINE_NAMESPACES, EXECUTABLE_SET,
    NOT_EXECUTED, QUEST_IS, QUEST_SET,
};
use serde_json::json;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn id(n: u128) -> Ulid {
    Ulid::from_u128(n)
}

fn path(text: &str) -> SourcePath {
    text.parse().unwrap()
}

fn root_path(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join(relative)
}

fn load_dir(relative: &str) -> LoadedCampaign {
    fn walk(dir: &Path, base: &Path, out: &mut BTreeMap<SourcePath, Vec<u8>>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let entry = entry.unwrap();
            let file = entry.path();
            if entry.file_type().unwrap().is_dir() {
                walk(&file, base, out);
            } else if file.file_name().unwrap() != ".gitattributes" {
                let relative = file
                    .strip_prefix(base)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                out.insert(relative.parse().unwrap(), std::fs::read(&file).unwrap());
            }
        }
    }
    let root = root_path(relative);
    let mut files = BTreeMap::new();
    walk(&root, &root, &mut files);
    load_campaign(&files, &"0.1.0".parse().unwrap()).expect("campaign loads")
}

fn fixture_b() -> LoadedCampaign {
    load_dir("campaigns/fixtures/combat_basic")
}

fn fixture_a() -> LoadedCampaign {
    load_dir("crates/crpg-data/tests/fixtures/one_area_one_creature")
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

fn placements_mut(loaded: &mut LoadedCampaign) -> &mut crpg_data::PlacementsDocument {
    match loaded
        .documents
        .get_mut(&path("areas/start/placements.json"))
        .unwrap()
    {
        Document::Placements(placements) => placements,
        _ => panic!("placements"),
    }
}

fn encounter_mut<'a>(loaded: &'a mut LoadedCampaign, file: &str) -> &'a mut Encounter {
    match loaded.documents.get_mut(&path(file)).unwrap() {
        Document::Encounter(encounter) => encounter,
        _ => panic!("encounter"),
    }
}

fn not_executed(loaded: &LoadedCampaign) -> Vec<Diagnostic> {
    validate_runnable(loaded)
        .into_iter()
        .filter(|d| d.code == DiagnosticCode::NotExecuted)
        .collect()
}

/// S1, S2 (B-1, B-2).
#[test]
fn words_sets_and_grammar() {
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
    let actions = page_actions();
    let checks = page_checks();
    let action_ids: Vec<&str> = actions.iter().map(|s| s.action_id.as_str()).collect();
    let check_ids: Vec<&str> = checks.iter().map(|s| s.action_id.as_str()).collect();
    assert_eq!(EXECUTABLE_SET.actions, action_ids.as_slice());
    assert_eq!(EXECUTABLE_SET.checks, check_ids.as_slice());

    let trigger_json = [
        json!({"kind": "area_enter"}),
        json!({"kind": "area_exit"}),
        json!({"kind": "interact"}),
        json!({"kind": "dialogue_node"}),
        json!({"kind": "quest_state_change"}),
        json!({"kind": "timer", "ticks": 1}),
        json!({"kind": "combat_start"}),
        json!({"kind": "combat_end"}),
        json!({"kind": "death"}),
        json!({"kind": "item_acquired"}),
        json!({"kind": "custom", "id": "pkg.event"}),
    ];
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
    for (value, word) in trigger_json.iter().zip(trigger_words) {
        let trigger: Trigger = serde_json::from_value(value.clone()).unwrap();
        assert_eq!(trigger.kind_word(), word);
        assert_eq!(
            serde_json::to_value(&trigger).unwrap()["kind"].as_str(),
            Some(word)
        );
    }

    let node_json = [
        json!({"kind": "condition", "expr": "x"}),
        json!({"kind": "action", "call": {"action_id": "quest.set", "args": {}}}),
        json!({"kind": "branch", "expr": "x", "cases": []}),
        json!({"kind": "sequence", "nodes": []}),
        json!({"kind": "wait", "ticks": 1}),
        json!({"kind": "call_script", "script_id": "s", "args": {}}),
        json!({"kind": "call_graph", "graph_id": "00000000000000000000000063", "args": {}}),
        json!({"kind": "check", "call": {"action_id": "quest.is", "args": {}}}),
    ];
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
    for (value, word) in node_json.iter().zip(node_words) {
        let body: NodeBody = serde_json::from_value(value.clone()).unwrap();
        assert_eq!(body.kind_word(), word);
        assert_eq!(
            serde_json::to_value(&body).unwrap()["kind"].as_str(),
            Some(word)
        );
    }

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

    let ok64 = format!("{}.{}", "a".repeat(31), "b".repeat(32));
    let bad65 = format!("{}.{}", "a".repeat(32), "b".repeat(32));
    let bad_part = format!("{}.b", "a".repeat(33));
    for ok in ["rest.take", "a.b", "a_1.b_2", ok64.as_str()] {
        assert!(is_operation_id(ok), "{ok:?}");
    }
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
        bad_part.as_str(),
        bad65.as_str(),
    ] {
        assert!(!is_operation_id(bad), "{bad:?}");
    }
    assert_eq!(id_namespace("quest.set"), Some("quest"));
    assert_eq!(id_namespace("a.b.c"), Some("a"));
    assert_eq!(id_namespace("explode"), None);
}

/// S3, S4 (B-3, B-6).
#[test]
fn page_findings_exact() {
    let mut b = fixture_b();
    add_pages(
        &mut b,
        vec![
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
        ],
    );
    let found: Vec<Diagnostic> = validate_runnable(&b)
        .into_iter()
        .filter(|d| d.file == Some(path("areas/start/triggers.json")))
        .collect();
    let expected = [
        (DiagnosticCode::UnsupportedTrigger, "/graphs/0/entry/kind"),
        (
            DiagnosticCode::UnsupportedNode,
            "/graphs/1/nodes/0/body/kind",
        ),
        (
            DiagnosticCode::UnknownAction,
            "/graphs/2/nodes/0/body/call/action_id",
        ),
        (DiagnosticCode::MissingSubject, "/graphs/3/entry/subject"),
        (
            DiagnosticCode::UnknownAction,
            "/graphs/4/nodes/1/body/call/action_id",
        ),
        (DiagnosticCode::MissingSubject, "/graphs/5/entry/quest"),
        (DiagnosticCode::MissingSubject, "/graphs/5/entry/state"),
        (DiagnosticCode::MissingSubject, "/graphs/7/entry/state"),
        (DiagnosticCode::MissingSubject, "/graphs/8/entry/quest"),
    ];
    assert_eq!(found.len(), expected.len(), "{found:?}");
    for (d, (code, pointer)) in found.iter().zip(expected) {
        assert_eq!(d.code, code);
        assert_eq!(d.pointer, pointer);
        assert_eq!(d.severity, Severity::Error);
    }
    assert!(found[2].message.contains("\"explode\""));
    assert!(found[4].message.contains("\"mygame.is_open\""));
    assert_eq!(
        found[0].message,
        format!(
            "page {} has a area_enter trigger; this engine runs only death and quest_state_change pages",
            id(60)
        )
    );
    assert_eq!(
        found[1].message,
        format!(
            "page {} node {} is a condition step; this engine runs only action, check and wait steps",
            id(62),
            id(63)
        )
    );
    assert_eq!(
        found[3].message,
        format!("page {} has a death trigger with no subject", id(66))
    );
    assert_eq!(
        found[5].message,
        format!(
            "page {} has a quest_state_change trigger with no quest",
            id(71)
        )
    );
    assert_eq!(
        found[6].message,
        format!(
            "page {} has a quest_state_change trigger with no state",
            id(71)
        )
    );
    assert_eq!(
        found[7].message,
        format!(
            "page {} has a quest_state_change trigger with no state",
            id(76)
        )
    );
    assert_eq!(
        found[7].suggested_fix.as_deref(),
        Some("set what the page is about")
    );
    assert_eq!(
        found[8].message,
        format!(
            "page {} has a quest_state_change trigger with no quest",
            id(78)
        )
    );
    assert_eq!(
        found[8].suggested_fix.as_deref(),
        Some("set what the page is about")
    );

    let mut g = fixture_b();
    g.documents.insert(
        path("scripts/graphs/p60.json"),
        Document::Graph(page(
            60,
            Trigger::AreaEnter,
            vec![(61, NodeBody::Wait { ticks: 1 })],
        )),
    );
    let all = validate_runnable(&g);
    assert!(all
        .iter()
        .all(|d| d.code != DiagnosticCode::UnsupportedTrigger));
    let warns = not_executed(&g);
    assert_eq!(warns.len(), 1, "{warns:?}");
    assert_eq!(warns[0].file, Some(path("scripts/graphs/p60.json")));
    assert_eq!(warns[0].pointer, "");
    assert_eq!(
        warns[0].message,
        "a standalone graph never runs; pages run only from an area's triggers; owner: F15"
    );
}

fn with_other_area(mut b: LoadedCampaign) -> LoadedCampaign {
    let mut area = match b.documents.get(&path("areas/start/area.json")).unwrap() {
        Document::Area(area) => area.clone(),
        _ => panic!("area"),
    };
    area.id = id(80);
    area.slug = "other".into();
    area.neighbours.clear();
    area.ambience = None;
    b.documents
        .insert(path("areas/other/area.json"), Document::Area(area));
    let mut placements = placements_mut(&mut b).clone();
    placements.area = id(80);
    placements.placements.truncate(1);
    placements.placements[0].id = id(81);
    placements.placements[0].slug = "g2".into();
    placements.placements[0].name = "fixture.goblin-spawn".into();
    placements.placements[0].prefab = id(17);
    b.documents.insert(
        path("areas/other/placements.json"),
        Document::Placements(placements),
    );
    b
}

/// S5, S6 (B-4, B-5).
#[test]
fn encounter_findings_exact() {
    let mut b = with_other_area(fixture_b());
    encounter_mut(&mut b, "encounters/first-blood.json").participants = [14u128, 81, 15]
        .into_iter()
        .enumerate()
        .map(|(i, placement)| EncounterParticipant {
            placement: id(placement),
            initiative: 10 - i as i32,
        })
        .collect();
    let mixed: Vec<Diagnostic> = validate_runnable(&b)
        .into_iter()
        .filter(|d| d.code == DiagnosticCode::MixedAreaEncounter)
        .collect();
    assert_eq!(mixed.len(), 1, "{mixed:?}");
    assert_eq!(mixed[0].file, Some(path("encounters/first-blood.json")));
    assert_eq!(mixed[0].pointer, "/participants/1/placement");
    assert_eq!(
        mixed[0].message,
        format!(
            "encounter {} participant {} is in area {}, but its first participant is in area {}",
            id(21),
            id(81),
            id(80),
            id(13)
        )
    );
    let mut dangling = b;
    encounter_mut(&mut dangling, "encounters/first-blood.json").participants[1].placement = id(999);
    assert!(validate_runnable(&dangling)
        .iter()
        .all(|d| d.code != DiagnosticCode::MixedAreaEncounter));

    let mut start_b = fixture_b();
    let mut second = encounter_mut(&mut start_b, "encounters/first-blood.json").clone();
    second.id = id(90);
    second.slug = "second".into();
    second.participants.truncate(1);
    second.participants[0].placement = id(15);
    second.engage = None;
    start_b
        .documents
        .insert(path("encounters/second.json"), Document::Encounter(second));
    let starts: Vec<Diagnostic> = validate_runnable(&start_b)
        .into_iter()
        .filter(|d| d.code == DiagnosticCode::SeveralStartEncounters)
        .collect();
    assert_eq!(starts.len(), 1, "{starts:?}");
    assert_eq!(starts[0].file, Some(path("encounters/second.json")));
    assert_eq!(starts[0].pointer, "/engage");
    assert_eq!(starts[0].severity, Severity::Warning);
    assert_eq!(
        starts[0].message,
        format!(
            "encounter {} would also start at the campaign start; only {} starts",
            id(90),
            id(21)
        )
    );
    encounter_mut(&mut start_b, "encounters/second.json").engage = Some(vec![]);
    assert!(validate_runnable(&start_b)
        .iter()
        .all(|d| d.code != DiagnosticCode::SeveralStartEncounters));

    // Three start encounters: warnings on the second and third only.
    let mut three = fixture_b();
    let mut second = encounter_mut(&mut three, "encounters/first-blood.json").clone();
    second.id = id(90);
    second.slug = "second".into();
    second.participants.truncate(1);
    second.participants[0].placement = id(15);
    second.engage = None;
    three
        .documents
        .insert(path("encounters/second.json"), Document::Encounter(second));
    let mut third = encounter_mut(&mut three, "encounters/first-blood.json").clone();
    third.id = id(91);
    third.slug = "third".into();
    third.participants.truncate(1);
    third.participants[0].placement = id(15);
    third.engage = None;
    three
        .documents
        .insert(path("encounters/third.json"), Document::Encounter(third));
    let starts: Vec<Diagnostic> = validate_runnable(&three)
        .into_iter()
        .filter(|d| d.code == DiagnosticCode::SeveralStartEncounters)
        .collect();
    assert_eq!(starts.len(), 2, "{starts:?}");
    for (finding, (encounter, file)) in starts.iter().zip([
        (90u128, "encounters/second.json"),
        (91u128, "encounters/third.json"),
    ]) {
        assert_eq!(finding.file, Some(path(file)));
        assert_eq!(finding.pointer, "/engage");
        assert_eq!(finding.severity, Severity::Warning);
        assert_eq!(
            finding.message,
            format!(
                "encounter {} would also start at the campaign start; only {} starts",
                id(encounter),
                id(21)
            )
        );
    }
    assert!(starts
        .iter()
        .all(|d| d.file != Some(path("encounters/first-blood.json"))));

    let mut other = with_other_area(fixture_b());
    let mut far = encounter_mut(&mut other, "encounters/first-blood.json").clone();
    far.id = id(90);
    far.slug = "second".into();
    far.participants.truncate(1);
    far.participants[0].placement = id(81);
    far.engage = None;
    other
        .documents
        .insert(path("encounters/second.json"), Document::Encounter(far));
    assert!(validate_runnable(&other)
        .iter()
        .all(|d| d.code != DiagnosticCode::SeveralStartEncounters));
}

fn assert_warning(loaded: &LoadedCampaign, file: &str, pointer: &str, message: &str) {
    let found = not_executed(loaded);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].file, Some(path(file)));
    assert_eq!(found[0].pointer, pointer);
    assert_eq!(found[0].severity, Severity::Warning);
    assert_eq!(found[0].message, message);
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
    let mut placement = placements_mut(&mut b).placements[0].clone();
    placement.id = id(51);
    placement.slug = "item-spawn".into();
    placement.name = "fixture.hero-spawn".into();
    placement.prefab = id(50);
    placements_mut(&mut b).placements.push(placement);
    b
}

/// R2 (B-7).
#[test]
fn stats_row_matches_item_placements_only() {
    // (a) Creature placement: no warning.
    let mut b = fixture_b();
    placements_mut(&mut b).placements[0]
        .overrides
        .insert("/stats/health".into(), OverrideValue::Integer(655360));
    let found = not_executed(&b);
    assert!(found.is_empty(), "{found:?}");
    assert!(found.iter().all(|d| !d.message.contains("stat override")));

    // (b) Item placement: exactly the stat and prefab warnings, in pointer order.
    let mut b = fixture_with_item_placement();
    placements_mut(&mut b).placements[2]
        .overrides
        .insert("/stats/health".into(), OverrideValue::Integer(655360));
    assert_eq!(
        not_executed(&b),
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
    placements_mut(&mut b).placements[0]
        .overrides
        .insert("/stats/health".into(), OverrideValue::Integer(655360));
    let found = not_executed(&b);
    assert_eq!(found.len(), 2, "{found:?}");
    assert_eq!(
        found.iter().map(|d| d.pointer.as_str()).collect::<Vec<_>>(),
        vec![
            "/placements/2/overrides/~1stats~1health",
            "/placements/2/prefab",
        ]
    );
}

/// S7 (B-6), the eight cases the contract names.
#[test]
fn not_executed_conditions() {
    let mut b = fixture_b();
    placements_mut(&mut b).placements[0]
        .overrides
        .insert("/model".into(), OverrideValue::Text("hero.glb".into()));
    assert_warning(
        &b,
        "areas/start/placements.json",
        "/placements/0/overrides/~1model",
        "no client loads a placement's model override; owner: none",
    );

    let mut b = fixture_b();
    match b.documents.get_mut(&path("worlds/world.json")).unwrap() {
        Document::World(world) => world.variables.push(VarDecl {
            name: "g".into(),
            value_type: ValueType::Bool,
            default: DataValue::Bool(true),
            scope: VariableScope::Graph,
            replicated: None,
        }),
        _ => panic!("world"),
    }
    assert_warning(
        &b,
        "worlds/world.json",
        "/variables/0/scope",
        "world and graph variables have no store; owner: none",
    );

    let mut b = fixture_b();
    match b
        .documents
        .get_mut(&path("rulesets/minimal-d6.json"))
        .unwrap()
    {
        Document::Ruleset(ruleset) => ruleset.stats[0].kind = StatKindWire::Fixed,
        _ => panic!("ruleset"),
    }
    assert_warning(
        &b,
        "rulesets/minimal-d6.json",
        "/stats/0/kind",
        "no rule reads a stat that is not int; owner: F3",
    );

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
    let mut placement = placements_mut(&mut b).placements[0].clone();
    placement.id = id(41);
    placement.prefab = id(40);
    placements_mut(&mut b).placements.push(placement);
    assert_warning(
        &b,
        "areas/start/placements.json",
        "/placements/2/prefab",
        "a placed prop creates no entity; owner: none",
    );

    let mut b = fixture_b();
    let mut fr = match b.documents.get(&path("locale/en.json")).unwrap() {
        Document::Locale(locale) => locale.clone(),
        _ => panic!("locale"),
    };
    fr.locale = "fr".into();
    b.documents
        .insert(path("locale/fr.json"), Document::Locale(fr));
    assert_warning(
        &b,
        "locale/fr.json",
        "",
        "only one locale is read; owner: none",
    );
    assert!(not_executed(&b)
        .iter()
        .all(|d| d.file != Some(path("locale/en.json"))));

    let mut b = fixture_b();
    placements_mut(&mut b).placements[0].transform.rotation = [
        Fx16_16::from_raw(0),
        Fx16_16::from_raw(65536),
        Fx16_16::from_raw(0),
    ];
    assert_warning(
        &b,
        "areas/start/placements.json",
        "/placements/0/transform/rotation",
        "no run time reads a placement's rotation; owner: none",
    );

    let mut b = fixture_b();
    match b.documents.get_mut(&path("areas/start/area.json")).unwrap() {
        Document::Area(area) => area.neighbours.push(id(13)),
        _ => panic!("area"),
    }
    assert_warning(
        &b,
        "areas/start/area.json",
        "/neighbours",
        "no run time travels to a neighbour; owner: F11",
    );
}

/// B-6 matcher edge cases the contract-suite twin pins too.
#[test]
fn matcher_edge_cases() {
    // Two rows matching one pointer give two findings, sorted by message.
    let mut b = fixture_b();
    placements_mut(&mut b).placements[0]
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
    match b.documents.get_mut(&path("areas/start/area.json")).unwrap() {
        Document::Area(area) => area.neighbours.push(id(13)),
        _ => panic!("area"),
    }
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
    placements_mut(&mut b).placements[0].prefab = id(46);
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
    match b.documents.get_mut(&path("areas/start/area.json")).unwrap() {
        Document::Area(area) => area.ambience = Some("wind.ogg".into()),
        _ => panic!("area"),
    }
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
    let warns = not_executed(&b);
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
/// S9, S10, S11.
#[test]
fn deletion_shipped_and_validate() {
    let mut b = fixture_b();
    placements_mut(&mut b).placements[0]
        .overrides
        .insert("/model".into(), OverrideValue::Text("hero.glb".into()));
    let all = not_executed_findings(&b, NOT_EXECUTED);
    assert!(all
        .iter()
        .any(|d| d.pointer == "/placements/0/overrides/~1model"));
    let reduced: Vec<NotExecutedRow> = NOT_EXECUTED
        .iter()
        .copied()
        .enumerate()
        .filter(|(i, _)| *i != 2)
        .map(|(_, r)| r)
        .collect();
    assert!(not_executed_findings(&b, &reduced).is_empty());

    for (dir, encounter) in [
        ("campaigns/demo/adventure", 21),
        ("campaigns/demo/walk", 21),
        ("campaigns/fixtures/combat_basic", 21),
        ("campaigns/fixtures/combat_srd", 44),
    ] {
        let loaded = load_dir(dir);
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
            "{dir}"
        );
        assert_eq!(validate(&loaded), vec![], "{dir}");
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

    // S10's quest_state_change pages: only the missing half reports.
    let mut pages = fixture_b();
    add_pages(
        &mut pages,
        vec![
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
        ],
    );
    let page_findings: Vec<Diagnostic> = validate_runnable(&pages)
        .into_iter()
        .filter(|d| d.file == Some(path("areas/start/triggers.json")))
        .collect();
    assert_eq!(
        page_findings,
        vec![
            Diagnostic {
                file: Some(path("areas/start/triggers.json")),
                pointer: "/graphs/0/entry/state".into(),
                severity: Severity::Error,
                code: DiagnosticCode::MissingSubject,
                message: format!(
                    "page {} has a quest_state_change trigger with no state",
                    id(76)
                ),
                suggested_fix: Some("set what the page is about".into()),
            },
            Diagnostic {
                file: Some(path("areas/start/triggers.json")),
                pointer: "/graphs/1/entry/quest".into(),
                severity: Severity::Error,
                code: DiagnosticCode::MissingSubject,
                message: format!(
                    "page {} has a quest_state_change trigger with no quest",
                    id(78)
                ),
                suggested_fix: Some("set what the page is about".into()),
            },
        ]
    );
}
