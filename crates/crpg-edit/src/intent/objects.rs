//! The `rename`, `delete` and `import` operations (B-N1, B-D1–B-D3, B-I1),
//! compiled against the private stage.
//!
//! `rename` and `delete` are the two operations that touch every document a
//! name or an identity lives in; `import` records one asset. None draws an id.

use std::collections::BTreeSet;

use crpg_core::Ulid;
use crpg_data::{
    canonical_json, pointer_tokens, AssetRecord, DiagnosticCode, Document, JsonValue, ObjectKind,
    SourcePath,
};

use crate::intent::schema::{self, FieldKind};
use crate::intent::{fields, read_value, refs, CompileCtx, OpCode, OpError};
use crate::{DeleteOp, EditCommand, EditTarget, ImportOp, Op, RenameOp};

/// The assets lock's logical path.
const ASSETS_LOCK: &str = "assets/assets.lock";

/// Compiles `rename`, `delete` and `import`; no other operation reaches here.
pub(crate) fn compile_op(
    ctx: &CompileCtx<'_>,
    op: &Op,
    fresh: &mut dyn Iterator<Item = Ulid>,
) -> Result<Vec<EditCommand>, OpError> {
    match op {
        Op::Rename(rename) => compile_rename(ctx, rename, fresh),
        Op::Delete(delete) => compile_delete(ctx, delete),
        Op::Import(import) => compile_import(ctx, import),
        other => Err(OpError::new(
            ctx.op,
            OpCode::UnknownOp,
            format!("/ops/{}/op", ctx.op),
            format!("unknown operation {}", other.name()),
            "create, delete, rename, set, add, remove, text, place, move, start, connect, on and import are the operations",
        )),
    }
}

/// The member pointer `/ops/<i>/<member>`.
fn member(ctx: &CompileCtx<'_>, name: &str) -> String {
    format!("/ops/{}/{name}", ctx.op)
}

/// Whether `text` is a short name (Reading 25): `^[a-z0-9]+(-[a-z0-9]+)*$`,
/// 1 to 64 bytes.
fn is_short_name(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= 64
        && text.split('-').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        })
}

/// A parsed logical path; every path built here is valid by construction.
fn source_path(text: &str) -> Option<SourcePath> {
    text.parse().ok()
}

/// The text of a `Text` or `Decimal` value.
fn text_of(value: &JsonValue) -> Option<&str> {
    match value {
        JsonValue::Text(text) | JsonValue::Decimal(text) => Some(text),
        _ => None,
    }
}

/// The `slug` member of the object at `id`, or `None`.
fn slug_of(ctx: &CompileCtx<'_>, id: Ulid) -> Option<String> {
    let entry = ctx.stage.campaign().index.get(&id)?;
    read_value(ctx, &entry.path, &format!("{}/slug", entry.pointer))
        .as_ref()
        .and_then(text_of)
        .map(str::to_owned)
}

// --- rename (B-N1) ---------------------------------------------------------

/// Compiles `rename`: the short name (and the document that carries it), then
/// the display text.
fn compile_rename(
    ctx: &CompileCtx<'_>,
    rename: &RenameOp,
    fresh: &mut dyn Iterator<Item = Ulid>,
) -> Result<Vec<EditCommand>, OpError> {
    let (id, kind) = refs::resolve_ref(ctx, &rename.what, &member(ctx, "what"))?;
    if rename.slug.is_none() && rename.name.is_none() {
        return Err(OpError::new(
            ctx.op,
            OpCode::BadValue,
            format!("/ops/{}", ctx.op),
            "rename needs slug or name",
            "rename with a slug, a name or both",
        ));
    }

    let mut commands = Vec::new();
    if let Some(slug) = &rename.slug {
        commands.extend(slug_commands(ctx, id, kind, slug)?);
    }
    if let Some(name) = &rename.name {
        commands.extend(name_commands(ctx, id, name, &commands, fresh)?);
    }
    Ok(commands)
}

/// The commands that rename an object's short name and, for a root document
/// stored under its slug, the document itself (an area: its three files).
fn slug_commands(
    ctx: &CompileCtx<'_>,
    id: Ulid,
    kind: ObjectKind,
    slug: &str,
) -> Result<Vec<EditCommand>, OpError> {
    let pointer = member(ctx, "slug");
    // A kind with no `slug` member (a node, a dialogue node, a quest state)
    // is `unknown_field`, found by the schema walk like any other field.
    let entry = ctx
        .stage
        .campaign()
        .index
        .get(&id)
        .expect("a resolved reference is indexed");
    let document = &ctx.stage.campaign().documents[&entry.path];
    let schema = ctx
        .schemas
        .get(schema::schema_file_for(document))
        .expect("every document has a schema");
    let tokens = pointer_tokens(&format!("{}/slug", entry.pointer))
        .expect("an index pointer plus /slug is a pointer");
    let root = read_value(ctx, &entry.path, "");
    if let Err(no_field) = schema::walk_field(schema, &tokens, root.as_ref()) {
        return Err(OpError::new(
            ctx.op,
            OpCode::UnknownField,
            pointer,
            format!("{} has no field /slug", kind.word()),
            crate::intent::hints::field_hint(ctx.op_name, &no_field),
        ));
    }
    if !is_short_name(slug) {
        return Err(OpError::new(
            ctx.op,
            OpCode::BadValue,
            pointer,
            "slug is not a short name: lowercase letters, digits and single hyphens",
            "rename with a slug of lowercase letters, digits and single hyphens",
        ));
    }
    // Operations never create a duplicate: an object of the same kind already
    // holds this short name (the object itself included).
    let taken = ctx
        .stage
        .campaign()
        .index
        .iter()
        .filter(|(_, entry)| entry.kind == kind)
        .any(|(other, _)| slug_of(ctx, *other).as_deref() == Some(slug));
    if taken {
        return Err(OpError::new(
            ctx.op,
            OpCode::BadValue,
            pointer,
            format!("a {} with short name {slug} already exists", kind.word()),
            format!("rename with a short name no other {} uses", kind.word()),
        ));
    }

    let entry = ctx
        .stage
        .campaign()
        .index
        .get(&id)
        .expect("a resolved reference is indexed");
    let old = slug_of(ctx, id).unwrap_or_default();
    let mut commands = vec![EditCommand::SetValue {
        target: EditTarget::Object(id),
        pointer: "/slug".to_owned(),
        value: canonical_json(&JsonValue::Text(slug.to_owned()))
            .expect("a short name canonicalizes"),
    }];

    let path = entry.path.as_str();
    let mut moves: Vec<(String, String)> = Vec::new();
    if kind == ObjectKind::Area {
        // `areas/<old>/{area,placements,triggers}.json` → `areas/<s>/…`.
        let directory = path.strip_suffix("/area.json");
        if directory == Some(&format!("areas/{old}")) {
            for file in ["area.json", "placements.json", "triggers.json"] {
                moves.push((
                    format!("areas/{old}/{file}"),
                    format!("areas/{slug}/{file}"),
                ));
            }
        }
    } else if entry.pointer.is_empty() {
        // `<dir>/<old>.json` → `<dir>/<s>.json`.
        if let Some((directory, file)) = path.rsplit_once('/') {
            if file == format!("{old}.json") {
                moves.push((path.to_owned(), format!("{directory}/{slug}.json")));
            }
        }
    }
    for (from, to) in moves {
        let (Some(from), Some(to)) = (source_path(&from), source_path(&to)) else {
            continue;
        };
        if !ctx.stage.campaign().documents.contains_key(&from) {
            continue;
        }
        if ctx.stage.campaign().documents.contains_key(&to) {
            return Err(OpError::new(
                ctx.op,
                OpCode::BadValue,
                member(ctx, "slug"),
                format!("{to} already exists"),
                format!("rename with a short name no other {} uses", kind.word()),
            ));
        }
        commands.push(EditCommand::RenameDocument { from, to });
    }
    Ok(commands)
}

/// The commands that write a display text: B-L1 on `/name` in the default
/// locale. When the short name changes in the same operation the key of an
/// object that has none is made from the new short name.
fn name_commands(
    ctx: &CompileCtx<'_>,
    id: Ulid,
    name: &str,
    earlier: &[EditCommand],
    fresh: &mut dyn Iterator<Item = Ulid>,
) -> Result<Vec<EditCommand>, OpError> {
    let text = Op::Text(crate::TextOp {
        what: crate::Ref::Id(id),
        field: None,
        locale: None,
        value: name.to_owned(),
    });
    let mut staged = None;
    if !earlier.is_empty() {
        let mut copy = ctx.stage.clone();
        if copy.apply_batch(earlier.to_vec()).is_ok() {
            staged = Some(copy);
        }
    }
    let inner = CompileCtx {
        stage: staged.as_ref().unwrap_or(ctx.stage),
        handles: ctx.handles,
        schemas: ctx.schemas,
        op: ctx.op,
        op_name: ctx.op_name,
    };
    fields::compile_op(&inner, &text, fresh).map_err(|mut error| {
        // The text operation names `field`; `rename` has no such member.
        if error.pointer == member(ctx, "field") {
            error.pointer = member(ctx, "name");
        }
        error
    })
}

// --- delete (B-D1–B-D3) -----------------------------------------------------

/// One place that still uses what is being deleted: a file and a pointer in it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct User {
    /// The file text (empty for a finding with no file).
    file: String,
    /// RFC 6901 pointer into the file.
    pointer: String,
}

impl User {
    /// `<file><pointer>`, as the messages print it.
    fn text(&self) -> String {
        format!("{}{}", self.file, self.pointer)
    }
}

/// Compiles `delete` of one object or one asset.
fn compile_delete(ctx: &CompileCtx<'_>, delete: &DeleteOp) -> Result<Vec<EditCommand>, OpError> {
    match (&delete.what, &delete.asset) {
        (Some(what), None) => delete_object(ctx, what, delete.detach),
        (None, Some(asset)) => delete_asset(ctx, asset, delete.detach),
        (None, None) => Err(OpError::new(
            ctx.op,
            OpCode::BadValue,
            member(ctx, "what"),
            "delete needs what",
            "delete with what or asset",
        )),
        (Some(_), Some(_)) => Err(OpError::new(
            ctx.op,
            OpCode::BadValue,
            member(ctx, "asset"),
            "delete takes what or asset, not both",
            "delete with what or asset",
        )),
    }
}

/// A region of the campaign: a document, or the subtree of a pointer in it.
struct Region {
    /// The document.
    path: SourcePath,
    /// Root pointer; empty means the whole document.
    pointer: String,
}

/// Whether `candidate` lies in the subtree rooted at `root` (RFC 6901
/// component boundaries; the empty root holds every pointer).
fn within(root: &str, candidate: &str) -> bool {
    root.is_empty() || candidate == root || candidate.starts_with(&format!("{root}/"))
}

/// Whether a file and pointer lie in any region.
fn in_regions(regions: &[Region], file: &SourcePath, pointer: &str) -> bool {
    regions
        .iter()
        .any(|region| &region.path == file && within(&region.pointer, pointer))
}

/// Compiles `delete` of an object (B-D1, B-D2).
fn delete_object(
    ctx: &CompileCtx<'_>,
    what: &crate::Ref,
    detach: bool,
) -> Result<Vec<EditCommand>, OpError> {
    let pointer = member(ctx, "what");
    let (id, kind) = refs::resolve_ref(ctx, what, &pointer)?;
    if kind == ObjectKind::Campaign {
        return Err(OpError::new(
            ctx.op,
            OpCode::Protected,
            pointer,
            "the campaign cannot be deleted",
            "delete the objects inside it instead",
        ));
    }
    let campaign = ctx.stage.campaign();
    let entry = campaign
        .index
        .get(&id)
        .expect("a resolved reference is indexed");

    // The delete set: the object's subtree, plus an area's two aggregates.
    let mut regions = vec![Region {
        path: entry.path.clone(),
        pointer: entry.pointer.clone(),
    }];
    let mut aggregates = Vec::new();
    if kind == ObjectKind::Area {
        if let Some(directory) = entry.path.as_str().strip_suffix("area.json") {
            for file in ["placements.json", "triggers.json"] {
                if let Some(path) = source_path(&format!("{directory}{file}")) {
                    if campaign.documents.contains_key(&path) {
                        regions.push(Region {
                            path: path.clone(),
                            pointer: String::new(),
                        });
                        aggregates.push(path);
                    }
                }
            }
        }
    }
    let set: Vec<Ulid> = campaign
        .index
        .iter()
        .filter(|(_, other)| in_regions(&regions, &other.path, &other.pointer))
        .map(|(other, _)| *other)
        .collect();

    // Its users: inbound references of every id in the set, from outside it.
    let mut users = BTreeSet::new();
    for member_id in set {
        let bytes = crpg_data::explain_object(campaign, member_id)
            .expect("a staged campaign is structurally sound")
            .expect("an indexed object is explained");
        let report = crpg_data::parse_json(&bytes).expect("a report is JSON");
        let JsonValue::Map(report) = report else {
            continue;
        };
        let Some(JsonValue::List(inbound)) = report.get("inbound") else {
            continue;
        };
        for reference in inbound {
            let JsonValue::Map(reference) = reference else {
                continue;
            };
            let (Some(file), Some(at)) = (
                reference.get("file").and_then(text_of),
                reference.get("pointer").and_then(text_of),
            ) else {
                continue;
            };
            let outside = match source_path(file) {
                Some(path) => !in_regions(&regions, &path, at),
                None => true,
            };
            if outside {
                users.insert(User {
                    file: file.to_owned(),
                    pointer: at.to_owned(),
                });
            }
        }
    }

    let mut commands = detach_commands(ctx, &pointer, users.into_iter().collect(), detach)?;
    for path in aggregates {
        commands.push(EditCommand::DeleteDocument { path });
    }
    commands.push(EditCommand::DeleteObject { id });
    Ok(commands)
}

/// Compiles `delete` of an asset (B-D3, A5).
fn delete_asset(
    ctx: &CompileCtx<'_>,
    asset: &str,
    detach: bool,
) -> Result<Vec<EditCommand>, OpError> {
    let pointer = member(ctx, "asset");
    let path = source_path(asset).filter(|path| {
        source_path(ASSETS_LOCK)
            .and_then(|lock| ctx.stage.campaign().documents.get(&lock))
            .is_some_and(|document| match document {
                Document::AssetsLock(lock) => lock.assets.contains_key(path),
                _ => false,
            })
    });
    let Some(path) = path else {
        return Err(OpError::new(
            ctx.op,
            OpCode::UnknownRef,
            pointer,
            format!("no asset {asset} in assets.lock"),
            "import the asset first",
        ));
    };

    // Users: the `missing_asset` findings that forgetting it would add.
    let forget = EditCommand::RecordAsset { path, record: None };
    let mut probe = ctx.stage.clone();
    probe.apply(forget.clone()).map_err(|error| OpError {
        op: ctx.op,
        code: OpCode::Edit,
        pointer: format!("/ops/{}", ctx.op),
        message: error.to_string(),
        hint: Some(
            "set the field the message names to a value of its type, or remove it".to_owned(),
        ),
        edit: Some(error),
    })?;
    let key = |diagnostic: &crpg_data::Diagnostic| {
        (
            diagnostic.file.as_ref().map(ToString::to_string),
            diagnostic.pointer.clone(),
        )
    };
    let existing: BTreeSet<_> = ctx
        .stage
        .validate()
        .iter()
        .filter(|diagnostic| diagnostic.code == DiagnosticCode::MissingAsset)
        .map(key)
        .collect();
    let users: BTreeSet<User> = probe
        .validate()
        .iter()
        .filter(|diagnostic| diagnostic.code == DiagnosticCode::MissingAsset)
        .map(key)
        .filter(|found| !existing.contains(found))
        .map(|(file, pointer)| User {
            file: file.unwrap_or_default(),
            pointer,
        })
        .collect();

    let mut commands = detach_commands(ctx, &pointer, users.into_iter().collect(), detach)?;
    commands.push(forget);
    Ok(commands)
}

/// B-D2: with no users, no commands; with users and no `detach`, `referenced`;
/// with `detach`, one command per user, or `referenced` listing those that
/// cannot be detached. Commands are ordered by file, then by pointer with
/// numeric tokens compared as numbers, descending.
fn detach_commands(
    ctx: &CompileCtx<'_>,
    pointer: &str,
    users: Vec<User>,
    detach: bool,
) -> Result<Vec<EditCommand>, OpError> {
    if users.is_empty() {
        return Ok(Vec::new());
    }
    let list = |users: &[User]| users.iter().map(User::text).collect::<Vec<_>>().join(", ");
    if !detach {
        return Err(OpError::new(
            ctx.op,
            OpCode::Referenced,
            pointer,
            format!("still used by {}", list(&users)),
            "delete with detach: true to remove these uses, or set them to other objects first",
        ));
    }

    let mut commands = Vec::new();
    let mut stuck = Vec::new();
    for user in &users {
        match detach_command(ctx, user) {
            Some(command) => commands.push((user.clone(), command)),
            None => stuck.push(user.clone()),
        }
    }
    if !stuck.is_empty() {
        return Err(OpError::new(
            ctx.op,
            OpCode::Referenced,
            pointer,
            format!("cannot detach {}: a required reference", list(&stuck)),
            "set each listed field to another object first, then delete",
        ));
    }
    commands.sort_by(|(a, _), (b, _)| {
        a.file
            .cmp(&b.file)
            .then_with(|| pointer_order(&b.pointer, &a.pointer))
    });
    Ok(commands.into_iter().map(|(_, command)| command).collect())
}

/// Orders two pointers token by token, numeric tokens as numbers.
fn pointer_order(a: &str, b: &str) -> std::cmp::Ordering {
    let tokens = |pointer: &str| pointer_tokens(pointer).unwrap_or_default();
    let (a, b) = (tokens(a), tokens(b));
    for (left, right) in a.iter().zip(b.iter()) {
        let order = match (left.parse::<u64>(), right.parse::<u64>()) {
            (Ok(left), Ok(right)) => left.cmp(&right),
            _ => left.cmp(right),
        };
        if order != std::cmp::Ordering::Equal {
            return order;
        }
    }
    a.len().cmp(&b.len())
}

/// The command that detaches one user, from its position in its own document
/// (B-S1): a list member, a map entry or a non-required member is removed; a
/// required nullable member is set to null; anything else cannot be detached.
fn detach_command(ctx: &CompileCtx<'_>, user: &User) -> Option<EditCommand> {
    let file = source_path(&user.file)?;
    let document = ctx.stage.campaign().documents.get(&file)?;
    let schema = ctx.schemas.get(schema::schema_file_for(document))?;
    let tokens = pointer_tokens(&user.pointer).ok()?;
    if tokens.is_empty() {
        return None;
    }
    let root = read_value(ctx, &file, "");
    let facts = schema::walk_field(schema, &tokens, root.as_ref()).ok()?;
    let target = EditTarget::Document(file);
    let remove = || EditCommand::RemoveValue {
        target: target.clone(),
        pointer: user.pointer.clone(),
    };
    match facts.kind {
        FieldKind::ListMember | FieldKind::MapEntry => Some(remove()),
        FieldKind::Member if !facts.required => Some(remove()),
        FieldKind::Member if facts.nullable => Some(EditCommand::SetValue {
            target: target.clone(),
            pointer: user.pointer.clone(),
            value: canonical_json(&JsonValue::Null).expect("null canonicalizes"),
        }),
        FieldKind::Member => None,
    }
}

// --- import (B-I1) ----------------------------------------------------------

/// The asset classes and the directory under `assets/` each is stored in.
const CLASSES: [(&str, &str); 5] = [
    ("model", "models"),
    ("texture", "textures"),
    ("portrait", "portraits"),
    ("audio", "audio"),
    ("font", "fonts"),
];

/// Compiles `import`: one `RecordAsset` (the host has read the file and
/// supplies its digest, Reading 19).
fn compile_import(ctx: &CompileCtx<'_>, import: &ImportOp) -> Result<Vec<EditCommand>, OpError> {
    // `file`: its last path segment has an extension of 1 to 16 letters or digits.
    let extension = import
        .file
        .rsplit('/')
        .next()
        .and_then(|segment| segment.rsplit_once('.'))
        .map(|(_, extension)| extension)
        .filter(|extension| {
            (1..=16).contains(&extension.len())
                && extension.bytes().all(|b| b.is_ascii_alphanumeric())
        });
    let Some(extension) = extension else {
        return Err(OpError::new(
            ctx.op,
            OpCode::BadValue,
            member(ctx, "file"),
            "file has no extension of 1 to 16 letters or digits",
            "import with a file that has an extension, such as art/goblin.glb",
        ));
    };
    if !is_short_name(&import.name) {
        return Err(OpError::new(
            ctx.op,
            OpCode::BadValue,
            member(ctx, "as"),
            "as is not a short name: lowercase letters, digits and single hyphens",
            "import with an as name of lowercase letters, digits and single hyphens",
        ));
    }
    let Some((_, directory)) = CLASSES.iter().find(|(class, _)| *class == import.class) else {
        return Err(OpError::new(
            ctx.op,
            OpCode::UnknownKind,
            member(ctx, "class"),
            format!("unknown asset class {}", import.class),
            "import with class one of: audio, font, model, portrait, texture",
        ));
    };
    let Some(digest) = import.digest else {
        return Err(OpError::new(
            ctx.op,
            OpCode::BadValue,
            member(ctx, "digest"),
            "import has no file digest",
            "import with the digest of the file, which the host fills in before compiling",
        ));
    };
    let path = format!(
        "assets/{directory}/{}.{}",
        import.name,
        extension.to_ascii_lowercase()
    );
    let Some(path) = source_path(&path) else {
        return Err(OpError::new(
            ctx.op,
            OpCode::BadValue,
            member(ctx, "file"),
            format!("{path} is not a valid asset path"),
            "import with a shorter as name and a plain file extension",
        ));
    };
    Ok(vec![EditCommand::RecordAsset {
        path,
        record: Some(AssetRecord {
            hash: digest,
            import: std::collections::BTreeMap::new(),
        }),
    }])
}
