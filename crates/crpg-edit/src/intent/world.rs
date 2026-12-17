//! The `place`, `move`, `start` and `connect` operations (B-W1–B-W4),
//! compiled against the private stage.

use crpg_core::{Fx16_16, Ulid};
use crpg_data::{
    canonical_json, DialogueBody, Document, JsonValue, ObjectKind, Placement, QuestTransition,
    Transform,
};

use crate::intent::recipes::{
    bad_value, check_handle, default_text, doc_at, draw, free_key, id_bytes, is_short_name, member,
    resolve_kind, slug_of, slug_taken, source_path, wrong_kind, Stager,
};
use crate::intent::{refs, units, Built, CompileCtx, OpCode, OpError};
use crate::{ConnectOp, EditCommand, EditTarget, MoveOp, Op, PlaceOp, StartOp};
use std::collections::BTreeMap;

/// The kinds a placement can instance.
const PREFABS: [ObjectKind; 3] = [ObjectKind::Creature, ObjectKind::Item, ObjectKind::Prop];

/// Compiles `place`, `move`, `start` and `connect`.
pub(crate) fn compile_op(
    ctx: &CompileCtx<'_>,
    op: &Op,
    fresh: &mut dyn Iterator<Item = Ulid>,
) -> Result<Built, OpError> {
    match op {
        Op::Place(place) => compile_place(ctx, place, fresh),
        Op::Move(move_op) => compile_move(ctx, move_op),
        Op::Start(start) => compile_start(ctx, start),
        Op::Connect(connect) => compile_connect(ctx, connect),
        other => Err(OpError::new(
            ctx.op,
            OpCode::UnknownOp,
            format!("/ops/{}/op", ctx.op),
            format!("unknown operation {}", other.name()),
            "create, delete, rename, set, add, remove, text, place, move, start, connect, on and import are the operations",
        )),
    }
}

/// Reads one decimal triple (B-U1): metres, degrees or a scale factor.
fn triple(ctx: &CompileCtx<'_>, name: &str, values: &[String; 3]) -> Result<[Fx16_16; 3], OpError> {
    let mut out = [Fx16_16::from_raw(0); 3];
    for (index, text) in values.iter().enumerate() {
        let value = JsonValue::Text(text.clone());
        match units::decimal_raw(&value) {
            Ok(raw) => out[index] = raw,
            Err(_) => {
                let pointer = format!("{}/{index}", member(ctx, name));
                return Err(units::decimal_error(ctx.op, &pointer, &value, ctx.op_name));
            }
        }
    }
    Ok(out)
}

/// The display-name key of a creature, item or prop.
fn prefab_name_key(document: &Document) -> Option<&str> {
    match document {
        Document::Creature(creature) => Some(&creature.name),
        Document::Item(item) => Some(&item.name),
        Document::Prop(prop) => Some(&prop.name),
        _ => None,
    }
}

/// Compiles `place` (B-W1).
fn compile_place(
    ctx: &CompileCtx<'_>,
    place: &PlaceOp,
    fresh: &mut dyn Iterator<Item = Ulid>,
) -> Result<Built, OpError> {
    let prefab = resolve_kind(ctx, &place.what, &member(ctx, "what"), &PREFABS)?;
    let area = resolve_kind(ctx, &place.area, &member(ctx, "area"), &[ObjectKind::Area])?;
    let position = triple(ctx, "at", &place.at)?;
    let rotation = match &place.rotation {
        Some(values) => triple(ctx, "rotation", values)?,
        None => [Fx16_16::from_raw(0); 3],
    };
    let scale = match &place.scale {
        Some(values) => triple(ctx, "scale", values)?,
        None => [Fx16_16::from_raw(65_536); 3],
    };
    check_handle(ctx, place.handle.as_ref())?;

    // The short name (Reading 25): explicit, else `as`, else the prefab's.
    let taken = |slug: &str| slug_taken(ctx.stage, ObjectKind::Placement, slug);
    let slug = match &place.slug {
        Some(slug) => {
            if !is_short_name(slug) {
                return Err(bad_value(
                    ctx,
                    member(ctx, "slug"),
                    "slug is not a short name: lowercase letters, digits and single hyphens",
                    "a slug of lowercase letters, digits and single hyphens",
                ));
            }
            if taken(slug) {
                return Err(bad_value(
                    ctx,
                    member(ctx, "slug"),
                    format!("a placement with short name {slug} already exists"),
                    "a short name no other placement uses",
                ));
            }
            slug.clone()
        }
        None => {
            let base = place
                .handle
                .clone()
                .or_else(|| slug_of(ctx.stage, prefab))
                .unwrap_or_else(|| "placement".to_owned());
            let mut candidate = base.clone();
            let mut n = 2_u64;
            while taken(&candidate) {
                candidate = format!("{base}-{n}");
                n += 1;
            }
            candidate
        }
    };

    let id = draw(ctx, fresh, 1)?[0];
    let key = free_key(ctx.stage, "placement", &slug);
    let text = place.name.clone().unwrap_or_else(|| {
        doc_at(ctx.stage, prefab)
            .and_then(|(document, _)| prefab_name_key(document))
            .and_then(|key| default_text(ctx.stage, key))
            .or_else(|| slug_of(ctx.stage, prefab))
            .unwrap_or_else(|| slug.clone())
    });
    let mut stager = Stager::new(ctx);
    stager.push(
        ctx,
        vec![EditCommand::PlaceInstance {
            area,
            placement: Placement {
                id,
                slug,
                name: key,
                note: None,
                prefab,
                transform: Transform {
                    position,
                    rotation,
                    scale,
                },
                overrides: BTreeMap::new(),
                tags: place.tags.clone(),
            },
        }],
    )?;
    stager.text(ctx, id, "/name", &text)?;
    let handles = place
        .handle
        .iter()
        .map(|handle| (handle.clone(), id))
        .collect();
    Ok(Built {
        commands: stager.commands,
        handles,
    })
}

/// A placement's current transform in the stage.
fn placement_transform(
    ctx: &CompileCtx<'_>,
    id: Ulid,
) -> Option<(Transform, crpg_data::SourcePath)> {
    let (document, entry) = doc_at(ctx.stage, id)?;
    match document {
        Document::Placements(aggregate) => aggregate
            .placements
            .iter()
            .find(|placement| placement.id == id)
            .map(|placement| (placement.transform.clone(), entry.path.clone())),
        _ => None,
    }
}

/// Compiles `move` (B-W2).
fn compile_move(ctx: &CompileCtx<'_>, op: &MoveOp) -> Result<Built, OpError> {
    let id = resolve_kind(
        ctx,
        &op.what,
        &member(ctx, "what"),
        &[ObjectKind::Placement],
    )?;
    let position = op
        .at
        .as_ref()
        .map(|values| triple(ctx, "at", values))
        .transpose()?;
    let rotation = op
        .rotation
        .as_ref()
        .map(|values| triple(ctx, "rotation", values))
        .transpose()?;
    let scale = op
        .scale
        .as_ref()
        .map(|values| triple(ctx, "scale", values))
        .transpose()?;
    if position.is_none() && rotation.is_none() && scale.is_none() {
        return Err(bad_value(
            ctx,
            format!("/ops/{}", ctx.op),
            "move needs at, rotation or scale",
            "at, rotation or scale",
        ));
    }
    let Some((mut transform, _)) = placement_transform(ctx, id) else {
        return Err(wrong_kind(
            ctx,
            &op.what,
            ObjectKind::Placement,
            &member(ctx, "what"),
            &[ObjectKind::Placement],
        ));
    };
    if let Some(position) = position {
        transform.position = position;
    }
    if let Some(rotation) = rotation {
        transform.rotation = rotation;
    }
    if let Some(scale) = scale {
        transform.scale = scale;
    }
    Ok(vec![EditCommand::MovePlacement {
        placement: id,
        transform,
    }]
    .into())
}

/// Compiles `start` (B-W3): one `SetValue` of `/entry`.
fn compile_start(ctx: &CompileCtx<'_>, op: &StartOp) -> Result<Built, OpError> {
    let pointer = member(ctx, "what");
    let spawn = resolve_kind(ctx, &op.what, &pointer, &[ObjectKind::Placement])?;
    let Some((Document::Placements(aggregate), _)) = doc_at(ctx.stage, spawn) else {
        return Err(bad_value(
            ctx,
            pointer,
            "the placement has no area",
            "a placement in an area",
        ));
    };
    let area = aggregate.area;
    let worlds: Vec<Ulid> = ctx
        .stage
        .campaign()
        .documents
        .values()
        .filter_map(|document| match document {
            Document::World(world) if world.areas.contains(&area) => Some(world.id),
            _ => None,
        })
        .collect();
    let world = match worlds.as_slice() {
        [one] => *one,
        [] => {
            return Err(OpError::new(
                ctx.op,
                OpCode::UnknownRef,
                pointer,
                format!("area {area} is in no world"),
                "create the object first, or use an id that exists",
            ))
        }
        many => {
            return Err(OpError::new(
                ctx.op,
                OpCode::AmbiguousRef,
                pointer,
                format!("area {area} is in {} worlds", many.len()),
                "rename one of them, or refer to it by @name or by id",
            ))
        }
    };
    let entry = JsonValue::Map(BTreeMap::from([
        ("area".to_owned(), JsonValue::Text(area.to_string())),
        ("spawn".to_owned(), JsonValue::Text(spawn.to_string())),
        ("world".to_owned(), JsonValue::Text(world.to_string())),
    ]));
    Ok(vec![EditCommand::SetValue {
        target: EditTarget::Document(source_path("campaign.json").expect("a valid path")),
        pointer: "/entry".to_owned(),
        value: canonical_json(&entry).expect("an entry canonicalizes"),
    }]
    .into())
}

/// Compiles `connect` (B-W4).
fn compile_connect(ctx: &CompileCtx<'_>, op: &ConnectOp) -> Result<Built, OpError> {
    let from_pointer = member(ctx, "from");
    let to_pointer = member(ctx, "to");
    let (from, from_kind) = refs::resolve_ref(ctx, &op.from, &from_pointer)?;
    match from_kind {
        ObjectKind::DialogueNode => {
            let body = match doc_at(ctx.stage, from) {
                Some((Document::Dialogue(dialogue), _)) => dialogue
                    .nodes
                    .iter()
                    .find(|node| node.id == from)
                    .map(|node| node.body.clone()),
                _ => None,
            };
            let (target_kind, pointer) = match body {
                Some(DialogueBody::NpcLine { .. } | DialogueBody::PlayerChoice { .. }) => {
                    (ObjectKind::DialogueNode, "/body/next")
                }
                Some(DialogueBody::Jump { .. }) => (ObjectKind::DialogueNode, "/body/target"),
                Some(DialogueBody::Link { .. }) => (ObjectKind::Dialogue, "/body/target"),
                _ => {
                    return Err(bad_value(
                        ctx,
                        from_pointer,
                        format!("{} is an end and continues nowhere", op.from),
                        "from, a line, a choice, a jump or a link",
                    ))
                }
            };
            let to = resolve_kind(ctx, &op.to, &to_pointer, &[target_kind])?;
            Ok(vec![EditCommand::SetValue {
                target: EditTarget::Object(from),
                pointer: pointer.to_owned(),
                value: id_bytes(to),
            }]
            .into())
        }
        ObjectKind::QuestState => {
            let to = resolve_kind(ctx, &op.to, &to_pointer, &[ObjectKind::QuestState])?;
            let same_quest = match (
                ctx.stage.campaign().index.get(&from),
                ctx.stage.campaign().index.get(&to),
            ) {
                (Some(a), Some(b)) => a.path == b.path,
                _ => false,
            };
            if !same_quest {
                return Err(bad_value(
                    ctx,
                    to_pointer,
                    format!("{} is a state of another quest", op.to),
                    "to, a state of the same quest",
                ));
            }
            let exists = match doc_at(ctx.stage, from) {
                Some((Document::Quest(quest), _)) => quest
                    .states
                    .iter()
                    .find(|state| state.id == from)
                    .is_some_and(|state| state.transitions.iter().any(|t| t.target == to)),
                _ => false,
            };
            if exists {
                return Err(bad_value(
                    ctx,
                    to_pointer,
                    format!("{} already moves to {}", op.from, op.to),
                    "a state this one does not move to yet",
                ));
            }
            let transition = QuestTransition {
                target: to,
                note: None,
            };
            Ok(vec![EditCommand::InsertValue {
                target: EditTarget::Object(from),
                pointer: "/transitions/-".to_owned(),
                value: canonical_json(&transition).expect("a transition canonicalizes"),
            }]
            .into())
        }
        other => Err(wrong_kind(
            ctx,
            &op.from,
            other,
            &from_pointer,
            &[ObjectKind::DialogueNode, ObjectKind::QuestState],
        )),
    }
}
