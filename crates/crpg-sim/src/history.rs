//! Opt-in authoritative history (T020, ADR-0017).
//!
//! [`HistoryWorld`] owns one [`World`](crate::World) privately and journals
//! every authoritative transition in a bounded, single-consumer journal of
//! [`HistoryEvent`] envelopes. Callers get immutable world queries plus the
//! approved typed transactional operations — never `&mut World`, stores,
//! queues, or RNG handles on the owned authority. Each operation stages a
//! clone of the world, reuses the existing combat controllers on the staged
//! state, drains the staged legacy queue exactly once, translates each
//! legacy event exactly once, collects the branch-observed transition facts,
//! validates the journal additions against the live wrapper, and only then
//! publishes. A rejected operation commits nothing: authoritative state,
//! RNG draws, entity allocation, legacy queue counters, and history
//! counters are all preserved.
//!
//! The legacy path is untouched: [`SimEvent`](crate::SimEvent) stays closed,
//! every free function and [`World`](crate::World) method keeps its
//! emissions, serialization bytes, and hashes. [`history_hash`] covers the
//! complete canonical wrapper representation — world, version, pending
//! payloads, and sequence/acknowledgement state — with no exclusions.
//!
//! ## Bounded parsing honesty
//!
//! The journal caps ([`MAX_HISTORY_EVENTS`], [`MAX_HISTORY_BYTES`], and
//! [`MAX_HISTORY_STRING_BYTES`]) bound *retained* history, not all transient
//! allocation inside an arbitrary JSON parser: `serde_json` may allocate
//! scratch storage for an escaped string before any string visitor runs, and
//! generic `Deserialize` cannot impose a parser-wide memory bound. Load
//! therefore checks decoded string lengths before retaining them, rejects an
//! excess entry before decoding its envelope, and checks canonical byte
//! totals incrementally before retaining each envelope — and T022 must cap
//! checkpoint input bytes *before* invoking JSON parsing (including
//! reader-based input). Parser scratch is bounded by that host input
//! budget, not by the sim journal string cap. Adjacent-tag payloads require
//! `type` before `value` on input and reject the reverse order before
//! decoding the value, avoiding whole-payload buffering.

#[cfg(test)]
use std::cell::Cell;

use serde::Serialize;

use crpg_rules::Outcome;

use crate::combat::{ActionOutcome, TransitionFacts};
use crate::event::SimEvent;
use crate::world::World;

mod apply;
mod de;
mod event;
mod journal;
mod world;

pub(crate) use self::apply::{stage_entry, Recorded};
pub use self::event::{HistoryEnvelope, HistoryError, HistoryEvent};

/// Maximum envelopes retained in one history journal.
pub const MAX_HISTORY_EVENTS: usize = 4096;
/// Maximum canonical serialized envelope bytes retained in one journal.
pub const MAX_HISTORY_BYTES: usize = 1_048_576;
/// Maximum envelopes returned by one [`HistoryWorld::read_after`] page.
pub const MAX_HISTORY_PAGE: usize = 256;
/// Maximum UTF-8 bytes in one retained history string payload.
pub const MAX_HISTORY_STRING_BYTES: usize = 256;
/// The newest history wrapper version this build writes; 1, 2 and 3 are still read.
pub const HISTORY_VERSION: u32 = 4;
/// The version a new wrapper starts at (T138 D16): it upgrades lazily.
const HISTORY_VERSION_V1: u32 = 1;
/// The version an RT-capable commit or a v2 event upgrades a wrapper to (T138 D16).
const HISTORY_VERSION_V2: u32 = 2;
/// The version the first committed `Moved` upgrades a wrapper to (T036c).
const HISTORY_VERSION_V3: u32 = 3;
/// Most canonical call bytes one `HistoryEvent::Operation` retains (ADR-0039 A1.6).
pub const MAX_OPERATION_CALL_BYTES: usize = 4_096;

/// The retained journal plus its derived canonical byte total (T097).
///
/// The total is the checked sum of [`envelope_len`] over [`envelopes`], cached
/// because every mutation used to re-derive it by re-encoding the whole
/// retained journal. It is a derived value, never persisted: [`Serialize`]
/// writes exactly the envelope sequence, so wrapper bytes are unchanged. J1
/// holds it to the envelopes at every public boundary.
///
/// [`envelopes`]: Journal::envelopes
#[derive(Clone, PartialEq, Eq)]
struct Journal {
    /// The retained envelopes, oldest first.
    envelopes: Vec<HistoryEnvelope>,
    /// The derived canonical byte total; never serialized.
    bytes: usize,
}

/// The opt-in authoritative history wrapper: one privately owned [`World`](crate::World)
/// plus its bounded journal.
///
/// New state journals nothing with `acknowledged = 0` and `next_seq = 1`.
/// Issuable sequences are `1..=u64::MAX - 1`; `u64::MAX` is the exhausted
/// next-sequence sentinel. Pending entries are exactly the contiguous suffix
/// `(acknowledged, next_seq)`; the last sequence is `next_seq - 1` even
/// after acknowledgement.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct HistoryWorld {
    /// The wrapper version, 1, 2, 3 or 4: 2 from the first RT-capable commit
    /// (D16), 3 from the first committed `Moved` (T036c), 4 from the first
    /// committed `Operation` (T182a); first for canonical order.
    version: u32,
    /// The privately owned authoritative world.
    world: World,
    /// The acknowledgement watermark: every retained sequence exceeds it.
    acknowledged: u64,
    /// The next issuable sequence, or `u64::MAX` once exhausted.
    next_seq: u64,
    /// The retained contiguous suffix `(acknowledged, next_seq)`.
    pending: Journal,
}

/// BLAKE3 over the complete canonical wrapper JSON bytes: `[u8; 32]`.
///
/// Canonical means exactly what the wrapper serde impls produce — `version`,
/// `world`, `acknowledged`, `next_seq`, `pending` in declaration order, with
/// the legacy world bytes inline rather than an opaque world hash — so every
/// serialized authoritative field, including pending history and
/// acknowledgement state, is covered with no exclusions. The consumer ack
/// schedule is therefore part of the deterministic input. Non-finite floats
/// are rejected up front for the same `null`-collision reason as
/// [`state_hash`](crate::state_hash); fix the producer instead of scrubbing.
pub fn history_hash(world: &HistoryWorld) -> [u8; 32] {
    for (_, transform) in world.world.transforms().iter() {
        for value in transform.position.iter().chain(transform.velocity.iter()) {
            assert!(
                value.is_finite(),
                "world state holds only finite floats; see doc comment"
            );
        }
    }
    let bytes =
        serde_json::to_vec(world).expect("history serialization must not fail after finite check");
    blake3::hash(&bytes).into()
}

/// Translates one drained legacy event into its history counterpart.
fn translate_legacy(event: &SimEvent) -> HistoryEvent {
    match event {
        SimEvent::Spawned { entity } => HistoryEvent::Spawned { entity: *entity },
        SimEvent::Despawned { entity } => HistoryEvent::Despawned { entity: *entity },
        SimEvent::Died { entity } => HistoryEvent::Died { entity: *entity },
    }
}

/// The `ActionResolved` event for one resolved ability use.
fn resolved_event(produced: &ActionOutcome) -> HistoryEvent {
    HistoryEvent::ActionResolved {
        actor: produced.actor,
        target: produced.target,
        ability: produced.ability,
        outcome: outcome_text(produced.outcome),
        damage: produced.damage,
    }
}

/// Appends the mode switch and the real-time round start, in that order, when
/// the operation took them (T138b, H2).
fn push_lead(events: &mut Vec<HistoryEvent>, facts: &TransitionFacts) {
    if let Some((mode, round)) = facts.mode_changed {
        events.push(HistoryEvent::ModeChanged {
            mode,
            round: u64::from(round),
        });
    }
    if let Some(round) = facts.round_started {
        events.push(HistoryEvent::RoundStarted {
            round: u64::from(round),
        });
    }
}

/// Appends the branch-observed trailing transition: `ModeChanged`,
/// `RoundStarted`, then an actual `TurnStarted`, else the first
/// `EncounterEnded`, if any occurred.
fn push_transition(events: &mut Vec<HistoryEvent>, facts: &TransitionFacts) {
    push_lead(events, facts);
    if let Some((actor, round)) = facts.turn_started {
        debug_assert!(
            facts.encounter_ended.is_none(),
            "one operation takes one trailing transition"
        );
        events.push(HistoryEvent::TurnStarted {
            actor,
            round: u64::from(round),
        });
    } else if let Some((encounter, round)) = facts.encounter_ended {
        events.push(HistoryEvent::EncounterEnded {
            encounter,
            round: u64::from(round),
        });
    }
}

/// Maps one kernel outcome to its exact symbolic history text.
fn outcome_text(outcome: Outcome) -> String {
    match outcome {
        Outcome::CriticalSuccess => "critical_success".to_owned(),
        Outcome::Success => "success".to_owned(),
        Outcome::Failure => "failure".to_owned(),
        Outcome::CriticalFailure => "critical_failure".to_owned(),
        Outcome::Custom(byte) => format!("custom:{byte}"),
    }
}

/// Reports whether `text` names the exact symbolic outcome vocabulary:
/// the four fixed words, or `custom:<n>` with decimal `n` in `0..=255` and
/// no leading zeros.
fn is_valid_outcome(text: &str) -> bool {
    match text {
        "critical_success" | "success" | "failure" | "critical_failure" => true,
        _ => {
            let Some(rest) = text.strip_prefix("custom:") else {
                return false;
            };
            if rest.is_empty() || rest.len() > 3 {
                return false;
            }
            if !rest.bytes().all(|byte| byte.is_ascii_digit()) {
                return false;
            }
            if rest.len() > 1 && rest.starts_with('0') {
                return false;
            }
            match rest.parse::<u32>() {
                Ok(number) => number <= 255,
                Err(_) => false,
            }
        }
    }
}

// Test-only count of [`envelope_len`] calls on the current test thread.
//
// The CI regression guard for T097 is a count of canonical encodings, never a
// wall clock: it proves a mutation's byte cost is proportional to its new
// envelopes rather than to the retained journal. It is a per-test-thread
// counter (`thread_local!`), not a thread the simulation owns, and it does not
// exist in any non-test build.
#[cfg(test)]
thread_local! {
    // Encodings this thread has performed since it last reset the counter.
    static ENCODINGS: Cell<u64> = const { Cell::new(0) };
}

/// One envelope's compact canonical byte length, the unit of journal byte
/// accounting.
///
/// Every call is an encoding ([`ENCODINGS`] counts them under `#[cfg(test)]`),
/// so callers must encode an envelope exactly once: the loader's inline encode
/// is deliberately not routed through here, and the retained journal's total
/// is cached rather than re-derived.
fn envelope_len(envelope: &HistoryEnvelope) -> usize {
    #[cfg(test)]
    ENCODINGS.with(|count| count.set(count.get() + 1));
    serde_json::to_vec(envelope)
        .expect("history envelopes serialize")
        .len()
}

#[cfg(test)]
mod tests;
