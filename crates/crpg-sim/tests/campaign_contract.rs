//! T184b independent ("two keys") contract tests for the `Campaign`
//! container, its wire form and its hash (tasks/T184.md, T184b B-1 to B-8).

#[allow(dead_code)]
mod support;

#[allow(dead_code)]
#[path = "support/history_schedule.rs"]
mod history_schedule;

#[allow(dead_code)]
#[path = "support/history_v2_schedule.rs"]
mod history_v2_schedule;

#[path = "support/movement_schedule.rs"]
mod movement_schedule;

#[path = "support/history_v3_schedule.rs"]
mod history_v3_schedule;

use std::error::Error;

use crpg_core::Ulid;
use crpg_data::DataValue;
use crpg_sim::{
    campaign_hash, history_hash, Campaign, CampaignError, CampaignState, EntityMeta, HistoryWorld,
};

fn u(n: u128) -> Ulid {
    Ulid::from_u128(n)
}

fn h(seed: u64, area: Ulid) -> HistoryWorld {
    HistoryWorld::new_in_area(seed, area)
}

fn bare(seed: u64) -> HistoryWorld {
    HistoryWorld::new(seed)
}

fn bytes<T: serde::Serialize>(value: &T) -> Vec<u8> {
    serde_json::to_vec(value).expect("value serializes")
}

fn text<T: serde::Serialize>(value: &T) -> String {
    String::from_utf8(bytes(value)).expect("JSON is UTF-8")
}

fn flag_state() -> CampaignState {
    let mut state = CampaignState::new();
    state.set_variable("test.flag", DataValue::Bool(true));
    state
}

/// The finite-guard wrapper construction (tests/finite_guards.rs:104-110)
/// with `H(0, b)` instead of `HistoryWorld::new(0)` and position
/// `[1e40, 0.0, 0.0]`.
fn bad_wrapper() -> HistoryWorld {
    let mut history = h(0, u(42));
    history.spawn(EntityMeta {}).expect("spawn");
    let mut value = serde_json::to_value(&history).expect("serialize");
    value["world"]["transforms"] = serde_json::json!([
        [
            {"index": 0, "generation": 1},
            {"position": [1e40, 0.0, 0.0], "velocity": [0.0, 0.0, 0.0]}
        ]
    ]);
    serde_json::from_value(value).expect("loads")
}

/// B1 (B-1): construction, area lookup, ordering and empty state.
#[test]
fn one_area_campaign_contract() {
    let a = u(41);
    let b = u(42);
    let mut h7a = h(7, a);
    h7a.spawn(EntityMeta {}).expect("spawn");
    let campaign = Campaign::new(h7a.clone());
    assert_eq!(campaign.area(Some(a)), Some(&h7a));
    assert_eq!(campaign.area(None), None);
    assert_eq!(campaign.area(Some(b)), None);
    assert_eq!(campaign.areas().collect::<Vec<_>>(), vec![&h7a]);
    assert!(campaign.state().is_empty());

    let unbound = bare(5);
    let campaign = Campaign::new(unbound.clone());
    assert_eq!(campaign.area(None), Some(&unbound));
    assert_eq!(campaign.area(Some(a)), None);
    assert_eq!(campaign.areas().collect::<Vec<_>>(), vec![&unbound]);
}

/// B2 (B-2, B-3): `restore` and `insert_area` refuse, never normalize.
#[test]
fn restore_and_insert_refuse_never_normalize_contract() {
    let a = u(41);
    let b = u(42);
    assert_eq!(
        Campaign::restore(CampaignState::new(), vec![]),
        Err(CampaignError::NoArea)
    );

    let h7a = h(7, a);
    let h8b = h(8, b);
    let campaign = Campaign::restore(CampaignState::new(), vec![h7a.clone(), h8b.clone()])
        .expect("ascending areas restore");
    assert_eq!(campaign.areas().collect::<Vec<_>>(), vec![&h7a, &h8b]);

    assert_eq!(
        Campaign::restore(CampaignState::new(), vec![h8b.clone(), h7a.clone()]),
        Err(CampaignError::AreaOrder)
    );
    assert_eq!(
        Campaign::restore(CampaignState::new(), vec![h(7, a), h(9, a)]),
        Err(CampaignError::AreaOrder)
    );
    assert_eq!(
        Campaign::restore(CampaignState::new(), vec![h(7, a), bare(5)]),
        Err(CampaignError::AreaOrder)
    );
    let unbound = bare(5);
    let campaign = Campaign::restore(CampaignState::new(), vec![unbound.clone(), h7a.clone()])
        .expect("the unbound area is ordered first");
    assert_eq!(campaign.areas().collect::<Vec<_>>(), vec![&unbound, &h7a]);

    let mut campaign = Campaign::new(h(7, a));
    let before = bytes(&campaign);
    assert_eq!(
        campaign.insert_area(h(9, a)),
        Err(CampaignError::DuplicateArea { area: Some(a) })
    );
    assert_eq!(bytes(&campaign), before);
    assert_eq!(campaign.insert_area(h(8, b)), Ok(()));
    assert_eq!(campaign.insert_area(bare(5)), Ok(()));
    let keys: Vec<Option<Ulid>> = campaign.areas().map(|area| area.world().area()).collect();
    assert_eq!(keys, vec![None, Some(a), Some(b)]);
    assert_eq!(
        campaign.insert_area(bare(6)),
        Err(CampaignError::DuplicateArea { area: None })
    );
}

/// B3 (B-4): `area_mut` runs only on a held wrapper.
#[test]
fn area_mut_runs_on_the_held_wrapper_contract() {
    let a = u(41);
    let b = u(42);
    let mut campaign = Campaign::new(h(7, a));
    let spawned = campaign
        .area_mut(Some(a), |area| area.spawn(EntityMeta {}))
        .expect("the area is held");
    let id = spawned.expect("spawn succeeds");
    assert!(campaign
        .area(Some(a))
        .expect("the area is held")
        .world()
        .contains(id));
    assert!(campaign
        .area_mut(Some(b), |_| -> () { panic!("not run") })
        .is_none());
}

/// B3b (B-4): `area_mut` panics when the closure re-keys the wrapper.
#[test]
#[should_panic(expected = "area_mut must keep the wrapper's area")]
fn area_mut_refuses_a_rekey_contract() {
    let a = u(41);
    let b = u(42);
    let mut campaign = Campaign::new(h(7, a));
    let _ = campaign.area_mut(Some(a), |area| *area = h(7, b));
}

/// B4 (B-5; AT10): an empty-state one-area campaign hash is the area's
/// `history_hash`, including the three pinned golden schedules.
#[test]
fn at10_one_area_hash_is_history_hash_contract() {
    let a = u(41);
    let check = |world: &HistoryWorld| {
        assert_eq!(
            campaign_hash(&Campaign::new(world.clone())),
            history_hash(world)
        );
    };

    check(&bare(7));

    let mut ticked = h(7, a);
    ticked.spawn(EntityMeta {}).expect("spawn");
    ticked.spawn(EntityMeta {}).expect("spawn");
    ticked.tick().expect("tick");
    check(&ticked);

    let run = history_schedule::run_golden_schedule();
    check(&run.world);
    assert_eq!(
        campaign_hash(&Campaign::new(run.world.clone())),
        *run.hashes.last().expect("hashes")
    );

    let run = history_v2_schedule::run_golden_schedule();
    check(&run.world);
    assert_eq!(
        campaign_hash(&Campaign::new(run.world.clone())),
        *run.hashes.last().expect("hashes")
    );

    let run = history_v3_schedule::run_golden_schedule();
    check(&run.world);
    assert_eq!(
        campaign_hash(&Campaign::new(run.world.clone())),
        *run.hashes.last().expect("hashes")
    );
}

/// B5 (B-5): `campaign_hash` hashes exactly the framed state then each
/// wrapper ascending by key.
#[test]
fn campaign_hash_is_the_stream_contract() {
    let a = u(41);
    let b = u(42);
    let state = flag_state();
    let state_bytes = bytes(&state);
    let h7a = h(7, a);
    let h8b = h(8, b);
    let unbound = bare(5);
    let bytes_h7a = bytes(&h7a);
    let bytes_h8b = bytes(&h8b);
    let bytes_unbound = bytes(&unbound);

    let c0 = Campaign::new(h7a.clone());
    let c1 = Campaign::restore(state.clone(), vec![h7a.clone()]).expect("restores");
    let c2 =
        Campaign::restore(CampaignState::new(), vec![h7a.clone(), h8b.clone()]).expect("restores");
    let c3 = Campaign::restore(state.clone(), vec![h7a.clone(), h8b.clone()]).expect("restores");
    let c4 = Campaign::restore(CampaignState::new(), vec![unbound.clone(), h7a.clone()])
        .expect("restores");

    let oracle = |parts: &[&[u8]]| -> [u8; 32] { blake3::hash(&parts.concat()).into() };

    assert_eq!(
        campaign_hash(&c1),
        oracle(&[b"{\"state\":", &state_bytes, b"}", &bytes_h7a])
    );
    assert_eq!(campaign_hash(&c2), oracle(&[&bytes_h7a, &bytes_h8b]));
    assert_eq!(
        campaign_hash(&c3),
        oracle(&[b"{\"state\":", &state_bytes, b"}", &bytes_h7a, &bytes_h8b])
    );
    assert_eq!(campaign_hash(&c4), oracle(&[&bytes_unbound, &bytes_h7a]));

    let hashes = [
        campaign_hash(&c0),
        campaign_hash(&c1),
        campaign_hash(&c2),
        campaign_hash(&c3),
        campaign_hash(&c4),
    ];
    for (i, left) in hashes.iter().enumerate() {
        for right in &hashes[i + 1..] {
            assert_ne!(left, right, "distinct campaigns hash differently");
        }
    }

    let c0_again = Campaign::new(h7a.clone());
    let c1_again = Campaign::restore(state.clone(), vec![h7a.clone()]).expect("restores");
    let c2_again =
        Campaign::restore(CampaignState::new(), vec![h7a.clone(), h8b.clone()]).expect("restores");
    let c3_again = Campaign::restore(state, vec![h7a.clone(), h8b]).expect("restores");
    let c4_again = Campaign::restore(CampaignState::new(), vec![unbound, h7a]).expect("restores");
    assert_eq!(campaign_hash(&c0), campaign_hash(&c0_again));
    assert_eq!(campaign_hash(&c1), campaign_hash(&c1_again));
    assert_eq!(campaign_hash(&c2), campaign_hash(&c2_again));
    assert_eq!(campaign_hash(&c3), campaign_hash(&c3_again));
    assert_eq!(campaign_hash(&c4), campaign_hash(&c4_again));
}

/// B6a (B-5): a non-finite transform in a later area panics the hash.
#[test]
#[should_panic(expected = "only finite floats")]
fn campaign_hash_rejects_non_finite_in_a_later_area_contract() {
    let a = u(41);
    let mut campaign = Campaign::new(h(7, a));
    campaign.insert_area(bad_wrapper()).expect("inserts");
    let _ = campaign_hash(&campaign);
}

/// B6b (B-5): a non-finite transform in the first area panics the hash.
#[test]
#[should_panic(expected = "only finite floats")]
fn campaign_hash_rejects_non_finite_in_the_first_area_contract() {
    let far = u(43);
    let mut campaign = Campaign::new(bad_wrapper());
    campaign.insert_area(h(8, far)).expect("inserts");
    let _ = campaign_hash(&campaign);
}

/// B7 (B-6): the canonical wire shape and round trip.
#[test]
fn wire_shape_round_trips_contract() {
    let a = u(41);
    let b = u(42);
    let state = flag_state();
    let h7a = h(7, a);
    let h8b = h(8, b);
    let unbound = bare(5);

    let c0 = Campaign::new(h7a.clone());
    assert_eq!(text(&c0), format!("{{\"areas\":[{}]}}", text(&h7a)));

    let c1 = Campaign::restore(state.clone(), vec![h7a.clone()]).expect("restores");
    let c2 =
        Campaign::restore(CampaignState::new(), vec![h7a.clone(), h8b.clone()]).expect("restores");
    let c3 = Campaign::restore(state, vec![h7a.clone(), h8b.clone()]).expect("restores");
    let c4 = Campaign::restore(CampaignState::new(), vec![unbound, h7a.clone()]).expect("restores");

    assert_eq!(
        text(&c3),
        format!(
            "{{\"state\":{{\"variables\":{{\"test.flag\":{{\"type\":\"bool\",\"value\":true}}}}}},\"areas\":[{},{}]}}",
            text(&h7a),
            text(&h8b)
        )
    );
    assert_eq!(
        serde_json::to_string(&CampaignState::new()).expect("state serializes"),
        "{}"
    );

    for campaign in [&c0, &c1, &c2, &c3, &c4] {
        let decoded: Campaign = serde_json::from_slice(&bytes(campaign)).expect("campaign decodes");
        assert_eq!(&decoded, campaign);
    }
}

/// B8 (B-7): decode mistakes are refused, never normalized.
#[test]
fn decode_refuses_contract() {
    let a = u(41);
    let b = u(42);
    let h7a = h(7, a);
    let h8b = h(8, b);
    let c0 = Campaign::new(h7a.clone());

    let c0_text = text(&c0);
    let c0_with_x = format!("{},{}", &c0_text[..c0_text.len() - 1], r#""x":1}"#);
    let error = serde_json::from_str::<Campaign>(&c0_with_x).expect_err("extra key refuses");
    assert!(error.to_string().contains("unknown field"), "{error}");

    let error = serde_json::from_str::<CampaignState>(r#"{"variables":{},"x":1}"#)
        .expect_err("extra state key refuses");
    assert!(error.to_string().contains("unknown field"), "{error}");

    let unknown_state = format!(
        r#"{{"state":{{"variables":{{}},"x":1}},"areas":[{}]}}"#,
        text(&h7a)
    );
    let error =
        serde_json::from_str::<Campaign>(&unknown_state).expect_err("unknown state key refuses");
    assert!(error.to_string().contains("unknown field"), "{error}");

    let error = serde_json::from_str::<Campaign>("{}").expect_err("missing areas refuses");
    assert!(error.to_string().contains("missing field"), "{error}");

    let error =
        serde_json::from_str::<Campaign>(r#"{"areas":[]}"#).expect_err("empty areas refuses");
    assert!(error.to_string().contains("NoArea at campaign"), "{error}");

    let reversed = format!(r#"{{"areas":[{},{}]}}"#, text(&h8b), text(&h7a));
    let error = serde_json::from_str::<Campaign>(&reversed).expect_err("reverse refuses");
    assert!(
        error.to_string().contains("AreaOrder at campaign"),
        "{error}"
    );

    let duplicate = format!(r#"{{"areas":[{},{}]}}"#, text(&h7a), text(&h7a));
    let error = serde_json::from_str::<Campaign>(&duplicate).expect_err("duplicate refuses");
    assert!(
        error.to_string().contains("AreaOrder at campaign"),
        "{error}"
    );

    let value = serde_json::to_string(&DataValue::Bool(true)).expect("value serializes");
    let unordered = format!(r#"{{"variables":{{"test.b":{value},"test.a":{value}}}}}"#);
    let error =
        serde_json::from_str::<CampaignState>(&unordered).expect_err("unordered variables refuse");
    assert!(
        error
            .to_string()
            .contains("campaign variables must be strictly ascending by name"),
        "{error}"
    );

    let duplicate_var = format!(r#"{{"variables":{{"test.a":{value},"test.a":{value}}}}}"#);
    let error = serde_json::from_str::<CampaignState>(&duplicate_var)
        .expect_err("duplicate variables refuse");
    assert!(
        error
            .to_string()
            .contains("campaign variables must be strictly ascending by name"),
        "{error}"
    );

    let embedded = format!(r#"{{"state":{unordered},"areas":[{}]}}"#, text(&h7a));
    let error =
        serde_json::from_str::<Campaign>(&embedded).expect_err("unordered campaign state refuses");
    assert!(
        error
            .to_string()
            .contains("campaign variables must be strictly ascending by name"),
        "{error}"
    );

    let explicit_empty = format!(r#"{{"state":{{}},"areas":[{}]}}"#, text(&h7a));
    let decoded: Campaign =
        serde_json::from_str(&explicit_empty).expect("empty state object loads");
    assert_eq!(decoded, c0);
}

/// B9 (B-8): `CampaignError` display text and absent source.
#[test]
fn campaign_error_display_contract() {
    let a = u(41);
    assert_eq!(CampaignError::NoArea.to_string(), "NoArea at campaign");
    assert_eq!(
        CampaignError::AreaOrder.to_string(),
        "AreaOrder at campaign"
    );
    let duplicate = CampaignError::DuplicateArea { area: Some(a) };
    assert_eq!(duplicate.to_string(), "DuplicateArea at campaign");
    let unbound = CampaignError::DuplicateArea { area: None };
    assert_eq!(unbound.to_string(), "DuplicateArea at campaign");
    for error in [
        CampaignError::NoArea,
        CampaignError::AreaOrder,
        duplicate,
        unbound,
    ] {
        assert!(error.source().is_none(), "{error:?} has no source");
    }
}
