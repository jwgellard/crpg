//! Event-page passes inside host operations (T168b; ADR-0008, ADR-0022).
//!
//! A bound [`Host`] hands the journaled deaths of every operation to its
//! campaign interpreter in that same operation, so a page's quest move lands
//! in the operation's own capture record; a tick additionally resumes every
//! holder that came due. The interpreter runs through
//! [`HistoryWorld::run_script`](crpg_sim::HistoryWorld::run_script), so a page
//! can change script state only and its holder `Spawned`/`Despawned`
//! envelopes are journaled like any other operation's.
//!
//! Nothing here is saved: the binding and the kept runs are host state, like
//! the navigation mesh (Reading 9).

use crpg_script::{Interpreter, Limits, ScriptEvent};
use crpg_sim::{HistoryEvent, SimEvent};

use super::{Host, HostError, PageRun, PageTrigger, HELD, MAX_PAGE_RUNS};

/// A bound page runner and the limits its passes run under (T168 B-1).
#[derive(Debug)]
pub(super) struct BoundPages {
    /// The campaign's frozen pages, quests, subjects and vocabulary.
    pub(super) interpreter: Interpreter,
    /// The per-pass budgets.
    pub(super) limits: Limits,
}

/// What one pass did (T168 B-3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PassResult {
    /// Unbound, or nothing to hand the pages.
    NotRun,
    /// The pass ran; `journaled` is whether it committed at least one
    /// envelope.
    Ran {
        /// Whether the pass committed at least one envelope.
        journaled: bool,
    },
}

impl Host {
    /// The `Died` payloads of `(before, after]` as page events (T168 B-2).
    ///
    /// Read from the sim journal in journal order, before the range is
    /// acknowledged. A death without a placement is dropped; every other
    /// payload is ignored.
    pub(super) fn page_events(
        &self,
        before: u64,
        after: u64,
    ) -> Result<Vec<ScriptEvent>, HostError> {
        let events = self.read_events(before, after)?;
        let world = self.held().world();
        Ok(events
            .iter()
            .filter_map(|envelope| match &envelope.payload {
                HistoryEvent::Died { entity } => {
                    ScriptEvent::from_sim(&SimEvent::Died { entity: *entity }, world)
                }
                _ => None,
            })
            .collect())
    }

    /// Runs the pass for an operation's own range `(before, last_sequence()]`
    /// (T168 B-4).
    pub(super) fn run_page_pass_range(
        &mut self,
        trigger: PageTrigger,
        before: u64,
    ) -> Result<PassResult, HostError> {
        if self.pages.is_none() {
            return Ok(PassResult::NotRun);
        }
        let after = self.held().last_sequence();
        let events = self.page_events(before, after)?;
        self.run_page_pass(trigger, events)
    }

    /// Runs one pass over `events` (T168 B-3).
    ///
    /// Unbound, or with nothing to do, it is a no-op. A committed pass is
    /// kept as a [`PageRun`], oldest dropped beyond [`MAX_PAGE_RUNS`]. A
    /// refused pass commits nothing, keeps no run and returns the invariant.
    pub(super) fn run_page_pass(
        &mut self,
        trigger: PageTrigger,
        events: Vec<ScriptEvent>,
    ) -> Result<PassResult, HostError> {
        let Some(bound) = self.pages.as_ref() else {
            return Ok(PassResult::NotRun);
        };
        let due = !self.held().world().due_continuations().is_empty();
        if events.is_empty() && !(trigger == PageTrigger::Tick && due) {
            return Ok(PassResult::NotRun);
        }
        let before = self.held().last_sequence();
        let key = self.area_key();
        let outcome = self
            .campaign
            .area_mut(key, |history| {
                history.run_script(|world| bound.interpreter.advance(world, &events, bound.limits))
            })
            .expect(HELD);
        match outcome {
            Ok(report) => {
                let journaled = self.held().last_sequence() > before;
                let run = PageRun {
                    tick: self.server_tick(),
                    trigger,
                    report,
                };
                if self.page_runs.len() >= MAX_PAGE_RUNS {
                    self.page_runs.pop_front();
                }
                self.page_runs.push_back(run);
                Ok(PassResult::Ran { journaled })
            }
            Err(_) => Err(HostError::Invariant("page pass refused by the history")),
        }
    }
}
