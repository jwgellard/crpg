# T185 — the campaign-level quest API and the staged-state type, step 1 (`crpg-sim`; ADR-0039 row F0c-2a)

Status: **draft** (blind draft a, for architect adjudication; no code edits).

## Task
Give `crpg-sim` the F0c-2a slice of the quest move (ADR-0039 A2.5,
`docs/adr/0039-crpg-range-and-scope.md:872-915`; row `:1800`): `Campaign`
gains the campaign-level quest API, one staged-state type (staged area
`World` plus staged campaign state) that a page slice uses, and a campaign
script batch that stages both clones and replaces the `Campaign::area_mut`
script-site destructure (`crates/crpg-sim/src/campaign.rs:226-229`;
`tasks/T184.md:1499-1502`). Storage stays in the area's `World.quests`
(`crates/crpg-sim/src/world.rs:124-126`): no schema, hash, save, wire or
golden byte changes, and every existing behaviour is unchanged. No
`#[deprecated]` attribute is used; `World`'s quest accessors are documented
as transitional only (`docs/adr/0039-crpg-range-and-scope.md:894-895`).

## Parts
| Part | Crate | Scope | Proves | Two keys |
|---|---|---|---|---|
| T185a | `crpg-sim` | `StagedState` (staged `World` + `CampaignState`), `Campaign::run_script`, crate-private `HistoryWorld::{check_script_batch, commit_script_batch}`, `CampaignState::script_only_change`, `Campaign` quest API and its two error types, `tests/scope_guard.rs` edit | A2.5 step 1; AT10 (no byte move); AT11 (staged comparison) | no: existing golden/hash pins, byte-identity tests and `scope_guard.rs` are its keys |

One part, one implementer run; no split (T185a alone is `crpg-sim`, no other
crate builds against a changed signature). No companion part and no unit.

## Readings
Decisions this contract makes; each is approved with it.

1. **What F0c-2a owns.** Only the `crpg-sim` items named in the Shared
   interface; no `crpg-script`, `crpg-server` or `crpg-godot` edit (their
   F0c-2b, F0f and F0c-2c contracts are next, `docs/adr/0039-crpg-range-and-scope.md:896-905`).
   No `#[deprecated]` (`docs/adr/0039-crpg-range-and-scope.md:894-895`).
   Storage does not move; `World.quests` (`crates/crpg-sim/src/world.rs:124-126`),
   `WorldRepr.quests` (`:164-165`), `World::{quests, quest_state,
   set_quest_state, remove_quest}` (`:1297-1307`, `:1394-1414`) stay exactly
   as they are. F0c-2d moves storage and removes the transitional accessors
   (`docs/adr/0039-crpg-range-and-scope.md:901-905`, `:1817`).
2. **No byte, wire, hash, version or golden change.** No field is added to
   `World` (`crates/crpg-sim/src/world.rs:72-127`), `WorldRepr` (`:138-166`),
   `CampaignState` (`crates/crpg-sim/src/campaign.rs:27-37`), `Campaign`
   (`:132-138`) or `HistoryWorld` (`crates/crpg-sim/src/history.rs:102-115`).
   `HistoryEvent`, `HISTORY_VERSION` (4) and its pins, `Store`/`StoreSet`,
   `history_hash` (`crates/crpg-sim/src/history.rs:127-139`), `campaign_hash`
   (`crates/crpg-sim/src/campaign.rs:368-392`) and every serde impl are
   untouched. A quest write keeps journaling zero events and never changes
   the wrapper version (`crates/crpg-sim/src/history/world.rs:282-300`,
   `:353-356`, `:823-839`; `docs/adr/0039-crpg-range-and-scope.md:901-904`).
   AT10 (`:1948`) holds because nothing hashed changed.
3. **Campaign quest API area rule while storage is per area.** The API takes
   no area key. A `Campaign` always holds at least one area through its
   public constructors (`new` takes one, `restore` refuses `NoArea`, `insert_area`
   adds, no call removes; `crates/crpg-sim/src/campaign.rs:169-205`, `:241-243`);
   zero held is therefore unreachable. A call selects the sole held area's
   `World` store when the campaign holds one (bound or unbound; `None` is a
   legal key, `crates/crpg-sim/src/campaign.rs:130-137`). When the campaign
   holds several areas the call refuses rather than pick one: quest progress
   is one campaign-scope set (A2.1 `docs/adr/0039-crpg-range-and-scope.md:785-792`)
   and per-area storage has no authoritative holder yet. When the campaign
   holds none, the call refuses first (unreachable, specified for totality).
   Order: no area, then multiple areas, then the area operation; a write's
   zero-event commit refusal is last. Refusal codes are the rule ids
   `campaign.no_area` and `campaign.multiple_areas`, matching the existing
   `campaign.unknown_area` style (`crates/crpg-sim/src/campaign.rs:17-18`).
4. **Campaign quest writes reuse the area wrapper's typed methods.** In the
   one-area case `set_quest_state`/`remove_quest` call
   `HistoryWorld::set_quest_state`/`remove_quest` on that area
   (`crates/crpg-sim/src/history/world.rs:282-300`), which clone the world,
   mutate it and commit zero events; reads only call
   `World::quest_state`/`quests` (`crates/crpg-sim/src/world.rs:1297-1307`).
   Bytes, journal, sequence and version are therefore byte-identical to
   calling the `HistoryWorld` method directly (invariant 14,
   `crates/crpg-sim/AGENTS.md:312-323`).
5. **The staged-state type.** `StagedState` lives in `src/campaign.rs` and
   owns two private fields: a staged `World` clone and a staged
   `CampaignState` clone. It is `Debug + Clone + PartialEq`; cloning clones
   both (a page slice may clone the whole staged state and assign it back or
   drop it, mirroring `crates/crpg-script/src/interpreter.rs:870-889`,
   `:928-947`). Its `context(actor, target)` method is the only way to build
   an `OperationContext` over both halves and is implemented with
   `OperationContext::with_campaign` (`crates/crpg-sim/src/operation/context.rs:157-166`),
   so T184's manager edit (`tasks/T184.md:1499-1500`) is met. Fields stay
   private: no `&mut World` or `&mut CampaignState` escapes except through an
   `OperationContext` (which checks nothing and charges its unit budget;
   `crates/crpg-sim/src/operation/context.rs:190-235`). `StagedState::new`
   and `with_campaign` take an isolated world (and state), like a standalone
   `CampaignState::set_variable` (`crates/crpg-sim/src/campaign.rs:61-64`).
6. **Staged-state quest signatures survive F0c-2d.** `StagedState::{quests,
   quest_state, set_quest_state, remove_quest}` have the area-independent
   shapes below. Today they delegate to `self.world`; F0c-2d switches their
   bodies to `self.campaign` without touching any caller (F0c-2b's
   `PageContext` and interpreter, `docs/adr/0039-crpg-range-and-scope.md:896-897`).
   `world()` stays as a read-only view of the staged area world for
   continuations/entities and for existing `PageContext::world` callers
   (`crates/crpg-script/src/pages.rs:53-65`; existing tests use `world()`
   read-only at `crates/crpg-script/tests/interpreter_contract.rs:1353`, `:1376`).
7. **The campaign script batch.** `Campaign::run_script(area, script)` looks
   up the explicitly named held area (`area: Option<Ulid>`, exactly like
   `area_mut`/`apply_operation`, `crates/crpg-sim/src/campaign.rs:221-238`,
   `:252-272`): an unheld key refuses `campaign.unknown_area` before the
   closure runs; a held key clones that area's `World` and `self.state` into
   a `StagedState`, runs the closure once, and then checks in this order:
   (a) the area world's script-only batch check, (b) the campaign staged
   comparison, (c) the area wrapper's commit. Only after (c) returns `Ok`
   does the campaign state replace `self.state`. Any refusal drops both
   staged clones and leaves the area wrapper and campaign state
   byte-identical. This is the one place campaign state is staged for a
   script batch; `HistoryWorld::run_script`'s checked tail is reused instead
   of copied (Reading 9).
8. **A2.6 staged comparison.** The old `area_mut` destructure
   (`crates/crpg-sim/src/campaign.rs:226-229`) is removed; its doc says the
   closure sees only `&mut HistoryWorld` and therefore no campaign state.
   `CampaignState::script_only_change(&self, staged)` destructures
   `CampaignState` with no `..` and compares every field; today the only
   field is `variables`, which no script batch may change, so a differing
   staged state is `HistoryError::NotScriptChange`. A new campaign field
   fails to build in this destructure until its author classifies it here
   (and in `is_empty`, `store_differs`, `travel`; A2.6
   `docs/adr/0039-crpg-range-and-scope.md:917-920`). `World`'s three
   destructure sites (`crates/crpg-sim/src/world.rs:1453-1503`, `:1520-1559`,
   `:1566-1604`) are untouched. `tests/scope_guard.rs` keeps four
   `CampaignState` destructures, no wildcard, and each named site once; only
   the function list `["is_empty", "store_differs", "area_mut", "travel"]`
   (`crates/crpg-sim/tests/scope_guard.rs:186-193`) changes `area_mut` to
   `script_only_change`, plus a new assertion that `run_script` calls
   `.script_only_change(` once and `area_mut` has no `let CampaignState {`.
   This does not weaken AT11: the count and per-field check are unchanged and
   move to the function that now performs the live-vs-staged comparison;
   `area_mut` no longer has any path to campaign state (its closure receives
   only `&mut HistoryWorld`, `crates/crpg-sim/src/campaign.rs:221-238`).
9. **Reuse `HistoryWorld::run_script`'s checked tail.** Add crate-private
   `check_script_batch` and `commit_script_batch` in
   `src/history/world.rs`, the exact post-closure body of `run_script`
   (`crates/crpg-sim/src/history/world.rs:314-348`), and make
   `HistoryWorld::run_script` call them. No new history file, no
   `serde_json::to_` under `src/history/` (the T8 guard,
   `crates/crpg-sim/AGENTS.md:538-554`), and
   `tests/source_walk.rs::history_production_imports_are_explicit` still pins
   the same six files (`docs/reviews/F0c-2a-quest-facts.md` §7; re-checked
   at this base). `commit` remains the only writer of the wrapper
   (`crates/crpg-sim/src/history/world.rs:767-844`).
10. **Errors are new campaign-side values, not new variants of existing
    enums.** `CampaignQuestError` carries `NoArea`, `MultipleAreas`,
    `History(HistoryError)`; `CampaignScriptError` carries `UnknownArea`,
    `History(HistoryError)`. `CampaignError` (`crates/crpg-sim/src/campaign.rs:140-165`),
    `HistoryError` (`crates/crpg-sim/src/history/event.rs:169-241`, no new
    variant; T182c trap `crates/crpg-sim/AGENTS.md:407`), `HandlerRefusal`
    and `OperationRefusal` are unchanged. Display for the area refusals is
    the existing rule-id style (`campaign.no_area`, `campaign.multiple_areas`,
    `campaign.unknown_area`); `History` delegates Display and `source`.
11. **No new store, registry row, event, sequencing or tick change.**
    `Store::ALL` stays 16 and `Store::Quests` stays `Scope::Campaign`
    (`crates/crpg-sim/src/operation/context.rs:54-92`; pins
    `tests/campaign_state.rs:8-75`, `tests/operation_registry.rs:472-516`,
    `tests/operation_registry_contract.rs:588-648`); the five built-ins and
    `run_systems` order stay as they are (`crates/crpg-sim/src/operation/tests.rs:62-79`).
    No dependency is added.
12. **Consumers and the F0c-2d path are checked, not designed.** F0c-2b
    (`crates/crpg-script/src/pages.rs:49-65`, `src/interpreter.rs:765-1175`),
    F0f (`crates/crpg-server/src/host/pages.rs:85-117`, `host.rs:1252-1262`)
    and F0c-2d (`docs/adr/0039-crpg-range-and-scope.md:901-905`) each need
    the signatures listed in "Shared interface" and "Consumers".

## Shared interface
`crpg_sim` gains, re-exported from `src/lib.rs` (beside the existing
`campaign` re-export at `crates/crpg-sim/src/lib.rs:40-41`):
`CampaignQuestError`, `CampaignScriptError`, `StagedState`; new methods on
`Campaign` and `CampaignState` (the latter crate-private); two crate-private
`HistoryWorld` helpers. No existing public signature changes; `World`'s
quest accessors stay public and gain only a transitional documentation note
(no `#[deprecated]`).

```rust
// crates/crpg-sim/src/campaign.rs
/// The rule id of a quest call on a campaign holding no area (unreachable
/// through `Campaign`'s constructors; kept for completeness).
pub(crate) const CAMPAIGN_NO_AREA: &str = "campaign.no_area";
/// The rule id of a quest call on a campaign holding several areas while
/// quest storage is still per area (F0c-2a, until F0c-2d).
pub(crate) const CAMPAIGN_MULTIPLE_AREAS: &str = "campaign.multiple_areas";

/// Why a campaign-level quest read or write was refused (F0c-2a).
/// `Display` is the rule id for the two area refusals; `History` delegates
/// to [`HistoryError`]. `source()` is `None` for the area refusals and the
/// wrapped error for `History`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CampaignQuestError {
    /// The campaign holds no area (unreachable by construction today).
    NoArea,
    /// The campaign holds more than one area; quest storage is per area
    /// until F0c-2d.
    MultipleAreas,
    /// The sole area wrapper refused the zero-event commit.
    History(HistoryError),
}
impl fmt::Display for CampaignQuestError; // "campaign.no_area" | "campaign.multiple_areas" | HistoryError's Display
impl std::error::Error for CampaignQuestError; // source(): Some(error) for History, None otherwise

/// Why a campaign script batch was refused (F0c-2a).
/// `Display` is `"campaign.unknown_area"` for `UnknownArea` and the wrapped
/// `HistoryError` text for `History`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CampaignScriptError {
    /// `Campaign::run_script` named an area the campaign does not hold.
    UnknownArea,
    /// The area world's script check, the campaign staged comparison, or
    /// the area wrapper's commit refused (`NotScriptChange`, `EventLimit`,
    /// `ByteLimit`, `SequenceExhausted`, …).
    History(HistoryError),
}
impl fmt::Display for CampaignScriptError;
impl std::error::Error for CampaignScriptError; // source(): Some for History, None for UnknownArea

/// The staged state of one page slice (ADR-0039 A2.5, F0c-2a): a clone of
/// one held area's `World` and a clone of the campaign state.
/// `Clone` clones both (a page slice clones, assigns back or drops it);
/// `PartialEq` compares both. Fields are private.
#[derive(Debug, Clone, PartialEq)]
pub struct StagedState {
    world: World,
    campaign: CampaignState,
}

impl StagedState {
    /// A staged state over `world` with an empty campaign state.
    pub fn new(world: World) -> Self;
    /// A staged state over `world` and `campaign` (both owned clones).
    pub fn with_campaign(world: World, campaign: CampaignState) -> Self;
    /// Read-only view of the staged area world (entities, continuations,
    /// dialogues, …). Never a mutable escape; F0c-2b's `PageContext::world`
    /// can delegate to it.
    pub fn world(&self) -> &World;
    /// An [`OperationContext`] over the staged world and staged campaign
    /// state, built on `OperationContext::with_campaign` (T184c). Costs the
    /// context's own `MAX_OPERATION_UNITS` budget; mutating calls change only
    /// this `StagedState`.
    pub fn context(&mut self, actor: EntityId, target: Option<EntityId>) -> OperationContext<'_>;

    // Quest API: today delegates to `self.world`; F0c-2d switches the bodies
    // to `self.campaign` with these signatures unchanged (Reading 6).
    /// Every quest state in the staged store, ascending by quest.
    pub fn quests(&self) -> &[QuestProgress];
    /// One quest's state, if set.
    pub fn quest_state(&self, quest: Ulid) -> Option<Ulid>;
    /// Sets a quest's state, keeping ascending order; returns the previous
    /// state (as `World::set_quest_state`).
    pub fn set_quest_state(&mut self, quest: Ulid, state: Ulid) -> Option<Ulid>;
    /// Removes a quest's entry; returns its state (as `World::remove_quest`).
    pub fn remove_quest(&mut self, quest: Ulid) -> Option<Ulid>;

    // Staged-world mutations F0c-2b's interpreter needs; delegate to
    // `self.world` today and keep these signatures for F0c-2d.
    /// Despawns `entity` on the staged world, enqueuing `Despawned`.
    pub fn despawn(&mut self, entity: EntityId) -> bool;
    /// Spawns a continuation holder on the staged world, enqueuing `Spawned`.
    pub fn spawn_continuation(&mut self, c: ScriptContinuation) -> EntityId;
    /// Replaces a holder's record on the staged world (no event).
    pub fn set_continuation(
        &mut self,
        entity: EntityId,
        c: ScriptContinuation,
    ) -> Result<ScriptContinuation, ContinuationError>;
}

impl CampaignState {
    /// Whether `staged` differs from `self` only in campaign fields a script
    /// batch may change (A2.6). Names every `CampaignState` field with no
    /// wildcard, so a new field fails to build here until classified. Today
    /// no campaign field is script state (`variables` must be equal).
    pub(crate) fn script_only_change(&self, staged: &CampaignState) -> bool;
}

impl Campaign {
    /// Every quest state in the campaign's quest store, ascending by quest;
    /// the sole held area's store while storage is per area (F0c-2a).
    /// `NoArea` if no area is held (unreachable), `MultipleAreas` if several
    /// are held (until F0c-2d).
    pub fn quests(&self) -> Result<&[QuestProgress], CampaignQuestError>;
    /// One quest's state in the campaign's quest store (same area rule).
    pub fn quest_state(&self, quest: Ulid) -> Result<Option<Ulid>, CampaignQuestError>;
    /// Sets `quest` to `state` through the sole held area's wrapper's
    /// [`HistoryWorld::set_quest_state`] (zero events, version unchanged);
    /// returns the previous state. Same area rule; commit refusal is
    /// `History`.
    pub fn set_quest_state(
        &mut self,
        quest: Ulid,
        state: Ulid,
    ) -> Result<Option<Ulid>, CampaignQuestError>;
    /// Removes `quest` through the sole held area's wrapper's
    /// [`HistoryWorld::remove_quest`] (zero events); returns its state.
    /// Same area rule; commit refusal is `History`.
    pub fn remove_quest(&mut self, quest: Ulid) -> Result<Option<Ulid>, CampaignQuestError>;

    /// Runs `script` once on a staged clone of the held `area`'s world and
    /// of `self.state` (ADR-0039 A2.5, F0c-2a). Refusal order: an unheld
    /// `area` is `UnknownArea` before running `script`; then the area's
    /// script check (`NotScriptChange` in `HistoryWorld::run_script`'s
    /// order), then the campaign staged comparison (`NotScriptChange`), then
    /// the area commit's `HistoryError`. Any refusal drops both staged
    /// clones; on success the area wrapper commits once and `self.state`
    /// takes the staged state after the commit.
    pub fn run_script<R>(
        &mut self,
        area: Option<Ulid>,
        script: impl FnOnce(&mut StagedState) -> R,
    ) -> Result<R, CampaignScriptError>;
}

// crates/crpg-sim/src/history/world.rs (crate-private; reuses run_script's tail)
impl HistoryWorld {
    /// The checked tail of `run_script`: drains the staged legacy queue,
    /// accepts only `Spawned`/`Despawned` matching the live-id difference,
    /// requires `World::script_only_change`, and returns the translated
    /// events and tick to commit. Borrows the live wrapper read-only.
    pub(crate) fn check_script_batch(
        &self,
        staged: &mut World,
    ) -> Result<(Vec<HistoryEvent>, Tick), HistoryError>;
    /// Commits a staged world checked by `check_script_batch`; calls
    /// `commit`, the wrapper's only writer.
    pub(crate) fn commit_script_batch(
        &mut self,
        staged: World,
        events: Vec<HistoryEvent>,
        tick: Tick,
    ) -> Result<(), HistoryError>;
}
```

Borrow and ownership rules:
- `StagedState` **owns** both clones. `Campaign::run_script` creates it from
  `self.areas.get(&area)?.world().clone()` and `self.state.clone()`; the
  closure borrows it mutably for the duration of the call only (no
  `'static` bound, so F0f's closure may borrow its bound interpreter).
- After the closure, `Campaign::run_script` destructures `StagedState`; the
  staged `World` moves into `commit_script_batch` (which moves it into
  `commit`), and the staged `CampaignState` moves into `self.state` only
  after commit returns `Ok`. On any refusal the staged `World`, staged
  `CampaignState` and any closure result are dropped; the live area wrapper
  and `self.state` are untouched.
- `StagedState::context` borrows `&mut self.world` and `&mut self.campaign`
  for the `OperationContext<'_>` lifetime; no clone is made there.
  `StagedState::world` and `quests` borrow `&self`; `quests`'s slice
  lifetime is tied to `&self`.
- A page slice reads quests while staging through `quest_state`/`quests` on
  its `StagedState` (today the staged area `World`; after F0c-2d the staged
  `CampaignState`). It writes through `set_quest_state`/`remove_quest`; the
  batch's single check/commit validates the result and journals as today
  (zero events for quest-only changes; holder `Spawned`/`Despawned` in drain
  order when holders change, `crates/crpg-sim/src/history/world.rs:314-348`).

**Consumers (needs only; not designed here):**
- **F0c-2b (`crpg-script/src/pages.rs`, `src/interpreter.rs`).**
  `PageContext<'a>` (`pages.rs:49-65`) needs a public `StagedState` type to
  hold `&'a StagedState` instead of `&'a World`, with `world()` still
  yielding `&'a World` for existing trusted handlers and built-ins
  (`is_quest` at `pages.rs:186-190` changes to the staged quest read), and
  read-only `quest_state`/`quests` for checks. `Interpreter::advance`
  (`interpreter.rs:765-770`) needs `StagedState: Clone` to clone per slice
  (`:870`, `:928`, `:933`), assign back (`:875`, `:879`, `:930`, `:939`,
  `:946`) or drop on a fault (`:887-889`, `:958-967`), `world()` for
  `due_continuations`/`continuations` reads (`:785`, `:900`), `despawn`
  (`:901`, `:916`, `:929`, `:938`, `:959`), `spawn_continuation`
  (`:1112-1116`), `set_continuation` (`:1100-1109`, `:1332-1341`) and
  `quest_state`/`set_quest_state` (`:1143`, `:1171`). It needs
  `StagedState::new(world)` (or `with_campaign`) for tests that start from
  a bare `World`. It needs no `&mut World` escape.
- **F0f (`crpg-server/src/host/pages.rs`).** The page pass replaces
  `self.history.run_script(|world| bound.interpreter.advance(world, ...))`
  (`pages.rs:98-100`) with `self.campaign.run_script(area, |staged| ...)`
  for the loaded area's key (`Option<Ulid>` from `world().area()`), maps
  any `CampaignScriptError` to `HostError::Invariant("page pass refused by
  the history")` as today (`pages.rs:115`), and reads `due`
  (`pages.rs:93`) and `last_sequence` (`:103`) from the area wrapper via
  `Campaign::area`. `Host::quest_state`/`quest_count`
  (`crates/crpg-server/src/host.rs:1252-1262`) need the campaign quest API
  (same read-only semantics); the single loaded area of F0f
  (`docs/adr/0039-crpg-range-and-scope.md:848`) makes `MultipleAreas`
  unreachable for it until F0c-2d. F0f also needs the batch to hold the
  campaign-state clone and publish only after the area commit (Reading 7).

## T185a — campaign quest API, staged state and script batch (`crpg-sim`)

### Interface
Files and items:
- `crates/crpg-sim/src/campaign.rs`: the Shared interface's constants,
  `CampaignQuestError`, `CampaignScriptError`, `StagedState`,
  `CampaignState::script_only_change`, `Campaign::{quests, quest_state,
  set_quest_state, remove_quest, run_script}`. Import `World`,
  `QuestProgress`, `ScriptContinuation`, `ContinuationError`,
  `ComponentStore`, `OperationContext` (named imports; no globs). Update
  `Campaign::area_mut`'s doc (`campaign.rs:217-220`, `:226-228`): delete
  its `let CampaignState { variables: _ } = &self.state;` line and say the
  closure reaches only the held area's `HistoryWorld`; the script batch is
  `Campaign::run_script`. Keep the `area_mut` area assertion and behaviour.
- `crates/crpg-sim/src/history/world.rs`: add `check_script_batch` and
  `commit_script_batch` (crate-private) and make `run_script`
  (`world.rs:308-350`) call them; behaviour, order and every public
  signature stay identical.
- `crates/crpg-sim/src/lib.rs`: add `CampaignQuestError`,
  `CampaignScriptError`, `StagedState` to the `pub use campaign::{…}` line
  (`lib.rs:41`). No new module.
- `crates/crpg-sim/tests/scope_guard.rs`: edit the function list at
  `:186-193` and add the script-site assertion (Reading 8).
- Documentation: `crates/crpg-sim/AGENTS.md` (Public API list, the A2.6
  trap `:399`, the Script batches trap, and a note that `StagedState` and
  the campaign quest API are transitional until F0c-2d) and
  `docs/architecture/crpg-sim.md` (campaign section and script batches).

Implementation shape of `Campaign::run_script` (exact order):
```rust
let held = self.areas.get(&area).ok_or(CampaignScriptError::UnknownArea)?;
let mut staged = StagedState {
    world: held.world().clone(),
    campaign: self.state.clone(),
};
let result = script(&mut staged); // `script` takes &mut StagedState
let StagedState { mut world, campaign } = staged;
let (events, tick) = self
    .areas
    .get(&area)
    .expect("held: checked above")
    .check_script_batch(&mut world)
    .map_err(CampaignScriptError::History)?;
if !self.state.script_only_change(&campaign) {
    return Err(CampaignScriptError::History(HistoryError::NotScriptChange));
}
self.areas
    .get_mut(&area)
    .expect("held: checked above")
    .commit_script_batch(world, events, tick)
    .map_err(CampaignScriptError::History)?;
self.state = campaign;
Ok(result)
```
`Campaign::quests`/`quest_state`/`set_quest_state`/`remove_quest` select the
area first:
```rust
fn quest_area(&self) -> Result<&HistoryWorld, CampaignQuestError> {
    match self.areas.len() {
        0 => Err(CampaignQuestError::NoArea),
        1 => Ok(self.areas.values().next().expect("one area")),
        _ => Err(CampaignQuestError::MultipleAreas),
    }
}
```
and the mutable form uses `self.areas.values_mut().next()`; reads call
`area.world().quests()`/`quest_state`; writes call
`area.set_quest_state(quest, state).map_err(CampaignQuestError::History)`
and `area.remove_quest(quest).map_err(CampaignQuestError::History)`. Note
`HistoryWorld::set_quest_state`/`remove_quest` are the existing public
methods (`world.rs:283-300`).

### Behaviour
- **A-1 Campaign quest area rule and refusal order.** With one held area
  (bound `Some(a)` or unbound `None`), `Campaign::{quests, quest_state,
  set_quest_state, remove_quest}` use that area's `World` quest store and
  return its results unchanged (read `Ok(None)` for an unset quest; writes
  previous/removed state). With several held areas every one of the four
  returns `Err(CampaignQuestError::MultipleAreas)` and mutates nothing
  (`Display` `"campaign.multiple_areas"`, `source()` `None`). With no area
  (unreachable through `Campaign`'s constructors; constructible only inside
  the module's unit test) every one returns `Err(CampaignQuestError::NoArea)`
  (`Display` `"campaign.no_area"`, `source()` `None`); checked before the
  multiple-area branch. A `History(HistoryError)` refusal wraps a
  wrapper commit error with `source() == Some(error)` and its `Display`
  delegating to `HistoryError`.
- **A-2 Quest writes match the old path and journal nothing.** In a
  one-area campaign, `set_quest_state` inserts/replaces in strictly
  ascending quest order and returns the previous state; `remove_quest`
  returns the removed state or `None`. The area wrapper's
  `bytes(&HistoryWorld)`, `history_hash`, `last_sequence`, journal payloads
  and `version` equal those of calling `HistoryWorld::set_quest_state`/
  `remove_quest` directly on a clone; the campaign's wire bytes equal
  `bytes(&Campaign::new(that wrapper))` and `campaign_hash` is equal. Zero
  events are appended, no `HistoryEvent` variant is produced, and the
  wrapper version never changes. Read calls do not change any snapshot
  (`bytes`, `campaign_hash`, area bytes/hash).
- **A-3 StagedState construction, clones and context.** `StagedState::new(w)`
  holds `w` and an empty `CampaignState`; `with_campaign(w, s)` holds both;
  `world()` returns `&w`; `Clone` clones both (mutating the clone does not
  affect the original); `PartialEq` compares both. `context(actor, target)`
  builds on `OperationContext::with_campaign` over `&mut staged.world` and
  `Some(&mut staged.campaign)`: `read`/`stage` see and change only the
  staged world, `read_campaign`/`stage_campaign` only the staged campaign
  state, `units_left` starts at `MAX_OPERATION_UNITS` and each call costs
  one unit (sticky `Budget` at zero as T184c C-1; `crates/crpg-sim/src/operation/context.rs:190-235`,
  `:262-273`). No live wrapper or campaign is touched.
- **A-4 StagedState quest and script delegates.** `StagedState::{quests,
  quest_state, set_quest_state, remove_quest}` return exactly what
  `World::{quests, quest_state, set_quest_state, remove_quest}` return on
  an equal world (ascending order, previous values, absent `None`), and
  their signatures contain no area and no storage type, so they are the
  signatures F0c-2d keeps. `despawn`, `spawn_continuation` and
  `set_continuation` return exactly `World`'s results on the staged world
  (including enqueued `Despawned`/`Spawned` and `ContinuationError`), and
  `world()` equals the world after the same calls directly.
- **A-5 Campaign script batch stages both and commits once or drops both.**
  `Campaign::run_script(area, script)`: an unheld `area` returns
  `Err(CampaignScriptError::UnknownArea)` (`Display`
  `"campaign.unknown_area"`, `source()` `None`) without running `script`.
  A held area runs `script` once on a `StagedState` holding clones of that
  area's `World` and of `self.state`. On success it checks, in order,
  (a) `HistoryWorld::check_script_batch` (drained payload kinds then
  holder-id equality then `World::script_only_change` — exact order of
  `crates/crpg-sim/src/history/world.rs:314-342`), (b)
  `CampaignState::script_only_change`, (c) `commit_script_batch`. All
  checks are `CampaignScriptError::History(HistoryError::NotScriptChange)`
  except a commit refusal's own `HistoryError` (`EventLimit`, `ByteLimit`,
  `SequenceExhausted`; the error order of `commit` at
  `crates/crpg-sim/src/history/world.rs:793-819`). Any refusal returns
  `Err(History(...))` (Display delegates to `HistoryError`, `source()` is
  `Some`) and leaves the area wrapper and campaign state byte-identical
  (`bytes`, `history_hash`, `campaign_hash`, `last_sequence`, `version`,
  `state` all unchanged), dropping both staged clones and the closure's
  value. On success it commits the area wrapper once (zero events for a
  quest-only batch; only holder `Spawned`/`Despawned` in drain order at
  the staged tick when holders change, as `run_script`), then sets
  `self.state = campaign`, and returns `Ok(result)`. A quest change and
  continuation-holder changes through `StagedState` reproduce
  `HistoryWorld::run_script`'s wrapper bytes and hash exactly; a script
  that changes campaign variables (through `StagedState::context` →
  `stage_campaign`) is refused `NotScriptChange` with no quest/state
  change.
- **A-6 A2.6 staged comparison and source guard.** `CampaignState::
  script_only_change` names every `CampaignState` field with a
  destructure that has no `..`; it returns whether the staged state
  differs only in fields scripts may change (today equal `variables`, so
  true exactly when `variables` compares equal). `Campaign::area_mut`
  contains no `CampaignState` destructure and its doc points script
  batches at `Campaign::run_script`. `tests/scope_guard.rs` still finds
  four `let CampaignState {` destructures in `src/campaign.rs`, one in
  each of `is_empty`, `store_differs`, `travel`, `script_only_change`,
  each naming every field with no `..`; the new assertion finds the
  `.script_only_change(` call once in `Campaign::run_script` and no
  `let CampaignState {` in `area_mut`. A new campaign field is a build
  failure at `script_only_change` (AT11) until classified; a new `World`
  field remains a build failure at the three `World` destructures
  (`world.rs:1454`, `:1521`, `:1567`).
- **A-7 AT10 / no existing bytes move.** No field or serde of `World`,
  `WorldRepr`, `HistoryWorld`, `CampaignState` or `Campaign` changes;
  `campaign_hash` and `history_hash` keep their formulas
  (`campaign.rs:368-392`, `history.rs:127-139`), so a one-area campaign
  with empty campaign state keeps `campaign_hash == history_hash` and the
  same wire shape, with or without quests (quests still live in the area
  wrapper's `World` key exactly as before). Every existing test and golden
  is unchanged except the one `tests/scope_guard.rs` edit named in Reading
  8.

### Tests
New file `crates/crpg-sim/tests/campaign_quests.rs`; unit tests appended to
`crates/crpg-sim/src/campaign/tests.rs`; `crates/crpg-sim/tests/scope_guard.rs`
edited. Use the T184 notation/helpers (`u(n)`, `H(s, x)` for
`HistoryWorld::new_in_area`, `bare(s)`, `bytes(v)` for
`serde_json::to_vec`, `snap(c)` for the pair `(bytes(&c),
campaign_hash(&c))`; `tasks/T184.md:19-24`). Each test is named for its
Behaviour item.

- **A1 `campaign_quest_api_uses_the_sole_area_store`** (A-1). `h =
  H(7, a)` with `h.set_quest_state(u(800), u(801)).unwrap()`,
  `h.set_quest_state(u(802), u(803)).unwrap()`; `c = Campaign::new(h)`.
  `c.quest_state(u(800)) == Ok(Some(u(801)))`,
  `c.quest_state(u(999)) == Ok(None)`,
  `c.quests() == Ok(&[QuestProgress { quest: u(800), state: u(801) },
  QuestProgress { quest: u(802), state: u(803) }])`.
  `c.set_quest_state(u(800), u(804)) == Ok(Some(u(801)))`; insert `u(799)`
  before `800` returns `Ok(None)` and `quests()` keys are
  `[799, 800, 802]`; `c.remove_quest(u(802)) == Ok(Some(u(803)))`, again
  `Ok(None)`. Repeat the read on `Campaign::new(bare(5))` (unbound key
  `None`): `Ok(None)`/`Ok(&[])`, write then read `Ok(Some(u(801)))`.
- **A1b `campaign_quest_api_refuses_no_area_and_multiple_areas`** (A-1).
  Multi-area: `c = Campaign::restore(CampaignState::new(), vec![H(7, a),
  H(8, b)]).unwrap()`; `before = snap(&c)`; each of `c.quests()`,
  `c.quest_state(u(800))`, `c.set_quest_state(u(800), u(801))`,
  `c.remove_quest(u(800))` is `Err(CampaignQuestError::MultipleAreas)`,
  `to_string() == "campaign.multiple_areas"`, `source().is_none()`,
  `snap(&c) == before`; area A's world is unchanged. Unit test (same
  file `src/campaign/tests.rs`, constructing `Campaign { state:
  CampaignState::new(), areas: BTreeMap::new() }`): the same four are
  `Err(CampaignQuestError::NoArea)`, `to_string() == "campaign.no_area"`,
  `source().is_none()`. `CampaignQuestError::History(HistoryError::EventLimit)`
  has `to_string() == HistoryError::EventLimit.to_string()` and
  `source().is_some()`.
- **A2 `campaign_quest_writes_match_the_history_path_byte_for_byte`**
  (A-2). `h = H(7, a)` after one `spawn(EntityMeta {})`; `mut direct =
  h.clone()`, `mut c = Campaign::new(h)`; `seq = direct.last_sequence()`,
  `ver = direct.version()`. `direct.set_quest_state(u(800), u(801)).unwrap()
  == None` and `c.set_quest_state(u(800), u(801)) == Ok(None)`: assert
  `bytes(c.area(Some(a)).unwrap()) == bytes(&direct)`,
  `history_hash(c.area(Some(a)).unwrap()) == history_hash(&direct)`,
  `bytes(&c) == bytes(&Campaign::new(direct.clone()))`,
  `campaign_hash(&c) == campaign_hash(&Campaign::new(direct.clone()))`,
  `direct.last_sequence() == seq`, `direct.version() == ver`, and
  `read_after(seq, 16)` is empty. Repeat for replace (`u(801)` →
  `u(802)`) and `remove_quest(u(800))` against the same `direct`; after
  every step the four byte/hash equalities hold and the journal stays
  empty. Then `let before = (snap(&c), bytes(c.area(Some(a)).unwrap()))`;
  `c.quests()`, `c.quest_state(u(800))` leave it equal.
- **A3 `staged_state_owns_its_clones_and_context_uses_with_campaign`**
  (A-3). `w = World::new(7)`, `e = w.spawn(EntityMeta {})`; `s =
  StagedState::new(w.clone())`: `s.world() == &w`, `s ==
  StagedState::new(w.clone())`, clone `s2 = s.clone()` and mutate `s2`
  via `set_quest_state(u(800), u(801))` leaves `s.quest_state(u(800))`
  `None`. `let mut ctx = s.context(e, None)`: `ctx.units_left() ==
  MAX_OPERATION_UNITS`; `ctx.read_campaign(|c| c.is_empty()) == Ok(true)`;
  `ctx.stage(|w| w.set_quest_state(u(800), u(801))) == Ok(None)`;
  `ctx.stage_campaign(|c| c.set_variable("test.flag", DataValue::Bool(true))) ==
  Ok(None)`; `ctx.units_left() == MAX_OPERATION_UNITS - 3`; drop context;
  `s.quest_state(u(800)) == Some(u(801))`, `w.quest_state(u(800)) == None`
  and `s.context(e, None).read_campaign(|c| c.variable("test.flag").cloned())
  == Ok(Some(DataValue::Bool(true)))`. `state = CampaignState` with
  `"test.a" = Integer(1)`; `s3 = StagedState::with_campaign(w.clone(),
  state.clone())` reads the flag/state and staging into `s3.context`
  leaves `state` unchanged.
- **A4 `staged_state_quest_and_script_methods_match_the_staged_world`**
  (A-4). `w = World::new(7)` with `h = w.spawn(EntityMeta {})`; `expected
  = w.clone()`, `s = StagedState::new(w)`. On both apply the same steps:
  `set_quest_state(u(800), u(801))` returns `None`; `set_quest_state(u(800),
  u(802))` returns `Some(u(801))`; `set_quest_state(u(799), u(803))` returns
  `None`; `spawn_continuation(c)` returns the same id `id`; `set_continuation
  (id, c2)` returns `Ok(c)`; `despawn(id)` returns `true`. After each
  step `s.quests() == expected.quests()`, `s.quest_state(x) ==
  expected.quest_state(x)`, and after all `bytes(s.world()) ==
  bytes(&expected)`; removing an absent quest returns `None` on both.
- **A5 `campaign_run_script_commits_once_like_history_run_script`** (A-5).
  `h = H(7, a)` with `x` spawned; `mut old = h.clone()`, `mut c =
  Campaign::new(h)`. Run the same script on `old.run_script(|w| { w.
  set_quest_state(u(800), u(801)); w.spawn_continuation(ScriptContinuation
  { graph: u(11), node: u(12), remaining: 3 }) })` and `c.run_script(Some(a),
  |s| { s.set_quest_state(u(800), u(801)); s.spawn_continuation(
  ScriptContinuation { graph: u(11), node: u(12), remaining: 3 }) })`:
  both return `Ok(holder_id)` with the same id; `bytes(c.area(Some(a))
  .unwrap()) == bytes(&old)`, `history_hash` equal, `campaign_hash(&c) ==
  history_hash(&old)` and `c.state().is_empty()`; the journal payloads are
  `[Spawned { entity: holder_id }]` at the same tick. Quest-only variant
  `campaign_run_script_quest_only_journals_nothing`: same fixture, script
  only `set_quest_state(u(800), u(801))`; `c.run_script(Some(a), ...)`
  returns `Ok(())`, `bytes`/`history_hash` equal `old.run_script`'s,
  `last_sequence()` and `version()` unchanged, journal empty.
- **A5b `campaign_run_script_refuses_every_non_script_change_and_drops_both`**
  (A-5, all-or-nothing). Fixture `c = Campaign::new(H(7, a))` with `x`
  spawned in `a`; `before = (snap(&c), bytes(area), history_hash(area),
  version, last_sequence)`. Rows, each `snap` equal and `quest_state(u(800))
  == Ok(None)`: (i) `run_script(Some(b), |_| panic!("not run")) ==
  Err(CampaignScriptError::UnknownArea)`, `to_string() ==
  "campaign.unknown_area"`; (ii) closure sets quest then `staged.context(x,
  None).stage(|w| { w.spawn(EntityMeta {}) })` → `Err(History(
  HistoryError::NotScriptChange))` (holder-id mismatch); (iii) sets quest
  then `context.stage(|w| { w.tick() })` → `NotScriptChange`
  (`World::script_only_change` false); (iv) sets quest then
  `context.stage(|w| { w.despawn(x) })` → `NotScriptChange` (drained
  `Despawned` not a holder); (v) sets quest then `context.stage_campaign(
  |s| { s.set_variable("test.flag", DataValue::Bool(true)) })` →
  `NotScriptChange` (campaign comparison) and `c.state().variable(
  "test.flag") == None`. For each History error `to_string()` equals the
  wrapped error's and `source().is_some()`.
- **A5c `campaign_run_script_commit_refusal_publishes_nothing`** (A-5).
  `c = Campaign::new(H(7, a))`; fill `a` by spawns until
  `pending_len() == MAX_HISTORY_EVENTS`; `before` as in A5b. `run_script(
  Some(a), |s| { s.set_quest_state(u(800), u(801)); let _ = s.
  spawn_continuation(ScriptContinuation { graph: u(11), node: u(12),
  remaining: 3 }); })` is `Err(CampaignScriptError::History(
  HistoryError::EventLimit))`, `snap` equal, quest unset, state unchanged;
  `last_sequence`/version unchanged.
- **A5d `a_refused_slice_leaves_the_batch_byte_identical`** (A-5; models a
  faulted page slice). Fixture A5b; `before = snap(&c)`. `run_script(
  Some(a), |staged| { let mut slice = staged.clone(); slice.
  set_quest_state(u(800), u(801)); let mut ctx = slice.context(x, None);
  let _ = ctx.stage(|w| { w.tick() }); staged.quest_state(u(800)) })` is
  `Ok(None)`: the dropped slice's quest and tick vanish, the outer state is
  unchanged, and after the batch `snap(&c) == before`, `bytes` and
  `history_hash` equal. (Then the companion control: a slice assigned back
  with only a quest move commits and matches the old path.)
- **A6 `campaign_state_script_only_change_names_every_field`** (A-6,
  unit in `src/campaign/tests.rs`). `s0 = CampaignState::new()`, `s1` with
  `"test.a" = Bool(true)`: `s0.script_only_change(&s0)` and
  `s0.script_only_change(&s0.clone())` true; `s0.script_only_change(&s1)`
  and `s1.script_only_change(&s0)` false; `s1.script_only_change(&s1.
  clone())` true. **A6b `at11_every_field_is_named_with_no_wildcard`**
  (edited `tests/scope_guard.rs:169-201`): same 16 `World` fields and
  `["variables"]`, four `let CampaignState {` destructures, no `..`, and
  the function list is `["is_empty", "store_differs", "travel",
  "script_only_change"]` (`:186-193`). **A6c
  `at11_script_site_is_the_campaign_staged_comparison`** (added in
  `tests/scope_guard.rs`): `function_body(&campaign, "run_script")`
  contains `.script_only_change(` once; `function_body(&campaign,
  "area_mut")` contains no `let CampaignState {`; `script_only_change`'s
  body names every field.
- **A7 `at10_campaign_quest_state_keeps_campaign_hash_and_wire_form`**
  (A-7; AT10). `h = H(7, a)` after one spawn and one quest via
  `h.set_quest_state(u(800), u(801)).unwrap()`; `c = Campaign::new(h.
  clone())`: `c.state().is_empty()`, `campaign_hash(&c) == history_hash(&h)`,
  and `bytes(&c) == format!("{{\"areas\":[{}]}}",
  String::from_utf8(bytes(&h)).unwrap())` (same shape as T184 B7,
  `tasks/T184.md:733-738`). After `c.set_quest_state(u(802), u(803)) ==
  Ok(None)`, `c.state().is_empty()` still, `campaign_hash(&c) ==
  history_hash(c.area(Some(a)).unwrap())`, and the wire form still equals
  the one-area `{"areas":[wrapper]}` shape (quests only inside the wrapper
  JSON). The existing golden gate (`git diff --exit-code` over
  `crates/crpg-sim/tests/goldens` and `crates/crpg-testkit/goldens`) is
  the second key.

### Owns
- crates/crpg-sim/src/campaign.rs
- crates/crpg-sim/src/campaign/tests.rs
- crates/crpg-sim/src/history/world.rs
- crates/crpg-sim/src/lib.rs
- crates/crpg-sim/tests/campaign_quests.rs
- crates/crpg-sim/tests/scope_guard.rs
- crates/crpg-sim/AGENTS.md
- docs/architecture/crpg-sim.md

## Errors
| Value | Text | Notes |
|---|---|---|
| `CampaignQuestError::NoArea` | `campaign.no_area` | zero held areas (unreachable through `Campaign` constructors; unit-tested only) |
| `CampaignQuestError::MultipleAreas` | `campaign.multiple_areas` | several held areas while storage is per area; before any read/write |
| `CampaignQuestError::History(HistoryError)` | delegates to `HistoryError` | a sole area wrapper's zero-event commit refusal; `source()` is the error |
| `CampaignScriptError::UnknownArea` | `campaign.unknown_area` | `Campaign::run_script` names an unheld area; closure not run |
| `CampaignScriptError::History(HistoryError::NotScriptChange)` | `NotScriptChange at history` | area script check or campaign staged comparison; order in A-5 |
| `CampaignScriptError::History(HistoryError::…)` | `HistoryError`'s Display | commit refusal (`EventLimit`, `ByteLimit`, `SequenceExhausted`, …) |
| everything else | unchanged | no new `CampaignError`, `HistoryError`, `HandlerRefusal`, `OperationRefusal`, `Store`, `HistoryEvent` or `AreaError` value |

## What must not change
- Every golden under `crates/crpg-sim/tests/goldens` and
  `crates/crpg-testkit/goldens`, byte for byte; every `state_hash`,
  `history_hash`, `campaign_hash`, replay and CLI golden test.
- `World`'s 16 fields, field order, `WorldRepr` and serde
  (`crates/crpg-sim/src/world.rs:72-166`), `HistoryWorld` fields and serde
  (`crates/crpg-sim/src/history.rs:102-115`), `HistoryEvent`,
  `HISTORY_VERSION` (4), `CampaignState`'s fields/serde
  (`crates/crpg-sim/src/campaign.rs:27-37`), `Campaign`'s serde/hash
  (`:318-392`), `Store`/`StoreSet`, `Store::ALL` (16), the five built-ins,
  `run_systems` tick order, `area::preflight`, `transfer_holds`,
  `World::script_only_change`, `World::store_differs`.
- Every existing test and fixture byte for byte, except exactly one file's
  edit: `crates/crpg-sim/tests/scope_guard.rs:186-193` changes the function
  label `"area_mut"` to `"script_only_change"` and adds the A6c assertion;
  the four-destructure count, no-`..` check and every-field check are
  unchanged, and no assertion is removed. Every other failing or edited
  existing test is a stop-and-report.
- Existing `World` quest methods stay with their current signatures and
  behaviour (documented transitional only; no `#[deprecated]`); existing
  `Campaign::area_mut`, `apply_operation`, travel, `restore`, `insert_area`
  behaviour stays identical. No dependency added; no `HashMap`/`HashSet`; no
  `f32`/`f64` beyond none in this change; `deps.py` `ALLOWED` unchanged.

## Definition of done
```
cargo fmt --all
cargo clippy -p crpg-sim --all-targets --locked -- -D warnings
cargo test -p crpg-sim --locked
cargo check --workspace --all-targets --locked
git diff --exit-code <base> -- crates/crpg-sim/tests/goldens crates/crpg-testkit/goldens
python tools/lint/deps.py
python tools/lint/determinism.py
python -m unittest discover -s tools/lint -p "test_*.py"
git diff --check
```
`git diff --name-only <base>` lists only the Owns files above. Documentation
(signed, per root AGENTS.md rule) updates `crates/crpg-sim/AGENTS.md` and
`docs/architecture/crpg-sim.md` in the same commit.

## Out of scope
- Any change to `crpg-script`, `crpg-server`, `crpg-godot`, `crpg-data`,
  `crpg-core`, `crpg-contracts` or `rust-toolchain.toml`; F0c-2b's
  `PageContext`/interpreter rewrite, F0f's host holding the `Campaign`/save
  section/authority hash/page-operation routing, F0c-2c's Godot tests,
  F0c-2d's storage move (`docs/adr/0039-crpg-range-and-scope.md:896-905`).
- `World::quests`/`WorldRepr` storage move, removing transitional accessors,
  relocating legacy `quests` on read, rewriting `continuation*.rs` shape pins,
  moving any golden (F0c-2d; `:901-905`, `:1817`).
- New operations, page effects, `Store` variants, `HistoryEvent` variants,
  history version bumps, campaign state fields, any campaign-store other
  than variables, or making script batches change campaign variables
  (`docs/adr/0039-crpg-range-and-scope.md:816-818`, `:896-899`).
- `#[deprecated]` anywhere (`:894-895`), an ADR or `tasks/` edit.

## Open questions for the architect
1. **Campaign quest API area rule.** I picked no-area-key methods that use
   the sole held area and refuse `campaign.multiple_areas` when several are
   held (Q1). Alternatives: (a) explicit `area: Option<Ulid>` parameter on
   every quest method with `campaign.unknown_area` (consistent with
   `area`/`area_mut`/`apply_operation`, works with several areas and F0f
   unloading, but the area argument is meaningless after F0c-2d); (b) pick
   the first held area by ascending key (works with several, deterministic,
   but can switch the storage area on restore/insert); (c) first area that
   has the quest for reads and an explicit write area. My pick is the
   conservative single-area refusal because it never silently picks a
   wrong store; it requires F0f's host to hold one area until F0c-2d (A2.3
   `docs/adr/0039-crpg-range-and-scope.md:848` says one loaded area until
   F11, but unloaded areas may be held).
2. **Return type of the campaign quest API.** I picked
   `Result<_, CampaignQuestError>` with `NoArea`/`MultipleAreas`/`History`
   and rule-id Display so the signatures survive F0c-2d unchanged. If the
   architect prefers plain `Option`/`&[QuestProgress]` (no refusal values)
   now and an F0c-2d signature change, say so; `quests()` returning
   `&[QuestProgress]` also presupposes F0c-2d keeps a slice/Vec quest store
   in `CampaignState`.
3. **`Campaign::run_script` error shape.** I picked
   `Result<R, CampaignScriptError>` with `UnknownArea` (`campaign.unknown_area`)
   + `History(HistoryError)`. Alternative: `Option<Result<R, HistoryError>>`
   with `None` for an unheld area (exactly `area_mut`'s pattern), or
   `Result<R, HistoryError>` losing the rule id. F0f maps every refusal to
   `HostError::Invariant` either way; the *order* of checks is the part I
   consider load-bearing.
4. **Staged-state type name and constructors.** I named it `StagedState`
   in `src/campaign.rs` with `new(world)` and `with_campaign(world, state)`.
   Alternatives: `StagedArea`, `StagedCampaign`, `PageState`; a two-argument
   `new(world, state)`; `From<World>`; or crate-private constructors only
   (but F0c-2b tests start from a bare `World` and will need a public one).
5. **`StagedState::context` visibility and companion accessors.** I made
   `context(actor, target) -> OperationContext<'_>` public so F0i/F0f can
   use `OperationContext::with_campaign` over the staged state without
   adding a crpg-sim item later. Should F0c-2a also expose
   `StagedState::state() -> &CampaignState` or `read_campaign`/
   `stage_campaign` convenience methods, or keep only `context`? I kept
   only `context` plus `world()` and the quest/script delegates.
6. **`CampaignState::script_only_change` return shape and classification.**
   I made it a `pub(crate) -> bool` (false for any non-allowed difference)
   so `Campaign::run_script` maps false to `NotScriptChange`. Should it
   instead return the first differing field / a rule id, and should a new
   field default to refused until a script-allow list marks it? I assumed
   refused-by-default (compare every field) until a later task explicitly
   allows one.
7. **Publishing campaign state after commit.** Today no campaign field
   may change in a script batch, so A-5 checks equality and the post-commit
   publication assigns an equal value; there is no public test that can
   make a *different* allowed campaign field publish. If the architect
   wants the publication order (commit area, then assign state) pinned
   before any allowed field exists, a crate-private test hook or an F0c-2d
   test is needed; I only pin that every refusal leaves the state
   byte-identical.
8. **Staged-state script delegate set.** I included only the World
   mutations `despawn`, `spawn_continuation`, `set_continuation` plus
   read-only `world()` for `due_continuations`/`continuations`. If F0c-2b
   wants to avoid `world()` in its code, add `due_continuations(&self)` and
   `continuations(&self)` delegates (I left them out to keep the surface
   minimal; `world()` also keeps `PageContext::world()` working).
9. **F0f and `MultipleAreas`.** If F0f's host can hold unloaded areas before
   F0c-2d, its `Host::quest_state`/`quest_count` cannot use a refusing
   single-area campaign API; either F0f maps the error, or this contract
   should take option 1(a)/(b) above. I could not establish from the
   contracts whether F0f lands with only one area held beyond the ADR A2.3
   sentence (`docs/adr/0039-crpg-range-and-scope.md:848`).
10. **Staged batch and `HistoryWorld` helper location.** I put
    `check_script_batch`/`commit_script_batch` in `src/history/world.rs`
    because `commit` is `pub(super)` and the wrapper owns its fields
    (`crates/crpg-sim/src/history/world.rs:767`, `:353-356`). Alternative:
    a new crate-private method on `HistoryWorld` taking the campaign
    comparison closure, keeping one call site in `campaign.rs`. The
    choice is internal, but it touches the history file list pinned by
    `tests/source_walk.rs` only by adding methods in an existing pinned
    file; verify the guard text at this base.

## Agent log
- 2026-12-25 (UTC) · opencode-go/deepseek-v4.1-flash + T185-draft-a · Blind draft of the F0c-2a contract: staged-state type, campaign quest API, script batch, A2.6 guard edit, tests and open questions; no code or byte change.
