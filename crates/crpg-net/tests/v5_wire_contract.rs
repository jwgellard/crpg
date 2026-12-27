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
use crpg_net::protocol::{MAX_DELTA_FRAME_BYTES, MAX_DELTA_OPS, MAX_INTENT_FRAME_BYTES, SEQ_LAST};
use crpg_net::protocol_v3::{
    AutoPauseToggles, AutoPauseTrigger, ClockFact, DeltaOp as DeltaOpV3, EffectFact,
    EncounterFacts, EncounterMode, FactSet, HostFacts, OrderFact, PauseReason, PauseRights,
    PoolFact, ReceiptStatus as ReceiptStatusV3, RejectionCode, StatFact, StatValue, TimelineEntry,
};
use crpg_net::protocol_v4::{
    DeltaFrame as DeltaFrameV4, DeltaOp as DeltaOpV4, IntentBody as IntentBodyV4,
    IntentFrame as IntentFrameV4, Point, PositionFact,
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

fn nested_maps(depth: usize, innermost: BTreeMap<String, WireValue>) -> WireValue {
    assert!(depth >= 1);
    let mut value = WireValue::Map(innermost);
    for _ in 1..depth {
        value = WireValue::Map(BTreeMap::from([("a".to_owned(), value)]));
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
            5..=7 => assert_eq!(got, Err(CodecError::Malformed), "tag {tag}"),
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

    for mode in 2..=255u8 {
        let bad_mode = cat(&[&hdr(), &[7, mode, 9], b"rest.take", &[0, 0]]);
        assert_eq!(
            c5::decode_intent(&bad_mode),
            Err(CodecError::UnknownMessage),
            "mode {mode}"
        );
    }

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

    // Invalid UTF-8 and ULID text bounds.
    assert_eq!(
        c5::decode_intent(&value_frame(&[4, 1, 0xFF])),
        Err(CodecError::Malformed)
    );
    assert_eq!(
        c5::decode_intent(&value_frame(&[7, 1, 1, 0xFF, 2, 1])),
        Err(CodecError::Malformed)
    );
    assert_eq!(
        c5::decode_intent(&value_frame(&[5, 0x81, 0x02])),
        Err(CodecError::LimitExceeded)
    );
    let ulid_256 = cat(&[&[5, 0x80, 0x02], &vec![b'U'; 256]]);
    assert_eq!(
        c5::decode_intent(&value_frame(&ulid_256)),
        Err(CodecError::Malformed)
    );
    assert_eq!(
        c5::decode_intent(&value_frame(&[5, 1, 85])),
        Err(CodecError::Malformed)
    );

    // A map at depth 32 is bounded like a list.
    assert_eq!(p5::check_value(&nested_maps(32, BTreeMap::new())), Ok(()));
    assert_eq!(
        p5::check_value(&nested_maps(
            32,
            BTreeMap::from([("a".to_owned(), WireValue::Bool(false))])
        )),
        Err(CodecError::LimitExceeded)
    );
    let mut map_depth_ok = Vec::new();
    for _ in 0..31 {
        map_depth_ok.extend_from_slice(&[7, 1, 1, 97]);
    }
    map_depth_ok.extend_from_slice(&[7, 0]);
    assert_eq!(
        c5::decode_intent(&value_frame(&map_depth_ok)),
        Ok(value_operation(nested_maps(32, BTreeMap::new())))
    );
    let mut map_depth_bad = Vec::new();
    for _ in 0..32 {
        map_depth_bad.extend_from_slice(&[7, 1, 1, 97]);
    }
    map_depth_bad.extend_from_slice(&[0, 0]);
    assert_eq!(
        c5::decode_intent(&value_frame(&map_depth_bad)),
        Err(CodecError::LimitExceeded)
    );
}

// ---------------------------------------------------------------------------
// A6 call_bounds (A-4)
// ---------------------------------------------------------------------------

/// Length-prefixed UTF-8 string.
fn string_bytes(text: &str) -> Vec<u8> {
    cat(&[&varint(text.len() as u64), text.as_bytes()])
}

/// Call oracle from the wire layout: id string, target flag then varint,
/// arg count varint, each name string and raw value bytes.
fn call_oracle(id: &str, target: Option<u64>, args: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = string_bytes(id);
    match target {
        None => out.push(0),
        Some(n) => {
            out.push(1);
            out.extend(varint(n));
        }
    }
    out.extend(varint(args.len() as u64));
    for (name, value) in args {
        out.extend(string_bytes(name));
        out.extend_from_slice(value);
    }
    out
}

fn call_frame(call_bytes: &[u8]) -> Vec<u8> {
    cat(&[&hdr(), &[7, 0], call_bytes])
}

fn big(n: usize) -> Call {
    Call {
        id: "test.big".to_owned(),
        target: None,
        args: BTreeMap::from([("t".to_owned(), WireValue::Text("a".repeat(n)))]),
    }
}

fn big_oracle(n: usize) -> Vec<u8> {
    cat(&[
        &[8],
        b"test.big",
        &[0, 1, 1, 116, 4],
        &varint(n as u64),
        &vec![b'a'; n],
    ])
}

const LAST64: [u8; 10] = [0xFE, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x01];
const MAX64: [u8; 10] = [0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x01];

/// The 48-byte worst header before the body tag: version 5, Z16, lane 0,
/// `SEQ_LAST`, `u64::MAX`, `net(u64::MAX)`.
fn worst_prefix() -> Vec<u8> {
    cat(&[&[5], &Z16, &[0], &LAST64, &MAX64, &MAX64])
}

#[test]
fn call_bounds_contract() {
    let id256 = "a".repeat(256);
    let call256 = Call {
        id: id256,
        target: None,
        args: BTreeMap::new(),
    };
    assert_eq!(p5::check_call(&call256), Ok(()));
    assert_eq!(c5::call_len(&call256), Ok(260));
    let frame256 = intent_frame(IntentBody::Operation {
        call: call256.clone(),
        preview: false,
    });
    let bytes256 = c5::encode_intent(&frame256).expect("256-byte id encodes");
    assert_eq!(c5::decode_intent(&bytes256), Ok(frame256));

    let name256 = Call {
        id: "a.b".to_owned(),
        target: None,
        args: BTreeMap::from([("a".repeat(256), WireValue::Bool(true))]),
    };
    assert_eq!(p5::check_call(&name256), Ok(()));
    let name256_frame = intent_frame(IntentBody::Operation {
        call: name256,
        preview: false,
    });
    let name256_bytes = c5::encode_intent(&name256_frame).expect("256-byte name encodes");
    assert_eq!(c5::decode_intent(&name256_bytes), Ok(name256_frame));
    let name257 = Call {
        id: "a.b".to_owned(),
        target: None,
        args: BTreeMap::from([("a".repeat(257), WireValue::Bool(true))]),
    };
    assert_eq!(p5::check_call(&name257), Err(CodecError::LimitExceeded));
    assert_eq!(
        c5::encode_intent(&intent_frame(IntentBody::Operation {
            call: name257,
            preview: false,
        })),
        Err(CodecError::LimitExceeded)
    );
    let name_no_body_257 = cat(&[&hdr(), &[7, 0], &string_bytes("a.b"), &[0, 1, 0x81, 0x02]]);
    assert_eq!(
        c5::decode_intent(&name_no_body_257),
        Err(CodecError::LimitExceeded)
    );
    let name_no_body_256 = cat(&[&hdr(), &[7, 0], &string_bytes("a.b"), &[0, 1, 0x80, 0x02]]);
    assert_eq!(
        c5::decode_intent(&name_no_body_256),
        Err(CodecError::Malformed)
    );

    let call257 = Call {
        id: "a".repeat(257),
        target: None,
        args: BTreeMap::new(),
    };
    assert_eq!(p5::check_call(&call257), Err(CodecError::LimitExceeded));
    assert_eq!(c5::call_len(&call257), Err(CodecError::LimitExceeded));
    let frame257 = intent_frame(IntentBody::Operation {
        call: call257,
        preview: false,
    });
    assert_eq!(c5::encode_intent(&frame257), Err(CodecError::LimitExceeded));
    let raw257 = cat(&[&hdr(), &[7, 0, 0x81, 0x02], &vec![b'a'; 257], &[0, 0]]);
    assert_eq!(c5::decode_intent(&raw257), Err(CodecError::LimitExceeded));

    let weird_ids: Vec<String> = vec![
        String::new(),
        "1bad".to_owned(),
        "Bad.Id".to_owned(),
        "no_dot".to_owned(),
        "a b".to_owned(),
        "a".repeat(65),
    ];
    for id in weird_ids {
        let call = Call {
            id,
            target: None,
            args: BTreeMap::new(),
        };
        assert_eq!(p5::check_call(&call), Ok(()));
        let frame = intent_frame(IntentBody::Operation {
            call,
            preview: false,
        });
        let bytes = c5::encode_intent(&frame).expect("weird id encodes");
        assert_eq!(c5::decode_intent(&bytes), Ok(frame));
    }

    let raw_target_zero = cat(&[&string_bytes("a.b"), &[1, 0, 0]]);
    assert_eq!(
        c5::decode_intent(&call_frame(&raw_target_zero)),
        Err(CodecError::Malformed)
    );
    let raw_target_one = cat(&[&string_bytes("a.b"), &[1, 9, 0]]);
    let target_one_call = Call {
        id: "a.b".to_owned(),
        target: Some(net(9)),
        args: BTreeMap::new(),
    };
    assert_eq!(p5::check_call(&target_one_call), Ok(()));
    assert_eq!(
        c5::decode_intent(&call_frame(&raw_target_one)),
        Ok(intent_frame(IntentBody::Operation {
            call: target_one_call.clone(),
            preview: false,
        }))
    );
    assert_eq!(c5::call_len(&target_one_call), Ok(raw_target_one.len()));

    let ab_call = Call {
        id: "a.b".to_owned(),
        target: None,
        args: BTreeMap::from([
            ("a".to_owned(), WireValue::Bool(true)),
            ("b".to_owned(), WireValue::Bool(false)),
        ]),
    };
    let ab_oracle = call_oracle("a.b", None, &[("a", &[0, 1]), ("b", &[0, 0])]);
    assert_eq!(p5::check_call(&ab_call), Ok(()));
    assert_eq!(c5::call_len(&ab_call), Ok(ab_oracle.len()));
    assert_eq!(
        c5::decode_intent(&call_frame(&ab_oracle)),
        Ok(intent_frame(IntentBody::Operation {
            call: ab_call.clone(),
            preview: false,
        }))
    );
    let frame = intent_frame(IntentBody::Operation {
        call: ab_call,
        preview: false,
    });
    assert_eq!(c5::encode_intent(&frame), Ok(call_frame(&ab_oracle)));

    let desc = call_oracle("a.b", None, &[("b", &[2, 1]), ("a", &[2, 1])]);
    assert_eq!(
        c5::decode_intent(&call_frame(&desc)),
        Err(CodecError::Malformed)
    );
    let same = call_oracle("a.b", None, &[("a", &[2, 1]), ("a", &[2, 1])]);
    assert_eq!(
        c5::decode_intent(&call_frame(&same)),
        Err(CodecError::Malformed)
    );

    let map_256: BTreeMap<String, WireValue> = (0..256)
        .map(|i| (format!("a{i:03}"), WireValue::Bool(false)))
        .collect();
    let call_256_args = Call {
        id: "a.b".to_owned(),
        target: None,
        args: map_256,
    };
    assert_eq!(p5::check_call(&call_256_args), Ok(()));
    let frame_256_args = intent_frame(IntentBody::Operation {
        call: call_256_args.clone(),
        preview: false,
    });
    let bytes_256_args = c5::encode_intent(&frame_256_args).expect("256 args fit");
    assert_eq!(c5::decode_intent(&bytes_256_args), Ok(frame_256_args));

    let mut map_257 = call_256_args.args.clone();
    map_257.insert("a256".to_owned(), WireValue::Bool(false));
    let call_257_args = Call {
        id: "a.b".to_owned(),
        target: None,
        args: map_257,
    };
    assert_eq!(
        p5::check_call(&call_257_args),
        Err(CodecError::LimitExceeded)
    );

    let no_body_257 = cat(&[&hdr(), &[7, 0, 3], b"a.b", &[0, 0x81, 0x02]]);
    assert_eq!(
        c5::decode_intent(&no_body_257),
        Err(CodecError::LimitExceeded)
    );
    let no_body_256 = cat(&[&hdr(), &[7, 0, 3], b"a.b", &[0, 0x80, 0x02]]);
    assert_eq!(c5::decode_intent(&no_body_256), Err(CodecError::Malformed));

    // The call bound: 4,046 bytes is the cap.
    assert_eq!(varint(4030), vec![0xBE, 0x1F]);
    assert_eq!(varint(4031), vec![0xBF, 0x1F]);
    assert_eq!(big_oracle(4030).len(), 4046);
    assert_eq!(big_oracle(4031).len(), 4047);
    assert_eq!(c5::call_len(&big(4030)), Ok(4046));
    assert_eq!(p5::check_call(&big(4030)), Ok(()));
    let big_ok_frame = intent_frame(IntentBody::Operation {
        call: big(4030),
        preview: false,
    });
    let big_ok_hdr_bytes = c5::encode_intent(&big_ok_frame).expect("4069-byte frame encodes");
    assert_eq!(big_ok_hdr_bytes, cat(&[&hdr(), &[7, 0], &big_oracle(4030)]));
    assert_eq!(big_ok_hdr_bytes.len(), 4069);
    assert_eq!(
        c5::decode_intent(&big_ok_hdr_bytes),
        Ok(big_ok_frame.clone())
    );

    let worst_frame = IntentFrame {
        epoch: Z16,
        lane: 0,
        seq: SEQ_LAST,
        observed_tick: u64::MAX,
        actor: net(u64::MAX),
        body: IntentBody::Operation {
            call: big(4030),
            preview: false,
        },
    };
    let worst_bytes = c5::encode_intent(&worst_frame).expect("4096-byte frame encodes");
    assert_eq!(worst_bytes.len(), 4096);
    assert_eq!(
        worst_bytes,
        cat(&[&worst_prefix(), &[7, 0], &big_oracle(4030)])
    );
    assert_eq!(c5::decode_intent(&worst_bytes), Ok(worst_frame));

    let big_bad = big(4031);
    assert_eq!(c5::call_len(&big_bad), Err(CodecError::LimitExceeded));
    assert_eq!(p5::check_call(&big_bad), Err(CodecError::LimitExceeded));
    for frame in [
        intent_frame(IntentBody::Operation {
            call: big(4031),
            preview: false,
        }),
        IntentFrame {
            epoch: Z16,
            lane: 0,
            seq: SEQ_LAST,
            observed_tick: u64::MAX,
            actor: net(u64::MAX),
            body: IntentBody::Operation {
                call: big(4031),
                preview: false,
            },
        },
    ] {
        assert_eq!(c5::encode_intent(&frame), Err(CodecError::LimitExceeded));
    }
    let hdr_4031 = cat(&[&hdr(), &[7, 0], &big_oracle(4031)]);
    assert_eq!(hdr_4031.len(), 4070);
    assert_eq!(c5::decode_intent(&hdr_4031), Err(CodecError::LimitExceeded));
    let worst_4031 = cat(&[&worst_prefix(), &[7, 0], &big_oracle(4031)]);
    assert_eq!(worst_4031.len(), 4097);
    assert_eq!(
        c5::decode_intent(&worst_4031),
        Err(CodecError::FrameTooLarge)
    );
    let mut wrong_version = worst_4031.clone();
    wrong_version[0] = 4;
    assert_eq!(
        c5::decode_intent(&wrong_version),
        Err(CodecError::FrameTooLarge)
    );
}

// ---------------------------------------------------------------------------
// A7 results (A-6)
// ---------------------------------------------------------------------------

fn result_bytes(seq: &[u8], tick: &[u8], status: &[u8]) -> Vec<u8> {
    cat(&[&[23], &Z16, seq, tick, status])
}

#[test]
fn results_contract() {
    let applied_bytes = cat(&[&[5, 0, 5, 1, 1, 23], &Z16, &[1, 41, 0]]);
    let applied_frame = delta_frame(vec![DeltaOp::OperationResult(OperationResult {
        epoch: Z16,
        seq: 1,
        tick: 41,
        status: OperationStatus::Applied,
    })]);
    assert_eq!(c5::encode_delta(&applied_frame), Ok(applied_bytes.clone()));
    assert_eq!(c5::decode_delta(&applied_bytes), Ok(applied_frame));

    let codes = [
        RefusalCode::BadOperationId,
        RefusalCode::UnknownOperation,
        RefusalCode::Arguments,
        RefusalCode::CallTooLarge,
        RefusalCode::Target,
        RefusalCode::Authority,
        RefusalCode::Precondition,
        RefusalCode::Run,
        RefusalCode::Budget,
        RefusalCode::NotAllowedChange,
        RefusalCode::Commit,
    ];
    let steps = [1u8, 1, 2, 2, 2, 3, 4, 5, 5, 6, 7];
    for raw in 1..=11u8 {
        let code = RefusalCode::from_u8(raw).expect("code 1..=11");
        assert_eq!(code, codes[usize::from(raw - 1)]);
        assert_eq!(code.as_u8(), raw);
        assert_eq!(code.step(), steps[usize::from(raw - 1)]);
        let result = OperationResult {
            epoch: Z16,
            seq: 1,
            tick: 41,
            status: OperationStatus::Refused { code, reason: None },
        };
        let op = DeltaOp::OperationResult(result.clone());
        let bytes = one_op(op.clone());
        let expected_tail = result_bytes(&[1], &[41], &[1, raw, 0]);
        assert_eq!(
            bytes,
            cat(&[&[5, 0, 5, 1, 1], &expected_tail]),
            "code {raw}"
        );
        assert_eq!(dec_op(&expected_tail), Ok(op.clone()), "code {raw}");
        assert_eq!(
            c5::decode_delta(&bytes),
            Ok(delta_frame(vec![op])),
            "code {raw}"
        );
    }
    for raw in 0..=255u8 {
        let expected = if (1..=11).contains(&raw) {
            Some(codes[usize::from(raw - 1)])
        } else {
            None
        };
        assert_eq!(RefusalCode::from_u8(raw), expected, "raw {raw}");
    }

    let reason = ReasonId::new("rest.in_encounter").expect("A1.1 reason");
    assert_eq!(reason.as_str(), "rest.in_encounter");
    let precondition_reason = DeltaOp::OperationResult(OperationResult {
        epoch: Z16,
        seq: 1,
        tick: 41,
        status: OperationStatus::Refused {
            code: RefusalCode::Precondition,
            reason: Some(reason.clone()),
        },
    });
    let tail7 = cat(&[&[23], &Z16, &[1, 41, 1, 7, 1, 17], b"rest.in_encounter"]);
    assert_eq!(
        one_op(precondition_reason.clone()),
        cat(&[&[5, 0, 5, 1, 1], &tail7])
    );
    assert_eq!(dec_op(&tail7), Ok(precondition_reason));

    let run_reason = DeltaOp::OperationResult(OperationResult {
        epoch: Z16,
        seq: 1,
        tick: 41,
        status: OperationStatus::Refused {
            code: RefusalCode::Run,
            reason: Some(reason.clone()),
        },
    });
    let tail8 = cat(&[&[23], &Z16, &[1, 41, 1, 8, 1, 17], b"rest.in_encounter"]);
    assert_eq!(dec_op(&tail8), Ok(run_reason.clone()));
    assert_eq!(one_op(run_reason), cat(&[&[5, 0, 5, 1, 1], &tail8]));

    let budget_reason = OperationResult {
        epoch: Z16,
        seq: 1,
        tick: 41,
        status: OperationStatus::Refused {
            code: RefusalCode::Budget,
            reason: Some(reason),
        },
    };
    assert_eq!(
        c5::encode_delta(&delta_frame(vec![DeltaOp::OperationResult(budget_reason)])),
        Err(CodecError::Malformed)
    );
    let tail9 = cat(&[&[23], &Z16, &[1, 41, 1, 9, 1, 17], b"rest.in_encounter"]);
    assert_eq!(dec_op(&tail9), Err(CodecError::Malformed));
    let tail6 = cat(&[&[23], &Z16, &[1, 41, 1, 6, 1, 17], b"rest.in_encounter"]);
    assert_eq!(dec_op(&tail6), Err(CodecError::Malformed));

    for raw in [0u8, 12, 255] {
        let tail = result_bytes(&[1], &[41], &[1, raw, 0]);
        assert_eq!(dec_op(&tail), Err(CodecError::UnknownMessage), "code {raw}");
    }
    assert_eq!(
        dec_op(&result_bytes(&[1], &[41], &[2])),
        Err(CodecError::UnknownMessage)
    );
    for seq in [0u64, u64::MAX] {
        let result = OperationResult {
            epoch: Z16,
            seq,
            tick: 41,
            status: OperationStatus::Applied,
        };
        assert_eq!(
            c5::encode_delta(&delta_frame(vec![DeltaOp::OperationResult(result)])),
            Err(CodecError::Malformed),
            "seq {seq}"
        );
        let tail = result_bytes(&varint(seq), &[41], &[0]);
        assert_eq!(dec_op(&tail), Err(CodecError::Malformed), "seq {seq}");
    }

    for bad in ["rest", "Rest.take", "a.b.c", "rest.in encounter"] {
        assert_eq!(
            ReasonId::new(bad),
            Err(CodecError::Malformed),
            "reason {bad:?}"
        );
        let tail = cat(&[&[23], &Z16, &[1, 41, 1, 7, 1], &string_bytes(bad)]);
        assert_eq!(dec_op(&tail), Err(CodecError::Malformed), "reason {bad:?}");
    }
    let too_long = format!("{}.{}", "a".repeat(32), "b".repeat(32));
    assert_eq!(too_long.len(), 65);
    assert_eq!(ReasonId::new(&too_long), Err(CodecError::LimitExceeded));
    let tail65 = cat(&[&[23], &Z16, &[1, 41, 1, 7, 1], &string_bytes(&too_long)]);
    assert_eq!(dec_op(&tail65), Err(CodecError::LimitExceeded));

    let valid_max = format!("{}.{}", "a".repeat(32), "b".repeat(31));
    assert_eq!(valid_max.len(), 64);
    assert_eq!(
        ReasonId::new(&valid_max).map(|r| r.as_str().to_owned()),
        Ok(valid_max.clone())
    );
    for bad in ["a.B", "1a.b", "_a.b", "a.1b", "a._b", "a.", ".a", "a..b"] {
        assert_eq!(
            ReasonId::new(bad),
            Err(CodecError::Malformed),
            "grammar {bad:?}"
        );
    }
    for good in ["a.b", "a_b.c1", "a1.b_2"] {
        assert_eq!(
            ReasonId::new(good).map(|r| r.as_str().to_owned()),
            Ok(good.to_owned())
        );
    }
    let tail_flag2 = cat(&[&[23], &Z16, &[1, 41, 1, 7, 2]]);
    assert_eq!(dec_op(&tail_flag2), Err(CodecError::Malformed));

    let reason_65_no_body = cat(&[&[23], &Z16, &[1, 41, 1, 7, 1, 65]]);
    assert_eq!(dec_op(&reason_65_no_body), Err(CodecError::LimitExceeded));
    let reason_64_no_body = cat(&[&[23], &Z16, &[1, 41, 1, 7, 1, 64]]);
    assert_eq!(dec_op(&reason_64_no_body), Err(CodecError::Malformed));
}

// ---------------------------------------------------------------------------
// A8 wrap_is_v4 (A-7, A-8)
// ---------------------------------------------------------------------------

fn v3_receipt(seq: u64, status: ReceiptStatusV3) -> DeltaOpV3 {
    DeltaOpV3::Receipt {
        epoch: Z16,
        lane: 0,
        seq,
        processed_tick: 100,
        status,
    }
}

fn action_resolved(outcome: &str) -> DeltaOpV3 {
    DeltaOpV3::ActionResolved {
        actor: net(1),
        target: net(2),
        ability: u(1),
        outcome: outcome.to_owned(),
        damage: 7,
    }
}

fn v3_clock(paused: Option<Option<PauseReason>>) -> DeltaOpV3 {
    DeltaOpV3::Clock { paused }
}

fn v3_host(
    pause: bool,
    unpause: bool,
    auto_pause: Option<AutoPauseToggles>,
    turn_timer_ms: Option<Option<u32>>,
) -> DeltaOpV3 {
    DeltaOpV3::HostFacts(HostFacts {
        rights: PauseRights { pause, unpause },
        auto_pause,
        turn_timer_ms,
    })
}

fn v3_timeline(entries: &[(i32, u64)]) -> DeltaOpV3 {
    DeltaOpV3::Timeline {
        entries: Some(
            entries
                .iter()
                .map(|&(key, entity)| TimelineEntry {
                    key,
                    entity: net(entity),
                })
                .collect(),
        ),
    }
}

fn full_fact_set() -> FactSet {
    FactSet {
        pools: Some(vec![PoolFact {
            pool: u(1),
            current: 2,
            max: 3,
        }]),
        effects: Some(vec![EffectFact {
            effect: u(2),
            expires_round: 4,
        }]),
        order: Some(Some(OrderFact {
            ability: u(3),
            target: net(1),
            repeat: true,
        })),
        stats: Some(vec![
            StatFact {
                name: "might".to_owned(),
                value: StatValue::Int(4),
            },
            StatFact {
                name: "reach".to_owned(),
                value: StatValue::Fixed(98_304),
            },
        ]),
        tags: Some(vec!["undead".to_owned()]),
    }
}

fn encounter_full() -> EncounterFacts {
    EncounterFacts {
        mode: Some(EncounterMode::TurnBased),
        pending_mode: Some(Some(EncounterMode::RealTime)),
        clock: Some(Some(ClockFact {
            round_ticks: 120,
            elapsed: 240,
        })),
    }
}

/// Every v3 op of `tests/v4_wire.rs`'s literal fixtures.
fn v4_literal_ops() -> Vec<DeltaOpV4> {
    let receipt_tail = |status_code: ReceiptStatusV3| v3_receipt(1, status_code);
    let mut ops: Vec<DeltaOpV3> = vec![
        DeltaOpV3::EntityEnter { entity: net(1) },
        DeltaOpV3::EntityLeave { entity: net(1) },
        DeltaOpV3::Spawned { entity: net(1) },
        DeltaOpV3::Despawned { entity: net(1) },
        DeltaOpV3::Died { entity: net(1) },
        DeltaOpV3::Health {
            entity: net(1),
            health: 10,
            max_health: 10,
            dead: false,
        },
        DeltaOpV3::Turn {
            active: None,
            round: 5,
        },
        DeltaOpV3::Turn {
            active: Some(net(1)),
            round: 5,
        },
        receipt_tail(ReceiptStatusV3::Applied),
        receipt_tail(ReceiptStatusV3::Rejected(RejectionCode::ModeUnsupported)),
        receipt_tail(ReceiptStatusV3::Rejected(RejectionCode::NoPauseRight)),
        action_resolved("success"),
        DeltaOpV3::TurnStarted {
            actor: net(1),
            round: 3,
        },
        DeltaOpV3::EncounterEnded {
            encounter: u(1),
            round: 3,
        },
        DeltaOpV3::RoundStarted { round: 3 },
        DeltaOpV3::ModeChanged {
            mode: EncounterMode::RealTime,
            round: 2,
        },
        DeltaOpV3::OrderEnded { actor: net(2) },
        DeltaOpV3::Joined { entity: net(2) },
        DeltaOpV3::Left { entity: net(2) },
        DeltaOpV3::RoundStarted { round: u64::MAX },
        v3_clock(None),
        v3_clock(Some(None)),
        v3_clock(Some(Some(PauseReason::Player))),
        v3_clock(Some(Some(PauseReason::Auto(AutoPauseTrigger::OrderEnded)))),
        v3_clock(Some(Some(PauseReason::Operator))),
        v3_clock(Some(Some(PauseReason::Restore))),
        v3_host(true, true, None, None),
        v3_host(
            true,
            true,
            Some(AutoPauseToggles::from_bits(0x1F).expect("bits")),
            Some(Some(30_000)),
        ),
        v3_host(true, true, None, Some(None)),
        v3_host(true, true, None, Some(Some(u32::MAX))),
        DeltaOpV3::Encounter(EncounterFacts::default()),
        DeltaOpV3::Encounter(encounter_full()),
        DeltaOpV3::Timeline { entries: None },
        DeltaOpV3::Timeline {
            entries: Some(vec![]),
        },
        v3_timeline(&[(-1, 2), (-1, 1), (5, 3)]),
        v3_timeline(&[(i32::MIN, 2), (i32::MAX, 3)]),
        DeltaOpV3::EntityFacts {
            entity: net(2),
            facts: FactSet::default(),
        },
        DeltaOpV3::EntityFacts {
            entity: net(2),
            facts: full_fact_set(),
        },
    ];
    let mut out: Vec<DeltaOpV4> = ops.drain(..).map(DeltaOpV4::V3).collect();
    let pa = pt(0, 0, 0);
    let pb = pt(65_536, 0, -131_072);
    out.push(DeltaOpV4::Moved {
        entity: net(2),
        points: vec![pa, pt(65_536, 0, 0)],
    });
    out.push(DeltaOpV4::Moved {
        entity: net(2),
        points: vec![pa, pt(0, 0, 1)],
    });
    out.push(DeltaOpV4::Moved {
        entity: net(2),
        points: vec![pa, pt(1, 0, 0), pa],
    });
    out.push(DeltaOpV4::Position {
        entity: net(2),
        position: Some(PositionFact {
            point: pb,
            moving: true,
        }),
    });
    out.push(DeltaOpV4::Position {
        entity: net(2),
        position: Some(PositionFact {
            point: pb,
            moving: false,
        }),
    });
    out.push(DeltaOpV4::Position {
        entity: net(2),
        position: None,
    });
    out
}

#[test]
fn wrap_is_v4_contract() {
    for op in v4_literal_ops() {
        let four_frame = DeltaFrameV4 {
            lane: 0,
            server_tick: 5,
            event_seq: 1,
            ops: vec![op.clone()],
        };
        let five_frame = delta_frame(vec![DeltaOp::V4(op.clone())]);
        let four_bytes = c4::encode_delta(&four_frame).expect("v4 fixture encodes");
        let five_bytes = c5::encode_delta(&five_frame).expect("v5 fixture encodes");
        assert_eq!(four_bytes[0], 4);
        assert_eq!(five_bytes[0], 5);
        assert_eq!(&five_bytes[1..], &four_bytes[1..]);
        assert_eq!(c5::decode_delta(&five_bytes), Ok(five_frame));
    }

    for tag in [29u8, 255] {
        assert_eq!(
            c5::decode_delta(&[5, 0, 5, 1, 1, tag]),
            Err(CodecError::UnknownMessage),
            "tag {tag}"
        );
    }

    assert_eq!(MAX_DELTA_OPS, 256);
    let enter_v4 = DeltaOpV4::V3(DeltaOpV3::EntityEnter { entity: net(1) });
    let v4_ops: Vec<DeltaOpV4> = (0..257).map(|_| enter_v4.clone()).collect();
    let v5_ops: Vec<DeltaOp> = v4_ops.iter().cloned().map(DeltaOp::V4).collect();
    assert_eq!(c5::frame_spans(&v5_ops), Ok(vec![0..256, 256..257]));
    assert_eq!(c5::frame_spans(&v5_ops), c4::frame_spans(&v4_ops));

    let ops_257: Vec<DeltaOp> = (0..257).map(|_| DeltaOp::V4(enter_v4.clone())).collect();
    assert_eq!(
        c5::encode_delta(&delta_frame(ops_257)),
        Err(CodecError::LimitExceeded)
    );
    let ops_256: Vec<DeltaOp> = (0..256).map(|_| DeltaOp::V4(enter_v4.clone())).collect();
    let frame_256 = delta_frame(ops_256);
    let bytes_256 = c5::encode_delta(&frame_256).expect("256 ops encode");
    assert_eq!(c5::decode_delta(&bytes_256), Ok(frame_256));
    assert_eq!(
        c5::decode_delta(&cat(&[&[5, 0, 5, 1], &[0x81, 0x02]])),
        Err(CodecError::LimitExceeded)
    );
    assert_eq!(
        c5::decode_delta(&cat(&[&[5, 0, 5, 1], &[0x80, 0x02]])),
        Err(CodecError::Malformed)
    );
}

// ---------------------------------------------------------------------------
// A9 canonical_and_hostile (A-9)
// ---------------------------------------------------------------------------

fn decode_intent_ok(bytes: &[u8]) -> Result<(), CodecError> {
    c5::decode_intent(bytes).map(|_| ())
}

fn decode_delta_ok(bytes: &[u8]) -> Result<(), CodecError> {
    c5::decode_delta(bytes).map(|_| ())
}

struct Fixture {
    decode: fn(&[u8]) -> Result<(), CodecError>,
    bytes: Vec<u8>,
    cap: usize,
}

fn all_fixtures() -> Vec<Fixture> {
    let mut fixtures = Vec::new();
    for bytes in [
        cat(&[&hdr(), &[3]]),
        cat(&[&hdr(), &[4]]),
        cat(&[&hdr(), &[5, 0]]),
        cat(&[&hdr(), &[5, 1]]),
        cat(&[&hdr(), &[6, 0, 0, 0]]),
        cat(&[&hdr(), &[6, 0x80, 0x80, 0x08, 0x00, 0xFF, 0xFF, 0x0F]]),
        cat(&[&hdr(), &[7, 0, 9], b"rest.take", &[0, 0]]),
        cat(&[&hdr(), &[7, 1, 9], b"rest.take", &[0, 0]]),
        cat(&[
            &hdr(),
            &[7, 0, 18],
            b"combat.use_ability",
            &[1, 9, 1, 7],
            b"ability",
            &[5, 26],
            &ut(9),
        ]),
    ] {
        fixtures.push(Fixture {
            decode: decode_intent_ok,
            bytes,
            cap: MAX_INTENT_FRAME_BYTES,
        });
    }
    for value in [
        vec![0, 1],
        vec![1, 3],
        vec![2, 172, 2],
        vec![3, 1],
        vec![4, 2, 104, 105],
        vec![6, 1, 0, 0],
        vec![7, 1, 1, 97, 2, 1],
        cat(&[&[5], &utext(9)]),
    ] {
        fixtures.push(Fixture {
            decode: decode_intent_ok,
            bytes: value_frame(&value),
            cap: MAX_INTENT_FRAME_BYTES,
        });
    }
    let id256_frame = cat(&[&hdr(), &[7, 0, 0x80, 0x02], &vec![b'a'; 256], &[0, 0]]);
    fixtures.push(Fixture {
        decode: decode_intent_ok,
        bytes: id256_frame,
        cap: MAX_INTENT_FRAME_BYTES,
    });
    let mut args_256 = vec![0x80, 0x02];
    for i in 0..256 {
        args_256.extend(string_bytes(&format!("a{i:03}")));
        args_256.extend_from_slice(&[0, 0]);
    }
    let call_256 = cat(&[&string_bytes("a.b"), &[0], &args_256]);
    fixtures.push(Fixture {
        decode: decode_intent_ok,
        bytes: call_frame(&call_256),
        cap: MAX_INTENT_FRAME_BYTES,
    });
    fixtures.push(Fixture {
        decode: decode_intent_ok,
        bytes: cat(&[&hdr(), &[7, 0], &big_oracle(4030)]),
        cap: MAX_INTENT_FRAME_BYTES,
    });
    fixtures.push(Fixture {
        decode: decode_intent_ok,
        bytes: cat(&[&worst_prefix(), &[7, 0], &big_oracle(4030)]),
        cap: MAX_INTENT_FRAME_BYTES,
    });

    let mut delta_fixtures: Vec<Vec<u8>> = vec![
        cat(&[&[5, 0, 5, 1, 1, 23], &Z16, &[1, 41, 0]]),
        cat(&[
            &[5, 0, 5, 1, 1, 23],
            &Z16,
            &[1, 41, 1, 7, 1, 17],
            b"rest.in_encounter",
        ]),
        cat(&[
            &[5, 0, 5, 1, 1, 23],
            &Z16,
            &[1, 41, 1, 8, 1, 17],
            b"rest.in_encounter",
        ]),
    ];
    for raw in 1..=11u8 {
        delta_fixtures.push(cat(&[&[5, 0, 5, 1, 1, 23], &Z16, &[1, 41, 1, raw, 0]]));
    }
    for op in v4_literal_ops() {
        let four_frame = DeltaFrameV4 {
            lane: 0,
            server_tick: 5,
            event_seq: 1,
            ops: vec![op],
        };
        let mut bytes = c4::encode_delta(&four_frame).expect("v4 fixture encodes");
        bytes[0] = 5;
        delta_fixtures.push(bytes);
    }
    for bytes in delta_fixtures {
        fixtures.push(Fixture {
            decode: decode_delta_ok,
            bytes,
            cap: MAX_DELTA_FRAME_BYTES,
        });
    }
    fixtures
}

#[test]
fn canonical_and_hostile_contract() {
    let fixtures = all_fixtures();
    assert!(!fixtures.is_empty());
    for (index, fixture) in fixtures.iter().enumerate() {
        for cut in 0..fixture.bytes.len() {
            assert_eq!(
                (fixture.decode)(&fixture.bytes[..cut]),
                Err(CodecError::Malformed),
                "fixture {index} cut {cut}"
            );
        }
        let mut trailing = fixture.bytes.clone();
        trailing.push(0);
        let trailing_expected = if trailing.len() > fixture.cap {
            CodecError::FrameTooLarge
        } else {
            CodecError::Malformed
        };
        assert_eq!(
            (fixture.decode)(&trailing),
            Err(trailing_expected),
            "fixture {index} trailing"
        );
    }

    let nonminimal_intent = cat(&[&[5], &Z16, &[0, 0x81, 0x00, 0, 1, 3]]);
    let pause = intent_frame(IntentBody::Pause);
    assert_eq!(c5::decode_intent(&nonminimal_intent), Ok(pause));
    assert_eq!(
        c5::encode_intent(&c5::decode_intent(&nonminimal_intent).expect("decodes")),
        Ok(cat(&[&hdr(), &[3]]))
    );

    let nonminimal_result = cat(&[&[5, 0, 5, 1, 1, 23], &Z16, &[0x81, 0x00, 41, 0]]);
    let applied = delta_frame(vec![DeltaOp::OperationResult(OperationResult {
        epoch: Z16,
        seq: 1,
        tick: 41,
        status: OperationStatus::Applied,
    })]);
    assert_eq!(c5::decode_delta(&nonminimal_result), Ok(applied));
    assert_eq!(
        c5::encode_delta(&c5::decode_delta(&nonminimal_result).expect("decodes")),
        Ok(cat(&[&[5, 0, 5, 1, 1, 23], &Z16, &[1, 41, 0]]))
    );
}

// ---------------------------------------------------------------------------
// A10 header_and_precedence (A-2, A-4, A-6)
// ---------------------------------------------------------------------------

#[test]
fn header_and_precedence_contract() {
    let mut lane_one = cat(&[&hdr(), &[3]]);
    lane_one[17] = 1;
    assert_eq!(
        c5::decode_intent(&lane_one),
        Err(CodecError::WrongDirection)
    );

    assert_eq!(
        c5::decode_intent(&raw_intent(0, &[0], &[0], &[1], &[3])),
        Err(CodecError::Malformed)
    );
    assert_eq!(
        c5::decode_intent(&raw_intent(0, &varint(u64::MAX), &[0], &[1], &[3])),
        Err(CodecError::Malformed)
    );
    let last_seq = IntentFrame {
        epoch: Z16,
        lane: 0,
        seq: SEQ_LAST,
        observed_tick: 0,
        actor: net(1),
        body: IntentBody::Pause,
    };
    assert_eq!(
        c5::decode_intent(&raw_intent(0, &varint(SEQ_LAST), &[0], &[1], &[3])),
        Ok(last_seq)
    );
    assert_eq!(
        c5::decode_intent(&raw_intent(0, &[1], &[0], &[0], &[3])),
        Err(CodecError::Malformed)
    );
    assert_eq!(
        c5::decode_intent(&raw_intent(1, &[0], &[0], &[1], &[3])),
        Err(CodecError::WrongDirection)
    );

    let id257_target_zero = cat(&[&hdr(), &[7, 0, 0x81, 0x02], &vec![b'a'; 257], &[1, 0]]);
    assert_eq!(
        c5::decode_intent(&id257_target_zero),
        Err(CodecError::LimitExceeded)
    );

    let tag8_before_order = cat(&[&string_bytes("a.b"), &[0, 2, 1, 97, 8, 1, 97, 0, 0]]);
    assert_eq!(
        c5::decode_intent(&call_frame(&tag8_before_order)),
        Err(CodecError::UnknownMessage)
    );

    assert_eq!(
        dec_op(&result_bytes(&[0], &[41], &[2])),
        Err(CodecError::Malformed)
    );
    let reason65 = format!("{}.{}", "a".repeat(32), "b".repeat(32));
    let flag_before_length = cat(&[&[23], &Z16, &[1, 41, 1, 9, 1], &string_bytes(&reason65)]);
    assert_eq!(dec_op(&flag_before_length), Err(CodecError::Malformed));
    let unknown_before_flag = cat(&[&[23], &Z16, &[1, 41, 1, 12, 1]]);
    assert_eq!(
        dec_op(&unknown_before_flag),
        Err(CodecError::UnknownMessage)
    );
}

// ---------------------------------------------------------------------------
// Follow-up: map key length bound (A-5)
// ---------------------------------------------------------------------------

#[test]
fn map_key_length_bound_contract() {
    // Value tag 7 (Map), count 1, then a key length and no key bytes.
    // 0x81 0x20 is LEB128 4,097: over MAX_VALUE_STRING_BYTES, refused
    // before the key body is read.
    assert_eq!(
        c5::decode_intent(&value_frame(&[7, 1, 0x81, 0x20])),
        Err(CodecError::LimitExceeded)
    );
    // 0x80 0x20 is 4,096: within the bound, so the missing key bytes are
    // a short body (Malformed), not LimitExceeded.
    assert_eq!(
        c5::decode_intent(&value_frame(&[7, 1, 0x80, 0x20])),
        Err(CodecError::Malformed)
    );
}

// ---------------------------------------------------------------------------
// Follow-up: scalar values outside their type, canonical decode (A-9)
// ---------------------------------------------------------------------------

#[test]
fn bool_non_canonical_contract() {
    // Tag 0 (Bool); the body byte is 2, neither 0 nor 1.
    assert_eq!(
        c5::decode_intent(&value_frame(&[0, 2])),
        Err(CodecError::Malformed)
    );
}

#[test]
fn fixed_outside_i32_contract() {
    // Tag 3 (Fixed), zigzag i32. i32::MAX + 1 zigzags to 2^32, whose
    // minimal varint is [0x80, 0x80, 0x80, 0x80, 0x10], outside i32.
    assert_eq!(
        c5::decode_intent(&value_frame(&[3, 0x80, 0x80, 0x80, 0x80, 0x10])),
        Err(CodecError::Malformed)
    );
}

#[test]
fn unsigned_overflow_contract() {
    // Tag 2 (Unsigned); a 10-byte varint whose tenth byte is 2 carries a
    // 65th bit and overflows u64.
    let mut value = vec![2];
    value.extend_from_slice(&[0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x02]);
    assert_eq!(
        c5::decode_intent(&value_frame(&value)),
        Err(CodecError::Malformed)
    );
}

#[test]
fn integer_overflow_contract() {
    // Tag 1 (Integer); the zigzag varint is read as u64, and this 10-byte
    // varint (tenth byte 2) overflows 64 bits.
    let mut value = vec![1];
    value.extend_from_slice(&[0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x02]);
    assert_eq!(
        c5::decode_intent(&value_frame(&value)),
        Err(CodecError::Malformed)
    );
}
