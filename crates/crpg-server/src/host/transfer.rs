//! Snapshot transfer ingest and retry-cache status (F0d-2: moved out of `host.rs`, text unchanged).

use std::collections::BTreeMap;

use crpg_core::EntityId;
use crpg_net::codec_transfer;
use crpg_net::protocol::{NetId, ReceiptStatus};
use crpg_net::protocol_transfer::{TransferId, TransferUp};
use crpg_net::protocol_v3::ReceiptStatus as ReceiptV3;
use crpg_net::transfer_v3;

use super::frames::commit_v3_stage;
use super::receipts::trusted_status;
use super::{
    DisclosureGrants, Host, HostError, PeerHandle, SnapshotCause, TransferDisposition,
    TransferRefusal,
};

impl Host {
    /// One upstream transfer frame (S§9): `Published` or `Resync`, decoded by
    /// `crpg_net::codec_transfer::decode_up`. Refusals are a disposition and
    /// change nothing but the shared intent rate tokens; an honoured `Resync`
    /// stages a fresh snapshot transfer atomically.
    pub fn ingest_transfer(
        &mut self,
        peer: PeerHandle,
        bytes: &[u8],
        now_ms: u64,
    ) -> Result<TransferDisposition, HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        self.check_time(now_ms)?;
        self.last_now_ms = now_ms;

        enum Effect {
            Reply(TransferDisposition),
            Resync {
                grants: DisclosureGrants,
                map: BTreeMap<EntityId, NetId>,
                next_net: u64,
            },
            ResyncV3,
        }

        let effect = {
            let Some(session) = self.sessions.get_mut(&peer) else {
                return Ok(TransferDisposition::Refused(TransferRefusal::Unbound));
            };
            if !session.snapshot {
                return Ok(TransferDisposition::Refused(
                    TransferRefusal::NotSnapshotPeer,
                ));
            }
            // Both budgets deduct per attempt, so neither short-circuits the
            // other (exactly `ingest`'s rule).
            let frames_ok = session.intent_frames.consume(now_ms, 1);
            let bytes_ok = session.intent_bytes.consume(now_ms, bytes.len() as u64);
            if !frames_ok || !bytes_ok {
                return Ok(TransferDisposition::Refused(TransferRefusal::RateLimited));
            }
            // A v3 session speaks `0x82` only (C-9); a `0x81` frame is
            // malformed there, as a `0x82` frame is on a v2 snapshot session.
            let decoded = if session.v3.is_some() {
                transfer_v3::decode_up(bytes)
            } else {
                codec_transfer::decode_up(bytes)
            };
            let message = match decoded {
                Ok(message) => message,
                Err(_) => {
                    return Ok(TransferDisposition::Refused(TransferRefusal::Malformed));
                }
            };
            let epoch = match &message {
                TransferUp::Published { epoch, .. } | TransferUp::Resync { epoch, .. } => *epoch,
            };
            if epoch != session.epoch {
                return Ok(TransferDisposition::Refused(TransferRefusal::WrongEpoch));
            }
            match message {
                TransferUp::Published { transfer, .. } => {
                    let t = transfer.get();
                    let issued = session.next_transfer - 1;
                    if session.in_flight == Some(t) {
                        session.in_flight = None;
                        if let Some(v3) = session.v3.as_mut() {
                            v3.throttle = None;
                        }
                        Effect::Reply(TransferDisposition::Published)
                    } else if t <= issued {
                        Effect::Reply(TransferDisposition::Stale)
                    } else {
                        Effect::Reply(TransferDisposition::Refused(
                            TransferRefusal::UnknownTransfer,
                        ))
                    }
                }
                TransferUp::Resync { after, .. } => {
                    let issued = session.next_transfer - 1;
                    let a = after.map_or(0, TransferId::get);
                    if a > issued {
                        Effect::Reply(TransferDisposition::Refused(
                            TransferRefusal::UnknownTransfer,
                        ))
                    } else if session.v3.is_some() {
                        Effect::ResyncV3
                    } else {
                        Effect::Resync {
                            grants: session.grants.clone(),
                            map: session.map.clone(),
                            next_net: session.next_net,
                        }
                    }
                }
            }
        };

        match effect {
            Effect::Reply(reply) => Ok(reply),
            Effect::Resync {
                grants,
                map,
                next_net,
            } => {
                self.stage_snapshot(peer, grants, map, next_net, SnapshotCause::Resync)?;
                Ok(TransferDisposition::Resynced)
            }
            Effect::ResyncV3 => {
                let session = self.sessions.get(&peer).ok_or(HostError::UnknownPeer)?;
                let stage = self.plan_stage(session, &session.grants, SnapshotCause::Resync)?;
                let session = self.sessions.get_mut(&peer).expect("checked above");
                commit_v3_stage(
                    &mut self.egress_bytes,
                    &self.egress_caps,
                    session,
                    stage,
                    None,
                );
                Ok(TransferDisposition::Resynced)
            }
        }
    }

    /// The retained retry-cache status for `seq`, if still cached. It keeps
    /// the frozen v1 type: a v3 code `21..=29` reads `IllegalAction` and `30`
    /// reads `NotAuthorized` (T141 Reading 17); see
    /// [`cached_status_v3`](Self::cached_status_v3) for the exact code.
    pub fn cached_status(
        &self,
        peer: PeerHandle,
        seq: u64,
    ) -> Result<Option<ReceiptStatus>, HostError> {
        let session = self.sessions.get(&peer).ok_or(HostError::UnknownPeer)?;
        Ok(session
            .cache
            .iter()
            .find(|entry| entry.seq == seq)
            .map(|entry| trusted_status(entry.status)))
    }

    /// The retained retry-cache status for `seq` with its exact v3 code, if
    /// still cached (T141d D-4). Precedence: [`UnknownPeer`](HostError::UnknownPeer),
    /// then [`NotV3Peer`](HostError::NotV3Peer) for a v1/v2 session.
    pub fn cached_status_v3(
        &self,
        peer: PeerHandle,
        seq: u64,
    ) -> Result<Option<ReceiptV3>, HostError> {
        let session = self.sessions.get(&peer).ok_or(HostError::UnknownPeer)?;
        if session.v3.is_none() {
            return Err(HostError::NotV3Peer);
        }
        Ok(session
            .cache
            .iter()
            .find(|entry| entry.seq == seq)
            .map(|entry| entry.status))
    }
}
