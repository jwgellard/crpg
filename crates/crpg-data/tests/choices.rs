#![forbid(unsafe_code)]
//! T171a2b: named choices of a ruleset (crpg-data only; no run time).
use crpg_data::{
    generated_schemas, not_executed_findings, read_document, validate, write_document, ChoiceWire,
    DiagnosticCode, Document, NOT_EXECUTED,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[path = "support/s1_fixture.rs"]
mod s1_fixture;
use s1_fixture::*;

/// Example (i)'s `options`, the `fighter` and `wizard` grants replaced by `[]`
/// (no `progressions` exist until part c).
fn options_i() -> Value {
    json!([
     {"id": "human", "name": "fixture.opt.human", "tags": ["ancestry"],
      "grants": [{"type": "stat", "value": {"stat": "might", "op": "add", "value": 1}}, {"type": "tag", "value": "human"}]},
     {"id": "dwarf", "name": "fixture.opt.dwarf", "tags": ["ancestry"],
      "grants": [{"type": "stat", "value": {"stat": "health", "op": "add", "value": 2}}, {"type": "tag", "value": "dwarf"}]},
     {"id": "fighter", "name": "fixture.opt.fighter", "tags": ["class"], "repeatable": true, "grants": []},
     {"id": "wizard", "name": "fixture.opt.wizard", "tags": ["class"], "repeatable": true,
      "requires": {"type": "stat", "value": {"stat": "guile", "op": "at_least", "value": 3}},
      "grants": []},
     {"id": "second_wind", "name": "fixture.opt.second_wind", "tags": [], "grants": [{"type": "ability", "value": u("18")}]},
     {"id": "tough", "name": "fixture.opt.tough", "tags": [], "requires": {"type": "has_tag", "value": "dwarf"},
      "grants": [{"type": "effect", "value": u("60")}]}])
}

/// Example (i)'s `choices`.
fn choices_i() -> Value {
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

/// Example (ii)'s `skills`.
fn skills_ii() -> Value {
    json!({"id": "skills", "name": "fixture.choice.skills",
     "kind": {"type": "points", "value": {
      "budget": {"type": "add", "value": {"left": {"type": "literal", "value": {"type": "int", "value": 20}},
        "right": {"type": "multiply", "value": {"left": {"type": "literal", "value": {"type": "int", "value": 2}}, "right": {"type": "stat", "value": "wits"}}}}},
      "stats": [{"stat": "stealth", "max": 40, "costs": [1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2, 3]},
                {"stat": "lockpick", "max": 40, "costs": [1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2, 3]}]}}})
}

/// Rb: R+ with Example (i)'s options and choices.
fn rb() -> Value {
    changed(|v| {
        v["options"] = options_i();
        v["choices"] = choices_i();
    })
}

/// Rb with `change` applied.
fn rb_with(change: impl FnOnce(&mut Value)) -> Value {
    let mut value = rb();
    change(&mut value);
    value
}

/// Rb with `change` applied to the choice `index`.
fn choice_with(index: usize, change: impl FnOnce(&mut Value)) -> Value {
    rb_with(|v| change(&mut v["choices"][index]))
}

const CLASS: usize = 1;
const FEAT: usize = 2;
const ABILITIES: usize = 3;

fn lit(n: i64) -> Value {
    json!({"type": "literal", "value": {"type": "int", "value": n}})
}

fn add_expr(left: Value, right: Value) -> Value {
    json!({"type": "add", "value": {"left": left, "right": right}})
}

/// A complete binary `add` tree of `depth` levels.
fn tree(depth: u32) -> Value {
    if depth == 1 {
        lit(1)
    } else {
        add_expr(tree(depth - 1), tree(depth - 1))
    }
}

/// A left-leaning `add` chain `depth` deep.
fn chain(depth: u32) -> Value {
    if depth == 1 {
        lit(1)
    } else {
        add_expr(chain(depth - 1), lit(1))
    }
}

/// B1 (B-7 to B-9).
#[test]
fn choice_wire_decodes_exactly() {
    let mut cases: Vec<Value> = choices_i().as_array().unwrap().clone();
    cases.push(skills_ii());
    for case in cases {
        let choice: ChoiceWire = serde_json::from_value(case.clone())
            .unwrap_or_else(|e| panic!("{case} must decode: {e}"));
        assert_eq!(serde_json::to_value(&choice).unwrap(), case);
    }
    let base = |kind: Value| json!({"id": "c", "name": "fixture.choice.c", "kind": kind});
    let fails = [
        base(
            json!({"type": "pick", "value": {"count": 1, "from": {"type": "tagged", "value": "a"}}}),
        ),
        base(
            json!({"type": "options", "value": {"count": 1, "from": {"type": "all", "value": "a"}}}),
        ),
        base(json!({"type": "points", "value": {"budget": lit(1),
          "stats": [{"stat": "might", "max": 1}]}})),
        base(json!({"type": "options", "value": {"count": 1}})),
        base(
            json!({"type": "options", "value": {"count": 1, "from": {"type": "tagged", "value": "a"}, "x": 1}}),
        ),
        json!({"id": "c", "name": "n"}),
    ];
    for case in fails {
        assert!(
            serde_json::from_value::<ChoiceWire>(case.clone()).is_err(),
            "{case} must fail"
        );
    }
}

/// B2 (B-7).
#[test]
fn choice_list_rules() {
    let doc = read_value(&rb()).expect("Rb reads");
    let Document::Ruleset(ruleset) = &doc else {
        panic!("ruleset")
    };
    assert_eq!(ruleset.choices.as_ref().unwrap().len(), 4);

    assert_eq!(
        refused(&rb_with(|v| v["choices"] = json!([]))),
        "ruleset choices must list 1..=1024 choices"
    );
    let many = |n: usize| {
        rb_with(|v| {
            v["choices"] = Value::Array(
                (0..n)
                    .map(|i| {
                        json!({"id": format!("c{i}"), "name": "fixture.choice.class",
                      "kind": {"type": "options", "value": {"count": 1,
                       "from": {"type": "list", "value": ["human"]}}}})
                    })
                    .collect(),
            )
        })
    };
    read_value(&many(1024)).expect("1024 choices read");
    assert_eq!(
        refused(&many(1025)),
        "ruleset choices must list 1..=1024 choices"
    );
    for id in ["Class", "_c", &"a".repeat(33)] {
        assert_eq!(
            refused(&choice_with(CLASS, |c| c["id"] = json!(id))),
            format!(
                "ruleset choice {id:?} id must be 1-32 bytes of a-z, 0-9 and _ starting with a-z"
            )
        );
    }
    assert_eq!(
        refused(&rb_with(|v| {
            let class = v["choices"][CLASS].clone();
            v["choices"].as_array_mut().unwrap().push(class);
        })),
        "ruleset choice \"class\" appears twice"
    );
    assert_eq!(
        refused(&choice_with(CLASS, |c| c["name"] = json!(""))),
        "ruleset choice \"class\" name must be nonempty"
    );
    // The order: id, duplicate, name, then the kind; the first choice in order wins.
    assert_eq!(
        refused(&rb_with(|v| {
            let mut second = v["choices"][CLASS].clone();
            second["name"] = json!("");
            v["choices"].as_array_mut().unwrap().push(second);
        })),
        "ruleset choice \"class\" appears twice"
    );
    assert_eq!(
        refused(&choice_with(CLASS, |c| {
            c["name"] = json!("");
            c["kind"]["value"]["count"] = json!(0);
        })),
        "ruleset choice \"class\" name must be nonempty"
    );
    assert_eq!(
        refused(&rb_with(|v| {
            v["choices"][0]["kind"]["value"]["count"] = json!(0);
            v["choices"][CLASS]["name"] = json!("");
        })),
        "ruleset choice \"ancestry\" count must be at least one"
    );
}

/// B3 (B-8).
#[test]
fn options_choice_rules() {
    let pick = |index: usize, change: &dyn Fn(&mut Value)| {
        refused(&choice_with(index, |c| change(&mut c["kind"]["value"])))
    };
    assert_eq!(
        pick(FEAT, &|p| p["count"] = json!(0)),
        "ruleset choice \"fighter_feat\" count must be at least one"
    );
    let list_word =
        "ruleset choice \"fighter_feat\" list must name 1..=1024 distinct declared options";
    for list in [
        json!([]),
        json!(["tough", "tough"]),
        json!(["nope"]),
        json!(["tough", "nope"]),
    ] {
        assert_eq!(
            pick(FEAT, &|p| p["from"]["value"] = list.clone()),
            list_word
        );
    }
    let tag_word = |id: &str| {
        format!("ruleset choice \"{id}\" tag must be nonempty and held by a declared option")
    };
    for tag in ["", "nobody"] {
        assert_eq!(
            pick(CLASS, &|p| p["from"]["value"] = json!(tag)),
            tag_word("class")
        );
    }
    assert_eq!(
        pick(CLASS, &|p| p["count"] = json!(3)),
        "ruleset choice \"class\" count 3 is more than the 2 options it offers"
    );
    assert_eq!(
        pick(FEAT, &|p| p["count"] = json!(3)),
        "ruleset choice \"fighter_feat\" count 3 is more than the 2 options it offers"
    );
    read_value(&choice_with(FEAT, |c| {
        c["kind"]["value"]["count"] = json!(2)
    }))
    .expect("count 2 of a list of two reads");
    read_value(&choice_with(CLASS, |c| {
        c["kind"]["value"]["count"] = json!(2)
    }))
    .expect("count 2 of two tagged reads");
    // An option with no tags can still be listed; a tag no option holds is refused.
    read_value(&choice_with(FEAT, |c| {
        c["kind"]["value"]["from"]["value"] = json!(["second_wind"])
    }))
    .expect("an untagged option is listed by id");
    // Order: count 0 (Q5) before the source (Q6, Q7), the source before Q8.
    assert_eq!(
        pick(CLASS, &|p| {
            p["count"] = json!(0);
            p["from"]["value"] = json!("nobody");
        }),
        "ruleset choice \"class\" count must be at least one"
    );
    assert_eq!(
        pick(CLASS, &|p| {
            p["count"] = json!(5);
            p["from"]["value"] = json!("nobody");
        }),
        tag_word("class")
    );
    assert_eq!(
        pick(FEAT, &|p| {
            p["count"] = json!(5);
            p["from"]["value"] = json!(["nope"]);
        }),
        list_word
    );
    // With no `options` at all, nothing is declared.
    let mut no_options = rb();
    no_options.as_object_mut().unwrap().remove("options");
    no_options["choices"] = json!([choices_i()[CLASS].clone()]);
    assert_eq!(refused(&no_options), tag_word("class"));
}

/// B4 (B-9).
#[test]
fn points_choice_rules() {
    let points =
        |change: &dyn Fn(&mut Value)| choice_with(ABILITIES, |c| change(&mut c["kind"]["value"]));
    let message = |tail: &str| format!("ruleset choice \"abilities\" {tail}");
    assert_eq!(
        refused(&points(&|p| p["stats"] = json!([]))),
        message("points must list 1..=64 stats")
    );
    let stat_one = |stat: &str| json!({"stat": stat, "max": 1, "costs": [1]});
    // 64 distinct declared stats read; 65 entries are too many.
    let wide = |n: usize| {
        let mut value = points(&|p| {
            p["stats"] = Value::Array((0..n).map(|i| stat_one(&format!("s{i}"))).collect())
        });
        for i in 0..n {
            value["stats"]
                .as_array_mut()
                .unwrap()
                .push(json!({"name": format!("s{i}"), "kind": "int"}));
        }
        value
    };
    read_value(&wide(64)).expect("64 stats read");
    assert_eq!(refused(&wide(65)), message("points must list 1..=64 stats"));

    assert_eq!(
        refused(&points(&|p| p["stats"][0]["stat"] = json!("luck"))),
        message("points stat \"luck\" must name a declared int stat that is not derived")
    );
    let mut derived = points(&|p| p["stats"][0]["stat"] = json!("d"));
    derived["stats"]
        .as_array_mut()
        .unwrap()
        .push(json!({"name": "d", "kind": "int", "derived": {"type": "stat", "value": "might"}}));
    assert_eq!(
        refused(&derived),
        message("points stat \"d\" must name a declared int stat that is not derived")
    );
    read_value(&points(&|p| p["stats"][0]["stat"] = json!("health")))
        .expect("health is a base int");
    assert_eq!(
        refused(&points(&|p| p["stats"][1]["stat"] = json!("might"))),
        message("points stat \"might\" appears twice")
    );
    assert_eq!(
        refused(&points(&|p| p["stats"][0]["max"] = json!(0))),
        message("points stat \"might\" max must be at least one")
    );
    let costs_word = |stat: &str| {
        message(&format!(
            "points stat \"{stat}\" costs must list 1..=256 entries"
        ))
    };
    assert_eq!(
        refused(&points(&|p| p["stats"][0]["costs"] = json!([]))),
        costs_word("might")
    );
    let costs = |n: usize| Value::Array((0..n).map(|_| json!(1)).collect());
    assert_eq!(
        refused(&points(&|p| p["stats"][0]["costs"] = costs(257))),
        costs_word("might")
    );
    read_value(&points(&|p| p["stats"][0]["costs"] = costs(256))).expect("256 costs read");
    read_value(&points(&|p| p["stats"][0]["costs"] = json!([0, 3]))).expect("a zero cost reads");

    let budget_word = message("budget must be at most 4096 nodes and 32 deep");
    assert_eq!(refused(&points(&|p| p["budget"] = tree(13))), budget_word);
    assert_eq!(refused(&points(&|p| p["budget"] = chain(33))), budget_word);
    read_value(&points(&|p| p["budget"] = chain(32))).expect("32 deep reads");
    read_value(&points(&|p| p["budget"] = tree(12))).expect("4095 nodes at 12 deep read");

    let fixed = json!({"type": "literal", "value": {"type": "fixed", "value": 65536}});
    let stat = |name: &str| json!({"type": "stat", "value": name});
    assert_eq!(
        refused(&points(&|p| p["budget"] = fixed.clone())),
        message("budget literals must be int")
    );
    assert_eq!(
        refused(&points(&|p| p["budget"] = stat("luck"))),
        message("budget reads \"luck\", which is not a declared int stat")
    );
    read_value(&points(&|p| p["budget"] = stat("might"))).expect("an int stat reads");
    let mut derived = points(&|p| p["budget"] = stat("d"));
    derived["stats"]
        .as_array_mut()
        .unwrap()
        .push(json!({"name": "d", "kind": "int", "derived": {"type": "stat", "value": "might"}}));
    read_value(&derived).expect("a derived int stat reads");
    let mut flag = points(&|p| p["budget"] = stat("flag"));
    flag["stats"]
        .as_array_mut()
        .unwrap()
        .push(json!({"name": "flag", "kind": "bool"}));
    assert_eq!(
        refused(&flag),
        message("budget reads \"flag\", which is not a declared int stat")
    );
    // Pre-order: the first bad node wins.
    assert_eq!(
        refused(&points(
            &|p| p["budget"] = add_expr(stat("luck"), fixed.clone())
        )),
        message("budget reads \"luck\", which is not a declared int stat")
    );
    assert_eq!(
        refused(&points(
            &|p| p["budget"] = add_expr(fixed.clone(), stat("luck"))
        )),
        message("budget literals must be int")
    );
    assert_eq!(
        refused(&points(
            &|p| p["budget"] = add_expr(add_expr(lit(1), stat("luck")), fixed.clone())
        )),
        message("budget reads \"luck\", which is not a declared int stat")
    );
    // Precedence: stats [] with a bad budget gives Q9; a stat fault before the budget.
    assert_eq!(
        refused(&points(&|p| {
            p["stats"] = json!([]);
            p["budget"] = stat("luck");
        })),
        message("points must list 1..=64 stats")
    );
    assert_eq!(
        refused(&points(&|p| {
            p["stats"][2]["costs"] = json!([]);
            p["budget"] = tree(13);
        })),
        costs_word("resolve")
    );
    assert_eq!(
        refused(&points(&|p| {
            p["budget"] = add_expr(tree(13), stat("luck"));
        })),
        budget_word
    );
    // Per stat, in order: Q10 before Q11 before Q12 before Q13.
    assert_eq!(
        refused(&points(&|p| {
            p["stats"][0]["max"] = json!(0);
            p["stats"][1]["stat"] = json!("luck");
        })),
        message("points stat \"might\" max must be at least one")
    );
    assert_eq!(
        refused(&points(&|p| {
            p["stats"][1]["stat"] = json!("might");
            p["stats"][1]["max"] = json!(0);
        })),
        message("points stat \"might\" appears twice")
    );
    assert_eq!(
        refused(&points(&|p| {
            p["stats"][0]["max"] = json!(0);
            p["stats"][0]["costs"] = json!([]);
        })),
        message("points stat \"might\" max must be at least one")
    );
}

/// B5 (B-10).
#[test]
fn choice_grants_resolve() {
    let grants = |grants: Value| rb_with(|v| v["options"][0]["grants"] = grants);
    let choice = |name: &str| json!({"type": "choice", "value": name});
    read_value(&grants(json!([choice("class")]))).expect("a declared choice reads");
    read_value(&grants(json!([choice("class"), choice("ancestry")]))).expect("two choices read");
    assert_eq!(
        refused(&grants(json!([choice("nope")]))),
        "ruleset option \"human\" grant choice \"nope\", which this ruleset does not declare"
    );
    assert_eq!(
        refused(&grants(json!([choice("class"), choice("class")]))),
        "ruleset option \"human\" grants choice \"class\" twice"
    );
    // Without `choices`, no choice is declared.
    let mut none = grants(json!([choice("class")]));
    none.as_object_mut().unwrap().remove("choices");
    assert_eq!(
        refused(&none),
        "ruleset option \"human\" grant choice \"class\", which this ruleset does not declare"
    );

    // Locale: every key but `fixture.choice.class`.
    let mut campaign = s1_with(rb());
    add(
        &mut campaign,
        "effects/tough.json",
        json!({"schema": "crpg.effect/1", "id": u("60"), "slug": "tough", "name": "fixture.tough",
         "aim": {"type": "slf"}, "mod_type": "perk", "policy": {"type": "stack_all"},
         "modifiers": [{"id": u("61"), "target": {"type": "stat", "value": {"stat": "ward"}}, "op": {"type": "add"}, "value": 1, "priority": 0, "name": null}],
         "duration_rounds": 0, "lifetime": "permanent"}),
    );
    add_keys(
        &mut campaign,
        &[
            "fixture.tough",
            "fixture.opt.human",
            "fixture.opt.dwarf",
            "fixture.opt.fighter",
            "fixture.opt.wizard",
            "fixture.opt.second_wind",
            "fixture.opt.tough",
            "fixture.choice.ancestry",
            "fixture.choice.fighter_feat",
            "fixture.choice.abilities",
        ],
    );
    let findings = validate(&campaign);
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].code, DiagnosticCode::MissingLocaleKey);
    assert_eq!(findings[0].file, Some(path("rulesets/srd-lite.json")));
    assert_eq!(findings[0].pointer, "/choices/1/name");
    add_keys(&mut campaign, &["fixture.choice.class"]);
    assert_eq!(validate(&campaign), Vec::new());
}

/// B6 (B-11), and the round trip of a present list.
#[test]
fn row_n11_and_schema() {
    assert_eq!(NOT_EXECUTED.len(), 48);
    let last = &NOT_EXECUTED[44];
    assert_eq!(
        (last.family, last.pattern, last.status, last.owner),
        (
            "crpg.ruleset",
            "/choices",
            "no run time asks a ruleset choice",
            "F3"
        )
    );
    let alone = s1(|_| {});
    let with = s1_with(rb());
    let findings = not_executed_findings(&with, &NOT_EXECUTED[44..45]);
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].code, DiagnosticCode::NotExecuted);
    assert_eq!(findings[0].file, Some(path("rulesets/srd-lite.json")));
    assert_eq!(findings[0].pointer, "/choices");
    assert_eq!(
        findings[0].message,
        "no run time asks a ruleset choice; owner: F3"
    );
    assert_eq!(
        not_executed_findings(&alone, &NOT_EXECUTED[44..45]),
        Vec::new()
    );
    // The ruleset with options and choices is one more warning each than S1 alone.
    assert_eq!(
        not_executed_findings(&with, NOT_EXECUTED).len(),
        not_executed_findings(&alone, NOT_EXECUTED).len() + 2
    );

    let doc = read_value(&rb()).unwrap();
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
    assert!(ruleset.choices.is_none());
    assert!(!String::from_utf8(write_document(&without).unwrap())
        .unwrap()
        .contains("choices"));

    let schemas: BTreeMap<String, Value> = generated_schemas()
        .unwrap()
        .into_iter()
        .map(|(name, bytes)| (name, serde_json::from_slice(&bytes).unwrap()))
        .collect();
    let schema = &schemas["ruleset.schema.json"];
    assert!(schema["oneOf"][0]["properties"].get("choices").is_some());
    assert!(!schema["oneOf"][0]["required"]
        .as_array()
        .unwrap()
        .contains(&json!("choices")));
    assert_eq!(
        schema["$defs"]["ChoiceKindWire"]["oneOf"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(
        schema["$defs"]["OptionSourceWire"]["oneOf"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(
        schema["$defs"]["ChoiceWire"]["properties"]["name"]["x-locale-key"],
        json!(true)
    );
    for name in [
        "ChoiceWire",
        "ChoiceKindWire",
        "PickWire",
        "OptionSourceWire",
        "PointsWire",
        "PointStatWire",
    ] {
        assert!(schema["$defs"].get(name).is_some(), "{name}");
    }
}

/// B7 (B-2, G10 and G12): an unknown choice is G10 before any G12, and the
/// "twice" rule is per grant list, not across options.
#[test]
fn grant_choice_list_scope() {
    let grants = |grants: Value| rb_with(|v| v["options"][0]["grants"] = grants);
    let choice = |name: &str| json!({"type": "choice", "value": name});
    // [choice nope, choice nope] gives G10, not G12.
    assert_eq!(
        refused(&grants(json!([choice("nope"), choice("nope")]))),
        "ruleset option \"human\" grant choice \"nope\", which this ruleset does not declare"
    );
    // The same declared choice granted once in each of two options reads.
    read_value(&rb_with(|v| {
        v["options"][0]["grants"] = json!([choice("class")]);
        v["options"][1]["grants"] = json!([choice("class")]);
    }))
    .expect("the twice rule is per list");
}
