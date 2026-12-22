//! T181 two-keys contract tests: the rules view of a creature record and the
//! out-of-encounter check, written from `tasks/T181.md` alone and checked
//! through the public `crpg-sim` API (S1 reads source text).

#[allow(dead_code)]
mod support;

use crpg_core::{DeterministicRng, EntityId, Ulid};
use crpg_rules::{
    DiceExpr, Outcome, OutcomeBand, OutcomeTable, OutcomeTableId, ResolutionResult, RulesErrorCode,
};
use crpg_sim::{
    record_view, roll_check, CheckError, EntityMeta, RecordCheck, RulesViewError, World,
    CHECK_ROLL_STREAM, COMBAT_ROLL_STREAM, COMBAT_ROLL_TAG,
};
use serde_json::{json, Value};
use support::creature;
use support::draws;
use support::surface::{self, binary, lit, stat};
use support::Fixture;

fn u(n: u128) -> Ulid {
    Ulid::from_u128(n)
}

/// Fixture F: the standard fixture plus the derived `guard = alpha + 2`.
fn fixture_f() -> Fixture {
    let mut f = Fixture::standard();
    surface::add_derived(&mut f, "guard", binary("add", stat("alpha"), lit(2)));
    f
}

/// Record A: a creature record in a world with no encounter.
fn record_a(f: &Fixture, seed: u64) -> (World, EntityId) {
    let mut world = World::new_in_area(seed, f.area);
    let a = f.register(&mut world, f.placement_a).unwrap();
    (world, a)
}

/// Table T: failure below margin zero, success from zero.
fn table_t() -> OutcomeTable {
    OutcomeTable::new(
        OutcomeTableId(u(600)),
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
    .unwrap()
}

/// Check K(dc, bonus).
fn k(dc: i32, bonus: &[&str]) -> RecordCheck {
    RecordCheck {
        source: u(500),
        dice: "1d20".parse::<DiceExpr>().unwrap(),
        natural_die: None,
        bonus_stats: bonus.iter().map(|s| (*s).to_owned()).collect(),
        dc,
        outcome_table: table_t(),
    }
}

/// The totals of `n` successive `1d20` evaluations on the check stream.
fn oracle(seed: u64, n: usize) -> Vec<i32> {
    let mut rng = DeterministicRng::from_seed(seed);
    let dice: DiceExpr = "1d20".parse().unwrap();
    (0..n)
        .map(|_| dice.evaluate(&mut rng, CHECK_ROLL_STREAM).unwrap().total)
        .collect()
}

fn json_of(world: &World) -> Value {
    serde_json::to_value(world).expect("the world serializes")
}

fn bytes_of(world: &World) -> Vec<u8> {
    serde_json::to_vec(world).expect("the world serializes")
}

/// `json(w)` with the key `check.roll` removed from `/rng/streams`.
fn minus_check(mut value: Value) -> Value {
    let streams = value["rng"]["streams"]
        .as_object_mut()
        .expect("the streams are a JSON object");
    streams.remove("check.roll");
    value
}

fn src(relative: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(relative);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

// ---------------------------------------------------------------- S1

#[test]
fn the_plan_builds_through_the_view() {
    let plan = src("src/combat/plan.rs");
    assert!(plan.contains("entity_view("), "the plan calls entity_view");
    for banned in ["base_block(", "combatant_tags(", "view_modifiers("] {
        assert!(!plan.contains(banned), "plan.rs still contains {banned}");
    }
    let view = src("src/combat/view.rs");
    assert!(
        !view.contains("fn view_modifiers"),
        "view_modifiers is removed"
    );
    let start = src("src/combat/start.rs");
    assert!(start.contains("int_stats(ruleset)"));
    let rules_view = src("src/combat/rules_view.rs");
    assert!(rules_view.contains("entity_view("));
    assert!(rules_view.contains("CHECK_ROLL_STREAM"));
    assert!(!rules_view.contains("COMBAT_ROLL_STREAM"));
}

// ---------------------------------------------------------------- S3

#[test]
fn a_record_derived_int_evaluates_outside_an_encounter() {
    let f = fixture_f();
    let (world, a) = record_a(&f, 7);
    assert!(world.combat().is_none());
    let before = bytes_of(&world);

    let read = |world: &World| {
        let v = record_view(world, a, &f.ruleset).expect("the record is viewable");
        assert_eq!(v.entity(), a);
        ["guard", "alpha", "beta", "gamma", "health"].map(|name| v.int(name))
    };
    let expected = [Ok(10), Ok(8), Ok(6), Ok(7), Ok(10)];
    assert_eq!(read(&world), expected);
    assert_eq!(read(&world), expected, "a second view gives the same");

    assert_eq!(bytes_of(&world), before, "a view writes nothing");
    assert!(world.interners().tag(COMBAT_ROLL_TAG).is_none());
}

// ---------------------------------------------------------------- S4

#[test]
fn the_view_reads_current_health_and_own_tags() {
    let mut f = fixture_f();
    surface::add_derived(
        &mut f,
        "vigour",
        binary("add", stat("health"), stat("beta")),
    );
    let creature_a = f.creature_a;
    draws::set_tags(&mut f, creature_a, &["zed", "ant", "zed"]);
    let (world, a) = record_a(&f, 7);

    let w3 = creature::with_record(&world, a, |r| r["health"] = json!(3));
    let v = record_view(&w3, a, &f.ruleset).unwrap();
    assert_eq!(v.int("health"), Ok(3));
    assert_eq!(v.int("vigour"), Ok(9));
    assert_eq!(v.int("guard"), Ok(10));
    assert!(v.has_tag("ant"));
    assert!(v.has_tag("zed"));
    assert!(!v.has_tag("hasted"));
    assert!(!v.has_tag(""));

    let w0 = creature::with_record(&world, a, |r| r["health"] = json!(0));
    let v = record_view(&w0, a, &f.ruleset).expect("a dead record is viewable");
    assert_eq!(v.int("health"), Ok(0));
    assert_eq!(v.int("vigour"), Ok(6));

    // The unedited record reads its own current (here full) health.
    let v = record_view(&world, a, &f.ruleset).unwrap();
    assert_eq!(v.int("health"), Ok(10));
    assert_eq!(v.int("vigour"), Ok(16));
}

// ---------------------------------------------------------------- S5

#[test]
fn record_view_refusals() {
    let f = fixture_f();

    // (a) a combatant, also under a ruleset that would mismatch.
    let (w, ids) = f.start(1);
    assert_eq!(
        record_view(&w, ids[0], &f.ruleset).err(),
        Some(RulesViewError::Combatant { entity: ids[0] })
    );
    let mut other = f.ruleset.clone();
    other.id = u(999);
    assert_eq!(
        record_view(&w, ids[0], &other).err(),
        Some(RulesViewError::Combatant { entity: ids[0] })
    );

    // (b) an entity with no record.
    let mut world = World::new_in_area(7, f.area);
    let e = world.spawn(EntityMeta {});
    assert_eq!(
        record_view(&world, e, &f.ruleset).err(),
        Some(RulesViewError::NoRecord { entity: e })
    );

    // (c) another ruleset id.
    let (world, a) = record_a(&f, 7);
    assert_eq!(
        record_view(&world, a, &other).err(),
        Some(RulesViewError::RulesetMismatch { entity: a })
    );

    // (d) an extra attribute-like stat the record does not carry.
    let mut more = f.ruleset.clone();
    more.stats
        .push(serde_json::from_value(json!({"name": "delta", "kind": "int"})).unwrap());
    assert_eq!(
        record_view(&world, a, &more).err(),
        Some(RulesViewError::RulesetMismatch { entity: a })
    );

    // (e) an extra derived stat is not a mismatch.
    let mut derived = f.ruleset.clone();
    derived.stats.push(
        serde_json::from_value(json!({
            "name": "spare", "kind": "int",
            "derived": binary("add", stat("alpha"), lit(1))
        }))
        .unwrap(),
    );
    let v = record_view(&world, a, &derived).expect("a later derived stat is no mismatch");
    assert_eq!(v.int("spare"), Ok(9));
}

// ---------------------------------------------------------------- S6

#[test]
fn int_refusals() {
    let f = fixture_f();
    let (world, a) = record_a(&f, 7);
    let v = record_view(&world, a, &f.ruleset).unwrap();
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

    // A fixed-kind stat is not an `Int` stat.
    let mut fixed = fixture_f();
    surface::add_stat(&mut fixed, json!({"name": "weight", "kind": "fixed"}));
    let creature_a = fixed.creature_a;
    surface::set_stat(&mut fixed, creature_a, "weight", 1);
    let (world, a) = record_a(&fixed, 7);
    let v = record_view(&world, a, &fixed.ruleset).unwrap();
    assert_eq!(
        v.int("weight"),
        Err(RulesViewError::UnknownStat {
            stat: "weight".to_owned()
        })
    );

    // A failed query is an evaluation error, not an unknown stat.
    let (world, a) = ratio_world();
    let ruleset = ratio_fixture().ruleset;
    let v = record_view(&world, a, &ruleset).unwrap();
    assert_eq!(
        v.int("ratio"),
        Err(RulesViewError::StatEvaluation {
            stat: "ratio".to_owned()
        })
    );
    assert_eq!(v.int("alpha"), Ok(8));
    assert_eq!(v.int("beta"), Ok(0));
}

fn ratio_fixture() -> Fixture {
    let mut f = fixture_f();
    surface::add_derived(
        &mut f,
        "ratio",
        binary("divide", stat("alpha"), stat("beta")),
    );
    let creature_a = f.creature_a;
    surface::set_stat(&mut f, creature_a, "beta", 0);
    f
}

fn ratio_world() -> (World, EntityId) {
    let f = ratio_fixture();
    record_a(&f, 7)
}

// ---------------------------------------------------------------- S7

#[test]
fn errors_display() {
    let entity = World::new(1).spawn(EntityMeta {});
    assert_eq!(
        RulesViewError::Combatant { entity }.to_string(),
        "Combatant at rules_view/entity"
    );
    assert_eq!(
        RulesViewError::NoRecord { entity }.to_string(),
        "NoRecord at rules_view/entity"
    );
    assert_eq!(
        RulesViewError::RulesetMismatch { entity }.to_string(),
        "RulesetMismatch at rules_view/ruleset"
    );
    assert_eq!(
        RulesViewError::UnknownStat { stat: "x".into() }.to_string(),
        "UnknownStat at rules_view/stat"
    );
    assert_eq!(
        RulesViewError::StatEvaluation { stat: "x".into() }.to_string(),
        "StatEvaluation at rules_view/stat"
    );
    assert_eq!(
        CheckError::View(RulesViewError::NoRecord { entity }).to_string(),
        "NoRecord at rules_view/entity"
    );

    // A genuine resolution error: a natural selector past the dice count.
    let f = fixture_f();
    let (mut world, a) = record_a(&f, 7);
    let mut check = k(11, &[]);
    check.natural_die = Some(1);
    let error = roll_check(&mut world, &f.ruleset, a, &check).unwrap_err();
    let CheckError::Resolution(inner) = &error else {
        panic!("expected a resolution refusal, got {error:?}");
    };
    assert_eq!(error.to_string(), format!("Resolution at check: {}", inner));
    assert!(error.to_string().starts_with("Resolution at check: "));
    let _: &dyn std::error::Error = &error;
}

// ---------------------------------------------------------------- S8

#[test]
fn a_check_draws_only_check_roll() {
    let f = fixture_f();
    let (mut world, a) = record_a(&f, 7);
    let before = json_of(&world);
    assert!(before["rng"]["streams"].get("check.roll").is_none());

    let r = roll_check(&mut world, &f.ruleset, a, &k(11, &[])).expect("the check resolves");
    let o = oracle(7, 1)[0];
    assert_eq!(r.actor.roll.as_ref().expect("the actor rolled").total, o);
    assert_eq!(r.actor.total, o);
    assert_eq!(r.against_value, 11);
    assert_eq!(r.margin, i64::from(o) - 11);
    let expected = if o >= 11 {
        Outcome::Success
    } else {
        Outcome::Failure
    };
    assert_eq!(r.decision.outcome, expected);

    assert_eq!(minus_check(json_of(&world)), before);
    assert!(!world.rng_mut().has_stream(COMBAT_ROLL_STREAM));
    assert!(world.rng_mut().has_stream(CHECK_ROLL_STREAM));
    assert!(world.interners().tag(COMBAT_ROLL_TAG).is_none());
}

// ---------------------------------------------------------------- S9

#[test]
fn a_check_leaves_combat_roll_untouched() {
    let mut f = fixture_f();
    creature::add_outsider(&mut f, 113, 123);
    let mut world = World::new_in_area(9, f.area);
    draws::start_into(&f, &mut world).expect("the encounter starts");
    let o = f.register(&mut world, u(113)).unwrap();

    let x = world.combat().unwrap().active.expect("an active combatant");
    let y = world
        .combatants()
        .iter()
        .map(|(id, _)| id)
        .find(|id| *id != x)
        .expect("another combatant");
    surface::act(&mut world, x, f.ability, y);
    assert!(world.rng_mut().has_stream(COMBAT_ROLL_STREAM));

    let mut control = world.clone();
    let r = roll_check(&mut world, &f.ruleset, o, &k(11, &[])).expect("a bystander may check");
    assert_eq!(r.actor.total, oracle(9, 1)[0]);
    assert_eq!(
        json_of(&world)["rng"]["streams"]["combat.roll"],
        json_of(&control)["rng"]["streams"]["combat.roll"]
    );
    assert_eq!(minus_check(json_of(&world)), json_of(&control));

    // Later combat draws are unmoved: the next combatant acts in both.
    let next = world.combat().unwrap().active.expect("a new active");
    assert_eq!(control.combat().unwrap().active, Some(next));
    let other = world
        .combatants()
        .iter()
        .map(|(id, _)| id)
        .find(|id| *id != next)
        .unwrap();
    let in_world = surface::act(&mut world, next, f.ability, other);
    let in_control = surface::act(&mut control, next, f.ability, other);
    assert_eq!(in_world, in_control);
    assert_eq!(minus_check(json_of(&world)), json_of(&control));
}

// ---------------------------------------------------------------- S10

#[test]
fn bonus_stats_add_to_the_roll() {
    let f = fixture_f();
    let o = oracle(7, 1)[0];

    let (mut world, a) = record_a(&f, 7);
    let r = roll_check(&mut world, &f.ruleset, a, &k(11, &["alpha", "guard"])).unwrap();
    assert_eq!(r.actor.total, o + 18);
    assert_eq!(r.margin, i64::from(o) + 7);

    let (mut world, a) = record_a(&f, 7);
    let r = roll_check(&mut world, &f.ruleset, a, &k(11, &["alpha", "alpha"])).unwrap();
    assert_eq!(r.actor.total, o + 16);
    assert_eq!(r.decision.outcome, Outcome::Success);
}

// ---------------------------------------------------------------- S11

/// Runs `check` on `entity` and proves the refusal changed nothing.
fn refused(
    mut world: World,
    ruleset: &crpg_data::Ruleset,
    entity: EntityId,
    check: &RecordCheck,
) -> CheckError {
    let before = bytes_of(&world);
    let error = roll_check(&mut world, ruleset, entity, check)
        .expect_err("the check is refused")
        .clone();
    assert_eq!(bytes_of(&world), before, "a refusal changes nothing");
    assert!(!world.rng_mut().has_stream(CHECK_ROLL_STREAM));
    error
}

#[test]
fn check_refusals_change_nothing() {
    let f = fixture_f();

    // (a) a combatant.
    let (w, ids) = f.start(1);
    assert_eq!(
        refused(w, &f.ruleset, ids[0], &k(11, &[])),
        CheckError::View(RulesViewError::Combatant { entity: ids[0] })
    );

    // (b) an unknown bonus stat.
    let (world, a) = record_a(&f, 7);
    assert_eq!(
        refused(world.clone(), &f.ruleset, a, &k(11, &["delta"])),
        CheckError::View(RulesViewError::UnknownStat {
            stat: "delta".to_owned()
        })
    );

    // (c) a bonus stat that fails to evaluate.
    let rf = ratio_fixture();
    let (rworld, ra) = record_a(&rf, 7);
    assert_eq!(
        refused(rworld, &rf.ruleset, ra, &k(11, &["ratio"])),
        CheckError::View(RulesViewError::StatEvaluation {
            stat: "ratio".to_owned()
        })
    );

    // (d) the rules refuse the request.
    let mut bad = k(11, &[]);
    bad.natural_die = Some(1);
    match refused(world.clone(), &f.ruleset, a, &bad) {
        CheckError::Resolution(e) => assert_eq!(e.code, RulesErrorCode::InvalidResolution),
        other => panic!("expected a resolution refusal, got {other:?}"),
    }

    // (e) the view's refusal precedes the rules'.
    let mut both = k(11, &["delta"]);
    both.natural_die = Some(1);
    assert_eq!(
        refused(world, &f.ruleset, a, &both),
        CheckError::View(RulesViewError::UnknownStat {
            stat: "delta".to_owned()
        })
    );
}

// ---------------------------------------------------------------- S12

#[test]
fn checks_continue_their_own_stream() {
    let f = fixture_f();
    let (mut world, a) = record_a(&f, 7);
    let first = roll_check(&mut world, &f.ruleset, a, &k(11, &[])).unwrap();
    let second = roll_check(&mut world, &f.ruleset, a, &k(11, &[])).unwrap();
    assert_eq!(
        vec![first.actor.total, second.actor.total],
        oracle(7, 2),
        "the k-th check is the k-th evaluation"
    );

    let (mut world, a) = record_a(&f, 7);
    let _ = world.rng_mut().stream("other").next_u32();
    let r: ResolutionResult = roll_check(&mut world, &f.ruleset, a, &k(11, &[])).unwrap();
    assert_eq!(r.actor.total, oracle(7, 1)[0]);
}

// ---------------------------------------------------------------- D89

#[test]
fn the_check_stream_name_is_a_durable_id() {
    assert_eq!(CHECK_ROLL_STREAM, "check.roll");
}
