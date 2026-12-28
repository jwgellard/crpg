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

/// Example (i)'s `options` of T171a2 (the full list, `advance` grants and all).
pub fn full_options() -> Value {
    json!([
     {"id": "human", "name": "fixture.opt.human", "tags": ["ancestry"],
      "grants": [{"type": "stat", "value": {"stat": "might", "op": "add", "value": 1}}, {"type": "tag", "value": "human"}]},
     {"id": "dwarf", "name": "fixture.opt.dwarf", "tags": ["ancestry"],
      "grants": [{"type": "stat", "value": {"stat": "health", "op": "add", "value": 2}}, {"type": "tag", "value": "dwarf"}]},
     {"id": "fighter", "name": "fixture.opt.fighter", "tags": ["class"], "repeatable": true,
      "grants": [{"type": "advance", "value": "fighter"}]},
     {"id": "wizard", "name": "fixture.opt.wizard", "tags": ["class"], "repeatable": true,
      "requires": {"type": "stat", "value": {"stat": "guile", "op": "at_least", "value": 3}},
      "grants": [{"type": "advance", "value": "wizard"}]},
     {"id": "second_wind", "name": "fixture.opt.second_wind", "tags": [], "grants": [{"type": "ability", "value": u("18")}]},
     {"id": "tough", "name": "fixture.opt.tough", "tags": [], "requires": {"type": "has_tag", "value": "dwarf"},
      "grants": [{"type": "effect", "value": u("60")}]}])
}

/// Example (i)'s `choices`.
pub fn full_choices() -> Value {
    json!([
     {"id": "ancestry", "name": "fixture.choice.ancestry",
      "kind": {"type": "options", "value": {"count": 1, "from": {"type": "tagged", "value": "ancestry"}}}},
     {"id": "class", "name": "fixture.choice.class",
      "kind": {"type": "options", "value": {"count": 1, "from": {"type": "tagged", "value": "class"}}}},
     {"id": "fighter_feat", "name": "fixture.choice.fighter_feat",
      "kind": {"type": "options", "value": {"count": 1, "from": {"type": "list", "value": ["second_wind", "tough"]}}}},
     {"id": "abilities", "name": "fixture.choice.abilities",
      "kind": {"type": "points", "value": {"budget": {"type": "literal", "value": {"type": "int", "value": 27}},
       "stats": [{"stat": "might", "max": 7, "costs": [1, 1, 1, 1, 1, 2, 2]},
                 {"stat": "guile", "max": 7, "costs": [1, 1, 1, 1, 1, 2, 2]},
                 {"stat": "resolve", "max": 7, "costs": [1, 1, 1, 1, 1, 2, 2]}]}}}])
}

/// Example (i)'s `progressions`.
pub fn full_progressions() -> Value {
    json!([
     {"id": "character", "name": "fixture.prog.character", "xp_stat": "xp",
      "levels": [{"threshold": 0, "grants": [{"type": "stat", "value": {"stat": "char_level", "op": "add", "value": 1}}, {"type": "choice", "value": "class"}]},
                 {"threshold": 300, "grants": [{"type": "stat", "value": {"stat": "char_level", "op": "add", "value": 1}}, {"type": "choice", "value": "class"}]}]},
     {"id": "fighter", "name": "fixture.prog.fighter",
      "levels": [{"grants": [{"type": "stat", "value": {"stat": "health", "op": "add", "value": 10}},
                             {"type": "items", "value": {"inventory": [u("41")], "equipped": [u("41")]}}]},
                 {"grants": [{"type": "choice", "value": "fighter_feat"}]}]},
     {"id": "wizard", "name": "fixture.prog.wizard",
      "levels": [{"grants": [{"type": "stat", "value": {"stat": "health", "op": "add", "value": 6}}, {"type": "pool", "value": {"pool": u("20"), "amount": 1}}]},
                 {"grants": [{"type": "pool", "value": {"pool": u("20"), "amount": 1}}]}]}])
}

/// Example (i)'s `creation`.
pub fn full_creation() -> Value {
    json!({
     "steps": [{"type": "choose", "value": "ancestry"}, {"type": "choose", "value": "abilities"},
               {"type": "grant", "value": [{"type": "advance", "value": "character"},
                                           {"type": "items", "value": {"inventory": [u("43"), u("43")]}}]}],
     "premades": [{"creature": u("14"), "answers": {
       "abilities": {"type": "points", "value": {"guile": 2, "might": 7}},
       "ancestry": {"type": "options", "value": ["human"]},
       "class": {"type": "options", "value": ["fighter"]}}}]})
}

/// R+ with Example (i)'s two stats, `options`, `choices` and `progressions`
/// (no `creation`), then `change`.
pub fn ruleset_i(change: impl FnOnce(&mut Value)) -> Value {
    let mut value = ruleset_plus();
    let stats = value["stats"].as_array_mut().unwrap();
    stats.push(json!({"kind": "int", "name": "xp"}));
    stats.push(json!({"kind": "int", "name": "char_level"}));
    value["options"] = full_options();
    value["choices"] = full_choices();
    value["progressions"] = full_progressions();
    change(&mut value);
    value
}

/// The campaign S1 with `ruleset`, effect `U60`, the two stats on the creatures
/// and every Example (i) locale key, in memory.
pub fn campaign_i(ruleset: Value) -> LoadedCampaign {
    let mut campaign = s1_with(ruleset);
    add(
        &mut campaign,
        "effects/tough.json",
        json!({"schema": "crpg.effect/1", "id": u("60"), "slug": "tough", "name": "fixture.tough",
         "aim": {"type": "slf"}, "mod_type": "perk", "policy": {"type": "stack_all"},
         "modifiers": [{"id": u("61"), "target": {"type": "stat", "value": {"stat": "ward"}}, "op": {"type": "add"}, "value": 1, "priority": 0, "name": null}],
         "duration_rounds": 0, "lifetime": "permanent"}),
    );
    for document in campaign.documents.values_mut() {
        if let Document::Creature(creature) = document {
            for stat in ["xp", "char_level"] {
                creature
                    .stats
                    .insert(stat.into(), crpg_core::Fx16_16::from_raw(0));
            }
        }
    }
    add_keys(
        &mut campaign,
        &[
            "fixture.opt.human",
            "fixture.opt.dwarf",
            "fixture.opt.fighter",
            "fixture.opt.wizard",
            "fixture.opt.second_wind",
            "fixture.opt.tough",
            "fixture.choice.ancestry",
            "fixture.choice.class",
            "fixture.choice.fighter_feat",
            "fixture.choice.abilities",
            "fixture.prog.character",
            "fixture.prog.fighter",
            "fixture.prog.wizard",
            "fixture.tough",
        ],
    );
    campaign
}
