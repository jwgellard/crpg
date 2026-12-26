//! The `set`, `add`, `remove` and `text` operations (B-O1–B-O4, B-L1, B-S2–S4),
//! compiled against the private stage.

use crpg_core::Ulid;
use crpg_data::{
    canonical_json, pointer_tokens, Document, IndexEntry, LocaleDocument, ObjectKind, SourcePath,
};

use crate::intent::schema::{self, convert_value, FieldFacts, FieldKind};
use crate::intent::{read_value, refs, CompileCtx, OpCode, OpError};
use crate::{AddOp, EditCommand, EditTarget, Op, RemoveOp, SetOp, TextOp};
use crpg_data::JsonValue;

/// Compiles one operation. The nine later operations are staged but not
/// implemented in this part.
pub(crate) fn compile_op(
    ctx: &CompileCtx<'_>,
    op: &Op,
    _fresh: &mut dyn Iterator<Item = Ulid>,
) -> Result<Vec<EditCommand>, OpError> {
    match op {
        Op::Set(set) => compile_set(ctx, set),
        Op::Add(add) => compile_add(ctx, add),
        Op::Remove(remove) => compile_remove(ctx, remove),
        Op::Text(text) => compile_text(ctx, text),
        other => Err(OpError::new(
            ctx.op,
            OpCode::UnknownOp,
            format!("/ops/{}/op", ctx.op),
            format!("unknown operation {}", other.name()),
            "create, delete, rename, set, add, remove, text, place, move, start, connect, on and import are the operations",
        )),
    }
}

/// The index entry for an already-resolved id.
fn entry<'a>(ctx: &'a CompileCtx<'_>, id: Ulid) -> &'a IndexEntry {
    ctx.stage
        .campaign()
        .index
        .get(&id)
        .expect("a resolved reference is indexed")
}

/// The campaign manifest id.
fn campaign_id(ctx: &CompileCtx<'_>) -> Ulid {
    ctx.stage
        .campaign()
        .documents
        .values()
        .find_map(|document| match document {
            Document::Campaign(campaign) => Some(campaign.id),
            _ => None,
        })
        .expect("a campaign is always present")
}

/// The first RFC 6901 token of a pointer (the pointer must start with `/`).
fn first_token(pointer: &str) -> Option<&str> {
    pointer
        .strip_prefix('/')
        .and_then(|rest| rest.split('/').next())
}

/// Resolves one field against the document schema at `path`, starting from
/// `prefix`'s position (empty for a whole document) (B-S2). `kind_word` is the
/// report spelling.
fn resolve_field(
    ctx: &CompileCtx<'_>,
    path: &SourcePath,
    prefix: &str,
    field: &str,
    kind_word: &str,
) -> Result<FieldFacts, OpError> {
    let tokens = pointer_tokens(field).map_err(|_| bad_pointer(ctx, field))?;
    if tokens.is_empty() {
        return Err(bad_pointer(ctx, field));
    }
    let absolute = format!("{prefix}{field}");
    let all_tokens = pointer_tokens(&absolute).expect("a prefix plus a valid pointer is a pointer");
    let document = &ctx.stage.campaign().documents[path];
    let schema = ctx
        .schemas
        .get(schema::schema_file_for(document))
        .expect("every document has a schema");
    let root_value = read_value(ctx, path, "");
    schema::walk_field(schema, &all_tokens, root_value.as_ref()).map_err(|no_field| {
        OpError::new(
            ctx.op,
            OpCode::UnknownField,
            format!("/ops/{}/field", ctx.op),
            format!("{kind_word} has no field {field}"),
            crate::intent::hints::field_hint(ctx.op_name, &no_field),
        )
    })
}

/// The `bad_value` refusal for a field that is not RFC 6901 text.
fn bad_pointer(ctx: &CompileCtx<'_>, field: &str) -> OpError {
    OpError::new(
        ctx.op,
        OpCode::BadValue,
        format!("/ops/{}/field", ctx.op),
        format!("{field} is not a pointer"),
        format!("{} with a JSON pointer such as /slug", ctx.op_name),
    )
}

/// The schema of the document at `path`.
fn document_schema<'a>(ctx: &'a CompileCtx<'_>, path: &SourcePath) -> &'a JsonValue {
    let document = &ctx.stage.campaign().documents[path];
    ctx.schemas
        .get(schema::schema_file_for(document))
        .expect("every document has a schema")
}

/// The `protected` refusal (B-S3) for `set`.
fn check_protected(ctx: &CompileCtx<'_>, kind: ObjectKind, field: &str) -> Result<(), OpError> {
    let first = first_token(field);
    if first == Some("id") {
        return Err(OpError::new(
            ctx.op,
            OpCode::Protected,
            format!("/ops/{}/field", ctx.op),
            "ids never change",
            "create a new object instead",
        ));
    }
    if kind == ObjectKind::Campaign {
        if let Some(token) = first {
            if ["package", "engine", "requires"].contains(&token) {
                return Err(OpError::new(
                    ctx.op,
                    OpCode::Protected,
                    format!("/ops/{}/field", ctx.op),
                    format!("campaign.json/{token} is protected"),
                    "set another field; package, engine and requires change only through crpgc",
                ));
            }
        }
    }
    Ok(())
}

/// The plan pointer of the whole value of a `set`/`add` operation.
fn value_pointer(ctx: &CompileCtx<'_>) -> String {
    format!("/ops/{}/value", ctx.op)
}

/// The message word for an actions package document.
const PACKAGE_WORD: &str = "actions";

/// Compiles `set` (B-O1, B-O4).
fn compile_set(ctx: &CompileCtx<'_>, set: &SetOp) -> Result<Vec<EditCommand>, OpError> {
    let pointer = format!("/ops/{}/what", ctx.op);
    if let Some(package) = refs::resolve_package(ctx, &set.what, &pointer) {
        return package_set(ctx, &package?, &set.field, &set.value);
    }
    let (id, kind) = refs::resolve_ref(ctx, &set.what, &pointer)?;
    if kind == ObjectKind::Placement {
        return placement_set(ctx, id, set);
    }
    object_set(ctx, id, kind, &set.field, &set.value)
}

/// Compiles `set` on a non-placement object.
fn object_set(
    ctx: &CompileCtx<'_>,
    id: Ulid,
    kind: ObjectKind,
    field: &str,
    value: &JsonValue,
) -> Result<Vec<EditCommand>, OpError> {
    let entry = entry(ctx, id);
    let facts = resolve_field(ctx, &entry.path, &entry.pointer, field, kind.word())?;
    check_protected(ctx, kind, field)?;
    if facts.keywords.locale_key {
        return text_write(ctx, id, field, None, &leaf_text(ctx, value)?);
    }
    let schema = document_schema(ctx, &entry.path);
    let converted = convert_value(
        ctx,
        schema,
        &facts.raw,
        &facts.keywords,
        value,
        kind.word(),
        field,
        "",
    )?;
    let bytes = canonical_json(&converted).expect("a converted value canonicalizes");
    Ok(vec![EditCommand::SetValue {
        target: EditTarget::Object(id),
        pointer: field.to_owned(),
        value: bytes,
    }])
}

/// Compiles `set` on an actions package document (B5, B7).
fn package_set(
    ctx: &CompileCtx<'_>,
    path: &SourcePath,
    field: &str,
    value: &JsonValue,
) -> Result<Vec<EditCommand>, OpError> {
    let facts = resolve_field(ctx, path, "", field, PACKAGE_WORD)?;
    let schema = document_schema(ctx, path);
    let converted = convert_value(
        ctx,
        schema,
        &facts.raw,
        &facts.keywords,
        value,
        PACKAGE_WORD,
        field,
        "",
    )?;
    let bytes = canonical_json(&converted).expect("a converted value canonicalizes");
    Ok(vec![EditCommand::SetValue {
        target: EditTarget::Document(path.clone()),
        pointer: field.to_owned(),
        value: bytes,
    }])
}

/// Compiles `add` (B-O2).
fn compile_add(ctx: &CompileCtx<'_>, add: &AddOp) -> Result<Vec<EditCommand>, OpError> {
    let pointer = format!("/ops/{}/what", ctx.op);
    if let Some(package) = refs::resolve_package(ctx, &add.what, &pointer) {
        return package_add(ctx, &package?, add);
    }
    let (id, kind) = refs::resolve_ref(ctx, &add.what, &pointer)?;
    let entry = entry(ctx, id);
    let facts = resolve_field(ctx, &entry.path, &entry.pointer, &add.field, kind.word())?;
    check_protected(ctx, kind, &add.field)?;
    let items = schema::array_items(&facts.node).ok_or_else(|| {
        OpError::new(
            ctx.op,
            OpCode::BadValue,
            format!("/ops/{}/field", ctx.op),
            format!("{} is not a list", add.field),
            format!("{} with a list field", ctx.op_name),
        )
    })?;
    let schema = document_schema(ctx, &entry.path);
    let converted = convert_value(
        ctx,
        schema,
        items,
        &facts.keywords,
        &add.value,
        kind.word(),
        &add.field,
        "",
    )?;
    let bytes = canonical_json(&converted).expect("a converted value canonicalizes");
    let pointer = match add.index {
        Some(index) => format!("{}/{}", add.field, index),
        None => format!("{}/-", add.field),
    };
    Ok(vec![EditCommand::InsertValue {
        target: EditTarget::Object(id),
        pointer,
        value: bytes,
    }])
}

/// Compiles `add` on an actions package document (B5, B7).
fn package_add(
    ctx: &CompileCtx<'_>,
    path: &SourcePath,
    add: &AddOp,
) -> Result<Vec<EditCommand>, OpError> {
    let facts = resolve_field(ctx, path, "", &add.field, PACKAGE_WORD)?;
    let items = schema::array_items(&facts.node).ok_or_else(|| {
        OpError::new(
            ctx.op,
            OpCode::BadValue,
            format!("/ops/{}/field", ctx.op),
            format!("{} is not a list", add.field),
            format!("{} with a list field", ctx.op_name),
        )
    })?;
    let schema = document_schema(ctx, path);
    let converted = convert_value(
        ctx,
        schema,
        items,
        &facts.keywords,
        &add.value,
        PACKAGE_WORD,
        &add.field,
        "",
    )?;
    let bytes = canonical_json(&converted).expect("a converted value canonicalizes");
    let pointer = match add.index {
        Some(index) => format!("{}/{}", add.field, index),
        None => format!("{}/-", add.field),
    };
    Ok(vec![EditCommand::InsertValue {
        target: EditTarget::Document(path.clone()),
        pointer,
        value: bytes,
    }])
}

/// Compiles `remove` (B-O3, B-O4).
fn compile_remove(ctx: &CompileCtx<'_>, remove: &RemoveOp) -> Result<Vec<EditCommand>, OpError> {
    let pointer = format!("/ops/{}/what", ctx.op);
    if let Some(package) = refs::resolve_package(ctx, &remove.what, &pointer) {
        return package_remove(ctx, &package?, remove);
    }
    let (id, kind) = refs::resolve_ref(ctx, &remove.what, &pointer)?;
    if kind == ObjectKind::Placement {
        return placement_remove(ctx, id, remove);
    }
    let entry = entry(ctx, id);
    let facts = resolve_field(ctx, &entry.path, &entry.pointer, &remove.field, kind.word())?;
    check_protected(ctx, kind, &remove.field)?;

    if let Some(value) = &remove.value {
        return remove_list_member(
            ctx,
            &entry.path,
            &entry.pointer,
            EditTarget::Object(id),
            &remove.field,
            &facts,
            value,
            kind.word(),
        );
    }

    remove_field(ctx, EditTarget::Object(id), &remove.field, &facts)
}

/// Compiles `remove` on an actions package document (B5, B7).
fn package_remove(
    ctx: &CompileCtx<'_>,
    path: &SourcePath,
    remove: &RemoveOp,
) -> Result<Vec<EditCommand>, OpError> {
    let facts = resolve_field(ctx, path, "", &remove.field, PACKAGE_WORD)?;
    let target = EditTarget::Document(path.clone());
    if let Some(value) = &remove.value {
        return remove_list_member(
            ctx,
            path,
            "",
            target,
            &remove.field,
            &facts,
            value,
            PACKAGE_WORD,
        );
    }
    remove_field(ctx, target, &remove.field, &facts)
}

/// The `remove` command with a `value` (B-O3): `field` must be a list and the
/// first member equal to the converted value is removed; none is `bad_value`.
#[allow(clippy::too_many_arguments)]
fn remove_list_member(
    ctx: &CompileCtx<'_>,
    path: &SourcePath,
    prefix: &str,
    target: EditTarget,
    field: &str,
    facts: &FieldFacts,
    value: &JsonValue,
    kind_word: &str,
) -> Result<Vec<EditCommand>, OpError> {
    let items = schema::array_items(&facts.node).ok_or_else(|| {
        OpError::new(
            ctx.op,
            OpCode::BadValue,
            format!("/ops/{}/field", ctx.op),
            format!("{field} is not a list"),
            format!("{} with a list field", ctx.op_name),
        )
    })?;
    let schema = document_schema(ctx, path);
    let converted = convert_value(
        ctx,
        schema,
        items,
        &facts.keywords,
        value,
        kind_word,
        field,
        "",
    )?;
    let absolute = format!("{prefix}{field}");
    let members = match read_value(ctx, path, &absolute) {
        Some(JsonValue::List(members)) => members,
        _ => Vec::new(),
    };
    let Some(index) = members.iter().position(|member| member == &converted) else {
        return Err(OpError::new(
            ctx.op,
            OpCode::BadValue,
            value_pointer(ctx),
            format!("{field} has no member equal to the value"),
            format!("{} with a value that is in the list", ctx.op_name),
        ));
    };
    Ok(vec![EditCommand::RemoveValue {
        target,
        pointer: format!("{field}/{index}"),
    }])
}

/// The `remove` command for a field without a value (B-O3).
fn remove_field(
    ctx: &CompileCtx<'_>,
    target: EditTarget,
    field: &str,
    facts: &FieldFacts,
) -> Result<Vec<EditCommand>, OpError> {
    match facts.kind {
        FieldKind::ListMember | FieldKind::MapEntry => Ok(vec![EditCommand::RemoveValue {
            target,
            pointer: field.to_owned(),
        }]),
        FieldKind::Member if !facts.required => Ok(vec![EditCommand::RemoveValue {
            target,
            pointer: field.to_owned(),
        }]),
        FieldKind::Member if facts.nullable => {
            let bytes = canonical_json(&JsonValue::Null).expect("null canonicalizes");
            Ok(vec![EditCommand::SetValue {
                target,
                pointer: field.to_owned(),
                value: bytes,
            }])
        }
        FieldKind::Member => Err(OpError::new(
            ctx.op,
            OpCode::BadValue,
            format!("/ops/{}/field", ctx.op),
            format!("{field} is required; set it instead"),
            format!("set {field} to another value instead"),
        )),
    }
}

/// Compiles `text` (B-L1).
fn compile_text(ctx: &CompileCtx<'_>, text: &TextOp) -> Result<Vec<EditCommand>, OpError> {
    let pointer = format!("/ops/{}/what", ctx.op);
    let (id, _kind) = refs::resolve_ref(ctx, &text.what, &pointer)?;
    let field = text.field.clone().unwrap_or_else(|| "/name".to_owned());
    text_write(ctx, id, &field, text.locale.clone(), &text.value)
}

/// The string of a `set` value on a text field (a `Decimal` reads as `Text`).
fn leaf_text(ctx: &CompileCtx<'_>, value: &JsonValue) -> Result<String, OpError> {
    match value {
        JsonValue::Text(text) | JsonValue::Decimal(text) => Ok(text.clone()),
        _ => Err(OpError::new(
            ctx.op,
            OpCode::BadValue,
            value_pointer(ctx),
            "expected a text value",
            format!("{} with a text value", ctx.op_name),
        )),
    }
}

/// The default locale (Reading 14): `en` when present, else the lexically
/// first locale document, else `en`.
fn default_locale(ctx: &CompileCtx<'_>) -> String {
    if let Some(Document::Locale(locale)) = ctx
        .stage
        .campaign()
        .documents
        .get(&"locale/en.json".parse::<SourcePath>().expect("valid path"))
    {
        if locale.locale == "en" {
            return "en".to_owned();
        }
    }
    let mut locales: Vec<String> = ctx
        .stage
        .campaign()
        .documents
        .values()
        .filter_map(|document| match document {
            Document::Locale(locale) => Some(locale.locale.clone()),
            _ => None,
        })
        .collect();
    locales.sort();
    locales
        .into_iter()
        .next()
        .unwrap_or_else(|| "en".to_owned())
}

/// Whether a locale tag matches `^[a-z]{2,3}(-[A-Za-z0-9]{1,8})*$`.
fn valid_locale(locale: &str) -> bool {
    let mut parts = locale.split('-');
    let Some(first) = parts.next() else {
        return false;
    };
    if !(2..=3).contains(&first.len()) || !first.bytes().all(|b| b.is_ascii_lowercase()) {
        return false;
    }
    parts.all(|part| {
        (1..=8).contains(&part.len()) && part.bytes().all(|b| b.is_ascii_alphanumeric())
    })
}

/// Writes one text field's words in one locale (B-L1): a `SetValue` on the
/// locale document, or a `CreateDocument` when that document is absent.
fn text_write(
    ctx: &CompileCtx<'_>,
    id: Ulid,
    field: &str,
    locale: Option<String>,
    text: &str,
) -> Result<Vec<EditCommand>, OpError> {
    let entry = entry(ctx, id);
    let facts = resolve_field(ctx, &entry.path, &entry.pointer, field, entry.kind.word())?;
    if !facts.keywords.locale_key {
        return Err(OpError::new(
            ctx.op,
            OpCode::BadValue,
            format!("/ops/{}/field", ctx.op),
            format!("{field} is not a text field"),
            format!("{} with a text field such as /name", ctx.op_name),
        ));
    }

    let absolute = format!("{}{field}", entry.pointer);
    let key = read_value(ctx, &entry.path, &absolute)
        .as_ref()
        .and_then(|value| match value {
            JsonValue::Text(text) | JsonValue::Decimal(text) => Some(text.clone()),
            _ => None,
        })
        .unwrap_or_default();

    let mut commands = Vec::new();
    let key = if key.is_empty() {
        let generated = generate_key(ctx, entry);
        let bytes = canonical_json(&generated).expect("a key canonicalizes");
        commands.push(EditCommand::SetValue {
            target: EditTarget::Object(id),
            pointer: field.to_owned(),
            value: bytes,
        });
        generated
    } else {
        key
    };

    let locale = locale.unwrap_or_else(|| default_locale(ctx));
    if !valid_locale(&locale) {
        return Err(OpError::new(
            ctx.op,
            OpCode::BadValue,
            format!("/ops/{}/locale", ctx.op),
            format!("{locale} is not a locale"),
            format!("{} with a locale such as en or en-US", ctx.op_name),
        ));
    }

    let path: SourcePath = format!("locale/{locale}.json")
        .parse()
        .expect("valid locale path");
    let campaign = campaign_id(ctx);
    if ctx.stage.campaign().documents.contains_key(&path) {
        let pointer = format!("/strings/{}", schema::escape_token(&key));
        let bytes = canonical_json(text).expect("text canonicalizes");
        commands.push(EditCommand::SetValue {
            target: EditTarget::Document(path),
            pointer,
            value: bytes,
        });
    } else {
        commands.push(EditCommand::CreateDocument {
            path,
            document: Document::Locale(LocaleDocument {
                campaign,
                locale,
                strings: std::collections::BTreeMap::from([(key, text.to_owned())]),
                note: None,
            }),
        });
    }
    Ok(commands)
}

/// A generated locale key (Reading 14), made free by appending `-2`, `-3`, …
/// for the `<kind word>.<slug>` form; quest states and dialogue nodes use
/// `quest_state.<quest slug>.<n>` and `dialogue_node.<dialogue slug>.<n>` with
/// the least unused `n` from 1 (their owner's slug comes from the file name).
fn generate_key(ctx: &CompileCtx<'_>, entry: &IndexEntry) -> String {
    match entry.kind {
        ObjectKind::DialogueNode => {
            numbered_key(ctx, "dialogue_node", owner_slug(entry).as_deref())
        }
        ObjectKind::QuestState => numbered_key(ctx, "quest_state", owner_slug(entry).as_deref()),
        _ => {
            let absolute = format!("{}/slug", entry.pointer);
            let slug = read_value(ctx, &entry.path, &absolute)
                .and_then(|value| match value {
                    JsonValue::Text(text) => Some(text),
                    _ => None,
                })
                .unwrap_or_else(|| "object".to_owned());
            let base = format!("{}.{}", entry.kind.word(), slug);
            let mut candidate = base.clone();
            let mut n = 2;
            while key_used(ctx, &candidate) {
                candidate = format!("{base}-{n}");
                n += 1;
            }
            candidate
        }
    }
}

/// `<prefix>.<slug>.<n>` with the least unused `n` from 1 (Reading 14).
fn numbered_key(ctx: &CompileCtx<'_>, prefix: &str, slug: Option<&str>) -> String {
    let slug = slug.unwrap_or("object");
    let mut n = 1_u64;
    loop {
        let candidate = format!("{prefix}.{slug}.{n}");
        if !key_used(ctx, &candidate) {
            return candidate;
        }
        n += 1;
    }
}

/// The slug of the document owning a nested object, from the file name
/// (`dialogue/talk.json` → `talk`).
fn owner_slug(entry: &IndexEntry) -> Option<String> {
    let stem = entry.path.as_str().rsplit('/').next()?;
    stem.strip_suffix(".json").map(str::to_owned)
}

/// Whether a locale key already appears in any locale document.
fn key_used(ctx: &CompileCtx<'_>, key: &str) -> bool {
    ctx.stage
        .campaign()
        .documents
        .values()
        .any(|document| match document {
            Document::Locale(locale) => locale.strings.contains_key(key),
            _ => false,
        })
}

/// Compiles `set` on a placement (B-O4): own fields, or an override entry.
fn placement_set(ctx: &CompileCtx<'_>, id: Ulid, set: &SetOp) -> Result<Vec<EditCommand>, OpError> {
    if first_token(&set.field) == Some("id") {
        return Err(protected(
            ctx,
            "ids never change",
            "create a new object instead",
        ));
    }
    if let Some(token) = first_token(&set.field) {
        if ["name", "tags", "slug", "_note", "transform", "prefab"].contains(&token) {
            return object_set(ctx, id, ObjectKind::Placement, &set.field, &set.value);
        }
    }
    let (facts, schema, prefab_word) = override_facts(ctx, id, &set.field)?;
    let converted = convert_value(
        ctx,
        schema,
        &facts.raw,
        &facts.keywords,
        &set.value,
        prefab_word,
        &set.field,
        "",
    )?;
    let bytes = canonical_json(&converted).expect("a converted value canonicalizes");
    let pointer = format!("/overrides/{}", schema::escape_token(&set.field));
    Ok(vec![EditCommand::SetValue {
        target: EditTarget::Object(id),
        pointer,
        value: bytes,
    }])
}

/// The `protected` refusal at the field member.
fn protected(ctx: &CompileCtx<'_>, message: &str, hint: &str) -> OpError {
    OpError::new(
        ctx.op,
        OpCode::Protected,
        format!("/ops/{}/field", ctx.op),
        message,
        hint,
    )
}

/// Resolves a placement's prefab and its override facts (B-O4), returning the
/// prefab schema, the field facts and the prefab's kind word.
fn override_facts<'a>(
    ctx: &'a CompileCtx<'_>,
    id: Ulid,
    field: &str,
) -> Result<(FieldFacts, &'a JsonValue, &'static str), OpError> {
    let placement = entry(ctx, id);
    let absolute = format!("{}/prefab", placement.pointer);
    let prefab = read_value(ctx, &placement.path, &absolute)
        .and_then(|value| match value {
            JsonValue::Text(text) => text.parse::<Ulid>().ok(),
            _ => None,
        })
        .ok_or_else(|| {
            OpError::new(
                ctx.op,
                OpCode::WrongRefKind,
                format!("/ops/{}/what", ctx.op),
                "the placement has no creature, item or prop prefab",
                format!("{} with a reference to creature, item or prop", ctx.op_name),
            )
        })?;
    let Some(prefab_entry) = ctx.stage.campaign().index.get(&prefab) else {
        return Err(OpError::new(
            ctx.op,
            OpCode::UnknownRef,
            format!("/ops/{}/what", ctx.op),
            format!("no object {prefab}"),
            "create the object first, or use an id that exists",
        ));
    };
    if !matches!(
        prefab_entry.kind,
        ObjectKind::Creature | ObjectKind::Item | ObjectKind::Prop
    ) {
        return Err(OpError::new(
            ctx.op,
            OpCode::WrongRefKind,
            format!("/ops/{}/what", ctx.op),
            format!(
                "{} is of kind {}; expected creature, item or prop",
                prefab,
                prefab_entry.kind.word()
            ),
            format!("{} with a reference to creature, item or prop", ctx.op_name),
        ));
    }
    let schema = schema::override_schema(ctx.schemas, prefab_entry.kind);
    let tokens = pointer_tokens(field).map_err(|_| bad_pointer(ctx, field))?;
    let facts = schema::walk_override(schema, &tokens).ok_or_else(|| {
        OpError::new(
            ctx.op,
            OpCode::UnknownField,
            format!("/ops/{}/field", ctx.op),
            format!("{field} is not a field a placement can override"),
            format!("{} with a field the prefab has", ctx.op_name),
        )
    })?;
    Ok((facts, schema, prefab_entry.kind.word()))
}

/// Compiles `remove` on a placement (B-O4).
fn placement_remove(
    ctx: &CompileCtx<'_>,
    id: Ulid,
    remove: &RemoveOp,
) -> Result<Vec<EditCommand>, OpError> {
    if first_token(&remove.field) == Some("id") {
        return Err(protected(
            ctx,
            "ids never change",
            "create a new object instead",
        ));
    }
    if let Some(token) = first_token(&remove.field) {
        if ["name", "tags", "slug", "_note", "transform", "prefab"].contains(&token) {
            let entry = entry(ctx, id);
            let facts = resolve_field(
                ctx,
                &entry.path,
                &entry.pointer,
                &remove.field,
                entry.kind.word(),
            )?;
            if let Some(value) = &remove.value {
                return remove_list_member(
                    ctx,
                    &entry.path,
                    &entry.pointer,
                    EditTarget::Object(id),
                    &remove.field,
                    &facts,
                    value,
                    entry.kind.word(),
                );
            }
            return remove_field(ctx, EditTarget::Object(id), &remove.field, &facts);
        }
    }
    let (_facts, _schema, _word) = override_facts(ctx, id, &remove.field)?;
    let placement = entry(ctx, id);
    let pointer = format!("/overrides/{}", schema::escape_token(&remove.field));
    let absolute = format!("{}{pointer}", placement.pointer);
    if read_value(ctx, &placement.path, &absolute).is_none() {
        let slug = read_value(ctx, &placement.path, &format!("{}/slug", placement.pointer))
            .and_then(|value| match value {
                JsonValue::Text(text) => Some(text),
                _ => None,
            })
            .unwrap_or_default();
        return Err(OpError::new(
            ctx.op,
            OpCode::BadValue,
            format!("/ops/{}/field", ctx.op),
            format!("placement {slug} has no override at {}", remove.field),
            format!("{} with an override the placement has", ctx.op_name),
        ));
    }
    Ok(vec![EditCommand::RemoveValue {
        target: EditTarget::Object(id),
        pointer,
    }])
}
