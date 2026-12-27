//! End-to-end tests for T059c's schema stems, the hand-written `plan` schema
//! and `crpgc new prop`.
//!
//! These drive the built binary — `env!("CARGO_BIN_EXE_crpgc")` — as a black
//! box through `std::process::Command`, asserting exit codes and exact stream
//! bytes. Schema bytes are compared read-only against the checked-in tree; the
//! plan schema's expected value is rebuilt independently in this file from the
//! T059 Interface table, never read back from the file under test. Every new
//! prop is installed in a private copy of the clean `one_area_one_creature`
//! fixture and must satisfy `crpgc validate --json`. The checked-in tree is
//! never mutated.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::{json, Map, Value};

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

/// `json(ONE)`: compile's findings for `one_area_one_creature` (T199c).
fn json_one() -> Vec<u8> {
    let bytes = std::fs::read(
        data_dir()
            .join("tests")
            .join("snapshots")
            .join("one_area_one_creature.compile.json"),
    )
    .expect("ONE compile snapshot must exist");
    let diagnostics: Vec<crpg_data::Diagnostic> =
        serde_json::from_slice(&bytes).expect("ONE compile snapshot must parse");
    crpg_data::canonical_json(&diagnostics).expect("ONE serializes")
}

/// A fresh unique temp directory for one test. Tests run in parallel, so the
/// name carries the test's own slug; stale leftovers are removed first so a
/// crashed run cannot fake a result.
fn temp_root(name: &str) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("crpg-stems-props-{}-{name}", std::process::id()));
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
const SCHEMA_USAGE: &str = "crpgc: usage: crpgc schema <type>\n";

/// The 17 stems T013 shipped, in `scaffolding.rs`'s order.
const T013_STEMS: [&str; 17] = [
    "campaign",
    "world",
    "area",
    "creature",
    "item",
    "dialogue",
    "quest",
    "faction",
    "graph",
    "placements",
    "triggers",
    "locale",
    "variables",
    "campaign-lock",
    "assets-lock",
    "placement",
    "action-signature",
];

/// The generated stems added after T013: T167b's `prop` and the five
/// combat/UI families, and T189's `actions`. T059c's `plan` is checked-in
/// source data and is asserted on its own below.
const NEW_STEMS: [&str; 8] = [
    "ability",
    "actions",
    "effect",
    "encounter",
    "outcome-table",
    "prop",
    "ruleset",
    "ui",
];

#[test]
fn every_generated_stem_and_plan() {
    let schemas = crpg_data::generated_schemas().expect("generates");
    let mut expected: Vec<String> = T013_STEMS
        .iter()
        .chain(NEW_STEMS.iter())
        .map(|stem| (*stem).to_owned())
        .collect();
    expected.sort_unstable();
    let mut actual: Vec<String> = schemas
        .keys()
        .map(|name| {
            name.strip_suffix(".schema.json")
                .expect("generated schema filename ends in .schema.json")
                .to_owned()
        })
        .collect();
    actual.sort_unstable();
    assert_eq!(actual.len(), 25, "generated schema count");
    assert_eq!(actual, expected);

    for stem in T013_STEMS.iter().chain(NEW_STEMS.iter()) {
        let output = run(&["schema", stem]);
        assert_eq!(output.status.code(), Some(0), "stem {stem}");
        assert!(output.stderr.is_empty(), "stem {stem}");
        assert_eq!(
            output.stdout,
            schemas[&format!("{stem}.schema.json")],
            "stem {stem} must print the generated bytes unchanged"
        );
    }

    let plan = run(&["schema", "plan"]);
    assert_eq!(plan.status.code(), Some(0));
    assert!(plan.stderr.is_empty());
    assert_eq!(
        plan.stdout,
        include_bytes!("../schemas/plan.schema.json"),
        "plan must print the checked-in schema bytes"
    );

    for argv in [
        vec!["schema", "plans"],
        vec!["schema", "Plan"],
        vec!["schema", "plan", "extra"],
        vec!["schema", "prop", "--x"],
    ] {
        let output = run(&argv);
        assert_eq!(output.status.code(), Some(2), "argv {argv:?}");
        assert!(output.stdout.is_empty(), "argv {argv:?}");
        assert_eq!(output.stderr, SCHEMA_USAGE.as_bytes(), "argv {argv:?}");
    }
}

/// The member type table from the T059 Interface, keyed by its spelling.
fn member(spec: &str) -> Value {
    const DEF: &str = "#/$defs/";
    let reference = |name: &str| json!({ "$ref": format!("{DEF}{name}") });
    match spec {
        "str" => json!({ "type": "string" }),
        "ref" => reference("ref"),
        "name" => reference("name"),
        "bool" => json!({ "type": "boolean" }),
        "dec3" => reference("decimal3"),
        "value" => reference("value"),
        "refs" => json!({ "items": reference("ref"), "type": "array" }),
        "strs" => json!({ "items": { "type": "string" }, "type": "array" }),
        "count" => json!({ "minimum": 0, "type": "integer" }),
        "digest" => json!({ "pattern": "^[0-9a-f]{64}$", "type": "string" }),
        "calls" => json!({ "items": reference("call"), "type": "array" }),
        "steps" => json!({ "items": reference("step"), "type": "array" }),
        "setmap" => json!({ "additionalProperties": reference("value"), "type": "object" }),
        "style" => json!({ "enum": ["offered", "simple"], "type": "string" }),
        "type" => json!({
            "enum": ["bool", "fixed", "integer", "object_ref", "text", "unsigned"],
            "type": "string"
        }),
        "class" => json!({
            "enum": ["audio", "font", "model", "portrait", "texture"],
            "type": "string"
        }),
        "when" => when_trigger(),
        other => panic!("unknown member type {other}"),
    }
}

/// `on.when`, the event-page trigger object.
fn when_trigger() -> Value {
    const DEF: &str = "#/$defs/";
    let reference = |name: &str| json!({ "$ref": format!("{DEF}{name}") });
    json!({
        "additionalProperties": false,
        "properties": {
            "any": { "type": "boolean" },
            "quest": reference("ref"),
            "state": reference("ref"),
            "subject": reference("ref"),
            "tag": { "type": "string" },
            "trigger": {
                "pattern": "^(death|quest_state_change|[a-z][a-z0-9_]{0,31}\\.[a-z][a-z0-9_]{0,31})$",
                "type": "string"
            }
        },
        "required": ["trigger"],
        "type": "object"
    })
}

/// One `op_<word>` object: `members` in the table's order, `required` after
/// `op`, and an optional extra key (the `delete` oneOf).
fn op_schema(
    word: &str,
    members: &[(&str, &str)],
    required: &[&str],
    extra: Option<(&str, Value)>,
) -> Value {
    let mut properties = Map::new();
    properties.insert("op".to_owned(), json!({ "const": word, "type": "string" }));
    for (name, spec) in members {
        properties.insert((*name).to_owned(), member(spec));
    }
    let mut required_keys = vec![json!("op")];
    required_keys.extend(required.iter().map(|name| json!(name)));
    let mut schema = json!({
        "additionalProperties": false,
        "properties": Value::Object(properties),
        "required": required_keys,
        "type": "object"
    });
    if let Some((key, value)) = extra {
        schema[key] = value;
    }
    schema
}

#[test]
fn plan_schema_is_exact() {
    let mut defs = Map::new();
    defs.insert(
        "call".to_owned(),
        json!({
            "properties": { "call": { "type": "string" } },
            "required": ["call"],
            "type": "object"
        }),
    );
    defs.insert(
        "decimal".to_owned(),
        json!({
            "description": "A decimal in author units: an integer, a number with a fraction and no exponent, or the same digits as a string.",
            "pattern": "^-?[0-9]+(\\.[0-9]+)?$",
            "type": ["number", "string"]
        }),
    );
    defs.insert(
        "decimal3".to_owned(),
        json!({
            "items": { "$ref": "#/$defs/decimal" },
            "maxItems": 3,
            "minItems": 3,
            "type": "array"
        }),
    );
    defs.insert(
        "name".to_owned(),
        json!({
            "maxLength": 64,
            "pattern": "^[a-z0-9]+(-[a-z0-9]+)*$",
            "type": "string"
        }),
    );
    defs.insert(
        "ref".to_owned(),
        json!({
            "description": "@name, <kind>:<slug>, or a 26-character id.",
            "pattern": "^(@.+|[^:]+:.+|[0-7IiLlOo][0-9A-Ta-tV-Zv-z]{25})$",
            "type": "string"
        }),
    );
    defs.insert(
        "step".to_owned(),
        json!({
            "oneOf": [
                { "$ref": "#/$defs/call" },
                {
                    "additionalProperties": false,
                    "properties": { "wait": { "minimum": 0, "type": "integer" } },
                    "required": ["wait"],
                    "type": "object"
                }
            ]
        }),
    );
    defs.insert(
        "value".to_owned(),
        json!({
            "description": "Any JSON value; a decimal may be an integer, a bare fraction or a string."
        }),
    );

    defs.insert(
        "op_create".to_owned(),
        op_schema(
            "create",
            &[
                ("kind", "str"),
                ("as", "name"),
                ("slug", "str"),
                ("name", "str"),
                ("parent", "ref"),
                ("set", "setmap"),
                ("rules", "ref"),
                ("from", "ref"),
                ("with", "refs"),
                ("speaker", "ref"),
                ("text", "str"),
                ("after", "ref"),
                ("next", "ref"),
                ("style", "style"),
                ("terminal", "bool"),
                ("type", "type"),
                ("value", "value"),
            ],
            &["kind"],
            None,
        ),
    );
    defs.insert(
        "op_delete".to_owned(),
        op_schema(
            "delete",
            &[("what", "ref"), ("asset", "str"), ("detach", "bool")],
            &[],
            Some((
                "oneOf",
                json!([{ "required": ["what"] }, { "required": ["asset"] }]),
            )),
        ),
    );
    defs.insert(
        "op_rename".to_owned(),
        op_schema(
            "rename",
            &[("what", "ref"), ("slug", "name"), ("name", "str")],
            &["what"],
            None,
        ),
    );
    defs.insert(
        "op_set".to_owned(),
        op_schema(
            "set",
            &[("what", "ref"), ("field", "str"), ("value", "value")],
            &["what", "field", "value"],
            None,
        ),
    );
    defs.insert(
        "op_add".to_owned(),
        op_schema(
            "add",
            &[
                ("what", "ref"),
                ("field", "str"),
                ("value", "value"),
                ("index", "count"),
            ],
            &["what", "field", "value"],
            None,
        ),
    );
    defs.insert(
        "op_remove".to_owned(),
        op_schema(
            "remove",
            &[("what", "ref"), ("field", "str"), ("value", "value")],
            &["what", "field"],
            None,
        ),
    );
    defs.insert(
        "op_text".to_owned(),
        op_schema(
            "text",
            &[
                ("what", "ref"),
                ("field", "str"),
                ("locale", "str"),
                ("value", "str"),
            ],
            &["what", "value"],
            None,
        ),
    );
    defs.insert(
        "op_place".to_owned(),
        op_schema(
            "place",
            &[
                ("what", "ref"),
                ("area", "ref"),
                ("at", "dec3"),
                ("rotation", "dec3"),
                ("scale", "dec3"),
                ("as", "name"),
                ("slug", "name"),
                ("name", "str"),
                ("tags", "strs"),
            ],
            &["what", "area", "at"],
            None,
        ),
    );
    defs.insert(
        "op_move".to_owned(),
        op_schema(
            "move",
            &[
                ("what", "ref"),
                ("at", "dec3"),
                ("rotation", "dec3"),
                ("scale", "dec3"),
            ],
            &["what"],
            None,
        ),
    );
    defs.insert(
        "op_start".to_owned(),
        op_schema("start", &[("what", "ref")], &["what"], None),
    );
    defs.insert(
        "op_connect".to_owned(),
        op_schema(
            "connect",
            &[("from", "ref"), ("to", "ref")],
            &["from", "to"],
            None,
        ),
    );
    defs.insert(
        "op_on".to_owned(),
        op_schema(
            "on",
            &[
                ("as", "name"),
                ("slug", "name"),
                ("name", "str"),
                ("area", "ref"),
                ("when", "when"),
                ("if", "calls"),
                ("do", "steps"),
            ],
            &["when", "do"],
            None,
        ),
    );
    defs.insert(
        "op_import".to_owned(),
        op_schema(
            "import",
            &[
                ("file", "str"),
                ("as", "name"),
                ("class", "class"),
                ("digest", "digest"),
            ],
            &["file", "as", "class"],
            None,
        ),
    );

    let op_refs: Vec<Value> = [
        "create", "delete", "rename", "set", "add", "remove", "text", "place", "move", "start",
        "connect", "on", "import",
    ]
    .iter()
    .map(|word| json!({ "$ref": format!("#/$defs/op_{word}") }))
    .collect();

    let expected = json!({
        "$defs": Value::Object(defs),
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "additionalProperties": false,
        "description": "A crpg.plan/1 document: operations applied in order as one change by crpgc apply.",
        "properties": {
            "ops": { "items": { "oneOf": op_refs }, "type": "array" },
            "schema": { "const": "crpg.plan/1", "type": "string" }
        },
        "required": ["ops", "schema"],
        "title": "Plan",
        "type": "object"
    });
    let bytes = crpg_data::canonical_json(&expected).expect("canonical");
    assert_eq!(bytes, include_bytes!("../schemas/plan.schema.json"));
}

#[test]
fn plan_schema_line_endings() {
    let attributes = include_str!("../../../.gitattributes");
    assert!(
        attributes
            .lines()
            .any(|line| line == "crates/crpg-cli/schemas/*.json text eol=lf"),
        "the plan schema needs its LF checkout rule"
    );
    let bytes = include_bytes!("../schemas/plan.schema.json");
    assert!(!bytes.contains(&b'\r'), "plan schema has a CR byte");
    assert_eq!(bytes.last(), Some(&b'\n'), "plan schema must end in one LF");
    assert!(!bytes.ends_with(b"\n\n"), "plan schema must end in one LF");
}

/// Independently specified canonical bytes of `crpgc new prop --slug barrel`.
const EXPECTED_PROP: &str = "{\n  \"id\": \"00000000000000000000000017\",\n  \"name\": \"prop.barrel.name\",\n  \"schema\": \"crpg.prop/1\",\n  \"slug\": \"barrel\",\n  \"tags\": []\n}\n";

#[test]
fn new_prop() {
    let output = run(&[
        "new",
        "prop",
        "--slug",
        "barrel",
        "--id",
        "00000000000000000000000017",
    ]);
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stderr.is_empty());
    assert_eq!(output.stdout, EXPECTED_PROP.as_bytes());

    let root = temp_root("new-prop");
    let trial = root.join("trial");
    copy_dir(&valid_root(), &trial);
    let target = trial.join("props").join("barrel.json");
    std::fs::create_dir_all(target.parent().expect("parent")).expect("dirs must create");
    std::fs::write(&target, &output.stdout).expect("prop must install");
    let locale_path = trial.join("locale").join("en.json");
    let mut locale: Value =
        serde_json::from_slice(&std::fs::read(&locale_path).expect("locale must read"))
            .expect("locale must parse");
    locale
        .get_mut("strings")
        .and_then(Value::as_object_mut)
        .expect("locale has a strings table")
        .insert("prop.barrel.name".to_owned(), json!("Barrel"));
    let locale_bytes = crpg_data::canonical_json(&locale).expect("locale is canonical");
    std::fs::write(&locale_path, locale_bytes).expect("locale must update");

    let validate = run(&[
        "validate",
        trial.to_str().expect("temp root is unicode"),
        "--json",
    ]);
    assert_eq!(validate.status.code(), Some(1));
    assert_eq!(validate.stdout, json_one());
    assert!(validate.stderr.is_empty());
    let _ = std::fs::remove_dir_all(&root);

    for argv in [
        vec![
            "new",
            "prop",
            "--slug",
            "barrel",
            "--id",
            "00000000000000000000000017",
            "--entry-id",
            "00000000000000000000000018",
        ],
        vec![
            "new",
            "props",
            "--slug",
            "barrel",
            "--id",
            "00000000000000000000000017",
        ],
    ] {
        let output = run(&argv);
        assert_eq!(output.status.code(), Some(2), "argv {argv:?}");
        assert!(output.stdout.is_empty(), "argv {argv:?}");
        assert_eq!(output.stderr, NEW_USAGE.as_bytes(), "argv {argv:?}");
    }
}
