# T053-draft-b — blind draft of the T053 contract (event IR interpreter, `crpg-script`)

## Task
Give `crpg-script` its event IR interpreter: authored `EventGraph`s run
when the sim raises the matching event. One trigger with a subject fires
one graph; conditions then actions run in authored order as calls against
declared signatures dispatched through T029b's trusted bindings; `Wait`
suspends into a world-owned serializable continuation (never a live Lua
stack). Nothing is polled (ADR-0038 E2(e), R4
(`docs/adr/0038-authoring-ux.md:387`), (`docs/adr/0038-authoring-ux.md:724`)).
Slice budgets follow D17 (`tasks/POST-T018-DECISIONS.md:371`): 1024 node
dispatches and 100,000 execution units per resumed slice, depth ≤ 32; the
aggregate per-tick cap is set here (Reading 5). The MVP quest page (E4,
`docs/adr/0038-authoring-ux.md:405`) runs end to end (Reading 7). One
crate: `crpg-script`. Not S-set: no `World` field, tick-order line or
schema version is touched (`docs/IMPLEMENTATION_PLAN.md:93`); the host
steps the interpreter from above the sim, so no `crpg-sim → crpg-script`
edge is created (Reading 1).

## Parts
Single part, **not S-set** (`docs/IMPLEMENTATION_PLAN.md:290` lists T053
as `C → I` with no `S`; nothing in `docs/IMPLEMENTATION_PLAN.md:93` is
touched).

| Part | Crate | Scope | Size (source + tests) | Review |
|---|---|---|---|---|
| T053 | `crpg-script` | new `src/interpreter.rs` + re-exports, `ARCHITECTURE`/`AGENTS.md` extension, new `tests/interpreter.rs` + `tests/interpreter_contract.rs` | ~600 + ~900 | Claude reviewer mutant run on `src/interpreter.rs`, one fix round |

Order: T053 alone; it touches no serialized structure, so it serializes
against nothing.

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

1. **Above the sim; the host steps it; no stage-6 system.** D17's
   "separate earlier sim task" (`tasks/POST-T018-DECISIONS.md:381`) is T052,
   delivered. Spec §10 stage 6 (`docs/CRPG_ENGINE_SPEC.md:952`) names event
   graphs, but a `run_systems` entry (`crates/crpg-sim/src/tick.rs:64`)
   would be a `crpg-sim → crpg-script` edge, upward against
   `tools/lint/deps.py:52`. The interpreter is a pure function over
   `&mut World`, called by the host after `tick` with drained events
   (`World::events()`, `crates/crpg-sim/src/world.rs:1216`) and
   `due_continuations()` (`:1310`). *Rejected:* a sim-stage runner;
   host-side polling (R4(c), `docs/adr/0038-authoring-ux.md:735`).
2. **Single part, not S-set.** No `World` field, tick line or schema
   changes: the three stores exist (`crates/crpg-sim/src/continuation.rs:24`,
   `:36`, `:46`; `crates/crpg-sim/src/world.rs:119`), the countdown runs at
   stage 2 (`crates/crpg-sim/src/tick.rs:68`). Later-needed fields join as
   last fields with absence defaults in their own later part. *Rejected:* a
   companion S-set part now; postponing until one exists (T052 closed it).
3. **Subjects live in T167's `crpg-data`; T053 matches host-resolved
   subjects.** R6 (`docs/adr/0038-authoring-ux.md:774`) gives placement /
   prefab-any / tag; D7 (`:477`) makes tags plus the IR subject T167's work.
   T053 needs from T167: (a) a subject on naming `Trigger` variants
   (none today, `Trigger::Death` at `crates/crpg-data/src/ir.rs:65`
   included); (b) tags on creatures, items, props, placements; (c)
   `QuestStateChange` (`crates/crpg-data/src/ir.rs:54`) keeping its
   `(quest, state)` identity for R4(d) (`:738`). Until then the input
   carries the subject explicitly (`TriggerEvent.subject`) and matching is
   pure here (B-2). *Rejected:* T053 editing `ir.rs`; inventing a
   `TriggerContext` (cf. `tasks/T052.md:94`).
4. **Event intake without polling: one drained, ordered list per tick.**
   The sim raises exactly three `SimEvent`s
   (`crates/crpg-sim/src/event.rs:23`): `Spawned` (`:25`, via
   `crates/crpg-sim/src/world.rs:1048` and `:1323`), `Despawned` (`:29`,
   via `:1093`), `Died` (`:42`, via `crates/crpg-sim/src/combat.rs:4192`).
   Area/interact/combat/item/dialogue/quest changes have no producer
   (`tasks/T053-facts.md:119`). The host drains once per tick
   (`EventQueue::drain`, `crates/crpg-core/src/event.rs:50`) and passes the
   envelopes plus last tick's raised quest moves (B-11); the interpreter
   matches that list only. Producer-less `Trigger` kinds
   (`crates/crpg-data/src/ir.rs:44`) never fire — an owning-task defect per
   R4(e) (`:740`), never a reason to poll. *Rejected:* interpreter-side
   draining; watchers (R4(c)).
5. **Aggregate cap: 128 slices per tick, FIFO, deterministic; excess waits.**
   D17 bounds a slice, "not aggregate triggers per server tick, which the
   interpreter task must separately schedule and cap"
   (`tasks/POST-T018-DECISIONS.md:391`). Order: `resumes` (due holders,
   ascending `EntityId`, `crates/crpg-sim/src/world.rs:1310`), then
   `carry`, then `events` in `(tick, seq)` order, ties by ascending graph
   `Ulid` (`crates/crpg-data/src/ir.rs:13`). Firings past 128 re-queue
   ahead of next tick's new events, never dropped. 128 bounds the tick
   (128 × 1024 dispatches) past any MVP scene. *Rejected:* uncapped ticks;
   silent drops; same-tick depth-first chains (chains resume next tick).
6. **Node coverage: `Action`/`Sequence`/`Wait` run; `CallGraph` nests;
   `CallScript` and opaque `Condition`/`Branch` are refused.** Bodies
   (`crates/crpg-data/src/ir.rs:92`): `Condition` (`:93`), `Action` (`:99`),
   `Branch` (`:104`), `Sequence` (`:111`), `Wait` (`:117`), `CallScript`
   (`:122`), `CallGraph` (`:128`). `expr` is an opaque `String`; no expression language exists until T054/E3
   (`docs/adr/0038-authoring-ux.md:398`). So `Condition` runs only for
   `expr` exactly `true`/`false`; any other `expr` and every `Branch` is
   `UnsupportedExpr`. `CallScript` is `NoLua` (Lua is T055,
   `docs/IMPLEMENTATION_PLAN.md:352`; no Lua in the slice,
   `tasks/POST-T018-DECISIONS.md:374`). `CallGraph` inlines with shared
   counters, depth + 1. *Rejected:* an invented expression grammar;
   always-true opaque conditions; unsandboxed `CallScript`.
7. **The MVP page needs: `Death` + placement subject, one
   `quest.set_state`, no T054.** E4 (`docs/adr/0038-authoring-ux.md:405`)
   generalised by R4 (`:724`): "Move to Completed when `<enemy>` dies" is
   one `EventGraph` (`crates/crpg-data/src/ir.rs:13`) with trigger `Death`,
   the enemy placement as subject, zero conditions, one world-owned quest
   write. T053 ships two world actions outside the bindings (Reading 8):
   `quest.set_state`, `quest.remove`; dialogue shapes are T054
   (`docs/IMPLEMENTATION_PLAN.md:291`). The R4(b) allowed-move gate
   (`:729`) is enforced at action time from the authored move list.
   *Rejected:* a hardcoded death-to-quest hook (`:890`); the whole quest
   state machine here (T054's row).
8. **Two action paths: combat via the frozen bindings, world actions direct.**
   `ActionBindings::dispatch` (`crates/crpg-script/src/bindings.rs:409`)
   turns one validated `ActionCall` (`crates/crpg-data/src/ir.rs:175`) into
   bounded proposals on a staged clone (`tasks/T029b.md:200`); handlers
   return `Vec<CombatAction>` only (`:48`), so quest writes cannot pass
   through. Every `Action` is validated (`validate_call`,
   `crates/crpg-data/src/action_signatures.rs:605`); `WORLD_ACTIONS` ids run
   direct on the staged world via T052 ops (`set_quest_state` at
   `crates/crpg-sim/src/world.rs:1393`, `remove_quest` at `:1407`), all
   others via `dispatch` with the trigger actor.
   `HandlerError::UnsupportedWait` (`crates/crpg-script/src/bindings.rs:176`)
   stays an error; suspension is only the IR `Wait`. *Rejected:* a second
   handler table; world writes as combat proposals.
9. **Staging: one staged clone per slice; `Wait` commits; abort discards
   to the last boundary.** T029b already stages and publishes once
   (`tasks/T029b.md:203`). At each valid `Wait`, commit staged effects and
   persist the continuation; at trigger end commit everything; on abort
   discard since the last boundary (trigger start or last `Wait`) and keep
   earlier prefixes. *Rejected:* in-place writes; commit-only-at-end (a
   `Wait` losing its prefix on reload breaks
   `docs/CRPG_ENGINE_SPEC.md:624`).
10. **Continuations stay T052's shape; holders are minted lazily.**
    `ScriptContinuation { graph, node, remaining }`
    (`crates/crpg-sim/src/continuation.rs:24`): `node` = the `Wait` node,
    `remaining` = its ticks. No frames/locals/subjects (cf.
    `tasks/T052.md:94`): a `Wait` in a callee commits the whole slice; the
    resume re-enters the top graph at the recorded `Wait` (B-9). Minted by
    `spawn_continuation` (`crates/crpg-sim/src/world.rs:1323`) only at the
    first `Wait`; rewritten by `set_continuation` (`:1331`); despawned at
    trigger end. *Rejected:* minting at trigger start; a call stack.
11. **Counters: +1 dispatch per entry (1024), +1 unit per entry and per
    applied proposal (100,000), +1 depth per `CallGraph` frame (32, top =
    1).** `CallScript` is refused before charging (Reading 6); the
    shared-counter/per-call-ceiling rules
    (`tasks/POST-T018-DECISIONS.md:385`) are restated in B-7 for T055 to
    inherit. First exceeded limit aborts the slice, propagates to the
    trigger, discards since the last boundary. *Rejected:* dispatch-only
    charging; per-node unit tables (unmeasured).
12. **History integration is a later batch boundary.** T029b dispatches on
    the legacy `World`, "not `HistoryWorld`" (`tasks/T029b.md:113`); so
    does this. A journaled authority runs slices inside its own later batch
    boundary: this contract journals nothing, versions nothing, emits no
    `HistoryEvent`. *Rejected:* taking `HistoryWorld` without the T020-style
    design; claiming journaling works without it.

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
    /// Due holders with their records and re-supplied subjects, oldest due first.
    pub resumes: &'a [ResumeSeed],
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
    Completed { graph: Ulid, used: SliceBudget },
    /// Hit `Wait`; staged effects are committed and the holder persists.
    Suspended { graph: Ulid, holder: EntityId, resume_tick: Tick, used: SliceBudget },
    /// Aborted; effects since the last committed boundary are discarded.
    Aborted { graph: Ulid, error: InterpreterError },
}

/// Counters accrued by one slice, in D17 order.
pub struct SliceBudget {
    /// Node entries (cap `MAX_NODES_PER_SLICE`).
    pub dispatches: usize,
    /// Node entries plus applied combat proposals (cap `MAX_UNITS_PER_SLICE`).
    pub units: u64,
    /// Deepest active `CallGraph` frame reached, top graph = 1.
    pub depth: usize,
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
    /// Runs one tick: resumes first, then `carry`, then `events`, up to
    /// `MAX_TRIGGERS_PER_TICK` slices (Reading 5).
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

B-1. **Trigger matching.** A firing runs only when `event.graph == graph.id`
(`crates/crpg-data/src/ir.rs:16`) and `event.trigger == graph.entry`
(`:25`); otherwise `Aborted` with `TriggerMismatch` (unknown id:
`UnknownGraph`). Table: `Death ← Died` (`crates/crpg-sim/src/event.rs:42`);
`Timer` ← host re-fired timer events only (B-10); `Spawned`/`Despawned`
match no `Trigger` kind (none exists in `crates/crpg-data/src/ir.rs:44`);
every other kind matches only its own event when a future owner raises it.
*Tests:* T1, T2.

B-2. **Subject resolution.** `Placement(p)` runs only for the entity holding
`p`; `Prefab(u)` only for a placement of prefab `u`; `Tag(t)` only when the
entity carries `t` (own or prefab's, R6, `docs/adr/0038-authoring-ux.md:779`).
Else `Aborted` with `SubjectMismatch`, unchanged. Entity → holder facts
arrive on the event from the host; the interpreter never scans `World` for
tags. *Tests:* T3.

B-3. **Evaluation order.** From `graph.start`
(`crates/crpg-data/src/ir.rs:27`), each node takes its outgoing `Edge`
(`:161`) for the port left (`Port::Next` at `:146`, or a `Condition`'s
`True` at `:148` / `False` at `:149`). No `Next` edge after a finished node
ends the trigger (`Completed`); only a taken-but-missing `True`/`False` edge
is `DeadEnd`. `Sequence` (`:111`) runs `nodes` (`:113`) in order, then its
own `Next`. Authored order is evaluation order (E2(d),
`docs/adr/0038-authoring-ux.md:387`). *Tests:* T4.

B-4. **Condition.** `expr == "true"` takes `True`, `"false"` takes `False`;
anything else is `Aborted(UnsupportedExpr { node })` with pointer
`/nodes/<id>/expr`, discarding staged effects since the last boundary. No
expression language is evaluated. *Tests:* T5.

B-5. **Action.** The call (`crates/crpg-data/src/ir.rs:175`) is validated
(`validate_call`, `crates/crpg-data/src/action_signatures.rs:605`); failure
is `BadCall` with the inner code and pointer (E2(f)).
`quest.set_state` runs `set_quest_state` (`crates/crpg-sim/src/world.rs:1393`)
with the B-8 gate; `quest.remove` runs `remove_quest` (`:1407`). Any other
id runs `dispatch` (`crates/crpg-script/src/bindings.rs:409`) on the staged
world with the trigger actor; refusals are `BindingRefused`, including a
handler's `UnsupportedWait`. *Tests:* T6, T7, T14.

B-6. **Branch, CallScript.** Every `Branch`
(`crates/crpg-data/src/ir.rs:104`) is `Aborted(UnsupportedExpr)` (pointer
`/nodes/<id>/expr`); every `CallScript`
(`crates/crpg-data/src/ir.rs:122`) is `Aborted(NoLua)` (pointer
`/nodes/<id>/script_id`), before any charging. Both discard staged effects
since the last boundary. *Tests:* T8.

B-7. **CallGraph and budgets.** `CallGraph { graph_id, args }`
(`crates/crpg-data/src/ir.rs:128`) runs
the target inline from its `start`; unknown id, a cycle into an active
frame, or non-empty `args` (`crates/crpg-data/src/ir.rs:134`, locals have no store yet) is
`BadCallee`. Shared counters: +1 dispatch per entry (abort past 1024), +1
unit per entry and per applied proposal (abort past 100,000), depth +1 per
frame with top = 1 (abort past 32). The unit ceiling is unreachable graph-only
(≤ 1,024 entries + 32 proposals each); it binds T055's Lua accrual, and this
task pins the mechanics (T10). First exceeded limit aborts the slice,
propagates to the trigger, discards since the last boundary. *Tests:* T9, T10.

B-8. **Quest writes and the allowed-move gate.** `quest.set_state`
`{quest, state}` commits `set_quest_state` on the staged world and records
`QuestMove { quest, from, to }`. When `QuestMoves` holds the quest, an
unlisted move is `ForbiddenMove`, unchanged; unheld quests allow any move
(T054's future default). `quest.remove {quest}` needs one arg. Only actions
change quest state (R4(b), `docs/adr/0038-authoring-ux.md:726`); checks never
write. *Tests:* T11.

B-9. **Wait, continuation creation, resume tick.** `Wait { ticks }`
(`crates/crpg-data/src/ir.rs:117`) with a valid slice: commit staged
effects, then mint (`spawn_continuation`,
`crates/crpg-sim/src/world.rs:1323`) or rewrite (`set_continuation`,
`crates/crpg-sim/src/world.rs:1331`) the holder as `{ graph, node: <the
Wait node>, remaining: ticks }`, reporting `Suspended` with
`resume_tick = current_tick + ticks` (saturating). A resume follows the
`Next` edge of the recorded `Wait` (absent edge ends the trigger as
`Completed`); the `Wait` never re-runs, including a `Wait` inside a callee,
whose whole slice commits the same way (no stack stored, Reading 10). A
resumed slice gets a fresh budget at depth 1. `Wait` always ends its slice;
with one `step` per tick it resumes no earlier than the next tick, even
with `ticks == 0`. *Tests:* T12, T13.

B-10. **Timer arming.** Entry `Timer { ticks }`
(`crates/crpg-data/src/ir.rs:56`): the host mints `{ graph, node: start,
remaining: ticks }` via `spawn_continuation`; when due it re-fires a fresh
`TriggerEvent { trigger: Timer { ticks }, .. }` and the interpreter runs
from `start`. Timers are never armed by, nor resumed as seeds in, the
interpreter. *Tests:* T13 control.

B-11. **Raised quest events.** Each committed `quest.set_state` appends its
`QuestMove`; the host re-fires one `QuestStateChange`
(`crates/crpg-data/src/ir.rs:54`) per move into next tick's `step` (R4(d),
event coverage rule, `docs/adr/0038-authoring-ux.md:738`,
`docs/adr/0038-authoring-ux.md:740`). Raised events join behind `carry`
(Reading 5); chains are tick-bounded, so self-firing pages end by budget,
never recursion. *Tests:* T14.

B-12. **Save/load.** The interpreter persists nothing: holders are `World`
state round-tripping under T052 (B-11, `tasks/T052.md:389`). A save between
suspend and resume reloads to the same record, countdown and outcome as an
uninterrupted run. *Tests:* T15.

B-13. **Determinism and replay.** Same binary, `World` bytes, graphs,
bindings and `TickInput` order ⇒ same report, same committed bytes, same
`state_hash`. No interpreter RNG, clock, thread or unordered iteration;
combat randomness flows only through the staged world's RNG via
`perform_action`. Cross-build/platform sameness is not owed (ADR-0009,
`crates/crpg-sim/AGENTS.md` traps). *Tests:* T16.

B-14. **Aggregate cap accounting.** Each `step` runs at most 128 slices:
`resumes` sorted by holder ascending, then `carry`, then `events`; the rest
return in `deferred`, in order, for next tick's `carry`. Under-cap ticks
report empty `deferred`. *Tests:* T17.

## Errors

| Item | Value |
|---|---|
| Event for an unknown graph id | `InterpreterError::UnknownGraph { graph }` (`UnknownGraph at script/graph`) |
| Trigger value differs from the graph's entry | `TriggerMismatch { graph }` |
| Subject does not satisfy the authored subject | `SubjectMismatch { graph }` |
| `Condition` expr other than `true`/`false`; any `Branch` | `UnsupportedExpr { node }` (pointer `/nodes/<id>/expr`) |
| `CallScript` node | `NoLua { node, script }` (pointer `/nodes/<id>/script_id`) |
| Unknown `CallGraph` target, cycle, or non-empty `args` | `BadCallee { node, target }` (pointer `/nodes/<id>/graph_id`) |
| 1025th node entry / 100,001st unit / 33rd frame | `BudgetExceeded { Nodes / Units / Depth }` |
| Missing edge for the taken port | `DeadEnd { node, port }` |
| `quest.*` call failing `validate_call` | `BadCall { node, inner }` (inner code + pointer) |
| Combat action refused by the bindings | `BindingRefused { node, inner }` |
| Quest move the authored table forbids | `ForbiddenMove { node, quest, from, to }` |
| Combat action whose actor is not live | `DeadActor { node, actor }` |

`Display` is `<VariantName> at script/graph` with no fields. `source()` is
the wrapped error for `BadCall`/`BindingRefused`, `None` otherwise
(Interface). A refusal aborts its slice (`Aborted`) and discards staged
effects since the last committed boundary (Reading 9); the caller's world
changes only through earlier committed `Wait` prefixes. No other error
type, variant, text or precedence changes; the T029b precedence
(`tasks/T029b.md:189`) and the T052 operation errors (`tasks/T052.md:404`)
are untouched.

## Tests
`crates/crpg-script/tests/interpreter.rs` (implementer) and
`interpreter_contract.rs` (two-keys writer, from this contract alone).
Notation: `u(n)` is the `Ulid` parsed from 25 `0`s plus the digit `n`
(26 chars, `str::parse`, as in `tasks/T052.md:18`); `G = u(1)` (graph),
`N1 = u(2)`, `N2 = u(3)`, `N3 = u(4)` (nodes), `Q = u(7)`, `Q2 = u(8)`
(quests), `S1 = u(5)`, `S2 = u(6)` (quest states); `e(i)` is `EntityId`
index `i`, generation 1. Worlds are built in code from `World::new(seed)`;
graphs are built in code from the `crates/crpg-data/src/ir.rs:13` types.
Every case names a control that flips one input and a "fails if".

- **T1 `death_match_runs_mvp_page`.** `World::new(1)`, `set_quest_state(Q, S1)`;
  `QuestMoves` allows `(S1 → S2)`. Graph `G`: entry `Death`, start
  `N1 = Action(quest.set_state {quest: Q, state: S2})`, no outgoing edge.
  Event `{ graph: G, trigger: Death, subject: Placement(P), tick: 0, seq: 0 }`.
  `step` → `Completed { G }`, `quests() == [{Q, S2}]`,
  `quest_moves == [{Q, Some(S1), S2}]`, `diagnostics` empty, queue unchanged.
  *Control:* `graph: u(9)` → `Aborted(UnknownGraph)`, byte-identical.
  *Fails if:* quest unset, anything enqueued, any diagnostic.
- **T2 `wrong_trigger_is_refused`.** T1's graph with
  `trigger: CombatStart` → `Aborted(TriggerMismatch)`, `quests()`
  unchanged `[{Q, S1}]`, no `quest_moves`. *Control:* T1's Death event
  completes. *Fails if:* any effect commits on mismatch.
- **T3 `subject_mismatch_refuses`.** T1's setup, three events for the same
  dead entity: `Placement(P)` → `Completed`; `Placement(u(9))` →
  `SubjectMismatch`; `Tag("wolfpack")` where the entity carries no tag →
  `SubjectMismatch`. `Prefab(U)` where the entity is a placement of prefab
  `U` → `Completed`. Each refusal leaves `quests() == [{Q, S1}]`.
  *Fails if:* a wrong subject runs or a right one refuses.
- **T4 `sequence_order_pins_wait_position`.** A: `Sequence [Wait(2), set Q→S2]`;
  B: reversed. `step` on A → `Suspended`, `quests() == [{Q, S1}]`; on B
  (fresh world) → `Suspended`, `quests() == [{Q, S2}]`. *Fails if:* both
  commit identically or either completes.
- **T5 `conditions_take_their_port`.** `Condition("true") @N1` with
  `True → N2 = Action(set Q→S2)`, `False → N3 = Action(remove Q)`:
  `Completed`, `quests() == [{Q, S2}]`. Rebuilt with `"false"`:
  `Completed`, `quests() == []`. Rebuilt with `"quest is started"`:
  `Aborted(UnsupportedExpr)`, pointer `/nodes/<N1>/expr`, `quests()`
  unchanged. `"true"` with no `True` edge: `Aborted(DeadEnd)`.
  *Fails if:* an opaque expr runs, or the wrong port is taken.
- **T6 `mvp_page_needs_no_t054`.** T1 rerun with the world already holding
  `{Q, S2}` and `QuestMoves` allowing only `(S1 → S2)`: the same Death
  event → `Aborted(ForbiddenMove)`, `quests() == [{Q, S2}]`, no
  `quest_moves`. *Control:* T1 (the allowed move) completes. *Fails if:*
  a forbidden move commits or the refusal names the wrong quest/state.
- **T7 `combat_action_goes_through_bindings`.** Combat world per
  `crates/crpg-script/tests/action_bindings.rs:1192` (actor `e(0)`):
  declared `ok` with handler `vec![EndTurn { actor }]`; graph
  `[set Q→S2, ok]`. Death event, actor `e(0)` → `Completed`, quest set and
  turn advanced (head is no longer `e(0)`), second outcome `None`. Handler
  returning foreign `[UseAbility { actor: e(1), .. }]` →
  `Aborted(BindingRefused)`, quest write discarded too (no preceding `Wait`).
  *Fails if:* either half commits without the other.
- **T8 `branch_callscript_and_wait_prefix`.** Graph
  `[Action(set Q→S2) @N1, Wait(1) @N2, CallScript("x") @N3]`: `step` →
  `Suspended` with the quest committed (`quests() == [{Q, S2}]`);
  `tick`; `step` (due holder) → `Aborted(NoLua)` with pointer
  `/nodes/<N3>/script_id`, the committed prefix kept (`quests()` still
  `[{Q, S2}]`). Same shape with `Branch` at `N3` → `UnsupportedExpr`.
  *Fails if:* the prefix is lost on abort, or the abort names the wrong
  node.
- **T9 `node_budget_aborts_at_1025`.** Start = `Sequence` of 1,024 no-op
  `quest.remove`: 1 + 1,024 = 1,025 entries → `Aborted(BudgetExceeded {
  Nodes })` at the last child, world unchanged. 1,023 children (1,024
  entries) → `Completed`. *Fails if:* the boundary is off by one either way.
- **T10 `units_counted_depth_bounded`.** Single-`Action` graph with T7's `ok`
  (one applied proposal): `used == { dispatches: 1, units: 2, depth: 1 }`.
  Six no-op `quest.remove`: `{ dispatches: 7, units: 7, depth: 1 }`.
  Depth: 33 nested `CallGraph` frames → `Aborted(BudgetExceeded { Depth })`
  at the 33rd; 32 → `Completed`. *Fails if:* units miscount or the 32-frame
  chain aborts.
- **T11 `quest_remove_and_unknown_quest`.** `quest.remove {quest: Q}` on
  `{Q, S2}` → `Completed`, `quests() == []`, no move recorded. Unheld quest
  `Q3` → allowed, inserts `{Q3, S1}`. Missing `state` arg → `BadCall`
  (`MissingArgument`, `/args/state`, per
  `crates/crpg-data/src/action_signatures.rs:605`). *Fails if:* an unknown
  quest is refused or a malformed call runs.
- **T12 `wait_suspends_and_resumes`.** `[Wait(3), set Q→S2]`, moves allow
  `(S1 → S2)`. `step` at tick 5: `Suspended { holder: e(0), resume_tick: 8 }`,
  record `{G, N1, 3}`, quest unchanged. Ticks 6–8: `remaining` 2, 1, 0; due
  empty, empty, `[e(0)]`. `step` → `Completed`, `quests() == [{Q, S2}]`,
  holder despawned. *Control:* `Wait(0)` suspends and resumes next tick's
  `step`, never the same one. *Fails if:* the resume re-runs the `Wait`,
  the holder leaks, or the countdown skips.
- **T13 `second_wait_rewrites_and_timer_arms`.** `[Wait(1), Wait(5)]`:
  `step` → `Suspended { e(0) }`, `remaining: 1`; `tick`; `step` → same
  holder `e(0)`, `remaining: 5`; after 5 ticks due, `step` → `Completed`
  (no `Next` after `N2`), `e(0)` despawned. Timer control: `G2` entry
  `Timer { ticks: 2 }`, host mints `{G2, N1, 2}`; after 2 ticks re-fires
  `Timer`; `step` runs `G2` from `start` → `Completed`. *Fails if:* the
  second `Wait` mints, or the timer resumes from a `Wait` edge.
- **T14 `quest_chain_fires_next_tick_only`.** Page 1 (T1) + page 2 (entry
  `QuestStateChange`, `[Condition("true"), set Q2→S2]`). Tick 9: only the
  Death event → page 1 `Completed`, `quest_moves == [{Q, S1→S2}]`, page 2
  not run. Tick 10 with re-fired `QuestStateChange(Q → S2)`: page 2
  `Completed`, both quests set. *Fails if:* page 2 runs in tick 9 or any
  page recurses within one `step`.
- **T15 `save_load_resumes_identically`.** T12 through suspension: JSON
  round trip → equal value, `state_hash`, `due_continuations`; resume both;
  every post-load hash equals its twin; both end `Completed`,
  `quests() == [{Q, S2}]`. *Control:* `remaining: 4` diverges after tick 1.
  *Fails if:* any hash pair differs or the subject path is lost.
- **T16 `same_inputs_same_outcome`.** Two `World::new(42)`, same graphs,
  bindings, one-event input: equal reports, equal committed bytes, equal
  `state_hash`. *Control:* `seq: 0` vs `seq: 1` in a two-event input swaps
  slice order. *Fails if:* equal inputs diverge or the control doesn't swap.
- **T17 `aggregate_cap_defers`.** 129 Death firings (`seq` 0–128), empty
  `carry`: 128 `Completed`, `deferred == [seq: 128]`; next tick as `carry`
  → `Completed`, `deferred` empty. *Control:* 128 firings → empty
  `deferred`. *Fails if:* the 129th runs, is dropped, or jumps `carry`.

Expected survivors: none declared. Mutation checks (each test fails when
its guard is inverted: drop the subject check, swap the port edges, charge
a node twice, commit in place, resume the `Wait` node itself, run
`deferred` before `carry`) are listed in the completion record.

## What must not change
- Goldens, byte for byte (none added, none moved):
  `crates/crpg-sim/tests/goldens/{history_v1,history_v2,history_v3,movement_v1,surface_v1}.{x86_64-pc-windows-msvc,x86_64-unknown-linux-gnu}.txt`;
  `crates/crpg-testkit/goldens/{combat_basic,replay_basic,srd_lite}_rust-1.98.0_{x86_64-pc-windows-msvc,x86_64-unknown-linux-gnu}_test-default.golden`.
- Every existing test file in every crate, byte for byte and passing,
  including `crates/crpg-script/tests/action_bindings.rs`,
  `crates/crpg-script/tests/audit_gaps.rs` and
  `crates/crpg-server/tests/host_save.rs`.
- The T029b surface, check order and display strings
  (`crates/crpg-script/src/bindings.rs:40–409`,
  `tasks/T029b.md:120–219`); the T052 `World` fields, load checks L1–L3,
  stage order and operation semantics (`tasks/T052.md:235–333`).
- `SimEvent`, `HistoryEvent`, `HISTORY_VERSION` (3) and the upgrade rule;
  `HOST_SAVE_VERSION`, `WORLD` save shape, `state_hash` coverage.
- Every crate but `crpg-script`; `tools/`, `deny.toml`, `Cargo.lock`,
  workflows, `rust-toolchain.toml`, `crpg-contracts`.

## Dependency edges
None new. `crpg-script` keeps exactly its D21 edges
(`tasks/DECISIONS-2026-09-30.md:51`): normal path `crpg-core`,
`crpg-data`, `crpg-sim` (the `ALLOWED` row at `tools/lint/deps.py:52`
permits also `crpg-rules`; this task does not take it) and dev-only
workspace `serde_json` for fixture documents and whole-`World` byte
assertions. No new third-party dependency, no Lua crate: `CallScript` is
refused precisely so no `mlua` edge (D27e,
`docs/IMPLEMENTATION_PLAN.md:150`, owned by T055,
`docs/IMPLEMENTATION_PLAN.md:352`) is needed. No `crpg-net`,
`crpg-server`, `crpg-testkit` or `crpg-godot` edge in any section
(`[dependencies]`, `[dev-dependencies]`, `[build-dependencies]`, any
`[target.*]` block); a renamed dependency counts as the crate it names
(root `AGENTS.md`). The interpreter reads `crpg-data` IR and signature
types and `crpg-sim` `World`/continuation operations only, so the spine
`core <- data <- rules <- sim <- script` (root `AGENTS.md`) holds with
the arrow pointing down.

## Out of scope
- T054 dialogue engine and quest state machine
  (`docs/IMPLEMENTATION_PLAN.md:291`): walking dialogue nodes, typed
  dialogue conditions, quest templates/reachability/objectives, any check
  beyond `true`/`false` and any quest write beyond the two world actions.
- T055 Lua sandbox (`docs/IMPLEMENTATION_PLAN.md:352`): `CallScript`
  stays refused; no `mlua` edge, no per-call Lua ceiling wired, no memory
  ceiling code (the 2 MiB value of
  `tasks/POST-T018-DECISIONS.md:393` is restated, not implemented).
- T073 graph compiler (`docs/IMPLEMENTATION_PLAN.md:353`): compiling
  `graphs/*.json` visual graphs to the IR; the M8 graph editor.
- Any `crpg-data` change T167 owns: trigger subjects, tags, typed
  conditions, quest-move migration (D5–D7,
  `docs/adr/0038-authoring-ux.md:452`).
- The `HistoryWorld` batch boundary for running interpreter slices on a
  journaled authority (Reading 12); client disclosure of any interpreter
  state; host file-save/restart coverage beyond T12/T15 shapes.
- New producers for the trigger kinds with none today (area, interact,
  combat start/end, item, dialogue); polling of any kind.
- A save-schema version change or downgrade refusal (D69a).

## Open questions (each with a recommendation)
1. **Should `Timer`-armed holders live in the same continuation store?**
   Recommended yes (this contract): reuses `spawn_continuation`,
   `due_continuations` and the countdown with no new shape; the host
   distinguishes them only by re-firing as events. Alternative (a separate
   timer table) is rejected as a second countdown doing the same job.
2. **Where does the allowed-move table come from at run time?** Recommended:
   the host builds `QuestMoves` from the campaign's quest documents at load
   and hands it to `step`; the interpreter never reads campaign files.
   Alternative (interpreter-held campaign handle) would drag loader/I/O
   shapes toward the crate against its current edges.
3. **Does `step` need the quest documents' terminal-state flags?** The IR
   `QuestStateChange` names `(quest, state)` but terminality lives in data.
   Recommended: no — T053 enforces allowed moves only; terminal semantics
   are T054's. If the architect wants terminal enforcement here, say so and
   the `QuestMoves` entry gains a terminal set.
4. **Should combat-action slices revalidate the actor when the trigger actor
   died mid-slice?** Recommended: no special rule — `dispatch` revalidates
   every proposal against staged state (`tasks/T029b.md:204`), so a dead
   actor fails as `BindingRefused(Actor(..))` like any other mid-slice
   invalidation. Flagged only because the MVP path never hits it.
5. **Is 128 the right aggregate cap?** Recommended as the starting policy
   value (Reading 5): reviewable with the slice-cost math (≤ 131,072 node
   dispatches per tick worst case). If the host team measures tick pressure,
   tune it as a recorded policy change with a T17-shaped test, per the D17
   tuning rule (`tasks/POST-T018-DECISIONS.md:395`).
6. **Anything in this draft the T167 architect contradicts?** The subject
   model (Reading 3) and the `(quest, state)` identity are written to be
   compatible with ADR-0038 R6/D7; if T167 stores subjects differently, this
   contract's `TriggerSubject` follows T167 and the matching table is
   re-pinned, not worked around.

## Agent log

- 2026-12-01 (UTC) · opencode-go/muse-spark-1.3-contributor + T053 draft b · Opened the blind-draft skeleton so section edits can land one per commit.
