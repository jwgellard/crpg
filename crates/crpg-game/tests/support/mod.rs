//! Shared fixture and edit helpers for `crpg-game`'s integration tests.
//!
//! This is the only file in the crate's tests that touches `std::fs`: the
//! fixtures are read once here and then edited in memory (Reading 18, G2).

#![allow(dead_code)]

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::str::FromStr;

use crpg_core::{EntityId, Fx16_16, Ulid};
use crpg_data::{
    Bounds, Document, EncounterParticipant, Faction, LoadedCampaign, OverrideValue, Placement,
    Prop, SourcePath, Transform,
};
use crpg_game::{campaign_document_path, compile, Compiled, GameDefinition, ENGINE_VERSION};
use crpg_sim::World;

/// The notation's `u(n)`: `Ulid::from_u128(n)`.
pub fn u(n: u128) -> Ulid {
    Ulid::from_u128(n)
}

/// Reads one fixture directory below `tests/fixtures/`, keeping every regular
/// file whose relative path [`campaign_document_path`] classifies as a
/// document (other files, such as `.gitattributes`, are skipped).
pub fn fixture(name: &str) -> BTreeMap<SourcePath, Vec<u8>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name);
    let mut files = BTreeMap::new();
    collect(&root, &root, &mut files);
    assert!(!files.is_empty(), "fixture {name} has no documents");
    files
}

fn collect(root: &Path, dir: &Path, files: &mut BTreeMap<SourcePath, Vec<u8>>) {
    for entry in fs::read_dir(dir).expect("read fixture directory") {
        let path = entry.expect("directory entry").path();
        if path.is_dir() {
            collect(root, &path, files);
            continue;
        }
        let relative = path.strip_prefix(root).expect("relative fixture path");
        let relative_text = relative.to_string_lossy().replace('\\', "/");
        match campaign_document_path(&relative_text) {
            Ok(Some(source_path)) => {
                files.insert(source_path, fs::read(&path).expect("read fixture file"));
            }
            Ok(None) => {}
            Err(error) => panic!("fixture path {relative_text:?}: {error}"),
        }
    }
}

/// `loaded(f)`: the fixture loaded with this build's engine version.
pub fn loaded(files: &BTreeMap<SourcePath, Vec<u8>>) -> LoadedCampaign {
    crpg_data::load_campaign(
        files,
        &ENGINE_VERSION.parse().expect("engine version parses"),
    )
    .expect("fixture loads")
}

/// `ok(f)`: compile at this build's engine version, expecting success.
pub fn ok(files: &BTreeMap<SourcePath, Vec<u8>>) -> Compiled {
    compile(files, ENGINE_VERSION).expect("fixture compiles")
}

/// `put(f, path, d)`: inserts `write_document(&d)` at `path`.
pub fn put(files: &mut BTreeMap<SourcePath, Vec<u8>>, path: &str, document: &Document) {
    let key = SourcePath::from_str(path).expect("fixture source path");
    let bytes = crpg_data::write_document(document).expect("inserted document writes");
    files.insert(key, bytes);
}

/// `edit(f, path, |d| …)`: rewrites one fixture document in place.
pub fn edit(
    files: &mut BTreeMap<SourcePath, Vec<u8>>,
    path: &str,
    apply: impl FnOnce(&mut Document),
) {
    let key = SourcePath::from_str(path).expect("fixture source path");
    let mut document =
        crpg_data::read_document(files.get(&key).expect("fixture file")).expect("fixture reads");
    apply(&mut document);
    let bytes = crpg_data::write_document(&document).expect("edited document writes");
    files.insert(key, bytes);
}

/// `bytes_edit(f, path, from, to)`: replaces the single occurrence of `from`
/// in the raw bytes of `path` with `to`.
pub fn bytes_edit(files: &mut BTreeMap<SourcePath, Vec<u8>>, path: &str, from: &str, to: &str) {
    let key = SourcePath::from_str(path).expect("fixture source path");
    let bytes = files.get_mut(&key).expect("fixture file");
    let text = std::str::from_utf8(bytes).expect("fixture file is UTF-8");
    let occurrences = text.matches(from).count();
    assert_eq!(
        occurrences, 1,
        "expected one occurrence of {from:?} in {path}, found {occurrences}"
    );
    *bytes = text.replacen(from, to, 1).into_bytes();
}

/// The authored transform of the fixture placements E and F.
pub fn authored_transform() -> Transform {
    Transform {
        position: [Fx16_16::ZERO; 3],
        rotation: [Fx16_16::ZERO; 3],
        scale: [Fx16_16::ONE; 3],
    }
}

/// The authored bounds of the fixture area D.
pub fn start_bounds() -> Bounds {
    Bounds {
        min: [Fx16_16::ZERO; 3],
        max: [Fx16_16::from_raw(65_536); 3],
    }
}

/// `start(def)`: `World::new(7)` after starting encounter N from `def`.
pub fn start(definition: &GameDefinition) -> World {
    let tables = definition.spec_tables();
    let spec = tables.encounter(u(21)).expect("fixture encounter exists");
    let mut world = World::new(7);
    crpg_sim::start_encounter(&mut world, &spec).expect("fixture encounter starts");
    world
}

/// `ent(w, p)`: the combatant entity whose placement is `p`.
pub fn ent(world: &World, placement: Ulid) -> EntityId {
    world
        .combatants()
        .iter()
        .find(|(_, combatant)| combatant.placement() == placement)
        .map(|(id, _)| id)
        .expect("fixture combatant exists")
}

/// Sets one override on the placement at `index` in `placements.json`.
pub fn set_override(
    files: &mut BTreeMap<SourcePath, Vec<u8>>,
    index: usize,
    key: &str,
    value: OverrideValue,
) {
    edit(files, "areas/start/placements.json", |document| {
        let Document::Placements(placements) = document else {
            panic!("expected placements document");
        };
        placements.placements[index]
            .overrides
            .insert(key.to_owned(), value);
    });
}

/// Adds Q2's placement `u(102)` to D's placements document only.
pub fn add_second_hero_placement(files: &mut BTreeMap<SourcePath, Vec<u8>>) {
    edit(files, "areas/start/placements.json", |document| {
        let Document::Placements(placements) = document else {
            panic!("expected placements document");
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

/// Adds Q2's placement `u(102)` and its N participant (initiative 8).
pub fn add_second_hero(files: &mut BTreeMap<SourcePath, Vec<u8>>) {
    add_second_hero_placement(files);
    edit(files, "encounters/first-blood.json", |document| {
        let Document::Encounter(encounter) = document else {
            panic!("expected encounter document");
        };
        encounter.participants.push(EncounterParticipant {
            placement: u(102),
            initiative: 8,
        });
    });
}

/// Adds factions R `u(103)` and S `u(104)` with empty relations and their
/// locale strings.
pub fn add_factions(files: &mut BTreeMap<SourcePath, Vec<u8>>) {
    put(
        files,
        "factions/red.json",
        &Document::Faction(Faction {
            id: u(103),
            slug: "red".to_owned(),
            name: "fixture.red".to_owned(),
            note: None,
            relations: Vec::new(),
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
            relations: Vec::new(),
        }),
    );
    edit(files, "locale/en.json", |document| {
        let Document::Locale(locale) = document else {
            panic!("expected locale document");
        };
        locale
            .strings
            .insert("fixture.red".to_owned(), "Red".to_owned());
        locale
            .strings
            .insert("fixture.blue".to_owned(), "Blue".to_owned());
    });
}

/// Adds prop prefab `u(107)` and its D placement `u(106)` with locale strings.
pub fn add_prop(files: &mut BTreeMap<SourcePath, Vec<u8>>) {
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
            panic!("expected placements document");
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
            panic!("expected locale document");
        };
        locale
            .strings
            .insert("fixture.crate".to_owned(), "Crate".to_owned());
        locale
            .strings
            .insert("fixture.crate-spot".to_owned(), "Crate Spot".to_owned());
    });
}
