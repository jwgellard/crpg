#![allow(dead_code)] // Each test crate uses a different subset.
//! Fixtures shared by the `crpg-server` integration tests (F0d-3).

use crpg_core::{EntityId, Ulid};
use crpg_server::host::{DisclosureGrants, EntityDisclosure};
use crpg_sim::HistoryWorld;
use serde_json::{json, Value};

const FIXTURE: &str = include_str!("../fixtures/three_combatants.json");

pub fn eid(index: u32) -> EntityId {
    serde_json::from_value(json!({"index": index, "generation": 1})).expect("valid entity id")
}

pub fn a() -> EntityId {
    eid(0)
}

pub fn b() -> EntityId {
    eid(1)
}

pub fn c() -> EntityId {
    eid(2)
}

pub fn full(entity: EntityId) -> EntityDisclosure {
    EntityDisclosure {
        entity,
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
    }
}

pub fn grants_with(
    entities: &[EntityId],
    abilities: Vec<Ulid>,
    encounters: Vec<Ulid>,
) -> DisclosureGrants {
    DisclosureGrants {
        entities: entities.iter().copied().map(full).collect(),
        abilities,
        encounters,
        turn_round: true,
        encounter_end: true,
        turn_state: true,
    }
}

pub fn full_grants_for(entities: &[EntityId]) -> DisclosureGrants {
    grants_with(
        entities,
        vec![
            Ulid::from_u128(603),
            Ulid::from_u128(604),
            Ulid::from_u128(605),
        ],
        vec![Ulid::from_u128(601)],
    )
}

pub fn full_grants() -> DisclosureGrants {
    full_grants_for(&[a(), b(), c()])
}

pub fn tb3_value() -> Value {
    serde_json::from_str(FIXTURE).expect("fixture parses")
}

pub fn tb3c_value() -> Value {
    let mut value = tb3_value();
    value["version"] = json!(2);
    value["world"]["combat"]["clock"] = json!({"round_ticks": 4, "elapsed": 0});
    value
}

pub fn rt3_value() -> Value {
    let mut value = tb3c_value();
    value["world"]["combat"]["mode"] = json!("real_time");
    value["world"]["combat"]["active"] = Value::Null;
    for entry in value["world"]["timeline"].as_array_mut().expect("timeline") {
        entry[0] = json!(0);
    }
    value
}

/// The movement edits of `MV3`/`MV3rt` (T037a's fixture, unchanged).
pub fn movement_edits(mut value: Value) -> Value {
    value["world"]["movers"] = json!([
        [{"index": 0, "generation": 1},
         {"position": [65536, 0, 65536], "speed": 65536, "step": 655360}],
        [{"index": 1, "generation": 1},
         {"position": [196608, 0, 65536], "speed": 65536, "step": 655360}],
        [{"index": 2, "generation": 1},
         {"position": [65536, 0, 327680], "speed": 65536, "step": 655360}]
    ]);
    value["world"]["transforms"] = json!([
        [{"index": 0, "generation": 1},
         {"position": [1.0, 0.0, 1.0], "velocity": [0.0, 0.0, 0.0]}],
        [{"index": 1, "generation": 1},
         {"position": [3.0, 0.0, 1.0], "velocity": [0.0, 0.0, 0.0]}],
        [{"index": 2, "generation": 1},
         {"position": [1.0, 0.0, 5.0], "velocity": [0.0, 0.0, 0.0]}]
    ]);
    value["world"]["combat"]["definition"]["movement"] = json!({
        "measure": "euclidean",
        "pool": "000000000000000000000000JY",
        "step_cost": 1
    });
    value
}

pub fn mv3_value() -> Value {
    movement_edits(tb3_value())
}

pub fn mv3rt_value() -> Value {
    movement_edits(rt3_value())
}

/// The authority from `value`, its four start envelopes acknowledged.
pub fn history_of(value: &Value) -> HistoryWorld {
    let mut history: HistoryWorld =
        serde_json::from_value(value.clone()).expect("fixture loads through validated serde");
    history
        .acknowledge(history.last_sequence())
        .expect("acknowledges its own range");
    history
}

pub fn fixture() -> HistoryWorld {
    history_of(&tb3_value())
}
