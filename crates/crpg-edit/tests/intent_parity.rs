//! T103c `tests/intent_parity.rs` (U-T103-1): the typed `Vec<Op>` equals
//! `parse_plan(json)`, and each applies identically on two fresh fixtures.

mod support;

use crpg_data::JsonValue;
use crpg_edit::{
    apply_ops, parse_plan, AddOp, ConnectOp, CreateOp, DeleteOp, ImportOp, MoveOp, OnOp, Op,
    PageCall, PageStep, PageTrigger, PlaceOp, Ref, RemoveOp, RenameOp, SetOp, StartOp, TextOp,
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

/// A `place` of creature:creature in area:start at `at`.
fn place(handle: &str, at: [String; 3]) -> PlaceOp {
    PlaceOp {
        what: c(),
        area: area(),
        at,
        rotation: None,
        scale: None,
        handle: Some(handle.to_owned()),
        slug: None,
        name: None,
        tags: Vec::new(),
    }
}

#[test]
fn create_creature() {
    let mut op = create("creature");
    op.handle = Some("goblin".to_owned());
    op.slug = Some("goblin".to_owned());
    op.name = Some("Goblin".to_owned());
    op.set
        .insert("/stats/health".to_owned(), JsonValue::Integer(6));
    parity(
        vec![Op::Create(op)],
        r#"[{"op":"create","kind":"creature","as":"goblin","slug":"goblin","name":"Goblin","set":{"/stats/health":6}}]"#,
    );
}

#[test]
fn place_quoted_and_bare_fraction() {
    let typed = vec![Op::Place(place("spot", triple("1", "0", "2.5")))];
    parity(
        typed.clone(),
        r#"[{"op":"place","what":"creature:creature","area":"area:start","as":"spot","at":[1,0,"2.5"]}]"#,
    );
    // Q1: the bare fraction gives an equal `Op`.
    parity(
        typed,
        r#"[{"op":"place","what":"creature:creature","area":"area:start","as":"spot","at":[1,0,2.5]}]"#,
    );
}

#[test]
fn move_placement() {
    parity(
        vec![Op::Move(MoveOp {
            what: Ref::parse("placement:spawn").expect("a reference"),
            at: Some(triple("3", "0", "0")),
            rotation: None,
            scale: None,
        })],
        r#"[{"op":"move","what":"placement:spawn","at":[3,0,0]}]"#,
    );
}

#[test]
fn place_then_start() {
    parity(
        vec![
            Op::Place(place("spot", triple("1", "0", "0"))),
            Op::Start(StartOp {
                what: Ref::parse("@spot").expect("a handle"),
            }),
        ],
        r#"[{"op":"place","what":"creature:creature","area":"area:start","as":"spot","at":[1,0,0]},{"op":"start","what":"@spot"}]"#,
    );
}

#[test]
fn connect_quest_states() {
    let mut quest = create("quest");
    quest.handle = Some("q".to_owned());
    quest.slug = Some("q".to_owned());
    let mut state = create("quest-state");
    state.parent = Ref::parse("@q");
    state.handle = Some("s".to_owned());
    parity(
        vec![
            Op::Create(quest),
            Op::Create(state),
            Op::Connect(ConnectOp {
                from: Ref::parse("@q.completed").expect("a handle"),
                to: Ref::parse("@s").expect("a handle"),
            }),
        ],
        r#"[{"op":"create","kind":"quest","as":"q","slug":"q"},{"op":"create","kind":"quest-state","parent":"@q","as":"s"},{"op":"connect","from":"@q.completed","to":"@s"}]"#,
    );
}

/// A `quest.set`/`quest.is` call with a quest and a state reference.
fn page_call(call: &str, quest: &str, state: &str) -> PageCall {
    PageCall {
        call: call.to_owned(),
        args: std::collections::BTreeMap::from([
            ("quest".to_owned(), JsonValue::Text(quest.to_owned())),
            ("state".to_owned(), JsonValue::Text(state.to_owned())),
        ]),
    }
}

/// A trigger with every member empty.
fn trigger(word: &str) -> PageTrigger {
    PageTrigger {
        trigger: word.to_owned(),
        subject: None,
        tag: None,
        any: false,
        quest: None,
        state: None,
    }
}

fn quest_main() -> Op {
    let mut quest = create("quest");
    quest.handle = Some("main".to_owned());
    quest.slug = Some("main".to_owned());
    Op::Create(quest)
}

#[test]
fn on_death_page() {
    parity(
        vec![
            quest_main(),
            Op::On(OnOp {
                handle: None,
                slug: Some("goblin-dies".to_owned()),
                name: None,
                area: None,
                when: PageTrigger {
                    subject: Ref::parse("placement:spawn"),
                    ..trigger("death")
                },
                checks: vec![page_call("quest.is", "@main", "@main.started")],
                steps: vec![
                    PageStep::Call(page_call("quest.set", "@main", "@main.completed")),
                    PageStep::Wait(3),
                ],
            }),
        ],
        r#"[{"op":"create","kind":"quest","as":"main","slug":"main"},{"op":"on","slug":"goblin-dies","when":{"trigger":"death","subject":"placement:spawn"},"if":[{"call":"quest.is","quest":"@main","state":"@main.started"}],"do":[{"call":"quest.set","quest":"@main","state":"@main.completed"},{"wait":3}]}]"#,
    );
}

#[test]
fn on_every_member() {
    // Every member of `on`, with the quest-state-change trigger and an area.
    parity(
        vec![
            quest_main(),
            Op::On(OnOp {
                handle: Some("moved".to_owned()),
                slug: Some("moved".to_owned()),
                name: Some("Moved".to_owned()),
                area: Ref::parse("area:start"),
                when: PageTrigger {
                    quest: Ref::parse("@main"),
                    state: Ref::parse("@main.completed"),
                    ..trigger("quest_state_change")
                },
                checks: vec![],
                steps: vec![PageStep::Call(page_call(
                    "quest.set",
                    "@main",
                    "@main.started",
                ))],
            }),
        ],
        r#"[{"op":"create","kind":"quest","as":"main","slug":"main"},{"op":"on","as":"moved","slug":"moved","name":"Moved","area":"area:start","when":{"trigger":"quest_state_change","quest":"@main","state":"@main.completed"},"do":[{"call":"quest.set","quest":"@main","state":"@main.started"}]}]"#,
    );
}

#[test]
fn on_any_and_tag_pages() {
    for (when, json) in [
        (
            PageTrigger {
                any: true,
                ..trigger("death")
            },
            r#"{"trigger":"death","any":true}"#,
        ),
        (
            PageTrigger {
                tag: Some("wolfpack".to_owned()),
                ..trigger("death")
            },
            r#"{"trigger":"death","tag":"wolfpack"}"#,
        ),
    ] {
        parity(
            vec![Op::On(OnOp {
                handle: None,
                slug: Some("p".to_owned()),
                name: None,
                area: None,
                when,
                checks: vec![],
                steps: vec![PageStep::Wait(1)],
            })],
            &format!(r#"[{{"op":"on","slug":"p","when":{json},"do":[{{"wait":1}}]}}]"#),
        );
    }
}
