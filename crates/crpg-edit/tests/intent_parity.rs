//! T103c `tests/intent_parity.rs` (U-T103-1): the typed `Vec<Op>` equals
//! `parse_plan(json)`, and each applies identically on two fresh fixtures.

mod support;

use crpg_data::JsonValue;
use crpg_edit::{
    apply_ops, parse_plan, AddOp, DeleteOp, ImportOp, Op, Ref, RemoveOp, RenameOp, SetOp, TextOp,
};
use support::*;

fn c() -> Ref {
    Ref::parse("creature:creature").expect("a creature reference")
}

fn area() -> Ref {
    Ref::parse("area:start").expect("an area reference")
}

fn fresh() -> impl Iterator<Item = crpg_core::Ulid> {
    (100_u128..).map(id)
}

/// Applies `ops` to a fresh fixture.
fn apply(ops: Vec<Op>) -> (crpg_edit::OpReceipt, crpg_edit::CampaignDocument) {
    let mut doc = open();
    let mut fresh = fresh();
    let receipt = apply_ops(&mut doc, &ops, &mut fresh).expect("applies");
    (receipt, doc)
}

/// The typed ops and the plan JSON must agree and apply identically.
fn parity(typed: Vec<Op>, json: &str) {
    let plan = format!("{{\"schema\":\"crpg.plan/1\",\"ops\":{json}}}");
    let parsed = parse_plan(plan.as_bytes()).expect("parses");
    assert_eq!(parsed, typed);
    let (left, left_doc) = apply(typed);
    let (right, right_doc) = apply(parsed);
    assert_eq!(left.receipt, right.receipt);
    assert_eq!(left.handles, right.handles);
    assert_eq!(left_doc.canonical_files(), right_doc.canonical_files());
}

#[test]
fn set_quoted_fraction() {
    parity(
        vec![Op::Set(SetOp {
            what: c(),
            field: "/stats/health".to_owned(),
            value: JsonValue::Text("12.5".to_owned()),
        })],
        r#"[{"op":"set","what":"creature:creature","field":"/stats/health","value":"12.5"}]"#,
    );
}

#[test]
fn set_bare_fraction_equals_quoted() {
    let quoted = r#"{"schema":"crpg.plan/1","ops":[{"op":"set","what":"creature:creature","field":"/stats/health","value":"12.5"}]}"#;
    let bare = r#"{"schema":"crpg.plan/1","ops":[{"op":"set","what":"creature:creature","field":"/stats/health","value":12.5}]}"#;
    assert_eq!(
        parse_plan(quoted.as_bytes()).unwrap(),
        parse_plan(bare.as_bytes()).unwrap()
    );
}

#[test]
fn add() {
    parity(
        vec![Op::Add(AddOp {
            what: c(),
            field: "/tags".to_owned(),
            value: JsonValue::Text("guard".to_owned()),
            index: None,
        })],
        r#"[{"op":"add","what":"creature:creature","field":"/tags","value":"guard"}]"#,
    );
}

#[test]
fn remove() {
    parity(
        vec![Op::Remove(RemoveOp {
            what: c(),
            field: "/tags".to_owned(),
            value: Some(JsonValue::Text("fixture".to_owned())),
        })],
        r#"[{"op":"remove","what":"creature:creature","field":"/tags","value":"fixture"}]"#,
    );
}

#[test]
fn text() {
    parity(
        vec![Op::Text(TextOp {
            what: area(),
            field: None,
            locale: None,
            value: "Courtyard".to_owned(),
        })],
        r#"[{"op":"text","what":"area:start","value":"Courtyard"}]"#,
    );
}

#[test]
fn rename() {
    parity(
        vec![Op::Rename(RenameOp {
            what: c(),
            slug: Some("goblin".to_owned()),
            name: Some("Goblin".to_owned()),
        })],
        r#"[{"op":"rename","what":"creature:creature","slug":"goblin","name":"Goblin"}]"#,
    );
}

#[test]
fn delete() {
    parity(
        vec![Op::Delete(DeleteOp {
            what: Some(Ref::Id(id(6))),
            asset: None,
            detach: false,
        })],
        r#"[{"op":"delete","what":"00000000000000000000000006"}]"#,
    );
}

#[test]
fn import() {
    parity(
        vec![Op::Import(ImportOp {
            file: "art/goblin.glb".to_owned(),
            name: "goblin".to_owned(),
            class: "model".to_owned(),
            digest: Some(crpg_data::Digest::from_bytes([7; 32])),
        })],
        r#"[{"op":"import","file":"art/goblin.glb","as":"goblin","class":"model","digest":"0707070707070707070707070707070707070707070707070707070707070707"}]"#,
    );
}
