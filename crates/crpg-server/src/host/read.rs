//! Read-only session queries: legal options and replica ids (F0d-2: moved out of `host.rs`, text unchanged).

use crpg_core::EntityId;
use crpg_net::protocol::NetId;
use crpg_sim::{legal_actions, EncounterMode, LegalActionsError};

use crate::host_v3::key_of;

use super::grants::lookup;
use super::resolve::legal_body;
use super::{Host, HostError, LegalIntent, PeerHandle};

impl Host {
    /// Every action `peer` may currently request, in sim enumeration order
    /// and in `peer`'s replica ids (T047a, ADR-0033 §7).
    ///
    /// Empty without an active encounter, and when the active head is not
    /// this session's to control or disclose. Options are advisory and confer
    /// no authorization: execution revalidates epoch, sequence and state.
    pub fn legal_intents(&self, peer: PeerHandle) -> Result<Vec<LegalIntent>, HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        let session = self.sessions.get(&peer).ok_or(HostError::UnknownPeer)?;
        let Some(active) = self
            .history
            .world()
            .combat()
            .and_then(|combat| combat.active)
        else {
            return Ok(Vec::new());
        };
        if session.control.binary_search(&active).is_err() {
            return Ok(Vec::new());
        }
        let world = self.history.world();
        let net_of = |entity: EntityId| match &session.v3 {
            Some(v3) => v3.view.net_id(key_of(world, entity)),
            None => session.map.get(&entity).copied(),
        };
        let Some(actor_net) = net_of(active) else {
            return Ok(Vec::new());
        };
        let eligible = lookup(&session.grants, active)
            .is_some_and(|grant| grant.present && grant.action_actor);
        if !eligible {
            return Ok(Vec::new());
        }
        match legal_actions(self.history.world(), active) {
            Ok(list) => Ok(list
                .iter()
                .filter_map(|action| {
                    legal_body(&session.grants, &net_of, action).map(|body| LegalIntent {
                        actor: actor_net,
                        body,
                    })
                })
                .collect()),
            Err(LegalActionsError::Actor(_)) => Ok(Vec::new()),
            Err(LegalActionsError::TooManyOptions { .. }) => {
                Err(HostError::Invariant("legal options exceed their bound"))
            }
        }
    }

    /// Every real-time order `peer` may give now, in its replica ids (S-5).
    /// Empty outside a live real-time fight. Options confer no authorization.
    pub fn legal_orders(&self, peer: PeerHandle) -> Result<Vec<LegalIntent>, HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        let session = self.sessions.get(&peer).ok_or(HostError::UnknownPeer)?;
        let world = self.history.world();
        let Some(combat) = world.combat() else {
            return Ok(Vec::new());
        };
        let Some(clock) = combat.clock else {
            return Ok(Vec::new());
        };
        if combat.mode != EncounterMode::RealTime
            || clock.elapsed >= crpg_sim::RT_CLOCK_MAX
            || !crpg_sim::fight_is_live(world)
        {
            return Ok(Vec::new());
        }
        let net_of = |entity: EntityId| match &session.v3 {
            Some(v3) => v3.view.net_id(key_of(world, entity)),
            None => session.map.get(&entity).copied(),
        };
        let mut orders = Vec::new();
        for &entity in &session.control {
            let live = world
                .combatants()
                .get(entity)
                .is_some_and(|state| !state.dead());
            if !live {
                continue;
            }
            let Some(actor_net) = net_of(entity) else {
                continue;
            };
            let eligible = lookup(&session.grants, entity)
                .is_some_and(|grant| grant.present && grant.action_actor);
            if !eligible {
                continue;
            }
            match legal_actions(world, entity) {
                Ok(list) => orders.extend(list.iter().filter_map(|action| {
                    legal_body(&session.grants, &net_of, action).map(|body| LegalIntent {
                        actor: actor_net,
                        body,
                    })
                })),
                Err(LegalActionsError::Actor(_)) => {}
                Err(LegalActionsError::TooManyOptions { .. }) => {
                    return Err(HostError::Invariant("legal options exceed their bound"));
                }
            }
        }
        Ok(orders)
    }

    /// The replica id this session's last map installation minted for
    /// `entity`, or `None` when it was not granted, present and live then
    /// (T047a, ADR-0033 §7). The map is a snapshot, not a liveness query.
    pub fn replica_id(
        &self,
        peer: PeerHandle,
        entity: EntityId,
    ) -> Result<Option<NetId>, HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        let session = self.sessions.get(&peer).ok_or(HostError::UnknownPeer)?;
        if let Some(v3) = &session.v3 {
            return Ok(v3.view.net_id(key_of(self.history.world(), entity)));
        }
        Ok(session.map.get(&entity).copied())
    }
}
