//! Engine-neutral client replica of one filtered v5 session (T204r1, the
//! receiver half of T203e; T203 Readings 8 and 10).
//!
//! [`ReplicaWorldV5`] is the v4 replica plus one notice. It wraps a
//! [`ReplicaWorldV4`] and applies every [`DeltaOp::V4`] op through that
//! replica's `apply_op`, so each v3 and v4 rule stays one implementation. An
//! [`OperationResult`] is a notice like a `Receipt`: the replica stores
//! nothing from it, and a result of another session epoch is
//! [`ReplicaError::WrongEpoch`]. Snapshots and samples are v4's.
//!
//! It reads no `World`, clock, RNG, I/O or configuration and mints nothing.
//! Every refusal is an existing [`ReplicaError`], no variant is added, and a
//! refusal leaves the replica equal to its pre-call clone.
//!
//! This slice holds only the wrapped v4 replica. T203e adds the offer,
//! presentation and declared-fact tables as further private fields and match
//! arms of this file, and changes no signature stated here.

use crate::movement_v4::MoveSample;
use crate::pool_v3::PublicationV3;
use crate::protocol::{LANE_COMBAT, MAX_DELTA_OPS, SEQ_LAST};
use crate::protocol_v4::{DeltaFrame as DeltaFrameV4, SessionEpoch};
use crate::protocol_v5::{DeltaFrame, DeltaOp};
use crate::replica_v4::ReplicaWorldV4;

pub use crate::replica::ReplicaError;

/// The engine-neutral client replica of one filtered v5 session.
///
/// One per session; no serde or wire form and no restore constructor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplicaWorldV5 {
    inner: ReplicaWorldV4,
}

impl ReplicaWorldV5 {
    /// A fresh, empty replica for `epoch`.
    pub fn new(epoch: SessionEpoch) -> Self {
        Self {
            inner: ReplicaWorldV4::new(epoch),
        }
    }

    /// The wrapped v4 replica; every v3 and v4 query is answered here.
    pub fn v4(&self) -> &ReplicaWorldV4 {
        &self.inner
    }

    /// Applies one decoded v5 lane-0 delta in strict sequence order.
    ///
    /// The checks are [`ReplicaWorldV4::apply_delta`]'s, in its order: lane,
    /// op count, sequence, then each op in frame order on a working copy. A
    /// refusal is fatal to the session and leaves the replica equal to its
    /// pre-call clone.
    pub fn apply_delta(&mut self, frame: &DeltaFrame) -> Result<(), ReplicaError> {
        if frame.lane != LANE_COMBAT {
            return Err(ReplicaError::WrongLane { got: frame.lane });
        }
        if frame.ops.len() > MAX_DELTA_OPS {
            return Err(ReplicaError::TooManyOps {
                got: frame.ops.len(),
            });
        }
        let expected = self.inner.v3().next_event_seq();
        if frame.event_seq != expected || frame.event_seq > SEQ_LAST {
            return Err(ReplicaError::EventSeq {
                expected,
                got: frame.event_seq,
            });
        }

        // Validate and apply on a working copy of the whole replica; commit
        // only on success.
        let mut working = self.clone();
        for op in &frame.ops {
            working.apply_op(op, frame.server_tick)?;
        }
        // The sequence and tick advance through the inner replica, by an empty
        // v4 frame that cannot fail after the checks above.
        working.inner.apply_delta(&DeltaFrameV4 {
            lane: LANE_COMBAT,
            server_tick: frame.server_tick,
            event_seq: frame.event_seq,
            ops: Vec::new(),
        })?;
        *self = working;
        Ok(())
    }

    /// Replaces the replica with one published v3 snapshot body; v4's.
    ///
    /// A refusal is fatal to the session and changes nothing.
    pub fn apply_snapshot(&mut self, publication: &PublicationV3) -> Result<(), ReplicaError> {
        self.inner.apply_snapshot(publication)
    }

    /// Applies one position sample; v4's, never fails. Returns how many
    /// entries were stored.
    pub fn apply_sample(&mut self, sample: &MoveSample) -> usize {
        self.inner.apply_sample(sample)
    }

    /// Applies one op to the working state, in frame order.
    fn apply_op(&mut self, op: &DeltaOp, server_tick: u64) -> Result<(), ReplicaError> {
        match op {
            DeltaOp::V4(op) => self.inner.apply_op(op, server_tick),
            // A notice: the replica stores nothing from it, but it answers
            // only this session.
            DeltaOp::OperationResult(result) => {
                if result.epoch != self.inner.v3().epoch().0 {
                    return Err(ReplicaError::WrongEpoch);
                }
                Ok(())
            }
        }
    }
}
