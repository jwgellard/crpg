//! `HistoryWorld::apply_operation`: A1.3 steps 1, 2 and 4–7 for one operation
//! (T182c, ADR-0039 A1.3), and `apply_combat`, the combat built-ins' steps 4–7
//! (T182d), which `perform_action` also enters through.
//!
//! It lives under `history` because it reads the wrapper's private world and
//! calls `commit`, the only writer of the journal. No text here encodes JSON:
//! the call text is the registry's, written by `crpg-data` (the T8 guard).

use crpg_core::EntityId;

use crate::area::{preflight, transfer_history_entity};
use crate::campaign::CampaignState;
use crate::combat::{
    perform_action_tracked, validate_action, ActionOutcome, CombatAction, CombatError,
};
use crate::operation::{
    travel_refusal, Applied, Entry, HandlerRefusal, Operation, OperationContext, OperationRefusal,
    OperationRegistry, Store, AREA_NO_CAMPAIGN, COMBAT_CHANGES,
};

use super::event::{HistoryError, HistoryEvent};
use super::{push_transition, resolved_event, translate_legacy, HistoryWorld};

/// Why `apply_combat` stopped; each variant is one A1.3 step's refusal.
#[derive(Debug)]
pub(super) enum CombatStop {
    /// Step 4: `validate_action` refused on the live world.
    Precondition(CombatError),
    /// Step 5: `perform_action_tracked` refused on the staged clone.
    Run(CombatError),
    /// Step 6: the run changed a store `COMBAT_CHANGES` does not declare.
    Undeclared(Store),
    /// Step 7: the history commit refused the staged result.
    Commit(HistoryError),
}

impl HistoryWorld {
    /// A1.3 steps 1, 2 and 4–7 for one operation; a refusal commits nothing.
    ///
    /// In order: the registry's id and argument checks (`registry.check`, a
    /// refusal returned as is); the handler's precondition on the live world
    /// (`Precondition`); the handler's run on one staged clone through an
    /// [`OperationContext`] (`Budget` whenever the unit budget was exhausted,
    /// whatever the run returned, else `Run`); the declared-change check
    /// (`NotAllowedChange`, first undeclared store in `Store::ALL` order); and
    /// the commit of `Operation` followed by each drained legacy event in drain
    /// order (`Commit`). Every refusal leaves the wrapper byte-identical: the
    /// staged clone, its RNG draws and its entity allocation are discarded.
    /// Steps 3 (authority) and 8 (publication) are the host's.
    pub fn apply_operation(
        &mut self,
        registry: &OperationRegistry,
        operation: &Operation,
    ) -> Result<Applied, OperationRefusal> {
        let (entry, call) = registry.check(operation)?;
        self.apply_checked(entry, call, operation, None)
    }

    /// A1.3 steps 4–7 for an entry that passed steps 1–2, with the campaign's
    /// state when the operation runs in a campaign (T184c). The staged state is
    /// published only after `commit` succeeded; every refusal leaves the wrapper
    /// and the state byte-identical (AT26).
    pub(crate) fn apply_checked(
        &mut self,
        entry: &Entry,
        call: String,
        operation: &Operation,
        campaign: Option<&mut CampaignState>,
    ) -> Result<Applied, OperationRefusal> {
        let handler = match entry {
            Entry::Combat(verb) => {
                return match self.apply_combat(&verb.action(operation)) {
                    Ok(outcome) => Ok(Applied::Combat(outcome)),
                    Err(CombatStop::Precondition(error)) => Err(OperationRefusal::Precondition(
                        HandlerRefusal::Combat(error),
                    )),
                    Err(CombatStop::Run(error)) => {
                        Err(OperationRefusal::Run(HandlerRefusal::Combat(error)))
                    }
                    Err(CombatStop::Undeclared(store)) => {
                        Err(OperationRefusal::NotAllowedChange { store })
                    }
                    Err(CombatStop::Commit(error)) => Err(OperationRefusal::Commit(error)),
                };
            }
            Entry::Handler(handler) => handler,
            Entry::Travel => {
                return Err(OperationRefusal::Precondition(HandlerRefusal::Rule(
                    AREA_NO_CAMPAIGN,
                )));
            }
        };
        (handler.precondition)(&self.world, operation).map_err(OperationRefusal::Precondition)?;
        let mut staged = self.world.clone();
        let mut staged_state = campaign.as_deref().cloned();
        let mut context = OperationContext::with_campaign(
            &mut staged,
            staged_state.as_mut(),
            operation.actor,
            operation.target,
        );
        let ran = (handler.run)(&mut context, operation);
        if context.exhausted() {
            return Err(OperationRefusal::Budget);
        }
        ran.map_err(OperationRefusal::Run)?;
        let undeclared = Store::ALL
            .into_iter()
            .filter(|store| !handler.changes.contains(*store))
            .find(|store| {
                self.world.store_differs(&staged, *store)
                    || match (campaign.as_deref(), staged_state.as_ref()) {
                        (Some(live), Some(next)) => live.store_differs(next, *store),
                        _ => false,
                    }
            });
        if let Some(store) = undeclared {
            return Err(OperationRefusal::NotAllowedChange { store });
        }
        let drained = staged.events_mut().drain();
        let tick = staged.tick();
        let mut events = Vec::with_capacity(drained.len() + 1);
        events.push(HistoryEvent::Operation {
            id: operation.id.clone(),
            actor: operation.actor,
            target: operation.target,
            call,
        });
        for envelope in &drained {
            events.push(translate_legacy(&envelope.payload));
        }
        self.commit(staged, events, tick)
            .map_err(OperationRefusal::Commit)?;
        if let (Some(live), Some(next)) = (campaign, staged_state) {
            *live = next;
        }
        Ok(Applied::Done)
    }

    /// `area.travel` steps 4–7 (T184d): `self` is the actor's area,
    /// `destination` another held area. Runs `preflight` read-only; then, on
    /// clones, commits `Operation` to the source and calls
    /// `transfer_history_entity`; publishes both clones only if both succeed.
    /// Returns the new destination id.
    pub(crate) fn apply_travel(
        &mut self,
        destination: &mut HistoryWorld,
        operation: &Operation,
        call: String,
    ) -> Result<EntityId, OperationRefusal> {
        preflight(&self.world, &destination.world, operation.actor).map_err(travel_refusal)?;
        let mut source = self.clone();
        let world = source.world.clone();
        let tick = world.tick();
        let event = HistoryEvent::Operation {
            id: operation.id.clone(),
            actor: operation.actor,
            target: None,
            call,
        };
        source
            .commit(world, vec![event], tick)
            .map_err(OperationRefusal::Commit)?;
        let mut staged = destination.clone();
        let moved = transfer_history_entity(&mut source, &mut staged, operation.actor)
            .map_err(travel_refusal)?;
        *self = source;
        *destination = staged;
        Ok(moved)
    }

    /// Steps 4–7 of a combat built-in: the one path for `perform_action` and
    /// `apply_operation` (T182d).
    ///
    /// Step 4 is `validate_action` on the live world; step 5 is
    /// `perform_action_tracked` on one staged clone (it validates again on
    /// equal state, so every error and its precedence is today's); step 6 is
    /// the declared-change check against `COMBAT_CHANGES`; step 7 commits
    /// exactly today's `perform_action` events, with no `Operation` envelope.
    pub(super) fn apply_combat(
        &mut self,
        action: &CombatAction,
    ) -> Result<Option<ActionOutcome>, CombatStop> {
        validate_action(&self.world, action).map_err(CombatStop::Precondition)?;
        let mut world = self.world.clone();
        let (outcome, facts) =
            perform_action_tracked(&mut world, action).map_err(CombatStop::Run)?;
        if let Some(store) = self.world.undeclared_change(&world, COMBAT_CHANGES) {
            return Err(CombatStop::Undeclared(store));
        }
        let drained = world.events_mut().drain();
        let tick = world.tick();
        let mut events = Vec::with_capacity(drained.len() + 2);
        if let Some(ref produced) = outcome {
            events.push(resolved_event(produced));
        }
        for envelope in &drained {
            events.push(translate_legacy(&envelope.payload));
        }
        push_transition(&mut events, &facts);
        self.commit(world, events, tick)
            .map_err(CombatStop::Commit)?;
        Ok(outcome)
    }
}
