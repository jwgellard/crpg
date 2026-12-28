#![allow(dead_code)] // Each test crate uses a different subset.
//! The dedicated-binary tests' shared fixture (T196g): a temp case directory
//! holding a copy of `campaigns/demo/walk` (the implicit slot `"player"`, or
//! the two-slot plan `one: [E, F]`, `two: [Q]`), the certificate and key, the
//! incarnation sidecar, an invitations file, a save started from the campaign
//! and the configuration file.

use std::fs;
use std::path::{Path, PathBuf};

use crpg_core::Ulid;
use crpg_game::GameDefinition;
use crpg_server::host::{Bootstrap, Host, HostConfig, HostSettings, ProtocolSelection};
use crpg_server::save::{load_host_file, save_host_file, SaveIdentity};
use crpg_sim::HistoryWorld;
use serde_json::{json, Value};

use super::rig;

/// `Ulid::from_u128(n)`, the text of the contract's `u(n)`.
pub fn u(n: u128) -> Ulid {
    Ulid::from_u128(n)
}

/// The fixture campaign's area `D`.
pub const D: Ulid = Ulid::from_u128(13);
/// The fixture campaign's hero placement `E`.
pub const E: Ulid = Ulid::from_u128(14);
/// The fixture campaign's goblin placement `F`.
pub const F: Ulid = Ulid::from_u128(15);
/// The fixture campaign's encounter `N`.
pub const N: Ulid = Ulid::from_u128(21);
/// The fixture campaign's second hero placement `Q`.
pub const Q: Ulid = Ulid::from_u128(23);

/// The fixture campaign's only ability, the strike (`u(19)`).
pub fn strike() -> Ulid {
    Ulid::from_u128(19)
}

/// The seed the fixture's save is started at.
pub const SEED: u64 = 7;
/// The incarnation the fixture's save is written at (so the sidecar reads 7
/// and the next incarnation is 8).
pub const INCARNATION: u64 = 7;
/// The fixture campaign, repository-relative.
pub const WALK: &str = "campaigns/demo/walk";

/// The repository root's path to a shipped path.
pub fn shipped(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(relative)
}

/// Copies every file under `src` to `dst` (`std` only).
pub fn copy_dir(src: &Path, dst: &Path) {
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

/// `CARGO_TARGET_TMPDIR/crpg-server/<suite>/<slug>`, emptied first.
pub fn case_dir(suite: &str, slug: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("crpg-server")
        .join(suite)
        .join(slug);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("creates the case directory");
    dir
}

/// Writes `value` as pretty JSON at `relative` under `dir`, creating parents.
pub fn write_json(dir: &Path, relative: &str, value: &Value) {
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

/// The two-client seat plan: `one` controls `E` and `F`, `two` controls `Q`.
pub fn two_slots() -> Value {
    json!([
        {"slot": "one", "controls": [E.to_string(), F.to_string()]},
        {"slot": "two", "controls": [Q.to_string()]}
    ])
}

/// Copies `campaigns/demo/walk` into `dir`. With `Some(players)` the
/// campaign's implicit seat plan is replaced by that authored `players` array.
pub fn campaign(dir: &Path, players: Option<Value>) {
    copy_dir(&shipped(WALK), dir);
    if let Some(players) = players {
        let path = dir.join("campaign.json");
        let mut document: Value = serde_json::from_slice(&fs::read(&path).expect("campaign reads"))
            .expect("campaign is JSON");
        document["players"] = players;
        write_json(dir, "campaign.json", &document);
    }
}

/// Adds a 4 m (`262144` raw) proximity `engage` trigger to the copied
/// campaign's `encounters/first-blood.json` so `Host::start` opens the
/// encounter in real time (Decision 2 B).
pub fn add_engage_trigger(campaign_dir: &Path) {
    let encounter_path = campaign_dir.join("encounters/first-blood.json");
    let mut encounter: Value =
        serde_json::from_slice(&fs::read(&encounter_path).expect("encounter reads"))
            .expect("encounter is JSON");
    encounter["engage"] = json!([{"type": "proximity", "value": {"distance": 262144}}]);
    fs::write(
        &encounter_path,
        serde_json::to_vec_pretty(&encounter).expect("json"),
    )
    .expect("writes the engagement trigger");
}

/// Compiles the campaign copied at `dir`.
pub fn definition(dir: &Path) -> GameDefinition {
    crpg_server::serve::load_definition(dir).expect("the fixture campaign compiles")
}

/// The identity a save of `definition` carries.
pub fn identity(definition: &GameDefinition) -> SaveIdentity {
    SaveIdentity {
        campaign_id: definition.identity().campaign,
        campaign_version: definition.identity().version.clone(),
    }
}

/// The dedicated hosting's bootstrap: multiplayer settings, no handlers.
pub fn bootstrap() -> Bootstrap {
    Bootstrap {
        settings: HostSettings::multiplayer(),
        handlers: Vec::new(),
    }
}

/// `HostConfig { protocol: V2, incarnation }`.
pub fn host_config(incarnation: u64) -> HostConfig {
    HostConfig {
        protocol: ProtocolSelection::V2,
        incarnation,
    }
}

/// A host started from `definition` at `seed` (incarnation `incarnation`, time
/// 0).
pub fn start_host(definition: &GameDefinition, seed: u64, incarnation: u64) -> Host {
    Host::start(definition, seed, host_config(incarnation), 0, bootstrap())
        .expect("the fixture host starts")
}

/// Saves a host started from `definition` at `seed` (incarnation
/// `incarnation`) to `save` under the definition's identity.
pub fn save_started(save: &Path, definition: &GameDefinition, seed: u64, incarnation: u64) {
    let host = start_host(definition, seed, incarnation);
    save_host_file(save, &host, &identity(definition)).expect("the started host saves");
}

/// One invitation entry of the invitations file.
pub fn invitation_entry(credential_hex: &str, slot: &str) -> Value {
    json!({
        "credential": credential_hex,
        "slot": slot
    })
}

/// `hex(bytes)`: lowercase hex.
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The credential `X`: 32 bytes of `0x11`.
pub fn x() -> Vec<u8> {
    vec![0x11; 32]
}

/// The credential `Y`: 32 bytes of `0x22`.
pub fn y() -> Vec<u8> {
    vec![0x22; 32]
}

/// The expected start line for the default one-invitation set-up.
pub fn start_line(port: u16, incarnation: u64, ai: &str) -> String {
    format!(
        "crpg-server: start listen=127.0.0.1:{port} incarnation={incarnation} pin={} nav=bound ai={ai} invitations=1",
        rig::SERVER_A_PIN_HEX
    )
}

/// One case's directory: a `campaign/copy of `campaigns/demo/walk`, the
/// certificate and key, the sidecar (`7\n`), the invitations file, the save
/// and the configuration file.
pub struct Setup {
    pub dir: PathBuf,
    pub suite: &'static str,
}

impl Setup {
    /// A fresh directory `suite/name` with the certificate, key, sidecar
    /// (`7\n`), invitations (one entry for `X` on slot `"player"`), a save
    /// started from the campaign at [`SEED`] and the default configuration.
    pub fn new(suite: &'static str, name: &str) -> Setup {
        let setup = Setup::skeleton(suite, name);
        let definition = definition(&setup.path("campaign"));
        save_started(&setup.path("world.save"), &definition, SEED, INCARNATION);
        setup
    }

    /// A fresh directory `suite/name` with every file but the save.
    pub fn skeleton(suite: &'static str, name: &str) -> Setup {
        Setup::fresh(
            suite,
            name,
            None,
            json!([invitation_entry(&hex(&x()), "player")]),
        )
    }

    /// A fresh directory `suite/name` with the authored `players` seat plan,
    /// the given `invitations` array, the certificate, key, sidecar, a save
    /// started from the campaign and the default configuration.
    pub fn with_slots(
        suite: &'static str,
        name: &str,
        players: Value,
        invitations: Value,
    ) -> Setup {
        let setup = Setup::fresh(suite, name, Some(players), invitations);
        let definition = definition(&setup.path("campaign"));
        save_started(&setup.path("world.save"), &definition, SEED, INCARNATION);
        setup
    }

    /// The two-client fixture: the `one`/`two` seat plan with `X` on `one`
    /// and `Y` on `two`.
    pub fn two_slots(suite: &'static str, name: &str) -> Setup {
        Setup::with_slots(
            suite,
            name,
            two_slots(),
            json!([
                invitation_entry(&hex(&x()), "one"),
                invitation_entry(&hex(&y()), "two")
            ]),
        )
    }

    /// Every file of a set-up: the campaign copy, the certificate, the key,
    /// the sidecar (`7\n`), the invitations and the default configuration.
    fn fresh(suite: &'static str, name: &str, players: Option<Value>, invitations: Value) -> Setup {
        let dir = case_dir(suite, name);
        campaign(&dir.join("campaign"), players);
        let setup = Setup { dir, suite };
        fs::write(setup.path("server.cert.der"), rig::SERVER_A_CERT).expect("cert");
        fs::write(setup.path("server.key.pk8.der"), rig::SERVER_A_KEY).expect("key");
        fs::write(setup.path("world.save.incarnation"), "7\n").expect("sidecar");
        setup.write_json("invitations.json", &invitations);
        let config = setup.config();
        setup.write_config(&config);
        setup
    }

    /// A skeleton whose save holds `quests` as `(quest, state)` pairs set on
    /// an area-`D` authority (T196g G3).
    pub fn with_quests(suite: &'static str, name: &str, quests: &[(u128, u128)]) -> Setup {
        let setup = Setup::skeleton(suite, name);
        let mut history = HistoryWorld::new_in_area(SEED, D);
        for &(quest, state) in quests {
            history
                .set_quest_state(u(quest), u(state))
                .expect("sets a fresh quest's state");
        }
        history
            .acknowledge(history.last_sequence())
            .expect("acknowledges its own range");
        let host =
            Host::from_history(history, host_config(INCARNATION), 0).expect("wraps the authority");
        let definition = definition(&setup.path("campaign"));
        save_host_file(&setup.path("world.save"), &host, &identity(&definition))
            .expect("saves the quest host");
        setup
    }

    /// The case directory's file `name`.
    pub fn path(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }

    /// The configuration file's path, as the process is given it.
    pub fn config_path(&self) -> PathBuf {
        self.path("config.json")
    }

    /// The default configuration (`mode: "load"`).
    pub fn config(&self) -> Value {
        json!({
            "listen": "127.0.0.1:0",
            "certificate": "server.cert.der",
            "private_key": "server.key.pk8.der",
            "invitations": "invitations.json",
            "save": "world.save",
            "campaign": "campaign",
            "mode": "load"
        })
    }

    /// The default configuration with `mode: "start"` and `seed`.
    pub fn start_config(&self, seed: u64) -> Value {
        let mut config = self.config();
        config["mode"] = json!("start");
        config["seed"] = json!(seed);
        config
    }

    /// Writes `value` as JSON at `name` under the case directory.
    pub fn write_json(&self, name: &str, value: &Value) {
        fs::write(self.path(name), serde_json::to_vec(value).expect("json")).expect("write");
    }

    /// Writes `config` as the case directory's `config.json`.
    pub fn write_config(&self, config: &Value) {
        self.write_json("config.json", config);
    }

    /// The sidecar's text.
    pub fn sidecar(&self) -> String {
        fs::read_to_string(self.path("world.save.incarnation")).expect("sidecar reads")
    }

    /// The campaign's identity, from the copied campaign.
    pub fn identity(&self) -> SaveIdentity {
        identity(&definition(&self.path("campaign")))
    }

    /// Whether the saved world loads at `incarnation` (time 0) under the
    /// campaign's identity.
    pub fn loads_at(&self, incarnation: u64) -> bool {
        load_host_file(&self.path("world.save"), &self.identity(), incarnation, 0).is_ok()
    }
}
