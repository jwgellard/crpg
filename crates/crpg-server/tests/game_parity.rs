//! T196h contract tests: `game_parity`, server half (`tasks/T196.md` H-1–H-3,
//! H1–H4, ADR-0039 A3.9, AT16).
//!
//! Proves that the same compiled campaign (`tests/fixtures/game_parity`), the
//! same scripted hero commands and the same manual clock end identically on the
//! embedded hosting (`LocalHost`) and on the dedicated hosting (`QuicHosting`
//! over loopback), with three controls that must diverge.

#[path = "support/definition.rs"]
mod definition;
#[path = "support/quic_host_rig.rs"]
mod rig;

use std::fs;
use std::num::{NonZeroU64, NonZeroUsize};
use std::path::{Path, PathBuf};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crpg_core::{EntityId, Ulid};
use crpg_game::{GameDefinition, SourcePath};
use crpg_net::codec_v2;
use crpg_net::protocol::{IntentBody, IntentFrame, NetId, ReceiptStatus, LANE_COMBAT};
use crpg_net::protocol_v2::DeltaOp;
use crpg_net::protocol_v3::PauseReason;
use crpg_net::transport::Transport;
use crpg_net_quic::{
    Channel, ClientLimits, CloseReason, ConnectError, Framing, Hello, QuicClient, QuicServer,
    ServerConfig, ServerLimits,
};
use crpg_persist::load_file;
use crpg_server::host::{Bootstrap, Host, HostError, HostSettings, PeerHandle};
use crpg_server::quic::{Invitation, QuicHost};
use crpg_server::run::{AiDriver, HostLoop, LocalClient, LocalHost, QuicHosting};
use crpg_server::save::{load_host_file, save_host_file, SaveIdentity, HOST_SAVE_KIND};
use crpg_sim::EncounterMode;
use definition::{def, ent, files, mp, u, with, Files, CFG, E, F, N, S, T};
use rig::{
    client_config, credential, cred_bytes, decode_frame, identity, loopback, Replica, State,
    DEADLINE, V2,
};
use serde_json::{json, Value};

/// Fixture campaign directory, relative to the repository root (F0m-1 reads
/// the same directory by path).
const FIXTURE_REL: &str = "crates/crpg-server/tests/fixtures/game_parity";

/// Main quest id and states from `quests/main.json` in `tests/fixtures/game_parity`.
fn q_main() -> Ulid {
    "0000000000000000000000Q000".parse().expect("main quest ulid")
}
fn q_main_started() -> Ulid {
    "0000000000000000000000Q001".parse().expect("main quest started ulid")
}
fn q_main_completed() -> Ulid {
    "0000000000000000000000Q002"
        .parse()
        .expect("main quest completed ulid")
}

/// Any-death quest id and state from `quests/any.json` in `tests/fixtures/game_parity`.
fn q_any() -> Ulid {
    "0000000000000000000000Q100".parse().expect("any quest ulid")
}
fn q_any_seen() -> Ulid {
    "0000000000000000000000Q101".parse().expect("any quest seen ulid")
}

/// The strike ability from `abilities/strike.json`.
fn strike_id() -> Ulid {
    u(20)
}

/// The seed pinned by running `embedded_and_dedicated_end_alike` over
/// `tests/fixtures/game_parity`: searched ascending from 1..64 for the first
/// seed where hero `E` defeats goblin `F` in turn-based combat, setting the
/// goblin-death quest `q_main` to `q_main_completed`.
const PINNED_SEED: u64 = 7;

/// Command cap from H-2.
const MAX_COMMANDS: u64 = 60;

/// Step delta from H-2 (`AI_STEP_DELAY_MS` is 600, so 700 fires an armed AI
/// act and stays below the next command's `1000 * (k + 1)`).
const AI_FIRE_OFFSET_MS: u64 = 700;

/// Hard bound for handshake steps at `t = 0` (strictly below `AI_STEP_DELAY_MS`).
const HANDSHAKE_MAX_MS: u64 = 400;

/// Virtual-time margin any pair wait may span (strictly below
/// `AI_STEP_DELAY_MS`, so an armed AI act never fires inside a wait).
const WAIT_MARGIN_MS: u64 = 500;

// ---------------------------------------------------------------------------
// Fixture loading and in-memory edits.
// ---------------------------------------------------------------------------

fn parity_files() -> Files {
    files(FIXTURE_REL)
}

fn parity_def() -> GameDefinition {
    def(&parity_files())
}

fn source_path(text: &str) -> SourcePath {
    text.parse().expect("campaign source path")
}

fn doc_json(files: &Files, key: &str) -> Value {
    serde_json::from_slice(&files[&source_path(key)]).expect("fixture document is JSON")
}

fn identity_of(definition: &GameDefinition) -> SaveIdentity {
    let id = definition.identity();
    SaveIdentity {
        campaign_id: id.campaign,
        campaign_version: id.version.clone(),
    }
}

fn case_dir(slug: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("crpg-server")
        .join("game_parity")
        .join(slug);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("creates case directory");
    dir
}

fn bind_dual() -> QuicServer {
    QuicServer::bind_dual(ServerConfig {
        bind: loopback(),
        identity: identity(),
        limits: ServerLimits::v1(),
    })
    .expect("binds dual loopback server")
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

fn player_grant(host: &Host) -> crpg_server::host::SeatGrant {
    host.seat_grants()
        .iter()
        .find(|grant| grant.slot == "player")
        .cloned()
        .expect("campaign has a 'player' seat grant")
}

fn first_intent_against(host: &Host, peer: PeerHandle, target_net: NetId) -> Option<crpg_server::host::LegalIntent> {
    let options = host.legal_intents(peer).expect("bound peer reads legal intents");
    options.into_iter().find(|intent| {
        matches!(
            intent.body,
            IntentBody::DeclareAction { target, .. } if target == target_net
        )
    })
}

fn encounter_ended(host: &Host, peer: PeerHandle) -> bool {
    host.awaiting_orders().is_empty()
        && host
            .legal_intents(peer)
            .expect("bound peer reads legal intents")
            .is_empty()
}

fn encode_v2_intent(
    epoch: [u8; 16],
    seq: u64,
    observed_tick: u64,
    intent: &crpg_server::host::LegalIntent,
) -> Vec<u8> {
    codec_v2::encode_intent(&IntentFrame {
        epoch,
        lane: LANE_COMBAT,
        seq,
        observed_tick,
        actor: intent.actor,
        body: intent.body,
    })
    .expect("encodes v2 intent")
}

// ---------------------------------------------------------------------------
// Client state shared by embedded and dedicated peers.
// ---------------------------------------------------------------------------

/// What a client observed. No `PartialEq`: `Replica` has none, so two views
/// are compared part by part ([`ClientView::assert_alike`]).
#[derive(Debug, Clone)]
struct ClientView {
    epoch: [u8; 16],
    next_seq: u64,
    replica: Replica,
    receipts: Vec<(u64, ReceiptStatus, u64)>,
    turn_count: usize,
    turn: Option<(Option<u64>, u64)>,
    events: Vec<DeltaOp>,
    closed: Option<CloseReason>,
}

impl ClientView {
    fn new(epoch: [u8; 16]) -> Self {
        Self {
            epoch,
            next_seq: 1,
            replica: Replica::new(),
            receipts: Vec::new(),
            turn_count: 0,
            turn: None,
            events: Vec::new(),
            closed: None,
        }
    }

    fn apply_bytes(&mut self, bytes: &[u8]) {
        let frame = decode_frame(V2, bytes);
        for op in &frame.ops {
            if let DeltaOp::Legacy(crpg_net::protocol::DeltaOp::Receipt {
                seq,
                processed_tick,
                status,
                ..
            }) = op
            {
                self.receipts.push((*seq, *status, *processed_tick));
            }
            if let DeltaOp::Legacy(crpg_net::protocol::DeltaOp::Turn { active, round }) = op {
                self.turn_count += 1;
                self.turn = Some((active.map(NetId::get), *round));
            }
        }
        self.replica.apply(std::slice::from_ref(&frame));
        self.events.extend(frame.ops);
    }

    fn has_receipt(&self, seq: u64) -> bool {
        self.receipts.iter().any(|(s, _, _)| *s == seq)
    }

    fn receipt_status(&self, seq: u64) -> Option<ReceiptStatus> {
        self.receipts
            .iter()
            .find(|(s, _, _)| *s == seq)
            .map(|(_, status, _)| *status)
    }

    fn saw_turn(&self, active: Option<u64>) -> bool {
        self.turn.is_some_and(|(head, _)| head == active)
    }

    fn saw_death(&self, entity_net: u64) -> bool {
        self.events.iter().any(|op| {
            matches!(
                op,
                DeltaOp::Legacy(crpg_net::protocol::DeltaOp::Died { entity })
                    if entity.get() == entity_net
            )
        })
    }

    fn saw_encounter_end(&self) -> bool {
        self.events
            .iter()
            .any(|op| matches!(op, DeltaOp::EncounterEnded { .. }))
    }

    fn state(&self) -> State {
        self.replica.state.clone()
    }

    /// Every part of two views, asserted equal with `what` naming the pair.
    fn assert_alike(&self, other: &ClientView, what: &str) {
        assert_eq!(self.epoch, other.epoch, "{what}: epoch");
        assert_eq!(self.next_seq, other.next_seq, "{what}: next_seq");
        assert_eq!(self.replica.next, other.replica.next, "{what}: replica.next");
        assert_eq!(self.state(), other.state(), "{what}: replica state");
        assert_eq!(self.receipts, other.receipts, "{what}: receipts");
        assert_eq!(self.turn_count, other.turn_count, "{what}: turn_count");
        assert_eq!(self.turn, other.turn, "{what}: last turn");
        assert_eq!(self.events, other.events, "{what}: events");
        assert_eq!(self.closed, other.closed, "{what}: closed");
    }
}

struct EmbeddedClient {
    link: LocalClient,
    view: ClientView,
}

impl EmbeddedClient {
    fn read_available(&mut self) {
        while let Some(bytes) = self.link.recv() {
            self.view.apply_bytes(&bytes);
        }
    }

    fn send(&mut self, bytes: &[u8]) {
        self.link.send(bytes).expect("embedded client sends");
    }
}

struct DedicatedClient {
    quic: QuicClient,
    view: ClientView,
}

impl DedicatedClient {
    fn read_available(&mut self) {
        if self.view.closed.is_some() {
            return;
        }
        loop {
            match self.quic.try_recv_channel() {
                Ok(Some((channel, bytes))) => {
                    assert_eq!(channel, Channel::Lane0, "combat wire delivers on Lane0");
                    self.view.apply_bytes(&bytes);
                }
                Ok(None) => break,
                Err(reason) => {
                    self.view.closed = Some(reason);
                    break;
                }
            }
        }
    }

    fn send(&mut self, bytes: &[u8]) {
        self.quic
            .try_send_channel(Channel::Lane0, bytes)
            .expect("dedicated client sends");
    }
}

// ---------------------------------------------------------------------------
// Paired hosting rig (H-1): E on LocalHost, D on QuicHosting over loopback.
// ---------------------------------------------------------------------------

struct ParityPair {
    peer_e: PeerHandle,
    peer_d: PeerHandle,
    client_e: EmbeddedClient,
    client_d: DedicatedClient,
    loop_e: HostLoop<LocalHost>,
    loop_d: HostLoop<QuicHosting>,
    clock: u64,
    e_entity: EntityId,
    f_entity: EntityId,
    e_net: NetId,
    f_net: NetId,
}

impl ParityPair {
    /// Builds E (`LocalHost` + `AiDriver::new()`, paused at 0, `"player"` bound
    /// via `LocalHost::attach`) and D (`QuicHosting` over loopback +
    /// `AiDriver::new()`, paused at 0, `"player"` registered and connected via
    /// `/2` QUIC client), running both on one manual clock.
    fn start(definition: &GameDefinition, seed: u64) -> Self {
        let period = NonZeroU64::new(1).expect("nonzero loop period");

        // E: embedded hosting.
        let mut host_e = Host::start(definition, seed, CFG, 0, mp()).expect("E starts");
        assert!(host_e.is_attached());
        host_e.pause(0).expect("E pauses first");
        assert_eq!(host_e.paused(), Some(PauseReason::Operator));
        let grant_e = player_grant(&host_e);
        let peer_e = host_e
            .bind_peer(grant_e.control.clone(), grant_e.disclosure.clone(), 0)
            .expect("E binds player seat");
        let epoch_e = host_e.epoch(peer_e).expect("E peer epoch");
        let e_entity = ent(&host_e, E);
        let f_entity = ent(&host_e, F);
        let e_net = host_e
            .replica_id(peer_e, e_entity)
            .expect("E replica read")
            .expect("E mapped");
        let f_net = host_e
            .replica_id(peer_e, f_entity)
            .expect("F replica read")
            .expect("F mapped");

        let mut local = LocalHost::new(host_e);
        local.set_ai(Some(AiDriver::new().into_hook()));
        let link_e = local
            .attach(peer_e, NonZeroUsize::new(64).expect("nonzero queue cap"))
            .expect("E attaches client");
        let mut loop_e = HostLoop::with_period(local, 0, period);

        // D: dedicated hosting over loopback.
        let mut host_d = Host::start(definition, seed, CFG, 0, mp()).expect("D starts");
        assert!(host_d.is_attached());
        if std::env::var("DBG_NOPAUSE").is_ok() {
            eprintln!("DBG no pause");
        } else {
            host_d.pause(0).expect("D pauses first");
            assert_eq!(host_d.paused(), Some(PauseReason::Operator));
        }
        let grant_d = player_grant(&host_d);
        let mut qh = QuicHost::start(host_d, bind_dual(), 0).expect("D starts QUIC adapter");
        let cred = cred_bytes(0);
        let inv_d = qh
            .register_invitation(Invitation {
                credential: credential(&cred),
                control: grant_d.control.clone(),
                grants: grant_d.disclosure.clone(),
            })
            .expect("D registers player invitation");
        let addr_d = qh.local_addr();
        let mut hosting_d = QuicHosting::new(qh);
        hosting_d.set_ai(Some(AiDriver::new().into_quic_hook()));
        let mut loop_d = HostLoop::with_period(hosting_d, 0, period);

        let mut pending_d = if std::env::var("DBG_NONE").is_ok() {
            eprintln!("DBG no spawn");
            None
        } else if std::env::var("DBG_SPAWN").is_ok() {
            eprintln!("DBG spawn only");
            Some(std::thread::spawn(|| -> Result<QuicClient, ConnectError> {
                std::thread::sleep(Duration::from_millis(20));
                Err(ConnectError::Handshake)
            }))
        } else {
            Some(connect_snapshot_async(addr_d, &cred))
        };
        let mut client_e = EmbeddedClient {
            link: link_e,
            view: ClientView::new(epoch_e),
        };

        // Step both loops at clock 0.. until D's QUIC client finishes its
        // hello and receives its initial bind frame (strictly below 600 ms, so
        // neither AI driver fires here).
        let mut clock = 0u64;
        let hello_start = Instant::now();
        eprintln!("DBG addr_d={addr_d} grant_d={grant_d:?} cred_len={}", cred.len());
        let config_dbg = client_config(ClientLimits::v1());
        let hello_dbg = Hello { wire_version: 2, credential: credential(&cred) };
        eprintln!("DBG client config bind={:?} pin={} limits={config_dbg:?} hello={hello_dbg:?}", config_dbg.bind, config_dbg.pin.to_hex());
        let (quic_d, peer_d) = loop {
            let _re = loop_e.step(clock).expect("E handshake step");
            let rd = if std::env::var("DBG_NOLOOPD").is_ok() { crpg_server::run::StepReport { cycle: None, missed: 0 } } else { loop_d.step(clock).expect("D handshake step") };
            if clock < 3 || clock % 100 == 0 || clock == HANDSHAKE_MAX_MS - 1 {
                eprintln!("DBG clock={clock} real={:?} rd={rd:?} binding={:?}", hello_start.elapsed(), loop_d.hosting().quic().invitation_binding(inv_d));
            }
            client_e.read_available();
            if let Some((_conn, peer)) = loop_d
                .hosting()
                .quic()
                .invitation_binding(inv_d)
                .expect("D's invitation is registered")
            {
                break (
                    pending_d.take().expect("pending client").join().expect("D client thread").expect("D connects"),
                    peer,
                );
            }
            assert!(
                hello_start.elapsed() < DEADLINE,
                "deadline: D hello accepted"
            );
            if !(clock < HANDSHAKE_MAX_MS) {
                eprintln!("DBG client finished={:?} elapsed={:?}", pending_d.as_ref().map(|h| h.is_finished()), hello_start.elapsed());
                let t = Instant::now();
                while !pending_d.as_ref().is_some_and(|h| h.is_finished()) && t.elapsed() < Duration::from_secs(3) { loop_d.step(clock); std::thread::sleep(Duration::from_millis(1)); }
                if pending_d.as_ref().is_some_and(|h| h.is_finished()) { eprintln!("DBG client result: {:?}", pending_d.take().unwrap().join().map(|r| r.map(|c| c.framing()))); }
            }
            assert!(
                clock < HANDSHAKE_MAX_MS,
                "D hello must finish below AI delay 600 (clock={clock})"
            );
            clock += 1;
            std::thread::sleep(Duration::from_millis(1));
        };
        let epoch_d = loop_d
            .hosting()
            .quic()
            .host()
            .epoch(peer_d)
            .expect("D peer epoch");
        let mut client_d = DedicatedClient {
            quic: quic_d,
            view: ClientView::new(epoch_d),
        };
        assert_eq!(client_d.quic.framing(), Framing::V2);

        // Drain D's initial bind frame while keeping E and D on the same clock
        // (still strictly below 600 ms).
        let init_start = Instant::now();
        loop {
            client_d.read_available();
            if client_d.view.turn_count >= 1 {
                break;
            }
            assert!(
                init_start.elapsed() < DEADLINE,
                "deadline: D initial bind frame"
            );
            assert!(
                clock < HANDSHAKE_MAX_MS,
                "D initial frame must arrive below AI delay 600 (clock={clock})"
            );
            clock += 1;
            loop_e.step(clock).expect("E initial drain step");
            loop_d.step(clock).expect("D initial drain step");
            client_e.read_available();
            client_d.quic.wait(Duration::from_millis(1));
        }
        assert!(
            client_e.view.turn_count >= 1,
            "E received initial bind frame"
        );
        assert!(client_e.view.saw_turn(Some(f_net.get())));
        assert!(client_d.view.saw_turn(Some(f_net.get())));

        Self {
            peer_e,
            peer_d,
            client_e,
            client_d,
            loop_e,
            loop_d,
            clock,
            e_entity,
            f_entity,
            e_net,
            f_net,
        }
    }

    fn host_e(&self) -> &Host {
        self.loop_e.hosting().host()
    }

    fn host_d(&self) -> &Host {
        self.loop_d.hosting().quic().host()
    }

    /// Waits for a condition over both clients while stepping both loops in
    /// lockstep: per try the clock advances by 1 ms, E and D step at that same
    /// clock, both clients are read and the wait sleeps 1 ms. The wait stays
    /// strictly below the AI delay, so an armed AI act never fires inside it.
    fn wait_until(
        &mut self,
        what: &str,
        mut cond: impl FnMut(&ClientView, &ClientView) -> bool,
    ) {
        let start = Instant::now();
        let clock_start = self.clock;
        loop {
            self.client_e.read_available();
            self.client_d.read_available();
            if cond(&self.client_e.view, &self.client_d.view) {
                return;
            }
            assert!(start.elapsed() < DEADLINE, "deadline: {what}");
            self.clock += 1;
            assert!(
                self.clock < clock_start + WAIT_MARGIN_MS,
                "wait '{what}' stayed below AI delay 600 \
                 (clock={} start={clock_start})",
                self.clock
            );
            self.loop_e.step(self.clock).expect("E steps while waiting");
            self.loop_d.step(self.clock).expect("D steps while waiting");
            self.client_e.read_available();
            self.client_d.read_available();
            if cond(&self.client_e.view, &self.client_d.view) {
                return;
            }
            self.client_d.quic.wait(Duration::from_millis(1));
        }
    }

    /// Runs one opening AI turn so `F` (initiative 9) acts first and a hero
    /// heads the turn before command 1 (`now = 1000`). Returns the clock used.
    fn run_opening_goblin_turn(&mut self) -> u64 {
        let fire_at = self.clock.max(AI_FIRE_OFFSET_MS);
        assert_eq!(
            self.host_e().awaiting_orders(),
            vec![self.f_entity],
            "opening: goblin F heads E's turn"
        );
        assert_eq!(
            self.host_d().awaiting_orders(),
            vec![self.f_entity],
            "opening: goblin F heads D's turn"
        );
        self.loop_e.step(fire_at).expect("E opening AI step");
        self.loop_d.step(fire_at).expect("D opening AI step");
        self.clock = fire_at;
        self.client_e.read_available();
        self.client_d.read_available();
        assert_eq!(
            self.host_e().authority_hash(),
            self.host_d().authority_hash(),
            "opening goblin turn hashes agree"
        );
        let ended_e = encounter_ended(self.host_e(), self.peer_e);
        let ended_d = encounter_ended(self.host_d(), self.peer_d);
        assert_eq!(
            ended_e, ended_d,
            "opening goblin turn ends the encounter alike on E and D"
        );
        if !ended_e {
            assert_eq!(
                self.host_e().awaiting_orders(),
                vec![self.e_entity],
                "opening goblin turn passes the turn to hero E"
            );
            assert_eq!(
                self.host_d().awaiting_orders(),
                vec![self.e_entity],
                "opening goblin turn passes the turn to hero E on D"
            );
        }
        self.assert_frames_alike("after the opening AI turn");
        self.clock
    }

    /// Both clients have seen every frame the other has (D's transport
    /// delivers asynchronously, so E's view is what D must drain to).
    fn assert_frames_alike(&mut self, when: &str) {
        let turns = self.client_e.view.turn_count;
        let events = self.client_e.view.events.len();
        let f_net = self.f_net.get();
        let e_net = self.e_net.get();
        let f_died = self.client_e.view.saw_death(f_net);
        let e_died = self.client_e.view.saw_death(e_net);
        let ended = self.client_e.view.saw_encounter_end();
        self.wait_until("D drains to E's view", |_, v| {
            v.turn_count >= turns
                && v.events.len() >= events
                && (!f_died || v.saw_death(f_net))
                && (!e_died || v.saw_death(e_net))
                && (!ended || v.saw_encounter_end())
        });
        self.client_e
            .view
            .assert_alike(&self.client_d.view, &format!("E and D client views {when}"));
    }

    /// Takes both hosts out after every other end value is read: D through the
    /// adapter's own shutdown path (`shutdown` closes it, and no further
    /// operation is admitted) and E through its embedded hosting.
    fn end_dedicated(pair: Option<Self>) -> (Host, Host) {
        let taken = pair.expect("pair still running");
        drop(taken.client_d);
        let host_d = taken
            .loop_d
            .into_hosting()
            .into_quic()
            .shutdown(false)
            .host;
        drop(taken.client_e);
        let host_e = taken.loop_e.into_hosting().into_host();
        (host_d, host_e)
    }
}

/// H1's equal-at-the-end values (H-3), read from a host before it is closed.
struct EndValues {
    hash: [u8; 32],
    main_quest: Option<Ulid>,
    any_quest: Option<Ulid>,
    server_tick: u64,
    executions: u64,
}

fn end_values(host: &Host) -> EndValues {
    EndValues {
        hash: host.authority_hash(),
        main_quest: host.quest_state(q_main()),
        any_quest: host.quest_state(q_any()),
        server_tick: host.server_tick(),
        executions: host.executions(),
    }
}

fn connect_snapshot_async(
    server: std::net::SocketAddr,
    credential_bytes: &[u8],
) -> JoinHandle<Result<QuicClient, ConnectError>> {
    let config = client_config(ClientLimits::v1());
    let hello = Hello {
        wire_version: 2,
        credential: credential(credential_bytes),
    };
    std::thread::spawn(move || QuicClient::connect_framed(config, server, &hello, Framing::V2))
}

/// Outcome of driving the H-2 script on a `ParityPair`.
struct ScriptOutcome {
    commands_sent: u64,
    encounter_ended: bool,
    stopped_after_command: Option<u64>,
    hash_at_stop_e: [u8; 32],
    hash_at_stop_d: [u8; 32],
    now_at_stop: u64,
}

/// Drives the H-2 script: for command `k` (`now = 1000 * k`), when a hero heads
/// the turn, the client sends its first legal intent against `F`; each loop
/// steps at `now` until that receipt arrives, then at `now + 700` once so an
/// armed AI act fires. Runs until the encounter ends, `stop_after` commands, or
/// `MAX_COMMANDS`.
fn run_parity_script(pair: &mut ParityPair, stop_after: Option<u64>) -> ScriptOutcome {
    pair.run_opening_goblin_turn();

    let mut commands_sent = 0u64;
    let mut now_at_stop = pair.clock;
    let mut stopped_after_command = None;
    let mut ended = false;

    for k in 1..=MAX_COMMANDS {
        if encounter_ended(pair.host_e(), pair.peer_e) {
            pair.client_e.read_available();
            pair.client_d.read_available();
            assert!(
                encounter_ended(pair.host_d(), pair.peer_d),
                "command {k}: E and D agree the encounter ended"
            );
            assert_eq!(
                pair.host_e().authority_hash(),
                pair.host_d().authority_hash(),
                "command {k}: E and D ended the encounter alike"
            );
            ended = true;
            break;
        }

        let now = 1_000 * k;
        assert!(
            now > pair.clock,
            "command {k}: now ({now}) must exceed previous clock ({})",
            pair.clock
        );

        let intent_e = first_intent_against(pair.host_e(), pair.peer_e, pair.f_net);
        let intent_d = first_intent_against(pair.host_d(), pair.peer_d, pair.f_net);
        assert_eq!(
            intent_e, intent_d,
            "command {k}: E and D expose the same legal intent against F"
        );
        let Some(legal) = intent_e else {
            // In H4 (peaceful factions), the encounter may already have
            // terminated on F's opening EndTurn.
            assert!(
                encounter_ended(pair.host_e(), pair.peer_e),
                "command {k}: hero heads turn without a legal intent against F (options={:?})",
                pair.host_e().legal_intents(pair.peer_e)
            );
            ended = true;
            break;
        };

        assert_eq!(
            pair.host_e().awaiting_orders(),
            vec![pair.e_entity],
            "command {k}: hero heads E's turn"
        );
        assert_eq!(
            pair.host_d().awaiting_orders(),
            vec![pair.e_entity],
            "command {k}: hero heads D's turn"
        );

        let seq = pair.client_e.view.next_seq;
        assert_eq!(seq, pair.client_d.view.next_seq);
        pair.client_e.view.next_seq += 1;
        pair.client_d.view.next_seq += 1;

        let bytes_e = encode_v2_intent(pair.client_e.view.epoch, seq, 0, &legal);
        let bytes_d = encode_v2_intent(pair.client_d.view.epoch, seq, 0, &legal);
        pair.client_e.send(&bytes_e);
        pair.client_d.send(&bytes_d);

        // Step each loop at `now` until that receipt arrives (strictly below
        // `now + 600`, so an armed AI act never fires prematurely).
        let mut cur = now;
        let wait_start = Instant::now();
        loop {
            pair.loop_e.step(cur).expect("E steps at command time");
            pair.loop_d.step(cur).expect("D steps at command time");
            pair.client_e.read_available();
            pair.client_d.read_available();
            if pair.client_e.view.has_receipt(seq) && pair.client_d.view.has_receipt(seq) {
                break;
            }
            assert!(
                wait_start.elapsed() < DEADLINE,
                "deadline: receipt {seq} for command {k}"
            );
            cur += 1;
            assert!(
                cur < now + 500,
                "command {k}: receipt wait stayed below AI delay 600 (cur={cur})"
            );
            pair.client_d.quic.wait(Duration::from_millis(1));
        }
        pair.clock = cur;
        now_at_stop = cur;
        assert_eq!(
            pair.client_e.view.receipt_status(seq),
            Some(ReceiptStatus::Applied),
            "command {k}: E receipt applied"
        );
        assert_eq!(
            pair.client_d.view.receipt_status(seq),
            Some(ReceiptStatus::Applied),
            "command {k}: D receipt applied"
        );
        commands_sent += 1;
        pair.assert_frames_alike(&format!("after command {k}'s receipt"));

        // Step once at `now + 700` so the armed AI act fires (or disarms if the
        // encounter just ended on this command).
        let ai_now = now + AI_FIRE_OFFSET_MS;
        assert!(ai_now > pair.clock);
        pair.clock = ai_now;
        now_at_stop = ai_now;

        pair.loop_e.step(ai_now).expect("E steps for AI act");
        pair.loop_d.step(ai_now).expect("D steps for AI act");
        pair.client_e.read_available();
        pair.client_d.read_available();

        if encounter_ended(pair.host_e(), pair.peer_e) {
            assert!(
                encounter_ended(pair.host_d(), pair.peer_d),
                "command {k}: E and D agree encounter ended"
            );
            assert_eq!(
                pair.host_e().authority_hash(),
                pair.host_d().authority_hash(),
                "command {k} after AI act: E and D hashes agree"
            );
            pair.assert_frames_alike(&format!("after command {k} ended the encounter"));
            ended = true;
            break;
        }

        assert_eq!(
            pair.host_e().authority_hash(),
            pair.host_d().authority_hash(),
            "command {k} after AI act: E and D hashes agree"
        );
        assert_eq!(
            pair.host_e().awaiting_orders(),
            pair.host_d().awaiting_orders(),
            "command {k} after AI act: E and D expose the same head"
        );
        pair.assert_frames_alike(&format!("after command {k}'s AI act"));

        if stop_after == Some(commands_sent) {
            assert_eq!(
                pair.host_e().authority_hash(),
                pair.host_d().authority_hash(),
                "command {commands_sent}: E and D match before save"
            );
            stopped_after_command = Some(commands_sent);
            break;
        }
    }

    ScriptOutcome {
        commands_sent,
        encounter_ended: ended,
        stopped_after_command,
        hash_at_stop_e: pair.host_e().authority_hash(),
        hash_at_stop_d: pair.host_d().authority_hash(),
        now_at_stop,
    }
}

// ---------------------------------------------------------------------------
// H1: embedded and dedicated end alike (H-1, H-2, H-3, AT16).
// ---------------------------------------------------------------------------

/// H1 (H-1–H-3, AT16): E (`LocalHost`) and D (`QuicHosting` over loopback) over
/// the same `tests/fixtures/game_parity` campaign, pinned seed, scripted hero
/// commands and manual clock end with equal `authority_hash`, `quest_state`
/// and `take_page_runs()`, with the goblin dead and the quest completed.
#[test]
fn embedded_and_dedicated_end_alike() {
    let definition = parity_def();

    // Verify the fixture itself matches the contract (H-1, Interface).
    let slots = definition.seats().slots();
    assert_eq!(slots.len(), 1);
    assert_eq!(slots[0].slot, "player");
    assert_eq!(slots[0].controls, vec![E]);
    assert_eq!(definition.relations().disposition(S, T), Some(-50));
    assert_eq!(definition.relations().disposition(T, S), None);
    let entries = definition.entry_encounters();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].id, N);
    assert_eq!(entries[0].engage, None);

    let mut pair = Some(ParityPair::start(&definition, PINNED_SEED));
    let live = pair.as_mut().expect("pair running");
    assert!(live.host_e().event_pages_bound());
    assert!(live.host_d().event_pages_bound());
    assert_eq!(live.host_e().ai_actors(), vec![live.f_entity]);
    assert_eq!(live.host_d().ai_actors(), vec![live.f_entity]);
    assert!(live.host_e().ai_sides().hostile(live.f_entity, live.e_entity));
    assert!(live.host_d().ai_sides().hostile(live.f_entity, live.e_entity));

    let outcome = run_parity_script(pair.as_mut().expect("pair running"), None);
    assert!(
        outcome.encounter_ended,
        "the encounter ended within {} commands (sent {})",
        MAX_COMMANDS,
        outcome.commands_sent
    );
    assert!(outcome.commands_sent >= 1, "at least one hero command ran");
    assert_eq!(outcome.stopped_after_command, None);

    // H-3: equal authority_hash, quest_state, take_page_runs(); quest is set.
    // Every end value of both hosts is read before D's adapter shuts down.
    let live = pair.as_mut().expect("pair running");
    let values_e = end_values(live.host_e());
    let values_d = end_values(live.host_d());
    assert_eq!(
        outcome.hash_at_stop_e, outcome.hash_at_stop_d,
        "E and D end with identical authority_hash"
    );
    assert_eq!(values_e.hash, outcome.hash_at_stop_e);
    assert_eq!(values_d.hash, outcome.hash_at_stop_d);
    assert_eq!(
        values_e.hash, values_d.hash,
        "E and D end with identical authority_hash (re-read at the end)"
    );
    assert_eq!(
        values_e.main_quest,
        Some(q_main_completed()),
        "seed {PINNED_SEED}: goblin died and main quest completed on E"
    );
    assert_eq!(
        values_d.main_quest,
        Some(q_main_completed()),
        "seed {PINNED_SEED}: goblin died and main quest completed on D"
    );
    assert_eq!(
        values_e.any_quest,
        Some(q_any_seen()),
        "any-death page also ran on E"
    );
    assert_eq!(
        values_d.any_quest,
        Some(q_any_seen()),
        "any-death page also ran on D"
    );

    // H-1: both stayed operator-paused, so no cycle ever ticked.
    assert_eq!(values_e.server_tick, 0);
    assert_eq!(values_d.server_tick, 0);
    assert_eq!(values_e.executions, outcome.commands_sent);
    assert_eq!(values_d.executions, outcome.commands_sent);

    // Both clients observed the same combat state and events.
    live.assert_frames_alike("at the end of the encounter");
    assert!(live.client_e.view.saw_death(live.f_net.get()));
    assert!(live.client_d.view.saw_death(live.f_net.get()));
    assert!(live.client_e.view.saw_turn(None));
    assert!(live.client_d.view.saw_turn(None));
    assert!(live.client_e.view.saw_encounter_end());
    assert!(live.client_d.view.saw_encounter_end());

    // `QuicHost` gives only shared access while it runs, so D's host is taken
    // out by its own shutdown path now that every other value was read.
    let (mut host_d, mut host_e) = ParityPair::end_dedicated(pair.take());
    let runs_e = host_e.take_page_runs();
    let runs_d = host_d.take_page_runs();
    assert!(!runs_e.is_empty(), "the death page produced page runs");
    assert_eq!(runs_e, runs_d, "E and D produced identical page runs");
}

// ---------------------------------------------------------------------------
// H2: restore without attach breaks parity (control).
// ---------------------------------------------------------------------------

/// H2 (control): D saved after command 3 and loaded without `attach` refuses
/// `bind_peer` with the `"player"` seat grant as `Err(NotAttached)`, so the run
/// cannot continue and its hash differs from E's end (which ran to encounter
/// end and set the quest).
#[test]
fn restore_without_attach_breaks_parity() {
    let definition = parity_def();
    let dir = case_dir("restore_without_attach");

    let mut pair = ParityPair::start(&definition, PINNED_SEED);
    let partial = run_parity_script(&mut pair, Some(3));
    assert_eq!(partial.commands_sent, 3, "three commands ran on E and D");
    assert_eq!(partial.stopped_after_command, Some(3));
    assert_eq!(partial.hash_at_stop_e, partial.hash_at_stop_d);

    // Save D right after command 3 (v2 save carrying the definition digest).
    let save_path = dir.join("dedicated-after-3.save");
    save_host_file(&save_path, pair.host_d(), &identity_of(&definition))
        .expect("saves D after command 3");
    let payload = load_file(&save_path, HOST_SAVE_KIND).expect("save envelope loads");
    assert_eq!(&payload[..4], &[2, 0, 0, 0], "D saved a v2 digest header");

    // Load D under a higher incarnation without attaching.
    let loaded_now = partial.now_at_stop + 100;
    let mut loaded_d = load_host_file(&save_path, &identity_of(&definition), 2, loaded_now)
        .expect("loads saved D")
        .host;
    assert!(!loaded_d.is_attached(), "loaded host starts unattached");
    assert_eq!(
        loaded_d.definition_digest(),
        Some(definition.identity().digest)
    );
    assert_eq!(loaded_d.authority_hash(), partial.hash_at_stop_d);
    // `executions()` counts this host lifetime and is not checkpointed.
    assert_eq!(loaded_d.executions(), 0);

    // Without attach, binding the player seat grant is refused as NotAttached,
    // and operating the host cannot proceed.
    let grant_d = player_grant(pair.host_d());
    assert_eq!(
        loaded_d.bind_peer(grant_d.control.clone(), grant_d.disclosure.clone(), loaded_now),
        Err(HostError::NotAttached),
        "bind_peer with the seat grant is refused while unattached"
    );
    assert_eq!(
        loaded_d.bind_snapshot_peer(grant_d.control.clone(), grant_d.disclosure.clone(), loaded_now),
        Err(HostError::NotAttached)
    );
    assert_eq!(loaded_d.unpause(loaded_now), Err(HostError::NotAttached));
    assert_eq!(
        loaded_d.advance(loaded_now).map(|_| ()),
        Err(HostError::NotAttached)
    );
    assert_eq!(
        loaded_d.authority_hash(),
        partial.hash_at_stop_d,
        "refused bind leaves loaded host unchanged"
    );

    // Continue E from command 3 to the end of the fight.
    let mut e_commands = partial.commands_sent;
    let mut e_ended = false;
    for k in 4..=MAX_COMMANDS {
        if encounter_ended(pair.host_e(), pair.peer_e) {
            e_ended = true;
            break;
        }
        let now = 1_000 * k;
        let Some(legal) = first_intent_against(pair.host_e(), pair.peer_e, pair.f_net) else {
            e_ended = true;
            break;
        };
        let seq = pair.client_e.view.next_seq;
        pair.client_e.view.next_seq += 1;
        let bytes = encode_v2_intent(pair.client_e.view.epoch, seq, 0, &legal);
        pair.client_e.send(&bytes);
        let mut cur = now;
        let start = Instant::now();
        loop {
            pair.loop_e.step(cur).expect("E steps");
            pair.loop_d.step(cur).expect("D steps");
            pair.clock = cur;
            pair.client_e.read_available();
            pair.client_d.read_available();
            if pair.client_e.view.has_receipt(seq) {
                break;
            }
            assert!(start.elapsed() < DEADLINE, "deadline: E receipt {seq}");
            cur += 1;
            assert!(
                cur < now + WAIT_MARGIN_MS,
                "continuation: receipt wait stayed below AI delay 600 (cur={cur})"
            );
        }
        assert_eq!(
            pair.client_e.view.receipt_status(seq),
            Some(ReceiptStatus::Applied)
        );
        e_commands += 1;
        let ai_now = now + AI_FIRE_OFFSET_MS;
        pair.loop_e.step(ai_now).expect("E steps for AI act");
        pair.loop_d.step(ai_now).expect("D steps for AI act");
        pair.clock = ai_now;
        pair.client_e.read_available();
        pair.client_d.read_available();
        if encounter_ended(pair.host_e(), pair.peer_e) {
            e_ended = true;
            break;
        }
    }

    assert!(e_ended, "E reached the end of the encounter");
    assert!(e_commands > 3, "E continued past command 3 (sent {e_commands})");
    let e_end_hash = pair.host_e().authority_hash();
    assert_eq!(pair.host_e().quest_state(q_main()), Some(q_main_completed()));
    assert!(
        !pair
            .loop_e
            .hosting_mut()
            .host_mut()
            .take_page_runs()
            .is_empty(),
        "E's death page ran"
    );

    // Unattached loaded D stayed at command 3, so its hash and quest differ from E's end.
    assert_ne!(
        loaded_d.authority_hash(),
        e_end_hash,
        "D stopped at command 3 without attach and differs from E's end"
    );
    assert_eq!(loaded_d.quest_state(q_main()), None);
}

// ---------------------------------------------------------------------------
// H3: different pacer breaks parity (control, D7's shape in real time).
// ---------------------------------------------------------------------------

/// H3 (control): D7's real-time pacing shape on `tests/fixtures/game_parity`
/// (with `round_ticks` enabled so real-time mode is supported, unpaused, no
/// `engage` list so the fight is immediately live in real time): E runs
/// `AiDriver::new()` (600 ms), D runs `AiDriver::with_delay(300)` (300 ms).
/// Both tick and both AI drivers act, and the hashes diverge.
#[test]
fn different_pacer_breaks_parity() {
    // Reading: `tests/fixtures/game_parity/rulesets/minimal-d6.json` is
    // TB-only (no `round_ticks`), so H3 enables `round_ticks: 4` on an
    // in-memory copy of the same fixture to start in `EncounterMode::RealTime`
    // (with `engage: None`, so AI is immediately due without waiting for an
    // engagement trigger).
    let mut rt_files = parity_files();
    let mut ruleset = doc_json(&rt_files, "rulesets/minimal-d6.json");
    ruleset["round_ticks"] = json!(4);
    with(&mut rt_files, "rulesets/minimal-d6.json", ruleset);
    let rt_def = def(&rt_files);

    let start_e_host =
        Host::start(&rt_def, PINNED_SEED, CFG, 0, real_time_bootstrap()).expect("E starts RT");
    let start_d_host =
        Host::start(&rt_def, PINNED_SEED, CFG, 0, real_time_bootstrap()).expect("D starts RT");
    let initial_hash_e = start_e_host.authority_hash();
    let initial_hash_d = start_d_host.authority_hash();
    assert_eq!(initial_hash_e, initial_hash_d);
    assert_eq!(start_e_host.paused(), None);
    assert_eq!(start_d_host.paused(), None);
    assert!(start_e_host.ai_due(&start_e_host.ai_actors()));
    assert!(start_d_host.ai_due(&start_d_host.ai_actors()));

    let period = NonZeroU64::new(50).expect("nonzero");
    let mut local = LocalHost::new(start_e_host);
    local.set_ai(Some(AiDriver::new().into_hook()));
    let mut embedded = HostLoop::with_period(local, 0, period);

    let quic = QuicHost::start(start_d_host, bind_dual(), 0).expect("D starts over loopback");
    let mut dedicated_hosting = QuicHosting::new(quic);
    dedicated_hosting.set_ai(Some(AiDriver::with_delay(300).into_quic_hook()));
    let mut dedicated = HostLoop::with_period(dedicated_hosting, 0, period);

    let mut agreed_before_fire = true;
    let mut diverged_at: Option<u64> = None;

    // D7's shape: step 0, 50, ..., 2000.
    for step in 0..=40u64 {
        let now = step * 50;
        embedded.step(now).expect("E steps");
        dedicated.step(now).expect("D steps");
        let hash_e = embedded.hosting().host().authority_hash();
        let hash_d = dedicated.hosting().quic().host().authority_hash();
        if now <= 250 && hash_e != hash_d {
            agreed_before_fire = false;
        }
        if diverged_at.is_none() && hash_e != hash_d {
            diverged_at = Some(now);
        }
    }

    // Fair-comparison guards: both hosts actually ticked and both AI drivers acted.
    let host_e = embedded.hosting().host();
    let host_d = dedicated.hosting().quic().host();
    assert_eq!(host_e.server_tick(), 41, "E ticked through 41 steps");
    assert_eq!(host_d.server_tick(), 41, "D ticked through 41 steps");
    assert_ne!(
        host_e.authority_hash(),
        initial_hash_e,
        "E's AI driver acted and changed E's authority"
    );
    assert_ne!(
        host_d.authority_hash(),
        initial_hash_d,
        "D's AI driver acted and changed D's authority"
    );
    assert!(host_e.last_capture() > 0, "E recorded host operations");
    assert!(host_d.last_capture() > 0, "D recorded host operations");

    // Before either pacer fired (<= 250 ms), both agreed; afterwards they diverged.
    assert!(agreed_before_fire, "E and D started identical before 300 ms");
    assert_eq!(diverged_at, Some(300), "D's 300 ms pacer fired first");
    assert_ne!(
        host_e.authority_hash(),
        host_d.authority_hash(),
        "different pacer delays end with different hashes"
    );
}

// ---------------------------------------------------------------------------
// H4: changed relation breaks parity (control).
// ---------------------------------------------------------------------------

/// H4 (control): D compiled from `tests/fixtures/game_parity` with `S -> T`
/// and `T -> S` at +50 (peaceful factions): its end hash differs from E's.
/// Both hosts actually run: E fights to goblin death and completes the quest;
/// D binds its QUIC client, applies its AI `EndTurn` (moving its hash from
/// start), receives the end-of-encounter frame and a client receipt over
/// loopback, and ends peacefully without running the death page.
#[test]
fn changed_relation_breaks_parity() {
    // Build D's edited definition: S -> T at +50 and T -> S at +50.
    let mut peaceful_files = parity_files();
    let mut heroes = doc_json(&peaceful_files, "factions/heroes.json");
    heroes["relations"] = json!([{"faction": T.to_string(), "disposition": 50}]);
    with(&mut peaceful_files, "factions/heroes.json", heroes);
    let mut goblins = doc_json(&peaceful_files, "factions/goblins.json");
    goblins["relations"] = json!([{"faction": S.to_string(), "disposition": 50}]);
    with(&mut peaceful_files, "factions/goblins.json", goblins);
    let def_e = parity_def();
    let def_d = def(&peaceful_files);

    let mut pair_e = ParityPair::start(&def_e, PINNED_SEED);
    let mut pair_d = Some(ParityPair::start(&def_d, PINNED_SEED));
    let start_hash_e = pair_e.host_e().authority_hash();
    let start_hash_d = pair_d.as_ref().expect("D running").host_d().authority_hash();

    // Verify the authored relation difference reached both hosts' `ai_sides`.
    assert!(pair_e.host_e().ai_sides().hostile(pair_e.f_entity, pair_e.e_entity));
    assert!(pair_e.host_e().ai_sides().hostile(pair_e.e_entity, pair_e.f_entity));
    {
        let d = pair_d.as_ref().expect("D running");
        assert!(!d.host_d().ai_sides().hostile(d.f_entity, d.e_entity));
        assert!(!d.host_d().ai_sides().hostile(d.e_entity, d.f_entity));
    }
    assert_ne!(
        start_hash_e, start_hash_d,
        "the changed faction relation changes the world from start"
    );

    // Run E through the full H-2 script to encounter end and quest completion.
    let outcome_e = run_parity_script(&mut pair_e, None);
    assert!(outcome_e.encounter_ended, "E reached the end of the fight");
    assert!(
        outcome_e.commands_sent >= 1,
        "E sent hero commands until the fight ended (sent {})",
        outcome_e.commands_sent
    );
    assert_eq!(pair_e.host_e().quest_state(q_main()), Some(q_main_completed()));
    assert!(
        !pair_e
            .loop_e
            .hosting_mut()
            .host_mut()
            .take_page_runs()
            .is_empty(),
        "E's death page ran"
    );

    // Run D's opening AI turn with the exact same rig and clock: F sees E is
    // not hostile, passes with EndTurn, and the peaceful encounter ends at once.
    let outcome_d = run_parity_script(pair_d.as_mut().expect("D running"), None);
    assert!(
        outcome_d.encounter_ended,
        "D's encounter terminated peacefully after F's EndTurn"
    );
    let end_hash_d = pair_d.as_ref().expect("D running").host_d().authority_hash();
    assert_ne!(
        end_hash_d, start_hash_d,
        "D's AI act (F's EndTurn) actually executed and moved D's authority"
    );
    assert!(
        pair_d.as_ref().expect("D running").host_d().last_capture() > 0,
        "D recorded its AI EndTurn host operation"
    );
    assert!(
        pair_d
            .as_ref()
            .expect("D running")
            .host_d()
            .awaiting_orders()
            .is_empty(),
        "D's peaceful encounter ended with no active head"
    );
    assert!(pair_d.as_ref().expect("D running").host_d().quest_state(q_main()).is_none());
    assert!(pair_d.as_ref().expect("D running").host_d().quest_state(q_any()).is_none());

    // Prove D's client command path is also live (send an EndTurn from D's
    // client and observe its receipt over loopback).
    let d = pair_d.as_mut().expect("D running");
    let d_seq = d.client_d.view.next_seq;
    d.client_d.view.next_seq += 1;
    let probe = encode_v2_intent(
        d.client_d.view.epoch,
        d_seq,
        0,
        &crpg_server::host::LegalIntent {
            actor: d.e_net,
            body: IntentBody::EndTurn,
        },
    );
    d.client_d.send(&probe);
    let probe_now = 1_000 * (MAX_COMMANDS + 1);
    d.loop_e.step(probe_now).expect("E steps at probe clock");
    d.loop_d
        .step(probe_now)
        .expect("D processes client frame");
    d.clock = probe_now;
    d.wait_until("D receives probe receipt", |_, v| v.has_receipt(d_seq));
    assert!(d.client_d.view.receipt_status(d_seq).is_some());

    // End hashes (and quests) differ between E and D. Every value of D is read
    // before its adapter shuts down.
    let d_main_quest = d.host_d().quest_state(q_main());
    let e_main_quest = pair_e.host_e().quest_state(q_main());
    let e_end_hash = pair_e.host_e().authority_hash();
    assert_ne!(
        e_end_hash, end_hash_d,
        "changed faction relation makes D's end hash differ from E's"
    );
    assert_ne!(e_main_quest, d_main_quest);

    // D's host comes out by the adapter's own shutdown path to read its page runs.
    let (mut host_d, _host_e) = ParityPair::end_dedicated(pair_d.take());
    assert!(
        host_d.take_page_runs().is_empty(),
        "no death page ran on D"
    );
}
