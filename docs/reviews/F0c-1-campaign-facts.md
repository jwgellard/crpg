# F0c-1 facts: `Campaign` object, additive

Facts only about the code at the base commit. Every claim cites `file:line`.
ADR-0039 row F0c-1 is `docs/adr/0039-crpg-range-and-scope.md:1799`; A2.1–A2.6
are `docs/adr/0039-crpg-range-and-scope.md:785-920`; acceptance rows AT9a, AT10,
AT11 and AT26 are `docs/adr/0039-crpg-range-and-scope.md:1945`, `:1948`, `:1949`
and `:1966`.

## 1. Header

- Base commit: `a0802f2eb963f0594b21b2438df325340936ca2e` (`git rev-parse HEAD`)
- Date: 2026-12-24 (UTC)
- `wc -l` of every file under `crates/crpg-sim/src/` (recursive):

| file | lines |
|---|---:|
| `crates/crpg-sim/src/area.rs` | 254 |
| `crates/crpg-sim/src/combat/convert.rs` | 349 |
| `crates/crpg-sim/src/combat/definition.rs` | 1110 |
| `crates/crpg-sim/src/combat/entry.rs` | 319 |
| `crates/crpg-sim/src/combat/error.rs` | 308 |
| `crates/crpg-sim/src/combat/mod.rs` | 171 |
| `crates/crpg-sim/src/combat/plan.rs` | 547 |
| `crates/crpg-sim/src/combat/resolve.rs` | 372 |
| `crates/crpg-sim/src/combat/rounds.rs` | 597 |
| `crates/crpg-sim/src/combat/rules_view.rs` | 268 |
| `crates/crpg-sim/src/combat/start.rs` | 1186 |
| `crates/crpg-sim/src/combat/tests.rs` | 791 |
| `crates/crpg-sim/src/combat/view.rs` | 260 |
| `crates/crpg-sim/src/continuation.rs` | 103 |
| `crates/crpg-sim/src/creature.rs` | 243 |
| `crates/crpg-sim/src/event.rs` | 46 |
| `crates/crpg-sim/src/hash.rs` | 49 |
| `crates/crpg-sim/src/history.rs` | 266 |
| `crates/crpg-sim/src/history/apply.rs` | 131 |
| `crates/crpg-sim/src/history/de.rs` | 1318 |
| `crates/crpg-sim/src/history/event.rs` | 241 |
| `crates/crpg-sim/src/history/journal.rs` | 92 |
| `crates/crpg-sim/src/history/tests.rs` | 1316 |
| `crates/crpg-sim/src/history/world.rs` | 852 |
| `crates/crpg-sim/src/lib.rs` | 81 |
| `crates/crpg-sim/src/movement.rs` | 1015 |
| `crates/crpg-sim/src/operation/builtins.rs` | 183 |
| `crates/crpg-sim/src/operation/context.rs` | 219 |
| `crates/crpg-sim/src/operation/mod.rs` | 187 |
| `crates/crpg-sim/src/operation/registry.rs` | 292 |
| `crates/crpg-sim/src/operation/tests.rs` | 238 |
| `crates/crpg-sim/src/preview/count.rs` | 464 |
| `crates/crpg-sim/src/preview/dist.rs` | 775 |
| `crates/crpg-sim/src/preview/mod.rs` | 471 |
| `crates/crpg-sim/src/store.rs` | 113 |
| `crates/crpg-sim/src/tick.rs` | 96 |
| `crates/crpg-sim/src/timeline.rs` | 131 |
| `crates/crpg-sim/src/transform.rs` | 31 |
| `crates/crpg-sim/src/world.rs` | 1524 |
| `crates/crpg-sim/src/world/tests.rs` | 173 |
| **total** | **17182** |

## 2. `World` and `HistoryWorld` today

### `World` — definition verbatim

`crates/crpg-sim/src/world.rs:65-127`:

```rust
/// One loaded area's simulation state.
///
/// Areas simulate independently (spec §2.4): cross-area effects travel
/// through a message queue on the `Campaign` object, which does not exist
/// yet. Likewise single-player runs this same struct in-process (spec §2.1);
/// there is no second world type for it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct World {
    entities: GenerationalArena<EntityMeta>,
    transforms: ComponentStore<Transform>,
    timeline: Timeline,
    events: EventQueue<SimEvent>,
    rng: DeterministicRng,
    tick: Tick,
    /// Authoritative per-combatant encounter state (T016b, ADR-0013).
    ///
    /// Absent (empty) in non-combat worlds, so those serialize
    /// byte-identically to the T007/T008a skeleton. This is a
    /// compatibility shape, not a hash exclusion: when combat is active
    /// every field hashes.
    #[serde(default, skip_serializing_if = "ComponentStore::is_empty")]
    combatants: ComponentStore<Combatant>,
    /// Encounter-level state; `None` when no encounter is active.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    combat: Option<CombatState>,
    /// The issuing interner (T016b, ADR-0013).
    ///
    /// Persists as its ordered string list, so no interned handle is ever
    /// serialized (E014). Empty in worlds that never started an encounter.
    #[serde(default, skip_serializing_if = "interners_empty")]
    interners: Interners,
    /// The authored area this world simulates (T027a, ADR-0020).
    ///
    /// Immutable after construction; `None` for legacy unbound worlds, which
    /// omit the field and serialize byte-identically. An absence
    /// compatibility shape, not a hash exclusion: a present area hashes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    area: Option<Ulid>,
    /// Persistent out-of-encounter creature state (T139 D1). Absent (empty)
    /// in worlds that hold no record, so those serialize byte-identically;
    /// a compatibility shape, not a hash exclusion.
    #[serde(default, skip_serializing_if = "ComponentStore::is_empty")]
    creatures: ComponentStore<CreatureState>,
    /// Authoritative movement state (T036, ADR-0036 M1). Absent (empty) in
    /// worlds without a mover, so those serialize byte-identical; a
    /// compatibility shape, not a hash exclusion.
    #[serde(default, skip_serializing_if = "ComponentStore::is_empty")]
    movers: ComponentStore<Mover>,
    /// The bound navmesh revision routes are validated against (T036); absent
    /// until the host binds one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    nav: Option<NavRevision>,
    /// Running graphs paused in `Wait` (T052). Skipped when empty; a
    /// compatibility shape, not a hash exclusion.
    #[serde(default, skip_serializing_if = "ComponentStore::is_empty")]
    continuations: ComponentStore<ScriptContinuation>,
    /// Open dialogues by participant (T052). Skipped when empty.
    #[serde(default, skip_serializing_if = "ComponentStore::is_empty")]
    dialogues: ComponentStore<OpenDialogue>,
    /// Quest states, strictly ascending by quest (T052). Skipped when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    quests: Vec<QuestProgress>,
}
```

Every field (`world.rs:72-127`):

| field | line | holds | scope classification today (`operation/context.rs:65-83`, ADR A2.1 at `docs/adr/0039-crpg-range-and-scope.md:785-799`) |
|---|---|---|---|
| `entities` | `world.rs:73` | generational arena of liveness slots and `EntityMeta` | Area (`Store::Entities`, `context.rs:13-14`, `:71`) |
| `transforms` | `world.rs:74` | per-entity position/velocity (`f32`) component store | Area (`Store::Transforms`, `context.rs:15-16`, `:72`) |
| `timeline` | `world.rs:75` | initiative timeline entries | Encounter (`Store::Timeline`, `context.rs:17-18`, `:70`) |
| `events` | `world.rs:76` | live legacy event queue, drained at every wrapper boundary | not a `Store`; never compared by `undeclared_change` (`world.rs:1490`) |
| `rng` | `world.rs:77` | deterministic named-stream RNG state | Area (`Store::Rng`, `context.rs:19-20`, `:73`) |
| `tick` | `world.rs:78` | tick counter | Area (`Store::Tick`, `context.rs:21-22`, `:74`) |
| `combatants` | `world.rs:86` | per-combatant encounter state | Encounter (`Store::Combatants`, `context.rs:23-24`, `:70`) |
| `combat` | `world.rs:89` | encounter-level state (`Option`) | Encounter (`Store::Combat`, `context.rs:25-26`, `:70`) |
| `interners` | `world.rs:95` | stat/tag interner ordered string lists | Area (`Store::Interners`, `context.rs:27-28`, `:75`) |
| `area` | `world.rs:102` | immutable authored area ULID (`Option`) | Area (`Store::Area`, `context.rs:29-30`, `:76`) |
| `creatures` | `world.rs:107` | persistent out-of-encounter creature records | Area (`Store::Creatures`, `context.rs:31-32`, `:77`) |
| `movers` | `world.rs:112` | authoritative movement state | Area (`Store::Movers`, `context.rs:33-34`, `:78`) |
| `nav` | `world.rs:116` | bound navmesh revision (`Option`) | Area (`Store::Nav`, `context.rs:35-36`, `:79`) |
| `continuations` | `world.rs:120` | paused script continuations | Area (`Store::Continuations`, `context.rs:37-38`, `:80`) |
| `dialogues` | `world.rs:123` | open dialogues by participant | Area (`Store::Dialogues`, `context.rs:39-40`, `:81`) |
| `quests` | `world.rs:126` | quest progress, strictly ascending by quest ULID | Campaign (`Store::Quests`, `context.rs:41-42`, `:69`) — the only store marked `Scope::Campaign` today |

- `World`'s doc comment itself says the `Campaign` object "does not exist yet"
  (`world.rs:67-68`).
- `World` fields are private (`world.rs:72-127`); the serialized shape goes
  through `WorldRepr` (`world.rs:134-166`) and the validated `Deserialize` impl
  (`world.rs:168-977`).
- `World::new` is `world.rs:985-1004`; `new_in_area` `:1011-1016`; `area`/`area_of`
  `:1019-1035`; `entity_meta` `:1039`; `spawn` `:1049-1054`; `despawn`
  `:1069-1071`; `despawn_tracked` `:1083-1096`; quest getters
  `quests` `:1297`, `quest_state` `:1302`, `set_quest_state` `:1394`,
  `remove_quest` `:1408`; `Default` `:1516-1521`.
- `tick` and `events` are not campaign-wide: the tick counter is `Store::Tick`
  with `Scope::Area` (`context.rs:74`); the event queue is drained at every
  wrapper boundary and excluded from store comparison (`world.rs:1490`).
- No variables field exists in `World` (verified by reading all fields,
  `world.rs:72-127`; section 3).

### `HistoryWorld` and `Journal` — definitions verbatim

`crates/crpg-sim/src/history.rs:101-115`:

```rust
/// The opt-in authoritative history wrapper: one privately owned [`World`](crate::World)
/// plus its bounded journal.
///
/// New state journals nothing with `acknowledged = 0` and `next_seq = 1`.
/// Issuable sequences are `1..=u64::MAX - 1`; `u64::MAX` is the exhausted
/// next-sequence sentinel. Pending entries are exactly the contiguous suffix
/// `(acknowledged, next_seq)`; the last sequence is `next_seq - 1` even
/// after acknowledgement.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct HistoryWorld {
    /// The wrapper version, 1, 2, 3 or 4: 2 from the first RT-capable commit
    /// (D16), 3 from the first committed `Moved` (T036c), 4 from the first
    /// committed `Operation` (T182a); first for canonical order.
    version: u32,
    /// The privately owned authoritative world.
    world: World,
    /// The acknowledgement watermark: every retained sequence exceeds it.
    acknowledged: u64,
    /// The next issuable sequence, or `u64::MAX` once exhausted.
    next_seq: u64,
    /// The retained contiguous suffix `(acknowledged, next_seq)`.
    pending: Journal,
}
```

`crates/crpg-sim/src/history.rs:85-91`:

```rust
#[derive(Clone, PartialEq, Eq)]
struct Journal {
    /// The retained envelopes, oldest first.
    envelopes: Vec<HistoryEnvelope>,
    /// The derived canonical byte total; never serialized.
    bytes: usize,
}
```

Every field (`history.rs:102-115`):

| field | line | holds | scope classification today |
|---|---|---|---|
| `version` | `history.rs:106` | wrapper schema version 1..=4; first in serialized order | wrapper metadata (not a `Store`) |
| `world` | `history.rs:108` | privately owned area `World` | Area (all of `World`, one area) |
| `acknowledged` | `history.rs:110` | acknowledgement watermark | journal/transport metadata (not a `Store`) |
| `next_seq` | `history.rs:112` | next issuable sequence, `u64::MAX` exhausted sentinel | journal metadata (not a `Store`) |
| `pending` | `history.rs:114` | retained journal envelopes plus non-persisted cached byte total | journal metadata (not a `Store`) |

- `HistoryWorld` stores no campaign-wide field today; `quests` inside `world`
  is the only field classified `Scope::Campaign` (`operation/context.rs:69`).
- No `HistoryWorld` method returns `&mut World`; `world()` returns `&World`
  only (`history/world.rs:188-190`), pinned by `compile_fail` doctests
  (`history/world.rs:180-187`).

## 3. Variables today

### `VariableScope` and `VarDecl` — definitions verbatim

`crates/crpg-data/src/types.rs:230-267`:

```rust
/// Ownership scope of a declared variable.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum VariableScope {
    /// Campaign state.
    Campaign,
    /// World state.
    World,
    /// Area state.
    Area,
    /// Graph-local state.
    Graph,
}

/// Authored variable declaration; default-type consistency is a T011 check.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VarDecl {
    /// Symbolic variable name.
    pub name: String,
    /// Declared category.
    pub value_type: ValueType,
    /// Initial tagged value.
    pub default: DataValue,
    /// Owning scope.
    pub scope: VariableScope,
    /// Whether the declared value replicates to seats as a declared fact
    /// (ADR-0039 A1.10); absent means false.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replicated: Option<bool>,
}

impl VarDecl {
    /// `true` only when `replicated` is `Some(true)`.
    pub fn is_replicated(&self) -> bool {
        self.replicated == Some(true)
    }
}
```

### Authored declarations (data only, no runtime store)

- `crpg-data` `World.variables: Vec<VarDecl>` at `crates/crpg-data/src/document.rs:104-105`;
  `crpg.world/1` at `document.rs:534-535`.
- `VariablesDocument` (`crates/crpg-data/src/document.rs:509-519`):
  `campaign: Ulid` (`:513`), `variables: Vec<VarDecl>` (`:515`), `note`
  (`:518`); `crpg.variables/1` at `document.rs:585-586`.
- Validation only checks the default's outer value variant against the declared
  type: `var_outer_matches` `crates/crpg-data/src/validation.rs:411-423`,
  `walk_var` `:596-614`, called for `crpg.world` variables
  `validation.rs:1981-1982`, `crpg.variables` `:2180-2181`, and graph locals
  `:2371`. No runtime reader or writer exists.
- `crpg-data` `runnable.rs` declares the execution status: World/Graph rows
  "world and graph variables have no store", owner `none`
  (`crates/crpg-data/src/runnable.rs:131-151`); Campaign rows "campaign
  variables have no store yet", owner `F0c-1` (`runnable.rs:152-172`); Area rows
  "area variables have no store yet", owner `F4` (`runnable.rs:173-193`); pinned
  in `crates/crpg-data/tests/runnable.rs:1293-1295` and
  `table_is_the_contract` `:1320`.
- `crpg-game` compile gathers declarations into a list only:
  `crates/crpg-game/src/compile.rs:135-171`; `GameDefinition.variables`
  `crates/crpg-game/src/definition.rs:82`, `:100`, accessor `variables()`
  `:140-141`.
- `crpg-edit` constructs a campaign declaration for authoring only:
  `crates/crpg-edit/src/intent/recipes.rs:1740-1744`
  (`VarDecl { scope: VariableScope::Campaign, ... }`).

### Runtime stores and read/write call sites

- `crpg-sim` has **no** variable store, variable type, or variable read/write:
  no `VariableScope`/`VarDecl` and no `var.set`/`var.is` production site exists
  under `crates/crpg-sim/src`, `crates/crpg-script/src`, `crates/crpg-server/src`
  or `crates/crpg-persist/src` (grep over those trees finds none). The only
  variable symbols in runtime crates are the declaration list in `crpg-game`
  above and the authoring constructor in `crpg-edit` above.
- `crpg-sim` holds no `crpg-data` lookup for variable ids; the sim names no
  authored id (`crates/crpg-sim/src/continuation.rs:11-12`).

## 4. The operation path (T182)

### Vocabulary and signatures — verbatim

`crates/crpg-sim/src/operation/mod.rs:45-89`:

```rust
/// One call's unit budget: D17's per-slice limit (ADR-0039 A1.3).
pub const MAX_OPERATION_UNITS: u32 = 100_000;

/// One game-rule command (A1.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Operation {
    /// `<namespace>.<name>`; checked at step 1, not here.
    pub id: String,
    /// The entity issuing the operation.
    pub actor: EntityId,
    /// The entity the operation is aimed at, when its target rule allows one.
    pub target: Option<EntityId>,
    /// Typed arguments, checked against the id's signature at step 2.
    pub args: BTreeMap<String, DataValue>,
}

impl Operation {
    /// `ActionCall { action_id: self.id.clone(), args: self.args.clone() }`.
    pub fn call(&self) -> ActionCall {
        ActionCall {
            action_id: self.id.clone(),
            args: self.args.clone(),
        }
    }
}

/// What an applied operation returns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Applied {
    /// A combat built-in: `perform_action`'s value (T182d).
    Combat(Option<ActionOutcome>),
    /// Any other operation; it journaled one `HistoryEvent::Operation`.
    Done,
}

/// A handler's own refusal (steps 4 and 5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HandlerRefusal {
    /// A combat built-in's refusal: today's error, unchanged.
    Combat(CombatError),
    /// A rule refusal with its namespaced reason id, e.g. `rest.in_encounter`.
    Rule(&'static str),
    /// A context call past the unit budget.
    Budget,
}
```

`crates/crpg-sim/src/operation/mod.rs:35-43` (built-in id constants):
`COMBAT_USE_ABILITY = "combat.use_ability"` (`:36`), `COMBAT_END_TURN =
"combat.end_turn"` (`:38`), `COMBAT_STOP = "combat.stop"` (`:40`),
`REST_TAKE = "rest.take"` (`:43`).

`OperationRefusal` (`operation/mod.rs:112-138`) has variants `BadOperationId`,
`UnknownOperation`, `Arguments(SignatureError)`, `CallTooLarge`, `Target`,
`Precondition(HandlerRefusal)`, `Run(HandlerRefusal)`, `Budget`,
`NotAllowedChange { store: Store }`, `Commit(HistoryError)`; `step()` maps them
to A1.3 steps 1, 2, 4, 5, 6 or 7 (`operation/mod.rs:140-151`).

### Stores, scopes and the change set — verbatim

`crates/crpg-sim/src/operation/context.rs:9-114`:

```rust
/// One store of an area `World`: one per field except the drained event
/// queue (A1.4), in field order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Store {
    /// The entity arena.
    Entities,
    /// Entity transforms.
    Transforms,
    /// The initiative timeline.
    Timeline,
    /// The deterministic RNG.
    Rng,
    /// The tick counter.
    Tick,
    /// Per-combatant encounter state.
    Combatants,
    /// The encounter-level state.
    Combat,
    /// The stat and tag interners.
    Interners,
    /// The area identity.
    Area,
    /// Persistent creature records.
    Creatures,
    /// Movement state.
    Movers,
    /// The bound navmesh revision.
    Nav,
    /// Paused script continuations.
    Continuations,
    /// Open dialogues.
    Dialogues,
    /// Quest states.
    Quests,
}

impl Store {
    /// Every store, in declaration order.
    pub const ALL: [Store; 15] = [
        Store::Entities,
        Store::Transforms,
        Store::Timeline,
        Store::Rng,
        Store::Tick,
        Store::Combatants,
        Store::Combat,
        Store::Interners,
        Store::Area,
        Store::Creatures,
        Store::Movers,
        Store::Nav,
        Store::Continuations,
        Store::Dialogues,
        Store::Quests,
    ];

    /// The A2.1 scope: `Quests` is Campaign, `Timeline`, `Combatants` and
    /// `Combat` are Encounter, every other store is Area.
    pub const fn scope(self) -> Scope {
        match self {
            Self::Quests => Scope::Campaign,
            Self::Timeline | Self::Combatants | Self::Combat => Scope::Encounter,
            Self::Entities
            | Self::Transforms
            | Self::Rng
            | Self::Tick
            | Self::Interners
            | Self::Area
            | Self::Creatures
            | Self::Movers
            | Self::Nav
            | Self::Continuations
            | Self::Dialogues => Scope::Area,
        }
    }
}

/// How long a store's contents live (A2.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// Lives with the campaign.
    Campaign,
    /// Lives with the loaded area.
    Area,
    /// Lives with one encounter.
    Encounter,
}

/// A handler's declared change set (A1.4); bit `i` is `Store::ALL[i]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StoreSet(u16);

impl StoreSet {
    /// The set that declares no store.
    pub const EMPTY: StoreSet = StoreSet(0);

    /// This set plus `store`; idempotent.
    pub const fn with(self, store: Store) -> StoreSet {
        StoreSet(self.0 | (1u16 << (store as u8)))
    }

    /// Whether `store` is in this set.
    pub const fn contains(self, store: Store) -> bool {
        self.0 & (1u16 << (store as u8)) != 0
    }
}
```

`StoreSet(u16)` uses one bit per store (`context.rs:99,107,112`); there are 15
stores today (`context.rs:47`).

### Registry — verbatim

`crates/crpg-sim/src/operation/registry.rs:19-42`:

```rust
/// Whether an operation takes a target (A1.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetRule {
    /// The operation has no target.
    Forbidden,
    /// The operation needs a target.
    Required,
    /// The target may be present or absent.
    Optional,
}

/// A trusted Rust handler (Reading 5): a target rule, a declared change set, a
/// precondition on the live world and a run on the staged clone.
#[derive(Debug, Clone, Copy)]
pub struct OperationHandler {
    /// Whether the call carries a target.
    pub target: TargetRule,
    /// Every store the run may change (A1.4).
    pub changes: StoreSet,
    /// Step 4: read-only, on the live world, outside the unit budget.
    pub precondition: fn(&World, &Operation) -> Result<(), HandlerRefusal>,
    /// Step 5: on the staged clone, through the context.
    pub run: fn(&mut OperationContext<'_>, &Operation) -> Result<(), HandlerRefusal>,
}
```

`crates/crpg-sim/src/operation/registry.rs:72-77`:

```rust
/// The host's one registry (A1.2): built once, never changed.
#[derive(Debug, Clone)]
pub struct OperationRegistry {
    store: ActionSignatureStore,
    entries: BTreeMap<String, Entry>,
}
```

`Entry` (`registry.rs:53-60`) is `Combat(CombatVerb)` or `Handler(OperationHandler)`.
Key methods:

- `OperationRegistry::new(bundle, signatures, handlers) -> Result<Self, RegistryError>`
  at `registry.rs:94-158`; built-ins from `builtin_table()` are prepended to the
  signature store and entries (`:143-151`) and count toward
  `MAX_ACTION_SIGNATURES` (`:100`). Fault order: `TooManyOperations` (`:100`),
  `BadOperationId` (`:108`), `EngineNamespace` (`:113`), `DuplicateId` (`:127`),
  `HandlerWithoutSignature` (`:133`), `SignatureWithoutHandler` (`:138`),
  `Signature` (`:151`).
- `OperationRegistry::builtins()` at `registry.rs:161-164`; `identity()` `:167-169`;
  `signature()` `:172-174`; `ids()` `:177-179`.
- `admit(&self, operation: &Operation) -> Result<(), OperationRefusal>` at
  `registry.rs:188-190`.
- `pub(crate) fn check(&self, operation: &Operation) -> Result<(&Entry, String), OperationRefusal>`
  at `registry.rs:194-221`: id grammar `is_operation_id` (`:198`), lookup
  `UnknownOperation` (`:201-202`), `write_call` under the registry's own identity
  (`:204-207`), `MAX_OPERATION_CALL_BYTES` (`:208-210`), target rule (`:211-219`);
  on success returns the entry and canonical call text.
- The registry is passed by reference and stored in neither `World` nor
  `HistoryWorld` (`crates/crpg-sim/AGENTS.md:386`; the two structs' fields are
  `world.rs:72-127` and `history.rs:102-115`).

### Built-in table (names, lines) — verbatim

`crates/crpg-sim/src/operation/builtins.rs:146-183`:

```rust
/// The built-in signatures and entries, ascending by id.
pub(super) fn builtin_table() -> Vec<(ActionSignature, Entry)> {
    let bare = |id: &str| ActionSignature {
        action_id: id.to_owned(),
        parameters: Vec::new(),
    };
    vec![
        (bare(COMBAT_END_TURN), Entry::Combat(CombatVerb::EndTurn)),
        (bare(COMBAT_STOP), Entry::Combat(CombatVerb::Stop)),
        (
            ActionSignature {
                action_id: COMBAT_USE_ABILITY.to_owned(),
                parameters: vec![ActionParameter {
                    name: ABILITY.to_owned(),
                    value_type: ValueType::ObjectRef,
                    required: true,
                }],
            },
            Entry::Combat(CombatVerb::UseAbility),
        ),
        (
            ActionSignature {
                action_id: REST_TAKE.to_owned(),
                parameters: vec![ActionParameter {
                    name: REST.to_owned(),
                    value_type: ValueType::ObjectRef,
                    required: true,
                }],
            },
            Entry::Handler(OperationHandler {
                target: TargetRule::Forbidden,
                changes: StoreSet::EMPTY.with(Store::Creatures),
                precondition: rest_precondition,
                run: rest_run,
            }),
        ),
    ]
}
```

| built-in | table line | entry | target rule | declared changes |
|---|---|---|---|---|
| `combat.end_turn` (`builtins.rs:153`) | `builtins.rs:153` | `Entry::Combat(CombatVerb::EndTurn)` | `Forbidden` (`builtins.rs:82`) | `COMBAT_CHANGES` (`builtins.rs:34-39`) |
| `combat.stop` (`builtins.rs:154`) | `builtins.rs:154` | `Entry::Combat(CombatVerb::Stop)` | `Forbidden` (`builtins.rs:82`) | `COMBAT_CHANGES` |
| `combat.use_ability` (`builtins.rs:155-165`) | `builtins.rs:155-165` | `Entry::Combat(CombatVerb::UseAbility)` | `Required` (`builtins.rs:81`) | `COMBAT_CHANGES` |
| `rest.take` (`builtins.rs:166-181`) | `builtins.rs:166-181` | `Entry::Handler(...)` | `Forbidden` (`builtins.rs:176`) | `StoreSet::EMPTY.with(Store::Creatures)` (`builtins.rs:177`) |

- `COMBAT_CHANGES` (`builtins.rs:32-39`):
  `StoreSet::EMPTY.with(Store::Timeline).with(Store::Rng).with(Store::Combatants).with(Store::Combat).with(Store::Interners)`.
- `rest_precondition` `builtins.rs:121-132` refuses `rest.in_encounter` when
  `world.combat().is_some()`, then `rest.no_record` when
  `world.creatures().get(operation.actor).is_none()`. `rest_run`
  `builtins.rs:134-144` calls
  `context.refresh_record_pools(operation.actor, RefreshEvent::Rest(RestId(*rest)))`.
- `the_table_is_ascending_and_complete` pins the four ids in order:
  `crates/crpg-sim/src/operation/tests.rs:57-66`.
- `CombatAction::to_operation` is `builtins.rs:87-119`; `CombatVerb::action` is
  `builtins.rs:52-77`; `CombatVerb::target_rule` `builtins.rs:78-85`.
- `OperationContext` (`operation/context.rs:122-219`) wraps `&'w mut World`,
  `actor`, `target`, `units_left`, `exhausted`; `read`/`stage` cost one unit,
  `refresh_record_pools` costs one unit, and the first call past the budget
  sets `exhausted` (`operation/context.rs:116-121, 123-219`).

### Staged apply and commit — verbatim

`crates/crpg-sim/src/history/apply.rs:34-96`:

```rust
    /// A1.3 steps 1, 2 and 4–7 for one operation; a refusal commits nothing.
    ///
    /// In order: the registry's id and argument checks (`registry.check`, a
    /// refusal returned as is); the handler's precondition on the live world
    /// (`Precondition`); the handler's run on one staged clone through an
    /// [`OperationContext`] (`Budget` whenever the unit budget was exhausted,
    /// whatever the run returned, else `Run`); the declared-change check
    /// (`NotAllowedChange`, first undeclared store in `Store::ALL` order); and
    /// the commit of `Operation` followed by each drained legacy event in drain
    /// order (`Commit`). Every refusal leaves the wrapper byte-identical: the
    /// staged clone, its RNG draws and its entity allocation are discarded.
    /// Steps 3 (authority) and 8 (publication) are the host's.
    pub fn apply_operation(
        &mut self,
        registry: &OperationRegistry,
        operation: &Operation,
    ) -> Result<Applied, OperationRefusal> {
        let (entry, call) = registry.check(operation)?;
        let handler = match entry {
            Entry::Combat(verb) => {
                return match self.apply_combat(&verb.action(operation)) {
                    Ok(outcome) => Ok(Applied::Combat(outcome)),
                    Err(CombatStop::Precondition(error)) => Err(OperationRefusal::Precondition(
                        HandlerRefusal::Combat(error),
                    )),
                    Err(CombatStop::Run(error)) => {
                        Err(OperationRefusal::Run(HandlerRefusal::Combat(error)))
                    }
                    Err(CombatStop::Undeclared(store)) => {
                        Err(OperationRefusal::NotAllowedChange { store })
                    }
                    Err(CombatStop::Commit(error)) => Err(OperationRefusal::Commit(error)),
                };
            }
            Entry::Handler(handler) => handler,
        };
        (handler.precondition)(&self.world, operation).map_err(OperationRefusal::Precondition)?;
        let mut staged = self.world.clone();
        let mut context = OperationContext::new(&mut staged, operation.actor, operation.target);
        let ran = (handler.run)(&mut context, operation);
        if context.exhausted() {
            return Err(OperationRefusal::Budget);
        }
        ran.map_err(OperationRefusal::Run)?;
        if let Some(store) = self.world.undeclared_change(&staged, handler.changes) {
            return Err(OperationRefusal::NotAllowedChange { store });
        }
        let drained = staged.events_mut().drain();
        let tick = staged.tick();
        let mut events = Vec::with_capacity(drained.len() + 1);
        events.push(HistoryEvent::Operation {
            id: operation.id.clone(),
            actor: operation.actor,
            target: operation.target,
            call,
        });
        for envelope in &drained {
            events.push(translate_legacy(&envelope.payload));
        }
        self.commit(staged, events, tick)
            .map_err(OperationRefusal::Commit)?;
        Ok(Applied::Done)
    }
```

`apply_combat` (`history/apply.rs:106-130`): `validate_action(&self.world, action)`
on the live world (`:110`), one clone `let mut world = self.world.clone()`
(`:111`), `perform_action_tracked(&mut world, action)` (`:112-113`),
`self.world.undeclared_change(&world, COMBAT_CHANGES)` (`:114-116`), drains
events (`:117`), builds events from `resolved_event`, drained legacy and
`push_transition` (`:119-126`), then `self.commit(world, events, tick)` (`:127-128`).
Combat built-ins journal no `Operation` envelope (`history/apply.rs:105`;
`operation/builtins.rs:4-8`).

`World::undeclared_change` — `crates/crpg-sim/src/world.rs:1485-1514`:

```rust
impl World {
    /// The first store of [`Store::ALL`] that `declared` does not hold and
    /// whose field differs between `self` and `staged` (A1.4).
    ///
    /// Compares each of the fifteen stores by `==`, in `Store::ALL` order,
    /// skipping the declared ones; the drained event queue is never compared.
    /// A new `World` field joins `Store` and this match in the same change.
    pub(crate) fn undeclared_change(&self, staged: &World, declared: StoreSet) -> Option<Store> {
        Store::ALL
            .into_iter()
            .filter(|store| !declared.contains(*store))
            .find(|store| match store {
                Store::Entities => self.entities != staged.entities,
                Store::Transforms => self.transforms != staged.transforms,
                Store::Timeline => self.timeline != staged.timeline,
                Store::Rng => self.rng != staged.rng,
                Store::Tick => self.tick != staged.tick,
                Store::Combatants => self.combatants != staged.combatants,
                Store::Combat => self.combat != staged.combat,
                Store::Interners => self.interners != staged.interners,
                Store::Area => self.area != staged.area,
                Store::Creatures => self.creatures != staged.creatures,
                Store::Movers => self.movers != staged.movers,
                Store::Nav => self.nav != staged.nav,
                Store::Continuations => self.continuations != staged.continuations,
                Store::Dialogues => self.dialogues != staged.dialogues,
                Store::Quests => self.quests != staged.quests,
            })
    }
}
```

`HistoryWorld::commit` — `crates/crpg-sim/src/history/world.rs:767-844`:

```rust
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
```

### How a built-in stages and how a failed declared-change check rolls back (AT26)

1. Steps 1–2 run `registry.check` before anything is cloned or mutated
   (`history/apply.rs:51`); a combat built-in delegates to `apply_combat`
   (`:52-67`).
2. A handler built-in's step 4 runs on the live `&self.world`
   (`history/apply.rs:70`).
3. Step 5 clones the whole `World` (`let mut staged = self.world.clone()`,
   `history/apply.rs:71`) and builds the one `OperationContext` over that clone
   (`:72`); the handler mutates only through the context. `apply_combat` clones
   similarly (`:111`).
4. Step 6 calls `self.world.undeclared_change(&staged, handler.changes)`; the
   first changed store not in `handler.changes`, in `Store::ALL` order, is
   `NotAllowedChange { store }` (`history/apply.rs:78-80`, `world.rs:1492-1513`).
   For combat, `COMBAT_CHANGES` is passed (`history/apply.rs:114-116`).
5. On any refusal at steps 4–7 the function returns without calling `commit`;
   `self.world`, `self.pending`, `self.next_seq` and `self.version` are untouched
   because `commit` is their only writer (`history/world.rs:839-842`; contract
   `crates/crpg-sim/AGENTS.md` invariant 14). `commit` itself checks all string,
   sequence, count and byte limits before writing any field
   (`history/world.rs:773-839`). A refused operation therefore leaves the
   wrapper byte-identical (documented `history/apply.rs:43-44`; tested by
   `an_undeclared_store_is_refused` `crates/crpg-sim/tests/operation_apply.rs:214`
   and `p4_atomic_refusals_leave_wrapper_byte_identical`
   `crates/crpg-sim/tests/operation_apply_contract.rs:704`).

## 5. Area load, unload and travel today

### Creation, dropping, saving, restoring

- Sim `World`: constructors `World::new` `crates/crpg-sim/src/world.rs:985-1004`,
  `World::new_in_area` `world.rs:1011-1016`, `Default` `world.rs:1516-1521`;
  validated serde `Deserialize` `world.rs:168-977`. No `impl Drop` exists for
  `World` or `HistoryWorld` (grep over `crates/crpg-sim/src`, `crpg-server/src`,
  `crpg-persist/src` finds none).
- Sim `HistoryWorld`: `HistoryWorld::new` `crates/crpg-sim/src/history/world.rs:33-41`,
  `new_in_area` `history/world.rs:45-50`, `Default` `history/world.rs:847-851`;
  validated deserializer `crates/crpg-sim/src/history/de.rs:1080-1204`; read-only
  `world()` `history/world.rs:188-190`. No public `&mut World` escape exists
  (`history/world.rs:180-187`).
- No "unload" or "travel" function or production caller exists today: grep for
  `transfer_entity`/`transfer_history_entity` finds only their definitions and
  re-export (`crates/crpg-sim/src/area.rs:176-254`, `crates/crpg-sim/src/lib.rs:39`);
  no `crpg-server` or `crpg-persist` file calls them. The only mention of an
  unloaded area's owner is `World`'s doc comment naming the absent `Campaign`
  (`world.rs:67-68`).
- `transfer_entity` `crates/crpg-sim/src/area.rs:176-209`: `preflight` `:113-159`,
  reads source meta/transform/creature/mover (`:182-190`), clones both worlds
  (`:191-192`), despawns source, spawns destination (`:193-195`), copies
  transform/creature/mover (`:196-205`), then assigns both (`:206-207`).
- `transfer_history_entity` `crates/crpg-sim/src/area.rs:219-254`: same preflight
  (`:224`), clones both full wrappers (`:236-237`), typed `despawn` (`:238-240`)
  and `spawn_with_creature` (`:242-244`), `attach_transform` (`:245-247`),
  `attach_mover` (`:248-250`), publishes both only if both succeed (`:251-252`);
  a source journal failure is `SourceHistory`, a destination one
  `DestinationHistory` (`area.rs:238-244`). Each wrapper keeps its own journal
  and clock; no cross-area sequence exists (`area.rs:217-218`).
- Server `Host` owns exactly one `HistoryWorld`: `history: HistoryWorld` at
  `crates/crpg-server/src/host.rs:1058`; `Host::new` uses
  `HistoryWorld::new(seed)` (`host.rs:1112-1114`); `Host::from_history` requires
  an empty journal and calls `assemble` (`host.rs:1119-1128`); `assemble` builds
  `OperationRegistry::builtins()` (`host.rs:1130-1134`); `Host::restore`
  rebuilds a host from validated parts (`host.rs:1168-1187`); `history()` returns
  `&HistoryWorld` crate-visibly (`host.rs:1276-1278`); `authority_hash` is
  `history_hash(&self.history)` (`host.rs:1220-1222`).
- Server checkpoint: `Host::save_checkpoint` `crates/crpg-server/src/host/ops.rs:338`;
  `checkpoint::encode` `crates/crpg-server/src/checkpoint.rs:131-172` serializes
  `CheckpointOut` (`:107-115`) or `CheckpointOutHostRecords` (`:119-128`),
  embedding `history: &HistoryWorld` (`:112`, `:124`);
  `load_checkpoint` `checkpoint.rs:176-225` deserializes through
  `CheckpointSeed`, validates, and calls `Host::restore` (`:215-224`).
- Server save: `HOST_SAVE_VERSION = 1` `crates/crpg-server/src/save.rs:43`;
  `encode_host_save` `save.rs:165-192` writes the header then the checkpoint
  verbatim (`:190`); `decode_host_save` `save.rs:196-269` validates the header
  and calls `checkpoint::load_checkpoint` (`:262`); `save_host_file`
  `save.rs:272-284`; `load_host_file` `save.rs:287`.
- Persist envelope: `SAVE_FORMAT_VERSION = 1` `crates/crpg-persist/src/envelope.rs:17`;
  the envelope is payload-neutral and never encodes or inspects a `World`,
  `HistoryWorld` or checkpoint (crate invariant 1; `envelope.rs:1-9`);
  `encode_envelope` `envelope.rs:129`; `decode_envelope` `envelope.rs:160`.

### `EntityId` allocation and reload survival

- `EntityId` is `{ index: u32, generation: u32 }` with private fields, serde
  `try_from = "EntityIdRepr"` (`crates/crpg-core/src/entity.rs:58-86`);
  deserialization rejects generation 0 and `u32::MAX` (`entity.rs:79-85`).
- `World::spawn` allocates from the arena: `self.entities.insert(meta)`
  (`crates/crpg-sim/src/world.rs:1049-1054`); `despawn` removes it
  (`world.rs:1069-1071`).
- Arena allocation rules (`crates/crpg-core/src/entity.rs:142-168`): ascending
  index iteration (invariant 1, `:151-154`), lowest free index reuse else append
  (invariant 2, `:155-159`), dead ids stay dead (invariant 3, `:160-161`),
  generations never wrap and `u32::MAX` retires the slot (invariant 4, `:162-166`).
- `GenerationalArena<T>` serializes as `ArenaRepr { slots, free }` where `free:
  BTreeSet<u32>` (`entity.rs:135-140`); the free list is serialized on purpose
  and validated against the slots on load, so both existing ids and the next
  allocation survive a reload (`entity.rs:135-140`; `crates/crpg-core/AGENTS.md`
  "the free list is serialized"). `World`'s `entities` field is therefore
  restored by `WorldRepr` (`world.rs:140`).
- `transfer_entity` gives the moved entity a new destination `EntityId`
  (`area.rs:173-175,195,208`); the returned id "may equal the old one
  numerically; it belongs to the destination area" (`area.rs:173-174`).
- `transfer_history_entity` returns the new destination id (`area.rs:223,242-244,253`)
  and journals source `Despawned` plus destination `Spawned` atomically
  (`area.rs:211-218`).

## 6. Restore and checkpoints

- Sim: there is **no** `restore`, `snapshot` or `checkpoint` function on
  `World`, `HistoryWorld` or any sim module (grep over `crates/crpg-sim/src`
  finds only serde `Deserialize` impls: `world.rs:168`, `history/de.rs:1080-1204`).
  `Campaign::restore` does not exist (`Campaign` does not exist). Test helper
  `snapshot(history: &HistoryWorld) -> Vec<u8>` lives only in
  `crates/crpg-sim/src/history/tests.rs:266` and
  `crates/crpg-sim/tests/history.rs:26`.
- History schema version: `pub const HISTORY_VERSION: u32 = 4;`
  `crates/crpg-sim/src/history.rs:66`; `HISTORY_VERSION_V1 = 1` `:68`,
  `HISTORY_VERSION_V2 = 2` `:70`, `HISTORY_VERSION_V3 = 3` `:72`;
  `MAX_OPERATION_CALL_BYTES = 4_096` `:74`; `MAX_HISTORY_BYTES = 1_048_576` `:60`,
  `MAX_HISTORY_PAGE = 256` `:62`, `MAX_HISTORY_STRING_BYTES = 256` `:64`.
- New wrappers start at `HISTORY_VERSION_V1` (`history/world.rs:33-41`, version
  field `:35`); `commit` upgrades by `self.version.max(required)`
  (`history/world.rs:828-839`), v4 on any `Operation` event (`:828-829`).
- Loader version rules — `crates/crpg-sim/src/history/de.rs:1139-1182`: accepts
  only 1, 2, 3 or `HISTORY_VERSION` (`:1139-1145`); a v1 wrapper rejects a v2
  event or an RT clock (`:1146-1162`); a version below 3 rejects a v3 event
  (`:1163-1172`); a version below 4 rejects a v4/`Operation` event (`:1173-1182`);
  then `next_seq != 0` (`:1183`), `acknowledged < next_seq` (`:1186`), empty
  inner events (`:1191`), and `validate_journal` (`:1196`). The wrapper decoder
  rejects duplicate, unknown and missing keys (`history/de.rs:1085-1138`).
- Version pin lines asserting `HISTORY_VERSION == 4` (11 assertions):
  `crates/crpg-sim/tests/history_join.rs:822`, `history_v2.rs:623`,
  `history_v2_contract.rs:468`, `history_v3_golden.rs:112`,
  `movement_turn.rs:1138`, `movement_turn_contract.rs:647`,
  `operation_apply_contract.rs:425`, `:774` (two lines in that file),
  `operation_event.rs:292`, `operation_event_contract.rs:263`
  (`crates/crpg-sim/AGENTS.md` "Known traps": eleven pinning tests).
- Migration/loader tests: `src/history/tests.rs`
  `operation_strings_are_bounded_at_commit` `:795`,
  `operation_commit_upgrades_to_4_and_sticks` `:845`,
  `operation_and_moved_in_one_commit_upgrade_to_4` `:914`,
  `operation_and_moved_reload_at_4_only` `:934`,
  `every_envelope_encoding_site_is_accounted_for` `:1266-1303`;
  `tests/history.rs` `checkpoint_continuation` `:716`,
  `full_hash_field_sensitivity` `:761`, `load_rejects_corrupt_journal` `:797`
  (which pins the v5 rejection), `load_bounds_retained_storage` `:1120`,
  `wrapper_matches_legacy_world` `:1184`; `tests/history_v2.rs` r18 tests at
  `:600`, `:629`, `:654`, `:681`, `:718`; `tests/history_v2_contract.rs`
  `h3_version_lifecycle` `:467` and `h4_loader_rules` `:520`;
  `tests/history_join.rs` `:808`, `:899`, `:949`; `tests/movement_turn.rs`
  `:635`, `:782`; `tests/movement_turn_contract.rs` `:646`, `:717`, `:1177`;
  `tests/operation_apply_contract.rs` `p5_version_upgrades_to_4_only_on_commit`
  `:773`; `tests/operation_event.rs` `:259`; `tests/operation_event_contract.rs`
  `:190`.
- Server checkpoint versions: `CHECKPOINT_VERSION = 1`
  `crates/crpg-server/src/checkpoint.rs:54`,
  `CHECKPOINT_VERSION_HOST_RECORDS = 2` `checkpoint.rs:56`; version 1 is written
  unless a host record is retained (`checkpoint.rs:143-166`); the loader accepts
  both (`checkpoint.rs:72-77`). Save format versions: `HOST_SAVE_VERSION = 1`
  `crates/crpg-server/src/save.rs:43`; `SAVE_FORMAT_VERSION = 1`
  `crates/crpg-persist/src/envelope.rs:17`.

## 7. Hashes and goldens

### Hash sites

- `state_hash(world: &World) -> [u8; 32]` — `crates/crpg-sim/src/hash.rs:37-49`:
  asserts every transform position/velocity `is_finite()` (`:38-45`), then
  `serde_json::to_vec(world)` and `blake3::hash(&bytes)` (`:46-48`). No
  exclusions; absence-skip is a shape choice, not an exclusion (`hash.rs:10-18`,
  `:24-28`).
- `history_hash(world: &HistoryWorld) -> [u8; 32]` — `crates/crpg-sim/src/history.rs:117-139`:
  asserts finite transforms (`:128-135`), then `serde_json::to_vec(world)` over
  the complete wrapper in declaration order (`version`, `world`, `acknowledged`,
  `next_seq`, `pending`) and `blake3::hash` (`:136-138`). `Journal` serializes
  only the envelope sequence, never the cached `bytes` (`history/journal.rs:83-92`;
  `history.rs:76-91`). No exclusions.
- `Host::authority_hash` returns `history_hash(&self.history)`
  (`crates/crpg-server/src/host.rs:1220-1222`).
- Replay: `play_replay` `crates/crpg-testkit/src/replay.rs:371` calls
  `state_hash(&world)` per tick at `:394`; `play_and_verify` `:442-448`.
- Non-finite float panics are part of the contract (`hash.rs:30-36`,
  `history.rs:124-126`); `crpg-sim` permits `f32` only for spatial
  `Transform` positions/velocities (root `AGENTS.md`; determinism lint).

### Goldens and tests that move if a field is added to `World` or the history

Any serialized `World` field added or changed moves `state_hash` and
`history_hash` (no exclusions, above), so every stored golden and shape pin
below is sensitive:

Sim goldens (`crates/crpg-sim/tests/goldens/`, one file per target
`.x86_64-pc-windows-msvc.txt` and `.x86_64-unknown-linux-gnu.txt`):

| golden | test (file:line) |
|---|---|
| `history_v1` | `history_golden` `crates/crpg-sim/tests/history_golden.rs:184`; portable `history_portable_shape_and_repeatability` `:237` |
| `history_v2` | `history_v2_golden` `crates/crpg-sim/tests/history_v2_golden.rs:186`; portable `history_v2_portable_shape_and_repeatability` `:239` |
| `history_v3` | `history_v3_golden` `crates/crpg-sim/tests/history_v3_golden.rs:170`; portable `history_v3_portable_shape_and_repeatability` `:223` |
| `movement_v1` | `movement_golden` `crates/crpg-sim/tests/movement_golden.rs:164`; portable `movement_portable_shape_and_repeatability` `:217` |
| `surface_v1` | `surface_golden` `crates/crpg-sim/tests/surface_golden.rs:76`; portable `surface_portable_shape_and_repeatability` `:126` |

- Operation routing golden-equivalence test: `golden_schedules_run_through_operations`
  `crates/crpg-sim/tests/operation_golden.rs:51-68` compares routed
  `state_hash` sequences/journals/`history_hash` with the direct runs; companion
  `routed_runs_journal_no_operation_envelope` `:74`.
- Testkit goldens (`crates/crpg-testkit/goldens/`): `combat_basic_...`,
  `replay_basic_...`, `srd_lite_...` (Windows and Linux files); compared in
  `native_target_golden_replay` at
  `crates/crpg-testkit/tests/combat_replay.rs:1015`,
  `crates/crpg-testkit/tests/replay_golden.rs:28`,
  `crates/crpg-testkit/tests/srd_replay.rs:1123`. Replay fixtures:
  `crates/crpg-testkit/fixtures/{combat_basic.replay, combat_srd.replay,
  replay_basic.replay}`.
- CLI black-box replay/golden tests (`crates/crpg-cli/tests/`):
  `replay.rs` `replay_matches_native_golden_on_windows` `:141`,
  `replay_matches_native_golden_on_linux` `:162`,
  `replay_default_golden_sibling_on_native_target` `:183`;
  `combat_replay.rs` `combat_matches_native_golden_with_explicit_paths` `:302`,
  `combat_default_golden_sibling_beside_private_replay` `:331`;
  `srd_replay.rs` `srd_matches_native_golden_with_explicit_paths` `:287`,
  `srd_default_golden_sibling_beside_private_replay` `:316`.
- JSON key/shape pins: `base_keys` `crates/crpg-sim/tests/continuation.rs:72-83`
  (pins `entities, transforms, timeline, events, rng, tick`),
  `absent_state_is_not_serialized` `continuation.rs:107-133` (adds
  `continuations`, `dialogues`, `quests`),
  `b1_absent_state_is_not_serialized`
  `crates/crpg-sim/tests/continuation_contract.rs:154-186`,
  `unbound_legacy_bytes_unchanged`
  `crates/crpg-sim/tests/interest_facts.rs:173-215` (unbound omits `area`; bound
  differs only by `area`).
- Wrapper/field sensitivity tests: `full_hash_field_sensitivity`
  `crates/crpg-sim/tests/history.rs:761`, `wrapper_matches_legacy_world`
  `history.rs:1184`, `checkpoint_continuation` `history.rs:716`, round-trip tests
  `crates/crpg-sim/src/world/tests.rs:107`, `:178`, oracle snapshot
  `crates/crpg-sim/src/history/tests.rs:288-289`; server tests compare
  `authority_hash` across save/restore in `crates/crpg-server/tests/host_save.rs`
  (`:456`, `:477-478`, `:509`, `:528`, `:549-550`).
- Factual: no stored golden or fixture under those lists contains the key
  `"quests"` today (ADR-0039 `docs/adr/0039-crpg-range-and-scope.md:908-912`).

## 8. Field-classification today

- **No compile-time forcing of every `World` field exists today.** `World`'s
  fields are private (`crates/crpg-sim/src/world.rs:72-127`), so no external
  exhaustive destructuring of `World` is possible; no `#[deny(...)]` attribute
  exists anywhere under `crates/crpg-sim/src` (grep finds none; the root carries
  only `#![forbid(unsafe_code)]` and `#![warn(missing_docs)]`,
  `crates/crpg-sim/src/lib.rs:1-2`), and `tools/lint` has no `World`-field
  classification check (only the determinism/deps lints; no such test under
  `tools/lint`).
- What does exist is exhaustive over `Store`, not over `World` fields:
  - `Store` enum with 15 variants in field order (`operation/context.rs:12-43`);
  - fixed `Store::ALL: [Store; 15]` (`context.rs:47-63`);
  - exhaustive `Store::scope(self) -> Scope` with no wildcard arm (`context.rs:67-83`);
  - exhaustive `World::undeclared_change` match over the 15 `Store` variants
    (`world.rs:1492-1513`), documented "A new `World` field joins `Store` and
    this match in the same change" (`world.rs:1491`);
  - test `every_store_is_compared` iterates `Store::ALL` in order and checks the
    first undeclared difference (`crates/crpg-sim/src/world/tests.rs:122-173`);
  - test `stores_and_scopes` (`crates/crpg-sim/tests/operation_registry.rs:473-513`;
    includes a `_ => Scope::Area` wildcard) and
    `g5_stores_and_scopes` (`crates/crpg-sim/tests/operation_registry_contract.rs:588-646`)
    pin the 15-store list and scopes; the latter spells all 15 entries
    explicitly (`:606`).
- Gaps (facts):
  - `WorldRepr` (`world.rs:134-166`) is a plain `#[derive(Deserialize)]` struct
    with no `#[serde(deny_unknown_fields)]` and no exhaustive destructuring;
    `World::Deserialize` reads it (`world.rs:168-170`), so adding a `World` field
    without touching `Store`/`scope`/`undeclared_change` compiles.
  - `World::script_only_change` is an explicit 12-field comparison
    (`transforms`, `timeline`, `rng`, `tick`, `combatants`, `combat`, `interners`,
    `area`, `creatures`, `movers`, `nav`, `dialogues`; `world.rs:1453-1482`); it
    deliberately does not compare `quests`, `events`, the arena free list or
    generations (`world.rs:1446-1452`), and a new `World` field is invisible to
    it until added.
  - `preflight` in `area.rs:113-159` checks an explicit list of fields
    (`area`, `contains`, `combatants`, `timeline`, `transforms`, `creatures`,
    `continuations`, `dialogues`), not an exhaustive match.
  - Contract note: ADR A2.6 (`docs/adr/0039-crpg-range-and-scope.md:917-920`)
    says tests destructure `World` and campaign state with no wildcard in
    `script_only_change`, transfer preflight and the scope table, so an
    unclassified field fails the build. Today's code matches only on `Store` in
    `scope`/`undeclared_change`/`every_store_is_compared`; the other two are
    explicit field lists.

## 9. Risks

- Adding any field to `World` (even absence-skipped) changes `state_hash` and
  `history_hash` bytes because there are no exclusions (`hash.rs:37-49`,
  `history.rs:127-139`) and moves every golden listed in section 7
  (`hash.rs:10-18`); AT10 requires absence-compatibility instead.
- `WorldRepr` has no `deny_unknown_fields` (`world.rs:138-166`), so an older
  build silently drops an unknown `World` key, unlike the history wrapper's
  exact-key decoder (`history/de.rs:1085-1138`); `World` fields are private
  (`world.rs:72-127`).
- A `Campaign` wrapper around area `HistoryWorld`s must keep the empty-campaign
  hash equal to today's `history_hash` (`host.rs:1220-1222`,
  `history.rs:127-139`; ADR A2.5 `docs/adr/0039-crpg-range-and-scope.md:872-878`).
- `StoreSet` is a `u16` with bit `1u16 << (store as u8)`
  (`operation/context.rs:99,107,112`); 15 stores exist today, so a 16th store
  exhausts the bits; a new store/field must join `Store` (`context.rs:12-43`),
  `Store::ALL` (`:47-63`), `scope` (`:67-83`) and `undeclared_change`'s match
  (`world.rs:1492-1513`) together (tests `world/tests.rs:122-173`,
  `operation_registry.rs:473-513`, `operation_registry_contract.rs:588-646`).
- `script_only_change` compares an explicit 12-field list and deliberately skips
  `quests` (`world.rs:1446-1482`); a new campaign or `World` field is unchecked
  by `run_script` until added there (`crates/crpg-sim/AGENTS.md` T168a trap).
- History schema changes touch `HISTORY_VERSION = 4` (`history.rs:66`), the
  loader's version predicates (`history/de.rs:1139-1182`), `commit`'s upgrade
  rule (`history/world.rs:823-839`), and the eleven `HISTORY_VERSION == 4`
  assertions in section 6; ADR S-set covers a campaign save section absent when
  empty (`docs/adr/0039-crpg-range-and-scope.md:1626-1641`).
- Any new built-in or `builtin_table` row changes `OperationRegistry::builtins()`,
  registry `identity()`, `MAX_ACTION_SIGNATURES` counting and the table test
  (`operation/builtins.rs:147-183`,
  `operation/registry.rs:99-101,161-169`,
  `operation/tests.rs:57-66`); `operation ids` stay engine-namespace-checked at
  registry construction (`operation/registry.rs:113-120`).
- `Host` holds exactly one `HistoryWorld` (`host.rs:1058`) embedded verbatim in
  checkpoints and saves (`checkpoint.rs:107-172`, `save.rs:43,165-262`), so
  replacing it with `Campaign` changes checkpoint/save JSON and
  `authority_hash` (`host.rs:1220-1222`); checkpoint version constants are
  `checkpoint.rs:52-56`.
- `commit` is the only writer of world, journal, `next_seq` and `version` and
  validates everything before writing (`history/world.rs:767-844`); staged
  campaign state committed with an area must pass through it (or a single
  joint commit point) to keep AT26's byte-identical rollback
  (`history/apply.rs:43-44`).
- Tick order is a hand-written list in `run_systems` (encounter clock, wait,
  timeline, movement; `tick.rs:60-73`); `tick.rs:3-8` declares that order
  serial territory and changes global behaviour.
- No `HashMap`/`HashSet` anywhere; no floats in `crpg-sim` except spatial `f32`
  `Transform` positions/velocities, with finiteness asserted before hashing
  (`hash.rs:30-45`, `history.rs:128-135`; root `AGENTS.md`); a campaign variable
  store must use ordered containers and integer/`Fx16_16` values.
- ADR S-set / compatibility: any change to schema, `World`, tick order or
  protocol is S-set or H-filter in its own contract
  (`docs/adr/0039-crpg-range-and-scope.md:1624-1649`); row F0c-1 is tagged `C,
  S` (`:1799`).
- Server capture worst-case new-event bounds `MAX_NEW_EVENTS_PER_COMMAND = 3`
  and `MAX_NEW_EVENTS_PER_COMMAND_RT = 4`
  (`crates/crpg-server/src/capture.rs:47-51,486-487`) assume today's journaled
  event shapes; new journaled operation/travel events may change those bounds.
- Operation call text is bounded twice: `MAX_OPERATION_CALL_BYTES`
  (`history.rs:74`) at `registry.check` (`operation/registry.rs:204-210`) and on
  `commit` (`history/world.rs:783-791`); nothing under `src/history/` may encode
  JSON (T8 guard `src/history/tests.rs:1266-1303`).

## Agent log

- 2026-12-24 (UTC) · opencode/deepseek-v4.1-flash-free + T184-facts · Wrote the F0c-1 fact pack covering `World`/`HistoryWorld`, variables, the T182 operation path, area transfer, checkpointing, hashes/goldens, field classification and risks with file:line citations.
