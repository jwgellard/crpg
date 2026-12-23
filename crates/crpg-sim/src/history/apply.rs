//! `HistoryWorld::apply_operation`: A1.3 steps 1, 2 and 4–7 for one handler
//! operation (T182c, ADR-0039 A1.3).
//!
//! It lives under `history` because it reads the wrapper's private world and
//! calls `commit`, the only writer of the journal. No text here encodes JSON:
//! the call text is the registry's, written by `crpg-data` (the T8 guard).

use crate::operation::{Applied, Operation, OperationContext, OperationRefusal, OperationRegistry};

use super::event::HistoryEvent;
use super::{translate_legacy, HistoryWorld};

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
        let (handler, call) = registry.check(operation)?;
        (handler.precondition)(&self.world, operation).map_err(OperationRefusal::Precondition)?;
        let mut staged = self.world.clone();
        let mut context = OperationContext::new(&mut staged, operation.actor, operation.target);
        let ran = (handler.run)(&mut context, operation);
        if context.exhausted() {
            return Err(OperationRefusal::Budget);
        }
        ran.map_err(OperationRefusal::Run)?;
        if let Some(store) = self.world.undeclared_change(&staged, handler.changes) {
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
        Ok(Applied::Done)
    }
}
