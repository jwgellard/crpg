#![forbid(unsafe_code)]
//! T186 seat plan and replication flag: absence, round trip, reference checks,
//! seat sources, the runnable pass, and the shipped campaigns (crpg-data).
mod support;

use crpg_core::{Fx16_16, Ulid};
use crpg_data::{
    entry_area_encounters, explain_object, load_campaign, placement_area, read_document, seat_plan,
    start_encounter, validate, validate_runnable, write_document, Area, DataError, DataValue,
    Diagnostic, DiagnosticCode, Document, EngageTriggerWire, Item, LoadedCampaign, PlayerSlot,
    Prop, SeatPlan, Severity, SourcePath, ValueType, VarDecl, VariableScope,
};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn id(n: u128) -> Ulid {
    Ulid::from_u128(n)
}

fn path(text: &str) -> SourcePath {
    text.parse().unwrap()
}

fn engine() -> semver::Version {
    "0.1.0".parse().unwrap()
}

fn repo(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join(relative)
}

fn read_tree(root: &Path) -> BTreeMap<SourcePath, Vec<u8>> {
    fn walk(dir: &Path, root: &Path, out: &mut BTreeMap<SourcePath, Vec<u8>>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let entry = entry.unwrap();
            let file = entry.path();
            let kind = entry.file_type().unwrap();
            if kind.is_dir() {
                walk(&file, root, out);
            } else if kind.is_file() {
                if file.file_name().unwrap() == ".gitattributes" {
                    continue;
                }
                let relative = file
                    .strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                out.insert(relative.parse().unwrap(), std::fs::read(&file).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}

fn load_tree(relative: &str) -> (BTreeMap<SourcePath, Vec<u8>>, LoadedCampaign) {
    let files = read_tree(&repo(relative));
    let loaded = load_campaign(&files, &engine()).expect("campaign loads");
    (files, loaded)
}

/// Fixture A.
fn fixture_a() -> LoadedCampaign {
    load_campaign(&support::fixture_files(), &engine()).unwrap()
}

/// Fixture B.
fn fixture_b() -> LoadedCampaign {
    load_tree("campaigns/fixtures/combat_basic").1
}

fn campaign_mut(loaded: &mut LoadedCampaign) -> &mut crpg_data::Campaign {
    match loaded.documents.get_mut(&path("campaign.json")).unwrap() {
        Document::Campaign(campaign) => campaign,
        _ => panic!("campaign"),
    }
}

fn with_players(mut loaded: LoadedCampaign, players: &[(&str, &[u128])]) -> LoadedCampaign {
    campaign_mut(&mut loaded).players = Some(
        players
            .iter()
            .map(|(slot, controls)| PlayerSlot {
                slot: (*slot).into(),
                controls: controls.iter().map(|n| id(*n)).collect(),
            })
            .collect(),
    );
    loaded
}

fn encounter_mut<'a>(loaded: &'a mut LoadedCampaign, file: &str) -> &'a mut crpg_data::Encounter {
    match loaded.documents.get_mut(&path(file)).unwrap() {
        Document::Encounter(encounter) => encounter,
        _ => panic!("encounter"),
    }
}

fn placements_mut<'a>(
    loaded: &'a mut LoadedCampaign,
    file: &str,
) -> &'a mut crpg_data::PlacementsDocument {
    match loaded.documents.get_mut(&path(file)).unwrap() {
        Document::Placements(placements) => placements,
        _ => panic!("placements"),
    }
}

fn seat_findings(diagnostics: Vec<Diagnostic>) -> Vec<Diagnostic> {
    diagnostics
        .into_iter()
        .filter(|d| {
            matches!(
                d.code,
                DiagnosticCode::MissingSeatPlan | DiagnosticCode::ImplicitSeatPlan
            )
        })
        .collect()
}

/// Fixture B's files on a historic tag: (file, tag read, tag written).
const MIGRATED_B: [(&str, &str, &str); 3] = [
    ("abilities/strike.json", "crpg.ability/1", "crpg.ability/2"),
    (
        "areas/start/placements.json",
        "crpg.placements/1",
        "crpg.placements/2",
    ),
    (
        "rulesets/minimal-d6.json",
        "crpg.ruleset/1",
        "crpg.ruleset/2",
    ),
];

/// S1 (B-1).
#[test]
fn absent_fields_are_today() {
    let roots: Vec<(&str, BTreeMap<SourcePath, Vec<u8>>)> = vec![
        ("A", support::fixture_files()),
        ("B", read_tree(&repo("campaigns/fixtures/combat_basic"))),
    ];
    let mut byte_identical = 0;
    let mut exempt = 0;
    for (name, files) in &roots {
        for (file, bytes) in files {
            if file.as_str().ends_with(".lock") {
                continue;
            }
            let document = read_document(bytes).unwrap();
            if let Document::Campaign(campaign) = &document {
                assert!(campaign.players.is_none(), "{name} {file}");
            }
            let written = write_document(&document).unwrap();
            let text = String::from_utf8(written.clone()).unwrap();
            assert!(!text.contains("\"players\""), "{name} {file}");
            assert!(!text.contains("\"replicated\""), "{name} {file}");
            // The exempt files are exactly fixture B's three /1 documents,
            // which read migrates (D32c clause (iii) covers current-tag
            // documents only). Each must emit its new tag and then be stable.
            if *name == "B" {
                if let Some((_, from, to)) = MIGRATED_B.iter().find(|(f, _, _)| *f == file.as_str())
                {
                    let from = format!("\"schema\": \"{from}\"");
                    let to = format!("\"schema\": \"{to}\"");
                    let input = String::from_utf8(bytes.clone()).unwrap();
                    assert!(input.contains(&from), "{file}");
                    assert!(text.contains(&to), "{file}");
                    assert!(!text.contains(&from), "{file}");
                    // The migrated output is stable: it re-reads and re-writes to itself.
                    let again = read_document(&written).unwrap();
                    assert_eq!(again, document, "{file}");
                    assert_eq!(write_document(&again).unwrap(), written, "{file}");
                    exempt += 1;
                    continue;
                }
            }
            assert_eq!(written, *bytes, "{name} {file}");
            byte_identical += 1;
        }
    }
    assert_eq!(exempt, MIGRATED_B.len());
    // A: 8 non-lock files; B: 12 non-lock files, three of them exempt.
    assert_eq!(byte_identical, 17);

    let mut a = fixture_a();
    let Document::World(world) = a.documents.get_mut(&path("worlds/world.json")).unwrap() else {
        panic!("world")
    };
    world.variables.push(VarDecl {
        name: "v".into(),
        value_type: ValueType::Bool,
        default: DataValue::Bool(true),
        scope: VariableScope::Campaign,
        replicated: None,
    });
    let text = String::from_utf8(
        write_document(a.documents.get(&path("worlds/world.json")).unwrap()).unwrap(),
    )
    .unwrap();
    assert!(text.contains("\"name\": \"v\""));
    assert!(!text.contains("replicated"));
}

/// S2 (B-2).
#[test]
fn players_round_trip() {
    let b = with_players(fixture_b(), &[("p1", &[14]), ("p2", &[15])]);
    let document = b.documents.get(&path("campaign.json")).unwrap();
    let bytes = write_document(document).unwrap();
    let text = String::from_utf8(bytes.clone()).unwrap();
    let start = text.find("\"players\": [").expect("players member");
    let inside = &text[start..];
    let controls = inside.find("\"controls\"").unwrap();
    let slot = inside.find("\"slot\"").unwrap();
    assert!(controls < slot, "canonical keys sort: controls before slot");
    assert_eq!(&read_document(&bytes).unwrap(), document);

    let declaration = |replicated| VarDecl {
        name: "v".into(),
        value_type: ValueType::Bool,
        default: DataValue::Bool(false),
        scope: VariableScope::Campaign,
        replicated,
    };
    for (flag, member) in [(Some(false), "false"), (Some(true), "true")] {
        let mut a = fixture_a();
        let Document::Variables(vars) = a
            .documents
            .get_mut(&path("variables/campaign_state.json"))
            .unwrap()
        else {
            panic!("variables")
        };
        vars.variables.push(declaration(flag));
        let bytes = write_document(
            a.documents
                .get(&path("variables/campaign_state.json"))
                .unwrap(),
        )
        .unwrap();
        let text = String::from_utf8(bytes.clone()).unwrap();
        assert!(
            text.contains(&format!("\"replicated\": {member}")),
            "{text}"
        );
        assert_eq!(
            read_document(&bytes).unwrap(),
            *a.documents
                .get(&path("variables/campaign_state.json"))
                .unwrap()
        );
    }
    assert!(!declaration(Some(false)).is_replicated());
    assert!(declaration(Some(true)).is_replicated());
    assert!(!declaration(None).is_replicated());

    let campaign_text = String::from_utf8(
        write_document(fixture_b().documents.get(&path("campaign.json")).unwrap()).unwrap(),
    )
    .unwrap();
    let with_member =
        |member: &str| campaign_text.replacen("\"requires\"", &format!("{member}\"requires\""), 1);
    let unknown =
        with_member("\"players\": [{\"controls\": [], \"seat\": 1, \"slot\": \"p1\"}],\n  ");
    assert!(matches!(
        read_document(unknown.as_bytes()),
        Err(DataError::Malformed { .. })
    ));

    let vars_text = String::from_utf8(
        write_document(
            fixture_a()
                .documents
                .get(&path("variables/campaign_state.json"))
                .unwrap(),
        )
        .unwrap(),
    )
    .unwrap();
    let mut value: serde_json::Value = serde_json::from_str(&vars_text).unwrap();
    value["variables"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({
            "default": {"type": "bool", "value": true},
            "name": "v",
            "replicated": "yes",
            "scope": "campaign",
            "value_type": "bool"
        }));
    let bad_flag = serde_json::to_string(&value).unwrap();
    assert!(bad_flag.contains("\"yes\""));
    let Err(DataError::Malformed { message, .. }) = read_document(bad_flag.as_bytes()) else {
        panic!("replicated: \"yes\" must be Malformed")
    };
    assert!(message.contains("yes"), "{message}");
}

/// S4 (B-4).
#[test]
fn players_ids_are_checked() {
    let b = with_players(fixture_b(), &[("p1", &[14])]);
    assert_eq!(validate(&b), vec![]);

    let b = with_players(fixture_b(), &[("p1", &[999])]);
    let found = validate(&b);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].code, DiagnosticCode::DanglingReference);
    assert_eq!(found[0].file, Some(path("campaign.json")));
    assert_eq!(found[0].pointer, "/players/0/controls/0");
    assert_eq!(
        found[0].message,
        format!("dangling player slot placement reference to {}", id(999))
    );

    let b = with_players(fixture_b(), &[("p1", &[16])]);
    let found = validate(&b);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].code, DiagnosticCode::WrongReferenceKind);
    assert_eq!(found[0].pointer, "/players/0/controls/0");
    assert!(
        found[0].message.starts_with(&format!(
            "wrong kind for player slot placement reference to {}",
            id(16)
        )),
        "{}",
        found[0].message
    );

    // A prop and an item prefab, each under a placement at the end of B's list.
    for (kind, prefab_id, placement_id) in [("prop", 40u128, 41u128), ("item", 42, 43)] {
        let mut b = fixture_b();
        let (file, document) = if kind == "prop" {
            (
                "props/crate.json",
                Document::Prop(Prop {
                    id: id(prefab_id),
                    slug: "crate".into(),
                    name: "fixture.hero".into(),
                    note: None,
                    tags: vec![],
                    model: None,
                }),
            )
        } else {
            (
                "items/potion.json",
                Document::Item(Item {
                    id: id(prefab_id),
                    slug: "potion".into(),
                    name: "fixture.hero".into(),
                    note: None,
                    stats: BTreeMap::new(),
                    tags: vec![],
                    model: None,
                    equip: None,
                }),
            )
        };
        b.documents.insert(path(file), document);
        let placements = placements_mut(&mut b, "areas/start/placements.json");
        let mut placement = placements.placements[0].clone();
        placement.id = id(placement_id);
        placement.slug = format!("{kind}-spawn");
        placement.name = "fixture.hero-spawn".into();
        placement.prefab = id(prefab_id);
        placements.placements.push(placement);
        let b = with_players(b, &[("p1", &[placement_id])]);
        let found = validate(&b);
        assert_eq!(found.len(), 1, "{kind}: {found:?}");
        assert_eq!(found[0].code, DiagnosticCode::SeatNotCreature);
        assert_eq!(found[0].severity, Severity::Error);
        assert_eq!(found[0].file, Some(path("campaign.json")));
        assert_eq!(found[0].pointer, "/players/0/controls/0");
        let article = if kind == "prop" { "a prop" } else { "a item" };
        assert_eq!(
            found[0].message,
            format!(
                "player slot p1 controls placement {}, whose prefab {} is {article}, not a creature",
                id(placement_id),
                id(prefab_id)
            )
        );
        assert_eq!(
            found[0].suggested_fix.as_deref(),
            Some("set the slot to a placed creature")
        );

        // A dangling prefab gives the other checks' findings, never this one.
        let mut dangling = b.clone();
        let placements = placements_mut(&mut dangling, "areas/start/placements.json");
        placements.placements.last_mut().unwrap().prefab = id(998);
        assert!(validate(&dangling)
            .iter()
            .all(|d| d.code != DiagnosticCode::SeatNotCreature));
    }
}

/// S5 (B-5).
#[test]
fn seat_plan_sources() {
    let b = fixture_b();
    assert_eq!(start_encounter(&b).map(|e| e.id), Some(id(21)));
    assert_eq!(
        entry_area_encounters(&b)
            .iter()
            .map(|e| e.id)
            .collect::<Vec<_>>(),
        vec![id(21)]
    );
    assert_eq!(
        seat_plan(&b),
        Some(SeatPlan::Implicit { encounter: id(21) })
    );
    assert_eq!(placement_area(&b, id(14)), Some(id(13)));
    assert_eq!(placement_area(&b, id(999)), None);

    for engage in [
        Some(vec![EngageTriggerWire::Proximity {
            distance: Fx16_16::from_raw(262_144),
        }]),
        Some(vec![]),
    ] {
        let mut b = fixture_b();
        encounter_mut(&mut b, "encounters/first-blood.json").engage = engage;
        assert!(start_encounter(&b).is_none());
        assert_eq!(
            seat_plan(&b),
            Some(SeatPlan::Implicit { encounter: id(21) })
        );
    }

    let b = with_players(fixture_b(), &[("p1", &[14])]);
    let Some(SeatPlan::Authored(slots)) = seat_plan(&b) else {
        panic!("authored")
    };
    assert_eq!(slots.len(), 1);
    assert_eq!(slots[0].slot, "p1");

    let mut b = fixture_b();
    campaign_mut(&mut b).entry.area = id(99);
    assert!(entry_area_encounters(&b).is_empty());
    assert_eq!(seat_plan(&b), Some(SeatPlan::Missing));

    assert_eq!(seat_plan(&fixture_a()), Some(SeatPlan::Missing));

    // Key order: `a-first` sorts before `first-blood`.
    let mut b = fixture_b();
    let mut second = encounter_mut(&mut b, "encounters/first-blood.json").clone();
    second.id = id(90);
    second.slug = "a-first".into();
    second.participants.truncate(1);
    second.participants[0].placement = id(15);
    second.engage = None;
    b.documents
        .insert(path("encounters/a-first.json"), Document::Encounter(second));
    assert_eq!(start_encounter(&b).map(|e| e.id), Some(id(90)));
    assert_eq!(
        seat_plan(&b),
        Some(SeatPlan::Implicit { encounter: id(90) })
    );

    // No campaign document at all.
    let mut none = fixture_b();
    none.documents.remove(&path("campaign.json"));
    assert_eq!(seat_plan(&none), None);
    assert!(validate_runnable(&none).is_empty());

    // The first participant decides an encounter's area.
    let mut other = fixture_b();
    let Document::Area(area) = other.documents.get(&path("areas/start/area.json")).unwrap() else {
        panic!("area")
    };
    let mut area: Area = area.clone();
    area.id = id(80);
    area.slug = "other".into();
    other
        .documents
        .insert(path("areas/other/area.json"), Document::Area(area));
    let mut doc = placements_mut(&mut other, "areas/start/placements.json").clone();
    doc.area = id(80);
    doc.placements.truncate(1);
    doc.placements[0].id = id(81);
    doc.placements[0].slug = "g2".into();
    doc.placements[0].prefab = id(17);
    other.documents.insert(
        path("areas/other/placements.json"),
        Document::Placements(doc),
    );
    for (participants, expected) in [([81u128, 14], 0usize), ([14, 81], 1)] {
        let mut b = other.clone();
        let encounter = encounter_mut(&mut b, "encounters/first-blood.json");
        let template = encounter.participants[0];
        encounter.participants = participants
            .iter()
            .map(|n| crpg_data::EncounterParticipant {
                placement: id(*n),
                ..template
            })
            .collect();
        assert_eq!(
            entry_area_encounters(&b).len(),
            expected,
            "{participants:?}"
        );
    }

    // The first placements document that lists a placement decides its area.
    let mut b = fixture_b();
    let mut copy = placements_mut(&mut b, "areas/start/placements.json").clone();
    copy.area = id(80);
    b.documents
        .insert(path("areas/zz/placements.json"), Document::Placements(copy));
    assert_eq!(placement_area(&b, id(14)), Some(id(13)));
}

fn proximity() -> Option<Vec<EngageTriggerWire>> {
    Some(vec![EngageTriggerWire::Proximity {
        distance: Fx16_16::from_raw(262_144),
    }])
}

/// S5 (B-5): the start encounter wins wherever it sorts; else the first one.
#[test]
fn seat_encounter_is_start_else_first() {
    let with_a_first = |first: Option<Vec<EngageTriggerWire>>,
                        second: Option<Vec<EngageTriggerWire>>| {
        let mut b = fixture_b();
        let mut extra = encounter_mut(&mut b, "encounters/first-blood.json").clone();
        extra.id = id(90);
        extra.slug = "a-first".into();
        extra.participants.truncate(1);
        extra.participants[0].placement = id(15);
        extra.engage = first;
        b.documents
            .insert(path("encounters/a-first.json"), Document::Encounter(extra));
        encounter_mut(&mut b, "encounters/first-blood.json").engage = second;
        b
    };
    // `a-first` sorts first but is not the start encounter.
    for first in [proximity(), Some(vec![])] {
        let b = with_a_first(first, None);
        assert_eq!(
            entry_area_encounters(&b)
                .iter()
                .map(|e| e.id)
                .collect::<Vec<_>>(),
            vec![id(90), id(21)]
        );
        assert_eq!(start_encounter(&b).map(|e| e.id), Some(id(21)));
        assert_eq!(
            seat_plan(&b),
            Some(SeatPlan::Implicit { encounter: id(21) })
        );
    }
    // No start encounter: the first entry-area encounter in key order.
    for (first, second) in [
        (proximity(), proximity()),
        (Some(vec![]), proximity()),
        (proximity(), Some(vec![])),
    ] {
        let b = with_a_first(first, second);
        assert!(start_encounter(&b).is_none());
        assert_eq!(
            seat_plan(&b),
            Some(SeatPlan::Implicit { encounter: id(90) })
        );
    }
}

/// S4 (B-4) and S11 (B-4 (a)): pointers read slot index, then control index.
#[test]
fn pointers_name_slot_then_control() {
    let pointers = |loaded: &LoadedCampaign, code: DiagnosticCode| -> Vec<String> {
        validate(loaded)
            .into_iter()
            .filter(|d| d.code == code)
            .map(|d| d.pointer)
            .collect()
    };
    // Findings at (0, 2), (1, 0) and (2, 1): no swap or repeat of s and c keeps them.
    let expected = vec![
        "/players/0/controls/2".to_string(),
        "/players/1/controls/0".to_string(),
        "/players/2/controls/1".to_string(),
    ];
    let players = |a: u128, b: u128, c: u128| {
        [
            ("p0", vec![14, 15, a]),
            ("p1", vec![b]),
            ("p2", vec![15, c]),
        ]
    };
    let build = |loaded: LoadedCampaign, entries: [(&str, Vec<u128>); 3]| {
        let slots: Vec<(&str, &[u128])> = entries.iter().map(|(n, c)| (*n, c.as_slice())).collect();
        with_players(loaded, &slots)
    };
    let dangling = build(fixture_b(), players(999, 998, 997));
    assert_eq!(
        pointers(&dangling, DiagnosticCode::DanglingReference),
        expected
    );
    let wrong = build(fixture_b(), players(16, 16, 16));
    assert_eq!(
        pointers(&wrong, DiagnosticCode::WrongReferenceKind),
        expected
    );

    let mut seats = fixture_b();
    for (kind, prefab_id, placement_id) in [("prop", 40u128, 41u128), ("item", 42, 43)] {
        let document = if kind == "prop" {
            Document::Prop(Prop {
                id: id(prefab_id),
                slug: "crate".into(),
                name: "fixture.hero".into(),
                note: None,
                tags: vec![],
                model: None,
            })
        } else {
            Document::Item(Item {
                id: id(prefab_id),
                slug: "potion".into(),
                name: "fixture.hero".into(),
                note: None,
                stats: BTreeMap::new(),
                tags: vec![],
                model: None,
                equip: None,
            })
        };
        seats
            .documents
            .insert(path(&format!("{kind}s/x.json")), document);
        let placements = placements_mut(&mut seats, "areas/start/placements.json");
        let mut placement = placements.placements[0].clone();
        placement.id = id(placement_id);
        placement.slug = format!("{kind}-spawn");
        placement.prefab = id(prefab_id);
        placements.placements.push(placement);
    }
    let seats = build(seats, players(41, 43, 43));
    assert_eq!(pointers(&seats, DiagnosticCode::SeatNotCreature), expected);

    // Introspection edges: three slots of distinct placements.
    let mut b = fixture_b();
    let placements = placements_mut(&mut b, "areas/start/placements.json");
    for n in [50u128, 51, 52] {
        let mut clone = placements.placements[0].clone();
        clone.id = id(n);
        clone.slug = format!("clone-{n}");
        placements.placements.push(clone);
    }
    let b = with_players(b, &[("p0", &[14, 15]), ("p1", &[50]), ("p2", &[51, 52])]);
    let bytes = explain_object(&b, id(11)).unwrap().unwrap();
    let report: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let mut edges: Vec<(String, String)> = report["outbound"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            (
                e["pointer"].as_str().unwrap().to_string(),
                e["target"].as_str().unwrap().to_string(),
            )
        })
        .filter(|(pointer, _)| pointer.starts_with("/players"))
        .collect();
    edges.sort();
    let want = |pointer: &str, target: u128| (pointer.to_string(), id(target).to_string());
    assert_eq!(
        edges,
        vec![
            want("/players/0/controls/0", 14),
            want("/players/0/controls/1", 15),
            want("/players/1/controls/0", 50),
            want("/players/2/controls/0", 51),
            want("/players/2/controls/1", 52),
        ]
    );
}

/// S6 (B-6).
#[test]
fn runnable_seat_findings() {
    let b = fixture_b();
    assert_eq!(
        validate_runnable(&b),
        vec![Diagnostic {
            file: Some(path("campaign.json")),
            pointer: "/players".into(),
            severity: Severity::Warning,
            code: DiagnosticCode::ImplicitSeatPlan,
            message: format!(
                "no players: one slot controls the side of encounter {}'s first participant",
                id(21)
            ),
            suggested_fix: Some("set players to choose what each player controls".into()),
        }]
    );
    let authored = with_players(fixture_b(), &[("p1", &[14])]);
    assert_eq!(validate_runnable(&authored), vec![]);

    let a = fixture_a();
    assert_eq!(
        seat_findings(validate_runnable(&a)),
        vec![Diagnostic {
            file: Some(path("campaign.json")),
            pointer: "/players".into(),
            severity: Severity::Error,
            code: DiagnosticCode::MissingSeatPlan,
            message: format!(
                "no players, and entry area {} has no encounter to take the party from",
                id(3)
            ),
            suggested_fix: Some(
                "set players: the slots and the creature placements each controls".into()
            ),
        }]
    );
    let a = with_players(fixture_a(), &[("p1", &[5])]);
    assert_eq!(seat_findings(validate_runnable(&a)), vec![]);
}

/// S7 (B-7).
#[test]
fn validate_is_unchanged() {
    assert_eq!(validate(&fixture_a()), vec![]);
    assert_eq!(validate(&fixture_b()), vec![]);
    // The warning lives only in the runnable pass.
    assert!(validate(&fixture_b())
        .iter()
        .all(|d| d.code != DiagnosticCode::ImplicitSeatPlan));
}

/// S9 (Reading 11).
#[test]
fn shipped_campaigns_seats() {
    for (root, encounter) in [
        ("campaigns/demo/adventure", 21),
        ("campaigns/demo/walk", 21),
        ("campaigns/fixtures/combat_basic", 21),
        ("campaigns/fixtures/combat_srd", 44),
    ] {
        let (_, loaded) = load_tree(root);
        assert_eq!(
            seat_plan(&loaded),
            Some(SeatPlan::Implicit {
                encounter: id(encounter)
            }),
            "{root}"
        );
        assert_eq!(validate(&loaded), vec![], "{root}");
        let findings = validate_runnable(&loaded);
        let seat = seat_findings(findings.clone());
        assert_eq!(seat.len(), 1, "{root}: {findings:?}");
        assert_eq!(seat[0].code, DiagnosticCode::ImplicitSeatPlan, "{root}");
        assert_eq!(seat[0].severity, Severity::Warning, "{root}");
    }
}

/// S11 (B-4 (a)).
#[test]
fn introspection_lists_slot_edges() {
    let outbound = |loaded: &LoadedCampaign| -> Vec<(String, String)> {
        let bytes = explain_object(loaded, id(11)).unwrap().unwrap();
        let report: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        report["outbound"]
            .as_array()
            .unwrap()
            .iter()
            .map(|edge| {
                (
                    edge["pointer"].as_str().unwrap().to_string(),
                    edge["target"].as_str().unwrap().to_string(),
                )
            })
            .collect()
    };
    let with = with_players(fixture_b(), &[("p1", &[14])]);
    assert!(outbound(&with).contains(&("/players/0/controls/0".to_string(), id(14).to_string())));
    assert!(outbound(&fixture_b())
        .iter()
        .all(|(pointer, _)| !pointer.starts_with("/players")));
}
