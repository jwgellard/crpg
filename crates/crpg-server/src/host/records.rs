//! Host record and captured outcome builders (F0d-1: moved out of `host.rs`, text unchanged).

use std::collections::BTreeSet;

use crpg_core::EntityId;
use crpg_sim::{HistoryEnvelope, HistoryEvent, World};

use crate::capture::{
    CapturedOutcome, HostOp, HostRecord, MAX_HOST_RECORD_BYTES, MAX_HOST_RECORD_EVENTS,
};
use crate::checkpoint::check_host_record;

use super::{Accepted, HostError};

/// The entities whose state an accepted command may change: actor, target
/// when present, and the incoming active head.
pub(super) fn involved_entities(world: &World, accepted: &Accepted) -> BTreeSet<EntityId> {
    let mut involved = BTreeSet::new();
    match accepted {
        Accepted::Combat { actor, target, .. } => {
            involved.insert(*actor);
            if let Some(target) = target {
                involved.insert(*target);
            }
        }
        Accepted::Operation { actor, target } => {
            involved.insert(*actor);
            if let Some(target) = target {
                involved.insert(*target);
            }
        }
        Accepted::Control { actor } => {
            involved.insert(*actor);
        }
    }
    if let Some(active) = world.combat().and_then(|combat| combat.active) {
        involved.insert(active);
    }
    involved
}

/// Captures the returned outcome's symbolic fields. The outcome text is
/// T020's own translation of the same operation (the `ActionResolved`
/// envelope it journaled), cross-checked field by field against the
/// returned `ActionOutcome`; nothing is re-inferred from later state.
/// Step 2 of the host-operation tail (T141s S-3): the record for one host
/// operation's envelopes, checked against the production bounds. A record
/// over a bound is `Invariant("host record exceeds its bound")`.
pub(super) fn build_host_record(
    capture_seq: u64,
    op: HostOp,
    history_start: u64,
    history_end: u64,
    processed_tick: u64,
    events: Vec<HistoryEnvelope>,
) -> Result<HostRecord, HostError> {
    let record = HostRecord {
        capture_seq,
        op,
        history_start,
        history_end,
        processed_tick,
        events,
    };
    check_host_record(
        &record,
        processed_tick,
        history_end,
        MAX_HOST_RECORD_EVENTS,
        MAX_HOST_RECORD_BYTES,
    )
    .map_err(|_| HostError::Invariant("host record exceeds its bound"))?;
    Ok(record)
}

pub(super) fn capture_outcome(
    outcome: Option<&crpg_sim::ActionOutcome>,
    events: &[HistoryEnvelope],
) -> Result<Option<CapturedOutcome>, HostError> {
    let resolved = events.iter().find_map(|envelope| match &envelope.payload {
        HistoryEvent::ActionResolved {
            actor,
            target,
            ability,
            outcome,
            damage,
        } => Some((*actor, *target, *ability, outcome.clone(), *damage)),
        _ => None,
    });
    match (outcome, resolved) {
        (None, None) => Ok(None),
        (Some(returned), Some((actor, target, ability, text, damage)))
            if returned.actor == actor
                && returned.target == target
                && returned.ability == ability
                && returned.damage == damage =>
        {
            Ok(Some(CapturedOutcome {
                actor,
                target,
                ability,
                outcome: text,
                damage,
            }))
        }
        _ => Err(HostError::Invariant(
            "returned outcome disagrees with its journaled resolution",
        )),
    }
}
