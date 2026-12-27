//! Bounded `postcard` codec for the explicit v5 lane-0 wire (T203a, ADR-0039
//! F0g part a).
//!
//! v1 to v4 are frozen and untouched. Calling [`decode_intent`] or
//! [`decode_delta`] here is explicit version selection: any other first byte
//! (1, 2, 3, 4, `0x81`, `0x82`, `0x91`, `0xA1`) is
//! [`CodecError::UnsupportedVersion`], and the v1 to v4 codecs refuse byte 5
//! the same way.
//!
//! Intent frame: `version=5, epoch[16], lane, seq, observed_tick, actor, body
//! tag`, then the body: tags 3 and 4 nothing, tag 5 the mode byte, tag 6 one
//! point (each exactly v4's bytes), tag 7 a mode byte (0 apply, 1 preview)
//! then one [`Call`]. Tags 0..=2 are retired. A call is `id` string, a
//! `target` flag and nonzero [`NetId`] when set, an argument count, then per
//! argument a name string and a value. A value is a tag byte (0 bool, 1
//! zigzag `i64`, 2 varint `u64`, 3 zigzag `i32`, 4 string, 5 ULID text, 6
//! count then values, 7 count then key and value pairs).
//!
//! Delta frame: `version=5, lane, server_tick, event_seq, op_count`, then
//! each op: tags 0..=22 are v4's bytes and are decoded only by
//! [`crate::codec_v4`]'s `take_op`; tag 23 is `epoch[16], seq, tick, status`
//! (0 applied; 1 refused, a code byte, a reason flag and, when set, a reason
//! string).
//!
//! The codec checks shape, not meaning: the id grammar, the signature and the
//! target are the host's steps 1 and 2. Decode order is contract: whole-frame
//! cap, empty input, version, header fields, then each field as it is read
//! (every count and length is checked before the bytes it covers and before
//! anything grows; vectors grow by push), trailing-byte reject. Encode checks
//! what decode checks, in the same order, then the frame cap, and never
//! returns partial bytes. The codec never touches `World`.

use core::ops::Range;
use std::collections::BTreeMap;

use crate::codec_v4::{extend_point, take_point};
use crate::protocol::{
    LANE_COMBAT, MAX_DELTA_FRAME_BYTES, MAX_DELTA_OPS, MAX_INTENT_FRAME_BYTES,
    MAX_WIRE_STRING_BYTES, SEQ_FIRST, SEQ_LAST,
};
use crate::protocol_v3::{
    EncounterMode, INTENT_TAG_PAUSE, INTENT_TAG_REQUEST_MODE, INTENT_TAG_UNPAUSE,
    MAX_FRAME_OP_BYTES_V3,
};
use crate::protocol_v4::INTENT_TAG_DECLARE_MOVE;
use crate::protocol_v5::{
    Call, DeltaFrame, DeltaOp, IntentBody, IntentFrame, NetId, OperationResult, OperationStatus,
    ReasonId, RefusalCode, WireValue, DELTA_TAG_OPERATION_RESULT, INTENT_TAG_OPERATION,
    MAX_CALL_ARGS, MAX_CALL_BYTES, MAX_REASON_BYTES, MAX_VALUE_DEPTH, MAX_VALUE_NODES,
    MAX_VALUE_STRING_BYTES, PROTOCOL_VERSION,
};
use crpg_core::Ulid;

/// Shape failure of the explicit v5 wire: the same six variants as v1.
pub use crate::codec::CodecError;

// ---------------------------------------------------------------------------
// postcard plumbing (v4's private helpers duplicated, never shared).
// ---------------------------------------------------------------------------

/// Extends `out` with one `postcard`-encoded primitive.
fn extend<T: serde::Serialize + ?Sized>(out: Vec<u8>, value: &T) -> Result<Vec<u8>, CodecError> {
    postcard::to_extend(value, out).map_err(|_| CodecError::Malformed)
}

/// Decodes one `postcard` primitive from the head of `rest`, advancing it.
///
/// Every `postcard` decode failure (truncation, bad varint/bool) is a
/// [`CodecError::Malformed`].
fn take<'a, T: serde::Deserialize<'a>>(rest: &mut &'a [u8]) -> Result<T, CodecError> {
    let (value, remaining) =
        postcard::take_from_bytes::<T>(rest).map_err(|_| CodecError::Malformed)?;
    *rest = remaining;
    Ok(value)
}

/// Decodes a nonzero replica id.
fn take_net_id(rest: &mut &[u8]) -> Result<NetId, CodecError> {
    let raw: u64 = take(rest)?;
    NetId::new(raw).ok_or(CodecError::Malformed)
}

/// Decodes a lane-0 command sequence number (`SEQ_FIRST..=SEQ_LAST`).
fn take_seq(rest: &mut &[u8]) -> Result<u64, CodecError> {
    let seq: u64 = take(rest)?;
    check_seq(seq)?;
    Ok(seq)
}

/// Validates a sequence number.
fn check_seq(seq: u64) -> Result<(), CodecError> {
    if !(SEQ_FIRST..=SEQ_LAST).contains(&seq) {
        return Err(CodecError::Malformed);
    }
    Ok(())
}

/// Decodes one unsigned LEB128 `postcard` varint from the head of `rest`.
///
/// A truncated or over-long varint is [`CodecError::Malformed`]; the tenth
/// byte may only carry bit 63.
fn take_varint_len(rest: &mut &[u8]) -> Result<u64, CodecError> {
    let mut value: u64 = 0;
    for shift in (0..64).step_by(7) {
        if rest.is_empty() {
            return Err(CodecError::Malformed);
        }
        let byte = rest[0];
        *rest = &rest[1..];
        if shift == 63 && byte > 1 {
            return Err(CodecError::Malformed);
        }
        value |= u64::from(byte & 0x7F) << shift;
        if byte & 0x80 == 0 {
            return Ok(value);
        }
    }
    Err(CodecError::Malformed)
}

/// Borrows one length-prefixed string whose length is at most `max`: a longer
/// declared length is [`CodecError::LimitExceeded`] before the body is read,
/// a short body or invalid UTF-8 is [`CodecError::Malformed`].
fn take_str_max<'a>(rest: &mut &'a [u8], max: usize) -> Result<&'a str, CodecError> {
    let len = take_varint_len(rest)?;
    if len > max as u64 {
        return Err(CodecError::LimitExceeded);
    }
    let len = len as usize;
    if rest.len() < len {
        return Err(CodecError::Malformed);
    }
    let (body, remaining) = rest.split_at(len);
    let text = core::str::from_utf8(body).map_err(|_| CodecError::Malformed)?;
    *rest = remaining;
    Ok(text)
}

/// Decodes one mode byte; 2..=255 is `UnknownMessage`.
fn take_mode(rest: &mut &[u8]) -> Result<EncounterMode, CodecError> {
    let raw: u8 = take(rest)?;
    EncounterMode::from_u8(raw).ok_or(CodecError::UnknownMessage)
}

/// Encodes a string field whose byte length is at most `max`.
fn extend_str_max(out: Vec<u8>, text: &str, max: usize) -> Result<Vec<u8>, CodecError> {
    if text.len() > max {
        return Err(CodecError::LimitExceeded);
    }
    extend(out, text)
}

// ---------------------------------------------------------------------------
// Values and calls.
// ---------------------------------------------------------------------------

/// Counts `added` more nodes: more than [`MAX_VALUE_NODES`] in total is
/// [`CodecError::LimitExceeded`].
fn count_nodes(nodes: &mut usize, added: u64) -> Result<(), CodecError> {
    let total = (*nodes as u64).saturating_add(added);
    if total > MAX_VALUE_NODES as u64 {
        return Err(CodecError::LimitExceeded);
    }
    *nodes = total as usize;
    Ok(())
}

/// Checks that a list or map at `depth` may hold `count` elements: any
/// element at the depth limit is [`CodecError::LimitExceeded`], then the node
/// count (the elements count before any is read).
fn check_container(depth: usize, count: u64, nodes: &mut usize) -> Result<(), CodecError> {
    if count > 0 && depth >= MAX_VALUE_DEPTH {
        return Err(CodecError::LimitExceeded);
    }
    count_nodes(nodes, count)
}

/// Encodes one value at `depth` (the argument root is 1). The caller has
/// already counted this value as one node.
fn extend_value(
    mut out: Vec<u8>,
    value: &WireValue,
    depth: usize,
    nodes: &mut usize,
) -> Result<Vec<u8>, CodecError> {
    match value {
        WireValue::Bool(flag) => {
            out = extend(out, &0u8)?;
            extend(out, flag)
        }
        WireValue::Integer(number) => {
            out = extend(out, &1u8)?;
            extend(out, number)
        }
        WireValue::Unsigned(number) => {
            out = extend(out, &2u8)?;
            extend(out, number)
        }
        WireValue::Fixed(raw) => {
            out = extend(out, &3u8)?;
            extend(out, raw)
        }
        WireValue::Text(text) => {
            out = extend(out, &4u8)?;
            extend_str_max(out, text, MAX_VALUE_STRING_BYTES)
        }
        WireValue::ObjectRef(id) => {
            out = extend(out, &5u8)?;
            extend(out, &id.to_string())
        }
        WireValue::List(items) => {
            out = extend(out, &6u8)?;
            check_container(depth, items.len() as u64, nodes)?;
            out = extend(out, &(items.len() as u64))?;
            for item in items {
                out = extend_value(out, item, depth + 1, nodes)?;
            }
            Ok(out)
        }
        WireValue::Map(entries) => {
            out = extend(out, &7u8)?;
            check_container(depth, entries.len() as u64, nodes)?;
            out = extend(out, &(entries.len() as u64))?;
            for (key, item) in entries {
                out = extend_str_max(out, key, MAX_VALUE_STRING_BYTES)?;
                out = extend_value(out, item, depth + 1, nodes)?;
            }
            Ok(out)
        }
    }
}

/// Decodes one value at `depth`; the caller has already counted it as one
/// node.
fn take_value(rest: &mut &[u8], depth: usize, nodes: &mut usize) -> Result<WireValue, CodecError> {
    let tag: u8 = take(rest)?;
    match tag {
        0 => Ok(WireValue::Bool(take(rest)?)),
        1 => Ok(WireValue::Integer(take(rest)?)),
        2 => Ok(WireValue::Unsigned(take(rest)?)),
        3 => Ok(WireValue::Fixed(take(rest)?)),
        4 => Ok(WireValue::Text(
            take_str_max(rest, MAX_VALUE_STRING_BYTES)?.to_owned(),
        )),
        5 => {
            let text = take_str_max(rest, MAX_WIRE_STRING_BYTES)?;
            let id = text.parse::<Ulid>().map_err(|_| CodecError::Malformed)?;
            Ok(WireValue::ObjectRef(id))
        }
        6 => {
            let count = take_varint_len(rest)?;
            check_container(depth, count, nodes)?;
            let mut items = Vec::new();
            for _ in 0..count {
                items.push(take_value(rest, depth + 1, nodes)?);
            }
            Ok(WireValue::List(items))
        }
        7 => {
            let count = take_varint_len(rest)?;
            check_container(depth, count, nodes)?;
            let mut entries = BTreeMap::new();
            let mut previous: Option<String> = None;
            for _ in 0..count {
                let key = take_str_max(rest, MAX_VALUE_STRING_BYTES)?;
                if previous.as_deref().is_some_and(|last| key <= last) {
                    return Err(CodecError::Malformed);
                }
                previous = Some(key.to_owned());
                let item = take_value(rest, depth + 1, nodes)?;
                entries.insert(key.to_owned(), item);
            }
            Ok(WireValue::Map(entries))
        }
        _ => Err(CodecError::UnknownMessage),
    }
}

/// The encoded length of one bare value after its checks (the root counts as
/// one node).
pub(crate) fn value_len(value: &WireValue) -> Result<usize, CodecError> {
    let mut nodes = 1;
    Ok(extend_value(Vec::new(), value, 1, &mut nodes)?.len())
}

/// Encodes one call: id, target, argument count, then each argument, then the
/// call's own length against [`MAX_CALL_BYTES`].
fn extend_call(mut out: Vec<u8>, call: &Call) -> Result<Vec<u8>, CodecError> {
    let start = out.len();
    out = extend_str_max(out, &call.id, MAX_WIRE_STRING_BYTES)?;
    match call.target {
        None => out = extend(out, &false)?,
        Some(target) => {
            out = extend(out, &true)?;
            out = extend(out, &target.get())?;
        }
    }
    if call.args.len() > MAX_CALL_ARGS {
        return Err(CodecError::LimitExceeded);
    }
    out = extend(out, &(call.args.len() as u64))?;
    let mut nodes = 0usize;
    for (name, value) in &call.args {
        out = extend_str_max(out, name, MAX_WIRE_STRING_BYTES)?;
        count_nodes(&mut nodes, 1)?;
        out = extend_value(out, value, 1, &mut nodes)?;
    }
    if out.len() - start > MAX_CALL_BYTES {
        return Err(CodecError::LimitExceeded);
    }
    Ok(out)
}

/// Decodes one call, checking each field as it is read, then the call's own
/// length against [`MAX_CALL_BYTES`].
fn take_call(rest: &mut &[u8]) -> Result<Call, CodecError> {
    let start = rest.len();
    let id = take_str_max(rest, MAX_WIRE_STRING_BYTES)?.to_owned();
    let has_target: bool = take(rest)?;
    let target = if has_target {
        Some(take_net_id(rest)?)
    } else {
        None
    };
    let count = take_varint_len(rest)?;
    if count > MAX_CALL_ARGS as u64 {
        return Err(CodecError::LimitExceeded);
    }
    let mut args = BTreeMap::new();
    let mut previous: Option<String> = None;
    let mut nodes = 0usize;
    for _ in 0..count {
        let name = take_str_max(rest, MAX_WIRE_STRING_BYTES)?;
        if previous.as_deref().is_some_and(|last| name <= last) {
            return Err(CodecError::Malformed);
        }
        previous = Some(name.to_owned());
        count_nodes(&mut nodes, 1)?;
        let value = take_value(rest, 1, &mut nodes)?;
        args.insert(name.to_owned(), value);
    }
    if start - rest.len() > MAX_CALL_BYTES {
        return Err(CodecError::LimitExceeded);
    }
    Ok(Call { id, target, args })
}

/// The encoded length of one call after every encode-side check
/// ([`crate::protocol_v5::check_call`]'s), at most [`MAX_CALL_BYTES`].
pub fn call_len(call: &Call) -> Result<usize, CodecError> {
    Ok(extend_call(Vec::new(), call)?.len())
}

// ---------------------------------------------------------------------------
// Intent codec.
// ---------------------------------------------------------------------------

/// Encodes one intent frame to its canonical v5 bytes (first byte 5).
///
/// Checks lane (`WrongDirection`), then `seq` (`Malformed`), then writes the
/// layout (a call's checks run as it is written), then enforces
/// [`MAX_INTENT_FRAME_BYTES`] (`FrameTooLarge`).
pub fn encode_intent(frame: &IntentFrame) -> Result<Vec<u8>, CodecError> {
    if frame.lane != LANE_COMBAT {
        return Err(CodecError::WrongDirection);
    }
    check_seq(frame.seq)?;
    let mut out = extend(Vec::new(), &PROTOCOL_VERSION)?;
    out = extend(out, &frame.epoch)?;
    out = extend(out, &frame.lane)?;
    out = extend(out, &frame.seq)?;
    out = extend(out, &frame.observed_tick)?;
    out = extend(out, &frame.actor.get())?;
    match &frame.body {
        IntentBody::Pause => out = extend(out, &INTENT_TAG_PAUSE)?,
        IntentBody::Unpause => out = extend(out, &INTENT_TAG_UNPAUSE)?,
        IntentBody::RequestMode { mode } => {
            out = extend(out, &INTENT_TAG_REQUEST_MODE)?;
            out = extend(out, &mode.as_u8())?;
        }
        IntentBody::DeclareMove { destination } => {
            out = extend(out, &INTENT_TAG_DECLARE_MOVE)?;
            out = extend_point(out, *destination)?;
        }
        IntentBody::Operation { call, preview } => {
            out = extend(out, &INTENT_TAG_OPERATION)?;
            out = extend(out, &u8::from(*preview))?;
            out = extend_call(out, call)?;
        }
    }
    if out.len() > MAX_INTENT_FRAME_BYTES {
        return Err(CodecError::FrameTooLarge);
    }
    Ok(out)
}

/// Decodes one intent frame from its v5 bytes.
///
/// Order: frame cap, empty input, version, epoch, lane, `seq` range,
/// `observed_tick`, nonzero `actor`, body tag, body fields, trailing bytes.
pub fn decode_intent(bytes: &[u8]) -> Result<IntentFrame, CodecError> {
    if bytes.len() > MAX_INTENT_FRAME_BYTES {
        return Err(CodecError::FrameTooLarge);
    }
    let mut rest = bytes;
    let version: u8 = take(&mut rest)?;
    if version != PROTOCOL_VERSION {
        return Err(CodecError::UnsupportedVersion);
    }
    let epoch: [u8; 16] = take(&mut rest)?;
    let lane: u8 = take(&mut rest)?;
    if lane != LANE_COMBAT {
        return Err(CodecError::WrongDirection);
    }
    let seq = take_seq(&mut rest)?;
    let observed_tick: u64 = take(&mut rest)?;
    let actor = take_net_id(&mut rest)?;
    let tag: u8 = take(&mut rest)?;
    let body = match tag {
        INTENT_TAG_PAUSE => IntentBody::Pause,
        INTENT_TAG_UNPAUSE => IntentBody::Unpause,
        INTENT_TAG_REQUEST_MODE => IntentBody::RequestMode {
            mode: take_mode(&mut rest)?,
        },
        INTENT_TAG_DECLARE_MOVE => IntentBody::DeclareMove {
            destination: take_point(&mut rest)?,
        },
        INTENT_TAG_OPERATION => {
            let mode: u8 = take(&mut rest)?;
            let preview = match mode {
                0 => false,
                1 => true,
                _ => return Err(CodecError::UnknownMessage),
            };
            IntentBody::Operation {
                call: take_call(&mut rest)?,
                preview,
            }
        }
        _ => return Err(CodecError::UnknownMessage),
    };
    if !rest.is_empty() {
        return Err(CodecError::Malformed);
    }
    Ok(IntentFrame {
        epoch,
        lane,
        seq,
        observed_tick,
        actor,
        body,
    })
}

// ---------------------------------------------------------------------------
// Delta codec.
// ---------------------------------------------------------------------------

/// Encodes one operation result's fields after its tag: `seq` range, then the
/// status; a reason on a code other than 7 and 8 is `Malformed`.
fn extend_result(mut out: Vec<u8>, result: &OperationResult) -> Result<Vec<u8>, CodecError> {
    check_seq(result.seq)?;
    out = extend(out, &result.epoch)?;
    out = extend(out, &result.seq)?;
    out = extend(out, &result.tick)?;
    match &result.status {
        OperationStatus::Applied => extend(out, &0u8),
        OperationStatus::Refused { code, reason } => {
            out = extend(out, &1u8)?;
            out = extend(out, &code.as_u8())?;
            match reason {
                None => extend(out, &false),
                Some(reason) => {
                    if !code.may_carry_reason() {
                        return Err(CodecError::Malformed);
                    }
                    out = extend(out, &true)?;
                    extend_str_max(out, reason.as_str(), MAX_REASON_BYTES)
                }
            }
        }
    }
}

/// Decodes the fields of an operation result after its tag, each checked when
/// read: `seq` range, status tag, code, reason flag, then the reason.
fn take_result(rest: &mut &[u8]) -> Result<OperationResult, CodecError> {
    let epoch: [u8; 16] = take(rest)?;
    let seq = take_seq(rest)?;
    let tick: u64 = take(rest)?;
    let tag: u8 = take(rest)?;
    let status = match tag {
        0 => OperationStatus::Applied,
        1 => {
            let raw: u8 = take(rest)?;
            let code = RefusalCode::from_u8(raw).ok_or(CodecError::UnknownMessage)?;
            let has_reason: bool = take(rest)?;
            let reason = if has_reason {
                if !code.may_carry_reason() {
                    return Err(CodecError::Malformed);
                }
                let text = take_str_max(rest, MAX_REASON_BYTES)?;
                Some(ReasonId::new(text)?)
            } else {
                None
            };
            OperationStatus::Refused { code, reason }
        }
        _ => return Err(CodecError::UnknownMessage),
    };
    Ok(OperationResult {
        epoch,
        seq,
        tick,
        status,
    })
}

/// Encodes one v5 delta operation, including its tag byte. Tags 0..=22 are
/// written by `codec_v4::extend_op`.
fn extend_op(mut out: Vec<u8>, op: &DeltaOp) -> Result<Vec<u8>, CodecError> {
    match op {
        DeltaOp::V4(inner) => crate::codec_v4::extend_op(out, inner),
        DeltaOp::OperationResult(result) => {
            out = extend(out, &DELTA_TAG_OPERATION_RESULT)?;
            extend_result(out, result)
        }
    }
}

/// Decodes one v5 delta operation, tag byte first. Tags 0..=22 are read only
/// by `codec_v4::take_op`; 24..=255 are [`CodecError::UnknownMessage`].
fn take_op(rest: &mut &[u8]) -> Result<DeltaOp, CodecError> {
    let Some(&tag) = rest.first() else {
        return Err(CodecError::Malformed);
    };
    match tag {
        0..=22 => crate::codec_v4::take_op(rest).map(DeltaOp::V4),
        DELTA_TAG_OPERATION_RESULT => {
            *rest = &rest[1..];
            take_result(rest).map(DeltaOp::OperationResult)
        }
        _ => Err(CodecError::UnknownMessage),
    }
}

/// Greedy split of `ops`, in order, into frame-sized index ranges.
///
/// First runs the per-op encode checks of [`encode_delta`] over every op in
/// order; the first failure is returned and no spans are. Otherwise the
/// returned ranges are contiguous, cover `0..ops.len()` in order, and a frame
/// closes exactly when adding the next op would make it hold more than
/// [`MAX_DELTA_OPS`] ops or more than [`MAX_FRAME_OP_BYTES_V3`] bytes of
/// encoded ops (tags included). Empty input gives no spans. The v5 header is
/// at most 24 bytes, so a lane-0 frame holding one span encodes within
/// [`MAX_DELTA_FRAME_BYTES`] for every `server_tick` and `event_seq`.
pub fn frame_spans(ops: &[DeltaOp]) -> Result<Vec<Range<usize>>, CodecError> {
    let mut sizes = Vec::with_capacity(ops.len());
    for op in ops {
        sizes.push(extend_op(Vec::new(), op)?.len());
    }
    let mut spans = Vec::new();
    let mut start = 0usize;
    let mut bytes = 0usize;
    for (index, size) in sizes.iter().enumerate() {
        let held = index - start;
        if held > 0 && (held + 1 > MAX_DELTA_OPS || bytes + size > MAX_FRAME_OP_BYTES_V3) {
            spans.push(start..index);
            start = index;
            bytes = 0;
        }
        bytes += size;
    }
    if start < ops.len() {
        spans.push(start..ops.len());
    }
    Ok(spans)
}

/// Encodes one v5 delta frame to its canonical bytes.
///
/// Checks lane, op count, then each op in order, then
/// [`MAX_DELTA_FRAME_BYTES`]. No partial bytes are returned on failure.
pub fn encode_delta(frame: &DeltaFrame) -> Result<Vec<u8>, CodecError> {
    if frame.lane != LANE_COMBAT {
        return Err(CodecError::WrongDirection);
    }
    if frame.ops.len() > MAX_DELTA_OPS {
        return Err(CodecError::LimitExceeded);
    }
    let mut out = extend(Vec::new(), &PROTOCOL_VERSION)?;
    out = extend(out, &frame.lane)?;
    out = extend(out, &frame.server_tick)?;
    out = extend(out, &frame.event_seq)?;
    out = extend(out, &(frame.ops.len() as u64))?;
    for op in &frame.ops {
        out = extend_op(out, op)?;
    }
    if out.len() > MAX_DELTA_FRAME_BYTES {
        return Err(CodecError::FrameTooLarge);
    }
    Ok(out)
}

/// Decodes one v5 delta frame from its bytes.
///
/// Order: frame cap, empty input, version, lane, `server_tick`, `event_seq`,
/// op-count bound before any op is read (the vector grows by push), per-op
/// tag then fields, trailing bytes.
pub fn decode_delta(bytes: &[u8]) -> Result<DeltaFrame, CodecError> {
    if bytes.len() > MAX_DELTA_FRAME_BYTES {
        return Err(CodecError::FrameTooLarge);
    }
    let mut rest = bytes;
    let version: u8 = take(&mut rest)?;
    if version != PROTOCOL_VERSION {
        return Err(CodecError::UnsupportedVersion);
    }
    let lane: u8 = take(&mut rest)?;
    if lane != LANE_COMBAT {
        return Err(CodecError::WrongDirection);
    }
    let server_tick: u64 = take(&mut rest)?;
    let event_seq: u64 = take(&mut rest)?;
    let count: u64 = take(&mut rest)?;
    if count > MAX_DELTA_OPS as u64 {
        return Err(CodecError::LimitExceeded);
    }
    // Grows by push: no reservation from the untrusted count.
    let mut ops = Vec::new();
    for _ in 0..count {
        ops.push(take_op(&mut rest)?);
    }
    if !rest.is_empty() {
        return Err(CodecError::Malformed);
    }
    Ok(DeltaFrame {
        lane,
        server_tick,
        event_seq,
        ops,
    })
}
