//! T184c independent ("two keys") contract tests for operations through the
//! campaign (tasks/T184.md, T184c C-2 to C-7 and tests C2–C7).

use std::collections::BTreeMap;

use crpg_core::{EntityId, Ulid};
use crpg_data::{ActionSignature, ActionSignatureStore, DataValue};
use crpg_sim::{
    campaign_hash, history_hash, Applied, Campaign, CampaignApplied, CombatAction, EntityMeta,
    HandlerBinding, HandlerRefusal, HistoryError, HistoryEvent, HistoryWorld, Operation,
    OperationContext, OperationHandler, OperationRefusal, OperationRegistry, Store, StoreSet,
    TargetRule, World, MAX_HISTORY_EVENTS, MAX_OPERATION_UNITS,
};

type PreconditionFn = for<'a, 'b> fn(&'a World, &'b Operation) -> Result<(), HandlerRefusal>;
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

fn ok_pre(_: &World, _: &Operation) -> Result<(), HandlerRefusal> {
    Ok(())
}

fn pre_no(_: &World, _: &Operation) -> Result<(), HandlerRefusal> {
    Err(HandlerRefusal::Rule("test.pre"))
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

fn handler_with_precondition(
    changes: StoreSet,
    precondition: PreconditionFn,
    run: RunFn,
) -> OperationHandler {
    OperationHandler {
        target: TargetRule::Forbidden,
        changes,
        precondition,
        run,
    }
}

/// `reg(&[(id, handler)])`: a registry holding the named parameterless
/// operations.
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

/// `QV`: quests and campaign variables.
fn qv() -> StoreSet {
    StoreSet::EMPTY
        .with(Store::Quests)
        .with(Store::CampaignVariables)
}

/// `CV`: campaign variables only.
fn cv() -> StoreSet {
    StoreSet::EMPTY.with(Store::CampaignVariables)
}

fn set_quest(ctx: &mut OperationContext<'_>, _: &Operation) -> Result<(), HandlerRefusal> {
    ctx.stage(|w| {
        w.set_quest_state(u(800), u(801));
    })?;
    Ok(())
}

fn set_flag(ctx: &mut OperationContext<'_>, _: &Operation) -> Result<(), HandlerRefusal> {
    ctx.stage_campaign(|s| {
        s.set_variable("test.flag", DataValue::Bool(true));
    })?;
    Ok(())
}

fn set_both(ctx: &mut OperationContext<'_>, operation: &Operation) -> Result<(), HandlerRefusal> {
    set_quest(ctx, operation)?;
    set_flag(ctx, operation)
}

fn read_flag(ctx: &mut OperationContext<'_>, _: &Operation) -> Result<(), HandlerRefusal> {
    if ctx.read_campaign(|s| s.variable("test.flag").is_some())? {
        Ok(())
    } else {
        Err(HandlerRefusal::Rule("test.unset"))
    }
}

fn set_both_then_rule(
    ctx: &mut OperationContext<'_>,
    operation: &Operation,
) -> Result<(), HandlerRefusal> {
    set_both(ctx, operation)?;
    Err(HandlerRefusal::Rule("test.no"))
}

fn set_flag_then_exhaust(
    ctx: &mut OperationContext<'_>,
    operation: &Operation,
) -> Result<(), HandlerRefusal> {
    set_flag(ctx, operation)?;
    for _ in 0..MAX_OPERATION_UNITS {
        let _ = ctx.read(|_| ());
    }
    Ok(())
}

/// The contract fixture `one()`: `c = Campaign::new(H(7, a))` and
/// `x = c.area_mut(Some(a), |h| h.spawn(EntityMeta {})).unwrap().unwrap()`.
fn one() -> (Campaign, EntityId) {
    let mut campaign = Campaign::new(h(7, a()));
    let x = campaign
        .area_mut(Some(a()), |area| area.spawn(EntityMeta {}))
        .expect("the area is held")
        .expect("the spawn commits");
    (campaign, x)
}

/// C2 (C-2, C-5): staged campaign state commits with the area.
#[test]
fn staged_state_commits_with_the_area_contract() {
    let (mut campaign, x) = one();
    let before_hash = campaign_hash(&campaign);
    let registry = reg(vec![("test.both", handler(qv(), set_both))]);
    let operation = op("test.both", x, None);

    assert_eq!(
        campaign.apply_operation(Some(a()), &registry, &operation),
        Ok(CampaignApplied::Area(Applied::Done))
    );
    assert_eq!(
        campaign.state().variable("test.flag"),
        Some(&DataValue::Bool(true))
    );
    let area = campaign.area(Some(a())).expect("the area is held");
    assert_eq!(area.world().quest_state(u(800)), Some(u(801)));
    let last = area
        .read_after(area.last_sequence() - 1, 1)
        .expect("the last envelope reads");
    assert_eq!(last.len(), 1);
    assert_eq!(
        last[0].payload,
        HistoryEvent::Operation {
            id: "test.both".into(),
            actor: x,
            target: None,
            call: oracle_call(sig("test.both"), &operation),
        }
    );
    assert_eq!(area.version(), 4);
    assert_ne!(campaign_hash(&campaign), before_hash);
}

/// C3 (C-2, C-6; AT26): declared-change refusals leave both byte-identical.
#[test]
fn at26_declared_change_refusals_leave_both_byte_identical_contract() {
    let cases: [(StoreSet, RunFn, &str, Store); 4] = [
        (
            StoreSet::EMPTY.with(Store::Quests),
            set_both,
            "test.both",
            Store::CampaignVariables,
        ),
        (cv(), set_both, "test.both", Store::Quests),
        (StoreSet::EMPTY, set_both, "test.both", Store::Quests),
        (
            StoreSet::EMPTY,
            set_flag,
            "test.flag",
            Store::CampaignVariables,
        ),
    ];

    for (changes, run, id, store) in cases {
        let (mut campaign, x) = one();
        let before = snap(&campaign);
        let registry = reg(vec![(id, handler(changes, run))]);
        let refusal = campaign
            .apply_operation(Some(a()), &registry, &op(id, x, None))
            .expect_err("the undeclared change must be refused");
        assert_eq!(refusal, OperationRefusal::NotAllowedChange { store });
        assert_eq!(refusal.step(), 6);
        assert_eq!(refusal.to_string(), "NotAllowedChange at operation/6");
        assert_eq!(snap(&campaign), before);
        assert_eq!(campaign.state().variable("test.flag"), None);
        assert_eq!(
            campaign
                .area(Some(a()))
                .expect("the area is held")
                .world()
                .quest_state(u(800)),
            None
        );
    }

    // Control: the fully declared change commits (C2).
    let (mut campaign, x) = one();
    let registry = reg(vec![("test.both", handler(qv(), set_both))]);
    assert_eq!(
        campaign.apply_operation(Some(a()), &registry, &op("test.both", x, None)),
        Ok(CampaignApplied::Area(Applied::Done))
    );
    assert_eq!(
        campaign.state().variable("test.flag"),
        Some(&DataValue::Bool(true))
    );
}

/// C4 (C-6): other refusals leave both byte-identical.
#[test]
fn at26_other_refusals_leave_both_byte_identical_contract() {
    // A run that stages both changes and then returns a rule refusal.
    let (mut campaign, x) = one();
    let before = snap(&campaign);
    let registry = reg(vec![("test.both", handler(qv(), set_both_then_rule))]);
    let refusal = campaign
        .apply_operation(Some(a()), &registry, &op("test.both", x, None))
        .expect_err("the run refusal must win");
    assert_eq!(
        refusal,
        OperationRefusal::Run(HandlerRefusal::Rule("test.no"))
    );
    assert_eq!(snap(&campaign), before);
    assert_eq!(campaign.state().variable("test.flag"), None);
    assert_eq!(
        campaign
            .area(Some(a()))
            .expect("the area is held")
            .world()
            .quest_state(u(800)),
        None
    );

    // A run that exhausts the unit budget and returns Ok.
    let (mut campaign, x) = one();
    let before = snap(&campaign);
    let registry = reg(vec![("test.both", handler(qv(), set_flag_then_exhaust))]);
    let refusal = campaign
        .apply_operation(Some(a()), &registry, &op("test.both", x, None))
        .expect_err("the exhausted budget must be refused");
    assert_eq!(refusal, OperationRefusal::Budget);
    assert_eq!(snap(&campaign), before);
    assert_eq!(campaign.state().variable("test.flag"), None);

    // A precondition refusal.
    let (mut campaign, x) = one();
    let before = snap(&campaign);
    let registry = reg(vec![(
        "test.both",
        handler_with_precondition(qv(), pre_no, set_both),
    )]);
    let refusal = campaign
        .apply_operation(Some(a()), &registry, &op("test.both", x, None))
        .expect_err("the precondition refusal must win");
    assert_eq!(
        refusal,
        OperationRefusal::Precondition(HandlerRefusal::Rule("test.pre"))
    );
    assert_eq!(snap(&campaign), before);
    assert_eq!(campaign.state().variable("test.flag"), None);

    // A commit refusal: the journal is full, so the Operation event overflows.
    let (mut campaign, x) = one();
    while campaign
        .area(Some(a()))
        .expect("the area is held")
        .pending_len()
        < MAX_HISTORY_EVENTS
    {
        campaign
            .area_mut(Some(a()), |area| area.spawn(EntityMeta {}))
            .expect("the area is held")
            .expect("the spawn commits");
    }
    assert_eq!(
        campaign
            .area(Some(a()))
            .expect("the area is held")
            .pending_len(),
        MAX_HISTORY_EVENTS
    );
    let before = snap(&campaign);
    let registry = reg(vec![("test.both", handler(qv(), set_both))]);
    let refusal = campaign
        .apply_operation(Some(a()), &registry, &op("test.both", x, None))
        .expect_err("the full journal must refuse the commit");
    assert_eq!(refusal, OperationRefusal::Commit(HistoryError::EventLimit));
    assert_eq!(refusal.step(), 7);
    assert_eq!(snap(&campaign), before);
    assert_eq!(campaign.state().variable("test.flag"), None);
    assert_eq!(
        campaign
            .area(Some(a()))
            .expect("the area is held")
            .world()
            .quest_state(u(800)),
        None
    );
}

/// C5 (C-3, C-7; AT10): campaign operations match the bare wrapper.
#[test]
fn campaign_operations_match_the_bare_wrapper_contract() {
    let mut history = h(7, a());
    let x = history.spawn(EntityMeta {}).expect("the actor spawns");
    let mut bare = history.clone();
    let mut campaign = Campaign::new(history);
    let registry = reg(vec![(
        "test.mark",
        handler(StoreSet::EMPTY.with(Store::Quests), set_quest),
    )]);
    let operation = op("test.mark", x, None);

    assert_eq!(
        campaign.apply_operation(Some(a()), &registry, &operation),
        Ok(CampaignApplied::Area(Applied::Done))
    );
    assert_eq!(
        bare.apply_operation(&registry, &operation),
        Ok(Applied::Done)
    );
    assert_eq!(
        bytes(campaign.area(Some(a())).expect("the area is held")),
        bytes(&bare)
    );
    assert_eq!(campaign_hash(&campaign), history_hash(&bare));

    let end_turn = CombatAction::EndTurn { actor: x }.to_operation();
    let campaign_before = bytes(campaign.area(Some(a())).expect("the area is held"));
    let bare_before = bytes(&bare);
    let campaign_refusal = campaign
        .apply_operation(Some(a()), &registry, &end_turn)
        .expect_err("EndTurn without an encounter is refused");
    let bare_refusal = bare
        .apply_operation(&registry, &end_turn)
        .expect_err("EndTurn without an encounter is refused");
    assert_eq!(campaign_refusal, bare_refusal);
    assert_eq!(campaign_refusal.step(), 4);
    assert_eq!(
        bytes(campaign.area(Some(a())).expect("the area is held")),
        campaign_before
    );
    assert_eq!(bytes(&bare), bare_before);
}

/// C6 (C-5): an unheld area is refused at step 4.
#[test]
fn an_unheld_area_is_refused_at_step_4_contract() {
    let (mut campaign, x) = one();
    let registry = reg(vec![(
        "test.mark",
        handler(StoreSet::EMPTY.with(Store::Quests), set_quest),
    )]);
    let before = snap(&campaign);

    for area in [Some(b()), None] {
        let refusal = campaign
            .apply_operation(area, &registry, &op("test.mark", x, None))
            .expect_err("an unheld area must be refused");
        assert_eq!(
            refusal,
            OperationRefusal::Precondition(HandlerRefusal::Rule("campaign.unknown_area"))
        );
        assert_eq!(refusal.step(), 4);
        assert_eq!(snap(&campaign), before);
    }

    let refusal = campaign
        .apply_operation(Some(b()), &registry, &op("test.nope", x, None))
        .expect_err("an unknown operation must be refused");
    assert_eq!(refusal, OperationRefusal::UnknownOperation);
    assert_eq!(refusal.step(), 1);
    assert_eq!(snap(&campaign), before);
}

/// C7 (C-4): the bare wrapper has no campaign.
#[test]
fn the_bare_wrapper_has_no_campaign_contract() {
    let mut history = h(7, a());
    let x = history.spawn(EntityMeta {}).expect("the actor spawns");
    let before_bytes = bytes(&history);
    let before_hash = history_hash(&history);

    let flag_registry = reg(vec![("test.flag", handler(cv(), set_flag))]);
    let refusal = history
        .apply_operation(&flag_registry, &op("test.flag", x, None))
        .expect_err("the bare wrapper has no campaign");
    assert_eq!(
        refusal,
        OperationRefusal::Run(HandlerRefusal::Rule("campaign.absent"))
    );
    assert_eq!(bytes(&history), before_bytes);
    assert_eq!(history_hash(&history), before_hash);

    let read_registry = reg(vec![("test.read", handler(StoreSet::EMPTY, read_flag))]);
    let refusal = history
        .apply_operation(&read_registry, &op("test.read", x, None))
        .expect_err("the bare wrapper has no campaign");
    assert_eq!(
        refusal,
        OperationRefusal::Run(HandlerRefusal::Rule("campaign.absent"))
    );
    assert_eq!(bytes(&history), before_bytes);
    assert_eq!(history_hash(&history), before_hash);
}
