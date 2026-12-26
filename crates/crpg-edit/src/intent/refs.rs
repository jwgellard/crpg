//! Reference resolution (C4): `@name`, `<kind>:<slug>` and ULID references,
//! resolved against the stage and the handles bound so far (B-F1, B-F2).

use crpg_core::Ulid;
use crpg_data::{Document, ObjectKind, SourcePath};

use crate::intent::{read_value, CompileCtx, OpCode, OpError, Ref};
use crpg_data::JsonValue;

/// A string (`Text` or `Decimal`) value, or `None`.
fn as_text(value: &JsonValue) -> Option<&str> {
    match value {
        JsonValue::Text(text) | JsonValue::Decimal(text) => Some(text),
        _ => None,
    }
}

/// Whether an object kind has a `slug` member (B-F1's list).
fn has_slug(kind: ObjectKind) -> bool {
    !matches!(
        kind,
        ObjectKind::Node | ObjectKind::DialogueNode | ObjectKind::QuestState
    )
}

/// The `bad_value` refusal for text that is not a reference.
fn bad_ref(ctx: &CompileCtx<'_>, pointer: &str) -> OpError {
    OpError::new(
        ctx.op,
        OpCode::BadValue,
        pointer,
        "expected a reference: @name, <kind>:<slug> or an id",
        format!(
            "{} with a reference such as @name, <kind>:<slug> or an id",
            ctx.op_name
        ),
    )
}

/// Resolves one reference to an object identity and kind, against the stage
/// index and the bound handles. `pointer` is the plan pointer for failures.
pub(crate) fn resolve_ref(
    ctx: &CompileCtx<'_>,
    reference: &Ref,
    pointer: &str,
) -> Result<(Ulid, ObjectKind), OpError> {
    let op_name = ctx.op_name;
    let op = ctx.op;
    match reference {
        Ref::Handle(handle) => match ctx.handles.get(handle) {
            Some(id) => {
                let kind = ctx
                    .stage
                    .campaign()
                    .index
                    .get(id)
                    .map(|entry| entry.kind)
                    .ok_or_else(|| {
                        OpError::new(
                            op,
                            OpCode::UnknownRef,
                            pointer,
                            format!("no handle @{handle} in this list"),
                            format!(
                                "create the object first, with as: \"{handle}\" to refer to it as @{handle}"
                            ),
                        )
                    })?;
                Ok((*id, kind))
            }
            None => Err(OpError::new(
                op,
                OpCode::UnknownRef,
                pointer,
                format!("no handle @{handle} in this list"),
                format!(
                    "create the object first, with as: \"{handle}\" to refer to it as @{handle}"
                ),
            )),
        },
        Ref::Id(id) => match ctx.stage.campaign().index.get(id) {
            Some(entry) => Ok((*id, entry.kind)),
            None => Err(OpError::new(
                op,
                OpCode::UnknownRef,
                pointer,
                format!("no object {id}"),
                "create the object first, or use an id that exists",
            )),
        },
        Ref::Slug { kind, slug } => {
            if kind == "actions" {
                return Err(OpError::new(
                    op,
                    OpCode::WrongRefKind,
                    pointer,
                    format!("{reference} is an actions document, not an object"),
                    format!("{op_name} with a reference such as @name, <kind>:<slug> or an id"),
                ));
            }
            let kind_word = kind.replace('-', "_");
            let Some(object_kind) = ObjectKind::from_word(&kind_word) else {
                return Err(OpError::new(
                    op,
                    OpCode::UnknownKind,
                    pointer,
                    format!("unknown reference kind {kind}"),
                    format!("{op_name} with a reference such as @name, <kind>:<slug> or an id"),
                ));
            };
            if !has_slug(object_kind) {
                return Err(OpError::new(
                    op,
                    OpCode::UnknownKind,
                    pointer,
                    format!("unknown reference kind {kind}"),
                    format!("{op_name} with a reference such as @name, <kind>:<slug> or an id"),
                ));
            }
            let mut matches = Vec::new();
            for (id, entry) in &ctx.stage.campaign().index {
                if entry.kind == object_kind {
                    let pointer = format!("{}/slug", entry.pointer);
                    if read_value(ctx, &entry.path, &pointer)
                        .as_ref()
                        .and_then(|v| as_text(v))
                        == Some(slug.as_str())
                    {
                        matches.push((*id, object_kind));
                    }
                }
            }
            match matches.len() {
                0 => Err(OpError::new(
                    op,
                    OpCode::UnknownRef,
                    pointer,
                    format!("no {kind_word} with short name {slug}"),
                    format!("create the {kind_word} first, or rename one to {slug}"),
                )),
                1 => Ok(matches[0]),
                n => Err(OpError::new(
                    op,
                    OpCode::AmbiguousRef,
                    pointer,
                    format!("{n} objects of kind {kind_word} have short name {slug}"),
                    "rename one of them, or refer to it by @name or by id",
                )),
            }
        }
    }
}

/// Resolves a `set`/`add`/`remove` reference to an actions package document by
/// its file name (`actions:<name>` → `actions/<name>.json`). `None` unless
/// `reference` is `Ref::Slug` with kind exactly `actions`.
pub(crate) fn resolve_package(
    ctx: &CompileCtx<'_>,
    reference: &Ref,
    pointer: &str,
) -> Option<Result<SourcePath, OpError>> {
    let Ref::Slug { kind, slug } = reference else {
        return None;
    };
    if kind != "actions" {
        return None;
    }
    let refusal = || {
        OpError::new(
            ctx.op,
            OpCode::UnknownRef,
            pointer,
            format!("no actions document at actions/{slug}.json"),
            "create the actions document first, or use the file name of one that exists",
        )
    };
    let Some(path) = format!("actions/{slug}.json").parse::<SourcePath>().ok() else {
        return Some(Err(refusal()));
    };
    match ctx.stage.campaign().documents.get(&path) {
        Some(Document::Actions(_)) => Some(Ok(path)),
        _ => Some(Err(refusal())),
    }
}

/// Resolves a reference leaf value (B-F1/B-F2): an object reference to its
/// uppercase ULID text, or a `["pool"]` reference kept exactly as written.
pub(crate) fn resolve_ref_leaf(
    ctx: &CompileCtx<'_>,
    kinds: &[String],
    value: &JsonValue,
    value_path: &str,
) -> Result<JsonValue, OpError> {
    let pointer = format!("/ops/{}/value{value_path}", ctx.op);
    let text = match value {
        JsonValue::Text(text) | JsonValue::Decimal(text) => text.clone(),
        _ => return Err(bad_ref(ctx, &pointer)),
    };

    if kinds == ["pool"] {
        match Ref::parse(&text) {
            Some(Ref::Id(_)) => Ok(JsonValue::Text(text)),
            Some(_) => Err(OpError::new(
                ctx.op,
                OpCode::WrongRefKind,
                pointer,
                format!("{text} is not a pool-template id; expected a 26-character id"),
                format!("{} with a reference to a pool-template id", ctx.op_name),
            )),
            None => Err(bad_ref(ctx, &pointer)),
        }
    } else {
        let Some(reference) = Ref::parse(&text) else {
            return Err(bad_ref(ctx, &pointer));
        };
        let (id, found_kind) = resolve_ref(ctx, &reference, &pointer)?;
        let found = found_kind.word();
        if !kinds.iter().any(|kind| kind == found) {
            let joined = crate::intent::hints::join_words(kinds);
            return Err(OpError::new(
                ctx.op,
                OpCode::WrongRefKind,
                pointer,
                format!("{text} is of kind {found}; expected {joined}"),
                format!("{} with a reference to {joined}", ctx.op_name),
            ));
        }
        Ok(JsonValue::Text(id.to_string()))
    }
}
