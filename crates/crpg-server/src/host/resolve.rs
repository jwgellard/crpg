//! Intent resolution, authority checks and lane-1 reset helpers (F0d-1: moved out of `host.rs`, text unchanged).

use crpg_core::{EntityId, Fx16_16};
use crpg_net::protocol::{IntentBody, NetId};
use crpg_net::protocol_v3::{IntentBody as IntentBodyV3, RejectionCode as CodeV3};
use crpg_net::protocol_v4::IntentBody as IntentBodyV4;
use crpg_sim::{validate_action, CombatAction, CombatError, World};

use crate::host_v3::{sim_mode, V3Session};
use crate::host_v4::MoveLane;

use super::grants::lookup;
use super::{DisclosureGrants, Frame, Intent, Resolved, Session, HOST_UNBOUND_AREA};

/// §3 step 5: resolve actor/target through the peer's live map, disclosure
/// and control; `None` is the single public `NotAuthorized`.
pub(super) fn resolve_action(session: &Session, frame: &Frame) -> Option<Resolved> {
    let actor = *session.reverse.get(&frame.actor)?;
    let actor_grant = lookup(&session.grants, actor)?;
    if !(actor_grant.present && actor_grant.action_actor) {
        return None;
    }
    if session.control.binary_search(&actor).is_err() {
        return None;
    }
    let action = match frame.body {
        IntentBodyV4::DeclareAction { ability, target } => {
            let target = *session.reverse.get(&target)?;
            let target_grant = lookup(&session.grants, target)?;
            if !(target_grant.present && target_grant.action_target) {
                return None;
            }
            CombatAction::UseAbility {
                actor,
                ability,
                target,
            }
        }
        IntentBodyV4::EndTurn => CombatAction::EndTurn { actor },
        _ => return None,
    };
    Some(Resolved::combat(actor, action))
}

/// D-2: resolves a v3 intent through the session's `InterestView`: the actor
/// must be mapped, granted present and `action_actor`, and controlled, else
/// `NotAuthorized`; then the body (`Pause` and `Unpause` need their right,
/// else `NoPauseRight`; `RequestMode` needs `pause`, else `NotAuthorized`).
pub(super) fn resolve_v3(
    world: &World,
    session: &Session,
    v3: &V3Session,
    frame: &Frame,
) -> Result<Resolved, CodeV3> {
    let deny = CodeV3::NotAuthorized;
    let area = world.area().unwrap_or(HOST_UNBOUND_AREA);
    let entity_of = |net: NetId| {
        v3.view
            .entity(net)
            .filter(|key| key.area == area)
            .map(|key| key.entity)
    };
    let actor = entity_of(frame.actor).ok_or(deny)?;
    let grant = lookup(&session.grants, actor).ok_or(deny)?;
    if !(grant.present && grant.action_actor) || session.control.binary_search(&actor).is_err() {
        return Err(deny);
    }
    let resolved = match frame.body {
        IntentBodyV4::DeclareAction { ability, target } => {
            let target = entity_of(target).ok_or(deny)?;
            let grant = lookup(&session.grants, target).ok_or(deny)?;
            if !(grant.present && grant.action_target) {
                return Err(deny);
            }
            Resolved::combat(
                actor,
                CombatAction::UseAbility {
                    actor,
                    ability,
                    target,
                },
            )
        }
        IntentBodyV4::EndTurn => Resolved::combat(actor, CombatAction::EndTurn { actor }),
        IntentBodyV4::Stop => Resolved::combat(actor, CombatAction::Stop { actor }),
        IntentBodyV4::Pause if v3.rights.pause => Resolved::control(actor, Intent::Pause),
        IntentBodyV4::Unpause if v3.rights.unpause => Resolved::control(actor, Intent::Unpause),
        IntentBodyV4::Pause | IntentBodyV4::Unpause => return Err(CodeV3::NoPauseRight),
        IntentBodyV4::RequestMode { mode } if v3.rights.pause => {
            Resolved::control(actor, Intent::Mode(sim_mode(mode)))
        }
        IntentBodyV4::RequestMode { .. } => return Err(deny),
        // B-2: `DeclareMove` resolves its actor as any other v4 intent and is
        // then a move request with the raw destination (C-1); a v3 session
        // can never decode it.
        IntentBodyV4::DeclareMove { destination } => Resolved::control(
            actor,
            Intent::Move(destination.raw().map(Fx16_16::from_raw)),
        ),
    };
    Ok(resolved)
}

/// D-2: resolves a lane-1 intent's actor through the session's `InterestView`
/// (T141 D-2's actor rule): mapped in this area, granted `present` and
/// `action_actor`, and controlled.
pub(super) fn resolve_move_actor(
    world: &World,
    session: &Session,
    actor_net: NetId,
) -> Option<EntityId> {
    let v3 = session.v3.as_ref()?;
    let area = world.area().unwrap_or(HOST_UNBOUND_AREA);
    let entity = v3
        .view
        .entity(actor_net)
        .filter(|key| key.area == area)
        .map(|key| key.entity)?;
    let grant = lookup(&session.grants, entity)?;
    if !(grant.present && grant.action_actor) {
        return None;
    }
    session.control.binary_search(&entity).ok().map(|_| entity)
}

/// The lane-1 state of a v4 session.
pub(super) fn lane_of(session: &Session) -> Option<&MoveLane> {
    session.v3.as_ref()?.v4.as_ref().map(|v4| &v4.lane)
}

/// The mutable lane-1 state of a v4 session.
pub(super) fn lane_of_mut(session: &mut Session) -> Option<&mut MoveLane> {
    session.v3.as_mut()?.v4.as_mut().map(|v4| &mut v4.lane)
}

/// Reading 3: drop a v4 session's lane-1 slots, released receipts and queued
/// samples, free their egress, and move `next_seq` back to the first dropped
/// slot. A no-op for a session without v4 state.
pub(super) fn reset_lane1(egress_bytes: &mut usize, session: &mut Session) {
    let freed = session.lane1_egress().1;
    let Some(v4) = session.v3.as_mut().and_then(|v3| v3.v4.as_mut()) else {
        return;
    };
    if let Some(front) = v4.lane.slots.front() {
        v4.lane.next_seq = front.seq;
    }
    v4.lane.slots.clear();
    v4.lane.receipts.clear();
    v4.samples.clear();
    *egress_bytes -= freed;
}

/// The v3 form of one v4 intent body; `None` for `DeclareMove`, which a v3
/// session can never decode (B-2).
pub(super) fn body_v3(body: IntentBodyV4) -> Option<IntentBodyV3> {
    match body {
        IntentBodyV4::DeclareAction { ability, target } => {
            Some(IntentBodyV3::DeclareAction { ability, target })
        }
        IntentBodyV4::EndTurn => Some(IntentBodyV3::EndTurn),
        IntentBodyV4::Stop => Some(IntentBodyV3::Stop),
        IntentBodyV4::Pause => Some(IntentBodyV3::Pause),
        IntentBodyV4::Unpause => Some(IntentBodyV3::Unpause),
        IntentBodyV4::RequestMode { mode } => Some(IntentBodyV3::RequestMode { mode }),
        IntentBodyV4::DeclareMove { .. } => None,
    }
}

/// B-2 (T166b): whether `action` is an approach twin — a `UseAbility` whose
/// only failure is [`CombatError::OutOfRange`], against an opposed combatant,
/// with a mover on both sides. It reads only; callers check the mesh.
pub(super) fn approachable(world: &World, action: &CombatAction) -> bool {
    let CombatAction::UseAbility { actor, target, .. } = *action else {
        return false;
    };
    validate_action(world, action) == Err(CombatError::OutOfRange)
        && crpg_sim::opposed(world, actor, target)
        && world.movers().contains(actor)
        && world.movers().contains(target)
}

/// `resolve_action`'s mapping/ownership/disclosure test for one sim action;
/// `None` drops it. The actor is the L3-eligible `active`.
pub(super) fn legal_body(
    grants: &DisclosureGrants,
    net_of: &dyn Fn(EntityId) -> Option<NetId>,
    action: &CombatAction,
) -> Option<IntentBody> {
    match *action {
        CombatAction::UseAbility {
            ability, target, ..
        } => {
            let target_net = net_of(target)?;
            let target_grant = lookup(grants, target)?;
            if !(target_grant.present && target_grant.action_target) {
                return None;
            }
            Some(IntentBody::DeclareAction {
                ability,
                target: target_net,
            })
        }
        CombatAction::EndTurn { .. } => Some(IntentBody::EndTurn),
        CombatAction::Stop { .. } => None,
    }
}
