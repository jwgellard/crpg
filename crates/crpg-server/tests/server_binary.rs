//! T040b acceptance suite (`tasks/T040.md` S1-S11, B-10 to B-19), on T196g's
//! campaign-directory fixture (`tasks/T196.md` T196g, G1–G8): the dedicated
//! binary, black box.
//!
//! Every case spawns the built `crpg-server` (`CARGO_BIN_EXE_crpg-server`)
//! over a fresh directory of files holding a copy of `campaigns/demo/walk`,
//! a save started from it, and asserts on what the process does: its exit
//! code, its standard output and error, the files it leaves, and the QUIC
//! clients it answers. The rig is `tests/support/quic_host_rig.rs` and the
//! fixture `tests/support/binary_fixture.rs`. Every wait is a guard that panics
//! `"deadline"` after `rig::DEADLINE` of real time, never an oracle.

#[path = "support/binary_fixture.rs"]
mod fixture;

#[path = "support/quic_host_rig.rs"]
mod rig;

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::net::SocketAddr;
use std::path::Path;
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crpg_net::facts_v3::EncounterGrants;
use crpg_net::pool_v3::{GateMode, ReassemblyPoolV3, ReplicaUpdateV3, TransferLimitsV3};
use crpg_net::protocol_transfer::TransferUp;
use crpg_net::protocol_v2::DeltaOp;
use crpg_net::protocol_v3::{EncounterMode as NetMode, PauseRights, SessionEpoch};
use crpg_net::replica_v3::ReplicaWorldV3;
use crpg_net::transfer_v3;
use crpg_net_quic::{ClientLimits, ConnectError, Framing, Hello, QuicClient};
use crpg_persist::load_file;
use crpg_server::host::{
    Bootstrap, DeliveryKind, FactGrants, Host, HostSettings, TransferDisposition,
    DEFAULT_HOST_GRANTS,
};
use crpg_server::save::{load_host_file, save_host_file, SaveIdentity, HOST_SAVE_KIND};
use crpg_server::serve::load_definition;
use crpg_sim::EncounterMode;
use rustls_pki_types::pem::PemObject;
use rustls_pki_types::{CertificateDer, PrivatePkcs8KeyDer};
use serde_json::{json, Value};

use fixture::{hex, invitation_entry, start_line, u, x, y, Setup};

const BIN: &str = env!("CARGO_BIN_EXE_crpg-server");

/// The two usage lines of `--help`.
const USAGE: &str = "Usage: crpg-server --config <path>\n       crpg-server --help | --version\n";

/// The line a loaded save without a content digest prints once (G-1).
const LEGACY_LINE: &str = "crpg-server: save has no content digest; the next save stamps it";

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
        let mut command = Command::new(BIN);
        command.arg("--config").arg(config);
        Server::spawn_command(command, open_stdin)
    }

    /// Spawns `command` with the standard streams and stderr reader set up.
    fn spawn_command(mut command: Command, open_stdin: bool) -> Server {
        let mut child = command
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

    /// Kills the process and reaps it.
    fn kill(&mut self) {
        self.child.kill().expect("kills the server");
        let _ = self.child.wait();
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Runs the binary over `s` to its end with no standard input; returns the
/// exit code and every standard error line.
fn run_to_exit(s: &Setup) -> (i32, Vec<String>) {
    let mut server = Server::spawn(&s.config_path(), false);
    let status = server.wait();
    let lines = server.rest();
    (status.code().expect("exits with a code"), lines)
}

/// Spawns the server over `s` (no standard input) and reads its start line.
fn start_with(s: &Setup) -> (Server, Start) {
    let mut server = Server::spawn(&s.config_path(), false);
    let start = server.start();
    (server, start)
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
// S1, S2.
// ---------------------------------------------------------------------------

fn output(args: &[&str]) -> std::process::Output {
    Command::new(BIN)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .expect("runs the binary")
}

/// S1 (B-10): help and version print to standard output and exit 0; `--help`
/// beats everything else. Control: `--bogus --help` is help.
#[test]
fn help_and_version() {
    let help = output(&["--help"]);
    assert_eq!(help.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&help.stdout), USAGE);
    assert!(help.stderr.is_empty(), "{:?}", help.stderr);

    let version = output(&["--version"]);
    assert_eq!(version.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&version.stdout),
        format!("crpg-server {}\n", env!("CARGO_PKG_VERSION"))
    );
    assert!(version.stderr.is_empty(), "{:?}", version.stderr);

    // Control: help outranks an unknown argument, and `--help` outranks
    // `--version`.
    let control = output(&["--bogus", "--help"]);
    assert_eq!(control.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&control.stdout), USAGE);
    assert!(control.stderr.is_empty());
    let both = output(&["--version", "--help"]);
    assert_eq!(String::from_utf8_lossy(&both.stdout), USAGE);
    let version_first = output(&["--bogus", "--version"]);
    assert_eq!(version_first.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&version_first.stdout),
        format!("crpg-server {}\n", env!("CARGO_PKG_VERSION"))
    );
}

/// S2 (B-10): usage errors are one line on standard error and exit 2. T196g:
/// `--unbound-pages` is an unknown argument.
#[test]
fn usage_errors() {
    let cases: &[(&[&str], &str)] = &[
        (&[], "crpg-server: usage: missing --config\n"),
        (
            &["--config"],
            "crpg-server: usage: --config needs a value\n",
        ),
        (
            &["--config", "c.json", "x"],
            "crpg-server: usage: unknown argument x\n",
        ),
        (&["x"], "crpg-server: usage: unknown argument x\n"),
        (
            &["x", "--config", "c.json"],
            "crpg-server: usage: unknown argument x\n",
        ),
        (
            &["--unbound-pages"],
            "crpg-server: usage: unknown argument --unbound-pages\n",
        ),
        (
            &["--unbound-pages", "--config"],
            "crpg-server: usage: unknown argument --unbound-pages\n",
        ),
        (
            &["--unbound-pages", "x"],
            "crpg-server: usage: unknown argument --unbound-pages\n",
        ),
        (
            &["--config", "c.json", "--unbound-pages"],
            "crpg-server: usage: unknown argument --unbound-pages\n",
        ),
        (
            &["--config", "c.json", "--config", "d.json"],
            "crpg-server: usage: unknown argument --config\n",
        ),
    ];
    for (args, expected) in cases {
        let out = output(args);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert_eq!(String::from_utf8_lossy(&out.stderr), *expected, "{args:?}");
        assert!(out.stdout.is_empty(), "{args:?}: {:?}", out.stdout);
    }
}

// ---------------------------------------------------------------------------
// S3, S4.
// ---------------------------------------------------------------------------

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

/// S3 (G-1 stages 1-5): a configuration or invitation refusal exits 1 with
/// one line and spends no incarnation.
#[test]
fn config_errors_spend_nothing() {
    // A missing config path.
    let s = Setup::new("server_binary", "s3_missing");
    let mut server = Server::spawn(&s.path("nope.json"), false);
    assert_eq!(server.wait().code(), Some(1));
    let lines = server.rest();
    assert_one_error(&(1, lines.clone()));
    assert!(
        lines[0].starts_with("crpg-server: error config: "),
        "{lines:?}"
    );
    assert_eq!(s.sidecar(), "7\n");

    // An unknown key.
    let s = Setup::new("server_binary", "s3_unknown_key");
    let mut config = s.config();
    config["port"] = json!(1);
    s.write_config(&config);
    let result = run_to_exit(&s);
    let line = assert_one_error(&result);
    assert!(line.starts_with("crpg-server: error config: "), "{line}");
    assert_eq!(s.sidecar(), "7\n");

    // The removed `area` key.
    let s = Setup::new("server_binary", "s3_area");
    let mut config = s.config();
    config["area"] = json!({"min": [0, 0, 0], "max": [64, 0, 64]});
    s.write_config(&config);
    let result = run_to_exit(&s);
    let line = assert_one_error(&result);
    assert!(line.starts_with("crpg-server: error config: "), "{line}");
    assert_eq!(s.sidecar(), "7\n");

    // Likewise the removed `campaign_version` key.
    let s = Setup::new("server_binary", "s3_area_max");
    let mut config = s.config();
    config["campaign_version"] = json!("1.0.0");
    s.write_config(&config);
    let result = run_to_exit(&s);
    let line = assert_one_error(&result);
    assert!(line.starts_with("crpg-server: error config: "), "{line}");
    assert_eq!(s.sidecar(), "7\n");

    // No invitations.
    let s = Setup::new("server_binary", "s3_no_invitations");
    s.write_json("invitations.json", &json!([]));
    let result = run_to_exit(&s);
    assert_eq!(
        assert_one_error(&result),
        "crpg-server: error invitations: no invitations"
    );
    assert_eq!(s.sidecar(), "7\n");

    // Too many invitations.
    let s = Setup::new("server_binary", "s3_too_many");
    let entries: Vec<Value> = (0..65u8)
        .map(|i| invitation_entry(&hex(&[i; 32]), "player"))
        .collect();
    s.write_json("invitations.json", &Value::Array(entries));
    let result = run_to_exit(&s);
    assert_eq!(
        assert_one_error(&result),
        "crpg-server: error invitations: too many invitations"
    );
    assert_eq!(s.sidecar(), "7\n");

    // A 63-character credential, and a non-lowercase one.
    for (name, bad) in [
        ("s3_short", "1".repeat(63)),
        ("s3_upper", "AB".repeat(32)),
        ("s3_not_hex", "g".repeat(64)),
    ] {
        let s = Setup::new("server_binary", name);
        s.write_json(
            "invitations.json",
            &json!([invitation_entry(&bad, "player")]),
        );
        let result = run_to_exit(&s);
        assert_eq!(
            assert_one_error(&result),
            "crpg-server: error invitations: entry 0: credential is not 64 lowercase hex",
            "{name}"
        );
        assert_eq!(s.sidecar(), "7\n", "{name}");
    }

    // Entry numbering: the second entry is the bad one.
    let s = Setup::new("server_binary", "s3_entry_1");
    s.write_json(
        "invitations.json",
        &json!([
            invitation_entry(&hex(&x()), "player"),
            invitation_entry(&"1".repeat(63), "player")
        ]),
    );
    let result = run_to_exit(&s);
    assert_eq!(
        assert_one_error(&result),
        "crpg-server: error invitations: entry 1: credential is not 64 lowercase hex"
    );

    // Control: the unmodified set-up reaches the start line.
    let s = Setup::new("server_binary", "s3_control");
    let mut server = Server::spawn(&s.config_path(), false);
    let start = server.start();
    assert!(start.line.contains("incarnation=8"), "{}", start.line);
    server.kill();
    assert_eq!(s.sidecar(), "8\n");
}

/// S4 (G-1 stages 7-8, B-12): a refused load has spent one incarnation.
#[test]
fn load_refusal_spends_one_incarnation() {
    let s = Setup::new("server_binary", "s4");
    let definition = fixture::definition(&s.path("campaign"));
    let wrong = SaveIdentity {
        campaign_id: u(2),
        campaign_version: "1.0.0".to_owned(),
    };
    save_host_file(
        &s.path("world.save"),
        &fixture::start_host(&definition, fixture::SEED, fixture::INCARNATION),
        &wrong,
    )
    .expect("saves the fixture host under a foreign campaign");
    let expected_8 = load_host_file(&s.path("world.save"), &s.identity(), 8, 0)
        .expect_err("a different campaign is refused")
        .to_string();
    let result = run_to_exit(&s);
    assert_eq!(
        assert_one_error(&result),
        format!("crpg-server: error load: {expected_8}")
    );
    assert_eq!(s.sidecar(), "8\n");

    // A second run spends 9.
    let expected_9 = load_host_file(&s.path("world.save"), &s.identity(), 9, 0)
        .expect_err("still refused")
        .to_string();
    let result = run_to_exit(&s);
    assert_eq!(
        assert_one_error(&result),
        format!("crpg-server: error load: {expected_9}")
    );
    assert_eq!(s.sidecar(), "9\n");

    // The sidecar deleted: the first incarnation is 1, which is not above the
    // saved 7, so the right identity is refused by the loader.
    let s = Setup::new("server_binary", "s4_deleted");
    std::fs::remove_file(s.path("world.save.incarnation")).expect("deletes the sidecar");
    let expected_1 = load_host_file(&s.path("world.save"), &s.identity(), 1, 0)
        .expect_err("an incarnation not above the saved one")
        .to_string();
    let result = run_to_exit(&s);
    assert_eq!(
        assert_one_error(&result),
        format!("crpg-server: error load: {expected_1}")
    );
    assert_eq!(s.sidecar(), "1\n");

    // A sidecar that is not a decimal number is refused before anything is
    // spent.
    let s = Setup::new("server_binary", "s4_unreadable");
    std::fs::write(s.path("world.save.incarnation"), "seven\n").expect("writes");
    let result = run_to_exit(&s);
    assert_eq!(
        assert_one_error(&result),
        "crpg-server: error incarnation: unreadable sidecar"
    );
    assert_eq!(s.sidecar(), "seven\n");

    // A sidecar without its trailing newline is still read.
    let s = Setup::new("server_binary", "s4_no_newline");
    std::fs::write(s.path("world.save.incarnation"), "7").expect("writes");
    let mut server = Server::spawn(&s.config_path(), false);
    let start = server.start();
    assert!(start.line.contains("incarnation=8"), "{}", start.line);
    server.kill();
    assert_eq!(
        s.sidecar(),
        "8
"
    );

    // The last value cannot be spent.
    let s = Setup::new("server_binary", "s4_exhausted");
    std::fs::write(s.path("world.save.incarnation"), format!("{}\n", u64::MAX)).expect("writes");
    let result = run_to_exit(&s);
    assert_eq!(
        assert_one_error(&result),
        "crpg-server: error incarnation: exhausted"
    );
    assert_eq!(s.sidecar(), format!("{}\n", u64::MAX));

    // Control: the right identity with the sidecar reaches the start line.
    let s = Setup::new("server_binary", "s4_control");
    let mut server = Server::spawn(&s.config_path(), false);
    let start = server.start();
    assert!(start.line.contains("incarnation=8"), "{}", start.line);
    server.kill();
}

// ---------------------------------------------------------------------------
// S5, S6.
// ---------------------------------------------------------------------------

/// S5 (G-1, B-13, B-15, B-16): the server serves, logs one line per
/// rejection to standard error and the appended log file, answers the
/// console, and on `quit` saves the world at its incarnation.
#[test]
fn serves_logs_and_saves_on_quit() {
    let s = Setup::new("server_binary", "s5");
    let mut config = s.config();
    config["log_file"] = json!("server.log");
    s.write_config(&config);
    std::fs::write(s.path("server.log"), "old\n").expect("pre-fills the log");

    let mut server = Server::spawn(&s.config_path(), true);
    let start = server.start();
    assert_eq!(start.line, start_line(start.port, 8, "off"));

    // A hello with Y is refused and logged.
    match hello(start.port, &y()) {
        Err(ConnectError::Refused { code: 5 }) => {}
        Err(other) => panic!("expected a refusal with code 5, got {other:?}"),
        Ok(_) => panic!("expected a refusal, got a connection"),
    }
    let reject = server.next_line();
    let rest = reject
        .strip_prefix("crpg-server: reject t=")
        .unwrap_or_else(|| panic!("expected a reject line, got {reject:?}"));
    let (t, text) = rest.split_once(' ').expect("a time and a rejection");
    assert!(
        t.parse::<u64>().is_ok_and(|t| t < 30_000),
        "t is the loop time in ms from 0: {reject:?}"
    );
    assert_eq!(text, "hello conn=1 code=5");

    // Control: a hello with X adds no reject line (the next line is the
    // console's answer).
    let _client = hello(start.port, &x()).expect("X is accepted");
    server.send("status\n");
    assert_eq!(
        server.next_line(),
        "crpg-server: console: unknown command status"
    );
    // Blank lines are ignored and whitespace is trimmed.
    server.send("\n  \r\nwho  \r\n");
    assert_eq!(
        server.next_line(),
        "crpg-server: console: unknown command who"
    );
    // Leading padding is trimmed the same as trailing (B-15).
    server.send("  padded\n\t padded2 \r\n");
    assert_eq!(
        server.next_line(),
        "crpg-server: console: unknown command padded"
    );
    assert_eq!(
        server.next_line(),
        "crpg-server: console: unknown command padded2"
    );
    // `quit` is matched whole: neither `quit now` nor `quitx` stops the
    // server (B-15); the later `quit` does.
    server.send("quit now\nquitx\n");
    assert_eq!(
        server.next_line(),
        "crpg-server: console: unknown command quit now"
    );
    assert_eq!(
        server.next_line(),
        "crpg-server: console: unknown command quitx"
    );
    assert!(
        server.child.try_wait().expect("try_wait").is_none(),
        "only an exact `quit` stops the server"
    );

    server.send("quit\n");
    let status = server.wait();
    assert_eq!(status.code(), Some(0));
    let lines = server.rest();
    assert_eq!(
        lines.last().expect("a last line"),
        &format!(
            "crpg-server: stop reason=quit saved={}",
            s.path("world.save").display()
        )
    );

    // The log file is `old` followed by exactly the lines from the start line.
    let mut expected = String::from("old\n");
    for line in &lines {
        expected.push_str(line);
        expected.push('\n');
    }
    assert_eq!(
        std::fs::read_to_string(s.path("server.log")).expect("log reads"),
        expected
    );
    assert_no_credential(&lines);

    // The world was saved at incarnation 8.
    assert!(s.loads_at(9));
    assert!(!s.loads_at(8));
    assert_eq!(s.sidecar(), "8\n");
}

/// S6 (B-15, B-17): end of input does not stop the server.
#[test]
fn end_of_input_keeps_serving() {
    let s = Setup::new("server_binary", "s6");
    // A log file that does not exist yet is created (B-11 stage 2).
    let mut config = s.config();
    config["log_file"] = json!("new.log");
    s.write_config(&config);
    let mut server = Server::spawn(&s.config_path(), false);
    let start = server.start();
    let _client = hello(start.port, &x()).expect("X is accepted");
    std::thread::sleep(Duration::from_millis(300));
    assert!(server.child.try_wait().expect("try_wait").is_none());
    server.kill();
    assert_eq!(
        std::fs::read_to_string(s.path("new.log")).expect("log reads"),
        format!(
            "{}
",
            start.line
        )
    );
}

// ---------------------------------------------------------------------------
// S9: registration.
// ---------------------------------------------------------------------------

/// S9 (G-1 stage 12): a duplicate credential is refused at registration.
#[test]
fn register_refusal() {
    let s = Setup::two_slots("server_binary", "s9");
    let credential = hex(&x());
    s.write_json(
        "invitations.json",
        &json!([
            invitation_entry(&credential, "one"),
            invitation_entry(&credential, "two")
        ]),
    );
    let result = run_to_exit(&s);
    assert_eq!(
        assert_one_error(&result),
        "crpg-server: error register: entry 1: DuplicateCredential at host/quic"
    );
    assert_eq!(s.sidecar(), "8\n");
}

// ---------------------------------------------------------------------------
// S10: signals (Unix; Windows has no automated case, Reading 13).
// ---------------------------------------------------------------------------

/// One signal case: serve, accept `X`, send `signal`, expect the saving stop.
#[cfg(unix)]
fn signal_case(name: &str, signal: &str, open_stdin: bool) {
    let s = Setup::new("server_binary", name);
    let mut server = Server::spawn(&s.config_path(), open_stdin);
    let start = server.start();
    let _client = hello(start.port, &x()).expect("X is accepted");
    let status = Command::new("kill")
        .args(["-s", signal, &server.child.id().to_string()])
        .status()
        .expect("runs kill");
    assert!(status.success(), "kill -s {signal}");
    let exit = server.wait();
    assert_eq!(exit.code(), Some(0), "{signal}: {:?}", server.seen);
    let lines = server.rest();
    assert_eq!(
        lines.last().expect("a last line"),
        &format!(
            "crpg-server: stop reason=signal saved={}",
            s.path("world.save").display()
        ),
        "{signal}"
    );
    assert!(s.loads_at(9), "{signal}: the save reloads at 9");
    assert!(!s.loads_at(8), "{signal}: the save was rewritten at 8");
}

/// S10 (B-16, B-17): SIGTERM, SIGINT and SIGHUP stop the server through the
/// same save as `quit`, with standard input open and with it closed at spawn.
/// Control: S6, where no signal is sent and the server keeps running.
#[cfg(unix)]
#[test]
fn signals_stop_and_save() {
    for (name, signal) in [("s10_term", "TERM"), ("s10_int", "INT"), ("s10_hup", "HUP")] {
        signal_case(name, signal, true);
    }
    signal_case("s10_term_closed", "TERM", false);
}

// ---------------------------------------------------------------------------
// S11: PEM and DER.
// ---------------------------------------------------------------------------

/// Standard base64 (RFC 4648, `=` padding).
fn base64(data: &[u8]) -> String {
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in data.chunks(3) {
        let b = [
            chunk[0],
            chunk.get(1).copied().unwrap_or(0),
            chunk.get(2).copied().unwrap_or(0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        out.push(char::from(DIGITS[(n >> 18) as usize & 63]));
        out.push(char::from(DIGITS[(n >> 12) as usize & 63]));
        out.push(if chunk.len() > 1 {
            char::from(DIGITS[(n >> 6) as usize & 63])
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            char::from(DIGITS[n as usize & 63])
        } else {
            '='
        });
    }
    out
}

/// A PEM block: `label`, 64-character lines, each ending `\r\n`.
fn pem(label: &str, der: &[u8]) -> Vec<u8> {
    let mut out = format!("-----BEGIN {label}-----\r\n");
    for line in base64(der).as_bytes().chunks(64) {
        out.push_str(std::str::from_utf8(line).expect("ascii"));
        out.push_str("\r\n");
    }
    out.push_str(&format!("-----END {label}-----\r\n"));
    out.into_bytes()
}

/// Runs a set-up whose certificate and key files are `cert` and `key`; the
/// start line must carry the fixture's pin and `X` must be accepted.
fn accepts_files(name: &str, cert: &[u8], key: &[u8]) {
    let s = Setup::new("server_binary", name);
    std::fs::write(s.path("server.cert.der"), cert).expect("cert");
    std::fs::write(s.path("server.key.pk8.der"), key).expect("key");
    let mut server = Server::spawn(&s.config_path(), false);
    let start = server.start();
    assert_eq!(start.line, start_line(start.port, 8, "off"), "{name}");
    let _client = hello(start.port, &x()).unwrap_or_else(|e| panic!("{name}: {e:?}"));
    server.kill();
}

/// Runs a set-up whose files are `cert` and `key`; returns the one error line
/// and asserts the sidecar is as `sidecar` says.
fn refuses_files(name: &str, cert: &[u8], key: &[u8], sidecar: &str) -> String {
    let s = Setup::new("server_binary", name);
    std::fs::write(s.path("server.cert.der"), cert).expect("cert");
    std::fs::write(s.path("server.key.pk8.der"), key).expect("key");
    let result = run_to_exit(&s);
    let line = assert_one_error(&result).to_owned();
    assert_eq!(s.sidecar(), sidecar, "{name}");
    line
}

/// S11 (B-19): PEM and DER, told apart by the header, give the same server;
/// malformed PEM is refused before an incarnation is spent.
#[test]
fn pem_and_der() {
    // The helper is the crate's own encoding, read back.
    assert_eq!(
        CertificateDer::from_pem_slice(&pem("CERTIFICATE", rig::SERVER_A_CERT))
            .expect("pem certificate")
            .as_ref(),
        rig::SERVER_A_CERT
    );
    assert_eq!(
        PrivatePkcs8KeyDer::from_pem_slice(&pem("PRIVATE KEY", rig::SERVER_A_KEY))
            .expect("pem key")
            .secret_pkcs8_der(),
        rig::SERVER_A_KEY
    );

    let cert_pem = pem("CERTIFICATE", rig::SERVER_A_CERT);
    let key_pem = pem("PRIVATE KEY", rig::SERVER_A_KEY);
    let mut spaced_cert = b"\r\n  ".to_vec();
    spaced_cert.extend_from_slice(&cert_pem);

    accepts_files("s11_pem_pem", &spaced_cert, &key_pem);
    accepts_files("s11_pem_der", &cert_pem, rig::SERVER_A_KEY);
    accepts_files("s11_der_pem", rig::SERVER_A_CERT, &key_pem);

    // (m1) a key where the certificate should be.
    assert_eq!(
        refuses_files(
            "s11_m1",
            &pem("PRIVATE KEY", rig::SERVER_A_KEY),
            rig::SERVER_A_KEY,
            "7\n"
        ),
        "crpg-server: error certificate: certificate file: no items found"
    );
    // (m2) a PKCS#1 key is not converted.
    assert_eq!(
        refuses_files(
            "s11_m2",
            rig::SERVER_A_CERT,
            &pem("RSA PRIVATE KEY", rig::SERVER_A_KEY),
            "7\n"
        ),
        "crpg-server: error certificate: private_key file: no items found"
    );
    // (m3) a certificate with no end line.
    let truncated = b"-----BEGIN CERTIFICATE-----\r\nMIIB\r\n";
    let e = CertificateDer::from_pem_slice(truncated)
        .expect_err("a block with no end line does not decode")
        .to_string();
    assert!(e.starts_with("missing section end marker"), "{e}");
    assert_eq!(
        refuses_files("s11_m3", truncated, rig::SERVER_A_KEY, "7\n"),
        format!("crpg-server: error certificate: certificate file: {e}")
    );

    // Control: a DER file of the single byte 0x00 is never PEM-decoded: it
    // passes stage 3 and fails at `bind`, with the incarnation spent.
    let line = refuses_files("s11_der_zero", &[0x00], rig::SERVER_A_KEY, "8\n");
    assert!(line.starts_with("crpg-server: error bind: "), "{line}");
}

// ---------------------------------------------------------------------------
// Fix round A: boundaries, stage words and log sinks (B-11 stages 1-4,
// B-13, B-16.3), on the campaign-directory fixture.
// ---------------------------------------------------------------------------

/// Builds `count` authored slots (`s1`, `s2`, ...) controlling nothing.
fn empty_slots(count: u8) -> Value {
    Value::Array(
        (1..=count)
            .map(|i| json!({"slot": format!("s{i}"), "controls": []}))
            .collect(),
    )
}

/// G-1 stage 5: exactly `MAX_INVITATIONS` (64) invitations start and the
/// start line counts them; two read `invitations=2`. Control: S3 refuses 65.
#[test]
fn invitation_counts_in_the_start_line() {
    for count in [2u8, 64] {
        let s = Setup::skeleton("server_binary", &format!("count_{count}"));
        let campaign_path = s.path("campaign/campaign.json");
        let mut document: Value =
            serde_json::from_slice(&std::fs::read(&campaign_path).expect("campaign reads"))
                .expect("campaign is JSON");
        document["players"] = empty_slots(count);
        std::fs::write(
            &campaign_path,
            serde_json::to_vec_pretty(&document).expect("json"),
        )
        .expect("writes the seat plan");
        let definition = fixture::definition(&s.path("campaign"));
        fixture::save_started(
            &s.path("world.save"),
            &definition,
            fixture::SEED,
            fixture::INCARNATION,
        );
        let entries: Vec<Value> = (1..=count)
            .map(|i| invitation_entry(&hex(&[i; 32]), &format!("s{i}")))
            .collect();
        s.write_json("invitations.json", &Value::Array(entries));
        let (mut server, start) = start_with(&s);
        assert_eq!(
            start.line,
            start_line(start.port, 8, "off")
                .replace("invitations=1", &format!("invitations={count}")),
            "{count}"
        );
        server.kill();
    }
}

/// B-11.2: a log file that cannot be opened is a stage-`log` failure with the
/// sidecar unspent. Control: S6's new log file opens.
#[test]
fn unopenable_log_file_is_a_log_error() {
    let s = Setup::new("server_binary", "log_dir");
    std::fs::create_dir(s.path("logdir")).expect("a directory where the log file goes");
    let mut config = s.config();
    config["log_file"] = json!("logdir");
    s.write_config(&config);
    let result = run_to_exit(&s);
    let line = assert_one_error(&result);
    assert!(line.starts_with("crpg-server: error log: "), "{line}");
    assert_eq!(s.sidecar(), "7\n");
}

/// B-11.3: a certificate or key file that cannot be read gives the stage-3
/// line `{what} file: {io error}`, with the sidecar unspent. Control: S3's
/// unmodified set-up reaches the start line.
#[test]
fn missing_certificate_and_key_files() {
    for (name, file, what) in [
        ("cert_missing", "server.cert.der", "certificate"),
        ("key_missing", "server.key.pk8.der", "private_key"),
    ] {
        let s = Setup::new("server_binary", name);
        std::fs::remove_file(s.path(file)).expect("removes the file");
        let result = run_to_exit(&s);
        let line = assert_one_error(&result);
        let detail = line
            .strip_prefix(&format!("crpg-server: error certificate: {what} file: "))
            .unwrap_or_else(|| panic!("{name}: {line}"));
        assert!(!detail.is_empty(), "{name}: the I/O error follows");
        assert_eq!(s.sidecar(), "7\n", "{name}");
    }
}

/// Every log line of a start-up failure reaches the log file once it is open
/// (G-1 stage 2 on). Control: a failure at stage 1, before the file is
/// opened, creates no log file.
#[test]
fn startup_failure_line_is_in_the_log_file() {
    let s = Setup::new("server_binary", "log_failure");
    std::fs::write(
        s.path("server.cert.der"),
        pem("PRIVATE KEY", rig::SERVER_A_KEY),
    )
    .expect("a key where the certificate should be");
    let mut config = s.config();
    config["log_file"] = json!("fail.log");
    s.write_config(&config);
    let result = run_to_exit(&s);
    let line = assert_one_error(&result).to_owned();
    assert_eq!(
        line,
        "crpg-server: error certificate: certificate file: no items found"
    );
    assert_eq!(
        std::fs::read_to_string(s.path("fail.log")).expect("the log file exists"),
        format!("{line}\n")
    );

    let s = Setup::new("server_binary", "log_failure_early");
    let mut config = s.config();
    config["log_file"] = json!("early.log");
    config["campaign_id"] = json!(u(1));
    s.write_config(&config);
    let result = run_to_exit(&s);
    assert_one_error(&result);
    assert!(
        !s.path("early.log").exists(),
        "stage 1 fails before the log file is opened"
    );
}

/// The reject line's `{t}` and the text after it.
fn reject_parts(line: &str) -> (u64, &str) {
    let rest = line
        .strip_prefix("crpg-server: reject t=")
        .unwrap_or_else(|| panic!("expected a reject line, got {line:?}"));
    let (t, text) = rest.split_once(' ').expect("a time and a rejection");
    (t.parse().expect("t is a number"), text)
}

/// B-13: every rejection of a report is a line of its own, and `t` is the
/// loop's time, not a constant. Two refused hellos in two cycles give
/// increasing `t`; a burst of undecodable frames gives exactly one line per
/// frame however the pumps split them (a logger that keeps one line per
/// report loses some of the burst). Control: nothing else is logged for the
/// burst, and S5's accepted `X` adds no line.
#[test]
fn every_rejection_is_a_line_with_the_loop_time() {
    const BURST: usize = 12;
    let s = Setup::new("server_binary", "reject_lines");
    let (mut server, start) = start_with(&s);

    let mut times = Vec::new();
    for _ in 0..2 {
        assert!(matches!(
            hello(start.port, &y()),
            Err(ConnectError::Refused { code: 5 })
        ));
        let line = server.next_line();
        let (t, text) = reject_parts(&line);
        assert!(text.starts_with("hello conn="), "{line}");
        times.push(t);
    }
    assert!(times[0] > 0, "t is the loop time, not 0: {times:?}");
    assert!(
        times[1] > times[0],
        "a later cycle has a later t: {times:?}"
    );
    server.kill();

    // The burst, over a fresh server whose standard input is open.
    let s = Setup::new("server_binary", "reject_burst");
    let mut server = Server::spawn(&s.config_path(), true);
    let start = server.start();
    let mut client = hello(start.port, &x()).expect("X is accepted");
    for _ in 0..BURST {
        client.try_send(&[0xFF]).expect("client send");
    }
    for n in 0..BURST {
        let line = server.next_line();
        let (t, text) = reject_parts(&line);
        assert!(t > 0, "{line}");
        assert!(
            text.starts_with("admission peer=") && text.ends_with(" seq=- code=3 cached=false"),
            "rejection {n}: {line}"
        );
    }
    server.send("status\n");
    assert_eq!(
        server.next_line(),
        "crpg-server: console: unknown command status"
    );
}

/// B-11.9: the server unpauses the restored host before serving, so its loop
/// ticks the world. Control: the saved world before the run is at the
/// fixture's tick.
#[test]
fn served_world_ticks() {
    let s = Setup::new("server_binary", "ticks");
    let definition = fixture::definition(&s.path("campaign"));
    let before = load_host_file(&s.path("world.save"), &s.identity(), 8, 0)
        .expect("the set-up save loads")
        .host
        .server_tick();
    assert_eq!(
        before,
        fixture::start_host(&definition, fixture::SEED, fixture::INCARNATION).server_tick()
    );

    let mut server = Server::spawn(&s.config_path(), true);
    let start = server.start();
    // A decided hello is a finished cycle: its advance step has run.
    let _client = hello(start.port, &x()).expect("X is accepted");
    server.send("quit\n");
    assert_eq!(server.wait().code(), Some(0));
    let after = load_host_file(&s.path("world.save"), &s.identity(), 9, 0)
        .expect("the served save loads")
        .host
        .server_tick();
    assert!(
        after > before,
        "the served world ticked: {before} -> {after}"
    );
    let _ = start;
}

/// B-16.3: a save that cannot be written is `error save`, exit 1, and no stop
/// line. The save path is made a directory after the start line, which the
/// atomic replace cannot rename onto on Windows or Linux (a read-only file
/// would not stop a rename on Linux). Control: S5's quit saves.
#[test]
fn failed_save_exits_one() {
    let s = Setup::new("server_binary", "save_fails");
    let mut server = Server::spawn(&s.config_path(), true);
    let _start = server.start();
    std::fs::remove_file(s.path("world.save")).expect("removes the save");
    std::fs::create_dir(s.path("world.save")).expect("a directory where the save goes");
    server.send("quit\n");
    let status = server.wait();
    let lines = server.rest();
    assert_eq!(status.code(), Some(1), "{lines:?}");
    let last = lines.last().expect("a last line");
    assert!(last.starts_with("crpg-server: error save: "), "{lines:?}");
    assert!(
        lines.iter().all(|l| !l.starts_with("crpg-server: stop ")),
        "{lines:?}"
    );
}

// ---------------------------------------------------------------------------
// T196g: the binary on a campaign directory (G1–G8).
// ---------------------------------------------------------------------------

/// One F2 defect (an unknown trigger on a `crpg.triggers/1` page) as the
/// `crpg-server` compile finding's JSON document.
fn unsupported_trigger_page() -> Value {
    json!({
        "area": "0000000000000000000000000D",
        "graphs": [{
            "edges": [],
            "entry": {"kind": "area_enter"},
            "id": "0000000000000000000000P000",
            "locals": [],
            "name": "fixture.start",
            "nodes": [{
                "body": {"kind": "wait", "ticks": 1},
                "id": "0000000000000000000000P001"
            }],
            "slug": "page",
            "start": "0000000000000000000000P001"
        }],
        "schema": "crpg.triggers/1"
    })
}

/// G1 (AT12c): one F2 defect through the binary is exit 1 and the campaign
/// stage's line with the pinned literal text naming the unsupported trigger page.
#[test]
fn campaign_stage_reports_compile_codes() {
    let s = Setup::new("server_binary", "g1");
    fixture::write_json(
        &s.path("campaign"),
        "areas/start/triggers.json",
        &unsupported_trigger_page(),
    );
    let detail = load_definition(&s.path("campaign"))
        .expect_err("the page is refused")
        .to_string();
    assert!(
        detail.starts_with("campaign refused: 1 error(s); first: "),
        "{detail}"
    );
    let result = run_to_exit(&s);
    let line = assert_one_error(&result);
    assert_eq!(
        line,
        "crpg-server: error campaign: campaign refused: 1 error(s); first: \
         areas/start/triggers.json/graphs/0/entry/kind: error[unsupported_trigger]: \
         page 0000000000000000000000P000 has a area_enter trigger; this engine runs \
         only death and quest_state_change pages; suggested fix: set the trigger to \
         death or quest_state_change, or remove the page"
    );
    assert_eq!(s.sidecar(), "7\n");
}

/// G2 (G-1): `start` with a save present refuses; `start` without a save
/// serves and writes a v2 save; `load` of it serves; `load` with no save
/// refuses; `seed` with `load` is a configuration error.
#[test]
fn modes() {
    // `start` with a save present: `error mode`, the sidecar unchanged.
    let s = Setup::new("server_binary", "g2_start_with_save");
    let mut config = s.start_config(3);
    s.write_config(&config);
    let result = run_to_exit(&s);
    assert_eq!(
        assert_one_error(&result),
        format!(
            "crpg-server: error mode: a save already exists at {}",
            s.path("world.save").display()
        )
    );
    assert_eq!(s.sidecar(), "7\n");

    // `start` without a save serves, quits and writes a v2 save.
    let s = Setup::skeleton("server_binary", "g2_start_fresh");
    config = s.start_config(3);
    s.write_config(&config);
    let mut server = Server::spawn(&s.config_path(), true);
    let start = server.start();
    assert_eq!(start.line, start_line(start.port, 8, "off"));
    server.send("quit\n");
    assert_eq!(server.wait().code(), Some(0));
    assert_eq!(s.sidecar(), "8\n");
    let payload = load_file(&s.path("world.save"), HOST_SAVE_KIND).expect("the envelope loads");
    assert_eq!(&payload[..4], &[2, 0, 0, 0], "the fresh save is v2");
    let loaded = load_host_file(&s.path("world.save"), &s.identity(), 9, 0)
        .expect("the fresh save loads at 9");
    assert!(loaded.host.definition_digest().is_some());

    // `load` of it serves.
    let mut load_config = s.config();
    load_config["mode"] = json!("load");
    s.write_config(&load_config);
    let (mut server, start) = start_with(&s);
    assert_eq!(start.line, start_line(start.port, 9, "off"));
    server.kill();
    assert_eq!(s.sidecar(), "9\n");

    // `load` with no save: `error mode: no save at ...`, sidecar absent.
    let s = Setup::skeleton("server_binary", "g2_load_none");
    std::fs::remove_file(s.path("world.save.incarnation")).expect("removes the sidecar");
    let result = run_to_exit(&s);
    assert_eq!(
        assert_one_error(&result),
        format!(
            "crpg-server: error mode: no save at {}",
            s.path("world.save").display()
        )
    );
    assert!(
        !s.path("world.save.incarnation").exists(),
        "no sidecar is spent"
    );

    // `seed` with `load`: `error config: seed needs mode start`.
    let s = Setup::new("server_binary", "g2_seed_load");
    let mut config = s.config();
    config["seed"] = json!(5);
    s.write_config(&config);
    let result = run_to_exit(&s);
    assert_eq!(
        assert_one_error(&result),
        "crpg-server: error config: seed needs mode start"
    );
    assert_eq!(s.sidecar(), "7\n");
}

/// G3 (G-2): a save whose world holds two quest entries loads, attaches and
/// serves; the quit save keeps both quest states.
#[test]
fn quest_progress_is_kept_and_served() {
    let s = Setup::with_quests("server_binary", "g3", &[(900, 901), (902, 903)]);
    let mut server = Server::spawn(&s.config_path(), true);
    assert_eq!(server.next_line(), LEGACY_LINE);
    let start = server.start();
    assert_eq!(start.line, start_line(start.port, 8, "off"));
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
    let loaded = load_host_file(&s.path("world.save"), &s.identity(), 9, 0)
        .expect("the saved world loads at 9");
    assert_eq!(loaded.host.quest_count(), 2);
    assert_eq!(loaded.host.quest_state(u(900)), Some(u(901)));
    assert_eq!(loaded.host.quest_state(u(902)), Some(u(903)));
}

/// G4 (G-1): bounds come from the definition, so the start line carries
/// `nav=bound`; a definition whose bounds do not bake refuses at `open`.
#[test]
fn definition_bounds_bind() {
    let s = Setup::new("server_binary", "g4");
    let (mut server, start) = start_with(&s);
    assert_eq!(start.line, start_line(start.port, 8, "off"));
    assert!(
        start.line.contains(" nav=bound "),
        "the definition's bounds bind: {}",
        start.line
    );
    server.kill();

    let s = Setup::skeleton("server_binary", "g4_bad");
    let area_path = s.path("campaign/areas/start/area.json");
    let mut area: Value = serde_json::from_slice(&std::fs::read(&area_path).expect("area reads"))
        .expect("area is JSON");
    area["bounds"]["min"][0] = json!(65536);
    area["bounds"]["max"][0] = json!(0);
    std::fs::write(&area_path, serde_json::to_vec_pretty(&area).expect("json"))
        .expect("writes the inverted bounds");
    let config = s.start_config(7);
    s.write_config(&config);
    let result = run_to_exit(&s);
    let line = assert_one_error(&result);
    assert!(
        line.starts_with("crpg-server: error open: NavBake"),
        "{line}"
    );
    assert_eq!(s.sidecar(), "8\n");
}

/// G5 (G-3, AT23): the removed configuration keys and AI path, an invitation
/// with `control`, and the source fence that neither `serve.rs` nor `main.rs`
/// names `EntityId`.
#[test]
fn removed_keys_and_files_are_refused() {
    for (name, key, value) in [
        ("g5_campaign_id", "campaign_id", json!(u(1))),
        ("g5_campaign_version", "campaign_version", json!("1.0.0")),
        (
            "g5_area",
            "area",
            json!({"min": [0, 0, 0], "max": [16, 0, 16]}),
        ),
        ("g5_ai_file", "ai", json!("sides.json")),
    ] {
        let s = Setup::new("server_binary", name);
        let mut config = s.config();
        config[key] = value;
        s.write_config(&config);
        let result = run_to_exit(&s);
        let line = assert_one_error(&result);
        assert!(
            line.starts_with("crpg-server: error config: "),
            "{name}: {line}"
        );
        assert_eq!(s.sidecar(), "7\n", "{name}");
    }

    // An invitation with `control` is an unknown field.
    let s = Setup::new("server_binary", "g5_control");
    s.write_json(
        "invitations.json",
        &json!([{
            "credential": hex(&x()),
            "slot": "player",
            "control": [{"index": 0, "generation": 1}]
        }]),
    );
    let result = run_to_exit(&s);
    let line = assert_one_error(&result);
    assert!(
        line.starts_with("crpg-server: error invitations: "),
        "{line}"
    );
    assert_eq!(s.sidecar(), "7\n");

    // G-3's source fence: neither binary adapter names `EntityId`.
    for source in ["src/serve.rs", "src/main.rs"] {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(source);
        let text = std::fs::read_to_string(&path).expect("the source reads");
        assert!(
            !text.contains("EntityId"),
            "{source} must not name EntityId"
        );
    }
}

/// The `(health, max_health)` per replica id from the initial full state of
/// `s`'s quit save at `incarnation`: loaded, attached with the dedicated
/// bootstrap, and bound to a fresh `/2` player holding the `"player"` seat.
fn saved_initial_health(s: &Setup, incarnation: u64) -> BTreeMap<u64, (u32, u32)> {
    let definition = fixture::definition(&s.path("campaign"));
    let mut host = load_host_file(&s.path("world.save"), &s.identity(), incarnation, 0)
        .expect("the quit save loads")
        .host;
    host.attach(&definition, 0, fixture::bootstrap())
        .expect("the quit save attaches");
    let grant = host.seat_grants()[0].clone();
    let peer = host
        .bind_peer(grant.control.clone(), grant.disclosure.clone(), 0)
        .expect("the player binds");
    let mut health = BTreeMap::new();
    for bytes in host.take_delivery(peer).expect("delivery") {
        for op in rig::decode_frame(rig::V2, &bytes).ops {
            if let DeltaOp::Legacy(crpg_net::protocol::DeltaOp::Health {
                entity,
                health: current,
                max_health,
                ..
            }) = op
            {
                health.insert(entity.get(), (current, max_health));
            }
        }
    }
    health
}

/// Loads `s`'s save at `incarnation` and attaches it to `s`'s campaign.
fn loaded_attached_host(s: &Setup, incarnation: u64) -> Host {
    let definition = fixture::definition(&s.path("campaign"));
    let mut host = load_host_file(&s.path("world.save"), &s.identity(), incarnation, 0)
        .expect("the save loads")
        .host;
    host.attach(&definition, 0, fixture::bootstrap())
        .expect("the save attaches");
    host
}

/// The encounter mode disclosed to a fresh v3 observer peer of attached `host`.
fn disclosed_encounter_mode(host: &mut Host) -> Option<NetMode> {
    let now = host.server_tick();
    let grant = host.seat_grants()[0].clone();
    let facts = FactGrants {
        entities: Vec::new(),
        encounter: EncounterGrants {
            mode: true,
            pending_mode: true,
            clock: false,
            timeline: false,
        },
        host: DEFAULT_HOST_GRANTS,
    };
    let peer = host
        .bind_v3_peer(
            grant.control.clone(),
            grant.disclosure.clone(),
            facts,
            PauseRights::default(),
            now,
        )
        .expect("binds v3 observer");
    let epoch = host.epoch(peer).expect("bound");
    let mut pool = ReassemblyPoolV3::new(TransferLimitsV3::v3()).expect("v3 limits");
    let rid = pool
        .add_receiver(epoch, GateMode::AwaitSnapshot)
        .expect("receiver");
    let mut replica = ReplicaWorldV3::new(SessionEpoch(epoch));
    let entries = host.take_delivery_entries(peer).expect("delivery entries");
    for entry in &entries {
        match entry.kind {
            DeliveryKind::Transfer => {
                pool.offer_transfer(rid, &entry.bytes, now)
                    .expect("transfer");
            }
            DeliveryKind::Delta => {
                pool.offer_delta(rid, &entry.bytes, now).expect("delta");
            }
        }
    }
    if let Some(last) = entries.last() {
        host.acknowledge_delivery(peer, last.ordinal).expect("acks");
    }
    let mut snapshot_transfer = None;
    while let Some(update) = pool.pop_update(rid) {
        if let ReplicaUpdateV3::Snapshot(publication) = update {
            snapshot_transfer = Some(publication.transfer);
            replica
                .apply_snapshot(&publication)
                .expect("applies snapshot");
        }
    }
    let transfer = snapshot_transfer.expect("snapshot was published");
    let published =
        transfer_v3::encode_up(&TransferUp::Published { epoch, transfer }).expect("encodes");
    assert_eq!(
        host.ingest_transfer(peer, &published, now)
            .expect("publishes"),
        TransferDisposition::Published
    );
    let entries = host.take_delivery_entries(peer).expect("delivery entries");
    for entry in &entries {
        match entry.kind {
            DeliveryKind::Transfer => {
                pool.offer_transfer(rid, &entry.bytes, now)
                    .expect("transfer");
            }
            DeliveryKind::Delta => {
                pool.offer_delta(rid, &entry.bytes, now).expect("delta");
            }
        }
    }
    if let Some(last) = entries.last() {
        host.acknowledge_delivery(peer, last.ordinal).expect("acks");
    }
    while let Some(update) = pool.pop_update(rid) {
        match update {
            ReplicaUpdateV3::Snapshot(publication) => {
                replica
                    .apply_snapshot(&publication)
                    .expect("applies snapshot");
            }
            ReplicaUpdateV3::Delta(frame) => {
                replica.apply_delta(&frame).expect("applies delta");
            }
        }
    }
    replica.encounter().mode
}

/// A set-up whose save starts from `campaigns/demo/walk` (empty `engage`) in
/// [`EncounterMode::RealTime`], asserted to be in real time both on the
/// started host and on the loaded save before serving.
fn real_time_setup(name: &str) -> Setup {
    let s = Setup::skeleton("server_binary", name);
    let def = fixture::definition(&s.path("campaign"));
    let rt_bootstrap = Bootstrap {
        settings: HostSettings {
            initial_mode: EncounterMode::RealTime,
            ..HostSettings::multiplayer()
        },
        handlers: Vec::new(),
    };
    let mut started = Host::start(
        &def,
        fixture::SEED,
        fixture::host_config(fixture::INCARNATION),
        0,
        rt_bootstrap,
    )
    .expect("the real-time fixture host starts");
    assert_eq!(
        disclosed_encounter_mode(&mut started),
        Some(NetMode::RealTime),
        "{name}: started host is in real time"
    );
    assert_eq!(
        started.awaiting_orders().len(),
        3,
        "{name}: all three combatants are due in real time"
    );
    save_host_file(&s.path("world.save"), &started, &fixture::identity(&def))
        .expect("the real-time save writes");

    let mut loaded = loaded_attached_host(&s, 8);
    assert_eq!(
        disclosed_encounter_mode(&mut loaded),
        Some(NetMode::RealTime),
        "{name}: loaded save is in real time before serving"
    );
    assert_eq!(
        loaded.awaiting_orders().len(),
        3,
        "{name}: loaded save has three due real-time combatants"
    );
    s
}

/// G6 (G-1): `ai: true` reads `ai=on` and the served real-time world's AI
/// genuinely acts in real time (goblin F strikes hero E after
/// `AI_STEP_DELAY_MS` while the encounter stays in `RealTime`); absent or
/// `false` read `ai=off` and the world stays untouched in both real-time and
/// turn-based modes.
#[test]
fn ai_flag() {
    // `fixture::add_engage_trigger` (moved from `dedicated_smoke.rs`) opens a
    // `Host::start` world in real time (Decision 2 B). Note: with a non-empty
    // `engage` list, `serve.rs` always passes `HostSettings::multiplayer()`
    // (`fight_mode: TurnBased`), so `Host::engaged()` stays `false` during
    // real time and `ai_due`/`drive_ai` (`!engage.is_empty() && !self.engaged`)
    // block real-time AI until a mode switch to turn-based; serving a real-time
    // save with empty `engage` keeps `EncounterMode::RealTime` throughout and
    // exercises the real-time `AiDriver` directly.
    let engage_setup = Setup::skeleton("server_binary", "g6_engage_opens_rt");
    fixture::add_engage_trigger(&engage_setup.path("campaign"));
    let engage_def = fixture::definition(&engage_setup.path("campaign"));
    let mut engage_host = fixture::start_host(&engage_def, fixture::SEED, 8);
    assert_eq!(
        disclosed_encounter_mode(&mut engage_host),
        Some(NetMode::RealTime),
        "add_engage_trigger opens Host::start in real time"
    );
    assert_eq!(engage_host.awaiting_orders().len(), 3);

    // Real-time `ai: true`: world is in `RealTime` before serving, stays in
    // `RealTime` throughout, and its AI strikes E for 2 damage (10 -> 8).
    let rt_on = real_time_setup("g6_rt_on");
    let mut rt_config = rt_on.config();
    rt_config["ai"] = json!(true);
    rt_on.write_config(&rt_config);
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut next_incarnation = 8u64;
    loop {
        let mut server = Server::spawn(&rt_on.config_path(), true);
        let start = server.start();
        assert_eq!(start.line, start_line(start.port, next_incarnation, "on"));
        std::thread::sleep(Duration::from_millis(2000));
        server.send("quit\n");
        assert_eq!(server.wait().code(), Some(0));
        let mut quit_host = loaded_attached_host(&rt_on, next_incarnation + 1);
        next_incarnation += 1;
        if quit_host.server_tick() >= 15 || Instant::now() >= deadline {
            assert_eq!(
                disclosed_encounter_mode(&mut quit_host),
                Some(NetMode::RealTime),
                "the served world stayed in real time through quit"
            );
            assert_eq!(
                quit_host.awaiting_orders().len(),
                2,
                "in real time, goblin F acted and was re-keyed ahead of the clock"
            );
            assert_eq!(
                saved_initial_health(&rt_on, next_incarnation),
                BTreeMap::from([(1, (8, 10)), (2, (10, 10)), (3, (6, 6))]),
                "the real-time AI struck E"
            );
            break;
        }
        // Starved host (loop ticked < 15 times in 2 s): retry up to the 10 s bound.
    }

    // Real-time control with `ai` absent: same real-time save, stays in
    // `RealTime`, ticks past `AI_STEP_DELAY_MS`, and nobody is struck.
    let rt_absent = real_time_setup("g6_rt_absent");
    let mut rt_absent_config = rt_absent.config();
    rt_absent_config
        .as_object_mut()
        .expect("object")
        .remove("ai");
    rt_absent.write_config(&rt_absent_config);
    let mut server = Server::spawn(&rt_absent.config_path(), true);
    let start = server.start();
    assert_eq!(start.line, start_line(start.port, 8, "off"));
    // 60 ticks at full speed, four times the 15 asserted below, so a slow
    // machine does not fail the control.
    std::thread::sleep(Duration::from_millis(3000));
    server.send("quit\n");
    assert_eq!(server.wait().code(), Some(0));
    let mut quit_control = loaded_attached_host(&rt_absent, 9);
    assert!(
        quit_control.server_tick() >= 15,
        "the real-time control loop ticked past AI_STEP_DELAY_MS: {}",
        quit_control.server_tick()
    );
    assert_eq!(
        disclosed_encounter_mode(&mut quit_control),
        Some(NetMode::RealTime),
        "the control world stayed in real time through quit"
    );
    assert_eq!(
        quit_control.awaiting_orders().len(),
        3,
        "in real time without AI, all three combatants remain due"
    );
    assert_eq!(
        saved_initial_health(&rt_absent, 9),
        BTreeMap::from([(1, (10, 10)), (2, (10, 10)), (3, (6, 6))]),
        "real-time control with ai absent: no AI act"
    );

    // Turn-based `ai: true`: world opens turn-based and the unseated head
    // strikes E after `AI_STEP_DELAY_MS`.
    let s = Setup::new("server_binary", "g6_on");
    let mut tb_before = loaded_attached_host(&s, 8);
    assert_eq!(
        disclosed_encounter_mode(&mut tb_before),
        Some(NetMode::TurnBased),
        "the default fixture opens turn-based"
    );
    let mut config = s.config();
    config["ai"] = json!(true);
    s.write_config(&config);
    let mut server = Server::spawn(&s.config_path(), true);
    let start = server.start();
    assert_eq!(start.line, start_line(start.port, 8, "on"));
    std::thread::sleep(Duration::from_millis(1500));
    server.send("quit\n");
    assert_eq!(server.wait().code(), Some(0));
    assert_eq!(
        saved_initial_health(&s, 9),
        BTreeMap::from([(1, (8, 10)), (2, (10, 10)), (3, (6, 6))]),
        "the turn-based AI struck E"
    );

    // Turn-based control: with `ai` absent or false, `ai=off` and E keeps
    // full health.
    for (name, value) in [("g6_off", Some(json!(false))), ("g6_absent", None)] {
        let s = Setup::new("server_binary", name);
        let mut config = s.config();
        match value {
            Some(value) => config["ai"] = value,
            None => {
                config.as_object_mut().expect("object").remove("ai");
            }
        }
        s.write_config(&config);
        let mut server = Server::spawn(&s.config_path(), true);
        let start = server.start();
        assert_eq!(start.line, start_line(start.port, 8, "off"), "{name}");
        std::thread::sleep(Duration::from_millis(900));
        server.send("quit\n");
        assert_eq!(server.wait().code(), Some(0), "{name}");
        assert_eq!(
            saved_initial_health(&s, 9),
            BTreeMap::from([(1, (10, 10)), (2, (10, 10)), (3, (6, 6))]),
            "{name}: no AI act"
        );
    }
}

/// G7 (G-1): an unknown slot and a duplicate slot are the two exact lines,
/// exit 1, and the sidecar is not spent (stage 5 precedes 7).
#[test]
fn slots() {
    let s = Setup::new("server_binary", "g7_unknown");
    s.write_json(
        "invitations.json",
        &json!([invitation_entry(&hex(&x()), "nobody")]),
    );
    let result = run_to_exit(&s);
    assert_eq!(
        assert_one_error(&result),
        "crpg-server: error invitations: entry 0: unknown slot nobody"
    );
    assert_eq!(s.sidecar(), "7\n");

    let s = Setup::new("server_binary", "g7_duplicate");
    s.write_json(
        "invitations.json",
        &json!([
            invitation_entry(&hex(&x()), "player"),
            invitation_entry(&hex(&y()), "player")
        ]),
    );
    let result = run_to_exit(&s);
    assert_eq!(
        assert_one_error(&result),
        "crpg-server: error invitations: entry 1: slot player already has an invitation"
    );
    assert_eq!(s.sidecar(), "7\n");
}

/// G8 (G-1, AT15): loading a save of `walk` after editing its ruleset is
/// `error attach: DigestMismatch at host/bootstrap` with the save untouched;
/// a v1 save prints the legacy line once and the quit save is v2.
#[test]
fn digest_mismatch_and_legacy_line() {
    let s = Setup::new("server_binary", "g8_mismatch");
    let ruleset_path = s.path("campaign/rulesets/minimal-d6.json");
    let mut ruleset: Value =
        serde_json::from_slice(&std::fs::read(&ruleset_path).expect("ruleset reads"))
            .expect("ruleset is JSON");
    ruleset["round_ticks"] = json!(101);
    std::fs::write(
        &ruleset_path,
        serde_json::to_vec_pretty(&ruleset).expect("json"),
    )
    .expect("writes the edited ruleset");
    let before = std::fs::read(s.path("world.save")).expect("the save reads");
    let result = run_to_exit(&s);
    assert_eq!(
        assert_one_error(&result),
        "crpg-server: error attach: DigestMismatch at host/bootstrap"
    );
    assert_eq!(s.sidecar(), "8\n");
    assert_eq!(
        std::fs::read(s.path("world.save")).expect("the save reads"),
        before,
        "the refused attach leaves the save untouched"
    );

    // A v1 save prints the legacy line once and the quit save is v2.
    let s = Setup::with_quests("server_binary", "g8_legacy", &[]);
    let definition = fixture::definition(&s.path("campaign"));
    let mut server = Server::spawn(&s.config_path(), true);
    assert_eq!(server.next_line(), LEGACY_LINE);
    let start = server.start();
    assert_eq!(start.line, start_line(start.port, 8, "off"));
    server.send("quit\n");
    assert_eq!(server.wait().code(), Some(0));
    let lines = server.rest();
    let legacy = lines.iter().filter(|line| *line == LEGACY_LINE).count();
    assert_eq!(legacy, 1, "{lines:?}");
    let payload = load_file(&s.path("world.save"), HOST_SAVE_KIND).expect("the envelope loads");
    assert_eq!(&payload[..4], &[2, 0, 0, 0], "the quit save is v2");
    let loaded = load_host_file(&s.path("world.save"), &s.identity(), 9, 0)
        .expect("the quit save loads at 9");
    assert_eq!(
        loaded.host.definition_digest(),
        Some(definition.identity().digest)
    );
}
