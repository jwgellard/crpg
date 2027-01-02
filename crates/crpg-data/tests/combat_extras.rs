#![forbid(unsafe_code)]
//! T171a3d: the two worked rulesets and unchanged existing findings
//! (crpg-data only; no run time).
use crpg_data::{
    campaign_document_path, load_campaign, not_executed_findings, read_document, validate,
    validate_runnable, write_document, DataError, Diagnostic, DiagnosticCode, Document,
    LoadedCampaign, Severity, SourcePath, NOT_EXECUTED,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn srd_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/fixtures/combat_srd")
}

fn repo(relative: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(relative)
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
    load_campaign(&files, &engine).expect("combat_srd loads")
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

/// `write(read(write(read(x)))) == write(read(x))`.
fn stable_read(value: &Value) -> Vec<u8> {
    let doc = read_value(value).expect("reads");
    let first = write_document(&doc).unwrap();
    let reread = read_document(&first).unwrap();
    let second = write_document(&reread).unwrap();
    assert_eq!(
        first, second,
        "write(read(write(read(x)))) == write(read(x))"
    );
    first
}

fn add(campaign: &mut LoadedCampaign, file: &str, value: &Value) {
    campaign
        .documents
        .insert(path(file), read_value(value).unwrap());
}

/// Example (i)'s `U71`, `opportunity`.
fn opportunity() -> Value {
    json!({"schema": "crpg.ability/2", "id": u("71"), "slug": "opportunity", "name": "fixture.opportunity",
     "dice": "2d6", "attribute": "might", "outcome_table": u("19"),
     "damage": [{"outcome": {"type": "failure"}, "amount": 0}, {"outcome": {"type": "success"}, "amount": 3},
                {"outcome": {"type": "critical_success"}, "amount": 5}],
     "cost": 0, "extra_costs": [{"pool": u("70"), "amount": 1}], "ends_turn": false,
     "defense": {"type": "target_stat", "value": {"stat": "ward"}}, "requires_target": true, "allow_self_target": false,
     "reaction": {"trigger": {"type": "leaves_reach", "value": {"reach": 98304}}, "choice": "ask", "unanswered": "pass",
                  "requires": {"type": "not", "value": {"type": "has_tag", "value": "prone"}}}})
}

/// Example (i)'s `U72`, `brace`.
fn brace() -> Value {
    json!({"schema": "crpg.ability/2", "id": u("72"), "slug": "brace", "name": "fixture.brace",
     "dice": "1d6", "attribute": "resolve", "outcome_table": u("1A"),
     "damage": [{"outcome": {"type": "success"}, "amount": 0}, {"outcome": {"type": "failure"}, "amount": 0}],
     "cost": 0, "extra_costs": [{"pool": u("70"), "amount": 1}], "ends_turn": false, "effect": u("73"),
     "defense": {"type": "constant", "value": 6}, "requires_target": true, "allow_self_target": false,
     "reaction": {"trigger": {"type": "targeted"}, "choice": "auto",
                  "requires": {"type": "has_tag", "value": "shield"}}})
}

/// Example (i)'s `U73`, `braced`.
fn braced() -> Value {
    json!({"schema": "crpg.effect/1", "id": u("73"), "slug": "braced", "name": "fixture.braced",
     "aim": {"type": "slf"}, "mod_type": "brace", "policy": {"type": "stack_all"},
     "modifiers": [{"id": u("74"), "target": {"type": "stat", "value": {"stat": "ward"}}, "op": {"type": "add"},
                    "value": 2, "priority": 0, "name": null}], "duration_rounds": 1})
}

/// S3's ruleset: S's `U16` with the reaction pool and both reactions.
fn ruleset_s3() -> Value {
    let mut value = file_value("rulesets/srd-lite.json");
    value["pools"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id": u("70"), "max": 1, "refresh": {"type": "on_round_start"}}));
    value["abilities"] = json!([u("17"), u("18"), u("71"), u("72")]);
    value
}

/// S3: S with Example (i) added and its three locale keys in memory.
fn s3() -> LoadedCampaign {
    let mut campaign = load_srd();
    add(&mut campaign, "rulesets/srd-lite.json", &ruleset_s3());
    add(&mut campaign, "abilities/opportunity.json", &opportunity());
    add(&mut campaign, "abilities/brace.json", &brace());
    add(&mut campaign, "effects/braced.json", &braced());
    for document in campaign.documents.values_mut() {
        if let Document::Locale(locale) = document {
            for key in ["fixture.opportunity", "fixture.brace", "fixture.braced"] {
                locale.strings.insert(key.into(), "x".into());
            }
        }
    }
    campaign
}

/// Example (ii)'s ruleset: T171a1's `U50`, read alone, with the new stats,
/// armour pool, abilities and damage routes.
fn percentile() -> Value {
    json!({"schema": "crpg.ruleset/2", "id": u("50"), "slug": "percentile",
     "name": "fixture.percentile", "package": "percentile", "version": "0.1.0",
     "health_stat": "health", "attributes": ["stealth"],
     "stats": [{"kind": "int", "name": "stealth"}, {"kind": "int", "name": "healing_rate"},
               {"kind": "int", "name": "fatigue"}, {"kind": "int", "name": "load"},
               {"kind": "int", "name": "health"}, {"kind": "int", "name": "melee"},
               {"kind": "int", "name": "dodge"}, {"kind": "int", "name": "head_armour"}],
     "pools": [{"id": u("51"), "max": 6, "refresh": {"type": "on_turn_start"}},
               {"id": u("79"), "max": 20, "refresh": {"type": "never"}}],
     "abilities": [u("75"), u("76"), u("78")],
     "slots": [{"slot": "hand"}, {"slot": "body", "capacity": 3}],
     "item_totals": [{"stat": "load", "item_stat": "weight", "scope": "carried"}],
     "rests": [{"id": u("52"), "name": "fixture.rest.sleep", "seconds": 21600,
       "requires": {"type": "not", "value": {"type": "has_tag", "value": "enemies_near"}},
       "item_costs": [{"item": {"type": "tag", "value": "food"}, "amount": 1}],
       "recovers": [{"target": {"type": "stat", "value": "health"},
                     "amount": {"type": "stat", "value": "healing_rate"}},
                    {"target": {"type": "stat", "value": "fatigue"},
                     "amount": {"type": "fixed", "value": -2}},
                    {"target": {"type": "pool", "value": u("51")}}],
       "removes": [u("1B")]}],
     "damage_routes": [
       {"route": "body", "steps": [{"target": {"type": "pool", "value": u("79")}},
                                   {"target": {"type": "stat", "value": "health"}}]},
       {"route": "head", "steps": [{"target": {"type": "stat", "value": "head_armour"}},
                                   {"target": {"type": "stat", "value": "health"}}]}]})
}

/// Example (ii)'s roll-under outcome table `U77`.
fn roll_under() -> Value {
    json!({"schema": "crpg.outcome-table/1", "id": u("77"), "slug": "roll-under", "name": "fixture.roll_under",
     "bands": [{"min_margin": i64::MIN, "outcome": {"type": "critical_success"}},
               {"min_margin": -49, "outcome": {"type": "success"}},
               {"min_margin": 1, "outcome": {"type": "failure"}}],
     "natural_rules": []})
}

/// Example (ii)'s `U75`, `strike`.
fn strike() -> Value {
    json!({"schema": "crpg.ability/2", "id": u("75"), "slug": "strike", "name": "fixture.strike",
     "dice": "1d100", "attribute": "stealth", "outcome_table": u("77"),
     "damage": [{"outcome": {"type": "failure"}, "amount": 0},
                {"outcome": {"type": "success"}, "amount": 3, "dice": "1d6", "route": "body"},
                {"outcome": {"type": "critical_success"}, "amount": 8, "route": "head"}],
     "cost": 3, "extra_costs": [], "ends_turn": false, "defense": {"type": "actor_stat", "value": {"stat": "melee"}},
     "requires_target": true, "allow_self_target": false, "target_bonus_stats": ["dodge"]})
}

/// Example (ii)'s `U76`, `head-shot`.
fn head_shot() -> Value {
    json!({"schema": "crpg.ability/2", "id": u("76"), "slug": "head-shot", "name": "fixture.head_shot",
     "dice": "1d100", "attribute": "stealth", "outcome_table": u("77"),
     "damage": [{"outcome": {"type": "failure"}, "amount": 0},
                {"outcome": {"type": "success"}, "amount": 5, "dice": "1d6", "route": "head"},
                {"outcome": {"type": "critical_success"}, "amount": 10, "route": "head"}],
     "cost": 5, "extra_costs": [], "ends_turn": false, "defense": {"type": "actor_stat", "value": {"stat": "melee"}},
     "requires_target": true, "allow_self_target": false, "target_bonus_stats": ["dodge", "head_armour"]})
}

/// Example (ii)'s `U78`, `parting-strike`.
fn parting_strike() -> Value {
    json!({"schema": "crpg.ability/2", "id": u("78"), "slug": "parting-strike", "name": "fixture.parting_strike",
     "dice": "1d100", "attribute": "stealth", "outcome_table": u("77"),
     "damage": [{"outcome": {"type": "failure"}, "amount": 0}, {"outcome": {"type": "success"}, "amount": 3, "route": "body"}],
     "cost": 2, "extra_costs": [], "ends_turn": false, "defense": {"type": "actor_stat", "value": {"stat": "melee"}},
     "requires_target": true, "allow_self_target": false, "target_bonus_stats": ["dodge"],
     "reaction": {"trigger": {"type": "leaves_reach", "value": {"reach": 65536}}, "choice": "auto"}})
}

/// d1 (B-17).
#[test]
fn two_rulesets_read() {
    // Example (i)'s documents.
    for value in [ruleset_s3(), opportunity(), brace(), braced()] {
        let _ = stable_read(&value);
    }
    // Example (ii)'s documents, each read alone.
    for value in [
        percentile(),
        roll_under(),
        strike(),
        head_shot(),
        parting_strike(),
    ] {
        let _ = stable_read(&value);
    }

    let clean = load_srd();
    let clean_runnable = validate_runnable(&clean);
    let campaign = s3();
    assert_eq!(validate(&campaign), Vec::<Diagnostic>::new());
    let runnable = validate_runnable(&campaign);
    assert_eq!(runnable.len(), clean_runnable.len() + 2, "{runnable:?}");
    let new: Vec<&Diagnostic> = runnable
        .iter()
        .filter(|finding| !clean_runnable.contains(finding))
        .collect();
    assert_eq!(new.len(), 2, "{new:?}");
    for file in ["abilities/opportunity.json", "abilities/brace.json"] {
        let found = new
            .iter()
            .find(|finding| finding.file == Some(path(file)) && finding.pointer == "/reaction")
            .unwrap_or_else(|| panic!("{file}: {new:?}"));
        assert_eq!(found.code, DiagnosticCode::NotExecuted);
        assert_eq!(found.severity, Severity::Warning);
        assert_eq!(
            found.message,
            "no run time offers or takes a reaction; owner: F3"
        );
    }
    assert!(NOT_EXECUTED
        .iter()
        .any(|row| row.family == "crpg.ability" && row.pattern == "/reaction"));
    assert!(!not_executed_findings(&clean, NOT_EXECUTED)
        .iter()
        .any(|finding| finding.pointer == "/reaction"));
}

/// d2 (B-18): existing findings of S and the demo adventure equal T171a2's end
/// state.
#[test]
fn existing_findings_unchanged() {
    let implicit = |encounter: &str| Diagnostic {
        file: Some(path("campaign.json")),
        pointer: "/players".into(),
        severity: Severity::Warning,
        code: DiagnosticCode::ImplicitSeatPlan,
        message: format!(
            "no players: one slot controls the side of encounter {encounter}'s first participant"
        ),
        suggested_fix: Some("set players to choose what each player controls".into()),
    };

    let srd = load_srd();
    assert_eq!(validate(&srd), Vec::<Diagnostic>::new());
    assert_eq!(validate_runnable(&srd), vec![implicit(&u("1C"))]);

    let root = repo("campaigns/demo/adventure");
    let mut files = read_tree(&root);
    files.retain(|name, _| campaign_document_path(name.as_str()).unwrap().is_some());
    let engine: semver::Version = "0.1.0".parse().unwrap();
    let demo = load_campaign(&files, &engine).unwrap();
    assert_eq!(validate(&demo), Vec::<Diagnostic>::new());
    assert_eq!(
        validate_runnable(&demo),
        vec![implicit("0000000000000000000000000N")],
    );
}
