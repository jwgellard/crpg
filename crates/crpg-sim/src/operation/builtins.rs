//! The engine's combat built-ins and the `CombatAction` adapter (T182d,
//! ADR-0039 A1.5).
//!
//! The three [`CombatAction`] variants are three operations,
//! `combat.use_ability`, `combat.end_turn` and `combat.stop`. They run no
//! handler and no context: `HistoryWorld::apply_combat` is their one
//! staged resolution, and they journal exactly what `perform_action` always
//! journaled, with no `Operation` envelope (Reading 8).

use std::collections::BTreeMap;

use crpg_data::{ActionParameter, ActionSignature, DataValue, ValueType};

use crate::combat::CombatAction;
use crate::operation::context::{Store, StoreSet};
use crate::operation::registry::{Entry, TargetRule};
use crate::operation::{Operation, COMBAT_END_TURN, COMBAT_STOP, COMBAT_USE_ABILITY};

/// The one parameter of `combat.use_ability`.
const ABILITY: &str = "ability";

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

/// The built-in signatures and entries, ascending by id.
pub(super) fn builtin_table() -> Vec<(ActionSignature, Entry)> {
    let bare = |id: &str| ActionSignature {
        action_id: id.to_owned(),
        parameters: Vec::new(),
    };
    vec![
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
    ]
}
