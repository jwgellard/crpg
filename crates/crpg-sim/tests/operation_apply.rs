//! T182c: staged apply through the public API (ADR-0039 A1.3 steps 4–7,
//! tasks/T182.md P-1..P-6). One test per Behaviour item; P8 is the unit test
//! in `src/world/tests.rs`, and P-6 is `tests/source_walk.rs`.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU8, Ordering};

use crpg_core::{EntityId, Ulid};
use crpg_data::{ActionSignature, ActionSignatureStore};
use crpg_sim::{
    history_hash, Applied, EntityMeta, HandlerBinding, HandlerRefusal, HistoryError, HistoryEvent,
    HistoryWorld, Operation, OperationContext, OperationHandler, OperationRefusal,
    OperationRegistry, Store, StoreSet, TargetRule, World, MAX_HISTORY_EVENTS, MAX_OPERATION_UNITS,
};

fn u(n: u128) -> Ulid {
    Ulid::from_u128(n)
}

/// The quest every handler here writes.
fn q() -> Ulid {
    u(800)
}

fn quests() -> StoreSet {
    StoreSet::EMPTY.with(Store::Quests)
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

/// `H(changes, run)`: a target-forbidding handler.
fn handler(
    changes: StoreSet,
    run: fn(&mut OperationContext<'_>, &Operation) -> Result<(), HandlerRefusal>,
) -> OperationHandler {
    OperationHandler {
        target: TargetRule::Forbidden,
        changes,
        precondition: ok_pre,
        run,
    }
}

/// A registry holding one parameterless operation.
fn registry(id: &str, handler: OperationHandler) -> OperationRegistry {
    OperationRegistry::new(
        u(900),
        vec![sig(id)],
        vec![HandlerBinding {
            id: id.into(),
            handler,
        }],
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

fn fresh() -> (HistoryWorld, EntityId) {
    let mut history = HistoryWorld::new(7);
    let actor = history.spawn(EntityMeta {}).expect("the actor spawns");
    (history, actor)
}

/// The wrapper's bytes and hash: "nothing committed" compares both.
fn snapshot(history: &HistoryWorld) -> (Vec<u8>, [u8; 32]) {
    (
        serde_json::to_vec(history).expect("the wrapper serializes"),
        history_hash(history),
    )
}

/// Applies `operation` and asserts it was refused with nothing committed.
fn refused(
    history: &mut HistoryWorld,
    registry: &OperationRegistry,
    operation: &Operation,
) -> OperationRefusal {
    let before = snapshot(history);
    let refusal = history
        .apply_operation(registry, operation)
        .expect_err("the operation must be refused");
    assert_eq!(snapshot(history), before, "a refusal commits nothing");
    refusal
}

fn mark_run(ctx: &mut OperationContext<'_>, _: &Operation) -> Result<(), HandlerRefusal> {
    ctx.stage(|w| w.set_quest_state(q(), u(801)))?;
    Ok(())
}

#[test]
fn an_operation_commits_and_journals_itself() {
    let (mut history, a) = fresh();
    let registry = registry("test.mark", handler(quests(), mark_run));
    let operation = op("test.mark", a, None);
    let before = history.pending_len();
    assert_eq!(history.version(), 1);
    assert_eq!(
        history.apply_operation(&registry, &operation),
        Ok(Applied::Done)
    );
    assert_eq!(history.world().quest_state(q()), Some(u(801)));
    let last = history
        .read_after(history.last_sequence() - 1, 1)
        .expect("the last envelope reads");
    assert_eq!(last.len(), 1);
    assert_eq!(
        last[0].payload,
        HistoryEvent::Operation {
            id: "test.mark".into(),
            actor: a,
            target: None,
            call: oracle_call(sig("test.mark"), &operation),
        }
    );
    assert_eq!(history.version(), 4);
    assert_eq!(history.pending_len(), before + 1);
}

fn spawn_and_mark(ctx: &mut OperationContext<'_>, _: &Operation) -> Result<(), HandlerRefusal> {
    ctx.stage(|w| w.spawn(EntityMeta {}))?;
    ctx.stage(|w| w.set_quest_state(q(), u(801)))?;
    Ok(())
}

#[test]
fn consequences_journal_after_the_operation() {
    let (mut history, a) = fresh();
    let declared = quests().with(Store::Entities);
    let registry = registry("test.mark", handler(declared, spawn_and_mark));
    let operation = op("test.mark", a, None);
    let known: Vec<EntityId> = history.world().ids().collect();
    let after = history.last_sequence();
    assert_eq!(
        history.apply_operation(&registry, &operation),
        Ok(Applied::Done)
    );
    let spawned: Vec<EntityId> = history
        .world()
        .ids()
        .filter(|id| !known.contains(id))
        .collect();
    assert_eq!(spawned.len(), 1);
    let payloads: Vec<HistoryEvent> = history
        .read_after(after, 256)
        .expect("the new envelopes read")
        .into_iter()
        .map(|envelope| envelope.payload)
        .collect();
    assert_eq!(
        payloads,
        [
            HistoryEvent::Operation {
                id: "test.mark".into(),
                actor: a,
                target: None,
                call: oracle_call(sig("test.mark"), &operation),
            },
            HistoryEvent::Spawned { entity: spawned[0] },
        ]
    );
}

fn spawn_only(ctx: &mut OperationContext<'_>, _: &Operation) -> Result<(), HandlerRefusal> {
    ctx.stage(|w| w.spawn(EntityMeta {}))?;
    Ok(())
}

fn quest_only(ctx: &mut OperationContext<'_>, _: &Operation) -> Result<(), HandlerRefusal> {
    ctx.stage(|w| w.set_quest_state(q(), u(801)))?;
    Ok(())
}

fn draw_only(ctx: &mut OperationContext<'_>, _: &Operation) -> Result<(), HandlerRefusal> {
    ctx.stage(|w| w.rng_mut().stream("test.roll").next_u32())?;
    Ok(())
}

fn draw_and_spawn(ctx: &mut OperationContext<'_>, _: &Operation) -> Result<(), HandlerRefusal> {
    ctx.stage(|w| w.rng_mut().stream("test.roll").next_u32())?;
    ctx.stage(|w| w.spawn(EntityMeta {}))?;
    Ok(())
}

#[test]
fn an_undeclared_store_is_refused() {
    type Run = fn(&mut OperationContext<'_>, &Operation) -> Result<(), HandlerRefusal>;
    let cases: [(StoreSet, Run, Store); 4] = [
        (quests(), spawn_only, Store::Entities),
        (
            StoreSet::EMPTY.with(Store::Entities),
            quest_only,
            Store::Quests,
        ),
        (quests(), draw_only, Store::Rng),
        // Both Rng and Entities changed: the earlier store of `Store::ALL` wins.
        (quests(), draw_and_spawn, Store::Entities),
    ];
    for (declared, run, store) in cases {
        let (mut history, a) = fresh();
        let registry = registry("test.mark", handler(declared, run));
        let refusal = refused(&mut history, &registry, &op("test.mark", a, None));
        assert_eq!(refusal, OperationRefusal::NotAllowedChange { store });
        assert_eq!(refusal.step(), 6);
    }
}

fn over_budget(ctx: &mut OperationContext<'_>, _: &Operation) -> Result<(), HandlerRefusal> {
    for i in 0..=MAX_OPERATION_UNITS {
        ctx.stage(|w| w.set_quest_state(q(), u(u128::from(i) + 1)))?;
    }
    Ok(())
}

fn at_budget(ctx: &mut OperationContext<'_>, _: &Operation) -> Result<(), HandlerRefusal> {
    for i in 0..MAX_OPERATION_UNITS {
        ctx.stage(|w| w.set_quest_state(q(), u(u128::from(i) + 1)))?;
    }
    Ok(())
}

fn ignores_the_refusal(
    ctx: &mut OperationContext<'_>,
    _: &Operation,
) -> Result<(), HandlerRefusal> {
    for i in 0..=MAX_OPERATION_UNITS {
        let _ = ctx.stage(|w| w.set_quest_state(q(), u(u128::from(i) + 1)));
    }
    Ok(())
}

#[test]
fn past_the_budget_is_refused_at_step_5() {
    let (mut history, a) = fresh();
    for run in [over_budget, ignores_the_refusal] {
        let registry = registry("test.mark", handler(quests(), run));
        let refusal = refused(&mut history, &registry, &op("test.mark", a, None));
        assert_eq!(refusal, OperationRefusal::Budget);
        assert_eq!(refusal.step(), 5);
        assert_eq!(history.world().quest_state(q()), None);
    }
    let registry = registry("test.mark", handler(quests(), at_budget));
    assert_eq!(
        history.apply_operation(&registry, &op("test.mark", a, None)),
        Ok(Applied::Done)
    );
    assert_eq!(history.world().quest_state(q()), Some(u(100_000)));
}

/// How the last call of `after_the_budget` ended: 1 refused, 2 allowed.
static STAGE_AFTER: AtomicU8 = AtomicU8::new(0);
static READ_AFTER: AtomicU8 = AtomicU8::new(0);
/// Whether the closure past the budget ran: 1 ran, 0 did not.
static CLOSURE_RAN: AtomicU8 = AtomicU8::new(0);

fn after_the_budget(ctx: &mut OperationContext<'_>, _: &Operation) -> Result<(), HandlerRefusal> {
    for _ in 0..MAX_OPERATION_UNITS {
        ctx.read(|_| ())?;
    }
    assert_eq!(ctx.units_left(), 0);
    let staged = ctx.stage(|_| CLOSURE_RAN.store(1, Ordering::SeqCst));
    STAGE_AFTER.store(
        if staged == Err(HandlerRefusal::Budget) {
            1
        } else {
            2
        },
        Ordering::SeqCst,
    );
    let read = ctx.read(|_| CLOSURE_RAN.store(1, Ordering::SeqCst));
    READ_AFTER.store(
        if read == Err(HandlerRefusal::Budget) {
            1
        } else {
            2
        },
        Ordering::SeqCst,
    );
    assert_eq!(ctx.units_left(), 0, "a refused call takes no unit");
    Ok(())
}

#[test]
fn the_call_past_the_budget_runs_nothing() {
    let (mut history, a) = fresh();
    let registry = registry("test.mark", handler(quests(), after_the_budget));
    let refusal = refused(&mut history, &registry, &op("test.mark", a, None));
    assert_eq!(refusal, OperationRefusal::Budget);
    assert_eq!(STAGE_AFTER.load(Ordering::SeqCst), 1);
    assert_eq!(READ_AFTER.load(Ordering::SeqCst), 1);
    assert_eq!(CLOSURE_RAN.load(Ordering::SeqCst), 0);
}

fn three_reads_then_stage(
    ctx: &mut OperationContext<'_>,
    _: &Operation,
) -> Result<(), HandlerRefusal> {
    for _ in 0..3 {
        ctx.read(|w| w.len())?;
    }
    let left = ctx.units_left();
    ctx.stage(|w| w.set_quest_state(q(), u(u128::from(left))))?;
    Ok(())
}

#[test]
fn each_call_costs_one_unit() {
    let (mut history, a) = fresh();
    let registry = registry("test.mark", handler(quests(), three_reads_then_stage));
    assert_eq!(
        history.apply_operation(&registry, &op("test.mark", a, None)),
        Ok(Applied::Done)
    );
    assert_eq!(history.world().quest_state(q()), Some(u(99_997)));
}

fn free_accessors(
    ctx: &mut OperationContext<'_>,
    operation: &Operation,
) -> Result<(), HandlerRefusal> {
    let start = ctx.units_left();
    let same = ctx.actor() == operation.actor && ctx.target() == operation.target;
    let free = ctx.units_left() == start;
    let code = match (start == MAX_OPERATION_UNITS, same, free) {
        (true, true, true) => 1,
        _ => 2,
    };
    ctx.stage(|w| w.set_quest_state(q(), u(code)))?;
    Ok(())
}

#[test]
fn the_context_starts_full_and_its_accessors_are_free() {
    let (mut history, a) = fresh();
    let b = history.spawn(EntityMeta {}).expect("a target spawns");
    let mut with_target = handler(quests(), free_accessors);
    with_target.target = TargetRule::Optional;
    let registry = registry("test.mark", with_target);
    assert_eq!(
        history.apply_operation(&registry, &op("test.mark", a, Some(b))),
        Ok(Applied::Done)
    );
    assert_eq!(history.world().quest_state(q()), Some(u(1)));
}

fn no_precondition(_: &World, _: &Operation) -> Result<(), HandlerRefusal> {
    Err(HandlerRefusal::Rule("test.no"))
}

fn late_refusal(ctx: &mut OperationContext<'_>, _: &Operation) -> Result<(), HandlerRefusal> {
    ctx.stage(|w| w.set_quest_state(q(), u(801)))?;
    Err(HandlerRefusal::Rule("test.late"))
}

#[test]
fn steps_report_in_order() {
    let (mut history, a) = fresh();
    let operation = op("test.mark", a, None);

    let mut early = handler(quests(), mark_run);
    early.precondition = no_precondition;
    let refusal = refused(&mut history, &registry("test.mark", early), &operation);
    assert_eq!(
        refusal,
        OperationRefusal::Precondition(HandlerRefusal::Rule("test.no"))
    );
    assert_eq!(refusal.step(), 4);
    assert_eq!(history.world().quest_state(q()), None, "the run never ran");

    let late = registry("test.mark", handler(quests(), late_refusal));
    let refusal = refused(&mut history, &late, &operation);
    assert_eq!(
        refusal,
        OperationRefusal::Run(HandlerRefusal::Rule("test.late"))
    );
    assert_eq!(refusal.step(), 5);
    assert_eq!(history.world().quest_state(q()), None);

    let unknown = op("test.other", a, None);
    let refusal = refused(&mut history, &late, &unknown);
    assert_eq!(refusal, OperationRefusal::UnknownOperation);
    assert_eq!(late.admit(&unknown), Err(refusal.clone()));
    assert_eq!(refusal.step(), 1);
}

#[test]
fn a_commit_refusal_is_step_7() {
    let (mut history, a) = fresh();
    while history.pending_len() < MAX_HISTORY_EVENTS {
        history.spawn(EntityMeta {}).expect("a spawn fits");
    }
    let registry = registry("test.mark", handler(quests(), mark_run));
    let refusal = refused(&mut history, &registry, &op("test.mark", a, None));
    assert_eq!(refusal, OperationRefusal::Commit(HistoryError::EventLimit));
    assert_eq!(refusal.step(), 7);
}
