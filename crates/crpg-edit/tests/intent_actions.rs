//! T214a `tests/intent_actions.rs`: `create actions`, `actions:<name>` package
//! editing and `on`'s declared vocabulary and custom triggers (B1–B14).

mod support;

use std::collections::BTreeMap;

use crpg_core::Ulid;
use crpg_data::{
    canonical_json, parse_json, validate_runnable, ActionCall, ActionParameter, ActionSignature,
    ActionsDocument, DataValue, DiagnosticCode, Document, Edge, EventGraph, JsonValue, Node,
    NodeBody, OperationSignature, OperationTarget, PointerEditError, Port, Severity, Subject,
    Trigger, TriggerDeclaration, ValueType,
};
use crpg_edit::{
    apply_ops, compile, parse_plan, write_plan, AddOp, CampaignDocument, ChangeKind, CreateOp,
    DeleteOp, EditCommand, EditError, EditTarget, OnOp, Op, OpCode, OpError, PageCall, PageStep,
    PageTrigger, Ref, RemoveOp, RenameOp, SetOp, TextOp,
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

fn json_bytes(text: &str) -> Vec<u8> {
    canonical_json(&parse_json(text.as_bytes()).expect("json")).expect("canonical")
}

fn text(value: &str) -> JsonValue {
    JsonValue::Text(value.to_owned())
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

/// `create <kind> [as handle] [slug slug]`.
fn made(kind: &str, handle: Option<&str>, slug: Option<&str>) -> CreateOp {
    let mut op = create(kind);
    op.handle = handle.map(str::to_owned);
    op.slug = slug.map(str::to_owned);
    op
}

fn compiled(doc: &CampaignDocument, ops: &[Op]) -> crpg_edit::Compiled {
    let before = snapshot(doc);
    let mut fresh = fresh_ids();
    let out = compile(doc, ops, &mut fresh).expect("compiles");
    assert_unchanged(&before, doc);
    out
}

fn commands(doc: &CampaignDocument, ops: &[Op]) -> Vec<EditCommand> {
    compiled(doc, ops).commands
}

/// Applies `ops`; the document changes.
fn applied(doc: &mut CampaignDocument, ops: &[Op]) -> crpg_edit::OpReceipt {
    let mut fresh = fresh_ids();
    apply_ops(doc, ops, &mut fresh).expect("applies")
}

/// The `OpError` of an apply that must refuse; the document is unchanged.
fn refused(doc: &CampaignDocument, ops: &[Op]) -> OpError {
    let mut copy = doc.clone();
    let before = snapshot(&copy);
    let mut fresh = fresh_ids();
    let error = apply_ops(&mut copy, ops, &mut fresh).expect_err("must refuse");
    assert_unchanged(&before, &copy);
    error
}

fn document(doc: &CampaignDocument, path: &str) -> Document {
    doc.campaign().documents[&sp(path)].clone()
}

fn locale_set(key: &str, words: &str) -> EditCommand {
    EditCommand::SetValue {
        target: EditTarget::Document(sp("locale/en.json")),
        pointer: format!("/strings/{key}"),
        value: quoted(words),
    }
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

fn pg(slug: &str, when: PageTrigger, checks: Vec<PageCall>, steps: Vec<PageStep>) -> OnOp {
    OnOp {
        slug: Some(slug.to_owned()),
        area: Some(r("area:start")),
        ..on(when, checks, steps)
    }
}

fn call(id: &str, args: &[(&str, JsonValue)]) -> PageCall {
    PageCall {
        call: id.to_owned(),
        args: args
            .iter()
            .map(|(name, value)| ((*name).to_owned(), value.clone()))
            .collect(),
    }
}

fn action_call(id: &str, args: &[(&str, DataValue)]) -> ActionCall {
    ActionCall {
        action_id: id.to_owned(),
        args: args
            .iter()
            .map(|(name, value)| ((*name).to_owned(), value.clone()))
            .collect(),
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

fn sig(id: &str) -> ActionSignature {
    ActionSignature {
        action_id: id.to_owned(),
        parameters: Vec::new(),
    }
}

fn op_sig(id: &str, target: OperationTarget) -> OperationSignature {
    OperationSignature {
        action_id: id.to_owned(),
        target,
        parameters: Vec::new(),
    }
}

fn actions_doc(
    namespace: &str,
    actions: Vec<ActionSignature>,
    checks: Vec<ActionSignature>,
    operations: Vec<OperationSignature>,
    triggers: Vec<&str>,
) -> ActionsDocument {
    ActionsDocument {
        note: None,
        namespace: namespace.to_owned(),
        actions,
        checks,
        operations,
        triggers: triggers
            .into_iter()
            .map(|trigger_id| TriggerDeclaration {
                trigger_id: trigger_id.to_owned(),
            })
            .collect(),
    }
}

fn empty_package(namespace: &str) -> ActionsDocument {
    actions_doc(namespace, Vec::new(), Vec::new(), Vec::new(), Vec::new())
}

/// **P** from the contract's notation.
fn p_document() -> ActionsDocument {
    ActionsDocument {
        note: None,
        namespace: "mygame".to_owned(),
        actions: vec![
            ActionSignature {
                action_id: "mygame.open_door".to_owned(),
                parameters: vec![ActionParameter {
                    name: "door".to_owned(),
                    value_type: ValueType::ObjectRef,
                    required: true,
                }],
            },
            ActionSignature {
                action_id: "mygame.say".to_owned(),
                parameters: vec![
                    ActionParameter {
                        name: "line".to_owned(),
                        value_type: ValueType::Text,
                        required: true,
                    },
                    ActionParameter {
                        name: "times".to_owned(),
                        value_type: ValueType::Integer,
                        required: false,
                    },
                ],
            },
        ],
        checks: vec![
            ActionSignature {
                action_id: "mygame.is_open".to_owned(),
                parameters: Vec::new(),
            },
            ActionSignature {
                action_id: "mygame.has_all".to_owned(),
                parameters: vec![ActionParameter {
                    name: "items".to_owned(),
                    value_type: ValueType::List,
                    required: true,
                }],
            },
        ],
        operations: vec![OperationSignature {
            action_id: "mygame.pick_lock".to_owned(),
            target: OperationTarget::Optional,
            parameters: Vec::new(),
        }],
        triggers: vec![TriggerDeclaration {
            trigger_id: "mygame.lever_pulled".to_owned(),
        }],
    }
}

/// `open()` plus **P** at `actions/mygame.json`.
fn with_package() -> CampaignDocument {
    let mut doc = open();
    doc.apply(EditCommand::CreateDocument {
        path: sp("actions/mygame.json"),
        document: Document::Actions(p_document()),
    })
    .expect("creates the package");
    doc
}

fn actions_create(slug: Option<&str>) -> Op {
    Op::Create(made("actions", None, slug))
}

#[test]
fn create_actions_writes_an_empty_package() {
    let doc = open();
    let ops = [actions_create(Some("mygame"))];
    let mut fresh = fresh_ids();
    let out = compile(&doc, &ops, &mut fresh).expect("compiles");
    assert_eq!(
        out.commands,
        vec![EditCommand::CreateDocument {
            path: sp("actions/mygame.json"),
            document: Document::Actions(ActionsDocument {
                note: None,
                namespace: "mygame".to_owned(),
                actions: Vec::new(),
                checks: Vec::new(),
                operations: Vec::new(),
                triggers: Vec::new(),
            }),
        }]
    );
    assert!(out.handles.is_empty());
    assert_eq!(fresh.next(), Some(id(100)));

    let mut copy = open();
    let before = copy.canonical_files().clone();
    let mut fresh = fresh_ids();
    let receipt = apply_ops(&mut copy, &ops, &mut fresh).expect("applies");
    assert_eq!(
        receipt.receipt.changes,
        vec![change("actions/mygame.json", ChangeKind::Created)]
    );
    assert_eq!(receipt.receipt.diagnostics, vec![]);
    assert_eq!(
        copy.canonical_files()[&sp("actions/mygame.json")],
        json_bytes(
            r#"{"actions":[],"checks":[],"namespace":"mygame","operations":[],"schema":"crpg.actions/1","triggers":[]}"#
        )
    );
    assert_eq!(copy.undo_depth(), 1);
    let after = copy.canonical_files().clone();
    copy.undo().expect("undo");
    assert_eq!(copy.canonical_files(), &before);
    copy.redo().expect("redo");
    assert_eq!(copy.canonical_files(), &after);

    // `my_game` is both the file name and the namespace.
    let out = compiled(&open(), &[actions_create(Some("my_game"))]);
    assert_eq!(out.commands.len(), 1);
    let EditCommand::CreateDocument { path, document } = &out.commands[0] else {
        panic!("a create");
    };
    assert_eq!(*path, sp("actions/my_game.json"));
    let Document::Actions(actions) = document else {
        panic!("an actions document");
    };
    assert_eq!(actions.namespace, "my_game");
}

#[test]
fn create_actions_refusals_in_order() {
    let bad_namespace =
        "slug is not a namespace: 1 to 32 bytes of a-z, 0-9 and _, starting with a-z";
    let bad_namespace_hint =
        "create with a slug of 1 to 32 bytes of a-z, 0-9 and _, starting with a-z";
    let engine_hint = "create with a slug that is not an engine namespace: area, check, combat, create, dialogue, item, level, party, quest, rest or var";

    // (a) no slug, with held fresh ids proving none was drawn.
    let mut fresh = fresh_ids();
    let error = compile(&open(), &[actions_create(None)], &mut fresh).expect_err("refuses");
    assert_error(
        &error,
        0,
        OpCode::BadValue,
        "/ops/0/slug",
        "create needs slug",
        "create with slug, the package's namespace",
    );
    assert_eq!(fresh.next(), Some(id(100)));
    let error = refused(&open(), &[actions_create(None)]);
    assert_error(
        &error,
        0,
        OpCode::BadValue,
        "/ops/0/slug",
        "create needs slug",
        "create with slug, the package's namespace",
    );

    // (b) not an id part.
    for slug in ["", "MyGame", "1game", "my-game"] {
        let error = refused(&open(), &[actions_create(Some(slug))]);
        assert_error(
            &error,
            0,
            OpCode::BadValue,
            "/ops/0/slug",
            bad_namespace,
            bad_namespace_hint,
        );
    }
    let long = "a".repeat(33);
    let error = refused(&open(), &[actions_create(Some(&long))]);
    assert_error(
        &error,
        0,
        OpCode::BadValue,
        "/ops/0/slug",
        bad_namespace,
        bad_namespace_hint,
    );

    // (c) engine namespaces.
    for slug in [
        "area", "check", "combat", "create", "dialogue", "item", "level", "party", "quest", "rest",
        "var",
    ] {
        let error = refused(&open(), &[actions_create(Some(slug))]);
        assert_error(
            &error,
            0,
            OpCode::BadValue,
            "/ops/0/slug",
            &format!("slug {slug} is an engine namespace"),
            engine_hint,
        );
    }

    // (d) a document already at that path (wins over the namespace check).
    let error = refused(&with_package(), &[actions_create(Some("mygame"))]);
    assert_error(
        &error,
        0,
        OpCode::BadValue,
        "/ops/0/slug",
        "an actions document actions/mygame.json already exists",
        "create with a slug no other actions document uses",
    );

    // (e) a document already declaring the namespace.
    let mut doc = open();
    doc.apply(EditCommand::CreateDocument {
        path: sp("actions/other.json"),
        document: Document::Actions(p_document()),
    })
    .expect("creates the other package");
    let error = refused(&doc, &[actions_create(Some("mygame"))]);
    assert_error(
        &error,
        0,
        OpCode::BadValue,
        "/ops/0/slug",
        "namespace mygame is already declared by actions/other.json",
        "create with a slug no actions document declares as its namespace",
    );

    // Order: the engine-namespace refusal comes before the path check.
    let mut doc = open();
    doc.apply(EditCommand::CreateDocument {
        path: sp("actions/quest.json"),
        document: Document::Actions(empty_package("other")),
    })
    .expect("creates the quest-named package");
    let error = refused(&doc, &[actions_create(Some("quest"))]);
    assert_error(
        &error,
        0,
        OpCode::BadValue,
        "/ops/0/slug",
        "slug quest is an engine namespace",
        engine_hint,
    );
}

#[test]
fn create_actions_takes_slug_and_set_only() {
    let hint = "create with one of its members: kind, slug or set";
    let error = refused(
        &open(),
        &[Op::Create(made("actions", Some("pkg"), Some("mygame")))],
    );
    assert_error(
        &error,
        0,
        OpCode::UnknownField,
        "/ops/0/as",
        "create has no member as",
        hint,
    );

    let mut with_name = made("actions", None, Some("mygame"));
    with_name.name = Some("x".to_owned());
    let error = refused(&open(), &[Op::Create(with_name)]);
    assert_error(
        &error,
        0,
        OpCode::UnknownField,
        "/ops/0/name",
        "create has no member name",
        hint,
    );

    let mut with_from = made("actions", None, Some("mygame"));
    with_from.from = Some(r("ruleset:x"));
    let error = refused(&open(), &[Op::Create(with_from)]);
    assert_error(
        &error,
        0,
        OpCode::UnknownField,
        "/ops/0/from",
        "create has no member from",
        hint,
    );

    let error = refused(&open(), &[Op::Create(create("dragon"))]);
    assert_error(
        &error,
        0,
        OpCode::UnknownKind,
        "/ops/0/kind",
        "unknown kind dragon",
        "create with kind one of: ability, actions, area, creature, dialogue, dialogue-choice, dialogue-end, dialogue-line, effect, encounter, faction, item, outcome-table, prop, quest, quest-state, ruleset, variable, world",
    );
}

#[test]
fn create_actions_set_entries() {
    let mut op = made("actions", None, Some("mygame"));
    op.set.insert("/_note".to_owned(), text("my game"));
    op.set.insert(
        "/triggers".to_owned(),
        parse_json(br#"[{"trigger_id":"mygame.lever_pulled"}]"#).expect("json"),
    );
    let target = EditTarget::Document(sp("actions/mygame.json"));
    assert_eq!(
        commands(&open(), &[Op::Create(op.clone())]),
        vec![
            EditCommand::CreateDocument {
                path: sp("actions/mygame.json"),
                document: Document::Actions(empty_package("mygame")),
            },
            EditCommand::SetValue {
                target: target.clone(),
                pointer: "/_note".to_owned(),
                value: quoted("my game"),
            },
            EditCommand::SetValue {
                target,
                pointer: "/triggers".to_owned(),
                value: json_bytes(r#"[{"trigger_id":"mygame.lever_pulled"}]"#),
            },
        ]
    );
    let mut copy = open();
    applied(&mut copy, &[Op::Create(op)]);
    assert_eq!(
        copy.canonical_files()[&sp("actions/mygame.json")],
        json_bytes(
            r#"{"_note":"my game","actions":[],"checks":[],"namespace":"mygame","operations":[],"schema":"crpg.actions/1","triggers":[{"trigger_id":"mygame.lever_pulled"}]}"#
        )
    );

    let mut bad = made("actions", None, Some("mygame"));
    bad.set.insert("/nope".to_owned(), JsonValue::Integer(1));
    let error = refused(&open(), &[Op::Create(bad)]);
    assert_error(
        &error,
        0,
        OpCode::UnknownField,
        "/ops/0/set/~1nope",
        "actions has no field /nope",
        "create with field /_note, /actions or /checks",
    );

    let mut bad = made("actions", None, Some("mygame"));
    bad.set.insert(
        "/actions".to_owned(),
        parse_json(br#"[{"action_id":"other.x","parameters":[]}]"#).expect("json"),
    );
    let error = refused(&open(), &[Op::Create(bad)]);
    assert_eq!(error.code, OpCode::Edit, "{error}");
    assert_eq!(error.op, 0, "{error}");
    assert_eq!(error.pointer, "/ops/0", "{error}");
    assert_eq!(
        error.message,
        "command 0: actions/mygame.json: edited document is invalid: malformed document: declared id \"other.x\" is not in namespace \"mygame\"",
        "{error}"
    );
    assert_eq!(
        error.hint.as_deref(),
        Some("set the field the message names to a value of its type, or remove it"),
        "{error}"
    );
    assert!(matches!(
        error.edit,
        Some(EditError::Pointer { index: 0, .. })
    ));
}

#[test]
fn a_package_is_edited_by_file_name() {
    let doc = with_package();
    let target = EditTarget::Document(sp("actions/mygame.json"));

    let set = Op::Set(SetOp {
        what: r("actions:mygame"),
        field: "/_note".to_owned(),
        value: text("x"),
    });
    assert_eq!(
        commands(&doc, std::slice::from_ref(&set)),
        vec![EditCommand::SetValue {
            target: target.clone(),
            pointer: "/_note".to_owned(),
            value: quoted("x"),
        }]
    );
    let mut copy = doc.clone();
    let receipt = applied(&mut copy, &[set]);
    assert_eq!(
        receipt.receipt.changes,
        vec![change("actions/mygame.json", ChangeKind::Modified)]
    );
    assert_eq!(receipt.receipt.diagnostics, vec![]);
    let Document::Actions(actions) = document(&copy, "actions/mygame.json") else {
        panic!("an actions document");
    };
    assert_eq!(actions.note.as_deref(), Some("x"));

    let bell = parse_json(br#"{"trigger_id":"mygame.bell"}"#).expect("json");
    let add = Op::Add(AddOp {
        what: r("actions:mygame"),
        field: "/triggers".to_owned(),
        value: bell.clone(),
        index: None,
    });
    assert_eq!(
        commands(&doc, std::slice::from_ref(&add)),
        vec![EditCommand::InsertValue {
            target: target.clone(),
            pointer: "/triggers/-".to_owned(),
            value: json_bytes(r#"{"trigger_id":"mygame.bell"}"#),
        }]
    );
    let indexed = Op::Add(AddOp {
        what: r("actions:mygame"),
        field: "/triggers".to_owned(),
        value: bell.clone(),
        index: Some(0),
    });
    assert_eq!(
        commands(&doc, &[indexed]),
        vec![EditCommand::InsertValue {
            target: target.clone(),
            pointer: "/triggers/0".to_owned(),
            value: json_bytes(r#"{"trigger_id":"mygame.bell"}"#),
        }]
    );

    let mut copy = doc.clone();
    let before = copy.canonical_files().clone();
    applied(&mut copy, &[add]);
    let remove = Op::Remove(RemoveOp {
        what: r("actions:mygame"),
        field: "/triggers".to_owned(),
        value: Some(bell),
    });
    assert_eq!(
        commands(&copy, std::slice::from_ref(&remove)),
        vec![EditCommand::RemoveValue {
            target: target.clone(),
            pointer: "/triggers/1".to_owned(),
        }]
    );
    applied(&mut copy, &[remove]);
    assert_eq!(copy.canonical_files(), &before);

    let error = refused(
        &doc,
        &[Op::Remove(RemoveOp {
            what: r("actions:mygame"),
            field: "/namespace".to_owned(),
            value: None,
        })],
    );
    assert_error(
        &error,
        0,
        OpCode::BadValue,
        "/ops/0/field",
        "/namespace is required; set it instead",
        "set /namespace to another value instead",
    );

    let error = refused(
        &doc,
        &[Op::Set(SetOp {
            what: r("actions:mygame"),
            field: "/nope".to_owned(),
            value: JsonValue::Integer(1),
        })],
    );
    assert_error(
        &error,
        0,
        OpCode::UnknownField,
        "/ops/0/field",
        "actions has no field /nope",
        "set with field /_note, /actions or /checks",
    );
}

#[test]
fn actions_reference_refusals() {
    let doc = with_package();
    for op in [
        Op::Set(SetOp {
            what: r("actions:nope"),
            field: "/_note".to_owned(),
            value: text("x"),
        }),
        Op::Remove(RemoveOp {
            what: r("actions:nope"),
            field: "/_note".to_owned(),
            value: None,
        }),
    ] {
        let error = refused(&doc, &[op]);
        assert_error(
            &error,
            0,
            OpCode::UnknownRef,
            "/ops/0/what",
            "no actions document at actions/nope.json",
            "create the actions document first, or use the file name of one that exists",
        );
    }

    let rename_hint = "rename with a reference such as @name, <kind>:<slug> or an id";
    let error = refused(
        &doc,
        &[Op::Rename(RenameOp {
            what: r("actions:mygame"),
            slug: None,
            name: Some("x".to_owned()),
        })],
    );
    assert_error(
        &error,
        0,
        OpCode::WrongRefKind,
        "/ops/0/what",
        "actions:mygame is an actions document, not an object",
        rename_hint,
    );

    let error = refused(
        &doc,
        &[Op::Text(TextOp {
            what: r("actions:mygame"),
            field: None,
            locale: None,
            value: "x".to_owned(),
        })],
    );
    assert_error(
        &error,
        0,
        OpCode::WrongRefKind,
        "/ops/0/what",
        "actions:mygame is an actions document, not an object",
        "text with a reference such as @name, <kind>:<slug> or an id",
    );

    let error = refused(
        &doc,
        &[Op::Delete(DeleteOp {
            what: Some(r("actions:mygame")),
            asset: None,
            detach: false,
        })],
    );
    assert_error(
        &error,
        0,
        OpCode::WrongRefKind,
        "/ops/0/what",
        "actions:mygame is an actions document, not an object",
        "delete with a reference such as @name, <kind>:<slug> or an id",
    );

    let error = refused(
        &doc,
        &[Op::Rename(RenameOp {
            what: r("actions:nope"),
            slug: None,
            name: Some("x".to_owned()),
        })],
    );
    assert_error(
        &error,
        0,
        OpCode::WrongRefKind,
        "/ops/0/what",
        "actions:nope is an actions document, not an object",
        rename_hint,
    );
}

fn assert_pointer_edit(error: &OpError, message: &str, inner: PointerEditError) {
    assert_eq!(error.code, OpCode::Edit, "{error}");
    assert_eq!(error.op, 0, "{error}");
    assert_eq!(error.pointer, "/ops/0", "{error}");
    assert_eq!(error.message, message, "{error}");
    assert_eq!(
        error.hint.as_deref(),
        Some("set the field the message names to a value of its type, or remove it"),
        "{error}"
    );
    assert_eq!(
        error.edit,
        Some(EditError::Pointer {
            index: 0,
            path: sp("actions/mygame.json"),
            error: inner,
        }),
        "{error}"
    );
}

#[test]
fn an_invalid_package_edit_is_refused() {
    let doc = with_package();
    let error = refused(
        &doc,
        &[Op::Add(AddOp {
            what: r("actions:mygame"),
            field: "/actions".to_owned(),
            value: parse_json(br#"{"action_id":"other.x","parameters":[]}"#).expect("json"),
            index: None,
        })],
    );
    assert_pointer_edit(
        &error,
        "command 0: actions/mygame.json: edited document is invalid: malformed document: declared id \"other.x\" is not in namespace \"mygame\"",
        PointerEditError::Document {
            message: "malformed document: declared id \"other.x\" is not in namespace \"mygame\""
                .into(),
        },
    );

    let error = refused(
        &doc,
        &[Op::Set(SetOp {
            what: r("actions:mygame"),
            field: "/namespace".to_owned(),
            value: text("pkg"),
        })],
    );
    assert_pointer_edit(
        &error,
        "command 0: actions/mygame.json: edited document is invalid: malformed document: declared id \"mygame.open_door\" is not in namespace \"pkg\"",
        PointerEditError::Document {
            message: "malformed document: declared id \"mygame.open_door\" is not in namespace \"pkg\""
                .into(),
        },
    );

    let error = refused(
        &doc,
        &[Op::Set(SetOp {
            what: r("actions:mygame"),
            field: "/schema".to_owned(),
            value: text("crpg.actions/1"),
        })],
    );
    assert_pointer_edit(
        &error,
        "command 0: actions/mygame.json: the schema tag cannot be edited",
        PointerEditError::SchemaTag,
    );
}

#[test]
fn on_calls_declared_checks_actions_and_operations() {
    let doc = with_package();
    let op = Op::On(pg(
        "door",
        death_of("placement:spawn"),
        vec![call("mygame.is_open", &[])],
        vec![
            PageStep::Call(call(
                "mygame.open_door",
                &[("door", text("placement:spawn"))],
            )),
            PageStep::Call(call(
                "mygame.say",
                &[("line", text("Open")), ("times", JsonValue::Integer(2))],
            )),
            PageStep::Call(call("mygame.pick_lock", &[])),
            PageStep::Wait(1),
        ],
    ));
    let expected = EventGraph {
        id: id(100),
        slug: "door".to_owned(),
        name: "graph.door".to_owned(),
        note: None,
        entry: Trigger::Death {
            subject: Some(Subject::Placement { target: id(5) }),
        },
        start: id(101),
        nodes: vec![
            node(
                101,
                NodeBody::Check {
                    call: action_call("mygame.is_open", &[]),
                },
            ),
            node(
                102,
                NodeBody::Action {
                    call: action_call("mygame.open_door", &[("door", DataValue::ObjectRef(id(5)))]),
                },
            ),
            node(
                103,
                NodeBody::Action {
                    call: action_call(
                        "mygame.say",
                        &[
                            ("line", DataValue::Text("Open".to_owned())),
                            ("times", DataValue::Integer(2)),
                        ],
                    ),
                },
            ),
            node(
                104,
                NodeBody::Action {
                    call: action_call("mygame.pick_lock", &[]),
                },
            ),
            node(105, NodeBody::Wait { ticks: 1 }),
        ],
        edges: vec![
            edge(101, Port::True, 102),
            edge(102, Port::Next, 103),
            edge(103, Port::Next, 104),
            edge(104, Port::Next, 105),
        ],
        locals: Vec::new(),
    };
    assert_eq!(
        commands(&doc, std::slice::from_ref(&op)),
        vec![
            EditCommand::InsertValue {
                target: EditTarget::Document(sp("areas/start/triggers.json")),
                pointer: "/graphs/-".to_owned(),
                value: canonical_json(&expected).expect("canonical"),
            },
            locale_set("graph.door", "door"),
        ]
    );
    let mut copy = doc.clone();
    let receipt = applied(&mut copy, &[op]);
    assert_eq!(receipt.receipt.diagnostics, vec![]);
    let findings = validate_runnable(copy.campaign());
    assert!(
        findings
            .iter()
            .all(|finding| !finding.pointer.starts_with("/graphs/1")),
        "{findings:?}"
    );
}

#[test]
fn call_lists_are_separate_and_hinted() {
    let doc = with_package();
    let bad_do = |id: &str| {
        Op::On(pg(
            "p",
            death_of("placement:spawn"),
            vec![],
            vec![PageStep::Call(call(id, &[]))],
        ))
    };
    let do_hint =
        "on with a do call of: quest.set, mygame.open_door, mygame.say or mygame.pick_lock, or a wait";
    for id in ["mygame.is_open", "mygame.lever_pulled"] {
        let error = refused(&doc, &[bad_do(id)]);
        assert_error(
            &error,
            0,
            OpCode::UnknownKind,
            "/ops/0/do/0/call",
            &format!("unknown action {id}"),
            do_hint,
        );
    }
    for id in ["mygame.open_door", "mygame.pick_lock"] {
        let op = Op::On(pg(
            "p",
            death_of("placement:spawn"),
            vec![call(id, &[])],
            vec![PageStep::Wait(1)],
        ));
        let error = refused(&doc, &[op]);
        assert_error(
            &error,
            0,
            OpCode::UnknownKind,
            "/ops/0/if/0/call",
            &format!("unknown check {id}"),
            "on with an if call of: quest.is, mygame.is_open or mygame.has_all",
        );
    }
    let error = refused(&open(), &[bad_do("mygame.open_door")]);
    assert_error(
        &error,
        0,
        OpCode::UnknownKind,
        "/ops/0/do/0/call",
        "unknown action mygame.open_door",
        "on with a do call of: quest.set, or a wait",
    );
}

#[test]
fn the_first_package_of_a_namespace_counts() {
    let mut doc = open();
    doc.apply(EditCommand::CreateDocument {
        path: sp("actions/a.json"),
        document: Document::Actions(actions_doc(
            "mygame",
            vec![sig("mygame.alpha")],
            vec![],
            vec![],
            vec![],
        )),
    })
    .expect("creates a");
    doc.apply(EditCommand::CreateDocument {
        path: sp("actions/b.json"),
        document: Document::Actions(actions_doc(
            "mygame",
            vec![sig("mygame.beta")],
            vec![],
            vec![],
            vec!["mygame.bell"],
        )),
    })
    .expect("creates b");

    let alpha = Op::On(pg(
        "p",
        death_of("placement:spawn"),
        vec![],
        vec![PageStep::Call(call("mygame.alpha", &[]))],
    ));
    compile(&doc, &[alpha], &mut fresh_ids()).expect("compiles");

    let beta = Op::On(pg(
        "p",
        death_of("placement:spawn"),
        vec![],
        vec![PageStep::Call(call("mygame.beta", &[]))],
    ));
    let error = refused(&doc, &[beta]);
    assert_error(
        &error,
        0,
        OpCode::UnknownKind,
        "/ops/0/do/0/call",
        "unknown action mygame.beta",
        "on with a do call of: quest.set or mygame.alpha, or a wait",
    );

    let bell = Op::On(pg(
        "p",
        trigger("mygame.bell"),
        vec![],
        vec![PageStep::Wait(1)],
    ));
    let error = refused(&doc, &[bell]);
    assert_error(
        &error,
        0,
        OpCode::UnknownKind,
        "/ops/0/when/trigger",
        "unknown trigger mygame.bell",
        "on with trigger death or quest_state_change",
    );

    let diagnostics = doc.validate();
    assert!(
        diagnostics.iter().any(|diagnostic| {
            diagnostic.code == DiagnosticCode::DuplicateNamespace
                && diagnostic.file == Some(sp("actions/b.json"))
                && diagnostic.pointer == "/namespace"
                && diagnostic.message == "namespace mygame is also declared by actions/a.json"
        }),
        "{diagnostics:?}"
    );

    let a_before = doc.canonical_files()[&sp("actions/a.json")].clone();
    let mut fixed = doc.clone();
    applied(
        &mut fixed,
        &[
            Op::Set(SetOp {
                what: r("actions:b"),
                field: "/triggers".to_owned(),
                value: JsonValue::List(Vec::new()),
            }),
            Op::Set(SetOp {
                what: r("actions:b"),
                field: "/actions".to_owned(),
                value: JsonValue::List(Vec::new()),
            }),
            Op::Set(SetOp {
                what: r("actions:b"),
                field: "/namespace".to_owned(),
                value: text("other"),
            }),
        ],
    );
    let remaining = fixed.validate();
    assert!(
        remaining
            .iter()
            .all(|diagnostic| diagnostic.code != DiagnosticCode::DuplicateNamespace),
        "{remaining:?}"
    );
    assert_eq!(fixed.canonical_files()[&sp("actions/a.json")], a_before);
}

#[test]
fn several_packages_merge_in_key_order() {
    let mut doc = open();
    doc.apply(EditCommand::CreateDocument {
        path: sp("actions/beta.json"),
        document: Document::Actions(actions_doc(
            "beta",
            vec![sig("beta.go")],
            vec![sig("beta.c")],
            vec![],
            vec!["beta.t"],
        )),
    })
    .expect("creates beta");
    doc.apply(EditCommand::CreateDocument {
        path: sp("actions/alpha.json"),
        document: Document::Actions(actions_doc(
            "alpha",
            vec![sig("alpha.go")],
            vec![sig("alpha.c")],
            vec![op_sig("alpha.op", OperationTarget::None)],
            vec!["alpha.t2", "alpha.t1"],
        )),
    })
    .expect("creates alpha");

    let do_xy = Op::On(pg(
        "p",
        death_of("placement:spawn"),
        vec![],
        vec![PageStep::Call(call("x.y", &[]))],
    ));
    let error = refused(&doc, &[do_xy]);
    assert_error(
        &error,
        0,
        OpCode::UnknownKind,
        "/ops/0/do/0/call",
        "unknown action x.y",
        "on with a do call of: quest.set, alpha.go, alpha.op or beta.go, or a wait",
    );

    let if_xy = Op::On(pg(
        "p",
        death_of("placement:spawn"),
        vec![call("x.y", &[])],
        vec![PageStep::Wait(1)],
    ));
    let error = refused(&doc, &[if_xy]);
    assert_error(
        &error,
        0,
        OpCode::UnknownKind,
        "/ops/0/if/0/call",
        "unknown check x.y",
        "on with an if call of: quest.is, alpha.c or beta.c",
    );

    let trigger_xy = Op::On(pg("p", trigger("x.y"), vec![], vec![PageStep::Wait(1)]));
    let error = refused(&doc, &[trigger_xy]);
    assert_error(
        &error,
        0,
        OpCode::UnknownKind,
        "/ops/0/when/trigger",
        "unknown trigger x.y",
        "on with trigger death, quest_state_change, alpha.t2, alpha.t1 or beta.t",
    );

    let op_call = Op::On(pg(
        "p",
        death_of("placement:spawn"),
        vec![],
        vec![PageStep::Call(call("alpha.op", &[]))],
    ));
    compile(&doc, &[op_call], &mut fresh_ids()).expect("alpha.op compiles");

    let beta_trigger = Op::On(pg("p", trigger("beta.t"), vec![], vec![PageStep::Wait(1)]));
    compile(&doc, &[beta_trigger], &mut fresh_ids()).expect("beta.t compiles");
}

#[test]
fn declared_arguments_follow_the_existing_rules() {
    let doc = with_package();
    let step = |call: PageCall| {
        Op::On(pg(
            "p",
            death_of("placement:spawn"),
            vec![],
            vec![PageStep::Call(call)],
        ))
    };
    let check = |call: PageCall| {
        Op::On(pg(
            "p",
            death_of("placement:spawn"),
            vec![call],
            vec![PageStep::Wait(1)],
        ))
    };

    let error = refused(&doc, &[step(call("mygame.open_door", &[]))]);
    assert_error(
        &error,
        0,
        OpCode::BadValue,
        "/ops/0/do/0/door",
        "on needs door",
        "on with door, a reference such as @name, <kind>:<slug> or an id",
    );

    let error = refused(
        &doc,
        &[step(call(
            "mygame.open_door",
            &[
                ("door", text("placement:spawn")),
                ("door2", JsonValue::Integer(1)),
            ],
        ))],
    );
    assert_error(
        &error,
        0,
        OpCode::UnknownField,
        "/ops/0/do/0/door2",
        "on has no member door2",
        "on with one of its members: call or door",
    );

    let error = refused(
        &doc,
        &[step(call(
            "mygame.open_door",
            &[("door", text("actions:mygame"))],
        ))],
    );
    assert_error(
        &error,
        0,
        OpCode::WrongRefKind,
        "/ops/0/do/0/door",
        "actions:mygame is an actions document, not an object",
        "on with a reference such as @name, <kind>:<slug> or an id",
    );

    let error = refused(
        &doc,
        &[step(call("mygame.say", &[("line", JsonValue::Integer(5))]))],
    );
    assert_error(
        &error,
        0,
        OpCode::BadValue,
        "/ops/0/do/0/line",
        "expected text",
        "on with text",
    );

    let error = refused(
        &doc,
        &[step(call(
            "mygame.say",
            &[("line", text("Hi")), ("times", text("two"))],
        ))],
    );
    assert_error(
        &error,
        0,
        OpCode::BadValue,
        "/ops/0/do/0/times",
        "expected an integer",
        "on with an integer",
    );

    let say_op = step(call("mygame.say", &[("line", text("Hi"))]));
    let expected = EventGraph {
        id: id(100),
        slug: "p".to_owned(),
        name: "graph.p".to_owned(),
        note: None,
        entry: Trigger::Death {
            subject: Some(Subject::Placement { target: id(5) }),
        },
        start: id(101),
        nodes: vec![node(
            101,
            NodeBody::Action {
                call: action_call("mygame.say", &[("line", DataValue::Text("Hi".to_owned()))]),
            },
        )],
        edges: vec![],
        locals: vec![],
    };
    assert_eq!(
        commands(&doc, &[say_op]),
        vec![
            EditCommand::InsertValue {
                target: EditTarget::Document(sp("areas/start/triggers.json")),
                pointer: "/graphs/-".to_owned(),
                value: canonical_json(&expected).expect("canonical"),
            },
            locale_set("graph.p", "p"),
        ]
    );

    let error = refused(
        &doc,
        &[check(call(
            "mygame.has_all",
            &[("items", JsonValue::List(vec![JsonValue::Integer(1)]))],
        ))],
    );
    assert_error(
        &error,
        0,
        OpCode::BadValue,
        "/ops/0/if/0/items",
        "a page argument cannot be a list",
        "on with a value that is not a list",
    );

    let error = refused(&doc, &[check(call("mygame.has_all", &[]))]);
    assert_error(
        &error,
        0,
        OpCode::BadValue,
        "/ops/0/if/0/items",
        "on needs items",
        "on with items, a value that is not a list",
    );
}

#[test]
fn a_declared_custom_trigger_page() {
    let doc = with_package();
    let op = Op::On(pg(
        "lever",
        trigger("mygame.lever_pulled"),
        vec![],
        vec![PageStep::Wait(1)],
    ));
    let expected = EventGraph {
        id: id(100),
        slug: "lever".to_owned(),
        name: "graph.lever".to_owned(),
        note: None,
        entry: Trigger::Custom {
            id: "mygame.lever_pulled".to_owned(),
        },
        start: id(101),
        nodes: vec![node(101, NodeBody::Wait { ticks: 1 })],
        edges: vec![],
        locals: vec![],
    };
    assert_eq!(
        commands(&doc, std::slice::from_ref(&op)),
        vec![
            EditCommand::InsertValue {
                target: EditTarget::Document(sp("areas/start/triggers.json")),
                pointer: "/graphs/-".to_owned(),
                value: canonical_json(&expected).expect("canonical"),
            },
            locale_set("graph.lever", "lever"),
        ]
    );
    let mut copy = doc.clone();
    let receipt = applied(&mut copy, &[op]);
    assert_eq!(receipt.receipt.diagnostics, vec![]);
    let findings = validate_runnable(copy.campaign());
    let mine: Vec<_> = findings
        .into_iter()
        .filter(|finding| finding.pointer.starts_with("/graphs/1"))
        .collect();
    assert_eq!(mine.len(), 1, "{mine:?}");
    let finding = &mine[0];
    assert_eq!(finding.file, Some(sp("areas/start/triggers.json")));
    assert_eq!(finding.pointer, "/graphs/1/entry/kind");
    assert_eq!(finding.code, DiagnosticCode::UnsupportedTrigger);
    assert_eq!(finding.severity, Severity::Error);
    assert_eq!(
        finding.message,
        format!(
            "page {} has a custom trigger; this engine runs only death and quest_state_change pages",
            id(100)
        )
    );
}

#[test]
fn custom_trigger_refusals_and_hint() {
    let doc = with_package();
    let base = || trigger("mygame.lever_pulled");
    let cases = [
        (
            "subject",
            PageTrigger {
                subject: Some(r("placement:spawn")),
                ..base()
            },
        ),
        (
            "tag",
            PageTrigger {
                tag: Some(String::new()),
                ..base()
            },
        ),
        (
            "any",
            PageTrigger {
                any: true,
                ..base()
            },
        ),
        (
            "quest",
            PageTrigger {
                quest: Some(r("quest:x")),
                ..base()
            },
        ),
        (
            "state",
            PageTrigger {
                state: Some(r("quest:x")),
                ..base()
            },
        ),
        (
            "subject",
            PageTrigger {
                subject: Some(r("placement:spawn")),
                quest: Some(r("quest:x")),
                ..base()
            },
        ),
    ];
    for (member, when) in cases {
        let op = Op::On(pg("p", when, vec![], vec![PageStep::Wait(1)]));
        let error = refused(&doc, &[op]);
        assert_error(
            &error,
            0,
            OpCode::UnknownField,
            &format!("/ops/0/when/{member}"),
            &format!("on has no member {member}"),
            "on with one of its members: trigger",
        );
    }

    for id in ["mygame.open_door", "mygame.bell"] {
        let op = Op::On(pg("p", trigger(id), vec![], vec![PageStep::Wait(1)]));
        let error = refused(&doc, &[op]);
        assert_error(
            &error,
            0,
            OpCode::UnknownKind,
            "/ops/0/when/trigger",
            &format!("unknown trigger {id}"),
            "on with trigger death, quest_state_change or mygame.lever_pulled",
        );
    }

    let op = Op::On(pg(
        "p",
        trigger("mygame.lever_pulled"),
        vec![],
        vec![PageStep::Wait(1)],
    ));
    let error = refused(&open(), &[op]);
    assert_error(
        &error,
        0,
        OpCode::UnknownKind,
        "/ops/0/when/trigger",
        "unknown trigger mygame.lever_pulled",
        "on with trigger death or quest_state_change",
    );
}

fn create_then_use() -> Vec<Op> {
    let mut create_op = made("actions", None, Some("mygame"));
    create_op.set.insert(
        "/triggers".to_owned(),
        parse_json(br#"[{"trigger_id":"mygame.lever_pulled"}]"#).expect("json"),
    );
    vec![
        Op::Create(create_op),
        Op::Add(AddOp {
            what: r("actions:mygame"),
            field: "/actions".to_owned(),
            value: parse_json(
                br#"{"action_id":"mygame.open_door","parameters":[{"name":"door","required":true,"value_type":"object_ref"}]}"#,
            )
            .expect("json"),
            index: None,
        }),
        Op::On(pg(
            "lever",
            trigger("mygame.lever_pulled"),
            vec![],
            vec![PageStep::Call(call(
                "mygame.open_door",
                &[("door", text("placement:spawn"))],
            ))],
        )),
    ]
}

#[test]
fn one_list_creates_then_uses_a_package() {
    let ops = create_then_use();
    let mut doc = open();
    let mut fresh = fresh_ids();
    let receipt = apply_ops(&mut doc, &ops, &mut fresh).expect("applies");
    assert_eq!(
        receipt.receipt.changes,
        vec![
            change("actions/mygame.json", ChangeKind::Created),
            change("areas/start/triggers.json", ChangeKind::Modified),
            change("locale/en.json", ChangeKind::Modified),
        ]
    );
    let Document::Triggers(triggers) = document(&doc, "areas/start/triggers.json") else {
        panic!("a triggers document");
    };
    let page = triggers.graphs.last().expect("a page");
    assert_eq!(page.id, id(100));
    assert_eq!(page.nodes.len(), 1);
    assert_eq!(page.nodes[0].id, id(101));
    assert_eq!(
        page.nodes[0].body,
        NodeBody::Action {
            call: action_call("mygame.open_door", &[("door", DataValue::ObjectRef(id(5)))],),
        }
    );

    let error = refused(&open(), &ops[1..]);
    assert_error(
        &error,
        0,
        OpCode::UnknownRef,
        "/ops/0/what",
        "no actions document at actions/mygame.json",
        "create the actions document first, or use the file name of one that exists",
    );
}

#[test]
fn package_operations_round_trip_through_a_plan() {
    let ops = create_then_use();
    let bytes = write_plan(&ops).expect("writes");
    let parsed = parse_plan(&bytes).expect("parses");
    assert_eq!(parsed, ops);
    assert_eq!(write_plan(&parsed).expect("writes again"), bytes);

    let json = br#"{"schema":"crpg.plan/1","ops":[{"op":"create","kind":"actions","slug":"mygame","set":{"/triggers":[{"trigger_id":"mygame.lever_pulled"}]}},{"op":"set","what":"actions:mygame","field":"/_note","value":"x"},{"op":"on","slug":"lever","area":"area:start","when":{"trigger":"mygame.lever_pulled"},"do":[{"wait":1}]}]}"#;
    let typed = parse_plan(json).expect("parses");
    let mut create_op = made("actions", None, Some("mygame"));
    create_op.set.insert(
        "/triggers".to_owned(),
        parse_json(br#"[{"trigger_id":"mygame.lever_pulled"}]"#).expect("json"),
    );
    let expected = vec![
        Op::Create(create_op),
        Op::Set(SetOp {
            what: r("actions:mygame"),
            field: "/_note".to_owned(),
            value: text("x"),
        }),
        Op::On(pg(
            "lever",
            trigger("mygame.lever_pulled"),
            vec![],
            vec![PageStep::Wait(1)],
        )),
    ];
    assert_eq!(typed, expected);
    let mut doc = open();
    let mut fresh = fresh_ids();
    apply_ops(&mut doc, &typed, &mut fresh).expect("applies");
}
