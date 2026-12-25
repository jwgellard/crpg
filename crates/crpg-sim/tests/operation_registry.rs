//! T182b: the operation registry and steps 1–2 through the public API
//! (ADR-0039 A1.1–A1.3, tasks/T182.md G-1..G-6). One test per Behaviour item.

use std::collections::BTreeMap;

use crpg_core::{EntityId, Ulid};
use crpg_data::{
    ActionCall, ActionParameter, ActionSignature, ActionSignatureStore, DataValue,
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
        name: name.into(),
        value_type,
        required: true,
    }
}

fn sig(id: &str, parameters: Vec<ActionParameter>) -> ActionSignature {
    ActionSignature {
        action_id: id.into(),
        parameters,
    }
}

fn ok_pre(_: &World, _: &Operation) -> Result<(), HandlerRefusal> {
    Ok(())
}

fn ok_run(_: &mut OperationContext<'_>, _: &Operation) -> Result<(), HandlerRefusal> {
    Ok(())
}

/// `H(changes, run)` with target rule `Forbidden`.
fn handler(target: TargetRule) -> OperationHandler {
    OperationHandler {
        target,
        changes: StoreSet::EMPTY,
        precondition: ok_pre,
        run: ok_run,
    }
}

fn bind(id: &str, target: TargetRule) -> HandlerBinding {
    HandlerBinding {
        id: id.into(),
        handler: handler(target),
    }
}

fn forbidden(id: &str) -> HandlerBinding {
    bind(id, TargetRule::Forbidden)
}

fn reg(
    signatures: Vec<ActionSignature>,
    bindings: Vec<HandlerBinding>,
) -> Result<OperationRegistry, RegistryError> {
    OperationRegistry::new(u(900), signatures, bindings)
}

fn op(
    id: &str,
    actor: EntityId,
    target: Option<EntityId>,
    args: Vec<(&str, DataValue)>,
) -> Operation {
    Operation {
        id: id.into(),
        actor,
        target,
        args: args
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value))
            .collect::<BTreeMap<_, _>>(),
    }
}

fn entity() -> EntityId {
    World::new(0).spawn(EntityMeta {})
}

/// `G`: one parameterless `test.ping`.
fn g() -> OperationRegistry {
    reg(vec![sig("test.ping", vec![])], vec![forbidden("test.ping")]).expect("G builds")
}

/// The length of the call text `crpg-data` writes, an independent encoding.
fn oracle_len(signature: ActionSignature, operation: &Operation) -> usize {
    let store = ActionSignatureStore::new(u(0), vec![signature]).expect("oracle store");
    store
        .write_call(store.identity(), &operation.call())
        .expect("oracle call")
        .len()
}

fn code(refusal: OperationRefusal) -> SignatureErrorCode {
    match refusal {
        OperationRefusal::Arguments(error) => error.code,
        other => panic!("expected Arguments, got {other:?}"),
    }
}

#[test]
fn bad_ids_are_refused_before_lookup() {
    let a = entity();
    let registry = g();
    let long = format!("{}.{}", "a".repeat(32), "b".repeat(32));
    assert_eq!(long.len(), 65);
    for id in ["rest take", "resttake", "Rest.take", long.as_str()] {
        let refusal = registry.admit(&op(id, a, None, vec![])).unwrap_err();
        assert_eq!(refusal, OperationRefusal::BadOperationId, "{id}");
        assert_eq!(refusal.step(), 1);
    }
    let max = format!("{}.{}", "a".repeat(31), "b".repeat(32));
    assert_eq!(max.len(), 64);
    for id in ["test.pong", max.as_str()] {
        let refusal = registry.admit(&op(id, a, None, vec![])).unwrap_err();
        assert_eq!(refusal, OperationRefusal::UnknownOperation, "{id}");
        assert_eq!(refusal.step(), 1);
    }
    assert_eq!(registry.admit(&op("test.ping", a, None, vec![])), Ok(()));
}

#[test]
fn each_registry_fault_has_its_own_error() {
    let dup = |id: &str| RegistryError::DuplicateId { id: id.into() };
    // Duplicates.
    assert_eq!(
        reg(
            vec![sig("game.a", vec![]), sig("game.a", vec![])],
            vec![forbidden("game.a")]
        )
        .unwrap_err(),
        dup("game.a")
    );
    assert_eq!(
        reg(
            vec![sig("game.a", vec![])],
            vec![forbidden("game.a"), forbidden("game.a")]
        )
        .unwrap_err(),
        dup("game.a")
    );
    // Handler without signature, signature without handler.
    assert_eq!(
        reg(vec![], vec![forbidden("game.a")]).unwrap_err(),
        RegistryError::HandlerWithoutSignature {
            id: "game.a".into()
        }
    );
    assert_eq!(
        reg(vec![sig("game.a", vec![])], vec![]).unwrap_err(),
        RegistryError::SignatureWithoutHandler {
            id: "game.a".into()
        }
    );
    // Engine namespace.
    assert_eq!(
        reg(vec![sig("rest.nap", vec![])], vec![forbidden("rest.nap")]).unwrap_err(),
        RegistryError::EngineNamespace {
            id: "rest.nap".into()
        }
    );
    // Bad id.
    assert_eq!(
        reg(vec![sig("Game.a", vec![])], vec![forbidden("Game.a")]).unwrap_err(),
        RegistryError::BadOperationId {
            id: "Game.a".into()
        }
    );
    // The signature store's own refusal.
    let twice = vec![param("x", ValueType::Text), param("x", ValueType::Text)];
    match reg(vec![sig("game.a", twice)], vec![forbidden("game.a")]).unwrap_err() {
        RegistryError::Signature(e) => assert_eq!(e.code, SignatureErrorCode::DuplicateParameter),
        other => panic!("expected Signature, got {other:?}"),
    }
    // The count bound.
    let n = MAX_ACTION_SIGNATURES - reg(vec![], vec![]).unwrap().ids().count();
    let many = |count: usize| {
        let ids: Vec<String> = (0..count).map(|i| format!("game.n{i:04}")).collect();
        let signatures = ids.iter().map(|id| sig(id, vec![])).collect();
        let bindings = ids.iter().map(|id| forbidden(id)).collect();
        reg(signatures, bindings)
    };
    assert_eq!(many(n + 1).unwrap_err(), RegistryError::TooManyOperations);
    assert!(many(n).is_ok());

    // Precedence, one case each.
    assert_eq!(
        reg(vec![sig("Rest.nap", vec![])], vec![forbidden("Rest.nap")]).unwrap_err(),
        RegistryError::BadOperationId {
            id: "Rest.nap".into()
        }
    );
    assert_eq!(
        reg(
            vec![sig("rest.nap", vec![]), sig("rest.nap", vec![])],
            vec![forbidden("rest.nap")]
        )
        .unwrap_err(),
        RegistryError::EngineNamespace {
            id: "rest.nap".into()
        }
    );
    assert_eq!(
        reg(
            vec![sig("game.a", vec![]), sig("game.a", vec![])],
            vec![forbidden("game.b")]
        )
        .unwrap_err(),
        dup("game.a")
    );
    assert_eq!(
        reg(vec![sig("game.a", vec![])], vec![forbidden("game.b")]).unwrap_err(),
        RegistryError::HandlerWithoutSignature {
            id: "game.b".into()
        }
    );

    // Lexical order, ids given in descending input order.
    assert_eq!(
        reg(
            vec![
                sig("game.b", vec![]),
                sig("game.b", vec![]),
                sig("game.a", vec![]),
                sig("game.a", vec![])
            ],
            vec![forbidden("game.b"), forbidden("game.a")]
        )
        .unwrap_err(),
        dup("game.a")
    );
    assert_eq!(
        reg(
            vec![sig("game.c", vec![]), sig("game.c", vec![])],
            vec![
                forbidden("game.c"),
                forbidden("game.b"),
                forbidden("game.b")
            ]
        )
        .unwrap_err(),
        dup("game.c")
    );
    assert_eq!(
        reg(vec![], vec![forbidden("game.c"), forbidden("game.b")]).unwrap_err(),
        RegistryError::HandlerWithoutSignature {
            id: "game.b".into()
        }
    );
    assert_eq!(
        reg(vec![sig("game.c", vec![]), sig("game.b", vec![])], vec![]).unwrap_err(),
        RegistryError::SignatureWithoutHandler {
            id: "game.b".into()
        }
    );

    // Two faults at once: the earlier G-2 stage wins.
    // (a) TooManyOperations before a bad id.
    let mut too_many = (0..n + 1)
        .map(|i| format!("game.n{i:04}"))
        .collect::<Vec<_>>();
    too_many[0] = "Game.bad".to_owned();
    let signatures = too_many.iter().map(|id| sig(id, vec![])).collect();
    let bindings = too_many.iter().map(|id| forbidden(id)).collect();
    assert_eq!(
        reg(signatures, bindings).unwrap_err(),
        RegistryError::TooManyOperations
    );
    // (b) signature ids before handler ids, within grammar and namespace; and
    // grammar before namespace across both lists.
    assert_eq!(
        reg(vec![sig("Bad.z", vec![])], vec![forbidden("Bad.a")]).unwrap_err(),
        RegistryError::BadOperationId { id: "Bad.z".into() }
    );
    assert_eq!(
        reg(vec![sig("rest.z", vec![])], vec![forbidden("rest.a")]).unwrap_err(),
        RegistryError::EngineNamespace {
            id: "rest.z".into()
        }
    );
    assert_eq!(
        reg(vec![sig("rest.a", vec![])], vec![forbidden("Bad.a")]).unwrap_err(),
        RegistryError::BadOperationId { id: "Bad.a".into() }
    );
    // (c) pairing faults before the signature store's own refusal.
    let duplicate_params = vec![param("x", ValueType::Text), param("x", ValueType::Text)];
    assert_eq!(
        reg(
            vec![
                sig("game.a", duplicate_params.clone()),
                sig("game.b", vec![])
            ],
            vec![forbidden("game.a")]
        )
        .unwrap_err(),
        RegistryError::SignatureWithoutHandler {
            id: "game.b".into()
        }
    );
    assert_eq!(
        reg(
            vec![sig("game.a", duplicate_params)],
            vec![forbidden("game.a"), forbidden("game.b")]
        )
        .unwrap_err(),
        RegistryError::HandlerWithoutSignature {
            id: "game.b".into()
        }
    );
}

#[test]
fn arguments_are_step_2() {
    let a = entity();
    let item = || sig("test.give", vec![param("item", ValueType::ObjectRef)]);
    let give = reg(vec![item()], vec![forbidden("test.give")]).unwrap();

    let refusal = give.admit(&op("test.give", a, None, vec![])).unwrap_err();
    assert_eq!(refusal.step(), 2);
    match &refusal {
        OperationRefusal::Arguments(e) => {
            assert_eq!(e.code, SignatureErrorCode::MissingArgument);
            assert_eq!(e.pointer, "/args/item");
        }
        other => panic!("expected Arguments, got {other:?}"),
    }
    let text = op(
        "test.give",
        a,
        None,
        vec![("item", DataValue::Text("x".into()))],
    );
    assert_eq!(
        code(give.admit(&text).unwrap_err()),
        SignatureErrorCode::TypeMismatch {
            expected: ValueType::ObjectRef,
            actual: ValueType::Text
        }
    );
    let extra = op(
        "test.give",
        a,
        None,
        vec![
            ("item", DataValue::ObjectRef(u(5))),
            ("y", DataValue::Bool(true)),
        ],
    );
    assert_eq!(
        code(give.admit(&extra).unwrap_err()),
        SignatureErrorCode::ExtraArgument
    );
    let fine = op(
        "test.give",
        a,
        None,
        vec![("item", DataValue::ObjectRef(u(5)))],
    );
    assert_eq!(give.admit(&fine), Ok(()));

    // The call-size bound: exactly the limit passes, one byte more is refused.
    let say = || sig("test.say", vec![param("text", ValueType::Text)]);
    let speak = reg(vec![say()], vec![forbidden("test.say")]).unwrap();
    let say_op = |len: usize, target: Option<EntityId>| {
        op(
            "test.say",
            a,
            target,
            vec![("text", DataValue::Text("x".repeat(len)))],
        )
    };
    let l0 = oracle_len(say(), &say_op(0, None));
    let fits = say_op(MAX_OPERATION_CALL_BYTES - l0, None);
    assert_eq!(oracle_len(say(), &fits), MAX_OPERATION_CALL_BYTES);
    assert_eq!(speak.admit(&fits), Ok(()));
    let over = say_op(MAX_OPERATION_CALL_BYTES - l0 + 1, None);
    let refusal = speak.admit(&over).unwrap_err();
    assert_eq!(refusal, OperationRefusal::CallTooLarge);
    assert_eq!(refusal.step(), 2);

    // The target matrix.
    let optional = reg(
        vec![sig("test.p", vec![])],
        vec![bind("test.p", TargetRule::Optional)],
    );
    let required = reg(
        vec![sig("test.p", vec![])],
        vec![bind("test.p", TargetRule::Required)],
    );
    let none = op("test.p", a, None, vec![]);
    let some = op("test.p", a, Some(a), vec![]);
    let (optional, required) = (optional.unwrap(), required.unwrap());
    let forbid = reg(vec![sig("test.p", vec![])], vec![forbidden("test.p")]).unwrap();
    assert_eq!(forbid.admit(&none), Ok(()));
    let refusal = forbid.admit(&some).unwrap_err();
    assert_eq!(refusal, OperationRefusal::Target);
    assert_eq!(refusal.step(), 2);
    assert_eq!(required.admit(&some), Ok(()));
    assert_eq!(required.admit(&none).unwrap_err(), OperationRefusal::Target);
    assert_eq!(optional.admit(&none), Ok(()));
    assert_eq!(optional.admit(&some), Ok(()));

    // Precedence: arguments before target; size before target.
    let both = op("test.give", a, Some(a), vec![]);
    assert_eq!(
        code(give.admit(&both).unwrap_err()),
        SignatureErrorCode::MissingArgument
    );
    assert_eq!(
        speak
            .admit(&say_op(MAX_OPERATION_CALL_BYTES, Some(a)))
            .unwrap_err(),
        OperationRefusal::CallTooLarge
    );
}

#[test]
fn registry_accessors() {
    let build = || reg(vec![sig("test.ping", vec![])], vec![forbidden("test.ping")]).unwrap();
    assert_eq!(build().identity(), build().identity());
    assert_eq!(build().identity().bundle, u(900));
    // T182d: the store also holds the engine's built-ins, so the oracle does.
    let builtins = OperationRegistry::builtins();
    let mut declared: Vec<ActionSignature> = builtins
        .ids()
        .map(|id| {
            builtins
                .signature(id)
                .expect("a built-in signature")
                .clone()
        })
        .collect();
    declared.push(sig("test.ping", vec![]));
    let oracle = ActionSignatureStore::new(u(900), declared).expect("oracle store");
    assert_eq!(build().identity(), oracle.identity());
    let other = reg(vec![sig("test.pong", vec![])], vec![forbidden("test.pong")]).unwrap();
    assert_eq!(build().identity().bundle, other.identity().bundle);
    assert_ne!(build().identity().revision, other.identity().revision);
    assert_eq!(
        build().signature("test.ping"),
        Some(&sig("test.ping", vec![]))
    );
    assert_eq!(build().signature("test.none"), None);

    let two = reg(
        vec![sig("test.b", vec![]), sig("test.a", vec![])],
        vec![forbidden("test.b"), forbidden("test.a")],
    )
    .unwrap();
    let base = reg(vec![], vec![]).unwrap();
    let mut expected: Vec<&str> = base.ids().collect();
    expected.extend(["test.a", "test.b"]);
    expected.sort_unstable();
    let ids: Vec<&str> = two.ids().collect();
    assert_eq!(ids, expected);
    assert!(ids.windows(2).all(|pair| pair[0] < pair[1]));
}

#[test]
fn stores_and_scopes() {
    use Store::*;
    assert_eq!(
        Store::ALL,
        [
            Entities,
            Transforms,
            Timeline,
            Rng,
            Tick,
            Combatants,
            Combat,
            Interners,
            Area,
            Creatures,
            Movers,
            Nav,
            Continuations,
            Dialogues,
            Quests,
            CampaignVariables
        ]
    );
    for store in Store::ALL {
        let expected = match store {
            Quests | CampaignVariables => Scope::Campaign,
            Timeline | Combatants | Combat => Scope::Encounter,
            _ => Scope::Area,
        };
        assert_eq!(store.scope(), expected, "{store:?}");
    }
    let set = StoreSet::EMPTY.with(Quests);
    assert!(set.contains(Quests));
    assert!(!set.contains(Entities));
    assert_eq!(set.with(Quests), set);
    for store in Store::ALL {
        assert!(!StoreSet::EMPTY.contains(store));
        let only = StoreSet::EMPTY.with(store);
        for other in Store::ALL {
            assert_eq!(only.contains(other), other == store);
        }
    }
    assert_eq!(StoreSet::default(), StoreSet::EMPTY);
}

#[test]
fn refusal_steps_and_texts() {
    let a_sig_error = |code: SignatureErrorCode| match reg(
        vec![sig(
            "game.a",
            vec![param("x", ValueType::Text), param("x", ValueType::Text)],
        )],
        vec![forbidden("game.a")],
    )
    .unwrap_err()
    {
        RegistryError::Signature(e) => {
            assert_eq!(e.code, code);
            e
        }
        other => panic!("expected Signature, got {other:?}"),
    };
    let signature_error = a_sig_error(SignatureErrorCode::DuplicateParameter);
    let combat = HandlerRefusal::Combat(CombatError::NoEncounter);
    let id = || String::new();

    let registry_cases = [
        (RegistryError::TooManyOperations, "TooManyOperations"),
        (RegistryError::BadOperationId { id: id() }, "BadOperationId"),
        (
            RegistryError::EngineNamespace { id: id() },
            "EngineNamespace",
        ),
        (RegistryError::DuplicateId { id: id() }, "DuplicateId"),
        (
            RegistryError::HandlerWithoutSignature { id: id() },
            "HandlerWithoutSignature",
        ),
        (
            RegistryError::SignatureWithoutHandler { id: id() },
            "SignatureWithoutHandler",
        ),
        (
            RegistryError::Signature(signature_error.clone()),
            "Signature",
        ),
    ];
    for (error, name) in registry_cases {
        assert_eq!(error.to_string(), format!("{name} at operation_registry"));
        let source = std::error::Error::source(&error);
        assert_eq!(source.is_some(), name == "Signature", "{name}");
        let expected = match &error {
            RegistryError::Signature(e) => Some(e.to_string()),
            _ => None,
        };
        assert_eq!(source.map(ToString::to_string), expected, "{name}");
    }

    let cases = [
        (OperationRefusal::BadOperationId, 1, "BadOperationId"),
        (OperationRefusal::UnknownOperation, 1, "UnknownOperation"),
        (
            OperationRefusal::Arguments(signature_error.clone()),
            2,
            "Arguments",
        ),
        (OperationRefusal::CallTooLarge, 2, "CallTooLarge"),
        (OperationRefusal::Target, 2, "Target"),
        (
            OperationRefusal::Precondition(combat.clone()),
            4,
            "Precondition",
        ),
        (OperationRefusal::Run(HandlerRefusal::Budget), 5, "Run"),
        (OperationRefusal::Budget, 5, "Budget"),
        (
            OperationRefusal::NotAllowedChange { store: Store::Rng },
            6,
            "NotAllowedChange",
        ),
        (
            OperationRefusal::Commit(HistoryError::EventLimit),
            7,
            "Commit",
        ),
    ];
    for (refusal, step, name) in cases {
        assert_eq!(refusal.step(), step, "{name}");
        assert_eq!(refusal.to_string(), format!("{name} at operation/{step}"));
        let wraps = matches!(
            refusal,
            OperationRefusal::Arguments(_)
                | OperationRefusal::Precondition(_)
                | OperationRefusal::Run(_)
                | OperationRefusal::Commit(_)
        );
        assert_eq!(
            std::error::Error::source(&refusal).is_some(),
            wraps,
            "{name}"
        );
        let source = std::error::Error::source(&refusal).map(ToString::to_string);
        let expected = match &refusal {
            OperationRefusal::Arguments(e) => Some(e.to_string()),
            OperationRefusal::Precondition(r) | OperationRefusal::Run(r) => Some(r.to_string()),
            OperationRefusal::Commit(e) => Some(e.to_string()),
            _ => None,
        };
        assert_eq!(source, expected, "{name}");
    }
    assert_eq!(
        OperationRefusal::Budget.to_string(),
        "Budget at operation/5"
    );

    assert_eq!(combat.to_string(), CombatError::NoEncounter.to_string());
    assert_eq!(
        std::error::Error::source(&combat).map(ToString::to_string),
        Some(CombatError::NoEncounter.to_string())
    );
    let rule = HandlerRefusal::Rule("rest.in_encounter");
    assert_eq!(rule.to_string(), "Rule at operation: rest.in_encounter");
    assert!(std::error::Error::source(&rule).is_none());
    assert_eq!(HandlerRefusal::Budget.to_string(), "Budget at operation");
    assert!(std::error::Error::source(&HandlerRefusal::Budget).is_none());
}

#[test]
fn operation_pins() {
    assert_eq!(MAX_OPERATION_UNITS, 100_000);
    let a = entity();
    let operation = op(
        "test.give",
        a,
        None,
        vec![("item", DataValue::ObjectRef(u(5)))],
    );
    assert_eq!(
        operation.call(),
        ActionCall {
            action_id: "test.give".into(),
            args: BTreeMap::from([("item".to_owned(), DataValue::ObjectRef(u(5)))]),
        }
    );
}
