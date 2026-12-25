# T191a — the staged operation entry and page union guard (`crpg-sim`; ADR-0039 F0i-1)

Status: **draft a (blind)** — doc only, for architect adjudication against draft b.
Base: `6e131be5` (T185 merged; `crates/crpg-sim/src/campaign.rs` is the approved T185
form). Kind C, S-set. No code edit accompanies this file.

Notation: T185's (`u(n)`, `a = u(41)`, `b = u(42)`, `q = u(800)`, `s1 = u(801)`,
`s2 = u(802)`, `H(s, x) = HistoryWorld::new_in_area(s, x)`, `bare(s) =
HistoryWorld::new(s)`, `k(n) = ScriptContinuation { graph: u(300), node: u(301),
remaining: n }`, `bytes(v)`, `snap(&c) = (bytes(&c), campaign_hash(&c))`,
`fixture()`). Additions: `x` in `fixture()` is the plain entity; `op(id, actor)`;
`reg(id, handler)` builds a one-operation `OperationRegistry`; `Q` is
`StoreSet::EMPTY.with(Store::Quests)`, `C` is `StoreSet::EMPTY.with(Store::CampaignVariables)`,
`E` is `StoreSet::EMPTY.with(Store::Entities)`; `one` is the
`HistoryWorld::apply_operation` result on a twin. Paths without a crate prefix are
under `crates/crpg-sim/`.

## Task

Implement row F0i-1 (`docs/adr/0039-crpg-range-and-scope.md:1806`): give
`crpg-sim` the staged operation entry on `StagedState` that a page slice calls
inside `Campaign::run_script`; run A1.3 (`:614–646`) steps 1, 2 and 4–6 on the
staged state through `OperationContext::with_campaign` (`src/operation/context.rs:157–166`);
record the call's `HistoryEvent::Operation` and declared set; widen the guard of
`Campaign::run_script` (`src/campaign.rs:298–313`) from script state alone to
script state plus the union of those declared sets; keep
`HistoryWorld::run_script` (`src/history/world.rs:316–324`) and
`tests/script_batch*.rs` unchanged. F0i-2 (`crpg-script`, ADR `:1807`) adds
`PageEffect::Operation` and calls this entry; F0f (`crpg-server`) moves its page
pass onto `Campaign::run_script`.

## Parts

| Part | Crate | Scope | Proves | Two keys |
|---|---|---|---|---|
| T191a | `crpg-sim` | `StagedState::apply_operation`; the private staged record (declared union, recorded events, fault latch); the union guard and journaling in `Campaign::run_script`'s shared batch tail; `HistoryWorld::run_script` untouched | AT5's sim seam, AT5b's sim half, a refused/rolling page's RNG and bytes, `tests/script_batch*.rs` byte identity | yes: `tests/staged_operations.rs` and `tests/staged_operations_contract.rs` |

One part: one new public method, no new public type, one extended crate-private
tail. No other crate builds against a changed signature, so there is no companion
part. Routing: S-set, so two keys (the contract test written by another model from
the Shared interface, Behaviour and Tests only, through the public API).

## Readings

Decisions this draft makes; each is a proposal for the architect.

1. **What T191a owns.** The staged operation entry (steps 1, 2, 4–6), the staged
   record it produces, and the page batch's union guard and event journaling. Not
   owned: `PageEffect::Operation`, the interpreter's operation call and slice
   clone/drop (F0i-2), the host page pass and registry ownership (F0f),
   `PAGES_CALL_OPERATIONS = true` and compile acceptance (F0i-2 / F0j-2), the
   rolling check operation itself (F8, ADR `:1831–1832`, `:2223–2224`), and
   quest storage move (F0c-2d).
2. **Staged record on `StagedState` (private).** `StagedState` (`src/campaign.rs:406–469`)
   gains three private fields, so `TestFiles`/scope guards on its existing public
   surface are unaffected:
   - `declared: StoreSet` — the union (bitwise OR) of the declared change sets of
     the operations accepted on this staged state;
   - `events: Vec<RecordedEvent>` — page-order journal events already fixed by the
     page (page-drained events and accepted operations' events), each tagged
     `page` (drained from the staged world queue outside an operation) or
     `operation` (produced by an accepted operation; the `Operation` event is
     `operation`-tagged);
   - `faulted: bool` — latched true by any `apply_operation` `Err` on this state
     (Reading 6).
   `StagedState::new(w, c)` initialises an empty union, empty record and
   `faulted = false`; `Clone` copies all three; derived `PartialEq`/`Debug` include
   them; `world()` is unchanged; `into_parts()` still returns `(World, CampaignState)`
   and discards the three (Reading 17). The existing six script-staging methods
   (`set_quest_state`, `remove_quest`, `spawn_continuation`, `set_continuation`,
   `despawn`, `world`, plus `new`/`into_parts`) keep their signatures and
   behaviour (`src/campaign.rs:413–469`).
3. **The staged entry's exact signature.** One public method, in the same
   `impl StagedState`:
   ```rust
   pub fn apply_operation(
       &mut self,
       registry: &OperationRegistry,
       operation: &Operation,
   ) -> Result<Applied, OperationRefusal>;
   ```
   It returns the live path's `Applied` (`::Done` for a handler entry,
   `::Combat(Option<ActionOutcome>)` for a combat built-in, `src/operation/mod.rs:81–86`)
   and the live path's `OperationRefusal` (`src/operation/mod.rs:122–146`).
   - **Registry and definition tables.** The registry is the parameter; it is the
     only operation definition table in the sim (`OperationRegistry`:
     `ActionSignatureStore` + entries, `src/operation/registry.rs:78–81`,
     `:198–225`). No separate definition/ruleset table is a parameter: `World`
     holds no ruleset (`crates/crpg-sim/AGENTS.md` invariant / `record_view` note)
     and `OperationHandler` (`src/operation/registry.rs:33–42`) is four function
     pointers. A rolling check operation (F8) must obtain its check definitions
     and ruleset through whatever F8 adds to the registry/context; F0i-1 passes
     only the registry. See Open Question 8.
   - **Caller.** There is no caller/authority parameter and step 3 does not run:
     A1.7 (`docs/adr/0039-crpg-range-and-scope.md:699–702`) gives a page call
     server authority, so a page and a player using the same id run the same
     handler and checks. `operation.actor` / `operation.target` are the page
     call's actor and target. The method is documented as the host page pass's
     entry only; a player intent enters `Campaign::apply_operation` or
     `HistoryWorld::apply_operation` on the live wrapper
     (`src/campaign.rs:333–353`, `src/history/apply.rs:50–57`), never a staged
     state.
   - **Random stream.** There is no stream/seed parameter. The staged `World`'s
     `DeterministicRng` is the only source; a handler draws through its
     `OperationContext` on the staged world (e.g. `roll_check`'s `check.roll`,
     `src/combat/rules_view.rs:220–243`), and the entry draws nothing and resets
     nothing. A draw changes `Store::Rng`, so the handler must declare `Rng` or
     step 6 returns `NotAllowedChange { store: Rng }`; a refused operation's
     clone is dropped (Reading 13).
   - **Entry kinds.** `Entry::Handler` runs steps 4–6 through
     `OperationContext::with_campaign`. `Entry::Combat` shares the live combat
     steps 4–6 on the staged world and records today's combat events with no
     `Operation` event (A1.5, ADR `:657–677`; `Applied::Combat`). `Entry::Travel`
     is refused at step 4 with `Precondition(HandlerRefusal::Rule(AREA_NO_CAMPAIGN))`
     (the live non-campaign arm, `src/history/apply.rs:87–91`), because a
     `StagedState` holds one area `World` and no area map (Open Question 3).
4. **Steps and their errors (handler entries), in order.** `registry.check(operation)`
   first (`src/operation/registry.rs:198–225`): steps 1–2 fail as
   `BadOperationId` / `UnknownOperation` (1) or `Arguments` / `CallTooLarge` /
   `Target` (2). Then step 4 `(handler.precondition)(&self.world, operation)` on
   the current staged world (sees all prior page changes), Err →
   `Precondition(r)`. Then step 5: clone the staged world and campaign state into
   locals, drain the clone's pending `SimEvent`s as the page events preceding this
   call, build
   `OperationContext::with_campaign(&mut next_world, Some(&mut next_campaign),
   operation.actor, operation.target)` (`src/operation/context.rs:157–166`), run
   `(handler.run)(&mut context, operation)`; if `context.exhausted()` →
   `Budget` (sticky, checked before the run's own error exactly as
   `src/history/apply.rs:102–106`), else Err → `Run(r)`. Then step 6: for `store`
   in `Store::ALL` order (`src/operation/context.rs:54–71`) not in
   `handler.changes`, the first for which
   `self.world.store_differs(&next_world, store)` or
   `self.campaign.store_differs(&next_campaign, store)` is
   `NotAllowedChange { store }` (the live rule, `src/history/apply.rs:107–119`;
   `store_differs` at `src/world.rs:1578–1616`, `src/campaign.rs:75–95`). Step 7
   and step 8 do not run here; the page batch's one commit is step 7 and the host's
   publication after it is step 8.
5. **What a successful handler call records and publishes.** On steps 1–6 success:
   drain the handler's remaining `SimEvent`s from `next_world`; append, in order,
   the translated page events drained from the clone before the run (tagged
   `page`), `HistoryEvent::Operation { id: operation.id.clone(), actor:
   operation.actor, target: operation.target, call }` (the canonical call text
   `check` produced, as `src/history/apply.rs:120–131`; tagged `operation`), and
   the translated handler-drained events (tagged `operation`); replace
   `self.world`/`self.campaign` with the clones; union `handler.changes` into
   `self.declared`; return `Ok(Applied::Done)`. The staged world's event queue is
   empty after an accepted call; page script-method events between calls stay in
   `self.world.events` until the next call or the batch end (Reading 10).
6. **What a refused or failing call leaves.** Any `Err` from `apply_operation`
   steps 1, 2, 4, 5 or 6 drops the locals and leaves `world`, `campaign`,
   `declared`, `events` exactly as before the call; it latches `faulted = true`.
   The latch is a sim-level backstop for AT5b: `Campaign::run_script` refuses to
   commit a `faulted` staged state with `Some(Err(HistoryError::NotScriptChange))`
   and changes no byte, even if the closure swallowed the `Err`. A page caller
   must still stop on the first `Err` and drop its per-slice clone, applying
   neither the refused operation nor any earlier operation or page change in that
   slice (F0i-2's `run_fresh_slice`/`run_resume` pattern,
   `crates/crpg-script/src/interpreter.rs:863–969`, drops `staged` on `Faulted`).
   A panic in the closure propagates and leaves the campaign byte-identical (the
   closure ran on clones; T185 Q7 panic row).
7. **Combat entries (handler-independent).** For `Entry::Combat(verb)`: step 4
   `validate_action(&self.world, &verb.action(operation))` →
   `Precondition(HandlerRefusal::Combat(e))`; step 5 clone, drain prior page
   events from the clone, `perform_action_tracked(&mut next_world, &action)` →
   `Run(HandlerRefusal::Combat(e))`; step 6
   `self.world.undeclared_change(&next_world, COMBAT_CHANGES)` →
   `NotAllowedChange { store }`. On success record prior page events then, in
   `apply_combat`'s order (`src/history/apply.rs:191–200`), `resolved_event` when
   the outcome is `Some`, the translated drained events, and `push_transition` of
   the transition facts; no `Operation` event (A1.5/T182d journal rule,
   `src/operation/builtins.rs:1–9`). Union `COMBAT_CHANGES`; return
   `Ok(Applied::Combat(outcome))`. To keep one implementation and satisfy
   `tests/operation_combat.rs:86–95` (only `history/apply.rs` names
   `perform_action_tracked(`), extract the step 4–6 staging that `apply_combat`
   (`src/history/apply.rs:180–204`) and this entry share into a crate-private
   function in `src/history/apply.rs`; both callers commit/record its result.
   Open Question 3 covers refusing combat entries instead.
8. **Declared-set union and the page guard's three classes.** `declared` is the
   union (OR) of every accepted operation's declared set (`handler.changes` for a
   handler entry, `COMBAT_CHANGES` for a combat entry); a refused call contributes
   nothing; a page with no operations has `StoreSet::EMPTY`. After the closure
   returns, `Campaign::run_script` checks the staged state against the live one in
   this order:
   1. the fault latch (Reading 6);
   2. the page's remaining `SimEvent`s are drained from the staged world and
      translated; every `page`-tagged event must be `Spawned`/`Despawned` (else
      `HistoryError::NotScriptChange`), while `operation`-tagged events may be any
      event the corresponding staged operation produced (the live path's rule,
      `src/history/apply.rs:120–131`);
   3. sorted `Spawned`/`Despawned` ids across the whole page event list must equal
      the live-id differences between the live and staged worlds (the existing
      drained-holder rule, `src/history/world.rs:338–363`; else `NotScriptChange`);
   4. each store in `Store::ALL` order:
      - if the staged world or campaign state differs in `store`
        (`World::store_differs`, `CampaignState::store_differs`):
        - `declared.contains(store)` → allowed;
        - else a script-state store → allowed. Script-state stores are exactly
          `Quests` and `Continuations` (arbitrary), and `Entities` only when the
          holder loops of `World::script_only_change` hold (every id live in one
          world only holds a continuation there, `src/world.rs:1502–1513`);
          `CampaignState` script state is whatever `CampaignState::script_only_change`
          excludes (`src/campaign.rs:101–107`; today nothing — `CampaignVariables`
          is not script state);
        - else refused with `HistoryError::NotScriptChange` (pick; Open Question 1);
   5. `commit(staged, events, tick)` (`src/history/world.rs:793–870`) with events =
      recorded events followed by translated tail events, `tick = staged.tick()`;
      on `Err` return it unchanged and publish nothing;
   6. publish `self.state = campaign`.
   This reproduces T185 with `declared = EMPTY` byte for byte (old steps 3–6:
   payload kind, live-id equality, `World::script_only_change`'s 12 compared
   stores all equal, `campaign_script_only`), and extends exactly to "script
   state plus those sets". The ordering keeps world checks before campaign state
   as `src/history/apply.rs:107–119`.
9. **The guard tells the three classes apart by store, not by writer.** For each
   store difference it tests declaration first, then script-state permission,
   else refuses. Consequences to state explicitly:
   - a *direct `StagedState` write* through the public staging surface can only
     produce script state (`set_quest_state`/`remove_quest`: `Quests`;
     `set_continuation`/`spawn_continuation`/`despawn`: `Continuations` and
     holder-only `Entities`), so it is allowed with or without a declaration;
   - a write inside a handler through `context.stage`/`stage_campaign` is judged
     at that handler's own call by step 6 against *that operation's* `changes`,
     not against the page union; a store declared by another operation in the
     same page does not license this handler (step 6 refuses `NotAllowedChange {
     store }`). If that per-operation check passes, the store is necessarily in
     the union;
   - if a non-script change survives to commit in a store that some operation in
     the same page declared, the field-level guard accepts it even if the write
     was not made by that operation: the guard cannot attribute a store change
     to a writer. No public route exists to make such a write except a handler
     that declared the store (or a test's `restage`, Reading 17), because
     `StagedState` exposes no `&mut World`/`&mut CampaignState` (T185 Reading 6);
   - a future/extra public staged write path would therefore be masked by any
     same-page declaration; the contract deliberately has none.
10. **Event order for one page = one commit.** `StagedState`'s record keeps every
    event in chronological page order. At each accepted operation, the page
    events queued since the previous boundary are appended first (they happened
    before the call), then the operation's `Operation` event, then its own drained
    consequences; combat entries append their events in `apply_combat` order with
    no `Operation`. Any page events queued after the last operation are drained at
    batch end and appended. `Campaign::run_script` passes the whole vector to one
    `commit` call, so the page gets one commit at slice end with one tick
    (`staged.tick()`), consecutive sequences from `next_seq`, and one wrapper
    version update. `Operation` precedes its own consequences as in
    `apply_checked`; a page event produced before an operation precedes that
    operation's `Operation` event so replay re-runs the handler with the same
    prior state. `commit` bounds every `Operation` string again
    (`src/history/world.rs:809–817`; `StringLimit`) and raises the wrapper to
    version 4 on any `Operation` (`:849–865`); zero-event plain script batches
    still commit zero events and never upgrade.
11. **Replay, undo and hash.** Replay re-runs an operation from the `Operation`
    payload's `id`/`actor`/`target`/`call` (no handler output is stored,
    `src/history/event.rs:111–124`); chronological event order means each
    replayed operation sees the earlier events' effects. The journal is the only
    persisted deltas, and one page writes one contiguous envelope run at one
    tick, so `history_hash`/`campaign_hash` and replay see the same stream.
    "Undo" in the sim is rollback: before `commit` returns `Ok` neither wrapper
    nor campaign state has been written; any refusal or panic drops the staged
    state, and a refused/vetoed page leaves bytes and RNG unchanged (Reading 13).
12. **Guard refusals preserve `HistoryError`.** The proposal adds no
    `HistoryError` variant (T182c trap, `crates/crpg-sim/AGENTS.md` trap), no new
    error type, and keeps `Campaign::run_script`'s `Option<Result<R, HistoryError>>`
    signature (`src/campaign.rs:298–302`). The reachable per-operation
    `NotAllowedChange` is `OperationRefusal::NotAllowedChange { store }` returned
    by `StagedState::apply_operation` step 6; the commit-time backstop returns
    `HistoryError::NotScriptChange` (Open Question 1). Commit refusals
    (`EventLimit`, `ByteLimit`, `StringLimit`, `SequenceExhausted`, …) are
    returned unchanged as today (`src/history/world.rs:793–870`).
13. **Rolling page check and RNG on a refused page.** The staged operation path
    does not ban RNG changes: a handler that declares `Store::Rng` may draw on
    the staged `World` (F8's rolling check uses `check.roll`, ADR
    `:2223–2224`); the RNG is in the staged world and is published only by the
    one successful commit. A refused operation drops its clone, so its draws are
    gone; a page whose later operation is refused and whose slice is dropped
    leaves the live world's RNG untouched; a commit refusal drops the staged
    world's RNG. Only a `HistoryWorld::run_script` batch (`declared = EMPTY`)
    still refuses every RNG change, as its tests pin. Neither the entry nor the
    guard adds a stream name; `check.roll` stays the check stream
    (`CHECK_ROLL_STREAM`, ADR `:2219–2221`).
14. **`Campaign::run_script`'s public shape is fixed; its internals move to a
    shared batch tail.** `HistoryWorld::run_script`'s source stays byte-for-byte
    (`src/history/world.rs:316–324`), calling
    `commit_script_batch(staged, true)`. Retain that two-argument crate-private
    method as the bare-path wrapper delegating to one crate-private tail that
    also takes `declared: StoreSet`, the recorded event list, and the page
    campaign decision; `Campaign::run_script` calls the same tail with the
    staged record. The tail keeps one implementation so the bare and page
    batches cannot drift (T185 Reading 8) and `tests/script_batch*.rs` passes
    unedited. `Campaign::run_script` still keeps exactly one
    `.script_only_change(` call so `tests/scope_guard.rs`'s existing assertion
    (`crates/crpg-sim/tests/scope_guard.rs:185–195`) needs no edit; its
    campaign decision is `campaign_script_only || (campaign differs in a store
    that is declared)` (today: `CampaignVariables` declared by an operation
    permits the change).
15. **Why `OperationContext` must have the campaign attached.** A `StagedState`
    always holds a `CampaignState` (T185 Reading 6), so the entry builds
    `OperationContext::with_campaign` with `Some(&mut next_campaign)`, not
    `None`; a handler's `read_campaign`/`stage_campaign` therefore work even on
    a newly constructed `StagedState::new(w, CampaignState::new())` (never
    `Rule("campaign.absent")`). `OperationContext::new`/`with_campaign` stay
    `pub(crate)` (T182c trap); `StagedState::apply_operation` is the only new
    public caller.
16. **What stays byte-identical and the tests that prove it.** Existing goldens
    (`crates/crpg-sim/tests/goldens`, `crates/crpg-testkit/goldens`), every
    `state_hash`/`history_hash`/`campaign_hash`, save/replay/CLI golden,
    `HISTORY_VERSION = 4`, `World`/`HistoryWorld`/`CampaignState`/`Campaign` wire
    shapes, `Store::ALL` (16) and every existing error variant stay. A plain
    script page with no operations keeps T185's bytes (`tests/script_batch.rs`,
    `tests/script_batch_contract.rs`, `tests/campaign_quests*.rs` unchanged);
    `HistoryWorld::run_script` source and behaviour unchanged; only a page that
    actually calls an operation adds `Operation` envelopes and version 4 exactly
    as the live operation path already does. The contract's new tests compare a
    page with one handler operation against `HistoryWorld::apply_operation` on a
    twin (area bytes, `history_hash`, `campaign_hash`, envelopes) and pin each
    refusal/rollback (Tests P6–P13).
17. **`into_parts`/`new` discards the record (and its consequence for direct
    writes).** `StagedState::new` and `into_parts` keep their T185 signatures;
    `new`/`into_parts` cannot carry the private record. Therefore `restage`
    (`let (w, c) = mem::replace(s, blank).into_parts(); …; *s = StagedState::new(w,
    c)`) drops `declared`, `events` and `faulted`. This is intended: F0i-2 clones
    `StagedState` per slice and assigns the whole value back; nothing in
    production uses `into_parts` mid-batch (the transitional adapter uses it only
    for operation-free slices). A direct `World`/`CampaignState` write made via
    `restage` after an operation is therefore judged with an empty union (and
    any already-accepted `Operation` events are gone), not with the prior
    operation's declaration; it must be script state or is refused. Tests that
    want a declaration plus a direct-world write must perform that write inside
    that operation's handler through its context (the only real path). Open
    Question 5 asks whether to add a crate-private test path preserving the record.
18. **F0i-2 and F0f needs (listed, not designed).** F0i-2 (`crpg-script`) needs:
    `StagedState::apply_operation` as above; `StagedState: Clone` (whole-value
    assign-back preserves the record); `StagedState::world()`/the seven script
    methods; `Campaign::run_script(Option<Ulid>, FnOnce(&mut StagedState) -> R)`
    unchanged; a way to carry `&OperationRegistry` into the page pass and to add
    a `Fault` variant surfacing `OperationRefusal` (dropping the slice on a
    refusal, AT5b); `Operation`, `OperationRefusal`, `Applied`,
    `HandlerRefusal`, `OperationRegistry` public re-exports (already at
    `src/lib.rs:73–77`); no new `World`/`PageContext` raw mutator; a rolling
    check operation declares `Rng`; no use of `into_parts` mid-batch. F0f
    (`crpg-server`) needs: the host's one registry passed to the page pass;
    `Campaign::run_script(area, …)` replacing `HistoryWorld::run_script` in
    `Host::run_page_pass` (`crates/crpg-server/src/host/pages.rs:98–100`),
    mapping `None`/`Some(Err(_))` to `HostError::Invariant` and treating an
    `Ok(report)` with a `Faulted` slice as the no-commit page fault (AT5b);
    `Campaign::quests`/`quest_state` unchanged; and for AT5 the same registry
    handler on the same staged state for a page `rest.take` and a player
    `rest.take`. Neither crate gets a definition-table or RNG parameter from
    F0i-1.

## Shared interface

`crpg_sim` gains exactly one public item: `StagedState::apply_operation`
(`src/campaign.rs`; `StagedState` is already re-exported at
`src/lib.rs:41–44`). No other public signature, type, variant, constant or
serde shape changes. `StagedState`'s derive/fields are private; the public script
methods and `new`/`world`/`into_parts` are unchanged.

```rust
// crates/crpg-sim/src/campaign.rs
impl StagedState {
    /// Runs A1.3 steps 1, 2 and 4–6 for one operation on this staged state
    /// (ADR-0039 A1.7, T191a). The registry supplies the id/argument checks
    /// and the handler entry; the staged World's RNG is the only randomness.
    /// Step 3 is the host page pass's server authority. On `Ok`, the call's
    /// `Operation` event (for a handler), its drained consequences and its
    /// declared set are recorded on this state; on `Err`, the state's halves
    /// and record are unchanged and the state is marked faulted, so the page
    /// caller must drop its slice (AT5b). Returns `Applied::Done` for a
    /// handler, `Applied::Combat` for a combat built-in; `area.travel` is
    /// refused (`Precondition(Rule("area.no_campaign"))`).
    pub fn apply_operation(
        &mut self,
        registry: &OperationRegistry,
        operation: &Operation,
    ) -> Result<Applied, OperationRefusal>;
}

// crate-private, same file: StagedState gains
//   declared: StoreSet, events: Vec<RecordedEvent>, faulted: bool
// with RecordedEvent { event: HistoryEvent, page: bool }.

// crates/crpg-sim/src/history/world.rs — crate-private; the bare-path wrapper
// keeps its signature for the unchanged HistoryWorld::run_script.
impl HistoryWorld {
    pub(crate) fn commit_script_batch(
        &mut self,
        staged: World,
        campaign_script_only: bool,
    ) -> Result<(), HistoryError>;
    // The one tail both batches share; `declared` is the union, `recorded`
    // the staged page's already-fixed events and `campaign_allowed` the
    // campaign-store decision (script state or declared).
    pub(crate) fn commit_page_batch(
        &mut self,
        staged: World,
        campaign_allowed: bool,
        declared: StoreSet,
        recorded: Vec<RecordedEvent>,
    ) -> Result<(), HistoryError>;
}

// crates/crpg-sim/src/campaign.rs — public signature unchanged; private record
// extracted here and passed to commit_page_batch.
impl Campaign {
    pub fn run_script<R>(
        &mut self,
        area: Option<Ulid>,
        script: impl FnOnce(&mut StagedState) -> R,
    ) -> Option<Result<R, HistoryError>>;
}
```

Internal (not public surface): `crate::history::translate_legacy` (and the
crate-private combat-staging helper extracted from `apply_combat`, if combat
entries are kept) become `pub(crate)` or are re-exported crate-privately from
`crates/crpg-sim/src/history.rs` so `src/campaign.rs` can call them; no new file
under `src/history/` is added (keeps `tests/source_walk.rs`'s six-file list).
`CampaignState` gains no public item; its existing crate-private `store_differs`
and `script_only_change` (`src/campaign.rs:75–107`) classify the campaign half.

## T191a — staged operation entry and page union guard

### Interface

`src/campaign.rs`:
- `StagedState` struct keeps `world`, `campaign`; adds private `declared`,
  `events`, `faulted` as Reading 2. `new`, `world`, `into_parts`, the seven
  staging methods keep their T185 bodies/signatures; `into_parts` discards the
  record. Add the one public `apply_operation` method (doc in Shared interface).
- `Campaign::run_script` body: after `let result = script(&mut staged);`, pull
  `staged`'s Private record apart (`let StagedState { world: staged_world,
  campaign, declared, mut events, faulted } = staged;`), check `faulted`, drain
  the remaining `SimEvent`s from `staged_world` and translate/append them, compute
  `campaign_allowed` from `self.state.script_only_change(&campaign)` (kept as the
  one `.script_only_change(` call) and `declared` (a store difference in a
  campaign store not in script state is allowed only if declared), then call
  `held.commit_page_batch(staged_world, campaign_allowed, declared, events)`; on
  `Ok` publish `self.state = campaign` and return `Some(Ok(result))`; on `Err`
  return `Some(Err(error))` with no publish. `None` for an unheld area before
  running the closure is unchanged.
- `StagedState::apply_operation` body follows Readings 3–7 exactly: `let (entry,
  call) = registry.check(operation)?`; match `Entry`; handler steps 4–6 as
  Reading 4; record and publish as Reading 5; combat as Reading 7; on any `Err`
  set `self.faulted = true` and return it with no other change. Use
  `OperationContext::with_campaign(&mut next_world, Some(&mut next_campaign), ..)`;
  do not clone `self.world` for step 4; clone only for step 5. The existing
  `src/history/apply.rs` `apply_checked` remains the live path and shares the
  handler/combat staging helper so error order and event order cannot drift.

`src/history/world.rs`:
- `HistoryWorld::run_script` source unchanged (`self.commit_script_batch(staged,
  true)?;`).
- `commit_script_batch` keeps its signature and delegates to
  `commit_page_batch(staged, campaign_script_only, StoreSet::EMPTY, Vec::new())`.
- `commit_page_batch` implements Reading 8's ordered guard (latch/record check is
  in `Campaign::run_script`, then payload kind, live-id match, per-store
  classification, `commit(staged, events, staged.tick())`). `declared` is a
  `StoreSet` imported from `crate::operation`; `Store::ALL` is iterated.
  `RecordedEvent` is crate-private (`event: HistoryEvent, page: bool`).
  Commit refusal returns unchanged; no journal/world/version write before all
  checks pass (`commit` remains the only writer, `src/history/world.rs:793–870`).

`src/history.rs` / `src/history/apply.rs`:
- `translate_legacy` becomes `pub(crate)` (or a crate-private re-export).
- If combat entries are kept (Reading 7), extract `apply_combat`'s steps 4–6
  staging into a crate-private helper in `src/history/apply.rs`; `apply_combat`
  calls it and then commits exactly as today, and `StagedState::apply_operation`
  calls it and records its events. `perform_action_tracked(` stays named only in
  `src/history/apply.rs` (pin `tests/operation_combat.rs:86–95`).
- No `serde_json::to_` under `src/history/`; no new history file; imports stay
  explicit (`tests/source_walk.rs:626–660`).

`src/lib.rs`: no change (all types already re-exported at `:41–44`, `:58–66`,
`:73–77`). No new dependency, no `HashMap`/`HashSet`, no float, no `unsafe`, no
`#[deprecated]`, no `#[allow(dead_code)]`.

### Behaviour

- **P-1 Staged record.** `StagedState::new(w, c)` has an empty declared union,
  an empty event record and `faulted = false`; `Clone` copies them and `==`
  compares them; `world()` is `&w`; `into_parts()` is `(w, c)` and discards the
  record, after which `StagedState::new(w, c)` equals a fresh state. Script
  methods leave the record untouched.
- **P-2 Steps 1–2 first.** `apply_operation` calls `registry.check(operation)`
  before touching any state: an ungrammatical id is `BadOperationId` (step 1), a
  well-formed unknown id `UnknownOperation` (1), a wrong argument call
  `Arguments(..)` (2), an over-long call `CallTooLarge` (2), a target-rule break
  `Target` (2); each leaves the staged halves and record unchanged and sets
  `faulted = true`.
- **P-3 Handler steps 4–6 and success.** Step 4 runs the handler's precondition
  on the current staged world (`Err(r)` → `Precondition(r)`, step 4). Step 5 runs
  the handler on a clone of both halves through
  `OperationContext::with_campaign(Some(campaign))`; an exhausted context →
  `Budget` (step 5), else a run `Err(r)` → `Run(r)` (step 5). Step 6 checks every
  store outside `handler.changes` in `Store::ALL` order on both halves; the first
  difference is `NotAllowedChange { store }` (step 6). Success appends page
  events, `Operation { id, actor, target, call }` (the registry's canonical call
  text) and handler-drained translated events in that order, replaces both
  halves with the clones, unions `handler.changes` into the declared set and
  returns `Ok(Applied::Done)`; the staged world's event queue is empty.
  `read_campaign`/`stage_campaign` work on a fresh `StagedState::new(w,
  CampaignState::new())`.
- **P-4 Combat entry.** `Entry::Combat` runs steps 4–6 on the staged world
  (`validate_action` → `Precondition(HandlerRefusal::Combat)`; clone and
  `perform_action_tracked` → `Run(HandlerRefusal::Combat)`;
  `undeclared_change(&staged, COMBAT_CHANGES)` → `NotAllowedChange { store }`),
  records the prior page events then `resolved_event` (if any), translated
  drained events and `push_transition` facts in `apply_combat`'s order with no
  `Operation` event, unions `COMBAT_CHANGES`, and returns
  `Ok(Applied::Combat(outcome))`. Any refusal leaves the staged state unchanged
  (apart from `faulted`) and names the live path's error.
- **P-5 Travel entry.** `Entry::Travel` returns
  `Err(OperationRefusal::Precondition(HandlerRefusal::Rule(AREA_NO_CAMPAIGN)))`
  without changing the staged halves or record (apart from `faulted`).
- **P-6 Refusal atomicity and fault latch.** Any `Err` from `apply_operation`
  leaves `world`, `campaign`, `declared` and recorded events exactly as before
  the call and sets `faulted = true`; later calls may run, but a faulted staged
  state never commits. `Campaign::run_script` with a faulted staged state
  returns `Some(Err(HistoryError::NotScriptChange))` without committing or
  publishing, even when the closure returns normally after swallowing the `Err`.
  A closure panic propagates and leaves the campaign byte-identical.
- **P-7 One page, one commit, chronological journal.** Events are committed in
  page order: page events queued before an operation, then that operation's
  `Operation` event, then its own drained consequences; combat entries have no
  `Operation`; page events after the last operation follow all recorded events.
  One `commit` assigns consecutive sequences and one tick (`staged.tick()`);
  `Operation` events set the wrapper version to 4 via `commit`'s lazy rule;
  zero-event plain script batches still change no version; the API returns the
  closure's value on `Ok`. `Operation` precedes its own consequences.
- **P-8 Guard classifications.** With `declared` the accepted-operation union,
  the guard allows a staged store difference iff it is declared or script state:
  `Quests` and `Continuations` are script state, `Entities` is script state only
  when the holder live-id loops hold, `CampaignVariables` is not script state,
  and the other 12 World stores are not script state; anything else returns
  `HistoryError::NotScriptChange`. A declared store is allowed on either half.
  With no operations (`declared = EMPTY`) this is exactly the T185 guard. A
  handler's context write outside its own `handler.changes` is refused at its
  own step 6 even if another operation in the page declared that store; a store
  difference declared by any operation in the page is accepted by the
  field-level commit guard whoever wrote it (through the public surface only a
  declaring handler can write a non-script store; `restage` via
  `into_parts`/`new` clears the record).
- **P-9 Event validation.** Page-tagged events must translate from
  `Spawned`/`Despawned` only (else `NotScriptChange`); operation-tagged events
  may be any event the staged operation produces (e.g. `Died` from a declared
  operation). Across the whole page, sorted `Spawned`/`Despawned` ids equal the
  live-id differences between live and staged worlds (else `NotScriptChange`),
  so a forged event, a dropped event, or a spawn-and-despawn of one entity
  inside one page is refused; non-operations' payloads (`Operation` included)
  are bounded by `commit` (`StringLimit`).
- **P-10 RNG and refused pages.** The staged world's RNG is the only stream; a
  successful handler declaring `Rng` may draw (e.g. `check.roll`), and only a
  successful `commit` publishes those draws. A refused operation drops its
  clone; a refused/latched or faulted page commits nothing, leaving the live
  wrapper's `rng` and bytes unchanged (verified by `history_hash`/`snap`); a
  handler that draws without declaring `Rng` is refused at step 6 with
  `NotAllowedChange { store: Rng }`. `HistoryWorld::run_script` still refuses
  every RNG change.
- **P-11 Byte identity and unchanged bare batch.** `HistoryWorld::run_script`
  keeps its signature, order, events and bytes; `tests/script_batch.rs` and
  `tests/script_batch_contract.rs` pass unedited; `Campaign::run_script` with no
  operations keeps T185 Q-5 to Q-10 bytes; every golden, hash, save, replay and
  `HISTORY_VERSION = 4` stays; a page with one handler operation commits the same
  area bytes, `history_hash`, `campaign_hash` and `Operation` envelope as
  `HistoryWorld::apply_operation` on a twin (when the handler touches no
  campaign state; with empty campaign state `campaign_hash` equals the twin's
  `history_hash`).
- **P-12 Campaign changes by a declared operations.** A handler declaring
  `CampaignVariables` that stages a variable through `stage_campaign` passes
  step 6 and the page guard; `Campaign::run_script` publishes the staged
  campaign state only after the commit; the journal carries its `Operation`
  envelope in the actor's area; a refusal leaves the variable absent/unchanged
  (AT26 for pages). A campaign variable change without a declaration stays
  refused.

### Tests

New files `tests/staged_operations.rs` (implementer) and
`tests/staged_operations_contract.rs` (two keys, the same rows through the public
API); source/unit pins live beside existing ones. Each named for its row; every
expected value is written by hand from this contract.

- **P1 `staged_state_record_is_private_and_cleared_by_into_parts`** (P-1).
  Input: `w = World::new(7)` with `x = w.spawn(EntityMeta {}).unwrap()`;
  `st = CampaignState::new()`;
  `s = StagedState::new(w.clone(), st.clone())`; `t = s.clone()`.
  Expected: `s == t`; `s.world() == &w`;
  `s.clone().into_parts() == (w.clone(), st.clone())`; after
  `reg("test.mark", handler(Q, mark))` and
  `s.apply_operation(&reg, &op("test.mark", x, None)) == Ok(Applied::Done)`,
  `s != StagedState::new(w.clone(), st.clone())`; then
  `s.clone().into_parts() == (w.clone(), st.clone())` and a new state equals
  the fresh one.
- **P2 `registry_steps_refuse_before_any_stage_change`** (P-2). Input: `(h, x,
  _) = fixture()`; `s = StagedState::new(h.world().clone(), CampaignState::new())`;
  registry with `test.mark`. Expected: `apply_operation(&reg, &op("bad", x, None))`
  == `Err(BadOperationId)` step 1; `... op("test.unknown", x, None)` ==
  `Err(UnknownOperation)` step 1; wrong arg kind/unknown arg → `Arguments`;
  over-long call → `CallTooLarge` step 2; target given to a `Forbidden` handler →
  `Target` step 2; after each, `s.world() == h.world()`, the staged campaign is
  empty and `Campaign::run_script(Some(a), |s| { let _ = s.apply_operation(...); })
  == Some(Err(NotScriptChange))`.
- **P3 `handler_runs_steps_4_to_6_and_records_its_call`** (P-3). Input: `(h, x,
  _) = fixture()`, `c = Campaign::new(h.clone())`, handler `test.mark` declares
  `Q` and runs `ctx.stage(|w| w.set_quest_state(q, s1))`, precondition ok.
  Expected in `c.run_script(Some(a), |s| s.apply_operation(&reg,
  &op("test.mark", x, None))) == Some(Ok(Applied::Done))`: area contains
  `quest_state(q) == Some(s1)`, `c.state()` empty; the last envelope is
  `Operation { id: "test.mark", actor: x, target: None, call: oracle_call }` with
  `tick == staged.tick()`, `version() == 4`; a separate campaign with the same
  page but a failing precondition returns `Some(Err(HistoryError::NotScriptChange))`
  and `snap(&c) == before`. Refusals on fresh states: precondition Err →
  `Precondition(Rule("test.no"))` step 4; run Err after staging →
  `Run(Rule("test.late"))` step 5, staged quest absent; handler declaring `Q`
  that spawns → `NotAllowedChange { store: Entities }` step 6; loop
  `ctx.stage(|w| w.set_quest_state(q, u(i+1)))?` `0..=MAX_OPERATION_UNITS` →
  `Budget` step 5 twice (direct and ignoring the error); exactly
  `0..MAX_OPERATION_UNITS` → `Ok(Applied::Done)` with `u(100_000)`.
  `read_campaign(|s| s.is_empty())` on `StagedState::new(w, CampaignState::new())`
  → `Ok(true)`; `stage_campaign` works.
- **P4 `combat_entry_stages_without_an_operation_event`** (P-4). Input: a
  `Fixture::standard()` turn-based history wrapped in `Campaign::new`, the actor
  and a twin `HistoryWorld`; `Operation` built by `CombatAction::to_operation`
  for `combat.end_turn`. Expected: page `apply_operation` returns
  `Ok(Applied::Combat(None))` (or the same outcome as the live twin), the staged
  world matches the twin's after `HistoryWorld::apply_operation`, and the new
  journal envelopes equal the twin's with no `HistoryEvent::Operation`; a
  `combat.use_ability` with a precondition/run failure returns
  `Precondition(HandlerRefusal::Combat(e))` / `Run(HandlerRefusal::Combat(e))`
  and changes nothing; an undeclared change is `NotAllowedChange { store }` in
  `Store::ALL` order.
- **P5 `travel_is_refused_on_a_staged_state`** (P-5). Input: `c =
  Campaign::new(H(7, a))`, registry `OperationRegistry::builtins()`, op
  `area.travel` with `to: b`. Expected:
  `c.run_script(Some(a), |s| s.apply_operation(&reg, &op))` ==
  `Some(Err(HistoryError::NotScriptChange))` (latch) and `snap(&c)` unchanged;
  calling on a standalone `StagedState` returns
  `Err(OperationRefusal::Precondition(HandlerRefusal::Rule("area.no_campaign")))`
  with the staged state unchanged.
- **P6 `a_refused_second_operation_applies_neither`** (P-6). Input: `(h, x, _) =
  fixture()`, `c = Campaign::new(h.clone())`, `before = snap(&c)`; handler
  `test.mark` (Quests, sets q=s1), handler `test.bad` declares `Q` and spawns.
  Expected: `c.run_script(Some(a), |s| { let ok = s.apply_operation(&ok_reg,
  &op("test.mark", x, None)); let bad = s.apply_operation(&bad_reg,
  &op("test.bad", x, None)); assert_eq!(ok, Ok(Applied::Done));
  assert_eq!(bad, Err(NotAllowedChange { store: Entities })); })` ==
  `Some(Err(HistoryError::NotScriptChange))`; `snap(&c) == before`, quest
  unbound, no entity spawned. Also a closure that panics after
  `s.apply_operation` (Via `catch_unwind`) is `Err(_)` and `snap(&c) == before`;
  a standalone staged state after a failed call has the same `world()` and
  campaign as before.
- **P7 `one_page_commits_once_in_chronological_order`** (P-7). Input: `(h, x, _)
  = fixture()`; `c = Campaign::new(h.clone())`; op1 `test.spawn` declares
  `E`+`Q`, run `ctx.stage(|w| w.spawn(EntityMeta {}))` and sets `q=s1`;
  op2 `test.mark` declares `Q`, sets `q=s1`; closure:
  `let h1 = s.spawn_continuation(k(0));` `ok1 = s.apply_operation(&reg1,
  &op("test.spawn", x, None));` `let h2 = s.spawn_continuation(k(1));`
  `ok2 = s.apply_operation(&reg2, &op("test.mark", x, None));`. Expected
  `Some(Ok((h1, ok1, h2, ok2)))` with `ok1 == ok2 == Ok(Applied::Done)`; the new
  envelopes after `acknowledge` are, in order, `Spawned { entity: h1 }`,
  `Operation { id: "test.spawn", .. }`, `Spawned { entity: e1 }` (the new entity
  `e1`), `Spawned { entity: h2 }`, `Operation { id: "test.mark", .. }`; all at
  one tick (`c.area(Some(a)).unwrap().world().tick()`), consecutive sequences,
  `version() == 4`; then a no-op closure `|_| 5` adds no envelope and keeps the
  version; a page with only script methods adds zero envelopes and keeps
  version 1.
- **P8 `the_guard_allows_script_state_and_declared_sets_only`** (P-8). Input:
  each of: (i) closure `|s| { s.set_quest_state(q, s1); s.spawn_continuation(k(0)) }`
  no ops → `Some(Ok(()))`, quest set/one holder, zero envelopes; (ii) closure
  with op declaring `T` (`Transforms`) whose run inserts `Transform::default()`
  for `x` → commits, envelope has its `Operation` and the transform is present;
  (iii) closure with op declaring `Q` whose run sets a quest; then in the same
  page restage writes a transform (`restage(s, |w,_| w.transforms_mut().insert(x,
  Transform::default()))`) → `Some(Err(NotScriptChange))` and `snap` unchanged
  (the restage cleared the record, so the transform is undeclared); (iv) closure
  with two ops: op1 declares `T` and inserts transforms, op2 declares `Q` only
  and tries to insert a second transform in its run → op2 returns
  `Err(NotAllowedChange { store: Transforms })` at step 6; (v) closure with op
  declaring `CampaignVariables` changing `"test.flag"` → commits and state has
  the flag; (vi) closure with op declaring nothing that does nothing, followed
  by restage changing transforms → `Some(Err(NotScriptChange))`. Expected as
  stated; snap before/after each refusal equal.
- **P9 `page_events_and_operations_are_validated`** (P-9). Input: (i) closure
  `|s| { let _ = s.spawn_continuation(k(0)); restage(s, |w,_| { let t =
  w.tick(); w.events_mut().push(t, SimEvent::Died { entity: x }); }); }` no ops →
  `Some(Err(NotScriptChange))`, `snap` unchanged; (ii) closure that spawns a
  holder and immediately despawns it → `Some(Err(NotScriptChange))`; (iii) a
  handler declaring `E` that spawns an entity, then a second handler declares
  `E` that despawns another entity → commits with `Operation`, `Spawned`,
  `Operation`, `Despawned` in order and sorted live-id matching; (iv) a handler
  declares `Combatants`/etc. and enqueues `Died` via a combat effect (or the
  combat entry) → `Died` is allowed after its `Operation`/combat event; (v) an
  op declaring `E` that spawns and despawns the same entity in one run →
  `Some(Err(NotScriptChange))` (net live-id mismatch) and nothing commits; (vi)
  a handler declares `Entities` and enqueues a fake `Spawned` without spawning →
  `Some(Err(NotScriptChange))`.
- **P10 `a_refused_page_changes_no_rng_or_bytes`** (P-10). Input: `(h, x, _) =
  fixture()`; handler `test.roll` declares `Rng` + `Q`, run
  `ctx.stage(|w| w.rng_mut().stream("check.roll").next_u64())` then sets `q=s1`;
  handler `test.bad` declares `Q` and spawns. (i) page `[roll, mark]` → commits;
  `version()==4`; compare twin with same draws `history_hash`/bytes. (ii) page
  `[roll, bad]` → `Some(Err(NotScriptChange))`, `snap(&c)` and `history_hash`
  unchanged, `c.quest_state(q)==None`; a standalone staged state after `roll`
  succeeds shows `world()` RNG state changed relative to the live state, but
  after a refused `bad` on a fresh state the staged RNG is unchanged. (iii) a
  handler that draws without declaring `Rng` → `Err(NotAllowedChange { store:
  Rng })` step 6 and nothing staged. (iv) `HistoryWorld::run_script` drawing →
  `Err(HistoryError::NotScriptChange)` unchanged.
- **P11 `bare_batch_and_existing_goldens_are_unchanged`** (P-11). Input:
  untouched `tests/script_batch.rs`, `tests/script_batch_contract.rs`,
  `tests/campaign_quests.rs`, `tests/campaign_quests_contract.rs`; plus
  `HistoryWorld::run_script` on a twin and `Campaign::run_script` with a
  script-only closure `|s| s.set_quest_state(q, s1)`: expected same bytes,
  `history_hash`, `campaign_hash == history_hash(twin)`, `last_sequence`,
  `version`, zero envelopes; `tests/operation_apply*.rs` unchanged; golden gate
  per Definition of done.
- **P12 `a_declared_campaign_variable_change_commits_once`** (P-12). Input:
  `st = CampaignState::new()`; `c = Campaign::restore(st, vec![H(7, a)]).unwrap()`;
  handler declares `C` and runs `ctx.stage_campaign(|s|
  s.set_variable("test.flag", DataValue::Bool(true)))`; expected
  `c.run_script(Some(a), |s| s.apply_operation(&reg, &op)) ==
  Some(Ok(Applied::Done))`, `c.state().variable("test.flag") ==
  Some(&DataValue::Bool(true))`, area journal has one `Operation` envelope,
  `campaign_hash` changes from before; the handler declares nothing →
  `Some(Err(NotScriptChange))` and `snap(&c)` unchanged. A campaign with state
  and a plain script batch `|_| 5` leaves state and bytes unchanged (T185 Q10).
- **G1 `at11_scope_guard_keeps_its_script_site_pin`** (existing, no edit
  needed if implemented as Reading 14). Expected `tests/scope_guard.rs` passes:
  `Campaign::run_script` names `.script_only_change(` exactly once, the four
  `CampaignState` destructures stay, three `World` destructures stay; plus the
  new P8/P9 tests are the guard coverage for `not allowed` on the page path.

Keepers called out by name: `script_batch::batches_equal_the_typed_methods`,
`script_batch::non_script_changes_are_refused`,
`script_batch::every_compared_field_is_refused`,
`script_batch::no_change_is_byte_identical`,
`script_batch::refused_commits_change_nothing`,
`script_batch_contract::*`, `campaign_quests::*`,
`campaign_quests_contract::*`, `operation_apply::*`,
`operation_apply_contract::*`, `operation_combat::perform_action_enters_as_an_operation`,
and every golden suite. They stay unedited and pass.

### Owns

- `crates/crpg-sim/src/campaign.rs`
- `crates/crpg-sim/src/history/world.rs`
- `crates/crpg-sim/src/history/apply.rs`
- `crates/crpg-sim/src/history.rs` (visibility of `translate_legacy` and the
  shared combat staging helper only; no new file, no JSON encoding)
- `crates/crpg-sim/tests/staged_operations.rs` (new)
- `crates/crpg-sim/tests/staged_operations_contract.rs` (new)
- `crates/crpg-sim/AGENTS.md` and `docs/architecture/crpg-sim.md` (documentation
  per Definition of done)
- `crates/crpg-sim/tests/scope_guard.rs` only if the architect chooses to move
  the `.script_only_change(` pin; this draft keeps it passing unedited.

## Errors

| Value | Text | Notes |
|---|---|---|
| `OperationRegistry::check` errors | existing `OperationRefusal` text | steps 1–2 of `StagedState::apply_operation`; unchanged from `HistoryWorld::apply_operation` (`src/operation/registry.rs:198–225`, `src/operation/mod.rs:122–175`) |
| `OperationRefusal::Precondition(r)` | existing `OperationRefusal` text | step 4 handler precondition; `Precondition(Rule("area.no_campaign"))` for `Entry::Travel` |
| `OperationRefusal::Precondition(HandlerRefusal::Combat(e))` | existing | step 4 combat `validate_action` |
| `OperationRefusal::Run(r)` / `Run(HandlerRefusal::Combat(e))` | existing | step 5 handler/combat run |
| `OperationRefusal::Budget` | `Budget at operation/5` | step 5, sticky context exhaustion, before the run's own error |
| `OperationRefusal::NotAllowedChange { store }` | `NotAllowedChange at operation/6` | step 6, first undeclared store in `Store::ALL` order on either half; also the page's per-operation AT5b refusal |
| `HistoryError::NotScriptChange` | `NotScriptChange at history` | `Campaign::run_script` page batch: fault latch, page payload outside `Spawned`/`Despawned`, live-id mismatch, or a store difference outside script state and the declared union (pick; Open Question 1) |
| `HistoryError::{SequenceExhausted, EventLimit, ByteLimit, StringLimit}` | existing | step 7 commitment, returned unchanged; nothing published |
| `None` from `Campaign::run_script` | no text | unheld area, closure not run |
| everything else | unchanged | no new `CampaignError`, `HistoryError`, `ContinuationError`, `HandlerRefusal`, `OperationRefusal`, `Store`, `StoreSet` or `HistoryEvent` variant in this draft; no new error type |

## What must not change

- Every golden under `crates/crpg-sim/tests/goldens` and
  `crates/crpg-testkit/goldens`, byte for byte; every `state_hash`,
  `history_hash`, `campaign_hash`, replay, save and CLI golden test.
- `HistoryWorld::run_script`'s source, signature, order, events and bytes
  (`src/history/world.rs:316–324`); `tests/script_batch.rs` and
  `tests/script_batch_contract.rs` byte for byte; `tests/campaign_quests*.rs`
  and `tests/operation_apply*.rs` unchanged and passing.
- `World`'s fields, `WorldRepr` and serde; `HistoryWorld`'s fields and serde;
  `HistoryEvent` and its variants; `HistoryError`'s variants;
  `HISTORY_VERSION` (4); `CampaignState`'s fields and serde; `Campaign`'s serde
  and `campaign_hash`; `Store`, `StoreSet`, `Store::ALL` (16); `Campaign`'s other
  public methods (`new`, `restore`, `insert_area`, `state`, `area`, `area_mut`,
  `areas`, `quests`, `quest_state`, `apply_operation`); `Campaign::run_script`'s
  public signature and return shape.
- `operation/context.rs`'s `OperationContext` public methods and budget;
  `OperationRegistry` and its errors; `Applied` variants; `HistoryWorld::apply_operation`
  and `Campaign::apply_operation` behaviour; `area::preflight`; `run_systems`'
  tick order.
- Every existing test and test-support file byte for byte (including
  `tests/scope_guard.rs`), except the two new test files. Any other edited
  existing test is a stop-and-report.
- `crpg-data`, `crpg-rules`, `crpg-core`, `crpg-contracts`,
  `rust-toolchain.toml`, `crpg-script`, `crpg-server`, every schema,
  `campaigns/`, `rulesets/`, and every crate but `crpg-sim`.
- No dependency; no `HashMap`/`HashSet`; no `f32`/`f64`; no `unsafe`; no
  `#[deprecated]`; no `#[allow(dead_code)]`; no `serde_json::to_` under
  `src/history/`; no new file under `src/history/`.

## Dependency edges

None. `tools/lint/deps.py` `ALLOWED` is unchanged. `crpg-sim` only uses its
existing dependencies (`crpg-core`, `crpg-data`, `crpg-rules`, `indexmap`,
`serde`, `serde_json`, `blake3`).

## Definition of done

`<base>` is this draft's base `6e131be5`.
```
cargo fmt --all
cargo clippy -p crpg-sim --all-targets --locked -- -D warnings
cargo test -p crpg-sim --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo clippy -p crpg-godot --features engine --all-targets --locked -- -D warnings
git diff --exit-code <base> -- crates/crpg-sim/tests/goldens crates/crpg-testkit/goldens
git diff --exit-code <base> -- crates/crpg-sim/tests/script_batch.rs crates/crpg-sim/tests/script_batch_contract.rs
python tools/lint/deps.py
python tools/lint/determinism.py
python -m unittest discover -s tools/lint -p "test_*.py"
git diff --check
```
`git diff --name-only <base>` lists only the Owns files. Documentation (signed,
same commit): `docs/architecture/crpg-sim.md` gains a section for the staged
operation entry and union guard; `crates/crpg-sim/AGENTS.md` "Public API" names
`StagedState::apply_operation` and the extended batch tail, and adds a trap:
the staged operation entry runs steps 1, 2, 4–6 (no 3/7/8), refuses `area.travel`,
shares `apply_combat`'s staging for combat entries, and a refused call latches
the staged state so `Campaign::run_script` commits nothing; a page store
difference is allowed only if script state or declared by a same-page operation,
and `restage`/`into_parts` clears the record. `docs/architecture/crpg-script.md`
and `crpg-server` docs are not edited here.

## Out of scope

- `crpg-script` (`PageEffect::Operation`, `Fault::Operation`, the interpreter's
  per-slice clone/drop, `PAGES_CALL_OPERATIONS = true`) — F0i-2.
- `crpg-server` (`Host` registry ownership, moving `run_page_pass` onto
  `Campaign::run_script`, `Accepted`/refusal mapping) — F0f.
- F8 rolling checks and `dialogue.choose`; quest storage move and accessor
  removal (F0c-2d); `var.*` (F4); any new protocol, schema, golden or content.
- An ADR or `tasks/` edit; any `#[deprecated]`; any `crpg-sim` value change on
  a no-operation path.

## Manager edits this contract implies (not made here)

- `tasks/BACKLOG.md`: row T191a (F0i-1), one part, kind C, S-set, two keys;
  base `6e131be5`; depends only on F0b and F0c-2a (merged).
- ADR-0039: no row text change needed (F0i-1 was split from F0i in the T185
  manager edits); if the architect accepts Open Question 2/3, record whether
  the fault latch and combat-entry support are F0i-1 or F0i-2 scope.
- F0i-2's contract must carry the calls listed in Reading 18 (registry on the
  page pass, `Fault` surfacing `OperationRefusal`, drop the slice on `Err`,
  never `into_parts` mid-batch, `PAGES_CALL_OPERATIONS = true`). F0f's contract
  must move `run_page_pass` to `Campaign::run_script` and map `None`/`Some(Err)`
  to `HostError::Invariant`; a `Faulted` slice stays an `Ok(report)` no-commit.
- F8's contract must supply check definitions/ruleset to a rolling operation
  without storing them in `World` or `StagedState` (Open Question 8); confirm
  that `StagedState::apply_operation`'s signature does not need a
  ruleset/check-table parameter and F8 extends the registry/context instead.

## Decisions for the user

None. The staged entry is engine-internal and preserves every golden, hash,
save and content; no player-visible or author-visible behaviour changes here.

## Open questions for the architect

1. **Commit-time refusal name (A1.7 `NotAllowedChange`).** The per-operation
   refusal is `OperationRefusal::NotAllowedChange { store }` at step 6 (the
   reachable AT5b case). The commit-time union backstop can only be reached by a
   direct staged write; the draft returns `HistoryError::NotScriptChange` to
   preserve T185's `Option<Result<R, HistoryError>>` and the T182c "no new
   `HistoryError` variant" trap. Options: (a) keep `NotScriptChange` (pick);
   (b) add `HistoryError::NotAllowedChange { store }` and return it only for a
   page with declarations; (c) change `Campaign::run_script`'s error type to a
   new enum. `NotAllowedChange at operation/6` stays the operation path's text.
2. **Fault latch scope.** The draft latches `StagedState` on any `apply_operation`
   `Err` and refuses the commit (`NotScriptChange`). Options: (a) latch in
   `StagedState` (pick; strongest AT5b backstop); (b) no latch, document that
   F0i-2 must drop its slice (AT5b only at script/host level); (c) latch plus
   refuse subsequent `apply_operation` calls (needs a new refusal/rule). If (a),
   confirm `NotScriptChange` is the right `HistoryError` for a latched batch.
3. **Combat built-ins and travel at the staged entry.** The draft supports
   `Entry::Combat` via a shared helper in `src/history/apply.rs` (no `Operation`
   event, `Applied::Combat`) and refuses `Entry::Travel` with existing
   `AREA_NO_CAMPAIGN`. Options: (a) keep both (pick); (b) support handlers only
   and refuse combat with a new rule id; (c) refuse travel with a new rule id
   `area.staged_travel` rather than `area.no_campaign`. Confirm page combat is
   allowed under F0i-2/`PAGES_CALL_OPERATIONS` or must be refused by compile.
4. **Event live-id rule for declared entity operations.** The draft keeps the
   whole-page sorted `Spawned`/`Despawned` == live-id difference check, so an
   operation declaring `Entities` that spawns and despawns one entity in one
   page is refused (like T168a's holder trap), although the live single-operation
   path allows it. Options: (a) keep the whole-page match (pick); (b) exempt
   operation-tagged `Spawned`/`Despawned` when `Entities` is declared and rely on
   the handler's step 6 (mirrors live `apply_checked` exactly); (c) split the
   record into page-origin and operation-origin lists and validate only page
   origin. Pick (a) for uniformity; (b) is simplest if matching live bytes for
   operation spawn+despawn matters.
5. **Direct `restage` and the staged record.** `into_parts`/`new` discard the
   record (declared, events, faulted), so a `restage` after an operation forgets
   that operation's journal event and declaration; a direct non-script write
   after an operation is judged with an empty union. Options: (a) accept and
   document (`restage` is a fresh-state test helper; F0i-2 clones/assigns the
   whole value and never uses it mid-batch) (pick); (b) add a crate-private test
   accessor preserving the record (not available to two-keys integration tests);
   (c) add a public staged-write surface (rejected: T185 Reading 6 bans raw
   halves and would let a direct write ride a same-page declaration).
6. **Campaign variables in a page.** The draft lets a handler declaring
   `CampaignVariables` stage a campaign variable through `stage_campaign` and
   have the page guard/commit accept it (A1.4, A2.3). Confirm F0i-1 should allow
   this now (pick) rather than keeping variables operation-only; if allowed, a
   page can change campaign state whose `Campaign::run_script` publishes only
   after commit (Reading 14) and its `Operation` is in the actor's area journal.
7. **What counts as script state per store.** The draft hard-codes `Quests`,
   `Continuations` and holder-only `Entities` as script state in the guard
   (mirroring `World::script_only_change`, `src/world.rs:1454–1515`) and lets
   campaign script state be whatever `CampaignState::script_only_change`
   excludes (`src/campaign.rs:101–107`; today none). Options: (a) this per-store
   classification replacing the `script_only_change` boolean in the batch tail
   (pick); (b) keep `script_only_change` as the script predicate and add the
   declared set separately per `Store::ALL` (would need a per-store callback);
   (c) define a new crate-private `World::store_script_state(store)` beside
   `store_differs`. Pick (a) for the tail and keep `script_only_change` for the
   bare path and the T185 scope pin.
8. **Definition tables/ruleset for rolling checks (F8).** F0i-1's entry passes
   only `&OperationRegistry`; no ruleset/check table is stored in `StagedState`
   or `World`. Confirm F8 will extend the registry/handler construction or
   `OperationContext` (not `StagedState::apply_operation`'s signature) for a
   check that rolls; the draft only guarantees the staged world's RNG and the
   `Rng` declaration path work (Reading 13).
9. **Should `StagedState::apply_operation` be exposed to `crpg-script`'s
   transitional `Interpreter::advance(&mut World, …)` adapter?** The adapter can
   call an operation on a throwaway `StagedState` (campaign empty, record
   dropped by `into_parts`), which would journal nothing and lose campaign
   writes. The draft forbids operations through that adapter and requires F0i-2
   to use the staged advance; confirm that matches F0c-2b's manager edit.

## Agent log
- 2026-12-25 (UTC) · opencode-go/deepseek-v4.1-flash + T191a-draft-a · Blind draft of the ADR-0039 F0i-1 `crpg-sim` contract from the merged `6e131be5` base (T185 present) and the fact pack, re-checked at this base; every Behaviour item has a named test and every claim cites file:line.
