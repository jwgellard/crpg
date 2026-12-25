#![forbid(unsafe_code)]
//! Independent contract tests for T189a (`crpg.actions/1`), written from
//! `tasks/T189.md` Behaviour B-1..B-5, Errors and Tests A1..A8 alone.

mod support;

use crpg_core::Ulid;
use crpg_data::{
    campaign_document_path, generated_schemas, load_campaign, migrate_document, read_document,
    schema_versions, validate, validate_runnable, write_document, ActionCall, ActionParameter,
    ActionSignature, ActionsDocument, DataError, Diagnostic, DiagnosticCode, Document, EventGraph,
    LoadedCampaign, Node, NodeBody, OperationSignature, OperationTarget, Severity, SourcePath,
    Subject, Trigger, TriggerDeclaration, TriggersDocument, ValueType,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const D_TEXT: &str = r#"{"schema": "crpg.actions/1", "namespace": "mygame",
 "actions": [{"action_id": "mygame.open_door", "parameters": [{"name": "door", "value_type": "object_ref", "required": true}]}],
 "checks": [{"action_id": "mygame.is_open", "parameters": []}],
 "operations": [{"action_id": "mygame.pick_lock", "target": "required", "parameters": []}],
 "triggers": [{"trigger_id": "mygame.lever_pulled"}]}"#;

fn id(n: u128) -> Ulid {
    Ulid::from_u128(n)
}

fn path(text: &str) -> SourcePath {
    text.parse().unwrap()
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

fn engine() -> semver::Version {
    "0.1.0".parse().unwrap()
}

fn dir_files(relative: &str) -> BTreeMap<SourcePath, Vec<u8>> {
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
    let root = repo_root().join(relative);
    let mut files = BTreeMap::new();
    walk(&root, &root, &mut files);
    files
}

fn load_dir(relative: &str) -> LoadedCampaign {
    load_campaign(&dir_files(relative), &engine()).expect("campaign loads")
}

fn fixture_a() -> LoadedCampaign {
    load_campaign(&support::fixture_files(), &engine()).expect("fixture A loads")
}

fn fixture_b() -> LoadedCampaign {
    load_dir("campaigns/fixtures/combat_basic")
}

fn d() -> Value {
    serde_json::from_str(D_TEXT).unwrap()
}

fn read(value: &Value) -> Result<Document, DataError> {
    read_document(&serde_json::to_vec(value).unwrap())
}

fn malformed(value: &Value) -> String {
    match read(value) {
        Err(DataError::Malformed { message, .. }) => message,
        other => panic!("expected Malformed, got {other:?}"),
    }
}

fn accepted(value: &Value, what: &str) {
    if let Err(error) = read(value) {
        panic!("{what} should be accepted, got {error:?}");
    }
}

fn ns_grammar(ns: &str) -> String {
    format!("actions namespace {ns:?} must be 1-32 bytes of a-z, 0-9 and _ starting with a-z")
}

fn ns_engine(ns: &str) -> String {
    format!("actions namespace {ns:?} is an engine namespace")
}

fn id_grammar(id: &str) -> String {
    format!("declared id {id:?} is not <namespace>.<name> as A1.1 requires")
}

fn id_wrong_ns(id: &str, ns: &str) -> String {
    format!("declared id {id:?} is not in namespace {ns:?}")
}

fn appears_twice(id: &str) -> String {
    format!("declared id {id:?} appears twice")
}

fn action_entry(action_id: &str) -> Value {
    json!({"action_id": action_id, "parameters": []})
}

fn check_entry(action_id: &str) -> Value {
    json!({"action_id": action_id, "parameters": []})
}

fn operation_entry(action_id: &str) -> Value {
    json!({"action_id": action_id, "target": "none", "parameters": []})
}

fn trigger_entry(trigger_id: &str) -> Value {
    json!({"trigger_id": trigger_id})
}

fn parameter(name: &str, value_type: &str, required: bool) -> Value {
    json!({"name": name, "value_type": value_type, "required": required})
}

fn with_namespace(ns: &str) -> Value {
    let mut value = d();
    value["namespace"] = json!(ns);
    value["actions"][0]["action_id"] = json!(format!("{ns}.open_door"));
    value["checks"][0]["action_id"] = json!(format!("{ns}.is_open"));
    value["operations"][0]["action_id"] = json!(format!("{ns}.pick_lock"));
    value["triggers"][0]["trigger_id"] = json!(format!("{ns}.lever_pulled"));
    value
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

fn add_triggers(loaded: &mut LoadedCampaign, graphs: Vec<EventGraph>) {
    loaded.documents.insert(
        path("areas/start/triggers.json"),
        Document::Triggers(TriggersDocument {
            area: id(13),
            graphs,
            note: None,
        }),
    );
}

fn add_actions(loaded: &mut LoadedCampaign, file: &str, value: &Value) {
    let doc = read_document(&serde_json::to_vec(value).unwrap()).expect("actions document reads");
    loaded.documents.insert(path(file), doc);
}

fn package_page() -> EventGraph {
    page(
        70,
        Trigger::Death {
            subject: Some(Subject::Any),
        },
        vec![
            (
                71,
                NodeBody::Action {
                    call: call("mygame.open_door"),
                },
            ),
            (
                72,
                NodeBody::Action {
                    call: call("mygame.pick_lock"),
                },
            ),
            (
                73,
                NodeBody::Check {
                    call: call("mygame.is_open"),
                },
            ),
            (
                74,
                NodeBody::Action {
                    call: call("mygame.missing"),
                },
            ),
            (
                75,
                NodeBody::Action {
                    call: call("other.thing"),
                },
            ),
            (
                76,
                NodeBody::Check {
                    call: call("mygame.open_door"),
                },
            ),
            (
                77,
                NodeBody::Action {
                    call: call("mygame.lever_pulled"),
                },
            ),
        ],
    )
}

fn unknown_actions(loaded: &LoadedCampaign) -> Vec<Diagnostic> {
    validate_runnable(loaded)
        .into_iter()
        .filter(|finding| finding.code == DiagnosticCode::UnknownAction)
        .collect()
}

fn implicit_seat(encounter: u128) -> Diagnostic {
    Diagnostic {
        file: Some(path("campaign.json")),
        pointer: "/players".into(),
        severity: Severity::Warning,
        code: DiagnosticCode::ImplicitSeatPlan,
        message: format!(
            "no players: one slot controls the side of encounter {}'s first participant",
            id(encounter)
        ),
        suggested_fix: Some("set players to choose what each player controls".into()),
    }
}

// --------------------------------------------------------------------- A1

/// A1 (round trip, `declares`, `action_signature`, canonical bytes).
#[test]
fn a1_round_trip_declares_and_signature() {
    let doc = read(&d()).expect("D reads");
    let expected = Document::Actions(ActionsDocument {
        note: None,
        namespace: "mygame".into(),
        actions: vec![ActionSignature {
            action_id: "mygame.open_door".into(),
            parameters: vec![ActionParameter {
                name: "door".into(),
                value_type: ValueType::ObjectRef,
                required: true,
            }],
        }],
        checks: vec![ActionSignature {
            action_id: "mygame.is_open".into(),
            parameters: vec![],
        }],
        operations: vec![OperationSignature {
            action_id: "mygame.pick_lock".into(),
            target: OperationTarget::Required,
            parameters: vec![],
        }],
        triggers: vec![TriggerDeclaration {
            trigger_id: "mygame.lever_pulled".into(),
        }],
    });
    assert_eq!(doc, expected);
    let bytes = write_document(&doc).expect("writes");
    assert_eq!(read_document(&bytes).expect("re-reads"), expected);
    assert_eq!(write_document(&expected).expect("writes again"), bytes);

    let Document::Actions(actions) = &doc else {
        panic!("expected actions document, got {doc:?}");
    };
    assert!(actions.declares("mygame.open_door"));
    assert!(actions.declares("mygame.is_open"));
    assert!(actions.declares("mygame.pick_lock"));
    assert!(!actions.declares("mygame.lever_pulled"));
    assert!(!actions.declares("mygame.other"));
    assert_eq!(
        actions.operations[0].action_signature(),
        ActionSignature {
            action_id: "mygame.pick_lock".into(),
            parameters: vec![],
        }
    );
}

/// A1 (operation target words; unknown members and bad target are `Malformed`).
#[test]
fn a1_targets_and_unknown_members() {
    for (word, variant) in [
        ("none", OperationTarget::None),
        ("optional", OperationTarget::Optional),
        ("required", OperationTarget::Required),
    ] {
        let mut value = d();
        value["operations"][0]["target"] = json!(word);
        let doc = read(&value).expect("target word reads");
        let Document::Actions(actions) = &doc else {
            panic!("expected actions, got {doc:?}");
        };
        assert_eq!(actions.operations[0].target, variant, "{word}");
        let bytes = write_document(&doc).expect("writes");
        let written: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(written["operations"][0]["target"], json!(word));
        assert_eq!(read_document(&bytes).expect("re-reads"), doc);
    }

    let mut bad_target = d();
    bad_target["operations"][0]["target"] = json!("maybe");
    assert!(
        matches!(read(&bad_target), Err(DataError::Malformed { .. })),
        "target maybe must be Malformed"
    );

    let mut root_extra = d();
    root_extra["extra"] = json!(1);
    assert!(
        matches!(read(&root_extra), Err(DataError::Malformed { .. })),
        "unknown root member must be Malformed"
    );

    let mut operation_extra = d();
    operation_extra["operations"][0]["extra"] = json!(1);
    assert!(
        matches!(read(&operation_extra), Err(DataError::Malformed { .. })),
        "unknown operation member must be Malformed"
    );

    let mut trigger_extra = d();
    trigger_extra["triggers"][0]["extra"] = json!(1);
    assert!(
        matches!(read(&trigger_extra), Err(DataError::Malformed { .. })),
        "unknown trigger member must be Malformed"
    );
}

// --------------------------------------------------------------------- A2

/// A2 (B-1 (1), B-1 (2)): namespace grammar and engine namespaces.
#[test]
fn a2_namespace_rules() {
    let long_ns = "a".repeat(33);
    for ns in ["", "MyGame", "1game", "a-b", long_ns.as_str()] {
        let mut value = d();
        value["namespace"] = json!(ns);
        assert_eq!(malformed(&value), ns_grammar(ns), "{ns:?}");
    }

    for ns in [
        "quest", "area", "check", "combat", "create", "dialogue", "item", "level", "party", "rest",
        "var",
    ] {
        let mut value = d();
        value["namespace"] = json!(ns);
        assert_eq!(malformed(&value), ns_engine(ns), "{ns}");
    }

    let max_ns = "a".repeat(32);
    for ns in ["a", "a_1", max_ns.as_str()] {
        accepted(&with_namespace(ns), ns);
    }
}

/// A2 (B-1 (3)): every list bound at 1024/1025, each naming its own list.
#[test]
fn a2_list_bounds() {
    for (list, prefix) in [
        ("actions", "a"),
        ("checks", "c"),
        ("operations", "o"),
        ("triggers", "t"),
    ] {
        let mut at_bound = d();
        let entries: Vec<Value> = (0..1024)
            .map(|index| {
                let entry_id = format!("mygame.{prefix}{index}");
                match list {
                    "actions" => action_entry(&entry_id),
                    "checks" => check_entry(&entry_id),
                    "operations" => operation_entry(&entry_id),
                    "triggers" => trigger_entry(&entry_id),
                    _ => unreachable!(),
                }
            })
            .collect();
        at_bound[list] = Value::Array(entries);
        accepted(&at_bound, &format!("1024 {list}"));

        let mut over = d();
        let entries: Vec<Value> = (0..1025)
            .map(|index| {
                let entry_id = format!("mygame.{prefix}{index}");
                match list {
                    "actions" => action_entry(&entry_id),
                    "checks" => check_entry(&entry_id),
                    "operations" => operation_entry(&entry_id),
                    "triggers" => trigger_entry(&entry_id),
                    _ => unreachable!(),
                }
            })
            .collect();
        over[list] = Value::Array(entries);
        assert_eq!(
            malformed(&over),
            format!("actions document lists more than 1024 {list}")
        );
    }
}

/// A2 (B-1 (4)): id grammar, id namespace and the 64/65-byte boundary on
/// every list, in list order.
#[test]
fn a2_ids_grammar_namespace_and_length() {
    for (list, field, bad_ids) in [
        (
            "actions",
            "action_id",
            vec!["open_door", "mygame.Open", "mygame.a.b"],
        ),
        ("checks", "action_id", vec!["mygame.Is"]),
        ("operations", "action_id", vec!["pick_lock"]),
        ("triggers", "trigger_id", vec!["mygame.Lever"]),
    ] {
        for bad in bad_ids {
            let mut value = d();
            value[list][0][field] = json!(bad);
            assert_eq!(malformed(&value), id_grammar(bad), "{list} {bad:?}");
        }
        let mut wrong_ns = d();
        wrong_ns[list][0][field] = json!("other.x");
        assert_eq!(
            malformed(&wrong_ns),
            id_wrong_ns("other.x", "mygame"),
            "{list}"
        );
    }

    let ns = "a".repeat(32);
    let id65 = format!("{ns}.{}", "b".repeat(32));
    assert_eq!(id65.len(), 65);
    let mut over = with_namespace(&ns);
    over["actions"][0]["action_id"] = json!(id65);
    assert_eq!(malformed(&over), id_grammar(&id65));

    let id64 = format!("{ns}.{}", "b".repeat(31));
    assert_eq!(id64.len(), 64);
    let mut at_limit = with_namespace(&ns);
    at_limit["actions"][0]["action_id"] = json!(id64);
    accepted(&at_limit, "64-byte action id");
}

/// A2 (B-1 (5), B-1 (6)): duplicate declarations and signature failures,
/// with the pointer root always `/actions`.
#[test]
fn a2_duplicate_ids_and_signature_errors() {
    let mut dup_check = d();
    dup_check["checks"][0]["action_id"] = json!("mygame.open_door");
    assert_eq!(malformed(&dup_check), appears_twice("mygame.open_door"));

    let mut dup_operation = d();
    dup_operation["operations"][0]["action_id"] = json!("mygame.is_open");
    assert_eq!(malformed(&dup_operation), appears_twice("mygame.is_open"));

    let mut dup_triggers = d();
    dup_triggers["triggers"] = json!([
        {"trigger_id": "mygame.lever_pulled"},
        {"trigger_id": "mygame.lever_pulled"}
    ]);
    assert_eq!(
        malformed(&dup_triggers),
        appears_twice("mygame.lever_pulled")
    );

    let mut dup_action = d();
    dup_action["actions"]
        .as_array_mut()
        .unwrap()
        .push(action_entry("mygame.open_door"));
    assert_eq!(malformed(&dup_action), appears_twice("mygame.open_door"));

    let mut dup_two_checks = d();
    dup_two_checks["checks"]
        .as_array_mut()
        .unwrap()
        .push(check_entry("mygame.is_open"));
    assert_eq!(malformed(&dup_two_checks), appears_twice("mygame.is_open"));

    let mut actions_dup_param = d();
    actions_dup_param["actions"][0]["parameters"] = json!([
        parameter("door", "object_ref", true),
        parameter("door", "object_ref", true)
    ]);
    assert_eq!(
        malformed(&actions_dup_param),
        "actions declarations: duplicate_parameter at /actions/mygame.open_door/parameters/door"
    );

    let mut checks_dup_param = d();
    checks_dup_param["checks"][0]["parameters"] = json!([
        parameter("x", "integer", true),
        parameter("x", "integer", true)
    ]);
    assert_eq!(
        malformed(&checks_dup_param),
        "checks declarations: duplicate_parameter at /actions/mygame.is_open/parameters/x"
    );

    let mut operations_dup_param = d();
    operations_dup_param["operations"][0]["parameters"] = json!([
        parameter("x", "integer", true),
        parameter("x", "integer", true)
    ]);
    assert_eq!(
        malformed(&operations_dup_param),
        "operations declarations: duplicate_parameter at /actions/mygame.pick_lock/parameters/x"
    );
}

/// A2 (B-1): first failure wins across every adjacent rule pair and inside
/// rule (4)'s list/entry order.
#[test]
fn a2_precedence() {
    // (1) before (2): "Quest" fails grammar, not the engine list.
    let mut one_before_two = d();
    one_before_two["namespace"] = json!("Quest");
    assert_eq!(malformed(&one_before_two), ns_grammar("Quest"));

    // (2) before (3): engine namespace with an overlong list.
    let mut two_before_three = d();
    two_before_three["namespace"] = json!("quest");
    two_before_three["checks"] = Value::Array(
        (0..1025)
            .map(|index| check_entry(&format!("mygame.c{index}")))
            .collect(),
    );
    assert_eq!(malformed(&two_before_three), ns_engine("quest"));

    // (3) before (4): overlong list whose first id is invalid.
    let mut three_before_four = d();
    let mut checks: Vec<Value> = (0..1025)
        .map(|index| check_entry(&format!("mygame.c{index}")))
        .collect();
    checks[0] = check_entry("bad");
    three_before_four["checks"] = Value::Array(checks);
    assert_eq!(
        malformed(&three_before_four),
        "actions document lists more than 1024 checks"
    );

    // (4) before (5): two identical invalid action ids report the grammar.
    let mut four_before_five = d();
    four_before_five["actions"] = json!([action_entry("open_door"), action_entry("open_door")]);
    assert_eq!(malformed(&four_before_five), id_grammar("open_door"));

    // (5) before (6): duplicate action ids beat their duplicate parameters.
    let mut five_before_six = d();
    let duplicate_params = json!([
        parameter("door", "object_ref", true),
        parameter("door", "object_ref", true)
    ]);
    five_before_six["actions"] = json!([
        {"action_id": "mygame.open_door", "parameters": duplicate_params},
        {"action_id": "mygame.open_door", "parameters": duplicate_params}
    ]);
    assert_eq!(
        malformed(&five_before_six),
        appears_twice("mygame.open_door")
    );

    // Within (4): grammar before namespace for one id.
    let mut grammar_before_namespace = d();
    grammar_before_namespace["actions"][0]["action_id"] = json!("other.Open");
    assert_eq!(
        malformed(&grammar_before_namespace),
        id_grammar("other.Open")
    );

    // Within (4): list order, actions before checks.
    let mut list_order = d();
    list_order["actions"][0]["action_id"] = json!("bad_action");
    list_order["checks"][0]["action_id"] = json!("bad_check");
    assert_eq!(malformed(&list_order), id_grammar("bad_action"));

    // Within (4): entry order inside a list, first action's namespace error
    // beats a later action's grammar error.
    let mut entry_order = d();
    entry_order["actions"] = json!([action_entry("other.x"), action_entry("bad")]);
    assert_eq!(malformed(&entry_order), id_wrong_ns("other.x", "mygame"));

    // Rule (4) runs over every list before rule (5): the later operation's
    // grammar failure beats the earlier check's duplicate id.
    let mut rule_major = d();
    rule_major["checks"][0]["action_id"] = json!("mygame.open_door");
    rule_major["operations"][0]["action_id"] = json!("bad");
    assert_eq!(malformed(&rule_major), id_grammar("bad"));
}

// ---------------------------------------------------------------- T189d

/// T189d (B-1 (5)): trigger ids are a separate list, so a trigger id equal
/// to an action, check or operation id in the same document is accepted.
#[test]
fn triggers_are_a_separate_list() {
    let mut value = d();
    value["triggers"] = json!([
        trigger_entry("mygame.open_door"),
        trigger_entry("mygame.is_open"),
        trigger_entry("mygame.pick_lock"),
        trigger_entry("mygame.lever_pulled")
    ]);
    accepted(&value, "trigger ids reused from the callable lists");
}

/// T189d (B-1 (4)): checks are checked before operations.
#[test]
fn rule_four_checks_before_operations() {
    let mut value = d();
    value["checks"][0]["action_id"] = json!("bad_check");
    value["operations"][0]["action_id"] = json!("bad_op");
    assert_eq!(malformed(&value), id_grammar("bad_check"));
}

/// T189d (B-1 (4)): operations are checked before triggers.
#[test]
fn rule_four_operations_before_triggers() {
    let mut value = d();
    value["operations"][0]["action_id"] = json!("bad_op");
    value["triggers"][0]["trigger_id"] = json!("bad_trigger");
    assert_eq!(malformed(&value), id_grammar("bad_op"));
}

/// T189d (B-1 (6)): a signature failure on `checks` is reported before one
/// on `operations`.
#[test]
fn rule_six_checks_before_operations() {
    let mut value = d();
    value["checks"][0]["parameters"] = json!([
        parameter("x", "integer", true),
        parameter("x", "integer", true)
    ]);
    value["operations"][0]["parameters"] = json!([
        parameter("x", "integer", true),
        parameter("x", "integer", true)
    ]);
    assert_eq!(
        malformed(&value),
        "checks declarations: duplicate_parameter at /actions/mygame.is_open/parameters/x"
    );
}

// --------------------------------------------------------------------- A3

/// A3 (B-2): `actions/<stem>.json` loads; misplaced bytes are `Layout`; the
/// classifier follows the shared `family` predicate.
#[test]
fn a3_layout_and_classifier() {
    let mut files = dir_files("campaigns/fixtures/combat_basic");
    files.insert(path("actions/mygame.json"), D_TEXT.as_bytes().to_vec());
    let loaded = load_campaign(&files, &engine()).expect("actions/mygame.json loads");
    assert_eq!(
        loaded.documents.get(&path("actions/mygame.json")),
        Some(&read_document(D_TEXT.as_bytes()).unwrap())
    );
    assert_eq!(validate(&loaded), Vec::new());

    let mut misplaced = dir_files("campaigns/fixtures/combat_basic");
    misplaced.insert(path("scripts/actions.json"), D_TEXT.as_bytes().to_vec());
    assert!(
        matches!(
            load_campaign(&misplaced, &engine()),
            Err(DataError::Layout { .. })
        ),
        "actions bytes at scripts/actions.json must be Layout"
    );

    match campaign_document_path("actions/mygame.json") {
        Ok(Some(classified)) => assert_eq!(classified.as_str(), "actions/mygame.json"),
        other => panic!("expected actions/mygame.json classified, got {other:?}"),
    }
    for nested in ["actions/sub/x.json", "rulesets/sub/x.json"] {
        assert!(
            matches!(campaign_document_path(nested), Ok(Some(_))),
            "{nested} must follow the shared family predicate"
        );
    }
    assert!(matches!(campaign_document_path("actions.json"), Ok(None)));
}

// --------------------------------------------------------------------- A4

/// A4 (B-3): the second and later documents in key order get
/// `duplicate_namespace`, naming the first document.
#[test]
fn a4_duplicate_namespace() {
    let mut files = dir_files("campaigns/fixtures/combat_basic");
    files.insert(path("actions/a.json"), D_TEXT.as_bytes().to_vec());
    files.insert(path("actions/b.json"), D_TEXT.as_bytes().to_vec());
    let loaded = load_campaign(&files, &engine()).expect("loads with duplicate namespace");

    let expected = |file: &str| Diagnostic {
        file: Some(path(file)),
        pointer: "/namespace".into(),
        severity: Severity::Error,
        code: DiagnosticCode::DuplicateNamespace,
        message: "namespace mygame is also declared by actions/a.json".into(),
        suggested_fix: Some("set this document's namespace to another name".into()),
    };
    assert_eq!(
        DiagnosticCode::DuplicateNamespace.as_str(),
        "duplicate_namespace"
    );
    assert_eq!(validate(&loaded), vec![expected("actions/b.json")]);

    files.insert(path("actions/c.json"), D_TEXT.as_bytes().to_vec());
    let loaded = load_campaign(&files, &engine()).expect("loads with three documents");
    assert_eq!(
        validate(&loaded),
        vec![expected("actions/b.json"), expected("actions/c.json")]
    );
}

// --------------------------------------------------------------------- A5

/// A5 (B-4, Reading 7): declared ids are known in any of the three signature
/// lists; unknown ids and trigger ids are `unknown_action`; the first
/// document in key order wins.
#[test]
fn a5_unknown_action_with_packages() {
    let mut loaded = fixture_b();
    add_triggers(&mut loaded, vec![package_page()]);

    let without = unknown_actions(&loaded);
    assert_eq!(without.len(), 7, "{without:?}");
    for (index, finding) in without.iter().enumerate() {
        assert_eq!(
            finding.pointer,
            format!("/graphs/0/nodes/{index}/body/call/action_id")
        );
    }

    add_actions(&mut loaded, "actions/mygame.json", &d());
    let with_package = unknown_actions(&loaded);
    let expected = [
        (3usize, 74u128, "mygame.missing"),
        (4, 75, "other.thing"),
        (6, 77, "mygame.lever_pulled"),
    ];
    assert_eq!(with_package.len(), expected.len(), "{with_package:?}");
    for (finding, (node, node_id, action_id)) in with_package.iter().zip(expected) {
        assert_eq!(finding.file, Some(path("areas/start/triggers.json")));
        assert_eq!(
            finding.pointer,
            format!("/graphs/0/nodes/{node}/body/call/action_id")
        );
        assert_eq!(finding.severity, Severity::Error);
        assert_eq!(
            finding.message,
            format!(
                "page {} node {} calls {action_id:?}, which no engine namespace or declared package provides",
                id(70),
                id(node_id)
            )
        );
        assert_eq!(
            finding.suggested_fix.as_deref(),
            Some("call an engine action such as quest.set, or a declared package's")
        );
    }

    // The first document in key order is the only declaration source.
    let mut first_wins = fixture_b();
    add_triggers(&mut first_wins, vec![package_page()]);
    add_actions(&mut first_wins, "actions/a.json", &d());
    let mut second = d();
    second["actions"]
        .as_array_mut()
        .unwrap()
        .push(action_entry("mygame.missing"));
    add_actions(&mut first_wins, "actions/b.json", &second);
    let findings = unknown_actions(&first_wins);
    assert_eq!(findings.len(), 3, "{findings:?}");
    assert_eq!(
        findings
            .iter()
            .map(|finding| finding.pointer.as_str())
            .collect::<Vec<_>>(),
        vec![
            "/graphs/0/nodes/3/body/call/action_id",
            "/graphs/0/nodes/4/body/call/action_id",
            "/graphs/0/nodes/6/body/call/action_id",
        ]
    );
}

// --------------------------------------------------------------------- A6

/// A6 (Reading 8): a declared custom trigger id is still
/// `unsupported_trigger` until custom triggers run.
#[test]
fn a6_custom_trigger_still_unsupported() {
    let mut loaded = fixture_b();
    add_triggers(
        &mut loaded,
        vec![page(
            80,
            Trigger::Custom {
                id: "mygame.lever_pulled".into(),
            },
            vec![(81, NodeBody::Wait { ticks: 1 })],
        )],
    );
    add_actions(&mut loaded, "actions/mygame.json", &d());

    let found: Vec<Diagnostic> = validate_runnable(&loaded)
        .into_iter()
        .filter(|finding| finding.code == DiagnosticCode::UnsupportedTrigger)
        .collect();
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].file, Some(path("areas/start/triggers.json")));
    assert_eq!(found[0].pointer, "/graphs/0/entry/kind");
    assert_eq!(found[0].severity, Severity::Error);
    assert_eq!(
        found[0].message,
        format!(
            "page {} has a custom trigger; this engine runs only death and quest_state_change pages",
            id(80)
        )
    );
    assert_eq!(
        found[0].suggested_fix.as_deref(),
        Some("set the trigger to death or quest_state_change, or remove the page")
    );
}

// --------------------------------------------------------------------- A7

/// A7: registry and schema counts, the new schema's required shape, and the
/// checked-in schema file's exact equality with the generator.
#[test]
fn a7_counts_and_schema() {
    let versions = schema_versions();
    assert_eq!(versions.len(), 23);
    let actions_versions: Vec<_> = versions
        .iter()
        .filter(|version| version.schema_type == "crpg.actions")
        .collect();
    assert_eq!(actions_versions.len(), 1);
    assert_eq!(actions_versions[0].current, 1);

    let mut current = d();
    migrate_document(&mut current).unwrap();
    assert_eq!(current, d(), "current crpg.actions/1 is not rewritten");

    let mut future = d();
    future["schema"] = json!("crpg.actions/2");
    assert!(matches!(
        migrate_document(&mut future),
        Err(DataError::UnsupportedSchema { found, .. }) if found == "crpg.actions/2"
    ));

    let schemas = generated_schemas().unwrap();
    assert_eq!(schemas.len(), 25);
    let bytes = schemas
        .get("actions.schema.json")
        .expect("actions.schema.json is generated");
    let schema: Value = serde_json::from_slice(bytes).unwrap();
    let root = &schema["oneOf"][0];
    assert_eq!(
        root["properties"]["schema"]["const"],
        json!("crpg.actions/1")
    );
    assert_eq!(root["additionalProperties"], json!(false));
    let mut required: Vec<&str> = root["required"]
        .as_array()
        .unwrap()
        .iter()
        .map(|name| name.as_str().unwrap())
        .collect();
    required.sort_unstable();
    assert_eq!(
        required,
        vec![
            "actions",
            "checks",
            "namespace",
            "operations",
            "schema",
            "triggers"
        ]
    );
    assert!(!required.contains(&"_note"));

    let checked_in = std::fs::read(repo_root().join("schemas/actions.schema.json")).unwrap();
    assert_eq!(checked_in, *bytes);
}

// --------------------------------------------------------------------- A8

/// A8 (B-5): A, B and the four shipped campaigns keep their T186/T187
/// validation and runnable outcomes.
#[test]
fn a8_existing_campaigns_unchanged() {
    let a = fixture_a();
    assert_eq!(validate(&a), Vec::new());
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

    let b = fixture_b();
    assert_eq!(validate(&b), Vec::new());
    assert_eq!(validate_runnable(&b), vec![implicit_seat(21)]);

    for (dir, encounter) in [
        ("campaigns/demo/adventure", 21),
        ("campaigns/demo/walk", 21),
        ("campaigns/fixtures/combat_basic", 21),
        ("campaigns/fixtures/combat_srd", 44),
    ] {
        let loaded = load_dir(dir);
        assert_eq!(validate(&loaded), Vec::new(), "{dir}");
        assert_eq!(
            validate_runnable(&loaded),
            vec![implicit_seat(encounter)],
            "{dir}"
        );
    }
}
