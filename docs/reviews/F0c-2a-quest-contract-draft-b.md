# F0c-2a quest move, step 1 — contract draft (blind draft B)

> **Draft only.** One of two independent blind drafts of the T185 contract for
> ADR-0039 row F0c-2a (`docs/adr/0039-crpg-range-and-scope.md:1800`). The
> architect writes the real contract after comparing both drafts. Every claim
> about current code cites `file:line` at base `e9d7748e` (checked at that
> base; the fact pack `docs/reviews/F0c-2a-quest-facts.md` was built at
> `ae372939` and every line I rely on was re-checked and agrees). Where I had
> to choose, the options and my pick are in **Open questions for the
> architect**; nothing there is settled by me.

Scope of the row (ADR-0039 `:890–893`): `Campaign` gains the campaign-level
quest API and ONE staged-state type (staged area `World` plus staged campaign
state) that a page slice uses. Storage does not move: the API reads and writes
the held area's `World` store (`world.rs:124–126`), so no behaviour, hash,
save or golden byte changes. A2.5 `:894–895` forbids `#[deprecated]`; the old
accessors are documented as transitional.

## Parts

| Part | Crate | Scope | Proves | Two keys |
|---|---|---|---|---|
| T185 | `crpg-sim` | `Campaign` quest API; `StagedState`; `Campaign::run_script` (the campaign script batch); `CampaignState::script_only_change` replacing the `area_mut` script-site destructure; `HistoryWorld::run_script_staged` | byte-identity against the old path (AT10, AT26 kept), AT11 kept | yes: `tests/campaign_quests_contract.rs` |

One part. It fits one implementer run: one new type and its ten methods, five
thin `Campaign` methods (the quest API plus the batch), one batch body that
mirrors `run_script` (`history/world.rs:302–350`) with one extra check,
doc-only edits to two files, one line of `tests/scope_guard.rs`, and two test
files. If the architect wants it split, the dependency order is T185a
(`StagedState` + quest API + `script_only_change` + unit tests) then T185b
(the batch + integration tests); I do not recommend it.

## Readings

Decisions this draft makes; each is approved or replaced with the contract.

1. **What F0c-2a owns.** The row (`docs/adr/0039-crpg-range-and-scope.md:1800`):
   the campaign-level quest API, the one staged-state type, storage unchanged,
   no behaviour or byte change. Not owned: the reader migrations
   (`crpg-script` F0c-2b, `crpg-server` F0f, `crpg-godot` F0c-2c), the storage
   move (F0c-2d, ADR `:901–905`), the page-operation bridge (F0i), `var.*` (F4).
   The batch and the A2.6 site move are in scope because T184's manager edit
   assigns both to this contract (`tasks/T184.md:1499–1502`).
2. **Storage stays in `World.quests`; the API delegates to the transitional
   accessors.** `Campaign::set_quest_state` is the promoted composition
   `Campaign::area_mut(area, |h| h.set_quest_state(..))` (`campaign.rs:221–238`
   × `history/world.rs:283–292`) and `StagedState::set_quest_state` calls
   `World::set_quest_state` (`world.rs:1394–1405`) on its own clone. Byte
   identity against the old path holds by construction, not by test luck.
3. **The campaign-level quest API names the area** (`Option<Ulid>`, exactly as
   `Campaign::area`/`area_mut`/`apply_operation`, `campaign.rs:213–215`,
   `:221–238`, `:252–272`). Which area is used: **the key the call names**, and
   the held-area count never selects a store. Zero held (unreachable: `restore`
   refuses `NoArea`, `campaign.rs:180–183`, and no call removes an area,
   `campaign.rs:129–131`) behaves as "the named key is not held". One held: its
   key must be named (`None` for the legacy unbound area). Several held: the
   named one, deterministically; there is no search and no tie-break. An
   unheld key refuses before anything runs (Errors table). The alternatives
   (a no-area "exactly one held area" policy; a search-all-areas read) are
   open question 1 — the search-all read is rejected outright because
   it would answer with another area's store than today's driven-area read
   (`host.rs:1254–1255`), which is a behaviour change.
4. **One staged-state type, owning its clones.** `StagedState { world, campaign:
   Option<CampaignState> }` in `campaign.rs`. The batch's `StagedState` owns one
   clone of the area `World` and one of the campaign state (the T184c AT26
   pattern, `history/apply.rs:95`); a page slice (F0c-2b) clones the whole
   `StagedState` per slice and assigns it back whole or drops it. Nobody but
   the batch commits. `campaign: Option<..>` mirrors
   `OperationContext::with_campaign`'s `Option` (`operation/context.rs:157–166`)
   and is `None` only on the bare wrapper's batch (Reading 10).
5. **The campaign script batch is `Campaign::run_script(area, script)`.** It
   replaces the script reachability of `Campaign::area_mut` (whose doc already
   says "F0c-2a replaces this line", `campaign.rs:226–228`). It stages both
   halves, runs the closure, then runs `run_script`'s four checks in today's
   order (`history/world.rs:314–348`) plus the campaign staged comparison,
   commits the wrapper once, and publishes the staged campaign state only
   after `commit` returned `Ok` (the `apply_checked` rule,
   `history/apply.rs:134–136`). Any refusal drops both clones.
6. **The staged comparison is `CampaignState::script_only_change`.** It
   destructures `CampaignState` naming every field with no wildcard (Reading
   18, `tasks/T184.md:242–272`), classifying each field as script state or
   not: `variables` is not script state and is compared; quest progress joins
   as free script state when F0c-2d moves it into `CampaignState` (until then
   it is `World.quests`, free in `World::script_only_change`,
   `world.rs:1453–1503` at `:1473`). It mirrors `World::script_only_change`'s
   shape: one destructure of `self`, comparison against `staged.<field>`.
7. **AT11 is kept, and one pin moves with the site.** A new `CampaignState`
   field fails to build (E0027) at every destructure — `is_empty`
   (`campaign.rs:47`), `store_differs` (`campaign.rs:74`), `script_only_change`
   (new) and `travel` (`campaign.rs:286`) — until its author classifies it.
   `tests/scope_guard.rs:186` names the four sites and must be edited: the
   list `["is_empty", "store_differs", "area_mut", "travel"]` becomes
   `["is_empty", "store_differs", "script_only_change", "travel"]`. The
   occurrence count `== 4` (`scope_guard.rs:116–119`) is unchanged (one site
   leaves `area_mut`, one joins the comparison), as are the field pins
   (`World` 16 fields, first `entities` last `quests`, `scope_guard.rs:175–178`;
   `CampaignState == ["variables"]`, `:180–181`) and the `preflight` pin
   (`:195–200`). This does not weaken the guard: the same four wildcard-free
   classification sites remain, and a new field still fails the build at each
   and fails `state_fields == ["variables"]` until the guard grows with it
   (Reading 18: "the guard grows with them").
8. **F0c-2d can move the storage without changing a caller.** The load-bearing
   signatures are on `StagedState`: `quest_state(&self, quest: Ulid) ->
   Option<Ulid>` and `set_quest_state(&mut self, quest: Ulid, state: Ulid) ->
   Option<Ulid>` survive the move unchanged — today they read and write the
   staged world's `quests` (`world.rs:1297–1307`, `:1394–1405`); after F0c-2d
   they read and write the staged campaign state, and the two bodies move
   inside `crpg-sim` with no `crpg-script` edit. The `Campaign` quest methods
   also survive literally (the `area` parameter becomes advisory and ignored
   once quests are campaign-scope). What does **not** survive is
   `world().quests()` — `World`'s accessors go at F0c-2d (ADR `:903–905`) —
   which is exactly why F0c-2b must read through the type (open question 1).
   The signatures that survive F0c-2d unchanged (callers untouched):

   ```rust
   // crpg-sim (unchanged text), crpg-script and crpg-server callers untouched:
   impl StagedState {
       pub fn quest_state(&self, quest: Ulid) -> Option<Ulid>;
       pub fn set_quest_state(&mut self, quest: Ulid, state: Ulid) -> Option<Ulid>;
       pub fn remove_quest(&mut self, quest: Ulid) -> Option<Ulid>;
       pub fn quests(&self) -> &[QuestProgress];
   }
   impl Campaign {
       pub fn quest_state(&self, area: Option<Ulid>, quest: Ulid) -> Option<Ulid>;
       pub fn set_quest_state(&mut self, area: Option<Ulid>, quest: Ulid, state: Ulid)
           -> Option<Result<Option<Ulid>, HistoryError>>;
       pub fn remove_quest(&mut self, area: Option<Ulid>, quest: Ulid)
           -> Option<Result<Option<Ulid>, HistoryError>>;
       pub fn run_script<R>(&mut self, area: Option<Ulid>,
           script: impl FnOnce(&mut StagedState) -> R) -> Option<Result<R, HistoryError>>;
   }
   ```

   After F0c-2d only the bodies change: `StagedState`'s quest methods read and
   write its staged `CampaignState`, `Campaign`'s read and write `state.quests`
   (the `area` argument becoming advisory), and the batch's comparison frees
   the quest field. `world().quests()` is the one call shape that does not
   survive, so no new caller is written against it.
9. **What is journaled.** A quest change journals **nothing**: the write goes
   through `commit_script` → `commit(world, Vec::new(), tick)`
   (`history/world.rs:353–356`, `:767–843`) — zero events, and the wrapper
   version rule (`history/world.rs:823–839`) never fires for it. Pinned today
   by `tests/continuation.rs:836,846`, `tests/continuation_contract.rs:869–925`
   and `tests/script_batch_contract.rs:158–176`; F0c-2a adds no
   `HistoryEvent` variant, no version change and no journal rule. The batch
   journals only the drained `Spawned`/`Despawned` of holders, in drain order,
   at the staged world's tick (`history/world.rs:314–348`).
10. **`HistoryWorld::run_script` keeps its signature and its behaviour** and
    delegates to a new crate-private `run_script_staged(None, |staged| script
    (&mut staged.world_mut()))`. One implementation of the four checks; the
    bare wrapper attaches no campaign (today's C-4 rule,
    `tasks/T184.md:895–898`); no existing caller or test changes.
11. **What the next consumers need from the type** (listed, not designed):
    - `crpg-script/src/pages.rs` (F0c-2b): `is_quest` reads `quest_state`
      (`pages.rs:189` today reads `context.world().quest_state`); `PageContext`
      (`pages.rs:49–65`) must keep `world() -> &'a World`, so the type gives
      `world(&self) -> &World` and `quest_state`. The borrow stays shared:
      the interpreter holds `&mut StagedState` and reborrows `&` for the
      handler, as `PageContext::new(&*staged)` does today
      (`interpreter.rs:1014`, `:1040`).
    - `crpg-script/src/interpreter.rs` (F0c-2b): `Clone` and whole-struct
      assign-back (per-slice clone at `:870`, `:933`, assign at `:875`, `:879`,
      `:939`, `:946`), `set_quest_state`/`quest_state` (`:1143`, `:1171`),
      `set_continuation`/`spawn_continuation` (`:1100–1116`), `despawn`
      (holder cleanup at `:901`, `:916`, `:928–930`, `:959`), and read access
      to `due_continuations`, `continuations`, `ids`, `contains` through
      `world()`. `advance` takes `&mut StagedState` instead of `&mut World`
      (its own task's decision).
    - `crpg-server/src/host/pages.rs` (F0f): `Campaign::run_script(area, ..)`
      where `self.history.run_script(..)` is called (`host/pages.rs:100`),
      `Campaign::quest_state(area, quest)` for `Host::quest_state`
      (`host.rs:1254–1255`), `Campaign::quests(area)` for the count at
      `host.rs:1261`, and the due-holder read via `Campaign::area` (already
      public). `HostError::Invariant` mapping (`host/pages.rs:115`) is
      unchanged.
12. **No raw public write path on the staged halves.** `world_mut`,
    `campaign_mut`, `into_parts` and `context` are `pub(crate)`; the public
    mutator surface is exactly script state (quests, continuation records,
    holder spawn/despawn). `context` is built on `OperationContext::with_campaign`
    (T184 manager edit) but stays crate-private: the F0i operation seam is
    open question 11, and I show there why F0i cannot be `crpg-script` alone.

## Shared interface

```rust
// crates/crpg-sim/src/campaign.rs  (T185)
/// One page slice's staged state (ADR-0039 A2.5): a staged clone of the
/// driven area's `World` and of the campaign state. The batch builds it,
/// a page slice clones it, and only the batch commits; a refusal drops it.
/// Quest access is the surface that survives F0c-2d's storage move.
#[derive(Debug, Clone, PartialEq)]
pub struct StagedState {
    /// The staged area world. Private; reads through `world`, script writes
    /// through the quest/continuation methods.
    world: World,
    /// The staged campaign state; `None` when no campaign is staged (the
    /// bare wrapper's batch).
    campaign: Option<CampaignState>,
}

impl StagedState {
    /// Builds a staged state owning both clones. The batch constructs one
    /// per call; a page slice clones it and assigns it back whole.
    pub fn new(world: World, campaign: Option<CampaignState>) -> Self;

    /// The staged area world, read-only (`PageContext::world`).
    pub fn world(&self) -> &World;

    /// The staged campaign state, read-only; `None` when none is staged.
    pub fn campaign(&self) -> Option<&CampaignState>;

    /// One quest's staged state. Today this reads the staged world's store;
    /// F0c-2d reroutes it to the staged campaign state without a caller change.
    pub fn quest_state(&self, quest: Ulid) -> Option<Ulid>;

    /// Every staged quest state, strictly ascending by quest.
    pub fn quests(&self) -> &[QuestProgress];

    /// Stages `quest` at `state`; returns the state it replaced (`None`:
    /// first entry). Journals nothing by itself; the batch judges the change.
    pub fn set_quest_state(&mut self, quest: Ulid, state: Ulid) -> Option<Ulid>;

    /// Stages `quest`'s removal; returns its state (`None`: no entry).
    pub fn remove_quest(&mut self, quest: Ulid) -> Option<Ulid>;

    /// Stages a holder for `record` (one `Spawned`, as `World::spawn_continuation`,
    /// `world.rs:1324–1328`); returns the holder.
    pub fn spawn_continuation(&mut self, record: ScriptContinuation) -> EntityId;

    /// Stages a holder's new record; a non-holder is
    /// `ContinuationError::NotContinuation` (as `World::set_continuation`,
    /// `world.rs:1332–1341`).
    pub fn set_continuation(
        &mut self,
        holder: EntityId,
        record: ScriptContinuation,
    ) -> Result<ScriptContinuation, ContinuationError>;

    /// Stages a despawn (one `Despawned`, as `World::despawn`); the batch
    /// refuses any but a continuation holder's (`World::script_only_change`,
    /// `world.rs:1448–1457`).
    pub fn despawn(&mut self, entity: EntityId) -> bool;
}

impl Campaign {
    /// The held area's quest states, strictly ascending by quest; `None` when
    /// the campaign does not hold `area` (transitional: `World.quests`,
    /// `world.rs:1297–1299`, until F0c-2d).
    pub fn quests(&self, area: Option<Ulid>) -> Option<&[QuestProgress]>;

    /// One quest's state in the held area's store; `None` when `area` is not
    /// held or the quest has no entry there (use `Campaign::area` to tell).
    pub fn quest_state(&self, area: Option<Ulid>, quest: Ulid) -> Option<Ulid>;

    /// Sets `quest` to `state` in the held area's store (T052 semantics,
    /// `world.rs:1394–1405`) and commits zero events
    /// (`history/world.rs:283–292`). `None` without running when `area` is
    /// not held (as `Campaign::area_mut`, `campaign.rs:221–238`); inside,
    /// `Ok(previous)`.
    pub fn set_quest_state(
        &mut self,
        area: Option<Ulid>,
        quest: Ulid,
        state: Ulid,
    ) -> Option<Result<Option<Ulid>, HistoryError>>;

    /// Removes `quest` from the held area's store (`world.rs:1408–1414`),
    /// commits zero events; the refusal shape as `set_quest_state`.
    pub fn remove_quest(
        &mut self,
        area: Option<Ulid>,
        quest: Ulid,
    ) -> Option<Result<Option<Ulid>, HistoryError>>;

    /// The campaign script batch (ADR-0039 A2.5). Runs `script` on one staged
    /// state — a staged clone of `area`'s world and of the campaign state —
    /// and commits once when it changed script state only: quest progress,
    /// continuation records, the spawn or despawn of holders (journaled as
    /// their drained `Spawned`/`Despawned`), and no other `World` field and
    /// no campaign field that is not script state. Anything else is
    /// `HistoryError::NotScriptChange` and commits nothing; a commit refusal
    /// commits nothing. `None` without running when `area` is not held. The
    /// staged campaign state is published into the campaign only after the
    /// area's commit succeeded (AT26).
    pub fn run_script<R>(
        &mut self,
        area: Option<Ulid>,
        script: impl FnOnce(&mut StagedState) -> R,
    ) -> Option<Result<R, HistoryError>>;
}

impl CampaignState {
    /// Whether `staged` differs from `self` in script state only (A2.6): the
    /// campaign-side twin of `World::script_only_change`. Destructures
    /// `CampaignState` naming every field with its classification.
    pub(crate) fn script_only_change(&self, staged: &CampaignState) -> bool;
}

// crates/crpg-sim/src/history/world.rs  (T185)
impl HistoryWorld {
    /// `run_script` over a staged state (T185): stages one clone of the owned
    /// world and (when `campaign` is `Some`) of the live campaign state,
    /// runs `script`, and then runs `run_script`'s checks in their pinned
    /// order (`history/world.rs:314–348`) plus
    /// `CampaignState::script_only_change`. Commits once and publishes the
    /// staged campaign state only after `commit` returned `Ok` (AT26, the
    /// `apply_checked` rule at `history/apply.rs:134–136`).
    pub(crate) fn run_script_staged<R>(
        &mut self,
        campaign: Option<&mut CampaignState>,
        script: impl FnOnce(&mut StagedState) -> R,
    ) -> Result<R, HistoryError>;

    // `run_script` keeps its signature
    // (`pub fn run_script<R>(&mut self, script: impl FnOnce(&mut World) -> R)
    //   -> Result<R, HistoryError>`, `history/world.rs:308–311`) and becomes
    // `self.run_script_staged(None, |staged| script(&mut staged.world_mut()))`.
}

// crate-private, `src/campaign.rs`:
//   impl StagedState {
//       pub(crate) fn world_mut(&mut self) -> &mut World;                 // the bare delegation
//       pub(crate) fn campaign_mut(&mut self) -> Option<&mut CampaignState>;
//       pub(crate) fn into_parts(self) -> (World, Option<CampaignState>); // the batch's commit
//       pub(crate) fn context(&mut self, actor: EntityId, target: Option<EntityId>)
//           -> OperationContext<'_>;   // OperationContext::with_campaign over both halves
//   }
```

`src/lib.rs` re-exports `StagedState` with the campaign surface (join
`pub use campaign::{…}`). Nothing else public is added, removed or re-typed.

### Interface

What changes where (all in `crpg-sim`):

- `src/campaign.rs` — `StagedState` and its ten public methods (above);
  `Campaign::{quests, quest_state, set_quest_state, remove_quest, run_script}`;
  `CampaignState::script_only_change`; the crate-private methods. Borrow
  structure: `Campaign::run_script` borrows `self.areas` (the named wrapper,
  `&mut HistoryWorld`) and `&mut self.state` as disjoint fields — the existing
  `apply_operation` pattern at `campaign.rs:259–271` — and hands both to
  `run_script_staged`, which owns the two clones inside `StagedState` for the
  closure's duration. The live wrapper and live state are never borrowed by
  the closure. The batch's publish (`*self.state = staged`) happens inside
  `run_script_staged` after `commit`, mirroring `history/apply.rs:134–136`.
  `Campaign::set_quest_state`/`remove_quest` delegate to the wrapper's
  transitional accessors (`history/world.rs:283–300`), which stage their own
  clone and `commit_script` (zero events).
- `src/campaign.rs`, the A2.6 script site — delete the destructure and comment
  at `campaign.rs:226–229` from `area_mut` (its doc line "F0c-2a replaces this
  line" is replaced by "the script site is `Campaign::run_script`'s staged
  comparison, `CampaignState::script_only_change`"). The new comparison
  destructures `self` once, names every field, and compares each non-script
  field with `staged.<field>` — the exact shape of `World::script_only_change`
  (`world.rs:1453–1503`).
- `src/history/world.rs` — `run_script_staged` beside `run_script`
  (`:302–350`); `run_script` becomes the two-line delegation (Reading 10).
  The four checks keep their order and their refusal (`NotScriptChange`):
  drained payload kinds (`:317–323`), holder-id equality (`:324–339`),
  `World::script_only_change` (`:340–342`), then the new
  `CampaignState::script_only_change`, then `commit` (`:343–348`). Doc-only
  "transitional (ADR-0039 A2.5)" notes on `set_quest_state`/`remove_quest`
  (`:282–300`).
- `src/world.rs` — doc-only "transitional (ADR-0039 A2.5)" notes on
  `quests`, `quest_state`, `set_quest_state`, `remove_quest`
  (`:1296–1299`, `:1301–1307`, `:1392–1405`, `:1407–1414`): "quest progress
  moves to campaign state at F0c-2d; new code reads and writes through
  `Campaign` and `StagedState`". **Trap:** `src/world.rs` and `src/lib.rs` are
  read by the S0b scans (`tests/combat.rs:1539–1579`, `tests/combat_multi.rs:1279`),
  so no new word there may contain `ward`, `focus`, `heavy`, `might`, `guile`,
  `strike`, `goblin`, `2d6` or `1d6`, not even inside `toward` or `forward`
  (AGENTS.md, T184 Reading 22).
- `src/lib.rs` — the `StagedState` re-export.
- `tests/scope_guard.rs` — one line: `:186`'s list
  `["is_empty", "store_differs", "area_mut", "travel"]` becomes
  `["is_empty", "store_differs", "script_only_change", "travel"]` (Reading 7).
  No other line of the guard changes.
- Docs (signed): `docs/architecture/crpg-sim.md` gains a section "Quest state
  and the staged state (T185)" (what `StagedState` owns, the batch's commit
  and publish rule, the transitional accessors) and a row for `src/campaign.rs`
  additions in the operations file table; `crates/crpg-sim/AGENTS.md` appends
  the T185 surface to "Public API" and one known trap: "A2.6's script site is
  `CampaignState::script_only_change`; the batch publishes campaign state only
  after `commit`; the `World` quest accessors are transitional".

Nothing in `crpg-sim` outside these files moves, and no other crate is touched.

### Behaviour

- **B-1 Ownership.** The batch's `StagedState` owns one clone of the area
  world and one of the campaign state; the closure holds `&mut StagedState`
  and nothing else. A page slice clones the `StagedState`, executes on its own
  copies and assigns the whole value back on completion or `wait`, dropping it
  on a fault (F0c-2b keeps today's slice points: `interpreter.rs:863–969`).
- **B-2 Quest reads while staging.** `StagedState::quest_state` answers from
  the staged store, so a later slice in the same batch sees an earlier slice's
  staged quest change after assign-back — exactly today's `*world = staged`
  semantics (`interpreter.rs:875`, `:939`), byte for byte.
- **B-3 The quest API.** Reads and writes use the named area's `World.quests`
  (`world.rs:124–126`), through the transitional accessors; `World`'s wire
  form, `history_hash` (`history.rs:127–139`) and `campaign_hash`
  (`campaign.rs:368–392`) see exactly the bytes the old path produced.
  Unheld key: the `None` of the `Option`, before any store access (a write
  runs nothing and changes nothing). Order of refusals for a write: (1) the
  key is not held, (2) the zero-event commit's `HistoryError` (defensive: a
  quest-only commit adds no event, no string and no journal byte, so
  `commit`'s stages at `history/world.rs:773–822` cannot fire for it today).
- **B-4 The batch, in order.** (1) unheld `area` → `None`, the closure never
  runs; (2) the closure runs on the staged state; (3) drained payloads must
  all be `Spawned`/`Despawned`; (4) their ids must equal the live-id
  differences; (5) `World::script_only_change`; (6)
  `CampaignState::script_only_change`; (7) `commit` once. Any refusal at 3–7
  is `HistoryError` and drops both clones. Steps 3–6 share
  `NotScriptChange` (no new variant), so their relative order is
  unobservable in the value but is pinned as listed to keep a future distinct
  code from silently reordering (open question 9). A holder spawned and
  despawned inside one batch stays refused (the ids are in neither
  difference) — the T168 trap, unchanged.
- **B-5 The staged comparison.** Today no campaign field is script state, so
  the comparison is "every field equal": a closure that stages a variable is
  refused `NotScriptChange` and publishes nothing. When F0c-2d moves quest
  progress into `CampaignState`, its field joins the destructure as free
  script state; a field added to `CampaignState` fails to build at the
  destructure (E0027) until its author classifies it (AT11, Reading 7).
- **B-6 Absence (AT10).** A batch or API call that touches no quest changes
  no byte: wrapper JSON (the `quests` field is skipped when empty,
  `world.rs:124–126`), `history_hash`, `campaign_hash`, saves and goldens are
  identical to the old path, and `campaign_hash` still equals the one area's
  `history_hash` with an empty campaign state (existing pin
  `tests/campaign_contract.rs:175–212`, unchanged).
- **B-7 Journal and version.** Quest changes journal nothing and never bump
  the wrapper version (`history/world.rs:823–839`); the batch journals only
  drained holder `Spawned`/`Despawned` in drain order at the staged world's
  tick. No `HistoryEvent` variant, no `HISTORY_VERSION` change (4,
  `history.rs:66`).
- **B-8 All-or-nothing (AT26 kept).** Every refusal leaves the wrapper, its
  journal, its version, the campaign state and both hashes equal to their
  pre-call values; the staged campaign state is published only after the
  area's commit returned `Ok`.
- **B-9 The bare wrapper.** `HistoryWorld::run_script` behaves exactly as
  today (delegation with `campaign: None`); a run that reaches campaign state
  is impossible there. `HistoryWorld::set_quest_state`/`remove_quest` and the
  `World` accessors stay public and byte-identical, documented transitional
  (no `#[deprecated]`: ADR `:894–895`).
- **B-10 Where the type does not go.** No dialogue mutator is staged
  (`World::script_only_change` compares `dialogues`, so the batch refuses
  dialogue changes today — the T052 trap, unchanged); `open_dialogue`/
  `set_dialogue_node`/`close_dialogue` stay on `World`/`HistoryWorld` until
  T054 widens the check (open question 10).

### Tests

Files `tests/campaign_quests.rs` (implementer) and
`tests/campaign_quests_contract.rs` (two keys, public API only), unit tests in
`src/campaign/tests.rs`. Fixtures follow `tests/campaign_ops.rs:16–30,141`:
`u(n) = Ulid::from_u128(n)`, `h(seed, area) = HistoryWorld::new_in_area(seed,
area)` (`history/world.rs:45`), `c = Campaign::new(h(7, a))`, `x` spawned
through `c.area_mut(Some(a), |h| h.spawn(EntityMeta {}))`, `bytes(h) =
serde_json::to_vec(h)`, `snap` = `(bytes(wrapper), history_hash(wrapper),
campaign_hash(&c), version(), read_after page)`.

- **Q1 `the_campaign_quest_api_matches_the_transitional_accessors`** (B-3,
  byte-identity). `c = Campaign::new(h(7, a))`; `c.set_quest_state(Some(a),
  u(800), u(801))` is `Some(Ok(None))`; `c.quest_state(Some(a), u(800)) ==
  Some(u(801))`; `c.quests(Some(a)) == [QuestProgress { quest: u(800), state:
  u(801) }]`; `c.remove_quest(Some(a), u(800))` is `Some(Ok(Some(u(801))))`;
  `c.quests(Some(a))` is empty. A twin wrapper run through
  `HistoryWorld::set_quest_state`/`remove_quest` (`history/world.rs:283–300`)
  gives byte-equal wrapper JSON, equal `history_hash`, equal
  `campaign_hash(&c)` (empty state, one area) and `version() == 1` with an
  empty journal both ways.
- **Q2 `the_area_key_selects_the_store_and_an_unheld_key_refuses`** (B-3,
  Reading 3). `c` holding `a` and `b` (`insert_area(h(8, b))`); after
  `set_quest_state(Some(a), u(800), u(801))`: `quest_state(Some(a), u(800)) ==
  Some(u(801))` and `quest_state(Some(b), u(800)) == None`. `set_quest_state
  (Some(b), u(9), u(10))`, `set_quest_state(None, u(9), u(10))` and
  `remove_quest(None, u(800))` are each `None`, and after each the whole
  `snap` is unchanged (nothing ran). The zero-held case is unreachable
  (`restore` refuses `NoArea`, `campaign.rs:180–183`) and is specified to
  refuse the same way.
- **Q3 `the_staged_batch_equals_the_bare_batch`** (B-4, byte-identity). `c` and
  a twin `bare = h(7, a)`; one closure body run both as `c.run_script(Some(a),
  |staged| …)` and `bare.run_script(|world| …)` — `set_quest_state(u(800),
  u(801))` then `spawn_continuation(record)` where `record` is a pinned
  `ScriptContinuation { graph: u(300), node: u(301), remaining: 1 }`. Both are
  `Ok`; wrapper bytes, `history_hash` and journal (exactly one `Spawned`, same
  seq and tick) are equal; `campaign_hash(&c) == history_hash(&bare)`.
- **Q4 `a_quest_only_batch_journals_nothing_and_keeps_version_one`** (B-7).
  Closure stages one quest change only: `Some(Ok(()))`; `version() == 1`; the
  `read_after` page is empty; `campaign_hash` moves only through the world
  bytes (the twin of `tests/script_batch_contract.rs:158–176`).
- **Q5 `a_no_op_batch_is_byte_identical`** (B-6). Closure `|_| ()`: `snap`
  equal before and after (twin of `tests/script_batch.rs:246–254`).
- **Q6 `a_refused_batch_is_all_or_nothing`** (B-8). Closure `staged.
  set_quest_state(u(800), u(801)); staged.despawn(x)` where `x` is the plain
  spawned entity (not a holder): `Some(Err(HistoryError::NotScriptChange))`
  (refused at the `World::script_only_change` stage, `world.rs:1448–1457`,
  because `x` is live in one world only and holds no continuation), and the
  whole `snap` is unchanged — neither the quest nor the despawn is published.
  A twin closure that only despawns `x` refuses the same way.
- **Q7 `the_staged_type_holds_the_old_bytes`** (B-1, B-2). `StagedState::new
  (h(7, a).world().clone(), Some(CampaignState::new()))`, then
  `set_quest_state(u(800), u(801))`: `staged.quest_state(u(800)) == Some(u(801))`,
  `staged.quests()` matches, and `serde_json::to_vec(staged.world())` equals
  `serde_json::to_vec` of a twin `World` mutated with `World::set_quest_state`.
- **Q8 `the_holder_surface_matches_the_bare_batch`** (B-1, B-4). Three
  sequential batches on `c` and on a bare twin, identical bodies: (i)
  `spawn_continuation(record)`, (ii) `set_continuation(holder, record2)`,
  (iii) `despawn(holder)`; each batch's wrapper bytes, hashes and journal
  equal the bare twin's, and each commit appends exactly the one holder event.
  (One batch must not both spawn and despawn the same holder — B-4.)
- **U1 `staged_comparison_classifies_every_campaign_field`** (B-5, unit,
  `src/campaign/tests.rs`): `s0 = CampaignState::new()`, `s1` with
  `"test.a" = Bool(true)`: `s0.script_only_change(&s0.clone())` is true,
  `s0.script_only_change(&s1)` is false. Through `Campaign::run_script` with
  `campaign_mut` staged in the closure: `Some(Err(NotScriptChange))`, and the
  live state is unchanged (nothing published).
- **U2 `the_staged_campaign_publishes_only_after_commit`** (B-8, unit): a
  closure that stages a variable and a quest change is refused at the
  comparison and publishes neither; note in the test that a publish with a
  real change cannot fire until F0c-2d frees `quests`, and F0c-2d's contract
  extends this test then.
- **AT11 `at11_every_field_is_named_with_no_wildcard`** (existing,
  `tests/scope_guard.rs:169–201`, EDITED at `:186` only, Reading 7): input is
  the three source files; expected unchanged except the site list; the
  four destructure sites stay wildcard-free and complete, and a new
  `CampaignState` field still fails the build and the `state_fields ==
  ["variables"]` assertion (`:180–181`) until the guard grows.
- **AT10 keeper** (B-6): the existing pins stay green with no edit —
  `tests/campaign_contract.rs:175–212` (`at10_one_area_hash_is_history_hash_contract`)
  and the golden gate in the Definition of done.

The two-keys file mirrors Q1–Q8 with the same fixtures and expectations,
through the public API only.

### Owns

- crates/crpg-sim/src/campaign.rs
- crates/crpg-sim/src/campaign/tests.rs
- crates/crpg-sim/src/history/world.rs
- crates/crpg-sim/src/world.rs (doc comments only)
- crates/crpg-sim/src/lib.rs (one re-export line)
- crates/crpg-sim/tests/campaign_quests.rs
- crates/crpg-sim/tests/campaign_quests_contract.rs
- crates/crpg-sim/tests/scope_guard.rs (one line, `:186`)
- crates/crpg-sim/AGENTS.md
- docs/architecture/crpg-sim.md

## Errors

| Value | Text | Notes |
|---|---|---|
| Quest API and batch on an unheld `area` | no code: the `None` of the `Option` | first, before anything runs; the same shape as `Campaign::area`/`area_mut` (`campaign.rs:213–238`). `Campaign::apply_operation` reports the same condition as `Rule("campaign.unknown_area")` (`campaign.rs:18`, `:259–263`) and is unchanged (open question 2) |
| `HistoryError::NotScriptChange` (`"NotScriptChange at history"`, `history/event.rs:209,226`) | the batch, causes in order: drained payload not `Spawned`/`Despawned`; holder ids ≠ live-id differences; `World::script_only_change` false; `CampaignState::script_only_change` false | no new variant; no cause is distinguishable in the value (open question 9) |
| `HistoryError::{SequenceExhausted, EventLimit, ByteLimit, StringLimit}` (`history/event.rs:193–225`) | the batch's and the quest write's `commit` stage, last | returned unchanged (`history/world.rs:773–822`) |
| `ContinuationError` (`"… at script/state"`) from `StagedState::set_continuation` | as `World::set_continuation` (`world.rs:1332–1341`) | unchanged |
| `Ok(None)` from `set_quest_state`/`remove_quest` | not a refusal | the quest had no previous entry |
| everything else | unchanged | no `CampaignError`, `HistoryError`, `ContinuationError`, `HandlerRefusal` or `OperationRefusal` variant is added; no `Store`, no `HistoryEvent` variant, no `#[deprecated]` |

## What must not change

- Every golden under `crates/crpg-sim/tests/goldens` and
  `crates/crpg-testkit/goldens`, byte for byte; every `state_hash`,
  `history_hash`, replay and CLI golden; every save and checkpoint byte.
  `git diff --exit-code <base> -- crates/crpg-sim/tests/goldens
  crates/crpg-testkit/goldens` must be empty.
- `World`'s fields and serde (`world.rs:71–127`, `WorldRepr` `:138–165`),
  `HistoryWorld`'s fields and serde, `HistoryEvent`, `HISTORY_VERSION` (4) and
  its eleven pins, `state_hash`, `history_hash`, `campaign_hash`, the
  `Store`/`StoreSet`/`Scope` vocabulary (16 stores, `tests/campaign_state.rs:8–75`),
  the five built-ins, `Applied`, `HandlerRefusal`, `OperationRefusal`,
  `OperationHandler`, `CampaignError`, `ContinuationError`, and every refusal
  order named in AGENTS.md.
- Every existing test and test-support file, byte for byte, except exactly
  `tests/scope_guard.rs:186`'s site list (Reading 7). Any other failing or
  edited existing test is a stop-and-report.
- `crpg-data`, `crpg-rules`, `crpg-core`, `crpg-contracts`,
  `rust-toolchain.toml`, every schema, `campaigns/`, `rulesets/`, and every
  crate but `crpg-sim`.
- No dependency added; no `HashMap`/`HashSet`; no `f64`; no `f32` beyond
  reading transforms; no `unsafe` (`#![forbid(unsafe_code)]`); no new
  `serde_json::to_` under `src/history/` (the T8 guard counts three encoding
  sites).

## Definition of done

`<base>` is the batch's base commit, at or after `e9d7748e`.

```
cargo fmt --all
cargo clippy -p crpg-sim --all-targets -- -D warnings
cargo test -p crpg-sim
cargo check --workspace --all-targets
git diff --exit-code <base> -- crates/crpg-sim/tests/goldens crates/crpg-testkit/goldens
python tools/lint/deps.py
python tools/lint/determinism.py
python -m unittest discover -s tools/lint -p "test_*.py"
git diff --check
```

After the part, `git diff --name-only <base>` lists only the Owns files.
Documentation (signed): `docs/architecture/crpg-sim.md` and
`crates/crpg-sim/AGENTS.md` as under Interface; the AGENTS.md trap records the
four A2.6 campaign sites (`is_empty`, `store_differs`, `script_only_change`,
`travel`), the publish-after-commit rule, and the transitional accessors.
`crpg-sim`'s AGENTS.md invariant list is extended by the batch rule: "a
campaign script batch is judged by what changed (world script state plus the
campaign staged comparison), commits once and publishes after commit".

## Out of scope

- Any `crpg-script`, `crpg-server`, `crpg-godot`, `crpg-data` or `crpg-game`
  change (F0c-2b, F0f, F0c-2c, F4, F0i's script half).
- Moving quest storage, removing the `World`/`HistoryWorld` quest accessors,
  rewriting the `continuation*.rs` shape pins, or any save/golden migration
  (F0c-2d, ADR `:901–912`).
- The page-operation bridge (`PageEffect::Operation`, the extended page guard,
  `PAGES_CALL_OPERATIONS`); F0i, with the caveat of open question 11.
- Dialogue staging (T054), `var.set`/`var.is`, the host's save section and
  `Host::authority_hash` (F0f), travel semantics (F11).
- A `tasks/` or ADR edit; any `#[deprecated]` attribute.

## Open questions for the architect

1. **Which area the campaign-level quest API names.** (A) an explicit
   `Option<Ulid>` area key on every call, as `apply_operation`/`area_mut`
   (my pick, Readings 3): byte-identical in every cardinality, no tie-break,
   coherent with the batch (which must name an area to commit its wrapper).
   (B) no-area API keyed on "exactly one area held", refusing otherwise:
   matches the Goal's "the held area" wording and survives F0c-2d without a
   vestigial parameter, but a multi-area campaign could not read a quest its
   own batch just staged into the driven area, and F0f/F11 would see refusals
   after travel. (C) a search-all-areas read: rejected — it can answer with a
   different area's store than today's driven-area read (`host.rs:1254–1255`),
   a behaviour change. If the architect picks (B), the quest methods lose the
   `area` parameter and gain refusals for zero and several areas (codes to be
   named), and F0f's `Host::quest_state` must decide what a refusal means.
2. **The refusal shape for an unheld area.** My pick: the `None` of the
   `Option`, the exact shape of `Campaign::area`/`area_mut`, so no error type
   grows and F0f's migration is mechanical. Alternatives: a
   `CampaignError::UnknownArea { area }` variant with a `Result`-returning API
   (typed code, but breaks `CampaignError`'s `Copy` if it must carry
   `HistoryError`, and grows the `campaign_error_display` pin at
   `tests/campaign.rs:293–305`); or rule ids (`Rule("campaign.unknown_area")`)
   in `HandlerRefusal`, which drags the operation vocabulary into
   non-operation calls.
3. **The type's name.** `StagedState` (my pick; matches A2.5's "staged-state
   type") vs `Staged`, `SliceState`, `PageState`, `CampaignSlice`.
4. **Where the type lives.** `src/campaign.rs` beside `Campaign` (my pick:
   it is campaign-scope staging and already shares the file's imports) vs a
   new `src/staged.rs` (a new production file must be added to
   `tests/source_walk.rs`'s expectations) vs `src/continuation.rs` (script
   state, but it would import `CampaignState`).
5. **`campaign: Option<CampaignState>` vs always-present `CampaignState`.**
   My pick: `Option`, mirroring `with_campaign`'s `Option`
   (`operation/context.rs:157–166`) so the bare batch stages no campaign and
   `read_campaign`'s `campaign.absent` semantics (`context.rs:211–235`) stay
   reachable. Cost: `StagedState::quest_state` must document that after
   F0c-2d a campaign-less staged state has no quest store.
6. **The batch's signature and error shape.** My pick:
   `Campaign::run_script(area, FnOnce(&mut StagedState) -> R) ->
   Option<Result<R, HistoryError>>` — literally the value of today's
   `area_mut(area, |h| h.run_script(..))` composition, so F0f's
   `run_page_pass` (`host/pages.rs:85–117`) maps its two failure arms onto the
   one `HostError::Invariant` it already returns. Alternative: a
   `Result<R, CampaignError>` with wrapped commit errors (breaks `Copy`) or a
   flat `Result<R, HistoryError>` with an unheld-area variant on `HistoryError`
   (grows the history error surface; AGENTS has resisted that).
7. **`run_script` delegates to `run_script_staged` (my pick, one
   implementation) vs a second body** for the four checks. Delegation touches
   `run_script`'s internals but no signature and no behaviour; a second body
   risks the two drifting.
8. **The staged comparison's shape.** My pick: one destructure of `self` and
   field comparisons against `staged`, mirroring `World::script_only_change`
   (`world.rs:1453–1503`), so `scope_guard`'s count stays 4 and only its site
   list moves. Alternative: destructuring both sides (two destructures) moves
   the guard's `== 4` pin (`scope_guard.rs:116–119`) to `== 5`, a second
   guard edit; alternative: inline the comparison in `Campaign::run_script`
   (then the guard's site list names `run_script`, but the comparison cannot
   gate the commit inside `history/world.rs` where `commit` lives).
9. **The comparison's position in the batch's refusal order.** My pick: after
   `World::script_only_change` and before `commit`. All four check failures
   share `NotScriptChange` so the order is unobservable today; the alternative
   (campaign first) is equally safe but less like `apply_checked`'s
   world-first step-6 (`history/apply.rs:110–119`).
10. **The staged mutator surface.** My pick: script state only (quests,
    continuation records, holder spawn/despawn), with `world_mut`,
    `campaign_mut` and `context` crate-private. Cost: the campaign-half
    refusal (U1) is a unit test only, because integration tests cannot stage
    a campaign change through the public surface. Alternative: public
    `world_mut`/`campaign_mut` (T168 trusts the check, not the caller —
    `HistoryWorld::run_script` hands out `&mut World` today) which makes every
    refusal path integration-testable but gives F0c-2b's interpreter a way to
    bypass the surviving quest signatures.
11. **The F0i operation seam — a finding, not just a choice.** F0i is filed
    as `crpg-script` (row F0i, `docs/adr/0039-crpg-range-and-scope.md:1806`)
    but cannot be implemented there alone: running A1.3 steps 1–6 needs a
    `crpg-sim` entry
    (`OperationContext::with_campaign` and `apply_checked` are `pub(crate)`,
    `operation/context.rs:157`, `history/apply.rs:63`), and journaling the
    page's `Operation` events once per page requires extending `run_script`'s
    guard to accept non-holder payloads — which would weaken the pinned
    refusal at `tests/script_batch.rs:136–190`, forbidden here. Options:
    (i) F0i's contract names a `crpg-sim` companion part that adds the public
    `StagedState` operation entry and the extended guard together (my pick);
    (ii) T185 adds a speculative public entry now (rejected: either dead code
    or a weakened pin); (iii) widen `with_campaign`/`context` to public
    (rejected: `OperationContext::new` is crate-private by design,
    AGENTS.md T182c). T185 ships `context()` crate-private as the seam.
12. **Read return shape.** My pick: `quest_state(area, quest) -> Option<Ulid>`,
    where `None` means "area not held or no entry" (use `Campaign::area` to
    distinguish) — it matches `Host::quest_state`'s pinned `Option`
    (`host.rs:1254`). Alternative: `Option<Option<Ulid>>` or `Result` with the
    unheld refusal typed.
13. **Routing.** Whether T185 is a two-keys module (the Tests section is
    written so a second model can implement `campaign_quests_contract.rs`
    from it) and which model family runs it, is the architect's routing call
    (AGENT_TEAM_PLAN D28).

## Agent log
- 2026-12-25 (UTC) · opencode-go/mimo-v2.6-pro + T185-draft-b · Blind draft B of the F0c-2a quest-move contract: one `crpg-sim` part where the campaign quest API and the batch name the area key, one `StagedState` owns the staged world and campaign state and commits once, and the A2.6 script site moves from `area_mut` to a staged comparison, with storage and every byte unchanged until F0c-2d.
