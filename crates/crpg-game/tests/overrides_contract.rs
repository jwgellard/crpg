#![forbid(unsafe_code)]
//! Independent contract tests for T193c overrides, placed creatures, specs and
//! records (O1-O7, Readings 8-11, P-1..P-5). Everything except the unmodified
//! fixtures is built in memory here from `tasks/T193.md`.

mod support;

use std::collections::BTreeMap;

use crpg_core::{EntityId, Fx16_16, Ulid};
use crpg_data::{
    asset_digest, assets_lock_digest, read_document, write_document, AssetRecord, Diagnostic,
    DiagnosticCode, Document, EncounterParticipant, ExprWire, Faction, OverrideValue, Placement,
    Severity, SourcePath, StatDecl, StatKindWire, StatValueWire, Transform,
};
use crpg_game::{compile, CompileError, Compiled, ENGINE_VERSION};
use crpg_sim::{register_creature, side_of, start_encounter, state_hash, Side, World};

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

fn invalid(files: &Files) -> Vec<Diagnostic> {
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

/// Factions R `u(103)` and S `u(104)` with their locale keys.
fn add_factions(files: &mut Files) {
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

/// A second ruleset (`u(108)`) at a path that sorts after `minimal-d6.json`.
fn add_second_ruleset(files: &mut Files) {
    let source = read_document(&files[&path("rulesets/minimal-d6.json")]).expect("ruleset reads");
    let Document::Ruleset(mut ruleset) = source else {
        panic!("expected ruleset document")
    };
    ruleset.id = u(108);
    ruleset.slug = "second".to_owned();
    ruleset.name = "fixture.second".to_owned();
    ruleset.package = "second".parse().expect("package id");
    put(files, "rulesets/second.json", &Document::Ruleset(ruleset));
    edit(files, "locale/en.json", |document| {
        let Document::Locale(locale) = document else {
            panic!("expected locale document")
        };
        locale
            .strings
            .insert("fixture.second".to_owned(), "Second".to_owned());
    });
}

/// Adds a `luck` stat declaration to one ruleset document.
fn add_luck(files: &mut Files, ruleset_path: &str, kind: StatKindWire, derived: Option<ExprWire>) {
    edit(files, ruleset_path, |document| {
        let Document::Ruleset(ruleset) = document else {
            panic!("expected ruleset document")
        };
        ruleset.stats.push(StatDecl {
            name: "luck".to_owned(),
            kind,
            derived,
        });
    });
}

/// Rewrites the `luck` declaration of one ruleset document.
fn redeclare_luck(
    files: &mut Files,
    ruleset_path: &str,
    kind: StatKindWire,
    derived: Option<ExprWire>,
) {
    edit(files, ruleset_path, |document| {
        let Document::Ruleset(ruleset) = document else {
            panic!("expected ruleset document")
        };
        let stat = ruleset
            .stats
            .iter_mut()
            .find(|stat| stat.name == "luck")
            .expect("ruleset declares luck");
        stat.kind = kind;
        stat.derived = derived;
    });
}

/// Gives both fixture creatures a whole `luck` value so P-2 accepts the key.
fn give_luck(files: &mut Files) {
    for source in ["creatures/hero.json", "creatures/goblin.json"] {
        edit(files, source, |document| {
            let Document::Creature(creature) = document else {
                panic!("expected creature document")
            };
            creature
                .stats
                .insert("luck".to_owned(), Fx16_16::from_raw(65_536));
        });
    }
}

fn start(definition: &crpg_game::GameDefinition) -> World {
    let tables = definition.spec_tables();
    let spec = tables.encounter(u(21)).expect("encounter N exists");
    let mut world = World::new(7);
    start_encounter(&mut world, &spec).expect("encounter N starts");
    world
}

fn ent(world: &World, placement: Ulid) -> EntityId {
    world
        .combatants()
        .iter()
        .find(|(_, combatant)| combatant.placement() == placement)
        .map(|(id, _)| id)
        .expect("combatant exists")
}

// --------------------------------------------------------------------- O1

#[test]
fn o1_stat_override_fights_with_it() {
    let mut files = basic();
    add_second_hero(&mut files);
    set_override(
        &mut files,
        0,
        "/stats/health",
        OverrideValue::Integer(983_040),
    );

    let compiled = compile_ok(&files);
    let definition = &compiled.definition;

    let e = definition.placed_creature(u(14)).expect("E is placed");
    assert_eq!(e.area(), u(13));
    assert_eq!(e.creature().id, u(16));
    assert_eq!(e.creature().stats["health"], Fx16_16::from_raw(983_040));
    assert_eq!(
        e.placement(),
        &Placement {
            id: u(14),
            slug: "hero-spawn".to_owned(),
            name: "fixture.hero-spawn".to_owned(),
            note: None,
            prefab: u(16),
            transform: authored_transform(),
            overrides: BTreeMap::from([(
                "/stats/health".to_owned(),
                OverrideValue::Integer(983_040),
            )]),
            tags: Vec::new(),
        }
    );

    let q2 = definition.placed_creature(u(102)).expect("Q2 is placed");
    assert_eq!(q2.creature().id, u(16));
    assert_eq!(q2.creature().stats["health"], Fx16_16::from_raw(655_360));

    let world = start(definition);
    let e_entity = ent(&world, u(14));
    let q2_entity = ent(&world, u(102));
    let f_entity = ent(&world, u(15));
    let e_combatant = world.combatants().get(e_entity).expect("E combatant");
    assert_eq!((e_combatant.health(), e_combatant.max_health()), (15, 15));
    let q2_combatant = world.combatants().get(q2_entity).expect("Q2 combatant");
    assert_eq!((q2_combatant.health(), q2_combatant.max_health()), (10, 10));
    let f_combatant = world.combatants().get(f_entity).expect("F combatant");
    assert_eq!((f_combatant.health(), f_combatant.max_health()), (6, 6));
}

// --------------------------------------------------------------------- O2

#[test]
fn o2_stat_override_on_a_record() {
    let mut files = basic();
    add_second_hero(&mut files);
    set_override(
        &mut files,
        0,
        "/stats/health",
        OverrideValue::Integer(983_040),
    );

    let compiled = compile_ok(&files);
    let definition = &compiled.definition;
    let spec = definition
        .creature_spec(u(14), u(18))
        .expect("E and J have a creature spec");
    let mut world = World::new_in_area(7, u(13));
    let entity = register_creature(&mut world, &spec).expect("E registers");
    assert_eq!(
        world.creatures().get(entity).expect("E record").health(),
        15
    );

    assert!(definition.creature_spec(u(14), u(999)).is_none());
    assert!(definition.creature_spec(u(999), u(18)).is_none());
}

// --------------------------------------------------------------------- O3

#[test]
fn o3_faction_override_changes_side() {
    let mut files = basic();
    add_second_hero(&mut files);
    add_factions(&mut files);
    edit(&mut files, "creatures/hero.json", |document| {
        let Document::Creature(creature) = document else {
            panic!("expected creature document")
        };
        creature.faction = Some(u(104));
    });
    set_override(&mut files, 0, "/faction", OverrideValue::Null);
    set_override(
        &mut files,
        1,
        "/faction",
        OverrideValue::Text(u(103).to_string()),
    );

    let compiled = compile_ok(&files);
    let definition = &compiled.definition;

    assert_eq!(
        definition
            .placed_creature(u(15))
            .expect("F is placed")
            .creature()
            .faction,
        Some(u(103))
    );
    assert_eq!(
        definition
            .placed_creature(u(14))
            .expect("E is placed")
            .creature()
            .faction,
        None
    );
    assert_eq!(
        definition
            .placed_creature(u(102))
            .expect("Q2 is placed")
            .creature()
            .faction,
        Some(u(104))
    );

    let world = start(definition);
    let f_entity = ent(&world, u(15));
    let e_entity = ent(&world, u(14));
    let q2_entity = ent(&world, u(102));
    assert_eq!(side_of(&world, f_entity), Some(Side::Faction(u(103))));
    assert_eq!(side_of(&world, e_entity), Some(Side::Alone(e_entity)));
    assert_eq!(side_of(&world, q2_entity), Some(Side::Faction(u(104))));

    let f_side = side_of(&world, f_entity).expect("F has a side");
    let q2_side = side_of(&world, q2_entity).expect("Q2 has a side");
    assert!(definition.relations().opposed(f_side, q2_side));

    let presentation = definition.presentation();
    assert_eq!(
        presentation.combatant(u(15)),
        ("Goblin".to_owned(), "Red".to_owned())
    );
    assert_eq!(
        presentation.combatant(u(14)),
        ("Hero".to_owned(), "Hero".to_owned())
    );
    assert_eq!(
        presentation.combatant(u(102)),
        ("Hero".to_owned(), "Blue".to_owned())
    );
}

// --------------------------------------------------------------------- O4

#[test]
fn o4_model_override_compiles_with_a_warning() {
    let mut files = basic();
    // Known erratum: the contract's key `models/goblin.glb` cannot be built
    // because `validate_assets_lock` requires the `assets/` prefix, so the
    // lock record and override value use `assets/models/goblin.glb`.
    let asset_key = "assets/models/goblin.glb";
    set_override(
        &mut files,
        0,
        "/model",
        OverrideValue::Text(asset_key.to_owned()),
    );

    let lock_path = path("assets/assets.lock");
    let Document::AssetsLock(mut lock) = read_document(&files[&lock_path]).expect("lock reads")
    else {
        panic!("expected assets lock")
    };
    lock.assets.insert(
        path(asset_key),
        AssetRecord {
            hash: asset_digest(b"model"),
            import: BTreeMap::new(),
        },
    );
    let assets_digest = assets_lock_digest(&lock).expect("assets lock digest");
    put(
        &mut files,
        "assets/assets.lock",
        &Document::AssetsLock(lock),
    );

    let campaign_lock_path = path("campaign.lock");
    let Document::CampaignLock(mut campaign_lock) =
        read_document(&files[&campaign_lock_path]).expect("campaign lock reads")
    else {
        panic!("expected campaign lock")
    };
    campaign_lock.assets_lock = assets_digest;
    put(
        &mut files,
        "campaign.lock",
        &Document::CampaignLock(campaign_lock),
    );

    let compiled = compile_ok(&files);
    assert!(compiled.findings.iter().any(|finding| {
        finding.severity == Severity::Warning
            && finding.code == DiagnosticCode::NotExecuted
            && finding.file.as_ref().map(SourcePath::as_str) == Some("areas/start/placements.json")
            && finding.pointer == "/placements/0/overrides/~1model"
    }));
    assert_eq!(
        compiled
            .definition
            .placed_creature(u(14))
            .expect("E is placed")
            .creature()
            .model,
        None
    );
}

// --------------------------------------------------------------------- O5

fn p2_error(placement_index: usize, key: &str, stat: &str, prefab: u128) -> Diagnostic {
    let escaped = key.replace('~', "~0").replace('/', "~1");
    Diagnostic {
        file: Some(path("areas/start/placements.json")),
        pointer: format!("/placements/{placement_index}/overrides/{escaped}"),
        severity: Severity::Error,
        code: DiagnosticCode::UnknownOverrideField,
        message: format!(
            "override {key} names stat {stat}, which creature {} does not have",
            u(prefab)
        ),
        suggested_fix: Some(
            "override a stat the creature has, or add the stat to the creature".to_owned(),
        ),
    }
}

#[test]
fn o5_absent_stat_is_refused() {
    let mut files = basic();
    set_override(&mut files, 0, "/stats/luck", OverrideValue::Integer(65536));
    let findings = invalid(&files);
    assert_eq!(
        findings.last(),
        Some(&p2_error(0, "/stats/luck", "luck", 16))
    );
}

#[test]
fn o5b_absent_stat_wins_over_unusable_value() {
    let mut files = basic();
    set_override(&mut files, 0, "/stats/luck", OverrideValue::Integer(65537));
    let findings = invalid(&files);
    assert_eq!(
        findings.last(),
        Some(&p2_error(0, "/stats/luck", "luck", 16))
    );
    assert!(!findings
        .iter()
        .any(|finding| finding.code == DiagnosticCode::InvalidStatValue));
}

// --------------------------------------------------------------------- O6

fn p3_error(
    placement_index: usize,
    key: &str,
    stat: &str,
    value: i64,
    ruleset: u128,
) -> Diagnostic {
    let escaped = key.replace('~', "~0").replace('/', "~1");
    Diagnostic {
        file: Some(path("areas/start/placements.json")),
        pointer: format!("/placements/{placement_index}/overrides/{escaped}"),
        severity: Severity::Error,
        code: DiagnosticCode::InvalidStatValue,
        message: format!(
            "override {key} gives {stat} the value {value}, which ruleset {} cannot use",
            u(ruleset)
        ),
        suggested_fix: Some("use a whole-number stat value; health must be positive".to_owned()),
    }
}

#[test]
fn o6_unusable_stat_is_refused() {
    for value in [65537, 0] {
        let mut files = basic();
        set_override(
            &mut files,
            0,
            "/stats/health",
            OverrideValue::Integer(value),
        );
        let findings = invalid(&files);
        assert_eq!(
            findings.last(),
            Some(&p3_error(0, "/stats/health", "health", value, 18))
        );
    }

    // Basic + Q2 placed in D but not added to N: the placement is in no
    // encounter, and the record path would refuse the value.
    let mut files = basic();
    add_second_hero_placement(&mut files);
    set_override(&mut files, 2, "/stats/might", OverrideValue::Integer(65537));
    let findings = invalid(&files);
    assert_eq!(
        findings.last(),
        Some(&p3_error(2, "/stats/might", "might", 65537, 18))
    );

    let mut files = basic();
    add_second_hero_placement(&mut files);
    set_override(
        &mut files,
        2,
        "/stats/might",
        OverrideValue::Integer(131072),
    );
    let compiled = compile_ok(&files);
    assert_eq!(
        compiled
            .definition
            .placed_creature(u(102))
            .expect("Q2 is placed")
            .creature()
            .stats["might"],
        Fx16_16::from_raw(131_072)
    );
}

#[test]
fn o6_p3_skips_non_base_int_declarations() {
    // A derived Int declaration does not refuse a non-whole value.
    let mut files = basic();
    give_luck(&mut files);
    add_luck(
        &mut files,
        "rulesets/minimal-d6.json",
        StatKindWire::Int,
        Some(ExprWire::Literal(StatValueWire::Int(5))),
    );
    set_override(&mut files, 0, "/stats/luck", OverrideValue::Integer(65537));
    let compiled = compile_ok(&files);
    assert_eq!(
        compiled
            .definition
            .placed_creature(u(14))
            .expect("E is placed")
            .creature()
            .stats["luck"],
        Fx16_16::from_raw(65537)
    );

    // A non-Int declaration does not refuse a non-whole value either.
    let mut files = basic();
    give_luck(&mut files);
    add_luck(
        &mut files,
        "rulesets/minimal-d6.json",
        StatKindWire::Fixed,
        None,
    );
    set_override(&mut files, 0, "/stats/luck", OverrideValue::Integer(65537));
    let compiled = compile_ok(&files);
    assert_eq!(
        compiled
            .definition
            .placed_creature(u(14))
            .expect("E is placed")
            .creature()
            .stats["luck"],
        Fx16_16::from_raw(65537)
    );
}

#[test]
fn o6_p3_names_first_ruleset_in_document_order() {
    // Both rulesets declare luck as a base Int: the first in key order wins.
    let mut files = basic();
    give_luck(&mut files);
    add_luck(
        &mut files,
        "rulesets/minimal-d6.json",
        StatKindWire::Int,
        None,
    );
    add_second_ruleset(&mut files);
    set_override(&mut files, 0, "/stats/luck", OverrideValue::Integer(65537));
    let findings = invalid(&files);
    assert_eq!(
        findings.last(),
        Some(&p3_error(0, "/stats/luck", "luck", 65537, 18))
    );

    // First ruleset declares it derived: the second one is named.
    redeclare_luck(
        &mut files,
        "rulesets/minimal-d6.json",
        StatKindWire::Int,
        Some(ExprWire::Literal(StatValueWire::Int(5))),
    );
    let findings = invalid(&files);
    assert_eq!(
        findings.last(),
        Some(&p3_error(0, "/stats/luck", "luck", 65537, 108))
    );

    // First ruleset declares it non-Int: the second one is named too.
    redeclare_luck(
        &mut files,
        "rulesets/minimal-d6.json",
        StatKindWire::Fixed,
        None,
    );
    let findings = invalid(&files);
    assert_eq!(
        findings.last(),
        Some(&p3_error(0, "/stats/luck", "luck", 65537, 108))
    );
}

// --------------------------------------------------------------------- O7

#[test]
fn o7_spec_matches_todays_assembly() {
    let files = basic();
    let compiled = compile_ok(&files);
    let definition = &compiled.definition;
    assert!(definition.spec_tables().encounter(u(999)).is_none());

    let started = start(definition);
    let campaign = support::loaded(&files);

    let encounter = campaign
        .documents
        .values()
        .find_map(|document| match document {
            Document::Encounter(encounter) if encounter.id == u(21) => Some(encounter),
            _ => None,
        })
        .expect("encounter N exists");
    let ruleset = campaign
        .documents
        .values()
        .find_map(|document| match document {
            Document::Ruleset(ruleset) if ruleset.id == encounter.ruleset => Some(ruleset),
            _ => None,
        })
        .expect("N's ruleset exists");

    let mut abilities: BTreeMap<Ulid, &crpg_data::Ability> = BTreeMap::new();
    let mut outcome_tables: BTreeMap<Ulid, &crpg_data::OutcomeTable> = BTreeMap::new();
    let mut placements: BTreeMap<Ulid, crpg_sim::PlacementAndArea<'_>> = BTreeMap::new();
    let mut creatures: BTreeMap<Ulid, &crpg_data::Creature> = BTreeMap::new();
    let mut effects: BTreeMap<Ulid, &crpg_data::Effect> = BTreeMap::new();
    for document in campaign.documents.values() {
        match document {
            Document::Ability(ability) => {
                abilities.entry(ability.id).or_insert(ability);
            }
            Document::OutcomeTable(table) => {
                outcome_tables.entry(table.id).or_insert(table);
            }
            Document::Creature(creature) => {
                creatures.entry(creature.id).or_insert(creature);
            }
            Document::Effect(effect) => {
                effects.entry(effect.id).or_insert(effect);
            }
            Document::Placements(placements_document) => {
                for placement in &placements_document.placements {
                    placements
                        .entry(placement.id)
                        .or_insert(crpg_sim::PlacementAndArea {
                            placement,
                            area: placements_document.area,
                        });
                }
            }
            _ => {}
        }
    }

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
    let mut manual = World::new(7);
    start_encounter(&mut manual, &spec).expect("manual spec starts");
    assert_eq!(state_hash(&started), state_hash(&manual));
}
