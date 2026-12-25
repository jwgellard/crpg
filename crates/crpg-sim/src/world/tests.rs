//! Crate-private unit tests of `World::undeclared_change` (T182c P8).
//!
//! They live here because they read and assign `World`'s private fields.

use super::*;

use crpg_core::Tick;

use crate::continuation::{OpenDialogue, ScriptContinuation};
use crate::movement::{Mover, NavRevision};
use crate::operation::{Store, StoreSet};
use crate::transform::Transform;

// The fixtures are shared with the integration tests by path, so the
// duplicate-module lint is expected here.
#[path = "../../tests/support/mod.rs"]
#[allow(dead_code, clippy::duplicate_mod)]
mod support;

use support::Fixture;

fn u(value: u128) -> Ulid {
    Ulid::from_u128(value)
}

/// A world with one live entity and every other store at its empty value.
fn base() -> World {
    let mut world = World::new(1);
    world.spawn(EntityMeta {});
    world
}

/// A world in which every one of the fifteen compared fields differs from
/// `base()`'s.
fn donor() -> World {
    let (mut world, ids) = Fixture::standard().start(2);
    let first = ids[0];
    world.transforms.insert(
        first,
        Transform {
            position: [1.0, 2.0, 3.0],
            velocity: [0.0, 0.0, 0.0],
        },
    );
    world.tick = Tick::new(7);
    world.area = Some(u(5));
    let mut released = world.clone();
    crate::combat::end_encounter(&mut released).expect("the encounter releases");
    world.creatures = released.creatures.clone();
    let mover: Mover = serde_json::from_value(serde_json::json!({
        "position": [0, 0, 0],
        "speed": 1,
        "step": 1,
    }))
    .expect("a mover has this shape");
    world.movers.insert(first, mover);
    world.nav = Some(NavRevision([9; 32]));
    world.continuations.insert(
        first,
        ScriptContinuation {
            graph: u(10),
            node: u(11),
            remaining: 3,
        },
    );
    world.dialogues.insert(
        first,
        OpenDialogue {
            dialogue: u(12),
            node: u(13),
        },
    );
    world.set_quest_state(u(14), u(15));
    world
}

/// Every store of `Store::ALL` but `CampaignVariables`.
fn world_stores() -> Vec<Store> {
    Store::ALL
        .into_iter()
        .filter(|store| *store != Store::CampaignVariables)
        .collect()
}

/// Whether `store`'s field differs between the two worlds.
fn field_differs(store: Store, left: &World, right: &World) -> bool {
    match store {
        Store::Entities => left.entities != right.entities,
        Store::Transforms => left.transforms != right.transforms,
        Store::Timeline => left.timeline != right.timeline,
        Store::Rng => left.rng != right.rng,
        Store::Tick => left.tick != right.tick,
        Store::Combatants => left.combatants != right.combatants,
        Store::Combat => left.combat != right.combat,
        Store::Interners => left.interners != right.interners,
        Store::Area => left.area != right.area,
        Store::Creatures => left.creatures != right.creatures,
        Store::Movers => left.movers != right.movers,
        Store::Nav => left.nav != right.nav,
        Store::Continuations => left.continuations != right.continuations,
        Store::Dialogues => left.dialogues != right.dialogues,
        Store::Quests => left.quests != right.quests,
        Store::CampaignVariables => false,
    }
}

/// Copies exactly `store`'s field from `from` into `into`.
fn graft(into: &mut World, from: &World, store: Store) {
    match store {
        Store::Entities => into.entities = from.entities.clone(),
        Store::Transforms => into.transforms = from.transforms.clone(),
        Store::Timeline => into.timeline = from.timeline.clone(),
        Store::Rng => into.rng = from.rng.clone(),
        Store::Tick => into.tick = from.tick,
        Store::Combatants => into.combatants = from.combatants.clone(),
        Store::Combat => into.combat = from.combat.clone(),
        Store::Interners => into.interners = from.interners.clone(),
        Store::Area => into.area = from.area,
        Store::Creatures => into.creatures = from.creatures.clone(),
        Store::Movers => into.movers = from.movers.clone(),
        Store::Nav => into.nav = from.nav,
        Store::Continuations => into.continuations = from.continuations.clone(),
        Store::Dialogues => into.dialogues = from.dialogues.clone(),
        Store::Quests => into.quests = from.quests.clone(),
        Store::CampaignVariables => {}
    }
}

/// P8: `undeclared_change` compares every store, in order, and only the
/// undeclared ones.
#[test]
fn every_store_is_compared() {
    let base = base();
    let donor = donor();

    // The fixture checks itself: each compared field differs.
    for store in world_stores() {
        assert!(
            field_differs(store, &base, &donor),
            "the donor must differ from the base in {store:?}"
        );
    }

    // Each store alone is found, and a declaration of it hides it.
    for store in world_stores() {
        let mut changed = base.clone();
        graft(&mut changed, &donor, store);
        assert_eq!(
            base.undeclared_change(&changed, StoreSet::EMPTY),
            Some(store),
            "{store:?} must be compared"
        );
        assert_eq!(
            base.undeclared_change(&changed, StoreSet::EMPTY.with(store)),
            None,
            "{store:?} must be skipped when declared"
        );
    }

    // The first undeclared difference in `Store::ALL` order wins.
    for k in 0..=world_stores().len() {
        let declared = world_stores()[..k]
            .iter()
            .fold(StoreSet::EMPTY, |set, store| set.with(*store));
        assert_eq!(
            base.undeclared_change(&donor, declared),
            world_stores().get(k).copied(),
            "with the first {k} stores declared"
        );
    }

    // The drained event queue is never compared; an untouched clone is equal.
    let mut with_event = base.clone();
    with_event.events.push(
        base.tick,
        SimEvent::Spawned {
            entity: base.ids().next().expect("the base holds one entity"),
        },
    );
    assert_ne!(with_event.events, base.events);
    assert_eq!(base.undeclared_change(&with_event, StoreSet::EMPTY), None);
    assert_eq!(base.undeclared_change(&base.clone(), StoreSet::EMPTY), None);
}

/// A3: a `World` never differs in a campaign store (T184a A-3).
#[test]
fn the_world_never_differs_in_a_campaign_store() {
    let base = base();
    let donor = donor();
    assert!(!base.store_differs(&donor, Store::CampaignVariables));
    for store in world_stores() {
        let differs = base.store_differs(&donor, store);
        assert!(differs, "the donor must differ in {store:?}");
        assert_eq!(
            differs,
            field_differs(store, &base, &donor),
            "{store:?} must match field_differs"
        );
    }
    let set = world_stores()
        .into_iter()
        .fold(StoreSet::EMPTY, |set, store| set.with(store));
    assert_eq!(base.undeclared_change(&donor, set), None);
}
