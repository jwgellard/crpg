//! T184d independent ("two keys") contract tests for the `area.travel`
//! built-in (tasks/T184.md T184d D-2 to D-7 and tests D2-D7).

use std::collections::BTreeMap;

use crpg_core::{EntityId, Ulid};
use crpg_data::{ActionParameter, ActionSignature, ActionSignatureStore, DataValue, ValueType};
use crpg_sim::{
    campaign_hash, history_hash, transfer_history_entity, Applied, Campaign, CampaignApplied,
    CampaignState, EntityMeta, HandlerBinding, HandlerRefusal, HistoryError, HistoryEvent,
    HistoryWorld, OpenDialogue, Operation, OperationContext, OperationHandler, OperationRefusal,
    OperationRegistry, RegistryError, Store, StoreSet, TargetRule, World, AREA_TRAVEL,
    MAX_HISTORY_EVENTS,
};

type RunFn =
    for<'a, 'b, 'w> fn(&'a mut OperationContext<'w>, &'b Operation) -> Result<(), HandlerRefusal>;

fn u(n: u128) -> Ulid {
    Ulid::from_u128(n)
}

fn a() -> Ulid {
    u(41)
}

fn b() -> Ulid {
    u(42)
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
    serde_json::to_vec(value).expect("value serializes")
}

/// `snap(&campaign)`.
fn snap(campaign: &Campaign) -> (Vec<u8>, [u8; 32]) {
    (bytes(campaign), campaign_hash(campaign))
}

fn sig(id: &str) -> ActionSignature {
    ActionSignature {
        action_id: id.into(),
        parameters: vec![],
    }
}

fn travel_sig() -> ActionSignature {
    ActionSignature {
        action_id: AREA_TRAVEL.into(),
        parameters: vec![ActionParameter {
            name: "to".into(),
            value_type: ValueType::ObjectRef,
            required: true,
        }],
    }
}

fn ok_pre(_: &World, _: &Operation) -> Result<(), HandlerRefusal> {
    Ok(())
}

fn ok_run(_: &mut OperationContext<'_>, _: &Operation) -> Result<(), HandlerRefusal> {
    Ok(())
}

/// `handler(changes, run)`: a target-forbidding handler with an accepting
/// precondition.
fn handler(changes: StoreSet, run: RunFn) -> OperationHandler {
    OperationHandler {
        target: TargetRule::Forbidden,
        changes,
        precondition: ok_pre,
        run,
    }
}

fn bind(id: &str) -> HandlerBinding {
    HandlerBinding {
        id: id.into(),
        handler: handler(StoreSet::EMPTY, ok_run),
    }
}

/// `reg(&[(id, handler)])`: a registry holding the named parameterless
/// operations (the built-ins come with every registry).
fn reg(entries: Vec<(&str, OperationHandler)>) -> OperationRegistry {
    let signatures = entries.iter().map(|(id, _)| sig(id)).collect();
    let handlers = entries
        .into_iter()
        .map(|(id, handler)| HandlerBinding {
            id: id.into(),
            handler,
        })
        .collect();
    OperationRegistry::new(u(900), signatures, handlers).expect("the registry builds")
}

fn op(id: &str, actor: EntityId, target: Option<EntityId>) -> Operation {
    Operation {
        id: id.into(),
        actor,
        target,
        args: BTreeMap::new(),
    }
}

fn travel(actor: EntityId, to: Ulid) -> Operation {
    Operation {
        id: AREA_TRAVEL.into(),
        actor,
        target: None,
        args: BTreeMap::from([("to".into(), DataValue::ObjectRef(to))]),
    }
}

/// An independent encoding of the call by `crpg-data`.
fn oracle_call(signature: ActionSignature, operation: &Operation) -> String {
    let store = ActionSignatureStore::new(u(0), vec![signature]).expect("the oracle store builds");
    String::from_utf8(
        store
            .write_call(store.identity(), &operation.call())
            .expect("the oracle call writes"),
    )
    .expect("a call is UTF-8")
}

/// `CV`: campaign variables only.
fn cv() -> StoreSet {
    StoreSet::EMPTY.with(Store::CampaignVariables)
}

fn set_flag(ctx: &mut OperationContext<'_>, _: &Operation) -> Result<(), HandlerRefusal> {
    ctx.stage_campaign(|s| {
        s.set_variable("test.flag", DataValue::Bool(true));
    })?;
    Ok(())
}

fn read_flag(ctx: &mut OperationContext<'_>, _: &Operation) -> Result<(), HandlerRefusal> {
    if ctx.read_campaign(|s| s.variable("test.flag").is_some())? {
        Ok(())
    } else {
        Err(HandlerRefusal::Rule("test.unset"))
    }
}

/// The contract fixture `r`: the two test handlers.
fn r() -> OperationRegistry {
    reg(vec![
        ("test.flag", handler(cv(), set_flag)),
        ("test.read", handler(StoreSet::EMPTY, read_flag)),
    ])
}

/// The contract fixture `two()`: `c = restore(new(), vec![H(7, a), H(8, b)])`;
/// in `a` spawn `x` then `w`; in `b` spawn one entity.
fn two() -> (Campaign, EntityId, EntityId) {
    let mut campaign = Campaign::restore(CampaignState::new(), vec![h(7, a()), h(8, b())])
        .expect("the two areas restore");
    let x = campaign
        .area_mut(Some(a()), |area| area.spawn(EntityMeta {}))
        .expect("a is held")
        .expect("x spawns");
    let w = campaign
        .area_mut(Some(a()), |area| area.spawn(EntityMeta {}))
        .expect("a is held")
        .expect("w spawns");
    campaign
        .area_mut(Some(b()), |area| area.spawn(EntityMeta {}))
        .expect("b is held")
        .expect("the b entity spawns");
    (campaign, x, w)
}

/// D2 (D-4-D-6): travel is `transfer_history_entity` plus its `Operation`.
#[test]
fn travel_is_transfer_history_entity_plus_its_operation_contract() {
    let (mut campaign, x, w) = two();
    let registry = r();
    let operation = travel(x, b());
    let mut sa = campaign.area(Some(a())).expect("a is held").clone();
    let mut sb = campaign.area(Some(b())).expect("b is held").clone();
    let moved = transfer_history_entity(&mut sa, &mut sb, x).expect("the oracle transfer");
    let s0 = campaign.area(Some(a())).expect("a is held").last_sequence();
    let before_hash = campaign_hash(&campaign);

    assert_eq!(
        campaign.apply_operation(Some(a()), &registry, &operation),
        Ok(CampaignApplied::Travel(moved))
    );
    assert_eq!(campaign.area(Some(b())).expect("b is held"), &sb);
    let after_a = campaign.area(Some(a())).expect("a is held");
    assert_eq!(after_a.world(), sa.world());

    let tick = after_a.world().tick().get();
    let journal = after_a.read_after(s0, 256).expect("the journal reads");
    assert_eq!(journal.len(), 2);
    assert_eq!(
        journal[0].payload,
        HistoryEvent::Operation {
            id: AREA_TRAVEL.into(),
            actor: x,
            target: None,
            call: oracle_call(travel_sig(), &operation),
        }
    );
    assert_eq!(journal[1].payload, HistoryEvent::Despawned { entity: x });
    assert_eq!(journal[0].tick.get(), tick);
    assert_eq!(journal[1].tick.get(), tick);
    assert_eq!(journal[0].seq, s0 + 1);
    assert_eq!(journal[1].seq, s0 + 2);

    let oracle_journal = sa.read_after(s0, 256).expect("the oracle journal reads");
    assert_eq!(oracle_journal.len(), 1);
    assert_eq!(
        oracle_journal[0].payload,
        HistoryEvent::Despawned { entity: x }
    );

    assert_eq!(after_a.version(), 4);
    assert_eq!(
        campaign.area(Some(b())).expect("b is held").version(),
        sb.version()
    );
    assert!(campaign.state().is_empty());
    assert!(after_a.world().contains(w));
    assert_ne!(campaign_hash(&campaign), before_hash);
}

/// D3 (D-2, D-3): travel refusals keep every area byte-identical.
#[test]
fn travel_refusals_keep_every_area_byte_identical_contract() {
    let mut campaign = Campaign::restore(CampaignState::new(), vec![bare(5), h(7, a()), h(8, b())])
        .expect("the three areas restore");
    let v = campaign
        .area_mut(None, |area| area.spawn(EntityMeta {}))
        .expect("the unbound area is held")
        .expect("v spawns");
    let x = campaign
        .area_mut(Some(a()), |area| area.spawn(EntityMeta {}))
        .expect("a is held")
        .expect("x spawns");
    let z = campaign
        .area_mut(Some(a()), |area| area.spawn(EntityMeta {}))
        .expect("a is held")
        .expect("z spawns");
    campaign
        .area_mut(Some(a()), |area| {
            area.open_dialogue(
                z,
                OpenDialogue {
                    dialogue: u(12),
                    node: u(13),
                },
            )
        })
        .expect("a is held")
        .expect("the dialogue opens");
    let d = campaign
        .area_mut(Some(a()), |area| area.spawn(EntityMeta {}))
        .expect("a is held")
        .expect("d spawns");
    let despawned = campaign
        .area_mut(Some(a()), |area| area.despawn(d))
        .expect("a is held")
        .expect("d despawns");
    assert!(despawned);

    let registry = r();
    let far = u(43);
    let cases: [(Option<Ulid>, Operation, &'static str); 6] = [
        (Some(far), travel(x, b()), "campaign.unknown_area"),
        (Some(a()), travel(x, far), "area.unknown_destination"),
        (Some(a()), travel(x, a()), "area.same_area"),
        (None, travel(v, a()), "area.unbound_source"),
        (Some(a()), travel(d, b()), "area.absent_entity"),
        (Some(a()), travel(z, b()), "area.script_state"),
    ];
    for (area, operation, rule) in cases {
        let before = snap(&campaign);
        let refusal = campaign
            .apply_operation(area, &registry, &operation)
            .expect_err("the travel refusal must win");
        assert_eq!(
            refusal,
            OperationRefusal::Precondition(HandlerRefusal::Rule(rule))
        );
        assert_eq!(refusal.step(), 4);
        assert_eq!(snap(&campaign), before);
    }

    // Steps 1-2 run before the campaign's own checks.
    let before = snap(&campaign);
    let mut with_target = travel(x, b());
    with_target.target = Some(x);
    let refusal = campaign
        .apply_operation(Some(far), &registry, &with_target)
        .expect_err("the target must be refused first");
    assert_eq!(refusal, OperationRefusal::Target);
    assert_eq!(snap(&campaign), before);
}

fn fill_area(campaign: &mut Campaign, area: Ulid, target: usize) {
    while campaign
        .area(Some(area))
        .expect("the area is held")
        .pending_len()
        < target
    {
        campaign
            .area_mut(Some(area), |history| history.spawn(EntityMeta {}))
            .expect("the area is held")
            .expect("the spawn commits");
    }
    assert_eq!(
        campaign
            .area(Some(area))
            .expect("the area is held")
            .pending_len(),
        target
    );
}

/// D4 (D-4): travel commit refusals publish neither wrapper.
#[test]
fn travel_commit_refusals_publish_neither_wrapper_contract() {
    for (filled, target) in [
        (a(), MAX_HISTORY_EVENTS),
        (a(), MAX_HISTORY_EVENTS - 1),
        (b(), MAX_HISTORY_EVENTS),
    ] {
        let (mut campaign, x, _w) = two();
        fill_area(&mut campaign, filled, target);
        let registry = r();
        let before = snap(&campaign);
        let refusal = campaign
            .apply_operation(Some(a()), &registry, &travel(x, b()))
            .expect_err("the journal refusal must win");
        assert_eq!(refusal, OperationRefusal::Commit(HistoryError::EventLimit));
        assert_eq!(refusal.step(), 7);
        assert_eq!(snap(&campaign), before);
    }
}

/// D5 (D-2): the bare wrapper refuses travel and commits nothing.
#[test]
fn the_bare_wrapper_refuses_travel_contract() {
    let mut history = h(7, a());
    let x = history.spawn(EntityMeta {}).expect("x spawns");
    let before_bytes = bytes(&history);
    let before_hash = history_hash(&history);
    let registry = OperationRegistry::builtins();

    let refusal = history
        .apply_operation(&registry, &travel(x, b()))
        .expect_err("the bare wrapper has no campaign");
    assert_eq!(
        refusal,
        OperationRefusal::Precondition(HandlerRefusal::Rule("area.no_campaign"))
    );
    assert_eq!(refusal.step(), 4);
    assert_eq!(bytes(&history), before_bytes);
    assert_eq!(history_hash(&history), before_hash);

    let mut with_target = travel(x, b());
    with_target.target = Some(x);
    let refusal = history
        .apply_operation(&registry, &with_target)
        .expect_err("the target must be refused first");
    assert_eq!(refusal, OperationRefusal::Target);
    assert_eq!(bytes(&history), before_bytes);
    assert_eq!(history_hash(&history), before_hash);
}

fn run_at9a(set: bool) -> (Campaign, EntityId, Vec<u8>, [u8; 32]) {
    let (mut campaign, x, _w) = two();
    let registry = r();
    if set {
        assert_eq!(
            campaign.apply_operation(Some(a()), &registry, &op("test.flag", x, None)),
            Ok(CampaignApplied::Area(Applied::Done))
        );
    }
    let y = match campaign.apply_operation(Some(a()), &registry, &travel(x, b())) {
        Ok(CampaignApplied::Travel(y)) => y,
        other => panic!("travel must succeed: {other:?}"),
    };
    let kept = bytes(campaign.area(Some(a())).expect("a is held"));
    for _ in 0..3 {
        assert_eq!(
            campaign.area_mut(Some(b()), |history| history.tick()),
            Some(Ok(()))
        );
        assert_eq!(bytes(campaign.area(Some(a())).expect("a is held")), kept);
    }
    let restored: Campaign =
        serde_json::from_slice(&bytes(&campaign)).expect("the campaign round-trips");
    assert_eq!(restored, campaign);
    let hash = campaign_hash(&restored);
    (restored, y, kept, hash)
}

/// D6 (D-7; AT9a variable half): a campaign variable survives travel,
/// unload and reload.
#[test]
fn at9a_variable_survives_travel_unload_and_reload_contract() {
    // The fixture is deterministic, so a probe two() yields the same x and w.
    let (_, x, w) = two();
    let (mut restored, y, kept, hash) = run_at9a(true);
    assert_eq!(
        restored.state().variable("test.flag"),
        Some(&DataValue::Bool(true))
    );
    let registry = r();
    assert_eq!(bytes(restored.area(Some(a())).expect("a is held")), kept);
    assert_eq!(
        restored.apply_operation(Some(b()), &registry, &op("test.read", y, None)),
        Ok(CampaignApplied::Area(Applied::Done))
    );
    assert_eq!(bytes(restored.area(Some(a())).expect("a is held")), kept);
    let area_a = restored.area(Some(a())).expect("a is held");
    assert!(area_a.world().contains(w));
    assert!(!area_a.world().contains(x));
    assert_eq!(
        restored.apply_operation(Some(a()), &registry, &op("test.read", w, None)),
        Ok(CampaignApplied::Area(Applied::Done))
    );

    let (_, _, _, second_hash) = run_at9a(true);
    assert_eq!(hash, second_hash);
    let (mut without, y_without, _, without_hash) = run_at9a(false);
    assert_ne!(hash, without_hash);
    let refusal = without
        .apply_operation(Some(b()), &registry, &op("test.read", y_without, None))
        .expect_err("the flag was never set");
    assert_eq!(
        refusal,
        OperationRefusal::Run(HandlerRefusal::Rule("test.unset"))
    );
}

/// D7 (D-1): the registry admits travel and refuses a game id in `area.`.
#[test]
fn the_registry_admits_travel_contract() {
    let registry = r();
    let mut world = World::new(0);
    let x = world.spawn(EntityMeta {});

    assert_eq!(registry.admit(&travel(x, b())), Ok(()));

    let mut with_target = travel(x, b());
    with_target.target = Some(x);
    assert_eq!(registry.admit(&with_target), Err(OperationRefusal::Target));

    let mut empty_args = travel(x, b());
    empty_args.args.clear();
    assert!(matches!(
        registry.admit(&empty_args),
        Err(OperationRefusal::Arguments(_))
    ));

    let bad_to = Operation {
        id: AREA_TRAVEL.into(),
        actor: x,
        target: None,
        args: BTreeMap::from([("to".into(), DataValue::Integer(1))]),
    };
    assert!(matches!(
        registry.admit(&bad_to),
        Err(OperationRefusal::Arguments(_))
    ));

    assert_eq!(
        OperationRegistry::new(u(900), vec![sig("area.custom")], vec![bind("area.custom")],)
            .expect_err("a game id in the engine namespace is refused"),
        RegistryError::EngineNamespace {
            id: "area.custom".into()
        }
    );
}
