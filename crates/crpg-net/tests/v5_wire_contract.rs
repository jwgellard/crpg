//! T203a two-keys contract tests: protocol v5 wire core. Written from
//! `tasks/T203.md` (Notation, Shared interface, Wire layouts, T203a Behaviour
//! and Tests) alone, through the public `crpg-net` API. Every byte oracle is
//! hand-derived from the layouts (postcard: raw `u8` and `bool`, LEB128
//! varints, zigzag signed ints, length-prefixed UTF-8); none was produced by
//! running the codec under test.

// `frame_spans` returns a `Vec` of ranges; one-range expectations are the point.
#![allow(clippy::single_range_in_vec_init)]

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
    self as p3, DeltaFrame as DeltaFrameV3, DeltaOp as DeltaOpV3, EncounterMode,
    ReceiptStatus as ReceiptStatusV3, RejectionCode,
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
