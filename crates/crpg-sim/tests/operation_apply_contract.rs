//! Two-keys contract tests for T182c staged apply (ADR-0039 F0b).
//!
//! Written from the contract text (`tasks/T182.md` T182c Behaviour P-1..P-6
//! and Tests P1–P7, plus the brief's added cases) through the public
//! `crpg-sim` API only. Test names carry the contract item they prove.

use std::cell::Cell;
use std::collections::BTreeMap;

use crpg_core::{EntityId, Tick, Ulid};
use crpg_data::{
    ActionParameter, ActionSignature, ActionSignatureStore, DataValue, SignatureErrorCode,
    ValueType,
};
use crpg_sim::{
    history_hash, tick, Applied, EntityMeta, HandlerBinding, HandlerRefusal, HistoryEnvelope,
    HistoryError, HistoryEvent, HistoryWorld, Operation, OperationContext, OperationHandler,
    OperationRefusal, OperationRegistry, SimEvent, Store, StoreSet, TargetRule, World,
    HISTORY_VERSION, MAX_HISTORY_EVENTS, MAX_OPERATION_CALL_BYTES, MAX_OPERATION_UNITS,
};

type PreconditionFn = for<'a, 'b> fn(&'a World, &'b Operation) -> Result<(), HandlerRefusal>;
type RunFn =
    for<'a, 'b, 'w> fn(&'a mut OperationContext<'w>, &'b Operation) -> Result<(), HandlerRefusal>;

thread_local! {
    /// The last value the probe operation drew from its fresh stream.
    static PROBE_DRAW: Cell<Option<u32>> = const { Cell::new(None) };
    /// How many times the precondition-over-budget run body was entered.
    static RUN_CALLS: Cell<u32> = const { Cell::new(0) };
}

fn u(n: u128) -> Ulid {
    Ulid::from_u128(n)
}

fn param(name: &str, value_type: ValueType) -> ActionParameter {
    ActionParameter {
        name: name.to_owned(),
        value_type,
        required: true,
    }
}

fn sig(id: &str, parameters: Vec<ActionParameter>) -> ActionSignature {
    ActionSignature {
        action_id: id.to_owned(),
        parameters,
    }
}

fn operation(
    id: &str,
    actor: EntityId,
    target: Option<EntityId>,
    args: &[(&str, DataValue)],
) -> Operation {
    Operation {
        id: id.to_owned(),
        actor,
        target,
        args: args
            .iter()
            .map(|(name, value)| ((*name).to_owned(), value.clone()))
            .collect::<BTreeMap<_, _>>(),
    }
}

fn oracle_call(signature: ActionSignature, operation: &Operation) -> String {
    let store = ActionSignatureStore::new(u(0), vec![signature]).expect("oracle signature store");
    let bytes = store
        .write_call(store.identity(), &operation.call())
        .expect("oracle write_call");
    String::from_utf8(bytes).expect("canonical call text is UTF-8")
}

fn envelope(tick: u64, seq: u64, payload: HistoryEvent) -> HistoryEnvelope {
    HistoryEnvelope {
        tick: Tick::new(tick),
        seq,
        payload,
    }
}

fn operation_event(
    id: &str,
    actor: EntityId,
    target: Option<EntityId>,
    call: String,
) -> HistoryEvent {
    HistoryEvent::Operation {
        id: id.to_owned(),
        actor,
        target,
        call,
    }
}

fn precondition_ok(_: &World, _: &Operation) -> Result<(), HandlerRefusal> {
    Ok(())
}

fn precondition_refuses(_: &World, _: &Operation) -> Result<(), HandlerRefusal> {
    Err(HandlerRefusal::Rule("test.no"))
}

fn precondition_panics(_: &World, _: &Operation) -> Result<(), HandlerRefusal> {
    panic!("precondition must not run")
}

fn operation_handler(
    target: TargetRule,
    changes: StoreSet,
    precondition: PreconditionFn,
    run: RunFn,
) -> OperationHandler {
    OperationHandler {
        target,
        changes,
        precondition,
        run,
    }
}

fn handler(target: TargetRule, changes: StoreSet, run: RunFn) -> OperationHandler {
    operation_handler(target, changes, precondition_ok, run)
}

fn registry_for(id: &str, handler: OperationHandler) -> OperationRegistry {
    OperationRegistry::new(
        u(900),
        vec![sig(id, vec![])],
        vec![HandlerBinding {
            id: id.to_owned(),
            handler,
        }],
    )
    .expect("valid operation registry")
}

fn run_ok(_: &mut OperationContext<'_>, _: &Operation) -> Result<(), HandlerRefusal> {
    Ok(())
}

fn run_set_quest(ctx: &mut OperationContext<'_>, _: &Operation) -> Result<(), HandlerRefusal> {
    ctx.stage(|w| {
        w.set_quest_state(u(800), u(801));
    })?;
    Ok(())
}

fn run_stage_quest_then_rule(
    ctx: &mut OperationContext<'_>,
    _: &Operation,
) -> Result<(), HandlerRefusal> {
    ctx.stage(|w| {
        w.set_quest_state(u(800), u(801));
    })?;
    Err(HandlerRefusal::Rule("test.late"))
}

fn run_spawn(ctx: &mut OperationContext<'_>, _: &Operation) -> Result<(), HandlerRefusal> {
    ctx.stage(|w| {
        w.spawn(EntityMeta {});
    })?;
    Ok(())
}

fn run_draw(ctx: &mut OperationContext<'_>, _: &Operation) -> Result<(), HandlerRefusal> {
    ctx.stage(|w| {
        w.rng_mut().stream("test.roll").next_u32();
    })?;
    Ok(())
}

fn run_draw_and_spawn(ctx: &mut OperationContext<'_>, _: &Operation) -> Result<(), HandlerRefusal> {
    ctx.stage(|w| {
        w.rng_mut().stream("test.roll").next_u32();
        w.spawn(EntityMeta {});
    })?;
    Ok(())
}

fn run_spawn_and_quest(
    ctx: &mut OperationContext<'_>,
    _: &Operation,
) -> Result<(), HandlerRefusal> {
    ctx.stage(|w| {
        w.spawn(EntityMeta {});
        w.set_quest_state(u(800), u(801));
    })?;
    Ok(())
}

fn run_over_budget_propagate(
    ctx: &mut OperationContext<'_>,
    _: &Operation,
) -> Result<(), HandlerRefusal> {
    for i in 0..=MAX_OPERATION_UNITS {
        ctx.stage(|w| {
            w.set_quest_state(u(800), u(u128::from(i) + 1));
        })?;
    }
    Ok(())
}

fn run_over_budget_ignored(
    ctx: &mut OperationContext<'_>,
    _: &Operation,
) -> Result<(), HandlerRefusal> {
    for i in 0..=MAX_OPERATION_UNITS {
        let _ = ctx.stage(|w| {
            w.set_quest_state(u(800), u(u128::from(i) + 1));
        });
    }
    Ok(())
}

fn run_exact_budget(ctx: &mut OperationContext<'_>, _: &Operation) -> Result<(), HandlerRefusal> {
    for i in 0..MAX_OPERATION_UNITS {
        ctx.stage(|w| {
            w.set_quest_state(u(800), u(u128::from(i) + 1));
        })?;
    }
    Ok(())
}

fn run_exhaust_then_rule(
    ctx: &mut OperationContext<'_>,
    _: &Operation,
) -> Result<(), HandlerRefusal> {
    for i in 0..=MAX_OPERATION_UNITS {
        let _ = ctx.stage(|w| {
            w.set_quest_state(u(800), u(u128::from(i) + 1));
        });
    }
    Err(HandlerRefusal::Rule("test.late"))
}

fn run_returns_budget(_: &mut OperationContext<'_>, _: &Operation) -> Result<(), HandlerRefusal> {
    Err(HandlerRefusal::Budget)
}

fn run_count_and_exhaust(
    ctx: &mut OperationContext<'_>,
    _: &Operation,
) -> Result<(), HandlerRefusal> {
    RUN_CALLS.with(|count| count.set(count.get() + 1));
    for _ in 0..=MAX_OPERATION_UNITS {
        let _ = ctx.stage(|_| {});
    }
    Ok(())
}

fn run_three_reads_then_stage(
    ctx: &mut OperationContext<'_>,
    _: &Operation,
) -> Result<(), HandlerRefusal> {
    ctx.read(|_| {})?;
    ctx.read(|_| {})?;
    ctx.read(|_| {})?;
    let left = ctx.units_left();
    ctx.stage(|w| {
        w.set_quest_state(u(800), u(u128::from(left)));
    })?;
    Ok(())
}

fn run_accessors_are_free(
    ctx: &mut OperationContext<'_>,
    op: &Operation,
) -> Result<(), HandlerRefusal> {
    assert_eq!(ctx.actor(), op.actor);
    assert_eq!(ctx.target(), op.target);
    for _ in 0..4 {
        assert_eq!(ctx.actor(), op.actor);
        assert_eq!(ctx.target(), op.target);
        assert_eq!(ctx.units_left(), MAX_OPERATION_UNITS);
    }
    let left = ctx.units_left();
    ctx.stage(|w| {
        w.set_quest_state(u(800), u(u128::from(left)));
    })?;
    Ok(())
}

fn run_tick_once(ctx: &mut OperationContext<'_>, _: &Operation) -> Result<(), HandlerRefusal> {
    ctx.stage(tick)?;
    Ok(())
}

fn run_spawn_two_and_despawn(
    ctx: &mut OperationContext<'_>,
    _: &Operation,
) -> Result<(), HandlerRefusal> {
    ctx.stage(|w| {
        let first = w.spawn(EntityMeta {});
        let _ = w.spawn(EntityMeta {});
        assert!(w.despawn(first));
    })?;
    Ok(())
}

fn run_push_event(ctx: &mut OperationContext<'_>, op: &Operation) -> Result<(), HandlerRefusal> {
    let actor = op.actor;
    ctx.stage(|w| {
        let tick = w.tick();
        w.events_mut().push(tick, SimEvent::Died { entity: actor });
    })?;
    Ok(())
}

fn run_probe(ctx: &mut OperationContext<'_>, _: &Operation) -> Result<(), HandlerRefusal> {
    let draw = ctx.stage(|w| w.rng_mut().stream("contract.probe").next_u32())?;
    PROBE_DRAW.with(|slot| slot.set(Some(draw)));
    Ok(())
}

fn probe_registry() -> OperationRegistry {
    registry_for(
        "test.probe",
        handler(
            TargetRule::Forbidden,
            StoreSet::EMPTY.with(Store::Rng),
            run_probe,
        ),
    )
}

fn next_entity_id(mut h: HistoryWorld) -> EntityId {
    h.acknowledge(h.last_sequence())
        .expect("acknowledge before probe spawn");
    h.spawn(EntityMeta {}).expect("probe spawn commits")
}

fn next_rng_draw(mut h: HistoryWorld, actor: EntityId) -> u32 {
    h.acknowledge(h.last_sequence())
        .expect("acknowledge before probe draw");
    PROBE_DRAW.with(|slot| slot.set(None));
    let applied = h
        .apply_operation(
            &probe_registry(),
            &operation("test.probe", actor, None, &[]),
        )
        .expect("probe operation commits");
    assert_eq!(applied, Applied::Done);
    PROBE_DRAW
        .with(|slot| slot.get())
        .expect("probe operation drew a value")
}

fn assert_atomic_refusal(
    h: &mut HistoryWorld,
    registry: &OperationRegistry,
    op: &Operation,
    expected: OperationRefusal,
    actor: EntityId,
) {
    let before = (*h).clone();
    let before_bytes = serde_json::to_vec(&before).expect("HistoryWorld serializes");
    let before_hash = history_hash(&before);
    let result = h.apply_operation(registry, op);
    assert_eq!(result, Err(expected));
    assert_eq!(&*h, &before, "a refusal must leave the wrapper equal");
    assert_eq!(
        serde_json::to_vec(&*h).expect("HistoryWorld serializes"),
        before_bytes,
        "a refusal must leave the wrapper bytes identical"
    );
    assert_eq!(
        history_hash(&*h),
        before_hash,
        "a refusal must leave history_hash identical"
    );
    let after = (*h).clone();
    assert_eq!(
        next_entity_id(after.clone()),
        next_entity_id(before.clone()),
        "the next spawned entity id diverged after a refusal"
    );
    assert_eq!(
        next_rng_draw(after, actor),
        next_rng_draw(before, actor),
        "the next fresh-stream RNG draw diverged after a refusal"
    );
}

fn full_journal() -> (HistoryWorld, EntityId) {
    let mut h = HistoryWorld::new(7);
    let mut actor = None;
    while h.pending_len() < MAX_HISTORY_EVENTS {
        let id = h.spawn(EntityMeta {}).expect("spawn below the event cap");
        if actor.is_none() {
            actor = Some(id);
        }
    }
    assert_eq!(h.pending_len(), MAX_HISTORY_EVENTS);
    (h, actor.expect("the first spawn filled the journal actor"))
}

/// P1 (P-3, P-5): an operation commits its quest change and journals itself.
#[test]
fn p1_an_operation_commits_and_journals_itself() {
    let mut h = HistoryWorld::new(7);
    let a = h.spawn(EntityMeta {}).expect("spawn actor");
    let registry = registry_for(
        "test.mark",
        handler(
            TargetRule::Forbidden,
            StoreSet::EMPTY.with(Store::Quests),
            run_set_quest,
        ),
    );
    let op = operation("test.mark", a, None, &[]);
    let call = oracle_call(sig("test.mark", vec![]), &op);
    assert_eq!(h.apply_operation(&registry, &op), Ok(Applied::Done));
    assert_eq!(h.world().quest_state(u(800)), Some(u(801)));
    assert_eq!(h.pending_len(), 2);
    let envelopes = h.read_after(1, 10).expect("read new envelope");
    assert_eq!(
        envelopes,
        vec![envelope(0, 2, operation_event("test.mark", a, None, call))]
    );
    assert_eq!(h.version(), HISTORY_VERSION);
    assert_eq!(HISTORY_VERSION, 4);
}

/// P2 (P-3): a spawned consequence is journaled after the Operation.
#[test]
fn p2_consequences_journal_after_the_operation() {
    let mut h = HistoryWorld::new(7);
    let a = h.spawn(EntityMeta {}).expect("spawn actor");
    let registry = registry_for(
        "test.mark",
        handler(
            TargetRule::Forbidden,
            StoreSet::EMPTY.with(Store::Quests).with(Store::Entities),
            run_spawn_and_quest,
        ),
    );
    let op = operation("test.mark", a, None, &[]);
    let call = oracle_call(sig("test.mark", vec![]), &op);
    assert_eq!(h.apply_operation(&registry, &op), Ok(Applied::Done));
    assert_eq!(h.world().quest_state(u(800)), Some(u(801)));
    let live: Vec<EntityId> = h.world().ids().collect();
    assert_eq!(live.len(), 2);
    let e = live
        .iter()
        .copied()
        .find(|id| *id != a)
        .expect("the spawned entity is live");
    assert_eq!((e.index(), e.generation()), (1, 1));
    let envelopes = h.read_after(1, 10).expect("read new envelopes");
    assert_eq!(
        envelopes,
        vec![
            envelope(0, 2, operation_event("test.mark", a, None, call)),
            envelope(0, 3, HistoryEvent::Spawned { entity: e }),
        ]
    );
}

/// P3 (P-2, P-4, AT4): each undeclared change is refused at step 6 with
/// its store named, nothing committed, wrapper byte-identical.
#[test]
fn p3_an_undeclared_store_is_refused() {
    let mut h = HistoryWorld::new(7);
    let a = h.spawn(EntityMeta {}).expect("spawn actor");
    let cases: [(StoreSet, RunFn, Store); 4] = [
        (
            StoreSet::EMPTY.with(Store::Quests),
            run_spawn,
            Store::Entities,
        ),
        (
            StoreSet::EMPTY.with(Store::Entities),
            run_set_quest,
            Store::Quests,
        ),
        (StoreSet::EMPTY.with(Store::Quests), run_draw, Store::Rng),
        (
            StoreSet::EMPTY.with(Store::Quests),
            run_draw_and_spawn,
            Store::Entities,
        ),
    ];
    for (changes, run, store) in cases {
        let registry = registry_for("test.mark", handler(TargetRule::Forbidden, changes, run));
        let op = operation("test.mark", a, None, &[]);
        let expected = OperationRefusal::NotAllowedChange { store };
        assert_eq!(expected.step(), 6);
        assert_atomic_refusal(&mut h, &registry, &op, expected, a);
        assert_eq!(h.pending_len(), 1);
        assert_eq!(h.world().quest_state(u(800)), None);
        assert!(h.world().events().is_empty());
    }
}

/// P4 (P-1, P-3, P-4, AT33): the unit budget is one hundred thousand calls,
/// refused at step 5; the exact count commits; an ignored refusal still
/// refuses as Budget.
#[test]
fn p4_past_the_budget_is_refused_at_step_5() {
    assert_eq!(MAX_OPERATION_UNITS, 100_000);
    let mut h = HistoryWorld::new(7);
    let a = h.spawn(EntityMeta {}).expect("spawn actor");
    let op = operation("test.mark", a, None, &[]);
    let over = registry_for(
        "test.mark",
        handler(
            TargetRule::Forbidden,
            StoreSet::EMPTY.with(Store::Quests),
            run_over_budget_propagate,
        ),
    );
    let refusal = h
        .apply_operation(&over, &op)
        .expect_err("a propagated over-budget refusal");
    assert_eq!(refusal, OperationRefusal::Budget);
    assert_eq!(refusal.step(), 5);
    assert_eq!(refusal.to_string(), "Budget at operation/5");
    assert_eq!(h.world().quest_state(u(800)), None);
    assert_eq!(h.pending_len(), 1);

    let ignored = registry_for(
        "test.mark",
        handler(
            TargetRule::Forbidden,
            StoreSet::EMPTY.with(Store::Quests),
            run_over_budget_ignored,
        ),
    );
    let refusal = h
        .apply_operation(&ignored, &op)
        .expect_err("an ignored over-budget refusal is still Budget");
    assert_eq!(refusal, OperationRefusal::Budget);
    assert_eq!(refusal.step(), 5);
    assert_eq!(h.world().quest_state(u(800)), None);
    assert_eq!(h.pending_len(), 1);

    let exact = registry_for(
        "test.mark",
        handler(
            TargetRule::Forbidden,
            StoreSet::EMPTY.with(Store::Quests),
            run_exact_budget,
        ),
    );
    let mut exact_h = HistoryWorld::new(7);
    let exact_a = exact_h.spawn(EntityMeta {}).expect("spawn actor");
    let exact_op = operation("test.mark", exact_a, None, &[]);
    let exact_call = oracle_call(sig("test.mark", vec![]), &exact_op);
    assert_eq!(
        exact_h.apply_operation(&exact, &exact_op),
        Ok(Applied::Done)
    );
    assert_eq!(exact_h.world().quest_state(u(800)), Some(u(100_000)));
    assert_eq!(exact_h.pending_len(), 2);
    assert_eq!(
        exact_h.read_after(1, 10).expect("read new envelope"),
        vec![envelope(
            0,
            2,
            operation_event("test.mark", exact_a, None, exact_call)
        )]
    );
}

/// P5 (P-1): each read and stage charges one unit; actor, target and
/// units_left are free.
#[test]
fn p5_each_call_costs_one_unit() {
    assert_eq!(MAX_OPERATION_UNITS, 100_000);
    let mut h = HistoryWorld::new(7);
    let a = h.spawn(EntityMeta {}).expect("spawn actor");
    let registry = registry_for(
        "test.mark",
        handler(
            TargetRule::Forbidden,
            StoreSet::EMPTY.with(Store::Quests),
            run_three_reads_then_stage,
        ),
    );
    let op = operation("test.mark", a, None, &[]);
    assert_eq!(h.apply_operation(&registry, &op), Ok(Applied::Done));
    assert_eq!(h.world().quest_state(u(800)), Some(u(99_997)));
}

/// P-1: a fresh context starts at `MAX_OPERATION_UNITS`, and the accessors
/// are free.
#[test]
fn p1_context_accessors_are_free_and_start_at_max() {
    let mut h = HistoryWorld::new(7);
    let a = h.spawn(EntityMeta {}).expect("spawn actor");
    let t = h.spawn(EntityMeta {}).expect("spawn target");
    let registry = registry_for(
        "test.mark",
        handler(
            TargetRule::Required,
            StoreSet::EMPTY.with(Store::Quests),
            run_accessors_are_free,
        ),
    );
    let op = operation("test.mark", a, Some(t), &[]);
    assert_eq!(h.apply_operation(&registry, &op), Ok(Applied::Done));
    assert_eq!(h.world().quest_state(u(800)), Some(u(100_000)));
}

/// P6 (P-3, P-4): precondition, run and registry refusals report their
/// steps and payloads in order; nothing commits.
#[test]
fn p6_steps_report_in_order() {
    let mut h = HistoryWorld::new(7);
    let a = h.spawn(EntityMeta {}).expect("spawn actor");
    let op = operation("test.mark", a, None, &[]);

    let precondition_reg = registry_for(
        "test.mark",
        operation_handler(
            TargetRule::Forbidden,
            StoreSet::EMPTY.with(Store::Quests),
            precondition_refuses,
            run_set_quest,
        ),
    );
    let refusal = h
        .apply_operation(&precondition_reg, &op)
        .expect_err("precondition refusal");
    assert_eq!(
        refusal,
        OperationRefusal::Precondition(HandlerRefusal::Rule("test.no"))
    );
    assert_eq!(refusal.step(), 4);
    assert_eq!(refusal.to_string(), "Precondition at operation/4");
    assert_eq!(h.world().quest_state(u(800)), None);
    assert_eq!(h.pending_len(), 1);

    let run_reg = registry_for(
        "test.mark",
        handler(
            TargetRule::Forbidden,
            StoreSet::EMPTY.with(Store::Quests),
            run_stage_quest_then_rule,
        ),
    );
    let refusal = h.apply_operation(&run_reg, &op).expect_err("run refusal");
    assert_eq!(
        refusal,
        OperationRefusal::Run(HandlerRefusal::Rule("test.late"))
    );
    assert_eq!(refusal.step(), 5);
    assert_eq!(refusal.to_string(), "Run at operation/5");
    assert_eq!(h.world().quest_state(u(800)), None);
    assert_eq!(h.pending_len(), 1);

    let ok_reg = registry_for(
        "test.mark",
        handler(
            TargetRule::Forbidden,
            StoreSet::EMPTY.with(Store::Quests),
            run_set_quest,
        ),
    );
    let unknown = operation("test.unknown", a, None, &[]);
    let refusal = h
        .apply_operation(&ok_reg, &unknown)
        .expect_err("unknown operation refusal");
    assert_eq!(refusal, OperationRefusal::UnknownOperation);
    assert_eq!(refusal.step(), 1);
    assert_eq!(refusal.to_string(), "UnknownOperation at operation/1");
    assert_eq!(
        ok_reg.admit(&unknown),
        Err(OperationRefusal::UnknownOperation)
    );
    assert_eq!(h.world().quest_state(u(800)), None);
    assert_eq!(h.pending_len(), 1);
}

/// P7 (P-3, P-4): a full journal refuses at commit, step 7, byte-identical.
#[test]
fn p7_a_commit_refusal_is_step_7() {
    let (mut h, a) = full_journal();
    let registry = registry_for(
        "test.mark",
        handler(
            TargetRule::Forbidden,
            StoreSet::EMPTY.with(Store::Quests),
            run_set_quest,
        ),
    );
    let op = operation("test.mark", a, None, &[]);
    let expected = OperationRefusal::Commit(HistoryError::EventLimit);
    assert_eq!(expected.step(), 7);
    assert_eq!(expected.to_string(), "Commit at operation/7");
    assert_atomic_refusal(&mut h, &registry, &op, expected, a);
    assert_eq!(h.world().quest_state(u(800)), None);
    assert_eq!(h.pending_len(), MAX_HISTORY_EVENTS);
    assert_eq!(h.last_sequence(), MAX_HISTORY_EVENTS as u64);
}

/// P-4: every refusal kind leaves the wrapper byte-identical and the next
/// entity id and fresh-stream RNG draw equal to an untouched clone.
#[test]
fn p4_atomic_refusals_leave_wrapper_byte_identical() {
    let mut h = HistoryWorld::new(7);
    let a = h.spawn(EntityMeta {}).expect("spawn actor");
    let op = operation("test.mark", a, None, &[]);

    let precondition_reg = registry_for(
        "test.mark",
        operation_handler(
            TargetRule::Forbidden,
            StoreSet::EMPTY.with(Store::Quests),
            precondition_refuses,
            run_set_quest,
        ),
    );
    let expected = OperationRefusal::Precondition(HandlerRefusal::Rule("test.no"));
    assert_eq!(expected.step(), 4);
    assert_atomic_refusal(&mut h, &precondition_reg, &op, expected, a);

    let run_reg = registry_for(
        "test.mark",
        handler(
            TargetRule::Forbidden,
            StoreSet::EMPTY.with(Store::Quests),
            run_stage_quest_then_rule,
        ),
    );
    let expected = OperationRefusal::Run(HandlerRefusal::Rule("test.late"));
    assert_eq!(expected.step(), 5);
    assert_atomic_refusal(&mut h, &run_reg, &op, expected, a);

    let budget_reg = registry_for(
        "test.mark",
        handler(
            TargetRule::Forbidden,
            StoreSet::EMPTY.with(Store::Quests),
            run_over_budget_propagate,
        ),
    );
    let expected = OperationRefusal::Budget;
    assert_eq!(expected.step(), 5);
    assert_atomic_refusal(&mut h, &budget_reg, &op, expected, a);

    let undeclared_reg = registry_for(
        "test.mark",
        handler(TargetRule::Forbidden, StoreSet::EMPTY, run_set_quest),
    );
    let expected = OperationRefusal::NotAllowedChange {
        store: Store::Quests,
    };
    assert_eq!(expected.step(), 6);
    assert_atomic_refusal(&mut h, &undeclared_reg, &op, expected, a);

    let (mut full, full_actor) = full_journal();
    let commit_reg = registry_for(
        "test.mark",
        handler(
            TargetRule::Forbidden,
            StoreSet::EMPTY.with(Store::Quests),
            run_set_quest,
        ),
    );
    let commit_op = operation("test.mark", full_actor, None, &[]);
    let expected = OperationRefusal::Commit(HistoryError::EventLimit);
    assert_eq!(expected.step(), 7);
    assert_atomic_refusal(&mut full, &commit_reg, &commit_op, expected, full_actor);
}

/// P-5: a wrapper below version 4 upgrades only on a committed operation.
#[test]
fn p5_version_upgrades_to_4_only_on_commit() {
    assert_eq!(HISTORY_VERSION, 4);
    let mut h = HistoryWorld::new(7);
    assert_eq!(h.version(), 1);
    let a = h.spawn(EntityMeta {}).expect("spawn actor");
    assert_eq!(h.version(), 1);
    let op = operation("test.mark", a, None, &[]);

    let refused_reg = registry_for(
        "test.mark",
        handler(TargetRule::Forbidden, StoreSet::EMPTY, run_spawn),
    );
    let refusal = h
        .apply_operation(&refused_reg, &op)
        .expect_err("undeclared spawn refused");
    assert_eq!(
        refusal,
        OperationRefusal::NotAllowedChange {
            store: Store::Entities
        }
    );
    assert_eq!(h.version(), 1);
    assert_eq!(h.pending_len(), 1);

    let commit_reg = registry_for(
        "test.mark",
        handler(
            TargetRule::Forbidden,
            StoreSet::EMPTY.with(Store::Quests),
            run_set_quest,
        ),
    );
    assert_eq!(h.apply_operation(&commit_reg, &op), Ok(Applied::Done));
    assert_eq!(h.version(), 4);
    assert_eq!(h.pending_len(), 2);
    assert_eq!(h.apply_operation(&commit_reg, &op), Ok(Applied::Done));
    assert_eq!(h.version(), 4);
    assert_eq!(h.pending_len(), 3);

    let refusal = h
        .apply_operation(&refused_reg, &op)
        .expect_err("undeclared spawn still refused");
    assert_eq!(
        refusal,
        OperationRefusal::NotAllowedChange {
            store: Store::Entities
        }
    );
    assert_eq!(h.version(), 4);
    assert_eq!(h.pending_len(), 3);
}

/// Step 7 `target`: the Operation envelope carries the operation's target.
#[test]
fn p3_step_7_journals_the_operation_target() {
    let mut h = HistoryWorld::new(7);
    let a = h.spawn(EntityMeta {}).expect("spawn actor");
    let t = h.spawn(EntityMeta {}).expect("spawn target");
    let registry = registry_for(
        "test.mark",
        handler(
            TargetRule::Required,
            StoreSet::EMPTY.with(Store::Quests),
            run_set_quest,
        ),
    );
    let op = operation("test.mark", a, Some(t), &[]);
    let call = oracle_call(sig("test.mark", vec![]), &op);
    assert_eq!(h.apply_operation(&registry, &op), Ok(Applied::Done));
    let envelopes = h.read_after(2, 10).expect("read new envelope");
    assert_eq!(
        envelopes,
        vec![envelope(
            0,
            3,
            operation_event("test.mark", a, Some(t), call)
        )]
    );
}

/// Steps 5 then 6: a run error wins over an undeclared store change.
#[test]
fn p3_run_refusal_beats_undeclared_change() {
    let mut h = HistoryWorld::new(7);
    let a = h.spawn(EntityMeta {}).expect("spawn actor");
    let registry = registry_for(
        "test.mark",
        handler(
            TargetRule::Forbidden,
            StoreSet::EMPTY,
            run_stage_quest_then_rule,
        ),
    );
    let op = operation("test.mark", a, None, &[]);
    let expected = OperationRefusal::Run(HandlerRefusal::Rule("test.late"));
    assert_eq!(expected.step(), 5);
    assert_atomic_refusal(&mut h, &registry, &op, expected, a);
    assert_eq!(h.world().quest_state(u(800)), None);
    assert_eq!(h.pending_len(), 1);
}

/// Step order: a refusing precondition wins over a run that would exhaust
/// the budget, and the run never runs.
#[test]
fn p3_precondition_refusal_beats_over_budget_run() {
    RUN_CALLS.with(|count| count.set(0));
    let mut h = HistoryWorld::new(7);
    let a = h.spawn(EntityMeta {}).expect("spawn actor");
    let registry = registry_for(
        "test.mark",
        operation_handler(
            TargetRule::Forbidden,
            StoreSet::EMPTY.with(Store::Quests),
            precondition_refuses,
            run_count_and_exhaust,
        ),
    );
    let op = operation("test.mark", a, None, &[]);
    let expected = OperationRefusal::Precondition(HandlerRefusal::Rule("test.no"));
    assert_eq!(expected.step(), 4);
    assert_atomic_refusal(&mut h, &registry, &op, expected, a);
    assert_eq!(RUN_CALLS.with(|count| count.get()), 0);
    assert_eq!(h.pending_len(), 1);
}

/// Step 5 exhausted wins over a run error: Budget, step 5, not Run.
#[test]
fn p3_exhausted_budget_beats_run_error() {
    let mut h = HistoryWorld::new(7);
    let a = h.spawn(EntityMeta {}).expect("spawn actor");
    let registry = registry_for(
        "test.mark",
        handler(
            TargetRule::Forbidden,
            StoreSet::EMPTY.with(Store::Quests),
            run_exhaust_then_rule,
        ),
    );
    let op = operation("test.mark", a, None, &[]);
    let expected = OperationRefusal::Budget;
    assert_eq!(expected.step(), 5);
    assert_atomic_refusal(&mut h, &registry, &op, expected, a);
    assert_eq!(h.world().quest_state(u(800)), None);
    assert_eq!(h.pending_len(), 1);
}

/// Step 5: a handler returning `HandlerRefusal::Budget` without exhausting
/// the context is `Run(Budget)`, step 5, never `Budget`.
#[test]
fn p5_budget_refusal_without_exhaustion_is_run() {
    let mut h = HistoryWorld::new(7);
    let a = h.spawn(EntityMeta {}).expect("spawn actor");
    let registry = registry_for(
        "test.mark",
        handler(TargetRule::Forbidden, StoreSet::EMPTY, run_returns_budget),
    );
    let op = operation("test.mark", a, None, &[]);
    let expected = OperationRefusal::Run(HandlerRefusal::Budget);
    assert_eq!(expected.step(), 5);
    assert_atomic_refusal(&mut h, &registry, &op, expected, a);
    assert_eq!(h.pending_len(), 1);
}

/// Step 5 exhausted wins over an undeclared change too: Budget, step 5,
/// not NotAllowedChange.
#[test]
fn p5_exhausted_budget_beats_undeclared_change() {
    let mut h = HistoryWorld::new(7);
    let a = h.spawn(EntityMeta {}).expect("spawn actor");
    let registry = registry_for(
        "test.mark",
        handler(
            TargetRule::Forbidden,
            StoreSet::EMPTY,
            run_exhaust_then_rule,
        ),
    );
    let op = operation("test.mark", a, None, &[]);
    let expected = OperationRefusal::Budget;
    assert_eq!(expected.step(), 5);
    assert_atomic_refusal(&mut h, &registry, &op, expected, a);
    assert_eq!(h.world().quest_state(u(800)), None);
    assert_eq!(h.pending_len(), 1);
}

/// Step 7 drain order and translation: drained legacy events follow the
/// Operation in drain order, translated one for one.
#[test]
fn p3_step_7_drains_in_order_and_translates() {
    let mut h = HistoryWorld::new(7);
    let a = h.spawn(EntityMeta {}).expect("spawn actor");
    let registry = registry_for(
        "test.mark",
        handler(
            TargetRule::Forbidden,
            StoreSet::EMPTY.with(Store::Entities),
            run_spawn_two_and_despawn,
        ),
    );
    let op = operation("test.mark", a, None, &[]);
    let call = oracle_call(sig("test.mark", vec![]), &op);
    assert_eq!(h.apply_operation(&registry, &op), Ok(Applied::Done));
    let envelopes = h.read_after(1, 10).expect("read new envelopes");
    assert_eq!(envelopes.len(), 4);
    let first = match &envelopes[1].payload {
        HistoryEvent::Spawned { entity } => *entity,
        other => panic!("expected Spawned, got {other:?}"),
    };
    let second = match &envelopes[2].payload {
        HistoryEvent::Spawned { entity } => *entity,
        other => panic!("expected Spawned, got {other:?}"),
    };
    assert_eq!((first.index(), first.generation()), (1, 1));
    assert_eq!((second.index(), second.generation()), (2, 1));
    assert_eq!(
        envelopes,
        vec![
            envelope(0, 2, operation_event("test.mark", a, None, call)),
            envelope(0, 3, HistoryEvent::Spawned { entity: first }),
            envelope(0, 4, HistoryEvent::Spawned { entity: second }),
            envelope(0, 5, HistoryEvent::Despawned { entity: first }),
        ]
    );
    assert!(h.world().contains(a));
    assert!(!h.world().contains(first));
    assert!(h.world().contains(second));
    assert_eq!(h.world().len(), 2);
}

/// P-2: events are not compared; a run that only pushes an event with
/// `EMPTY` declared commits, and its event is drained and translated.
#[test]
fn p2_events_are_not_compared() {
    let mut h = HistoryWorld::new(7);
    let a = h.spawn(EntityMeta {}).expect("spawn actor");
    let registry = registry_for(
        "test.mark",
        handler(TargetRule::Forbidden, StoreSet::EMPTY, run_push_event),
    );
    let op = operation("test.mark", a, None, &[]);
    let call = oracle_call(sig("test.mark", vec![]), &op);
    assert_eq!(h.apply_operation(&registry, &op), Ok(Applied::Done));
    assert!(h.world().events().is_empty());
    let envelopes = h.read_after(1, 10).expect("read new envelopes");
    assert_eq!(
        envelopes,
        vec![
            envelope(0, 2, operation_event("test.mark", a, None, call)),
            envelope(0, 3, HistoryEvent::Died { entity: a }),
        ]
    );
}

/// Step 7 `tick = staged.tick()`: advancing the tick inside the run stamps
/// the committed envelopes with the staged tick.
#[test]
fn p3_step_7_uses_the_staged_tick() {
    let mut h = HistoryWorld::new(7);
    let a = h.spawn(EntityMeta {}).expect("spawn actor");
    let registry = registry_for(
        "test.mark",
        handler(
            TargetRule::Forbidden,
            StoreSet::EMPTY.with(Store::Tick),
            run_tick_once,
        ),
    );
    let op = operation("test.mark", a, None, &[]);
    let call = oracle_call(sig("test.mark", vec![]), &op);
    assert_eq!(h.apply_operation(&registry, &op), Ok(Applied::Done));
    assert_eq!(h.world().tick(), Tick::new(1));
    let envelopes = h.read_after(1, 10).expect("read new envelope");
    assert_eq!(
        envelopes,
        vec![envelope(1, 2, operation_event("test.mark", a, None, call))]
    );
}

/// Step 7 `call`: an operation with arguments journals the registry's
/// canonical call text, matching the independent `crpg-data` encoder.
#[test]
fn p3_step_7_journals_the_canonical_call_with_arguments() {
    let mut h = HistoryWorld::new(7);
    let a = h.spawn(EntityMeta {}).expect("spawn actor");
    let give_sig = sig("test.give", vec![param("item", ValueType::ObjectRef)]);
    let registry = OperationRegistry::new(
        u(900),
        vec![give_sig.clone()],
        vec![HandlerBinding {
            id: "test.give".to_owned(),
            handler: handler(
                TargetRule::Forbidden,
                StoreSet::EMPTY.with(Store::Quests),
                run_set_quest,
            ),
        }],
    )
    .expect("valid give registry");
    let op = operation(
        "test.give",
        a,
        None,
        &[("item", DataValue::ObjectRef(u(5)))],
    );
    let call = oracle_call(give_sig, &op);
    assert!(call.contains("\"item\""));
    assert_eq!(h.apply_operation(&registry, &op), Ok(Applied::Done));
    let envelopes = h.read_after(1, 10).expect("read new envelope");
    assert_eq!(
        envelopes,
        vec![envelope(0, 2, operation_event("test.give", a, None, call))]
    );
}

/// Precedence: a Target refusal at step 2 beats a refusing precondition.
#[test]
fn p2_target_refusal_beats_precondition() {
    let mut h = HistoryWorld::new(7);
    let a = h.spawn(EntityMeta {}).expect("spawn actor");
    let t = h.spawn(EntityMeta {}).expect("spawn target");
    let registry = registry_for(
        "test.mark",
        operation_handler(
            TargetRule::Forbidden,
            StoreSet::EMPTY,
            precondition_panics,
            run_ok,
        ),
    );
    let op = operation("test.mark", a, Some(t), &[]);
    let expected = OperationRefusal::Target;
    assert_eq!(expected.step(), 2);
    assert_atomic_refusal(&mut h, &registry, &op, expected, a);
    assert_eq!(h.pending_len(), 2);
}

/// Precedence: an undeclared change is step 6 even when the journal is full.
#[test]
fn p2_undeclared_change_beats_commit_refusal() {
    let (mut h, a) = full_journal();
    let registry = registry_for(
        "test.mark",
        handler(TargetRule::Forbidden, StoreSet::EMPTY, run_set_quest),
    );
    let op = operation("test.mark", a, None, &[]);
    let expected = OperationRefusal::NotAllowedChange {
        store: Store::Quests,
    };
    assert_eq!(expected.step(), 6);
    assert_atomic_refusal(&mut h, &registry, &op, expected, a);
    assert_eq!(h.pending_len(), MAX_HISTORY_EVENTS);
    assert_eq!(h.world().quest_state(u(800)), None);
}

/// Precedence: Arguments and CallTooLarge refusals come through
/// `apply_operation` as step 2, matching `admit`.
#[test]
fn p2_step_2_refusals_come_through_apply_operation() {
    let mut h = HistoryWorld::new(7);
    let a = h.spawn(EntityMeta {}).expect("spawn actor");

    let give_sig = sig("test.give", vec![param("item", ValueType::ObjectRef)]);
    let give = OperationRegistry::new(
        u(900),
        vec![give_sig],
        vec![HandlerBinding {
            id: "test.give".to_owned(),
            handler: handler(TargetRule::Forbidden, StoreSet::EMPTY, run_ok),
        }],
    )
    .expect("valid give registry");
    let bad_args = operation(
        "test.give",
        a,
        None,
        &[("item", DataValue::Text("x".to_owned()))],
    );
    let expected_args = give.admit(&bad_args).expect_err("arguments refused");
    assert_eq!(expected_args.step(), 2);
    match &expected_args {
        OperationRefusal::Arguments(error) => {
            assert_eq!(
                error.code,
                SignatureErrorCode::TypeMismatch {
                    expected: ValueType::ObjectRef,
                    actual: ValueType::Text,
                }
            );
            assert_eq!(error.pointer, "/args/item");
        }
        other => panic!("expected Arguments, got {other:?}"),
    }
    assert_atomic_refusal(&mut h, &give, &bad_args, expected_args, a);
    assert_eq!(h.pending_len(), 1);

    let say_sig = sig("test.say", vec![param("text", ValueType::Text)]);
    let say = OperationRegistry::new(
        u(900),
        vec![say_sig.clone()],
        vec![HandlerBinding {
            id: "test.say".to_owned(),
            handler: handler(TargetRule::Forbidden, StoreSet::EMPTY, run_ok),
        }],
    )
    .expect("valid say registry");
    let empty = operation(
        "test.say",
        a,
        None,
        &[("text", DataValue::Text(String::new()))],
    );
    let base_len = oracle_call(say_sig.clone(), &empty).len();
    let fit_text = "a".repeat(MAX_OPERATION_CALL_BYTES - base_len);
    let over_text = "a".repeat(MAX_OPERATION_CALL_BYTES + 1 - base_len);
    let fit = operation("test.say", a, None, &[("text", DataValue::Text(fit_text))]);
    let over = operation("test.say", a, None, &[("text", DataValue::Text(over_text))]);
    assert_eq!(
        oracle_call(say_sig.clone(), &fit).len(),
        MAX_OPERATION_CALL_BYTES
    );
    assert_eq!(
        oracle_call(say_sig.clone(), &over).len(),
        MAX_OPERATION_CALL_BYTES + 1
    );
    let expected_over = say.admit(&over).expect_err("oversized call");
    assert_eq!(expected_over, OperationRefusal::CallTooLarge);
    assert_eq!(expected_over.step(), 2);
    assert_atomic_refusal(&mut h, &say, &over, expected_over, a);
    assert_eq!(h.pending_len(), 1);

    let fit_call = oracle_call(say_sig, &fit);
    assert_eq!(fit_call.len(), MAX_OPERATION_CALL_BYTES);
    assert_eq!(
        h.apply_operation(&say, &fit).expect("fit call commits"),
        Applied::Done
    );
    let envelopes = h.read_after(1, 10).expect("read fit envelope");
    assert_eq!(envelopes.len(), 1);
    assert_eq!(
        envelopes[0].payload,
        operation_event("test.say", a, None, fit_call)
    );
}
