//! The one operation entry (ADR-0039 A1.3; T195).
//!
//! `Host::enter_operation` runs A1.3 steps 1–7 for any [`Operation`]: the
//! registry's id and argument checks, authority, then
//! `Campaign::apply_operation` (T200b). It reserves nothing and runs no tail: its
//! caller reserves first and then finishes step 8 through `commit_accepted`
//! (a peer command) or `complete_host_op` (a host operation).

use crpg_sim::{
    Applied, CampaignApplied, HandlerRefusal, HistoryError, Operation, OperationRefusal,
};

use super::{Accepted, Host, HostError, PeerHandle, TRAVEL};

/// Who submits an operation, which decides A1.3 step 3.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum OperationAuthority {
    /// A bound peer: its control grant must hold the operation's actor.
    Peer(PeerHandle),
    /// The server itself: the AI, the turn timer, the approach strike; later
    /// the page pass and X3.
    Server,
}

/// Why the entry refused; `step()` names the first A1.3 step that failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum OperationRejection {
    /// Step 3: the peer is not bound or does not control the actor.
    Authority,
    /// Steps 1, 2 and 4–7: the registry's or the sim's refusal, unchanged.
    Sim(OperationRefusal),
}

impl OperationRejection {
    /// 3 for `Authority`, else the sim refusal's own `step()`.
    #[cfg(test)]
    pub(super) fn step(&self) -> u8 {
        match self {
            Self::Authority => 3,
            Self::Sim(refusal) => refusal.step(),
        }
    }
}

impl Host {
    /// A1.3 steps 1–7 for one operation (ADR-0039): the registry's id and
    /// argument checks, authority, then `HistoryWorld::apply_operation`. A
    /// refusal commits nothing. No reservation, no tail: the caller reserves
    /// first and runs step 8 through `commit_accepted` or `complete_host_op`.
    pub(super) fn enter_operation(
        &mut self,
        authority: OperationAuthority,
        operation: &Operation,
    ) -> Result<Accepted, OperationRejection> {
        // Steps 1 and 2.
        self.registry
            .admit(operation)
            .map_err(OperationRejection::Sim)?;
        // Step 3: a peer must be bound and control the actor; the server passes.
        if let OperationAuthority::Peer(peer) = authority {
            let controls = self
                .sessions
                .get(&peer)
                .is_some_and(|session| session.control.binary_search(&operation.actor).is_ok());
            if !controls {
                return Err(OperationRejection::Authority);
            }
        }
        // Steps 4–7.
        let key = self.area_key();
        match self
            .campaign
            .apply_operation(key, &self.registry, operation)
        {
            Ok(CampaignApplied::Area(Applied::Combat(outcome))) => Ok(Accepted::Combat {
                actor: operation.actor,
                target: operation.target,
                outcome,
            }),
            Ok(CampaignApplied::Area(Applied::Done)) => Ok(Accepted::Operation {
                actor: operation.actor,
                target: operation.target,
            }),
            Ok(CampaignApplied::Travel(_)) => panic!("{TRAVEL}"),
            Err(refusal) => Err(OperationRejection::Sim(refusal)),
        }
    }
}

/// What `HistoryWorld::perform_action` returns for the same combat built-in
/// call (T182d C-4), so the v1–v4 and host-action call sites keep their match
/// arms; a refusal no combat built-in gives once steps 1–3 pass is a host
/// fault. `Ok(Ok(a))` is always `Accepted::Combat`.
pub(super) fn as_performed(
    entered: Result<Accepted, OperationRejection>,
) -> Result<Result<Accepted, HistoryError>, HostError> {
    match entered {
        Ok(accepted @ Accepted::Combat { .. }) => Ok(Ok(accepted)),
        Ok(Accepted::Operation { .. } | Accepted::Control { .. }) => Err(HostError::Invariant(
            "combat operation applied as another kind",
        )),
        Err(OperationRejection::Sim(
            OperationRefusal::Precondition(HandlerRefusal::Combat(error))
            | OperationRefusal::Run(HandlerRefusal::Combat(error)),
        )) => Ok(Err(HistoryError::Combat(error))),
        Err(OperationRejection::Sim(OperationRefusal::Commit(error))) => Ok(Err(error)),
        Err(OperationRejection::Sim(OperationRefusal::NotAllowedChange { .. })) => Err(
            HostError::Invariant("combat built-in changed an undeclared store"),
        ),
        Err(OperationRejection::Authority) => Err(HostError::Invariant(
            "resolved actor failed operation authority",
        )),
        Err(OperationRejection::Sim(_)) => {
            Err(HostError::Invariant("combat operation failed the entry"))
        }
    }
}
