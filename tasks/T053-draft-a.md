# T053 — event IR interpreter in `crpg-script` (blind draft A)

Status: **draft, 2026-12-01 (UTC). Not approved.** Blind draft A for the
architect's T053 contract; nothing here is a decision. Route: implement
(doc-only), Session 117, slot 5. Contract inputs: ADR-0038 §E E1–E5 and §R R4,
R6, R8, R9; D17; D21; the spec sections in `tasks/T053-facts.md`; the merged
`crates/crpg-script` T029b surface; T052's persisted continuation.

Citation convention (T140/T052): a bare `:N` is a line of the file cited
earlier in the same item. `u(n)` is the `Ulid` parsed from 25 `0`s plus digit
`n`; `e(i)` is `EntityId` index `i`, generation 1.

## Task

Run authored `EventGraph` pages on the authoritative server when the event their
entry trigger names, without polling. One page is one `EventGraph` (ADR-0038 E1,
`docs/adr/0038-authoring-ux.md:380-385`): a trigger with a subject, then ordered
conditions and actions. The host calls `Interpreter::advance` once per tick
after `run_systems` (`crates/crpg-sim/src/tick.rs:64-73`) with the events it
drained. `advance` matches by trigger kind and subject, runs each page on one
staged `World` clone inside the D17 slice budget, dispatches `Action` nodes
against declared signatures and trusted bindings, and commits at the page
boundary or at a `Wait`. A `Wait` mints a T052 `ScriptContinuation`
(`crates/crpg-sim/src/continuation.rs:24-31`) with a relative count; stage 2
(`:99-103`) counts it down and the next `advance` resumes with a fresh budget. No
live interpreter, Lua stack or coroutine is ever saved (D17,
`tasks/POST-T018-DECISIONS.md:381-382`).

Only `crpg-script` changes: a host-driven interpreter, not a `crpg-sim` stage,
because `crpg-sim` cannot depend on `crpg-script` (`tools/lint/deps.py:50`) and
T052 already stores, counts and reports without resuming (`tasks/T052.md:66-72`).
No condition is polled: a page fires only from the event slice
(`docs/adr/0038-authoring-ux.md:394-396`).

## Parts

| Part | Crate | Scope | Size (source + tests) | S-set | Review |
|---|---|---|---|---|---|
| T053 | `crpg-script` | one new interpreter module, one new effect-binding module, the catalog and matcher, budgets, one shipped action, docs | ~700 + ~900 | no: no `World` or tick-order change (`docs/IMPLEMENTATION_PLAN.md:93`) | architect review plus a mutant run on `src/interpreter.rs`; one fix round |

Order: T053 alone. There is no sim, data or host part (Reading 1); `crpg-sim`,
`crpg-data` and `crpg-server` are untouched.

### T053 owns (full repository paths)

- `crates/crpg-script/src/interpreter.rs` and `crates/crpg-script/src/effects.rs`
  (new): the catalog and matcher, `ScriptEvent`, `Interpreter`, budgets,
  reports and faults; the effect table, `ScriptEffect`, `ADVANCE_QUEST` and
  `advance_quest`.
- `crates/crpg-script/src/lib.rs`: `pub mod effects;`, `pub mod interpreter;`
  and the root re-exports.
- `crates/crpg-script/tests/interpreter.rs` and `tests/interpreter_contract.rs`
  (new: the implementer and two-keys suites) plus `tests/support/ir.rs` (ULID,
  graph, quest, world and signature builders).
- `docs/architecture/crpg-script.md` (new "Event IR interpreter (T053)" section;
  the scope paragraph `:5-18` loses "no graph interpreter"),
  `crates/crpg-script/AGENTS.md` (surface, invariants, traps, the host-driven
  stage-6 note), and `docs/architecture/README.md` only if its crate row needs
  the new modules.

goldens: none new, none moved.

## Readings

1. **One part, no new sim state.** T052 added `{graph,node,remaining}`
   (`crates/crpg-sim/src/continuation.rs:24-31`) and its countdown (`:99-103`);
   D17's "separate earlier sim task" is T052 (`tasks/T052.md:66-72`). The
   resume point suffices because `Wait` is spine-only (Reading 7), so no frame
   survives a save. *Rejected:* `resume: Vec<ScriptFrame>` (it changes
   `crates/crpg-sim/tests/continuation.rs:31-37` and
   `crates/crpg-server/tests/host_script_state.rs:37-43` in a second crate, and
   every field is hashed state); a second frame store (it can disagree). A later
   task adds frames as `tasks/T052.md:94-101` permits.

2. **Host-driven `advance`, not a tick stage.** Spec §10 stage 6
   (`docs/CRPG_ENGINE_SPEC.md:952`) cannot be a sim stage because `crpg-sim`
   cannot depend on `crpg-script` (`tools/lint/deps.py:50`). The host calls
   `advance` after the tick; the interpreter never ticks or mutates outside the
   `World` handed in. *Rejected:* a sim stage calling upward; a thread or timer
   (nondeterministic).

3. **An explicit event slice, never the world's queue.** `EventQueue` has
   `push` and clearing `drain` only (`crates/crpg-core/src/event.rs:115-128`), so
   reading without draining replays and draining steals from history and net;
   the host drains once and fans out, as `crpg-net` does with a cloned queue and
   per-peer cursors (`crates/crpg-net/tests/support/driver.rs:728`). *Rejected:*
   the interpreter draining `events_mut`; a per-consumer cursor in core.

4. **`ScriptEvent` is the vocabulary; `from_sim` is the one bridge.** `SimEvent`
   has only `Spawned`, `Despawned`, `Died`
   (`crates/crpg-sim/src/event.rs:22-46`); nothing raises area, interaction,
   dialogue, combat, item or quest events. Quest and `Custom` events are
   host-fed; the interpreter synthesizes `QuestStateChanged` for its own commits
   (B-16). *Rejected:* new `SimEvent` variants (a sim decision; T052 enqueues
   nothing for quests, `tasks/T052.md:367-370`); matching `World` every tick
   (polling, `docs/adr/0038-authoring-ux.md:394-396`).

5. **Triggers: `Death`, `QuestStateChange`, `Custom`; the rest refused at
   startup.** The others have no event (`crates/crpg-sim/src/event.rs:23-46`)
   and `Timer` needs a schedule this contract does not define. *Rejected:*
   matching them against `Spawned`/`Despawned`; accepting them and never firing.
   Unsupported pages fail `UnsupportedTrigger`.

6. **`Condition`, `Branch`, `CallScript` refused.** The first two carry opaque
   `expr` (`crates/crpg-data/src/ir.rs:86-109`) and no evaluator exists;
   `CallScript` is T055's Lua (`docs/IMPLEMENTATION_PLAN.md:352`). *Rejected:* a
   tiny `expr` grammar (it cannot satisfy E2(c),
   `docs/adr/0038-authoring-ux.md:387-396`); treating a refused node as false.
   E2(c) stays unmet (Open Question 1).

7. **`Wait` only on the top-level spine.** With no frames the continuation is
   `(graph, next node, remaining)`, sound only when the wait is reached from
   `start` through `Next` edges, never a `Sequence` child or `CallGraph`. The
   catalog refuses `WaitWithoutNext` and `WaitNotOnSpine`. *Rejected:* frames
   (1); resuming `Wait(0)` in the same call (unbounded budget resets).

8. **One slice, one staged `World` clone; commit at completion or `Wait`.**
   T029b's transactional shape (`crates/crpg-script/src/bindings.rs:392-449`) at
   page granularity makes D17's "discard staged effects" exact
   (`tasks/POST-T018-DECISIONS.md:388-392`). *Rejected:* mutating the caller's
   world (an abort leaves half a page); one clone per tick (an aborted page
   discards committed pages).

9. **Two trusted tables: T029b's unchanged plus a new effect table.** T029b
   returns `Vec<CombatAction>` (`crates/crpg-script/src/bindings.rs:48-49`) and
   dispatch validates `EndTurn { actor }` (`:419`), so a dead subject fails
   `Actor` and no handler writes a quest. `EffectBindings` applies the same
   rules to `ScriptEffect`s; an `Action` id routes effect-first, then combat,
   else `CatalogError::InvalidCall` at startup. *Rejected:* quest variants in
   `CombatAction`; changing T029b's frozen surface
   (`crates/crpg-script/AGENTS.md:11-16`).

10. **T053 ships `AdvanceQuest` only.** E4's page must run here
    (`docs/adr/0038-authoring-ux.md:405-407`) and no earlier contract supplies a
    non-combat action. The handler returns `SetQuestState`; the interpreter
    applies it to the clone against the authored state/move table, pinning
    R4(b)'s run-time refusal (`docs/adr/0038-authoring-ux.md:724-734`). T054
    owns dialogue and the full machine (`docs/IMPLEMENTATION_PLAN.md:291`).
    *Rejected:* T054-only (E4 would not run); an unchecked raw write (R4(b)).

11. **Aggregate schedule: due continuations first (ascending `EntityId`), events
    in caller order, pages ascending `Ulid`; at most 256 slices.** D17 leaves the
    per-tick aggregate to this task (`tasks/POST-T018-DECISIONS.md:390-392`).
    *Rejected:* one budget for the tick (D17 bounds a slice); an unbounded pass.
    Overflow defers due continuations and drops unrun triggers, reported.

12. **Determinism is structural.** No `HashMap`, float, clock, thread, I/O or
    state outside `World`; the catalog sorts, the host resolves subjects, and an
    abort touches only its clone. *Rejected:* caching matches across ticks
    (stale); an interpreter-side hash (the sim's `state_hash` stays the
    instrument, `crates/crpg-sim/src/hash.rs:37`).

## Interface

All items are public from `crpg-script`; `interpreter` and `effects` are new
modules re-exported beside `bindings` (`crates/crpg-script/src/lib.rs:13-18`).
Every data type derives `Debug, Clone, PartialEq, Eq` (`SubjectFacts` also
`Default`); every error's `Display` is its variant name and it implements
`std::error::Error`.

```rust
// interpreter.rs — bounds; the three execution limits are D17's
// (tasks/POST-T018-DECISIONS.md:383-387).
pub const MAX_CATALOG_GRAPHS: usize = 1024;   pub const MAX_GRAPH_NODES: usize = 4096;
pub const MAX_GRAPH_EDGES: usize = 4096;      pub const MAX_QUEST_STATES: usize = 1024;
pub const MAX_NODE_DISPATCHES: u32 = 1024;    pub const MAX_EXECUTION_UNITS: u32 = 100_000;
pub const MAX_CALL_DEPTH: u32 = 32;           pub const MAX_EFFECTS_PER_ACTION: usize = 32;
pub const MAX_SLICES_PER_ADVANCE: usize = 256;
/// T167's future trigger subject (ADR-0038 D7, docs/adr/0038-authoring-ux.md:476-477).
pub enum TriggerSubject {
    Any, Placement(Ulid), Prefab(Ulid), Tag(String), Quest { quest: Ulid, state: Ulid },
}
/// One authored page (`crates/crpg-data/src/ir.rs:13-35`) and its subject.
pub struct CatalogEntry { pub graph: EventGraph, pub subject: TriggerSubject }
/// One authored quest (`crates/crpg-data/src/document.rs:239-283`).
pub struct QuestMove { pub from: Option<Ulid>, pub to: Ulid }
pub struct QuestRule {
    pub quest: Ulid, pub entry: Ulid, pub states: Vec<Ulid>, pub moves: Vec<QuestMove>,
}
/// Campaign facts the host resolves once per call; T167 data is not read here.
pub struct SubjectFacts {
    pub prefab_of: BTreeMap<Ulid, Ulid>,      // placement -> prefab
    pub tags_of: BTreeMap<Ulid, Vec<String>>, // placement -> sorted, distinct
}
/// The interpreter's event vocabulary; `from_sim` is the one sim bridge.
pub enum ScriptEvent {
    Died { entity: EntityId, placement: Ulid },
    QuestStateChanged { quest: Ulid, state: Ulid, subject: Option<EntityId> },
    Custom { id: String, subject: Option<EntityId> },
}
impl ScriptEvent {
    /// `Died` when `event` is `SimEvent::Died` and its entity maps to a
    /// placement; `None` for `Spawned`/`Despawned` and unmapped entities.
    pub fn from_sim(event: &SimEvent, placement_of: &BTreeMap<EntityId, Ulid>) -> Option<Self>;
}

pub struct GraphCatalog { /* private */ }
impl GraphCatalog {
    /// Validates entries, quest rules and both trusted tables at startup.
    pub fn new(
        entries: Vec<CatalogEntry>, quests: Vec<QuestRule>,
        effects: EffectBindings, combat: Option<ActionBindings>,
    ) -> Result<Self, CatalogError>;
    /// Pages matching `event`, ascending `EventGraph.id`, registration order
    /// irrelevant; pure and effect-free.
    pub fn matching(&self, event: &ScriptEvent, facts: &SubjectFacts) -> Vec<Ulid>;
    pub fn graph(&self, id: Ulid) -> Option<&CatalogEntry>;
    pub fn quest_rule(&self, quest: Ulid) -> Option<&QuestRule>;
    pub fn effect_bindings(&self) -> &EffectBindings;
    pub fn combat_bindings(&self) -> Option<&ActionBindings>;
}
/// Startup refusal; fields are never printed by `Display`.
pub enum CatalogError {
    TooManyGraphs { count: usize, limit: usize }, DuplicateGraph { graph: Ulid },
    TooManyNodes { graph: Ulid, count: usize, limit: usize },
    TooManyEdges { graph: Ulid, count: usize, limit: usize },
    DuplicateNode { graph: Ulid, node: Ulid }, MissingStart { graph: Ulid, node: Ulid },
    DanglingEdge { graph: Ulid, from: Ulid, to: Ulid },
    UnsupportedTrigger { graph: Ulid, trigger: &'static str }, SubjectKindMismatch { graph: Ulid },
    UnsupportedNode { graph: Ulid, node: Ulid, kind: &'static str },
    WaitWithoutNext { graph: Ulid, node: Ulid }, WaitNotOnSpine { graph: Ulid, node: Ulid },
    CallGraphMissing { graph: Ulid, node: Ulid, target: Ulid }, CallGraphCycle { graph: Ulid },
    CallGraphArgsUnsupported { graph: Ulid, node: Ulid },
    InvalidCall { graph: Ulid, node: Ulid, error: SignatureError },
    DuplicateQuestRule { quest: Ulid }, TooManyQuestStates { quest: Ulid, count: usize },
    UnknownQuestMove { quest: Ulid, from: Option<Ulid>, to: Ulid },
}
/// Stateless: every byte the interpreter changes lives in `World`.
pub struct Interpreter;
impl Interpreter {
    /// Runs due continuations, then `events`, under D17 budgets. Never reads,
    /// drains or mutates `World`'s event queue.
    pub fn advance(
        world: &mut World, catalog: &GraphCatalog,
        events: &[ScriptEvent], facts: &SubjectFacts,
    ) -> AdvanceReport;
}
pub struct AdvanceReport { pub slices: Vec<SliceReport>, pub overflow: Option<Overflow> }
pub struct SliceReport { pub source: SliceSource, pub graph: Ulid, pub outcome: SliceOutcome }
pub enum SliceSource { Continuation { entity: EntityId }, Trigger { event: usize, page: usize } }
pub enum SliceOutcome {
    Completed { dispatches: u32, units: u32, applied: u32 },
    Suspended { entity: EntityId, at: Ulid, remaining: u64 },
    Faulted(ScriptFault),
}
pub enum Overflow {
    SlicesDeferred { due: usize },      // due beyond the cap stayed for the next call
    TriggersDropped { events: usize, pages: usize }, // dropped and never retried
}
/// One slice's failure; the slice's staged clone is discarded.
pub enum ScriptFault {
    BudgetExceeded { limit: BudgetLimit }, UnknownNode { graph: Ulid, node: Ulid },
    StaleContinuation { entity: EntityId, graph: Ulid },
    QuestRefused { quest: Ulid, from: Option<Ulid>, to: Ulid }, NoActor { graph: Ulid, node: Ulid },
    Effect(EffectError), Continuation(ContinuationError),
}
pub enum BudgetLimit { NodeDispatches, ExecutionUnits, CallDepth, EffectsPerAction }
```

```rust
// effects.rs — the T053 effect table; the same shape as T029b
// (crates/crpg-script/src/bindings.rs:137-238), a different output.
pub const ADVANCE_QUEST: &str = "quest.advance";
pub struct EffectContext<'a> { /* world, subject, both private */ }
impl<'a> EffectContext<'a> {
    pub fn world(&self) -> &'a World;
    /// The trigger's placement, if the event named one; `None` on a resume.
    pub fn subject(&self) -> Option<Ulid>;
}
/// A declared world effect; the interpreter applies it, never the handler.
pub enum ScriptEffect { SetQuestState { quest: Ulid, state: Ulid } }
pub type EffectHandler =
    for<'a> fn(&EffectContext<'a>, &ActionCall) -> Result<Vec<ScriptEffect>, EffectError>;
pub struct EffectBinding { pub signature: ActionSignature, pub handler: EffectHandler }
pub struct EffectBindings { /* private; immutable after new */ }
impl EffectBindings {
    pub fn new(
        declarations: ActionSignatureStore, identity: ActionBundleIdentity,
        bindings: Vec<EffectBinding>,
    ) -> Result<Self, EffectBindingError>;
    pub fn declarations(&self) -> &ActionSignatureStore;
    pub fn contains(&self, action_id: &str) -> bool;
    /// Validates the call against the stored identity, then runs one handler
    /// with a read-only context; returns effects and applies nothing.
    pub fn dispatch(
        &self, world: &World, call: &ActionCall, subject: Option<Ulid>,
    ) -> Result<Vec<ScriptEffect>, EffectBindingError>;
    /// Builds the table with only the T053 `ADVANCE_QUEST` handler bound.
    pub fn with_advance_quest(
        declarations: ActionSignatureStore, identity: ActionBundleIdentity,
    ) -> Result<Self, EffectBindingError>;
}
pub enum EffectError { Refused, InvalidValue }
pub enum EffectBindingError {
    BundleMismatch, TooManyBindings, DuplicateBinding { action_id: String },
    UnknownBinding { action_id: String }, MissingBinding { action_id: String },
    SignatureMismatch { action_id: String }, Call(SignatureError),
    Handler(EffectError), EffectLimit,
}
pub fn advance_quest(
    context: &EffectContext<'_>, call: &ActionCall,
) -> Result<Vec<ScriptEffect>, EffectError>;
```

## Behaviour

- **B-1 Catalog validation, in this order.** `GraphCatalog::new` checks graph
  count, duplicate `EventGraph.id` (lexically first), per-graph node/edge counts
  and duplicate node ids, `start` membership, every `Edge` endpoint
  (`crates/crpg-data/src/ir.rs:161-170`), each trigger and subject, each node
  body, `CallGraph` targets and cycles, each `Action` call through the effect
  table then the combat table (`crates/crpg-data/src/action_signatures.rs:605-609`),
  then quest rules (duplicate quest, state count, declared move endpoints,
  `from: None` only to `entry`). The first failure returns; nothing is partial.
- **B-2 Supported triggers.** Only `Death`, `QuestStateChange` and `Custom`
  (`crates/crpg-data/src/ir.rs:44-73`). Every other kind, including `Timer`, is
  `UnsupportedTrigger { trigger }` carrying the lower-case wire spelling; such a
  page never enters a catalog.
- **B-3 Subject matching.** `Any` matches every event of its trigger.
  `Placement(p)` matches `Died { placement: p }`; `Prefab(c)` matches when
  `facts.prefab_of[placement] == c`; `Tag(t)` matches when
  `facts.tags_of[placement]` contains `t` (sorted, distinct; an absent entry is a
  non-match, never a panic); `Quest { quest, state }` matches only an equal
  `QuestStateChanged`. `Quest` is legal only on `QuestStateChange` and the other
  three only on `Death`; `Custom` requires `Any`. Any other pairing is
  `SubjectKindMismatch` at startup.
- **B-4 No polling, one event source.** `advance` reacts only to its `events`
  argument; it never calls `World::events`/`events_mut` and never drains the
  queue (`crates/crpg-core/src/event.rs:115-128`). `ScriptEvent::from_sim` maps
  `SimEvent::Died` with a known placement to `Died` and yields `None` for
  `Spawned`/`Despawned` and unmapped entities
  (`crates/crpg-sim/src/event.rs:22-45`); a page never fires from those two.
- **B-5 Aggregate order.** (1) Due continuations, ascending `EntityId` as
  `World::due_continuations` already returns them
  (`crates/crpg-sim/src/world.rs:1308-1319`); (2) `events` in caller order; for
  each, matching pages ascending `EventGraph.id`. Registration order never
  affects `matching` or `SliceReport`s. B-8's appended pages run last.
- **B-6 One staged clone per slice.** A slice clones the live `World`, writes
  only the clone, and commits by assigning it back at completion or at a `Wait`.
  A fault drops the clone; the live world keeps exactly the earlier slices'
  commits, so no half-applied page can leak (Reading 8).
- **B-7 Action routing.** An `Action` id resolves in the effect table first,
  then in `ActionBindings`, and its call is validated at catalog construction, so
  a bad call is a startup diagnostic with `SignatureError`'s code and pointer
  (E2(f)) and no run-time validation can fail. An effect call runs
  `EffectBindings::dispatch` with `EffectContext::subject` = the trigger's
  placement and applies each returned `ScriptEffect` to the clone. A combat call
  runs T029b `ActionBindings::dispatch`
  (`crates/crpg-script/src/bindings.rs:409-449`) on the clone with the event's
  `entity` as actor, unchanged and transactional. A trigger or resume with no
  entity cannot use the combat table and faults `NoActor`.
- **B-8 Effects and quest moves.** `SetQuestState { quest, state }` applies to
  the clone only if `QuestRule` allows it: unknown quest, undeclared `state`,
  `from: None` to anything but `entry`, or a `(Some(from), to)` absent from
  `moves` is `QuestRefused`, which faults and drops the slice (R4(b),
  `docs/adr/0038-authoring-ux.md:729-733`). `from == to` is a recorded no-op
  success, not a move. A committed change with a different state appends
  `QuestStateChanged { quest, state, subject: None }` after the current queue,
  capped by `MAX_SLICES_PER_ADVANCE`; an unchanged state appends nothing.
  `World::set_quest_state` keeps ascending order
  (`crates/crpg-sim/src/world.rs:1391-1404`).
- **B-9 `Sequence`.** Children run in authored order
  (`crates/crpg-data/src/ir.rs:110-115`); each is a node entry with its own
  dispatch and units, and a child's `Next` continues the sequence. After the last
  child the block follows its own `Next` port. An absent child id is
  `DanglingEdge`. Nested `Sequence` is allowed and counts against depth; `Wait`
  in a child is `WaitNotOnSpine`.
- **B-10 `CallGraph`.** The callee's `start` runs with depth + 1, sharing both
  counters and the clone; on return the caller's `Next` continues. An absent
  target is `CallGraphMissing`; any cycle, including a self-call, is
  `CallGraphCycle` at startup, so recursion cannot occur at run time. Nonempty
  `args` are `CallGraphArgsUnsupported` (Open Question 2). Exceeding
  `MAX_CALL_DEPTH` aborts with `BudgetLimit::CallDepth`.
- **B-11 Refused node kinds.** `Condition`, `Branch` and `CallScript` are opaque
  expressions or T055's Lua (`crates/crpg-data/src/ir.rs:92-136`,
  `docs/IMPLEMENTATION_PLAN.md:352`). Each is `UnsupportedNode { kind }` at
  startup (`condition`, `branch`, `call_script`) with graph and node ids. They
  never run and are never treated as false or skipped, so E2(c) is unmet in T053
  (Open Question 1).
- **B-12 `Wait` and resume.** A `Wait` is legal only on the top-level `Next`
  spine reachable from `start`; otherwise `WaitNotOnSpine`, and without a `Next`
  edge `WaitWithoutNext`. Running it commits the clone, calls
  `World::spawn_continuation(ScriptContinuation { graph, node, remaining: ticks })`
  (`crates/crpg-sim/src/world.rs:1321-1327`) exactly once (one `Spawned`), and
  ends the slice `Suspended`. `remaining` counts down once per tick in stage 2
  (`crates/crpg-sim/src/continuation.rs:95-103`); the first `advance` after it
  reaches `0` resumes at the `Wait`'s `Next` target with a fresh budget.
  `ticks == 0` is due at the next `advance`, never inside the creating call.
- **B-13 Budget accounting.** Each node entry costs 1 dispatch and 1 unit; each
  `Action` adds 1 unit per `DataValue` node in its arguments (a map, list or
  scalar is one node, counted iteratively:
  `crates/crpg-data/src/action_signatures.rs:44-49`); each applied effect adds 1
  unit; each nested level adds 1 depth. The first value above
  `MAX_NODE_DISPATCHES`, `MAX_EXECUTION_UNITS`, `MAX_CALL_DEPTH` or
  `MAX_EFFECTS_PER_ACTION` aborts the slice with `BudgetExceeded { limit }`,
  discards its clone and leaves earlier slices committed (D17,
  `tasks/POST-T018-DECISIONS.md:388-392`). Exactly 1024 dispatches and 100,000
  units succeed; 1025 and 100,001 abort.
- **B-14 Per-call cap.** At most 256 slices run in one `advance`, counting
  completed, suspended and faulted alike. Due continuations are attempted first;
  when the cap is reached mid-continuations the rest stay at `remaining == 0` and
  report `Overflow::SlicesDeferred`; mid-events, the rest report
  `Overflow::TriggersDropped` and are never retried (Reading 11).
- **B-15 Faults are per slice.** `ScriptFault` never aborts the call: the report
  carries it, the clone is dropped, later slices still run, and the live world
  has no trace of the failed page. `AdvanceReport.slices` is in execution order;
  a `Wait` commit is the only commit before completion.
- **B-16 Quest event coverage.** Every quest change the interpreter commits
  raises B-8's `QuestStateChanged`, so a "quest enters state" page can act in the
  same call; host-fed quest changes match identically. Nothing else synthesizes
  events, and other systems' changes are the host's to feed (R4(e),
  `docs/adr/0038-authoring-ux.md:742-744`).
- **B-17 Determinism.** The interpreter holds no state, allocates no ids, reads
  no clock, thread, I/O or environment, and uses no `HashMap`/`HashSet` or float.
  Catalog and quest rules sort by ULID and `SubjectFacts` maps are `BTreeMap`.
  Same world, catalog, events and facts give byte-identical reports and identical
  `state_hash` values (`crates/crpg-sim/src/hash.rs:37`); a save at a `Wait`
  reloads into the same continuation and commit.
- **B-18 Resumed slices have no actor or subject.** A resume has no originating
  event, so `EffectContext::subject()` is `None` and the combat table is
  unavailable (`NoActor`). An `Action` after a `Wait` must be an effect that
  needs no subject; anything else faults that slice without touching the world.
  This is a T053 limitation, not an invitation to store a subject.

## Errors

`Display` for every error is its variant name only; fields are never printed,
so no authored text reaches a log or a wire. `source()` returns the wrapped
`SignatureError`, `ContinuationError` or `EffectError` where one exists.

| Type | When | World effect |
|---|---|---|
| `CatalogError` | `GraphCatalog::new` | none: a pure constructor |
| `EffectBindingError` | `EffectBindings::new`/`with_advance_quest`, or `dispatch` | none: `dispatch` takes `&World` and applies nothing |
| `EffectError` | inside an effect handler | none: wrapped as `EffectBindingError::Handler` or `ScriptFault::Effect` |
| `ScriptFault` | one executing slice | that slice's clone is dropped; earlier slices stay committed |
| `CatalogError::InvalidCall` / `EffectBindingError::Call` | a malformed or mismatched `ActionCall` | none: `validate_call`'s code and pointer are preserved unchanged |

`InterpreterError` is deliberately absent: no whole-call failure exists. Catalog
faults are startup errors and every run-time refusal is one slice's
`ScriptFault` (B-15); a stale continuation is reported, not repaired (Open
Question 3).

## Tests

Each case names a control and the exact value it asserts; `u(n)` and `e(i)` are the convention above, `q(1)` is a quest ULID and `s(a)`/`s(b)` states.

- **T-1 `catalog_refuses_unsupported_trigger_and_kind`.** Controls: a `Death` + `Action` page builds. Fails if: `AreaEnter` gives `UnsupportedTrigger { trigger: "area_enter" }`; a `Condition` node gives `UnsupportedNode { kind: "condition" }`; `Branch`/`CallScript` give their kinds; a graph with no `start` node gives `MissingStart`.
- **T-2 `catalog_refuses_wait_off_spine`.** Controls: `start -> Wait -> Action` on `Next` builds. Fails if: `Wait` with no `Next` gives `WaitWithoutNext`; `Wait` as a `Sequence` child or inside a called graph gives `WaitNotOnSpine`; both name the exact node.
- **T-3 `subject_matching_is_exact_and_order_free`.** Controls: `Any` matches `Died`; `Placement(u(1))` matches only that placement. Fails if: `Prefab(u(2))` matches through `prefab_of` and not without an entry; `Tag("wolf")` matches a sorted fact and not a different tag; `Quest { q(1), s(a) }` matches only that pair; reversing catalog order yields the same `Vec<Ulid>`.
- **T-4 `no_polling_reads_only_the_slice`.** Control: one queued `Died` envelope plus `events = &[from_sim(died)]` fires one page. Fails if: with `events = &[]` the report has zero slices and `world.events().len()` is unchanged; a queued `Spawned` fires nothing.
- **T-5 `aggregate_order_is_continuations_then_events_then_pages`.** Two due continuations at `e(3)`/`e(7)`, two events, two pages registered in reverse id order. Fails if `slices` is not exactly `e(3), e(7)`, event 0 page `u(5)`, event 0 page `u(9)`, event 1.
- **T-6 `slice_fault_leaves_earlier_commits_and_drops_its_own`.** Pages A (`s(a)`), B (forbidden move), C (`s(b)`) fire from one event. Fails if: outcomes are `Completed`, `Faulted(QuestRefused)`, `Completed`; final `quest_state(q(1))` is `Some(s(b))`, proving B left nothing.
- **T-7 `effect_applies_and_advance_quest_round_trip`.** Control: the same catalog with no event leaves `quests()` empty. Fails if: `Death(u(1)) -> quest.advance{q(1), s(completed)}` gives `vec![QuestProgress { quest: q(1), state: s(completed) }]` and `Completed { applied: 1, .. }`.
- **T-8 `quest_rule_refusals`.** Control: `None -> entry`, `entry -> s(b)` and `entry -> entry` all succeed. Fails if: `None -> s(b)` and `s(b) -> s(a)` (no move) are `QuestRefused`; each refusal leaves `quest_state` identical.
- **T-9 `wait_suspends_commits_and_resumes`.** Page sets `s(a)`, `Wait { ticks: 3 }`, then `s(b)`. Fails if: the creating call reports `Suspended { remaining: 3 }` and commits `s(a)`; after `tick` 1, 2 and 3 `remaining` is 2, 1, 0 and the advance after tick 3 resumes at `Next` and commits `s(b)`.
- **T-10 `wait_zero_is_next_call_not_same_call`.** Control: `Wait { ticks: 0 }` commits the preceding effect. Fails if: the creating call returns `Suspended { remaining: 0 }` and runs nothing after the `Wait`; the next `advance` resumes it; 1024 nodes, a `Wait`, then 1024 more completes, proving a fresh budget.
- **T-11 `node_dispatch_budget_boundary`.** Control: 1024 `Action` nodes give `Completed { dispatches: 1024, .. }`. Fails if: 1025 nodes give `Faulted(BudgetExceeded { limit: NodeDispatches })` and the world is unchanged.
- **T-12 `execution_unit_budget_boundary`.** Each `Action` carries a 4000-scalar list, costing 4003 units. Control: 24 actions give `units: 96_072`. Fails if: 25 actions abort at 100,075 with `ExecutionUnits` after 24 applied effects and 25 dispatches — the unit limit, not the dispatch limit.
- **T-13 `call_depth_and_cycle`.** Control: a 32-deep `CallGraph` chain completes. Fails if: the 33rd level faults `CallDepth`; a chain back to an earlier graph is `CatalogError::CallGraphCycle` at startup, before any event.
- **T-14 `slice_cap_defers_due_and_drops_triggers`.** Control: 256 slices run. Fails if: 300 due continuations run exactly 256 and report `SlicesDeferred { due: 44 }`, still at `remaining == 0`; 300 matching pages run exactly 256, report `TriggersDropped { events, pages }` with 44, and a second `advance` with the same event runs none.
- **T-15 `save_load_and_replay_are_identical`.** Save a world at a `Wait` with the bytes T052's round trip pins (`crates/crpg-sim/src/continuation.rs:24-31`). Fails if: advancing after load gives the same `AdvanceReport` and `state_hash` as the never-saved world, including committed quest state.
- **T-16 `resumed_action_without_actor_faults`.** Control: an effect `Action` after a `Wait` completes. Fails if: a combat-table `Action` after a `Wait` gives `Faulted(NoActor { .. })`, leaves the world byte-identical and does not stop the next slice.
- **T-17 `forged_ids_and_unknown_resume`.** Control: every bound id is accepted. Fails if: an `Action` id absent from both tables is `InvalidCall` at startup; a continuation naming an absent graph gives `Faulted(StaleContinuation)` without mutating the world.

## What must not change

- The T029b surface: `MAX_BINDING_PROPOSALS` (`crates/crpg-script/src/bindings.rs:40`),
  `ActionHandler` (`:48-49`), `ActionBindings` (`:157-160`) and `dispatch`'s
  pinned check order (`:392-415`). `tests/action_bindings.rs` (18 cases) and
  `tests/audit_gaps.rs` (6 cases) pass byte-for-byte.
- T052's `ScriptContinuation { graph, node, remaining }` literal shape
  (`crates/crpg-sim/src/continuation.rs:24-31`) and `wait_system` (`:95-103`),
  the `World` continuation/quest fields and operations
  (`crates/crpg-sim/src/world.rs:1280-1412`), and `tests/continuation.rs`.
- `run_systems` and its order (`crates/crpg-sim/src/tick.rs:64-73`); no stage 6
  is added and `crpg-sim` does not learn about `crpg-script`.
- `crates/crpg-data` source and schema: no new field, tag, migration or
  diagnostic (T167 owns those). No new `SimEvent` variant.
- `tools/lint/deps.py`'s `crpg-script` row (`:52`) and the determinism lint's
  crate list; the crate stays float- and `HashMap`-free.
- No existing golden moves and none is added: `goldens: none`.

## Dependency edges

- `crpg-script -> crpg-core`, `crpg-data`, `crpg-sim`, all already in the
  `ALLOWED` row (`tools/lint/deps.py:52`) and D21
  (`tasks/DECISIONS-2026-09-30.md:51`); `crpg-rules` is permitted but unused.
- Nothing may depend on `crpg-script` upward: `crpg-sim`, `crpg-data` and the
  host keep their edges, and the interpreter stays a caller, never a tick stage
  (Reading 2).
- Dev-only `serde_json` as today (`crates/crpg-script/Cargo.toml:1-16`); no new
  third-party dependency, no `mlua`, no Lua, no `unsafe`, and the root keeps
  `#![forbid(unsafe_code)]` (`crates/crpg-script/src/lib.rs:1`).
- T167 is future and cited only through ADR-0038 D7
  (`docs/adr/0038-authoring-ux.md:476-477`): T053 defines `TriggerSubject` and
  `SubjectFacts` itself and reads no absent `crpg-data` API.

## Definition of done

```text
cargo fmt --all
cargo clippy -p crpg-script --all-targets --locked -- -D warnings
cargo test -p crpg-script --locked
python tools/lint/deps.py
python tools/lint/determinism.py
python -m unittest discover -s tools/lint -p "test_*.py"
git diff --check
```

plus `tests/interpreter_contract.rs` written from this contract alone (sharing
only `tests/support/ir.rs` builders), the architecture section and the AGENTS
surface, invariants and traps. No test is `#[ignore]`d and no golden is written.

## Out of scope

- T054's dialogue engine, dialogue actions and the full quest state machine (`docs/IMPLEMENTATION_PLAN.md:291`); T053 ships one effect and no dialogue.
- T055's `mlua` sandbox and `CallScript` (`docs/IMPLEMENTATION_PLAN.md:352`).
- T073's graph compiler and the M8/T074 visual editor (`docs/IMPLEMENTATION_PLAN.md:353-354`; ADR-0038 E5, `docs/adr/0038-authoring-ux.md:409-411`).
- Every `crpg-data` change T167 owns: tags, the IR trigger-subject field and `QuestTransition.condition`'s removal (`docs/adr/0038-authoring-ux.md:476-477`).
- Any code or other file; only the paths under `### T053 owns` change.

## Open questions

1. **E2(c) is unmet.** `Condition`/`Branch` carry opaque `expr`
   (`crates/crpg-data/src/ir.rs:86-109`) and are refused (B-11).
   *Recommendation:* ship without a condition language; T054's typed conditions
   (or a later expression task) supply the one evaluator.
2. **`CallGraph` arguments.** Nonempty `args` are refused (B-10) because no
   parameter binding exists. *Recommendation:* keep it; a later graph-parameter
   task replaces `CallGraphArgsUnsupported` with acceptance.
3. **Stale continuation.** T052 has no public remove
   (`crates/crpg-sim/src/world.rs:1321-1340`). *Recommendation:* report
   `StaleContinuation` and let the host refuse a mismatched save; add no sim
   operation here.
4. **`Wait(0)` timing.** It resumes next call (B-12). *Recommendation:* keep it;
   same-call resume lets one page reset its budget.
5. **No `InterpreterError`.** Faults are per slice (B-15). *Recommendation:*
   keep `advance` call-infallible; a call-wide error would abort pages that could
   commit.
6. **Where the subject lives.** D7 says the IR half may be T053's
   (`docs/adr/0038-authoring-ux.md:476-477`) but T167 has no file.
   *Recommendation:* keep `CatalogEntry.subject`; when T167 adds the IR field the
   host reads it into the same entry and B-3 is unchanged. `Custom` currently
   requires `Any`.

## Agent log

- 2026-12-01 (UTC) · opencode/deepseek-v4.1-flash-free + T053 draft a · Wrote the blind T053 contract draft: one `crpg-script` part with host-driven `advance`, an explicit event slice, D17 slice budgets, staged-clone commits, a spine-only `Wait`, and one shipped `AdvanceQuest` effect, citing the merged T029b/T052 surfaces and ADR-0038 E/R.

