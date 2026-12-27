//! T191a two keys: `StagedState::apply_operation` and the page union guard
//! (`tasks/T191a.md` Notation, "Shared interface", "Behaviour" and "Tests"),
//! written from the contract alone through the public API. One test per
//! contract row O1 to O11, named for its row with a `_contract` suffix. U1 and
//! U2 are crate-private unit rows and are not reachable from here.

#[allow(dead_code)]
mod support;

use std::collections::BTreeMap;

use crpg_core::{EntityId, Ulid};
use crpg_data::{
    ActionPoolTemplate, ActionSignature, ActionSignatureStore, DataValue, RefreshWire, RestId,
};
use crpg_sim::{
    campaign_hash, history_hash, Applied, Campaign, CampaignApplied, CampaignState, CombatAction,
    EncounterMode, EntityMeta, HandlerBinding, HandlerRefusal, HistoryError, HistoryEvent,
    HistoryWorld, Operation, OperationContext, OperationHandler, OperationRefusal,
    OperationRegistry, ScriptContinuation, StagedState, Store, StoreSet, TargetRule, Transform,
    World, AREA_TRAVEL,
};
use serde_json::{json, Value};
use support::creature::edit_record;
use support::Fixture;

/// `u(n)`.
fn u(n: u128) -> Ulid {
    Ulid::from_u128(n)
}

/// `a`.
fn a() -> Ulid {
    u(41)
}

/// `b`.
fn b() -> Ulid {
    u(42)
}

/// `q`.
fn q() -> Ulid {
    u(800)
}

/// `s1`.
fn s1() -> Ulid {
    u(801)
}

/// `k(n)`.
fn k(remaining: u64) -> ScriptContinuation {
    ScriptContinuation {
        graph: u(300),
        node: u(301),
        remaining,
    }
}

/// `H(s, x)`.
fn h(seed: u64, area: Ulid) -> HistoryWorld {
    HistoryWorld::new_in_area(seed, area)
}

/// `bytes(v)`.
fn bytes<T: serde::Serialize>(value: &T) -> Vec<u8> {
    serde_json::to_vec(value).unwrap()
}

/// `snap(&c)`.
fn snap(campaign: &Campaign) -> (Vec<u8>, [u8; 32]) {
    (bytes(campaign), campaign_hash(campaign))
}

/// `fixture()`: `(h, x, y)` with `x` a plain entity and `y` a holder.
fn fixture() -> (HistoryWorld, EntityId, EntityId) {
    let mut held = h(7, a());
    let x = held.spawn(EntityMeta {}).unwrap();
    let y = held.spawn_continuation(k(0)).unwrap();
    (held, x, y)
}

/// `restage(s, change)`: replaces a staged state through the public surface.
fn restage(s: &mut StagedState, change: impl FnOnce(&mut World, &mut CampaignState)) {
    let placeholder = StagedState::new(World::new(0), CampaignState::new());
    let (mut world, mut state) = std::mem::replace(s, placeholder).into_parts();
    change(&mut world, &mut state);
    *s = StagedState::new(world, state);
}

/// `plain(s)`: replaces the staged state with a plain one holding its world.
fn plain(s: &mut StagedState) {
    let world = s.world().clone();
    *s = StagedState::new(world, CampaignState::new());
}

/// The five store sets named by the contract.
const QS: StoreSet = StoreSet::EMPTY.with(Store::Quests);
const ES: StoreSet = StoreSet::EMPTY.with(Store::Entities);
const TS: StoreSet = StoreSet::EMPTY.with(Store::Transforms);
const RS: StoreSet = StoreSet::EMPTY.with(Store::Rng);
const CS: StoreSet = StoreSet::EMPTY.with(Store::CampaignVariables);

fn sig(id: &str) -> ActionSignature {
    ActionSignature {
        action_id: id.into(),
        parameters: vec![],
    }
}

fn ok_pre(_: &World, _: &Operation) -> Result<(), HandlerRefusal> {
    Ok(())
}

fn no_pre(_: &World, _: &Operation) -> Result<(), HandlerRefusal> {
    Err(HandlerRefusal::Rule("test.pre"))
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

/// `page(c, f)`.
fn page<R>(
    c: &mut Campaign,
    f: impl FnOnce(&mut StagedState) -> R,
) -> Option<Result<R, HistoryError>> {
    c.run_script(Some(a()), f)
}

/// `out(c, f)`: the page's result and the closure's value, whatever the page did.
fn out<T>(
    c: &mut Campaign,
    f: impl FnOnce(&mut StagedState) -> T,
) -> (Option<Result<(), HistoryError>>, T) {
    let mut got = None;
    let page = c.run_script(Some(a()), |s| got = Some(f(s)));
    (page, got.expect("the closure ran"))
}

fn mark(cx: &mut OperationContext<'_>, _: &Operation) -> Result<(), HandlerRefusal> {
    cx.stage(|w| {
        w.set_quest_state(q(), s1());
    })?;
    Ok(())
}

fn mint(cx: &mut OperationContext<'_>, _: &Operation) -> Result<(), HandlerRefusal> {
    cx.stage(|w| {
        w.spawn(EntityMeta {});
    })?;
    Ok(())
}

fn mint_drop(cx: &mut OperationContext<'_>, _: &Operation) -> Result<(), HandlerRefusal> {
    cx.stage(|w| {
        let e = w.spawn(EntityMeta {});
        w.despawn(e);
    })?;
    Ok(())
}

fn place(cx: &mut OperationContext<'_>, _: &Operation) -> Result<(), HandlerRefusal> {
    let e = cx.actor();
    cx.stage(|w| {
        w.transforms_mut().insert(e, Transform::default());
    })?;
    Ok(())
}

fn flag(cx: &mut OperationContext<'_>, _: &Operation) -> Result<(), HandlerRefusal> {
    cx.stage_campaign(|s| {
        s.set_variable("test.flag", DataValue::Bool(true));
    })?;
    Ok(())
}

fn roll(cx: &mut OperationContext<'_>, _: &Operation) -> Result<(), HandlerRefusal> {
    cx.stage(|w| {
        w.rng_mut().stream("check.roll").next_u64();
    })?;
    Ok(())
}

fn roll_fail(cx: &mut OperationContext<'_>, operation: &Operation) -> Result<(), HandlerRefusal> {
    roll(cx, operation)?;
    Err(HandlerRefusal::Rule("test.no"))
}

fn fail(cx: &mut OperationContext<'_>, operation: &Operation) -> Result<(), HandlerRefusal> {
    mark(cx, operation)?;
    Err(HandlerRefusal::Rule("test.no"))
}

fn spend(cx: &mut OperationContext<'_>, _: &Operation) -> Result<(), HandlerRefusal> {
    while cx.units_left() > 0 {
        let _ = cx.read(|_| ());
    }
    let _ = cx.read(|_| ());
    Ok(())
}

/// `rest_by(actor, id)`: `rest.take` by `actor` with the `rest` argument.
fn rest_by(actor: EntityId, id: u128) -> Operation {
    Operation {
        id: "rest.take".into(),
        actor,
        target: None,
        args: BTreeMap::from([("rest".to_owned(), DataValue::ObjectRef(u(id)))]),
    }
}

/// Fixture **R**: pools 105 (`OnRest` 700, max 4), 106 (`OnRest` 701, max 3)
/// and 107 (`OnTurnStart`, max 2).
fn fixture_r() -> Fixture {
    let mut f = Fixture::standard();
    f.ruleset.pools = vec![
        ActionPoolTemplate {
            id: u(105),
            max: 4,
            refresh: RefreshWire::OnRest(RestId(u(700))),
        },
        ActionPoolTemplate {
            id: u(106),
            max: 3,
            refresh: RefreshWire::OnRest(RestId(u(701))),
        },
        ActionPoolTemplate {
            id: u(107),
            max: 2,
            refresh: RefreshWire::OnTurnStart,
        },
    ];
    f
}

/// The wrapper holding `a`'s record, reloaded from JSON with `edit` applied
/// to the record.
fn reloaded(history: &HistoryWorld, a: EntityId, edit: impl FnOnce(&mut Value)) -> HistoryWorld {
    let mut value = serde_json::to_value(history).expect("the wrapper serializes");
    edit_record(&mut value["world"], a, edit);
    serde_json::from_value(value).expect("the edited wrapper loads")
}

/// **spent**: R's record `a` with the three pools at 0, 1, 0.
fn spent() -> (Fixture, HistoryWorld, EntityId) {
    let f = fixture_r();
    let mut h = HistoryWorld::new_in_area(7, f.area);
    let a = f
        .register_history(&mut h, f.placement_a)
        .expect("the record registers");
    let h = reloaded(&h, a, |record| {
        for (index, current) in [0, 1, 0].into_iter().enumerate() {
            record["pools"][index]["current"] = json!(current);
        }
    });
    (f, h, a)
}

fn mark_wide_reg() -> OperationRegistry {
    reg(&[
        ("test.mark", handler(QS, mark)),
        ("test.wide", handler(QS, mint)),
    ])
}

fn assert_refused_row(script: impl FnOnce(&mut StagedState, &OperationRegistry, EntityId)) {
    let r = mark_wide_reg();
    let (h, x, _) = fixture();
    let mut c = Campaign::new(h);
    let before = snap(&c);
    let result = page(&mut c, |s| script(s, &r, x));
    assert_eq!(result, Some(Err(HistoryError::NotScriptChange)));
    assert_eq!(snap(&c), before, "the campaign is unchanged");
}

/// O1 `a_plain_state_refuses_and_into_parts_loses_nothing` (O-1, O-2).
#[test]
fn a_plain_state_refuses_and_into_parts_loses_nothing_contract() {
    let (h, x, _) = fixture();
    let r = reg(&[("test.mark", handler(QS, mark))]);
    let o = op("test.mark", x, None);

    // (i)
    let mut s = StagedState::new(h.world().clone(), CampaignState::new());
    let refusal = s.apply_operation(&r, &o).unwrap_err();
    assert_eq!(
        refusal,
        OperationRefusal::Precondition(HandlerRefusal::Rule("campaign.no_batch"))
    );
    assert_eq!(refusal.step(), 4);
    assert_eq!(s, StagedState::new(h.world().clone(), CampaignState::new()));
    assert_eq!(s.into_parts(), (h.world().clone(), CampaignState::new()));

    // (ii)
    let mut c = Campaign::new(h.clone());
    let result = page(&mut c, |s| {
        s.apply_operation(&r, &o).unwrap();
        let (w, _) = s.clone().into_parts();
        w.quest_state(q())
    });
    assert_eq!(result, Some(Ok(Some(s1()))));
    let area = c.area(Some(a())).unwrap();
    let last = area.read_after(area.last_sequence() - 1, 1).unwrap();
    assert_eq!(last.len(), 1);
    assert_eq!(
        last[0].payload,
        HistoryEvent::Operation {
            id: "test.mark".into(),
            actor: x,
            target: None,
            call: oracle_call(sig("test.mark"), &o),
        }
    );
    assert_eq!(c.quest_state(q()), Ok(Some(s1())));

    // (iii)
    let result = page(&mut c, |s| {
        let t = s.clone();
        t == *s
    });
    assert_eq!(result, Some(Ok(true)));
}

/// O2 `the_registry_steps_come_first` (O-2).
#[test]
fn the_registry_steps_come_first_contract() {
    let (h, x, _) = fixture();
    let r = reg(&[("test.mark", handler(QS, mark))]);

    let bad_id = op("Bad id", x, None);
    let unknown = op("test.none", x, None);
    let bad_target = op("test.mark", x, Some(x));
    let cases = [
        (&bad_id, OperationRefusal::BadOperationId, 1),
        (&unknown, OperationRefusal::UnknownOperation, 1),
        (&bad_target, OperationRefusal::Target, 2),
    ];
    for (operation, expected, step) in cases {
        let mut s = StagedState::new(h.world().clone(), CampaignState::new());
        let plain_refusal = s.apply_operation(&r, operation).unwrap_err();
        assert_eq!(plain_refusal, expected);
        assert_eq!(plain_refusal.step(), step);
        let mut c = Campaign::new(h.clone());
        let before = snap(&c);
        let (p, v) = out(&mut c, |s| s.apply_operation(&r, operation));
        assert_eq!(v, Err(plain_refusal));
        assert_eq!(p, Some(Err(HistoryError::NotScriptChange)));
        assert_eq!(snap(&c), before);
    }

    let builtins = OperationRegistry::builtins();
    let travel = Operation {
        id: AREA_TRAVEL.into(),
        actor: x,
        target: None,
        args: BTreeMap::from([("to".to_owned(), DataValue::ObjectRef(b()))]),
    };
    let mut s = StagedState::new(h.world().clone(), CampaignState::new());
    let plain_refusal = s.apply_operation(&builtins, &travel).unwrap_err();
    assert_eq!(
        plain_refusal,
        OperationRefusal::Precondition(HandlerRefusal::Rule("campaign.no_batch"))
    );
    assert_eq!(plain_refusal.step(), 4);
    let mut c = Campaign::new(h.clone());
    let before = snap(&c);
    let (p, v) = out(&mut c, |s| s.apply_operation(&builtins, &travel));
    assert_eq!(
        v,
        Err(OperationRefusal::Precondition(HandlerRefusal::Rule(
            "area.no_campaign"
        )))
    );
    assert_eq!(v.as_ref().unwrap_err().step(), 4);
    assert_eq!(p, Some(Err(HistoryError::NotScriptChange)));
    assert_eq!(snap(&c), before);
}

/// O3 `staged_steps_equal_the_live_steps` (O-3).
#[test]
fn staged_steps_equal_the_live_steps_contract() {
    let (h, x, _) = fixture();
    let pre_handler = OperationHandler {
        target: TargetRule::Forbidden,
        changes: QS,
        precondition: no_pre,
        run: mark,
    };
    let r = reg(&[
        ("test.mark", handler(QS, mark)),
        ("test.pre", pre_handler),
        ("test.fail", handler(QS, fail)),
        ("test.wide", handler(QS, mint)),
        ("test.spend", handler(QS, spend)),
        ("test.flag", handler(CS, flag)),
    ]);
    type StepCase = (
        &'static str,
        Result<Applied, OperationRefusal>,
        Option<Result<(), HistoryError>>,
    );
    let cases: [StepCase; 6] = [
        ("test.mark", Ok(Applied::Done), Some(Ok(()))),
        (
            "test.pre",
            Err(OperationRefusal::Precondition(HandlerRefusal::Rule(
                "test.pre",
            ))),
            Some(Err(HistoryError::NotScriptChange)),
        ),
        (
            "test.fail",
            Err(OperationRefusal::Run(HandlerRefusal::Rule("test.no"))),
            Some(Err(HistoryError::NotScriptChange)),
        ),
        (
            "test.wide",
            Err(OperationRefusal::NotAllowedChange {
                store: Store::Entities,
            }),
            Some(Err(HistoryError::NotScriptChange)),
        ),
        (
            "test.spend",
            Err(OperationRefusal::Budget),
            Some(Err(HistoryError::NotScriptChange)),
        ),
        ("test.flag", Ok(Applied::Done), Some(Ok(()))),
    ];
    for (id, expected, expected_page) in cases {
        let mut c = Campaign::new(h.clone());
        let mut t = Campaign::new(h.clone());
        let operation = op(id, x, None);
        let (p, v) = out(&mut c, |s| s.apply_operation(&r, &operation));
        let live = t.apply_operation(Some(a()), &r, &operation);
        assert_eq!(v, expected, "{id}");
        assert_eq!(
            live,
            v.clone().map(CampaignApplied::Area),
            "{id}: staged equals live"
        );
        assert_eq!(p, expected_page, "{id}");
    }
}

/// O4 `a_page_whose_second_operation_is_refused_applies_neither` (O-4, AT5b).
#[test]
fn a_page_whose_second_operation_is_refused_applies_neither_contract() {
    let (h, x, _) = fixture();
    let r = reg(&[
        ("test.mark", handler(QS, mark)),
        ("test.wide", handler(QS, mint)),
        ("test.flag", handler(CS, flag)),
    ]);

    // (i)
    let mut c = Campaign::new(h.clone());
    let before = snap(&c);
    let (p, v) = out(&mut c, |s| {
        (
            s.apply_operation(&r, &op("test.mark", x, None)),
            s.apply_operation(&r, &op("test.wide", x, None)),
        )
    });
    assert_eq!(
        v,
        (
            Ok(Applied::Done),
            Err(OperationRefusal::NotAllowedChange {
                store: Store::Entities,
            }),
        )
    );
    assert_eq!(p, Some(Err(HistoryError::NotScriptChange)));
    assert_eq!(snap(&c), before);
    assert_eq!(c.quest_state(q()), Ok(None));

    // (ii)
    let mut c = Campaign::new(h.clone());
    let before = snap(&c);
    let (p, v) = out(&mut c, |s| {
        (
            s.apply_operation(&r, &op("test.mark", x, None)),
            s.apply_operation(&r, &op("test.wide", x, None)),
            s.apply_operation(&r, &op("test.flag", x, None)),
        )
    });
    assert_eq!(
        v,
        (
            Ok(Applied::Done),
            Err(OperationRefusal::NotAllowedChange {
                store: Store::Entities,
            }),
            Ok(Applied::Done),
        )
    );
    assert_eq!(p, Some(Err(HistoryError::NotScriptChange)));
    assert_eq!(snap(&c), before);
    assert!(c.state().variable("test.flag").is_none());

    // (iii)
    let mut c = Campaign::new(h.clone());
    let before = snap(&c);
    let (p, v) = out(&mut c, |s| {
        let before = s.clone();
        let r1 = s.apply_operation(&r, &op("test.wide", x, None));
        (r1, s.world() == before.world(), s.quest_state(q()))
    });
    assert_eq!(
        v,
        (
            Err(OperationRefusal::NotAllowedChange {
                store: Store::Entities,
            }),
            true,
            None,
        )
    );
    assert_eq!(p, Some(Err(HistoryError::NotScriptChange)));
    assert_eq!(snap(&c), before);

    // Control
    let mut c = Campaign::new(h.clone());
    assert_eq!(
        page(&mut c, |s| {
            s.apply_operation(&r, &op("test.mark", x, None))
        }),
        Some(Ok(Ok(Applied::Done)))
    );
}

fn assert_parity(
    h: HistoryWorld,
    registry: &OperationRegistry,
    operation: &Operation,
) -> (Campaign, Campaign, Applied, CampaignApplied) {
    let k = h.world().area();
    let mut c = Campaign::new(h.clone());
    let mut t = Campaign::new(h);
    let page = c.run_script(k, |s| s.apply_operation(registry, operation));
    let staged = match page {
        Some(Ok(Ok(applied))) => applied,
        other => panic!("the page call must commit: {other:?}"),
    };
    let live = t
        .apply_operation(k, registry, operation)
        .expect("the live call commits");
    assert_eq!(live, CampaignApplied::Area(staged.clone()));
    let area_c = c.area(k).expect("the campaign holds the area");
    let area_t = t.area(k).expect("the twin holds the area");
    assert_eq!(bytes(area_c), bytes(area_t), "area wrapper bytes");
    assert_eq!(campaign_hash(&c), campaign_hash(&t), "campaign hash");
    assert_eq!(history_hash(area_c), history_hash(area_t), "history hash");
    assert_eq!(
        area_c.last_sequence(),
        area_t.last_sequence(),
        "last_sequence"
    );
    assert_eq!(area_c.version(), area_t.version(), "version");
    assert_eq!(c.state(), t.state(), "campaign state");
    (c, t, staged, live)
}

/// O5 `a_page_operation_journals_as_the_live_one` (O-5, AT5, AT1).
#[test]
fn a_page_operation_journals_as_the_live_one_contract() {
    // (i)
    let (h, x, _) = fixture();
    let o = op("test.mark", x, None);
    let r = reg(&[("test.mark", handler(QS, mark))]);
    let key = h.world().area();
    let (c, _, _, _) = assert_parity(h, &r, &o);
    let area = c.area(key).unwrap();
    let last = area.read_after(area.last_sequence() - 1, 1).unwrap();
    assert_eq!(last.len(), 1);
    assert_eq!(
        last[0].payload,
        HistoryEvent::Operation {
            id: "test.mark".into(),
            actor: x,
            target: None,
            call: oracle_call(sig("test.mark"), &o),
        }
    );
    assert_eq!(area.version(), 4);

    // (ii)
    let (h, x, _) = fixture();
    let o = op("test.flag", x, None);
    let r = reg(&[("test.flag", handler(CS, flag))]);
    let (c, t, _, _) = assert_parity(h, &r, &o);
    assert_eq!(
        c.state().variable("test.flag"),
        Some(&DataValue::Bool(true))
    );
    assert_eq!(
        t.state().variable("test.flag"),
        Some(&DataValue::Bool(true))
    );

    // (iii)
    let (_, h, e) = spent();
    let registry = OperationRegistry::builtins();
    let o = rest_by(e, 700);
    assert_parity(h, &registry, &o);

    // (iv)
    let (h, _) = Fixture::standard()
        .start_history(1, EncounterMode::TurnBased)
        .unwrap();
    let actor = h.world().combat().and_then(|state| state.active).unwrap();
    let key = h.world().area();
    let seq = h.last_sequence();
    let registry = OperationRegistry::builtins();
    let o = CombatAction::EndTurn { actor }.to_operation();
    let (c, _, staged, live) = assert_parity(h, &registry, &o);
    match (&staged, &live) {
        (Applied::Combat(a), CampaignApplied::Area(Applied::Combat(b))) => assert_eq!(a, b),
        other => panic!("expected combat applied values, got {other:?}"),
    }
    let area = c.area(key).unwrap();
    for envelope in area.read_after(seq, 64).unwrap() {
        assert!(!matches!(envelope.payload, HistoryEvent::Operation { .. }));
    }
}

/// O6 `one_page_commits_once_in_execution_order` (O-6).
#[test]
fn one_page_commits_once_in_execution_order_contract() {
    let (h, x, _) = fixture();
    let mut c = Campaign::new(h);
    let seq = c.area(Some(a())).unwrap().last_sequence();
    let r = reg(&[
        ("test.mint", handler(ES, mint)),
        ("test.mark", handler(QS, mark)),
    ]);
    let result = page(&mut c, |s| {
        let h1 = s.spawn_continuation(k(1));
        s.apply_operation(&r, &op("test.mint", x, None)).unwrap();
        let h2 = s.spawn_continuation(k(2));
        s.apply_operation(&r, &op("test.mark", x, None)).unwrap();
        let h3 = s.spawn_continuation(k(3));
        (h1, h2, h3)
    });
    let (h1, h2, h3) = result.expect("the area is held").expect("the page commits");
    let area = c.area(Some(a())).unwrap();
    let envelopes = area.read_after(seq, 16).unwrap();
    assert_eq!(envelopes.len(), 6);
    assert_eq!(envelopes[0].payload, HistoryEvent::Spawned { entity: h1 });
    assert!(
        matches!(&envelopes[1].payload, HistoryEvent::Operation { id, .. } if id.as_str() == "test.mint")
    );
    let e = match &envelopes[2].payload {
        HistoryEvent::Spawned { entity } => *entity,
        other => panic!("expected the minted spawn, got {other:?}"),
    };
    assert_ne!(e, h1);
    assert_eq!(envelopes[3].payload, HistoryEvent::Spawned { entity: h2 });
    assert!(
        matches!(&envelopes[4].payload, HistoryEvent::Operation { id, .. } if id.as_str() == "test.mark")
    );
    assert_eq!(envelopes[5].payload, HistoryEvent::Spawned { entity: h3 });
    let sequences: Vec<u64> = envelopes.iter().map(|envelope| envelope.seq).collect();
    assert_eq!(
        sequences,
        vec![seq + 1, seq + 2, seq + 3, seq + 4, seq + 5, seq + 6]
    );
    let tick = envelopes[0].tick;
    assert!(envelopes.iter().all(|envelope| envelope.tick == tick));
    assert_eq!(tick, area.world().tick());
    assert_eq!(c.quest_state(q()), Ok(Some(s1())));

    assert_eq!(page(&mut c, |_| 5), Some(Ok(5)));
    let area = c.area(Some(a())).unwrap();
    assert_eq!(area.last_sequence(), seq + 6);
    assert_eq!(area.read_after(seq, 16).unwrap().len(), 6);
}

/// O7 `the_union_guard_admits_script_state_and_declared_stores_only` (O-7).
#[test]
fn the_union_guard_admits_script_state_and_declared_stores_only_contract() {
    // (i)
    let (h, x, _) = fixture();
    let mut c = Campaign::new(h);
    let r = reg(&[("test.place", handler(TS, place))]);
    let result = page(&mut c, |s| {
        s.apply_operation(&r, &op("test.place", x, None))
    });
    assert_eq!(result, Some(Ok(Ok(Applied::Done))));
    assert!(c.area(Some(a())).unwrap().world().transforms().contains(x));

    // (ii)
    let (h, x, _) = fixture();
    let r = reg(&[("test.mint_drop", handler(ES, mint_drop))]);
    let mut c = Campaign::new(h.clone());
    let mut twin = Campaign::new(h);
    let before = snap(&c);
    let (p, v) = out(&mut c, |s| {
        s.apply_operation(&r, &op("test.mint_drop", x, None))
    });
    assert_eq!(v, Ok(Applied::Done));
    assert_eq!(p, Some(Err(HistoryError::NotScriptChange)));
    assert_eq!(snap(&c), before);
    assert_eq!(
        twin.apply_operation(Some(a()), &r, &op("test.mint_drop", x, None)),
        Ok(CampaignApplied::Area(Applied::Done))
    );

    // (iii)
    let (h, x, _) = fixture();
    let r = reg(&[("test.mark", handler(QS, mark))]);
    let mut c = Campaign::new(h);
    let before = snap(&c);
    let result = page(&mut c, |s| {
        let held = s.spawn_continuation(k(1));
        s.apply_operation(&r, &op("test.mark", x, None)).unwrap();
        s.despawn(held)
    });
    assert_eq!(result, Some(Err(HistoryError::NotScriptChange)));
    assert_eq!(snap(&c), before);

    // (iv)
    let (h, _, _) = fixture();
    let mut c = Campaign::new(h);
    let (seq, version) = {
        let area = c.area(Some(a())).unwrap();
        (area.last_sequence(), area.version())
    };
    let result = page(&mut c, |s| s.set_quest_state(q(), s1()));
    assert_eq!(result, Some(Ok(None)));
    assert_eq!(c.quest_state(q()), Ok(Some(s1())));
    let area = c.area(Some(a())).unwrap();
    assert_eq!(area.last_sequence(), seq);
    assert_eq!(area.version(), version);
    assert!(area.read_after(seq, 16).unwrap().is_empty());

    // (v)
    let (h, x, _) = fixture();
    let before_ids = h.world().ids().count();
    let mut c = Campaign::new(h);
    let r = reg(&[
        ("test.mint", handler(ES, mint)),
        ("test.place", handler(TS, place)),
    ]);
    let result = page(&mut c, |s| {
        (
            s.apply_operation(&r, &op("test.mint", x, None)),
            s.apply_operation(&r, &op("test.place", x, None)),
        )
    });
    assert_eq!(result, Some(Ok((Ok(Applied::Done), Ok(Applied::Done)))));
    let area = c.area(Some(a())).unwrap();
    assert_eq!(area.world().ids().count(), before_ids + 1);
    assert!(area.world().transforms().contains(x));
}

/// O8 `a_refused_call_or_page_keeps_the_rng` (O-8).
#[test]
fn a_refused_call_or_page_keeps_the_rng_contract() {
    // (i)
    let (h, x, _) = fixture();
    let mut c = Campaign::new(h);
    let before = snap(&c);
    let r = reg(&[("test.roll", handler(RS, roll))]);
    let result = page(&mut c, |s| s.apply_operation(&r, &op("test.roll", x, None)));
    assert_eq!(result, Some(Ok(Ok(Applied::Done))));
    assert_ne!(snap(&c), before);

    // (ii)
    let (h, x, _) = fixture();
    let mut c = Campaign::new(h);
    let before = snap(&c);
    let r = reg(&[("test.roll_bare", handler(QS, roll))]);
    let (p, v) = out(&mut c, |s| {
        s.apply_operation(&r, &op("test.roll_bare", x, None))
    });
    assert_eq!(
        v,
        Err(OperationRefusal::NotAllowedChange { store: Store::Rng })
    );
    assert_eq!(p, Some(Err(HistoryError::NotScriptChange)));
    assert_eq!(snap(&c), before);

    // (iii)
    let (h, x, _) = fixture();
    let mut c = Campaign::new(h);
    let before = snap(&c);
    let r = reg(&[
        ("test.roll", handler(RS, roll)),
        ("test.wide", handler(QS, mint)),
    ]);
    let (p, v) = out(&mut c, |s| {
        (
            s.apply_operation(&r, &op("test.roll", x, None)),
            s.apply_operation(&r, &op("test.wide", x, None)),
        )
    });
    assert_eq!(
        v,
        (
            Ok(Applied::Done),
            Err(OperationRefusal::NotAllowedChange {
                store: Store::Entities,
            }),
        )
    );
    assert_eq!(p, Some(Err(HistoryError::NotScriptChange)));
    assert_eq!(snap(&c), before);

    // (iv)
    let (h, x, _) = fixture();
    let mut c = Campaign::new(h);
    let before = snap(&c);
    let r = reg(&[("test.roll_fail", handler(RS, roll_fail))]);
    let (p, v) = out(&mut c, |s| {
        let before = s.clone();
        let r1 = s.apply_operation(&r, &op("test.roll_fail", x, None));
        (r1, s.world() == before.world())
    });
    assert_eq!(
        v,
        (
            Err(OperationRefusal::Run(HandlerRefusal::Rule("test.no"))),
            true,
        )
    );
    assert_eq!(p, Some(Err(HistoryError::NotScriptChange)));
    assert_eq!(snap(&c), before);
}

/// O9 `restage_makes_a_plain_state_before_any_call` (O-9).
#[test]
fn restage_makes_a_plain_state_before_any_call_contract() {
    let (h, x, _) = fixture();
    let mut c = Campaign::new(h);
    let seq = c.area(Some(a())).unwrap().last_sequence();
    let r = reg(&[("test.mark", handler(QS, mark))]);
    let (p, v) = out(&mut c, |s| {
        restage(s, |_, _| {});
        s.set_quest_state(q(), s1());
        s.apply_operation(&r, &op("test.mark", x, None))
    });
    assert_eq!(p, Some(Ok(())));
    let refusal = v.unwrap_err();
    assert_eq!(
        refusal,
        OperationRefusal::Precondition(HandlerRefusal::Rule("campaign.no_batch"))
    );
    assert_eq!(refusal.step(), 4);
    assert_eq!(c.quest_state(q()), Ok(Some(s1())));
    let area = c.area(Some(a())).unwrap();
    assert!(area
        .read_after(seq, 16)
        .unwrap()
        .iter()
        .all(|envelope| !matches!(envelope.payload, HistoryEvent::Operation { .. })));
}

/// O10 `the_bare_and_live_paths_are_unchanged` (O-10).
#[test]
fn the_bare_and_live_paths_are_unchanged_contract() {
    let (h, _, y) = fixture();
    let mut w1 = h.clone();
    let w2 = h.clone();
    assert_eq!(
        w1.run_script(|w| {
            w.set_quest_state(q(), s1());
            w.despawn(y)
        }),
        Ok(true)
    );
    let mut c = Campaign::new(w2);
    let result = page(&mut c, |s| {
        s.set_quest_state(q(), s1());
        s.despawn(y)
    });
    assert_eq!(result, Some(Ok(true)));
    assert_eq!(bytes(c.area(Some(a())).unwrap()), bytes(&w1));
}

/// O11 `a_replaced_batch_state_commits_nothing` (O-11, AT5b).
#[test]
fn a_replaced_batch_state_commits_nothing_contract() {
    // (i)
    assert_refused_row(|s, r, x| {
        assert_eq!(
            s.apply_operation(r, &op("test.mark", x, None)),
            Ok(Applied::Done)
        );
        plain(s);
    });

    // (ii)
    assert_refused_row(|s, r, x| {
        s.set_quest_state(q(), s1());
        assert_eq!(
            s.apply_operation(r, &op("test.wide", x, None)),
            Err(OperationRefusal::NotAllowedChange {
                store: Store::Entities,
            })
        );
        plain(s);
    });

    // (iii)
    assert_refused_row(|s, r, x| {
        assert_eq!(
            s.apply_operation(r, &op("test.mark", x, None)),
            Ok(Applied::Done)
        );
        let t = std::mem::replace(s, StagedState::new(World::new(0), CampaignState::new()));
        *s = StagedState::new(t.world().clone(), CampaignState::new());
    });

    // (iv)
    assert_refused_row(|s, r, x| {
        assert_eq!(
            s.apply_operation(r, &op("test.mark", x, None)),
            Ok(Applied::Done)
        );
        restage(s, |_, _| {});
    });

    // (v)
    let (h, _, _) = fixture();
    let f = Campaign::new(h.clone())
        .run_script(Some(a()), |s2| s2.clone())
        .unwrap()
        .unwrap();
    let mut c = Campaign::new(h);
    let before = snap(&c);
    let result = page(&mut c, |s| *s = f);
    assert_eq!(result, Some(Err(HistoryError::NotScriptChange)));
    assert_eq!(snap(&c), before);

    // (vi)
    assert_refused_row(|s, r, x| {
        let unknown = s.apply_operation(r, &op("test.absent", x, None));
        assert_eq!(unknown, Err(OperationRefusal::UnknownOperation));
        assert_eq!(unknown.as_ref().unwrap_err().step(), 1);
        plain(s);
    });

    // (vii)
    let (h, x, _) = fixture();
    let mut c = Campaign::new(h);
    let r = mark_wide_reg();
    let result = page(&mut c, |s| {
        assert_eq!(
            s.apply_operation(&r, &op("test.mark", x, None)),
            Ok(Applied::Done)
        );
        let t = s.clone();
        *s = t;
    });
    assert_eq!(result, Some(Ok(())));
    assert_eq!(c.quest_state(q()), Ok(Some(s1())));
    let area = c.area(Some(a())).unwrap();
    let last = area.read_after(area.last_sequence() - 1, 1).unwrap();
    assert_eq!(last.len(), 1);
    assert_eq!(
        last[0].payload,
        HistoryEvent::Operation {
            id: "test.mark".into(),
            actor: x,
            target: None,
            call: oracle_call(sig("test.mark"), &op("test.mark", x, None)),
        }
    );

    // (viii)
    let (h, x, _) = fixture();
    let mut c = Campaign::new(h);
    let r = mark_wide_reg();
    let seq = c.area(Some(a())).unwrap().last_sequence();
    let result = page(&mut c, |s| {
        let mut t = s.clone();
        assert_eq!(
            t.apply_operation(&r, &op("test.wide", x, None)),
            Err(OperationRefusal::NotAllowedChange {
                store: Store::Entities,
            })
        );
        drop(t);
        s.apply_operation(&r, &op("test.mark", x, None))
    });
    assert_eq!(result, Some(Ok(Ok(Applied::Done))));
    assert_eq!(c.quest_state(q()), Ok(Some(s1())));
    let area = c.area(Some(a())).unwrap();
    let ops: Vec<String> = area
        .read_after(seq, 16)
        .unwrap()
        .into_iter()
        .filter_map(|envelope| match envelope.payload {
            HistoryEvent::Operation { id, .. } => Some(id),
            _ => None,
        })
        .collect();
    assert_eq!(ops, vec!["test.mark".to_owned()]);

    // (ix)
    let (h, x, _) = fixture();
    let mut c = Campaign::new(h);
    let r = mark_wide_reg();
    let seq = c.area(Some(a())).unwrap().last_sequence();
    let result = page(&mut c, |s| {
        let mut t = s.clone();
        assert_eq!(
            t.apply_operation(&r, &op("test.mark", x, None)),
            Ok(Applied::Done)
        );
        drop(t);
    });
    assert_eq!(result, Some(Ok(())));
    let area = c.area(Some(a())).unwrap();
    assert_eq!(area.last_sequence(), seq);
    assert!(area.read_after(seq, 16).unwrap().is_empty());
    assert_eq!(c.quest_state(q()), Ok(None));

    // (x)
    let (h, x, _) = fixture();
    let mut c = Campaign::new(h);
    let r = mark_wide_reg();
    let seq = c.area(Some(a())).unwrap().last_sequence();
    let result = page(&mut c, |s| {
        let t = s.clone();
        assert_eq!(
            s.apply_operation(&r, &op("test.mark", x, None)),
            Ok(Applied::Done)
        );
        *s = t;
    });
    assert_eq!(result, Some(Ok(())));
    let area = c.area(Some(a())).unwrap();
    assert_eq!(area.last_sequence(), seq);
    assert!(area.read_after(seq, 16).unwrap().is_empty());
    assert_eq!(c.quest_state(q()), Ok(None));

    // (xi)
    let (h, _, _) = fixture();
    let mut c = Campaign::new(h);
    let seq = c.area(Some(a())).unwrap().last_sequence();
    let result = page(&mut c, |s| {
        plain(s);
        s.set_quest_state(q(), s1());
    });
    assert_eq!(result, Some(Ok(())));
    assert_eq!(c.quest_state(q()), Ok(Some(s1())));
    let area = c.area(Some(a())).unwrap();
    assert!(area
        .read_after(seq, 16)
        .unwrap()
        .iter()
        .all(|envelope| !matches!(envelope.payload, HistoryEvent::Operation { .. })));
}
