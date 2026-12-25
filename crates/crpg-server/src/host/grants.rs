//! Grant normalization, narrowing tests, lookup and entity mapping (F0d-1: moved out of `host.rs`, text unchanged).

use std::collections::BTreeMap;

use crpg_core::EntityId;
use crpg_net::interest::InterestView;
use crpg_net::protocol::NetId;
use crpg_sim::World;

use crate::host_v3::key_of;

use super::{
    ControlGrant, DisclosureGrants, EntityDisclosure, FactGrants, HostError,
    MAX_CONTROLLED_PER_PEER, MAX_GRANT_IDENTITIES, MAX_MAPPED_PER_PEER,
};

/// A fact-grant vector within its bound, sorted by entity, with no entity
/// twice (C-1, C-4).
pub(crate) fn normalize_fact_grants(facts: FactGrants) -> Result<FactGrants, HostError> {
    if facts.entities.len() > MAX_GRANT_IDENTITIES {
        return Err(HostError::InvalidGrants);
    }
    let mut facts = facts;
    facts.entities.sort_by_key(|grant| grant.entity);
    if facts
        .entities
        .windows(2)
        .any(|pair| pair[0].entity == pair[1].entity)
    {
        return Err(HostError::InvalidGrants);
    }
    Ok(facts)
}

pub(crate) fn normalize_control(control: ControlGrant) -> Result<Vec<EntityId>, HostError> {
    if control.actors.len() > MAX_CONTROLLED_PER_PEER {
        return Err(HostError::InvalidControl);
    }
    let mut actors = control.actors;
    actors.sort();
    actors.dedup();
    Ok(actors)
}

pub(crate) fn normalize_grants(grants: DisclosureGrants) -> Result<DisclosureGrants, HostError> {
    if grants.entities.len() > MAX_GRANT_IDENTITIES
        || grants.abilities.len() > MAX_GRANT_IDENTITIES
        || grants.encounters.len() > MAX_GRANT_IDENTITIES
    {
        return Err(HostError::InvalidGrants);
    }
    let mut grants = grants;
    grants.entities.sort_by_key(|entry| entry.entity);
    grants.abilities.sort();
    grants.encounters.sort();
    let duplicate_entity = grants
        .entities
        .windows(2)
        .any(|pair| pair[0].entity == pair[1].entity);
    let duplicate_ability = grants.abilities.windows(2).any(|pair| pair[0] == pair[1]);
    let duplicate_encounter = grants.encounters.windows(2).any(|pair| pair[0] == pair[1]);
    if duplicate_entity || duplicate_ability || duplicate_encounter {
        return Err(HostError::InvalidGrants);
    }
    Ok(grants)
}

fn disclosure_flags(entry: &EntityDisclosure) -> [bool; 10] {
    [
        entry.present,
        entry.health,
        entry.spawn,
        entry.despawn,
        entry.died,
        entry.action_actor,
        entry.action_target,
        entry.action_outcome,
        entry.action_damage,
        entry.turn_start,
    ]
}

pub(super) fn lookup(grants: &DisclosureGrants, entity: EntityId) -> Option<&EntityDisclosure> {
    grants
        .entities
        .binary_search_by_key(&entity, |entry| entry.entity)
        .ok()
        .map(|index| &grants.entities[index])
}

/// Whether `new` removes anything `old` permitted.
pub(crate) fn is_narrowing(old: &DisclosureGrants, new: &DisclosureGrants) -> bool {
    for entry in &old.entities {
        let before = disclosure_flags(entry);
        let after = lookup(new, entry.entity).map_or([false; 10], disclosure_flags);
        if before.iter().zip(after).any(|(was, now)| *was && !now) {
            return true;
        }
    }
    old.abilities
        .iter()
        .any(|id| new.abilities.binary_search(id).is_err())
        || old
            .encounters
            .iter()
            .any(|id| new.encounters.binary_search(id).is_err())
        || (old.turn_round && !new.turn_round)
        || (old.encounter_end && !new.encounter_end)
        || (old.turn_state && !new.turn_state)
}

/// The live entity map for `grants`: kept ids stay, newly present live
/// entities mint the next never-reused ids in ascending `EntityId` order,
/// revoked ids retire.
pub(super) fn plan_map(
    current: &BTreeMap<EntityId, NetId>,
    mut next_net: u64,
    grants: &DisclosureGrants,
    world: &World,
) -> Result<(BTreeMap<EntityId, NetId>, u64), HostError> {
    let mut map = BTreeMap::new();
    for entry in &grants.entities {
        if !entry.present || !world.contains(entry.entity) {
            continue;
        }
        let net = match current.get(&entry.entity) {
            Some(net) => *net,
            None => {
                if next_net == u64::MAX {
                    return Err(HostError::CounterExhausted);
                }
                let net = NetId::new(next_net).ok_or(HostError::Invariant("zero NetId"))?;
                next_net += 1;
                net
            }
        };
        map.insert(entry.entity, net);
    }
    debug_assert!(map.len() <= MAX_MAPPED_PER_PEER);
    Ok((map, next_net))
}

/// The ids a viewer's mapped entities hold: live after the page, else (when
/// `before` is given) live before it (D-8).
pub(super) fn id_map(
    world: &World,
    grants: &DisclosureGrants,
    after: &InterestView,
    before: Option<&InterestView>,
) -> BTreeMap<EntityId, NetId> {
    grants
        .entities
        .iter()
        .filter_map(|grant| {
            let key = key_of(world, grant.entity);
            after
                .net_id(key)
                .or_else(|| before.and_then(|earlier| earlier.net_id(key)))
                .map(|net| (grant.entity, net))
        })
        .collect()
}
