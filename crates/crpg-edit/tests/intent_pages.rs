//! T103f `tests/intent_pages.rs`: the `on` operation (B-E1–B-E3, T053 B-10) on
//! the valid fixture with `fresh(100)`.

mod support;

use std::collections::BTreeMap;

use crpg_core::Ulid;
use crpg_data::{
    canonical_json, ActionCall, DataValue, DiagnosticCode, Document, Edge, EventGraph, JsonValue,
    Node, NodeBody, Port, Severity, Subject, Trigger, TriggersDocument,
};
use crpg_edit::{
    apply_ops, compile, parse_plan, write_plan, CampaignDocument, ChangeKind, CreateOp,
    EditCommand, EditTarget, OnOp, Op, OpCode, OpError, PageCall, PageStep, PageTrigger,
    PathChange, Ref, RenameOp,
};
use support::*;

/// `fresh(100)`.
fn fresh_ids() -> impl Iterator<Item = Ulid> {
    (100_u128..).map(id)
}

/// The `on` page `wait_page(slug)` with page id `n` and wait node id `n + 1`.
fn wait_graph(n: u128, slug: &str) -> EventGraph {
    EventGraph {
        id: id(n),
        slug: slug.to_owned(),
        name: format!("graph.{slug}"),
        note: None,
        entry: Trigger::Death {
            subject: Some(Subject::Placement { target: id(5) }),
        },
        start: id(n + 1),
        nodes: vec![node(n + 1, NodeBody::Wait { ticks: 1 })],
        edges: vec![],
        locals: vec![],
    }
}

/// `wait_page(slug)`: one wait page with no area, slug `slug`.
fn wait_page(slug: &str) -> Op {
    Op::On(wait_page_op(slug))
}

fn wait_page_op(slug: &str) -> OnOp {
    OnOp {
        slug: Some(slug.to_owned()),
        ..on(death_of("placement:spawn"), vec![], vec![PageStep::Wait(1)])
    }
}

/// The graphs of `areas/start/triggers.json` after applying `ops` to a copy of `doc`.
fn graphs_after(doc: &CampaignDocument, ops: &[Op]) -> Vec<EventGraph> {
    let mut copy = doc.clone();
    let mut fresh = fresh_ids();
    apply_ops(&mut copy, ops, &mut fresh).expect("applies");
    match &copy.campaign().documents[&sp("areas/start/triggers.json")] {
        Document::Triggers(triggers) => triggers.graphs.clone(),
        _ => panic!("a triggers document"),
    }
}

/// A standalone graph at `scripts/graphs/foo.json` whose slug is `bar`.
fn standalone_bar() -> EditCommand {
    EditCommand::CreateDocument {
        path: sp("scripts/graphs/foo.json"),
        document: Document::Graph(EventGraph {
            id: id(60),
            slug: "bar".to_owned(),
            name: "graph.bar".to_owned(),
            note: None,
            entry: Trigger::AreaEnter,
            start: id(61),
            nodes: vec![node(61, NodeBody::Wait { ticks: 1 })],
            edges: vec![],
            locals: vec![],
        }),
    }
}

/// The fixture with the campaign entry area set to `area`.
fn with_entry_area(area: Ulid) -> CampaignDocument {
    let mut doc = open();
    doc.apply(EditCommand::SetValue {
        target: EditTarget::Document(sp("campaign.json")),
        pointer: "/entry/area".to_owned(),
        value: json_str(&area.to_string()),
    })
    .expect("sets the entry area");
    doc
}

fn r(text: &str) -> Ref {
    Ref::parse(text).expect("a reference")
}

fn quoted(text: &str) -> Vec<u8> {
    format!("\"{text}\"\n").into_bytes()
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

fn fails(ops: &[Op]) -> OpError {
    refused(&open(), ops)
}

/// Asserts every field of an `OpError` that is not an `edit`.
fn assert_error(
    error: &OpError,
    op: usize,
    code: OpCode,
    pointer: &str,
    message: &str,
    hint: &str,
) {
    assert_eq!(error.code, code, "{error}");
    assert_eq!(error.op, op, "{error}");
    assert_eq!(error.pointer, pointer, "{error}");
    assert_eq!(error.message, message, "{error}");
    assert_eq!(error.hint.as_deref(), Some(hint), "{error}");
    assert_eq!(error.edit, None, "{error}");
}

fn locale_set(key: &str, text: &str) -> EditCommand {
    EditCommand::SetValue {
        target: EditTarget::Document(sp("locale/en.json")),
        pointer: format!("/strings/{key}"),
        value: quoted(text),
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

/// `create quest as <handle> slug <handle>`.
fn quest(handle: &str) -> Op {
    let mut op = create("quest");
    op.handle = Some(handle.to_owned());
    op.slug = Some(handle.to_owned());
    Op::Create(op)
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

fn death_of(subject: &str) -> PageTrigger {
    PageTrigger {
        subject: Some(r(subject)),
        ..trigger("death")
    }
}

fn state_change(quest: &str, state: &str) -> PageTrigger {
    PageTrigger {
        quest: Some(r(quest)),
        state: Some(r(state)),
        ..trigger("quest_state_change")
    }
}

/// One call with `quest` and `state` arguments written as references.
fn call(id: &str, quest: &str, state: &str) -> PageCall {
    PageCall {
        call: id.to_owned(),
        args: BTreeMap::from([
            ("quest".to_owned(), JsonValue::Text(quest.to_owned())),
            ("state".to_owned(), JsonValue::Text(state.to_owned())),
        ]),
    }
}

fn set_state(quest: &str, state: &str) -> PageStep {
    PageStep::Call(call("quest.set", quest, state))
}

/// An `on` with only `when`, `if` and `do`.
fn on(when: PageTrigger, checks: Vec<PageCall>, steps: Vec<PageStep>) -> OnOp {
    OnOp {
        handle: None,
        slug: None,
        name: None,
        area: None,
        when,
        checks,
        steps,
    }
}

/// `on` named `slug`, doing one `quest.set @main @main.completed`.
fn simple(slug: &str, when: PageTrigger) -> OnOp {
    OnOp {
        slug: Some(slug.to_owned()),
        ..on(when, vec![], vec![set_state("@main", "@main.completed")])
    }
}

fn object_ref(n: u128) -> DataValue {
    DataValue::ObjectRef(id(n))
}

fn quest_args(quest: u128, state: u128) -> BTreeMap<String, DataValue> {
    BTreeMap::from([
        ("quest".to_owned(), object_ref(quest)),
        ("state".to_owned(), object_ref(state)),
    ])
}

fn action(call: &str, quest: u128, state: u128) -> NodeBody {
    NodeBody::Action {
        call: ActionCall {
            action_id: call.to_owned(),
            args: quest_args(quest, state),
        },
    }
}

fn node(n: u128, body: NodeBody) -> Node {
    Node { id: id(n), body }
}

fn edge(from: u128, port: Port, to: u128) -> Edge {
    Edge {
        from: id(from),
        port,
        to: id(to),
    }
}

/// The page B-E3 describes for the parity case f.
fn goblin_dies() -> EventGraph {
    EventGraph {
        id: id(103),
        slug: "goblin-dies".to_owned(),
        name: "graph.goblin-dies".to_owned(),
        note: None,
        entry: Trigger::Death {
            subject: Some(Subject::Placement { target: id(5) }),
        },
        start: id(104),
        nodes: vec![
            node(
                104,
                NodeBody::Check {
                    call: ActionCall {
                        action_id: "quest.is".to_owned(),
                        args: quest_args(100, 101),
                    },
                },
            ),
            node(105, action("quest.set", 100, 102)),
            node(106, NodeBody::Wait { ticks: 3 }),
        ],
        edges: vec![edge(104, Port::True, 105), edge(105, Port::Next, 106)],
        locals: Vec::new(),
    }
}

/// The parity case f.
fn case_f() -> Vec<Op> {
    vec![
        quest("main"),
        Op::On(OnOp {
            slug: Some("goblin-dies".to_owned()),
            ..on(
                death_of("placement:spawn"),
                vec![call("quest.is", "@main", "@main.started")],
                vec![set_state("@main", "@main.completed"), PageStep::Wait(3)],
            )
        }),
    ]
}

#[test]
fn death_page() {
    let doc = open();
    let all = commands(&doc, &case_f());
    let tail = &all[all.len() - 2..];
    assert_eq!(
        tail,
        [
            EditCommand::InsertValue {
                target: EditTarget::Document(sp("areas/start/triggers.json")),
                pointer: "/graphs/-".to_owned(),
                value: canonical_json(&goblin_dies()).unwrap(),
            },
            locale_set("graph.goblin-dies", "goblin-dies"),
        ]
    );

    let mut applied = open();
    let mut fresh = fresh_ids();
    let receipt = apply_ops(&mut applied, &case_f(), &mut fresh).expect("applies");
    assert_eq!(receipt.receipt.diagnostics, vec![]);
    // The ids are drawn page first, then the check, then each step; the next
    // id is the one after all of them (quest 3 + page 1 + check 1 + steps 2).
    assert_eq!(fresh.next(), Some(id(107)));
    assert_eq!(
        receipt.handles,
        BTreeMap::from([
            ("main".to_owned(), id(100)),
            ("main.completed".to_owned(), id(102)),
            ("main.started".to_owned(), id(101)),
        ])
    );
    assert!(!applied
        .canonical_files()
        .contains_key(&sp("scripts/graphs/goblin-dies.json")));
    let graphs = graphs_after(&open(), &case_f());
    assert_eq!(graphs.len(), 2);
    assert_eq!(graphs[0].id, id(6));
    assert_eq!(graphs[1], goblin_dies());
}

#[test]
fn death_page_in_an_area() {
    let doc = open();
    let mut ops = case_f();
    let Op::On(page) = &mut ops[1] else {
        panic!("an on");
    };
    page.area = Some(r("area:start"));
    let all = commands(&doc, &ops);
    assert_eq!(
        all[all.len() - 2..],
        [
            EditCommand::InsertValue {
                target: EditTarget::Document(sp("areas/start/triggers.json")),
                pointer: "/graphs/-".to_owned(),
                value: canonical_json(&goblin_dies()).unwrap(),
            },
            locale_set("graph.goblin-dies", "goblin-dies"),
        ]
    );
    let mut applied = open();
    let mut fresh = fresh_ids();
    let receipt = apply_ops(&mut applied, &ops, &mut fresh).expect("applies");
    assert_eq!(receipt.receipt.diagnostics, vec![]);
    assert!(!applied
        .canonical_files()
        .contains_key(&sp("scripts/graphs/goblin-dies.json")));
}

#[test]
fn an_area_without_triggers_gets_a_document() {
    // The new area `cave` has no `triggers.json`: the page creates it.
    let mut cave = create("area");
    cave.handle = Some("cave".to_owned());
    cave.slug = Some("cave".to_owned());
    let page = OnOp {
        slug: Some("boom".to_owned()),
        area: Some(r("@cave")),
        ..on(
            PageTrigger {
                any: true,
                ..trigger("death")
            },
            vec![],
            vec![set_state("@main", "@main.started")],
        )
    };
    let ops = [Op::Create(cave), quest("main"), Op::On(page)];
    let all = commands(&open(), &ops);
    // area 100, quest 101..103, page 104, action 105.
    let expected = EventGraph {
        id: id(104),
        slug: "boom".to_owned(),
        name: "graph.boom".to_owned(),
        note: None,
        entry: Trigger::Death {
            subject: Some(Subject::Any),
        },
        start: id(105),
        nodes: vec![node(105, action("quest.set", 101, 102))],
        edges: vec![],
        locals: vec![],
    };
    assert_eq!(
        all[all.len() - 2..],
        [
            EditCommand::CreateDocument {
                path: sp("areas/cave/triggers.json"),
                document: Document::Triggers(TriggersDocument {
                    area: id(100),
                    graphs: vec![expected],
                    note: None,
                }),
            },
            locale_set("graph.boom", "boom"),
        ]
    );
    let mut applied = open();
    let mut fresh = fresh_ids();
    let receipt = apply_ops(&mut applied, &ops, &mut fresh).expect("applies");
    assert_eq!(receipt.receipt.diagnostics, vec![]);

    // A second page in the same area is inserted into the document the first
    // one created (the stage already holds it).
    let second = OnOp {
        slug: Some("again".to_owned()),
        area: Some(r("@cave")),
        ..on(
            PageTrigger {
                any: true,
                ..trigger("death")
            },
            vec![],
            vec![set_state("@main", "@main.started")],
        )
    };
    let both = [
        ops[0].clone(),
        ops[1].clone(),
        ops[2].clone(),
        Op::On(second),
    ];
    let all = commands(&open(), &both);
    let inserts: Vec<&EditCommand> = all
        .iter()
        .filter(|command| matches!(command, EditCommand::InsertValue { pointer, .. } if pointer == "/graphs/-"))
        .collect();
    assert_eq!(inserts.len(), 1);
    let EditCommand::InsertValue { target, .. } = inserts[0] else {
        panic!("an insert");
    };
    assert_eq!(
        *target,
        EditTarget::Document(sp("areas/cave/triggers.json"))
    );
}

#[test]
fn death_any() {
    // T053 Reading 18.
    let page = OnOp {
        slug: Some("a".to_owned()),
        ..on(
            PageTrigger {
                any: true,
                ..trigger("death")
            },
            vec![],
            vec![set_state("@q", "@q.started")],
        )
    };
    let ops = [quest("q"), Op::On(page)];
    let all = commands(&open(), &ops);
    let expected = EventGraph {
        id: id(103),
        slug: "a".to_owned(),
        name: "graph.a".to_owned(),
        note: None,
        entry: Trigger::Death {
            subject: Some(Subject::Any),
        },
        start: id(104),
        nodes: vec![node(104, action("quest.set", 100, 101))],
        edges: vec![],
        locals: vec![],
    };
    assert_eq!(
        all[all.len() - 2..],
        [
            EditCommand::InsertValue {
                target: EditTarget::Document(sp("areas/start/triggers.json")),
                pointer: "/graphs/-".to_owned(),
                value: canonical_json(&expected).unwrap(),
            },
            locale_set("graph.a", "a"),
        ]
    );
    let mut doc = open();
    let mut fresh = fresh_ids();
    let receipt = apply_ops(&mut doc, &ops, &mut fresh).expect("applies");
    assert_eq!(receipt.receipt.diagnostics, vec![]);

    // The plan form parses to `any: true` and is written back; `any: false`
    // is omitted.
    let plan = br#"{"schema":"crpg.plan/1","ops":[{"op":"on","slug":"a","when":{"trigger":"death","any":true},"do":[{"call":"quest.set","quest":"@q","state":"@q.started"}]}]}"#;
    let parsed = parse_plan(plan).unwrap();
    let Op::On(read) = &parsed[0] else {
        panic!("an on");
    };
    assert!(read.when.any);
    assert_eq!(read.when.tag, None);
    assert_eq!(read.when.subject, None);
    let written = String::from_utf8(write_plan(&parsed).unwrap()).unwrap();
    assert!(written.contains("\"any\": true"), "{written}");
    assert_eq!(parse_plan(written.as_bytes()).unwrap(), parsed);

    let off = br#"{"schema":"crpg.plan/1","ops":[{"op":"on","when":{"trigger":"death","any":false,"tag":"wolfpack"},"do":[{"wait":1}]}]}"#;
    let parsed = parse_plan(off).unwrap();
    let Op::On(read) = &parsed[0] else {
        panic!("an on");
    };
    assert!(!read.when.any);
    let written = String::from_utf8(write_plan(&parsed).unwrap()).unwrap();
    assert!(!written.contains("any"), "{written}");
    assert!(written.contains("wolfpack"), "{written}");
}

#[test]
fn death_subjects() {
    // A placement is a `Placement` subject; a creature, an item and a prop
    // are `Prefab` subjects; a tag is a `Tag` subject, whatever the tag.
    let mut item = create("item");
    item.handle = Some("sword".to_owned());
    item.slug = Some("sword".to_owned());
    let mut prop = create("prop");
    prop.handle = Some("barrel".to_owned());
    prop.slug = Some("barrel".to_owned());
    // item 100, prop 101, quest 102..104, page 105, action 106.
    let cases: [(PageTrigger, Subject); 6] = [
        (
            death_of("placement:spawn"),
            Subject::Placement { target: id(5) },
        ),
        (
            death_of("creature:creature"),
            Subject::Prefab { target: id(4) },
        ),
        (death_of("@sword"), Subject::Prefab { target: id(100) }),
        (death_of("@barrel"), Subject::Prefab { target: id(101) }),
        (
            PageTrigger {
                tag: Some("wolfpack".to_owned()),
                ..trigger("death")
            },
            Subject::Tag {
                tag: "wolfpack".to_owned(),
            },
        ),
        (
            // `any: false` and an empty tag count as not given.
            PageTrigger {
                subject: Some(r("@sword")),
                tag: Some(String::new()),
                any: false,
                ..trigger("death")
            },
            Subject::Prefab { target: id(100) },
        ),
    ];
    for (when, subject) in cases {
        let ops = [
            Op::Create(item.clone()),
            Op::Create(prop.clone()),
            quest("main"),
            Op::On(simple("page", when)),
        ];
        let graphs = graphs_after(&open(), &ops);
        let page = graphs.last().expect("a page");
        assert_eq!(
            page.entry,
            Trigger::Death {
                subject: Some(subject.clone())
            },
            "{subject:?}"
        );
    }
}

#[test]
fn quest_state_change_page() {
    let page = OnOp {
        slug: Some("moved".to_owned()),
        name: Some("Quest moved".to_owned()),
        ..on(
            state_change("@main", "@main.completed"),
            vec![],
            vec![set_state("@main", "@main.started")],
        )
    };
    let ops = [quest("main"), Op::On(page)];
    let all = commands(&open(), &ops);
    let expected = EventGraph {
        id: id(103),
        slug: "moved".to_owned(),
        name: "graph.moved".to_owned(),
        note: None,
        entry: Trigger::QuestStateChange {
            quest: Some(id(100)),
            state: Some(id(102)),
        },
        start: id(104),
        nodes: vec![node(104, action("quest.set", 100, 101))],
        edges: vec![],
        locals: vec![],
    };
    assert_eq!(
        all[all.len() - 2..],
        [
            EditCommand::InsertValue {
                target: EditTarget::Document(sp("areas/start/triggers.json")),
                pointer: "/graphs/-".to_owned(),
                value: canonical_json(&expected).unwrap(),
            },
            // The text is the `name`, under the key from the slug.
            locale_set("graph.moved", "Quest moved"),
        ]
    );
    let mut doc = open();
    let mut fresh = fresh_ids();
    let receipt = apply_ops(&mut doc, &ops, &mut fresh).expect("applies");
    assert_eq!(receipt.receipt.diagnostics, vec![]);
}

#[test]
fn page_shapes() {
    // B-10: no checks: `start` is the first action; waits are nodes; actions
    // and waits are chained by `next`; the last check goes `true` to the first
    // step; no `false` edges.
    let two_checks = OnOp {
        slug: Some("shape".to_owned()),
        ..on(
            death_of("placement:spawn"),
            vec![
                call("quest.is", "@main", "@main.started"),
                call("quest.is", "@main", "@main.completed"),
            ],
            vec![
                PageStep::Wait(0),
                set_state("@main", "@main.completed"),
                PageStep::Wait(u64::MAX),
            ],
        )
    };
    let ops = [quest("main"), Op::On(two_checks)];
    let graphs = graphs_after(&open(), &ops);
    let page = graphs.last().expect("a page");
    // quest 100..102, page 103, checks 104 105, steps 106 107 108.
    assert_eq!(page.id, id(103));
    assert_eq!(page.start, id(104));
    let check = |n: u128, state: u128| {
        node(
            n,
            NodeBody::Check {
                call: ActionCall {
                    action_id: "quest.is".to_owned(),
                    args: quest_args(100, state),
                },
            },
        )
    };
    assert_eq!(
        page.nodes,
        vec![
            check(104, 101),
            check(105, 102),
            node(106, NodeBody::Wait { ticks: 0 }),
            node(107, action("quest.set", 100, 102)),
            node(108, NodeBody::Wait { ticks: u64::MAX }),
        ]
    );
    assert_eq!(
        page.edges,
        vec![
            edge(104, Port::True, 105),
            edge(105, Port::True, 106),
            edge(106, Port::Next, 107),
            edge(107, Port::Next, 108),
        ]
    );
    assert_eq!(page.locals, vec![]);

    // A page of one wait: `start` is the wait, and there are no edges.
    let only_wait = OnOp {
        slug: Some("w".to_owned()),
        ..on(death_of("placement:spawn"), vec![], vec![PageStep::Wait(2)])
    };
    let graphs = graphs_after(&open(), &[Op::On(only_wait)]);
    let page = graphs.last().expect("a page");
    assert_eq!(page.start, id(101));
    assert_eq!(page.nodes, vec![node(101, NodeBody::Wait { ticks: 2 })]);
    assert_eq!(page.edges, vec![]);
}

#[test]
fn names_and_handles() {
    // Neither `as` nor `slug`: the slug is `graph`, then `graph-2`.
    let anonymous = || {
        Op::On(on(
            death_of("placement:spawn"),
            vec![],
            vec![PageStep::Wait(1)],
        ))
    };
    let all = commands(&open(), &[anonymous(), anonymous()]);
    assert_eq!(all.len(), 4);
    assert_eq!(
        all[0],
        EditCommand::InsertValue {
            target: EditTarget::Document(sp("areas/start/triggers.json")),
            pointer: "/graphs/-".to_owned(),
            value: canonical_json(&wait_graph(100, "graph")).unwrap(),
        }
    );
    assert_eq!(all[1], locale_set("graph.graph", "graph"));
    assert_eq!(
        all[2],
        EditCommand::InsertValue {
            target: EditTarget::Document(sp("areas/start/triggers.json")),
            pointer: "/graphs/-".to_owned(),
            value: canonical_json(&wait_graph(102, "graph-2")).unwrap(),
        }
    );
    assert_eq!(all[3], locale_set("graph.graph-2", "graph-2"));

    // `as` names the page and binds its id; with no slug the slug is the name.
    let named = OnOp {
        handle: Some("boom".to_owned()),
        ..on(death_of("placement:spawn"), vec![], vec![PageStep::Wait(1)])
    };
    let mut doc = open();
    let mut fresh = fresh_ids();
    let receipt = apply_ops(&mut doc, &[Op::On(named.clone())], &mut fresh).unwrap();
    assert_eq!(
        receipt.handles,
        BTreeMap::from([("boom".to_owned(), id(100))])
    );
    assert!(!doc
        .canonical_files()
        .contains_key(&sp("scripts/graphs/boom.json")));
    let graphs = graphs_after(&open(), &[Op::On(named)]);
    let page = graphs.last().expect("a page");
    assert_eq!(page.id, id(100));
    assert_eq!(page.slug, "boom");
    // A page can be addressed by its handle afterwards.
    let again = [
        Op::On(OnOp {
            handle: Some("boom".to_owned()),
            ..on(death_of("placement:spawn"), vec![], vec![PageStep::Wait(1)])
        }),
        Op::Rename(crpg_edit::RenameOp {
            what: r("@boom"),
            slug: None,
            name: Some("Boom".to_owned()),
        }),
    ];
    let all = commands(&open(), &again);
    assert_eq!(all.last(), Some(&locale_set("graph.boom", "Boom")));

    // The text write: the `name`, else the slug.
    let spelled = OnOp {
        slug: Some("s".to_owned()),
        name: Some("Goblin dies".to_owned()),
        ..on(death_of("placement:spawn"), vec![], vec![PageStep::Wait(1)])
    };
    let all = commands(&open(), &[Op::On(spelled)]);
    assert_eq!(all[1], locale_set("graph.s", "Goblin dies"));
}

#[test]
fn a_taken_key_gets_a_suffix() {
    let mut doc = open();
    let mut fresh = fresh_ids();
    doc.apply(EditCommand::SetValue {
        target: EditTarget::Document(sp("locale/en.json")),
        pointer: "/strings/graph.x".to_owned(),
        value: quoted("taken"),
    })
    .unwrap();
    let page = OnOp {
        slug: Some("x".to_owned()),
        ..on(death_of("placement:spawn"), vec![], vec![PageStep::Wait(1)])
    };
    let compiled = compile(&doc, &[Op::On(page.clone())], &mut fresh).unwrap();
    let graphs = graphs_after(&doc, &[Op::On(page)]);
    assert_eq!(graphs.last().expect("a page").name, "graph.x-2");
    assert_eq!(compiled.commands[1], locale_set("graph.x-2", "x"));
}

#[test]
fn short_names_are_checked() {
    let page = |slug: Option<&str>, handle: Option<&str>| {
        Op::On(OnOp {
            slug: slug.map(str::to_owned),
            handle: handle.map(str::to_owned),
            ..on(death_of("placement:spawn"), vec![], vec![PageStep::Wait(1)])
        })
    };
    // An explicit slug that is not a short name.
    let error = fails(&[page(Some("Bad Slug"), None)]);
    assert_error(
        &error,
        0,
        OpCode::BadValue,
        "/ops/0/slug",
        "slug is not a short name: lowercase letters, digits and single hyphens",
        "on with a slug of lowercase letters, digits and single hyphens",
    );
    // An explicit slug a graph already has (the fixture's `on-enter`).
    let error = fails(&[page(Some("on-enter"), None)]);
    assert_error(
        &error,
        0,
        OpCode::BadValue,
        "/ops/0/slug",
        "a graph with short name on-enter already exists",
        "on with a short name no other graph uses",
    );
    // The same slug twice in one list: the stage holds the first.
    let error = fails(&[page(Some("twice"), None), page(Some("twice"), None)]);
    assert_eq!(error.op, 1);
    assert_eq!(error.pointer, "/ops/1/slug");
    assert_eq!(error.code, OpCode::BadValue);
    // A bad `as` name (B-C4), and a reused one.
    let error = fails(&[page(None, Some("Bad Name"))]);
    assert_error(
        &error,
        0,
        OpCode::BadValue,
        "/ops/0/as",
        "as is not a short name: lowercase letters, digits and single hyphens",
        "on with an as name of lowercase letters, digits and single hyphens",
    );
    let mut creature = create("creature");
    creature.handle = Some("g".to_owned());
    let error = fails(&[Op::Create(creature), page(None, Some("g"))]);
    assert_error(
        &error,
        1,
        OpCode::HandleReused,
        "/ops/1/as",
        "@g is already bound in this list",
        "on with another as name",
    );

    // A standalone graph is only its own slug: a graph stored at
    // `scripts/graphs/foo.json` under another slug blocks `bar` only, and a
    // no-area page named `foo` goes into the entry area's `triggers.json`.
    let mut doc = open();
    doc.apply(standalone_bar()).unwrap();
    let mut fresh = fresh_ids();
    let compiled = compile(&doc, &[page(Some("foo"), None)], &mut fresh).unwrap();
    let EditCommand::InsertValue {
        target, pointer, ..
    } = &compiled.commands[0]
    else {
        panic!("an insert");
    };
    assert_eq!(
        *target,
        EditTarget::Document(sp("areas/start/triggers.json"))
    );
    assert_eq!(pointer, "/graphs/-");
    let graphs = graphs_after(&doc, &[page(Some("foo"), None)]);
    assert_eq!(graphs.last().expect("a page").slug, "foo");
    let mut fresh = fresh_ids();
    let compiled = compile(&doc, &[page(None, Some("foo"))], &mut fresh).unwrap();
    let EditCommand::InsertValue {
        target, pointer, ..
    } = &compiled.commands[0]
    else {
        panic!("an insert");
    };
    assert_eq!(
        *target,
        EditTarget::Document(sp("areas/start/triggers.json"))
    );
    assert_eq!(pointer, "/graphs/-");
    let graphs = graphs_after(&doc, &[page(None, Some("foo"))]);
    assert_eq!(graphs.last().expect("a page").slug, "foo");
    // An area page lives in `triggers.json`: the path does not matter.
    let in_area = Op::On(OnOp {
        slug: Some("foo".to_owned()),
        area: Some(r("area:start")),
        ..on(death_of("placement:spawn"), vec![], vec![PageStep::Wait(1)])
    });
    let mut fresh = fresh_ids();
    compile(&doc, &[in_area], &mut fresh).expect("an area page may be named foo");
}

#[test]
fn page_refusals() {
    let subject = |text: &str| death_of(text);
    let wait = || vec![PageStep::Wait(1)];
    let exactly_one = "a death page needs exactly one of subject, tag or any";
    let one_hint = "on with exactly one of subject, tag or any";

    // An unknown trigger.
    let error = fails(&[Op::On(on(trigger("explode"), vec![], wait()))]);
    assert_error(
        &error,
        0,
        OpCode::UnknownKind,
        "/ops/0/when/trigger",
        "unknown trigger explode",
        "on with trigger death or quest_state_change",
    );

    // A death page needs exactly one of subject, tag or any.
    let both = PageTrigger {
        tag: Some("wolfpack".to_owned()),
        ..subject("placement:spawn")
    };
    let tag_and_any = PageTrigger {
        tag: Some("wolfpack".to_owned()),
        any: true,
        ..trigger("death")
    };
    let all_three = PageTrigger {
        any: true,
        ..both.clone()
    };
    let none = trigger("death");
    let any_false = PageTrigger {
        any: false,
        ..trigger("death")
    };
    let empty_tag = PageTrigger {
        tag: Some(String::new()),
        ..trigger("death")
    };
    for when in [both, tag_and_any, all_three, none, any_false, empty_tag] {
        let error = fails(&[Op::On(on(when, vec![], wait()))]);
        assert_error(
            &error,
            0,
            OpCode::BadValue,
            "/ops/0/when",
            exactly_one,
            one_hint,
        );
    }

    // A subject of the wrong kind.
    let error = fails(&[Op::On(on(subject("area:start"), vec![], wait()))]);
    assert_error(
        &error,
        0,
        OpCode::WrongRefKind,
        "/ops/0/when/subject",
        "area:start is of kind area; expected placement, creature, item or prop",
        "on with a reference to placement, creature, item or prop",
    );
    // A subject that names nothing.
    let error = fails(&[Op::On(on(subject("placement:nosuch"), vec![], wait()))]);
    assert_error(
        &error,
        0,
        OpCode::UnknownRef,
        "/ops/0/when/subject",
        "no placement with short name nosuch",
        "create the placement first, or rename one to nosuch",
    );

    // A `when` member the trigger does not take.
    let hint_death = "on with one of its members: trigger, subject, tag or any";
    let hint_quest = "on with one of its members: trigger, quest or state";
    let quest_on_death = PageTrigger {
        any: true,
        quest: Some(r("@main")),
        ..trigger("death")
    };
    let error = fails(&[quest("main"), Op::On(on(quest_on_death, vec![], wait()))]);
    assert_error(
        &error,
        1,
        OpCode::UnknownField,
        "/ops/1/when/quest",
        "on has no member quest",
        hint_death,
    );
    let state_on_death = PageTrigger {
        any: true,
        state: Some(r("@main.started")),
        ..trigger("death")
    };
    let error = fails(&[quest("main"), Op::On(on(state_on_death, vec![], wait()))]);
    assert_error(
        &error,
        1,
        OpCode::UnknownField,
        "/ops/1/when/state",
        "on has no member state",
        hint_death,
    );
    for (extra, member) in [
        (
            PageTrigger {
                any: true,
                ..state_change("@main", "@main.started")
            },
            "any",
        ),
        (
            PageTrigger {
                tag: Some("wolfpack".to_owned()),
                ..state_change("@main", "@main.started")
            },
            "tag",
        ),
        (
            PageTrigger {
                subject: Some(r("placement:spawn")),
                ..state_change("@main", "@main.started")
            },
            "subject",
        ),
    ] {
        let error = fails(&[quest("main"), Op::On(on(extra, vec![], wait()))]);
        assert_error(
            &error,
            1,
            OpCode::UnknownField,
            &format!("/ops/1/when/{member}"),
            &format!("on has no member {member}"),
            hint_quest,
        );
    }
    // `any: true` with neither quest nor state is still the foreign member.
    let bare_any = PageTrigger {
        any: true,
        ..trigger("quest_state_change")
    };
    let error = fails(&[Op::On(on(bare_any, vec![], wait()))]);
    assert_eq!(error.code, OpCode::UnknownField);
    assert_eq!(error.pointer, "/ops/0/when/any");
    assert_eq!(error.message, "on has no member any");

    // `quest_state_change` needs both a quest and a state of it.
    let no_quest = PageTrigger {
        state: Some(r("@main.started")),
        ..trigger("quest_state_change")
    };
    let error = fails(&[quest("main"), Op::On(on(no_quest, vec![], wait()))]);
    assert_error(
        &error,
        1,
        OpCode::BadValue,
        "/ops/1/when/quest",
        "on needs quest",
        "on with quest, a reference to a quest",
    );
    let no_state = PageTrigger {
        quest: Some(r("@main")),
        ..trigger("quest_state_change")
    };
    let error = fails(&[quest("main"), Op::On(on(no_state, vec![], wait()))]);
    assert_error(
        &error,
        1,
        OpCode::BadValue,
        "/ops/1/when/state",
        "on needs state",
        "on with state, a reference to a state of the quest",
    );
    let creature_quest = state_change("creature:creature", "@main.started");
    let error = fails(&[quest("main"), Op::On(on(creature_quest, vec![], wait()))]);
    assert_error(
        &error,
        1,
        OpCode::WrongRefKind,
        "/ops/1/when/quest",
        "creature:creature is of kind creature; expected quest",
        "on with a reference to quest",
    );
    let creature_state = state_change("@main", "creature:creature");
    let error = fails(&[quest("main"), Op::On(on(creature_state, vec![], wait()))]);
    assert_error(
        &error,
        1,
        OpCode::WrongRefKind,
        "/ops/1/when/state",
        "creature:creature is of kind creature; expected quest_state",
        "on with a reference to quest_state",
    );
    let elsewhere = state_change("@main", "@other.started");
    let error = fails(&[
        quest("main"),
        quest("other"),
        Op::On(on(elsewhere, vec![], wait())),
    ]);
    assert_error(
        &error,
        2,
        OpCode::BadValue,
        "/ops/2/when/state",
        "@other.started is a state of another quest",
        "on with state, a state of the same quest",
    );

    // `do` has at least one step.
    let error = fails(&[Op::On(on(subject("placement:spawn"), vec![], vec![]))]);
    assert_error(
        &error,
        0,
        OpCode::BadValue,
        "/ops/0/do",
        "on needs do",
        "on with do, at least one call or wait",
    );

    // A check in `do`, an action in `if`, and a call that is neither.
    let error = fails(&[
        quest("main"),
        Op::On(on(
            subject("placement:spawn"),
            vec![],
            vec![
                PageStep::Wait(1),
                PageStep::Call(call("quest.is", "@main", "@main.started")),
            ],
        )),
    ]);
    assert_error(
        &error,
        1,
        OpCode::UnknownKind,
        "/ops/1/do/1/call",
        "unknown action quest.is",
        "on with a do call of: quest.set, or a wait",
    );
    let error = fails(&[
        quest("main"),
        Op::On(on(
            subject("placement:spawn"),
            vec![call("quest.set", "@main", "@main.started")],
            wait(),
        )),
    ]);
    assert_error(
        &error,
        1,
        OpCode::UnknownKind,
        "/ops/1/if/0/call",
        "unknown check quest.set",
        "on with an if call of: quest.is",
    );

    // Control: a tag nothing in the campaign carries is a `Tag` subject.
    let tag = PageTrigger {
        tag: Some("wolfpack".to_owned()),
        ..trigger("death")
    };
    let all = commands(&open(), &[Op::On(on(tag.clone(), vec![], wait()))]);
    assert_eq!(
        all[0],
        EditCommand::InsertValue {
            target: EditTarget::Document(sp("areas/start/triggers.json")),
            pointer: "/graphs/-".to_owned(),
            value: canonical_json(&EventGraph {
                id: id(100),
                slug: "graph".to_owned(),
                name: "graph.graph".to_owned(),
                note: None,
                entry: Trigger::Death {
                    subject: Some(Subject::Tag {
                        tag: "wolfpack".to_owned()
                    })
                },
                start: id(101),
                nodes: vec![node(101, NodeBody::Wait { ticks: 1 })],
                edges: vec![],
                locals: vec![],
            })
            .unwrap(),
        }
    );
    let graphs = graphs_after(&open(), &[Op::On(on(tag, vec![], wait()))]);
    let page = graphs.last().expect("a page");
    assert_eq!(
        page.entry,
        Trigger::Death {
            subject: Some(Subject::Tag {
                tag: "wolfpack".to_owned()
            })
        }
    );

    // An area that is not an area.
    let error = fails(&[Op::On(OnOp {
        area: Some(r("creature:creature")),
        ..on(subject("placement:spawn"), vec![], wait())
    })]);
    assert_error(
        &error,
        0,
        OpCode::WrongRefKind,
        "/ops/0/area",
        "creature:creature is of kind creature; expected area",
        "on with a reference to area",
    );
}

#[test]
fn argument_refusals() {
    let with_args = |args: Vec<(&str, JsonValue)>| {
        let call = PageCall {
            call: "quest.set".to_owned(),
            args: args
                .into_iter()
                .map(|(key, value)| (key.to_owned(), value))
                .collect(),
        };
        [
            quest("main"),
            quest("other"),
            Op::On(on(
                death_of("placement:spawn"),
                vec![],
                vec![PageStep::Wait(1), PageStep::Call(call)],
            )),
        ]
    };
    let text = |value: &str| JsonValue::Text(value.to_owned());

    // A member that is not a parameter.
    let error = fails(&with_args(vec![
        ("quest", text("@main")),
        ("state", text("@main.started")),
        ("extra", JsonValue::Integer(1)),
    ]));
    assert_error(
        &error,
        2,
        OpCode::UnknownField,
        "/ops/2/do/1/extra",
        "on has no member extra",
        "on with one of its members: call, quest or state",
    );
    // A required parameter missing (`quest` first, in declaration order).
    let error = fails(&with_args(vec![("state", text("@main.started"))]));
    assert_error(
        &error,
        2,
        OpCode::BadValue,
        "/ops/2/do/1/quest",
        "on needs quest",
        "on with quest, a reference such as @name, <kind>:<slug> or an id",
    );
    let error = fails(&with_args(vec![("quest", text("@main"))]));
    assert_error(
        &error,
        2,
        OpCode::BadValue,
        "/ops/2/do/1/state",
        "on needs state",
        "on with state, a reference such as @name, <kind>:<slug> or an id",
    );
    // An unknown member is reported before a missing parameter.
    let error = fails(&with_args(vec![("zzz", text("@main"))]));
    assert_eq!(error.code, OpCode::UnknownField);
    assert_eq!(error.pointer, "/ops/2/do/1/zzz");
    // Text that is not a reference, and a value that is not text.
    for bad in [text("nonsense"), JsonValue::Integer(5), JsonValue::Null] {
        let error = fails(&with_args(vec![
            ("quest", bad.clone()),
            ("state", text("@main.started")),
        ]));
        assert_error(
            &error,
            2,
            OpCode::BadValue,
            "/ops/2/do/1/quest",
            "expected a reference: @name, <kind>:<slug> or an id",
            "on with a reference such as @name, <kind>:<slug> or an id",
        );
    }
    // A handle nothing bound.
    let error = fails(&with_args(vec![
        ("quest", text("@nope")),
        ("state", text("@main.started")),
    ]));
    assert_error(
        &error,
        2,
        OpCode::UnknownRef,
        "/ops/2/do/1/quest",
        "no handle @nope in this list",
        "create the object first, with as: \"nope\" to refer to it as @nope",
    );
    // `quest` must be a quest; `state` a quest state, of that quest.
    let error = fails(&with_args(vec![
        ("quest", text("creature:creature")),
        ("state", text("@main.started")),
    ]));
    assert_error(
        &error,
        2,
        OpCode::WrongRefKind,
        "/ops/2/do/1/quest",
        "creature:creature is of kind creature; expected quest",
        "on with a reference to quest",
    );
    let error = fails(&with_args(vec![
        ("quest", text("@main")),
        ("state", text("creature:creature")),
    ]));
    assert_error(
        &error,
        2,
        OpCode::WrongRefKind,
        "/ops/2/do/1/state",
        "creature:creature is of kind creature; expected quest_state",
        "on with a reference to quest_state",
    );
    let error = fails(&with_args(vec![
        ("quest", text("@main")),
        ("state", text("@other.started")),
    ]));
    assert_error(
        &error,
        2,
        OpCode::BadValue,
        "/ops/2/do/1/state",
        "@other.started is a state of another quest",
        "on with state, a state of the same quest",
    );
    // Control: a quest and one of its states, by id or slug as well as handle.
    let mut doc = open();
    let mut fresh = fresh_ids();
    apply_ops(
        &mut doc,
        &with_args(vec![
            ("quest", text("quest:main")),
            ("state", text("@main.started")),
        ]),
        &mut fresh,
    )
    .expect("a slug reference to the quest is fine");
    let mut doc = open();
    let mut fresh = fresh_ids();
    apply_ops(
        &mut doc,
        &with_args(vec![
            ("quest", JsonValue::Decimal("0.5".to_owned())),
            ("state", text("@main.started")),
        ]),
        &mut fresh,
    )
    .expect_err("a bare fraction is the string `0.5`, which is no reference");

    // The same refusals sit at `if` for a check.
    let error = fails(&[
        quest("main"),
        Op::On(on(
            death_of("placement:spawn"),
            vec![
                call("quest.is", "@main", "@main.started"),
                call("quest.is", "@main", "creature:creature"),
            ],
            vec![PageStep::Wait(1)],
        )),
    ]);
    assert_error(
        &error,
        1,
        OpCode::WrongRefKind,
        "/ops/1/if/1/state",
        "creature:creature is of kind creature; expected quest_state",
        "on with a reference to quest_state",
    );
}

#[test]
fn member_order() {
    // Each fault is reported only once the ones before it are gone: as, slug,
    // area, when, if, do (W1's member order).
    let mut page = OnOp {
        handle: Some("Bad Name".to_owned()),
        slug: Some("Bad Slug".to_owned()),
        name: None,
        area: Some(r("creature:creature")),
        when: trigger("explode"),
        checks: vec![call("nope", "@x", "@y")],
        steps: vec![],
    };
    let expect = |page: &OnOp, pointer: &str| {
        let error = fails(&[Op::On(page.clone())]);
        assert_eq!(error.pointer, pointer, "{error}");
    };
    expect(&page, "/ops/0/as");
    page.handle = None;
    expect(&page, "/ops/0/slug");
    page.slug = None;
    expect(&page, "/ops/0/area");
    page.area = None;
    expect(&page, "/ops/0/when/trigger");
    page.when = death_of("placement:spawn");
    expect(&page, "/ops/0/if/0/call");
    page.checks.clear();
    expect(&page, "/ops/0/do");
    page.steps.push(PageStep::Wait(1));
    let mut fresh = fresh_ids();
    compile(&open(), &[Op::On(page)], &mut fresh).expect("the last fault gone");
}

#[test]
fn ids_come_after_the_checks_and_are_counted() {
    // A refusal draws no id.
    let mut fresh = fresh_ids();
    let bad = Op::On(on(trigger("explode"), vec![], vec![PageStep::Wait(1)]));
    compile(&open(), &[bad], &mut fresh).expect_err("refused");
    assert_eq!(fresh.next(), Some(id(100)));
    // With no ids at all, the refusal is still the page's own, not exhaustion.
    let bad = Op::On(on(trigger("explode"), vec![], vec![PageStep::Wait(1)]));
    let error = compile(&open(), &[bad], &mut std::iter::empty()).expect_err("refused");
    assert_eq!(error.code, OpCode::UnknownKind);

    // One check and one step need three ids (the page, the check, the step).
    let page = || {
        Op::On(on(
            death_of("placement:spawn"),
            vec![call("quest.is", "@main", "@main.started")],
            vec![set_state("@main", "@main.completed")],
        ))
    };
    let ops = [quest("main"), page()];
    let mut short = (100_u128..105).map(id);
    let error = compile(&open(), &ops, &mut short).expect_err("one id short");
    assert_error(
        &error,
        1,
        OpCode::IdsExhausted,
        "/ops/1",
        "the caller supplied no more new ids",
        "pass more new ids: each created object takes one",
    );
    let mut exact = (100_u128..106).map(id);
    compile(&open(), &ops, &mut exact).expect("exactly enough");
    assert_eq!(exact.next(), None);
}

#[test]
fn one_undo_step() {
    let mut doc = open();
    let before = snapshot(&doc);
    let mut fresh = fresh_ids();
    apply_ops(&mut doc, &case_f(), &mut fresh).unwrap();
    assert_eq!(doc.undo_depth(), 1);
    doc.undo().expect("one undo");
    assert_eq!(doc.canonical_files(), &before.files);
}

#[test]
fn plan_and_typed_agree_on_refusals() {
    // The typed call and the plan give the same error, pointer included.
    let plan = br#"{"schema":"crpg.plan/1","ops":[{"op":"on","when":{"trigger":"death","subject":"area:start"},"do":[{"wait":1}]}]}"#;
    let typed = vec![Op::On(on(
        death_of("area:start"),
        vec![],
        vec![PageStep::Wait(1)],
    ))];
    assert_eq!(parse_plan(plan).unwrap(), typed);
    let from_plan = fails(&parse_plan(plan).unwrap());
    let from_typed = fails(&typed);
    assert_eq!(from_plan, from_typed);
    assert_eq!(from_typed.pointer, "/ops/0/when/subject");
}

#[test]
fn no_area_page_inserts_into_existing_entry_triggers() {
    let page = wait_graph(100, "goblin-dies");
    let all = commands(&open(), &[wait_page("goblin-dies")]);
    assert_eq!(
        all,
        vec![
            EditCommand::InsertValue {
                target: EditTarget::Document(sp("areas/start/triggers.json")),
                pointer: "/graphs/-".to_owned(),
                value: canonical_json(&page).unwrap(),
            },
            locale_set("graph.goblin-dies", "goblin-dies"),
        ]
    );
    let before = match fixture_document("areas/start/triggers.json") {
        Document::Triggers(triggers) => triggers.graphs,
        _ => panic!("a triggers document"),
    };
    let graphs = graphs_after(&open(), &[wait_page("goblin-dies")]);
    assert_eq!(graphs.len(), 2);
    assert_eq!(
        graphs.iter().map(|graph| graph.id).collect::<Vec<_>>(),
        vec![id(6), id(100)]
    );
    assert_eq!(graphs[0], before[0]);
    assert_eq!(graphs[1], page);
    let mut applied = open();
    let mut fresh = fresh_ids();
    apply_ops(&mut applied, &[wait_page("goblin-dies")], &mut fresh).expect("applies");
    assert!(applied
        .canonical_files()
        .keys()
        .all(|path| !path.as_str().starts_with("scripts/graphs/")));
}

#[test]
fn no_area_page_creates_an_absent_entry_triggers() {
    let mut doc = open();
    doc.apply(EditCommand::DeleteDocument {
        path: sp("areas/start/triggers.json"),
    })
    .expect("deletes the triggers document");
    let page = wait_graph(100, "p");
    let all = commands(&doc, &[wait_page("p")]);
    assert_eq!(
        all,
        vec![
            EditCommand::CreateDocument {
                path: sp("areas/start/triggers.json"),
                document: Document::Triggers(TriggersDocument {
                    area: id(3),
                    graphs: vec![page],
                    note: None,
                }),
            },
            locale_set("graph.p", "p"),
        ]
    );
    let mut fresh = fresh_ids();
    let receipt = apply_ops(&mut doc, &[wait_page("p")], &mut fresh).expect("applies");
    assert_eq!(
        receipt.receipt.changes,
        vec![
            PathChange {
                path: sp("areas/start/triggers.json"),
                kind: ChangeKind::Created,
            },
            PathChange {
                path: sp("locale/en.json"),
                kind: ChangeKind::Modified,
            },
        ]
    );
    assert_eq!(receipt.receipt.diagnostics, vec![]);
    doc.undo().expect("one undo");
    assert!(!doc
        .canonical_files()
        .contains_key(&sp("areas/start/triggers.json")));
}

#[test]
fn entry_triggers_directory_comes_from_the_area_document() {
    let mut doc = open();
    let mut cave = create("area");
    cave.handle = Some("cave".to_owned());
    cave.slug = Some("cave".to_owned());
    let mut fresh = fresh_ids();
    apply_ops(&mut doc, &[Op::Create(cave)], &mut fresh).expect("creates the area");
    doc.apply(EditCommand::SetValue {
        target: EditTarget::Document(sp("campaign.json")),
        pointer: "/entry/area".to_owned(),
        value: json_str(&id(100).to_string()),
    })
    .expect("sets the entry area");
    let mut fresh = (101_u128..).map(id);
    let compiled = compile(&doc, &[wait_page("boom")], &mut fresh).expect("compiles");
    let expected = EventGraph {
        id: id(101),
        slug: "boom".to_owned(),
        name: "graph.boom".to_owned(),
        note: None,
        entry: Trigger::Death {
            subject: Some(Subject::Placement { target: id(5) }),
        },
        start: id(102),
        nodes: vec![node(102, NodeBody::Wait { ticks: 1 })],
        edges: vec![],
        locals: vec![],
    };
    assert_eq!(
        compiled.commands[0],
        EditCommand::CreateDocument {
            path: sp("areas/cave/triggers.json"),
            document: Document::Triggers(TriggersDocument {
                area: id(100),
                graphs: vec![expected],
                note: None,
            }),
        }
    );
}

#[test]
fn a_missing_entry_area_is_refused() {
    let doc = with_entry_area(id(999));
    let message = format!("the campaign entry area {} does not exist", id(999));
    let hint = "on with an entry area that exists, or give area on the page";
    let mut fresh = fresh_ids();
    let error = compile(&doc, &[wait_page("p")], &mut fresh).expect_err("must refuse");
    assert_error(&error, 0, OpCode::UnknownRef, "/ops/0/area", &message, hint);
    assert_eq!(fresh.next(), Some(id(100)));
    let error = refused(&doc, &[wait_page("p")]);
    assert_error(&error, 0, OpCode::UnknownRef, "/ops/0/area", &message, hint);
}

#[test]
fn a_wrong_kind_entry_area_is_refused() {
    let doc = with_entry_area(id(4));
    let message = format!("{} is of kind creature; expected area", id(4));
    let hint = "on with a reference to area";
    let mut fresh = fresh_ids();
    let error = compile(&doc, &[wait_page("p")], &mut fresh).expect_err("must refuse");
    assert_error(
        &error,
        0,
        OpCode::WrongRefKind,
        "/ops/0/area",
        &message,
        hint,
    );
    assert_eq!(fresh.next(), Some(id(100)));
    let error = refused(&doc, &[wait_page("p")]);
    assert_error(
        &error,
        0,
        OpCode::WrongRefKind,
        "/ops/0/area",
        &message,
        hint,
    );
}

#[test]
fn the_entry_lookup_has_its_own_slot_in_the_member_order() {
    let doc = with_entry_area(id(999));
    // (a) The slug is checked before the entry lookup.
    let bad_slug = OnOp {
        slug: Some("Bad Slug".to_owned()),
        ..on(trigger("explode"), vec![], vec![PageStep::Wait(1)])
    };
    let error = refused(&doc, &[Op::On(bad_slug)]);
    assert_error(
        &error,
        0,
        OpCode::BadValue,
        "/ops/0/slug",
        "slug is not a short name: lowercase letters, digits and single hyphens",
        "on with a slug of lowercase letters, digits and single hyphens",
    );
    // (b) The entry lookup is checked before `when`.
    let bad_when = OnOp {
        slug: Some("p".to_owned()),
        ..on(trigger("explode"), vec![], vec![PageStep::Wait(1)])
    };
    let error = refused(&doc, &[Op::On(bad_when)]);
    assert_error(
        &error,
        0,
        OpCode::UnknownRef,
        "/ops/0/area",
        &format!("the campaign entry area {} does not exist", id(999)),
        "on with an entry area that exists, or give area on the page",
    );
    // (c) An explicit area skips the lookup entirely.
    let explicit = OnOp {
        slug: Some("p".to_owned()),
        area: Some(r("area:start")),
        ..on(death_of("placement:spawn"), vec![], vec![PageStep::Wait(1)])
    };
    let all = commands(&doc, &[Op::On(explicit)]);
    let EditCommand::InsertValue {
        target, pointer, ..
    } = &all[0]
    else {
        panic!("an insert");
    };
    assert_eq!(
        *target,
        EditTarget::Document(sp("areas/start/triggers.json"))
    );
    assert_eq!(pointer, "/graphs/-");
}

#[test]
fn no_area_pages_append_in_operation_order() {
    let all = commands(&open(), &[wait_page("p1"), wait_page("p2")]);
    assert_eq!(
        all,
        vec![
            EditCommand::InsertValue {
                target: EditTarget::Document(sp("areas/start/triggers.json")),
                pointer: "/graphs/-".to_owned(),
                value: canonical_json(&wait_graph(100, "p1")).unwrap(),
            },
            locale_set("graph.p1", "p1"),
            EditCommand::InsertValue {
                target: EditTarget::Document(sp("areas/start/triggers.json")),
                pointer: "/graphs/-".to_owned(),
                value: canonical_json(&wait_graph(102, "p2")).unwrap(),
            },
            locale_set("graph.p2", "p2"),
        ]
    );
    let mut doc = open();
    let mut fresh = fresh_ids();
    let receipt =
        apply_ops(&mut doc, &[wait_page("p1"), wait_page("p2")], &mut fresh).expect("applies");
    assert_eq!(receipt.receipt.diagnostics, vec![]);
    let graphs = graphs_after(&open(), &[wait_page("p1"), wait_page("p2")]);
    assert_eq!(
        graphs.iter().map(|graph| graph.id).collect::<Vec<_>>(),
        vec![id(6), id(100), id(102)]
    );
}

#[test]
fn a_standalone_graph_blocks_its_own_slug_only() {
    let mut doc = open();
    doc.apply(standalone_bar())
        .expect("creates the standalone graph");
    let before = doc.canonical_files()[&sp("scripts/graphs/foo.json")].clone();
    // (a) `foo` compiles into the entry triggers.
    let all = commands(&doc, &[wait_page("foo")]);
    assert_eq!(
        all,
        vec![
            EditCommand::InsertValue {
                target: EditTarget::Document(sp("areas/start/triggers.json")),
                pointer: "/graphs/-".to_owned(),
                value: canonical_json(&wait_graph(100, "foo")).unwrap(),
            },
            locale_set("graph.foo", "foo"),
        ]
    );
    let mut applied = doc.clone();
    apply_ops(&mut applied, &[wait_page("foo")], &mut fresh_ids()).expect("applies");
    assert_eq!(
        applied.canonical_files()[&sp("scripts/graphs/foo.json")],
        before
    );
    // (b) `bar` is still refused campaign-wide.
    let error = refused(&doc, &[wait_page("bar")]);
    assert_error(
        &error,
        0,
        OpCode::BadValue,
        "/ops/0/slug",
        "a graph with short name bar already exists",
        "on with a short name no other graph uses",
    );
    // (c) An anonymous no-area page with handle `foo` gets slug `foo`.
    let anonymous = || {
        Op::On(OnOp {
            handle: Some("foo".to_owned()),
            ..on(death_of("placement:spawn"), vec![], vec![PageStep::Wait(1)])
        })
    };
    let graphs = graphs_after(&doc, &[anonymous()]);
    let page = graphs.last().expect("a page");
    assert_eq!(page.id, id(100));
    assert_eq!(page.slug, "foo");
    let mut applied = doc.clone();
    apply_ops(&mut applied, &[anonymous()], &mut fresh_ids()).expect("applies");
    assert_eq!(
        applied.canonical_files()[&sp("scripts/graphs/foo.json")],
        before
    );
}

#[test]
fn a_standalone_graph_is_left_alone_and_still_warned() {
    let mut doc = open();
    doc.apply(standalone_bar())
        .expect("creates the standalone graph");
    let before = doc.canonical_files()[&sp("scripts/graphs/foo.json")].clone();
    let mut fresh = fresh_ids();
    apply_ops(&mut doc, &[wait_page("p")], &mut fresh).expect("applies");
    assert_eq!(
        doc.canonical_files()[&sp("scripts/graphs/foo.json")],
        before
    );
    assert!(matches!(
        doc.campaign().documents[&sp("scripts/graphs/foo.json")],
        Document::Graph(_)
    ));
    let findings = crpg_data::validate_runnable(doc.campaign());
    assert!(
        findings.iter().any(|finding| {
            finding.file == Some(sp("scripts/graphs/foo.json"))
                && finding.code == DiagnosticCode::NotExecuted
                && finding.severity == Severity::Warning
        }),
        "{findings:?}"
    );
}

#[test]
fn the_receipt_undo_and_redo_of_an_entry_page() {
    let mut doc = open();
    let before = doc.canonical_files().clone();
    let mut fresh = fresh_ids();
    let receipt = apply_ops(&mut doc, &[wait_page("p")], &mut fresh).expect("applies");
    assert_eq!(receipt.receipt.revision, 1);
    assert_eq!(
        receipt.receipt.changes,
        vec![
            PathChange {
                path: sp("areas/start/triggers.json"),
                kind: ChangeKind::Modified,
            },
            PathChange {
                path: sp("locale/en.json"),
                kind: ChangeKind::Modified,
            },
        ]
    );
    assert_eq!(receipt.receipt.diagnostics, vec![]);
    assert!(receipt.handles.is_empty());
    assert_eq!(doc.undo_depth(), 1);
    let after = doc.canonical_files().clone();
    doc.undo().expect("undo");
    assert_eq!(doc.canonical_files(), &before);
    assert_eq!(doc.undo_depth(), 0);
    doc.redo().expect("redo");
    assert_eq!(doc.canonical_files(), &after);
}

#[test]
fn an_entry_page_is_addressable_afterwards() {
    let page = || {
        Op::On(OnOp {
            handle: Some("p".to_owned()),
            ..on(death_of("placement:spawn"), vec![], vec![PageStep::Wait(1)])
        })
    };
    let mut doc = open();
    let mut fresh = fresh_ids();
    let receipt = apply_ops(&mut doc, &[page()], &mut fresh).expect("applies");
    assert_eq!(receipt.handles, BTreeMap::from([("p".to_owned(), id(100))]));
    let by_handle = commands(
        &doc,
        &[Op::Rename(RenameOp {
            what: r("graph:p"),
            slug: None,
            name: Some("Renamed".to_owned()),
        })],
    );
    assert_eq!(by_handle.last(), Some(&locale_set("graph.p", "Renamed")));
    let by_id = commands(
        &doc,
        &[Op::Rename(RenameOp {
            what: Ref::Id(id(100)),
            slug: None,
            name: Some("Renamed".to_owned()),
        })],
    );
    assert_eq!(by_id.last(), Some(&locale_set("graph.p", "Renamed")));
    let in_one_list = commands(
        &open(),
        &[
            page(),
            Op::Rename(RenameOp {
                what: r("@p"),
                slug: None,
                name: Some("Named".to_owned()),
            }),
        ],
    );
    assert_eq!(in_one_list.last(), Some(&locale_set("graph.p", "Named")));
}

#[test]
fn a_no_area_page_equals_the_explicit_area_page() {
    let ops = |area: Option<Ref>| {
        vec![
            quest("main"),
            Op::On(OnOp {
                slug: Some("page".to_owned()),
                area,
                ..on(
                    death_of("placement:spawn"),
                    vec![call("quest.is", "@main", "@main.started")],
                    vec![set_state("@main", "@main.completed"), PageStep::Wait(3)],
                )
            }),
        ]
    };
    let mut fresh_none = fresh_ids();
    let none = compile(&open(), &ops(None), &mut fresh_none).expect("compiles");
    let mut fresh_some = fresh_ids();
    let some = compile(&open(), &ops(Some(r("area:start"))), &mut fresh_some).expect("compiles");
    assert_eq!(none, some);
}
