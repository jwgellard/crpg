#![forbid(unsafe_code)]
//! Two-keys contract tests for T053a (`crpg-data` event-page IR), written
//! blind from `tasks/T053.md`: §Interface "T053a", §Behaviour "T053a"
//! (B-1a..B-5a), §Errors and §Tests "T053a" (D1..D8). Every test names its
//! D-n item and cites the Behaviour items it covers. ULID texts in expected
//! messages are hand-written literals, never computed from the running code.

mod support;

use crpg_core::Ulid;
use crpg_data::*;
use serde_json::{json, Value};
use std::collections::BTreeMap;

// The contract's ULID texts (notation `<u(n)>`).
const U70: &str = "00000000000000000000000026"; // quest Q
const U71: &str = "00000000000000000000000027"; // state A (entry)
const U72: &str = "00000000000000000000000028"; // state B
const U73: &str = "00000000000000000000000029"; // state C (terminal)
const U74: &str = "0000000000000000000000002A"; // state X (unreachable)
const U3: &str = "00000000000000000000000003"; // the fixture area id
const U9000: &str = "000000000000000000000008S8"; // a dangling reference

fn repo_root() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
}

fn engine() -> semver::Version {
    "0.1.0".parse().unwrap()
}
fn path(s: &str) -> SourcePath {
    s.parse().unwrap()
}
fn id(n: u128) -> Ulid {
    Ulid::from_u128(n)
}

fn obj_ref(n: u128) -> DataValue {
    DataValue::ObjectRef(id(n))
}

fn set_call(q: u128, s: u128) -> ActionCall {
    ActionCall {
        action_id: "quest.set".into(),
        args: BTreeMap::from([
            ("quest".to_string(), obj_ref(q)),
            ("state".to_string(), obj_ref(s)),
        ]),
    }
}

fn is_call(q: u128, s: u128) -> ActionCall {
    ActionCall {
        action_id: "quest.is".into(),
        args: BTreeMap::from([
            ("quest".to_string(), obj_ref(q)),
            ("state".to_string(), obj_ref(s)),
        ]),
    }
}

fn action_node(n: u128, call: ActionCall) -> Node {
    Node {
        id: id(n),
        body: NodeBody::Action { call },
    }
}

fn check_node(n: u128, call: ActionCall) -> Node {
    Node {
        id: id(n),
        body: NodeBody::Check { call },
    }
}

fn wait_node(n: u128, ticks: u64) -> Node {
    Node {
        id: id(n),
        body: NodeBody::Wait { ticks },
    }
}

fn edge(from: u128, port: Port, to: u128) -> Edge {
    Edge {
        from: id(from),
        port,
        to: id(to),
    }
}

fn death_placement(p: u128) -> Trigger {
    Trigger::Death {
        subject: Some(Subject::Placement { target: id(p) }),
    }
}

// ----------------------------------------------------------------- D1

/// A minimal `crpg.graph/1` document with the given entry and one `wait` node.
fn graph_doc(entry: Trigger) -> Document {
    Document::Graph(EventGraph {
        id: id(6),
        slug: "on-enter".into(),
        name: "fixture.on-enter".into(),
        note: None,
        entry,
        start: id(7),
        nodes: vec![wait_node(7, 1)],
        edges: Vec::new(),
        locals: Vec::new(),
    })
}

/// Write, read and re-write a document; return the first write's bytes.
fn round_trip_bytes(doc: &Document) -> Vec<u8> {
    let bytes = write_document(doc).unwrap();
    let back = read_document(&bytes).unwrap();
    assert_eq!(&back, doc);
    assert_eq!(write_document(&back).unwrap(), bytes);
    bytes
}

/// D1 (B-1a): the `Death` subject wire forms. The bare `{"kind":"death"}`
/// decodes to `subject: None` and re-encodes byte-identically (no `subject`
/// key); `{"kind":"death","subject":{"kind":"any"}}` and `"subject": null`
/// decode distinctly; the two values are not equal. Every subject spelling
/// round-trips, and unknown keys / wrong shapes / missing members are refused.
#[test]
fn death_subject_wire_forms() {
    use serde_json::Value::Null;

    let bare: Trigger = serde_json::from_value(json!({"kind": "death"})).unwrap();
    assert_eq!(bare, Trigger::Death { subject: None });

    let any: Trigger =
        serde_json::from_value(json!({"kind": "death", "subject": {"kind": "any"}})).unwrap();
    assert_eq!(
        any,
        Trigger::Death {
            subject: Some(Subject::Any)
        }
    );

    let null_subject: Trigger =
        serde_json::from_value(json!({"kind": "death", "subject": Null})).unwrap();
    assert_eq!(null_subject, Trigger::Death { subject: None });

    // The two spellings are different values.
    assert_ne!(
        Trigger::Death { subject: None },
        Trigger::Death {
            subject: Some(Subject::Any)
        }
    );

    // Re-encode: the bare form stays byte-identical inside a graph document.
    let bytes = round_trip_bytes(&graph_doc(Trigger::Death { subject: None }));
    let value: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(value["entry"], json!({"kind": "death"}));

    let any_bytes = round_trip_bytes(&graph_doc(Trigger::Death {
        subject: Some(Subject::Any),
    }));
    let any_value: Value = serde_json::from_slice(&any_bytes).unwrap();
    assert_eq!(
        any_value["entry"],
        json!({"kind": "death", "subject": {"kind": "any"}})
    );

    // Each subject spelling round-trips through `Subject`.
    let subjects = [
        json!({"kind": "placement", "target": U71}),
        json!({"kind": "prefab", "target": U71}),
        json!({"kind": "tag", "tag": "wolfpack"}),
        json!({"kind": "any"}),
    ];
    for wire in &subjects {
        let subject: Subject = serde_json::from_value(wire.clone()).unwrap();
        assert_eq!(serde_json::to_value(&subject).unwrap(), *wire);
    }
    let placement: Subject =
        serde_json::from_value(json!({"kind": "placement", "target": U71})).unwrap();
    assert_eq!(placement, Subject::Placement { target: id(71) });
    let prefab: Subject = serde_json::from_value(json!({"kind": "prefab", "target": U71})).unwrap();
    assert_eq!(prefab, Subject::Prefab { target: id(71) });
    let tag: Subject = serde_json::from_value(json!({"kind": "tag", "tag": "wolfpack"})).unwrap();
    assert_eq!(
        tag,
        Subject::Tag {
            tag: "wolfpack".into()
        }
    );
    assert_eq!(
        serde_json::from_value::<Subject>(json!({"kind": "any"})).unwrap(),
        Subject::Any
    );

    // Refusals: unknown key on the trigger, wrong-shape subject, unknown
    // subject kind, an extra member on `any`, and a missing member.
    for bad in [
        json!({"kind": "death", "x": 1}),
        json!({"kind": "death", "subject": {"kind": "placement", "target": U71, "x": 1}}),
        json!({"kind": "death", "subject": {"kind": "placement", "id": U71}}),
        json!({"kind": "death", "subject": {"kind": "crowd"}}),
        json!({"kind": "death", "subject": {"kind": "any", "target": U71}}),
        json!({"kind": "death", "subject": {"kind": "placement"}}),
        json!({"kind": "death", "subject": {"kind": "prefab"}}),
        json!({"kind": "death", "subject": {"kind": "tag"}}),
    ] {
        let refused = serde_json::from_value::<Trigger>(bad.clone()).is_err();
        assert!(refused, "should refuse {bad}");
    }
}

/// D1 (B-1a): the `QuestStateChange` fields. The bare form decodes with both
/// fields `None`; `quest` and `state` independently present or absent; both
/// present round-trips; unknown keys are refused.
#[test]
fn quest_state_change_wire_forms() {
    let bare: Trigger = serde_json::from_value(json!({"kind": "quest_state_change"})).unwrap();
    assert_eq!(
        bare,
        Trigger::QuestStateChange {
            quest: None,
            state: None
        }
    );

    let quest_only: Trigger = serde_json::from_value(json!({
        "kind": "quest_state_change",
        "quest": U70
    }))
    .unwrap();
    assert_eq!(
        quest_only,
        Trigger::QuestStateChange {
            quest: Some(id(70)),
            state: None
        }
    );

    let state_only: Trigger = serde_json::from_value(json!({
        "kind": "quest_state_change",
        "state": U71
    }))
    .unwrap();
    assert_eq!(
        state_only,
        Trigger::QuestStateChange {
            quest: None,
            state: Some(id(71))
        }
    );

    let both: Trigger = serde_json::from_value(json!({
        "kind": "quest_state_change",
        "quest": U70,
        "state": U71
    }))
    .unwrap();
    assert_eq!(
        both,
        Trigger::QuestStateChange {
            quest: Some(id(70)),
            state: Some(id(71))
        }
    );

    // `None` encodes as absent.
    assert_eq!(
        serde_json::to_value(&Trigger::QuestStateChange {
            quest: None,
            state: None
        })
        .unwrap(),
        json!({"kind": "quest_state_change"})
    );
    assert_eq!(
        serde_json::to_value(&Trigger::QuestStateChange {
            quest: Some(id(70)),
            state: None
        })
        .unwrap(),
        json!({"kind": "quest_state_change", "quest": U70})
    );

    // Round-trip through a document.
    for entry in [
        Trigger::QuestStateChange {
            quest: None,
            state: None,
        },
        Trigger::QuestStateChange {
            quest: Some(id(70)),
            state: None,
        },
        Trigger::QuestStateChange {
            quest: None,
            state: Some(id(71)),
        },
        Trigger::QuestStateChange {
            quest: Some(id(70)),
            state: Some(id(71)),
        },
    ] {
        round_trip_bytes(&graph_doc(entry));
    }

    for bad in [
        json!({"kind": "quest_state_change", "x": 1}),
        json!({"kind": "quest_state_change", "quest": U70, "x": 1}),
        json!({"kind": "quest_state_change", "state": U71, "x": 1}),
    ] {
        let refused = serde_json::from_value::<Trigger>(bad.clone()).is_err();
        assert!(refused, "should refuse {bad}");
    }
}

/// D1 (B-1a): the `check` node body decodes from `{"kind":"check","call":{…}}`
/// and refuses a missing `call` and unknown keys.
#[test]
fn check_node_wire_form() {
    let check: NodeBody = serde_json::from_value(json!({
        "kind": "check",
        "call": {"action_id": "quest.is", "args": {}}
    }))
    .unwrap();
    assert_eq!(
        check,
        NodeBody::Check {
            call: ActionCall {
                action_id: "quest.is".into(),
                args: BTreeMap::new(),
            }
        }
    );
    assert_eq!(
        serde_json::to_value(&check).unwrap(),
        json!({"kind": "check", "call": {"action_id": "quest.is", "args": {}}})
    );

    for bad in [
        json!({"kind": "check"}),
        json!({"kind": "check", "call": {"action_id": "quest.is", "args": {}}, "x": 1}),
    ] {
        let refused = serde_json::from_value::<NodeBody>(bad.clone()).is_err();
        assert!(refused, "should refuse {bad}");
    }
}

// ----------------------------------------------------------------- D4

/// D4 (B-3a): the page vocabulary is exactly `quest.set` / `quest.is`, each
/// with `(quest, state)` object-ref parameters, both required, and both sets
/// build a store.
#[test]
fn page_vocabulary_is_exact() {
    assert_eq!(QUEST_SET, "quest.set");
    assert_eq!(QUEST_IS, "quest.is");

    let param = |name: &str| ActionParameter {
        name: name.to_string(),
        value_type: ValueType::ObjectRef,
        required: true,
    };
    let expected = |action_id: &str| ActionSignature {
        action_id: action_id.to_string(),
        parameters: vec![param("quest"), param("state")],
    };

    assert_eq!(page_actions(), vec![expected("quest.set")]);
    assert_eq!(page_checks(), vec![expected("quest.is")]);

    let actions = ActionSignatureStore::new(Ulid::NIL, page_actions()).expect("actions store");
    let checks = ActionSignatureStore::new(Ulid::NIL, page_checks()).expect("checks store");
    assert_eq!(actions.len(), 1);
    assert_eq!(checks.len(), 1);
    assert_eq!(
        actions.get("quest.set").map(|s| &s.action_id),
        Some(&"quest.set".to_string())
    );
    assert_eq!(
        checks.get("quest.is").map(|s| &s.action_id),
        Some(&"quest.is".to_string())
    );
}

// ----------------------------------------------------------------- D5

fn transition(target: u128) -> QuestTransition {
    QuestTransition {
        target: id(target),
        note: None,
    }
}

fn quest_state(n: u128, terminal: bool, transitions: Vec<QuestTransition>) -> QuestState {
    QuestState {
        id: id(n),
        name: "fixture.creature".into(),
        terminal,
        on_enter: Vec::new(),
        transitions,
    }
}

/// D5's quest: `Q = u(70)`, entry `A = u(71)`; states A→B, B→C, C terminal,
/// X (u(74)) unreachable.
fn quest_q() -> Document {
    Document::Quest(Quest {
        id: id(70),
        slug: "q".into(),
        name: "fixture.creature".into(),
        note: None,
        entry: id(71),
        states: vec![
            quest_state(71, false, vec![transition(72)]),
            quest_state(72, false, vec![transition(73)]),
            quest_state(73, true, Vec::new()),
            quest_state(74, true, Vec::new()),
        ],
    })
}

/// A loaded fixture campaign with D5's quest added and graph 0 replaced.
fn campaign_with_graph(
    nodes: Vec<Node>,
    edges: Vec<Edge>,
    start: u128,
    entry: Trigger,
) -> LoadedCampaign {
    let mut campaign = load_campaign(&support::fixture_files(), &engine()).unwrap();
    campaign.documents.insert(path("quests/q.json"), quest_q());
    let Document::Triggers(triggers) = campaign
        .documents
        .get_mut(&path("areas/start/triggers.json"))
        .unwrap()
    else {
        panic!("triggers document");
    };
    triggers.graphs[0] = EventGraph {
        id: id(6),
        slug: "on-enter".into(),
        name: "fixture.on-enter".into(),
        note: None,
        entry,
        start: id(start),
        nodes,
        edges,
        locals: Vec::new(),
    };
    campaign
}

fn quest_move_finding(j: usize, message: &str) -> Diagnostic {
    Diagnostic {
        file: Some(path("areas/start/triggers.json")),
        pointer: format!("/graphs/0/nodes/{j}/body/call/args/state"),
        severity: Severity::Error,
        code: DiagnosticCode::QuestMoveNotAllowed,
        message: message.to_string(),
        suggested_fix: Some(
            "add the move to the quest or set a state the quest can move to".to_string(),
        ),
    }
}

const MOVE_FIX: &str = "add the move to the quest or set a state the quest can move to";

/// D5 (B-4a): `quest_move_not_allowed` for a move the quest refuses, silence
/// for a move it allows, and no judgement for an unresolved quest.
#[test]
fn quest_moves_in_pages_are_checked() {
    let entry = death_placement(5);

    // Controls: a move the quest allows (from entry, and reachable).
    let findings = validate(&campaign_with_graph(
        vec![action_node(80, set_call(70, 71))],
        Vec::new(),
        80,
        entry.clone(),
    ));
    assert_eq!(findings, Vec::new(), "set(Q,A) from entry is allowed");

    // set(Q,C): C is reachable (B -> C), so no "can never move".
    let findings = validate(&campaign_with_graph(
        vec![action_node(80, set_call(70, 73))],
        Vec::new(),
        80,
        entry.clone(),
    ));
    assert_eq!(findings, Vec::new(), "set(Q,C) is reachable from B");

    // set(Q,X): X has no moves into it.
    let findings = validate(&campaign_with_graph(
        vec![action_node(80, set_call(70, 74))],
        Vec::new(),
        80,
        entry.clone(),
    ));
    assert_eq!(
        findings,
        vec![quest_move_finding(
            0,
            &format!("quest {U70} can never move to state {U74}")
        )]
    );

    // set(Q,u(3)): u(3) is not a state of Q.
    let findings = validate(&campaign_with_graph(
        vec![action_node(80, set_call(70, 3))],
        Vec::new(),
        80,
        entry.clone(),
    ));
    assert_eq!(
        findings,
        vec![quest_move_finding(
            0,
            &format!("state {U3} is not a state of quest {U70}")
        )]
    );

    // is(Q,A) ->t set(Q,C): the check fixes the source to A; A cannot move to C.
    let findings = validate(&campaign_with_graph(
        vec![
            check_node(80, is_call(70, 71)),
            action_node(81, set_call(70, 73)),
        ],
        vec![edge(80, Port::True, 81)],
        80,
        entry.clone(),
    ));
    assert_eq!(
        findings,
        vec![quest_move_finding(
            1,
            &format!("quest {U70} cannot move from state {U71} to state {U73}")
        )]
    );

    // set(Q,B) ->n set(Q,A): B cannot move to A.
    let findings = validate(&campaign_with_graph(
        vec![
            action_node(80, set_call(70, 72)),
            action_node(81, set_call(70, 71)),
        ],
        vec![edge(80, Port::Next, 81)],
        80,
        entry.clone(),
    ));
    assert_eq!(
        findings,
        vec![quest_move_finding(
            1,
            &format!("quest {U70} cannot move from state {U72} to state {U71}")
        )]
    );

    // Controls, each clean.
    let clean_cases: Vec<(Vec<Node>, Vec<Edge>)> = vec![
        // is(Q,B) ->t set(Q,C): B -> C is allowed.
        (
            vec![
                check_node(80, is_call(70, 72)),
                action_node(81, set_call(70, 73)),
            ],
            vec![edge(80, Port::True, 81)],
        ),
        // set(Q,A) ->n set(Q,B): A -> B is allowed.
        (
            vec![
                action_node(80, set_call(70, 71)),
                action_node(81, set_call(70, 72)),
            ],
            vec![edge(80, Port::Next, 81)],
        ),
        // is(Q,A) ->t wait ->n set(Q,C): the wait clears `known`.
        (
            vec![
                check_node(80, is_call(70, 71)),
                wait_node(81, 1),
                action_node(82, set_call(70, 73)),
            ],
            vec![edge(80, Port::True, 81), edge(81, Port::Next, 82)],
        ),
        // is(Q,A) ->f set(Q,C): the walk follows `true`, which is absent.
        (
            vec![
                check_node(80, is_call(70, 71)),
                action_node(81, set_call(70, 73)),
            ],
            vec![edge(80, Port::False, 81)],
        ),
        // is(Q,A) ->t set(Q,A): f == s, no finding.
        (
            vec![
                check_node(80, is_call(70, 71)),
                action_node(81, set_call(70, 71)),
            ],
            vec![edge(80, Port::True, 81)],
        ),
    ];
    for (nodes, edges) in clean_cases {
        let findings = validate(&campaign_with_graph(nodes, edges, 80, entry.clone()));
        assert_eq!(findings, Vec::new(), "control should be clean");
    }

    // A QuestStateChange trigger does not fix the source: set(Q,C) stays clean.
    let findings = validate(&campaign_with_graph(
        vec![action_node(80, set_call(70, 73))],
        Vec::new(),
        80,
        Trigger::QuestStateChange {
            quest: Some(id(70)),
            state: Some(id(71)),
        },
    ));
    assert_eq!(findings, Vec::new(), "a trigger never fixes the source");

    // set(u(9000), A): an unresolved quest gets no judgement here; only the
    // inventory's dangling reference.
    let findings = validate(&campaign_with_graph(
        vec![action_node(80, set_call(9000, 71))],
        Vec::new(),
        80,
        entry,
    ));
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].code, DiagnosticCode::DanglingReference);
    assert_eq!(
        findings[0].pointer,
        "/graphs/0/nodes/0/body/call/args/quest/value"
    );
    assert_eq!(
        findings[0].message,
        format!("dangling object reference to {U9000}")
    );
    assert!(findings
        .iter()
        .all(|d| d.code != DiagnosticCode::QuestMoveNotAllowed));
}

/// D5 (B-4a): the suggested fix text is pinned.
#[test]
fn quest_move_suggested_fix() {
    let findings = validate(&campaign_with_graph(
        vec![action_node(80, set_call(70, 74))],
        Vec::new(),
        80,
        death_placement(5),
    ));
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].suggested_fix.as_deref(), Some(MOVE_FIX));
}

// ----------------------------------------------------------------- D7

fn invalid_call_finding(j: usize, suffix: &str, message: &str) -> Diagnostic {
    Diagnostic {
        file: Some(path("areas/start/triggers.json")),
        pointer: format!("/graphs/0/nodes/{j}/body/call{suffix}"),
        severity: Severity::Error,
        code: DiagnosticCode::InvalidActionCall,
        message: message.to_string(),
        suggested_fix: Some(
            "call quest.set and quest.is as declared: object ids for quest and state".to_string(),
        ),
    }
}

/// D7 (B-5a): `invalid_action_call` for a malformed `quest.set`/`quest.is`
/// call — the call-shape check only, not a move judgement.
#[test]
fn bad_page_calls_are_diagnosed() {
    let entry = death_placement(5);

    // action quest.set with only `quest`: missing `state`.
    let findings = validate(&campaign_with_graph(
        vec![action_node(
            80,
            ActionCall {
                action_id: "quest.set".into(),
                args: BTreeMap::from([("quest".to_string(), obj_ref(70))]),
            },
        )],
        Vec::new(),
        80,
        entry.clone(),
    ));
    assert_eq!(
        findings,
        vec![invalid_call_finding(
            0,
            "/args/state",
            "call to quest.set is invalid: missing_argument at /args/state"
        )]
    );

    // quest.set with a text quest: type mismatch at /args/quest.
    let findings = validate(&campaign_with_graph(
        vec![action_node(
            80,
            ActionCall {
                action_id: "quest.set".into(),
                args: BTreeMap::from([
                    ("quest".to_string(), DataValue::Text("x".to_string())),
                    ("state".to_string(), obj_ref(71)),
                ]),
            },
        )],
        Vec::new(),
        80,
        entry.clone(),
    ));
    assert_eq!(
        findings,
        vec![invalid_call_finding(
            0,
            "/args/quest",
            "call to quest.set is invalid: type_mismatch at /args/quest"
        )]
    );

    // quest.set with an extra argument: extra_argument at /args/x.
    let findings = validate(&campaign_with_graph(
        vec![action_node(
            80,
            ActionCall {
                action_id: "quest.set".into(),
                args: BTreeMap::from([
                    ("quest".to_string(), obj_ref(70)),
                    ("state".to_string(), obj_ref(71)),
                    ("x".to_string(), DataValue::Bool(true)),
                ]),
            },
        )],
        Vec::new(),
        80,
        entry.clone(),
    ));
    assert_eq!(
        findings,
        vec![invalid_call_finding(
            0,
            "/args/x",
            "call to quest.set is invalid: extra_argument at /args/x"
        )]
    );

    // a `check` calling quest.set: unknown_action at /action_id.
    let findings = validate(&campaign_with_graph(
        vec![check_node(80, set_call(70, 71))],
        Vec::new(),
        80,
        entry.clone(),
    ));
    assert_eq!(
        findings,
        vec![invalid_call_finding(
            0,
            "/action_id",
            "call to quest.set is invalid: unknown_action at /action_id"
        )]
    );

    // an `action` calling quest.is: unknown_action at /action_id.
    let findings = validate(&campaign_with_graph(
        vec![action_node(80, is_call(70, 71))],
        Vec::new(),
        80,
        entry.clone(),
    ));
    assert_eq!(
        findings,
        vec![invalid_call_finding(
            0,
            "/action_id",
            "call to quest.is is invalid: unknown_action at /action_id"
        )]
    );

    // Controls: valid calls are clean.
    let clean_cases: Vec<(Vec<Node>, Vec<Edge>)> = vec![
        (vec![action_node(80, set_call(70, 71))], Vec::new()),
        (vec![check_node(80, is_call(70, 71))], Vec::new()),
        (
            vec![action_node(
                80,
                ActionCall {
                    action_id: "test.many".into(),
                    args: BTreeMap::new(),
                },
            )],
            Vec::new(),
        ),
        (
            vec![check_node(
                80,
                ActionCall {
                    action_id: "test.no".into(),
                    args: BTreeMap::new(),
                },
            )],
            Vec::new(),
        ),
    ];
    for (nodes, edges) in clean_cases {
        let findings = validate(&campaign_with_graph(nodes, edges, 80, entry.clone()));
        assert_eq!(findings, Vec::new(), "control should be clean");
    }

    // B-5a and B-4a are independent: one node can carry both a move judgement
    // and a call-shape finding.
    let findings = validate(&campaign_with_graph(
        vec![action_node(
            80,
            ActionCall {
                action_id: "quest.set".into(),
                args: BTreeMap::from([
                    ("quest".to_string(), obj_ref(70)),
                    ("state".to_string(), obj_ref(74)),
                    ("x".to_string(), DataValue::Bool(true)),
                ]),
            },
        )],
        Vec::new(),
        80,
        entry.clone(),
    ));
    let codes: Vec<DiagnosticCode> = findings.iter().map(|d| d.code).collect();
    assert!(codes.contains(&DiagnosticCode::QuestMoveNotAllowed));
    assert!(codes.contains(&DiagnosticCode::InvalidActionCall));
    assert_eq!(findings.len(), 2);
}

/// D7 (B-5a): the suggested fix text is pinned.
#[test]
fn invalid_call_suggested_fix() {
    let findings = validate(&campaign_with_graph(
        vec![action_node(
            80,
            ActionCall {
                action_id: "quest.set".into(),
                args: BTreeMap::from([("quest".to_string(), obj_ref(70))]),
            },
        )],
        Vec::new(),
        80,
        death_placement(5),
    ));
    assert_eq!(findings.len(), 1);
    assert_eq!(
        findings[0].suggested_fix.as_deref(),
        Some("call quest.set and quest.is as declared: object ids for quest and state")
    );
}

// ----------------------------------------------------------------- B-2a

/// B-2a: `Any` and `Tag` subjects record nothing; a `Placement` subject is a
/// reference and a dangling one is reported.
#[test]
fn any_and_tag_subjects_record_nothing() {
    for subject in [
        Subject::Any,
        Subject::Tag {
            tag: "wolfpack".into(),
        },
    ] {
        let findings = validate(&campaign_with_graph(
            vec![wait_node(7, 1)],
            Vec::new(),
            7,
            Trigger::Death {
                subject: Some(subject),
            },
        ));
        assert_eq!(findings, Vec::new(), "an any/tag subject adds no reference");
    }

    // A placement subject that does not resolve is a dangling reference.
    let findings = validate(&campaign_with_graph(
        vec![wait_node(7, 1)],
        Vec::new(),
        7,
        Trigger::Death {
            subject: Some(Subject::Placement { target: id(99) }),
        },
    ));
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].code, DiagnosticCode::DanglingReference);
    assert_eq!(findings[0].pointer, "/graphs/0/entry/subject/target");
}

// ----------------------------------------------------------------- D6

/// D6 (B-2a): the generated `graph.schema.json` and `triggers.schema.json`
/// carry `x-ref-kinds` on the subject targets and the trigger quest/state, and
/// nothing on the tag subject's `tag` or the `any` variant.
#[test]
fn schema_annotations_are_present() {
    let schemas = generated_schemas().expect("schemas generate");

    for file in ["graph.schema.json", "triggers.schema.json"] {
        let root: Value = serde_json::from_slice(&schemas[file]).unwrap();

        let target_members = |pointer: &str| -> Value {
            let node = root
                .pointer(pointer)
                .unwrap_or_else(|| panic!("{file}{pointer}"));
            let object = node.as_object().expect("object");
            Value::Object(
                object
                    .iter()
                    .filter(|(k, _)| k.starts_with("x-"))
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect(),
            )
        };

        assert_eq!(
            target_members("/$defs/Subject/oneOf/0/properties/target"),
            json!({"x-ref-kinds": ["placement"]}),
            "{file} placement subject"
        );
        assert_eq!(
            target_members("/$defs/Subject/oneOf/1/properties/target"),
            json!({"x-ref-kinds": ["creature", "item", "prop"]}),
            "{file} prefab subject"
        );
        assert_eq!(
            target_members("/$defs/Subject/oneOf/2/properties/tag"),
            json!({}),
            "{file} tag subject has no keyword"
        );
        assert_eq!(
            target_members("/$defs/Trigger/oneOf/4/properties/quest"),
            json!({"x-ref-kinds": ["quest"]}),
            "{file} trigger quest"
        );
        assert_eq!(
            target_members("/$defs/Trigger/oneOf/4/properties/state"),
            json!({"x-ref-kinds": ["quest_state"]}),
            "{file} trigger state"
        );

        // The `any` variant has no `target` property.
        let any_branch = root
            .pointer("/$defs/Subject/oneOf/3")
            .unwrap_or_else(|| panic!("{file} any branch"));
        let properties = any_branch.get("properties").and_then(Value::as_object);
        assert!(
            properties
                .map(|p| !p.contains_key("target"))
                .unwrap_or(true),
            "{file} any variant has no target"
        );

        // The committed golden equals what generation produces: no drift, so
        // no schema byte moved other than these annotations.
        let checked_in = std::fs::read(repo_root().join("schemas").join(file)).unwrap();
        assert_eq!(&schemas[file], &checked_in, "{file} has not drifted");
    }
}

// ----------------------------------------------------------------- D8

/// D8 (Reading 20): the twelve `SignatureErrorCode` spellings are public and
/// exact, and a `SignatureError`'s `Display` is `<code> at <pointer>`.
#[test]
fn signature_error_spellings_are_public() {
    let spellings: [(SignatureErrorCode, &str); 12] = [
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
                expected: ValueType::Text,
                actual: ValueType::Unsigned,
            },
            "type_mismatch",
        ),
        (
            SignatureErrorCode::LimitExceeded {
                kind: SignatureLimit::Actions,
                limit: 1,
            },
            "limit_exceeded",
        ),
    ];
    for (code, spelling) in spellings {
        assert_eq!(code.as_str(), spelling);
        let error = SignatureError {
            code,
            pointer: String::new(),
        };
        assert_eq!(error.to_string(), format!("{spelling} at /"));
        assert!(error.to_string().starts_with(&format!("{spelling} at ")));
    }

    // A pointer renders literally.
    let error = SignatureError {
        code: SignatureErrorCode::MissingArgument,
        pointer: "/args/state".to_string(),
    };
    assert_eq!(error.to_string(), "missing_argument at /args/state");
}
