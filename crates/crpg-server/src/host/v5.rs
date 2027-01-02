//! Host v5 sessions (T204r2; ADR-0039 F0h): a v5 session is a v4 session whose
//! lane-0 frames are v5's. This module holds the decoded operation frame, the
//! resolution of an apply-mode call against the seat's view (Reading 5), the
//! refusal mapping (T203 Reading 10) and the encode helpers that wrap a v4
//! delta as a v5 one.
//!
//! Nothing here tells a player about a creature it may not see: a hidden, an
//! unminted and an uncontrolled actor, and a hidden and an unminted target,
//! each give one status.

use std::collections::BTreeMap;

use crpg_core::EntityId;
use crpg_net::codec::CodecError;
use crpg_net::codec_v4;
use crpg_net::codec_v5;
use crpg_net::protocol::LANE_COMBAT;
use crpg_net::protocol_v3::RejectionCode as CodeV3;
use crpg_net::protocol_v4::{
    DeltaFrame as DeltaFrameV4, DeltaOp as DeltaOpV4, IntentBody as IntentBodyV4,
};
use crpg_net::protocol_v5::{
    Call, DeltaFrame, DeltaOp, IntentBody, IntentFrame, NetId, OperationResult, OperationStatus,
    ReasonId, RefusalCode, WireValue,
};
use crpg_sim::{
    CombatAction, HandlerRefusal, Operation, OperationRefusal, OperationRegistry, World,
    COMBAT_END_TURN, COMBAT_STOP, COMBAT_USE_ABILITY,
};

use crate::host_v3::V3Session;

use super::frames::V3_ENCODE;
use super::grants::lookup;
use super::operation::OperationRejection;
use super::{Decoded, Frame, HostError, Intent, Resolved, Session, HOST_UNBOUND_AREA};

/// One decoded v5 operation intent (V-2): the header and one call.
#[derive(Debug, Clone)]
pub(super) struct OperationFrame {
    pub(super) epoch: [u8; 16],
    pub(super) seq: u64,
    pub(super) observed_tick: u64,
    pub(super) actor: NetId,
    pub(super) call: Call,
    pub(super) preview: bool,
}

/// Whether `session`'s lane-0 frames are v5's.
pub(super) fn is_v5(session: &Session) -> bool {
    session.v3.as_ref().is_some_and(|v3| v3.v5)
}

/// The refusal of a step: `code` with no reason.
fn refused(code: RefusalCode) -> OperationStatus {
    OperationStatus::Refused { code, reason: None }
}

/// The status of every combat-path refusal a v4 frame would get as a
/// `Rejected` receipt (V-5a): `[1, 7, 0]`, `Precondition(Combat(_))`.
pub(super) fn combat_refusal() -> OperationStatus {
    refused(RefusalCode::Precondition)
}

/// A rule id as a wire reason; one that fails `ReasonId::new` is sent as none.
fn reason(rule: &str) -> Option<ReasonId> {
    ReasonId::new(rule).ok()
}

/// T203 Reading 10: the wire status of a sim refusal.
pub(super) fn status_of_refusal(refusal: &OperationRefusal) -> OperationStatus {
    match refusal {
        OperationRefusal::BadOperationId => refused(RefusalCode::BadOperationId),
        OperationRefusal::UnknownOperation => refused(RefusalCode::UnknownOperation),
        OperationRefusal::Arguments(_) => refused(RefusalCode::Arguments),
        OperationRefusal::CallTooLarge => refused(RefusalCode::CallTooLarge),
        OperationRefusal::Target => refused(RefusalCode::Target),
        OperationRefusal::Precondition(HandlerRefusal::Rule(rule)) => OperationStatus::Refused {
            code: RefusalCode::Precondition,
            reason: reason(rule),
        },
        OperationRefusal::Precondition(HandlerRefusal::Combat(_) | HandlerRefusal::Budget) => {
            refused(RefusalCode::Precondition)
        }
        OperationRefusal::Run(HandlerRefusal::Rule(rule)) => OperationStatus::Refused {
            code: RefusalCode::Run,
            reason: reason(rule),
        },
        OperationRefusal::Run(HandlerRefusal::Combat(_)) => refused(RefusalCode::Run),
        OperationRefusal::Run(HandlerRefusal::Budget) | OperationRefusal::Budget => {
            refused(RefusalCode::Budget)
        }
        OperationRefusal::NotAllowedChange { .. } => refused(RefusalCode::NotAllowedChange),
        OperationRefusal::Commit(_) => refused(RefusalCode::Commit),
    }
}

/// The wire status of the entry's refusal.
pub(super) fn status_of_rejection(rejection: &OperationRejection) -> OperationStatus {
    match rejection {
        OperationRejection::Authority => refused(RefusalCode::Authority),
        OperationRejection::Sim(refusal) => status_of_refusal(refusal),
    }
}

/// The receipt code an answered refusal is stored under (`CacheEntry.status`,
/// `AdmissionResult.status`); the wire carries the status itself.
pub(super) fn receipt_code(status: &OperationStatus) -> CodeV3 {
    match status {
        OperationStatus::Refused {
            code: RefusalCode::Authority | RefusalCode::Target,
            ..
        } => CodeV3::NotAuthorized,
        _ => CodeV3::IllegalAction,
    }
}

/// One wire value in `DataValue`'s JSON form.
fn json_of(value: &WireValue) -> serde_json::Value {
    use serde_json::json;
    match value {
        WireValue::Bool(flag) => json!({"type": "bool", "value": flag}),
        WireValue::Integer(number) => json!({"type": "integer", "value": number}),
        WireValue::Unsigned(number) => json!({"type": "unsigned", "value": number}),
        WireValue::Fixed(raw) => json!({"type": "fixed", "value": raw}),
        WireValue::Text(text) => json!({"type": "text", "value": text}),
        WireValue::ObjectRef(id) => json!({"type": "object_ref", "value": id.to_string()}),
        WireValue::List(items) => {
            json!({"type": "list", "value": items.iter().map(json_of).collect::<Vec<_>>()})
        }
        WireValue::Map(entries) => json!({
            "type": "map",
            "value": entries
                .iter()
                .map(|(key, item)| (key.clone(), json_of(item)))
                .collect::<serde_json::Map<_, _>>(),
        }),
    }
}

/// The call's arguments as the sim's `DataValue` of the same kind each (the
/// crate names no `crpg-data` type, so the target type is inferred from the
/// caller's `Operation`); `None` when one does not convert.
fn data_args<T: serde::de::DeserializeOwned>(
    args: &BTreeMap<String, WireValue>,
) -> Option<BTreeMap<String, T>> {
    args.iter()
        .map(|(name, value)| {
            serde_json::from_value(json_of(value))
                .ok()
                .map(|value| (name.clone(), value))
        })
        .collect()
}

/// An entity no call names: `admit` reads no actor, so steps (a) and (c) run
/// on this one before the real actor is resolved.
fn placeholder() -> EntityId {
    serde_json::from_value(serde_json::json!({"index": 0, "generation": 1}))
        .expect("an entity id is an index and a generation")
}

/// Reading 5 and V-5a: resolves one apply-mode call against the seat's current
/// view, first failure wins. `Err` is the one status a refusal sends.
///
/// (a) the id, as `admit` reports it on the call with no target (codes 1, 2);
/// (b) a target with no entity in the view (5); (c) `admit` with the resolved
/// target (3, 4, 5); (d) an actor unmapped or not in the seat's control (6).
/// The three combat ids also need the grants `resolve_v3` needs.
pub(super) fn resolve(
    world: &World,
    registry: &OperationRegistry,
    session: &Session,
    v3: &V3Session,
    frame: &OperationFrame,
) -> Result<Resolved, OperationStatus> {
    let area = world.area().unwrap_or(HOST_UNBOUND_AREA);
    let entity_of = |net: NetId| {
        v3.view
            .entity(net)
            .filter(|key| key.area == area)
            .map(|key| key.entity)
    };
    let call = &frame.call;
    let combat = matches!(
        call.id.as_str(),
        COMBAT_USE_ABILITY | COMBAT_END_TURN | COMBAT_STOP
    );
    let args = data_args(&call.args);
    let probe = |target: Option<EntityId>| Operation {
        id: call.id.clone(),
        actor: placeholder(),
        target,
        args: args.clone().unwrap_or_default(),
    };
    // (a) Only the id grammar and the registered handler can fail here.
    match registry.admit(&probe(None)) {
        Err(OperationRefusal::BadOperationId) => return Err(refused(RefusalCode::BadOperationId)),
        Err(OperationRefusal::UnknownOperation) => {
            return Err(refused(RefusalCode::UnknownOperation))
        }
        _ => {}
    }
    // (b) A hidden and an unminted target are the same: no entity in the view.
    let target = match call.target {
        None => None,
        Some(net) => {
            let entity = entity_of(net).ok_or(refused(RefusalCode::Target))?;
            if combat {
                let grant = lookup(&session.grants, entity);
                if !grant.is_some_and(|grant| grant.present && grant.action_target) {
                    return Err(refused(RefusalCode::Target));
                }
            }
            Some(entity)
        }
    };
    // (c)
    let Some(args) = args else {
        return Err(refused(RefusalCode::Arguments));
    };
    let mut operation = Operation {
        id: call.id.clone(),
        actor: placeholder(),
        target,
        args,
    };
    registry
        .admit(&operation)
        .map_err(|refusal| status_of_refusal(&refusal))?;
    // (d) A hidden, an unminted and an uncontrolled actor are the same.
    let deny = refused(RefusalCode::Authority);
    let actor = entity_of(frame.actor).ok_or_else(|| deny.clone())?;
    if session.control.binary_search(&actor).is_err() {
        return Err(deny);
    }
    if combat {
        let grant = lookup(&session.grants, actor);
        if !grant.is_some_and(|grant| grant.present && grant.action_actor) {
            return Err(deny);
        }
    }
    operation.actor = actor;
    // (e) The combat ids keep v4's path (V-5a): the `CombatAction` whose
    // `to_operation()` is this call's operation.
    let action = if combat {
        let action = match (call.id.as_str(), target, call.args.get("ability")) {
            (COMBAT_USE_ABILITY, Some(target), Some(WireValue::ObjectRef(ability))) => {
                CombatAction::UseAbility {
                    actor,
                    ability: *ability,
                    target,
                }
            }
            (COMBAT_END_TURN, None, _) => CombatAction::EndTurn { actor },
            (COMBAT_STOP, None, _) => CombatAction::Stop { actor },
            _ => return Err(refused(RefusalCode::Arguments)),
        };
        if action.to_operation() != operation {
            return Err(refused(RefusalCode::Arguments));
        }
        Some(action)
    } else {
        None
    };
    Ok(match action {
        Some(action) => Resolved::combat(actor, action),
        None => Resolved {
            actor,
            intent: Intent::Operation(operation),
            combat: None,
        },
    })
}

/// The ops of one v5 frame: `result` first (it takes a receipt's place), then
/// every v4 op as `DeltaOp::V4` (V-9).
fn wrapped(ops: Vec<DeltaOpV4>, result: Option<OperationResult>) -> Vec<DeltaOp> {
    result
        .map(DeltaOp::OperationResult)
        .into_iter()
        .chain(ops.into_iter().map(DeltaOp::V4))
        .collect()
}

/// One lane-0 delta frame in the session's codec: v4's, or for a v5 session
/// the same ops wrapped (V-9) with `result`, if any, leading.
pub(super) fn encode_delta(
    v5: bool,
    tick: u64,
    event_seq: u64,
    ops: Vec<DeltaOpV4>,
    result: Option<OperationResult>,
) -> Result<Vec<u8>, CodecError> {
    if v5 {
        codec_v5::encode_delta(&DeltaFrame {
            lane: LANE_COMBAT,
            server_tick: tick,
            event_seq,
            ops: wrapped(ops, result),
        })
    } else {
        codec_v4::encode_delta(&DeltaFrameV4 {
            lane: LANE_COMBAT,
            server_tick: tick,
            event_seq,
            ops,
        })
    }
}

/// Cuts `ops` (with `result` leading on a v5 session) into frames by the
/// session's `frame_spans` and encodes each at the next `event_seq`.
pub(super) fn encode_page(
    v5: bool,
    tick: u64,
    first_event_seq: u64,
    ops: Vec<DeltaOpV4>,
    result: Option<OperationResult>,
) -> Result<Vec<(u64, Vec<u8>)>, HostError> {
    let mut frames = Vec::new();
    let mut event_seq = first_event_seq;
    if v5 {
        let all = wrapped(ops, result);
        let spans = codec_v5::frame_spans(&all).map_err(|_| HostError::Invariant(V3_ENCODE))?;
        for span in spans {
            let bytes = codec_v5::encode_delta(&DeltaFrame {
                lane: LANE_COMBAT,
                server_tick: tick,
                event_seq,
                ops: all[span].to_vec(),
            })
            .map_err(|_| HostError::Invariant(V3_ENCODE))?;
            frames.push((event_seq, bytes));
            event_seq = event_seq
                .checked_add(1)
                .ok_or(HostError::CounterExhausted)?;
        }
    } else {
        let spans = codec_v4::frame_spans(&ops).map_err(|_| HostError::Invariant(V3_ENCODE))?;
        for span in spans {
            let bytes = codec_v4::encode_delta(&DeltaFrameV4 {
                lane: LANE_COMBAT,
                server_tick: tick,
                event_seq,
                ops: ops[span].to_vec(),
            })
            .map_err(|_| HostError::Invariant(V3_ENCODE))?;
            frames.push((event_seq, bytes));
            event_seq = event_seq
                .checked_add(1)
                .ok_or(HostError::CounterExhausted)?;
        }
    }
    Ok(frames)
}

/// V-2: decodes one v5 intent. Bodies 3..=6 become the v4 frame they are at
/// their own tags; body 7 becomes an [`OperationFrame`].
pub(super) fn decode(bytes: &[u8]) -> Result<Decoded, CodecError> {
    let frame = codec_v5::decode_intent(bytes)?;
    let body = match frame.body {
        IntentBody::Pause => IntentBodyV4::Pause,
        IntentBody::Unpause => IntentBodyV4::Unpause,
        IntentBody::RequestMode { mode } => IntentBodyV4::RequestMode { mode },
        IntentBody::DeclareMove { destination } => IntentBodyV4::DeclareMove { destination },
        IntentBody::Operation { call, preview } => {
            return Ok(Decoded::Operation(OperationFrame {
                epoch: frame.epoch,
                seq: frame.seq,
                observed_tick: frame.observed_tick,
                actor: frame.actor,
                call,
                preview,
            }));
        }
    };
    Ok(Decoded::V4(Frame {
        epoch: frame.epoch,
        seq: frame.seq,
        observed_tick: frame.observed_tick,
        actor: frame.actor,
        body,
    }))
}

/// V-2: the canonical bytes of a decoded v5 frame, `encode_intent` of it (a v4
/// body at its own v5 tag); the raw bytes when it cannot be re-encoded.
pub(super) fn canonical(decoded: &Decoded, raw: &[u8]) -> Vec<u8> {
    let (epoch, seq, observed_tick, actor, body) = match decoded {
        Decoded::V4(frame) => {
            let body = match frame.body {
                IntentBodyV4::Pause => IntentBody::Pause,
                IntentBodyV4::Unpause => IntentBody::Unpause,
                IntentBodyV4::RequestMode { mode } => IntentBody::RequestMode { mode },
                IntentBodyV4::DeclareMove { destination } => {
                    IntentBody::DeclareMove { destination }
                }
                _ => return raw.to_vec(),
            };
            (
                frame.epoch,
                frame.seq,
                frame.observed_tick,
                frame.actor,
                body,
            )
        }
        Decoded::Operation(frame) => (
            frame.epoch,
            frame.seq,
            frame.observed_tick,
            frame.actor,
            IntentBody::Operation {
                call: frame.call.clone(),
                preview: frame.preview,
            },
        ),
    };
    codec_v5::encode_intent(&IntentFrame {
        epoch,
        lane: LANE_COMBAT,
        seq,
        observed_tick,
        actor,
        body,
    })
    .unwrap_or_else(|_| raw.to_vec())
}
