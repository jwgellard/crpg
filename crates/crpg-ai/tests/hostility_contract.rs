//! T183c: independent "two keys" contract tests (C1-C6) for the AI's
//! `Sides::hostile` reading the sim's `Hostility` predicate (ADR-0039 A3.6,
//! AT14 clauses 1-4).
//!
//! Written from `tasks/T183.md`'s T183c contract alone. `e0 < e1 < e2 < e3`
//! are four spawns of `World::new(7)`; `f1`, `f2`, `f3` are
//! `Ulid::from_u128(131..=133)`.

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

/// Four entities `e0 < e1 < e2 < e3`, spawned in order.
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
fn label_tables_keep_todays_answers_contract() {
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
fn the_table_stops_two_factions_opposing_contract() {
    let (e0, e1, e2, e3) = entities();
    let entries = || vec![(e0, F(f1())), (e1, F(f2())), (e2, F(f3()))];
    for table in [
        peace(f1(), f2()),
        Hostility::new([(f1(), f2(), 5), (f2(), f1(), 7)]),
    ] {
        let s = Sides::from_sides(entries(), table.clone()).expect("unique entities");
        assert!(!s.hostile(e0, e1), "{table:?}");
        assert!(!s.hostile(e1, e0), "{table:?}");
        assert!(s.hostile(e0, e2), "{table:?}");
        assert!(s.hostile(e2, e0), "{table:?}");
        assert!(s.hostile(e1, e2), "{table:?}");
        assert!(!s.hostile(e0, e0), "{table:?}");
        assert!(!s.hostile(e0, e3), "{table:?}");
        assert_eq!(*s.hostility(), table);
    }
}

#[test]
fn one_way_relations_still_oppose_contract() {
    let (e0, e1, e2, _e3) = entities();
    let entries = || vec![(e0, F(f1())), (e1, F(f2())), (e2, F(f3()))];
    for table in [
        oneway(f1(), f2()),
        Hostility::new([(f1(), f2(), 5), (f2(), f1(), -1)]),
        Hostility::new([(f1(), f2(), -1), (f2(), f1(), 0)]),
    ] {
        let s = Sides::from_sides(entries(), table.clone()).expect("unique entities");
        assert!(s.hostile(e0, e1), "{table:?}");
        assert!(s.hostile(e1, e0), "{table:?}");
    }

    let s = Sides::from_sides(entries(), peace(f1(), f2())).expect("unique entities");
    assert!(!s.hostile(e0, e1));
    assert!(!s.hostile(e1, e0));
}

#[test]
fn sides_are_identities_not_names_contract() {
    let (e0, e1, e2, _e3) = entities();

    let different_factions =
        Sides::from_sides(vec![(e0, F(f1())), (e1, F(f2()))], Hostility::default())
            .expect("unique entities");
    assert!(different_factions.hostile(e0, e1));

    let same_faction = Sides::from_sides(vec![(e0, F(f1())), (e1, F(f1()))], Hostility::default())
        .expect("unique entities");
    assert!(!same_faction.hostile(e0, e1));

    let both_alone = Sides::from_sides(vec![(e0, A(e0)), (e1, A(e1))], Hostility::default())
        .expect("unique entities");
    assert!(both_alone.hostile(e0, e1));

    let mixed = Sides::from_sides(
        vec![(e0, F(f1())), (e1, F(f2())), (e2, A(e2))],
        peace(f1(), f2()),
    )
    .expect("unique entities");
    assert!(!mixed.hostile(e0, e1));
    assert!(mixed.hostile(e0, e2));
    assert!(mixed.hostile(e1, e2));
}

#[test]
fn from_sides_labels_and_duplicates_contract() {
    let (e0, e1, e2, _e3) = entities();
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

    let duplicate = Sides::from_sides(
        vec![(e1, F(f1())), (e0, F(f1())), (e1, F(f2()))],
        Hostility::default(),
    );
    assert_eq!(duplicate, Err(SidesError::Duplicate { entity: e1 }));

    assert_eq!(
        Sides::from_sides(Vec::new(), Hostility::default()),
        Ok(Sides::default())
    );
    let empty_with_table =
        Sides::from_sides(Vec::new(), peace(f1(), f2())).expect("an empty entry list is valid");
    assert_eq!(empty_with_table.hostility(), &peace(f1(), f2()));
}

#[test]
fn of_encounter_without_an_encounter_contract() {
    let mut w = World::new(7);
    assert_eq!(Sides::of_encounter(&w), Sides::default());
    for _ in 0..4 {
        w.spawn(EntityMeta {});
    }
    assert_eq!(Sides::of_encounter(&w), Sides::default());
}
