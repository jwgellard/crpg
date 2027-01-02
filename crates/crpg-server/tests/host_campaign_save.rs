//! T200b contract tests: checkpoint version 3, the campaign section
//! (`tasks/T200.md` B5–B10). Public API only; every text is a version 1
//! checkpoint of the fixture turned into the form under test.

#![allow(dead_code)] // `support` is shared; each test crate uses a subset.

mod support;
use support::fixture;

use crpg_core::Ulid;
use crpg_game::Digest;
use crpg_server::checkpoint::{
    load_checkpoint, CheckpointError, CHECKPOINT_VERSION, CHECKPOINT_VERSION_CAMPAIGN,
    CHECKPOINT_VERSION_HOST_RECORDS,
};
use crpg_server::host::{Host, HostConfig, ProtocolSelection};
use crpg_server::save::{
    decode_host_save, encode_host_save, encode_host_save_digest, SaveIdentity,
};
use serde_json::{json, Value};

const CFG: HostConfig = HostConfig {
    protocol: ProtocolSelection::V2,
    incarnation: 1,
};

const FLAGS: &str = r#"{"variables":{"t200.flag":{"type":"bool","value":true}}}"#;

/// `t`: the checkpoint of `Host::from_history(fixture(), CFG, 0)`, version 1.
fn t() -> String {
    let host = Host::from_history(fixture(), CFG, 0).expect("wraps the fixture");
    String::from_utf8(host.save_checkpoint().expect("saves")).expect("UTF-8")
}

/// Inserts `piece` before the one `needle` (the last occurrence).
fn insert_before(text: &str, needle: &str, piece: &str) -> String {
    let at = text.rfind(needle).expect("the needle is in the text");
    format!("{}{piece}{}", &text[..at], &text[at..])
}

/// A version 1 text with `"version":<n>,` and the extra keys.
fn with_keys(text: &str, version: u32, campaign: Option<&str>, records: bool) -> String {
    let mut out = text.replacen("\"version\":1,", &format!("\"version\":{version},"), 1);
    if let Some(campaign) = campaign {
        out = insert_before(&out, "\"captured\":", &format!("\"campaign\":{campaign},"));
    }
    if records {
        out = insert_before(&out, "\"capture_acknowledged\":", "\"host_records\":[],");
    }
    out
}

/// T200's `v3(text, campaign)`.
fn v3(text: &str, campaign: &str) -> String {
    with_keys(text, 3, Some(campaign), true)
}

fn v2(text: &str) -> String {
    with_keys(text, 2, None, true)
}

fn load(text: &str) -> Result<Host, CheckpointError> {
    load_checkpoint(text.as_bytes(), 2, 0)
}

fn err(text: &str) -> CheckpointError {
    load(text).expect_err("the text is refused")
}

/// The text with the value of `"incarnation":<n>` replaced by `0`.
fn without_incarnation(text: &str) -> String {
    let key = "\"incarnation\":";
    let start = text.find(key).expect("names its incarnation") + key.len();
    let digits = text[start..].bytes().take_while(u8::is_ascii_digit).count();
    format!("{}0{}", &text[..start], &text[start + digits..])
}

fn saved(host: &Host) -> String {
    String::from_utf8(host.save_checkpoint().expect("saves")).expect("UTF-8")
}

fn identity() -> SaveIdentity {
    SaveIdentity {
        campaign_id: Ulid::from_u128(700),
        campaign_version: "1.0.0".to_owned(),
    }
}

/// B5 (B-5, AT10): with empty campaign state the save is today's bytes. The
/// existing pins (`host_records_contract`, `host_records`, `host_save`) run
/// unedited beside this one.
#[test]
fn empty_state_saves_todays_bytes() {
    let text = t();
    assert!(text.starts_with("{\"version\":1,"), "{text}");
    assert!(!text.contains("\"campaign\""), "{text}");
    assert_eq!(CHECKPOINT_VERSION, 1);
    assert_eq!(CHECKPOINT_VERSION_HOST_RECORDS, 2);
    assert_eq!(CHECKPOINT_VERSION_CAMPAIGN, 3);
    // An empty version 2 list loads and saves as version 1, as before.
    let loaded = load(&v2(&text)).expect("a version 2 text loads");
    assert_eq!(
        without_incarnation(&saved(&loaded)),
        without_incarnation(&text)
    );
}

/// B6 (B-6–B-8): a version 3 text loads and saves itself.
#[test]
fn a_version_three_text_loads_and_saves_itself() {
    let text = t();
    let three = v3(&text, FLAGS);
    let loaded = load(&three).expect("a version 3 text loads");
    assert_eq!(
        without_incarnation(&saved(&loaded)),
        without_incarnation(&three)
    );
    let plain = Host::from_history(fixture(), CFG, 0).expect("wraps the fixture");
    assert_ne!(loaded.authority_hash(), plain.authority_hash());
    assert!(saved(&loaded).starts_with("{\"version\":3,"));
}

/// B7 (B-6): the key rules of version 3 and the campaign section.
#[test]
fn version_three_key_rules() {
    let text = t();
    let three = v3(&text, FLAGS);
    let malformed = CheckpointError::Malformed;
    let invalid = CheckpointError::AuthorityInvalid;

    let campaign_key = format!("\"campaign\":{FLAGS},");
    assert_eq!(err(&three.replacen(&campaign_key, "", 1)), malformed);
    assert_eq!(
        err(&three.replacen("\"host_records\":[],", "", 1)),
        malformed
    );
    assert_eq!(err(&v3(&text, "{}")), malformed);
    assert_eq!(err(&with_keys(&text, 1, Some(FLAGS), false)), malformed);
    assert_eq!(err(&with_keys(&text, 2, Some(FLAGS), true)), malformed);
    assert_eq!(
        err(&insert_before(&three, "\"captured\":", &campaign_key)),
        malformed
    );

    let descending =
        r#"{"variables":{"b":{"type":"bool","value":true},"a":{"type":"bool","value":true}}}"#;
    assert_eq!(err(&v3(&text, "null")), invalid);
    assert_eq!(err(&v3(&text, r#"{"variables":{},"extra":1}"#)), invalid);
    assert_eq!(err(&v3(&text, descending)), invalid);
    assert_eq!(
        err(&v3(
            &text,
            r#"{"variables":{"t200.flag":{"type":"bool","value":7}}}"#
        )),
        invalid
    );
    assert_eq!(err(&with_keys(&text, 1, Some("null"), false)), invalid);
    assert_eq!(err(&with_keys(&text, 2, Some(descending), true)), invalid);
}

/// B8 (B-6): an unknown version wins over every other fault.
#[test]
fn unknown_versions_win_over_every_other_fault() {
    let text = t();
    let broken_records =
        v3(&text, FLAGS).replacen("\"host_records\":[]", "\"host_records\":[{\"bogus\":1}]", 1);
    let bad_campaign = v3(&text, r#"{"variables":{"x":{"type":"bool","value":7}}}"#);
    for version in [0u32, 4, u32::MAX] {
        for broken in [&broken_records, &bad_campaign] {
            let edited = broken.replacen("\"version\":3,", &format!("\"version\":{version},"), 1);
            assert_ne!(&edited, broken);
            assert_eq!(
                err(&edited),
                CheckpointError::UnsupportedVersion { version }
            );
        }
    }
}

/// B9 (B-7): the tick, journal and epoch checks hold in version 3.
#[test]
fn tick_and_journal_checks_hold_in_version_three() {
    let text = t();
    let three = v3(&text, FLAGS);

    let mut value: Value = serde_json::from_str(&three).expect("JSON");
    let tick = value["server_tick"].as_u64().expect("a tick");
    value["server_tick"] = json!(tick + 1);
    assert_eq!(
        err(&serde_json::to_string(&value).unwrap()),
        CheckpointError::Malformed
    );

    let mut pending = fixture();
    pending
        .spawn(crpg_sim::EntityMeta::default())
        .expect("journals a spawn");
    let mut value: Value = serde_json::from_str(&three).expect("JSON");
    value["history"] = serde_json::to_value(&pending).expect("serializes");
    assert_eq!(
        err(&serde_json::to_string(&value).unwrap()),
        CheckpointError::AuthorityInvalid
    );

    assert_eq!(
        load_checkpoint(three.as_bytes(), 1, 0).err(),
        Some(CheckpointError::EpochReused)
    );
}

/// B10 (B-9): both save headers carry a version 3 checkpoint.
#[test]
fn both_headers_carry_version_three() {
    let three = v3(&t(), FLAGS);
    let plain = encode_host_save(&identity(), three.as_bytes()).expect("encodes");
    let digest =
        encode_host_save_digest(&identity(), &Digest::from_bytes([3; 32]), three.as_bytes())
            .expect("encodes");
    for payload in [plain, digest] {
        let loaded = decode_host_save(&payload, &identity(), 2, 0)
            .expect("decodes")
            .host;
        assert_eq!(
            without_incarnation(&saved(&loaded)),
            without_incarnation(&three)
        );
    }
}
