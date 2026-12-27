#![forbid(unsafe_code)]
//! T171a1c: ruleset slots, item totals and item costs (crpg-data only; no run
//! time).
use crpg_data::{
    generated_schemas, not_executed_findings, read_document, validate, DataError, Diagnostic,
    DiagnosticCode, Document, LoadedCampaign, SourcePath, NOT_EXECUTED,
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

/// S's ruleset with `stats` extended and a member added.
fn ruleset_with(extra_stats: &[Value], key: &str, member: Value) -> Value {
    let mut value = file_value("rulesets/srd-lite.json");
    for stat in extra_stats {
        value["stats"].as_array_mut().unwrap().push(stat.clone());
    }
    value[key] = member;
    value
}

fn load_stat() -> Value {
    json!({"kind": "int", "name": "load"})
}

fn slots(member: Value) -> Value {
    ruleset_with(&[], "slots", member)
}

fn totals(extra_stats: &[Value], member: Value) -> Value {
    ruleset_with(extra_stats, "item_totals", member)
}

const SLOT_GRAMMAR: &str = "must be 1-32 bytes of a-z, 0-9 and _ starting with a-z";

/// Q7 (B-11).
#[test]
fn slot_rules() {
    let doc = read_value(&slots(
        json!([{"slot": "main_hand"}, {"slot": "body", "capacity": 2}]),
    ))
    .expect("reads");
    let Document::Ruleset(ruleset) = &doc else {
        panic!("ruleset")
    };
    let slots = ruleset.slots.as_ref().unwrap();
    assert_eq!(slots[0].capacity, None);
    assert_eq!(slots[1].capacity, Some(2));
    let bytes = crpg_data::write_document(&doc).unwrap();
    assert_eq!(read_document(&bytes).unwrap(), doc);

    assert_eq!(
        refused(&slots_json(json!([]))),
        "ruleset slots must list at least one slot"
    );
    let long = "a".repeat(33);
    for bad in ["Main", "_a", "", long.as_str()] {
        assert_eq!(
            refused(&slots_json(json!([{"slot": bad}]))),
            format!("ruleset slot {bad:?} {SLOT_GRAMMAR}")
        );
    }
    assert_eq!(
        refused(&slots_json(
            json!([{"slot": "main_hand"}, {"slot": "main_hand"}])
        )),
        "ruleset slot \"main_hand\" appears twice"
    );
    assert_eq!(
        refused(&slots_json(json!([{"slot": "a", "capacity": 0}]))),
        "ruleset slot \"a\" capacity must be at least one"
    );
    assert!(read_value(&slots_json(json!([{"slot": "a", "capacity": 1, "x": 1}]))).is_err());
    read_value(&slots_json(json!([{"slot": "a".repeat(32)}]))).expect("32 bytes read");
    assert_eq!(
        refused(&slots_json(json!([{"slot": "A"}, {"slot": "A"}]))),
        format!("ruleset slot \"A\" {SLOT_GRAMMAR}")
    );
}

fn slots_json(member: Value) -> Value {
    slots(member)
}

/// Q8 (B-12).
#[test]
fn item_total_rules() {
    let good = json!([{"stat": "load", "item_stat": "weight", "scope": "equipped"}]);
    let doc = read_value(&totals(&[load_stat()], good)).expect("reads");
    let Document::Ruleset(ruleset) = &doc else {
        panic!("ruleset")
    };
    assert_eq!(ruleset.item_totals.as_ref().unwrap().len(), 1);
    let bytes = crpg_data::write_document(&doc).unwrap();
    assert_eq!(read_document(&bytes).unwrap(), doc);

    assert_eq!(
        refused(&totals(&[load_stat()], json!([]))),
        "ruleset item_totals must list at least one total"
    );
    let fixed = json!({"kind": "fixed", "name": "f"});
    let derived =
        json!({"kind": "int", "name": "d", "derived": {"type": "stat", "value": "might"}});
    for stat in ["health", "nope", "f", "d"] {
        let entry = json!([{"stat": stat, "item_stat": "weight", "scope": "carried"}]);
        assert_eq!(
            refused(&totals(&[load_stat(), fixed.clone(), derived.clone()], entry)),
            format!(
                "ruleset item total {stat:?} must name a declared int stat that is neither health nor derived"
            )
        );
    }
    let twice = json!([
        {"stat": "load", "item_stat": "weight", "scope": "carried"},
        {"stat": "load", "item_stat": "bulk", "scope": "carried"}
    ]);
    assert_eq!(
        refused(&totals(&[load_stat()], twice)),
        "ruleset item total \"load\" appears twice"
    );
    let empty = json!([{"stat": "load", "item_stat": "", "scope": "carried"}]);
    assert_eq!(
        refused(&totals(&[load_stat()], empty)),
        "ruleset item total \"load\" must name a nonempty item stat"
    );
    let held = json!([{"stat": "load", "item_stat": "weight", "scope": "held"}]);
    assert!(read_value(&totals(&[load_stat()], held)).is_err());
    // Precedence: slots before item totals.
    let mut both = totals(&[load_stat()], json!([]));
    both["slots"] = json!([]);
    assert_eq!(refused(&both), "ruleset slots must list at least one slot");
}

/// B-12 (2)-(4) check order within item totals.
#[test]
fn item_total_check_order() {
    let t2 = "ruleset item total \"nope\" must name a declared int stat that is neither health nor derived";
    // T2 before T4 on one entry.
    let t2_t4 = json!([{"stat": "nope", "item_stat": "", "scope": "carried"}]);
    assert_eq!(refused(&totals(&[load_stat()], t2_t4)), t2);
    // T2 before T3 across two entries.
    let t2_t3 = json!([
        {"stat": "nope", "item_stat": "weight", "scope": "carried"},
        {"stat": "nope", "item_stat": "weight", "scope": "carried"}
    ]);
    assert_eq!(refused(&totals(&[load_stat()], t2_t3)), t2);
    // T3 before T4 on the later entry.
    let t3_t4 = json!([
        {"stat": "load", "item_stat": "weight", "scope": "carried"},
        {"stat": "load", "item_stat": "", "scope": "carried"}
    ]);
    assert_eq!(
        refused(&totals(&[load_stat()], t3_t4)),
        "ruleset item total \"load\" appears twice"
    );
}

/// B-13 (2)-(4) check order within one item cost.
#[test]
fn item_cost_check_order() {
    let p1 = format!("{NO_ITEM_COST} amount must be at least one");
    let p2 = format!("{NO_ITEM_COST} tag must be nonempty");
    let p3 = format!("{NO_ITEM_COST} charge stat must be nonempty");
    let all = json!([{"item": {"type": "tag", "value": ""}, "amount": 0, "charge": ""}]);
    assert_eq!(refused(&heavy_with(all)), p1);
    let p1_p3 = json!([{"item": {"type": "tag", "value": "bomb"}, "amount": 0, "charge": ""}]);
    assert_eq!(refused(&heavy_with(p1_p3)), p1);
    let p2_p3 = json!([{"item": {"type": "tag", "value": ""}, "amount": 1, "charge": ""}]);
    assert_eq!(refused(&heavy_with(p2_p3)), p2);
    let p3_only = json!([{"item": {"type": "tag", "value": "bomb"}, "amount": 1, "charge": ""}]);
    assert_eq!(refused(&heavy_with(p3_only)), p3);
}

fn heavy_with(costs: Value) -> Value {
    let mut value = file_value("abilities/heavy.json");
    value["item_costs"] = costs;
    value
}

const NO_ITEM_COST: &str = "ability item cost";

/// Q9 (B-13).
#[test]
fn item_cost_rules() {
    let tag = json!([{"item": {"type": "tag", "value": "bomb"}, "amount": 1}]);
    read_value(&heavy_with(tag)).expect("tag cost reads");
    let prefab =
        json!([{"item": {"type": "prefab", "value": u("43")}, "amount": 2, "charge": "charges"}]);
    let doc = read_value(&heavy_with(prefab)).expect("prefab cost reads");
    let Document::Ability(ability) = &doc else {
        panic!("ability")
    };
    assert_eq!(ability.item_costs.as_ref().unwrap()[0].amount, 2);
    let bytes = crpg_data::write_document(&doc).unwrap();
    assert_eq!(read_document(&bytes).unwrap(), doc);

    assert_eq!(
        refused(&heavy_with(json!([]))),
        "ability item_costs must list at least one cost"
    );
    let zero = json!([{"item": {"type": "tag", "value": "bomb"}, "amount": 0}]);
    assert_eq!(
        refused(&heavy_with(zero)),
        format!("{NO_ITEM_COST} amount must be at least one")
    );
    let empty_tag = json!([{"item": {"type": "tag", "value": ""}, "amount": 1}]);
    assert_eq!(
        refused(&heavy_with(empty_tag)),
        format!("{NO_ITEM_COST} tag must be nonempty")
    );
    let empty_charge = json!([{"item": {"type": "tag", "value": "a"}, "amount": 1, "charge": ""}]);
    assert_eq!(
        refused(&heavy_with(empty_charge)),
        format!("{NO_ITEM_COST} charge stat must be nonempty")
    );
    let no_amount = json!([{"item": {"type": "prefab", "value": u("43")}}]);
    assert!(read_value(&heavy_with(no_amount)).is_err());
    // The empty-spend rule is unchanged.
    let mut free = heavy_with(json!([{"item": {"type": "tag", "value": "bomb"}, "amount": 1}]));
    free["cost"] = json!(0);
    assert_eq!(
        refused(&free),
        "ability must spend something: cost or extra costs"
    );

    // References.
    let with_cost = |item: Value| {
        let mut campaign = load_srd();
        campaign.documents.insert(
            path("items/ration.json"),
            read_value(
                &json!({"schema": "crpg.item/2", "id": u("43"), "slug": "ration",
              "name": "fixture.ration", "stats": {}, "tags": ["ration"]}),
            )
            .unwrap(),
        );
        for document in campaign.documents.values_mut() {
            if let Document::Locale(locale) = document {
                locale.strings.insert("fixture.ration".into(), "x".into());
            }
        }
        campaign.documents.insert(
            path("abilities/heavy.json"),
            read_value(&heavy_with(json!([{"item": item, "amount": 1}]))).unwrap(),
        );
        validate(&campaign)
    };
    assert_eq!(
        with_cost(json!({"type": "prefab", "value": u("43")})),
        Vec::<Diagnostic>::new()
    );
    assert_eq!(
        with_cost(json!({"type": "tag", "value": "ration"})),
        Vec::<Diagnostic>::new()
    );
    let findings = with_cost(json!({"type": "prefab", "value": u("99")}));
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].code, DiagnosticCode::DanglingReference);
    assert_eq!(findings[0].file, Some(path("abilities/heavy.json")));
    assert_eq!(findings[0].pointer, "/item_costs/0/item/value");
    assert_eq!(
        findings[0].message,
        format!("dangling ability item cost item reference to {}", u("99"))
    );
}

/// Q10 (B-11 to B-13): the three new rows fire once each.
#[test]
fn rows_n6_to_n8() {
    assert!(NOT_EXECUTED.len() >= 42);
    let new_rows = &NOT_EXECUTED[39..42];
    let rows: Vec<(&str, &str, &str, &str)> = new_rows
        .iter()
        .map(|r| (r.family, r.pattern, r.status, r.owner))
        .collect();
    assert_eq!(
        rows,
        vec![
            (
                "crpg.ruleset",
                "/slots",
                "no run time uses equipment slots",
                "F3"
            ),
            (
                "crpg.ruleset",
                "/item_totals",
                "no run time sums item stats into a stat",
                "F3"
            ),
            (
                "crpg.ability",
                "/item_costs",
                "no run time pays an ability's item cost",
                "F3"
            ),
        ]
    );
    assert_eq!(not_executed_findings(&load_srd(), new_rows), Vec::new());

    let mut campaign = load_srd();
    let mut ruleset = totals(
        &[load_stat()],
        json!([{"stat": "load", "item_stat": "weight", "scope": "carried"}]),
    );
    ruleset["slots"] = json!([{"slot": "hand"}]);
    campaign.documents.insert(
        path("rulesets/srd-lite.json"),
        read_value(&ruleset).unwrap(),
    );
    campaign.documents.insert(
        path("abilities/heavy.json"),
        read_value(&heavy_with(
            json!([{"item": {"type": "tag", "value": "bomb"}, "amount": 1}]),
        ))
        .unwrap(),
    );
    let findings = not_executed_findings(&campaign, new_rows);
    let got: Vec<(String, &str)> = findings
        .iter()
        .map(|d| (d.file.as_ref().unwrap().to_string(), d.pointer.as_str()))
        .collect();
    assert_eq!(
        got,
        vec![
            ("abilities/heavy.json".to_string(), "/item_costs"),
            ("rulesets/srd-lite.json".to_string(), "/item_totals"),
            ("rulesets/srd-lite.json".to_string(), "/slots"),
        ]
    );
    assert!(findings
        .iter()
        .all(|d| d.code == DiagnosticCode::NotExecuted));

    let schemas: BTreeMap<String, Value> = generated_schemas()
        .unwrap()
        .into_iter()
        .map(|(name, bytes)| (name, serde_json::from_slice(&bytes).unwrap()))
        .collect();
    for (file, name) in [
        ("ruleset.schema.json", "slots"),
        ("ruleset.schema.json", "item_totals"),
        ("ability.schema.json", "item_costs"),
    ] {
        assert!(schemas[file]["oneOf"][0]["properties"].get(name).is_some());
        let required = schemas[file]["oneOf"][0]["required"].as_array().unwrap();
        assert!(!required.contains(&json!(name)), "{file} {name}");
    }
}
