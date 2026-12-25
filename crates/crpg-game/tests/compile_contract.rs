#![forbid(unsafe_code)]
//! Independent contract tests for T193b: `crpg_game::compile`, identity,
//! digest, entry, variables, page set and bounds.
//!
//! Written from `tasks/T193.md` (Readings 1-7 and 15-17, T193b Interface,
//! Behaviour B-1..B-9 and Tests C1-C13) through the public API only.

mod support;

use std::collections::BTreeMap;

use crpg_core::{Fx16_16, Ulid};
use crpg_data::{
    asset_digest, read_document, validate, validate_runnable, ActionSignature, ActionsDocument,
    Bounds, DataError, DataValue, Diagnostic, DiagnosticCode, Digest, Document,
    EncounterParticipant, NodeBody, Placement, PlacementsDocument, PlayerSlot, Severity,
    SourcePath, Transform, Trigger, ValueType, VarDecl, VariableScope,
};
use crpg_game::{
    compile, CampaignPagesError, CompileError, Entry, GameIdentity, CONTENT_DIGEST_TAG,
    ENGINE_VERSION,
};
use crpg_script::{
    campaign_placement_facts, Interpreter, PageVocabulary, ProblemCode, SubjectIndex,
};

use support::{authored_transform, bytes_edit, edit, fixture, loaded, ok, put, start_bounds, u};

type Files = BTreeMap<SourcePath, Vec<u8>>;

const BASIC_DIGEST_PATHS: [&str; 11] = [
    "abilities/strike.json",
    "areas/start/area.json",
    "areas/start/placements.json",
    "campaign.json",
    "creatures/goblin.json",
    "creatures/hero.json",
    "encounters/first-blood.json",
    "outcome_tables/roll-under.json",
    "rulesets/minimal-d6.json",
    "variables/campaign_state.json",
    "worlds/world.json",
];

fn key(path: &str) -> SourcePath {
    path.parse().expect("a valid source path")
}

fn ulid(text: &str) -> Ulid {
    text.parse().expect("a valid Ulid text")
}

/// The B-7 framing oracle: the tag, then per included path in key order the
/// path length and bytes, the content length and the raw content bytes.
fn framed_digest(files: &Files, paths: &[&str]) -> Digest {
    let mut framed = CONTENT_DIGEST_TAG.to_vec();
    for path in paths {
        let source = key(path);
        let bytes = &files[&source];
        let text = source.as_str();
        framed.extend_from_slice(&(text.len() as u64).to_le_bytes());
        framed.extend_from_slice(text.as_bytes());
        framed.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
        framed.extend_from_slice(bytes);
    }
    asset_digest(&framed)
}

fn made_area(files: &Files, bounds: Bounds) -> crpg_data::Area {
    let source = read_document(&files[&key("areas/start/area.json")]).expect("area reads");
    let Document::Area(mut area) = source else {
        panic!("the fixture area")
    };
    area.id = u(101);
    area.slug = "second".into();
    area.name = "fixture.second".into();
    area.bounds = bounds;
    area.neighbours.clear();
    area.ambience = None;
    area
}

/// Adds area `u(101)` at `areas/second/area.json` and its locale key.
fn add_second_area(files: &mut Files, bounds: Bounds) {
    let area = made_area(files, bounds);
    put(files, "areas/second/area.json", &Document::Area(area));
    edit(files, "locale/en.json", |document| {
        let Document::Locale(locale) = document else {
            panic!("the fixture locale")
        };
        locale
            .strings
            .insert("fixture.second".into(), "Second".into());
    });
}

/// Adds a second world `u(102)` listing the entry area `u(13)`.
fn add_second_world(files: &mut Files) {
    let source = read_document(&files[&key("worlds/world.json")]).expect("world reads");
    let Document::World(mut world) = source else {
        panic!("the fixture world")
    };
    world.id = u(102);
    world.slug = "otherworld".into();
    world.name = "fixture.otherworld".into();
    world.areas = vec![u(13)];
    world.variables.clear();
    put(files, "worlds/other.json", &Document::World(world));
    edit(files, "locale/en.json", |document| {
        let Document::Locale(locale) = document else {
            panic!("the fixture locale")
        };
        locale
            .strings
            .insert("fixture.otherworld".into(), "Other World".into());
    });
}

fn clone_placement(files: &Files, path: &str, id: u128) -> Placement {
    let source = read_document(&files[&key(path)]).expect("placements read");
    let Document::Placements(placements) = source else {
        panic!("the fixture placements")
    };
    placements
        .placements
        .into_iter()
        .find(|placement| placement.id == u(id))
        .expect("the requested placement")
}

/// B9: basic plus area `u(101)`, its locale key, and one player slot
/// controlling the spawn `u(14)`.
fn b9_files() -> Files {
    let mut files = fixture("basic");
    add_second_area(&mut files, start_bounds());
    edit(&mut files, "campaign.json", |document| {
        let Document::Campaign(campaign) = document else {
            panic!("the fixture manifest")
        };
        campaign.players = Some(vec![PlayerSlot {
            slot: "one".into(),
            controls: vec![u(14)],
        }]);
    });
    files
}

fn var_decl(name: &str, scope: VariableScope) -> VarDecl {
    VarDecl {
        name: name.into(),
        value_type: ValueType::Integer,
        default: DataValue::Integer(0),
        scope,
        replicated: None,
    }
}

fn assert_b5(diagnostic: &Diagnostic, pointer: &str, message: &str, fix: &str) {
    assert_eq!(
        diagnostic.file.as_ref().map(SourcePath::as_str),
        Some("campaign.json")
    );
    assert_eq!(diagnostic.pointer, pointer);
    assert_eq!(diagnostic.severity, Severity::Error);
    assert_eq!(diagnostic.code, DiagnosticCode::ForeignReference);
    assert_eq!(diagnostic.message, message);
    assert_eq!(diagnostic.suggested_fix.as_deref(), Some(fix));
}

// --------------------------------------------------------------------- C1

#[test]
fn c1_basic_compiles() {
    let files = fixture("basic");
    let compiled = ok(&files);
    let definition = &compiled.definition;
    let digest = framed_digest(&files, &BASIC_DIGEST_PATHS);

    assert_eq!(
        definition.identity(),
        &GameIdentity {
            campaign: u(11),
            version: "0.1.0".into(),
            digest,
        }
    );
    assert_eq!(
        definition.entry(),
        &Entry {
            world: u(12),
            area: u(13),
            spawn: u(14),
            transform: authored_transform(),
        }
    );
    assert!(definition.variables().is_empty());
    assert_eq!(
        definition.area_bounds(),
        &BTreeMap::from([(u(13), start_bounds())])
    );
    let campaign = loaded(&files);
    assert_eq!(definition.campaign(), &campaign);
    assert_eq!(definition.manifest().id, u(11));

    let expected: Vec<Diagnostic> = validate(&campaign)
        .into_iter()
        .chain(validate_runnable(&campaign))
        .collect();
    assert_eq!(compiled.findings, expected);
    assert!(!compiled.findings.is_empty());
    assert!(compiled
        .findings
        .iter()
        .all(|finding| finding.severity == Severity::Warning));
    assert!(compiled.findings.iter().any(|finding| {
        finding.severity == Severity::Warning
            && finding.code == DiagnosticCode::ImplicitSeatPlan
            && finding.file.as_ref().map(SourcePath::as_str) == Some("campaign.json")
            && finding.pointer == "/players"
    }));
}

// --------------------------------------------------------------------- C2

#[test]
fn c2_digest_matches_the_framing_oracle() {
    assert_eq!(CONTENT_DIGEST_TAG, b"crpg.content-digest/1\n");
    let files = fixture("basic");
    let compiled = ok(&files);
    assert_eq!(
        compiled.definition.identity().digest,
        framed_digest(&files, &BASIC_DIGEST_PATHS)
    );
}

// --------------------------------------------------------------------- C3

#[test]
fn c3_equal_inputs_compile_equal() {
    let basic_files = fixture("basic");
    let first = ok(&basic_files);
    let second = ok(&basic_files);
    assert_eq!(first, second);

    let page_files = fixture("pages");
    let page_one = ok(&page_files);
    let page_two = ok(&page_files);
    assert_eq!(page_one, page_two);

    assert_eq!(
        first.definition.identity().campaign,
        page_one.definition.identity().campaign
    );
    assert_eq!(
        first.definition.identity().version,
        page_one.definition.identity().version
    );
    assert_ne!(
        first.definition.identity().digest,
        page_one.definition.identity().digest
    );
}

// --------------------------------------------------------------------- C4

#[test]
fn c4_one_byte_moves_the_digest() {
    let basic = fixture("basic");
    let base = ok(&basic).definition.identity().digest;

    let mut encounter = basic.clone();
    bytes_edit(
        &mut encounter,
        "encounters/first-blood.json",
        "\"initiative\": 9",
        "\"initiative\": 8",
    );
    let encounter_digest = ok(&encounter).definition.identity().digest;
    assert_ne!(encounter_digest, base);

    let mut hero = basic;
    bytes_edit(
        &mut hero,
        "creatures/hero.json",
        "\"slug\": \"hero\"",
        "\"slug\": \"herp\"",
    );
    let hero_digest = ok(&hero).definition.identity().digest;
    assert_ne!(hero_digest, base);
    assert_ne!(hero_digest, encounter_digest);
}

// --------------------------------------------------------------------- C5

#[test]
fn c5_excluded_kinds_do_not_move_the_digest() {
    let basic = fixture("basic");
    let base = ok(&basic);

    let mut locale = basic.clone();
    bytes_edit(&mut locale, "locale/en.json", "\"Goblin\"", "\"Goblim\"");
    let localised = ok(&locale);
    assert_eq!(
        localised.definition.identity().digest,
        base.definition.identity().digest
    );
    assert_ne!(localised.definition, base.definition);

    let mut with_ui = basic;
    with_ui.insert(
        key("ui/minimal-d6.json"),
        b"{\n  \"ruleset\": \"0000000000000000000000000J\",\n  \"schema\": \"crpg.ui/1\"\n}\n"
            .to_vec(),
    );
    let with_ui = ok(&with_ui);
    assert_eq!(
        with_ui.definition.identity().digest,
        base.definition.identity().digest
    );
}

// --------------------------------------------------------------------- C6

#[test]
fn c6_engine_text_must_parse() {
    let basic = fixture("basic");
    let error = compile(&basic, "not a version").expect_err("unparseable engine text refuses");
    match &error {
        CompileError::EngineVersion { text } => assert_eq!(text, "not a version"),
        other => panic!("expected EngineVersion, got {other:?}"),
    }
    assert_eq!(
        error.to_string(),
        "engine version \"not a version\" does not parse"
    );
    assert!(std::error::Error::source(&error).is_none());
}

// --------------------------------------------------------------------- C7

#[test]
fn c7_load_errors_pass_through() {
    let basic = fixture("basic");
    let error = compile(&basic, "2.0.0").expect_err("incompatible engine refuses");
    match &error {
        CompileError::Load(inner) => {
            assert!(matches!(inner, DataError::EngineIncompatible { .. }));
            assert_eq!(error.to_string(), inner.to_string());
            assert!(std::error::Error::source(&error).is_some());
        }
        other => panic!("expected Load(EngineIncompatible), got {other:?}"),
    }

    let mut missing = fixture("basic");
    missing.remove(&key("campaign.json"));
    let error = compile(&missing, ENGINE_VERSION).expect_err("missing manifest refuses");
    match &error {
        CompileError::Load(inner) => {
            assert!(matches!(inner, DataError::Layout { .. }));
            assert_eq!(error.to_string(), inner.to_string());
            assert!(std::error::Error::source(&error).is_some());
        }
        other => panic!("expected Load(Layout), got {other:?}"),
    }
}

// --------------------------------------------------------------------- C8

#[test]
fn c8_validation_errors_refuse() {
    let basic = fixture("basic");
    let mut dangling = basic.clone();
    edit(&mut dangling, "encounters/first-blood.json", |document| {
        let Document::Encounter(encounter) = document else {
            panic!("the fixture encounter")
        };
        encounter.ruleset = u(999);
    });
    let campaign = loaded(&dangling);
    let expected: Vec<Diagnostic> = validate(&campaign)
        .into_iter()
        .chain(validate_runnable(&campaign))
        .collect();
    let Err(CompileError::Invalid(found)) = compile(&dangling, ENGINE_VERSION) else {
        panic!("dangling encounter ruleset must refuse as Invalid")
    };
    assert_eq!(found, expected);
    assert!(found.iter().any(|finding| {
        finding.severity == Severity::Error
            && finding.code == DiagnosticCode::DanglingReference
            && finding.file.as_ref().map(SourcePath::as_str) == Some("encounters/first-blood.json")
    }));

    // M: basic plus area u(101), its locale key, area u(101) listed in the
    // world, placement u(105) in area u(101), and u(105) appended to N.
    let mut m = fixture("basic");
    add_second_area(&mut m, start_bounds());
    edit(&mut m, "worlds/world.json", |document| {
        let Document::World(world) = document else {
            panic!("the fixture world")
        };
        world.areas = vec![u(13), u(101)];
    });
    let mut far = clone_placement(&m, "areas/start/placements.json", 15);
    far.id = u(105);
    far.slug = "far-goblin".into();
    far.name = "fixture.goblin-spawn".into();
    far.prefab = u(17);
    far.transform = authored_transform();
    put(
        &mut m,
        "areas/second/placements.json",
        &Document::Placements(PlacementsDocument {
            area: u(101),
            placements: vec![far],
            note: None,
        }),
    );
    edit(&mut m, "encounters/first-blood.json", |document| {
        let Document::Encounter(encounter) = document else {
            panic!("the fixture encounter")
        };
        encounter.participants.push(EncounterParticipant {
            placement: u(105),
            initiative: 7,
        });
    });
    let result = compile(&m, ENGINE_VERSION);
    let Err(error) = result else {
        panic!("M must refuse")
    };
    let display = error.to_string();
    let CompileError::Invalid(findings) = error else {
        panic!("M must refuse as Invalid")
    };
    assert_eq!(findings[0].code, DiagnosticCode::ImplicitSeatPlan);
    assert_eq!(findings[0].severity, Severity::Warning);
    assert_eq!(
        findings[0].file.as_ref().map(SourcePath::as_str),
        Some("campaign.json")
    );
    let errors: Vec<&Diagnostic> = findings
        .iter()
        .filter(|finding| finding.severity == Severity::Error)
        .collect();
    assert_eq!(errors.len(), 1, "{findings:?}");
    let that_error = errors[0];
    assert_eq!(that_error.code, DiagnosticCode::MixedAreaEncounter);
    assert_eq!(
        that_error.file.as_ref().map(SourcePath::as_str),
        Some("encounters/first-blood.json")
    );
    assert_eq!(that_error.pointer, "/participants/2/placement");
    assert_eq!(
        display,
        format!("campaign refused: 1 error(s); first: {that_error}")
    );

    // Pages with the second graph's entry set to CombatStart refuses with an
    // UnsupportedTrigger error at that graph's entry kind.
    let page_files = fixture("pages");
    let mut bad_entry = page_files.clone();
    edit(&mut bad_entry, "areas/start/triggers.json", |document| {
        let Document::Triggers(triggers) = document else {
            panic!("the fixture triggers")
        };
        triggers.graphs[1].entry = Trigger::CombatStart;
    });
    let Err(CompileError::Invalid(findings)) = compile(&bad_entry, ENGINE_VERSION) else {
        panic!("UnsupportedTrigger must refuse as Invalid")
    };
    assert!(findings.iter().any(|finding| {
        finding.severity == Severity::Error
            && finding.code == DiagnosticCode::UnsupportedTrigger
            && finding.file.as_ref().map(SourcePath::as_str) == Some("areas/start/triggers.json")
            && finding.pointer == "/graphs/1/entry/kind"
    }));
}

// --------------------------------------------------------------------- C9

#[test]
fn c9_entry_must_hold_together() {
    let b9 = b9_files();
    ok(&b9);

    // (i) entry.area = u(101): both B-5 errors, in order.
    let mut outside = b9.clone();
    edit(&mut outside, "campaign.json", |document| {
        let Document::Campaign(campaign) = document else {
            panic!("the fixture manifest")
        };
        campaign.entry.area = u(101);
    });
    let Err(CompileError::Invalid(findings)) = compile(&outside, ENGINE_VERSION) else {
        panic!("inconsistent entry must refuse")
    };
    assert!(findings.len() >= 2, "{findings:?}");
    let last_two = &findings[findings.len() - 2..];
    assert_b5(
        &last_two[0],
        "/entry/area",
        &format!("entry area {} is not an area of world {}", u(101), u(12)),
        "list the area in the world, or set entry.area to one of its areas",
    );
    assert_b5(
        &last_two[1],
        "/entry/spawn",
        &format!(
            "entry spawn {} is not a placement of area {}",
            u(14),
            u(101)
        ),
        "set entry.spawn to a placement in the entry area",
    );

    // (ii) also list u(101) in the world: only the spawn error remains.
    let mut listed = b9.clone();
    edit(&mut listed, "campaign.json", |document| {
        let Document::Campaign(campaign) = document else {
            panic!("the fixture manifest")
        };
        campaign.entry.area = u(101);
    });
    edit(&mut listed, "worlds/world.json", |document| {
        let Document::World(world) = document else {
            panic!("the fixture world")
        };
        world.areas = vec![u(13), u(101)];
    });
    let Err(CompileError::Invalid(findings)) = compile(&listed, ENGINE_VERSION) else {
        panic!("unlisted spawn must refuse")
    };
    assert!(findings
        .iter()
        .all(|finding| finding.pointer != "/entry/area"));
    assert_b5(
        findings.last().expect("a finding"),
        "/entry/spawn",
        &format!(
            "entry spawn {} is not a placement of area {}",
            u(14),
            u(101)
        ),
        "set entry.spawn to a placement in the entry area",
    );

    // (iii) B9 with entry.spawn = u(15) compiles and follows placement F.
    let mut moved = b9.clone();
    edit(&mut moved, "campaign.json", |document| {
        let Document::Campaign(campaign) = document else {
            panic!("the fixture manifest")
        };
        campaign.entry.spawn = u(15);
    });
    let compiled = ok(&moved);
    assert_eq!(compiled.definition.entry().spawn, u(15));
    assert_eq!(compiled.definition.entry().transform, authored_transform());

    // (iv) inconsistent entry plus a dangling ruleset: stage 3 refuses before
    // the entry check, so no /entry/area diagnostic appears.
    let mut early = b9;
    edit(&mut early, "campaign.json", |document| {
        let Document::Campaign(campaign) = document else {
            panic!("the fixture manifest")
        };
        campaign.entry.area = u(101);
    });
    edit(&mut early, "encounters/first-blood.json", |document| {
        let Document::Encounter(encounter) = document else {
            panic!("the fixture encounter")
        };
        encounter.ruleset = u(999);
    });
    let Err(CompileError::Invalid(findings)) = compile(&early, ENGINE_VERSION) else {
        panic!("stage 3 error must refuse")
    };
    assert!(findings
        .iter()
        .all(|finding| finding.pointer != "/entry/area"));
    assert!(findings.iter().any(|finding| {
        finding.severity == Severity::Error
            && finding.code == DiagnosticCode::DanglingReference
            && finding.file.as_ref().map(SourcePath::as_str) == Some("encounters/first-blood.json")
    }));
}

// -------------------------------------------------------------------- C10

#[test]
fn c10_page_set_is_the_interpreters_input() {
    let files = fixture("pages");
    let compiled = ok(&files);
    let campaign = loaded(&files);
    let page_set = compiled.definition.pages();

    let page_ids: Vec<Ulid> = page_set.pages().iter().map(|graph| graph.id).collect();
    assert_eq!(
        page_ids,
        vec![
            ulid("0000000000000000000000P000"),
            ulid("0000000000000000000000P100")
        ]
    );
    let quest_ids: Vec<Ulid> = page_set.quests().iter().map(|quest| quest.id).collect();
    assert_eq!(
        quest_ids,
        vec![
            ulid("0000000000000000000000Q100"),
            ulid("0000000000000000000000Q000")
        ]
    );

    let subjects = SubjectIndex::new(campaign_placement_facts(&campaign))
        .expect("the fixture placement facts are unique");
    assert_eq!(page_set.subjects(), &subjects);
    Interpreter::new(
        page_set.pages().to_vec(),
        page_set.quests(),
        page_set.subjects().clone(),
        PageVocabulary::builtin(),
    )
    .expect("the page set builds an interpreter");

    let basic_files = fixture("basic");
    let basic = ok(&basic_files);
    assert!(basic.definition.pages().pages().is_empty());
    assert!(basic.definition.pages().quests().is_empty());
}

// -------------------------------------------------------------------- C11

#[test]
fn c11_pages_stage_refuses_after_compile_checks() {
    let mut files = fixture("pages");
    put(
        &mut files,
        "actions/mygame.json",
        &Document::Actions(ActionsDocument {
            note: None,
            namespace: "mygame".to_owned(),
            actions: vec![ActionSignature {
                action_id: "mygame.say".to_owned(),
                parameters: vec![],
            }],
            checks: vec![],
            operations: vec![],
            triggers: vec![],
        }),
    );
    edit(&mut files, "areas/start/triggers.json", |document| {
        let Document::Triggers(triggers) = document else {
            panic!("the fixture triggers")
        };
        match &mut triggers.graphs[0].nodes[0].body {
            NodeBody::Action { call } => call.action_id = "mygame.say".into(),
            other => panic!("expected an action node, got {other:?}"),
        }
    });

    let result = compile(&files, ENGINE_VERSION);
    let Err(error) = result else {
        panic!("unknown page action must refuse")
    };
    match &error {
        CompileError::Pages(inner) => {
            let CampaignPagesError::Pages(problems) = inner else {
                panic!("expected Pages, got {inner:?}")
            };
            assert!(problems.iter().any(|problem| {
                matches!(
                    &problem.code,
                    ProblemCode::Call(signature)
                        if signature.code == crpg_data::SignatureErrorCode::UnknownAction
                )
            }));
            assert_eq!(error.to_string(), inner.to_string());
            assert!(error.to_string().starts_with("event pages refused: "));
            assert!(std::error::Error::source(&error).is_some());
        }
        other => panic!("expected Pages, got {other:?}"),
    }

    // The same bad page set with C9 (i)'s inconsistent entry refuses at stage
    // 4 with the /entry/area error, not at stage 5 with Pages.
    let mut both = files;
    add_second_area(&mut both, start_bounds());
    edit(&mut both, "campaign.json", |document| {
        let Document::Campaign(campaign) = document else {
            panic!("the fixture manifest")
        };
        campaign.entry.area = u(101);
        campaign.players = Some(vec![PlayerSlot {
            slot: "one".into(),
            controls: vec![u(14)],
        }]);
    });
    let Err(CompileError::Invalid(findings)) = compile(&both, ENGINE_VERSION) else {
        panic!("stage 4 must refuse before stage 5")
    };
    assert!(findings.iter().any(|finding| {
        finding.severity == Severity::Error
            && finding.code == DiagnosticCode::ForeignReference
            && finding.pointer == "/entry/area"
    }));
}

// -------------------------------------------------------------------- C12

#[test]
fn c12_variables_in_key_then_authored_order() {
    let mut files = fixture("basic");
    edit(&mut files, "variables/campaign_state.json", |document| {
        let Document::Variables(variables) = document else {
            panic!("the fixture variables")
        };
        variables.variables = vec![
            var_decl("fixture.zed", VariableScope::Campaign),
            var_decl("fixture.alpha", VariableScope::Campaign),
        ];
    });
    edit(&mut files, "worlds/world.json", |document| {
        let Document::World(world) = document else {
            panic!("the fixture world")
        };
        world
            .variables
            .push(var_decl("fixture.mid", VariableScope::World));
    });

    let compiled = ok(&files);
    let names: Vec<&str> = compiled
        .definition
        .variables()
        .iter()
        .map(|variable| variable.name.as_str())
        .collect();
    assert_eq!(names, vec!["fixture.zed", "fixture.alpha", "fixture.mid"]);
}

// -------------------------------------------------------------------- C13

#[test]
fn c13_every_authoritative_kind_is_hashed() {
    let pages = fixture("pages");
    let base = ok(&pages).definition.identity().digest;

    let mut triggers = pages.clone();
    bytes_edit(
        &mut triggers,
        "areas/start/triggers.json",
        "goblin-dies",
        "goblin-diez",
    );
    let trigger_digest = ok(&triggers).definition.identity().digest;
    assert_ne!(trigger_digest, base);

    let mut quests = pages;
    bytes_edit(
        &mut quests,
        "quests/main.json",
        "\"slug\": \"main\"",
        "\"slug\": \"mair\"",
    );
    let quest_digest = ok(&quests).definition.identity().digest;
    assert_ne!(quest_digest, base);
    assert_ne!(quest_digest, trigger_digest);
}

// ------------------------------------------------- Behaviour 1: B-5 transform

#[test]
fn b5_entry_transform_is_the_spawn_placement_transform() {
    let moved = Transform {
        position: [
            Fx16_16::from_int(1),
            Fx16_16::from_int(2),
            Fx16_16::from_int(3),
        ],
        rotation: [Fx16_16::ZERO; 3],
        scale: [Fx16_16::ONE; 3],
    };

    let mut other_changed = fixture("basic");
    edit(
        &mut other_changed,
        "areas/start/placements.json",
        |document| {
            let Document::Placements(placements) = document else {
                panic!("the fixture placements")
            };
            let mut found = false;
            for placement in &mut placements.placements {
                if placement.id == u(15) {
                    placement.transform = moved.clone();
                    found = true;
                }
            }
            assert!(found, "placement u(15) must exist");
        },
    );
    let compiled = ok(&other_changed);
    assert_eq!(compiled.definition.entry().transform, authored_transform());

    let mut spawn_changed = fixture("basic");
    edit(
        &mut spawn_changed,
        "areas/start/placements.json",
        |document| {
            let Document::Placements(placements) = document else {
                panic!("the fixture placements")
            };
            let mut found = false;
            for placement in &mut placements.placements {
                if placement.id == u(14) {
                    placement.transform = moved.clone();
                    found = true;
                }
            }
            assert!(found, "placement u(14) must exist");
        },
    );
    let compiled = ok(&spawn_changed);
    assert_eq!(compiled.definition.entry().transform, moved);
    assert_ne!(compiled.definition.entry().transform, authored_transform());
}

// ------------------------------------------------ Behaviour 2: B-7 raw bytes

#[test]
fn b7_digest_hashes_raw_input_bytes() {
    let basic = fixture("basic");
    let base = ok(&basic);

    let mut noncanonical = basic;
    bytes_edit(
        &mut noncanonical,
        "creatures/hero.json",
        "\"slug\": \"hero\"",
        "\"slug\":  \"hero\"",
    );
    let compiled = ok(&noncanonical);
    assert_eq!(compiled.definition.campaign(), base.definition.campaign());
    assert_ne!(
        compiled.definition.identity().digest,
        base.definition.identity().digest
    );
    assert_eq!(
        compiled.definition.identity().digest,
        framed_digest(&noncanonical, &BASIC_DIGEST_PATHS)
    );
}

// -------------------------------------------------- Behaviour 3: B-8 bounds

#[test]
fn b8_area_bounds_maps_every_area() {
    let second_bounds = Bounds {
        min: [Fx16_16::ZERO; 3],
        max: [Fx16_16::from_raw(131_072); 3],
    };
    let mut files = fixture("basic");
    add_second_area(&mut files, second_bounds.clone());
    edit(&mut files, "worlds/world.json", |document| {
        let Document::World(world) = document else {
            panic!("the fixture world")
        };
        world.areas = vec![u(13), u(101)];
    });

    let compiled = ok(&files);
    let expected = BTreeMap::from([(u(13), start_bounds()), (u(101), second_bounds)]);
    assert_eq!(compiled.definition.area_bounds(), &expected);
}

// ------------------------------------------ Behaviour 4: B-5 entry world id

#[test]
fn b5_entry_area_is_checked_against_entry_world() {
    let mut files = fixture("basic");
    add_second_world(&mut files);
    edit(&mut files, "worlds/world.json", |document| {
        let Document::World(world) = document else {
            panic!("the fixture world")
        };
        world.areas.clear();
    });

    let Err(CompileError::Invalid(findings)) = compile(&files, ENGINE_VERSION) else {
        panic!("entry area outside the entry world must refuse")
    };
    let errors: Vec<&Diagnostic> = findings
        .iter()
        .filter(|finding| finding.severity == Severity::Error)
        .collect();
    assert_eq!(errors.len(), 1, "{findings:?}");
    assert_b5(
        errors[0],
        "/entry/area",
        &format!("entry area {} is not an area of world {}", u(13), u(12)),
        "list the area in the world, or set entry.area to one of its areas",
    );
}
