//! T183a: the hostility predicate in the sim (ADR-0039 A3.6, AT14 clauses 1 to 4;
//! contract A-1 to A-7; tests H1 to H10).
//!
//! The standard three-combatant fixture is used throughout: C (initiative 8)
//! acts before B (9) before A (10). Factions are set on creatures 121 (A), 122
//! (B), 123 (C) and 124 (the record R). Every expected value is worked out by
//! hand from the contract, never read from a run.

#[allow(dead_code)]
mod support;

use crpg_core::{EntityId, Fx16_16, Ulid};
use crpg_data::EngageTriggerWire;
use crpg_sim::{
    end_encounter, engagement_due, fight_is_live, history_hash, opposed, side_of,
    start_encounter_in_mode, state_hash, EncounterMode, EntityMeta, Hostility, NavRevision, Side,
    World, HOSTILE_BELOW,
};
use serde_json::json;
use support::creature::{add_outsider, enlist, try_with_json, with_json};
use support::rt::bytes_of;
use support::surface::{always_success, set_stat_raw};
use support::{uid, Fixture};

const ORDER_TEXT: &str = "hostility entries must be strictly ascending by (from, to)";
const METRE: i32 = 65_536;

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

#[allow(non_snake_case)]
fn F(faction: Ulid) -> Side {
    Side::Faction(faction)
}

#[allow(non_snake_case)]
fn A(entity: EntityId) -> Side {
    Side::Alone(entity)
}

fn peace(x: Ulid, y: Ulid) -> Hostility {
    Hostility::new([(x, y, 0), (y, x, 0)])
}

fn oneway(x: Ulid, y: Ulid) -> Hostility {
    Hostility::new([(x, y, 0)])
}

/// `Fixture::standard()` with every roll a success, plus C (placement 113,
/// creature 123, initiative 8).
fn three() -> Fixture {
    let mut fx = Fixture::standard();
    always_success(&mut fx);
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

/// Factions: A in F1, B in F2, C in F3.
fn a_b_c(fx: &mut Fixture) {
    faction(fx, 121, f1());
    faction(fx, 122, f2());
    faction(fx, 123, f3());
}

fn e1_e2() -> (EntityId, EntityId) {
    let mut w = World::new(7);
    let e1 = w.spawn(EntityMeta {});
    let e2 = w.spawn(EntityMeta {});
    (e1, e2)
}

/// The wire text of `entries` in the order given.
fn wire(entries: &[(Ulid, Ulid, i32)]) -> String {
    let items: Vec<String> = entries
        .iter()
        .map(|(from, to, disposition)| {
            format!(r#"{{"from":"{from}","to":"{to}","disposition":{disposition}}}"#)
        })
        .collect();
    format!("[{}]", items.join(","))
}

fn peace_json() -> serde_json::Value {
    json!([
        {"from": f1().to_string(), "to": f2().to_string(), "disposition": 0},
        {"from": f2().to_string(), "to": f1().to_string(), "disposition": 0}
    ])
}

#[test]
fn h1_the_rule_on_tables() {
    let (e1, e2) = e1_e2();
    assert_eq!(HOSTILE_BELOW, 0);

    let table = Hostility::default();
    assert!(table.is_empty());
    assert_eq!(table.disposition(f1(), f2()), None);
    assert!(table.regards_hostile(f1(), f2()));
    assert!(table.opposed(F(f1()), F(f2())));
    assert!(table.opposed(F(f1()), A(e1)));
    assert!(table.opposed(A(e1), F(f1())));
    assert!(table.opposed(A(e1), A(e2)));
    assert!(!table.opposed(F(f1()), F(f1())));
    assert!(!table.opposed(A(e1), A(e1)));

    let table = oneway(f1(), f2());
    assert!(!table.is_empty());
    assert_eq!(table.disposition(f1(), f2()), Some(0));
    assert!(!table.regards_hostile(f1(), f2()));
    assert!(table.regards_hostile(f2(), f1()));
    assert!(table.opposed(F(f1()), F(f2())));
    assert!(table.opposed(F(f2()), F(f1())));

    let table = peace(f1(), f2());
    assert!(!table.opposed(F(f1()), F(f2())));
    assert!(!table.opposed(F(f2()), F(f1())));
    assert!(table.opposed(A(e1), F(f1())));
    assert!(table.opposed(F(f1()), A(e1)));

    let table = Hostility::new([(f1(), f2(), 5), (f2(), f1(), 7)]);
    assert!(!table.opposed(F(f1()), F(f2())));
    assert!(!table.opposed(F(f2()), F(f1())));

    let table = Hostility::new([(f1(), f2(), -1), (f2(), f1(), 5)]);
    assert!(table.regards_hostile(f1(), f2()));
    assert!(!table.regards_hostile(f2(), f1()));
    assert!(table.opposed(F(f1()), F(f2())));
    assert!(table.opposed(F(f2()), F(f1())));

    let table = Hostility::new([(f1(), f2(), 0), (f2(), f1(), -1)]);
    assert!(table.opposed(F(f1()), F(f2())));
    assert!(table.opposed(F(f2()), F(f1())));

    let table = Hostility::new([(f1(), f2(), i32::MAX), (f2(), f1(), i32::MAX)]);
    assert!(!table.opposed(F(f1()), F(f2())));
    let table = Hostility::new([(f1(), f2(), i32::MIN), (f2(), f1(), 0)]);
    assert!(table.opposed(F(f1()), F(f2())));
    assert!(table.opposed(F(f2()), F(f1())));

    let table = Hostility::new([(f1(), f1(), -1)]);
    assert!(!table.opposed(F(f1()), F(f1())));
}

#[test]
fn h2_first_entry_wins_and_the_wire_ascends() {
    let h = Hostility::new([(f2(), f1(), 5), (f1(), f2(), 0), (f1(), f2(), -5)]);
    assert_eq!(h.disposition(f1(), f2()), Some(0));
    assert_eq!(h.disposition(f2(), f1()), Some(5));
    assert_eq!(h.disposition(f1(), f1()), None);
    assert_eq!(
        serde_json::to_string(&h).expect("the table serializes"),
        format!(
            r#"[{{"from":"{}","to":"{}","disposition":0}},{{"from":"{}","to":"{}","disposition":5}}]"#,
            f1(),
            f2(),
            f2(),
            f1()
        )
    );
    assert_eq!(Hostility::new(Vec::new()), Hostility::default());
    assert_eq!(
        serde_json::to_string(&Hostility::default()).expect("the empty table serializes"),
        "[]"
    );
}

#[test]
fn h3_decode_refuses_an_unordered_list() {
    let h = Hostility::new([(f2(), f1(), 5), (f1(), f2(), 0)]);
    let ascending = wire(&[(f1(), f2(), 0), (f2(), f1(), 5)]);
    assert_eq!(
        serde_json::from_str::<Hostility>("[]").expect("the empty list loads"),
        Hostility::default()
    );
    assert_eq!(
        serde_json::from_str::<Hostility>(&ascending).expect("the ascending list loads"),
        h
    );

    let reversed = wire(&[(f2(), f1(), 5), (f1(), f2(), 0)]);
    let error = serde_json::from_str::<Hostility>(&reversed).expect_err("a reversed list");
    assert!(error.to_string().contains(ORDER_TEXT), "{error}");

    let duplicate = wire(&[(f1(), f2(), 0), (f1(), f2(), 1)]);
    let error = serde_json::from_str::<Hostility>(&duplicate).expect_err("a duplicate");
    assert!(error.to_string().contains(ORDER_TEXT), "{error}");

    let extra = format!(
        r#"[{{"from":"{}","to":"{}","disposition":0,"x":1}}]"#,
        f1(),
        f2()
    );
    let error = serde_json::from_str::<Hostility>(&extra).expect_err("an extra field");
    assert!(error.to_string().contains("unknown field"), "{error}");

    let missing = format!(r#"[{{"from":"{}","to":"{}"}}]"#, f1(), f2());
    let error = serde_json::from_str::<Hostility>(&missing).expect_err("a missing field");
    assert!(error.to_string().contains("missing field"), "{error}");

    // The check compares the whole (from, to) pair, not `from` alone.
    let shared = wire(&[(f1(), f2(), 0), (f1(), f3(), 1), (f2(), f1(), 2)]);
    let loaded = serde_json::from_str::<Hostility>(&shared).expect("a shared from loads");
    assert_eq!(
        loaded,
        Hostility::new([(f1(), f2(), 0), (f1(), f3(), 1), (f2(), f1(), 2)])
    );
    assert_eq!(
        serde_json::to_string(&loaded).expect("the table serializes"),
        shared
    );
    let descending = wire(&[(f1(), f3(), 1), (f1(), f2(), 0)]);
    let error = serde_json::from_str::<Hostility>(&descending).expect_err("to descends");
    assert!(error.to_string().contains(ORDER_TEXT), "{error}");
}

#[test]
fn h4_no_relations_keep_todays_bytes() {
    let mut fx = three();
    ac_vs_b(&mut fx);
    let (w0, _) = fx.start(1);
    let b0 = serde_json::to_vec(&w0).expect("the world serializes");
    let text = String::from_utf8(b0.clone()).expect("the bytes are text");
    assert!(
        !text.contains("\"hostility\""),
        "an empty table is not written"
    );

    fx.hostility = Some(Hostility::default());
    let (w1, _) = fx.start(1);
    assert_eq!(bytes_of(&w1), b0);
    assert_eq!(state_hash(&w1), state_hash(&w0));

    fx.hostility = Some(Hostility::new(Vec::new()));
    let (w2, _) = fx.start(1);
    assert_eq!(bytes_of(&w2), b0);
    assert_eq!(state_hash(&w2), state_hash(&w0));

    fx.hostility = None;
    let (h0, _) = fx
        .start_history(1, EncounterMode::TurnBased)
        .expect("the history starts");
    fx.hostility = Some(Hostility::default());
    let (h1, _) = fx
        .start_history(1, EncounterMode::TurnBased)
        .expect("the history starts");
    assert_eq!(history_hash(&h0), history_hash(&h1));

    let back: World = serde_json::from_slice(&b0).expect("the world reloads");
    assert_eq!(back, w0);
}

#[test]
fn h5_both_way_relations_stop_two_factions_opposing() {
    for table in [
        peace(f1(), f2()),
        Hostility::new([(f1(), f2(), 5), (f2(), f1(), 7)]),
    ] {
        let mut fx = three();
        a_b_c(&mut fx);
        fx.hostility = Some(table);
        let (w, ids) = fx.start(1);
        let (a, b, c) = (ids[0], ids[1], ids[2]);
        assert!(!opposed(&w, a, b));
        assert!(!opposed(&w, b, a));
        assert!(opposed(&w, a, c));
        assert!(opposed(&w, c, a));
        assert!(opposed(&w, b, c));
        assert!(opposed(&w, c, b));
        assert!(!opposed(&w, a, a));
        assert_eq!(side_of(&w, a), Some(F(f1())));
        assert_eq!(side_of(&w, b), Some(F(f2())));
        assert!(fight_is_live(&w), "C stands");
    }

    // Control: the default table opposes A and B.
    let mut fx = three();
    a_b_c(&mut fx);
    let (w, ids) = fx.start(1);
    assert!(opposed(&w, ids[0], ids[1]));
}

#[test]
fn h6_one_way_relations_still_oppose() {
    let tables = [
        oneway(f1(), f2()),
        oneway(f2(), f1()),
        Hostility::new([(f1(), f2(), 5), (f2(), f1(), -1)]),
        Hostility::new([(f1(), f2(), -1), (f2(), f1(), 0)]),
    ];
    for table in tables {
        let mut fx = three();
        a_b_c(&mut fx);
        fx.hostility = Some(table.clone());
        let (w, ids) = fx.start(1);
        assert!(opposed(&w, ids[0], ids[1]), "{table:?}");
        assert!(opposed(&w, ids[1], ids[0]), "{table:?}");
    }

    // Control: peace in both directions does not oppose.
    let mut fx = three();
    a_b_c(&mut fx);
    fx.hostility = Some(peace(f1(), f2()));
    let (w, ids) = fx.start(1);
    assert!(!opposed(&w, ids[0], ids[1]));
}

#[test]
fn h7_same_named_factions_stay_two_sides() {
    let mut fx = three();
    faction(&mut fx, 121, f1());
    faction(&mut fx, 122, f2());
    for creature in [121, 122] {
        fx.creatures
            .get_mut(&pl(creature))
            .expect("the creature exists")
            .name = "same.name".to_string();
    }

    let (w, ids) = fx.start(1);
    let (a, b) = (ids[0], ids[1]);
    assert_eq!(side_of(&w, a), Some(F(f1())));
    assert_eq!(side_of(&w, b), Some(F(f2())));
    assert_ne!(side_of(&w, a), side_of(&w, b));
    assert!(opposed(&w, a, b));

    fx.hostility = Some(peace(f1(), f2()));
    let (w, ids) = fx.start(1);
    let (a, b) = (ids[0], ids[1]);
    assert_eq!(side_of(&w, a), Some(F(f1())));
    assert_eq!(side_of(&w, b), Some(F(f2())));
    assert!(!opposed(&w, a, b));

    // One faction for both: one side, never opposed.
    faction(&mut fx, 122, f1());
    fx.hostility = None;
    let (w, ids) = fx.start(1);
    assert!(!opposed(&w, ids[0], ids[1]));
}

#[test]
fn h8_the_definition_carries_the_table() {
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
    let mut fx = Fixture::standard();
    faction(&mut fx, 121, f1());
    faction(&mut fx, 122, f2());

    // Default: exactly the 15 legacy keys.
    let (w0, ids) = fx.start(1);
    let (a, b) = (ids[0], ids[1]);
    let definition0 = serde_json::to_value(&w0.combat().expect("encounter").definition)
        .expect("the definition serializes");
    let mut got: Vec<&str> = definition0
        .as_object()
        .expect("an object")
        .keys()
        .map(String::as_str)
        .collect();
    got.sort_unstable();
    let mut want = LEGACY_KEYS.to_vec();
    want.sort_unstable();
    assert_eq!(got, want, "exactly the 15 legacy keys");

    // Peace: the 15 plus abilities, pools, effects and hostility.
    fx.hostility = Some(peace(f1(), f2()));
    let (w1, _) = fx.start(1);
    let state = w1.combat().expect("encounter");
    assert_eq!(state.definition.hostility, peace(f1(), f2()));
    let definition1 = serde_json::to_value(&state.definition).expect("it serializes");
    let object = definition1.as_object().expect("an object");
    assert_eq!(object.len(), 19);
    for key in LEGACY_KEYS
        .iter()
        .chain(["abilities", "pools", "effects", "hostility"].iter())
    {
        assert!(object.contains_key(*key), "{key}");
    }
    assert_eq!(definition1["hostility"], peace_json());
    let back: World = serde_json::from_value(serde_json::to_value(&w1).expect("it serializes"))
        .expect("the world reloads");
    assert_eq!(back, w1);
    assert_eq!(state_hash(&back), state_hash(&w1));
    assert_ne!(state_hash(&w1), state_hash(&w0));

    // Legacy arm: a legacy-shaped save with a `hostility` key keeps the table.
    let loaded = with_json(&w0, |save| {
        save["combat"]["definition"]["hostility"] = peace_json();
    });
    assert_eq!(
        loaded.combat().expect("encounter").definition.hostility,
        peace(f1(), f2())
    );
    assert!(!opposed(&loaded, a, b));
    let error = try_with_json(&w0, |save| {
        let mut reversed = peace_json();
        reversed.as_array_mut().expect("an array").reverse();
        save["combat"]["definition"]["hostility"] = reversed;
    })
    .expect_err("a reversed list is refused");
    assert!(error.contains(ORDER_TEXT), "{error}");

    // Shared `from` in a world.
    let shared = Hostility::new([(f1(), f2(), 0), (f1(), f3(), 1), (f2(), f1(), 2)]);
    fx.hostility = Some(shared.clone());
    let (w2, _) = fx.start(1);
    let value = serde_json::to_value(&w2).expect("the world serializes");
    assert_eq!(
        value["combat"]["definition"]["hostility"],
        json!([
            {"from": f1().to_string(), "to": f2().to_string(), "disposition": 0},
            {"from": f1().to_string(), "to": f3().to_string(), "disposition": 1},
            {"from": f2().to_string(), "to": f1().to_string(), "disposition": 2}
        ])
    );
    let back: World = serde_json::from_value(value).expect("the world reloads");
    assert_eq!(back, w2);
    assert_eq!(state_hash(&back), state_hash(&w2));
    let error = try_with_json(&w2, |save| {
        let list = save["combat"]["definition"]["hostility"]
            .as_array_mut()
            .expect("an array");
        list.swap(0, 1);
    })
    .expect_err("a swapped list is refused");
    assert!(error.contains(ORDER_TEXT), "{error}");
}

/// A-5: a non-legacy definition (it has an engage rule) writes `hostility`
/// only when the table is non-empty.
#[test]
fn h8b_a_non_legacy_definition_skips_an_empty_table() {
    let mut fx = Fixture::standard();
    fx.encounter.engage = Some(vec![EngageTriggerWire::Proximity {
        distance: Fx16_16::from_raw(METRE),
    }]);
    let keys = |fx: &Fixture| {
        let (w, _) = fx.start(1);
        let value = serde_json::to_value(&w.combat().expect("encounter").definition)
            .expect("the definition serializes");
        value
            .as_object()
            .expect("an object")
            .keys()
            .cloned()
            .collect::<Vec<String>>()
    };
    assert!(!keys(&fx).iter().any(|key| key == "hostility"));
    fx.hostility = Some(Hostility::default());
    assert!(!keys(&fx).iter().any(|key| key == "hostility"));
    fx.hostility = Some(peace(f1(), f2()));
    assert!(keys(&fx).iter().any(|key| key == "hostility"));
}

/// `engage.rs`'s `movable()`, without the placement move: the standard
/// two-combatant fixture with a pace stat, a movement pool and a `movement`
/// block.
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
    fx
}

fn set_position(fx: &mut Fixture, placement: u128, position: [Fx16_16; 3]) {
    fx.placements
        .get_mut(&pl(placement))
        .expect("the placement exists")
        .0
        .transform
        .position = position;
}

/// `engage.rs`'s `move_rt_with_far_c()` with B at 2 m and C (a mover 50 m
/// away) in `f3`.
fn near_pair_far_c() -> Fixture {
    let mut fx = movable();
    fx.ruleset.round_ticks = Some(4);
    faction(&mut fx, 121, f1());
    faction(&mut fx, 122, f2());
    fx.encounter.engage = Some(vec![EngageTriggerWire::Proximity {
        distance: Fx16_16::from_raw(2 * METRE),
    }]);
    set_position(
        &mut fx,
        112,
        [Fx16_16::from_int(2), Fx16_16::ZERO, Fx16_16::ZERO],
    );
    add_outsider(&mut fx, 113, 123);
    enlist(&mut fx, 113, 8);
    for name in ["alpha", "beta", "gamma"] {
        set_stat_raw(&mut fx, pl(123), name, 5 * METRE);
    }
    set_stat_raw(&mut fx, pl(123), "health", 4 * METRE);
    set_stat_raw(&mut fx, pl(123), "pace", METRE);
    faction(&mut fx, 123, f3());
    set_position(
        &mut fx,
        113,
        [Fx16_16::ZERO, Fx16_16::ZERO, Fx16_16::from_int(50)],
    );
    fx
}

#[test]
fn h9_engagement_reads_the_table() {
    let cases = [
        (Hostility::default(), true),
        (oneway(f1(), f2()), true),
        (oneway(f2(), f1()), true),
        (peace(f1(), f2()), false),
    ];
    for (table, due) in cases {
        let mut fx = near_pair_far_c();
        fx.hostility = Some(table.clone());
        let mut w = World::new(7);
        w.bind_nav(NavRevision::of_bytes(b"mesh-a"));
        fx.with_spec(|spec| start_encounter_in_mode(&mut w, spec, EncounterMode::RealTime))
            .expect("the real-time start");
        assert!(fight_is_live(&w), "C stands opposed: {table:?}");
        assert_eq!(engagement_due(&w), due, "{table:?}");
    }
}

#[test]
fn h10_records_and_no_encounter() {
    // A record during an encounter.
    let mut fx = three();
    faction(&mut fx, 121, f1());
    faction(&mut fx, 122, f2());
    add_outsider(&mut fx, 114, 124);
    faction(&mut fx, 124, f1());
    for (table, expected) in [(Some(peace(f1(), f2())), false), (None, true)] {
        fx.hostility = table;
        let mut w = World::new(1);
        let r = fx.register(&mut w, pl(114)).expect("the record registers");
        fx.with_spec(|spec| start_encounter_in_mode(&mut w, spec, EncounterMode::TurnBased))
            .expect("the turn-based start");
        assert!(w.creatures().get(r).is_some(), "R stays a record");
        let b = w
            .combatants()
            .iter()
            .map(|(id, _)| id)
            .nth(1)
            .expect("B is the second combatant");
        assert_eq!(side_of(&w, b), Some(F(f2())));
        assert_eq!(opposed(&w, r, b), expected);
    }

    // No encounter: today's `a != b`.
    let mut fx = three();
    faction(&mut fx, 121, f1());
    faction(&mut fx, 122, f2());
    fx.hostility = Some(peace(f1(), f2()));
    let (mut w, ids) = fx.start(1);
    let (a, b) = (ids[0], ids[1]);
    assert!(!opposed(&w, a, b), "at peace during the encounter");
    end_encounter(&mut w).expect("the release");
    assert!(w.combat().is_none());
    assert_eq!(w.creatures().get(a).expect("A").faction(), Some(f1()));
    assert_eq!(w.creatures().get(b).expect("B").faction(), Some(f2()));
    assert!(opposed(&w, a, b), "outside an encounter the table is gone");
}
