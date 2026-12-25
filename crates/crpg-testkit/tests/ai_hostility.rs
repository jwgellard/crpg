#![forbid(unsafe_code)]

//! T183d: the AI and the sim agree on a started encounter that carries a
//! hostility table (ADR-0039 A3.6, AT14 "in the AI").
//!
//! D1 and D2 start the `trio(moving())` fixture with creatures 121 in f1, 122
//! in f2 and placement 113's prefab in f3, from a spec built as
//! `Fixture::start_mode` builds it but carrying `hostility: Some(&table)`.
//! Each table is the contract's own; every expected value comes from
//! `tasks/T183.md` and is never read from a run.

mod ai_fixture;

use ai_fixture::{bind, m, moving, p, trio, ulid, use_ability, Fixture};
use crpg_ai::{decide, Decision, Sides};
use crpg_core::{EntityId, Ulid};
use crpg_nav::NavMesh;
use crpg_sim::{opposed, start_encounter_in_mode, EncounterMode, EncounterSpec, Hostility, World};

fn f1() -> Ulid {
    Ulid::from_u128(131)
}

fn f2() -> Ulid {
    Ulid::from_u128(132)
}

fn f3() -> Ulid {
    Ulid::from_u128(133)
}

fn peace(x: Ulid, y: Ulid) -> Hostility {
    Hostility::new([(x, y, 0), (y, x, 0)])
}

fn oneway(x: Ulid, y: Ulid) -> Hostility {
    Hostility::new([(x, y, 0)])
}

/// `trio(moving())` with creature 121 in `f1`, 122 in `f2` and the creature
/// named by placement 113's `prefab` in `f3`.
fn factioned_fixture() -> Fixture {
    let mut fixture = trio(moving());
    let c_creature = fixture
        .placements
        .get(&ulid(113))
        .expect("the moving fixture has placement 113")
        .0
        .prefab;
    fixture
        .creatures
        .get_mut(&ulid(121))
        .expect("creature 121 exists")
        .faction = Some(f1());
    fixture
        .creatures
        .get_mut(&ulid(122))
        .expect("creature 122 exists")
        .faction = Some(f2());
    fixture
        .creatures
        .get_mut(&c_creature)
        .expect("the placement 113 prefab exists")
        .faction = Some(f3());
    fixture
}

/// Starts the fixture's encounter turn-based in `World::new(7)` from a spec
/// built as `Fixture::start_mode` builds it, but with `hostility: Some(table)`.
/// Asserts B (`ids[1]`) is active and returns the world and the combatant ids.
fn start_with_table(fixture: &Fixture, table: &Hostility) -> (World, Vec<EntityId>) {
    let bundle = fixture.bundle();
    let spec = EncounterSpec {
        encounter: &fixture.encounter,
        ruleset: &fixture.ruleset,
        abilities: &bundle.abilities,
        outcome_tables: &bundle.tables,
        placements: &bundle.placements,
        creatures: &bundle.creatures,
        effects: &bundle.effects,
        hostility: Some(table),
    };
    let mut world = World::new(7);
    start_encounter_in_mode(&mut world, &spec, EncounterMode::TurnBased)
        .expect("the fixture starts");
    let ids: Vec<EntityId> = world.combatants().iter().map(|(id, _)| id).collect();
    assert_eq!(
        world.combat().and_then(|state| state.active),
        Some(ids[1]),
        "B's initiative 9 is least"
    );
    (world, ids)
}

/// The contract's fixture set-up: bind M, place C at `p(10, 5)` (5 m from B,
/// nearer than A at 10 m), and build the sides from the encounter.
fn start_for(table: &Hostility) -> (World, EntityId, EntityId, EntityId, NavMesh, Sides) {
    let fixture = factioned_fixture();
    let (mut world, ids) = start_with_table(&fixture, table);
    let mesh = m();
    bind(&mut world, &mesh);
    let (a, b, c) = (ids[0], ids[1], ids[2]);
    world.place(c, p(10, 5)).expect("C has a mover");
    let sides = Sides::of_encounter(&world);
    (world, a, b, c, mesh, sides)
}

#[test]
fn decide_reads_the_encounter_table() {
    // Default, oneway(f2, f3) and oneway(f3, f2): C is the nearer hostile.
    for table in [Hostility::default(), oneway(f2(), f3()), oneway(f3(), f2())] {
        let (world, _a, b, c, mesh, sides) = start_for(&table);
        assert_eq!(
            decide(&world, b, &sides, Some(&mesh)),
            Ok(Decision::Act(use_ability(b, 103, c))),
            "C is the nearer hostile under {table:?}"
        );
    }

    // peace(f2, f3): C is B's ally, so the farther A is the only hostile.
    let table = peace(f2(), f3());
    let (world, a, b, _c, mesh, sides) = start_for(&table);
    assert_eq!(
        decide(&world, b, &sides, Some(&mesh)),
        Ok(Decision::Act(use_ability(b, 103, a)))
    );

    // peace(f1, f2): A is no longer hostile, C still is.
    let table = peace(f1(), f2());
    let (world, _a, b, c, mesh, sides) = start_for(&table);
    assert_eq!(
        decide(&world, b, &sides, Some(&mesh)),
        Ok(Decision::Act(use_ability(b, 103, c)))
    );
}

#[test]
fn ai_and_sim_agree_on_every_pair() {
    let cases = [
        (Hostility::default(), 6),
        (oneway(f2(), f3()), 6),
        (oneway(f3(), f2()), 6),
        (peace(f2(), f3()), 4),
        (peace(f1(), f2()), 4),
    ];
    for (table, expected_true) in cases {
        let (world, a, b, c, _mesh, sides) = start_for(&table);
        let mut true_pairs = 0;
        for x in [a, b, c] {
            for y in [a, b, c] {
                let ai = sides.hostile(x, y);
                assert_eq!(
                    ai,
                    opposed(&world, x, y),
                    "AI and sim disagree on ({x:?}, {y:?}) under {table:?}"
                );
                if ai {
                    true_pairs += 1;
                }
            }
        }
        assert_eq!(true_pairs, expected_true, "true pairs under {table:?}");
    }
}
