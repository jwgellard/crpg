//! T191a: page operations on the staged state (ADR-0039 F0i-1; contract
//! `tasks/T191a.md`, Behaviour O-1..O-11). One test per row O1 to O11, named for
//! its row; U1 and U2 are unit tests in `src/campaign/tests.rs`. Every expected
//! value below is written by hand from the contract.

#[allow(dead_code)]
mod support;

use std::collections::BTreeMap;

use crpg_core::{EntityId, Ulid};
use crpg_data::{ActionSignature, ActionSignatureStore, DataValue};
use crpg_sim::{
    campaign_hash, history_hash, Applied, Campaign, CampaignApplied, CampaignState, CombatAction,
    EncounterMode, EntityMeta, HandlerBinding, HandlerRefusal, HistoryError, HistoryEvent,
    HistoryWorld, Operation, OperationContext, OperationHandler, OperationRefusal,
    OperationRegistry, ScriptContinuation, StagedState, Store, StoreSet, TargetRule, Transform,
    World, AREA_TRAVEL,
};
use serde_json::json;
use support::Fixture;

fn u(n: u128) -> Ulid {
    Ulid::from_u128(n)
}

fn a() -> Ulid {
    u(41)
}

fn b() -> Ulid {
    u(42)
}

fn q() -> Ulid {
    u(800)
}

fn s1() -> Ulid {
    u(801)
}

fn k(remaining: u64) -> ScriptContinuation {
    ScriptContinuation {
        graph: u(300),
        node: u(301),
        remaining,
    }
}

/// `H(seed, area)`.
fn h(seed: u64, area: Ulid) -> HistoryWorld {
    HistoryWorld::new_in_area(seed, area)
}

fn bytes<T: serde::Serialize>(value: &T) -> Vec<u8> {
    serde_json::to_vec(value).unwrap()
}

/// `snap(&c)`: the campaign's bytes and hash.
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

/// The entity of index `index`, generation 1.
fn eid(index: u32) -> EntityId {
    serde_json::from_value(json!({"index": index, "generation": 1})).unwrap()
}

/// `restage(s, change)`: replaces a staged state through the public surface.
fn restage(s: &mut StagedState, change: impl FnOnce(&mut World, &mut CampaignState)) {
    let placeholder = StagedState::new(World::new(0), CampaignState::new());
    let (mut world, mut state) = std::mem::replace(s, placeholder).into_parts();
    change(&mut world, &mut state);
    *s = StagedState::new(world, state);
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

/// `QS = {Quests}`.
fn qs() -> StoreSet {
    StoreSet::EMPTY.with(Store::Quests)
}

/// `ES = {Entities}`.
fn es() -> StoreSet {
    StoreSet::EMPTY.with(Store::Entities)
}

/// `TS = {Transforms}`.
fn ts() -> StoreSet {
    StoreSet::EMPTY.with(Store::Transforms)
}

/// `RS = {Rng}`.
fn rs() -> StoreSet {
    StoreSet::EMPTY.with(Store::Rng)
}

/// `CS = {CampaignVariables}`.
fn cs() -> StoreSet {
    StoreSet::EMPTY.with(Store::CampaignVariables)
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

fn fail(cx: &mut OperationContext<'_>, operation: &Operation) -> Result<(), HandlerRefusal> {
    mark(cx, operation)?;
    Err(HandlerRefusal::Rule("test.no"))
}

fn roll_then_fail(
    cx: &mut OperationContext<'_>,
    operation: &Operation,
) -> Result<(), HandlerRefusal> {
    roll(cx, operation)?;
    Err(HandlerRefusal::Rule("test.no"))
}

fn spend(cx: &mut OperationContext<'_>, _: &Operation) -> Result<(), HandlerRefusal> {
    while cx.units_left() > 0 {
        let _ = cx.read(|_| ());
    }
    let _ = cx.read(|_| ());
    Ok(())
}

/// Every test operation, ascending by id.
fn registry() -> OperationRegistry {
    let pre = OperationHandler {
        precondition: no_pre,
        ..handler(qs(), mark)
    };
    reg(&[
        ("test.fail", handler(qs(), fail)),
        ("test.flag", handler(cs(), flag)),
        ("test.mark", handler(qs(), mark)),
        ("test.mint", handler(es(), mint)),
        ("test.mint_drop", handler(es(), mint_drop)),
        ("test.place", handler(ts(), place)),
        ("test.pre", pre),
        ("test.roll", handler(rs(), roll)),
        ("test.roll_bare", handler(qs(), roll)),
        ("test.roll_fail", handler(rs(), roll_then_fail)),
        ("test.spend", handler(qs(), spend)),
        ("test.wide", handler(qs(), mint)),
    ])
}

/// A campaign over a fresh `fixture()`, with `x`.
fn fresh() -> (Campaign, EntityId) {
    let (held, x, _) = fixture();
    (Campaign::new(held), x)
}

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

fn not_script_change<T: std::fmt::Debug>(page: Option<Result<T, HistoryError>>) -> bool {
    matches!(page, Some(Err(HistoryError::NotScriptChange)))
}

fn no_batch() -> OperationRefusal {
    OperationRefusal::Precondition(HandlerRefusal::Rule("campaign.no_batch"))
}

fn last_sequence(c: &Campaign) -> u64 {
    c.area(Some(a())).unwrap().last_sequence()
}

/// Whether the last envelope of the area is `Operation { id, .. }`.
fn last_is_operation(c: &Campaign, id: &str) -> bool {
    let area = c.area(Some(a())).unwrap();
    let all = area.read_after(0, 256).unwrap();
    matches!(
        all.last().map(|envelope| &envelope.payload),
        Some(HistoryEvent::Operation { id: got, .. }) if got == id
    )
}

fn any_operation_after(c: &Campaign, seq: u64) -> bool {
    let area = c.area(Some(a())).unwrap();
    area.read_after(seq, 256)
        .unwrap()
        .iter()
        .any(|envelope| matches!(envelope.payload, HistoryEvent::Operation { .. }))
}

/// O1 (`a_plain_state_refuses_and_into_parts_loses_nothing`): O-1, O-2.
#[test]
fn a_plain_state_refuses_and_into_parts_loses_nothing() {
    let (held, x, _) = fixture();
    let r = reg(&[("test.mark", handler(qs(), mark))]);

    // (i) A plain state refuses and stays as it was.
    let mut s = StagedState::new(held.world().clone(), CampaignState::new());
    let refusal = s
        .apply_operation(&r, &op("test.mark", x, None))
        .unwrap_err();
    assert_eq!(refusal, no_batch());
    assert_eq!(refusal.step(), 4);
    assert_eq!(
        s,
        StagedState::new(held.world().clone(), CampaignState::new())
    );
    assert_eq!(s.into_parts(), (held.world().clone(), CampaignState::new()));

    // (ii) A clone of a batch state: `into_parts` loses nothing, never panics.
    let mut c = Campaign::new(held.clone());
    let seq = last_sequence(&c);
    let got = page(&mut c, |s| {
        s.apply_operation(&r, &op("test.mark", x, None)).unwrap();
        let (w, _) = s.clone().into_parts();
        w.quest_state(q())
    });
    assert_eq!(got, Some(Ok(Some(s1()))));
    assert!(last_is_operation(&c, "test.mark"));
    assert!(last_sequence(&c) > seq);
    assert_eq!(c.quest_state(q()), Ok(Some(s1())));

    // (iii) A clone of a batch state equals it.
    let mut c = Campaign::new(held);
    assert_eq!(page(&mut c, |s| s.clone() == *s), Some(Ok(true)));
}

/// O2 (`the_registry_steps_come_first`): O-2.
#[test]
fn the_registry_steps_come_first() {
    let (held, x, _) = fixture();
    let r = reg(&[("test.mark", handler(qs(), mark))]);
    let cases = [
        (op("Bad id", x, None), OperationRefusal::BadOperationId, 1),
        (
            op("test.none", x, None),
            OperationRefusal::UnknownOperation,
            1,
        ),
        (op("test.mark", x, Some(x)), OperationRefusal::Target, 2),
    ];
    for (o, expected, step) in cases {
        let mut plain = StagedState::new(held.world().clone(), CampaignState::new());
        let refusal = plain.apply_operation(&r, &o).unwrap_err();
        assert_eq!(refusal, expected, "{o:?}");
        assert_eq!(refusal.step(), step);

        let mut c = Campaign::new(held.clone());
        let before = snap(&c);
        let (p, v) = out(&mut c, |s| s.apply_operation(&r, &o));
        assert_eq!(v, Err(refusal));
        assert!(not_script_change(p), "{o:?}");
        assert_eq!(snap(&c), before);
    }

    let builtins = OperationRegistry::builtins();
    let travel = Operation {
        id: AREA_TRAVEL.into(),
        actor: x,
        target: None,
        args: BTreeMap::from([("to".to_owned(), DataValue::ObjectRef(b()))]),
    };
    let mut plain = StagedState::new(held.world().clone(), CampaignState::new());
    let refusal = plain.apply_operation(&builtins, &travel).unwrap_err();
    assert_eq!(refusal, no_batch());
    assert_eq!(refusal.step(), 4);
    let mut c = Campaign::new(held);
    let (_, v) = out(&mut c, |s| s.apply_operation(&builtins, &travel));
    let refusal = v.unwrap_err();
    assert_eq!(
        refusal,
        OperationRefusal::Precondition(HandlerRefusal::Rule("area.no_campaign"))
    );
    assert_eq!(refusal.step(), 4);
}

/// O3 (`staged_steps_equal_the_live_steps`): O-3.
#[test]
fn staged_steps_equal_the_live_steps() {
    let r = registry();
    let rows: [(&str, Result<Applied, OperationRefusal>, bool); 6] = [
        ("test.mark", Ok(Applied::Done), true),
        (
            "test.pre",
            Err(OperationRefusal::Precondition(HandlerRefusal::Rule(
                "test.pre",
            ))),
            false,
        ),
        (
            "test.fail",
            Err(OperationRefusal::Run(HandlerRefusal::Rule("test.no"))),
            false,
        ),
        (
            "test.wide",
            Err(OperationRefusal::NotAllowedChange {
                store: Store::Entities,
            }),
            false,
        ),
        ("test.spend", Err(OperationRefusal::Budget), false),
        ("test.flag", Ok(Applied::Done), true),
    ];
    for (id, expected, accepted) in rows {
        let (held, x, _) = fixture();
        let mut c = Campaign::new(held.clone());
        let mut t = Campaign::new(held);
        let (p, v) = out(&mut c, |s| s.apply_operation(&r, &op(id, x, None)));
        let live = t.apply_operation(Some(a()), &r, &op(id, x, None));
        assert_eq!(v, expected, "{id}");
        assert_eq!(v.map(CampaignApplied::Area), live, "{id}");
        if accepted {
            assert_eq!(p, Some(Ok(())), "{id}");
        } else {
            assert!(not_script_change(p), "{id}");
        }
    }
    // The run sees the campaign attached: `test.flag` staged a variable.
    let (mut c, x) = fresh();
    page(&mut c, |s| s.apply_operation(&r, &op("test.flag", x, None)))
        .unwrap()
        .unwrap()
        .unwrap();
    assert_eq!(
        c.state().variable("test.flag"),
        Some(&DataValue::Bool(true))
    );
}

/// O4 (`a_page_whose_second_operation_is_refused_applies_neither`): O-4, AT5b.
#[test]
fn a_page_whose_second_operation_is_refused_applies_neither() {
    let r = registry();
    let wide = OperationRefusal::NotAllowedChange {
        store: Store::Entities,
    };

    // (i)
    let (mut c, x) = fresh();
    let before = snap(&c);
    let (p, v) = out(&mut c, |s| {
        (
            s.apply_operation(&r, &op("test.mark", x, None)),
            s.apply_operation(&r, &op("test.wide", x, None)),
        )
    });
    assert_eq!(v, (Ok(Applied::Done), Err(wide.clone())));
    assert!(not_script_change(p));
    assert_eq!(snap(&c), before);
    assert_eq!(c.quest_state(q()), Ok(None));

    // (ii)
    let (mut c, x) = fresh();
    let before = snap(&c);
    let (p, v) = out(&mut c, |s| {
        (
            s.apply_operation(&r, &op("test.mark", x, None)),
            s.apply_operation(&r, &op("test.wide", x, None)),
            s.apply_operation(&r, &op("test.flag", x, None)),
        )
    });
    assert_eq!(v, (Ok(Applied::Done), Err(wide.clone()), Ok(Applied::Done)));
    assert!(not_script_change(p));
    assert_eq!(snap(&c), before);
    assert_eq!(c.state().variable("test.flag"), None);

    // (iii) A refused call changes nothing in the staged state.
    let (mut c, x) = fresh();
    let (_, v) = out(&mut c, |s| {
        let before = s.clone();
        let r1 = s.apply_operation(&r, &op("test.wide", x, None));
        (r1, s.world() == before.world(), s.quest_state(q()))
    });
    assert_eq!(v, (Err(wide), true, None));

    // Control: an accepted call commits.
    let (mut c, x) = fresh();
    let got = page(&mut c, |s| s.apply_operation(&r, &op("test.mark", x, None)));
    assert_eq!(got, Some(Ok(Ok(Applied::Done))));
}

/// One case of O5: the page and the live call on twins, compared.
fn parity(
    held: HistoryWorld,
    registry: &OperationRegistry,
    operation: &Operation,
) -> (Campaign, Campaign, Option<Ulid>, Applied) {
    let area = held.world().area();
    let mut c = Campaign::new(held.clone());
    let mut t = Campaign::new(held);
    let applied = c
        .run_script(area, |s| s.apply_operation(registry, operation))
        .expect("held")
        .expect("commits")
        .expect("accepted");
    let live = t
        .apply_operation(area, registry, operation)
        .expect("accepted");
    assert_eq!(CampaignApplied::Area(applied.clone()), live);
    let (pc, pt) = (c.area(area).unwrap(), t.area(area).unwrap());
    assert_eq!(bytes(pc), bytes(pt), "wrapper bytes");
    assert_eq!(history_hash(pc), history_hash(pt), "history_hash");
    assert_eq!(campaign_hash(&c), campaign_hash(&t), "campaign_hash");
    assert_eq!(pc.last_sequence(), pt.last_sequence());
    assert_eq!(pc.version(), pt.version());
    assert_eq!(c.state(), t.state());
    assert_eq!(bytes(&c), bytes(&t));
    (c, t, area, applied)
}

/// O5 (`a_page_operation_journals_as_the_live_one`): O-5, AT5, AT1.
#[test]
fn a_page_operation_journals_as_the_live_one() {
    // (i) A handler.
    let (held, x, _) = fixture();
    let r = reg(&[("test.mark", handler(qs(), mark))]);
    let o = op("test.mark", x, None);
    let (c, _, area, _) = parity(held, &r, &o);
    let envelopes = c.area(area).unwrap().read_after(0, 256).unwrap();
    assert_eq!(
        envelopes.last().unwrap().payload,
        HistoryEvent::Operation {
            id: "test.mark".into(),
            actor: x,
            target: None,
            call: oracle_call(sig("test.mark"), &o),
        }
    );
    assert_eq!(c.area(area).unwrap().version(), 4);

    // (ii) A campaign variable.
    let (held, x, _) = fixture();
    let r = reg(&[("test.flag", handler(cs(), flag))]);
    let (c, t, _, _) = parity(held, &r, &op("test.flag", x, None));
    for campaign in [&c, &t] {
        assert_eq!(
            campaign.state().variable("test.flag"),
            Some(&DataValue::Bool(true))
        );
    }

    // (iii) `rest.take`.
    let (_, held, actor) = support_spent();
    let (c, _, area, applied) = parity(held, &OperationRegistry::builtins(), &support_rest(actor));
    assert_eq!(applied, Applied::Done);
    assert!(any_operation_after_area(&c, area, 0));

    // (iv) `combat.end_turn`: no `Operation` envelope.
    let (held, _) = Fixture::standard()
        .start_history(1, EncounterMode::TurnBased)
        .unwrap();
    let before = held.last_sequence();
    let active = held
        .world()
        .combat()
        .and_then(|state| state.active)
        .unwrap();
    let o = CombatAction::EndTurn { actor: active }.to_operation();
    let (c, _, area, applied) = parity(held, &OperationRegistry::builtins(), &o);
    assert!(matches!(applied, Applied::Combat(_)));
    assert!(!any_operation_after_area(&c, area, before));
}

fn any_operation_after_area(c: &Campaign, area: Option<Ulid>, seq: u64) -> bool {
    c.area(area)
        .unwrap()
        .read_after(seq, 256)
        .unwrap()
        .iter()
        .any(|envelope| matches!(envelope.payload, HistoryEvent::Operation { .. }))
}

/// O6 (`one_page_commits_once_in_execution_order`): O-6.
#[test]
fn one_page_commits_once_in_execution_order() {
    let (mut c, x) = fresh();
    let seq = last_sequence(&c);
    let r = reg(&[
        ("test.mark", handler(qs(), mark)),
        ("test.mint", handler(es(), mint)),
    ]);
    let got = page(&mut c, |s| {
        let h1 = s.spawn_continuation(k(1));
        s.apply_operation(&r, &op("test.mint", x, None)).unwrap();
        let h2 = s.spawn_continuation(k(2));
        s.apply_operation(&r, &op("test.mark", x, None)).unwrap();
        let h3 = s.spawn_continuation(k(3));
        (h1, h2, h3)
    });
    // x is index 0 and y index 1; the holders and the minted entity follow.
    assert_eq!(got, Some(Ok((eid(2), eid(4), eid(5)))));
    let area = c.area(Some(a())).unwrap();
    let new = area.read_after(seq, 16).unwrap();
    let payloads: Vec<&HistoryEvent> = new.iter().map(|envelope| &envelope.payload).collect();
    assert_eq!(payloads.len(), 6);
    assert_eq!(payloads[0], &HistoryEvent::Spawned { entity: eid(2) });
    assert!(matches!(payloads[1], HistoryEvent::Operation { id, .. } if id == "test.mint"));
    assert_eq!(payloads[2], &HistoryEvent::Spawned { entity: eid(3) });
    assert_eq!(payloads[3], &HistoryEvent::Spawned { entity: eid(4) });
    assert!(matches!(payloads[4], HistoryEvent::Operation { id, .. } if id == "test.mark"));
    assert_eq!(payloads[5], &HistoryEvent::Spawned { entity: eid(5) });
    let seqs: Vec<u64> = new.iter().map(|envelope| envelope.seq).collect();
    assert_eq!(seqs, (seq + 1..=seq + 6).collect::<Vec<u64>>());
    assert!(new.iter().all(|envelope| envelope.tick == new[0].tick));
    assert_eq!(c.quest_state(q()), Ok(Some(s1())));

    let after = last_sequence(&c);
    assert_eq!(page(&mut c, |_| 5), Some(Ok(5)));
    assert_eq!(last_sequence(&c), after);
}

/// O7 (`the_union_guard_admits_script_state_and_declared_stores_only`): O-7.
#[test]
fn the_union_guard_admits_script_state_and_declared_stores_only() {
    let r = registry();

    // (i) A declared transform commits.
    let (mut c, x) = fresh();
    let got = page(&mut c, |s| {
        s.apply_operation(&r, &op("test.place", x, None))
    });
    assert_eq!(got, Some(Ok(Ok(Applied::Done))));
    assert!(c
        .area(Some(a()))
        .unwrap()
        .world()
        .transforms()
        .get(x)
        .is_some());

    // (ii) Mint and remove in one call: accepted live, refused in a page.
    let (held, x, _) = fixture();
    let mut c = Campaign::new(held.clone());
    let mut t = Campaign::new(held);
    let before = snap(&c);
    let (p, v) = out(&mut c, |s| {
        s.apply_operation(&r, &op("test.mint_drop", x, None))
    });
    assert_eq!(v, Ok(Applied::Done));
    assert!(not_script_change(p));
    assert_eq!(snap(&c), before);
    assert!(t
        .apply_operation(Some(a()), &r, &op("test.mint_drop", x, None))
        .is_ok());

    // (iii) A page that mints a holder, calls, then removes it.
    let (mut c, x) = fresh();
    let before = snap(&c);
    let got = page(&mut c, |s| {
        let held = s.spawn_continuation(k(1));
        s.apply_operation(&r, &op("test.mark", x, None)).unwrap();
        s.despawn(held)
    });
    assert!(not_script_change(got));
    assert_eq!(snap(&c), before);

    // (iv) Script state alone, no call: T185's verdict.
    let (mut c, _) = fresh();
    let (seq, version) = (last_sequence(&c), c.area(Some(a())).unwrap().version());
    assert_eq!(
        page(&mut c, |s| s.set_quest_state(q(), s1())),
        Some(Ok(None))
    );
    assert_eq!(last_sequence(&c), seq);
    assert_eq!(c.area(Some(a())).unwrap().version(), version);

    // (v) The union of the calls' sets, not one call's.
    let (mut c, x) = fresh();
    let live = c.area(Some(a())).unwrap().world().ids().count();
    let got = page(&mut c, |s| {
        s.apply_operation(&r, &op("test.mint", x, None)).unwrap();
        s.apply_operation(&r, &op("test.place", x, None)).unwrap();
    });
    assert_eq!(got, Some(Ok(())));
    let world = c.area(Some(a())).unwrap().world();
    assert_eq!(world.ids().count(), live + 1);
    assert!(world.transforms().get(x).is_some());
}

/// O8 (`a_refused_call_or_page_keeps_the_rng`): O-8.
#[test]
fn a_refused_call_or_page_keeps_the_rng() {
    let r = registry();

    // (i) A declared draw commits.
    let (mut c, x) = fresh();
    let before = snap(&c);
    let got = page(&mut c, |s| s.apply_operation(&r, &op("test.roll", x, None)));
    assert_eq!(got, Some(Ok(Ok(Applied::Done))));
    assert_ne!(snap(&c), before);

    // (ii) An undeclared draw is refused.
    let (mut c, x) = fresh();
    let before = snap(&c);
    let (p, v) = out(&mut c, |s| {
        s.apply_operation(&r, &op("test.roll_bare", x, None))
    });
    assert_eq!(
        v,
        Err(OperationRefusal::NotAllowedChange { store: Store::Rng })
    );
    assert!(not_script_change(p));
    assert_eq!(snap(&c), before);

    // (iii) A draw followed by a refused call: the page is refused.
    let (mut c, x) = fresh();
    let before = snap(&c);
    let got = page(&mut c, |s| {
        s.apply_operation(&r, &op("test.roll", x, None)).unwrap();
        s.apply_operation(&r, &op("test.wide", x, None)).is_err()
    });
    assert!(not_script_change(got));
    assert_eq!(snap(&c), before);

    // (iv) A refused call's draws are dropped with it.
    let (mut c, x) = fresh();
    let (_, v) = out(&mut c, |s| {
        let before_s = s.clone();
        let r1 = s.apply_operation(&r, &op("test.roll_fail", x, None));
        (r1, s.world() == before_s.world())
    });
    assert_eq!(
        v,
        (
            Err(OperationRefusal::Run(HandlerRefusal::Rule("test.no"))),
            true
        )
    );
}

/// O9 (`restage_makes_a_plain_state_before_any_call`): O-9.
#[test]
fn restage_makes_a_plain_state_before_any_call() {
    let r = registry();
    let (mut c, x) = fresh();
    let seq = last_sequence(&c);
    let got = page(&mut c, |s| {
        restage(s, |_, _| {});
        s.set_quest_state(q(), s1());
        s.apply_operation(&r, &op("test.mark", x, None))
    });
    assert_eq!(got, Some(Ok(Err(no_batch()))));
    assert_eq!(c.quest_state(q()), Ok(Some(s1())));
    assert!(!any_operation_after(&c, seq));
}

/// O10 (`the_bare_and_live_paths_are_unchanged`): O-10.
#[test]
fn the_bare_and_live_paths_are_unchanged() {
    let (held, _, y) = fixture();
    let mut w1 = held.clone();
    let w2 = held;
    assert_eq!(
        w1.run_script(|w| {
            w.set_quest_state(q(), s1());
            w.despawn(y)
        }),
        Ok(true)
    );
    let mut c = Campaign::new(w2);
    let got = page(&mut c, |s| {
        s.set_quest_state(q(), s1());
        s.despawn(y)
    });
    assert_eq!(got, Some(Ok(true)));
    assert_eq!(bytes(c.area(Some(a())).unwrap()), bytes(&w1));
}

/// O11 (`a_replaced_batch_state_commits_nothing`): O-11, AT5b.
#[test]
fn a_replaced_batch_state_commits_nothing() {
    type Row = Box<dyn FnOnce(&mut StagedState, EntityId)>;
    let refused: Vec<(&str, Row)> = vec![
        (
            "(i) after an accepted call",
            Box::new(|s, x| {
                assert!(s
                    .apply_operation(&r_mark(), &op("test.mark", x, None))
                    .is_ok());
                plain(s);
            }),
        ),
        (
            "(ii) after a refused call",
            Box::new(|s, x| {
                s.set_quest_state(q(), s1());
                assert!(s
                    .apply_operation(&r_mark(), &op("test.wide", x, None))
                    .is_err());
                plain(s);
            }),
        ),
        (
            "(iii) the mem::replace route",
            Box::new(|s, x| {
                assert!(s
                    .apply_operation(&r_mark(), &op("test.mark", x, None))
                    .is_ok());
                let t = std::mem::replace(s, StagedState::new(World::new(0), CampaignState::new()));
                *s = StagedState::new(t.world().clone(), CampaignState::new());
            }),
        ),
        (
            "(iv) restage after a call",
            Box::new(|s, x| {
                assert!(s
                    .apply_operation(&r_mark(), &op("test.mark", x, None))
                    .is_ok());
                restage(s, |_, _| {});
            }),
        ),
        (
            "(vi) after a step 1 refusal",
            Box::new(|s, x| {
                assert!(s
                    .apply_operation(&r_mark(), &op("test.absent", x, None))
                    .is_err());
                plain(s);
            }),
        ),
    ];
    for (name, row) in refused {
        let (mut c, x) = fresh();
        let before = snap(&c);
        let got = page(&mut c, |s| row(s, x));
        assert!(not_script_change(got), "{name}");
        assert_eq!(snap(&c), before, "{name}");
    }

    // (v) Another batch's state, with no call at all.
    let (held, _, _) = fixture();
    let foreign = Campaign::new(held)
        .run_script(Some(a()), |s2| s2.clone())
        .unwrap()
        .unwrap();
    let (mut c, _) = fresh();
    let before = snap(&c);
    let got = page(&mut c, |s| *s = foreign);
    assert!(not_script_change(got), "(v)");
    assert_eq!(snap(&c), before, "(v)");

    controls();
}

/// O-4 / O-11: a latched clone assigned back carries its latch, so the page
/// commits nothing and leaves the hash and events unchanged.
#[test]
fn a_latched_clone_assigned_back_commits_nothing() {
    let r = r_mark();
    let (mut c, x) = fresh();
    let before = snap(&c);
    let area = c.area(Some(a())).unwrap();
    let seq = area.last_sequence();
    let version = area.version();
    let hash = history_hash(area);
    let events = area.read_after(0, 256).unwrap();
    let (p, v) = out(&mut c, |s| {
        let mut t = s.clone();
        let refused = t.apply_operation(&r, &op("test.wide", x, None));
        *s = t;
        refused
    });
    assert_eq!(
        v,
        Err(OperationRefusal::NotAllowedChange {
            store: Store::Entities
        })
    );
    assert!(not_script_change(p));
    assert_eq!(snap(&c), before);
    let area = c.area(Some(a())).unwrap();
    assert_eq!(area.last_sequence(), seq);
    assert_eq!(area.version(), version);
    assert_eq!(history_hash(area), hash);
    assert_eq!(area.read_after(0, 256).unwrap(), events);
}

/// Replaces the staged state with a plain one over the same world.
fn plain(s: &mut StagedState) {
    *s = StagedState::new(s.world().clone(), CampaignState::new());
}

/// The registry of O11's rows.
fn r_mark() -> OperationRegistry {
    reg(&[
        ("test.mark", handler(qs(), mark)),
        ("test.wide", handler(qs(), mint)),
    ])
}

/// O11's controls, each `Some(Ok(_))`.
fn controls() {
    let r = r_mark();

    // (vii) A clone assigned back whole carries its record.
    let (mut c, x) = fresh();
    let got = page(&mut c, |s| {
        assert!(s.apply_operation(&r, &op("test.mark", x, None)).is_ok());
        let t = s.clone();
        *s = t;
    });
    assert_eq!(got, Some(Ok(())), "(vii)");
    assert!(last_is_operation(&c, "test.mark"), "(vii)");

    // (viii) A refused dropped clone does not latch its parent.
    let (mut c, x) = fresh();
    let got = page(&mut c, |s| {
        let mut t = s.clone();
        assert!(t.apply_operation(&r, &op("test.wide", x, None)).is_err());
        drop(t);
        assert!(s.apply_operation(&r, &op("test.mark", x, None)).is_ok());
    });
    assert_eq!(got, Some(Ok(())), "(viii)");
    assert!(last_is_operation(&c, "test.mark"), "(viii)");
    assert_eq!(c.quest_state(q()), Ok(Some(s1())), "(viii)");

    // (ix) The dropped clone is the only caller.
    let (mut c, x) = fresh();
    let seq = last_sequence(&c);
    let got = page(&mut c, |s| {
        let mut t = s.clone();
        assert!(t.apply_operation(&r, &op("test.mark", x, None)).is_ok());
        drop(t);
    });
    assert_eq!(got, Some(Ok(())), "(ix)");
    assert_eq!(last_sequence(&c), seq, "(ix)");
    assert_eq!(c.quest_state(q()), Ok(None), "(ix)");

    // (x) The state from before the call is put back.
    let (mut c, x) = fresh();
    let seq = last_sequence(&c);
    let got = page(&mut c, |s| {
        let t = s.clone();
        assert!(s.apply_operation(&r, &op("test.mark", x, None)).is_ok());
        *s = t;
    });
    assert_eq!(got, Some(Ok(())), "(x)");
    assert_eq!(last_sequence(&c), seq, "(x)");
    assert_eq!(c.quest_state(q()), Ok(None), "(x)");

    // (xi) A plain state with no call: T185's verdict.
    let (mut c, _) = fresh();
    let seq = last_sequence(&c);
    let got = page(&mut c, |s| {
        *s = StagedState::new(s.world().clone(), CampaignState::new());
        s.set_quest_state(q(), s1());
    });
    assert_eq!(got, Some(Ok(())), "(xi)");
    assert_eq!(c.quest_state(q()), Ok(Some(s1())), "(xi)");
    assert!(!any_operation_after(&c, seq), "(xi)");
}

/// `spent()` of `tests/operation_rest.rs`, reduced to what O5 (iii) needs: a
/// wrapper holding a record with its pools at 0, 1, 0, and its entity.
fn support_spent() -> (Fixture, HistoryWorld, EntityId) {
    use crpg_data::{ActionPoolTemplate, RefreshWire, RestId};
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
    let mut held = HistoryWorld::new_in_area(7, f.area);
    let actor = f
        .register_history(&mut held, f.placement_a)
        .expect("the record registers");
    let mut value = serde_json::to_value(&held).expect("the wrapper serializes");
    support::creature::edit_record(&mut value["world"], actor, |record| {
        for (index, current) in [0, 1, 0].into_iter().enumerate() {
            record["pools"][index]["current"] = json!(current);
        }
    });
    let held = serde_json::from_value(value).expect("the edited wrapper loads");
    (f, held, actor)
}

/// `rest_by(actor, 700)`.
fn support_rest(actor: EntityId) -> Operation {
    Operation {
        id: "rest.take".into(),
        actor,
        target: None,
        args: BTreeMap::from([("rest".to_owned(), DataValue::ObjectRef(u(700)))]),
    }
}
