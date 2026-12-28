//! T155d acceptance suite (`tasks/T155.md` B-M1..B-M6, SM1..SM4), on T196g's
//! campaign-directory fixture: the dedicated binary with `"movement": true`,
//! black box.
//!
//! As `tests/server_binary.rs` (T040b), whose `Server`, `hello` and
//! `assert_no_credential` are copied below: every case spawns the built
//! `crpg-server` over a fresh directory of files holding a copy of
//! `campaigns/demo/walk` and a save started from it, and asserts on its exit
//! code, standard error, files and the QUIC clients it answers. The movement
//! client calls are those of `tests/host_quic_move_resume.rs` and
//! `tests/host_quic_move.rs`. Every wait is a guard that panics `"deadline"`
//! after `rig::DEADLINE` of real time, never an oracle.

#[path = "support/binary_fixture.rs"]
mod fixture;

#[path = "support/quic_host_rig.rs"]
mod rig;

use std::io::{BufRead, BufReader, Write};
use std::net::SocketAddr;
use std::path::Path;
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crpg_net::codec_v4;
use crpg_net::movement_v4::{encode_intent, MoveBody, MoveIntent};
use crpg_net::pool_v4::{
    GateMode, ReassemblyPoolV4, ReceiverIdV4, ReplicaUpdateV4, TransferLimitsV3,
};
use crpg_net::protocol::{NetId, LANE_COMBAT};
use crpg_net::protocol_transfer::{TransferId, TransferUp};
use crpg_net::protocol_v3::{DeltaOp as OpV3, PauseRights, ReceiptStatus, RejectionCode};
use crpg_net::protocol_v4::{DeltaOp, IntentBody, IntentFrame, SessionEpoch};
use crpg_net::replica_v3::PauseState;
use crpg_net::replica_v4::ReplicaWorldV4;
use crpg_net::transfer_v3;
use crpg_net_quic::{
    Channel, ClientLimits, ConnectError, Framing, Hello, QuicClient, MOVEMENT_WIRE_VERSION,
};
use serde_json::{json, Value};

use fixture::{hex, invitation_entry, start_line, x, y, Setup};

const BIN: &str = env!("CARGO_BIN_EXE_crpg-server");

/// The suite's case directories.
const SUITE: &str = "server_binary_movement";

/// A fresh one-slot case directory named `name`.
fn setup(name: &str) -> Setup {
    Setup::new(SUITE, name)
}

/// Runs the binary over `s` to its end with no standard input; returns the
/// exit code and every standard error line.
fn run_to_exit(s: &Setup) -> (i32, Vec<String>) {
    let mut server = Server::spawn(&s.config_path(), false);
    let status = server.wait();
    let lines = server.rest();
    (status.code().expect("exits with a code"), lines)
}

// ---------------------------------------------------------------------------
// The process under test.
// ---------------------------------------------------------------------------

/// The fields of the start line.
struct Start {
    line: String,
    port: u16,
}

/// A spawned server with its standard error read on a helper thread.
struct Server {
    child: Child,
    stdin: Option<ChildStdin>,
    lines: Receiver<String>,
    reader: Option<JoinHandle<()>>,
    seen: Vec<String>,
}

impl Server {
    /// Spawns the binary over `config`. `open_stdin`: standard input is a pipe
    /// the case keeps open; otherwise it is closed at spawn.
    fn spawn(config: &Path, open_stdin: bool) -> Server {
        let mut child = Command::new(BIN)
            .arg("--config")
            .arg(config)
            .stdin(if open_stdin {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawns the server");
        let stdin = child.stdin.take();
        let stderr = child.stderr.take().expect("piped stderr");
        let (send, lines) = mpsc::channel();
        let reader = std::thread::spawn(move || {
            let mut reader = BufReader::new(stderr);
            loop {
                let mut buf = Vec::new();
                match reader.read_until(b'\n', &mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {
                        let text = String::from_utf8_lossy(&buf).into_owned();
                        assert!(text.ends_with('\n'), "every line ends with a newline");
                        let _ = send.send(text[..text.len() - 1].to_owned());
                    }
                }
            }
        });
        Server {
            child,
            stdin,
            lines,
            reader: Some(reader),
            seen: Vec::new(),
        }
    }

    /// The next standard error line.
    fn next_line(&mut self) -> String {
        match self.lines.recv_timeout(rig::DEADLINE) {
            Ok(line) => {
                self.seen.push(line.clone());
                line
            }
            Err(RecvTimeoutError::Timeout) => panic!("deadline: a standard error line"),
            Err(RecvTimeoutError::Disconnected) => {
                panic!("standard error closed; lines so far: {:?}", self.seen)
            }
        }
    }

    /// Reads the start line and parses its port.
    fn start(&mut self) -> Start {
        let line = self.next_line();
        let rest = line
            .strip_prefix("crpg-server: start listen=127.0.0.1:")
            .unwrap_or_else(|| panic!("expected the start line, got {line:?}"));
        let port = rest
            .split(' ')
            .next()
            .and_then(|p| p.parse().ok())
            .unwrap_or_else(|| panic!("no port in {line:?}"));
        Start { line, port }
    }

    /// Writes text to standard input.
    fn send(&mut self, text: &str) {
        let stdin = self.stdin.as_mut().expect("standard input is open");
        stdin.write_all(text.as_bytes()).expect("writes stdin");
        stdin.flush().expect("flushes stdin");
    }

    /// Waits for the process to end, at most `rig::DEADLINE`.
    fn wait(&mut self) -> ExitStatus {
        let start = Instant::now();
        loop {
            if let Some(status) = self.child.try_wait().expect("try_wait") {
                return status;
            }
            assert!(start.elapsed() < rig::DEADLINE, "deadline: the exit");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// Every remaining standard error line, once the process has ended.
    fn rest(&mut self) -> Vec<String> {
        while let Ok(line) = self.lines.recv_timeout(rig::DEADLINE) {
            self.seen.push(line);
        }
        if let Some(reader) = self.reader.take() {
            reader.join().expect("reader ends");
        }
        self.seen.clone()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// A `/2` hello with `credential` to the server on `port`.
fn hello(port: u16, credential: &[u8]) -> Result<QuicClient, ConnectError> {
    let server = SocketAddr::from(([127, 0, 0, 1], port));
    let hello = Hello {
        wire_version: rig::version_byte(rig::V2),
        credential: rig::credential(credential),
    };
    QuicClient::connect_framed(
        rig::client_config(ClientLimits::v1()),
        server,
        &hello,
        Framing::V2,
    )
}

/// No line holds either credential's hex.
fn assert_no_credential(lines: &[String]) {
    for line in lines {
        assert!(!line.contains(&hex(&x())), "credential X in {line:?}");
        assert!(!line.contains(&hex(&y())), "credential Y in {line:?}");
    }
}
// ---------------------------------------------------------------------------
// The movement set-up (T155d).
// ---------------------------------------------------------------------------

/// A movement entry for `credential_hex` on `slot`: no pause right.
fn movement_entry(credential_hex: &str, slot: &str) -> Value {
    let mut entry = invitation_entry(credential_hex, slot);
    entry["rights"] = json!({"pause": false, "unpause": false});
    entry
}

/// The default configuration plus `"movement": true`.
fn movement_config(setup: &Setup) -> Value {
    let mut config = setup.config();
    config["movement"] = json!(true);
    config
}

/// A set-up whose invitations file holds one movement entry for `X` on the
/// implicit `"player"` slot and whose configuration is [`movement_config`].
fn movement_setup(name: &str) -> Setup {
    let s = setup(name);
    s.write_json(
        "invitations.json",
        &json!([movement_entry(&hex(&x()), "player")]),
    );
    s.write_config(&movement_config(&s));
    s
}

/// A movement (`crpg-lane0/3`) client of `X` on `port`.
fn connect_movement(port: u16) -> Result<QuicClient, ConnectError> {
    let server = SocketAddr::from(([127, 0, 0, 1], port));
    let hello = Hello {
        wire_version: MOVEMENT_WIRE_VERSION,
        credential: rig::credential(&x()),
    };
    QuicClient::connect_movement(rig::client_config(ClientLimits::v1()), server, &hello)
}

/// The canonical bytes of a `Halt` intent.
fn halt_bytes(epoch: [u8; 16], seq: u64, actor: u64) -> Vec<u8> {
    encode_intent(&MoveIntent {
        epoch,
        seq,
        actor: NetId::new(actor).expect("nonzero"),
        body: MoveBody::Halt,
    })
    .expect("encodes")
}

/// The first lane-stream frame the client reads, guarded by `rig::DEADLINE`.
fn first_frame(client: &mut QuicClient) -> (Channel, Vec<u8>) {
    let start = Instant::now();
    loop {
        match client.try_recv_channel() {
            Ok(Some(entry)) => return entry,
            Ok(None) => {}
            Err(reason) => panic!("the connection closed first: {reason:?}"),
        }
        assert!(start.elapsed() < rig::DEADLINE, "deadline: the first frame");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Asserts one failed run: exit 1, one line starting `crpg-server: error `.
fn assert_one_error(result: &(i32, Vec<String>)) -> &str {
    assert_eq!(result.0, 1, "{:?}", result.1);
    assert_eq!(result.1.len(), 1, "{:?}", result.1);
    assert!(
        result.1[0].starts_with("crpg-server: error "),
        "{:?}",
        result.1
    );
    &result.1[0]
}

/// One refused run: exit 1, exactly the one line `expected`, sidecar `7\n`.
fn assert_refused(setup: &Setup, expected: &str) {
    let result = run_to_exit(setup);
    assert_eq!(assert_one_error(&result), expected);
    assert_eq!(setup.sidecar(), "7\n");
}

// ---------------------------------------------------------------------------
// SM1 `movement_config_errors_spend_nothing` (B-M1, B-M2).
// ---------------------------------------------------------------------------

#[test]
fn movement_config_errors_spend_nothing() {
    // B-M2: a movement entry without rights.
    let s = movement_setup("sm1_no_rights");
    s.write_json(
        "invitations.json",
        &json!([invitation_entry(&hex(&x()), "player")]),
    );
    assert_refused(
        &s,
        "crpg-server: error invitations: entry 0: movement needs rights",
    );

    // B-M2: a movement entry without rights, as the second entry.
    let s = Setup::two_slots(SUITE, "sm1_no_rights_second");
    s.write_json(
        "invitations.json",
        &json!([
            movement_entry(&hex(&x()), "one"),
            invitation_entry(&hex(&y()), "two")
        ]),
    );
    s.write_config(&movement_config(&s));
    assert_refused(
        &s,
        "crpg-server: error invitations: entry 1: movement needs rights",
    );

    // B-M2: the default (combat) config with a movement entry's rights.
    let s = setup("sm1_combat_with_rights");
    s.write_json(
        "invitations.json",
        &json!([movement_entry(&hex(&x()), "player")]),
    );
    assert_refused(
        &s,
        "crpg-server: error invitations: entry 0: rights need movement",
    );

    // A `movement` that is not a boolean is a configuration error.
    let s = setup("sm1_not_a_bool");
    let mut config = movement_config(&s);
    config["movement"] = json!("yes");
    s.write_config(&config);
    let result = run_to_exit(&s);
    let line = assert_one_error(&result);
    assert!(line.starts_with("crpg-server: error config: "), "{line}");
    assert_eq!(
        s.sidecar(),
        "7
"
    );
}

// ---------------------------------------------------------------------------
// SM2 `movement_endpoint_serves_v4_and_issues_a_ticket` (B-M3..B-M5).
// ---------------------------------------------------------------------------

#[test]
fn movement_endpoint_serves_v4_and_issues_a_ticket() {
    let s = movement_setup("sm2");
    let mut server = Server::spawn(&s.config_path(), true);
    let start = server.start();
    assert_eq!(
        start.line,
        start_line(start.port, 8, "off") + " movement=on"
    );

    let mut client = connect_movement(start.port).expect("a movement hello connects");
    let welcome = client.welcome();
    assert_eq!(welcome.wire_version, 4);
    assert_eq!(welcome.epoch, rig::epoch_of(8, 1));

    // The first lane-stream frame is the resume ticket, byte for byte.
    let mut message = b"crpg-resume-proof/1".to_vec();
    message.extend_from_slice(&welcome.epoch);
    let mut ticket = vec![0x91, 0x03, 0x30];
    ticket.extend_from_slice(&welcome.epoch);
    ticket.push(0x20);
    ticket.extend_from_slice(blake3::keyed_hash(&[0x11; 32], &message).as_bytes());
    assert_eq!(first_frame(&mut client), (Channel::Resume, ticket));

    // A `/2` hello does not reach the movement endpoint.
    assert!(matches!(
        hello(start.port, &x()),
        Err(ConnectError::Handshake)
    ));

    server.send("quit\n");
    assert_eq!(server.wait().code(), Some(0));
    let lines = server.rest();
    assert_eq!(
        lines.last().expect("a last line"),
        &format!(
            "crpg-server: stop reason=quit saved={}",
            s.path("world.save").display()
        )
    );
    assert_no_credential(&lines);
    assert!(s.loads_at(9));
    assert!(!s.loads_at(8));
}

// ---------------------------------------------------------------------------
// SM3 `the_combat_endpoint_is_unchanged` (B-M3, B-M5).
// ---------------------------------------------------------------------------

#[test]
fn the_combat_endpoint_is_unchanged() {
    let s = setup("sm3");
    let mut server = Server::spawn(&s.config_path(), true);
    let start = server.start();
    assert_eq!(start.line, start_line(start.port, 8, "off"));
    assert!(matches!(
        connect_movement(start.port),
        Err(ConnectError::Handshake)
    ));
    assert!(hello(start.port, &x()).is_ok());
}

// ---------------------------------------------------------------------------
// SM4 `a_refused_move_is_a_reject_line` (B-M6, T155c C-5).
// ---------------------------------------------------------------------------

#[test]
fn a_refused_move_is_a_reject_line() {
    let s = movement_setup("sm4");
    let mut server = Server::spawn(&s.config_path(), true);
    let start = server.start();
    let mut client = connect_movement(start.port).expect("a movement hello connects");

    // Actor 3 is not in `X`'s control (`[E, Q]`, NetIds 1 and 2): refused at
    // admission.
    let frame = halt_bytes(client.welcome().epoch, 1, 3);
    client.try_send_lane1(&frame).expect("sends on lane 1");

    let line = server.next_line();
    let rest = line
        .strip_prefix("crpg-server: reject t=")
        .unwrap_or_else(|| panic!("expected a reject line, got {line:?}"));
    let (t, rest) = rest.split_once(' ').expect("a time and a rejection");
    assert!(
        !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit()),
        "{line:?}"
    );
    let rest = rest.strip_prefix("move conn=").expect("a move rejection");
    let (conn, rest) = rest.split_once(' ').expect("a connection and the rest");
    assert!(
        !conn.is_empty() && conn.bytes().all(|b| b.is_ascii_digit()),
        "{line:?}"
    );
    assert_eq!(
        rest,
        format!("peer=1 frame=1 len={} seq=1 code=17", frame.len())
    );

    server.send("quit\n");
    assert_eq!(server.wait().code(), Some(0));
    assert_no_credential(&server.rest());
}

// ---------------------------------------------------------------------------
// Fix round A: the new configuration's refusals and the invitation's mapping.
// ---------------------------------------------------------------------------

/// B-M1: `"movement": false` and `"movement": null` are the combat wire
/// exactly: the combat start line, a `/3` hello refused, and a movement
/// entry refused as a combat world refuses it.
#[test]
fn movement_false_is_the_combat_wire() {
    for (name, value) in [("sm5_false", json!(false)), ("sm5_null", json!(null))] {
        // The start line and the endpoint are the default's.
        let s = setup(name);
        let mut config = s.config();
        config["movement"] = value.clone();
        s.write_config(&config);
        let mut server = Server::spawn(&s.config_path(), true);
        let start = server.start();
        assert_eq!(start.line, start_line(start.port, 8, "off"));
        assert!(matches!(
            connect_movement(start.port),
            Err(ConnectError::Handshake)
        ));
        assert!(hello(start.port, &x()).is_ok());
        drop(server);

        // A movement entry is refused as in a combat world.
        let s = setup(&format!("{name}_entry"));
        let mut config = s.config();
        config["movement"] = value;
        s.write_config(&config);
        s.write_json(
            "invitations.json",
            &json!([movement_entry(&hex(&x()), "player")]),
        );
        assert_refused(
            &s,
            "crpg-server: error invitations: entry 0: rights need movement",
        );
    }
}

/// B-M2: in a combat world an entry carrying `rights` is refused, naming its
/// own index (entry 1, after a good entry 0); `facts` is an unknown key.
#[test]
fn combat_entry_with_rights_or_facts_is_refused() {
    // Only `rights`, as the second entry of the two-slot plan.
    let s = Setup::two_slots(SUITE, "sm6_only_rights");
    s.write_json(
        "invitations.json",
        &json!([
            invitation_entry(&hex(&x()), "one"),
            movement_entry(&hex(&y()), "two")
        ]),
    );
    assert_refused(
        &s,
        "crpg-server: error invitations: entry 1: rights need movement",
    );

    // `facts` is an unknown key of an invitation entry.
    let s = setup("sm6_facts_unknown");
    s.write_json(
        "invitations.json",
        &json!([{
            "credential": hex(&x()),
            "slot": "player",
            "facts": {"entities": []}
        }]),
    );
    let result = run_to_exit(&s);
    let line = assert_one_error(&result);
    assert!(
        line.starts_with("crpg-server: error invitations: unknown field `facts`, expected "),
        "{line}"
    );
    assert_eq!(s.sidecar(), "7\n");
}

/// Where in an entry a case adds the unknown key.
type Place = fn(&mut Value) -> &mut Value;

/// The unknown key every `deny_unknown_fields` case adds.
const UNKNOWN_KEY: &str = "bogus";

/// Each invitation type left by T196g (the entry and its `rights`) refuses an
/// unknown key inside it: exit 1, one line, serde's `unknown field` text
/// under the `invitations` prefix, sidecar unchanged.
#[test]
fn unknown_keys_in_the_new_invitation_types_are_refused() {
    let places: [(&str, Place); 2] = [("entry", |e| e), ("rights", |e| &mut e["rights"])];
    for (name, place) in places {
        let s = setup(&format!("sm7_{name}"));
        let mut entry = movement_entry(&hex(&x()), "player");
        place(&mut entry)[UNKNOWN_KEY] = json!(1);
        s.write_json("invitations.json", &json!([entry]));
        s.write_config(&movement_config(&s));
        let result = run_to_exit(&s);
        let line = assert_one_error(&result);
        assert!(
            line.starts_with(&format!(
                "crpg-server: error invitations: unknown field `{UNKNOWN_KEY}`, expected "
            )),
            "{name}: {line}"
        );
        assert_eq!(s.sidecar(), "7\n");
    }
}
// ---------------------------------------------------------------------------
// The invitation's mapping, seen by a movement client (M9d-M9g, M10-M11).
// ---------------------------------------------------------------------------

/// The movement entry of `X` on the implicit `"player"` slot with `rights`
/// (`[pause, unpause]`). T196g: control, disclosure and facts are the seat
/// grant's, so only the rights vary per invitation.
fn rights_entry(rights: [bool; 2]) -> Value {
    let mut entry = invitation_entry(&hex(&x()), "player");
    entry["rights"] = json!({"pause": rights[0], "unpause": rights[1]});
    entry
}

/// A movement client that keeps a v4 replica of what the server sends and
/// records every lane-0 receipt (the reading half of
/// `tests/host_lane1.rs`'s `Client`, over a real connection).
struct Viewer {
    client: QuicClient,
    epoch: [u8; 16],
    pool: ReassemblyPoolV4,
    rid: ReceiverIdV4,
    replica: ReplicaWorldV4,
    snapshot: Option<TransferId>,
    receipts: Vec<(u64, ReceiptStatus)>,
    started: Instant,
}

impl Viewer {
    fn connect(port: u16) -> Viewer {
        let client = connect_movement(port).expect("a movement hello connects");
        let epoch = client.welcome().epoch;
        let mut pool = ReassemblyPoolV4::new(TransferLimitsV3::v3()).expect("v3 limits");
        let rid = pool
            .add_receiver(epoch, GateMode::AwaitSnapshot)
            .expect("receiver");
        Viewer {
            client,
            epoch,
            pool,
            rid,
            replica: ReplicaWorldV4::new(SessionEpoch(epoch)),
            snapshot: None,
            receipts: Vec::new(),
            started: Instant::now(),
        }
    }

    /// Reads everything available, feeds the gate and applies what it
    /// releases; publishes the first snapshot.
    fn pump(&mut self) {
        let now = self.started.elapsed().as_millis() as u64;
        loop {
            match self.client.try_recv_channel() {
                Ok(Some((Channel::Resume, _))) => {}
                Ok(Some((Channel::Transfer, bytes))) => {
                    self.pool
                        .offer_transfer(self.rid, &bytes, now)
                        .expect("the gate accepts the transfer frame");
                }
                Ok(Some((Channel::Lane0, bytes))) => {
                    self.pool
                        .offer_delta(self.rid, &bytes, now)
                        .expect("the gate accepts the delta frame");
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
                    self.client
                        .try_send_channel(Channel::Transfer, &bytes)
                        .expect("publishes");
                }
                ReplicaUpdateV4::Delta(frame) => {
                    for op in &frame.ops {
                        if let DeltaOp::V3(OpV3::Receipt { seq, status, .. }) = op {
                            self.receipts.push((*seq, *status));
                        }
                    }
                    self.replica.apply_delta(&frame).expect("applies");
                }
            }
        }
    }

    /// Guard: pumps until `cond` holds, panicking `"deadline"` after
    /// `rig::DEADLINE`.
    fn until(&mut self, what: &str, cond: impl Fn(&Viewer) -> bool) {
        let start = Instant::now();
        loop {
            self.pump();
            if cond(self) {
                return;
            }
            assert!(start.elapsed() < rig::DEADLINE, "deadline: {what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Waits for the first anchored image: a snapshot and the host facts.
    fn ready(&mut self) {
        self.until("the first anchored image", |v| {
            v.snapshot.is_some() && v.replica.v3().host_facts().is_some()
        });
    }

    /// Sends one lane-0 intent for the actor `n(actor)`.
    fn send(&mut self, seq: u64, actor: u64, body: IntentBody) {
        let bytes = codec_v4::encode_intent(&IntentFrame {
            epoch: self.epoch,
            lane: LANE_COMBAT,
            seq,
            observed_tick: self.replica.v3().server_tick(),
            actor: NetId::new(actor).expect("nonzero"),
            body,
        })
        .expect("encodes");
        self.client
            .try_send_channel(Channel::Lane0, &bytes)
            .expect("sends on lane 0");
    }

    /// Guard: the receipt of `seq`.
    fn receipt(&mut self, seq: u64) -> ReceiptStatus {
        self.until("a receipt", |v| v.receipts.iter().any(|(s, _)| *s == seq));
        self.receipts
            .iter()
            .find(|(s, _)| *s == seq)
            .map(|(_, status)| *status)
            .expect("the receipt is there")
    }
}

/// What the first image must show under T196g: the seat grant's control
/// (`E` and `Q`, replica ids 1 and 2), its all-flag creature disclosure, its
/// pools-only fact grant (no effects, stats, tags or encounter/host facts),
/// the standing order follows control, and the host facts carry the
/// invitation's rights.
fn assert_image_follows(viewer: &Viewer, rights: [bool; 2]) {
    let replica = viewer.replica.v3();
    let rows = replica.entities();
    assert_eq!(rows.len(), 3);
    for (i, row) in rows.iter().enumerate() {
        let id = i as u64 + 1;
        let controlled = id <= 2;
        assert_eq!(row.net_id, NetId::new(id).expect("nonzero"));
        assert_eq!(
            [
                row.facts.pools.is_some(),
                row.facts.effects.is_some(),
                row.facts.stats.is_some(),
                row.facts.tags.is_some(),
                row.facts.order.is_some(),
            ],
            [controlled, false, false, false, controlled],
            "entity {i}"
        );
    }
    let encounter = replica.encounter();
    assert_eq!(
        [
            encounter.mode.is_some(),
            encounter.pending_mode.is_some(),
            encounter.clock.is_some(),
            replica.timeline().is_some(),
        ],
        [false, false, false, false]
    );
    let host = replica.host_facts().expect("host facts");
    assert_eq!(
        host.rights,
        PauseRights {
            pause: rights[0],
            unpause: rights[1],
        }
    );
    assert!(host.auto_pause.is_none());
    assert!(host.turn_timer_ms.is_none());
}

/// The viewer's pause state as a plain value.
fn assert_pause(viewer: &Viewer, expected: PauseState) {
    assert_eq!(viewer.replica.v3().pause(), Some(expected));
}

/// Runs the binary over `rights` and checks, as the client of the invitation,
/// the first image, then a `Pause` by actor `n(actor)` and an `Unpause`.
/// Returns the observed `(pause_receipt, unpause_receipt)` pair.
fn run_flagged(name: &str, rights: [bool; 2], actor: u64) -> (ReceiptStatus, ReceiptStatus) {
    let s = setup(name);
    s.write_json("invitations.json", &json!([rights_entry(rights)]));
    s.write_config(&movement_config(&s));
    let mut server = Server::spawn(&s.config_path(), true);
    let start = server.start();
    let mut viewer = Viewer::connect(start.port);
    viewer.ready();
    assert_image_follows(&viewer, rights);

    // `Pause` needs the `pause` right; its reason is withheld (no host fact
    // grants the seat).
    let [pause, unpause] = rights;
    let paused = PauseState::Paused { reason: None };
    viewer.send(1, actor, IntentBody::Pause);
    let pause_receipt = viewer.receipt(1);
    if pause {
        assert_eq!(pause_receipt, ReceiptStatus::Applied);
        viewer.until("the pause", |v| v.replica.v3().pause() == Some(paused));
        assert_pause(&viewer, paused);
    } else {
        assert_eq!(
            pause_receipt,
            ReceiptStatus::Rejected(RejectionCode::NoPauseRight)
        );
        assert_pause(&viewer, PauseState::Running);
    }

    // `Unpause` needs the `unpause` right (an unpause of a running host is
    // applied and changes nothing).
    viewer.send(2, actor, IntentBody::Unpause);
    let unpause_receipt = viewer.receipt(2);
    if unpause {
        assert_eq!(unpause_receipt, ReceiptStatus::Applied);
        viewer.until("the unpause", |v| {
            v.replica.v3().pause() == Some(PauseState::Running)
        });
        assert_pause(&viewer, PauseState::Running);
    } else {
        assert_eq!(
            unpause_receipt,
            ReceiptStatus::Rejected(RejectionCode::NoPauseRight)
        );
        // Still as the pause left it.
        assert_pause(&viewer, if pause { paused } else { PauseState::Running });
    }

    server.send("quit\n");
    assert_eq!(server.wait().code(), Some(0));
    assert_no_credential(&server.rest());
    (pause_receipt, unpause_receipt)
}

/// B-M4: a movement invitation's `rights` reach the host field for field and
/// the first image is the seat grant's shape. This run may pause, may not
/// unpause; actor 1 (`E`) is one of the seat's controlled actors.
#[test]
fn invitation_mapping_pause_allowed_unpause_denied() {
    assert_eq!(
        run_flagged("sm8_pause_only", [true, false], 1),
        (
            ReceiptStatus::Applied,
            ReceiptStatus::Rejected(RejectionCode::NoPauseRight),
        )
    );
}

/// B-M4, the other polarity: this run may not pause, may unpause; actor 2
/// (`Q`) is the other controlled actor.
#[test]
fn invitation_mapping_pause_denied_unpause_allowed() {
    assert_eq!(
        run_flagged("sm8_unpause_only", [false, true], 2),
        (
            ReceiptStatus::Rejected(RejectionCode::NoPauseRight),
            ReceiptStatus::Applied,
        )
    );
}
