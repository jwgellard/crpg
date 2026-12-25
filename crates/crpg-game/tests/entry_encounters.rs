#![forbid(unsafe_code)]
//! T196a contract tests: entry encounters and rulesets on `GameDefinition`
//! (A1–A3).

mod support;

use std::collections::BTreeMap;

use crpg_core::{Fx16_16, Ulid};
use crpg_data::{
    read_document, Area, Document, EngageTriggerWire, Placement, PlacementsDocument, SourcePath,
};
use crpg_game::{EntryEncounter, GameDefinition};
use support::{add_second_hero, authored_transform, edit, fixture, ok, put, start_bounds, u};

type Files = BTreeMap<SourcePath, Vec<u8>>;

/// A second area `u(101)` at `areas/second/area.json` with its locale key.
fn add_second_area(files: &mut Files, id: u128, slug: &str, name: &str) {
    put(
        files,
        &format!("areas/{slug}/area.json"),
        &Document::Area(Area {
            id: u(id),
            slug: slug.to_owned(),
            name: name.to_owned(),
            note: None,
            bounds: start_bounds(),
            neighbours: Vec::new(),
            ambience: None,
        }),
    );
    edit(files, "locale/en.json", |document| {
        let Document::Locale(locale) = document else {
            panic!("expected locale document");
        };
        locale.strings.insert(name.to_owned(), "Second".to_owned());
    });
}

/// Adds `placement` to the placements document of area `area`.
fn add_placement(files: &mut Files, slug: &str, area: Ulid, placement: Placement) {
    put(
        files,
        &format!("areas/{slug}/placements.json"),
        &Document::Placements(PlacementsDocument {
            area,
            placements: vec![placement],
            note: None,
        }),
    );
}

fn second_area_placement(id: u128) -> Placement {
    Placement {
        id: u(id),
        slug: "elsewhere-hero".to_owned(),
        name: "fixture.hero-spawn".to_owned(),
        note: None,
        prefab: u(16),
        transform: authored_transform(),
        overrides: BTreeMap::new(),
        tags: Vec::new(),
    }
}

/// A copy of `encounters/first-blood.json` with `id` and `engage`.
fn add_encounter(
    files: &mut Files,
    file_path: &str,
    id: u128,
    slug: &str,
    name: &str,
    participant: Ulid,
    engage: Option<Vec<EngageTriggerWire>>,
) {
    let source =
        read_document(&files[&path("encounters/first-blood.json")]).expect("encounter reads");
    let Document::Encounter(mut encounter) = source else {
        panic!("expected encounter document");
    };
    encounter.id = u(id);
    encounter.slug = slug.to_owned();
    encounter.name = name.to_owned();
    encounter.participants = vec![crpg_data::EncounterParticipant {
        placement: participant,
        initiative: 10,
    }];
    encounter.engage = engage;
    put(files, file_path, &Document::Encounter(encounter));
    edit(files, "locale/en.json", |document| {
        let Document::Locale(locale) = document else {
            panic!("expected locale document");
        };
        locale
            .strings
            .insert(name.to_owned(), "Encounter".to_owned());
    });
}

fn rulesets_of(definition: &GameDefinition) -> Vec<Ulid> {
    definition.rulesets()
}

// A1
#[test]
fn entry_encounters_of_the_shipped_shapes() {
    let basic = ok(&fixture("basic"));
    assert_eq!(
        basic.definition.entry_encounters(),
        vec![EntryEncounter {
            id: u(21),
            ruleset: u(18),
            engage: None,
        }]
    );

    // demo/adventure: the same entry encounter with one proximity trigger
    // and the second hero's placement and participant.
    let mut adventure = fixture("basic");
    add_second_hero(&mut adventure);
    edit(&mut adventure, "encounters/first-blood.json", |document| {
        let Document::Encounter(encounter) = document else {
            panic!("expected encounter document");
        };
        encounter.engage = Some(vec![EngageTriggerWire::Proximity {
            distance: Fx16_16::from_raw(262_144),
        }]);
    });
    let adventure = ok(&adventure);
    assert_eq!(
        adventure.definition.entry_encounters(),
        vec![EntryEncounter {
            id: u(21),
            ruleset: u(18),
            engage: Some(1),
        }]
    );
}

// A2
#[test]
fn entry_encounters_keep_order_and_skip_other_areas() {
    let mut files = fixture("basic");
    add_second_area(&mut files, 62, "elsewhere", "fixture.elsewhere");
    add_placement(&mut files, "elsewhere", u(62), second_area_placement(63));

    // encounters/a-second.json: a copy of first-blood with id u(60) and
    // "engage": [].
    let source =
        read_document(&files[&path("encounters/first-blood.json")]).expect("encounter reads");
    let Document::Encounter(mut a_second) = source else {
        panic!("expected encounter document");
    };
    a_second.id = u(60);
    a_second.slug = "a-second".to_owned();
    a_second.name = "fixture.a-second".to_owned();
    a_second.engage = Some(Vec::new());
    put(
        &mut files,
        "encounters/a-second.json",
        &Document::Encounter(a_second),
    );
    edit(&mut files, "locale/en.json", |document| {
        let Document::Locale(locale) = document else {
            panic!("expected locale document");
        };
        locale
            .strings
            .insert("fixture.a-second".to_owned(), "A Second".to_owned());
    });

    // encounters/z-elsewhere.json: its only participant is in the second area.
    add_encounter(
        &mut files,
        "encounters/z-elsewhere.json",
        64,
        "z-elsewhere",
        "fixture.z-elsewhere",
        u(63),
        None,
    );

    let compiled = ok(&files);
    assert_eq!(
        compiled.definition.entry_encounters(),
        vec![
            EntryEncounter {
                id: u(60),
                ruleset: u(18),
                engage: Some(0),
            },
            EntryEncounter {
                id: u(21),
                ruleset: u(18),
                engage: None,
            },
        ]
    );
}

// A3
#[test]
fn rulesets_lists_every_ruleset() {
    let basic = fixture("basic");
    let compiled = ok(&basic);
    assert_eq!(rulesets_of(&compiled.definition), vec![u(18)]);

    let mut with_second = basic;
    let source =
        read_document(&with_second[&path("rulesets/minimal-d6.json")]).expect("ruleset reads");
    let Document::Ruleset(mut ruleset) = source else {
        panic!("expected ruleset document");
    };
    ruleset.id = u(61);
    ruleset.slug = "second".to_owned();
    ruleset.name = "fixture.second".to_owned();
    ruleset.package = "second".parse().expect("package id");
    put(
        &mut with_second,
        "rulesets/z.json",
        &Document::Ruleset(ruleset),
    );
    edit(&mut with_second, "locale/en.json", |document| {
        let Document::Locale(locale) = document else {
            panic!("expected locale document");
        };
        locale
            .strings
            .insert("fixture.second".to_owned(), "Second".to_owned());
    });

    let compiled = ok(&with_second);
    assert_eq!(compiled.definition.rulesets(), vec![u(18), u(61)]);
}

fn path(text: &str) -> SourcePath {
    text.parse().expect("fixture source path")
}
