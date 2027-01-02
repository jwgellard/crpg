//! T204r3: the server-only built-in `combat.release` through the public API
//! (tasks/T204r.md S-1 to S-4, tests S1 to S5). It closes an ended fight as
//! one journaled `Operation` and is refused while the fight still runs.

#[allow(dead_code)]
mod support;

use std::collections::BTreeMap;

use crpg_core::{EntityId, Ulid};
use crpg_data::{ActionSignature, ActionSignatureStore};
use crpg_sim::{
    history_hash, state_hash, Applied, EncounterMode, EntityMeta, HandlerBinding, HandlerRefusal,
    HistoryEvent, HistoryWorld, Operation, OperationContext, OperationHandler, OperationRefusal,
    OperationRegistry, StoreSet, TargetRule, World, COMBAT_RELEASE, COMBAT_STOP, REST_TAKE,
    SERVER_ONLY,
};
use support::rt::{capable, make_lethal, use_action};
use support::surface::always_success;
use support::Fixture;

fn u(n: u128) -> Ulid {
    Ulid::from_u128(n)
}

fn builtins() -> OperationRegistry {
    OperationRegistry::builtins()
}

/// `combat.release` by `actor`, no arguments, no target.
fn release_by(actor: EntityId) -> Operation {
    Operation {
        id: COMBAT_RELEASE.to_owned(),
        actor,
        target: None,
        args: BTreeMap::new(),
    }
}

/// The call text as `crpg-data` writes it, independently of the registry.
fn oracle_call(operation: &Operation) -> String {
    let signature = ActionSignature {
        action_id: COMBAT_RELEASE.to_owned(),
        parameters: Vec::new(),
    };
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

/// A lethal fixture started in `mode`.
fn started(mode: EncounterMode) -> (Fixture, HistoryWorld, Vec<EntityId>) {
    let mut fixture = capable(10);
    always_success(&mut fixture);
    make_lethal(&mut fixture, 1_000);
    let (history, ids) = fixture
        .start_history(1, mode)
        .expect("the encounter starts");
    (fixture, history, ids)
}

/// Plays the killing blow in `history`; returns `(survivor, victim)`.
///
/// Turn-based: the active combatant strikes. Real-time: the first combatant
/// that may act orders a strike, and the clock runs until it lands.
fn kill(
    fixture: &Fixture,
    history: &mut HistoryWorld,
    ids: &[EntityId],
    mode: EncounterMode,
) -> (EntityId, EntityId) {
    let survivor = match mode {
        EncounterMode::TurnBased => history
            .world()
            .combat()
            .expect("an encounter")
            .active
            .expect("an active combatant"),
        EncounterMode::RealTime => ids[0],
    };
    let victim = *ids
        .iter()
        .find(|id| **id != survivor)
        .expect("a second combatant");
    history
        .perform_action(&use_action(survivor, fixture.ability, victim))
        .expect("the killing blow resolves");
    if mode == EncounterMode::RealTime {
        // A real-time order resolves on the clock: tick until the victim falls.
        for _ in 0..100 {
            if history
                .world()
                .combatants()
                .get(victim)
                .is_some_and(|c| c.dead())
            {
                break;
            }
            history.tick().expect("the tick commits");
        }
    }
    (survivor, victim)
}

/// A fight that has ended: the killing blow is in, nothing released.
fn won(mode: EncounterMode) -> (Fixture, HistoryWorld, EntityId, EntityId) {
    let (fixture, mut history, ids) = started(mode);
    let (survivor, victim) = kill(&fixture, &mut history, &ids, mode);
    assert!(history.world().combat().is_some(), "finished, unreleased");
    (fixture, history, survivor, victim)
}

/// The payloads journaled after `sequence`.
fn journaled_after(history: &HistoryWorld, sequence: u64) -> Vec<HistoryEvent> {
    history
        .read_after(sequence, 64)
        .expect("the journal reads")
        .into_iter()
        .map(|envelope| envelope.payload)
        .collect()
}

/// Asserts `operation` is refused at step 4 with `Rule(reason)` and that
/// nothing was committed.
fn refused_at_4(history: &mut HistoryWorld, operation: &Operation, reason: &'static str) {
    let before = snapshot(history);
    let refusal = history
        .apply_operation(&builtins(), operation)
        .expect_err("the release must be refused");
    assert_eq!(
        refusal,
        OperationRefusal::Precondition(HandlerRefusal::Rule(reason))
    );
    assert_eq!(refusal.step(), 4);
    assert_eq!(snapshot(history), before, "a refusal commits nothing");
}

/// S1 `a_won_fight_releases_to_records_and_one_event` (S-2, S-3): a won
/// turn-based and a won real-time fight release to `combat() == None`, the
/// records are exactly what `end_encounter` makes, and the journal grows by
/// the one `Operation`.
#[test]
fn a_won_fight_releases_to_records_and_one_event() {
    for mode in [EncounterMode::TurnBased, EncounterMode::RealTime] {
        let (_fixture, mut history, survivor, victim) = won(mode);
        let dead_victim = history.world().combatants().get(victim).map(|c| c.dead());
        assert_eq!(dead_victim, Some(true), "{mode:?}: the victim fell");

        // The oracle: the same fight released by `end_encounter` alone.
        let mut oracle = history.clone();
        oracle.end_encounter().expect("the oracle releases");
        assert!(oracle.world().combat().is_none());

        let sequence = history.last_sequence();
        let operation = release_by(survivor);
        assert_eq!(
            history.apply_operation(&builtins(), &operation),
            Ok(Applied::Done),
            "{mode:?}"
        );

        assert!(history.world().combat().is_none(), "{mode:?}: released");
        assert!(history.world().combatants().iter().next().is_none());
        assert_eq!(
            journaled_after(&history, sequence),
            vec![HistoryEvent::Operation {
                id: COMBAT_RELEASE.to_owned(),
                actor: survivor,
                target: None,
                call: oracle_call(&operation),
            }],
            "{mode:?}: exactly one Operation"
        );
        assert_eq!(history.last_sequence(), sequence + 1, "{mode:?}");

        // Records as `end_encounter` makes them: the whole world matches.
        assert_eq!(
            serde_json::to_value(history.world()).expect("the world serializes"),
            serde_json::to_value(oracle.world()).expect("the world serializes"),
            "{mode:?}"
        );
        assert_eq!(
            state_hash(history.world()),
            state_hash(oracle.world()),
            "{mode:?}"
        );
        for id in [survivor, victim] {
            assert!(
                history.world().creatures().get(id).is_some(),
                "{mode:?}: {id:?} became a record"
            );
        }
        assert!(history
            .world()
            .creatures()
            .get(victim)
            .expect("record")
            .dead());

        // Released: a second release has no encounter.
        refused_at_4(&mut history, &release_by(survivor), "encounter.none");
    }
}

/// S2 `a_running_fight_is_refused` (S-2): a fight that still runs, turn-based
/// and real-time, is `encounter.running` at step 4 and nothing is committed.
#[test]
fn a_running_fight_is_refused() {
    for mode in [EncounterMode::TurnBased, EncounterMode::RealTime] {
        let (_fixture, mut history, ids) = started(mode);
        for actor in &ids {
            refused_at_4(&mut history, &release_by(*actor), "encounter.running");
        }
        assert!(history.world().combat().is_some(), "{mode:?}");
    }
}

/// S3 `no_encounter_is_refused` (S-2): a wrapper that never held a fight.
#[test]
fn no_encounter_is_refused() {
    let mut history = HistoryWorld::new(1);
    let loose = history.spawn(EntityMeta {}).expect("the entity spawns");
    assert!(history.world().combat().is_none());
    refused_at_4(&mut history, &release_by(loose), "encounter.none");
}

/// S4 `a_non_combatant_is_refused` (S-2): an ended fight released by an entity
/// that never fought, and the order of the three refusals.
#[test]
fn a_non_combatant_is_refused() {
    for mode in [EncounterMode::TurnBased, EncounterMode::RealTime] {
        let (_fixture, mut history, survivor, _victim) = won(mode);
        let outsider = history.spawn(EntityMeta {}).expect("the entity spawns");
        assert!(history.world().combatants().get(outsider).is_none());
        refused_at_4(
            &mut history,
            &release_by(outsider),
            "encounter.not_participant",
        );
        // The fight is still held and a combatant may still release it.
        assert!(history.world().combat().is_some());
        assert_eq!(
            history.apply_operation(&builtins(), &release_by(survivor)),
            Ok(Applied::Done),
            "{mode:?}"
        );
    }

    // `running` is checked before `not_participant`.
    let (_fixture, mut history, _ids) = started(EncounterMode::TurnBased);
    let outsider = history.spawn(EntityMeta {}).expect("the entity spawns");
    refused_at_4(&mut history, &release_by(outsider), "encounter.running");
}

/// A game registry with one `test.ping` operation beside the built-ins.
fn game_registry() -> OperationRegistry {
    fn ok_pre(_: &World, _: &Operation) -> Result<(), HandlerRefusal> {
        Ok(())
    }
    fn ok_run(_: &mut OperationContext<'_>, _: &Operation) -> Result<(), HandlerRefusal> {
        Ok(())
    }
    OperationRegistry::new(
        u(900),
        vec![ActionSignature {
            action_id: "test.ping".to_owned(),
            parameters: Vec::new(),
        }],
        vec![HandlerBinding {
            id: "test.ping".to_owned(),
            handler: OperationHandler {
                target: TargetRule::Forbidden,
                changes: StoreSet::EMPTY,
                precondition: ok_pre,
                run: ok_run,
            },
        }],
    )
    .expect("the game registry builds")
}

/// S5 `only_release_is_server_only` (S-4): on the built-ins and on a game
/// registry, `is_server_only` is true for `combat.release` and for no other
/// id the registry holds, nor for an unregistered `combat.nope`.
#[test]
fn only_release_is_server_only() {
    assert_eq!(COMBAT_RELEASE, "combat.release");
    assert_eq!(SERVER_ONLY, [COMBAT_RELEASE]);

    for registry in [builtins(), game_registry()] {
        let ids: Vec<&str> = registry.ids().collect();
        assert!(ids.contains(&COMBAT_RELEASE));
        assert!(ids.contains(&COMBAT_STOP) && ids.contains(&REST_TAKE));
        for id in &ids {
            assert_eq!(
                registry.is_server_only(id),
                *id == COMBAT_RELEASE,
                "id {id}"
            );
        }
        assert!(!registry.is_server_only("combat.nope"));
        assert!(!registry.is_server_only(""));
    }
    assert!(game_registry().ids().any(|id| id == "test.ping"));
}
