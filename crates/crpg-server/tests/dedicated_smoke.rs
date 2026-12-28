//! T041d acceptance suite (`tasks/T041.md` B-26 to B-32): the gate-13
//! dedicated smoke, on T196g's two-slot campaign-directory fixture.
//!
//! One test starts the real `crpg-server` binary (`CARGO_BIN_EXE_crpg-server`,
//! T040b) over a directory of files holding a copy of `campaigns/demo/walk`
//! with the two-slot seat plan `one: [E, F]`, `two: [Q]`, a save started from
//! it and the configuration, connects two real QUIC clients, lets them fight
//! over the combat wire, checks that a rejected message appears as the
//! binary's log line and is not applied, compares both replicas with each
//! other and with an independent mirror authority, then quits the server and
//! checks its exit, its save and its log.
//!
//! The binary paces itself by the wall clock, so every wait here is a guard
//! that panics `"deadline"` after `rig::DEADLINE` of real time, never an oracle
//! (`tasks/T041.md`, Reading 16). No credential byte appears in any message.

#[path = "support/binary_fixture.rs"]
mod fixture;

#[path = "support/quic_host_rig.rs"]
mod rig;

use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufRead, BufReader, Write};
use std::net::SocketAddr;
use std::path::Path;
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use crpg_game::GameDefinition;
use crpg_net::protocol::{ReceiptStatus, RejectionCode};
use crpg_net::protocol_v2::DeltaOp;
use crpg_net_quic::{ClientLimits, Hello, QuicClient};
use crpg_server::save::load_host_file;
use crpg_sim::{CombatAction, EncounterMode, HistoryWorld};
use rig::{Frame, Replica, State};
use serde_json::{json, Value};

const BIN: &str = env!("CARGO_BIN_EXE_crpg-server");

/// The suite's case directories.
const SUITE: &str = "dedicated_smoke";

/// The 64 hex digits of the credential made of 32 bytes `byte`.
fn credential_hex(byte: u8) -> String {
    format!("{byte:02x}").repeat(32)
}

// ---------------------------------------------------------------------------
// B-26: the directory of files.
// ---------------------------------------------------------------------------

/// B-26, T196g: the two-slot fixture (`one: [E, F]`, `two: [Q]`), its save
/// started from `walk` at `SEED`, `X` on `one` and `Y` on `two`, and the
/// default configuration.
fn setup() -> fixture::Setup {
    fixture::Setup::two_slots(SUITE, "t041d-g1")
}

/// The independent authority of the same fight: an area-`D` world with the
/// walk campaign's opening encounter started in the turn-based mode, its
/// start envelopes acknowledged.
fn walk_world(definition: &GameDefinition) -> HistoryWorld {
    let mut history = HistoryWorld::new_in_area(fixture::SEED, fixture::D);
    let tables = definition.spec_tables();
    let spec = tables
        .encounter(fixture::N)
        .expect("the opening encounter has a spec");
    history
        .start_encounter_in_mode(&spec, EncounterMode::TurnBased)
        .expect("the opening starts");
    history
        .acknowledge(history.last_sequence())
        .expect("acknowledges its own range");
    history
}

// ---------------------------------------------------------------------------
// B-27: the process under test.
// ---------------------------------------------------------------------------

/// The running binary: its stdin, and its stderr lines forwarded by one
/// reader thread. Dropping it kills and reaps the child, so a failed run
/// leaves no process behind.
struct Server {
    child: Child,
    stdin: ChildStdin,
    lines: Receiver<String>,
    port: u16,
    /// Every line read so far, in order.
    seen: Vec<String>,
}

impl Server {
    /// B-27: spawns the binary over `config` and reads its start line.
    fn spawn(config: &Path) -> Server {
        let mut child = Command::new(BIN)
            .arg("--config")
            .arg(config)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawns the server");
        let stdin = child.stdin.take().expect("piped stdin");
        let stderr = child.stderr.take().expect("piped stderr");
        let (send, lines) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stderr).lines() {
                let Ok(line) = line else { break };
                if send.send(line).is_err() {
                    break;
                }
            }
        });
        let mut server = Server {
            child,
            stdin,
            lines,
            port: 0,
            seen: Vec::new(),
        };
        let first = server.next_line("the start line");
        let port: u16 = first
            .strip_prefix("crpg-server: start listen=127.0.0.1:")
            .and_then(|rest| rest.split(' ').next())
            .and_then(|port| port.parse().ok())
            .unwrap_or_else(|| panic!("expected the start line, got {first:?}"));
        assert_eq!(
            first,
            format!(
                "crpg-server: start listen=127.0.0.1:{port} incarnation=8 pin={} nav=bound ai=off invitations=2",
                rig::SERVER_A_PIN_HEX
            )
        );
        server.port = port;
        server
    }

    /// The next standard error line, waiting at most `rig::DEADLINE`.
    fn next_line(&mut self, what: &str) -> String {
        match self.lines.recv_timeout(rig::DEADLINE) {
            Ok(line) => {
                self.seen.push(line.clone());
                line
            }
            Err(RecvTimeoutError::Timeout) => panic!("deadline: {what}"),
            Err(RecvTimeoutError::Disconnected) => panic!("standard error closed before {what}"),
        }
    }

    /// B-32: writes `quit`, reads to the end of standard error and waits for
    /// the exit. Returns the status and every line of the run.
    fn quit(mut self) -> (ExitStatus, Vec<String>) {
        self.stdin.write_all(b"quit\n").expect("writes stdin");
        self.stdin.flush().expect("flushes stdin");
        loop {
            match self.lines.recv_timeout(rig::DEADLINE) {
                Ok(line) => self.seen.push(line),
                Err(RecvTimeoutError::Timeout) => panic!("deadline: the end of standard error"),
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        let start = Instant::now();
        let status = loop {
            if let Some(status) = self.child.try_wait().expect("try_wait") {
                break status;
            }
            assert!(start.elapsed() < rig::DEADLINE, "deadline: the exit");
            std::thread::sleep(Duration::from_millis(10));
        };
        (status, std::mem::take(&mut self.seen))
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

// ---------------------------------------------------------------------------
// B-28, B-30: the players.
// ---------------------------------------------------------------------------

/// One real QUIC client with its v2 replica (`rig::Frame`, `rig::Replica`).
struct Player {
    quic: QuicClient,
    epoch: [u8; 16],
    peer: u64,
    frames: Vec<Frame>,
    next_seq: u64,
    /// The `(active, round)` turn the player has already acted on.
    acted: Option<(Option<u64>, u64)>,
    /// `(seq, status, processed_tick)` of every receipt, in arrival order.
    receipts: Vec<(u64, ReceiptStatus, u64)>,
    /// The replica ids the player controls, and the one it strikes.
    own: Vec<u64>,
    target: u64,
    /// `seq` to `(actor, target)` of every declaration sent.
    declared: BTreeMap<u64, (u64, u64)>,
    /// How many receipts `react` has handled.
    handled: usize,
    /// `StaleTick` re-sends in the current turn, and in all.
    stale_in_turn: u32,
    stale_total: u32,
}

impl Player {
    /// B-28: connects with the credential of 32 bytes `byte` and checks the
    /// welcome's epoch: incarnation 8 in its first half, `peer` in its second.
    fn connect(port: u16, byte: u8, peer: u64, own: &[u64], target: u64) -> Player {
        let hello = Hello {
            wire_version: 2,
            credential: rig::credential(&[byte; 32]),
        };
        let server = SocketAddr::from(([127, 0, 0, 1], port));
        let quic = QuicClient::connect(rig::client_config(ClientLimits::v1()), server, &hello)
            .unwrap_or_else(|error| panic!("player {peer} cannot connect: {error:?}"));
        let epoch = quic.welcome().epoch;
        let player = Player {
            quic,
            epoch,
            peer: u64::from_le_bytes(epoch[8..16].try_into().expect("eight bytes")),
            frames: Vec::new(),
            next_seq: 1,
            acted: None,
            receipts: Vec::new(),
            own: own.to_vec(),
            target,
            declared: BTreeMap::new(),
            handled: 0,
            stale_in_turn: 0,
            stale_total: 0,
        };
        assert_eq!(player.epoch[..8], 8u64.to_le_bytes(), "incarnation 8");
        assert_eq!(player.peer, peer, "the peer handle");
        player
    }

    /// Reads every frame available now, as `rig::Client::read_available`.
    fn read(&mut self) {
        loop {
            match self.quic.try_recv() {
                Ok(Some(bytes)) => {
                    let frame = rig::decode_frame(rig::V2, &bytes);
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
                    }
                    self.frames.push(frame);
                }
                Ok(None) => return,
                Err(reason) => panic!("player {} closed: {reason:?}", self.peer),
            }
        }
    }

    /// Reads until `cond` holds; a guard that panics `"deadline: {what}"`.
    fn read_until(&mut self, what: &str, cond: impl Fn(&Player) -> bool) {
        let start = Instant::now();
        loop {
            self.read();
            if cond(self) {
                return;
            }
            assert!(start.elapsed() < rig::DEADLINE, "deadline: {what}");
            self.quic.wait(Duration::from_millis(5));
        }
    }

    /// The replica built from every frame received.
    fn replica(&self) -> Replica {
        let mut replica = Replica::new();
        replica.apply(&self.frames);
        replica
    }

    /// `server_tick` of the newest frame.
    fn observed(&self) -> u64 {
        self.frames.last().expect("a frame").server_tick
    }

    /// Whether the replica shows `b` (replica id 2) dead.
    fn sees_b_dead(&self) -> bool {
        self.replica()
            .state
            .health
            .get(&2)
            .is_some_and(|(_, _, dead)| *dead)
    }

    /// Sends one strike declaration with the next seq.
    fn declare(&mut self, actor: u64, target: u64, observed: u64) {
        let seq = self.next_seq;
        self.next_seq += 1;
        self.declared.insert(seq, (actor, target));
        let bytes = rig::declare(
            2,
            self.epoch,
            seq,
            observed,
            actor,
            fixture::strike(),
            target,
        );
        self.quic.try_send(&bytes).expect("client send");
    }

    /// B-30: handles new receipts (a `StaleTick` re-sends, anything else but
    /// `Applied` panics `"refused"`), then acts once on a new own turn.
    fn react(&mut self) {
        while self.handled < self.receipts.len() {
            let (seq, status, tick) = self.receipts[self.handled];
            self.handled += 1;
            match status {
                ReceiptStatus::Applied => {}
                ReceiptStatus::Rejected(RejectionCode::StaleTick) => {
                    self.stale_in_turn += 1;
                    self.stale_total += 1;
                    assert!(
                        self.stale_in_turn <= 3,
                        "refused: a fourth StaleTick for player {}",
                        self.peer
                    );
                    let (actor, target) = *self.declared.get(&seq).expect("a declared seq");
                    self.declare(actor, target, tick);
                }
                ReceiptStatus::Rejected(code) => {
                    panic!("refused: player {} seq {seq} {code:?}", self.peer)
                }
            }
        }
        if self.sees_b_dead() {
            return;
        }
        let Some(turn @ (Some(active), _)) = self.replica().state.turn else {
            return;
        };
        if !self.own.contains(&active) || self.acted == Some(turn) {
            return;
        }
        self.acted = Some(turn);
        self.stale_in_turn = 0;
        let observed = self.observed();
        self.declare(active, self.target, observed);
    }
}

/// B-28: waits until both players hold their first frame.
fn wait_first_frames(p1: &mut Player, p2: &mut Player) {
    p1.read_until("player 1's first frame", |p| !p.frames.is_empty());
    p2.read_until("player 2's first frame", |p| !p.frames.is_empty());
}

// ---------------------------------------------------------------------------
// B-29: the intrusion.
// ---------------------------------------------------------------------------

/// Checks one reject line of the binary: `t` is the loop time in
/// milliseconds (T040-E2: a decimal number below 30,000, not a multiple of
/// 50), then exactly `admission peer={peer} seq={seq} code={code} cached=false`.
fn assert_reject_line(line: &str, peer: u64, seq: u64, code: u8) {
    let rest = line
        .strip_prefix("crpg-server: reject t=")
        .unwrap_or_else(|| panic!("expected a reject line, got {line:?}"));
    let (t, rest) = rest.split_once(' ').expect("a time and a rejection");
    let t: u64 = t.parse().expect("t is a decimal number");
    assert!(t < 30_000, "t={t} is the loop time in milliseconds");
    assert_eq!(
        rest,
        format!("admission peer={peer} seq={seq} code={code} cached=false")
    );
}

/// B-29: player 2 ends the turn of `a`, which it does not control. Returns
/// the count of `StaleTick` re-sends the intrusion needed.
fn intrude(server: &mut Server, p2: &mut Player) -> u32 {
    let mut stale = 0;
    let mut observed = p2.observed();
    loop {
        let seq = p2.next_seq;
        p2.next_seq += 1;
        let bytes = rig::end_turn(2, p2.epoch, seq, observed, 1);
        p2.quic.try_send(&bytes).expect("client send");
        p2.read_until("the intrusion's receipt", |p| {
            p.receipts.iter().any(|(s, _, _)| *s == seq)
        });
        let (_, status, tick) = *p2
            .receipts
            .iter()
            .find(|(s, _, _)| *s == seq)
            .expect("the receipt");
        let line = server.next_line("the intrusion's reject line");
        match status {
            ReceiptStatus::Rejected(RejectionCode::NotAuthorized) => {
                assert_reject_line(&line, p2.peer, seq, 17);
                break;
            }
            ReceiptStatus::Rejected(RejectionCode::StaleTick) => {
                stale += 1;
                assert!(stale <= 3, "refused: a fourth StaleTick");
                assert_reject_line(&line, p2.peer, seq, 15);
                observed = tick;
            }
            other => panic!("refused: the intrusion's receipt is {other:?}, not code 17"),
        }
    }
    p2.handled = p2.receipts.len();
    stale
}

// ---------------------------------------------------------------------------
// B-30, B-31: the fight and its oracle.
// ---------------------------------------------------------------------------

/// B-30: both players react until both replicas show `b` dead.
fn fight(p1: &mut Player, p2: &mut Player) {
    let start = Instant::now();
    loop {
        p1.read();
        p2.read();
        p1.react();
        p2.react();
        if p1.sees_b_dead() && p2.sees_b_dead() {
            return;
        }
        assert!(start.elapsed() < rig::DEADLINE, "deadline: the fight");
        p1.quic.wait(Duration::from_millis(2));
        p2.quic.wait(Duration::from_millis(2));
    }
}

/// The `(actor, target)` replica ids of every `ActionResolved`, in order.
fn resolved_pairs(replica: &Replica) -> Vec<(u64, u64)> {
    replica
        .events
        .iter()
        .filter_map(|op| match op {
            DeltaOp::ActionResolved { actor, target, .. } => Some((actor.get(), target.get())),
            _ => None,
        })
        .collect()
}

/// B-31: the oracle authority after every resolved strike of `pairs`, in
/// order, computed from the definition's own opening world. The cast is the
/// fixture's `a`/`b`/`c` (replica ids 1..=3) with the campaign's strike.
fn mirror_after(definition: &GameDefinition, pairs: &[(u64, u64)]) -> HistoryWorld {
    let by_id: BTreeMap<u64, crpg_core::EntityId> = rig::standard_ids()
        .iter()
        .map(|(entity, id)| (*id, *entity))
        .collect();
    let mut oracle = walk_world(definition);
    for &(actor, target) in pairs {
        let action = CombatAction::UseAbility {
            actor: by_id[&actor],
            ability: fixture::strike(),
            target: by_id[&target],
        };
        oracle
            .perform_action(&action)
            .expect("the mirror accepts the same action");
        oracle
            .acknowledge(oracle.last_sequence())
            .expect("mirror acks");
    }
    oracle
}

/// B-31: the pinned end state, the equality of both replicas and the mirror,
/// and the control that the mirror one strike short differs.
fn assert_end_state(p1: &Player, p2: &Player, definition: &GameDefinition) {
    // From `campaigns/demo/walk` at seed 7: heroes `E` (id 1) and `Q` (id 2)
    // start at 10 health (`hero.json`, might 8, init 10), goblin `F` (id 3)
    // starts at 6 health (`goblin.json`, might 6, init 9); `minimal-d6` has no
    // initiative rule, so lower key acts first and ties break by entity id
    // (each round: 3, 1, 2). `strike.json` rolls 2d6 under `might` on
    // `roll-under.json` (success = 2 damage, failure = 0), yielding the 11
    // strikes below until `Q` (id 2) falls from 10 to 0 (taking 4 from 3 and
    // 6 from 1), `E` (id 1) takes 2+2+0 from 2 to end at 6, and `F` (id 3) is
    // untargeted at 6.
    let pinned = BTreeMap::from([(1, (6, 10, false)), (2, (0, 10, true)), (3, (6, 6, false))]);
    let order = vec![
        (3, 2),
        (1, 2),
        (2, 1),
        (3, 2),
        (1, 2),
        (2, 1),
        (3, 2),
        (1, 2),
        (2, 1),
        (3, 2),
        (1, 2),
    ];
    let grants = rig::full_grants();
    let ids = rig::standard_ids();
    let expected = rig::expected_state(&mirror_after(definition, &order), &grants, &ids);
    assert_eq!(
        expected.health, pinned,
        "the mirror's healths are the pinned ones"
    );
    let (r1, r2) = (p1.replica(), p2.replica());
    for (name, state) in [("player 1", &r1.state), ("player 2", &r2.state)] {
        assert_eq!(state.health, pinned, "{name}'s healths");
        assert_eq!(state.entered, BTreeSet::from([1, 2, 3]), "{name}'s entered");
        assert_eq!(*state, expected, "{name} against the mirror");
    }
    assert_eq!(r1.state, r2.state, "the two replicas agree");
    assert_eq!(
        r1.state.health.get(&2),
        Some(&(0, 10, true)),
        "the target is dead"
    );
    assert_eq!(resolved_pairs(&r1), order, "player 1's strikes");
    assert_eq!(resolved_pairs(&r2), order, "player 2's strikes");
    // Control: one strike short, the mirror's state is not the replicas'.
    let short_pairs = &order[..order.len() - 1];
    let short: State = rig::expected_state(&mirror_after(definition, short_pairs), &grants, &ids);
    assert_ne!(short, r1.state, "the comparison bites");
    assert_ne!(short, r2.state, "the comparison bites");
}

// ---------------------------------------------------------------------------
// B-32: the log of the whole run.
// ---------------------------------------------------------------------------

/// Every line is the start line, a reject line or the stop line; the rejects
/// are the intrusion's one code 17 and one code 15 per `StaleTick` re-send;
/// no line holds either credential's hex.
fn assert_lines(lines: &[String], stale: u32, saved: &Path) {
    assert_eq!(
        lines.last().map(String::as_str),
        Some(format!("crpg-server: stop reason=quit saved={}", saved.display()).as_str())
    );
    let rejects: Vec<&String> = lines
        .iter()
        .filter(|line| line.starts_with("crpg-server: reject "))
        .collect();
    let code17 = rejects.iter().filter(|l| l.contains(" code=17 ")).count();
    let code15 = rejects.iter().filter(|l| l.contains(" code=15 ")).count();
    assert_eq!(code17, 1, "one intrusion");
    assert_eq!(code15, stale as usize, "one code 15 per re-send");
    assert_eq!(rejects.len(), code17 + code15, "no other rejection");
    assert_eq!(lines.len(), rejects.len() + 2, "start, rejects, stop");
    for line in lines {
        assert!(
            !line.contains(&credential_hex(0x11)),
            "credential 1 in a line"
        );
        assert!(
            !line.contains(&credential_hex(0x22)),
            "credential 2 in a line"
        );
    }
}

// ---------------------------------------------------------------------------
// G1.
// ---------------------------------------------------------------------------

/// G1 (B-26 to B-32): the dedicated server, two real QUIC clients that fight
/// to identical visible state, a rejected message in the log, a clean quit
/// that saves. Control: the mirror one strike short differs from the replicas.
#[test]
fn dedicated_server_two_clients_fight_to_identical_state() {
    let s = setup();
    // T041-E2: the quit must write the save, not leave setup's file in place.
    let setup_save = std::fs::read(s.path("world.save")).expect("setup save");
    let definition = fixture::definition(&s.path("campaign"));
    let mut server = Server::spawn(&s.config_path());

    // B-28: player 1 first, player 2 after player 1's connect returned.
    let mut p1 = Player::connect(server.port, 0x11, 1, &[1, 3], 2);
    let mut p2 = Player::connect(server.port, 0x22, 2, &[2], 1);
    wait_first_frames(&mut p1, &mut p2);

    // B-29: one intrusion, logged as code 17 and not applied.
    let intrusion_stale = intrude(&mut server, &mut p2);

    // B-30, B-31: the fight and the comparison.
    fight(&mut p1, &mut p2);
    assert_end_state(&p1, &p2, &definition);

    // B-32: quit, exit 0, the save and the log.
    let stale = intrusion_stale + p1.stale_total + p2.stale_total;
    let (status, lines) = server.quit();
    assert_eq!(status.code(), Some(0), "a clean exit");
    let saved = s.path("world.save");
    assert_lines(&lines, stale, &saved);
    let loaded = load_host_file(&saved, &s.identity(), 9, 0);
    assert!(
        loaded.is_ok(),
        "the quit save loads: {:?}",
        loaded.as_ref().err()
    );
    let quit_save = std::fs::read(&saved).expect("quit save");
    assert_ne!(quit_save, setup_save, "the quit wrote the save (T041-E2)");
}
// ---------------------------------------------------------------------------
// T155e (= T041e): movement over the dedicated binary (G2, D71a).
// ---------------------------------------------------------------------------

use crpg_net::movement_v4::{
    decode_down, encode_intent, MoveBody, MoveDown, MoveIntent, MoveOutcome, MoveReceipt,
};
use crpg_net::outbox_v4::MoveOutbox;
use crpg_net::pool_v4::{
    GateMode, ReassemblyPoolV4, ReceiverIdV4, ReplicaUpdateV4, TransferLimitsV3,
};
use crpg_net::protocol::NetId;
use crpg_net::protocol_transfer::{TransferId, TransferUp};
use crpg_net::protocol_v3::{PauseRights, RejectionCode as MoveCode};
use crpg_net::protocol_v4::{Point, SessionEpoch};
use crpg_net::replica_v4::ReplicaWorldV4;
use crpg_net::transfer_v3;
use crpg_net_quic::{Channel, MOVEMENT_WIRE_VERSION};
use crpg_server::host::{DeliveryKind, Host, PeerHandle, TransferDisposition};

/// A raw wire point `[x, y, z]`.
fn pt(x: i32, y: i32, z: i32) -> Point {
    Point::new([x, y, z]).expect("within the wire bound")
}

/// One movement entry of the invitations file: `credential_hex` on `slot`, no
/// pause right (T196g; its control, grants and facts are the seat grant's).
fn movement_invitation_json(byte: u8, slot: &str) -> Value {
    let mut entry = fixture::invitation_entry(&credential_hex(byte), slot);
    entry["rights"] = json!({"pause": false, "unpause": false});
    entry
}

/// T196g's movement set-up on the two-slot fixture: the encounter carries an
/// engagement trigger so `Host::start` opens it in real time (Decision 2 B),
/// the save is started from that campaign at `SEED`, `X` is on `one` and `Y`
/// on `two` with no pause right, and the configuration adds `movement`.
fn movement_setup() -> fixture::Setup {
    let s = fixture::Setup::two_slots(SUITE, "t155e-g2");
    let encounter_path = s.path("campaign/encounters/first-blood.json");
    let mut encounter: Value =
        serde_json::from_slice(&std::fs::read(&encounter_path).expect("encounter reads"))
            .expect("encounter is JSON");
    encounter["engage"] = json!([{"type": "proximity", "value": {"distance": 262144}}]);
    std::fs::write(
        &encounter_path,
        serde_json::to_vec_pretty(&encounter).expect("json"),
    )
    .expect("writes the engagement trigger");
    let definition = fixture::definition(&s.path("campaign"));
    fixture::save_started(
        &s.path("world.save"),
        &definition,
        fixture::SEED,
        fixture::INCARNATION,
    );
    let invitations = json!([
        movement_invitation_json(0x11, "one"),
        movement_invitation_json(0x22, "two")
    ]);
    s.write_json("invitations.json", &invitations);
    let mut config = s.config();
    config["movement"] = json!(true);
    s.write_config(&config);
    s
}

/// Spawns the binary over `s` as [`Server::spawn`] does, and checks the
/// movement world's start line. Returns the server and that line.
fn spawn_movement(s: &fixture::Setup) -> (Server, String) {
    let mut child = Command::new(BIN)
        .arg("--config")
        .arg(s.config_path())
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawns the server");
    let stdin = child.stdin.take().expect("piped stdin");
    let stderr = child.stderr.take().expect("piped stderr");
    let (send, lines) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stderr).lines() {
            let Ok(line) = line else { break };
            if send.send(line).is_err() {
                break;
            }
        }
    });
    let mut server = Server {
        child,
        stdin,
        lines,
        port: 0,
        seen: Vec::new(),
    };
    let first = server.next_line("the start line");
    let port: u16 = first
        .strip_prefix("crpg-server: start listen=127.0.0.1:")
        .and_then(|rest| rest.split(' ').next())
        .and_then(|port| port.parse().ok())
        .unwrap_or_else(|| panic!("expected the start line, got {first:?}"));
    assert_eq!(
        first,
        format!(
            "crpg-server: start listen=127.0.0.1:{port} incarnation=8 pin={} nav=bound ai=off invitations=2 movement=on",
            rig::SERVER_A_PIN_HEX
        )
    );
    server.port = port;
    (server, first)
}

/// A movement player: one real `crpg-lane0/3` client, the lane-0 gate and
/// replica of `host_lane1.rs`'s `Client`, and the lane-1 outbox.
struct Mover {
    quic: QuicClient,
    epoch: [u8; 16],
    pool: ReassemblyPoolV4,
    rid: ReceiverIdV4,
    replica: ReplicaWorldV4,
    snapshot: Option<TransferId>,
    outbox: MoveOutbox,
    /// Every lane-1 receipt, in arrival order.
    receipts: Vec<MoveReceipt>,
    /// The first frame the lane stream delivered.
    first: Option<(Channel, Vec<u8>)>,
    started: Instant,
}

impl Mover {
    /// Connects with the credential of 32 bytes `byte`; the welcome is version
    /// 4 and its epoch holds incarnation 8 and handle `peer`.
    fn connect(port: u16, byte: u8, peer: u64) -> Mover {
        let hello = Hello {
            wire_version: MOVEMENT_WIRE_VERSION,
            credential: rig::credential(&[byte; 32]),
        };
        let server = SocketAddr::from(([127, 0, 0, 1], port));
        let quic =
            QuicClient::connect_movement(rig::client_config(ClientLimits::v1()), server, &hello)
                .unwrap_or_else(|error| panic!("mover {peer} cannot connect: {error:?}"));
        let welcome = quic.welcome();
        assert_eq!(welcome.wire_version, 4, "a version 4 welcome");
        assert_eq!(welcome.epoch, rig::epoch_of(8, peer), "incarnation 8");
        let epoch = welcome.epoch;
        let mut pool = ReassemblyPoolV4::new(TransferLimitsV3::v3()).expect("v3 limits");
        let rid = pool
            .add_receiver(epoch, GateMode::AwaitSnapshot)
            .expect("receiver");
        Mover {
            quic,
            epoch,
            pool,
            rid,
            replica: ReplicaWorldV4::new(SessionEpoch(epoch)),
            snapshot: None,
            outbox: MoveOutbox::new(epoch),
            receipts: Vec::new(),
            first: None,
            started: Instant::now(),
        }
    }

    /// Applies one lane-1 or datagram message: a receipt completes the oldest
    /// pending intent, a sample moves the replica's positions.
    fn take_down(&mut self, bytes: &[u8]) {
        match decode_down(bytes).expect("a lane-1 message decodes") {
            MoveDown::Receipt(receipt) => {
                self.outbox
                    .receive(&receipt)
                    .expect("the receipt completes the oldest pending intent");
                self.receipts.push(receipt);
            }
            MoveDown::Sample(sample) => {
                self.replica.apply_sample(&sample);
            }
        }
    }

    /// Reads everything available: lane-0 frames into the gate (publishing the
    /// first snapshot), then lane-1 frames and datagrams.
    fn pump(&mut self) {
        let now = self.started.elapsed().as_millis() as u64;
        loop {
            match self.quic.try_recv_channel() {
                Ok(Some((channel, bytes))) => {
                    if self.first.is_none() {
                        self.first = Some((channel, bytes.clone()));
                    }
                    match channel {
                        Channel::Resume => {}
                        Channel::Transfer => {
                            self.pool
                                .offer_transfer(self.rid, &bytes, now)
                                .expect("the gate accepts the transfer frame");
                        }
                        Channel::Lane0 => {
                            self.pool
                                .offer_delta(self.rid, &bytes, now)
                                .expect("the gate accepts the delta frame");
                        }
                    }
                }
                Ok(None) => break,
                Err(reason) => panic!("the connection closed: {reason:?}"),
            }
        }
        while let Some(update) = self.pool.pop_update(self.rid) {
            match update {
                ReplicaUpdateV4::Snapshot(publication) => {
                    self.snapshot = Some(publication.transfer);
                    self.replica.apply_snapshot(&publication).expect("applies");
                    let bytes = transfer_v3::encode_up(&TransferUp::Published {
                        epoch: self.epoch,
                        transfer: publication.transfer,
                    })
                    .expect("encodes");
                    self.quic
                        .try_send_channel(Channel::Transfer, &bytes)
                        .expect("publishes");
                }
                ReplicaUpdateV4::Delta(frame) => {
                    self.replica.apply_delta(&frame).expect("applies");
                }
            }
        }
        loop {
            match self.quic.try_recv_lane1() {
                Ok(Some(bytes)) => self.take_down(&bytes),
                Ok(None) => break,
                Err(reason) => panic!("the connection closed: {reason:?}"),
            }
        }
        loop {
            match self.quic.try_recv_datagram() {
                Ok(Some(bytes)) => self.take_down(&bytes),
                Ok(None) => break,
                Err(reason) => panic!("the connection closed: {reason:?}"),
            }
        }
    }

    /// Guard: pumps until `cond` holds, panicking `"deadline: {what}"` after
    /// `rig::DEADLINE`.
    fn until(&mut self, what: &str, cond: impl Fn(&Mover) -> bool) {
        let start = Instant::now();
        loop {
            self.pump();
            if cond(self) {
                return;
            }
            assert!(start.elapsed() < rig::DEADLINE, "deadline: {what}");
            self.quic.wait(Duration::from_millis(5));
        }
    }

    /// Waits for the first anchored image: a snapshot and three positions.
    fn ready(&mut self) {
        self.until("the first anchored positions", |m| {
            m.snapshot.is_some() && m.replica.positions().len() == 3
        });
    }

    /// Mints and sends one lane-1 intent for the replica entity `actor`;
    /// returns its encoded bytes.
    fn send(&mut self, actor: u64, body: MoveBody) -> Vec<u8> {
        let intent: MoveIntent = self
            .outbox
            .send(rig::n(actor), body)
            .expect("the window has room");
        let bytes = encode_intent(&intent).expect("encodes");
        self.quic.try_send_lane1(&bytes).expect("sends on lane 1");
        bytes
    }

    /// The disclosed positions without their ticks: `(point, moving)` by id.
    fn visible(&self) -> BTreeMap<NetId, (Point, bool)> {
        self.replica
            .positions()
            .iter()
            .map(|(id, state)| (*id, (state.point, state.moving)))
            .collect()
    }
}

/// The three movers at their start points, none moving: E (1), Q (2) and the
/// goblin F (3).
fn start_positions() -> BTreeMap<NetId, (Point, bool)> {
    BTreeMap::from([
        (rig::n(1), (pt(196608, 0, 327680), false)),
        (rig::n(2), (pt(196608, 0, 458752), false)),
        (rig::n(3), (pt(786432, 0, 393216), false)),
    ])
}

/// The three movers after both players' walks, none moving.
fn end_positions() -> BTreeMap<NetId, (Point, bool)> {
    BTreeMap::from([
        (rig::n(1), (pt(262144, 0, 65536), false)),
        (rig::n(2), (pt(196608, 0, 262144), false)),
        (rig::n(3), (pt(786432, 0, 393216), false)),
    ])
}

/// Step (2): the first lane-stream frame is the resume ticket, byte for byte
/// (`[0x91, 0x03, 0x30] ++ epoch ++ [0x20] ++ proof`, 52 bytes), and the first
/// anchored positions are the start points.
fn assert_first_image(mover: &Mover, credential: u8) {
    let mut message = b"crpg-resume-proof/1".to_vec();
    message.extend_from_slice(&mover.epoch);
    let mut ticket = vec![0x91, 0x03, 0x30];
    ticket.extend_from_slice(&mover.epoch);
    ticket.push(0x20);
    ticket.extend_from_slice(blake3::keyed_hash(&[credential; 32], &message).as_bytes());
    assert_eq!(ticket.len(), 52, "the ticket is 52 bytes");
    assert_eq!(mover.first, Some((Channel::Resume, ticket)));
    assert_eq!(mover.visible(), start_positions(), "the anchored positions");
}

/// Step (4): the receipts the player read, as `(seq, actor, rejection)`: a
/// `None` is an `Accepted` receipt, a `Some` the exact rejection. The outbox
/// holds nothing pending afterwards.
fn assert_receipts(mover: &Mover, expected: &[(u64, u64, Option<MoveCode>)]) {
    assert_eq!(mover.receipts.len(), expected.len(), "the receipt count");
    for (receipt, (seq, actor, rejection)) in mover.receipts.iter().zip(expected) {
        assert_eq!(receipt.epoch, mover.epoch);
        assert_eq!(receipt.seq, *seq);
        assert_eq!(receipt.actor, rig::n(*actor));
        match rejection {
            None => assert!(
                matches!(receipt.outcome, MoveOutcome::Accepted { .. }),
                "seq {seq}: {:?}",
                receipt.outcome
            ),
            Some(code) => assert_eq!(receipt.outcome, MoveOutcome::Rejected(*code), "seq {seq}"),
        }
    }
    assert!(
        mover.outbox.pending().is_empty(),
        "every intent is receipted"
    );
    assert_eq!(mover.outbox.processed_seq(), expected.len() as u64);
}

/// Step (4): the one reject line of a lane-1 refusal,
/// `crpg-server: reject t={t} move conn={c} peer=.. frame=.. len=.. seq=.. code=..`.
fn assert_move_reject_line(line: &str, peer: u64, frame: u64, len: usize, seq: u64, code: u8) {
    let rest = line
        .strip_prefix("crpg-server: reject t=")
        .unwrap_or_else(|| panic!("expected a reject line, got {line:?}"));
    let (t, rest) = rest.split_once(' ').expect("a time and a rejection");
    assert!(t.parse::<u64>().is_ok(), "t={t} is a decimal number");
    let rest = rest.strip_prefix("move conn=").expect("a move rejection");
    let (conn, rest) = rest.split_once(' ').expect("a connection and the rest");
    assert!(
        conn.parse::<u64>().is_ok(),
        "conn={conn} is a decimal number"
    );
    assert_eq!(
        rest,
        format!("peer={peer} frame={frame} len={len} seq={seq} code={code}")
    );
}

/// Step (5): guard until both players show `end` and nothing else.
fn wait_for_end(p1: &mut Mover, p2: &mut Mover) {
    let start = Instant::now();
    loop {
        p1.pump();
        p2.pump();
        if p1.visible() == end_positions() && p2.visible() == end_positions() {
            return;
        }
        assert!(
            start.elapsed() < rig::DEADLINE,
            "deadline: the end positions"
        );
        p1.quic.wait(Duration::from_millis(2));
        p2.quic.wait(Duration::from_millis(2));
    }
}

/// Step (6): the log is the start line, the one reject line and the stop
/// line, and no line holds either credential's hex.
fn assert_movement_lines(lines: &[String], start: &str, reject: &str, saved: &Path) {
    let stop = format!("crpg-server: stop reason=quit saved={}", saved.display());
    assert_eq!(lines, [start.to_owned(), reject.to_owned(), stop]);
    for line in lines {
        assert!(!line.contains(&credential_hex(0x11)), "credential 1");
        assert!(!line.contains(&credential_hex(0x22)), "credential 2");
    }
}

/// A fresh `bind_v4_peer` observer of the host, with its own gate and replica
/// (`host_lane1.rs`'s `Client`).
struct Observer {
    epoch: [u8; 16],
    pool: ReassemblyPoolV4,
    rid: ReceiverIdV4,
    replica: ReplicaWorldV4,
    snapshot: Option<TransferId>,
}

impl Observer {
    fn new(epoch: [u8; 16]) -> Observer {
        let mut pool = ReassemblyPoolV4::new(TransferLimitsV3::v3()).expect("v3 limits");
        let rid = pool
            .add_receiver(epoch, GateMode::AwaitSnapshot)
            .expect("receiver");
        Observer {
            epoch,
            pool,
            rid,
            replica: ReplicaWorldV4::new(SessionEpoch(epoch)),
            snapshot: None,
        }
    }

    /// Takes and acknowledges every entry of `peer`, then applies the updates.
    fn drain(&mut self, host: &mut Host, peer: PeerHandle) {
        let entries = host.take_delivery_entries(peer).expect("bound");
        for entry in &entries {
            match entry.kind {
                DeliveryKind::Transfer => {
                    self.pool
                        .offer_transfer(self.rid, &entry.bytes, 0)
                        .expect("the gate accepts the frame");
                }
                DeliveryKind::Delta => {
                    self.pool
                        .offer_delta(self.rid, &entry.bytes, 0)
                        .expect("the gate accepts the frame");
                }
            }
        }
        if let Some(last) = entries.last() {
            host.acknowledge_delivery(peer, last.ordinal).expect("acks");
        }
        while let Some(update) = self.pool.pop_update(self.rid) {
            match update {
                ReplicaUpdateV4::Snapshot(publication) => {
                    self.snapshot = Some(publication.transfer);
                    self.replica.apply_snapshot(&publication).expect("applies");
                }
                ReplicaUpdateV4::Delta(frame) => {
                    self.replica.apply_delta(&frame).expect("applies");
                }
            }
        }
    }
}

/// Step (7): the save at `s`'s path, loaded at incarnation 9, attached to the
/// campaign, and observed through a fresh `bind_v4_peer` session holding the
/// `one` seat grant, anchors `end` with nothing moving.
fn assert_saved_positions(s: &fixture::Setup, end: &BTreeMap<NetId, (Point, bool)>) {
    let definition = fixture::definition(&s.path("campaign"));
    let loaded =
        load_host_file(&s.path("world.save"), &s.identity(), 9, 0).expect("the quit save loads");
    let mut host = loaded.host;
    host.attach(&definition, 0, fixture::bootstrap())
        .expect("the quit save attaches");
    let grant = host.seat_grants()[0].clone();
    let rights = PauseRights {
        pause: false,
        unpause: false,
    };
    let peer = host
        .bind_v4_peer(
            grant.control.clone(),
            grant.disclosure.clone(),
            grant.facts.clone(),
            rights,
            0,
        )
        .expect("binds the observer");
    let mut observer = Observer::new(host.epoch(peer).expect("bound"));
    observer.drain(&mut host, peer);
    let bytes = transfer_v3::encode_up(&TransferUp::Published {
        epoch: observer.epoch,
        transfer: observer.snapshot.expect("a snapshot was published"),
    })
    .expect("encodes");
    assert_eq!(
        host.ingest_transfer(peer, &bytes, 0).expect("open"),
        TransferDisposition::Published
    );
    observer.drain(&mut host, peer);
    let seen: BTreeMap<NetId, (Point, bool)> = observer
        .replica
        .positions()
        .iter()
        .map(|(id, state)| (*id, (state.point, state.moving)))
        .collect();
    assert_eq!(&seen, end, "the save holds the end positions");
}

// ---------------------------------------------------------------------------
// G2.
// ---------------------------------------------------------------------------

/// G2 (D71a): the dedicated server in movement mode, two real `/3` clients
/// that walk their own movers to identical visible positions, a refused move
/// in the log and not applied, a clean quit whose save holds the same end
/// positions. Control: the start positions differ from the end positions.
#[test]
fn dedicated_server_two_clients_move_to_identical_positions() {
    let s = movement_setup();
    // T041-E2: the quit must write the save, not leave setup's file in place.
    let setup_save = std::fs::read(s.path("world.save")).expect("setup save");

    // (1) The start line (checked by the spawn).
    let (mut server, start_line) = spawn_movement(&s);

    // (2) Both players connect, get a ticket and anchor the start positions.
    let mut p1 = Mover::connect(server.port, 0x11, 1);
    let mut p2 = Mover::connect(server.port, 0x22, 2);
    p1.ready();
    p2.ready();
    assert_first_image(&p1, 0x11);
    assert_first_image(&p2, 0x22);
    // Control: the start positions are not the end positions.
    let (start, end) = (start_positions(), end_positions());
    assert_ne!(start[&rig::n(1)], end[&rig::n(1)], "n(1) walks");
    assert_ne!(start[&rig::n(2)], end[&rig::n(2)], "n(2) walks");
    assert_eq!(start[&rig::n(3)], end[&rig::n(3)], "n(3) stays");

    // (3) Each player walks its own mover; player 2 also tries n(1).
    let walk = |x, z| MoveBody::MoveTo {
        destination: pt(x, 0, z),
    };
    p1.send(1, walk(262144, 65536));
    p2.send(2, walk(196608, 262144));
    let intrusion = p2.send(1, walk(262144, 262144));

    // (4) Receipts, and the one reject line.
    p1.until("player 1's receipt", |m| m.receipts.len() == 1);
    p2.until("player 2's receipts", |m| m.receipts.len() == 2);
    assert_receipts(&p1, &[(1, 1, None)]);
    assert_receipts(&p2, &[(1, 2, None), (2, 1, Some(MoveCode::NotAuthorized))]);
    let reject = server.next_line("the intrusion's reject line");
    assert_move_reject_line(&reject, 2, 2, intrusion.len(), 2, 17);

    // (5) Samples bring both replicas to the same end positions.
    wait_for_end(&mut p1, &mut p2);
    assert_eq!(p1.visible(), end, "player 1's positions");
    assert_eq!(p2.visible(), end, "player 2's positions");
    assert_eq!(p1.visible(), p2.visible(), "the two replicas agree");

    // (6) Quit: exit 0, and a log of exactly the start, the reject and the stop.
    let (status, lines) = server.quit();
    assert_eq!(status.code(), Some(0), "a clean exit");
    let saved = s.path("world.save");
    assert_movement_lines(&lines, &start_line, &reject, &saved);

    // (7) The save, read only after the quit has exited, anchors the same
    // end positions.
    let quit_save = std::fs::read(&saved).expect("quit save");
    assert_ne!(quit_save, setup_save, "the quit wrote the save (T041-E2)");
    assert_saved_positions(&s, &end);
}
