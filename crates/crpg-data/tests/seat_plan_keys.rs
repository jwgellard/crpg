#![forbid(unsafe_code)]
//! T186-keys: independent contract tests for the seat plan and replication
//! flag (`tasks/T186.md` B-1..B-7, S1..S9, S11).
mod support;

use crpg_core::{Fx16_16, Ulid};
use crpg_data::*;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

type Files = BTreeMap<SourcePath, Vec<u8>>;

fn engine() -> semver::Version {
    "0.1.0".parse().unwrap()
}

fn path(s: &str) -> SourcePath {
    s.parse().unwrap()
}

fn id(n: u128) -> Ulid {
    Ulid::from_u128(n)
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
}

fn read_tree(root: &Path) -> Files {
    fn walk(dir: &Path, root: &Path, out: &mut Files) {
        for entry in fs::read_dir(dir).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            let kind = entry.file_type().unwrap();
            if kind.is_dir() {
                walk(&path, root, out);
            } else if kind.is_file() {
                let name = path.file_name().unwrap().to_string_lossy().into_owned();
                if name == ".gitattributes" {
                    continue;
                }
                let relative = path
                    .strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                let key: SourcePath = relative.parse().unwrap();
                out.insert(key, fs::read(&path).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}

fn fixture_a_files() -> Files {
    support::fixture_files()
}

fn fixture_b_files() -> Files {
    read_tree(&repo_root().join("campaigns/fixtures/combat_basic"))
}

fn load_a() -> LoadedCampaign {
    load_campaign(&fixture_a_files(), &engine()).unwrap()
}

fn load_b() -> LoadedCampaign {
    load_campaign(&fixture_b_files(), &engine()).unwrap()
}

fn slot(name: &str, controls: &[u128]) -> PlayerSlot {
    PlayerSlot {
        slot: name.to_string(),
        controls: controls.iter().map(|&n| id(n)).collect(),
    }
}

fn b_campaign() -> Campaign {
    let files = fixture_b_files();
    let Document::Campaign(c) = read_document(&files[&path("campaign.json")]).unwrap() else {
        panic!("campaign")
    };
    c
}

fn campaign_mut(loaded: &mut LoadedCampaign) -> &mut Campaign {
    let Document::Campaign(c) = loaded.documents.get_mut(&path("campaign.json")).unwrap() else {
        panic!("campaign")
    };
    c
}

fn encounter_mut<'a>(loaded: &'a mut LoadedCampaign, file: &str) -> &'a mut Encounter {
    let Document::Encounter(e) = loaded.documents.get_mut(&path(file)).unwrap() else {
        panic!("encounter")
    };
    e
}

fn with_players(mut loaded: LoadedCampaign, players: Vec<PlayerSlot>) -> LoadedCampaign {
    campaign_mut(&mut loaded).players = Some(players);
    loaded
}

fn malformed_message(result: Result<Document, DataError>) -> String {
    match result {
        Err(DataError::Malformed { message, .. }) => message,
        other => panic!("expected Malformed, got {other:?}"),
    }
}

fn malformed_players(players: Vec<PlayerSlot>) -> String {
    let mut c = b_campaign();
    c.players = Some(players);
    let doc = Document::Campaign(c);
    let write_msg = match write_document(&doc) {
        Err(DataError::Malformed { message, .. }) => message,
        Ok(_) => panic!("expected write Malformed, got Ok"),
        Err(e) => panic!("expected write Malformed, got {e}"),
    };
    let bytes = canonical_json(&doc).unwrap();
    let read_msg = malformed_message(read_document(&bytes));
    assert_eq!(write_msg, read_msg, "write and read messages differ");
    let mut files = fixture_b_files();
    files.insert(path("campaign.json"), bytes);
    match load_campaign(&files, &engine()) {
        Err(DataError::Malformed {
            path: Some(p),
            message,
        }) => {
            assert_eq!(p, path("campaign.json"));
            assert_eq!(message, write_msg);
        }
        Err(e) => panic!("expected Malformed at campaign.json, got {e}"),
        Ok(_) => panic!("expected Malformed at campaign.json, got Ok"),
    }
    write_msg
}

fn assert_accepted(players: &[PlayerSlot]) {
    let mut c = b_campaign();
    c.players = Some(players.to_vec());
    let doc = Document::Campaign(c);
    let bytes = write_document(&doc)
        .unwrap_or_else(|e| panic!("players {players:?} should be accepted: {e}"));
    let back = read_document(&bytes)
        .unwrap_or_else(|e| panic!("players {players:?} should read back: {e}"));
    assert_eq!(back, doc, "read back differs for {players:?}");
}

fn assert_decls_absent(decls: &[VarDecl]) {
    for decl in decls {
        assert_eq!(decl.replicated, None, "decl {} replicated", decl.name);
        assert!(!decl.is_replicated(), "decl {} is_replicated", decl.name);
    }
}

fn assert_absent_fields(doc: &Document) {
    match doc {
        Document::Campaign(c) => assert_eq!(c.players, None),
        Document::World(w) => assert_decls_absent(&w.variables),
        Document::Variables(v) => assert_decls_absent(&v.variables),
        Document::Graph(g) => assert_decls_absent(&g.locals),
        Document::Triggers(t) => {
            for graph in &t.graphs {
                assert_decls_absent(&graph.locals);
            }
        }
        _ => {}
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

// ---------------------------------------------------------------------------
// B-1 / S1: absence.
// ---------------------------------------------------------------------------

/// Fixture B's files on a historic tag, in key order: (file, tag read, tag written).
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

#[test]
fn b1_absent_fields_are_today() {
    let mut identical = 0;
    for (file, bytes) in fixture_a_files() {
        if file.as_str().ends_with(".lock") {
            continue;
        }
        let doc = read_document(&bytes).unwrap_or_else(|e| panic!("{file}: {e}"));
        assert_absent_fields(&doc);
        assert_eq!(write_document(&doc).unwrap(), bytes, "A {file}");
        identical += 1;
    }
    let mut exempt = Vec::new();
    for (file, bytes) in fixture_b_files() {
        if file.as_str().ends_with(".lock") {
            continue;
        }
        let doc = read_document(&bytes).unwrap_or_else(|e| panic!("{file}: {e}"));
        assert_absent_fields(&doc);
        let written = write_document(&doc).unwrap();
        if let Some((_, from, to)) = MIGRATED_B.iter().find(|(f, _, _)| *f == file.as_str()) {
            // The exempt files: B's /1 documents migrate on read, so write
            // emits /2 (D32c clause (iii) covers current-tag documents only).
            let src: Value = serde_json::from_slice(&bytes).unwrap();
            let dst: Value = serde_json::from_slice(&written).unwrap();
            assert_eq!(src["schema"], json!(from), "B {file}");
            assert_eq!(dst["schema"], json!(to), "B {file}");
            let again = read_document(&written).unwrap();
            assert_eq!(again, doc, "B {file} migrated read");
            assert_eq!(
                write_document(&again).unwrap(),
                written,
                "B {file} migrated write"
            );
            exempt.push(file.as_str().to_string());
        } else {
            assert_eq!(written, bytes, "B {file}");
            identical += 1;
        }
    }
    let expected: Vec<String> = MIGRATED_B.iter().map(|(f, _, _)| f.to_string()).collect();
    assert_eq!(exempt, expected);
    // A: 8 non-lock files; B: 12 non-lock files, three of them exempt.
    assert_eq!(identical, 17);
    let a = fixture_a_files();
    let Document::World(mut world) = read_document(&a[&path("worlds/world.json")]).unwrap() else {
        panic!("world")
    };
    world.variables.push(VarDecl {
        name: "v".into(),
        value_type: ValueType::Bool,
        default: DataValue::Bool(true),
        scope: VariableScope::Campaign,
        replicated: None,
    });
    let doc = Document::World(world);
    let bytes = write_document(&doc).unwrap();
    let text = String::from_utf8(bytes.clone()).unwrap();
    assert!(!text.contains("\"replicated\""), "{text}");
    assert_eq!(read_document(&bytes).unwrap(), doc);
}

// ---------------------------------------------------------------------------
// B-2 / S2: round trip.
// ---------------------------------------------------------------------------

#[test]
fn b2_round_trip() {
    let mut c = b_campaign();
    c.players = Some(vec![slot("p1", &[14]), slot("p2", &[15])]);
    let doc = Document::Campaign(c);
    let bytes = write_document(&doc).unwrap();
    let text = String::from_utf8(bytes.clone()).unwrap();
    let players_at = text.find("\"players\": [").expect("players array");
    let tail = &text[players_at..];
    let controls_at = tail.find("\"controls\"").expect("controls key");
    let slot_at = tail.find("\"slot\"").expect("slot key");
    assert!(controls_at < slot_at, "controls before slot in {tail}");
    assert_eq!(read_document(&bytes).unwrap(), doc);

    let a = fixture_a_files();
    let Document::World(mut world) = read_document(&a[&path("worlds/world.json")]).unwrap() else {
        panic!("world")
    };
    let base = VarDecl {
        name: "v".into(),
        value_type: ValueType::Bool,
        default: DataValue::Bool(true),
        scope: VariableScope::Campaign,
        replicated: Some(false),
    };
    assert!(!base.is_replicated());
    world.variables.push(base.clone());
    let doc_false = Document::World(world.clone());
    let false_bytes = write_document(&doc_false).unwrap();
    let false_text = String::from_utf8(false_bytes.clone()).unwrap();
    assert!(false_text.contains("\"replicated\": false"), "{false_text}");
    assert_eq!(read_document(&false_bytes).unwrap(), doc_false);

    let mut true_decl = base.clone();
    true_decl.replicated = Some(true);
    assert!(true_decl.is_replicated());
    world.variables.clear();
    world.variables.push(true_decl);
    let doc_true = Document::World(world);
    let true_bytes = write_document(&doc_true).unwrap();
    let true_text = String::from_utf8(true_bytes.clone()).unwrap();
    assert!(true_text.contains("\"replicated\": true"), "{true_text}");
    assert_eq!(read_document(&true_bytes).unwrap(), doc_true);

    let none_decl = VarDecl {
        replicated: None,
        ..base
    };
    assert!(!none_decl.is_replicated());

    let mut value: Value = serde_json::from_slice(&true_bytes).unwrap();
    value["variables"][0]["replicated"] = json!("yes");
    assert!(matches!(
        read_document(&canonical_json(&value).unwrap()),
        Err(DataError::Malformed { .. })
    ));

    let mut campaign_value: Value = serde_json::from_slice(&bytes).unwrap();
    campaign_value["players"][0]["seat"] = json!(1);
    assert!(matches!(
        read_document(&canonical_json(&campaign_value).unwrap()),
        Err(DataError::Malformed { .. })
    ));
}

// ---------------------------------------------------------------------------
// B-3 / S3: read-time refusals.
// ---------------------------------------------------------------------------

#[test]
fn b3_refusals_exact_messages() {
    assert_eq!(
        malformed_players(vec![]),
        "campaign players must list at least one slot"
    );

    let sixty_five: Vec<PlayerSlot> = (0..=64u128)
        .map(|i| slot(&format!("s{i}"), &[1000 + i]))
        .collect();
    assert_eq!(
        malformed_players(sixty_five),
        "campaign players lists more than 64 slots"
    );

    for name in [
        "".to_string(),
        "P1".to_string(),
        "a--b".to_string(),
        "-a".to_string(),
        "a-".to_string(),
        "a_b".to_string(),
        "a".repeat(33),
    ] {
        let want = format!(
            "player slot {name:?} must be 1-32 bytes of a-z and 0-9 joined by single hyphens"
        );
        assert_eq!(
            malformed_players(vec![slot(&name, &[14])]),
            want,
            "name {name:?}"
        );
    }

    assert_eq!(
        malformed_players(vec![slot("p1", &[14]), slot("p1", &[15])]),
        "player slot \"p1\" appears twice"
    );

    let big: Vec<u128> = (0..1025u128).map(|i| 1000 + i).collect();
    assert_eq!(
        malformed_players(vec![slot("p1", &big)]),
        "player slot \"p1\" controls more than 1024 placements"
    );

    assert_eq!(
        malformed_players(vec![slot("p1", &[14]), slot("p2", &[14])]),
        format!(
            "placement {} is controlled by player slots \"p1\" and \"p2\"",
            id(14)
        )
    );
    assert_eq!(
        malformed_players(vec![slot("p1", &[14, 14])]),
        format!(
            "placement {} is controlled by player slots \"p1\" and \"p1\"",
            id(14)
        )
    );
}

#[test]
fn b3_accepted_edges() {
    let sixty_four: Vec<PlayerSlot> = (0..64u128)
        .map(|i| slot(&format!("s{i}"), &[1000 + i]))
        .collect();
    assert_accepted(&sixty_four);
    assert_accepted(&[slot("a", &[14])]);
    assert_accepted(&[slot(&"a".repeat(32), &[14])]);
    assert_accepted(&[slot("a-1-b2", &[14])]);
    let max: Vec<u128> = (0..1024u128).map(|i| 1000 + i).collect();
    assert_accepted(&[slot("p1", &max)]);
    assert_accepted(&[slot("p1", &[])]);
    assert_accepted(&[slot("p1", &[]), slot("p2", &[14])]);
}

#[test]
fn b3_precedence_pairs() {
    // (2) before (3).
    let mut sixty_five: Vec<PlayerSlot> = vec![slot("P1", &[])];
    for i in 1..=64u128 {
        sixty_five.push(slot(&format!("s{i}"), &[]));
    }
    assert_eq!(
        malformed_players(sixty_five),
        "campaign players lists more than 64 slots"
    );

    // (3) before (4).
    assert_eq!(
        malformed_players(vec![slot("P1", &[14]), slot("P1", &[15])]),
        "player slot \"P1\" must be 1-32 bytes of a-z and 0-9 joined by single hyphens"
    );

    // (3) before (6).
    let big: Vec<u128> = (0..1025u128).map(|i| 1000 + i).collect();
    assert_eq!(
        malformed_players(vec![slot("P1", &big)]),
        "player slot \"P1\" must be 1-32 bytes of a-z and 0-9 joined by single hyphens"
    );

    // (4) before (6).
    assert_eq!(
        malformed_players(vec![slot("p1", &[14]), slot("p1", &big)]),
        "player slot \"p1\" appears twice"
    );

    // (4) before (7).
    assert_eq!(
        malformed_players(vec![slot("p1", &[14]), slot("p1", &[14])]),
        "player slot \"p1\" appears twice"
    );

    // (6) before (7).
    let mut repeated = big.clone();
    repeated[1024] = 1000;
    assert_eq!(
        malformed_players(vec![slot("p1", &repeated)]),
        "player slot \"p1\" controls more than 1024 placements"
    );

    // Per slot in authored order, not rule by rule.
    assert_eq!(
        malformed_players(vec![slot("a", &big), slot("B", &[14])]),
        "player slot \"a\" controls more than 1024 placements"
    );
}

// ---------------------------------------------------------------------------
// B-4 / S4: validate ids and seat_not_creature.
// ---------------------------------------------------------------------------

fn hero_transform(loaded: &LoadedCampaign) -> Transform {
    let Document::Placements(p) = &loaded.documents[&path("areas/start/placements.json")] else {
        panic!("placements")
    };
    p.placements[0].transform.clone()
}

fn add_prop_and_placement(loaded: &mut LoadedCampaign) {
    loaded.documents.insert(
        path("props/crate.json"),
        Document::Prop(Prop {
            id: id(40),
            slug: "crate".into(),
            name: "fixture.hero".into(),
            note: None,
            tags: Vec::new(),
            model: None,
        }),
    );
    let transform = hero_transform(loaded);
    let Document::Placements(p) = loaded
        .documents
        .get_mut(&path("areas/start/placements.json"))
        .unwrap()
    else {
        panic!("placements")
    };
    p.placements.push(Placement {
        id: id(41),
        slug: "crate-spawn".into(),
        name: "fixture.hero-spawn".into(),
        note: None,
        prefab: id(40),
        transform,
        overrides: BTreeMap::new(),
        tags: Vec::new(),
    });
}

fn add_item_and_placement(loaded: &mut LoadedCampaign) {
    loaded.documents.insert(
        path("items/potion.json"),
        Document::Item(Item {
            id: id(42),
            slug: "potion".into(),
            name: "fixture.hero".into(),
            note: None,
            stats: BTreeMap::new(),
            tags: Vec::new(),
            model: None,
            equip: None,
        }),
    );
    let transform = hero_transform(loaded);
    let Document::Placements(p) = loaded
        .documents
        .get_mut(&path("areas/start/placements.json"))
        .unwrap()
    else {
        panic!("placements")
    };
    p.placements.push(Placement {
        id: id(43),
        slug: "potion-spawn".into(),
        name: "fixture.hero-spawn".into(),
        note: None,
        prefab: id(42),
        transform,
        overrides: BTreeMap::new(),
        tags: Vec::new(),
    });
}

#[test]
fn b4_controls_are_generic_references() {
    let ok = with_players(load_b(), vec![slot("p1", &[14])]);
    assert_eq!(validate(&ok), Vec::new());

    let dangling = with_players(load_b(), vec![slot("p1", &[999])]);
    let found = validate(&dangling);
    assert_eq!(found.len(), 1, "{found:?}");
    let d = &found[0];
    assert_eq!(
        d.file.as_ref().map(SourcePath::as_str),
        Some("campaign.json")
    );
    assert_eq!(d.pointer, "/players/0/controls/0");
    assert_eq!(d.code, DiagnosticCode::DanglingReference);
    assert_eq!(d.severity, Severity::Error);
    assert_eq!(
        d.message,
        format!("dangling player slot placement reference to {}", id(999))
    );

    let wrong = with_players(load_b(), vec![slot("p1", &[16])]);
    let found = validate(&wrong);
    assert_eq!(found.len(), 1, "{found:?}");
    let d = &found[0];
    assert_eq!(
        d.file.as_ref().map(SourcePath::as_str),
        Some("campaign.json")
    );
    assert_eq!(d.pointer, "/players/0/controls/0");
    assert_eq!(d.code, DiagnosticCode::WrongReferenceKind);
    assert!(
        d.message.starts_with(&format!(
            "wrong kind for player slot placement reference to {}",
            id(16)
        )),
        "{}",
        d.message
    );
}

#[test]
fn b4_seat_not_creature_prop_and_item() {
    let mut b = load_b();
    add_prop_and_placement(&mut b);
    let b = with_players(b, vec![slot("p1", &[41])]);
    let found = validate(&b);
    assert_eq!(found.len(), 1, "{found:?}");
    let d = &found[0];
    assert_eq!(
        d.file.as_ref().map(SourcePath::as_str),
        Some("campaign.json")
    );
    assert_eq!(d.pointer, "/players/0/controls/0");
    assert_eq!(d.severity, Severity::Error);
    assert_eq!(d.code, DiagnosticCode::SeatNotCreature);
    assert_eq!(
        d.message,
        format!(
            "player slot p1 controls placement {}, whose prefab {} is a prop, not a creature",
            id(41),
            id(40)
        )
    );
    assert_eq!(
        d.suggested_fix.as_deref(),
        Some("set the slot to a placed creature")
    );

    let mut b = load_b();
    add_item_and_placement(&mut b);
    let b = with_players(b, vec![slot("p1", &[43])]);
    let found = validate(&b);
    assert_eq!(found.len(), 1, "{found:?}");
    let d = &found[0];
    assert_eq!(
        d.file.as_ref().map(SourcePath::as_str),
        Some("campaign.json")
    );
    assert_eq!(d.pointer, "/players/0/controls/0");
    assert_eq!(d.severity, Severity::Error);
    assert_eq!(d.code, DiagnosticCode::SeatNotCreature);
    assert_eq!(
        d.message,
        format!(
            "player slot p1 controls placement {}, whose prefab {} is a item, not a creature",
            id(43),
            id(42)
        )
    );
    assert_eq!(
        d.suggested_fix.as_deref(),
        Some("set the slot to a placed creature")
    );
}

#[test]
fn b4_no_finding_for_dangling_placement_or_prefab() {
    let dangling = with_players(load_b(), vec![slot("p1", &[999])]);
    let found = validate(&dangling);
    assert!(
        found
            .iter()
            .all(|d| d.code != DiagnosticCode::SeatNotCreature),
        "{found:?}"
    );

    let mut b = load_b();
    let transform = hero_transform(&b);
    let Document::Placements(p) = b
        .documents
        .get_mut(&path("areas/start/placements.json"))
        .unwrap()
    else {
        panic!("placements")
    };
    p.placements.push(Placement {
        id: id(41),
        slug: "crate-spawn".into(),
        name: "fixture.hero-spawn".into(),
        note: None,
        prefab: id(998),
        transform,
        overrides: BTreeMap::new(),
        tags: Vec::new(),
    });
    let b = with_players(b, vec![slot("p1", &[41])]);
    let found = validate(&b);
    assert!(
        found
            .iter()
            .all(|d| d.code != DiagnosticCode::SeatNotCreature),
        "{found:?}"
    );
    assert!(
        found.iter().all(|d| !d.pointer.starts_with("/players")),
        "{found:?}"
    );
}

/// B-4: the pointer carries the slot index then the control index.
#[test]
fn b4_pointers_name_slot_then_control() {
    // Findings at (slot, control) = (0, 2), (1, 0) and (2, 1): no two share a
    // pointer under a swap of the indices or a repeat of either one.
    let dangling = with_players(
        load_b(),
        vec![
            slot("p0", &[14, 15, 999]),
            slot("p1", &[998]),
            slot("p2", &[15, 997]),
        ],
    );
    let pointers: Vec<(String, DiagnosticCode, String)> = validate(&dangling)
        .into_iter()
        .map(|d| (d.pointer, d.code, d.message))
        .collect();
    assert_eq!(
        pointers,
        vec![
            (
                "/players/0/controls/2".to_string(),
                DiagnosticCode::DanglingReference,
                format!("dangling player slot placement reference to {}", id(999))
            ),
            (
                "/players/1/controls/0".to_string(),
                DiagnosticCode::DanglingReference,
                format!("dangling player slot placement reference to {}", id(998))
            ),
            (
                "/players/2/controls/1".to_string(),
                DiagnosticCode::DanglingReference,
                format!("dangling player slot placement reference to {}", id(997))
            ),
        ]
    );

    let wrong = with_players(
        load_b(),
        vec![
            slot("p0", &[14, 15, 16]),
            slot("p1", &[16]),
            slot("p2", &[15, 16]),
        ],
    );
    let found = validate(&wrong);
    let wrong_pointers: Vec<&str> = found.iter().map(|d| d.pointer.as_str()).collect();
    assert_eq!(
        wrong_pointers,
        vec![
            "/players/0/controls/2",
            "/players/1/controls/0",
            "/players/2/controls/1"
        ],
        "{found:?}"
    );
    assert!(found
        .iter()
        .all(|d| d.code == DiagnosticCode::WrongReferenceKind));

    let mut seats = load_b();
    add_prop_and_placement(&mut seats);
    add_item_and_placement(&mut seats);
    let seats = with_players(
        seats,
        vec![
            slot("p0", &[14, 15, 41]),
            slot("p1", &[43]),
            slot("p2", &[15, 41]),
        ],
    );
    let found = validate(&seats);
    let by_pointer: Vec<(&str, DiagnosticCode, String)> = found
        .iter()
        .map(|d| (d.pointer.as_str(), d.code, d.message.clone()))
        .collect();
    assert_eq!(
        by_pointer,
        vec![
            (
                "/players/0/controls/2",
                DiagnosticCode::SeatNotCreature,
                format!(
                    "player slot p0 controls placement {}, whose prefab {} is a prop, not a creature",
                    id(41),
                    id(40)
                )
            ),
            (
                "/players/1/controls/0",
                DiagnosticCode::SeatNotCreature,
                format!(
                    "player slot p1 controls placement {}, whose prefab {} is a item, not a creature",
                    id(43),
                    id(42)
                )
            ),
            (
                "/players/2/controls/1",
                DiagnosticCode::SeatNotCreature,
                format!(
                    "player slot p2 controls placement {}, whose prefab {} is a prop, not a creature",
                    id(41),
                    id(40)
                )
            ),
        ],
        "{found:?}"
    );
}

// ---------------------------------------------------------------------------
// B-5 / S5: seat-plan sources.
// ---------------------------------------------------------------------------

#[test]
fn b5_baseline_sources_and_engage() {
    let b = load_b();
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

    let mut proximity = load_b();
    encounter_mut(&mut proximity, "encounters/first-blood.json").engage =
        Some(vec![EngageTriggerWire::Proximity {
            distance: Fx16_16::from_raw(262144),
        }]);
    assert_eq!(start_encounter(&proximity).map(|e| e.id), None);
    assert_eq!(
        seat_plan(&proximity),
        Some(SeatPlan::Implicit { encounter: id(21) })
    );

    let mut empty = load_b();
    encounter_mut(&mut empty, "encounters/first-blood.json").engage = Some(Vec::new());
    assert_eq!(start_encounter(&empty).map(|e| e.id), None);
    assert_eq!(
        seat_plan(&empty),
        Some(SeatPlan::Implicit { encounter: id(21) })
    );
}

#[test]
fn b5_authored_missing_and_fallback() {
    let b = with_players(load_b(), vec![slot("p1", &[14]), slot("p2", &[15])]);
    match seat_plan(&b) {
        Some(SeatPlan::Authored(slots)) => {
            assert_eq!(slots, &[slot("p1", &[14]), slot("p2", &[15])])
        }
        other => panic!("expected Authored, got {other:?}"),
    }

    let mut b = load_b();
    campaign_mut(&mut b).entry.area = id(99);
    assert!(entry_area_encounters(&b).is_empty());
    assert_eq!(start_encounter(&b).map(|e| e.id), None);
    assert_eq!(seat_plan(&b), Some(SeatPlan::Missing));

    let a = load_a();
    assert_eq!(seat_plan(&a), Some(SeatPlan::Missing));

    let mut none = load_b();
    none.documents.remove(&path("campaign.json"));
    assert_eq!(seat_plan(&none), None);
    assert!(validate_runnable(&none).is_empty());
}

#[test]
fn b5_first_encounter_in_key_order() {
    let mut b = load_b();
    let Document::Encounter(mut second) = b.documents[&path("encounters/first-blood.json")].clone()
    else {
        panic!("encounter")
    };
    second.id = id(90);
    second.slug = "a-first".into();
    second.name = "fixture.first-blood".into();
    second.participants = vec![EncounterParticipant {
        placement: id(15),
        initiative: 10,
    }];
    second.engage = None;
    b.documents
        .insert(path("encounters/a-first.json"), Document::Encounter(second));
    assert_eq!(start_encounter(&b).map(|e| e.id), Some(id(90)));
    assert_eq!(
        entry_area_encounters(&b)
            .iter()
            .map(|e| e.id)
            .collect::<Vec<_>>(),
        vec![id(90), id(21)]
    );
    assert_eq!(
        seat_plan(&b),
        Some(SeatPlan::Implicit { encounter: id(90) })
    );
}

/// Adds `encounters/a-first.json` (id 90), which sorts before `first-blood`.
fn add_a_first(loaded: &mut LoadedCampaign, engage: Option<Vec<EngageTriggerWire>>) {
    let Document::Encounter(mut extra) =
        loaded.documents[&path("encounters/first-blood.json")].clone()
    else {
        panic!("encounter")
    };
    extra.id = id(90);
    extra.slug = "a-first".into();
    extra.participants = vec![EncounterParticipant {
        placement: id(15),
        initiative: 10,
    }];
    extra.engage = engage;
    loaded
        .documents
        .insert(path("encounters/a-first.json"), Document::Encounter(extra));
}

fn proximity() -> Option<Vec<EngageTriggerWire>> {
    Some(vec![EngageTriggerWire::Proximity {
        distance: Fx16_16::from_raw(262144),
    }])
}

/// B-5: the seat encounter is the start encounter, else the first entry-area one.
#[test]
fn b5_seat_encounter_is_start_else_first() {
    // The start encounter (engage None) is second in key order: it wins over the first.
    let mut b = load_b();
    add_a_first(&mut b, proximity());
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
    let mut b = load_b();
    add_a_first(&mut b, Some(Vec::new()));
    assert_eq!(
        seat_plan(&b),
        Some(SeatPlan::Implicit { encounter: id(21) })
    );

    // No entry-area encounter has engage None: the first in key order, not the last.
    for (first, second) in [
        (proximity(), proximity()),
        (Some(Vec::new()), proximity()),
        (proximity(), Some(Vec::new())),
    ] {
        let mut b = load_b();
        add_a_first(&mut b, first);
        encounter_mut(&mut b, "encounters/first-blood.json").engage = second;
        assert_eq!(start_encounter(&b).map(|e| e.id), None);
        assert_eq!(
            entry_area_encounters(&b)
                .iter()
                .map(|e| e.id)
                .collect::<Vec<_>>(),
            vec![id(90), id(21)]
        );
        assert_eq!(
            seat_plan(&b),
            Some(SeatPlan::Implicit { encounter: id(90) })
        );
    }
}

fn add_other_area_and_placement(loaded: &mut LoadedCampaign) {
    let Document::Area(mut area) = loaded.documents[&path("areas/start/area.json")].clone() else {
        panic!("area")
    };
    area.id = id(80);
    area.slug = "other".into();
    area.name = "fixture.start".into();
    loaded
        .documents
        .insert(path("areas/other/area.json"), Document::Area(area));

    let Document::Placements(mut p) = loaded
        .documents
        .get(&path("areas/start/placements.json"))
        .unwrap()
        .clone()
    else {
        panic!("placements")
    };
    p.area = id(80);
    let mut pl = p.placements[0].clone();
    pl.id = id(81);
    pl.slug = "g2".into();
    pl.name = "fixture.goblin-spawn".into();
    pl.prefab = id(17);
    p.placements = vec![pl];
    loaded
        .documents
        .insert(path("areas/other/placements.json"), Document::Placements(p));
}

#[test]
fn b5_first_participant_and_first_placements_document() {
    let mut b = load_b();
    add_other_area_and_placement(&mut b);
    assert_eq!(placement_area(&b, id(81)), Some(id(80)));
    encounter_mut(&mut b, "encounters/first-blood.json").participants = vec![
        EncounterParticipant {
            placement: id(81),
            initiative: 10,
        },
        EncounterParticipant {
            placement: id(14),
            initiative: 9,
        },
    ];
    assert!(entry_area_encounters(&b).is_empty());
    assert_eq!(seat_plan(&b), Some(SeatPlan::Missing));

    encounter_mut(&mut b, "encounters/first-blood.json").participants = vec![
        EncounterParticipant {
            placement: id(14),
            initiative: 10,
        },
        EncounterParticipant {
            placement: id(81),
            initiative: 9,
        },
    ];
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

    // A first participant with no placement has no area.
    encounter_mut(&mut b, "encounters/first-blood.json").participants =
        vec![EncounterParticipant {
            placement: id(999),
            initiative: 10,
        }];
    assert!(entry_area_encounters(&b).is_empty());
    assert_eq!(seat_plan(&b), Some(SeatPlan::Missing));
}

#[test]
fn b5_first_manifest_and_first_placements_in_key_order() {
    let mut b = load_b();
    let Document::Placements(mut later) = b.documents[&path("areas/start/placements.json")].clone()
    else {
        panic!("placements")
    };
    later.area = id(80);
    b.documents.insert(
        path("areas/zz/placements.json"),
        Document::Placements(later),
    );
    assert_eq!(placement_area(&b, id(14)), Some(id(13)));

    let Document::Placements(mut earlier) =
        b.documents[&path("areas/start/placements.json")].clone()
    else {
        panic!("placements")
    };
    earlier.area = id(80);
    b.documents.insert(
        path("areas/00/placements.json"),
        Document::Placements(earlier),
    );
    assert_eq!(placement_area(&b, id(14)), Some(id(80)));

    let mut b = load_b();
    let Document::Campaign(mut first) = b.documents[&path("campaign.json")].clone() else {
        panic!("campaign")
    };
    first.entry.area = id(99);
    b.documents
        .insert(path("a-campaign.json"), Document::Campaign(first));
    assert_eq!(seat_plan(&b), Some(SeatPlan::Missing));
    b.documents.remove(&path("a-campaign.json"));
    assert_eq!(
        seat_plan(&b),
        Some(SeatPlan::Implicit { encounter: id(21) })
    );
}

// ---------------------------------------------------------------------------
// B-6 / S6: validate_runnable.
// ---------------------------------------------------------------------------

#[test]
fn b6_runnable_seat_findings_exact() {
    let b = load_b();
    let expected = vec![Diagnostic {
        file: Some(path("campaign.json")),
        pointer: "/players".into(),
        severity: Severity::Warning,
        code: DiagnosticCode::ImplicitSeatPlan,
        message: format!(
            "no players: one slot controls the side of encounter {}'s first participant",
            id(21)
        ),
        suggested_fix: Some("set players to choose what each player controls".into()),
    }];
    assert_eq!(validate_runnable(&b), expected);
    let before = b.documents.clone();
    assert_eq!(validate_runnable(&b), expected);
    assert_eq!(b.documents, before, "validate_runnable must be pure");

    let authored = with_players(load_b(), vec![slot("p1", &[14])]);
    assert_eq!(validate_runnable(&authored), Vec::new());

    let a = load_a();
    let seat = seat_findings(validate_runnable(&a));
    assert_eq!(seat.len(), 1, "{seat:?}");
    assert_eq!(
        seat[0].file.as_ref().map(SourcePath::as_str),
        Some("campaign.json")
    );
    assert_eq!(seat[0].pointer, "/players");
    assert_eq!(seat[0].severity, Severity::Error);
    assert_eq!(seat[0].code, DiagnosticCode::MissingSeatPlan);
    assert_eq!(
        seat[0].message,
        format!(
            "no players, and entry area {} has no encounter to take the party from",
            id(3)
        )
    );
    assert_eq!(
        seat[0].suggested_fix.as_deref(),
        Some("set players: the slots and the creature placements each controls")
    );

    let a_authored = with_players(load_a(), vec![slot("p1", &[5])]);
    assert!(seat_findings(validate_runnable(&a_authored)).is_empty());
    assert_eq!(validate(&a_authored), Vec::new());

    let mut none = load_b();
    none.documents.remove(&path("campaign.json"));
    assert_eq!(validate_runnable(&none), Vec::new());
}

#[test]
fn b6_first_manifest_path_positions_findings() {
    let mut b = load_b();
    let Document::Campaign(mut first) = b.documents[&path("campaign.json")].clone() else {
        panic!("campaign")
    };
    first.entry.area = id(99);
    b.documents
        .insert(path("a-campaign.json"), Document::Campaign(first));
    let seat = seat_findings(validate_runnable(&b));
    assert_eq!(seat.len(), 1, "{seat:?}");
    assert_eq!(
        seat[0].file.as_ref().map(SourcePath::as_str),
        Some("a-campaign.json")
    );
    assert_eq!(seat[0].pointer, "/players");
    assert_eq!(seat[0].code, DiagnosticCode::MissingSeatPlan);
    assert_eq!(
        seat[0].message,
        format!(
            "no players, and entry area {} has no encounter to take the party from",
            id(99)
        )
    );
}

// ---------------------------------------------------------------------------
// B-7 / S7: validate unchanged.
// ---------------------------------------------------------------------------

#[test]
fn b7_validate_is_unchanged() {
    let a = load_a();
    let b = load_b();
    assert_eq!(validate(&a), Vec::new());
    assert_eq!(validate(&b), Vec::new());
    assert_eq!(validate_files(&fixture_a_files(), &engine()), Vec::new());
    assert_eq!(validate_files(&fixture_b_files(), &engine()), Vec::new());

    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let broken_files = read_tree(&manifest_dir.join("tests/fixtures/broken_references"));
    let broken = load_campaign(&broken_files, &engine()).unwrap();
    let diagnostics = validate(&broken);
    assert_eq!(validate_files(&broken_files, &engine()), diagnostics);
    let snapshot =
        fs::read(manifest_dir.join("tests/snapshots/broken_references.diagnostics.json")).unwrap();
    assert_eq!(canonical_json(&diagnostics).unwrap(), snapshot);
}

// ---------------------------------------------------------------------------
// S8: schemas.
// ---------------------------------------------------------------------------

#[test]
fn s8_schemas_carry_the_fields() {
    let schemas = generated_schemas().unwrap();
    let campaign: Value = serde_json::from_slice(&schemas["campaign.schema.json"]).unwrap();
    assert_eq!(
        campaign.pointer("/oneOf/0/properties/players/type"),
        Some(&json!(["array", "null"]))
    );
    assert_eq!(
        campaign.pointer("/oneOf/0/properties/players/items/$ref"),
        Some(&json!("#/$defs/PlayerSlot"))
    );
    assert!(campaign
        .pointer("/oneOf/0/properties/players/description")
        .and_then(Value::as_str)
        .is_some());
    let campaign_required = campaign
        .pointer("/oneOf/0/required")
        .unwrap()
        .as_array()
        .unwrap();
    assert!(!campaign_required.iter().any(|v| v == "players"));
    let slot = campaign.pointer("/$defs/PlayerSlot").unwrap();
    assert_eq!(slot.pointer("/additionalProperties"), Some(&json!(false)));
    let slot_required = slot.pointer("/required").unwrap().as_array().unwrap();
    assert_eq!(slot_required.len(), 2);
    assert!(slot_required.iter().any(|v| v == "slot"));
    assert!(slot_required.iter().any(|v| v == "controls"));
    let ref_kinds = slot
        .pointer("/properties/controls/x-ref-kinds")
        .or_else(|| slot.pointer("/properties/controls/items/x-ref-kinds"));
    assert_eq!(ref_kinds, Some(&json!(["placement"])));

    for file in [
        "world.schema.json",
        "graph.schema.json",
        "triggers.schema.json",
        "variables.schema.json",
    ] {
        let schema: Value = serde_json::from_slice(&schemas[file]).unwrap();
        assert_eq!(
            schema.pointer("/$defs/VarDecl/properties/replicated/type"),
            Some(&json!(["boolean", "null"])),
            "{file}"
        );
        let required = schema
            .pointer("/$defs/VarDecl/required")
            .unwrap()
            .as_array()
            .unwrap();
        assert!(!required.iter().any(|v| v == "replicated"), "{file}");
    }
}

// ---------------------------------------------------------------------------
// S9: shipped campaigns.
// ---------------------------------------------------------------------------

#[test]
fn s9_shipped_campaigns_seats() {
    for (root, encounter) in [
        ("campaigns/demo/adventure", 21u128),
        ("campaigns/demo/walk", 21),
        ("campaigns/fixtures/combat_basic", 21),
        ("campaigns/fixtures/combat_srd", 44),
    ] {
        let files = read_tree(&repo_root().join(root));
        let loaded = load_campaign(&files, &engine()).unwrap_or_else(|e| panic!("{root}: {e}"));
        assert_eq!(
            seat_plan(&loaded),
            Some(SeatPlan::Implicit {
                encounter: id(encounter)
            }),
            "{root}"
        );
        assert_eq!(validate(&loaded), Vec::new(), "{root}");
        let seat = seat_findings(validate_runnable(&loaded));
        assert_eq!(seat.len(), 1, "{root}: {seat:?}");
        assert_eq!(seat[0].code, DiagnosticCode::ImplicitSeatPlan, "{root}");
        assert_eq!(seat[0].severity, Severity::Warning, "{root}");
        assert_eq!(
            seat[0].file.as_ref().map(SourcePath::as_str),
            Some("campaign.json"),
            "{root}"
        );
        assert_eq!(seat[0].pointer, "/players", "{root}");
        assert_eq!(
            seat[0].message,
            format!(
                "no players: one slot controls the side of encounter {}'s first participant",
                id(encounter)
            ),
            "{root}"
        );
        assert_eq!(
            seat[0].suggested_fix.as_deref(),
            Some("set players to choose what each player controls"),
            "{root}"
        );
    }
}

// ---------------------------------------------------------------------------
// S11: introspection.
// ---------------------------------------------------------------------------

#[test]
fn s11_introspection_lists_slot_edges() {
    let b = with_players(load_b(), vec![slot("p1", &[14])]);
    let report_bytes = explain_object(&b, id(11))
        .unwrap()
        .expect("campaign report");
    let report: Value = serde_json::from_slice(&report_bytes).unwrap();
    let outbound = report["outbound"].as_array().unwrap();
    assert!(
        outbound.iter().any(|edge| {
            edge["pointer"] == "/players/0/controls/0"
                && edge["target"] == json!(id(14).to_string())
                && edge["source"] == json!(id(11).to_string())
        }),
        "{outbound:?}"
    );

    let placement_bytes = explain_object(&b, id(14))
        .unwrap()
        .expect("placement report");
    let placement: Value = serde_json::from_slice(&placement_bytes).unwrap();
    let inbound = placement["inbound"].as_array().unwrap();
    assert!(
        inbound.iter().any(|edge| {
            edge["pointer"] == "/players/0/controls/0"
                && edge["target"] == json!(id(14).to_string())
        }),
        "{inbound:?}"
    );

    let plain = load_b();
    let plain_bytes = explain_object(&plain, id(11))
        .unwrap()
        .expect("campaign report");
    let plain_report: Value = serde_json::from_slice(&plain_bytes).unwrap();
    let plain_outbound = plain_report["outbound"].as_array().unwrap();
    assert!(
        !plain_outbound.iter().any(|edge| edge["pointer"]
            .as_str()
            .is_some_and(|p| p.starts_with("/players"))),
        "{plain_outbound:?}"
    );
}

/// Adds creature placements with the given ids, cloned from placement 14.
fn add_hero_clones(loaded: &mut LoadedCampaign, ids: &[u128]) {
    let Document::Placements(p) = loaded
        .documents
        .get_mut(&path("areas/start/placements.json"))
        .unwrap()
    else {
        panic!("placements")
    };
    for &n in ids {
        let mut clone = p.placements[0].clone();
        clone.id = id(n);
        clone.slug = format!("clone-{n}");
        p.placements.push(clone);
    }
}

/// S11 (B-4 (a)): the edge pointer names the slot index then the control index.
#[test]
fn s11_edge_pointers_name_slot_then_control() {
    let mut b = load_b();
    add_hero_clones(&mut b, &[50, 51, 52]);
    let b = with_players(
        b,
        vec![
            slot("p0", &[14, 15]),
            slot("p1", &[50]),
            slot("p2", &[51, 52]),
        ],
    );
    let report: Value =
        serde_json::from_slice(&explain_object(&b, id(11)).unwrap().unwrap()).unwrap();
    let mut seen: Vec<(String, String)> = report["outbound"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|edge| {
            let pointer = edge["pointer"].as_str().unwrap();
            pointer.starts_with("/players").then(|| {
                (
                    pointer.to_string(),
                    edge["target"].as_str().unwrap().to_string(),
                )
            })
        })
        .collect();
    seen.sort();
    let want = |pointer: &str, target: u128| (pointer.to_string(), id(target).to_string());
    assert_eq!(
        seen,
        vec![
            want("/players/0/controls/0", 14),
            want("/players/0/controls/1", 15),
            want("/players/1/controls/0", 50),
            want("/players/2/controls/0", 51),
            want("/players/2/controls/1", 52),
        ]
    );

    for (target, pointer) in [
        (15, "/players/0/controls/1"),
        (50, "/players/1/controls/0"),
        (52, "/players/2/controls/1"),
    ] {
        let report: Value =
            serde_json::from_slice(&explain_object(&b, id(target)).unwrap().unwrap()).unwrap();
        let inbound: Vec<&str> = report["inbound"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|edge| edge["pointer"].as_str())
            .filter(|p| p.starts_with("/players"))
            .collect();
        assert_eq!(inbound, vec![pointer], "target {target}");
    }
}
