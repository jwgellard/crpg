//! T203a two-keys contract tests: protocol v5 wire core. Written from
//! `tasks/T203.md` (Notation, Shared interface, Wire layouts, T203a Behaviour
//! and Tests) alone, through the public `crpg-net` API. Every byte oracle is
//! hand-derived from the layouts (postcard: raw `u8` and `bool`, LEB128
//! varints, zigzag signed ints, length-prefixed UTF-8); none was produced by
//! running the codec under test.

// `frame_spans` returns a `Vec` of ranges; one-range expectations are the point.
#![allow(clippy::single_range_in_vec_init)]

use std::collections::BTreeMap;

use crpg_core::Ulid;
use crpg_net::codec::{self as c1, CodecError};
use crpg_net::codec_v2 as c2;
use crpg_net::codec_v3 as c3;
use crpg_net::codec_v4 as c4;
use crpg_net::codec_v5 as c5;
use crpg_net::protocol::{
    IntentBody as IntentBodyV1, IntentFrame as IntentFrameV1, LANE_COMBAT, MAX_DELTA_FRAME_BYTES,
    MAX_DELTA_OPS, MAX_INTENT_FRAME_BYTES, SEQ_LAST,
};
use crpg_net::protocol_v2::{IntentBody as IntentBodyV2, IntentFrame as IntentFrameV2};
use crpg_net::protocol_v3::{
    self as p3, AutoPauseToggles, AutoPauseTrigger, ClockFact, DeltaFrame as DeltaFrameV3,
    DeltaOp as DeltaOpV3, EffectFact, EncounterFacts, EncounterMode, FactSet, HostFacts, OrderFact,
    PauseReason, PauseRights, PoolFact, ReceiptStatus as ReceiptStatusV3, RejectionCode, StatFact,
    StatValue, TimelineEntry,
};
use crpg_net::protocol_v4::{
    self as p4, DeltaFrame as DeltaFrameV4, DeltaOp as DeltaOpV4, IntentBody as IntentBodyV4,
    IntentFrame as IntentFrameV4, Point,
};
use crpg_net::protocol_v5::{
    self as p5, Call, DeltaFrame, DeltaOp, IntentBody, IntentFrame, NetId, OperationResult,
    OperationStatus, ReasonId, RefusalCode, WireValue, PROTOCOL_VERSION,
};

// ---------------------------------------------------------------------------
// Helpers and byte oracles.
// ---------------------------------------------------------------------------

const Z16: [u8; 16] = [0; 16];

fn net(n: u64) -> NetId {
    NetId::new(n).expect("fixture net id is nonzero")
}

fn u(n: u128) -> Ulid {
    Ulid::from_u128(n)
}

/// The 26 ASCII bytes of `u(n).to_string()`.
fn ut(n: u128) -> Vec<u8> {
    let text = u(n).to_string();
    assert_eq!(text.len(), 26);
    text.into_bytes()
}

fn varint(mut n: u64) -> Vec<u8> {
    let mut out = Vec::new();
    loop {
        let low = (n & 0x7F) as u8;
        n >>= 7;
        if n == 0 {
            out.push(low);
            return out;
        }
        out.push(low | 0x80);
    }
}

fn cat(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}

/// `hdr` of the contract: version 5, zero epoch, lane 0, seq 1, tick 0,
/// actor 1.
fn hdr() -> Vec<u8> {
    cat(&[&[5], &Z16, &[0, 1, 0, 1]])
}

fn intent_frame(body: IntentBody) -> IntentFrame {
    IntentFrame {
        epoch: Z16,
        lane: 0,
        seq: 1,
        observed_tick: 0,
        actor: net(1),
        body,
    }
}

fn delta_frame(ops: Vec<DeltaOp>) -> DeltaFrame {
    DeltaFrame {
        lane: 0,
        server_tick: 5,
        event_seq: 1,
        ops,
    }
}

fn one_op(op: DeltaOp) -> Vec<u8> {
    c5::encode_delta(&delta_frame(vec![op])).expect("fixture op encodes")
}

fn dec_op(tail: &[u8]) -> Result<DeltaOp, CodecError> {
    let mut bytes = vec![5, 0, 5, 1, 1];
    bytes.extend_from_slice(tail);
    c5::decode_delta(&bytes).map(|frame| frame.ops.into_iter().next().unwrap())
}

fn pt(x: i32, y: i32, z: i32) -> Point {
    Point::new([x, y, z]).expect("point within bounds")
}

/// `[5] Z16 lane seq observed_tick actor tail`, with each header field
/// already in wire bytes.
fn raw_intent(lane: u8, seq: &[u8], tick: &[u8], actor: &[u8], tail: &[u8]) -> Vec<u8> {
    cat(&[&[5], &Z16, &[lane], seq, tick, actor, tail])
}

/// Length-prefixed ULID text of `u(n)`.
fn utext(n: u128) -> Vec<u8> {
    cat(&[&[26u8], &ut(n)])
}

/// The one-argument call used by A5's value fixtures: `a.b` with argument
/// `a`, no target, apply mode.
fn value_frame(value: &[u8]) -> Vec<u8> {
    cat(&[&hdr(), &[7, 0, 3], b"a.b", &[0, 1, 1, 97], value])
}

fn nested_lists(depth: usize, innermost: Vec<WireValue>) -> WireValue {
    assert!(depth >= 1);
    let mut value = WireValue::List(innermost);
    for _ in 1..depth {
        value = WireValue::List(vec![value]);
    }
    value
}

fn assert_intent_round_trip(frame: IntentFrame, bytes: &[u8]) {
    assert_eq!(c5::encode_intent(&frame), Ok(bytes.to_vec()));
    assert_eq!(c5::decode_intent(bytes), Ok(frame));
    let decoded = c5::decode_intent(bytes).expect("fixture decodes");
    assert_eq!(c5::encode_intent(&decoded), Ok(bytes.to_vec()));
}

// ---------------------------------------------------------------------------
// A1 version_gate (A-1)
// ---------------------------------------------------------------------------

#[test]
fn version_gate_contract() {
    for b in [0u8, 1, 2, 3, 4, 6, 129, 130, 145, 161, 255] {
        assert_eq!(
            c5::decode_intent(&[b]),
            Err(CodecError::UnsupportedVersion),
            "intent version byte {b}"
        );
        assert_eq!(
            c5::decode_delta(&[b]),
            Err(CodecError::UnsupportedVersion),
            "delta version byte {b}"
        );
    }
    assert_eq!(PROTOCOL_VERSION, 5);

    // A valid v5 intent (Pause) and a valid v5 delta (one Applied result)
    // are refused with UnsupportedVersion by every older lane-0 decoder.
    let mut intent = hdr();
    intent.push(3);
    let mut delta = vec![5, 0, 5, 1, 1, 23];
    delta.extend_from_slice(&Z16);
    delta.extend_from_slice(&[1, 41, 0]);

    assert_eq!(
        c1::decode_intent(&intent),
        Err(CodecError::UnsupportedVersion)
    );
    assert_eq!(
        c2::decode_intent(&intent),
        Err(CodecError::UnsupportedVersion)
    );
    assert_eq!(
        c3::decode_intent(&intent),
        Err(CodecError::UnsupportedVersion)
    );
    assert_eq!(
        c4::decode_intent(&intent),
        Err(CodecError::UnsupportedVersion)
    );
    assert_eq!(
        c1::decode_delta(&delta),
        Err(CodecError::UnsupportedVersion)
    );
    assert_eq!(
        c2::decode_delta(&delta),
        Err(CodecError::UnsupportedVersion)
    );
    assert_eq!(
        c3::decode_delta(&delta),
        Err(CodecError::UnsupportedVersion)
    );
    assert_eq!(
        c4::decode_delta(&delta),
        Err(CodecError::UnsupportedVersion)
    );
}

// ---------------------------------------------------------------------------
// A2 controls_equal_v4 (A-3)
// ---------------------------------------------------------------------------

#[test]
fn controls_equal_v4_contract() {
    let pause_bytes = cat(&[&hdr(), &[3]]);
    assert_eq!(pause_bytes.len(), 22);
    assert_intent_round_trip(intent_frame(IntentBody::Pause), &pause_bytes);

    let point_a = pt(0, 0, 0);
    let point_b = pt(65_536, 0, -131_072);
    let cases: Vec<(IntentBody, IntentBodyV4)> = vec![
        (IntentBody::Pause, IntentBodyV4::Pause),
        (IntentBody::Unpause, IntentBodyV4::Unpause),
        (
            IntentBody::RequestMode {
                mode: EncounterMode::TurnBased,
            },
            IntentBodyV4::RequestMode {
                mode: EncounterMode::TurnBased,
            },
        ),
        (
            IntentBody::RequestMode {
                mode: EncounterMode::RealTime,
            },
            IntentBodyV4::RequestMode {
                mode: EncounterMode::RealTime,
            },
        ),
        (
            IntentBody::DeclareMove {
                destination: point_a,
            },
            IntentBodyV4::DeclareMove {
                destination: point_a,
            },
        ),
        (
            IntentBody::DeclareMove {
                destination: point_b,
            },
            IntentBodyV4::DeclareMove {
                destination: point_b,
            },
        ),
    ];
    for (five_body, four_body) in cases {
        let five_frame = intent_frame(five_body);
        let four_frame = IntentFrameV4 {
            epoch: Z16,
            lane: 0,
            seq: 1,
            observed_tick: 0,
            actor: net(1),
            body: four_body,
        };
        let five_bytes = c5::encode_intent(&five_frame).expect("v5 control encodes");
        let four_bytes = c4::encode_intent(&four_frame).expect("v4 control encodes");
        assert_eq!(five_bytes[0], 5);
        assert_eq!(four_bytes[0], 4);
        assert_eq!(&five_bytes[1..], &four_bytes[1..]);
        assert_eq!(c5::decode_intent(&five_bytes), Ok(five_frame));
    }
}

// ---------------------------------------------------------------------------
// A3 at20_v5_half (A-3)
// ---------------------------------------------------------------------------

fn body_arm(body: IntentBody) -> u8 {
    match body {
        IntentBody::Pause => 0,
        IntentBody::Unpause => 1,
        IntentBody::RequestMode { .. } => 2,
        IntentBody::DeclareMove { .. } => 3,
        IntentBody::Operation { .. } => 4,
    }
}

#[test]
fn at20_v5_half_contract() {
    assert_eq!(body_arm(IntentBody::Pause), 0);
    for tag in 0..=255u8 {
        let mut bytes = hdr();
        bytes.push(tag);
        let got = c5::decode_intent(&bytes);
        match tag {
            3 => assert_eq!(got, Ok(intent_frame(IntentBody::Pause)), "tag {tag}"),
            4 => assert_eq!(got, Ok(intent_frame(IntentBody::Unpause)), "tag {tag}"),
            5 | 6 | 7 => assert_eq!(got, Err(CodecError::Malformed), "tag {tag}"),
            _ => assert_eq!(got, Err(CodecError::UnknownMessage), "tag {tag}"),
        }
    }
}

// ---------------------------------------------------------------------------
// A4 operation_literal (A-2, A-4)
// ---------------------------------------------------------------------------

#[test]
fn operation_literal_contract() {
    let apply_call = Call {
        id: "rest.take".to_owned(),
        target: None,
        args: BTreeMap::new(),
    };
    let apply_bytes = cat(&[&hdr(), &[7, 0, 9], b"rest.take", &[0, 0]]);
    assert_eq!(apply_bytes.len(), 35);
    let apply_frame = intent_frame(IntentBody::Operation {
        call: apply_call.clone(),
        preview: false,
    });
    assert_intent_round_trip(apply_frame, &apply_bytes);

    let preview_bytes = cat(&[&hdr(), &[7, 1, 9], b"rest.take", &[0, 0]]);
    let preview_frame = intent_frame(IntentBody::Operation {
        call: apply_call,
        preview: true,
    });
    assert_intent_round_trip(preview_frame, &preview_bytes);
    assert_eq!(preview_bytes[22], 1);

    let mode_two = cat(&[&hdr(), &[7, 2, 9], b"rest.take", &[0, 0]]);
    assert_eq!(
        c5::decode_intent(&mode_two),
        Err(CodecError::UnknownMessage)
    );

    let use_ability_call = Call {
        id: "combat.use_ability".to_owned(),
        target: Some(net(9)),
        args: BTreeMap::from([("ability".to_owned(), WireValue::ObjectRef(u(9)))]),
    };
    let use_ability_bytes = cat(&[
        &hdr(),
        &[7, 0, 18],
        b"combat.use_ability",
        &[1, 9, 1, 7],
        b"ability",
        &[5, 26],
        &ut(9),
    ]);
    let use_ability_frame = intent_frame(IntentBody::Operation {
        call: use_ability_call,
        preview: false,
    });
    assert_intent_round_trip(use_ability_frame, &use_ability_bytes);
}

// ---------------------------------------------------------------------------
// A5 values (A-5)
// ---------------------------------------------------------------------------

fn value_call(value: WireValue) -> Call {
    Call {
        id: "a.b".to_owned(),
        target: None,
        args: BTreeMap::from([("a".to_owned(), value)]),
    }
}

fn value_operation(value: WireValue) -> IntentFrame {
    intent_frame(IntentBody::Operation {
        call: value_call(value),
        preview: false,
    })
}

#[test]
fn values_contract() {
    let cases: Vec<(WireValue, Vec<u8>)> = vec![
        (WireValue::Bool(true), vec![0, 1]),
        (WireValue::Integer(-2), vec![1, 3]),
        (WireValue::Unsigned(300), vec![2, 172, 2]),
        (WireValue::Fixed(-1), vec![3, 1]),
        (WireValue::Text("hi".to_owned()), vec![4, 2, 104, 105]),
        (
            WireValue::List(vec![WireValue::Bool(false)]),
            vec![6, 1, 0, 0],
        ),
        (
            WireValue::Map(BTreeMap::from([("a".to_owned(), WireValue::Unsigned(1))])),
            vec![7, 1, 1, 97, 2, 1],
        ),
        (WireValue::ObjectRef(u(9)), cat(&[&[5], &utext(9)])),
    ];
    for (value, bytes) in cases {
        assert_eq!(p5::check_value(&value), Ok(()));
        assert_intent_round_trip(value_operation(value), &value_frame(&bytes));
    }

    assert_eq!(
        c5::decode_intent(&value_frame(&[8])),
        Err(CodecError::UnknownMessage)
    );

    let ascending = cat(&[&[7, 2, 1, 97, 2, 1, 1, 98, 2, 1]]);
    let ascending_value = WireValue::Map(BTreeMap::from([
        ("a".to_owned(), WireValue::Unsigned(1)),
        ("b".to_owned(), WireValue::Unsigned(1)),
    ]));
    assert_eq!(
        c5::decode_intent(&value_frame(&ascending)),
        Ok(value_operation(ascending_value))
    );
    let descending = cat(&[&[7, 2, 1, 98, 2, 1, 1, 97, 2, 1]]);
    assert_eq!(
        c5::decode_intent(&value_frame(&descending)),
        Err(CodecError::Malformed)
    );
    let equal = cat(&[&[7, 2, 1, 97, 2, 1, 1, 97, 2, 1]]);
    assert_eq!(
        c5::decode_intent(&value_frame(&equal)),
        Err(CodecError::Malformed)
    );

    // Reading 4: check_value is the path where the value bounds fit in full.
    assert_eq!(p5::check_value(&WireValue::Text("a".repeat(4096))), Ok(()));
    assert_eq!(
        p5::check_value(&WireValue::Text("a".repeat(4097))),
        Err(CodecError::LimitExceeded)
    );
    let list_ok = WireValue::List(vec![WireValue::Bool(false); 4095]);
    let list_big = WireValue::List(vec![WireValue::Bool(false); 4096]);
    assert_eq!(p5::check_value(&list_ok), Ok(()));
    assert_eq!(p5::check_value(&list_big), Err(CodecError::LimitExceeded));
    assert_eq!(p5::check_value(&nested_lists(32, Vec::new())), Ok(()));
    assert_eq!(
        p5::check_value(&nested_lists(32, vec![WireValue::Bool(false)])),
        Err(CodecError::LimitExceeded)
    );

    // The same depth and node bounds through decode_intent, with the body
    // absent, so a decoder that reads before checking fails the pair.
    let mut depth_ok = Vec::new();
    for _ in 0..31 {
        depth_ok.extend_from_slice(&[6, 1]);
    }
    depth_ok.extend_from_slice(&[6, 0]);
    assert_eq!(
        c5::decode_intent(&value_frame(&depth_ok)),
        Ok(value_operation(nested_lists(32, Vec::new())))
    );
    let mut depth_bad = Vec::new();
    for _ in 0..32 {
        depth_bad.extend_from_slice(&[6, 1]);
    }
    depth_bad.extend_from_slice(&[0, 0]);
    assert_eq!(
        c5::decode_intent(&value_frame(&depth_bad)),
        Err(CodecError::LimitExceeded)
    );
    assert_eq!(
        c5::decode_intent(&value_frame(&[4, 0x81, 0x20])),
        Err(CodecError::LimitExceeded)
    );
    assert_eq!(
        c5::decode_intent(&value_frame(&[4, 0x80, 0x20])),
        Err(CodecError::Malformed)
    );
    assert_eq!(
        c5::decode_intent(&value_frame(&[6, 0x80, 0x20])),
        Err(CodecError::LimitExceeded)
    );
    assert_eq!(
        c5::decode_intent(&value_frame(&[6, 0xFF, 0x1F])),
        Err(CodecError::Malformed)
    );
}
