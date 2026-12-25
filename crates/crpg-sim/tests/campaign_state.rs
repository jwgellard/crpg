//! T184a: the store vocabulary and campaign state (ADR-0039 A2; tasks/T184.md
//! A-1 and A-2).

use crpg_data::DataValue;
use crpg_sim::{CampaignState, Scope, Store, StoreSet};

/// A1 (A-1): `Store::ALL` ends with `CampaignVariables`, its scope and bit.
#[test]
fn the_store_list_ends_with_campaign_variables() {
    assert_eq!(Store::ALL.len(), 16);
    assert_eq!(Store::ALL[15], Store::CampaignVariables);
    let fifteen = [
        Store::Entities,
        Store::Transforms,
        Store::Timeline,
        Store::Rng,
        Store::Tick,
        Store::Combatants,
        Store::Combat,
        Store::Interners,
        Store::Area,
        Store::Creatures,
        Store::Movers,
        Store::Nav,
        Store::Continuations,
        Store::Dialogues,
        Store::Quests,
    ];
    assert_eq!(Store::ALL[..15], fifteen);
    assert_eq!(Store::CampaignVariables.scope(), Scope::Campaign);

    let scopes = [
        (Store::Entities, Scope::Area),
        (Store::Transforms, Scope::Area),
        (Store::Timeline, Scope::Encounter),
        (Store::Rng, Scope::Area),
        (Store::Tick, Scope::Area),
        (Store::Combatants, Scope::Encounter),
        (Store::Combat, Scope::Encounter),
        (Store::Interners, Scope::Area),
        (Store::Area, Scope::Area),
        (Store::Creatures, Scope::Area),
        (Store::Movers, Scope::Area),
        (Store::Nav, Scope::Area),
        (Store::Continuations, Scope::Area),
        (Store::Dialogues, Scope::Area),
        (Store::Quests, Scope::Campaign),
        (Store::CampaignVariables, Scope::Campaign),
    ];
    for (store, expected) in scopes {
        assert_eq!(store.scope(), expected, "scope of {store:?}");
    }

    for (i, store) in Store::ALL.into_iter().enumerate() {
        let set = StoreSet::EMPTY.with(store);
        for (j, other) in Store::ALL.into_iter().enumerate() {
            assert_eq!(
                set.contains(other),
                i == j,
                "{store:?} set wrongly reports {other:?}"
            );
        }
    }

    let all = Store::ALL
        .into_iter()
        .fold(StoreSet::EMPTY, |set, store| set.with(store));
    for store in Store::ALL {
        assert!(all.contains(store), "the full fold holds {store:?}");
    }

    let once = StoreSet::EMPTY.with(Store::CampaignVariables);
    assert_eq!(once.with(Store::CampaignVariables), once);
    assert_eq!(StoreSet::default(), StoreSet::EMPTY);
}

/// A2 (A-2): `CampaignState` values, replacement, removal and tagged equality.
#[test]
fn campaign_state_values() {
    let mut state = CampaignState::new();
    assert_eq!(state, CampaignState::default());
    assert!(state.is_empty());
    assert_eq!(state.variable("test.a"), None);

    assert_eq!(
        state.set_variable("test.b", DataValue::Text("x".into())),
        None
    );
    assert_eq!(state.set_variable("test.a", DataValue::Integer(5)), None);
    let keys: Vec<&str> = state.variables().keys().map(String::as_str).collect();
    assert_eq!(keys, ["test.a", "test.b"]);
    assert_eq!(
        state.set_variable("test.a", DataValue::Integer(6)),
        Some(DataValue::Integer(5))
    );
    assert_eq!(state.variable("test.a"), Some(&DataValue::Integer(6)));
    assert!(!state.is_empty());

    assert_eq!(
        state.remove_variable("test.b"),
        Some(DataValue::Text("x".into()))
    );
    assert_eq!(state.remove_variable("test.b"), None);
    assert_eq!(state.remove_variable("test.a"), Some(DataValue::Integer(6)));
    assert!(state.is_empty());
    assert_eq!(state, CampaignState::new());

    assert_eq!(state.set_variable("test.c", DataValue::Unsigned(1)), None);
    assert_ne!(state.variable("test.c"), Some(&DataValue::Integer(1)));
}
