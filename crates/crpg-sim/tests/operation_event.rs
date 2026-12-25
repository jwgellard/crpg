//! T182a: the `HistoryEvent::Operation` event through the public API (ADR-0039
//! A1.6). Encoding, bounded decoding, the version-4 loader rule and the pins.
//! The commit-side tests (E5, E6, E8) are unit tests in `src/history/tests.rs`
//! because they call `commit`.

use crpg_core::EntityId;
use crpg_sim::{EntityMeta, HistoryEvent, HistoryWorld, HISTORY_VERSION, MAX_OPERATION_CALL_BYTES};
use serde_json::{json, Value};

/// Two distinct entity ids minted by a real wrapper.
fn ids() -> (EntityId, EntityId) {
    let mut history = HistoryWorld::new(0);
    let a = history.spawn(EntityMeta {}).expect("first spawn");
    let b = history.spawn(EntityMeta {}).expect("second spawn");
    assert_ne!(a, b);
    (a, b)
}

/// `j(e)`: the canonical JSON text of an entity id.
fn j(entity: EntityId) -> String {
    serde_json::to_string(&entity).expect("an entity id serializes")
}

/// The E1 event: `rest.take`, no target, call `x`.
fn rest_take(actor: EntityId, target: Option<EntityId>) -> HistoryEvent {
    HistoryEvent::Operation {
        id: "rest.take".to_owned(),
        actor,
        target,
        call: "x".to_owned(),
    }
}

/// The adjacent-tagged text of one operation payload with caller-chosen
/// fields (already-encoded JSON for actor and target).
fn payload(id: &str, actor: &str, target: &str, call: &str) -> String {
    format!(
        "{{\"type\":\"operation\",\"value\":{{\"id\":\"{id}\",\"actor\":{actor},\"target\":{target},\"call\":\"{call}\"}}}}"
    )
}

/// The decode error text of `text` read as a history event.
fn decode_error(text: &str) -> String {
    serde_json::from_str::<HistoryEvent>(text)
        .expect_err("the payload must fail to decode")
        .to_string()
}

/// E1 (A-1): the adjacent-tag encoding, field order and `null` target, and
/// the round trip.
#[test]
fn operation_event_encodes_exactly() {
    let (a, b) = ids();

    let none = rest_take(a, None);
    let text = serde_json::to_string(&none).expect("the event serializes");
    assert_eq!(
        text,
        format!(
            "{{\"type\":\"operation\",\"value\":{{\"id\":\"rest.take\",\"actor\":{},\"target\":null,\"call\":\"x\"}}}}",
            j(a)
        )
    );
    assert_eq!(
        serde_json::from_str::<HistoryEvent>(&text).expect("decodes"),
        none
    );

    let some = rest_take(a, Some(b));
    let text = serde_json::to_string(&some).expect("the event serializes");
    assert_eq!(
        text,
        format!(
            "{{\"type\":\"operation\",\"value\":{{\"id\":\"rest.take\",\"actor\":{},\"target\":{},\"call\":\"x\"}}}}",
            j(a),
            j(b)
        )
    );
    assert_eq!(
        serde_json::from_str::<HistoryEvent>(&text).expect("decodes"),
        some
    );
}

/// E2 (A-2): every decode fault names its text; the exact bounds decode.
#[test]
fn operation_event_decode_faults() {
    let (a, b) = ids();
    let (actor, target) = (j(a), j(b));

    // A 65-byte id is over the bound before the grammar is looked at.
    let long_id = format!("{}.{}", "a".repeat(32), "b".repeat(32));
    assert_eq!(long_id.len(), 65);
    assert!(decode_error(&payload(&long_id, &actor, "null", "x"))
        .contains("history operation id exceeds 64 bytes"));

    // Ids inside the bound that break the grammar.
    for bad in ["Rest.take", "rest", "rest.take.now"] {
        assert!(
            decode_error(&payload(bad, &actor, "null", "x"))
                .contains("history operation id breaks the grammar"),
            "{bad}"
        );
    }

    // One byte over the call bound; through a string and through a value
    // tree (an owning deserializer).
    let long_call = "c".repeat(MAX_OPERATION_CALL_BYTES + 1);
    assert!(
        decode_error(&payload("rest.take", &actor, "null", &long_call))
            .contains("history operation call exceeds its bound")
    );
    let as_value: Value = serde_json::from_str(&payload("rest.take", &actor, "null", &long_call))
        .expect("the text parses as a value");
    assert!(serde_json::from_value::<HistoryEvent>(as_value)
        .expect_err("an owned oversized call fails")
        .to_string()
        .contains("history operation call exceeds its bound"));

    // A second `id`, an unknown key.
    let dup = format!(
        "{{\"type\":\"operation\",\"value\":{{\"id\":\"rest.take\",\"id\":\"rest.take\",\"actor\":{actor},\"target\":null,\"call\":\"x\"}}}}"
    );
    assert!(decode_error(&dup).contains("duplicate history payload field `id`"));
    let extra = format!(
        "{{\"type\":\"operation\",\"value\":{{\"id\":\"rest.take\",\"actor\":{actor},\"target\":null,\"call\":\"x\",\"extra\":1}}}}"
    );
    assert!(decode_error(&extra).contains("unknown history payload field"));

    // Each of the four keys missing.
    let fields = [
        ("id", "\"id\":\"rest.take\"".to_owned()),
        ("actor", format!("\"actor\":{actor}")),
        ("target", "\"target\":null".to_owned()),
        ("call", "\"call\":\"x\"".to_owned()),
    ];
    for (missing, _) in &fields {
        let kept: Vec<&str> = fields
            .iter()
            .filter(|(name, _)| name != missing)
            .map(|(_, text)| text.as_str())
            .collect();
        let text = format!(
            "{{\"type\":\"operation\",\"value\":{{{}}}}}",
            kept.join(",")
        );
        assert!(
            decode_error(&text).contains(&format!("history payload misses `{missing}`")),
            "{missing}"
        );
    }

    // `value` before `type`.
    let reversed = format!(
        "{{\"value\":{{\"id\":\"rest.take\",\"actor\":{actor},\"target\":null,\"call\":\"x\"}},\"type\":\"operation\"}}"
    );
    assert!(decode_error(&reversed).contains("history payload requires `type` before `value`"));

    // The exact bounds decode: a 64-byte id with a call of exactly the bound.
    let max_id = format!("{}.{}", "a".repeat(31), "b".repeat(32));
    assert_eq!(max_id.len(), 64);
    let max_call = "c".repeat(MAX_OPERATION_CALL_BYTES);
    let event = serde_json::from_str::<HistoryEvent>(&payload(&max_id, &actor, &target, &max_call))
        .expect("the exact bounds decode");
    assert_eq!(
        event,
        HistoryEvent::Operation {
            id: max_id,
            actor: a,
            target: Some(b),
            call: max_call,
        }
    );

    // Keys in any order decode to E1's event.
    let reordered = format!(
        "{{\"type\":\"operation\",\"value\":{{\"call\":\"x\",\"target\":null,\"actor\":{actor},\"id\":\"rest.take\"}}}}"
    );
    assert_eq!(
        serde_json::from_str::<HistoryEvent>(&reordered).expect("order is free"),
        rest_take(a, None)
    );
}

/// The adjacent-tagged text of one operation payload with already-encoded
/// JSON string literals for `id` and `call`.
fn escaped_payload(id: &str, actor: &str, target: &str, call: &str) -> String {
    format!(
        "{{\"type\":\"operation\",\"value\":{{\"id\":{id},\"actor\":{actor},\"target\":{target},\"call\":{call}}}}}"
    )
}

/// A-2 (review fix): bounds hold when serde_json decodes an escaped string
/// through `BoundedText::visit_str`, including an escaped call at the bound.
#[test]
fn operation_event_bounds_hold_through_escapes() {
    let (a, _) = ids();
    let actor = j(a);

    // A 65-byte decoded id containing a JSON escape.
    let long_id = format!("{}.\\{}", "a".repeat(31), "b".repeat(32));
    assert_eq!(long_id.len(), 65);
    let text = escaped_payload(
        &serde_json::to_string(&long_id).expect("the id encodes"),
        &actor,
        "null",
        "\"x\"",
    );
    assert!(decode_error(&text).contains("history operation id exceeds 64 bytes"));

    // A call of one byte over the bound containing a JSON escape.
    let long_call = format!("\\{}", "c".repeat(MAX_OPERATION_CALL_BYTES));
    assert_eq!(long_call.len(), MAX_OPERATION_CALL_BYTES + 1);
    let text = escaped_payload(
        "\"rest.take\"",
        &actor,
        "null",
        &serde_json::to_string(&long_call).expect("the call encodes"),
    );
    assert!(decode_error(&text).contains("history operation call exceeds its bound"));

    // An escaped call of exactly the bound decoded bytes decodes.
    let max_call = format!("\\{}", "c".repeat(MAX_OPERATION_CALL_BYTES - 1));
    assert_eq!(max_call.len(), MAX_OPERATION_CALL_BYTES);
    let text = escaped_payload(
        "\"rest.take\"",
        &actor,
        "null",
        &serde_json::to_string(&max_call).expect("the call encodes"),
    );
    let event: HistoryEvent = serde_json::from_str(&text).expect("the escaped bound decodes");
    assert_eq!(
        event,
        HistoryEvent::Operation {
            id: "rest.take".to_owned(),
            actor: a,
            target: None,
            call: max_call,
        }
    );
}

/// The JSON of a fresh wrapper holding exactly E1's event, at `version`.
fn wrapper_with_operation(version: u64) -> Value {
    let (a, _) = ids();
    let mut value = serde_json::to_value(HistoryWorld::new(0)).expect("the wrapper serializes");
    value["version"] = Value::from(version);
    value["next_seq"] = Value::from(2);
    value["pending"] = json!([{
        "tick": 0,
        "seq": 1,
        "payload": serde_json::to_value(rest_take(a, None)).expect("the event serializes"),
    }]);
    value
}

/// E3 (A-5): an operation event needs wrapper version 4.
#[test]
fn operation_event_needs_version_4() {
    for version in [1, 2, 3] {
        let error = serde_json::from_value::<HistoryWorld>(wrapper_with_operation(version))
            .expect_err("a journal below version 4 cannot hold an operation");
        assert!(
            error
                .to_string()
                .contains("history journal holds an operation event below version 4"),
            "version {version}: {error}"
        );
    }

    let value = wrapper_with_operation(4);
    let loaded: HistoryWorld = serde_json::from_value(value.clone()).expect("version 4 loads");
    assert_eq!(loaded.version(), 4);
    assert_eq!(
        serde_json::to_value(&loaded).expect("the wrapper serializes"),
        value
    );

    // Version 4 with an empty journal loads; version 5 is unknown.
    let mut empty = serde_json::to_value(HistoryWorld::new(0)).expect("serializes");
    empty["version"] = Value::from(4);
    let loaded: HistoryWorld = serde_json::from_value(empty).expect("empty version 4 loads");
    assert_eq!(loaded.version(), 4);
    let error = serde_json::from_value::<HistoryWorld>(wrapper_with_operation(5))
        .expect_err("version 5 is unknown");
    assert!(error.to_string().contains("unknown history version"));
}

/// E4 (A-4, A-5): the pinned constants.
#[test]
fn operation_pins() {
    assert_eq!(HISTORY_VERSION, 4);
    assert_eq!(MAX_OPERATION_CALL_BYTES, 4096);
}
