#![forbid(unsafe_code)]
//! T189a: the `crpg.actions/1` package document (ADR-0039 F13a).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crpg_core::Ulid;
use crpg_data::{
    campaign_document_path, generated_schemas, load_campaign, read_action_signatures,
    read_document, schema_versions, validate, validate_runnable, write_action_signatures,
    write_document, ActionCall, ActionSignature, ActionSignatureStore, ActionsDocument, DataError,
    Diagnostic, DiagnosticCode, Document, EventGraph, LoadedCampaign, Node, NodeBody,
    OperationTarget, Severity, SourcePath, Subject, Trigger, TriggersDocument,
};
use serde_json::{json, Value};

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

fn read_tree(dir: &Path, root: &Path, out: &mut BTreeMap<SourcePath, Vec<u8>>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let file = entry.path();
        if entry.file_type().unwrap().is_dir() {
            read_tree(&file, root, out);
        } else if file.file_name().unwrap() != ".gitattributes" {
            let relative = file
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            out.insert(relative.parse().unwrap(), std::fs::read(&file).unwrap());
        }
    }
}

/// T186's fixture B.
fn files_b() -> BTreeMap<SourcePath, Vec<u8>> {
    let root = repo("campaigns/fixtures/combat_basic");
    let mut out = BTreeMap::new();
    read_tree(&root, &root, &mut out);
    out
}

fn fixture_b() -> LoadedCampaign {
    load_campaign(&files_b(), &engine()).unwrap()
}

/// The contract's document `D`.
fn d() -> Value {
    json!({
        "schema": "crpg.actions/1",
        "namespace": "mygame",
        "actions": [{"action_id": "mygame.open_door", "parameters": [
            {"name": "door", "value_type": "object_ref", "required": true}
        ]}],
        "checks": [{"action_id": "mygame.is_open", "parameters": []}],
        "operations": [
            {"action_id": "mygame.pick_lock", "target": "required", "parameters": []}
        ],
        "triggers": [{"trigger_id": "mygame.lever_pulled"}]
    })
}

fn bytes(value: &Value) -> Vec<u8> {
    serde_json::to_vec(value).unwrap()
}

fn read(value: &Value) -> Result<Document, DataError> {
    read_document(&bytes(value))
}

fn actions_of(value: &Value) -> ActionsDocument {
    match read(value).unwrap() {
        Document::Actions(actions) => actions,
        other => panic!("not an actions document: {other:?}"),
    }
}

#[track_caller]
fn refused(value: &Value, expected: &str) {
    match read(value) {
        Err(DataError::Malformed { message, .. }) => assert_eq!(message, expected),
        other => panic!("expected Malformed {expected:?}, got {other:?}"),
    }
}

#[track_caller]
fn malformed(value: &Value) {
    assert!(
        matches!(read(value), Err(DataError::Malformed { .. })),
        "{value}"
    );
}

#[test]
fn round_trip() {
    let document = read(&d()).unwrap();
    let Document::Actions(actions) = &document else {
        panic!("not an actions document")
    };
    assert_eq!(actions.namespace, "mygame");
    assert_eq!(actions.note, None);
    assert_eq!(actions.actions[0].action_id, "mygame.open_door");
    assert_eq!(actions.actions[0].parameters[0].name, "door");
    assert_eq!(actions.checks[0].action_id, "mygame.is_open");
    assert_eq!(actions.operations[0].target, OperationTarget::Required);
    assert_eq!(actions.triggers[0].trigger_id, "mygame.lever_pulled");

    let written = write_document(&document).unwrap();
    assert_eq!(read_document(&written).unwrap(), document);
    assert_eq!(
        write_document(&read_document(&written).unwrap()).unwrap(),
        written
    );

    for declared in ["mygame.open_door", "mygame.is_open", "mygame.pick_lock"] {
        assert!(actions.declares(declared), "{declared}");
    }
    assert!(!actions.declares("mygame.lever_pulled"));
    assert!(!actions.declares("mygame.other"));

    let signature = actions.operations[0].action_signature();
    assert_eq!(signature.action_id, "mygame.pick_lock");
    assert!(signature.parameters.is_empty());

    for (word, target) in [
        ("none", OperationTarget::None),
        ("optional", OperationTarget::Optional),
    ] {
        let mut value = d();
        value["operations"][0]["target"] = json!(word);
        assert_eq!(actions_of(&value).operations[0].target, target);
        let written = write_document(&read(&value).unwrap()).unwrap();
        let written: Value = serde_json::from_slice(&written).unwrap();
        assert_eq!(written["operations"][0]["target"], json!(word));
    }

    let mut noted = d();
    noted["_note"] = json!("kept");
    assert_eq!(actions_of(&noted).note.as_deref(), Some("kept"));

    for pointer in ["", "/operations/0", "/triggers/0"] {
        let mut value = d();
        value.pointer_mut(pointer).unwrap()["extra"] = json!(1);
        malformed(&value);
    }
    let mut value = d();
    value["operations"][0]["target"] = json!("maybe");
    malformed(&value);
}

const ENGINE: [&str; 11] = [
    "area", "check", "combat", "create", "dialogue", "item", "level", "party", "quest", "rest",
    "var",
];
const LISTS: [&str; 4] = ["actions", "checks", "operations", "triggers"];

fn entry(list: &str, id: &str) -> Value {
    match list {
        "actions" | "checks" => json!({"action_id": id, "parameters": []}),
        "operations" => json!({"action_id": id, "target": "none", "parameters": []}),
        "triggers" => json!({"trigger_id": id}),
        _ => unreachable!(),
    }
}

/// `D` with `list` replaced by `count` distinct entries.
fn filled(list: &str, count: usize) -> Value {
    let mut value = d();
    value[list] = (0..count)
        .map(|n| entry(list, &format!("mygame.a{n}")))
        .collect::<Vec<_>>()
        .into();
    value
}

fn with_first(list: &str, id: &str) -> Value {
    let mut value = d();
    value[list]
        .as_array_mut()
        .unwrap()
        .insert(0, entry(list, id));
    value
}

fn namespaced(namespace: &str) -> Value {
    let mut value = d();
    value["namespace"] = json!(namespace);
    value
}

fn grammar(id: &str) -> String {
    format!("declared id {id:?} is not <namespace>.<name> as A1.1 requires")
}

fn parameters(names: &[&str]) -> Value {
    names
        .iter()
        .map(|name| json!({"name": name, "value_type": "text", "required": false}))
        .collect::<Vec<_>>()
        .into()
}

#[test]
fn read_time_rules() {
    // (1) and (2).
    for namespace in ["", "MyGame", "1game", &"a".repeat(33)] {
        refused(
            &namespaced(namespace),
            &format!(
                "actions namespace {namespace:?} must be 1-32 bytes of a-z, 0-9 and _ starting with a-z"
            ),
        );
    }
    for namespace in ENGINE {
        refused(
            &namespaced(namespace),
            &format!("actions namespace {namespace:?} is an engine namespace"),
        );
    }

    // (3).
    for list in LISTS {
        refused(
            &filled(list, 1025),
            &format!("actions document lists more than 1024 {list}"),
        );
        read(&filled(list, 1024)).unwrap();
    }

    // (4).
    for (list, bad) in [
        ("actions", "open_door"),
        ("actions", "mygame.Open"),
        ("actions", "mygame.a.b"),
        ("checks", "mygame.Is"),
        ("operations", "pick_lock"),
        ("triggers", "mygame.Lever"),
    ] {
        refused(&with_first(list, bad), &grammar(bad));
    }
    for list in LISTS {
        refused(
            &with_first(list, "other.x"),
            "declared id \"other.x\" is not in namespace \"mygame\"",
        );
    }
    let long = "a".repeat(32);
    let renamed: Value = serde_json::from_str(&d().to_string().replace("mygame", &long)).unwrap();
    let id_of = |name_len: usize| format!("{long}.{}", "b".repeat(name_len));
    let with_id = |id: &str| {
        let mut value = renamed.clone();
        value["actions"][0]["action_id"] = json!(id);
        value
    };
    assert_eq!(id_of(32).len(), 65);
    refused(&with_id(&id_of(32)), &grammar(&id_of(32)));
    assert_eq!(id_of(31).len(), 64);
    read(&with_id(&id_of(31))).unwrap();

    // (5).
    for (list, repeated) in [
        ("checks", "mygame.open_door"),
        ("operations", "mygame.is_open"),
        ("triggers", "mygame.lever_pulled"),
    ] {
        let mut value = d();
        value[list]
            .as_array_mut()
            .unwrap()
            .push(entry(list, repeated));
        refused(&value, &format!("declared id {repeated:?} appears twice"));
    }

    // (6).
    for (list, id, name) in [
        ("actions", "mygame.open_door", "door"),
        ("checks", "mygame.is_open", "x"),
        ("operations", "mygame.pick_lock", "x"),
    ] {
        let mut value = d();
        value[list][0]["parameters"] = parameters(&[name, name]);
        refused(
            &value,
            &format!("{list} declarations: duplicate_parameter at /actions/{id}/parameters/{name}"),
        );
    }
}

#[test]
fn read_time_precedence() {
    // (1) before (2).
    refused(
        &namespaced("Quest"),
        "actions namespace \"Quest\" must be 1-32 bytes of a-z, 0-9 and _ starting with a-z",
    );
    // (2) before (3).
    let mut value = filled("checks", 1025);
    value["namespace"] = json!("quest");
    refused(&value, "actions namespace \"quest\" is an engine namespace");
    // (3) before (4).
    let mut value = filled("checks", 1025);
    value["checks"][0]["action_id"] = json!("bad");
    refused(&value, "actions document lists more than 1024 checks");
    // (4) before (5).
    let mut value = d();
    value["actions"] = json!([entry("actions", "open_door"), entry("actions", "open_door")]);
    refused(&value, &grammar("open_door"));
    // (5) before (6).
    let mut value = d();
    let twice =
        json!({"action_id": "mygame.open_door", "parameters": parameters(&["door", "door"])});
    value["actions"] = json!([twice, twice]);
    refused(&value, "declared id \"mygame.open_door\" appears twice");
    // Within (4): grammar before namespace, and list order.
    refused(&with_first("actions", "other.Open"), &grammar("other.Open"));
    let mut value = with_first("actions", "mygame.Action");
    value["checks"][0]["action_id"] = json!("mygame.Check");
    refused(&value, &grammar("mygame.Action"));
}

#[test]
fn write_document_applies_the_read_time_rules() {
    let mut actions = actions_of(&d());
    actions.namespace = "quest".into();
    assert!(matches!(
        write_document(&Document::Actions(actions)),
        Err(DataError::Malformed { .. })
    ));
}

fn with_actions(files: &[(&str, &Value)]) -> BTreeMap<SourcePath, Vec<u8>> {
    let mut out = files_b();
    for (name, value) in files {
        out.insert(path(name), bytes(value));
    }
    out
}

fn load_with(files: &[(&str, &Value)]) -> LoadedCampaign {
    load_campaign(&with_actions(files), &engine()).unwrap()
}

#[test]
fn layout_and_classifier() {
    let loaded = load_with(&[("actions/mygame.json", &d())]);
    assert!(matches!(
        loaded.documents[&path("actions/mygame.json")],
        Document::Actions(_)
    ));
    assert!(matches!(
        load_campaign(&with_actions(&[("scripts/actions.json", &d())]), &engine()),
        Err(DataError::Layout { .. })
    ));
    for name in ["actions/mygame.json", "actions/sub/x.json"] {
        assert_eq!(
            campaign_document_path(name).unwrap(),
            Some(path(name)),
            "{name}"
        );
    }
    load_with(&[("actions/sub/x.json", &d())]);
    assert_eq!(campaign_document_path("actions.json").unwrap(), None);
}

#[test]
fn duplicate_namespace() {
    let d = d();
    let expected = |file: &str| Diagnostic {
        file: Some(path(file)),
        pointer: "/namespace".into(),
        severity: Severity::Error,
        code: DiagnosticCode::DuplicateNamespace,
        message: "namespace mygame is also declared by actions/a.json".into(),
        suggested_fix: Some("set this document's namespace to another name".into()),
    };
    let two = load_with(&[("actions/a.json", &d), ("actions/b.json", &d)]);
    assert_eq!(validate(&two), vec![expected("actions/b.json")]);
    let three = load_with(&[
        ("actions/a.json", &d),
        ("actions/b.json", &d),
        ("actions/c.json", &d),
    ]);
    assert_eq!(
        validate(&three),
        vec![expected("actions/b.json"), expected("actions/c.json")]
    );
    assert_eq!(
        DiagnosticCode::DuplicateNamespace.as_str(),
        "duplicate_namespace"
    );

    let other: Value = serde_json::from_str(&d.to_string().replace("mygame", "theirs")).unwrap();
    let distinct = load_with(&[("actions/a.json", &d), ("actions/b.json", &other)]);
    assert_eq!(validate(&distinct), vec![]);
}

fn page(page_id: u128, entry: Trigger, bodies: Vec<NodeBody>) -> EventGraph {
    let nodes: Vec<Node> = bodies
        .into_iter()
        .zip(page_id + 1..)
        .map(|(body, node)| Node { id: id(node), body })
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

fn add_page(loaded: &mut LoadedCampaign, graph: EventGraph) {
    loaded.documents.insert(
        path("areas/start/triggers.json"),
        Document::Triggers(TriggersDocument {
            area: id(13),
            graphs: vec![graph],
            note: None,
        }),
    );
}

fn call(action_id: &str) -> ActionCall {
    ActionCall {
        action_id: action_id.into(),
        args: BTreeMap::new(),
    }
}

/// A5's seven calls, in order.
fn call_page(loaded: &mut LoadedCampaign) {
    let action = |name: &str| NodeBody::Action { call: call(name) };
    let check = |name: &str| NodeBody::Check { call: call(name) };
    let death = Trigger::Death {
        subject: Some(Subject::Any),
    };
    add_page(
        loaded,
        page(
            600,
            death,
            vec![
                action("mygame.open_door"),
                action("mygame.pick_lock"),
                check("mygame.is_open"),
                action("mygame.missing"),
                action("other.thing"),
                check("mygame.open_door"),
                action("mygame.lever_pulled"),
            ],
        ),
    );
}

#[track_caller]
fn unknown_nodes(loaded: &LoadedCampaign, nodes: &[usize]) {
    let found: Vec<String> = validate_runnable(loaded)
        .into_iter()
        .filter(|d| d.code == DiagnosticCode::UnknownAction)
        .map(|d| d.pointer)
        .collect();
    let expected: Vec<String> = nodes
        .iter()
        .map(|j| format!("/graphs/0/nodes/{j}/body/call/action_id"))
        .collect();
    assert_eq!(found, expected);
}

#[test]
fn unknown_action_with_packages() {
    let mut loaded = load_with(&[("actions/mygame.json", &d())]);
    call_page(&mut loaded);
    unknown_nodes(&loaded, &[3, 4, 6]);

    let mut bare = fixture_b();
    call_page(&mut bare);
    unknown_nodes(&bare, &[0, 1, 2, 3, 4, 5, 6]);

    // The first document of a namespace wins.
    let mut second = d();
    second["actions"]
        .as_array_mut()
        .unwrap()
        .push(entry("actions", "mygame.missing"));
    let mut loaded = load_with(&[("actions/a.json", &d()), ("actions/b.json", &second)]);
    call_page(&mut loaded);
    unknown_nodes(&loaded, &[3, 4, 6]);

    // Each namespace is looked up in its own document.
    let other = json!({
        "schema": "crpg.actions/1",
        "namespace": "other",
        "actions": [{"action_id": "other.thing", "parameters": []}],
        "checks": [],
        "operations": [],
        "triggers": []
    });
    let mut loaded = load_with(&[("actions/a.json", &d()), ("actions/b.json", &other)]);
    call_page(&mut loaded);
    unknown_nodes(&loaded, &[3, 6]);
}

#[test]
fn custom_trigger_still_unsupported() {
    let mut loaded = load_with(&[("actions/mygame.json", &d())]);
    add_page(
        &mut loaded,
        page(
            700,
            Trigger::Custom {
                id: "mygame.lever_pulled".into(),
            },
            vec![NodeBody::Wait { ticks: 1 }],
        ),
    );
    let found: Vec<(DiagnosticCode, String)> = validate_runnable(&loaded)
        .into_iter()
        .filter(|d| d.file == Some(path("areas/start/triggers.json")))
        .map(|d| (d.code, d.pointer))
        .collect();
    assert!(found.contains(&(
        DiagnosticCode::UnsupportedTrigger,
        "/graphs/0/entry/kind".into()
    )));
}

#[test]
fn counts_and_schema() {
    let versions = schema_versions();
    assert_eq!(versions.len(), 23);
    let actions = versions
        .iter()
        .find(|v| v.schema_type == "crpg.actions")
        .unwrap();
    assert_eq!(actions.current, 1);
    let mut old = d();
    old["schema"] = json!("crpg.actions/0");
    assert!(matches!(
        read(&old),
        Err(DataError::UnsupportedSchema { .. })
    ));

    let schemas = generated_schemas().unwrap();
    assert_eq!(schemas.len(), 25);
    let generated = &schemas["actions.schema.json"];
    let root: Value = serde_json::from_slice(generated).unwrap();
    assert_eq!(root["oneOf"].as_array().unwrap().len(), 1);
    let shape = &root["oneOf"][0];
    assert_eq!(shape["properties"]["schema"]["const"], "crpg.actions/1");
    assert_eq!(shape["additionalProperties"], false);
    let required = shape["required"].as_array().unwrap();
    for name in [
        "schema",
        "namespace",
        "actions",
        "checks",
        "operations",
        "triggers",
    ] {
        assert!(required.contains(&json!(name)), "{name}");
    }
    assert!(!required.contains(&json!("_note")));
    assert_eq!(
        &std::fs::read(repo("schemas/actions.schema.json")).unwrap(),
        generated
    );
}

#[test]
fn existing_campaigns_unchanged() {
    // No checked-in campaign has an `actions/` path, so B-3 and B-4 add nothing
    // to any of them: A, B and the four shipped campaigns stay clean.
    for campaign in [
        "crates/crpg-data/tests/fixtures/one_area_one_creature",
        "campaigns/fixtures/combat_basic",
        "campaigns/fixtures/combat_srd",
        "campaigns/demo/adventure",
        "campaigns/demo/walk",
    ] {
        let root = repo(campaign);
        let mut files = BTreeMap::new();
        read_tree(&root, &root, &mut files);
        files.retain(|name, _| campaign_document_path(name.as_str()).unwrap().is_some());
        assert!(
            !files.keys().any(|k| k.as_str().starts_with("actions/")),
            "{campaign}"
        );
        let loaded = load_campaign(&files, &engine()).unwrap();
        assert_eq!(validate(&loaded), vec![], "{campaign}");
        for finding in validate_runnable(&loaded) {
            assert_ne!(finding.code, DiagnosticCode::UnknownAction, "{campaign}");
        }
    }

    // The bundle format keeps its own identity rules and takes any id.
    let store = ActionSignatureStore::new(
        id(1),
        vec![ActionSignature {
            action_id: "quest.set".into(),
            parameters: vec![],
        }],
    )
    .unwrap();
    let written = write_action_signatures(&store).unwrap();
    assert_eq!(read_action_signatures(&written).unwrap(), store);
}
