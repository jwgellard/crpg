# crpg-script — agent contract

Read the root rules, [POST-T018-RULES](../../tasks/POST-T018-RULES.md), and
[T029b](../../tasks/T029b.md) — its "Specification revision — 2026-09-29"
section is the normative contract for the `bindings` module, and
[T053](../../tasks/T053.md) is the contract for the `pages` and `interpreter`
modules. Architecture: [crpg-script](../../docs/architecture/crpg-script.md).
This file describes the T029b synchronous trusted-binding slice and the T053b
event-page interpreter.

## Public surface

Module `bindings`, re-exported at the root: `MAX_BINDING_PROPOSALS` (32),
`ActionHandler`, `InvocationContext` (`world`, `actor`), `ActionBinding`
(`signature`, `handler`), `ActionBindings` (`new`, `declarations`,
`contains`, `dispatch`), `HandlerError` (`Refused`, `UnsupportedWait`),
`BindingError` (12 variants). The exact signatures, check order and display
strings are in T029b; changing any of them needs a reviewed specification.

Modules `pages` and `interpreter`, re-exported at the root (T053b):
`pages` holds `MAX_PAGE_EFFECTS` (32), `PageEffect::SetQuestState`,
`PageContext` (`world`), `EffectHandler`, `CheckHandler`, `EffectBinding`,
`CheckBinding`, `PageVocabulary` (`builtin`, `new`, `actions`, `checks`) and
`VocabularyError`; `interpreter` holds the three `MAX_*` constants, `Limits`
(`DEFAULT`, `lowered`, accessors), `PlacementFacts`, `SubjectIndex`,
`DuplicatePlacement`, `ScriptEvent` (`from_sim`), `Interpreter` (`new`,
`advance`), the report/slice/cause/outcome types, `Fault`, `BudgetLimit`,
`PageProblem` and `ProblemCode`. Their exact shapes, orders and display
strings are in T053; changing any of them needs a reviewed specification.

## Invariants

1. **Fail closed at startup.** `new` checks identity, then the
   `MAX_ACTION_SIGNATURES` bound (before sorting or building the map), then
   duplicate, unknown, missing, signature — every id chosen lexically.
   Never overwrite a duplicate, never skip a declaration.
2. **Immutable after construction.** No registration, replacement, removal,
   `Deserialize`, `From<World>` or other path by which authored input or a
   save installs or swaps a handler. `contains` is inert.
3. **Validation before the handler.** T029a `validate_call` (as `Call`),
   then `validate_action(EndTurn { actor })` (as `Actor`). Never re-implement
   T029a type/bound checks or T028 actor checks here, and never resolve on a
   clone to "check".
4. **Read-only context.** `InvocationContext` exposes `&World` and the actor
   only; keep its fields private and add no mutator, RNG or host handle. The
   `compile_fail` doctests on it must stay and must fail for their stated
   reason (E0596/E0451 — stable rustdoc does not check the code, so verify
   by hand when you touch them).
5. **Bound, then substitute, then stage.** `ProposalLimit` before
   `ForeignActor`; both before any clone. Apply in returned order with
   `perform_action` on one staged clone; publish once on full success; on the
   first `Apply` rejection drop the clone. Never prevalidate every proposal
   against the initial state instead.
6. **No fake results.** Outcomes are `perform_action`'s own `ActionOutcome`s;
   script never computes damage or receipts. `UnsupportedWait` is always an
   error.

## Allowed dependencies

Normal: `crpg-core`, `crpg-data`, `crpg-sim` (path, default features), per
D21. Dev: workspace `serde_json`. Anything else — including `crpg-rules`,
which `deps.py` would permit, any Lua crate, or a feature expansion — needs
the T018a-style record and explicit approval first. No `unsafe`, no build
script, no `HashMap`/`HashSet`, no floats.

## Definition of done for any change

```text
cargo fmt --all
cargo clippy -p crpg-script --all-targets --locked -- -D warnings
cargo test -p crpg-script --test action_bindings --locked
cargo test -p crpg-script --locked
```

plus the root/POST-T018 common gates on both native targets.

## Known traps

- `ActionBinding`/`ActionBindings` deliberately lack `PartialEq`, serde and a
  pointer-printing `Debug`; function-address equality is not semantic.
- `BindingError`'s `Call`/`Actor`/`Handler` delegate both `Display` and
  `source` to the wrapped error (so `source()` is the inner error's own
  source, `None` today); only `Apply` exposes its `CombatError` as source.
- Dispatch uses the legacy `World`. Do not route it through `HistoryWorld`
  or add an unjournaled mutation path to T020; that needs a separate sim
  batch boundary.
- Test handlers may count invocations through a thread-local; production
  handlers must be deterministic and side-effect free.

## Event-page interpreter (T053b)

Contract: [T053](../../tasks/T053.md); the T053b section is normative.

### Invariants

1. **No queue reads.** `advance` reacts only to the `&[ScriptEvent]` the host
   passes and to `World::due_continuations()` at the start of the call. It
   never reads or drains `world.events()`; `ScriptEvent::from_sim` is the one
   bridge from `SimEvent`, and a check runs only when a running slice enters
   its node. Nothing is polled.
2. **Events before resumes.** The scheduling loop drains the event FIFO —
   initial events then every committed quest change — before resuming due
   holders (ascending `EntityId`). A holder created or made due during the
   call is not resumed in it.
3. **A faulted resume ends its holder.** A fault drops the staged world and
   the held events, and a resumed slice that faults despawns its holder on
   the live world, so it is not retried each tick. A due holder whose graph
   is not a page here, or whose node is not a `wait`, is despawned as
   `StaleContinuation`.
4. **Pages are atomic since their last `wait`.** One staged `World` per
   slice, assigned back at completion or `wait`, dropped on a fault.

### Known traps

- **`Limits` only lowers.** `Limits::lowered` returns `None` for `0` or any
  value above its `DEFAULT`; never raise a budget or add a runtime knob
  without a recorded policy (D17).
- **`quest.set` and `quest.is` are reserved.** They are the built-ins
  `PageVocabulary::new` always installs, so binding either again is
  `DuplicateAction` at `/actions/<id>`, and `crpg-data`'s `validate` judges
  their calls (`invalid_action_call`). Only those two ids are the engine's;
  every other id is a trusted host extra.
- **Legacy `World` only.** The interpreter runs on `World`, not
  `HistoryWorld`; the journaled path is the follow-on server task (T053
  Reading 15). Saving means saving the `World` between `advance` calls and
  rebuilding an identical `Interpreter` at startup.
- **Page/quest data is compiled once, not persisted.** The interpreter keeps
  no state between calls and reads no clock, thread, environment or I/O; it
  uses no `HashMap`/`HashSet` or float, and mints entities only via
  `spawn_continuation` (B-11).

## Agent log

- 2026-10-04 (UTC) · claude-code + T029b · Wrote the crate's first working contract with its first code: the pinned startup/dispatch order, the read-only context guarantee and the D21 dependency ceiling, so later Lua/interpreter work extends rather than reinterprets the synchronous slice.
- 2026-12-02 (UTC) · opencode-go/deepseek-v4-pro + T053b · Recorded the interpreter's invariants (no queue reads, events before resumes, a faulted resume ends its holder, per-slice atomicity) and traps (`Limits` only lowers, `quest.set`/`quest.is` are reserved, legacy `World` only, compiled-once determinism), so later work on pages extends rather than reinterprets the slice.
