#![forbid(unsafe_code)]
//! T193c contract tests: relations, seats, presentation, non-creature
//! placements (T1–T4).

mod support;

use std::collections::BTreeMap;

use crpg_core::Ulid;
use crpg_data::{
    read_document, Diagnostic, DiagnosticCode, Document, FactionRelation, LocaleDocument,
    OverrideValue, PlayerSlot, Severity, SourcePath,
};
use crpg_game::{compile, CompileError, Compiled, Seat, ENGINE_VERSION};
use crpg_sim::{state_hash, EntityMeta, Side, World};
use support::{
    add_factions, add_prop, add_second_hero, edit, fixture, ok, put, set_override, start, u,
};

fn source_path(path: &str) -> SourcePath {
    path.parse().expect("a fixture source path")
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

// T1
#[test]
fn relation_table() {
    let r = u(103);
    let s = u(104);
    let mut world = World::new(7);
    let e1 = world.spawn(EntityMeta {});
    let e2 = world.spawn(EntityMeta {});
    assert_ne!(e1, e2);

    let none = with_relations(Vec::new(), Vec::new());
    let relations = none.definition.relations();
    assert!(relations.regards_hostile(r, s));
    assert!(relations.opposed(Side::Faction(r), Side::Faction(s)));
    assert!(!relations.opposed(Side::Faction(r), Side::Faction(r)));
    assert!(relations.opposed(Side::Alone(e1), Side::Alone(e2)));
    assert!(!relations.opposed(Side::Alone(e1), Side::Alone(e1)));
    assert!(relations.opposed(Side::Faction(r), Side::Alone(e1)));

    let both_zero = with_relations(vec![(s, 0)], vec![(r, 0)]);
    let relations = both_zero.definition.relations();
    assert!(!relations.opposed(Side::Faction(r), Side::Faction(s)));
    assert_eq!(relations.disposition(r, s), Some(0));

    let one_zero = with_relations(vec![(s, 0)], Vec::new());
    let relations = one_zero.definition.relations();
    assert!(relations.opposed(Side::Faction(r), Side::Faction(s)));
    assert!(!relations.regards_hostile(r, s));
    assert!(relations.regards_hostile(s, r));

    let opposed = with_relations(vec![(s, -1)], vec![(r, 5)]);
    let relations = opposed.definition.relations();
    assert!(relations.opposed(Side::Faction(r), Side::Faction(s)));

    let mut files = fixture("basic");
    add_factions(&mut files);
    set_relations(&mut files, "factions/red.json", vec![(s, 0), (s, -5)]);
    let Err(CompileError::Invalid(findings)) = compile(&files, ENGINE_VERSION) else {
        panic!("duplicate relation must be refused");
    };
    let errors: Vec<Diagnostic> = findings
        .into_iter()
        .filter(|finding| finding.severity == Severity::Error)
        .collect();
    assert_eq!(
        errors,
        vec![Diagnostic {
            file: Some(source_path("factions/red.json")),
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

// T2
#[test]
fn seats() {
    let basic = fixture("basic");
    let compiled = ok(&basic);
    assert_eq!(
        compiled.definition.seats().slots(),
        &[Seat {
            slot: "player".to_owned(),
            controls: vec![u(14)],
        }]
    );
    assert_eq!(
        compiled.definition.seats().implicit_encounter(),
        Some(u(21))
    );

    let mut with_q2 = basic.clone();
    add_second_hero(&mut with_q2);
    let compiled = ok(&with_q2);
    assert_eq!(
        compiled.definition.seats().slots(),
        &[Seat {
            slot: "player".to_owned(),
            controls: vec![u(14), u(102)],
        }]
    );

    let mut q2_red = basic.clone();
    add_second_hero(&mut q2_red);
    add_factions(&mut q2_red);
    set_override(
        &mut q2_red,
        2,
        "/faction",
        OverrideValue::Text(u(103).to_string()),
    );
    let compiled = ok(&q2_red);
    assert_eq!(
        compiled.definition.seats().slots(),
        &[Seat {
            slot: "player".to_owned(),
            controls: vec![u(14)],
        }]
    );

    let mut hero_red = basic.clone();
    add_factions(&mut hero_red);
    edit(&mut hero_red, "creatures/hero.json", |document| {
        let Document::Creature(creature) = document else {
            panic!("expected creature document");
        };
        creature.faction = Some(u(103));
    });
    set_override(
        &mut hero_red,
        1,
        "/faction",
        OverrideValue::Text(u(103).to_string()),
    );
    let compiled = ok(&hero_red);
    assert_eq!(
        compiled.definition.seats().slots(),
        &[Seat {
            slot: "player".to_owned(),
            controls: vec![u(14), u(15)],
        }]
    );

    let mut authored = basic.clone();
    edit(&mut authored, "campaign.json", |document| {
        let Document::Campaign(campaign) = document else {
            panic!("expected campaign document");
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
    let compiled = ok(&authored);
    assert_eq!(
        compiled.definition.seats().slots(),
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
    assert_eq!(compiled.definition.seats().implicit_encounter(), None);
}

// T3
#[test]
fn presentation() {
    let basic = fixture("basic");
    let compiled = ok(&basic);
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

    let en_key = source_path("locale/en.json");
    let mut strings = match read_document(&basic[&en_key]).expect("locale reads") {
        Document::Locale(locale) => locale.strings,
        _ => panic!("expected locale document"),
    };
    strings.insert("fixture.hero".to_owned(), "Héros".to_owned());
    let mut files = basic.clone();
    put(
        &mut files,
        "locale/fr.json",
        &Document::Locale(LocaleDocument {
            campaign: u(11),
            locale: "fr".to_owned(),
            strings,
            note: None,
        }),
    );
    let compiled = ok(&files);
    assert_eq!(
        compiled.definition.presentation().combatant(u(14)).0,
        "Héros"
    );
}

// T4
#[test]
fn non_creature_placements() {
    let basic = fixture("basic");
    let base_compiled = ok(&basic);
    let base_hash = state_hash(&start(&base_compiled.definition));

    let mut files = basic;
    add_prop(&mut files);
    let compiled = ok(&files);
    let definition = &compiled.definition;
    assert!(definition.placed_creature(u(106)).is_none());
    let placed_keys: Vec<Ulid> = definition.placed_creatures().keys().copied().collect();
    assert_eq!(placed_keys, vec![u(14), u(15)]);

    let tables = definition.spec_tables();
    let spec = tables.encounter(u(21)).expect("encounter N");
    let prop = &spec.placements[&u(106)];
    assert_eq!(prop.placement.prefab, u(107));
    assert_eq!(prop.area, u(13));
    assert_eq!(spec.placements[&u(14)].placement.prefab, u(14));
    let creature_keys: Vec<Ulid> = spec.creatures.keys().copied().collect();
    assert_eq!(creature_keys, vec![u(14), u(15)]);

    assert_eq!(
        definition.presentation().combatant(u(106)),
        ("Crate Spot".to_owned(), "Crate Spot".to_owned())
    );
    assert_eq!(state_hash(&start(definition)), base_hash);
}
