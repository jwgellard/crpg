//! T168b acceptance suite (`tasks/T168.md`, tests H1–H9, H11–H13): event
//! pages run in the host, public API only.
//!
//! Oracles are independent of the host: an unbound twin loaded from the same
//! fixture and driven with the same calls, a test-owned mirror `HistoryWorld`,
//! and hand-written expected envelopes and page reports. The fixture is
//! `tests/fixtures/three_combatants.json` as saved-game JSON: `A = e(0)`,
//! `B = e(1)`, `C = e(2)` stand at placements `u(631)`, `u(632)`, `u(633)`;
//! `smite = u(604)` always kills. `Q = u(70)` enters at `S = u(71)` and moves
//! to `D = u(72)`.
//!
//! Pages and quests are built from JSON by inference (Reading 12): no test
//! here names a `crpg_data` type, and the crate keeps no `crpg-data` edge.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crpg_core::{EntityId, Ulid};
use crpg_net::codec_v3;
use crpg_net::protocol::{NetId, ReceiptStatus, LANE_COMBAT};
use crpg_net::protocol_transfer::{TransferId, TransferUp};
use crpg_net::protocol_v3::{IntentBody, IntentFrame, PauseRights};
use crpg_net::transfer_v3;
use crpg_script::{
    AdvanceReport, Fault, Interpreter, Limits, PageVocabulary, PlacementFacts, ScriptEvent,
    SliceCause, SliceOutcome, SliceReport, SubjectIndex,
};
use crpg_server::capture::{CaptureEntry, HostOp, HostRecord, MAX_CAPTURE_PAGE};
use crpg_server::checkpoint::load_checkpoint;
use crpg_server::host::{
    AdmissionResult, ControlGrant, DisclosureGrants, EntityDisclosure, FactGrants, Host,
    HostConfig, HostError, HostSettings, IngestDisposition, PageRun, PageTrigger, PeerHandle,
    ProtocolSelection, TransferDisposition, MAX_PAGE_RUNS,
};
use crpg_server::save::{load_host_file, save_host_file, SaveIdentity};
use crpg_sim::{CombatAction, HistoryEvent, HistoryWorld};
use serde_json::{json, Value};

// ---------------------------------------------------------------------------
// Identities and fixtures.
// ---------------------------------------------------------------------------

const Q: u128 = 70;
const S: u128 = 71;
const D: u128 = 72;

fn ulid(n: u128) -> Ulid {
    Ulid::from_u128(n)
}

fn eid(index: u32) -> EntityId {
    serde_json::from_value(json!({"index": index, "generation": 1})).expect("valid entity id")
}
fn a() -> EntityId {
    eid(0)
}
fn b() -> EntityId {
    eid(1)
}
fn c() -> EntityId {
    eid(2)
}
fn holder() -> EntityId {
    eid(3)
}

fn strike() -> Ulid {
    ulid(603)
}
fn smite() -> Ulid {
    ulid(604)
}
fn whiff() -> Ulid {
    ulid(605)
}
fn net(raw: u64) -> NetId {
    NetId::new(raw).expect("nonzero")
}

fn use_ability(actor: EntityId, ability: Ulid, target: EntityId) -> CombatAction {
    CombatAction::UseAbility {
        actor,
        ability,
        target,
    }
}

fn tb3_value() -> Value {
    serde_json::from_str(include_str!("fixtures/three_combatants.json")).expect("fixture parses")
}

fn rt3_value() -> Value {
    let mut value = tb3_value();
    value["version"] = json!(2);
    value["world"]["combat"]["clock"] = json!({"round_ticks": 4, "elapsed": 0});
    value["world"]["combat"]["mode"] = json!("real_time");
    value["world"]["combat"]["active"] = Value::Null;
    for entry in value["world"]["timeline"].as_array_mut().expect("timeline") {
        entry[0] = json!(0);
    }
    value
}

/// The fixture history, optionally with `Q` in `S`, its start envelopes
/// acknowledged (as `history_of` does).
fn history_of(value: &Value, quest: bool) -> HistoryWorld {
    let mut history: HistoryWorld =
        serde_json::from_value(value.clone()).expect("fixture loads through validated serde");
    if quest {
        assert_eq!(history.set_quest_state(ulid(Q), ulid(S)), Ok(None));
    }
    history
        .acknowledge(history.last_sequence())
        .expect("acknowledges its own range");
    history
}

fn config() -> HostConfig {
    HostConfig {
        protocol: ProtocolSelection::V2,
        incarnation: 1,
    }
}

fn host_of(value: &Value, quest: bool) -> Host {
    Host::from_history(history_of(value, quest), config(), 0).expect("wraps")
}

/// `kill` = A smites C, which always kills.
fn kill(host: &mut Host) {
    let outcome = host.host_action(&use_ability(a(), smite(), c()));
    assert!(matches!(outcome, Ok(Some(_))), "{outcome:?}");
}

fn step(host: &mut Host, i: u64) {
    host.advance(50 * i).expect("time only moves forward");
    assert_eq!(host.server_tick(), i, "step {i}");
}

// ---------------------------------------------------------------------------
// Pages, quests and their expected reports.
// ---------------------------------------------------------------------------

fn build(pages: Vec<Value>) -> Interpreter {
    let pages = serde_json::from_value(Value::Array(pages)).expect("pages parse");
    let quests: Vec<_> = serde_json::from_value(json!([quest_json()])).expect("quest parses");
    let facts = vec![
        PlacementFacts {
            placement: ulid(631),
            prefab: ulid(640),
            tags: Vec::new(),
        },
        PlacementFacts {
            placement: ulid(632),
            prefab: ulid(640),
            tags: Vec::new(),
        },
        PlacementFacts {
            placement: ulid(633),
            prefab: ulid(641),
            tags: Vec::new(),
        },
    ];
    Interpreter::new(
        pages,
        &quests,
        SubjectIndex::new(facts).expect("distinct placements"),
        PageVocabulary::builtin(),
    )
    .expect("the pages compile")
}

fn quest_json() -> Value {
    json!({
        "id": ulid(Q),
        "slug": "main",
        "name": "fixture.quest-main",
        "entry": ulid(S),
        "states": [
            {
                "id": ulid(S),
                "name": "fixture.quest-main-started",
                "terminal": false,
                "on_enter": [],
                "transitions": [{"target": ulid(D)}],
            },
            {
                "id": ulid(D),
                "name": "fixture.quest-main-completed",
                "terminal": true,
                "on_enter": [],
                "transitions": [],
            },
        ],
    })
}

fn death(placement: u128) -> Value {
    json!({"kind": "death", "subject": {"kind": "placement", "target": ulid(placement)}})
}

fn set_node(id: u128, quest: u128, state: u128) -> Value {
    json!({
        "id": ulid(id),
        "body": {
            "kind": "action",
            "call": {
                "action_id": "quest.set",
                "args": {
                    "quest": {"type": "object_ref", "value": ulid(quest)},
                    "state": {"type": "object_ref", "value": ulid(state)},
                },
            },
        },
    })
}

fn wait_node(id: u128, ticks: u64) -> Value {
    json!({"id": ulid(id), "body": {"kind": "wait", "ticks": ticks}})
}

fn next_edge(from: u128, to: u128) -> Value {
    json!({"from": ulid(from), "port": {"kind": "next"}, "to": ulid(to)})
}

fn page(id: u128, entry: Value, nodes: Vec<Value>, edges: Vec<Value>) -> Value {
    let start = nodes.first().expect("a page has a node")["id"].clone();
    json!({
        "id": ulid(id),
        "slug": format!("page-{id}"),
        "name": format!("fixture.page-{id}"),
        "entry": entry,
        "start": start,
        "nodes": nodes,
        "edges": edges,
        "locals": [],
    })
}

fn event(index: usize) -> SliceCause {
    SliceCause::Event { index }
}

fn resume(entity: EntityId) -> SliceCause {
    SliceCause::Resume { holder: entity }
}

fn completed() -> SliceOutcome {
    SliceOutcome::Completed
}

fn suspended(entity: EntityId, remaining: u64) -> SliceOutcome {
    SliceOutcome::Suspended {
        holder: entity,
        remaining,
    }
}

fn faulted(fault: Fault) -> SliceOutcome {
    SliceOutcome::Faulted(fault)
}

fn slice(
    graph: u128,
    cause: SliceCause,
    outcome: SliceOutcome,
    dispatches: u32,
    units: u32,
) -> SliceReport {
    SliceReport {
        graph: ulid(graph),
        cause,
        outcome,
        dispatches,
        units,
    }
}

fn entered(quest: u128, state: u128) -> ScriptEvent {
    ScriptEvent::QuestEntered {
        quest: ulid(quest),
        state: ulid(state),
    }
}

fn run(
    tick: u64,
    trigger: PageTrigger,
    slices: Vec<SliceReport>,
    raised: Vec<ScriptEvent>,
    skipped_firings: usize,
    deferred_resumes: usize,
) -> PageRun {
    PageRun {
        tick,
        trigger,
        report: AdvanceReport {
            slices,
            raised,
            skipped_firings,
            deferred_resumes,
        },
    }
}

// ---------------------------------------------------------------------------
// Peers.
// ---------------------------------------------------------------------------

fn full(entity: EntityId) -> EntityDisclosure {
    EntityDisclosure {
        entity,
        present: true,
        health: true,
        spawn: true,
        despawn: true,
        died: true,
        action_actor: true,
        action_target: true,
        action_outcome: true,
        action_damage: true,
        turn_start: true,
    }
}

fn full_grants() -> DisclosureGrants {
    DisclosureGrants {
        entities: vec![full(a()), full(b()), full(c())],
        abilities: vec![strike(), smite(), whiff()],
        encounters: vec![ulid(601)],
        turn_round: true,
        encounter_end: true,
        turn_state: true,
    }
}

fn control(actors: &[EntityId]) -> ControlGrant {
    ControlGrant {
        actors: actors.to_vec(),
    }
}

/// Takes and acknowledges every pending delivery frame of `peer`.
fn drain(host: &mut Host, peer: PeerHandle) -> Vec<Vec<u8>> {
    let frames = host.take_delivery(peer).expect("bound");
    let entries = host.take_delivery_entries(peer).expect("bound");
    assert_eq!(frames.len(), entries.len());
    if let Some(last) = entries.last() {
        host.acknowledge_delivery(peer, last.ordinal).expect("acks");
    }
    frames
}

/// `V`: a v3 peer controlling A, B and C, every disclosure flag, its bind
/// page drained and published so later pages are not throttled.
fn bind_v(host: &mut Host, now: u64) -> PeerHandle {
    let peer = host
        .bind_v3_peer(
            control(&[a(), b(), c()]),
            full_grants(),
            FactGrants::default(),
            PauseRights::default(),
            now,
        )
        .expect("binds");
    drain(host, peer);
    let transfer = host
        .transfer_state(peer)
        .expect("bound")
        .expect("a snapshot session")
        .in_flight
        .expect("the bind staged a transfer");
    let bytes = transfer_v3::encode_up(&TransferUp::Published {
        epoch: host.epoch(peer).expect("bound"),
        transfer: TransferId::new(transfer).expect("a staged transfer is nonzero"),
    })
    .expect("encodes");
    assert_eq!(
        host.ingest_transfer(peer, &bytes, now),
        Ok(TransferDisposition::Published)
    );
    drain(host, peer);
    peer
}

/// One v3 intent through `ingest` then `pump` at `now`.
fn send(
    host: &mut Host,
    peer: PeerHandle,
    seq: u64,
    actor: u64,
    body: IntentBody,
    now: u64,
) -> AdmissionResult {
    let frame = IntentFrame {
        epoch: host.epoch(peer).expect("bound"),
        lane: LANE_COMBAT,
        seq,
        observed_tick: host.server_tick(),
        actor: net(actor),
        body,
    };
    let bytes = codec_v3::encode_intent(&frame).expect("encodes");
    assert_eq!(
        host.ingest(peer, &bytes, now),
        Ok(IngestDisposition::Staged)
    );
    let summary = host.pump(now).expect("pump");
    assert_eq!(summary.results.len(), 1, "{summary:?}");
    summary.results[0].clone()
}

fn payloads(record: &HostRecord) -> Vec<HistoryEvent> {
    record
        .events
        .iter()
        .map(|envelope| envelope.payload.clone())
        .collect()
}

fn entries(host: &Host) -> Vec<CaptureEntry> {
    host.read_capture_entries(0, MAX_CAPTURE_PAGE)
        .expect("readable")
}

fn host_entry(host: &Host, index: usize) -> HostRecord {
    match &entries(host)[index] {
        CaptureEntry::Host(record) => record.clone(),
        CaptureEntry::Command(record) => panic!("expected a host entry, got {record:?}"),
    }
}

// ---------------------------------------------------------------------------
// Files for H4.
// ---------------------------------------------------------------------------

/// `CARGO_TARGET_TMPDIR/crpg-server/host_pages`, emptied first.
fn case_dir() -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("crpg-server")
        .join("host_pages");
    match fs::remove_dir_all(&dir) {
        Ok(()) => {}
        Err(e) if e.kind() == ErrorKind::NotFound => {}
        Err(e) => panic!("cannot clear {}: {e}", dir.display()),
    }
    fs::create_dir_all(&dir).expect("creates the case directory");
    dir
}

fn identity() -> SaveIdentity {
    SaveIdentity {
        campaign_id: ulid(700),
        campaign_version: "1.0.0".to_owned(),
    }
}

/// `save_host_file`, drop, `load_host_file` under incarnation 2 at `now_ms`.
fn restart(host: Host, path: &Path, now_ms: u64) -> Host {
    save_host_file(path, &host, &identity()).expect("quiescent save");
    drop(host);
    load_host_file(path, &identity(), 2, now_ms)
        .expect("the fresh save loads")
        .host
}

// ---------------------------------------------------------------------------
// H1 to H9.
// ---------------------------------------------------------------------------

/// H1 (E4, B-2–B-4): the MVP page completes the quest in the host action that
/// kills the enemy, inside that action's one record.
#[test]
fn mvp_page_completes_the_quest_when_the_enemy_dies() {
    let g1 = page(1, death(633), vec![set_node(101, Q, D)], vec![]);

    let mut host = host_of(&tb3_value(), true);
    host.bind_event_pages(build(vec![g1.clone()]), Limits::DEFAULT)
        .expect("binds");
    kill(&mut host);
    assert_eq!(host.quest_state(ulid(Q)), Some(ulid(D)));
    assert_eq!(
        host.take_page_runs(),
        vec![run(
            0,
            PageTrigger::HostOperation,
            vec![slice(1, event(0), completed(), 1, 2)],
            vec![entered(Q, D)],
            0,
            0,
        )]
    );

    // The pass journals nothing here, so the capture entries are the twin's.
    let mut twin = host_of(&tb3_value(), true);
    kill(&mut twin);
    assert_eq!(entries(&host), entries(&twin));
    assert_eq!(entries(&host).len(), 1);
    assert_eq!(host_entry(&host, 0).op, HostOp::Action);
    assert_eq!(payloads(&host_entry(&host, 0)).len(), 3);
    assert_eq!(
        payloads(&host_entry(&host, 0))[1],
        HistoryEvent::Died { entity: c() }
    );

    // Controls: the unbound twin stays at S with no runs; a page on B's
    // placement sees nothing when C dies.
    assert_eq!(twin.quest_state(ulid(Q)), Some(ulid(S)));
    assert_eq!(twin.take_page_runs(), vec![]);
    let mut wrong = host_of(&tb3_value(), true);
    wrong
        .bind_event_pages(
            build(vec![page(1, death(632), vec![set_node(101, Q, D)], vec![])]),
            Limits::DEFAULT,
        )
        .expect("binds");
    kill(&mut wrong);
    assert_eq!(
        wrong.take_page_runs(),
        vec![run(0, PageTrigger::HostOperation, vec![], vec![], 0, 0,)]
    );
    assert_eq!(wrong.quest_state(ulid(Q)), Some(ulid(S)));
}

/// H2 (B-5, Reading 11): a peer command's death runs the page in that
/// command's operation, adds no record and no frame.
#[test]
fn a_peer_command_death_runs_pages_and_clients_see_nothing() {
    let g1 = page(1, death(633), vec![set_node(101, Q, D)], vec![]);

    let mut host = host_of(&tb3_value(), true);
    let v = bind_v(&mut host, 0);
    host.bind_event_pages(build(vec![g1.clone()]), Limits::DEFAULT)
        .expect("binds");
    let result = send(
        &mut host,
        v,
        1,
        1,
        IntentBody::DeclareAction {
            ability: smite(),
            target: net(3),
        },
        2,
    );
    assert_eq!(result.status, ReceiptStatus::Applied);
    assert_eq!(host.quest_state(ulid(Q)), Some(ulid(D)));
    assert_eq!(
        host.take_page_runs(),
        vec![run(
            0,
            PageTrigger::PeerCommand,
            vec![slice(1, event(0), completed(), 1, 2)],
            vec![entered(Q, D)],
            0,
            0,
        )]
    );
    assert_eq!(host.last_capture(), 1, "no host record: no envelope");

    // The unbound twin sends the same command; its bytes are the same.
    let mut twin = host_of(&tb3_value(), true);
    let twin_peer = bind_v(&mut twin, 0);
    let twin_result = send(
        &mut twin,
        twin_peer,
        1,
        1,
        IntentBody::DeclareAction {
            ability: smite(),
            target: net(3),
        },
        2,
    );
    assert_eq!(twin_result.status, ReceiptStatus::Applied);
    assert_eq!(
        host.take_delivery(v).expect("bound"),
        twin.take_delivery(twin_peer).expect("bound")
    );
    assert_eq!(entries(&host), entries(&twin));
}

/// H3 (B-4, B-7, B-8): a `wait 3` suspends in the action's record, resumes
/// in tick 3's pass and journals its holder's despawn there.
#[test]
fn a_wait_resumes_on_its_tick_and_journals_its_holder() {
    let g2 = page(
        2,
        death(633),
        vec![wait_node(101, 3), set_node(102, Q, D)],
        vec![next_edge(101, 102)],
    );

    let mut host = host_of(&tb3_value(), true);
    host.bind_event_pages(build(vec![g2.clone()]), Limits::DEFAULT)
        .expect("binds");
    kill(&mut host);
    assert_eq!(
        host.take_page_runs(),
        vec![run(
            0,
            PageTrigger::HostOperation,
            vec![slice(2, event(0), suspended(holder(), 3), 1, 1)],
            vec![],
            0,
            0,
        )]
    );

    // The action's record is the twin's three envelopes then the holder.
    let mut twin = host_of(&tb3_value(), true);
    kill(&mut twin);
    let record = host_entry(&host, 0);
    assert_eq!(record.op, HostOp::Action);
    assert_eq!(payloads(&record)[..3], payloads(&host_entry(&twin, 0))[..]);
    assert_eq!(
        payloads(&record)[3],
        HistoryEvent::Spawned { entity: holder() }
    );
    assert_eq!(record.events.len(), 4);

    for i in 1..=2 {
        step(&mut host, i);
        assert_eq!(host.take_page_runs(), vec![], "step {i}");
        assert_eq!(host.quest_state(ulid(Q)), Some(ulid(S)));
    }
    step(&mut host, 3);
    assert_eq!(
        host.take_page_runs(),
        vec![run(
            3,
            PageTrigger::Tick,
            vec![slice(2, resume(holder()), completed(), 1, 2)],
            vec![entered(Q, D)],
            0,
            0,
        )]
    );
    assert_eq!(host.quest_state(ulid(Q)), Some(ulid(D)));
    let newest = host_entry(&host, entries(&host).len() - 1);
    assert_eq!(newest.op, HostOp::Tick);
    assert_eq!(
        payloads(&newest),
        vec![HistoryEvent::Despawned { entity: holder() }]
    );
}

/// H4 (B-9): a host saved mid-wait, reloaded and rebound continues exactly
/// as an uninterrupted host; an unrebound load does not.
#[test]
fn save_and_load_mid_wait_match_an_uninterrupted_host() {
    let g2 = page(
        2,
        death(633),
        vec![wait_node(101, 3), set_node(102, Q, D)],
        vec![next_edge(101, 102)],
    );
    let dir = case_dir();
    let fresh = || {
        let mut host = host_of(&tb3_value(), true);
        host.bind_event_pages(build(vec![g2.clone()]), Limits::DEFAULT)
            .expect("binds");
        kill(&mut host);
        host
    };

    // X runs unbroken; Y is saved after step 2, reloaded and rebound.
    let mut x = fresh();
    let mut y = fresh();
    for i in 1..=2 {
        step(&mut x, i);
        step(&mut y, i);
        assert_eq!(y.authority_hash(), x.authority_hash(), "step {i}");
    }
    let mut y = restart(y, &dir.join("mid.save"), 100);
    y.bind_event_pages(build(vec![g2.clone()]), Limits::DEFAULT)
        .expect("rebinds");
    y.unpause(100).expect("a restored host is paused");
    let mut x_at_step_3 = [0u8; 32];
    for i in 3..=6 {
        step(&mut x, i);
        if i == 3 {
            x_at_step_3 = x.authority_hash();
        }
        step(&mut y, i);
        assert_eq!(y.authority_hash(), x.authority_hash(), "step {i}");
        assert_eq!(y.quest_state(ulid(Q)), Some(ulid(D)), "step {i}");
    }

    // Control: a save after step 3 agrees from step 4 on.
    let mut x2 = fresh();
    let mut later = fresh();
    for i in 1..=3 {
        step(&mut x2, i);
        step(&mut later, i);
    }
    let mut later = restart(later, &dir.join("later.save"), 150);
    later
        .bind_event_pages(build(vec![g2.clone()]), Limits::DEFAULT)
        .expect("rebinds");
    later.unpause(150).expect("a restored host is paused");
    for i in 4..=6 {
        step(&mut x2, i);
        step(&mut later, i);
        assert_eq!(later.authority_hash(), x2.authority_hash(), "step {i}");
    }

    // Control: loaded at step 2 and not rebound, tick 3 differs and the
    // quest never moves.
    let mut unbound = fresh();
    for i in 1..=2 {
        step(&mut unbound, i);
    }
    let mut unbound = restart(unbound, &dir.join("unbound.save"), 100);
    unbound.unpause(100).expect("a restored host is paused");
    step(&mut unbound, 3);
    assert_ne!(unbound.authority_hash(), x_at_step_3);
    assert_eq!(unbound.quest_state(ulid(Q)), Some(ulid(S)));
}

/// H5 (B-9, Reading 10): two hosts bound alike before their first call stay
/// identical in authority, capture and runs through a kill and six ticks.
#[test]
fn a_replay_reproduces_the_pages() {
    let g2 = page(
        2,
        death(633),
        vec![wait_node(101, 3), set_node(102, Q, D)],
        vec![next_edge(101, 102)],
    );
    let bound = || {
        let mut host = host_of(&tb3_value(), true);
        host.bind_event_pages(build(vec![g2.clone()]), Limits::DEFAULT)
            .expect("binds");
        host
    };
    let compare = |x: &mut Host, z: &mut Host, at: &str| {
        assert_eq!(z.authority_hash(), x.authority_hash(), "{at}");
        assert_eq!(entries(z), entries(x), "{at}");
        assert_eq!(z.take_page_runs(), x.take_page_runs(), "{at}");
    };

    let mut x = bound();
    let mut z = bound();
    kill(&mut x);
    kill(&mut z);
    compare(&mut x, &mut z, "kill");
    for i in 1..=6 {
        step(&mut x, i);
        step(&mut z, i);
        compare(&mut x, &mut z, &format!("step {i}"));
    }
    assert_eq!(
        z.save_checkpoint().expect("saves"),
        x.save_checkpoint().expect("saves")
    );

    // Control: the unbound twin diverges at the kill (the holder's Spawned).
    let mut unbound = host_of(&tb3_value(), true);
    kill(&mut unbound);
    assert_ne!(unbound.authority_hash(), x.authority_hash());
}

/// H6 (B-11): a host bound to an interpreter with no pages differs from an
/// unbound host in its runs only.
#[test]
fn a_campaign_with_no_pages_behaves_exactly_as_today() {
    let mut unbound = host_of(&tb3_value(), true);
    let mut bound = host_of(&tb3_value(), true);
    bound
        .bind_event_pages(build(vec![]), Limits::DEFAULT)
        .expect("binds");

    let compare = |unbound: &mut Host, bound: &mut Host, at: &str| {
        assert_eq!(bound.authority_hash(), unbound.authority_hash(), "{at}");
        assert_eq!(entries(bound), entries(unbound), "{at}");
    };

    kill(&mut unbound);
    kill(&mut bound);
    compare(&mut unbound, &mut bound, "kill");
    for i in 1..=5 {
        step(&mut unbound, i);
        step(&mut bound, i);
        compare(&mut unbound, &mut bound, &format!("step {i}"));
    }
    assert!(matches!(
        bound.host_action(&use_ability(b(), smite(), a())),
        Ok(Some(_))
    ));
    assert!(matches!(
        unbound.host_action(&use_ability(b(), smite(), a())),
        Ok(Some(_))
    ));
    compare(&mut unbound, &mut bound, "B's action");
    assert_eq!(
        bound.save_checkpoint().expect("saves"),
        unbound.save_checkpoint().expect("saves")
    );

    assert_eq!(unbound.take_page_runs(), vec![]);
    assert_eq!(
        bound.take_page_runs(),
        vec![
            run(0, PageTrigger::HostOperation, vec![], vec![], 0, 0,),
            run(5, PageTrigger::HostOperation, vec![], vec![], 0, 0,),
        ]
    );
}

/// H7 (B-4, B-7): a real-time death runs in the tick's own record.
#[test]
fn a_real_time_death_runs_in_the_tick_record() {
    let g3 = page(3, death(632), vec![set_node(101, Q, D)], vec![]);
    let mut host = host_of(&rt3_value(), true);
    host.bind_event_pages(build(vec![g3]), Limits::DEFAULT)
        .expect("binds");
    assert_eq!(host.set_settings(HostSettings::multiplayer(), 0), Ok(()));
    for action in [
        use_ability(a(), smite(), b()),
        use_ability(c(), strike(), b()),
    ] {
        assert_eq!(host.host_action(&action), Ok(None));
    }
    assert_eq!(host.take_page_runs(), vec![]);

    host.advance(1).expect("advances");
    assert_eq!(host.server_tick(), 1);
    assert_eq!(
        host.take_page_runs(),
        vec![run(
            1,
            PageTrigger::Tick,
            vec![slice(3, event(0), completed(), 1, 2)],
            vec![entered(Q, D)],
            0,
            0,
        )]
    );
    assert_eq!(host.quest_state(ulid(Q)), Some(ulid(D)));
    let newest = host_entry(&host, entries(&host).len() - 1);
    assert_eq!(newest.op, HostOp::Tick);
    assert_eq!(
        payloads(&newest),
        vec![
            HistoryEvent::ActionResolved {
                actor: a(),
                target: b(),
                ability: smite(),
                outcome: "critical_success".to_owned(),
                damage: 4_000_000_000,
            },
            HistoryEvent::Died { entity: b() },
            HistoryEvent::OrderEnded { actor: c() },
        ]
    );
}

/// H8 (B-10): a fault, a budget abort and the slice cap are reported in the
/// run, never retried and never an error.
#[test]
fn faults_and_the_cap_are_reported_not_retried() {
    // (a) No quest setup: the move is refused, nothing commits.
    let mut host = host_of(&tb3_value(), false);
    host.bind_event_pages(
        build(vec![page(1, death(633), vec![set_node(101, Q, D)], vec![])]),
        Limits::DEFAULT,
    )
    .expect("binds");
    kill(&mut host);
    assert_eq!(
        host.take_page_runs(),
        vec![run(
            0,
            PageTrigger::HostOperation,
            vec![slice(
                1,
                event(0),
                faulted(Fault::QuestMoveRefused {
                    node: ulid(101),
                    quest: ulid(Q),
                    from: None,
                    to: ulid(D),
                }),
                1,
                2,
            )],
            vec![],
            0,
            0,
        )]
    );
    assert_eq!(host.quest_state(ulid(Q)), None);
    for i in 1..=3 {
        step(&mut host, i);
        assert_eq!(host.take_page_runs(), vec![], "step {i}");
    }

    // (b) The fault is on the resumed slice; its holder ends in the tick
    // record and the page is not retried.
    let g4 = page(
        4,
        death(633),
        vec![wait_node(101, 1), set_node(102, Q, D)],
        vec![next_edge(101, 102)],
    );
    let mut host = host_of(&tb3_value(), false);
    host.bind_event_pages(build(vec![g4]), Limits::DEFAULT)
        .expect("binds");
    kill(&mut host);
    assert_eq!(
        host.take_page_runs(),
        vec![run(
            0,
            PageTrigger::HostOperation,
            vec![slice(4, event(0), suspended(holder(), 1), 1, 1)],
            vec![],
            0,
            0,
        )]
    );
    step(&mut host, 1);
    assert_eq!(
        host.take_page_runs(),
        vec![run(
            1,
            PageTrigger::Tick,
            vec![slice(
                4,
                resume(holder()),
                faulted(Fault::QuestMoveRefused {
                    node: ulid(102),
                    quest: ulid(Q),
                    from: None,
                    to: ulid(D),
                }),
                1,
                2,
            )],
            vec![],
            0,
            0,
        )]
    );
    let newest = host_entry(&host, entries(&host).len() - 1);
    assert_eq!(newest.op, HostOp::Tick);
    assert_eq!(
        payloads(&newest),
        vec![HistoryEvent::Despawned { entity: holder() }]
    );
    step(&mut host, 2);
    assert_eq!(host.take_page_runs(), vec![]);

    // (c) The slice cap skips the second page and reports it; the default
    // limit runs both.
    let pages = vec![
        page(1, death(633), vec![set_node(101, Q, D)], vec![]),
        page(5, death(633), vec![set_node(101, Q, D)], vec![]),
    ];
    let mut capped = host_of(&tb3_value(), true);
    capped
        .bind_event_pages(
            build(pages.clone()),
            Limits::lowered(1024, 100_000, 1).expect("lowered limits"),
        )
        .expect("binds");
    kill(&mut capped);
    assert_eq!(
        capped.take_page_runs(),
        vec![run(
            0,
            PageTrigger::HostOperation,
            vec![slice(1, event(0), completed(), 1, 2)],
            vec![entered(Q, D)],
            1,
            0,
        )]
    );
    assert_eq!(capped.quest_state(ulid(Q)), Some(ulid(D)));

    let mut both = host_of(&tb3_value(), true);
    both.bind_event_pages(build(pages), Limits::DEFAULT)
        .expect("binds");
    kill(&mut both);
    assert_eq!(
        both.take_page_runs(),
        vec![run(
            0,
            PageTrigger::HostOperation,
            vec![
                slice(1, event(0), completed(), 1, 2),
                slice(5, event(0), completed(), 1, 2),
            ],
            vec![entered(Q, D)],
            0,
            0,
        )]
    );
}

/// H9 (B-1, B-3, B-12): binding rules, run retention and the quest read.
#[test]
fn binding_rules_run_retention_and_the_quest_read() {
    // A fresh host is unbound; binding changes neither hash nor save bytes.
    let mut host = Host::new(1, config(), 0).expect("new host");
    assert!(!host.event_pages_bound());
    let hash = host.authority_hash();
    let save = host.save_checkpoint().expect("saves");
    host.bind_event_pages(build(vec![]), Limits::DEFAULT)
        .expect("binds");
    assert!(host.event_pages_bound());
    assert_eq!(host.authority_hash(), hash);
    assert_eq!(host.save_checkpoint().expect("saves"), save);
    host.shutdown();
    assert_eq!(
        host.bind_event_pages(build(vec![]), Limits::DEFAULT),
        Err(HostError::Closed)
    );
    assert_eq!(host.quest_state(ulid(Q)), None, "a closed host still reads");

    // A loaded host is unbound; rebinding replaces the interpreter.
    let g1 = page(1, death(633), vec![set_node(101, Q, D)], vec![]);
    let mut host = host_of(&tb3_value(), true);
    host.bind_event_pages(build(vec![g1.clone()]), Limits::DEFAULT)
        .expect("binds");
    let loaded =
        load_checkpoint(&host.save_checkpoint().expect("saves"), 2, 0).expect("the save loads");
    assert!(!loaded.event_pages_bound());
    host.bind_event_pages(build(vec![]), Limits::DEFAULT)
        .expect("rebinds");
    kill(&mut host);
    assert_eq!(
        host.take_page_runs(),
        vec![run(0, PageTrigger::HostOperation, vec![], vec![], 0, 0,)]
    );
    assert_eq!(host.quest_state(ulid(Q)), Some(ulid(S)));

    // The quest read equals the checkpoint history's own read.
    let mut host = host_of(&tb3_value(), true);
    host.bind_event_pages(build(vec![g1]), Limits::DEFAULT)
        .expect("binds");
    kill(&mut host);
    let checkpoint = host.save_checkpoint().expect("saves");
    let value: Value = serde_json::from_slice(&checkpoint).expect("compact JSON");
    let history: HistoryWorld =
        serde_json::from_value(value["history"].clone()).expect("the history loads");
    assert_eq!(
        host.quest_state(ulid(Q)),
        history.world().quest_state(ulid(Q))
    );
    assert_eq!(host.quest_state(ulid(Q)), Some(ulid(D)));
    assert_eq!(host.quest_state(ulid(99)), None);

    // The run queue keeps the newest 64 and drains.
    assert_eq!(MAX_PAGE_RUNS, 64);
    let g6 = page(
        6,
        death(633),
        vec![wait_node(101, 0), wait_node(102, 0)],
        vec![next_edge(101, 102), next_edge(102, 101)],
    );
    let mut host = host_of(&tb3_value(), true);
    host.bind_event_pages(build(vec![g6]), Limits::DEFAULT)
        .expect("binds");
    kill(&mut host);
    for i in 1..=64 {
        step(&mut host, i);
    }
    let runs = host.take_page_runs();
    assert_eq!(runs.len(), 64);
    for (index, run) in runs.iter().enumerate() {
        assert_eq!(run.tick, index as u64 + 1);
        assert_eq!(
            run.report,
            AdvanceReport {
                slices: vec![slice(6, resume(holder()), suspended(holder(), 0), 1, 1)],
                raised: vec![],
                skipped_firings: 0,
                deferred_resumes: 0,
            }
        );
    }
    assert_eq!(host.take_page_runs(), vec![]);
}

// ---------------------------------------------------------------------------
// H11 to H13.
// ---------------------------------------------------------------------------

/// H11 (B-7, B-8): a paused host runs command and action passes but no tick
/// pass; a due holder resumes in the next pass of any kind.
#[test]
fn paused_hosts_run_command_and_action_passes_but_no_tick_pass() {
    let g2 = page(
        2,
        death(633),
        vec![wait_node(101, 3), set_node(102, Q, D)],
        vec![next_edge(101, 102)],
    );
    // (a) The kill suspends; no paused advance ticks; the unpaused tick 3
    // resumes.
    let mut host = host_of(&tb3_value(), true);
    host.bind_event_pages(build(vec![g2.clone()]), Limits::DEFAULT)
        .expect("binds");
    host.pause(0).expect("pauses");
    kill(&mut host);
    assert_eq!(
        host.take_page_runs(),
        vec![run(
            0,
            PageTrigger::HostOperation,
            vec![slice(2, event(0), suspended(holder(), 3), 1, 1)],
            vec![],
            0,
            0,
        )]
    );
    for i in 1..=6 {
        let advanced = host.advance(50 * i).expect("advances");
        assert!(!advanced.ticked, "step {i}");
        assert_eq!(host.server_tick(), 0);
        assert_eq!(host.take_page_runs(), vec![], "step {i}");
        assert_eq!(host.quest_state(ulid(Q)), Some(ulid(S)));
    }
    host.unpause(300).expect("unpauses");
    for (now, tick) in [(350, 1), (400, 2), (450, 3)] {
        host.advance(now).expect("advances");
        assert_eq!(host.server_tick(), tick);
        if tick < 3 {
            assert_eq!(host.take_page_runs(), vec![], "tick {tick}");
            assert_eq!(host.quest_state(ulid(Q)), Some(ulid(S)));
        }
    }
    assert_eq!(
        host.take_page_runs(),
        vec![run(
            3,
            PageTrigger::Tick,
            vec![slice(2, resume(holder()), completed(), 1, 2)],
            vec![entered(Q, D)],
            0,
            0,
        )]
    );
    assert_eq!(host.quest_state(ulid(Q)), Some(ulid(D)));

    // (b) A paused host still commits a peer command and runs its pass.
    let mut host = host_of(&tb3_value(), true);
    let v = bind_v(&mut host, 0);
    host.bind_event_pages(
        build(vec![page(1, death(633), vec![set_node(101, Q, D)], vec![])]),
        Limits::DEFAULT,
    )
    .expect("binds");
    host.pause(0).expect("pauses");
    let result = send(
        &mut host,
        v,
        1,
        1,
        IntentBody::DeclareAction {
            ability: smite(),
            target: net(3),
        },
        2,
    );
    assert_eq!(result.status, ReceiptStatus::Applied);
    assert_eq!(
        host.take_page_runs(),
        vec![run(
            0,
            PageTrigger::PeerCommand,
            vec![slice(1, event(0), completed(), 1, 2)],
            vec![entered(Q, D)],
            0,
            0,
        )]
    );

    // (c) A `wait 0` holder resumes in a non-tick host action.
    let g8 = page(
        8,
        death(633),
        vec![wait_node(101, 0), set_node(102, Q, D)],
        vec![next_edge(101, 102)],
    );
    let mut host = host_of(&tb3_value(), true);
    host.bind_event_pages(build(vec![g8]), Limits::DEFAULT)
        .expect("binds");
    host.pause(0).expect("pauses");
    kill(&mut host);
    assert_eq!(
        host.take_page_runs(),
        vec![run(
            0,
            PageTrigger::HostOperation,
            vec![slice(8, event(0), suspended(holder(), 0), 1, 1)],
            vec![],
            0,
            0,
        )]
    );
    assert_eq!(host.quest_state(ulid(Q)), Some(ulid(S)));
    assert!(matches!(
        host.host_action(&use_ability(b(), smite(), a())),
        Ok(Some(_))
    ));
    assert_eq!(
        host.take_page_runs(),
        vec![run(
            0,
            PageTrigger::HostOperation,
            vec![slice(8, resume(holder()), completed(), 1, 2)],
            vec![entered(Q, D)],
            0,
            0,
        )]
    );
    assert_eq!(host.quest_state(ulid(Q)), Some(ulid(D)));
    let newest = host_entry(&host, entries(&host).len() - 1);
    assert_eq!(newest.op, HostOp::Action);
    assert_eq!(
        payloads(&newest).last(),
        Some(&HistoryEvent::Despawned { entity: holder() })
    );

    // Control: `wait 1` leaves the holder not due, so the second run is
    // empty and the quest does not move.
    let g9 = page(
        9,
        death(633),
        vec![wait_node(101, 1), set_node(102, Q, D)],
        vec![next_edge(101, 102)],
    );
    let mut control = host_of(&tb3_value(), true);
    control
        .bind_event_pages(build(vec![g9]), Limits::DEFAULT)
        .expect("binds");
    control.pause(0).expect("pauses");
    kill(&mut control);
    let first = control.take_page_runs();
    assert_eq!(first.len(), 1, "the kill's run");
    assert!(matches!(
        control.host_action(&use_ability(b(), smite(), a())),
        Ok(Some(_))
    ));
    assert_eq!(
        control.take_page_runs(),
        vec![run(0, PageTrigger::HostOperation, vec![], vec![], 0, 0,)]
    );
    assert_eq!(control.quest_state(ulid(Q)), Some(ulid(S)));
}

/// H12 (B-5, Reading 4): a command pass that journals gets its own
/// contiguous `HostOp::Action` record, which a checkpoint reloads.
#[test]
fn a_journaling_command_pass_is_its_own_record() {
    let g2 = page(
        2,
        death(633),
        vec![wait_node(101, 3), set_node(102, Q, D)],
        vec![next_edge(101, 102)],
    );
    let mut host = host_of(&tb3_value(), true);
    let v = bind_v(&mut host, 0);
    host.bind_event_pages(build(vec![g2]), Limits::DEFAULT)
        .expect("binds");
    let result = send(
        &mut host,
        v,
        1,
        1,
        IntentBody::DeclareAction {
            ability: smite(),
            target: net(3),
        },
        2,
    );
    assert_eq!(result.status, ReceiptStatus::Applied);
    assert_eq!(
        host.take_page_runs(),
        vec![run(
            0,
            PageTrigger::PeerCommand,
            vec![slice(2, event(0), suspended(holder(), 3), 1, 1)],
            vec![],
            0,
            0,
        )]
    );
    assert_eq!(host.last_capture(), 2);

    // The unbound twin's one command entry, then the pass's own record.
    let mut twin = host_of(&tb3_value(), true);
    let twin_peer = bind_v(&mut twin, 0);
    let twin_result = send(
        &mut twin,
        twin_peer,
        1,
        1,
        IntentBody::DeclareAction {
            ability: smite(),
            target: net(3),
        },
        2,
    );
    assert_eq!(twin_result.status, ReceiptStatus::Applied);
    let twin_entries = entries(&twin);
    assert_eq!(twin_entries.len(), 1);
    let h0 = match &twin_entries[0] {
        CaptureEntry::Command(record) => record.history_start,
        CaptureEntry::Host(record) => panic!("expected a command entry, got {record:?}"),
    };
    let bound_entries = entries(&host);
    assert_eq!(bound_entries.len(), 2);
    assert_eq!(bound_entries[0], twin_entries[0]);
    assert_eq!(
        bound_entries[1],
        CaptureEntry::Host(HostRecord {
            capture_seq: 2,
            op: HostOp::Action,
            history_start: h0 + 3,
            history_end: h0 + 4,
            processed_tick: 0,
            events: vec![HistoryEvent::Spawned { entity: holder() }]
                .into_iter()
                .enumerate()
                .map(|(index, payload)| crpg_sim::HistoryEnvelope {
                    tick: crpg_core::Tick::new(0),
                    seq: h0 + 4 + index as u64,
                    payload,
                })
                .collect(),
        })
    );

    // The checkpoint loads and keeps the same entries.
    let bytes = host.save_checkpoint().expect("saves");
    let loaded = load_checkpoint(&bytes, 2, 0).expect("the save loads");
    assert_eq!(entries(&loaded), bound_entries);

    // Control: H2's `G1` journals nothing, so one entry and capture 1.
    let mut control = host_of(&tb3_value(), true);
    let peer = bind_v(&mut control, 0);
    control
        .bind_event_pages(
            build(vec![page(1, death(633), vec![set_node(101, Q, D)], vec![])]),
            Limits::DEFAULT,
        )
        .expect("binds");
    let result = send(
        &mut control,
        peer,
        1,
        1,
        IntentBody::DeclareAction {
            ability: smite(),
            target: net(3),
        },
        2,
    );
    assert_eq!(result.status, ReceiptStatus::Applied);
    assert_eq!(control.last_capture(), 1);
    assert_eq!(entries(&control).len(), 1);
}

/// H13 (Reading 22(1)): `pages.rs` names no fenced token.
#[test]
fn pages_rs_names_no_fenced_token() {
    let source = include_str!("../src/host/pages.rs");
    let stripped: String = source
        .lines()
        .map(|line| line.split("//").next().unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(stripped.contains("run_script"), "the file is the real pass");
    for token in [
        "Instant",
        "SystemTime",
        "thread::",
        "sleep",
        "recv_timeout",
        "UdpSocket",
        "TcpListener",
        "HashMap",
        "HashSet",
    ] {
        assert!(!stripped.contains(token), "fenced token {token}");
    }
}
