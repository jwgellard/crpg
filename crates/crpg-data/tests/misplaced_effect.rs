#![forbid(unsafe_code)]
//! T171a1e: `misplaced_effect`, the two example rulesets and unchanged
//! existing findings (crpg-data only; no run time).
use crpg_data::{
    campaign_document_path, load_campaign, read_document, validate, validate_runnable,
    write_document, Diagnostic, DiagnosticCode, Document, LoadedCampaign, Severity, SourcePath,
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

fn read_value(value: &Value) -> Document {
    read_document(&serde_json::to_vec(value).unwrap()).unwrap()
}

fn add(campaign: &mut LoadedCampaign, file: &str, value: Value) {
    campaign.documents.insert(path(file), read_value(&value));
}

/// The Examples' (i) `pools`, `slots` and `rests` members.
fn example_members() -> (Value, Value, Value) {
    let pools = json!([
        {"id": u("1E"), "max": 1, "refresh": {"type": "on_turn_start"}},
        {"id": u("1F"), "max": 2, "refresh": {"type": "on_round_start"}},
        {"id": u("20"), "max": 3, "refresh": {"type": "on_rest", "value": u("31")}},
        {"id": u("21"), "max": 2, "refresh": {"type": "on_rest", "value": u("31")}}]);
    let slots =
        json!([{"slot": "main_hand"}, {"slot": "off_hand"}, {"slot": "body", "capacity": 2}]);
    let rests = json!([
     {"id": u("30"), "name": "fixture.rest.short", "seconds": 3600,
      "costs": [{"pool": u("21"), "amount": 1}],
      "recovers": [{"target": {"type": "stat", "value": "health"},
                    "amount": {"type": "fixed", "value": 5}}]},
     {"id": u("31"), "name": "fixture.rest.long", "seconds": 28800, "includes": [u("30")],
      "requires": {"type": "not", "value": {"type": "has_tag", "value": "enemies_near"}},
      "item_costs": [{"item": {"type": "tag", "value": "ration"}, "amount": 1}],
      "recovers": [{"target": {"type": "stat", "value": "health"}}], "grants": [u("40")]}]);
    (pools, slots, rests)
}

/// S's ruleset `U16` with Examples (i)'s members.
fn ruleset_i() -> Value {
    let (pools, slots, rests) = example_members();
    let mut value: Value =
        serde_json::from_slice(&std::fs::read(srd_root().join("rulesets/srd-lite.json")).unwrap())
            .unwrap();
    value["pools"] = pools;
    value["slots"] = slots;
    value["rests"] = rests;
    value
}

/// S with the Examples' (i) documents added, the six locale keys in memory.
fn example_campaign(change: impl FnOnce(&mut LoadedCampaign)) -> LoadedCampaign {
    let mut campaign = load_srd();
    add(&mut campaign, "rulesets/srd-lite.json", ruleset_i());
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
    change(&mut campaign);
    campaign
}

/// Leave only findings of `code` and assert the campaign produced exactly
/// `count` of them.
fn misplaced(campaign: &LoadedCampaign) -> Vec<Diagnostic> {
    validate(campaign)
        .into_iter()
        .filter(|finding| finding.code == DiagnosticCode::MisplacedEffect)
        .collect()
}

fn assert_one(campaign: &LoadedCampaign, file: &str, pointer: &str, message: String, fix: &str) {
    let findings = validate(campaign);
    assert_eq!(findings.len(), 1, "{findings:?}");
    let finding = &findings[0];
    assert_eq!(finding.code, DiagnosticCode::MisplacedEffect);
    assert_eq!(finding.severity, Severity::Error);
    assert_eq!(finding.file, Some(path(file)));
    assert_eq!(finding.pointer, pointer);
    assert_eq!(finding.message, message);
    assert_eq!(finding.suggested_fix.as_deref(), Some(fix));
}

/// D1 (B-20).
#[test]
fn misplaced_effect() {
    let clean = example_campaign(|_| {});
    assert_eq!(misplaced(&clean), Vec::<Diagnostic>::new());

    let item_fix = "set the effect's lifetime to while_equipped, or name another effect";
    let ability_fix = "name an effect with another lifetime";

    // U41 equips U40 (until_rest): M1.
    let campaign = example_campaign(|c| {
        let Document::Item(item) = c.documents.get_mut(&path("items/longsword.json")).unwrap()
        else {
            panic!("item")
        };
        item.equip.as_mut().unwrap().effects = Some(vec![u("40").parse().unwrap()]);
    });
    assert_one(
        &campaign,
        "items/longsword.json",
        "/equip/effects/0",
        format!(
            "item {} equips effect {}, whose lifetime is until_rest, not while_equipped",
            u("41"),
            u("40")
        ),
        item_fix,
    );

    // U41 equips U1B (rounds, no lifetime): M1.
    let campaign = example_campaign(|c| {
        let Document::Item(item) = c.documents.get_mut(&path("items/longsword.json")).unwrap()
        else {
            panic!("item")
        };
        item.equip.as_mut().unwrap().effects = Some(vec![u("1B").parse().unwrap()]);
    });
    assert_one(
        &campaign,
        "items/longsword.json",
        "/equip/effects/0",
        format!(
            "item {} equips effect {}, whose lifetime is rounds, not while_equipped",
            u("41"),
            u("1B")
        ),
        item_fix,
    );

    // U17's effect is U42 (while_equipped): M2.
    let campaign = example_campaign(|c| {
        let Document::Ability(ability) =
            c.documents.get_mut(&path("abilities/heavy.json")).unwrap()
        else {
            panic!("ability")
        };
        ability.effect = Some(u("42").parse().unwrap());
    });
    assert_one(
        &campaign,
        "abilities/heavy.json",
        "/effect",
        format!(
            "ability {} names effect {}, whose lifetime while_equipped only an item's equip effects may use",
            u("17"),
            u("42")
        ),
        ability_fix,
    );

    // U31 grants U42 (while_equipped): M2, at the second rest's first grant.
    let campaign = example_campaign(|c| {
        let Document::Ruleset(ruleset) = c
            .documents
            .get_mut(&path("rulesets/srd-lite.json"))
            .unwrap()
        else {
            panic!("ruleset")
        };
        ruleset.rests.as_mut().unwrap()[1].grants = Some(vec![u("42").parse().unwrap()]);
    });
    assert_one(
        &campaign,
        "rulesets/srd-lite.json",
        "/rests/1/grants/0",
        format!(
            "rest {} of ruleset {} names effect {}, whose lifetime while_equipped only an item's equip effects may use",
            u("31"),
            u("16"),
            u("42")
        ),
        ability_fix,
    );

    // `removes` is never judged.
    let campaign = example_campaign(|c| {
        let Document::Ruleset(ruleset) = c
            .documents
            .get_mut(&path("rulesets/srd-lite.json"))
            .unwrap()
        else {
            panic!("ruleset")
        };
        ruleset.rests.as_mut().unwrap()[1].removes = Some(vec![u("42").parse().unwrap()]);
    });
    assert!(validate(&campaign).is_empty(), "{:?}", validate(&campaign));

    // An unresolved id gets only the dangling finding.
    let campaign = example_campaign(|c| {
        let Document::Item(item) = c.documents.get_mut(&path("items/longsword.json")).unwrap()
        else {
            panic!("item")
        };
        item.equip.as_mut().unwrap().effects = Some(vec![u("99").parse().unwrap()]);
    });
    let findings = validate(&campaign);
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].code, DiagnosticCode::DanglingReference);
    assert_eq!(findings[0].pointer, "/equip/effects/0");
    assert!(misplaced(&campaign).is_empty());

    // A wrong-kind id gives neither: U43 is an item, not an effect.
    let campaign = example_campaign(|c| {
        let Document::Item(item) = c.documents.get_mut(&path("items/longsword.json")).unwrap()
        else {
            panic!("item")
        };
        item.equip.as_mut().unwrap().effects = Some(vec![u("43").parse().unwrap()]);
    });
    let findings = validate(&campaign);
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].code, DiagnosticCode::WrongReferenceKind);
    assert!(misplaced(&campaign).is_empty());
}

/// M2 is only about `while_equipped` (B-20).
#[test]
fn m2_only_while_equipped() {
    // An ability naming an until_rest effect gives no misplaced_effect.
    let until_rest = example_campaign(|c| {
        let Document::Ability(ability) =
            c.documents.get_mut(&path("abilities/heavy.json")).unwrap()
        else {
            panic!("ability")
        };
        ability.effect = Some(u("40").parse().unwrap());
    });
    assert_eq!(validate(&until_rest), Vec::<Diagnostic>::new());

    // An ability naming a permanent effect gives no misplaced_effect.
    let permanent = example_campaign(|c| {
        add(
            c,
            "effects/permanent.json",
            json!({"schema": "crpg.effect/1", "id": u("45"), "slug": "permanent",
              "name": "fixture.permanent", "aim": {"type": "slf"}, "mod_type": "steady",
              "policy": {"type": "stack_all"},
              "modifiers": [{"id": u("47"), "target": {"type": "roll"},
                             "op": {"type": "add"}, "value": 1, "priority": 0, "name": null}],
              "duration_rounds": 0, "lifetime": "permanent"}),
        );
        for document in c.documents.values_mut() {
            if let Document::Locale(locale) = document {
                locale
                    .strings
                    .insert("fixture.permanent".into(), "x".into());
            }
        }
        let Document::Ability(ability) =
            c.documents.get_mut(&path("abilities/heavy.json")).unwrap()
        else {
            panic!("ability")
        };
        ability.effect = Some(u("45").parse().unwrap());
    });
    let findings = validate(&permanent);
    assert_eq!(findings, Vec::<Diagnostic>::new(), "{findings:?}");
}

fn stable_read(value: &Value) -> Vec<u8> {
    let doc = read_value(value);
    let first = write_document(&doc).unwrap();
    let reread = read_document(&first).unwrap();
    let second = write_document(&reread).unwrap();
    assert_eq!(
        first, second,
        "write(read(write(read(x)))) == write(read(x))"
    );
    first
}

/// D2 (B-21).
#[test]
fn two_rulesets_read() {
    let _ = stable_read(&ruleset_i());
    let percentile = json!({
        "schema": "crpg.ruleset/2", "id": u("50"), "slug": "percentile",
        "name": "fixture.percentile", "package": "percentile", "version": "0.1.0",
        "health_stat": "health", "attributes": ["stealth"],
        "stats": [{"kind": "int", "name": "stealth"}, {"kind": "int", "name": "healing_rate"},
                  {"kind": "int", "name": "fatigue"}, {"kind": "int", "name": "load"},
                  {"kind": "int", "name": "health"}],
        "pools": [{"id": u("51"), "max": 6, "refresh": {"type": "on_turn_start"}}],
        "abilities": [u("17")],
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
          "removes": [u("1B")]}]
    });
    let _ = stable_read(&percentile);

    // S with (i) added validates to [].
    let campaign = example_campaign(|_| {});
    assert_eq!(validate(&campaign), Vec::<Diagnostic>::new());
}

/// D3: `validate` and `validate_runnable` of the two campaigns equal their
/// values before T171a1e (recorded by running the base).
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
    assert_eq!(validate_runnable(&srd), vec![implicit(&u("1C"))],);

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
