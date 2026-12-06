//! The protocol v4 authority half (T151b): the encounter's area bounds, the
//! NPC driver as the run loop's AI hook, and the between-cycles options read.
//!
//! A v4 session's server runs on `crpg_server::run`'s `HostLoop` over
//! `LocalHost`, driven by `crpg_server::runner`; nothing here ticks, pumps or
//! drives lane 1. The NPC acts only through [`NpcHook`], and legal options
//! are read between cycles without blocking the frame (Reading 19).

use std::collections::{BTreeMap, BTreeSet};

use crpg_ai::{SideId, Sides};
use crpg_core::{EntityId, Fx16_16, Ulid};
use crpg_data::{Document, LoadedCampaign};
use crpg_net::codec_v2::encode_intent;
use crpg_net::protocol::{IntentFrame, NetId, LANE_COMBAT, SEQ_FIRST};
use crpg_server::host::{Host, HostError, IngestDisposition, PeerHandle, MVP_AI_BUDGET};
use crpg_server::run::{AiHook, HostLoop, LocalHost};

use super::super::client::Offered;
use super::super::errors::{BridgeCode, Fault};
use super::{choose_npc, NpcPacer, SpecParts};

/// The bounds of the area owning `participants[0]`'s placement (Reading 4).
///
/// Missing placement or area is `25` `"encounter area missing"`.
pub(crate) fn encounter_bounds(
    loaded: &LoadedCampaign,
    parts: &SpecParts<'_>,
    participants: &[Ulid],
) -> Result<([Fx16_16; 3], [Fx16_16; 3]), Fault> {
    let missing = || Fault {
        code: BridgeCode::StartFailed,
        detail: "encounter area missing".to_string(),
    };
    let Some(first) = participants.first() else {
        return Err(missing());
    };
    let Some(placement) = parts.placements.get(first) else {
        return Err(missing());
    };
    let Some(area) = loaded
        .documents
        .values()
        .find_map(|document| match document {
            Document::Area(area) if area.id == placement.area => Some(area),
            _ => None,
        })
    else {
        return Err(missing());
    };
    Ok((area.bounds.min, area.bounds.max))
}

/// Today's NPC driver as the run loop's AI hook (Reading 20).
pub(crate) struct NpcHook {
    npc: PeerHandle,
    sides: BTreeMap<NetId, String>,
    next_seq: u64,
    pacer: NpcPacer,
}

impl NpcHook {
    /// An unarmed hook for the NPC peer and its sides table.
    pub(crate) fn new(npc: PeerHandle, sides: BTreeMap<NetId, String>) -> Self {
        Self {
            npc,
            sides,
            next_seq: SEQ_FIRST,
            pacer: NpcPacer::default(),
        }
    }

    /// One AI stage (B-B2): a closed host is reported `Closed` before any
    /// other call (a deliberate shutdown is 50, not 51); otherwise drain the
    /// NPC's delivery unread, then fire at most one staged intent through the
    /// unchanged `choose_npc` + pacer.
    pub(crate) fn run(&mut self, host: &mut Host, now_ms: u64) -> Result<(), HostError> {
        if host.is_closed() {
            return Err(HostError::Closed);
        }
        let entries = host.take_delivery_entries(self.npc)?;
        if let Some(last) = entries.last() {
            host.acknowledge_delivery(self.npc, last.ordinal)?;
        }

        let options = host.legal_intents(self.npc)?;
        let fire = self.pacer.step(now_ms, !options.is_empty(), false);
        if fire {
            if let Some(index) = choose_npc(&options, &self.sides) {
                let chosen = options[index];
                let frame = IntentFrame {
                    epoch: host.epoch(self.npc)?,
                    lane: LANE_COMBAT,
                    seq: self.next_seq,
                    observed_tick: host.server_tick(),
                    actor: chosen.actor,
                    body: chosen.body,
                };
                if let Ok(bytes) = encode_intent(&frame) {
                    match host.ingest(self.npc, &bytes, now_ms) {
                        Ok(IngestDisposition::Staged) => {
                            self.next_seq = self.next_seq.saturating_add(1);
                        }
                        Ok(IngestDisposition::Refused { .. }) => {}
                        Err(error) => return Err(error),
                    }
                }
            }
        }
        Ok(())
    }

    /// The boxed hook `LocalHost::set_ai` takes: `run` on the moved `self`.
    pub(crate) fn into_hook(mut self) -> AiHook {
        Box::new(move |host: &mut Host, now_ms: u64| self.run(host, now_ms))
    }
}

/// How long the server AI waits before each decision (D78b).
pub(crate) const AI_STEP_DELAY_MS: u64 = 600;

/// The server AI's arming and firing state (A-3).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct AiPacer {
    due: Option<u64>,
}

impl AiPacer {
    /// Advances the pacer; `true` means call `drive_ai` once now.
    ///
    /// Not the AI's turn disarms. Unarmed arms one delay ahead. Armed and due
    /// fires and disarms, so the next step arms again (one delay per act).
    pub(crate) fn step(&mut self, now_ms: u64, ai_turn: bool) -> bool {
        if !ai_turn {
            self.due = None;
            return false;
        }
        match self.due {
            None => {
                self.due = Some(now_ms.saturating_add(AI_STEP_DELAY_MS));
                false
            }
            Some(due) if now_ms >= due => {
                self.due = None;
                true
            }
            Some(_) => false,
        }
    }
}

/// Numbers the distinct side strings ascending from `SideId(0)` (A-2).
///
/// An entity listed twice is `25` `START_FAILED` with the `SidesError` text.
pub(crate) fn ai_sides(rows: &[(EntityId, String)]) -> Result<Sides, Fault> {
    let names: BTreeSet<&str> = rows.iter().map(|(_, side)| side.as_str()).collect();
    let ids: BTreeMap<&str, SideId> = names
        .into_iter()
        .enumerate()
        .map(|(index, side)| (side, SideId(index as u32)))
        .collect();
    let entries = rows
        .iter()
        .map(|(entity, side)| (*entity, ids[side.as_str()]))
        .collect();
    Sides::new(entries).map_err(|error| Fault {
        code: BridgeCode::StartFailed,
        detail: error.to_string(),
    })
}

/// Which host read gates a `ServerAiHook` (private to the module).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AiGate {
    /// The hook fires only while the NPC peer has legal options (A-4).
    TurnOnly,
    /// The hook fires while `Host::ai_due` holds for its actors (K-2).
    AnyMode,
}

/// The server's MVP AI as the run loop's AI hook (A-4).
pub(crate) struct ServerAiHook {
    npc: PeerHandle,
    sides: Sides,
    actors: Vec<EntityId>,
    pacer: AiPacer,
    gate: AiGate,
}

impl ServerAiHook {
    /// An unarmed hook for the NPC peer, the sides and the AI's actors.
    pub(crate) fn new(npc: PeerHandle, sides: Sides, actors: Vec<EntityId>) -> Self {
        Self {
            npc,
            sides,
            actors,
            pacer: AiPacer::default(),
            gate: AiGate::TurnOnly,
        }
    }

    /// The any-mode hook (K-2): the same hook gated by `Host::ai_due`.
    pub(crate) fn any_mode(npc: PeerHandle, sides: Sides, actors: Vec<EntityId>) -> Self {
        Self {
            npc,
            sides,
            actors,
            pacer: AiPacer::default(),
            gate: AiGate::AnyMode,
        }
    }

    /// One AI stage (A-4): a closed host is `Closed` before any other call;
    /// otherwise drain the NPC's delivery unread, read "the AI's turn" by the
    /// hook's gate, and when the pacer fires make one `drive_ai` call,
    /// discarding its report.
    pub(crate) fn run(&mut self, host: &mut Host, now_ms: u64) -> Result<(), HostError> {
        if host.is_closed() {
            return Err(HostError::Closed);
        }
        let entries = host.take_delivery_entries(self.npc)?;
        if let Some(last) = entries.last() {
            host.acknowledge_delivery(self.npc, last.ordinal)?;
        }
        let ai_turn = match self.gate {
            AiGate::TurnOnly => !host.legal_intents(self.npc)?.is_empty(),
            AiGate::AnyMode => host.ai_due(&self.actors),
        };
        if self.pacer.step(now_ms, ai_turn) {
            host.drive_ai(&self.sides, &self.actors, MVP_AI_BUDGET)?;
        }
        Ok(())
    }

    /// The boxed hook `LocalHost::set_ai` takes: `run` on the moved `self`.
    pub(crate) fn into_hook(mut self) -> AiHook {
        Box::new(move |host: &mut Host, now_ms: u64| self.run(host, now_ms))
    }
}

/// One between-cycles read for the client half (Reading 19).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OptionsReply {
    /// The player's legal intents, in host order.
    pub(crate) options: Vec<Offered>,
    /// The player's `LinkStats.refused`.
    pub(crate) refused: u64,
}

/// The body of the closure a v4 `poll` submits (B-B3).
pub(crate) fn read_options(
    host_loop: &mut HostLoop<LocalHost>,
    player: PeerHandle,
) -> Result<OptionsReply, HostError> {
    match host_loop.hosting().link_stats(player) {
        None => Err(HostError::UnknownPeer),
        Some(stats) => {
            let options = host_loop
                .hosting()
                .host()
                .legal_intents(player)?
                .into_iter()
                .map(|option| Offered {
                    actor: option.actor,
                    body: option.body,
                })
                .collect();
            Ok(OptionsReply {
                options,
                refused: stats.refused,
            })
        }
    }
}

/// The walk options read (F-2, T166f): `read_options`' reply, then the
/// player's `approach_intents` appended, in host order.
pub(crate) fn read_walk(
    host_loop: &mut HostLoop<LocalHost>,
    player: PeerHandle,
) -> Result<OptionsReply, HostError> {
    let mut reply = read_options(host_loop, player)?;
    let approaches = host_loop.hosting().host().approach_intents(player)?;
    reply
        .options
        .extend(approaches.into_iter().map(|option| Offered {
            actor: option.actor,
            body: option.body,
        }));
    Ok(reply)
}

/// The walk-rt options read (K-3, T166c C-1): [`read_walk`]'s reply, then the
/// player's `legal_orders` appended, then its `approach_orders` appended, each
/// as offered options, in host order.
pub(crate) fn read_orders(
    host_loop: &mut HostLoop<LocalHost>,
    player: PeerHandle,
) -> Result<OptionsReply, HostError> {
    let mut reply = read_walk(host_loop, player)?;
    let orders = host_loop.hosting().host().legal_orders(player)?;
    let approaches = host_loop.hosting().host().approach_orders(player)?;
    reply
        .options
        .extend(orders.into_iter().map(|order| Offered {
            actor: order.actor,
            body: order.body,
        }));
    reply
        .options
        .extend(approaches.into_iter().map(|order| Offered {
            actor: order.actor,
            body: order.body,
        }));
    Ok(reply)
}

#[cfg(test)]
#[path = "v4/tests/ai.rs"]
mod ai_tests;
#[cfg(test)]
#[path = "v4/tests/pages.rs"]
mod pages_tests;
#[cfg(test)]
#[path = "v4/tests/rt.rs"]
pub(crate) mod rt_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
#[path = "v4/tests/walk_approach_tb.rs"]
mod walk_approach_tb_tests;
#[cfg(test)]
#[path = "v4/tests/walk_approach.rs"]
mod walk_approach_tests;
#[cfg(test)]
#[path = "v4/tests/walk_rt.rs"]
mod walk_rt_tests;
#[cfg(test)]
#[path = "v4/tests/walk.rs"]
mod walk_tests;
