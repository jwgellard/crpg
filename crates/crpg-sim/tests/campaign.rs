//! T184b: the `Campaign` container, its wire form and its hash through the
//! public API (ADR-0039 A2.3-A2.5, tasks/T184.md B-1..B-8). One test per
//! Behaviour item; B4 (AT10) is `tests/campaign_at10.rs`.

use crpg_core::Ulid;
use crpg_data::DataValue;
use crpg_sim::{campaign_hash, Campaign, CampaignError, CampaignState, EntityMeta, HistoryWorld};

fn u(n: u128) -> Ulid {
    Ulid::from_u128(n)
}

fn a() -> Ulid {
    u(41)
}

fn b() -> Ulid {
    u(42)
}

fn far() -> Ulid {
    u(43)
}

/// `H(seed, area)`.
fn h(seed: u64, area: Ulid) -> HistoryWorld {
    HistoryWorld::new_in_area(seed, area)
}

/// `bare(seed)`.
fn bare(seed: u64) -> HistoryWorld {
    HistoryWorld::new(seed)
}

fn bytes<T: serde::Serialize>(value: &T) -> Vec<u8> {
    serde_json::to_vec(value).unwrap()
}

fn text<T: serde::Serialize>(value: &T) -> String {
    String::from_utf8(bytes(value)).unwrap()
}

/// `snap(&campaign)`.
fn snap(campaign: &Campaign) -> (Vec<u8>, [u8; 32]) {
    (bytes(campaign), campaign_hash(campaign))
}

/// `s1`: one variable, `test.flag = true`.
fn s1() -> CampaignState {
    let mut state = CampaignState::new();
    state.set_variable("test.flag", DataValue::Bool(true));
    state
}

/// `c0`..`c4` of B5.
fn five() -> [Campaign; 5] {
    [
        Campaign::new(h(7, a())),
        Campaign::restore(s1(), vec![h(7, a())]).unwrap(),
        Campaign::restore(CampaignState::new(), vec![h(7, a()), h(8, b())]).unwrap(),
        Campaign::restore(s1(), vec![h(7, a()), h(8, b())]).unwrap(),
        Campaign::restore(CampaignState::new(), vec![bare(5), h(7, a())]).unwrap(),
    ]
}

fn keys(campaign: &Campaign) -> Vec<Option<Ulid>> {
    campaign.areas().map(|area| area.world().area()).collect()
}

#[test]
fn one_area_campaign() {
    let mut held = h(7, a());
    held.spawn(EntityMeta {}).unwrap();
    let campaign = Campaign::new(held.clone());
    assert_eq!(campaign.area(Some(a())), Some(&held));
    assert_eq!(campaign.area(None), None);
    assert_eq!(campaign.area(Some(b())), None);
    assert_eq!(campaign.areas().collect::<Vec<_>>(), vec![&held]);
    assert!(campaign.state().is_empty());

    let unbound = bare(5);
    let campaign = Campaign::new(unbound.clone());
    assert_eq!(campaign.area(None), Some(&unbound));
    assert_eq!(keys(&campaign), vec![None]);
}

#[test]
fn restore_and_insert_refuse_never_normalize() {
    let new = CampaignState::new;
    assert_eq!(
        Campaign::restore(new(), vec![]).unwrap_err(),
        CampaignError::NoArea
    );
    let ok = Campaign::restore(new(), vec![h(7, a()), h(8, b())]).unwrap();
    assert_eq!(keys(&ok), vec![Some(a()), Some(b())]);
    assert_eq!(ok.area(Some(a())), Some(&h(7, a())));
    assert_eq!(ok.area(Some(b())), Some(&h(8, b())));
    for refused in [
        vec![h(8, b()), h(7, a())],
        vec![h(7, a()), h(9, a())],
        vec![h(7, a()), bare(5)],
    ] {
        assert_eq!(
            Campaign::restore(new(), refused).unwrap_err(),
            CampaignError::AreaOrder
        );
    }
    // NoArea is checked before AreaOrder, and the order check is over every
    // neighbouring pair, not the first one.
    assert_eq!(
        Campaign::restore(new(), vec![h(7, a()), h(8, b()), h(9, b())]).unwrap_err(),
        CampaignError::AreaOrder
    );
    let unbound_first = Campaign::restore(new(), vec![bare(5), h(7, a())]).unwrap();
    assert_eq!(keys(&unbound_first), vec![None, Some(a())]);
    // The state is held as given.
    let kept = Campaign::restore(s1(), vec![h(7, a())]).unwrap();
    assert_eq!(kept.state(), &s1());

    let mut campaign = Campaign::new(h(7, a()));
    let before = bytes(&campaign);
    assert_eq!(
        campaign.insert_area(h(9, a())),
        Err(CampaignError::DuplicateArea { area: Some(a()) })
    );
    assert_eq!(bytes(&campaign), before);
    assert_eq!(campaign.area(Some(a())), Some(&h(7, a())));
    assert_eq!(campaign.insert_area(h(8, b())), Ok(()));
    assert_eq!(campaign.insert_area(bare(5)), Ok(()));
    assert_eq!(keys(&campaign), vec![None, Some(a()), Some(b())]);
    assert_eq!(
        campaign.insert_area(bare(6)),
        Err(CampaignError::DuplicateArea { area: None })
    );
    assert_eq!(campaign.area(None), Some(&bare(5)));
}

#[test]
fn area_mut_runs_on_the_held_wrapper() {
    let mut campaign = Campaign::new(h(7, a()));
    let spawned = campaign
        .area_mut(Some(a()), |area| area.spawn(EntityMeta {}))
        .expect("held");
    let entity = spawned.expect("the spawn commits");
    assert!(campaign.area(Some(a())).unwrap().world().contains(entity));
    assert!(campaign
        .area_mut(Some(b()), |_| panic!("not run"))
        .is_none());
    assert!(campaign.area_mut(None, |_| panic!("not run")).is_none());
}

#[test]
#[should_panic(expected = "area_mut must keep the wrapper's area")]
fn area_mut_refuses_a_rekey() {
    let mut campaign = Campaign::new(h(7, a()));
    campaign.area_mut(Some(a()), |area| *area = h(7, b()));
}

#[test]
fn campaign_hash_is_the_stream() {
    let [c0, c1, c2, c3, c4] = five();
    let state_part = [
        b"{\"state\":".as_slice(),
        bytes(&s1()).as_slice(),
        b"}".as_slice(),
    ]
    .concat();
    let oracle = |parts: &[&[u8]]| -> [u8; 32] { blake3::hash(&parts.concat()).into() };
    let (ha, hb, hbare) = (bytes(&h(7, a())), bytes(&h(8, b())), bytes(&bare(5)));

    assert_eq!(campaign_hash(&c0), oracle(&[&ha]));
    assert_eq!(campaign_hash(&c1), oracle(&[&state_part, &ha]));
    assert_eq!(campaign_hash(&c2), oracle(&[&ha, &hb]));
    assert_eq!(campaign_hash(&c3), oracle(&[&state_part, &ha, &hb]));
    assert_eq!(campaign_hash(&c4), oracle(&[&hbare, &ha]));

    let hashes: Vec<[u8; 32]> = five().iter().map(campaign_hash).collect();
    for i in 0..hashes.len() {
        for j in i + 1..hashes.len() {
            assert_ne!(hashes[i], hashes[j], "c{i} and c{j} must differ");
        }
    }
    let again: Vec<[u8; 32]> = five().iter().map(campaign_hash).collect();
    assert_eq!(hashes, again);
}

/// `bad`: a wrapper in area `b` holding a transform of `1e40` (not finite as
/// an `f32`), built as `tests/finite_guards.rs` builds its wrapper.
fn bad() -> HistoryWorld {
    let mut history = h(0, b());
    let _ = history.spawn(EntityMeta {}).expect("spawn");
    let mut value = serde_json::to_value(&history).expect("serialize");
    value["world"]["transforms"] = serde_json::json!([[
        {"index": 0, "generation": 1},
        {"position": [1e40, 0.0, 0.0], "velocity": [0.0, 0.0, 0.0]}
    ]]);
    serde_json::from_value(value).expect("loads")
}

#[test]
#[should_panic(expected = "only finite floats")]
fn campaign_hash_rejects_non_finite_in_a_later_area() {
    let mut campaign = Campaign::new(h(7, a()));
    campaign.insert_area(bad()).unwrap();
    let _ = campaign_hash(&campaign);
}

#[test]
#[should_panic(expected = "only finite floats")]
fn campaign_hash_rejects_non_finite_in_the_first_area() {
    let mut campaign = Campaign::new(bad());
    campaign.insert_area(h(8, far())).unwrap();
    let _ = campaign_hash(&campaign);
}

#[test]
fn wire_shape_round_trips() {
    assert_eq!(
        bytes(&Campaign::new(h(7, a()))),
        format!("{{\"areas\":[{}]}}", text(&h(7, a()))).into_bytes()
    );
    let [_, _, _, c3, _] = five();
    assert_eq!(
        text(&c3),
        format!(
            "{{\"state\":{{\"variables\":{{\"test.flag\":{{\"type\":\"bool\",\"value\":true}}}}}},\"areas\":[{},{}]}}",
            text(&h(7, a())),
            text(&h(8, b()))
        )
    );
    assert_eq!(serde_json::to_string(&CampaignState::new()).unwrap(), "{}");
    // Variables are written ascending by name whatever the insertion order.
    let mut state = CampaignState::new();
    state.set_variable("test.b", DataValue::Integer(2));
    state.set_variable("test.a", DataValue::Integer(1));
    assert_eq!(
        serde_json::to_string(&state).unwrap(),
        "{\"variables\":{\"test.a\":{\"type\":\"integer\",\"value\":1},\
         \"test.b\":{\"type\":\"integer\",\"value\":2}}}"
    );
    let decoded: CampaignState = serde_json::from_str(&serde_json::to_string(&state).unwrap())
        .expect("a written state decodes");
    assert_eq!(decoded, state);

    for (i, campaign) in five().iter().enumerate() {
        let decoded: Campaign = serde_json::from_slice(&bytes(campaign)).expect("decodes");
        assert_eq!(&decoded, campaign, "c{i} round-trips");
        assert_eq!(snap(&decoded), snap(campaign));
    }
}

#[test]
fn decode_refuses() {
    let wa = text(&h(7, a()));
    let wb = text(&h(8, b()));
    let flag = "{\"type\":\"bool\",\"value\":true}";
    let refused = |json: &str| -> String {
        serde_json::from_str::<Campaign>(json)
            .expect_err("the document must be refused")
            .to_string()
    };

    assert!(refused(&format!("{{\"areas\":[{wa}],\"x\":1}}")).contains("unknown field"));
    assert!(refused(&format!(
        "{{\"state\":{{\"variables\":{{}},\"x\":1}},\"areas\":[{wa}]}}"
    ))
    .contains("unknown field"));
    assert!(refused("{}").contains("missing field"));
    assert!(refused("{\"areas\":[]}").contains("NoArea at campaign"));
    assert!(refused(&format!("{{\"areas\":[{wb},{wa}]}}")).contains("AreaOrder at campaign"));
    assert!(refused(&format!("{{\"areas\":[{wa},{wa}]}}")).contains("AreaOrder at campaign"));
    let order = "campaign variables must be strictly ascending by name";
    assert!(refused(&format!(
        "{{\"state\":{{\"variables\":{{\"test.b\":{flag},\"test.a\":{flag}}}}},\"areas\":[{wa}]}}"
    ))
    .contains(order));
    assert!(refused(&format!(
        "{{\"state\":{{\"variables\":{{\"test.a\":{flag},\"test.a\":{flag}}}}},\"areas\":[{wa}]}}"
    ))
    .contains(order));

    let decoded: Campaign =
        serde_json::from_str(&format!("{{\"state\":{{}},\"areas\":[{wa}]}}")).expect("accepted");
    assert_eq!(decoded, Campaign::new(h(7, a())));
    let decoded: Campaign = serde_json::from_str(&format!(
        "{{\"state\":{{\"variables\":{{\"test.a\":{flag},\"test.b\":{flag}}}}},\"areas\":[{wa}]}}"
    ))
    .expect("ascending variables decode");
    assert_eq!(decoded.state().variables().len(), 2);
}

#[test]
fn campaign_error_display() {
    use std::error::Error;
    for (error, shown) in [
        (CampaignError::NoArea, "NoArea at campaign"),
        (CampaignError::AreaOrder, "AreaOrder at campaign"),
        (
            CampaignError::DuplicateArea { area: Some(a()) },
            "DuplicateArea at campaign",
        ),
        (
            CampaignError::DuplicateArea { area: None },
            "DuplicateArea at campaign",
        ),
    ] {
        assert_eq!(error.to_string(), shown);
        assert!(error.source().is_none());
    }
}
