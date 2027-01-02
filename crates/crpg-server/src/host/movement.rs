//! Navigation binding and trusted movement (F0d-2: moved out of `host.rs`, text unchanged).

use crpg_core::{EntityId, Fx16_16};
use crpg_sim::{
    validate_action, validate_move, CombatAction, HistoryError, MoveError, MoveOutcome, MoveRoute,
    NavRevision, RouteTag,
};

use crate::capture::HostOp;
use crate::nav::{area_mesh, plan_route, HostNav, RouteRefusal};

use super::{Host, HostError, NavBinding, HOST_ROUTE_TAG};

impl Host {
    // -- navigation and trusted movement (T037a) ---------------------------

    /// Binds `mesh` as this host's navigation mesh (H1) and reports what the
    /// binding did.
    ///
    /// Precedence: [`Closed`](HostError::Closed). The revision is BLAKE3 of
    /// the mesh's canonical bytes; [`HistoryWorld::bind_nav`] clears every
    /// route computed on another revision (an `Err` is
    /// `Invariant("nav binding refused")`), then every mover whose position
    /// `locate`s to no polygon is placed at its `nearest_on_mesh`, ascending
    /// [`EntityId`] (`Invariant("nav placement refused")`). The host keeps the
    /// mesh and its revision, replacing any earlier one. Zero events: no
    /// record and no publication (Reading 21).
    pub fn bind_nav_mesh(&mut self, mesh: crpg_nav::NavMesh) -> Result<NavBinding, HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        let revision = NavRevision::of_bytes(&mesh.to_canonical_bytes());
        let cleared = self
            .with_area(|history| history.bind_nav(revision))
            .map_err(|_| HostError::Invariant("nav binding refused"))?;
        let mut off_mesh: Vec<(EntityId, [Fx16_16; 3])> = self
            .held()
            .world()
            .movers()
            .iter()
            .filter(|(_, mover)| mesh.locate(mover.position()).is_none())
            .map(|(entity, mover)| (entity, mesh.nearest_on_mesh(mover.position())))
            .collect();
        off_mesh.sort_by_key(|(entity, _)| *entity);
        let mut placed = Vec::with_capacity(off_mesh.len());
        for (entity, position) in off_mesh {
            self.with_area(|history| history.place(entity, position))
                .map_err(|_| HostError::Invariant("nav placement refused"))?;
            placed.push(entity);
        }
        self.nav = Some(HostNav { mesh, revision });
        Ok(NavBinding {
            revision,
            cleared,
            placed,
        })
    }

    /// Binds the mesh H1 bakes from an area's two bounds (Reading 2).
    ///
    /// Precedence: [`Closed`](HostError::Closed), then
    /// [`NavBake`](HostError::NavBake) for bounds that do not bake, refused
    /// with nothing changed; then [`bind_nav_mesh`](Self::bind_nav_mesh).
    pub fn bind_area_bounds(
        &mut self,
        min: [Fx16_16; 3],
        max: [Fx16_16; 3],
    ) -> Result<NavBinding, HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        let mesh = area_mesh(min, max).map_err(HostError::NavBake)?;
        self.bind_nav_mesh(mesh)
    }

    /// The bound mesh's revision; `None` before a binding and after a restore
    /// (Reading 3: the mesh is host state, never checkpointed).
    pub fn nav_revision(&self) -> Option<NavRevision> {
        self.nav.as_ref().map(|nav| nav.revision)
    }

    /// M6: a trusted placement (area arrival, a later spawn).
    ///
    /// Precedence: [`Closed`](HostError::Closed), then the sim's
    /// `AbsentEntity`, `NotMover` and `OutOfBounds { index: 0 }` as
    /// [`Move`](HostError::Move), refused; any other history refusal is
    /// `Invariant("history refused a host operation")`. Clears the mover's
    /// route and needs no mesh.
    pub fn place(&mut self, entity: EntityId, position: [Fx16_16; 3]) -> Result<(), HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        self.require_attached()?;
        match self.with_area(|history| history.place(entity, position)) {
            Ok(()) => Ok(()),
            Err(HistoryError::Move(error)) => Err(HostError::Move(error)),
            Err(_) => Err(HostError::Invariant("history refused a host operation")),
        }
    }

    /// W7: a trusted real-time or exploration route to `destination`.
    ///
    /// Precedence: [`Closed`](HostError::Closed), then
    /// [`plan_route`](crate::nav)'s refusals ([`NoNavMesh`](HostError::NoNavMesh),
    /// [`Move`](HostError::Move), [`NoPath`](HostError::NoPath)), then the
    /// sim's `set_route` refusals (`DeadCombatant`, `TurnBased`, a route
    /// check) as [`Move`](HostError::Move); a refusal changes nothing. Returns
    /// the tag of the route it replaced. Tagged [`HOST_ROUTE_TAG`]; zero
    /// events, no record, no publication.
    pub fn move_to(
        &mut self,
        actor: EntityId,
        destination: [Fx16_16; 3],
    ) -> Result<Option<RouteTag>, HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        self.require_attached()?;
        let route = self.host_route(actor, destination)?;
        match self.with_area(|history| history.set_route(actor, route)) {
            Ok(replaced) => Ok(replaced),
            Err(HistoryError::Move(error)) => Err(HostError::Move(error)),
            Err(_) => Err(HostError::Invariant("history refused a host operation")),
        }
    }

    /// W7: clears `actor`'s route and returns its tag.
    ///
    /// Precedence: [`Closed`](HostError::Closed), then the sim's
    /// `AbsentEntity` and `NotMover` as [`Move`](HostError::Move), refused.
    /// Zero events, no record, no publication.
    pub fn halt(&mut self, actor: EntityId) -> Result<Option<RouteTag>, HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        self.require_attached()?;
        match self.with_area(|history| history.clear_route(actor)) {
            Ok(cleared) => Ok(cleared),
            Err(HistoryError::Move(error)) => Err(HostError::Move(error)),
            Err(_) => Err(HostError::Invariant("history refused a host operation")),
        }
    }

    /// W7: a trusted turn-based move (W4), recorded as a `HostOp::Action`
    /// host record.
    ///
    /// Checks in order: [`Closed`](HostError::Closed), the host-record
    /// reservation ([`CaptureFull`](HostError::CaptureFull)), the turn through
    /// `validate_action(EndTurn { actor })`
    /// ([`Combat`](HostError::Combat)), [`plan_route`](crate::nav) as
    /// [`move_to`](Self::move_to), `validate_move` (a `Combat(_)` refusal is
    /// [`Combat`](HostError::Combat), any other [`Move`](HostError::Move)),
    /// then `HistoryWorld::perform_move`. Steps 1 to 6 are refused on failure.
    /// The T141 tail records the one `Moved` envelope as one host record and
    /// publishes it to v3 sessions; the sim's outcome is returned. It never
    /// moves `executions()` and delivers nothing to a v1/v2 session.
    pub fn host_move(
        &mut self,
        actor: EntityId,
        destination: [Fx16_16; 3],
    ) -> Result<MoveOutcome, HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        self.require_attached()?;
        self.reserve_host_record()?;
        validate_action(self.held().world(), &CombatAction::EndTurn { actor })
            .map_err(HostError::Combat)?;
        let route = self.host_route(actor, destination)?;
        match validate_move(self.held().world(), actor, &route) {
            Ok(_) => {}
            Err(MoveError::Combat(error)) => return Err(HostError::Combat(error)),
            Err(error) => return Err(HostError::Move(error)),
        }
        let before = self.held().last_sequence();
        let outcome = match self.with_area(|history| history.perform_move(actor, &route)) {
            Ok(outcome) => outcome,
            Err(HistoryError::Move(error)) => return Err(HostError::Move(error)),
            Err(_) => return Err(HostError::Invariant("history refused a host operation")),
        };
        self.complete_host_op(HostOp::Action, before)?;
        Ok(outcome)
    }

    /// A-7 step 2: the one route computation with its refusals mapped.
    pub(super) fn host_route(
        &self,
        actor: EntityId,
        destination: [Fx16_16; 3],
    ) -> Result<MoveRoute, HostError> {
        plan_route(
            self.nav.as_ref(),
            self.held().world(),
            actor,
            destination,
            HOST_ROUTE_TAG,
        )
        .map_err(|refusal| match refusal {
            RouteRefusal::NoNavMesh => HostError::NoNavMesh,
            RouteRefusal::Move(error) => HostError::Move(error),
            RouteRefusal::Nav(error) => HostError::NoPath(error),
        })
    }
}
