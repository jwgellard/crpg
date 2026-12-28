#![forbid(unsafe_code)]
//! T171a2c: progression tables of a ruleset (crpg-data only; no run time).
use crpg_data::{
    explain_object, generated_schemas, not_executed_findings, read_document, validate,
    write_document, DiagnosticCode, Document, NOT_EXECUTED,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[path = "support/s1_fixture.rs"]
mod s1_fixture;
use s1_fixture::*;

const CHARACTER: usize = 0;
const FIGHTER: usize = 1;
const WIZARD: usize = 2;

/// Example (i)'s ruleset (no `creation`) with `change` applied.
fn ri(change: impl FnOnce(&mut Value)) -> Value {
    ruleset_i(change)
}

fn progression_message(id: &str, rest: &str) -> String {
    format!("ruleset progression {id:?} {rest}")
}

/// A progression with `n` levels (thresholds 1..=n when gated).
fn levels(n: usize, gated: bool) -> Value {
    Value::Array(
        (0..n)
            .map(|i| {
                if gated {
                    json!({"threshold": i, "grants": []})
                } else {
                    json!({"grants": []})
                }
            })
            .collect(),
    )
}

/// C1 (B-12).
#[test]
fn progression_rules() {
    let doc = read_value(&ri(|_| {})).expect("(i) reads");
    let Document::Ruleset(ruleset) = &doc else {
        panic!("ruleset")
    };
    assert_eq!(ruleset.progressions.as_ref().unwrap().len(), 3);

    // No option advances anything, so the list itself is judged first.
    let plain = |v: &mut Value| {
        v["options"][2]["grants"] = json!([]);
        v["options"][3]["grants"] = json!([]);
    };
    assert_eq!(
        refused(&ri(|v| {
            plain(v);
            v["progressions"] = json!([]);
        })),
        "ruleset progressions must list 1..=64 progressions"
    );
    let many = |n: usize| {
        ri(|v| {
            plain(v);
            v["progressions"] = Value::Array(
                (0..n)
                    .map(|i| {
                        json!({"id": format!("p{i}"), "name": "fixture.prog.fighter",
                                "levels": [{"grants": []}]})
                    })
                    .collect(),
            );
            // `class` choice grants lived in the replaced progressions.
        })
    };
    read_value(&many(64)).expect("64 progressions read");
    assert_eq!(
        refused(&many(65)),
        "ruleset progressions must list 1..=64 progressions"
    );

    // An id that is not an id part (declared consistently, so only L2 fires).
    let bad = |id: &str| {
        ri(|v| {
            v["progressions"][FIGHTER]["id"] = json!(id);
            v["options"][2]["grants"] = json!([{"type": "advance", "value": id}]);
        })
    };
    assert_eq!(
        refused(&bad("Fighter")),
        "ruleset progression \"Fighter\" id must be 1-32 bytes of a-z, 0-9 and _ starting with a-z"
    );
    // The same id twice.
    assert_eq!(
        refused(&ri(|v| v["progressions"][WIZARD]["id"] = json!("fighter"))),
        // Option `wizard` still advances `wizard`, which is now undeclared:
        // options are read first.
        "ruleset option \"wizard\" grant advance \"wizard\", which this ruleset does not declare"
    );
    assert_eq!(
        refused(&ri(|v| {
            v["progressions"][WIZARD]["id"] = json!("fighter");
            v["options"][3]["grants"] = json!([{"type": "advance", "value": "fighter"}]);
        })),
        progression_message("fighter", "appears twice")
    );
    assert_eq!(
        refused(&ri(|v| v["progressions"][FIGHTER]["name"] = json!(""))),
        progression_message("fighter", "name must be nonempty")
    );

    // xp_stat: undeclared, health, derived.
    let xp_message = |stat: &str| {
        progression_message(
            "character",
            &format!(
                "xp_stat {stat:?} must name a declared int stat that is neither health nor derived"
            ),
        )
    };
    assert_eq!(
        refused(&ri(
            |v| v["progressions"][CHARACTER]["xp_stat"] = json!("luck")
        )),
        xp_message("luck")
    );
    // Options are read first and `dwarf` grants health, which an xp_stat would
    // make G13; drop that grant to reach L5.
    assert_eq!(
        refused(&ri(|v| {
            v["progressions"][CHARACTER]["xp_stat"] = json!("health");
            v["options"][1]["grants"] = json!([]);
        })),
        xp_message("health")
    );
    assert_eq!(
        refused(&ri(|v| {
            v["stats"].as_array_mut().unwrap().push(json!(
                {"kind": "int", "name": "d", "derived": {"type": "stat", "value": "might"}}));
            v["progressions"][CHARACTER]["xp_stat"] = json!("d");
        })),
        xp_message("d")
    );

    // levels: empty, 257, 256.
    let with_levels = |n: usize| {
        ri(|v| {
            v["progressions"][CHARACTER]["levels"] = levels(n, true);
        })
    };
    assert_eq!(
        refused(&with_levels(0)),
        progression_message("character", "levels must list 1..=256 levels")
    );
    assert_eq!(
        refused(&with_levels(257)),
        progression_message("character", "levels must list 1..=256 levels")
    );
    read_value(&with_levels(256)).expect("256 levels read");

    // XP has one path.
    assert_eq!(
        refused(&ri(|v| {
            v["options"][0]["grants"][0] =
                json!({"type": "stat", "value": {"stat": "xp", "op": "add", "value": 1}});
        })),
        "ruleset option \"human\" grant stat \"xp\" is a progression's xp_stat; only level.award changes it"
    );
    assert_eq!(
        refused(&ri(|v| {
            v["progressions"][FIGHTER]["levels"][0]["grants"][0] =
                json!({"type": "stat", "value": {"stat": "xp", "op": "add", "value": 1}});
        })),
        "ruleset progression \"fighter\" level 1 grant stat \"xp\" is a progression's xp_stat; only level.award changes it"
    );
    assert_eq!(
        refused(&ri(|v| {
            v["choices"][3]["kind"]["value"]["stats"] =
                json!([{"stat": "xp", "max": 1, "costs": [1]}]);
        })),
        "ruleset choice \"abilities\" points stat \"xp\" is a progression's xp_stat; only level.award changes it"
    );
    // `char_level` is an ordinary stat: (i) grants it and reads.
    read_value(&ri(|_| {})).expect("char_level grants read");
}

/// C2 (B-13).
#[test]
fn level_rules() {
    assert_eq!(
        refused(&ri(|v| {
            v["progressions"][CHARACTER]["levels"][1]
                .as_object_mut()
                .unwrap()
                .remove("threshold");
        })),
        progression_message(
            "character",
            "level 2 must have a threshold exactly when the progression has an xp_stat"
        )
    );
    assert_eq!(
        refused(&ri(|v| {
            v["progressions"][FIGHTER]["levels"][0]["threshold"] = json!(0);
        })),
        progression_message(
            "fighter",
            "level 1 must have a threshold exactly when the progression has an xp_stat"
        )
    );
    for (first, second) in [(0, 0), (300, 0)] {
        assert_eq!(
            refused(&ri(|v| {
                v["progressions"][CHARACTER]["levels"][0]["threshold"] = json!(first);
                v["progressions"][CHARACTER]["levels"][1]["threshold"] = json!(second);
            })),
            progression_message(
                "character",
                "level 2 threshold must be greater than the level before"
            ),
            "{first}, {second}"
        );
    }
    // A level's thresholds may be negative and start anywhere, rising only.
    read_value(&ri(|v| {
        v["progressions"][CHARACTER]["levels"][0]["threshold"] = json!(-5);
        v["progressions"][CHARACTER]["levels"][1]["threshold"] = json!(-4);
    }))
    .expect("rising thresholds read");
    assert_eq!(
        refused(&ri(|v| {
            v["progressions"][WIZARD]["levels"][1]["grants"] =
                json!([{"type": "stat", "value": {"stat": "luck", "op": "add", "value": 1}}]);
        })),
        "ruleset progression \"wizard\" level 2 grant stat \"luck\" must name a declared int stat that is not derived"
    );
}

fn edges(campaign: &crpg_data::LoadedCampaign) -> BTreeMap<String, String> {
    let report = explain_object(campaign, u("16").parse().unwrap())
        .unwrap()
        .expect("U16");
    let report: Value = serde_json::from_slice(&report).unwrap();
    report["outbound"]
        .as_array()
        .unwrap()
        .iter()
        .map(|edge| {
            (
                edge["pointer"].as_str().unwrap().to_string(),
                edge["target"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

/// C3 (B-14, B-15).
#[test]
fn advance_resolves() {
    let clean = campaign_i(ri(|_| {}));
    assert_eq!(validate(&clean), Vec::new());
    assert_eq!(
        refused(&ri(|v| {
            v["options"][0]["grants"] = json!([{"type": "advance", "value": "rogue"}]);
        })),
        "ruleset option \"human\" grant advance \"rogue\", which this ruleset does not declare"
    );
    // A level may advance another progression too.
    read_value(&ri(|v| {
        v["progressions"][CHARACTER]["levels"][0]["grants"] =
            json!([{"type": "advance", "value": "fighter"}]);
    }))
    .expect("advance in a level reads");
    assert_eq!(
        refused(&ri(|v| {
            v["progressions"][CHARACTER]["levels"][0]["grants"] =
                json!([{"type": "advance", "value": "rogue"}]);
        })),
        "ruleset progression \"character\" level 1 grant advance \"rogue\", which this ruleset does not declare"
    );

    let targets = edges(&clean);
    assert_eq!(
        targets["/progressions/1/levels/0/grants/1/value/inventory/0"],
        u("41")
    );
    assert_eq!(
        targets["/progressions/1/levels/0/grants/1/value/equipped/0"],
        u("41")
    );
    assert_eq!(
        targets["/progressions/2/levels/0/grants/1/value/pool"],
        u("20")
    );
    assert_eq!(
        targets["/progressions/2/levels/1/grants/0/value/pool"],
        u("20")
    );

    // A dangling item in a level.
    let mut dangling = campaign_i(ri(|v| {
        v["progressions"][FIGHTER]["levels"][0]["grants"][1]["value"] =
            json!({"inventory": [u("99")]});
    }));
    let findings = validate(&dangling);
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].code, DiagnosticCode::DanglingReference);
    assert_eq!(
        findings[0].pointer,
        "/progressions/1/levels/0/grants/1/value/inventory/0"
    );
    dangling = campaign_i(ri(|_| {}));
    remove_keys(&mut dangling, &["fixture.prog.fighter"]);
    let findings = validate(&dangling);
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].code, DiagnosticCode::MissingLocaleKey);
    assert_eq!(findings[0].file, Some(path("rulesets/srd-lite.json")));
    assert_eq!(findings[0].pointer, "/progressions/1/name");
}

/// C4 (B-15): row N12, the schema and the round trip.
#[test]
fn row_n12_and_schema() {
    assert_eq!(NOT_EXECUTED.len(), 48);
    let last = &NOT_EXECUTED[45];
    assert_eq!(
        (last.family, last.pattern, last.status, last.owner),
        (
            "crpg.ruleset",
            "/progressions",
            "no run time advances a progression",
            "F3"
        )
    );
    let alone = s1(|_| {});
    let with = campaign_i(ri(|_| {}));
    let bare = campaign_i(ri(|v| {
        for key in ["options", "choices", "progressions"] {
            v.as_object_mut().unwrap().remove(key);
        }
    }));
    let findings = not_executed_findings(&with, &NOT_EXECUTED[45..46]);
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].code, DiagnosticCode::NotExecuted);
    assert_eq!(findings[0].file, Some(path("rulesets/srd-lite.json")));
    assert_eq!(findings[0].pointer, "/progressions");
    assert_eq!(
        findings[0].message,
        "no run time advances a progression; owner: F3"
    );
    assert_eq!(
        not_executed_findings(&alone, &NOT_EXECUTED[45..46]),
        Vec::new()
    );
    // Options, choices and progressions: three more warnings than without them.
    assert_eq!(
        not_executed_findings(&with, NOT_EXECUTED).len(),
        not_executed_findings(&bare, NOT_EXECUTED).len() + 3
    );

    let doc = read_value(&ri(|_| {})).unwrap();
    let bytes = write_document(&doc).unwrap();
    assert_eq!(read_document(&bytes).unwrap(), doc);
    assert_eq!(
        write_document(&read_document(&bytes).unwrap()).unwrap(),
        bytes
    );
    let without =
        read_document(&std::fs::read(srd_root().join("rulesets/srd-lite.json")).unwrap()).unwrap();
    let Document::Ruleset(ruleset) = &without else {
        panic!("ruleset")
    };
    assert!(ruleset.progressions.is_none());
    assert!(!String::from_utf8(write_document(&without).unwrap())
        .unwrap()
        .contains("progressions"));
    // An advanced progression writes no `threshold` and no `xp_stat`.
    let text = String::from_utf8(bytes).unwrap();
    assert!(text.contains("\"xp_stat\": \"xp\""));
    let Document::Ruleset(ruleset) = &doc else {
        panic!("ruleset")
    };
    let advanced = &ruleset.progressions.as_ref().unwrap()[FIGHTER];
    assert_eq!(advanced.xp_stat, None);
    let rendered = serde_json::to_value(advanced).unwrap();
    assert!(rendered.get("xp_stat").is_none());
    assert!(rendered["levels"][0].get("threshold").is_none());

    let schemas: BTreeMap<String, Value> = generated_schemas()
        .unwrap()
        .into_iter()
        .map(|(name, bytes)| (name, serde_json::from_slice(&bytes).unwrap()))
        .collect();
    let schema = &schemas["ruleset.schema.json"];
    assert!(schema["oneOf"][0]["properties"]
        .get("progressions")
        .is_some());
    assert!(!schema["oneOf"][0]["required"]
        .as_array()
        .unwrap()
        .contains(&json!("progressions")));
    for name in ["ProgressionWire", "LevelWire"] {
        assert!(schema["$defs"].get(name).is_some(), "{name}");
    }
    assert_eq!(
        schema["$defs"]["ProgressionWire"]["properties"]["name"]["x-locale-key"],
        json!(true)
    );
    let required = |def: &str| -> Vec<String> {
        schema["$defs"][def]["required"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_string())
            .collect()
    };
    assert!(!required("ProgressionWire").contains(&"xp_stat".to_string()));
    assert!(!required("LevelWire").contains(&"threshold".to_string()));
}

/// C5 (B-14, L9): the choice xp_stat check runs after every progression's
/// levels; the first choice in order and its first stat are named.
#[test]
fn xp_stat_choice_order() {
    // (a) A level fault in the second progression wins over the choice.
    assert_eq!(
        refused(&ri(|v| {
            v["progressions"][FIGHTER]["levels"][0]["threshold"] = json!(0);
            v["choices"][3]["kind"]["value"]["stats"] =
                json!([{"stat": "xp", "max": 1, "costs": [1]}]);
        })),
        progression_message(
            "fighter",
            "level 1 must have a threshold exactly when the progression has an xp_stat"
        )
    );
    // A second xp_stat ("age") on a fourth progression, so a choice can list
    // two of them.
    let two_xp = |v: &mut Value| {
        v["stats"]
            .as_array_mut()
            .unwrap()
            .push(json!({"kind": "int", "name": "age"}));
        v["progressions"].as_array_mut().unwrap().push(
            json!({"id": "aging", "name": "fixture.prog.character",
                         "xp_stat": "age",
                         "levels": [{"threshold": 0, "grants": []}]}),
        );
    };
    // (b) Two choices naming an xp_stat: the first choice is named.
    assert_eq!(
        refused(&ri(|v| {
            two_xp(v);
            v["choices"][0]["kind"] = json!({"type": "points", "value": {
                "budget": {"type": "literal", "value": {"type": "int", "value": 1}},
                "stats": [{"stat": "xp", "max": 1, "costs": [1]}]}});
            v["choices"][3]["kind"]["value"]["stats"] =
                json!([{"stat": "xp", "max": 1, "costs": [1]}]);
        })),
        "ruleset choice \"ancestry\" points stat \"xp\" is a progression's xp_stat; only level.award changes it"
    );
    // (c) One choice listing two xp_stats: its first stat is named.
    assert_eq!(
        refused(&ri(|v| {
            two_xp(v);
            v["choices"][3]["kind"]["value"]["stats"] = json!([
                {"stat": "xp", "max": 1, "costs": [1]},
                {"stat": "age", "max": 1, "costs": [1]}]);
        })),
        "ruleset choice \"abilities\" points stat \"xp\" is a progression's xp_stat; only level.award changes it"
    );
}

/// C6 (B-13, L8): a threshold is compared with the level before it.
#[test]
fn threshold_compares_previous_level() {
    let three = |thresholds: [i32; 3]| {
        ri(|v| {
            v["progressions"][CHARACTER]["levels"] = json!([
                {"threshold": thresholds[0], "grants": []},
                {"threshold": thresholds[1], "grants": []},
                {"threshold": thresholds[2], "grants": []}]);
        })
    };
    assert_eq!(
        refused(&three([0, 300, 100])),
        progression_message(
            "character",
            "level 3 threshold must be greater than the level before"
        )
    );
    read_value(&three([0, 100, 300])).expect("rising three-level thresholds read");
}
