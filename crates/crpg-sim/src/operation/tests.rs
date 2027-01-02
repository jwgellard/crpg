//! Crate-private unit tests of the combat built-ins (T182d C11).
//!
//! They read `builtin_table` and `Entry::Combat`, which are not public.

use super::builtins::{builtin_table, CombatVerb};
use super::*;

use std::collections::BTreeMap;

use crpg_core::{EntityId, Ulid};
use crpg_data::{ActionParameter, ActionSignature, DataValue, ValueType};
use crpg_rules::{RefreshEvent, RefreshTrigger, ResourcePool, ResourcePoolId, RestId};

use crate::area::AreaError;
use crate::campaign::CampaignState;
use crate::combat::CombatAction;
use crate::creature::CreatureState;
use crate::history::HistoryError;
use crate::world::{EntityMeta, World};

/// The verb the built-in table registers for `operation`'s id.
fn verb_of(operation: &Operation) -> CombatVerb {
    let (_, entry) = builtin_table()
        .into_iter()
        .find(|(signature, _)| signature.action_id == operation.id)
        .expect("the table holds the operation's id");
    match entry {
        Entry::Combat(verb) => verb,
        Entry::Handler(_) => panic!("a combat id is not a handler"),
        Entry::Travel => panic!("a combat id is not travel"),
    }
}

/// C11 `verb_action_inverts_the_adapter` (C-2).
#[test]
fn verb_action_inverts_the_adapter() {
    let mut world = World::new(0);
    let a = world.spawn(EntityMeta {});
    let b = world.spawn(EntityMeta {});
    let actions = [
        CombatAction::UseAbility {
            actor: a,
            ability: crpg_core::Ulid::from_u128(5),
            target: b,
        },
        CombatAction::EndTurn { actor: a },
        CombatAction::Stop { actor: a },
    ];
    let verbs = [
        CombatVerb::UseAbility,
        CombatVerb::EndTurn,
        CombatVerb::Stop,
    ];
    for (action, expected) in actions.into_iter().zip(verbs) {
        let operation = action.to_operation();
        let verb = verb_of(&operation);
        assert_eq!(verb, expected);
        assert_eq!(verb.action(&operation), action);
    }
}

/// The table is ascending by id and holds exactly the six built-ins (T182e added `rest.take`; T184d added `area.travel`; T204r3 added `combat.release`).
#[test]
fn the_table_is_ascending_and_complete() {
    let ids: Vec<String> = builtin_table()
        .into_iter()
        .map(|(signature, _)| signature.action_id)
        .collect();
    assert_eq!(
        ids,
        [
            AREA_TRAVEL,
            COMBAT_END_TURN,
            COMBAT_RELEASE,
            COMBAT_STOP,
            COMBAT_USE_ABILITY,
            REST_TAKE
        ]
    );
}

/// A pool for the record helpers below.
fn pool(id: u128, max: u32, current: u32, refresh: RefreshTrigger) -> ResourcePool {
    ResourcePool::new(ResourcePoolId(Ulid::from_u128(id)), max, current, refresh)
        .expect("the test pool builds")
}

/// The rest trigger for rest id `id`.
fn on_rest(id: u128) -> RefreshTrigger {
    RefreshTrigger::OnRest(RestId(Ulid::from_u128(id)))
}

/// A record holding `pools` (T182e R-3).
fn record(pools: Vec<ResourcePool>) -> CreatureState {
    CreatureState {
        placement: Ulid::from_u128(1),
        ruleset: Ulid::from_u128(2),
        attributes: Vec::new(),
        fixed: Vec::new(),
        health: 1,
        max_health: 1,
        pools,
        suspended: Vec::new(),
        tags: Vec::new(),
        faction: None,
    }
}

/// A world holding one spawned entity, with a record when `pools` is `Some`.
fn world_with(pools: Option<Vec<ResourcePool>>) -> (World, EntityId) {
    let mut world = World::new(0);
    let entity = world.spawn(EntityMeta {});
    if let Some(pools) = pools {
        world.creatures_mut().insert(entity, record(pools));
    }
    (world, entity)
}

/// The entity's record pool balances.
fn balances(world: &World, entity: EntityId) -> Vec<u32> {
    world
        .creatures()
        .get(entity)
        .expect("a record")
        .pools()
        .iter()
        .map(|pool| pool.current())
        .collect()
}

/// T182e: `refresh_record_pools` charges exactly one unit.
#[test]
fn refresh_record_pools_charges_one_unit() {
    let (mut world, entity) = world_with(Some(vec![pool(105, 4, 0, on_rest(700))]));
    let before = MAX_OPERATION_UNITS;
    let (changed, left) = {
        let mut context = OperationContext::new(&mut world, entity, None);
        assert_eq!(context.units_left(), before);
        let changed = context
            .refresh_record_pools(entity, RefreshEvent::Rest(RestId(Ulid::from_u128(700))))
            .expect("within budget");
        (changed, context.units_left())
    };
    assert_eq!(changed, 1);
    assert_eq!(left, before - 1);
    assert_eq!(balances(&world, entity), [4]);
}

/// T182e: with no unit left, `refresh_record_pools` refuses `Budget` and
/// touches no pool.
#[test]
fn refresh_record_pools_refuses_at_budget_without_touching_pools() {
    let (mut world, entity) = world_with(Some(vec![pool(105, 4, 0, on_rest(700))]));
    let (refusal, exhausted) = {
        let mut context = OperationContext::new(&mut world, entity, None);
        for _ in 0..MAX_OPERATION_UNITS {
            context.read(|_| ()).expect("within budget");
        }
        assert_eq!(context.units_left(), 0);
        let refusal =
            context.refresh_record_pools(entity, RefreshEvent::Rest(RestId(Ulid::from_u128(700))));
        (refusal, context.exhausted())
    };
    assert_eq!(refusal, Err(HandlerRefusal::Budget));
    assert!(exhausted);
    assert_eq!(balances(&world, entity), [0]);
}

/// T182e: an entity with no record is `Ok(0)` and still charges one unit.
#[test]
fn refresh_record_pools_without_record_returns_zero_and_charges_one() {
    let (mut world, entity) = world_with(None);
    let before = MAX_OPERATION_UNITS;
    let (changed, left) = {
        let mut context = OperationContext::new(&mut world, entity, None);
        let changed = context
            .refresh_record_pools(entity, RefreshEvent::Rest(RestId(Ulid::from_u128(700))))
            .expect("within budget");
        (changed, context.units_left())
    };
    assert_eq!(changed, 0);
    assert_eq!(left, before - 1);
}

/// T182e: the return value counts only the balances that changed.
///
/// Fixture R's pools: 105 `OnRest(700)` spent at 0/4, 106 `OnRest(701)`
/// spent at 1/3, 107 `OnTurnStart` at 0/2. Rest 700 changes only pool 105.
#[test]
fn refresh_record_pools_counts_only_changed_balances() {
    let (mut world, entity) = world_with(Some(vec![
        pool(105, 4, 0, on_rest(700)),
        pool(106, 3, 1, on_rest(701)),
        pool(107, 2, 0, RefreshTrigger::OnTurnStart),
    ]));
    let changed = {
        let mut context = OperationContext::new(&mut world, entity, None);
        context
            .refresh_record_pools(entity, RefreshEvent::Rest(RestId(Ulid::from_u128(700))))
            .expect("within budget")
    };
    assert_eq!(changed, 1);
    assert_eq!(balances(&world, entity), [4, 1, 0]);
}

/// T182e: a matching pool already at maximum is not counted.
#[test]
fn refresh_record_pools_skips_pool_already_at_max() {
    let (mut world, entity) = world_with(Some(vec![pool(105, 4, 4, on_rest(700))]));
    let changed = {
        let mut context = OperationContext::new(&mut world, entity, None);
        context
            .refresh_record_pools(entity, RefreshEvent::Rest(RestId(Ulid::from_u128(700))))
            .expect("within budget")
    };
    assert_eq!(changed, 0);
    assert_eq!(balances(&world, entity), [4]);
}

/// T182e: a rest id no pool names returns `Ok(0)` and changes nothing.
#[test]
fn refresh_record_pools_returns_zero_for_unmatched_rest() {
    let (mut world, entity) = world_with(Some(vec![
        pool(105, 4, 0, on_rest(700)),
        pool(106, 3, 1, on_rest(701)),
        pool(107, 2, 0, RefreshTrigger::OnTurnStart),
    ]));
    let changed = {
        let mut context = OperationContext::new(&mut world, entity, None);
        context
            .refresh_record_pools(entity, RefreshEvent::Rest(RestId(Ulid::from_u128(799))))
            .expect("within budget")
    };
    assert_eq!(changed, 0);
    assert_eq!(balances(&world, entity), [0, 1, 0]);
}

/// T182e R-1: the `rest.take` row is a handler declaring `Creatures` alone.
#[test]
fn rest_take_row_declares_only_creatures() {
    let (_, entry) = builtin_table()
        .into_iter()
        .find(|(signature, _)| signature.action_id == REST_TAKE)
        .expect("the table holds rest.take");
    match entry {
        Entry::Handler(handler) => {
            assert_eq!(handler.changes, StoreSet::EMPTY.with(Store::Creatures));
            assert!(!handler.changes.contains(Store::Rng));
        }
        Entry::Combat(_) => panic!("rest.take must be a handler, not a combat verb"),
        Entry::Travel => panic!("rest.take must be a handler, not travel"),
    }
}

/// C1 `campaign_calls_cost_one_unit` (T184c C-1).
#[test]
fn campaign_calls_cost_one_unit() {
    let mut world = World::new(1);
    let entity = world.spawn(EntityMeta {});
    let mut state = CampaignState::new();
    {
        let mut context =
            OperationContext::with_campaign(&mut world, Some(&mut state), entity, None);
        assert_eq!(context.units_left(), MAX_OPERATION_UNITS);
        assert_eq!(context.read_campaign(|s| s.is_empty()), Ok(true));
        assert_eq!(context.units_left(), MAX_OPERATION_UNITS - 1);
        assert_eq!(
            context.stage_campaign(|s| s.set_variable("test.a", DataValue::Bool(true))),
            Ok(None)
        );
        assert_eq!(context.units_left(), MAX_OPERATION_UNITS - 2);
    }
    assert_eq!(state.variable("test.a"), Some(&DataValue::Bool(true)));

    // With a campaign, an exhausted budget is `Budget` and the closure never runs.
    let mut state = CampaignState::new();
    {
        let mut context =
            OperationContext::with_campaign(&mut world, Some(&mut state), entity, None);
        for _ in 0..MAX_OPERATION_UNITS {
            context.read(|_| ()).expect("within budget");
        }
        assert!(!context.exhausted());
        assert_eq!(
            context.read_campaign(|_| panic!("not run")),
            Err(HandlerRefusal::Budget)
        );
        assert!(context.exhausted());
        assert_eq!(
            context.stage_campaign(|_| panic!("not run")),
            Err(HandlerRefusal::Budget)
        );
    }

    // `new` attaches no campaign: spend first, then `campaign.absent`.
    let mut context = OperationContext::new(&mut world, entity, None);
    assert_eq!(
        context.read_campaign(|_| panic!("not run")),
        Err(HandlerRefusal::Rule("campaign.absent"))
    );
    assert_eq!(context.units_left(), MAX_OPERATION_UNITS - 1);
    assert!(!context.exhausted());
    assert_eq!(
        context.stage_campaign(|_| panic!("not run")),
        Err(HandlerRefusal::Rule("campaign.absent"))
    );
    assert_eq!(context.units_left(), MAX_OPERATION_UNITS - 2);
    assert!(!context.exhausted());
    while context.units_left() > 0 {
        context.read(|_| ()).expect("within budget");
    }
    assert_eq!(
        context.stage_campaign(|_| panic!("not run")),
        Err(HandlerRefusal::Budget)
    );
    assert!(context.exhausted());
}

/// `travel(x, to)` of the contract's Notation.
fn travel(actor: EntityId, to: Ulid) -> Operation {
    Operation {
        id: "area.travel".into(),
        actor,
        target: None,
        args: BTreeMap::from([("to".into(), DataValue::ObjectRef(to))]),
    }
}

/// `travel_sig` of the contract's Notation.
fn travel_sig() -> ActionSignature {
    ActionSignature {
        action_id: "area.travel".into(),
        parameters: vec![ActionParameter {
            name: "to".into(),
            value_type: ValueType::ObjectRef,
            required: true,
        }],
    }
}

/// The step-4 refusal naming `rule`.
fn rule(rule: &'static str) -> OperationRefusal {
    OperationRefusal::Precondition(HandlerRefusal::Rule(rule))
}

/// D1 `the_travel_row_and_its_refusals` (T184d D-1, D-3). The ids of the whole
/// table are pinned by `the_table_is_ascending_and_complete`.
#[test]
fn the_travel_row_and_its_refusals() {
    let table = builtin_table();
    assert_eq!(table[0].0, travel_sig());
    assert!(matches!(table[0].1, Entry::Travel));
    assert_eq!(table.len(), 6);

    let mut world = World::new(0);
    let x = world.spawn(EntityMeta {});
    let b = Ulid::from_u128(42);
    assert_eq!(travel_destination(&travel(x, b)), b);

    let placement = Ulid::from_u128(9);
    let area = Ulid::from_u128(41);
    let rows = [
        (AreaError::UnboundSource, "area.unbound_source"),
        (AreaError::UnboundDestination, "area.unbound_destination"),
        (AreaError::SameArea { area }, "area.same_area"),
        (AreaError::AbsentEntity { entity: x }, "area.absent_entity"),
        (
            AreaError::CombatParticipant { entity: x },
            "area.combat_participant",
        ),
        (
            AreaError::ScheduledEntity { entity: x },
            "area.scheduled_entity",
        ),
        (
            AreaError::InvalidTransform { entity: x },
            "area.invalid_transform",
        ),
        (
            AreaError::PlacementInUse { placement },
            "area.placement_in_use",
        ),
        (AreaError::ScriptState { entity: x }, "area.script_state"),
    ];
    for (error, id) in rows {
        let refusal = travel_refusal(error.clone());
        assert_eq!(refusal, rule(id), "{error:?}");
        assert_eq!(refusal.step(), 4, "{error:?}");
    }
    let source = travel_refusal(AreaError::SourceHistory(HistoryError::EventLimit));
    assert_eq!(source, OperationRefusal::Commit(HistoryError::EventLimit));
    assert_eq!(source.step(), 7);
    let destination = travel_refusal(AreaError::DestinationHistory(HistoryError::ByteLimit));
    assert_eq!(
        destination,
        OperationRefusal::Commit(HistoryError::ByteLimit)
    );
    assert_eq!(destination.step(), 7);
}
