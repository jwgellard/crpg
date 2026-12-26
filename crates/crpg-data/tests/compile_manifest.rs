#![forbid(unsafe_code)]

use crpg_data::{
    campaign_document_path, canonical_json, validate_files, Diagnostic, DiagnosticCode, Severity,
    SourcePath,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

type Files = BTreeMap<SourcePath, Vec<u8>>;

fn crate_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn fixtures_dir() -> PathBuf {
    crate_root().join("tests/fixtures")
}

fn read(relative: &str) -> Vec<u8> {
    fs::read(crate_root().join(relative)).unwrap_or_else(|error| panic!("read {relative}: {error}"))
}

fn diagnostic(
    file: Option<&str>,
    pointer: &str,
    severity: Severity,
    code: DiagnosticCode,
    message: String,
    suggested_fix: Option<&str>,
) -> Diagnostic {
    Diagnostic {
        file: file.map(|value| value.parse().unwrap()),
        pointer: pointer.to_string(),
        severity,
        code,
        message,
        suggested_fix: suggested_fix.map(str::to_string),
    }
}

fn nx(file: &str, pointer: &str, status: &str, owner: &str) -> Diagnostic {
    diagnostic(
        Some(file),
        pointer,
        Severity::Warning,
        DiagnosticCode::NotExecuted,
        format!("{status}; owner: {owner}"),
        Some("keep it for a later engine version, or remove it"),
    )
}

fn trig() -> Diagnostic {
    diagnostic(
        Some("areas/start/triggers.json"),
        "/graphs/0/entry/kind",
        Severity::Error,
        DiagnosticCode::UnsupportedTrigger,
        "page 00000000000000000000000006 has a area_enter trigger; this engine runs only death and quest_state_change pages".to_string(),
        Some("set the trigger to death or quest_state_change, or remove the page"),
    )
}

fn seat(area: &str) -> Diagnostic {
    diagnostic(
        Some("campaign.json"),
        "/players",
        Severity::Error,
        DiagnosticCode::MissingSeatPlan,
        format!("no players, and entry area {area} has no encounter to take the party from"),
        Some("set players: the slots and the creature placements each controls"),
    )
}

fn one() -> Vec<Diagnostic> {
    vec![trig(), seat("00000000000000000000000003")]
}

fn migration_compile() -> Vec<Diagnostic> {
    let mut findings = one();
    findings.push(nx(
        "quests/migrated.json",
        "/states/1/terminal",
        "no run time reads terminal; only validation does",
        "T057",
    ));
    findings
}

fn broken_tail() -> Vec<Diagnostic> {
    vec![
        nx(
            "areas/start/area.json",
            "/ambience",
            "no client plays ambience",
            "none",
        ),
        nx(
            "areas/start/area.json",
            "/neighbours",
            "no run time travels to a neighbour",
            "F11",
        ),
        trig(),
        seat("000000000000000000000000W4"),
        nx(
            "creatures/creature.json",
            "/inventory",
            "no run time reads a creature's inventory",
            "F3",
        ),
        nx("dialogue/broken.json", "", "no engine plays dialogue", "F8"),
        nx(
            "variables/campaign_state.json",
            "/variables/0/scope",
            "campaign variables are not read or written until var.set",
            "F4",
        ),
    ]
}

fn old_broken() -> Vec<Diagnostic> {
    vec![
        diagnostic(
            Some("areas/start/area.json"),
            "/ambience",
            Severity::Error,
            DiagnosticCode::MissingAsset,
            "asset key \"assets/missing.ogg\" is not in assets.lock".to_string(),
            Some("add the asset to assets.lock or fix the key"),
        ),
        diagnostic(
            Some("areas/start/area.json"),
            "/neighbours/0",
            Severity::Error,
            DiagnosticCode::DanglingReference,
            "dangling area neighbour reference to 000000000000000000000000W5".to_string(),
            Some("point at an existing object id or create the target"),
        ),
        diagnostic(
            Some("areas/start/placements.json"),
            "/area",
            Severity::Error,
            DiagnosticCode::AggregateOwnerMismatch,
            "placements owner 00000000000000000000000002 does not match the required owner 00000000000000000000000003".to_string(),
            Some("set the owner to the sibling or root id"),
        ),
        diagnostic(
            Some("areas/start/placements.json"),
            "/placements/0/prefab",
            Severity::Error,
            DiagnosticCode::WrongReferenceKind,
            "wrong kind for placement prefab reference to 00000000000000000000000002: found world, expected creature or item or prop".to_string(),
            Some("point at an object of the expected kind"),
        ),
        diagnostic(
            Some("areas/start/triggers.json"),
            "/graphs/0/edges/0/port",
            Severity::Error,
            DiagnosticCode::GraphPortMismatch,
            "edge port true is not allowed for wait source node".to_string(),
            Some("use the port allowed by the source node body"),
        ),
        diagnostic(
            Some("campaign.json"),
            "/entry/area",
            Severity::Error,
            DiagnosticCode::DanglingReference,
            "dangling entry area reference to 000000000000000000000000W4".to_string(),
            Some("point at an existing object id or create the target"),
        ),
        diagnostic(
            Some("campaign.json"),
            "/entry/world",
            Severity::Error,
            DiagnosticCode::WrongReferenceKind,
            "wrong kind for entry world reference to 00000000000000000000000003: found area, expected world".to_string(),
            Some("point at an object of the expected kind"),
        ),
        diagnostic(
            Some("creatures/creature.json"),
            "/faction",
            Severity::Error,
            DiagnosticCode::WrongReferenceKind,
            "wrong kind for creature faction reference to 00000000000000000000000004: found creature, expected faction".to_string(),
            Some("point at an object of the expected kind"),
        ),
        diagnostic(
            Some("creatures/creature.json"),
            "/inventory/0",
            Severity::Error,
            DiagnosticCode::DanglingReference,
            "dangling creature inventory item reference to 000000000000000000000000W6".to_string(),
            Some("point at an existing object id or create the target"),
        ),
        diagnostic(
            Some("creatures/z-duplicate.json"),
            "/slug",
            Severity::Error,
            DiagnosticCode::DuplicateSlug,
            "duplicate slug \"creature\" for creature (first at creatures/creature.json/slug)".to_string(),
            Some("rename the later slug to a unique value within its type"),
        ),
        diagnostic(
            Some("dialogue/broken.json"),
            "/nodes/0/body/text_key",
            Severity::Error,
            DiagnosticCode::MissingLocaleKey,
            "locale key \"fixture.missing-key\" is missing from locale \"en\"".to_string(),
            Some("add \"fixture.missing-key\" to locale \"en\""),
        ),
        diagnostic(
            Some("dialogue/broken.json"),
            "/nodes/1",
            Severity::Error,
            DiagnosticCode::UnreachableNode,
            "dialogue node 0000000000000000000000000P is unreachable from the entry".to_string(),
            Some("connect the node from the entry or remove it"),
        ),
        diagnostic(
            Some("quests/broken.json"),
            "/entry",
            Severity::Error,
            DiagnosticCode::QuestNoCompletionPath,
            "quest has no reachable terminal state".to_string(),
            Some("add a transition path to a terminal state"),
        ),
        diagnostic(
            Some("variables/campaign_state.json"),
            "/variables/0/default",
            Severity::Error,
            DiagnosticCode::ValueTypeMismatch,
            "variable \"broken\" declares integer but the default is bool".to_string(),
            Some("change the default value or the declared type"),
        ),
    ]
}

fn parse_diagnostics(bytes: &[u8]) -> Vec<Diagnostic> {
    serde_json::from_slice(bytes).expect("diagnostics snapshot")
}

fn collect_root(root: &Path) -> Files {
    let mut files = Files::new();
    walk(root, "", &mut files);
    files
}

fn walk(dir: &Path, prefix: &str, files: &mut Files) {
    let mut entries: Vec<_> = fs::read_dir(dir)
        .unwrap_or_else(|error| panic!("list {}: {error}", dir.display()))
        .map(|entry| entry.expect("directory entry"))
        .collect();
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let name = entry.file_name().into_string().expect("UTF-8 fixture name");
        let logical = if prefix.is_empty() {
            name
        } else {
            format!("{prefix}/{name}")
        };
        let path = entry.path();
        if entry.file_type().expect("fixture file type").is_dir() {
            walk(&path, &logical, files);
        } else if let Some(source) = campaign_document_path(&logical).expect("fixture path") {
            files.insert(
                source,
                fs::read(&path).unwrap_or_else(|error| panic!("read {logical}: {error}")),
            );
        }
    }
}

#[test]
fn compile_manifest_is_three_diagnostics_rows() {
    let compile: Value =
        serde_json::from_slice(&read("tests/fixtures/compile_expected.json")).expect("manifest");
    assert_eq!(
        compile,
        json!([
            {"expect": "diagnostics", "root": "broken_references",
             "snapshot": "tests/snapshots/broken_references.compile.json"},
            {"expect": "diagnostics", "root": "migration_v1/campaign",
             "snapshot": "tests/snapshots/migration_v1_campaign.compile.json"},
            {"expect": "diagnostics", "root": "one_area_one_creature",
             "snapshot": "tests/snapshots/one_area_one_creature.compile.json"},
        ])
    );
    let expected: Value =
        serde_json::from_slice(&read("tests/fixtures/expected.json")).expect("expected manifest");
    let compile_roots: Vec<&str> = compile
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["root"].as_str().unwrap())
        .collect();
    let expected_roots: Vec<&str> = expected
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["root"].as_str().unwrap())
        .collect();
    assert_eq!(compile_roots, expected_roots);
}

#[test]
fn compile_snapshots_are_the_listed_findings() {
    let one_snapshot = read("tests/snapshots/one_area_one_creature.compile.json");
    assert_eq!(canonical_json(&one()).unwrap(), one_snapshot);

    let migration_snapshot = read("tests/snapshots/migration_v1_campaign.compile.json");
    assert_eq!(
        canonical_json(&migration_compile()).unwrap(),
        migration_snapshot
    );

    let old_bytes = read("tests/snapshots/broken_references.diagnostics.json");
    let old_diagnostics = parse_diagnostics(&old_bytes);
    let old = old_broken();
    assert_eq!(
        old_diagnostics, old,
        "the diagnostics snapshot equals the 14 literal OLD findings"
    );
    let mut broken = old.clone();
    broken.extend(broken_tail());
    let broken_snapshot = read("tests/snapshots/broken_references.compile.json");
    assert_eq!(canonical_json(&broken).unwrap(), broken_snapshot);
    let parsed: Vec<Diagnostic> = parse_diagnostics(&broken_snapshot);
    assert_eq!(&parsed[..old.len()], old.as_slice());
}

#[test]
fn existing_data_manifest_and_snapshot_are_untouched() {
    let expected: Value =
        serde_json::from_slice(&read("tests/fixtures/expected.json")).expect("expected manifest");
    assert_eq!(
        expected,
        json!([
            {"expect": "diagnostics", "root": "broken_references",
             "snapshot": "tests/snapshots/broken_references.diagnostics.json"},
            {"expect": "clean", "root": "migration_v1/campaign", "snapshot": null},
            {"expect": "clean", "root": "one_area_one_creature", "snapshot": null},
        ])
    );
    let snapshot_bytes = read("tests/snapshots/broken_references.diagnostics.json");
    let diagnostics = parse_diagnostics(&snapshot_bytes);
    assert_eq!(diagnostics.len(), 14);
    assert_eq!(
        canonical_json(&diagnostics).unwrap(),
        snapshot_bytes,
        "the diagnostics snapshot stays canonical"
    );
}

#[test]
fn data_manifest_drives_validate_files_over_every_root() {
    let expected: Value =
        serde_json::from_slice(&read("tests/fixtures/expected.json")).expect("expected manifest");
    let engine: semver::Version = "0.1.0".parse().unwrap();
    for row in expected.as_array().unwrap() {
        let root = row["root"].as_str().unwrap();
        let files = collect_root(&fixtures_dir().join(root));
        assert!(!files.is_empty(), "{root}");
        let found = validate_files(&files, &engine);
        match row["expect"].as_str().unwrap() {
            "clean" => assert_eq!(found, Vec::new(), "{root}"),
            "diagnostics" => {
                let snapshot = row["snapshot"].as_str().unwrap();
                assert_eq!(canonical_json(&found).unwrap(), read(snapshot), "{root}");
            }
            other => panic!("unknown expectation {other} for {root}"),
        }
    }
}
