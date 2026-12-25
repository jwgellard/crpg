//! T184c: operations through the campaign (ADR-0039 A1.3, A2.3, A2.4; AT26 and
//! AT10 for operations; tasks/T184.md C-2..C-7). One test per Behaviour item;
//! C-1 and C-8 are unit tests (`src/operation/tests.rs`, `src/campaign/tests.rs`).

use std::collections::BTreeMap;

use crpg_core::{EntityId, Ulid};
use crpg_data::{ActionSignature, ActionSignatureStore, DataValue};
use crpg_sim::{
    campaign_hash, history_hash, Applied, Campaign, CampaignApplied, CombatAction, CombatError,
    EntityMeta, HandlerBinding, HandlerRefusal, HistoryError, HistoryEvent, HistoryWorld,
    Operation, OperationContext, OperationHandler, OperationRefusal, OperationRegistry, Store,
    StoreSet, TargetRule, World, MAX_HISTORY_EVENTS, MAX_OPERATION_UNITS,
};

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
    serde_json::to_vec(value).unwrap()
}

/// `snap(&campaign)`: the campaign's bytes and hash.
fn snap(campaign: &Campaign) -> (Vec<u8>, [u8; 32]) {
    (bytes(campaign), campaign_hash(campaign))
}

/// `QV`: the quest and campaign-variable stores.
fn qv() -> StoreSet {
    StoreSet::EMPTY
        .with(Store::Quests)
        .with(Store::CampaignVariables)
}

/// `CV`: the campaign-variable store.
fn cv() -> StoreSet {
    StoreSet::EMPTY.with(Store::CampaignVariables)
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

type Run = fn(&mut OperationContext<'_>, &Operation) -> Result<(), HandlerRefusal>;

/// `handler(changes, run)`: a target-forbidding handler with an accepting precondition.
fn handler(changes: StoreSet, run: Run) -> OperationHandler {
    OperationHandler {
        target: TargetRule::Forbidden,
        changes,
        precondition: ok_pre,
        run,
    }
}

/// `reg(&[(id, handler)])`: a registry holding parameterless operations.
fn reg(handlers: &[(&str, OperationHandler)]) -> OperationRegistry {
    OperationRegistry::new(
        u(900),
        handlers.iter().map(|(id, _)| sig(id)).collect(),
        handlers
            .iter()
            .map(|(id, handler)| HandlerBinding {
                id: (*id).into(),
                handler: *handler,
            })
            .collect(),
    )
    .expect("the registry builds")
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

/// Fixture `one()`: a campaign holding `H(7, a)` with `x` spawned in it.
fn one() -> (Campaign, EntityId) {
    let mut campaign = Campaign::new(h(7, a()));
    let x = campaign
        .area_mut(Some(a()), |history| history.spawn(EntityMeta {}))
        .expect("a is held")
        .expect("the spawn fits");
    (campaign, x)
}

/// C2 `staged_state_commits_with_the_area` (C-2, C-5).
#[test]
fn staged_state_commits_with_the_area() {
    let (mut campaign, x) = one();
    let registry = reg(&[("test.both", handler(qv(), set_both))]);
    let operation = op("test.both", x, None);
    let before = campaign_hash(&campaign);
    assert_eq!(
        campaign.apply_operation(Some(a()), &registry, &operation),
        Ok(CampaignApplied::Area(Applied::Done))
    );
    assert_eq!(
        campaign.state().variable("test.flag"),
        Some(&DataValue::Bool(true))
    );
    let area = campaign.area(Some(a())).unwrap();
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
    assert_ne!(campaign_hash(&campaign), before);
}

/// C3 `at26_declared_change_refusals_leave_both_byte_identical` (C-2, C-6; AT26).
#[test]
fn at26_declared_change_refusals_leave_both_byte_identical() {
    let rows: [(StoreSet, Run, Store); 4] = [
        (
            StoreSet::EMPTY.with(Store::Quests),
            set_both,
            Store::CampaignVariables,
        ),
        (cv(), set_both, Store::Quests),
        (StoreSet::EMPTY, set_both, Store::Quests),
        (StoreSet::EMPTY, set_flag, Store::CampaignVariables),
    ];
    for (changes, run, store) in rows {
        let (mut campaign, x) = one();
        let registry = reg(&[("test.both", handler(changes, run))]);
        let before = snap(&campaign);
        let refusal = campaign
            .apply_operation(Some(a()), &registry, &op("test.both", x, None))
            .expect_err("an undeclared change is refused");
        assert_eq!(refusal, OperationRefusal::NotAllowedChange { store });
        assert_eq!(refusal.step(), 6);
        assert_eq!(refusal.to_string(), "NotAllowedChange at operation/6");
        assert_eq!(snap(&campaign), before, "{store:?}");
        assert_eq!(campaign.state().variable("test.flag"), None);
        assert_eq!(
            campaign
                .area(Some(a()))
                .unwrap()
                .world()
                .quest_state(u(800)),
            None
        );
    }
    // Control: the declaring handler commits (C2).
    let (mut campaign, x) = one();
    let registry = reg(&[("test.both", handler(qv(), set_both))]);
    assert!(campaign
        .apply_operation(Some(a()), &registry, &op("test.both", x, None))
        .is_ok());
}

fn run_then_refuse(ctx: &mut OperationContext<'_>, op: &Operation) -> Result<(), HandlerRefusal> {
    set_both(ctx, op)?;
    Err(HandlerRefusal::Rule("test.no"))
}

fn run_then_overspend(
    ctx: &mut OperationContext<'_>,
    op: &Operation,
) -> Result<(), HandlerRefusal> {
    set_flag(ctx, op)?;
    for _ in 0..MAX_OPERATION_UNITS {
        let _ = ctx.read(|_| ());
    }
    Ok(())
}

fn refuse_pre(_: &World, _: &Operation) -> Result<(), HandlerRefusal> {
    Err(HandlerRefusal::Rule("test.pre"))
}

/// C4 `at26_other_refusals_leave_both_byte_identical` (C-6).
#[test]
fn at26_other_refusals_leave_both_byte_identical() {
    let (mut campaign, x) = one();
    let before = snap(&campaign);

    let registry = reg(&[("test.run", handler(qv(), run_then_refuse))]);
    assert_eq!(
        campaign.apply_operation(Some(a()), &registry, &op("test.run", x, None)),
        Err(OperationRefusal::Run(HandlerRefusal::Rule("test.no")))
    );
    assert_eq!(snap(&campaign), before);
    assert_eq!(campaign.state().variable("test.flag"), None);

    let registry = reg(&[("test.budget", handler(qv(), run_then_overspend))]);
    assert_eq!(
        campaign.apply_operation(Some(a()), &registry, &op("test.budget", x, None)),
        Err(OperationRefusal::Budget)
    );
    assert_eq!(snap(&campaign), before);
    assert_eq!(campaign.state().variable("test.flag"), None);

    let refusing = OperationHandler {
        precondition: refuse_pre,
        ..handler(qv(), set_both)
    };
    let registry = reg(&[("test.pre", refusing)]);
    assert_eq!(
        campaign.apply_operation(Some(a()), &registry, &op("test.pre", x, None)),
        Err(OperationRefusal::Precondition(HandlerRefusal::Rule(
            "test.pre"
        )))
    );
    assert_eq!(snap(&campaign), before);
    assert_eq!(campaign.state().variable("test.flag"), None);

    // The commit refuses last: the journal is full.
    campaign
        .area_mut(Some(a()), |history| {
            while history.pending_len() < MAX_HISTORY_EVENTS {
                history.spawn(EntityMeta {}).expect("a spawn fits");
            }
        })
        .unwrap();
    let full = snap(&campaign);
    let registry = reg(&[("test.both", handler(qv(), set_both))]);
    let refusal = campaign
        .apply_operation(Some(a()), &registry, &op("test.both", x, None))
        .expect_err("a full journal refuses");
    assert_eq!(refusal, OperationRefusal::Commit(HistoryError::EventLimit));
    assert_eq!(refusal.step(), 7);
    assert_eq!(snap(&campaign), full);
    assert_eq!(campaign.state().variable("test.flag"), None);
    assert_eq!(
        campaign
            .area(Some(a()))
            .unwrap()
            .world()
            .quest_state(u(800)),
        None
    );
}

/// C5 `campaign_operations_match_the_bare_wrapper` (C-3, C-7; AT10).
#[test]
fn campaign_operations_match_the_bare_wrapper() {
    let mut history = h(7, a());
    let x = history.spawn(EntityMeta {}).unwrap();
    let mut bare = history.clone();
    let mut campaign = Campaign::new(history);
    let registry = reg(&[(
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
    assert_eq!(bytes(campaign.area(Some(a())).unwrap()), bytes(&bare));
    assert_eq!(campaign_hash(&campaign), history_hash(&bare));

    // A combat entry: the same refusal, at step 4, and the bytes stay equal.
    let end_turn = CombatAction::EndTurn { actor: x }.to_operation();
    let through_campaign = campaign
        .apply_operation(Some(a()), &registry, &end_turn)
        .expect_err("no encounter");
    let through_bare = bare
        .apply_operation(&registry, &end_turn)
        .expect_err("no encounter");
    assert_eq!(through_campaign, through_bare);
    assert_eq!(
        through_campaign,
        OperationRefusal::Precondition(HandlerRefusal::Combat(CombatError::NoEncounter))
    );
    assert_eq!(through_campaign.step(), 4);
    assert_eq!(bytes(campaign.area(Some(a())).unwrap()), bytes(&bare));
    assert_eq!(campaign_hash(&campaign), history_hash(&bare));
}

/// C6 `an_unheld_area_is_refused_at_step_4` (C-5).
#[test]
fn an_unheld_area_is_refused_at_step_4() {
    let (mut campaign, x) = one();
    let registry = reg(&[(
        "test.mark",
        handler(StoreSet::EMPTY.with(Store::Quests), set_quest),
    )]);
    let before = snap(&campaign);
    for area in [Some(b()), None] {
        let refusal = campaign
            .apply_operation(area, &registry, &op("test.mark", x, None))
            .expect_err("the area is not held");
        assert_eq!(
            refusal,
            OperationRefusal::Precondition(HandlerRefusal::Rule("campaign.unknown_area"))
        );
        assert_eq!(refusal.step(), 4);
        assert_eq!(snap(&campaign), before);
    }
    // Step 1 comes first.
    assert_eq!(
        campaign.apply_operation(Some(b()), &registry, &op("test.nope", x, None)),
        Err(OperationRefusal::UnknownOperation)
    );
    assert_eq!(snap(&campaign), before);
}

/// C7 `the_bare_wrapper_has_no_campaign` (C-4).
#[test]
fn the_bare_wrapper_has_no_campaign() {
    for registry in [
        reg(&[("test.flag", handler(cv(), set_flag))]),
        reg(&[("test.read", handler(StoreSet::EMPTY, read_flag))]),
    ] {
        let mut history = h(7, a());
        let x = history.spawn(EntityMeta {}).unwrap();
        let before = (bytes(&history), history_hash(&history));
        let id = if registry.admit(&op("test.flag", x, None)).is_ok() {
            "test.flag"
        } else {
            "test.read"
        };
        assert_eq!(
            history.apply_operation(&registry, &op(id, x, None)),
            Err(OperationRefusal::Run(HandlerRefusal::Rule(
                "campaign.absent"
            )))
        );
        assert_eq!((bytes(&history), history_hash(&history)), before);
    }
}
