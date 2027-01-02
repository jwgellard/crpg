#![forbid(unsafe_code)]
//! T171a3c: the reaction block on an ability (crpg-data only; no run time).
use crpg_core::Fx16_16;
use crpg_data::{
    generated_schemas, not_executed_findings, read_document, validate, write_document, DataError,
    Diagnostic, DiagnosticCode, Document, LoadedCampaign, ReactionChoiceWire, ReactionTriggerWire,
    ReactionUnansweredWire, Severity, SourcePath, NOT_EXECUTED, REACTION_TRIGGER_KINDS,
    RESERVED_REACTION_TRIGGER_KINDS,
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

/// Example (i)'s `effects/braced.json`.
fn braced() -> Value {
    json!({"schema": "crpg.effect/1", "id": u("73"), "slug": "braced", "name": "fixture.braced",
     "aim": {"type": "slf"}, "mod_type": "brace", "policy": {"type": "stack_all"},
     "modifiers": [{"id": u("74"), "target": {"type": "stat", "value": {"stat": "ward"}}, "op": {"type": "add"},
                    "value": 2, "priority": 0, "name": null}], "duration_rounds": 1})
}

/// `U71` with `change` applied.
fn opp(change: impl FnOnce(&mut Value)) -> Value {
    let mut value = opportunity();
    change(&mut value);
    value
}

/// `U72` with `change` applied.
fn brc(change: impl FnOnce(&mut Value)) -> Value {
    let mut value = brace();
    change(&mut value);
    value
}

/// S3's ruleset: S's `U16` with the reaction pool and both abilities.
fn ruleset_s3() -> Value {
    let mut value = file_value("rulesets/srd-lite.json");
    value["pools"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id": u("70"), "max": 1, "refresh": {"type": "on_round_start"}}));
    value["abilities"] = json!([u("17"), u("18"), u("71"), u("72")]);
    value
}

fn add(campaign: &mut LoadedCampaign, file: &str, value: &Value) {
    campaign
        .documents
        .insert(path(file), read_value(value).unwrap());
}

/// S3: S with Example (i) added, the three locale keys in memory; `ruleset`
/// replaces the ruleset source and `opp` / `brc` the two abilities.
fn s3_with(ruleset: &Value, opportunity: &Value, brace: &Value) -> LoadedCampaign {
    let mut campaign = load_srd();
    add(&mut campaign, "rulesets/srd-lite.json", ruleset);
    add(&mut campaign, "abilities/opportunity.json", opportunity);
    add(&mut campaign, "abilities/brace.json", brace);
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

fn s3() -> LoadedCampaign {
    s3_with(&ruleset_s3(), &opportunity(), &brace())
}

fn trigger_of(value: &Value) -> Value {
    value["reaction"]["trigger"].clone()
}

/// c1 (B-12).
#[test]
fn reaction_trigger_decodes_exactly() {
    assert_eq!(REACTION_TRIGGER_KINDS, ["leaves_reach", "targeted"]);
    assert_eq!(RESERVED_REACTION_TRIGGER_KINDS, ["attacked"]);

    for good in [
        json!({"type": "leaves_reach", "value": {"reach": 98304}}),
        json!({"type": "targeted"}),
    ] {
        let decoded: ReactionTriggerWire = serde_json::from_value(good.clone()).unwrap();
        assert_eq!(serde_json::to_value(decoded).unwrap(), good);
    }
    assert!(matches!(
        serde_json::from_value::<ReactionTriggerWire>(json!({"type": "targeted"})).unwrap(),
        ReactionTriggerWire::Targeted
    ));
    assert!(matches!(
        serde_json::from_value::<ReactionTriggerWire>(
            json!({"type": "leaves_reach", "value": {"reach": 5}})
        )
        .unwrap(),
        ReactionTriggerWire::LeavesReach { reach } if reach.to_raw() == 5
    ));
    // The base documents themselves read.
    assert_eq!(trigger_of(&opportunity())["type"], "leaves_reach");
    read_value(&opportunity()).expect("U71 reads");

    // (2) reserved, (3) unknown, (1) not an object with a string type.
    let with = |trigger: Value| opp(|v| v["reaction"]["trigger"] = trigger);
    assert_eq!(
        refused(&with(json!({"type": "attacked"}))),
        "ability reaction trigger kind \"attacked\" is reserved"
    );
    assert_eq!(
        refused(&with(json!({"type": "overwatch"}))),
        "unknown ability reaction trigger kind \"overwatch\""
    );
    for bad in [json!({"value": 1}), json!({"type": 7}), json!("targeted")] {
        assert_eq!(
            refused(&with(bad.clone())),
            "ability reaction trigger must be an object with a string type",
            "{bad}"
        );
    }
    // (4) exact keys and value shape: each fails decoding.
    for bad in [
        json!({"type": "targeted", "value": null}),
        json!({"type": "leaves_reach"}),
        json!({"type": "leaves_reach", "value": {"reach": 1, "x": 0}}),
        json!({"type": "leaves_reach", "value": {"reach": 1}, "x": 0}),
        json!({"type": "leaves_reach", "value": {}}),
        json!({"type": "leaves_reach", "value": {"reach": "1"}}),
        json!({"type": "leaves_reach", "value": {"reach": 2147483648_i64}}),
    ] {
        assert!(
            serde_json::from_value::<ReactionTriggerWire>(bad.clone()).is_err(),
            "{bad}"
        );
        assert!(read_value(&with(bad.clone())).is_err(), "{bad}");
    }
}

/// c2 (B-13, B-14).
#[test]
fn reaction_rules() {
    let doc = read_value(&opportunity()).expect("U71 reads");
    let Document::Ability(ability) = &doc else {
        panic!("ability")
    };
    let reaction = ability.reaction.as_ref().unwrap();
    assert_eq!(reaction.choice, ReactionChoiceWire::Ask);
    assert_eq!(reaction.unanswered, Some(ReactionUnansweredWire::Pass));
    assert!(reaction.requires.is_some());
    let doc = read_value(&brace()).expect("U72 reads");
    let Document::Ability(ability) = &doc else {
        panic!("ability")
    };
    assert_eq!(
        ability.reaction.as_ref().unwrap().choice,
        ReactionChoiceWire::Auto
    );
    assert_eq!(ability.reaction.as_ref().unwrap().unanswered, None);

    // B-13: decode failures.
    assert!(read_value(&opp(|v| v["reaction"]["choice"] = json!("maybe"))).is_err());
    assert!(read_value(&opp(|v| v["reaction"]["unanswered"] = json!("maybe"))).is_err());
    assert!(read_value(&opp(|v| {
        v["reaction"].as_object_mut().unwrap().remove("choice");
    }))
    .is_err());
    assert!(read_value(&opp(|v| {
        v["reaction"].as_object_mut().unwrap().remove("trigger");
    }))
    .is_err());
    assert!(read_value(&opp(|v| v["reaction"]["order"] = json!(0))).is_err());

    // R3.
    let r3 = "ability reaction reach must be positive";
    for reach in [0, -65536] {
        assert_eq!(
            refused(&opp(
                |v| v["reaction"]["trigger"]["value"]["reach"] = json!(reach)
            )),
            r3,
            "{reach}"
        );
    }
    // R4.
    assert_eq!(
        refused(&opp(|v| v["range"] = json!(65536))),
        "ability reaction reach must not exceed the ability's range"
    );
    read_value(&opp(|v| v["range"] = json!(98304))).expect("reach equal to range reads");
    // R5.
    assert_eq!(
        refused(&brc(|v| v["reaction"]["unanswered"] = json!("pass"))),
        "ability reaction unanswered needs choice ask"
    );
    read_value(&brc(|v| {
        v["reaction"]["choice"] = json!("ask");
        v["reaction"]["unanswered"] = json!("use");
    }))
    .expect("ask with use reads");
    // C1: the condition's own rule, with the reaction's `what`.
    assert_eq!(
        refused(&opp(|v| {
            v["reaction"]["requires"] = json!({"type": "has_tag", "value": ""});
        })),
        "ability reaction condition tag must be nonempty"
    );
    read_value(&opp(|v| {
        v["reaction"]["requires"] =
            json!({"type": "stat", "value": {"stat": "might", "op": "at_least", "value": 1}});
    }))
    .expect("a stat leaf reads");
    // Precedence: R3 before R4.
    assert_eq!(
        refused(&opp(|v| {
            v["reaction"]["trigger"]["value"]["reach"] = json!(0);
            v["range"] = json!(1);
        })),
        r3
    );
}

fn v3(stat: &str) -> Diagnostic {
    Diagnostic {
        file: Some(path("abilities/opportunity.json")),
        pointer: "/reaction/requires".to_string(),
        severity: Severity::Error,
        code: DiagnosticCode::UnknownStat,
        message: format!(
            "unknown reaction condition stat {stat:?} for ability: not a declared int stat of ruleset {}",
            u("16")
        ),
        suggested_fix: Some("use a declared int stat of the ruleset".to_string()),
    }
}

fn stat_leaf(stat: &str) -> Value {
    json!({"type": "stat", "value": {"stat": stat, "op": "at_least", "value": 1}})
}

/// c3 (B-15).
#[test]
fn reaction_condition_stats() {
    assert_eq!(validate(&s3()), Vec::<Diagnostic>::new());
    let with_requires = |requires: Value| {
        s3_with(
            &ruleset_s3(),
            &opp(|v| v["reaction"]["requires"] = requires),
            &brace(),
        )
    };
    assert_eq!(
        validate(&with_requires(stat_leaf("nope"))),
        vec![v3("nope")]
    );
    assert_eq!(
        v3("nope").message,
        "unknown reaction condition stat \"nope\" for ability: not a declared int stat of ruleset 00000000000000000000000016"
    );
    assert_eq!(
        validate(&with_requires(stat_leaf("health"))),
        Vec::<Diagnostic>::new()
    );
    assert_eq!(
        validate(&with_requires(stat_leaf("might"))),
        Vec::<Diagnostic>::new()
    );
    // The first unknown name of the whole condition is the one named.
    assert_eq!(
        validate(&with_requires(
            json!({"type": "all", "value": [stat_leaf("nope"), stat_leaf("zip")]})
        )),
        vec![v3("nope")]
    );

    // A `fixed` stat is not a declared int stat; the creatures carry it, so
    // nothing else is reported.
    let mut ruleset = ruleset_s3();
    ruleset["stats"]
        .as_array_mut()
        .unwrap()
        .push(json!({"kind": "fixed", "name": "f"}));
    let mut campaign = s3_with(
        &ruleset,
        &opp(|v| v["reaction"]["requires"] = stat_leaf("f")),
        &brace(),
    );
    for document in campaign.documents.values_mut() {
        if let Document::Creature(creature) = document {
            if creature.slug == "hero" || creature.slug == "goblin" {
                creature.stats.insert("f".into(), Fx16_16::from_raw(0));
            }
        }
    }
    assert_eq!(validate(&campaign), vec![v3("f")]);

    // An orphaned ability is not judged.
    let mut orphan = ruleset_s3();
    orphan["abilities"] = json!([u("17"), u("18"), u("72")]);
    let campaign = s3_with(
        &orphan,
        &opp(|v| v["reaction"]["requires"] = stat_leaf("nope")),
        &brace(),
    );
    assert!(!validate(&campaign)
        .iter()
        .any(|d| d.pointer == "/reaction/requires"));
}

/// c4 (B-16).
#[test]
fn reaction_absence_row_schema() {
    // S's files re-encode unchanged and carry no `reaction` key.
    let mut checked = 0;
    for (name, bytes) in &read_tree(&srd_root()) {
        let name = name.as_str();
        if name.ends_with(".lock") || name == "areas/start/placements.json" {
            continue;
        }
        let document = read_document(bytes).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(&write_document(&document).unwrap(), bytes, "{name}");
        assert!(
            !String::from_utf8_lossy(bytes).contains("\"reaction\""),
            "{name}"
        );
        checked += 1;
    }
    assert!(checked >= 10, "{checked}");

    // `null` reads as absent and writes no key.
    let doc = read_value(&opp(|v| v["reaction"] = Value::Null)).expect("reads");
    let Document::Ability(ability) = &doc else {
        panic!("ability")
    };
    assert_eq!(ability.reaction, None);
    let written: Value = serde_json::from_slice(&write_document(&doc).unwrap()).unwrap();
    assert!(written.get("reaction").is_none());

    // Present ones re-encode as authored.
    for (authored, absent) in [(opportunity(), None), (brace(), Some("unanswered"))] {
        let doc = read_value(&authored).unwrap();
        let bytes = write_document(&doc).unwrap();
        let written: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(written["reaction"], authored["reaction"]);
        if let Some(key) = absent {
            assert!(written["reaction"].get(key).is_none());
        }
        assert_eq!(read_document(&bytes).unwrap(), doc);
    }
    let without_requires = opp(|v| {
        v["reaction"].as_object_mut().unwrap().remove("requires");
    });
    let written: Value =
        serde_json::from_slice(&write_document(&read_value(&without_requires).unwrap()).unwrap())
            .unwrap();
    assert!(written["reaction"].get("requires").is_none());
    assert_eq!(written["reaction"]["unanswered"], json!("pass"));

    // Row N17.
    let clean = load_srd();
    let before = not_executed_findings(&clean, NOT_EXECUTED);
    assert!(!before.iter().any(|d| d.pointer == "/reaction"));
    let campaign = s3();
    let after = not_executed_findings(&campaign, NOT_EXECUTED);
    let new: Vec<&Diagnostic> = after.iter().filter(|d| !before.contains(d)).collect();
    assert_eq!(new.len(), 2, "{new:?}");
    assert_eq!(after.len(), before.len() + 2, "{after:?}");
    for file in ["abilities/opportunity.json", "abilities/brace.json"] {
        let found = new
            .iter()
            .find(|d| d.file == Some(path(file)) && d.pointer == "/reaction")
            .unwrap_or_else(|| panic!("{file}: {new:?}"));
        assert_eq!(
            found.message,
            "no run time offers or takes a reaction; owner: F3"
        );
        assert_eq!(found.code, DiagnosticCode::NotExecuted);
    }
    assert_eq!(NOT_EXECUTED.len(), 50);
    let last = NOT_EXECUTED.last().unwrap();
    assert_eq!(
        (last.family, last.pattern, last.status, last.owner),
        (
            "crpg.ability",
            "/reaction",
            "no run time offers or takes a reaction",
            "F3"
        )
    );

    // Schema.
    let schemas = generated_schemas().unwrap();
    let ability: Value = serde_json::from_slice(&schemas["ability.schema.json"]).unwrap();
    assert!(ability["oneOf"][0]["properties"].get("reaction").is_some());
    assert!(!ability["oneOf"][0]["required"]
        .as_array()
        .unwrap()
        .contains(&json!("reaction")));
    assert_eq!(
        ability["$defs"]["ReactionTriggerWire"]["oneOf"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    let mut required: Vec<&str> = ability["$defs"]["ReactionWire"]["required"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    required.sort_unstable();
    assert_eq!(required, ["choice", "trigger"]);
    assert!(ability["$defs"].get("ConditionWire").is_some());
    assert!(ability["$defs"].get("CompareWire").is_some());
    assert!(ability["$defs"].get("ReactionChoiceWire").is_some());
    assert!(ability["$defs"].get("ReactionUnansweredWire").is_some());
}
