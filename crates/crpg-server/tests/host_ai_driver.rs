//! T196d contract tests: the one AI driver, `Host::{ai_actors, ai_sides}` and
//! the attachment's seated set (tasks/T196.md D1–D7).

#[path = "support/definition.rs"]
mod definition;
#[path = "support/quic_host_rig.rs"]
mod rig;

use crpg_game::SourcePath;
use crpg_net_quic::{QuicServer, ServerConfig, ServerLimits};
use crpg_server::host::{Bootstrap, Host, HostError, HostSettings, MVP_AI_BUDGET};
use crpg_server::quic::QuicHost;
use crpg_server::run::{AiDriver, HostLoop, LocalHost, QuicHosting, AI_STEP_DELAY_MS};
use crpg_sim::EncounterMode;
use definition::{adventure, basic, def, ent, mp, walk, with, Files, CFG, E, F, Q, S, T};
use rig::{identity, loopback};
use serde_json::{json, Value};

fn path(text: &str) -> SourcePath {
    text.parse().expect("campaign source path")
}

fn campaign_json(files: &Files) -> Value {
    serde_json::from_slice(&files[&path("campaign.json")]).expect("campaign is JSON")
}

fn file_json(files: &Files, key: &str) -> Value {
    serde_json::from_slice(&files[&path(key)]).expect("document is JSON")
}

fn with_players(mut files: Files, players: Value) -> Files {
    let mut campaign = campaign_json(&files);
    campaign["players"] = players;
    with(&mut files, "campaign.json", campaign);
    files
}

fn real_time_bootstrap() -> Bootstrap {
    Bootstrap {
        settings: HostSettings {
            initial_mode: EncounterMode::RealTime,
            ..HostSettings::multiplayer()
        },
        handlers: Vec::new(),
    }
}

fn bind_dual() -> QuicServer {
    QuicServer::bind_dual(ServerConfig {
        bind: loopback(),
        identity: identity(),
        limits: ServerLimits::v1(),
    })
    .expect("binds a dual loopback server")
}

/// D1 (D-2): the pacer arms, waits one delay, fires once, and re-arms.
#[test]
fn pacer_arms_then_fires_once() {
    let definition = def(&basic());
    let mut host = Host::start(&definition, 7, CFG, 0, mp()).expect("starts");
    let f = ent(&host, F);
    assert_eq!(host.awaiting_orders(), vec![f]);

    let mut driver = AiDriver::new();
    assert_eq!(AI_STEP_DELAY_MS, 600);
    let start_hash = host.authority_hash();
    driver.step(&mut host, 0).expect("arms");
    assert_ne!(driver, AiDriver::new(), "the driver is armed");
    assert_eq!(host.authority_hash(), start_hash);
    driver.step(&mut host, 599).expect("waits");
    assert_eq!(host.authority_hash(), start_hash);

    let mut twin = Host::start(&definition, 7, CFG, 0, mp()).expect("starts");
    let sides = twin.ai_sides();
    let actors = twin.ai_actors();
    twin.drive_ai(&sides, &actors, MVP_AI_BUDGET)
        .expect("drives once");
    driver.step(&mut host, 600).expect("fires");
    assert_eq!(host.authority_hash(), twin.authority_hash());

    let after = host.authority_hash();
    driver.step(&mut host, 600).expect("waits again");
    assert_eq!(host.authority_hash(), after);
}

/// D2 (D-2): when the head is seated the driver disarms and never acts.
#[test]
fn not_the_ai_turn_disarms() {
    let mut files = basic();
    let mut encounter = file_json(&files, "encounters/first-blood.json");
    for participant in encounter["participants"]
        .as_array_mut()
        .expect("participants list")
    {
        let placement = participant["placement"].as_str().expect("placement");
        if placement == E.to_string() {
            participant["initiative"] = json!(9);
        } else if placement == F.to_string() {
            participant["initiative"] = json!(10);
        }
    }
    with(&mut files, "encounters/first-blood.json", encounter);
    let seated_def = def(&files);
    let mut seated = Host::start(&seated_def, 7, CFG, 0, mp()).expect("starts");
    assert_eq!(seated.awaiting_orders(), vec![ent(&seated, E)]);

    let basic_def = def(&basic());
    let mut d1_host = Host::start(&basic_def, 7, CFG, 0, mp()).expect("starts");
    let mut driver = AiDriver::new();
    driver.step(&mut d1_host, 0).expect("arms on D1's host");

    let hash = seated.authority_hash();
    for now in [0, 600, 1200] {
        driver.step(&mut seated, now).expect("steps");
        assert_eq!(seated.authority_hash(), hash);
        if now == 0 {
            assert_eq!(driver, AiDriver::new());
        }
    }
    assert_eq!(driver, AiDriver::new());
}

/// D3 (D-1): the AI controls the combatants no seat names.
#[test]
fn actors_are_the_unseated() {
    let definition = def(&adventure());
    let host = Host::start(&definition, 7, CFG, 0, mp()).expect("starts");
    assert_eq!(host.ai_actors(), vec![ent(&host, F)]);

    let files = with_players(
        adventure(),
        json!([{"slot": "a", "controls": [E.to_string()]}]),
    );
    let split = def(&files);
    let host = Host::start(&split, 7, CFG, 0, mp()).expect("starts");
    assert_eq!(host.ai_actors(), vec![ent(&host, Q), ent(&host, F)]);

    let unattached = Host::new(7, CFG, 0).expect("new");
    assert_eq!(unattached.ai_actors(), Vec::<crpg_core::EntityId>::new());
}

/// D4 (D-1, Reading 6): sides come from the encounter's relation table.
#[test]
fn sides_come_from_relations() {
    let mut files = adventure();
    let mut heroes = file_json(&files, "factions/heroes.json");
    heroes["relations"] = json!([{"faction": T.to_string(), "disposition": 50}]);
    with(&mut files, "factions/heroes.json", heroes);
    let mut goblins = file_json(&files, "factions/goblins.json");
    goblins["relations"] = json!([{"faction": S.to_string(), "disposition": 50}]);
    with(&mut files, "factions/goblins.json", goblins);

    let friendly = def(&files);
    let host = Host::start(&friendly, 7, CFG, 0, mp()).expect("starts");
    let f = ent(&host, F);
    let e = ent(&host, E);
    assert!(!host.ai_sides().hostile(f, e));

    let plain = def(&adventure());
    let host = Host::start(&plain, 7, CFG, 0, mp()).expect("starts");
    assert!(host.ai_sides().hostile(ent(&host, F), ent(&host, E)));
}

/// D5 (D-2): a closed host is refused first, with the driver unchanged.
#[test]
fn closed_first() {
    let definition = def(&basic());
    let mut host = Host::start(&definition, 7, CFG, 0, mp()).expect("starts");
    let mut driver = AiDriver::new();
    driver.step(&mut host, 0).expect("arms");
    let armed = driver.clone();
    let hash = host.authority_hash();
    host.shutdown();
    assert_eq!(driver.step(&mut host, 600), Err(HostError::Closed));
    assert_eq!(host.authority_hash(), hash);
    assert_eq!(driver, armed);
}

/// One hosting's hash and capture cursor after a step.
fn local_state(host_loop: &HostLoop<LocalHost>) -> ([u8; 32], u64) {
    let host = host_loop.hosting().host();
    (host.authority_hash(), host.last_capture())
}

fn dedicated_state(host_loop: &HostLoop<QuicHosting>) -> ([u8; 32], u64) {
    let host = host_loop.hosting().quic().host();
    (host.authority_hash(), host.last_capture())
}

/// A real-time WALK host just after a round refresh: F's recovery key is
/// still in the future, its action pool is full again, and it has no order.
fn walk_after_round_refresh() -> Host {
    let definition = def(&walk());
    let mut host = Host::start(&definition, 7, CFG, 0, real_time_bootstrap()).expect("starts");
    let actors = host.ai_actors();
    let sides = host.ai_sides();
    host.drive_ai(&sides, &actors, MVP_AI_BUDGET)
        .expect("stores F's order");
    for now in 1..=100u64 {
        host.advance(now).expect("advances");
    }
    host
}

/// D-2: the not-turn arm disarms and never drives, even when `drive_ai` would
/// change the hash on that state.
#[test]
fn not_the_ai_turn_never_drives() {
    let host = walk_after_round_refresh();
    let actors = host.ai_actors();
    assert_eq!(actors, vec![ent(&host, F)]);
    assert!(!host.ai_due(&actors), "not the AI's turn");

    let mut twin = walk_after_round_refresh();
    let before = twin.authority_hash();
    let twin_actors = twin.ai_actors();
    let sides = twin.ai_sides();
    twin.drive_ai(&sides, &twin_actors, MVP_AI_BUDGET)
        .expect("drives");
    assert_ne!(twin.authority_hash(), before, "drive_ai would change it");

    let definition = def(&basic());
    let mut arm_host = Host::start(&definition, 7, CFG, 0, mp()).expect("starts");
    let mut driver = AiDriver::new();
    driver.step(&mut arm_host, 0).expect("arms");

    let mut host = host;
    let hash = host.authority_hash();
    for now in [600, 1200] {
        driver.step(&mut host, now).expect("steps");
        assert_eq!(host.authority_hash(), hash, "no act at {now}");
    }
    assert_eq!(driver, AiDriver::new());
}

/// D-1: `seated` is the union of every slot's controls.
#[test]
fn seated_is_the_union_of_every_slot() {
    let files = with_players(
        adventure(),
        json!([
            {"slot": "a", "controls": [E.to_string()]},
            {"slot": "b", "controls": [Q.to_string()]},
        ]),
    );
    let definition = def(&files);
    let host = Host::start(&definition, 7, CFG, 0, mp()).expect("starts");
    let e = ent(&host, E);
    let q = ent(&host, Q);
    let f = ent(&host, F);
    let actors = host.ai_actors();
    assert_eq!(actors, vec![f]);
    assert!(!actors.contains(&e));
    assert!(!actors.contains(&q));
}

/// D-2: arming saturates at `u64::MAX` and fires at the saturated deadline.
#[test]
fn arming_saturates_at_u64_max() {
    let definition = def(&basic());
    let mut host = Host::start(&definition, 7, CFG, 0, mp()).expect("starts");
    let hash = host.authority_hash();
    let mut driver = AiDriver::new();
    driver.step(&mut host, u64::MAX - 10).expect("arms");
    assert_eq!(host.authority_hash(), hash);
    driver.step(&mut host, u64::MAX - 1).expect("waits");
    assert_eq!(host.authority_hash(), hash);

    let mut twin = Host::start(&definition, 7, CFG, 0, mp()).expect("starts");
    let sides = twin.ai_sides();
    let actors = twin.ai_actors();
    twin.drive_ai(&sides, &actors, MVP_AI_BUDGET)
        .expect("drives once");
    driver.step(&mut host, u64::MAX).expect("fires");
    assert_eq!(host.authority_hash(), twin.authority_hash());
}

/// D6 (D-3, D-4, AT24): both hostings pace one real-time turn alike.
#[test]
fn both_hostings_pace_one_real_time_turn_alike() {
    let definition = def(&walk());
    let local_host = Host::start(&definition, 7, CFG, 0, real_time_bootstrap()).expect("starts");
    let quic_host = Host::start(&definition, 7, CFG, 0, real_time_bootstrap()).expect("starts");

    let mut local = LocalHost::new(local_host);
    local.set_ai(Some(AiDriver::new().into_hook()));
    let mut embedded = HostLoop::new(local, 0);

    let quic = QuicHost::start(quic_host, bind_dual(), 0).expect("starts over loopback");
    let mut dedicated_hosting = QuicHosting::new(quic);
    dedicated_hosting.set_ai(Some(AiDriver::new().into_quic_hook()));
    let mut dedicated = HostLoop::new(dedicated_hosting, 0);

    // No-AI controls isolate the captures the driver caused.
    let control_host = Host::start(&definition, 7, CFG, 0, real_time_bootstrap()).expect("starts");
    let mut control_local = HostLoop::new(LocalHost::new(control_host), 0);
    let control_quic_host =
        Host::start(&definition, 7, CFG, 0, real_time_bootstrap()).expect("starts");
    let control_quic =
        QuicHost::start(control_quic_host, bind_dual(), 0).expect("starts over loopback");
    let mut control_dedicated = HostLoop::new(QuicHosting::new(control_quic), 0);

    let mut first_ai_capture_embedded: Option<u64> = None;
    let mut first_ai_capture_dedicated: Option<u64> = None;
    for step in 0..=40u64 {
        let now = step * 50;
        embedded.step(now).expect("E steps");
        dedicated.step(now).expect("D steps");
        control_local.step(now).expect("control E steps");
        control_dedicated.step(now).expect("control D steps");

        let (hash_e, captures_e) = local_state(&embedded);
        let (hash_d, captures_d) = dedicated_state(&dedicated);
        let (_, control_captures_e) = local_state(&control_local);
        let (_, control_captures_d) = dedicated_state(&control_dedicated);
        assert_eq!(hash_e, hash_d, "hashes agree at {now}");

        if first_ai_capture_embedded.is_none() && captures_e != control_captures_e {
            first_ai_capture_embedded = Some(now);
        }
        if first_ai_capture_dedicated.is_none() && captures_d != control_captures_d {
            first_ai_capture_dedicated = Some(now);
        }
    }
    assert!(
        first_ai_capture_embedded.is_some(),
        "the AI caused a capture"
    );
    assert_eq!(first_ai_capture_embedded, first_ai_capture_dedicated);
}

/// D7 (control): a different pacer delay diverges.
#[test]
fn a_different_delay_diverges() {
    let definition = def(&walk());
    let local_host = Host::start(&definition, 7, CFG, 0, real_time_bootstrap()).expect("starts");
    let quic_host = Host::start(&definition, 7, CFG, 0, real_time_bootstrap()).expect("starts");

    let mut local = LocalHost::new(local_host);
    local.set_ai(Some(AiDriver::new().into_hook()));
    let mut embedded = HostLoop::new(local, 0);

    let quic = QuicHost::start(quic_host, bind_dual(), 0).expect("starts over loopback");
    let mut dedicated_hosting = QuicHosting::new(quic);
    dedicated_hosting.set_ai(Some(AiDriver::with_delay(300).into_quic_hook()));
    let mut dedicated = HostLoop::new(dedicated_hosting, 0);

    let mut diverged = false;
    for step in 0..=40u64 {
        let now = step * 50;
        embedded.step(now).expect("E steps");
        dedicated.step(now).expect("D steps");
        let (hash_e, _) = local_state(&embedded);
        let (hash_d, _) = dedicated_state(&dedicated);
        if hash_e != hash_d {
            diverged = true;
        }
    }
    assert!(diverged, "some step's hashes differ");
}
