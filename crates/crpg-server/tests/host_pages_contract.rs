//! T168b two-keys contract suite (`tasks/T168.md`: Readings 3-14, Behaviour
//! B-1..B-12, the T168b rows of Errors), public API only, written from the
//! contract text alone.
//!
//! Notation (the contract's): `u(n)` is `Ulid::from_u128(n)`; `e(i)` is the
//! `EntityId` with index `i`, generation 1. A, B, C are `e(0)`, `e(1)`, `e(2)`
//! at placements `u(631)`, `u(632)`, `u(633)`; `smite` (`u(604)`) always kills.
//! Quest `Q = u(70)` has entry `S = u(71)` (one move, to `D = u(72)`) and `D`
//! (no moves). Unless stated the history has `set_quest_state(Q, S)` applied
//! before `Host::from_history`. Pages are the graphs of one `crpg.triggers/1`
//! document (`G1 = u(1)` and so on, nodes `u(101)`, `u(102)`, ...), built with
//! `serde_json::from_value` into `Interpreter::new`'s parameter types by
//! inference (Reading 12). The unbound twin is the same host and calls with no
//! binding. Every expected value below is the contract's text or arithmetic on
//! it, never a value read from running the code.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crpg_core::{EntityId, Ulid};
use crpg_net::codec_v2;
use crpg_net::codec_v3;
use crpg_net::facts_v3::EncounterGrants;
use crpg_net::pool_v3::{GateMode, ReassemblyPoolV3, ReplicaUpdateV3, TransferLimitsV3};
use crpg_net::protocol::{IntentBody, IntentFrame, NetId, ReceiptStatus, LANE_COMBAT};
use crpg_net::protocol_transfer::TransferUp;
use crpg_net::protocol_v3::PauseRights;
use crpg_net::transfer_v3;
use crpg_script::{
    AdvanceReport as ScriptReport, Fault, Interpreter, Limits, PageVocabulary, PlacementFacts,
    ScriptEvent, SliceCause, SliceOutcome, SliceReport, SubjectIndex,
};
use crpg_server::capture::{CaptureEntry, HostOp, HostRecord};
use crpg_server::checkpoint::load_checkpoint;
use crpg_server::host::{
    ControlGrant, DeliveryEntry, DeliveryKind, DisclosureGrants, EntityDisclosure, EntityFactGrant,
    FactGrants, Host, HostConfig, HostError, IngestDisposition, PageRun, PageTrigger, PeerHandle,
    ProtocolSelection, DEFAULT_HOST_GRANTS, MAX_PAGE_RUNS,
};
use crpg_server::save::{load_host_file, save_host_file, SaveIdentity};
use crpg_sim::{CombatAction, HistoryEnvelope, HistoryEvent, HistoryWorld, ScriptContinuation};
use serde::de::DeserializeOwned;
use serde_json::{json, Value};

const FIXTURE: &str = include_str!("fixtures/three_combatants.json");

// ---------------------------------------------------------------------------
// Identities, fixtures and the contract's notation.
// ---------------------------------------------------------------------------

fn u(n: u128) -> Ulid {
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
fn strike() -> Ulid {
    u(603)
}
fn smite() -> Ulid {
    u(604)
}
fn whiff() -> Ulid {
    u(605)
}
fn n(raw: u64) -> NetId {
    NetId::new(raw).expect("nonzero")
}

const QUEST: u128 = 70;
const START: u128 = 71;
const DONE: u128 = 72;

fn tb3_value() -> Value {
    serde_json::from_str(FIXTURE).expect("fixture parses")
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

/// The authority from `value`, its start envelopes acknowledged, with quest
/// `Q` in `S` when `quest` (zero events: no envelope).
fn history_with(value: &Value, quest: bool) -> HistoryWorld {
    let mut history: HistoryWorld =
        serde_json::from_value(value.clone()).expect("fixture loads through validated serde");
    if quest {
        assert_eq!(history.set_quest_state(u(QUEST), u(START)), Ok(None));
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

/// An unbound host over `value` (incarnation 1, time 0).
fn unbound(value: &Value, quest: bool) -> Host {
    Host::from_history(history_with(value, quest), config(), 0).expect("wraps")
}

fn de<T: DeserializeOwned>(value: Value) -> T {
    serde_json::from_value(value).expect("a valid document")
}

fn facts() -> Vec<PlacementFacts> {
    [(631, 640), (632, 640), (633, 641)]
        .into_iter()
        .map(|(placement, prefab)| PlacementFacts {
            placement: u(placement),
            prefab: u(prefab),
            tags: Vec::new(),
        })
        .collect()
}

fn quest_value() -> Value {
    let state = |id: u128, moves: &[u128]| {
        json!({
            "id": u(id),
            "name": "fixture.quest-state",
            "terminal": false,
            "on_enter": [],
            "transitions": moves.iter().map(|to| json!({"target": u(*to)})).collect::<Vec<_>>(),
        })
    };
    json!({
        "id": u(QUEST),
        "slug": "fixture-quest",
        "name": "fixture.quest",
        "entry": u(START),
        "states": [state(START, &[DONE]), state(DONE, &[])],
    })
}

/// `build(pages)`: `Interpreter::new(pages, &[Q], SubjectIndex::new(facts),
/// PageVocabulary::builtin())`, `Ok`.
fn build(pages: Vec<Value>) -> Interpreter {
    Interpreter::new(
        de(Value::Array(pages)),
        &[de(quest_value())],
        SubjectIndex::new(facts()).expect("distinct placements"),
        PageVocabulary::builtin(),
    )
    .expect("the fixture pages are valid")
}

fn set_node(id: u128) -> Value {
    json!({"id": u(id), "body": {"kind": "action", "call": {
        "action_id": "quest.set",
        "args": {
            "quest": {"type": "object_ref", "value": u(QUEST)},
            "state": {"type": "object_ref", "value": u(DONE)},
        },
    }}})
}

fn wait_node(id: u128, ticks: u64) -> Value {
    json!({"id": u(id), "body": {"kind": "wait", "ticks": ticks}})
}

fn next_edge(from: u128, to: u128) -> Value {
    json!({"from": u(from), "port": {"kind": "next"}, "to": u(to)})
}

/// A death page on `Placement placement`; `start` is the first node.
fn page(id: u128, placement: u128, nodes: Vec<Value>, edges: Vec<Value>) -> Value {
    json!({
        "id": u(id),
        "slug": format!("page-{id}"),
        "name": format!("fixture.page-{id}"),
        "entry": {"kind": "death", "subject": {"kind": "placement", "target": u(placement)}},
        "start": nodes[0]["id"].clone(),
        "nodes": nodes,
        "edges": edges,
        "locals": [],
    })
}

/// `G1`-shaped: `Death{Placement p}` -> `set(Q, D)`.
fn set_page(id: u128, placement: u128) -> Value {
    page(id, placement, vec![set_node(101)], vec![])
}

/// `G2`-shaped: `Death{Placement p}` -> `wait t` -> `set(Q, D)`.
fn wait_page(id: u128, placement: u128, ticks: u64) -> Value {
    page(
        id,
        placement,
        vec![wait_node(101, ticks), set_node(102)],
        vec![next_edge(101, 102)],
    )
}

/// A host bound to `build(pages)` with the default limits.
fn bound(value: &Value, quest: bool, pages: Vec<Value>) -> Host {
    let mut host = unbound(value, quest);
    host.bind_event_pages(build(pages), Limits::DEFAULT)
        .expect("binds");
    host
}

// ---------------------------------------------------------------------------
// Expected-value builders.
// ---------------------------------------------------------------------------

fn slice(
    graph: u128,
    cause: SliceCause,
    outcome: SliceOutcome,
    dispatches: u32,
    units: u32,
) -> SliceReport {
    SliceReport {
        graph: u(graph),
        cause,
        outcome,
        dispatches,
        units,
    }
}

fn event(index: usize) -> SliceCause {
    SliceCause::Event { index }
}

fn resume(holder: u32) -> SliceCause {
    SliceCause::Resume {
        holder: eid(holder),
    }
}

fn suspended(holder: u32, remaining: u64) -> SliceOutcome {
    SliceOutcome::Suspended {
        holder: eid(holder),
        remaining,
    }
}

fn entered_done() -> ScriptEvent {
    ScriptEvent::QuestEntered {
        quest: u(QUEST),
        state: u(DONE),
    }
}

fn run(
    tick: u64,
    trigger: PageTrigger,
    slices: Vec<SliceReport>,
    raised: Vec<ScriptEvent>,
    skipped: usize,
    deferred: usize,
) -> PageRun {
    PageRun {
        tick,
        trigger,
        report: ScriptReport {
            slices,
            raised,
            skipped_firings: skipped,
            deferred_resumes: deferred,
        },
    }
}

/// A run with no slices (a pass whose events matched no page).
fn empty_run(tick: u64, trigger: PageTrigger) -> PageRun {
    run(tick, trigger, vec![], vec![], 0, 0)
}

fn quest(host: &Host) -> Option<Ulid> {
    host.quest_state(u(QUEST))
}

fn use_ability(actor: EntityId, ability: Ulid, target: EntityId) -> CombatAction {
    CombatAction::UseAbility {
        actor,
        ability,
        target,
    }
}

fn end(actor: EntityId) -> CombatAction {
    CombatAction::EndTurn { actor }
}

/// `kill` = `host_action(&use_ability(A, smite, C))` -> `Ok(Some(_))`.
fn kill(host: &mut Host) {
    let outcome = host.host_action(&use_ability(a(), smite(), c()));
    assert!(matches!(outcome, Ok(Some(_))), "{outcome:?}");
}

/// `step i` = `advance(50 * i)` with `server_tick() == i`.
fn step(host: &mut Host, i: u64) {
    let advanced = host.advance(50 * i).expect("advances");
    assert!(advanced.ticked, "step {i} ticks");
    assert_eq!(host.server_tick(), i);
}

fn entries(host: &Host) -> Vec<CaptureEntry> {
    host.read_capture_entries(0, 256).expect("readable")
}

fn host_record(entry: &CaptureEntry) -> &HostRecord {
    match entry {
        CaptureEntry::Host(record) => record,
        CaptureEntry::Command(record) => panic!("expected a host entry, got {record:?}"),
    }
}

fn payloads(envelopes: &[HistoryEnvelope]) -> Vec<HistoryEvent> {
    envelopes
        .iter()
        .map(|envelope| envelope.payload.clone())
        .collect()
}

fn newest(host: &Host) -> HostRecord {
    host_record(entries(host).last().expect("an entry")).clone()
}

fn spawned(index: u32) -> HistoryEvent {
    HistoryEvent::Spawned { entity: eid(index) }
}

fn despawned(index: u32) -> HistoryEvent {
    HistoryEvent::Despawned { entity: eid(index) }
}

/// The hash of the authority inside a quiescent host's own checkpoint,
/// read the way `host_script_state.rs` reads it.
fn checkpoint_history(host: &Host) -> HistoryWorld {
    let checkpoint = host.save_checkpoint().expect("a quiescent host");
    let value: Value = serde_json::from_slice(&checkpoint).expect("compact JSON");
    serde_json::from_value(value["history"].clone()).expect("the history loads")
}

// ---------------------------------------------------------------------------
// Peers (the cited `host_pause.rs` / `host_v3_session.rs` helpers).
// ---------------------------------------------------------------------------

fn disclosure(entity: EntityId) -> EntityDisclosure {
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
        entities: vec![disclosure(a()), disclosure(b()), disclosure(c())],
        abilities: vec![strike(), smite(), whiff()],
        encounters: vec![u(601)],
        turn_round: true,
        encounter_end: true,
        turn_state: true,
    }
}

fn all_actors() -> ControlGrant {
    ControlGrant {
        actors: vec![a(), b(), c()],
    }
}

fn fact_grants() -> FactGrants {
    let all = |entity| EntityFactGrant {
        entity,
        pools: true,
        effects: true,
        stats: true,
        tags: true,
    };
    FactGrants {
        entities: vec![all(a()), all(b()), all(c())],
        encounter: EncounterGrants {
            mode: true,
            pending_mode: true,
            clock: true,
            timeline: true,
        },
        host: DEFAULT_HOST_GRANTS,
    }
}

#[derive(Debug, Clone, Copy)]
enum Kind {
    V2,
    V3,
}

/// Takes and acknowledges every pending delivery frame and entry of `peer`.
fn drain(host: &mut Host, peer: PeerHandle) -> (Vec<Vec<u8>>, Vec<DeliveryEntry>) {
    let frames = host.take_delivery(peer).expect("bound");
    let entries = host.take_delivery_entries(peer).expect("bound");
    assert_eq!(frames.len(), entries.len());
    if let Some(last) = entries.last() {
        host.acknowledge_delivery(peer, last.ordinal).expect("acks");
    }
    (frames, entries)
}

/// A peer controlling A, B and C, every disclosure flag, bound at 0 and its
/// first state drained; a v3 peer also answers `Published`, so it is not
/// throttled (the `host_v3_session.rs` test rule).
fn bind_peer(host: &mut Host, kind: Kind) -> PeerHandle {
    match kind {
        Kind::V2 => {
            let peer = host
                .bind_peer(all_actors(), full_grants(), 0)
                .expect("binds");
            drain(host, peer);
            peer
        }
        Kind::V3 => {
            let rights = PauseRights {
                pause: true,
                unpause: true,
            };
            let peer = host
                .bind_v3_peer(all_actors(), full_grants(), fact_grants(), rights, 0)
                .expect("binds");
            let epoch = host.epoch(peer).expect("bound");
            let mut pool = ReassemblyPoolV3::new(TransferLimitsV3::v3()).expect("limits");
            let rid = pool
                .add_receiver(epoch, GateMode::AwaitSnapshot)
                .expect("receiver");
            let (_, taken) = drain(host, peer);
            for entry in &taken {
                match entry.kind {
                    DeliveryKind::Transfer => {
                        pool.offer_transfer(rid, &entry.bytes, 0).expect("gate");
                    }
                    DeliveryKind::Delta => {
                        pool.offer_delta(rid, &entry.bytes, 0).expect("gate");
                    }
                }
            }
            let mut transfer = None;
            while let Some(update) = pool.pop_update(rid) {
                if let ReplicaUpdateV3::Snapshot(publication) = update {
                    transfer = Some(publication.transfer);
                }
            }
            let bytes = transfer_v3::encode_up(&TransferUp::Published {
                epoch,
                transfer: transfer.expect("a snapshot was published"),
            })
            .expect("encodes");
            host.ingest_transfer(peer, &bytes, 0).expect("open");
            drain(host, peer);
            peer
        }
    }
}

/// The two intents the suite sends.
#[derive(Debug, Clone, Copy)]
enum Body {
    /// `DeclareAction { smite, C }` (`C` is the third replica id).
    SmiteC,
    /// `EndTurn`.
    EndTurn,
}

/// One intent, coded for the session's kind, through `ingest` then `pump`.
fn send_summary(
    host: &mut Host,
    peer: PeerHandle,
    kind: Kind,
    seq: u64,
    actor: u64,
    body: Body,
    now: u64,
) -> crpg_server::host::PumpSummary {
    let epoch = host.epoch(peer).expect("bound");
    let observed_tick = host.server_tick();
    let bytes = match kind {
        Kind::V2 => codec_v2::encode_intent(&IntentFrame {
            epoch,
            lane: LANE_COMBAT,
            seq,
            observed_tick,
            actor: n(actor),
            body: match body {
                Body::SmiteC => IntentBody::DeclareAction {
                    ability: smite(),
                    target: n(3),
                },
                Body::EndTurn => IntentBody::EndTurn,
            },
        }),
        Kind::V3 => codec_v3::encode_intent(&crpg_net::protocol_v3::IntentFrame {
            epoch,
            lane: LANE_COMBAT,
            seq,
            observed_tick,
            actor: n(actor),
            body: match body {
                Body::SmiteC => crpg_net::protocol_v3::IntentBody::DeclareAction {
                    ability: smite(),
                    target: n(3),
                },
                Body::EndTurn => crpg_net::protocol_v3::IntentBody::EndTurn,
            },
        }),
    }
    .expect("encodes");
    assert_eq!(
        host.ingest(peer, &bytes, now),
        Ok(IngestDisposition::Staged)
    );
    host.pump(now).expect("pump")
}

/// A smites C as a peer command (`host_pause.rs:952-976`): `Applied`.
fn peer_smite(host: &mut Host, peer: PeerHandle, kind: Kind, now: u64) {
    let summary = send_summary(host, peer, kind, 1, 1, Body::SmiteC, now);
    assert_eq!(summary.results.len(), 1, "{summary:?}");
    assert_eq!(summary.results[0].status, ReceiptStatus::Applied);
    assert_eq!(summary.applied, 1);
}

// ---------------------------------------------------------------------------
// H1 / B-2..B-4: a host action's death runs the bound page in its own tail.
// ---------------------------------------------------------------------------

/// The MVP page "When the enemy dies, set the quest to Completed": the kill
/// completes the quest, the run is recorded as the contract writes it, and
/// the capture is the unbound twin's (one Host record, nothing added).
/// Fails if the page does not run, runs twice, runs a tick late, or any
/// envelope or record is added.
#[test]
fn mvp_page_completes_the_quest_when_the_enemy_dies() {
    let mut host = bound(&tb3_value(), true, vec![set_page(1, 633)]);
    let mut twin = unbound(&tb3_value(), true);
    kill(&mut host);
    kill(&mut twin);
    assert_eq!(quest(&host), Some(u(DONE)));
    assert_eq!(
        host.take_page_runs(),
        vec![run(
            0,
            PageTrigger::HostOperation,
            vec![slice(1, event(0), SliceOutcome::Completed, 1, 2)],
            vec![entered_done()],
            0,
            0
        )]
    );
    let got = entries(&host);
    assert_eq!(got, entries(&twin), "the capture is the unbound twin's");
    assert_eq!(got.len(), 1, "one record, no second record for the pass");
    let record = host_record(&got[0]);
    assert_eq!(record.op, HostOp::Action);
    assert_eq!(record.events.len(), 3);
    assert!(matches!(
        record.events[0].payload,
        HistoryEvent::ActionResolved { .. }
    ));
    assert_eq!(record.events[1].payload, HistoryEvent::Died { entity: c() });
    assert!(matches!(
        record.events[2].payload,
        HistoryEvent::TurnStarted { .. }
    ));
    assert_eq!(host.last_capture(), 1);
    // The page changed quest state only: the journal and the capture are the
    // twin's, so the authorities differ exactly by the quest.
    assert_ne!(host.authority_hash(), twin.authority_hash());

    // Control: the unbound twin never moves the quest and keeps no runs.
    assert_eq!(quest(&twin), Some(u(START)));
    assert_eq!(twin.take_page_runs(), vec![]);

    // Control: the page on B (a death that did not happen) has no slices.
    let mut other = bound(&tb3_value(), true, vec![set_page(1, 632)]);
    kill(&mut other);
    assert_eq!(quest(&other), Some(u(START)));
    assert_eq!(
        other.take_page_runs(),
        vec![empty_run(0, PageTrigger::HostOperation)]
    );
}

/// B-2: a pass is handed only the deaths of its own operation's range, each
/// once: the later death of A never hands C's death in again, and a quiet
/// tick afterwards runs nothing.
#[test]
fn each_death_is_handed_in_once_by_its_own_operation() {
    let pages = vec![
        set_page(1, 633),
        page(7, 631, vec![wait_node(101, 4)], vec![]),
    ];
    let mut host = bound(&tb3_value(), true, pages);
    kill(&mut host);
    assert_eq!(host.take_page_runs().len(), 1);
    assert_eq!(quest(&host), Some(u(DONE)));

    // B smites A: only A's death is in this operation's range.
    let outcome = host.host_action(&use_ability(b(), smite(), a()));
    assert!(matches!(outcome, Ok(Some(_))), "{outcome:?}");
    assert_eq!(
        host.take_page_runs(),
        vec![run(
            0,
            PageTrigger::HostOperation,
            vec![slice(7, event(0), suspended(3, 4), 1, 1)],
            vec![],
            0,
            0
        )]
    );
    // The second record holds the action's envelopes then the holder.
    let tail = newest(&host);
    assert_eq!(tail.op, HostOp::Action);
    assert_eq!(tail.events.last().expect("events").payload, spawned(3));
    assert_eq!(tail.events.len(), 4);
    assert_eq!(host.last_capture(), 2);

    // Ticks 1..=3 are quiet: no due holder, no deaths, no run, no record.
    for i in 1..=3 {
        step(&mut host, i);
        assert_eq!(host.take_page_runs(), vec![], "tick {i}");
    }
    assert_eq!(host.last_capture(), 2);
}

// ---------------------------------------------------------------------------
// H2 / B-5: a peer command's death.
// ---------------------------------------------------------------------------

/// A peer smite kills C: the page runs in the same pump (trigger
/// `PeerCommand`), the pass journaled nothing so there is no host record, no
/// frame is added for either session kind, and the peer's delivery is the
/// unbound twin's bytes. Fails if the page waits for a tick, or a record or
/// a frame is added.
#[test]
fn a_peer_command_death_runs_pages_and_clients_see_nothing() {
    for kind in [Kind::V2, Kind::V3] {
        let mut host = bound(&tb3_value(), true, vec![set_page(1, 633)]);
        let mut twin = unbound(&tb3_value(), true);
        let peer = bind_peer(&mut host, kind);
        let twin_peer = bind_peer(&mut twin, kind);
        peer_smite(&mut host, peer, kind, 100);
        peer_smite(&mut twin, twin_peer, kind, 100);

        assert_eq!(quest(&host), Some(u(DONE)), "{kind:?}");
        assert_eq!(
            host.take_page_runs(),
            vec![run(
                0,
                PageTrigger::PeerCommand,
                vec![slice(1, event(0), SliceOutcome::Completed, 1, 2)],
                vec![entered_done()],
                0,
                0
            )],
            "{kind:?}"
        );
        assert_eq!(host.last_capture(), 1, "{kind:?}: no host record");
        assert_eq!(entries(&host), entries(&twin), "{kind:?}");
        assert_eq!(host.executions(), 1);
        let (frames, delivered) = drain(&mut host, peer);
        let (twin_frames, twin_delivered) = drain(&mut twin, twin_peer);
        assert!(!delivered.is_empty(), "{kind:?}: the command is published");
        assert_eq!(frames, twin_frames, "{kind:?}");
        assert_eq!(delivered, twin_delivered, "{kind:?}");

        // Control: the unbound twin moved no quest.
        assert_eq!(quest(&twin), Some(u(START)));
        assert_eq!(twin.take_page_runs(), vec![]);
    }
}

/// H12 / B-5, Reading 4: a command pass that journals (a `wait` spawns its
/// holder) is its own `HostOp::Action` record over the contiguous range after
/// the command's, the command's record is the unbound twin's, no frame is
/// added, and the checkpoint with both entries loads back equal. Fails if the
/// pass's envelope lands in the command's record, a range gaps, or the
/// checkpoint does not load.
#[test]
fn a_journaling_command_pass_is_its_own_record() {
    for kind in [Kind::V2, Kind::V3] {
        let mut host = bound(&tb3_value(), true, vec![wait_page(2, 633, 3)]);
        let mut twin = unbound(&tb3_value(), true);
        let peer = bind_peer(&mut host, kind);
        let twin_peer = bind_peer(&mut twin, kind);
        peer_smite(&mut host, peer, kind, 100);
        peer_smite(&mut twin, twin_peer, kind, 100);

        assert_eq!(
            host.take_page_runs(),
            vec![run(
                0,
                PageTrigger::PeerCommand,
                vec![slice(2, event(0), suspended(3, 3), 1, 1)],
                vec![],
                0,
                0
            )],
            "{kind:?}"
        );
        assert_eq!(host.last_capture(), 2, "{kind:?}");
        let got = entries(&host);
        let twin_entries = entries(&twin);
        assert_eq!(twin_entries.len(), 1);
        assert_eq!(got[0], twin_entries[0], "{kind:?}: the command's record");
        let command = match &got[0] {
            CaptureEntry::Command(record) => record.clone(),
            CaptureEntry::Host(record) => panic!("expected a command, got {record:?}"),
        };
        let h0 = command.history_start;
        assert_eq!(command.history_end, h0 + 3);
        let host_entry = host_record(&got[1]);
        assert_eq!(host_entry.capture_seq, 2);
        assert_eq!(host_entry.op, HostOp::Action);
        assert_eq!(host_entry.history_start, h0 + 3, "contiguous ranges");
        assert_eq!(host_entry.history_end, h0 + 4);
        assert_eq!(host_entry.processed_tick, 0);
        assert_eq!(host_entry.events.len(), 1);
        assert_eq!(host_entry.events[0].seq, h0 + 4);
        assert_eq!(host_entry.events[0].payload, spawned(3));

        // A holder is disclosed to no session: deliveries equal the twin's.
        let (frames, delivered) = drain(&mut host, peer);
        let (twin_frames, twin_delivered) = drain(&mut twin, twin_peer);
        assert!(!delivered.is_empty());
        assert_eq!(frames, twin_frames, "{kind:?}");
        assert_eq!(delivered, twin_delivered, "{kind:?}");

        let bytes = host.save_checkpoint().expect("saves");
        let loaded = load_checkpoint(&bytes, 2, 0).expect("the checkpoint loads");
        assert_eq!(entries(&loaded), got, "{kind:?}");
    }

    // Control: the same death with a page that journals nothing has one entry.
    let mut plain = bound(&tb3_value(), true, vec![set_page(1, 633)]);
    let peer = bind_peer(&mut plain, Kind::V2);
    peer_smite(&mut plain, peer, Kind::V2, 100);
    assert_eq!(plain.last_capture(), 1);
    assert_eq!(entries(&plain).len(), 1);
}

// ---------------------------------------------------------------------------
// H3 / B-4, B-7, B-8: waits.
// ---------------------------------------------------------------------------

/// `wait 3` reached at tick 0 resumes in tick 3's pass, not 2 or 4; the
/// action's record holds the unbound twin's three envelopes then `Spawned`,
/// and the tick's record holds the holder's `Despawned` alone. Driven once by
/// `advance` and once by the bare `tick()`.
#[test]
fn a_wait_resumes_on_its_tick_and_journals_its_holder() {
    for use_tick in [false, true] {
        let mut host = bound(&tb3_value(), true, vec![wait_page(2, 633, 3)]);
        let mut twin = unbound(&tb3_value(), true);
        kill(&mut host);
        kill(&mut twin);
        assert_eq!(
            host.take_page_runs(),
            vec![run(
                0,
                PageTrigger::HostOperation,
                vec![slice(2, event(0), suspended(3, 3), 1, 1)],
                vec![],
                0,
                0
            )]
        );
        let twin_events = host_record(&entries(&twin)[0]).events.clone();
        let action = newest(&host);
        assert_eq!(action.op, HostOp::Action);
        let mut expected = payloads(&twin_events);
        expected.push(spawned(3));
        assert_eq!(payloads(&action.events), expected);

        let tick = |host: &mut Host, i: u64| {
            if use_tick {
                host.tick().expect("ticks");
                assert_eq!(host.server_tick(), i);
            } else {
                step(host, i);
            }
        };
        for i in 1..=2 {
            tick(&mut host, i);
            assert_eq!(
                host.take_page_runs(),
                vec![],
                "tick {i} (use_tick={use_tick})"
            );
            assert_eq!(quest(&host), Some(u(START)));
        }
        tick(&mut host, 3);
        assert_eq!(
            host.take_page_runs(),
            vec![run(
                3,
                PageTrigger::Tick,
                vec![slice(2, resume(3), SliceOutcome::Completed, 1, 2)],
                vec![entered_done()],
                0,
                0
            )]
        );
        assert_eq!(quest(&host), Some(u(DONE)));
        let record = newest(&host);
        assert_eq!(record.op, HostOp::Tick);
        assert_eq!(payloads(&record.events), vec![despawned(3)]);
        assert_eq!(record.processed_tick, 3);
        assert_eq!(entries(&host).len(), 2);

        // Not again at tick 4, and nothing is recorded.
        tick(&mut host, 4);
        assert_eq!(host.take_page_runs(), vec![]);
        assert_eq!(entries(&host).len(), 2);
    }
}

/// B-8 from a tick pass, and B-4's one record: in real time B dies in tick
/// 1's own events; the page's `wait 2` reached there resumes in tick 3's
/// pass; tick 1's record holds the fight's envelopes then `Spawned`, and
/// tick 3's the `Despawned`, never a second record. Also H7's trigger rule.
#[test]
fn a_real_time_death_runs_in_the_tick_record() {
    // The two zero-event orders of `fight` (host_pause.rs:696-713).
    let fight = |pages: Vec<Value>| {
        let mut host = bound(&rt3_value(), true, pages);
        for action in [
            use_ability(a(), smite(), b()),
            use_ability(c(), strike(), b()),
        ] {
            assert_eq!(host.host_action(&action), Ok(None));
        }
        assert_eq!(host.take_page_runs(), vec![], "orders journal nothing");
        assert_eq!(host.last_capture(), 0);
        host
    };
    let fight_events = vec![
        HistoryEvent::ActionResolved {
            actor: a(),
            target: b(),
            ability: smite(),
            outcome: "critical_success".to_owned(),
            damage: 4_000_000_000,
        },
        HistoryEvent::Died { entity: b() },
        HistoryEvent::OrderEnded { actor: c() },
    ];

    // H7: a page that journals nothing.
    let mut host = fight(vec![set_page(3, 632)]);
    step(&mut host, 1);
    assert_eq!(
        host.take_page_runs(),
        vec![run(
            1,
            PageTrigger::Tick,
            vec![slice(3, event(0), SliceOutcome::Completed, 1, 2)],
            vec![entered_done()],
            0,
            0
        )]
    );
    assert_eq!(quest(&host), Some(u(DONE)));
    let got = entries(&host);
    assert_eq!(got.len(), 1, "no second record");
    let record = host_record(&got[0]);
    assert_eq!(record.op, HostOp::Tick);
    assert_eq!(payloads(&record.events), fight_events);
    // Control: unbound, the same tick records the same envelopes.
    let mut twin = unbound(&rt3_value(), true);
    for action in [
        use_ability(a(), smite(), b()),
        use_ability(c(), strike(), b()),
    ] {
        assert_eq!(twin.host_action(&action), Ok(None));
    }
    step(&mut twin, 1);
    assert_eq!(entries(&twin), got);
    assert_eq!(quest(&twin), Some(u(START)));

    // B-4 and B-8: a page that journals, waiting from a tick pass.
    let mut host = fight(vec![wait_page(4, 632, 2)]);
    step(&mut host, 1);
    assert_eq!(
        host.take_page_runs(),
        vec![run(
            1,
            PageTrigger::Tick,
            vec![slice(4, event(0), suspended(3, 2), 1, 1)],
            vec![],
            0,
            0
        )]
    );
    let got = entries(&host);
    assert_eq!(got.len(), 1, "the pass shares the tick's record");
    let mut expected = fight_events;
    expected.push(spawned(3));
    assert_eq!(payloads(&host_record(&got[0]).events), expected);
    assert_eq!(host_record(&got[0]).op, HostOp::Tick);
    step(&mut host, 2);
    assert_eq!(host.take_page_runs(), vec![]);
    assert_eq!(quest(&host), Some(u(START)));
    step(&mut host, 3);
    assert_eq!(
        host.take_page_runs(),
        vec![run(
            3,
            PageTrigger::Tick,
            vec![slice(4, resume(3), SliceOutcome::Completed, 1, 2)],
            vec![entered_done()],
            0,
            0
        )]
    );
    assert_eq!(quest(&host), Some(u(DONE)));
    let record = newest(&host);
    assert_eq!(record.op, HostOp::Tick);
    assert_eq!(payloads(&record.events), vec![despawned(3)]);
    assert_eq!(entries(&host).len(), 2);
}

// ---------------------------------------------------------------------------
// H4 / B-9: saves and loads.
// ---------------------------------------------------------------------------

fn identity() -> SaveIdentity {
    SaveIdentity {
        campaign_id: u(700),
        campaign_version: "1.0.0".to_owned(),
    }
}

/// `CARGO_TARGET_TMPDIR/crpg-server/host_pages_contract`, emptied first.
fn case_dir(case: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("crpg-server")
        .join("host_pages_contract")
        .join(case);
    match fs::remove_dir_all(&dir) {
        Ok(()) => {}
        Err(e) if e.kind() == ErrorKind::NotFound => {}
        Err(e) => panic!("cannot clear {}: {e}", dir.display()),
    }
    fs::create_dir_all(&dir).expect("creates the case directory");
    dir
}

/// A save taken mid-wait and loaded under a new incarnation, then rebound to
/// an identically built interpreter, continues exactly as the uninterrupted
/// host; the same load without a rebind runs no pass (hash differs, quest
/// stays `S`). Saving after the resume tick matches too. Fails if the
/// holder, its countdown or the resumed page differs, or if the binding
/// survives the load.
#[test]
fn save_and_load_mid_wait_match_an_uninterrupted_host() {
    let dir = case_dir("mid_wait");
    let make = || {
        let mut host = bound(&tb3_value(), true, vec![wait_page(2, 633, 3)]);
        kill(&mut host);
        host
    };
    let mut x = make();
    for i in 1..=6 {
        step(&mut x, i);
    }
    assert_eq!(quest(&x), Some(u(DONE)));

    // Y: saved after `saved` steps, loaded at 50 * saved, rebound or not.
    let reload = |saved: u64, rebind: bool, name: &str| {
        let mut y = make();
        for i in 1..=saved {
            step(&mut y, i);
        }
        let path = dir.join(name);
        save_host_file(&path, &y, &identity()).expect("saves");
        drop(y);
        let loaded = load_host_file(&path, &identity(), 2, 50 * saved).expect("loads");
        let mut host = loaded.host;
        assert!(!host.event_pages_bound(), "a loaded host is unbound");
        if rebind {
            host.bind_event_pages(build(vec![wait_page(2, 633, 3)]), Limits::DEFAULT)
                .expect("rebinds");
            assert!(host.event_pages_bound());
        }
        host.unpause(50 * saved).expect("unpauses");
        host
    };

    let mut y = reload(2, true, "y2.save");
    let mut reference = make();
    for i in 1..=2 {
        step(&mut reference, i);
    }
    assert_eq!(y.authority_hash(), reference.authority_hash());
    let mut x_replay = make();
    for i in 1..=2 {
        step(&mut x_replay, i);
    }
    for i in 3..=6 {
        step(&mut y, i);
        step(&mut x_replay, i);
        assert_eq!(y.authority_hash(), x_replay.authority_hash(), "step {i}");
        if i >= 3 {
            assert_eq!(quest(&y), Some(u(DONE)), "step {i}");
        }
    }
    let runs = y.take_page_runs();
    assert_eq!(
        runs,
        vec![run(
            3,
            PageTrigger::Tick,
            vec![slice(2, resume(3), SliceOutcome::Completed, 1, 2)],
            vec![entered_done()],
            0,
            0
        )]
    );

    // Control: saved at step 3 (after the resume) instead.
    let mut y3 = reload(3, true, "y3.save");
    let mut x3 = make();
    for i in 1..=3 {
        step(&mut x3, i);
    }
    assert_eq!(y3.authority_hash(), x3.authority_hash());
    for i in 4..=6 {
        step(&mut y3, i);
        step(&mut x3, i);
        assert_eq!(y3.authority_hash(), x3.authority_hash(), "step {i}");
    }

    // Control: loaded at step 2 and not rebound runs no pass.
    let mut unrebound = reload(2, false, "y2-unbound.save");
    let mut reference = make();
    for i in 1..=3 {
        step(&mut reference, i);
    }
    step(&mut unrebound, 3);
    assert_ne!(unrebound.authority_hash(), reference.authority_hash());
    assert_eq!(quest(&unrebound), Some(u(START)));
    assert_eq!(unrebound.take_page_runs(), vec![]);
}

/// B-1, B-9: `Host::new`, `from_history` and `load_checkpoint` start unbound;
/// binding changes neither the authority hash nor a checkpoint byte; the
/// loaded host rebound with an interpreter built from the same inputs
/// continues as the original.
#[test]
fn every_constructor_starts_unbound_and_binding_changes_no_byte() {
    let new = Host::new(1, config(), 0).expect("new");
    assert!(!new.event_pages_bound());
    let wrapped = unbound(&tb3_value(), true);
    assert!(!wrapped.event_pages_bound());

    let mut host = Host::new(1, config(), 0).expect("new");
    let hash = host.authority_hash();
    let bytes = host.save_checkpoint().expect("saves");
    assert_eq!(
        host.bind_event_pages(build(vec![set_page(1, 633)]), Limits::DEFAULT),
        Ok(())
    );
    assert!(host.event_pages_bound());
    assert_eq!(host.authority_hash(), hash);
    assert_eq!(host.save_checkpoint().expect("saves"), bytes);

    let mut bound_host = bound(&tb3_value(), true, vec![wait_page(2, 633, 3)]);
    kill(&mut bound_host);
    let checkpoint = bound_host.save_checkpoint().expect("saves");
    let mut loaded = load_checkpoint(&checkpoint, 2, 0).expect("loads");
    assert!(!loaded.event_pages_bound(), "a loaded host is unbound");
    assert_eq!(loaded.take_page_runs(), vec![]);
    assert_eq!(quest(&loaded), Some(u(START)));
}

// ---------------------------------------------------------------------------
// H5 / B-9: replay.
// ---------------------------------------------------------------------------

/// Two hosts bound alike before their first call and given the same calls
/// have equal authority, capture entries and runs after every call, and equal
/// checkpoint bytes at the end; the unbound twin differs after the kill.
#[test]
fn a_replay_reproduces_the_pages() {
    let make = || bound(&tb3_value(), true, vec![wait_page(2, 633, 3)]);
    let mut x = make();
    let mut z = make();
    let mut plain = unbound(&tb3_value(), true);
    kill(&mut x);
    kill(&mut z);
    kill(&mut plain);
    assert_eq!(x.authority_hash(), z.authority_hash());
    assert_eq!(entries(&x), entries(&z));
    let runs = x.take_page_runs();
    assert_eq!(runs, z.take_page_runs());
    assert_eq!(runs.len(), 1);
    assert_ne!(x.authority_hash(), plain.authority_hash());
    for i in 1..=6 {
        step(&mut x, i);
        step(&mut z, i);
        assert_eq!(x.authority_hash(), z.authority_hash(), "step {i}");
        assert_eq!(entries(&x), entries(&z), "step {i}");
        assert_eq!(x.take_page_runs(), z.take_page_runs(), "step {i}");
    }
    assert_eq!(
        x.save_checkpoint().expect("saves"),
        z.save_checkpoint().expect("saves")
    );
}

// ---------------------------------------------------------------------------
// H6 / B-11.
// ---------------------------------------------------------------------------

/// A host bound to an interpreter with no pages behaves byte for byte as the
/// unbound one: authority, capture entries after every call, and checkpoint
/// bytes at the end; only its runs differ (every death is handed in and no
/// page matches). Fails if any byte differs.
#[test]
fn a_campaign_with_no_pages_behaves_exactly_as_today() {
    let mut plain = unbound(&tb3_value(), true);
    let mut empty = bound(&tb3_value(), true, vec![]);
    let same = |plain: &Host, empty: &Host, what: &str| {
        assert_eq!(plain.authority_hash(), empty.authority_hash(), "{what}");
        assert_eq!(entries(plain), entries(empty), "{what}");
    };
    kill(&mut plain);
    kill(&mut empty);
    same(&plain, &empty, "kill");
    for i in 1..=5 {
        step(&mut plain, i);
        step(&mut empty, i);
        same(&plain, &empty, &format!("step {i}"));
    }
    for host in [&mut plain, &mut empty] {
        let outcome = host.host_action(&use_ability(b(), smite(), a()));
        assert!(matches!(outcome, Ok(Some(_))), "{outcome:?}");
    }
    same(&plain, &empty, "second kill");
    assert_eq!(
        plain.save_checkpoint().expect("saves"),
        empty.save_checkpoint().expect("saves")
    );
    assert_eq!(plain.take_page_runs(), vec![]);
    assert_eq!(
        empty.take_page_runs(),
        vec![
            empty_run(0, PageTrigger::HostOperation),
            empty_run(5, PageTrigger::HostOperation)
        ]
    );
}

// ---------------------------------------------------------------------------
// H8 / B-10: faults, budgets, the cap.
// ---------------------------------------------------------------------------

/// A quest the history never started: the page's `set` is refused by the
/// quest rules, which is a fault in the run (and nothing else): the kill
/// still succeeds, nothing is retried by later ticks, and a faulted resume
/// ends its holder (its `Despawned` in the tick record). Fails if a fault is
/// an error, is retried, or leaves a holder.
#[test]
fn faults_are_reported_not_retried() {
    // (a) The quest is not started: `QuestMoveRefused { from: None }`.
    let refused = |node: u128| {
        SliceOutcome::Faulted(Fault::QuestMoveRefused {
            node: u(node),
            quest: u(QUEST),
            from: None,
            to: u(DONE),
        })
    };
    let mut host = bound(&tb3_value(), false, vec![set_page(1, 633)]);
    kill(&mut host);
    assert_eq!(
        host.take_page_runs(),
        vec![run(
            0,
            PageTrigger::HostOperation,
            vec![slice(1, event(0), refused(101), 1, 2)],
            vec![],
            0,
            0
        )]
    );
    assert_eq!(quest(&host), None);
    for i in 1..=3 {
        step(&mut host, i);
        assert_eq!(host.take_page_runs(), vec![], "tick {i}");
    }
    assert_eq!(quest(&host), None);

    // (b) A fault on the resume: the holder is despawned in the tick record.
    let mut host = bound(&tb3_value(), false, vec![wait_page(4, 633, 1)]);
    kill(&mut host);
    assert_eq!(
        host.take_page_runs(),
        vec![run(
            0,
            PageTrigger::HostOperation,
            vec![slice(4, event(0), suspended(3, 1), 1, 1)],
            vec![],
            0,
            0
        )]
    );
    step(&mut host, 1);
    assert_eq!(
        host.take_page_runs(),
        vec![run(
            1,
            PageTrigger::Tick,
            vec![slice(4, resume(3), refused(102), 1, 2)],
            vec![],
            0,
            0
        )]
    );
    let record = newest(&host);
    assert_eq!(record.op, HostOp::Tick);
    assert_eq!(payloads(&record.events), vec![despawned(3)]);
    step(&mut host, 2);
    assert_eq!(host.take_page_runs(), vec![]);
    assert_eq!(entries(&host).len(), 2, "no later record");
}

/// The cap counts per pass: with `Limits::lowered(1024, 100_000, 1)` and two
/// matching pages one slice runs and one firing is skipped (and the quest is
/// still set by the first); the default limits run both.
#[test]
fn the_slice_cap_skips_firings_and_the_default_does_not() {
    let pages = || vec![set_page(1, 633), set_page(5, 633)];
    let mut host = unbound(&tb3_value(), true);
    host.bind_event_pages(
        build(pages()),
        Limits::lowered(1024, 100_000, 1).expect("lowered"),
    )
    .expect("binds");
    kill(&mut host);
    assert_eq!(
        host.take_page_runs(),
        vec![run(
            0,
            PageTrigger::HostOperation,
            vec![slice(1, event(0), SliceOutcome::Completed, 1, 2)],
            vec![entered_done()],
            1,
            0
        )]
    );
    assert_eq!(quest(&host), Some(u(DONE)));

    let mut host = bound(&tb3_value(), true, pages());
    kill(&mut host);
    assert_eq!(
        host.take_page_runs(),
        vec![run(
            0,
            PageTrigger::HostOperation,
            vec![
                slice(1, event(0), SliceOutcome::Completed, 1, 2),
                slice(5, event(0), SliceOutcome::Completed, 1, 2)
            ],
            vec![entered_done()],
            0,
            0
        )]
    );
}

/// The 256-slice default cap, at its boundary: 256 matching pages all run
/// and 257 skip exactly one (the highest id); a pass that spawns 256 holders
/// journals 256 `Spawned` envelopes in one record, and the next tick's pass
/// resumes all 256 in ascending entity order and journals 256 `Despawned`
/// (cap exactly met, none deferred). Fails if the cap is off by one, the
/// skipped count is wrong, or the journal of a full pass is mishandled.
#[test]
fn the_default_cap_is_256_slices_per_pass() {
    for pages_count in [256u128, 257] {
        let pages: Vec<Value> = (1..=pages_count)
            .map(|id| {
                page(
                    id,
                    633,
                    vec![wait_node(10_000 + 2 * id, 1), set_node(10_001 + 2 * id)],
                    vec![next_edge(10_000 + 2 * id, 10_001 + 2 * id)],
                )
            })
            .collect();
        let mut host = bound(&tb3_value(), true, pages);
        kill(&mut host);
        let mut runs = host.take_page_runs();
        assert_eq!(runs.len(), 1);
        let first = runs.remove(0);
        assert_eq!(first.tick, 0);
        assert_eq!(first.trigger, PageTrigger::HostOperation);
        assert_eq!(first.report.slices.len(), 256, "{pages_count} pages");
        assert_eq!(
            first.report.skipped_firings,
            usize::try_from(pages_count - 256).expect("small"),
            "{pages_count} pages"
        );
        assert_eq!(first.report.deferred_resumes, 0);
        for (i, report) in first.report.slices.iter().enumerate() {
            let holder = u32::try_from(3 + i).expect("small");
            assert_eq!(report.graph, u(1 + i as u128), "ascending page id");
            assert_eq!(report.cause, event(0));
            assert_eq!(report.outcome, suspended(holder, 1));
        }
        let record = newest(&host);
        assert_eq!(record.events.len(), 3 + 256);
        for (i, envelope) in record.events[3..].iter().enumerate() {
            assert_eq!(
                envelope.payload,
                spawned(3 + u32::try_from(i).expect("small"))
            );
        }

        step(&mut host, 1);
        let mut runs = host.take_page_runs();
        assert_eq!(runs.len(), 1);
        let second = runs.remove(0);
        assert_eq!(second.tick, 1);
        assert_eq!(second.trigger, PageTrigger::Tick);
        assert_eq!(second.report.slices.len(), 256);
        assert_eq!(second.report.skipped_firings, 0);
        assert_eq!(second.report.deferred_resumes, 0);
        for (i, report) in second.report.slices.iter().enumerate() {
            let holder = u32::try_from(3 + i).expect("small");
            assert_eq!(report.cause, resume(holder), "ascending entity id");
            assert_eq!(report.outcome, SliceOutcome::Completed);
        }
        assert_eq!(quest(&host), Some(u(DONE)));
        let record = newest(&host);
        assert_eq!(record.op, HostOp::Tick);
        assert_eq!(record.events.len(), 256);
        assert_eq!(record.events[0].payload, despawned(3));
        assert_eq!(record.events[255].payload, despawned(258));
        let reloaded = load_checkpoint(&host.save_checkpoint().expect("saves"), 2, 0)
            .expect("a full pass's records load");
        assert_eq!(entries(&reloaded), entries(&host));
    }
}

/// Holders left at the cap are deferred, reported, and resume in the next
/// pass of any kind: with one slice per pass, A's death (a non-tick pass) starts
/// a second holder but resumes none (one due holder is deferred); the next
/// tick pass resumes the older holder (one deferred), the one after the
/// other. Each pass has its own count (the cap is per pass, not per tick).
#[test]
fn deferred_holders_resume_in_later_passes() {
    let pages = vec![
        page(
            1,
            633,
            vec![wait_node(101, 0), set_node(102)],
            vec![next_edge(101, 102)],
        ),
        page(
            2,
            631,
            vec![wait_node(201, 0), set_node(202)],
            vec![next_edge(201, 202)],
        ),
    ];
    let mut host = unbound(&tb3_value(), true);
    host.bind_event_pages(
        build(pages),
        Limits::lowered(1024, 100_000, 1).expect("lowered"),
    )
    .expect("binds");
    kill(&mut host);
    assert_eq!(
        host.take_page_runs(),
        vec![run(
            0,
            PageTrigger::HostOperation,
            vec![slice(1, event(0), suspended(3, 0), 1, 1)],
            vec![],
            0,
            0
        )]
    );
    let outcome = host.host_action(&use_ability(b(), smite(), a()));
    assert!(matches!(outcome, Ok(Some(_))), "{outcome:?}");
    assert_eq!(
        host.take_page_runs(),
        vec![run(
            0,
            PageTrigger::HostOperation,
            vec![slice(2, event(0), suspended(4, 0), 1, 1)],
            vec![],
            0,
            1
        )]
    );
    assert_eq!(quest(&host), Some(u(START)));
    step(&mut host, 1);
    assert_eq!(
        host.take_page_runs(),
        vec![run(
            1,
            PageTrigger::Tick,
            vec![slice(1, resume(3), SliceOutcome::Completed, 1, 2)],
            vec![entered_done()],
            0,
            1
        )]
    );
    assert_eq!(quest(&host), Some(u(DONE)));
    step(&mut host, 2);
    assert_eq!(
        host.take_page_runs(),
        vec![run(
            2,
            PageTrigger::Tick,
            vec![slice(2, resume(4), SliceOutcome::Completed, 1, 2)],
            vec![],
            0,
            0
        )]
    );
    step(&mut host, 3);
    assert_eq!(host.take_page_runs(), vec![]);
}

// ---------------------------------------------------------------------------
// H9 / B-1, B-3, B-12: binding, retention, the quest read.
// ---------------------------------------------------------------------------

/// `bind_event_pages`: `Ok` on an open host, `Err(Closed)` after `shutdown`
/// with nothing changed (the binding and the quest read stay); rebinding
/// replaces the interpreter and keeps the run queue; `take_page_runs` drains.
#[test]
fn binding_rules_and_the_run_queue() {
    let mut host = Host::new(1, config(), 0).expect("new");
    assert!(!host.event_pages_bound());
    assert_eq!(
        host.bind_event_pages(build(vec![]), Limits::DEFAULT),
        Ok(())
    );
    assert!(host.event_pages_bound());

    // Rebinding replaces: G1 then the empty set; the kill then has no slices.
    let mut host = unbound(&tb3_value(), true);
    host.bind_event_pages(build(vec![set_page(1, 633)]), Limits::DEFAULT)
        .expect("binds");
    host.bind_event_pages(build(vec![]), Limits::DEFAULT)
        .expect("rebinds");
    kill(&mut host);
    assert_eq!(quest(&host), Some(u(START)));
    assert_eq!(
        host.take_page_runs(),
        vec![empty_run(0, PageTrigger::HostOperation)]
    );
    assert_eq!(host.take_page_runs(), vec![], "a drain empties the queue");

    // Rebinding keeps the kept runs.
    let mut host = bound(&tb3_value(), true, vec![set_page(1, 633)]);
    kill(&mut host);
    host.bind_event_pages(build(vec![]), Limits::DEFAULT)
        .expect("rebinds");
    let runs = host.take_page_runs();
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].report.slices.len(), 1);

    // A closed host refuses with nothing changed; the quest read still works.
    let mut host = bound(&tb3_value(), true, vec![set_page(1, 633)]);
    let hash = host.authority_hash();
    assert_eq!(host.shutdown().len(), 0);
    assert_eq!(
        host.bind_event_pages(build(vec![]), Limits::DEFAULT),
        Err(HostError::Closed)
    );
    assert!(host.event_pages_bound(), "the old binding is untouched");
    assert_eq!(host.authority_hash(), hash);
    assert_eq!(quest(&host), Some(u(START)));
    let mut fresh = Host::new(1, config(), 0).expect("new");
    assert_eq!(fresh.shutdown().len(), 0);
    assert_eq!(
        fresh.bind_event_pages(build(vec![]), Limits::DEFAULT),
        Err(HostError::Closed)
    );
    assert!(!fresh.event_pages_bound());
    assert_eq!(fresh.quest_state(u(QUEST)), None);
}

/// B-12: `quest_state` is the authority's own read (equal to the history
/// inside the checkpoint), `None` for a quest never started, and moves with
/// the pages; a quest the history started is read on an unbound host too.
#[test]
fn quest_state_reads_the_hosts_history() {
    let mut host = bound(&tb3_value(), true, vec![set_page(1, 633)]);
    assert_eq!(quest(&host), Some(u(START)));
    kill(&mut host);
    assert_eq!(quest(&host), Some(u(DONE)));
    let from_checkpoint = checkpoint_history(&host);
    assert_eq!(from_checkpoint.world().quest_state(u(QUEST)), Some(u(DONE)));
    assert_eq!(quest(&host), from_checkpoint.world().quest_state(u(QUEST)));
    assert_eq!(
        host.quest_state(u(99)),
        None,
        "control: a quest never started"
    );
    // Reading changes nothing.
    let hash = host.authority_hash();
    let _ = host.quest_state(u(QUEST));
    assert_eq!(host.authority_hash(), hash);

    let plain = unbound(&tb3_value(), true);
    assert_eq!(quest(&plain), Some(u(START)));
    let none = unbound(&tb3_value(), false);
    assert_eq!(quest(&none), None);
}

/// `MAX_PAGE_RUNS` is 64 and keeps the newest runs: a page that waits
/// forever (`wait 0` cycling) gives one run per pass; after the kill and 64
/// ticks the queue holds exactly ticks 1..=64 (the tick-0 run is the oldest,
/// dropped), and a second drain is empty. Fails if the tick-0 run is kept or
/// a run is lost below the bound.
#[test]
fn the_run_queue_keeps_the_newest_64() {
    assert_eq!(MAX_PAGE_RUNS, 64);
    let cycle = page(
        6,
        633,
        vec![wait_node(101, 0), wait_node(102, 0)],
        vec![next_edge(101, 102), next_edge(102, 101)],
    );
    let mut host = bound(&tb3_value(), true, vec![cycle]);
    kill(&mut host);
    for i in 1..=64 {
        step(&mut host, i);
    }
    let runs = host.take_page_runs();
    assert_eq!(runs.len(), MAX_PAGE_RUNS);
    for (i, kept) in runs.iter().enumerate() {
        let tick = 1 + i as u64;
        assert_eq!(
            *kept,
            run(
                tick,
                PageTrigger::Tick,
                vec![slice(6, resume(3), suspended(3, 0), 1, 1)],
                vec![],
                0,
                0
            )
        );
    }
    assert_eq!(host.take_page_runs(), vec![]);

    // Below the bound nothing is lost: 63 ticks keep the tick-0 run too.
    let cycle = page(
        6,
        633,
        vec![wait_node(101, 0), wait_node(102, 0)],
        vec![next_edge(101, 102), next_edge(102, 101)],
    );
    let mut host = bound(&tb3_value(), true, vec![cycle]);
    kill(&mut host);
    for i in 1..=63 {
        step(&mut host, i);
    }
    let runs = host.take_page_runs();
    assert_eq!(runs.len(), 64);
    assert_eq!(runs[0].tick, 0);
    assert_eq!(runs[0].trigger, PageTrigger::HostOperation);
    assert_eq!(runs[63].tick, 63);
}

// ---------------------------------------------------------------------------
// B-9: an unbound host runs no pass.
// ---------------------------------------------------------------------------

/// Deaths an unbound host commits are never handed to pages (binding later
/// does not replay them), and a due holder stays due until a bound tick
/// resumes it.
#[test]
fn an_unbound_host_runs_no_pass() {
    // A death committed unbound is not seen by a later binding.
    let mut host = unbound(&tb3_value(), true);
    kill(&mut host);
    host.bind_event_pages(build(vec![set_page(1, 633)]), Limits::DEFAULT)
        .expect("binds");
    step(&mut host, 1);
    assert_eq!(host.take_page_runs(), vec![]);
    assert_eq!(quest(&host), Some(u(START)));

    // A due holder in the history stays due unbound, then resumes bound.
    let mut history = history_with(&tb3_value(), true);
    let holder = history
        .spawn_continuation(ScriptContinuation {
            graph: u(2),
            node: u(101),
            remaining: 0,
        })
        .expect("spawns");
    assert_eq!(holder, eid(3));
    history
        .acknowledge(history.last_sequence())
        .expect("acknowledges");
    let mut host = Host::from_history(history, config(), 0).expect("wraps");
    step(&mut host, 1);
    step(&mut host, 2);
    assert_eq!(quest(&host), Some(u(START)));
    host.bind_event_pages(build(vec![wait_page(2, 633, 3)]), Limits::DEFAULT)
        .expect("binds");
    step(&mut host, 3);
    assert_eq!(
        host.take_page_runs(),
        vec![run(
            3,
            PageTrigger::Tick,
            vec![slice(2, resume(3), SliceOutcome::Completed, 1, 2)],
            vec![entered_done()],
            0,
            0
        )]
    );
    assert_eq!(quest(&host), Some(u(DONE)));
    assert_eq!(payloads(&newest(&host).events), vec![despawned(3)]);
}

// ---------------------------------------------------------------------------
// H11 / B-7, B-8: paused hosts.
// ---------------------------------------------------------------------------

/// A paused host runs command and host-action passes and no tick pass; a due
/// holder resumes only in a pass that has events (a non-tick pass with a
/// death) or in a tick; a quiet host action with a due holder runs no pass.
#[test]
fn paused_hosts_run_command_and_action_passes_but_no_tick_pass() {
    // (a) A holder suspended while paused; no tick pass until unpaused.
    let mut host = bound(&tb3_value(), true, vec![wait_page(2, 633, 3)]);
    host.pause(0).expect("pauses");
    kill(&mut host);
    assert_eq!(
        host.take_page_runs(),
        vec![run(
            0,
            PageTrigger::HostOperation,
            vec![slice(2, event(0), suspended(3, 3), 1, 1)],
            vec![],
            0,
            0
        )]
    );
    for i in 1..=6 {
        let advanced = host.advance(50 * i).expect("advances");
        assert!(!advanced.ticked, "advance {i}");
        assert_eq!(host.server_tick(), 0);
        assert_eq!(host.take_page_runs(), vec![]);
        assert_eq!(quest(&host), Some(u(START)));
    }
    host.unpause(300).expect("unpauses");
    for (i, now) in [(1u64, 350u64), (2, 400), (3, 450)] {
        let advanced = host.advance(now).expect("advances");
        assert!(advanced.ticked);
        assert_eq!(host.server_tick(), i);
        let runs = host.take_page_runs();
        if i < 3 {
            assert_eq!(runs, vec![], "tick {i}");
        } else {
            assert_eq!(
                runs,
                vec![run(
                    3,
                    PageTrigger::Tick,
                    vec![slice(2, resume(3), SliceOutcome::Completed, 1, 2)],
                    vec![entered_done()],
                    0,
                    0
                )]
            );
        }
    }
    assert_eq!(quest(&host), Some(u(DONE)));

    // (b) A peer smite on a paused host still runs its pass.
    let mut host = bound(&tb3_value(), true, vec![set_page(1, 633)]);
    let peer = bind_peer(&mut host, Kind::V2);
    host.pause(0).expect("pauses");
    peer_smite(&mut host, peer, Kind::V2, 100);
    assert_eq!(
        host.take_page_runs(),
        vec![run(
            0,
            PageTrigger::PeerCommand,
            vec![slice(1, event(0), SliceOutcome::Completed, 1, 2)],
            vec![entered_done()],
            0,
            0
        )]
    );
    assert_eq!(quest(&host), Some(u(DONE)));

    // (c) A `wait 0` holder resumes in the next non-tick pass with a death.
    let page8 = |ticks: u64| wait_page(8, 633, ticks);
    let mut host = bound(&tb3_value(), true, vec![page8(0)]);
    host.pause(0).expect("pauses");
    kill(&mut host);
    assert_eq!(
        host.take_page_runs(),
        vec![run(
            0,
            PageTrigger::HostOperation,
            vec![slice(8, event(0), suspended(3, 0), 1, 1)],
            vec![],
            0,
            0
        )]
    );
    assert_eq!(quest(&host), Some(u(START)));
    let outcome = host.host_action(&use_ability(b(), smite(), a()));
    assert!(matches!(outcome, Ok(Some(_))), "{outcome:?}");
    assert_eq!(
        host.take_page_runs(),
        vec![run(
            0,
            PageTrigger::HostOperation,
            vec![slice(8, resume(3), SliceOutcome::Completed, 1, 2)],
            vec![entered_done()],
            0,
            0
        )]
    );
    assert_eq!(quest(&host), Some(u(DONE)));
    let record = newest(&host);
    assert_eq!(record.op, HostOp::Action);
    assert_eq!(
        record.events.last().expect("events").payload,
        despawned(3),
        "the pass's Despawned ends the action's record"
    );

    // Control: `wait 1` is not due, so the second run has no slices.
    let mut host = bound(&tb3_value(), true, vec![page8(1)]);
    host.pause(0).expect("pauses");
    kill(&mut host);
    host.take_page_runs();
    let outcome = host.host_action(&use_ability(b(), smite(), a()));
    assert!(matches!(outcome, Ok(Some(_))), "{outcome:?}");
    assert_eq!(
        host.take_page_runs(),
        vec![empty_run(0, PageTrigger::HostOperation)]
    );
    assert_eq!(quest(&host), Some(u(START)));
}

/// B-3 / Reading 5: quiet passes do not run. A due holder alone does not
/// start a pass after a host action or a command with no death: no run is
/// kept, no record added, and the holder waits for the tick.
#[test]
fn quiet_passes_do_not_run() {
    let mut host = bound(&tb3_value(), true, vec![wait_page(8, 633, 0)]);
    kill(&mut host);
    assert_eq!(host.take_page_runs().len(), 1);
    let captured = host.last_capture();
    // B ends its turn: no death, a due holder: no pass.
    assert_eq!(host.host_action(&end(b())), Ok(None));
    assert_eq!(host.take_page_runs(), vec![]);
    assert_eq!(quest(&host), Some(u(START)));
    assert_eq!(
        host.last_capture(),
        captured + 1,
        "only the action's record"
    );
    let record = newest(&host);
    assert_eq!(record.events.len(), 1);
    assert!(matches!(
        record.events[0].payload,
        HistoryEvent::TurnStarted { .. }
    ));
    // The tick resumes it.
    step(&mut host, 1);
    assert_eq!(host.take_page_runs().len(), 1);
    assert_eq!(quest(&host), Some(u(DONE)));
}

// ---------------------------------------------------------------------------
// B-6 and the Errors table.
// ---------------------------------------------------------------------------

/// `n` host actions ending turns A, B, C, A, ... (each one record).
fn fill_captures(host: &mut Host, count: usize) {
    for i in 0..count {
        let actor = eid(u32::try_from(i % 3).expect("small"));
        assert_eq!(host.host_action(&end(actor)), Ok(None), "action {i}");
    }
    assert_eq!(host.last_capture(), count as u64);
}

/// B-6: a bound `tick` with no room for a record is `Err(CaptureFull)` with
/// nothing changed, where the unbound turn-based tick is `Ok`; one record
/// short of full both tick. Also a bound host with no pages reserves too.
#[test]
fn a_bound_tick_reserves_a_record() {
    for pages in [vec![set_page(1, 633)], vec![]] {
        let mut host = bound(&tb3_value(), true, pages);
        let mut twin = unbound(&tb3_value(), true);
        fill_captures(&mut host, 4095);
        fill_captures(&mut twin, 4095);
        // One record of room left: both tick.
        let mut spare = bound(&tb3_value(), true, vec![]);
        fill_captures(&mut spare, 4095);
        assert_eq!(spare.tick(), Ok(()));
        assert_eq!(spare.server_tick(), 1);

        fill_captures_one_more(&mut host);
        fill_captures_one_more(&mut twin);
        let hash = host.authority_hash();
        assert_eq!(host.last_capture(), 4096);
        assert_eq!(host.tick(), Err(HostError::CaptureFull));
        assert_eq!(host.server_tick(), 0, "nothing changed");
        assert_eq!(host.authority_hash(), hash);
        assert_eq!(host.take_page_runs(), vec![]);
        // Control: the unbound turn-based tick reserves nothing.
        assert_eq!(twin.tick(), Ok(()));
        assert_eq!(twin.server_tick(), 1);
        // Room again after an acknowledgement.
        host.acknowledge_captures(1).expect("acks");
        assert_eq!(host.tick(), Ok(()));
        assert_eq!(host.server_tick(), 1);
    }
}

/// The 4096th host action of `fill_captures`, so the 4095 case can be kept
/// beside it.
fn fill_captures_one_more(host: &mut Host) {
    let actor = eid(u32::try_from(4095 % 3).expect("small"));
    assert_eq!(host.host_action(&end(actor)), Ok(None));
}

/// B-6, Errors: a bound host admits a command only with room for two
/// records. With 4094 retained captures a command is applied; with 4095 the
/// bound command stays staged (the unbound twin's is applied) and is
/// admitted after an acknowledgement frees room. Fails if the bound check is
/// off by one, or if the staged command is lost.
#[test]
fn a_bound_command_needs_room_for_two_records() {
    let end_for = |captures: usize| -> (u64, u64) {
        // The head after `captures` ends is `captures % 3`; actor n(index+1).
        let head = captures % 3;
        (head as u64 + 1, head as u64)
    };
    for (captures, bound_applies) in [(4094usize, true), (4095, false)] {
        let mut host = bound(&tb3_value(), true, vec![set_page(1, 633)]);
        let mut twin = unbound(&tb3_value(), true);
        fill_captures(&mut host, captures);
        fill_captures(&mut twin, captures);
        let peer = bind_peer(&mut host, Kind::V2);
        let twin_peer = bind_peer(&mut twin, Kind::V2);
        let (net, _) = end_for(captures);
        let summary = send_summary(&mut host, peer, Kind::V2, 1, net, Body::EndTurn, 100);
        let twin_summary = send_summary(&mut twin, twin_peer, Kind::V2, 1, net, Body::EndTurn, 100);
        assert_eq!(twin_summary.applied, 1, "control: the unbound twin applies");
        assert_eq!(twin.last_capture(), captures as u64 + 1);
        if bound_applies {
            assert_eq!(summary.applied, 1, "{captures} captures");
            assert_eq!(summary.backpressured, 0);
            assert_eq!(host.last_capture(), captures as u64 + 1);
        } else {
            assert_eq!(summary.admitted, 0, "{captures} captures");
            assert_eq!(summary.backpressured, 1);
            assert!(summary.results[0].retained_in_ingress);
            assert_eq!(host.last_capture(), captures as u64, "nothing recorded");
            assert_eq!(host.executions(), 0);
            // Room appears: the same staged command is then admitted.
            host.acknowledge_captures(1).expect("acks");
            let again = host.pump(200).expect("pumps");
            assert_eq!(again.applied, 1);
            assert_eq!(host.last_capture(), captures as u64 + 1);
        }
    }
}

/// `Host` stays `Send` (the v4 embedding moves it onto the runner thread),
/// bound or not.
#[test]
fn a_bound_host_is_send() {
    fn is_send<T: Send>() {}
    is_send::<Host>();
    is_send::<PageRun>();
    let mut host = bound(&tb3_value(), true, vec![set_page(1, 633)]);
    let handle = std::thread::spawn(move || {
        kill(&mut host);
        host
    });
    let mut host = handle.join().expect("the host moves between threads");
    assert_eq!(quest(&host), Some(u(DONE)));
    assert_eq!(host.take_page_runs().len(), 1);
}

/// Reading 11 / H13: `pages.rs` would be fenced by `run_source_rules`; the
/// observable half is that a bound host is deterministic: two hosts bound
/// alike agree after each call (no wall clock, no hash order).
#[test]
fn bound_hosts_with_many_pages_agree() {
    let make = || {
        let pages: Vec<Value> = (1..=40)
            .map(|id| {
                if id % 2 == 0 {
                    wait_page(id, 633, u64::try_from(id % 5).expect("small"))
                } else {
                    set_page(id, 632)
                }
            })
            .collect();
        bound(&tb3_value(), true, pages)
    };
    let mut x = make();
    let mut y = make();
    kill(&mut x);
    kill(&mut y);
    for i in 1..=6 {
        step(&mut x, i);
        step(&mut y, i);
        assert_eq!(x.authority_hash(), y.authority_hash());
        assert_eq!(entries(&x), entries(&y));
    }
    assert_eq!(x.take_page_runs(), y.take_page_runs());
}

/// Reading 22(1): `src/host/pages.rs`, with `//` comments stripped, names none
/// of the tokens `run_source_rules.rs` fences (`FENCED`), nor `HashMap` or
/// `HashSet`. Control: the stripped text contains `run_script`, so the file
/// is the real pass.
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
        assert!(!stripped.contains(token), "pages.rs names {token}");
    }
}
