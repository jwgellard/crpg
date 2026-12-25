//! Independent two-keys contract tests for T182e (`rest.take`, ADR-0039 F0b).
//!
//! Written from `tasks/T182.md` Reading 14, T182e Interface/Behaviour R-1..R-4
//! and Tests R1-R5 through the public `crpg-sim` API only. Test names carry
//! the contract item they prove.

#[allow(dead_code)]
mod support;

use std::collections::BTreeSet;

use crpg_core::{EntityId, Ulid};
use crpg_data::{
    ActionParameter, ActionPoolTemplate, ActionSignature, ActionSignatureStore, DataValue,
    RefreshWire, RestId, SignatureErrorCode, ValueType, MAX_ACTION_SIGNATURES,
};
use crpg_sim::{
    history_hash, Applied, CombatAction, EncounterMode, EntityMeta, HandlerBinding, HandlerRefusal,
    HistoryEvent, HistoryWorld, Operation, OperationContext, OperationHandler, OperationRefusal,
    OperationRegistry, RegistryError, StoreSet, TargetRule, World, REST_TAKE,
};
use serde_json::{json, Value};
use support::Fixture;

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

fn rest_signature() -> ActionSignature {
    sig(REST_TAKE, vec![param("rest", ValueType::ObjectRef)])
}

fn op(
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
            .collect(),
    }
}

fn rest(actor: EntityId, id: Ulid) -> Operation {
    op(
        REST_TAKE,
        actor,
        None,
        &[("rest", DataValue::ObjectRef(id))],
    )
}

fn oracle_call(signature: ActionSignature, operation: &Operation) -> String {
    let store = ActionSignatureStore::new(u(0), vec![signature]).expect("oracle store builds");
    String::from_utf8(
        store
            .write_call(store.identity(), &operation.call())
            .expect("oracle call writes"),
    )
    .expect("a call is UTF-8")
}

fn ok_pre(_: &World, _: &Operation) -> Result<(), HandlerRefusal> {
    Ok(())
}

fn ok_run(_: &mut OperationContext<'_>, _: &Operation) -> Result<(), HandlerRefusal> {
    Ok(())
}

fn dummy_handler() -> OperationHandler {
    OperationHandler {
        target: TargetRule::Forbidden,
        changes: StoreSet::EMPTY,
        precondition: ok_pre,
        run: ok_run,
    }
}

fn bind(id: &str) -> HandlerBinding {
    HandlerBinding {
        id: id.to_owned(),
        handler: dummy_handler(),
    }
}

/// Fixture R: the standard fixture with three pools (T182e Tests).
fn rest_fixture() -> Fixture {
    let mut fixture = Fixture::standard();
    fixture.ruleset.pools = vec![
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
    fixture
}

/// Fixture R with a registered record at full pools.
fn at_max() -> (HistoryWorld, EntityId) {
    let fixture = rest_fixture();
    let mut history = HistoryWorld::new_in_area(7, fixture.area);
    let actor = fixture
        .register_history(&mut history, fixture.placement_a)
        .expect("registers");
    (history, actor)
}

/// Fixture R after reloading from JSON with the three pool `current` values
/// set to 0, 1, 0.
fn spent() -> (HistoryWorld, EntityId) {
    let fixture = rest_fixture();
    let mut history = HistoryWorld::new_in_area(7, fixture.area);
    let actor = fixture
        .register_history(&mut history, fixture.placement_a)
        .expect("registers");
    let mut value = serde_json::to_value(&history).expect("the wrapper serializes");
    support::creature::edit_record(&mut value["world"], actor, |record| {
        let pools = record["pools"].as_array_mut().expect("pools");
        pools[0]["current"] = json!(0);
        pools[1]["current"] = json!(1);
        pools[2]["current"] = json!(0);
    });
    let history: HistoryWorld = serde_json::from_value(value).expect("the spent wrapper reloads");
    (history, actor)
}

/// Reloads the wrapper after editing its serialized form.
fn reload(history: &HistoryWorld, edit: impl FnOnce(&mut Value)) -> HistoryWorld {
    let mut value = serde_json::to_value(history).expect("the wrapper serializes");
    edit(&mut value);
    serde_json::from_value(value).expect("the edited wrapper reloads")
}

/// Pool `current` values read from the world JSON, not from the API under
/// test (Reviewer gap 5).
fn pool_currents(history: &HistoryWorld, entity: EntityId) -> Vec<u32> {
    let value = serde_json::to_value(history.world()).expect("the world serializes");
    let key = serde_json::to_value(entity).expect("the id serializes");
    let entries = value["creatures"].as_array().expect("creatures list");
    let entry = entries
        .iter()
        .find(|entry| entry[0] == key)
        .expect("the entity holds a record");
    entry[1]["pools"]
        .as_array()
        .expect("pools list")
        .iter()
        .map(|pool| pool["current"].as_u64().expect("an unsigned current") as u32)
        .collect()
}

fn record_health(history: &HistoryWorld, entity: EntityId) -> u64 {
    let value = serde_json::to_value(history.world()).expect("the world serializes");
    let key = serde_json::to_value(entity).expect("the id serializes");
    let entries = value["creatures"].as_array().expect("creatures list");
    let entry = entries
        .iter()
        .find(|entry| entry[0] == key)
        .expect("the entity holds a record");
    entry[1]["health"].as_u64().expect("unsigned health")
}

/// The world JSON differs only under `creatures`.
fn assert_only_creatures_changed(before: &Value, after: &Value) {
    let before_object = before.as_object().expect("world object before");
    let after_object = after.as_object().expect("world object after");
    let keys: BTreeSet<&str> = before_object
        .keys()
        .chain(after_object.keys())
        .map(String::as_str)
        .collect();
    for key in keys {
        if key != "creatures" {
            assert_eq!(
                before.get(key),
                after.get(key),
                "world field {key} must not change"
            );
        }
    }
}

fn new_payloads(history: &HistoryWorld, cursor: u64) -> Vec<HistoryEvent> {
    history
        .read_after(cursor, 256)
        .expect("the new envelopes read")
        .into_iter()
        .map(|envelope| envelope.payload)
        .collect()
}

/// Applies one operation expected to be refused and proves the wrapper bytes,
/// hash, journal length and live world are byte-identical afterwards.
fn refused_atomic(
    history: &mut HistoryWorld,
    registry: &OperationRegistry,
    operation: &Operation,
) -> OperationRefusal {
    let bytes = serde_json::to_vec(history).expect("the wrapper serializes");
    let hash = history_hash(history);
    let pending = history.pending_len();
    let sequence = history.last_sequence();
    let live = serde_json::to_value(history.world()).expect("the world serializes");
    let refusal = history
        .apply_operation(registry, operation)
        .expect_err("the operation must be refused");
    assert_eq!(
        serde_json::to_vec(history).expect("the wrapper serializes"),
        bytes,
        "a refusal leaves the wrapper bytes unchanged"
    );
    assert_eq!(
        history_hash(history),
        hash,
        "a refusal leaves the history hash unchanged"
    );
    assert_eq!(
        history.pending_len(),
        pending,
        "a refusal appends no journal envelope"
    );
    assert_eq!(
        history.last_sequence(),
        sequence,
        "a refusal advances no sequence"
    );
    assert_eq!(
        serde_json::to_value(history.world()).expect("the world serializes"),
        live,
        "a refusal leaves the live world unchanged"
    );
    refusal
}

/// R1 `rest_take_fills_on_rest_pools` (R-3, R-4): the exact signature, the
/// journaled envelope, version 4, the JSON oracle and the creatures-only
/// change.
#[test]
fn r1_rest_take_fills_on_rest_pools() {
    let (mut history, actor) = spent();
    let builtins = OperationRegistry::builtins();
    assert_eq!(pool_currents(&history, actor), vec![0, 1, 0]);

    let signature = rest_signature();
    let before_world = serde_json::to_value(history.world()).expect("the world serializes");
    let before_tick = history.world().tick().get();
    let before_sequence = history.last_sequence();
    let before_pending = history.pending_len();

    assert_eq!(
        history.apply_operation(&builtins, &rest(actor, u(700))),
        Ok(Applied::Done)
    );

    assert_eq!(pool_currents(&history, actor), vec![4, 1, 0]);
    assert_eq!(history.last_sequence(), before_sequence + 1);
    assert_eq!(history.pending_len(), before_pending + 1);
    let payloads = new_payloads(&history, before_sequence);
    assert_eq!(payloads.len(), 1, "exactly one envelope is journaled");
    assert_eq!(
        payloads[0],
        HistoryEvent::Operation {
            id: "rest.take".to_owned(),
            actor,
            target: None,
            call: oracle_call(signature.clone(), &rest(actor, u(700))),
        }
    );
    assert_eq!(history.version(), 4);
    let after_world = serde_json::to_value(history.world()).expect("the world serializes");
    assert_only_creatures_changed(&before_world, &after_world);
    assert_ne!(
        before_world.get("creatures"),
        after_world.get("creatures"),
        "the refreshed record changes"
    );
    assert_eq!(history.world().tick().get(), before_tick, "no tick cost");
    assert_eq!(
        before_world.get("rng"),
        after_world.get("rng"),
        "no RNG change"
    );
    assert_eq!(
        before_world.get("combat"),
        after_world.get("combat"),
        "no clock change"
    );
    assert!(history.world().combat().is_none());

    // The second rest fills only pool 106.
    let middle_sequence = history.last_sequence();
    let middle_world = serde_json::to_value(history.world()).expect("the world serializes");
    assert_eq!(
        history.apply_operation(&builtins, &rest(actor, u(701))),
        Ok(Applied::Done)
    );
    assert_eq!(pool_currents(&history, actor), vec![4, 3, 0]);
    assert_eq!(history.last_sequence(), middle_sequence + 1);
    let payloads = new_payloads(&history, middle_sequence);
    assert_eq!(payloads.len(), 1);
    assert_eq!(
        payloads[0],
        HistoryEvent::Operation {
            id: "rest.take".to_owned(),
            actor,
            target: None,
            call: oracle_call(signature, &rest(actor, u(701))),
        }
    );
    assert_only_creatures_changed(
        &middle_world,
        &serde_json::to_value(history.world()).expect("the world serializes"),
    );
}

/// R2 `rest_refusals_are_step_4` (R-2): encounter, record-less, finished but
/// unreleased, and after `end_encounter`.
#[test]
fn r2_rest_refusals_are_step_4() {
    let builtins = OperationRegistry::builtins();

    let fixture = rest_fixture();
    let (mut history, ids) = fixture
        .start_history(1, EncounterMode::TurnBased)
        .expect("starts");
    let refusal = refused_atomic(&mut history, &builtins, &rest(ids[0], u(700)));
    assert_eq!(
        refusal,
        OperationRefusal::Precondition(HandlerRefusal::Rule("rest.in_encounter"))
    );
    assert_eq!(refusal.step(), 4);

    // Record-less during an encounter: in_encounter wins over no_record.
    let spawned = history.spawn(EntityMeta {}).expect("spawns");
    let refusal = refused_atomic(&mut history, &builtins, &rest(spawned, u(700)));
    assert_eq!(
        refusal,
        OperationRefusal::Precondition(HandlerRefusal::Rule("rest.in_encounter"))
    );
    assert_eq!(refusal.step(), 4);

    // No encounter and no record.
    let mut empty = HistoryWorld::new(7);
    let bare = empty.spawn(EntityMeta {}).expect("spawns");
    let refusal = refused_atomic(&mut empty, &builtins, &rest(bare, u(700)));
    assert_eq!(
        refusal,
        OperationRefusal::Precondition(HandlerRefusal::Rule("rest.no_record"))
    );
    assert_eq!(refusal.step(), 4);

    // Finished but not released: a lethal action journals `EncounterEnded`
    // while `world().combat()` is still `Some`.
    let mut killer = rest_fixture();
    support::rt::make_lethal(&mut killer, 1_000);
    let (mut history, ids) = killer
        .start_history(1, EncounterMode::TurnBased)
        .expect("starts");
    let active = history
        .world()
        .combat()
        .and_then(|state| state.active)
        .expect("a turn holder");
    let other = ids
        .iter()
        .copied()
        .find(|id| *id != active)
        .expect("a second combatant");
    let outcome = history.perform_action(&CombatAction::UseAbility {
        actor: active,
        ability: killer.ability,
        target: other,
    });
    assert!(matches!(outcome, Ok(Some(_))), "{outcome:?}");
    assert!(
        history.world().combat().is_some(),
        "the encounter is finished but not released"
    );
    let ended = history
        .read_after(0, 256)
        .expect("the journal reads")
        .iter()
        .any(|envelope| matches!(envelope.payload, HistoryEvent::EncounterEnded { .. }));
    assert!(ended, "the lethal action journals EncounterEnded");

    let survivor = active;
    let refusal = refused_atomic(&mut history, &builtins, &rest(survivor, u(700)));
    assert_eq!(
        refusal,
        OperationRefusal::Precondition(HandlerRefusal::Rule("rest.in_encounter"))
    );
    assert_eq!(refusal.step(), 4);

    history.end_encounter().expect("releases");
    assert!(history.world().combat().is_none());
    let result = history.apply_operation(&builtins, &rest(survivor, u(700)));
    if history.world().creatures().get(survivor).is_some() {
        assert_eq!(result, Ok(Applied::Done));
    } else {
        assert_eq!(
            result,
            Err(OperationRefusal::Precondition(HandlerRefusal::Rule(
                "rest.no_record"
            )))
        );
    }
}

/// R3 `rest_arguments_are_step_2` (R-1): missing, mistyped and forbidden target.
#[test]
fn r3_rest_arguments_are_step_2() {
    let (mut history, actor) = spent();
    let builtins = OperationRegistry::builtins();

    let refusal = refused_atomic(&mut history, &builtins, &op(REST_TAKE, actor, None, &[]));
    match &refusal {
        OperationRefusal::Arguments(error) => {
            assert_eq!(error.code, SignatureErrorCode::MissingArgument);
            assert_eq!(error.pointer, "/args/rest");
        }
        other => panic!("expected Arguments(MissingArgument), got {other:?}"),
    }
    assert_eq!(refusal.step(), 2);

    let refusal = refused_atomic(
        &mut history,
        &builtins,
        &op(REST_TAKE, actor, None, &[("rest", DataValue::Unsigned(7))]),
    );
    match &refusal {
        OperationRefusal::Arguments(error) => {
            assert_eq!(
                error.code,
                SignatureErrorCode::TypeMismatch {
                    expected: ValueType::ObjectRef,
                    actual: ValueType::Unsigned,
                }
            );
            assert_eq!(error.pointer, "/args/rest");
        }
        other => panic!("expected Arguments(TypeMismatch), got {other:?}"),
    }
    assert_eq!(refusal.step(), 2);

    let refusal = refused_atomic(
        &mut history,
        &builtins,
        &op(
            REST_TAKE,
            actor,
            Some(actor),
            &[("rest", DataValue::ObjectRef(u(700)))],
        ),
    );
    assert_eq!(refusal, OperationRefusal::Target);
    assert_eq!(refusal.step(), 2);
}

/// R4 `rest_is_a_builtin` (R-1): registration, signature, constant and engine
/// namespace.
#[test]
fn r4_rest_is_a_builtin() {
    let builtins = OperationRegistry::builtins();
    assert_eq!(REST_TAKE, "rest.take");
    assert!(builtins.ids().any(|id| id == REST_TAKE));
    assert_eq!(builtins.signature(REST_TAKE), Some(&rest_signature()));
    assert_eq!(
        OperationRegistry::new(
            u(900),
            vec![sig("rest.nap", vec![])],
            vec![bind("rest.nap")],
        )
        .expect_err("engine namespace"),
        RegistryError::EngineNamespace {
            id: "rest.nap".to_owned()
        }
    );
}

/// R5 `rest_edges` (R-2, R-3): a rest id no pool names succeeds unchanged and
/// journals; a dead record may rest and refreshes pool 105 only.
#[test]
fn r5_rest_edges() {
    let builtins = OperationRegistry::builtins();
    let signature = rest_signature();

    let (mut history, actor) = spent();
    let sequence = history.last_sequence();
    assert_eq!(pool_currents(&history, actor), vec![0, 1, 0]);
    assert_eq!(
        history.apply_operation(&builtins, &rest(actor, u(799))),
        Ok(Applied::Done)
    );
    assert_eq!(pool_currents(&history, actor), vec![0, 1, 0]);
    assert_eq!(history.last_sequence(), sequence + 1);
    let payloads = new_payloads(&history, sequence);
    assert_eq!(payloads.len(), 1);
    assert_eq!(
        payloads[0],
        HistoryEvent::Operation {
            id: "rest.take".to_owned(),
            actor,
            target: None,
            call: oracle_call(signature.clone(), &rest(actor, u(799))),
        }
    );

    let (history, actor) = spent();
    let mut dead = reload(&history, |value| {
        support::creature::edit_record(&mut value["world"], actor, |record| {
            record["health"] = json!(0);
        });
    });
    assert_eq!(record_health(&dead, actor), 0);
    let sequence = dead.last_sequence();
    assert_eq!(
        dead.apply_operation(&builtins, &rest(actor, u(700))),
        Ok(Applied::Done)
    );
    assert_eq!(pool_currents(&dead, actor), vec![4, 1, 0]);
    assert_eq!(record_health(&dead, actor), 0, "the dead stay dead");
    assert_eq!(dead.last_sequence(), sequence + 1);
    let payloads = new_payloads(&dead, sequence);
    assert_eq!(payloads.len(), 1);
    assert_eq!(
        payloads[0],
        HistoryEvent::Operation {
            id: "rest.take".to_owned(),
            actor,
            target: None,
            call: oracle_call(signature, &rest(actor, u(700))),
        }
    );
}

/// Reviewer gap 2 and R-3/R-4 atomic refusals: every refusal category leaves
/// the wrapper bytes, history hash and journal length unchanged.
#[test]
fn every_refusal_is_atomic_and_journals_nothing() {
    let builtins = OperationRegistry::builtins();

    // Test the exact refusal variants too, and that steps 2 and 4 append
    // nothing.
    let fixture = rest_fixture();
    let (mut in_encounter, ids) = fixture
        .start_history(1, EncounterMode::TurnBased)
        .expect("starts");
    let refusal = refused_atomic(&mut in_encounter, &builtins, &rest(ids[0], u(700)));
    assert_eq!(
        refusal,
        OperationRefusal::Precondition(HandlerRefusal::Rule("rest.in_encounter"))
    );
    assert_eq!(refusal.step(), 4);

    let mut empty = HistoryWorld::new(7);
    let bare = empty.spawn(EntityMeta {}).expect("spawns");
    let refusal = refused_atomic(&mut empty, &builtins, &rest(bare, u(700)));
    assert_eq!(
        refusal,
        OperationRefusal::Precondition(HandlerRefusal::Rule("rest.no_record"))
    );
    assert_eq!(refusal.step(), 4);

    let (mut history, actor) = spent();
    let refusal = refused_atomic(&mut history, &builtins, &op(REST_TAKE, actor, None, &[]));
    assert!(matches!(refusal, OperationRefusal::Arguments(_)));
    assert_eq!(refusal.step(), 2);

    let refusal = refused_atomic(
        &mut history,
        &builtins,
        &op(REST_TAKE, actor, None, &[("rest", DataValue::Unsigned(7))]),
    );
    assert!(matches!(refusal, OperationRefusal::Arguments(_)));
    assert_eq!(refusal.step(), 2);

    let refusal = refused_atomic(
        &mut history,
        &builtins,
        &op(
            REST_TAKE,
            actor,
            Some(actor),
            &[("rest", DataValue::ObjectRef(u(700)))],
        ),
    );
    assert_eq!(refusal, OperationRefusal::Target);
    assert_eq!(refusal.step(), 2);
}

/// Reviewer gap 3: an id that refreshes no pool still journals one
/// Operation, and an `OnTurnStart` pool is never refreshed by a rest.
#[test]
fn on_turn_start_pool_is_never_refreshed_by_any_rest() {
    let builtins = OperationRegistry::builtins();
    let (mut history, actor) = spent();
    assert_eq!(pool_currents(&history, actor)[2], 0);

    for id in [700_u128, 701, 799] {
        let sequence = history.last_sequence();
        assert_eq!(
            history.apply_operation(&builtins, &rest(actor, u(id))),
            Ok(Applied::Done),
            "rest id {id}"
        );
        assert_eq!(
            pool_currents(&history, actor)[2],
            0,
            "the OnTurnStart pool is untouched by rest id {id}"
        );
        assert_eq!(history.last_sequence(), sequence + 1);
        assert_eq!(new_payloads(&history, sequence).len(), 1);
    }
}

/// Reviewer gap 4: repeated rests with the same id are idempotent on
/// balances and journal two envelopes.
#[test]
fn repeated_rests_are_idempotent_and_journal_two_envelopes() {
    let builtins = OperationRegistry::builtins();
    let (mut history, actor) = spent();
    let sequence = history.last_sequence();
    let pending = history.pending_len();
    let call = oracle_call(rest_signature(), &rest(actor, u(700)));

    assert_eq!(
        history.apply_operation(&builtins, &rest(actor, u(700))),
        Ok(Applied::Done)
    );
    assert_eq!(pool_currents(&history, actor), vec![4, 1, 0]);
    assert_eq!(
        history.apply_operation(&builtins, &rest(actor, u(700))),
        Ok(Applied::Done)
    );
    assert_eq!(pool_currents(&history, actor), vec![4, 1, 0]);
    assert_eq!(history.last_sequence(), sequence + 2);
    assert_eq!(history.pending_len(), pending + 2);
    let payloads = new_payloads(&history, sequence);
    assert_eq!(
        payloads,
        [
            HistoryEvent::Operation {
                id: "rest.take".to_owned(),
                actor,
                target: None,
                call: call.clone(),
            },
            HistoryEvent::Operation {
                id: "rest.take".to_owned(),
                actor,
                target: None,
                call,
            },
        ]
    );
}

/// Reviewer gap 7: a record with every pool at maximum rests as `Ok(Done)`,
/// journals one Operation and changes no balance.
#[test]
fn all_max_record_rest_is_ok_and_journals() {
    let builtins = OperationRegistry::builtins();
    let (mut history, actor) = at_max();
    assert_eq!(pool_currents(&history, actor), vec![4, 3, 2]);
    let before_world = serde_json::to_value(history.world()).expect("the world serializes");
    let sequence = history.last_sequence();

    assert_eq!(
        history.apply_operation(&builtins, &rest(actor, u(700))),
        Ok(Applied::Done)
    );
    assert_eq!(pool_currents(&history, actor), vec![4, 3, 2]);
    assert_eq!(history.last_sequence(), sequence + 1);
    let payloads = new_payloads(&history, sequence);
    assert_eq!(payloads.len(), 1);
    assert_eq!(
        payloads[0],
        HistoryEvent::Operation {
            id: "rest.take".to_owned(),
            actor,
            target: None,
            call: oracle_call(rest_signature(), &rest(actor, u(700))),
        }
    );
    assert_eq!(
        serde_json::to_value(history.world()).expect("the world serializes"),
        before_world,
        "no balance or world change"
    );
}

/// Reviewer gap 8: the built-in ids are ascending with `rest.take` last; game
/// ids under `rest.` are `EngineNamespace`; the five built-ins count toward
/// `MAX_ACTION_SIGNATURES`.
#[test]
fn registry_ids_namespace_and_operation_limit() {
    let builtins = OperationRegistry::builtins();
    let ids: Vec<&str> = builtins.ids().collect();
    assert_eq!(ids.len(), 5, "the five built-ins");
    assert!(
        ids.windows(2).all(|pair| pair[0] < pair[1]),
        "ids are strictly ascending: {ids:?}"
    );
    assert_eq!(ids.last().copied(), Some(REST_TAKE));

    for id in ["rest.take", "rest.nap", "rest.anything"] {
        assert_eq!(
            OperationRegistry::new(u(900), vec![sig(id, vec![])], vec![bind(id)])
                .expect_err("engine namespace"),
            RegistryError::EngineNamespace { id: id.to_owned() },
            "id {id}"
        );
    }

    let build = |count: usize| {
        let names: Vec<String> = (0..count).map(|i| format!("game.op{i:05}")).collect();
        let signatures = names.iter().map(|id| sig(id, vec![])).collect();
        let handlers = names.iter().map(|id| bind(id)).collect();
        OperationRegistry::new(u(900), signatures, handlers)
    };
    let game_count = MAX_ACTION_SIGNATURES - 5;
    let full = build(game_count).expect("the five built-ins leave game_count slots");
    assert_eq!(full.ids().count(), MAX_ACTION_SIGNATURES);
    assert_eq!(
        build(game_count + 1).expect_err("one more exceeds the limit"),
        RegistryError::TooManyOperations
    );
}

/// Reviewer gap 9: step order pins which step-2 refusal wins, and a bad
/// argument on a record-less actor is `Arguments` not `rest.no_record`.
#[test]
fn step_order_arguments_before_target_and_record() {
    let builtins = OperationRegistry::builtins();
    let (mut history, actor) = spent();

    // Missing argument beats a forbidden target.
    let refusal = refused_atomic(
        &mut history,
        &builtins,
        &op(REST_TAKE, actor, Some(actor), &[]),
    );
    match &refusal {
        OperationRefusal::Arguments(error) => {
            assert_eq!(error.code, SignatureErrorCode::MissingArgument);
            assert_eq!(error.pointer, "/args/rest");
        }
        other => panic!("expected Arguments(MissingArgument), got {other:?}"),
    }
    assert_eq!(refusal.step(), 2);

    // A mistyped argument also beats a forbidden target.
    let refusal = refused_atomic(
        &mut history,
        &builtins,
        &op(
            REST_TAKE,
            actor,
            Some(actor),
            &[("rest", DataValue::Unsigned(7))],
        ),
    );
    match &refusal {
        OperationRefusal::Arguments(error) => {
            assert_eq!(
                error.code,
                SignatureErrorCode::TypeMismatch {
                    expected: ValueType::ObjectRef,
                    actual: ValueType::Unsigned,
                }
            );
            assert_eq!(error.pointer, "/args/rest");
        }
        other => panic!("expected Arguments(TypeMismatch), got {other:?}"),
    }
    assert_eq!(refusal.step(), 2);

    // A valid argument with a forbidden target is Target at step 2.
    let refusal = refused_atomic(
        &mut history,
        &builtins,
        &op(
            REST_TAKE,
            actor,
            Some(actor),
            &[("rest", DataValue::ObjectRef(u(700)))],
        ),
    );
    assert_eq!(refusal, OperationRefusal::Target);
    assert_eq!(refusal.step(), 2);

    // A record-less actor with a bad argument is step 2, not no_record.
    let mut empty = HistoryWorld::new(7);
    let bare = empty.spawn(EntityMeta {}).expect("spawns");
    let refusal = refused_atomic(
        &mut empty,
        &builtins,
        &op(REST_TAKE, bare, None, &[("rest", DataValue::Unsigned(7))]),
    );
    match &refusal {
        OperationRefusal::Arguments(error) => {
            assert_eq!(
                error.code,
                SignatureErrorCode::TypeMismatch {
                    expected: ValueType::ObjectRef,
                    actual: ValueType::Unsigned,
                }
            );
        }
        other => panic!("expected Arguments(TypeMismatch), got {other:?}"),
    }
    assert_eq!(refusal.step(), 2);
}

/// Reviewer gap 10: real-time and turn-based encounters both refuse at step
/// 4; after `end_encounter` a living combatant rests and its pools refresh.
#[test]
fn real_time_encounter_refuses_and_after_release_rest_refreshes() {
    let builtins = OperationRegistry::builtins();

    let mut real_time = rest_fixture();
    real_time.ruleset.round_ticks = Some(4);
    let (mut history, ids) = real_time
        .start_history(1, EncounterMode::RealTime)
        .expect("starts in real time");
    let refusal = refused_atomic(&mut history, &builtins, &rest(ids[0], u(700)));
    assert_eq!(
        refusal,
        OperationRefusal::Precondition(HandlerRefusal::Rule("rest.in_encounter"))
    );
    assert_eq!(refusal.step(), 4);

    let turn_based = rest_fixture();
    let (mut tb_history, tb_ids) = turn_based
        .start_history(1, EncounterMode::TurnBased)
        .expect("starts turn based");
    let refusal = refused_atomic(&mut tb_history, &builtins, &rest(tb_ids[0], u(700)));
    assert_eq!(
        refusal,
        OperationRefusal::Precondition(HandlerRefusal::Rule("rest.in_encounter"))
    );
    assert_eq!(refusal.step(), 4);

    history.end_encounter().expect("releases");
    assert!(history.world().combat().is_none());
    let survivor = ids
        .iter()
        .copied()
        .find(|id| {
            history
                .world()
                .creatures()
                .get(*id)
                .is_some_and(|record| !record.dead())
        })
        .expect("a living combatant has a record after release");

    let mut history = reload(&history, |value| {
        support::creature::edit_record(&mut value["world"], survivor, |record| {
            let pools = record["pools"].as_array_mut().expect("pools");
            pools[0]["current"] = json!(0);
            pools[1]["current"] = json!(1);
            pools[2]["current"] = json!(0);
        });
    });
    assert_eq!(pool_currents(&history, survivor), vec![0, 1, 0]);
    assert_eq!(
        history.apply_operation(&builtins, &rest(survivor, u(700))),
        Ok(Applied::Done)
    );
    assert_eq!(pool_currents(&history, survivor), vec![4, 1, 0]);
}
