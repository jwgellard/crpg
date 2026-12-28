#![forbid(unsafe_code)]
//! T171a2d: character creation and pre-mades of a ruleset (crpg-data only; no
//! run time).
use crpg_data::{
    explain_object, generated_schemas, not_executed_findings, read_document, validate,
    write_document, DiagnosticCode, Document, CREATION_STEP_KINDS, NOT_EXECUTED,
    RESERVED_CREATION_STEP_KINDS,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[path = "support/s1_fixture.rs"]
mod s1_fixture;
use s1_fixture::*;

/// Example (i)'s ruleset with its `creation`, then `change`.
fn rc(change: impl FnOnce(&mut Value)) -> Value {
    ruleset_i(|v| {
        v["creation"] = full_creation();
        change(v);
    })
}

/// `rc` with step 1 replaced by `step`.
fn step_one(step: Value) -> Value {
    rc(|v| v["creation"]["steps"][1] = step)
}

/// `rc` with the pre-made's answers changed.
fn answers(change: impl FnOnce(&mut Value)) -> Value {
    rc(|v| change(&mut v["creation"]["premades"][0]["answers"]))
}

/// D1 (B-16).
#[test]
fn step_kinds() {
    assert_eq!(CREATION_STEP_KINDS, ["choose", "grant"]);
    assert_eq!(RESERVED_CREATION_STEP_KINDS, ["roll"]);
    read_value(&rc(|_| {})).expect("(i) reads");

    assert_eq!(
        refused(&step_one(json!({"type": "totem", "value": 1}))),
        "unknown creation step kind \"totem\" at /creation/steps/1"
    );
    assert_eq!(
        refused(&step_one(json!({"type": "roll", "value": "3d6"}))),
        "creation step kind \"roll\" at /creation/steps/1 is reserved"
    );
    for bad in [json!({"value": "a"}), json!({"type": 7}), json!("choose")] {
        assert_eq!(
            refused(&step_one(bad)),
            "creation step at /creation/steps/1 must be an object with a string type"
        );
    }
    let message = refused(&step_one(json!({"type": "choose", "value": "a", "x": 1})));
    assert!(
        message.starts_with("creation step at /creation/steps/1: "),
        "{message}"
    );
    // A defined kind with the wrong payload is W4 as well.
    let message = refused(&step_one(json!({"type": "grant", "value": "a"})));
    assert!(
        message.starts_with("creation step at /creation/steps/1: "),
        "{message}"
    );
    // The object holds exactly `steps` and optionally `premades`.
    refused(&rc(|v| v["creation"]["z"] = json!(1)));
    refused(&rc(|v| {
        v["creation"].as_object_mut().unwrap().remove("steps");
    }));
    refused(&rc(|v| v["creation"]["steps"] = json!("choose")));
    // No premades is fine.
    read_value(&rc(|v| {
        v["creation"].as_object_mut().unwrap().remove("premades");
    }))
    .expect("steps alone read");
    // The schema allows `null`, which reads as absent and writes no key.
    let doc = read_value(&rc(|v| v["creation"]["premades"] = Value::Null)).expect("null reads");
    let written: Value =
        serde_json::from_slice(&write_document(&doc).expect("writes")).expect("json");
    assert_eq!(written["creation"].get("premades"), None);
}

/// D2 (B-17).
#[test]
fn creation_rules() {
    let tag_step = json!({"type": "grant", "value": [{"type": "tag", "value": "a"}]});
    let steps = |n: usize| {
        rc(|v| {
            v["creation"]["steps"] = Value::Array(vec![tag_step.clone(); n]);
            v["creation"].as_object_mut().unwrap().remove("premades");
        })
    };
    assert_eq!(
        refused(&steps(0)),
        "ruleset creation steps must list 1..=64 steps"
    );
    read_value(&steps(64)).expect("64 steps read");
    assert_eq!(
        refused(&steps(65)),
        "ruleset creation steps must list 1..=64 steps"
    );
    assert_eq!(
        refused(&rc(|v| v["creation"]["steps"][0]["value"] = json!("nope"))),
        "creation step 0 chooses \"nope\", which this ruleset does not declare"
    );
    assert_eq!(
        refused(&rc(|v| {
            v["creation"]["steps"] = json!([
                {"type": "choose", "value": "ancestry"},
                {"type": "choose", "value": "ancestry"}]);
        })),
        "creation step 1 chooses \"ancestry\", which an earlier step chooses"
    );
    assert_eq!(
        refused(&rc(|v| v["creation"]["steps"][2]["value"] = json!([]))),
        "creation step 2 grant must list at least one grant"
    );
    assert_eq!(
        refused(&rc(|v| {
            v["creation"]["steps"][2]["value"] =
                json!([{"type": "stat", "value": {"stat": "luck", "op": "add", "value": 1}}]);
        })),
        "creation step 2 grant stat \"luck\" must name a declared int stat that is not derived"
    );
    // Creation grants resolve names and refuse an xp_stat like any other.
    assert_eq!(
        refused(&rc(|v| {
            v["creation"]["steps"][2]["value"] =
                json!([{"type": "stat", "value": {"stat": "xp", "op": "add", "value": 1}}]);
        })),
        "creation step 2 grant stat \"xp\" is a progression's xp_stat; only level.award changes it"
    );
    assert_eq!(
        refused(&rc(|v| {
            v["creation"]["steps"][2]["value"] = json!([{"type": "advance", "value": "rogue"}]);
        })),
        "creation step 2 grant advance \"rogue\", which this ruleset does not declare"
    );
    // Precedence: options, then choices, then progressions, then creation.
    assert_eq!(
        refused(&rc(|v| {
            v["options"] = json!([]);
            v["creation"]["steps"] = json!([]);
        })),
        "ruleset options must list 1..=1024 options"
    );
    assert_eq!(
        refused(&rc(|v| {
            v["progressions"][1]["name"] = json!("");
            v["creation"]["steps"] = json!([]);
        })),
        "ruleset progression \"fighter\" name must be nonempty"
    );
}

/// D3 (B-18).
#[test]
fn premade_rules() {
    let premade = |creature: &str| json!({"creature": creature, "answers": {}});
    let with_premades = |list: Vec<Value>| rc(|v| v["creation"]["premades"] = Value::Array(list));
    assert_eq!(
        refused(&with_premades(vec![])),
        "ruleset creation premades must list 1..=64 pre-mades"
    );
    let many = |n: usize| {
        with_premades(
            (0..n)
                .map(|i| premade(&u(&format!("{:02X}", i + 1))))
                .collect(),
        )
    };
    read_value(&many(64)).expect("64 pre-mades read");
    assert_eq!(
        refused(&many(65)),
        "ruleset creation premades must list 1..=64 pre-mades"
    );
    assert_eq!(
        refused(&with_premades(vec![premade(&u("14")), premade(&u("14"))])),
        format!("ruleset creation premade {} appears twice", u("14"))
    );
    let prefix = format!("ruleset creation premade {} answers choice", u("14"));
    assert_eq!(
        refused(&answers(
            |a| a["nope"] = json!({"type": "options", "value": ["human"]})
        )),
        format!("{prefix} \"nope\", which this ruleset does not declare")
    );
    assert_eq!(
        refused(&answers(
            |a| a["abilities"] = json!({"type": "options", "value": ["human"]})
        )),
        format!("{prefix} \"abilities\" with the wrong answer kind")
    );
    assert_eq!(
        refused(&answers(
            |a| a["ancestry"] = json!({"type": "points", "value": {"might": 1}})
        )),
        format!("{prefix} \"ancestry\" with the wrong answer kind")
    );
    let x5 = |name: &str, n: u32| {
        format!("{prefix} \"{name}\" with options that are not 1..={n} distinct options it offers")
    };
    for bad in [json!([]), json!(["human", "dwarf"]), json!(["fighter"])] {
        assert_eq!(
            refused(&answers(
                |a| a["ancestry"] = json!({"type": "options", "value": bad})
            )),
            x5("ancestry", 1)
        );
    }
    // A choice taking two: repeats and strangers are refused, two distinct read.
    let two = |list: Value| {
        rc(|v| {
            v["choices"][2]["kind"]["value"]["count"] = json!(2);
            v["creation"]["premades"][0]["answers"]["fighter_feat"] =
                json!({"type": "options", "value": list});
        })
    };
    read_value(&two(json!(["tough", "second_wind"]))).expect("two distinct read");
    read_value(&two(json!(["second_wind"]))).expect("fewer than count reads");
    for bad in [
        json!(["tough", "tough"]),
        json!(["tough", "human"]),
        json!(["tough", "second_wind", "tough"]),
    ] {
        assert_eq!(refused(&two(bad)), x5("fighter_feat", 2));
    }
    let x6 = format!("{prefix} \"abilities\" with a stat it does not list or above its max");
    for bad in [json!({"ward": 1}), json!({"might": 8})] {
        assert_eq!(
            refused(&answers(
                |a| a["abilities"] = json!({"type": "points", "value": bad})
            )),
            x6
        );
    }
    // The budget is a run-time matter: seven points in all three stats read.
    read_value(&answers(|a| {
        a["abilities"] = json!({"type": "points", "value": {"might": 7, "guile": 7, "resolve": 7}});
    }))
    .expect("budgets are not judged here");
    read_value(&answers(|a| *a = json!({}))).expect("no answers read");
}

fn edge_targets(campaign: &crpg_data::LoadedCampaign) -> BTreeMap<String, String> {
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

/// D4 (B-19, B-20).
#[test]
fn creation_references_and_row() {
    let clean = campaign_i(rc(|_| {}));
    assert_eq!(validate(&clean), Vec::new());
    let targets = edge_targets(&clean);
    assert_eq!(targets["/creation/premades/0/creature"], u("14"));
    assert_eq!(
        targets["/creation/steps/2/value/1/value/inventory/0"],
        u("43")
    );
    assert_eq!(
        targets["/creation/steps/2/value/1/value/inventory/1"],
        u("43")
    );

    let only = |creature: &str, code: DiagnosticCode, message: Option<String>| {
        let findings = validate(&campaign_i(rc(|v| {
            v["creation"]["premades"][0]["creature"] = json!(creature);
        })));
        assert_eq!(findings.len(), 1, "{findings:?}");
        assert_eq!(findings[0].code, code);
        assert_eq!(findings[0].file, Some(path("rulesets/srd-lite.json")));
        assert_eq!(findings[0].pointer, "/creation/premades/0/creature");
        if let Some(message) = message {
            assert_eq!(findings[0].message, message);
        }
    };
    only(
        &u("99"),
        DiagnosticCode::DanglingReference,
        Some(format!(
            "dangling ruleset premade creature reference to {}",
            u("99")
        )),
    );
    only(&u("41"), DiagnosticCode::WrongReferenceKind, None);

    // A dangling item in a grant step.
    let findings = validate(&campaign_i(rc(|v| {
        v["creation"]["steps"][2]["value"][1]["value"] = json!({"inventory": [u("99")]});
    })));
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].code, DiagnosticCode::DanglingReference);
    assert_eq!(
        findings[0].pointer,
        "/creation/steps/2/value/1/value/inventory/0"
    );

    // Row N13.
    assert_eq!(NOT_EXECUTED.len(), 47);
    let last = &NOT_EXECUTED[46];
    assert_eq!(
        (last.family, last.pattern, last.status, last.owner),
        (
            "crpg.ruleset",
            "/creation",
            "no run time runs character creation",
            "F3"
        )
    );
    let findings = not_executed_findings(&clean, &NOT_EXECUTED[46..47]);
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].code, DiagnosticCode::NotExecuted);
    assert_eq!(findings[0].file, Some(path("rulesets/srd-lite.json")));
    assert_eq!(findings[0].pointer, "/creation");
    assert_eq!(
        findings[0].message,
        "no run time runs character creation; owner: F3"
    );
    let no_creation = campaign_i(ruleset_i(|_| {}));
    assert_eq!(
        not_executed_findings(&no_creation, &NOT_EXECUTED[46..47]),
        Vec::new()
    );
    assert_eq!(
        not_executed_findings(&clean, NOT_EXECUTED).len(),
        not_executed_findings(&no_creation, NOT_EXECUTED).len() + 1
    );

    // Round trip and absence.
    let doc = read_value(&rc(|_| {})).unwrap();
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
    assert!(ruleset.creation.is_none());
    assert!(!String::from_utf8(write_document(&without).unwrap())
        .unwrap()
        .contains("creation"));
    let steps_only = read_value(&rc(|v| {
        v["creation"].as_object_mut().unwrap().remove("premades");
    }))
    .unwrap();
    assert!(!String::from_utf8(write_document(&steps_only).unwrap())
        .unwrap()
        .contains("premades"));

    // Schema.
    let schemas: BTreeMap<String, Value> = generated_schemas()
        .unwrap()
        .into_iter()
        .map(|(name, bytes)| (name, serde_json::from_slice(&bytes).unwrap()))
        .collect();
    let schema = &schemas["ruleset.schema.json"];
    assert!(schema["oneOf"][0]["properties"].get("creation").is_some());
    assert!(!schema["oneOf"][0]["required"]
        .as_array()
        .unwrap()
        .contains(&json!("creation")));
    for name in [
        "CreationWire",
        "CreationStepWire",
        "PremadeWire",
        "AnswerWire",
    ] {
        assert!(schema["$defs"].get(name).is_some(), "{name}");
    }
    assert_eq!(
        schema["$defs"]["PremadeWire"]["properties"]["creature"]["x-ref-kinds"],
        json!(["creature"])
    );
    assert_eq!(
        schema["$defs"]["CreationStepWire"]["oneOf"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(
        schema["$defs"]["AnswerWire"]["oneOf"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    let required: Vec<&str> = schema["$defs"]["CreationWire"]["required"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert_eq!(required, ["steps"]);
}

/// D5 (B-3, B-7, B-12, B-17): the ruleset arm checks options, then choices,
/// then progressions, then creation; the first failure wins.
#[test]
fn ruleset_check_order_pairs() {
    // A faulty option and a faulty choice: the option wins.
    assert_eq!(
        refused(&rc(|v| {
            v["options"][0]["name"] = json!("");
            v["choices"][0]["name"] = json!("");
        })),
        "ruleset option \"human\" name must be nonempty"
    );
    // A faulty choice and a faulty progression: the choice wins.
    assert_eq!(
        refused(&rc(|v| {
            v["choices"][0]["name"] = json!("");
            v["progressions"][1]["name"] = json!("");
        })),
        "ruleset choice \"ancestry\" name must be nonempty"
    );
    // A faulty choice and a faulty creation: the choice wins.
    assert_eq!(
        refused(&rc(|v| {
            v["choices"][0]["name"] = json!("");
            v["creation"]["steps"] = json!([]);
        })),
        "ruleset choice \"ancestry\" name must be nonempty"
    );
}

/// D6 (B-16): step kinds are decoded per step in order, before the next step,
/// and a pre-made entry with an unknown key fails to read.
#[test]
fn step_kind_order() {
    // W4 at step 0 before W3 at step 1.
    let message = refused(&rc(|v| {
        v["creation"]["steps"] = json!([
            {"type": "choose", "value": "ancestry", "x": 1},
            {"value": "a"}
        ]);
    }));
    assert!(
        message.starts_with("creation step at /creation/steps/0: "),
        "{message}"
    );
    // W1 at step 0 before W3 at step 1.
    assert_eq!(
        refused(&rc(|v| {
            v["creation"]["steps"] = json!([
                {"type": "totem", "value": 1},
                {"value": "a"}
            ]);
        })),
        "unknown creation step kind \"totem\" at /creation/steps/0"
    );
    // A premades entry with an unknown key fails to read.
    let message = refused(&rc(|v| v["creation"]["premades"][0]["z"] = json!(1)));
    assert!(!message.is_empty(), "{message}");
}

/// D7 (B-18): a duplicate creature is X2 before its answers are judged; one
/// pre-made's answers are judged in key order.
#[test]
fn premade_check_order() {
    let premade = |creature: &str| json!({"creature": creature, "answers": {}});
    // A duplicate creature whose second entry also has a bad answer is X2.
    assert_eq!(
        refused(&rc(|v| {
            v["creation"]["premades"] = json!([
                premade(&u("14")),
                {"creature": u("14"),
                 "answers": {"nope": {"type": "options", "value": ["human"]}}}
            ]);
        })),
        format!("ruleset creation premade {} appears twice", u("14"))
    );
    // One pre-made with two bad answers names the key that sorts first.
    assert_eq!(
        refused(&answers(|a| {
            *a = json!({
                "abilities": {"type": "options", "value": ["human"]},
                "zz": {"type": "options", "value": ["human"]}
            });
        })),
        format!(
            "ruleset creation premade {} answers choice \"abilities\" with the wrong answer kind",
            u("14")
        )
    );
}
