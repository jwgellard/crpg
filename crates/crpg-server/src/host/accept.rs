//! Accepted-command commit, captures and capture reading (F0d-2: moved out of `host.rs`, text unchanged).

use crate::capture::{
    record_len, CaptureEntry, CapturedHealth, CapturedRecord, CapturedView, HostOp,
    MAX_CAPTURE_BYTES, MAX_CAPTURE_PAGE, MAX_CAPTURE_RECORDS, MAX_CAPTURE_RECORD_BYTES,
    MAX_DELIVERY_BYTES_PER_COMMAND_PEER, MAX_DELIVERY_OPS_PER_COMMAND, MAX_HOST_RECORD_BYTES,
    MAX_NEW_EVENTS_PER_COMMAND_RT,
};
use crpg_net::codec_v3;
use crpg_net::projection_v2::{project_events, EventCandidate};
use crpg_net::protocol::{ReceiptStatus, LANE_COMBAT, MAX_DELTA_OPS};
use crpg_net::protocol_v2;
use crpg_net::protocol_v3::{DeltaFrame as DeltaFrameV3, ReceiptStatus as ReceiptV3};
use crpg_net::protocol_v4::DeltaOp as DeltaOpV4;
use crpg_net::protocol_v5::{OperationResult, OperationStatus};
use crpg_sim::{HistoryEnvelope, MAX_HISTORY_EVENTS, MAX_HISTORY_PAGE};

use super::pages;
use super::{
    Accepted, CacheEntry, Host, HostError, IntentHeader, LoggedFrame, PageTrigger, PeerHandle,
    ProtocolSelection, Session, V3Decision, V3Outcome,
};

use super::frames::{encode_frame, health_op, push_frames, turn_op, V3_ENCODE};
use super::receipts::{cache_insert, receipt_op, receipt_op_v3, trusted_status};
use super::records::{capture_outcome, involved_entities};
use super::v5;

impl Host {
    /// Commits an accepted command: capture, cache, sequence, per-peer
    /// delivery, then the sim acknowledgement through the captured range.
    ///
    /// After the sim has committed nothing undoes it (T141 Reading 5): the
    /// acknowledgement runs whether or not the capture steps succeeded, so a
    /// failed record leaves no unacknowledged evidence behind; the capture
    /// failure is then returned and the next checkpoint fails to load.
    pub(super) fn commit_accepted(
        &mut self,
        peer: PeerHandle,
        frame: &impl IntentHeader,
        canonical: Vec<u8>,
        accepted: &Accepted,
        before: u64,
    ) -> Result<(), HostError> {
        let after = self.held().last_sequence();
        // Step 1 of the tail (S-3, A-1): auto-pause, then the turn timer.
        self.after_commit(before, after);
        let result = self.capture_accepted(peer, frame, canonical, accepted, before, after);
        // T168 B-2/B-5: the range's page events are read before the
        // acknowledgement, which is where the sim journal forgets them.
        let page_events = if self.pages.is_some() {
            Some(self.page_events(before, after))
        } else {
            None
        };
        let acknowledged = self
            .with_area(|history| history.acknowledge(after))
            .map_err(|_| HostError::Invariant("sim acknowledgement failed"));
        let command = result.and(acknowledged);
        // T168 B-5: the pass runs after the command's own tail. Only a pass
        // that journaled gets a tail of its own (`HostOp::Action` over its
        // range); a quiet one adds no record, publication or after_commit.
        let pass = match page_events {
            None => Ok(pages::PassResult::NotRun),
            Some(Ok(events)) => self.run_page_pass(PageTrigger::PeerCommand, events),
            Some(Err(error)) => Err(error),
        };
        let pass = match pass {
            Ok(pages::PassResult::Ran { journaled: true }) => {
                self.finish_host_operation(HostOp::Action, after)
            }
            Ok(_) => Ok(()),
            Err(error) => Err(error),
        };
        // The command's error, if any, wins over the pass's.
        command.and(pass)
    }

    /// The fallible capture steps of [`commit_accepted`](Self::commit_accepted).
    ///
    /// Every v3 session's page is decided (read-only) before the record is
    /// built, so a fenced session contributes no view; nothing is delivered or
    /// appended unless the record is built (as for v1/v2 deliveries).
    fn capture_accepted(
        &mut self,
        peer: PeerHandle,
        frame: &impl IntentHeader,
        canonical: Vec<u8>,
        accepted: &Accepted,
        before: u64,
        after: u64,
    ) -> Result<(), HostError> {
        let (epoch, seq) = (frame.header_epoch(), frame.header_seq());
        let count = after - before;
        if count as usize > MAX_NEW_EVENTS_PER_COMMAND_RT {
            return Err(HostError::Invariant("command produced too many events"));
        }
        let events: Vec<HistoryEnvelope> = if count == 0 {
            Vec::new()
        } else {
            self.held()
                .read_after(before, MAX_HISTORY_PAGE)
                .map_err(|_| HostError::Invariant("captured range unreadable"))?
        };
        if events.len() as u64 != count {
            return Err(HostError::Invariant("captured range incomplete"));
        }
        let captured_outcome = capture_outcome(accepted.outcome(), &events)?;
        let world = self.held().world();
        let processed_tick = self.server_tick();
        let protocol = self.config.protocol;
        let involved = involved_entities(world, accepted);

        let mut deliveries: Vec<(PeerHandle, LoggedFrame)> = Vec::new();
        let mut views: Vec<CapturedView> = Vec::new();
        let mut receipt_ref = None;
        for (handle, session) in &self.sessions {
            // A v3 session never gets v2 frames; its page is decided below.
            if session.resync_pending || session.v3.is_some() {
                continue;
            }
            let view = session.view();
            let mut ops = Vec::new();
            if *handle == peer {
                ops.push(receipt_op(
                    session.epoch,
                    seq,
                    processed_tick,
                    ReceiptStatus::Applied,
                ));
            }
            if protocol == ProtocolSelection::V2 {
                let candidates: Vec<EventCandidate> = events
                    .iter()
                    .filter_map(|envelope| view.candidate(&envelope.payload))
                    .collect();
                let projected = project_events(&candidates)
                    .map_err(|_| HostError::Invariant("projection of sim vocabulary failed"))?;
                ops.extend(projected);
            }
            let health: Vec<CapturedHealth> = view.health_entries(world, &involved);
            let turn = view.turn(world);
            for entry in &health {
                ops.push(health_op(entry));
            }
            if let Some(turn) = &turn {
                ops.push(turn_op(turn));
            }
            if ops.is_empty() {
                continue;
            }
            if ops.len() > MAX_DELIVERY_OPS_PER_COMMAND {
                return Err(HostError::Invariant(
                    "delivery ops exceed the per-command bound",
                ));
            }
            let bytes = encode_frame(protocol, processed_tick, session.next_event_seq, &ops)?;
            if bytes.len() > MAX_DELIVERY_BYTES_PER_COMMAND_PEER {
                return Err(HostError::Invariant(
                    "delivery frame exceeds the per-command bound",
                ));
            }
            if *handle == peer {
                receipt_ref = Some((session.generation, session.next_ordinal));
            }
            deliveries.push((
                *handle,
                LoggedFrame {
                    ordinal: 0,
                    event_seq: Some(session.next_event_seq),
                    bytes,
                },
            ));
            views.push(CapturedView {
                epoch: session.epoch,
                health,
                turn,
            });
        }
        // v3 sessions (D-6 to D-10): each page is decided without changing
        // anything; a session that gets at least one frame adds its view.
        let decisions = self.decide_v3_pages(
            None,
            &events,
            Some((peer, seq, frame.header_answers())),
            Some(&involved),
            false,
        );
        for (_, decision) in &decisions {
            if let V3Decision::Deliver(plan) = decision {
                if let (false, Some(view)) = (plan.frames.is_empty(), &plan.capture) {
                    views.push(view.clone());
                }
            }
        }
        views.sort_by_key(|view| view.epoch);
        let record = CapturedRecord {
            capture_seq: self.last_capture + 1,
            epoch,
            lane: LANE_COMBAT,
            seq,
            history_start: before,
            history_end: after,
            outcome: captured_outcome,
            processed_tick,
            events,
            views,
        };
        let len = record_len(&record);
        if len > MAX_CAPTURE_RECORD_BYTES {
            return Err(HostError::Invariant("capture record exceeds its bound"));
        }
        let v3_originator = self
            .sessions
            .get(&peer)
            .is_some_and(|session| session.v3.is_some());
        let v4_originator = self
            .sessions
            .get(&peer)
            .and_then(|session| session.v3.as_ref())
            .is_some_and(|session| session.v4.is_some());
        let v5_originator = self.sessions.get(&peer).is_some_and(v5::is_v5);
        let answer = frame.header_answers().then_some(OperationStatus::Applied);
        let template = self.receipt_template_len(
            (v3_originator, v4_originator, v5_originator),
            epoch,
            seq,
            processed_tick,
            ReceiptV3::Applied,
            answer.as_ref(),
        )?;

        // Infallible appends from here on (room reserved before execution).
        self.executions += 1;
        self.last_capture = record.capture_seq;
        self.capture_bytes += len;
        self.capture_lens.push_back(len);
        self.captures.push_back(CaptureEntry::Command(record));
        for (handle, logged) in deliveries {
            let session = self.sessions.get_mut(&handle).expect("iterated above");
            push_frames(&mut self.egress_bytes, session, vec![logged])?;
        }
        for (handle, decision) in decisions {
            let outcome = self.commit_v3(handle, decision);
            if handle == peer {
                receipt_ref = match outcome {
                    V3Outcome::Logged { receipt } => receipt,
                    V3Outcome::Staged | V3Outcome::Fenced => None,
                };
            }
        }
        // A fenced originator has no session to update (A-1): its staged
        // commands later fail `SessionExpired`.
        if let Some(session) = self.sessions.get_mut(&peer) {
            session.next_new_seq = seq + 1;
            cache_insert(
                session,
                CacheEntry {
                    seq,
                    bytes: canonical.len() + template,
                    canonical,
                    status: ReceiptV3::Applied,
                    processed_tick,
                    answer,
                    receipt: receipt_ref,
                },
            );
        }
        Ok(())
    }

    /// The retry-cache receipt-only template length (event_seq = 0), in the
    /// session wire's codec (D-1). `wire` is the session's `(v3, v4, v5)`;
    /// `answer` is the status of a v5 operation's `OperationResult`, whose
    /// frame this is instead of a receipt's.
    pub(super) fn receipt_template_len(
        &self,
        wire: (bool, bool, bool),
        epoch: [u8; 16],
        seq: u64,
        processed_tick: u64,
        status: ReceiptV3,
        answer: Option<&OperationStatus>,
    ) -> Result<usize, HostError> {
        let (v3, v4, v5) = wire;
        if v3 {
            let op = receipt_op_v3(epoch, seq, processed_tick, status);
            let bytes = if v4 {
                let (ops, result) = match answer {
                    Some(status) => (
                        Vec::new(),
                        Some(OperationResult {
                            epoch,
                            seq,
                            tick: processed_tick,
                            status: status.clone(),
                        }),
                    ),
                    None => (vec![DeltaOpV4::V3(op)], None),
                };
                v5::encode_delta(v5, processed_tick, 0, ops, result)
            } else {
                codec_v3::encode_delta(&DeltaFrameV3 {
                    lane: LANE_COMBAT,
                    server_tick: processed_tick,
                    event_seq: 0,
                    ops: vec![op],
                })
            };
            return Ok(bytes.map_err(|_| HostError::Invariant(V3_ENCODE))?.len());
        }
        let ops = vec![receipt_op(
            epoch,
            seq,
            processed_tick,
            trusted_status(status),
        )];
        Ok(encode_frame(self.config.protocol, processed_tick, 0, &ops)?.len())
    }

    /// Check-only worst-case room for one accepted command (§6).
    pub(super) fn accepted_room(&self) -> Result<bool, HostError> {
        if self.last_capture >= u64::MAX - 1 {
            return Err(HostError::CounterExhausted);
        }
        // A bound command may be followed by a journaling pass, which needs
        // its own record (T168 B-6); an unbound host reserves one.
        let (records, bytes) = if self.pages.is_some() {
            (2, MAX_CAPTURE_RECORD_BYTES + MAX_HOST_RECORD_BYTES)
        } else {
            (1, MAX_CAPTURE_RECORD_BYTES)
        };
        if self.captures.len() + records > MAX_CAPTURE_RECORDS
            || self.capture_bytes + bytes > MAX_CAPTURE_BYTES
        {
            return Ok(false);
        }
        if self.held().pending_len() + MAX_NEW_EVENTS_PER_COMMAND_RT > MAX_HISTORY_EVENTS {
            return Ok(false);
        }
        let caps = self.egress_caps;
        let mut host = self.egress_bytes;
        for session in self.sessions.values() {
            if session.resync_pending || session.v3.is_some() {
                continue;
            }
            if session.log.len() + 1 > caps.per_peer_frames
                || session.log_bytes + MAX_DELIVERY_BYTES_PER_COMMAND_PEER > caps.per_peer_bytes
            {
                return Ok(false);
            }
            host += MAX_DELIVERY_BYTES_PER_COMMAND_PEER;
        }
        Ok(host <= caps.host_bytes)
    }

    /// Check-only egress room for `frames` on one session.
    pub(super) fn room(&self, session: &Session, frames: &[LoggedFrame]) -> bool {
        let bytes: usize = frames.iter().map(|frame| frame.bytes.len()).sum();
        self.room_for(session, frames.len(), bytes)
    }

    /// Check-only egress room for `count` frames of `bytes` encoded bytes.
    /// A v4 session's lane-1 frames and bytes count beside its delivery log
    /// (C-7, Reading 23); a v1–v3 session counts zero.
    pub(super) fn room_for(&self, session: &Session, count: usize, bytes: usize) -> bool {
        let caps = self.egress_caps;
        let (lane1_frames, lane1_bytes) = session.lane1_egress();
        session.log.len() + lane1_frames + count <= caps.per_peer_frames
            && session.log_bytes + lane1_bytes + bytes <= caps.per_peer_bytes
            && self.egress_bytes + bytes <= caps.host_bytes
    }

    /// Chunks `ops` into frames at the session's next delivery sequences.
    pub(super) fn chunk_frames(
        &self,
        session: &Session,
        ops: &[protocol_v2::DeltaOp],
    ) -> Result<Vec<LoggedFrame>, HostError> {
        let mut frames = Vec::new();
        let mut event_seq = session.next_event_seq;
        for chunk in ops.chunks(MAX_DELTA_OPS) {
            let bytes = encode_frame(self.config.protocol, self.server_tick(), event_seq, chunk)?;
            frames.push(LoggedFrame {
                ordinal: 0,
                event_seq: Some(event_seq),
                bytes,
            });
            event_seq = event_seq
                .checked_add(1)
                .ok_or(HostError::CounterExhausted)?;
        }
        Ok(frames)
    }

    /// The fresh filtered state frames for one session.
    pub(super) fn state_frames(&self, session: &Session) -> Result<Vec<LoggedFrame>, HostError> {
        let ops = session.view().full_state_ops(self.held().world());
        self.chunk_frames(session, &ops)
    }

    // -- captures ------------------------------------------------------------

    /// The `Command` entries of the page
    /// [`read_capture_entries`](Self::read_capture_entries) returns for the
    /// same arguments, in order (a page may hold fewer than `limit` records
    /// when host records sit in it). Inert: advances nothing.
    pub fn read_captures(
        &self,
        after: u64,
        limit: usize,
    ) -> Result<Vec<CapturedRecord>, HostError> {
        Ok(self
            .read_capture_entries(after, limit)?
            .into_iter()
            .filter_map(|entry| match entry {
                CaptureEntry::Command(record) => Some(record),
                CaptureEntry::Host(_) => None,
            })
            .collect())
    }

    /// Up to `limit` cloned entries with `capture_seq > after`, in order: the
    /// same cursor rules and errors as [`read_captures`](Self::read_captures).
    /// Inert: advances nothing.
    pub fn read_capture_entries(
        &self,
        after: u64,
        limit: usize,
    ) -> Result<Vec<CaptureEntry>, HostError> {
        if limit == 0 || limit > MAX_CAPTURE_PAGE {
            return Err(HostError::InvalidPageLimit { limit });
        }
        if after < self.capture_acknowledged {
            return Err(HostError::StaleCaptureCursor {
                requested: after,
                acknowledged: self.capture_acknowledged,
            });
        }
        if after > self.last_capture {
            return Err(HostError::FutureCaptureCursor {
                requested: after,
                last: self.last_capture,
            });
        }
        let skip = (after - self.capture_acknowledged) as usize;
        Ok(self
            .captures
            .iter()
            .skip(skip)
            .take(limit)
            .cloned()
            .collect())
    }

    /// Advances the capture watermark through `through`, retiring the
    /// prefix and freeing capture bytes. At or below the watermark is an
    /// idempotent no-op; past the last capture is
    /// [`HostError::FutureCaptureCursor`].
    pub fn acknowledge_captures(&mut self, through: u64) -> Result<(), HostError> {
        if through > self.last_capture {
            return Err(HostError::FutureCaptureCursor {
                requested: through,
                last: self.last_capture,
            });
        }
        if through <= self.capture_acknowledged {
            return Ok(());
        }
        let drop = (through - self.capture_acknowledged) as usize;
        for _ in 0..drop {
            self.captures.pop_front();
            let len = self
                .capture_lens
                .pop_front()
                .expect("lengths track records");
            self.capture_bytes -= len;
        }
        self.capture_acknowledged = through;
        Ok(())
    }

    /// The capture acknowledgement watermark.
    pub fn capture_acknowledged(&self) -> u64 {
        self.capture_acknowledged
    }

    /// The last issued capture sequence (0 before the first).
    pub fn last_capture(&self) -> u64 {
        self.last_capture
    }
}
