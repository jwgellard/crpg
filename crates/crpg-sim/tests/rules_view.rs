//! T181: the rules view of a record (ADR-0039 A1.8).

#[allow(dead_code)]
mod support;

use std::fs;
use std::path::Path;

use crpg_core::{EntityId, Ulid};
use crpg_sim::{record_view, EntityMeta, RulesViewError, World, COMBAT_ROLL_TAG};
use serde_json::json;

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
