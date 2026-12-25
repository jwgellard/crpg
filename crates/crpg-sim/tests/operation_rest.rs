//! T182e: the `rest.take` built-in through the public API (ADR-0039 A1.6,
//! tasks/T182.md R-1..R-4). One test per Behaviour item; the registry
//! identity and combat tests are `operation_registry.rs` and
//! `operation_combat.rs`, which build from `builtins()` and pass unchanged.

#[allow(dead_code)]
mod support;

use std::collections::BTreeMap;

use crpg_core::{EntityId, Ulid};
use crpg_data::{
    ActionParameter, ActionPoolTemplate, ActionSignature, ActionSignatureStore, DataValue,
    RefreshWire, RestId, SignatureErrorCode, ValueType,
};
use crpg_sim::{
    history_hash, Applied, EncounterMode, EntityMeta, HandlerBinding, HandlerRefusal, HistoryEvent,
    HistoryWorld, Operation, OperationContext, OperationHandler, OperationRefusal,
    OperationRegistry, RegistryError, StoreSet, TargetRule, World, REST_TAKE,
};
use serde_json::{json, Value};
use support::creature::edit_record;
use support::rt::{make_lethal, use_action};
use support::Fixture;

fn u(n: u128) -> Ulid {
    Ulid::from_u128(n)
}

/// The built-ins alone, `B` of the contract's Tests section.
fn builtins() -> OperationRegistry {
    OperationRegistry::builtins()
}

fn rest_signature() -> ActionSignature {
    ActionSignature {
        action_id: "rest.take".into(),
        parameters: vec![ActionParameter {
            name: "rest".into(),
            value_type: ValueType::ObjectRef,
            required: true,
        }],
    }
}

/// `rest(id)`: `rest.take` by `actor` with the `rest` argument.
fn rest_by(actor: EntityId, id: u128) -> Operation {
    Operation {
        id: "rest.take".into(),
        actor,
        target: None,
        args: BTreeMap::from([("rest".to_owned(), DataValue::ObjectRef(u(id)))]),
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

/// The wrapper's bytes and hash: "nothing committed" compares both.
fn snapshot(history: &HistoryWorld) -> (Vec<u8>, [u8; 32]) {
    (
        serde_json::to_vec(history).expect("the wrapper serializes"),
        history_hash(history),
    )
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

fn balances(history: &HistoryWorld, entity: EntityId) -> Vec<u32> {
    history
        .world()
        .creatures()
        .get(entity)
        .expect("a record")
        .pools()
        .iter()
        .map(|pool| pool.current())
        .collect()
}

/// The newest journaled payload.
fn last_payload(history: &HistoryWorld) -> HistoryEvent {
    let last = history
        .read_after(history.last_sequence() - 1, 1)
        .expect("the last envelope reads");
    assert_eq!(last.len(), 1);
    last[0].payload.clone()
}

/// The world's JSON without its `creatures`.
fn world_without_creatures(history: &HistoryWorld) -> Value {
    let mut value = serde_json::to_value(history.world()).expect("the world serializes");
    value
        .as_object_mut()
        .expect("a world object")
        .remove("creatures");
    value
}

/// Applies `operation` and asserts a step-4 `Rule(reason)` refusal with
/// nothing committed.
fn refused_at_4(history: &mut HistoryWorld, operation: &Operation, reason: &'static str) {
    let before = snapshot(history);
    let refusal = history
        .apply_operation(&builtins(), operation)
        .expect_err("the operation must be refused");
    assert_eq!(
        refusal,
        OperationRefusal::Precondition(HandlerRefusal::Rule(reason))
    );
    assert_eq!(refusal.step(), 4);
    assert_eq!(snapshot(history), before, "a refusal commits nothing");
}

/// R1 `rest_take_fills_on_rest_pools` (R-3, R-4, AT2a).
#[test]
fn rest_take_fills_on_rest_pools() {
    let (_f, mut h, a) = spent();
    assert_eq!(balances(&h, a), [0, 1, 0]);
    let before = world_without_creatures(&h);
    let operation = rest_by(a, 700);

    assert_eq!(
        h.apply_operation(&builtins(), &operation),
        Ok(Applied::Done)
    );
    assert_eq!(balances(&h, a), [4, 1, 0]);
    assert_eq!(
        last_payload(&h),
        HistoryEvent::Operation {
            id: "rest.take".into(),
            actor: a,
            target: None,
            call: oracle_call(rest_signature(), &operation),
        }
    );
    assert_eq!(h.version(), 4);
    assert_eq!(
        world_without_creatures(&h),
        before,
        "only `creatures` differs"
    );

    let second = rest_by(a, 701);
    assert_eq!(h.apply_operation(&builtins(), &second), Ok(Applied::Done));
    assert_eq!(balances(&h, a), [4, 3, 0]);
    assert_eq!(
        last_payload(&h),
        HistoryEvent::Operation {
            id: "rest.take".into(),
            actor: a,
            target: None,
            call: oracle_call(rest_signature(), &second),
        }
    );
}

/// R2 `rest_refusals_are_step_4` (R-2).
#[test]
fn rest_refusals_are_step_4() {
    let f = fixture_r();

    // An encounter is held: the first combatant may not rest.
    let (mut h, ids) = f
        .start_history(1, EncounterMode::TurnBased)
        .expect("the encounter starts");
    refused_at_4(&mut h, &rest_by(ids[0], 700), "rest.in_encounter");

    // A spawned entity with no record.
    let mut bare = HistoryWorld::new(1);
    let loose = bare.spawn(EntityMeta {}).expect("the entity spawns");
    refused_at_4(&mut bare, &rest_by(loose, 700), "rest.no_record");

    // The encounter check comes first: the record-less entity during an encounter.
    let outsider = h.spawn(EntityMeta {}).expect("the entity spawns");
    assert!(h.world().creatures().get(outsider).is_none());
    refused_at_4(&mut h, &rest_by(outsider, 700), "rest.in_encounter");

    // Finished but not released still holds the encounter.
    let mut lethal = fixture_r();
    make_lethal(&mut lethal, 1_000);
    let (mut h, ids) = lethal
        .start_history(1, EncounterMode::TurnBased)
        .expect("the encounter starts");
    let survivor = h
        .world()
        .combat()
        .expect("an encounter")
        .active
        .expect("an active combatant");
    let victim = *ids
        .iter()
        .find(|id| **id != survivor)
        .expect("a second combatant");
    h.perform_action(&use_action(survivor, lethal.ability, victim))
        .expect("the killing blow resolves");
    let last = h
        .read_after(h.last_sequence() - 1, 1)
        .expect("the last envelope reads");
    assert!(
        matches!(last[0].payload, HistoryEvent::EncounterEnded { .. }),
        "the fight is over, got {:?}",
        last[0].payload
    );
    assert!(h.world().combat().is_some(), "finished but unreleased");
    refused_at_4(&mut h, &rest_by(survivor, 700), "rest.in_encounter");

    // After release the encounter reason is gone.
    h.end_encounter().expect("the encounter releases");
    assert!(h.world().combat().is_none());
    let after = h.apply_operation(&builtins(), &rest_by(survivor, 700));
    if h.world().creatures().get(survivor).is_some() {
        assert_eq!(after, Ok(Applied::Done));
    } else {
        assert_eq!(
            after,
            Err(OperationRefusal::Precondition(HandlerRefusal::Rule(
                "rest.no_record"
            )))
        );
    }
}

/// R3 `rest_arguments_are_step_2` (R-1).
#[test]
fn rest_arguments_are_step_2() {
    let (_f, mut h, a) = spent();
    let before = snapshot(&h);

    let mut missing = rest_by(a, 700);
    missing.args.clear();
    let refusal = h
        .apply_operation(&builtins(), &missing)
        .expect_err("a missing argument is refused");
    assert_eq!(refusal.step(), 2);
    match refusal {
        OperationRefusal::Arguments(error) => {
            assert_eq!(error.code, SignatureErrorCode::MissingArgument);
        }
        other => panic!("expected Arguments, got {other:?}"),
    }

    let mut wrong = rest_by(a, 700);
    wrong.args.insert("rest".into(), DataValue::Unsigned(7));
    match h
        .apply_operation(&builtins(), &wrong)
        .expect_err("a mistyped argument is refused")
    {
        OperationRefusal::Arguments(error) => assert_eq!(
            error.code,
            SignatureErrorCode::TypeMismatch {
                expected: ValueType::ObjectRef,
                actual: ValueType::Unsigned,
            }
        ),
        other => panic!("expected Arguments, got {other:?}"),
    }

    let mut aimed = rest_by(a, 700);
    aimed.target = Some(a);
    let refusal = h
        .apply_operation(&builtins(), &aimed)
        .expect_err("a target is refused");
    assert_eq!(refusal, OperationRefusal::Target);
    assert_eq!(refusal.step(), 2);

    assert_eq!(snapshot(&h), before, "nothing committed");
}

/// R4 `rest_is_a_builtin` (R-1).
#[test]
fn rest_is_a_builtin() {
    assert_eq!(REST_TAKE, "rest.take");
    let registry = builtins();
    assert!(registry.ids().any(|id| id == "rest.take"));
    assert_eq!(registry.signature("rest.take"), Some(&rest_signature()));

    fn ok_pre(_: &World, _: &Operation) -> Result<(), HandlerRefusal> {
        Ok(())
    }
    fn ok_run(_: &mut OperationContext<'_>, _: &Operation) -> Result<(), HandlerRefusal> {
        Ok(())
    }
    let refused = OperationRegistry::new(
        u(900),
        vec![ActionSignature {
            action_id: "rest.nap".into(),
            parameters: vec![],
        }],
        vec![HandlerBinding {
            id: "rest.nap".into(),
            handler: OperationHandler {
                target: TargetRule::Forbidden,
                changes: StoreSet::EMPTY,
                precondition: ok_pre,
                run: ok_run,
            },
        }],
    );
    assert_eq!(
        refused.unwrap_err(),
        RegistryError::EngineNamespace {
            id: "rest.nap".into()
        }
    );
}

/// R5 `rest_edges` (R-2, R-3).
#[test]
fn rest_edges() {
    // A rest id no pool names still succeeds and journals.
    let (_f, mut h, a) = spent();
    let operation = rest_by(a, 799);
    let before = snapshot(&h);
    let sequence = h.last_sequence();
    assert_eq!(
        h.apply_operation(&builtins(), &operation),
        Ok(Applied::Done)
    );
    assert_eq!(balances(&h, a), [0, 1, 0]);
    assert_eq!(h.last_sequence(), sequence + 1, "one Operation journaled");
    assert_ne!(snapshot(&h), before, "the journal grew");
    assert_eq!(
        last_payload(&h),
        HistoryEvent::Operation {
            id: "rest.take".into(),
            actor: a,
            target: None,
            call: oracle_call(rest_signature(), &operation),
        }
    );

    // A dead record rests: pools refresh, health stays zero.
    let (_f, spent_h, a) = spent();
    let mut dead = reloaded(&spent_h, a, |record| record["health"] = json!(0));
    assert!(dead.world().creatures().get(a).expect("a record").dead());
    assert_eq!(
        dead.apply_operation(&builtins(), &rest_by(a, 700)),
        Ok(Applied::Done)
    );
    assert_eq!(balances(&dead, a), [4, 1, 0]);
    let record = dead.world().creatures().get(a).expect("a record");
    assert_eq!(record.health(), 0);
    assert!(record.dead());
}
