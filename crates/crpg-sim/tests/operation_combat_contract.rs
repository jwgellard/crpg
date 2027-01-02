//! Two-keys contract tests for T182d (ADR-0039 F0b combat built-ins).
//!
//! Written from `tasks/T182.md` (T182d Interface, Behaviour C-1 to C-6,
//! Readings 7, 8, 10, 11, 13, 16, 17, 18, the shared interface and the Errors
//! table) through the public `crpg-sim` API only.

#[allow(dead_code)]
mod support;

use std::collections::BTreeMap;

use crpg_core::Ulid;
use crpg_data::{
    ActionCall, ActionParameter, ActionSignature, ActionSignatureStore, DataValue, DefenseWire,
    SignatureErrorCode, ValueType, MAX_ACTION_SIGNATURES,
};
use crpg_sim::{
    history_hash, Applied, CombatAction, CombatError, EncounterMode, EntityMeta, HandlerBinding,
    HandlerRefusal, HistoryError, HistoryEvent, HistoryWorld, Operation, OperationContext,
    OperationHandler, OperationRefusal, OperationRegistry, RegistryError, StoreSet, TargetRule,
    World, COMBAT_END_TURN, COMBAT_RELEASE, COMBAT_STOP, COMBAT_USE_ABILITY, MAX_HISTORY_EVENTS,
    REST_TAKE,
};
use support::rt::{self, use_action};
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

fn ok_pre(_: &World, _: &Operation) -> Result<(), HandlerRefusal> {
    Ok(())
}

fn ok_run(_: &mut OperationContext<'_>, _: &Operation) -> Result<(), HandlerRefusal> {
    Ok(())
}

fn handler() -> OperationHandler {
    OperationHandler {
        target: TargetRule::Forbidden,
        changes: StoreSet::EMPTY,
        precondition: ok_pre,
        run: ok_run,
    }
}

fn bind(id: &str, handler: OperationHandler) -> HandlerBinding {
    HandlerBinding {
        id: id.to_owned(),
        handler,
    }
}

fn game_registry(count: usize) -> Result<OperationRegistry, RegistryError> {
    let ids: Vec<String> = (0..count)
        .map(|index| format!("game.n{index:04}"))
        .collect();
    let signatures = ids.iter().map(|id| sig(id, vec![])).collect();
    let handlers = ids.iter().map(|id| bind(id, handler())).collect();
    OperationRegistry::new(u(900), signatures, handlers)
}

/// Reads every retained journal payload in order.
fn payloads(history: &HistoryWorld) -> Vec<HistoryEvent> {
    let mut out = Vec::new();
    let mut cursor = history.acknowledged();
    loop {
        let page = history.read_after(cursor, 256).expect("journal page reads");
        if page.is_empty() {
            break;
        }
        cursor = page[page.len() - 1].seq;
        out.extend(page.into_iter().map(|envelope| envelope.payload));
    }
    out
}

/// Complete wrapper bytes, world bytes, hash, pending count and last sequence.
fn unchanged_snapshot(history: &HistoryWorld) -> (Vec<u8>, Vec<u8>, [u8; 32], usize, u64) {
    (
        serde_json::to_vec(history).expect("the wrapper serializes"),
        serde_json::to_vec(history.world()).expect("the world serializes"),
        history_hash(history),
        history.pending_len(),
        history.last_sequence(),
    )
}

fn refused(
    history: &mut HistoryWorld,
    registry: &OperationRegistry,
    operation: &Operation,
) -> OperationRefusal {
    let before = unchanged_snapshot(history);
    let refusal = history
        .apply_operation(registry, operation)
        .expect_err("the operation must be refused");
    assert_eq!(
        unchanged_snapshot(history),
        before,
        "a refusal commits nothing"
    );
    refusal
}

fn assert_worlds_equal(x: &HistoryWorld, y: &HistoryWorld, label: &str) {
    assert_eq!(
        serde_json::to_vec(x.world()).expect("x world serializes"),
        serde_json::to_vec(y.world()).expect("y world serializes"),
        "{label}: world bytes"
    );
    assert_eq!(
        serde_json::to_vec(x).expect("x wrapper serializes"),
        serde_json::to_vec(y).expect("y wrapper serializes"),
        "{label}: wrapper bytes"
    );
    assert_eq!(history_hash(x), history_hash(y), "{label}: history hash");
    assert_eq!(x.version(), y.version(), "{label}: history version");
    assert_eq!(payloads(x), payloads(y), "{label}: journals");
}

/// Submits `action` to `x` by `perform_action` and to `y` by
/// `apply_operation`, asserting the C-4/C-5 pair mapping and equal results.
fn assert_pair(
    x: &mut HistoryWorld,
    y: &mut HistoryWorld,
    registry: &OperationRegistry,
    action: &CombatAction,
    label: &str,
) {
    let expected = x.perform_action(action);
    let actual = y.apply_operation(registry, &action.to_operation());
    match (&expected, &actual) {
        (Ok(Some(xo)), Ok(Applied::Combat(Some(yo)))) => {
            assert_eq!(xo, yo, "{label}: outcome");
        }
        (Ok(None), Ok(Applied::Combat(None))) => {}
        (Err(HistoryError::Combat(xe)), Err(refusal)) => match refusal {
            OperationRefusal::Precondition(HandlerRefusal::Combat(ye)) => {
                assert_eq!(refusal.step(), 4, "{label}: precondition step");
                assert_eq!(xe, ye, "{label}: precondition error");
            }
            OperationRefusal::Run(HandlerRefusal::Combat(ye)) => {
                assert_eq!(refusal.step(), 5, "{label}: run step");
                assert_eq!(xe, ye, "{label}: run error");
            }
            other => panic!("{label}: unexpected refusal {other:?} for {expected:?}"),
        },
        (
            Err(HistoryError::EventLimit),
            Err(refusal @ OperationRefusal::Commit(HistoryError::EventLimit)),
        ) => {
            assert_eq!(refusal.step(), 7, "{label}: commit step");
        }
        (xr, yr) => panic!("{label}: perform {xr:?} vs apply {yr:?}"),
    }
    assert_worlds_equal(x, y, label);
}

/// C-2 adapter, C-1 signatures and target rules.
#[test]
fn c1_combat_actions_round_trip() {
    let fixture = Fixture::standard();
    let (history, ids) = fixture
        .start_history(1, EncounterMode::TurnBased)
        .expect("starts");
    let (a, b) = (ids[0], ids[1]);
    let ability = fixture.ability;

    let use_attack = CombatAction::UseAbility {
        actor: b,
        ability,
        target: a,
    };
    let use_op = use_attack.to_operation();
    assert_eq!(COMBAT_USE_ABILITY, "combat.use_ability");
    assert_eq!(COMBAT_END_TURN, "combat.end_turn");
    assert_eq!(COMBAT_STOP, "combat.stop");
    let ability_args = BTreeMap::from([("ability".to_owned(), DataValue::ObjectRef(ability))]);
    assert_eq!(
        use_op,
        Operation {
            id: COMBAT_USE_ABILITY.to_owned(),
            actor: b,
            target: Some(a),
            args: ability_args.clone(),
        }
    );
    assert_eq!(
        use_op.call(),
        ActionCall {
            action_id: COMBAT_USE_ABILITY.to_owned(),
            args: ability_args,
        }
    );

    let end_op = CombatAction::EndTurn { actor: b }.to_operation();
    assert_eq!(
        end_op,
        Operation {
            id: COMBAT_END_TURN.to_owned(),
            actor: b,
            target: None,
            args: BTreeMap::new(),
        }
    );
    assert_eq!(
        end_op.call(),
        ActionCall {
            action_id: COMBAT_END_TURN.to_owned(),
            args: BTreeMap::new(),
        }
    );

    let stop_op = CombatAction::Stop { actor: b }.to_operation();
    assert_eq!(
        stop_op,
        Operation {
            id: COMBAT_STOP.to_owned(),
            actor: b,
            target: None,
            args: BTreeMap::new(),
        }
    );
    assert_eq!(
        stop_op.call(),
        ActionCall {
            action_id: COMBAT_STOP.to_owned(),
            args: BTreeMap::new(),
        }
    );

    let registry = OperationRegistry::builtins();
    assert_eq!(
        registry.signature(COMBAT_USE_ABILITY),
        Some(&sig(
            COMBAT_USE_ABILITY,
            vec![param("ability", ValueType::ObjectRef)]
        ))
    );
    assert_eq!(
        registry.signature(COMBAT_END_TURN),
        Some(&sig(COMBAT_END_TURN, vec![]))
    );
    assert_eq!(
        registry.signature(COMBAT_STOP),
        Some(&sig(COMBAT_STOP, vec![]))
    );
    assert_eq!(registry.admit(&use_op), Ok(()));
    assert_eq!(registry.admit(&end_op), Ok(()));
    assert_eq!(registry.admit(&stop_op), Ok(()));

    let missing_target = Operation {
        id: COMBAT_USE_ABILITY.to_owned(),
        actor: b,
        target: None,
        args: use_op.args.clone(),
    };
    let refusal = registry
        .admit(&missing_target)
        .expect_err("target required");
    assert_eq!(refusal, OperationRefusal::Target);
    assert_eq!(refusal.step(), 2);
    let targeted_end = Operation {
        id: COMBAT_END_TURN.to_owned(),
        actor: b,
        target: Some(a),
        args: BTreeMap::new(),
    };
    let refusal = registry.admit(&targeted_end).expect_err("target forbidden");
    assert_eq!(refusal, OperationRefusal::Target);
    assert_eq!(refusal.step(), 2);

    // The inverse bridge (`CombatVerb::action`) is exercised through apply:
    // each adapter operation must resolve to the same action as perform_action.
    let (mut x, x_ids) = fixture
        .start_history(1, EncounterMode::TurnBased)
        .expect("x starts");
    let (mut y, y_ids) = fixture
        .start_history(1, EncounterMode::TurnBased)
        .expect("y starts");
    assert_eq!(x_ids, y_ids);
    let (xa, xb) = (x_ids[0], x_ids[1]);
    assert_pair(
        &mut x,
        &mut y,
        &registry,
        &use_action(xb, ability, xa),
        "use_ability",
    );
    assert_pair(
        &mut x,
        &mut y,
        &registry,
        &CombatAction::EndTurn { actor: xa },
        "end_turn",
    );

    let rt_fixture = rt::capable(4);
    let (mut rx, r_ids) = rt_fixture
        .start_history(1, EncounterMode::RealTime)
        .expect("rt x starts");
    let (mut ry, ry_ids) = rt_fixture
        .start_history(1, EncounterMode::RealTime)
        .expect("rt y starts");
    assert_eq!(r_ids, ry_ids);
    assert_pair(
        &mut rx,
        &mut ry,
        &registry,
        &CombatAction::Stop { actor: r_ids[0] },
        "stop",
    );
    assert_eq!(
        payloads(&history).len(),
        3,
        "the setup wrapper was untouched"
    );
}

/// C-3/C-4/C-5: TB accepted action, refusal, and accepted EndTurn agree.
#[test]
fn c2_perform_action_and_apply_operation_agree_turn_based() {
    let fixture = Fixture::standard();
    let (mut x, ids) = fixture
        .start_history(1, EncounterMode::TurnBased)
        .expect("x starts");
    let (mut y, y_ids) = fixture
        .start_history(1, EncounterMode::TurnBased)
        .expect("y starts");
    assert_eq!(ids, y_ids);
    let (a, b) = (ids[0], ids[1]);
    let registry = OperationRegistry::builtins();

    assert_pair(
        &mut x,
        &mut y,
        &registry,
        &use_action(b, fixture.ability, a),
        "tb accepted use_ability",
    );
    let after_use = vec![
        HistoryEvent::Spawned { entity: a },
        HistoryEvent::Spawned { entity: b },
        HistoryEvent::TurnStarted { actor: b, round: 0 },
        HistoryEvent::ActionResolved {
            actor: b,
            target: a,
            ability: fixture.ability,
            outcome: "failure".to_owned(),
            damage: 0,
        },
        HistoryEvent::TurnStarted { actor: a, round: 0 },
    ];
    assert_eq!(payloads(&x), after_use, "exact accepted journal");

    let before_refusal = unchanged_snapshot(&x);
    assert_pair(
        &mut x,
        &mut y,
        &registry,
        &use_action(b, fixture.ability, a),
        "tb out_of_turn precondition",
    );
    assert_eq!(payloads(&x), after_use, "a refusal journals nothing");
    assert_eq!(unchanged_snapshot(&x), before_refusal);

    assert_pair(
        &mut x,
        &mut y,
        &registry,
        &CombatAction::EndTurn { actor: a },
        "tb accepted end_turn",
    );
    let mut after_end = after_use;
    after_end.push(HistoryEvent::TurnStarted { actor: b, round: 1 });
    assert_eq!(
        payloads(&x),
        after_end,
        "EndTurn journals only the turn start"
    );
}

/// C-3/C-4/C-5: RT accepted orders and WrongMode refusal agree.
#[test]
fn c3_perform_action_and_apply_operation_agree_real_time() {
    let fixture = rt::capable(4);
    let (mut x, ids) = fixture
        .start_history(1, EncounterMode::RealTime)
        .expect("x starts");
    let (mut y, y_ids) = fixture
        .start_history(1, EncounterMode::RealTime)
        .expect("y starts");
    assert_eq!(ids, y_ids);
    let (a, b) = (ids[0], ids[1]);
    let registry = OperationRegistry::builtins();
    let initial = vec![
        HistoryEvent::Spawned { entity: a },
        HistoryEvent::Spawned { entity: b },
    ];
    assert_eq!(payloads(&x), initial, "RT start journals only Spawned");

    assert_pair(
        &mut x,
        &mut y,
        &registry,
        &use_action(a, fixture.ability, b),
        "rt accepted use_ability",
    );
    assert_eq!(payloads(&x), initial, "order setting journals nothing");
    assert_pair(
        &mut x,
        &mut y,
        &registry,
        &CombatAction::Stop { actor: a },
        "rt accepted stop",
    );
    assert_pair(
        &mut x,
        &mut y,
        &registry,
        &CombatAction::Stop { actor: a },
        "rt second stop no-op",
    );
    assert_pair(
        &mut x,
        &mut y,
        &registry,
        &CombatAction::EndTurn { actor: a },
        "rt end_turn wrong_mode precondition",
    );
    assert_eq!(payloads(&x), initial, "no RT built-in journaled an event");

    let (mut probe, probe_ids) = fixture
        .start_history(1, EncounterMode::RealTime)
        .expect("probe starts");
    let refusal = refused(
        &mut probe,
        &registry,
        &CombatAction::EndTurn {
            actor: probe_ids[0],
        }
        .to_operation(),
    );
    assert_eq!(
        refusal,
        OperationRefusal::Precondition(HandlerRefusal::Combat(CombatError::WrongMode {
            mode: EncounterMode::RealTime,
        }))
    );
    assert_eq!(refusal.step(), 4);
}

/// C-1: game ids in `combat.`, ids order, signatures and builtins identity.
#[test]
fn c5_game_combat_namespace_and_builtins_order() {
    for id in [COMBAT_USE_ABILITY, "combat.custom"] {
        let error =
            OperationRegistry::new(u(900), vec![sig(id, vec![])], vec![bind(id, handler())])
                .expect_err("a game id in combat. is refused");
        assert_eq!(error, RegistryError::EngineNamespace { id: id.to_owned() });
        assert_eq!(error.to_string(), "EngineNamespace at operation_registry");
    }

    let builtins = OperationRegistry::builtins();
    assert_eq!(builtins.ids().count(), 6);
    let game = OperationRegistry::new(
        u(900),
        vec![sig("test.ping", vec![])],
        vec![bind("test.ping", handler())],
    )
    .expect("the game registry builds");
    let ids: Vec<&str> = game.ids().collect();
    assert_eq!(
        ids,
        vec![
            "area.travel",
            COMBAT_END_TURN,
            COMBAT_RELEASE,
            COMBAT_STOP,
            COMBAT_USE_ABILITY,
            REST_TAKE,
            "test.ping"
        ]
    );

    assert_eq!(
        builtins.signature(COMBAT_END_TURN),
        Some(&sig(COMBAT_END_TURN, vec![]))
    );
    assert_eq!(
        builtins.signature(COMBAT_STOP),
        Some(&sig(COMBAT_STOP, vec![]))
    );
    assert_eq!(
        builtins.signature(COMBAT_USE_ABILITY),
        Some(&sig(
            COMBAT_USE_ABILITY,
            vec![param("ability", ValueType::ObjectRef)]
        ))
    );
    assert_eq!(builtins.identity().bundle, u(0));
    let oracle = ActionSignatureStore::new(
        u(0),
        vec![
            sig("area.travel", vec![param("to", ValueType::ObjectRef)]),
            sig(COMBAT_END_TURN, vec![]),
            sig(COMBAT_RELEASE, vec![]),
            sig(COMBAT_STOP, vec![]),
            sig(
                COMBAT_USE_ABILITY,
                vec![param("ability", ValueType::ObjectRef)],
            ),
            sig(REST_TAKE, vec![param("rest", ValueType::ObjectRef)]),
        ],
    )
    .expect("the built-in signature store builds");
    assert_eq!(builtins.identity(), oracle.identity());
}

/// Precedence: validation step 4 beats a full-journal commit step 7, and an
/// earlier validation failure beats an action-pool insufficiency.
#[test]
fn c6_precedence_reports_the_earlier_step() {
    let fixture = Fixture::standard();
    let (mut full, ids) = fixture
        .start_history(1, EncounterMode::TurnBased)
        .expect("starts");
    let (a, b) = (ids[0], ids[1]);
    while full.pending_len() < MAX_HISTORY_EVENTS {
        full.spawn(EntityMeta {}).expect("the journal fills");
    }
    assert_eq!(full.pending_len(), MAX_HISTORY_EVENTS);
    let registry = OperationRegistry::builtins();
    let illegal = use_action(a, fixture.ability, b);
    let refusal = refused(&mut full, &registry, &illegal.to_operation());
    assert_eq!(
        refusal,
        OperationRefusal::Precondition(HandlerRefusal::Combat(CombatError::OutOfTurn {
            actor: a,
            active: Some(b),
        }))
    );
    assert_eq!(refusal.step(), 4, "step 4 beats the full-journal step 7");

    let mut nonending = Fixture::standard();
    nonending
        .abilities
        .get_mut(&nonending.ability)
        .expect("the standard ability exists")
        .ends_turn = false;
    let (mut history, ids) = nonending
        .start_history(1, EncounterMode::TurnBased)
        .expect("starts");
    let (a, b) = (ids[0], ids[1]);
    let spend = use_action(b, nonending.ability, a);
    assert!(matches!(
        history.apply_operation(&registry, &spend.to_operation()),
        Ok(Applied::Combat(Some(_)))
    ));
    let exhausted = use_action(b, nonending.ability, a);
    let refusal = refused(&mut history, &registry, &exhausted.to_operation());
    assert_eq!(
        refusal,
        OperationRefusal::Precondition(HandlerRefusal::Combat(CombatError::InsufficientAction {
            pool: u(105),
            cost: 1,
            current: 0,
        }))
    );
    assert_eq!(refusal.step(), 4);

    let unknown = use_action(b, u(999), a);
    let refusal = refused(&mut history, &registry, &unknown.to_operation());
    assert_eq!(
        refusal,
        OperationRefusal::Precondition(HandlerRefusal::Combat(CombatError::UnknownAbility {
            ability: u(999),
        }))
    );
    assert_eq!(
        refusal.step(),
        4,
        "an earlier validation failure beats the out-of-budget error"
    );
}

/// Reading 7/8: a TargetStat stat interned inside the action is a declared
/// combat change; both paths succeed with equal bytes and hash.
#[test]
fn c7_target_stat_interner_is_a_declared_combat_change() {
    let mut fixture = Fixture::standard();
    fixture
        .abilities
        .get_mut(&fixture.ability)
        .expect("the standard ability exists")
        .defense = DefenseWire::TargetStat {
        stat: "beta".to_owned(),
    };
    let (mut x, ids) = fixture
        .start_history(5, EncounterMode::TurnBased)
        .expect("x starts");
    let (mut y, y_ids) = fixture
        .start_history(5, EncounterMode::TurnBased)
        .expect("y starts");
    assert_eq!(ids, y_ids);
    let (a, b) = (ids[0], ids[1]);
    let before = serde_json::to_value(x.world()).expect("world serializes");
    let stats_before = before
        .get("interners")
        .and_then(|interners| interners.get("stats"))
        .cloned()
        .unwrap_or(serde_json::Value::Null);
    assert!(
        !stats_before
            .as_array()
            .map(|items| items.iter().any(|item| item == "beta"))
            .unwrap_or(false),
        "beta must not already be interned: {stats_before}"
    );

    let action = use_action(b, fixture.ability, a);
    let expected = x.perform_action(&action).expect("perform succeeds");
    let actual = y.apply_operation(&OperationRegistry::builtins(), &action.to_operation());
    match (&expected, &actual) {
        (Some(xo), Ok(Applied::Combat(Some(yo)))) => assert_eq!(xo, yo, "outcome"),
        other => panic!("expected accepted UseAbility, got {other:?}"),
    }
    let after = serde_json::to_value(x.world()).expect("world serializes");
    assert_eq!(
        after["interners"]["stats"],
        serde_json::json!(["beta"]),
        "resolve_use interned the target-stat name"
    );
    assert_worlds_equal(&x, &y, "target-stat interning");
}

/// C-5: distinct combat causes map to Precondition(Combat(e)) at step 4.
#[test]
fn c8_combat_refusals_map_to_precondition_step_four() {
    let registry = OperationRegistry::builtins();
    let fixture = Fixture::standard();
    let (mut history, ids) = fixture
        .start_history(1, EncounterMode::TurnBased)
        .expect("starts");
    let (a, b) = (ids[0], ids[1]);

    let unknown = use_action(b, u(999), a);
    let refusal = refused(&mut history, &registry, &unknown.to_operation());
    assert_eq!(
        refusal,
        OperationRefusal::Precondition(HandlerRefusal::Combat(CombatError::UnknownAbility {
            ability: u(999),
        }))
    );
    assert_eq!(refusal.step(), 4);

    let off_turn = use_action(a, fixture.ability, b);
    let refusal = refused(&mut history, &registry, &off_turn.to_operation());
    assert_eq!(
        refusal,
        OperationRefusal::Precondition(HandlerRefusal::Combat(CombatError::OutOfTurn {
            actor: a,
            active: Some(b),
        }))
    );
    assert_eq!(refusal.step(), 4);

    let mut lethal = Fixture::standard();
    rt::make_lethal(&mut lethal, 99);
    let (mut dead, ids) = lethal
        .start_history(1, EncounterMode::TurnBased)
        .expect("starts");
    let (da, db) = (ids[0], ids[1]);
    let kill = use_action(db, lethal.ability, da);
    assert!(matches!(
        dead.apply_operation(&registry, &kill.to_operation()),
        Ok(Applied::Combat(Some(_)))
    ));
    let refusal = refused(&mut dead, &registry, &kill.to_operation());
    assert_eq!(
        refusal,
        OperationRefusal::Precondition(HandlerRefusal::Combat(CombatError::DeadTarget {
            target: da,
        }))
    );
    assert_eq!(refusal.step(), 4);

    let rt_fixture = rt::capable(4);
    let (mut rt_history, rt_ids) = rt_fixture
        .start_history(1, EncounterMode::RealTime)
        .expect("rt starts");
    let end = CombatAction::EndTurn { actor: rt_ids[0] };
    let refusal = refused(&mut rt_history, &registry, &end.to_operation());
    assert_eq!(
        refusal,
        OperationRefusal::Precondition(HandlerRefusal::Combat(CombatError::WrongMode {
            mode: EncounterMode::RealTime,
        }))
    );
    assert_eq!(refusal.step(), 4);
}

/// C-4 and Reading 8: EventLimit is atomic, and a successful combat built-in
/// journals no HistoryEvent::Operation inside the exact legacy sequence.
#[test]
fn c9_event_limit_is_atomic_and_no_operation_envelope() {
    let fixture = Fixture::standard();
    let (mut x, ids) = fixture
        .start_history(1, EncounterMode::TurnBased)
        .expect("x starts");
    let (a, b) = (ids[0], ids[1]);
    while x.pending_len() < MAX_HISTORY_EVENTS {
        x.spawn(EntityMeta {}).expect("the journal fills");
    }
    assert_eq!(x.pending_len(), MAX_HISTORY_EVENTS);
    let serialized = serde_json::to_vec(&x).expect("the wrapper serializes");
    let mut y: HistoryWorld =
        serde_json::from_slice(&serialized).expect("the equal full wrapper loads");
    assert_eq!(payloads(&x), payloads(&y));
    assert_eq!(unchanged_snapshot(&x), unchanged_snapshot(&y));
    let registry = OperationRegistry::builtins();
    let legal = use_action(b, fixture.ability, a);
    let x_before = unchanged_snapshot(&x);
    let y_before = unchanged_snapshot(&y);

    assert_eq!(x.perform_action(&legal), Err(HistoryError::EventLimit));
    let refusal = y
        .apply_operation(&registry, &legal.to_operation())
        .expect_err("a full journal refuses combat at commit");
    assert_eq!(refusal, OperationRefusal::Commit(HistoryError::EventLimit));
    assert_eq!(refusal.step(), 7);
    assert_eq!(unchanged_snapshot(&x), x_before, "perform Action atomic");
    assert_eq!(unchanged_snapshot(&y), y_before, "applyOperation atomic");
    assert_eq!(unchanged_snapshot(&x), unchanged_snapshot(&y));

    let fixture = Fixture::standard();
    let (mut history, ids) = fixture
        .start_history(1, EncounterMode::TurnBased)
        .expect("starts");
    let (a, b) = (ids[0], ids[1]);
    let before_events = payloads(&history);
    let mark = before_events.len();
    let version_before = history.version();
    let applied = history
        .apply_operation(&registry, &use_action(b, fixture.ability, a).to_operation())
        .expect("the combat action succeeds");
    assert!(matches!(applied, Applied::Combat(Some(_))));
    assert_eq!(
        history.version(),
        version_before,
        "no Operation upgraded it"
    );
    let after_events = payloads(&history);
    assert_eq!(&after_events[..mark], before_events.as_slice());
    assert_eq!(
        &after_events[mark..],
        &[
            HistoryEvent::ActionResolved {
                actor: b,
                target: a,
                ability: fixture.ability,
                outcome: "failure".to_owned(),
                damage: 0,
            },
            HistoryEvent::TurnStarted { actor: a, round: 0 },
        ],
        "the exact legacy event sequence, with no Operation envelope"
    );
    assert!(
        after_events
            .iter()
            .all(|event| !matches!(event, HistoryEvent::Operation { .. })),
        "a combat built-in journals no Operation event"
    );
}

/// C-1: the built-ins count toward MAX_ACTION_SIGNATURES; ids are ascending.
#[test]
fn c10_builtins_count_toward_the_signature_limit() {
    let builtins = OperationRegistry::builtins();
    let ids: Vec<&str> = builtins.ids().collect();
    assert_eq!(
        ids,
        vec![
            "area.travel",
            COMBAT_END_TURN,
            COMBAT_RELEASE,
            COMBAT_STOP,
            COMBAT_USE_ABILITY,
            REST_TAKE
        ]
    );
    assert_eq!(
        ids,
        vec![
            "area.travel",
            "combat.end_turn",
            "combat.release",
            "combat.stop",
            "combat.use_ability",
            "rest.take"
        ]
    );
    assert!(ids.windows(2).all(|pair| pair[0] < pair[1]));

    let fit = MAX_ACTION_SIGNATURES - ids.len();
    assert_eq!(fit, MAX_ACTION_SIGNATURES - 6);
    let full = game_registry(fit).expect("MAX minus the built-ins fits");
    assert_eq!(full.ids().count(), MAX_ACTION_SIGNATURES);
    assert_eq!(
        game_registry(fit + 1).expect_err("one over the limit is refused"),
        RegistryError::TooManyOperations
    );
    assert_eq!(
        game_registry(MAX_ACTION_SIGNATURES)
            .expect_err("a game set that fits only without the built-ins is refused"),
        RegistryError::TooManyOperations
    );
}

/// One-sided step-2 refusals through apply_operation leave the wrapper alone.
#[test]
fn c11_one_sided_admit_refusals_on_combat_ids() {
    let fixture = Fixture::standard();
    let (mut history, ids) = fixture
        .start_history(1, EncounterMode::TurnBased)
        .expect("starts");
    let (a, b) = (ids[0], ids[1]);
    let registry = OperationRegistry::builtins();
    let before = unchanged_snapshot(&history);

    let missing = Operation {
        id: COMBAT_USE_ABILITY.to_owned(),
        actor: b,
        target: Some(a),
        args: BTreeMap::new(),
    };
    let refusal = refused(&mut history, &registry, &missing);
    assert_eq!(refusal.step(), 2);
    assert_eq!(refusal.to_string(), "Arguments at operation/2");
    match &refusal {
        OperationRefusal::Arguments(error) => {
            assert_eq!(error.code, SignatureErrorCode::MissingArgument);
            assert_eq!(error.pointer, "/args/ability");
        }
        other => panic!("expected Arguments(MissingArgument), got {other:?}"),
    }
    assert_eq!(unchanged_snapshot(&history), before);

    let wrong_type = Operation {
        id: COMBAT_USE_ABILITY.to_owned(),
        actor: b,
        target: Some(a),
        args: BTreeMap::from([(
            "ability".to_owned(),
            DataValue::Text("not an object ref".to_owned()),
        )]),
    };
    let refusal = refused(&mut history, &registry, &wrong_type);
    assert_eq!(refusal.step(), 2);
    assert_eq!(refusal.to_string(), "Arguments at operation/2");
    match &refusal {
        OperationRefusal::Arguments(error) => {
            assert_eq!(
                error.code,
                SignatureErrorCode::TypeMismatch {
                    expected: ValueType::ObjectRef,
                    actual: ValueType::Text,
                }
            );
            assert_eq!(error.pointer, "/args/ability");
        }
        other => panic!("expected Arguments(TypeMismatch), got {other:?}"),
    }
    assert_eq!(unchanged_snapshot(&history), before);

    let targeted_end = Operation {
        id: COMBAT_END_TURN.to_owned(),
        actor: b,
        target: Some(a),
        args: BTreeMap::new(),
    };
    let refusal = refused(&mut history, &registry, &targeted_end);
    assert_eq!(refusal, OperationRefusal::Target);
    assert_eq!(refusal.step(), 2);
    assert_eq!(refusal.to_string(), "Target at operation/2");
    assert_eq!(unchanged_snapshot(&history), before);
}
