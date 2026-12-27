//! T103d `tests/intent_objects.rs`: the `rename`, `delete` and `import`
//! operations (B-N1, B-D1–B-D3, B-I1). The setup is T058 commands on the
//! valid fixture: item `id(50)` slug `sword` in creature `id(4)`'s
//! `inventory`, faction `id(51)` slug `f` as its `faction`, both with locale
//! keys.

mod support;

use std::collections::BTreeMap;

use crpg_core::Ulid;
use crpg_data::{AssetRecord, Digest, Document, Faction, Item, JsonValue};
use crpg_edit::{
    apply_ops, compile, CampaignDocument, ChangeKind, DeleteOp, EditCommand, EditTarget, ImportOp,
    Op, OpCode, OpError, Ref, RenameOp, SetOp,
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

/// The digest `D` of the contract.
fn digest() -> Digest {
    Digest::from_bytes([7; 32])
}

/// The valid fixture plus the item and the faction (T058 commands).
fn setup() -> CampaignDocument {
    let mut doc = open();
    doc.apply_batch(vec![
        EditCommand::CreateDocument {
            path: sp("items/sword.json"),
            document: Document::Item(Item {
                id: id(50),
                slug: "sword".to_owned(),
                name: "fixture.sword".to_owned(),
                note: None,
                stats: BTreeMap::new(),
                tags: vec![],
                model: None,
                equip: None,
            }),
        },
        EditCommand::CreateDocument {
            path: sp("factions/f.json"),
            document: Document::Faction(Faction {
                id: id(51),
                slug: "f".to_owned(),
                name: "fixture.f".to_owned(),
                note: None,
                relations: vec![],
            }),
        },
        EditCommand::InsertValue {
            target: EditTarget::Object(id(4)),
            pointer: "/inventory/-".to_owned(),
            value: quoted(&id(50).to_string()),
        },
        EditCommand::SetValue {
            target: EditTarget::Object(id(4)),
            pointer: "/faction".to_owned(),
            value: quoted(&id(51).to_string()),
        },
        EditCommand::SetValue {
            target: EditTarget::Document(sp("locale/en.json")),
            pointer: "/strings/fixture.sword".to_owned(),
            value: quoted("Sword"),
        },
        EditCommand::SetValue {
            target: EditTarget::Document(sp("locale/en.json")),
            pointer: "/strings/fixture.f".to_owned(),
            value: quoted("Faction"),
        },
    ])
    .expect("setup applies");
    doc
}

/// The setup plus a second item `id(52)` slugged `axe`.
fn setup_with_axe() -> CampaignDocument {
    let mut doc = setup();
    doc.apply_batch(vec![
        EditCommand::CreateDocument {
            path: sp("items/axe.json"),
            document: Document::Item(Item {
                id: id(52),
                slug: "axe".to_owned(),
                name: "fixture.axe".to_owned(),
                note: None,
                stats: BTreeMap::new(),
                tags: vec![],
                model: None,
                equip: None,
            }),
        },
        EditCommand::SetValue {
            target: EditTarget::Document(sp("locale/en.json")),
            pointer: "/strings/fixture.axe".to_owned(),
            value: quoted("Axe"),
        },
    ])
    .expect("axe applies");
    doc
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

fn rename(what: &str, slug: Option<&str>, name: Option<&str>) -> Op {
    Op::Rename(RenameOp {
        what: r(what),
        slug: slug.map(str::to_owned),
        name: name.map(str::to_owned),
    })
}

fn delete(what: &str, detach: bool) -> Op {
    Op::Delete(DeleteOp {
        what: Some(r(what)),
        asset: None,
        detach,
    })
}

fn delete_asset(asset: &str, detach: bool) -> Op {
    Op::Delete(DeleteOp {
        what: None,
        asset: Some(asset.to_owned()),
        detach,
    })
}

fn import(file: &str, name: &str, class: &str, digest: Option<Digest>) -> Op {
    Op::Import(ImportOp {
        file: file.to_owned(),
        name: name.to_owned(),
        class: class.to_owned(),
        digest,
    })
}

fn set(what: &str, field: &str, value: &str) -> Op {
    Op::Set(SetOp {
        what: r(what),
        field: field.to_owned(),
        value: JsonValue::Text(value.to_owned()),
    })
}

fn rename_doc(from: &str, to: &str) -> EditCommand {
    EditCommand::RenameDocument {
        from: sp(from),
        to: sp(to),
    }
}

#[test]
fn rename_keeps_the_key() {
    let doc = setup();
    let ops = [rename("creature:creature", Some("goblin"), Some("Goblin"))];
    assert_eq!(
        commands(&doc, &ops),
        vec![
            EditCommand::SetValue {
                target: EditTarget::Object(id(4)),
                pointer: "/slug".to_owned(),
                value: b"\"goblin\"\n".to_vec(),
            },
            rename_doc("creatures/creature.json", "creatures/goblin.json"),
            EditCommand::SetValue {
                target: EditTarget::Document(sp("locale/en.json")),
                pointer: "/strings/fixture.creature".to_owned(),
                value: b"\"Goblin\"\n".to_vec(),
            },
        ]
    );

    let mut applied = open();
    let mut fresh = fresh_ids();
    let receipt = apply_ops(&mut applied, &ops, &mut fresh).expect("applies");
    assert_eq!(
        receipt.receipt.changes,
        vec![
            change("creatures/creature.json", ChangeKind::Deleted),
            change("creatures/goblin.json", ChangeKind::Created),
            change("locale/en.json", ChangeKind::Modified),
        ]
    );
    assert_eq!(receipt.receipt.diagnostics, Vec::new());

    // An area: its slug, then its three documents into `areas/yard/`.
    assert_eq!(
        commands(&doc, &[rename("area:start", Some("yard"), None)]),
        vec![
            EditCommand::SetValue {
                target: EditTarget::Object(id(3)),
                pointer: "/slug".to_owned(),
                value: b"\"yard\"\n".to_vec(),
            },
            rename_doc("areas/start/area.json", "areas/yard/area.json"),
            rename_doc("areas/start/placements.json", "areas/yard/placements.json"),
            rename_doc("areas/start/triggers.json", "areas/yard/triggers.json"),
        ]
    );

    // Controls: a rename with neither member is refused; a short name is per
    // kind, so a creature may be `sword` and an item `creature`.
    let error = refused(&doc, &[rename("creature:creature", None, None)]);
    assert_eq!(error.code, OpCode::BadValue);
    assert_eq!(error.op, 0);
    assert!(error
        .hint
        .as_deref()
        .is_some_and(|h| h.starts_with("rename ")));
    assert_eq!(
        commands(&doc, &[rename("creature:creature", Some("sword"), None)])[0],
        EditCommand::SetValue {
            target: EditTarget::Object(id(4)),
            pointer: "/slug".to_owned(),
            value: b"\"sword\"\n".to_vec(),
        }
    );
    assert_eq!(
        commands(&doc, &[rename("item:sword", Some("creature"), None)])[1],
        rename_doc("items/sword.json", "items/creature.json")
    );

    // Two items: a name another item holds is refused (no duplicate).
    let two = setup_with_axe();
    let error = refused(&two, &[rename("item:axe", Some("sword"), None)]);
    assert_eq!(error.code, OpCode::BadValue);
    assert_eq!(error.pointer, "/ops/0/slug");
    assert!(error
        .hint
        .as_deref()
        .is_some_and(|h| h.starts_with("rename ")));

    // A slug that is not a short name.
    let error = refused(&doc, &[rename("creature:creature", Some("Bad Name"), None)]);
    assert_eq!(error.code, OpCode::BadValue);
    assert_eq!(error.pointer, "/ops/0/slug");
}

#[test]
fn rename_name_only_writes_the_text() {
    let doc = setup();
    assert_eq!(
        commands(&doc, &[rename("creature:creature", None, Some("Goblin"))]),
        vec![EditCommand::SetValue {
            target: EditTarget::Document(sp("locale/en.json")),
            pointer: "/strings/fixture.creature".to_owned(),
            value: b"\"Goblin\"\n".to_vec(),
        }]
    );
}

#[test]
fn delete_blocks_then_detaches() {
    let doc = setup();

    let error = refused(&doc, &[delete("item:sword", false)]);
    assert_eq!(error.code, OpCode::Referenced);
    assert_eq!(error.op, 0);
    assert_eq!(error.pointer, "/ops/0/what");
    assert_eq!(
        error.message,
        "still used by creatures/creature.json/inventory/0"
    );
    assert_eq!(
        error.hint.as_deref(),
        Some("delete with detach: true to remove these uses, or set them to other objects first")
    );

    assert_eq!(
        commands(&doc, &[delete("item:sword", true)]),
        vec![
            EditCommand::RemoveValue {
                target: EditTarget::Document(sp("creatures/creature.json")),
                pointer: "/inventory/0".to_owned(),
            },
            EditCommand::DeleteObject { id: id(50) },
        ]
    );
    assert_eq!(
        commands(&doc, &[delete("faction:f", true)]),
        vec![
            EditCommand::SetValue {
                target: EditTarget::Document(sp("creatures/creature.json")),
                pointer: "/faction".to_owned(),
                value: b"null\n".to_vec(),
            },
            EditCommand::DeleteObject { id: id(51) },
        ]
    );

    let error = refused(&doc, &[delete("creature:creature", true)]);
    assert_eq!(error.code, OpCode::Referenced);
    assert_eq!(error.pointer, "/ops/0/what");
    assert_eq!(
        error.message,
        "cannot detach areas/start/placements.json/placements/0/prefab: a required reference"
    );
    assert_eq!(
        error.hint.as_deref(),
        Some("set each listed field to another object first, then delete")
    );

    // No users: just the delete.
    assert_eq!(
        commands(&doc, &[delete(&id(6).to_string(), false)]),
        vec![EditCommand::DeleteObject { id: id(6) }]
    );

    let error = refused(&doc, &[delete("campaign:campaign", false)]);
    assert_eq!(error.code, OpCode::Protected);
    assert_eq!(error.pointer, "/ops/0/what");
    assert_eq!(error.message, "the campaign cannot be deleted");
    assert_eq!(
        error.hint.as_deref(),
        Some("delete the objects inside it instead")
    );

    // Applied, the detach leaves no dangling reference and one undo step.
    let mut applied = doc.clone();
    let mut fresh = fresh_ids();
    let receipt =
        apply_ops(&mut applied, &[delete("item:sword", true)], &mut fresh).expect("applies");
    assert_eq!(receipt.receipt.diagnostics, Vec::new());
    assert!(!applied.campaign().index.contains_key(&id(50)));
}

#[test]
fn delete_detaches_in_descending_index_order() {
    // Two list members that name the same item: removals run last index first
    // so the first removal does not shift the second.
    let mut doc = setup();
    doc.apply(EditCommand::InsertValue {
        target: EditTarget::Object(id(4)),
        pointer: "/inventory/-".to_owned(),
        value: quoted(&id(50).to_string()),
    })
    .expect("second member");
    assert_eq!(
        commands(&doc, &[delete("item:sword", true)]),
        vec![
            EditCommand::RemoveValue {
                target: EditTarget::Document(sp("creatures/creature.json")),
                pointer: "/inventory/1".to_owned(),
            },
            EditCommand::RemoveValue {
                target: EditTarget::Document(sp("creatures/creature.json")),
                pointer: "/inventory/0".to_owned(),
            },
            EditCommand::DeleteObject { id: id(50) },
        ]
    );
}

#[test]
fn delete_an_area_takes_its_aggregates() {
    // A second area with a placement of its own, so `placements.json` exists.
    let mut doc = setup();
    let Document::Area(mut yard) = fixture_document("areas/start/area.json") else {
        panic!("the fixture area is an area");
    };
    yard.id = id(60);
    yard.slug = "yard".to_owned();
    yard.name = "fixture.yard".to_owned();
    doc.apply_batch(vec![
        EditCommand::CreateDocument {
            path: sp("areas/yard/area.json"),
            document: Document::Area(yard),
        },
        EditCommand::InsertValue {
            target: EditTarget::Object(id(2)),
            pointer: "/areas/-".to_owned(),
            value: quoted(&id(60).to_string()),
        },
        EditCommand::SetValue {
            target: EditTarget::Document(sp("locale/en.json")),
            pointer: "/strings/fixture.yard".to_owned(),
            value: quoted("Yard"),
        },
        EditCommand::PlaceInstance {
            area: id(60),
            placement: crpg_data::Placement {
                id: id(61),
                slug: "yard-spot".to_owned(),
                name: "fixture.spawn".to_owned(),
                note: None,
                prefab: id(4),
                transform: transform(0),
                overrides: BTreeMap::new(),
                tags: vec![],
            },
        },
    ])
    .expect("second area applies");

    let error = refused(&doc, &[delete("area:yard", false)]);
    assert_eq!(error.code, OpCode::Referenced);
    assert_eq!(error.message, "still used by worlds/world.json/areas/1");

    assert_eq!(
        commands(&doc, &[delete("area:yard", true)]),
        vec![
            EditCommand::RemoveValue {
                target: EditTarget::Document(sp("worlds/world.json")),
                pointer: "/areas/1".to_owned(),
            },
            EditCommand::DeleteDocument {
                path: sp("areas/yard/placements.json"),
            },
            EditCommand::DeleteObject { id: id(60) },
        ]
    );
    let mut applied = doc.clone();
    let mut fresh = fresh_ids();
    apply_ops(&mut applied, &[delete("area:yard", true)], &mut fresh).expect("applies");
    assert!(!applied.campaign().index.contains_key(&id(60)));
    assert!(!applied.campaign().index.contains_key(&id(61)));

    // The start area is the entry: its entry members are required references.
    let error = refused(&doc, &[delete("area:start", true)]);
    assert_eq!(error.code, OpCode::Referenced);
    assert_eq!(
        error.message,
        "cannot detach campaign.json/entry/area, campaign.json/entry/spawn: a required reference"
    );
}

#[test]
fn delete_needs_exactly_one_target() {
    let doc = open();
    let both = Op::Delete(DeleteOp {
        what: Some(r("creature:creature")),
        asset: Some("assets/x.glb".to_owned()),
        detach: false,
    });
    let neither = Op::Delete(DeleteOp {
        what: None,
        asset: None,
        detach: false,
    });
    for op in [both, neither] {
        let error = refused(&doc, &[op]);
        assert_eq!(error.code, OpCode::BadValue);
        assert!(error
            .hint
            .as_deref()
            .is_some_and(|h| h.starts_with("delete ")));
    }
}

#[test]
fn import_and_forget() {
    let mut doc = open();
    let d = digest();
    let ops = [import("art/Goblin.GLB", "goblin", "model", Some(d))];
    assert_eq!(
        commands(&doc, &ops),
        vec![EditCommand::RecordAsset {
            path: sp("assets/models/goblin.glb"),
            record: Some(AssetRecord {
                hash: d,
                import: BTreeMap::new(),
            }),
        }]
    );

    // Refusals.
    let error = refused(&doc, &[import("art/goblin.glb", "goblin", "model", None)]);
    assert_eq!(error.code, OpCode::BadValue);
    assert_eq!(error.pointer, "/ops/0/digest");
    assert_eq!(error.message, "import has no file digest");

    let error = refused(&doc, &[import("art/goblin.glb", "goblin", "song", Some(d))]);
    assert_eq!(error.code, OpCode::UnknownKind);
    assert_eq!(error.pointer, "/ops/0/class");
    assert_eq!(
        error.hint.as_deref(),
        Some("import with class one of: audio, font, model, portrait, texture")
    );

    let error = refused(&doc, &[import("noext", "goblin", "model", Some(d))]);
    assert_eq!(error.code, OpCode::BadValue);
    assert_eq!(error.pointer, "/ops/0/file");

    let error = refused(
        &doc,
        &[import("art/goblin.glb", "Bad Name", "model", Some(d))],
    );
    assert_eq!(error.code, OpCode::BadValue);
    assert_eq!(error.pointer, "/ops/0/as");
    assert_eq!(
        error.message,
        "as is not a short name: lowercase letters, digits and single hyphens"
    );
    assert_eq!(
        error.hint.as_deref(),
        Some("import with an as name of lowercase letters, digits and single hyphens")
    );

    // Every class has its directory.
    for (class, directory) in [
        ("model", "models"),
        ("texture", "textures"),
        ("portrait", "portraits"),
        ("audio", "audio"),
        ("font", "fonts"),
    ] {
        assert_eq!(
            commands(&doc, &[import("a/b.x1", "n", class, Some(d))]),
            vec![EditCommand::RecordAsset {
                path: sp(&format!("assets/{directory}/n.x1")),
                record: Some(AssetRecord {
                    hash: d,
                    import: BTreeMap::new(),
                }),
            }]
        );
    }

    // Import, use, then forget.
    let mut fresh = fresh_ids();
    apply_ops(&mut doc, &ops, &mut fresh).expect("imports");
    apply_ops(
        &mut doc,
        &[set(
            "creature:creature",
            "/model",
            "assets/models/goblin.glb",
        )],
        &mut fresh,
    )
    .expect("sets the model");

    let error = refused(&doc, &[delete_asset("assets/models/goblin.glb", false)]);
    assert_eq!(error.code, OpCode::Referenced);
    assert_eq!(error.pointer, "/ops/0/asset");
    assert_eq!(error.message, "still used by creatures/creature.json/model");

    let detach = [delete_asset("assets/models/goblin.glb", true)];
    assert_eq!(
        commands(&doc, &detach),
        vec![
            EditCommand::RemoveValue {
                target: EditTarget::Document(sp("creatures/creature.json")),
                pointer: "/model".to_owned(),
            },
            EditCommand::RecordAsset {
                path: sp("assets/models/goblin.glb"),
                record: None,
            },
        ]
    );
    let mut applied = doc.clone();
    let receipt = apply_ops(&mut applied, &detach, &mut fresh).expect("forgets");
    assert_eq!(receipt.receipt.diagnostics, Vec::new());

    let error = refused(&doc, &[delete_asset("assets/x.glb", false)]);
    assert_eq!(error.code, OpCode::UnknownRef);
    assert_eq!(error.pointer, "/ops/0/asset");
    assert_eq!(error.message, "no asset assets/x.glb in assets.lock");
    assert_eq!(error.hint.as_deref(), Some("import the asset first"));

    // An unused asset is forgotten with no users.
    let mut unused = open();
    apply_ops(&mut unused, &ops, &mut fresh).expect("imports");
    assert_eq!(
        commands(&unused, &[delete_asset("assets/models/goblin.glb", false)]),
        vec![EditCommand::RecordAsset {
            path: sp("assets/models/goblin.glb"),
            record: None,
        }]
    );

    // A required nullable field (`type: ["string","null"]`, B-S1) is set to
    // null, never removed and never refused.
    let remove = Op::Remove(crpg_edit::RemoveOp {
        what: r("area:start"),
        field: "/ambience".to_owned(),
        value: None,
    });
    assert_eq!(
        commands(&open(), &[remove]),
        vec![EditCommand::SetValue {
            target: EditTarget::Object(id(3)),
            pointer: "/ambience".to_owned(),
            value: b"null\n".to_vec(),
        }]
    );
    let mut wind = open();
    apply_ops(
        &mut wind,
        &[import("art/wind.ogg", "wind", "audio", Some(d))],
        &mut fresh,
    )
    .expect("imports the wind");
    apply_ops(
        &mut wind,
        &[set("area:start", "/ambience", "assets/audio/wind.ogg")],
        &mut fresh,
    )
    .expect("sets the ambience");
    let error = refused(&wind, &[delete_asset("assets/audio/wind.ogg", false)]);
    assert_eq!(error.code, OpCode::Referenced);
    assert_eq!(
        error.message,
        "still used by areas/start/area.json/ambience"
    );
    let detach = [delete_asset("assets/audio/wind.ogg", true)];
    assert_eq!(
        commands(&wind, &detach),
        vec![
            EditCommand::SetValue {
                target: EditTarget::Document(sp("areas/start/area.json")),
                pointer: "/ambience".to_owned(),
                value: b"null\n".to_vec(),
            },
            EditCommand::RecordAsset {
                path: sp("assets/audio/wind.ogg"),
                record: None,
            },
        ]
    );
    let receipt = apply_ops(&mut wind, &detach, &mut fresh).expect("forgets the wind");
    assert_eq!(receipt.receipt.diagnostics, Vec::new());
}

#[test]
fn objects_draw_no_ids_and_bind_no_handles() {
    // B-ID: `rename`, `delete` and `import` take no id from `fresh`.
    let doc = setup();
    let ops = [
        rename("creature:creature", Some("goblin"), Some("Goblin")),
        delete("item:sword", true),
        import("art/goblin.glb", "goblin", "model", Some(digest())),
    ];
    let mut fresh = std::iter::empty::<Ulid>();
    let compiled = compile(&doc, &ops, &mut fresh).expect("needs no ids");
    assert!(compiled.handles.is_empty());
}

#[test]
fn rename_slug_of_a_kind_with_no_slug() {
    // A dialogue node has no `slug`: `unknown_field`, with the table's
    // `<op> with field <names>` hint over the members of the node.
    let mut doc = open();
    doc.apply(EditCommand::CreateDocument {
        path: sp("dialogue/talk.json"),
        document: Document::Dialogue(crpg_data::Dialogue {
            id: id(60),
            slug: "talk".to_owned(),
            name: "fixture.talk".to_owned(),
            note: None,
            entry: id(61),
            nodes: vec![crpg_data::DialogueNode {
                id: id(61),
                body: crpg_data::DialogueBody::NpcLine {
                    speaker: id(4),
                    text_key: "fixture.talk".to_owned(),
                    conditions: vec![],
                    on_enter: vec![],
                    next: None,
                },
            }],
        }),
    })
    .expect("dialogue created");
    let error = refused(&doc, &[rename(&id(61).to_string(), Some("x"), None)]);
    assert_eq!(error.code, OpCode::UnknownField);
    assert_eq!(error.pointer, "/ops/0/slug");
    assert_eq!(error.message, "dialogue_node has no field /slug");
    assert_eq!(
        error.hint.as_deref(),
        Some("rename with field /nodes/0/body")
    );
}
