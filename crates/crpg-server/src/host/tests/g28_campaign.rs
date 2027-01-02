//! T200a: the host holds one `Campaign` where it held one `HistoryWorld`
//! (ADR-0039 A2.3, row F0f): one area, the hash, the checkpoint over the
//! held area, and the source guards that keep the old field gone.

use super::*;

use super::g21_operation_entry::{r_host, r_world, rest};
use super::g25_bootstrap::basic_files;
use crate::checkpoint::load_checkpoint;
use crate::host::operation::OperationAuthority;
use crpg_game::{compile, ENGINE_VERSION};
use crpg_sim::OperationRegistry;

/// The entry area of `combat_basic`.
const ENTRY_AREA: u128 = 13;

const CFG_V2: HostConfig = HostConfig {
    protocol: ProtocolSelection::V2,
    incarnation: 1,
};

/// `S`: `Host::start` over `combat_basic`, built as g25 builds its definition.
fn s_host() -> Host {
    let definition = compile(&basic_files(), ENGINE_VERSION)
        .expect("fixture compiles")
        .definition;
    Host::start(
        &definition,
        7,
        CFG_V2,
        0,
        Bootstrap {
            settings: HostSettings::multiplayer(),
            handlers: Vec::new(),
        },
    )
    .expect("starts")
}

/// A1 (A-1, A-2): every constructor holds one area and empty campaign state.
#[test]
fn constructors_hold_one_area_with_empty_state() {
    let new = Host::new(7, CFG_V2, 0).expect("new");
    assert_eq!(new.campaign.areas().count(), 1);
    assert_eq!(new.area_key(), None);
    assert_eq!(new.area(), None);
    assert!(new.campaign.state().is_empty());

    let r = r_host();
    assert_eq!(r.campaign.areas().count(), 1);
    assert!(r.campaign.state().is_empty());
    assert_eq!(r.authority_hash(), history_hash(&r_world()));
    assert_eq!(r.area_key(), r.area());

    let mut pending = r_world();
    pending
        .spawn(crpg_sim::EntityMeta::default())
        .expect("journals a spawn");
    assert!(pending.pending_len() != 0);
    assert!(matches!(
        Host::from_history(pending, CFG_V2, 0),
        Err(HostError::PendingHistory)
    ));

    let s = s_host();
    assert_eq!(s.campaign.areas().count(), 1);
    assert!(s.campaign.state().is_empty());
    assert_eq!(s.area(), Some(Ulid::from_u128(ENTRY_AREA)));
    assert_eq!(s.area_key(), s.area());
    assert_eq!(s.held().world().area(), Some(Ulid::from_u128(ENTRY_AREA)));
}

/// A2 (A-4): while campaign state is empty the authority hash is
/// `history_hash` of the held area, step by step.
#[test]
fn hash_is_history_hash_while_state_is_empty() {
    let mut host = r_host();
    let mut mirror = r_world();
    assert_eq!(host.authority_hash(), history_hash(&mirror));

    host.tick().expect("ticks");
    mirror.tick().expect("mirror ticks");
    mirror
        .acknowledge(mirror.last_sequence())
        .expect("mirror acknowledges");
    assert_eq!(host.authority_hash(), history_hash(&mirror));
    assert_eq!(host.authority_hash(), history_hash(host.held()));

    let before = host.held().last_sequence();
    host.enter_operation(OperationAuthority::Server, &rest(eid(3), 710))
        .expect("rest.take is accepted");
    mirror
        .apply_operation(&OperationRegistry::builtins(), &rest(eid(3), 710))
        .expect("the mirror applies it");
    assert_eq!(host.authority_hash(), history_hash(&mirror));
    assert_eq!(host.authority_hash(), history_hash(host.held()));

    host.complete_host_op(HostOp::Action, before)
        .expect("the tail completes");
    mirror
        .acknowledge(mirror.last_sequence())
        .expect("mirror acknowledges");
    assert_eq!(host.authority_hash(), history_hash(&mirror));
    assert_eq!(host.authority_hash(), history_hash(host.held()));

    let mut s = s_host();
    s.tick().expect("ticks");
    assert_eq!(s.authority_hash(), history_hash(s.held()));
}

/// `text` with the value of `"incarnation":<n>` replaced by `0`.
fn without_incarnation(bytes: &[u8]) -> String {
    let text = String::from_utf8(bytes.to_vec()).expect("a checkpoint is UTF-8");
    let key = "\"incarnation\":";
    let start = text
        .find(key)
        .expect("the checkpoint names its incarnation")
        + key.len();
    let digits = text[start..].bytes().take_while(u8::is_ascii_digit).count();
    format!("{}0{}", &text[..start], &text[start + digits..])
}

/// A3 (A-5): a restored host holds the saved area in a one-area campaign and
/// saves the same bytes apart from the incarnation.
#[test]
fn restore_holds_the_saved_area() {
    let mut host = r_host();
    host.tick().expect("ticks");
    let before = host.held().last_sequence();
    host.enter_operation(OperationAuthority::Server, &rest(eid(3), 710))
        .expect("rest.take is accepted");
    host.complete_host_op(HostOp::Action, before)
        .expect("the tail completes");

    let saved = host.save_checkpoint().expect("saves");
    let loaded = load_checkpoint(&saved, 2, 0).expect("loads");
    assert_eq!(loaded.campaign, host.campaign);
    assert_eq!(loaded.campaign.areas().count(), 1);
    assert_eq!(loaded.paused(), Some(PauseReason::Restore));
    let resaved = loaded.save_checkpoint().expect("saves again");
    assert_eq!(without_incarnation(&saved), without_incarnation(&resaved));
}

/// The production texts A4 scans, comment lines removed.
fn production_texts() -> Vec<(&'static str, String)> {
    let files: [(&str, &str); 25] = [
        ("host.rs", include_str!("../../host.rs")),
        ("host/accept.rs", include_str!("../accept.rs")),
        ("host/admission.rs", include_str!("../admission.rs")),
        ("host/ai.rs", include_str!("../ai.rs")),
        ("host/approach.rs", include_str!("../approach.rs")),
        ("host/bindings.rs", include_str!("../bindings.rs")),
        ("host/bootstrap.rs", include_str!("../bootstrap.rs")),
        ("host/delivery.rs", include_str!("../delivery.rs")),
        ("host/frames.rs", include_str!("../frames.rs")),
        ("host/grants.rs", include_str!("../grants.rs")),
        ("host/lane1.rs", include_str!("../lane1.rs")),
        ("host/movement.rs", include_str!("../movement.rs")),
        ("host/operation.rs", include_str!("../operation.rs")),
        ("host/ops.rs", include_str!("../ops.rs")),
        ("host/pacing.rs", include_str!("../pacing.rs")),
        ("host/pages.rs", include_str!("../pages.rs")),
        ("host/peer_view.rs", include_str!("../peer_view.rs")),
        ("host/read.rs", include_str!("../read.rs")),
        ("host/receipts.rs", include_str!("../receipts.rs")),
        ("host/reconnect.rs", include_str!("../reconnect.rs")),
        ("host/records.rs", include_str!("../records.rs")),
        ("host/replication.rs", include_str!("../replication.rs")),
        ("host/resolve.rs", include_str!("../resolve.rs")),
        ("host/transfer.rs", include_str!("../transfer.rs")),
        ("checkpoint.rs", include_str!("../../checkpoint.rs")),
    ];
    files
        .iter()
        .map(|(name, text)| {
            let kept: Vec<&str> = text
                .lines()
                .filter(|line| !line.trim_start().starts_with("//"))
                .collect();
            (*name, kept.join("\n"))
        })
        .collect()
}

/// A4 (A-1, A-3): the struct holds a `Campaign` and no `HistoryWorld`, and no
/// production text reads the old field or accessor.
#[test]
fn no_production_file_names_the_old_field() {
    let texts = production_texts();
    let host_rs = &texts[0].1;
    let start = host_rs
        .find("pub struct Host {")
        .expect("the struct is in host.rs");
    let body: Vec<&str> = host_rs[start..]
        .lines()
        .take_while(|line| *line != "}")
        .collect();
    let body = body.join("\n");
    assert!(
        body.contains("campaign: crpg_sim::Campaign,"),
        "Host holds a Campaign"
    );
    assert!(!body.contains("HistoryWorld"), "Host holds no HistoryWorld");

    for (name, text) in &texts {
        let squeezed: String = text.chars().filter(|c| !c.is_whitespace()).collect();
        for needle in ["self.history", "host.history"] {
            let mut rest = squeezed.as_str();
            while let Some(at) = rest.find(needle) {
                let after = rest[at + needle.len()..].chars().next();
                assert!(
                    after.is_some_and(|c| c == '_' || c.is_alphanumeric()),
                    "{name} reads the old `{needle}`"
                );
                rest = &rest[at + needle.len()..];
            }
        }
    }
}

/// A6 (A-7): the operation-entry guard scans `host/bootstrap.rs` and
/// `serve.rs`, and its array says so.
#[test]
fn the_operation_entry_guard_scans_bootstrap_and_serve() {
    let guard = include_str!("g21_operation_entry.rs");
    let at = guard
        .find("fn no_production_file_calls_the_sim_directly")
        .expect("the guard exists");
    let array: Vec<&str> = guard[at..]
        .lines()
        .skip(1)
        .take_while(|line| !line.contains("];"))
        .collect();
    let array = array.join("\n");
    assert!(array.contains("(\"host/bootstrap.rs\""));
    assert!(array.contains("(\"serve.rs\""));
}
