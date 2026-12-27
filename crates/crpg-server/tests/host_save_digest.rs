//! T196e contract tests: the digest save header (version 2), the digest check
//! at `attach` and the `NotAttached` gate (tasks/T196.md E1-E9).
//!
//! Oracles are independent of `crpg_server::save` where the claim is a byte
//! form (hand-built bytes) and compare against an uninterrupted twin where
//! the claim is continuation. Tests write only under
//! `CARGO_TARGET_TMPDIR/crpg-server/host_save_digest/`, one directory per test.

#[path = "support/definition.rs"]
mod definition;

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crpg_core::{EntityId, Fx16_16};
use crpg_game::{Digest, GameDefinition, SourcePath};
use crpg_nav::{bake_box, NavRect};
use crpg_net::protocol_v3::PauseRights;
use crpg_persist::{load_file, save_file, MAX_PAYLOAD_BYTES};
use crpg_script::{Limits, PageVocabulary};
use crpg_server::checkpoint::CheckpointError;
use crpg_server::host::{
    Bootstrap, BootstrapError, ControlGrant, DisclosureGrants, FactGrants, Host, HostError,
    HostSettings, SeatGrant, MVP_AI_BUDGET,
};
use crpg_server::save::{
    decode_host_save, encode_host_save, encode_host_save_digest, load_host_file, save_host_file,
    SaveError, SaveIdentity, ENGINE_VERSION, HOST_SAVE_DIGEST_BYTES, HOST_SAVE_DIGEST_VERSION,
    HOST_SAVE_FIXED_BYTES, HOST_SAVE_KIND, HOST_SAVE_VERSION, MAX_HOST_SAVE_DIGEST_HEADER_BYTES,
    MAX_HOST_SAVE_HEADER_BYTES,
};
use crpg_sim::{CombatAction, CombatError, EncounterMode, MoveError, NavRevision};
use definition::{basic, def, ent, mp, sp, Files, CFG, D, E, F};
use serde_json::json;

// ---------------------------------------------------------------------------
// Helpers.
// ---------------------------------------------------------------------------

fn case_dir(case: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("crpg-server")
        .join("host_save_digest")
        .join(case);
    match fs::remove_dir_all(&dir) {
        Ok(()) => {}
        Err(e) if e.kind() == ErrorKind::NotFound => {}
        Err(e) => panic!("cannot clear {}: {e}", dir.display()),
    }
    fs::create_dir_all(&dir).expect("creates the case directory");
    dir
}

fn path(text: &str) -> SourcePath {
    text.parse().expect("campaign source path")
}

/// The save identity a definition's own identity gives.
fn identity_of(definition: &GameDefinition) -> SaveIdentity {
    let identity = definition.identity();
    SaveIdentity {
        campaign_id: identity.campaign,
        campaign_version: identity.version.clone(),
    }
}

/// The hand-built identity of the v1 byte pin of `host_save.rs`.
fn pin_identity() -> SaveIdentity {
    SaveIdentity {
        campaign_id: crpg_core::Ulid::from_u128(0x0102_0304_0506_0708_090a_0b0c_0d0e_0f10),
        campaign_version: "1.2.3-rc.1+b7".to_owned(),
    }
}

/// The header both versions share, hand-built (`save_version` first).
fn header(version: u32, id: u128, cv: &[u8]) -> Vec<u8> {
    let engine = ENGINE_VERSION.as_bytes();
    let mut out = version.to_le_bytes().to_vec();
    out.extend_from_slice(&id.to_be_bytes());
    out.push(u8::try_from(cv.len()).expect("short text"));
    out.extend_from_slice(cv);
    out.push(u8::try_from(engine.len()).expect("short text"));
    out.extend_from_slice(engine);
    out
}

/// Everything "unchanged" covers (the contract's Notation), plus the closed
/// flag and the checkpoint bytes, which carry the captures and the pause.
#[derive(Debug, PartialEq, Eq)]
struct HostState {
    authority: [u8; 32],
    settings: HostSettings,
    nav: Option<NavRevision>,
    pages_bound: bool,
    attached: bool,
    digest: Option<Digest>,
    seats: Vec<SeatGrant>,
    closed: bool,
    checkpoint: Vec<u8>,
}

fn state(host: &Host) -> HostState {
    HostState {
        authority: host.authority_hash(),
        settings: host.settings(),
        nav: host.nav_revision(),
        pages_bound: host.event_pages_bound(),
        attached: host.is_attached(),
        digest: host.definition_digest(),
        seats: host.seat_grants().to_vec(),
        closed: host.is_closed(),
        checkpoint: host.save_checkpoint().expect("a quiescent host saves"),
    }
}

/// `s = start(def(BASIC), 7, CFG, 0, MP)`.
fn started() -> (GameDefinition, Host) {
    let definition = def(&basic());
    let host = Host::start(&definition, 7, CFG, 0, mp()).expect("starts");
    (definition, host)
}

/// The E4 script's AI actors: every combatant, ascending.
fn everyone(host: &Host) -> Vec<EntityId> {
    host.placements()
        .into_iter()
        .map(|(entity, _)| entity)
        .collect()
}

/// One cycle of the E4 script at `now = 100 * i`.
fn cycle(host: &mut Host, i: u64) {
    let all = everyone(host);
    host.drive_ai(&host.ai_sides(), &all, MVP_AI_BUDGET)
        .expect("the script's AI step runs");
    host.advance(100 * i).expect("the script's advance runs");
}

/// A save of `start(def(BASIC), ..)` after cycle 5 of the script, written by
/// `save_host_file`; returns the definition, the twin run through cycle 5
/// and the file.
fn saved_after_five(dir: &Path) -> (GameDefinition, Host, PathBuf) {
    let (definition, mut s) = started();
    for i in 1..=5 {
        cycle(&mut s, i);
    }
    let file = dir.join("save.bin");
    save_host_file(&file, &s, &identity_of(&definition)).expect("saves");
    (definition, s, file)
}

fn payload_of(file: &Path) -> Vec<u8> {
    load_file(file, HOST_SAVE_KIND).expect("the envelope loads")
}

/// A well-formed entity id the saved world does not hold.
fn ghost() -> EntityId {
    serde_json::from_value(json!({"index": 4095, "generation": 1}))
        .expect("a well-formed entity id")
}

/// The E4 save loaded at 500 and then attached at 500: the attached twin.
fn loaded_attached(file: &Path, identity: &SaveIdentity, definition: &GameDefinition) -> Host {
    let mut host = load_host_file(file, identity, 2, 500).expect("loads").host;
    host.attach(definition, 500, mp()).expect("attaches");
    host
}

/// A whole-metre 10 x 10 floor box for `bind_nav_mesh`.
fn floor_mesh() -> crpg_nav::NavMesh {
    let rect = NavRect {
        min_x: Fx16_16::ZERO,
        min_z: Fx16_16::ZERO,
        max_x: Fx16_16::from_int(10),
        max_z: Fx16_16::from_int(10),
    };
    bake_box(Fx16_16::ZERO, rect, &[]).expect("bakes")
}

/// A one-byte edit of `file`'s first occurrence of `from` (same length).
fn edited(mut files: Files, file: &str, from: &str, to: &str) -> Files {
    assert_eq!(from.len(), to.len());
    let key = path(file);
    let bytes = files.get_mut(&key).expect("file exists");
    let at = bytes
        .windows(from.len())
        .position(|window| window == from.as_bytes())
        .expect("text is present");
    bytes[at..at + to.len()].copy_from_slice(to.as_bytes());
    files
}

// ---------------------------------------------------------------------------
// Format.
// ---------------------------------------------------------------------------

/// E1 (E-1): the v2 bytes, hand-built, and the constants.
#[test]
fn digest_layout_matches_hand_built_bytes() {
    let id = pin_identity();
    let digest = Digest::from_bytes([0xab; 32]);
    let engine = ENGINE_VERSION.as_bytes();
    let mut expected: Vec<u8> = vec![2, 0, 0, 0];
    expected.extend((1u8..=16).collect::<Vec<u8>>());
    expected.push(13);
    expected.extend_from_slice(b"1.2.3-rc.1+b7");
    expected.push(u8::try_from(engine.len()).expect("short"));
    expected.extend_from_slice(engine);
    expected.extend_from_slice(&[0xab; 32]);
    expected.extend_from_slice(b"{}");
    assert_eq!(
        encode_host_save_digest(&id, &digest, b"{}"),
        Ok(expected.clone())
    );

    // It is the v1 encoding with byte 0 set to 2 and the digest inserted
    // before the checkpoint.
    let mut from_v1 = encode_host_save(&id, b"{}").expect("v1 encodes");
    from_v1[0] = 2;
    let at = from_v1.len() - 2;
    for (offset, byte) in [0xab_u8; 32].into_iter().enumerate() {
        from_v1.insert(at + offset, byte);
    }
    assert_eq!(from_v1, expected);

    // The offsets named by the contract: digest at `22 + cv_len + ev_len`,
    // checkpoint at `54 + cv_len + ev_len`.
    let digest_at = 22 + 13 + engine.len();
    assert_eq!(&expected[digest_at..digest_at + 32], &[0xab; 32]);
    assert_eq!(&expected[54 + 13 + engine.len()..], b"{}");

    assert_eq!(HOST_SAVE_VERSION, 1);
    assert_eq!(HOST_SAVE_DIGEST_VERSION, 2);
    assert_eq!(HOST_SAVE_DIGEST_BYTES, 32);
    assert_eq!(MAX_HOST_SAVE_HEADER_BYTES, 150);
    assert_eq!(MAX_HOST_SAVE_DIGEST_HEADER_BYTES, 182);
}

/// E2 (E-2): the reader's refusals for a v2 header.
#[test]
fn digest_header_refusals() {
    let identity = SaveIdentity {
        campaign_id: crpg_core::Ulid::from_u128(700),
        campaign_version: "1.0.0".to_owned(),
    };
    let mut valid = header(HOST_SAVE_DIGEST_VERSION, 700, b"1.0.0");
    valid.extend_from_slice(&[0x5a; 32]);

    // Every strict prefix of a valid v2 header, the digest bytes included.
    for len in 0..valid.len() {
        assert_eq!(
            decode_host_save(&valid[..len], &identity, 2, 0).unwrap_err(),
            SaveError::Malformed,
            "prefix {len}"
        );
    }
    // The header alone: the checkpoint is what is missing.
    assert_eq!(
        decode_host_save(&valid, &identity, 2, 0).unwrap_err(),
        SaveError::Checkpoint(CheckpointError::Malformed)
    );
    // Any other version wins before any layout is read.
    for version in [0, 3, u32::MAX] {
        let mut payload = header(version, 700, b"1.0.0");
        payload.extend_from_slice(&[0x5a; 32]);
        assert_eq!(
            decode_host_save(&payload, &identity, 2, 0).unwrap_err(),
            SaveError::UnsupportedVersion { version },
            "version {version}"
        );
    }
    // A v2 header's identity is checked like v1's, after the length check.
    let wrong = SaveIdentity {
        campaign_id: crpg_core::Ulid::from_u128(701),
        campaign_version: "1.0.0".to_owned(),
    };
    assert_eq!(
        decode_host_save(&valid, &wrong, 2, 0).unwrap_err(),
        SaveError::CampaignMismatch
    );
}

/// E3 (E-1): the payload cap counts the 32 digest bytes.
#[test]
fn digest_payload_cap() {
    let id = SaveIdentity {
        campaign_id: crpg_core::Ulid::from_u128(700),
        campaign_version: "1.0.0".to_owned(),
    };
    let digest = Digest::from_bytes([1; 32]);
    let header_len = HOST_SAVE_FIXED_BYTES + 5 + ENGINE_VERSION.len() + HOST_SAVE_DIGEST_BYTES;
    let fits = vec![b' '; MAX_PAYLOAD_BYTES - header_len];
    let payload = encode_host_save_digest(&id, &digest, &fits).expect("exactly at the cap");
    assert_eq!(payload.len(), MAX_PAYLOAD_BYTES);
    let mut over = fits;
    over.push(b' ');
    assert_eq!(
        encode_host_save_digest(&id, &digest, &over),
        Err(SaveError::TooLarge {
            len: MAX_PAYLOAD_BYTES + 1
        })
    );
    // The identity is checked before the cap, as for v1.
    let bad = SaveIdentity {
        campaign_version: String::new(),
        ..id
    };
    assert_eq!(
        encode_host_save_digest(&bad, &digest, b"{}"),
        Err(SaveError::InvalidIdentity)
    );
}

// ---------------------------------------------------------------------------
// Restore, attach, continue.
// ---------------------------------------------------------------------------

/// E4 (E-3, AT15): save, load, attach, unpause and continue equals running
/// uninterrupted.
#[test]
fn restore_attach_continue_equals_uninterrupted() {
    let dir = case_dir("restore_attach_continue");
    let (definition, _s, file) = saved_after_five(&dir);
    let payload = payload_of(&file);
    assert_eq!(&payload[..4], &[2, 0, 0, 0]);

    let mut twin = Host::start(&definition, 7, CFG, 0, mp()).expect("twin starts");
    for i in 1..=5 {
        cycle(&mut twin, i);
    }
    let at_five = twin.authority_hash();

    let loaded = load_host_file(&file, &identity_of(&definition), 2, 500).expect("loads");
    let mut r = loaded.host;
    assert_eq!(r.authority_hash(), at_five, "the load is the saved world");
    assert_eq!(
        r.definition_digest(),
        Some(definition.identity().digest),
        "a v2 load holds the saved digest"
    );
    assert!(!r.is_attached());
    r.attach(&definition, 600, mp()).expect("attaches");
    assert_eq!(r.authority_hash(), at_five, "attach commits no event");
    r.unpause(600).expect("unpauses once attached");

    let mut moved = false;
    for i in 6..=40 {
        cycle(&mut r, i);
        cycle(&mut twin, i);
        moved |= r.authority_hash() != at_five;
    }
    assert!(moved, "the script moves the world after the restore");
    assert_eq!(r.authority_hash(), twin.authority_hash());
}

/// E5 (E-5, AT15): a digest-bearing load refuses its operating entries until
/// attached.
#[test]
fn restore_without_attach_refuses_its_first_operation() {
    let dir = case_dir("restore_without_attach");
    let (definition, s, file) = saved_after_five(&dir);
    let actor = ent(&s, E);
    let foe = ent(&s, F);
    let destination = [Fx16_16::from_int(4), Fx16_16::ZERO, Fx16_16::from_int(4)];
    let rights = PauseRights {
        pause: true,
        unpause: true,
    };

    type Row = (
        &'static str,
        Box<dyn Fn(&mut Host) -> Result<(), HostError>>,
    );
    let rows: Vec<Row> = vec![
        (
            "bind_peer",
            Box::new(|h| {
                h.bind_peer(
                    ControlGrant { actors: Vec::new() },
                    DisclosureGrants::default(),
                    600,
                )
                .map(|_| ())
            }),
        ),
        (
            "bind_snapshot_peer",
            Box::new(|h| {
                h.bind_snapshot_peer(
                    ControlGrant { actors: Vec::new() },
                    DisclosureGrants::default(),
                    600,
                )
                .map(|_| ())
            }),
        ),
        (
            "bind_v3_peer",
            Box::new(move |h| {
                h.bind_v3_peer(
                    ControlGrant { actors: Vec::new() },
                    DisclosureGrants::default(),
                    FactGrants::default(),
                    rights,
                    600,
                )
                .map(|_| ())
            }),
        ),
        (
            "bind_v4_peer",
            Box::new(move |h| {
                h.bind_v4_peer(
                    ControlGrant { actors: Vec::new() },
                    DisclosureGrants::default(),
                    FactGrants::default(),
                    rights,
                    600,
                )
                .map(|_| ())
            }),
        ),
        (
            "host_action",
            Box::new(move |h| h.host_action(&CombatAction::EndTurn { actor }).map(|_| ())),
        ),
        (
            "host_move",
            Box::new(move |h| h.host_move(actor, destination).map(|_| ())),
        ),
        (
            "move_to",
            Box::new(move |h| h.move_to(actor, destination).map(|_| ())),
        ),
        ("halt", Box::new(move |h| h.halt(actor).map(|_| ()))),
        ("place", Box::new(move |h| h.place(actor, destination))),
        (
            "request_mode",
            Box::new(|h| h.request_mode(EncounterMode::TurnBased)),
        ),
        ("tick", Box::new(|h| h.tick())),
        ("advance", Box::new(|h| h.advance(600).map(|_| ()))),
        (
            "drive_ai",
            Box::new(move |h| {
                let sides = h.ai_sides();
                h.drive_ai(&sides, &[actor, foe], MVP_AI_BUDGET).map(|_| ())
            }),
        ),
        ("unpause", Box::new(|h| h.unpause(600))),
    ];
    assert_eq!(rows.len(), 14, "E-5 names fourteen entries");

    let identity = identity_of(&definition);
    let mut r = load_host_file(&file, &identity, 2, 500)
        .expect("loads")
        .host;
    let before = state(&r);
    for (name, call) in &rows {
        assert_eq!(call(&mut r), Err(HostError::NotAttached), "{name}");
        assert_eq!(state(&r), before, "{name} changes nothing");
    }

    // The ungated entries answer.
    assert_eq!(r.pause(500), Ok(()));
    assert_eq!(r.quest_count(), 0);
    assert_eq!(r.authority_hash(), before.authority);
    assert!(r.save_checkpoint().is_ok());

    // A refused attach keeps the gate (E6 covers the refusal itself).
    let wrong = def(&edited(
        basic(),
        "rulesets/minimal-d6.json",
        "\"0.1.0\"",
        "\"0.1.1\"",
    ));
    assert!(matches!(
        r.attach(&wrong, 600, mp()),
        Err(BootstrapError::DigestMismatch { .. })
    ));
    assert_eq!(r.tick(), Err(HostError::NotAttached));

    // The gate sits after each entry's own `Closed` check.
    let mut closed = load_host_file(&file, &identity, 3, 500)
        .expect("loads")
        .host;
    assert!(closed.shutdown().is_empty());
    for (name, call) in &rows {
        assert_eq!(call(&mut closed), Err(HostError::Closed), "{name} closed");
    }

    // After `attach` the gate is lifted.
    r.attach(&definition, 600, mp()).expect("attaches");
    assert_eq!(r.unpause(600), Ok(()));
    assert_eq!(r.tick(), Ok(()));
}

/// E-5 (Errors): the gate sits after each entry's `Closed` check and before
/// whatever the entry checks next. Each row gives the unattached, digest-bearing
/// load an argument its next check refuses, expects `NotAttached` with the host
/// unchanged, and expects the attached twin to give a different result.
#[test]
fn e5_gate_precedes_other_checks() {
    let dir = case_dir("e5_gate_precedes_other_checks");
    let (definition, s, file) = saved_after_five(&dir);
    let identity = identity_of(&definition);
    let actor = ent(&s, E);
    let foe = ent(&s, F);
    let ghost = ghost();
    let destination = [Fx16_16::from_int(4), Fx16_16::ZERO, Fx16_16::from_int(4)];
    let rights = PauseRights {
        pause: true,
        unpause: true,
    };

    assert_ne!(ghost, actor);
    assert_ne!(ghost, foe);

    type Row = (
        &'static str,
        Box<dyn Fn(&mut Host) -> Result<(), HostError>>,
        Result<(), HostError>,
    );
    let rows: Vec<Row> = vec![
        (
            "unpause",
            Box::new(|h| h.unpause(100)),
            Err(HostError::TimeRegression),
        ),
        (
            "advance",
            Box::new(|h| h.advance(100).map(|_| ())),
            Err(HostError::TimeRegression),
        ),
        ("tick", Box::new(|h| h.tick()), Ok(())),
        (
            "bind_peer",
            Box::new(|h| {
                h.bind_peer(
                    ControlGrant { actors: Vec::new() },
                    DisclosureGrants::default(),
                    100,
                )
                .map(|_| ())
            }),
            Err(HostError::TimeRegression),
        ),
        (
            "bind_snapshot_peer",
            Box::new(|h| {
                h.bind_snapshot_peer(
                    ControlGrant { actors: Vec::new() },
                    DisclosureGrants::default(),
                    100,
                )
                .map(|_| ())
            }),
            Err(HostError::TimeRegression),
        ),
        (
            "bind_v3_peer",
            Box::new(move |h| {
                h.bind_v3_peer(
                    ControlGrant { actors: Vec::new() },
                    DisclosureGrants::default(),
                    FactGrants::default(),
                    rights,
                    100,
                )
                .map(|_| ())
            }),
            Err(HostError::TimeRegression),
        ),
        (
            "bind_v4_peer",
            Box::new(move |h| {
                h.bind_v4_peer(
                    ControlGrant { actors: Vec::new() },
                    DisclosureGrants::default(),
                    FactGrants::default(),
                    rights,
                    100,
                )
                .map(|_| ())
            }),
            Err(HostError::TimeRegression),
        ),
        (
            "host_action",
            Box::new(move |h| {
                h.host_action(&CombatAction::EndTurn { actor: ghost })
                    .map(|_| ())
            }),
            Err(HostError::Combat(CombatError::AbsentActor { actor: ghost })),
        ),
        (
            "host_move",
            Box::new(move |h| h.host_move(ghost, destination).map(|_| ())),
            Err(HostError::Combat(CombatError::AbsentActor { actor: ghost })),
        ),
        (
            "move_to",
            Box::new(move |h| h.move_to(ghost, destination).map(|_| ())),
            Err(HostError::Move(MoveError::AbsentEntity { entity: ghost })),
        ),
        (
            "halt",
            Box::new(move |h| h.halt(ghost).map(|_| ())),
            Err(HostError::Move(MoveError::AbsentEntity { entity: ghost })),
        ),
        (
            "place",
            Box::new(move |h| h.place(ghost, destination)),
            Err(HostError::Move(MoveError::AbsentEntity { entity: ghost })),
        ),
        (
            "request_mode",
            Box::new(|h| h.request_mode(EncounterMode::RealTime)),
            Err(HostError::Combat(CombatError::ModeUnsupported)),
        ),
    ];

    let mut r = load_host_file(&file, &identity, 2, 500)
        .expect("loads")
        .host;
    assert!(!r.is_attached());
    assert!(r.definition_digest().is_some());
    let before = state(&r);
    for (name, call, attached_expected) in &rows {
        assert_ne!(
            attached_expected,
            &Err(HostError::NotAttached),
            "{name}: the attached twin must give a different result"
        );
        assert_eq!(call(&mut r), Err(HostError::NotAttached), "{name}");
        assert_eq!(state(&r), before, "{name} changes nothing");

        let mut twin = loaded_attached(&file, &identity, &definition);
        assert_eq!(
            &call(&mut twin),
            attached_expected,
            "{name}: the attached twin answers past the gate"
        );
    }
}

/// Errors: `HostError::NotAttached`'s Display text is the contract's.
#[test]
fn not_attached_error_text_is_pinned() {
    assert_eq!(
        HostError::NotAttached.to_string(),
        "NotAttached at host/admission"
    );
}

/// E-5 (E-5): bounds, mesh, pages and settings are ungated on the same
/// unattached, digest-bearing load and succeed.
#[test]
fn e5_ungated_entries_answer_on_a_digest_bearing_load() {
    let dir = case_dir("e5_ungated_entries");
    let (definition, _s, file) = saved_after_five(&dir);
    let identity = identity_of(&definition);
    let mut r = load_host_file(&file, &identity, 2, 500)
        .expect("loads")
        .host;
    assert!(!r.is_attached());
    assert!(r.definition_digest().is_some());

    let bounds = &definition.area_bounds()[&D];
    assert_eq!(
        r.bind_area_bounds(bounds.min, bounds.max).map(|_| ()),
        Ok(()),
        "bind_area_bounds"
    );
    assert_eq!(
        r.bind_nav_mesh(floor_mesh()).map(|_| ()),
        Ok(()),
        "bind_nav_mesh"
    );
    let interpreter = definition
        .build_interpreter(PageVocabulary::builtin())
        .expect("the definition's pages build");
    assert_eq!(
        r.bind_event_pages(interpreter, Limits::DEFAULT),
        Ok(()),
        "bind_event_pages"
    );
    assert_eq!(
        r.set_settings(HostSettings::multiplayer(), 500),
        Ok(()),
        "set_settings"
    );
    assert!(!r.is_attached());
    assert!(r.definition_digest().is_some());
}

/// E6 (E-4, AT15): an edited document is refused, an edited locale is not.
#[test]
fn edited_documents_and_locales() {
    let dir = case_dir("edited_documents_and_locales");
    let (definition, _s, file) = saved_after_five(&dir);
    let identity = identity_of(&definition);
    let saved = definition.identity().digest;
    let bytes_before = fs::read(&file).expect("save file reads");

    let edited_ruleset = def(&edited(
        basic(),
        "rulesets/minimal-d6.json",
        "\"0.1.0\"",
        "\"0.1.1\"",
    ));
    let changed = edited_ruleset.identity().digest;
    assert_ne!(changed, saved, "one authored byte changes the digest");

    let mut r = load_host_file(&file, &identity, 2, 500)
        .expect("loads")
        .host;
    let before = state(&r);
    assert_eq!(
        r.attach(&edited_ruleset, 600, mp()),
        Err(BootstrapError::DigestMismatch {
            saved,
            definition: changed
        })
    );
    assert_eq!(state(&r), before, "a refused attach changes nothing");
    assert_eq!(r.definition_digest(), Some(saved));
    assert_eq!(
        fs::read(&file).expect("save file reads"),
        bytes_before,
        "the file is untouched"
    );

    // A locale-only edit keeps the digest, so it attaches.
    let locale = def(&edited(basic(), "locale/en.json", "\"Hero\"", "\"Heru\""));
    assert_eq!(locale.identity().digest, saved);
    r.attach(&locale, 600, mp())
        .expect("a locale edit attaches");
    assert!(r.is_attached());
}

/// The digest check sits between B-1 steps 3 and 5 (E-4): the time check
/// outranks it, and it outranks the settings check.
#[test]
fn digest_check_sits_after_time_and_before_settings() {
    let dir = case_dir("digest_check_order");
    let (definition, _s, file) = saved_after_five(&dir);
    let identity = identity_of(&definition);
    let saved = definition.identity().digest;
    let edited_ruleset = def(&edited(
        basic(),
        "rulesets/minimal-d6.json",
        "\"0.1.0\"",
        "\"0.1.1\"",
    ));
    let changed = edited_ruleset.identity().digest;
    let zero_timer = Bootstrap {
        settings: HostSettings {
            turn_timer_ms: Some(0),
            ..HostSettings::multiplayer()
        },
        handlers: Vec::new(),
    };

    let mut r = load_host_file(&file, &identity, 2, 500)
        .expect("loads")
        .host;
    // Step 3 first: a time before the last accepted one.
    assert_eq!(
        r.attach(&edited_ruleset, 100, mp()),
        Err(BootstrapError::Host(HostError::TimeRegression))
    );
    // Step 4 before step 5.
    assert_eq!(
        r.attach(&edited_ruleset, 600, zero_timer.clone()),
        Err(BootstrapError::DigestMismatch {
            saved,
            definition: changed
        })
    );
    // With the right definition, step 5 answers.
    assert_eq!(
        r.attach(&definition, 600, zero_timer),
        Err(BootstrapError::Host(HostError::InvalidSettings))
    );
}

/// E7 (E-4, AT15): a digest-free save loads ungated, attaches, and is stamped.
#[test]
fn digest_free_save_is_stamped() {
    let dir = case_dir("digest_free_save_is_stamped");
    let (definition, s) = started();
    let identity = identity_of(&definition);
    let digest = definition.identity().digest;

    let legacy = dir.join("legacy.bin");
    let v1 = encode_host_save(&identity, &s.save_checkpoint().expect("saves")).expect("encodes");
    assert_eq!(&v1[..4], &[1, 0, 0, 0]);
    save_file(&legacy, HOST_SAVE_KIND, &v1).expect("writes");

    let mut r = load_host_file(&legacy, &identity, 2, 0)
        .expect("a v1 save loads")
        .host;
    assert_eq!(r.definition_digest(), None);
    assert_eq!(r.tick(), Ok(()), "a v1 load is never gated");
    r.attach(&definition, 0, mp()).expect("attaches");
    assert_eq!(r.definition_digest(), Some(digest));

    let stamped = dir.join("stamped.bin");
    save_host_file(&stamped, &r, &identity).expect("saves");
    let payload = payload_of(&stamped);
    assert_eq!(&payload[..4], &[2, 0, 0, 0]);
    let digest_at = HOST_SAVE_FIXED_BYTES + identity.campaign_version.len() + ENGINE_VERSION.len();
    assert_eq!(&payload[digest_at..digest_at + 32], digest.as_bytes());

    let again = load_host_file(&stamped, &identity, 3, 0)
        .expect("reloads")
        .host;
    assert_eq!(again.definition_digest(), Some(digest));
    assert!(!again.is_attached());
}

/// E8 (E-3): a host with no digest writes today's v1 bytes.
#[test]
fn unattached_hosts_still_write_v1() {
    let dir = case_dir("unattached_hosts_still_write_v1");
    let host = Host::new(7, CFG, 0).expect("host");
    let identity = SaveIdentity {
        campaign_id: crpg_core::Ulid::from_u128(700),
        campaign_version: "1.0.0".to_owned(),
    };
    let file = dir.join("new.bin");
    save_host_file(&file, &host, &identity).expect("saves");
    let expected =
        encode_host_save(&identity, &host.save_checkpoint().expect("saves")).expect("encodes");
    assert_eq!(payload_of(&file), expected);
    assert_eq!(&expected[..4], &[1, 0, 0, 0]);
    assert_eq!(host.definition_digest(), None);

    // Such a host is never gated, and a v1 payload through `decode_host_save`
    // holds no digest.
    let mut loaded = decode_host_save(&expected, &identity, 2, 0)
        .expect("decodes")
        .host;
    assert_eq!(loaded.definition_digest(), None);
    assert_eq!(loaded.tick(), Ok(()));
    let mut fresh = Host::new(7, CFG, 0).expect("host");
    assert_eq!(fresh.tick(), Ok(()));
}

/// Any 32 bytes are a digest (E-2): an all-zero one loads and is held.
#[test]
fn any_digest_bytes_load() {
    let (_definition, host) = started();
    let identity = SaveIdentity {
        campaign_id: crpg_core::Ulid::from_u128(700),
        campaign_version: "1.0.0".to_owned(),
    };
    let checkpoint = host.save_checkpoint().expect("saves");
    for bytes in [[0u8; 32], [0xff; 32]] {
        let payload = encode_host_save_digest(&identity, &Digest::from_bytes(bytes), &checkpoint)
            .expect("encodes");
        let loaded = decode_host_save(&payload, &identity, 2, 0).expect("decodes");
        assert_eq!(
            loaded.host.definition_digest(),
            Some(Digest::from_bytes(bytes))
        );
        assert_eq!(loaded.host.authority_hash(), host.authority_hash());
    }
}

/// E9 (AT24): the embedding's single-player settings survive a restore only
/// through `attach`.
#[test]
fn single_player_settings_survive_restore() {
    let dir = case_dir("single_player_settings_survive_restore");
    let definition = def(&basic());
    let identity = identity_of(&definition);
    let host = Host::start(&definition, 7, CFG, 0, sp()).expect("starts");
    assert_eq!(host.settings(), HostSettings::single_player());
    let file = dir.join("sp.bin");
    save_host_file(&file, &host, &identity).expect("saves");

    let mut loaded = load_host_file(&file, &identity, 2, 0).expect("loads").host;
    assert_eq!(loaded.settings(), HostSettings::multiplayer());
    loaded.attach(&definition, 0, sp()).expect("attaches");
    assert_eq!(loaded.settings(), HostSettings::single_player());
}
