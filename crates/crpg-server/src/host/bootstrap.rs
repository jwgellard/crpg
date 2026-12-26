//! Host bootstrap: the one `attach` binding of a compiled definition (T196b,
//! ADR-0039 A3.4, A1.2).

use std::fmt;

use crpg_core::Ulid;
use crpg_game::{Digest, GameDefinition};
use crpg_script::{Limits, PageProblem, PageVocabulary};
use crpg_sim::{HandlerBinding, HistoryError, OperationRegistry, RegistryError};

use crate::nav::area_mesh;

use super::{Host, HostError, HostSettings};

/// What a hosting brings to `start` and `attach` (ADR-0039 A3.4, A3.7).
#[derive(Debug, Clone)]
pub struct Bootstrap {
    /// The hosting's settings: its preset (`single_player()` embedded,
    /// `multiplayer()` dedicated) with its own overrides. `attach` applies it.
    pub settings: HostSettings,
    /// Trusted handlers for the definition's declared operations; empty until F13.
    pub handlers: Vec<HandlerBinding>,
}

/// Why `Host::start` or `Host::attach` refused. `Display`: `Host` and
/// `Registry` delegate; every other variant is `<Variant> at host/bootstrap`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BootstrapError {
    /// The host refused the step; the wrapped error's own text is the display.
    Host(HostError),
    /// The host is already attached to a definition.
    AlreadyAttached,
    /// The saved digest and the definition's digest differ.
    DigestMismatch {
        /// The digest the save carries.
        saved: Digest,
        /// The definition's digest.
        definition: Digest,
    },
    /// The operation registry refused the declared operations and handlers.
    Registry(RegistryError),
    /// The page interpreter refused the compiled pages.
    Pages(Vec<PageProblem>),
    /// The definition authors no bounds for the host's area.
    MissingBounds {
        /// The area that has no bounds.
        area: Ulid,
    },
    /// The opening encounter could not start.
    Opening {
        /// The encounter that could not start.
        encounter: Ulid,
        /// The sim's refusal.
        error: HistoryError,
    },
    /// No ruleset was available for a seat member's creature record.
    RecordRuleset {
        /// The placement that has no ruleset.
        placement: Ulid,
    },
    /// Registering a seat member's creature record failed.
    Record {
        /// The placement whose registration failed.
        placement: Ulid,
        /// The sim's refusal.
        error: HistoryError,
    },
}

impl fmt::Display for BootstrapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Host(error) => write!(f, "{error}"),
            Self::Registry(error) => write!(f, "{error}"),
            Self::AlreadyAttached => write!(f, "AlreadyAttached at host/bootstrap"),
            Self::DigestMismatch { .. } => write!(f, "DigestMismatch at host/bootstrap"),
            Self::Pages(_) => write!(f, "Pages at host/bootstrap"),
            Self::MissingBounds { .. } => write!(f, "MissingBounds at host/bootstrap"),
            Self::Opening { .. } => write!(f, "Opening at host/bootstrap"),
            Self::RecordRuleset { .. } => write!(f, "RecordRuleset at host/bootstrap"),
            Self::Record { .. } => write!(f, "Record at host/bootstrap"),
        }
    }
}

impl std::error::Error for BootstrapError {}

/// The definition binding held by an attached host (T196c and T196d extend
/// it).
#[derive(Debug)]
pub(super) struct Attachment {
    /// The definition's content digest.
    digest: Digest,
}

/// The bundle id of the host-built operation registry: `u(0)`, so an attached
/// registry with no declared operation equals `OperationRegistry::builtins()`.
const HOST_OPERATION_BUNDLE: Ulid = Ulid::from_u128(0);

impl Host {
    /// Binds this host to a compiled `definition` (ADR-0039 A3.4): the page
    /// interpreter, bounds and navigation mesh, settings, operation registry
    /// and attachment digest (T196b B-1, B-2).
    ///
    /// Precedence, read-only, first failure wins: closed, already attached,
    /// `now_ms` before the last accepted time, a zero turn timer, the
    /// registry, the interpreter, the area's bounds, then the mesh bake. A
    /// refused call changes nothing.
    pub fn attach(
        &mut self,
        definition: &GameDefinition,
        now_ms: u64,
        bootstrap: Bootstrap,
    ) -> Result<(), BootstrapError> {
        if self.closed {
            return Err(BootstrapError::Host(HostError::Closed));
        }
        if self.is_attached() {
            return Err(BootstrapError::AlreadyAttached);
        }
        self.check_time(now_ms).map_err(BootstrapError::Host)?;
        let Bootstrap { settings, handlers } = bootstrap;
        if settings.turn_timer_ms == Some(0) {
            return Err(BootstrapError::Host(HostError::InvalidSettings));
        }
        let registry = OperationRegistry::new(
            HOST_OPERATION_BUNDLE,
            definition.operations().declared_signatures(),
            handlers,
        )
        .map_err(BootstrapError::Registry)?;
        let interpreter = definition
            .build_interpreter(PageVocabulary::builtin())
            .map_err(BootstrapError::Pages)?;
        let area = self
            .history
            .world()
            .area()
            .unwrap_or(definition.entry().area);
        let Some(bounds) = definition.area_bounds().get(&area) else {
            return Err(BootstrapError::MissingBounds { area });
        };
        let mesh = area_mesh(bounds.min, bounds.max)
            .map_err(|error| BootstrapError::Host(HostError::NavBake(error)))?;

        self.bind_nav_mesh(mesh).map_err(BootstrapError::Host)?;
        self.bind_event_pages(interpreter, Limits::DEFAULT)
            .map_err(BootstrapError::Host)?;
        self.set_settings(settings, now_ms)
            .map_err(BootstrapError::Host)?;
        self.registry = registry;
        self.attached = Some(Attachment {
            digest: definition.identity().digest,
        });
        Ok(())
    }

    /// Whether [`attach`](Self::attach) has bound this host to a definition.
    pub fn is_attached(&self) -> bool {
        self.attached.is_some()
    }

    /// The attached definition's content digest (T196e adds the saved one).
    pub fn definition_digest(&self) -> Option<Digest> {
        self.attached.as_ref().map(|attachment| attachment.digest)
    }
}
