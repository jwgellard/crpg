#![forbid(unsafe_code)]
//! Independent contract tests for T193c relations, seats, presentation and
//! non-creature placements (T1-T4, Readings 12-14, P-6..P-8). Everything
//! except the unmodified fixtures is built in memory here from
//! `tasks/T193.md`.

mod support;

use std::collections::BTreeMap;

use crpg_core::{EntityId, Fx16_16, Ulid};
use crpg_data::{
    read_document, write_document, Diagnostic, DiagnosticCode, Document, EncounterParticipant,
    Faction, FactionRelation, OverrideValue, Placement, PlayerSlot, Prop, Severity, SourcePath,
    Transform,
};
use crpg_game::{
    compile, CompileError, Compiled, GameDefinition, Seat, ENGINE_VERSION, IMPLICIT_SLOT,
};
use crpg_sim::{start_encounter, state_hash, EntityMeta, Side, World};

type Files = BTreeMap<SourcePath, Vec<u8>>;

fn path(text: &str) -> SourcePath {
    text.parse().expect("a valid source path")
}

fn u(n: u128) -> Ulid {
    Ulid::from_u128(n)
}

fn authored_transform() -> Transform {
    Transform {
        position: [Fx16_16::ZERO; 3],
        rotation: [Fx16_16::ZERO; 3],
        scale: [Fx16_16::ONE; 3],
    }
}

fn basic() -> Files {
    support::fixture("basic")
}

fn put(files: &mut Files, source: &str, document: &Document) {
    files.insert(
        path(source),
        write_document(document).expect("document writes"),
    );
}

fn edit(files: &mut Files, source: &str, apply: impl FnOnce(&mut Document)) {
    let mut document = read_document(&files[&path(source)]).expect("document reads");
    apply(&mut document);
    put(files, source, &document);
}

fn compile_ok(files: &Files) -> Compiled {
    compile(files, ENGINE_VERSION).expect("campaign compiles")
}

#[allow(dead_code)]
fn invalid(files: &Files) -> Vec<crpg_data::Diagnostic> {
    match compile(files, ENGINE_VERSION) {
        Err(CompileError::Invalid(findings)) => findings,
        other => panic!("expected compile Invalid, got {other:?}"),
    }
}

fn set_override(files: &mut Files, index: usize, key: &str, value: OverrideValue) {
    edit(files, "areas/start/placements.json", |document| {
        let Document::Placements(placements) = document else {
            panic!("expected placement document")
        };
        placements.placements[index]
            .overrides
            .insert(key.to_owned(), value);
    });
}

/// Q2: placement `u(102)` in D with prefab G, appended to the placements only.
fn add_second_hero_placement(files: &mut Files) {
    edit(files, "areas/start/placements.json", |document| {
        let Document::Placements(placements) = document else {
            panic!("expected placement document")
        };
        placements.placements.push(Placement {
            id: u(102),
            slug: "second-hero-spawn".to_owned(),
            name: "fixture.hero-spawn".to_owned(),
            note: None,
            prefab: u(16),
            transform: authored_transform(),
            overrides: BTreeMap::new(),
            tags: Vec::new(),
        });
    });
}

/// Q2 and its participant in N (initiative 8).
fn add_second_hero(files: &mut Files) {
    add_second_hero_placement(files);
    edit(files, "encounters/first-blood.json", |document| {
        let Document::Encounter(encounter) = document else {
            panic!("expected encounter document")
        };
        encounter.participants.push(EncounterParticipant {
            placement: u(102),
            initiative: 8,
        });
    });
}

/// Factions R `u(103)` and S `u(104)`, with their locale keys.
fn put_factions(
    files: &mut Files,
    red_relations: Vec<FactionRelation>,
    blue_relations: Vec<FactionRelation>,
) {
    put(
        files,
        "factions/red.json",
        &Document::Faction(Faction {
            id: u(103),
            slug: "red".to_owned(),
            name: "fixture.red".to_owned(),
            note: None,
            relations: red_relations,
        }),
    );
    put(
        files,
        "factions/blue.json",
        &Document::Faction(Faction {
            id: u(104),
            slug: "blue".to_owned(),
            name: "fixture.blue".to_owned(),
            note: None,
            relations: blue_relations,
        }),
    );
    edit(files, "locale/en.json", |document| {
        let Document::Locale(locale) = document else {
            panic!("expected locale document")
        };
        locale
            .strings
            .insert("fixture.red".to_owned(), "Red".to_owned());
        locale
            .strings
            .insert("fixture.blue".to_owned(), "Blue".to_owned());
    });
}

fn add_factions(files: &mut Files) {
    put_factions(files, Vec::new(), Vec::new());
}

/// Prop prefab `u(107)` and its D placement `u(106)`, with locale keys.
fn add_prop(files: &mut Files) {
    put(
        files,
        "props/crate.json",
        &Document::Prop(Prop {
            id: u(107),
            slug: "crate".to_owned(),
            name: "fixture.crate".to_owned(),
            note: None,
            tags: Vec::new(),
            model: None,
        }),
    );
    edit(files, "areas/start/placements.json", |document| {
        let Document::Placements(placements) = document else {
            panic!("expected placement document")
        };
        placements.placements.push(Placement {
            id: u(106),
            slug: "crate-spot".to_owned(),
            name: "fixture.crate-spot".to_owned(),
            note: None,
            prefab: u(107),
            transform: authored_transform(),
            overrides: BTreeMap::new(),
            tags: Vec::new(),
        });
    });
    edit(files, "locale/en.json", |document| {
        let Document::Locale(locale) = document else {
            panic!("expected locale document")
        };
        locale
            .strings
            .insert("fixture.crate".to_owned(), "Crate".to_owned());
        locale
            .strings
            .insert("fixture.crate-spot".to_owned(), "Crate Spot".to_owned());
    });
}

/// A second locale mapping only `fixture.hero` to French, every other key
/// unchanged from `en.json`.
fn add_second_locale(files: &mut Files) {
    let source = read_document(&files[&path("locale/en.json")]).expect("locale reads");
    let Document::Locale(mut locale) = source else {
        panic!("expected locale document")
    };
    locale.locale = "fr".to_owned();
    locale
        .strings
        .insert("fixture.hero".to_owned(), "Héros".to_owned());
    put(files, "locale/fr.json", &Document::Locale(locale));
}

fn start(definition: &GameDefinition) -> World {
    let tables = definition.spec_tables();
    let spec = tables.encounter(u(21)).expect("encounter N exists");
    let mut world = World::new(7);
    start_encounter(&mut world, &spec).expect("encounter N starts");
    world
}

#[allow(dead_code)]
fn ent(world: &World, placement: Ulid) -> EntityId {
    world
        .combatants()
        .iter()
        .find(|(_, combatant)| combatant.placement() == placement)
        .map(|(id, _)| id)
        .expect("combatant exists")
}

fn relation_def(red: Vec<FactionRelation>, blue: Vec<FactionRelation>) -> GameDefinition {
    let mut files = basic();
    put_factions(&mut files, red, blue);
    compile_ok(&files).definition
}

fn faction(id: Ulid) -> Side {
    Side::Faction(id)
}

fn alone(id: EntityId) -> Side {
    Side::Alone(id)
}

// --------------------------------------------------------------------- T1

#[test]
fn t1_relation_table() {
    assert_eq!(crpg_game::HOSTILE_BELOW, 0);

    let mut spawned = World::new(7);
    let e1 = spawned.spawn(EntityMeta {});
    let e2 = spawned.spawn(EntityMeta {});
    assert_ne!(e1, e2);
    let r = u(103);
    let s = u(104);

    // No relations: every faction regards every faction hostile, and an
    // Alone side opposes every other side.
    let definition = relation_def(Vec::new(), Vec::new());
    let relations = definition.relations();
    assert!(relations.regards_hostile(r, s));
    assert!(relations.opposed(faction(r), faction(s)));
    assert!(!relations.opposed(faction(r), faction(r)));
    assert!(relations.opposed(alone(e1), alone(e2)));
    assert!(!relations.opposed(alone(e1), alone(e1)));
    assert!(relations.opposed(faction(r), alone(e1)));

    // R->S 0 and S->R 0: neither regards the other hostile, so not opposed.
    let definition = relation_def(
        vec![FactionRelation {
            faction: s,
            disposition: 0,
        }],
        vec![FactionRelation {
            faction: r,
            disposition: 0,
        }],
    );
    let relations = definition.relations();
    assert_eq!(relations.disposition(r, s), Some(0));
    assert_eq!(relations.disposition(s, r), Some(0));
    assert!(!relations.opposed(faction(r), faction(s)));

    // R->S 0 only: S still regards R hostile (no relation) so opposed.
    let definition = relation_def(
        vec![FactionRelation {
            faction: s,
            disposition: 0,
        }],
        Vec::new(),
    );
    let relations = definition.relations();
    assert!(relations.opposed(faction(r), faction(s)));
    assert!(!relations.regards_hostile(r, s));
    assert!(relations.regards_hostile(s, r));

    // R->S -1, S->R 5: R regards S hostile, so opposed.
    let definition = relation_def(
        vec![FactionRelation {
            faction: s,
            disposition: -1,
        }],
        vec![FactionRelation {
            faction: r,
            disposition: 5,
        }],
    );
    let relations = definition.relations();
    assert!(relations.regards_hostile(r, s));
    assert!(!relations.regards_hostile(s, r));
    assert!(relations.opposed(faction(r), faction(s)));

    // R listing S twice is refused as a duplicate relation (T211a/T211d).
    let mut files = basic();
    put_factions(
        &mut files,
        vec![
            FactionRelation {
                faction: s,
                disposition: 0,
            },
            FactionRelation {
                faction: s,
                disposition: -5,
            },
        ],
        Vec::new(),
    );
    let findings = invalid(&files);
    let errors: Vec<Diagnostic> = findings
        .into_iter()
        .filter(|finding| finding.severity == Severity::Error)
        .collect();
    assert_eq!(
        errors,
        vec![Diagnostic {
            file: Some(path("factions/red.json")),
            pointer: "/relations/1/faction".into(),
            severity: Severity::Error,
            code: DiagnosticCode::DuplicateRelation,
            message: format!(
                "duplicate relation to faction {s} for faction {r} (first at /relations/0)"
            ),
            suggested_fix: Some(
                "remove the later relation or keep only one relation to each other faction".into()
            ),
        }]
    );
}

// --------------------------------------------------------------------- T2

#[test]
fn t2_seats() {
    assert_eq!(IMPLICIT_SLOT, "player");

    let compiled = compile_ok(&basic());
    let seats = compiled.definition.seats();
    assert_eq!(
        seats.slots(),
        &[Seat {
            slot: "player".to_owned(),
            controls: vec![u(14)],
        }]
    );
    assert_eq!(seats.implicit_encounter(), Some(u(21)));

    let mut files = basic();
    add_second_hero(&mut files);
    let definition = compile_ok(&files).definition;
    assert_eq!(
        definition.seats().slots(),
        &[Seat {
            slot: IMPLICIT_SLOT.to_owned(),
            controls: vec![u(14), u(102)],
        }]
    );
    assert_eq!(definition.seats().implicit_encounter(), Some(u(21)));

    // Q2 overrides faction to R: it differs from the first participant's
    // faction, so only E is controlled.
    let mut files = basic();
    add_second_hero(&mut files);
    add_factions(&mut files);
    set_override(
        &mut files,
        2,
        "/faction",
        OverrideValue::Text(u(103).to_string()),
    );
    let definition = compile_ok(&files).definition;
    assert_eq!(
        definition.seats().slots(),
        &[Seat {
            slot: IMPLICIT_SLOT.to_owned(),
            controls: vec![u(14)],
        }]
    );

    // G's faction is R and F overrides its faction to R: both match.
    let mut files = basic();
    add_factions(&mut files);
    edit(&mut files, "creatures/hero.json", |document| {
        let Document::Creature(creature) = document else {
            panic!("expected creature document")
        };
        creature.faction = Some(u(103));
    });
    set_override(
        &mut files,
        1,
        "/faction",
        OverrideValue::Text(u(103).to_string()),
    );
    let definition = compile_ok(&files).definition;
    assert_eq!(
        definition.seats().slots(),
        &[Seat {
            slot: IMPLICIT_SLOT.to_owned(),
            controls: vec![u(14), u(15)],
        }]
    );

    // Authored slots are copied, with no implicit encounter.
    let mut files = basic();
    edit(&mut files, "campaign.json", |document| {
        let Document::Campaign(campaign) = document else {
            panic!("expected campaign document")
        };
        campaign.players = Some(vec![
            PlayerSlot {
                slot: "a".to_owned(),
                controls: vec![u(15)],
            },
            PlayerSlot {
                slot: "b".to_owned(),
                controls: Vec::new(),
            },
        ]);
    });
    let definition = compile_ok(&files).definition;
    assert_eq!(
        definition.seats().slots(),
        &[
            Seat {
                slot: "a".to_owned(),
                controls: vec![u(15)],
            },
            Seat {
                slot: "b".to_owned(),
                controls: Vec::new(),
            },
        ]
    );
    assert_eq!(definition.seats().implicit_encounter(), None);
}

// --------------------------------------------------------------------- T3

#[test]
fn t3_presentation() {
    let mut files = basic();
    let compiled = compile_ok(&files);
    let presentation = compiled.definition.presentation();
    assert_eq!(
        presentation.combatant(u(14)),
        ("Hero".to_owned(), "Hero".to_owned())
    );
    assert_eq!(
        presentation.combatant(u(999)),
        (u(999).to_string(), u(999).to_string())
    );
    assert_eq!(
        presentation.abilities(),
        &BTreeMap::from([(u(19), "Strike".to_owned())])
    );
    assert_eq!(presentation.text("fixture.world"), "World");
    assert_eq!(presentation.text("nope"), "nope");

    add_second_locale(&mut files);
    let compiled = compile_ok(&files);
    let presentation = compiled.definition.presentation();
    assert_eq!(presentation.combatant(u(14)).0, "Héros");
    assert_eq!(presentation.text("fixture.hero"), "Héros");
    assert_eq!(presentation.text("fixture.goblin"), "Goblin");
    assert_eq!(presentation.text("fixture.world"), "World");
}

// --------------------------------------------------------------------- T4

#[test]
fn t4_non_creature_placements() {
    let mut files = basic();
    add_prop(&mut files);
    let compiled = compile_ok(&files);
    let definition = &compiled.definition;

    assert!(definition.placed_creature(u(106)).is_none());
    let placed_keys: Vec<Ulid> = definition.placed_creatures().keys().copied().collect();
    assert_eq!(placed_keys, vec![u(14), u(15)]);

    {
        let tables = definition.spec_tables();
        let spec = tables.encounter(u(21)).expect("encounter N exists");
        let prop = spec
            .placements
            .get(&u(106))
            .expect("prop placement is in the spec tables");
        assert_eq!(prop.placement.id, u(106));
        assert_eq!(prop.placement.prefab, u(107));
        assert_eq!(prop.area, u(13));
        assert_eq!(
            spec.placements
                .get(&u(14))
                .expect("E placement is in the spec tables")
                .placement
                .prefab,
            u(14)
        );
        let creature_keys: Vec<Ulid> = spec.creatures.keys().copied().collect();
        assert_eq!(creature_keys, vec![u(14), u(15)]);
    }

    assert_eq!(
        definition.presentation().combatant(u(106)),
        ("Crate Spot".to_owned(), "Crate Spot".to_owned())
    );

    let prop_world = start(definition);
    let basic_compiled = compile_ok(&basic());
    let basic_world = start(&basic_compiled.definition);
    assert_eq!(state_hash(&prop_world), state_hash(&basic_world));
}
