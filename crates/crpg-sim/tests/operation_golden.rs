//! T182d C9: the three golden schedules, run through the operation path.
//!
//! Each schedule is the one the golden tests pin, included by `#[path]` so
//! there is one source. Here every combat submission goes through
//! `apply_operation` on the built-in registry, and the run must equal the
//! direct `perform_action` run, hash for hash. The golden tests themselves
//! keep pinning the direct run to the committed goldens, and since
//! `perform_action` now enters through `apply_combat`, so does every golden.

#[allow(dead_code)]
mod support;

#[path = "support/movement_schedule.rs"]
mod movement_schedule;

#[allow(dead_code)]
#[path = "support/history_schedule.rs"]
mod history_schedule;

#[allow(dead_code)]
#[path = "support/history_v2_schedule.rs"]
mod history_v2_schedule;

#[path = "support/history_v3_schedule.rs"]
mod history_v3_schedule;

use crpg_sim::{
    history_hash, ActionOutcome, Applied, CombatAction, HandlerRefusal, HistoryError, HistoryWorld,
    OperationRefusal, OperationRegistry,
};

/// A combat submission through the operation path, with the refusal mapped
/// back to the `perform_action` error it must be (C-5).
fn via_operation(
    history: &mut HistoryWorld,
    action: &CombatAction,
) -> Result<Option<ActionOutcome>, HistoryError> {
    match history.apply_operation(&OperationRegistry::builtins(), &action.to_operation()) {
        Ok(Applied::Combat(outcome)) => Ok(outcome),
        Err(
            OperationRefusal::Precondition(HandlerRefusal::Combat(error))
            | OperationRefusal::Run(HandlerRefusal::Combat(error)),
        ) => Err(HistoryError::Combat(error)),
        Err(OperationRefusal::Commit(error)) => Err(error),
        other => panic!("a combat operation ended as {other:?}"),
    }
}

/// C9 (v1): hashes, journal and final wrapper equal the direct run's.
#[test]
fn golden_schedules_run_through_operations() {
    let direct = history_schedule::run_golden_schedule();
    let routed = history_schedule::run_golden_schedule_with(via_operation);
    assert_eq!(routed.hashes, direct.hashes);
    assert_eq!(routed.journal, direct.journal);
    assert_eq!(history_hash(&routed.world), history_hash(&direct.world));

    let direct = history_v2_schedule::run_golden_schedule();
    let routed = history_v2_schedule::run_golden_schedule_with(via_operation);
    assert_eq!(routed.hashes, direct.hashes);
    assert_eq!(routed.journal, direct.journal);
    assert_eq!(history_hash(&routed.world), history_hash(&direct.world));

    let direct = history_v3_schedule::run_golden_schedule();
    let routed = history_v3_schedule::run_golden_schedule_with(via_operation);
    assert_eq!(routed.hashes, direct.hashes);
    assert_eq!(routed.versions, direct.versions);
}

/// The runs above are not vacuous: each schedule submits combat actions, and
/// the routed v1 and v2 journals really are the direct ones with no
/// `Operation` event in them.
#[test]
fn routed_runs_journal_no_operation_envelope() {
    let routed = history_schedule::run_golden_schedule_with(via_operation);
    assert!(!routed.journal.is_empty());
    assert!(routed
        .journal
        .iter()
        .all(|envelope| !matches!(envelope.payload, crpg_sim::HistoryEvent::Operation { .. })));
    let routed = history_v2_schedule::run_golden_schedule_with(via_operation);
    assert!(!routed.journal.is_empty());
    assert!(routed
        .journal
        .iter()
        .all(|envelope| !matches!(envelope.payload, crpg_sim::HistoryEvent::Operation { .. })));
}
