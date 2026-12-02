//! T053a: event-page IR (subjects, quest triggers, `check`), the page
//! vocabulary, and the `quest_move_not_allowed` / `invalid_action_call`
//! diagnostics. Every value asserted here is the contract's (`tasks/T053.md`
//! B-1a to B-5a, tests D1 to D8), never one read back from running the code.
#![forbid(unsafe_code)]
mod support;

use crpg_core::Ulid;
use crpg_data::*;
use serde_json::{json, Value};
use std::collections::BTreeMap;

type Files = BTreeMap<SourcePath, Vec<u8>>;

const TRIGGERS: &str = "areas/start/triggers.json";
const PROP_BYTES: &[u8] = b"{\n  \"id\": \"0000000000000000000000000M\",\n  \"name\": \"fixture.creature\",\n  \"schema\": \"crpg.prop/1\",\n  \"slug\": \"barrel\",\n  \"tags\": []\n}\n";

fn engine() -> semver::Version {
    "0.1.0".parse().unwrap()
}
fn path(s: &str) -> SourcePath {
    s.parse().unwrap()
}
fn id(n: u128) -> Ulid {
    Ulid::from_u128(n)
}
fn text(n: u128) -> String {
    id(n).to_string()
}
fn object(n: u128) -> DataValue {
    DataValue::ObjectRef(id(n))
}

fn edit(files: &mut Files, name: &str, change: impl FnOnce(&mut Value)) {
    let key = path(name);
    let mut value: Value = serde_json::from_slice(&files[&key]).unwrap();
    change(&mut value);
    files.insert(key, canonical_json(&value).unwrap());
}

fn findings(files: &Files) -> Vec<Diagnostic> {
    validate(&load_campaign(files, &engine()).unwrap())
}

fn loaded(files: &Files) -> LoadedCampaign {
    load_campaign(files, &engine()).unwrap()
}

fn call(action_id: &str, args: &[(&str, DataValue)]) -> ActionCall {
    ActionCall {
        action_id: action_id.into(),
        args: args
            .iter()
            .map(|(name, value)| ((*name).to_string(), value.clone()))
            .collect(),
    }
}

fn set(quest: u128, state: u128) -> NodeBody {
    NodeBody::Action {
        call: call(
            "quest.set",
            &[("quest", object(quest)), ("state", object(state))],
        ),
    }
}
fn is(quest: u128, state: u128) -> NodeBody {
    NodeBody::Check {
        call: call(
            "quest.is",
            &[("quest", object(quest)), ("state", object(state))],
        ),
    }
}
fn wait(ticks: u64) -> NodeBody {
    NodeBody::Wait { ticks }
}
fn noop() -> NodeBody {
    NodeBody::Action {
        call: call("test.noop", &[]),
    }
}
fn chk() -> NodeBody {
    NodeBody::Check {
        call: call("test.chk", &[]),
    }
}

/// Replaces graph 0 of the fixture's `triggers.json`: nodes get ids 80, 81, ...
/// in order and `start` is the first; `edges` are `(from index, port, to index)`.
fn set_graph(
    files: &mut Files,
    entry: Option<Trigger>,
    nodes: Vec<NodeBody>,
    edges: &[(usize, Port, usize)],
) {
    let nodes: Vec<Node> = nodes
        .into_iter()
        .enumerate()
        .map(|(i, body)| Node {
            id: id(80 + i as u128),
            body,
        })
        .collect();
    let edges: Vec<Edge> = edges
        .iter()
        .map(|(from, port, to)| Edge {
            from: nodes[*from].id,
            port: port.clone(),
            to: nodes[*to].id,
        })
        .collect();
    edit(files, TRIGGERS, |v| {
        let graph = &mut v["graphs"][0];
        if let Some(entry) = entry {
            graph["entry"] = serde_json::to_value(entry).unwrap();
        }
        graph["start"] = serde_json::to_value(nodes[0].id).unwrap();
        graph["nodes"] = serde_json::to_value(&nodes).unwrap();
        graph["edges"] = serde_json::to_value(&edges).unwrap();
    });
}

fn set_entry(files: &mut Files, entry: Trigger) {
    edit(files, TRIGGERS, |v| {
        v["graphs"][0]["entry"] = serde_json::to_value(entry).unwrap();
    });
}

fn quest_state(n: u128, to: &[u128], terminal: bool) -> QuestState {
    QuestState {
        id: id(n),
        name: "fixture.creature".into(),
        terminal,
        on_enter: Vec::new(),
        transitions: to
            .iter()
            .map(|target| QuestTransition {
                target: id(*target),
                note: None,
            })
            .collect(),
    }
}

/// D5's quests: `Q` (70): `A` -> `B` -> `C` (terminal), `X` (74) isolated;
/// `Q2` (75): `D` (76) -> `E` (77, terminal).
fn with_quests(files: &mut Files) {
    let q = Quest {
        id: id(70),
        slug: "q".into(),
        name: "fixture.creature".into(),
        note: None,
        entry: id(71),
        states: vec![
            quest_state(71, &[72], false),
            quest_state(72, &[73], false),
            quest_state(73, &[], true),
            quest_state(74, &[], false),
        ],
    };
    let q2 = Quest {
        id: id(75),
        slug: "q2".into(),
        name: "fixture.creature".into(),
        note: None,
        entry: id(76),
        states: vec![quest_state(76, &[77], false), quest_state(77, &[], true)],
    };
    files.insert(
        path("quests/q.json"),
        write_document(&Document::Quest(q)).unwrap(),
    );
    files.insert(
        path("quests/q2.json"),
        write_document(&Document::Quest(q2)).unwrap(),
    );
}

fn fixture() -> Files {
    support::fixture_files()
}

fn died_placement(target: u128) -> Trigger {
    Trigger::Death {
        subject: Some(Subject::Placement { target: id(target) }),
    }
}

fn one(diagnostics: &[Diagnostic]) -> &Diagnostic {
    assert_eq!(diagnostics.len(), 1, "{diagnostics:#?}");
    &diagnostics[0]
}

fn decode(input: &str) -> Result<Trigger, serde_json::Error> {
    serde_json::from_str(input)
}

fn graph_document(entry: Value) -> Vec<u8> {
    let value = json!({
        "schema": "crpg.graph/1",
        "id": text(6),
        "slug": "page",
        "name": "fixture.on-enter",
        "entry": entry,
        "start": text(7),
        "nodes": [{"id": text(7), "body": {"kind": "wait", "ticks": 1}}],
        "edges": [],
        "locals": []
    });
    canonical_json(&value).unwrap()
}

// ---------------------------------------------------------------- D1

#[test]
fn trigger_subjects_round_trip_and_bare_forms_are_unchanged() {
    let target = text(5);
    let forms = [
        json!({"kind": "death"}),
        json!({"kind": "death", "subject": {"kind": "placement", "target": target}}),
        json!({"kind": "death", "subject": {"kind": "prefab", "target": target}}),
        json!({"kind": "death", "subject": {"kind": "tag", "tag": "wolfpack"}}),
        json!({"kind": "death", "subject": {"kind": "any"}}),
        json!({"kind": "quest_state_change"}),
        json!({"kind": "quest_state_change", "quest": text(70)}),
        json!({"kind": "quest_state_change", "state": text(71)}),
        json!({"kind": "quest_state_change", "quest": text(70), "state": text(71)}),
    ];
    for entry in forms {
        let bytes = graph_document(entry.clone());
        let document = read_document(&bytes).unwrap();
        assert_eq!(write_document(&document).unwrap(), bytes, "{entry}");
        let Document::Graph(graph) = document else {
            panic!("graph")
        };
        assert_eq!(serde_json::to_value(&graph.entry).unwrap(), entry);
    }
    // A check node round-trips inside a graph document.
    let value = json!({
        "schema": "crpg.graph/1",
        "id": text(6),
        "slug": "page",
        "name": "fixture.on-enter",
        "entry": {"kind": "death", "subject": {"kind": "any"}},
        "start": text(7),
        "nodes": [{"id": text(7), "body": {"kind": "check", "call": {
            "action_id": "quest.is",
            "args": {
                "quest": {"type": "object_ref", "value": text(70)},
                "state": {"type": "object_ref", "value": text(71)}
            }
        }}}],
        "edges": [],
        "locals": []
    });
    let bytes = canonical_json(&value).unwrap();
    let document = read_document(&bytes).unwrap();
    assert_eq!(write_document(&document).unwrap(), bytes);
    let Document::Graph(graph) = document else {
        panic!("graph")
    };
    assert!(matches!(graph.nodes[0].body, NodeBody::Check { .. }));

    // The fixture's own aggregate keeps its bytes.
    let files = fixture();
    let original = files[&path(TRIGGERS)].clone();
    let document = read_document(&original).unwrap();
    assert_eq!(write_document(&document).unwrap(), original);

    // Bare and explicit-any are different values; null is absent.
    assert_eq!(
        decode(r#"{"kind":"death"}"#).unwrap(),
        Trigger::Death { subject: None }
    );
    assert_eq!(
        decode(r#"{"kind":"death","subject":{"kind":"any"}}"#).unwrap(),
        Trigger::Death {
            subject: Some(Subject::Any)
        }
    );
    assert_ne!(
        decode(r#"{"kind":"death"}"#).unwrap(),
        decode(r#"{"kind":"death","subject":{"kind":"any"}}"#).unwrap()
    );
    assert_eq!(
        decode(r#"{"kind":"death","subject":null}"#).unwrap(),
        Trigger::Death { subject: None }
    );
    assert_eq!(
        decode(r#"{"kind":"quest_state_change"}"#).unwrap(),
        Trigger::QuestStateChange {
            quest: None,
            state: None
        }
    );
    assert_eq!(
        decode(&format!(
            r#"{{"kind":"quest_state_change","quest":null,"state":"{}"}}"#,
            text(71)
        ))
        .unwrap(),
        Trigger::QuestStateChange {
            quest: None,
            state: Some(id(71))
        }
    );
    // `None` encodes as absent.
    assert_eq!(
        serde_json::to_string(&Trigger::Death { subject: None }).unwrap(),
        r#"{"kind":"death"}"#
    );
    assert_eq!(
        serde_json::to_string(&Trigger::QuestStateChange {
            quest: None,
            state: None
        })
        .unwrap(),
        r#"{"kind":"quest_state_change"}"#
    );

    // Refused shapes.
    let t = text(5);
    for bad in [
        r#"{"kind":"death","x":1}"#.to_string(),
        format!(r#"{{"kind":"death","subject":{{"kind":"placement","target":"{t}","x":1}}}}"#),
        format!(r#"{{"kind":"death","subject":{{"kind":"placement","id":"{t}"}}}}"#),
        r#"{"kind":"death","subject":{"kind":"crowd"}}"#.to_string(),
        format!(r#"{{"kind":"death","subject":{{"kind":"any","target":"{t}"}}}}"#),
        r#"{"kind":"death","subject":{"kind":"placement"}}"#.to_string(),
        r#"{"kind":"death","subject":{"kind":"prefab"}}"#.to_string(),
        r#"{"kind":"death","subject":{"kind":"tag"}}"#.to_string(),
        r#"{"kind":"quest_state_change","x":1}"#.to_string(),
        // Present but malformed optional values are errors, not absent.
        r#"{"kind":"quest_state_change","quest":"nope"}"#.to_string(),
        r#"{"kind":"quest_state_change","state":"nope"}"#.to_string(),
        r#"{"kind":"quest_state_change","quest":5}"#.to_string(),
        r#"{"kind":"death","subject":"any"}"#.to_string(),
        r#"{"kind":"death","subject":5}"#.to_string(),
        r#"{"kind":"death","subject":{}}"#.to_string(),
    ] {
        assert!(decode(&bad).is_err(), "{bad}");
    }
    assert!(serde_json::from_str::<NodeBody>(r#"{"kind":"check"}"#).is_err());
    assert!(serde_json::from_str::<NodeBody>(
        r#"{"kind":"check","call":{"action_id":"a","args":{}},"x":1}"#
    )
    .is_err());
}

// ---------------------------------------------------------------- D2

#[test]
fn check_takes_true_and_false_only() {
    let mut files = fixture();
    set_graph(
        &mut files,
        None,
        vec![
            NodeBody::Check {
                call: call("quest.is", &[("quest", object(3)), ("state", object(3))]),
            },
            wait(1),
            wait(2),
        ],
        &[(0, Port::True, 1), (0, Port::False, 2)],
    );
    assert_eq!(findings(&files), Vec::new());

    set_graph(
        &mut files,
        None,
        vec![
            NodeBody::Check {
                call: call("quest.is", &[("quest", object(3)), ("state", object(3))]),
            },
            wait(1),
            wait(2),
        ],
        &[(0, Port::True, 1), (0, Port::False, 2), (0, Port::Next, 1)],
    );
    let diagnostics = findings(&files);
    let d = one(&diagnostics);
    assert_eq!(d.code, DiagnosticCode::GraphPortMismatch);
    assert_eq!(d.file.as_ref().unwrap().as_str(), TRIGGERS);
    assert_eq!(d.pointer, "/graphs/0/edges/2/port");
    assert_eq!(
        d.message,
        "edge port next is not allowed for check source node"
    );
}

// ---------------------------------------------------------------- D3

#[test]
fn subjects_are_references() {
    let mut files = fixture();
    assert_eq!(findings(&files), Vec::new());

    let check = |files: &Files, entry: Trigger| {
        let mut files = files.clone();
        set_entry(&mut files, entry);
        findings(&files)
    };
    let assert_one =
        |diagnostics: Vec<Diagnostic>, code: DiagnosticCode, pointer: &str, message: &str| {
            let d = one(&diagnostics);
            assert_eq!(d.code, code);
            assert_eq!(d.file.as_ref().unwrap().as_str(), TRIGGERS);
            assert_eq!(d.pointer, pointer);
            assert_eq!(d.message, message);
        };

    assert_eq!(check(&files, died_placement(5)), Vec::new());
    assert_one(
        check(&files, died_placement(99)),
        DiagnosticCode::DanglingReference,
        "/graphs/0/entry/subject/target",
        "dangling trigger subject reference to 00000000000000000000000033",
    );
    let wrong = check(&files, died_placement(4));
    assert_eq!(one(&wrong).code, DiagnosticCode::WrongReferenceKind);
    assert_eq!(one(&wrong).pointer, "/graphs/0/entry/subject/target");
    assert_eq!(
        check(
            &files,
            Trigger::Death {
                subject: Some(Subject::Prefab { target: id(4) })
            }
        ),
        Vec::new()
    );
    assert_one(
        check(
            &files,
            Trigger::Death {
                subject: Some(Subject::Prefab { target: id(5) }),
            },
        ),
        DiagnosticCode::WrongReferenceKind,
        "/graphs/0/entry/subject/target",
        "wrong kind for trigger subject reference to 00000000000000000000000005: found placement, expected creature or item or prop",
    );
    files.insert(path("props/barrel.json"), PROP_BYTES.to_vec());
    assert_eq!(
        check(
            &files,
            Trigger::Death {
                subject: Some(Subject::Prefab { target: id(20) })
            }
        ),
        Vec::new()
    );
    for subject in [
        Subject::Tag {
            tag: "wolfpack".into(),
        },
        Subject::Any,
    ] {
        assert_eq!(
            check(
                &files,
                Trigger::Death {
                    subject: Some(subject)
                }
            ),
            Vec::new()
        );
    }
    assert_one(
        check(
            &files,
            Trigger::QuestStateChange {
                quest: Some(id(4)),
                state: None,
            },
        ),
        DiagnosticCode::WrongReferenceKind,
        "/graphs/0/entry/quest",
        "wrong kind for trigger quest reference to 00000000000000000000000004: found creature, expected quest",
    );
}

// ---------------------------------------------------------------- D3b

fn inbound(files: &Files, target: u128, file: &str) -> Vec<(String, String)> {
    let report = explain_object(&loaded(files), id(target)).unwrap().unwrap();
    let value: Value = serde_json::from_slice(&report).unwrap();
    value["inbound"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["file"] == file)
        .map(|r| {
            (
                r["pointer"].as_str().unwrap().to_string(),
                r["source"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

#[test]
fn trigger_state_and_check_references() {
    let mut files = fixture();
    with_quests(&mut files);
    let entry = |q: Option<u128>, s: Option<u128>| Trigger::QuestStateChange {
        quest: q.map(id),
        state: s.map(id),
    };
    let run = |files: &Files, e: Trigger| {
        let mut files = files.clone();
        set_entry(&mut files, e);
        findings(&files)
    };
    let u9000 = "000000000000000000000008S8";
    assert_eq!(text(9000), u9000);

    assert_eq!(run(&files, entry(Some(70), Some(71))), Vec::new());
    let d = run(&files, entry(Some(70), Some(9000)));
    let d = one(&d);
    assert_eq!(d.code, DiagnosticCode::DanglingReference);
    assert_eq!(d.pointer, "/graphs/0/entry/state");
    assert_eq!(
        d.message,
        format!("dangling trigger quest state reference to {u9000}")
    );
    let d = run(&files, entry(Some(70), Some(4)));
    let d = one(&d);
    assert_eq!(d.code, DiagnosticCode::WrongReferenceKind);
    assert_eq!(d.pointer, "/graphs/0/entry/state");
    assert_eq!(
        d.message,
        "wrong kind for trigger quest state reference to 00000000000000000000000004: found creature, expected quest state"
    );
    let d = run(&files, entry(Some(9000), Some(71)));
    let d = one(&d);
    assert_eq!(d.code, DiagnosticCode::DanglingReference);
    assert_eq!(d.pointer, "/graphs/0/entry/quest");
    assert_eq!(
        d.message,
        format!("dangling trigger quest reference to {u9000}")
    );

    // The check node's arguments.
    let mut with_node = files.clone();
    set_graph(
        &mut with_node,
        Some(entry(Some(70), Some(71))),
        vec![is(9000, 71)],
        &[],
    );
    let diagnostics = findings(&with_node);
    let d = one(&diagnostics);
    assert_eq!(d.code, DiagnosticCode::DanglingReference);
    assert_eq!(d.pointer, "/graphs/0/nodes/0/body/call/args/quest/value");
    assert_eq!(d.message, format!("dangling object reference to {u9000}"));
    set_graph(&mut with_node, None, vec![is(70, 71)], &[]);
    assert_eq!(findings(&with_node), Vec::new());

    // explain_object lists the page as an inbound reference.
    let sorted = |mut v: Vec<(String, String)>| {
        v.sort();
        v
    };
    assert_eq!(
        sorted(inbound(&with_node, 70, TRIGGERS)),
        vec![
            ("/graphs/0/entry/quest".to_string(), text(6)),
            (
                "/graphs/0/nodes/0/body/call/args/quest/value".to_string(),
                text(80)
            ),
        ]
    );
    assert_eq!(
        sorted(inbound(&with_node, 71, TRIGGERS)),
        vec![
            ("/graphs/0/entry/state".to_string(), text(6)),
            (
                "/graphs/0/nodes/0/body/call/args/state/value".to_string(),
                text(80)
            ),
        ]
    );
    let mut subject = with_node.clone();
    set_entry(&mut subject, died_placement(5));
    assert_eq!(
        inbound(&subject, 5, TRIGGERS),
        vec![("/graphs/0/entry/subject/target".to_string(), text(6))]
    );
    for other in [
        Subject::Tag {
            tag: "wolfpack".into(),
        },
        Subject::Any,
    ] {
        set_entry(
            &mut subject,
            Trigger::Death {
                subject: Some(other),
            },
        );
        assert_eq!(inbound(&subject, 5, TRIGGERS), Vec::new());
    }
}

// ---------------------------------------------------------------- D4

#[test]
fn page_vocabulary_is_exact() {
    let signature = |action_id: &str| ActionSignature {
        action_id: action_id.into(),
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
    };
    assert_eq!(QUEST_SET, "quest.set");
    assert_eq!(QUEST_IS, "quest.is");
    assert_eq!(page_actions(), vec![signature("quest.set")]);
    assert_eq!(page_checks(), vec![signature("quest.is")]);
    assert!(ActionSignatureStore::new(Ulid::NIL, page_actions()).is_ok());
    assert!(ActionSignatureStore::new(Ulid::NIL, page_checks()).is_ok());
}

// ---------------------------------------------------------------- D5

/// `validate`'s whole output is one `QuestMoveNotAllowed` at node `at`.
fn assert_move_finding(files: &Files, at: usize, message: &str) {
    let diagnostics = findings(files);
    let d = one(&diagnostics);
    assert_eq!(d.code, DiagnosticCode::QuestMoveNotAllowed);
    assert_eq!(d.severity, Severity::Error);
    assert_eq!(d.file.as_ref().unwrap().as_str(), TRIGGERS);
    assert_eq!(
        d.pointer,
        format!("/graphs/0/nodes/{at}/body/call/args/state")
    );
    assert_eq!(d.message, message);
    assert_eq!(
        d.suggested_fix.as_deref(),
        Some("add the move to the quest or set a state the quest can move to")
    );
}

fn page(nodes: Vec<NodeBody>, edges: &[(usize, Port, usize)]) -> Files {
    let mut files = fixture();
    with_quests(&mut files);
    set_graph(&mut files, Some(died_placement(5)), nodes, edges);
    files
}

#[test]
fn quest_moves_in_pages_are_checked() {
    let u = |n: u128| match n {
        3 => "00000000000000000000000003",
        70 => "00000000000000000000000026",
        71 => "00000000000000000000000027",
        73 => "00000000000000000000000029",
        74 => "0000000000000000000000002A",
        _ => unreachable!(),
    };
    for n in [3, 70, 71, 73, 74] {
        assert_eq!(text(n), u(n));
    }
    // Moves that are always fine.
    assert_eq!(findings(&page(vec![set(70, 71)], &[])), Vec::new());
    assert_eq!(findings(&page(vec![set(70, 73)], &[])), Vec::new());
    // Item 1.
    assert_move_finding(
        &page(vec![set(70, 74)], &[]),
        0,
        &format!("quest {} can never move to state {}", u(70), u(74)),
    );
    assert_move_finding(
        &page(vec![set(70, 3)], &[]),
        0,
        &format!("state {} is not a state of quest {}", u(3), u(70)),
    );
    // Item 2.
    assert_move_finding(
        &page(vec![is(70, 71), set(70, 73)], &[(0, Port::True, 1)]),
        1,
        &format!(
            "quest {} cannot move from state {} to state {}",
            u(70),
            u(71),
            u(73)
        ),
    );
    assert_move_finding(
        &page(vec![set(70, 72), set(70, 71)], &[(0, Port::Next, 1)]),
        1,
        &format!(
            "quest {} cannot move from state {} to state {}",
            u(70),
            "00000000000000000000000028",
            u(71)
        ),
    );
    // Controls.
    for (name, nodes, edges) in [
        (
            "is B then set C",
            vec![is(70, 72), set(70, 73)],
            vec![(0, Port::True, 1)],
        ),
        (
            "set A then set B",
            vec![set(70, 71), set(70, 72)],
            vec![(0, Port::Next, 1)],
        ),
        (
            "wait clears",
            vec![is(70, 71), wait(1), set(70, 73)],
            vec![(0, Port::True, 1), (1, Port::Next, 2)],
        ),
        (
            "false port is not followed",
            vec![is(70, 71), set(70, 73)],
            vec![(0, Port::False, 1)],
        ),
        (
            "same state",
            vec![is(70, 71), set(70, 71)],
            vec![(0, Port::True, 1)],
        ),
        (
            "other action clears",
            vec![is(70, 71), noop(), set(70, 73)],
            vec![(0, Port::True, 1), (1, Port::Next, 2)],
        ),
        (
            "quest.is naming a foreign state sets nothing",
            vec![is(70, 3), set(70, 73)],
            vec![(0, Port::True, 1)],
        ),
        (
            "known is per quest",
            vec![is(70, 71), set(75, 77)],
            vec![(0, Port::True, 1)],
        ),
    ] {
        assert_eq!(findings(&page(nodes, &edges)), Vec::new(), "{name}");
    }
    // A trigger does not fix the source.
    let mut files = page(vec![set(70, 73)], &[]);
    set_entry(
        &mut files,
        Trigger::QuestStateChange {
            quest: Some(id(70)),
            state: Some(id(71)),
        },
    );
    assert_eq!(findings(&files), Vec::new());
    // An unresolved quest is the inventory's.
    let diagnostics = findings(&page(vec![set(9000, 71)], &[]));
    let d = one(&diagnostics);
    assert_eq!(d.code, DiagnosticCode::DanglingReference);
    // Exactly one finding each.
    assert_move_finding(
        &page(
            vec![is(70, 71), set(70, 74), set(70, 73)],
            &[(0, Port::True, 1), (1, Port::Next, 2)],
        ),
        1,
        &format!("quest {} can never move to state {}", u(70), u(74)),
    );
    assert_move_finding(
        &page(
            vec![is(70, 71), chk(), set(70, 73)],
            &[(0, Port::True, 1), (1, Port::True, 2)],
        ),
        2,
        &format!(
            "quest {} cannot move from state {} to state {}",
            u(70),
            u(71),
            u(73)
        ),
    );
}

// ------------------------------------------- D5/D7 structural cases

fn node(n: u128, body: NodeBody) -> Node {
    Node { id: id(n), body }
}

fn next(from: u128, to: u128) -> Edge {
    Edge {
        from: id(from),
        port: Port::Next,
        to: id(to),
    }
}

/// `validate` of the fixture with D5's quests and graph 0 replaced in the
/// loaded model: `load_campaign` refuses repeated ids, `validate` does not.
fn raw_page_findings(nodes: Vec<Node>, edges: Vec<Edge>, start: Ulid) -> Vec<Diagnostic> {
    let mut files = fixture();
    with_quests(&mut files);
    set_entry(&mut files, died_placement(5));
    let mut campaign = loaded(&files);
    let Document::Triggers(triggers) = campaign.documents.get_mut(&path(TRIGGERS)).unwrap() else {
        panic!("triggers document");
    };
    let graph = &mut triggers.graphs[0];
    graph.start = start;
    graph.nodes = nodes;
    graph.edges = edges;
    validate(&campaign)
}

fn only_page_codes(diagnostics: Vec<Diagnostic>) -> Vec<Diagnostic> {
    diagnostics
        .into_iter()
        .filter(|d| {
            matches!(
                d.code,
                DiagnosticCode::QuestMoveNotAllowed | DiagnosticCode::InvalidActionCall
            )
        })
        .collect()
}

fn move_at(j: usize, message: &str) -> (DiagnosticCode, String, String) {
    (
        DiagnosticCode::QuestMoveNotAllowed,
        format!("/graphs/0/nodes/{j}/body/call/args/state"),
        message.to_string(),
    )
}

fn summary(diagnostics: &[Diagnostic]) -> Vec<(DiagnosticCode, String, String)> {
    diagnostics
        .iter()
        .map(|d| (d.code, d.pointer.clone(), d.message.clone()))
        .collect()
}

const U70: &str = "00000000000000000000000026";
const U74: &str = "0000000000000000000000002A";

/// B-5a "for each node of g" and B-4a item 1 do not depend on the start
/// resolving: a graph whose start dangles still has both judgements.
#[test]
fn page_judgements_do_not_need_a_valid_start() {
    let nodes = vec![
        node(80, set(70, 74)),
        node(
            81,
            NodeBody::Action {
                call: call("quest.set", &[("quest", object(70))]),
            },
        ),
    ];
    let all = raw_page_findings(nodes, Vec::new(), id(9000));
    // The dangling start is itself a finding, so the control is that it exists.
    assert!(all
        .iter()
        .any(|d| d.code == DiagnosticCode::DanglingReference && d.pointer == "/graphs/0/start"));
    assert_eq!(
        summary(&only_page_codes(all)),
        vec![
            move_at(0, &format!("quest {U70} can never move to state {U74}")),
            (
                DiagnosticCode::InvalidActionCall,
                "/graphs/0/nodes/1/body/call/args/state".to_string(),
                "call to quest.set is invalid: missing_argument at /args/state".to_string()
            ),
        ]
    );
}

/// Reading 1: B-4a judges the first occurrence of a node id, B-5a every
/// occurrence.
#[test]
fn duplicate_node_ids_pin_first_occurrence_for_moves_and_every_one_for_calls() {
    let run = |nodes: Vec<Node>| only_page_codes(raw_page_findings(nodes, Vec::new(), id(80)));
    // Two identical bad moves under one id: only the first is judged.
    assert_eq!(
        summary(&run(vec![node(80, set(70, 74)), node(80, set(70, 74))])),
        vec![move_at(
            0,
            &format!("quest {U70} can never move to state {U74}")
        )]
    );
    // The first occurrence is not a move: a bad move under the same id later
    // is not judged at all.
    assert_eq!(
        run(vec![node(80, wait(1)), node(80, set(70, 74))]),
        Vec::new()
    );
    // Both occurrences carry a malformed call: both are findings.
    let bad = || NodeBody::Action {
        call: call("quest.set", &[("quest", object(70))]),
    };
    let pointers: Vec<String> = run(vec![node(80, bad()), node(80, bad())])
        .iter()
        .map(|d| d.pointer.clone())
        .collect();
    assert_eq!(
        pointers,
        vec![
            "/graphs/0/nodes/0/body/call/args/state".to_string(),
            "/graphs/0/nodes/1/body/call/args/state".to_string(),
        ]
    );
    // A later occurrence is judged for its call even when the first is fine.
    let found = run(vec![node(80, set(70, 71)), node(80, bad())]);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(found[0].code, DiagnosticCode::InvalidActionCall);
    assert_eq!(found[0].pointer, "/graphs/0/nodes/1/body/call/args/state");
}

/// B-4a item 2: "stop if visited already". A cycle must end the walk; a
/// walk that does not stop never returns, so the call is bounded in time.
#[test]
fn a_cyclic_page_ends_the_walk() {
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = sender.send(raw_page_findings(
            vec![node(80, set(70, 71)), node(81, set(70, 71))],
            vec![next(80, 81), next(81, 80)],
            id(80),
        ));
    });
    let done = receiver
        .recv_timeout(std::time::Duration::from_secs(30))
        .expect("the walk did not stop on a cycle");
    assert_eq!(done, Vec::new());
}

/// B-4a item 2: "follow port p takes the first edge in authored order";
/// a second edge from the same port (itself a duplicate-port finding) is not
/// followed.
#[test]
fn the_walk_follows_the_first_edge_of_a_port() {
    // 80 sets A; its first `next` goes to 81 (A -> C, not allowed), its
    // second to 82 (A -> B, allowed).
    let all = raw_page_findings(
        vec![
            node(80, set(70, 71)),
            node(81, set(70, 73)),
            node(82, set(70, 72)),
        ],
        vec![next(80, 81), next(80, 82)],
        id(80),
    );
    assert!(all
        .iter()
        .any(|d| d.code == DiagnosticCode::DuplicateGraphPort));
    assert_eq!(
        summary(&only_page_codes(all)),
        vec![move_at(
            1,
            &format!(
                "quest {U70} cannot move from state 00000000000000000000000027 to state 00000000000000000000000029"
            )
        )]
    );
}

/// B-4a: a move node is `quest.set` only, and a fixed source comes from
/// `quest.is` only; other actions and checks carrying the same arguments are
/// no move and no source.
#[test]
fn only_quest_set_moves_and_only_quest_is_fixes_a_source() {
    let args_70_74 = [("quest", object(70)), ("state", object(74))];
    let args_70_71 = [("quest", object(70)), ("state", object(71))];
    let noop_with = |args: &[(&str, DataValue)]| NodeBody::Action {
        call: call("test.noop", args),
    };
    let chk_with = |args: &[(&str, DataValue)]| NodeBody::Check {
        call: call("test.chk", args),
    };
    // Item 1: an unrelated action naming an unreachable state is no move.
    assert_eq!(
        findings(&page(vec![noop_with(&args_70_74)], &[])),
        Vec::new()
    );
    // Item 2: an unrelated action is no move after a fixed source.
    assert_eq!(
        findings(&page(
            vec![
                is(70, 71),
                noop_with(&[("quest", object(70)), ("state", object(73))])
            ],
            &[(0, Port::True, 1)],
        )),
        Vec::new()
    );
    // Item 2: an unrelated check fixes no source.
    assert_eq!(
        findings(&page(
            vec![chk_with(&args_70_71), set(70, 73)],
            &[(0, Port::True, 1)],
        )),
        Vec::new()
    );
}

// ---------------------------------------------------------------- D7

#[test]
fn bad_page_calls_are_diagnosed() {
    let run = |body: NodeBody| {
        let mut files = fixture();
        with_quests(&mut files);
        set_graph(&mut files, Some(died_placement(5)), vec![body], &[]);
        findings(&files)
    };
    let invalid = |body: NodeBody, pointer: &str, message: &str| {
        let diagnostics = run(body);
        let d = one(&diagnostics);
        assert_eq!(d.code, DiagnosticCode::InvalidActionCall);
        assert_eq!(d.severity, Severity::Error);
        assert_eq!(d.file.as_ref().unwrap().as_str(), TRIGGERS);
        assert_eq!(d.pointer, format!("/graphs/0/nodes/0/body/call{pointer}"));
        assert_eq!(d.message, message);
        assert_eq!(
            d.suggested_fix.as_deref(),
            Some("call quest.set and quest.is as declared: object ids for quest and state")
        );
    };
    let action = |c: ActionCall| NodeBody::Action { call: c };
    let check = |c: ActionCall| NodeBody::Check { call: c };
    let valid_args = [("quest", object(70)), ("state", object(71))];

    invalid(
        action(call("quest.set", &[("quest", object(70))])),
        "/args/state",
        "call to quest.set is invalid: missing_argument at /args/state",
    );
    invalid(
        action(call(
            "quest.set",
            &[
                ("quest", DataValue::Text("x".into())),
                ("state", object(71)),
            ],
        )),
        "/args/quest",
        "call to quest.set is invalid: type_mismatch at /args/quest",
    );
    invalid(
        action(call(
            "quest.set",
            &[
                ("quest", object(70)),
                ("state", object(71)),
                ("x", DataValue::Bool(true)),
            ],
        )),
        "/args/x",
        "call to quest.set is invalid: extra_argument at /args/x",
    );
    invalid(
        check(call("quest.set", &valid_args)),
        "/action_id",
        "call to quest.set is invalid: unknown_action at /action_id",
    );
    invalid(
        action(call("quest.is", &valid_args)),
        "/action_id",
        "call to quest.is is invalid: unknown_action at /action_id",
    );
    // Controls.
    for body in [
        action(call("quest.set", &valid_args)),
        check(call("quest.is", &valid_args)),
        action(call("test.many", &[])),
        check(call("test.no", &[])),
    ] {
        assert_eq!(run(body.clone()), Vec::new(), "{body:?}");
    }
}

// ---------------------------------------------------------------- D8

#[test]
fn signature_error_spellings_are_public() {
    let cases = [
        (SignatureErrorCode::Malformed, "malformed"),
        (
            SignatureErrorCode::UnsupportedVersion,
            "unsupported_version",
        ),
        (SignatureErrorCode::InvalidIdentifier, "invalid_identifier"),
        (SignatureErrorCode::DuplicateAction, "duplicate_action"),
        (
            SignatureErrorCode::DuplicateParameter,
            "duplicate_parameter",
        ),
        (SignatureErrorCode::RevisionMismatch, "revision_mismatch"),
        (SignatureErrorCode::BundleMismatch, "bundle_mismatch"),
        (SignatureErrorCode::UnknownAction, "unknown_action"),
        (SignatureErrorCode::MissingArgument, "missing_argument"),
        (SignatureErrorCode::ExtraArgument, "extra_argument"),
        (
            SignatureErrorCode::TypeMismatch {
                expected: ValueType::Bool,
                actual: ValueType::Text,
            },
            "type_mismatch",
        ),
        (
            SignatureErrorCode::LimitExceeded {
                kind: SignatureLimit::Actions,
                limit: 3,
            },
            "limit_exceeded",
        ),
    ];
    for (code, spelling) in cases {
        assert_eq!(code.as_str(), spelling);
        let error = SignatureError {
            code,
            pointer: "/args/x".into(),
        };
        assert_eq!(error.to_string(), format!("{spelling} at /args/x"));
        let root = SignatureError {
            code: error.code.clone(),
            pointer: String::new(),
        };
        assert_eq!(root.to_string(), format!("{spelling} at /"));
    }
}
