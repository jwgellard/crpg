//! Trusted host operations, records and lifecycle (F0d-2: moved out of `host.rs`, text unchanged).

use crpg_core::EntityId;
use crpg_net::protocol::{ReceiptStatus, RejectionCode};
use crpg_sim::{
    CombatAction, EncounterMode, HistoryEnvelope, HistoryError, MAX_HISTORY_EVENTS,
    MAX_HISTORY_PAGE,
};

use crate::capture::{
    host_record_len, CaptureEntry, HostOp, HostRecord, MAX_CAPTURE_BYTES, MAX_CAPTURE_RECORDS,
    MAX_HOST_RECORD_BYTES, MAX_HOST_RECORD_EVENTS,
};
use crate::checkpoint::CheckpointError;

use super::operation::{as_performed, OperationAuthority};
use super::records::build_host_record;
use super::{AdmissionResult, Host, HostError, PageTrigger};

impl Host {
    // -- trusted ops and lifecycle -------------------------------------------

    /// One trusted `HistoryWorld::tick`, the first host operation (T141s).
    ///
    /// A real-time tick journals its events, so it first reserves journal
    /// room ([`HostError::CaptureFull`]) and then records them as a
    /// [`HostRecord`] (`HostOp::Tick`) before the sim acknowledgement. A
    /// turn-based, turn-based-only or no-encounter tick reserves nothing and
    /// journals nothing. It is never a peer command: no sequence, no receipt,
    /// `executions()` unmoved, and no frame for v1/v2 sessions.
    pub fn tick(&mut self) -> Result<(), HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        self.require_attached()?;
        // A bound tick's pass may journal a holder's `Despawned` (T168 B-6);
        // an unbound turn-based tick still reserves nothing.
        if self.is_real_time() || self.pages.is_some() {
            self.reserve_host_record()?;
        }
        let before = self.held().last_sequence();
        self.with_area(|history| history.tick())
            .map_err(|_| HostError::Invariant("tick refused by the history caps"))?;
        // C-5: the committed tick samples every v4 session, whether or not the
        // tail that records and publishes it returned an `Invariant`.
        let result = self.complete_host_op(HostOp::Tick, before);
        self.project_tick_samples();
        result
    }

    /// One trusted host action (T141a, A-2): the AI's decision for a
    /// combatant, validated at the entry's step 4 (`validate_action`), journaled, recorded as a
    /// [`HostOp::Action`] [`HostRecord`] when it journaled any event, and
    /// returned with the sim's outcome.
    ///
    /// It reserves journal room first ([`HostError::CaptureFull`]), then
    /// maps any sim refusal to [`HostError::Combat`] with nothing changed.
    /// It is never a peer command: no sequence, no receipt, no
    /// [`executions`](Self::executions) move, no
    /// [`last_combat_error`](Self::last_combat_error), and no frame for a
    /// v1/v2 session. Pause does not stop it (ADR-0029 P2).
    pub fn host_action(
        &mut self,
        action: &CombatAction,
    ) -> Result<Option<crpg_sim::ActionOutcome>, HostError> {
        self.run_host_action(HostOp::Action, action)
    }

    /// The body of [`host_action`](Self::host_action), recorded as `op`.
    pub(super) fn run_host_action(
        &mut self,
        op: HostOp,
        action: &CombatAction,
    ) -> Result<Option<crpg_sim::ActionOutcome>, HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        self.require_attached()?;
        self.reserve_host_record()?;
        let before = self.held().last_sequence();
        let outcome = match as_performed(
            self.enter_operation(OperationAuthority::Server, &action.to_operation()),
        )? {
            Ok(accepted) => accepted.into_outcome(),
            Err(HistoryError::Combat(error)) => return Err(HostError::Combat(error)),
            Err(_) => return Err(HostError::Invariant("history refused a host operation")),
        };
        self.complete_host_op(op, before)?;
        Ok(outcome)
    }

    /// The operator's mode request (T141a, A-3; ADR-0029 T9):
    /// [`HistoryWorld::request_mode`], applied at the next round boundary.
    ///
    /// A sim refusal (`NoEncounter`, `ModeUnsupported`) is
    /// [`HostError::Combat`] with nothing changed. A request journals no
    /// event, so it makes no record and reserves no room.
    pub fn request_mode(&mut self, mode: EncounterMode) -> Result<(), HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        self.require_attached()?;
        self.request_mode_op(mode)
    }

    /// The body of [`request_mode`](Self::request_mode): the history call and
    /// its `HostOp::Action` tail. T157d's `advance` reuses it to engage.
    pub(super) fn request_mode_op(&mut self, mode: EncounterMode) -> Result<(), HostError> {
        let before = self.held().last_sequence();
        match self.with_area(|history| history.request_mode(mode)) {
            Ok(()) => {}
            Err(HistoryError::Combat(error)) => return Err(HostError::Combat(error)),
            Err(_) => return Err(HostError::Invariant("history refused a host operation")),
        }
        self.complete_host_op(HostOp::Action, before)
    }

    /// The combatants the AI must decide for now (T141a, A-4), in order.
    ///
    /// Reads the world only. Turn-based: the active head. Real-time (T15): when
    /// the fight is live ([`crpg_sim::fight_is_live`]: two or more sides stand)
    /// and the clock is below its maximum, every timeline entry due at the
    /// clock (`key <= elapsed`) whose combatant is alive and has no standing
    /// order, in timeline order. A closed host or no encounter: empty. Which
    /// combatants are AI-controlled is the caller's fact; this lists everyone
    /// that has no order.
    pub fn awaiting_orders(&self) -> Vec<EntityId> {
        if self.closed {
            return Vec::new();
        }
        let world = self.held().world();
        let Some(combat) = world.combat() else {
            return Vec::new();
        };
        match combat.mode {
            EncounterMode::TurnBased => combat.active.into_iter().collect(),
            EncounterMode::RealTime => {
                let Some(clock) = combat.clock else {
                    return Vec::new();
                };
                if !crpg_sim::fight_is_live(world) || clock.elapsed >= crpg_sim::RT_CLOCK_MAX {
                    return Vec::new();
                }
                world
                    .timeline()
                    .iter()
                    .filter(|(key, _)| i64::from(key.0) <= clock.elapsed as i64)
                    .filter(|(_, entity)| {
                        world
                            .combatants()
                            .get(*entity)
                            .is_some_and(|state| !state.dead() && state.order().is_none())
                    })
                    .map(|(_, entity)| entity)
                    .collect()
            }
        }
    }

    /// Whether [`drive_ai`](Self::drive_ai) would act for one of `actors` now
    /// (S-4). Reads only.
    pub fn ai_due(&self, actors: &[EntityId]) -> bool {
        if self.closed {
            return false;
        }
        let world = self.held().world();
        let Some(combat) = world.combat() else {
            return false;
        };
        match combat.mode {
            EncounterMode::TurnBased => combat.active.is_some_and(|head| actors.contains(&head)),
            EncounterMode::RealTime => {
                let Some(clock) = combat.clock else {
                    return false;
                };
                if clock.elapsed >= crpg_sim::RT_CLOCK_MAX
                    || !crpg_sim::fight_is_live(world)
                    || (!combat.definition.engage.is_empty() && !self.engaged)
                {
                    return false;
                }
                world.timeline().iter().any(|(key, entity)| {
                    i64::from(key.0) <= clock.elapsed as i64
                        && actors.contains(&entity)
                        && world
                            .combatants()
                            .get(entity)
                            .is_some_and(|state| !state.dead())
                })
            }
        }
    }

    /// Whether the encounter is in real-time mode, the only mode whose ticks
    /// journal events.
    fn is_real_time(&self) -> bool {
        self.held()
            .world()
            .combat()
            .is_some_and(|combat| combat.mode == EncounterMode::RealTime)
    }
    /// Check-only worst-case room for one host record (S-4 step 2).
    pub(super) fn reserve_host_record(&self) -> Result<(), HostError> {
        if self.last_capture >= u64::MAX - 1 {
            return Err(HostError::CounterExhausted);
        }
        if self.captures.len() + 1 > MAX_CAPTURE_RECORDS
            || self.capture_bytes + MAX_HOST_RECORD_BYTES > MAX_CAPTURE_BYTES
        {
            return Err(HostError::CaptureFull);
        }
        Ok(())
    }

    /// The tail of a host operation whose sim call committed at
    /// `history.last_sequence()`, with `before` the sequence before the call
    /// (S-3). A zero-event operation makes no record.
    ///
    /// A bound host first runs the operation's page pass over its own range
    /// (T168 B-4), so the one record holds the operation's envelopes then the
    /// pass's. A refused pass commits nothing; its invariant is returned
    /// after the tail unless the tail failed first.
    pub(super) fn complete_host_op(&mut self, op: HostOp, before: u64) -> Result<(), HostError> {
        let trigger = match op {
            HostOp::Tick => PageTrigger::Tick,
            HostOp::Action | HostOp::TurnTimer => PageTrigger::HostOperation,
        };
        let pass = self.run_page_pass_range(trigger, before);
        let tail = self.finish_host_operation(op, before);
        match tail {
            Err(error) => Err(error),
            Ok(()) => pass.map(|_| ()),
        }
    }

    /// [`complete_host_op`](Self::complete_host_op)'s tail, without a page
    /// pass: auto-pause and the timer, then the record, publication and
    /// acknowledgement.
    pub(super) fn finish_host_operation(
        &mut self,
        op: HostOp,
        before: u64,
    ) -> Result<(), HostError> {
        let after = self.held().last_sequence();
        // Step 1 of the tail (S-3): auto-pause, then the turn timer, for
        // every committed operation, recorded or not.
        self.after_commit(before, after);
        if after == before {
            // A zero-event operation makes no record but still publishes: an
            // RT order, a pending mode or a tick's clock changes v3 state.
            self.publish_v3_with(None, &[], self.heartbeat_for(op));
            return Ok(());
        }
        let record = self.read_host_record(op, before, after);
        self.finish_host_op(op, before, record)
    }

    /// The envelopes of `(before, after]`, read from the sim journal.
    pub(super) fn read_events(
        &self,
        before: u64,
        after: u64,
    ) -> Result<Vec<HistoryEnvelope>, HostError> {
        let mut events: Vec<HistoryEnvelope> = Vec::with_capacity(
            usize::try_from(after - before)
                .unwrap_or(0)
                .min(MAX_HISTORY_EVENTS),
        );
        let mut cursor = before;
        while cursor < after {
            let page = self
                .held()
                .read_after(cursor, MAX_HISTORY_PAGE)
                .map_err(|_| HostError::Invariant("captured range unreadable"))?;
            if page.is_empty() {
                return Err(HostError::Invariant("captured range incomplete"));
            }
            cursor += page.len() as u64;
            events.extend(page);
        }
        Ok(events)
    }

    /// Step 2 of the tail: reads the operation's envelopes and builds its
    /// record.
    pub(super) fn read_host_record(
        &self,
        op: HostOp,
        before: u64,
        after: u64,
    ) -> Result<HostRecord, HostError> {
        if after - before > MAX_HOST_RECORD_EVENTS as u64 {
            return Err(HostError::Invariant("host record exceeds its bound"));
        }
        let events = self.read_events(before, after)?;
        build_host_record(
            self.last_capture + 1,
            op,
            before,
            after,
            self.server_tick(),
            events,
        )
    }

    /// Steps 3 to 5 of the tail (S-3): publication to v3 sessions (a failure
    /// fences that session only), the append, then the sim acknowledgement,
    /// which always runs. A `record` that could not be built is returned only
    /// after the acknowledgement, with nothing appended: evidence is then
    /// missing, so the next checkpoint fails to load, visibly. v3 sessions
    /// still get their page: the sim has committed.
    pub(super) fn finish_host_op(
        &mut self,
        op: HostOp,
        before: u64,
        record: Result<HostRecord, HostError>,
    ) -> Result<(), HostError> {
        let after = self.held().last_sequence();
        let events = self.read_events(before, after).unwrap_or_default();
        self.publish_v3_with(None, &events, self.heartbeat_for(op));
        let appended = record.map(|record| {
            debug_assert_eq!(record.op, op);
            debug_assert_eq!(record.history_start, before);
            debug_assert_eq!(record.history_end, after);
            let len = host_record_len(&record);
            self.last_capture = record.capture_seq;
            self.capture_bytes += len;
            self.capture_lens.push_back(len);
            self.captures.push_back(CaptureEntry::Host(record));
        });
        let acknowledged = self
            .with_area(|history| history.acknowledge(after))
            .map_err(|_| HostError::Invariant("sim acknowledgement failed"));
        appended.and(acknowledged)
    }

    /// Encodes the checkpoint (§7); fails with `PendingIngress` unless
    /// staged ingress is empty.
    pub fn save_checkpoint(&self) -> Result<Vec<u8>, CheckpointError> {
        crate::checkpoint::encode(self)
    }

    /// Idempotent synchronous fence: refuses every staged command as
    /// `SessionExpired` (FIFO, no execution, no sequence), then closes every
    /// binding and discards its queues, caches, and maps. Authority,
    /// captures, capture reads/acks, and save stay available.
    pub fn shutdown(&mut self) -> Vec<AdmissionResult> {
        if self.closed {
            return Vec::new();
        }
        let results = self
            .ingress
            .drain(..)
            .map(|staged| AdmissionResult {
                peer: staged.peer,
                seq: None,
                status: ReceiptStatus::Rejected(RejectionCode::SessionExpired),
                cached: false,
                retained_in_ingress: false,
            })
            .collect();
        self.ingress_bytes = 0;
        self.sessions.clear();
        self.graces.clear();
        self.egress_bytes = 0;
        self.closed = true;
        results
    }
}
