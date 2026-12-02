//! Quest `1 -> 2` migration: transition conditions become notes (ADR-0038 D5).
//!
//! Version 2 transitions are `{target, _note?}`. The step removes each
//! transition's `condition`; a non-empty text is kept as the transition's new
//! `_note`, so the author's words are never lost and the document still loads
//! for the editor to fix.

use serde_json::Value;

/// Prefix of the note that preserves a removed non-empty condition.
const NOTE_PREFIX: &str = "condition (removed in crpg.quest/2): ";

/// Migrates one quest document from version 1 to version 2.
///
/// For every object in `states[*].transitions[*]` the step removes
/// `condition`; a non-empty string becomes `_note` (`NOTE_PREFIX` followed by
/// the text) and an empty one adds nothing. A non-string condition, or a
/// transition that already carries `_note` (not valid at version 1), fails the
/// step. Every other member is untouched; the value is only changed once every
/// transition has been accepted.
pub(super) fn v1_to_v2(doc: &mut Value) -> Result<(), crate::DataError> {
    let object = doc
        .as_object_mut()
        .ok_or_else(|| crate::error::malformed("expected object with string schema"))?;
    let current = object
        .get("schema")
        .and_then(|value| value.as_str())
        .ok_or_else(|| crate::error::malformed("expected object with string schema"))?;
    if current != "crpg.quest/1" {
        return Err(crate::error::malformed(
            "quest migration expects schema crpg.quest/1",
        ));
    }
    let mut states = object.get("states").cloned();
    if let Some(Value::Array(states)) = states.as_mut() {
        for state in states {
            let Some(Value::Array(transitions)) = state.get_mut("transitions") else {
                continue;
            };
            for transition in transitions {
                let Some(transition) = transition.as_object_mut() else {
                    continue;
                };
                if transition.contains_key("_note") {
                    return Err(crate::error::malformed(
                        "quest migration: transition already has a _note",
                    ));
                }
                match transition.remove("condition") {
                    None => {}
                    Some(Value::String(text)) => {
                        if !text.is_empty() {
                            transition.insert(
                                "_note".into(),
                                Value::String(std::format!("{NOTE_PREFIX}{text}")),
                            );
                        }
                    }
                    Some(_) => {
                        return Err(crate::error::malformed(
                            "quest migration: condition is not a string",
                        ));
                    }
                }
            }
        }
    }
    if let Some(states) = states {
        object.insert("states".into(), states);
    }
    object.insert("schema".into(), Value::String("crpg.quest/2".into()));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::v1_to_v2;
    use crate::DataError;
    use serde_json::{json, Value};

    const A: &str = "00000000000000000000000053";
    const B: &str = "00000000000000000000000054";

    fn quest(schema: &str, first: Value) -> Value {
        json!({
            "schema": schema,
            "id": "00000000000000000000000052",
            "slug": "q",
            "name": "fixture.creature",
            "entry": A,
            "states": [
                {"id": A, "name": "fixture.creature", "terminal": false, "on_enter": [],
                 "transitions": [first]},
                {"id": B, "name": "fixture.creature", "terminal": true, "on_enter": [],
                 "transitions": [{"condition": "", "target": A}]}
            ]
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
    fn quest_step_messages() {
        let mut wrong_tag = quest("crpg.quest/2", json!({"condition": "x", "target": B}));
        assert_eq!(
            message(v1_to_v2(&mut wrong_tag)),
            "quest migration expects schema crpg.quest/1"
        );

        let mut not_text = quest("crpg.quest/1", json!({"condition": 5, "target": B}));
        assert_eq!(
            message(v1_to_v2(&mut not_text)),
            "quest migration: condition is not a string"
        );

        let mut noted = quest(
            "crpg.quest/1",
            json!({"_note": "mine", "condition": "x", "target": B}),
        );
        let before = noted.clone();
        assert_eq!(
            message(v1_to_v2(&mut noted)),
            "quest migration: transition already has a _note"
        );
        assert_eq!(noted, before, "a refused step leaves the value alone");

        // Control: the contract's migration input succeeds.
        let mut ok = quest(
            "crpg.quest/1",
            json!({"condition": "player_has_key", "target": B}),
        );
        v1_to_v2(&mut ok).unwrap();
        let mut expected = quest(
            "crpg.quest/2",
            json!({"_note": "condition (removed in crpg.quest/2): player_has_key", "target": B}),
        );
        expected["states"][1]["transitions"] = json!([{"target": A}]);
        assert_eq!(ok, expected);
    }
}
