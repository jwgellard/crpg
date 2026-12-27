//! End-to-end tests for T217a: the ten `crpgc new` document families.
//!
//! These drive the built binary — `env!("CARGO_BIN_EXE_crpgc")` — as a black
//! box through `std::process::Command`, asserting exit codes and exact stream
//! bytes. Every template's expected canonical bytes are written by hand from
//! T217 B5, never captured from program output. Each family is installed in a
//! private copy of `one_area_one_creature` and validated through the shipped
//! binary against compile's `ONE` snapshot (T199c); the checked-in tree is
//! never mutated.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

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

/// Runs `crpgc` with Unicode `args` in `dir`.
fn run_in(dir: &Path, args: &[&str]) -> Output {
    Command::new(crpgc())
        .args(args)
        .current_dir(dir)
        .output()
        .expect("spawning crpgc must succeed")
}

/// The `crpg-cli` crate directory, without depending on the working dir.
fn cli_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// The `crpg-data` crate directory: fixtures live here.
fn data_dir() -> PathBuf {
    cli_dir()
        .join("..")
        .join("crpg-data")
        .canonicalize()
        .expect("crpg-data crate dir must exist")
}

/// T010's clean fixture campaign root, consumed read-only except for copies.
fn valid_root() -> PathBuf {
    data_dir()
        .join("tests")
        .join("fixtures")
        .join("one_area_one_creature")
}

/// `ONE`: compile's findings for `one_area_one_creature` (T199c Notation).
fn one() -> Vec<crpg_data::Diagnostic> {
    let bytes = std::fs::read(
        data_dir()
            .join("tests")
            .join("snapshots")
            .join("one_area_one_creature.compile.json"),
    )
    .expect("ONE compile snapshot must exist");
    serde_json::from_slice(&bytes).expect("ONE compile snapshot must parse")
}

/// A fresh unique temp directory for one test. Tests run in parallel, so the
/// name carries the test's own slug; stale leftovers are removed first so a
/// crashed run cannot fake a result.
fn temp_root(name: &str) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("crpg-new-kinds-{}-{name}", std::process::id()));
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

const NEW_USAGE: &str = "crpgc: usage: crpgc new <type> --slug <s> --id <id> [--entry-id <id>]\n";

/// The `MIN` argv table from T217 Tests, one row per B1 word.
const MIN: [(&str, &[&str]); 15] = [
    (
        "world",
        &["--slug", "vale", "--id", "00000000000000000000000021"],
    ),
    (
        "area",
        &["--slug", "cave", "--id", "00000000000000000000000022"],
    ),
    (
        "faction",
        &["--slug", "wolves", "--id", "00000000000000000000000023"],
    ),
    (
        "outcome-table",
        &["--slug", "odds", "--id", "00000000000000000000000024"],
    ),
    (
        "effect",
        &[
            "--slug",
            "bless",
            "--id",
            "00000000000000000000000025",
            "--modifier-id",
            "00000000000000000000000026",
        ],
    ),
    (
        "ability",
        &[
            "--slug",
            "strike",
            "--id",
            "00000000000000000000000027",
            "--outcome-table",
            "00000000000000000000000024",
        ],
    ),
    (
        "ruleset",
        &[
            "--slug",
            "house",
            "--id",
            "00000000000000000000000028",
            "--pool-id",
            "00000000000000000000000029",
            "--ability",
            "00000000000000000000000027",
        ],
    ),
    (
        "encounter",
        &[
            "--slug",
            "ambush",
            "--id",
            "00000000000000000000000030",
            "--rules",
            "00000000000000000000000028",
            "--with",
            "00000000000000000000000005",
        ],
    ),
    ("variable", &["--campaign", "00000000000000000000000001"]),
    ("actions", &["--slug", "mygame"]),
    (
        "creature",
        &["--slug", "gadwall", "--id", "00000000000000000000000011"],
    ),
    (
        "item",
        &["--slug", "gadwall", "--id", "00000000000000000000000011"],
    ),
    (
        "prop",
        &["--slug", "gadwall", "--id", "00000000000000000000000011"],
    ),
    (
        "dialogue",
        &[
            "--slug",
            "parley",
            "--id",
            "00000000000000000000000013",
            "--entry-id",
            "00000000000000000000000014",
        ],
    ),
    (
        "quest",
        &[
            "--slug",
            "parley",
            "--id",
            "00000000000000000000000013",
            "--entry-id",
            "00000000000000000000000014",
        ],
    ),
];

fn min_args(word: &str) -> &'static [&'static str] {
    MIN.iter()
        .find(|(candidate, _)| *candidate == word)
        .map(|(_, args)| *args)
        .unwrap_or_else(|| panic!("MIN has no row for {word}"))
}

fn run_min(word: &str) -> Output {
    let mut argv = vec!["new", word];
    argv.extend_from_slice(min_args(word));
    run(&argv)
}

/// Independently specified canonical bytes of `crpgc new world --slug vale --id U21`.
const EXPECTED_WORLD: &str = "{\n  \"areas\": [],\n  \"id\": \"00000000000000000000000021\",\n  \"name\": \"world.vale.name\",\n  \"schema\": \"crpg.world/1\",\n  \"slug\": \"vale\",\n  \"variables\": []\n}\n";

/// Independently specified canonical bytes of `crpgc new area --slug cave --id U22`.
const EXPECTED_AREA: &str = "{\n  \"ambience\": null,\n  \"bounds\": {\n    \"max\": [\n      1048576,\n      262144,\n      1048576\n    ],\n    \"min\": [\n      0,\n      0,\n      0\n    ]\n  },\n  \"id\": \"00000000000000000000000022\",\n  \"name\": \"area.cave.name\",\n  \"neighbours\": [],\n  \"schema\": \"crpg.area/1\",\n  \"slug\": \"cave\"\n}\n";

/// Independently specified canonical bytes of `crpgc new faction --slug wolves --id U23`.
const EXPECTED_FACTION: &str = "{\n  \"id\": \"00000000000000000000000023\",\n  \"name\": \"faction.wolves.name\",\n  \"relations\": [],\n  \"schema\": \"crpg.faction/1\",\n  \"slug\": \"wolves\"\n}\n";

/// Independently specified canonical bytes of `crpgc new outcome-table --slug odds --id U24`.
const EXPECTED_OUTCOME_TABLE: &str = "{\n  \"bands\": [\n    {\n      \"min_margin\": -9223372036854775808,\n      \"outcome\": {\n        \"type\": \"success\"\n      }\n    },\n    {\n      \"min_margin\": 1,\n      \"outcome\": {\n        \"type\": \"failure\"\n      }\n    }\n  ],\n  \"id\": \"00000000000000000000000024\",\n  \"name\": \"outcome_table.odds.name\",\n  \"natural_rules\": [],\n  \"schema\": \"crpg.outcome-table/1\",\n  \"slug\": \"odds\"\n}\n";

/// Independently specified canonical bytes of `crpgc new effect --slug bless --id U25 --modifier-id U26`.
const EXPECTED_EFFECT: &str = "{\n  \"aim\": {\n    \"type\": \"slf\"\n  },\n  \"duration_rounds\": 1,\n  \"id\": \"00000000000000000000000025\",\n  \"mod_type\": \"bless\",\n  \"modifiers\": [\n    {\n      \"id\": \"00000000000000000000000026\",\n      \"name\": null,\n      \"op\": {\n        \"type\": \"add\"\n      },\n      \"priority\": 0,\n      \"target\": {\n        \"type\": \"roll\"\n      },\n      \"value\": 0\n    }\n  ],\n  \"name\": \"effect.bless.name\",\n  \"policy\": {\n    \"type\": \"stack_all\"\n  },\n  \"schema\": \"crpg.effect/1\",\n  \"slug\": \"bless\"\n}\n";

/// Independently specified canonical bytes of `crpgc new ability --slug strike --id U27 --outcome-table U24`.
const EXPECTED_ABILITY: &str = "{\n  \"allow_self_target\": false,\n  \"attribute\": \"attribute\",\n  \"cost\": 1,\n  \"damage\": [\n    {\n      \"amount\": 0,\n      \"outcome\": {\n        \"type\": \"success\"\n      }\n    }\n  ],\n  \"defense\": {\n    \"type\": \"actor_attribute\"\n  },\n  \"dice\": \"1d1\",\n  \"ends_turn\": true,\n  \"extra_costs\": [],\n  \"id\": \"00000000000000000000000027\",\n  \"name\": \"ability.strike.name\",\n  \"outcome_table\": \"00000000000000000000000024\",\n  \"requires_target\": true,\n  \"schema\": \"crpg.ability/2\",\n  \"slug\": \"strike\"\n}\n";

/// Independently specified canonical bytes of `crpgc new ruleset --slug house --id U28 --pool-id U29 --ability U27`.
const EXPECTED_RULESET: &str = "{\n  \"abilities\": [\n    \"00000000000000000000000027\"\n  ],\n  \"attributes\": [\n    \"attribute\"\n  ],\n  \"health_stat\": \"health\",\n  \"id\": \"00000000000000000000000028\",\n  \"name\": \"ruleset.house.name\",\n  \"package\": \"house\",\n  \"pools\": [\n    {\n      \"id\": \"00000000000000000000000029\",\n      \"max\": 1,\n      \"refresh\": {\n        \"type\": \"on_turn_start\"\n      }\n    }\n  ],\n  \"schema\": \"crpg.ruleset/2\",\n  \"slug\": \"house\",\n  \"stats\": [\n    {\n      \"kind\": \"int\",\n      \"name\": \"health\"\n    },\n    {\n      \"kind\": \"int\",\n      \"name\": \"attribute\"\n    }\n  ],\n  \"version\": \"0.1.0\"\n}\n";

/// Independently specified canonical bytes of `crpgc new encounter --slug ambush --id U30 --rules U28 --with U05`.
const EXPECTED_ENCOUNTER: &str = "{\n  \"id\": \"00000000000000000000000030\",\n  \"name\": \"encounter.ambush.name\",\n  \"participants\": [\n    {\n      \"initiative\": 0,\n      \"placement\": \"00000000000000000000000005\"\n    }\n  ],\n  \"ruleset\": \"00000000000000000000000028\",\n  \"schema\": \"crpg.encounter/1\",\n  \"slug\": \"ambush\"\n}\n";

/// Independently specified canonical bytes of `crpgc new variable --campaign U01`.
const EXPECTED_VARIABLE: &str = "{\n  \"campaign\": \"00000000000000000000000001\",\n  \"schema\": \"crpg.variables/1\",\n  \"variables\": []\n}\n";

/// Independently specified canonical bytes of `crpgc new actions --slug mygame`.
const EXPECTED_ACTIONS: &str = "{\n  \"actions\": [],\n  \"checks\": [],\n  \"namespace\": \"mygame\",\n  \"operations\": [],\n  \"schema\": \"crpg.actions/1\",\n  \"triggers\": []\n}\n";

fn expected_family_bytes(word: &str) -> &'static str {
    match word {
        "world" => EXPECTED_WORLD,
        "area" => EXPECTED_AREA,
        "faction" => EXPECTED_FACTION,
        "outcome-table" => EXPECTED_OUTCOME_TABLE,
        "effect" => EXPECTED_EFFECT,
        "ability" => EXPECTED_ABILITY,
        "ruleset" => EXPECTED_RULESET,
        "encounter" => EXPECTED_ENCOUNTER,
        "variable" => EXPECTED_VARIABLE,
        "actions" => EXPECTED_ACTIONS,
        other => panic!("no expected literal for {other}"),
    }
}

const FAMILY_WORDS: [&str; 10] = [
    "world",
    "area",
    "faction",
    "outcome-table",
    "effect",
    "ability",
    "ruleset",
    "encounter",
    "variable",
    "actions",
];

#[test]
fn the_offered_kinds_track_create_recipes() {
    let source = include_str!("../../crpg-edit/src/intent/recipes.rs");
    let start = source
        .find("const KINDS: [&str; ")
        .expect("recipes.rs has the KINDS literal");
    let tail = &source[start..];
    let end = tail.find("];").expect("KINDS literal closes");
    let literal = &tail[..end];
    let after_eq = literal.find("= [").expect("KINDS has an array initializer") + 3;
    let words: Vec<&str> = literal[after_eq..].split('"').skip(1).step_by(2).collect();
    assert_eq!(
        words.len(),
        19,
        "KINDS must name nineteen create kinds (T217 Reading 1): {words:?}"
    );
    let unique: BTreeSet<&str> = words.iter().copied().collect();
    assert_eq!(
        unique.len(),
        19,
        "KINDS has a duplicate word (T217 Reading 1): {words:?}"
    );
    let expected: BTreeSet<&str> = MIN
        .iter()
        .map(|(word, _)| *word)
        .chain([
            "dialogue-line",
            "dialogue-choice",
            "dialogue-end",
            "quest-state",
        ])
        .collect();
    assert_eq!(
        unique, expected,
        "crpg-edit KINDS must be the fifteen crpgc new words plus the four node words (T217 Reading 1)"
    );

    for (word, args) in MIN {
        let mut argv = vec!["new", word];
        argv.extend_from_slice(args);
        let output = run(&argv);
        assert_eq!(output.status.code(), Some(0), "argv {argv:?}");
        assert!(output.stderr.is_empty(), "argv {argv:?}");
        crpg_data::read_document(&output.stdout)
            .unwrap_or_else(|error| panic!("argv {argv:?} must read as a document: {error}"));
    }

    for word in [
        "dialogue-line",
        "dialogue-choice",
        "dialogue-end",
        "quest-state",
    ] {
        let output = run(&[
            "new",
            word,
            "--slug",
            "x",
            "--id",
            "00000000000000000000000011",
        ]);
        assert_eq!(output.status.code(), Some(2), "word {word}");
        assert!(output.stdout.is_empty(), "word {word}");
        assert_eq!(output.stderr, NEW_USAGE.as_bytes(), "word {word}");
    }
}

#[test]
fn new_family_scaffolds_match_specified_bytes() {
    for word in FAMILY_WORDS {
        let d = temp_root(&format!("bytes-{word}"));
        let mut argv = vec!["new", word];
        argv.extend_from_slice(min_args(word));
        let first = run_in(&d, &argv);
        let second = run_in(&d, &argv);
        for (label, output) in [("first", &first), ("second", &second)] {
            assert_eq!(output.status.code(), Some(0), "{word} {label}");
            assert!(output.stderr.is_empty(), "{word} {label}");
            assert_eq!(
                output.stdout,
                expected_family_bytes(word).as_bytes(),
                "{word} {label}"
            );
        }
        assert_eq!(first.stdout, second.stdout, "{word} repeatability");
        let mut entries = std::fs::read_dir(&d).expect("temp dir lists");
        assert!(
            entries.next().is_none(),
            "{word} working directory must stay empty"
        );
        let _ = std::fs::remove_dir_all(&d);
    }
}

#[test]
fn new_family_usage_matrix_reports_one_line_with_exit_2() {
    let long33 = "a".repeat(33);
    let cases: Vec<Vec<&str>> = vec![
        // Unknown words, including no-recipe families and wrong spellings.
        vec![
            "new",
            "campaign",
            "--slug",
            "x",
            "--id",
            "00000000000000000000000011",
        ],
        vec![
            "new",
            "graph",
            "--slug",
            "x",
            "--id",
            "00000000000000000000000011",
        ],
        vec![
            "new",
            "triggers",
            "--slug",
            "x",
            "--id",
            "00000000000000000000000011",
        ],
        vec![
            "new",
            "placements",
            "--slug",
            "x",
            "--id",
            "00000000000000000000000011",
        ],
        vec![
            "new",
            "locale",
            "--slug",
            "x",
            "--id",
            "00000000000000000000000011",
        ],
        vec![
            "new",
            "campaign-lock",
            "--slug",
            "x",
            "--id",
            "00000000000000000000000011",
        ],
        vec![
            "new",
            "assets-lock",
            "--slug",
            "x",
            "--id",
            "00000000000000000000000011",
        ],
        vec![
            "new",
            "ui",
            "--slug",
            "x",
            "--id",
            "00000000000000000000000011",
        ],
        vec![
            "new",
            "variables",
            "--slug",
            "x",
            "--id",
            "00000000000000000000000011",
        ],
        vec![
            "new",
            "outcome_table",
            "--slug",
            "x",
            "--id",
            "00000000000000000000000011",
        ],
        vec![
            "new",
            "World",
            "--slug",
            "x",
            "--id",
            "00000000000000000000000011",
        ],
        // Missing flags.
        vec!["new", "world", "--slug", "vale"],
        vec!["new", "world", "--id", "00000000000000000000000021"],
        vec![
            "new",
            "effect",
            "--slug",
            "bless",
            "--id",
            "00000000000000000000000025",
        ],
        vec![
            "new",
            "ability",
            "--slug",
            "strike",
            "--id",
            "00000000000000000000000027",
        ],
        vec![
            "new",
            "ruleset",
            "--slug",
            "house",
            "--id",
            "00000000000000000000000028",
            "--pool-id",
            "00000000000000000000000029",
        ],
        vec![
            "new",
            "encounter",
            "--slug",
            "ambush",
            "--id",
            "00000000000000000000000030",
            "--rules",
            "00000000000000000000000028",
        ],
        vec!["new", "variable"],
        vec!["new", "actions"],
        // Unlisted flags.
        vec![
            "new",
            "world",
            "--slug",
            "vale",
            "--id",
            "00000000000000000000000021",
            "--entry-id",
            "00000000000000000000000022",
        ],
        vec![
            "new",
            "world",
            "--slug",
            "vale",
            "--id",
            "00000000000000000000000021",
            "--modifier-id",
            "00000000000000000000000022",
        ],
        vec![
            "new",
            "variable",
            "--campaign",
            "00000000000000000000000001",
            "--slug",
            "x",
        ],
        vec![
            "new",
            "variable",
            "--campaign",
            "00000000000000000000000001",
            "--id",
            "00000000000000000000000021",
        ],
        vec![
            "new",
            "actions",
            "--slug",
            "mygame",
            "--id",
            "00000000000000000000000021",
        ],
        vec![
            "new",
            "creature",
            "--slug",
            "gadwall",
            "--id",
            "00000000000000000000000011",
            "--with",
            "00000000000000000000000005",
        ],
        vec![
            "new",
            "dialogue",
            "--slug",
            "parley",
            "--id",
            "00000000000000000000000013",
            "--entry-id",
            "00000000000000000000000014",
            "--rules",
            "00000000000000000000000028",
        ],
        // Duplicates.
        vec![
            "new",
            "encounter",
            "--slug",
            "ambush",
            "--id",
            "00000000000000000000000030",
            "--rules",
            "00000000000000000000000028",
            "--with",
            "00000000000000000000000005",
            "--with",
            "00000000000000000000000006",
        ],
        vec![
            "new",
            "effect",
            "--slug",
            "bless",
            "--id",
            "00000000000000000000000025",
            "--modifier-id",
            "00000000000000000000000026",
            "--modifier-id",
            "00000000000000000000000026",
        ],
        // Bad, missing, or flag-shaped values.
        vec![
            "new",
            "ability",
            "--slug",
            "strike",
            "--id",
            "00000000000000000000000027",
            "--outcome-table",
            "bogus",
        ],
        vec![
            "new",
            "ruleset",
            "--slug",
            "house",
            "--id",
            "00000000000000000000000028",
            "--pool-id",
            "00000000000000000000000029",
            "--ability",
            "--help",
        ],
        vec![
            "new",
            "encounter",
            "--slug",
            "ambush",
            "--id",
            "00000000000000000000000030",
            "--rules",
            "00000000000000000000000028",
            "--with",
        ],
        // Extra positionals.
        vec![
            "new",
            "world",
            "extra",
            "--slug",
            "vale",
            "--id",
            "00000000000000000000000021",
        ],
        vec![
            "new",
            "variable",
            "--campaign",
            "00000000000000000000000001",
            "extra",
        ],
        // Equal ULIDs.
        vec![
            "new",
            "effect",
            "--slug",
            "bless",
            "--id",
            "00000000000000000000000025",
            "--modifier-id",
            "00000000000000000000000025",
        ],
        vec![
            "new",
            "ruleset",
            "--slug",
            "house",
            "--id",
            "00000000000000000000000028",
            "--pool-id",
            "00000000000000000000000029",
            "--ability",
            "00000000000000000000000028",
        ],
        vec![
            "new",
            "encounter",
            "--slug",
            "ambush",
            "--id",
            "00000000000000000000000030",
            "--rules",
            "00000000000000000000000028",
            "--with",
            "00000000000000000000000030",
        ],
        vec![
            "new",
            "ability",
            "--slug",
            "strike",
            "--id",
            "00000000000000000000000027",
            "--outcome-table",
            "00000000000000000000000027",
        ],
        vec![
            "new",
            "ruleset",
            "--slug",
            "house",
            "--id",
            "00000000000000000000000028",
            "--pool-id",
            "00000000000000000000000029",
            "--ability",
            "00000000000000000000000029",
        ],
        vec![
            "new",
            "encounter",
            "--slug",
            "ambush",
            "--id",
            "00000000000000000000000030",
            "--rules",
            "00000000000000000000000028",
            "--with",
            "00000000000000000000000028",
        ],
        // Slugs.
        vec![
            "new",
            "faction",
            "--slug",
            "Wolves",
            "--id",
            "00000000000000000000000023",
        ],
        vec![
            "new",
            "faction",
            "--slug",
            "my_side",
            "--id",
            "00000000000000000000000023",
        ],
        vec!["new", "actions", "--slug", "my-game"],
        vec!["new", "actions", "--slug", "1game"],
        vec!["new", "actions", "--slug", "quest"],
        vec!["new", "actions", "--slug", &long33],
        vec!["new", "actions", "--slug", ""],
    ];
    for argv in &cases {
        let output = run(argv);
        assert_eq!(output.status.code(), Some(2), "argv {argv:?}");
        assert!(output.stdout.is_empty(), "argv {argv:?}");
        assert_eq!(output.stderr, NEW_USAGE.as_bytes(), "argv {argv:?}");
    }

    let long32 = "a".repeat(32);
    for namespace in ["my_game", long32.as_str()] {
        let expected = format!(
            "{{\n  \"actions\": [],\n  \"checks\": [],\n  \"namespace\": \"{namespace}\",\n  \"operations\": [],\n  \"schema\": \"crpg.actions/1\",\n  \"triggers\": []\n}}\n"
        );
        let output = run(&["new", "actions", "--slug", namespace]);
        assert_eq!(output.status.code(), Some(0), "namespace {namespace}");
        assert!(output.stderr.is_empty(), "namespace {namespace}");
        assert_eq!(output.stdout, expected.as_bytes(), "namespace {namespace}");
    }
}

/// Fresh private fixture copy plus `validate --json` over it.
fn validate_trial(name: &str, install: impl FnOnce(&Path)) -> Output {
    let root = temp_root(name);
    let trial = root.join("trial");
    copy_dir(&valid_root(), &trial);
    install(&trial);
    let output = run(&[
        "validate",
        trial.to_str().expect("temp root is unicode"),
        "--json",
    ]);
    let _ = std::fs::remove_dir_all(&root);
    output
}

fn write_scaffold(trial: &Path, relative_path: &str, document: &[u8]) {
    let target = trial.join(relative_path);
    std::fs::create_dir_all(target.parent().expect("parent")).expect("dirs must create");
    std::fs::write(&target, document).expect("scaffold must install");
}

fn add_locale_keys(trial: &Path, keys: &[&str]) {
    let locale_path = trial.join("locale").join("en.json");
    let mut locale: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&locale_path).expect("locale must read"))
            .expect("locale must parse");
    let strings = locale
        .get_mut("strings")
        .and_then(|strings| strings.as_object_mut())
        .expect("locale has a strings table");
    for key in keys {
        strings.insert(
            (*key).to_owned(),
            serde_json::Value::String((*key).to_owned()),
        );
    }
    let mut locale_bytes = serde_json::to_string_pretty(&locale).expect("locale serializes");
    locale_bytes.push('\n');
    std::fs::write(&locale_path, locale_bytes).expect("locale must update");
}

fn run_min_ok(word: &str) -> Vec<u8> {
    let output = run_min(word);
    assert_eq!(output.status.code(), Some(0), "new {word}");
    assert!(output.stderr.is_empty(), "new {word}");
    output.stdout
}

/// `ONE` with the `missing_seat_plan` error replaced by the fight's one
/// `implicit_seat_plan` warning naming encounter `U30` (T217 erratum, T199c).
fn one_for_fight() -> Vec<crpg_data::Diagnostic> {
    let mut diagnostics = one();
    let index = diagnostics
        .iter()
        .position(|d| d.code == crpg_data::DiagnosticCode::MissingSeatPlan)
        .expect("ONE has missing_seat_plan");
    diagnostics[index] = crpg_data::Diagnostic {
        file: Some("campaign.json".parse().expect("valid logical path")),
        pointer: "/players".to_owned(),
        severity: crpg_data::Severity::Warning,
        code: crpg_data::DiagnosticCode::ImplicitSeatPlan,
        message: "no players: one slot controls the side of encounter 00000000000000000000000030's first participant".to_owned(),
        suggested_fix: Some("set players to choose what each player controls".to_owned()),
    };
    diagnostics
}

fn canonical(diagnostics: &[crpg_data::Diagnostic]) -> Vec<u8> {
    crpg_data::canonical_json(diagnostics).expect("diagnostics serialize")
}

fn assert_validate_stdout(name: &str, output: &Output, expected_stdout: &[u8]) {
    assert_eq!(output.status.code(), Some(1), "trial {name}");
    assert_eq!(output.stdout, expected_stdout, "trial {name}");
    assert!(output.stderr.is_empty(), "trial {name}");
}

#[test]
fn new_family_scaffolds_validate_in_private_campaigns() {
    let one_stdout = canonical(&one());

    for (word, path, keys) in [
        ("world", "worlds/vale.json", &["world.vale.name"][..]),
        ("area", "areas/cave/area.json", &["area.cave.name"][..]),
        (
            "faction",
            "factions/wolves.json",
            &["faction.wolves.name"][..],
        ),
        ("effect", "effects/bless.json", &["effect.bless.name"][..]),
        ("actions", "actions/mygame.json", &[][..]),
        ("variable", "variables/campaign_state.json", &[][..]),
    ] {
        let document = run_min_ok(word);
        let output = validate_trial(&format!("validate-{word}"), |trial| {
            write_scaffold(trial, path, &document);
            add_locale_keys(trial, keys);
        });
        assert_validate_stdout(word, &output, &one_stdout);
    }

    let outcome_table = run_min_ok("outcome-table");
    let ability = run_min_ok("ability");
    let ruleset = run_min_ok("ruleset");
    let rules_keys = [
        "outcome_table.odds.name",
        "ability.strike.name",
        "ruleset.house.name",
    ];
    let install_rules = |trial: &Path| {
        write_scaffold(trial, "outcome_tables/odds.json", &outcome_table);
        write_scaffold(trial, "abilities/strike.json", &ability);
        write_scaffold(trial, "rulesets/house.json", &ruleset);
        add_locale_keys(trial, &rules_keys);
    };

    let output = validate_trial("validate-rules", install_rules);
    assert_validate_stdout("rules", &output, &one_stdout);

    let encounter = run_min_ok("encounter");
    let fight_keys = [
        "outcome_table.odds.name",
        "ability.strike.name",
        "ruleset.house.name",
        "encounter.ambush.name",
    ];
    let install_fight = |trial: &Path| {
        install_rules(trial);
        write_scaffold(trial, "encounters/ambush.json", &encounter);
        add_locale_keys(trial, &fight_keys);
    };

    let output = validate_trial("validate-fight", |trial| {
        install_fight(trial);
        let creature_path = trial.join("creatures").join("creature.json");
        let mut creature: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&creature_path).expect("creature must read"))
                .expect("creature must parse");
        let mut stats = serde_json::Map::new();
        stats.insert("attribute".to_owned(), serde_json::json!(65536));
        stats.insert("health".to_owned(), serde_json::json!(655360));
        creature["stats"] = serde_json::Value::Object(stats);
        let mut bytes = serde_json::to_string_pretty(&creature).expect("creature serializes");
        bytes.push('\n');
        std::fs::write(&creature_path, bytes).expect("creature must update");
    });
    assert_validate_stdout("fight", &output, &canonical(&one_for_fight()));

    let output = validate_trial("validate-fight-no-patch", install_fight);
    let mut expected = vec![crpg_data::Diagnostic {
        file: Some(
            "encounters/ambush.json"
                .parse()
                .expect("valid logical path"),
        ),
        pointer: "/participants/0/placement".to_owned(),
        severity: crpg_data::Severity::Error,
        code: crpg_data::DiagnosticCode::MissingStat,
        message: "creature 00000000000000000000000004 is missing ruleset stat \"attribute\""
            .to_owned(),
        suggested_fix: Some("add the stat to the creature".to_owned()),
    }];
    expected.extend(one_for_fight());
    assert_validate_stdout("fight-without-stats-patch", &output, &canonical(&expected));
}
