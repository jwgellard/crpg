//! Delivery log, ordinals, transfer state and samples (F0d-2: moved out of `host.rs`, text unchanged).

use super::frames::pace_session;
use super::{DeliveryEntry, DeliveryKind, Host, HostError, PeerHandle, TransferState};

impl Host {
    // -- delivery ------------------------------------------------------------

    /// Every unacknowledged frame for `peer`, in delivery (ordinal) order;
    /// repeated calls return the same bytes until acknowledged. A snapshot
    /// session's log carries transfer frames in the same total order as its
    /// deltas. Stages a pending resync first ([`HostError::QueueFull`] when
    /// it still has no room). Callers that must route the two kinds apart use
    /// [`take_delivery_entries`](Self::take_delivery_entries).
    pub fn take_delivery(&mut self, peer: PeerHandle) -> Result<Vec<Vec<u8>>, HostError> {
        self.try_resync(peer)?;
        self.pace(peer);
        let session = self.sessions.get(&peer).ok_or(HostError::UnknownPeer)?;
        Ok(session
            .log
            .iter()
            .map(|frame| frame.bytes.clone())
            .collect())
    }

    /// As [`take_delivery`](Self::take_delivery), with each entry's ordinal
    /// and kind so an adapter picks a channel without reading frame bytes
    /// (T024 S§4).
    pub fn take_delivery_entries(
        &mut self,
        peer: PeerHandle,
    ) -> Result<Vec<DeliveryEntry>, HostError> {
        self.try_resync(peer)?;
        self.pace(peer);
        let session = self.sessions.get(&peer).ok_or(HostError::UnknownPeer)?;
        Ok(session
            .log
            .iter()
            .map(|frame| DeliveryEntry {
                ordinal: frame.ordinal,
                kind: if frame.event_seq.is_some() {
                    DeliveryKind::Delta
                } else {
                    DeliveryKind::Transfer
                },
                bytes: frame.bytes.clone(),
            })
            .collect())
    }

    /// Retires delivery entries through the delivery **ordinal** `through`.
    /// At or below the watermark is an idempotent no-op; past the last issued
    /// ordinal is [`HostError::FutureDeliveryCursor`]. In a `bind_peer`
    /// session every ordinal equals its entry's `event_seq`, so nothing
    /// changes there.
    pub fn acknowledge_delivery(
        &mut self,
        peer: PeerHandle,
        through: u64,
    ) -> Result<(), HostError> {
        let session = self.sessions.get_mut(&peer).ok_or(HostError::UnknownPeer)?;
        let last = session.next_ordinal - 1;
        if through > last {
            return Err(HostError::FutureDeliveryCursor {
                requested: through,
                last,
            });
        }
        if through <= session.delivered {
            return Ok(());
        }
        while session
            .log
            .front()
            .is_some_and(|frame| frame.ordinal <= through)
        {
            let frame = session.log.pop_front().expect("checked front");
            session.log_bytes -= frame.bytes.len();
            self.egress_bytes -= frame.bytes.len();
        }
        session.delivered = through;
        // The freed room lets a v3 session's outbox move on (C-7).
        pace_session(&mut self.egress_bytes, &self.egress_caps, session);
        Ok(())
    }

    /// The snapshot session's transfer ledger, or `Ok(None)` for a
    /// `bind_peer` session; `Err(UnknownPeer)` if unbound.
    pub fn transfer_state(&self, peer: PeerHandle) -> Result<Option<TransferState>, HostError> {
        let session = self.sessions.get(&peer).ok_or(HostError::UnknownPeer)?;
        if !session.snapshot {
            return Ok(None);
        }
        Ok(Some(TransferState {
            next_transfer: session.next_transfer,
            in_flight: session.in_flight,
        }))
    }

    // -- samples (T037c) -----------------------------------------------------

    /// The sample datagrams of the last committed tick not yet taken (C-6).
    ///
    /// Precedence: [`UnknownPeer`](HostError::UnknownPeer), then
    /// [`NotV4Peer`](HostError::NotV4Peer); taking them empties the queue and
    /// frees its egress. A closed host has no sessions, so it is
    /// `UnknownPeer`.
    pub fn take_samples(&mut self, peer: PeerHandle) -> Result<Vec<Vec<u8>>, HostError> {
        let session = self.sessions.get(&peer).ok_or(HostError::UnknownPeer)?;
        if !session.v3.as_ref().is_some_and(|v3| v3.v4.is_some()) {
            return Err(HostError::NotV4Peer);
        }
        let session = self.sessions.get_mut(&peer).expect("checked above");
        let v4 = session
            .v3
            .as_mut()
            .and_then(|v3| v3.v4.as_mut())
            .expect("checked above");
        let taken: Vec<Vec<u8>> = v4.samples.drain(..).collect();
        let bytes: usize = taken.iter().map(Vec::len).sum();
        self.egress_bytes -= bytes;
        Ok(taken)
    }
}
