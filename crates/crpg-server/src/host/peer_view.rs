//! `PeerView` projection and widening ops over one peer's grants (F0d-1: moved out of `host.rs`, text unchanged).

use std::collections::{BTreeMap, BTreeSet};

use crpg_core::EntityId;
use crpg_net::projection_v2::EventCandidate;
use crpg_net::projection_v3::EventCandidate as EventCandidateV3;
use crpg_net::protocol::NetId;
use crpg_net::protocol_transfer::{HealthFact, SnapshotBody, SnapshotEntity, TurnFact};
use crpg_net::{protocol, protocol_v2};
use crpg_sim::{HistoryEvent, World};

use crate::capture::{CapturedHealth, CapturedTurn};
use crate::host_v3::net_mode;

use super::frames::{health_op, turn_op};
use super::grants::lookup;
use super::{DisclosureGrants, EntityDisclosure};

/// One peer's disclosure facts, borrowed for projection.
pub(super) struct PeerView<'a> {
    pub(super) grants: &'a DisclosureGrants,
    pub(super) map: &'a BTreeMap<EntityId, NetId>,
}

impl PeerView<'_> {
    /// The replica id when the entity is mapped and its `flag` is granted.
    fn net_if(&self, entity: EntityId, flag: impl Fn(&EntityDisclosure) -> bool) -> Option<NetId> {
        let grant = lookup(self.grants, entity)?;
        if !(grant.present && flag(grant)) {
            return None;
        }
        self.map.get(&entity).copied()
    }

    fn grant(&self, entity: EntityId) -> Option<&EntityDisclosure> {
        lookup(self.grants, entity)
    }

    /// Maps one history fact to a per-field projection candidate. Any
    /// missing field or grant is `None`/`false`. The five version 2 events
    /// and the operation event are withheld (`None`); v1–v4 sessions never
    /// carry an operation event (ADR-0039 A1.10).
    pub(super) fn candidate(&self, event: &HistoryEvent) -> Option<EventCandidate> {
        match event {
            HistoryEvent::Spawned { entity } => Some(EventCandidate::Spawned {
                entity: self.net_if(*entity, |_| true),
                disclose: self.grant(*entity).is_some_and(|g| g.present && g.spawn),
            }),
            HistoryEvent::Despawned { entity } => Some(EventCandidate::Despawned {
                entity: self.net_if(*entity, |_| true),
                disclose: self.grant(*entity).is_some_and(|g| g.present && g.despawn),
            }),
            HistoryEvent::Died { entity } => Some(EventCandidate::Died {
                entity: self.net_if(*entity, |_| true),
                disclose: self.grant(*entity).is_some_and(|g| g.present && g.died),
            }),
            HistoryEvent::ActionResolved {
                actor,
                target,
                ability,
                outcome,
                damage,
            } => {
                let both = |flag: fn(&EntityDisclosure) -> bool| {
                    self.grant(*actor).is_some_and(flag) && self.grant(*target).is_some_and(flag)
                };
                Some(EventCandidate::ActionResolved {
                    actor: self.net_if(*actor, |g| g.action_actor),
                    target: self.net_if(*target, |g| g.action_target),
                    ability: self
                        .grants
                        .abilities
                        .binary_search(ability)
                        .is_ok()
                        .then_some(*ability),
                    outcome: both(|g| g.action_outcome).then(|| outcome.clone()),
                    damage: both(|g| g.action_damage).then_some(*damage),
                })
            }
            HistoryEvent::TurnStarted { actor, round } => Some(EventCandidate::TurnStarted {
                actor: self.net_if(*actor, |g| g.turn_start),
                round: self.grants.turn_round.then_some(*round),
            }),
            HistoryEvent::EncounterEnded { encounter, round } => {
                Some(EventCandidate::EncounterEnded {
                    encounter: self
                        .grants
                        .encounters
                        .binary_search(encounter)
                        .is_ok()
                        .then_some(*encounter),
                    round: self.grants.encounter_end.then_some(*round),
                })
            }
            HistoryEvent::RoundStarted { .. }
            | HistoryEvent::ModeChanged { .. }
            | HistoryEvent::OrderEnded { .. }
            | HistoryEvent::Joined { .. }
            | HistoryEvent::Left { .. }
            | HistoryEvent::Moved { .. }
            | HistoryEvent::Operation { .. } => None,
        }
    }

    /// Maps one history fact to a v3 candidate (D-8, H-3, H-4): the six v2
    /// events as `V2`; the five v3 events from the grants, `control` (the
    /// `OrderEnded` actor) and `mode_granted` (the `ModeChanged` mode);
    /// `Moved` stays withheld (H-4).
    pub(super) fn candidate_v3(
        &self,
        control: &[EntityId],
        mode_granted: bool,
        event: &HistoryEvent,
    ) -> Option<EventCandidateV3> {
        match event {
            HistoryEvent::RoundStarted { round } => Some(EventCandidateV3::RoundStarted {
                round: self.grants.turn_round.then_some(*round),
            }),
            HistoryEvent::ModeChanged { mode, round } => Some(EventCandidateV3::ModeChanged {
                mode: mode_granted.then(|| net_mode(*mode)),
                round: self.grants.turn_round.then_some(*round),
            }),
            HistoryEvent::OrderEnded { actor } => Some(EventCandidateV3::OrderEnded {
                actor: control
                    .binary_search(actor)
                    .ok()
                    .and_then(|_| self.net_if(*actor, |_| true)),
            }),
            HistoryEvent::Joined { entity } => Some(EventCandidateV3::Joined {
                entity: self.net_if(*entity, |_| true),
                disclose: self.grant(*entity).is_some_and(|g| g.present && g.spawn),
            }),
            HistoryEvent::Left { entity } => Some(EventCandidateV3::Left {
                entity: self.net_if(*entity, |_| true),
                disclose: self.grant(*entity).is_some_and(|g| g.present && g.despawn),
            }),
            HistoryEvent::Moved { .. } => None,
            other => self.candidate(other).map(EventCandidateV3::V2),
        }
    }

    /// Permitted health of one entity, if mapped, health-granted, and a
    /// combatant.
    fn health(&self, world: &World, entity: EntityId) -> Option<CapturedHealth> {
        let net = self.net_if(entity, |g| g.health)?;
        let combatant = world.combatants().get(entity)?;
        Some(CapturedHealth {
            entity: net,
            health: combatant.health(),
            max_health: combatant.max_health(),
            dead: combatant.dead(),
        })
    }

    /// Permitted health of the involved entities, ascending `NetId`.
    pub(super) fn health_entries(
        &self,
        world: &World,
        involved: &BTreeSet<EntityId>,
    ) -> Vec<CapturedHealth> {
        let mut entries: Vec<CapturedHealth> = involved
            .iter()
            .filter_map(|entity| self.health(world, *entity))
            .collect();
        entries.sort_by_key(|entry| entry.entity);
        entries
    }

    /// Permitted turn state: `turn_state` granted and an encounter exists;
    /// an undisclosed active head reads as `None`.
    pub(super) fn turn(&self, world: &World) -> Option<CapturedTurn> {
        if !self.grants.turn_state {
            return None;
        }
        let combat = world.combat()?;
        Some(CapturedTurn {
            active: combat
                .active
                .and_then(|active| self.map.get(&active).copied()),
            round: u64::from(combat.round),
        })
    }

    /// The complete fresh filtered state: `EntityEnter` per mapped entity,
    /// then permitted `Health`, then permitted `Turn`, ascending `NetId`.
    pub(super) fn full_state_ops(&self, world: &World) -> Vec<protocol_v2::DeltaOp> {
        let mut mapped: Vec<(NetId, EntityId)> = self
            .map
            .iter()
            .map(|(entity, net)| (*net, *entity))
            .collect();
        mapped.sort();
        let mut ops = Vec::new();
        for (net, _) in &mapped {
            ops.push(protocol_v2::DeltaOp::Legacy(
                protocol::DeltaOp::EntityEnter { entity: *net },
            ));
        }
        for (_, entity) in &mapped {
            if let Some(entry) = self.health(world, *entity) {
                ops.push(health_op(&entry));
            }
        }
        if let Some(turn) = self.turn(world) {
            ops.push(turn_op(&turn));
        }
        ops
    }

    /// The S§7.1 snapshot body: one [`SnapshotEntity`] per mapped entity,
    /// ascending `NetId`, plus the permitted turn, from the same predicates
    /// as [`full_state_ops`](Self::full_state_ops). Nothing else can enter.
    pub(super) fn snapshot_body(&self, world: &World) -> SnapshotBody {
        let mut mapped: Vec<(NetId, EntityId)> = self
            .map
            .iter()
            .map(|(entity, net)| (*net, *entity))
            .collect();
        mapped.sort();
        let entities: Vec<SnapshotEntity> = mapped
            .iter()
            .map(|(net, entity)| SnapshotEntity {
                entity: *net,
                health: self.health(world, *entity).map(|entry| HealthFact {
                    health: entry.health,
                    max_health: entry.max_health,
                    dead: entry.dead,
                }),
            })
            .collect();
        let turn = self.turn(world).map(|turn| TurnFact {
            active: turn.active,
            round: turn.round,
        });
        SnapshotBody { entities, turn }
    }
}

/// The ops a purely widening grant change adds: `EntityEnter` for newly
/// mapped entities, `Health` where health became visible, `Turn` when
/// `turn_state` became granted.
pub(super) fn widening_ops(
    world: &World,
    old: &PeerView<'_>,
    new: &PeerView<'_>,
) -> Vec<protocol_v2::DeltaOp> {
    let mut entered: Vec<NetId> = new
        .map
        .iter()
        .filter(|(entity, _)| !old.map.contains_key(entity))
        .map(|(_, net)| *net)
        .collect();
    entered.sort();
    let mut ops: Vec<protocol_v2::DeltaOp> = entered
        .iter()
        .map(|net| protocol_v2::DeltaOp::Legacy(protocol::DeltaOp::EntityEnter { entity: *net }))
        .collect();
    let mut health: Vec<CapturedHealth> = new
        .map
        .keys()
        .filter(|entity| old.health(world, **entity).is_none())
        .filter_map(|entity| new.health(world, *entity))
        .collect();
    health.sort_by_key(|entry| entry.entity);
    ops.extend(health.iter().map(health_op));
    if old.turn(world).is_none() {
        if let Some(turn) = new.turn(world) {
            ops.push(turn_op(&turn));
        }
    }
    ops
}
