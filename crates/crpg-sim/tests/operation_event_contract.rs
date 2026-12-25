//! Two-keys contract tests for the T182a operation event (ADR-0039 F0b).
//!
//! Written from the contract text (`tasks/T182.md`, T182a Behaviour A-1 to
//! A-5 and Tests E1–E4) through the public `crpg-sim` API only. Test names
//! carry the item they prove.

use crpg_core::EntityId;
use crpg_sim::{EntityMeta, HistoryEvent, HistoryWorld, HISTORY_VERSION, MAX_OPERATION_CALL_BYTES};
use serde::Serialize;

fn j<T: Serialize>(value: &T) -> String {
    serde_json::to_string(value).expect("value serializes")
}

/// Two live entity ids taken from the public spawn surface.
fn ids() -> (EntityId, EntityId) {
    let mut world = HistoryWorld::new(0);
    let a = world.spawn(EntityMeta {}).expect("spawn a");
    let b = world.spawn(EntityMeta {}).expect("spawn b");
    (a, b)
}

fn operation_json(id: &str, actor: &EntityId, target: &str, call: &str) -> String {
    format!(
        "{{\"type\":\"operation\",\"value\":{{\"id\":{},\"actor\":{},\"target\":{},\"call\":{}}}}}",
        j(&id),
        j(actor),
        target,
        j(&call),
    )
}

fn decode_fault(json: &str) -> String {
    serde_json::from_str::<HistoryEvent>(json)
        .expect_err("the faulty payload must not decode")
        .to_string()
}

/// E1 (A-1): exact encoding with and without a target, and both decode back.
#[test]
fn operation_event_encodes_exactly() {
    let (a, b) = ids();

    let without_target = HistoryEvent::Operation {
        id: "rest.take".to_owned(),
        actor: a,
        target: None,
        call: "x".to_owned(),
    };
    let expected = format!(
        "{{\"type\":\"operation\",\"value\":{{\"id\":\"rest.take\",\"actor\":{},\"target\":null,\"call\":\"x\"}}}}",
        j(&a)
    );
    let encoded = j(&without_target);
    assert_eq!(encoded, expected);
    let back: HistoryEvent = serde_json::from_str(&encoded).expect("the event decodes");
    assert_eq!(back, without_target);

    let with_target = HistoryEvent::Operation {
        id: "rest.take".to_owned(),
        actor: a,
        target: Some(b),
        call: "x".to_owned(),
    };
    let expected = format!(
        "{{\"type\":\"operation\",\"value\":{{\"id\":\"rest.take\",\"actor\":{},\"target\":{},\"call\":\"x\"}}}}",
        j(&a),
        j(&b)
    );
    let encoded = j(&with_target);
    assert_eq!(encoded, expected);
    let back: HistoryEvent = serde_json::from_str(&encoded).expect("the event decodes");
    assert_eq!(back, with_target);
}

/// E2 (A-2): every decode fault text, the exact bounds, and key order freedom.
#[test]
fn operation_event_decode_faults() {
    let (a, b) = ids();
    let target_none = "null";

    // A 65-byte id exceeds the bound before grammar.
    let id_65 = format!("{}.{}", "a".repeat(32), "b".repeat(32));
    assert_eq!(id_65.len(), 65);
    let json = operation_json(&id_65, &a, target_none, "x");
    assert!(
        decode_fault(&json).contains("history operation id exceeds 64 bytes"),
        "65-byte id must name the bound"
    );

    // Grammar failures.
    for bad in ["Rest.take", "rest", "rest.take.now"] {
        let json = operation_json(bad, &a, target_none, "x");
        let error = decode_fault(&json);
        assert!(
            error.contains("history operation id breaks the grammar"),
            "id {bad:?} must fail the grammar: {error}"
        );
    }

    // An oversized call names its bound.
    let oversized_call = "x".repeat(MAX_OPERATION_CALL_BYTES + 1);
    let json = operation_json("rest.take", &a, target_none, &oversized_call);
    assert!(
        decode_fault(&json).contains("history operation call exceeds its bound"),
        "oversized call must name the bound"
    );

    // A second `id` is a duplicate payload field.
    let actor_json = j(&a);
    let duplicate_id = format!(
        "{{\"type\":\"operation\",\"value\":{{\"id\":\"rest.take\",\"id\":\"rest.take\",\"actor\":{actor_json},\"target\":null,\"call\":\"x\"}}}}"
    );
    assert!(
        decode_fault(&duplicate_id).contains("duplicate history payload field `id`"),
        "duplicate id must name the field"
    );

    // An unknown payload key.
    let extra = format!(
        "{{\"type\":\"operation\",\"value\":{{\"id\":\"rest.take\",\"actor\":{actor_json},\"target\":null,\"call\":\"x\",\"extra\":1}}}}"
    );
    assert!(
        decode_fault(&extra).contains("unknown history payload field"),
        "extra must be rejected as unknown"
    );

    // Each missing field names itself.
    for key in ["id", "actor", "target", "call"] {
        let mut value: serde_json::Value = serde_json::json!({
            "type": "operation",
            "value": {
                "id": "rest.take",
                "actor": a,
                "target": null,
                "call": "x",
            },
        });
        value["value"]
            .as_object_mut()
            .expect("value object")
            .remove(key)
            .expect("the key exists before removal");
        let json = j(&value);
        let expected = format!("history payload misses `{key}`");
        let error = decode_fault(&json);
        assert!(error.contains(&expected), "missing {key}: {error}");
    }

    // `value` before `type` is refused before decoding the value.
    let value_first = format!(
        "{{\"value\":{{\"id\":\"rest.take\",\"actor\":{actor_json},\"target\":null,\"call\":\"x\"}},\"type\":\"operation\"}}"
    );
    assert!(
        decode_fault(&value_first).contains("history payload requires `type` before `value`"),
        "value-before-type must be named"
    );

    // Exact bounds decode: a 64-byte id and a call of exactly the limit.
    let id_64 = format!("{}.{}", "a".repeat(31), "b".repeat(32));
    assert_eq!(id_64.len(), 64);
    let call_at_limit = "x".repeat(MAX_OPERATION_CALL_BYTES);
    let expected = HistoryEvent::Operation {
        id: id_64.clone(),
        actor: a,
        target: Some(b),
        call: call_at_limit.clone(),
    };
    let json = operation_json(&id_64, &a, &j(&b), &call_at_limit);
    let decoded: HistoryEvent = serde_json::from_str(&json).expect("exact bounds decode");
    assert_eq!(decoded, expected);

    // Keys in reverse order decode to E1's event.
    let e1 = HistoryEvent::Operation {
        id: "rest.take".to_owned(),
        actor: a,
        target: None,
        call: "x".to_owned(),
    };
    let reversed = format!(
        "{{\"type\":\"operation\",\"value\":{{\"call\":\"x\",\"target\":null,\"actor\":{},\"id\":\"rest.take\"}}}}",
        j(&a)
    );
    let decoded: HistoryEvent = serde_json::from_str(&reversed).expect("reverse keys decode");
    assert_eq!(decoded, e1);
}

/// E3 (A-5): an operation event requires history version 4; version 5 is unknown.
#[test]
fn operation_event_needs_version_4() {
    let (a, _b) = ids();
    let event = HistoryEvent::Operation {
        id: "rest.take".to_owned(),
        actor: a,
        target: None,
        call: "x".to_owned(),
    };
    let payload = j(&event);

    let base = j(&HistoryWorld::new(0));
    assert!(
        base.contains("\"pending\":[]"),
        "fresh wrapper has an empty pending list"
    );
    assert!(
        base.contains("\"next_seq\":1"),
        "fresh wrapper has next_seq 1"
    );
    let with_pending = base.replacen(
        "\"pending\":[]",
        &format!("\"pending\":[{{\"tick\":0,\"seq\":1,\"payload\":{payload}}}]"),
        1,
    );
    assert_ne!(with_pending, base, "pending must be replaced");
    let with_seq = with_pending.replacen("\"next_seq\":1", "\"next_seq\":2", 1);
    assert_ne!(with_seq, with_pending, "next_seq must be replaced");

    for version in [1_u32, 2, 3] {
        let json = with_seq.replacen("\"version\":1", &format!("\"version\":{version}"), 1);
        assert!(
            json.starts_with(&format!("{{\"version\":{version},")),
            "version must be set"
        );
        let error = serde_json::from_str::<HistoryWorld>(&json)
            .expect_err("a pre-v4 wrapper holding an operation must be refused")
            .to_string();
        assert!(
            error.contains("history journal holds an operation event below version 4"),
            "version {version}: {error}"
        );
    }

    let json = with_seq.replacen("\"version\":1", "\"version\":4", 1);
    assert_ne!(json, with_seq, "version must be replaced");
    let loaded: HistoryWorld = serde_json::from_str(&json).expect("version 4 loads");
    assert_eq!(loaded.version(), 4);
    let reserialized = j(&loaded);
    assert_eq!(
        reserialized, json,
        "version 4 re-serializes byte-identically"
    );

    let empty_v4 = base.replacen("\"version\":1", "\"version\":4", 1);
    assert_ne!(empty_v4, base, "version must be replaced");
    let loaded: HistoryWorld = serde_json::from_str(&empty_v4).expect("empty v4 loads");
    assert_eq!(loaded.version(), 4);

    let v5 = base.replacen("\"version\":1", "\"version\":5", 1);
    assert_ne!(v5, base, "version must be replaced");
    let error = serde_json::from_str::<HistoryWorld>(&v5)
        .expect_err("version 5 is unknown")
        .to_string();
    assert!(
        error.contains("unknown history version"),
        "version 5: {error}"
    );
}

/// E4 (A-4, A-5): the two pins.
#[test]
fn operation_pins() {
    assert_eq!(
        HISTORY_VERSION, 4,
        "the newest written history version is 4"
    );
    assert_eq!(
        MAX_OPERATION_CALL_BYTES, 4096,
        "an operation call retains at most 4096 bytes"
    );
}
