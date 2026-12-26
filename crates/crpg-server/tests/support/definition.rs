#![allow(dead_code)]
//! Shared campaign-definition helpers for `crpg-server`'s host bootstrap
//! tests (T196 Notation): repository-relative walks, in-memory edits, compile
//! and the shipped identities and hostings.

use std::collections::BTreeMap;
use std::path::Path;

use crpg_core::{EntityId, Ulid};
use crpg_game::{
    campaign_document_path, compile, GameDefinition, SourcePath, CAMPAIGN_LIMITS, ENGINE_VERSION,
};
use crpg_persist::{walk_campaign, RealFs, WalkLimits};
use crpg_server::host::{Bootstrap, Host, HostConfig, HostSettings, ProtocolSelection};
use serde_json::Value;

/// A walked or edited campaign document set.
pub type Files = BTreeMap<SourcePath, Vec<u8>>;

/// `u(n)`: `Ulid::from_u128(n)`.
pub fn u(n: u128) -> Ulid {
    Ulid::from_u128(n)
}

/// Shipped ids: area `D`, hero placement `E`, goblin placement `F`, ruleset
/// `J`, encounter `N`, second hero `Q`, factions `S` (heroes) and `T`
/// (goblins).
pub const D: Ulid = Ulid::from_u128(13);
/// Hero placement.
pub const E: Ulid = Ulid::from_u128(14);
/// Goblin placement.
pub const F: Ulid = Ulid::from_u128(15);
/// Ruleset.
pub const J: Ulid = Ulid::from_u128(18);
/// Encounter.
pub const N: Ulid = Ulid::from_u128(21);
/// Second hero placement.
pub const Q: Ulid = Ulid::from_u128(23);
/// Heroes' faction.
pub const S: Ulid = Ulid::from_u128(25);
/// Goblins' faction.
pub const T: Ulid = Ulid::from_u128(26);

/// `files(p)`: campaign directory `p` (repository-relative) walked with the
/// four `CAMPAIGN_LIMITS` numbers.
pub fn files(path: &str) -> Files {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path);
    let limits = WalkLimits {
        file_bytes: CAMPAIGN_LIMITS.file_bytes,
        entries: CAMPAIGN_LIMITS.entries,
        depth: CAMPAIGN_LIMITS.depth,
        total_bytes: CAMPAIGN_LIMITS.total_bytes,
    };
    walk_campaign(&RealFs, &root, &limits, campaign_document_path).expect("campaign walks")
}

/// `with(fs, path, json)`: replaces or adds one file (`to_vec_pretty`).
pub fn with(fs: &mut Files, path: &str, json: Value) {
    let key: SourcePath = path.parse().expect("campaign source path");
    fs.insert(
        key,
        serde_json::to_vec_pretty(&json).expect("json serializes"),
    );
}

/// `def(fs)`: compiles `fs` at `ENGINE_VERSION` and returns its definition.
pub fn def(fs: &Files) -> GameDefinition {
    compile(fs, ENGINE_VERSION)
        .expect("campaign compiles")
        .definition
}

/// `BASIC`: `files("campaigns/fixtures/combat_basic")`.
pub fn basic() -> Files {
    files("campaigns/fixtures/combat_basic")
}

/// `ADV`: `files("campaigns/demo/adventure")`.
pub fn adventure() -> Files {
    files("campaigns/demo/adventure")
}

/// `WALK`: `files("campaigns/demo/walk")`.
pub fn walk() -> Files {
    files("campaigns/demo/walk")
}

/// `MP`: the dedicated hosting's bootstrap (multiplayer settings, no
/// handlers).
pub fn mp() -> Bootstrap {
    Bootstrap {
        settings: HostSettings::multiplayer(),
        handlers: Vec::new(),
    }
}

/// `SP`: the embedded hosting's bootstrap (single-player settings, no
/// handlers).
pub fn sp() -> Bootstrap {
    Bootstrap {
        settings: HostSettings::single_player(),
        handlers: Vec::new(),
    }
}

/// `CFG`: `HostConfig { protocol: ProtocolSelection::V2, incarnation: 1 }`.
pub const CFG: HostConfig = HostConfig {
    protocol: ProtocolSelection::V2,
    incarnation: 1,
};

/// `ent(h, p)`: the entity `h.placements()` pairs with placement `p`.
pub fn ent(host: &Host, placement: Ulid) -> EntityId {
    host.placements()
        .into_iter()
        .find_map(|(entity, placed)| (placed == placement).then_some(entity))
        .unwrap_or_else(|| panic!("placement {placement} is not placed"))
}
