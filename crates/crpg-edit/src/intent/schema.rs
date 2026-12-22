//! Schema facts (B-S1): field typing and value conversion read from the
//! generated JSON schemas, never from a hand-written field table.

use std::collections::BTreeMap;

use crate::intent::{CompileCtx, OpError};
use crpg_data::{Document, JsonValue, ObjectKind};

/// The generated schemas, parsed once per `compile`.
pub(crate) struct Schemas {
    map: BTreeMap<String, JsonValue>,
}

impl Schemas {
    /// Parses every generated schema into `JsonValue`.
    pub(crate) fn load() -> Self {
        let bytes = crpg_data::generated_schemas().expect("generated schemas parse");
        let map = bytes
            .into_iter()
            .map(|(name, bytes)| {
                let value = crpg_data::parse_json(&bytes)
                    .unwrap_or_else(|e| panic!("schema {name} fails to parse: {e}"));
                (name, value)
            })
            .collect();
        Schemas { map }
    }

    /// The parsed schema by filename.
    pub(crate) fn get(&self, name: &str) -> Option<&JsonValue> {
        self.map.get(name)
    }
}

/// The `<tag family without "crpg.">.schema.json` filename for a document.
pub(crate) fn schema_file_for(document: &Document) -> &'static str {
    match document {
        Document::Campaign(_) => "campaign.schema.json",
        Document::World(_) => "world.schema.json",
        Document::Area(_) => "area.schema.json",
        Document::Creature(_) => "creature.schema.json",
        Document::Item(_) => "item.schema.json",
        Document::Prop(_) => "prop.schema.json",
        Document::Dialogue(_) => "dialogue.schema.json",
        Document::Quest(_) => "quest.schema.json",
        Document::Faction(_) => "faction.schema.json",
        Document::Graph(_) => "graph.schema.json",
        Document::Ruleset(_) => "ruleset.schema.json",
        Document::Ability(_) => "ability.schema.json",
        Document::OutcomeTable(_) => "outcome-table.schema.json",
        Document::Encounter(_) => "encounter.schema.json",
        Document::Effect(_) => "effect.schema.json",
        Document::Placements(_) => "placements.schema.json",
        Document::Triggers(_) => "triggers.schema.json",
        Document::Locale(_) => "locale.schema.json",
        Document::Variables(_) => "variables.schema.json",
        Document::CampaignLock(_) => "campaign-lock.schema.json",
        Document::AssetsLock(_) => "assets-lock.schema.json",
        Document::Ui(_) => "ui.schema.json",
        Document::Actions(_) => "actions.schema.json",
    }
}

/// The schema filename for a placement's own fields, keyed by prefab kind.
fn prefab_schema_file(kind: ObjectKind) -> &'static str {
    match kind {
        ObjectKind::Creature => "creature.schema.json",
        ObjectKind::Item => "item.schema.json",
        ObjectKind::Prop => "prop.schema.json",
        _ => unreachable!("prefab kind is creature, item or prop"),
    }
}

/// The x- keywords carried by a schema node.
#[derive(Debug, Clone, Default)]
pub(crate) struct Keywords {
    /// `x-fixed-point`: the leaf is an author decimal.
    pub fixed_point: bool,
    /// `x-locale-key`: the leaf is a locale key.
    pub locale_key: bool,
    /// `x-ref-kinds`: allowed reference kinds, in schema order.
    pub ref_kinds: Option<Vec<String>>,
}

/// How a field address stops: at a member, a map entry or a list member.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FieldKind {
    /// A `properties[t]` member.
    Member,
    /// An `additionalProperties` entry of a map.
    MapEntry,
    /// An `items` entry of an array.
    ListMember,
}

/// Everything the field walk learned about a resolved field.
#[derive(Debug, Clone)]
pub(crate) struct FieldFacts {
    /// The resolved schema node at the final position (past `$ref` and the
    /// stored value's `oneOf` branch), for `array_items` and nullability.
    pub node: JsonValue,
    /// The final child before resolution, for [`convert_value`] to re-resolve
    /// against the value being written (B-S4: a written value uses its own
    /// consts to pick a `oneOf` branch, which may differ from the stored one).
    pub raw: JsonValue,
    /// How the last token addressed it.
    pub kind: FieldKind,
    /// Whether the member is in its object's `required` list.
    pub required: bool,
    /// Whether the position is nullable (`anyOf` null, or `["string","null"]`).
    pub nullable: bool,
    /// The x- keywords in force at the position.
    pub keywords: Keywords,
}

/// What the walk knew when a token had no field.
#[derive(Debug, Clone)]
pub(crate) struct NoFieldInfo {
    /// The absolute pointer prefix of the object where the walk stopped.
    pub stop_pointer: String,
    /// Its member names, `id` and `schema` excluded, in lexical order.
    pub members: Vec<String>,
    /// The token that had no field.
    pub failing: String,
}

/// `JsonValue::Map` members, or `None`.
fn as_map(value: &JsonValue) -> Option<&BTreeMap<String, JsonValue>> {
    match value {
        JsonValue::Map(map) => Some(map),
        _ => None,
    }
}

/// `JsonValue::List` items, or `None`.
fn as_list(value: &JsonValue) -> Option<&Vec<JsonValue>> {
    match value {
        JsonValue::List(list) => Some(list),
        _ => None,
    }
}

/// A string (`Text` or `Decimal`) value, or `None`.
fn as_text(value: &JsonValue) -> Option<&str> {
    match value {
        JsonValue::Text(text) | JsonValue::Decimal(text) => Some(text),
        _ => None,
    }
}

/// Whether a schema node is exactly `{"type": "null"}`.
fn is_null_type(value: &JsonValue) -> bool {
    let Some(map) = as_map(value) else {
        return false;
    };
    map.len() == 1 && map.get("type").and_then(as_text) == Some("null")
}

/// Resolves one step of `$ref` (`#/$defs/<name>`), then follows `anyOf` and
/// `oneOf`, reporting nullability. `root` supplies `$defs`. At a `oneOf` the
/// branch whose `const` members all equal `value`'s is chosen (B-S1); with no
/// value, the first branch.
fn resolve<'a>(
    root: &'a JsonValue,
    node: &'a JsonValue,
    value: Option<&JsonValue>,
) -> (&'a JsonValue, bool) {
    let mut nullable = false;
    let mut current = node;
    while let Some(map) = as_map(current) {
        if let Some(reference) = map.get("$ref").and_then(as_text) {
            current = deref(root, reference).unwrap_or(current);
            continue;
        }
        if let Some(any_of) = map.get("anyOf").and_then(as_list) {
            nullable = true;
            current = any_of
                .iter()
                .find(|branch| !is_null_type(branch))
                .unwrap_or(current);
            continue;
        }
        if let Some(one_of) = map.get("oneOf").and_then(as_list) {
            current = select_one_of(one_of, value).unwrap_or(current);
            continue;
        }
        if let Some(types) = map.get("type").and_then(as_list) {
            if types.iter().any(|t| as_text(t) == Some("null")) {
                nullable = true;
            }
        }
        break;
    }
    (current, nullable)
}

/// Selects the `oneOf` branch whose `const` members all equal `value`'s
/// (B-S1), falling back to the first branch when no branch matches or there
/// is no value.
fn select_one_of<'a>(
    branches: &'a [JsonValue],
    value: Option<&JsonValue>,
) -> Option<&'a JsonValue> {
    let value = value?;
    for branch in branches {
        if branch_matches(branch, value) {
            return Some(branch);
        }
    }
    branches.first()
}

/// Whether a `oneOf` branch's `const` members all equal `value`'s. A branch
/// that is itself a `const` (a `ValueType`/`VariableScope` spelling) matches
/// an equal value; otherwise every `properties` member carrying a `const`
/// must equal the value's member (discriminators `kind`, `type`, `schema`).
fn branch_matches(branch: &JsonValue, value: &JsonValue) -> bool {
    let Some(map) = as_map(branch) else {
        return false;
    };
    if let Some(const_value) = map.get("const") {
        return value == const_value;
    }
    let Some(properties) = map.get("properties").and_then(as_map) else {
        return false;
    };
    let JsonValue::Map(value_map) = value else {
        return false;
    };
    let mut has_const = false;
    for (name, property) in properties {
        if let Some(property) = as_map(property) {
            if let Some(const_value) = property.get("const") {
                has_const = true;
                if value_map.get(name) != Some(const_value) {
                    return false;
                }
            }
        }
    }
    has_const
}

/// Follows a `#/$defs/<name>` reference to the definition in `root`.
fn deref<'a>(root: &'a JsonValue, reference: &str) -> Option<&'a JsonValue> {
    let name = reference.strip_prefix("#/$defs/")?;
    as_map(as_map(root)?.get("$defs")?)?.get(name)
}

/// The `properties` map and the map-entry schema of an object node (both
/// already resolved). `additionalProperties: false` or absent is not a map.
fn object_shape(value: &JsonValue) -> (Option<&BTreeMap<String, JsonValue>>, Option<&JsonValue>) {
    let Some(map) = as_map(value) else {
        return (None, None);
    };
    let additional = match map.get("additionalProperties") {
        Some(JsonValue::Map(_)) => map.get("additionalProperties"),
        _ => None,
    };
    (map.get("properties").and_then(as_map), additional)
}

/// The `items` schema of an array node, if it is one.
pub(crate) fn array_items(value: &JsonValue) -> Option<&JsonValue> {
    as_map(value)?.get("items")
}

/// Reads the x- keywords directly carried by a schema node.
pub(crate) fn keywords_of(node: &JsonValue) -> Keywords {
    let Some(map) = as_map(node) else {
        return Keywords::default();
    };
    let fixed_point = map.get("x-fixed-point").and_then(as_bool) == Some(true);
    let locale_key = map.get("x-locale-key").and_then(as_bool) == Some(true);
    let ref_kinds = map.get("x-ref-kinds").and_then(as_list).map(|kinds| {
        kinds
            .iter()
            .filter_map(as_text)
            .map(str::to_owned)
            .collect::<Vec<String>>()
    });
    Keywords {
        fixed_point,
        locale_key,
        ref_kinds,
    }
}

/// Whether a token is a valid array index (`0`, `1`.., or `-`).
fn valid_index(token: &str) -> bool {
    token == "-"
        || token
            .bytes()
            .next()
            .is_some_and(|first| first == b'0' || (b'1'..=b'9').contains(&first))
}

/// The member names of an object schema, `id` and `schema` excluded, lexical.
fn member_names(node: &JsonValue) -> Vec<String> {
    let (properties, _) = object_shape(node);
    let Some(properties) = properties else {
        return Vec::new();
    };
    let mut names: Vec<String> = properties
        .keys()
        .filter(|name| *name != "id" && *name != "schema")
        .cloned()
        .collect();
    names.sort();
    names
}

/// Enters the document envelope: the root `oneOf` branch (always the single
/// document branch), or the root itself for an embedded root schema.
fn enter_envelope(root: &JsonValue) -> &JsonValue {
    if let Some(one_of) = as_map(root).and_then(|m| m.get("oneOf")).and_then(as_list) {
        one_of.first().unwrap_or(root)
    } else {
        root
    }
}

/// Walks an absolute pointer (its RFC 6901 tokens) from a document schema,
/// returning the field facts or the no-field information. `root_value` is the
/// document's parsed root value, tracked alongside the schema so a `oneOf` is
/// resolved against the stored value (B-S1).
pub(crate) fn walk_field(
    schema: &JsonValue,
    tokens: &[String],
    root_value: Option<&JsonValue>,
) -> Result<FieldFacts, NoFieldInfo> {
    let root = schema;
    let mut node = enter_envelope(root).to_owned();
    let mut value = root_value;
    let mut kw = keywords_of(&node);
    let mut required = false;
    let mut nullable = false;
    let mut kind = FieldKind::Member;
    let mut pointer = String::new();

    for token in tokens {
        // Resolve the current node (follow $ref/anyOf/oneOf) before descending.
        let (resolved, null) = resolve(root, &node, value);
        node = resolved.to_owned();
        nullable |= null;

        let Some(map) = as_map(&node) else {
            return Err(NoFieldInfo {
                stop_pointer: pointer.clone(),
                members: Vec::new(),
                failing: token.clone(),
            });
        };

        // Object position: a named member, or a map entry.
        let (properties, additional) = object_shape(&node);
        if let Some(properties) = properties {
            if let Some(child) = properties.get(token) {
                pointer.push('/');
                pointer.push_str(token);
                kw = keywords_of(child);
                required = map
                    .get("required")
                    .and_then(as_list)
                    .is_some_and(|list| list.iter().any(|name| as_text(name) == Some(token)));
                value = descend_value(value, token);
                node = child.to_owned();
                kind = FieldKind::Member;
                continue;
            }
            if let Some(additional) = additional {
                pointer.push('/');
                pointer.push_str(token);
                value = descend_value(value, token);
                node = additional.to_owned();
                kind = FieldKind::MapEntry;
                continue;
            }
            return Err(NoFieldInfo {
                stop_pointer: pointer.clone(),
                members: member_names(&node),
                failing: token.clone(),
            });
        }

        // A pure map (no named properties): every token is a map entry.
        if let Some(additional) = additional {
            pointer.push('/');
            pointer.push_str(token);
            value = descend_value(value, token);
            node = additional.to_owned();
            kind = FieldKind::MapEntry;
            continue;
        }

        // Array position: a decimal index or `-`.
        if let Some(items) = map.get("items") {
            if valid_index(token) {
                pointer.push('/');
                pointer.push_str(token);
                value = descend_value(value, token);
                node = items.to_owned();
                kind = FieldKind::ListMember;
                continue;
            }
            return Err(NoFieldInfo {
                stop_pointer: pointer.clone(),
                members: Vec::new(),
                failing: token.clone(),
            });
        }

        // A scalar (string, integer, …): cannot descend further.
        return Err(NoFieldInfo {
            stop_pointer: pointer.clone(),
            members: Vec::new(),
            failing: token.clone(),
        });
    }

    let (resolved, null) = resolve(root, &node, value);
    Ok(FieldFacts {
        node: resolved.to_owned(),
        raw: node,
        kind,
        required,
        nullable: nullable || null,
        keywords: kw,
    })
}

/// Descends the tracked value one pointer token: a map member or a list index
/// (`-` and out-of-range indices are `None`).
fn descend_value<'a>(value: Option<&'a JsonValue>, token: &str) -> Option<&'a JsonValue> {
    match value {
        Some(JsonValue::Map(map)) => map.get(token),
        Some(JsonValue::List(list)) => token.parse::<usize>().ok().and_then(|i| list.get(i)),
        _ => None,
    }
}

/// Walks a placement's prefab schema for its override classification. Returns
/// the field facts when `field` is an overridable position (a non-map member
/// of the prefab root, or one entry of a map member of it), and `None`
/// otherwise.
pub(crate) fn walk_override(schema: &JsonValue, tokens: &[String]) -> Option<FieldFacts> {
    let root = schema;
    let branch = enter_envelope(root);
    let (resolved, _) = resolve(root, branch, None);
    let map = as_map(resolved)?;
    let properties = map.get("properties").and_then(as_map)?;

    let is_map_member = |node: &JsonValue| {
        as_map(node).is_some_and(|m| {
            matches!(m.get("additionalProperties"), Some(JsonValue::Map(_)))
                && !m.contains_key("properties")
        })
    };

    // A single-token field must name a non-map member of the root.
    if tokens.len() == 1 {
        let member = properties.get(&tokens[0])?;
        let (member_resolved, nullable) = resolve(root, member, None);
        if is_map_member(member_resolved) {
            return None;
        }
        return Some(FieldFacts {
            node: member_resolved.to_owned(),
            raw: member_resolved.to_owned(),
            kind: FieldKind::Member,
            required: map
                .get("required")
                .and_then(as_list)
                .is_some_and(|list| list.iter().any(|name| as_text(name) == Some(&tokens[0]))),
            nullable,
            keywords: keywords_of(member),
        });
    }

    // Two tokens: the first must be a map member, the second one entry of it.
    if tokens.len() == 2 {
        let member = properties.get(&tokens[0])?;
        let (member_resolved, _) = resolve(root, member, None);
        if !is_map_member(member_resolved) {
            return None;
        }
        let additional = as_map(member_resolved)?.get("additionalProperties")?;
        let (entry_resolved, nullable) = resolve(root, additional, None);
        return Some(FieldFacts {
            node: entry_resolved.to_owned(),
            raw: entry_resolved.to_owned(),
            kind: FieldKind::MapEntry,
            required: false,
            nullable,
            keywords: keywords_of(member),
        });
    }

    None
}

/// The schema filename and branch a placement override is walked against.
pub(crate) fn override_schema(schemas: &Schemas, prefab_kind: ObjectKind) -> &JsonValue {
    schemas
        .get(prefab_schema_file(prefab_kind))
        .expect("prefab schema exists")
}

/// Converts one value (B-S4) at a resolved schema position, walking the value
/// against the schema with the position's keywords. Returns the converted
/// value, ready for `canonical_json`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn convert_value(
    ctx: &CompileCtx<'_>,
    schema: &JsonValue,
    node: &JsonValue,
    kw: &Keywords,
    value: &JsonValue,
    kind_word: &str,
    field: &str,
    value_path: &str,
) -> Result<JsonValue, OpError> {
    let root = schema;
    let (resolved, _nullable) = resolve(root, node, Some(value));

    // Leaf conversions first.
    let is_scalar = !matches!(value, JsonValue::List(_) | JsonValue::Map(_));
    if kw.fixed_point && is_scalar {
        return match crate::intent::units::decimal_raw(value) {
            Ok(raw) => Ok(JsonValue::Integer(i64::from(raw.to_raw()))),
            Err(_) => {
                let pointer = value_pointer(ctx.op, value_path);
                Err(crate::intent::units::decimal_error(
                    ctx.op,
                    &pointer,
                    value,
                    op_name(ctx),
                ))
            }
        };
    }
    if let Some(kinds) = &kw.ref_kinds {
        if is_scalar {
            return crate::intent::refs::resolve_ref_leaf(ctx, kinds, value, value_path);
        }
    }

    // Structural descent, leaves unchanged.
    match value {
        JsonValue::Map(entries) => {
            let (properties, additional) = object_shape(resolved);
            if properties.is_none() && additional.is_none() {
                return Ok(normalize(value));
            }
            let mut out = BTreeMap::new();
            for (key, entry) in entries {
                let child_path = format!("{value_path}/{}", escape_token(key));
                let child = match properties.and_then(|p| p.get(key)) {
                    Some(child) => child,
                    None => match additional {
                        Some(additional) => additional,
                        None => {
                            let pointer = value_pointer(ctx.op, &child_path);
                            let absolute = format!("{field}{child_path}");
                            let message = format!("{kind_word} has no field {absolute}");
                            return Err(OpError::new(
                                ctx.op,
                                crate::intent::OpCode::UnknownField,
                                pointer,
                                message,
                                crate::intent::hints::field_hint(
                                    op_name(ctx),
                                    &NoFieldInfo {
                                        stop_pointer: format!("{field}{value_path}"),
                                        members: member_names(resolved),
                                        failing: key.to_string(),
                                    },
                                ),
                            ));
                        }
                    },
                };
                let child_kw = if properties.and_then(|p| p.get(key)).is_some() {
                    keywords_of(child)
                } else {
                    kw.clone()
                };
                let converted = convert_value(
                    ctx,
                    schema,
                    child,
                    &child_kw,
                    entry,
                    kind_word,
                    field,
                    &child_path,
                )?;
                out.insert(key.clone(), converted);
            }
            Ok(JsonValue::Map(out))
        }
        JsonValue::List(items) => {
            let Some(item_schema) = array_items(resolved) else {
                return Ok(normalize(value));
            };
            let mut out = Vec::new();
            for (index, item) in items.iter().enumerate() {
                let child_path = format!("{value_path}/{index}");
                let converted = convert_value(
                    ctx,
                    schema,
                    item_schema,
                    kw,
                    item,
                    kind_word,
                    field,
                    &child_path,
                )?;
                out.push(converted);
            }
            Ok(JsonValue::List(out))
        }
        _ => Ok(normalize(value)),
    }
}

/// A `Decimal` leaf reads as `Text` (B-S4); every other leaf is unchanged.
fn normalize(value: &JsonValue) -> JsonValue {
    match value {
        JsonValue::Decimal(text) => JsonValue::Text(text.clone()),
        other => other.clone(),
    }
}

/// RFC 6901 escaping of one reference-token segment.
pub(crate) fn escape_token(token: &str) -> String {
    token.replace('~', "~0").replace('/', "~1")
}

/// The `OpError` pointer of a value at `value_path` inside `/ops/<i>/value`.
fn value_pointer(op: usize, value_path: &str) -> String {
    format!("/ops/{op}/value{value_path}")
}

/// The failing operation's word.
fn op_name(ctx: &CompileCtx<'_>) -> &'static str {
    ctx.op_name
}

fn as_bool(value: &JsonValue) -> Option<bool> {
    match value {
        JsonValue::Bool(b) => Some(*b),
        _ => None,
    }
}
