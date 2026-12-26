//! End-to-end tests for T199c: `crpgc validate` is one `crpg-game` compile.
//!
//! These drive the built binary — `env!("CARGO_BIN_EXE_crpgc")` — as a black
//! box through `std::process::Command`, asserting exit codes and exact stream
//! bytes. Fixture campaigns are read-only sources copied to private temp roots
//! before any document edit, which goes through `crpg_data::read_document`
//! and `crpg_data::write_document` (T199c Notation).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use crpg_data::{
    ActionCall, ActionSignature, ActionsDocument, DataValue, Diagnostic, DiagnosticCode, Document,
    NodeBody, PlayerSlot, Severity, ValueType, VarDecl, VariableScope,
};

/// `T`: the triggers document of the `pages` fixture.
const T: &str = "areas/start/triggers.json";

/// The built `crpgc` binary path, provided by cargo for integration tests.
fn crpgc() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_crpgc"))
}

/// Runs `crpgc` with Unicode `args`, returning the captured output.
fn run(args: &[&str]) -> Output {
    Command::new(crpgc())
        .args(args)
        .output()
        .expect("spawning crpgc must succeed")
}

/// The `crpg-cli` crate directory, without depending on the working dir.
fn cli_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// The repository root: the CLI crate lives at `<root>/crates/crpg-cli`.
fn repo_root() -> PathBuf {
    cli_dir()
        .join("..")
        .join("..")
        .canonicalize()
        .expect("repo root must exist")
}

/// The checked-in `combat_basic` campaign (read-only source).
fn basic_source() -> PathBuf {
    repo_root()
        .join("campaigns")
        .join("fixtures")
        .join("combat_basic")
}

/// The checked-in `pages` fixture campaign (read-only source).
fn pages_source() -> PathBuf {
    cli_dir()
        .join("..")
        .join("crpg-game")
        .join("tests")
        .join("fixtures")
        .join("pages")
}

/// A fresh unique temp directory for one test.
fn temp_root(name: &str) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!(
        "crpg-validate-compile-{}-{name}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).expect("temp root must create");
    path
}

/// Recursively copies `src` to `dst` with `std` only.
fn copy_dir(src: &Path, dst: &Path) {
    std::fs::create_dir_all(dst).expect("copy destination must create");
    let mut entries: Vec<PathBuf> = std::fs::read_dir(src)
        .expect("copy source must list")
        .map(|entry| entry.expect("copy entry").path())
        .collect();
    entries.sort();
    for entry in &entries {
        let target = dst.join(entry.file_name().expect("file name"));
        if entry.is_dir() {
            copy_dir(entry, &target);
        } else {
            std::fs::copy(entry, &target).expect("copy file must succeed");
        }
    }
}

/// `basic`: a temp copy of the checked-in `combat_basic` campaign.
fn copy_basic(name: &str) -> PathBuf {
    let root = temp_root(name);
    copy_dir(&basic_source(), &root);
    root
}

/// `pages`: a temp copy of `crates/crpg-game/tests/fixtures/pages`.
fn copy_pages(name: &str) -> PathBuf {
    let root = temp_root(name);
    copy_dir(&pages_source(), &root);
    root
}

/// Best-effort cleanup of a temp root after a test.
fn cleanup(path: &Path) {
    let _ = std::fs::remove_dir_all(path);
}

/// Rewrites one document in place through `read_document`/`write_document`.
fn edit_document(root: &Path, relative: &str, apply: impl FnOnce(&mut Document)) {
    let path = root.join(relative);
    let bytes = std::fs::read(&path).expect("document reads");
    let mut document = crpg_data::read_document(&bytes).expect("document decodes");
    apply(&mut document);
    let written = crpg_data::write_document(&document).expect("document writes");
    std::fs::write(&path, written).expect("document writes");
}

/// Inserts one new document through `write_document`.
fn put_document(root: &Path, relative: &str, document: &Document) {
    let path = root.join(relative);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("document parent creates");
    }
    let written = crpg_data::write_document(document).expect("document writes");
    std::fs::write(&path, written).expect("document writes");
}

/// `rename(g, j, id)`: sets graph `g` node `j`'s `call.action_id`.
fn rename(root: &Path, graph: usize, node: usize, action_id: &str) {
    edit_document(root, T, |document| {
        let Document::Triggers(triggers) = document else {
            panic!("expected triggers document");
        };
        let NodeBody::Action { call } = &mut triggers.graphs[graph].nodes[node].body else {
            panic!("expected action node");
        };
        call.action_id = action_id.to_owned();
    });
}

/// Replaces graph `graph` node `node`'s `call.args`.
fn set_args(root: &Path, graph: usize, node: usize, args: BTreeMap<String, DataValue>) {
    edit_document(root, T, |document| {
        let Document::Triggers(triggers) = document else {
            panic!("expected triggers document");
        };
        let NodeBody::Action { call } = &mut triggers.graphs[graph].nodes[node].body else {
            panic!("expected action node");
        };
        call.args = args;
    });
}

/// `body(g, j, b)`: replaces graph `graph` node `node`'s body.
fn body(root: &Path, graph: usize, node: usize, new_body: NodeBody) {
    edit_document(root, T, |document| {
        let Document::Triggers(triggers) = document else {
            panic!("expected triggers document");
        };
        triggers.graphs[graph].nodes[node].body = new_body;
    });
}

/// Replaces graph `graph`'s locals.
fn set_locals(root: &Path, graph: usize, locals: Vec<VarDecl>) {
    edit_document(root, T, |document| {
        let Document::Triggers(triggers) = document else {
            panic!("expected triggers document");
        };
        triggers.graphs[graph].locals = locals;
    });
}

/// The `pages` fixture plus `actions/mygame.json` and `rename(0, 0,
/// "mygame.say")` (T199c's `SAY`).
fn say_fixture(name: &str) -> PathBuf {
    let root = copy_pages(name);
    put_document(
        &root,
        "actions/mygame.json",
        &Document::Actions(ActionsDocument {
            note: None,
            namespace: "mygame".to_owned(),
            actions: vec![ActionSignature {
                action_id: "mygame.say".to_owned(),
                parameters: Vec::new(),
            }],
            checks: Vec::new(),
            operations: Vec::new(),
            triggers: Vec::new(),
        }),
    );
    rename(&root, 0, 0, "mygame.say");
    root
}

/// Runs `validate --json` on `root`, asserting JSON mode kept stderr empty.
fn validate_json(root: &Path) -> Output {
    let arg = root.to_str().expect("utf-8 temp path").to_owned();
    let out = run(&["validate", &arg, "--json"]);
    assert!(out.stderr.is_empty(), "json stderr stays empty: {out:?}");
    out
}

/// Parses stdout as the canonical diagnostic array.
fn parse_diagnostics(out: &Output) -> Vec<Diagnostic> {
    serde_json::from_slice(&out.stdout).expect("stdout must parse as diagnostics")
}

/// `lines(v)`: each diagnostic's `Display` plus one LF, concatenated.
fn lines(diagnostics: &[Diagnostic]) -> Vec<u8> {
    let mut out = Vec::new();
    for diagnostic in diagnostics {
        out.extend_from_slice(diagnostic.to_string().as_bytes());
        out.push(b'\n');
    }
    out
}

/// `D(file, pointer, Error, code, message, fix)`.
fn error(
    file: Option<&str>,
    pointer: &str,
    code: DiagnosticCode,
    message: &str,
    fix: Option<&str>,
) -> Diagnostic {
    Diagnostic {
        file: file.map(|path| path.parse().expect("valid logical path")),
        pointer: pointer.to_owned(),
        severity: Severity::Error,
        code,
        message: message.to_owned(),
        suggested_fix: fix.map(str::to_owned),
    }
}

/// `NX(file, pointer, status, owner)`.
fn nx(file: &str, pointer: &str, status: &str, owner: &str) -> Diagnostic {
    Diagnostic {
        file: Some(file.parse().expect("valid logical path")),
        pointer: pointer.to_owned(),
        severity: Severity::Warning,
        code: DiagnosticCode::NotExecuted,
        message: format!("{status}; owner: {owner}"),
        suggested_fix: Some("keep it for a later engine version, or remove it".to_owned()),
    }
}

/// The graph-local `fixture.local` declaration of V4/V5.
fn fixture_local() -> VarDecl {
    VarDecl {
        name: "fixture.local".to_owned(),
        value_type: ValueType::Bool,
        default: DataValue::Bool(false),
        scope: VariableScope::Graph,
        replicated: None,
    }
}

#[test]
fn campaign_with_players_validates_silent_and_empty() {
    let root = copy_basic("with-players");
    edit_document(&root, "campaign.json", |document| {
        let Document::Campaign(campaign) = document else {
            panic!("expected campaign document");
        };
        campaign.players = Some(vec![PlayerSlot {
            slot: "one".to_owned(),
            controls: vec!["0000000000000000000000000E".parse().expect("placement id")],
        }]);
    });
    let arg = root.to_str().expect("utf-8 temp path").to_owned();

    let plain = run(&["validate", &arg]);
    assert_eq!(plain.status.code(), Some(0), "plain exit 0: {plain:?}");
    assert!(plain.stdout.is_empty(), "plain stdout empty: {plain:?}");
    assert!(plain.stderr.is_empty(), "plain stderr empty: {plain:?}");

    let json = run(&["validate", &arg, "--json"]);
    assert_eq!(json.status.code(), Some(0), "json exit 0: {json:?}");
    assert_eq!(json.stdout, b"[]\n".to_vec(), "json is exactly []\\n");
    assert!(json.stderr.is_empty(), "json stderr empty: {json:?}");
    cleanup(&root);
}

#[test]
fn shipped_campaign_prints_one_implicit_seat_warning_exit_0() {
    let root = basic_source();
    let arg = root.to_str().expect("utf-8 fixture path").to_owned();
    let implicit = Diagnostic {
        file: Some("campaign.json".parse().expect("valid logical path")),
        pointer: "/players".to_owned(),
        severity: Severity::Warning,
        code: DiagnosticCode::ImplicitSeatPlan,
        message: "no players: one slot controls the side of encounter 0000000000000000000000000N's first participant".to_owned(),
        suggested_fix: Some("set players to choose what each player controls".to_owned()),
    };
    let expected = vec![implicit];

    let plain = run(&["validate", &arg]);
    assert_eq!(plain.status.code(), Some(0), "plain exit 0: {plain:?}");
    assert!(plain.stdout.is_empty(), "plain stdout empty: {plain:?}");
    assert_eq!(plain.stderr, lines(&expected));

    let json = run(&["validate", &arg, "--json"]);
    assert_eq!(json.status.code(), Some(0), "json exit 0: {json:?}");
    assert_eq!(
        json.stdout,
        crpg_data::canonical_json(&expected).expect("IMPLICIT serializes")
    );
    assert!(json.stderr.is_empty(), "json stderr empty: {json:?}");
}

#[test]
fn unknown_operation_id_is_refused_at_its_position() {
    let root = copy_pages("unknown-operation");
    let unedited = validate_json(&root);
    assert_eq!(
        unedited.status.code(),
        Some(0),
        "unedited pages exit 0: {unedited:?}"
    );
    let w = parse_diagnostics(&unedited);
    assert!(!w.is_empty(), "unedited pages still prints its warnings");
    assert!(
        w.iter()
            .all(|finding| finding.severity == Severity::Warning),
        "every unedited finding is a warning: {w:?}"
    );

    rename(&root, 1, 0, "combat.no_such_operation");
    let out = validate_json(&root);
    assert_eq!(
        out.status.code(),
        Some(1),
        "unknown operation exits 1: {out:?}"
    );
    let mut wanted = w;
    wanted.push(error(
        Some(T),
        "/graphs/1/nodes/0/body/call/action_id",
        DiagnosticCode::UnknownAction,
        "page 0000000000000000000000P100 node 0000000000000000000000P101 calls \"combat.no_such_operation\", which no engine operation or page action provides",
        Some("call an engine operation such as rest.take, or a page action such as quest.set"),
    ));
    assert_eq!(
        out.stdout,
        crpg_data::canonical_json(&wanted).expect("serializes")
    );
    assert_eq!(parse_diagnostics(&out), wanted);
    cleanup(&root);
}

#[test]
fn bare_graph_variable_is_one_warning_exit_0() {
    let root = copy_pages("bare-graph-variable");
    let unedited = validate_json(&root);
    assert_eq!(
        unedited.status.code(),
        Some(0),
        "unedited pages exit 0: {unedited:?}"
    );
    let w = parse_diagnostics(&unedited);

    set_locals(&root, 1, vec![fixture_local()]);
    let out = validate_json(&root);
    assert_eq!(
        out.status.code(),
        Some(0),
        "bare declaration exits 0: {out:?}"
    );
    let diagnostics = parse_diagnostics(&out);
    let decl = nx(
        T,
        "/graphs/1/locals/0/scope",
        "world and graph variables have no store",
        "none",
    );
    let occurrences = diagnostics
        .iter()
        .filter(|finding| **finding == decl)
        .count();
    assert_eq!(occurrences, 1, "DECL appears exactly once: {diagnostics:?}");
    let mut rest = diagnostics;
    let position = rest
        .iter()
        .position(|finding| *finding == decl)
        .expect("DECL is present");
    rest.remove(position);
    assert_eq!(rest, w, "removing DECL leaves W");
    cleanup(&root);
}

#[test]
fn page_naming_a_graph_variable_is_refused_at_its_position() {
    let root = copy_pages("page-names-graph-variable");
    set_locals(&root, 1, vec![fixture_local()]);
    let v4 = validate_json(&root);
    assert_eq!(v4.status.code(), Some(0), "V4 files exit 0: {v4:?}");
    let v4_array = parse_diagnostics(&v4);

    body(
        &root,
        1,
        0,
        NodeBody::Action {
            call: ActionCall {
                action_id: "var.no_such_operation".to_owned(),
                args: BTreeMap::from([
                    (
                        "name".to_owned(),
                        DataValue::Text("fixture.local".to_owned()),
                    ),
                    ("value".to_owned(), DataValue::Bool(true)),
                ]),
            },
        },
    );
    let out = validate_json(&root);
    assert_eq!(
        out.status.code(),
        Some(1),
        "graph variable use exits 1: {out:?}"
    );
    let mut wanted = v4_array;
    wanted.push(error(
        Some(T),
        "/graphs/1/nodes/0/body/call/action_id",
        DiagnosticCode::UnknownAction,
        "page 0000000000000000000000P100 node 0000000000000000000000P101 calls \"var.no_such_operation\", which no engine operation or page action provides",
        Some("call an engine operation such as rest.take, or a page action such as quest.set"),
    ));
    wanted.push(error(
        Some(T),
        "/graphs/1/nodes/0/body/call/args/name",
        DiagnosticCode::UnsupportedVariableScope,
        "page 0000000000000000000000P100 node 0000000000000000000000P101 argument name names graph variable \"fixture.local\", which has no store",
        Some("declare the variable with campaign or area scope, or remove the argument that names it"),
    ));
    assert_eq!(
        out.stdout,
        crpg_data::canonical_json(&wanted).expect("serializes")
    );
    assert_eq!(parse_diagnostics(&out), wanted);
    cleanup(&root);
}

#[test]
fn unbound_page_action_is_one_unknown_action_diagnostic() {
    let root = say_fixture("unbound-page-action");
    let out = validate_json(&root);
    assert_eq!(out.status.code(), Some(1), "SAY exits 1: {out:?}");
    let expected = vec![error(
        None,
        "",
        DiagnosticCode::UnknownAction,
        "event pages refused: 0000000000000000000000P000 unknown_action at /nodes/0/body/call/action_id",
        None,
    )];
    assert_eq!(
        out.stdout,
        crpg_data::canonical_json(&expected).expect("serializes")
    );
    assert_eq!(parse_diagnostics(&out), expected);
    cleanup(&root);
}

#[test]
fn page_argument_name_not_an_identifier_is_invalid_action_call() {
    let root = say_fixture("argument-not-identifier");
    set_args(
        &root,
        0,
        0,
        BTreeMap::from([("".to_owned(), DataValue::Bool(true))]),
    );
    let out = validate_json(&root);
    assert_eq!(out.status.code(), Some(1), "SAY exits 1: {out:?}");
    let expected = vec![error(
        None,
        "",
        DiagnosticCode::InvalidActionCall,
        "event pages refused: 0000000000000000000000P000 invalid_identifier at /nodes/0/body/call/args/",
        None,
    )];
    assert_eq!(
        out.stdout,
        crpg_data::canonical_json(&expected).expect("serializes")
    );
    assert_eq!(parse_diagnostics(&out), expected);
    cleanup(&root);
}

#[test]
fn page_call_over_32_arguments_is_invalid_action_call() {
    let root = say_fixture("over-32-arguments");
    let args: BTreeMap<String, DataValue> = (0..33)
        .map(|index| (format!("a{index:02}"), DataValue::Bool(true)))
        .collect();
    assert_eq!(args.len(), 33);
    set_args(&root, 0, 0, args);
    let out = validate_json(&root);
    assert_eq!(out.status.code(), Some(1), "SAY exits 1: {out:?}");
    let expected = vec![error(
        None,
        "",
        DiagnosticCode::InvalidActionCall,
        "event pages refused: 0000000000000000000000P000 limit_exceeded at /nodes/0/body/call/args",
        None,
    )];
    assert_eq!(
        out.stdout,
        crpg_data::canonical_json(&expected).expect("serializes")
    );
    assert_eq!(parse_diagnostics(&out), expected);
    cleanup(&root);
}
