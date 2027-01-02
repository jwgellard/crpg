//! Peer bindings, session setup, grants and control (F0d-2: moved out of `host.rs`, text unchanged).

use std::collections::{BTreeMap, VecDeque};

use crpg_core::EntityId;
use crpg_net::positions_v4::PositionView;
use crpg_net::protocol;
use crpg_net::protocol_v3::PauseRights;
use crpg_net::protocol_v4::SessionEpoch;
use crpg_net::resume::SessionFence;
use crpg_net::sim::TokenBucket;

use crate::host_v3::V3Session;
use crate::host_v4::{MoveLane, V4State};

use super::frames::{commit_v3_stage, push_frames};
use super::grants::{
    is_narrowing, normalize_control, normalize_fact_grants, normalize_grants, plan_map,
};
use super::peer_view::{widening_ops, PeerView};
use super::{
    ControlGrant, DisclosureGrants, FactGrants, GrantUpdate, Host, HostError, PeerHandle, Session,
    SnapshotCause, MAX_GRANT_IDENTITIES, MAX_PEERS,
};

impl Host {
    // -- bindings -----------------------------------------------------------

    /// Binds one already-authenticated peer with its control and disclosure
    /// facts, staging its first permitted state from delivery seq 1.
    pub fn bind_peer(
        &mut self,
        control: ControlGrant,
        grants: DisclosureGrants,
        now_ms: u64,
    ) -> Result<PeerHandle, HostError> {
        self.bind(control, grants, now_ms, false)
    }

    /// As [`bind_peer`](Self::bind_peer) (same precedence, errors and first
    /// delivery), but the session is a snapshot session (S§6.1): its delivery
    /// channel also carries the `0x81` transfer subprotocol in one total order
    /// with lane-0 frames.
    pub fn bind_snapshot_peer(
        &mut self,
        control: ControlGrant,
        grants: DisclosureGrants,
        now_ms: u64,
    ) -> Result<PeerHandle, HostError> {
        self.bind(control, grants, now_ms, true)
    }

    fn bind(
        &mut self,
        control: ControlGrant,
        grants: DisclosureGrants,
        now_ms: u64,
        snapshot: bool,
    ) -> Result<PeerHandle, HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        self.require_attached()?;
        self.check_time(now_ms)?;
        let control = normalize_control(control)?;
        let grants = normalize_grants(grants)?;
        self.sweep_graces(now_ms);
        if self.sessions.len() + self.graces.len() >= MAX_PEERS {
            return Err(HostError::ServerBusy);
        }
        if self.next_handle == u64::MAX {
            return Err(HostError::CounterExhausted);
        }
        let handle = PeerHandle(self.next_handle);
        let epoch = self.session_epoch(handle);
        let (map, next_net) = plan_map(&BTreeMap::new(), 1, &grants, self.held().world())?;
        let mut session = self.blank_session(epoch, control, grants, snapshot);
        session.install_map(map, next_net);
        let frames = self.state_frames(&session)?;
        if !self.room(&session, &frames) {
            return Err(HostError::QueueFull);
        }
        push_frames(&mut self.egress_bytes, &mut session, frames)?;
        self.sessions.insert(handle, session);
        self.next_handle += 1;
        self.last_now_ms = now_ms;
        Ok(handle)
    }

    /// The epoch of `handle`: `incarnation` LE bytes then handle LE bytes.
    fn session_epoch(&self, handle: PeerHandle) -> [u8; 16] {
        let mut epoch = [0u8; 16];
        epoch[..8].copy_from_slice(&self.config.incarnation.to_le_bytes());
        epoch[8..].copy_from_slice(&handle.0.to_le_bytes());
        epoch
    }

    /// A session with nothing mapped, nothing logged and full rate budgets.
    fn blank_session(
        &self,
        epoch: [u8; 16],
        control: Vec<EntityId>,
        grants: DisclosureGrants,
        snapshot: bool,
    ) -> Session {
        Session {
            epoch,
            fence: SessionFence::new(epoch),
            proof: None,
            control,
            grants,
            map: BTreeMap::new(),
            reverse: BTreeMap::new(),
            next_net: 1,
            next_new_seq: protocol::SEQ_FIRST,
            cache: VecDeque::new(),
            cache_bytes: 0,
            intent_frames: TokenBucket::new(
                u64::from(self.rates.burst_frames),
                u64::from(self.rates.frames_per_sec),
            ),
            intent_bytes: TokenBucket::new(
                u64::from(self.rates.burst_bytes),
                u64::from(self.rates.bytes_per_sec),
            ),
            fail_frames: TokenBucket::new(
                u64::from(self.rates.burst_fail),
                u64::from(self.rates.fail_per_sec),
            ),
            fail_bytes: TokenBucket::new(
                u64::from(self.rates.burst_fail_bytes),
                u64::from(self.rates.fail_bytes_per_sec),
            ),
            ingress_frames: 0,
            ingress_bytes: 0,
            log: VecDeque::new(),
            log_bytes: 0,
            next_event_seq: 1,
            delivered: 0,
            generation: 0,
            resync_pending: false,
            snapshot,
            next_ordinal: 1,
            next_transfer: 1,
            in_flight: None,
            v3: None,
        }
    }

    /// Binds a protocol v3 session (T141c, C-1): always a snapshot session,
    /// whatever `HostConfig.protocol` says, with its first delivery a `0x82`
    /// transfer 1 at cursor 0 followed by one `[Clock, HostFacts]` delta.
    ///
    /// Precedence: [`Closed`](HostError::Closed),
    /// [`TimeRegression`](HostError::TimeRegression),
    /// [`InvalidControl`](HostError::InvalidControl), then
    /// [`InvalidGrants`](HostError::InvalidGrants) (the disclosure grants,
    /// then the fact grants), [`ServerBusy`](HostError::ServerBusy) and
    /// [`CounterExhausted`](HostError::CounterExhausted). It never returns
    /// [`QueueFull`](HostError::QueueFull): the staged plan waits in a paced
    /// outbox instead of needing egress room.
    pub fn bind_v3_peer(
        &mut self,
        control: ControlGrant,
        grants: DisclosureGrants,
        facts: FactGrants,
        rights: PauseRights,
        now_ms: u64,
    ) -> Result<PeerHandle, HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        self.require_attached()?;
        self.check_time(now_ms)?;
        let control = normalize_control(control)?;
        let grants = normalize_grants(grants)?;
        let facts = normalize_fact_grants(facts)?;
        self.sweep_graces(now_ms);
        if self.sessions.len() + self.graces.len() >= MAX_PEERS {
            return Err(HostError::ServerBusy);
        }
        if self.next_handle == u64::MAX {
            return Err(HostError::CounterExhausted);
        }
        let handle = PeerHandle(self.next_handle);
        let epoch = self.session_epoch(handle);
        let mut session = self.blank_session(epoch, control, grants, true);
        session.v3 = Some(Box::new(V3Session::new(epoch, facts, rights)));
        let stage = self.plan_stage(&session, &session.grants, SnapshotCause::Resync)?;
        commit_v3_stage(
            &mut self.egress_bytes,
            &self.egress_caps,
            &mut session,
            stage,
            None,
        );
        self.sessions.insert(handle, session);
        self.next_handle += 1;
        self.last_now_ms = now_ms;
        Ok(handle)
    }

    /// Binds a protocol v4 session (T037b B-1): [`bind_v3_peer`](Self::bind_v3_peer)
    /// with lane-0 version 4 (the v4 codec) and lane 1, plus the session's
    /// position state. The same precedence and errors; its first delivery is
    /// the `0x82` transfer followed by the anchoring page.
    pub fn bind_v4_peer(
        &mut self,
        control: ControlGrant,
        grants: DisclosureGrants,
        facts: FactGrants,
        rights: PauseRights,
        now_ms: u64,
    ) -> Result<PeerHandle, HostError> {
        self.bind_movement_peer(control, grants, facts, rights, now_ms, false)
    }

    /// Binds a protocol v5 session (T204r2 V-1): a v4 session (lane 1,
    /// positions, the `0x82` first delivery) whose lane-0 frames are v5's, so
    /// it can send an operation and is answered with an `OperationResult`.
    /// [`bind_v4_peer`](Self::bind_v4_peer)'s arguments, precedence and errors.
    pub fn bind_v5_peer(
        &mut self,
        control: ControlGrant,
        grants: DisclosureGrants,
        facts: FactGrants,
        rights: PauseRights,
        now_ms: u64,
    ) -> Result<PeerHandle, HostError> {
        self.bind_movement_peer(control, grants, facts, rights, now_ms, true)
    }

    /// The one binding of a v4 or v5 session.
    fn bind_movement_peer(
        &mut self,
        control: ControlGrant,
        grants: DisclosureGrants,
        facts: FactGrants,
        rights: PauseRights,
        now_ms: u64,
        v5: bool,
    ) -> Result<PeerHandle, HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        self.require_attached()?;
        self.check_time(now_ms)?;
        let control = normalize_control(control)?;
        let grants = normalize_grants(grants)?;
        let facts = normalize_fact_grants(facts)?;
        self.sweep_graces(now_ms);
        if self.sessions.len() + self.graces.len() >= MAX_PEERS {
            return Err(HostError::ServerBusy);
        }
        if self.next_handle == u64::MAX {
            return Err(HostError::CounterExhausted);
        }
        let handle = PeerHandle(self.next_handle);
        let epoch = self.session_epoch(handle);
        let mut session = self.blank_session(epoch, control, grants, true);
        let mut v3 = V3Session::new(epoch, facts, rights);
        v3.v5 = v5;
        v3.v4 = Some(Box::new(V4State {
            positions: PositionView::new(SessionEpoch(epoch)),
            withheld: Vec::new(),
            samples: VecDeque::new(),
            lane: MoveLane::new(),
        }));
        session.v3 = Some(Box::new(v3));
        let stage = self.plan_stage(&session, &session.grants, SnapshotCause::Resync)?;
        commit_v3_stage(
            &mut self.egress_bytes,
            &self.egress_caps,
            &mut session,
            stage,
            None,
        );
        self.sessions.insert(handle, session);
        self.next_handle += 1;
        self.last_now_ms = now_ms;
        Ok(handle)
    }

    /// Replaces the entities whose position `peer` is not told (T037b B-8).
    ///
    /// Precedence: [`Closed`](HostError::Closed),
    /// [`UnknownPeer`](HostError::UnknownPeer),
    /// [`NotV4Peer`](HostError::NotV4Peer), then
    /// [`InvalidGrants`](HostError::InvalidGrants) for more than
    /// [`MAX_GRANT_IDENTITIES`] entries or a duplicate; the list is stored
    /// sorted and published to that session alone. An unchanged list publishes
    /// a page with no ops (no frame).
    pub fn set_position_withheld(
        &mut self,
        peer: PeerHandle,
        entities: Vec<EntityId>,
    ) -> Result<(), HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        let session = self.sessions.get(&peer).ok_or(HostError::UnknownPeer)?;
        if !session
            .v3
            .as_ref()
            .is_some_and(|session| session.v4.is_some())
        {
            return Err(HostError::NotV4Peer);
        }
        let mut entities = entities;
        if entities.len() > MAX_GRANT_IDENTITIES {
            return Err(HostError::InvalidGrants);
        }
        entities.sort();
        if entities.windows(2).any(|pair| pair[0] == pair[1]) {
            return Err(HostError::InvalidGrants);
        }
        let Some(blob) = self
            .sessions
            .get_mut(&peer)
            .and_then(|session| session.v3.as_mut())
            .and_then(|session| session.v4.as_mut())
        else {
            return Err(HostError::NotV4Peer);
        };
        blob.withheld = entities;
        self.publish_v3(Some(peer), &[]);
        Ok(())
    }

    /// The wire version byte of `peer`'s session: `1` to `5`. Not
    /// checked against shutdown: a closed host has no sessions, so it is
    /// [`UnknownPeer`](HostError::UnknownPeer).
    pub fn session_wire(&self, peer: PeerHandle) -> Result<u8, HostError> {
        let session = self.sessions.get(&peer).ok_or(HostError::UnknownPeer)?;
        Ok(if session.v3.as_ref().is_some_and(|v3| v3.v5) {
            5
        } else if session.v3.as_ref().is_some_and(|v3| v3.v4.is_some()) {
            4
        } else if session.v3.is_some() {
            3
        } else {
            self.config.protocol.as_u8()
        })
    }

    /// Replaces a v3 session's fact grants (C-4) and publishes the change to
    /// that session alone (D-11). Precedence: [`Closed`](HostError::Closed),
    /// [`UnknownPeer`](HostError::UnknownPeer),
    /// [`NotV3Peer`](HostError::NotV3Peer), then
    /// [`InvalidGrants`](HostError::InvalidGrants).
    pub fn set_fact_grants(
        &mut self,
        peer: PeerHandle,
        facts: FactGrants,
    ) -> Result<(), HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        let session = self.sessions.get_mut(&peer).ok_or(HostError::UnknownPeer)?;
        let v3 = session.v3.as_mut().ok_or(HostError::NotV3Peer)?;
        v3.fact_grants = normalize_fact_grants(facts)?;
        self.publish_v3(Some(peer), &[]);
        Ok(())
    }

    /// Replaces a v3 session's own pause rights (C-4) and publishes them to
    /// that session alone (D-11); same precedence as
    /// [`set_fact_grants`](Self::set_fact_grants) minus the grant check.
    pub fn set_pause_rights(
        &mut self,
        peer: PeerHandle,
        rights: PauseRights,
    ) -> Result<(), HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        let session = self.sessions.get_mut(&peer).ok_or(HostError::UnknownPeer)?;
        session.v3.as_mut().ok_or(HostError::NotV3Peer)?.rights = rights;
        self.publish_v3(Some(peer), &[]);
        Ok(())
    }

    /// A v3 session's own pause rights. Not checked against shutdown (a
    /// closed host has no sessions): [`UnknownPeer`](HostError::UnknownPeer),
    /// then [`NotV3Peer`](HostError::NotV3Peer).
    pub fn pause_rights(&self, peer: PeerHandle) -> Result<PauseRights, HostError> {
        let session = self.sessions.get(&peer).ok_or(HostError::UnknownPeer)?;
        Ok(session.v3.as_ref().ok_or(HostError::NotV3Peer)?.rights)
    }

    /// Closes one binding (its handle and epoch retire forever) and discards
    /// its delivery log, cache, and map. Commands it already staged are
    /// refused as `SessionExpired` by the next pump, never executed. Unknown
    /// handles are a no-op. On a graced handle it drops the grace (G-12).
    pub fn unbind_peer(&mut self, peer: PeerHandle) {
        // A graced session holds no egress (its log was released when the
        // grace started), so dropping it changes no ledger.
        self.graces.remove(&peer);
        self.fence(peer);
    }

    pub(super) fn fence(&mut self, peer: PeerHandle) {
        if let Some(session) = self.sessions.remove(&peer) {
            // A fence releases the session's lane-1 egress with it (C-7).
            let (_, lane1_bytes) = session.lane1_egress();
            self.egress_bytes -= session.log_bytes + lane1_bytes;
        }
    }

    /// Replaces a peer's disclosure grants.
    ///
    /// Narrowing (removing an entity, clearing any flag, removing an
    /// ability/encounter, clearing a global) discards the unacknowledged
    /// delivery log, restarts delivery at seq 1 with a fresh filtered state,
    /// and returns [`GrantUpdate::RebindRequired`]; if that state has no
    /// room it returns [`HostError::QueueFull`] with the new grants installed
    /// and the reset pending (staged by a later
    /// [`take_delivery`](Self::take_delivery)). Purely widening changes stage
    /// the newly permitted state and return [`GrantUpdate::Unchanged`]; with
    /// no room they fail with `QueueFull` and change nothing.
    ///
    /// Narrowing a *snapshot* session instead follows S§8: the unacknowledged
    /// entries are discarded and a snapshot transfer is staged under the new
    /// grants and map, returning [`GrantUpdate::SnapshotStaged`] with no reset
    /// of `event_seq`, ordinals or the transfer ledger (an S§7 failure changes
    /// nothing, grants included).
    pub fn set_grants(
        &mut self,
        peer: PeerHandle,
        grants: DisclosureGrants,
    ) -> Result<GrantUpdate, HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        if self
            .sessions
            .get(&peer)
            .ok_or(HostError::UnknownPeer)?
            .v3
            .is_some()
        {
            return self.set_v3_grants(peer, grants);
        }
        let (grants, map, next_net, narrowing, snapshot) = {
            let session = self.sessions.get(&peer).ok_or(HostError::UnknownPeer)?;
            let grants = normalize_grants(grants)?;
            let (map, next_net) =
                plan_map(&session.map, session.next_net, &grants, self.held().world())?;
            let narrowing = is_narrowing(&session.grants, &grants);
            let snapshot = session.snapshot;
            (grants, map, next_net, narrowing, snapshot)
        };
        if narrowing {
            if snapshot {
                self.stage_snapshot(peer, grants, map, next_net, SnapshotCause::Narrowed)?;
                return Ok(GrantUpdate::SnapshotStaged);
            }
            let session = self.sessions.get_mut(&peer).expect("checked above");
            session.grants = grants;
            session.install_map(map, next_net);
            self.egress_bytes -= session.log_bytes;
            session.log.clear();
            session.log_bytes = 0;
            session.generation += 1;
            session.next_event_seq = 1;
            session.next_ordinal = 1;
            session.delivered = 0;
            session.resync_pending = true;
            self.try_resync(peer)?;
            return Ok(GrantUpdate::RebindRequired);
        }
        let session = self.sessions.get(&peer).expect("checked above");
        let ops = if session.resync_pending {
            Vec::new()
        } else {
            let old = session.view();
            let new = PeerView {
                grants: &grants,
                map: &map,
            };
            widening_ops(self.held().world(), &old, &new)
        };
        let frames = self.chunk_frames(session, &ops)?;
        if !self.room(session, &frames) {
            return Err(HostError::QueueFull);
        }
        let session = self.sessions.get_mut(&peer).expect("checked above");
        session.grants = grants;
        session.install_map(map, next_net);
        push_frames(&mut self.egress_bytes, session, frames)?;
        Ok(GrantUpdate::Unchanged)
    }

    /// [`set_grants`](Self::set_grants) on a v3 session (C-8): the same
    /// precedence, minus the v2 id map, which a v3 session does not keep. A
    /// narrowing stages a fresh `0x82` snapshot (`Aborted`) under the new
    /// grants and changes nothing if the staging fails; anything else stores
    /// the grants, publishes the widening to that session (D-11) and returns
    /// `Unchanged`.
    fn set_v3_grants(
        &mut self,
        peer: PeerHandle,
        grants: DisclosureGrants,
    ) -> Result<GrantUpdate, HostError> {
        let grants = normalize_grants(grants)?;
        let session = self.sessions.get(&peer).ok_or(HostError::UnknownPeer)?;
        if !is_narrowing(&session.grants, &grants) {
            self.sessions.get_mut(&peer).expect("checked above").grants = grants;
            self.publish_v3(Some(peer), &[]);
            return Ok(GrantUpdate::Unchanged);
        }
        let stage = self.plan_stage(session, &grants, SnapshotCause::Narrowed)?;
        let session = self.sessions.get_mut(&peer).expect("checked above");
        commit_v3_stage(
            &mut self.egress_bytes,
            &self.egress_caps,
            session,
            stage,
            Some(grants),
        );
        Ok(GrantUpdate::SnapshotStaged)
    }

    /// Replaces a peer's control grant; affects future admission only and
    /// never resynchronizes delivery.
    pub fn set_control(
        &mut self,
        peer: PeerHandle,
        control: ControlGrant,
    ) -> Result<(), HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        if !self.sessions.contains_key(&peer) {
            return Err(HostError::UnknownPeer);
        }
        let control = normalize_control(control)?;
        self.sessions.get_mut(&peer).expect("checked above").control = control;
        // The `order` fact follows control (Reading 9): a v3 session is told.
        self.publish_v3(Some(peer), &[]);
        Ok(())
    }
}
