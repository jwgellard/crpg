#![forbid(unsafe_code)]
//! T171a1b: an item's equip block, a creature's starting equipment, their
//! references, overrides and `not_executed` rows (crpg-data only; no run time).
use crpg_core::Ulid;
use crpg_data::{
    explain_object, generated_schemas, not_executed_findings, read_document, validate,
    write_document, DataError, Diagnostic, DiagnosticCode, Document, LoadedCampaign, OverrideValue,
    Placement, Severity, SourcePath, NOT_EXECUTED,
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

fn ulid(xx: &str) -> Ulid {
    u(xx).parse().unwrap()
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

fn longsword_value() -> Value {
    json!({"schema": "crpg.item/2", "id": u("41"), "slug": "longsword", "name": "fixture.longsword",
      "stats": {"weight": 196608}, "tags": [],
      "equip": {"fits": ["main_hand"], "takes": ["off_hand"],
        "requires": {"type": "stat", "value": {"stat": "might", "op": "at_least", "value": 2}},
        "effects": [u("42")], "abilities": [u("17")]}})
}

fn ration_value() -> Value {
    json!({"schema": "crpg.item/2", "id": u("43"), "slug": "ration", "name": "fixture.ration",
      "stats": {}, "tags": ["ration"]})
}

fn sharp_value() -> Value {
    json!({"schema": "crpg.effect/1", "id": u("42"), "slug": "sharp", "name": "fixture.sharp",
      "aim": {"type": "slf"}, "mod_type": "gear", "policy": {"type": "stack_all"},
      "modifiers": [{"id": u("46"), "target": {"type": "stat", "value": {"stat": "ward"}},
        "op": {"type": "add"}, "value": 1, "priority": 0, "name": null,
        "condition": {"type": "has_tag", "value": "fixture"}}],
      "duration_rounds": 0, "lifetime": "while_equipped"})
}

fn hero_value() -> Value {
    let bytes = std::fs::read(srd_root().join("creatures/hero.json")).unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

fn with(value: &Value, key: &str, member: Value) -> Value {
    let mut copy = value.clone();
    copy[key] = member;
    copy
}

fn equip_with(key: &str, member: Value) -> Value {
    let mut value = longsword_value();
    value["equip"][key] = member;
    value
}

/// Q1 (B-7).
#[test]
fn item_equip_rules() {
    let doc = read_value(&longsword_value()).expect("U41 reads");
    let Document::Item(item) = &doc else {
        panic!("item")
    };
    let equip = item.equip.as_ref().unwrap();
    assert_eq!(equip.fits, vec!["main_hand".to_string()]);
    assert_eq!(equip.takes, Some(vec!["off_hand".to_string()]));
    assert_eq!(equip.effects, Some(vec![ulid("42")]));
    assert_eq!(equip.abilities, Some(vec![ulid("17")]));
    let bytes = write_document(&doc).unwrap();
    assert_eq!(read_document(&bytes).unwrap(), doc);

    assert_eq!(
        refused(&equip_with("fits", json!([]))),
        "item equip fits must name at least one slot"
    );
    assert_eq!(
        refused(&equip_with("takes", json!([]))),
        "item equip takes must name at least one slot"
    );
    assert_eq!(
        refused(&equip_with("fits", json!(["Main"]))),
        "item equip slot \"Main\" must be 1-32 bytes of a-z, 0-9 and _ starting with a-z"
    );
    assert_eq!(
        refused(&equip_with("fits", json!(["a", "a"]))),
        "item equip slot \"a\" appears twice"
    );
    let mut across = equip_with("fits", json!(["a"]));
    across["equip"]["takes"] = json!(["a"]);
    assert_eq!(refused(&across), "item equip slot \"a\" appears twice");
    assert_eq!(
        refused(&equip_with(
            "requires",
            json!({"type": "has_tag", "value": ""})
        )),
        "item equip condition tag must be nonempty"
    );
    read_value(&equip_with(
        "requires",
        json!({"type": "stat", "value": {"stat": "might", "op": "at_most", "value": 9}}),
    ))
    .expect("a stat leaf reads on an item");
    for list in ["effects", "abilities"] {
        let word = format!("item equip {list} must be a nonempty list of distinct ids");
        assert_eq!(refused(&equip_with(list, json!([]))), word);
        assert_eq!(refused(&equip_with(list, json!([u("42"), u("42")]))), word);
    }
    let mut either = equip_with("fits", json!(["main_hand", "off_hand"]));
    either["equip"].as_object_mut().unwrap().remove("takes");
    read_value(&either).expect("either hand");
    // Precedence: fits before takes.
    let mut both = equip_with("fits", json!([]));
    both["equip"]["takes"] = json!([]);
    assert_eq!(
        refused(&both),
        "item equip fits must name at least one slot"
    );
    // Unknown members are refused; absent equip writes no key.
    assert!(read_value(&equip_with("extra", json!(1))).is_err());
    let plain = read_value(&ration_value()).unwrap();
    assert!(!String::from_utf8(write_document(&plain).unwrap())
        .unwrap()
        .contains("equip"));
}

/// C3 at a whole-entity site: an item's equip `requires`.
#[test]
fn equip_requires_stat_nonempty() {
    let bad = json!({"type": "stat", "value": {"stat": "", "op": "at_least", "value": 1}});
    assert_eq!(
        refused(&equip_with("requires", bad)),
        "item equip condition stat must be nonempty"
    );
}

/// B-7 (3)-(7) check order and I3 on `takes`.
#[test]
fn equip_check_order() {
    let c2 = "item equip condition tag must be nonempty";
    let i5 = "item equip effects must be a nonempty list of distinct ids";
    let bad_tag = json!({"type": "has_tag", "value": ""});

    // requires before effects.
    let mut requires_effects = longsword_value();
    requires_effects["equip"]["requires"] = bad_tag.clone();
    requires_effects["equip"]["effects"] = json!([]);
    assert_eq!(refused(&requires_effects), c2);

    // requires before abilities.
    let mut requires_abilities = longsword_value();
    requires_abilities["equip"]["requires"] = bad_tag;
    requires_abilities["equip"]["abilities"] = json!([]);
    assert_eq!(refused(&requires_abilities), c2);

    // effects before abilities.
    let mut effects_abilities = longsword_value();
    effects_abilities["equip"]["effects"] = json!([]);
    effects_abilities["equip"]["abilities"] = json!([]);
    assert_eq!(refused(&effects_abilities), i5);

    // I3 applies to a takes entry too.
    let mut takes_bad = longsword_value();
    takes_bad["equip"]["takes"] = json!(["Off"]);
    assert_eq!(
        refused(&takes_bad),
        "item equip slot \"Off\" must be 1-32 bytes of a-z, 0-9 and _ starting with a-z"
    );

    // fits entries are checked before takes entries.
    let mut fits_takes = longsword_value();
    fits_takes["equip"]["fits"] = json!(["a", "a"]);
    fits_takes["equip"]["takes"] = json!(["Off"]);
    assert_eq!(refused(&fits_takes), "item equip slot \"a\" appears twice");

    // I4 across fits and takes.
    let mut across = longsword_value();
    across["equip"]["fits"] = json!(["a"]);
    across["equip"]["takes"] = json!(["a", "a"]);
    assert_eq!(refused(&across), "item equip slot \"a\" appears twice");

    // I5 before I6 when both lists are present and faulty.
    let mut both_lists = longsword_value();
    both_lists["equip"]["effects"] = json!([u("42"), u("42")]);
    both_lists["equip"]["abilities"] = json!([u("17"), u("17")]);
    assert_eq!(refused(&both_lists), i5);
}

/// Q2 (B-8).
#[test]
fn starting_equipment_rules() {
    let hero = |inventory: Value, equipped: Value| {
        let mut value = with(&hero_value(), "inventory", inventory);
        value["equipped"] = equipped;
        value
    };
    let inventory = json!([u("41"), u("41"), u("43")]);
    let doc = read_value(&hero(inventory.clone(), json!([u("41"), u("41")]))).expect("reads");
    let Document::Creature(creature) = &doc else {
        panic!("creature")
    };
    assert_eq!(creature.equipped, Some(vec![ulid("41"), ulid("41")]));
    assert_eq!(read_document(&write_document(&doc).unwrap()).unwrap(), doc);
    assert_eq!(
        refused(&hero(inventory.clone(), json!([u("41"), u("41"), u("41")]))),
        format!(
            "creature equipped item {} is not carried: inventory holds it 2 times",
            u("41")
        )
    );
    assert_eq!(
        refused(&hero(inventory.clone(), json!([u("43"), u("99")]))),
        format!(
            "creature equipped item {} is not carried: inventory holds it 0 times",
            u("99")
        )
    );
    assert_eq!(
        refused(&hero(inventory, json!([]))),
        "creature equipped must list at least one item"
    );
    // Absent writes no key.
    let plain = read_value(&hero_value()).unwrap();
    assert!(!String::from_utf8(write_document(&plain).unwrap())
        .unwrap()
        .contains("equipped"));
}

/// S plus `U41`, `U43`, `U42` and their locale keys.
fn with_items() -> LoadedCampaign {
    let mut campaign = load_srd();
    for (file, value) in [
        ("items/longsword.json", longsword_value()),
        ("items/ration.json", ration_value()),
        ("effects/sharp.json", sharp_value()),
    ] {
        campaign
            .documents
            .insert(path(file), read_value(&value).unwrap());
    }
    for document in campaign.documents.values_mut() {
        if let Document::Locale(locale) = document {
            for key in ["fixture.longsword", "fixture.ration", "fixture.sharp"] {
                locale.strings.insert(key.into(), "x".into());
            }
        }
    }
    campaign
}

fn item_mut(campaign: &mut LoadedCampaign) -> &mut crpg_data::Item {
    match campaign.documents.get_mut(&path("items/longsword.json")) {
        Some(Document::Item(item)) => item,
        _ => panic!("longsword"),
    }
}

fn hero_mut(campaign: &mut LoadedCampaign) -> &mut crpg_data::Creature {
    match campaign.documents.get_mut(&path("creatures/hero.json")) {
        Some(Document::Creature(creature)) => creature,
        _ => panic!("hero"),
    }
}

fn placements_mut(campaign: &mut LoadedCampaign) -> &mut Vec<Placement> {
    match campaign
        .documents
        .get_mut(&path("areas/start/placements.json"))
    {
        Some(Document::Placements(doc)) => &mut doc.placements,
        _ => panic!("placements"),
    }
}

/// Q3 (B-9).
#[test]
fn item_references() {
    let clean = with_items();
    assert_eq!(validate(&clean), Vec::<Diagnostic>::new());

    let mut dangling = with_items();
    item_mut(&mut dangling).equip.as_mut().unwrap().effects = Some(vec![ulid("99")]);
    let findings = validate(&dangling);
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].code, DiagnosticCode::DanglingReference);
    assert_eq!(findings[0].file, Some(path("items/longsword.json")));
    assert_eq!(findings[0].pointer, "/equip/effects/0");
    assert_eq!(
        findings[0].message,
        format!("dangling item equip effect reference to {}", u("99"))
    );

    let mut wrong = with_items();
    item_mut(&mut wrong).equip.as_mut().unwrap().abilities = Some(vec![ulid("1B")]);
    let findings = validate(&wrong);
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].code, DiagnosticCode::WrongReferenceKind);
    assert_eq!(findings[0].file, Some(path("items/longsword.json")));
    assert_eq!(findings[0].pointer, "/equip/abilities/0");

    let mut hero = with_items();
    hero_mut(&mut hero).inventory = vec![ulid("99")];
    hero_mut(&mut hero).equipped = Some(vec![ulid("99")]);
    let findings = validate(&hero);
    assert_eq!(findings.len(), 2, "{findings:?}");
    assert!(findings
        .iter()
        .all(|f| f.code == DiagnosticCode::DanglingReference
            && f.file == Some(path("creatures/hero.json"))));
    assert_eq!(findings[0].pointer, "/equipped/0");
    assert_eq!(findings[1].pointer, "/inventory/0");
    assert_eq!(
        findings[0].message,
        format!("dangling creature equipped item reference to {}", u("99"))
    );

    let report = explain_object(&clean, ulid("41")).unwrap().expect("U41");
    let report: Value = serde_json::from_slice(&report).unwrap();
    let outbound: Vec<(&str, &str)> = report["outbound"]
        .as_array()
        .unwrap()
        .iter()
        .map(|edge| {
            (
                edge["pointer"].as_str().unwrap(),
                edge["target"].as_str().unwrap(),
            )
        })
        .collect();
    let (effect, ability) = (u("42"), u("17"));
    assert_eq!(
        outbound,
        vec![
            ("/equip/abilities/0", ability.as_str()),
            ("/equip/effects/0", effect.as_str())
        ]
    );
}

fn override_equipped(value: OverrideValue) -> Vec<Diagnostic> {
    let mut campaign = with_items();
    placements_mut(&mut campaign)[0]
        .overrides
        .insert("/equipped".into(), value);
    validate(&campaign)
}

/// Q4 (B-10).
#[test]
fn equipped_override() {
    let list = |xx: &str| OverrideValue::List(vec![OverrideValue::Text(u(xx))]);
    assert_eq!(override_equipped(list("41")), Vec::<Diagnostic>::new());
    let findings = override_equipped(OverrideValue::Text(u("41")));
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].code, DiagnosticCode::OverrideTypeMismatch);
    assert!(
        findings[0].message.contains("list of object ids"),
        "{}",
        findings[0].message
    );
    let findings = override_equipped(list("99"));
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].code, DiagnosticCode::DanglingReference);
    assert_eq!(findings[0].pointer, "/placements/0/overrides/~1equipped/0");

    // An item's /equip is not overridable.
    let mut campaign = with_items();
    let mut spawn = placements_mut(&mut campaign)[0].clone();
    spawn.id = ulid("90");
    spawn.slug = "sword-spawn".into();
    spawn.prefab = ulid("41");
    spawn.overrides = BTreeMap::from([("/equip".to_string(), OverrideValue::Null)]);
    placements_mut(&mut campaign).push(spawn);
    let findings = validate(&campaign);
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].code, DiagnosticCode::UnknownOverrideField);
    assert_eq!(findings[0].pointer, "/placements/2/overrides/~1equip");
}

/// Q5 (B-10): the three new rows fire once each, and only on their field.
#[test]
fn rows_n3_to_n5() {
    // Later parts append rows; N3 to N5 stay at 35..38.
    assert!(NOT_EXECUTED.len() >= 38);
    let new_rows = &NOT_EXECUTED[35..38];
    let rows: Vec<(&str, &str, &str, &str)> = new_rows
        .iter()
        .map(|r| (r.family, r.pattern, r.status, r.owner))
        .collect();
    assert_eq!(
        rows,
        vec![
            ("crpg.item", "/equip", "no run time equips an item", "F3"),
            (
                "crpg.creature",
                "/equipped",
                "no run time equips a creature's starting items",
                "F3"
            ),
            (
                "crpg.placements",
                "/placements/*/overrides/~1equipped",
                "no run time reads a placement's equipped override",
                "F3"
            ),
        ]
    );
    assert_eq!(not_executed_findings(&load_srd(), new_rows), Vec::new());

    let mut campaign = with_items();
    hero_mut(&mut campaign).inventory = vec![ulid("41")];
    hero_mut(&mut campaign).equipped = Some(vec![ulid("41")]);
    placements_mut(&mut campaign)[0].overrides.insert(
        "/equipped".into(),
        OverrideValue::List(vec![OverrideValue::Text(u("41"))]),
    );
    let findings = not_executed_findings(&campaign, new_rows);
    let got: Vec<(String, &str)> = findings
        .iter()
        .map(|d| (d.file.as_ref().unwrap().to_string(), d.pointer.as_str()))
        .collect();
    assert_eq!(
        got,
        vec![
            (
                "areas/start/placements.json".to_string(),
                "/placements/0/overrides/~1equipped"
            ),
            ("creatures/hero.json".to_string(), "/equipped"),
            ("items/longsword.json".to_string(), "/equip"),
        ]
    );
    for (finding, (_, _, status, _)) in [&findings[2], &findings[1], &findings[0]]
        .into_iter()
        .zip(rows.iter())
    {
        assert_eq!(finding.code, DiagnosticCode::NotExecuted);
        assert_eq!(finding.severity, Severity::Warning);
        assert_eq!(finding.message, format!("{status}; owner: F3"));
    }
}

fn property<'a>(schemas: &'a BTreeMap<String, Value>, file: &str, name: &str) -> &'a Value {
    schemas[file]["oneOf"][0]["properties"]
        .get(name)
        .unwrap_or_else(|| panic!("{file} has no {name}"))
}

/// Q6.
#[test]
fn item_schema_fields() {
    let schemas: BTreeMap<String, Value> = generated_schemas()
        .unwrap()
        .into_iter()
        .map(|(name, bytes)| (name, serde_json::from_slice(&bytes).unwrap()))
        .collect();
    property(&schemas, "item.schema.json", "equip");
    let equipped = property(&schemas, "creature.schema.json", "equipped");
    let kinds = |node: &Value| node.get("x-ref-kinds").cloned();
    let on_node = kinds(equipped);
    let on_items = equipped.get("items").and_then(kinds);
    assert!(
        on_node == Some(json!(["item"])) || on_items == Some(json!(["item"])),
        "{equipped}"
    );
    for (file, name) in [
        ("item.schema.json", "equip"),
        ("creature.schema.json", "equipped"),
    ] {
        let required = schemas[file]["oneOf"][0]["required"].as_array().unwrap();
        assert!(!required.contains(&json!(name)), "{file} {name}");
    }
}
