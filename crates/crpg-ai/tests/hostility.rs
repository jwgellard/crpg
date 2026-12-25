//! T183c: `Sides::hostile` reads the sim's hostility predicate (ADR-0039
//! A3.6, AT14 clauses 1 to 4; contract C1 to C6).
//!
//! `e0 < e1 < e2 < e3` are four spawns of `World::new(7)`. Every expected
//! value is worked out by hand from the contract, never read from a run.

use crpg_ai::{SideId, Sides, SidesError};
use crpg_core::{EntityId, Ulid};
use crpg_sim::{EntityMeta, Hostility, Side, World};

fn f1() -> Ulid {
    Ulid::from_u128(131)
}

fn f2() -> Ulid {
    Ulid::from_u128(132)
}

fn f3() -> Ulid {
    Ulid::from_u128(133)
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

/// Four spawns in order, `e0 < e1 < e2 < e3`.
fn entities() -> (EntityId, EntityId, EntityId, EntityId) {
    let mut world = World::new(7);
    (
        world.spawn(EntityMeta {}),
        world.spawn(EntityMeta {}),
        world.spawn(EntityMeta {}),
        world.spawn(EntityMeta {}),
    )
}

#[test]
fn c1_label_tables_keep_todays_answers() {
    let (e0, e1, e2, e3) = entities();
    let s = Sides::new(vec![(e0, SideId(1)), (e1, SideId(2)), (e2, SideId(1))])
        .expect("unique entities");

    assert!(s.hostile(e0, e1));
    assert!(s.hostile(e1, e0));
    assert!(!s.hostile(e0, e2));
    assert!(!s.hostile(e0, e0));
    assert!(!s.hostile(e0, e3));
    assert!(!s.hostile(e3, e0));
    assert!(s.hostility().is_empty());
    assert_eq!(
        s.entries(),
        &[(e0, SideId(1)), (e1, SideId(2)), (e2, SideId(1))]
    );
    assert_eq!(Sides::new(Vec::new()), Ok(Sides::default()));
}

#[test]
fn c2_the_table_stops_two_factions_opposing() {
    let (e0, e1, e2, e3) = entities();
    for table in [
        peace(f1(), f2()),
        Hostility::new([(f1(), f2(), 5), (f2(), f1(), 7)]),
    ] {
        let s = Sides::from_sides(
            vec![(e0, F(f1())), (e1, F(f2())), (e2, F(f3()))],
            table.clone(),
        )
        .expect("unique entities");

        assert!(!s.hostile(e0, e1));
        assert!(!s.hostile(e1, e0));
        assert!(s.hostile(e0, e2));
        assert!(s.hostile(e2, e0));
        assert!(s.hostile(e1, e2));
        assert!(!s.hostile(e0, e0));
        assert!(!s.hostile(e0, e3));
        assert_eq!(*s.hostility(), table);
    }
}

#[test]
fn c3_one_way_relations_still_oppose() {
    let (e0, e1, _, _) = entities();
    let entries = vec![(e0, F(f1())), (e1, F(f2()))];

    for table in [
        oneway(f1(), f2()),
        Hostility::new([(f1(), f2(), 5), (f2(), f1(), -1)]),
        Hostility::new([(f1(), f2(), -1), (f2(), f1(), 0)]),
    ] {
        let s = Sides::from_sides(entries.clone(), table).expect("unique entities");
        assert!(s.hostile(e0, e1));
        assert!(s.hostile(e1, e0));
    }

    let s = Sides::from_sides(entries, peace(f1(), f2())).expect("unique entities");
    assert!(!s.hostile(e0, e1));
    assert!(!s.hostile(e1, e0));
}

#[test]
fn c4_sides_are_identities_not_names() {
    let (e0, e1, e2, _) = entities();

    let different_factions =
        Sides::from_sides(vec![(e0, F(f1())), (e1, F(f2()))], Hostility::default())
            .expect("unique entities");
    assert!(different_factions.hostile(e0, e1));

    let same_faction = Sides::from_sides(vec![(e0, F(f1())), (e1, F(f1()))], Hostility::default())
        .expect("unique entities");
    assert!(!same_faction.hostile(e0, e1));

    let two_alone = Sides::from_sides(vec![(e0, A(e0)), (e1, A(e1))], Hostility::default())
        .expect("unique entities");
    assert!(two_alone.hostile(e0, e1));

    let with_alone = Sides::from_sides(
        vec![(e0, F(f1())), (e1, F(f2())), (e2, A(e2))],
        peace(f1(), f2()),
    )
    .expect("unique entities");
    assert!(!with_alone.hostile(e0, e1));
    assert!(with_alone.hostile(e0, e2));
    assert!(with_alone.hostile(e1, e2));
}

#[test]
fn c5_from_sides_labels_and_duplicates() {
    let (e0, e1, e2, _) = entities();

    let s = Sides::from_sides(
        vec![(e2, F(f2())), (e0, F(f1())), (e1, A(e1))],
        Hostility::default(),
    )
    .expect("unique entities");
    assert_eq!(
        s.entries(),
        &[(e0, SideId(0)), (e1, SideId(2)), (e2, SideId(1))]
    );
    assert_eq!(s.side(e1), Some(SideId(2)));

    let error = Sides::from_sides(
        vec![(e1, F(f1())), (e0, F(f1())), (e1, F(f2()))],
        Hostility::default(),
    )
    .expect_err("e1 is listed twice");
    assert_eq!(error, SidesError::Duplicate { entity: e1 });

    assert_eq!(
        Sides::from_sides(Vec::new(), Hostility::default()),
        Ok(Sides::default())
    );
    assert_eq!(
        Sides::from_sides(Vec::new(), peace(f1(), f2()))
            .expect("the table is kept for an empty entry list")
            .hostility(),
        &peace(f1(), f2())
    );
}

#[test]
fn c6_of_encounter_without_an_encounter() {
    let mut world = World::new(7);
    assert_eq!(Sides::of_encounter(&world), Sides::default());
    entities_in(&mut world);
    assert_eq!(Sides::of_encounter(&world), Sides::default());
}

/// Four spawns in `world`; only `of_encounter` ignores them as non-combatants.
fn entities_in(world: &mut World) {
    world.spawn(EntityMeta {});
    world.spawn(EntityMeta {});
    world.spawn(EntityMeta {});
    world.spawn(EntityMeta {});
}
