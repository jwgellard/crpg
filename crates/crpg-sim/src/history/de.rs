//! The hand-written history decoders and their bounded visitors (S2: moved out of `history.rs`, text unchanged).

use std::cell::Cell;
use std::fmt;

use serde::de::{DeserializeSeed, Error as DeError, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};

use crpg_core::{EntityId, Fx16_16, Tick, Ulid};
use crpg_data::{is_operation_id, MAX_OPERATION_ID_BYTES};

use crate::combat::EncounterMode;
use crate::movement::MAX_ROUTE_POINTS;
use crate::world::World;

use super::event::{HistoryEnvelope, HistoryEvent};
use super::{
    is_valid_outcome, HistoryWorld, Journal, HISTORY_VERSION, HISTORY_VERSION_V1,
    HISTORY_VERSION_V2, HISTORY_VERSION_V3, MAX_HISTORY_BYTES, MAX_HISTORY_EVENTS,
    MAX_HISTORY_STRING_BYTES, MAX_OPERATION_CALL_BYTES,
};

impl<'de> Deserialize<'de> for HistoryEnvelope {
    /// Decodes one envelope, rejecting duplicate, unknown, or missing keys.
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_map(EnvelopeVisitor)
    }
}

/// The [`HistoryEnvelope`] map visitor: duplicate-rejecting, order-free.
struct EnvelopeVisitor;

impl<'de> Visitor<'de> for EnvelopeVisitor {
    type Value = HistoryEnvelope;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a history envelope with `tick`, `seq`, and `payload`")
    }

    fn visit_map<A>(self, mut map: A) -> Result<HistoryEnvelope, A::Error>
    where
        A: MapAccess<'de>,
    {
        let mut tick: Option<Tick> = None;
        let mut seq: Option<u64> = None;
        let mut payload: Option<HistoryEvent> = None;
        while let Some(key) = map.next_key::<String>()? {
            match key.as_str() {
                "tick" => {
                    if tick.is_some() {
                        return Err(A::Error::custom("duplicate history envelope field `tick`"));
                    }
                    tick = Some(map.next_value()?);
                }
                "seq" => {
                    if seq.is_some() {
                        return Err(A::Error::custom("duplicate history envelope field `seq`"));
                    }
                    seq = Some(map.next_value()?);
                }
                "payload" => {
                    if payload.is_some() {
                        return Err(A::Error::custom(
                            "duplicate history envelope field `payload`",
                        ));
                    }
                    payload = Some(map.next_value()?);
                }
                _ => {
                    return Err(A::Error::custom("unknown history envelope field"));
                }
            }
        }
        let tick = tick.ok_or_else(|| A::Error::custom("history envelope misses `tick`"))?;
        let seq = seq.ok_or_else(|| A::Error::custom("history envelope misses `seq`"))?;
        let payload =
            payload.ok_or_else(|| A::Error::custom("history envelope misses `payload`"))?;
        Ok(HistoryEnvelope { tick, seq, payload })
    }
}

/// One core-closed entity reference inside a history payload.
///
/// Deserialization is manual so a duplicate `entity` key fails instead of
/// silently keeping the last value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct EntityRef {
    /// The referenced entity; historical references may name despawned
    /// generations and are never liveness-checked.
    entity: EntityId,
}

impl<'de> Deserialize<'de> for EntityRef {
    /// Decodes one entity reference, rejecting duplicate/unknown/missing keys.
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_map(EntityRefVisitor)
    }
}

/// The [`EntityRef`] map visitor.
struct EntityRefVisitor;

impl<'de> Visitor<'de> for EntityRefVisitor {
    type Value = EntityRef;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a history entity reference with `entity`")
    }

    fn visit_map<A>(self, mut map: A) -> Result<EntityRef, A::Error>
    where
        A: MapAccess<'de>,
    {
        let mut entity: Option<EntityId> = None;
        while let Some(key) = map.next_key::<String>()? {
            match key.as_str() {
                "entity" => {
                    if entity.is_some() {
                        return Err(A::Error::custom("duplicate history payload field `entity`"));
                    }
                    entity = Some(map.next_value()?);
                }
                _ => {
                    return Err(A::Error::custom("unknown history payload field"));
                }
            }
        }
        let entity = entity.ok_or_else(|| A::Error::custom("history payload misses `entity`"))?;
        Ok(EntityRef { entity })
    }
}

/// The decoded `action_resolved` payload before retention checks.
///
/// Deserialization is manual so duplicate keys fail instead of silently
/// keeping the last value. The outcome still decodes through
/// [`deserialize_bounded_outcome`], so an oversized outcome fails while its
/// field decodes, before the trailing `damage` field and before any
/// retained copy.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ActionResolvedFields {
    /// The acting combatant.
    actor: EntityId,
    /// The targeted combatant.
    target: EntityId,
    /// The ability that was used.
    ability: Ulid,
    /// The symbolic outcome text, length-checked during decoding before
    /// any retained copy is made.
    outcome: String,
    /// The reported flat damage.
    damage: u32,
}

/// One bounded history outcome string: length-checked during field decoding.
struct BoundedOutcome(String);

impl<'de> Deserialize<'de> for BoundedOutcome {
    /// Decodes through [`deserialize_bounded_outcome`].
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserialize_bounded_outcome(deserializer).map(BoundedOutcome)
    }
}

impl<'de> Deserialize<'de> for ActionResolvedFields {
    /// Decodes one payload, rejecting duplicate/unknown/missing keys.
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_map(ActionResolvedVisitor)
    }
}

/// The [`ActionResolvedFields`] map visitor: duplicate-rejecting, order-free.
struct ActionResolvedVisitor;

impl<'de> Visitor<'de> for ActionResolvedVisitor {
    type Value = ActionResolvedFields;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("an `action_resolved` payload with its five fields")
    }

    fn visit_map<A>(self, mut map: A) -> Result<ActionResolvedFields, A::Error>
    where
        A: MapAccess<'de>,
    {
        let mut actor: Option<EntityId> = None;
        let mut target: Option<EntityId> = None;
        let mut ability: Option<Ulid> = None;
        let mut outcome: Option<String> = None;
        let mut damage: Option<u32> = None;
        while let Some(key) = map.next_key::<String>()? {
            match key.as_str() {
                "actor" => {
                    if actor.is_some() {
                        return Err(A::Error::custom("duplicate history payload field `actor`"));
                    }
                    actor = Some(map.next_value()?);
                }
                "target" => {
                    if target.is_some() {
                        return Err(A::Error::custom("duplicate history payload field `target`"));
                    }
                    target = Some(map.next_value()?);
                }
                "ability" => {
                    if ability.is_some() {
                        return Err(A::Error::custom(
                            "duplicate history payload field `ability`",
                        ));
                    }
                    ability = Some(map.next_value()?);
                }
                "outcome" => {
                    if outcome.is_some() {
                        return Err(A::Error::custom(
                            "duplicate history payload field `outcome`",
                        ));
                    }
                    outcome = Some(map.next_value::<BoundedOutcome>()?.0);
                }
                "damage" => {
                    if damage.is_some() {
                        return Err(A::Error::custom("duplicate history payload field `damage`"));
                    }
                    damage = Some(map.next_value()?);
                }
                _ => {
                    return Err(A::Error::custom("unknown history payload field"));
                }
            }
        }
        let actor = actor.ok_or_else(|| A::Error::custom("history payload misses `actor`"))?;
        let target = target.ok_or_else(|| A::Error::custom("history payload misses `target`"))?;
        let ability =
            ability.ok_or_else(|| A::Error::custom("history payload misses `ability`"))?;
        let outcome =
            outcome.ok_or_else(|| A::Error::custom("history payload misses `outcome`"))?;
        let damage = damage.ok_or_else(|| A::Error::custom("history payload misses `damage`"))?;
        Ok(ActionResolvedFields {
            actor,
            target,
            ability,
            outcome,
            damage,
        })
    }
}

/// Deserializes one history outcome string with its byte length checked
/// before the retained copy is made.
///
/// `visit_str`/`visit_borrowed_str` check the decoded text length before
/// calling `to_owned`, so an oversized unescaped outcome borrowed from the
/// input is rejected without allocating a second retained copy; escaped
/// input may still hold transient parser scratch (bounded by T022's
/// pre-parse host input cap), but no oversized string is ever retained.
/// `visit_string` covers deserializers that hand over ownership (for
/// example `serde_json::Value` in tests) by checking before accepting.
/// Vocabulary validation stays in [`PayloadVisitor`] so both layers report
/// their own failure before the envelope is retained.
fn deserialize_bounded_outcome<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: Deserializer<'de>,
{
    struct BoundedOutcomeVisitor;

    impl Visitor<'_> for BoundedOutcomeVisitor {
        type Value = String;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("a history outcome string of at most 256 bytes")
        }

        fn visit_str<E>(self, value: &str) -> Result<String, E>
        where
            E: DeError,
        {
            if value.len() > MAX_HISTORY_STRING_BYTES {
                return Err(E::custom("history outcome exceeds 256 bytes"));
            }
            Ok(value.to_owned())
        }

        fn visit_borrowed_str<E>(self, value: &str) -> Result<String, E>
        where
            E: DeError,
        {
            if value.len() > MAX_HISTORY_STRING_BYTES {
                return Err(E::custom("history outcome exceeds 256 bytes"));
            }
            Ok(value.to_owned())
        }

        fn visit_string<E>(self, value: String) -> Result<String, E>
        where
            E: DeError,
        {
            if value.len() > MAX_HISTORY_STRING_BYTES {
                return Err(E::custom("history outcome exceeds 256 bytes"));
            }
            Ok(value)
        }
    }

    deserializer.deserialize_str(BoundedOutcomeVisitor)
}

/// The decoded `turn_started` payload.
///
/// Deserialization is manual so a duplicate key fails instead of silently
/// keeping the last value.
#[derive(Debug, Clone, PartialEq, Eq)]
struct TurnStartedFields {
    /// The incoming turn head.
    actor: EntityId,
    /// The widened combat round.
    round: u64,
}

impl<'de> Deserialize<'de> for TurnStartedFields {
    /// Decodes one payload, rejecting duplicate/unknown/missing keys.
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_map(TurnStartedVisitor)
    }
}

/// The [`TurnStartedFields`] map visitor.
struct TurnStartedVisitor;

impl<'de> Visitor<'de> for TurnStartedVisitor {
    type Value = TurnStartedFields;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a `turn_started` payload with `actor` and `round`")
    }

    fn visit_map<A>(self, mut map: A) -> Result<TurnStartedFields, A::Error>
    where
        A: MapAccess<'de>,
    {
        let mut actor: Option<EntityId> = None;
        let mut round: Option<u64> = None;
        while let Some(key) = map.next_key::<String>()? {
            match key.as_str() {
                "actor" => {
                    if actor.is_some() {
                        return Err(A::Error::custom("duplicate history payload field `actor`"));
                    }
                    actor = Some(map.next_value()?);
                }
                "round" => {
                    if round.is_some() {
                        return Err(A::Error::custom("duplicate history payload field `round`"));
                    }
                    round = Some(map.next_value()?);
                }
                _ => {
                    return Err(A::Error::custom("unknown history payload field"));
                }
            }
        }
        let actor = actor.ok_or_else(|| A::Error::custom("history payload misses `actor`"))?;
        let round = round.ok_or_else(|| A::Error::custom("history payload misses `round`"))?;
        Ok(TurnStartedFields { actor, round })
    }
}

/// The decoded `encounter_ended` payload.
///
/// Deserialization is manual so a duplicate key fails instead of silently
/// keeping the last value.
#[derive(Debug, Clone, PartialEq, Eq)]
struct EncounterEndedFields {
    /// The naturally completed encounter.
    encounter: Ulid,
    /// The widened closing round.
    round: u64,
}

impl<'de> Deserialize<'de> for EncounterEndedFields {
    /// Decodes one payload, rejecting duplicate/unknown/missing keys.
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_map(EncounterEndedVisitor)
    }
}

/// The [`EncounterEndedFields`] map visitor.
struct EncounterEndedVisitor;

impl<'de> Visitor<'de> for EncounterEndedVisitor {
    type Value = EncounterEndedFields;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("an `encounter_ended` payload with `encounter` and `round`")
    }

    fn visit_map<A>(self, mut map: A) -> Result<EncounterEndedFields, A::Error>
    where
        A: MapAccess<'de>,
    {
        let mut encounter: Option<Ulid> = None;
        let mut round: Option<u64> = None;
        while let Some(key) = map.next_key::<String>()? {
            match key.as_str() {
                "encounter" => {
                    if encounter.is_some() {
                        return Err(A::Error::custom(
                            "duplicate history payload field `encounter`",
                        ));
                    }
                    encounter = Some(map.next_value()?);
                }
                "round" => {
                    if round.is_some() {
                        return Err(A::Error::custom("duplicate history payload field `round`"));
                    }
                    round = Some(map.next_value()?);
                }
                _ => {
                    return Err(A::Error::custom("unknown history payload field"));
                }
            }
        }
        let encounter =
            encounter.ok_or_else(|| A::Error::custom("history payload misses `encounter`"))?;
        let round = round.ok_or_else(|| A::Error::custom("history payload misses `round`"))?;
        Ok(EncounterEndedFields { encounter, round })
    }
}

/// The decoded `round_started` payload (version 2).
///
/// Deserialization is manual so a duplicate key fails instead of silently
/// keeping the last value.
#[derive(Debug, Clone, PartialEq, Eq)]
struct RoundStartedFields {
    /// The widened real-time round.
    round: u64,
}

impl<'de> Deserialize<'de> for RoundStartedFields {
    /// Decodes one payload, rejecting duplicate/unknown/missing keys.
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_map(RoundStartedVisitor)
    }
}

/// The [`RoundStartedFields`] map visitor.
struct RoundStartedVisitor;

impl<'de> Visitor<'de> for RoundStartedVisitor {
    type Value = RoundStartedFields;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a `round_started` payload with `round`")
    }

    fn visit_map<A>(self, mut map: A) -> Result<RoundStartedFields, A::Error>
    where
        A: MapAccess<'de>,
    {
        let mut round: Option<u64> = None;
        while let Some(key) = map.next_key::<String>()? {
            match key.as_str() {
                "round" => {
                    if round.is_some() {
                        return Err(A::Error::custom("duplicate history payload field `round`"));
                    }
                    round = Some(map.next_value()?);
                }
                _ => {
                    return Err(A::Error::custom("unknown history payload field"));
                }
            }
        }
        let round = round.ok_or_else(|| A::Error::custom("history payload misses `round`"))?;
        Ok(RoundStartedFields { round })
    }
}

/// The decoded `mode_changed` payload (version 2).
///
/// Deserialization is manual so a duplicate key fails instead of silently
/// keeping the last value.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ModeChangedFields {
    /// The mode now in force.
    mode: EncounterMode,
    /// The widened round the switch started.
    round: u64,
}

impl<'de> Deserialize<'de> for ModeChangedFields {
    /// Decodes one payload, rejecting duplicate/unknown/missing keys.
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_map(ModeChangedVisitor)
    }
}

/// The [`ModeChangedFields`] map visitor.
struct ModeChangedVisitor;

impl<'de> Visitor<'de> for ModeChangedVisitor {
    type Value = ModeChangedFields;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a `mode_changed` payload with `mode` and `round`")
    }

    fn visit_map<A>(self, mut map: A) -> Result<ModeChangedFields, A::Error>
    where
        A: MapAccess<'de>,
    {
        let mut mode: Option<EncounterMode> = None;
        let mut round: Option<u64> = None;
        while let Some(key) = map.next_key::<String>()? {
            match key.as_str() {
                "mode" => {
                    if mode.is_some() {
                        return Err(A::Error::custom("duplicate history payload field `mode`"));
                    }
                    mode = Some(map.next_value()?);
                }
                "round" => {
                    if round.is_some() {
                        return Err(A::Error::custom("duplicate history payload field `round`"));
                    }
                    round = Some(map.next_value()?);
                }
                _ => {
                    return Err(A::Error::custom("unknown history payload field"));
                }
            }
        }
        let mode = mode.ok_or_else(|| A::Error::custom("history payload misses `mode`"))?;
        let round = round.ok_or_else(|| A::Error::custom("history payload misses `round`"))?;
        Ok(ModeChangedFields { mode, round })
    }
}

/// The decoded `order_ended` payload (version 2).
///
/// Deserialization is manual so a duplicate key fails instead of silently
/// keeping the last value. It has its own `actor` visitor: [`EntityRef`]
/// names its key `entity`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct OrderEndedFields {
    /// The combatant whose order ended.
    actor: EntityId,
}

impl<'de> Deserialize<'de> for OrderEndedFields {
    /// Decodes one payload, rejecting duplicate/unknown/missing keys.
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_map(OrderEndedVisitor)
    }
}

/// The [`OrderEndedFields`] map visitor.
struct OrderEndedVisitor;

impl<'de> Visitor<'de> for OrderEndedVisitor {
    type Value = OrderEndedFields;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("an `order_ended` payload with `actor`")
    }

    fn visit_map<A>(self, mut map: A) -> Result<OrderEndedFields, A::Error>
    where
        A: MapAccess<'de>,
    {
        let mut actor: Option<EntityId> = None;
        while let Some(key) = map.next_key::<String>()? {
            match key.as_str() {
                "actor" => {
                    if actor.is_some() {
                        return Err(A::Error::custom("duplicate history payload field `actor`"));
                    }
                    actor = Some(map.next_value()?);
                }
                _ => {
                    return Err(A::Error::custom("unknown history payload field"));
                }
            }
        }
        let actor = actor.ok_or_else(|| A::Error::custom("history payload misses `actor`"))?;
        Ok(OrderEndedFields { actor })
    }
}

/// The decoded points of a `moved` payload: 2 to [`MAX_ROUTE_POINTS`] points.
#[derive(Debug, Clone, PartialEq, Eq)]
struct MovePoints(Vec<[Fx16_16; 3]>);

impl<'de> Deserialize<'de> for MovePoints {
    /// Decodes the sequence through a bounded visitor.
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_seq(MovePointsVisitor)
    }
}

/// The [`MovePoints`] sequence visitor: ignores the size hint, rejects a
/// 65th element before decoding it and a sequence below 2 points.
struct MovePointsVisitor;

impl<'de> Visitor<'de> for MovePointsVisitor {
    type Value = MovePoints;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a `moved` points sequence of 2 to 64 `[x, y, z]` points")
    }

    fn visit_seq<A>(self, mut seq: A) -> Result<MovePoints, A::Error>
    where
        A: SeqAccess<'de>,
    {
        let mut points: Vec<[Fx16_16; 3]> = Vec::new();
        while points.len() < MAX_ROUTE_POINTS {
            match seq.next_element::<[Fx16_16; 3]>()? {
                Some(point) => points.push(point),
                None => break,
            }
        }
        if points.len() == MAX_ROUTE_POINTS
            && seq.next_element::<serde::de::IgnoredAny>()?.is_some()
        {
            return Err(A::Error::custom("history move points exceed 64"));
        }
        if points.len() < 2 {
            return Err(A::Error::custom("history move points below 2"));
        }
        Ok(MovePoints(points))
    }
}

/// The decoded `moved` payload (version 3).
///
/// Deserialization is manual so a duplicate key fails instead of silently
/// keeping the last value. Keys are processed in stream order, so the first
/// bad key or value wins; the missing-key checks run after the map ends.
#[derive(Debug, Clone, PartialEq, Eq)]
struct MovedFields {
    /// The creature that moved.
    entity: EntityId,
    /// The route walked.
    points: MovePoints,
}

impl<'de> Deserialize<'de> for MovedFields {
    /// Decodes one payload, rejecting duplicate/unknown/missing keys.
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_map(MovedVisitor)
    }
}

/// The [`MovedFields`] map visitor.
struct MovedVisitor;

impl<'de> Visitor<'de> for MovedVisitor {
    type Value = MovedFields;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a `moved` payload with `entity` and `points`")
    }

    fn visit_map<A>(self, mut map: A) -> Result<MovedFields, A::Error>
    where
        A: MapAccess<'de>,
    {
        let mut entity: Option<EntityId> = None;
        let mut points: Option<MovePoints> = None;
        while let Some(key) = map.next_key::<String>()? {
            match key.as_str() {
                "entity" => {
                    if entity.is_some() {
                        return Err(A::Error::custom("duplicate history payload field `entity`"));
                    }
                    entity = Some(map.next_value()?);
                }
                "points" => {
                    if points.is_some() {
                        return Err(A::Error::custom("duplicate history payload field `points`"));
                    }
                    points = Some(map.next_value()?);
                }
                _ => {
                    return Err(A::Error::custom("unknown history payload field"));
                }
            }
        }
        let entity = entity.ok_or_else(|| A::Error::custom("history payload misses `entity`"))?;
        let points = points.ok_or_else(|| A::Error::custom("history payload misses `points`"))?;
        Ok(MovedFields { entity, points })
    }
}

/// One bounded history text seed: its byte length is checked before the
/// string is kept, with the caller's failure text (T182a).
struct BoundedText {
    /// The most bytes the text may hold.
    limit: usize,
    /// The failure text for a longer string.
    message: &'static str,
}

impl<'de> DeserializeSeed<'de> for BoundedText {
    type Value = String;

    fn deserialize<D>(self, deserializer: D) -> Result<String, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_str(self)
    }
}

impl Visitor<'_> for BoundedText {
    type Value = String;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "a history string of at most {} bytes",
            self.limit
        )
    }

    fn visit_str<E>(self, value: &str) -> Result<String, E>
    where
        E: DeError,
    {
        if value.len() > self.limit {
            return Err(E::custom(self.message));
        }
        Ok(value.to_owned())
    }

    fn visit_borrowed_str<E>(self, value: &str) -> Result<String, E>
    where
        E: DeError,
    {
        if value.len() > self.limit {
            return Err(E::custom(self.message));
        }
        Ok(value.to_owned())
    }

    fn visit_string<E>(self, value: String) -> Result<String, E>
    where
        E: DeError,
    {
        if value.len() > self.limit {
            return Err(E::custom(self.message));
        }
        Ok(value)
    }
}

/// The decoded `operation` payload (version 4).
///
/// Deserialization is manual so a duplicate key fails instead of silently
/// keeping the last value. The id and the call decode through
/// [`BoundedText`], so an oversized string fails while its field decodes,
/// before any retained copy.
#[derive(Debug, Clone, PartialEq, Eq)]
struct OperationFields {
    /// The operation id, at most 64 bytes.
    id: String,
    /// The operation's actor.
    actor: EntityId,
    /// The operation's target, if any.
    target: Option<EntityId>,
    /// The canonical call text, at most `MAX_OPERATION_CALL_BYTES` bytes.
    call: String,
}

impl<'de> Deserialize<'de> for OperationFields {
    /// Decodes one payload, rejecting duplicate/unknown/missing keys.
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_map(OperationVisitor)
    }
}

/// The [`OperationFields`] map visitor: duplicate-rejecting, order-free.
struct OperationVisitor;

impl<'de> Visitor<'de> for OperationVisitor {
    type Value = OperationFields;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("an `operation` payload with `id`, `actor`, `target` and `call`")
    }

    fn visit_map<A>(self, mut map: A) -> Result<OperationFields, A::Error>
    where
        A: MapAccess<'de>,
    {
        let mut id: Option<String> = None;
        let mut actor: Option<EntityId> = None;
        let mut target: Option<Option<EntityId>> = None;
        let mut call: Option<String> = None;
        while let Some(key) = map.next_key::<String>()? {
            match key.as_str() {
                "id" => {
                    if id.is_some() {
                        return Err(A::Error::custom("duplicate history payload field `id`"));
                    }
                    id = Some(map.next_value_seed(BoundedText {
                        limit: MAX_OPERATION_ID_BYTES,
                        message: "history operation id exceeds 64 bytes",
                    })?);
                }
                "actor" => {
                    if actor.is_some() {
                        return Err(A::Error::custom("duplicate history payload field `actor`"));
                    }
                    actor = Some(map.next_value()?);
                }
                "target" => {
                    if target.is_some() {
                        return Err(A::Error::custom("duplicate history payload field `target`"));
                    }
                    target = Some(map.next_value()?);
                }
                "call" => {
                    if call.is_some() {
                        return Err(A::Error::custom("duplicate history payload field `call`"));
                    }
                    call = Some(map.next_value_seed(BoundedText {
                        limit: MAX_OPERATION_CALL_BYTES,
                        message: "history operation call exceeds its bound",
                    })?);
                }
                _ => {
                    return Err(A::Error::custom("unknown history payload field"));
                }
            }
        }
        let id = id.ok_or_else(|| A::Error::custom("history payload misses `id`"))?;
        let actor = actor.ok_or_else(|| A::Error::custom("history payload misses `actor`"))?;
        let target = target.ok_or_else(|| A::Error::custom("history payload misses `target`"))?;
        let call = call.ok_or_else(|| A::Error::custom("history payload misses `call`"))?;
        Ok(OperationFields {
            id,
            actor,
            target,
            call,
        })
    }
}

impl<'de> Deserialize<'de> for HistoryEvent {
    /// Decodes one adjacent-tagged payload, requiring `type` before `value`.
    ///
    /// The reverse order is rejected before its value is decoded or
    /// buffered; the selected payload then decodes directly with no
    /// intermediate `serde_json::Value` or Serde content buffer. Outcome
    /// byte length is bounded during field decoding (before any retained
    /// copy) and re-checked here, and the outcome vocabulary is validated.
    /// Other payload field order is unrestricted; duplicate, unknown, or
    /// missing payload keys fail.
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_map(PayloadVisitor)
    }
}

/// The [`HistoryEvent`] payload visitor: streaming tag order, direct decode.
struct PayloadVisitor;

impl<'de> Visitor<'de> for PayloadVisitor {
    type Value = HistoryEvent;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("an adjacent-tagged history payload with `type` before `value`")
    }

    fn visit_map<A>(self, mut map: A) -> Result<HistoryEvent, A::Error>
    where
        A: MapAccess<'de>,
    {
        let first: Option<String> = map.next_key()?;
        match first.as_deref() {
            Some("type") => {}
            _ => {
                return Err(A::Error::custom(
                    "history payload requires `type` before `value`",
                ));
            }
        }
        let tag: String = map.next_value()?;
        let second: Option<String> = map.next_key()?;
        match second.as_deref() {
            Some("value") => {}
            _ => {
                return Err(A::Error::custom(
                    "history payload requires `value` after `type`",
                ));
            }
        }
        let event = match tag.as_str() {
            "spawned" => {
                let fields: EntityRef = map.next_value()?;
                HistoryEvent::Spawned {
                    entity: fields.entity,
                }
            }
            "despawned" => {
                let fields: EntityRef = map.next_value()?;
                HistoryEvent::Despawned {
                    entity: fields.entity,
                }
            }
            "died" => {
                let fields: EntityRef = map.next_value()?;
                HistoryEvent::Died {
                    entity: fields.entity,
                }
            }
            "action_resolved" => {
                let fields: ActionResolvedFields = map.next_value()?;
                if fields.outcome.len() > MAX_HISTORY_STRING_BYTES {
                    return Err(A::Error::custom("history outcome exceeds 256 bytes"));
                }
                if !is_valid_outcome(&fields.outcome) {
                    return Err(A::Error::custom("history outcome names no known outcome"));
                }
                HistoryEvent::ActionResolved {
                    actor: fields.actor,
                    target: fields.target,
                    ability: fields.ability,
                    outcome: fields.outcome,
                    damage: fields.damage,
                }
            }
            "turn_started" => {
                let fields: TurnStartedFields = map.next_value()?;
                HistoryEvent::TurnStarted {
                    actor: fields.actor,
                    round: fields.round,
                }
            }
            "encounter_ended" => {
                let fields: EncounterEndedFields = map.next_value()?;
                HistoryEvent::EncounterEnded {
                    encounter: fields.encounter,
                    round: fields.round,
                }
            }
            "round_started" => {
                let fields: RoundStartedFields = map.next_value()?;
                HistoryEvent::RoundStarted {
                    round: fields.round,
                }
            }
            "mode_changed" => {
                let fields: ModeChangedFields = map.next_value()?;
                HistoryEvent::ModeChanged {
                    mode: fields.mode,
                    round: fields.round,
                }
            }
            "order_ended" => {
                let fields: OrderEndedFields = map.next_value()?;
                HistoryEvent::OrderEnded {
                    actor: fields.actor,
                }
            }
            "joined" => {
                let fields: EntityRef = map.next_value()?;
                HistoryEvent::Joined {
                    entity: fields.entity,
                }
            }
            "left" => {
                let fields: EntityRef = map.next_value()?;
                HistoryEvent::Left {
                    entity: fields.entity,
                }
            }
            "moved" => {
                let fields: MovedFields = map.next_value()?;
                HistoryEvent::Moved {
                    entity: fields.entity,
                    points: fields.points.0,
                }
            }
            "operation" => {
                let fields: OperationFields = map.next_value()?;
                if !is_operation_id(&fields.id) {
                    return Err(A::Error::custom("history operation id breaks the grammar"));
                }
                HistoryEvent::Operation {
                    id: fields.id,
                    actor: fields.actor,
                    target: fields.target,
                    call: fields.call,
                }
            }
            _ => return Err(A::Error::custom("unknown history event type")),
        };
        if map.next_key::<String>()?.is_some() {
            return Err(A::Error::custom("unknown history payload field"));
        }
        Ok(event)
    }
}

impl<'de> Deserialize<'de> for HistoryWorld {
    /// Decodes and validates one wrapper: exact key set, known version,
    /// ordered journal bounds, contiguous retained sequences, monotone ticks
    /// within the world tick, and an empty inner legacy queue.
    ///
    /// Retained journal storage and collection growth stay bounded: the
    /// pending visitor trusts no collection size hint, rejects an excess
    /// entry before decoding its envelope, and checks canonical byte totals
    /// incrementally before retaining each envelope. See the module
    /// documentation for what these checks do not bound.
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_map(WrapperVisitor)
    }
}

/// The [`HistoryWorld`] wrapper visitor.
struct WrapperVisitor;

impl<'de> Visitor<'de> for WrapperVisitor {
    type Value = HistoryWorld;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a versioned authoritative history wrapper")
    }

    fn visit_map<A>(self, mut map: A) -> Result<HistoryWorld, A::Error>
    where
        A: MapAccess<'de>,
    {
        let mut version: Option<u32> = None;
        let mut world: Option<World> = None;
        let mut acknowledged: Option<u64> = None;
        let mut next_seq: Option<u64> = None;
        let mut pending: Option<Journal> = None;
        while let Some(key) = map.next_key::<String>()? {
            match key.as_str() {
                "version" => {
                    if version.is_some() {
                        return Err(A::Error::custom(
                            "duplicate history wrapper field `version`",
                        ));
                    }
                    version = Some(map.next_value()?);
                }
                "world" => {
                    if world.is_some() {
                        return Err(A::Error::custom("duplicate history wrapper field `world`"));
                    }
                    world = Some(map.next_value()?);
                }
                "acknowledged" => {
                    if acknowledged.is_some() {
                        return Err(A::Error::custom(
                            "duplicate history wrapper field `acknowledged`",
                        ));
                    }
                    acknowledged = Some(map.next_value()?);
                }
                "next_seq" => {
                    if next_seq.is_some() {
                        return Err(A::Error::custom(
                            "duplicate history wrapper field `next_seq`",
                        ));
                    }
                    next_seq = Some(map.next_value()?);
                }
                "pending" => {
                    if pending.is_some() {
                        return Err(A::Error::custom(
                            "duplicate history wrapper field `pending`",
                        ));
                    }
                    pending = Some(map.next_value_seed(PendingSeed)?);
                }
                _ => {
                    return Err(A::Error::custom("unknown history wrapper field"));
                }
            }
        }
        let version =
            version.ok_or_else(|| A::Error::custom("history wrapper misses `version`"))?;
        let world = world.ok_or_else(|| A::Error::custom("history wrapper misses `world`"))?;
        let acknowledged = acknowledged
            .ok_or_else(|| A::Error::custom("history wrapper misses `acknowledged`"))?;
        let next_seq =
            next_seq.ok_or_else(|| A::Error::custom("history wrapper misses `next_seq`"))?;
        let pending =
            pending.ok_or_else(|| A::Error::custom("history wrapper misses `pending`"))?;
        if version != HISTORY_VERSION_V1
            && version != HISTORY_VERSION_V2
            && version != HISTORY_VERSION_V3
            && version != HISTORY_VERSION
        {
            return Err(A::Error::custom("unknown history version"));
        }
        if version == HISTORY_VERSION_V1 {
            // Payloads decode with both vocabularies whatever the version
            // (`version` may follow `pending`), so a v1 wrapper is judged
            // here, after every key is read.
            if pending
                .as_slice()
                .iter()
                .any(|envelope| envelope.payload.is_v2())
            {
                return Err(A::Error::custom("history v1 journal holds a v2 event"));
            }
            if world.combat().is_some_and(|state| state.clock.is_some()) {
                return Err(A::Error::custom(
                    "history v1 wrapper holds a real-time-capable encounter",
                ));
            }
        }
        if version < HISTORY_VERSION_V3
            && pending
                .as_slice()
                .iter()
                .any(|envelope| envelope.payload.is_v3())
        {
            return Err(A::Error::custom(
                "history journal holds a v3 event below version 3",
            ));
        }
        if version < HISTORY_VERSION
            && pending
                .as_slice()
                .iter()
                .any(|envelope| envelope.payload.is_v4())
        {
            return Err(A::Error::custom(
                "history journal holds an operation event below version 4",
            ));
        }
        if next_seq == 0 {
            return Err(A::Error::custom("history next sequence must not be zero"));
        }
        if acknowledged >= next_seq {
            return Err(A::Error::custom(
                "history acknowledgement must precede its next sequence",
            ));
        }
        if !world.events().is_empty() {
            return Err(A::Error::custom(
                "history wrapper holds a nonempty inner event queue",
            ));
        }
        validate_journal(pending.as_slice(), acknowledged, next_seq, world.tick())?;
        Ok(HistoryWorld {
            version,
            world,
            acknowledged,
            next_seq,
            pending,
        })
    }
}

/// Validates retained sequences against the acknowledgement watermark and
/// the next sequence, and ticks against their monotone world bound.
fn validate_journal<E: DeError>(
    pending: &[HistoryEnvelope],
    acknowledged: u64,
    next_seq: u64,
    tick: Tick,
) -> Result<(), E> {
    if pending.is_empty() {
        if acknowledged.checked_add(1) != Some(next_seq) {
            return Err(E::custom("history journal is not a contiguous suffix"));
        }
        return Ok(());
    }
    let mut expected = acknowledged
        .checked_add(1)
        .ok_or_else(|| E::custom("history sequence overflows"))?;
    let mut previous: Option<Tick> = None;
    for envelope in pending {
        if envelope.seq != expected {
            return Err(E::custom("history journal is not a contiguous suffix"));
        }
        if envelope.seq == 0 || envelope.seq == u64::MAX {
            return Err(E::custom("history sequence out of range"));
        }
        if let Some(before) = previous {
            if envelope.tick < before {
                return Err(E::custom("history ticks decrease"));
            }
        }
        if envelope.tick > tick {
            return Err(E::custom("history event ticks after its world"));
        }
        previous = Some(envelope.tick);
        expected = expected
            .checked_add(1)
            .ok_or_else(|| E::custom("history sequence overflows"))?;
    }
    if expected != next_seq {
        return Err(E::custom("history journal is not a contiguous suffix"));
    }
    Ok(())
}

/// The pending-journal seed: bounded element decoding without size hints.
struct PendingSeed;

impl<'de> DeserializeSeed<'de> for PendingSeed {
    type Value = Journal;

    fn deserialize<D>(self, deserializer: D) -> Result<Journal, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_seq(PendingSeqVisitor)
    }
}

/// The pending-journal sequence visitor.
struct PendingSeqVisitor;

impl<'de> Visitor<'de> for PendingSeqVisitor {
    type Value = Journal;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a bounded history journal")
    }

    fn visit_seq<A>(self, mut seq: A) -> Result<Journal, A::Error>
    where
        A: SeqAccess<'de>,
    {
        let mut out: Vec<HistoryEnvelope> = Vec::new();
        let mut bytes: usize = 0;
        let count = Cell::new(0usize);
        while let Some(envelope) = seq.next_element_seed(CappedSeed { count: &count })? {
            let encoded = serde_json::to_vec(&envelope).map_err(A::Error::custom)?;
            bytes = bytes
                .checked_add(encoded.len())
                .ok_or_else(|| A::Error::custom("history journal exceeds its byte budget"))?;
            if bytes > MAX_HISTORY_BYTES {
                return Err(A::Error::custom("history journal exceeds its byte budget"));
            }
            out.push(envelope);
        }
        Ok(Journal::from_loaded(out, bytes))
    }
}

/// One pending-envelope seed: rejects the excess entry before decoding it.
///
/// The seed runs only when an element is present, so the count guard fires
/// before any over-limit envelope is decoded or retained.
struct CappedSeed<'a> {
    /// Envelopes decoded so far; shared by borrow across seed invocations.
    count: &'a Cell<usize>,
}

impl<'de> DeserializeSeed<'de> for CappedSeed<'_> {
    type Value = HistoryEnvelope;

    fn deserialize<D>(self, deserializer: D) -> Result<HistoryEnvelope, D::Error>
    where
        D: Deserializer<'de>,
    {
        if self.count.get() >= MAX_HISTORY_EVENTS {
            return Err(D::Error::custom("history journal exceeds 4096 events"));
        }
        self.count.set(self.count.get() + 1);
        HistoryEnvelope::deserialize(deserializer)
    }
}
