//! Real-time and turn-based approach orders, intents and step (F0d-2: moved out of `host.rs`, text unchanged).

use crpg_core::{EntityId, Fx16_16, Ulid};
use crpg_sim::{validate_action, CombatAction, CombatError, EncounterMode};

use crate::host_v3::key_of;

use super::grants::lookup;
use super::resolve::{approachable, legal_body};
use super::{ApproachIntent, Host, HostError, LegalIntent, PeerHandle};

impl Host {
    /// Every out-of-reach real-time strike `peer` may order now, in its
    /// replica ids (T166b B-1). Options confer no authorization.
    ///
    /// Empty unless the session is v4, a navmesh is bound, the encounter is a
    /// real-time fight with its clock below [`crpg_sim::RT_CLOCK_MAX`] and the
    /// fight is live. Each entry is the ordinary `DeclareAction` of a walk-up
    /// strike ([`ApproachIntent`]).
    pub fn approach_orders(&self, peer: PeerHandle) -> Result<Vec<LegalIntent>, HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        let session = self.sessions.get(&peer).ok_or(HostError::UnknownPeer)?;
        let v4 = session
            .v3
            .as_ref()
            .is_some_and(|session| session.v4.is_some());
        if !v4 || self.nav.is_none() {
            return Ok(Vec::new());
        }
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
        let mut abilities: Vec<Ulid> = combat
            .definition
            .abilities
            .iter()
            .map(|entry| entry.ability)
            .collect();
        abilities.sort_unstable();
        abilities.dedup();
        let mut targets: Vec<EntityId> = world.combatants().iter().map(|(id, _)| id).collect();
        targets.sort_unstable();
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
            for &ability in &abilities {
                for &target in &targets {
                    let action = CombatAction::UseAbility {
                        actor: entity,
                        ability,
                        target,
                    };
                    if !approachable(world, &action) {
                        continue;
                    }
                    let Some(body) = legal_body(&session.grants, &net_of, &action) else {
                        continue;
                    };
                    if orders.len() == crpg_sim::MAX_LEGAL_ACTIONS {
                        return Err(HostError::Invariant("approach options exceed their bound"));
                    }
                    orders.push(LegalIntent {
                        actor: actor_net,
                        body,
                    });
                }
            }
        }
        Ok(orders)
    }

    /// Every out-of-reach strike the turn head `peer` controls may walk to
    /// this turn, in its replica ids (T166e E-1). Options confer no
    /// authorization.
    ///
    /// Empty unless the session is v4, a navmesh is bound, the encounter is
    /// turn-based with an active head that this session controls, maps and may
    /// act with. Each entry is the ordinary `DeclareAction` of a walk-up
    /// strike: one admitted `DeclareMove` to the walk's point, then the strike
    /// as a host action once it is legal.
    pub fn approach_intents(&self, peer: PeerHandle) -> Result<Vec<LegalIntent>, HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        let session = self.sessions.get(&peer).ok_or(HostError::UnknownPeer)?;
        let v4 = session
            .v3
            .as_ref()
            .is_some_and(|session| session.v4.is_some());
        if !v4 || self.nav.is_none() {
            return Ok(Vec::new());
        }
        let world = self.history.world();
        let Some(combat) = world.combat() else {
            return Ok(Vec::new());
        };
        if combat.mode != EncounterMode::TurnBased {
            return Ok(Vec::new());
        }
        let Some(head) = combat.active else {
            return Ok(Vec::new());
        };
        if session.control.binary_search(&head).is_err() {
            return Ok(Vec::new());
        }
        let net_of = |entity: EntityId| match &session.v3 {
            Some(v3) => v3.view.net_id(key_of(world, entity)),
            None => session.map.get(&entity).copied(),
        };
        let Some(actor_net) = net_of(head) else {
            return Ok(Vec::new());
        };
        let eligible =
            lookup(&session.grants, head).is_some_and(|grant| grant.present && grant.action_actor);
        if !eligible {
            return Ok(Vec::new());
        }
        let mut abilities: Vec<Ulid> = combat
            .definition
            .abilities
            .iter()
            .map(|entry| entry.ability)
            .collect();
        abilities.sort_unstable();
        abilities.dedup();
        let mut targets: Vec<EntityId> = world.combatants().iter().map(|(id, _)| id).collect();
        targets.sort_unstable();
        let mut intents = Vec::new();
        for &ability in &abilities {
            for &target in &targets {
                let action = CombatAction::UseAbility {
                    actor: head,
                    ability,
                    target,
                };
                if self.turn_approach(&action).is_none() {
                    continue;
                }
                let Some(body) = legal_body(&session.grants, &net_of, &action) else {
                    continue;
                };
                if intents.len() == crpg_sim::MAX_LEGAL_ACTIONS {
                    return Err(HostError::Invariant("approach options exceed their bound"));
                }
                intents.push(LegalIntent {
                    actor: actor_net,
                    body,
                });
            }
        }
        Ok(intents)
    }

    /// E-2 (T166e): where a turn-based walk-up strike would move `action`'s
    /// actor, if it may walk there at all. It reads only; the caller checks
    /// the session, the mode and the mesh.
    pub(super) fn turn_approach(&self, action: &CombatAction) -> Option<[Fx16_16; 3]> {
        if !approachable(self.history.world(), action) {
            return None;
        }
        let CombatAction::UseAbility {
            actor,
            ability,
            target,
        } = *action
        else {
            return None;
        };
        crpg_ai::approach_destination(
            self.history.world(),
            actor,
            ability,
            target,
            self.nav.as_ref().map(|nav| &nav.mesh),
        )
    }

    /// The approach `actor` is carrying out, if any (T166b B-6). Host state:
    /// never saved, empty after a restore.
    pub fn approach(&self, actor: EntityId) -> Option<ApproachIntent> {
        if self.closed {
            return None;
        }
        self.approaches.get(&actor).map(|entry| ApproachIntent {
            ability: entry.ability,
            target: entry.target,
        })
    }

    /// B-5 (T166b): one step of every admitted approach, after the lane-1
    /// window and before the timer, paused or not.
    ///
    /// Each actor's entry is dropped when the fight, a party or the entry's
    /// peer no longer supports it, or when its given order has ended; a
    /// surviving one either halts its walk and gives the standing order, or
    /// walks toward the AI's standoff point. Every host-operation error leaves
    /// the entry unchanged, and the step never returns an error.
    pub(super) fn approach_step(&mut self) {
        if self.approaches.is_empty() {
            return;
        }
        let actors: Vec<EntityId> = self.approaches.keys().copied().collect();
        for actor in actors {
            let Some(entry) = self.approaches.get(&actor).copied() else {
                continue;
            };
            let drop = {
                let world = self.history.world();
                let running = world.combat().is_some_and(|combat| {
                    combat.mode == EncounterMode::RealTime
                        && combat
                            .clock
                            .is_some_and(|clock| clock.elapsed < crpg_sim::RT_CLOCK_MAX)
                        && crpg_sim::fight_is_live(world)
                });
                let parties = world
                    .combatants()
                    .get(actor)
                    .is_some_and(|state| !state.dead())
                    && world
                        .combatants()
                        .get(entry.target)
                        .is_some_and(|state| !state.dead());
                let controlled = self
                    .sessions
                    .get(&entry.peer)
                    .is_some_and(|session| session.control.binary_search(&actor).is_ok());
                let kept = !entry.ordered
                    || world
                        .combatants()
                        .get(actor)
                        .and_then(|state| state.order())
                        .is_some_and(|order| {
                            order.ability == entry.ability && order.target == entry.target
                        });
                !running || !parties || !controlled || !kept
            };
            if drop {
                self.approaches.remove(&actor);
                continue;
            }
            let action = CombatAction::UseAbility {
                actor,
                ability: entry.ability,
                target: entry.target,
            };
            match validate_action(self.history.world(), &action) {
                Ok(()) => {
                    let routed = {
                        let world = self.history.world();
                        world
                            .movers()
                            .get(actor)
                            .is_some_and(|mover| mover.route().is_some())
                    };
                    if routed {
                        let _ = self.halt(actor);
                    }
                    if !entry.ordered && self.host_action(&action).is_ok() {
                        if let Some(stored) = self.approaches.get_mut(&actor) {
                            stored.ordered = true;
                        }
                    }
                }
                Err(CombatError::OutOfRange) => {
                    let destination = {
                        let world = self.history.world();
                        let mesh = self.nav.as_ref().map(|nav| &nav.mesh);
                        crpg_ai::approach_destination(
                            world,
                            actor,
                            entry.ability,
                            entry.target,
                            mesh,
                        )
                    };
                    if let Some(destination) = destination {
                        let _ = self.move_to(actor, destination);
                    }
                }
                Err(_) => {}
            }
        }
    }
}
