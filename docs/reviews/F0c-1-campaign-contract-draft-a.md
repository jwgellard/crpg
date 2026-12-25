# Draft A: T184 — the `Campaign` object, additive (ADR-0039 row F0c-1, `crpg-sim`)

Blind draft for the Claude architect. I did not read the other draft. Base:
`task/T184-facts` (`4909986ae24b47e3913644dba7644c40460705f3`); the code is
unchanged from the fact pack's `a0802f2e`, and every line below was re-checked
at `4909986a`. ADR-0039 A2.1–A2.6 are
`docs/adr/0039-crpg-range-and-scope.md:785–920`, row F0c-1 is `:1799`, and
AT9a, AT10, AT11, AT26 are `:1945`, `:1948`, `:1949`, `:1966`. `u(n)` is
`Ulid::from_u128(n)`; `a = u(41)`, `b = u(42)`; `H(area, seed)` is
`HistoryWorld::new_in_area(seed, area)`.

## Task

Give `crpg-sim` the additive `Campaign` object of ADR-0039 A2.3: it owns the
campaign-scope state (the campaign-variable store first; quests stay in
`World.quests`) and every held area `HistoryWorld`, with each area's journal
intact. Campaign state is staged with the loaded area through the T182
operation path and commits only with it (AT26). `Campaign::restore` rebuilds and
validates it from saved parts. `area.travel` is a new built-in over the
`transfer_history_entity` rules returning the traveller's new `EntityId`, and an
area's state stays in the `Campaign` when the actor leaves it. `World`,
`HistoryWorld`, `HistoryEvent`, `HISTORY_VERSION` (4), every golden, save,
`state_hash` and `history_hash` are unchanged (AT10). Every `World` and
`CampaignState` field is classified so an unclassified field fails to build
(AT11).

## Parts

| Part | Crate | Scope | Proves | Two keys |
|---|---|---|---|---|
| T184a | `crpg-sim` | `Campaign`, `CampaignState`, `CampaignError`, `campaign_hash`; wire shape and `Campaign::restore`; `area`/`areas`/`area_mut` accessors | AT10 (values, hash, bytes; no schema bump) | yes: `tests/campaign_contract.rs` |
| T184b | `crpg-sim` | `CampaignStore`, `CampaignStoreSet`, `OperationHandler.campaign_changes`, `OperationContext::{read_campaign, stage_campaign}`, `OperationRefusal::NotAllowedCampaignChange`, `Campaign::apply_operation`, `CampaignApplied`, `HistoryWorld::committed`; staged campaign state committed with the area | AT26; AT10 for operations | yes: `tests/campaign_ops_contract.rs` |
| T184c | `crpg-sim` | `AREA_TRAVEL` built-in, `Entry::Travel`, `HistoryWorld::staged_transfer`, travel arm of `Campaign::apply_operation`; unloaded areas kept | AT9a (variable half), travel journaling/rollback, AT10 for travel | yes: `tests/campaign_travel_contract.rs` |
| T184d | `crpg-sim` | exhaustive destructuring of `World` and `CampaignState` in `script_only_change`, transfer preflight, scope tables; `CampaignState::undeclared_change` | AT11 | yes: `tests/scope_exhaustiveness.rs` |

Order: T184a, T184b, T184c, T184d, one commit each. All four touch only
`crpg-sim`; no companion part is needed because no existing public enum gains a
variant that another crate matches exhaustively (see Reading 8 and Open
Question Q8). T184b and T184c edit existing test files only mechanically
(Reading 11, Reading 14).

## Readings

Decisions this draft makes; each is a candidate for adjudication.

1. **Scope and no schema bump.** F0c-1 adds a new `Campaign` type beside
   `World`/`HistoryWorld`; it adds no field to `World` (`world.rs:72–127`), no
   field to `HistoryWorld` (`history.rs:101–115`), no `HistoryEvent` variant
   (`history/event.rs:26–122`) and no decoder rule. `HISTORY_VERSION` stays 4
   (`history.rs:66`; the eleven pins are listed in `crates/crpg-sim/AGENTS.md`
   "Known traps"). The new journaled facts reuse existing `Operation`
   (`history/event.rs:109–121`), `Despawned` and `Spawned` variants. So no
   history schema version bump is needed, and every golden, save and hash of a
   campaign with no campaign-scope state is today's.
2. **`Campaign` owns all areas; area selection is explicit.** `Campaign` holds
   `areas: BTreeMap<Ulid, HistoryWorld>` and `state: CampaignState`. It has no
   "loaded area" field; `Campaign::apply_operation` names the area it applies
   to. An area stays in `areas` after travel (that is "unloaded areas kept"),
   and a reload is simply using its wrapper again. Host-side loaded-area
   selection is session state, not campaign authority. See Q1/Q2.
3. **Campaign variables are a `BTreeMap<String, DataValue>`.** The store is
   keyed by the symbolic declared name; values are `crpg_data::DataValue`
   (`crates/crpg-data/src/types.rs:156–186`), which is ordered (`Map` holds a
   `BTreeMap`), integer/fixed-only and already an allowed `crpg-sim` type. The
   sim never resolves a `VarDecl` (`crates/crpg-data/src/types.rs:244–260`),
   matching `crpg-sim/src/continuation.rs:11–12`. No `HashMap`, no float. A
   campaign has no field stuffing a variable into a `World`.
4. **AT10 by construction.** `Campaign`'s canonical wire bytes equal the single
   area's `HistoryWorld` bytes when `CampaignState` is empty and exactly one
   area is held (Legacy shape, T184a Interface). Therefore `campaign_hash`
   over `serde_json::to_vec(campaign)` equals `history_hash` of that area
   (`history.rs:127–139`) with no special case in the hash and no exclusion.
   For two areas or non-empty campaign state the campaign shape carries an
   optional `"campaign"` section, omitted when the state is empty
   (ADR A2.5 `:872–878`). `HistoryWorld`/`World` serialization is untouched, so
   every existing golden and save stays byte-identical; host save embedding is
   F0f's.
5. **Staging and joint commit.** A campaign handler runs on clones of the
   target area's `World` and of `CampaignState` (mirroring
   `history/apply.rs:71–80`). Step 6 checks the area's undeclared stores
   (`world.rs:1492–1513`) and the campaign state's undeclared stores, in that
   order. Step 7 validates the area's journal additions with a pure
   `HistoryWorld::committed` variant of `history/world.rs:767–844`; only after
   that succeeds does `Campaign` publish the new area wrapper and the new
   state. A failure anywhere leaves every wrapper and state byte-identical
   (AT26).
6. **Area handler declarations stay separate.** `Store`/`StoreSet`
   (`operation/context.rs:12–114`) remain exactly the fifteen area `World`
   stores (with `Quests` still classified `Scope::Campaign`,
   `operation/context.rs:69`). Campaign state gets its own `CampaignStore` /
   `CampaignStoreSet`, handler field `campaign_changes`, context methods and
   `NotAllowedCampaignChange` refusal. Alternative (extend `Store` to a 16th
   variant, exhausting `StoreSet`'s `u16` at `context.rs:99`) is Q6.
7. **`Campaign::restore` is the validating rebuild entry point.** It takes the
   decoded area map and campaign state, validates that every wrapper is bound
   with `world.area() == Some(key)` (`world.rs:1011–1016, :1019`), and builds
   `Campaign`. `Deserialize for Campaign` calls it. F0c-2d will add the legacy
   `quests` relocation here (ADR A2.5 `:901–905`); F0c-1 adds none.
8. **`area.travel` returns through a new `CampaignApplied`, not `Applied`.**
   `Applied` is matched exhaustively in
   `crates/crpg-server/src/host/operation.rs:68–79`; adding a variant would
   break the server crate and the row's one-crate boundary. `CampaignApplied`
   wraps `Applied` for area operations and adds `Travel(EntityId)`. Q8 records
   the alternative (add `Applied::Travel` plus a server companion line).
9. **`area.travel` is a trusted built-in.** `AREA_TRAVEL = "area.travel"` is in
   `ENGINE_NAMESPACES` already (`crates/crpg-data/src/ir.rs:311–315`). Its
   signature has one required `ObjectRef` argument `"area"` (the destination)
   and `TargetRule::Forbidden`; `Operation.actor` is the traveller. The source
   area is the area argument `Campaign::apply_operation` was called with. Step
   4 reuses the existing read-only `preflight` (`area.rs:113–159`, widened
   `pub(crate)`) and returns namespaced rule ids. Step 7 reuses
   `transfer_history_entity`'s exact data copy (`area.rs:219–254`) but through
   `HistoryWorld::staged_transfer`, so source `Operation` + `Despawned` commit
   in one source commit and destination `Spawned` in one destination commit,
   both validated before either is published.
10. **AT11 is a compiler contract, proved by exhaustive destructuring.**
    Production functions destructure `World` / `CampaignState` with no `..`:
    `World::script_only_change` (`world.rs:1453–1482`),
    `World::field_stores` (the scope table), `World::transfer_classified`
    (called by `area::preflight`; today preflight is an explicit field list,
    `area.rs:113–159`), and `CampaignState::field_stores` /
    `CampaignState::undeclared_change`. A new field is E0027 (missing pattern
    field) until classified. The tests exercise the tables; a source-walk test
    rejects `..` in those patterns.
11. **Mechanical edits to existing tests/code (allowed list).** Adding
    `OperationHandler.campaign_changes` requires one line
    (`campaign_changes: CampaignStoreSet::EMPTY,`) at the nine literal sites:
    `src/operation/builtins.rs:175`,
    `tests/operation_rest_contract.rs:93`, `tests/operation_rest.rs:345`,
    `tests/operation_registry_contract.rs:49`,
    `tests/operation_registry.rs:46`, `tests/operation_combat_contract.rs:54`,
    `tests/operation_combat.rs:284`,
    `tests/operation_apply_contract.rs:117`, `tests/operation_apply.rs:45`.
    Adding `AREA_TRAVEL` edits `src/operation/tests.rs:57–66` (the table test)
    and `tests/operation_rest_contract.rs:729–737` (five built-ins, `rest.take`
    still last, ascending). No other existing test changes.
12. **No tick-order, transfer-behaviour or schema change.** `run_systems`
    (`tick.rs:64–73`) is untouched; `Campaign` has no tick of its own (hosts
    tick an area through `area_mut`, Q15). `transfer_history_entity`
    (`area.rs:219–254`) and `transfer_entity` (`area.rs:176–209`) keep their
    code. `HISTORY_VERSION`, `World` shape pins (`tests/continuation.rs:72–84`,
    `:107–135`) and goldens are untouched.

## Shared interface

```rust
// crates/crpg-sim/src/campaign.rs  (new module, declared in src/lib.rs)
/// Campaign-scope authoritative state (ADR-0039 A2.1, A2.3; F0c-1).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CampaignState {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    variables: BTreeMap<String, DataValue>,
}

impl CampaignState {
    /// An empty campaign state.
    pub fn new() -> Self;
    /// `true` when no campaign-scope state exists.
    pub fn is_empty(&self) -> bool;
    /// One campaign variable's value.
    pub fn variable(&self, name: &str) -> Option<&DataValue>;
    /// Every campaign variable, ascending by name.
    pub fn variables(&self) -> &BTreeMap<String, DataValue>;
    /// Sets `name`, returning the replaced value.
    pub fn set_variable(&mut self, name: &str, value: DataValue) -> Option<DataValue>;
    /// Removes `name`, returning its value.
    pub fn remove_variable(&mut self, name: &str) -> Option<DataValue>;
    /// First undeclared campaign store that differs (A1.4, A2.6); crate-private.
    pub(crate) fn undeclared_change(
        &self,
        staged: &CampaignState,
        declared: CampaignStoreSet,
    ) -> Option<CampaignStore>;
    /// A2.6 scope table; destructures `CampaignState` with no wildcard.
    pub(crate) fn field_stores(&self) -> [(&'static str, CampaignStore); 1];
}

/// Campaign-scope state and every held area wrapper (ADR-0039 A2.3; F0c-1).
#[derive(Debug, Clone, PartialEq)]
pub struct Campaign {
    state: CampaignState,
    areas: BTreeMap<Ulid, HistoryWorld>,
}

impl Campaign {
    /// An empty campaign: no area, empty campaign state.
    pub fn new() -> Self;
    /// A campaign holding `history` as its one area (`UnboundArea` if unbound).
    pub fn with_area(history: HistoryWorld) -> Result<Self, CampaignError>;
    /// Holds `history` under its bound area (`UnboundArea`, `DuplicateArea`).
    pub fn attach_area(&mut self, history: HistoryWorld) -> Result<(), CampaignError>;
    /// Rebuilds and validates a campaign from saved parts (A2.5; F0c-2d
    /// later relocates legacy quests here from the area worlds).
    pub fn restore(
        areas: BTreeMap<Ulid, HistoryWorld>,
        state: CampaignState,
    ) -> Result<Self, CampaignError>;
    /// The campaign-scope state; immutable.
    pub fn state(&self) -> &CampaignState;
    /// One campaign variable's value.
    pub fn variable(&self, name: &str) -> Option<&DataValue>;
    /// Every campaign variable, ascending by name.
    pub fn variables(&self) -> &BTreeMap<String, DataValue>;
    /// Every held area wrapper, ascending by area ULID (loaded or not).
    pub fn areas(&self) -> &BTreeMap<Ulid, HistoryWorld>;
    /// One held area's wrapper.
    pub fn area(&self, area: Ulid) -> Option<&HistoryWorld>;
    /// One held area's wrapper, mutably: the host's per-area typed path (no
    /// `&mut World` escape; all `HistoryWorld` typed methods remain typed).
    pub fn area_mut(&mut self, area: Ulid) -> Option<&mut HistoryWorld>;
    /// A1.3 steps 1, 2 and 4–7 for one operation against `area` and the
    /// campaign state (T184b; travel arm T184c).
    pub fn apply_operation(
        &mut self,
        area: Ulid,
        registry: &OperationRegistry,
        operation: &Operation,
    ) -> Result<CampaignApplied, OperationRefusal>;
}

impl Default for Campaign { fn default() -> Self; }

// Manual, because one empty-state area writes as that area's HistoryWorld.
impl Serialize for Campaign { /* see T184a Interface */ }
impl<'de> Deserialize<'de> for Campaign { /* untagged legacy/campaign, then restore */ }

/// BLAKE3 over the canonical campaign JSON, `[u8; 32]`; asserts finite floats
/// in every held area first (same reason as `history_hash`, history.rs:124–138).
pub fn campaign_hash(campaign: &Campaign) -> [u8; 32];

/// What `Campaign::apply_operation` returns (T184b, T184c).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CampaignApplied {
    /// A non-travel operation, with the area wrapper's unchanged result.
    Area(Applied),
    /// `area.travel`: the traveller's new `EntityId` in the destination area.
    Travel(EntityId),
}

/// Why building or restoring a `Campaign` refused; Display is
/// `<VariantName> at campaign`, no source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CampaignError {
    /// A wrapped area carries no bound area identity.
    UnboundArea,
    /// An area key differs from the wrapper's bound area identity.
    AreaMismatch { key: Ulid, bound: Ulid },
    /// An area with this identity is already held.
    DuplicateArea { area: Ulid },
}
impl fmt::Display for CampaignError { /* `<VariantName> at campaign` */ }
impl std::error::Error for CampaignError {}
```

```rust
// crates/crpg-sim/src/operation/context.rs  (added beside Store/StoreSet)
/// One store of the campaign state (ADR-0039 A2.1, A2.6; F0c-1), in field order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CampaignStore {
    /// Campaign-scope variables, keyed by symbolic name.
    Variables,
}
impl CampaignStore {
    /// Every campaign store, in declaration order.
    pub const ALL: [CampaignStore; 1] = [CampaignStore::Variables];
    /// The A2.1 scope of every campaign store.
    pub const fn scope(self) -> Scope {
        match self {
            Self::Variables => Scope::Campaign,
        }
    }
}

/// A handler's declared campaign change set (A1.4); bit `i` is
/// `CampaignStore::ALL[i]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CampaignStoreSet(u32);
impl CampaignStoreSet {
    /// The set that declares no campaign store.
    pub const EMPTY: CampaignStoreSet = CampaignStoreSet(0);
    /// This set plus `store`; idempotent.
    pub const fn with(self, store: CampaignStore) -> CampaignStoreSet;
    /// Whether `store` is in this set.
    pub const fn contains(self, store: CampaignStore) -> bool;
}

impl<'w> OperationContext<'w> {
    /// Area-only context (existing signature and use unchanged).
    pub(crate) fn new(world: &'w mut World, actor: EntityId, target: Option<EntityId>) -> Self;
    /// Context over a staged area world and staged campaign state (T184b).
    pub(crate) fn new_with_campaign(
        world: &'w mut World,
        campaign: &'w mut CampaignState,
        actor: EntityId,
        target: Option<EntityId>,
    ) -> Self;
}
impl OperationContext<'_> {
    /// Reads the staged campaign state; costs one unit. Without a campaign
    /// attached it refuses `Rule("campaign.unavailable")` after spending.
    pub fn read_campaign<R>(
        &mut self,
        read: impl FnOnce(&CampaignState) -> R,
    ) -> Result<R, HandlerRefusal>;
    /// Hands the staged campaign state to `change`; costs one unit. Without a
    /// campaign attached it refuses `Rule("campaign.unavailable")` after
    /// spending. Trusted: step 6 checks the result.
    pub fn stage_campaign<R>(
        &mut self,
        change: impl FnOnce(&mut CampaignState) -> R,
    ) -> Result<R, HandlerRefusal>;
}
```

```rust
// crates/crpg-sim/src/operation/registry.rs
pub struct OperationHandler {
    pub target: TargetRule,
    pub changes: StoreSet,
    /// Every campaign store the run may change (A1.4, A2.3; F0c-1).
    pub campaign_changes: CampaignStoreSet,
    pub precondition: fn(&World, &Operation) -> Result<(), HandlerRefusal>,
    pub run: fn(&mut OperationContext<'_>, &Operation) -> Result<(), HandlerRefusal>,
}
// crate-private:
pub(crate) enum Entry { Combat(CombatVerb), Travel, Handler(OperationHandler) }
// Entry::target_rule: Travel => TargetRule::Forbidden.
```

```rust
// crates/crpg-sim/src/operation/mod.rs
/// The built-in area-travel operation: moves the actor to another held area
/// and returns its new `EntityId` (ADR-0039 A2.4; F0c-1).
pub const AREA_TRAVEL: &str = "area.travel";

pub enum OperationRefusal {
    // ... existing variants unchanged ...
    /// The run changed a campaign store it did not declare (step 6).
    NotAllowedCampaignChange { store: CampaignStore },
}
// step() => 6; name() => "NotAllowedCampaignChange";
// Display => "NotAllowedCampaignChange at operation/6"; source() => None.
```

```rust
// crates/crpg-sim/src/operation/builtins.rs (crate-private)
/// The destination area of an `area.travel` call that passed steps 1–2.
pub(crate) fn travel_destination(operation: &Operation) -> Ulid;
// builtin_table() adds, first (ascending):
// (ActionSignature { action_id: AREA_TRAVEL.to_owned(), parameters: vec![
//     ActionParameter { name: "area".to_owned(), value_type: ValueType::ObjectRef,
//                       required: true } ] }, Entry::Travel)
```

```rust
// crates/crpg-sim/src/history/world.rs (crate-private, explicit imports)
impl HistoryWorld {
    /// Validates and returns the wrapper committed with `world` and `events`,
    /// without mutating `self`; `commit` assigns its result (T184b).
    pub(crate) fn committed(
        &self,
        world: World,
        events: Vec<HistoryEvent>,
        tick: Tick,
    ) -> Result<HistoryWorld, HistoryError>;

    /// Steps 5–7 of `area.travel` on staged clones (T184c): removes `entity`
    /// from `source`, mints it in `destination`, journals `operation` then
    /// `Despawned` in source and `Spawned` in destination, and returns both
    /// validated wrappers plus the new id. Source validates before destination.
    pub(crate) fn staged_transfer(
        source: &HistoryWorld,
        destination: &HistoryWorld,
        entity: EntityId,
        operation: HistoryEvent,
    ) -> Result<(HistoryWorld, HistoryWorld, EntityId), HistoryError>;
}

// crates/crpg-sim/src/history.rs: translate_legacy (currently private, :142)
// widens to pub(crate) so campaign.rs reuses the one translation.
// crates/crpg-sim/src/area.rs: preflight (currently private, :113) widens to
// pub(crate).

// crates/crpg-sim/src/world.rs (crate-private; T184d)
impl World {
    /// A2.6 scope table: every `World` field in declaration order with its
    /// `Store` (`None` for the drained event queue); destructures `World`
    /// with no wildcard.
    pub(crate) fn field_stores(&self) -> [(&'static str, Option<Store>); 16];
    /// Exhaustive destructuring guard called by `area::preflight`; adding a
    /// `World` field fails to compile here until transfer classifies it.
    pub(crate) fn transfer_classified(&self);
}
```

`src/lib.rs` adds `pub mod campaign;` and re-exports:
`pub use campaign::{campaign_hash, Campaign, CampaignApplied, CampaignError, CampaignState};`
and adds `CampaignStore, CampaignStoreSet` to the existing `pub use operation::{…}`
list (`lib.rs:68–72`) and `AREA_TRAVEL` to it. `HistoryWorld::apply_operation`
keeps returning `Applied`; its only new arm is
`Entry::Travel => Err(OperationRefusal::Precondition(HandlerRefusal::Rule("area.no_campaign")))`.

## T184a — `Campaign`, campaign state, hash, restore (`crpg-sim`)

### Interface
`src/campaign.rs` (new) + `src/lib.rs` + the Shared interface items above.
Wire shape (canonical field order; decoded by `Campaign::restore`):

- **Legacy shape**, exactly when `state.is_empty()` and `areas.len() == 1`: the
  single `HistoryWorld` serialized by its own `Serialize` (so bytes equal
  `serde_json::to_vec(&history)` and, for the same finite check,
  `campaign_hash == history_hash`). No campaign key is written.
- **Campaign shape** otherwise: one JSON object with `"campaign"` (the
  `CampaignState`, omitted when empty) then `"areas"` (an array of
  `(area_ulid, HistoryWorld)` pairs ascending by `Ulid`). `Deny_unknown_fields`
  semantics: unknown keys, a missing `areas`, duplicate area keys or a
  non-object all refuse; decode order of fields is free; `Deserialize` accepts
  either shape (private untagged `CampaignWire { History(HistoryWorld),
  Campaign(CampaignRepr) }`) and returns `Campaign::restore`'s error through
  serde.

`Campaign::restore(areas, state)` checks in order: for each `(key, history)` in
ascending key order, `history.world().area()` must be `Some(key)` else
`AreaMismatch { key, bound }` (a wrapper with `area() == None` is
`UnboundArea`); then builds `Campaign`. `DuplicateArea` is `attach_area`'s
error and the decoder's duplicate-key refusal. `Campaign::new()` is empty;
`Default` = `new()`. `with_area` and `attach_area` require bound wrappers.
`campaign_hash` asserts every transform position/velocity in every held area is
finite (`assert!(value.is_finite(), "world state holds only finite floats; see
doc comment")`, same text as `history_hash` at `history.rs:131–133`), then
`blake3::hash(&serde_json::to_vec(campaign).expect(...))`.

### Behaviour
- **A-1 Construction and ownership.** `new()` has empty state and no areas;
  `with_area(h)` is `UnboundArea` if `h.world().area()` is `None`
  (`world.rs:1019–1021`), else holds `{area: h}`; `attach_area(h)` refuses
  `UnboundArea` or `DuplicateArea { area }` and otherwise inserts; every held
  wrapper keeps its own journal. `area`, `area_mut`, `areas` see loaded and
  unloaded areas alike; no area is ever removed by F0c-1.
- **A-2 Variable store.** `CampaignState::new` is empty; `set_variable` inserts
  or replaces and returns the previous value; `remove_variable` returns it;
  `variables()` is ascending by name; `is_empty` is true exactly when the map
  is empty. `DataValue` values keep their exact tagged equality.
- **A-3 Wire and `restore`.** The two wire shapes above; a legacy decode wraps
  the single `HistoryWorld` under its bound `World::area()` and fails
  `UnboundArea` if unbound. A campaign-shape decode rejects unknown keys,
  duplicate area keys and mismatched keys. `restore` validates exactly as
  listed and returns a `Campaign` equal to one built through `with_area` /
  `attach_area` with the same wrappers and state.
- **A-4 `campaign_hash`.** Finite check over all held areas (loaded and
  unloaded); BLAKE3 of canonical `serde_json::to_vec(campaign)`. For empty
  state and one area it equals `history_hash` of that area byte for byte; it
  changes when the state gains/removes a variable or an area is attached; it
  repeats across two identical constructions; non-finite transforms panic
  before hashing.
- **A-5 AT10.** No existing serialized shape changes: `HistoryWorld` and
  `World` fields and serde impls are untouched (`history.rs:101–115`,
  `world.rs:138–166`), `HISTORY_VERSION` remains 4 (`history.rs:66`), no
  `HistoryEvent` or `World` field is added, and an empty-state single-area
  campaign writes the exact `HistoryWorld` bytes and hashes identically. No
  golden, save, `state_hash` or `history_hash` moves.
- **A-6 `CampaignError`.** `Display` is `<VariantName> at campaign`
  (`UnboundArea at campaign`, `AreaMismatch at campaign`,
  `DuplicateArea at campaign`); no source; `Clone + Eq`.

### Tests (`tests/campaign.rs` implementer, `tests/campaign_contract.rs` two keys)
- **A1 `empty_state_single_area_is_the_history_bytes_and_hash`** (A-3, A-4,
  A-5; AT10). Input `h = H(a, 7)` after one `spawn(EntityMeta {})` (spawn
  journals one `Spawned` so the wrapper is non-trivial). Expected:
  `serde_json::to_vec(&Campaign::with_area(h.clone()).unwrap()) ==
  serde_json::to_vec(&h)`; `campaign_hash(&c) == history_hash(&h)`;
  `serde_json::from_slice::<Campaign>(&bytes) == Ok(c)`; `HISTORY_VERSION ==
  4`.
- **A2 `campaign_state_wire_and_accessors`** (A-2, A-3). Input `CampaignState`
  with `"fixture.b" = Text("x")` then `"fixture.a" = Integer(5)`: `!is_empty`,
  `variables()` keys `["fixture.a", "fixture.b"]`, `variable("fixture.a") ==
  Some(&Integer(5))`, `set_variable("fixture.a", Integer(6)) ==
  Some(Integer(5))`, `remove_variable("fixture.b") == Some(Text("x"))`;
  `new()` empty. Campaign built with `restore({a: H(a,7)}, state)` serializes
  in campaign shape with `"campaign"` holding the variables; decoding gives an
  equal `Campaign`; clearing the state back to empty restores the legacy bytes.
- **A3 `restore_validates_area_keys_and_duplicates`** (A-1, A-3). Inputs:
  `with_area(H(a,7))` -> `Ok`; `with_area(HistoryWorld::new(7))` ->
  `Err(UnboundArea)`; `attach_area(H(a,8))` after `a` held ->
  `Err(DuplicateArea { area: a })`; `Campaign::restore` with key `b` holding
  `H(a,7)` -> `Err(AreaMismatch { key: b, bound: a })`; valid two-area restore
  `{a: H(a,7), b: H(b,8)}` -> `Ok`, `areas()` keys `[a, b]`; decoding campaign
  JSON with an unknown key, and with the same area twice in `"areas"`, is
  `Err`.
- **A4 `campaign_hash_covers_state_areas_and_is_finite`** (A-4). Inputs: `c0 =
  with_area(H(a,7))`, `c1 = restore({a: H(a,7)}, state_with_one_variable)`,
  `c2 = restore({a: H(a,7), b: H(b,8)}, empty_state)`, plus a second identical
  `c0'`/`c1'`. Expected `campaign_hash(c0) == campaign_hash(c0')`,
  `campaign_hash(c1) == campaign_hash(c1')`, and `c0`, `c1`, `c2` pairwise
  distinct. A `HistoryWorld` loaded from JSON with `transform.position[1] =
  1e40` (the pattern of `tests/finite_guards.rs:104–120`) wrapped in `Campaign`
  makes `campaign_hash` panic with `only finite floats`.
- **A5 `campaign_error_display`** (A-6). Each variant `to_string()` is
  `<VariantName> at campaign`; `source()` is `None`.

### Owns
- `crates/crpg-sim/src/campaign.rs`
- `crates/crpg-sim/src/lib.rs`
- `crates/crpg-sim/tests/campaign.rs`
- `crates/crpg-sim/tests/campaign_contract.rs`
- `crates/crpg-sim/AGENTS.md`, `docs/architecture/crpg-sim.md` (A2 scope section)

## T184b — staged campaign state through the operation path (`crpg-sim`)

### Interface
Shared interface additions to `operation/context.rs`, `operation/registry.rs`,
`operation/mod.rs`, `campaign.rs`, `history/world.rs`, `history.rs`.
`HistoryWorld::commit` (`history/world.rs:767–844`) is split into the pure
`committed(&self, world, events, tick) -> Result<HistoryWorld, HistoryError>`
(the existing checks, version upgrade `:828–839`, `Journal::append`) and
`commit` which does `let next = self.committed(...)?; *self = next; Ok(())`.
`Campaign::apply_operation(area, registry, operation)`:
1. `registry.check(operation)?` (steps 1–2, `registry.rs:194–221`).
2. If `self.areas.get(&area)` is `None`:
   `Precondition(HandlerRefusal::Rule("area.unknown"))`.
3. `Entry::Combat`: call `self.area_mut(area).unwrap().apply_operation(registry,
   operation)` (repeats the read-only `check`; returns `Applied` unchanged) and
   map to `CampaignApplied::Area(applied)`; campaign state untouched.
4. `Entry::Handler(handler)`: run `(handler.precondition)(area_history.world(),
   operation)` on the live area world; clone the area `World` and `CampaignState`;
   build `OperationContext::new_with_campaign(&mut staged_world,
   &mut staged_state, operation.actor, operation.target)`; run
   `(handler.run)(&mut context, operation)`; if `context.exhausted()` return
   `Budget`; map run refusal to `Run`; check
   `area_history.world().undeclared_change(&staged_world, handler.changes)` ->
   `NotAllowedChange { store }`; then
   `self.state.undeclared_change(&staged_state, handler.campaign_changes)` ->
   `NotAllowedCampaignChange { store }`; drain `staged_world.events_mut()`
   (`history/apply.rs:81`), build `HistoryEvent::Operation { id, actor,
   target, call }` then `translate_legacy` for each drained event (order of
   `history/apply.rs:84–92`), and validate
   `area_history.committed(staged_world, events, tick)` -> `Commit(error)`.
   Only after that succeeds replace the area wrapper and `self.state`; return
   `CampaignApplied::Area(Applied::Done)`.
5. `Entry::Travel` is T184c's arm.

`HistoryWorld::apply_operation` is unchanged except the new `Entry::Travel`
arm; handlers with `campaign_changes` called there still run, and a call to
`read_campaign`/`stage_campaign` refuses `Rule("campaign.unavailable")`
(Reading 11 lists the nine literal edits).

### Behaviour
- **B-1 `CampaignStore` and `CampaignStoreSet`.** `CampaignStore::ALL ==
  [Variables]`; `scope()` is `Scope::Campaign`; `CampaignStoreSet::EMPTY` is
  default; `with` sets one bit idempotently and `contains` reports exactly the
  set store, each bit safe for `u32`.
- **B-2 Handler declaration.** `OperationHandler.campaign_changes` is the
  declared campaign change set; `OperationHandler { target, changes,
  campaign_changes: CampaignStoreSet::EMPTY, precondition, run }` behaves
  byte-for-byte as today (Reading 11's nine literals).
- **B-3 Context campaign access.** `read_campaign` and `stage_campaign` charge
  one unit of `MAX_OPERATION_UNITS`, refuse `Budget` without running the
  closure when none is left (sticky `exhausted`, `context.rs:207–218`), and
  on a context without a campaign charge one unit and refuse
  `Rule("campaign.unavailable")`. `read_campaign` sees the staged state;
  `stage_campaign` mutates only the staged state.
- **B-4 Campaign operation path.** Steps 1, 2 and 4–7 in the order of the
  Interface; a run's consequence events journal after its `Operation`
  envelope; the area wrapper's version upgrades to 4 on an `Operation` event
  exactly as `history/apply.rs:93` does; a successful handler returns
  `CampaignApplied::Area(Applied::Done)`.
- **B-5 Combat built-ins.** `Entry::Combat` through `Campaign::apply_operation`
  yields `CampaignApplied::Area(Applied::Combat(..))` and identical area bytes,
  journal and hash to `HistoryWorld::apply_operation`; campaign state unchanged.
- **B-6 AT26 atomic rollback.** A refusal at any step (1, 2, 4, 5, area rule,
  budget, step 6 area or campaign, step 7 commit) changes neither the area
  wrapper's bytes/hash/journal/version nor the campaign state's bytes/hash/
  `campaign_hash`; nothing is published before step 7 succeeds.
- **B-7 AT10 for operations.** A handler that never touches campaign state
  applied through `Campaign::apply_operation` gives the same area wrapper
  bytes, journal events and hashes as the same handler applied through
  `HistoryWorld::apply_operation`, and the result campaign's `campaign_hash`
  stays equal to the area's `history_hash` while state is empty.
- **B-8 Campaign undeclared change.** `CampaignState::undeclared_change`
  iterates `CampaignStore::ALL` in order, skips declared stores, compares
  `self.variables != staged.variables` for `Variables` with no wildcard, and
  returns the first undeclared differing store.

### Tests (`tests/campaign_ops.rs` implementer, `tests/campaign_ops_contract.rs` two keys)
Shared helpers in each file: `handler(changes, campaign_changes, run)` building
an `OperationHandler` with `TargetRule::Forbidden` and an accepting
precondition; `reg(id, handler)`; `op(id, actor)`; `area_campaign(a)` =
`Campaign::with_area(H(a, 7))` with actor spawned through `area_mut(a)`.
- **B1 `campaign_store_set_bits`** (B-1). `CampaignStore::ALL ==
  [CampaignStore::Variables]`; `scope() == Scope::Campaign`; `EMPTY`
  contains none; `EMPTY.with(Variables)` contains `Variables`, `with` is
  idempotent, `CampaignStoreSet::default() == EMPTY`.
- **B2 `staged_campaign_change_commits_with_the_area`** (B-2, B-4). Handler
  declares `changes = EMPTY.with(Store::Quests)` and
  `campaign_changes = EMPTY.with(CampaignStore::Variables)`, runs
  `ctx.stage(|w| w.set_quest_state(q(), u(801)))` and
  `ctx.stage_campaign(|s| s.set_variable("fixture.a", DataValue::Integer(5)))`.
  Expected `apply_operation(a, &reg, &op)` = `Ok(CampaignApplied::Area(
  Applied::Done))`; area world quest state = `Some(u(801))`; campaign
  `variable("fixture.a") == Some(&Integer(5))`; the area's last envelope is
  `HistoryEvent::Operation { id, actor, target: None, call }` followed by no
  legacy events; `area(a).unwrap().version() == 4`.
- **B3 `context_campaign_methods_cost_one_unit`** (B-3). Unit test in
  `src/operation/tests.rs` and integration through a handler that calls
  `read_campaign` and `stage_campaign` once each: `units_left` drops by one
  each; with budget exhausted both return `Err(HandlerRefusal::Budget)` and
  mark `exhausted`; through a `HistoryWorld` (no campaign attached) a handler
  calling `stage_campaign` returns `OperationRefusal::Run(HandlerRefusal::Rule(
  "campaign.unavailable"))` and commits nothing.
- **B4 `combat_operations_through_campaign_match_history_world`** (B-5, B-7).
  Start a fixture encounter in `H(a, 7)`, wrap in `Campaign::with_area`, run
  `OperationRegistry::builtins()` `combat.end_turn` via
  `Campaign::apply_operation(a, …)` and via `HistoryWorld::apply_operation` on
  an equal copy: result `CampaignApplied::Area(Applied::Combat(..))` equals
  the direct result; `campaign_hash == history_hash`; area bytes equal.
- **B5 `at26_undeclared_campaign_change_leaves_both_byte_identical`** (B-6;
  AT26). Handler stages `ctx.stage(|w| w.set_quest_state(q(), u(801)))` (area
  `Quests`) and `ctx.stage_campaign(|s| s.set_variable("fixture.a",
  DataValue::Integer(5)))`, declares `changes = EMPTY.with(Store::Quests)` and
  `campaign_changes = EMPTY` (covers both changes). Input snapshot `(bytes of
  campaign, campaign_hash, bytes of H(a,7), history_hash of H(a,7))`. Expected
  refusal `Err(OperationRefusal::NotAllowedCampaignChange { store:
  CampaignStore::Variables })`, `step() == 6`, `to_string() ==
  "NotAllowedCampaignChange at operation/6"`, snapshot equal, `variable(...) ==
  None`, quest state `None`; the mirrored case declaring campaign but not area
  gives `NotAllowedChange { store: Store::Quests }` and the same unchanged
  snapshot.
- **B6 `at26_commit_refusal_leaves_area_and_campaign_byte_identical`** (B-6).
  A campaign whose area journal holds `MAX_HISTORY_EVENTS` envelopes (fill
  via `area_mut(a).spawn` until limit); a handler declaring both stores and
  staging a quest change plus a campaign variable set returns
  `Err(OperationRefusal::Commit(HistoryError::EventLimit))`, step 7; snapshot
  of campaign bytes, `campaign_hash`, area `history_hash`, area `pending_len`
  and variable `None` all equal before/after.
- **B7 `handler_without_campaign_effect_matches_history_world`** (B-7; AT10).
  Same handler (only `Store::Tick`? use `ctx.stage(|w|
  w.set_quest_state(q(), u(801)))` with `Quests` declared) applied through
  `Campaign::apply_operation(a, …)` and through `HistoryWorld::apply_operation`
  on equal `H(a, 7)`: area bytes, journal payloads, `history_hash` equal;
  `campaign_hash` of the campaign equals that `history_hash`.
- **B8 `campaign_undeclared_change_is_exhaustive`** (B-8). Unit test in
  `src/campaign/tests.rs`: `CampaignState` equal vs different variables;
  `undeclared_change` returns `None` for equal or declared `Variables`, and
  `Some(CampaignStore::Variables)` for a changed variable with
  `CampaignStoreSet::EMPTY`; the match in `CampaignStore`/`Variables` has no
  wildcard (compile guard, T184d).

### Owns
- `crates/crpg-sim/src/campaign.rs` (apply path)
- `crates/crpg-sim/src/operation/context.rs`
- `crates/crpg-sim/src/operation/registry.rs`
- `crates/crpg-sim/src/operation/mod.rs`
- `crates/crpg-sim/src/operation/builtins.rs` (the `campaign_changes` line only)
- `crates/crpg-sim/src/history/world.rs` (`committed` split)
- `crates/crpg-sim/src/history.rs` (`translate_legacy` visibility)
- `crates/crpg-sim/src/lib.rs` (re-exports)
- `crates/crpg-sim/src/operation/tests.rs`, `src/campaign/tests.rs`
- the nine `OperationHandler` literal sites of Reading 11 (+1 line each)
- `crates/crpg-sim/tests/campaign_ops.rs`
- `crates/crpg-sim/tests/campaign_ops_contract.rs`
- `crates/crpg-sim/AGENTS.md`, `docs/architecture/crpg-sim.md`

## T184c — `area.travel` built-in and unloaded areas (`crpg-sim`)

### Interface
`AREA_TRAVEL`, `Entry::Travel`, `HistoryWorld::staged_transfer`,
`area::preflight` visibility, `Campaign::apply_operation` travel arm, and the
signature row in `builtin_table` from the Shared interface.

`area.travel` call: `Operation { id: AREA_TRAVEL, actor: traveller,
target: None, args: { "area": DataValue::ObjectRef(destination_area) } }`.
Step 4 preconditions, in order, map to `OperationRefusal::Precondition(
HandlerRefusal::Rule(reason))`:

| Order | Check | Reason id |
|---|---|---|
| 1 | source area arg is a held area (`Campaign::apply_operation` check) | `area.unknown` |
| 2 | destination area is held | `area.unknown_destination` |
| 3–11 | `area::preflight(source.world(), destination.world(), actor)` (`area.rs:113–159`), each `AreaError` variant mapped one-for-one | `area.unbound_source`, `area.unbound_destination`, `area.same_area`, `area.absent_entity`, `area.combat_participant`, `area.scheduled_entity`, `area.invalid_transform`, `area.placement_in_use`, `area.script_state` |

Step 5 constructs `operation = HistoryEvent::Operation { id:
AREA_TRAVEL.to_owned(), actor, target: None, call }` and calls
`HistoryWorld::staged_transfer(source, destination, actor, operation)`. Inside
it: copy `EntityMeta`, optional `Transform`, optional `CreatureState` and
optional `Mover::without_route()` from source's world (as `area.rs:225–235`);
clone both worlds; `despawn_tracked(actor)` on the source world (preflight
excludes combatants/timeline, so its only legacy event is `Despawned`);
`spawn` on the destination world, insert transform/creature, `write_mirror`
then insert mover (as `area.rs:242–250`); drain legacy events; source tick
and destination tick; validate source wrapper with `source.committed(source_world,
[Operation, Despawned], source_tick)` first; then destination wrapper with
`destination.committed(destination_world, [Spawned], destination_tick)`;
return `(new_source, new_destination, new_id)`. A commit error from either is
`OperationRefusal::Commit(HistoryError)`; source is checked first. On success
`Campaign` replaces both wrappers (other areas and campaign state untouched)
and returns `Ok(CampaignApplied::Travel(new_id))`.

### Behaviour
- **C-1 Built-in table and signature.** `AREA_TRAVEL == "area.travel"`;
  `builtin_table` starts with its row, entries still ascending;
  `OperationRegistry::builtins()` contains it; signature is
  `ActionSignature { action_id: "area.travel", parameters: [ActionParameter {
  name: "area", value_type: ValueType::ObjectRef, required: true }] }`; target
  rule `Forbidden`; game ids under `area.` remain `EngineNamespace`
  (`registry.rs:113–120`). `the_table_is_ascending_and_complete` lists
  `[AREA_TRAVEL, COMBAT_END_TURN, COMBAT_STOP, COMBAT_USE_ABILITY, REST_TAKE]`.
- **C-2 Preconditions.** The table above in that exact order, read-only on the
  live campaign; an absent or wrongly typed `area` argument is refused at step
  2 (`Arguments` / `Target`) before `travel_destination` runs (it may panic
  only after steps 1–2, like `CombatVerb::action`, `builtins.rs:55–57`).
- **C-3 Staged transfer and journals.** Source area journal receives
  `[Operation, Despawned { entity: actor }]` in one commit; destination
  journal receives `[Spawned { entity: new_id }]` in one commit; new id is live
  in destination and absent from source; source keeps its other entities, RNG,
  interners, tick and combat state; destination keeps its state; copied
  transform/creature/mover match `transfer_history_entity`'s copy; source
  wrapper `version` upgrades to 4 if below, destination's is unchanged;
  `Operation.actor` is resolved in the source area and `call` is the
  registry's canonical text.
- **C-4 Atomic refusals.** Any step 4 refusal leaves the campaign bytes,
  `campaign_hash` and every area's bytes/`history_hash`/journal/version
  unchanged; a step 7 source or destination `HistoryError` leaves all of them
  unchanged too (both wrappers are validated on clones before either is
  published).
- **C-5 Results.** `Campaign::apply_operation` returns
  `CampaignApplied::Area(Applied)` for non-travel operations and
  `CampaignApplied::Travel(EntityId)` for travel; the existing `Applied` enum
  and its `HistoryWorld::apply_operation` callers are unchanged.
- **C-6 `HistoryWorld` cannot travel.** `HistoryWorld::apply_operation` on
  `area.travel` returns
  `Err(OperationRefusal::Precondition(HandlerRefusal::Rule("area.no_campaign")))`
  at step 4 and commits nothing; `HistoryWorld::apply_operation`'s other paths
  are byte-identical to today.
- **C-7 Unloaded areas kept; AT9a (variable half).** Travel removes the actor
  from source and adds it to destination, but source stays in `Campaign.areas`
  with its full `HistoryWorld` state/journal; checkpointing the campaign and
  restoring it preserves every area and the campaign variable; reading the
  variable after restore returns it, of course, and the source area's entities
  are still there; reloading source is just `area(a)`; the restored campaign's
  hash repeats across runs and differs from a control that never set the
  variable.
- **C-8 Existing transfer unchanged.** `transfer_history_entity` and
  `transfer_entity` keep their code and errors; `preflight` only widens
  visibility (and gains the T184d dead classification call).

### Tests (`tests/campaign_travel.rs` implementer, `tests/campaign_travel_contract.rs` two keys)
Helpers: `two_area_campaign()` = `Campaign::with_area(H(a, 7))` then
`attach_area(H(b, 8))`; spawn actor `x` in area `a` through
`area_mut(a).spawn(EntityMeta {})` (bound-to-world transform/record cases added
per test); `handler`/`reg`/`op` as in T184b; `travel(actor, destination)` is
`op_new(AREA_TRAVEL, actor, None, [("area", DataValue::ObjectRef(destination))])`.
- **C1 `area_travel_is_the_first_builtin`** (C-1). `AREA_TRAVEL ==
  "area.travel"`; `builtin_table` ids equal `[AREA_TRAVEL, COMBAT_END_TURN,
  COMBAT_STOP, COMBAT_USE_ABILITY, REST_TAKE]`; builtins signature is the one
  required ObjectRef `area`; `admit` on a target-bearing call returns
  `Target`; a call with no args or an Integer `area` returns `Arguments`.
- **C2 `area_travel_moves_the_actor_and_journals_both_areas`** (C-3, C-5).
  `two_area_campaign()`, actor `x` in `a` with a transform and a creature
  record; capture `source_hash`, `dest_before`, `state_before`. Expected
  `apply_operation(a, &builtins(), &travel(x, b))` = `Ok(CampaignApplied::
  Travel(new_id))`; `area(a).world().contains(x)` false and `area(b)` contains
  `new_id` true; destination transform and record equal source's; source
  payloads from last two sequences are `[Operation { id: "area.travel", actor:
  x, target: None, call: oracle }, Despawned { entity: x }]`; destination last
  payload is `Spawned { entity: new_id }`; `area(a).version() == 4`;
  `area(b).version() == 1`; campaign state unchanged; `campaign_hash` changed
  from before.
- **C3 `travel_refusals_keep_every_area_byte_identical`** (C-2, C-4). Cases
  with snapshot = `(serde_json::to_vec(&campaign), campaign_hash, area a
  history_hash, area b history_hash, pending lengths, versions)`:
  unknown source area passed to `apply_operation` ->
  `Precondition(Rule("area.unknown"))`; unknown destination ->
  `area.unknown_destination`; same area (`b` = `a`) -> `area.same_area`;
  absent actor -> `area.absent_entity`; actor holding a combatant ->
  `area.combat_participant`; actor on timeline -> `area.scheduled_entity`;
  non-finite transform -> `area.invalid_transform`; destination already holds
  a record with the same placement -> `area.placement_in_use`; actor holding a
  `ScriptContinuation` or open dialogue -> `area.script_state` (the last two
  are the A2.4 sentence). For each: exact refusal, `step() == 4`, snapshot
  equal.
- **C4 `travel_commit_refusal_leaves_both_areas_byte_identical`** (C-4). Fill
  source's journal to `MAX_HISTORY_EVENTS`; travel -> `Commit(EventLimit)`
  (step 7), snapshot equal; separately fill destination's journal and expect
  `Commit(EventLimit)` with snapshot equal (kills a source-only rollback).
- **C5 `history_world_refuses_travel`** (C-6). `HistoryWorld::new(7)` with
  spawn actor; `apply_operation(&builtins(), &travel(x, b))` ->
  `Err(Precondition(Rule("area.no_campaign")))`, step 4, wrapper bytes and
  `history_hash` equal before; all existing `Applied`-only tests still compile
  unchanged.
- **C6 `at9a_variable_survives_travel_unload_restore`** (C-7; AT9a variable
  half). Input: `two_area_campaign()`; register handler setting
  `"fixture.flag" = Integer(1)` with `campaign_changes =
  EMPTY.with(CampaignStore::Variables)`; apply it in area `a` (returns
  `Area(Done)`); spawn `x` in `a`, travel `x` to `b` (returns `Travel(new_id)`);
  serialize campaign to checkpoint bytes `C`; decode `restored =
  serde_json::from_slice::<Campaign>(&C).unwrap()` and also
  `Campaign::restore(areas_map, state)` equals `restored`. Expected:
  `restored.variable("fixture.flag") == Some(&Integer(1))`;
  `restored.areas()` contains both `a` and `b`; `restored.area(a)` still
  contains `x` and `restored.area(b)` contains `new_id`; a control campaign
  without the variable set has a different `campaign_hash`; a second identical
  run has the same `campaign_hash`. The restored campaign's area `a` journal
  still has its `Operation`/`Spawned`/`Despawned` envelopes.

### Owns
- `crates/crpg-sim/src/operation/mod.rs` (`AREA_TRAVEL`)
- `crates/crpg-sim/src/operation/builtins.rs` (travel row + `travel_destination`)
- `crates/crpg-sim/src/operation/registry.rs` (`Entry::Travel` arm)
- `crates/crpg-sim/src/operation/tests.rs` (table test)
- `crates/crpg-sim/src/history/world.rs` (`staged_transfer`)
- `crates/crpg-sim/src/history/apply.rs` (`Entry::Travel` refusal arm)
- `crates/crpg-sim/src/area.rs` (`preflight` visibility only)
- `crates/crpg-sim/src/campaign.rs` (travel arm)
- `crates/crpg-sim/src/lib.rs` (`AREA_TRAVEL` re-export)
- `crates/crpg-sim/tests/operation_rest_contract.rs` (builtin count line)
- `crates/crpg-sim/tests/campaign_travel.rs`
- `crates/crpg-sim/tests/campaign_travel_contract.rs`
- `crates/crpg-sim/AGENTS.md`, `docs/architecture/crpg-sim.md`

## T184d — scope exhaustiveness (`crpg-sim`, tests + small guards)

### Interface
`World::field_stores`, `World::transfer_classified`,
`CampaignState::field_stores`, `CampaignState::undeclared_change` from the
Shared interface. `World::script_only_change` (`world.rs:1453–1482`) is
rewritten to destructure `World` with no `..` (behavior identical);
`area::preflight` (`area.rs:113–159`) calls `source.transfer_classified()` and
`destination.transfer_classified()` first (returns `()`, no branch).

### Behaviour
- **D-1 `World::field_stores`.** Destructures `World` in field declaration
  order (`entities, transforms, timeline, events, rng, tick, combatants,
  combat, interners, area, creatures, movers, nav, continuations, dialogues,
  quests`) with no wildcard and returns all 16 names paired with `Some(Store::X)`
  for each field and `None` for the drained event queue `events`. Every
  `Some` store appears once in `Store::ALL` order and `Store::scope` is
  unchanged (`context.rs:47–83`).
- **D-2 `script_only_change`.** Same compared set and answer as today (`world.rs
  :1446–1482`), with a no-wildcard destructure of `self` and `staged`; a new
  `World` field fails to compile here until classified.
- **D-3 Transfer preflight.** `World::transfer_classified` destructures every
  `World` field with no wildcard; `preflight` calls it, changes no check or
  order (`area.rs:113–159`), and a new field fails to compile there.
- **D-4 Campaign state classification.** `CampaignState::field_stores`
  destructures `CampaignState` with no wildcard and returns
  `[("variables", CampaignStore::Variables)]`; `CampaignStore::ALL` equals
  those stores in order; `CampaignState::undeclared_change` compares each
  `CampaignStore` variant with no wildcard.
- **D-5 AT11 proof.** Adding any `World` or `CampaignState` field without
  updating these destructures is a compile error (E0027 missing field in
  pattern); the tables and source guard in Tests keep the mapping honest.

### Tests (`tests/scope_exhaustiveness.rs`, plus unit tests)
`tests/scope_exhaustiveness.rs` uses only the public `Store`/`CampaignStore`
scope surface and a source read of `src/world.rs` / `src/campaign.rs` with
`std::fs` (as `tests/source_walk.rs:4` does):
- **D1 `at11_world_fields_are_classified_in_order`** (D-1, D-5; AT11). Unit
  test in `src/world/tests.rs`: `World::new(1).field_stores()` names exactly
  `["entities", "transforms", "timeline", "events", "rng", "tick",
  "combatants", "combat", "interners", "area", "creatures", "movers", "nav",
  "continuations", "dialogues", "quests"]`; each `Some(store)` is the expected
  store for that field; `"events"` is `None`; the `Some` values in order equal
  `Store::ALL`; each `store.scope()` is today's scope (Area except Timeline,
  Combatants, Combat = Encounter and Quests = Campaign).
- **D2 `at11_campaign_state_fields_are_classified`** (D-4, D-5; AT11). Unit
  test in `src/campaign/tests.rs`: `CampaignState::default().field_stores() ==
  [("variables", CampaignStore::Variables)]`; `CampaignStore::ALL ==
  [CampaignStore::Variables]`; `Variables.scope() == Scope::Campaign`;
  `undeclared_change` returns `None` for equal states, `None` when `Variables`
  is declared and different, `Some(Variables)` when identical declaration is
  absent.
- **D3 `at11_destructuring_has_no_wildcard`** (D-1–D-5; AT11). Reads
  `src/world.rs` and `src/campaign.rs`: the destructuring blocks in
  `script_only_change`, `field_stores`, `transfer_classified` and
  `CampaignState::field_stores` exist and contain no `..`; each `World` block
  names all 16 fields and the campaign block names `variables` (fails if
  someone adds a `..` to silence a future field error).
- **D4 `script_batch_and_transfer_behaviour_unchanged`** (D-2, D-3). Existing
  `tests/script_batch.rs`, `tests/script_batch_contract.rs`,
  `tests/interest_facts.rs` and `tests/creature_contract.rs` pass unedited;
  this test re-runs the `script_only_change` fixture pair (unchanged vs
  transform-changed) and the preflight order cases through the public API,
  expecting today's answers.

### Owns
- `crates/crpg-sim/src/world.rs` (`field_stores`, `transfer_classified`,
  `script_only_change` destructure only)
- `crates/crpg-sim/src/area.rs` (`transfer_classified` calls)
- `crates/crpg-sim/src/campaign.rs` (`field_stores`, `undeclared_change`)
- `crates/crpg-sim/src/world/tests.rs`, `src/campaign/tests.rs`
- `crates/crpg-sim/tests/scope_exhaustiveness.rs`
- `crates/crpg-sim/AGENTS.md`, `docs/architecture/crpg-sim.md`

## Errors

| Value | Display | Notes |
|---|---|---|
| `CampaignError::{UnboundArea, AreaMismatch, DuplicateArea}` | `<VariantName> at campaign`, no fields | restore/decode errors; no source |
| `OperationRefusal::NotAllowedCampaignChange { store }` | `NotAllowedCampaignChange at operation/6` | step 6; no source; existing `NotAllowedChange` text unchanged |
| `HandlerRefusal::Rule("campaign.unavailable")` | `Rule at operation: campaign.unavailable` | campaign context method on a `HistoryWorld`-only context (step 5) |
| `HandlerRefusal::Rule("area.*")` / `area.unknown_destination` | `Rule at operation: <reason>` | `area.travel` step 4 reasons of T184c's table; existing `AreaError` texts unchanged |
| `HandlerRefusal::Rule("area.no_campaign")` | `Rule at operation: area.no_campaign` | `area.travel` through `HistoryWorld::apply_operation` |
| everything else | unchanged | no `CombatError`, `HistoryError`, `HistoryEvent`, `RegistryError`, `AreaError`, `Spawn` or diagnostic change |

## What must not change

- Every golden under `crates/crpg-sim/tests/goldens/` and
  `crates/crpg-testkit/goldens/`, byte for byte, after every part; every
  `state_hash`, `history_hash` and replay of a world/campaign with no
  campaign-scope state; `HISTORY_VERSION == 4`.
- `World`'s fields/serde/validated load (`world.rs:72–166, :168–977`),
  `HistoryWorld`'s fields/decoder/`commit` bytes (`history.rs:101–115`,
  `history/de.rs:1076–1204`, `history/world.rs:767–844`), `HistoryEvent`'s
  enum and T8 guard (`history/tests.rs:1266–1302`; no new
  `serde_json::to_` under `src/history/`), `Store`/`StoreSet`'s 15 variants and
  scopes and `world/tests.rs::every_store_is_compared` (`world/tests.rs:122–173`),
  `tests/operation_registry.rs:473–513` and
  `tests/operation_registry_contract.rs:588–646` (unchanged in T184a–T184d;
  adding `AREA_TRAVEL` does change `OperationRegistry::builtins()` identity
  (`operation/registry.rs:143–151, :161–169`), and only the two builtin-list
  lines of Reading 11 move).
- `transfer_entity` and `transfer_history_entity` signatures/behaviour;
  `run_systems` order (`tick.rs:64–73`); `World::script_only_change`'s answer;
  all refusal orders except the explicitly added arms.
- Existing tests unedited except the nine `OperationHandler` literal lines of
  Reading 11, `operation/tests.rs:57–66`, and
  `tests/operation_rest_contract.rs:729–737`. Any other failing or edited
  existing test is a stop-and-report.
- No dependency added in any crate; no `HashMap`/`HashSet`; no `f32`/`f64`
  (only existing spatial `f32` in `Transform`); `crpg-sim` stays I/O-free;
  `#![forbid(unsafe_code)]`, `#![warn(missing_docs)]`.

## Definition of done

**Part gate**, after each of T184a, T184b, T184c, T184d:
```
cargo fmt --all
cargo clippy -p crpg-sim --all-targets --locked -- -D warnings
cargo test -p crpg-sim --locked
git diff --exit-code <base> -- crates/crpg-sim/tests/goldens crates/crpg-testkit/goldens
python tools/lint/deps.py
python tools/lint/determinism.py
python -m unittest discover -s tools/lint -p "test_*.py"
git diff --check
```
**Final gate** after T184d:
```
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo clippy -p crpg-godot --features engine --all-targets --locked -- -D warnings
git diff --exit-code <base> -- crates/crpg-sim/tests/goldens crates/crpg-testkit/goldens
python tools/lint/deps.py
python tools/lint/determinism.py
python -m unittest discover -s tools/lint -p "test_*.py"
git diff --check
```
After the batch, `git diff --name-only <base>` lists only the Owns files of
the four parts (plus the shared docs).

Documentation (signed, per AGENTS.md rule; part owner in parentheses):
- `docs/architecture/crpg-sim.md`: new "Campaign (F0c-1)" section (what
  `Campaign` owns, area selection, staged joint commit, travel, `restore`,
  hash); update the history/scopes notes only for `CampaignStore`.
- `crates/crpg-sim/AGENTS.md`: Public API gains `Campaign`, `CampaignState`,
  `CampaignError`, `CampaignApplied`, `campaign_hash`, `CampaignStore`,
  `CampaignStoreSet`, `AREA_TRAVEL`, `OperationHandler.campaign_changes`,
  `OperationContext::{read_campaign, stage_campaign}`,
  `OperationRefusal::NotAllowedCampaignChange`; Known traps add: no campaign
  state in `World`; `Campaign::apply_operation` is the only joint writer of
  area+campaign (alongside `HistoryWorld::commit`); new `World` or
  `CampaignState` field must join the exhaustive destructures (AT11);
  `area.travel` source commit order and rule ids; `Campaign` legacy wire shape
  when empty-state single area; T8 guard not extended because `campaign.rs` is
  outside `src/history/`.

## Out of scope

- Any host/server/godot/client change (F0f, F11, F0l): replacing `Host`'s
  `history: HistoryWorld` (`host.rs:1058`), checkpoint/save section layout
  (`checkpoint.rs:107–172`, `save.rs:165–262`), `authority_hash`
  (`host.rs:1220–1222`), control/grant re-keying on travel, capture stream
  across travel.
- Quest storage move (`World.quests` stays; F0c-2a/F0c-2d), legacy quest
  relocation in `Campaign::restore`, faction standing, party roster, campaign
  clock, kept one-shot outcomes (later A2 rows).
- `var.set`/`var.is` and declared-type checks (F4): T184b only exposes the
  store and staging; no authored `VarDecl` table lookup, no new `Operation`.
- Area variables (F4), multiple loaded areas at once (F11), area loading from
  content, client area change.
- Golden re-baseline (none is expected), any `crpg-data` edit (the
  `campaign variables have no store yet` rows in `crpg-data/src/runnable.rs
  :152–172` are updated by the manager/another task), any ADR edit.

## Open questions for the architect

Each item states the options and the pick this draft makes.

1. **Loaded-area model in `Campaign`.** (a) `areas: BTreeMap<Ulid,
   HistoryWorld>` + explicit `area` argument to `apply_operation` (pick);
   (b) `loaded: Option<HistoryWorld>` + `unloaded: BTreeMap<...>` with
   `load_area`/`unload_area` and `apply_operation` on the loaded area;
   (c) `loaded: Option<Ulid>` + all areas map. Pick (a): ADR A2.3 says
   Campaign holds the area HistoryWorlds, has no loaded-area authority, and a
   loaded slot would complicate AT10's hash equality.
2. **`Campaign::apply_operation` signature.** (a) `(area: Ulid, registry,
   operation)` (pick, matching Q1); (b) `(registry, operation)` on the loaded
   area (if (b)/(c) is chosen above).
3. **Campaign wire shape.** (a) Legacy `HistoryWorld` bytes when
   `state.is_empty() && areas.len() == 1`, otherwise campaign object with
   optional `"campaign"` and `"areas"` (pick; gives AT10 bytes/hash identity
   by construction); (b) always a campaign object and `campaign_hash`
   special-cases single-area empty state to call `history_hash`; (c) a wrapper
   with `"history"` + `"campaign"` where `"campaign"` is omitted when empty.
   Within (a): `"areas"` as array of `(ULID, HistoryWorld)` pairs ascending
   (pick) or JSON object keyed by ULID text.
4. **Bound-area requirement.** (a) `Campaign` requires every wrapper bound
   (`UnboundArea`); a legacy unbound `HistoryWorld` cannot be wrapped until
   F0f/F0l binds it (pick, clean `restore` key check); (b) allow a single
   unbound wrapper as the lone area (needed if old host tests use
   `HistoryWorld::new(seed)` at `host.rs:1113` unchanged).
5. **Variable store key/value.** (a) `BTreeMap<String, DataValue>` keyed by
   authored name, no sim-side declaration check (pick; matches `VarDecl.name`
   and `crpg-sim/src/continuation.rs:11–12`); (b) an ordered `Vec<(String,
   DataValue)>` keeping insertion order (no gain); (c) a typed wrapper
   `CampaignValue` (more code, no ADR need). No size cap is added in F0c-1
   (authored names/values are bounded by `crpg-data` content limits and
   operation call bytes; a campaign save cap is F0f/T022's).
6. **Store classification and refusal shape.** (a) separate `CampaignStore` /
   `CampaignStoreSet`, new `OperationHandler.campaign_changes` field (9
   literal edits), new `OperationRefusal::NotAllowedCampaignChange` (pick;
   keeps `Store` = one per World field and A2.6's two destructuring targets);
   (b) add `Store::CampaignVariables` as a 16th `Store` and widen
   `StoreSet` from `u16` to `u32` (`StoreSet` at `context.rs:99`; makes
   `World::undeclared_change`'s match carry a non-World field and changes the
   15-store pins); (c) keep `NotAllowedChange { store: Store }` but unify
   `Store` with an enum wrapper (breaks ~20 existing matches).
7. **Step-6 order when both area and campaign change are undeclared.** (a)
   area first (`NotAllowedChange`), then campaign
   (`NotAllowedCampaignChange`) (pick; preserves today's first refusal for
   existing handlers); (b) campaign first.
8. **Travel result type.** (a) new `CampaignApplied { Area(Applied),
   Travel(EntityId) }` (pick; leaves `Applied` and
   `crates/crpg-server/src/host/operation.rs:68–79` untouched); (b) add
   `Applied::Travel(EntityId)` and a companion one-line server arm (out of
   this row's crate column; makes `Campaign::apply_operation` return
   `Applied`).
9. **`area.travel` refusal vocabulary.** (a) `HandlerRefusal::Rule` reason ids
   in T184c's table (pick; no new public enum variant, matches `rest.take`'s
   style at `builtins.rs:124–132`); (b) add `HandlerRefusal::Area(AreaError)`
   (preserves exact `AreaError` but widens `HandlerRefusal` and changes its
   `Display`/`source`); (c) map `AreaError` to one generic reason id (loses
   precedence detail in tests).
10. **`area.travel` signature details.** (a) one required
    `ObjectRef` argument named `"area"`, `TargetRule::Forbidden`, actor =
    traveller, destination must already be held (pick); (b) parameter name
    `"to"`/`"destination"`; (c) allow target to name destination area (target
    is an `EntityId`, so this draft rejects it).
11. **Travel journal placement and version.** (a) source journal gets
    `Operation` then `Despawned`, destination gets `Spawned`; source upgrades
    to v4, destination keeps its version (pick; ADR A2.3 puts the `Operation`
    in the actor's area's journal in the same commit); (b) no `Operation`
    envelope for travel (loses replay record of the operation); (c) journal
    `Operation` in both areas (adds a second v4 event not in A1.6's one
    envelope per operation).
12. **Direct variable mutation API.** (a) mutations only through
    `Campaign::apply_operation` (`stage_campaign`) and `restore`; `Campaign`
    exposes immutable state getters only (pick; preserves one authoritative
    path); (b) add `Campaign::set_variable`/`remove_variable` typed
    zero-event methods (like `World::set_quest_state`, `world.rs:1394–1413`)
    for hosts/CLI before F4.
13. **Hash name and coverage.** (a) `pub fn campaign_hash(&Campaign) ->
    [u8; 32]`, BLAKE3 over canonical serialized bytes, finite check over all
    held areas, no exclusions; equality with `history_hash` by legacy bytes
    (pick); (b) `Campaign::hash()` method; (c) hash state and each area
    separately under a tagged framing (more robust to wire change but breaks
    byte identity with `history_hash` unless special-cased).
14. **Precondition campaign access for later `var.set`.** (a) F0c-1 leaves
    `OperationHandler.precondition: fn(&World, &Operation)` unchanged and
    adds no campaign-aware precondition (pick; AT26 needs only run/step 6);
    (b) add an optional `campaign_precondition: Option<fn(&World,
    &CampaignState, &Operation) -> Result<(), HandlerRefusal>>` field now
    (another 9-literal sweep); (c) widen the existing function pointer (breaks
    all existing handler functions and test helpers). F4 needs a decision;
    ADR A2.2 (`:816–818`) requires `var.set`'s step-4 type check.
15. **Per-area host access.** (a) `Campaign::area_mut(area) -> Option<&mut
    HistoryWorld>` (pick; gives F0f the host's per-area typed calls such as
    `tick` without a `&mut World` escape, and does not bypass campaign
    atomicity because those are area-only methods); (b) only immutable
    `area()` plus a delegation method per needed call in F0f's contract.
16. **`Campaign::restore` signature and F0c-2d hook.** (a)
    `restore(areas: BTreeMap<Ulid, HistoryWorld>, state: CampaignState) ->
    Result<Campaign, CampaignError>`; `Deserialize` calls it; F0c-2d adds the
    legacy `quests` relocation inside it (pick); (b) take a public
    `CampaignParts` struct; (c) take a `Campaign` wire struct.
17. **`Campaign` wire decode strictness.** (a) unknown keys/missing `areas`/
    duplicate area keys refused, field order free, area pairs emitted
    ascending (pick); (b) require area pairs strictly ascending on input and
    refuse unsorted, like `Hostility` (`tasks/T183.md` Reading 7). Note
    `serde_json` duplicate JSON object keys in a derived map would silently
    collapse, hence the array-of-pairs form.
18. **`OperationContext` campaign-unavailable policy.** (a) spend one unit
    first, then `Rule("campaign.unavailable")` on a `HistoryWorld` context
    (pick; preserves sticky-budget order of `read`/`stage`,
    `context.rs:207–218`); (b) refuse before spending; (c) refuse handlers
    with non-empty `campaign_changes` at step 4 of
    `HistoryWorld::apply_operation` (this draft lets them run and fail only if
    they call campaign methods).
19. **AT11 mechanism and `World::field_stores`.** (a) production exhaustive
    destructuring in `script_only_change`, `field_stores`,
    `transfer_classified` (called by `preflight`), `CampaignState::field_stores`
    (pick; compile-time E0027 for a new field, with a source-walk test against
    `..`); (b) tests-only destructuring/test functions; (c) a `compile_fail`
    doctest (cannot add a private field to `World` from an external doctest).
    `events` is classified `None` (drained queue, not a store) — alternative
    is to give it a `Scope`/pseudo-store, which would change the 15-store pins.
20. **Should `World::undeclared_change` learn about campaign stores?** This
    draft keeps it World-only and puts `CampaignState::undeclared_change`
    beside it in T184d; alternative is one shared function over both enums.
21. **Operation `area` argument unknown refusal step.** (a) `Campaign::
    apply_operation` returns step-4 `Precondition(Rule("area.unknown"))` for an
    unknown area argument (pick; `area` is campaign context, not part of the
    operation grammar); (b) introduce a typed `OperationRefusal` step-4/other
    variant or a `Result<..., CampaignError>` before steps 1–2 (would let a
    caller-owned area id fail before grammar checks).

## Agent log

- 2026-12-24 (UTC) · opencode-go/deepseek-v4.1-flash + T184-draft-a · Wrote the blind F0c-1 contract draft from ADR-0039 A2.1–A2.6 and AT9a/AT10/AT11/AT26 with the fact pack at 4909986a, choosing an additive `Campaign` beside `World` (no schema bump), a legacy-compatible wire/hash for empty single-area campaigns, joint staged commit of area+campaign state, a `CampaignApplied::Travel(EntityId)` `area.travel` built-in keeping `Applied` unchanged, and exhaustive-destructuring scope tests.
