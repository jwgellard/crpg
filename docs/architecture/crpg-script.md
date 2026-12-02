# crpg-script architecture

## Scope

`crpg-script` is where authored behaviour meets the authoritative simulation.
Spec §5 gives it three eventual jobs: the Lua 5.4 sandbox (ADR-0005), the
event IR interpreter (graph nodes/edges compiled from visual graphs and Lua),
and serializable `Wait` continuations that survive save/load.

Two slices exist today, both over the legacy `World`. The first is the
synchronous slice selected by D17
([decision record](../../tasks/POST-T018-DECISIONS.md#d17--bindings-synchronous-first-slice-deterministic-later-interpreter))
and specified by [T029b](../../tasks/T029b.md): an immutable table of trusted
Rust handlers bound to T029a action declarations, and a transactional dispatch
that turns one validated call into bounded `CombatAction` proposals applied
through the public `crpg-sim` controller. The second is the event-page
interpreter ([T053](../../tasks/T053.md), below), which runs authored event
pages through their `check`/`action`/`wait` nodes, suspending at `wait` into
T052's world-owned continuations and resuming them when due. There is no Lua
runtime, no serialized script frames and no host or network integration; each
of those is a later, separately specified task, and nothing here is a
placeholder for them.

## Where it sits

Normal dependencies are `crpg-core` (`EntityId`), `crpg-data` (T029a
`ActionSignatureStore`, `ActionBundleIdentity`, `ActionCall`,
`SignatureError`) and `crpg-sim` (the legacy `World`, `CombatAction`,
`ActionOutcome`, `CombatError`, `validate_action`, `perform_action`), approved
by D21 ([decisions](../../tasks/DECISIONS-2026-09-30.md)). `serde_json` is a
dev-only edge for complete-World byte assertions and fixture documents.
`tools/lint/deps.py`'s `ALLOWED` row also permits `crpg-rules`; that is a
ceiling, not a current edge. `crpg-server` is the eventual consumer; no host
consumes the table yet.

## Module flow

Three modules, re-exported at the root: `bindings`, `pages`, `interpreter`.

- **Startup.** A trusted caller hands `ActionBindings::new` the declaration
  store, the identity it expects, and one `ActionBinding` (declaration plus
  `fn` pointer) per action. Validation runs in a pinned order — identity,
  count bound, duplicate, unknown, missing, exact signature equality — with
  every id diagnostic chosen lexically, so registration order cannot change
  the result. Only then is the private `BTreeMap` built; the table never
  changes afterwards.
- **Dispatch.** `dispatch(world, actor, identity, call)` is a fixed pipeline:
  T029a `validate_call` → T028 `validate_action(EndTurn { actor })` → one
  handler call with a read-only `InvocationContext` → proposal count and
  actor-substitution checks → sequential `perform_action` on a staged
  `World` clone → publish the clone once on complete success. Every earlier
  stop leaves the caller's world byte-identical; a late `Apply` rejection
  discards the clone, so staged RNG draws, events, deaths, resource spends
  and turn advances never escape.
- **Context.** `InvocationContext` carries `&World` and the validated actor,
  constructible only by dispatch. It cannot reach `&mut World`, RNG, stores
  or host capability (pinned by `compile_fail` rustdoc examples).

Dispatch targets the legacy `World`, not `HistoryWorld`: a history-aware
consumer needs its own sim batch boundary (T029b "Scope and dependencies"),
and T020's journal is neither mutated nor bypassed here.

## Governing decisions

- D17 — synchronous trusted handlers first; E010 budgets and world-owned
  continuations belong to the later interpreter and a separate sim task.
- D21 — the dependency edges above.
- ADR-0018 — `validate_action` as the single admission path the actor check
  reuses, and `perform_action` revalidating every proposal.
- ADR-0005 / E010 — carried forward for the future Lua work; not
  implemented here.
- ADR-0012 — exact-build determinism: the declaration digest does not attest
  to handler code, so a rebuilt binary is a new determinism domain.

## What consumers inherit

A frozen trusted binding table, a validated-call dispatch with pinned error
precedence, a 32-proposal bound on applied simulation operations, and an
honest synchronous scope: `HandlerError::UnsupportedWait` is an error, never
a saved continuation. Saving means saving the `World` between completed
invocations and rebuilding identical bindings at startup; no table or
partial call is persisted. Host actor authorization and target disclosure
remain the host's job. Trusted handlers are not preemptively metered and a
panicking handler is a bug, not a budget error.

## Event pages (T053)

The interpreter runs an authored event page (ADR-0038 E1): a `Death` or
`QuestStateChange` trigger naming its subject, zero or more `check` nodes,
then ordered `action`/`wait` nodes. It accepts only those three node kinds at
startup; `condition`, `branch`, `sequence`, `call_graph` and `call_script`
stay in the IR but are refused (`unsupported_node`), because they need the
frames the graph compiler (T073) or the Lua sandbox (T055) bring. Only
`quest.set` and `quest.is` are built in; every other id is a trusted extra
the host binds, and the two built-in ids are reserved (`duplicate_action` if
bound again).

**Intake, no polling.** `advance` reacts only to the `&[ScriptEvent]` the host
hands it and to the holders `World::due_continuations()` reports at the start
of the call. It never reads or drains `world.events()`; `ScriptEvent::from_sim`
is the one bridge from `SimEvent`. A check runs only when a running slice
enters its node.

**Schedule (B-5).** Events run first, resumes after. A FIFO starts as the
input events (indices `0..events.len()`); each committed quest change appends
one at the next index. While the FIFO is non-empty the head event runs one
slice per matching page in ascending page id; only when it empties does the
next due holder (ascending `EntityId`) resume. A holder created or made due
during the call is not resumed in it. Every slice — faulted and stale ones
included — counts against `Limits::slices()` (256); past the cap the remaining
(event, matching page) pairs add to `skipped_firings` and the remaining due
holders add to `deferred_resumes`, and nothing more runs.

**Budgets (D17).** Per slice, `Limits::dispatches()` (1024) bounds node
entries and `Limits::units()` (100 000) bounds node entries plus every effect
a handler returns; `Limits::lowered` may only lower them. An overrun faults
`Budget` with the exceeding charge included in the report.

**Page atomicity.** Each slice runs against a staged clone of the live
`World`. A completion (or a `wait` suspending into `ScriptContinuation`)
publishes the staged world and its held quest events; a fault drops both and,
for a resumed slice, despawns the holder so it is not retried. A due holder
whose graph is not a page here or whose node is not a `wait` is despawned as
`StaleContinuation`. The interpreter keeps no state between calls, reads no
clock or I/O, uses no hash map or float, and mints entities only via
`spawn_continuation`, so equal worlds and inputs give equal reports and bytes.

## Agent log

- 2026-10-04 (UTC) · claude-code + T029b · Opened the crate's architecture doc with its first real code, describing only the synchronous trusted-binding slice and naming the Lua, interpreter, continuation and history-batch work as later owners so the doc does not read ahead of decisions.
- 2026-12-02 (UTC) · opencode-go/deepseek-v4-pro + T053b · Recorded the event-page interpreter: the three supported node kinds, the reserved built-in ids, the no-polling intake, B-5's events-before-resumes schedule with the 256-slice cap, the D17 budgets and the staged-world page atomicity, so the doc no longer claims there is no interpreter or continuation.
