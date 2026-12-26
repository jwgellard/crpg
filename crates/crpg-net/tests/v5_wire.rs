//! T203a protocol v5 wire core acceptance: version gate, the intent frame
//! (four v4 controls plus `Operation`), `Call` and `WireValue` bounds,
//! `OperationResult`, the v4 wrap and `frame_spans` (`tasks/T203.md`, tests
//! A1..=A10).
//!
//! Public API only. Every v5 expectation is a hand-written literal byte or
//! value oracle built from the contract's layouts (postcard primitives: raw
//! `u8` and `bool`, LEB128 varints, zigzag integers), never from the codec
//! under test; the v4 identities are differentials against the frozen v4
//! codec. Every bad-byte case carries a complete valid remainder or a control
//! with the good byte that decodes `Ok`, so truncation cannot mask a refusal.

use std::collections::BTreeMap;

use crpg_core::Ulid;
use crpg_net::codec::{self, CodecError};
use crpg_net::codec_v2;
use crpg_net::codec_v3;
use crpg_net::codec_v4;
use crpg_net::codec_v5::{
    call_len, decode_delta, decode_intent, encode_delta, encode_intent, frame_spans,
};
use crpg_net::protocol::{
    LANE_COMBAT, MAX_DELTA_FRAME_BYTES, MAX_DELTA_OPS, MAX_INTENT_FRAME_BYTES, SEQ_LAST,
};
use crpg_net::protocol_v3 as v3;
use crpg_net::protocol_v4 as v4;
use crpg_net::protocol_v5::{
    check_call, check_value, Call, DeltaFrame, DeltaOp, EncounterMode, IntentBody, IntentFrame,
    NetId, OperationResult, OperationStatus, Point, ReasonId, RefusalCode, WireValue,
    DELTA_TAG_OPERATION_RESULT, INTENT_TAG_OPERATION, MAX_CALL_ARGS, MAX_CALL_BYTES,
    MAX_REASON_BYTES, MAX_VALUE_DEPTH, MAX_VALUE_NODES, MAX_VALUE_STRING_BYTES, PROTOCOL_VERSION,
};

// ---------------------------------------------------------------------------
// Fixtures and byte helpers.
// ---------------------------------------------------------------------------

const Z16: [u8; 16] = [0; 16];

fn net(raw: u64) -> NetId {
    NetId::new(raw).expect("fixture id is nonzero")
}

/// `u(n)` of the contract.
fn u(n: u128) -> Ulid {
    Ulid::from_u128(n)
}

/// `ut(n)`: the 26 ASCII bytes of `u(n).to_string()`.
fn ut(n: u128) -> Vec<u8> {
    u(n).to_string().into_bytes()
}

fn cat(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}

/// LEB128 varint, written independently of postcard.
fn varint(mut value: u64) -> Vec<u8> {
    let mut out = Vec::new();
    loop {
        let byte = (value & 0x7F) as u8;
        value >>= 7;
        if value == 0 {
            out.push(byte);
            return out;
        }
        out.push(byte | 0x80);
    }
}

/// A string field: varint length then the bytes.
fn st(text: &str) -> Vec<u8> {
    cat(&[&varint(text.len() as u64), text.as_bytes()])
}

/// `hdr` of the contract: `[5] ++ Z16 ++ [0, 1, 0, 1]` (lane 0, seq 1, tick
/// 0, actor 1).
fn hdr() -> Vec<u8> {
    cat(&[&[5], &Z16, &[0, 1, 0, 1]])
}

/// The worst header: `seq` `SEQ_LAST`, `observed_tick` and `actor`
/// `u64::MAX`, 48 bytes before the body tag.
fn worst_hdr() -> Vec<u8> {
    cat(&[
        &[5],
        &Z16,
        &[0],
        &varint(SEQ_LAST),
        &varint(u64::MAX),
        &varint(u64::MAX),
    ])
}

fn intent(body: IntentBody) -> IntentFrame {
    IntentFrame {
        epoch: Z16,
        lane: LANE_COMBAT,
        seq: 1,
        observed_tick: 0,
        actor: net(1),
        body,
    }
}

fn operation(call: Call, preview: bool) -> IntentBody {
    IntentBody::Operation { call, preview }
}

fn call(id: &str, target: Option<u64>, args: &[(&str, WireValue)]) -> Call {
    Call {
        id: id.to_owned(),
        target: target.map(net),
        args: args
            .iter()
            .map(|(name, value)| ((*name).to_owned(), value.clone()))
            .collect(),
    }
}

fn enc(body: IntentBody) -> Result<Vec<u8>, CodecError> {
    encode_intent(&intent(body))
}

/// Encode, check the literal, decode back, re-encode.
fn round_trip_intent(body: IntentBody, literal: &[u8]) {
    let bytes = enc(body.clone()).expect("fixture encodes");
    assert_eq!(bytes, literal, "{body:?}");
    let decoded = decode_intent(&bytes).expect("round trip decodes");
    assert_eq!(decoded, intent(body));
    assert_eq!(encode_intent(&decoded).expect("re-encodes"), bytes);
}

fn delta(ops: Vec<DeltaOp>) -> DeltaFrame {
    DeltaFrame {
        lane: LANE_COMBAT,
        server_tick: 100,
        event_seq: 1,
        ops,
    }
}

/// `05 00 64 01 <count>` followed by `ops`.
fn delta_bytes(count: u8, ops: &[u8]) -> Vec<u8> {
    cat(&[&[5, 0, 0x64, 1, count], ops])
}

fn dec_err(tail: &[u8]) -> CodecError {
    decode_delta(&delta_bytes(1, tail)).expect_err("tail must be refused")
}

fn dec_ok(tail: &[u8]) -> DeltaOp {
    let mut frame = decode_delta(&delta_bytes(1, tail)).expect("tail must decode");
    assert_eq!(frame.ops.len(), 1);
    frame.ops.remove(0)
}

/// The one-argument call `a.b` with `{"a": <value bytes>}`, as intent bytes.
fn one_arg_bytes(value: &[u8]) -> Vec<u8> {
    cat(&[&hdr(), &[7, 0, 3], b"a.b", &[0, 1, 1, 97], value])
}

fn one_arg(value: WireValue) -> IntentBody {
    operation(call("a.b", None, &[("a", value)]), false)
}

/// The result tail `23 Z16 seq tick status...`.
fn result_tail(seq: &[u8], tick: &[u8], status: &[u8]) -> Vec<u8> {
    cat(&[&[23], &Z16, seq, tick, status])
}

fn result(seq: u64, tick: u64, status: OperationStatus) -> DeltaOp {
    DeltaOp::OperationResult(OperationResult {
        epoch: Z16,
        seq,
        tick,
        status,
    })
}

fn refused(code: RefusalCode, reason: Option<&str>) -> OperationStatus {
    OperationStatus::Refused {
        code,
        reason: reason.map(|r| ReasonId::new(r).expect("fixture reason")),
    }
}

fn big(n: usize) -> Call {
    call("test.big", None, &[("t", WireValue::Text("a".repeat(n)))])
}

/// `Pause`'s decode is the control for every refused body below.
fn pause_bytes() -> Vec<u8> {
    cat(&[&hdr(), &[3]])
}

// ---------------------------------------------------------------------------
// A1 version_gate
// ---------------------------------------------------------------------------

#[test]
fn a1_version_gate() {
    assert_eq!(PROTOCOL_VERSION, 5);
    for b in [0u8, 1, 2, 3, 4, 6, 129, 130, 145, 161, 255] {
        assert_eq!(
            decode_intent(&[b]),
            Err(CodecError::UnsupportedVersion),
            "intent [{b}]"
        );
        assert_eq!(
            decode_delta(&[b]),
            Err(CodecError::UnsupportedVersion),
            "delta [{b}]"
        );
    }
    // The control: byte 5 reaches the next field and is truncated.
    assert_eq!(decode_intent(&[5]), Err(CodecError::Malformed));
    assert_eq!(decode_delta(&[5]), Err(CodecError::Malformed));
    // The version is read after the frame cap.
    assert_eq!(
        decode_intent(&vec![6u8; MAX_INTENT_FRAME_BYTES + 1]),
        Err(CodecError::FrameTooLarge)
    );
    assert_eq!(
        decode_delta(&vec![6u8; MAX_DELTA_FRAME_BYTES + 1]),
        Err(CodecError::FrameTooLarge)
    );
    assert_eq!(
        decode_intent(&vec![6u8; MAX_INTENT_FRAME_BYTES]),
        Err(CodecError::UnsupportedVersion)
    );

    // Every older decoder refuses a valid v5 frame by its version byte.
    let intent_bytes = pause_bytes();
    assert!(decode_intent(&intent_bytes).is_ok());
    assert_eq!(
        codec::decode_intent(&intent_bytes),
        Err(CodecError::UnsupportedVersion)
    );
    assert_eq!(
        codec_v2::decode_intent(&intent_bytes),
        Err(CodecError::UnsupportedVersion)
    );
    assert_eq!(
        codec_v3::decode_intent(&intent_bytes),
        Err(CodecError::UnsupportedVersion)
    );
    assert_eq!(
        codec_v4::decode_intent(&intent_bytes),
        Err(CodecError::UnsupportedVersion)
    );
    let delta_bytes_v5 = delta_bytes(0, &[]);
    assert!(decode_delta(&delta_bytes_v5).is_ok());
    assert_eq!(
        codec::decode_delta(&delta_bytes_v5),
        Err(CodecError::UnsupportedVersion)
    );
    assert_eq!(
        codec_v2::decode_delta(&delta_bytes_v5),
        Err(CodecError::UnsupportedVersion)
    );
    assert_eq!(
        codec_v3::decode_delta(&delta_bytes_v5),
        Err(CodecError::UnsupportedVersion)
    );
    assert_eq!(
        codec_v4::decode_delta(&delta_bytes_v5),
        Err(CodecError::UnsupportedVersion)
    );
    // And v5 refuses the four older version bytes of valid frames.
    for version in [1u8, 2, 3, 4] {
        let mut older = intent_bytes.clone();
        older[0] = version;
        assert_eq!(decode_intent(&older), Err(CodecError::UnsupportedVersion));
        let mut older = delta_bytes_v5.clone();
        older[0] = version;
        assert_eq!(decode_delta(&older), Err(CodecError::UnsupportedVersion));
    }
}

// ---------------------------------------------------------------------------
// A2 controls_equal_v4
// ---------------------------------------------------------------------------

fn v4_intent(body: v4::IntentBody) -> v4::IntentFrame {
    v4::IntentFrame {
        epoch: Z16,
        lane: LANE_COMBAT,
        seq: 1,
        observed_tick: 0,
        actor: net(1),
        body,
    }
}

#[test]
fn a2_controls_equal_v4() {
    assert_eq!(enc(IntentBody::Pause).unwrap(), pause_bytes());
    assert_eq!(pause_bytes().len(), 22);

    let pb = Point::new([65_536, 0, -131_072]).unwrap();
    let origin = Point::new([0, 0, 0]).unwrap();
    let cases: Vec<(IntentBody, v4::IntentBody)> = vec![
        (IntentBody::Pause, v4::IntentBody::Pause),
        (IntentBody::Unpause, v4::IntentBody::Unpause),
        (
            IntentBody::RequestMode {
                mode: EncounterMode::TurnBased,
            },
            v4::IntentBody::RequestMode {
                mode: EncounterMode::TurnBased,
            },
        ),
        (
            IntentBody::RequestMode {
                mode: EncounterMode::RealTime,
            },
            v4::IntentBody::RequestMode {
                mode: EncounterMode::RealTime,
            },
        ),
        (
            IntentBody::DeclareMove {
                destination: origin,
            },
            v4::IntentBody::DeclareMove {
                destination: origin,
            },
        ),
        (
            IntentBody::DeclareMove { destination: pb },
            v4::IntentBody::DeclareMove { destination: pb },
        ),
    ];
    for (five, four) in cases {
        let five_bytes = enc(five.clone()).expect("v5 encodes");
        let four_bytes = codec_v4::encode_intent(&v4_intent(four)).expect("v4 encodes");
        assert_eq!(five_bytes[0], 5);
        assert_eq!(four_bytes[0], 4);
        assert_eq!(&five_bytes[1..], &four_bytes[1..], "{five:?}");
        assert_eq!(decode_intent(&five_bytes), Ok(intent(five)));
    }
    // Literal bodies after `hdr`.
    assert_eq!(enc(IntentBody::Unpause).unwrap(), cat(&[&hdr(), &[4]]));
    assert_eq!(
        enc(IntentBody::RequestMode {
            mode: EncounterMode::RealTime
        })
        .unwrap(),
        cat(&[&hdr(), &[5, 1]])
    );
    assert_eq!(
        enc(IntentBody::DeclareMove { destination: pb }).unwrap(),
        cat(&[&hdr(), &[6, 0x80, 0x80, 0x08, 0x00, 0xFF, 0xFF, 0x0F]])
    );
}

// ---------------------------------------------------------------------------
// A3 at20_v5_half
// ---------------------------------------------------------------------------

/// A `match` with no wildcard: a sixth variant, or a removed one, stops this
/// compiling (AT20).
fn exhaustive(body: &IntentBody) -> &'static str {
    match body {
        IntentBody::Pause => "pause",
        IntentBody::Unpause => "unpause",
        IntentBody::RequestMode { .. } => "request_mode",
        IntentBody::DeclareMove { .. } => "declare_move",
        IntentBody::Operation { .. } => "operation",
    }
}

#[test]
fn a3_at20_v5_half() {
    assert_eq!(exhaustive(&IntentBody::Pause), "pause");
    assert_eq!(
        exhaustive(&operation(call("a.b", None, &[]), false)),
        "operation"
    );
    assert_eq!(INTENT_TAG_OPERATION, 7);
    assert_eq!(DELTA_TAG_OPERATION_RESULT, 23);

    let base = pause_bytes();
    for tag in 0..=255u8 {
        let mut bytes = base.clone();
        *bytes.last_mut().unwrap() = tag;
        let got = decode_intent(&bytes);
        match tag {
            3 => assert_eq!(got, Ok(intent(IntentBody::Pause))),
            4 => assert_eq!(got, Ok(intent(IntentBody::Unpause))),
            5..=7 => assert_eq!(got, Err(CodecError::Malformed), "tag {tag} body missing"),
            _ => assert_eq!(got, Err(CodecError::UnknownMessage), "tag {tag}"),
        }
    }
}

// ---------------------------------------------------------------------------
// A4 operation_literal
// ---------------------------------------------------------------------------

#[test]
fn a4_operation_literal() {
    let rest_take = call("rest.take", None, &[]);
    let apply = cat(&[&hdr(), &[7, 0, 9], b"rest.take", &[0, 0]]);
    assert_eq!(apply.len(), 35);
    round_trip_intent(operation(rest_take.clone(), false), &apply);
    let preview = cat(&[&hdr(), &[7, 1, 9], b"rest.take", &[0, 0]]);
    round_trip_intent(operation(rest_take, true), &preview);

    // Mode 2 is UnknownMessage, with mode 0 and 1 as the controls above.
    for mode in 2..=255u8 {
        let mut bytes = apply.clone();
        bytes[22] = mode;
        assert_eq!(decode_intent(&bytes), Err(CodecError::UnknownMessage));
    }

    let use_ability = call(
        "combat.use_ability",
        Some(9),
        &[("ability", WireValue::ObjectRef(u(9)))],
    );
    let literal = cat(&[
        &hdr(),
        &[7, 0, 18],
        b"combat.use_ability",
        &[1, 9, 1, 7],
        b"ability",
        &[5, 26],
        &ut(9),
    ]);
    assert_eq!(literal.len(), 81);
    round_trip_intent(operation(use_ability.clone(), false), &literal);
    let preview_literal = {
        let mut bytes = literal.clone();
        bytes[22] = 1;
        bytes
    };
    round_trip_intent(operation(use_ability, true), &preview_literal);
}

// ---------------------------------------------------------------------------
// A5 values
// ---------------------------------------------------------------------------

#[test]
fn a5_values() {
    let literals: Vec<(WireValue, Vec<u8>)> = vec![
        (WireValue::Bool(true), vec![0, 1]),
        (WireValue::Bool(false), vec![0, 0]),
        (WireValue::Integer(-2), vec![1, 3]),
        (WireValue::Unsigned(300), vec![2, 172, 2]),
        (WireValue::Fixed(-1), vec![3, 1]),
        (WireValue::Text("hi".to_owned()), vec![4, 2, 104, 105]),
        (WireValue::ObjectRef(u(9)), cat(&[&[5, 26], &ut(9)])),
        (
            WireValue::List(vec![WireValue::Bool(false)]),
            vec![6, 1, 0, 0],
        ),
        (
            WireValue::Map(BTreeMap::from([("a".to_owned(), WireValue::Unsigned(1))])),
            vec![7, 1, 1, 97, 2, 1],
        ),
    ];
    for (value, bytes) in &literals {
        round_trip_intent(one_arg(value.clone()), &one_arg_bytes(bytes));
    }

    // Tag 8 and up, with 0..=7 as the controls above.
    for tag in 8..=255u8 {
        assert_eq!(
            decode_intent(&one_arg_bytes(&[tag, 0])),
            Err(CodecError::UnknownMessage)
        );
    }
    // Map keys must ascend strictly; "a" then "b" is the control.
    let map = |first: u8, second: u8| one_arg_bytes(&[7, 2, 1, first, 0, 1, 1, second, 0, 1]);
    assert!(decode_intent(&map(97, 98)).is_ok());
    assert_eq!(decode_intent(&map(98, 97)), Err(CodecError::Malformed));
    assert_eq!(decode_intent(&map(97, 97)), Err(CodecError::Malformed));
    // Invalid UTF-8 text and an unparseable ULID text.
    assert_eq!(
        decode_intent(&one_arg_bytes(&[4, 1, 0xFF])),
        Err(CodecError::Malformed)
    );
    assert_eq!(
        decode_intent(&one_arg_bytes(&cat(&[&[5, 26], &[b'!'; 26]]))),
        Err(CodecError::Malformed)
    );
    // A ULID text over 256 bytes is LimitExceeded before its body.
    assert_eq!(
        decode_intent(&one_arg_bytes(&[5, 0x81, 0x02])),
        Err(CodecError::LimitExceeded)
    );

    // Through `check_value`, the only path where these values fit.
    assert_eq!(check_value(&WireValue::Text("a".repeat(4_096))), Ok(()));
    assert_eq!(
        check_value(&WireValue::Text("a".repeat(4_097))),
        Err(CodecError::LimitExceeded)
    );
    let key = |n: usize| WireValue::Map(BTreeMap::from([("k".repeat(n), WireValue::Bool(true))]));
    assert_eq!(check_value(&key(4_096)), Ok(()));
    assert_eq!(check_value(&key(4_097)), Err(CodecError::LimitExceeded));
    let flat = |n: usize| WireValue::List(vec![WireValue::Bool(false); n]);
    assert_eq!(check_value(&flat(4_095)), Ok(()));
    assert_eq!(check_value(&flat(4_096)), Err(CodecError::LimitExceeded));
    let nested = |depth: usize, innermost: Vec<WireValue>| {
        let mut value = WireValue::List(innermost);
        for _ in 1..depth {
            value = WireValue::List(vec![value]);
        }
        value
    };
    assert_eq!(MAX_VALUE_DEPTH, 32);
    assert_eq!(check_value(&nested(32, vec![])), Ok(()));
    assert_eq!(
        check_value(&nested(32, vec![WireValue::Bool(false)])),
        Err(CodecError::LimitExceeded)
    );
    assert_eq!(MAX_VALUE_NODES, 4_096);
    assert_eq!(MAX_VALUE_STRING_BYTES, 4_096);

    // Through `decode_intent`: depth 32 decodes, 33 is refused.
    let deep_ok = cat(&[&[6, 1].repeat(31), &[6, 0]]);
    assert!(decode_intent(&one_arg_bytes(&deep_ok)).is_ok());
    let deep_bad = cat(&[&[6, 1].repeat(32), &[0, 0]]);
    assert_eq!(
        decode_intent(&one_arg_bytes(&deep_bad)),
        Err(CodecError::LimitExceeded)
    );
    // Declared lengths and counts are checked before their bodies exist.
    assert_eq!(
        decode_intent(&one_arg_bytes(&[4, 0x81, 0x20])),
        Err(CodecError::LimitExceeded)
    );
    assert_eq!(
        decode_intent(&one_arg_bytes(&[4, 0x80, 0x20])),
        Err(CodecError::Malformed)
    );
    assert_eq!(
        decode_intent(&one_arg_bytes(&[6, 0x80, 0x20])),
        Err(CodecError::LimitExceeded)
    );
    assert_eq!(
        decode_intent(&one_arg_bytes(&[6, 0xFF, 0x1F])),
        Err(CodecError::Malformed)
    );
    // A map count crossing the node bound is refused the same way.
    assert_eq!(
        decode_intent(&one_arg_bytes(&[7, 0x80, 0x20])),
        Err(CodecError::LimitExceeded)
    );
    assert_eq!(
        decode_intent(&one_arg_bytes(&[7, 0xFF, 0x1F])),
        Err(CodecError::Malformed)
    );
}

#[test]
fn a5_nodes_are_counted_per_call() {
    // Argument "a" is a list of two booleans (3 nodes), then argument "b" is
    // a list whose declared count has no body. Nodes are per call, not per
    // argument: "b"'s root makes 4, so a count of 4,092 reaches 4,096 (at the
    // bound, then the missing body is Malformed) and 4,093 reaches 4,097
    // (LimitExceeded as the count is read). Counted per argument, 4,093
    // would be Malformed.
    let two_args = |count: &[u8]| {
        cat(&[
            &hdr(),
            &[7, 0, 3],
            b"a.b",
            &[0, 2, 1, 97, 6, 2, 0, 0, 0, 0, 1, 98, 6],
            count,
        ])
    };
    assert_eq!(
        decode_intent(&two_args(&[0xFC, 0x1F])),
        Err(CodecError::Malformed)
    );
    assert_eq!(
        decode_intent(&two_args(&[0xFD, 0x1F])),
        Err(CodecError::LimitExceeded)
    );
    // The same bytes with a body-less count of 4,095 on a lone argument are
    // at the bound (1 + 4,095), the control for the per-call carry above.
    let lone = cat(&[&hdr(), &[7, 0, 3], b"a.b", &[0, 1, 1, 97, 6, 0xFF, 0x1F]]);
    assert_eq!(decode_intent(&lone), Err(CodecError::Malformed));
}

// ---------------------------------------------------------------------------
// A6 call_bounds
// ---------------------------------------------------------------------------

fn id_bytes(id_len_prefix: &[u8], id: &[u8], tail: &[u8]) -> Vec<u8> {
    cat(&[&hdr(), &[7, 0], id_len_prefix, id, tail])
}

#[test]
fn a6_call_bounds() {
    // Ids: 256 bytes is Ok, 257 LimitExceeded.
    let id256 = "a".repeat(256);
    let id257 = "a".repeat(257);
    assert_eq!(check_call(&call(&id256, None, &[])), Ok(()));
    assert_eq!(
        check_call(&call(&id257, None, &[])),
        Err(CodecError::LimitExceeded)
    );
    assert_eq!(
        enc(operation(call(&id257, None, &[]), false)),
        Err(CodecError::LimitExceeded)
    );
    assert!(decode_intent(&id_bytes(&varint(256), id256.as_bytes(), &[0, 0])).is_ok());
    assert_eq!(
        decode_intent(&id_bytes(&varint(257), id257.as_bytes(), &[0, 0])),
        Err(CodecError::LimitExceeded)
    );
    // The declared length is checked before the body.
    assert_eq!(
        decode_intent(&id_bytes(&[0x81, 0x02], &[], &[])),
        Err(CodecError::LimitExceeded)
    );
    assert_eq!(
        decode_intent(&id_bytes(&[0x80, 0x02], &[], &[])),
        Err(CodecError::Malformed)
    );

    // Ids that are steps 1 and 2's business decode.
    for id in ["", "1bad", "Bad.Id", "no_dot", "a b", &"a".repeat(65)] {
        let bytes = id_bytes(&varint(id.len() as u64), id.as_bytes(), &[0, 0]);
        let decoded = decode_intent(&bytes).expect("a bad id decodes");
        assert_eq!(decoded, intent(operation(call(id, None, &[]), false)));
        assert_eq!(encode_intent(&decoded).unwrap(), bytes);
    }

    // A target flag then a zero NetId is Malformed; `[1, 1]` is the control.
    let target = |raw: u8| cat(&[&hdr(), &[7, 0, 3], b"a.b", &[1, raw, 0]]);
    assert!(decode_intent(&target(1)).is_ok());
    assert_eq!(decode_intent(&target(0)), Err(CodecError::Malformed));
    assert_eq!(
        decode_intent(&cat(&[&hdr(), &[7, 0, 3], b"a.b", &[2, 1, 0]])),
        Err(CodecError::Malformed)
    );

    // Argument names ascend strictly.
    let names = |first: u8, second: u8| {
        cat(&[
            &hdr(),
            &[7, 0, 3],
            b"a.b",
            &[0, 2, 1, first, 0, 0, 1, second, 0, 0],
        ])
    };
    assert!(decode_intent(&names(97, 98)).is_ok());
    assert_eq!(decode_intent(&names(98, 97)), Err(CodecError::Malformed));
    assert_eq!(decode_intent(&names(97, 97)), Err(CodecError::Malformed));
    let ab = call(
        "a.b",
        None,
        &[("a", WireValue::Bool(false)), ("b", WireValue::Bool(false))],
    );
    assert_eq!(check_call(&ab), Ok(()));
    // An empty name decodes.
    let empty = cat(&[&hdr(), &[7, 0, 3], b"a.b", &[0, 1, 0, 0, 0]]);
    assert!(decode_intent(&empty).is_ok());
    // A name of 256 bytes decodes, 257 does not.
    let long_name = |len: usize| {
        cat(&[
            &hdr(),
            &[7, 0, 3],
            b"a.b",
            &[0, 1],
            &varint(len as u64),
            &vec![b'n'; len],
            &[0, 0],
        ])
    };
    assert!(decode_intent(&long_name(256)).is_ok());
    assert_eq!(
        decode_intent(&long_name(257)),
        Err(CodecError::LimitExceeded)
    );

    // Argument counts.
    assert_eq!(MAX_CALL_ARGS, 256);
    let args = |n: usize| {
        let list: Vec<(String, WireValue)> = (0..n)
            .map(|i| (format!("a{i:03}"), WireValue::Bool(false)))
            .collect();
        Call {
            id: "a.b".to_owned(),
            target: None,
            args: list.into_iter().collect(),
        }
    };
    assert_eq!(check_call(&args(256)), Ok(()));
    assert_eq!(check_call(&args(257)), Err(CodecError::LimitExceeded));
    let count_only = |count: &[u8]| cat(&[&hdr(), &[7, 0, 3], b"a.b", &[0], count]);
    assert_eq!(
        decode_intent(&count_only(&[0x81, 0x02])),
        Err(CodecError::LimitExceeded)
    );
    assert_eq!(
        decode_intent(&count_only(&[0x80, 0x02])),
        Err(CodecError::Malformed)
    );

    // The call bound.
    assert_eq!(MAX_CALL_BYTES, 4_046);
    let call_bytes = |n: usize| {
        cat(&[
            &[8],
            b"test.big",
            &[0, 1, 1, 116, 4],
            &varint(n as u64),
            &vec![b'a'; n],
        ])
    };
    assert_eq!(call_bytes(4_030).len(), 4_046);
    assert_eq!(call_len(&big(4_030)), Ok(4_046));
    assert_eq!(call_len(&big(4_031)), Err(CodecError::LimitExceeded));
    assert_eq!(check_call(&big(4_030)), Ok(()));
    assert_eq!(check_call(&big(4_031)), Err(CodecError::LimitExceeded));
    assert_eq!(&call_bytes(4_030)[14..16], &[0xBE, 0x1F]);
    assert_eq!(&call_bytes(4_031)[14..16], &[0xBF, 0x1F]);

    let at_bound = |header: &[u8], n: usize| cat(&[header, &[7, 0], &call_bytes(n)]);
    for (header, frame_len) in [(hdr(), 21 + 2 + 4_046), (worst_hdr(), 4_096)] {
        let bytes = at_bound(&header, 4_030);
        assert_eq!(bytes.len(), frame_len);
        let decoded = decode_intent(&bytes).expect("a call at the bound decodes");
        assert_eq!(decoded.body, operation(big(4_030), false));
        assert_eq!(encode_intent(&decoded).unwrap(), bytes);
    }
    // Encode with the worst header: the same bytes from a built frame.
    let worst_frame = IntentFrame {
        epoch: Z16,
        lane: LANE_COMBAT,
        seq: SEQ_LAST,
        observed_tick: u64::MAX,
        actor: net(u64::MAX),
        body: operation(big(4_030), false),
    };
    let worst_bytes = encode_intent(&worst_frame).expect("exactly the frame cap");
    assert_eq!(worst_bytes.len(), MAX_INTENT_FRAME_BYTES);
    assert_eq!(worst_bytes, at_bound(&worst_hdr(), 4_030));
    // One byte more: LimitExceeded from the call check, before the cap.
    let over = IntentFrame {
        body: operation(big(4_031), false),
        ..worst_frame.clone()
    };
    assert_eq!(encode_intent(&over), Err(CodecError::LimitExceeded));
    assert_eq!(
        enc(operation(big(4_031), false)),
        Err(CodecError::LimitExceeded)
    );
    assert_eq!(
        decode_intent(&at_bound(&hdr(), 4_031)),
        Err(CodecError::LimitExceeded)
    );
    let too_long = at_bound(&worst_hdr(), 4_031);
    assert_eq!(too_long.len(), MAX_INTENT_FRAME_BYTES + 1);
    assert_eq!(decode_intent(&too_long), Err(CodecError::FrameTooLarge));
}

// ---------------------------------------------------------------------------
// A7 results
// ---------------------------------------------------------------------------

#[test]
fn a7_results() {
    // The literal Applied frame.
    let applied = cat(&[&[5, 0, 5, 1, 1, 23], &Z16, &[1, 41, 0]]);
    let frame = decode_delta(&applied).expect("the literal decodes");
    assert_eq!(
        frame,
        DeltaFrame {
            lane: 0,
            server_tick: 5,
            event_seq: 1,
            ops: vec![result(1, 41, OperationStatus::Applied)],
        }
    );
    assert_eq!(encode_delta(&frame).unwrap(), applied);

    // Codes 1..=11 round-trip with their step.
    let steps = [1u8, 1, 2, 2, 2, 3, 4, 5, 5, 6, 7];
    for raw in 1..=11u8 {
        let code = RefusalCode::from_u8(raw).expect("a code");
        assert_eq!(code.as_u8(), raw);
        assert_eq!(code.step(), steps[usize::from(raw) - 1], "code {raw}");
        let op = result(1, 41, refused(code, None));
        let tail = result_tail(&[1], &[41], &[1, raw, 0]);
        assert_eq!(
            encode_delta(&delta(vec![op.clone()])).unwrap(),
            delta_bytes(1, &tail)
        );
        assert_eq!(dec_ok(&tail), op);
    }
    for raw in [0u8, 12, 255] {
        assert_eq!(RefusalCode::from_u8(raw), None);
        assert_eq!(
            dec_err(&result_tail(&[1], &[41], &[1, raw, 0])),
            CodecError::UnknownMessage
        );
    }

    // Code 7 with a reason; code 8 too.
    let reason = "rest.in_encounter";
    let with_reason = result_tail(&[1], &[41], &[1, 7, 1, 17])
        .into_iter()
        .chain(reason.bytes())
        .collect::<Vec<u8>>();
    let op = result(1, 41, refused(RefusalCode::Precondition, Some(reason)));
    assert_eq!(
        encode_delta(&delta(vec![op.clone()])).unwrap(),
        delta_bytes(1, &with_reason)
    );
    assert_eq!(dec_ok(&with_reason), op);
    let run = result(1, 41, refused(RefusalCode::Run, Some(reason)));
    let mut run_tail = with_reason.clone();
    run_tail[16 + 1 + 1 + 1 + 1] = 8;
    assert_eq!(dec_ok(&run_tail), run);
    assert_eq!(
        encode_delta(&delta(vec![run])).unwrap(),
        delta_bytes(1, &run_tail)
    );

    // A reason on code 9 is Malformed both ways.
    let mut on_budget = with_reason.clone();
    on_budget[16 + 1 + 1 + 1 + 1] = 9;
    assert_eq!(dec_err(&on_budget), CodecError::Malformed);
    assert_eq!(
        encode_delta(&delta(vec![result(
            1,
            41,
            refused(RefusalCode::Budget, Some(reason))
        )])),
        Err(CodecError::Malformed)
    );
    // Every code but 7 and 8 refuses a reason.
    for raw in [1u8, 2, 3, 4, 5, 6, 9, 10, 11] {
        let mut bytes = with_reason.clone();
        bytes[16 + 1 + 1 + 1 + 1] = raw;
        assert_eq!(dec_err(&bytes), CodecError::Malformed, "code {raw}");
        let code = RefusalCode::from_u8(raw).unwrap();
        assert_eq!(
            encode_delta(&delta(vec![result(1, 41, refused(code, Some(reason)))])),
            Err(CodecError::Malformed)
        );
    }

    // Status tag 2, and seq out of range.
    assert_eq!(
        dec_err(&result_tail(&[1], &[41], &[2])),
        CodecError::UnknownMessage
    );
    for status in 2..=255u8 {
        assert_eq!(
            dec_err(&result_tail(&[1], &[41], &[status])),
            CodecError::UnknownMessage
        );
    }
    assert_eq!(
        dec_err(&result_tail(&[0], &[41], &[0])),
        CodecError::Malformed
    );
    assert_eq!(
        dec_err(&result_tail(&varint(u64::MAX), &[41], &[0])),
        CodecError::Malformed
    );
    assert_eq!(
        dec_ok(&result_tail(&varint(SEQ_LAST), &[41], &[0])),
        result(SEQ_LAST, 41, OperationStatus::Applied)
    );
    for seq in [0u64, u64::MAX] {
        assert_eq!(
            encode_delta(&delta(vec![result(seq, 41, OperationStatus::Applied)])),
            Err(CodecError::Malformed)
        );
    }
    // A reason flag of 2 is not a boolean.
    assert_eq!(
        dec_err(&result_tail(&[1], &[41], &[1, 7, 2])),
        CodecError::Malformed
    );

    // Reason texts: the grammar, and ReasonId::new agrees.
    let bad_reasons = [
        "rest",
        "Rest.take",
        "a.b.c",
        "rest.in encounter",
        "",
        ".",
        "a.",
        ".a",
        "1a.b",
        "a.1b",
    ];
    for text in bad_reasons {
        let tail = cat(&[&result_tail(&[1], &[41], &[1, 7, 1]), &st(text)]);
        assert_eq!(dec_err(&tail), CodecError::Malformed, "{text:?}");
        assert_eq!(ReasonId::new(text), Err(CodecError::Malformed), "{text:?}");
    }
    let good_reasons = [
        "rest.take",
        "a.b",
        "a_1.b_2",
        &format!("{}.{}", "a".repeat(32), "b".repeat(31)),
    ];
    for text in good_reasons {
        let tail = cat(&[&result_tail(&[1], &[41], &[1, 7, 1]), &st(text)]);
        assert!(decode_delta(&delta_bytes(1, &tail)).is_ok(), "{text:?}");
        assert_eq!(ReasonId::new(text).unwrap().as_str(), text);
    }
    // Two 33-byte parts break the 32-byte bound of a part.
    let long_part = format!("{}.b", "a".repeat(33));
    assert_eq!(ReasonId::new(&long_part), Err(CodecError::Malformed));
    let sixty_five = format!("{}.{}", "a".repeat(32), "b".repeat(32));
    assert_eq!(sixty_five.len(), 65);
    assert_eq!(MAX_REASON_BYTES, 64);
    assert_eq!(ReasonId::new(&sixty_five), Err(CodecError::LimitExceeded));
    let tail = cat(&[&result_tail(&[1], &[41], &[1, 7, 1]), &st(&sixty_five)]);
    assert_eq!(dec_err(&tail), CodecError::LimitExceeded);
    let sixty_four = format!("{}.{}", "a".repeat(32), "b".repeat(31));
    assert_eq!(sixty_four.len(), 64);
    assert!(ReasonId::new(&sixty_four).is_ok());
}

// ---------------------------------------------------------------------------
// A8 wrap_is_v4
// ---------------------------------------------------------------------------

fn net_op(entity: u64) -> v3::DeltaOp {
    v3::DeltaOp::EntityEnter {
        entity: net(entity),
    }
}

fn v4_literal_ops() -> Vec<(v4::DeltaOp, Vec<u8>)> {
    let receipt_tail = |status: &[u8]| cat(&[&[7], &Z16, &[0, 1, 0x64], status]);
    let mut action = vec![8u8, 1, 2];
    action.push(0x1A);
    action.extend(ut(1));
    action.push(7);
    action.extend(b"success");
    action.push(7);
    let mut ended = vec![10u8];
    ended.push(0x1A);
    ended.extend(ut(1));
    ended.push(3);
    let v3_receipt = |status: v3::ReceiptStatus| v3::DeltaOp::Receipt {
        epoch: Z16,
        lane: 0,
        seq: 1,
        processed_tick: 100,
        status,
    };
    let wrap = |op: v3::DeltaOp| v4::DeltaOp::V3(op);
    let pa = v4::Point::new([0, 0, 0]).unwrap();
    let pb = v4::Point::new([65_536, 0, 0]).unwrap();
    let ps = v4::Point::new([65_536, 0, -131_072]).unwrap();
    vec![
        (wrap(net_op(1)), vec![0, 1]),
        (
            wrap(v3::DeltaOp::EntityLeave { entity: net(1) }),
            vec![1, 1],
        ),
        (wrap(v3::DeltaOp::Spawned { entity: net(1) }), vec![2, 1]),
        (wrap(v3::DeltaOp::Despawned { entity: net(1) }), vec![3, 1]),
        (wrap(v3::DeltaOp::Died { entity: net(1) }), vec![4, 1]),
        (
            wrap(v3::DeltaOp::Health {
                entity: net(1),
                health: 10,
                max_health: 10,
                dead: false,
            }),
            vec![5, 1, 10, 10, 0],
        ),
        (
            wrap(v3::DeltaOp::Turn {
                active: None,
                round: 5,
            }),
            vec![6, 0, 5],
        ),
        (
            wrap(v3::DeltaOp::Turn {
                active: Some(net(1)),
                round: 5,
            }),
            vec![6, 1, 1, 5],
        ),
        (
            wrap(v3_receipt(v3::ReceiptStatus::Applied)),
            receipt_tail(&[0]),
        ),
        (
            wrap(v3_receipt(v3::ReceiptStatus::Rejected(
                v3::RejectionCode::NoPauseRight,
            ))),
            receipt_tail(&[1, 0x1E]),
        ),
        (
            wrap(v3::DeltaOp::ActionResolved {
                actor: net(1),
                target: net(2),
                ability: u(1),
                outcome: "success".to_owned(),
                damage: 7,
            }),
            action,
        ),
        (
            wrap(v3::DeltaOp::TurnStarted {
                actor: net(1),
                round: 3,
            }),
            vec![9, 1, 3],
        ),
        (
            wrap(v3::DeltaOp::EncounterEnded {
                encounter: u(1),
                round: 3,
            }),
            ended,
        ),
        (wrap(v3::DeltaOp::RoundStarted { round: 3 }), vec![0x0E, 3]),
        (
            wrap(v3::DeltaOp::ModeChanged {
                mode: v3::EncounterMode::RealTime,
                round: 2,
            }),
            vec![0x0F, 1, 2],
        ),
        (
            wrap(v3::DeltaOp::OrderEnded { actor: net(2) }),
            vec![0x10, 2],
        ),
        (wrap(v3::DeltaOp::Joined { entity: net(2) }), vec![0x11, 2]),
        (wrap(v3::DeltaOp::Left { entity: net(2) }), vec![0x12, 2]),
        (
            wrap(v3::DeltaOp::RoundStarted { round: u64::MAX }),
            cat(&[&[0x0E], &[0xFF; 9], &[0x01]]),
        ),
        (wrap(v3::DeltaOp::Clock { paused: None }), vec![0x13, 0]),
        (
            wrap(v3::DeltaOp::Clock {
                paused: Some(Some(v3::PauseReason::Auto(
                    v3::AutoPauseTrigger::OrderEnded,
                ))),
            }),
            vec![0x13, 1, 1, 1, 3],
        ),
        (
            wrap(v3::DeltaOp::HostFacts(v3::HostFacts {
                rights: v3::PauseRights {
                    pause: true,
                    unpause: true,
                },
                auto_pause: None,
                turn_timer_ms: Some(Some(u32::MAX)),
            })),
            vec![0x14, 1, 1, 0, 1, 1, 0xFF, 0xFF, 0xFF, 0xFF, 0x0F],
        ),
        (wrap(v3::DeltaOp::Timeline { entries: None }), vec![0x0C, 0]),
        (
            wrap(v3::DeltaOp::Timeline {
                entries: Some(vec![
                    v3::TimelineEntry {
                        key: -1,
                        entity: net(2),
                    },
                    v3::TimelineEntry {
                        key: 5,
                        entity: net(3),
                    },
                ]),
            }),
            vec![0x0C, 1, 2, 1, 2, 0x0A, 3],
        ),
        (
            wrap(v3::DeltaOp::EntityFacts {
                entity: net(2),
                facts: v3::FactSet::default(),
            }),
            vec![0x0D, 2, 0, 0, 0, 0, 0],
        ),
        (
            v4::DeltaOp::Moved {
                entity: net(2),
                points: vec![pa, pb],
            },
            vec![
                0x15, 0x02, 0x02, 0x00, 0x00, 0x00, 0x80, 0x80, 0x08, 0x00, 0x00,
            ],
        ),
        (
            v4::DeltaOp::Position {
                entity: net(2),
                position: Some(v4::PositionFact {
                    point: ps,
                    moving: true,
                }),
            },
            vec![
                0x16, 0x02, 0x01, 0x80, 0x80, 0x08, 0x00, 0xFF, 0xFF, 0x0F, 0x01,
            ],
        ),
        (
            v4::DeltaOp::Position {
                entity: net(2),
                position: None,
            },
            vec![0x16, 0x02, 0x00],
        ),
    ]
}

#[test]
fn a8_wrap_is_v4() {
    for (op, tail) in v4_literal_ops() {
        let five = encode_delta(&delta(vec![DeltaOp::V4(op.clone())])).expect("v5 encodes");
        let four = codec_v4::encode_delta(&v4::DeltaFrame {
            lane: 0,
            server_tick: 100,
            event_seq: 1,
            ops: vec![op.clone()],
        })
        .expect("v4 encodes");
        assert_eq!(five[0], 5);
        assert_eq!(four[0], 4);
        assert_eq!(&five[1..], &four[1..], "{op:?}");
        assert_eq!(five, delta_bytes(1, &tail), "{op:?}");
        assert_eq!(dec_ok(&tail), DeltaOp::V4(op.clone()));
        assert_eq!(
            decode_delta(&five),
            Ok(delta(vec![DeltaOp::V4(op.clone())]))
        );
        // From wraps.
        assert_eq!(DeltaOp::from(op.clone()), DeltaOp::V4(op));
    }
    // Tags no T203 part defines stay UnknownMessage.
    assert_eq!(dec_err(&[29]), CodecError::UnknownMessage);
    assert_eq!(dec_err(&[255]), CodecError::UnknownMessage);
    assert_eq!(dec_err(&[29, 1, 1]), CodecError::UnknownMessage);
    // The control: tag 0 with its entity decodes.
    assert!(decode_delta(&delta_bytes(1, &[0, 1])).is_ok());
    // A v4 refusal is the v4 refusal.
    let bad_moved = DeltaOp::V4(v4::DeltaOp::Moved {
        entity: net(1),
        points: vec![v4::Point::new([0, 0, 0]).unwrap()],
    });
    assert_eq!(
        encode_delta(&delta(vec![bad_moved])),
        Err(CodecError::Malformed)
    );

    // frame_spans: 257 ops split 256 + 1, as v4 splits the unwrapped ops.
    let unwrapped: Vec<v4::DeltaOp> = (0..257)
        .map(|_| v4::DeltaOp::V3(v3::DeltaOp::EntityEnter { entity: net(1) }))
        .collect();
    let wrapped: Vec<DeltaOp> = unwrapped.iter().cloned().map(DeltaOp::V4).collect();
    assert_eq!(MAX_DELTA_OPS, 256);
    assert_eq!(frame_spans(&wrapped), Ok(vec![0..256, 256..257]));
    assert_eq!(
        codec_v4::frame_spans(&unwrapped),
        Ok(vec![0..256, 256..257])
    );
    assert_eq!(frame_spans(&[]), Ok(vec![]));
    // The per-op encode checks run first: a bad op is the error.
    let mut with_bad = wrapped.clone();
    with_bad.push(result(0, 1, OperationStatus::Applied));
    assert_eq!(frame_spans(&with_bad), Err(CodecError::Malformed));
    // The delta frame cap: 67 maximal `Moved` ops (972 bytes each) fit one
    // frame, 68 do not; `frame_spans` splits them at the op-byte budget and
    // as v4 does.
    let l = 1 << 29;
    let route: Vec<v4::Point> = (0..64)
        .map(|i| v4::Point::new([l - i, l, l]).unwrap())
        .collect();
    let moved = v4::DeltaOp::Moved {
        entity: net(u64::MAX),
        points: route,
    };
    let fits: Vec<DeltaOp> = (0..67).map(|_| DeltaOp::V4(moved.clone())).collect();
    let bytes = encode_delta(&delta(fits)).expect("67 maximal ops fit");
    assert_eq!(bytes.len(), 5 + 67 * 972);
    assert!(bytes.len() <= MAX_DELTA_FRAME_BYTES);
    let too_many: Vec<DeltaOp> = (0..68).map(|_| DeltaOp::V4(moved.clone())).collect();
    assert_eq!(
        encode_delta(&delta(too_many.clone())),
        Err(CodecError::FrameTooLarge)
    );
    let unwrapped: Vec<v4::DeltaOp> = (0..68).map(|_| moved.clone()).collect();
    assert_eq!(frame_spans(&too_many), Ok(vec![0..67, 67..68]));
    assert_eq!(codec_v4::frame_spans(&unwrapped), Ok(vec![0..67, 67..68]));
    // An input past the cap is refused before anything is read.
    assert_eq!(
        decode_delta(&vec![5u8; MAX_DELTA_FRAME_BYTES + 1]),
        Err(CodecError::FrameTooLarge)
    );

    // A result is sized like its bytes: 16 + 1 + 1 + 1 + 1 + 1 = 21 bytes.
    let results: Vec<DeltaOp> = (0..3)
        .map(|_| result(1, 41, OperationStatus::Applied))
        .collect();
    assert_eq!(
        frame_spans(&results),
        Ok(std::iter::once(0..3).collect::<Vec<_>>())
    );
}

// ---------------------------------------------------------------------------
// A9 canonical_and_hostile
// ---------------------------------------------------------------------------

fn intent_fixtures() -> Vec<Vec<u8>> {
    let mut out = vec![
        pause_bytes(),
        cat(&[&hdr(), &[4]]),
        cat(&[&hdr(), &[5, 1]]),
        cat(&[&hdr(), &[6, 0, 0, 0]]),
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
    ];
    for value in [
        &[0u8, 1][..],
        &[1, 3],
        &[2, 172, 2],
        &[3, 1],
        &[4, 2, 104, 105],
        &[6, 1, 0, 0],
        &[7, 1, 1, 97, 2, 1],
    ] {
        out.push(one_arg_bytes(value));
    }
    out
}

fn delta_fixtures() -> Vec<Vec<u8>> {
    let mut out = vec![
        delta_bytes(0, &[]),
        cat(&[&[5, 0, 5, 1, 1, 23], &Z16, &[1, 41, 0]]),
        delta_bytes(1, &result_tail(&[1], &[41], &[1, 9, 0])),
        delta_bytes(
            1,
            &cat(&[
                &result_tail(&[1], &[41], &[1, 7, 1, 17]),
                b"rest.in_encounter",
            ]),
        ),
        delta_bytes(2, &cat(&[&[0, 1], &result_tail(&[1], &[41], &[0])])),
    ];
    for (_, tail) in v4_literal_ops() {
        out.push(delta_bytes(1, &tail));
    }
    out
}

#[test]
fn a9_canonical_and_hostile() {
    for bytes in intent_fixtures() {
        let frame = decode_intent(&bytes).expect("fixture decodes");
        assert_eq!(encode_intent(&frame).unwrap(), bytes, "{bytes:02X?}");
        for cut in 0..bytes.len() {
            assert_eq!(
                decode_intent(&bytes[..cut]),
                Err(CodecError::Malformed),
                "prefix {cut} of {bytes:02X?}"
            );
        }
        let mut longer = bytes.clone();
        longer.push(0);
        assert_eq!(decode_intent(&longer), Err(CodecError::Malformed));
        // A non-minimal `seq` (byte 18) decodes and re-encodes minimal.
        let mut loose = bytes[..18].to_vec();
        loose.extend([0x81, 0x00]);
        loose.extend(&bytes[19..]);
        assert_eq!(loose.len(), bytes.len() + 1);
        let again = decode_intent(&loose).expect("a non-minimal varint decodes");
        assert_eq!(again, frame);
        assert_eq!(encode_intent(&again).unwrap(), bytes);
    }
    for bytes in delta_fixtures() {
        let frame = decode_delta(&bytes).expect("fixture decodes");
        assert_eq!(encode_delta(&frame).unwrap(), bytes, "{bytes:02X?}");
        for cut in 0..bytes.len() {
            assert_eq!(
                decode_delta(&bytes[..cut]),
                Err(CodecError::Malformed),
                "prefix {cut} of {bytes:02X?}"
            );
        }
        let mut longer = bytes.clone();
        longer.push(0);
        assert_eq!(decode_delta(&longer), Err(CodecError::Malformed));
        // A non-minimal `event_seq` (byte 3).
        let mut loose = bytes[..3].to_vec();
        loose.extend([0x81, 0x00]);
        loose.extend(&bytes[4..]);
        let again = decode_delta(&loose).expect("a non-minimal varint decodes");
        assert_eq!(again, frame);
        assert_eq!(encode_delta(&again).unwrap(), bytes);
    }
    // A non-minimal result `seq` too.
    let minimal = cat(&[&[5, 0, 5, 1, 1, 23], &Z16, &[1, 41, 0]]);
    let mut loose = minimal[..22].to_vec();
    loose.extend([0x81, 0x00]);
    loose.extend(&minimal[23..]);
    let frame = decode_delta(&loose).expect("a non-minimal result seq decodes");
    assert_eq!(encode_delta(&frame).unwrap(), minimal);
}

// ---------------------------------------------------------------------------
// A10 header_and_precedence
// ---------------------------------------------------------------------------

#[test]
fn a10_header_and_precedence() {
    // Intent header.
    let mut lane1 = pause_bytes();
    lane1[17] = 1;
    assert_eq!(decode_intent(&lane1), Err(CodecError::WrongDirection));
    let mut seq0 = pause_bytes();
    seq0[18] = 0;
    assert_eq!(decode_intent(&seq0), Err(CodecError::Malformed));
    let max_seq = cat(&[&[5], &Z16, &[0], &varint(u64::MAX), &[0, 1, 3]]);
    assert_eq!(decode_intent(&max_seq), Err(CodecError::Malformed));
    let last_seq = cat(&[&[5], &Z16, &[0], &varint(SEQ_LAST), &[0, 1, 3]]);
    assert_eq!(decode_intent(&last_seq).unwrap().seq, SEQ_LAST);
    let mut actor0 = pause_bytes();
    actor0[20] = 0;
    assert_eq!(decode_intent(&actor0), Err(CodecError::Malformed));
    let mut both = pause_bytes();
    both[17] = 1;
    both[18] = 0;
    assert_eq!(decode_intent(&both), Err(CodecError::WrongDirection));
    // Lane on the encode side, and seq.
    let mut frame = intent(IntentBody::Pause);
    frame.lane = 1;
    frame.seq = 0;
    assert_eq!(encode_intent(&frame), Err(CodecError::WrongDirection));
    frame.lane = 0;
    assert_eq!(encode_intent(&frame), Err(CodecError::Malformed));
    frame.seq = u64::MAX;
    assert_eq!(encode_intent(&frame), Err(CodecError::Malformed));
    // Delta lane.
    let mut bad_lane = delta_bytes(0, &[]);
    bad_lane[1] = 1;
    assert_eq!(decode_delta(&bad_lane), Err(CodecError::WrongDirection));
    let mut over_count = delta(vec![]);
    over_count.lane = 1;
    assert_eq!(encode_delta(&over_count), Err(CodecError::WrongDirection));
    // The op count is checked before any op is read.
    assert_eq!(
        decode_delta(&cat(&[&[5, 0, 1, 1], &[0x81, 0x02]])),
        Err(CodecError::LimitExceeded)
    );
    assert_eq!(
        decode_delta(&cat(&[&[5, 0, 1, 1], &[0x80, 0x02]])),
        Err(CodecError::Malformed)
    );

    // Call: id length first, then the target.
    let id_first = cat(&[&hdr(), &[7, 0, 0x81, 0x02], &[b'a'; 257], &[1, 0]]);
    assert_eq!(decode_intent(&id_first), Err(CodecError::LimitExceeded));
    let target_only = cat(&[&hdr(), &[7, 0, 0x01, b'a', 1, 0]]);
    assert_eq!(decode_intent(&target_only), Err(CodecError::Malformed));
    // A value's own refusal comes before the next name's order.
    let value_first = cat(&[&hdr(), &[7, 0, 3], b"a.b", &[0, 2, 1, 97, 8, 1, 97, 0, 0]]);
    assert_eq!(decode_intent(&value_first), Err(CodecError::UnknownMessage));
    let order_only = cat(&[
        &hdr(),
        &[7, 0, 3],
        b"a.b",
        &[0, 2, 1, 97, 0, 0, 1, 97, 0, 0],
    ]);
    assert_eq!(decode_intent(&order_only), Err(CodecError::Malformed));
    // The call bound is the last check of the call.
    let big_bad_tail = {
        let mut bytes = cat(&[&hdr(), &[7, 0], &[8], b"test.big", &[0, 1, 1, 116, 4]]);
        bytes.extend(varint(4_031));
        bytes.extend(vec![b'a'; 4_031]);
        bytes
    };
    assert_eq!(decode_intent(&big_bad_tail), Err(CodecError::LimitExceeded));

    // Result: seq before the status tag.
    assert_eq!(
        dec_err(&result_tail(&[0], &[41], &[2])),
        CodecError::Malformed
    );
    // Flag before the reason length.
    let flag_then_length = cat(&[&result_tail(&[1], &[41], &[1, 9, 1]), &[65], &[b'a'; 65]]);
    assert_eq!(dec_err(&flag_then_length), CodecError::Malformed);
    // Code before the flag.
    assert_eq!(
        dec_err(&result_tail(&[1], &[41], &[1, 12, 1])),
        CodecError::UnknownMessage
    );
    // The code is read before the flag: a bad code with a flag byte that is
    // not a boolean is still the code's error.
    assert_eq!(
        dec_err(&result_tail(&[1], &[41], &[1, 12, 2])),
        CodecError::UnknownMessage
    );
    assert_eq!(
        dec_err(&result_tail(&[1], &[41], &[1, 7, 2])),
        CodecError::Malformed
    );
    // Controls: the same bytes with code 7 and a legal reason decode.
    let control = cat(&[&result_tail(&[1], &[41], &[1, 7, 1, 9]), b"rest.take"]);
    assert!(decode_delta(&delta_bytes(1, &control)).is_ok());
}
