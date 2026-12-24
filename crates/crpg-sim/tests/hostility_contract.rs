//! T183a contract tests (ADR-0039 A3.6, F0r): the hostility predicate, its
//! wire form, carriage into the combat definition, unchanged no-relations
//! bytes, and `opposed`, from the contract alone (H1-H10).

#[allow(dead_code)]
mod support;

use crpg_core::{Fx16_16, Ulid};
use crpg_data::EngageTriggerWire;
use crpg_sim::{
    end_encounter, engagement_due, fight_is_live, history_hash, opposed, side_of,
    start_encounter_in_mode, state_hash, EncounterMode, EntityMeta, Hostility, NavRevision, Side,
    World, HOSTILE_BELOW,
};
use serde_json::json;
use support::creature::{add_outsider, enlist};
use support::rt::make_lethal;
use support::surface::{always_success, set_stat_raw};
use support::{uid, Fixture};

const ORDER_ERROR: &str = "hostility entries must be strictly ascending by (from, to)";

const LEGACY_KEYS: [&str; 15] = [
    "encounter",
    "ruleset",
    "ability",
    "dice",
    "attribute",
    "health_stat",
    "attribute_names",
    "damage",
    "cost",
    "requires_target",
    "allow_self_target",
    "outcome_table",
    "pool_id",
    "pool_max",
    "pool_refresh",
];

fn f1() -> Ulid {
    Ulid::from_u128(131)
}

fn f2() -> Ulid {
    Ulid::from_u128(132)
}

fn f3() -> Ulid {
    Ulid::from_u128(133)
}

fn pl(value: u128) -> Ulid {
    Ulid::from_u128(value)
}

fn peace(x: Ulid, y: Ulid) -> Hostility {
    Hostility::new([(x, y, 0), (y, x, 0)])
}

fn oneway(x: Ulid, y: Ulid) -> Hostility {
    Hostility::new([(x, y, 0)])
}

/// `Fixture::standard()` with every roll a success and lethal damage, plus C
/// (placement 113, creature 123, initiative 8).
fn three() -> Fixture {
    let mut fx = Fixture::standard();
    always_success(&mut fx);
    make_lethal(&mut fx, 99);
    add_outsider(&mut fx, 113, 123);
    enlist(&mut fx, 113, 8);
    fx
}

/// Sets the authored faction of creature `creature` (121 A, 122 B, 123 C,
/// 124 the fourth).
fn faction(fx: &mut Fixture, creature: u128, which: Ulid) {
    fx.creatures
        .get_mut(&pl(creature))
        .expect("the creature exists")
        .faction = Some(which);
}

/// Factions: A and C in F1, B in F2.
fn ac_vs_b(fx: &mut Fixture) {
    faction(fx, 121, f1());
    faction(fx, 123, f1());
    faction(fx, 122, f2());
}

fn wire_entry(from: Ulid, to: Ulid, disposition: i32) -> String {
    format!(r#"{{"from":"{from}","to":"{to}","disposition":{disposition}}}"#)
}

fn decode_hostility(text: &str) -> Result<Hostility, serde_json::Error> {
    serde_json::from_str::<Hostility>(text)
}

fn decode_error(text: &str) -> String {
    decode_hostility(text)
        .expect_err("the hostility list is refused")
        .to_string()
}

fn object_keys(value: &serde_json::Value) -> Vec<String> {
    let mut keys: Vec<String> = value
        .as_object()
        .expect("an object")
        .keys()
        .cloned()
        .collect();
    keys.sort();
    keys
}

#[test]
fn the_rule_on_tables_contract() {
    assert_eq!(HOSTILE_BELOW, 0);
    let mut world = World::new(7);
    let e1 = world.spawn(EntityMeta {});
    let e2 = world.spawn(EntityMeta {});

    let empty = Hostility::default();
    assert!(empty.is_empty());
    assert_eq!(empty.disposition(f1(), f2()), None);
    assert!(empty.regards_hostile(f1(), f2()));
    assert!(empty.opposed(Side::Faction(f1()), Side::Faction(f2())));
    assert!(empty.opposed(Side::Faction(f1()), Side::Alone(e1)));
    assert!(empty.opposed(Side::Alone(e1), Side::Faction(f1())));
    assert!(empty.opposed(Side::Alone(e1), Side::Alone(e2)));
    assert!(!empty.opposed(Side::Faction(f1()), Side::Faction(f1())));
    assert!(!empty.opposed(Side::Alone(e1), Side::Alone(e1)));

    let one = oneway(f1(), f2());
    assert_eq!(one.disposition(f1(), f2()), Some(0));
    assert!(!one.regards_hostile(f1(), f2()));
    assert!(one.regards_hostile(f2(), f1()));
    assert!(one.opposed(Side::Faction(f1()), Side::Faction(f2())));
    assert!(one.opposed(Side::Faction(f2()), Side::Faction(f1())));

    let both = peace(f1(), f2());
    assert!(!both.regards_hostile(f1(), f2()));
    assert!(!both.regards_hostile(f2(), f1()));
    assert!(!both.opposed(Side::Faction(f1()), Side::Faction(f2())));
    assert!(!both.opposed(Side::Faction(f2()), Side::Faction(f1())));
    assert!(both.opposed(Side::Alone(e1), Side::Faction(f1())));

    let positive = Hostility::new([(f1(), f2(), 5), (f2(), f1(), 7)]);
    assert!(!positive.regards_hostile(f1(), f2()));
    assert!(!positive.regards_hostile(f2(), f1()));
    assert!(!positive.opposed(Side::Faction(f1()), Side::Faction(f2())));
    assert!(!positive.opposed(Side::Faction(f2()), Side::Faction(f1())));

    let mixed = Hostility::new([(f1(), f2(), -1), (f2(), f1(), 5)]);
    assert!(mixed.regards_hostile(f1(), f2()));
    assert!(!mixed.regards_hostile(f2(), f1()));
    assert!(mixed.opposed(Side::Faction(f1()), Side::Faction(f2())));
    assert!(mixed.opposed(Side::Faction(f2()), Side::Faction(f1())));

    let zero_and_negative = Hostility::new([(f1(), f2(), 0), (f2(), f1(), -1)]);
    assert!(zero_and_negative.opposed(Side::Faction(f1()), Side::Faction(f2())));
    assert!(zero_and_negative.opposed(Side::Faction(f2()), Side::Faction(f1())));

    let maximum = Hostility::new([(f1(), f2(), i32::MAX), (f2(), f1(), i32::MAX)]);
    assert!(!maximum.opposed(Side::Faction(f1()), Side::Faction(f2())));
    assert!(!maximum.opposed(Side::Faction(f2()), Side::Faction(f1())));
    let minimum = Hostility::new([(f1(), f2(), i32::MIN), (f2(), f1(), 0)]);
    assert!(minimum.opposed(Side::Faction(f1()), Side::Faction(f2())));
    assert!(minimum.opposed(Side::Faction(f2()), Side::Faction(f1())));

    let self_relation = Hostility::new([(f1(), f1(), -1)]);
    assert!(!self_relation.opposed(Side::Faction(f1()), Side::Faction(f1())));
}

#[test]
fn first_entry_wins_and_the_wire_ascends_contract() {
    let h = Hostility::new([(f2(), f1(), 5), (f1(), f2(), 0), (f1(), f2(), -5)]);
    assert_eq!(h.disposition(f1(), f2()), Some(0));
    assert_eq!(h.disposition(f2(), f1()), Some(5));
    assert_eq!(h.disposition(f1(), f1()), None);
    let expected = format!(
        "[{},{}]",
        wire_entry(f1(), f2(), 0),
        wire_entry(f2(), f1(), 5)
    );
    assert_eq!(
        serde_json::to_string(&h).expect("the table serializes"),
        expected
    );
    assert_eq!(Hostility::new(Vec::new()), Hostility::default());
    assert_eq!(
        serde_json::to_string(&Hostility::default()).expect("the empty table serializes"),
        "[]"
    );
}

#[test]
fn decode_refuses_an_unordered_list_contract() {
    assert_eq!(
        decode_hostility("[]").expect("the empty list decodes"),
        Hostility::default()
    );
    let h = Hostility::new([(f2(), f1(), 5), (f1(), f2(), 0), (f1(), f2(), -5)]);
    let text = format!(
        "[{},{}]",
        wire_entry(f1(), f2(), 0),
        wire_entry(f2(), f1(), 5)
    );
    assert_eq!(decode_hostility(&text).expect("the H2 text decodes"), h);

    let reversed = format!(
        "[{},{}]",
        wire_entry(f2(), f1(), 5),
        wire_entry(f1(), f2(), 0)
    );
    assert!(decode_error(&reversed).contains(ORDER_ERROR));

    let duplicate = format!(
        "[{},{}]",
        wire_entry(f1(), f2(), 0),
        wire_entry(f1(), f2(), 1)
    );
    assert!(decode_error(&duplicate).contains(ORDER_ERROR));

    let extra = format!(
        r#"[{{"from":"{}","to":"{}","disposition":0,"x":1}}]"#,
        f1(),
        f2()
    );
    assert!(decode_error(&extra).contains("unknown field"));

    let missing = format!(r#"[{{"from":"{}","to":"{}"}}]"#, f1(), f2());
    assert!(decode_error(&missing).contains("missing field"));

    let shared = format!(
        "[{},{},{}]",
        wire_entry(f1(), f2(), 0),
        wire_entry(f1(), f3(), 1),
        wire_entry(f2(), f1(), 2)
    );
    let shared_table = Hostility::new([(f1(), f2(), 0), (f1(), f3(), 1), (f2(), f1(), 2)]);
    assert_eq!(
        decode_hostility(&shared).expect("ascending shared from decodes"),
        shared_table
    );
    assert_eq!(
        serde_json::to_string(&shared_table).expect("the table serializes"),
        shared
    );

    let descending_to = format!(
        "[{},{}]",
        wire_entry(f1(), f3(), 1),
        wire_entry(f1(), f2(), 0)
    );
    assert!(decode_error(&descending_to).contains(ORDER_ERROR));
}

#[test]
fn no_relations_keep_todays_bytes_contract() {
    let mut fx = three();
    ac_vs_b(&mut fx);
    assert!(fx.hostility.is_none());
    let (w0, _) = fx.start(1);
    let bytes0 = serde_json::to_vec(&w0).expect("the world serializes");
    assert!(!std::str::from_utf8(&bytes0)
        .expect("the save is text")
        .contains("\"hostility\""));
    let hash0 = state_hash(&w0);

    fx.hostility = Some(Hostility::default());
    let (w1, _) = fx.start(1);
    assert_eq!(
        serde_json::to_vec(&w1).expect("the world serializes"),
        bytes0
    );
    assert_eq!(state_hash(&w1), hash0);

    fx.hostility = Some(Hostility::new(Vec::new()));
    let (w2, _) = fx.start(1);
    assert_eq!(
        serde_json::to_vec(&w2).expect("the world serializes"),
        bytes0
    );
    assert_eq!(state_hash(&w2), hash0);

    let reloaded: World = serde_json::from_slice(&bytes0).expect("the bytes load");
    assert_eq!(reloaded, w0);

    fx.hostility = None;
    let (history_none, _) = fx
        .start_history(1, EncounterMode::TurnBased)
        .expect("the history starts");
    fx.hostility = Some(Hostility::default());
    let (history_some, _) = fx
        .start_history(1, EncounterMode::TurnBased)
        .expect("the history starts");
    assert_eq!(history_hash(&history_some), history_hash(&history_none));
}

#[test]
fn both_way_relations_stop_two_factions_opposing_contract() {
    let mut fx = three();
    faction(&mut fx, 121, f1());
    faction(&mut fx, 122, f2());
    faction(&mut fx, 123, f3());

    fx.hostility = Some(peace(f1(), f2()));
    let (w, ids) = fx.start(1);
    let (a, b, c) = (ids[0], ids[1], ids[2]);
    assert!(!opposed(&w, a, b));
    assert!(!opposed(&w, b, a));
    assert!(opposed(&w, a, c));
    assert!(opposed(&w, c, a));
    assert!(opposed(&w, b, c));
    assert!(opposed(&w, c, b));
    assert!(!opposed(&w, a, a));
    assert_eq!(side_of(&w, a), Some(Side::Faction(f1())));
    assert_eq!(side_of(&w, b), Some(Side::Faction(f2())));
    assert!(fight_is_live(&w));

    fx.hostility = Some(Hostility::new([(f1(), f2(), 5), (f2(), f1(), 7)]));
    let (w, ids) = fx.start(1);
    let (a, b, c) = (ids[0], ids[1], ids[2]);
    assert!(!opposed(&w, a, b));
    assert!(!opposed(&w, b, a));
    assert!(opposed(&w, a, c));
    assert!(opposed(&w, c, a));
    assert!(opposed(&w, b, c));
    assert!(opposed(&w, c, b));
    assert!(!opposed(&w, a, a));
    assert_eq!(side_of(&w, a), Some(Side::Faction(f1())));
    assert_eq!(side_of(&w, b), Some(Side::Faction(f2())));
    assert!(fight_is_live(&w));

    fx.hostility = None;
    let (w, ids) = fx.start(1);
    assert!(opposed(&w, ids[0], ids[1]));
}

#[test]
fn one_way_relations_still_oppose_contract() {
    let mut fx = three();
    faction(&mut fx, 121, f1());
    faction(&mut fx, 122, f2());
    faction(&mut fx, 123, f3());

    let tables = [
        oneway(f1(), f2()),
        oneway(f2(), f1()),
        Hostility::new([(f1(), f2(), 5), (f2(), f1(), -1)]),
        Hostility::new([(f1(), f2(), -1), (f2(), f1(), 0)]),
    ];
    for table in tables {
        fx.hostility = Some(table);
        let (w, ids) = fx.start(1);
        assert!(opposed(&w, ids[0], ids[1]));
        assert!(opposed(&w, ids[1], ids[0]));
    }

    fx.hostility = Some(peace(f1(), f2()));
    let (w, ids) = fx.start(1);
    assert!(!opposed(&w, ids[0], ids[1]));
}

#[test]
fn same_named_factions_stay_two_sides_contract() {
    let mut fx = three();
    faction(&mut fx, 121, f1());
    faction(&mut fx, 122, f2());
    for creature in [121, 122] {
        fx.creatures
            .get_mut(&pl(creature))
            .expect("the creature exists")
            .name = "same.name".to_owned();
    }

    let (w, ids) = fx.start(1);
    let (a, b) = (ids[0], ids[1]);
    assert_eq!(side_of(&w, a), Some(Side::Faction(f1())));
    assert_eq!(side_of(&w, b), Some(Side::Faction(f2())));
    assert_ne!(side_of(&w, a), side_of(&w, b));
    assert!(opposed(&w, a, b));

    fx.hostility = Some(peace(f1(), f2()));
    let (w, ids) = fx.start(1);
    let (a, b) = (ids[0], ids[1]);
    assert_eq!(side_of(&w, a), Some(Side::Faction(f1())));
    assert_eq!(side_of(&w, b), Some(Side::Faction(f2())));
    assert!(!opposed(&w, a, b));

    fx.hostility = None;
    faction(&mut fx, 122, f1());
    let (w, ids) = fx.start(1);
    assert!(!opposed(&w, ids[0], ids[1]));
}

#[test]
fn the_definition_carries_the_table_contract() {
    let fixture = || {
        let mut fx = Fixture::standard();
        faction(&mut fx, 121, f1());
        faction(&mut fx, 122, f2());
        fx
    };

    let plain = fixture();
    let (w0, ids0) = plain.start(1);
    let definition0 = serde_json::to_value(&w0.combat().expect("encounter").definition)
        .expect("the definition serializes");
    let mut expected0: Vec<String> = LEGACY_KEYS.iter().map(|key| (*key).to_owned()).collect();
    expected0.sort();
    assert_eq!(
        object_keys(&definition0),
        expected0,
        "exactly the 15 legacy keys"
    );
    let hash0 = state_hash(&w0);

    let mut fx = fixture();
    fx.hostility = Some(peace(f1(), f2()));
    let (w, _) = fx.start(1);
    assert_eq!(
        w.combat().expect("encounter").definition.hostility,
        peace(f1(), f2())
    );
    let definition = serde_json::to_value(&w.combat().expect("encounter").definition)
        .expect("the definition serializes");
    let mut expected: Vec<String> = LEGACY_KEYS.iter().map(|key| (*key).to_owned()).collect();
    for key in ["abilities", "pools", "effects", "hostility"] {
        expected.push(key.to_owned());
    }
    expected.sort();
    assert_eq!(object_keys(&definition), expected);
    let expected_hostility = json!([
        {"from": f1().to_string(), "to": f2().to_string(), "disposition": 0},
        {"from": f2().to_string(), "to": f1().to_string(), "disposition": 0}
    ]);
    assert_eq!(definition["hostility"], expected_hostility);

    let save = serde_json::to_string(&w).expect("the world serializes");
    let loaded: World = serde_json::from_str(&save).expect("the world loads");
    assert_eq!(loaded, w);
    assert_eq!(state_hash(&loaded), state_hash(&w));
    assert_ne!(state_hash(&w), hash0);

    let mut legacy = serde_json::to_value(&w0).expect("the world serializes");
    legacy["combat"]["definition"]["hostility"] = expected_hostility.clone();
    let loaded: World = serde_json::from_value(legacy).expect("the legacy arm keeps hostility");
    assert_eq!(
        loaded.combat().expect("encounter").definition.hostility,
        peace(f1(), f2())
    );
    assert!(!opposed(&loaded, ids0[0], ids0[1]));

    let mut reversed = serde_json::to_value(&w0).expect("the world serializes");
    reversed["combat"]["definition"]["hostility"] = json!([
        {"from": f2().to_string(), "to": f1().to_string(), "disposition": 0},
        {"from": f1().to_string(), "to": f2().to_string(), "disposition": 0}
    ]);
    let error = serde_json::from_value::<World>(reversed)
        .expect_err("a reversed list is refused")
        .to_string();
    assert!(error.contains(ORDER_ERROR), "{error}");

    let shared = Hostility::new([(f1(), f2(), 0), (f1(), f3(), 1), (f2(), f1(), 2)]);
    fx.hostility = Some(shared);
    let (ws, _) = fx.start(1);
    let shared_save = serde_json::to_string(&ws).expect("the world serializes");
    let loaded: World = serde_json::from_str(&shared_save).expect("the world loads");
    assert_eq!(loaded, ws);
    assert_eq!(state_hash(&loaded), state_hash(&ws));
    let value = serde_json::to_value(&ws).expect("the world serializes");
    let expected_shared = json!([
        {"from": f1().to_string(), "to": f2().to_string(), "disposition": 0},
        {"from": f1().to_string(), "to": f3().to_string(), "disposition": 1},
        {"from": f2().to_string(), "to": f1().to_string(), "disposition": 2}
    ]);
    assert_eq!(value["combat"]["definition"]["hostility"], expected_shared);

    let mut swapped = serde_json::to_value(&ws).expect("the world serializes");
    swapped["combat"]["definition"]["hostility"]
        .as_array_mut()
        .expect("a hostility list")
        .swap(0, 1);
    let error = serde_json::from_value::<World>(swapped)
        .expect_err("a swapped list is refused")
        .to_string();
    assert!(error.contains(ORDER_ERROR), "{error}");
}

const METRE: i32 = 65_536;

fn rev() -> NavRevision {
    NavRevision::of_bytes(b"mesh-a")
}

fn set_position(fx: &mut Fixture, placement: u128, position: [Fx16_16; 3]) {
    fx.placements
        .get_mut(&pl(placement))
        .expect("the placement exists")
        .0
        .transform
        .position = position;
}

/// The movement edits of `engage.rs`'s `movable()`.
fn movable() -> Fixture {
    let mut fx = Fixture::standard();
    let mut ruleset = serde_json::to_value(&fx.ruleset).expect("the ruleset serializes");
    ruleset["stats"]
        .as_array_mut()
        .expect("stats")
        .push(json!({"name": "pace", "kind": "fixed"}));
    ruleset["pools"]
        .as_array_mut()
        .expect("pools")
        .push(json!({"id": uid(106), "max": 6, "refresh": {"type": "on_turn_start"}}));
    ruleset["movement"] = json!({"speed": {"type": "stat", "value": "pace"},
        "turn": {"pool": uid(106), "step": {"type": "constant", "value": 98304}, "step_cost": 1}});
    fx.ruleset = serde_json::from_value(ruleset).expect("the ruleset loads");
    set_stat_raw(&mut fx, pl(121), "pace", METRE);
    set_stat_raw(&mut fx, pl(122), "pace", METRE / 2);
    set_position(
        &mut fx,
        112,
        [Fx16_16::from_int(10), Fx16_16::ZERO, Fx16_16::ZERO],
    );
    fx
}

/// `engage.rs`'s `move_rt()`.
fn move_rt() -> Fixture {
    let mut fx = movable();
    fx.ruleset.round_ticks = Some(4);
    faction(&mut fx, 121, f1());
    faction(&mut fx, 122, f2());
    fx.encounter.engage = Some(vec![EngageTriggerWire::Proximity {
        distance: Fx16_16::from_raw(2 * METRE),
    }]);
    fx
}

/// `engage.rs`'s `move_rt_with_far_c()`.
fn move_rt_with_far_c() -> Fixture {
    let mut fx = move_rt();
    add_outsider(&mut fx, 113, 123);
    enlist(&mut fx, 113, 8);
    for name in ["alpha", "beta", "gamma"] {
        set_stat_raw(&mut fx, pl(123), name, 5 * METRE);
    }
    set_stat_raw(&mut fx, pl(123), "health", 4 * METRE);
    set_stat_raw(&mut fx, pl(123), "pace", METRE);
    faction(&mut fx, 123, f2());
    set_position(
        &mut fx,
        113,
        [Fx16_16::ZERO, Fx16_16::ZERO, Fx16_16::from_int(50)],
    );
    fx
}

fn start_real_time(fx: &Fixture) -> World {
    let mut world = World::new(7);
    world.bind_nav(rev());
    fx.with_spec(|spec| start_encounter_in_mode(&mut world, spec, EncounterMode::RealTime))
        .expect("the real-time start");
    world
}

#[test]
fn engagement_reads_the_table_contract() {
    let mut fx = move_rt_with_far_c();
    faction(&mut fx, 123, f3());
    set_position(
        &mut fx,
        112,
        [Fx16_16::from_int(2), Fx16_16::ZERO, Fx16_16::ZERO],
    );
    fx.ruleset.round_ticks = Some(4);
    fx.encounter.engage = Some(vec![EngageTriggerWire::Proximity {
        distance: Fx16_16::from_raw(131_072),
    }]);

    let cases = [
        ("default", Hostility::default(), true),
        ("oneway(f1, f2)", oneway(f1(), f2()), true),
        ("oneway(f2, f1)", oneway(f2(), f1()), true),
        ("peace(f1, f2)", peace(f1(), f2()), false),
    ];
    for (name, table, expected_due) in cases {
        fx.hostility = Some(table);
        let world = start_real_time(&fx);
        assert!(fight_is_live(&world), "{name}: the fight stays live");
        assert_eq!(
            engagement_due(&world),
            expected_due,
            "{name}: engagement_due"
        );
    }
}

#[test]
fn records_and_no_encounter_contract() {
    for (hostility, expected_hostile) in [(Some(peace(f1(), f2())), false), (None, true)] {
        let mut fx = three();
        faction(&mut fx, 121, f1());
        faction(&mut fx, 122, f2());
        add_outsider(&mut fx, 114, 124);
        faction(&mut fx, 124, f1());
        fx.hostility = hostility;
        let mut world = World::new(1);
        let record = fx
            .register(&mut world, pl(114))
            .expect("the record registers");
        fx.with_spec(|spec| start_encounter_in_mode(&mut world, spec, EncounterMode::TurnBased))
            .expect("the turn-based start");
        let b = world
            .combatants()
            .iter()
            .find(|(_, state)| state.placement() == pl(112))
            .map(|(id, _)| id)
            .expect("B is a combatant");
        assert!(world.creatures().get(record).is_some(), "R stays a record");
        assert_eq!(opposed(&world, record, b), expected_hostile);
    }

    let mut fx = three();
    faction(&mut fx, 121, f1());
    faction(&mut fx, 122, f2());
    fx.hostility = Some(peace(f1(), f2()));
    let (mut world, ids) = fx.start(1);
    let (a, b) = (ids[0], ids[1]);
    end_encounter(&mut world).expect("the release");
    assert!(world.combat().is_none());
    assert_eq!(
        world.creatures().get(a).expect("A is a record").faction(),
        Some(f1())
    );
    assert_eq!(
        world.creatures().get(b).expect("B is a record").faction(),
        Some(f2())
    );
    assert!(opposed(&world, a, b));
}
