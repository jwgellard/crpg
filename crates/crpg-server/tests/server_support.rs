//! Pinning tests for the shared fixture module `tests/support/mod.rs` (F0d-3).

mod support;

use crpg_core::Ulid;
use crpg_server::host::{DisclosureGrants, EntityDisclosure};
use serde_json::json;
use support::{
    a, b, c, eid, full, full_grants, grants_with, history_of, movement_edits, mv3_value,
    mv3rt_value, rt3_value, tb3_value, tb3c_value,
};

#[test]
fn identities_and_disclosure_are_full() {
    assert_eq!(a(), eid(0));
    assert_eq!(b(), eid(1));
    assert_eq!(c(), eid(2));
    assert_ne!(a(), b());
    assert_ne!(a(), c());
    assert_ne!(b(), c());

    let all = EntityDisclosure {
        entity: a(),
        present: true,
        health: true,
        spawn: true,
        despawn: true,
        died: true,
        action_actor: true,
        action_target: true,
        action_outcome: true,
        action_damage: true,
        turn_start: true,
    };
    assert_eq!(full(a()), all);

    assert_eq!(
        full_grants(),
        DisclosureGrants {
            entities: vec![full(a()), full(b()), full(c())],
            abilities: vec![
                Ulid::from_u128(603),
                Ulid::from_u128(604),
                Ulid::from_u128(605),
            ],
            encounters: vec![Ulid::from_u128(601)],
            turn_round: true,
            encounter_end: true,
            turn_state: true,
        }
    );
}

#[test]
fn grants_with_keeps_the_given_lists() {
    let entities = [c(), a()];
    let abilities = vec![Ulid::from_u128(605), Ulid::from_u128(603)];
    let encounters = vec![Ulid::from_u128(601), Ulid::from_u128(609)];
    let grants = grants_with(&entities, abilities.clone(), encounters.clone());
    assert_eq!(grants.entities, vec![full(c()), full(a())]);
    assert_eq!(grants.abilities, abilities);
    assert_eq!(grants.encounters, encounters);
    assert!(grants.turn_round);
    assert!(grants.encounter_end);
    assert!(grants.turn_state);

    let empty = grants_with(&[], Vec::new(), Vec::new());
    assert!(empty.entities.is_empty());
    assert!(empty.abilities.is_empty());
    assert!(empty.encounters.is_empty());
    assert!(empty.turn_round);
    assert!(empty.encounter_end);
    assert!(empty.turn_state);
}

#[test]
fn value_fixtures_apply_their_named_edits() {
    let tb3c = tb3c_value();
    assert_eq!(tb3c["version"], json!(2));
    assert_eq!(
        tb3c["world"]["combat"]["clock"],
        json!({"round_ticks": 4, "elapsed": 0})
    );

    let rt3 = rt3_value();
    assert_eq!(rt3["world"]["combat"]["mode"], json!("real_time"));
    assert!(rt3["world"]["combat"]["active"].is_null());
    let timeline = rt3["world"]["timeline"].as_array().expect("timeline");
    assert!(!timeline.is_empty());
    for entry in timeline {
        assert_eq!(entry[0], json!(0));
    }

    let mv3 = mv3_value();
    assert_eq!(mv3, movement_edits(tb3_value()));
    assert_eq!(mv3["world"]["movers"].as_array().expect("movers").len(), 3);

    let mv3rt = mv3rt_value();
    assert_eq!(mv3rt, movement_edits(rt3_value()));
    assert_eq!(
        mv3rt["world"]["movers"].as_array().expect("movers").len(),
        3
    );
}

#[test]
fn history_builders_return_acknowledged_histories() {
    for history in [
        support::fixture(),
        history_of(&rt3_value()),
        history_of(&mv3_value()),
    ] {
        assert_eq!(history.pending_len(), 0);
        assert_eq!(history.acknowledged(), history.last_sequence());
        assert!(history.last_sequence() > 0);
    }
}
