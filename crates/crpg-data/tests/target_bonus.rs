#![forbid(unsafe_code)]
//! T171a3a: `Ability.target_bonus_stats`, a target's stats added to a roll
//! (crpg-data only; no run time).
use crpg_core::Fx16_16;
use crpg_data::{
    generated_schemas, not_executed_findings, read_document, validate, write_document, DataError,
    Diagnostic, DiagnosticCode, Document, LoadedCampaign, Severity, SourcePath, NOT_EXECUTED,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn srd_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/fixtures/combat_srd")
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

fn load_srd() -> LoadedCampaign {
    let files = read_tree(&srd_root());
    let engine: semver::Version = "0.1.0".parse().unwrap();
    crpg_data::load_campaign(&files, &engine).expect("combat_srd loads")
}

fn path(text: &str) -> SourcePath {
    text.parse().unwrap()
}

/// `Uxx`: 24 zeros then two characters.
fn u(xx: &str) -> String {
    assert_eq!(xx.len(), 2);
    format!("{}{xx}", "0".repeat(24))
}

fn file_value(file: &str) -> Value {
    serde_json::from_slice(&std::fs::read(srd_root().join(file)).unwrap()).unwrap()
}

fn read_value(value: &Value) -> Result<Document, DataError> {
    read_document(&serde_json::to_vec(value).unwrap())
}

fn refused(value: &Value) -> String {
    match read_value(value).expect_err("must be refused") {
        DataError::Malformed { message, .. } => message,
        other => panic!("not Malformed: {other}"),
    }
}

/// `U17` with `change` applied.
fn heavy(change: impl FnOnce(&mut Value)) -> Value {
    let mut value = file_value("abilities/heavy.json");
    change(&mut value);
    value
}

const B1: &str = "ability target_bonus_stats must be a nonempty list of distinct nonempty names";

/// S with `U17` replaced by `value`.
fn srd_with_heavy(value: &Value) -> LoadedCampaign {
    let mut campaign = load_srd();
    campaign
        .documents
        .insert(path("abilities/heavy.json"), read_value(value).unwrap());
    campaign
}

fn target_findings(campaign: &LoadedCampaign) -> Vec<Diagnostic> {
    validate(campaign)
        .into_iter()
        .filter(|d| d.pointer.starts_with("/target_bonus_stats"))
        .collect()
}

/// a1 (B-1, B-2).
#[test]
fn target_bonus_stats_local() {
    let with = heavy(|v| v["target_bonus_stats"] = json!(["ward"]));
    let doc = read_value(&with).expect("reads");
    let Document::Ability(ability) = &doc else {
        panic!("ability")
    };
    assert_eq!(ability.target_bonus_stats, Some(vec!["ward".to_string()]));
    let bytes = write_document(&doc).unwrap();
    let written: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(written["target_bonus_stats"], json!(["ward"]));
    assert_eq!(read_document(&bytes).unwrap(), doc);

    let doc = read_value(&heavy(|_| {})).expect("reads");
    let Document::Ability(ability) = &doc else {
        panic!("ability")
    };
    assert_eq!(ability.target_bonus_stats, None);
    let written: Value = serde_json::from_slice(&write_document(&doc).unwrap()).unwrap();
    assert!(written.get("target_bonus_stats").is_none());

    let doc = read_value(&heavy(|v| v["target_bonus_stats"] = Value::Null)).expect("null reads");
    let Document::Ability(ability) = &doc else {
        panic!("ability")
    };
    assert_eq!(ability.target_bonus_stats, None);
    let written: Value = serde_json::from_slice(&write_document(&doc).unwrap()).unwrap();
    assert!(written.get("target_bonus_stats").is_none());

    for bad in [json!([]), json!(["ward", "ward"]), json!([""])] {
        assert_eq!(
            refused(&heavy(|v| v["target_bonus_stats"] = bad.clone())),
            B1,
            "{bad}"
        );
    }
    assert!(read_value(&heavy(|v| v["target_bonus_stats"] = json!("ward"))).is_err());

    // Precedence: T171a1's item cost rule comes first.
    let message = refused(&heavy(|v| {
        v["item_costs"] = json!([]);
        v["target_bonus_stats"] = json!([]);
    }));
    assert_eq!(message, "ability item_costs must list at least one cost");
}

fn v1(name: &str, index: usize) -> Diagnostic {
    Diagnostic {
        file: Some(path("abilities/heavy.json")),
        pointer: format!("/target_bonus_stats/{index}"),
        severity: Severity::Error,
        code: DiagnosticCode::UnknownStat,
        message: format!(
            "unknown target bonus stat {name:?} for ability: not a non-health int stat of ruleset {}",
            u("16")
        ),
        suggested_fix: Some("use a declared non-health int stat of the ruleset".to_string()),
    }
}

/// a2 (B-3).
#[test]
fn target_bonus_stats_resolve() {
    let campaign = srd_with_heavy(&heavy(|v| v["target_bonus_stats"] = json!(["ward"])));
    assert_eq!(validate(&campaign), Vec::<Diagnostic>::new());

    let campaign = srd_with_heavy(&heavy(|v| v["target_bonus_stats"] = json!(["nope"])));
    assert_eq!(validate(&campaign), vec![v1("nope", 0)]);
    assert_eq!(
        v1("nope", 0).message,
        "unknown target bonus stat \"nope\" for ability: not a non-health int stat of ruleset 00000000000000000000000016"
    );

    let campaign = srd_with_heavy(&heavy(|v| v["target_bonus_stats"] = json!(["health"])));
    assert_eq!(target_findings(&campaign), vec![v1("health", 0)]);

    let campaign = srd_with_heavy(&heavy(|v| {
        v["target_bonus_stats"] = json!(["might", "nope"])
    }));
    assert_eq!(target_findings(&campaign), vec![v1("nope", 1)]);

    // Orphan: U17 removed from U16's abilities.
    let mut campaign = srd_with_heavy(&heavy(|v| v["target_bonus_stats"] = json!(["nope"])));
    let mut ruleset = file_value("rulesets/srd-lite.json");
    ruleset["abilities"] = json!([u("18")]);
    campaign.documents.insert(
        path("rulesets/srd-lite.json"),
        read_value(&ruleset).unwrap(),
    );
    assert_eq!(target_findings(&campaign), Vec::<Diagnostic>::new());

    // A fixed stat and a derived int stat.
    let mut ruleset = file_value("rulesets/srd-lite.json");
    ruleset["stats"].as_array_mut().unwrap().extend([
        json!({"kind": "fixed", "name": "f"}),
        json!({"kind": "int", "name": "d", "derived": {"type": "stat", "value": "might"}}),
    ]);
    let base = |names: Value| {
        let mut campaign = srd_with_heavy(&heavy(|v| v["target_bonus_stats"] = names));
        campaign.documents.insert(
            path("rulesets/srd-lite.json"),
            read_value(&ruleset).unwrap(),
        );
        for document in campaign.documents.values_mut() {
            if let Document::Creature(creature) = document {
                creature.stats.insert("f".into(), Fx16_16::from_raw(0));
            }
        }
        campaign
    };
    assert_eq!(target_findings(&base(json!(["f"]))), vec![v1("f", 0)]);
    assert_eq!(
        target_findings(&base(json!(["d"]))),
        Vec::<Diagnostic>::new()
    );
}

/// a3 (B-4).
#[test]
fn row_n14_and_schema() {
    let clean = load_srd();
    assert!(!not_executed_findings(&clean, NOT_EXECUTED)
        .iter()
        .any(|d| d.pointer == "/target_bonus_stats"));
    let campaign = srd_with_heavy(&heavy(|v| v["target_bonus_stats"] = json!(["ward"])));
    let before = not_executed_findings(&clean, NOT_EXECUTED);
    let after = not_executed_findings(&campaign, NOT_EXECUTED);
    assert_eq!(after.len(), before.len() + 1, "{after:?}");
    let new: Vec<&Diagnostic> = after.iter().filter(|d| !before.contains(d)).collect();
    assert_eq!(new.len(), 1);
    assert_eq!(new[0].code, DiagnosticCode::NotExecuted);
    assert_eq!(new[0].file, Some(path("abilities/heavy.json")));
    assert_eq!(new[0].pointer, "/target_bonus_stats");
    assert_eq!(
        new[0].message,
        "no rule adds a target's stat to a roll; owner: F3"
    );
    assert_eq!(NOT_EXECUTED.len(), 48);
    let last = NOT_EXECUTED.last().unwrap();
    assert_eq!(
        (last.family, last.pattern, last.status, last.owner),
        (
            "crpg.ability",
            "/target_bonus_stats",
            "no rule adds a target's stat to a roll",
            "F3"
        )
    );

    let schemas = generated_schemas().unwrap();
    let schema: Value = serde_json::from_slice(&schemas["ability.schema.json"]).unwrap();
    assert!(schema["oneOf"][0]["properties"]
        .get("target_bonus_stats")
        .is_some());
    assert!(!schema["oneOf"][0]["required"]
        .as_array()
        .unwrap()
        .contains(&json!("target_bonus_stats")));
}
