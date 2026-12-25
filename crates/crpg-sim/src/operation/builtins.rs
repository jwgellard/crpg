//! The engine's combat built-ins and the `CombatAction` adapter (T182d,
//! ADR-0039 A1.5).
//!
//! The three [`CombatAction`] variants are three operations,
//! `combat.use_ability`, `combat.end_turn` and `combat.stop`. They run no
//! handler and no context: `HistoryWorld::apply_combat` is their one
//! staged resolution, and they journal exactly what `perform_action` always
//! journaled, with no `Operation` envelope (Reading 8).
//!
//! `rest.take` (T182e, Reading 14) is the one handler built-in: it refreshes
//! the actor's record pools for one rest and journals an `Operation`.
//!
//! `area.travel` (T184d, Reading 13) is the one campaign built-in: it has an
//! entry but no handler, because it runs over two wrappers and is applied by
//! `Campaign::apply_operation`.

use std::collections::BTreeMap;

use crpg_core::Ulid;
use crpg_data::{ActionParameter, ActionSignature, DataValue, ValueType};
use crpg_rules::{RefreshEvent, RestId};

use crate::area::AreaError;
use crate::combat::CombatAction;
use crate::operation::context::{OperationContext, Store, StoreSet};
use crate::operation::registry::{Entry, OperationHandler, TargetRule};
use crate::operation::{
    HandlerRefusal, Operation, OperationRefusal, AREA_TRAVEL, COMBAT_END_TURN, COMBAT_STOP,
    COMBAT_USE_ABILITY, REST_TAKE,
};
use crate::world::World;

/// The one parameter of `combat.use_ability`.
const ABILITY: &str = "ability";

/// The one parameter of `rest.take`.
const REST: &str = "rest";

/// The one parameter of `area.travel`: the destination area.
const TO: &str = "to";

/// Travel asked of a wrapper with no campaign (T184d).
pub(crate) const AREA_NO_CAMPAIGN: &str = "area.no_campaign";
/// Travel to an area the campaign does not hold.
pub(crate) const AREA_UNKNOWN_DESTINATION: &str = "area.unknown_destination";
/// Travel to the actor's own area.
pub(crate) const AREA_SAME_AREA: &str = "area.same_area";

/// The stores `perform_action_tracked` may write: `Timeline`, `Rng`,
/// `Combatants`, `Combat` and `Interners`.
pub(crate) const COMBAT_CHANGES: StoreSet = StoreSet::EMPTY
    .with(Store::Timeline)
    .with(Store::Rng)
    .with(Store::Combatants)
    .with(Store::Combat)
    .with(Store::Interners);

/// Which combat built-in an operation id names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CombatVerb {
    /// `combat.use_ability`.
    UseAbility,
    /// `combat.end_turn`.
    EndTurn,
    /// `combat.stop`.
    Stop,
}

impl CombatVerb {
    /// The action of an operation that passed steps 1–2 for this verb.
    ///
    /// Panics on an operation steps 1–2 would have refused: a missing or
    /// mistyped `ability` or a missing target for `UseAbility`.
    pub(crate) fn action(self, operation: &Operation) -> CombatAction {
        let actor = operation.actor;
        match self {
            Self::UseAbility => {
                let Some(DataValue::ObjectRef(ability)) = operation.args.get(ABILITY) else {
                    panic!("combat.use_ability passed step 2 without an object-ref `ability`");
                };
                let target = operation
                    .target
                    .expect("combat.use_ability passed step 2 with a target");
                CombatAction::UseAbility {
                    actor,
                    ability: *ability,
                    target,
                }
            }
            Self::EndTurn => CombatAction::EndTurn { actor },
            Self::Stop => CombatAction::Stop { actor },
        }
    }

    /// The target rule of this verb's signature (C-1).
    pub(crate) const fn target_rule(self) -> TargetRule {
        match self {
            Self::UseAbility => TargetRule::Required,
            Self::EndTurn | Self::Stop => TargetRule::Forbidden,
        }
    }
}

impl CombatAction {
    /// The operation this action is (A1.5 adapter).
    ///
    /// `UseAbility` carries its ability as the `ability` object-ref argument
    /// and its target as the operation's target; `EndTurn` and `Stop` carry
    /// neither. `Entry::Combat`'s `CombatVerb::action` is the inverse.
    pub fn to_operation(&self) -> Operation {
        match *self {
            Self::UseAbility {
                actor,
                ability,
                target,
            } => Operation {
                id: COMBAT_USE_ABILITY.to_owned(),
                actor,
                target: Some(target),
                args: BTreeMap::from([(ABILITY.to_owned(), DataValue::ObjectRef(ability))]),
            },
            Self::EndTurn { actor } => Operation {
                id: COMBAT_END_TURN.to_owned(),
                actor,
                target: None,
                args: BTreeMap::new(),
            },
            Self::Stop { actor } => Operation {
                id: COMBAT_STOP.to_owned(),
                actor,
                target: None,
                args: BTreeMap::new(),
            },
        }
    }
}

/// `rest.take` step 4 (R-2): no encounter held, then a record for the actor.
///
/// A finished but unreleased encounter still counts as held.
fn rest_precondition(world: &World, operation: &Operation) -> Result<(), HandlerRefusal> {
    if world.combat().is_some() {
        return Err(HandlerRefusal::Rule("rest.in_encounter"));
    }
    if world.creatures().get(operation.actor).is_none() {
        return Err(HandlerRefusal::Rule("rest.no_record"));
    }
    Ok(())
}

/// `rest.take` step 5 (R-3): one rest event over every pool of the actor's record.
fn rest_run(
    context: &mut OperationContext<'_>,
    operation: &Operation,
) -> Result<(), HandlerRefusal> {
    let Some(DataValue::ObjectRef(rest)) = operation.args.get(REST) else {
        panic!("step 2 checked the rest argument");
    };
    context.refresh_record_pools(operation.actor, RefreshEvent::Rest(RestId(*rest)))?;
    Ok(())
}

/// The destination of an `area.travel` call that passed steps 1–2; panics
/// on a call step 2 would have refused (as `CombatVerb::action`).
pub(crate) fn travel_destination(operation: &Operation) -> Ulid {
    let Some(DataValue::ObjectRef(to)) = operation.args.get(TO) else {
        panic!("area.travel passed step 2 without an object-ref `to`");
    };
    *to
}

/// A transfer refusal as an operation refusal (Reading 16): a preflight error
/// is a step-4 rule id, a journal error is a step-7 commit refusal.
pub(crate) fn travel_refusal(error: AreaError) -> OperationRefusal {
    let rule = match error {
        AreaError::UnboundSource => "area.unbound_source",
        AreaError::UnboundDestination => "area.unbound_destination",
        AreaError::SameArea { .. } => AREA_SAME_AREA,
        AreaError::AbsentEntity { .. } => "area.absent_entity",
        AreaError::CombatParticipant { .. } => "area.combat_participant",
        AreaError::ScheduledEntity { .. } => "area.scheduled_entity",
        AreaError::InvalidTransform { .. } => "area.invalid_transform",
        AreaError::PlacementInUse { .. } => "area.placement_in_use",
        AreaError::ScriptState { .. } => "area.script_state",
        AreaError::SourceHistory(error) | AreaError::DestinationHistory(error) => {
            return OperationRefusal::Commit(error);
        }
    };
    OperationRefusal::Precondition(HandlerRefusal::Rule(rule))
}

/// The built-in signatures and entries, ascending by id.
pub(super) fn builtin_table() -> Vec<(ActionSignature, Entry)> {
    let bare = |id: &str| ActionSignature {
        action_id: id.to_owned(),
        parameters: Vec::new(),
    };
    vec![
        (
            ActionSignature {
                action_id: AREA_TRAVEL.to_owned(),
                parameters: vec![ActionParameter {
                    name: TO.to_owned(),
                    value_type: ValueType::ObjectRef,
                    required: true,
                }],
            },
            Entry::Travel,
        ),
        (bare(COMBAT_END_TURN), Entry::Combat(CombatVerb::EndTurn)),
        (bare(COMBAT_STOP), Entry::Combat(CombatVerb::Stop)),
        (
            ActionSignature {
                action_id: COMBAT_USE_ABILITY.to_owned(),
                parameters: vec![ActionParameter {
                    name: ABILITY.to_owned(),
                    value_type: ValueType::ObjectRef,
                    required: true,
                }],
            },
            Entry::Combat(CombatVerb::UseAbility),
        ),
        (
            ActionSignature {
                action_id: REST_TAKE.to_owned(),
                parameters: vec![ActionParameter {
                    name: REST.to_owned(),
                    value_type: ValueType::ObjectRef,
                    required: true,
                }],
            },
            Entry::Handler(OperationHandler {
                target: TargetRule::Forbidden,
                changes: StoreSet::EMPTY.with(Store::Creatures),
                precondition: rest_precondition,
                run: rest_run,
            }),
        ),
    ]
}
