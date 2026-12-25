# T190 — the interpreter and `PageContext` read and stage through `StagedState` (`crpg-script`; ADR-0039 row F0c-2b)

Status: **draft** (blind draft a, T190-draft-a). Not approved.

Base: `b3bfa162` (`git rev-parse HEAD`). T185 is not implemented at this
base; its shared interface is treated as existing, as `BRIEF.md` says. Every
claim about existing code cites file:line at this base; claims about `StagedState`
cite `tasks/T185.md`.

## Task

Move ADR-0039 row F0c-2b (`docs/adr/0039-crpg-range-and-scope.md:1805`;
A2.5 steps 1–2, `:890–897`) into `crpg-script`: the event-page interpreter
and `PageContext` read and stage through `crpg_sim::StagedState` instead of
`&mut World`. No behaviour, report, trace, hash, save or golden byte changes.
`Interpreter::advance(&mut World, ...)` stays only as a transitional adapter
over the new staged entry, because `crpg-server`'s page pass calls it until
F0f (`crates/crpg-server/src/host/pages.rs:98–100`) and `crpg-game`'s test
calls it (`crates/crpg-game/tests/interpreter_build.rs:27–31`). This crate's
own tests move onto `StagedState`, including quest setup and quest assertions,
so F0c-2d can delete `World`'s transitional quest accessors without touching
`crpg-script`. The step that deletes the adapter is named below as
**F0c-2b2**.

T185's manager edit for F0c-2b (`tasks/T185.md:784–790`) is the source of the
adapter requirement (`StagedState::new(…, CampaignState::new())` and
`into_parts`) and of the test migration; `StagedState`'s public surface is
`tasks/T185.md:294–334` and its consumer table is `tasks/T185.md:163–175`.

## Parts

| Part | Crate | Scope | Proves | Two keys |
|---|---|---|---|---|
| T190 | `crpg-script` | `Interpreter::advance_staged`; `Interpreter::advance` as a transitional adapter; `PageContext` over `&StagedState` (`world`, `quests`, `quest_state`); production staging through `StagedState`; tests moved onto `StagedState`; docs | adapter and staged entry identical (S-1); all existing reports, errors and bytes unchanged (S-2..S-7 keepers); no production or test names a `World` quest accessor (S-7) | yes: `tests/staged_state_contract.rs` |

One part, one implementer run, one crate. No other crate builds against a
changed signature, so there is no companion part (F0c-2b2a below is a
separate later `crpg-game` test-only task, not part of T190).

## Readings

Decisions this draft makes; the architect may adopt or replace them.

1. **What T190 owns.** Row F0c-2b (`docs/adr/0039-crpg-range-and-scope.md:1805`)
   and T185's manager edit for it (`tasks/T185.md:784–790`). Not owned: the
   `crpg-sim` staged type and campaign batch (F0c-2a/T185), the page bridge
   (F0i-1/F0i-2), the host's page pass and campaign adoption (F0f), the
   `crpg-godot` tests (F0c-2c), quest storage move and accessor removal
   (F0c-2d), adapter deletion (F0c-2b2).
2. **No behaviour, byte, schema or dependency change.** No `World`,
   `HistoryWorld`, `CampaignState`, `Campaign`, serde, journal, version or
   golden changes. `crpg-script` already depends on `crpg-sim`
   (`crates/crpg-script/Cargo.toml:12`), and `StagedState`, `CampaignState`
   are re-exported from `crpg_sim` (`crates/crpg-sim/src/lib.rs:41` plus
   T185's re-export line, `tasks/T185.md:276–279`, `:483–484`); no manifest
   changes (`crates/crpg-script/Cargo.toml:9–16`).
3. **One new entry, one adapter.** `Interpreter::advance_staged` takes
   `&mut StagedState` and is the real path. `Interpreter::advance` keeps its
   exact signature (`crates/crpg-script/src/interpreter.rs:765–770`), builds
   `StagedState::new(world.clone(), CampaignState::new())`, calls
   `advance_staged`, and assigns `staged.into_parts().0` back into `*world`.
   The campaign half is discarded, so no campaign state may flow through the
   adapter; that is why it must be deleted before F0c-2d moves quests into
   campaign state. A handler panic inside the adapter unwinds before the
   assignment, so the caller's world is unchanged; old `advance` would already
   have published earlier completed slices. No production handler panics and
   no test pins that unwind case; flagged in Open questions.
4. **`PageContext` wraps `&StagedState`.** It keeps `world() -> &'a World`
   and adds the two staged quest reads `quests() -> &'a [QuestProgress]` and
   `quest_state(Ulid) -> Option<Ulid>`, all delegating to `StagedState`
   (`tasks/T185.md:311–317`). The field stays private, the constructor stays
   `pub(crate)`, and `Debug, Clone, Copy` are kept
   (`crates/crpg-script/src/pages.rs:46–65`). The built-in `is_quest` moves
   from `context.world().quest_state(quest)` (`pages.rs:189`) to
   `context.quest_state(quest)`, so no page handler reads the transitional
   `World::quest_state` (`crates/crpg-sim/src/world.rs:1302`).
5. **Every staging call goes through `StagedState`.** The interpreter's
   `World` accesses today are the full list in the fact pack
   (`docs/reviews/F0c-2b-F0i-script-facts.md:287`); all map to
   `StagedState`'s surface (`tasks/T185.md:163–175`): `world()` for
   `due_continuations` (`interpreter.rs:785`), `continuations` (`:900`) and
   read-only `ScriptEvent::from_sim` (`:190–202`); `StagedState` methods for
   `despawn` (`:901`, `:916`, `:929`, `:938`, `:959`), `spawn_continuation`
   (`:1112–1116`), `set_continuation` (`:1100–1109`), `quest_state` (`:1143`),
   `set_quest_state` (`:1171`); `Clone` and whole-value assignment for the
   per-slice clone and publish (`:870`, `:875`, `:879`, `:928–930`, `:933`,
   `:939`, `:946`); `new`/`into_parts` only in the adapter and tests. Nothing
   is missing from `StagedState`; no `crpg-sim` change is requested. In
   particular no `world_mut` or `campaign_mut` is needed.
6. **Slice keep/drop and error order.** A fresh slice clones the whole
   `StagedState` (`staged.clone()`), runs `execute`, and on `Completed` or
   `Suspended` assigns the whole clone back (`*staged = slice`); on `Faulted`
   it drops the clone and returns empty held events (`interpreter.rs:863–891`).
   A resume reads `staged.world().continuations()`, despawns a stale holder
   on the outer `staged` (`StagedState::despawn`), clones the whole staged
   state for a resumed slice, despawns on completion, publishes on suspension,
   and on fault drops the slice then despawns the holder on the outer
   `staged` (`:894–969`). A wait with no `Next` edge clones, despawns on the
   clone, assigns back and completes (`:926–931`). `apply_effect` keeps its
   exact check order (`interpreter.rs:1143–1172`): read `from` from the
   staged state, missing quest rule, unknown target state, same-state no-op,
   `allows_move`, write, raise `QuestEntered`; every refusal carries the same
   `Fault::QuestMoveRefused { node, quest, from, to }`. Because a slice's
   second effect sees the first effect's staged state, `from` is unchanged in
   meaning. No error value, order or display changes.
7. **Tests move onto `StagedState`, not just the advance call.** Four
   existing `crpg-script` test files call `advance` and/or the `World` quest
   accessors (`tests/interpreter.rs`, `tests/interpreter_contract.rs`,
   `tests/campaign_pages.rs`, `tests/campaign_pages_contract.rs`; counts and
   call sites below). They move their `advance` calls to `advance_staged`,
   and their quest setup/reads to `StagedState::{set_quest_state, quests,
   quest_state}`. Reason: F0c-2d removes `World::{quests, quest_state,
   set_quest_state, remove_quest}` (`tasks/T185.md:478–481`, `:801–806`) and
   is a `crpg-sim` task, so it cannot edit `crpg-script` tests. Every expected
   value and every `assert` stays; only the receiver changes, and snapshot
   helpers get stronger by covering both staged halves. `crates/crpg-game`'s
   `tests/interpreter_build.rs:27–31` stays on the adapter because it is
   another crate and T190 is one crate; it is F0c-2b2a's job. No existing
   `crpg-script` test stays on the adapter; a new equivalence test exercises
   it.
8. **Adapter deletion is F0c-2b2, after F0f and before F0c-2d.** F0c-2b2 is a
   `crpg-script` task that deletes `Interpreter::advance(&mut World, ...)`
   and its doc, deletes the adapter equivalence test, and updates the crate
   docs (`AGENTS.md`, `docs/architecture/crpg-script.md`, `src/lib.rs` doc).
   It has one prerequisite outside its crate: **F0c-2b2a**, a one-line
   `crpg-game` test task that moves `tests/interpreter_build.rs:27–31`'s
   `run` helper from `advance(&mut world, ...)` to `advance_staged(&mut
   staged, ...)` (splitting out the world half with `into_parts`). After
   F0f, `crpg-server/src/host/pages.rs:98–100` no longer calls the adapter
   (it calls `Campaign::run_script` with `advance_staged`, per T185's F0f
   manager edit, `tasks/T185.md:791–800`). F0c-2d then deletes the
   transitional `World` and `HistoryWorld` quest accessors with no
   `crpg-script` edit.
9. **Stale docs fixed in the same docs list.** `crates/crpg-script/AGENTS.md:146`
   says "`PAGES_CALL_OPERATIONS` is `false` and nothing reads it yet", but
   `crates/crpg-game/src/compile.rs:12,114` reads it and passes it to
   `page_findings` (`crates/crpg-game/src/operations.rs:116`). The same stale
   sentence is in `docs/architecture/crpg-script.md:176–178` ("`crpg-game`'s
   compile will read it, and nothing reads it yet"). Both are corrected to
   say `crpg-game`'s compile reads it (through `page_findings`),
   `PAGES_CALL_OPERATIONS` stays `false` until F0i-2, and
   `tests/executable_set.rs:163` pins it false.
10. **Two keys.** New public surface (`advance_staged`, `PageContext::{quests,
    quest_state}`) gets a contract twin written from the Notation, Shared
    interface and Tests sections alone: `tests/staged_state.rs` (implementer)
    and `tests/staged_state_contract.rs` (two keys). Existing suites
    (`interpreter.rs`, `interpreter_contract.rs`, `campaign_pages.rs`,
    `campaign_pages_contract.rs`) are edited mechanically in place.

## Shared interface

`crpg_script` adds two inherent methods on `Interpreter`, two read methods on
`PageContext`, and one doc-only change to `PageContext`'s private field. No new
public type, re-export, variant, constant or error is added; `src/lib.rs:22–35`
keeps its re-export list.

```rust
// crates/crpg-script/src/interpreter.rs
use crpg_sim::{CampaignState, ScriptContinuation, SimEvent, StagedState, World};

impl Interpreter {
    /// Runs every slice the `events` and due continuations schedule on the
    /// staged state, in order, until the [`Limits::slices`] cap, and reports
    /// the outcome (T190 / ADR-0039 F0c-2b). Every slice clones the whole
    /// staged state and assigns it back whole on completion or suspension;
    /// a fault drops the slice. Reads and stages only through `StagedState`.
    pub fn advance_staged(
        &self,
        staged: &mut StagedState,
        events: &[ScriptEvent],
        limits: Limits,
    ) -> AdvanceReport;

    /// Transitional adapter (ADR-0039 F0c-2b): runs [`advance_staged`] on a
    /// staged clone of `world` with an empty campaign state and assigns the
    /// world half back. Deleted by F0c-2b2 after F0f; it never carries
    /// campaign state.
    pub fn advance(
        &self,
        world: &mut World,
        events: &[ScriptEvent],
        limits: Limits,
    ) -> AdvanceReport;
}

// crates/crpg-script/src/pages.rs
use crpg_sim::{QuestProgress, StagedState, World};

/// Read-only view of the running slice's staged state. Private fields;
/// only the interpreter constructs it.
#[derive(Debug, Clone, Copy)]
pub struct PageContext<'a> {
    staged: &'a StagedState,
}

impl<'a> PageContext<'a> {
    /// The staged area world, read-only.
    pub fn world(&self) -> &'a World;

    /// Every staged quest state, ascending by quest.
    pub fn quests(&self) -> &'a [QuestProgress];

    /// One quest's staged state, if set.
    pub fn quest_state(&self, quest: Ulid) -> Option<Ulid>;

    /// Constructs a context around `staged`. Crate-visible only: the
    /// interpreter is the only constructor.
    pub(crate) fn new(staged: &'a StagedState) -> Self;
}
```

## T190 — the script page pass on `StagedState` (`crpg-script`)

### Interface

`crates/crpg-script/src/pages.rs`:
- Import `QuestProgress` and `StagedState` from `crpg_sim` beside `World`
  (`pages.rs:23`). `World` stays for `PageContext::world`'s return type.
- Replace `PageContext`'s field and methods (`pages.rs:46–65`) with the
  Shared interface's shape; `world()` is `self.staged.world()`, `quests()` is
  `self.staged.quests()`, `quest_state(quest)` is
  `self.staged.quest_state(quest)`, `new(staged)` stores `{ staged }`. Keep
  the doc note that the interpreter is the sole constructor. Keep
  `#[derive(Debug, Clone, Copy)]`; `&StagedState` is `Copy` and `StagedState`
  derives `Debug` (`tasks/T185.md:300`).
- `is_quest` (`pages.rs:186–190`) calls `context.quest_state(quest)` instead
  of `context.world().quest_state(quest)`; `set_quest`, the handler types
  (`pages.rs:69–74`) and `PageVocabulary` (`:110–265`) are untouched.
- Module doc (`pages.rs:10–13`) says staged state, not staged world.

`crates/crpg-script/src/interpreter.rs`:
- Import `CampaignState` and `StagedState` beside `World` (`interpreter.rs:23`).
- `advance_staged` is today's `advance` (`:765–842`) with `staged: &mut
  StagedState` in place of `world: &mut World`: `let due =
  staged.world().due_continuations();` (`:785`), otherwise the scheduling
  loop, reports and counts are byte-for-byte today's. Call
  `self.run_fresh_slice(staged, *page_index, limits)` (`:800–801`,
  `:822–823`) with the new parameter type.
- `advance` becomes the adapter:
```rust
pub fn advance(
    &self,
    world: &mut World,
    events: &[ScriptEvent],
    limits: Limits,
) -> AdvanceReport {
    let mut staged = StagedState::new(world.clone(), CampaignState::new());
    let report = self.advance_staged(&mut staged, events, limits);
    let (next, _) = staged.into_parts();
    *world = next;
    report
}
```
  The campaign half is discarded. `advance`'s doc states it is a transitional
  adapter over `advance_staged`, keeps `&mut World` only for crpg-server until
  F0f and crpg-game's test until F0c-2b2a, uses an empty `CampaignState`, and
  is removed by F0c-2b2. No `#[deprecated]` (A2.5 `:894–895`; T185
  Reading 11).
- `run_fresh_slice` (`:863–891`): parameter `staged: &mut StagedState`;
  `let mut slice = staged.clone();` (`:870`); `execute(&mut slice, ...)`;
  `ExecutionEnd::Completed` and `Suspended` assign `*staged = slice;`
  (`:875`, `:879`); `Faulted` drops `slice` and returns empty held events
  (`:887–889`). `run_resume` (`:894–969`): `staged.world().continuations()`
  (`:900`); every outer `world.despawn(holder)` becomes
  `staged.despawn(holder)` (`:901`, `:916`, `:959`); the no-`Next` branch
  clones `staged`, despawns on the clone, assigns back (`:928–930`); the
  resumed clone branch is `let mut slice = staged.clone();` (`:933`),
  `Completed` does `slice.despawn(holder); *staged = slice;` (`:938–939`),
  `Suspended` does `*staged = slice;` (`:946`), `Faulted` despawns the holder
  on the outer `staged` (`:959`).
- `execute` (`:973–1131`): parameter `staged: &mut StagedState`;
  `PageContext::new(&*staged)` at `:1014` and `:1040`; `set_continuation`
  (`:1100–1109`) and `spawn_continuation` (`:1112–1116`) call the
  `StagedState` methods of the same names (`tasks/T185.md:323–333`). All
  budgets, node dispatch, handler calls, effect loop and `held` handling are
  textually unchanged.
- `apply_effect` (`:1135–1175`): parameter `staged: &mut StagedState`;
  `let from = staged.quest_state(quest);` (`:1143`); `staged.set_quest_state(
  quest, state);` (`:1171`); ignore the returned `Option` as today; all
  checks and returns unchanged.
- `ScriptEvent::from_sim` (`:190–202`) keeps `&World` and reads only
  `world.combatants()` and `world.creatures()`; no change. It is called by
  the host with `self.history.world()` (`crates/crpg-server/src/host/pages.rs:53–59`).
- Module docs that say `World::due_continuations` (`interpreter.rs:6–14`),
  `Limits` doc (`:35`), `AdvanceReport` doc (`:394`), `execute` doc (`:971–972`)
  and `apply_effect` doc (`:1133–1134`) name the staged state and
  `advance_staged`; the old entry is named `advance` as the adapter.

`crates/crpg-script/src/lib.rs`: module doc (`:5–15`) says the page slice
stages a `StagedState` (area world plus campaign state); no re-export changes.

Tests' shared support (`crates/crpg-script/tests/support/mod.rs`):
- Import `CampaignState`, `StagedState` from `crpg_sim` (beside `World` at
  `:20–22`).
```rust
/// A `StagedState` holding `world` and an empty campaign state.
pub fn stage(world: World) -> StagedState {
    StagedState::new(world, CampaignState::new())
}

/// Replaces a staged state through the public surface only (T185's
/// `restage`, tasks/T185.md:29–39), for tests that mutate non-quest World
/// state or campaign variables between advances.
pub fn restage(staged: &mut StagedState, change: impl FnOnce(&mut World, &mut CampaignState)) {
    let placeholder = StagedState::new(World::new(0), CampaignState::new());
    let (mut world, mut campaign) = std::mem::replace(staged, placeholder).into_parts();
    change(&mut world, &mut campaign);
    *staged = StagedState::new(world, campaign);
}
```
- Snapshot helpers in `tests/interpreter.rs:30–39` and
  `tests/interpreter_contract.rs` move to `&StagedState` and cover both
  halves: `(world JSON bytes, state_hash(world), campaign JSON bytes)`, with
  event assertions still comparing world bytes and hash. `StagedState` has no
  `campaign()` accessor (`tasks/T185.md:170–173`), so obtain the campaign
  JSON through `staged.clone().into_parts().1` (public `Clone`/`into_parts`);
  `CampaignState` is `Serialize` (`crates/crpg-sim/src/campaign.rs:27–37`).
  At F0c-2b the campaign half is empty, so world bytes and hashes are exactly
  today's; the extra campaign bytes are a stronger check and keep refusal
  assertions meaningful after F0c-2d.

Test migration, file by file (all function names and expected values stay):
- `tests/interpreter.rs` (all tests, `:232–2369`): every `World::new(seed)`
  used for an advance becomes `let mut staged = stage(World::new(seed));`
  (world-only setup such as `tick`, `spawn_continuation`, encounter fixtures
  may stay on a `World` before `stage`); every `world.set_quest_state(...)`
  becomes `staged.set_quest_state(...)`; every `interp.advance(&mut world,
  events, limits)` becomes `interp.advance_staged(&mut staged, events,
  limits)`; every `world.quests()` / `world.quest_state(q)` assertion reads
  `staged.quests()` / `staged.quest_state(q)`; non-quest world reads use
  `staged.world()` (or `into_parts().0` when the world is consumed);
  `snapshot(&world)` / `assert_unchanged(&world, ...)` take `&staged`.
  `save_and_load_mid_wait_is_identical` (`:1244–1277`) round-trips both
  halves (`into_parts`, serialize/deserialize `World` and `CampaignState`
  separately, rewrap with `StagedState::new`) and keeps the world bytes and
  `state_hash` equality assertions; `restage` ticks or mutates the world
  between advances.
- `tests/interpreter_contract.rs`: `world_with_quests` (`:64–69`) becomes
  `staged_with_quests(pairs) -> StagedState` using `StagedState::new(
  World::new(1), CampaignState::new())` and `staged.set_quest_state`;
  `advance_now` (`:72–79`) takes `staged: &mut StagedState` and calls
  `advance_staged`; every `world.quest_state(...)` assertion reads
  `staged.quest_state(...)`; `b11_save_and_load_mid_wait_is_identical`
  (`:1961–2002`) and `b11_equal_inputs_give_equal_reports_and_bytes`
  (`:2004–2019`) compare both halves' bytes/state and world `state_hash` as
  above; handler definitions (`:1348–1378`) keep reading `context.world()`
  (now the staged world) unchanged.
- `tests/campaign_pages.rs`: `run_world` (`:112–117`) stages `World::new(1)`,
  calls `advance_staged`, returns `(staged.into_parts().0, report)`; the two
  `quest_state` assertions at `:205`, `:213` read the staged state's
  `quest_state`.
- `tests/campaign_pages_contract.rs`: `run` (`:209–221`) does the same as
  `campaign_pages.rs::run_world`; quest assertions (`:261`, `:268`, `:327`,
  `:338`, `:385–386`) read `staged.quest_state`.
- `tests/audit_gaps.rs` and `tests/action_bindings.rs` never call `advance`
  or a quest accessor (grep of `advance(`, `.quest_state(`), so they stay
  unchanged. `tests/executable_set.rs` stays unchanged, including its
  `PAGES_CALL_OPERATIONS == false` pin (`:163`).
- `crates/crpg-game/tests/interpreter_build.rs:27–31` stays unchanged in
  T190 (adapter); F0c-2b2a moves it.

### Behaviour

- **S-1 Staged entry and adapter.** `advance_staged(&self, staged: &mut
  StagedState, events, limits) -> AdvanceReport` runs the same schedule,
  budgets, reports, slice keep/drop and stale handling as today's `advance`
  (`interpreter.rs:765–969`) against `staged`; it changes no campaign
  variable and preserves a non-empty `CampaignState` variable. `advance(&mut
  World, ...)` builds `StagedState::new(world.clone(), CampaignState::new())`,
  runs `advance_staged` once and assigns the world half back with
  `into_parts`; for every event/limit input its report and resulting world
  bytes and `state_hash` equal `advance_staged`'s on a twin
  `StagedState::new(world.clone(), CampaignState::new())`, and the campaign
  half stays empty. (The adapter's unwind difference is an open question,
  not pinned by a test.)
- **S-2 `PageContext` over `StagedState`.** `PageContext<'a>` holds
  `&'a StagedState`; `world()` is the staged world; `quests()` is the staged
  quest slice ascending; `quest_state(q)` is the staged quest read; `new` is
  `pub(crate)` and takes `&'a StagedState`; `Debug, Clone, Copy` are kept;
  `is_quest` reads `context.quest_state(quest)`. A check or action handler
  sees the staged state as of that node, including an earlier node's staged
  effect in the same slice (today `execute` builds the context from the
  slice's `staged`, `interpreter.rs:1013–1016`, `:1039–1042`), and a later
  action sees an earlier action's effects.
- **S-3 Staging through `StagedState`.** `execute` and `apply_effect` read
  and stage only through `StagedState`: `set_continuation`,
  `spawn_continuation`, `despawn`, `quest_state`, `set_quest_state`, and
  `world()` for read-only worlds. No production call in
  `crates/crpg-script/src/interpreter.rs` or `src/pages.rs` names
  `World::{quests, quest_state, set_quest_state, remove_quest}` except the
  transitional adapter's own `StagedState::new`/`into_parts`. No `&mut World`
  remains in a non-adapter production function (`run_fresh_slice`,
  `run_resume`, `execute`, `apply_effect` all take `&mut StagedState`).
- **S-4 Slice keep/drop.** A fresh slice runs on a clone of the whole staged
  state; `Completed` and `Suspended` publish the whole clone (area world and
  campaign state), `Faulted` drops the clone and returns empty held events. A
  resumed slice does the same; on its fault the slice clone is dropped and
  its holder is despawned on the outer staged state. A stale due holder is
  despawned on the outer staged state; a wait with no `Next` edge clones,
  despawns the holder, publishes and completes. No slice ever mutates the
  outer staged state before its publish/despawn decision, and no `&mut World`
  live-world path remains.
- **S-5 Effect checks and order.** `apply_effect` keeps the exact checks and
  order: (1) read `from` from `staged.quest_state(quest)`; (2) quest not in
  `self.quests` → `QuestMoveRefused { node, quest, from, to }`; (3) `state`
  not in the quest's states → same fault; (4) `from == Some(state)` → `Ok(None)`
  with no write and no event; (5) `!rule.allows_move(from, state)` → same
  fault; (6) `staged.set_quest_state(quest, state)` and `Ok(Some(QuestEntered
  { quest, state }))`. In a slice with several effects, a later effect reads
  the earlier staged write (`from` is the staged value), and a refusal of any
  effect drops the whole slice clone, so earlier staged changes and held
  events vanish.
- **S-6 Schedule and reads.** The due holders are read from
  `staged.world().due_continuations()` once at call start; a resume reads
  `staged.world().continuations()`; the FIFO, events-before-resumes order,
  256-slice cap, `skipped_firings`, `deferred_resumes`, stale checks, budgets
  and report fields are unchanged. `world.events()` is never read.
- **S-7 No `World` quest accessor in `crpg-script` production.** The
  production sources `crates/crpg-script/src/interpreter.rs` and
  `src/pages.rs` contain none of `world.quests(`, `world.quest_state(`,
  `world.set_quest_state(`, `world.remove_quest(`, `world().quests(`,
  `world().quest_state(`, `world().set_quest_state(`,
  `world().remove_quest(`, and `is_quest` calls `context.quest_state(`.
  The four moved `crpg-script` test files likewise contain none of the same
  eight patterns (their `StagedState` methods supply all quest setup and
  reads), so F0c-2d can delete the `World` and `HistoryWorld` accessors without
  touching this crate.

### Tests

Files `tests/staged_state.rs` (implementer) and
`tests/staged_state_contract.rs` (two keys, the same rows through the public
API). Every test is named for its row, uses the public API only, and imports
`StagedState`, `CampaignState` from `crpg_sim`.

- **S1 `advance_staged_matches_the_adapter`** (S-1). Input: the support
  fixture (`P`, `Q`, `S1`, `S2`, `P2`, `Q2`, `S3`, `quests()`, `interpreter`)
  with pages: one `set(Q, S2)` on `died(P)` (Completed), one `wait(2)` on
  `died(P)` (Suspended), and one `page_with_trigger(3, death_placement(P2), …)`
  with `set(Q2, S3)` on `died(P2)` (Faulted `QuestMoveRefused`, Q2 has only
  S4). Make two twins `left = stage(World::new(
  1))` and `right = stage(World::new(1))`, set `left.set_quest_state(Q, S1)`
  and `right.set_quest_state(Q, S1)`; `let (mut left_world, _) =
  left.into_parts();` run `interp.advance(&mut left_world, ...)` and
  `interp.advance_staged(&mut right, ...)` with `events = [died(P)]`, then
  again with `events = []` (the suspended holder resumes). Repeat from a fresh
  twin with `events = [died(P2)]`. Expected after each call:
  `adapter_report == staged_report`; adapter world's
  `serde_json::to_vec(world)` bytes and `state_hash` equal `right.world()`'s;
  `right.clone().into_parts().1 == CampaignState::new()`.
- **S2 `advance_staged_preserves_campaign_variables`** (S-1). Input:
  `state = CampaignState::new()` with `state.set_variable("test.flag",
  DataValue::Bool(true))`; `staged = StagedState::new(World::new(1),
  state.clone())`; interpreter with a page moving Q S1→S2 on `died(P)` and a
  `wait(1)` page on `died(P2)`. Expected: `advance_staged(&mut staged,
  &[died(P)], Limits::DEFAULT)` returns a report with `QuestEntered` raised
  and `staged.quest_state(Q) == Some(S2)` (works before and after F0c-2d);
  `staged.clone().into_parts().1.variable("test.flag") == Some(&DataValue::
  Bool(true))`; and on a second staged twin with `events = []` (no slice), the
  campaign state is `== state` and world bytes/`state_hash` are unchanged.
- **S3 `page_context_reads_staged_quests_and_world`** (S-2). Input: a
  trusted check `test.sees` whose handler returns `Ok(context.quest_state(
  uid(Q)) == Some(uid(S2)) && context.quests() == &[qp(Q, S2)][..] &&
  context.world().tick() == 3)` (world ticked three times before staging),
  installed via `CheckBinding` in `PageVocabulary::new`; page on `died(P)`:
  node 101 `set(Q, S2)` → `Next` node 102 `Check test.sees` → node 102 `True`
  → complete; `staged = stage(ticked_world)` with `staged.set_quest_state(Q,
  S1)`. Expected: one `SliceOutcome::Completed`, `dispatches == 2`, `raised ==
  [QuestEntered { quest: uid(Q), state: uid(S2) }]`, and `staged.quest_state(
  uid(Q)) == Some(uid(S2))`. Second input: a page `set(Q, S2)` then built-in
  `is(Q, S2)` check; expected Completed (proves `is_quest` reads the staged
  state). Also a check handler that copies `*context` and reads `world()`
  compiles and sees the same `&World`.
- **S4 `wait_spawns_and_resumes_through_the_staged_state`** (S-3, S-4). Input:
  interpreter with one page on `died(P)`: node 101 `wait(2)` → `Next` node 102
  `set(Q, S2)`. `staged = stage(World::new(1))` with `set_quest_state(Q, S1)`.
  First `advance_staged(&mut staged, &[died(P)], Limits::DEFAULT)` returns
  `Suspended { holder, remaining: 2 }`, `staged.world().continuations()
  .get(holder)` has `ScriptContinuation { graph: 1, node: 101, remaining: 2 }`.
  Then `restage(&mut staged, |world, _| crpg_sim::tick(world))` twice to make
  the holder due; `advance_staged(&mut staged, &[], Limits::DEFAULT)` resumes
  it: report one `SliceCause::Resume { holder }` with `Completed`, node 102
  applied (`quest_state(Q) == Some(S2)`, `raised == [QuestEntered { Q, S2 }]`),
  and the holder is gone from `staged.world().continuations()`. Repeat with a
  page whose wait node has no `Next` edge: resume completes and despawns the
  holder with `raised` empty. Also a stale due holder (spawned with
  `restage` at `remaining: 0`, graph not a page) is despawned and reported
  `Fault::StaleContinuation { holder }` without changing either half's other
  values.
- **S5 `effects_stage_through_the_staged_state_and_keep_error_order`**
  (S-3, S-5). Input: `staged = stage(World::new(1))`, `staged.set_quest_state(
  Q, S1)`, interpreter with one page per case on `died(P)`:
  (a) `set(uid(999), S2)` (unknown quest); (b) `set(Q, uid(999))` (unknown
  state); (c) `set(Q, S1)` (same state); (d) `set(Q, S3)` (state exists, no
  move S1→S3); (e) `set(Q, S2)` (allowed); (f) custom `test.two` effect
  handler returning `[SetQuestState { quest: Q, state: S2 }, SetQuestState
  { quest: Q, state: S3 }]`. Use fresh staged twins per case (each from S1).
  Expected: (a) `Fault::QuestMoveRefused { node, quest: uid(999), from: None,
  to: uid(S2) }`; (b) same with `from: Some(uid(S1)), to: uid(999)`; (c)
  Completed, `raised` empty, `quest_state(Q) == Some(S1)`, no fault; (d)
  `QuestMoveRefused { from: Some(uid(S1)), quest: Q, to: uid(S3) }`; (e)
  Completed, `raised == [QuestEntered { quest: Q, state: S2 }]`,
  `quest_state(Q) == Some(S2)`; (f) `QuestMoveRefused { from: Some(uid(S2)),
  quest: Q, to: uid(S3) }` (the second effect saw the first effect's staged
  value), `raised` empty and `quest_state(Q) == Some(S1)` (whole slice
  dropped). Every faulted case leaves campaign variables unchanged.
- **S6 `a_faulted_slice_drops_the_whole_staged_state`** (S-4). Input:
  `staged = StagedState::new(World::new(1), state)` with a campaign variable;
  `staged.set_quest_state(Q, S1)`; page on `died(P)` whose handler returns
  `[SetQuestState { Q, S2 }, SetQuestState { Q, S3 }]` (first allowed, second
  refused from staged S2). Expected: `SliceOutcome::Faulted(QuestMoveRefused {
  from: Some(S2), quest: Q, to: S3 })`, `raised` empty, `staged.quest_state(Q)
  == Some(S1)` (first effect dropped with the clone), world bytes/state_hash
  and campaign variable equal a pre-call snapshot of both halves. Control
  after: a single `set(Q, S2)` page completes and changes `quest_state(Q)` to
  `Some(S2)` while the campaign variable stays. Existing moved keeper
  `a_faulted_resume_ends_its_continuation` (`tests/interpreter.rs:1131`) and
  `a_faulted_resume_drops_the_events_it_committed_before_the_fault`
  (`:2305`) prove the resumed fault despawns its holder on the outer staged
  state and drops held events; `stale_continuations_are_removed_and_reported`
  (`:1177`) and `a_resumed_wait_with_no_next_edge_completes_and_ends_its_holder`
  (`:2342`) prove the other resume paths.
- **S7 `script_sources_name_no_world_quest_accessor`** (S-7). Input: the
  text of `crates/crpg-script/src/interpreter.rs` and
  `crates/crpg-script/src/pages.rs` (`include_str!("../src/...")`), and the
  four moved test files. Expected: the eight forbidden patterns
  `world.quests(`, `world.quest_state(`, `world.set_quest_state(`,
  `world.remove_quest(`, `world().quests(`, `world().quest_state(`,
  `world().set_quest_state(`, `world().remove_quest(` occur zero times in
  the two production files; `pages.rs` contains `context.quest_state(` once;
  the four moved test files contain none of the eight forbidden patterns
  (they call `staged`'s methods). This pin is what lets F0c-2d delete the
  accessors without a `crpg-script` edit.
- **S6 schedule keepers** (S-6; existing functions moved mechanically): in
  `tests/interpreter.rs`, `events_before_resumes_and_the_cap` (`:1283`),
  `faulted_and_stale_slices_count_against_the_cap` (`:1374`),
  `a_resumed_slices_events_fire_pages_in_the_same_advance` (`:2169`),
  `the_skip_count_includes_events_still_queued_at_the_cap` (`:2227`),
  `budgets_abort_exactly_at_the_limit` (`:682`),
  `a_runaway_quest_chain_stops_at_the_cap` (`:1448`); in
  `tests/interpreter_contract.rs`, the B-5/B-6 schedule and budget rows.
  Their inputs and expected reports/slices are unchanged; only the state is a
  `StagedState`.
- **S-4/S-5 keepers** (existing functions moved mechanically):
  `a_refused_move_discards_the_whole_slice` (`:637`),
  `unknown_quest_and_stale_state_effects_are_refused` (`:885`),
  `a_handlers_effects_apply_in_order` (`:2241`),
  `a_refused_move_out_of_a_state_reports_that_state` (`:2281`),
  `wait_suspends_commits_and_resumes` (`:1004`),
  `wait_zero_and_a_second_wait_keep_one_holder` (`:1068`), plus their
  `interpreter_contract.rs` B-7/B-8 twins; their assertions and expected
  faults stay.
- **All existing test functions keep their names and assertions.** Every
  `#[test]` function in `tests/interpreter.rs`, `tests/interpreter_contract.rs`,
  `tests/campaign_pages.rs`, `tests/campaign_pages_contract.rs`,
  `tests/action_bindings.rs`, `tests/audit_gaps.rs` and
  `tests/executable_set.rs` keeps its name and every expected value; only the
  receiver moves from `World` to `StagedState` (and the snapshot helper gains
  the campaign bytes). No test is deleted, skipped or relaxed.

### Owns

- `crates/crpg-script/src/interpreter.rs`
- `crates/crpg-script/src/pages.rs`
- `crates/crpg-script/src/lib.rs` (module doc only)
- `crates/crpg-script/tests/support/mod.rs`
- `crates/crpg-script/tests/interpreter.rs`
- `crates/crpg-script/tests/interpreter_contract.rs`
- `crates/crpg-script/tests/campaign_pages.rs`
- `crates/crpg-script/tests/campaign_pages_contract.rs`
- `crates/crpg-script/tests/staged_state.rs` (new)
- `crates/crpg-script/tests/staged_state_contract.rs` (new)
- `crates/crpg-script/AGENTS.md` (including `:146`'s stale line)
- `docs/architecture/crpg-script.md` (including `:176–178`'s stale line)

## Errors

| Value | Text | Notes |
|---|---|---|
| `Fault::QuestMoveRefused { node, quest, from, to }` | unchanged (`interpreter.rs:455–491`, `:512–524`) | same checks and order; `from` is read from the staged state, so a later effect in a slice sees an earlier effect's staged value; `to`, `quest`, `node` unchanged |
| `Fault::StaleContinuation { holder }` | unchanged | stale holder despawned on the outer staged state |
| `Fault::Handler { node, error }`, `Fault::Budget { .. }`, `Fault::EffectLimit { node }` | unchanged | budgets/counts unchanged |
| `HandlerError` from `PageContext` | unchanged | `EffectHandler`/`CheckHandler` signatures unchanged |
| `HistoryError::NotScriptChange` | unchanged | still produced by the host's `run_script` around the adapter until F0f; F0c-2b adds no error |
| everything else | unchanged | no new public error type, variant, `Display` or `source` |

## What must not change

- Every golden under `crates/crpg-sim/tests/goldens` and
  `crates/crpg-testkit/goldens`, byte for byte; every `state_hash`,
  `history_hash`, `campaign_hash`, replay, save and CLI golden test.
- `PageEffect` (`pages.rs:34–44`), `EffectHandler`/`CheckHandler`
  (`:69–74`), `EffectBinding`/`CheckBinding` (`:77–108`), `PageVocabulary`
  (`:110–265`), `VocabularyError` (`:138–164`), `MAX_PAGE_EFFECTS` (`:28`),
  `PAGES_CALL_OPERATIONS` stays `false` (`:30–32`), the executable-set pin
  (`tests/executable_set.rs:59–164`).
- `Interpreter::new` validation, problem codes and order (`interpreter.rs:675–761`),
  `Interpreter`'s exact empty `Debug` string
  (`crates/crpg-game/tests/interpreter_build.rs:144–147` against
  `interpreter.rs:292–302`), `AdvanceReport`, `SliceReport`, `SliceCause`,
  `SliceOutcome`, `Fault`, `BudgetLimit`, `PageProblem`, `ProblemCode`,
  `Limits`, `ScriptEvent::from_sim` and their `Display`/`source`.
- `Interpreter::advance`'s signature (`interpreter.rs:765–770`) and normal
  behaviour (transitional adapter).
- `StagedState`'s public surface (`tasks/T185.md:294–334`), `Campaign`,
  `CampaignState`, `HistoryWorld`, `World`, `WorldRepr`, serde, journal,
  `HISTORY_VERSION` (4), `Store`/`StoreSet`, `crpg-sim`'s tests, `crpg-sim`'s
  source and docs.
- `crpg-server/src/host/pages.rs`, `crpg-game`, `crpg-godot`, `crpg-testkit`,
  `crpg-data`, `crpg-rules`, `crpg-core`, `crpg-contracts`,
  `rust-toolchain.toml`, `campaigns/`, `rulesets/`: every file outside
  `Owns`.
- Every existing test function name, fixture and expected value; no test is
  weakened, skipped or deleted. `tests/action_bindings.rs`,
  `tests/audit_gaps.rs`, `tests/executable_set.rs` and
  `crates/crpg-game/tests/interpreter_build.rs` are byte-identical.
- No new dependency (`crates/crpg-script/Cargo.toml:9–16`); no
  `HashMap`/`HashSet`; no `f32`/`f64`; no `unsafe`; no `#[deprecated]`; no
  `#[allow(dead_code)]`; no `serde` in production.

## Dependency edges

None. `crpg-script` already depends on `crpg-core`, `crpg-data` and
`crpg-sim` (`crates/crpg-script/Cargo.toml:9–12`) and dev-depends on
`serde_json` (`:15–16`). `tools/lint/deps.py` `ALLOWED` is unchanged.

## Definition of done

`<base>` is the batch's base commit, at or after T185's merge (which provides
`StagedState`).
```
cargo fmt --all
cargo clippy -p crpg-script --all-targets --locked -- -D warnings
cargo test -p crpg-script --locked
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

Documentation (signed, same commit; the attribution rule is root `AGENTS.md`):
- `crates/crpg-script/AGENTS.md`:
  - Public surface (`:20–30`): `PageContext` (`world`, `quests`,
    `quest_state`); `Interpreter` (`new`, `advance`, `advance_staged`), noting
    `advance` is the transitional `&mut World` adapter deleted by F0c-2b2.
  - Invariant 4 of the interpreter (`:116–122`): one staged `StagedState` per
    slice, assigned back whole on completion or `wait`, dropped on a fault;
    its campaign half is never written by the interpreter itself (after
    F0c-2d `StagedState`'s quest methods own that half).
  - Known traps: update "Legacy `World` only" (`:131–136`) to say the page
    slice stages `StagedState`; `advance(&mut World, ...)` is a transitional
    adapter for `crpg-server` until F0f and
    `crates/crpg-game/tests/interpreter_build.rs` until F0c-2b2a, constructs
    `StagedState::new(world.clone(), CampaignState::new())` and discards the
    campaign half; it is deleted by F0c-2b2 and nothing new may use it. Add a
    trap that `crpg-script` production and tests name no `World` quest
    accessor, so F0c-2d can delete them without touching this crate.
  - Fix `:146`: "`PAGES_CALL_OPERATIONS` is `false` and nothing reads it yet"
    becomes "`PAGES_CALL_OPERATIONS` is `false`; `crpg-game`'s compile reads
    it (`crates/crpg-game/src/compile.rs:12,114`) until F0i-2 flips it in its
    own crate." Append a signed entry for T190.
- `docs/architecture/crpg-script.md`:
  - `:10` no longer says both slices run over the legacy `World`: bindings do;
    the event-page slice stages `StagedState` (area `World` plus
    `CampaignState`).
  - Event pages (`:100–104`): `advance_staged` reacts to `&[ScriptEvent]` and
    `staged.world().due_continuations()` at call start; `advance` is the
    transitional adapter. Page atomicity (`:121–128`): each slice clones the
    whole staged state; completion/`wait` publishes both halves, a fault drops
    both and despawns a resumed holder; `PageContext` reads the staged world
    and staged quests (`world`, `quests`, `quest_state`).
  - Fix `:176–178`: `crpg-game`'s compile reads `PAGES_CALL_OPERATIONS`
    (`crates/crpg-game/src/compile.rs:12,114`), fixed `false` until F0i-2.
  - Append a signed entry for T190.
- `crates/crpg-script/src/lib.rs` module doc (`:5–15`): the page slice stages
  `StagedState`, not the legacy `World` directly; no re-export line changes.

## Out of scope

- Any `crpg-sim` change (no new `StagedState` item; if one were needed it
  would be its own task), any `crpg-server`, `crpg-godot`, `crpg-game`,
  `crpg-data`, `crpg-testkit` change, any `crpg-script` dependency change.
- The page bridge (`PageEffect::Operation`, `PAGES_CALL_OPERATIONS = true`,
  operations on a page's staged state: F0i-2); the host's `Campaign` adoption
  (F0f); the `crpg-godot` tests (F0c-2c); quest storage move, accessor
  removal, legacy `quests` relocation, golden/shape-pin rewrites (F0c-2d).
- Deleting `Interpreter::advance` (F0c-2b2) and moving
  `crates/crpg-game/tests/interpreter_build.rs` (F0c-2b2a).
- Any ADR or `tasks/` edit; any code edit beyond the crate's Owns; any
  `#[deprecated]`.

## Manager edits this contract implies (not made here)

- `tasks/BACKLOG.md`: row T190, one part, kind C, two keys
  (`tests/staged_state_contract.rs`); depends on T185.
- ADR-0039 row table: add **F0c-2b2a** and **F0c-2b2** (or the manager's
  chosen names):
  - **F0c-2b2a** (`crpg-game` tests; C; after F0c-2b): move
    `crates/crpg-game/tests/interpreter_build.rs:27–31` from
    `Interpreter::advance(&mut World, ...)` to `advance_staged` on
    `StagedState::new(World::new(7), CampaignState::new())`, splitting the
    world half with `into_parts`; no assertion or production change.
  - **F0c-2b2** (`crpg-script`; C; after F0f and F0c-2b2a, before F0c-2d):
    delete `Interpreter::advance(&mut World, ...)` and its adapter test,
    update `AGENTS.md`, `docs/architecture/crpg-script.md` and `src/lib.rs`
    module doc to remove the transitional adapter; it owns no other code.
- ADR-0039 row F0c-2d (`:1818`) gains F0c-2b2 as a dependency (it may delete
  the `World`/`HistoryWorld` quest accessors without touching `crpg-script`).
- F0i-2's contract: `PageEffect::Operation` and page staging run on
  `advance_staged`'s `StagedState`; it never reintroduces `&mut World`.
- F0f's contract: the page pass callback changes from
  `bound.interpreter.advance(world, ...)` inside `HistoryWorld::run_script`
  (`crates/crpg-server/src/host/pages.rs:98–100`) to
  `bound.interpreter.advance_staged(staged, ...)` inside
  `Campaign::run_script(area, ...)` (T185's F0f edit,
  `tasks/T185.md:791–800`); after F0f no production caller remains.
- F0c-2d's contract: quest storage moves into campaign state; the
  `crpg-script` tests already set up and assert quests through
  `StagedState` and need no edit; the deferred `save_and_load_mid_wait_*`
  tests round-trip both halves as written here.

## Decisions for the user

None. The staged entry, `PageContext`'s read accessors, the test migration,
and the adapter deletion step are engine-internal `crpg-script` choices with
no effect on a player, an author, a save, a hash or a golden.

## Open questions for the architect

1. **Adapter write-back and panic.** Options: (a) clone the world at entry,
   run `advance_staged` on `StagedState::new(world.clone(),
   CampaignState::new())`, assign the world half back on normal return
   (prescribed by T185's manager edit, `tasks/T185.md:784–790`); (b) try to
   preserve today's partial publish if a trusted handler panics mid-advance
   (impossible without a borrowing or re-entrant `StagedState`, which T185
   does not offer); (c) test and document the unwind difference. Pick (a),
   and note the difference in the adapter doc; a handler panic is not a
   contract error path and no test pins it. Please confirm (a) is acceptable.
2. **`PageContext` accessor set.** Options: (a) keep `world()` and add
   `quests()` and `quest_state()` (pick: mirrors all `StagedState` reads a
   handler can need and lets `is_quest` leave `World::quest_state` before
   F0c-2d); (b) add only `quest_state()` (smaller surface; no current
   handler reads the full list); (c) expose `&StagedState` through
   `staged()` (widest surface; unnecessary). Pick (a); say if `quests()`
   should be dropped until a handler needs it.
3. **Where the `crpg-game` test move lives.** Options: (a) separate
   one-line `crpg-game` task F0c-2b2a before F0c-2b2 (pick: keeps one task =
   one crate, as root `AGENTS.md` requires); (b) make F0c-2b2 touch both
   `crpg-script` and `crpg-game` (violates the one-crate rule); (c) leave
   the `crpg-game` test on the adapter past F0c-2d (it would then drop page
   quest writes and fail). Pick (a); confirm the row name.
4. **Snapshot helpers after the move.** Options: (a) move `snapshot` /
   `assert_unchanged` to `&StagedState` and cover both halves (world JSON
   bytes + `state_hash` + campaign JSON bytes via
   `staged.clone().into_parts().1`), and round-trip both halves in the two
   `save_and_load_mid_wait` tests (pick: stronger, and keeps assertions
   meaningful after F0c-2d without editing `crpg-script` again); (b) keep
   `snapshot` on `&World` only (smaller diff, but F0c-2d cannot keep the
   refusal assertions meaningful without an edit in this crate). Pick (a);
   flag if the extra campaign bytes are beyond F0c-2b.
5. **New method name and test placement.** Method: `advance_staged` (pick)
   vs `advance_on` / `run_staged`. Test placement: new
   `tests/staged_state.rs` + `tests/staged_state_contract.rs` (pick) vs
   appending to `tests/interpreter.rs` + `tests/interpreter_contract.rs`.
6. **Source pin.** Options: (a) keep S-7's textual scan of
   `src/interpreter.rs`, `src/pages.rs` and the four moved test files (pick:
   mechanically proves no `World` quest accessor remains, which is the
   hand-off F0c-2d needs); (b) rely on behaviour tests only (a later
   regression could reintroduce a `World` accessor unnoticed until F0c-2d).
   Pick (a); say if a substring guard in a crate with no source-walk suite is
   unwelcome.
7. **`is_quest` now or at F0c-2d.** Options: (a) move `is_quest` to
   `context.quest_state` now in F0c-2b (pick; F0c-2d cannot edit
   `crpg-script`); (b) leave `context.world().quest_state` and have F0c-2d
   break or take a companion `crpg-script` part (rejected by one-crate).
   Pick (a).
8. **Docs scope.** Pick fixing both stale `PAGES_CALL_OPERATIONS` sentences
   (`crates/crpg-script/AGENTS.md:146` and
   `docs/architecture/crpg-script.md:176–178`) and adding the staged-state
   notes in the same task; confirm no `docs/architecture/crpg-script.md`
   section is owned elsewhere.

## Agent log
- 2026-12-25 (UTC) · opencode-go/deepseek-v4.1-flash + T190-draft-a · Drafted the F0c-2b `crpg-script` contract from T185's shared interface, the fact pack and the code at `b3bfa162`: `advance_staged` plus a transitional `advance` adapter, `PageContext` over `&StagedState`, tests moved onto `StagedState`, and F0c-2b2 named to delete the adapter.
