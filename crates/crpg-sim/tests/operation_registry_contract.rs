//! Two-keys contract tests for T182b (ADR-0039 F0b, operation steps 1-2).
//!
//! Written from the contract text (`tasks/T182.md`, T182b Interface,
//! Behaviour G-1 to G-6, Tests G1-G7 and the Errors table) through the public
//! `crpg-sim` API only. Test names carry the item they prove.

use std::collections::BTreeMap;
use std::error::Error;

use crpg_core::{EntityId, Ulid};
use crpg_data::{
    ActionCall, ActionParameter, ActionSignature, ActionSignatureStore, DataValue, SignatureError,
    SignatureErrorCode, ValueType, MAX_ACTION_SIGNATURES,
};
use crpg_sim::{
    CombatError, EntityMeta, HandlerBinding, HandlerRefusal, HistoryError, Operation,
    OperationContext, OperationHandler, OperationRefusal, OperationRegistry, RegistryError, Scope,
    Store, StoreSet, TargetRule, World, MAX_OPERATION_CALL_BYTES, MAX_OPERATION_UNITS,
};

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

fn handler_with(target: TargetRule, changes: StoreSet) -> OperationHandler {
    OperationHandler {
        target,
        changes,
        precondition: ok_pre,
        run: ok_run,
    }
}

fn h(changes: StoreSet) -> OperationHandler {
    handler_with(TargetRule::Forbidden, changes)
}

fn bind(id: &str, handler: OperationHandler) -> HandlerBinding {
    HandlerBinding {
        id: id.to_owned(),
        handler,
    }
}

fn reg(
    signatures: Vec<ActionSignature>,
    handlers: Vec<HandlerBinding>,
) -> Result<OperationRegistry, RegistryError> {
    OperationRegistry::new(u(900), signatures, handlers)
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

fn actor_and_other() -> (EntityId, EntityId) {
    let mut world = World::new(0);
    let actor = world.spawn(EntityMeta {});
    let other = world.spawn(EntityMeta {});
    (actor, other)
}

fn simple_registry(id: &str, target: TargetRule) -> OperationRegistry {
    reg(
        vec![sig(id, vec![])],
        vec![bind(id, handler_with(target, StoreSet::EMPTY))],
    )
    .expect("valid registry")
}

fn oracle_call(signature: ActionSignature, operation: &Operation) -> String {
    let store = ActionSignatureStore::new(u(0), vec![signature]).expect("oracle store");
    let bytes = store
        .write_call(store.identity(), &operation.call())
        .expect("oracle write");
    String::from_utf8(bytes).expect("oracle call is UTF-8")
}

fn duplicate_parameter_error() -> SignatureError {
    ActionSignatureStore::new(
        u(0),
        vec![sig(
            "test.bad",
            vec![param("x", ValueType::Bool), param("x", ValueType::Bool)],
        )],
    )
    .expect_err("duplicate parameter must fail")
}

fn assert_signature_source(error: &dyn Error, expected: &SignatureError) {
    let source = error.source().expect("a SignatureError source");
    let actual = source
        .downcast_ref::<SignatureError>()
        .expect("source is a SignatureError");
    assert_eq!(actual.code, expected.code);
    assert_eq!(actual.pointer, expected.pointer);
    assert_eq!(actual.to_string(), expected.to_string());
}

/// G1 (G-4 (1), AT18): the id grammar is checked before any lookup.
#[test]
fn g1_bad_ids_are_refused_before_lookup() {
    let registry = simple_registry("test.ping", TargetRule::Forbidden);
    let (actor, _other) = actor_and_other();

    let id_65 = format!("{}.{}", "a".repeat(32), "b".repeat(32));
    assert_eq!(id_65.len(), 65);
    let id_64 = format!("{}.{}", "a".repeat(31), "b".repeat(32));
    assert_eq!(id_64.len(), 64);

    for bad in ["rest take", "resttake", "Rest.take", id_65.as_str()] {
        let refusal = registry
            .admit(&op(bad, actor, None, &[]))
            .expect_err("bad id must be refused");
        assert_eq!(refusal, OperationRefusal::BadOperationId, "id {bad:?}");
        assert_eq!(refusal.step(), 1, "id {bad:?} fails at step 1");
    }

    for unknown in ["test.pong", id_64.as_str()] {
        let refusal = registry
            .admit(&op(unknown, actor, None, &[]))
            .expect_err("unknown id must be refused");
        assert_eq!(
            refusal,
            OperationRefusal::UnknownOperation,
            "id {unknown:?}"
        );
        assert_eq!(refusal.step(), 1, "id {unknown:?} fails at step 1");
    }

    assert_eq!(registry.admit(&op("test.ping", actor, None, &[])), Ok(()));
}

/// G2 (G-2, AT19): every registry fault has its own error, and first failure wins.
#[test]
fn g2_each_registry_fault_has_its_own_error() {
    // Duplicate: two signatures with one binding.
    assert_eq!(
        reg(
            vec![sig("game.a", vec![]), sig("game.a", vec![])],
            vec![bind("game.a", h(StoreSet::EMPTY))],
        )
        .expect_err("duplicate signature"),
        RegistryError::DuplicateId {
            id: "game.a".to_owned()
        }
    );

    // Duplicate: one signature with two bindings.
    assert_eq!(
        reg(
            vec![sig("game.a", vec![])],
            vec![
                bind("game.a", h(StoreSet::EMPTY)),
                bind("game.a", h(StoreSet::EMPTY)),
            ],
        )
        .expect_err("duplicate binding"),
        RegistryError::DuplicateId {
            id: "game.a".to_owned()
        }
    );

    // Handler without signature.
    assert_eq!(
        reg(vec![], vec![bind("game.a", h(StoreSet::EMPTY))])
            .expect_err("handler without signature"),
        RegistryError::HandlerWithoutSignature {
            id: "game.a".to_owned()
        }
    );

    // Signature without handler.
    assert_eq!(
        reg(vec![sig("game.a", vec![])], vec![]).expect_err("signature without handler"),
        RegistryError::SignatureWithoutHandler {
            id: "game.a".to_owned()
        }
    );

    // Engine namespace.
    assert_eq!(
        reg(
            vec![sig("rest.nap", vec![])],
            vec![bind("rest.nap", h(StoreSet::EMPTY))],
        )
        .expect_err("engine namespace"),
        RegistryError::EngineNamespace {
            id: "rest.nap".to_owned()
        }
    );

    // Bad signature id.
    assert_eq!(
        reg(
            vec![sig("Game.a", vec![])],
            vec![bind("Game.a", h(StoreSet::EMPTY))],
        )
        .expect_err("bad signature id"),
        RegistryError::BadOperationId {
            id: "Game.a".to_owned()
        }
    );

    // Bad handler id (a valid signature id is present).
    assert_eq!(
        reg(
            vec![sig("game.a", vec![])],
            vec![
                bind("game.a", h(StoreSet::EMPTY)),
                bind("Game.b", h(StoreSet::EMPTY)),
            ],
        )
        .expect_err("bad handler id"),
        RegistryError::BadOperationId {
            id: "Game.b".to_owned()
        }
    );

    // The signature store rejects a duplicate parameter declaration.
    match reg(
        vec![sig(
            "game.a",
            vec![param("x", ValueType::Bool), param("x", ValueType::Bool)],
        )],
        vec![bind("game.a", h(StoreSet::EMPTY))],
    )
    .expect_err("duplicate parameter")
    {
        RegistryError::Signature(error) => {
            assert_eq!(error.code, SignatureErrorCode::DuplicateParameter);
            assert_eq!(error.pointer, "/actions/game.a/parameters/x");
        }
        other => panic!("expected Signature(DuplicateParameter), got {other:?}"),
    }

    // Too many operations: n + 1 fails, n succeeds.
    let empty = reg(vec![], vec![]).expect("empty registry");
    let builtins = empty.ids().count();
    let n = MAX_ACTION_SIGNATURES - builtins;
    let build = |count: usize| {
        let ids: Vec<String> = (0..count)
            .map(|index| format!("test.op{index:04}"))
            .collect();
        let signatures = ids.iter().map(|id| sig(id, vec![])).collect();
        let handlers = ids.iter().map(|id| bind(id, h(StoreSet::EMPTY))).collect();
        reg(signatures, handlers)
    };
    let full = build(n).expect("n operations fit");
    assert_eq!(full.ids().count(), MAX_ACTION_SIGNATURES);
    assert_eq!(
        build(n + 1).expect_err("n + 1 operations overflow"),
        RegistryError::TooManyOperations
    );

    // Precedence: bad id beats engine namespace.
    assert_eq!(
        reg(
            vec![sig("Rest.nap", vec![])],
            vec![bind("Rest.nap", h(StoreSet::EMPTY))],
        )
        .expect_err("bad and engine id"),
        RegistryError::BadOperationId {
            id: "Rest.nap".to_owned()
        }
    );

    // Precedence: engine namespace beats duplicate.
    assert_eq!(
        reg(
            vec![sig("rest.nap", vec![]), sig("rest.nap", vec![])],
            vec![
                bind("rest.nap", h(StoreSet::EMPTY)),
                bind("rest.nap", h(StoreSet::EMPTY)),
            ],
        )
        .expect_err("engine id twice"),
        RegistryError::EngineNamespace {
            id: "rest.nap".to_owned()
        }
    );

    // Precedence: duplicate beats a handler without a signature.
    assert_eq!(
        reg(
            vec![sig("game.a", vec![]), sig("game.a", vec![])],
            vec![
                bind("game.a", h(StoreSet::EMPTY)),
                bind("game.b", h(StoreSet::EMPTY)),
            ],
        )
        .expect_err("duplicate plus handler-only"),
        RegistryError::DuplicateId {
            id: "game.a".to_owned()
        }
    );

    // Precedence: handler without signature beats signature without handler.
    assert_eq!(
        reg(
            vec![sig("game.a", vec![])],
            vec![bind("game.b", h(StoreSet::EMPTY))],
        )
        .expect_err("handler-only plus signature-only"),
        RegistryError::HandlerWithoutSignature {
            id: "game.b".to_owned()
        }
    );

    // Lexical order: signatures are scanned in input order and the lexically
    // first duplicate wins.
    assert_eq!(
        reg(
            vec![
                sig("game.b", vec![]),
                sig("game.b", vec![]),
                sig("game.a", vec![]),
                sig("game.a", vec![]),
            ],
            vec![
                bind("game.a", h(StoreSet::EMPTY)),
                bind("game.b", h(StoreSet::EMPTY)),
            ],
        )
        .expect_err("lexical duplicate among signatures"),
        RegistryError::DuplicateId {
            id: "game.a".to_owned()
        }
    );

    // Signatures are before handlers: a signature duplicate wins over a
    // lexically smaller handler duplicate.
    assert_eq!(
        reg(
            vec![sig("game.c", vec![]), sig("game.c", vec![])],
            vec![
                bind("game.c", h(StoreSet::EMPTY)),
                bind("game.b", h(StoreSet::EMPTY)),
                bind("game.b", h(StoreSet::EMPTY)),
            ],
        )
        .expect_err("signature duplicate before handler duplicate"),
        RegistryError::DuplicateId {
            id: "game.c".to_owned()
        }
    );

    // Lexically first handler without signature.
    assert_eq!(
        reg(
            vec![],
            vec![
                bind("game.c", h(StoreSet::EMPTY)),
                bind("game.b", h(StoreSet::EMPTY)),
            ],
        )
        .expect_err("lexical handler without signature"),
        RegistryError::HandlerWithoutSignature {
            id: "game.b".to_owned()
        }
    );

    // Lexically first signature without handler.
    assert_eq!(
        reg(vec![sig("game.c", vec![]), sig("game.b", vec![])], vec![],)
            .expect_err("lexical signature without handler"),
        RegistryError::SignatureWithoutHandler {
            id: "game.b".to_owned()
        }
    );
}

/// G3 (G-4 (3)-(5)): arguments, call size and target are checked in order.
#[test]
fn g3_arguments_are_step_2() {
    let (actor, other) = actor_and_other();

    let give = reg(
        vec![sig("test.give", vec![param("item", ValueType::ObjectRef)])],
        vec![bind("test.give", h(StoreSet::EMPTY))],
    )
    .expect("give registry");

    match give
        .admit(&op("test.give", actor, None, &[]))
        .expect_err("missing item")
    {
        OperationRefusal::Arguments(error) => {
            assert_eq!(error.code, SignatureErrorCode::MissingArgument);
            assert_eq!(error.pointer, "/args/item");
        }
        other => panic!("expected Arguments(MissingArgument), got {other:?}"),
    }

    match give
        .admit(&op(
            "test.give",
            actor,
            None,
            &[("item", DataValue::Text("x".to_owned()))],
        ))
        .expect_err("wrong item type")
    {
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
        other => panic!("expected Arguments(TypeMismatch), got {other:?}"),
    }

    match give
        .admit(&op(
            "test.give",
            actor,
            None,
            &[
                ("item", DataValue::ObjectRef(u(5))),
                ("y", DataValue::Bool(true)),
            ],
        ))
        .expect_err("extra argument")
    {
        OperationRefusal::Arguments(error) => {
            assert_eq!(error.code, SignatureErrorCode::ExtraArgument);
            assert_eq!(error.pointer, "/args/y");
        }
        other => panic!("expected Arguments(ExtraArgument), got {other:?}"),
    }

    // Call-size boundary, measured by the independent crpg-data encoder.
    assert_eq!(MAX_OPERATION_CALL_BYTES, 4096);
    let say_signature = sig("test.say", vec![param("text", ValueType::Text)]);
    let say = reg(
        vec![say_signature.clone()],
        vec![bind("test.say", h(StoreSet::EMPTY))],
    )
    .expect("say registry");
    let empty = op(
        "test.say",
        actor,
        None,
        &[("text", DataValue::Text(String::new()))],
    );
    let l0 = oracle_call(say_signature.clone(), &empty).len();
    let fit = "a".repeat(4096 - l0);
    let over = "a".repeat(4097 - l0);
    let fit_op = op("test.say", actor, None, &[("text", DataValue::Text(fit))]);
    let over_op = op("test.say", actor, None, &[("text", DataValue::Text(over))]);
    assert_eq!(oracle_call(say_signature.clone(), &fit_op).len(), 4096);
    assert_eq!(oracle_call(say_signature, &over_op).len(), 4097);
    assert_eq!(say.admit(&fit_op), Ok(()));
    let refusal = say.admit(&over_op).expect_err("oversized call");
    assert_eq!(refusal, OperationRefusal::CallTooLarge);
    assert_eq!(refusal.step(), 2);

    // Target matrix.
    let forbidden = simple_registry("test.forbid", TargetRule::Forbidden);
    assert_eq!(
        forbidden.admit(&op("test.forbid", actor, Some(other), &[])),
        Err(OperationRefusal::Target)
    );
    assert_eq!(
        forbidden.admit(&op("test.forbid", actor, None, &[])),
        Ok(())
    );

    let required = simple_registry("test.require", TargetRule::Required);
    assert_eq!(
        required.admit(&op("test.require", actor, None, &[])),
        Err(OperationRefusal::Target)
    );
    assert_eq!(
        required.admit(&op("test.require", actor, Some(other), &[])),
        Ok(())
    );

    let optional = simple_registry("test.option", TargetRule::Optional);
    assert_eq!(optional.admit(&op("test.option", actor, None, &[])), Ok(()));
    assert_eq!(
        optional.admit(&op("test.option", actor, Some(other), &[])),
        Ok(())
    );

    // Missing argument beats a bad target.
    match give
        .admit(&op("test.give", actor, Some(other), &[]))
        .expect_err("missing argument and bad target")
    {
        OperationRefusal::Arguments(error) => {
            assert_eq!(error.code, SignatureErrorCode::MissingArgument);
            assert_eq!(error.pointer, "/args/item");
        }
        other => panic!("expected Arguments(MissingArgument), got {other:?}"),
    }

    // Size beats target: the over-long text with a forbidden target is size.
    assert_eq!(
        say.admit(&op(
            "test.say",
            actor,
            Some(other),
            &[("text", DataValue::Text("a".repeat(4097 - l0)))],
        )),
        Err(OperationRefusal::CallTooLarge)
    );
}

/// G4 (G-3): registry accessors come from the store and ids are ascending.
#[test]
fn g4_registry_accessors() {
    let declared = sig("test.ping", vec![]);
    let first = reg(
        vec![declared.clone()],
        vec![bind("test.ping", h(StoreSet::EMPTY))],
    )
    .expect("first registry");
    let second = reg(
        vec![declared.clone()],
        vec![bind("test.ping", h(StoreSet::EMPTY))],
    )
    .expect("second registry");
    assert_eq!(first.identity(), second.identity());
    assert_eq!(first.identity().bundle, u(900));
    assert_eq!(first.signature("test.ping"), Some(&declared));

    let ordered = reg(
        vec![sig("test.b", vec![]), sig("test.a", vec![])],
        vec![
            bind("test.b", h(StoreSet::EMPTY)),
            bind("test.a", h(StoreSet::EMPTY)),
        ],
    )
    .expect("ordered registry");
    let actual: Vec<String> = ordered.ids().map(str::to_owned).collect();
    let empty = reg(vec![], vec![]).expect("empty registry");
    let mut expected: Vec<String> = empty.ids().map(str::to_owned).collect();
    expected.push("test.a".to_owned());
    expected.push("test.b".to_owned());
    expected.sort();
    assert_eq!(actual, expected);
    assert!(actual.windows(2).all(|pair| pair[0] < pair[1]));
}

/// G5 (G-5): store declaration order, scopes, and bit membership.
#[test]
fn g5_stores_and_scopes() {
    let expected = [
        Store::Entities,
        Store::Transforms,
        Store::Timeline,
        Store::Rng,
        Store::Tick,
        Store::Combatants,
        Store::Combat,
        Store::Interners,
        Store::Area,
        Store::Creatures,
        Store::Movers,
        Store::Nav,
        Store::Continuations,
        Store::Dialogues,
        Store::Quests,
        Store::CampaignVariables,
    ];
    assert_eq!(Store::ALL, expected);

    let scopes = [
        (Store::Entities, Scope::Area),
        (Store::Transforms, Scope::Area),
        (Store::Timeline, Scope::Encounter),
        (Store::Rng, Scope::Area),
        (Store::Tick, Scope::Area),
        (Store::Combatants, Scope::Encounter),
        (Store::Combat, Scope::Encounter),
        (Store::Interners, Scope::Area),
        (Store::Area, Scope::Area),
        (Store::Creatures, Scope::Area),
        (Store::Movers, Scope::Area),
        (Store::Nav, Scope::Area),
        (Store::Continuations, Scope::Area),
        (Store::Dialogues, Scope::Area),
        (Store::Quests, Scope::Campaign),
        (Store::CampaignVariables, Scope::Campaign),
    ];
    for (store, expected_scope) in scopes {
        assert_eq!(store.scope(), expected_scope, "scope of {store:?}");
    }

    assert!(StoreSet::EMPTY.with(Store::Quests).contains(Store::Quests));
    assert!(!StoreSet::EMPTY
        .with(Store::Quests)
        .contains(Store::Entities));
    assert!(!StoreSet::EMPTY.contains(Store::Quests));

    for (index, store) in Store::ALL.into_iter().enumerate() {
        let set = StoreSet::EMPTY.with(store);
        for (other_index, other) in Store::ALL.into_iter().enumerate() {
            assert_eq!(
                set.contains(other),
                index == other_index,
                "{store:?} set wrongly reports {other:?}"
            );
        }
        assert_eq!(set.with(store), set, "with {store:?} is idempotent");
    }
}

/// G6 (G-6, Errors): every step, Display text, and source chain.
#[test]
fn g6_refusal_steps_and_texts() {
    // RegistryError::<V>.
    let error = RegistryError::TooManyOperations;
    assert_eq!(error.to_string(), "TooManyOperations at operation_registry");
    assert!(error.source().is_none());

    let error = RegistryError::BadOperationId {
        id: "Game.a".to_owned(),
    };
    assert_eq!(error.to_string(), "BadOperationId at operation_registry");
    assert!(error.source().is_none());

    let error = RegistryError::EngineNamespace {
        id: "rest.nap".to_owned(),
    };
    assert_eq!(error.to_string(), "EngineNamespace at operation_registry");
    assert!(error.source().is_none());

    let error = RegistryError::DuplicateId {
        id: "game.a".to_owned(),
    };
    assert_eq!(error.to_string(), "DuplicateId at operation_registry");
    assert!(error.source().is_none());

    let error = RegistryError::HandlerWithoutSignature {
        id: "game.a".to_owned(),
    };
    assert_eq!(
        error.to_string(),
        "HandlerWithoutSignature at operation_registry"
    );
    assert!(error.source().is_none());

    let error = RegistryError::SignatureWithoutHandler {
        id: "game.a".to_owned(),
    };
    assert_eq!(
        error.to_string(),
        "SignatureWithoutHandler at operation_registry"
    );
    assert!(error.source().is_none());

    let expected_signature = duplicate_parameter_error();
    let error = RegistryError::Signature(duplicate_parameter_error());
    assert_eq!(error.to_string(), "Signature at operation_registry");
    assert_signature_source(&error, &expected_signature);

    // HandlerRefusal.
    let combat = HandlerRefusal::Combat(CombatError::NoEncounter);
    assert_eq!(combat.to_string(), "NoEncounter at combat");
    assert_eq!(
        combat
            .source()
            .and_then(|source| source.downcast_ref::<CombatError>()),
        Some(&CombatError::NoEncounter)
    );

    let rule = HandlerRefusal::Rule("rest.in_encounter");
    assert_eq!(rule.to_string(), "Rule at operation: rest.in_encounter");
    assert!(rule.source().is_none());

    let budget = HandlerRefusal::Budget;
    assert_eq!(budget.to_string(), "Budget at operation");
    assert!(budget.source().is_none());

    // OperationRefusal: every variant's step and Display.
    let refusal = OperationRefusal::BadOperationId;
    assert_eq!(refusal.step(), 1);
    assert_eq!(refusal.to_string(), "BadOperationId at operation/1");
    assert!(refusal.source().is_none());

    let refusal = OperationRefusal::UnknownOperation;
    assert_eq!(refusal.step(), 1);
    assert_eq!(refusal.to_string(), "UnknownOperation at operation/1");
    assert!(refusal.source().is_none());

    let expected_signature = duplicate_parameter_error();
    let refusal = OperationRefusal::Arguments(duplicate_parameter_error());
    assert_eq!(refusal.step(), 2);
    assert_eq!(refusal.to_string(), "Arguments at operation/2");
    assert_signature_source(&refusal, &expected_signature);

    let refusal = OperationRefusal::CallTooLarge;
    assert_eq!(refusal.step(), 2);
    assert_eq!(refusal.to_string(), "CallTooLarge at operation/2");
    assert!(refusal.source().is_none());

    let refusal = OperationRefusal::Target;
    assert_eq!(refusal.step(), 2);
    assert_eq!(refusal.to_string(), "Target at operation/2");
    assert!(refusal.source().is_none());

    let handler = HandlerRefusal::Rule("rest.in_encounter");
    let expected_handler = HandlerRefusal::Rule("rest.in_encounter");
    let refusal = OperationRefusal::Precondition(handler);
    assert_eq!(refusal.step(), 4);
    assert_eq!(refusal.to_string(), "Precondition at operation/4");
    assert_eq!(
        refusal
            .source()
            .and_then(|source| source.downcast_ref::<HandlerRefusal>()),
        Some(&expected_handler)
    );

    let handler = HandlerRefusal::Budget;
    let expected_handler = HandlerRefusal::Budget;
    let refusal = OperationRefusal::Run(handler);
    assert_eq!(refusal.step(), 5);
    assert_eq!(refusal.to_string(), "Run at operation/5");
    assert_eq!(
        refusal
            .source()
            .and_then(|source| source.downcast_ref::<HandlerRefusal>()),
        Some(&expected_handler)
    );

    let refusal = OperationRefusal::Budget;
    assert_eq!(refusal.step(), 5);
    assert_eq!(refusal.to_string(), "Budget at operation/5");
    assert!(refusal.source().is_none());

    let refusal = OperationRefusal::NotAllowedChange { store: Store::Rng };
    assert_eq!(refusal.step(), 6);
    assert_eq!(refusal.to_string(), "NotAllowedChange at operation/6");
    assert!(refusal.source().is_none());

    let expected_history = HistoryError::EventLimit;
    let refusal = OperationRefusal::Commit(HistoryError::EventLimit);
    assert_eq!(refusal.step(), 7);
    assert_eq!(refusal.to_string(), "Commit at operation/7");
    assert_eq!(
        refusal
            .source()
            .and_then(|source| source.downcast_ref::<HistoryError>()),
        Some(&expected_history)
    );
}

/// G7 (G-1): constants and the call projection.
#[test]
fn g7_operation_pins() {
    assert_eq!(MAX_OPERATION_UNITS, 100_000);

    let (actor, _other) = actor_and_other();
    let operation = op(
        "test.give",
        actor,
        None,
        &[("item", DataValue::ObjectRef(u(5)))],
    );
    let expected = ActionCall {
        action_id: "test.give".to_owned(),
        args: BTreeMap::from([("item".to_owned(), DataValue::ObjectRef(u(5)))]),
    };
    assert_eq!(operation.call(), expected);
}
