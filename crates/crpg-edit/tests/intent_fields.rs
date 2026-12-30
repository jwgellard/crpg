//! T103c `tests/intent_fields.rs`: the `set`, `add`, `remove` and `text`
//! operations, references, decimals, text, placements, the edit refusal and
//! the diagnostic hints.

mod support;

use std::collections::BTreeMap;

use crpg_core::Ulid;
use crpg_data::{
    Dialogue, DialogueBody, DialogueNode, Document, Faction, JsonValue, Quest, QuestState,
    SourcePath,
};
use crpg_edit::{
    apply_ops, compile, diagnostic_hint, AddOp, ChangeKind, EditCommand, EditError, EditTarget, Op,
    OpCode, Ref, RemoveOp, SetOp, TextOp, OP_NAMES,
};
use support::*;

/// `C` in the contract: `Ref::parse("creature:creature")`.
fn c() -> Ref {
    Ref::parse("creature:creature").expect("a creature reference")
}

/// `area:start`.
fn area() -> Ref {
    Ref::parse("area:start").expect("an area reference")
}

/// `placement:spawn`.
fn spawn() -> Ref {
    Ref::parse("placement:spawn").expect("a placement reference")
}

/// `graph:on-enter`.
fn graph() -> Ref {
    Ref::parse("graph:on-enter").expect("a graph reference")
}

/// `fresh(100)`.
fn fresh_ids() -> impl Iterator<Item = Ulid> {
    (100_u128..).map(id)
}

/// Compiles `ops` against a fresh fixture.
fn compiled_ops(ops: &[Op]) -> Vec<EditCommand> {
    let doc = open();
    let mut fresh = fresh_ids();
    compile(&doc, ops, &mut fresh).expect("compiles").commands
}

/// Applies `ops` to a fresh fixture, returning the receipt.
fn applied(ops: &[Op]) -> (crpg_edit::OpReceipt, crpg_edit::CampaignDocument) {
    let mut doc = open();
    let mut fresh = fresh_ids();
    let receipt = apply_ops(&mut doc, ops, &mut fresh).expect("applies");
    (receipt, doc)
}

/// The `OpError` of a failing apply, with the document asserted unchanged.
fn refused(ops: &[Op]) -> crpg_edit::OpError {
    let mut doc = open();
    let before = snapshot(&doc);
    let mut fresh = fresh_ids();
    let error = apply_ops(&mut doc, ops, &mut fresh).expect_err("must refuse");
    assert_unchanged(&before, &doc);
    error
}

fn set(what: Ref, field: &str, value: JsonValue) -> Op {
    Op::Set(SetOp {
        what,
        field: field.to_owned(),
        value,
    })
}

fn text(value: &str) -> JsonValue {
    JsonValue::Text(value.to_owned())
}

#[test]
fn set_reads_decimals() {
    let op = set(c(), "/stats/health", JsonValue::Integer(12));
    assert_eq!(
        compiled_ops(&[op]),
        vec![EditCommand::SetValue {
            target: EditTarget::Object(id(4)),
            pointer: "/stats/health".to_owned(),
            value: b"786432\n".to_vec(),
        }]
    );
    let (receipt, _doc) = applied(&[set(c(), "/stats/health", JsonValue::Integer(12))]);
    assert_eq!(
        receipt.receipt.changes,
        vec![change("creatures/creature.json", ChangeKind::Modified)]
    );
    assert_eq!(receipt.receipt.diagnostics, Vec::new());

    assert_eq!(
        compiled_ops(&[set(c(), "/stats/health", text("12.5"))]),
        vec![EditCommand::SetValue {
            target: EditTarget::Object(id(4)),
            pointer: "/stats/health".to_owned(),
            value: b"819200\n".to_vec(),
        }]
    );

    // Control for C6: a value that is not exact in 16 fractional bits.
    let error = refused(&[set(c(), "/stats/health", text("0.1"))]);
    assert_eq!(error.op, 0);
    assert_eq!(error.code, OpCode::BadUnit);
    assert_eq!(error.pointer, "/ops/0/value");
    assert_eq!(error.message, "0.1 is not exact in 16 fractional bits");
    assert_eq!(
        error.hint.as_deref(),
        Some("set with 0.0999908447265625 or 0.100006103515625 instead")
    );

    let error = refused(&[set(c(), "/stats/health", text("-0.1"))]);
    assert_eq!(
        error.hint.as_deref(),
        Some("set with -0.100006103515625 or -0.0999908447265625 instead")
    );

    let error = refused(&[set(c(), "/stats/health", text("40000"))]);
    assert_eq!(error.code, OpCode::BadValue);
    assert_eq!(
        error.message,
        "40000 is outside -32768 to 32767.9999847412109375"
    );

    // The bare 0.1 (a typed Decimal) is the same refusal as the quoted "0.1".
    let bare = refused(&[set(
        c(),
        "/stats/health",
        JsonValue::Decimal("0.1".to_owned()),
    )]);
    assert_eq!(bare.code, OpCode::BadUnit);
    assert_eq!(bare.message, "0.1 is not exact in 16 fractional bits");
    assert_eq!(
        bare.hint.as_deref(),
        Some("set with 0.0999908447265625 or 0.100006103515625 instead")
    );
    assert_eq!(
        compiled_ops(&[set(
            c(),
            "/stats/health",
            JsonValue::Decimal("12.5".to_owned())
        )]),
        vec![EditCommand::SetValue {
            target: EditTarget::Object(id(4)),
            pointer: "/stats/health".to_owned(),
            value: b"819200\n".to_vec(),
        }]
    );

    let error = refused(&[set(c(), "/stats/health", text("abc"))]);
    assert_eq!(error.code, OpCode::BadValue);
    assert_eq!(error.message, "abc is not a decimal number");

    let error = refused(&[set(c(), "/stats/health", JsonValue::Bool(true))]);
    assert_eq!(error.code, OpCode::BadValue);
    assert_eq!(error.message, "expected a decimal number");
}

#[test]
fn unknown_field_names_neighbours() {
    let error = refused(&[set(c(), "/stat", JsonValue::Integer(5))]);
    assert_eq!(error.code, OpCode::UnknownField);
    assert_eq!(error.pointer, "/ops/0/field");
    assert_eq!(error.message, "creature has no field /stat");
    assert_eq!(
        error.hint.as_deref(),
        Some("set with field /stats, /slug or /tags")
    );

    // Control: a new map entry.
    assert_eq!(
        compiled_ops(&[set(c(), "/stats/might", JsonValue::Integer(5))]),
        vec![EditCommand::SetValue {
            target: EditTarget::Object(id(4)),
            pointer: "/stats/might".to_owned(),
            value: b"327680\n".to_vec(),
        }]
    );

    let error = refused(&[set(c(), "stats/might", JsonValue::Integer(5))]);
    assert_eq!(error.code, OpCode::BadValue);
    assert_eq!(error.pointer, "/ops/0/field");
}

#[test]
fn value_paths() {
    let value = JsonValue::Map(BTreeMap::from([
        (
            "min".to_owned(),
            JsonValue::List(vec![
                JsonValue::Integer(0),
                JsonValue::Integer(0),
                JsonValue::Integer(0),
            ]),
        ),
        (
            "max".to_owned(),
            JsonValue::List(vec![
                JsonValue::Integer(1),
                JsonValue::Integer(1),
                JsonValue::Integer(1),
            ]),
        ),
        ("extra".to_owned(), JsonValue::Integer(1)),
    ]));
    let error = refused(&[set(area(), "/bounds", value)]);
    assert_eq!(error.code, OpCode::UnknownField);
    assert_eq!(error.pointer, "/ops/0/value/extra");
    assert_eq!(error.message, "area has no field /bounds/extra");
    assert_eq!(
        error.hint.as_deref(),
        Some("set with field /bounds/max or /bounds/min")
    );

    let value = JsonValue::Map(BTreeMap::from([
        (
            "min".to_owned(),
            JsonValue::List(vec![
                JsonValue::Integer(0),
                JsonValue::Integer(0),
                JsonValue::Integer(0),
            ]),
        ),
        (
            "max".to_owned(),
            JsonValue::List(vec![
                JsonValue::Integer(1),
                JsonValue::Integer(1),
                JsonValue::Integer(1),
            ]),
        ),
    ]));
    assert_eq!(
        compiled_ops(&[set(area(), "/bounds", value)]),
        vec![EditCommand::SetValue {
            target: EditTarget::Object(id(3)),
            pointer: "/bounds".to_owned(),
            value: "{\n  \"max\": [\n    65536,\n    65536,\n    65536\n  ],\n  \"min\": [\n    0,\n    0,\n    0\n  ]\n}\n".as_bytes().to_vec(),
        }]
    );
}

/// The fourteen combat_basic documents, embedded read-only.
fn combat_basic_files() -> BTreeMap<SourcePath, Vec<u8>> {
    const FILES: [(&str, &[u8]); 14] = [
        (
            "abilities/strike.json",
            include_bytes!("../../../campaigns/fixtures/combat_basic/abilities/strike.json"),
        ),
        (
            "areas/start/area.json",
            include_bytes!("../../../campaigns/fixtures/combat_basic/areas/start/area.json"),
        ),
        (
            "areas/start/placements.json",
            include_bytes!("../../../campaigns/fixtures/combat_basic/areas/start/placements.json"),
        ),
        (
            "assets/assets.lock",
            include_bytes!("../../../campaigns/fixtures/combat_basic/assets/assets.lock"),
        ),
        (
            "campaign.json",
            include_bytes!("../../../campaigns/fixtures/combat_basic/campaign.json"),
        ),
        (
            "campaign.lock",
            include_bytes!("../../../campaigns/fixtures/combat_basic/campaign.lock"),
        ),
        (
            "creatures/goblin.json",
            include_bytes!("../../../campaigns/fixtures/combat_basic/creatures/goblin.json"),
        ),
        (
            "creatures/hero.json",
            include_bytes!("../../../campaigns/fixtures/combat_basic/creatures/hero.json"),
        ),
        (
            "encounters/first-blood.json",
            include_bytes!("../../../campaigns/fixtures/combat_basic/encounters/first-blood.json"),
        ),
        (
            "locale/en.json",
            include_bytes!("../../../campaigns/fixtures/combat_basic/locale/en.json"),
        ),
        (
            "outcome_tables/roll-under.json",
            include_bytes!(
                "../../../campaigns/fixtures/combat_basic/outcome_tables/roll-under.json"
            ),
        ),
        (
            "rulesets/minimal-d6.json",
            include_bytes!("../../../campaigns/fixtures/combat_basic/rulesets/minimal-d6.json"),
        ),
        (
            "variables/campaign_state.json",
            include_bytes!(
                "../../../campaigns/fixtures/combat_basic/variables/campaign_state.json"
            ),
        ),
        (
            "worlds/world.json",
            include_bytes!("../../../campaigns/fixtures/combat_basic/worlds/world.json"),
        ),
    ];
    FILES
        .iter()
        .map(|(path, bytes)| (sp(path), bytes.to_vec()))
        .collect()
}

#[test]
fn pool_references() {
    // On combat_basic, the ability `strike` is id(19) after loading.
    let files = combat_basic_files();
    let loaded = load(&files);
    let doc = crpg_edit::CampaignDocument::open(loaded).expect("combat_basic opens");
    let ability = Ref::parse("ability:strike").expect("an ability reference");

    let value = JsonValue::Map(BTreeMap::from([
        ("pool".to_owned(), JsonValue::Text(id(40).to_string())),
        ("amount".to_owned(), JsonValue::Integer(1)),
    ]));
    let op = Op::Add(AddOp {
        what: ability,
        field: "/extra_costs".to_owned(),
        value,
        index: None,
    });
    let mut fresh = fresh_ids();
    let compiled = compile(&doc, &[op], &mut fresh).expect("compiles");
    assert_eq!(
        compiled.commands,
        vec![EditCommand::InsertValue {
            target: EditTarget::Object(id(19)),
            pointer: "/extra_costs/-".to_owned(),
            value: format!("{{\n  \"amount\": 1,\n  \"pool\": \"{}\"\n}}\n", id(40)).into_bytes(),
        }]
    );

    // A slug reference there is wrong_ref_kind, not resolved.
    for pool in ["ruleset:minimal-d6", "@x"] {
        let value = JsonValue::Map(BTreeMap::from([
            ("pool".to_owned(), JsonValue::Text(pool.to_owned())),
            ("amount".to_owned(), JsonValue::Integer(1)),
        ]));
        let op = Op::Add(AddOp {
            what: Ref::parse("ability:strike").unwrap(),
            field: "/extra_costs".to_owned(),
            value,
            index: None,
        });
        let mut fresh = fresh_ids();
        let error = compile(&doc, &[op], &mut fresh).expect_err("must refuse");
        assert_eq!(error.code, OpCode::WrongRefKind);
        assert_eq!(error.pointer, "/ops/0/value/pool");
        if pool == "ruleset:minimal-d6" {
            assert_eq!(
                error.message,
                "ruleset:minimal-d6 is not a pool-template id; expected a 26-character id"
            );
            assert_eq!(
                error.hint.as_deref(),
                Some("add with a reference to a pool-template id")
            );
        }
    }

    // A 25-character text is bad_value (B-F1), never resolved.
    let value = JsonValue::Map(BTreeMap::from([
        (
            "pool".to_owned(),
            JsonValue::Text("0000000000000000000000001".to_owned()),
        ),
        ("amount".to_owned(), JsonValue::Integer(1)),
    ]));
    let op = Op::Add(AddOp {
        what: Ref::parse("ability:strike").unwrap(),
        field: "/extra_costs".to_owned(),
        value,
        index: None,
    });
    let mut fresh = fresh_ids();
    let error = compile(&doc, &[op], &mut fresh).expect_err("must refuse");
    assert_eq!(error.code, OpCode::BadValue);
    assert_eq!(error.pointer, "/ops/0/value/pool");
    let _ = doc;
}

#[test]
fn ref_text() {
    assert_eq!(Ref::parse("@x"), Some(Ref::Handle("x".to_owned())));
    assert_eq!(
        Ref::parse("@main.started"),
        Some(Ref::Handle("main.started".to_owned()))
    );
    assert_eq!(
        Ref::parse("creature:goblin"),
        Some(Ref::Slug {
            kind: "creature".to_owned(),
            slug: "goblin".to_owned()
        })
    );
    assert_eq!(Ref::parse(&id(4).to_string()), Some(Ref::Id(id(4))));
    let lower = "0000000000000000000000000a";
    assert_eq!(Ref::parse(lower), Some(Ref::Id(id(10))));
    assert_eq!(
        Ref::parse(lower).unwrap().to_string(),
        "0000000000000000000000000A"
    );

    for text in [
        "@",
        ":goblin",
        "creature:",
        "",
        "nonsense",
        "0000000000000000000000000",
    ] {
        assert_eq!(Ref::parse(text), None, "{text:?} must not parse");
    }
    // 26 characters whose first digit overflows the ULID encoding.
    assert_eq!(Ref::parse("U0000000000000000000000000"), None);
    assert_eq!(Ref::parse("000000000000000000000000000"), None);

    for text in [
        "@x",
        "@main.started",
        "creature:goblin",
        "0000000000000000000000000A",
    ] {
        let reference = Ref::parse(text).expect("parses");
        assert_eq!(Ref::parse(&reference.to_string()), Some(reference));
    }
}

#[test]
fn references() {
    // Handles, slugs and ids that resolve to nothing.
    let handle = refused(&[set(
        Ref::Handle("x".to_owned()),
        "/tags",
        JsonValue::List(vec![]),
    )]);
    assert_eq!(handle.code, OpCode::UnknownRef);
    assert_eq!(handle.pointer, "/ops/0/what");
    assert_eq!(handle.message, "no handle @x in this list");

    let nosuch = refused(&[set(
        Ref::Slug {
            kind: "creature".to_owned(),
            slug: "nosuch".to_owned(),
        },
        "/tags",
        JsonValue::List(vec![]),
    )]);
    assert_eq!(nosuch.code, OpCode::UnknownRef);
    assert_eq!(nosuch.message, "no creature with short name nosuch");

    let dragon = refused(&[set(
        Ref::Slug {
            kind: "dragon".to_owned(),
            slug: "x".to_owned(),
        },
        "/tags",
        JsonValue::List(vec![]),
    )]);
    assert_eq!(dragon.code, OpCode::UnknownKind);
    assert_eq!(dragon.pointer, "/ops/0/what");
    assert_eq!(dragon.message, "unknown reference kind dragon");

    let missing = refused(&[set(Ref::Id(id(99)), "/tags", JsonValue::List(vec![]))]);
    assert_eq!(missing.code, OpCode::UnknownRef);
    assert_eq!(missing.message, "no object 00000000000000000000000033");

    // `<id(4)>` resolves.
    assert_eq!(
        compiled_ops(&[set(Ref::Id(id(4)), "/_note", text("x"))]),
        vec![EditCommand::SetValue {
            target: EditTarget::Object(id(4)),
            pointer: "/_note".to_owned(),
            value: b"\"x\"\n".to_vec(),
        }]
    );

    // A value reference leaf that is not a reference text is bad_value (B-F1).
    let nonsense = refused(&[set(c(), "/faction", text("nonsense"))]);
    assert_eq!(nonsense.code, OpCode::BadValue);
    assert_eq!(nonsense.pointer, "/ops/0/value");
    assert_eq!(
        nonsense.message,
        "expected a reference: @name, <kind>:<slug> or an id"
    );
    assert_eq!(
        nonsense.hint.as_deref(),
        Some("set with a reference such as @name, <kind>:<slug> or an id")
    );

    // Ambiguity: a second placement slugged `spawn`.
    let mut doc = open();
    doc.apply(EditCommand::PlaceInstance {
        area: id(3),
        placement: crpg_data::Placement {
            id: id(60),
            slug: "spawn".to_owned(),
            name: "fixture.spawn".to_owned(),
            note: None,
            prefab: id(4),
            transform: transform(0),
            overrides: BTreeMap::new(),
            tags: vec![],
        },
    })
    .expect("placement placed");
    let mut fresh = fresh_ids();
    let error =
        compile(&doc, &[set(spawn(), "/_note", text("x"))], &mut fresh).expect_err("must refuse");
    assert_eq!(error.code, OpCode::AmbiguousRef);
    assert_eq!(
        error.message,
        "2 objects of kind placement have short name spawn"
    );

    // Value references resolve to their ULID text.
    let mut doc = open();
    doc.apply(EditCommand::CreateDocument {
        path: sp("factions/f.json"),
        document: Document::Faction(Faction {
            id: id(51),
            slug: "f".to_owned(),
            name: "fixture.f".to_owned(),
            note: None,
            relations: vec![],
        }),
    })
    .expect("faction created");
    let mut fresh = fresh_ids();
    let op = set(c(), "/faction", text("faction:f"));
    let compiled = compile(&doc, &[op], &mut fresh).expect("compiles");
    assert_eq!(
        compiled.commands,
        vec![EditCommand::SetValue {
            target: EditTarget::Object(id(4)),
            pointer: "/faction".to_owned(),
            value: format!("\"{}\"\n", id(51)).into_bytes(),
        }]
    );

    let mut fresh = fresh_ids();
    let op = set(c(), "/faction", text("area:start"));
    let error = compile(&doc, &[op], &mut fresh).expect_err("must refuse");
    assert_eq!(error.code, OpCode::WrongRefKind);
    assert_eq!(error.pointer, "/ops/0/value");
    assert_eq!(
        error.message,
        "area:start is of kind area; expected faction"
    );
}

#[test]
fn protected_fields() {
    let error = refused(&[set(
        Ref::parse("campaign:campaign").unwrap(),
        "/engine",
        text(">=0.2.0"),
    )]);
    assert_eq!(error.code, OpCode::Protected);
    assert_eq!(error.pointer, "/ops/0/field");
    assert_eq!(error.message, "campaign.json/engine is protected");

    let error = refused(&[set(c(), "/id", text(&id(9).to_string()))]);
    assert_eq!(error.code, OpCode::Protected);
    assert_eq!(error.message, "ids never change");
}

#[test]
fn text_and_set_on_text_fields() {
    let op = Op::Text(TextOp {
        what: c(),
        field: None,
        locale: None,
        value: "Goblin".to_owned(),
    });
    assert_eq!(
        compiled_ops(&[op]),
        vec![EditCommand::SetValue {
            target: EditTarget::Document(sp("locale/en.json")),
            pointer: "/strings/fixture.creature".to_owned(),
            value: b"\"Goblin\"\n".to_vec(),
        }]
    );

    // Reading 12: `set` on a text field compiles exactly as `text`.
    assert_eq!(
        compiled_ops(&[set(c(), "/name", text("Goblin"))]),
        vec![EditCommand::SetValue {
            target: EditTarget::Document(sp("locale/en.json")),
            pointer: "/strings/fixture.creature".to_owned(),
            value: b"\"Goblin\"\n".to_vec(),
        }]
    );

    let op = Op::Text(TextOp {
        what: c(),
        field: None,
        locale: Some("fr".to_owned()),
        value: "Gobelin".to_owned(),
    });
    assert_eq!(
        compiled_ops(&[op]),
        vec![EditCommand::CreateDocument {
            path: sp("locale/fr.json"),
            document: Document::Locale(crpg_data::LocaleDocument {
                campaign: id(1),
                locale: "fr".to_owned(),
                strings: BTreeMap::from([("fixture.creature".to_owned(), "Gobelin".to_owned())]),
                note: None,
            }),
        }]
    );

    let error = refused(&[Op::Text(TextOp {
        what: c(),
        field: Some("/slug".to_owned()),
        locale: None,
        value: "x".to_owned(),
    })]);
    assert_eq!(error.code, OpCode::BadValue);
    assert_eq!(error.pointer, "/ops/0/field");
}

#[test]
fn add_and_remove() {
    let op = Op::Add(AddOp {
        what: c(),
        field: "/tags".to_owned(),
        value: text("guard"),
        index: None,
    });
    assert_eq!(
        compiled_ops(&[op]),
        vec![EditCommand::InsertValue {
            target: EditTarget::Object(id(4)),
            pointer: "/tags/-".to_owned(),
            value: b"\"guard\"\n".to_vec(),
        }]
    );

    let op = Op::Add(AddOp {
        what: c(),
        field: "/tags".to_owned(),
        value: text("guard"),
        index: Some(0),
    });
    assert_eq!(
        compiled_ops(&[op])[0],
        EditCommand::InsertValue {
            target: EditTarget::Object(id(4)),
            pointer: "/tags/0".to_owned(),
            value: b"\"guard\"\n".to_vec(),
        }
    );

    let op = Op::Remove(RemoveOp {
        what: c(),
        field: "/tags".to_owned(),
        value: Some(text("fixture")),
    });
    assert_eq!(
        compiled_ops(&[op]),
        vec![EditCommand::RemoveValue {
            target: EditTarget::Object(id(4)),
            pointer: "/tags/0".to_owned(),
        }]
    );

    let error = refused(&[Op::Remove(RemoveOp {
        what: c(),
        field: "/tags".to_owned(),
        value: Some(text("nope")),
    })]);
    assert_eq!(error.code, OpCode::BadValue);

    let op = Op::Remove(RemoveOp {
        what: c(),
        field: "/faction".to_owned(),
        value: None,
    });
    assert_eq!(
        compiled_ops(&[op]),
        vec![EditCommand::SetValue {
            target: EditTarget::Object(id(4)),
            pointer: "/faction".to_owned(),
            value: b"null\n".to_vec(),
        }]
    );

    let error = refused(&[Op::Remove(RemoveOp {
        what: c(),
        field: "/slug".to_owned(),
        value: None,
    })]);
    assert_eq!(error.code, OpCode::BadValue);
    assert_eq!(error.pointer, "/ops/0/field");
    assert_eq!(error.message, "/slug is required; set it instead");
    assert_eq!(
        error.hint.as_deref(),
        Some("set /slug to another value instead")
    );

    let error = refused(&[Op::Add(AddOp {
        what: c(),
        field: "/slug".to_owned(),
        value: text("x"),
        index: None,
    })]);
    assert_eq!(error.code, OpCode::BadValue);
    assert_eq!(error.message, "/slug is not a list");
}

#[test]
fn placement_fields() {
    // Override set: prefab stat, written to the placement's overrides.
    assert_eq!(
        compiled_ops(&[set(spawn(), "/stats/health", JsonValue::Integer(20))]),
        vec![EditCommand::SetValue {
            target: EditTarget::Object(id(5)),
            pointer: "/overrides/~1stats~1health".to_owned(),
            value: b"1310720\n".to_vec(),
        }]
    );

    // Override remove after the set: an apply, then the remove command.
    let mut doc = open();
    let mut fresh = fresh_ids();
    apply_ops(
        &mut doc,
        &[set(spawn(), "/stats/health", JsonValue::Integer(20))],
        &mut fresh,
    )
    .expect("applies");
    let mut fresh = fresh_ids();
    let op = Op::Remove(RemoveOp {
        what: spawn(),
        field: "/stats/health".to_owned(),
        value: None,
    });
    let compiled = compile(&doc, &[op], &mut fresh).expect("compiles");
    assert_eq!(
        compiled.commands,
        vec![EditCommand::RemoveValue {
            target: EditTarget::Object(id(5)),
            pointer: "/overrides/~1stats~1health".to_owned(),
        }]
    );

    // Removing an absent override is bad_value.
    let error = refused(&[Op::Remove(RemoveOp {
        what: spawn(),
        field: "/stats/health".to_owned(),
        value: None,
    })]);
    assert_eq!(error.code, OpCode::BadValue);
    assert_eq!(
        error.message,
        "placement spawn has no override at /stats/health"
    );

    // Own text field.
    assert_eq!(
        compiled_ops(&[set(spawn(), "/name", text("Hero"))]),
        vec![EditCommand::SetValue {
            target: EditTarget::Document(sp("locale/en.json")),
            pointer: "/strings/fixture.spawn".to_owned(),
            value: b"\"Hero\"\n".to_vec(),
        }]
    );

    // Own list field.
    assert_eq!(
        compiled_ops(&[set(spawn(), "/tags", JsonValue::List(vec![text("guard")]))])[0],
        EditCommand::SetValue {
            target: EditTarget::Object(id(5)),
            pointer: "/tags".to_owned(),
            value: b"[\n  \"guard\"\n]\n".to_vec(),
        }
    );

    let error = refused(&[set(spawn(), "/inventory/0", text(&id(4).to_string()))]);
    assert_eq!(error.code, OpCode::UnknownField);
    assert_eq!(
        error.message,
        "/inventory/0 is not a field a placement can override"
    );

    let error = refused(&[set(spawn(), "/overrides", JsonValue::Map(BTreeMap::new()))]);
    assert_eq!(error.code, OpCode::UnknownField);

    let error = refused(&[set(
        spawn(),
        "/stats",
        JsonValue::Map(BTreeMap::from([(
            "health".to_owned(),
            JsonValue::Integer(20),
        )])),
    )]);
    assert_eq!(error.code, OpCode::UnknownField);
    assert_eq!(
        error.message,
        "/stats is not a field a placement can override"
    );

    let error = refused(&[set(spawn(), "/id", text(&id(9).to_string()))]);
    assert_eq!(error.code, OpCode::Protected);
}

#[test]
fn edit_carries_the_refusal() {
    let mut doc = open();
    let before = snapshot(&doc);
    let mut fresh = fresh_ids();
    let error = apply_ops(
        &mut doc,
        &[set(c(), "/tags", JsonValue::Integer(5))],
        &mut fresh,
    )
    .expect_err("must refuse");
    assert_eq!(error.op, 0);
    assert_eq!(error.code, OpCode::Edit);
    assert_eq!(error.pointer, "/ops/0");
    match &error.edit {
        Some(EditError::Pointer { index, path, .. }) => {
            assert_eq!(*index, 0);
            assert_eq!(path, &sp("creatures/creature.json"));
        }
        other => panic!("expected a pointer refusal, got {other:?}"),
    }
    assert_eq!(
        error.message,
        error.edit.as_ref().expect("carried").to_string()
    );
    assert_unchanged(&before, &doc);
}

#[test]
fn too_large() {
    let ops: Vec<Op> = (0..1025)
        .map(|n| {
            Op::Text(TextOp {
                what: c(),
                field: None,
                locale: None,
                value: n.to_string(),
            })
        })
        .collect();
    let doc = open();
    let mut fresh = fresh_ids();
    let error = compile(&doc, &ops, &mut fresh).expect_err("must refuse");
    assert_eq!(error.op, 1024);
    assert_eq!(error.code, OpCode::TooLarge);
    assert_eq!(error.pointer, "/ops/1024");
    assert_eq!(
        error.hint.as_deref(),
        Some("split the list before operation 1024 and apply the parts as separate plans")
    );

    let ops: Vec<Op> = (0..1024)
        .map(|n| {
            Op::Text(TextOp {
                what: c(),
                field: None,
                locale: None,
                value: n.to_string(),
            })
        })
        .collect();
    let doc = open();
    let mut fresh = fresh_ids();
    let compiled = compile(&doc, &ops, &mut fresh).expect("compiles");
    assert_eq!(compiled.commands.len(), 1024);
}

#[test]
fn one_undo_step() {
    let ops = vec![
        Op::Text(TextOp {
            what: c(),
            field: None,
            locale: None,
            value: "A".to_owned(),
        }),
        set(c(), "/stats/health", JsonValue::Integer(3)),
        Op::Add(AddOp {
            what: c(),
            field: "/tags".to_owned(),
            value: text("b"),
            index: None,
        }),
    ];
    let mut doc = open();
    let before = doc.canonical_files().clone();
    let mut fresh = fresh_ids();
    let receipt = apply_ops(&mut doc, &ops, &mut fresh).expect("applies");
    assert_eq!(receipt.receipt.revision, 1);
    assert_eq!(doc.undo_depth(), 1);
    doc.undo().expect("undoes");
    assert_eq!(doc.canonical_files(), &before);

    let mut doc = open();
    let revision = doc.revision();
    let mut fresh = fresh_ids();
    let receipt = apply_ops(&mut doc, &[], &mut fresh).expect("empty applies");
    assert_eq!(receipt.receipt.changes, Vec::new());
    assert_eq!(doc.revision(), revision);
    assert_eq!(doc.undo_depth(), 0);
}

#[test]
fn diagnostic_hints() {
    use crpg_data::DiagnosticCode;
    let none = [
        DiagnosticCode::Io,
        DiagnosticCode::InvalidPackageId,
        DiagnosticCode::InvalidPath,
        DiagnosticCode::InvalidDigest,
        DiagnosticCode::Malformed,
        DiagnosticCode::UnsupportedSchema,
        DiagnosticCode::Layout,
        DiagnosticCode::EngineIncompatible,
        DiagnosticCode::DuplicateId,
        DiagnosticCode::PackageKindConflict,
        DiagnosticCode::CandidateConflict,
        DiagnosticCode::UnresolvedPackage,
        DiagnosticCode::InvalidLock,
        DiagnosticCode::AssetsLockMismatch,
        DiagnosticCode::ContentLimit,
    ];
    for code in none {
        assert_eq!(diagnostic_hint(code), None, "{code:?} has no hint");
    }
    let some = [
        (
            DiagnosticCode::DuplicateSlug,
            "rename one of them to a short name no other object of its kind uses",
        ),
        (
            DiagnosticCode::DanglingReference,
            "set the reference to an existing object, or create the object it names",
        ),
        (
            DiagnosticCode::WrongReferenceKind,
            "set the reference to an object of the kind the problem names",
        ),
        (
            DiagnosticCode::ForeignReference,
            "set the reference to a node of the same dialogue or graph",
        ),
        (
            DiagnosticCode::AggregateOwnerMismatch,
            "set the aggregate's area to the area whose directory holds it",
        ),
        (
            DiagnosticCode::GraphPortMismatch,
            "remove the edge, then add one with a port its node allows",
        ),
        (
            DiagnosticCode::DuplicateGraphPort,
            "remove one of the two edges",
        ),
        (
            DiagnosticCode::UnreachableNode,
            "connect a reachable node to it, or delete it",
        ),
        (
            DiagnosticCode::QuestNoCompletionPath,
            "connect a state to a terminal state, or set terminal on one",
        ),
        (
            DiagnosticCode::MissingAsset,
            "import the asset, or set the field to an imported asset",
        ),
        (
            DiagnosticCode::MissingLocaleKey,
            "text the field to give it words in this locale",
        ),
        (
            DiagnosticCode::ValueTypeMismatch,
            "set the default to a value of the declared type",
        ),
        (
            DiagnosticCode::UnknownStat,
            "set the ability's stat to one its rules list",
        ),
        (
            DiagnosticCode::MissingStat,
            "set the missing stat on the creature",
        ),
        (
            DiagnosticCode::InvalidStatValue,
            "set the stat to a value the problem allows",
        ),
        (
            DiagnosticCode::InvalidCost,
            "set the cost to at most the pool's maximum",
        ),
        (
            DiagnosticCode::UnknownPool,
            "set the pool to one of its rules' pools",
        ),
        (
            DiagnosticCode::RealTimeFieldsWithoutRoundTicks,
            "remove the real-time fields, or set round_ticks on the rules",
        ),
        (
            DiagnosticCode::UnknownKind,
            "remove the entry, or set its kind to one the schema defines",
        ),
        (
            DiagnosticCode::ReservedKind,
            "remove the entry until its data family exists",
        ),
        (
            DiagnosticCode::DuplicateBinding,
            "remove the second binding",
        ),
        (
            DiagnosticCode::UnknownOutcome,
            "set the label to an outcome the rules produce",
        ),
        (
            DiagnosticCode::UnknownTag,
            "set the tag to one an ability or item carries",
        ),
        (
            DiagnosticCode::UnknownGroup,
            "set the group to one a stat uses",
        ),
        (
            DiagnosticCode::UnknownVariant,
            "set the label to a variant the stat declares",
        ),
        (
            DiagnosticCode::FormatMismatch,
            "set a format that suits the stat's kind",
        ),
        (
            DiagnosticCode::RangeWithoutMovement,
            "remove the range, or set movement on the rules",
        ),
        (
            DiagnosticCode::UnknownOverrideField,
            "remove the override, or set the field on the placement itself",
        ),
        (
            DiagnosticCode::OverrideTypeMismatch,
            "set the override again with a value of the field's type",
        ),
        (
            DiagnosticCode::QuestMoveNotAllowed,
            "connect the two quest states, or set the action to a state the quest can move to",
        ),
        (
            DiagnosticCode::InvalidActionCall,
            "set the call's quest and state to object ids, as quest.set and quest.is declare",
        ),
        (
            DiagnosticCode::SeatNotCreature,
            "set the slot's placement to a placed creature",
        ),
        (
            DiagnosticCode::MissingSeatPlan,
            "set players on the campaign to the slots and the creatures each controls",
        ),
        (
            DiagnosticCode::ImplicitSeatPlan,
            "set players on the campaign to choose what each player controls",
        ),
        (
            DiagnosticCode::UnsupportedTrigger,
            "set the page's trigger to a death or a quest-state change",
        ),
        (
            DiagnosticCode::MissingSubject,
            "set the page's subject: the creature or quest it is about",
        ),
        (
            DiagnosticCode::UnsupportedNode,
            "remove the step, or replace it with an action, check or wait",
        ),
        (
            DiagnosticCode::UnknownAction,
            "set the call to an action the engine or a declared package provides",
        ),
        (
            DiagnosticCode::MixedAreaEncounter,
            "move every participant into one area, or remove the others",
        ),
        (
            DiagnosticCode::SeveralStartEncounters,
            "set an engage trigger on every entry-area encounter but the one that opens the game",
        ),
        (
            DiagnosticCode::NotExecuted,
            "remove the value, or keep it for a later engine version",
        ),
        (
            DiagnosticCode::DuplicateNamespace,
            "set the namespace of one of the two documents to another name",
        ),
        (
            DiagnosticCode::DuplicateRelation,
            "remove one of the two relations to the same faction",
        ),
        (
            DiagnosticCode::UnsupportedVariableScope,
            "set the variable's scope to campaign or area, or remove the argument that names it",
        ),
        (
            DiagnosticCode::MisplacedEffect,
            "set the effect's lifetime to suit where it is used, or name another effect",
        ),
        (
            DiagnosticCode::UnknownDamageRoute,
            "set the entry's route to a damage route the ruleset declares, or remove it so damage lands on health",
        ),
    ];
    for (code, expected) in some {
        let hint = diagnostic_hint(code).expect("has a hint");
        assert_eq!(
            hint, expected,
            "{code:?} hint must be the Errors table text"
        );
        assert!(
            OP_NAMES
                .iter()
                .any(|op| hint.starts_with(&format!("{op} "))),
            "hint {hint:?} must begin with an operation word"
        );
    }
}

#[test]
fn one_of_walks_the_matching_branch() {
    // The fixture's graph node body is `{"kind":"wait","ticks":1}`: the field
    // walk must select the `wait` branch, not the first (`condition`) branch.
    assert_eq!(
        compiled_ops(&[set(graph(), "/nodes/0/body/ticks", JsonValue::Integer(5))]),
        vec![EditCommand::SetValue {
            target: EditTarget::Object(id(6)),
            pointer: "/nodes/0/body/ticks".to_owned(),
            value: b"5\n".to_vec(),
        }]
    );

    // Setting the whole body re-resolves the `oneOf` against the written
    // value's own consts, so a kind different from the stored one converts.
    let value = JsonValue::Map(BTreeMap::from([
        ("kind".to_owned(), JsonValue::Text("condition".to_owned())),
        ("expr".to_owned(), JsonValue::Text("1".to_owned())),
    ]));
    assert_eq!(
        compiled_ops(&[set(graph(), "/nodes/0/body", value)]),
        vec![EditCommand::SetValue {
            target: EditTarget::Object(id(6)),
            pointer: "/nodes/0/body".to_owned(),
            value: b"{\n  \"expr\": \"1\",\n  \"kind\": \"condition\"\n}\n".to_vec(),
        }]
    );
}

#[test]
fn placement_remove_value() {
    // An own list field with a value removes the first equal member.
    let mut doc = open();
    let mut fresh = fresh_ids();
    apply_ops(
        &mut doc,
        &[set(
            spawn(),
            "/tags",
            JsonValue::List(vec![text("a"), text("b"), text("a")]),
        )],
        &mut fresh,
    )
    .expect("sets tags");
    let mut fresh = fresh_ids();
    let op = Op::Remove(RemoveOp {
        what: spawn(),
        field: "/tags".to_owned(),
        value: Some(text("a")),
    });
    let compiled = compile(&doc, &[op], &mut fresh).expect("compiles");
    assert_eq!(
        compiled.commands,
        vec![EditCommand::RemoveValue {
            target: EditTarget::Object(id(5)),
            pointer: "/tags/0".to_owned(),
        }]
    );

    // A non-list own field with a value is bad_value "<field> is not a list".
    let error = refused(&[Op::Remove(RemoveOp {
        what: spawn(),
        field: "/name".to_owned(),
        value: Some(text("x")),
    })]);
    assert_eq!(error.code, OpCode::BadValue);
    assert_eq!(error.pointer, "/ops/0/field");
    assert_eq!(error.message, "/name is not a list");
}

#[test]
fn out_of_range_decimals_do_not_panic() {
    let error = refused(&[set(
        c(),
        "/stats/health",
        text("999999999999999999999999999999999999999"),
    )]);
    assert_eq!(error.code, OpCode::BadValue);
    assert_eq!(
        error.message,
        "999999999999999999999999999999999999999 is outside -32768 to 32767.9999847412109375"
    );
}

#[test]
fn protected_fields_on_add_and_remove() {
    let campaign = Ref::parse("campaign:campaign").expect("a campaign reference");

    let error = refused(&[Op::Add(AddOp {
        what: campaign.clone(),
        field: "/requires".to_owned(),
        value: text("x"),
        index: None,
    })]);
    assert_eq!(error.code, OpCode::Protected);
    assert_eq!(error.pointer, "/ops/0/field");
    assert_eq!(error.message, "campaign.json/requires is protected");

    let error = refused(&[Op::Remove(RemoveOp {
        what: campaign.clone(),
        field: "/requires/0".to_owned(),
        value: None,
    })]);
    assert_eq!(error.code, OpCode::Protected);
    assert_eq!(error.message, "campaign.json/requires is protected");

    let error = refused(&[Op::Remove(RemoveOp {
        what: c(),
        field: "/id".to_owned(),
        value: None,
    })]);
    assert_eq!(error.code, OpCode::Protected);
    assert_eq!(error.message, "ids never change");
}

#[test]
fn generated_keys_follow_reading_14() {
    // A dialogue node with an empty text key generates dialogue_node.<slug>.<n>.
    let mut doc = open();
    doc.apply(EditCommand::CreateDocument {
        path: sp("dialogue/talk.json"),
        document: Document::Dialogue(Dialogue {
            id: id(50),
            slug: "talk".to_owned(),
            name: "fixture.talk".to_owned(),
            note: None,
            entry: id(51),
            nodes: vec![DialogueNode {
                id: id(51),
                body: DialogueBody::NpcLine {
                    speaker: id(4),
                    text_key: String::new(),
                    conditions: vec![],
                    on_enter: vec![],
                    next: None,
                },
            }],
        }),
    })
    .expect("dialogue created");
    let mut fresh = fresh_ids();
    let op = Op::Text(TextOp {
        what: Ref::Id(id(51)),
        field: Some("/body/text_key".to_owned()),
        locale: None,
        value: "Hello".to_owned(),
    });
    let compiled = compile(&doc, &[op], &mut fresh).expect("compiles");
    assert_eq!(
        compiled.commands,
        vec![
            EditCommand::SetValue {
                target: EditTarget::Object(id(51)),
                pointer: "/body/text_key".to_owned(),
                value: b"\"dialogue_node.talk.1\"\n".to_vec(),
            },
            EditCommand::SetValue {
                target: EditTarget::Document(sp("locale/en.json")),
                pointer: "/strings/dialogue_node.talk.1".to_owned(),
                value: b"\"Hello\"\n".to_vec(),
            },
        ]
    );

    // A quest state with an empty name key generates quest_state.<slug>.<n>.
    let mut doc = open();
    doc.apply(EditCommand::CreateDocument {
        path: sp("quests/main.json"),
        document: Document::Quest(Quest {
            id: id(50),
            slug: "main".to_owned(),
            name: "fixture.main".to_owned(),
            note: None,
            entry: id(51),
            states: vec![QuestState {
                id: id(51),
                name: String::new(),
                terminal: false,
                on_enter: vec![],
                transitions: vec![],
            }],
        }),
    })
    .expect("quest created");
    let mut fresh = fresh_ids();
    let op = Op::Text(TextOp {
        what: Ref::Id(id(51)),
        field: None,
        locale: None,
        value: "Started".to_owned(),
    });
    let compiled = compile(&doc, &[op], &mut fresh).expect("compiles");
    assert_eq!(
        compiled.commands,
        vec![
            EditCommand::SetValue {
                target: EditTarget::Object(id(51)),
                pointer: "/name".to_owned(),
                value: b"\"quest_state.main.1\"\n".to_vec(),
            },
            EditCommand::SetValue {
                target: EditTarget::Document(sp("locale/en.json")),
                pointer: "/strings/quest_state.main.1".to_owned(),
                value: b"\"Started\"\n".to_vec(),
            },
        ]
    );
}
