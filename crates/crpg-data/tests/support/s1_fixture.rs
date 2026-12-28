//! Fixture S1 and R+ of T171a1 and T171a2, shared by the grant and choice
//! tests (crpg-data only). S is `campaigns/fixtures/combat_srd`; S1 adds
//! T171a1's Examples (i): pools `U20`, `U21`, rests `U30`, `U31`, effects `U40`
//! (until_rest) and `U42` (while_equipped), items `U41`, `U43` and their locale
//! keys, in memory. R+ is S1's ruleset `U16`.
#![allow(dead_code)]

use crpg_data::{read_document, DataError, Document, LoadedCampaign, SourcePath};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub fn srd_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/fixtures/combat_srd")
}

pub fn read_tree(root: &Path) -> BTreeMap<SourcePath, Vec<u8>> {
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

/// S, as loaded.
pub fn load_srd() -> LoadedCampaign {
    let files = read_tree(&srd_root());
    let engine: semver::Version = "0.1.0".parse().unwrap();
    crpg_data::load_campaign(&files, &engine).expect("combat_srd loads")
}

pub fn path(text: &str) -> SourcePath {
    text.parse().unwrap()
}

/// `Uxx`: 24 zeros then two characters.
pub fn u(xx: &str) -> String {
    assert_eq!(xx.len(), 2);
    format!("{}{xx}", "0".repeat(24))
}

pub fn file_value(file: &str) -> Value {
    serde_json::from_slice(&std::fs::read(srd_root().join(file)).unwrap()).unwrap()
}

pub fn read_value(value: &Value) -> Result<Document, DataError> {
    read_document(&serde_json::to_vec(value).unwrap())
}

/// The `Malformed` message of a document that must be refused.
pub fn refused(value: &Value) -> String {
    match read_value(value).expect_err("must be refused") {
        DataError::Malformed { message, .. } => message,
        other => panic!("not Malformed: {other}"),
    }
}

/// R+: S's ruleset `U16` with T171a1's Examples (i) `pools`, `slots` and `rests`.
pub fn ruleset_plus() -> Value {
    let mut value = file_value("rulesets/srd-lite.json");
    value["pools"] = json!([
        {"id": u("1E"), "max": 1, "refresh": {"type": "on_turn_start"}},
        {"id": u("1F"), "max": 2, "refresh": {"type": "on_round_start"}},
        {"id": u("20"), "max": 3, "refresh": {"type": "on_rest", "value": u("31")}},
        {"id": u("21"), "max": 2, "refresh": {"type": "on_rest", "value": u("31")}}]);
    value["slots"] =
        json!([{"slot": "main_hand"}, {"slot": "off_hand"}, {"slot": "body", "capacity": 2}]);
    value["rests"] = json!([
     {"id": u("30"), "name": "fixture.rest.short", "seconds": 3600,
      "costs": [{"pool": u("21"), "amount": 1}],
      "recovers": [{"target": {"type": "stat", "value": "health"},
                    "amount": {"type": "fixed", "value": 5}}]},
     {"id": u("31"), "name": "fixture.rest.long", "seconds": 28800, "includes": [u("30")],
      "requires": {"type": "not", "value": {"type": "has_tag", "value": "enemies_near"}},
      "item_costs": [{"item": {"type": "tag", "value": "ration"}, "amount": 1}],
      "recovers": [{"target": {"type": "stat", "value": "health"}}], "grants": [u("40")]}]);
    value
}

/// R+ with `change` applied.
pub fn changed(change: impl FnOnce(&mut Value)) -> Value {
    let mut value = ruleset_plus();
    change(&mut value);
    value
}

/// The option `Opt` of T171a2's Tests.
pub fn opt() -> Value {
    json!({"id": "human", "name": "fixture.opt.human", "tags": [], "grants": []})
}

pub fn add(campaign: &mut LoadedCampaign, file: &str, value: Value) {
    campaign
        .documents
        .insert(path(file), read_value(&value).unwrap());
}

/// Adds locale keys to the campaign's locale, in memory.
pub fn add_keys(campaign: &mut LoadedCampaign, keys: &[&str]) {
    for document in campaign.documents.values_mut() {
        if let Document::Locale(locale) = document {
            for key in keys {
                locale.strings.insert((*key).into(), "x".into());
            }
        }
    }
}

/// Removes locale keys from the campaign's locale, in memory.
pub fn remove_keys(campaign: &mut LoadedCampaign, keys: &[&str]) {
    for document in campaign.documents.values_mut() {
        if let Document::Locale(locale) = document {
            for key in keys {
                locale.strings.remove(*key);
            }
        }
    }
}

/// S1 with the ruleset `ruleset` in place of S's.
pub fn s1_with(ruleset: Value) -> LoadedCampaign {
    let mut campaign = load_srd();
    add(&mut campaign, "rulesets/srd-lite.json", ruleset);
    add(
        &mut campaign,
        "effects/rested.json",
        json!({"schema": "crpg.effect/1", "id": u("40"), "slug": "rested", "name": "fixture.rested",
         "aim": {"type": "slf"}, "mod_type": "rested", "policy": {"type": "stack_all"},
         "modifiers": [{"id": u("44"), "target": {"type": "roll"}, "op": {"type": "add"},
                        "value": 1, "priority": 0, "name": null}],
         "duration_rounds": 0, "lifetime": "until_rest"}),
    );
    add(
        &mut campaign,
        "effects/sharp.json",
        json!({"schema": "crpg.effect/1", "id": u("42"), "slug": "sharp", "name": "fixture.sharp",
         "aim": {"type": "slf"}, "mod_type": "gear", "policy": {"type": "stack_all"},
         "modifiers": [{"id": u("46"), "target": {"type": "stat", "value": {"stat": "ward"}},
                        "op": {"type": "add"}, "value": 1, "priority": 0, "name": null,
                        "condition": {"type": "has_tag", "value": "fixture"}}],
         "duration_rounds": 0, "lifetime": "while_equipped"}),
    );
    add(
        &mut campaign,
        "items/longsword.json",
        json!({"schema": "crpg.item/2", "id": u("41"), "slug": "longsword", "name": "fixture.longsword",
         "stats": {"weight": 196608}, "tags": [],
         "equip": {"fits": ["main_hand"], "takes": ["off_hand"],
           "requires": {"type": "stat", "value": {"stat": "might", "op": "at_least", "value": 2}},
           "effects": [u("42")], "abilities": [u("17")]}}),
    );
    add(
        &mut campaign,
        "items/ration.json",
        json!({"schema": "crpg.item/2", "id": u("43"), "slug": "ration", "name": "fixture.ration",
         "stats": {}, "tags": ["ration"]}),
    );
    for document in campaign.documents.values_mut() {
        match document {
            Document::Creature(hero) if hero.slug == "hero" => {
                hero.inventory = vec![u("41").parse().unwrap(), u("43").parse().unwrap()];
                hero.equipped = Some(vec![u("41").parse().unwrap()]);
            }
            Document::Locale(locale) => {
                for key in [
                    "fixture.rested",
                    "fixture.sharp",
                    "fixture.longsword",
                    "fixture.ration",
                    "fixture.rest.short",
                    "fixture.rest.long",
                ] {
                    locale.strings.insert(key.into(), "x".into());
                }
            }
            _ => {}
        }
    }
    campaign
}

/// S1 with R+ changed by `change`.
pub fn s1(change: impl FnOnce(&mut Value)) -> LoadedCampaign {
    s1_with(changed(change))
}
