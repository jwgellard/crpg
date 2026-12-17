//! The `crpg.plan/1` codec (W1, W2): reads and writes plan documents through
//! `crpg_data::parse_json`, for the operations T103c ships (`set`, `add`,
//! `remove`, `text`), T103d's (`rename`, `delete`, `import`), T103e's
//! (`create`, `place`, `move`, `start`, `connect`) and T103f's (`on`).
#![allow(clippy::result_large_err)]

use std::collections::BTreeMap;

use crate::intent::{schema, OpCode, OpError};
use crate::{
    AddOp, ConnectOp, CreateOp, DeleteOp, ImportOp, MoveOp, OnOp, Op, PageCall, PageStep,
    PageTrigger, PlaceOp, Ref, RemoveOp, RenameOp, SetOp, StartOp, TextOp,
};
use crpg_data::JsonValue;

/// The plan document's schema tag (W1).
pub const PLAN_SCHEMA: &str = "crpg.plan/1";

/// The `bad_plan` hint (the one list-level hint that names a fix, not an op).
const BAD_PLAN_HINT: &str = "write {\"schema\": \"crpg.plan/1\", \"ops\": [...]}, one object per operation; write a number as digits with an optional fraction such as 1.5 or \"1.5\", with no exponent and no negative zero";

/// Builds a `bad_plan` error.
fn bad_plan(op: usize, pointer: &str, message: &str) -> OpError {
    OpError::new(op, OpCode::BadPlan, pointer, message, BAD_PLAN_HINT)
}

/// Builds an `unknown_op` error at `/ops/<op>/op`.
fn unknown_op(op: usize, word: &str) -> OpError {
    OpError::new(
        op,
        OpCode::UnknownOp,
        format!("/ops/{op}/op"),
        format!("unknown operation {word}"),
        "create, delete, rename, set, add, remove, text, place, move, start, connect, on and import are the operations",
    )
}

/// An `unknown_field` for an op member.
fn unknown_member(op: usize, member: &str, op_name: &str, known: &[&str]) -> OpError {
    OpError::new(
        op,
        OpCode::UnknownField,
        format!("/ops/{op}/{}", schema::escape_token(member)),
        format!("{op_name} has no member {member}"),
        format!("{op_name} with one of its members: {}", join(known)),
    )
}

/// A `bad_value` for a missing or ill-typed op member.
fn bad_member(op: usize, member: &str, message: &str, op_name: &str, expected: &str) -> OpError {
    OpError::new(
        op,
        OpCode::BadValue,
        format!("/ops/{op}/{}", schema::escape_token(member)),
        message,
        format!("{op_name} with {expected}"),
    )
}

/// Joins words `a`, `a or b`, `a, b or c`.
fn join(words: &[&str]) -> String {
    match words {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [first, second] => format!("{first} or {second}"),
        _ => {
            let (last, rest) = words.split_last().expect("non-empty");
            let mut out = rest.join(", ");
            out.push_str(" or ");
            out.push_str(last);
            out
        }
    }
}

/// Rejects any member not in `known`.
fn check_members(
    op: usize,
    map: &BTreeMap<String, JsonValue>,
    known: &[&str],
    op_name: &str,
) -> Result<(), OpError> {
    for key in map.keys() {
        if !known.contains(&key.as_str()) {
            return Err(unknown_member(op, key, op_name, known));
        }
    }
    Ok(())
}

/// The required `op` word of one op object.
fn op_word(op: usize, map: &BTreeMap<String, JsonValue>) -> Result<String, OpError> {
    match map.get("op") {
        Some(JsonValue::Text(text)) => Ok(text.clone()),
        _ => Err(bad_plan(
            op,
            &format!("/ops/{op}/op"),
            &format!("operation {op} has no op"),
        )),
    }
}

/// A required string member.
fn string_member(
    op: usize,
    map: &BTreeMap<String, JsonValue>,
    name: &str,
    required: bool,
    op_name: &str,
) -> Result<Option<String>, OpError> {
    match map.get(name) {
        None => {
            if required {
                Err(bad_member(
                    op,
                    name,
                    &format!("{op_name} needs {name}"),
                    op_name,
                    &format!("{name} as a string"),
                ))
            } else {
                Ok(None)
            }
        }
        Some(JsonValue::Text(text)) => Ok(Some(text.clone())),
        Some(_) => Err(bad_member(
            op,
            name,
            &format!("{name} must be a string"),
            op_name,
            &format!("{name} as a string"),
        )),
    }
}

/// A required `Ref` member (a string that `Ref::parse` accepts).
fn ref_member(
    op: usize,
    map: &BTreeMap<String, JsonValue>,
    name: &str,
    op_name: &str,
) -> Result<Ref, OpError> {
    match map.get(name) {
        Some(JsonValue::Text(text)) => Ref::parse(text).ok_or_else(|| {
            bad_member(
                op,
                name,
                "expected a reference: @name, <kind>:<slug> or an id",
                op_name,
                "a reference such as @name, <kind>:<slug> or an id",
            )
        }),
        _ => Err(bad_member(
            op,
            name,
            "expected a reference: @name, <kind>:<slug> or an id",
            op_name,
            "a reference such as @name, <kind>:<slug> or an id",
        )),
    }
}

/// A `JsonValue` member, every `Decimal` replaced by `Text` (B-P2).
fn value_member(
    op: usize,
    map: &BTreeMap<String, JsonValue>,
    name: &str,
    required: bool,
    op_name: &str,
) -> Result<Option<JsonValue>, OpError> {
    match map.get(name) {
        None => {
            if required {
                Err(bad_member(
                    op,
                    name,
                    &format!("{op_name} needs {name}"),
                    op_name,
                    &format!("{name} as a value"),
                ))
            } else {
                Ok(None)
            }
        }
        Some(value) => Ok(Some(decimals_as_text(value.clone()))),
    }
}

/// Replaces every nested `Decimal(t)` with `Text(t)`.
fn decimals_as_text(value: JsonValue) -> JsonValue {
    match value {
        JsonValue::Decimal(text) => JsonValue::Text(text),
        JsonValue::List(items) => {
            JsonValue::List(items.into_iter().map(decimals_as_text).collect())
        }
        JsonValue::Map(map) => JsonValue::Map(
            map.into_iter()
                .map(|(key, value)| (key, decimals_as_text(value)))
                .collect(),
        ),
        other => other,
    }
}

/// Reads a `crpg.plan/1` document through `crpg_data::parse_json` (W2).
pub fn parse_plan(bytes: &[u8]) -> Result<Vec<Op>, OpError> {
    let root = crpg_data::parse_json(bytes)
        .map_err(|error| bad_plan(0, "", &format!("invalid plan JSON: {error}")))?;
    let JsonValue::Map(mut map) = root else {
        return Err(bad_plan(0, "", "a plan is one JSON object"));
    };
    match map.remove("schema") {
        Some(JsonValue::Text(text)) if text == PLAN_SCHEMA => {}
        _ => return Err(bad_plan(0, "/schema", "expected schema crpg.plan/1")),
    }
    let ops = match map.remove("ops") {
        Some(JsonValue::List(ops)) => ops,
        _ => return Err(bad_plan(0, "/ops", "ops must be a list")),
    };
    if let Some((key, _)) = map.iter().next() {
        return Err(bad_plan(
            0,
            &format!("/{}", schema::escape_token(key)),
            &format!("a plan has no member {key}"),
        ));
    }

    ops.iter()
        .enumerate()
        .map(|(index, op_value)| parse_op(index, op_value))
        .collect()
}

/// Parses one op object.
fn parse_op(op: usize, value: &JsonValue) -> Result<Op, OpError> {
    let JsonValue::Map(map) = value else {
        return Err(bad_plan(
            op,
            &format!("/ops/{op}"),
            &format!("operation {op} is not an object"),
        ));
    };
    let word = op_word(op, map)?;
    match word.as_str() {
        "set" => parse_set(op, map),
        "add" => parse_add(op, map),
        "remove" => parse_remove(op, map),
        "text" => parse_text(op, map),
        "rename" => parse_rename(op, map),
        "delete" => parse_delete(op, map),
        "import" => parse_import(op, map),
        "create" => parse_create(op, map),
        "place" => parse_place(op, map),
        "move" => parse_move(op, map),
        "start" => parse_start(op, map),
        "connect" => parse_connect(op, map),
        "on" => parse_on(op, map),
        other => Err(unknown_op(op, other)),
    }
}

fn parse_set(op: usize, map: &BTreeMap<String, JsonValue>) -> Result<Op, OpError> {
    const KNOWN: [&str; 4] = ["op", "what", "field", "value"];
    check_members(op, map, &KNOWN, "set")?;
    let what = ref_member(op, map, "what", "set")?;
    let field = string_member(op, map, "field", true, "set")?.expect("required");
    let value = value_member(op, map, "value", true, "set")?.expect("required");
    Ok(Op::Set(SetOp { what, field, value }))
}

fn parse_add(op: usize, map: &BTreeMap<String, JsonValue>) -> Result<Op, OpError> {
    const KNOWN: [&str; 5] = ["op", "what", "field", "value", "index"];
    check_members(op, map, &KNOWN, "add")?;
    let what = ref_member(op, map, "what", "add")?;
    let field = string_member(op, map, "field", true, "add")?.expect("required");
    let value = value_member(op, map, "value", true, "add")?.expect("required");
    let index = match map.get("index") {
        None => None,
        Some(JsonValue::Integer(v)) if *v >= 0 => Some(*v as u64),
        Some(JsonValue::Unsigned(v)) => Some(*v),
        Some(_) => {
            return Err(bad_member(
                op,
                "index",
                "index must be a non-negative integer",
                "add",
                "index as a non-negative integer",
            ))
        }
    };
    Ok(Op::Add(AddOp {
        what,
        field,
        value,
        index,
    }))
}

fn parse_remove(op: usize, map: &BTreeMap<String, JsonValue>) -> Result<Op, OpError> {
    const KNOWN: [&str; 4] = ["op", "what", "field", "value"];
    check_members(op, map, &KNOWN, "remove")?;
    let what = ref_member(op, map, "what", "remove")?;
    let field = string_member(op, map, "field", true, "remove")?.expect("required");
    let value = value_member(op, map, "value", false, "remove")?;
    Ok(Op::Remove(RemoveOp { what, field, value }))
}

fn parse_text(op: usize, map: &BTreeMap<String, JsonValue>) -> Result<Op, OpError> {
    const KNOWN: [&str; 5] = ["op", "what", "field", "locale", "value"];
    check_members(op, map, &KNOWN, "text")?;
    let what = ref_member(op, map, "what", "text")?;
    let field = string_member(op, map, "field", false, "text")?;
    let locale = string_member(op, map, "locale", false, "text")?;
    let value = match map.get("value") {
        Some(JsonValue::Text(text)) => text.clone(),
        _ => {
            return Err(bad_member(
                op,
                "value",
                "text needs value",
                "text",
                "value as a string",
            ))
        }
    };
    Ok(Op::Text(TextOp {
        what,
        field,
        locale,
        value,
    }))
}

fn parse_rename(op: usize, map: &BTreeMap<String, JsonValue>) -> Result<Op, OpError> {
    const KNOWN: [&str; 4] = ["op", "what", "slug", "name"];
    check_members(op, map, &KNOWN, "rename")?;
    if !map.contains_key("what") {
        return Err(bad_member(
            op,
            "what",
            "rename needs what",
            "rename",
            "what as a reference",
        ));
    }
    let what = ref_member(op, map, "what", "rename")?;
    let slug = string_member(op, map, "slug", false, "rename")?;
    let name = string_member(op, map, "name", false, "rename")?;
    Ok(Op::Rename(RenameOp { what, slug, name }))
}

fn parse_delete(op: usize, map: &BTreeMap<String, JsonValue>) -> Result<Op, OpError> {
    const KNOWN: [&str; 4] = ["op", "what", "asset", "detach"];
    check_members(op, map, &KNOWN, "delete")?;
    let what = match map.get("what") {
        None => None,
        Some(_) => Some(ref_member(op, map, "what", "delete")?),
    };
    let asset = string_member(op, map, "asset", false, "delete")?;
    match (&what, &asset) {
        (None, None) => {
            return Err(bad_member(
                op,
                "what",
                "delete needs what or asset",
                "delete",
                "what or asset",
            ))
        }
        (Some(_), Some(_)) => {
            return Err(bad_member(
                op,
                "asset",
                "delete takes what or asset, not both",
                "delete",
                "what or asset",
            ))
        }
        _ => {}
    }
    let detach = match map.get("detach") {
        None => false,
        Some(JsonValue::Bool(flag)) => *flag,
        Some(_) => {
            return Err(bad_member(
                op,
                "detach",
                "detach must be true or false",
                "delete",
                "detach as true or false",
            ))
        }
    };
    Ok(Op::Delete(DeleteOp {
        what,
        asset,
        detach,
    }))
}

fn parse_import(op: usize, map: &BTreeMap<String, JsonValue>) -> Result<Op, OpError> {
    const KNOWN: [&str; 5] = ["op", "file", "as", "class", "digest"];
    check_members(op, map, &KNOWN, "import")?;
    let file = string_member(op, map, "file", true, "import")?.expect("required");
    let name = string_member(op, map, "as", true, "import")?.expect("required");
    let class = string_member(op, map, "class", true, "import")?.expect("required");
    let digest = match map.get("digest") {
        None => None,
        Some(JsonValue::Text(text)) => Some(text.parse::<crpg_data::Digest>().map_err(|_| {
            bad_member(
                op,
                "digest",
                "digest must be 64 lowercase hex digits",
                "import",
                "digest as 64 lowercase hex digits",
            )
        })?),
        Some(_) => {
            return Err(bad_member(
                op,
                "digest",
                "digest must be 64 lowercase hex digits",
                "import",
                "digest as 64 lowercase hex digits",
            ))
        }
    };
    Ok(Op::Import(ImportOp {
        file,
        name,
        class,
        digest,
    }))
}

/// A required `Ref` member: absent is `<op> needs <member>`.
fn required_ref(
    op: usize,
    map: &BTreeMap<String, JsonValue>,
    name: &str,
    op_name: &str,
) -> Result<Ref, OpError> {
    if !map.contains_key(name) {
        return Err(bad_member(
            op,
            name,
            &format!("{op_name} needs {name}"),
            op_name,
            &format!("{name} as a reference"),
        ));
    }
    ref_member(op, map, name, op_name)
}

/// An optional `Ref` member.
fn optional_ref(
    op: usize,
    map: &BTreeMap<String, JsonValue>,
    name: &str,
    op_name: &str,
) -> Result<Option<Ref>, OpError> {
    if map.contains_key(name) {
        ref_member(op, map, name, op_name).map(Some)
    } else {
        Ok(None)
    }
}

/// A boolean member, absent when not written.
fn bool_member(
    op: usize,
    map: &BTreeMap<String, JsonValue>,
    name: &str,
    op_name: &str,
) -> Result<Option<bool>, OpError> {
    match map.get(name) {
        None => Ok(None),
        Some(JsonValue::Bool(flag)) => Ok(Some(*flag)),
        Some(_) => Err(bad_member(
            op,
            name,
            &format!("{name} must be true or false"),
            op_name,
            &format!("{name} as true or false"),
        )),
    }
}

/// One decimal of a triple: an integer, a bare fraction or a string.
fn decimal_text(value: &JsonValue) -> Option<String> {
    match value {
        JsonValue::Integer(number) => Some(number.to_string()),
        JsonValue::Unsigned(number) => Some(number.to_string()),
        JsonValue::Decimal(text) | JsonValue::Text(text) => Some(text.clone()),
        _ => None,
    }
}

/// A decimal triple member: a 3-list of integers, bare fractions or strings.
fn triple_member(
    op: usize,
    map: &BTreeMap<String, JsonValue>,
    name: &str,
    required: bool,
    op_name: &str,
) -> Result<Option<[String; 3]>, OpError> {
    let Some(value) = map.get(name) else {
        return if required {
            Err(bad_member(
                op,
                name,
                &format!("{op_name} needs {name}"),
                op_name,
                &format!("{name} as three numbers"),
            ))
        } else {
            Ok(None)
        };
    };
    let triple = match value {
        JsonValue::List(items) if items.len() == 3 => items
            .iter()
            .map(decimal_text)
            .collect::<Option<Vec<String>>>()
            .and_then(|texts| <[String; 3]>::try_from(texts).ok()),
        _ => None,
    };
    triple.map(Some).ok_or_else(|| {
        bad_member(
            op,
            name,
            &format!("{name} must be three numbers"),
            op_name,
            &format!("{name} as three numbers"),
        )
    })
}

/// A list-of-strings member (empty when absent).
fn string_list_member(
    op: usize,
    map: &BTreeMap<String, JsonValue>,
    name: &str,
    op_name: &str,
) -> Result<Vec<String>, OpError> {
    let bad = || {
        bad_member(
            op,
            name,
            &format!("{name} must be a list of strings"),
            op_name,
            &format!("{name} as a list of strings"),
        )
    };
    match map.get(name) {
        None => Ok(Vec::new()),
        Some(JsonValue::List(items)) => items
            .iter()
            .map(|item| match item {
                JsonValue::Text(text) => Ok(text.clone()),
                _ => Err(bad()),
            })
            .collect(),
        Some(_) => Err(bad()),
    }
}

fn parse_create(op: usize, map: &BTreeMap<String, JsonValue>) -> Result<Op, OpError> {
    const KNOWN: [&str; 18] = [
        "op", "kind", "as", "slug", "name", "parent", "set", "rules", "from", "with", "speaker",
        "text", "after", "next", "style", "terminal", "type", "value",
    ];
    check_members(op, map, &KNOWN, "create")?;
    let kind = string_member(op, map, "kind", true, "create")?.expect("required");
    let handle = string_member(op, map, "as", false, "create")?;
    let slug = string_member(op, map, "slug", false, "create")?;
    let name = string_member(op, map, "name", false, "create")?;
    let parent = optional_ref(op, map, "parent", "create")?;
    let set = match map.get("set") {
        None => BTreeMap::new(),
        Some(JsonValue::Map(entries)) => entries
            .iter()
            .map(|(key, value)| (key.clone(), decimals_as_text(value.clone())))
            .collect(),
        Some(_) => {
            return Err(bad_member(
                op,
                "set",
                "set must be an object of pointers and values",
                "create",
                "set as an object of pointers and values",
            ))
        }
    };
    let rules = optional_ref(op, map, "rules", "create")?;
    let from = optional_ref(op, map, "from", "create")?;
    let with = match map.get("with") {
        None => Vec::new(),
        Some(JsonValue::List(items)) => items
            .iter()
            .map(|item| match item {
                JsonValue::Text(text) => Ref::parse(text),
                _ => None,
            })
            .collect::<Option<Vec<Ref>>>()
            .ok_or_else(|| {
                bad_member(
                    op,
                    "with",
                    "expected a reference: @name, <kind>:<slug> or an id",
                    "create",
                    "a list of references such as @name, <kind>:<slug> or an id",
                )
            })?,
        Some(_) => {
            return Err(bad_member(
                op,
                "with",
                "with must be a list of references",
                "create",
                "with as a list of references",
            ))
        }
    };
    let speaker = optional_ref(op, map, "speaker", "create")?;
    let text = string_member(op, map, "text", false, "create")?;
    let after = optional_ref(op, map, "after", "create")?;
    let next = optional_ref(op, map, "next", "create")?;
    let style = string_member(op, map, "style", false, "create")?;
    let terminal = bool_member(op, map, "terminal", "create")?;
    let value_type = string_member(op, map, "type", false, "create")?;
    let value = value_member(op, map, "value", false, "create")?;
    Ok(Op::Create(CreateOp {
        kind,
        handle,
        slug,
        name,
        parent,
        set,
        rules,
        from,
        with,
        speaker,
        text,
        after,
        next,
        style,
        terminal,
        value_type,
        value,
    }))
}

fn parse_place(op: usize, map: &BTreeMap<String, JsonValue>) -> Result<Op, OpError> {
    const KNOWN: [&str; 10] = [
        "op", "what", "area", "at", "rotation", "scale", "as", "slug", "name", "tags",
    ];
    check_members(op, map, &KNOWN, "place")?;
    let what = required_ref(op, map, "what", "place")?;
    let area = required_ref(op, map, "area", "place")?;
    let at = triple_member(op, map, "at", true, "place")?.expect("required");
    let rotation = triple_member(op, map, "rotation", false, "place")?;
    let scale = triple_member(op, map, "scale", false, "place")?;
    let handle = string_member(op, map, "as", false, "place")?;
    let slug = string_member(op, map, "slug", false, "place")?;
    let name = string_member(op, map, "name", false, "place")?;
    let tags = string_list_member(op, map, "tags", "place")?;
    Ok(Op::Place(PlaceOp {
        what,
        area,
        at,
        rotation,
        scale,
        handle,
        slug,
        name,
        tags,
    }))
}

fn parse_move(op: usize, map: &BTreeMap<String, JsonValue>) -> Result<Op, OpError> {
    const KNOWN: [&str; 5] = ["op", "what", "at", "rotation", "scale"];
    check_members(op, map, &KNOWN, "move")?;
    let what = required_ref(op, map, "what", "move")?;
    let at = triple_member(op, map, "at", false, "move")?;
    let rotation = triple_member(op, map, "rotation", false, "move")?;
    let scale = triple_member(op, map, "scale", false, "move")?;
    Ok(Op::Move(MoveOp {
        what,
        at,
        rotation,
        scale,
    }))
}

fn parse_start(op: usize, map: &BTreeMap<String, JsonValue>) -> Result<Op, OpError> {
    const KNOWN: [&str; 2] = ["op", "what"];
    check_members(op, map, &KNOWN, "start")?;
    let what = required_ref(op, map, "what", "start")?;
    Ok(Op::Start(StartOp { what }))
}

fn parse_connect(op: usize, map: &BTreeMap<String, JsonValue>) -> Result<Op, OpError> {
    const KNOWN: [&str; 3] = ["op", "from", "to"];
    check_members(op, map, &KNOWN, "connect")?;
    let from = required_ref(op, map, "from", "connect")?;
    let to = required_ref(op, map, "to", "connect")?;
    Ok(Op::Connect(ConnectOp { from, to }))
}

/// The `on` members of the `when` object, in W1's order.
const WHEN_MEMBERS: [&str; 6] = ["trigger", "subject", "tag", "any", "quest", "state"];

/// A `bad_value` at an arbitrary plan pointer.
fn bad_at(op: usize, pointer: String, message: &str, op_name: &str, expected: &str) -> OpError {
    OpError::new(
        op,
        OpCode::BadValue,
        pointer,
        message,
        format!("{op_name} with {expected}"),
    )
}

/// An `unknown_field` at an arbitrary plan pointer.
fn unknown_at(op: usize, pointer: String, key: &str, known: &[&str]) -> OpError {
    OpError::new(
        op,
        OpCode::UnknownField,
        pointer,
        format!("on has no member {key}"),
        format!("on with one of its members: {}", join(known)),
    )
}

/// An optional `Ref` entry of a nested object, at `base/<name>`.
fn ref_at(
    op: usize,
    base: &str,
    map: &BTreeMap<String, JsonValue>,
    name: &str,
) -> Result<Option<Ref>, OpError> {
    match map.get(name) {
        None => Ok(None),
        Some(JsonValue::Text(text)) => Ref::parse(text).map(Some).ok_or_else(|| {
            bad_at(
                op,
                format!("{base}/{name}"),
                "expected a reference: @name, <kind>:<slug> or an id",
                "on",
                "a reference such as @name, <kind>:<slug> or an id",
            )
        }),
        Some(_) => Err(bad_at(
            op,
            format!("{base}/{name}"),
            "expected a reference: @name, <kind>:<slug> or an id",
            "on",
            "a reference such as @name, <kind>:<slug> or an id",
        )),
    }
}

/// The `when` object of an `on` (W1).
fn parse_when(op: usize, value: Option<&JsonValue>) -> Result<PageTrigger, OpError> {
    let base = format!("/ops/{op}/when");
    let Some(value) = value else {
        return Err(bad_at(
            op,
            base,
            "on needs when",
            "on",
            "when as an object with a trigger",
        ));
    };
    let JsonValue::Map(map) = value else {
        return Err(bad_at(
            op,
            base,
            "when must be an object",
            "on",
            "when as an object with a trigger",
        ));
    };
    for key in map.keys() {
        if !WHEN_MEMBERS.contains(&key.as_str()) {
            return Err(unknown_at(
                op,
                format!("{base}/{}", schema::escape_token(key)),
                key,
                &WHEN_MEMBERS,
            ));
        }
    }
    let trigger = match map.get("trigger") {
        Some(JsonValue::Text(text)) => text.clone(),
        None => {
            return Err(bad_at(
                op,
                format!("{base}/trigger"),
                "on needs trigger",
                "on",
                "trigger as a string",
            ))
        }
        Some(_) => {
            return Err(bad_at(
                op,
                format!("{base}/trigger"),
                "trigger must be a string",
                "on",
                "trigger as a string",
            ))
        }
    };
    let subject = ref_at(op, &base, map, "subject")?;
    let tag = match map.get("tag") {
        None => None,
        Some(JsonValue::Text(text)) => Some(text.clone()),
        Some(_) => {
            return Err(bad_at(
                op,
                format!("{base}/tag"),
                "tag must be a string",
                "on",
                "tag as a string",
            ))
        }
    };
    let any = match map.get("any") {
        None => false,
        Some(JsonValue::Bool(flag)) => *flag,
        Some(_) => {
            return Err(bad_at(
                op,
                format!("{base}/any"),
                "any must be true or false",
                "on",
                "any as true or false",
            ))
        }
    };
    let quest = ref_at(op, &base, map, "quest")?;
    let state = ref_at(op, &base, map, "state")?;
    Ok(PageTrigger {
        trigger,
        subject,
        tag,
        any,
        quest,
        state,
    })
}

/// One call object of `if` or `do`: `{"call": <id>, <param>: <value>, …}`.
fn parse_call(
    op: usize,
    base: &str,
    map: &BTreeMap<String, JsonValue>,
) -> Result<PageCall, OpError> {
    let call = match map.get("call") {
        Some(JsonValue::Text(text)) => text.clone(),
        None => {
            return Err(bad_at(
                op,
                format!("{base}/call"),
                "on needs call",
                "on",
                "call as an action id",
            ))
        }
        Some(_) => {
            return Err(bad_at(
                op,
                format!("{base}/call"),
                "call must be a string",
                "on",
                "call as an action id",
            ))
        }
    };
    let args = map
        .iter()
        .filter(|(key, _)| key.as_str() != "call")
        .map(|(key, value)| (key.clone(), decimals_as_text(value.clone())))
        .collect();
    Ok(PageCall { call, args })
}

/// The `if` list: call objects.
fn parse_checks(op: usize, value: Option<&JsonValue>) -> Result<Vec<PageCall>, OpError> {
    let base = format!("/ops/{op}/if");
    match value {
        None => Ok(Vec::new()),
        Some(JsonValue::List(items)) => items
            .iter()
            .enumerate()
            .map(|(index, item)| match item {
                JsonValue::Map(map) => parse_call(op, &format!("{base}/{index}"), map),
                _ => Err(bad_at(
                    op,
                    format!("{base}/{index}"),
                    "a call is an object with a call member",
                    "on",
                    "each if entry as an object with a call member",
                )),
            })
            .collect(),
        Some(_) => Err(bad_at(
            op,
            base,
            "if must be a list of calls",
            "on",
            "if as a list of calls",
        )),
    }
}

/// The `do` list: call objects and `{"wait": <n>}`.
fn parse_steps(op: usize, value: Option<&JsonValue>) -> Result<Vec<PageStep>, OpError> {
    let base = format!("/ops/{op}/do");
    let items = match value {
        Some(JsonValue::List(items)) => items,
        None => {
            return Err(bad_at(
                op,
                base,
                "on needs do",
                "on",
                "do as a list of calls and waits",
            ))
        }
        Some(_) => {
            return Err(bad_at(
                op,
                base,
                "do must be a list of calls and waits",
                "on",
                "do as a list of calls and waits",
            ))
        }
    };
    items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            let at = format!("{base}/{index}");
            let JsonValue::Map(map) = item else {
                return Err(bad_at(
                    op,
                    at,
                    "a step is an object with a call or wait member",
                    "on",
                    "each do entry as a call or a wait",
                ));
            };
            if map.contains_key("call") || !map.contains_key("wait") {
                return parse_call(op, &at, map).map(PageStep::Call);
            }
            if let Some(key) = map.keys().find(|key| key.as_str() != "wait") {
                return Err(unknown_at(
                    op,
                    format!("{at}/{}", schema::escape_token(key)),
                    key,
                    &["wait"],
                ));
            }
            match map.get("wait") {
                Some(JsonValue::Integer(ticks)) if *ticks >= 0 => Ok(PageStep::Wait(*ticks as u64)),
                Some(JsonValue::Unsigned(ticks)) => Ok(PageStep::Wait(*ticks)),
                _ => Err(bad_at(
                    op,
                    format!("{at}/wait"),
                    "wait must be a non-negative integer",
                    "on",
                    "wait as a non-negative integer",
                )),
            }
        })
        .collect()
}

fn parse_on(op: usize, map: &BTreeMap<String, JsonValue>) -> Result<Op, OpError> {
    const KNOWN: [&str; 8] = ["op", "as", "slug", "name", "area", "when", "if", "do"];
    check_members(op, map, &KNOWN, "on")?;
    let handle = string_member(op, map, "as", false, "on")?;
    let slug = string_member(op, map, "slug", false, "on")?;
    let name = string_member(op, map, "name", false, "on")?;
    let area = optional_ref(op, map, "area", "on")?;
    let when = parse_when(op, map.get("when"))?;
    let checks = parse_checks(op, map.get("if"))?;
    let steps = parse_steps(op, map.get("do"))?;
    Ok(Op::On(OnOp {
        handle,
        slug,
        name,
        area,
        when,
        checks,
        steps,
    }))
}

/// Canonical plan bytes for `ops` (B-P3); `parse_plan` of them gives `ops` back.
pub fn write_plan(ops: &[Op]) -> Result<Vec<u8>, crpg_data::DataError> {
    let mut list = Vec::new();
    for op in ops {
        list.push(write_op(op)?);
    }
    let map = JsonValue::Map(BTreeMap::from([
        ("ops".to_owned(), JsonValue::List(list)),
        ("schema".to_owned(), JsonValue::Text(PLAN_SCHEMA.to_owned())),
    ]));
    crpg_data::canonical_json(&map)
}

/// Serializes one op as a plan object with only its present members.
fn write_op(op: &Op) -> Result<JsonValue, crpg_data::DataError> {
    let map = match op {
        Op::Set(set) => {
            let mut map = BTreeMap::new();
            map.insert("op".to_owned(), JsonValue::Text("set".to_owned()));
            map.insert("what".to_owned(), JsonValue::Text(set.what.to_string()));
            map.insert("field".to_owned(), JsonValue::Text(set.field.clone()));
            map.insert("value".to_owned(), set.value.clone());
            map
        }
        Op::Add(add) => {
            let mut map = BTreeMap::new();
            map.insert("op".to_owned(), JsonValue::Text("add".to_owned()));
            map.insert("what".to_owned(), JsonValue::Text(add.what.to_string()));
            map.insert("field".to_owned(), JsonValue::Text(add.field.clone()));
            map.insert("value".to_owned(), add.value.clone());
            if let Some(index) = add.index {
                map.insert("index".to_owned(), JsonValue::Unsigned(index));
            }
            map
        }
        Op::Remove(remove) => {
            let mut map = BTreeMap::new();
            map.insert("op".to_owned(), JsonValue::Text("remove".to_owned()));
            map.insert("what".to_owned(), JsonValue::Text(remove.what.to_string()));
            map.insert("field".to_owned(), JsonValue::Text(remove.field.clone()));
            if let Some(value) = &remove.value {
                map.insert("value".to_owned(), value.clone());
            }
            map
        }
        Op::Text(text) => {
            let mut map = BTreeMap::new();
            map.insert("op".to_owned(), JsonValue::Text("text".to_owned()));
            map.insert("what".to_owned(), JsonValue::Text(text.what.to_string()));
            if let Some(field) = &text.field {
                map.insert("field".to_owned(), JsonValue::Text(field.clone()));
            }
            if let Some(locale) = &text.locale {
                map.insert("locale".to_owned(), JsonValue::Text(locale.clone()));
            }
            map.insert("value".to_owned(), JsonValue::Text(text.value.clone()));
            map
        }
        Op::Rename(rename) => {
            let mut map = BTreeMap::new();
            map.insert("op".to_owned(), JsonValue::Text("rename".to_owned()));
            map.insert("what".to_owned(), JsonValue::Text(rename.what.to_string()));
            if let Some(slug) = &rename.slug {
                map.insert("slug".to_owned(), JsonValue::Text(slug.clone()));
            }
            if let Some(name) = &rename.name {
                map.insert("name".to_owned(), JsonValue::Text(name.clone()));
            }
            map
        }
        Op::Delete(delete) => {
            let mut map = BTreeMap::new();
            map.insert("op".to_owned(), JsonValue::Text("delete".to_owned()));
            if let Some(what) = &delete.what {
                map.insert("what".to_owned(), JsonValue::Text(what.to_string()));
            }
            if let Some(asset) = &delete.asset {
                map.insert("asset".to_owned(), JsonValue::Text(asset.clone()));
            }
            if delete.detach {
                map.insert("detach".to_owned(), JsonValue::Bool(true));
            }
            map
        }
        Op::Import(import) => {
            let mut map = BTreeMap::new();
            map.insert("op".to_owned(), JsonValue::Text("import".to_owned()));
            map.insert("file".to_owned(), JsonValue::Text(import.file.clone()));
            map.insert("as".to_owned(), JsonValue::Text(import.name.clone()));
            map.insert("class".to_owned(), JsonValue::Text(import.class.clone()));
            if let Some(digest) = import.digest {
                map.insert("digest".to_owned(), JsonValue::Text(digest.to_string()));
            }
            map
        }
        Op::Create(create) => {
            let mut map = BTreeMap::new();
            map.insert("op".to_owned(), text("create"));
            map.insert("kind".to_owned(), text(&create.kind));
            put_text(&mut map, "as", &create.handle);
            put_text(&mut map, "slug", &create.slug);
            put_text(&mut map, "name", &create.name);
            put_ref(&mut map, "parent", &create.parent);
            if !create.set.is_empty() {
                map.insert("set".to_owned(), JsonValue::Map(create.set.clone()));
            }
            put_ref(&mut map, "rules", &create.rules);
            put_ref(&mut map, "from", &create.from);
            if !create.with.is_empty() {
                let refs = create.with.iter().map(|r| text(&r.to_string())).collect();
                map.insert("with".to_owned(), JsonValue::List(refs));
            }
            put_ref(&mut map, "speaker", &create.speaker);
            put_text(&mut map, "text", &create.text);
            put_ref(&mut map, "after", &create.after);
            put_ref(&mut map, "next", &create.next);
            put_text(&mut map, "style", &create.style);
            if let Some(terminal) = create.terminal {
                map.insert("terminal".to_owned(), JsonValue::Bool(terminal));
            }
            put_text(&mut map, "type", &create.value_type);
            if let Some(value) = &create.value {
                map.insert("value".to_owned(), value.clone());
            }
            map
        }
        Op::Place(place) => {
            let mut map = BTreeMap::new();
            map.insert("op".to_owned(), text("place"));
            map.insert("what".to_owned(), text(&place.what.to_string()));
            map.insert("area".to_owned(), text(&place.area.to_string()));
            map.insert("at".to_owned(), triple_json(&place.at));
            put_triple(&mut map, "rotation", &place.rotation);
            put_triple(&mut map, "scale", &place.scale);
            put_text(&mut map, "as", &place.handle);
            put_text(&mut map, "slug", &place.slug);
            put_text(&mut map, "name", &place.name);
            if !place.tags.is_empty() {
                let tags = place.tags.iter().map(|tag| text(tag)).collect();
                map.insert("tags".to_owned(), JsonValue::List(tags));
            }
            map
        }
        Op::Move(move_op) => {
            let mut map = BTreeMap::new();
            map.insert("op".to_owned(), text("move"));
            map.insert("what".to_owned(), text(&move_op.what.to_string()));
            put_triple(&mut map, "at", &move_op.at);
            put_triple(&mut map, "rotation", &move_op.rotation);
            put_triple(&mut map, "scale", &move_op.scale);
            map
        }
        Op::Start(start) => {
            let mut map = BTreeMap::new();
            map.insert("op".to_owned(), text("start"));
            map.insert("what".to_owned(), text(&start.what.to_string()));
            map
        }
        Op::Connect(connect) => {
            let mut map = BTreeMap::new();
            map.insert("op".to_owned(), text("connect"));
            map.insert("from".to_owned(), text(&connect.from.to_string()));
            map.insert("to".to_owned(), text(&connect.to.to_string()));
            map
        }
        Op::On(on) => {
            let mut map = BTreeMap::new();
            map.insert("op".to_owned(), text("on"));
            put_text(&mut map, "as", &on.handle);
            put_text(&mut map, "slug", &on.slug);
            put_text(&mut map, "name", &on.name);
            put_ref(&mut map, "area", &on.area);
            let mut when = BTreeMap::new();
            when.insert("trigger".to_owned(), text(&on.when.trigger));
            put_ref(&mut when, "subject", &on.when.subject);
            put_text(&mut when, "tag", &on.when.tag);
            if on.when.any {
                when.insert("any".to_owned(), JsonValue::Bool(true));
            }
            put_ref(&mut when, "quest", &on.when.quest);
            put_ref(&mut when, "state", &on.when.state);
            map.insert("when".to_owned(), JsonValue::Map(when));
            if !on.checks.is_empty() {
                let checks = on
                    .checks
                    .iter()
                    .map(call_json)
                    .collect::<Result<Vec<_>, _>>()?;
                map.insert("if".to_owned(), JsonValue::List(checks));
            }
            let steps = on
                .steps
                .iter()
                .map(|step| match step {
                    PageStep::Call(call) => call_json(call),
                    PageStep::Wait(ticks) => Ok(JsonValue::Map(BTreeMap::from([(
                        "wait".to_owned(),
                        JsonValue::Unsigned(*ticks),
                    )]))),
                })
                .collect::<Result<Vec<_>, _>>()?;
            map.insert("do".to_owned(), JsonValue::List(steps));
            map
        }
    };
    Ok(JsonValue::Map(map))
}

/// One call object: `call` and the arguments by parameter name. An argument
/// named `call` would overwrite the call id, so it cannot be written.
fn call_json(call: &PageCall) -> Result<JsonValue, crpg_data::DataError> {
    if call.args.contains_key("call") {
        return Err(crpg_data::DataError::Malformed {
            path: None,
            message: "an argument named call cannot be written to a plan".to_owned(),
        });
    }
    let mut map = call.args.clone();
    map.insert("call".to_owned(), text(&call.call));
    Ok(JsonValue::Map(map))
}

/// A JSON string.
fn text(value: &str) -> JsonValue {
    JsonValue::Text(value.to_owned())
}

/// Writes an optional string member when present.
fn put_text(map: &mut BTreeMap<String, JsonValue>, name: &str, value: &Option<String>) {
    if let Some(value) = value {
        map.insert(name.to_owned(), text(value));
    }
}

/// Writes an optional reference member when present.
fn put_ref(map: &mut BTreeMap<String, JsonValue>, name: &str, value: &Option<Ref>) {
    if let Some(value) = value {
        map.insert(name.to_owned(), text(&value.to_string()));
    }
}

/// A decimal triple: each member an integer when it is the canonical text of
/// an `i64`, else the quoted string (B-P3).
fn triple_json(values: &[String; 3]) -> JsonValue {
    JsonValue::List(
        values
            .iter()
            .map(|value| match value.parse::<i64>() {
                Ok(number) if number.to_string() == *value => JsonValue::Integer(number),
                _ => text(value),
            })
            .collect(),
    )
}

/// Writes an optional decimal triple when present.
fn put_triple(map: &mut BTreeMap<String, JsonValue>, name: &str, value: &Option<[String; 3]>) {
    if let Some(values) = value {
        map.insert(name.to_owned(), triple_json(values));
    }
}
