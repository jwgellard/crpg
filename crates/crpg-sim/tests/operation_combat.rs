//! T182d: the combat built-ins, the adapter and `perform_action` through the
//! operation path (ADR-0039 A1.5; tasks/T182.md C-1..C-7). One test per
//! Behaviour item; the goldens (C1) are the existing golden tests, which now
//! pass through `apply_combat`, and C9 is `tests/operation_golden.rs`.

#[allow(dead_code)]
mod support;

#[allow(dead_code)]
#[path = "support/source_walk.rs"]
mod source_walk;

use std::collections::BTreeMap;
use std::path::Path;

use crpg_core::{EntityId, Ulid};
use crpg_data::{
    id_namespace, is_engine_namespace, ActionParameter, ActionSignature, DataValue,
    SignatureErrorCode, ValueType,
};
use crpg_sim::{
    history_hash, legal_actions, ActionOutcome, Applied, CombatAction, EncounterMode, EntityMeta,
    HandlerBinding, HandlerRefusal, HistoryError, HistoryWorld, Operation, OperationContext,
    OperationHandler, OperationRefusal, OperationRegistry, RegistryError, StoreSet, TargetRule,
    World, COMBAT_END_TURN, COMBAT_STOP, COMBAT_USE_ABILITY, MAX_HISTORY_EVENTS,
};
use support::rt::{capable, capable_trio, use_action};
use support::Fixture;

fn u(n: u128) -> Ulid {
    Ulid::from_u128(n)
}

/// The built-ins alone, `B` of the contract's Tests section.
fn builtins() -> OperationRegistry {
    OperationRegistry::builtins()
}

/// The wrapper's bytes and hash: "nothing committed" compares both.
fn snapshot(history: &HistoryWorld) -> (Vec<u8>, [u8; 32]) {
    (
        serde_json::to_vec(history).expect("the wrapper serializes"),
        history_hash(history),
    )
}

/// `perform_action`'s result as the operation path must report it.
type Direct = Result<Option<ActionOutcome>, HistoryError>;

/// Submits `action` to `x` by `perform_action` and to `y` by
/// `apply_operation`, asserts the results correspond one to one and that the
/// wrappers stay byte-identical; returns the direct result.
fn submit_pair(x: &mut HistoryWorld, y: &mut HistoryWorld, action: &CombatAction) -> Direct {
    let direct = x.perform_action(action);
    let routed = y.apply_operation(&builtins(), &action.to_operation());
    match (&direct, routed) {
        (Ok(outcome), Ok(Applied::Combat(routed))) => assert_eq!(outcome, &routed),
        (
            Err(HistoryError::Combat(error)),
            Err(OperationRefusal::Precondition(HandlerRefusal::Combat(routed))),
        ) => assert_eq!(error, &routed),
        (direct, routed) => panic!("{action:?}: direct {direct:?} but routed {routed:?}"),
    }
    assert_eq!(history_hash(x), history_hash(y), "{action:?}");
    assert_eq!(snapshot(x), snapshot(y), "{action:?}");
    direct
}

/// The combatants of a wrapper in `EntityId` order.
fn combatants(history: &HistoryWorld) -> Vec<EntityId> {
    history
        .world()
        .combatants()
        .iter()
        .map(|(id, _)| id)
        .collect()
}

/// C2 `perform_action_enters_as_an_operation` (C-4).
#[test]
fn perform_action_enters_as_an_operation() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let files = source_walk::module_files(&src, "history", source_walk::TestFiles::Exclude);
    let with_tracked: Vec<&str> = files
        .iter()
        .filter(|file| file.text.contains("perform_action_tracked("))
        .map(|file| file.path.as_str())
        .collect();
    assert_eq!(with_tracked, ["history/apply.rs"]);
    let world = files
        .iter()
        .find(|file| file.path == "history/world.rs")
        .expect("history/world.rs is walked");
    assert!(world.text.contains("apply_combat("));
}

/// C3 `combat_operations_match_perform_action` (C-3 to C-5, AT1), turn-based.
#[test]
fn combat_operations_match_perform_action_turn_based() {
    for seed in 1..=4 {
        let fixture = Fixture::standard();
        let (mut x, ids) = fixture
            .start_history(seed, EncounterMode::TurnBased)
            .expect("starts");
        let (mut y, _) = fixture
            .start_history(seed, EncounterMode::TurnBased)
            .expect("starts");
        assert_eq!(snapshot(&x), snapshot(&y));
        let (mut submissions, mut accepted, mut refused) = (0, 0, 0);
        while submissions < 40 {
            let Some(active) = x.world().combat().and_then(|state| state.active) else {
                break;
            };
            // An illegal EndTurn by a combatant that does not hold the turn.
            let idle = *ids.iter().find(|id| **id != active).expect("a second one");
            let illegal = submit_pair(&mut x, &mut y, &CombatAction::EndTurn { actor: idle });
            assert!(illegal.is_err(), "seed {seed}: an off-turn EndTurn");
            refused += 1;
            // The first legal action of the active actor.
            let first = legal_actions(x.world(), active)
                .expect("the active actor has options")
                .remove(0);
            let result = submit_pair(&mut x, &mut y, &first);
            assert!(result.is_ok(), "seed {seed}: a legal action");
            accepted += 1;
            submissions += 2;
        }
        assert!(accepted > 0 && refused > 0, "seed {seed}");
    }
}

/// C3 (real time): one standing order per living combatant, then `tick`.
#[test]
fn combat_operations_match_perform_action_real_time() {
    let fixture = capable(2);
    let (mut x, _) = fixture
        .start_history(1, EncounterMode::RealTime)
        .expect("starts");
    let (mut y, _) = fixture
        .start_history(1, EncounterMode::RealTime)
        .expect("starts");
    let (mut submissions, mut accepted) = (0, 0);
    for _ in 0..40 {
        if submissions >= 40 {
            break;
        }
        let mut progressed = false;
        for id in combatants(&x) {
            let Ok(options) = legal_actions(x.world(), id) else {
                continue;
            };
            let first = options[0];
            if submit_pair(&mut x, &mut y, &first).is_ok() {
                accepted += 1;
            }
            submissions += 1;
            progressed = true;
        }
        x.tick().expect("ticks");
        y.tick().expect("ticks");
        assert_eq!(snapshot(&x), snapshot(&y));
        if !progressed {
            break;
        }
    }
    assert!(accepted > 0, "at least one real-time order was accepted");
}

/// C4 `commit_refusals_map_one_to_one` (C-4, C-5).
#[test]
fn commit_refusals_map_one_to_one() {
    let fixture = Fixture::standard();
    let fill = || {
        let (mut history, ids) = fixture
            .start_history(1, EncounterMode::TurnBased)
            .expect("starts");
        while history.pending_len() < MAX_HISTORY_EVENTS {
            history.spawn(EntityMeta {}).expect("a spawn fits");
        }
        (history, ids)
    };
    let (mut direct, _) = fill();
    let (mut routed, _) = fill();
    let active = direct
        .world()
        .combat()
        .and_then(|state| state.active)
        .expect("a turn holder");
    let action = legal_actions(direct.world(), active)
        .expect("options")
        .remove(0);
    let before = (snapshot(&direct), snapshot(&routed));

    assert_eq!(
        direct.perform_action(&action),
        Err(HistoryError::EventLimit)
    );
    assert_eq!(
        routed.apply_operation(&builtins(), &action.to_operation()),
        Err(OperationRefusal::Commit(HistoryError::EventLimit))
    );
    assert_eq!((snapshot(&direct), snapshot(&routed)), before);
}

/// C5 `builtins_are_registered_exactly` (C-1).
#[test]
fn builtins_are_registered_exactly() {
    let b = builtins();
    let ids: Vec<&str> = b.ids().collect();
    for id in [COMBAT_USE_ABILITY, COMBAT_END_TURN, COMBAT_STOP] {
        assert!(ids.contains(&id), "{id}");
    }
    assert!(
        ids.iter()
            .all(|id| id_namespace(id).is_some_and(is_engine_namespace)),
        "{ids:?}"
    );
    assert_eq!(b.signature(COMBAT_END_TURN).unwrap().parameters, []);
    assert_eq!(b.signature(COMBAT_STOP).unwrap().parameters, []);
    assert_eq!(
        b.signature(COMBAT_USE_ABILITY).unwrap(),
        &ActionSignature {
            action_id: COMBAT_USE_ABILITY.into(),
            parameters: vec![ActionParameter {
                name: "ability".into(),
                value_type: ValueType::ObjectRef,
                required: true,
            }],
        }
    );

    let mut world = World::new(0);
    let (a, c) = (world.spawn(EntityMeta {}), world.spawn(EntityMeta {}));
    let ability = || BTreeMap::from([("ability".to_owned(), DataValue::ObjectRef(u(5)))]);
    let op = |id: &str, target, args| Operation {
        id: id.into(),
        actor: a,
        target,
        args,
    };
    // `combat.use_ability` needs a target.
    assert_eq!(
        b.admit(&op(COMBAT_USE_ABILITY, None, ability())),
        Err(OperationRefusal::Target)
    );
    // Its `ability` must be an object reference.
    let text = BTreeMap::from([("ability".to_owned(), DataValue::Text("x".into()))]);
    match b.admit(&op(COMBAT_USE_ABILITY, Some(c), text)) {
        Err(OperationRefusal::Arguments(error)) => assert_eq!(
            error.code,
            SignatureErrorCode::TypeMismatch {
                expected: ValueType::ObjectRef,
                actual: ValueType::Text
            }
        ),
        other => panic!("expected Arguments, got {other:?}"),
    }
    // `combat.end_turn` and `combat.stop` forbid a target.
    for id in [COMBAT_END_TURN, COMBAT_STOP] {
        assert_eq!(
            b.admit(&op(id, Some(c), BTreeMap::new())),
            Err(OperationRefusal::Target),
            "{id}"
        );
        assert_eq!(b.admit(&op(id, None, BTreeMap::new())), Ok(()), "{id}");
    }
    assert_eq!(b.admit(&op(COMBAT_USE_ABILITY, Some(c), ability())), Ok(()));

    // A game cannot register a built-in id.
    fn ok_pre(_: &World, _: &Operation) -> Result<(), HandlerRefusal> {
        Ok(())
    }
    fn ok_run(_: &mut OperationContext<'_>, _: &Operation) -> Result<(), HandlerRefusal> {
        Ok(())
    }
    let refused = OperationRegistry::new(
        u(900),
        vec![ActionSignature {
            action_id: COMBAT_USE_ABILITY.into(),
            parameters: vec![],
        }],
        vec![HandlerBinding {
            id: COMBAT_USE_ABILITY.into(),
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
            id: COMBAT_USE_ABILITY.into()
        }
    );
}

/// C6 `the_adapter_round_trips` (C-2).
#[test]
fn the_adapter_round_trips() {
    let mut world = World::new(0);
    let (a, b) = (world.spawn(EntityMeta {}), world.spawn(EntityMeta {}));
    let registry = builtins();
    let use_ability = CombatAction::UseAbility {
        actor: a,
        ability: u(5),
        target: b,
    };
    assert_eq!(
        use_ability.to_operation(),
        Operation {
            id: COMBAT_USE_ABILITY.into(),
            actor: a,
            target: Some(b),
            args: BTreeMap::from([("ability".to_owned(), DataValue::ObjectRef(u(5)))]),
        }
    );
    assert_eq!(
        CombatAction::EndTurn { actor: a }.to_operation(),
        Operation {
            id: COMBAT_END_TURN.into(),
            actor: a,
            target: None,
            args: BTreeMap::new(),
        }
    );
    assert_eq!(
        CombatAction::Stop { actor: a }.to_operation(),
        Operation {
            id: COMBAT_STOP.into(),
            actor: a,
            target: None,
            args: BTreeMap::new(),
        }
    );
    for action in [
        use_ability,
        CombatAction::EndTurn { actor: a },
        CombatAction::Stop { actor: a },
    ] {
        assert_eq!(registry.admit(&action.to_operation()), Ok(()), "{action:?}");
    }
}

/// C7 `a_combat_action_match_has_three_arms` (C-6, AT2a): no wildcard, so a
/// fourth variant would not compile.
#[test]
fn a_combat_action_match_has_three_arms() {
    fn arm(action: CombatAction) -> u8 {
        match action {
            CombatAction::UseAbility { .. } => 1,
            CombatAction::EndTurn { .. } => 2,
            CombatAction::Stop { .. } => 3,
        }
    }
    let mut world = World::new(0);
    let a = world.spawn(EntityMeta {});
    assert_eq!(
        [
            arm(CombatAction::UseAbility {
                actor: a,
                ability: u(1),
                target: a
            }),
            arm(CombatAction::EndTurn { actor: a }),
            arm(CombatAction::Stop { actor: a }),
        ],
        [1, 2, 3]
    );
}

/// C8 `combatants_without_transforms_resolve_operations` (AT7).
#[test]
fn combatants_without_transforms_resolve_operations() {
    let fixture = Fixture::standard();
    let (mut tb, ids) = fixture
        .start_history(1, EncounterMode::TurnBased)
        .expect("starts");
    assert!(tb.world().transforms().is_empty());
    let active = tb.world().combat().and_then(|s| s.active).expect("a head");
    let other = *ids.iter().find(|id| **id != active).expect("the other");
    let attack = use_action(active, fixture.ability, other).to_operation();
    assert!(matches!(
        tb.apply_operation(&builtins(), &attack),
        Ok(Applied::Combat(Some(_)))
    ));
    let head = tb.world().combat().and_then(|s| s.active).expect("a head");
    assert_eq!(
        tb.apply_operation(
            &builtins(),
            &CombatAction::EndTurn { actor: head }.to_operation()
        ),
        Ok(Applied::Combat(None))
    );
    assert!(tb.world().transforms().is_empty());

    let rt_fixture = capable(2);
    let (mut rt, ids) = rt_fixture
        .start_history(1, EncounterMode::RealTime)
        .expect("starts");
    assert!(rt.world().transforms().is_empty());
    let order = use_action(ids[0], rt_fixture.ability, ids[1]).to_operation();
    assert_eq!(
        rt.apply_operation(&builtins(), &order),
        Ok(Applied::Combat(None))
    );
    let stop = CombatAction::Stop { actor: ids[0] }.to_operation();
    assert_eq!(
        rt.apply_operation(&builtins(), &stop),
        Ok(Applied::Combat(None))
    );
    assert!(rt.world().transforms().is_empty());
}

/// C10 `stop_and_end_turn_match_perform_action` (C-5).
#[test]
fn stop_and_end_turn_match_perform_action() {
    let fixture = capable_trio(4);
    let (mut x, ids) = fixture
        .start_history(5, EncounterMode::RealTime)
        .expect("starts");
    let (mut y, _) = fixture
        .start_history(5, EncounterMode::RealTime)
        .expect("starts");
    let (a, b) = (ids[0], ids[1]);
    for action in [
        use_action(a, fixture.ability, b),
        CombatAction::Stop { actor: a },
        CombatAction::Stop { actor: a },
    ] {
        assert!(submit_pair(&mut x, &mut y, &action).is_ok(), "{action:?}");
    }

    let standard = Fixture::standard();
    let (mut x, ids) = standard
        .start_history(1, EncounterMode::TurnBased)
        .expect("starts");
    let (mut y, _) = standard
        .start_history(1, EncounterMode::TurnBased)
        .expect("starts");
    let holds_end_turn = |history: &HistoryWorld, id: EntityId| {
        legal_actions(history.world(), id)
            .is_ok_and(|options| options.contains(&CombatAction::EndTurn { actor: id }))
    };
    let holder = *ids
        .iter()
        .find(|id| holds_end_turn(&x, **id))
        .expect("one combatant may end its turn");
    let idle = *ids
        .iter()
        .find(|id| !holds_end_turn(&x, **id))
        .expect("one combatant may not");
    assert!(submit_pair(&mut x, &mut y, &CombatAction::EndTurn { actor: holder }).is_ok());
    // After the accepted turn end, a combatant that does not hold the turn
    // is refused.
    let off_turn = *ids
        .iter()
        .find(|id| !holds_end_turn(&x, **id))
        .expect("one combatant does not hold the turn");
    assert_ne!(holder, idle);
    assert!(submit_pair(&mut x, &mut y, &CombatAction::EndTurn { actor: off_turn }).is_err());
}
