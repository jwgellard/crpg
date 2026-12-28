//! The dedicated server's start-up stages and `load_definition` (T196f);
//! T196g runs the binary on a campaign directory.

use std::collections::BTreeSet;
use std::fmt::{self, Display};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crpg_game::{campaign_document_path, compile, DataError, GameDefinition, CAMPAIGN_LIMITS};
use crpg_net::protocol_v3::PauseRights;
use crpg_net_quic::{Credential, QuicServer, ServerConfig, ServerIdentity, ServerLimits};
use crpg_persist::{RealFs, WalkLimits};
use rustls_pki_types::pem::PemObject;
use rustls_pki_types::{CertificateDer, PrivatePkcs8KeyDer};
use serde::Deserialize;

use crate::host::{Bootstrap, Host, HostConfig, HostSettings, ProtocolSelection, SeatGrant};
use crate::quic::{Invitation, QuicHost, V4Invitation, MAX_INVITATIONS};
use crate::run::{AiDriver, HostLoop, QuicHosting};
use crate::runner::{self, RunnerHandle, SystemClock};
use crate::save::{load_host_file, SaveIdentity};

/// The time the host is loaded, started and looped at, and the origin of the
/// runner's clock (Reading 2): the binary never reads a clock.
const START_MS: u64 = 0;

/// The line printed when a loaded save carries no content digest (G-1).
const LEGACY_SAVE_LINE: &str = "crpg-server: save has no content digest; the next save stamps it";

/// Why a campaign directory did not produce a definition.
#[derive(Debug)]
pub enum LoadDefinitionError {
    /// The bounded walk over the campaign directory failed.
    Walk(crpg_persist::WalkError<DataError>),
    /// The campaign did not compile.
    Compile(crpg_game::CompileError),
}

impl fmt::Display for LoadDefinitionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Walk(error) => fmt::Display::fmt(error, f),
            Self::Compile(error) => fmt::Display::fmt(error, f),
        }
    }
}

/// Walks `campaign` with the four campaign limits and compiles it at the
/// engine's version.
pub fn load_definition(campaign: &Path) -> Result<GameDefinition, LoadDefinitionError> {
    let limits = WalkLimits {
        file_bytes: CAMPAIGN_LIMITS.file_bytes,
        entries: CAMPAIGN_LIMITS.entries,
        depth: CAMPAIGN_LIMITS.depth,
        total_bytes: CAMPAIGN_LIMITS.total_bytes,
    };
    let files = crpg_persist::walk_campaign(&RealFs, campaign, &limits, campaign_document_path)
        .map_err(LoadDefinitionError::Walk)?;
    let compiled =
        compile(&files, crpg_game::ENGINE_VERSION).map_err(LoadDefinitionError::Compile)?;
    Ok(compiled.definition)
}

/// One start-up or run failure: `stage` is a B-11 word, `detail` its text.
pub struct Failure {
    /// The start-up stage that failed.
    pub stage: &'static str,
    /// The failure's text.
    pub detail: String,
}

/// The closure that turns any displayable error into a failure at `stage`.
fn fail<E: Display>(stage: &'static str) -> impl FnOnce(E) -> Failure {
    move |error| Failure {
        stage,
        detail: error.to_string(),
    }
}

/// The sinks of [`Log`].
struct LogInner {
    /// The log file, once stage 2 opened it.
    file: Option<File>,
}

/// Standard error plus the optional log file, shared by the main thread, the
/// observer and the signal handler. Each line is one unbuffered `write_all`
/// per sink, so `process::exit` loses nothing; a failed write is ignored.
#[derive(Clone)]
pub struct Log(Arc<Mutex<LogInner>>);

#[allow(clippy::new_without_default)]
impl Log {
    /// A log writing to standard error alone.
    pub fn new() -> Self {
        Log(Arc::new(Mutex::new(LogInner { file: None })))
    }

    /// From now on lines go to `file` too.
    pub fn attach(&self, file: File) {
        lock(&self.0).file = Some(file);
    }

    /// Writes `text` and a newline to every sink.
    pub fn line(&self, text: &str) {
        let mut bytes = Vec::with_capacity(text.len() + 1);
        bytes.extend_from_slice(text.as_bytes());
        bytes.push(b'\n');
        let mut inner = lock(&self.0);
        let _ = io::stderr().write_all(&bytes);
        if let Some(file) = inner.file.as_mut() {
            let _ = file.write_all(&bytes);
        }
    }
}

/// Locks `mutex`; a poisoned lock is used as is.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

// ---------------------------------------------------------------------------
// The configuration and invitations files (JSON, `deny_unknown_fields`).
// ---------------------------------------------------------------------------

/// How the host starts: a fresh world from the campaign or its save file.
#[derive(Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Mode {
    /// Start a fresh world from the definition; no save may exist yet.
    Start,
    /// Load the existing save and attach it to the definition.
    Load,
}

/// The configuration file.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    /// The UDP address to bind.
    listen: SocketAddr,
    /// The certificate file (DER, or PEM `CERTIFICATE`).
    certificate: PathBuf,
    /// The private key file (PKCS#8 DER, or PEM `PRIVATE KEY`).
    private_key: PathBuf,
    /// The invitations file.
    invitations: PathBuf,
    /// The save file; its `.incarnation` sidecar sits beside it.
    save: PathBuf,
    /// The campaign directory to compile.
    campaign: PathBuf,
    /// Start a fresh world or load the save.
    mode: Mode,
    /// The world seed, `mode: start` only.
    seed: Option<u64>,
    /// Run the server AI (T196d's driver).
    #[serde(default)]
    ai: bool,
    /// The log file, if lines are to be kept.
    log_file: Option<PathBuf>,
    /// Serve the movement wire (protocol v4) instead of the combat wire
    /// (T155d); absent or `null` is `false`.
    movement: Option<bool>,
}

/// One invitation of the invitations file.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InvitationEntry {
    /// 64 lowercase hex digits.
    credential: String,
    /// The seat-plan slot the principal holds.
    slot: String,
    /// The principal's own pause rights (a movement world only, T155d).
    rights: Option<RightsEntry>,
}

/// `PauseRights`, key for key (T155d).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RightsEntry {
    /// The principal may pause.
    pause: bool,
    /// The principal may unpause.
    unpause: bool,
}

impl From<RightsEntry> for PauseRights {
    fn from(r: RightsEntry) -> Self {
        PauseRights {
            pause: r.pause,
            unpause: r.unpause,
        }
    }
}

/// One validated invitation entry, before its slot's seat grant is read
/// (T196g).
enum Spec {
    /// A combat-wire (`/1`, `/2`) invitation.
    Combat {
        /// The principal's credential.
        credential: Credential,
        /// The seat-plan slot whose grant it takes.
        slot: String,
    },
    /// A movement-wire (`/3`, v4) invitation.
    Movement {
        /// The principal's credential.
        credential: Credential,
        /// The seat-plan slot whose grant it takes.
        slot: String,
        /// The principal's own pause rights.
        rights: PauseRights,
    },
}

/// `path` joined to `base` when relative (an absolute `path` stays as it is).
fn resolve(base: &Path, path: &Path) -> PathBuf {
    base.join(path)
}

/// Exactly 64 characters of `0-9a-f` as 32 bytes.
fn parse_credential(text: &str) -> Option<Vec<u8>> {
    fn digit(b: u8) -> Option<u8> {
        match b {
            b'0'..=b'9' => Some(b - b'0'),
            b'a'..=b'f' => Some(b - b'a' + 10),
            _ => None,
        }
    }
    let bytes = text.as_bytes();
    if bytes.len() != 64 {
        return None;
    }
    let mut out = Vec::with_capacity(32);
    for pair in bytes.as_chunks::<2>().0.iter() {
        out.push((digit(pair[0])? << 4) | digit(pair[1])?);
    }
    Some(out)
}

// ---------------------------------------------------------------------------
// Certificate and key bytes (B-19, Reading 7).
// ---------------------------------------------------------------------------

/// The PEM block `bytes` hold, from its `-----BEGIN` on, when they start one
/// after any leading ASCII whitespace. The decoder wants the header at the
/// start of a line, so the whitespace is dropped (S11's indented file).
fn pem_block(bytes: &[u8]) -> Option<&[u8]> {
    let start = bytes
        .iter()
        .position(|b| !b.is_ascii_whitespace())
        .unwrap_or(bytes.len());
    let block = &bytes[start..];
    block.starts_with(b"-----BEGIN").then_some(block)
}

/// The DER bytes of a certificate file: PEM is decoded, anything else is DER
/// and returned unchanged (B-19).
fn certificate_der(bytes: Vec<u8>) -> Result<Vec<u8>, rustls_pki_types::pem::Error> {
    match pem_block(&bytes) {
        Some(block) => CertificateDer::from_pem_slice(block).map(|der| der.as_ref().to_vec()),
        None => Ok(bytes),
    }
}

/// The PKCS#8 DER bytes of a key file: PEM is decoded, anything else is DER
/// and returned unchanged (B-19).
fn private_key_der(bytes: Vec<u8>) -> Result<Vec<u8>, rustls_pki_types::pem::Error> {
    match pem_block(&bytes) {
        Some(block) => {
            PrivatePkcs8KeyDer::from_pem_slice(block).map(|key| key.secret_pkcs8_der().to_vec())
        }
        None => Ok(bytes),
    }
}

// ---------------------------------------------------------------------------
// Start-up (B-11, T196g G-1).
// ---------------------------------------------------------------------------

/// The incarnation sidecar's path: `<save>.incarnation`.
fn sidecar_path(save: &Path) -> PathBuf {
    let mut name = save.as_os_str().to_owned();
    name.push(".incarnation");
    PathBuf::from(name)
}

/// Spends the next incarnation: reads the sidecar, writes `last + 1` and
/// returns it (stage 7).
fn spend_incarnation(save: &Path) -> Result<u64, Failure> {
    let path = sidecar_path(save);
    let last = match fs::read(&path) {
        Ok(bytes) => {
            let digits = bytes.strip_suffix(b"\n").unwrap_or(&bytes);
            if digits.is_empty() || !digits.iter().all(u8::is_ascii_digit) {
                return Err(fail("incarnation")("unreadable sidecar"));
            }
            std::str::from_utf8(digits)
                .ok()
                .and_then(|text| text.parse::<u64>().ok())
                .ok_or_else(|| fail("incarnation")("unreadable sidecar"))?
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => 0,
        Err(error) => return Err(fail("incarnation")(error)),
    };
    let next = last
        .checked_add(1)
        .ok_or_else(|| fail("incarnation")("exhausted"))?;
    let write = || -> io::Result<()> {
        let mut file = File::create(&path)?;
        file.write_all(format!("{next}\n").as_bytes())?;
        file.sync_all()
    };
    write().map_err(fail("incarnation"))?;
    Ok(next)
}

/// Reads and parses a JSON file.
fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<T, String> {
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    serde_json::from_slice(&bytes).map_err(|e| e.to_string())
}

/// The dedicated hosting's bootstrap: multiplayer settings and no handlers.
fn bootstrap() -> Bootstrap {
    Bootstrap {
        settings: HostSettings::multiplayer(),
        handlers: Vec::new(),
    }
}

/// One invitation ready to register, of the kind the world's wire takes
/// (T155d, T196g).
enum Built {
    /// A combat-wire (`/1`, `/2`) invitation.
    Combat(Invitation),
    /// A movement-wire (`/3`, v4) invitation.
    Movement(V4Invitation),
}

/// Builds one invitation from its slot's seat grant and its pause rights.
fn invitation(spec: Spec, grants: &[SeatGrant]) -> Result<Built, String> {
    let (credential, slot, rights) = match spec {
        Spec::Combat { credential, slot } => (credential, slot, None),
        Spec::Movement {
            credential,
            slot,
            rights,
        } => (credential, slot, Some(rights)),
    };
    let grant = grants
        .iter()
        .find(|grant| grant.slot == slot)
        .ok_or_else(|| format!("slot {slot} has no seat grant"))?;
    Ok(match rights {
        Some(rights) => Built::Movement(V4Invitation {
            credential,
            control: grant.control.clone(),
            grants: grant.disclosure.clone(),
            facts: grant.facts.clone(),
            rights,
        }),
        None => Built::Combat(Invitation {
            credential,
            control: grant.control.clone(),
            grants: grant.disclosure.clone(),
        }),
    })
}

/// The served process after `serve`'s stages, before the signal handler and
/// the start line.
pub struct Started {
    /// The loop's owner.
    pub handle: RunnerHandle<QuicHosting>,
    /// Where the world is saved.
    pub save: PathBuf,
    /// The campaign identity the save carries.
    pub identity: SaveIdentity,
    /// The start line to write once the signal handler is set.
    pub start_line: String,
}

/// Starts the server: T196g's stages 1 to 14 on a campaign directory. On
/// success the loop is running and the start line is ready to be written.
pub fn serve(config_path: &Path, log: &Log) -> Result<Started, Failure> {
    // 1. config.
    let config: Config = read_json(config_path).map_err(fail("config"))?;
    if config.mode == Mode::Load && config.seed.is_some() {
        return Err(fail("config")("seed needs mode start"));
    }
    let movement = config.movement == Some(true);
    let base = config_path.parent().unwrap_or_else(|| Path::new(""));
    let save = resolve(base, &config.save);

    // 2. log.
    if let Some(name) = &config.log_file {
        let file = OpenOptions::new()
            .append(true)
            .create(true)
            .open(resolve(base, name))
            .map_err(fail("log"))?;
        log.attach(file);
    }

    // 3. certificate.
    let read = |name: &Path, what: &str| -> Result<Vec<u8>, Failure> {
        fs::read(resolve(base, name)).map_err(|e| Failure {
            stage: "certificate",
            detail: format!("{what} file: {e}"),
        })
    };
    let wrap = |what: &str| {
        let what = what.to_owned();
        move |e: rustls_pki_types::pem::Error| Failure {
            stage: "certificate",
            detail: format!("{what} file: {e}"),
        }
    };
    let cert =
        certificate_der(read(&config.certificate, "certificate")?).map_err(wrap("certificate"))?;
    let key =
        private_key_der(read(&config.private_key, "private_key")?).map_err(wrap("private_key"))?;
    let identity_key = ServerIdentity::new(cert, key);

    // 4. campaign.
    let definition =
        load_definition(&resolve(base, &config.campaign)).map_err(fail("campaign"))?;

    // 5. invitations.
    let entries: Vec<InvitationEntry> =
        read_json(&resolve(base, &config.invitations)).map_err(fail("invitations"))?;
    if entries.is_empty() {
        return Err(fail("invitations")("no invitations"));
    }
    if entries.len() > MAX_INVITATIONS {
        return Err(fail("invitations")("too many invitations"));
    }
    let slots: Vec<String> = definition
        .seats()
        .slots()
        .iter()
        .map(|seat| seat.slot.clone())
        .collect();
    let mut taken: BTreeSet<String> = BTreeSet::new();
    let mut invitations = Vec::with_capacity(entries.len());
    for (i, entry) in entries.into_iter().enumerate() {
        let credential = parse_credential(&entry.credential)
            .and_then(|bytes| Credential::new(bytes).ok())
            .ok_or_else(|| {
                fail("invitations")(format!("entry {i}: credential is not 64 lowercase hex"))
            })?;
        if !slots.iter().any(|slot| *slot == entry.slot) {
            return Err(fail("invitations")(format!(
                "entry {i}: unknown slot {}",
                entry.slot
            )));
        }
        if !taken.insert(entry.slot.clone()) {
            return Err(fail("invitations")(format!(
                "entry {i}: slot {} already has an invitation",
                entry.slot
            )));
        }
        let spec = match (movement, entry.rights) {
            (true, Some(rights)) => Spec::Movement {
                credential,
                slot: entry.slot,
                rights: rights.into(),
            },
            (true, None) => {
                return Err(fail("invitations")(format!(
                    "entry {i}: movement needs rights"
                )));
            }
            (false, None) => Spec::Combat {
                credential,
                slot: entry.slot,
            },
            (false, Some(_)) => {
                return Err(fail("invitations")(format!(
                    "entry {i}: rights need movement"
                )));
            }
        };
        invitations.push(spec);
    }

    // 6. mode.
    match config.mode {
        Mode::Start => {
            if save.exists() {
                return Err(fail("mode")(format!(
                    "a save already exists at {}",
                    save.display()
                )));
            }
        }
        Mode::Load => {
            if !save.exists() {
                return Err(fail("mode")(format!("no save at {}", save.display())));
            }
        }
    }

    // 7. incarnation.
    let incarnation = spend_incarnation(&save)?;

    // 8. host.
    let identity = SaveIdentity {
        campaign_id: definition.identity().campaign,
        campaign_version: definition.identity().version.clone(),
    };
    let mut host = match config.mode {
        Mode::Load => {
            let mut host = load_host_file(&save, &identity, incarnation, START_MS)
                .map_err(fail("load"))?
                .host;
            if host.definition_digest().is_none() {
                log.line(LEGACY_SAVE_LINE);
            }
            host.attach(&definition, START_MS, bootstrap())
                .map_err(fail("attach"))?;
            host
        }
        Mode::Start => Host::start(
            &definition,
            config.seed.unwrap_or(0),
            HostConfig {
                protocol: ProtocolSelection::V2,
                incarnation,
            },
            START_MS,
            bootstrap(),
        )
        .map_err(fail("open"))?,
    };

    // 9. unpause.
    host.unpause(START_MS).map_err(fail("unpause"))?;

    // 10. bind.
    let pin = identity_key.pin().to_hex();
    let server_config = ServerConfig {
        bind: config.listen,
        identity: identity_key,
        limits: ServerLimits::v1(),
    };
    let server = if movement {
        QuicServer::bind_movement_resumable(server_config)
    } else {
        QuicServer::bind_resumable(server_config)
    }
    .map_err(fail("bind"))?;

    // 11. start.
    let mut quic =
        QuicHost::start_resumable(host, server, START_MS).map_err(|f| fail("start")(f.error))?;

    // 12. register.
    let count = invitations.len();
    let grants: Vec<SeatGrant> = quic.host().seat_grants().to_vec();
    for (i, spec) in invitations.into_iter().enumerate() {
        match invitation(spec, &grants).map_err(|detail| fail("register")(detail))? {
            Built::Combat(invitation) => quic.register_invitation(invitation).map(|_| ()),
            Built::Movement(invitation) => quic.register_v4_invitation(invitation).map(|_| ()),
        }
        .map_err(|e| fail("register")(format!("entry {i}: {e}")))?;
    }

    // 13. hosting, hook and observer.
    let addr = quic.local_addr();
    let mut hosting = QuicHosting::new(quic);
    let ai_on = config.ai;
    if ai_on {
        hosting.set_ai(Some(AiDriver::new().into_quic_hook()));
    }
    let observer_log = log.clone();
    hosting.set_intake_observer(Some(Box::new(move |now_ms, report| {
        for rejection in report.rejections() {
            observer_log.line(&format!("crpg-server: reject t={now_ms} {rejection}"));
        }
    })));

    // 14. spawn.
    let handle = runner::spawn(
        HostLoop::new(hosting, START_MS),
        SystemClock::starting_at(START_MS),
    )
    .map_err(fail("spawn"))?;

    // The start line's text.
    let start_line = format!(
        "crpg-server: start listen={addr} incarnation={incarnation} pin={pin} nav=bound ai={} invitations={count}{}",
        if ai_on { "on" } else { "off" },
        if movement { " movement=on" } else { "" },
    );
    Ok(Started {
        handle,
        save,
        identity,
        start_line,
    })
}
