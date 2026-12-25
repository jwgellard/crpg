# T191a draft b — F0i-1 (ADR-0039 row F0i-1 "Page bridge, sim step"): `crpg-sim` contract draft (blind)

Status: **draft** (blind; written without seeing the other draft). Base `6e131be5`
(BRIEF's). Row F0i-1 is `docs/adr/0039-crpg-range-and-scope.md:1806`; the split
note is `:2236`. Every claim about current code was re-checked at this base:
T185 is merged here (`Campaign::run_script` at
`crates/crpg-sim/src/campaign.rs:298–313`, `StagedState` at
`crates/crpg-sim/src/campaign.rs:399–469`), so the fact pack
`docs/reviews/F0c-2b-F0i-script-facts.md` (base `038dcbd5`) is cited only where
it still matches; where its line numbers moved I cite this base. Paths without
a crate prefix are under `crates/crpg-sim/`.

Notation: T185's (`tasks/T185.md:20–39`) holds — `u(n)`, `a = u(41)`,
`b = u(42)`, `H(s, x)`, `bare(s)`, `bytes`, `snap`, `q = u(800)`, `s1 = u(801)`,
`s2 = u(802)`, `k(n)`, `fixture()`, `restage`. Additions: `reg(&[(id, changes,
run)])` is an `OperationRegistry` of parameterless test handlers with
`target: Forbidden`, an accepting precondition and the given `StoreSet` and
run fn, built exactly as `tests/campaign_ops.rs:68–91`;
`op(id)` is `Operation { id: id.into(), actor: x, target: None, args:
BTreeMap::new() }`; `page(c, f)` is `c.run_script(Some(a), f)`; `draw(s)` is a
run fn that does `ctx.stage(|w| { w.rng_mut().draw("test.roll", 1, 6); })`;
`set_cv(v)` is a run fn that does `ctx.stage_campaign(|s| s.set_variable(
"test.flag", v))`. `snap` covers bytes and `campaign_hash`; "byte-identical"
means `snap` equal before and after.

## Task

Give `crpg-sim` row F0i-1 (`docs/adr/0039-crpg-range-and-scope.md:1806`): one
staged operation entry on `StagedState`, built on
`OperationContext::with_campaign` (`src/operation/context.rs:157–166`), that
runs A1.3 steps 1, 2 and 4–6 (`docs/adr/0039-crpg-range-and-scope.md:614–646`)
on the page's staged state in page order and records each call's
`HistoryEvent::Operation` and declared `StoreSet`; and
`Campaign::run_script`'s guard widened from script state to script state **plus
the union of those declared sets**, journaling the recorded events so that one
page is one commit. `HistoryWorld::run_script` (`src/history/world.rs:316–324`)
and `tests/script_batch*.rs` stay byte-identical (row F0i-1). No page
vocabulary, interpreter or host change: `crpg-script` (F0i-2) and `crpg-server`
(F0f) consume this interface later (Reading 13). S-set: the journal's event
order is observable, so rows here are behavioural baselines.

## Parts

| Part | Crate | Scope | Proves | Two keys |
|---|---|---|---|---|
| T191a | `crpg-sim` | `StagedState::{apply_operation}` plus its record list and declared set; `HistoryWorld::commit_script_batch` widened (records + `StoreSet`); the shared staged core of `apply_combat` and of `apply_checked`'s step 6; `Campaign::run_script`'s guard widened | AT5's sim half (page `rest.take` == player `rest.take`, byte for byte), AT1 kept (no `Operation` envelope for combat built-ins), AT5b's script half, one page one commit, and byte identity of the bare batches and every golden | yes: `tests/campaign_page_ops_contract.rs` |

One part, one implementer run: one method on `StagedState` (its body mirrors
`HistoryWorld::apply_checked`, `src/history/apply.rs:63–138`), two private
fields and one crate-private record enum, one widened method
(`commit_script_batch`), one widened call site (`Campaign::run_script`'s guard
line), one extracted helper (the holder live-id loops of
`World::script_only_change`, `src/world.rs:1502–1513`), one shared staged
combat core, one `pub(super)` widening (`translate_legacy`,
`src/history.rs:142`), docs, two test files. Nothing outside `crpg-sim`
builds against it, so there is no companion part.

Routing (`docs/AGENT_TEAM_PLAN.md` §4.2): S-set rows' baselines here are code
assertions in the two-keys module, so an O1 implementer; the two-keys module is
written by a model of another family from the Notation, the Shared interface
and the Tests section alone, through the public API; core crate, so a Claude
reviewer; one fix round.

## Readings
Decisions this contract makes; each is approved with it. Where two shapes were
close, the losing one is named in a line; the points I could not settle alone
are in "Open questions for the architect", with my pick.

1. **What F0i-1 owns.** Row F0i-1 (`:1806`) and the F0i half of A1.7
   (`:699–720`): the staged operation entry, the recorded `Operation` events
   and declared sets, and the widened `Campaign::run_script` guard. Not owned:
   `PageEffect::Operation`, the interpreter's slice loop and
   `PAGES_CALL_OPERATIONS` (F0i-2, `crpg-script`), the host's page pass and its
   registry threading (F0f), the rolling check and its context method (F8),
   the definition's operation table (F0j-2), X3 and Lua registration (F13, X1),
   quest storage (F0c-2d).
2. **The staged entry's signature; where its four inputs come from (point 1).**
   ```rust
   StagedState::apply_operation(&mut self, registry: &OperationRegistry,
       operation: &Operation) -> Result<Applied, OperationRefusal>
   ```
   - *Registry*: by reference, exactly as `Campaign::apply_operation`
     (`src/campaign.rs:333–353`) takes it. The host builds one registry at
     start and never changes it (A1.2, `:591–605`); it is stored in neither
     `World` nor `HistoryWorld` (T182 Reading 13) and it will not be stored in
     `StagedState` either. Steps 1–2 run through
     `OperationRegistry::check` (`src/operation/registry.rs:198–225`), which
     returns the `Entry` and the canonical call text to record.
   - *Definition tables*: none are passed. The only definition data steps 1–2
     read is the registry's own `ActionSignatureStore` — the built-ins plus
     the game's declared signatures (A1.2 `:591–593`; A3.8 `:1269–1273`);
     `crpg-game`'s `OperationTable` is the compile-time twin (F0j-2) and is
     not consulted at run time. A handler is a trusted `fn` pointer
     (`src/operation/registry.rs:33–42`; T182 Reading 5) and reaches the world
     only through its `OperationContext`; no ruleset or definition handle can
     reach it today (T182 Reading 15 defers `record_view`/`roll_check` context
     methods to F3/F8). F8's threading, whatever it is, lands in
     `apply_checked` and this entry together (Reading 13).
   - *Caller*: the server's own page pass (F0f) through `crpg-script`'s page
     slice (F0i-2). A1.3 step 3 (authority, `:618–620`) is the host's and is
     satisfied by construction — "the caller is the server's own page pass or
     AI" — so the entry runs no authority check, as `apply_checked` runs none
     (`src/history/apply.rs:49`: "Steps 3 (authority) and 8 (publication) are
     the host's"). The actor and target come inside the `Operation` the caller
     builds from the page call. Nothing in `crpg-sim` can police the caller;
     F0i-2's contract binds it to the page pass (Reading 13).
   - *Random stream*: the staged `World`'s own `DeterministicRng`, drawn on
     the call's clone through `OperationContext::stage`
     (`src/operation/context.rs:202–205`) with the named streams
     (`CHECK_ROLL_STREAM` for checks (T181c), `COMBAT_ROLL_STREAM` for combat).
     The entry adds no RNG access of its own; a refused call drops the clone
     with its draws and any stream it created (Q-2, Q-11).
   - *Returns*: `Applied` (`src/operation/mod.rs:81–86`) — `Done` for a
     handler entry (it recorded one `HistoryEvent::Operation`), `Combat(
     Option<ActionOutcome>)` for a combat built-in (its outcome) — or one
     `OperationRefusal` naming the A1.3 step (`step()`,
     `src/operation/mod.rs:150–159`). `OperationRefusal::Commit` is never
     produced here: the entry commits nothing (steps 7–8 are the page's one
     commit and the host's publication).
3. **Which steps run, in which order, which error each (point 2).** Steps 1
   and 2, then 4, 5 and 6, per call, mirroring `apply_checked`
   (`src/history/apply.rs:63–138`) but against the staged state:
   1. `registry.check` — `BadOperationId`, `UnknownOperation`, `Arguments`,
      `CallTooLarge`, `Target` (its own order, `registry.rs:202–224`);
   2. step 3 skipped (Reading 2, caller);
   3. step 4 on the **staged** world (`&self.world`, no clone): the handler's
      `precondition` (`src/operation/registry.rs:39`) or `validate_action` for
      a combat built-in (`src/history/apply.rs:184`) — `Precondition(_)`;
      `Entry::Travel` is refused exactly as `apply_checked` refuses it,
      `Precondition(Rule("area.no_campaign"))` (`apply.rs:87–91`;
      `src/operation/builtins.rs:43`);
   4. step 5 on **one clone** of the staged halves through
      `OperationContext::with_campaign(&mut staged_world,
      Some(&mut staged_campaign), operation.actor, operation.target)`
      (the campaign is always attached, so `read_campaign`/`stage_campaign`
      never see `campaign.absent`, `context.rs:211–235`): sticky `Budget` when
      `context.exhausted()` (`apply.rs:103–105`), `Run(_)` otherwise
      (`apply.rs:106`);
   5. step 6 over `Store::ALL` (`context.rs:54–71`) in order, first offending
      store wins, comparing the pre-call staged halves with the run's clone via
      `World::store_differs` (`src/world.rs:1578–1616`) and
      `CampaignState::store_differs` (`src/campaign.rs:75–95`) and skipping
      `handler.changes` (`COMBAT_CHANGES`, `builtins.rs:51`, for combat) —
      `NotAllowedChange { store }` (`apply.rs:107–119`'s shape).
   Per-call all-or-nothing (T182c's rule kept, `apply.rs:47–48`): a refusal at
   any step drops the run's clone, adds no record, does not grow the declared
   set, and leaves the staged world and campaign byte-identical. **What the
   page's caller must do then (point 2, AT5b):** the caller keeps one clone of
   the `StagedState` per page slice and assigns it back whole only when the
   slice completes; on any `Err` it drops the slice clone, so a page whose
   second operation is refused applies neither its first nor its second
   (`:717–719`). `StagedState` is already `Clone + PartialEq`
   (`src/campaign.rs:405`) and that is the seam; F0i-2 owns the discipline,
   F0i-1 proves both halves (Q-2, Q-3).
4. **Which entries (an A1.7 reading of "the same id").** `Entry::Handler` runs
   as above. `Entry::Combat` runs too: A1.7 `:700–702` says "a page and a
   player using the same id run the same handler and the same checks", and
   `judge_call` admits any registered id as a page action
   (`crates/crpg-game/src/operations.rs:240–262`), so a page calling
   `combat.use_ability` must reach the same `perform_action_tracked` path.
   Its journal keeps AT1: exactly the `perform_action` sequence with **no**
   `Operation` envelope (`src/history/apply.rs:175–179`; T182 Reading 8), its
   declared set is `COMBAT_CHANGES`, and its events are recorded as trusted
   run records (Reading 5). `Entry::Travel` is refused (step 3 above): it runs
   over two wrappers with its own commit (`src/history/apply.rs:145–170`) and
   cannot be one page's one commit. Losing option: refuse combat entries and
   make F0i-2 fault on them — no refusal name fits ("a page may not fight"),
   and it contradicts A1.7's parity sentence.
5. **Records and the declared set; event order (points 3 and 4).**
   `StagedState` gains two private fields: `records: Vec<StagedRecord>` and
   `declared: StoreSet` (`StoreSet::EMPTY` at `new`, `src/campaign.rs:415`).
   `StagedRecord` is crate-private: `{ event: HistoryEvent, run: bool }` —
   `run: true` for what an entry call produced (its `Operation` envelope and
   the events its run drained, translated with `translate_legacy`,
   `src/history.rs:142`, widened `pub(super)` = crate-visible), `run: false`
   for script effects flushed from the staged queue. Per successful call, in
   this order: (i) the events the staged queue already held (script effects
   enqueued since the last call, in enqueue order) become `run: false`
   records; (ii) the `Operation` envelope
   (`HistoryEvent::Operation { id, actor, target, call }` with `check`'s call
   text, `apply.rs:123–128`) is appended; (iii) the run's own drained events
   become `run: true` records — for a handler, `Operation` then drained in
   drain order (`apply.rs:123–131`); for a combat built-in, exactly
   `apply_combat`'s event list with no `Operation` envelope — `ActionResolved`
   when the outcome is `Some`, then the drained events, then
   `push_transition`'s facts (`src/history/apply.rs:191–200`;
   `src/history.rs:151`, `:180`). (i) is decided by
   the pending count at clone time, so the split is exact; a refused call does
   nothing at all (Q-2). The record stream is therefore **execution order**,
   and one call's `[Operation, its events]` is byte-identical to what
   `apply_checked` journals for the same call (AT5 parity, Q-5). The declared
   set is the union of every recorded call's set (`handler.changes` or
   `COMBAT_CHANGES`), folded with `StoreSet::with` over `Store::ALL` — no new
   `StoreSet` method. `into_parts` (`src/campaign.rs:425–427`) keeps its
   `(World, CampaignState)` signature and **drops** any records and the
   declared set: only `Campaign::run_script` consumes them (crate-private
   `take_records` + `declared` accessors). A caller that takes a staged state
   apart after `apply_operation` has silently discarded its `Operation`
   events; the transitional `Interpreter::advance(&mut World, …)` adapter of
   T185's manager edit must therefore refuse `PageEffect::Operation` (F0i-2's
   obligation, Reading 13; tested at Q-13).
6. **One page is one commit; undo, replay and the hash (point 4).** The
   batch's journal is `records` (in record order) followed by whatever the
   staged queue still holds at the tail, translated in drain order; it is
   committed by exactly one call of `HistoryWorld::commit`
   (`src/history/world.rs:793`), at the staged world's tick
   (`commit_script_batch`'s tick, `:370`). Consequences, each with its test:
   - *one commit* — the sequence delta equals the record count and every
     envelope carries the page's tick (Q-12), so a page is one transaction and
     one undo unit: a refused page changes nothing anywhere (AT26's shape,
     `tasks/T185.md` Reading 10) and an undo of a page reverts one commit;
   - *replay* — replay re-derives page results from the area's events (A2.3
     `:833–839`); the page's whole effect is one contiguous, execution-ordered
     segment at one tick, whose `Operation` envelopes a reader skips the way
     it skips them for player operations (F0f's event filter already names
     `Operation`, `tasks/T182.md` Reading 12);
   - *the hash* — `history_hash`/`campaign_hash` hash the wrapper bytes
     including the journal; ordering is deterministic (execution order), and a
     one-operation page's bytes equal the player path's (Q-5, AT5), so the two
     paths give one authority hash (`:715–717`).
7. **The widened guard (points 3 and 4).** `commit_script_batch`
   (`src/history/world.rs:333–376`) gains `records: Vec<StagedRecord>` and
   `declared: StoreSet`; `HistoryWorld::run_script` passes empty records and
   `StoreSet::EMPTY`, so the bare path is byte-identical (Q-10, Q-14). Check
   order is T185's Reading 5 order (`tasks/T185.md:141–154`), widened at
   steps 3–6 only:
   1. every `run: false` record and every finally drained payload is
      `Spawned`/`Despawned` (`NotScriptChange`); `run: true` records are
      trusted (a handler is trusted code, T182 Reading 5; `apply_checked`
      journals its drained events as-is, `apply.rs:129–131`);
   2. the `Spawned`/`Despawned` ids of **all** records plus the tail equal the
      live-id differences, each exactly once (`NotScriptChange`) — T168's
      "nothing forged" for the one commit;
   3. the world check, in `Store::ALL` order: `Quests` and `Continuations` are
      script state and free (as `World::script_only_change` treats them,
      `src/world.rs:1454–1464`); `Entities` passes when `Entities` is
      declared, else the holder live-id rule (every id live in exactly one
      world holds a continuation there — `src/world.rs:1502–1513`'s loops,
      extracted as one crate-private helper); every other store passes when
      declared or when `store_differs` is false (`NotScriptChange`). With an
      empty union this is exactly today's `World::script_only_change`
      (Q-10, Q-14);
   4. the campaign check: `Campaign::run_script` keeps its single
      `.script_only_change(` call (`src/campaign.rs:307`; pinned by
      `tests/scope_guard.rs:195–200`) and the batch admits the campaign half
      when that bool is true or `Store::CampaignVariables` is declared
      (`NotScriptChange` otherwise);
   5. `commit(staged, events, tick)` (`:375`) with the event list of Reading 6.
   How the three kinds are told apart: a **script-state** change (quest
   progress, continuation records, holder mints/removals) passes with no
   declaration; a **declared** change (any store in the page's union) passes
   and is what makes a rolling page check possible (the ADR's F0i/F8 note,
   `:2222–2224`); an **undeclared** change is refused — at the call that made
   it, `OperationRefusal::NotAllowedChange { store }` (AT5b's case,
   `:718–720`), and at the batch, which is a backstop against a direct write,
   `HistoryError::NotScriptChange` (pick A, Open question 1).
   **A direct `StagedState` write to a field an operation in the same page
   also declared (point 3):** it is admitted. The union guard is a page-level
   admission and attributes nothing to a writer: a `restage`-style write
   (`tests/campaign_quests.rs:73–78`) to `Creatures` in a page whose call
   declared `Creatures` commits, with only that call's `Operation` envelope
   and whatever the write drained; the same write in a page with no declaring
   call is refused at the batch (Q-9). The per-call step 6 keeps each handler
   honest; the batch cannot, and the contract says so rather than pretending.
8. **RNG on a refused page (point 5).** Draws happen only inside step 5's
   clone. A refused call drops the clone, draws and any stream it created: the
   staged state's RNG is byte-identical (Q-2). A refused page (AT5b's slice
   drop, or the batch refusing) drops the whole staged state: the campaign is
   byte-identical, no stream exists and the authority hash is unchanged (Q-11)
   — the same rule as `apply_checked`'s refusals (`apply.rs:47–48`) and as "a
   refused check creates no stream" (T181c). A page that commits carries the
   draws in the wrapper exactly as a player operation does, from the same
   stream in the same order (AT5 parity extends to a rolling call).
9. **Byte identity (point 6).** What must not move, and the test that proves
   it: every golden under `tests/goldens` and `crates/crpg-testkit/goldens`
   (the golden gate in the Definition of done, plus the golden tests);
   `HistoryWorld::run_script`'s signature, refusal order, events and bytes
   (`tests/script_batch.rs`, `tests/script_batch_contract.rs`, unedited);
   `tests/campaign_quests*.rs` unedited (Q-10, Q-14 keep T185's rows true);
   `HISTORY_VERSION` 4 (`src/history.rs:66`; its eleven pins untouched);
   `World`'s 16 fields and serde, `CampaignState`'s field and serde,
   `Campaign`'s serde and `campaign_hash` (AT10,
   `tests/campaign_contract.rs:175`); `apply_operation`/`apply_checked`/
   `apply_combat` behaviour for player calls (`tests/operation_*.rs`,
   `tests/campaign_ops*.rs`); `tests/scope_guard.rs` unedited (the widened
   check composes `store_differs` with the extracted holder helper and adds no
   `let World {` destructure, so its 3/4 counts hold,
   `tests/scope_guard.rs:66–91`, `:113–137`).
10. **One checked tail, one step-6 shape.** T185's rule (Reading 8,
    `tasks/T185.md:208–219`) extends: `HistoryWorld::run_script` and
    `Campaign::run_script` still end in `commit_script_batch`, now widened;
    and `apply_combat`'s steps 4–6 (`src/history/apply.rs:180–190`) split into
    one crate-private staged core (`stage_combat(pre: &World, action) ->
    (post-world, event list, outcome)`-shaped) shared by `HistoryWorld::
    apply_combat` (which commits) and `StagedState::apply_operation` (which
    records). Likewise `apply_checked`'s step-6 loop (`apply.rs:107–119`) may
    be extracted as one crate-private `first_undeclared(pre, post, pre_state,
    post_state, declared)` used by both entries. Two copies of either check is
    a defect the review must reject.
11. **No new visibility beyond two seams.** `translate_legacy` widens to
    `pub(super)` in `src/history.rs` (from that file `pub(super)` is
    crate-visible; the S2 spelling rule, `crates/crpg-sim/AGENTS.md`, "History
    module layout"), and the staged combat core is `pub(crate)` from
    `src/history/apply.rs`, as `apply_checked` and T185's
    `commit_script_batch` already are (`src/history/world.rs:333`). Nothing is
    added to `src/lib.rs` (`StagedState::apply_operation` is a method on an
    exported type; `StagedRecord` is crate-private), so the S0b scans of
    `src/lib.rs` and `src/world.rs` see no new text.
12. **Existing-test edits.** None. `tests/script_batch*.rs`,
    `tests/campaign_quests*.rs`, `tests/campaign_ops*.rs`,
    `tests/operation_*.rs`, `tests/scope_guard.rs` and every other existing
    file stay byte-identical; any failing or edited one is a stop-and-report.
    (Open question 1's pick B would edit `tests/campaign_quests*.rs`
    assertions; that is exactly its cost.)
13. **What F0i-2 and F0f will need from this interface (point 7) — listed,
    not designed.** *F0i-2 (`crpg-script`):* `PageEffect::Operation` builds
    an `Operation` from the page call and the page's subject entity and calls
    `StagedState::apply_operation`; the `&OperationRegistry` must reach the
    page slice from the host (crpg-script already has the `crpg-sim` edge,
    `crates/crpg-script/Cargo.toml:11`, so no dependency is added); the slice
    discipline of Reading 3 (clone `StagedState`, assign back or drop) is what
    AT5b's "applies neither" runs on; the transitional
    `Interpreter::advance(&mut World, …)` adapter must refuse
    `PageEffect::Operation` because `into_parts` drops records (Reading 5);
    `PAGES_CALL_OPERATIONS` flips `false` → `true` in that crate (A3.8
    `:1246–1248`), with `tests/executable_set.rs:163`'s pin; a page check that
    rolls (F8) rides this path (A1.7's note, `:2222–2224`). *F0f
    (`crpg-server`):* the page pass calls `Campaign::run_script(area, …)`
    (T185's manager edit, `tasks/T185.md:792–796`) instead of
    `HistoryWorld::run_script`, mapping `None` and `Some(Err(_))` to today's
    `HostError::Invariant`; the host threads its one registry into the bound
    pages; AT5's host half (one authority hash for page vs player `rest.take`)
    is its test; its capture caps already size `Operation` events (F0h). *F8:*
    its context method and any definition-table threading change
    `OperationContext` and **both** apply entries in one task (Reading 2).
14. **S-set baselines.** The record order of Reading 5/6 and the guard's
    three-way distinction are behavioural: Q-5, Q-6, Q-8, Q-9 and Q-12 pin
    them as code assertions in the two-keys module (no stored golden is
    added; a golden move is out of scope here).

## Shared interface
`crpg_sim` gains no new exported name; it widens one existing type's surface
and one crate-private method.

```rust
// crates/crpg-sim/src/campaign.rs
impl StagedState {
    /// A1.3 steps 1, 2 and 4–6 for one server-authority call on the staged
    /// state (ADR-0039 A1.7, F0i-1): the page pass's (or X3's) entry. Runs the
    /// registry's id/argument checks, the handler's precondition on the
    /// staged world, the run on one clone under the unit budget through
    /// [`OperationContext::with_campaign`], and the declared-change check,
    /// in `apply_checked`'s order and with its errors. Per call
    /// all-or-nothing: a refusal leaves the staged world and campaign
    /// byte-identical, records nothing and declares nothing. On success it
    /// records the call's `HistoryEvent::Operation` (a combat built-in
    /// records the `perform_action` sequence with no `Operation` envelope,
    /// AT1) and unions the call's declared `StoreSet`. The recorded events
    /// and the declared set are journaled by `Campaign::run_script`'s commit;
    /// `into_parts` drops them. `Entry::Travel` is refused
    /// `Precondition(Rule("area.no_campaign"))`.
    pub fn apply_operation(
        &mut self,
        registry: &OperationRegistry,
        operation: &Operation,
    ) -> Result<Applied, OperationRefusal>;
    // crate-private: fn take_records(&mut self) -> Vec<StagedRecord>;
    // crate-private: fn declared(&self) -> StoreSet;
}

/// One staged record (F0i-1, crate-private): a journal record produced by a
/// staged entry call (`run: true`: its `Operation` envelope and the events its
/// run drained, trusted) or flushed from the staged queue between calls
/// (`run: false`: script effects, restricted to `Spawned`/`Despawned`).
struct StagedRecord {
    event: HistoryEvent,
    run: bool,
}

// crates/crpg-sim/src/history/world.rs — the shared checked tail, widened.
impl HistoryWorld {
    /// The checked tail of a script batch (T168, T185, F0i-1), shared by
    /// `run_script` and `Campaign::run_script`. `records` are the staged
    /// entry's records in record order; `declared` is the union of the
    /// page's declared sets (empty for `HistoryWorld::run_script`). Refuses
    /// as `HistoryError::NotScriptChange`, in this order: a script-side
    /// record or drained payload that is not `Spawned`/`Despawned`; record
    /// and drained holder ids not equal to the live-id differences (each
    /// exactly once); a world change outside script state and `declared`
    /// (`Store::ALL` order; `Quests`/`Continuations` free, `Entities` free
    /// only for continuation holders unless declared); a campaign change
    /// when `campaign_script_only` is false and `CampaignVariables` is not
    /// declared. Then `commit`'s own refusals in its order. The journal is
    /// `records` then the drained tail, in that order, at the staged tick.
    pub(crate) fn commit_script_batch(
        &mut self,
        staged: World,
        records: Vec<StagedRecord>,
        declared: StoreSet,
        campaign_script_only: bool,
    ) -> Result<(), HistoryError>;
}

// crates/crpg-sim/src/history.rs — the S2 spelling; from this file
// `pub(super)` is crate-visible.
pub(super) fn translate_legacy(event: &SimEvent) -> HistoryEvent; // was private

// crates/crpg-sim/src/history/apply.rs — one staged combat core shared by
// `HistoryWorld::apply_combat` (which commits) and `StagedState::apply_operation`
// (which records); today's `apply_combat` body minus `commit` (T185's
// one-tail rule). `first_undeclared` may likewise be extracted from
// `apply_checked`'s step 6 (apply.rs:107–119) and shared.
pub(crate) fn stage_combat(
    pre: &World,
    action: &CombatAction,
) -> Result<(World, Vec<HistoryEvent>, Option<ActionOutcome>), OperationRefusal>;
```

Unchanged public surface: `StagedState::{new, world, into_parts, quests,
quest_state, set_quest_state, remove_quest, spawn_continuation,
set_continuation, despawn}` (`src/campaign.rs:415–468`) keep their signatures;
`Campaign::run_script` (`:298–313`) keeps
`Option<Result<R, HistoryError>>`; `HistoryWorld::run_script`,
`HistoryWorld::apply_operation`, `apply_checked` (crate-private),
`apply_combat`, `apply_travel`, `OperationRegistry`, `OperationContext`,
`Store`, `StoreSet`, `Operation`, `Applied`, `HandlerRefusal`,
`OperationRefusal`, `HistoryEvent`, `HistoryError` are untouched.

**Consumers (needs only; their contracts design them).** F0i-2 and F0f: the
full list is Reading 13. F8: the context method and any definition-table
threading land in both apply entries together. F0c-2d: switches the quest
methods' bodies and reclassifies the quest field; this interface's signatures
survive it (`tasks/T185.md:380–382`).

## Behaviour
- **Q-1 The staged entry runs steps 1, 2 and 4–6 and records.** For a
  registered handler id, `apply_operation` returns `Applied::Done`, records
  exactly one `HistoryEvent::Operation` whose `id`, `actor` and `target` are
  the call's and whose `call` is the canonical text `registry.check` produced
  (`src/operation/registry.rs:208–222`) — byte-equal to the text
  `HistoryWorld::apply_operation` journals for the same input — and unions the
  handler's `StoreSet` into the page's declared set. The registry's own
  refusals (bad id, unknown id, bad arguments, oversized call, target rule)
  are returned unchanged with `step()` 1 or 2 and record nothing.
- **Q-2 Per-call all-or-nothing.** A refusal at step 4 (`Precondition`), step 5
  (`Run`, sticky `Budget`) or step 6 (`NotAllowedChange { store }`, first
  offending store in `Store::ALL` order) leaves the staged world and campaign
  byte-identical, appends no record and does not grow the declared set. The
  staged state stays usable; the caller's duty is Q-3.
- **Q-3 AT5b's script half.** A page whose second operation is refused applies
  neither its first nor its second, when the caller keeps the discipline of
  Reading 3 (one `StagedState` clone per slice, assigned back only on
  completion): with op1 succeeding and op2 refused, the slice clone is dropped
  and `Campaign::run_script` commits nothing, the campaign is byte-identical.
- **Q-4 The steps mirror `apply_checked`.** For the same call on equal state,
  the staged entry and `Campaign::apply_operation` return equal `Applied`
  values or equal `OperationRefusal` values (including `Budget` after the same
  number of context calls and the same `NotAllowedChange { store }`), and the
  staged entry's precondition runs on the staged world while its run sees the
  campaign attached (`stage_campaign` works; `campaign.absent` is never
  returned).
- **Q-5 AT5 parity, byte for byte.** A page `rest.take` (one `apply_operation`
  call in `page(c, …)`) and a player `rest.take`
  (`Campaign::apply_operation`) from one state leave equal wrapper bytes,
  `history_hash`, `campaign_hash`, `last_sequence`, `version` and authority
  hash: one `[Operation]` journal each.
- **Q-6 Combat built-ins keep AT1.** A page `combat.end_turn` record stream is
  exactly the `perform_action` sequence (`ActionResolved` when there is an
  outcome, the drained events, the transition facts,
  `src/history/apply.rs:191–200`) with **no** `Operation` envelope, and equals
  what the player path journals for the same call; its declared set is
  `COMBAT_CHANGES`.
- **Q-7 Travel is refused.** `apply_operation` of `area.travel` returns
  `Precondition(HandlerRefusal::Rule("area.no_campaign"))` — equal to
  `apply_checked`'s (`src/history/apply.rs:87–91`) — and leaves the staged
  state byte-identical.
- **Q-8 The record stream is execution order.** A page that (i) stages a
  holder spawn through `StagedState`, (ii) calls op1 whose run spawns a
  holder, (iii) despawns the fixture's pre-existing holder `y`, (iv) calls op2
  whose run spawns a holder, journals, in order: `Spawned` (script),
  `Operation` (op1), `Spawned` (op1's run), `Despawned` (script),
  `Operation` (op2), `Spawned` (op2's run); one commit, one tick. (A holder
  minted and removed inside the one commit is refused by the strict matching
  of Reading 7 step 2 — the bare batch's rule, kept; see Open question 4.)
- **Q-9 The union guard tells the three kinds apart.** (a) An op declaring
  `Rng` whose run draws commits and the wrapper changes. (b) The same run's
  undeclared write (e.g. `Tick`) is refused `NotAllowedChange { store:
  Store::Tick }` at the call. (c) A direct `restage` write to a declared field
  (an op declaring `CampaignVariables`, the write setting `test.flag`)
  commits — the union attributes nothing to a writer — with only that call's
  `Operation` envelope. (d) The same direct write in a page with no declaring
  call is refused `NotScriptChange` at the batch and the campaign is
  byte-identical. (e) A direct write to `Creatures` with no declaring call is
  refused the same way.
- **Q-10 Script state passes with an empty union.** A page that only writes
  quest state, continuation records and holder spawns/despawns commits exactly
  as T185's batch rows (`tasks/T185.md:511–532`): the widened guard with no
  records and `StoreSet::EMPTY` is today's guard.
- **Q-11 RNG on a refused page.** A page whose first op draws and whose second
  is refused, with the slice clone dropped, leaves the campaign byte-identical
  (RNG included: no draw survives, no stream is created, the authority hash is
  unchanged); a refused drawing call alone leaves the staged RNG
  byte-identical (Q-2).
- **Q-12 One page is one commit.** A page with two ops and script effects
  advances `last_sequence` by exactly the number of recorded events plus the
  tail, in one commit, every envelope at the staged world's tick; the journal
  segment is contiguous from the pre-page sequence.
- **Q-13 `into_parts` drops records.** A staged state that ran
  `apply_operation` and is taken apart returns the world and campaign with the
  call's effects but no `Operation` record: only `Campaign::run_script`
  journals them. (This is why the transitional `advance(&mut World)` adapter
  must refuse `PageEffect::Operation`.)
- **Q-14 Byte identity.** `HistoryWorld::run_script`, `tests/script_batch*.rs`
  behaviour, `HISTORY_VERSION` 4, AT10 (`campaign_hash == history_hash` for
  one empty-state area) and every golden are unchanged (Reading 9's list).

## Tests
Files `tests/campaign_page_ops.rs` (implementer) and
`tests/campaign_page_ops_contract.rs` (two keys, the same rows through the
public API); U1 appended to `src/campaign/tests.rs`; G1 is the unedited
`tests/scope_guard.rs`. Each test is named for its row. Registry/handler
fixtures are `reg`, `op`, `draw`, `set_cv` (Notation) or the `rest.take`
built-in (`src/operation/builtins.rs:232`) with `Operation` built as
`tests/campaign_ops.rs:93–100`; journal assertions use `read_after(before, n)`
and the envelope payloads as in `tests/campaign_quests.rs:240–351`.

- **P1 `a_staged_call_records_the_operation_and_its_declared_set`** (Q-1).
  Input: `fixture()`; `c = Campaign::new(h)`; `r = reg(&[("test.a",
  StoreSet::EMPTY.with(Store::Quests), noop_run)])`; `page(c, |s|
  s.apply_operation(&r, &op("test.a")))`. Expected: `Some(Ok(Ok(
  Applied::Done)))` (the outer `Ok` is the batch, the inner the call); the
  journal gains one envelope whose payload is `Operation { id: "test.a",
  actor: x, target: None, call }` with `call` equal to
  `oracle_call(sig("test.a"), &op("test.a"))` (`tests/campaign_ops.rs:103–111`);
  and the registry's refusals (an unregistered id, `op` with a target against
  `TargetRule::Forbidden`) come back unchanged with `step()` 1 and 2.
- **P2 `a_refused_staged_call_changes_nothing`** (Q-2). Input: `c =
  Campaign::new(H(7, a))`; `before = snap(&c)`; `r = reg(&[("test.pre",
  StoreSet::EMPTY, noop_run)])` whose precondition is `Rule("test.no")`,
  `("test.run", …, refusing_run)`, `("test.tick", StoreSet::EMPTY,
  tick_run)` (writes `Tick`, undeclared), `("test.budget", …, budget_run)`
  (calls `context.stage` `MAX_OPERATION_UNITS + 1` times). Expected for each
  of the four: `Some(Ok(Err(_)))` with `Precondition`, `Run`, `NotAllowedChange
  { store: Store::Tick }`, `Budget` respectively (`.step()` 4, 5, 6, 5);
  `snap(&c) == before`; the journal unchanged; then the control
  `page(c, |s| s.set_quest_state(q, s1)) == Some(Ok(None))` still works.
- **P3 `a_page_whose_second_operation_is_refused_applies_neither`** (Q-3).
  Input: `fixture()`; `c = Campaign::new(h)`; `before = snap(&c)`; `r` with
  `("test.ok", StoreSet::EMPTY.with(Store::Quests), set_quest_run)` and
  `("test.no", …, refusing_run)`; closure: `let slice = s.clone(); let mut s2
  = slice; let first = s2.apply_operation(&r, &op("test.ok")); let second =
  s2.apply_operation(&r, &op("test.no")); (first.is_ok(), second.is_err())`
  **without** assigning `s2` back. Expected: `Some(Ok((true, true)))`;
  `snap(&c) == before`; `c.quest_state(q) == Ok(None)`.
- **P4 `the_staged_steps_match_apply_checked`** (Q-4). Input: `c =
  Campaign::new(H(7, a))` and a twin `twin = H(7, a)`; the same call
  (`test.a` with `changes = Quests`, a run that sets the quest and calls
  `stage_campaign`) once as `page(c, |s| s.apply_operation(&r, &op))` and once
  as `Campaign::apply_operation`/`HistoryWorld::apply_operation` on the twin.
  Expected: equal `Applied`; the same call with `test.tick` (undeclared)
  refuses equal on both sides (`NotAllowedChange { store: Store::Tick }` and
  `OperationRefusal` equality); a `Budget` run refuses `Budget` on both sides;
  `set_campaign` through the context succeeds on the staged entry (no
  `campaign.absent`).
- **P5 `a_page_rest_take_equals_a_player_rest_take`** (Q-5, AT5). Input: one
  state with a creature record for `x` (as `tests/operation_rest.rs` builds
  it); `c` and `twin` campaigns over twin areas; `page(c, |s|
  s.apply_operation(&OperationRegistry::builtins(), &op("rest.take")))` vs
  `twin_area.apply_operation(&OperationRegistry::builtins(), &op("rest.take"))`.
  Expected: equal wrapper bytes, `history_hash`, `campaign_hash`,
  `last_sequence`, `version`; each journal is exactly one `Operation` envelope
  with the same `call`.
- **P6 `a_page_combat_builtin_journals_the_perform_action_sequence`** (Q-6).
  Input: an encounter world (the `tests/operation_combat.rs` fixture) as a
  campaign and as a twin wrapper; a page call and a player call of
  `combat.end_turn` (`CombatAction::EndTurn { actor }.to_operation()`,
  `src/operation/builtins.rs:110`). Expected: `Applied::Combat(None)` on both
  sides; the journal sequences are equal and contain **no** `Operation`
  envelope; the wrapper bytes and hashes are equal.
- **P7 `a_page_cannot_travel`** (Q-7). Input: `c = Campaign::restore(
  CampaignState::new(), vec![H(7, a), H(8, b)]).unwrap()`; `before =
  snap(&c)`; `page(c, |s| s.apply_operation(&r, &op("area.travel")))`.
  Expected: `Some(Ok(Err(Precondition(Rule("area.no_campaign")))))`;
  `snap(&c) == before`.
- **P8 `the_record_stream_is_execution_order`** (Q-8). Input: `fixture()`
  (plain entity `x`, pre-existing holder `y`); `c`; `r` with `("test.spawn",
  StoreSet::EMPTY.with(Store::Entities), spawn_holder_run)`; the closure:
  `s.spawn_continuation(k(1))` (h1), `s.apply_operation(&r, &op(
  "test.spawn"))` (run spawns h2), `s.despawn(y)`, `s.apply_operation(&r,
  &op("test.spawn"))` (run spawns h3). Expected: `Some(Ok(_))`;
  `read_after(before_seq, 6)` payloads in order: `Spawned { h1 }`,
  `Operation { id: "test.spawn" }`, `Spawned { h2 }`, `Despawned { y }`,
  `Operation { id: "test.spawn" }`, `Spawned { h3 }`; one tick on all six;
  `last_sequence` delta 6. The mint-then-remove counter-case (spawn h1, then
  despawn h1 in the same page) is `Some(Err(NotScriptChange))` with
  `snap(&c) == before`.
- **P9 `the_union_guard_tells_the_three_kinds_apart`** (Q-9). Input:
  `fixture()`; `c`; `before = snap(&c)`; `r = reg(&[("test.rng",
  StoreSet::EMPTY.with(Store::Rng), draw), ("test.qv", StoreSet::EMPTY.with(
  Store::CampaignVariables), noop_run)])`. Expected: (a) `page(c, |s|
  s.apply_operation(&r, &op("test.rng")))` is `Some(Ok(Ok(Applied::Done)))`
  and `snap(&c) != before` (the draw changed the wrapper); (b) a run of
  `test.rng` that also writes `Tick` refuses `NotAllowedChange { store:
  Store::Tick }` and `snap` is unchanged at the call level; (c) `page(c, |s| {
  s.apply_operation(&r, &op("test.qv")).unwrap();
  restage(s, |_, st| st.set_variable("test.flag", DataValue::Bool(true)));
  })` commits (`Some(Ok(_))`) and `c.state().variable("test.flag") ==
  Some(&DataValue::Bool(true))`; (d) the same `restage` without any call is
  `Some(Err(HistoryError::NotScriptChange))` and `snap(&c) == before_c`;
  (e) `restage(s, |w, _| { w.creatures_mut().… })`-style direct `Creatures`
  write with no declaring call is `Some(Err(HistoryError::NotScriptChange))`.
- **P10 `script_state_passes_with_an_empty_union`** (Q-10). Input: T185's Q6
  and Q7 bodies (`tasks/T185.md:577–610`) re-run unchanged through the widened
  batch with no `apply_operation` call. Expected: the same returns, journals
  and byte identities as T185 pins them (`tests/campaign_quests.rs:240–431`
  is the existing proof and stays green; this row re-asserts the two-key
  side).
- **P11 `a_refused_page_keeps_its_rng`** (Q-11). Input: `c`; `before =
  snap(&c)`; `r = reg(&[("test.draw", StoreSet::EMPTY.with(Store::Rng),
  draw_then_refuse), ("test.no", …, refusing_run)])` where `draw_then_refuse`
  draws and then returns `Err(Rule("test.no"))`; closure per Q-3's discipline
  with `test.draw` first and `test.no` second. Expected: `Some(Ok(_))` with
  the first call refused `Run(_)` and the second `Precondition`/`Run` too,
  `snap(&c) == before`; and separately, one `test.draw` call that draws and
  then refuses leaves the staged state byte-identical (its draw is gone with
  the run's clone).
- **P12 `one_page_is_one_commit`** (Q-12). Input: P8's page. Expected: one
  `commit` — observable as one contiguous sequence run at one tick
  (`read_after` shows all six envelopes at `staged.tick()`) and
  `last_sequence` delta exactly 6; a save/load round trip of `c` is
  byte-identical (`bytes(&c)` after `serde_json` round trip through
  `Campaign::restore`).
- **P13 `into_parts_drops_the_records`** (Q-13). Input: `s = StagedState::new(
  World::new(7), CampaignState::new())`; `s.apply_operation(&r, &op(
  "test.qv"))` is `Ok(Applied::Done)`; `let (w, st) = s.into_parts()`.
  Expected: the staged world and state carry the call's effects; the
  `Operation` record is gone — `Campaign::run_script` over a state built from
  `(w, st)` journals no `Operation` envelope (and, per Reading 5, a caller
  that keeps them must not take the state apart).
- **P14 `the_bare_batches_and_the_hashes_are_unchanged`** (Q-14). Input: the
  existing suites. Expected: `tests/script_batch.rs`,
  `tests/script_batch_contract.rs`, `tests/campaign_quests.rs`,
  `tests/campaign_quests_contract.rs`, `tests/campaign_ops.rs`,
  `tests/campaign_ops_contract.rs`, `tests/operation_apply.rs` and its
  contract twin, `tests/campaign_contract.rs` (AT10 at `:175`) and every
  golden pass unedited; `HISTORY_VERSION == 4` (its eleven pins untouched).
- **U1 `the_record_and_declared_bookkeeping`** (Q-1, Q-2, unit,
  `src/campaign/tests.rs`). Input: a `StagedState` and two successful calls
  declaring `Rng` then `Quests`, one refused call between them. Expected:
  `take_records()` returns exactly the two `Operation` records (plus the runs'
  own events when a run drained any) in call order, and `declared()` is
  `StoreSet::EMPTY.with(Store::Rng).with(Store::Quests)`; the refused call
  adds no record and no declared bit.
- **G1 `at11_every_field_is_named_with_no_wildcard`** (keeper; existing,
  unedited). Input: the three source files. Expected: every assertion of
  `tests/scope_guard.rs:170–208` passes unchanged — three `let World {`
  destructures, four `let CampaignState {` destructures, one
  `.script_only_change(` in `Campaign::run_script`, one `transfer_holds` call
  in `preflight`.

## Owns
- crates/crpg-sim/src/campaign.rs (`StagedState`'s fields, `apply_operation`,
  `take_records`, `declared`; `Campaign::run_script`'s guard call site)
- crates/crpg-sim/src/campaign/tests.rs (U1)
- crates/crpg-sim/src/history/world.rs (`commit_script_batch` widened)
- crates/crpg-sim/src/history/apply.rs (`stage_combat` shared core; the
  optional `first_undeclared` extraction)
- crates/crpg-sim/src/history.rs (`translate_legacy` widened `pub(super)` —
  the one line)
- crates/crpg-sim/src/world.rs (the extracted holder live-id helper only; no
  destructure moves, `script_only_change`'s body delegates)
- crates/crpg-sim/tests/campaign_page_ops.rs
- crates/crpg-sim/tests/campaign_page_ops_contract.rs
- crates/crpg-sim/AGENTS.md
- docs/architecture/crpg-sim.md

## Errors
| Value | Text | Notes |
|---|---|---|
| `OperationRefusal::{BadOperationId, UnknownOperation, Arguments, CallTooLarge, Target}` | unchanged (`src/operation/mod.rs:178–183`) | step 1–2, returned as `registry.check` produced them |
| `OperationRefusal::Precondition(HandlerRefusal::Rule("area.no_campaign"))` | `Rule at operation: area.no_campaign` | `Entry::Travel` on the staged entry, as `apply_checked` (`src/history/apply.rs:87–91`) |
| `OperationRefusal::Precondition(_)` / `Run(_)` / `Budget` | unchanged | steps 4 and 5; `Budget` is sticky (`src/operation/context.rs:262–273`) |
| `OperationRefusal::NotAllowedChange { store }` | `NotAllowedChange at operation/6` | step 6, first offending store in `Store::ALL` order — AT5b's value (`:718–720`) |
| `HistoryError::NotScriptChange` | `NotScriptChange at history` | the widened batch guard (Reading 7); this is pick A — see Open question 1 |
| `HistoryError::{SequenceExhausted, EventLimit, ByteLimit, StringLimit}` | unchanged | `commit`'s order (`src/history/world.rs:793`) |
| everything else | unchanged | no `HistoryError`, `OperationRefusal`, `HandlerRefusal`, `ContinuationError`, `RegistryError`, `Store`, `HistoryEvent` or `SimEvent` variant is added; `OperationRefusal::Commit` is never produced by the staged entry |

## What must not change
- Every golden under `crates/crpg-sim/tests/goldens` and
  `crates/crpg-testkit/goldens`, byte for byte; every `state_hash`,
  `history_hash`, `campaign_hash`, replay, save and CLI golden test (the gate
  is in the Definition of done).
- `HistoryWorld::run_script`'s signature, refusal order, events and bytes;
  `tests/script_batch.rs` and `tests/script_batch_contract.rs`, byte for byte
  (row F0i-1 names them).
- `tests/campaign_quests.rs`, `tests/campaign_quests_contract.rs`,
  `tests/campaign_ops.rs`, `tests/campaign_ops_contract.rs`,
  `tests/campaign_travel*.rs`, `tests/operation_*.rs`, `tests/scope_guard.rs`
  and every other existing test and test-support file, byte for byte. Any
  failing or edited one is a stop-and-report.
- `HistoryWorld::{apply_operation, apply_checked, apply_combat,
  apply_travel}` behaviour for player calls; `Campaign::apply_operation`;
  `OperationRegistry` (`new`, `builtins`, `admit`, `check`'s order and
  errors); `OperationContext` (`new`, `with_campaign` stay crate-private; the
  seven public methods and `refresh_record_pools` unchanged);
  `World::script_only_change`'s judgement (the extracted helper must return
  what its loops returned), `World::store_differs`, `World::undeclared_change`,
  `World::transfer_holds`; `CampaignState::{store_differs,
  script_only_change}`.
- `World`'s 16 fields (`src/world.rs`, `tests/scope_guard.rs:175–178`),
  `WorldRepr` and serde; `CampaignState`'s field and serde; `Campaign`'s serde
  and `campaign_hash`; `HistoryEvent` and `HISTORY_VERSION` (4,
  `src/history.rs:66`) and its eleven pins; `Store`, `StoreSet` (32 bits),
  `Store::ALL` (16).
- `StagedState`'s existing method signatures and behaviour; `Campaign::run_
  script`'s `Option<Result<R, HistoryError>>` shape (Open question 1's pick B
  is the only option that would change it).
- `crpg-data`, `crpg-rules`, `crpg-core`, `crpg-contracts`,
  `rust-toolchain.toml`, every schema, `campaigns/`, `rulesets/`, and every
  crate but `crpg-sim`.
- No dependency; no `HashMap`/`HashSet`; no `f32`/`f64`; no `unsafe`; no
  `#[deprecated]`; no `#[allow(dead_code)]`; no `serde_json::to_` under
  `src/history/` (the T8 guard — the record path stores `HistoryEvent`s, it
  never encodes); no new `let World {` or `let CampaignState {` destructure;
  no new text in `src/lib.rs` or `src/world.rs` containing the S0b banned
  substrings (`ward`, `focus`, `heavy`, `might`, `guile`, `strike`, `goblin`,
  `2d6`, `1d6`, even inside `toward`/`forward`).

## Dependency edges
None. `tools/lint/deps.py` `ALLOWED` is unchanged; `crpg-sim` already depends
on `crpg-core`, `crpg-data` and `crpg-rules`.

## Definition of done
`<base>` is the batch's base commit (this draft's: `6e131be5`).
```
cargo fmt --all
cargo clippy -p crpg-sim --all-targets --locked -- -D warnings
cargo test -p crpg-sim --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo clippy -p crpg-godot --features engine --all-targets --locked -- -D warnings
git diff --exit-code <base> -- crates/crpg-sim/tests/goldens crates/crpg-testkit/goldens
python tools/lint/deps.py
python tools/lint/determinism.py
python -m unittest discover -s tools/lint -p "test_*.py"
git diff --check
```
`git diff --name-only <base>` lists only the Owns files.

Documentation (signed, same commit):
- `docs/architecture/crpg-sim.md`: a paragraph "**The staged operation entry
  (F0i-1).**" beside "Script batches (T168a)" (the entry's steps, the record
  stream and its order, the union guard and its three kinds, one page one
  commit, the `into_parts` drop) and one sentence in the S2 history file map's
  `apply.rs` row naming `stage_combat`.
- `crates/crpg-sim/AGENTS.md`: "Public API" gains the F0i-1 sentence
  (`StagedState::apply_operation`; `StagedRecord`, `take_records`, `declared`,
  `stage_combat`, `first_undeclared` and `translate_legacy` are crate-private
  or `pub(super)`); one trap: "**The page batch's records are one commit
  (F0i-1).** `StagedState::apply_operation` records `Operation` events and the
  declared set; only `Campaign::run_script` journals them and `into_parts`
  drops them, so the transitional `advance(&mut World)` adapter must refuse
  `PageEffect::Operation`. The widened guard in `commit_script_batch` is the
  one place the union is judged; a direct staged write rides a declaration it
  did not make. The bare batch keeps today's refusals: change the widened
  check, never `run_script`'s caller." — plus the T185 shared-tail trap gains
  "and the widened `records`/`declared` parameters".

## Out of scope
- Any `crpg-script`, `crpg-server`, `crpg-game`, `crpg-godot`, `crpg-data` or
  `crpg-net` change (F0i-2, F0f, F0j-2, F0c-2c; the `PAGES_CALL_OPERATIONS`
  flip and `tests/executable_set.rs` are F0i-2's).
- The page vocabulary, `PageEffect::Operation`, the interpreter's slice loop,
  `PageContext` (F0i-2); the host's page pass and registry threading (F0f).
- The rolling check and its context method, `record_view`/`roll_check` in the
  context (F3, F8); item and variable operations (F4); dialogue staging
  (T054); quest storage (F0c-2d).
- `area.travel` inside a page (Open question 3); X3 and Lua registration
  (F13, X1); replay that re-runs handlers from the journal.
- An ADR or `tasks/` edit; any golden re-baseline; any new stored golden.

## Manager edits this contract implies (not made here)
- `tasks/BACKLOG.md`: row T191a/F0i-1, one part, kind C, S-set, two keys.
- F0i-2's contract (`crpg-script`): the list of Reading 13 verbatim — the
  `&OperationRegistry` threading (the crate already has the `crpg-sim` edge),
  the per-slice `StagedState` clone discipline (AT5b's "applies neither" is
  its test), the transitional `advance(&mut World)` adapter refusing
  `PageEffect::Operation` (because `into_parts` drops records), the
  `PAGES_CALL_OPERATIONS` flip with `tests/executable_set.rs:163`'s pin, and
  a page check that rolls running on this path (A1.7's note `:2222–2224`).
- F0f's contract (`crpg-server`): the page pass calls
  `Campaign::run_script(area, …)` and maps `None`/`Some(Err(_))` to
  `HostError::Invariant` (T185's manager edit, `tasks/T185.md:792–796`); the
  host's one registry is threaded into the bound pages; AT5's host half is its
  test; its per-player event filter and capture caps already name `Operation`
  (`tasks/T182.md` Reading 12, `:1126–1129`).
- F8's contract: the context method and any definition-table parameter change
  `OperationContext`, `HistoryWorld::apply_operation`/`apply_checked` **and**
  `StagedState::apply_operation` in one task (Reading 2 and 13); its rolling
  draws name `CHECK_ROLL_STREAM` (T181c's trap).
- ADR-0039: no edit. If the architect adopts Open question 1's pick B, a dated
  note recording that F0i-1's page guard reports `NotAllowedChange` through a
  new error type is the only ADR consequence (`:712` already names it).

## Open questions for the architect
1. **What the widened batch guard returns for a staged change outside the
   union.** A1.7 `:710–712` says "A staged change outside that union is
   `NotAllowedChange`", but T185 pinned `Campaign::run_script` at
   `Option<Result<R, HistoryError>>` (`tasks/T185.md:136–140`) and
   `HistoryError` is a closed vocabulary (`crates/crpg-sim/AGENTS.md`, "History
   Error gains no variant"). *Option A (my pick, what this draft is written
   for):* the batch returns `HistoryError::NotScriptChange`, and
   `NotAllowedChange { store }` lives on the staged entry's step 6 — which is
   exactly AT5b's tested case (`:718–720`, "a page-called operation that
   stages a change outside its declared set"); F0f maps `Some(Err(_))`
   opaquely, so no consumer loses information, and no existing test moves.
   *Option B:* a new public `ScriptBatchError { NotAllowedChange { store },
   NotScriptChange, Commit(HistoryError) }` on `Campaign::run_script`,
   `commit_script_batch` returning it and `HistoryWorld::run_script` mapping
   back to `HistoryError` (its tests untouched); the cost is edits to
   `tests/campaign_quests*.rs` assertions (`Some(Err(HistoryError::
   NotScriptChange))` at `tasks/T185.md:594–610`, `:638–646`) and F0f's
   mapping. *Option C:* add `HistoryError::NotAllowedChange` — rejected: the
   crate contract's trap and the eleven pinned `HistoryError` surfaces.
2. **Combat built-ins on the staged path.** This draft includes them with AT1
   journal parity (Reading 4). *Option B:* restrict the staged entry to
   `Entry::Handler` and let F0i-2 fault on combat ids — cheaper, but no
   refusal name fits and A1.7's "the same id ... the same handler and the same
   checks" loses its force. *Option C:* include them but journal an
   `Operation` envelope for them too — rejected: AT1 and the goldens.
3. **`area.travel` inside a page.** This draft refuses it
   (`area.no_campaign`), because travel commits over two wrappers
   (`src/history/apply.rs:145–170`) and cannot be one page's one commit.
   *Option B:* a later row gives the page path a two-wrapper staging record —
   a real design, out of F0i-1's row. My pick: refuse now, name the gap in
   F0i-2's contract.
4. **Entity matching: a page cannot mint and remove the same entity in one
   commit.** This draft keeps the bare batch's rule (each `Spawned`/
   `Despawned` equals the live-id differences exactly once,
   `src/history/world.rs:348–363`), which refuses a net-zero mint/remove in
   one commit (`tests/script_batch_contract.rs:240` pins it for the bare
   batch). *Option B:* net-per-id matching on the page path only — closer to
   what two player commits allow, at the cost of two rules in one tail. My
   pick: keep one rule (F0i-2's page semantics never need it; if it does, the
   relax is local).
5. **`into_parts` silently dropping records.** My pick: documented drop plus
   the F0i-2 obligation (Reading 5, Q-13). *Option B:* `into_parts` panics on
   pending records (the `area_mut` assert precedent,
   `src/campaign.rs:264–268`) — fails closed but turns a caller bug into a
   production panic. *Option C:* `into_parts` returns the records too — breaks
   T185's pinned signature and F0c-2b's planned adapter use
   (`tasks/T185.md:163–174`).
6. **Definition tables for F8 now or later.** My pick: the staged entry takes
   only `(&OperationRegistry, &Operation)`, symmetric with
   `HistoryWorld::apply_operation` (`src/history/apply.rs:50–54`); F8 threads
   whatever it needs through both entries in its own task. *Option B:* take a
   `&Ruleset` or `&GameDefinition` now "for F8" — dead parameter under
   `-D warnings`-clean builds and a guess at F8's shape (a `fn` handler
   cannot capture one either way; the context must carry it).
7. **Whether the batch guard is reachable from correct F0i-2 code at all.** It
   is not: the interpreter's only writes are the staged methods (script state)
   and `apply_operation` (checked per call); only the `restage`/adapter seam
   can violate the union. My pick: keep the guard as A1.7 demands (defence in
   depth, Q-9d/e pin it) — but if the architect prefers, it may be documented
   as unreachable-and-tested-only, which changes no code.

## Agent log
- 2026-12-25 (UTC) · opencode-go/mimo-v2.6-pro + T191a-draft-b · Wrote the blind F0i-1 `crpg-sim` contract draft from ADR-0039 rows F0i-1/A1.2/A1.3/A1.4/A1.7/A2.3/A2.5/AT5b and the code merged at `6e131be5` (T185's `StagedState` and `Campaign::run_script`, `apply_checked`, `commit_script_batch`, the registry and context surfaces): a per-call-atomic staged entry that runs steps 1, 2 and 4–6 and records `Operation` events plus declared sets in execution order, a widened `Campaign::run_script` guard over script state ∪ the page's union with one checked tail, AT5/AT1/AT5b kept byte-for-byte, and seven open questions for the architect — the batch guard's refusal name (A1.7's `NotAllowedChange` vs T185's pinned `HistoryError`) first among them.
