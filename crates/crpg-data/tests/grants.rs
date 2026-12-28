#![forbid(unsafe_code)]
//! T171a2a: the grant vocabulary and authored options (crpg-data only; no run
//! time).
use crpg_data::{
    explain_object, generated_schemas, not_executed_findings, read_document, validate,
    write_document, DiagnosticCode, Document, GrantWire, NOT_EXECUTED,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[path = "support/s1_fixture.rs"]
mod s1_fixture;
use s1_fixture::*;

/// R+ with `options` set to `options`.
fn with_options(options: Value) -> Value {
    changed(|v| v["options"] = options)
}

/// R+ with Opt carrying `grants`.
fn with_grants(grants: Value) -> Value {
    let mut option = opt();
    option["grants"] = grants;
    with_options(json!([option]))
}

/// The message of Opt with the single grant `grant`.
fn grant_refused(grant: Value) -> String {
    refused(&with_grants(json!([grant])))
}

fn tag(text: &str) -> Value {
    json!({"type": "tag", "value": text})
}

/// A1.
#[test]
fn grant_wire_decodes_exactly() {
    let cases = [
        json!({"type": "stat", "value": {"stat": "might", "op": "add", "value": 1}}),
        json!({"type": "stat", "value": {"stat": "health", "op": "set", "value": -3}}),
        json!({"type": "tag", "value": "human"}),
        json!({"type": "tag", "value": "a"}),
        json!({"type": "ability", "value": u("18")}),
        json!({"type": "effect", "value": u("60")}),
        json!({"type": "items", "value": {"inventory": [u("41")], "equipped": [u("41")]}}),
        json!({"type": "items", "value": {"inventory": [u("43"), u("43")]}}),
        json!({"type": "pool", "value": {"pool": u("20"), "amount": 1}}),
        json!({"type": "choice", "value": "class"}),
        json!({"type": "choice", "value": "a"}),
        json!({"type": "advance", "value": "fighter"}),
    ];
    for case in cases {
        let grant: GrantWire = serde_json::from_value(case.clone())
            .unwrap_or_else(|e| panic!("{case} must decode: {e}"));
        assert_eq!(serde_json::to_value(&grant).unwrap(), case);
    }
    let fails = [
        json!({"type": "feat", "value": 1}),
        json!({"type": "tag"}),
        json!({"type": "tag", "value": "a", "x": 1}),
        json!({"type": "stat", "value": {"stat": "a", "op": "mul", "value": 1}}),
        json!({"type": "pool", "value": {"pool": u("1F")}}),
        json!({"type": "stat", "value": {"stat": "a", "op": "add"}}),
        json!({"type": "stat", "value": {"stat": "a", "op": "add", "value": 1, "x": 1}}),
        json!({"type": "items", "value": {"equipped": [u("41")]}}),
    ];
    for case in fails {
        assert!(
            serde_json::from_value::<GrantWire>(case.clone()).is_err(),
            "{case} must fail"
        );
    }
}

/// A2 (B-3).
#[test]
fn option_list_rules() {
    let doc = read_value(&with_options(json!([opt()]))).expect("Opt reads");
    let Document::Ruleset(ruleset) = &doc else {
        panic!("ruleset")
    };
    assert_eq!(ruleset.options.as_ref().unwrap().len(), 1);

    assert_eq!(
        refused(&with_options(json!([]))),
        "ruleset options must list 1..=1024 options"
    );
    let many = |n: usize| {
        let options: Vec<Value> = (0..n)
            .map(|i| json!({"id": format!("o{i}"), "name": "fixture.opt.human", "tags": [], "grants": []}))
            .collect();
        with_options(Value::Array(options))
    };
    read_value(&many(1024)).expect("1024 options read");
    assert_eq!(
        refused(&many(1025)),
        "ruleset options must list 1..=1024 options"
    );

    for id in ["Human", "_h", &"a".repeat(33)] {
        let mut option = opt();
        option["id"] = json!(id);
        assert_eq!(
            refused(&with_options(json!([option]))),
            format!(
                "ruleset option {id:?} id must be 1-32 bytes of a-z, 0-9 and _ starting with a-z"
            )
        );
    }
    assert_eq!(
        refused(&with_options(json!([opt(), opt()]))),
        "ruleset option \"human\" appears twice"
    );
    let mut option = opt();
    option["name"] = json!("");
    assert_eq!(
        refused(&with_options(json!([option]))),
        "ruleset option \"human\" name must be nonempty"
    );
    for tags in [json!(["a", "a"]), json!([""])] {
        let mut option = opt();
        option["tags"] = tags;
        assert_eq!(
            refused(&with_options(json!([option]))),
            "ruleset option \"human\" tags must be distinct and nonempty"
        );
    }
    let mut option = opt();
    option["tags"] = json!(["a", "b"]);
    read_value(&with_options(json!([option]))).expect("distinct tags read");

    let mut option = opt();
    option["requires"] = json!({"type": "has_tag", "value": ""});
    assert_eq!(
        refused(&with_options(json!([option]))),
        "ruleset option \"human\" condition tag must be nonempty"
    );
    let mut option = opt();
    option["requires"] =
        json!({"type": "stat", "value": {"stat": "luck", "op": "at_least", "value": 1}});
    assert_eq!(
        refused(&with_options(json!([option]))),
        "ruleset option \"human\" condition reads \"luck\", which is not a declared int stat"
    );
    let mut option = opt();
    option["requires"] =
        json!({"type": "stat", "value": {"stat": "might", "op": "at_least", "value": 1}});
    read_value(&with_options(json!([option]))).expect("an int stat reads");
}

/// A2: the order of the checks of B-3, one pair at a time.
#[test]
fn option_check_order() {
    let bad = |id: &str| {
        let mut option = opt();
        option["id"] = json!(id);
        option
    };
    // O2 before O3: two options "Bad" give O2.
    assert_eq!(
        refused(&with_options(json!([bad("Bad"), bad("Bad")]))),
        "ruleset option \"Bad\" id must be 1-32 bytes of a-z, 0-9 and _ starting with a-z"
    );
    // The first option in order wins.
    assert_eq!(
        refused(&with_options(json!([bad("Worse"), bad("Bad")]))),
        "ruleset option \"Worse\" id must be 1-32 bytes of a-z, 0-9 and _ starting with a-z"
    );
    // O3 before O4.
    let mut second = opt();
    second["name"] = json!("");
    assert_eq!(
        refused(&with_options(json!([opt(), second]))),
        "ruleset option \"human\" appears twice"
    );
    // O4 before O5.
    let mut option = opt();
    option["name"] = json!("");
    option["tags"] = json!([""]);
    assert_eq!(
        refused(&with_options(json!([option]))),
        "ruleset option \"human\" name must be nonempty"
    );
    // O5 before the condition.
    let mut option = opt();
    option["tags"] = json!([""]);
    option["requires"] = json!({"type": "has_tag", "value": ""});
    assert_eq!(
        refused(&with_options(json!([option]))),
        "ruleset option \"human\" tags must be distinct and nonempty"
    );
    // The condition (C2) before O6.
    let mut option = opt();
    option["requires"] = json!({"type": "all", "value": [
        {"type": "stat", "value": {"stat": "luck", "op": "at_least", "value": 1}},
        {"type": "has_tag", "value": ""}]});
    assert_eq!(
        refused(&with_options(json!([option]))),
        "ruleset option \"human\" condition tag must be nonempty"
    );
    // O6 before the grants.
    let mut option = opt();
    option["requires"] =
        json!({"type": "stat", "value": {"stat": "luck", "op": "at_least", "value": 1}});
    option["grants"] = json!([tag("")]);
    assert_eq!(
        refused(&with_options(json!([option]))),
        "ruleset option \"human\" condition reads \"luck\", which is not a declared int stat"
    );
    // Option by option: a grant fault in the first option beats a name fault in the second.
    let mut first = opt();
    first["grants"] = json!([tag("")]);
    let mut second = opt();
    second["id"] = json!("dwarf");
    second["name"] = json!("");
    assert_eq!(
        refused(&with_options(json!([first, second]))),
        "ruleset option \"human\" grant tag must be nonempty"
    );
}

/// A3 (B-2).
#[test]
fn grant_rules() {
    let stat =
        |name: &str| json!({"type": "stat", "value": {"stat": name, "op": "add", "value": 1}});
    let base = "ruleset option \"human\" grant";
    assert_eq!(
        grant_refused(stat("luck")),
        format!("{base} stat \"luck\" must name a declared int stat that is not derived")
    );
    let mut derived = with_grants(json!([stat("d")]));
    derived["stats"]
        .as_array_mut()
        .unwrap()
        .push(json!({"name": "d", "kind": "int", "derived": {"type": "stat", "value": "might"}}));
    assert_eq!(
        refused(&derived),
        format!("{base} stat \"d\" must name a declared int stat that is not derived")
    );
    // A stat that is not int is refused too.
    let mut flag = with_grants(json!([stat("flag")]));
    flag["stats"]
        .as_array_mut()
        .unwrap()
        .push(json!({"name": "flag", "kind": "bool"}));
    assert_eq!(
        refused(&flag),
        format!("{base} stat \"flag\" must name a declared int stat that is not derived")
    );
    read_value(&with_grants(json!([stat("health")]))).expect("health is a base int stat");
    read_value(&with_grants(json!([
        {"type": "stat", "value": {"stat": "might", "op": "set", "value": -4}}
    ])))
    .expect("set reads");

    assert_eq!(
        grant_refused(tag("")),
        format!("{base} tag must be nonempty")
    );
    assert_eq!(
        grant_refused(json!({"type": "ability", "value": u("1B")})),
        format!(
            "{base} ability {} is not in this ruleset's abilities",
            u("1B")
        )
    );
    read_value(&with_grants(json!([{"type": "ability", "value": u("17")}]))).expect("U17 reads");

    let items = |inventory: Value, equipped: Option<Value>| {
        let mut value = json!({"inventory": inventory});
        if let Some(equipped) = equipped {
            value["equipped"] = equipped;
        }
        json!({"type": "items", "value": value})
    };
    assert_eq!(
        grant_refused(items(json!([]), None)),
        format!("{base} items inventory must list at least one item")
    );
    assert_eq!(
        grant_refused(items(json!([u("41")]), Some(json!([])))),
        format!("{base} items equipped must list at least one item")
    );
    assert_eq!(
        grant_refused(items(json!([u("41")]), Some(json!([u("41"), u("41")])))),
        format!(
            "{base} items equipped item {} is not in its inventory: it holds it 1 times",
            u("41")
        )
    );
    assert_eq!(
        grant_refused(items(json!([u("41")]), Some(json!([u("43")])))),
        format!(
            "{base} items equipped item {} is not in its inventory: it holds it 0 times",
            u("43")
        )
    );
    read_value(&with_grants(json!([items(
        json!([u("41"), u("41")]),
        Some(json!([u("41"), u("41")]))
    )])))
    .expect("a sub-multiset reads");
    read_value(&with_grants(json!([items(
        json!([u("41"), u("43")]),
        Some(json!([u("43")]))
    )])))
    .expect("a part reads");
    // G5 before G6.
    assert_eq!(
        grant_refused(items(json!([]), Some(json!([])))),
        format!("{base} items inventory must list at least one item")
    );

    assert_eq!(
        grant_refused(json!({"type": "pool", "value": {"pool": u("99"), "amount": 1}})),
        format!(
            "{base} pool {}, which this ruleset does not declare",
            u("99")
        )
    );
    assert_eq!(
        grant_refused(json!({"type": "pool", "value": {"pool": u("1F"), "amount": 0}})),
        format!("{base} pool amount must be at least one")
    );
    read_value(&with_grants(json!([
        {"type": "pool", "value": {"pool": u("1F"), "amount": 1}}
    ])))
    .expect("amount 1 reads");

    assert_eq!(
        grant_refused(json!({"type": "choice", "value": "class"})),
        format!("{base} choice \"class\", which this ruleset does not declare")
    );
    assert_eq!(
        grant_refused(json!({"type": "advance", "value": "fighter"})),
        format!("{base} advance \"fighter\", which this ruleset does not declare")
    );

    let tags = |n: usize| Value::Array((0..n).map(|_| tag("a")).collect());
    read_value(&with_grants(tags(256))).expect("256 grants read");
    assert_eq!(
        refused(&with_grants(tags(257))),
        "ruleset option \"human\" grants must list at most 256 grants"
    );
    // G1 before the first grant's own fault.
    let mut many = vec![tag("")];
    many.extend((0..256).map(|_| tag("a")));
    assert_eq!(
        refused(&with_grants(Value::Array(many))),
        "ruleset option \"human\" grants must list at most 256 grants"
    );
    // The first faulty grant in order wins.
    assert_eq!(
        refused(&with_grants(json!([tag("a"), stat("luck"), tag("")]))),
        format!("{base} stat \"luck\" must name a declared int stat that is not derived")
    );
    // Empty grants read.
    read_value(&with_grants(json!([]))).expect("no grants read");
}

/// The grants of A4: ability, effect, items, pool.
fn reference_grants() -> Value {
    json!([
        {"type": "ability", "value": u("17")},
        {"type": "effect", "value": u("40")},
        {"type": "items", "value": {"inventory": [u("41")]}},
        {"type": "pool", "value": {"pool": u("1F"), "amount": 1}}])
}

/// S1 with Opt carrying `grants`, the locale key `fixture.opt.human` added.
fn s1_with_option(grants: Value) -> crpg_data::LoadedCampaign {
    let mut campaign = s1_with(with_grants(grants));
    add_keys(&mut campaign, &["fixture.opt.human"]);
    campaign
}

/// A4 (B-4).
#[test]
fn grant_references() {
    let clean = s1_with_option(reference_grants());
    assert_eq!(validate(&clean), Vec::new());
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
    for expected in [
        "/options/0/grants/0/value",
        "/options/0/grants/1/value",
        "/options/0/grants/2/value/inventory/0",
        "/options/0/grants/3/value/pool",
    ] {
        assert!(pointers.contains(&expected), "{expected} in {pointers:?}");
    }
    let targets: BTreeMap<&str, &str> = report["outbound"]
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
    let (ability, effect, item, pool) = (u("17"), u("40"), u("41"), u("1F"));
    assert_eq!(targets["/options/0/grants/0/value"], ability);
    assert_eq!(targets["/options/0/grants/1/value"], effect);
    assert_eq!(targets["/options/0/grants/2/value/inventory/0"], item);
    assert_eq!(targets["/options/0/grants/3/value/pool"], pool);

    let only = |grants: Value, code: DiagnosticCode, pointer: &str, message: Option<String>| {
        let findings = validate(&s1_with_option(grants));
        assert_eq!(findings.len(), 1, "{findings:?}");
        assert_eq!(findings[0].code, code);
        assert_eq!(findings[0].file, Some(path("rulesets/srd-lite.json")));
        assert_eq!(findings[0].pointer, pointer);
        if let Some(message) = message {
            assert_eq!(findings[0].message, message);
        }
    };
    let mut grants = reference_grants();
    grants[1]["value"] = json!(u("99"));
    only(
        grants,
        DiagnosticCode::DanglingReference,
        "/options/0/grants/1/value",
        Some(format!(
            "dangling ruleset grant effect reference to {}",
            u("99")
        )),
    );
    let mut grants = reference_grants();
    grants[1]["value"] = json!(u("17"));
    only(
        grants,
        DiagnosticCode::WrongReferenceKind,
        "/options/0/grants/1/value",
        None,
    );

    let mut grants = reference_grants();
    grants[2]["value"] = json!({"inventory": [u("99")], "equipped": [u("99")]});
    let findings = validate(&s1_with_option(grants));
    assert_eq!(findings.len(), 2, "{findings:?}");
    for (finding, pointer) in findings.iter().zip([
        "/options/0/grants/2/value/equipped/0",
        "/options/0/grants/2/value/inventory/0",
    ]) {
        assert_eq!(finding.code, DiagnosticCode::DanglingReference);
        assert_eq!(finding.file, Some(path("rulesets/srd-lite.json")));
        assert_eq!(finding.pointer, pointer);
        assert_eq!(
            finding.message,
            format!("dangling ruleset grant item reference to {}", u("99"))
        );
    }

    // An item grant to an effect id is the wrong kind, too.
    let mut grants = reference_grants();
    grants[2]["value"] = json!({"inventory": [u("40")]});
    only(
        grants,
        DiagnosticCode::WrongReferenceKind,
        "/options/0/grants/2/value/inventory/0",
        None,
    );

    // A pool grant to a pool the ruleset does not declare is a read-time fault;
    // a pool id that names another kind of object is not a pool of the ruleset.
    assert_eq!(
        grant_refused(json!({"type": "pool", "value": {"pool": u("41"), "amount": 1}})),
        format!(
            "ruleset option \"human\" grant pool {}, which this ruleset does not declare",
            u("41")
        )
    );

    let mut missing = s1_with_option(reference_grants());
    remove_keys(&mut missing, &["fixture.opt.human"]);
    let findings = validate(&missing);
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].code, DiagnosticCode::MissingLocaleKey);
    assert_eq!(findings[0].file, Some(path("rulesets/srd-lite.json")));
    assert_eq!(findings[0].pointer, "/options/0/name");
}

/// A5 (B-5).
#[test]
fn absent_options_are_today() {
    // T171a1 L5's file set: every non-lock file of S except the placements
    // document (`placements/1` migrates on read) and the ruleset source files.
    let mut files = read_tree(&srd_root());
    let sources =
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/srd-lite");
    files.extend(
        read_tree(&sources)
            .into_iter()
            .map(|(path, bytes)| (format!("ruleset-source/{path}").parse().unwrap(), bytes)),
    );
    let mut checked = 0;
    for (name, bytes) in &files {
        let name = name.as_str();
        if name.ends_with(".lock") || name == "areas/start/placements.json" {
            continue;
        }
        let document = read_document(bytes).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(&write_document(&document).unwrap(), bytes, "{name}");
        if let Document::Ruleset(ruleset) = &document {
            assert!(ruleset.options.is_none());
            assert!(!String::from_utf8_lossy(bytes).contains("options"));
        }
        checked += 1;
    }
    assert!(checked >= 20, "{checked}");

    let mut option = opt();
    option["repeatable"] = json!(false);
    let doc = read_value(&with_options(json!([option]))).expect("reads");
    let bytes = write_document(&doc).unwrap();
    let written: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(written["options"][0]["repeatable"], json!(false));
    assert_eq!(read_document(&bytes).unwrap(), doc);
    let Document::Ruleset(ruleset) = &doc else {
        panic!("ruleset")
    };
    assert_eq!(ruleset.options.as_ref().unwrap()[0].repeatable, Some(false));

    let mut option = opt();
    option["repeatable"] = Value::Null;
    let doc = read_value(&with_options(json!([option]))).expect("null reads");
    let Document::Ruleset(ruleset) = &doc else {
        panic!("ruleset")
    };
    assert_eq!(ruleset.options.as_ref().unwrap()[0].repeatable, None);
    let text = String::from_utf8(write_document(&doc).unwrap()).unwrap();
    assert!(!text.contains("repeatable"), "{text}");

    // A present list re-encodes as authored (canonical key order, same value).
    let doc = read_value(&with_grants(reference_grants())).unwrap();
    let bytes = write_document(&doc).unwrap();
    assert_eq!(read_document(&bytes).unwrap(), doc);
    assert_eq!(
        write_document(&read_document(&bytes).unwrap()).unwrap(),
        bytes
    );
}

/// A6 (B-6).
#[test]
fn row_n10_and_schema() {
    assert_eq!(NOT_EXECUTED.len(), 44);
    let last = NOT_EXECUTED.last().unwrap();
    assert_eq!(
        (last.family, last.pattern, last.status, last.owner),
        (
            "crpg.ruleset",
            "/options",
            "no run time applies a ruleset option's grants",
            "F3"
        )
    );
    let alone = s1(|_| {});
    let with = s1_with(with_options(json!([opt()])));
    let before = not_executed_findings(&alone, NOT_EXECUTED);
    let after = not_executed_findings(&with, NOT_EXECUTED);
    assert_eq!(after.len(), before.len() + 1, "{after:?}");
    let new: Vec<_> = after.iter().filter(|d| !before.contains(d)).collect();
    assert_eq!(new.len(), 1);
    assert_eq!(new[0].code, DiagnosticCode::NotExecuted);
    assert_eq!(new[0].file, Some(path("rulesets/srd-lite.json")));
    assert_eq!(new[0].pointer, "/options");
    assert_eq!(
        new[0].message,
        "no run time applies a ruleset option's grants; owner: F3"
    );
    assert_eq!(not_executed_findings(&with, &NOT_EXECUTED[43..]).len(), 1);
    assert_eq!(
        not_executed_findings(&alone, &NOT_EXECUTED[43..]),
        Vec::new()
    );

    let schemas: BTreeMap<String, Value> = generated_schemas()
        .unwrap()
        .into_iter()
        .map(|(name, bytes)| (name, serde_json::from_slice(&bytes).unwrap()))
        .collect();
    let schema = &schemas["ruleset.schema.json"];
    assert!(schema["oneOf"][0]["properties"].get("options").is_some());
    assert!(!schema["oneOf"][0]["required"]
        .as_array()
        .unwrap()
        .contains(&json!("options")));
    assert_eq!(
        schema["$defs"]["GrantWire"]["oneOf"]
            .as_array()
            .unwrap()
            .len(),
        8
    );
    assert_eq!(
        schema["$defs"]["OptionWire"]["properties"]["name"]["x-locale-key"],
        json!(true)
    );
    for name in [
        "GrantWire",
        "StatGrantWire",
        "GrantOpWire",
        "ItemsGrantWire",
        "PoolGrantWire",
        "OptionWire",
    ] {
        assert!(schema["$defs"].get(name).is_some(), "{name}");
    }
}
