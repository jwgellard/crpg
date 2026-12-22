//! Reconnect tickets, grace and resume (F0d-2: moved out of `host.rs`, text unchanged).

use std::collections::VecDeque;

use crpg_net::codec_resume;
use crpg_net::codec_transfer;
use crpg_net::protocol::LANE_COMBAT;
use crpg_net::protocol_resume::{
    ConnectionFence, LaneProgress, ResumeAccepted, ResumeDown, ResumeProof, ResumeRejected,
    ResumeRejection, ResumeRequest, ResumeResult, ResumeTicket,
};
use crpg_net::protocol_transfer::{TransferDown, TransferId};
use crpg_net::resume::ResumeDecision;

use super::frames::{commit_v3_stage, push_frames};
use super::peer_view::PeerView;
use super::resolve::reset_lane1;
use super::{
    Grace, Host, HostError, LoggedFrame, PeerHandle, ResumeAnswer, Session, SnapshotCause,
    POLICY_RECONNECT_GRACE_MS, SNAPSHOT_SEGMENTS_PER_CHUNK,
};

impl Host {
    // -- reconnect grace (T025b) ----------------------------------------------

    /// G-2: store `proof` for a resumable session and return its ticket bytes.
    ///
    /// Precedence: [`Closed`](HostError::Closed), then
    /// [`UnknownPeer`](HostError::UnknownPeer) for no live session (a graced
    /// handle included), then [`NotResumable`](HostError::NotResumable) for a
    /// `bind_peer` session. The proof replaces any earlier one. An encode failure is `Invariant("resume ticket failed to encode")`.
    pub fn issue_resume_ticket(
        &mut self,
        peer: PeerHandle,
        proof: ResumeProof,
    ) -> Result<Vec<u8>, HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        let epoch = self
            .sessions
            .get(&peer)
            .ok_or(HostError::UnknownPeer)?
            .epoch;
        if !Self::resumable_kind(self.sessions.get(&peer).expect("checked above")) {
            return Err(HostError::NotResumable);
        }
        let ticket_proof = proof.clone();
        self.sessions.get_mut(&peer).expect("checked above").proof = Some(proof);
        codec_resume::encode_down(&ResumeDown::Ticket(ResumeTicket {
            epoch,
            proof: ticket_proof,
        }))
        .map_err(|_| HostError::Invariant("resume ticket failed to encode"))
    }

    /// G-3: hold `peer`'s disconnected session through its grace.
    ///
    /// Precedence: [`Closed`](HostError::Closed), then
    /// [`TimeRegression`](HostError::TimeRegression) (nothing changes), then
    /// the recorded `now_ms` and the sweep, then
    /// [`UnknownPeer`](HostError::UnknownPeer) for no live session, then
    /// [`NotResumable`](HostError::NotResumable) for a non-snapshot session or
    /// one with no stored proof. Commits by purging the peer's staged
    /// commands, discarding its delivery log exactly as `stage_snapshot`'s
    /// commit does, un-admitting a v4 session's unanswered lane-1 intents
    /// (`reset_lane1`, T155 H-3), and moving the session to the grace map
    /// with `deadline_ms = now_ms.saturating_add(POLICY_RECONNECT_GRACE_MS)`.
    /// Returns the grace deadline. Nothing else in the session changes.
    pub fn begin_grace(&mut self, peer: PeerHandle, now_ms: u64) -> Result<u64, HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        self.check_time(now_ms)?;
        self.last_now_ms = now_ms;
        self.sweep_graces(now_ms);
        if !self.sessions.contains_key(&peer) {
            return Err(HostError::UnknownPeer);
        }
        let resumable = {
            let session = self.sessions.get(&peer).expect("checked above");
            Self::resumable_kind(session) && session.proof.is_some()
        };
        if !resumable {
            return Err(HostError::NotResumable);
        }
        // Purge the peer's staged commands in place, releasing the host and
        // session ingress counters with no result and no sequence consumed.
        let mut kept = VecDeque::new();
        while let Some(staged) = self.ingress.pop_front() {
            if staged.peer == peer {
                self.ingress_bytes -= staged.bytes.len();
                if let Some(session) = self.sessions.get_mut(&peer) {
                    session.ingress_frames -= 1;
                    session.ingress_bytes -= staged.bytes.len();
                }
            } else {
                kept.push_back(staged);
            }
        }
        self.ingress = kept;
        // Discard the delivery log exactly as `stage_snapshot`'s commit does.
        {
            let session = self.sessions.get_mut(&peer).expect("checked above");
            self.egress_bytes -= session.log_bytes;
            session.log.clear();
            session.log_bytes = 0;
            session.delivered = session.next_ordinal - 1;
            reset_lane1(&mut self.egress_bytes, session);
        }
        let deadline_ms = now_ms.saturating_add(POLICY_RECONNECT_GRACE_MS);
        let session = self.sessions.remove(&peer).expect("checked above");
        self.graces.insert(
            peer,
            Grace {
                session,
                deadline_ms,
            },
        );
        Ok(deadline_ms)
    }

    /// G-5: `Some(deadline)` while `peer`'s grace is held (a past deadline
    /// included until a sweep), else `None` (`None` on a closed host).
    pub fn grace_deadline(&self, peer: PeerHandle) -> Option<u64> {
        if self.closed {
            return None;
        }
        self.graces.get(&peer).map(|grace| grace.deadline_ms)
    }

    /// G-6, G-7: decide one resume request, fencing and snapshotting on
    /// acceptance.
    ///
    /// Precedence: [`Closed`](HostError::Closed), then
    /// [`TimeRegression`](HostError::TimeRegression) (nothing changes), then
    /// the recorded `now_ms` and the sweep; every later refusal is
    /// `Ok(ResumeAnswer::Rejected(..))` with `request.epoch` and no state
    /// change but the recorded time and the sweep. In order: no live or
    /// graced session with `request.epoch` is `Denied`; no stored proof or a
    /// proof mismatch is `Denied`; `fence.check_request(request)` failing is
    /// `Denied`; planning the resume snapshot reading only is `Busy` on
    /// `QueueFull`, `Denied` on `CounterExhausted` and `Err` on `Invariant`;
    /// `fence.resolve` failing after a passed check is
    /// `Invariant("resume resolve after check")`. Commit (G-7) returns
    /// `Accepted`.
    pub fn resume_peer(
        &mut self,
        request: &ResumeRequest,
        now_ms: u64,
    ) -> Result<ResumeAnswer, HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        self.check_time(now_ms)?;
        self.last_now_ms = now_ms;
        self.sweep_graces(now_ms);
        let denied = |epoch: [u8; 16]| {
            Ok(ResumeAnswer::Rejected(ResumeRejected {
                epoch,
                reason: ResumeRejection::Denied,
            }))
        };
        // (4) Find the session by epoch, live or graced.
        let live = self
            .sessions
            .iter()
            .find(|(_, session)| session.epoch == request.epoch)
            .map(|(handle, _)| *handle);
        let graced = if live.is_none() {
            self.graces
                .iter()
                .find(|(_, grace)| grace.session.epoch == request.epoch)
                .map(|(handle, _)| *handle)
        } else {
            None
        };
        let (peer, is_graced) = match (live, graced) {
            (Some(peer), _) => (peer, false),
            (None, Some(peer)) => (peer, true),
            (None, None) => return denied(request.epoch),
        };
        // (5) Proof.
        let proof_ok = if is_graced {
            self.graces
                .get(&peer)
                .and_then(|grace| grace.session.proof.as_ref())
                .is_some_and(|stored| request.proof.ct_eq(stored.as_bytes()))
        } else {
            self.sessions
                .get(&peer)
                .and_then(|session| session.proof.as_ref())
                .is_some_and(|stored| request.proof.ct_eq(stored.as_bytes()))
        };
        if !proof_ok {
            return denied(request.epoch);
        }
        // (6) Fence check.
        let check = if is_graced {
            self.graces
                .get(&peer)
                .expect("found above")
                .session
                .fence
                .check_request(request)
        } else {
            self.sessions
                .get(&peer)
                .expect("found above")
                .fence
                .check_request(request)
        };
        if check.is_err() {
            return denied(request.epoch);
        }
        // (7) Plan the resume snapshot, reading only.
        let snapshot_v3 = if is_graced {
            self.graces
                .get(&peer)
                .expect("found above")
                .session
                .v3
                .is_some()
        } else {
            self.sessions.get(&peer).expect("found above").v3.is_some()
        };
        if snapshot_v3 {
            let stage = {
                let (session, grants) = if is_graced {
                    let grace = self.graces.get(&peer).expect("found above");
                    (&grace.session, grace.session.grants.clone())
                } else {
                    let session = self.sessions.get(&peer).expect("found above");
                    (session, session.grants.clone())
                };
                self.plan_stage(session, &grants, SnapshotCause::Resume)
            };
            let stage = match stage {
                Ok(stage) => stage,
                Err(HostError::QueueFull) => {
                    return Ok(ResumeAnswer::Rejected(ResumeRejected {
                        epoch: request.epoch,
                        reason: ResumeRejection::Busy,
                    }));
                }
                Err(HostError::CounterExhausted) => return denied(request.epoch),
                Err(error) => return Err(error),
            };
            let _ = stage;
        } else {
            match self.plan_resume_snapshot(peer, is_graced) {
                Ok(()) => {}
                Err(HostError::QueueFull) => {
                    return Ok(ResumeAnswer::Rejected(ResumeRejected {
                        epoch: request.epoch,
                        reason: ResumeRejection::Busy,
                    }));
                }
                Err(HostError::CounterExhausted) => return denied(request.epoch),
                Err(error) => return Err(error),
            }
        }
        // The retained ledger's per-lane progress: lane 0 finalized through
        // the last new sequence.
        let finalized_through = if is_graced {
            self.graces
                .get(&peer)
                .expect("found above")
                .session
                .next_new_seq
                .saturating_sub(1)
        } else {
            self.sessions
                .get(&peer)
                .expect("found above")
                .next_new_seq
                .saturating_sub(1)
        };
        let progress = vec![LaneProgress {
            lane: LANE_COMBAT,
            finalized_through,
        }];
        // (8) Resolve.
        let granted = {
            let fence = if is_graced {
                &mut self
                    .graces
                    .get_mut(&peer)
                    .expect("found above")
                    .session
                    .fence
            } else {
                &mut self.sessions.get_mut(&peer).expect("found above").fence
            };
            match fence.resolve(
                request,
                &ResumeDecision::Accept {
                    progress: progress.clone(),
                },
            ) {
                Ok(ResumeResult::Accepted(accepted)) => accepted.granted,
                Ok(ResumeResult::Rejected(_)) => {
                    return Err(HostError::Invariant("resume resolve after check"));
                }
                Err(_) => {
                    return Err(HostError::Invariant("resume resolve after check"));
                }
            }
        };
        // (9) Commit (G-7).
        if is_graced {
            let grace = self.graces.remove(&peer).expect("found above");
            self.sessions.insert(peer, grace.session);
        }
        // H-4: a live or a graced session alike holds no lane-1 slot, receipt
        // or sample after `Accepted`; the client resends its pending intents.
        reset_lane1(
            &mut self.egress_bytes,
            self.sessions.get_mut(&peer).expect("live above"),
        );
        let epoch = self.sessions.get(&peer).expect("live above").epoch;
        if snapshot_v3 {
            let stage = {
                let session = self.sessions.get(&peer).expect("live above");
                let grants = session.grants.clone();
                self.plan_stage(session, &grants, SnapshotCause::Resume)
                    .map_err(|_| HostError::Invariant("resume resolve after check"))?
            };
            let session = self.sessions.get_mut(&peer).expect("live above");
            commit_v3_stage(
                &mut self.egress_bytes,
                &self.egress_caps,
                session,
                stage,
                None,
            );
        } else {
            self.commit_resume_snapshot(peer)?;
        }
        Ok(ResumeAnswer::Accepted {
            peer,
            accepted: ResumeAccepted {
                epoch,
                granted,
                progress,
            },
        })
    }

    /// G-1 (H2): check one frame's connection fence before routing it.
    ///
    /// Precedence: [`Closed`](HostError::Closed), then
    /// [`UnknownPeer`](HostError::UnknownPeer) for no live session (a graced
    /// handle included), then [`SessionFenced`](HostError::SessionFenced)
    /// when the tag is not the session's current fence. `Ok(())` confirms
    /// the tag.
    pub fn check_frame(&mut self, peer: PeerHandle, tag: ConnectionFence) -> Result<(), HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        let session = self.sessions.get_mut(&peer).ok_or(HostError::UnknownPeer)?;
        session
            .fence
            .check_frame(tag)
            .map_err(|_| HostError::SessionFenced)
    }

    /// G-5: remove every grace with `deadline_ms <= now`. A removed session is
    /// gone as by `unbind_peer` (its handle and epoch retire for ever).
    pub(super) fn sweep_graces(&mut self, now_ms: u64) {
        let expired: Vec<PeerHandle> = self
            .graces
            .iter()
            .filter(|(_, grace)| grace.deadline_ms <= now_ms)
            .map(|(handle, _)| *handle)
            .collect();
        for handle in expired {
            self.graces.remove(&handle);
        }
    }

    /// Whether a session kind can ever hold a grace: a live snapshot session
    /// (`bind_snapshot_peer`, `bind_v3_peer` or `bind_v4_peer`), never a
    /// `bind_peer` session.
    fn resumable_kind(session: &Session) -> bool {
        session.snapshot
    }

    /// G-6 step 7 for a lane-0 snapshot session: `stage_snapshot` steps 1–5
    /// reading only. `Ok(())` means the commit would succeed.
    fn plan_resume_snapshot(&self, peer: PeerHandle, is_graced: bool) -> Result<(), HostError> {
        let session = if is_graced {
            &self
                .graces
                .get(&peer)
                .ok_or(HostError::UnknownPeer)?
                .session
        } else {
            self.sessions.get(&peer).ok_or(HostError::UnknownPeer)?
        };
        if session.next_transfer == u64::MAX {
            return Err(HostError::CounterExhausted);
        }
        let transfer_id = session.next_transfer;
        let epoch = session.epoch;
        let cursor = session.next_event_seq - 1;
        let cancel: Option<Vec<u8>> = match session.in_flight {
            Some(old) => {
                let message = TransferDown::Cancel {
                    epoch,
                    transfer: TransferId::new(old).expect("in-flight id is nonzero"),
                    reason: SnapshotCause::Resume.cancel_reason(),
                };
                Some(
                    codec_transfer::encode_down(&message)
                        .map_err(|_| HostError::Invariant("snapshot transfer failed to encode"))?,
                )
            }
            None => None,
        };
        let view = PeerView {
            grants: &session.grants,
            map: &session.map,
        };
        let body = view.snapshot_body(self.history.world());
        let frames = codec_transfer::plan_transfer(
            epoch,
            TransferId::new(transfer_id).expect("nonzero by the step-1 check"),
            self.server_tick(),
            cursor,
            SNAPSHOT_SEGMENTS_PER_CHUNK,
            &body,
        )
        .map_err(|_| HostError::Invariant("snapshot transfer failed to encode"))?;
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
        Ok(())
    }

    /// G-7 for a lane-0 snapshot session: `stage_snapshot`'s step 6 for the
    /// current grants, map and `next_net` with cause `Resume`.
    fn commit_resume_snapshot(&mut self, peer: PeerHandle) -> Result<(), HostError> {
        let (transfer_id, cancel, frames) = {
            let session = self.sessions.get(&peer).ok_or(HostError::UnknownPeer)?;
            if session.next_transfer == u64::MAX {
                return Err(HostError::Invariant("resume resolve after check"));
            }
            let transfer_id = session.next_transfer;
            let epoch = session.epoch;
            let cursor = session.next_event_seq - 1;
            let cancel: Option<Vec<u8>> =
                match session.in_flight {
                    Some(old) => {
                        let message = TransferDown::Cancel {
                            epoch,
                            transfer: TransferId::new(old).expect("in-flight id is nonzero"),
                            reason: SnapshotCause::Resume.cancel_reason(),
                        };
                        Some(codec_transfer::encode_down(&message).map_err(|_| {
                            HostError::Invariant("snapshot transfer failed to encode")
                        })?)
                    }
                    None => None,
                };
            let view = PeerView {
                grants: &session.grants,
                map: &session.map,
            };
            let body = view.snapshot_body(self.history.world());
            let frames = codec_transfer::plan_transfer(
                epoch,
                TransferId::new(transfer_id).expect("nonzero by the step-1 check"),
                self.server_tick(),
                cursor,
                SNAPSHOT_SEGMENTS_PER_CHUNK,
                &body,
            )
            .map_err(|_| HostError::Invariant("snapshot transfer failed to encode"))?;
            (transfer_id, cancel, frames)
        };
        let session = self.sessions.get_mut(&peer).expect("checked above");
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
}
