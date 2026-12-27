#![forbid(unsafe_code)]
//! T171a1d: declared rest kinds on a ruleset (crpg-data only; no run time).
use crpg_data::{
    explain_object, generated_schemas, not_executed_findings, read_document, validate,
    write_document, DataError, Diagnostic, DiagnosticCode, Document, LoadedCampaign, SourcePath,
    NOT_EXECUTED,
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

/// R+ with the Examples' (i) members.
fn ruleset_i() -> Value {
    let (pools, slots, rests) = example_members();
    let mut value = file_value("rulesets/srd-lite.json");
    value["pools"] = pools;
    value["slots"] = slots;
    value["rests"] = rests;
    value
}

/// `ruleset_i` with `change` applied.
fn changed(change: impl FnOnce(&mut Value)) -> Value {
    let mut value = ruleset_i();
    change(&mut value);
    value
}

fn rest_message(rest: &str, tail: &str) -> String {
    format!("rest {} {tail}", u(rest))
}

/// H1 (B-14, B-15 (1), (4)-(5)).
#[test]
fn rest_list_and_shape() {
    let doc = read_value(&ruleset_i()).expect("Examples (i) read");
    let Document::Ruleset(ruleset) = &doc else {
        panic!("ruleset")
    };
    assert_eq!(ruleset.rests.as_ref().unwrap().len(), 2);
    let bytes = write_document(&doc).unwrap();
    assert_eq!(read_document(&bytes).unwrap(), doc);

    assert_eq!(
        refused(&changed(|v| v["rests"] = json!([]))),
        "ruleset rests must list at least one rest kind"
    );
    assert_eq!(
        refused(&changed(|v| {
            let first = v["rests"][0].clone();
            v["rests"].as_array_mut().unwrap().push(first);
        })),
        format!("duplicate ruleset rest id {}", u("30"))
    );
    assert_eq!(
        refused(&changed(|v| v["rests"][0]["name"] = json!(""))),
        rest_message("30", "name must be nonempty")
    );
    assert_eq!(
        refused(&changed(|v| v["rests"][0]["costs"] = json!([]))),
        rest_message("30", "costs must list at least one cost")
    );
    assert_eq!(
        refused(&changed(
            |v| v["rests"][0]["costs"] = json!([{"pool": u("99"), "amount": 1}])
        )),
        rest_message(
            "30",
            &format!(
                "costs pool {}, which this ruleset does not declare",
                u("99")
            )
        )
    );
    for amount in [0, 3] {
        assert_eq!(
            refused(&changed(
                |v| v["rests"][0]["costs"] = json!([{"pool": u("21"), "amount": amount}])
            )),
            rest_message("30", &format!("cost for pool {} must be 1..=2", u("21")))
        );
    }
    assert_eq!(
        refused(&changed(|v| v["rests"][1]["item_costs"] = json!([]))),
        rest_message("31", "item_costs must list at least one cost")
    );
    assert_eq!(
        refused(&changed(
            |v| v["rests"][1]["item_costs"][0]["amount"] = json!(0)
        )),
        format!("rest {} item cost amount must be at least one", u("31"))
    );
}

/// H2 (B-15 (2), B-16).
#[test]
fn rest_includes() {
    assert_eq!(
        refused(&changed(|v| v["rests"][0]["includes"] = json!([]))),
        rest_message("30", "includes must list at least one rest")
    );
    assert_eq!(
        refused(&changed(|v| v["rests"][0]["includes"] = json!([u("30")]))),
        rest_message("30", "includes itself")
    );
    assert_eq!(
        refused(&changed(|v| v["rests"][0]["includes"] = json!([u("99")]))),
        rest_message(
            "30",
            &format!("includes {}, which this ruleset does not declare", u("99"))
        )
    );
    assert_eq!(
        refused(&changed(
            |v| v["rests"][1]["includes"] = json!([u("30"), u("30")])
        )),
        rest_message("31", &format!("includes {} twice", u("30")))
    );
    assert_eq!(
        refused(&changed(|v| v["rests"][0]["includes"] = json!([u("31")]))),
        format!(
            "ruleset rests include each other in a cycle through {}",
            u("30")
        )
    );
    let third = |v: &mut Value| {
        v["rests"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id": u("32"), "name": "fixture.rest.third", "seconds": 0}));
    };
    read_value(&changed(|v| {
        third(v);
        v["rests"][0]["includes"] = json!([u("32")]);
    }))
    .expect("a chain reads");
    // Precedence: per-rest checks before the cycle check.
    assert_eq!(
        refused(&changed(|v| {
            v["rests"][0]["includes"] = json!([u("99")]);
            third(v);
            v["rests"]
                .as_array_mut()
                .unwrap()
                .push(json!({"id": u("33"), "name": "fixture.rest.fourth", "seconds": 0}));
            v["rests"][2]["includes"] = json!([u("33")]);
            v["rests"][3]["includes"] = json!([u("32")]);
        })),
        rest_message(
            "30",
            &format!("includes {}, which this ruleset does not declare", u("99"))
        )
    );
}

/// H3 (B-15 (3)).
#[test]
fn rest_requires() {
    assert_eq!(
        refused(&changed(
            |v| v["rests"][1]["requires"] = json!({"type": "has_tag", "value": ""})
        )),
        format!("rest {} condition tag must be nonempty", u("31"))
    );
    let stat =
        |name: &str| json!({"type": "stat", "value": {"stat": name, "op": "at_least", "value": 1}});
    assert_eq!(
        refused(&changed(|v| v["rests"][1]["requires"] = stat("luck"))),
        rest_message(
            "31",
            "condition reads \"luck\", which is not a declared int stat"
        )
    );
    read_value(&changed(|v| v["rests"][1]["requires"] = stat("might"))).expect("might reads");
    assert_eq!(
        refused(&changed(|v| {
            v["stats"]
                .as_array_mut()
                .unwrap()
                .push(json!({"kind": "fixed", "name": "f"}));
            v["rests"][1]["requires"] = stat("f");
        })),
        rest_message(
            "31",
            "condition reads \"f\", which is not a declared int stat"
        )
    );
}

/// H4 (B-15 (6)).
#[test]
fn rest_recovers() {
    let recovers = |member: Value| changed(|v| v["rests"][0]["recovers"] = member);
    assert_eq!(
        refused(&recovers(json!([]))),
        rest_message("30", "recovers must list at least one recovery")
    );
    assert_eq!(
        refused(&recovers(
            json!([{"target": {"type": "pool", "value": u("99")}}])
        )),
        rest_message(
            "30",
            &format!(
                "recovers pool {}, which this ruleset does not declare",
                u("99")
            )
        )
    );
    assert_eq!(
        refused(&recovers(
            json!([{"target": {"type": "stat", "value": "luck"},
            "amount": {"type": "fixed", "value": 1}}])
        )),
        rest_message(
            "30",
            "recovers stat \"luck\", which is not a declared int stat"
        )
    );
    assert_eq!(
        refused(&recovers(
            json!([{"target": {"type": "stat", "value": "ward"}}])
        )),
        rest_message(
            "30",
            "recovers stat \"ward\" with no amount; only a pool or the health stat fills in full"
        )
    );
    read_value(&recovers(json!([
        {"target": {"type": "stat", "value": "health"}},
        {"target": {"type": "pool", "value": u("1F")}}
    ])))
    .expect("full recoveries read");
    assert_eq!(
        refused(&recovers(
            json!([{"target": {"type": "stat", "value": "health"},
            "amount": {"type": "fixed", "value": 0}}])
        )),
        rest_message("30", "recovery amount must be nonzero")
    );
    assert_eq!(
        refused(&recovers(
            json!([{"target": {"type": "stat", "value": "health"},
            "amount": {"type": "stat", "value": "luck"}}])
        )),
        rest_message(
            "30",
            "recovery amount reads \"luck\", which is not a declared int stat"
        )
    );
    read_value(&recovers(
        json!([{"target": {"type": "stat", "value": "ward"},
        "amount": {"type": "fixed", "value": -2}}]),
    ))
    .expect("a negative recovery reads");
}

/// H5 (B-15 (7)-(8)).
#[test]
fn rest_effect_lists() {
    let grants = |member: Value| changed(|v| v["rests"][0]["grants"] = member);
    let word = rest_message("30", "grants must be a nonempty list of distinct ids");
    assert_eq!(refused(&grants(json!([]))), word);
    assert_eq!(refused(&grants(json!([u("40"), u("40")]))), word);
    assert_eq!(
        refused(&changed(|v| v["rests"][0]["removes"] = json!([]))),
        rest_message("30", "removes must be a nonempty list of distinct ids")
    );
    assert_eq!(
        refused(&changed(
            |v| v["rests"][0]["removes"] = json!([u("40"), u("40")])
        )),
        rest_message("30", "removes must be a nonempty list of distinct ids")
    );
}

/// H6 (B-17).
#[test]
fn rest_ids_resolve() {
    assert_eq!(
        refused(&changed(|v| {
            v["pools"][2]["refresh"]["value"] = json!(u("99"));
        })),
        format!(
            "ruleset pool {} refreshes on rest {}, which this ruleset does not declare",
            u("20"),
            u("99")
        )
    );
    // With `rests` absent nothing resolves, as today.
    let mut value = file_value("rulesets/srd-lite.json");
    value["pools"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id": u("20"), "max": 3, "refresh": {"type": "on_rest", "value": u("99")}}));
    let doc = read_value(&value).expect("reads");
    let mut campaign = load_srd();
    campaign
        .documents
        .insert(path("rulesets/srd-lite.json"), doc);
    assert_eq!(validate(&campaign), Vec::<Diagnostic>::new());
}

/// C3 at a whole-entity site: a rest's `requires`.
#[test]
fn rest_requires_stat_nonempty() {
    let bad = json!({"type": "stat", "value": {"stat": "", "op": "at_least", "value": 1}});
    assert_eq!(
        refused(&changed(|v| v["rests"][1]["requires"] = bad)),
        format!("rest {} condition stat must be nonempty", u("31"))
    );
}

/// B-15, B-16, B-17: neighbouring categories with both faults present report
/// the earlier one; S21 before S22, S15 before S16, S17 before S18.
#[test]
fn rest_check_order() {
    let bad_tag = json!({"type": "has_tag", "value": ""});
    let cases: Vec<(Value, String)> = vec![
        // name before includes
        (
            changed(|v| {
                v["rests"][0]["name"] = json!("");
                v["rests"][0]["includes"] = json!([]);
            }),
            rest_message("30", "name must be nonempty"),
        ),
        // includes before requires
        (
            changed(|v| {
                v["rests"][0]["includes"] = json!([]);
                v["rests"][0]["requires"] = bad_tag.clone();
            }),
            rest_message("30", "includes must list at least one rest"),
        ),
        // requires before costs
        (
            changed(|v| {
                v["rests"][0]["requires"] = bad_tag.clone();
                v["rests"][0]["costs"] = json!([]);
            }),
            rest_message("30", "condition tag must be nonempty"),
        ),
        // costs before item_costs
        (
            changed(|v| {
                v["rests"][0]["costs"] = json!([]);
                v["rests"][0]["item_costs"] = json!([]);
            }),
            rest_message("30", "costs must list at least one cost"),
        ),
        // item_costs before recovers
        (
            changed(|v| {
                v["rests"][0]["item_costs"] = json!([]);
                v["rests"][0]["recovers"] = json!([]);
            }),
            rest_message("30", "item_costs must list at least one cost"),
        ),
        // recovers before grants
        (
            changed(|v| {
                v["rests"][0]["recovers"] = json!([]);
                v["rests"][0]["grants"] = json!([]);
            }),
            rest_message("30", "recovers must list at least one recovery"),
        ),
        // grants before removes
        (
            changed(|v| {
                v["rests"][0]["grants"] = json!([]);
                v["rests"][0]["removes"] = json!([]);
            }),
            rest_message("30", "grants must be a nonempty list of distinct ids"),
        ),
    ];
    for (document, expected) in cases {
        assert_eq!(refused(&document), expected);
    }

    // S21 before S22.
    assert_eq!(
        refused(&changed(|v| {
            v["rests"][0]["includes"] = json!([u("31")]);
            v["pools"][2]["refresh"]["value"] = json!(u("99"));
        })),
        format!(
            "ruleset rests include each other in a cycle through {}",
            u("30")
        )
    );

    // S15 before S16 on one recovery.
    assert_eq!(
        refused(&changed(|v| {
            v["rests"][0]["recovers"] = json!([{"target": {"type": "stat", "value": "luck"}}]);
        })),
        rest_message(
            "30",
            "recovers stat \"luck\", which is not a declared int stat"
        )
    );

    // S17 before S18, both faults in one document.
    assert_eq!(
        refused(&changed(|v| {
            v["rests"][0]["recovers"] = json!([
                {"target": {"type": "stat", "value": "health"},
                 "amount": {"type": "fixed", "value": 0}},
                {"target": {"type": "stat", "value": "health"},
                 "amount": {"type": "stat", "value": "luck"}}
            ]);
        })),
        rest_message("30", "recovery amount must be nonzero")
    );
}

fn add(campaign: &mut LoadedCampaign, file: &str, value: Value) {
    campaign
        .documents
        .insert(path(file), read_value(&value).unwrap());
}

/// S with the Examples' (i) documents added, the six locale keys in memory.
fn example_campaign(change: impl FnOnce(&mut Value)) -> LoadedCampaign {
    let mut campaign = load_srd();
    let mut ruleset = ruleset_i();
    change(&mut ruleset);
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

/// H7 (B-18, B-19).
#[test]
fn rest_references_and_row() {
    let clean = example_campaign(|_| {});
    assert_eq!(validate(&clean), Vec::<Diagnostic>::new());

    let only = |campaign: &LoadedCampaign, pointer: &str, message: String| {
        let findings = validate(campaign);
        assert_eq!(findings.len(), 1, "{findings:?}");
        assert_eq!(findings[0].code, DiagnosticCode::DanglingReference);
        assert_eq!(findings[0].file, Some(path("rulesets/srd-lite.json")));
        assert_eq!(findings[0].pointer, pointer);
        assert_eq!(findings[0].message, message);
    };
    only(
        &example_campaign(|v| v["rests"][1]["grants"] = json!([u("99")])),
        "/rests/1/grants/0",
        format!("dangling rest granted effect reference to {}", u("99")),
    );
    only(
        &example_campaign(|v| v["rests"][1]["removes"] = json!([u("99")])),
        "/rests/1/removes/0",
        format!("dangling rest removed effect reference to {}", u("99")),
    );
    only(
        &example_campaign(|v| {
            v["rests"][1]["item_costs"] =
                json!([{"item": {"type": "prefab", "value": u("99")}, "amount": 1}]);
        }),
        "/rests/1/item_costs/0/item/value",
        format!("dangling rest item cost item reference to {}", u("99")),
    );

    let report = explain_object(&clean, u("16").parse().unwrap())
        .unwrap()
        .expect("U16");
    let report: Value = serde_json::from_slice(&report).unwrap();
    let pointers: Vec<&str> = report["outbound"]
        .as_array()
        .unwrap()
        .iter()
        .map(|edge| edge["pointer"].as_str().unwrap())
        .collect();
    assert!(pointers.contains(&"/rests/0/costs/0/pool"), "{pointers:?}");
    assert!(pointers.contains(&"/rests/1/grants/0"), "{pointers:?}");

    let with_pool = example_campaign(|v| {
        v["rests"][0]["recovers"]
            .as_array_mut()
            .unwrap()
            .push(json!({"target": {"type": "pool", "value": u("1F")}}));
    });
    let report = explain_object(&with_pool, u("16").parse().unwrap())
        .unwrap()
        .expect("U16");
    let report: Value = serde_json::from_slice(&report).unwrap();
    assert!(
        report["outbound"]
            .as_array()
            .unwrap()
            .iter()
            .any(|edge| edge["pointer"] == "/rests/0/recovers/1/target/value"
                && edge["target"] == u("1F")),
        "{report}"
    );

    assert_eq!(NOT_EXECUTED.len(), 43);
    let last = NOT_EXECUTED.last().unwrap();
    assert_eq!(
        (last.family, last.pattern, last.status, last.owner),
        (
            "crpg.ruleset",
            "/rests",
            "no run time reads a declared rest kind",
            "F3"
        )
    );
    let findings = not_executed_findings(&clean, &NOT_EXECUTED[42..]);
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].code, DiagnosticCode::NotExecuted);
    assert_eq!(findings[0].file, Some(path("rulesets/srd-lite.json")));
    assert_eq!(findings[0].pointer, "/rests");
    assert_eq!(
        findings[0].message,
        "no run time reads a declared rest kind; owner: F3"
    );
    assert_eq!(
        not_executed_findings(&load_srd(), &NOT_EXECUTED[42..]),
        Vec::new()
    );

    let mut missing = example_campaign(|_| {});
    for document in missing.documents.values_mut() {
        if let Document::Locale(locale) = document {
            locale.strings.remove("fixture.rest.long");
        }
    }
    let findings = validate(&missing);
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].code, DiagnosticCode::MissingLocaleKey);
    assert_eq!(findings[0].file, Some(path("rulesets/srd-lite.json")));
    assert_eq!(findings[0].pointer, "/rests/1/name");
}

/// H8.
#[test]
fn rest_schema_fields() {
    let schemas: BTreeMap<String, Value> = generated_schemas()
        .unwrap()
        .into_iter()
        .map(|(name, bytes)| (name, serde_json::from_slice(&bytes).unwrap()))
        .collect();
    let schema = &schemas["ruleset.schema.json"];
    assert!(schema["oneOf"][0]["properties"].get("rests").is_some());
    assert!(!schema["oneOf"][0]["required"]
        .as_array()
        .unwrap()
        .contains(&json!("rests")));
    let kind = &schema["$defs"]["RestKindWire"];
    let mut required: Vec<&str> = kind["required"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    required.sort_unstable();
    assert_eq!(required, ["id", "name", "seconds"]);
    assert_eq!(kind["properties"]["name"]["x-locale-key"], json!(true));
}
