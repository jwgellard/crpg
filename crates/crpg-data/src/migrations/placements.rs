//! Placements `1 -> 2` migration: typed overrides become plain values (ADR-0038 D6).
//!
//! Version 2 overrides are keyed by an object-relative JSON Pointer into the
//! prefab's shape and carry plain JSON in the overridden field's own shape.
//! The step rewrites each old tagged `DataValue` override losslessly: the key
//! `k` becomes `"/" + escape(k)` and the value loses its tag.

use crate::DataValue;
use serde_json::{Map, Value};

/// Maps a tagged value to the bare JSON value it stands for.
///
/// Integers, unsigned integers and fixed-point raw integers become the same
/// JSON number, an object reference becomes its uppercase id text, and lists
/// and maps recurse.
fn plain(value: DataValue) -> Value {
    match value {
        DataValue::Bool(v) => Value::Bool(v),
        DataValue::Integer(v) => Value::from(v),
        DataValue::Unsigned(v) => Value::from(v),
        DataValue::Fixed(v) => serde_json::to_value(v).unwrap_or(Value::Null),
        DataValue::Text(v) => Value::String(v),
        DataValue::ObjectRef(id) => Value::String(id.to_string()),
        DataValue::List(items) => Value::Array(items.into_iter().map(plain).collect()),
        DataValue::Map(entries) => Value::Object(
            entries
                .into_iter()
                .map(|(key, item)| (key, plain(item)))
                .collect::<Map<String, Value>>(),
        ),
    }
}

/// Migrates one placements document from version 1 to version 2.
///
/// For each object in `placements` with an object `overrides`, every entry
/// `(k, v)` becomes `("/" + escape(k), plain(v))` where `v` must decode as a
/// tagged `DataValue`; anything else fails the step. Other members are
/// untouched and no `tags` member is added. The value is only changed once
/// every override has been accepted.
pub(super) fn v1_to_v2(doc: &mut Value) -> Result<(), crate::DataError> {
    let object = doc
        .as_object_mut()
        .ok_or_else(|| crate::error::malformed("expected object with string schema"))?;
    let current = object
        .get("schema")
        .and_then(|value| value.as_str())
        .ok_or_else(|| crate::error::malformed("expected object with string schema"))?;
    if current != "crpg.placements/1" {
        return Err(crate::error::malformed(
            "placements migration expects schema crpg.placements/1",
        ));
    }
    let mut placements = object.get("placements").cloned();
    if let Some(Value::Array(placements)) = placements.as_mut() {
        for placement in placements {
            let Some(Value::Object(overrides)) = placement.get_mut("overrides") else {
                continue;
            };
            let mut migrated = Map::new();
            for (key, value) in std::mem::take(overrides) {
                let tagged: DataValue = serde_json::from_value(value).map_err(|_| {
                    crate::error::malformed("placements migration: override is not a tagged value")
                })?;
                migrated.insert(
                    std::format!("/{}", crate::inventory::escape_segment(&key)),
                    plain(tagged),
                );
            }
            *overrides = migrated;
        }
    }
    if let Some(placements) = placements {
        object.insert("placements".into(), placements);
    }
    object.insert("schema".into(), Value::String("crpg.placements/2".into()));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::v1_to_v2;
    use crate::{DataError, OverrideValue};
    use serde_json::{json, Value};

    fn placements(schema: &str, overrides: Value) -> Value {
        json!({
            "schema": schema,
            "area": "00000000000000000000000003",
            "placements": [{
                "id": "00000000000000000000000005",
                "slug": "p",
                "name": "fixture.spawn",
                "prefab": "00000000000000000000000004",
                "transform": {
                    "position": [0, 0, 0],
                    "rotation": [0, 0, 0],
                    "scale": [65536, 65536, 65536]
                },
                "overrides": overrides
            }]
        })
    }

    fn message(result: Result<(), DataError>) -> String {
        match result {
            Err(DataError::Malformed { message, .. }) => message,
            other => panic!("expected Malformed, got {other:?}"),
        }
    }

    /// Step messages of `v1_to_v2`, which `dispatch` hides from public callers.
    #[test]
    fn placements_step_messages() {
        for bad in [json!(5), json!({"type": "fixed"})] {
            let mut value = placements("crpg.placements/1", json!({"health": bad}));
            let before = value.clone();
            assert_eq!(
                message(v1_to_v2(&mut value)),
                "placements migration: override is not a tagged value"
            );
            assert_eq!(value, before, "a refused step leaves the value alone");
        }

        let mut wrong_tag = placements("crpg.placements/2", json!({}));
        assert_eq!(
            message(v1_to_v2(&mut wrong_tag)),
            "placements migration expects schema crpg.placements/1"
        );

        // Control: the contract's migration input succeeds.
        let mut ok = placements(
            "crpg.placements/1",
            json!({
                "health": {"type": "fixed", "value": 1310720},
                "a/b~c": {"type": "object_ref", "value": "00000000000000000000000009"},
                "letter": {"type": "object_ref", "value": "0000000000000000000000000A"},
                "deep": {"type": "list", "value": [
                    {"type": "text", "value": "x"},
                    {"type": "map", "value": {"k": {"type": "bool", "value": true}}}
                ]}
            }),
        );
        v1_to_v2(&mut ok).unwrap();
        assert_eq!(
            ok,
            placements(
                "crpg.placements/2",
                json!({
                    "/a~1b~0c": "00000000000000000000000009",
                    "/deep": ["x", {"k": true}],
                    "/health": 1310720,
                    "/letter": "0000000000000000000000000A"
                })
            )
        );
    }

    /// Every placement is migrated, not only the first.
    #[test]
    fn every_placement_migrates() {
        let mut value = placements(
            "crpg.placements/1",
            json!({"health": {"type": "fixed", "value": 1}}),
        );
        let mut second = value["placements"][0].clone();
        second["overrides"] = json!({"a/b": {"type": "text", "value": "y"}});
        value["placements"].as_array_mut().unwrap().push(second);
        v1_to_v2(&mut value).unwrap();
        assert_eq!(value["placements"][0]["overrides"], json!({"/health": 1}));
        assert_eq!(value["placements"][1]["overrides"], json!({"/a~1b": "y"}));
    }

    /// The plain values the step writes decode as the intended `OverrideValue`s.
    #[test]
    fn migrated_integers_decode_losslessly() {
        let mut value = placements(
            "crpg.placements/1",
            json!({
                "big": {"type": "unsigned", "value": u64::MAX},
                "max": {"type": "unsigned", "value": i64::MAX},
                "min": {"type": "integer", "value": i64::MIN}
            }),
        );
        v1_to_v2(&mut value).unwrap();
        let overrides = &value["placements"][0]["overrides"];
        let decoded: std::collections::BTreeMap<String, OverrideValue> =
            serde_json::from_value(overrides.clone()).unwrap();
        assert_eq!(decoded["/big"], OverrideValue::Unsigned(u64::MAX));
        assert_eq!(decoded["/max"], OverrideValue::Integer(i64::MAX));
        assert_eq!(decoded["/min"], OverrideValue::Integer(i64::MIN));
    }
}
