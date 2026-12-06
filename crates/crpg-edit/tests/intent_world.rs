//! T103e `tests/intent_world.rs`: the `place`, `move`, `start` and `connect`
//! operations (B-W1–B-W4) on the valid fixture with `fresh(100)`.

mod support;

use std::collections::BTreeMap;

use crpg_core::{Fx16_16, Ulid};
use crpg_data::{canonical_json, DialogueBody, DialogueNode, Placement, Transform};
use crpg_edit::{
    apply_ops, compile, CampaignDocument, ConnectOp, CreateOp, EditCommand, EditTarget, MoveOp, Op,
    OpCode, OpError, PlaceOp, Ref, StartOp,
};
use support::*;

/// `fresh(100)`.
fn fresh_ids() -> impl Iterator<Item = Ulid> {
    (100_u128..).map(id)
}

fn r(text: &str) -> Ref {
    Ref::parse(text).expect("a reference")
}

fn quoted(text: &str) -> Vec<u8> {
    format!("\"{text}\"\n").into_bytes()
}

fn fx(n: i32) -> Fx16_16 {
    Fx16_16::from_raw(n)
}

fn triple(a: &str, b: &str, c: &str) -> [String; 3] {
    [a.to_owned(), b.to_owned(), c.to_owned()]
}

fn commands(doc: &CampaignDocument, ops: &[Op]) -> Vec<EditCommand> {
    let mut fresh = fresh_ids();
    compile(doc, ops, &mut fresh).expect("compiles").commands
}

/// The `OpError` of a compile that must refuse; the document is unchanged.
fn refused(doc: &CampaignDocument, ops: &[Op]) -> OpError {
    let mut copy = doc.clone();
    let before = snapshot(&copy);
    let mut fresh = fresh_ids();
    let error = apply_ops(&mut copy, ops, &mut fresh).expect_err("must refuse");
    assert_unchanged(&before, &copy);
    error
}

fn place_op(what: &str, area: &str, handle: Option<&str>, at: [String; 3]) -> PlaceOp {
    PlaceOp {
        what: r(what),
        area: r(area),
        at,
        rotation: None,
        scale: None,
        handle: handle.map(str::to_owned),
        slug: None,
        name: None,
        tags: Vec::new(),
    }
}

fn create(kind: &str) -> CreateOp {
    CreateOp {
        kind: kind.to_owned(),
        handle: None,
        slug: None,
        name: None,
        parent: None,
        set: BTreeMap::new(),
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

fn locale_set(key: &str, text: &str) -> EditCommand {
    EditCommand::SetValue {
        target: EditTarget::Document(sp("locale/en.json")),
        pointer: format!("/strings/{key}"),
        value: quoted(text),
    }
}

#[test]
fn place_move_start() {
    let doc = open();
    let place = Op::Place(place_op(
        "creature:creature",
        "area:start",
        Some("p"),
        triple("1.5", "0", "2"),
    ));
    assert_eq!(
        commands(&doc, std::slice::from_ref(&place)),
        vec![
            EditCommand::PlaceInstance {
                area: id(3),
                placement: Placement {
                    id: id(100),
                    slug: "p".to_owned(),
                    name: "placement.p".to_owned(),
                    note: None,
                    prefab: id(4),
                    transform: Transform {
                        position: [fx(98_304), fx(0), fx(131_072)],
                        rotation: [fx(0), fx(0), fx(0)],
                        scale: [fx(65_536), fx(65_536), fx(65_536)],
                    },
                    overrides: BTreeMap::new(),
                    tags: Vec::new(),
                },
            },
            locale_set("placement.p", "Creature"),
        ]
    );

    let move_op = Op::Move(MoveOp {
        what: r("@p"),
        at: Some(triple("3", "0", "0")),
        rotation: None,
        scale: None,
    });
    let both = [place.clone(), move_op];
    let all = commands(&doc, &both);
    assert_eq!(
        all[2],
        EditCommand::MovePlacement {
            placement: id(100),
            transform: Transform {
                position: [fx(196_608), fx(0), fx(0)],
                rotation: [fx(0), fx(0), fx(0)],
                scale: [fx(65_536), fx(65_536), fx(65_536)],
            },
        }
    );

    let start = Op::Start(StartOp { what: r("@p") });
    let entry = format!(
        "{{\"area\":\"{}\",\"spawn\":\"{}\",\"world\":\"{}\"}}",
        id(3),
        id(100),
        id(2)
    );
    let entry_bytes = canonical_json(&crpg_data::parse_json(entry.as_bytes()).unwrap()).unwrap();
    let all = commands(&doc, &[place, start]);
    assert_eq!(
        all[2..],
        [EditCommand::SetValue {
            target: EditTarget::Document(sp("campaign.json")),
            pointer: "/entry".to_owned(),
            value: entry_bytes,
        }]
    );
}

#[test]
fn place_refusals() {
    let doc = open();
    let error = refused(
        &doc,
        &[Op::Place(place_op(
            "area:start",
            "area:start",
            None,
            triple("1", "0", "0"),
        ))],
    );
    assert_eq!(error.code, OpCode::WrongRefKind);
    assert_eq!(error.pointer, "/ops/0/what");
    assert_eq!(
        error.message,
        "area:start is of kind area; expected creature, item or prop"
    );
    assert_eq!(
        error.hint.as_deref(),
        Some("place with a reference to creature, item or prop")
    );

    // The area must be an area.
    let error = refused(
        &doc,
        &[Op::Place(place_op(
            "creature:creature",
            "creature:creature",
            None,
            triple("1", "0", "0"),
        ))],
    );
    assert_eq!(error.code, OpCode::WrongRefKind);
    assert_eq!(error.pointer, "/ops/0/area");

    // B-U1 on a position: 0.1 is not exact in 16 fractional bits.
    let error = refused(
        &doc,
        &[Op::Place(place_op(
            "creature:creature",
            "area:start",
            None,
            triple("0", "0.1", "0"),
        ))],
    );
    assert_eq!(error.code, OpCode::BadUnit);
    assert_eq!(error.pointer, "/ops/0/at/1");
    assert_eq!(error.message, "0.1 is not exact in 16 fractional bits");

    // An explicit slug already used by a placement is refused.
    let mut place = place_op(
        "creature:creature",
        "area:start",
        None,
        triple("1", "0", "0"),
    );
    place.slug = Some("spawn".to_owned());
    let error = refused(&doc, &[Op::Place(place)]);
    assert_eq!(error.code, OpCode::BadValue);
    assert_eq!(error.pointer, "/ops/0/slug");

    // A handle bound twice.
    let first = place_op(
        "creature:creature",
        "area:start",
        Some("g"),
        triple("1", "0", "0"),
    );
    let error = refused(&doc, &[Op::Place(first.clone()), Op::Place(first)]);
    assert_eq!(error.code, OpCode::HandleReused);
    assert_eq!(error.pointer, "/ops/1/as");
}

#[test]
fn place_defaults() {
    // No `as` and no `slug`: the prefab's slug, made free; the name is the
    // prefab's display text, and a given name wins.
    let doc = open();
    let mut named = place_op(
        "creature:creature",
        "area:start",
        None,
        triple("1", "0", "0"),
    );
    named.name = Some("Guard".to_owned());
    named.tags = vec!["guard".to_owned()];
    named.rotation = Some(triple("90", "0", "0"));
    named.scale = Some(triple("2", "2", "2"));
    let plain = place_op(
        "creature:creature",
        "area:start",
        None,
        triple("2", "0", "0"),
    );
    let all = commands(&doc, &[Op::Place(named), Op::Place(plain)]);
    let EditCommand::PlaceInstance { placement, .. } = &all[0] else {
        panic!("a placement");
    };
    assert_eq!(placement.slug, "creature");
    assert_eq!(placement.tags, vec!["guard".to_owned()]);
    assert_eq!(
        placement.transform.rotation,
        [fx(90 * 65_536), fx(0), fx(0)]
    );
    assert_eq!(placement.transform.scale, [fx(131_072); 3]);
    assert_eq!(all[1], locale_set("placement.creature", "Guard"));
    let EditCommand::PlaceInstance { placement, .. } = &all[2] else {
        panic!("a placement");
    };
    assert_eq!(placement.slug, "creature-2");
    assert_eq!(all[3], locale_set("placement.creature-2", "Creature"));
}

#[test]
fn move_refusals() {
    let doc = open();
    let error = refused(
        &doc,
        &[Op::Move(MoveOp {
            what: r("placement:spawn"),
            at: None,
            rotation: None,
            scale: None,
        })],
    );
    assert_eq!(error.code, OpCode::BadValue);
    assert_eq!(error.message, "move needs at, rotation or scale");

    let error = refused(
        &doc,
        &[Op::Move(MoveOp {
            what: r("creature:creature"),
            at: Some(triple("1", "0", "0")),
            rotation: None,
            scale: None,
        })],
    );
    assert_eq!(error.code, OpCode::WrongRefKind);
    assert_eq!(error.pointer, "/ops/0/what");

    // Only the given parts change: rotation alone keeps the position.
    let all = commands(
        &doc,
        &[Op::Move(MoveOp {
            what: r("placement:spawn"),
            at: None,
            rotation: Some(triple("0", "90", "0")),
            scale: None,
        })],
    );
    assert_eq!(
        all,
        vec![EditCommand::MovePlacement {
            placement: id(5),
            transform: Transform {
                position: [fx(0), fx(0), fx(0)],
                rotation: [fx(0), fx(90 * 65_536), fx(0)],
                scale: [fx(65_536), fx(65_536), fx(65_536)],
            },
        }]
    );
}

#[test]
fn start_refusals() {
    let doc = open();
    let error = refused(
        &doc,
        &[Op::Start(StartOp {
            what: r("area:start"),
        })],
    );
    assert_eq!(error.code, OpCode::WrongRefKind);
    assert_eq!(error.pointer, "/ops/0/what");

    // An area in no world.
    let mut orphan = doc.clone();
    orphan
        .apply(EditCommand::RemoveValue {
            target: EditTarget::Object(id(2)),
            pointer: "/areas/0".to_owned(),
        })
        .expect("the world forgets its area");
    let error = refused(
        &orphan,
        &[Op::Start(StartOp {
            what: r("placement:spawn"),
        })],
    );
    assert_eq!(error.code, OpCode::UnknownRef);
    assert_eq!(error.pointer, "/ops/0/what");
    assert_eq!(error.message, format!("area {} is in no world", id(3)));

    // An area in two worlds.
    let mut twice = doc.clone();
    twice
        .apply(EditCommand::CreateDocument {
            path: sp("worlds/second.json"),
            document: crpg_data::Document::World(crpg_data::World {
                id: id(60),
                slug: "second".to_owned(),
                name: "fixture.second".to_owned(),
                note: None,
                areas: vec![id(3)],
                variables: Vec::new(),
            }),
        })
        .expect("a second world holds the area");
    let error = refused(
        &twice,
        &[Op::Start(StartOp {
            what: r("placement:spawn"),
        })],
    );
    assert_eq!(error.code, OpCode::AmbiguousRef);
    assert_eq!(error.pointer, "/ops/0/what");
    assert_eq!(error.message, format!("area {} is in 2 worlds", id(3)));
}

/// The valid fixture plus a quest `q` (id 100; started 101, completed 102)
/// and a state `s` (id 103), made by the recipes.
fn with_quest() -> (CampaignDocument, Vec<Op>) {
    let mut quest = create("quest");
    quest.handle = Some("q".to_owned());
    quest.slug = Some("q".to_owned());
    let mut state = create("quest-state");
    state.parent = Some(r("@q"));
    state.handle = Some("s".to_owned());
    (open(), vec![Op::Create(quest), Op::Create(state)])
}

#[test]
fn connect_quest_states() {
    let (doc, mut ops) = with_quest();
    ops.push(Op::Connect(ConnectOp {
        from: r("@q.completed"),
        to: r("@s"),
    }));
    let all = commands(&doc, &ops);
    assert_eq!(
        all.last(),
        Some(&EditCommand::InsertValue {
            target: EditTarget::Object(id(102)),
            pointer: "/transitions/-".to_owned(),
            value: canonical_json(
                &crpg_data::parse_json(format!("{{\"target\":\"{}\"}}", id(103)).as_bytes())
                    .unwrap()
            )
            .unwrap(),
        })
    );

    // Repeating the connect is refused.
    let connect = Op::Connect(ConnectOp {
        from: r("@q.completed"),
        to: r("@s"),
    });
    let mut twice = ops.clone();
    twice.push(connect);
    let error = refused(&doc, &twice);
    assert_eq!(error.code, OpCode::BadValue);
    assert_eq!(error.pointer, "/ops/3/to");

    // A quest is not a state.
    let (doc, mut ops) = with_quest();
    ops.push(Op::Connect(ConnectOp {
        from: r("@q"),
        to: r("@s"),
    }));
    let error = refused(&doc, &ops);
    assert_eq!(error.code, OpCode::WrongRefKind);
    assert_eq!(error.pointer, "/ops/2/from");

    // A state of another quest is refused as `bad_value`.
    let (doc, mut ops) = with_quest();
    let mut other = create("quest");
    other.handle = Some("other".to_owned());
    other.slug = Some("other".to_owned());
    ops.push(Op::Create(other));
    ops.push(Op::Connect(ConnectOp {
        from: r("@q.started"),
        to: r("@other.started"),
    }));
    let error = refused(&doc, &ops);
    assert_eq!(error.code, OpCode::BadValue);
    assert_eq!(error.pointer, "/ops/3/to");
}

#[test]
fn connect_dialogue() {
    let mut dialogue = create("dialogue");
    dialogue.handle = Some("d".to_owned());
    dialogue.slug = Some("d".to_owned());
    dialogue.speaker = Some(r("placement:spawn"));
    let mut line = create("dialogue-line");
    line.parent = Some(r("@d"));
    line.speaker = Some(r("placement:spawn"));
    line.handle = Some("l2".to_owned());
    let doc = open();
    let mut ops = vec![Op::Create(dialogue), Op::Create(line)];
    ops.push(Op::Connect(ConnectOp {
        from: r("@d.line"),
        to: r("@l2"),
    }));
    // d = 100, line 101, end 102, new line 103.
    let all = commands(&doc, &ops);
    assert_eq!(
        all.last(),
        Some(&EditCommand::SetValue {
            target: EditTarget::Object(id(101)),
            pointer: "/body/next".to_owned(),
            value: quoted(&id(103).to_string()),
        })
    );

    // An end continues nowhere.
    ops.pop();
    ops.push(Op::Connect(ConnectOp {
        from: r("@d.end"),
        to: r("@l2"),
    }));
    let error = refused(&doc, &ops);
    assert_eq!(error.code, OpCode::BadValue);
    assert_eq!(error.pointer, "/ops/2/from");

    // A line connects to a node, not to a dialogue.
    ops.pop();
    ops.push(Op::Connect(ConnectOp {
        from: r("@d.line"),
        to: r("@d"),
    }));
    let error = refused(&doc, &ops);
    assert_eq!(error.code, OpCode::WrongRefKind);
    assert_eq!(error.pointer, "/ops/2/to");

    // Any other kind of `from` is `wrong_ref_kind`.
    let error = refused(
        &doc,
        &[Op::Connect(ConnectOp {
            from: r("area:start"),
            to: r("area:start"),
        })],
    );
    assert_eq!(error.code, OpCode::WrongRefKind);
    assert_eq!(error.pointer, "/ops/0/from");
}

/// B-W2 "the given parts replaced", the rest kept: a placement with a
/// non-default rotation and scale keeps them through a position-only move,
/// and keeps its position and rotation through a scale-only move.
#[test]
fn move_keeps_the_parts_it_is_not_given() {
    let doc = open();
    let mut place = place_op(
        "creature:creature",
        "area:start",
        Some("p"),
        triple("1", "0", "0"),
    );
    place.rotation = Some(triple("0", "90", "0"));
    place.scale = Some(triple("2", "2", "2"));
    let at_only = Op::Move(MoveOp {
        what: r("@p"),
        at: Some(triple("3", "0", "0")),
        rotation: None,
        scale: None,
    });
    let scale_only = Op::Move(MoveOp {
        what: r("@p"),
        at: None,
        rotation: None,
        scale: Some(triple("3", "3", "3")),
    });
    let all = commands(&doc, &[Op::Place(place), at_only, scale_only]);
    assert_eq!(
        all[2],
        EditCommand::MovePlacement {
            placement: id(100),
            transform: Transform {
                position: [fx(196_608), fx(0), fx(0)],
                rotation: [fx(0), fx(90 * 65_536), fx(0)],
                scale: [fx(131_072), fx(131_072), fx(131_072)],
            },
        }
    );
    assert_eq!(
        all[3],
        EditCommand::MovePlacement {
            placement: id(100),
            transform: Transform {
                position: [fx(196_608), fx(0), fx(0)],
                rotation: [fx(0), fx(90 * 65_536), fx(0)],
                scale: [fx(196_608), fx(196_608), fx(196_608)],
            },
        }
    );
}

/// A dialogue `d` (100; line 101, end 102), a choice `c` (103, continuing to
/// the end), a free line (104), a jump (200) and a link (201), built by the
/// recipes and then by two direct inserts: no recipe makes a jump or a link.
fn with_jump_and_link() -> CampaignDocument {
    let mut dialogue = create("dialogue");
    dialogue.handle = Some("d".to_owned());
    dialogue.slug = Some("d".to_owned());
    dialogue.speaker = Some(r("placement:spawn"));
    let mut choice = create("dialogue-choice");
    choice.parent = Some(r("@d"));
    let mut line = create("dialogue-line");
    line.parent = Some(r("@d"));
    line.speaker = Some(r("placement:spawn"));
    let mut doc = open();
    let mut fresh = fresh_ids();
    apply_ops(
        &mut doc,
        &[Op::Create(dialogue), Op::Create(choice), Op::Create(line)],
        &mut fresh,
    )
    .expect("the recipes apply");
    for (node, body) in [
        (200, DialogueBody::Jump { target: id(102) }),
        (201, DialogueBody::Link { target: id(100) }),
    ] {
        doc.apply(EditCommand::InsertValue {
            target: EditTarget::Object(id(100)),
            pointer: "/nodes/-".to_owned(),
            value: canonical_json(&DialogueNode { id: id(node), body }).expect("a node"),
        })
        .expect("the node is inserted");
    }
    doc
}

fn connect_ids(from: u128, to: u128) -> [Op; 1] {
    [Op::Connect(ConnectOp {
        from: Ref::Id(id(from)),
        to: Ref::Id(id(to)),
    })]
}

/// B-W4: a jump writes `/body/target` of a node, a link writes
/// `/body/target` of a dialogue, and a choice writes `/body/next`.
#[test]
fn connect_jump_link_and_choice() {
    let doc = with_jump_and_link();

    // Jump -> node.
    assert_eq!(
        commands(&doc, &connect_ids(200, 104)),
        vec![EditCommand::SetValue {
            target: EditTarget::Object(id(200)),
            pointer: "/body/target".to_owned(),
            value: quoted(&id(104).to_string()),
        }]
    );
    // Link -> dialogue.
    assert_eq!(
        commands(&doc, &connect_ids(201, 100)),
        vec![EditCommand::SetValue {
            target: EditTarget::Object(id(201)),
            pointer: "/body/target".to_owned(),
            value: quoted(&id(100).to_string()),
        }]
    );
    // Choice -> node.
    assert_eq!(
        commands(&doc, &connect_ids(103, 104)),
        vec![EditCommand::SetValue {
            target: EditTarget::Object(id(103)),
            pointer: "/body/next".to_owned(),
            value: quoted(&id(104).to_string()),
        }]
    );

    // A jump continues to a node, never to a dialogue.
    let error = refused(&doc, &connect_ids(200, 100));
    assert_eq!(error.code, OpCode::WrongRefKind);
    assert_eq!(error.pointer, "/ops/0/to");
    // A link continues to a dialogue, never to a node.
    let error = refused(&doc, &connect_ids(201, 104));
    assert_eq!(error.code, OpCode::WrongRefKind);
    assert_eq!(error.pointer, "/ops/0/to");
    // A choice continues to a node, never to a dialogue.
    let error = refused(&doc, &connect_ids(103, 100));
    assert_eq!(error.code, OpCode::WrongRefKind);
    assert_eq!(error.pointer, "/ops/0/to");

    // The writes apply and leave the document as authored.
    let mut applied = doc.clone();
    let mut fresh = fresh_ids();
    apply_ops(&mut applied, &connect_ids(200, 104), &mut fresh).expect("applies");
    apply_ops(&mut applied, &connect_ids(103, 104), &mut fresh).expect("applies");
    let Some(crpg_data::Document::Dialogue(stored)) = applied
        .campaign()
        .documents
        .get(&sp("dialogue/d.json"))
        .cloned()
    else {
        panic!("a dialogue");
    };
    let body = |node: u128| {
        stored
            .nodes
            .iter()
            .find(|n| n.id == id(node))
            .map(|n| n.body.clone())
    };
    assert_eq!(body(200), Some(DialogueBody::Jump { target: id(104) }));
    assert!(matches!(
        body(103),
        Some(DialogueBody::PlayerChoice { next, .. }) if next == id(104)
    ));
}
