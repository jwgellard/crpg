//! T103c `tests/plan_codec.rs`: the `crpg.plan/1` codec for `set`, `add`,
//! `remove` and `text` — plan errors, bare fractions, refused numbers and the
//! round trip.

mod support;

use crpg_data::JsonValue;
use crpg_edit::{
    apply_ops, compile, parse_plan, write_plan, AddOp, ConnectOp, CreateOp, DeleteOp, ImportOp,
    MoveOp, OnOp, Op, OpCode, PageCall, PageStep, PageTrigger, PlaceOp, Ref, RemoveOp, RenameOp,
    SetOp, StartOp, TextOp,
};
use support::*;

/// `creature:creature`.
fn c() -> Ref {
    Ref::parse("creature:creature").expect("a creature reference")
}

/// The 102-byte plan prefix ending at the `set` value.
const PRE: &[u8] = br#"{"schema":"crpg.plan/1","ops":[{"op":"set","what":"creature:creature","field":"/stats/health","value":"#;

/// A plan whose `set` value is `value` (bare, so write it unquoted for a fraction).
fn plan_with(value: &str) -> Vec<u8> {
    [PRE, value.as_bytes(), b"}]}"].concat()
}

fn parse_err(bytes: &[u8]) -> crpg_edit::OpError {
    parse_plan(bytes).expect_err("must refuse")
}

/// Applies a plan that parses but whose apply fails, asserting the document is
/// unchanged.
fn apply_err(bytes: &[u8]) -> crpg_edit::OpError {
    let ops = parse_plan(bytes).expect("plan parses");
    let mut doc = open();
    let before = snapshot(&doc);
    let mut fresh = fresh();
    let error = apply_ops(&mut doc, &ops, &mut fresh).expect_err("must refuse");
    assert_unchanged(&before, &doc);
    error
}

fn fresh() -> impl Iterator<Item = crpg_core::Ulid> {
    (100_u128..).map(id)
}

#[test]
fn plan_errors() {
    let error = parse_err(b"[]");
    assert_eq!(error.code, OpCode::BadPlan);
    assert_eq!(error.pointer, "");
    assert_eq!(error.message, "a plan is one JSON object");

    let error = parse_err(br#"{"schema":"crpg.plan/2","ops":[]}"#);
    assert_eq!(error.code, OpCode::BadPlan);
    assert_eq!(error.pointer, "/schema");
    assert_eq!(error.message, "expected schema crpg.plan/1");

    let error = parse_err(br#"{"schema":"crpg.plan/1"}"#);
    assert_eq!(error.code, OpCode::BadPlan);
    assert_eq!(error.pointer, "/ops");
    assert_eq!(error.message, "ops must be a list");

    let error = parse_err(br#"{"schema":"crpg.plan/1","ops":[],"x":1}"#);
    assert_eq!(error.code, OpCode::BadPlan);
    assert_eq!(error.pointer, "/x");
    assert_eq!(error.message, "a plan has no member x");

    let error = parse_err(br#"{"schema":"crpg.plan/1","ops":[5]}"#);
    assert_eq!(error.code, OpCode::BadPlan);
    assert_eq!(error.pointer, "/ops/0");
    assert_eq!(error.message, "operation 0 is not an object");

    let error = parse_err(br#"{"schema":"crpg.plan/1","ops":[{"what":"x"}]}"#);
    assert_eq!(error.code, OpCode::BadPlan);
    assert_eq!(error.pointer, "/ops/0/op");
    assert_eq!(error.message, "operation 0 has no op");

    let error = parse_err(br#"{"schema":"crpg.plan/1","ops":[{"op":"teleport"}]}"#);
    assert_eq!(error.code, OpCode::UnknownOp);
    assert_eq!(error.pointer, "/ops/0/op");
    assert_eq!(error.message, "unknown operation teleport");

    let error = parse_err(
        br#"{"schema":"crpg.plan/1","ops":[{"op":"set","what":"creature:creature","field":"/tags","vale":[]}]}"#,
    );
    assert_eq!(error.code, OpCode::UnknownField);
    assert_eq!(error.pointer, "/ops/0/vale");

    let error = parse_err(
        br#"{"schema":"crpg.plan/1","ops":[{"op":"set","what":"creature:creature","field":"/tags"}]}"#,
    );
    assert_eq!(error.code, OpCode::BadValue);
    assert_eq!(error.pointer, "/ops/0/value");
    assert_eq!(error.message, "set needs value");

    let error = parse_err(
        br#"{"schema":"crpg.plan/1","ops":[{"op":"set","what":4,"field":"/tags","value":"x"}]}"#,
    );
    assert_eq!(error.code, OpCode::BadValue);
    assert_eq!(error.pointer, "/ops/0/what");

    let error = parse_err(
        br#"{"schema":"crpg.plan/1","ops":[{"op":"add","what":"creature:creature","field":"/tags","value":"x","index":1.5}]}"#,
    );
    assert_eq!(error.code, OpCode::BadValue);
    assert_eq!(error.pointer, "/ops/0/index");

    // A `what` that is a string but not a reference.
    let error = parse_err(
        br#"{"schema":"crpg.plan/1","ops":[{"op":"set","what":"nonsense","field":"/tags","value":[]}]}"#,
    );
    assert_eq!(error.code, OpCode::BadValue);
    assert_eq!(error.pointer, "/ops/0/what");
    assert_eq!(
        error.message,
        "expected a reference: @name, <kind>:<slug> or an id"
    );

    assert_eq!(
        parse_plan(br#"{"schema":"crpg.plan/1","ops":[]}"#).unwrap(),
        Vec::new()
    );
}

#[test]
fn bare_fractions() {
    let bare = plan_with("1.5");
    let quoted = plan_with("\"1.5\"");
    let bare_ops = parse_plan(&bare).expect("parses");
    let quoted_ops = parse_plan(&quoted).expect("parses");
    assert_eq!(bare_ops, quoted_ops);
    assert_eq!(
        write_plan(&bare_ops).unwrap(),
        write_plan(&quoted_ops).unwrap()
    );
    let written = String::from_utf8(write_plan(&bare_ops).unwrap()).expect("utf-8");
    assert!(written.contains("\"value\": \"1.5\""), "{written}");

    for (bare_value, quoted_value, raw) in [
        ("1.5", "\"1.5\"", b"98304\n".to_vec()),
        ("-0.25", "\"-0.25\"", b"-16384\n".to_vec()),
        ("10.0", "\"10.0\"", b"655360\n".to_vec()),
        ("0.0", "\"0.0\"", b"0\n".to_vec()),
    ] {
        let bare_ops = parse_plan(&plan_with(bare_value)).expect("parses");
        let quoted_ops = parse_plan(&plan_with(quoted_value)).expect("parses");
        assert_eq!(bare_ops, quoted_ops);
        let doc = open();
        let mut fresh = fresh();
        let compiled = compile(&doc, &bare_ops, &mut fresh).expect("compiles");
        assert_eq!(
            compiled.commands,
            vec![crpg_edit::EditCommand::SetValue {
                target: crpg_edit::EditTarget::Object(id(4)),
                pointer: "/stats/health".to_owned(),
                value: raw,
            }]
        );
    }

    // A bare fraction at a non-fixed leaf is the quoted string.
    let add_bare = br#"{"schema":"crpg.plan/1","ops":[{"op":"add","what":"creature:creature","field":"/tags","value":1.5}]}"#;
    let add_quoted = br#"{"schema":"crpg.plan/1","ops":[{"op":"add","what":"creature:creature","field":"/tags","value":"1.5"}]}"#;
    let bare_ops = parse_plan(add_bare).expect("parses");
    let quoted_ops = parse_plan(add_quoted).expect("parses");
    assert_eq!(bare_ops, quoted_ops);
    let doc = open();
    let mut fresh = fresh();
    let compiled = compile(&doc, &bare_ops, &mut fresh).expect("compiles");
    assert_eq!(
        compiled.commands,
        vec![crpg_edit::EditCommand::InsertValue {
            target: crpg_edit::EditTarget::Object(id(4)),
            pointer: "/tags/-".to_owned(),
            value: b"\"1.5\"\n".to_vec(),
        }]
    );
}

#[test]
fn refused_numbers() {
    for (value, message) in [
        ("1e3", "number with an exponent at byte 102"),
        ("1.5e2", "number with an exponent at byte 102"),
        ("-0", "negative zero at byte 102"),
        ("-0.0", "negative zero at byte 102"),
        ("01.5", "invalid number at byte 102"),
        ("1.", "invalid number at byte 102"),
        (".5", "expected a value at byte 102"),
        ("18446744073709551616", "integer out of range at byte 102"),
    ] {
        let error = parse_err(&plan_with(value));
        assert_eq!(error.code, OpCode::BadPlan);
        assert_eq!(error.pointer, "");
        assert_eq!(
            error.message,
            format!("invalid plan JSON: malformed document: {message}")
        );
    }

    // Refused by C6 instead: the plan parses, apply_ops fails.
    let error = apply_err(&plan_with("0.12345678901234567"));
    assert_eq!(error.op, 0);
    assert_eq!(error.code, OpCode::BadUnit);
    assert_eq!(error.pointer, "/ops/0/value");
    assert_eq!(
        error.message,
        "0.12345678901234567 is not exact in 16 fractional bits"
    );
    assert_eq!(
        error.hint.as_deref(),
        Some("set with 0.123443603515625 or 0.1234588623046875 instead")
    );

    let error = apply_err(&plan_with("1.1234567890123456789012345678901"));
    assert_eq!(error.code, OpCode::BadValue);
    assert_eq!(
        error.message,
        "1.1234567890123456789012345678901 is not a decimal number"
    );

    let error = apply_err(&plan_with("40000.5"));
    assert_eq!(error.code, OpCode::BadValue);
    assert_eq!(
        error.message,
        "40000.5 is outside -32768 to 32767.9999847412109375"
    );

    // B-U1's trailing-zero drop: 17 fraction digits, the 17th zero, exact.
    for value in ["1.50000000000000000", "\"1.50000000000000000\""] {
        let ops = parse_plan(&plan_with(value)).expect("parses");
        let doc = open();
        let mut fresh = fresh();
        let compiled = compile(&doc, &ops, &mut fresh).expect("compiles");
        assert_eq!(
            compiled.commands,
            vec![crpg_edit::EditCommand::SetValue {
                target: crpg_edit::EditTarget::Object(id(4)),
                pointer: "/stats/health".to_owned(),
                value: b"98304\n".to_vec(),
            }]
        );
    }

    let error = apply_err(&plan_with("1.5000000000000000000000000000000"));
    assert_eq!(error.code, OpCode::BadValue);
    assert_eq!(
        error.message,
        "1.5000000000000000000000000000000 is not a decimal number"
    );

    // An exponent inside a decimal triple is a plan refusal.
    let move_plan = br#"{"schema":"crpg.plan/1","ops":[{"op":"move","what":"placement:spawn","at":[1,1e3,0]}]}"#;
    let error = parse_err(move_plan);
    assert_eq!(error.code, OpCode::BadPlan);
    assert_eq!(error.pointer, "");
    assert_eq!(
        error.message,
        "invalid plan JSON: malformed document: number with an exponent at byte 77"
    );

    // The one asymmetry: the quoted "-0.0" is accepted as zero.
    let ops = parse_plan(&plan_with("\"-0.0\"")).expect("parses");
    let doc = open();
    let mut fresh = fresh();
    let compiled = compile(&doc, &ops, &mut fresh).expect("compiles");
    assert_eq!(
        compiled.commands,
        vec![crpg_edit::EditCommand::SetValue {
            target: crpg_edit::EditTarget::Object(id(4)),
            pointer: "/stats/health".to_owned(),
            value: b"0\n".to_vec(),
        }]
    );
}

#[test]
fn round_trip() {
    let ops = vec![
        Op::Set(SetOp {
            what: c(),
            field: "/stats/health".to_owned(),
            value: JsonValue::Text("3".to_owned()),
        }),
        Op::Add(AddOp {
            what: c(),
            field: "/tags".to_owned(),
            value: JsonValue::Text("guard".to_owned()),
            index: Some(0),
        }),
        Op::Remove(RemoveOp {
            what: c(),
            field: "/tags".to_owned(),
            value: Some(JsonValue::Text("x".to_owned())),
        }),
        Op::Text(TextOp {
            what: c(),
            field: None,
            locale: Some("fr".to_owned()),
            value: "hi".to_owned(),
        }),
    ];
    assert_eq!(parse_plan(&write_plan(&ops).unwrap()).unwrap(), ops);

    // A typed `Set` holding `Decimal("3")` writes `"3"` and reads back `Text("3")`.
    let decimal = Op::Set(SetOp {
        what: c(),
        field: "/stats/health".to_owned(),
        value: JsonValue::Decimal("3".to_owned()),
    });
    let read = parse_plan(&write_plan(&[decimal]).unwrap()).unwrap();
    assert_eq!(
        read,
        vec![Op::Set(SetOp {
            what: c(),
            field: "/stats/health".to_owned(),
            value: JsonValue::Text("3".to_owned()),
        })]
    );

    // `Decimal("1.5")` reads back `Text("1.5")`.
    let decimal = Op::Set(SetOp {
        what: c(),
        field: "/stats/health".to_owned(),
        value: JsonValue::Decimal("1.5".to_owned()),
    });
    let read = parse_plan(&write_plan(&[decimal]).unwrap()).unwrap();
    assert_eq!(
        read[0],
        Op::Set(SetOp {
            what: c(),
            field: "/stats/health".to_owned(),
            value: JsonValue::Text("1.5".to_owned()),
        })
    );

    // An `Add` holding a list that contains a `Decimal` reads back as `Text`.
    let add = Op::Add(AddOp {
        what: c(),
        field: "/tags".to_owned(),
        value: JsonValue::List(vec![JsonValue::Decimal("1.5".to_owned())]),
        index: None,
    });
    let read = parse_plan(&write_plan(&[add]).unwrap()).unwrap();
    assert_eq!(
        read[0],
        Op::Add(AddOp {
            what: c(),
            field: "/tags".to_owned(),
            value: JsonValue::List(vec![JsonValue::Text("1.5".to_owned())]),
            index: None,
        })
    );

    // A value read from the bare `1.5` is written as `"1.5"` and reads back equal.
    let ops = parse_plan(&plan_with("1.5")).unwrap();
    assert_eq!(parse_plan(&write_plan(&ops).unwrap()).unwrap(), ops);
}

/// A plan holding exactly one op object.
fn one_op(op: &str) -> Vec<u8> {
    format!(r#"{{"schema":"crpg.plan/1","ops":[{op}]}}"#).into_bytes()
}

#[test]
fn round_trip_object_operations() {
    let digest = crpg_data::Digest::from_bytes([7; 32]);
    let ops = vec![
        Op::Rename(RenameOp {
            what: c(),
            slug: Some("goblin".to_owned()),
            name: Some("Goblin".to_owned()),
        }),
        Op::Rename(RenameOp {
            what: Ref::Handle("g".to_owned()),
            slug: None,
            name: Some("Goblin".to_owned()),
        }),
        Op::Delete(DeleteOp {
            what: Some(Ref::Id(id(6))),
            asset: None,
            detach: false,
        }),
        Op::Delete(DeleteOp {
            what: Some(c()),
            asset: None,
            detach: true,
        }),
        Op::Delete(DeleteOp {
            what: None,
            asset: Some("assets/models/goblin.glb".to_owned()),
            detach: true,
        }),
        Op::Import(ImportOp {
            file: "art/goblin.glb".to_owned(),
            name: "goblin".to_owned(),
            class: "model".to_owned(),
            digest: Some(digest),
        }),
        Op::Import(ImportOp {
            file: "art/goblin.glb".to_owned(),
            name: "goblin".to_owned(),
            class: "model".to_owned(),
            digest: None,
        }),
    ];
    let bytes = write_plan(&ops).unwrap();
    assert_eq!(parse_plan(&bytes).unwrap(), ops);

    // Only the present members are written: `detach: false` and a `None`
    // digest are omitted, and the digest is 64 lowercase hex digits.
    let text = String::from_utf8(bytes).unwrap();
    assert_eq!(text.matches("\"detach\"").count(), 2);
    assert_eq!(text.matches("\"digest\"").count(), 1);
    assert!(text.contains(
        "\"digest\": \"0707070707070707070707070707070707070707070707070707070707070707\""
    ));
}

#[test]
fn object_operation_members() {
    // Missing required members: `<op> needs <member>` at the member.
    for (plan, member, message) in [
        (
            r#"{"op":"rename","slug":"x"}"#,
            "what",
            Some("rename needs what"),
        ),
        (
            r#"{"op":"import","as":"g","class":"model"}"#,
            "file",
            Some("import needs file"),
        ),
        (
            r#"{"op":"import","file":"a.glb","class":"model"}"#,
            "as",
            Some("import needs as"),
        ),
        (
            r#"{"op":"import","file":"a.glb","as":"g"}"#,
            "class",
            Some("import needs class"),
        ),
    ] {
        let error = parse_err(&one_op(plan));
        assert_eq!(error.code, OpCode::BadValue, "{plan}");
        assert_eq!(error.pointer, format!("/ops/0/{member}"), "{plan}");
        if let Some(message) = message {
            assert_eq!(error.message, message, "{plan}");
        }
    }

    // Unknown members are `unknown_field` at the member.
    for (plan, member) in [
        (
            r#"{"op":"rename","what":"creature:creature","slugg":"x"}"#,
            "slugg",
        ),
        (
            r#"{"op":"delete","what":"creature:creature","force":true}"#,
            "force",
        ),
        (
            r#"{"op":"import","file":"a.glb","as":"g","class":"model","path":"x"}"#,
            "path",
        ),
    ] {
        let error = parse_err(&one_op(plan));
        assert_eq!(error.code, OpCode::UnknownField, "{plan}");
        assert_eq!(error.pointer, format!("/ops/0/{member}"), "{plan}");
    }

    // `delete` takes exactly one of `what` and `asset`; `detach` is a bool.
    let error = parse_err(&one_op(r#"{"op":"delete"}"#));
    assert_eq!(error.code, OpCode::BadValue);
    assert_eq!(error.pointer, "/ops/0/what");
    let error = parse_err(&one_op(
        r#"{"op":"delete","what":"creature:creature","asset":"assets/x.glb"}"#,
    ));
    assert_eq!(error.code, OpCode::BadValue);
    assert_eq!(error.pointer, "/ops/0/asset");
    let error = parse_err(&one_op(
        r#"{"op":"delete","what":"creature:creature","detach":1}"#,
    ));
    assert_eq!(error.code, OpCode::BadValue);
    assert_eq!(error.pointer, "/ops/0/detach");

    // `digest` is 64 lowercase hex digits.
    for digest in [
        r#""07""#,
        r#""0707070707070707070707070707070707070707070707070707070707070707AB""#,
        r#""0707070707070707070707070707070707070707070707070707070707070A07""#,
        "7",
    ] {
        let plan = format!(
            r#"{{"op":"import","file":"a.glb","as":"g","class":"model","digest":{digest}}}"#
        );
        let error = parse_err(&one_op(&plan));
        assert_eq!(error.code, OpCode::BadValue, "{digest}");
        assert_eq!(error.pointer, "/ops/0/digest", "{digest}");
    }

    // A `what` that is not a reference.
    let error = parse_err(&one_op(r#"{"op":"delete","what":"nonsense"}"#));
    assert_eq!(error.code, OpCode::BadValue);
    assert_eq!(error.pointer, "/ops/0/what");
}

fn triple(a: &str, b: &str, c: &str) -> [String; 3] {
    [a.to_owned(), b.to_owned(), c.to_owned()]
}

/// A `create` of `kind` with every other member empty.
fn create(kind: &str) -> CreateOp {
    CreateOp {
        kind: kind.to_owned(),
        handle: None,
        slug: None,
        name: None,
        parent: None,
        set: std::collections::BTreeMap::new(),
        rules: None,
        from: None,
        with: Vec::new(),
        speaker: None,
        text: None,
        after: None,
        next: None,
        style: None,
        terminal: None,
        value_type: None,
        value: None,
    }
}

#[test]
fn round_trip_world_operations() {
    let mut full = create("encounter");
    full.handle = Some("fight".to_owned());
    full.slug = Some("fight".to_owned());
    full.name = Some("Fight".to_owned());
    full.parent = Some(Ref::Handle("p".to_owned()));
    full.set
        .insert("/stats/health".to_owned(), JsonValue::Text("6".to_owned()));
    full.rules = Some(Ref::parse("ruleset:minimal-d6").unwrap());
    full.from = Some(Ref::parse("ruleset:minimal-d6").unwrap());
    full.with = vec![Ref::parse("placement:spawn").unwrap(), Ref::Id(id(5))];
    full.speaker = Some(Ref::parse("@s").unwrap());
    full.text = Some("Hello".to_owned());
    full.after = Some(Ref::parse("@a").unwrap());
    full.next = Some(Ref::parse("@n").unwrap());
    full.style = Some("offered".to_owned());
    full.terminal = Some(false);
    full.value_type = Some("integer".to_owned());
    full.value = Some(JsonValue::Integer(0));
    let mut variable = create("variable");
    variable.slug = Some("gold".to_owned());
    variable.value_type = Some("integer".to_owned());
    variable.value = Some(JsonValue::Integer(7));
    let ops = vec![
        Op::Create(create("world")),
        Op::Create(full),
        Op::Create(variable),
        Op::Place(PlaceOp {
            what: c(),
            area: Ref::parse("area:start").unwrap(),
            at: triple("1", "0", "03"),
            rotation: Some(triple("90", "0", "-0.5")),
            scale: Some(triple("1", "1", "1")),
            handle: Some("spot".to_owned()),
            slug: Some("spot".to_owned()),
            name: Some("Spot".to_owned()),
            tags: vec!["guard".to_owned()],
        }),
        Op::Move(MoveOp {
            what: Ref::parse("@spot").unwrap(),
            at: Some(triple("3", "0", "0")),
            rotation: None,
            scale: Some(triple("2", "2", "2")),
        }),
        Op::Start(StartOp {
            what: Ref::parse("@spot").unwrap(),
        }),
        Op::Connect(ConnectOp {
            from: Ref::parse("@q.completed").unwrap(),
            to: Ref::parse("@s").unwrap(),
        }),
    ];
    let bytes = write_plan(&ops).unwrap();
    assert_eq!(parse_plan(&bytes).unwrap(), ops);

    // A decimal triple member: `"03"` stays the string, `"3"` is written as 3,
    // and a fraction is always the quoted form.
    let text = String::from_utf8(bytes).unwrap();
    assert!(text.contains("\"03\""), "{text}");
    assert!(text.contains("\"-0.5\""), "{text}");
    let move_plan = write_plan(&[Op::Move(MoveOp {
        what: c(),
        at: Some(triple("3", "1.5", "0")),
        rotation: None,
        scale: None,
    })])
    .unwrap();
    let move_text = String::from_utf8(move_plan).unwrap();
    assert_eq!(
        move_text,
        "{\n  \"ops\": [\n    {\n      \"at\": [\n        3,\n        \"1.5\",\n        0\n      ],\n      \"op\": \"move\",\n      \"what\": \"creature:creature\"\n    }\n  ],\n  \"schema\": \"crpg.plan/1\"\n}\n"
    );

    // Empty lists and maps, `None` members and unset flags are omitted.
    let bare = write_plan(&[Op::Create(create("creature"))]).unwrap();
    let bare = String::from_utf8(bare).unwrap();
    assert_eq!(
        bare,
        "{\n  \"ops\": [\n    {\n      \"kind\": \"creature\",\n      \"op\": \"create\"\n    }\n  ],\n  \"schema\": \"crpg.plan/1\"\n}\n"
    );

    // A `Decimal` inside a `create` value reads back as `Text` (B-P2).
    let mut decimal = create("creature");
    decimal.set.insert(
        "/stats/health".to_owned(),
        JsonValue::Decimal("1.5".to_owned()),
    );
    decimal.value = Some(JsonValue::List(vec![JsonValue::Decimal("2.5".to_owned())]));
    let read = parse_plan(&write_plan(&[Op::Create(decimal)]).unwrap()).unwrap();
    let Op::Create(read) = &read[0] else {
        panic!("a create");
    };
    assert_eq!(read.set["/stats/health"], JsonValue::Text("1.5".to_owned()));
    assert_eq!(
        read.value,
        Some(JsonValue::List(vec![JsonValue::Text("2.5".to_owned())]))
    );
}

#[test]
fn bare_fraction_in_a_triple() {
    // Q1: `2.5` and `"2.5"` give equal `Op`s.
    let quoted = parse_plan(&one_op(
        r#"{"op":"place","what":"creature:creature","area":"area:start","at":[1,0,"2.5"]}"#,
    ))
    .unwrap();
    let bare = parse_plan(&one_op(
        r#"{"op":"place","what":"creature:creature","area":"area:start","at":[1,0,2.5]}"#,
    ))
    .unwrap();
    assert_eq!(quoted, bare);
    let Op::Place(place) = &bare[0] else {
        panic!("a place");
    };
    assert_eq!(place.at, triple("1", "0", "2.5"));
    // Both write the quoted form.
    assert_eq!(write_plan(&quoted).unwrap(), write_plan(&bare).unwrap());

    // An exponent in a triple is `bad_plan`, at the number's byte.
    const PRE2: &[u8] =
        br#"{"schema":"crpg.plan/1","ops":[{"op":"move","what":"placement:spawn","at":["#;
    assert_eq!(PRE2.len(), 75);
    let plan = [PRE2, b"1,1e3,0]}]}"].concat();
    let error = parse_err(&plan);
    assert_eq!(error.code, OpCode::BadPlan);
    assert_eq!(error.pointer, "");
    assert_eq!(
        error.message,
        "invalid plan JSON: malformed document: number with an exponent at byte 77"
    );
}

#[test]
fn world_operation_members() {
    // Missing required members: `<op> needs <member>` at the member.
    for (plan, member, message) in [
        (r#"{"op":"create"}"#, "kind", "create needs kind"),
        (
            r#"{"op":"place","area":"area:start","at":[1,0,0]}"#,
            "what",
            "place needs what",
        ),
        (
            r#"{"op":"place","what":"creature:creature","at":[1,0,0]}"#,
            "area",
            "place needs area",
        ),
        (
            r#"{"op":"place","what":"creature:creature","area":"area:start"}"#,
            "at",
            "place needs at",
        ),
        (r#"{"op":"move","at":[1,0,0]}"#, "what", "move needs what"),
        (r#"{"op":"start"}"#, "what", "start needs what"),
        (
            r#"{"op":"connect","to":"@b"}"#,
            "from",
            "connect needs from",
        ),
        (r#"{"op":"connect","from":"@a"}"#, "to", "connect needs to"),
    ] {
        let error = parse_err(&one_op(plan));
        assert_eq!(error.code, OpCode::BadValue, "{plan}");
        assert_eq!(error.pointer, format!("/ops/0/{member}"), "{plan}");
        assert_eq!(error.message, message, "{plan}");
    }

    // Unknown members are `unknown_field` at the member.
    for (plan, member) in [
        (r#"{"op":"create","kind":"world","slugg":"x"}"#, "slugg"),
        (
            r#"{"op":"place","what":"creature:creature","area":"area:start","at":[1,0,0],"to":1}"#,
            "to",
        ),
        (r#"{"op":"move","what":"@a","at":[1,0,0],"as":"x"}"#, "as"),
        (r#"{"op":"start","what":"@a","area":"area:start"}"#, "area"),
        (
            r#"{"op":"connect","from":"@a","to":"@b","what":"@c"}"#,
            "what",
        ),
    ] {
        let error = parse_err(&one_op(plan));
        assert_eq!(error.code, OpCode::UnknownField, "{plan}");
        assert_eq!(error.pointer, format!("/ops/0/{member}"), "{plan}");
    }

    // Members of the wrong JSON kind are `bad_value` at the member.
    for (plan, member) in [
        (r#"{"op":"create","kind":4}"#, "kind"),
        (r#"{"op":"create","kind":"world","as":4}"#, "as"),
        (r#"{"op":"create","kind":"world","set":[1]}"#, "set"),
        (r#"{"op":"create","kind":"world","with":"x"}"#, "with"),
        (r#"{"op":"create","kind":"world","with":[4]}"#, "with"),
        (
            r#"{"op":"create","kind":"world","parent":"nonsense"}"#,
            "parent",
        ),
        (
            r#"{"op":"create","kind":"quest-state","terminal":"yes"}"#,
            "terminal",
        ),
        (
            r#"{"op":"place","what":"creature:creature","area":"area:start","at":[1,0]}"#,
            "at",
        ),
        (
            r#"{"op":"place","what":"creature:creature","area":"area:start","at":[1,0,true]}"#,
            "at",
        ),
        (
            r#"{"op":"place","what":"creature:creature","area":"area:start","at":[1,0,0],"rotation":"90"}"#,
            "rotation",
        ),
        (
            r#"{"op":"place","what":"creature:creature","area":"area:start","at":[1,0,0],"tags":[1]}"#,
            "tags",
        ),
        (r#"{"op":"move","what":"@a","scale":[1,1,null]}"#, "scale"),
        (r#"{"op":"start","what":4}"#, "what"),
        (r#"{"op":"connect","from":"@a","to":""}"#, "to"),
    ] {
        let error = parse_err(&one_op(plan));
        assert_eq!(error.code, OpCode::BadValue, "{plan}");
        assert_eq!(error.pointer, format!("/ops/0/{member}"), "{plan}");
    }

    // A member that is `null` in `value` is a value, not an absent member.
    let ops = parse_plan(&one_op(
        r#"{"op":"create","kind":"variable","slug":"x","type":"text","value":null}"#,
    ))
    .unwrap();
    let Op::Create(read) = &ops[0] else {
        panic!("a create");
    };
    assert_eq!(read.value, Some(JsonValue::Null));
    assert_eq!(read.value_type.as_deref(), Some("text"));
}

/// The members `on` takes inside `when`, as the hint lists them.
const WHEN_HINT: &str = "on with one of its members: trigger, subject, tag, any, quest or state";

#[test]
fn on_operation_members() {
    // Every refusal of an `on` member: the code, the pointer and the message.
    for (plan, code, pointer, message) in [
        (
            r#"{"op":"on","do":[{"wait":1}]}"#,
            OpCode::BadValue,
            "/ops/0/when",
            "on needs when",
        ),
        (
            r#"{"op":"on","when":5,"do":[{"wait":1}]}"#,
            OpCode::BadValue,
            "/ops/0/when",
            "when must be an object",
        ),
        (
            r#"{"op":"on","when":{},"do":[{"wait":1}]}"#,
            OpCode::BadValue,
            "/ops/0/when/trigger",
            "on needs trigger",
        ),
        (
            r#"{"op":"on","when":{"trigger":5},"do":[{"wait":1}]}"#,
            OpCode::BadValue,
            "/ops/0/when/trigger",
            "trigger must be a string",
        ),
        (
            r#"{"op":"on","when":{"trigger":"death","x":1},"do":[{"wait":1}]}"#,
            OpCode::UnknownField,
            "/ops/0/when/x",
            "on has no member x",
        ),
        (
            r#"{"op":"on","when":{"trigger":"death","subject":5},"do":[{"wait":1}]}"#,
            OpCode::BadValue,
            "/ops/0/when/subject",
            "expected a reference: @name, <kind>:<slug> or an id",
        ),
        (
            r#"{"op":"on","when":{"trigger":"death","subject":"nonsense"},"do":[{"wait":1}]}"#,
            OpCode::BadValue,
            "/ops/0/when/subject",
            "expected a reference: @name, <kind>:<slug> or an id",
        ),
        (
            r#"{"op":"on","when":{"trigger":"death","tag":5},"do":[{"wait":1}]}"#,
            OpCode::BadValue,
            "/ops/0/when/tag",
            "tag must be a string",
        ),
        (
            r#"{"op":"on","when":{"trigger":"death","any":"yes"},"do":[{"wait":1}]}"#,
            OpCode::BadValue,
            "/ops/0/when/any",
            "any must be true or false",
        ),
        (
            r#"{"op":"on","when":{"trigger":"quest_state_change","quest":4},"do":[{"wait":1}]}"#,
            OpCode::BadValue,
            "/ops/0/when/quest",
            "expected a reference: @name, <kind>:<slug> or an id",
        ),
        (
            r#"{"op":"on","when":{"trigger":"quest_state_change","state":"x"},"do":[{"wait":1}]}"#,
            OpCode::BadValue,
            "/ops/0/when/state",
            "expected a reference: @name, <kind>:<slug> or an id",
        ),
        (
            r#"{"op":"on","when":{"trigger":"death","any":true}}"#,
            OpCode::BadValue,
            "/ops/0/do",
            "on needs do",
        ),
        (
            r#"{"op":"on","when":{"trigger":"death","any":true},"do":5}"#,
            OpCode::BadValue,
            "/ops/0/do",
            "do must be a list of calls and waits",
        ),
        (
            r#"{"op":"on","when":{"trigger":"death","any":true},"do":[5]}"#,
            OpCode::BadValue,
            "/ops/0/do/0",
            "a step is an object with a call or wait member",
        ),
        (
            r#"{"op":"on","when":{"trigger":"death","any":true},"do":[{}]}"#,
            OpCode::BadValue,
            "/ops/0/do/0/call",
            "on needs call",
        ),
        (
            r#"{"op":"on","when":{"trigger":"death","any":true},"do":[{"call":5}]}"#,
            OpCode::BadValue,
            "/ops/0/do/0/call",
            "call must be a string",
        ),
        (
            r#"{"op":"on","when":{"trigger":"death","any":true},"do":[{"wait":1},{"wait":1.5}]}"#,
            OpCode::BadValue,
            "/ops/0/do/1/wait",
            "wait must be a non-negative integer",
        ),
        (
            r#"{"op":"on","when":{"trigger":"death","any":true},"do":[{"wait":-1}]}"#,
            OpCode::BadValue,
            "/ops/0/do/0/wait",
            "wait must be a non-negative integer",
        ),
        (
            r#"{"op":"on","when":{"trigger":"death","any":true},"do":[{"wait":"1"}]}"#,
            OpCode::BadValue,
            "/ops/0/do/0/wait",
            "wait must be a non-negative integer",
        ),
        (
            r#"{"op":"on","when":{"trigger":"death","any":true},"do":[{"wait":1,"x":2}]}"#,
            OpCode::UnknownField,
            "/ops/0/do/0/x",
            "on has no member x",
        ),
        (
            r#"{"op":"on","when":{"trigger":"death","any":true},"if":5,"do":[{"wait":1}]}"#,
            OpCode::BadValue,
            "/ops/0/if",
            "if must be a list of calls",
        ),
        (
            r#"{"op":"on","when":{"trigger":"death","any":true},"if":[5],"do":[{"wait":1}]}"#,
            OpCode::BadValue,
            "/ops/0/if/0",
            "a call is an object with a call member",
        ),
        (
            r#"{"op":"on","when":{"trigger":"death","any":true},"if":[{"quest":"@q"}],"do":[{"wait":1}]}"#,
            OpCode::BadValue,
            "/ops/0/if/0/call",
            "on needs call",
        ),
        (
            r#"{"op":"on","foo":1,"when":{"trigger":"death","any":true},"do":[{"wait":1}]}"#,
            OpCode::UnknownField,
            "/ops/0/foo",
            "on has no member foo",
        ),
        (
            r#"{"op":"on","as":4,"when":{"trigger":"death","any":true},"do":[{"wait":1}]}"#,
            OpCode::BadValue,
            "/ops/0/as",
            "as must be a string",
        ),
        (
            r#"{"op":"on","area":"nonsense","when":{"trigger":"death","any":true},"do":[{"wait":1}]}"#,
            OpCode::BadValue,
            "/ops/0/area",
            "expected a reference: @name, <kind>:<slug> or an id",
        ),
    ] {
        let error = parse_err(&one_op(plan));
        assert_eq!(error.code, code, "{plan}");
        assert_eq!(error.pointer, pointer, "{plan}");
        assert_eq!(error.message, message, "{plan}");
        assert_eq!(error.op, 0, "{plan}");
        assert_eq!(error.edit, None, "{plan}");
    }

    // The hints: an operation word, then what the member expects.
    let error = parse_err(&one_op(
        r#"{"op":"on","when":{"trigger":"death","x":1},"do":[{"wait":1}]}"#,
    ));
    assert_eq!(error.hint.as_deref(), Some(WHEN_HINT));
    let error = parse_err(&one_op(
        r#"{"op":"on","when":{"trigger":"death","any":true},"do":[{"wait":1,"x":2}]}"#,
    ));
    assert_eq!(
        error.hint.as_deref(),
        Some("on with one of its members: wait")
    );
    let error = parse_err(&one_op(
        r#"{"op":"on","when":{"trigger":"death","any":true},"do":[{"wait":-1}]}"#,
    ));
    assert_eq!(
        error.hint.as_deref(),
        Some("on with wait as a non-negative integer")
    );
    let error = parse_err(&one_op(r#"{"op":"on","do":[{"wait":1}]}"#));
    assert_eq!(
        error.hint.as_deref(),
        Some("on with when as an object with a trigger")
    );
    let error = parse_err(&one_op(
        r#"{"op":"on","when":{"trigger":"death","any":true},"do":[{"call":5}]}"#,
    ));
    assert_eq!(error.hint.as_deref(), Some("on with call as an action id"));
    let error = parse_err(&one_op(
        r#"{"op":"on","when":{"trigger":"death","subject":5},"do":[{"wait":1}]}"#,
    ));
    assert_eq!(
        error.hint.as_deref(),
        Some("on with a reference such as @name, <kind>:<slug> or an id")
    );
    let error = parse_err(&one_op(
        r#"{"op":"on","when":{"trigger":"death","any":true},"do":5}"#,
    ));
    assert_eq!(
        error.hint.as_deref(),
        Some("on with do as a list of calls and waits")
    );
    let error = parse_err(&one_op(
        r#"{"op":"on","when":{"trigger":"death","any":true},"if":5,"do":[{"wait":1}]}"#,
    ));
    assert_eq!(error.hint.as_deref(), Some("on with if as a list of calls"));
    let error = parse_err(&one_op(
        r#"{"op":"on","when":{"trigger":"death","tag":5},"do":[{"wait":1}]}"#,
    ));
    assert_eq!(error.hint.as_deref(), Some("on with tag as a string"));
    let error = parse_err(&one_op(
        r#"{"op":"on","when":{"trigger":"death","any":"yes"},"do":[{"wait":1}]}"#,
    ));
    assert_eq!(error.hint.as_deref(), Some("on with any as true or false"));
}

#[test]
fn on_calls_and_waits() {
    // A wait is `{"wait": n}`; `u64::MAX` fits; a call keeps every other
    // member as an argument, a bare fraction as its quoted text (B-P2).
    let ops = parse_plan(&one_op(
        r#"{"op":"on","when":{"trigger":"death","any":true},"if":[{"call":"quest.is","quest":"@q","state":"@s","n":1.5}],"do":[{"wait":18446744073709551615},{"wait":0},{"call":"quest.set","quest":"@q","state":"@s","wait":2}]}"#,
    ))
    .unwrap();
    let Op::On(page) = &ops[0] else {
        panic!("an on");
    };
    assert_eq!(
        page.checks,
        vec![PageCall {
            call: "quest.is".to_owned(),
            args: std::collections::BTreeMap::from([
                ("n".to_owned(), JsonValue::Text("1.5".to_owned())),
                ("quest".to_owned(), JsonValue::Text("@q".to_owned())),
                ("state".to_owned(), JsonValue::Text("@s".to_owned())),
            ]),
        }]
    );
    assert_eq!(page.steps.len(), 3);
    assert_eq!(page.steps[0], PageStep::Wait(u64::MAX));
    assert_eq!(page.steps[1], PageStep::Wait(0));
    // A step with `call` is a call even when it also has a `wait` member.
    let PageStep::Call(call) = &page.steps[2] else {
        panic!("a call");
    };
    assert_eq!(call.args["wait"], JsonValue::Integer(2));
    // It reads back equal through `write_plan`.
    assert_eq!(parse_plan(&write_plan(&ops).unwrap()).unwrap(), ops);
}

#[test]
fn round_trip_on() {
    let mut full_args = std::collections::BTreeMap::new();
    full_args.insert("quest".to_owned(), JsonValue::Text("@q".to_owned()));
    full_args.insert("state".to_owned(), JsonValue::Text("@q.started".to_owned()));
    full_args.insert("3".to_owned(), JsonValue::Text("03".to_owned()));
    let full = Op::On(OnOp {
        handle: Some("h".to_owned()),
        slug: Some("s".to_owned()),
        name: Some("Name".to_owned()),
        area: Ref::parse("area:start"),
        when: PageTrigger {
            trigger: "death".to_owned(),
            subject: Ref::parse("placement:spawn"),
            tag: Some("t".to_owned()),
            any: true,
            quest: Ref::parse("@q"),
            state: Ref::parse("@q.started"),
        },
        checks: vec![PageCall {
            call: "quest.is".to_owned(),
            args: full_args.clone(),
        }],
        steps: vec![
            PageStep::Call(PageCall {
                call: "quest.set".to_owned(),
                args: full_args,
            }),
            PageStep::Wait(7),
            PageStep::Wait(u64::MAX),
        ],
    });
    let bare = Op::On(OnOp {
        handle: None,
        slug: None,
        name: None,
        area: None,
        when: PageTrigger {
            trigger: "death".to_owned(),
            subject: None,
            tag: None,
            any: false,
            quest: None,
            state: None,
        },
        checks: vec![],
        steps: vec![PageStep::Wait(0)],
    });
    for ops in [
        vec![full.clone()],
        vec![bare.clone()],
        vec![full, bare.clone()],
    ] {
        let bytes = write_plan(&ops).unwrap();
        assert_eq!(parse_plan(&bytes).unwrap(), ops);
    }
    // A bare `on` writes only its present members.
    let text = String::from_utf8(write_plan(&[bare]).unwrap()).unwrap();
    assert_eq!(
        text,
        "{\n  \"ops\": [\n    {\n      \"do\": [\n        {\n          \"wait\": 0\n        }\n      ],\n      \"op\": \"on\",\n      \"when\": {\n        \"trigger\": \"death\"\n      }\n    }\n  ],\n  \"schema\": \"crpg.plan/1\"\n}\n"
    );

    // A `Decimal` argument reads back as `Text` (B-P2).
    let decimal = Op::On(OnOp {
        handle: None,
        slug: None,
        name: None,
        area: None,
        when: PageTrigger {
            trigger: "death".to_owned(),
            subject: None,
            tag: None,
            any: true,
            quest: None,
            state: None,
        },
        checks: vec![],
        steps: vec![PageStep::Call(PageCall {
            call: "quest.set".to_owned(),
            args: std::collections::BTreeMap::from([(
                "n".to_owned(),
                JsonValue::Decimal("1.5".to_owned()),
            )]),
        })],
    });
    let read = parse_plan(&write_plan(&[decimal]).unwrap()).unwrap();
    let Op::On(read) = &read[0] else {
        panic!("an on");
    };
    let PageStep::Call(call) = &read.steps[0] else {
        panic!("a call");
    };
    assert_eq!(call.args["n"], JsonValue::Text("1.5".to_owned()));
}

#[test]
fn a_call_argument_named_call_cannot_be_written() {
    let page = |in_checks: bool| {
        let call = PageCall {
            call: "quest.set".to_owned(),
            args: std::collections::BTreeMap::from([(
                "call".to_owned(),
                JsonValue::Text("x".to_owned()),
            )]),
        };
        Op::On(OnOp {
            handle: None,
            slug: None,
            name: None,
            area: None,
            when: PageTrigger {
                trigger: "death".to_owned(),
                subject: None,
                tag: None,
                any: true,
                quest: None,
                state: None,
            },
            checks: if in_checks {
                vec![call.clone()]
            } else {
                vec![]
            },
            steps: if in_checks {
                vec![PageStep::Wait(1)]
            } else {
                vec![PageStep::Call(call)]
            },
        })
    };
    for in_checks in [true, false] {
        let error = write_plan(&[page(in_checks)]).expect_err("cannot be written");
        assert_eq!(
            error.to_string(),
            "malformed document: an argument named call cannot be written to a plan"
        );
    }
}
