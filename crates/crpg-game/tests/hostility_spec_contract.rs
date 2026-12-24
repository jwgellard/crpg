#![forbid(unsafe_code)]
//! T183f contract tests: relations are the sim's table and every spec carries
//! it (ADR-0039 A3.6; contract F-1 to F-3, G1 to G4).

mod support;

use std::collections::BTreeMap;

use crpg_core::Ulid;
use crpg_data::{Document, FactionRelation, OverrideValue, SourcePath};
use crpg_game::{Compiled, HOSTILE_BELOW};
use crpg_sim::{opposed, side_of, Hostility, Side};
use support::{add_factions, edit, ent, fixture, ok, set_override, start, u};

fn r() -> Ulid {
    u(103)
}

fn s() -> Ulid {
    u(104)
}

#[allow(non_snake_case)]
fn F(faction: Ulid) -> Side {
    Side::Faction(faction)
}

fn peace(x: Ulid, y: Ulid) -> Hostility {
    Hostility::new([(x, y, 0), (y, x, 0)])
}

fn set_relations(
    files: &mut BTreeMap<SourcePath, Vec<u8>>,
    path: &str,
    relations: Vec<(Ulid, i32)>,
) {
    edit(files, path, |document| {
        let Document::Faction(faction) = document else {
            panic!("expected faction document");
        };
        faction.relations = relations
            .iter()
            .map(|(faction, disposition)| FactionRelation {
                faction: *faction,
                disposition: *disposition,
            })
            .collect();
    });
}

fn with_relations(red: Vec<(Ulid, i32)>, blue: Vec<(Ulid, i32)>) -> Compiled {
    let mut files = fixture("basic");
    add_factions(&mut files);
    set_relations(&mut files, "factions/red.json", red);
    set_relations(&mut files, "factions/blue.json", blue);
    ok(&files)
}

/// The fought fixture: the goblin placement `u(15)` is red and the hero
/// `u(14)` is blue.
fn fought(red: Vec<(Ulid, i32)>, blue: Vec<(Ulid, i32)>, blue_name: &str) -> Compiled {
    let mut files = fixture("basic");
    add_factions(&mut files);
    edit(&mut files, "creatures/hero.json", |document| {
        let Document::Creature(creature) = document else {
            panic!("expected creature document");
        };
        creature.faction = Some(s());
    });
    set_override(
        &mut files,
        1,
        "/faction",
        OverrideValue::Text(r().to_string()),
    );
    if blue_name != "fixture.blue" {
        edit(&mut files, "factions/blue.json", |document| {
            let Document::Faction(faction) = document else {
                panic!("expected faction document");
            };
            faction.name = blue_name.to_owned();
        });
    }
    set_relations(&mut files, "factions/red.json", red);
    set_relations(&mut files, "factions/blue.json", blue);
    ok(&files)
}

// G1
#[test]
fn relations_are_the_sim_table_contract() {
    let both_zero = with_relations(vec![(s(), 0)], vec![(r(), 0)]);
    let relations = both_zero.definition.relations();
    assert_eq!(*relations.hostility(), peace(r(), s()));

    let none = with_relations(Vec::new(), Vec::new());
    assert!(none.definition.relations().hostility().is_empty());

    assert_eq!(HOSTILE_BELOW, crpg_sim::HOSTILE_BELOW);
}

// G2
#[test]
fn the_spec_carries_the_definition_table_contract() {
    let basic = ok(&fixture("basic"));
    let tables = basic.definition.spec_tables();
    let spec = tables.encounter(u(21)).expect("fixture encounter exists");
    assert_eq!(spec.hostility, Some(&Hostility::default()));

    let both_zero = with_relations(vec![(s(), 0)], vec![(r(), 0)]);
    let tables = both_zero.definition.spec_tables();
    let spec = tables.encounter(u(21)).expect("fixture encounter exists");
    assert_eq!(spec.hostility, Some(&peace(r(), s())));
}

// G3
#[test]
fn relations_stop_opposing_after_start_contract() {
    let cases = [
        (Vec::new(), Vec::new(), true),
        (vec![(s(), 0)], vec![(r(), 0)], false),
        (vec![(s(), 0)], Vec::new(), true),
    ];
    for (red, blue, expected) in cases {
        let compiled = fought(red, blue, "fixture.blue");
        let definition = &compiled.definition;
        let world = start(definition);
        let goblin = ent(&world, u(15));
        let hero = ent(&world, u(14));
        assert_eq!(opposed(&world, goblin, hero), expected);
        assert_eq!(
            world
                .combat()
                .expect("encounter active")
                .definition
                .hostility,
            *definition.relations().hostility()
        );
    }
}

// G4
#[test]
fn same_named_factions_stay_two_sides_contract() {
    let compiled = fought(Vec::new(), Vec::new(), "fixture.red");
    let definition = &compiled.definition;
    let world = start(definition);
    let goblin = ent(&world, u(15));
    let hero = ent(&world, u(14));
    assert_eq!(
        definition.presentation().combatant(u(15)).1,
        "Red".to_owned()
    );
    assert_eq!(
        definition.presentation().combatant(u(14)).1,
        "Red".to_owned()
    );
    assert_eq!(side_of(&world, goblin), Some(F(r())));
    assert_eq!(side_of(&world, hero), Some(F(s())));
    assert!(opposed(&world, goblin, hero));

    let peaceful = fought(vec![(s(), 0)], vec![(r(), 0)], "fixture.red");
    let definition = &peaceful.definition;
    let world = start(definition);
    let goblin = ent(&world, u(15));
    let hero = ent(&world, u(14));
    assert!(!opposed(&world, goblin, hero));
}
