# F0c-1 draft B: the `Campaign` object (ADR-0039 row F0c-1) — blind contract draft

Draft for the architect's adjudication against a second, independent blind
draft. Base commit `4909986a`; every `file:line` below was checked at that
commit (no source file differs from `a0802f2e`, the fact pack's base:
`git diff a0802f2e..4909986a --name-only` lists only the fact pack itself).
Facts follow `docs/reviews/F0c-1-campaign-facts.md`; where this draft goes
beyond the fact pack, the code was re-read. Notation: `u(n)` is
`Ulid::from_u128(n)`. Paths without a crate prefix are under `crates/crpg-sim/`.
Where I am unsure, the fork is in "Open questions for the architect".

## Task
Give `crpg-sim` the spec's `Campaign` object (ADR-0039 A2.3): one value
holding the campaign-scope state — the campaign-variable store first
(A2.2, A2.7; quests stay in `World`) — and every area's `HistoryWorld`,
kept loaded or unloaded (A2.4). Campaign state is staged and committed with
the actor's area through T182's operation path, so a refused operation leaves
both byte-identical (AT26). `Campaign::restore` rebuilds a campaign from its
persisted parts. `area.travel` is the travel built-in over the T027a
transfer, returning the traveller's new `EntityId` (A2.4). Scope
exhaustiveness destructures make an unclassified `World` or campaign field
fail to build (A2.6, AT11). A campaign with no campaign-scope state keeps
every golden, save and authority hash byte-identical (AT10), and the history
schema does not change.

Scope note: the ADR row's cell is `crpg-sim` and five of six parts are. The
sixth (`Applied::Travel`) forces a one-arm compile fix in `crpg-server`
(Reading 5); it is modelled on T183's companion-unit pattern and is flagged
for the architect (Open question 1).

## Parts
| Part | Crate | Scope | Proves | Two keys |
|---|---|---|---|---|
| T184a | `crpg-sim` | `Campaign`, `CampaignState`, `CampaignVars`, `CampaignError`, `campaign_hash`, area insertion and accessors | AT10 (hash half) | yes: `tests/campaign_contract.rs` |
| T184b | `crpg-sim` | `Store::Vars`; campaign staging in `OperationContext`; `Campaign::apply_operation` over T182's path; `HistoryWorld::apply_operation` holds no campaign | AT26 | yes: `tests/campaign_ops_contract.rs` |
| T184c | `crpg-sim` | `Campaign::restore` and the `Campaign` serde shape (the future save's campaign section) | AT10 (save half), AT9a reload | yes: `tests/campaign_restore_contract.rs` |
| T184d | `crpg-sim` | `area.travel` (`AREA_TRAVEL`, `Entry::Travel`, `TRAVEL_CHANGES`, `Applied::Travel`, `HandlerRefusal::Travel`) over `transfer_history_entity` | AT9a (variable half), A2.4 | yes: `tests/campaign_travel_contract.rs` |
| T184s | `crpg-server` | companion: one match arm in `host/operation.rs` for `Applied::Travel` | build; travel inert on today's host | no: the build and one refusal pin are its keys |
| T184e | `crpg-sim` | scope exhaustiveness: no-wildcard destructures of `World` and the campaign state in `script_only_change`, the transfer preflight and the scope-table test | AT11 | no: its compilation is the key |

Order: T184a, T184b, T184c, T184d **and T184s as one unit** (T184d breaks
`crpg-server`'s build until the arm lands, Reading 5), then T184e; one commit
each. T184e lands last so the destructures are written once, over the final
field set; nothing before it may ship a field without its `Store` entry.

Routing (`docs/AGENT_TEAM_PLAN.md` §4.2): one implementer run per part; each
two-keys module is written by a second model of another family from the
Shared interface and that part's Tests section alone. A reviewer reviews
T184b and T184d (the two that change behaviour) and one fix round each.

## Readings

1. **What F0c-1 owns.** A2.3's `Campaign` in `crpg-sim`: the campaign-scope
   state (the variable store first) and the area `HistoryWorld`s; the
   staged-commit path over T182's machinery (A2.3 "Atomicity"); `restore`
   (A2.4); `area.travel` (A2.4); the scope-exhaustiveness forcing (A2.6).
   Not owned: quest storage (stays `World.quests`, `world.rs:126`; the move
   is F0c-2a–d), `var.set`/`var.is` and the declared-type check (F4, A2.2),
   faction standing, the party roster, the campaign clock and kept one-shot
   outcomes (A2.1's later rows), the host's save section and its
   `authority_hash` switch (F0f, A2.5), and the host's re-keying of the
   traveller's grants (A2.4; AT9c is F11's).

2. **Where `Campaign` lives and what it owns.** New module
   `src/campaign.rs`, re-exported at `src/lib.rs:23`'s module list and
   the `:39-81` re-export blocks. It owns `CampaignState` (campaign-scope state:
   `vars: CampaignVars` today; every later campaign-scope field joins here,
   never in `World`, A2.3) and `Campaign { state, areas }`, where `areas`
   maps each area ULID to its `HistoryWorld`, "each with its own journal"
   (A2.3). The container **never drops an area**: travel leaves the source
   wrapper in place and an unload is not a deletion — "unloaded areas kept"
   is the invariant that `areas` only grows over a campaign's life (modulo
   `restore`, which rebuilds from the save). Loaded-ness is not modelled in
   the sim: A2.3's "the first step may hold exactly one loaded area" is the
   host's working set (F0f/F11), so F11 needs no `crpg-sim` change (Open
   question 2). The `Campaign` holds no clock, no I/O and no lookup of
   authored ids (`continuation.rs:11-12` still holds: the sim never resolves
   a name against `crpg-data` content).

3. **AT10 and the history schema: no version bump.** Campaign state is never
   a `World` field (A2.3), so `World`, `WorldRepr`, `state_hash`,
   `HistoryWorld`, `history_hash` and every golden are untouched (fact pack
   §7's goldens all hash `World`/`HistoryWorld` values). No `HistoryEvent`
   variant is added: travel journals `Operation`, `Despawned` and `Spawned`,
   all existing (`Operation` is already the v4 event, `history.rs:66`);
   the wrapper shape does not change, so `HISTORY_VERSION` stays 4 and the
   eleven `== 4` pins (`crates/crpg-sim/AGENTS.md` "Known traps", T182a) are
   unedited. The save's campaign section (A2.5 "absent when campaign state
   is empty") is `crpg-server`'s checkpoint shape (F0f); what F0c-1 pins is
   (a) `Campaign`'s own serialized `state` key is absent when empty and
   (b) `campaign_hash` reduces exactly (Reading 4). Tick order is untouched
   (nothing campaign-scoped runs in `run_systems`, `tick.rs:60-73`).

4. **The hash formula.** `campaign_hash(campaign) -> [u8; 32]` mirrors
   `history_hash` (`history.rs:117-139`): BLAKE3 over a canonical byte
   stream — `serde_json::to_vec(&campaign.state)` **only when the state is
   non-empty** (absence-compatibility, A2.5), then `serde_json::to_vec` of
   each area's wrapper in ascending area-ULID order — after asserting every
   wrapper transform is finite, as `history_hash` does (`history.rs:128-135`)
   and `state_hash` does (`hash.rs:30-45`). For empty state and exactly one
   held area this is byte-identical to `history_hash` of that wrapper:
   BLAKE3 streaming over one chunk equals its one-shot hash, so AT10's
   "authority hash byte-identical" (A2.5's "when campaign state is empty and
   one area is held") holds by construction, not by a special case. Multi-
   area and non-empty-state cases are unambiguous despite the unframed
   concatenation: compact `serde_json` output never contains the two bytes
   `}{`, so no single component's serialization can straddle a component
   seam and two different component lists hash different byte strings.
   (`history_hash`'s bytes are `serde_json::to_vec` of the wrapper
   (`history.rs:136-138`); `campaign_hash` streams the same bytes.)

5. **Travel journals its `Operation` envelope, and today's host cannot run
   it.** A1.6 decides it: "A non-combat operation journals one additive
   `HistoryEvent::Operation`", in the actor's area's journal, in the same
   commit as the area changes (A2.3). So `area.travel` commits `Operation`
   then the drained `Despawned` in the source wrapper and `Spawned` in the
   destination wrapper, and publishes both wrappers together or neither —
   `transfer_history_entity`'s own discipline (`area.rs:219-254`,
   "any failure publishes neither wrapper") with one `Operation` envelope
   committed to the staged source first. The alternative (verbatim
   `transfer_history_entity`, no `Operation` envelope — the combat-built-in
   precedent of `history/apply.rs:105`) is Open question 3. `area.travel`
   joins `builtin_table` (`operation/builtins.rs:147`), so
   `OperationRegistry::builtins()` (used by `Host::assemble`,
   `crpg-server/src/host.rs:1130-1134`) admits it from peers at steps 1–2;
   it is nevertheless inert on today's host because `Host::enter_operation`
   runs `HistoryWorld::apply_operation` (`crpg-server/src/host/operation.rs:68`),
   and the one-wrapper entry refuses `area.travel` (`area.travel.no_campaign`):
   it holds no destination. The refusal is step 4 and commits nothing. The
   host half (re-keying control/disclosure/fact grants "in the same commit as
   the transfer", A2.4) is F11's and removes that gate.

   **The one cross-crate edit.** `Applied` gains `Travel { from, to, entity }`
   so the built-in "returns the new `EntityId` in its result" (A2.4). The
   match in `crpg-server/src/host/operation.rs:68-79` has no wildcard arm, so
   the variant fails that crate's build until one arm is added — the T183
   companion pattern (`tasks/T183.md` "Parts", six one-line companions as one
   unit with T183a). T184s is that arm: it maps `Ok(Applied::Travel { .. })`
   to the same step-4 refusal the bare entry gives, which is unreachable
   today and stays behaviour-neutral. Root `AGENTS.md` says "One task = one
   crate"; I read "task" as one implementer run (one part), as T183's unit
   does, but the architect should confirm (Open question 1).

6. **How AT11 makes an unclassified field fail to build.** A2.6 names the
   sites: `script_only_change`, the transfer preflight and the scope table.
   From T184e on, each destructures `World` — and the scope table also
   `CampaignState` and `Campaign` — with a struct pattern and **no `..`**, so
   a new field is E0027 ("pattern does not mention field `x`") until it is
   listed at every site, and each site groups fields under their `Scope`
   heading, so the edit that silences the compiler is the classification
   edit. The scope table additionally `match`es `Store` with no wildcard,
   asserting `store.scope()` per group and `Store::ALL` completeness, so a
   new `Store` variant without an `ALL` slot or a scope fails the build too
   (`scope()` is already wildcard-free, `operation/context.rs:67-83`).
   Destructuring across modules needs the fields visible in the crate:
   `World`'s and `CampaignState`'s fields become `pub(crate)` (the public
   surface is unchanged; the `compile_fail` doctests pin the no-`&mut World`
   rule and are unaffected). Alternatives (a `WorldFields` view type, or
   tests-only destructures) are Open question 7.

7. **Values and bounds.** The store holds `crpg_data::DataValue`
   (`crpg-data/src/types.rs:163-190`) — the same tagged value `Operation.args`
   uses (`operation/mod.rs:50-58`) — in a `BTreeMap<String, DataValue>`
   (root `AGENTS.md`: no `HashMap`/`HashSet` in `crpg-sim`; `DataValue` is
   `Eq` and float-free, its `Fixed` arm being `Fx16_16`). The store resolves
   no authored id and checks no declared type (A2.2: that is `var.set`'s
   precondition, F4). `CampaignVars::set` and `Campaign::restore` do enforce
   A2.7's value bounds — the existing call bounds `MAX_ACTION_VALUE_DEPTH`,
   `MAX_ACTION_VALUE_NODES`, `MAX_ACTION_VALUE_STRING_BYTES`
   (`crpg-data/src/action_signatures.rs:45,47,49`) and `MAX_ACTION_ID_BYTES`
   for the name (`:39`) — so a save cannot hold what a call cannot carry
   (Open question 12).

8. **`restore` rebuilds from validated parts.** `Campaign::restore(state,
   areas)` is the one constructor from persisted pieces (mirroring
   `Host::restore`, "rebuilds a host from validated checkpoint parts",
   `crpg-server/src/host.rs:1168-1187`): it refuses, never normalizes, in a
   pinned order — the pair list strictly ascending by area ULID
   (`CampaignError::AreaOrder`), every wrapper bound (`UnboundArea`), every
   key equal to its wrapper's `world().area()` (`AreaMismatch`), then the
   state's variable bounds (`VarBounds`) — and collects the areas into the
   ordered map. `Deserialize` for `Campaign` decodes a `deny_unknown_fields`
   repr and ends in `restore`, so a decoded campaign is always validated
   (as `World`'s `Deserialize` is, `world.rs:168-977`). F0c-2d's legacy
   `quests` relocation extends `restore`; the input shape it will need is
   Open question 14.

## Shared interface
Everything new or changed, by file. Nothing else public is added, removed or
re-typed.

```rust
// crates/crpg-sim/src/campaign.rs (new)
use crpg_core::Ulid;
use crpg_data::DataValue;
use serde::{Deserialize, Serialize};

/// The campaign-variable store (ADR-0039 A2.2, A2.7): tagged values by
/// symbolic name, ascending by name. It resolves no authored id and checks
/// no declared type (A2.2); values are bounded as call values are (A2.7).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CampaignVars(BTreeMap<String, DataValue>);

impl CampaignVars {
    /// The empty store.
    pub fn new() -> Self;
    /// The variable's value, if set.
    pub fn get(&self, name: &str) -> Option<&DataValue>;
    /// Whether `name` is set.
    pub fn contains(&self, name: &str) -> bool;
    /// How many variables are set.
    pub fn len(&self) -> usize;
    /// Whether no variable is set.
    pub fn is_empty(&self) -> bool;
    /// Every variable, ascending by name.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &DataValue)> + '_;
}

/// The campaign-scope state (ADR-0039 A2.1): the campaign variables first.
/// A new campaign-scope field joins this struct, the scope table and the
/// destructures in one change (A2.6); never `World`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CampaignState {
    /// The campaign variables (A2.2); absent from the bytes when empty.
    #[serde(default, skip_serializing_if = "CampaignVars::is_empty")]
    pub(crate) vars: CampaignVars,
}

impl CampaignState {
    /// Whether the state holds no campaign-scope content.
    pub fn is_empty(&self) -> bool;
    /// The variable `name`'s value, if set.
    pub fn var(&self, name: &str) -> Option<&DataValue>;
    /// The variable store.
    pub fn vars(&self) -> &CampaignVars;
    /// Sets `name` to `value`, returning the replaced value; the A2.7 bounds
    /// are checked first (`CampaignError::VarBounds`).
    pub fn set_var(&mut self, name: String, value: DataValue)
        -> Result<Option<DataValue>, CampaignError>;
    /// Removes `name`, returning its value.
    pub fn remove_var(&mut self, name: &str) -> Option<DataValue>;
    /// The first store of `Store::ALL` that `declared` does not hold and
    /// whose field differs (`Store::Vars` today); `None` when declared.
    pub(crate) fn undeclared_change(&self, staged: &Self, declared: StoreSet) -> Option<Store>;
}

/// Why a campaign rebuild or a variable write refused (A2.4, A2.5, A2.7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CampaignError {
    /// The areas are not strictly ascending by area ULID.
    AreaOrder,
    /// A wrapper carries no bound area identity.
    UnboundArea {
        /// The key the wrapper was filed under.
        area: Ulid,
    },
    /// The pair's key disagrees with the wrapper's bound area.
    AreaMismatch {
        /// The key the wrapper was filed under.
        key: Ulid,
        /// The wrapper's own bound area.
        area: Ulid,
    },
    /// The area is already held.
    DuplicateArea {
        /// The duplicated area.
        area: Ulid,
    },
    /// A variable name or value exceeds the A2.7 bounds.
    VarBounds {
        /// The offending variable name.
        name: String,
    },
}

/// One `Campaign` (ADR-0039 A2.3): the campaign-scope state plus every area's
/// `HistoryWorld`, loaded or kept unloaded (A2.4). Areas are only ever added
/// to a live campaign; a wrapper is never dropped.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Campaign {
    /// The campaign-scope state.
    state: CampaignState,
    /// Every area's wrapper, ascending by area ULID.
    areas: BTreeMap<Ulid, HistoryWorld>,
}

impl Campaign {
    /// A campaign holding `state` and no areas.
    pub fn new(state: CampaignState) -> Self;
    /// Adds one area's wrapper (A2.4 keeps it for the whole campaign).
    /// Refuses a duplicate, an unbound wrapper or a key that disagrees with
    /// the wrapper's bound area, in that order.
    pub fn insert_area(&mut self, area: Ulid, world: HistoryWorld) -> Result<(), CampaignError>;
    /// The campaign-scope state (read-only: writes are staged by operations
    /// or made when constructing; there is no `&mut CampaignState` escape).
    pub fn state(&self) -> &CampaignState;
    /// The area's wrapper, loaded or unloaded.
    pub fn area(&self, area: Ulid) -> Option<&HistoryWorld>;
    /// The area's wrapper for its typed mutations (`tick`, encounters, …).
    pub fn area_mut(&mut self, area: Ulid) -> Option<&mut HistoryWorld>;
    /// Every area, ascending by ULID.
    pub fn areas(&self) -> impl Iterator<Item = (Ulid, &HistoryWorld)> + '_;
    /// A1.3 steps 1, 2 and 4–7 for one operation on `area`'s wrapper
    /// (T184b; `area.travel` at T184d). A refusal commits nothing.
    pub fn apply_operation(
        &mut self,
        area: Ulid,
        registry: &OperationRegistry,
        operation: &Operation,
    ) -> Result<Applied, OperationRefusal>;
    /// Rebuilds a campaign from its persisted parts (A2.4, A2.5; T184c):
    /// validates in the pinned order (Reading 8) and holds every area.
    pub fn restore(
        state: CampaignState,
        areas: impl IntoIterator<Item = (Ulid, HistoryWorld)>,
    ) -> Result<Campaign, CampaignError>;
}

impl<'de> Deserialize<'de> for Campaign { /* CampaignRepr + restore */ }

/// BLAKE3 over the campaign's canonical state and wrappers (ADR-0039 A2.5):
/// the state's JSON only when non-empty, then each wrapper's JSON in
/// ascending area order, transforms asserted finite first. Empty state and
/// one held area gives exactly `history_hash` of that wrapper (Reading 4).
pub fn campaign_hash(campaign: &Campaign) -> [u8; 32];
```

```rust
// crates/crpg-sim/src/lib.rs — beside `pub mod area;` (:23) and the
// re-export blocks (:39-81)
pub mod campaign;
pub use campaign::{campaign_hash, Campaign, CampaignError, CampaignState, CampaignVars};
```

```rust
// crates/crpg-sim/src/operation/context.rs
// `Store` (:12-43) gains one last variant; `Store::ALL` (:47-63) is now 16
// wide; `scope()` (:67-83) gains its arm. Bit `i` is still `Store::ALL[i]`
// (`StoreSet(u16)`, :97-114), so every existing set is unchanged.
pub enum Store {
    /* the fifteen existing variants unchanged, then */
    /// The campaign variables (A2.2). Not a `World` field: compared by
    /// `CampaignState::undeclared_change`.
    Vars,
}

impl Store {
    pub const ALL: [Store; 16] = [ /* the fifteen, then */ Store::Vars ];

    pub const fn scope(self) -> Scope {
        match self {
            Self::Quests | Self::Vars => Scope::Campaign,
            Self::Timeline | Self::Combatants | Self::Combat => Scope::Encounter,
            /* the Area arm unchanged */
        }
    }
}

impl<'w> OperationContext<'w> {
    /// A fresh context over the staged world and the caller's staged
    /// campaign state (T184b); `campaign` is `None` on a wrapper that holds
    /// no campaign.
    pub(crate) fn new(
        world: &'w mut World,
        campaign: Option<&'w mut CampaignState>,
        actor: EntityId,
        target: Option<EntityId>,
    ) -> Self;

    /// Reads the staged campaign state; costs one unit, as `read` does.
    /// Refused as `Rule("campaign.absent")`, without running and without
    /// spending a unit, when the entry holds no campaign.
    pub fn read_campaign<R>(
        &mut self,
        read: impl FnOnce(&CampaignState) -> R,
    ) -> Result<R, HandlerRefusal>;

    /// Hands the staged campaign state to `change`; costs one unit, as
    /// `stage` does. Refused exactly as `read_campaign`.
    pub fn stage_campaign<R>(
        &mut self,
        change: impl FnOnce(&mut CampaignState) -> R,
    ) -> Result<R, HandlerRefusal>;
}
```

```rust
// crates/crpg-sim/src/operation/mod.rs
// `Applied` (:73-79) gains a last variant; `HandlerRefusal` (:82-87) too.
pub enum Applied {
    /// A combat built-in: `perform_action`'s value (T182d).
    Combat(Option<ActionOutcome>),
    /// Any other operation; it journaled one `HistoryEvent::Operation`.
    Done,
    /// `area.travel` (A2.4): the traveller moved to another area of the
    /// campaign under a fresh destination identity (ADR-0020).
    Travel {
        /// The area travelled from (the actor's).
        from: Ulid,
        /// The area travelled to.
        to: Ulid,
        /// The traveller's fresh identity in `to`.
        entity: EntityId,
    },
}

pub enum HandlerRefusal {
    /// A combat built-in's refusal: today's error, unchanged.
    Combat(CombatError),
    /// A rule refusal with its namespaced reason id, e.g. `rest.in_encounter`.
    Rule(&'static str),
    /// A context call past the unit budget.
    Budget,
    /// `area.travel`'s transfer refusal (T184d), the `AreaError` unchanged.
    Travel(AreaError),
}

/// The built-in travel operation (ADR-0039 A2.4, F0c-1).
pub const AREA_TRAVEL: &str = "area.travel";
```

```rust
// crates/crpg-sim/src/operation/builtins.rs — beside `COMBAT_CHANGES`
// (:34-39) and `builtin_table` (:147-183)
/// Every store `area.travel` writes in either wrapper (T184d).
pub(crate) const TRAVEL_CHANGES: StoreSet = StoreSet::EMPTY
    .with(Store::Entities)
    .with(Store::Transforms)
    .with(Store::Creatures)
    .with(Store::Movers);

// `builtin_table()` gains its first row (ascending by id, `area.travel`
// precedes `combat.end_turn`):
//   (ActionSignature {
//       action_id: AREA_TRAVEL.to_owned(),
//       parameters: vec![ActionParameter {
//           name: DESTINATION.to_owned(),      // "to"
//           value_type: ValueType::ObjectRef,  // the destination area ULID
//           required: true,
//       }],
//   }, Entry::Travel),
```

```rust
// crates/crpg-sim/src/operation/registry.rs — `Entry` (:55-60) gains a variant
pub(crate) enum Entry {
    Combat(CombatVerb),
    Handler(OperationHandler),
    /// `area.travel`: a fixed change set over two wrappers (T184d).
    Travel,
}
```

```rust
// crates/crpg-sim/src/history/apply.rs
impl HistoryWorld {
    /// (T182c's doc, unchanged) A1.3 steps 1, 2 and 4–7 for one operation,
    /// with **no** campaign: `OperationContext::read_campaign`/
    /// `stage_campaign` refuse `campaign.absent` and every run that reached
    /// one is a step-5 refusal (T184b). Every existing handler is unchanged.
    pub fn apply_operation(
        &mut self,
        registry: &OperationRegistry,
        operation: &Operation,
    ) -> Result<Applied, OperationRefusal>;

    /// The shared steps 1–7 over one wrapper and the caller's staged
    /// campaign state (T184b). The staged state is published only inside
    /// the same `commit` that publishes the staged world; a refusal at any
    /// step leaves the wrapper and the state byte-identical (AT26).
    pub(crate) fn apply_checked(
        &mut self,
        entry: &Entry,
        call: &str,
        operation: &Operation,
        campaign: Option<&mut CampaignState>,
    ) -> Result<Applied, OperationRefusal>;

    /// `area.travel` (T184d): steps 4–7 across `self` (the actor's wrapper)
    /// and `destination`, over `transfer_history_entity`'s preflight and
    /// copy semantics; the source journals `Operation` then `Despawned`, the
    /// destination `Spawned`, and both wrappers publish together or neither.
    fn apply_travel(
        &mut self,
        call: &str,
        destination: &mut HistoryWorld,
        operation: &Operation,
    ) -> Result<Applied, OperationRefusal>;
}
```

```rust
// crates/crpg-sim/src/world.rs
impl World {
    /// (doc extended) The first store of `Store::ALL` that `declared` does
    /// not hold and whose field differs. `Store::Vars` is not a `World`
    /// field and is answered `false` here; the joint check also asks
    /// `CampaignState::undeclared_change`, and `Vars` is last in `Store::ALL`
    /// so the two answers merge in `Store::ALL` order (T184b).
    pub(crate) fn undeclared_change(&self, staged: &World, declared: StoreSet) -> Option<Store>;
    // the match (:1492-1513) gains `Store::Vars => false`.
}
// Every `World` field (:72-127) becomes `pub(crate)` (T184e), for the A2.6
// destructures only; the public surface is unchanged.
```

```rust
// crates/crpg-sim/src/area.rs
// `preflight` (:113-159) widens `fn` -> `pub(crate) fn` (T184d, so the
// campaign entry can run it read-only at step 4) and destructures both
// worlds exhaustively (T184e). `transfer_entity` (:176-209) and
// `transfer_history_entity` (:219-254) keep their signatures and semantics.
```

```rust
// crates/crpg-server/src/host/operation.rs (T184s, the one companion line)
// inside the match at :68-79:
            Ok(Applied::Travel { .. }) => Err(OperationRejection::Sim(
                OperationRefusal::Precondition(HandlerRefusal::Rule("area.travel.no_campaign")),
            )),
```

## T184a — the `Campaign` type and the campaign-variable store (`crpg-sim`)
### Interface
The Shared interface's `src/campaign.rs` items for `CampaignVars`,
`CampaignState`, `CampaignError`, `Campaign` (`new`, `insert_area`, `state`,
`area`, `area_mut`, `areas`) and `campaign_hash`; `src/lib.rs`'s module and
re-export. `Campaign::apply_operation` and `restore` arrive in T184b/T184c
and are not part of this part's build; `Campaign` derives `Serialize` only
at T184c (this part needs none — `campaign_hash` streams the wrappers and
the state directly).

### Behaviour
- **A-1 The store.** `CampaignVars` is a `BTreeMap<String, DataValue>`;
  iteration and serialization are in ascending name order (root `AGENTS.md`:
  ordered containers only). `get`/`contains`/`remove_var` are exact-name
  lookups; there is no normalization of names and no aliasing.
- **A-2 Bounds (A2.7).** `set_var` refuses `CampaignError::VarBounds` when
  the name exceeds `MAX_ACTION_ID_BYTES` (128, `crpg-data/src/action_signatures.rs:39`),
  or the value exceeds `MAX_ACTION_VALUE_DEPTH` (32, `:45`),
  `MAX_ACTION_VALUE_NODES` (4096, `:47`) or `MAX_ACTION_VALUE_STRING_BYTES`
  (4096, `:49`, every `Text` and every map key); depth counts the root as 1
  and nodes count every `DataValue` in the tree. A refused write changes
  nothing. Bounds are checked before insertion and are the same in
  `restore` (T184c).
- **A-3 Areas.** `insert_area` refuses `DuplicateArea` (the key is held),
  then `UnboundArea` (`world().area()` is `None`), then `AreaMismatch` (the
  key differs from the wrapper's bound area). It changes nothing on a
  refusal. There is no removal: an unloaded area stays (A2.4). `area`,
  `area_mut` and `areas` read the map in ascending ULID order; `area_mut` is
  the host's door to the wrapper's typed methods and is never a `&mut World`
  escape (the `compile_fail` doctests at `history/world.rs:180-187` are
  about `HistoryWorld` and stand).
- **A-4 The hash (AT10).** As Reading 4. `campaign_hash` asserts finiteness
  of every transform of every wrapper before hashing and panics on a
  non-finite value exactly as `history_hash` does (`history.rs:124-126`);
  there are no exclusions. With empty state and one held area it equals
  `history_hash` of that wrapper **byte for byte**. Setting one variable
  moves it; two campaigns built by equal operation sequences have equal
  hashes (determinism is ADR-0009's exact-build scope).
- **A-5 No escape.** `Campaign` exposes no `&mut CampaignState` and no
  `&mut World`; campaign-state writes happen when constructing
  (`CampaignState::set_var` on a value being built), through
  `OperationContext::stage_campaign` (T184b) and, later, through the
  page-side staged-state type (F0c-2a). An unjournaled direct write would
  break replay's re-derivation rule (A2.3), so the type does not offer one.
- **A-6 Errors.** `CampaignError`'s `Display` is `<VariantName> at
  campaign/<site>` with sites `restore`, `insert` and `vars`; `std::error::Error`
  has no `source`. Texts are in the Errors table.

### Tests
Files `tests/campaign.rs` (implementer) and `tests/campaign_contract.rs`
(two keys). `w1`, `w2` are `HistoryWorld::new_in_area(7, u(1))` and
`new_in_area(7, u(2))` unless stated.

- **A1 `the_store_reads_writes_and_removes_by_name`** (A-1). Empty state:
  `var("pkg.flag") == None`. `set_var("pkg.flag", DataValue::Bool(true))` is
  `Ok(None)`; `var` is `Some(&Bool(true))`. Setting `Integer(7)` is
  `Ok(Some(Bool(true)))`. `remove_var("pkg.flag")` is `Some(Integer(7))` and
  `is_empty()`. Setting `"b"` then `"a"` and calling `iter()` yields `a`,
  then `b`. Input: direct state construction; expected: as written.
- **A2 `the_store_refuses_out_of_bound_values`** (A-2). Each input expected
  `Err(CampaignError::VarBounds { name })` and unchanged state: a name of
  129 bytes; `Text` of 4097 bytes; a `List` nested 33 deep; a `List` of
  4097 nodes; a `Map` whose key is 4097 bytes. Each boundary input expected
  `Ok`: a name of 128 bytes, `Text` of 4096 bytes, a `List` nested 32 deep,
  a `List` of 4096 nodes, a `Map` with a 4096-byte key.
- **A3 `insert_area_refuses_duplicates_mismatches_and_unbound_wrappers`**
  (A-3). `Campaign::new(CampaignState::default())` then `insert_area(u(1),
  w1)` is `Ok`; repeating it is `Err(DuplicateArea { area: u(1) })`;
  `insert_area(u(2), w1)` is `Err(AreaMismatch { key: u(2), area: u(1) })`;
  `insert_area(u(3), HistoryWorld::new(7))` is `Err(UnboundArea {
  area: u(3) })`. After the `Ok`, `area(u(1))` is `Some`, `area(u(9))` is
  `None`, and `areas()` yields one pair. Every refusal leaves the campaign
  equal to its earlier value (`==`).
- **A4 `an_empty_campaign_hash_is_todays_history_hash`** (AT10, A-4). Build
  `w1` with one spawned entity and one tick; wrap it alone with empty state.
  Expected: `campaign_hash(&c) == history_hash(&w1)` (equal `[u8; 32]`),
  and `serde_json::to_vec(&w1)` is exactly the byte stream `campaign_hash`
  consumed (re-derived by the test's own concatenation). Control: the same
  campaign after `set_var("pkg.x", Integer(1))` has a different hash; two
  independently built copies have equal hashes.
- **A5 `the_hash_covers_every_area_in_ascending_order`** (A-4). A campaign
  with `u(1)`, `u(2)` (in that insertion order) and one built in the reverse
  insertion order hash equal to each other, and differ from either
  single-area hash; empty-state serialization is not involved (T184c).

### Owns
- crates/crpg-sim/src/campaign.rs
- crates/crpg-sim/src/lib.rs
- crates/crpg-sim/tests/campaign.rs
- crates/crpg-sim/tests/campaign_contract.rs
- crates/crpg-sim/AGENTS.md and docs/architecture/crpg-sim.md (a new
  "Campaign and campaign state (T184)" section, signed)

## T184b — staged campaign state committed with the area (`crpg-sim`)
### Interface
The Shared interface's `Store::Vars`, `Store::ALL`/`scope()` changes,
`OperationContext::{new, read_campaign, stage_campaign}`,
`CampaignState::undeclared_change`, `Campaign::apply_operation` and
`HistoryWorld::{apply_operation, apply_checked}`.

### Behaviour
- **B-1 One vocabulary.** `Store::Vars` is the 16th store and the last bit
  of `StoreSet(u16)` (`context.rs:99,107,112`); it appends after `Quests`,
  so bits 0..=15 keep their meaning and every existing `StoreSet` constant is
  unchanged. `scope()` classifies it `Scope::Campaign` beside `Quests`. A
  17th store must widen `StoreSet` (F4's area variables are that 17th).
- **B-2 Staging.** `Campaign::apply_operation(area, registry, operation)`
  resolves the named area's wrapper (`Precondition(Rule("campaign.unknown_area"))`
  at step 4 when absent; step 4 because the campaign holding the actor's area
  is a live-state precondition) and runs the shared `apply_checked` with
  `Some(&mut self.state)`. The run clones the campaign state before the
  handler sees it (`OperationContext` holds the clone), so the live state is
  only written by `commit`'s sibling publication: after `commit` returns
  `Ok`, the staged state replaces the live one; nothing writes it before.
- **B-3 The bare wrapper holds no campaign.** `HistoryWorld::apply_operation`
  (T182c's signature and behaviour for every existing handler) runs
  `apply_checked` with `None`; `read_campaign`/`stage_campaign` then refuse
  `Rule("campaign.absent")` at the call, without running the closure and
  without spending a unit, so a run that needs campaign scope fails at step
  5 (`Run`) and commits nothing.
- **B-4 The joint change check (AT26).** Step 6 asks
  `self.world.undeclared_change(&staged_world, changes)` and, when a campaign
  was staged, `self.state.undeclared_change(&staged_state, changes)`; the
  reported store is the first differing undeclared store in `Store::ALL`
  order (`Vars` is last, so the world answer always wins when both differ),
  exactly A1.4's rule (`history/apply.rs:78-80`, `world.rs:1492-1513`).
  `Store::Vars => false` in `World::undeclared_change` is not a hole: the
  field does not live in `World` and the second call compares it.
- **B-5 Atomicity (AT26).** A refusal at steps 4–7 returns without touching
  the wrapper or the state: `commit` remains the only writer of the journal,
  the owned world and `next_seq` (`history/world.rs:767-844`, invariant 14)
  and the campaign state is written only after `commit` succeeded. The
  refusal path of B-3, B-4 and the existing step refusals all leave both
  values byte-identical.
- **B-6 Journals.** A committed operation journals one `HistoryEvent::Operation`
  (the registry's `check` text) followed by each drained legacy event, in the
  actor's area's journal (`history/apply.rs:81-89` order, unchanged); the
  campaign change itself journals nothing (A2.3: the `Operation` event is its
  record, and replay re-runs the handler). The wrapper's version upgrades to
  4 by the existing rule (`history/world.rs:823-839`).
- **B-7 No API drift.** `OperationContext::new` stays `pub(crate)` and is
  built only by the apply path; `actor`, `target` and `units_left` stay free
  and `read`/`stage`/`refresh_record_pools` keep their one-unit cost
  (`context.rs:165-218`); `read_campaign`/`stage_campaign` cost one unit
  each when a campaign is staged. `Operation`, `OperationRegistry`,
  `OperationRefusal` and `HistoryError` are unchanged in this part.

### Tests
Files `tests/campaign_ops.rs` and `tests/campaign_ops_contract.rs`. The
harness is `tests/operation_apply.rs`'s (`handler()` `:41-52`,
`registry()` `:54-63`, `snapshot()` `:93`): `test.*` ids in a test registry,
`campaign.apply_operation(u(1), registry, &op)` on a campaign holding
`w1` (`u(1)`) and `w2` (`u(2)`, unused here), the actor spawned in `w1`.

- **B1 `a_handler_sees_and_stages_the_campaign_state`** (B-2, B-6). Registry
  with `test.set_var` declaring `Vars`, run `ctx.stage_campaign(|s|
  s.set_var("pkg.flag".into(), DataValue::Bool(true)))`. Input: one
  operation. Expected: `Ok(Applied::Done)`; `state().var("pkg.flag")` is
  `Some(&Bool(true))`; the source wrapper's journal gained exactly one
  `HistoryEvent::Operation` with the oracle call text
  (`tests/operation_apply.rs:74-83`'s oracle) and no other event; its
  `version()` is 4; `campaign_hash` moved.
- **B2 `a_wrapper_with_no_campaign_refuses_the_campaign_call`** (B-3). The
  same handler through `HistoryWorld::apply_operation` on a bare `w1`.
  Expected: `Err(OperationRefusal::Run(HandlerRefusal::Rule("campaign.absent")))`,
  `step() == 5`, and `snapshot(&w1)` bytes and `history_hash` unchanged.
- **B3 `an_operation_staging_both_and_declaring_one_is_refused`** (AT26).
  Registry with `test.mixed` declaring only `Store::Entities`; run stages
  `ctx.stage(|w| { w.spawn(EntityMeta {}); })` **and** the B-1 `set_var`.
  Expected: `Err(OperationRefusal::NotAllowedChange { store: Store::Vars })`,
  `step() == 6`; the serialized `Campaign` bytes before and after are equal,
  `campaign_hash` equal, each wrapper's `history_hash` equal and the journal
  lengths unchanged (AT26's "leaves both byte-identical").
- **B4 `the_area_change_is_reported_before_the_campaign_one`** (B-4). The
  same run with the handler declaring only `Store::Vars`. Expected:
  `NotAllowedChange { store: Store::Entities }` (`Store::ALL` order).
- **B5 `a_declared_pair_commits_both`** (B-2, B-6). The B-3 run with
  `StoreSet::EMPTY.with(Store::Entities).with(Store::Vars)`. Expected:
  `Ok(Applied::Done)`; the spawned entity is live in `w1`; the variable is
  set; one `Operation` event is journaled; the state and the wrapper moved
  together (a `snapshot` taken between them is impossible: the test asserts
  both moved in the one call).
- **B6 `an_unknown_area_is_a_step_4_refusal`** (B-2). `apply_operation(u(9),
  …)` with any operation. Expected: `Err(Precondition(Rule("campaign.unknown_area")))`,
  `step() == 4`; the campaign bytes and hash are unchanged.

### Owns
- crates/crpg-sim/src/campaign.rs
- crates/crpg-sim/src/history/apply.rs
- crates/crpg-sim/src/operation/context.rs
- crates/crpg-sim/src/operation/mod.rs (no change beyond T184d's `Applied`;
  if the implementer splits differently, this part owns `src/operation/`)
- crates/crpg-sim/src/world.rs (the `Store::Vars` arm and its doc)
- crates/crpg-sim/tests/campaign_ops.rs
- crates/crpg-sim/tests/campaign_ops_contract.rs
- crates/crpg-sim/AGENTS.md, docs/architecture/crpg-sim.md (extend T184a's
  sections)

## T184c — `Campaign::restore` and the saved shape (`crpg-sim`)
### Interface
`Campaign::restore`, `impl Deserialize for Campaign` (and the `Serialize`
derive declared on `Campaign` at T184a completes here), and the private
wire repr:

```rust
/// The persisted campaign shape (S-set; A2.5's campaign section).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CampaignRepr {
    #[serde(default)]
    state: CampaignState,
    areas: Vec<(Ulid, HistoryWorld)>,
}
```

### Behaviour
- **C-1 `restore` rebuilds, it does not repair.** Pinned validation order
  (Reading 8): (1) the pair list strictly ascending by key (`AreaOrder`);
  (2) per pair, wrapper bound (`UnboundArea`), then key equal to
  `world().area()` (`AreaMismatch`); (3) the state's variable bounds
  (`VarBounds`, the same check as `set_var`, A-2). A refusal returns before
  anything is built; `restore` is the only constructor from persisted
  parts, and `Deserialize` decodes `CampaignRepr` and ends in it, so a
  decoded `Campaign` is always validated (as `World`'s `Deserialize`,
  `world.rs:168-977`).
- **C-2 The saved shape is absence-compatible.** `Serialize` writes the
  fields in declaration order (`state`, then `areas`); `state` is omitted
  when `CampaignState::is_empty()` and its own `vars` key is omitted when
  the store is empty. `areas` is the ascending pair list `[[ulid, wrapper],
  …]` (invariant 6's pair-list rule, `crates/crpg-sim/AGENTS.md`), never a
  JSON object keyed by ULID text. An empty campaign serializes to
  `{"areas":[]}`.
- **C-3 Round trip.** `serde_json::to_vec` then `from_slice::<Campaign>`
  (or `to_vec`/`from_slice` of the parts and `restore`) yields an equal
  `Campaign` (`PartialEq`), an equal `campaign_hash`, and per-area equal
  `history_hash` values; the wrappers keep their own journals and clocks
  (A2.3). This is AT9a's "checkpoint and load of the `Campaign`; A's state
  returns on reload" at the type level.
- **C-4 No schema bump.** This shape is new (S-set, the row's tag) but
  outside `HistoryWorld`; the history schema, `HISTORY_VERSION` (4) and its
  loader predicates (`history/de.rs:1139-1182`) are untouched (Reading 3).
- **C-5 Decoder strictness.** Unknown or duplicate keys are serde's
  `unknown field` / duplicate errors (`deny_unknown_fields`), unlike
  `WorldRepr` (`world.rs:138-166`, which drops unknowns); an oversized
  variable is `VarBounds` from `restore`, before the campaign is built.

### Tests
Files `tests/campaign_restore.rs` and `tests/campaign_restore_contract.rs`;
fixtures are built with T184a's constructors and one `test.set_var`
operation (T184b's harness) so the state is reachable without a mutator.

- **C1 `a_checkpoint_round_trips_byte_shaped`** (C-3). A campaign holding
  `w1` (one spawned entity, one tick) and `w2`, with one variable set.
  Expected: `to_vec` → `from_slice::<Campaign>` is `Ok` and `==` the
  original; `campaign_hash` equal; `areas()` ascending `u(1)`, `u(2)`.
- **C2 `restore_refuses_in_its_pinned_order`** (C-1). Inputs and expected:
  parts `[(u(2), w2), (u(1), w1)]` → `Err(AreaOrder)`; `[(u(1), w2)]` (bound
  to `u(2)`) → `Err(AreaMismatch { key: u(1), area: u(2) })`;
  `[(u(3), HistoryWorld::new(7))]` → `Err(UnboundArea { area: u(3) })`; a
  state holding a 4097-byte `Text` → `Err(VarBounds { name })`. A list with
  two faults reports the earlier: `[(u(2), w2), (u(1), unbound)]` is
  `AreaOrder`, not `UnboundArea`.
- **C3 `an_empty_state_is_absent_from_the_bytes`** (AT10 save half, C-2).
  A one-area campaign with empty state: the JSON value has no `state` key
  and `areas` is one pair; after one variable is set the value has exactly
  `state.vars` and the area bytes are byte-identical to the earlier ones.
- **C4 `the_decoder_refuses_unknown_and_duplicate_keys`** (C-5). A JSON
  object with an extra `"x": 1` key is `Err` containing `unknown field`; one
  with `state` declared after `areas` still decodes (field order is free);
  one with two `state` keys is `Err`. Each refusal builds no campaign.
- **C5 `restore_rebuilds_what_the_save_held`** (C-3, AT9a reload clause).
  Take C-1's restored campaign, read the variable and each wrapper's
  `state_hash`; expected equal to the pre-checkpoint values.

### Owns
- crates/crpg-sim/src/campaign.rs
- crates/crpg-sim/tests/campaign_restore.rs
- crates/crpg-sim/tests/campaign_restore_contract.rs
- crates/crpg-sim/AGENTS.md, docs/architecture/crpg-sim.md (extend)

## T184d — the `area.travel` built-in (`crpg-sim`), with T184s (`crpg-server`)
### Interface
`AREA_TRAVEL`, `Applied::Travel`, `HandlerRefusal::Travel(AreaError)`,
`Entry::Travel`, `TRAVEL_CHANGES`, the `builtin_table()` row
(`"to"`, `ValueType::ObjectRef`, `TargetRule::Forbidden`), `HistoryWorld::apply_travel`,
and `area.rs`'s `preflight` widened to `pub(crate)`. The travel call is
`Operation { id: "area.travel", actor: <the traveller>, target: None, args:
{"to": DataValue::ObjectRef(<destination area>)} }`; the argument name is
the constant `DESTINATION = "to"` beside `ABILITY` (`builtins.rs:27`).

### Behaviour
- **D-1 What it does (A2.4).** `Campaign::apply_operation(source, …)` sees
  `Entry::Travel` and: reads `to` from the arguments (step 2 has already
  checked it is a required `ObjectRef`); resolves the destination wrapper
  (`Precondition(Rule("area.travel.unknown_area"))` at step 4 when the
  campaign holds no such area); runs `apply_travel` on the source wrapper.
  The transfer is `transfer_history_entity`'s (`area.rs:219-254`): the
  preflight in `AreaError`'s pinned order (`area.rs:29-80`, `:113-159`), one
  fresh destination `EntityId` (ADR-0020), `EntityMeta` plus the optional
  finite `Transform`, `CreatureState` and route-less `Mover` copied
  (`area.rs:229-250`), and no RNG, interner, encounter or tick change.
  The result is `Applied::Travel { from, to, entity }` with the fresh id —
  "may equal the old one numerically; it belongs to the destination area"
  (`area.rs:173-174`).
- **D-2 Journal and atomicity.** The staged source wrapper commits one
  `HistoryEvent::Operation` (the registry's `check` text) before the
  transfer's own commits, so the source journal reads `Operation`, then the
  drained `Despawned`, and the destination journal reads `Spawned` — the
  transfer's two commits on the two staged wrapper clones, then both
  wrappers are published together or neither (A2.3's "same commit as the
  area changes"; `area.rs:251-252`'s publish-both pattern; A1.6's "a
  non-combat operation journals one additive `HistoryEvent::Operation`").
  No cross-area sequence exists (`area.rs:217-218`); each journal keeps its
  own order and clock.
- **D-3 Steps.** Step 4 is the read-only `preflight` on the live worlds
  (`Precondition(HandlerRefusal::Travel(error))` for every variant but the
  two history ones). Step 5 stages and runs; a transfer failure there is
  `Run(HandlerRefusal::Travel(error))` (unreachable after step 4: the staged
  worlds are clones of the live ones). Step 6 checks `TRAVEL_CHANGES`
  against **both** wrappers (`NotAllowedChange { store }`, first in
  `Store::ALL` order, source before destination when both differ in the same
  store); campaign state cannot change here — travel never sees it (A2.4).
  Step 7 is the two `commit`s (source `[Operation, Despawned]`, destination
  `[Spawned]`); `SourceHistory(e)`/`DestinationHistory(e)` become
  `Commit(e)`. Every refusal publishes nothing: the staged wrappers and
  their journal additions are dropped (AT26's rule at the two-wrapper
  level).
- **D-4 `TRAVEL_CHANGES`.** `{Entities, Transforms, Creatures, Movers}` is
  exactly what the copy writes on either side (despawn strips those four
  for a non-scheduled traveller; spawn re-creates them when carried). It is
  the travel twin of `COMBAT_CHANGES` (`builtins.rs:34-39`): a new per-entity
  component extends the move contract (invariant 13,
  `crates/crpg-sim/AGENTS.md`) **and** this set in the same change.
- **D-5 The bare entry refuses travel.** `HistoryWorld::apply_operation`
  with `Entry::Travel` returns
  `Err(Precondition(HandlerRefusal::Rule("area.travel.no_campaign")))` at
  step 4 (it holds no destination), committing nothing. This is what keeps
  today's host safe and byte-identical while `area.travel` is registered
  (Reading 5). `as_performed` (`crpg-server/src/host/operation.rs:87-109`)
  already covers `Sim(_)` with a wildcard and is unedited.
- **D-6 Registry bookkeeping.** The row is the first of `builtin_table()`
  (ascending by id); `the_table_is_ascending_and_complete`
  (`src/operation/tests.rs:57-66`) lists five ids in order with `area.travel`
  first. `OperationRegistry::builtins()` and every registry `identity()`
  change shape (the T182e trap): the identity tests build from `builtins()`
  (`tests/operation_registry.rs:436-448`) and pass unchanged, and
  `MAX_ACTION_SIGNATURES` counting is computed from `builtins().len()`
  (`tests/operation_registry.rs:189`). Combat-namespace checks are
  untouched: `"area"` is an engine namespace (`crpg-data/src/ir.rs:312-313`),
  so game content may not register `area.*` ids and the engine row is legal
  (`operation/registry.rs:113-120`).
- **D-7 The companion (T184s).** One arm in
  `crpg-server/src/host/operation.rs`'s match (Shared interface) mapping
  `Ok(Applied::Travel { .. })` to the same step-4 refusal D-5 gives —
  unreachable while the host drives `HistoryWorld::apply_operation`
  (`:68`), honest when F0f/F11 route travel through the campaign entry.
  `Accepted` (`crpg-server`) gains nothing; T195a's rule (a new accepted
  kind gets its own `Accepted` variant) is F11's, when the host actually
  publishes travel.

### Tests
Files `tests/campaign_travel.rs` and `tests/campaign_travel_contract.rs`
(`crpg-sim`), and one pin in `crpg-server`'s `src/host/tests/g21_operation_entry.rs`
(with its `g22_operation_entry_contract.rs` twin). The campaign holds `w1`
(`u(1)`, the actor's area) and `w2` (`u(2)`); the traveller `t` is spawned in
`w1`; a second entity `chest` holds a `CreatureState` in `w1`; one variable
is set through `test.set_var` first.

- **D1 `travel_returns_the_new_identity_and_keeps_the_rest`** (D-1, D-2).
  Input: `area.travel` with `to = u(2)`. Expected: `Ok(Applied::Travel {
  from: u(1), to: u(2), entity: t2 })`; `w2` contains `t2` (and not `t`),
  `w1` contains neither `t` nor `t2` and still contains `chest` with an
  equal `state_hash` minus the traveller; the variable is still set
  (campaign state does not move on travel, A2.4); the source journal gained
  exactly `[Operation("area.travel", …), Despawned(t)]` and the destination
  exactly `[Spawned(t2)]`, and nothing else changed in either journal.
- **D2 `travel_refuses_in_the_pinned_order`** (D-3). Each input expected a
  refusal with no state change (both wrappers' `history_hash` and the
  campaign hash unchanged): `to = u(9)` → `Precondition(Rule("area.travel.unknown_area"))`;
  `to = u(1)` → `Precondition(Travel(SameArea { area: u(1) }))`; a traveller
  holding a continuation → `Precondition(Travel(ScriptState))` (the
  T052 rule `area.rs:153-157`); a traveller with a timeline entry →
  `Precondition(Travel(ScheduledEntity))`; an absent actor →
  `Precondition(Travel(AbsentEntity))`; a destination already holding the
  record's placement → `Precondition(Travel(PlacementInUse))`. Two faults
  report the earlier in `AreaError`'s declaration order.
- **D3 `the_travel_change_set_covers_every_written_store`** (D-4). After a
  successful travel, `undeclared_change(live, staged, TRAVEL_CHANGES)` is
  `None` on both sides, while the same comparison with `Store::Movers`
  removed reports `Store::Movers` (the traveller carries a `Mover`) and with
  `Store::Entities` removed reports `Store::Entities`. Input: a mover-carrying
  traveller; expected: as written.
- **D4 `the_bare_wrapper_refuses_travel`** (D-5). `HistoryWorld::apply_operation`
  on `w1` with the travel operation. Expected:
  `Err(Precondition(Rule("area.travel.no_campaign")))`, `step() == 4`,
  `snapshot(&w1)` unchanged. This is the host-safety pin at the sim level.
- **D5 `a_campaign_variable_survives_travel_unload_and_reload`** (AT9a,
  variable half). The journey: (1) `test.set_var` in `u(1)`; (2) travel `t`
  to `u(2)`; (3) "unload `u(1)`": nothing names `u(1)` as an actor's area
  any more, and the test asserts `campaign.area(u(1))` is still `Some` with
  `chest` intact (A2.4's "kept", and host-level unload is F0f/F11's);
  (4) checkpoint: `serde_json::to_vec(&campaign)`; (5) load: `restore` from
  the decoded parts. Expected: the variable reads back; `chest`'s
  `state_hash` in `u(1)` equals its pre-checkpoint value ("A's state returns
  on reload"); `t2` is live in `u(2)`; `campaign_hash` differs from a control
  run that skipped step (1), and two identical runs of the whole journey
  give equal hashes.
- **D6 `a_peer_area_travel_is_refused_and_changes_nothing`** (T184s,
  `crpg-server`). Through `Host::enter_operation` with peer authority and an
  `area.travel` operation on a controlled actor. Expected: the step-4
  `area.travel.no_campaign` refusal, `authority_hash()` unchanged and no
  capture record; the existing `g21`/`g22` suites pass unedited.

### Owns
- crates/crpg-sim/src/operation/mod.rs, builtins.rs, registry.rs
- crates/crpg-sim/src/history/apply.rs
- crates/crpg-sim/src/area.rs (`pub(crate) fn preflight` only)
- crates/crpg-sim/tests/campaign_travel.rs, campaign_travel_contract.rs
- crates/crpg-server/src/host/operation.rs (the one arm)
- crates/crpg-server/src/host/tests/g21_operation_entry.rs (and its `g22`
  twin for the two-keys writer)
- crates/crpg-sim/AGENTS.md, docs/architecture/crpg-sim.md (extend);
  crates/crpg-server/AGENTS.md (a one-line note under "One operation entry")

## T184e — scope exhaustiveness (`crpg-sim`)
### Interface
No new public item. `World`'s fields (`world.rs:72-127`) become `pub(crate)`;
`CampaignState`'s field is already `pub(crate)`. Three destructures gain no
wildcard: `World::script_only_change` (`world.rs:1453-1482`), `preflight`
(`area.rs:113-159`), and the scope-table test.

### Behaviour
- **E-1 The forcing (AT11).** Each of the three sites destructures its
  worlds (and the scope table also `CampaignState` and `Campaign`) with a
  struct pattern and no `..`, grouping bindings under `Scope::Area`,
  `Scope::Encounter`, `Scope::Campaign` and "not a `Store`" headings
  (`events`, the arena free list and generations). Adding a field breaks
  every site with E0027 until it is listed — and the grouping is where it is
  classified (A2.6 "No silent scope"). The scope-table test adds a
  no-wildcard `match` over `Store` asserting `store.scope()` per group, and
  a no-wildcard `match` mapping every variant to its `Store::ALL` index,
  so a new `Store` variant without an `ALL` slot or a scope also fails to
  build.
- **E-2 No behaviour change.** The rewrites compare exactly what the
  current code compares: `script_only_change`'s twelve fields plus its two
  holder loops (`world.rs:1453-1482`) and `preflight`'s eight reads
  (`area.rs:113-159`); `quests`, `events`, the free list and generations
  stay deliberately uncompared (`world.rs:1446-1452`). Existing suites are
  the key: `tests/script_batch.rs`, `tests/continuation*.rs` (the shape
  pins), `tests/interest_facts.rs` (transfer) and `src/world/tests.rs`.
- **E-3 The scope table itself.** `Store::scope()` keeps its two arms
  (`Quests | Vars` campaign; `Timeline | Combatants | Combat` encounter; the
  rest area, `context.rs:67-83`); the test pins `Store::ALL` at 16 entries
  in declaration order.

### Tests
Unit tests in `src/campaign/tests.rs` (new; `#[cfg(test)] #[path]` beside
`campaign.rs`, as `world.rs:1524` does) and one addition to
`src/world/tests.rs`:

- **E1 `every_field_has_a_scope`** (E-1, AT11). Destructures one `World`
  value, one `CampaignState` and one `Campaign` with no `..`, in scope
  groups, and asserts the group constants match `Store::scope()` for every
  `Store` variant in a no-wildcard `match`. Input: default instances.
  Expected: the assertions pass; **the test's compilation is the AT11
  evidence** — the contract states that a field added without joining this
  table, `script_only_change` and `preflight` fails the build.
- **E2 `every_store_is_in_all`** (E-1). A no-wildcard `match` over `Store`
  mapping each variant to its index, asserting `Store::ALL[index] == variant`
  and `Store::ALL.len() == 16`.
- **E3 `the_var_store_is_compared_and_the_world_store_is_not`** (E-4's
  companion). Extends `every_store_is_compared`
  (`src/world/tests.rs:122-173`) with a `Vars` case: flipping a variable in
  a `CampaignState` makes `CampaignState::undeclared_change` report
  `Store::Vars` and never makes `World::undeclared_change` report anything;
  declaring `Vars` silences it.
- **E4 `the_rewrites_answer_as_before`** (E-2). Two fixtures (a script-batch
  pair and a transfer pair) answered by the old predicates (re-derived in
  the test) and the new destructured ones; expected equal answers. The
  existing suites named in E-2 remain unedited and green.

### Owns
- crates/crpg-sim/src/world.rs (visibility + `script_only_change`)
- crates/crpg-sim/src/area.rs (`preflight`)
- crates/crpg-sim/src/campaign.rs, src/campaign/tests.rs
- crates/crpg-sim/src/world/tests.rs (the `Vars` case)
- crates/crpg-sim/AGENTS.md, docs/architecture/crpg-sim.md (the A2.6 note
  and the trap that a new field joins the destructures, the scope table,
  `Store`, `Store::ALL`, `scope()` and `undeclared_change` in one change)

## Errors
| Value | Text | Notes |
|---|---|---|
| `CampaignError::AreaOrder` | `AreaOrder at campaign/restore` | the pair list is not strictly ascending by ULID; refused, never sorted |
| `CampaignError::UnboundArea { area }` | `UnboundArea at campaign/restore` (or `/insert`) | a wrapper's `world().area()` is `None` |
| `CampaignError::AreaMismatch { key, area }` | `AreaMismatch at campaign/restore` (or `/insert`) | the key disagrees with the wrapper's bound area |
| `CampaignError::DuplicateArea { area }` | `DuplicateArea at campaign/insert` | `insert_area` only |
| `CampaignError::VarBounds { name }` | `VarBounds at campaign/vars` | name or value over the A2.7 bounds; also from `restore` |
| `HandlerRefusal::Travel(error)` | `error`'s own `Display` (`area.rs:82-100`: `<VariantName> at area/transfer`) | T184d's step-4/step-5 refusals |
| `HandlerRefusal::Rule("campaign.absent")` | as `Rule` renders today | a staged campaign call on a bare wrapper (step 5) |
| `HandlerRefusal::Rule("campaign.unknown_area")` | as `Rule` | `Campaign::apply_operation`'s named area is not held (step 4) |
| `HandlerRefusal::Rule("area.travel.unknown_area")` | as `Rule` | `area.travel`'s `to` names no held area (step 4) |
| `HandlerRefusal::Rule("area.travel.no_campaign")` | as `Rule` | travel through the one-wrapper entry (step 4; T184s's arm) |
| everything else | unchanged | no `CombatError`, `HistoryError`, `LegalActionsError`, `RegistryError`, `AreaError` variant or text changes |

## What must not change
- Every golden under `tests/goldens` and `crates/crpg-testkit/goldens`, byte
  for byte, after every part (`git diff --exit-code <base> -- …` in every
  gate); every `state_hash`, `history_hash`, save and replay of a world with
  no campaign state.
- `HISTORY_VERSION` (4) and the eleven pin lines; `HistoryEvent`'s
  vocabulary and every event's bytes; `HistoryWorld`'s fields, serde shape
  and its validated decoder (`history/de.rs:1080-1204`); `commit`'s order and
  its "only writer" role (`history/world.rs:767-844`).
- `World`'s field set, `WorldRepr` and `World`'s `Deserialize` bytes;
  `state_hash`; `script_only_change`'s compared fields and refusals;
  `preflight`'s check order and `AreaError`'s variant order;
  `transfer_entity`/`transfer_history_entity` semantics and signatures.
- The existing 15 `Store` variants' order and bits, `StoreSet`'s width, and
  the refusals and step numbers of every existing operation; `rest.take`,
  the three combat built-ins and their journal bytes; `OperationRegistry`'s
  construction faults and `MAX_ACTION_SIGNATURES`.
- `Host::authority_hash` (`crpg-server/src/host.rs:1220-1222`), the
  checkpoint/save versions and bytes (F0f's); `crpg-contracts`,
  `rust-toolchain.toml`, `crpg-data`, `crpg-core`, `crpg-rules`, `crpg-script`,
  `crpg-net`, `crpg-godot`, `crpg-cli`, `crpg-edit`, `crpg-persist`,
  `campaigns/`, `rulesets/`.
- No dependency added anywhere; no `HashMap`/`HashSet`; no `f32`/`f64` in
  any part (values are `DataValue`/`Fx16_16`; transforms stay the only
  spatial `f32`). Any failing or edited existing test beyond the named
  mechanical edits (`the_table_is_ascending_and_complete`'s id list,
  `every_store_is_compared`'s `Vars` case) is a stop-and-report.

## Dependency edges
None. `crpg-sim` keeps `crpg-core`, `crpg-data`, `crpg-rules`, `indexmap`,
`serde`, `serde_json`, `blake3`, `proptest`; `crpg-server` keeps its edges;
`tools/lint/deps.py`'s `ALLOWED` is unchanged.

## Definition of done
`<base>` is the batch's base commit, at or after `4909986a`.

**Sim gate**, after each of T184a–T184e:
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
**Unit gate**, after T184s (closing the T184d unit) and again as the final
gate after T184e:
```
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
git diff --exit-code <base> -- crates/crpg-sim/tests/goldens crates/crpg-testkit/goldens
python tools/lint/deps.py
python tools/lint/determinism.py
python -m unittest discover -s tools/lint -p "test_*.py"
git diff --check
```
After the last part, `git diff --name-only <base>` lists only the Owns files
above. Documentation (signed `YYYY-MM-DD (UTC) · <harness/model> + T184x ·
…`) is edited in the same commits, in `crates/crpg-sim/AGENTS.md` and
`docs/architecture/crpg-sim.md` (T184a opens the section; later parts
extend it) and `crates/crpg-server/AGENTS.md` (T184s).

## Out of scope
- The quest move (F0c-2a–d): `World.quests` stays where it is
  (`world.rs:126`); `Campaign::restore`'s legacy-`quests` relocation is
  F0c-2d's (Open question 14).
- `var.set`/`var.is` operations, the declared-type check against the
  `VarDecl` table, page-side staging and `World`/`Graph` declaration policy
  (A2.2; F4, F0q, F0n).
- Faction standing, the party roster, the campaign clock, kept one-shot
  outcomes and any other A2.1 campaign field (each joins `CampaignState`
  under T184e's forcing in its own contract).
- The host's `Campaign` adoption, its save's campaign section and the
  `authority_hash` switch (F0f, A2.5, AT9b); the traveller's grant re-keying
  and multi-area hosting (F11, AT9c); protocol v5 disclosure of travel
  results (F0g).
- Seeding a store from `VarDecl.default` values (F0p/F4's host step), value
  replication to seats (A1.10) and any `crpg-data` edit.
- Any ADR edit.

## Manager edits this contract implies (not made here)
- `tasks/BACKLOG.md`: rows T184a, T184b, T184c, T184d (with T184s marked
  "companion: one unit with T184d, same worker and session"), T184e.
- F0f's contract: the host holds one `Campaign` where it holds one
  `HistoryWorld` (`crpg-server/src/host.rs:1058`), drives the loaded area
  through `Campaign::apply_operation`, writes the save's campaign section
  absent when there is nothing campaign-level to save (A2.5), and switches
  `authority_hash` to `campaign_hash` so its one-area empty-state value is
  byte-identical to today's `history_hash` (`host.rs:1220-1222`).
- F11's contract: `area.travel` is honoured in the host entry (the T184s arm
  and the `area.travel.no_campaign` gate retire) and the traveller's control,
  disclosure and fact grants are re-keyed in the same commit as the transfer
  (A2.4, AT9c).
- F4's contract: `StoreSet` widens beyond `u16` when `Store` gains the
  17th store (area variables), and `var.set`'s precondition does the A2.2
  declared-type check beside T184a's bounds.
- The T182c trap sentence in `crates/crpg-sim/AGENTS.md` ("Only
  `HistoryWorld::apply_operation` builds an `Operation` event") gains its
  T184b/T184d twin (`apply_checked`/`apply_travel` build it in the same
  module).

## Open questions for the architect
1. **The cross-crate companion.** `Applied::Travel` breaks
   `crpg-server/src/host/operation.rs:68-79`'s wildcard-free match, so the
   batch needs a one-arm `crpg-server` part (T184s, T183's companion-unit
   pattern) or a two-crate part. Options: (a) T184s as here; (b) keep
   `Applied` two-armed and return the new id some other way — I found no
   way that honours A2.4's "returns the new id in its result"; (c) declare
   F0c-1 to span two crates. **Pick: (a)**, flagged because the brief scopes
   the row to `crpg-sim`.
2. **Loaded/unloaded in the sim.** (a) `Campaign` is only a container; the
   host tracks which area is loaded (my pick, so F11 needs no sim change);
   (b) `Campaign` gains `loaded: Option<Ulid>` and `load`/`unload` (A2.3's
   "first step may hold exactly one loaded area" read as a sim rule). AT9a's
   "unload of A" is then host-level (AT9b/AT9c, F0f/F11) and my D5 renders
   it as "A's wrapper is kept and unread". **Pick: (a).**
3. **Does travel journal `Operation`?** (a) Yes, committed to the staged
   source before `Despawned` (A1.6's "a non-combat operation journals one
   additive `HistoryEvent::Operation`"; my pick); (b) no envelope, verbatim
   `transfer_history_entity` (A2.4's "over `transfer_history_entity`" and the
   combat-built-in precedent `history/apply.rs:105`). (b) is less code and
   exactly today's transfer bytes; (a) keeps one journaling rule and lets
   replay see the travel intent. **Pick: (a).**
4. **`Campaign::apply_operation`'s area.** (a) An explicit `area: Ulid`
   parameter (my pick: cross-world `EntityId` collisions make the
   actor-liveness search ambiguous, invariant 13); (b) the campaign tracks
   the loaded area; (c) infer the actor's area by ascending search. **Pick:
   (a).**
5. **`Store::Vars` as store 16.** (a) One extended `Store`/`StoreSet`
   vocabulary (my pick; it fills the `u16`'s last bit, and F4 must then widen
   `StoreSet`); (b) a separate campaign declared-change set on
   `OperationHandler` (two vocabularies, every handler declares twice).
   **Pick: (a).**
6. **The joint check's shape.** (a) `World::undeclared_change` answers
   `false` for `Vars` and `CampaignState::undeclared_change` answers the
   campaign half, merged in `Store::ALL` order (`Vars` last; my pick); (b)
   one joint function taking both states (needs `World` fields visible
   anyway and re-homes a T182c-pinned method). **Pick: (a).**
7. **AT11's mechanism.** (a) `pub(crate)` fields on `World` and
   `CampaignState` so all three A2.6 sites destructure (my pick, smallest
   diff; the public surface is unchanged); (b) a crate-private `WorldFields`
   view type (a second structure, itself compile-forced); (c) tests-only
   destructures, leaving `preflight`'s list unforced. **Pick: (a).**
8. **`campaign_hash`'s formula.** (a) The uniform streaming form of Reading
   4 (my pick: exact reduction to `history_hash` and no seam ambiguity);
   (b) an explicit "empty state and one area is `history_hash`, else
   framed" special case (clearer intent, two formulas); (c) hash the
   per-area `history_hash` values (no reduction). **Pick: (a).**
9. **Travel's step-6 check.** (a) Check `TRAVEL_CHANGES` against both
   staged worlds (my pick: the `COMBAT_CHANGES` discipline catches a future
   copy-contract drift); (b) no check — the copy contract is
   `transfer_history_entity`'s. **Pick: (a).**
10. **Travel refusals' vocabulary.** (a) `HandlerRefusal::Travel(AreaError)`
    (my pick: reuses the pinned `AreaError` order and keeps payloads like
    `PlacementInUse { placement }`); (b) `Rule("area.travel.<reason>")`
    strings (no new variant, loses detail). **Pick: (a).**
11. **Campaign-level refusals.** (a) `Rule("campaign.unknown_area")` etc.,
    reported at step 4 (my pick: no `OperationRefusal` change); (b) a new
    `OperationRefusal::UnknownArea { area }` whose `step()` has no honest A1.3
    number. **Pick: (a).**
12. **Value bounds in the store.** (a) Enforce A2.7's bounds in
    `CampaignVars::set` and `restore` (my pick: saves stay bounded even when
    a writer forgets); (b) leave all bounds to `var.set`'s precondition (F4).
    **Pick: (a).**
13. **Mutation surface.** (a) No `Campaign::state_mut` (my pick: an
    unjournaled write would break replay re-derivation, A2.3); (b) a raw
    mutator with a warning doc. **Pick: (a).**
14. **`restore`'s input.** (a) Typed parts `(CampaignState, impl
    IntoIterator<Item = (Ulid, HistoryWorld)>)` (my pick); (b) a public
    `CampaignRepr` so F0c-2d can relocate legacy `World.quests` at the wire
    level — F0c-2d's "a legacy `quests` key and `Campaign::restore` relocates
    it" may force (b) or a third, migration-carrying input. **Pick: (a)**,
    with F0c-2d free to amend.
15. **The save section's absence rule.** A2.5 says "absent when campaign
    state is empty", but A2.4 keeps unloaded areas "in the `Campaign` and in
    the save"; when there are unloaded areas the section cannot be absent.
    My reading: absent exactly when the section would hold nothing (no
    campaign state and no area beyond the loaded one). This is F0f's shape
    to pin; confirm the reading.
16. **`Campaign`'s area container.** (a) `BTreeMap<Ulid, HistoryWorld>`
    serialized as an ascending pair list (my pick: deterministic, invariant
    6's pair-list rule); (b) `IndexMap` (insertion order is not canonical);
    (c) `Vec` with `binary_search` (the quests pattern). **Pick: (a).**
17. **Double `registry.check`.** `Campaign::apply_operation` needs the entry
    to dispatch travel before delegating; my shape passes the pre-checked
    `(Entry, call)` into `apply_checked` so `check` runs once (the bare
    entry keeps its own `check`). If the architect prefers the simpler
    double-check (read-only, idempotent), the signatures shrink.

## Agent log
- 2026-12-24 (UTC) · opencode-go/mimo-v2.6-pro + T184-draft-b · Wrote the blind F0c-1 contract draft B: `Campaign` as the container of the campaign-variable store and every area's `HistoryWorld`, staged campaign state committed with the actor's area through T182's path (AT26), `restore` from validated parts, `area.travel` journaling its `Operation` plus the transfer's `Despawned`/`Spawned` with `Applied::Travel`'s fresh `EntityId`, an absence-compatible `campaign_hash` that reduces exactly to `history_hash` (AT10, no history schema bump), and compile-forcing destructures for AT11 — with seventeen forks put to the architect, chiefly the one-arm `crpg-server` companion `Applied` forces.
