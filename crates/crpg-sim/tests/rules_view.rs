//! T181: the rules view of a record (ADR-0039 A1.8).

#[allow(dead_code)]
mod support;

use std::fs;
use std::path::Path;

use crpg_core::{DeterministicRng, EntityId, Ulid};
use crpg_rules::{
    DiceExpr, Outcome, OutcomeBand, OutcomeTable, OutcomeTableId, RulesError, RulesErrorCode,
};
use crpg_sim::{
    record_view, roll_check, CheckError, EntityMeta, RecordCheck, RulesViewError, World,
    CHECK_ROLL_STREAM, COMBAT_ROLL_STREAM, COMBAT_ROLL_TAG,
};
use serde_json::{json, Value};

use support::{creature, draws, surface, Fixture};

fn source(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join(name);
    fs::read_to_string(&path).unwrap_or_else(|error| panic!("{} reads: {error}", path.display()))
}

/// Fixture F: `Fixture::standard()` plus derived `guard = alpha + 2`.
fn fixture_f() -> Fixture {
    let mut f = Fixture::standard();
    surface::add_derived(
        &mut f,
        "guard",
        surface::binary("add", surface::stat("alpha"), surface::lit(2)),
    );
    f
}

/// Record A: the fixture's creature A registered with no encounter.
fn record_a(f: &Fixture, seed: u64) -> (World, EntityId) {
    let mut world = World::new_in_area(seed, f.area);
    let a = f
        .register(&mut world, f.placement_a)
        .expect("record A registers");
    (world, a)
}

/// Table T: failure below margin zero, success at or above it.
fn table_t() -> OutcomeTable {
    OutcomeTable::new(
        OutcomeTableId(Ulid::from_u128(600)),
        vec![
            OutcomeBand {
                min_margin: i64::MIN,
                outcome: Outcome::Failure,
            },
            OutcomeBand {
                min_margin: 0,
                outcome: Outcome::Success,
            },
        ],
        vec![],
    )
    .expect("table T is valid")
}

/// Check K(dc, bonus): one d20 plus the named bonus stats against `dc`.
fn check_k(dc: i32, bonus: &[&str]) -> RecordCheck {
    RecordCheck {
        source: Ulid::from_u128(500),
        dice: "1d20".parse().expect("the dice parse"),
        natural_die: None,
        bonus_stats: bonus.iter().map(|name| (*name).to_owned()).collect(),
        dc,
        outcome_table: table_t(),
    }
}

/// `oracle(seed, n)`: the totals of `n` successive d20 draws on `check.roll`.
fn oracle(seed: u64, n: usize) -> Vec<i32> {
    let mut rng = DeterministicRng::from_seed(seed);
    let dice: DiceExpr = "1d20".parse().expect("the dice parse");
    (0..n)
        .map(|_| {
            dice.evaluate(&mut rng, CHECK_ROLL_STREAM)
                .expect("the stream is valid")
                .total
        })
        .collect()
}

/// `json(w)`.
fn json_of(world: &World) -> Value {
    serde_json::to_value(world).expect("the world serializes")
}

/// `json(w)` with the `check.roll` stream removed from `/rng/streams`.
fn minus_check_roll(mut value: Value) -> Value {
    if let Some(streams) = value
        .get_mut("rng")
        .and_then(|rng| rng.get_mut("streams"))
        .and_then(|streams| streams.as_object_mut())
    {
        streams.remove(CHECK_ROLL_STREAM);
    }
    value
}

/// Runs `roll_check` expecting a refusal and checks the world is byte-identical
/// with no `check.roll` stream created.
fn refused_unchanged(
    world: &mut World,
    ruleset: &crpg_data::Ruleset,
    entity: EntityId,
    check: &RecordCheck,
) -> CheckError {
    let before = serde_json::to_vec(&*world).expect("the world serializes");
    let error = roll_check(world, ruleset, entity, check).expect_err("the check is refused");
    assert_eq!(
        serde_json::to_vec(&*world).expect("the world serializes again"),
        before
    );
    assert!(!world.rng_mut().has_stream(CHECK_ROLL_STREAM));
    error
}

/// S1 (T181a, T181b): the action plan builds through the one view function
/// and the record view uses it too.
#[test]
fn the_plan_builds_through_the_view() {
    let plan = source("combat/plan.rs");
    assert!(
        plan.contains("entity_view("),
        "plan.rs must call entity_view"
    );
    assert!(
        !plan.contains("base_block("),
        "plan.rs must not build a base block"
    );
    assert!(
        !plan.contains("combatant_tags("),
        "plan.rs must not build tags"
    );
    assert!(
        !plan.contains("view_modifiers("),
        "plan.rs must not build modifiers"
    );
    let view = source("combat/view.rs");
    assert!(
        !view.contains("fn view_modifiers"),
        "view_modifiers is removed"
    );
    let start = source("combat/start.rs");
    assert!(
        start.contains("int_stats(ruleset)"),
        "start.rs must call int_stats"
    );
    let rules_view = source("combat/rules_view.rs");
    assert!(
        rules_view.contains("entity_view("),
        "rules_view.rs must call entity_view"
    );
    assert!(
        rules_view.contains("CHECK_ROLL_STREAM"),
        "rules_view.rs must name the check stream"
    );
    assert!(
        !rules_view.contains("COMBAT_ROLL_STREAM"),
        "rules_view.rs must not name the combat stream"
    );
}

/// S3 (B-8, B-10): a record's derived `Int` stat evaluates outside any
/// encounter without writing the world.
#[test]
fn a_record_derived_int_evaluates_outside_an_encounter() {
    let f = fixture_f();
    let (world, a) = record_a(&f, 7);
    assert!(world.combat().is_none());
    let before = serde_json::to_vec(&world).expect("the world serializes");
    let v = record_view(&world, a, &f.ruleset).expect("record A views");
    assert_eq!(v.entity(), a);
    assert_eq!(v.int("guard"), Ok(10));
    assert_eq!(v.int("alpha"), Ok(8));
    assert_eq!(v.int("beta"), Ok(6));
    assert_eq!(v.int("gamma"), Ok(7));
    assert_eq!(v.int("health"), Ok(10));
    let again = record_view(&world, a, &f.ruleset).expect("the same view again");
    assert_eq!(again.int("guard"), Ok(10));
    assert_eq!(again.int("alpha"), Ok(8));
    assert_eq!(again.int("beta"), Ok(6));
    assert_eq!(again.int("gamma"), Ok(7));
    assert_eq!(again.int("health"), Ok(10));
    assert_eq!(
        serde_json::to_vec(&world).expect("the world serializes again"),
        before
    );
    assert!(world.interners().tag(COMBAT_ROLL_TAG).is_none());
}

/// S4 (B-9, B-10, B-11): current health and own tags are read, dead records
/// included.
#[test]
fn the_view_reads_current_health_and_own_tags() {
    let mut f = fixture_f();
    surface::add_derived(
        &mut f,
        "vigour",
        surface::binary("add", surface::stat("health"), surface::stat("beta")),
    );
    let creature_a = f.creature_a;
    draws::set_tags(&mut f, creature_a, &["zed", "ant", "zed"]);
    let (world, a) = record_a(&f, 7);
    let w3 = creature::with_record(&world, a, |record| record["health"] = json!(3));
    let v = record_view(&w3, a, &f.ruleset).expect("the wounded record views");
    assert_eq!(v.int("health"), Ok(3));
    assert_eq!(v.int("vigour"), Ok(9));
    assert_eq!(v.int("guard"), Ok(10));
    assert!(v.has_tag("ant"));
    assert!(v.has_tag("zed"));
    assert!(!v.has_tag("hasted"));
    assert!(!v.has_tag(""));
    let w0 = creature::with_record(&world, a, |record| record["health"] = json!(0));
    let v0 = record_view(&w0, a, &f.ruleset).expect("the dead record views");
    assert_eq!(v0.int("health"), Ok(0));
    assert_eq!(v0.int("vigour"), Ok(6));
}

/// S5 (B-7): refusals, first failure wins, and the derived list is not
/// compared.
#[test]
fn record_view_refusals() {
    let f = fixture_f();
    let (w, ids) = f.start(1);
    assert_eq!(
        record_view(&w, ids[0], &f.ruleset).unwrap_err(),
        RulesViewError::Combatant { entity: ids[0] }
    );
    let mut other = f.ruleset.clone();
    other.id = Ulid::from_u128(999);
    assert_eq!(
        record_view(&w, ids[0], &other).unwrap_err(),
        RulesViewError::Combatant { entity: ids[0] }
    );

    let mut empty = World::new(7);
    let e = empty.spawn(EntityMeta {});
    assert_eq!(
        record_view(&empty, e, &f.ruleset).unwrap_err(),
        RulesViewError::NoRecord { entity: e }
    );

    let (world, a) = record_a(&f, 7);
    let mut renamed = f.ruleset.clone();
    renamed.id = Ulid::from_u128(999);
    assert_eq!(
        record_view(&world, a, &renamed).unwrap_err(),
        RulesViewError::RulesetMismatch { entity: a }
    );
    let mut extra = f.ruleset.clone();
    let declaration: crpg_data::StatDecl =
        serde_json::from_value(json!({"name": "delta", "kind": "int"}))
            .expect("the declaration parses");
    extra.stats.push(declaration);
    assert_eq!(
        record_view(&world, a, &extra).unwrap_err(),
        RulesViewError::RulesetMismatch { entity: a }
    );
    let mut spare_rules = f.ruleset.clone();
    let spare: crpg_data::StatDecl = serde_json::from_value(json!({
        "name": "spare",
        "kind": "int",
        "derived": surface::binary("add", surface::stat("alpha"), surface::lit(1))
    }))
    .expect("the derived declaration parses");
    spare_rules.stats.push(spare);
    let v = record_view(&world, a, &spare_rules).expect("a new derived stat is not a mismatch");
    assert_eq!(v.int("spare"), Ok(9));
}

/// S6 (B-10): unknown and failed stats are refused without hiding a base
/// stat's answer.
#[test]
fn int_refusals() {
    let f = fixture_f();
    let (world, a) = record_a(&f, 7);
    let v = record_view(&world, a, &f.ruleset).expect("record A views");
    assert_eq!(
        v.int("delta"),
        Err(RulesViewError::UnknownStat {
            stat: "delta".to_owned()
        })
    );
    assert_eq!(
        v.int(""),
        Err(RulesViewError::UnknownStat {
            stat: String::new()
        })
    );

    let mut with_fixed = fixture_f();
    surface::add_stat(&mut with_fixed, json!({"name": "weight", "kind": "fixed"}));
    let creature_a = with_fixed.creature_a;
    surface::set_stat(&mut with_fixed, creature_a, "weight", 1);
    let (world, a) = record_a(&with_fixed, 7);
    let v = record_view(&world, a, &with_fixed.ruleset).expect("the fixed-stat record views");
    assert_eq!(
        v.int("weight"),
        Err(RulesViewError::UnknownStat {
            stat: "weight".to_owned()
        })
    );

    let mut ratio_fixture = fixture_f();
    surface::add_derived(
        &mut ratio_fixture,
        "ratio",
        surface::binary("divide", surface::stat("alpha"), surface::stat("beta")),
    );
    let creature_a = ratio_fixture.creature_a;
    surface::set_stat(&mut ratio_fixture, creature_a, "beta", 0);
    let (world, a) = record_a(&ratio_fixture, 7);
    let v = record_view(&world, a, &ratio_fixture.ruleset).expect("the ratio record views");
    assert_eq!(
        v.int("ratio"),
        Err(RulesViewError::StatEvaluation {
            stat: "ratio".to_owned()
        })
    );
    assert_eq!(v.int("alpha"), Ok(8));
    assert_eq!(v.int("beta"), Ok(0));
}

/// The stream name is a durable id once saves and replays carry it.
#[test]
fn check_roll_stream_name_is_pinned() {
    assert_eq!(CHECK_ROLL_STREAM, "check.roll");
}

/// S7 (Errors): every refusal renders its pinned table text.
#[test]
fn errors_display() {
    let mut world = World::new(0);
    let entity = world.spawn(EntityMeta {});
    let cases = [
        (
            RulesViewError::Combatant { entity },
            "Combatant at rules_view/entity",
        ),
        (
            RulesViewError::NoRecord { entity },
            "NoRecord at rules_view/entity",
        ),
        (
            RulesViewError::RulesetMismatch { entity },
            "RulesetMismatch at rules_view/ruleset",
        ),
        (
            RulesViewError::UnknownStat {
                stat: "delta".to_owned(),
            },
            "UnknownStat at rules_view/stat",
        ),
        (
            RulesViewError::StatEvaluation {
                stat: "ratio".to_owned(),
            },
            "StatEvaluation at rules_view/stat",
        ),
    ];
    for (error, expected) in cases {
        assert_eq!(error.to_string(), expected);
    }
    let wrapped = CheckError::View(RulesViewError::NoRecord { entity });
    assert_eq!(wrapped.to_string(), "NoRecord at rules_view/entity");
    let error = RulesError {
        code: RulesErrorCode::InvalidResolution,
        location: "/resolution/actor".to_owned(),
        cycle: Vec::new(),
    };
    let resolution = CheckError::Resolution(error.clone());
    assert_eq!(
        resolution.to_string(),
        format!("Resolution at check: {error}")
    );
}

/// S8 (B-13, B-14): a check draws only on `check.roll` and moves no other
/// part of the world.
#[test]
fn a_check_draws_only_check_roll() {
    let f = fixture_f();
    let (mut world, a) = record_a(&f, 7);
    let before = json_of(&world);
    let r = roll_check(&mut world, &f.ruleset, a, &check_k(11, &[])).expect("the check resolves");
    let o = oracle(7, 1)[0];
    assert_eq!(r.actor.roll.as_ref().map(|roll| roll.total), Some(o));
    assert_eq!(r.actor.total, o);
    assert_eq!(r.against_value, 11);
    assert_eq!(r.margin, i64::from(o) - 11);
    let expected = if o >= 11 {
        Outcome::Success
    } else {
        Outcome::Failure
    };
    assert_eq!(r.decision.outcome, expected);
    assert!(before["rng"]["streams"].get(CHECK_ROLL_STREAM).is_none());
    assert_eq!(minus_check_roll(json_of(&world)), before);
    assert!(!world.rng_mut().has_stream(COMBAT_ROLL_STREAM));
    assert!(world.rng_mut().has_stream(CHECK_ROLL_STREAM));
    assert!(world.interners().tag(COMBAT_ROLL_TAG).is_none());
}

/// S9 (B-14, B-16): a check leaves `combat.roll` and later combat actions
/// untouched.
#[test]
fn a_check_leaves_combat_roll_untouched() {
    let mut f = fixture_f();
    creature::add_outsider(&mut f, 113, 123);
    let mut world = World::new_in_area(9, f.area);
    draws::start_into(&f, &mut world).expect("the encounter starts");
    let o = f
        .register(&mut world, Ulid::from_u128(113))
        .expect("the outsider registers");
    let active_other = |world: &World| -> (EntityId, EntityId) {
        let active = world
            .combat()
            .expect("an encounter is active")
            .active
            .expect("a turn is active");
        let other = world
            .combatants()
            .iter()
            .map(|(id, _)| id)
            .find(|&id| id != active)
            .expect("a second combatant");
        (active, other)
    };
    let (x, y) = active_other(&world);
    surface::act(&mut world, x, f.ability, y);
    assert!(world.rng_mut().has_stream(COMBAT_ROLL_STREAM));
    let mut control = world.clone();
    let r = roll_check(&mut world, &f.ruleset, o, &check_k(11, &[])).expect("the check resolves");
    assert_eq!(r.actor.total, oracle(9, 1)[0]);
    assert_eq!(
        json_of(&world)["rng"]["streams"]["combat.roll"],
        json_of(&control)["rng"]["streams"]["combat.roll"]
    );
    assert_eq!(minus_check_roll(json_of(&world)), json_of(&control));
    let (actor, target) = active_other(&world);
    let world_outcome = surface::act(&mut world, actor, f.ability, target);
    let control_outcome = surface::act(&mut control, actor, f.ability, target);
    assert_eq!(world_outcome, control_outcome);
    assert_eq!(minus_check_roll(json_of(&world)), json_of(&control));
}

/// S10 (B-13 (2)-(3)): bonus stats add to the roll in order and repeat.
#[test]
fn bonus_stats_add_to_the_roll() {
    let f = fixture_f();
    let (mut world, a) = record_a(&f, 7);
    let r = roll_check(&mut world, &f.ruleset, a, &check_k(11, &["alpha", "guard"]))
        .expect("the check resolves");
    let o = oracle(7, 1)[0];
    assert_eq!(r.actor.total, o + 18);
    assert_eq!(r.margin, i64::from(o) + 7);

    let (mut world, a) = record_a(&f, 7);
    let r = roll_check(&mut world, &f.ruleset, a, &check_k(11, &["alpha", "alpha"]))
        .expect("the repeated check resolves");
    assert_eq!(r.actor.total, o + 16);
    assert_eq!(r.decision.outcome, Outcome::Success);
}

/// S11 (B-13, B-15): every refusal leaves the world byte-identical and
/// creates no stream.
#[test]
fn check_refusals_change_nothing() {
    let f = fixture_f();
    let (mut started, ids) = f.start(1);
    let error = refused_unchanged(&mut started, &f.ruleset, ids[0], &check_k(11, &[]));
    assert_eq!(
        error,
        CheckError::View(RulesViewError::Combatant { entity: ids[0] })
    );

    let (mut world, a) = record_a(&f, 7);
    let error = refused_unchanged(&mut world, &f.ruleset, a, &check_k(11, &["delta"]));
    assert_eq!(
        error,
        CheckError::View(RulesViewError::UnknownStat {
            stat: "delta".to_owned()
        })
    );
    let mut natural = check_k(11, &["delta"]);
    natural.natural_die = Some(1);
    let error = refused_unchanged(&mut world, &f.ruleset, a, &natural);
    assert_eq!(
        error,
        CheckError::View(RulesViewError::UnknownStat {
            stat: "delta".to_owned()
        })
    );

    let mut ratio_fixture = fixture_f();
    surface::add_derived(
        &mut ratio_fixture,
        "ratio",
        surface::binary("divide", surface::stat("alpha"), surface::stat("beta")),
    );
    let creature_a = ratio_fixture.creature_a;
    surface::set_stat(&mut ratio_fixture, creature_a, "beta", 0);
    let (mut ratio_world, a) = record_a(&ratio_fixture, 7);
    let error = refused_unchanged(
        &mut ratio_world,
        &ratio_fixture.ruleset,
        a,
        &check_k(11, &["ratio"]),
    );
    assert_eq!(
        error,
        CheckError::View(RulesViewError::StatEvaluation {
            stat: "ratio".to_owned()
        })
    );

    let mut natural_die = check_k(11, &[]);
    natural_die.natural_die = Some(1);
    let error = refused_unchanged(&mut world, &f.ruleset, a, &natural_die);
    match error {
        CheckError::Resolution(error) => assert_eq!(error.code, RulesErrorCode::InvalidResolution),
        other => panic!("expected a resolution refusal, got {other:?}"),
    }
}

/// S12 (B-16): checks continue their own stream regardless of other streams.
#[test]
fn checks_continue_their_own_stream() {
    let f = fixture_f();
    let (mut world, a) = record_a(&f, 7);
    let o = oracle(7, 2);
    let first =
        roll_check(&mut world, &f.ruleset, a, &check_k(11, &[])).expect("the first check resolves");
    let second = roll_check(&mut world, &f.ruleset, a, &check_k(11, &[]))
        .expect("the second check resolves");
    assert_eq!(first.actor.total, o[0]);
    assert_eq!(second.actor.total, o[1]);

    let (mut world, a) = record_a(&f, 7);
    let _ = world.rng_mut().stream("other").next_u32();
    let r =
        roll_check(&mut world, &f.ruleset, a, &check_k(11, &[])).expect("the first check resolves");
    assert_eq!(r.actor.total, oracle(7, 1)[0]);
}
