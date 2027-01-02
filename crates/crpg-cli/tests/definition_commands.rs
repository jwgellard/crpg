//! End-to-end tests for T199d: the combat commands on the compiled definition.
//!
//! These drive the built binary — `env!("CARGO_BIN_EXE_crpgc")` — as a black
//! box through `std::process::Command`, asserting exit codes and exact stream
//! bytes. Fixture campaigns are read-only sources copied to private temp roots
//! before any document edit, which goes through `crpg_data::read_document`
//! and `crpg_data::write_document`. The `Load` expectation is derived from
//! `crpg_game::compile` on the same tree read through `crpg_persist`'s walker
//! (T199d D7), never captured from the binary.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use crpg_data::{
    ActionSignature, ActionsDocument, Diagnostic, DiagnosticCode, Document, NodeBody, Severity,
    SourcePath,
};

/// `ENGINE`: the compile-time package version text.
const ENGINE: &str = env!("CARGO_PKG_VERSION");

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

/// `crates/crpg-data/tests/fixtures`.
fn data_fixtures() -> PathBuf {
    cli_dir()
        .join("..")
        .join("crpg-data")
        .join("tests")
        .join("fixtures")
}

/// A fresh unique temp directory for one test.
fn temp_root(name: &str) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!(
        "crpg-definition-commands-{}-{name}",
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

/// A path as one process argument.
fn arg(path: &Path) -> String {
    path.to_str()
        .expect("fixture and temp paths are Unicode")
        .to_owned()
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

/// `lines(v)`: each diagnostic's `Display` plus one LF, concatenated.
fn lines(diagnostics: &[Diagnostic]) -> Vec<u8> {
    let mut out = Vec::new();
    for diagnostic in diagnostics {
        out.extend_from_slice(diagnostic.to_string().as_bytes());
        out.push(b'\n');
    }
    out
}

/// `D(file, pointer, sev, code, message, fix)`.
fn d(
    file: Option<&str>,
    pointer: &str,
    severity: Severity,
    code: DiagnosticCode,
    message: &str,
    fix: Option<&str>,
) -> Diagnostic {
    Diagnostic {
        file: file.map(|path| path.parse().expect("valid logical path")),
        pointer: pointer.to_owned(),
        severity,
        code,
        message: message.to_owned(),
        suggested_fix: fix.map(str::to_owned),
    }
}

/// `ONE`: compile's findings for `one_area_one_creature` (T199c Notation).
fn one() -> Vec<Diagnostic> {
    vec![
        d(
            Some("areas/start/triggers.json"),
            "/graphs/0/entry/kind",
            Severity::Error,
            DiagnosticCode::UnsupportedTrigger,
            "page 00000000000000000000000006 has a area_enter trigger; this engine runs only death and quest_state_change pages",
            Some("set the trigger to death or quest_state_change, or remove the page"),
        ),
        d(
            Some("campaign.json"),
            "/players",
            Severity::Error,
            DiagnosticCode::MissingSeatPlan,
            "no players, and entry area 00000000000000000000000003 has no encounter to take the party from",
            Some("set players: the slots and the creature placements each controls"),
        ),
    ]
}

/// V6's `SAY` tree: `pages` plus `actions/mygame.json` and `rename(0, 0,
/// "mygame.say")`.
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

/// The shared walker's limits, a field copy of `crpg_data::CAMPAIGN_LIMITS`.
fn walk_limits() -> crpg_persist::WalkLimits {
    let limits = crpg_data::CAMPAIGN_LIMITS;
    crpg_persist::WalkLimits {
        file_bytes: limits.file_bytes,
        entries: limits.entries,
        depth: limits.depth,
        total_bytes: limits.total_bytes,
    }
}

/// Runs the three combat commands against one refusal root and checks each
/// prints exactly `expected` on stderr with exit 1 and empty stdout.
fn assert_each_command_refuses(root: &Path, replay: &Path, golden: &Path, expected: &[u8]) {
    let root = arg(root);
    let replay = arg(replay);
    let golden = arg(golden);
    let commands: [(&str, Vec<&str>); 3] = [
        (
            "replay",
            vec!["replay", &replay, "--campaign", &root, "--golden", &golden],
        ),
        ("demo", vec!["demo", &replay, "--campaign", &root]),
        ("play", vec!["play", "--campaign", &root]),
    ];
    for (name, args) in commands {
        let out = run(&args);
        assert_eq!(out.status.code(), Some(1), "{name} exit 1: {out:?}");
        assert!(out.stdout.is_empty(), "{name} stdout empty: {out:?}");
        assert_eq!(out.stderr, expected, "{name} stderr is exact");
    }
}

#[test]
fn play_on_a_compile_refused_campaign_prints_its_findings() {
    let root = data_fixtures().join("one_area_one_creature");
    let root = arg(&root);
    let out = run(&["play", "--campaign", &root]);
    assert_eq!(out.status.code(), Some(1), "play exit 1: {out:?}");
    assert!(out.stdout.is_empty(), "play stdout empty: {out:?}");
    assert_eq!(out.stderr, lines(&one()), "play stderr is lines(ONE)");
}

#[test]
fn a_validate_warning_still_refuses_play() {
    let root = copy_basic("validate-warning");
    edit_document(&root, "abilities/strike.json", |document| {
        let Document::Ability(ability) = document else {
            panic!("expected ability document");
        };
        ability.recovery_ticks = Some(1);
    });
    let root = arg(&root);
    let out = run(&["play", "--campaign", &root]);
    assert_eq!(out.status.code(), Some(1), "play exit 1: {out:?}");
    assert!(out.stdout.is_empty(), "play stdout empty: {out:?}");
    let expected = vec![d(
        Some("abilities/strike.json"),
        "/recovery_ticks",
        Severity::Warning,
        DiagnosticCode::RealTimeFieldsWithoutRoundTicks,
        "ability 0000000000000000000000000K declares real-time fields but ruleset 0000000000000000000000000J has no round_ticks",
        Some("add round_ticks to the ruleset or remove the real-time fields"),
    )];
    assert_eq!(out.stderr, lines(&expected));
}

#[test]
fn each_combat_command_prints_each_compile_refusal() {
    let dir = temp_root("compile-refusals");
    let missing_replay = dir.join("r.replay");
    let missing_golden = dir.join("g.golden");
    assert!(!missing_replay.exists());
    assert!(!missing_golden.exists());

    // Load: `basic` with its engine range rewritten to an impossible one.
    let load_root = copy_basic("compile-refusal-load");
    let campaign_path = load_root.join("campaign.json");
    let text = std::fs::read_to_string(&campaign_path).expect("campaign reads");
    assert!(
        text.contains(">=0.1.0, <1.0.0"),
        "fixture pins its engine range"
    );
    std::fs::write(&campaign_path, text.replace(">=0.1.0, <1.0.0", ">=99.0.0"))
        .expect("rewritten campaign writes");
    let files: BTreeMap<SourcePath, Vec<u8>> = crpg_persist::walk_campaign(
        &crpg_persist::RealFs,
        &load_root,
        &walk_limits(),
        crpg_data::campaign_document_path,
    )
    .expect("the edited root walks");
    let l = match crpg_game::compile(&files, ENGINE) {
        Err(crpg_game::CompileError::Load(error)) => crpg_data::diagnostic_for_data_error(&error),
        _ => panic!("expected CompileError::Load on the impossible engine root"),
    };
    assert_eq!(l.code, DiagnosticCode::EngineIncompatible);
    assert_each_command_refuses(&load_root, &missing_replay, &missing_golden, &lines(&[l]));

    // Invalid: `one_area_one_creature`.
    let invalid_root = data_fixtures().join("one_area_one_creature");
    assert_each_command_refuses(
        &invalid_root,
        &missing_replay,
        &missing_golden,
        &lines(&one()),
    );

    // Pages: V6's `SAY` tree.
    let pages_root = say_fixture("compile-refusal-pages");
    let pages_expected = lines(&[d(
        None,
        "",
        Severity::Error,
        DiagnosticCode::UnknownAction,
        "event pages refused: 0000000000000000000000P000 unknown_action at /nodes/0/body/call/action_id",
        None,
    )]);
    assert_each_command_refuses(
        &pages_root,
        &missing_replay,
        &missing_golden,
        &pages_expected,
    );

    cleanup(&load_root);
    cleanup(&pages_root);
    cleanup(&dir);
}
