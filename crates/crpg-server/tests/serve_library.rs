//! T196f: `serve` in the library and `load_definition` (F1–F4).

#[path = "support/definition.rs"]
mod definition;

#[path = "support/quic_host_rig.rs"]
mod rig;

use std::fs;
use std::path::{Path, PathBuf};

use crpg_game::{CompileError, DiagnosticCode, Severity};
use crpg_persist::{WalkError, WalkLimit};
use crpg_server::save::{save_host_file, SaveIdentity};
use crpg_server::serve::{load_definition, serve, LoadDefinitionError, Log};
use serde_json::{json, Value};

/// `CARGO_TARGET_TMPDIR/crpg-server/serve_library/<slug>`, emptied first.
fn case_dir(slug: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("crpg-server")
        .join("serve_library")
        .join(slug);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("creates the case directory");
    dir
}

/// The repository root's path to a shipped campaign.
fn shipped(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(relative)
}

/// Copies every file under `src` to `dst` (`std` only).
fn copy_dir(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).expect("copy destination creates");
    let mut entries: Vec<PathBuf> = fs::read_dir(src)
        .expect("copy source lists")
        .map(|entry| entry.expect("copy entry").path())
        .collect();
    entries.sort();
    for entry in entries {
        let target = dst.join(entry.file_name().expect("file name"));
        if entry.is_dir() {
            copy_dir(&entry, &target);
        } else {
            fs::copy(&entry, &target).expect("copy file");
        }
    }
}

/// A temp copy of `campaigns/fixtures/combat_basic` at `slug`.
fn basic_copy(slug: &str) -> PathBuf {
    let dir = case_dir(slug);
    copy_dir(&shipped("campaigns/fixtures/combat_basic"), &dir);
    dir
}

/// Writes `value` as pretty JSON at `relative` under `dir`, creating parents.
fn write_json(dir: &Path, relative: &str, value: &Value) {
    let path = dir.join(relative);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("creates the parent directory");
    }
    fs::write(
        path,
        serde_json::to_vec_pretty(value).expect("json serializes"),
    )
    .expect("writes the JSON file");
}

/// A `crpg.triggers/1` page on the entry area `D` with one node.
fn triggers_page(entry: Value, body: Value) -> Value {
    triggers_page_with_locals(entry, body, json!([]))
}

/// The page with graph-local declarations.
fn triggers_page_with_locals(entry: Value, body: Value, locals: Value) -> Value {
    json!({
        "area": "0000000000000000000000000D",
        "graphs": [{
            "edges": [],
            "entry": entry,
            "id": "0000000000000000000000P000",
            "locals": locals,
            "name": "fixture.start",
            "nodes": [{
                "body": body,
                "id": "0000000000000000000000P001"
            }],
            "slug": "page",
            "start": "0000000000000000000000P001"
        }],
        "schema": "crpg.triggers/1"
    })
}

/// F1 (F-1): each shipped campaign compiles through `load_definition` and
/// carries the digest `def(files(p))` gives.
#[test]
fn load_definition_compiles_the_shipped_campaigns() {
    for relative in [
        "campaigns/fixtures/combat_basic",
        "campaigns/fixtures/combat_srd",
        "campaigns/demo/adventure",
        "campaigns/demo/walk",
    ] {
        let loaded = load_definition(&shipped(relative))
            .unwrap_or_else(|error| panic!("{relative}: {error}"));
        let expected = definition::def(&definition::files(relative));
        assert_eq!(
            loaded.identity().digest,
            expected.identity().digest,
            "{relative}"
        );
    }
}

/// F2 (F-1, AT12c): each one-defect copy of BASIC is `Compile(Invalid)` with
/// the compile code at `crpgc validate`'s pointer.
#[test]
fn load_definition_reports_compile_codes() {
    let death_any = json!({"kind": "death", "subject": {"kind": "any"}});
    let wait = json!({"kind": "wait", "ticks": 1});
    let cases: Vec<(&str, PathBuf, DiagnosticCode, &str)> = vec![
        {
            let dir = basic_copy("f2-unsupported-trigger");
            write_json(
                &dir,
                "areas/start/triggers.json",
                &triggers_page(json!({"kind": "area_enter"}), wait.clone()),
            );
            (
                "unsupported_trigger",
                dir,
                DiagnosticCode::UnsupportedTrigger,
                "/graphs/0/entry/kind",
            )
        },
        {
            let dir = basic_copy("f2-unsupported-node");
            write_json(
                &dir,
                "areas/start/triggers.json",
                &triggers_page(death_any.clone(), json!({"kind": "condition", "expr": "x"})),
            );
            (
                "unsupported_node",
                dir,
                DiagnosticCode::UnsupportedNode,
                "/graphs/0/nodes/0/body/kind",
            )
        },
        {
            let dir = basic_copy("f2-unknown-action");
            write_json(
                &dir,
                "areas/start/triggers.json",
                &triggers_page(
                    death_any.clone(),
                    json!({
                        "kind": "action",
                        "call": {"action_id": "explode", "args": {}}
                    }),
                ),
            );
            (
                "unknown_action",
                dir,
                DiagnosticCode::UnknownAction,
                "/graphs/0/nodes/0/body/call/action_id",
            )
        },
        {
            let dir = basic_copy("f2-missing-subject");
            write_json(
                &dir,
                "areas/start/triggers.json",
                &triggers_page(json!({"kind": "death"}), wait.clone()),
            );
            (
                "missing_subject",
                dir,
                DiagnosticCode::MissingSubject,
                "/graphs/0/entry/subject",
            )
        },
        {
            let dir = basic_copy("f2-mixed-area-encounter");
            write_json(
                &dir,
                "areas/other/area.json",
                &json!({
                    "ambience": null,
                    "bounds": {"max": [65536, 65536, 65536], "min": [0, 0, 0]},
                    "id": "00000000000000000000000050",
                    "name": "fixture.start",
                    "neighbours": [],
                    "schema": "crpg.area/1",
                    "slug": "other"
                }),
            );
            write_json(
                &dir,
                "areas/other/placements.json",
                &json!({
                    "area": "00000000000000000000000050",
                    "placements": [{
                        "id": "00000000000000000000000051",
                        "name": "fixture.goblin-spawn",
                        "overrides": {},
                        "prefab": "0000000000000000000000000H",
                        "slug": "other-goblin",
                        "transform": {
                            "position": [0, 0, 0],
                            "rotation": [0, 0, 0],
                            "scale": [65536, 65536, 65536]
                        }
                    }],
                    "schema": "crpg.placements/1"
                }),
            );
            write_json(
                &dir,
                "encounters/first-blood.json",
                &json!({
                    "id": "0000000000000000000000000N",
                    "name": "fixture.first-blood",
                    "participants": [
                        {"initiative": 10, "placement": "0000000000000000000000000E"},
                        {"initiative": 9, "placement": "00000000000000000000000051"}
                    ],
                    "ruleset": "0000000000000000000000000J",
                    "schema": "crpg.encounter/1",
                    "slug": "first-blood"
                }),
            );
            (
                "mixed_area_encounter",
                dir,
                DiagnosticCode::MixedAreaEncounter,
                "/participants/1/placement",
            )
        },
        {
            let dir = basic_copy("f2-engine-namespace-unknown");
            write_json(
                &dir,
                "areas/start/triggers.json",
                &triggers_page(
                    death_any.clone(),
                    json!({
                        "kind": "action",
                        "call": {"action_id": "combat.no_such_operation", "args": {}}
                    }),
                ),
            );
            (
                "unknown_action stage 4",
                dir,
                DiagnosticCode::UnknownAction,
                "/graphs/0/nodes/0/body/call/action_id",
            )
        },
        {
            let dir = basic_copy("f2-graph-variable");
            write_json(
                &dir,
                "actions/mygame.json",
                &json!({
                    "schema": "crpg.actions/1",
                    "namespace": "mygame",
                    "actions": [{
                        "action_id": "mygame.say",
                        "parameters": [{
                            "name": "text",
                            "value_type": "text",
                            "required": true
                        }]
                    }],
                    "checks": [],
                    "operations": [],
                    "triggers": []
                }),
            );
            write_json(
                &dir,
                "areas/start/triggers.json",
                &triggers_page_with_locals(
                    death_any,
                    json!({
                        "kind": "action",
                        "call": {
                            "action_id": "mygame.say",
                            "args": {
                                "text": {"type": "text", "value": "fixture.local"}
                            }
                        }
                    }),
                    json!([{
                        "default": {"type": "text", "value": ""},
                        "name": "fixture.local",
                        "scope": "graph",
                        "value_type": "text"
                    }]),
                ),
            );
            (
                "unsupported_variable_scope",
                dir,
                DiagnosticCode::UnsupportedVariableScope,
                "/graphs/0/nodes/0/body/call/args/text",
            )
        },
    ];
    for (name, dir, expected_code, expected_pointer) in cases {
        let Err(LoadDefinitionError::Compile(CompileError::Invalid(findings))) =
            load_definition(&dir)
        else {
            panic!("{name}: expected Compile(Invalid)");
        };
        let errors: Vec<_> = findings
            .iter()
            .filter(|finding| finding.severity == Severity::Error)
            .collect();
        assert_eq!(errors.len(), 1, "{name}: {findings:?}");
        assert_eq!(errors[0].code, expected_code, "{name}");
        assert_eq!(errors[0].pointer, expected_pointer, "{name}");
    }
}

/// F3 (F-1): a document one byte over the file limit is a walk `FileBytes`
/// limit failure.
#[test]
fn load_definition_walk_limits() {
    let dir = case_dir("f3-walk-limit");
    let path = dir.join("rulesets").join("huge.json");
    fs::create_dir_all(path.parent().expect("parent")).expect("creates rulesets");
    let bytes = vec![b' '; 16_777_216 + 1];
    fs::write(&path, bytes).expect("writes the oversized document");
    let result = load_definition(&dir);
    match result {
        Err(LoadDefinitionError::Walk(WalkError::Limit {
            limit: WalkLimit::FileBytes,
            ..
        })) => {}
        other => panic!("expected Walk(Limit FileBytes), got {other:?}"),
    }
}

/// Writes the T040b fixture config's files under `dir` and returns the
/// config path.
fn t040b_fixture(slug: &str) -> (PathBuf, PathBuf) {
    let dir = case_dir(slug);
    fs::write(dir.join("server.cert.der"), rig::SERVER_A_CERT).expect("cert");
    fs::write(dir.join("server.key.pk8.der"), rig::SERVER_A_KEY).expect("key");
    fs::write(dir.join("world.save.incarnation"), "7\n").expect("sidecar");
    let identity = SaveIdentity {
        campaign_id: definition::u(1),
        campaign_version: "1.0.0".to_owned(),
    };
    save_host_file(&dir.join("world.save"), &rig::new_host(rig::V2), &identity)
        .expect("saves the fixture host");
    let entity = |index: u32| json!({"index": index, "generation": 1});
    let flags = |e: Value| {
        json!({
            "entity": e, "present": true, "health": true, "spawn": true, "despawn": true,
            "died": true, "action_actor": true, "action_target": true,
            "action_outcome": true, "action_damage": true, "turn_start": true
        })
    };
    let invitation = json!({
        "credential": "11".repeat(32),
        "control": [entity(0), entity(1), entity(2)],
        "grants": {
            "entities": [flags(entity(0)), flags(entity(1)), flags(entity(2))],
            "abilities": [rig::strike(), rig::smite(), rig::whiff()],
            "encounters": [rig::encounter()],
            "turn_round": true,
            "encounter_end": true,
            "turn_state": true
        }
    });
    write_json(&dir, "invitations.json", &json!([invitation]));
    let config = json!({
        "listen": "127.0.0.1:0",
        "certificate": "server.cert.der",
        "private_key": "server.key.pk8.der",
        "invitations": "invitations.json",
        "save": "world.save",
        "campaign_id": definition::u(1),
        "campaign_version": "1.0.0"
    });
    write_json(&dir, "config.json", &config);
    let config_path = dir.join("config.json");
    (dir, config_path)
}

/// F4 (F-2): `serve` is callable from the library; its start line matches
/// today's template and its handle stops and joins.
#[test]
fn serve_is_callable_from_the_library() {
    let (dir, config) = t040b_fixture("f4-serve");
    let log = Log::new();
    let started = match serve(&config, false, &log) {
        Ok(started) => started,
        Err(failure) => panic!("serve failed: {}: {}", failure.stage, failure.detail),
    };
    assert_eq!(started.save, dir.join("world.save"));
    assert_eq!(started.identity.campaign_id, definition::u(1));
    assert_eq!(started.identity.campaign_version, "1.0.0");
    let rest = started
        .start_line
        .strip_prefix("crpg-server: start listen=127.0.0.1:")
        .unwrap_or_else(|| panic!("unexpected start line {:?}", started.start_line));
    let port: u16 = rest
        .split(' ')
        .next()
        .and_then(|text| text.parse().ok())
        .unwrap_or_else(|| panic!("no port in {:?}", started.start_line));
    let expected = format!(
        "crpg-server: start listen=127.0.0.1:{port} incarnation=8 pin={} nav=none ai=off pages=unbound invitations=1",
        rig::SERVER_A_PIN_HEX
    );
    assert_eq!(started.start_line, expected);
    let exit = started.handle.join().expect("the handle joins");
    assert!(exit.error.is_none(), "the loop ended cleanly");
}
