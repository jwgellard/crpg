#![forbid(unsafe_code)]
//! T171a3b: named damage routes on a ruleset and a damage entry's `route`
//! (crpg-data only; no run time).
use crpg_data::{
    explain_object, generated_schemas, not_executed_findings, read_document, validate,
    write_document, DamageTargetWire, DataError, Diagnostic, DiagnosticCode, Document,
    LoadedCampaign, Severity, SourcePath, NOT_EXECUTED,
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

/// The route list "Rd" of the contract.
fn rd() -> Value {
    json!([
        {"route": "body", "steps": [
            {"target": {"type": "stat", "value": "ward"}},
            {"target": {"type": "stat", "value": "health"}}]},
        {"route": "guard", "steps": [
            {"target": {"type": "pool", "value": u("1F")}},
            {"target": {"type": "stat", "value": "health"}}]}])
}

/// R+ with `damage_routes` set to `routes`.
fn ruleset_with(routes: Value) -> Value {
    let mut value = file_value("rulesets/srd-lite.json");
    value["damage_routes"] = routes;
    value
}

/// R+ changed by `change` after Rd is set.
fn rd_changed(change: impl FnOnce(&mut Value)) -> Value {
    let mut value = ruleset_with(rd());
    change(&mut value);
    value
}

fn body_step_0(target: Value) -> Value {
    rd_changed(|v| v["damage_routes"][0]["steps"][0] = json!({ "target": target }))
}

/// S with `ruleset` (when given) and `heavy` replaced.
fn campaign_with(ruleset: Option<&Value>, heavy: &Value) -> LoadedCampaign {
    let mut campaign = load_srd();
    if let Some(ruleset) = ruleset {
        campaign
            .documents
            .insert(path("rulesets/srd-lite.json"), read_value(ruleset).unwrap());
    }
    campaign
        .documents
        .insert(path("abilities/heavy.json"), read_value(heavy).unwrap());
    campaign
}

fn route_message(route: &str, tail: &str) -> String {
    format!("ruleset damage route {route:?} {tail}")
}

const NAME_RULE: &str = "must be 1-32 bytes of a-z, 0-9 and _ starting with a-z";

/// b1 (B-5).
#[test]
fn damage_route_wire_decodes_exactly() {
    for value in [
        json!({"type": "stat", "value": "ward"}),
        json!({"type": "pool", "value": "0000000000000000000000001F"}),
    ] {
        let decoded: DamageTargetWire = serde_json::from_value(value.clone()).unwrap();
        assert_eq!(serde_json::to_value(&decoded).unwrap(), value);
    }
    assert!(matches!(
        serde_json::from_value::<DamageTargetWire>(json!({"type": "stat", "value": "ward"}))
            .unwrap(),
        DamageTargetWire::Stat(_)
    ));
    assert!(matches!(
        serde_json::from_value::<DamageTargetWire>(
            json!({"type": "pool", "value": "0000000000000000000000001F"})
        )
        .unwrap(),
        DamageTargetWire::Pool(_)
    ));
    for bad in [
        json!({"type": "limb", "value": "a"}),
        json!({"type": "stat"}),
        json!({"type": "stat", "value": "a", "x": 1}),
        json!({"type": "pool", "value": "nope"}),
    ] {
        assert!(
            serde_json::from_value::<DamageTargetWire>(bad.clone()).is_err(),
            "{bad}"
        );
    }
    // A step with a `take` member, and a route without `steps`, fail the read.
    let with_take = ruleset_with(json!([{"route": "body", "steps": [
        {"target": {"type": "stat", "value": "a"}, "take": {"type": "all"}}]}]));
    assert!(read_value(&with_take).is_err());
    let no_steps = ruleset_with(json!([{"route": "body"}]));
    assert!(read_value(&no_steps).is_err());
    let extra = ruleset_with(json!([{"route": "body", "x": 1, "steps": [
        {"target": {"type": "stat", "value": "health"}}]}]));
    assert!(read_value(&extra).is_err());
}

/// b2 (B-6).
#[test]
fn damage_route_rules() {
    let doc = read_value(&ruleset_with(rd())).expect("Rd reads");
    let Document::Ruleset(ruleset) = &doc else {
        panic!("ruleset")
    };
    assert_eq!(ruleset.damage_routes.as_ref().unwrap().len(), 2);

    let health = json!({"type": "stat", "value": "health"});
    let one = |name: &str| json!({"route": name, "steps": [{"target": health.clone()}]});

    // (1) count.
    assert_eq!(
        refused(&ruleset_with(json!([]))),
        "ruleset damage_routes must list 1..=64 routes"
    );
    let many = |n: usize| Value::Array((0..n).map(|i| one(&format!("r{i}"))).collect());
    assert_eq!(
        refused(&ruleset_with(many(65))),
        "ruleset damage_routes must list 1..=64 routes"
    );
    read_value(&ruleset_with(many(64))).expect("64 read");

    // (2) names.
    for bad in ["Body", "", &"a".repeat(33)] {
        assert_eq!(
            refused(&ruleset_with(json!([one(bad)]))),
            route_message(bad, NAME_RULE),
            "{bad:?}"
        );
    }
    read_value(&ruleset_with(json!([one(&"a".repeat(32))]))).expect("32 bytes read");
    // (3) repeat.
    assert_eq!(
        refused(&ruleset_with(json!([one("body"), one("body")]))),
        route_message("body", "appears twice")
    );
    // (4) steps count.
    assert_eq!(
        refused(&rd_changed(|v| v["damage_routes"][0]["steps"] = json!([]))),
        route_message("body", "must list 1..=8 steps")
    );
    assert_eq!(
        refused(&rd_changed(|v| {
            v["damage_routes"][0]["steps"] = Value::Array(vec![json!({"target": health}); 9]);
        })),
        route_message("body", "must list 1..=8 steps")
    );
    // Eight distinct targets read.
    let mut eight = file_value("rulesets/srd-lite.json");
    eight["stats"]
        .as_array_mut()
        .unwrap()
        .push(json!({"kind": "int", "name": "grit"}));
    eight["damage_routes"] = json!([{"route": "all", "steps": [
        {"target": {"type": "stat", "value": "might"}},
        {"target": {"type": "stat", "value": "guile"}},
        {"target": {"type": "stat", "value": "resolve"}},
        {"target": {"type": "stat", "value": "ward"}},
        {"target": {"type": "stat", "value": "grit"}},
        {"target": {"type": "stat", "value": "health"}},
        {"target": {"type": "pool", "value": u("1E")}},
        {"target": {"type": "pool", "value": u("1F")}}]}]);
    read_value(&eight).expect("eight read");

    // (5) stats.
    let d5 = |stat: &str| {
        route_message(
            "body",
            &format!("step 0 names stat {stat:?}, which is neither the health stat nor a declared int stat without derived"),
        )
    };
    assert_eq!(
        refused(&body_step_0(json!({"type": "stat", "value": "nope"}))),
        d5("nope")
    );
    let mut fixed = body_step_0(json!({"type": "stat", "value": "f"}));
    fixed["stats"]
        .as_array_mut()
        .unwrap()
        .push(json!({"kind": "fixed", "name": "f"}));
    assert_eq!(refused(&fixed), d5("f"));
    let mut derived = body_step_0(json!({"type": "stat", "value": "d"}));
    derived["stats"]
        .as_array_mut()
        .unwrap()
        .push(json!({"kind": "int", "name": "d", "derived": {"type": "stat", "value": "might"}}));
    assert_eq!(refused(&derived), d5("d"));
    read_value(&rd_changed(|v| {
        v["damage_routes"][0]["steps"] = json!([
            {"target": {"type": "stat", "value": "health"}},
            {"target": {"type": "stat", "value": "ward"}}]);
    }))
    .expect("health reads");
    // The index is the step's own, not always 0.
    let second = |target: Value| {
        refused(&rd_changed(|v| {
            v["damage_routes"][0]["steps"] = json!([
                {"target": {"type": "stat", "value": "health"}},
                {"target": target}]);
        }))
    };
    assert_eq!(
        second(json!({"type": "stat", "value": "nope"})),
        route_message(
            "body",
            "step 1 names stat \"nope\", which is neither the health stat nor a declared int stat without derived"
        )
    );
    assert_eq!(
        second(json!({"type": "pool", "value": u("99")})),
        route_message(
            "body",
            &format!(
                "step 1 names pool {}, which this ruleset does not declare",
                u("99")
            )
        )
    );
    // (6) pools.
    assert_eq!(
        refused(&body_step_0(json!({"type": "pool", "value": u("99")}))),
        route_message(
            "body",
            &format!(
                "step 0 names pool {}, which this ruleset does not declare",
                u("99")
            )
        )
    );
    // (7) repeats.
    let d7 = route_message("body", "step 1 repeats an earlier step's target");
    assert_eq!(
        refused(&rd_changed(|v| {
            v["damage_routes"][0]["steps"][1] =
                json!({"target": {"type": "stat", "value": "ward"}});
        })),
        d7
    );
    assert_eq!(
        refused(&rd_changed(|v| {
            v["damage_routes"][0]["steps"] = json!([
                {"target": {"type": "pool", "value": u("1F")}},
                {"target": {"type": "pool", "value": u("1F")}}]);
        })),
        d7
    );
    // Precedence: the name rule precedes the steps rule.
    assert_eq!(
        refused(&ruleset_with(json!([{"route": "Bad", "steps": []}]))),
        route_message("Bad", NAME_RULE)
    );
}

/// b3 (B-7).
#[test]
fn damage_entry_route_rule() {
    read_value(&heavy(|v| v["damage"][1]["route"] = json!("body"))).expect("reads");
    for bad in ["Body", ""] {
        assert_eq!(
            refused(&heavy(|v| v["damage"][1]["route"] = json!(bad))),
            format!("ability damage entry 1 route {bad:?} {NAME_RULE}")
        );
    }
    assert_eq!(
        refused(&heavy(|v| {
            v["target_bonus_stats"] = json!([]);
            v["damage"][1]["route"] = json!("");
        })),
        "ability target_bonus_stats must be a nonempty list of distinct nonempty names"
    );
}

fn v2(route: &str, index: usize) -> Diagnostic {
    Diagnostic {
        file: Some(path("abilities/heavy.json")),
        pointer: format!("/damage/{index}/route"),
        severity: Severity::Error,
        code: DiagnosticCode::UnknownDamageRoute,
        message: format!(
            "unknown damage route {route:?} for ability: not a damage route of ruleset {}",
            u("16")
        ),
        suggested_fix: Some(
            "use a damage route the ruleset declares, or remove route to land on health"
                .to_string(),
        ),
    }
}

/// b4 (B-8, B-9, B-11).
#[test]
fn damage_route_resolves() {
    let routed = heavy(|v| {
        v["damage"][1]["route"] = json!("body");
        v["damage"][2]["route"] = json!("guard");
    });
    let rd_ruleset = ruleset_with(rd());
    let campaign = campaign_with(Some(&rd_ruleset), &routed);
    assert_eq!(validate(&campaign), Vec::<Diagnostic>::new());
    let report = explain_object(&campaign, u("16").parse().unwrap())
        .unwrap()
        .expect("U16");
    let report: Value = serde_json::from_slice(&report).unwrap();
    assert!(
        report["outbound"]
            .as_array()
            .unwrap()
            .iter()
            .any(
                |edge| edge["pointer"] == "/damage_routes/1/steps/0/target/value"
                    && edge["target"] == u("1F")
            ),
        "{report}"
    );

    let nope = heavy(|v| v["damage"][1]["route"] = json!("nope"));
    let campaign = campaign_with(Some(&rd_ruleset), &nope);
    assert_eq!(validate(&campaign), vec![v2("nope", 1)]);
    assert_eq!(
        v2("nope", 1).message,
        "unknown damage route \"nope\" for ability: not a damage route of ruleset 00000000000000000000000016"
    );

    // No `damage_routes` at all: the name resolves nowhere.
    let body = heavy(|v| v["damage"][1]["route"] = json!("body"));
    assert_eq!(validate(&campaign_with(None, &body)), vec![v2("body", 1)]);

    // Orphan: U17 removed from U16's abilities.
    let mut orphan_ruleset = ruleset_with(rd());
    orphan_ruleset["abilities"] = json!([u("18")]);
    let campaign = campaign_with(Some(&orphan_ruleset), &nope);
    assert!(!validate(&campaign)
        .iter()
        .any(|d| d.pointer == "/damage/1/route"));

    assert_eq!(
        DiagnosticCode::UnknownDamageRoute.as_str(),
        "unknown_damage_route"
    );
    assert!(DiagnosticCode::MisplacedEffect < DiagnosticCode::UnknownDamageRoute);
}

/// b5 (B-10).
#[test]
fn absent_routes_are_today() {
    // T171a1 L5's file set: every non-lock file of S except the placements
    // document and the ruleset source files.
    let mut files = read_tree(&srd_root());
    let sources = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/srd-lite");
    files.extend(
        read_tree(&sources)
            .into_iter()
            .map(|(path, bytes)| (format!("ruleset-source/{path}").parse().unwrap(), bytes)),
    );
    let mut checked = 0;
    for (name, bytes) in &files {
        let name = name.as_str();
        if name.ends_with(".lock") || name == "areas/start/placements.json" {
            continue;
        }
        let document = read_document(bytes).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(&write_document(&document).unwrap(), bytes, "{name}");
        let text = String::from_utf8_lossy(bytes);
        assert!(
            !text.contains("damage_routes") && !text.contains("\"route\""),
            "{name}"
        );
        checked += 1;
    }
    assert!(checked >= 20, "{checked}");

    // `null` reads as absent and writes no key.
    let doc = read_value(&heavy(|v| v["damage"][1]["route"] = Value::Null)).expect("reads");
    let Document::Ability(ability) = &doc else {
        panic!("ability")
    };
    assert_eq!(ability.damage[1].route, None);
    let written: Value = serde_json::from_slice(&write_document(&doc).unwrap()).unwrap();
    assert!(written["damage"][1].get("route").is_none());
    let doc = read_value(&ruleset_with(Value::Null)).expect("reads");
    let Document::Ruleset(ruleset) = &doc else {
        panic!("ruleset")
    };
    assert_eq!(ruleset.damage_routes, None);
    let written: Value = serde_json::from_slice(&write_document(&doc).unwrap()).unwrap();
    assert!(written.get("damage_routes").is_none());

    // Present ones re-encode as authored.
    let doc = read_value(&ruleset_with(rd())).unwrap();
    let bytes = write_document(&doc).unwrap();
    let written: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(written["damage_routes"], rd());
    assert_eq!(read_document(&bytes).unwrap(), doc);
    let doc = read_value(&heavy(|v| v["damage"][1]["route"] = json!("body"))).unwrap();
    let bytes = write_document(&doc).unwrap();
    let written: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(written["damage"][1]["route"], json!("body"));
    assert!(written["damage"][0].get("route").is_none());
    assert!(written["damage"][2].get("route").is_none());
    assert_eq!(read_document(&bytes).unwrap(), doc);
}

/// b6 (B-11).
#[test]
fn rows_n15_n16_and_schemas() {
    let clean = load_srd();
    let before = not_executed_findings(&clean, NOT_EXECUTED);
    assert!(!before
        .iter()
        .any(|d| d.pointer == "/damage_routes" || d.pointer == "/damage/1/route"));
    let body = heavy(|v| v["damage"][1]["route"] = json!("body"));
    let campaign = campaign_with(Some(&ruleset_with(rd())), &body);
    let after = not_executed_findings(&campaign, NOT_EXECUTED);
    let new: Vec<&Diagnostic> = after.iter().filter(|d| !before.contains(d)).collect();
    assert_eq!(after.len(), before.len() + 2, "{after:?}");
    assert_eq!(new.len(), 2, "{new:?}");
    let find = |file: &str, pointer: &str| {
        new.iter()
            .find(|d| d.file == Some(path(file)) && d.pointer == pointer)
            .unwrap_or_else(|| panic!("{file} {pointer}: {new:?}"))
    };
    assert_eq!(
        find("rulesets/srd-lite.json", "/damage_routes").message,
        "no run time routes damage through a declared route; owner: F3"
    );
    assert_eq!(
        find("abilities/heavy.json", "/damage/1/route").message,
        "no run time reads a damage entry's route; owner: F3"
    );
    assert!(new.iter().all(|d| d.code == DiagnosticCode::NotExecuted));
    assert_eq!(NOT_EXECUTED.len(), 51);
    for (index, family, pattern, status) in [
        (
            48,
            "crpg.ruleset",
            "/damage_routes",
            "no run time routes damage through a declared route",
        ),
        (
            49,
            "crpg.ability",
            "/damage/*/route",
            "no run time reads a damage entry's route",
        ),
    ] {
        let row = &NOT_EXECUTED[index];
        assert_eq!(
            (row.family, row.pattern, row.status, row.owner),
            (family, pattern, status, "F3")
        );
    }

    let schemas = generated_schemas().unwrap();
    let ruleset: Value = serde_json::from_slice(&schemas["ruleset.schema.json"]).unwrap();
    assert!(ruleset["oneOf"][0]["properties"]
        .get("damage_routes")
        .is_some());
    assert!(!ruleset["oneOf"][0]["required"]
        .as_array()
        .unwrap()
        .contains(&json!("damage_routes")));
    assert_eq!(
        ruleset["$defs"]["DamageTargetWire"]["oneOf"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(
        ruleset["$defs"]["DamageStepWire"]["required"],
        json!(["target"])
    );
    assert!(ruleset["$defs"].get("DamageRouteWire").is_some());
    let ability: Value = serde_json::from_slice(&schemas["ability.schema.json"]).unwrap();
    let entry = &ability["$defs"]["DamageEntry"];
    assert!(entry["properties"].get("route").is_some());
    assert!(!entry["required"]
        .as_array()
        .unwrap()
        .contains(&json!("route")));
}
