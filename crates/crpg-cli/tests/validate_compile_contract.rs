//! Independent two-keys tests for `crpgc validate` as the compile (T199c).
//!
//! Written from `tasks/T199.md` alone: the Notation (`D`, `NX`, `json`, `lines`,
//! `rename`, `body`, `T`, the `basic` and `pages` fixtures), Readings 4 and 5,
//! and T199c's Behaviour V-1..V-3 with Tests V1..V6, V8 and V9. Test names are
//! the contract's own with a `_contract` suffix; V7 and V10 are `main.rs` unit
//! tests and are out of scope here. Nothing here is captured from the
//! implementation or from `tests/validate_compile.rs`.
//!
//! The built `crpgc` binary is driven as a black box through
//! `std::process::Command` (the process harness of `tests/validate.rs`). The
//! Notation's "Exit N with `v`" is asserted in both of its renderings: plain
//! (exit N, stdout empty, stderr `lines(v)`) and `--json` (exit N, stderr
//! empty, stdout `json(v)`); `--json` bytes are additionally pinned as the
//! canonical array (V-2). The two fixture sources are read-only; each test
//! copies one to a temp root and edits documents through
//! `crpg_data::read_document`/`write_document` (Notation).

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::{json, Value};

// ---------------------------------------------------------------------------
// Process harness: the binary as a black box.
// ---------------------------------------------------------------------------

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

/// `campaigns/fixtures/combat_basic`, a read-only fixture source (Notation).
fn basic_source() -> PathBuf {
    cli_dir()
        .join("..")
        .join("..")
        .join("campaigns")
        .join("fixtures")
        .join("combat_basic")
}

/// `crates/crpg-game/tests/fixtures/pages`, a read-only fixture source
/// (Notation).
fn pages_source() -> PathBuf {
    cli_dir()
        .join("..")
        .join("crpg-game")
        .join("tests")
        .join("fixtures")
        .join("pages")
}

/// A fresh unique temp directory for one test, named with the test's own
/// slug; stale leftovers are removed first so a crashed run cannot fake a
/// result.
fn temp_root(slug: &str) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("crpg-vc-{}-{slug}", std::process::id()));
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

/// `basic` (Notation): a temp copy of `campaigns/fixtures/combat_basic`.
fn basic(slug: &str) -> PathBuf {
    let dst = temp_root(slug);
    copy_dir(&basic_source(), &dst);
    dst
}

/// `pages` (Notation): a temp copy of `crates/crpg-game/tests/fixtures/pages`.
fn pages(slug: &str) -> PathBuf {
    let dst = temp_root(slug);
    copy_dir(&pages_source(), &dst);
    dst
}

/// Best-effort cleanup of a temp root after a test.
fn cleanup(path: &Path) {
    let _ = std::fs::remove_dir_all(path);
}

/// A root path as one process argument.
fn arg(path: &Path) -> String {
    path.to_str()
        .expect("temp and fixture paths are Unicode")
        .to_owned()
}

// ---------------------------------------------------------------------------
// The Notation's renderings: `lines(v)` on stderr, `json(v)` on stdout.
// ---------------------------------------------------------------------------

/// `lines(v)`: each diagnostic's `Display` plus one LF, concatenated.
fn lines(diagnostics: &[crpg_data::Diagnostic]) -> Vec<u8> {
    let mut out = Vec::new();
    for diagnostic in diagnostics {
        out.extend_from_slice(diagnostic.to_string().as_bytes());
        out.push(b'\n');
    }
    out
}

/// `json(v)`: `crpg_data::canonical_json` of the diagnostics.
fn json_of(diagnostics: &[crpg_data::Diagnostic]) -> Vec<u8> {
    crpg_data::canonical_json(&diagnostics).expect("diagnostics serialize")
}

/// One diagnostic as its one-element canonical array bytes, so element
/// comparisons need no second definition of equality.
fn element(diagnostic: &crpg_data::Diagnostic) -> Vec<u8> {
    json_of(std::slice::from_ref(diagnostic))
}

/// `D(file, pointer, sev, code, message, fix)` (Notation): one
/// `crpg_data::Diagnostic`; `file: None` renders `<campaign>`, `fix: None` is
/// no suffix.
fn d(
    file: Option<&str>,
    pointer: &str,
    severity: crpg_data::Severity,
    code: crpg_data::DiagnosticCode,
    message: &str,
    suggested_fix: Option<&str>,
) -> crpg_data::Diagnostic {
    crpg_data::Diagnostic {
        file: file.map(|path| path.parse().expect("valid logical path")),
        pointer: pointer.to_owned(),
        severity,
        code,
        message: message.to_owned(),
        suggested_fix: suggested_fix.map(str::to_owned),
    }
}

/// "Exit N with `v`", plain half: exit N, stdout empty, stderr `lines(v)`.
fn assert_plain(out: &Output, code: i32, expected: &[crpg_data::Diagnostic]) {
    assert_eq!(out.status.code(), Some(code), "plain: exit {code}");
    assert!(out.stdout.is_empty(), "plain: stdout empty: {out:?}");
    assert_eq!(out.stderr, lines(expected), "plain: stderr is lines(v)");
}

/// "Exit N with `v`", `--json` half: exit N, stderr empty, stdout `json(v)`.
fn assert_json(out: &Output, code: i32, expected: &[crpg_data::Diagnostic]) {
    assert_eq!(out.status.code(), Some(code), "--json: exit {code}");
    assert!(out.stderr.is_empty(), "--json: stderr empty: {out:?}");
    assert_eq!(out.stdout, json_of(expected), "--json: stdout is json(v)");
}

/// "Exit N with `v`" (Notation): both renderings over the same root.
fn assert_exit_with(root: &Path, code: i32, expected: &[crpg_data::Diagnostic]) {
    let root = arg(root);
    assert_plain(&run(&["validate", &root]), code, expected);
    assert_json(&run(&["validate", "--json", &root]), code, expected);
}

/// Asserts `stdout` is the canonical diagnostic array (V-2) and parses it.
fn parse_canonical(what: &str, stdout: &[u8]) -> Vec<crpg_data::Diagnostic> {
    assert!(!stdout.is_empty(), "{what}: --json output is never empty");
    assert_eq!(
        stdout[0], b'[',
        "{what}: starts with `[` (no BOM, no prose)"
    );
    assert!(!stdout.contains(&b'\r'), "{what}: LF endings only");
    assert_eq!(stdout.last(), Some(&b'\n'), "{what}: exactly one final LF");
    assert!(!stdout.ends_with(b"\n\n"), "{what}: exactly one final LF");
    let diagnostics: Vec<crpg_data::Diagnostic> =
        serde_json::from_slice(stdout).expect("stdout must parse as diagnostics");
    assert_eq!(
        json_of(&diagnostics),
        stdout,
        "{what}: stdout is json(v), the canonical array"
    );
    diagnostics
}

/// The `--json` array of a run that must exit 0 (the contract captures `W`
/// and V4's array this way).
fn capture_array(what: &str, root: &Path) -> Vec<crpg_data::Diagnostic> {
    let root = arg(root);
    let out = run(&["validate", "--json", &root]);
    assert_eq!(out.status.code(), Some(0), "{what}: exit 0");
    assert!(out.stderr.is_empty(), "{what}: no stderr");
    parse_canonical(what, &out.stdout)
}

// ---------------------------------------------------------------------------
// Document edits through `crpg_data::read_document`/`write_document`.
// ---------------------------------------------------------------------------

/// Writes one (new or existing) document of `root` through the data codec:
/// the bytes on disk are exactly what `write_document` writes.
fn install_document(root: &Path, relative: &str, value: &Value) {
    let path = root.join(relative);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("document directory must create");
    }
    let edited = serde_json::to_vec(value).expect("JSON value serializes");
    let document = crpg_data::read_document(&edited).expect("edited document decodes");
    let out = crpg_data::write_document(&document).expect("edited document writes");
    std::fs::write(&path, out).expect("document must write");
}

/// Rewrites one document of `root` in place (Notation): the JSON value is
/// edited, then round-tripped through `read_document`/`write_document`.
fn edit_document(root: &Path, relative: &str, edit: impl FnOnce(&mut Value)) {
    let path = root.join(relative);
    let bytes = std::fs::read(&path).expect("document must read");
    let mut value: Value = serde_json::from_slice(&bytes).expect("document must be JSON");
    edit(&mut value);
    install_document(root, relative, &value);
}

/// `T` (Notation): the triggers document.
const T: &str = "areas/start/triggers.json";

/// `rename(g, j, id)` (Notation): sets graph `g` node `j`'s `call.action_id`.
fn rename(root: &Path, graph: usize, node: usize, action_id: &str) {
    edit_document(root, T, |value| {
        value["graphs"][graph]["nodes"][node]["body"]["call"]["action_id"] = json!(action_id);
    });
}

/// `body(g, j, b)` (Notation): replaces graph `g` node `j`'s body with an
/// `action` body calling `action_id` with `args`.
fn body(root: &Path, graph: usize, node: usize, action_id: &str, args: Value) {
    edit_document(root, T, |value| {
        value["graphs"][graph]["nodes"][node]["body"] = json!({
            "kind": "action",
            "call": { "action_id": action_id, "args": args },
        });
    });
}

/// Sets graph `g` node `j`'s `call.args` (V8, V9).
fn call_args(root: &Path, graph: usize, node: usize, args: Value) {
    edit_document(root, T, |value| {
        value["graphs"][graph]["nodes"][node]["body"]["call"]["args"] = args;
    });
}

/// Sets graph `g`'s `locals` (V4, V5).
fn graph_locals(root: &Path, graph: usize, locals: Value) {
    edit_document(root, T, |value| {
        value["graphs"][graph]["locals"] = locals;
    });
}

/// V4's one `VarDecl`: `VarDecl { name: "fixture.local", value_type: Bool,
/// default: Bool(false), scope: Graph, replicated: None }`.
fn graph_local_decl() -> Value {
    json!([{
        "name": "fixture.local",
        "value_type": "bool",
        "default": { "type": "bool", "value": false },
        "scope": "graph",
        "replicated": null,
    }])
}

/// `SAY` (V6, T193 C11's input): `pages` plus `actions/mygame.json`
/// (`ActionsDocument { namespace: "mygame", actions: [mygame.say, no
/// parameters], everything else empty }`) and `rename(0, 0, "mygame.say")`.
fn say(slug: &str) -> PathBuf {
    let root = pages(slug);
    install_document(
        &root,
        "actions/mygame.json",
        &json!({
            "schema": "crpg.actions/1",
            "namespace": "mygame",
            "actions": [{ "action_id": "mygame.say", "parameters": [] }],
            "checks": [],
            "operations": [],
            "triggers": [],
        }),
    );
    rename(&root, 0, 0, "mygame.say");
    root
}

// ---------------------------------------------------------------------------
// The Notation's constants.
// ---------------------------------------------------------------------------

/// `IMPLICIT` (Notation): compile's only finding for
/// `campaigns/fixtures/combat_basic`.
fn implicit() -> crpg_data::Diagnostic {
    d(
        Some("campaign.json"),
        "/players",
        crpg_data::Severity::Warning,
        crpg_data::DiagnosticCode::ImplicitSeatPlan,
        "no players: one slot controls the side of encounter 0000000000000000000000000N's first participant",
        Some("set players to choose what each player controls"),
    )
}

/// `DECL` (V4): `NX(T, "/graphs/1/locals/0/scope", "world and graph variables
/// have no store", "none")`, and `NX(file, pointer, status, owner)` is
/// `D(file, pointer, Warning, NotExecuted, "<status>; owner: <owner>", "keep
/// it for a later engine version, or remove it")`.
fn decl() -> crpg_data::Diagnostic {
    d(
        Some(T),
        "/graphs/1/locals/0/scope",
        crpg_data::Severity::Warning,
        crpg_data::DiagnosticCode::NotExecuted,
        "world and graph variables have no store; owner: none",
        Some("keep it for a later engine version, or remove it"),
    )
}

// ---------------------------------------------------------------------------
// Tests (T199c's V1..V6, V8, V9; V7 and V10 are `main.rs` unit tests).
// ---------------------------------------------------------------------------

/// V1 `campaign_with_players_validates_silent_and_empty`: `basic` with
/// `campaign.json` `players = [{slot: "one", controls:
/// ["0000000000000000000000000E"]}]` is the clean path (V-1's order and V-2's
/// renderings say nothing yet: no findings). A finding here: stop and report.
#[test]
fn campaign_with_players_validates_silent_and_empty_contract() {
    let root = basic("v1-players");
    edit_document(&root, "campaign.json", |value| {
        value["players"] = json!([{
            "slot": "one",
            "controls": ["0000000000000000000000000E"],
        }]);
    });
    let root_arg = arg(&root);
    let plain = run(&["validate", &root_arg]);
    assert_eq!(plain.status.code(), Some(0), "plain: exit 0");
    assert!(plain.stdout.is_empty(), "plain: stdout empty");
    assert!(plain.stderr.is_empty(), "plain: stderr empty");
    let json = run(&["validate", "--json", &root_arg]);
    assert_eq!(json.status.code(), Some(0), "--json: exit 0");
    assert!(json.stderr.is_empty(), "--json: stderr empty");
    assert_eq!(
        json.stdout.as_slice(),
        b"[]\n",
        "--json: stdout exactly []\\n"
    );
    cleanup(&root);
}

/// V2 `shipped_campaign_prints_one_implicit_seat_warning_exit_0`: the
/// checked-in `campaigns/fixtures/combat_basic` exits 0 with `[IMPLICIT]`
/// (Reading 4: every shipped campaign now prints `IMPLICIT` and exits 0).
#[test]
fn shipped_campaign_prints_one_implicit_seat_warning_exit_0_contract() {
    assert_exit_with(&basic_source(), 0, &[implicit()]);
}

/// V3 `unknown_operation_id_is_refused_at_its_position` (AT12b, V-1/V-3):
/// `W` is the `--json` array of unedited `pages` (exit 0, every element a
/// warning), then `rename(1, 0, "combat.no_such_operation")` exits 1 with
/// `W ++ [D(...)]`: one error at its pointer in the triggers document,
/// appended after every warning in compile's order (Reading 4).
#[test]
fn unknown_operation_id_is_refused_at_its_position_contract() {
    let root = pages("v3-unknown-operation");
    let mut expected = capture_array("v3 W (unedited pages)", &root);
    assert!(
        expected
            .iter()
            .all(|diagnostic| matches!(diagnostic.severity, crpg_data::Severity::Warning)),
        "every element of W is a warning"
    );
    rename(&root, 1, 0, "combat.no_such_operation");
    expected.push(d(
        Some(T),
        "/graphs/1/nodes/0/body/call/action_id",
        crpg_data::Severity::Error,
        crpg_data::DiagnosticCode::UnknownAction,
        "page 0000000000000000000000P100 node 0000000000000000000000P101 calls \"combat.no_such_operation\", which no engine operation or page action provides",
        Some("call an engine operation such as rest.take, or a page action such as quest.set"),
    ));
    assert_exit_with(&root, 1, &expected);
    cleanup(&root);
}

/// V4 `bare_graph_variable_is_one_warning_exit_0` (A2.2, V-3): `pages` with
/// graph 1's `locals = [VarDecl { name: "fixture.local", value_type: Bool,
/// default: Bool(false), scope: Graph, replicated: None }]` exits 0; the array
/// holds `DECL` exactly once, and removing it leaves `W` (the unedited array,
/// order preserved). The plain rendering is the Notation's "Exit 0 with `v`"
/// of that same array (V-2).
#[test]
fn bare_graph_variable_is_one_warning_exit_0_contract() {
    let root = pages("v4-graph-local");
    let w = capture_array("v4 W (unedited pages)", &root);
    graph_locals(&root, 1, graph_local_decl());
    let array = capture_array("v4 array", &root);
    let decl_bytes = element(&decl());
    assert_eq!(
        array
            .iter()
            .map(element)
            .filter(|e| *e == decl_bytes)
            .count(),
        1,
        "the array holds DECL exactly once"
    );
    let without: Vec<Vec<u8>> = array
        .iter()
        .map(element)
        .filter(|e| *e != decl_bytes)
        .collect();
    let w_bytes: Vec<Vec<u8>> = w.iter().map(element).collect();
    assert_eq!(without, w_bytes, "removing DECL leaves W");
    let root_arg = arg(&root);
    assert_plain(&run(&["validate", &root_arg]), 0, &array);
    cleanup(&root);
}

/// V5 `page_naming_a_graph_variable_is_refused_at_its_position` (AT12b,
/// `tasks/T194.md:919–921`, V-3): V4's files plus `body(1, 0, action
/// "var.no_such_operation", args {"name": Text("fixture.local"), "value":
/// Bool(true)})` exit 1 with `V4's array ++ [D(...), D(...)]` — the unknown
/// action id and the `Graph` variable argument, each at its pointer in the
/// triggers document, in that order after V4's array (Reading 4).
#[test]
fn page_naming_a_graph_variable_is_refused_at_its_position_contract() {
    let root = pages("v5-graph-variable-argument");
    graph_locals(&root, 1, graph_local_decl());
    let mut expected = capture_array("v5 V4's array", &root);
    body(
        &root,
        1,
        0,
        "var.no_such_operation",
        json!({
            "name": { "type": "text", "value": "fixture.local" },
            "value": { "type": "bool", "value": true },
        }),
    );
    expected.push(d(
        Some(T),
        "/graphs/1/nodes/0/body/call/action_id",
        crpg_data::Severity::Error,
        crpg_data::DiagnosticCode::UnknownAction,
        "page 0000000000000000000000P100 node 0000000000000000000000P101 calls \"var.no_such_operation\", which no engine operation or page action provides",
        Some("call an engine operation such as rest.take, or a page action such as quest.set"),
    ));
    expected.push(d(
        Some(T),
        "/graphs/1/nodes/0/body/call/args/name",
        crpg_data::Severity::Error,
        crpg_data::DiagnosticCode::UnsupportedVariableScope,
        "page 0000000000000000000000P100 node 0000000000000000000000P101 argument name names graph variable \"fixture.local\", which has no store",
        Some("declare the variable with campaign or area scope, or remove the argument that names it"),
    ));
    assert_exit_with(&root, 1, &expected);
    cleanup(&root);
}

/// V6 `unbound_page_action_is_one_unknown_action_diagnostic` (V-2's
/// `CompileError::Pages` mapping, Reading 5): `SAY` exits 1 with exactly
/// `[D(None, "", Error, UnknownAction, "event pages refused:
/// 0000000000000000000000P000 unknown_action at /nodes/0/body/call/action_id",
/// None)]` — one diagnostic per `Pages` problem at `<campaign>`, the problem
/// word (`w`, the text before the first `" at "`) mapping to `UnknownAction`.
/// Compile returning anything but `Pages` with exactly this one problem: stop
/// and report.
#[test]
fn unbound_page_action_is_one_unknown_action_diagnostic_contract() {
    let root = say("v6-unbound-page-action");
    let expected = [d(
        None,
        "",
        crpg_data::Severity::Error,
        crpg_data::DiagnosticCode::UnknownAction,
        "event pages refused: 0000000000000000000000P000 unknown_action at /nodes/0/body/call/action_id",
        None,
    )];
    assert_exit_with(&root, 1, &expected);
    cleanup(&root);
}

/// V8 `page_argument_name_not_an_identifier_is_invalid_action_call` (Reading
/// 5's `invalid_identifier` class): `SAY` with graph 0 node 0's `call.args` =
/// `{"": Bool(true)}` exits 1 with `[D(None, "", Error, InvalidActionCall,
/// "event pages refused: 0000000000000000000000P000 invalid_identifier at
/// /nodes/0/body/call/args/", None)]` — the empty argument name makes the
/// pointer end at `args/`, and the `invalid_identifier` word maps to
/// `InvalidActionCall` (V10's table).
#[test]
fn page_argument_name_not_an_identifier_is_invalid_action_call_contract() {
    let root = say("v8-empty-argument-name");
    call_args(
        &root,
        0,
        0,
        json!({ "": { "type": "bool", "value": true } }),
    );
    let expected = [d(
        None,
        "",
        crpg_data::Severity::Error,
        crpg_data::DiagnosticCode::InvalidActionCall,
        "event pages refused: 0000000000000000000000P000 invalid_identifier at /nodes/0/body/call/args/",
        None,
    )];
    assert_exit_with(&root, 1, &expected);
    cleanup(&root);
}

/// V9 `page_call_over_32_arguments_is_invalid_action_call` (Reading 5's
/// `limit_exceeded` class): `SAY` with graph 0 node 0's `call.args` 33 entries
/// `a00` … `a32`, each `Bool(true)`, exits 1 with `[D(None, "", Error,
/// InvalidActionCall, "event pages refused: 0000000000000000000000P000
/// limit_exceeded at /nodes/0/body/call/args", None)]` — the limit word maps to
/// `InvalidActionCall` and names the args object itself (V10's table).
#[test]
fn page_call_over_32_arguments_is_invalid_action_call_contract() {
    let root = say("v9-over-32-arguments");
    let mut args = serde_json::Map::new();
    for index in 0..33 {
        args.insert(
            format!("a{index:02}"),
            json!({ "type": "bool", "value": true }),
        );
    }
    call_args(&root, 0, 0, Value::Object(args));
    let expected = [d(
        None,
        "",
        crpg_data::Severity::Error,
        crpg_data::DiagnosticCode::InvalidActionCall,
        "event pages refused: 0000000000000000000000P000 limit_exceeded at /nodes/0/body/call/args",
        None,
    )];
    assert_exit_with(&root, 1, &expected);
    cleanup(&root);
}
