# T053-draft-b — blind draft of the T053 contract (event IR interpreter, `crpg-script`)

## Task
Give `crpg-script` its event IR interpreter: the function that runs
authored `EventGraph`s when the sim raises the matching event. One trigger
with a subject fires one graph; conditions run in authored order, then
actions run in order as calls against declared action signatures dispatched
through T029b's trusted bindings; `Wait` suspends into a world-owned
serializable continuation that survives save/load and never a live Lua
stack. No condition is ever polled (ADR-0038 E2(e)
(`docs/adr/0038-authoring-ux.md:387`), R4 (`docs/adr/0038-authoring-ux.md:724`)):
triggers fire only on events the sim (or another engine owner) raised, and
waits are bounded `Wait` nodes. Slice budgets follow D17
(`tasks/POST-T018-DECISIONS.md:371`): 1024 node dispatches and 100,000
execution units per resumed trigger slice, nested call depth at most 32;
the per-tick aggregate trigger cap is set here (Reading 5). The MVP quest
page of ADR-0038 E4 (`docs/adr/0038-authoring-ux.md:405`) — "When
`<enemy>` dies, set quest `<q>` to Completed" — runs end to end on this
interpreter (Reading 7). One crate only: `crpg-script`. Not S-set: no
`World` field, no tick-order line and no schema version is touched
(`docs/IMPLEMENTATION_PLAN.md:93`); the interpreter reads and writes
through the existing T052 operations and the host steps it from above the
sim, so no `crpg-sim → crpg-script` edge is created (Reading 1).

## Parts
Single part, **not S-set** (no entry in the
`docs/IMPLEMENTATION_PLAN.md:93` serialized set is touched:
`docs/IMPLEMENTATION_PLAN.md:290` lists T053 as `C → I` with no `S`).

| Part | Crate | Scope | Size (source + tests) | Review |
|---|---|---|---|---|
| T053 | `crpg-script` | new `src/interpreter.rs` (re-exported at root), `ARCHITECTURE`/`AGENTS.md` extension, new `tests/interpreter.rs` + `tests/interpreter_contract.rs` | ~600 + ~900 | Claude reviewer mutant run on `src/interpreter.rs`, one fix round |

Order: T053 alone. It runs alone only in the sense that no second
`crpg-script` task shares its branch; it touches no serialized structure,
so it serializes against nothing.

### T053 owns
- `crates/crpg-script/src/interpreter.rs` (new: the whole Interface)
- `crates/crpg-script/src/lib.rs` (add `pub mod interpreter;` and the re-exports)
- `crates/crpg-script/tests/interpreter.rs` (implementer, new),
  `crates/crpg-script/tests/interpreter_contract.rs` (two-keys writer, new)
- `docs/architecture/crpg-script.md` (new section "Event IR interpreter (T053)"),
  `crates/crpg-script/AGENTS.md` (public API list, invariants, traps)
- goldens: none new, none moved.

## Readings
Design decisions this contract makes. Each needs approval with the contract.

1. **The interpreter lives above the sim and the host steps it; there is no
   stage-6 system in `crpg-sim`.** D17 asks for world-owned continuations
   "in a separate earlier sim task" (`tasks/POST-T018-DECISIONS.md:381`),
   which T052 already delivered; nothing asks the sim to run graphs.
   Spec §10 stage 6 (`docs/CRPG_ENGINE_SPEC.md:952`) names event graphs and
   continuations, but a `run_systems` entry (`crates/crpg-sim/src/tick.rs:64`)
   would be a `crpg-sim → crpg-script` edge, upward against
   `tools/lint/deps.py:52`. So the interpreter is a pure function over
   `&mut World` called by the host after `tick`, fed with the events the
   host drained from `World::events()`
   (`crates/crpg-sim/src/world.rs:1216`) and `due_continuations()`
   (`crates/crpg-sim/src/world.rs:1310`). *Rejected:* a sim-stage runner
   (breaks the dependency spine); host-side polling of conditions (banned by
   R4(c), `docs/adr/0038-authoring-ux.md:735`).
2. **Single part, not S-set.** The interpreter adds no `World` field, moves
   no tick line and changes no schema: continuations, dialogues and quests
   already exist (`crates/crpg-sim/src/continuation.rs:24`,
   `crates/crpg-sim/src/continuation.rs:36`,
   `crates/crpg-sim/src/continuation.rs:46`;
   `crates/crpg-sim/src/world.rs:119`); the countdown already runs at stage 2
   (`crates/crpg-sim/src/tick.rs:68`), and any field T053 is later found to
   need joins as last fields with absence defaults in its own later
   `crpg-sim` part. *Rejected:* a companion S-set sim part now (nothing in
   this contract needs one); postponing the interpreter until one exists
   (T052 closed that gap).
3. **Trigger subjects live in `crpg-data` under T167; T053 only matches what
   the host resolved.** ADR-0038 R6 (`docs/adr/0038-authoring-ux.md:774`)
   gives a trigger one of three subjects — a placement, any placement of a
   creature/item/prop, or a tag — and D7 (`docs/adr/0038-authoring-ux.md:477`)
   makes tags plus the IR subject T167's `crpg-data` work. Concretely T053
   needs from T167: (a) a subject on every `Trigger` variant that names one
   (`crates/crpg-data/src/ir.rs:44` carries none today, `Trigger::Death` at
   `crates/crpg-data/src/ir.rs:65` included); (b) tags on creatures, items,
   props and placements; (c) the `QuestStateChange` trigger
   (`crates/crpg-data/src/ir.rs:54`) keeping its `(quest, state)` identity
   so a page can name "quest `<q>` enters `<state>`" per R4(d)
   (`docs/adr/0038-authoring-ux.md:738`). Until T167 lands the interpreter
   input carries the subject explicitly (`TriggerEvent.subject`, Interface)
   resolved by the host from campaign data; matching itself is pure and
   pinned here (Behaviour B-2). T167's surface is future and cited only as
   ADR-0038. *Rejected:* T053 editing `crates/crpg-data/src/ir.rs` (that is
   T167's crate); inventing a `TriggerContext` payload beyond the authored
   subject (cf. T052 Reading 3, `tasks/T052.md:94`).
4. **Learning of sim events without polling: the host hands a drained,
   ordered event list; the interpreter never reads clocks or scans state.**
   Today the sim raises exactly three `SimEvent`s
   (`crates/crpg-sim/src/event.rs:23`): `Spawned`
   (`crates/crpg-sim/src/event.rs:25`, via `World::spawn` at
   `crates/crpg-sim/src/world.rs:1048` and `spawn_continuation` at
   `crates/crpg-sim/src/world.rs:1323`), `Despawned`
   (`crates/crpg-sim/src/event.rs:29`, via `despawn_tracked` at
   `crates/crpg-sim/src/world.rs:1093`), and `Died`
   (`crates/crpg-sim/src/event.rs:42`, via `perform_action` at
   `crates/crpg-sim/src/combat.rs:4192`). Area enter/exit, interaction,
   combat start/end, item, dialogue and quest changes have no producer
   (`tasks/T053-facts.md:119`). The host drains `World::events()`
   (`EventQueue::drain`, `crates/crpg-core/src/event.rs:50`) once per tick
   and passes the envelopes plus quest moves the interpreter itself raised
   last tick (B-11) as the interpreter's event input; the interpreter
   matches triggers against that list only and never re-reads the queue.
   Every other `Trigger` kind in `crates/crpg-data/src/ir.rs:44` is matched
   by the same table but has no producer yet, so it never fires — which R4(e)
   (`docs/adr/0038-authoring-ux.md:740`) records as a defect of the owning
   task, never a reason to poll. *Rejected:* the interpreter draining the
   queue itself (the queue is the tick loop's); condition watchers or
   periodic re-evaluation (R4(c), `docs/adr/0038-authoring-ux.md:735`).
5. **Aggregate scheduling: at most 128 trigger slices per tick, FIFO, with
   deterministic order; excess waits for the next tick and is never
   dropped.** D17 bounds a slice, "not aggregate triggers per server tick,
   which the interpreter task must separately schedule and cap"
   (`tasks/POST-T018-DECISIONS.md:391`). Order per tick: due continuations
   first (ascending `EntityId`, cf. `due_continuations`,
   `crates/crpg-sim/src/world.rs:1310`), then new trigger firings in
   `(tick, seq)` envelope order, ties by ascending graph `Ulid`
   (`crates/crpg-data/src/ir.rs:13`). The cap counts resumed slices and
   fresh slices together; firing 129 or more in one tick runs the first 128
   and re-queues the rest ahead of next tick's new events. 128 keeps the
   worst-case tick bounded (128 × 1024 node dispatches) while exceeding any
   MVP scene. *Rejected:* uncapped execution (one authored massacre stalls
   the tick); dropping excess silently (loses quest moves); depth-first
   chains within a tick (starves later events; chains resume next tick).
6. **Node coverage: `Action`, `Sequence` and `Wait` execute; `CallGraph`
   nests with shared counters; `CallScript` and opaque `Condition`/`Branch`
   expressions are refused with a pointer diagnostic.** The IR has seven
   bodies (`crates/crpg-data/src/ir.rs:92`): `Condition { expr }`
   (`crates/crpg-data/src/ir.rs:93`), `Action { call }`
   (`crates/crpg-data/src/ir.rs:99`), `Branch { expr, cases }`
   (`crates/crpg-data/src/ir.rs:104`), `Sequence { nodes }`
   (`crates/crpg-data/src/ir.rs:111`), `Wait { ticks }`
   (`crates/crpg-data/src/ir.rs:117`), `CallScript { script_id, args }`
   (`crates/crpg-data/src/ir.rs:122`), `CallGraph { graph_id, args }`
   (`crates/crpg-data/src/ir.rs:128`). `expr` is an opaque `String`;
   no expression language exists until T054/E3
   (`docs/adr/0038-authoring-ux.md:398`, amended by R4:
   quest transitions lose conditions, dialogue conditions stay typed calls).
   So: `Condition` runs only when its `expr` is exactly `true` or `false`;
   any other `expr`, and every `Branch`, is refused as `UnsupportedExpr`
   naming the node id. `CallScript` is refused as `NoLua` (Lua is T055,
   `docs/IMPLEMENTATION_PLAN.md:352`; D17 puts no Lua in the synchronous
   slice, `tasks/POST-T018-DECISIONS.md:374`). `CallGraph` executes inline
   with shared counters and depth + 1. *Rejected:* inventing an expression
   grammar (unreviewed surface); treating opaque conditions as always-true;
   executing `CallScript` without a sandbox.
7. **The MVP quest page needs exactly: `Death` plus placement subject, one
   `Action` (`quest.set_state`), and no T054.** E4
   (`docs/adr/0038-authoring-ux.md:405`) as generalised by R4
   (`docs/adr/0038-authoring-ux.md:724`): "Move to Completed when
   `<enemy>` dies" is an E1 page whose `EventGraph`
   (`crates/crpg-data/src/ir.rs:13`) holds trigger `Death` with the enemy
   placement as subject, zero conditions, and one `Action` naming the
   world-owned quest write. T053 therefore ships two world actions outside
   the combat bindings (Reading 8): `quest.set_state` and `quest.remove`;
   everything dialogue-shaped is T054 (`docs/IMPLEMENTATION_PLAN.md:291`).
   The allowed-move gate of R4(b) (`docs/adr/0038-authoring-ux.md:729`) is
   enforced by T053 at action time against the authored quest's move list
   read from `crpg-data`. *Rejected:* a hardcoded death-to-quest hook
   (ADR-0038 rejects it, `docs/adr/0038-authoring-ux.md:890`); giving the
   whole quest state machine to T053 (that is T054's contract row).
8. **Two action paths: combat actions through the frozen bindings, world
   actions direct on the staged world.** T029b's `ActionBindings::dispatch`
   (`crates/crpg-script/src/bindings.rs:409`) turns one validated
   `ActionCall` (`crates/crpg-data/src/ir.rs:175`) into bounded
   `CombatAction` proposals applied with `perform_action` on a staged clone
   (`tasks/T029b.md:200`). Handlers return `Vec<CombatAction>` only
   (`crates/crpg-script/src/bindings.rs:48`), so a quest write cannot pass
   through them. Every `Action` node is validated with T029a
   `validate_call` (`crates/crpg-data/src/action_signatures.rs:605`) and
   then: ids in the closed `WORLD_ACTIONS` set (`quest.set_state`,
   `quest.remove`) execute directly against the staged `World` through the
   T052 operations (`set_quest_state` at
   `crates/crpg-sim/src/world.rs:1393`, `remove_quest` at
   `crates/crpg-sim/src/world.rs:1407`); every other id goes through
   `ActionBindings::dispatch` on the staged world with the trigger actor.
   `HandlerError::UnsupportedWait`
   (`crates/crpg-script/src/bindings.rs:176`) stays an error, never a
   suspension: suspension is only the IR `Wait` (Reading 9). *Rejected:* a
   second handler table for world actions; routing world writes through
   combat proposals (type error).
9. **Staging: one staged `World` clone per slice; `Wait` commits; abort
   discards back to the last committed boundary.** The T029b pipeline
   already stages on a clone and publishes once
   (`tasks/T029b.md:203`). Each trigger slice clones the caller's world
   once, runs nodes in order, and: at each `Wait` with a valid slice,
   commits staged effects to the caller's world and persists the
   continuation; at trigger end, commits everything; on abort, discards
   staged effects since the last committed boundary (trigger start or the
   last `Wait`) and keeps earlier committed prefixes. *Rejected:* writing
   the caller's world in place; committing only at trigger end (a `Wait`
   that loses its prefix on reload breaks serializable mid-execution,
   `docs/CRPG_ENGINE_SPEC.md:624`).
10. **Continuation records stay exactly T052's shape; the interpreter mints
    them lazily.** `ScriptContinuation { graph, node, remaining }`
    (`crates/crpg-sim/src/continuation.rs:24`) with `node` = the `Wait`
    node resumed after and `remaining` = the `Wait` ticks. No frames,
    locals or subject cache (cf. T052 Reading 3, `tasks/T052.md:94`):
    a `Wait` inside a callee commits the whole slice and the resume
    re-enters the recorded `(graph, node)` path (B-9 pins the rule). The
    holder is minted by `spawn_continuation`
    (`crates/crpg-sim/src/world.rs:1323`) only when the first `Wait` of a
    slice is reached; `Wait`-free graphs never mint. A second `Wait`
    rewrites with `set_continuation`
    (`crates/crpg-sim/src/world.rs:1331`); a finished graph despawns its
    holder with `despawn`. *Rejected:* minting at trigger start; storing a
    call stack (shape growth with no reader).
11. **Budgets count exactly this.** Per resumed slice: one node dispatch per
    node entry (cap 1024, `MAX_NODES_PER_SLICE`), one execution unit per
    node entry plus one per applied combat proposal (cap 100,000,
    `MAX_UNITS_PER_SLICE`), call depth +1 per `CallGraph` frame (cap 32,
    `MAX_CALL_DEPTH`; the top graph is depth 1). `CallScript` never accrues
    Lua units here because it is refused before charging (Reading 6); the
    shared-counter and per-call-ceiling rules of D17
    (`tasks/POST-T018-DECISIONS.md:385`) are restated in B-7 so T055
    inherits pinned counters. The first exceeded limit aborts the slice,
    propagates to the trigger, and discards staged effects since the last
    committed boundary. *Rejected:* charging only dispatches; per-node unit
    tables (unmeasured claims; the flat rule is reviewable).
12. **History integration is a later batch boundary, named here.** T029b
    dispatches on the legacy `World`, "not `HistoryWorld`"
    (`tasks/T029b.md:113`); the interpreter likewise steps `&mut World`
    and stages clones of it. A host whose authority is a `HistoryWorld`
    runs interpreter slices inside its own batch boundary (a later sim/host
    task): this contract journals nothing, versions nothing and emits no
    `HistoryEvent`. *Rejected:* taking `HistoryWorld` in this task (upward-shaped
   API without the T020-style batch design); claiming server journaling works
   without it.

## Interface
Additions only, in `crates/crpg-script/src/interpreter.rs`, re-exported at
the root. Every public item has a doc comment (`#![warn(missing_docs)]`,
`crates/crpg-script/src/lib.rs:2`). No `HashMap`/`HashSet`, no float, no
clock, thread, I/O or RNG; no `crpg-rules` use (see Dependency edges).

```rust
use crpg_core::{EntityId, Tick, Ulid};
use crpg_data::{ActionCall, EventGraph, Trigger};
use std::collections::BTreeMap;

/// Node dispatches allowed per resumed trigger slice (D17).
pub const MAX_NODES_PER_SLICE: usize = 1024;
/// Execution units allowed per resumed trigger slice (D17).
pub const MAX_UNITS_PER_SLICE: u64 = 100_000;
/// Nested `CallGraph` frames allowed below the top graph, top graph excluded.
pub const MAX_CALL_DEPTH: usize = 32;
/// Trigger slices (fresh plus resumed) run per tick; the rest wait (Reading 5).
pub const MAX_TRIGGERS_PER_TICK: usize = 128;
/// Action ids executed directly on the staged `World`, never via bindings.
pub const WORLD_ACTIONS: [&str; 2] = ["quest.set_state", "quest.remove"];

/// A resolved trigger firing. The host resolves the subject from campaign
/// data (Reading 3); matching is pure over this value.
pub struct TriggerEvent {
    /// Which authored trigger fired, by identity.
    pub graph: Ulid,
    /// The fired trigger value (matched against the graph's entry).
    pub trigger: Trigger,
    /// The resolved subject (T167 stores it; here it arrives resolved).
    pub subject: TriggerSubject,
    /// Envelope order of the firing event.
    pub tick: Tick,
    pub seq: u64,
}

/// One of ADR-0038 R6's three subject kinds, host-resolved.
pub enum TriggerSubject {
    /// This one placement ("When Grak dies").
    Placement(Ulid),
    /// Any placement of this prefab creature, item or prop.
    Prefab(Ulid),
    /// Anything carrying this tag.
    Tag(String),
}

/// How the host reaches a due continuation's graph and subject.
pub struct ResumeSeed {
    /// Continuation holder, from `due_continuations`.
    pub holder: EntityId,
    /// The graph and `Wait` node recorded in the holder's record.
    pub graph: Ulid,
    pub node: Ulid,
    /// The subject of the original firing, re-supplied by the host.
    pub subject: TriggerSubject,
}

/// Per-tick interpreter input, assembled by the host (Reading 4).
pub struct TickInput<'a> {
    /// Drained `(tick, seq)` envelopes since the last tick, oldest first.
    pub events: &'a [TriggerEvent],
    /// Graphs by id; every fired or resumed graph must be present.
    pub graphs: &'a BTreeMap<Ulid, EventGraph>,
    /// Deferred firings from a capped earlier tick, oldest first.
    pub carry: &'a [TriggerEvent],
}

/// Per-tick interpreter report.
pub struct TickReport {
    /// One entry per slice run this tick, in run order.
    pub slices: Vec<SliceOutcome>,
    /// Firings not run under the cap, in order, for next tick's `carry`.
    pub deferred: Vec<TriggerEvent>,
    /// Quest moves committed this tick, for the host to re-fire as
    /// `QuestStateChange` events next tick (B-11).
    pub quest_moves: Vec<QuestMove>,
    /// Budget or refusal diagnostics with pointers, in slice order.
    pub diagnostics: Vec<InterpreterDiagnostic>,
}

/// One slice's fate.
pub enum SliceOutcome {
    /// Ran to trigger end; staged effects are committed.
    Completed { graph: Ulid },
    /// Hit `Wait`; staged effects are committed and the holder persists.
    Suspended { graph: Ulid, holder: EntityId, resume_tick: Tick },
    /// Aborted; effects since the last committed boundary are discarded.
    Aborted { graph: Ulid, error: InterpreterError },
}

/// A committed quest write, for event re-fire.
pub struct QuestMove {
    pub quest: Ulid,
    pub from: Option<Ulid>,
    pub to: Ulid,
}

/// A refused slice or refused node, with a location.
pub struct InterpreterDiagnostic {
    pub graph: Ulid,
    pub node: Option<Ulid>,
    pub error: InterpreterError,
    /// Logical RFC 6901 pointer into the graph document, or `""`.
    pub pointer: String,
}

/// Every refusal. The world is unchanged except through committed prefixes.
pub enum InterpreterError {
    /// No graph with this id in the input map.
    UnknownGraph { graph: Ulid },
    /// The fired trigger does not equal the graph's entry.
    TriggerMismatch { graph: Ulid },
    /// The subject does not satisfy the authored subject.
    SubjectMismatch { graph: Ulid },
    /// `Condition` expr is not `true`/`false`, or any `Branch` node.
    UnsupportedExpr { node: Ulid },
    /// `CallScript` (Lua is T055).
    NoLua { node: Ulid, script: String },
    /// Unknown `CallGraph` target, or a cycle back into an active frame.
    BadCallee { node: Ulid, target: Ulid },
    /// A node entry past 1024, a unit past 100,000, or depth past 32.
    BudgetExceeded { what: BudgetKind },
    /// No graph edge for the port the node took.
    DeadEnd { node: Ulid, port: String },
    /// A `quest.*` call that failed `validate_call`.
    BadCall { node: Ulid, inner: SignatureError },
    /// A combat action the bindings refused.
    BindingRefused { node: Ulid, inner: BindingError },
    /// A quest write whose move the authored quest forbids (R4(b)).
    ForbiddenMove { node: Ulid, quest: Ulid, from: Option<Ulid>, to: Ulid },
    /// The actor of a combat action is not live.
    DeadActor { node: Ulid, actor: EntityId },
}

/// Which D17 counter ran out.
pub enum BudgetKind { Nodes, Units, Depth }
```

Entry points (all free functions; no interpreter-owned RNG or clock):

```rust
impl TickReport {
    /// Runs one tick: due continuations first, then `carry`, then `events`,
    /// up to `MAX_TRIGGERS_PER_TICK` slices (Reading 5).
    pub fn step(
        world: &mut World,
        bindings: &ActionBindings,
        quests: &QuestMoves, // authored allowed-move table, read from crpg-data
        input: &TickInput<'_>,
    ) -> TickReport;
}

/// The authored allowed moves of every quest named by the graphs.
pub struct QuestMoves { /* private map quest -> allowed (from, to) pairs */ }
impl QuestMoves {
    pub fn new() -> Self;
    /// Records the authored moves of one quest; later calls replace.
    pub fn insert(&mut self, quest: Ulid, moves: &[(Ulid, Ulid)]);
    /// True when `from -> to` is an authored allowed move.
    pub fn allows(&self, quest: Ulid, from: Option<Ulid>, to: Ulid) -> bool;
}
```

`Display` for `InterpreterError` renders `<VariantName> at script/graph`
with no fields; `source()` is the wrapped `SignatureError`/`BindingError`
for `BadCall`/`BindingRefused` and `None` otherwise (the T029b
`crates/crpg-script/src/bindings.rs:203` precedent). `BudgetKind` renders
its variant name. No other error type, variant or text.

## Behaviour
Normative. "Unchanged" means the caller's `World` (bytes, `state_hash`,
queue and every store) is as before the `step` call. First failure wins
within a slice; slices are independent except through committed effects.

B-1. **Trigger matching.** A firing runs its graph only when
`event.graph == graph.id` (`crates/crpg-data/src/ir.rs:16`) and
`event.trigger == graph.entry` (`crates/crpg-data/src/ir.rs:25`); otherwise
the slice is `Aborted` with `TriggerMismatch` (unknown graph id:
`UnknownGraph`). `Timer { ticks }` entries never match an event; they arm
via B-10. Triggers with no producer today (all but `Death`, `Spawned`-as-
`AreaEnter` is NOT matched — see table) never fire. Matching table:
`Death ← Died { entity }` (`crates/crpg-sim/src/event.rs:42`);
`Spawned`/`Despawned` sim events match no `Trigger` kind (there is no
spawn/despawn trigger in `crates/crpg-data/src/ir.rs:44`); every other
kind matches only its own event when a future owner raises it. *Tests:*
T1, T2.

B-2. **Subject resolution.** The authored subject (T167's field; until then
the page's recorded subject the host passes in `TriggerEvent.subject`) must
satisfy: `Placement(p)` runs only when the event's entity is the holder of
placement `p`; `Prefab(u)` only when it is a placement of prefab `u`;
`Tag(t)` only when it carries tag `t` (its own or its prefab's, R6,
`docs/adr/0038-authoring-ux.md:779`). Otherwise `Aborted` with
`SubjectMismatch`, unchanged. The interpreter resolves entity → holder
through host-supplied placement/tag facts carried on the event; it never
scans `World` for tags. *Tests:* T3.

B-3. **Evaluation order.** Nodes run in authored order: from `graph.start`
(`crates/crpg-data/src/ir.rs:27`), each node takes exactly one outgoing
`Edge` (`crates/crpg-data/src/ir.rs:161`) for the port it left by
(`Port::Next` at `crates/crpg-data/src/ir.rs:146` for every node except a
`Condition` taking `True` at `:148` or `False` at `:149`); a missing edge
is `DeadEnd`. `Sequence { nodes }`
(`crates/crpg-data/src/ir.rs:111`) runs its `nodes` (`:113`) in listed
order and then takes its own `Next` edge. Conditions precede the actions
they guard exactly as authored (E2(d), `docs/adr/0038-authoring-ux.md:387`).
*Tests:* T4.

B-4. **Condition.** `expr == "true"` takes `True`, `expr == "false"` takes
`False`; anything else is `Aborted` with `UnsupportedExpr { node }` and a
`pointer` of `/nodes/<id>/expr`, discarding staged effects since the last
committed boundary. No expression language is evaluated. *Tests:* T5.

B-5. **Action.** The `ActionCall` (`crates/crpg-data/src/ir.rs:175`) is
validated with `validate_call` (`crates/crpg-data/src/action_signatures.rs:605`)
against the bindings' declarations; failure is `BadCall` with the
`SignatureError`'s own code and pointer (E2(f),
`docs/adr/0038-authoring-ux.md:387`). `quest.set_state` executes
`set_quest_state` (`crates/crpg-sim/src/world.rs:1393`) on the staged world
with the R4(b) allowed-move check (B-8); `quest.remove` executes
`remove_quest` (`crates/crpg-sim/src/world.rs:1407`). Any other id runs
`ActionBindings::dispatch` (`crates/crpg-script/src/bindings.rs:409`) on
the staged world with the trigger actor (B-2's entity); a combat refusal
is `BindingRefused`. `UnsupportedWait` from a handler is `BindingRefused`,
never a suspension. *Tests:* T6, T7, T14.

B-6. **Branch, CallScript.** Every `Branch`
(`crates/crpg-data/src/ir.rs:104`) is `Aborted` with `UnsupportedExpr`
(pointer `/nodes/<id>/expr`); every `CallScript`
(`crates/crpg-data/src/ir.rs:122`) is `Aborted` with `NoLua`
(pointer `/nodes/<id>/script_id`), before any charging. Both discard staged
effects since the last committed boundary. *Tests:* T8.

B-7. **CallGraph and budgets.** `CallGraph { graph_id, args }`
(`crates/crpg-data/src/ir.rs:128`) runs the target graph's nodes inline
from its `start`; unknown id or a target already active in this slice is
`BadCallee`. Counters are shared across the whole slice: +1 dispatch per
node entry (abort `BudgetExceeded { Nodes }` past 1024), +1 unit per node
entry and +1 per applied combat proposal (abort `BudgetExceeded { Units }`
past 100,000), depth +1 per active `CallGraph` frame with the top graph at
depth 1 (abort `BudgetExceeded { Depth }` past 32). `args`
(`crates/crpg-data/src/ir.rs:134`) are validated as a call would be but
locals have no runtime store yet, so a non-empty `args` map is `BadCallee`;
empty `args` run. The first exceeded limit aborts the slice, propagates to
the trigger (`Aborted`), and discards staged effects since the last
committed boundary. *Tests:* T9, T10.

B-8. **Quest writes and the allowed-move gate.** `quest.set_state`
requires args `{quest: <ulid-text>, state: <ulid-text>}` (both validated as
calls are); it commits `set_quest_state` on the staged world and records a
`QuestMove { quest, from, to }` in the report. When `QuestMoves` holds the
quest, a move it does not allow is `ForbiddenMove` and changes nothing;
when it does not hold the quest, any move is allowed (quests the graphs do
not know keep T054's future default). `quest.remove` requires
`{quest: <ulid-text>}`. Only actions change quest state (R4(b),
`docs/adr/0038-authoring-ux.md:726`); checks never write. *Tests:* T11.

B-9. **Wait, continuation creation, resume tick.** `Wait { ticks }`
(`crates/crpg-data/src/ir.rs:117`) with a valid slice: commit staged
effects to the caller's world, then mint (`spawn_continuation`,
`crates/crpg-sim/src/world.rs:1323`) or rewrite (`set_continuation`,
`:1331`) the holder with `{ graph, node: <the Wait node>, remaining:
ticks }`, and report `Suspended` with `resume_tick = current_tick +
ticks` (saturating). A `Wait` inside a `CallGraph` callee commits the whole
slice the same way; the resume re-enters the top graph at the recorded
`Wait` node and continues along its `Next` edge (no stack is stored,
Reading 10). A resumed slice gets a fresh dispatch/unit budget at depth 1.
`Wait` never resumes in the same tick it suspended, even with `ticks == 0`
(the countdown runs in `tick`, `crates/crpg-sim/src/tick.rs:68`, and due
holders run next `step`). *Tests:* T12, T13.

B-10. **Timer arming.** A graph whose entry is `Timer { ticks }`
(`crates/crpg-data/src/ir.rs:56`) is armed by the host minting a holder
with `{ graph, node: <an opaque marker the host maps to graph.start>,
remaining: ticks }` through `spawn_continuation`; when due, the resume
runs the graph from `start` rather than from a `Wait` edge. The interpreter
never arms timers itself. *Tests:* T13 control.

B-11. **Raised quest events.** Every committed `quest.set_state` appends its
`QuestMove` to `report.quest_moves`; the host re-fires one
`QuestStateChange` (`crates/crpg-data/src/ir.rs:54`) event per move as
input to the next tick's `step` (R4(d), `docs/adr/0038-authoring-ux.md:738`;
event coverage rule, `:740`). Raised events join the next tick behind
`carry` (Reading 5); chains across ticks are bounded by the same cap, so a
self-firing page terminates by budget, never by recursion. *Tests:* T14.

B-12. **Save/load.** The interpreter persists nothing of its own: holders
are `World` state and round-trip under T052 (B-11,
`tasks/T052.md:389`). A save between suspend and resume, reloaded, resumes
with the same record, the same remaining countdown, and the same outcome
as an uninterrupted run. *Tests:* T15.

B-13. **Determinism and replay.** Same binary, same `World` bytes, same
graphs, same bindings, same `TickInput` order ⇒ same report, same
committed `World` bytes, same `state_hash`. The interpreter draws no RNG,
reads no clock, spawns no thread, and iterates `BTreeMap` order only;
combat randomness flows only through the staged world's deterministic RNG
via `perform_action`. Cross-build or cross-platform sameness is not owed
(ADR-0009 scope, `crates/crpg-sim/AGENTS.md` traps). *Tests:* T16.

B-14. **Aggregate cap accounting.** Each `step` runs at most
`MAX_TRIGGERS_PER_TICK` slices in the order: due holders (ascending
`EntityId`), then `carry`, then `events`; unrun firings return in
`deferred` in the same order for next tick's `carry`. A tick that runs
fewer reports an empty `deferred`. *Tests:* T17.

## Errors

TODO

## Tests

TODO

## What must not change

TODO

## Dependency edges

TODO

## Out of scope

TODO

## Open questions

TODO

## Agent log

- 2026-12-01 (UTC) · opencode-go/muse-spark-1.3-contributor + T053 draft b · Opened the blind-draft skeleton so section edits can land one per commit.
