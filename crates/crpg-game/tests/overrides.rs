#![forbid(unsafe_code)]
//! T193c contract tests: placed creatures, overrides and specs (O1–O7).

mod support;

use std::collections::BTreeMap;

use crpg_core::{Fx16_16, Ulid};
use crpg_data::{
    asset_digest, assets_lock_digest, read_document, AssetRecord, Diagnostic, DiagnosticCode,
    Document, OverrideValue, Placement, Severity, SourcePath,
};
use crpg_game::{compile, CompileError, ENGINE_VERSION};
use crpg_sim::{state_hash, PlacementAndArea, Side, World};
use support::{
    add_factions, add_second_hero, add_second_hero_placement, edit, ent, fixture, loaded, ok, put,
    set_override, start, u,
};

fn source_path(path: &str) -> SourcePath {
    path.parse().expect("a fixture source path")
}

fn authored_placement(files: &BTreeMap<SourcePath, Vec<u8>>, index: usize) -> Placement {
    let key = source_path("areas/start/placements.json");
    match read_document(&files[&key]).expect("placements read") {
        Document::Placements(placements) => placements.placements[index].clone(),
        _ => panic!("expected placements document"),
    }
}

// O1
#[test]
fn stat_override_fights_with_it() {
    let mut files = fixture("basic");
    add_second_hero(&mut files);
    set_override(
        &mut files,
        0,
        "/stats/health",
        OverrideValue::Integer(983040),
    );
    let compiled = ok(&files);
    let definition = &compiled.definition;
    let hero = definition.placed_creature(u(14)).expect("E is placed");
    assert_eq!(hero.creature().stats["health"], Fx16_16::from_raw(983040));
    assert_eq!(hero.creature().id, u(16));
    assert_eq!(hero.placement(), &authored_placement(&files, 0));
    let second = definition.placed_creature(u(102)).expect("Q2 is placed");
    assert_eq!(second.creature().stats["health"], Fx16_16::from_raw(655360));

    let world = start(definition);
    for (placement, expected) in [(u(14), 15u32), (u(102), 10), (u(15), 6)] {
        let entity = ent(&world, placement);
        let combatant = world.combatants().get(entity).expect("combatant");
        assert_eq!(combatant.health(), expected);
        assert_eq!(combatant.max_health(), expected);
    }
}

// O2
#[test]
fn stat_override_on_a_record() {
    let mut files = fixture("basic");
    add_second_hero(&mut files);
    set_override(
        &mut files,
        0,
        "/stats/health",
        OverrideValue::Integer(983040),
    );
    let compiled = ok(&files);
    let definition = &compiled.definition;
    let mut world = World::new_in_area(7, u(13));
    let spec = definition.creature_spec(u(14), u(18)).expect("E under J");
    let entity = crpg_sim::register_creature(&mut world, &spec).expect("record registers");
    let record = world.creatures().get(entity).expect("record");
    assert_eq!(record.health(), 15);
    assert!(definition.creature_spec(u(14), u(999)).is_none());
    assert!(definition.creature_spec(u(999), u(18)).is_none());
}

// O3
#[test]
fn faction_override_changes_side() {
    let mut files = fixture("basic");
    add_second_hero(&mut files);
    add_factions(&mut files);
    edit(&mut files, "creatures/hero.json", |document| {
        let Document::Creature(creature) = document else {
            panic!("expected creature document");
        };
        creature.faction = Some(u(104));
    });
    set_override(
        &mut files,
        1,
        "/faction",
        OverrideValue::Text(u(103).to_string()),
    );
    set_override(&mut files, 0, "/faction", OverrideValue::Null);
    let compiled = ok(&files);
    let definition = &compiled.definition;
    assert_eq!(
        definition
            .placed_creature(u(15))
            .unwrap()
            .creature()
            .faction,
        Some(u(103))
    );
    assert_eq!(
        definition
            .placed_creature(u(14))
            .unwrap()
            .creature()
            .faction,
        None
    );
    assert_eq!(
        definition
            .placed_creature(u(102))
            .unwrap()
            .creature()
            .faction,
        Some(u(104))
    );

    let world = start(definition);
    let goblin = ent(&world, u(15));
    let hero = ent(&world, u(14));
    let second = ent(&world, u(102));
    assert_eq!(
        crpg_sim::side_of(&world, goblin),
        Some(Side::Faction(u(103)))
    );
    assert_eq!(crpg_sim::side_of(&world, hero), Some(Side::Alone(hero)));
    assert_eq!(
        crpg_sim::side_of(&world, second),
        Some(Side::Faction(u(104)))
    );
    let goblin_side = crpg_sim::side_of(&world, goblin).expect("side");
    let second_side = crpg_sim::side_of(&world, second).expect("side");
    assert!(definition.relations().opposed(goblin_side, second_side));

    assert_eq!(
        definition.presentation().combatant(u(15)),
        ("Goblin".to_owned(), "Red".to_owned())
    );
    assert_eq!(
        definition.presentation().combatant(u(14)),
        ("Hero".to_owned(), "Hero".to_owned())
    );
    assert_eq!(
        definition.presentation().combatant(u(102)),
        ("Hero".to_owned(), "Blue".to_owned())
    );
}

// O4
#[test]
fn model_override_compiles_with_a_warning() {
    let mut files = fixture("basic");
    let asset = "assets/models/goblin.glb";
    let assets_path = source_path("assets/assets.lock");
    let Document::AssetsLock(mut lock) =
        read_document(&files[&assets_path]).expect("assets lock reads")
    else {
        panic!("expected assets lock");
    };
    lock.assets.insert(
        source_path(asset),
        AssetRecord {
            hash: asset_digest(b"model"),
            import: BTreeMap::new(),
        },
    );
    let digest = assets_lock_digest(&lock).expect("assets lock digest");
    put(
        &mut files,
        "assets/assets.lock",
        &Document::AssetsLock(lock),
    );
    edit(&mut files, "campaign.lock", |document| {
        let Document::CampaignLock(lock) = document else {
            panic!("expected campaign lock");
        };
        lock.assets_lock = digest;
    });
    set_override(
        &mut files,
        0,
        "/model",
        OverrideValue::Text(asset.to_owned()),
    );
    let compiled = ok(&files);
    let placements_path = source_path("areas/start/placements.json");
    assert!(compiled.findings.iter().any(|finding| {
        finding.severity == Severity::Warning
            && finding.code == DiagnosticCode::NotExecuted
            && finding.file.as_ref() == Some(&placements_path)
            && finding.pointer == "/placements/0/overrides/~1model"
    }));
    assert_eq!(
        compiled
            .definition
            .placed_creature(u(14))
            .unwrap()
            .creature()
            .model,
        None
    );
}

// O5
#[test]
fn absent_stat_is_refused() {
    let mut files = fixture("basic");
    set_override(&mut files, 0, "/stats/luck", OverrideValue::Integer(65536));
    let error = compile(&files, ENGINE_VERSION).unwrap_err();
    let CompileError::Invalid(findings) = &error else {
        panic!("expected Invalid, got {error:?}");
    };
    let expected = Diagnostic {
        file: Some(source_path("areas/start/placements.json")),
        pointer: "/placements/0/overrides/~1stats~1luck".to_owned(),
        severity: Severity::Error,
        code: DiagnosticCode::UnknownOverrideField,
        message: format!(
            "override /stats/luck names stat luck, which creature {} does not have",
            u(16)
        ),
        suggested_fix: Some(
            "override a stat the creature has, or add the stat to the creature".to_owned(),
        ),
    };
    assert_eq!(findings.last(), Some(&expected));
}

fn expect_unusable(
    files: &mut BTreeMap<SourcePath, Vec<u8>>,
    index: usize,
    stat: &str,
    value: i64,
) {
    set_override(
        files,
        index,
        &format!("/stats/{stat}"),
        OverrideValue::Integer(value),
    );
    let error = compile(files, ENGINE_VERSION).unwrap_err();
    let CompileError::Invalid(findings) = &error else {
        panic!("expected Invalid, got {error:?}");
    };
    let expected = Diagnostic {
        file: Some(source_path("areas/start/placements.json")),
        pointer: format!("/placements/{index}/overrides/~1stats~1{stat}"),
        severity: Severity::Error,
        code: DiagnosticCode::InvalidStatValue,
        message: format!(
            "override /stats/{stat} gives {stat} the value {value}, which ruleset {} cannot use",
            u(18)
        ),
        suggested_fix: Some("use a whole-number stat value; health must be positive".to_owned()),
    };
    assert_eq!(findings.last(), Some(&expected));
}

// O6
#[test]
fn unusable_stat_is_refused() {
    let mut fractional_health = fixture("basic");
    expect_unusable(&mut fractional_health, 0, "health", 65537);

    let mut zero_health = fixture("basic");
    expect_unusable(&mut zero_health, 0, "health", 0);

    let mut fractional_might = fixture("basic");
    add_second_hero_placement(&mut fractional_might);
    expect_unusable(&mut fractional_might, 2, "might", 65537);

    let mut whole_might = fixture("basic");
    add_second_hero_placement(&mut whole_might);
    set_override(
        &mut whole_might,
        2,
        "/stats/might",
        OverrideValue::Integer(131072),
    );
    let compiled = ok(&whole_might);
    assert_eq!(
        compiled
            .definition
            .placed_creature(u(102))
            .unwrap()
            .creature()
            .stats["might"],
        Fx16_16::from_raw(131072)
    );
}

// O7
#[test]
fn spec_matches_todays_assembly() {
    let files = fixture("basic");
    let compiled = ok(&files);
    let definition = &compiled.definition;
    let actual = start(definition);
    let expected = reference_start(&files);
    assert_eq!(state_hash(&actual), state_hash(&expected));
    assert!(definition.spec_tables().encounter(u(999)).is_none());
}

/// A world started from a spec assembled as `SpecParts::load` builds it
/// (every document by id, placements authored, creatures by prefab).
fn reference_start(files: &BTreeMap<SourcePath, Vec<u8>>) -> World {
    let campaign = loaded(files);
    let mut rulesets: BTreeMap<Ulid, &crpg_data::Ruleset> = BTreeMap::new();
    let mut abilities: BTreeMap<Ulid, &crpg_data::Ability> = BTreeMap::new();
    let mut outcome_tables: BTreeMap<Ulid, &crpg_data::OutcomeTable> = BTreeMap::new();
    let mut placements: BTreeMap<Ulid, PlacementAndArea<'_>> = BTreeMap::new();
    let mut creatures: BTreeMap<Ulid, &crpg_data::Creature> = BTreeMap::new();
    let mut effects: BTreeMap<Ulid, &crpg_data::Effect> = BTreeMap::new();
    for document in campaign.documents.values() {
        match document {
            Document::Ruleset(value) => {
                rulesets.entry(value.id).or_insert(value);
            }
            Document::Ability(value) => {
                abilities.entry(value.id).or_insert(value);
            }
            Document::OutcomeTable(value) => {
                outcome_tables.entry(value.id).or_insert(value);
            }
            Document::Effect(value) => {
                effects.entry(value.id).or_insert(value);
            }
            Document::Creature(value) => {
                creatures.entry(value.id).or_insert(value);
            }
            Document::Placements(value) => {
                for placement in &value.placements {
                    placements.insert(
                        placement.id,
                        PlacementAndArea {
                            placement,
                            area: value.area,
                        },
                    );
                }
            }
            _ => {}
        }
    }
    let encounter = campaign
        .documents
        .values()
        .find_map(|document| match document {
            Document::Encounter(value) if value.id == u(21) => Some(value),
            _ => None,
        })
        .expect("encounter N");
    let ruleset = rulesets[&encounter.ruleset];
    let spec = crpg_sim::EncounterSpec {
        encounter,
        ruleset,
        abilities: &abilities,
        outcome_tables: &outcome_tables,
        placements: &placements,
        creatures: &creatures,
        effects: &effects,
        hostility: None,
    };
    let mut world = World::new(7);
    crpg_sim::start_encounter(&mut world, &spec).expect("reference encounter starts");
    world
}
