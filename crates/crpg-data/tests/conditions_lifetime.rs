#![forbid(unsafe_code)]
//! T171a1a: the closed condition shape, effect lifetimes and modifier
//! conditions (crpg-data only; no run time).
use crpg_data::{
    generated_schemas, not_executed_findings, read_document, write_document, CompareWire,
    ConditionWire, DataError, DiagnosticCode, Document, EffectLifetimeWire, LoadedCampaign,
    SourcePath, NOT_EXECUTED,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn srd_root() -> PathBuf {
    root().join("campaigns/fixtures/combat_srd")
}

fn read_tree(root: &Path) -> BTreeMap<SourcePath, Vec<u8>> {
    fn walk(dir: &Path, root: &Path, out: &mut BTreeMap<SourcePath, Vec<u8>>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            let kind = entry.file_type().unwrap();
            if kind.is_dir() {
                walk(&path, root, out);
            } else if kind.is_file() {
                let name = path.file_name().unwrap().to_string_lossy().into_owned();
                if name == ".gitattributes" {
                    continue;
                }
                let relative = path
                    .strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                out.insert(relative.parse().unwrap(), std::fs::read(&path).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}

fn load_srd() -> (BTreeMap<SourcePath, Vec<u8>>, LoadedCampaign) {
    let files = read_tree(&srd_root());
    let engine: semver::Version = "0.1.0".parse().unwrap();
    let loaded = crpg_data::load_campaign(&files, &engine).expect("combat_srd loads");
    (files, loaded)
}

/// `U1B` (`effects/focusing.json`) as JSON.
fn focusing() -> Value {
    let bytes = std::fs::read(srd_root().join("effects/focusing.json")).unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

fn read_value(value: &Value) -> Result<Document, DataError> {
    read_document(&serde_json::to_vec(value).unwrap())
}

fn message(error: DataError) -> String {
    match error {
        DataError::Malformed { message, .. } => message,
        other => panic!("not Malformed: {other}"),
    }
}

fn refused(value: &Value) -> String {
    message(read_value(value).expect_err("must be refused"))
}

/// `focusing()` with modifier `index`'s `condition` set.
fn with_condition(index: usize, condition: Value) -> Value {
    let mut value = focusing();
    value["modifiers"][index]["condition"] = condition;
    value
}

fn tag(name: &str) -> Value {
    json!({"type": "has_tag", "value": name})
}

fn nested_not(times: usize) -> Value {
    let mut condition = tag("a");
    for _ in 0..times {
        condition = json!({"type": "not", "value": condition});
    }
    condition
}

fn all_of(count: usize, leaf: Value) -> Value {
    json!({"type": "all", "value": vec![leaf; count]})
}

const U1G: &str = "effect modifier 0000000000000000000000001G";
const C1: &str = "condition has more than 256 nodes or is deeper than 32";

/// L1 (B-1).
#[test]
fn condition_wire_decodes_exactly() {
    let cases: [(Value, ConditionWire); 5] = [
        (tag("a"), ConditionWire::HasTag("a".into())),
        (
            json!({"type":"stat","value":{"stat":"a","op":"at_most","value":-3}}),
            ConditionWire::Stat {
                stat: "a".into(),
                op: CompareWire::AtMost,
                value: -3,
            },
        ),
        (
            json!({"type":"not","value":{"type":"has_tag","value":"a"}}),
            ConditionWire::Not(Box::new(ConditionWire::HasTag("a".into()))),
        ),
        (json!({"type":"all","value":[]}), ConditionWire::All(vec![])),
        (json!({"type":"any","value":[]}), ConditionWire::Any(vec![])),
    ];
    for (json, want) in cases {
        let got: ConditionWire = serde_json::from_value(json.clone()).unwrap();
        assert_eq!(got, want);
        assert_eq!(serde_json::to_value(&got).unwrap(), json);
    }
    for bad in [
        json!({"type":"has_tag","value":"a","extra":1}),
        json!({"type":"equals","value":1}),
        json!({"type":"stat","value":{"stat":"a","op":"above","value":1}}),
        json!({"type":"stat","value":{"stat":"a","op":"at_least","value":1,"x":0}}),
    ] {
        assert!(
            serde_json::from_value::<ConditionWire>(bad.clone()).is_err(),
            "{bad}"
        );
    }
    let leaf = |name: &str| ConditionWire::HasTag(name.into());
    let stat = |name: &str| ConditionWire::Stat {
        stat: name.into(),
        op: CompareWire::AtLeast,
        value: 1,
    };
    let shaped = ConditionWire::All(vec![leaf("a"), ConditionWire::Not(Box::new(leaf("b")))]);
    assert_eq!(shaped.shape(), (4, 3));
    let stats = ConditionWire::Any(vec![
        stat("x"),
        ConditionWire::Not(Box::new(stat("y"))),
        stat("x"),
    ]);
    assert_eq!(stats.stats(), vec!["x", "y", "x"]);
}

/// L2 (B-1 (1)).
#[test]
fn condition_limits() {
    read_value(&with_condition(0, nested_not(31))).expect("depth 32 reads");
    assert_eq!(
        refused(&with_condition(0, nested_not(32))),
        format!("{U1G} {C1}")
    );
    read_value(&with_condition(0, all_of(255, tag("a")))).expect("256 nodes read");
    assert_eq!(
        refused(&with_condition(0, all_of(256, tag("a")))),
        format!("{U1G} {C1}")
    );
    // The size check comes before the per-node checks.
    assert_eq!(
        refused(&with_condition(0, all_of(256, tag("")))),
        format!("{U1G} {C1}")
    );
}

/// L3 (B-1, B-3).
#[test]
fn modifier_condition_is_tags_only() {
    assert_eq!(
        refused(&with_condition(0, tag(""))),
        "effect modifier 0000000000000000000000001G condition tag must be nonempty"
    );
    assert_eq!(
        refused(&with_condition(
            0,
            json!({"type":"stat","value":{"stat":"","op":"at_least","value":1}})
        )),
        "effect modifier 0000000000000000000000001G condition may read tags only"
    );
    let mut both = with_condition(0, json!({"type":"all","value":[tag("")]}));
    both["modifiers"][1]["condition"] =
        json!({"type":"stat","value":{"stat":"might","op":"at_least","value":1}});
    assert_eq!(
        refused(&both),
        "effect modifier 0000000000000000000000001G condition tag must be nonempty"
    );
    // Modifier order: the second modifier is judged when the first is clean.
    let mut second = focusing();
    second["modifiers"][0]["condition"] = tag("fine");
    second["modifiers"][1]["condition"] =
        json!({"type":"stat","value":{"stat":"might","op":"at_least","value":1}});
    assert_eq!(
        refused(&second),
        "effect modifier 0000000000000000000000001H condition may read tags only"
    );
    // Existing checks run first.
    let mut zero = with_condition(0, tag(""));
    zero["duration_rounds"] = json!(0);
    assert_eq!(refused(&zero), "effect duration must be at least one round");
}

fn lifetime_case(lifetime: Option<Value>, rounds: u32) -> Value {
    let mut value = focusing();
    value["duration_rounds"] = json!(rounds);
    if let Some(lifetime) = lifetime {
        value["lifetime"] = lifetime;
    }
    value
}

/// L4 (B-2).
#[test]
fn effect_lifetime_rules() {
    read_value(&lifetime_case(None, 2)).expect("absent, 2");
    assert_eq!(
        refused(&lifetime_case(None, 0)),
        "effect duration must be at least one round"
    );
    for word in ["permanent", "while_equipped", "until_rest"] {
        let doc = read_value(&lifetime_case(Some(json!(word)), 0)).expect(word);
        let Document::Effect(effect) = doc else {
            panic!("effect")
        };
        let want = match word {
            "permanent" => EffectLifetimeWire::Permanent,
            "while_equipped" => EffectLifetimeWire::WhileEquipped,
            _ => EffectLifetimeWire::UntilRest,
        };
        assert_eq!(effect.lifetime, Some(want));
        assert_eq!(want.as_str(), word);
    }
    assert_eq!(
        refused(&lifetime_case(Some(json!("permanent")), 2)),
        "effect lifetime permanent needs duration_rounds 0"
    );
    assert_eq!(
        refused(&lifetime_case(Some(json!("until_rest")), 1)),
        "effect lifetime until_rest needs duration_rounds 0"
    );
    assert!(read_value(&lifetime_case(Some(json!("forever")), 0)).is_err());
    // An explicit null reads as absent and writes no key.
    let doc = read_value(&lifetime_case(Some(Value::Null), 2)).expect("null reads");
    let Document::Effect(effect) = &doc else {
        panic!("effect")
    };
    assert_eq!(effect.lifetime, None);
    let bytes = write_document(&doc).unwrap();
    assert!(!String::from_utf8(bytes).unwrap().contains("lifetime"));
}

/// E1 order (B-2, B-3): after the last existing effect check, before modifier
/// conditions.
#[test]
fn e1_order() {
    let mut existing = lifetime_case(Some(json!("permanent")), 2);
    existing["grants"] = json!([]);
    assert_eq!(
        refused(&existing),
        "effect grants must hold 1..=1024 distinct nonempty tags"
    );
    let mut condition = lifetime_case(Some(json!("permanent")), 2);
    condition["modifiers"][0]["condition"] = tag("");
    assert_eq!(
        refused(&condition),
        "effect lifetime permanent needs duration_rounds 0"
    );
}

/// The effect of L5/L6: lifetime `permanent`, no rounds, a condition on `U1G`.
fn lifetime_effect() -> Value {
    let mut value = with_condition(0, tag("fixture"));
    value["duration_rounds"] = json!(0);
    value["lifetime"] = json!("permanent");
    value
}

/// L5 (B-4).
#[test]
fn absent_fields_are_today() {
    let mut files = read_tree(&srd_root());
    files.extend(
        read_tree(&root().join("rulesets/srd-lite"))
            .into_iter()
            .map(|(path, bytes)| (format!("ruleset-source/{path}").parse().unwrap(), bytes)),
    );
    let mut checked = 0;
    for (path, bytes) in &files {
        let name = path.as_str();
        if name.ends_with(".lock") || name == "areas/start/placements.json" {
            continue;
        }
        let document = read_document(bytes).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(&write_document(&document).unwrap(), bytes, "{name}");
        checked += 1;
    }
    assert!(checked >= 20, "{checked}");

    let doc = read_value(&lifetime_effect()).expect("reads");
    let bytes = write_document(&doc).unwrap();
    let text = String::from_utf8(bytes.clone()).unwrap();
    assert!(text.contains("\"lifetime\": \"permanent\""), "{text}");
    let condition = text.find("\"condition\"").unwrap();
    let modifier_id = text.find("\"id\": \"0000000000000000000000001G\"").unwrap();
    assert!(condition < modifier_id, "condition sorts before id");
    assert_eq!(read_document(&bytes).unwrap(), doc);
}

/// L6 (B-5).
#[test]
fn rows_n1_n2() {
    let (_, srd) = load_srd();
    let before = not_executed_findings(&srd, NOT_EXECUTED);
    assert!(before
        .iter()
        .all(|d| d.pointer != "/lifetime" && d.pointer != "/modifiers/0/condition"));
    let mut changed = srd.clone();
    let path: SourcePath = "effects/focusing.json".parse().unwrap();
    changed
        .documents
        .insert(path.clone(), read_value(&lifetime_effect()).unwrap());
    let after = not_executed_findings(&changed, NOT_EXECUTED);
    let new: Vec<_> = after.iter().filter(|d| !before.contains(d)).collect();
    assert_eq!(new.len(), 2, "{new:?}");
    assert_eq!(after.len(), before.len() + 2);
    for (finding, pointer, status) in [
        (
            new[0],
            "/lifetime",
            "no run time applies a permanent, while-equipped or until-rest lifetime",
        ),
        (
            new[1],
            "/modifiers/0/condition",
            "no rule reads a modifier's condition",
        ),
    ] {
        assert_eq!(finding.code, DiagnosticCode::NotExecuted);
        assert_eq!(finding.file.as_ref(), Some(&path));
        assert_eq!(finding.pointer, pointer);
        assert_eq!(finding.message, format!("{status}; owner: F3"));
    }
}

/// L7 (B-6).
#[test]
fn effect_schema_fields() {
    let schemas = generated_schemas().unwrap();
    let schema: Value = serde_json::from_slice(&schemas["effect.schema.json"]).unwrap();
    let shape = &schema["oneOf"][0];
    assert!(shape["properties"].get("lifetime").is_some());
    let required = shape["required"].as_array().unwrap();
    assert!(!required.contains(&json!("lifetime")));
    assert!(required.contains(&json!("duration_rounds")));
    let modifier = &schema["$defs"]["EffectModifierWire"];
    assert!(modifier["properties"].get("condition").is_some());
    assert!(!modifier["required"]
        .as_array()
        .unwrap()
        .contains(&json!("condition")));
}
