#![allow(dead_code)]
//! Fixture E: records, items, effects, rests, options and the rules catalog
//! (T171b1a).

use std::collections::BTreeMap;

use crpg_core::{EntityId, Ulid};
use crpg_data::{Ability, Creature, Document, Effect, Item, OutcomeTable};
use crpg_sim::{OperationRegistry, RulesCatalog, World};
use serde_json::{json, Value};

use super::creature::with_record;
use super::{fx_raw, uid, Fixture};

fn id(value: u128) -> Ulid {
    Ulid::from_u128(value)
}

fn parse<T: serde::de::DeserializeOwned>(value: Value, what: &str) -> T {
    serde_json::from_value(value).unwrap_or_else(|error| panic!("{what}: {error}"))
}

fn ruleset_value() -> Value {
    json!({
        "id": uid(102),
        "slug": "probe-ruleset",
        "name": "probe.ruleset",
        "package": "probe-pack",
        "version": "0.1.0",
        "stats": [
            {"name": "alpha", "kind": "int"},
            {"name": "beta", "kind": "int"},
            {"name": "gamma", "kind": "int"},
            {"name": "health", "kind": "int"},
            {"name": "load", "kind": "int"}
        ],
        "health_stat": "health",
        "attributes": ["alpha", "beta", "gamma", "load"],
        "pools": [
            {"id": uid(105), "max": 1, "refresh": {"type": "on_turn_start"}},
            {"id": uid(106), "max": 3, "refresh": {"type": "on_rest", "value": uid(140)}},
            {"id": uid(107), "max": 2, "refresh": {"type": "on_rest", "value": uid(140)}}
        ],
        "abilities": [uid(103), uid(108)],
        "slots": [
            {"slot": "main_hand"},
            {"slot": "off_hand"},
            {"slot": "body", "capacity": 2}
        ],
        "item_totals": [
            {"stat": "load", "item_stat": "weight", "scope": "carried"}
        ],
        "options": [
            {
                "id": "drill",
                "name": "probe.drill",
                "tags": [],
                "grants": [{"type": "ability", "value": uid(108)}]
            }
        ],
        "rests": [
            {
                "id": uid(140),
                "name": "probe.rest.long",
                "seconds": 28800,
                "includes": [uid(141)],
                "requires": {
                    "type": "not",
                    "value": {"type": "has_tag", "value": "foes_near"}
                },
                "item_costs": [
                    {"item": {"type": "tag", "value": "ration"}, "amount": 1}
                ],
                "recovers": [
                    {"target": {"type": "stat", "value": "health"}}
                ],
                "grants": [uid(150)]
            },
            {
                "id": uid(141),
                "name": "probe.rest.short",
                "seconds": 3600,
                "costs": [{"pool": uid(107), "amount": 1}],
                "recovers": [
                    {
                        "target": {"type": "stat", "value": "health"},
                        "amount": {"type": "fixed", "value": 5}
                    }
                ]
            },
            {
                "id": uid(142),
                "name": "probe.rest.vigil",
                "seconds": 0,
                "grants": [uid(152)]
            },
            {
                "id": uid(143),
                "name": "probe.rest.attune",
                "seconds": 60,
                "item_costs": [
                    {
                        "item": {"type": "prefab", "value": uid(173)},
                        "amount": 1,
                        "charge": "charges"
                    }
                ],
                "removes": [uid(152)]
            },
            {
                "id": uid(144),
                "name": "probe.rest.strain",
                "seconds": 0,
                "costs": [{"pool": uid(106), "amount": 1}],
                "recovers": [
                    {
                        "target": {"type": "stat", "value": "health"},
                        "amount": {"type": "fixed", "value": -6}
                    }
                ]
            }
        ]
    })
}

fn drill_ability() -> Ability {
    parse(
        json!({
            "id": uid(108),
            "slug": "probe-drill",
            "name": "probe.drill",
            "dice": "1d6",
            "attribute": "alpha",
            "outcome_table": uid(109),
            "damage": [{"outcome": {"type": "success"}, "amount": 0}],
            "cost": 1,
            "extra_costs": [],
            "ends_turn": true,
            "defense": {"type": "actor_attribute"},
            "requires_target": true,
            "allow_self_target": false,
            "effect": uid(150)
        }),
        "drill ability",
    )
}

fn drill_table() -> OutcomeTable {
    parse(
        json!({
            "id": uid(109),
            "slug": "probe-table-drill",
            "name": "probe.table-drill",
            "bands": [{"min_margin": i64::MIN, "outcome": {"type": "success"}}],
            "natural_rules": []
        }),
        "drill table",
    )
}

fn effects() -> BTreeMap<Ulid, Effect> {
    let mut effects = BTreeMap::new();
    for value in [
        json!({
            "id": uid(150),
            "slug": "probe-effect-150",
            "name": "probe.effect-150",
            "aim": {"type": "slf"},
            "mod_type": "gear",
            "policy": {"type": "stack_all"},
            "modifiers": [
                {
                    "id": uid(160),
                    "target": {"type": "stat", "value": {"stat": "gamma"}},
                    "op": {"type": "add"},
                    "value": 1,
                    "priority": 0,
                    "name": null
                }
            ],
            "duration_rounds": 0,
            "lifetime": "until_rest"
        }),
        json!({
            "id": uid(151),
            "slug": "probe-effect-151",
            "name": "probe.effect-151",
            "aim": {"type": "slf"},
            "mod_type": "gear",
            "policy": {"type": "stack_all"},
            "modifiers": [
                {
                    "id": uid(161),
                    "target": {"type": "stat", "value": {"stat": "beta"}},
                    "op": {"type": "add"},
                    "value": 1,
                    "priority": 0,
                    "name": null,
                    "condition": {"type": "has_tag", "value": "probe"}
                }
            ],
            "duration_rounds": 0,
            "lifetime": "while_equipped"
        }),
        json!({
            "id": uid(152),
            "slug": "probe-effect-152",
            "name": "probe.effect-152",
            "aim": {"type": "slf"},
            "mod_type": "gear",
            "policy": {"type": "stack_all"},
            "modifiers": [
                {
                    "id": uid(162),
                    "target": {"type": "stat", "value": {"stat": "alpha"}},
                    "op": {"type": "add"},
                    "value": 2,
                    "priority": 0,
                    "name": null
                }
            ],
            "duration_rounds": 0,
            "lifetime": "permanent"
        }),
    ] {
        let effect: Effect = parse(value, "effect");
        effects.insert(effect.id, effect);
    }
    effects
}

/// The item prefabs of Fixture E.
pub fn items() -> BTreeMap<Ulid, Item> {
    let mut items = BTreeMap::new();
    for value in [
        json!({
            "id": uid(170),
            "slug": "probe-blade",
            "name": "probe.item-170",
            "stats": {"weight": fx_raw(3)},
            "tags": [],
            "equip": {
                "fits": ["main_hand"],
                "takes": ["off_hand"],
                "requires": {
                    "type": "stat",
                    "value": {"stat": "alpha", "op": "at_least", "value": 7}
                },
                "effects": [uid(151)],
                "abilities": [uid(108)]
            }
        }),
        json!({
            "id": uid(171),
            "slug": "probe-ration",
            "name": "probe.item-171",
            "stats": {},
            "tags": ["ration"]
        }),
        json!({
            "id": uid(172),
            "slug": "probe-mail",
            "name": "probe.item-172",
            "stats": {"weight": 688128},
            "tags": [],
            "equip": {"fits": ["body"]}
        }),
        json!({
            "id": uid(173),
            "slug": "probe-wand",
            "name": "probe.item-173",
            "stats": {"charges": fx_raw(3)},
            "tags": [],
            "equip": {"fits": ["main_hand"]}
        }),
        json!({
            "id": uid(174),
            "slug": "probe-buckler",
            "name": "probe.item-174",
            "stats": {},
            "tags": [],
            "equip": {"fits": ["off_hand"]}
        }),
        json!({
            "id": uid(175),
            "slug": "probe-cloak",
            "name": "probe.item-175",
            "stats": {},
            "tags": [],
            "equip": {"fits": ["back"]}
        }),
    ] {
        let item: Item = parse(value, "item");
        items.insert(item.id, item);
    }
    items
}

/// A's creature document with `inventory`, `equipped` and `tags`.
pub fn with_a(inventory: Vec<Ulid>, equipped: Vec<Ulid>, tags: Vec<String>) -> Creature {
    let inventory: Vec<String> = inventory.into_iter().map(|id| id.to_string()).collect();
    let mut value = json!({
        "id": uid(121),
        "slug": "probe-creature-a",
        "name": "probe.creature-a",
        "stats": {
            "alpha": fx_raw(8),
            "beta": fx_raw(6),
            "gamma": fx_raw(7),
            "health": fx_raw(10),
            "load": fx_raw(0)
        },
        "tags": tags,
        "faction": null,
        "inventory": inventory
    });
    if !equipped.is_empty() {
        let equipped: Vec<String> = equipped.into_iter().map(|id| id.to_string()).collect();
        value["equipped"] = json!(equipped);
    }
    parse(value, "with_a")
}

fn creature_b() -> Creature {
    parse(
        json!({
            "id": uid(122),
            "slug": "probe-creature-b",
            "name": "probe.creature-b",
            "stats": {
                "alpha": fx_raw(6),
                "beta": fx_raw(7),
                "gamma": fx_raw(5),
                "health": fx_raw(6),
                "load": fx_raw(0)
            },
            "tags": [],
            "faction": null,
            "inventory": []
        }),
        "creature B",
    )
}

/// Fixture E built from `Fixture::standard()` with its documents replaced.
pub fn fixture() -> Fixture {
    let mut fixture = Fixture::standard();
    fixture.ruleset = parse(ruleset_value(), "ruleset");
    fixture.abilities.insert(id(108), drill_ability());
    fixture.tables.insert(id(109), drill_table());
    fixture.effects = effects();
    fixture.creatures.insert(
        id(121),
        with_a(
            vec![id(170), id(171), id(171), id(173), id(174), id(175)],
            vec![id(170)],
            vec!["probe".to_owned()],
        ),
    );
    fixture.creatures.insert(id(122), creature_b());
    fixture
}

/// Every document of Fixture E: its ruleset, abilities, tables, effects,
/// items and creatures.
pub fn documents() -> Vec<Document> {
    let fixture = fixture();
    let mut documents = Vec::new();
    documents.push(Document::Ruleset(Box::new(fixture.ruleset.clone())));
    documents.extend(fixture.abilities.values().cloned().map(Document::Ability));
    documents.extend(fixture.tables.values().cloned().map(Document::OutcomeTable));
    documents.extend(fixture.effects.values().cloned().map(Document::Effect));
    documents.extend(items().values().cloned().map(Document::Item));
    documents.extend(fixture.creatures.values().cloned().map(Document::Creature));
    documents
}

/// The rules catalog of Fixture E.
pub fn catalog() -> RulesCatalog {
    let documents = documents();
    RulesCatalog::from_documents(documents.iter())
}

/// The built-in registry carrying Fixture E's catalog.
pub fn registry() -> OperationRegistry {
    OperationRegistry::builtins().with_rules(catalog())
}

/// A's sheet after registration of Fixture E's A, as JSON.
pub fn a_sheet() -> Value {
    json!({
        "inventory": [
            {
                "prefab": uid(170),
                "equipped": {
                    "slot": "main_hand",
                    "takes": ["off_hand"],
                    "effects": [uid(151)],
                    "abilities": [uid(108)]
                }
            },
            {"prefab": uid(171)},
            {"prefab": uid(171)},
            {"prefab": uid(173)},
            {"prefab": uid(174)},
            {"prefab": uid(175)}
        ]
    })
}

/// Writes `a_sheet()` and load 3 into `entity`'s record and reloads the world.
pub fn wear(world: &World, entity: EntityId) -> World {
    with_record(world, entity, |record| {
        record["sheet"] = a_sheet();
        record["attributes"][3][1] = json!(3);
    })
}
