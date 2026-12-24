#![forbid(unsafe_code)]
//! T183f contract tests: the game definition hands its relations to encounter
//! specs and the sim reads them (G1–G4).

mod support;

use std::collections::BTreeMap;

use crpg_core::Ulid;
use crpg_data::{Document, FactionRelation, OverrideValue, SourcePath};
use crpg_game::Compiled;
use crpg_sim::{opposed, side_of, Hostility, Side};
use support::{add_factions, edit, ent, fixture, ok, set_override, start, u};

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

fn peace(x: Ulid, y: Ulid) -> Hostility {
    Hostility::new([(x, y, 0), (y, x, 0)])
}

/// The fought fixture: the goblin placement `u(15)` is red and the hero
/// placement `u(14)` is blue.
fn fought_files(red: Vec<(Ulid, i32)>, blue: Vec<(Ulid, i32)>) -> BTreeMap<SourcePath, Vec<u8>> {
    let r = u(103);
    let s = u(104);
    let mut files = fixture("basic");
    add_factions(&mut files);
    edit(&mut files, "creatures/hero.json", |document| {
        let Document::Creature(creature) = document else {
            panic!("expected creature document");
        };
        creature.faction = Some(s);
    });
    set_override(
        &mut files,
        1,
        "/faction",
        OverrideValue::Text(r.to_string()),
    );
    set_relations(&mut files, "factions/red.json", red);
    set_relations(&mut files, "factions/blue.json", blue);
    files
}

fn fought(red: Vec<(Ulid, i32)>, blue: Vec<(Ulid, i32)>) -> Compiled {
    ok(&fought_files(red, blue))
}

// G1
#[test]
fn relations_are_the_sim_table() {
    let r = u(103);
    let s = u(104);
    let both_zero = with_relations(vec![(s, 0)], vec![(r, 0)]);
    assert_eq!(*both_zero.definition.relations().hostility(), peace(r, s));
    let none = with_relations(Vec::new(), Vec::new());
    assert!(none.definition.relations().hostility().is_empty());
    assert_eq!(crpg_game::HOSTILE_BELOW, crpg_sim::HOSTILE_BELOW);
}

// G2
#[test]
fn the_spec_carries_the_definition_table() {
    let r = u(103);
    let s = u(104);
    let basic = ok(&fixture("basic"));
    let tables = basic.definition.spec_tables();
    assert_eq!(
        tables.encounter(u(21)).unwrap().hostility,
        Some(&Hostility::default())
    );

    let peace_fixture = with_relations(vec![(s, 0)], vec![(r, 0)]);
    let tables = peace_fixture.definition.spec_tables();
    let expected = peace(r, s);
    assert_eq!(tables.encounter(u(21)).unwrap().hostility, Some(&expected));
}

fn assert_fought_case(red: Vec<(Ulid, i32)>, blue: Vec<(Ulid, i32)>, expected: bool) {
    let compiled = fought(red, blue);
    let definition = &compiled.definition;
    let w = start(definition);
    let goblin = ent(&w, u(15));
    let hero = ent(&w, u(14));
    assert_eq!(opposed(&w, goblin, hero), expected);
    assert_eq!(
        w.combat().unwrap().definition.hostility,
        *definition.relations().hostility()
    );
}

// G3
#[test]
fn relations_stop_opposing_after_start() {
    let r = u(103);
    let s = u(104);
    assert_fought_case(Vec::new(), Vec::new(), true);
    assert_fought_case(vec![(s, 0)], vec![(r, 0)], false);
    assert_fought_case(vec![(s, 0)], Vec::new(), true);
}

// G4
#[test]
fn same_named_factions_stay_two_sides() {
    let r = u(103);
    let s = u(104);
    let mut files = fought_files(Vec::new(), Vec::new());
    edit(&mut files, "factions/blue.json", |document| {
        let Document::Faction(faction) = document else {
            panic!("expected faction document");
        };
        faction.name = "fixture.red".to_owned();
    });
    let compiled = ok(&files);
    let definition = &compiled.definition;
    assert_eq!(definition.presentation().combatant(u(15)).1, "Red");
    assert_eq!(definition.presentation().combatant(u(14)).1, "Red");
    let w = start(definition);
    let goblin = ent(&w, u(15));
    let hero = ent(&w, u(14));
    assert_eq!(side_of(&w, goblin), Some(Side::Faction(r)));
    assert_eq!(side_of(&w, hero), Some(Side::Faction(s)));
    assert!(opposed(&w, goblin, hero));

    set_relations(&mut files, "factions/red.json", vec![(s, 0)]);
    set_relations(&mut files, "factions/blue.json", vec![(r, 0)]);
    let compiled = ok(&files);
    let w = start(&compiled.definition);
    let goblin = ent(&w, u(15));
    let hero = ent(&w, u(14));
    assert!(!opposed(&w, goblin, hero));
}
