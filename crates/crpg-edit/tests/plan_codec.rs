//! T103c `tests/plan_codec.rs`: the `crpg.plan/1` codec for `set`, `add`,
//! `remove` and `text` — plan errors, bare fractions, refused numbers and the
//! round trip.

mod support;

use crpg_data::JsonValue;
use crpg_edit::{
    apply_ops, compile, parse_plan, write_plan, AddOp, DeleteOp, ImportOp, Op, OpCode, Ref,
    RemoveOp, RenameOp, SetOp, TextOp,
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
