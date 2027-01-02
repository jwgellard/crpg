//! Snapshot staging, paging and v3/v4/v5 publication (F0d-2: moved out of `host.rs`; T204r2 wraps a v5 session's frames).

use crate::capture::{CapturedView, HostOp};
use crate::host_v3::{host_facts_image, key_of, outbox_fits, read_world, Gate, PagePlan, V3Stage};
use crate::host_v4::{outbox_fits_v4, position_rows};
use crpg_core::EntityId;
use crpg_net::codec_transfer;
use crpg_net::codec_v3;
use crpg_net::facts_v3::{clock_op, host_facts_op, project_page, project_snapshot_v3, HostInput};
use crpg_net::interest::EntityKey;
use crpg_net::positions_v4::{project_page_v4, project_snapshot_v4};
use crpg_net::projection_v3::{
    project_events as project_events_v3, EventCandidate as EventCandidateV3,
};
use crpg_net::projection_v4::{
    project_events as project_events_v4, EventCandidate as EventCandidateV4,
};
use crpg_net::protocol::{NetId, LANE_COMBAT, MAX_DELTA_OPS};
use crpg_net::protocol_transfer::{TransferDown, TransferId};
use crpg_net::protocol_v3::{
    DeltaFrame as DeltaFrameV3, DeltaOp as DeltaOpV3, PauseRights, ReceiptStatus as ReceiptV3,
    POLICY_CLOCK_HEARTBEAT_TICKS,
};
use crpg_net::protocol_v4::{DeltaOp as DeltaOpV4, Point};
use crpg_net::protocol_v5::{OperationResult, OperationStatus};
use crpg_net::transfer_v3;
use crpg_sim::{HistoryEnvelope, HistoryEvent};
use std::collections::{BTreeMap, BTreeSet};

use super::{
    DisclosureGrants, Host, HostError, LoggedFrame, PeerHandle, Session, SnapshotCause, V3Decision,
    V3Outcome, SNAPSHOT_SEGMENTS_PER_CHUNK,
};

use super::frames::{commit_v3_stage, pace_session, push_frames, V3_ENCODE};
use super::grants::{id_map, lookup};
use super::peer_view::PeerView;
use super::receipts::receipt_op_v3;
use super::v5;

impl Host {
    /// S§7: stages one snapshot transfer for `peer`, atomically. Steps 1–5
    /// only read; step 6 commits. `cause` picks the `Cancel` reason for an
    /// in-flight transfer (`Aborted` on narrowing, `Superseded` on `Resync`).
    pub(super) fn stage_snapshot(
        &mut self,
        peer: PeerHandle,
        grants: DisclosureGrants,
        map: BTreeMap<EntityId, NetId>,
        next_net: u64,
        cause: SnapshotCause,
    ) -> Result<(), HostError> {
        // Steps 1–5: determine, reading only.
        let (transfer_id, cancel, frames) = {
            let session = self.sessions.get(&peer).ok_or(HostError::UnknownPeer)?;
            // 1. Transfer-id counter sentinel.
            if session.next_transfer == u64::MAX {
                return Err(HostError::CounterExhausted);
            }
            let transfer_id = session.next_transfer;
            let epoch = session.epoch;
            let cursor = session.last_event_seq();
            // 2. Cancel the in-flight transfer first, if any.
            let cancel: Option<Vec<u8>> =
                match session.in_flight {
                    Some(old) => {
                        let message = TransferDown::Cancel {
                            epoch,
                            transfer: TransferId::new(old).expect("in-flight id is nonzero"),
                            reason: cause.cancel_reason(),
                        };
                        Some(codec_transfer::encode_down(&message).map_err(|_| {
                            HostError::Invariant("snapshot transfer failed to encode")
                        })?)
                    }
                    None => None,
                };
            // 3. Body from the (current or new) grants and map.
            let view = PeerView {
                grants: &grants,
                map: &map,
            };
            let body = view.snapshot_body(self.held().world());
            // 4. Canonical `plan_transfer` bytes.
            let frames = codec_transfer::plan_transfer(
                epoch,
                TransferId::new(transfer_id).expect("nonzero by the step-1 check"),
                self.server_tick(),
                cursor,
                SNAPSHOT_SEGMENTS_PER_CHUNK,
                &body,
            )
            .map_err(|_| HostError::Invariant("snapshot transfer failed to encode"))?;
            // 5. Room against the cleared log; the ordinal counter must stay
            //    below `u64::MAX`.
            let count = frames.len() + usize::from(cancel.is_some());
            let bytes: usize =
                frames.iter().map(Vec::len).sum::<usize>() + cancel.as_ref().map_or(0, Vec::len);
            let caps = self.egress_caps;
            let ordinal_room = (u64::MAX - 1).saturating_sub(session.next_ordinal);
            if count as u64 > ordinal_room {
                return Err(HostError::CounterExhausted);
            }
            if count + session.lane1_egress().0 > caps.per_peer_frames
                || bytes + session.lane1_egress().1 > caps.per_peer_bytes
                || self.egress_bytes - session.log_bytes + bytes > caps.host_bytes
            {
                return Err(HostError::QueueFull);
            }
            (transfer_id, cancel, frames)
        };

        // Step 6: commit (cannot fail).
        let session = self.sessions.get_mut(&peer).expect("checked above");
        if matches!(cause, SnapshotCause::Narrowed) {
            session.grants = grants;
            session.install_map(map, next_net);
        }
        self.egress_bytes -= session.log_bytes;
        session.log.clear();
        session.log_bytes = 0;
        session.delivered = session.next_ordinal - 1;
        let mut entries = Vec::new();
        if let Some(cancel) = cancel {
            entries.push(LoggedFrame {
                ordinal: 0,
                event_seq: None,
                bytes: cancel,
            });
        }
        for bytes in frames {
            entries.push(LoggedFrame {
                ordinal: 0,
                event_seq: None,
                bytes,
            });
        }
        push_frames(&mut self.egress_bytes, session, entries)?;
        session.in_flight = Some(transfer_id);
        session.next_transfer += 1;
        Ok(())
    }

    /// The host's values for a viewer with `rights` (C-6): the remaining
    /// timer clamped to a `u32`.
    pub(super) fn host_input(&self, rights: PauseRights) -> HostInput {
        HostInput {
            paused: self.paused,
            rights,
            auto_pause: self.settings.auto_pause,
            turn_timer_ms: self
                .turn_timer_remaining_ms()
                .map(|ms| u32::try_from(ms).unwrap_or(u32::MAX)),
        }
    }

    /// C-5 steps 1 to 4 for one session: reads only, so a failure changes
    /// nothing. Dispatches on the session's wire (B-7): a v4 session's staging
    /// page anchors its positions after the transfer, a v3 session's is the
    /// single `[Clock, HostFacts]` delta.
    pub(super) fn plan_stage(
        &self,
        session: &Session,
        grants: &DisclosureGrants,
        cause: SnapshotCause,
    ) -> Result<V3Stage, HostError> {
        if session.v3.as_ref().is_some_and(|v3| v3.v4.is_some()) {
            self.plan_v4_stage(session, grants, cause)
        } else {
            self.plan_v3_stage(session, grants, cause)
        }
    }

    /// C-5 steps 1 to 4 for a v3 session.
    fn plan_v3_stage(
        &self,
        session: &Session,
        grants: &DisclosureGrants,
        cause: SnapshotCause,
    ) -> Result<V3Stage, HostError> {
        let v3 = session.v3.as_ref().ok_or(HostError::NotV3Peer)?;
        // 1. Transfer-id counter sentinel.
        if session.next_transfer == u64::MAX {
            return Err(HostError::CounterExhausted);
        }
        let transfer = session.next_transfer;
        let epoch = session.epoch;
        let tick = self.server_tick();
        // 2. Cancel the in-flight transfer first, if any.
        let cancel = match session.in_flight {
            Some(old) => Some(
                transfer_v3::encode_down(&TransferDown::Cancel {
                    epoch,
                    transfer: TransferId::new(old).expect("in-flight id is nonzero"),
                    reason: cause.cancel_reason(),
                })
                .map_err(|_| HostError::Invariant(V3_ENCODE))?,
            ),
            None => None,
        };
        // 3. The snapshot, projected on clones of the two views.
        let read = read_world(
            self.held().world(),
            tick,
            grants,
            &v3.fact_grants,
            &session.control,
        );
        let mut view = v3.view.clone();
        let mut facts = v3.facts.clone();
        let projection = project_snapshot_v3(
            &mut view,
            &mut facts,
            &read.viewer(epoch),
            &read.fact_context(),
        )
        .map_err(|_| HostError::Invariant("v3 snapshot projection failed"))?;
        // 4. The canonical plan, then C-6's host-facts delta.
        let frames = transfer_v3::plan_transfer(
            epoch,
            TransferId::new(transfer).expect("nonzero by the step-1 check"),
            tick,
            session.last_event_seq(),
            SNAPSHOT_SEGMENTS_PER_CHUNK,
            &projection.body,
        )
        .map_err(|_| HostError::Invariant(V3_ENCODE))?;
        let input = self.host_input(v3.rights);
        let clock = clock_op(&input, v3.fact_grants.host);
        let delta_seq = session.next_event_seq;
        let delta = codec_v3::encode_delta(&DeltaFrameV3 {
            lane: LANE_COMBAT,
            server_tick: tick,
            event_seq: delta_seq,
            ops: vec![clock.clone(), host_facts_op(&input, v3.fact_grants.host)],
        })
        .map_err(|_| HostError::Invariant(V3_ENCODE))?;
        let count = frames.len() + usize::from(cancel.is_some()) + 1;
        let bytes = frames.iter().map(Vec::len).sum::<usize>()
            + cancel.as_ref().map_or(0, Vec::len)
            + delta.len();
        let ordinal_room = (u64::MAX - 1).saturating_sub(session.next_ordinal);
        if count as u64 > ordinal_room || delta_seq == u64::MAX {
            return Err(HostError::CounterExhausted);
        }
        if !outbox_fits(count, bytes) {
            return Err(HostError::Invariant("v3 plan exceeds the outbox bound"));
        }
        Ok(V3Stage {
            view,
            facts,
            positions: None,
            cancel,
            frames,
            deltas: vec![(delta_seq, delta)],
            transfer,
            tick,
            clock,
            image: host_facts_image(
                v3.rights,
                self.settings.auto_pause,
                v3.fact_grants.host,
                self.timer_epoch(),
            ),
        })
    }

    /// C-5 steps 1 to 4 for a v4 session (B-7, HM-7): the same transfer, then
    /// the anchoring page on the same clones — `project_page_v4` with B-4's
    /// rows, then `[V3(Clock), V3(HostFacts)]` — cut by
    /// `codec_v4::frame_spans`, one `event_seq` per frame, within
    /// [`outbox_fits_v4`].
    pub(super) fn plan_v4_stage(
        &self,
        session: &Session,
        grants: &DisclosureGrants,
        cause: SnapshotCause,
    ) -> Result<V3Stage, HostError> {
        const PAGE: &str = "v3 page projection failed";
        let v3 = session.v3.as_ref().ok_or(HostError::NotV3Peer)?;
        let blob = v3.v4.as_ref().ok_or(HostError::NotV4Peer)?;
        // 1. Transfer-id counter sentinel.
        if session.next_transfer == u64::MAX {
            return Err(HostError::CounterExhausted);
        }
        let transfer = session.next_transfer;
        let epoch = session.epoch;
        let tick = self.server_tick();
        // 2. Cancel the in-flight transfer first, if any.
        let cancel = match session.in_flight {
            Some(old) => Some(
                transfer_v3::encode_down(&TransferDown::Cancel {
                    epoch,
                    transfer: TransferId::new(old).expect("in-flight id is nonzero"),
                    reason: cause.cancel_reason(),
                })
                .map_err(|_| HostError::Invariant(V3_ENCODE))?,
            ),
            None => None,
        };
        // 3. The snapshot, projected on clones of the three views.
        let read = read_world(
            self.held().world(),
            tick,
            grants,
            &v3.fact_grants,
            &session.control,
        );
        let mut view = v3.view.clone();
        let mut facts = v3.facts.clone();
        let mut positions = blob.positions.clone();
        let projection = project_snapshot_v4(
            &mut view,
            &mut facts,
            &mut positions,
            &read.viewer(epoch),
            &read.fact_context(),
        )
        .map_err(|_| HostError::Invariant("v3 snapshot projection failed"))?;
        let frames = transfer_v3::plan_transfer(
            epoch,
            TransferId::new(transfer).expect("nonzero by the step-1 check"),
            tick,
            session.last_event_seq(),
            SNAPSHOT_SEGMENTS_PER_CHUNK,
            &projection.body,
        )
        .map_err(|_| HostError::Invariant(V3_ENCODE))?;
        // 4. The anchoring page, then C-6's two host ops.
        let rows = position_rows(self.held().world(), grants, &blob.withheld);
        let page = project_page_v4(
            &mut view,
            &mut facts,
            &mut positions,
            &read.viewer(epoch),
            &read.fact_context(),
            &rows,
        )
        .map_err(|_| HostError::Invariant(PAGE))?;
        let input = self.host_input(v3.rights);
        let clock = clock_op(&input, v3.fact_grants.host);
        let mut ops: Vec<DeltaOpV4> = page.ops;
        ops.push(DeltaOpV4::V3(clock.clone()));
        ops.push(DeltaOpV4::V3(host_facts_op(&input, v3.fact_grants.host)));
        let deltas = v5::encode_page(v3.v5, tick, session.next_event_seq, ops, None)?;
        let count = frames.len() + usize::from(cancel.is_some()) + deltas.len();
        let bytes = frames.iter().map(Vec::len).sum::<usize>()
            + cancel.as_ref().map_or(0, Vec::len)
            + deltas.iter().map(|(_, bytes)| bytes.len()).sum::<usize>();
        let ordinal_room = (u64::MAX - 1).saturating_sub(session.next_ordinal);
        if count as u64 > ordinal_room {
            return Err(HostError::CounterExhausted);
        }
        if !outbox_fits_v4(count, bytes) {
            return Err(HostError::Invariant("v4 plan exceeds the outbox bound"));
        }
        Ok(V3Stage {
            view,
            facts,
            positions: Some(positions),
            cancel,
            frames,
            deltas,
            transfer,
            tick,
            clock,
            image: host_facts_image(
                v3.rights,
                self.settings.auto_pause,
                v3.fact_grants.host,
                self.timer_epoch(),
            ),
        })
    }

    /// Ends a v3 session's deltas until its transfer ends (E-2): a frame the
    /// held-delta budget refused.
    pub(super) fn close_throttle(&mut self, peer: PeerHandle) {
        if let Some(throttle) = self
            .sessions
            .get_mut(&peer)
            .and_then(|session| session.v3.as_mut())
            .and_then(|v3| v3.throttle.as_mut())
        {
            throttle.close();
        }
    }

    /// Moves `peer`'s outbox into its delivery log while the egress caps
    /// allow (C-7).
    pub(super) fn pace(&mut self, peer: PeerHandle) {
        if let Some(session) = self.sessions.get_mut(&peer) {
            pace_session(&mut self.egress_bytes, &self.egress_caps, session);
        }
    }

    /// Stages a pending resync state if there is room.
    pub(super) fn try_resync(&mut self, peer: PeerHandle) -> Result<(), HostError> {
        let session = self.sessions.get(&peer).ok_or(HostError::UnknownPeer)?;
        if !session.resync_pending {
            return Ok(());
        }
        let frames = self.state_frames(session)?;
        if !self.room(session, &frames) {
            return Err(HostError::QueueFull);
        }
        let session = self.sessions.get_mut(&peer).expect("checked above");
        push_frames(&mut self.egress_bytes, session, frames)?;
        session.resync_pending = false;
        Ok(())
    }

    // -- v3 publication (T141d) ----------------------------------------------

    /// One session's page for one operation, dispatching on its wire (B-5):
    /// a v3 session's is [`plan_v3_page`](Self::plan_v3_page), a v4 session's
    /// is [`plan_v4_page`](Self::plan_v4_page).
    fn plan_page(
        &self,
        session: &Session,
        events: &[HistoryEnvelope],
        receipt: Option<DeltaOpV3>,
        result: Option<OperationResult>,
        involved: Option<&BTreeSet<EntityId>>,
        heartbeat: bool,
    ) -> Result<PagePlan, HostError> {
        if session.v3.as_ref().is_some_and(|v3| v3.v4.is_some()) {
            self.plan_v4_page_with(session, events, receipt, result, involved, heartbeat)
        } else {
            self.plan_v3_page(session, events, receipt, involved, heartbeat)
        }
    }

    /// One v3 session's page for one operation (D-7), built on clones of its
    /// two views and so reading only: `[receipt?] ++ enters ++ events ++ rest
    /// of the page ++ [Clock?] ++ [HostFacts?]`, cut by `frame_spans` (H-6),
    /// one `event_seq` per span. `involved` (an accepted peer command's
    /// entities) asks for the session's capture view (D-10). `heartbeat` marks
    /// a running host's tick publication, which adds a due `Clock` (E-1).
    fn plan_v3_page(
        &self,
        session: &Session,
        events: &[HistoryEnvelope],
        receipt: Option<DeltaOpV3>,
        involved: Option<&BTreeSet<EntityId>>,
        heartbeat: bool,
    ) -> Result<PagePlan, HostError> {
        const PAGE: &str = "v3 page projection failed";
        let v3 = session.v3.as_ref().ok_or(HostError::NotV3Peer)?;
        let world = self.held().world();
        let tick = self.server_tick();
        let epoch = session.epoch;
        // (1) The contexts, with the `Despawned` events granted present and
        // despawn as the removals this page may read as `Despawned`.
        let mut despawned: Vec<EntityKey> = events
            .iter()
            .filter_map(|envelope| match &envelope.payload {
                HistoryEvent::Despawned { entity }
                    if lookup(&session.grants, *entity)
                        .is_some_and(|grant| grant.present && grant.despawn) =>
                {
                    Some(key_of(world, *entity))
                }
                _ => None,
            })
            .collect();
        despawned.sort();
        despawned.dedup();
        let read = read_world(
            world,
            tick,
            &session.grants,
            &v3.fact_grants,
            &session.control,
        )
        .with_despawned(despawned);
        // (2) The page, on clones of the two views.
        let mut view = v3.view.clone();
        let mut facts = v3.facts.clone();
        let page = project_page(
            &mut view,
            &mut facts,
            &read.viewer(epoch),
            &read.fact_context(),
        )
        .map_err(|_| HostError::Invariant(PAGE))?;
        // (3) The event ops: ids resolve against the ids live after the page
        // or, failing that, before it (D-8).
        let ids = id_map(world, &session.grants, &view, Some(&v3.view));
        let peer_view = PeerView {
            grants: &session.grants,
            map: &ids,
        };
        let candidates: Vec<EventCandidateV3> = events
            .iter()
            .filter_map(|envelope| {
                peer_view.candidate_v3(
                    &session.control,
                    v3.fact_grants.encounter.mode,
                    &envelope.payload,
                )
            })
            .collect();
        let mut event_ops: Vec<DeltaOpV3> = Vec::new();
        for chunk in candidates.chunks(MAX_DELTA_OPS) {
            event_ops.extend(project_events_v3(chunk).map_err(|_| HostError::Invariant(PAGE))?);
        }
        // (4) The host facts, current after auto-pause and the timer (D-12).
        let input = self.host_input(v3.rights);
        let clock = clock_op(&input, v3.fact_grants.host);
        let image = host_facts_image(
            v3.rights,
            self.settings.auto_pause,
            v3.fact_grants.host,
            self.timer_epoch(),
        );
        let heartbeat_due =
            heartbeat && tick.saturating_sub(v3.last_clock_tick) >= POLICY_CLOCK_HEARTBEAT_TICKS;
        let send_clock = heartbeat_due || v3.sent_clock.as_ref() != Some(&clock);
        let send_facts = v3.sent_host_facts != Some(image);
        let mut ops: Vec<DeltaOpV3> = Vec::new();
        ops.extend(receipt);
        ops.extend_from_slice(&page.ops[..page.enters]);
        ops.extend(event_ops);
        ops.extend_from_slice(&page.ops[page.enters..]);
        if send_clock {
            ops.push(clock.clone());
        }
        if send_facts {
            ops.push(host_facts_op(&input, v3.fact_grants.host));
        }
        // (5, 6) No ops: no frame. Else one frame per span.
        let mut frames: Vec<(u64, Vec<u8>)> = Vec::new();
        if !ops.is_empty() {
            let spans = codec_v3::frame_spans(&ops).map_err(|_| HostError::Invariant(V3_ENCODE))?;
            let mut event_seq = session.next_event_seq;
            for span in spans {
                let bytes = codec_v3::encode_delta(&DeltaFrameV3 {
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
        let capture = involved.filter(|_| !frames.is_empty()).map(|involved| {
            let after_ids = id_map(world, &session.grants, &view, None);
            let after = PeerView {
                grants: &session.grants,
                map: &after_ids,
            };
            CapturedView {
                epoch,
                health: after.health_entries(world, involved),
                turn: after.turn(world),
            }
        });
        Ok(PagePlan {
            view,
            facts,
            positions: None,
            frames,
            clock: send_clock.then_some(clock),
            image: send_facts.then_some(image),
            tick,
            capture,
        })
    }

    /// One v4 session's page for one operation (B-5, B-6): the v3 layout with
    /// `project_page_v4` on clones of the three views and B-4's rows, so the
    /// `Position` ops are the page's tail; a `Moved` event is disclosed only
    /// when the same page carries a granted row for its entity (Reading 17).
    #[cfg(test)]
    pub(super) fn plan_v4_page(
        &self,
        session: &Session,
        events: &[HistoryEnvelope],
        receipt: Option<DeltaOpV3>,
        involved: Option<&BTreeSet<EntityId>>,
        heartbeat: bool,
    ) -> Result<PagePlan, HostError> {
        self.plan_v4_page_with(session, events, receipt, None, involved, heartbeat)
    }

    /// [`plan_v4_page`](Self::plan_v4_page) whose lead may instead be a v5
    /// session's `OperationResult` (T204r2 V-7): `result` takes the receipt's
    /// place, and a v5 session's frames are wrapped (V-9).
    pub(super) fn plan_v4_page_with(
        &self,
        session: &Session,
        events: &[HistoryEnvelope],
        receipt: Option<DeltaOpV3>,
        result: Option<OperationResult>,
        involved: Option<&BTreeSet<EntityId>>,
        heartbeat: bool,
    ) -> Result<PagePlan, HostError> {
        const PAGE: &str = "v3 page projection failed";
        let v3 = session.v3.as_ref().ok_or(HostError::NotV3Peer)?;
        let blob = v3.v4.as_ref().ok_or(HostError::NotV4Peer)?;
        let world = self.held().world();
        let tick = self.server_tick();
        let epoch = session.epoch;
        let mut despawned: Vec<EntityKey> = events
            .iter()
            .filter_map(|envelope| match &envelope.payload {
                HistoryEvent::Despawned { entity }
                    if lookup(&session.grants, *entity)
                        .is_some_and(|grant| grant.present && grant.despawn) =>
                {
                    Some(key_of(world, *entity))
                }
                _ => None,
            })
            .collect();
        despawned.sort();
        despawned.dedup();
        let read = read_world(
            world,
            tick,
            &session.grants,
            &v3.fact_grants,
            &session.control,
        )
        .with_despawned(despawned);
        // (2) The page, on clones of the three views.
        let mut view = v3.view.clone();
        let mut facts = v3.facts.clone();
        let mut positions = blob.positions.clone();
        let rows = position_rows(world, &session.grants, &blob.withheld);
        let page = project_page_v4(
            &mut view,
            &mut facts,
            &mut positions,
            &read.viewer(epoch),
            &read.fact_context(),
            &rows,
        )
        .map_err(|_| HostError::Invariant(PAGE))?;
        // (3) The event ops: the v3 candidates wrapped, and `Moved` under the
        // post-page id and the page's position grant.
        let ids = id_map(world, &session.grants, &view, Some(&v3.view));
        let peer_view = PeerView {
            grants: &session.grants,
            map: &ids,
        };
        let candidates: Vec<EventCandidateV4> = events
            .iter()
            .filter_map(|envelope| match &envelope.payload {
                HistoryEvent::Moved { entity, points } => {
                    let mapped: Option<Vec<Point>> = points
                        .iter()
                        .map(|point| Point::new(point.map(|component| component.to_raw())))
                        .collect();
                    let key = key_of(world, *entity);
                    Some(EventCandidateV4::Moved {
                        entity: view.net_id(key),
                        points: mapped?,
                        disclose: rows.iter().any(|row| row.key == key && row.granted),
                    })
                }
                other => peer_view
                    .candidate_v3(&session.control, v3.fact_grants.encounter.mode, other)
                    .map(EventCandidateV4::V3),
            })
            .collect();
        let mut event_ops: Vec<DeltaOpV4> = Vec::new();
        for chunk in candidates.chunks(MAX_DELTA_OPS) {
            event_ops.extend(project_events_v4(chunk).map_err(|_| HostError::Invariant(PAGE))?);
        }
        // (4) The host facts, current after auto-pause and the timer (D-12).
        let input = self.host_input(v3.rights);
        let clock = clock_op(&input, v3.fact_grants.host);
        let image = host_facts_image(
            v3.rights,
            self.settings.auto_pause,
            v3.fact_grants.host,
            self.timer_epoch(),
        );
        let heartbeat_due =
            heartbeat && tick.saturating_sub(v3.last_clock_tick) >= POLICY_CLOCK_HEARTBEAT_TICKS;
        let send_clock = heartbeat_due || v3.sent_clock.as_ref() != Some(&clock);
        let send_facts = v3.sent_host_facts != Some(image);
        let mut ops: Vec<DeltaOpV4> = Vec::new();
        ops.extend(receipt.map(DeltaOpV4::V3));
        ops.extend_from_slice(&page.ops[..page.enters]);
        ops.extend(event_ops);
        ops.extend_from_slice(&page.ops[page.enters..]);
        if send_clock {
            ops.push(DeltaOpV4::V3(clock.clone()));
        }
        if send_facts {
            ops.push(DeltaOpV4::V3(host_facts_op(&input, v3.fact_grants.host)));
        }
        // (5, 6) No ops: no frame. Else one frame per span.
        let frames: Vec<(u64, Vec<u8>)> = if ops.is_empty() && result.is_none() {
            Vec::new()
        } else {
            v5::encode_page(v3.v5, tick, session.next_event_seq, ops, result)?
        };
        let capture = involved.filter(|_| !frames.is_empty()).map(|involved| {
            let after_ids = id_map(world, &session.grants, &view, None);
            let after = PeerView {
                grants: &session.grants,
                map: &after_ids,
            };
            CapturedView {
                epoch,
                health: after.health_entries(world, involved),
                turn: after.turn(world),
            }
        });
        Ok(PagePlan {
            view,
            facts,
            positions: Some(positions),
            frames,
            clock: send_clock.then_some(clock),
            image: send_facts.then_some(image),
            tick,
            capture,
        })
    }

    /// What publication does for one v3 session (D-9), reading only: the page
    /// if its frames fit the egress room, else a restage, and a fence if
    /// either plan cannot be built. While the session's transfer is in flight
    /// the throttle decides first (E-2): too soon is [`V3Decision::Hold`]
    /// with nothing planned; an allowed page carries no event ops and no
    /// receipt, and one the held-delta budget refuses closes the session's
    /// deltas.
    fn decide_v3(
        &self,
        session: &Session,
        events: &[HistoryEnvelope],
        receipt: Option<DeltaOpV3>,
        result: Option<OperationResult>,
        involved: Option<&BTreeSet<EntityId>>,
        heartbeat: bool,
    ) -> V3Decision {
        let tick = self.server_tick();
        let throttle = session
            .v3
            .as_ref()
            .and_then(|v3| v3.throttle.as_ref())
            .filter(|_| session.in_flight.is_some());
        if let Some(throttle) = throttle {
            if throttle.gate(tick, 0, 0) != Gate::Open {
                return V3Decision::Hold { close: false };
            }
        }
        let (events, receipt, result) = if throttle.is_some() {
            (&[][..], None, None)
        } else {
            (events, receipt, result)
        };
        let Ok(plan) = self.plan_page(session, events, receipt, result, involved, heartbeat) else {
            return V3Decision::Fence;
        };
        let bytes: usize = plan.frames.iter().map(|(_, bytes)| bytes.len()).sum();
        if let Some(throttle) = throttle {
            if throttle.gate(tick, plan.frames.len(), bytes) != Gate::Open {
                return V3Decision::Hold { close: true };
            }
        }
        if self.room_for(session, plan.frames.len(), bytes) {
            return V3Decision::Deliver(plan);
        }
        match self.plan_stage(session, &session.grants, SnapshotCause::Resync) {
            Ok(stage) => V3Decision::Restage(stage),
            Err(_) => V3Decision::Fence,
        }
    }

    /// The decisions for every v3 session (`only` limits it to one), ascending
    /// handle. `origin` names the accepted command's originator, whose page
    /// leads with the `Applied` receipt.
    pub(super) fn decide_v3_pages(
        &self,
        only: Option<PeerHandle>,
        events: &[HistoryEnvelope],
        origin: Option<(PeerHandle, u64, bool)>,
        involved: Option<&BTreeSet<EntityId>>,
        heartbeat: bool,
    ) -> Vec<(PeerHandle, V3Decision)> {
        let tick = self.server_tick();
        self.sessions
            .iter()
            .filter(|(handle, session)| {
                session.v3.is_some() && only.is_none_or(|one| one == **handle)
            })
            .map(|(handle, session)| {
                let lead = origin.filter(|(originator, _, _)| originator == handle);
                // An answered operation frame's lead is its `OperationResult`
                // (V-7); every other accepted frame's is the `Applied` receipt.
                let answered = lead.is_some_and(|(_, _, answers)| answers);
                let receipt = lead
                    .filter(|_| !answered)
                    .map(|(_, seq, _)| receipt_op_v3(session.epoch, seq, tick, ReceiptV3::Applied));
                let result = lead
                    .filter(|_| answered)
                    .map(|(_, seq, _)| OperationResult {
                        epoch: session.epoch,
                        seq,
                        tick,
                        status: OperationStatus::Applied,
                    });
                (
                    *handle,
                    self.decide_v3(session, events, receipt, result, involved, heartbeat),
                )
            })
            .collect()
    }

    /// Commits one decision: logs the page and installs its clones, stages the
    /// replacement snapshot, or fences the session (D-9).
    pub(super) fn commit_v3(&mut self, handle: PeerHandle, decision: V3Decision) -> V3Outcome {
        match decision {
            V3Decision::Fence => {
                self.fence(handle);
                V3Outcome::Fenced
            }
            V3Decision::Hold { close } => {
                if close {
                    if let Some(throttle) = self
                        .sessions
                        .get_mut(&handle)
                        .and_then(|session| session.v3.as_mut())
                        .and_then(|v3| v3.throttle.as_mut())
                    {
                        throttle.close();
                    }
                }
                V3Outcome::Logged { receipt: None }
            }
            V3Decision::Restage(stage) => {
                let Some(session) = self.sessions.get_mut(&handle) else {
                    return V3Outcome::Fenced;
                };
                commit_v3_stage(
                    &mut self.egress_bytes,
                    &self.egress_caps,
                    session,
                    stage,
                    None,
                );
                V3Outcome::Staged
            }
            V3Decision::Deliver(plan) => {
                let Some(session) = self.sessions.get_mut(&handle) else {
                    return V3Outcome::Fenced;
                };
                let generation = session.generation;
                let first = session.next_ordinal;
                let frames: Vec<LoggedFrame> = plan
                    .frames
                    .into_iter()
                    .map(|(event_seq, bytes)| LoggedFrame {
                        ordinal: 0,
                        event_seq: Some(event_seq),
                        bytes,
                    })
                    .collect();
                let logged = !frames.is_empty();
                let logged_bytes: usize = frames.iter().map(|frame| frame.bytes.len()).sum();
                let logged_frames = frames.len();
                if push_frames(&mut self.egress_bytes, session, frames).is_err() {
                    self.fence(handle);
                    return V3Outcome::Fenced;
                }
                let v3 = session
                    .v3
                    .as_mut()
                    .expect("a v3 decision needs a v3 session");
                v3.view = plan.view;
                v3.facts = plan.facts;
                if let (Some(v4), Some(positions)) = (v3.v4.as_mut(), plan.positions) {
                    v4.positions = positions;
                }
                if let Some(throttle) = v3.throttle.as_mut() {
                    throttle.record(plan.tick, logged_frames, logged_bytes);
                }
                if let Some(clock) = plan.clock {
                    v3.sent_clock = Some(clock);
                    v3.last_clock_tick = plan.tick;
                }
                if let Some(image) = plan.image {
                    v3.sent_host_facts = Some(image);
                }
                V3Outcome::Logged {
                    receipt: logged.then_some((generation, first)),
                }
            }
        }
    }

    /// Publishes one operation to v3 sessions (`only` one, else every one,
    /// ascending by handle). A failure fences that session and never fails
    /// the operation, which has already committed (D-9).
    pub(super) fn publish_v3(&mut self, only: Option<PeerHandle>, events: &[HistoryEnvelope]) {
        self.publish_v3_with(only, events, false);
    }

    /// [`publish_v3`](Self::publish_v3) for one operation; `heartbeat` marks
    /// a tick of a running host, whose page carries a due `Clock` (E-1).
    pub(super) fn publish_v3_with(
        &mut self,
        only: Option<PeerHandle>,
        events: &[HistoryEnvelope],
        heartbeat: bool,
    ) {
        let decisions = self.decide_v3_pages(only, events, None, None, heartbeat);
        for (handle, decision) in decisions {
            self.commit_v3(handle, decision);
        }
    }

    /// Whether `op`'s publication is a running host's tick (E-1): only a tick
    /// of an unpaused host sends the heartbeat.
    pub(super) fn heartbeat_for(&self, op: HostOp) -> bool {
        op == HostOp::Tick && self.paused.is_none()
    }
}
