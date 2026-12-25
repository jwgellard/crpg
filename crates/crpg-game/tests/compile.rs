//! T193b contract tests: compile stages, identity, digest, entry, variables,
//! page set and bounds (T193.md C1–C13).

mod support;

use std::collections::BTreeMap;
use std::str::FromStr;

use crpg_core::Ulid;
use crpg_data::{
    ActionSignature, ActionsDocument, Area, DataValue, Diagnostic, DiagnosticCode, Document,
    EncounterParticipant, NodeBody, Placement, PlacementsDocument, PlayerSlot, Severity,
    SignatureErrorCode, SourcePath, Trigger, ValueType, VarDecl, VariableScope, VariablesDocument,
};
use crpg_game::{compile, CampaignPagesError, CompileError, Digest, Entry, GameIdentity};
use crpg_script::{
    campaign_placement_facts, Interpreter, PageVocabulary, ProblemCode, SubjectIndex,
};
use support::{authored_transform, bytes_edit, edit, fixture, loaded, ok, put, start_bounds, u};

/// The 11 authoritative documents of fixture **basic** in key order (C2).
const DIGEST_PATHS: [&str; 11] = [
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

fn source_path(path: &str) -> SourcePath {
    SourcePath::from_str(path).expect("fixture source path")
}

fn oracle_digest(basic: &BTreeMap<SourcePath, Vec<u8>>) -> Digest {
    let mut framed = b"crpg.content-digest/1\n".to_vec();
    for path in DIGEST_PATHS {
        let bytes = basic
            .get(&source_path(path))
            .expect("fixture document is present");
        framed.extend_from_slice(&(path.len() as u64).to_le_bytes());
        framed.extend_from_slice(path.as_bytes());
        framed.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
        framed.extend_from_slice(bytes);
    }
    crpg_data::asset_digest(&framed)
}

fn second_area() -> Document {
    Document::Area(Area {
        id: u(101),
        slug: "second".to_owned(),
        name: "fixture.second".to_owned(),
        note: None,
        bounds: start_bounds(),
        neighbours: Vec::new(),
        ambience: None,
    })
}

fn placement_105() -> Placement {
    Placement {
        id: u(105),
        slug: "far-goblin".to_owned(),
        name: "fixture.goblin-spawn".to_owned(),
        note: None,
        prefab: u(17),
        transform: authored_transform(),
        overrides: BTreeMap::new(),
        tags: Vec::new(),
    }
}

fn add_second_area(files: &mut BTreeMap<SourcePath, Vec<u8>>) {
    put(files, "areas/second/area.json", &second_area());
    edit(files, "locale/en.json", |document| {
        if let Document::Locale(locale) = document {
            locale
                .strings
                .insert("fixture.second".to_owned(), "Second".to_owned());
        } else {
            panic!("expected locale document");
        }
    });
}

// C1
#[test]
fn basic_compiles() {
    let basic = fixture("basic");
    let compiled = ok(&basic);
    let identity = compiled.definition.identity();
    assert_eq!(
        identity,
        &GameIdentity {
            campaign: u(11),
            version: "0.1.0".to_owned(),
            digest: oracle_digest(&basic),
        }
    );
    assert_eq!(
        compiled.definition.entry(),
        &Entry {
            world: u(12),
            area: u(13),
            spawn: u(14),
            transform: authored_transform(),
        }
    );
    assert!(compiled.definition.variables().is_empty());
    let expected_bounds = BTreeMap::from([(u(13), start_bounds())]);
    assert_eq!(compiled.definition.area_bounds(), &expected_bounds);
    let loaded_basic = loaded(&basic);
    assert_eq!(compiled.definition.campaign(), &loaded_basic);
    assert_eq!(compiled.definition.manifest().id, u(11));

    let mut expected_findings = crpg_data::validate(&loaded_basic);
    expected_findings.extend(crpg_data::validate_runnable(&loaded_basic));
    assert_eq!(compiled.findings, expected_findings);
    assert!(!compiled.findings.is_empty());
    assert!(compiled
        .findings
        .iter()
        .all(|finding| finding.severity == Severity::Warning));
    assert!(compiled.findings.iter().any(|finding| {
        finding.code == DiagnosticCode::ImplicitSeatPlan
            && finding.file.as_ref().map(SourcePath::as_str) == Some("campaign.json")
            && finding.pointer == "/players"
    }));
}

// C2
#[test]
fn digest_matches_the_framing_oracle() {
    let basic = fixture("basic");
    let compiled = ok(&basic);
    assert_eq!(compiled.definition.identity().digest, oracle_digest(&basic));
    assert_eq!(crpg_game::CONTENT_DIGEST_TAG, b"crpg.content-digest/1\n");
}

// C3
#[test]
fn equal_inputs_compile_equal() {
    let basic = fixture("basic");
    assert_eq!(ok(&basic), ok(&basic));

    let pages = fixture("pages");
    assert_eq!(ok(&pages), ok(&pages));

    let basic_identity = ok(&basic).definition.identity().clone();
    let pages_identity = ok(&pages).definition.identity().clone();
    assert_eq!(basic_identity.campaign, pages_identity.campaign);
    assert_eq!(basic_identity.version, pages_identity.version);
    assert_ne!(basic_identity.digest, pages_identity.digest);
}

// C4
#[test]
fn one_byte_moves_the_digest() {
    let basic = fixture("basic");
    let base_digest = ok(&basic).definition.identity().digest;

    let mut encounter = basic.clone();
    bytes_edit(
        &mut encounter,
        "encounters/first-blood.json",
        "\"initiative\": 9",
        "\"initiative\": 8",
    );
    let encounter_digest = ok(&encounter).definition.identity().digest;
    assert_ne!(encounter_digest, base_digest);

    let mut hero = basic.clone();
    bytes_edit(
        &mut hero,
        "creatures/hero.json",
        "\"slug\": \"hero\"",
        "\"slug\": \"herp\"",
    );
    let hero_digest = ok(&hero).definition.identity().digest;
    assert_ne!(hero_digest, base_digest);
    assert_ne!(hero_digest, encounter_digest);
}

// C5
#[test]
fn excluded_kinds_do_not_move_the_digest() {
    let basic = fixture("basic");
    let compiled = ok(&basic);
    let base_digest = compiled.definition.identity().digest;

    let mut locale = basic.clone();
    bytes_edit(&mut locale, "locale/en.json", "\"Goblin\"", "\"Goblim\"");
    let locale_compiled = ok(&locale);
    assert_eq!(locale_compiled.definition.identity().digest, base_digest);
    assert_ne!(locale_compiled.definition, compiled.definition);

    let mut ui = basic.clone();
    ui.insert(
        source_path("ui/minimal-d6.json"),
        b"{\n  \"ruleset\": \"0000000000000000000000000J\",\n  \"schema\": \"crpg.ui/1\"\n}\n"
            .to_vec(),
    );
    let ui_compiled = ok(&ui);
    assert_eq!(ui_compiled.definition.identity().digest, base_digest);
}

// C6
#[test]
fn engine_text_must_parse() {
    let basic = fixture("basic");
    let error = compile(&basic, "not a version").unwrap_err();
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

// C7
#[test]
fn load_errors_pass_through() {
    let basic = fixture("basic");

    let error = compile(&basic, "2.0.0").unwrap_err();
    match &error {
        CompileError::Load(inner) => {
            assert!(matches!(
                inner,
                crpg_data::DataError::EngineIncompatible { .. }
            ));
            assert_eq!(error.to_string(), inner.to_string());
            assert_eq!(
                std::error::Error::source(&error)
                    .expect("Load has a source")
                    .to_string(),
                inner.to_string()
            );
        }
        other => panic!("expected Load, got {other:?}"),
    }

    let mut missing = basic.clone();
    missing.remove(&source_path("campaign.json"));
    let error = compile(&missing, crpg_game::ENGINE_VERSION).unwrap_err();
    match &error {
        CompileError::Load(inner) => {
            assert!(matches!(inner, crpg_data::DataError::Layout { .. }));
            assert_eq!(error.to_string(), inner.to_string());
            assert_eq!(
                std::error::Error::source(&error)
                    .expect("Load has a source")
                    .to_string(),
                inner.to_string()
            );
        }
        other => panic!("expected Load, got {other:?}"),
    }
}

// C8
#[test]
fn validation_errors_refuse() {
    let basic = fixture("basic");

    // Basic with N's ruleset set to u(999).
    let mut dangling = basic.clone();
    edit(&mut dangling, "encounters/first-blood.json", |document| {
        if let Document::Encounter(encounter) = document {
            encounter.ruleset = u(999);
        } else {
            panic!("expected encounter document");
        }
    });
    let dangling_loaded = loaded(&dangling);
    let error = compile(&dangling, crpg_game::ENGINE_VERSION).unwrap_err();
    match &error {
        CompileError::Invalid(findings) => {
            let mut expected = crpg_data::validate(&dangling_loaded);
            expected.extend(crpg_data::validate_runnable(&dangling_loaded));
            assert_eq!(findings, &expected);
            assert!(findings.iter().any(|finding| {
                finding.severity == Severity::Error
                    && finding.code == DiagnosticCode::DanglingReference
                    && finding.file.as_ref().map(SourcePath::as_str)
                        == Some("encounters/first-blood.json")
            }));
        }
        other => panic!("expected Invalid, got {other:?}"),
    }

    // M: display text counts only Errors and names the first Error.
    let mut m = basic.clone();
    add_second_area(&mut m);
    edit(&mut m, "worlds/world.json", |document| {
        if let Document::World(world) = document {
            world.areas.push(u(101));
        } else {
            panic!("expected world document");
        }
    });
    put(
        &mut m,
        "areas/second/placements.json",
        &Document::Placements(PlacementsDocument {
            area: u(101),
            placements: vec![placement_105()],
            note: None,
        }),
    );
    edit(&mut m, "encounters/first-blood.json", |document| {
        if let Document::Encounter(encounter) = document {
            encounter.participants.push(EncounterParticipant {
                placement: u(105),
                initiative: 7,
            });
        } else {
            panic!("expected encounter document");
        }
    });
    let error = compile(&m, crpg_game::ENGINE_VERSION).unwrap_err();
    match &error {
        CompileError::Invalid(findings) => {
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
            assert_eq!(errors.len(), 1);
            let mixed = errors[0];
            assert_eq!(mixed.code, DiagnosticCode::MixedAreaEncounter);
            assert_eq!(
                mixed.file.as_ref().map(SourcePath::as_str),
                Some("encounters/first-blood.json")
            );
            assert_eq!(mixed.pointer, "/participants/2/placement");
            assert_eq!(
                error.to_string(),
                format!("campaign refused: 1 error(s); first: {mixed}")
            );
        }
        other => panic!("expected Invalid, got {other:?}"),
    }

    // Pages with the second graph's entry set to CombatStart.
    let mut pages = fixture("pages");
    edit(&mut pages, "areas/start/triggers.json", |document| {
        if let Document::Triggers(triggers) = document {
            triggers.graphs[1].entry = Trigger::CombatStart;
        } else {
            panic!("expected triggers document");
        }
    });
    let error = compile(&pages, crpg_game::ENGINE_VERSION).unwrap_err();
    match &error {
        CompileError::Invalid(findings) => {
            assert!(findings.iter().any(|finding| {
                finding.severity == Severity::Error
                    && finding.code == DiagnosticCode::UnsupportedTrigger
                    && finding.file.as_ref().map(SourcePath::as_str)
                        == Some("areas/start/triggers.json")
                    && finding.pointer == "/graphs/1/entry/kind"
            }));
        }
        other => panic!("expected Invalid, got {other:?}"),
    }
}

// C9
#[test]
fn entry_must_hold_together() {
    let basic = fixture("basic");
    let manifest_path = source_path("campaign.json");

    // B9: basic plus area u(101), its locale key, and one player slot.
    let mut b9 = basic.clone();
    add_second_area(&mut b9);
    edit(&mut b9, "campaign.json", |document| {
        if let Document::Campaign(campaign) = document {
            campaign.players = Some(vec![PlayerSlot {
                slot: "one".to_owned(),
                controls: vec![u(14)],
            }]);
        } else {
            panic!("expected campaign document");
        }
    });
    compile(&b9, crpg_game::ENGINE_VERSION).expect("B9 itself compiles");

    let area_error = Diagnostic {
        file: Some(manifest_path.clone()),
        pointer: "/entry/area".to_owned(),
        severity: Severity::Error,
        code: DiagnosticCode::ForeignReference,
        message: format!("entry area {} is not an area of world {}", u(101), u(12)),
        suggested_fix: Some(
            "list the area in the world, or set entry.area to one of its areas".to_owned(),
        ),
    };
    let spawn_error = Diagnostic {
        file: Some(manifest_path.clone()),
        pointer: "/entry/spawn".to_owned(),
        severity: Severity::Error,
        code: DiagnosticCode::ForeignReference,
        message: format!(
            "entry spawn {} is not a placement of area {}",
            u(14),
            u(101)
        ),
        suggested_fix: Some("set entry.spawn to a placement in the entry area".to_owned()),
    };

    // (i) entry.area = u(101).
    let mut bad_area = b9.clone();
    edit(&mut bad_area, "campaign.json", |document| {
        if let Document::Campaign(campaign) = document {
            campaign.entry.area = u(101);
        } else {
            panic!("expected campaign document");
        }
    });
    let error = compile(&bad_area, crpg_game::ENGINE_VERSION).unwrap_err();
    match &error {
        CompileError::Invalid(findings) => {
            let n = findings.len();
            assert!(n >= 2);
            assert_eq!(&findings[n - 2], &area_error);
            assert_eq!(&findings[n - 1], &spawn_error);
        }
        other => panic!("expected Invalid, got {other:?}"),
    }

    // (ii) also the world's areas = [u(13), u(101)].
    let mut listed = bad_area.clone();
    edit(&mut listed, "worlds/world.json", |document| {
        if let Document::World(world) = document {
            world.areas = vec![u(13), u(101)];
        } else {
            panic!("expected world document");
        }
    });
    let error = compile(&listed, crpg_game::ENGINE_VERSION).unwrap_err();
    match &error {
        CompileError::Invalid(findings) => {
            assert_eq!(findings.last(), Some(&spawn_error));
            assert!(findings
                .iter()
                .all(|finding| finding.pointer != "/entry/area"));
        }
        other => panic!("expected Invalid, got {other:?}"),
    }

    // (iii) entry.spawn = u(15) compiles and records F's transform.
    let mut other_spawn = b9.clone();
    edit(&mut other_spawn, "campaign.json", |document| {
        if let Document::Campaign(campaign) = document {
            campaign.entry.spawn = u(15);
        } else {
            panic!("expected campaign document");
        }
    });
    let compiled = ok(&other_spawn);
    assert_eq!(compiled.definition.entry().spawn, u(15));
    assert_eq!(compiled.definition.entry().transform, authored_transform());

    // (iv) (i)'s entry plus N's ruleset u(999): stage 4 does not run.
    let mut both = bad_area.clone();
    edit(&mut both, "encounters/first-blood.json", |document| {
        if let Document::Encounter(encounter) = document {
            encounter.ruleset = u(999);
        } else {
            panic!("expected encounter document");
        }
    });
    let error = compile(&both, crpg_game::ENGINE_VERSION).unwrap_err();
    match &error {
        CompileError::Invalid(findings) => {
            assert!(findings
                .iter()
                .all(|finding| finding.pointer != "/entry/area"));
        }
        other => panic!("expected Invalid, got {other:?}"),
    }
}

// C10
#[test]
fn page_set_is_the_interpreters_input() {
    let pages_files = fixture("pages");
    let compiled = ok(&pages_files);
    let loaded_pages = loaded(&pages_files);

    let triggers =
        match crpg_data::read_document(&pages_files[&source_path("areas/start/triggers.json")])
            .expect("triggers read")
        {
            Document::Triggers(triggers) => triggers,
            _ => panic!("expected triggers document"),
        };
    let expected_page_ids: Vec<Ulid> = triggers.graphs.iter().map(|graph| graph.id).collect();
    let actual_page_ids: Vec<Ulid> = compiled
        .definition
        .pages()
        .pages()
        .iter()
        .map(|graph| graph.id)
        .collect();
    assert_eq!(actual_page_ids.len(), 2);
    assert_eq!(actual_page_ids, expected_page_ids);

    let mut expected_quest_ids = Vec::new();
    for path in ["quests/any.json", "quests/main.json"] {
        match crpg_data::read_document(&pages_files[&source_path(path)]).expect("quest reads") {
            Document::Quest(quest) => expected_quest_ids.push(quest.id),
            _ => panic!("expected quest document"),
        }
    }
    let actual_quest_ids: Vec<Ulid> = compiled
        .definition
        .pages()
        .quests()
        .iter()
        .map(|quest| quest.id)
        .collect();
    assert_eq!(actual_quest_ids, expected_quest_ids);

    let page_set = compiled.definition.pages();
    assert_eq!(
        page_set.subjects(),
        &SubjectIndex::new(campaign_placement_facts(&loaded_pages)).expect("subject index")
    );
    assert!(Interpreter::new(
        page_set.pages().to_vec(),
        page_set.quests(),
        page_set.subjects().clone(),
        PageVocabulary::builtin(),
    )
    .is_ok());

    let basic = ok(&fixture("basic"));
    assert!(basic.definition.pages().pages().is_empty());
    assert!(basic.definition.pages().quests().is_empty());
}

// C11
#[test]
fn pages_stage_refuses_after_compile_checks() {
    let mut pages = fixture("pages");
    put(
        &mut pages,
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
    edit(&mut pages, "areas/start/triggers.json", |document| {
        if let Document::Triggers(triggers) = document {
            match &mut triggers.graphs[0].nodes[0].body {
                NodeBody::Action { call } => {
                    call.action_id = "mygame.say".to_owned();
                }
                other => panic!("expected action node, got {other:?}"),
            }
        } else {
            panic!("expected triggers document");
        }
    });
    let error = compile(&pages, crpg_game::ENGINE_VERSION).unwrap_err();
    let inner = match &error {
        CompileError::Pages(inner) => inner,
        other => panic!("expected Pages, got {other:?}"),
    };
    match inner {
        CampaignPagesError::Pages(problems) => {
            assert!(problems.iter().any(|problem| matches!(
                &problem.code,
                ProblemCode::Call(signature)
                    if signature.code == SignatureErrorCode::UnknownAction
            )));
        }
        other => panic!("expected CampaignPagesError::Pages, got {other:?}"),
    }
    assert_eq!(error.to_string(), inner.to_string());
    assert!(error.to_string().starts_with("event pages refused: "));
    assert!(std::error::Error::source(&error).is_some());

    // The same pages plus C9 (i)'s inconsistent entry: stage 4 wins over stage 5.
    let mut both = pages.clone();
    add_second_area(&mut both);
    edit(&mut both, "campaign.json", |document| {
        if let Document::Campaign(campaign) = document {
            campaign.entry.area = u(101);
            campaign.players = Some(vec![PlayerSlot {
                slot: "one".to_owned(),
                controls: vec![u(14)],
            }]);
        } else {
            panic!("expected campaign document");
        }
    });
    let error = compile(&both, crpg_game::ENGINE_VERSION).unwrap_err();
    match &error {
        CompileError::Invalid(findings) => {
            assert!(findings
                .iter()
                .any(|finding| finding.pointer == "/entry/area"));
        }
        other => panic!("expected Invalid, got {other:?}"),
    }
}

// C12
#[test]
fn variables_in_key_then_authored_order() {
    let mut files = fixture("basic");
    let declaration = |name: &str, scope: VariableScope| VarDecl {
        name: name.to_owned(),
        value_type: ValueType::Integer,
        default: DataValue::Integer(0),
        scope,
        replicated: None,
    };
    put(
        &mut files,
        "variables/campaign_state.json",
        &Document::Variables(VariablesDocument {
            campaign: u(11),
            variables: vec![
                declaration("fixture.zed", VariableScope::Campaign),
                declaration("fixture.alpha", VariableScope::Campaign),
            ],
            note: None,
        }),
    );
    edit(&mut files, "worlds/world.json", |document| {
        if let Document::World(world) = document {
            world.variables = vec![declaration("fixture.mid", VariableScope::World)];
        } else {
            panic!("expected world document");
        }
    });
    let compiled = ok(&files);
    let names: Vec<&str> = compiled
        .definition
        .variables()
        .iter()
        .map(|variable| variable.name.as_str())
        .collect();
    assert_eq!(names, ["fixture.zed", "fixture.alpha", "fixture.mid"]);
}

// C13 (end to end; the per-variant unit test lives in src/digest.rs)
#[test]
fn every_authoritative_kind_is_hashed() {
    let pages = fixture("pages");
    let base_digest = ok(&pages).definition.identity().digest;

    let mut trigger_edit = pages.clone();
    bytes_edit(
        &mut trigger_edit,
        "areas/start/triggers.json",
        "\"goblin-dies\"",
        "\"goblin-dief\"",
    );
    let trigger_digest = ok(&trigger_edit).definition.identity().digest;
    assert_ne!(trigger_digest, base_digest);

    let mut quest_edit = pages.clone();
    bytes_edit(&mut quest_edit, "quests/main.json", "\"main\"", "\"maim\"");
    let quest_digest = ok(&quest_edit).definition.identity().digest;
    assert_ne!(quest_digest, base_digest);
    assert_ne!(quest_digest, trigger_digest);
}
