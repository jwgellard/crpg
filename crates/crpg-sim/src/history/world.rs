//! `HistoryWorld`'s typed transactional operations and its `Default` impl (S2: moved out of `history.rs`, text unchanged).

use crpg_core::{EntityId, Tick, Ulid};
use crpg_data::{is_operation_id, MAX_OPERATION_ID_BYTES};

use crate::combat::{
    join_encounter as join_encounter_free, leave_encounter_tracked,
    start_encounter_in_mode_tracked, start_encounter_with_members_tracked, ActionOutcome,
    CombatAction, EncounterMode, EncounterSpec, EncounterSummary, TickEvent,
};
use crate::continuation::{OpenDialogue, ScriptContinuation};
use crate::creature::{CreatureSpec, CreatureState, Entrant};
use crate::event::SimEvent;
use crate::movement::{
    perform_move as perform_move_free, write_mirror, MoveOutcome, MoveRoute, MovementFact, Mover,
    NavRevision, RouteTag,
};
use crate::operation::StoreSet;
use crate::transform::Transform;
use crate::world::{EntityMeta, World};

use super::apply::{CombatStop, Recorded};
use super::event::{HistoryEnvelope, HistoryError, HistoryEvent};
use super::{
    envelope_len, is_valid_outcome, push_lead, push_transition, resolved_event, translate_legacy,
    HistoryWorld, Journal, HISTORY_VERSION, HISTORY_VERSION_V1, HISTORY_VERSION_V2,
    HISTORY_VERSION_V3, MAX_HISTORY_BYTES, MAX_HISTORY_EVENTS, MAX_HISTORY_PAGE,
    MAX_HISTORY_STRING_BYTES, MAX_OPERATION_CALL_BYTES,
};

impl HistoryWorld {
    /// A new, empty history world: tick zero, RNG seeded from `seed`, an
    /// empty journal with `acknowledged = 0` and `next_seq = 1`.
    pub fn new(seed: u64) -> Self {
        Self {
            version: HISTORY_VERSION_V1,
            world: World::new(seed),
            acknowledged: 0,
            next_seq: 1,
            pending: Journal::new(),
        }
    }

    /// A new, empty history world whose inner world is bound to the authored
    /// `area` (T027a, ADR-0020); otherwise identical to [`new`](Self::new).
    pub fn new_in_area(seed: u64, area: Ulid) -> Self {
        Self {
            world: World::new_in_area(seed, area),
            ..Self::new(seed)
        }
    }

    /// Attaches an already validated transform to a live entity of the staged
    /// wrapper, journaling nothing. Crate-visible only: the area transfer's
    /// pair transaction uses it after its typed spawn; no public mutable-inner
    /// path exists.
    pub(crate) fn attach_transform(&mut self, entity: EntityId, transform: Transform) {
        debug_assert!(self.world.contains(entity), "attach to a live entity");
        self.world.transforms_mut().insert(entity, transform);
    }

    /// Attaches a mover and its mirror (zero velocity) to a live entity of the
    /// staged wrapper, journaling nothing. Crate-visible only: the area
    /// transfer's pair transaction uses it after `attach_transform`, so the
    /// mirror wins; no public mutable-inner path exists.
    pub(crate) fn attach_mover(&mut self, entity: EntityId, mover: Mover) {
        debug_assert!(self.world.contains(entity), "attach to a live entity");
        write_mirror(&mut self.world, entity, &mover);
        self.world.movers_mut().insert(entity, mover);
    }

    /// Journaled [`World::bind_nav`](crate::World::bind_nav) (T036 B-O6): the
    /// staged operation commits zero events, so it needs no free journal slot
    /// or sequence and never changes `version`.
    pub fn bind_nav(
        &mut self,
        revision: NavRevision,
    ) -> Result<Vec<(EntityId, RouteTag)>, HistoryError> {
        let mut world = self.world.clone();
        let cleared = world.bind_nav(revision);
        let tick = world.tick();
        self.commit(world, Vec::new(), tick)?;
        Ok(cleared)
    }

    /// Journaled [`World::place`](crate::World::place) (T036 B-O6); commits
    /// zero events. A movement failure is [`HistoryError::Move`].
    pub fn place(
        &mut self,
        entity: EntityId,
        position: [crpg_core::Fx16_16; 3],
    ) -> Result<(), HistoryError> {
        let mut world = self.world.clone();
        world.place(entity, position).map_err(HistoryError::Move)?;
        let tick = world.tick();
        self.commit(world, Vec::new(), tick)
    }

    /// Journaled [`World::set_route`](crate::World::set_route) (T036 B-O6);
    /// commits zero events. A movement failure is [`HistoryError::Move`].
    pub fn set_route(
        &mut self,
        entity: EntityId,
        route: MoveRoute,
    ) -> Result<Option<RouteTag>, HistoryError> {
        let mut world = self.world.clone();
        let replaced = world.set_route(entity, route).map_err(HistoryError::Move)?;
        let tick = world.tick();
        self.commit(world, Vec::new(), tick)?;
        Ok(replaced)
    }

    /// Journaled [`World::clear_route`](crate::World::clear_route) (T036
    /// B-O6); commits zero events. A movement failure is
    /// [`HistoryError::Move`].
    pub fn clear_route(&mut self, entity: EntityId) -> Result<Option<RouteTag>, HistoryError> {
        let mut world = self.world.clone();
        let cleared = world.clear_route(entity).map_err(HistoryError::Move)?;
        let tick = world.tick();
        self.commit(world, Vec::new(), tick)?;
        Ok(cleared)
    }

    /// Journaled [`perform_move`](crate::perform_move) (T036c B-C5): one
    /// atomic, pool-paid turn-based move, committing exactly
    /// `[Moved { entity: actor, points }]` and raising the wrapper to
    /// version 3. A movement failure is [`HistoryError::Move`] and commits
    /// nothing.
    pub fn perform_move(
        &mut self,
        actor: EntityId,
        route: &MoveRoute,
    ) -> Result<MoveOutcome, HistoryError> {
        let mut world = self.world.clone();
        let outcome = perform_move_free(&mut world, actor, route).map_err(HistoryError::Move)?;
        let drained = world.events_mut().drain();
        debug_assert!(drained.is_empty(), "a move enqueues no legacy events");
        let tick = world.tick();
        let mut events = Vec::with_capacity(drained.len() + 1);
        for envelope in &drained {
            events.push(translate_legacy(&envelope.payload));
        }
        events.push(HistoryEvent::Moved {
            entity: actor,
            points: route.points.clone(),
        });
        self.commit(world, events, tick)?;
        Ok(outcome)
    }

    /// The wrapper version: 1 until the first RT-capable commit, then 2 (D16);
    /// 3 from the first committed `Moved` (T036c); 4 from the first committed
    /// `Operation` (T182a).
    pub fn version(&self) -> u32 {
        self.version
    }

    /// Immutable view of the privately owned authoritative world.
    ///
    /// Cloning this reference cannot mutate or replace the wrapper's
    /// authority: every store, queue, and RNG accessor reachable through it
    /// needs a mutable borrow the shared reference cannot provide, and so do
    /// the free mutating controllers.
    ///
    /// ```compile_fail
    /// use crpg_sim::HistoryWorld;
    /// let mut history = HistoryWorld::new(0);
    /// history.world().transforms_mut();
    /// ```
    ///
    /// ```compile_fail
    /// use crpg_sim::HistoryWorld;
    /// let mut history = HistoryWorld::new(0);
    /// history.world().events_mut();
    /// ```
    ///
    /// ```compile_fail
    /// use crpg_sim::HistoryWorld;
    /// let mut history = HistoryWorld::new(0);
    /// history.world().rng_mut();
    /// ```
    ///
    /// ```compile_fail
    /// use crpg_sim::{CombatAction, HistoryWorld, perform_action};
    /// let mut history = HistoryWorld::new(0);
    /// let actor = history.world().ids().next().expect("illustrative only");
    /// perform_action(history.world(), &CombatAction::EndTurn { actor });
    /// ```
    pub fn world(&self) -> &World {
        &self.world
    }

    /// Mints an entity and journals one `Spawned` transactionally.
    ///
    /// Capacity rejection preserves entity allocation: the staged id is
    /// discarded with the staged clone.
    pub fn spawn(&mut self, meta: EntityMeta) -> Result<EntityId, HistoryError> {
        let mut world = self.world.clone();
        let id = world.spawn(meta);
        let drained = world.events_mut().drain();
        let tick = world.tick();
        debug_assert_eq!(drained.len(), 1, "spawn enqueues exactly one event");
        let mut events = Vec::with_capacity(drained.len());
        for envelope in &drained {
            events.push(translate_legacy(&envelope.payload));
        }
        self.commit(world, events, tick)?;
        Ok(id)
    }

    /// Journaled [`World::spawn_continuation`] (T052): mints the holder and
    /// commits exactly one `Spawned`; a full journal fails with the commit's
    /// own error and allocates nothing.
    pub fn spawn_continuation(&mut self, c: ScriptContinuation) -> Result<EntityId, HistoryError> {
        let mut world = self.world.clone();
        let id = world.spawn_continuation(c);
        let drained = world.events_mut().drain();
        let tick = world.tick();
        debug_assert_eq!(drained.len(), 1, "spawn enqueues exactly one event");
        let mut events = Vec::with_capacity(drained.len());
        for envelope in &drained {
            events.push(translate_legacy(&envelope.payload));
        }
        self.commit(world, events, tick)?;
        Ok(id)
    }

    /// Journaled [`World::set_continuation`] (T052); commits zero events. A
    /// refusal is [`HistoryError::Script`].
    pub fn set_continuation(
        &mut self,
        entity: EntityId,
        c: ScriptContinuation,
    ) -> Result<ScriptContinuation, HistoryError> {
        let mut world = self.world.clone();
        let old = world
            .set_continuation(entity, c)
            .map_err(HistoryError::Script)?;
        self.commit_script(world)?;
        Ok(old)
    }

    /// Journaled [`World::open_dialogue`] (T052); commits zero events. A
    /// refusal is [`HistoryError::Script`].
    pub fn open_dialogue(
        &mut self,
        participant: EntityId,
        d: OpenDialogue,
    ) -> Result<(), HistoryError> {
        let mut world = self.world.clone();
        world
            .open_dialogue(participant, d)
            .map_err(HistoryError::Script)?;
        self.commit_script(world)
    }

    /// Journaled [`World::set_dialogue_node`] (T052); commits zero events. A
    /// refusal is [`HistoryError::Script`].
    pub fn set_dialogue_node(
        &mut self,
        participant: EntityId,
        node: Ulid,
    ) -> Result<Ulid, HistoryError> {
        let mut world = self.world.clone();
        let old = world
            .set_dialogue_node(participant, node)
            .map_err(HistoryError::Script)?;
        self.commit_script(world)?;
        Ok(old)
    }

    /// Journaled [`World::close_dialogue`] (T052); commits zero events. A
    /// refusal is [`HistoryError::Script`].
    pub fn close_dialogue(&mut self, participant: EntityId) -> Result<OpenDialogue, HistoryError> {
        let mut world = self.world.clone();
        let closed = world
            .close_dialogue(participant)
            .map_err(HistoryError::Script)?;
        self.commit_script(world)?;
        Ok(closed)
    }

    /// Journaled [`World::set_quest_state`] (T052); commits zero events.
    /// Transitional (ADR-0039 A2.5): F0c-2d moves quest progress into campaign
    /// state and removes this accessor; read through `Campaign` and stage
    /// through `StagedState`.
    pub fn set_quest_state(
        &mut self,
        quest: Ulid,
        state: Ulid,
    ) -> Result<Option<Ulid>, HistoryError> {
        let mut world = self.world.clone();
        let old = world.set_quest_state(quest, state);
        self.commit_script(world)?;
        Ok(old)
    }

    /// Journaled [`World::remove_quest`] (T052); commits zero events.
    /// Transitional (ADR-0039 A2.5): F0c-2d moves quest progress into campaign
    /// state and removes this accessor; read through `Campaign` and stage
    /// through `StagedState`.
    pub fn remove_quest(&mut self, quest: Ulid) -> Result<Option<Ulid>, HistoryError> {
        let mut world = self.world.clone();
        let old = world.remove_quest(quest);
        self.commit_script(world)?;
        Ok(old)
    }

    /// Runs `script` on a staged clone of the owned world and commits it as
    /// one journaled operation when it changed script state only (T168):
    /// quest progress, continuation records, and the spawn or despawn of
    /// continuation holders, journaling their drained `Spawned`/`Despawned`
    /// in drain order. Anything else is [`HistoryError::NotScriptChange`]
    /// and commits nothing; a commit refusal commits nothing. Its checked
    /// tail is `commit_script_batch`, a forwarder to `commit_page_batch`,
    /// which `Campaign::run_script` also ends in (T185, F0i-1).
    pub fn run_script<R>(
        &mut self,
        script: impl FnOnce(&mut World) -> R,
    ) -> Result<R, HistoryError> {
        let mut staged = self.world.clone();
        let result = script(&mut staged);
        self.commit_script_batch(staged, true)?;
        Ok(result)
    }

    /// The checked tail of the bare script batch (T168, T185): a forwarder to
    /// `commit_page_batch` with no records and no declared store, so the bare
    /// batch's verdicts are unchanged.
    pub(crate) fn commit_script_batch(
        &mut self,
        staged: World,
        campaign_script_only: bool,
    ) -> Result<(), HistoryError> {
        self.commit_page_batch(staged, Vec::new(), StoreSet::EMPTY, campaign_script_only)
    }

    /// The checked tail of a script or page batch (T168, T185, F0i-1). Refuses as
    /// `HistoryError::NotScriptChange`, in this order: a `Recorded::Page` (then a
    /// drained) payload that is not `Spawned`/`Despawned`; the `Spawned` and
    /// `Despawned` ids of every recorded and drained event not equal to the
    /// live-id differences; `World::script_only_change(staged, declared)` false;
    /// `campaign_ok` false. Then `commit`'s own refusals. Journals the records
    /// in order, then the drained events in drain order, at the staged tick.
    pub(crate) fn commit_page_batch(
        &mut self,
        mut staged: World,
        recorded: Vec<Recorded>,
        declared: StoreSet,
        campaign_ok: bool,
    ) -> Result<(), HistoryError> {
        let drained = staged.events_mut().drain();
        let mut spawned: Vec<EntityId> = Vec::new();
        let mut despawned: Vec<EntityId> = Vec::new();
        let mut events: Vec<HistoryEvent> = Vec::with_capacity(recorded.len() + drained.len());
        let records = recorded.into_iter().chain(
            drained
                .into_iter()
                .map(|envelope| Recorded::Page(envelope.payload)),
        );
        for record in records {
            let event = match record {
                Recorded::Page(payload) => match payload {
                    SimEvent::Spawned { .. } | SimEvent::Despawned { .. } => {
                        translate_legacy(&payload)
                    }
                    _ => return Err(HistoryError::NotScriptChange),
                },
                Recorded::Run(event) => event,
            };
            match &event {
                HistoryEvent::Spawned { entity } => spawned.push(*entity),
                HistoryEvent::Despawned { entity } => despawned.push(*entity),
                _ => {}
            }
            events.push(event);
        }
        spawned.sort();
        despawned.sort();
        let mut live_staged_only: Vec<EntityId> = staged
            .ids()
            .filter(|id| !self.world.contains(*id))
            .collect();
        live_staged_only.sort();
        let mut live_owned_only: Vec<EntityId> = self
            .world
            .ids()
            .filter(|id| !staged.contains(*id))
            .collect();
        live_owned_only.sort();
        if spawned != live_staged_only || despawned != live_owned_only {
            return Err(HistoryError::NotScriptChange);
        }
        if !self.world.script_only_change(&staged, declared) {
            return Err(HistoryError::NotScriptChange);
        }
        if !campaign_ok {
            return Err(HistoryError::NotScriptChange);
        }
        let tick = staged.tick();
        self.commit(staged, events, tick)
    }

    /// Commits a staged script-state world with no events (T052).
    fn commit_script(&mut self, world: World) -> Result<(), HistoryError> {
        let tick = world.tick();
        self.commit(world, Vec::new(), tick)
    }

    /// Journaled registration (T139, ADR-0029 T16): stages
    /// [`register_creature`](crate::register_creature) and journals one
    /// `Spawned`. Gameplay errors win and commit nothing.
    pub fn register_creature(&mut self, spec: &CreatureSpec<'_>) -> Result<EntityId, HistoryError> {
        let mut world = self.world.clone();
        let id =
            crate::creature::register_creature(&mut world, spec).map_err(HistoryError::Combat)?;
        let drained = world.events_mut().drain();
        let tick = world.tick();
        debug_assert_eq!(drained.len(), 1, "registration enqueues exactly one event");
        let mut events = Vec::with_capacity(drained.len());
        for envelope in &drained {
            events.push(translate_legacy(&envelope.payload));
        }
        self.commit(world, events, tick)?;
        Ok(id)
    }

    /// [`spawn`](Self::spawn) that also attaches the moved record, journaling
    /// one `Spawned`. Crate-visible only: the area transfer's destination
    /// spawn carries the record through `commit`, so a rejected commit
    /// discards it with the staged clone.
    pub(crate) fn spawn_with_creature(
        &mut self,
        meta: EntityMeta,
        creature: Option<CreatureState>,
    ) -> Result<EntityId, HistoryError> {
        let mut world = self.world.clone();
        let id = world.spawn(meta);
        if let Some(creature) = creature {
            world.creatures_mut().insert(id, creature);
        }
        let drained = world.events_mut().drain();
        let tick = world.tick();
        debug_assert_eq!(drained.len(), 1, "spawn enqueues exactly one event");
        let mut events = Vec::with_capacity(drained.len());
        for envelope in &drained {
            events.push(translate_legacy(&envelope.payload));
        }
        self.commit(world, events, tick)?;
        Ok(id)
    }

    /// Removes `entity` and journals `Despawned` plus any resulting turn or
    /// terminal transition the removal branch actually took.
    ///
    /// An absent id returns `Ok(false)` with no event, even when the journal
    /// is full. Removing the last participant of a previously nonterminal
    /// encounter journals one `EncounterEnded`; removing the last of an
    /// already terminal encounter journals no second end.
    pub fn despawn(&mut self, entity: EntityId) -> Result<bool, HistoryError> {
        let mut world = self.world.clone();
        let (removed, facts) = world.despawn_tracked(entity);
        let drained = world.events_mut().drain();
        let tick = world.tick();
        debug_assert!(drained.len() <= 1, "despawn enqueues at most one event");
        let mut events = Vec::with_capacity(drained.len() + 1);
        for envelope in &drained {
            events.push(translate_legacy(&envelope.payload));
        }
        push_transition(&mut events, &facts);
        self.commit(world, events, tick)?;
        Ok(removed)
    }

    /// One fixed simulation step on the staged world, journaling what the
    /// real-time encounter stages observed (T138b, ADR-0029 N5).
    ///
    /// Order: `ModeChanged`, `RoundStarted`, `TurnStarted` (whichever
    /// occurred); then, in execution order, each `ActionResolved` followed
    /// at once by `Died` if that action killed, and each `OrderEnded`; last,
    /// one `EncounterEnded` if the pass made the encounter terminal. A
    /// turn-based, turn-based-only or no-encounter tick journals nothing, and
    /// zero-event operations need no free journal slot or sequence. A tick
    /// whose events exceed a cap commits nothing, not even the clock.
    pub fn tick(&mut self) -> Result<(), HistoryError> {
        self.tick_with_movement().map(|_| ())
    }

    /// [`HistoryWorld::tick`], returning stage 4's movement facts (T036b).
    ///
    /// Journals exactly what `tick` journals: movement facts are for the host,
    /// not history events. A failed tick commits nothing.
    pub fn tick_with_movement(&mut self) -> Result<Vec<MovementFact>, HistoryError> {
        let mut world = self.world.clone();
        let facts = crate::tick::tick_tracked(&mut world);
        let drained = world.events_mut().drain();
        let tick = world.tick();
        let mut events = Vec::with_capacity(drained.len() + facts.events.len() + 3);
        push_lead(&mut events, &facts.transitions);
        if let Some((actor, round)) = facts.transitions.turn_started {
            events.push(HistoryEvent::TurnStarted {
                actor,
                round: u64::from(round),
            });
        }
        let mut deaths = drained.iter();
        for fact in &facts.events {
            match fact {
                TickEvent::Resolved(produced) => {
                    events.push(resolved_event(produced));
                    if produced.target_died {
                        let died = deaths
                            .next()
                            .expect("each killing resolution enqueued exactly one `Died`");
                        events.push(translate_legacy(&died.payload));
                    }
                }
                TickEvent::OrderEnded { actor } => {
                    events.push(HistoryEvent::OrderEnded { actor: *actor });
                }
            }
        }
        for rest in deaths {
            debug_assert!(false, "every drained `Died` follows a killing resolution");
            events.push(translate_legacy(&rest.payload));
        }
        if let Some((encounter, round)) = facts.transitions.encounter_ended {
            events.push(HistoryEvent::EncounterEnded {
                encounter,
                round: u64::from(round),
            });
        }
        self.commit(world, events, tick)?;
        Ok(facts.moves)
    }

    /// Validates and publishes one encounter, journaling one `Spawned` per
    /// participant in authored order plus the initial `TurnStarted`.
    ///
    /// Gameplay errors win before history errors and commit nothing.
    pub fn start_encounter(&mut self, spec: &EncounterSpec<'_>) -> Result<(), HistoryError> {
        self.start_encounter_in_mode(spec, EncounterMode::TurnBased)
    }

    /// [`start_encounter`](Self::start_encounter) in the host-chosen `mode`
    /// (ADR-0029 T11). A real-time start journals only its `Spawned` events:
    /// it schedules no initial turn.
    pub fn start_encounter_in_mode(
        &mut self,
        spec: &EncounterSpec<'_>,
        mode: EncounterMode,
    ) -> Result<(), HistoryError> {
        let mut world = self.world.clone();
        let facts = match start_encounter_in_mode_tracked(&mut world, spec, mode) {
            Ok(facts) => facts,
            Err(error) => return Err(HistoryError::Combat(error)),
        };
        let drained = world.events_mut().drain();
        let tick = world.tick();
        let mut events = Vec::with_capacity(drained.len() + 1);
        for envelope in &drained {
            events.push(translate_legacy(&envelope.payload));
        }
        if let Some((actor, round)) = facts.initial_turn {
            events.push(HistoryEvent::TurnStarted {
                actor,
                round: u64::from(round),
            });
        }
        self.commit(world, events, tick)?;
        Ok(())
    }

    /// [`start_encounter_in_mode`](Self::start_encounter_in_mode) plus
    /// record-holding `members` (T139 D4, B21-B22, B36).
    ///
    /// Journals one `Spawned` per spawned participant in drain order, then
    /// the initial `TurnStarted` if the start scheduled a head. Members and
    /// entering participants are not spawned and journal nothing (D12).
    /// Gameplay errors win before history errors and commit nothing.
    pub fn start_encounter_with_members(
        &mut self,
        spec: &EncounterSpec<'_>,
        mode: EncounterMode,
        members: &[Entrant],
    ) -> Result<(), HistoryError> {
        let mut world = self.world.clone();
        let facts = match start_encounter_with_members_tracked(&mut world, spec, mode, members) {
            Ok(facts) => facts,
            Err(error) => return Err(HistoryError::Combat(error)),
        };
        let drained = world.events_mut().drain();
        let tick = world.tick();
        let mut events = Vec::with_capacity(drained.len() + 1);
        for envelope in &drained {
            events.push(translate_legacy(&envelope.payload));
        }
        if let Some((actor, round)) = facts.initial_turn {
            events.push(HistoryEvent::TurnStarted {
                actor,
                round: u64::from(round),
            });
        }
        self.commit(world, events, tick)?;
        Ok(())
    }

    /// Joins one record-holding creature to the live encounter, journaling
    /// exactly one `Joined { entity }` (T139 B23-B28, B36).
    ///
    /// Gameplay errors win before history errors. A rejected join commits
    /// nothing, including the draw of a rolled entry key.
    pub fn join_encounter(&mut self, joiner: &Entrant) -> Result<(), HistoryError> {
        let mut world = self.world.clone();
        if let Err(error) = join_encounter_free(&mut world, joiner) {
            return Err(HistoryError::Combat(error));
        }
        let drained = world.events_mut().drain();
        let tick = world.tick();
        debug_assert!(drained.is_empty(), "a join enqueues no legacy events");
        let mut events = Vec::with_capacity(drained.len() + 1);
        for envelope in &drained {
            events.push(translate_legacy(&envelope.payload));
        }
        events.push(HistoryEvent::Joined {
            entity: joiner.entity,
        });
        self.commit(world, events, tick)?;
        Ok(())
    }

    /// Removes one live combatant from the live encounter without
    /// despawning it (T139 B29-B31, B36): journals `Left { entity }`, then
    /// the trailing transition the leave actually took (`ModeChanged`,
    /// `RoundStarted`, then `TurnStarted`, else the first `EncounterEnded`).
    ///
    /// Leaving enqueues neither `Died` nor `Despawned`. Gameplay errors win
    /// before history errors and commit nothing.
    pub fn leave_encounter(&mut self, entity: EntityId) -> Result<(), HistoryError> {
        let mut world = self.world.clone();
        let facts = match leave_encounter_tracked(&mut world, entity) {
            Ok(facts) => facts,
            Err(error) => return Err(HistoryError::Combat(error)),
        };
        let drained = world.events_mut().drain();
        let tick = world.tick();
        debug_assert!(drained.is_empty(), "a leave enqueues no legacy events");
        let mut events = Vec::with_capacity(drained.len() + 3);
        for envelope in &drained {
            events.push(translate_legacy(&envelope.payload));
        }
        events.push(HistoryEvent::Left { entity });
        push_transition(&mut events, &facts);
        self.commit(world, events, tick)?;
        Ok(())
    }

    /// Applies one authoritative action, journaling `ActionResolved`, each
    /// actual `Died` in legacy drain order, then the actual `TurnStarted`
    /// or first `EncounterEnded`, if either occurred.
    ///
    /// The reported damage is the returned outcome's flat amount — possibly
    /// overkill on a killing blow, zero on failure — never an inferred
    /// health difference. A legal failed attack journals its resolution too
    /// and consumes its action; a rejected action commits nothing, including
    /// RNG draws and event sequence. An accepted `EndTurn` journals only its
    /// actual turn or terminal transition.
    pub fn perform_action(
        &mut self,
        action: &CombatAction,
    ) -> Result<Option<ActionOutcome>, HistoryError> {
        match self.apply_combat(action) {
            Ok(outcome) => Ok(outcome),
            Err(CombatStop::Precondition(error) | CombatStop::Run(error)) => {
                Err(HistoryError::Combat(error))
            }
            Err(CombatStop::Commit(error)) => Err(error),
            Err(CombatStop::Undeclared(store)) => {
                panic!("combat built-in changed an undeclared store: {store:?}")
            }
        }
    }

    /// Releases the active encounter with its retained summary, journaling
    /// nothing: explicit release is not natural completion.
    ///
    /// Zero-event operations need no free journal slot or sequence.
    pub fn end_encounter(&mut self) -> Result<EncounterSummary, HistoryError> {
        let mut world = self.world.clone();
        let summary = match crate::combat::end_encounter(&mut world) {
            Ok(summary) => summary,
            Err(error) => return Err(HistoryError::Combat(error)),
        };
        let drained = world.events_mut().drain();
        let tick = world.tick();
        let mut events = Vec::with_capacity(drained.len());
        for envelope in &drained {
            events.push(translate_legacy(&envelope.payload));
        }
        debug_assert!(events.is_empty(), "release emits no legacy events");
        self.commit(world, events, tick)?;
        Ok(summary)
    }

    /// A journaled mode request (ADR-0029 T9, T16); emits no event.
    ///
    /// Stages the request, runs [`request_mode`](crate::request_mode) and
    /// commits zero events, so it needs no free journal slot or sequence.
    /// Gameplay errors win and commit nothing.
    pub fn request_mode(&mut self, mode: EncounterMode) -> Result<(), HistoryError> {
        let mut world = self.world.clone();
        if let Err(error) = crate::combat::request_mode(&mut world, mode) {
            return Err(HistoryError::Combat(error));
        }
        let drained = world.events_mut().drain();
        let tick = world.tick();
        debug_assert!(drained.is_empty(), "a mode request emits no legacy events");
        self.commit(world, Vec::new(), tick)?;
        Ok(())
    }

    /// The acknowledgement watermark: every retained sequence exceeds it.
    pub fn acknowledged(&self) -> u64 {
        self.acknowledged
    }

    /// The last issued sequence, `next_seq - 1` even after acknowledgement.
    pub fn last_sequence(&self) -> u64 {
        debug_assert!(self.next_seq >= 1, "the next sequence is never zero");
        self.next_seq - 1
    }

    /// The number of retained envelopes.
    pub fn pending_len(&self) -> usize {
        self.pending.len()
    }

    /// The checked sum of each retained envelope's compact canonical byte
    /// length: struct declaration order with the existing core serde, no
    /// `Vec` brackets or commas. Derived, never persisted, and O(1): it
    /// reads the journal's cached total instead of re-encoding anything.
    pub fn pending_bytes(&self) -> usize {
        self.pending.bytes()
    }

    /// Reads up to `limit` cloned envelopes with sequences above `after`, in
    /// order.
    ///
    /// The limit must lie in `1..=256`; then `after` below the watermark is
    /// [`HistoryError::StaleCursor`] and `after` past the last sequence is
    /// [`HistoryError::FutureCursor`]. `after` equal to the last sequence
    /// returns empty. Reading is inert: it advances no cursor and grants no
    /// automatic acknowledgement.
    pub fn read_after(
        &self,
        after: u64,
        limit: usize,
    ) -> Result<Vec<HistoryEnvelope>, HistoryError> {
        if limit == 0 || limit > MAX_HISTORY_PAGE {
            return Err(HistoryError::InvalidPageLimit { limit });
        }
        if after < self.acknowledged {
            return Err(HistoryError::StaleCursor {
                requested: after,
                acknowledged: self.acknowledged,
            });
        }
        let last = self.last_sequence();
        if after > last {
            return Err(HistoryError::FutureCursor {
                requested: after,
                last,
            });
        }
        let skip = (after - self.acknowledged) as usize;
        Ok(self
            .pending
            .as_slice()
            .iter()
            .skip(skip)
            .take(limit)
            .cloned()
            .collect())
    }

    /// Advances the watermark past every sequence through `through`,
    /// removing the acknowledged prefix.
    ///
    /// Acknowledgements past the last sequence fail; at or below the
    /// watermark they are an idempotent no-op, never a stale error.
    /// Unread events may be acknowledged because capture is the host's
    /// obligation — T022 captures before acknowledging — not an extra
    /// persisted "last read" cursor.
    pub fn acknowledge(&mut self, through: u64) -> Result<(), HistoryError> {
        let last = self.last_sequence();
        if through > last {
            return Err(HistoryError::FutureCursor {
                requested: through,
                last,
            });
        }
        if through <= self.acknowledged {
            return Ok(());
        }
        let drop = (through - self.acknowledged) as usize;
        self.pending.drain_prefix(drop);
        self.acknowledged = through;
        Ok(())
    }

    /// Validates staged journal additions in pinned order — event strings,
    /// then sequence range, then event count, then canonical byte total —
    /// assigns sequences, and commits the staged world plus the appended
    /// envelopes. Failure commits nothing.
    ///
    /// The byte stage starts from the live journal's cached total and encodes
    /// only the new envelopes, so it costs O(new envelopes) and never
    /// re-encodes a retained one; a zero-event operation encodes nothing.
    pub(super) fn commit(
        &mut self,
        world: World,
        events: Vec<HistoryEvent>,
        tick: Tick,
    ) -> Result<(), HistoryError> {
        for event in &events {
            if let HistoryEvent::ActionResolved { outcome, .. } = event {
                if outcome.len() > MAX_HISTORY_STRING_BYTES {
                    return Err(HistoryError::StringLimit);
                }
                debug_assert!(
                    is_valid_outcome(outcome),
                    "the controller maps only the symbolic outcome vocabulary"
                );
            }
            if let HistoryEvent::Operation { id, call, .. } = event {
                if id.len() > MAX_OPERATION_ID_BYTES || call.len() > MAX_OPERATION_CALL_BYTES {
                    return Err(HistoryError::StringLimit);
                }
                debug_assert!(
                    is_operation_id(id),
                    "an operation event carries a grammar-checked id"
                );
            }
        }
        let count = events.len() as u64;
        let end = self
            .next_seq
            .checked_add(count)
            .ok_or(HistoryError::SequenceExhausted)?;
        let retained = self
            .pending
            .len()
            .checked_add(events.len())
            .ok_or(HistoryError::EventLimit)?;
        if retained > MAX_HISTORY_EVENTS {
            return Err(HistoryError::EventLimit);
        }
        let mut bytes = self.pending.bytes();
        let mut envelopes = Vec::with_capacity(events.len());
        let mut seq = self.next_seq;
        for event in events {
            let envelope = HistoryEnvelope {
                tick,
                seq,
                payload: event,
            };
            let encoded = envelope_len(&envelope);
            bytes = bytes.checked_add(encoded).ok_or(HistoryError::ByteLimit)?;
            if bytes > MAX_HISTORY_BYTES {
                return Err(HistoryError::ByteLimit);
            }
            envelopes.push(envelope);
            seq = seq.checked_add(1).ok_or(HistoryError::SequenceExhausted)?;
        }
        // D16: the first commit that stages an RT-capable encounter or
        // journals a v2 event upgrades the wrapper to 2, the first that
        // journals a v3 event (`Moved`) to 3 and the first that journals a v4
        // event (`Operation`) to 4, for good. Rejected commits returned
        // above, so a failed operation never upgrades.
        let required = if envelopes.iter().any(|envelope| envelope.payload.is_v4()) {
            HISTORY_VERSION
        } else if envelopes.iter().any(|envelope| envelope.payload.is_v3()) {
            HISTORY_VERSION_V3
        } else if world.combat().is_some_and(|state| state.clock.is_some())
            || envelopes.iter().any(|envelope| envelope.payload.is_v2())
        {
            HISTORY_VERSION_V2
        } else {
            HISTORY_VERSION_V1
        };
        self.version = self.version.max(required);
        self.world = world;
        self.pending.append(envelopes, bytes);
        self.next_seq = end;
        Ok(())
    }
}

impl Default for HistoryWorld {
    /// `new(0)`: for tests and tooling that own no seed.
    fn default() -> Self {
        Self::new(0)
    }
}
