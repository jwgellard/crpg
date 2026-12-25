# crpg-script — agent contract

Read the root rules, [POST-T018-RULES](../../tasks/POST-T018-RULES.md), and
[T029b](../../tasks/T029b.md) — its "Specification revision — 2026-09-29"
section is the normative contract for the `bindings` module, and
[T053](../../tasks/T053.md) is the contract for the `pages` and `interpreter`
modules. Architecture: [crpg-script](../../docs/architecture/crpg-script.md).
This file describes the T029b synchronous trusted-binding slice, the T053b
event-page interpreter and the T168c campaign page builder.

## Public surface

Module `bindings`, re-exported at the root: `MAX_BINDING_PROPOSALS` (32),
`ActionHandler`, `InvocationContext` (`world`, `actor`), `ActionBinding`
(`signature`, `handler`), `ActionBindings` (`new`, `declarations`,
`contains`, `dispatch`), `HandlerError` (`Refused`, `UnsupportedWait`),
`BindingError` (12 variants). The exact signatures, check order and display
strings are in T029b; changing any of them needs a reviewed specification.

Modules `pages` and `interpreter`, re-exported at the root (T053b):
`pages` holds `MAX_PAGE_EFFECTS` (32), `PAGES_CALL_OPERATIONS` (`false`),
`PageEffect::SetQuestState`,
`PageContext` (`world`, `quest_state`), `EffectHandler`, `CheckHandler`, `EffectBinding`,
`CheckBinding`, `PageVocabulary` (`builtin`, `new`, `actions`, `checks`) and
`VocabularyError`; `interpreter` holds the three `MAX_*` constants, `Limits`
(`DEFAULT`, `lowered`, accessors), `PlacementFacts`, `SubjectIndex`,
`DuplicatePlacement`, `ScriptEvent` (`from_sim`), `Interpreter` (`new`,
`advance_staged`, and `advance` as the transitional adapter F0c-2b2 deletes), the
report/slice/cause/outcome types, `Fault`, `BudgetLimit`,
`PageProblem` and `ProblemCode`. Their exact shapes, orders and display
strings are in T053; changing any of them needs a reviewed specification.

Module `campaign`, re-exported at the root (T168c): `campaign_placement_facts`
(`&LoadedCampaign -> Vec<PlacementFacts>`), `campaign_interpreter`
(`&LoadedCampaign, PageVocabulary -> Result<Interpreter, CampaignPagesError>`)
and `CampaignPagesError` (`DuplicatePlacement(DuplicatePlacement)`,
`Pages(Vec<PageProblem>)`, `Display` and `source` per T168 C-3). Their exact
shapes are in T168; changing any of them needs a reviewed specification.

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

1. **No queue reads.** `advance_staged` reacts only to the `&[ScriptEvent]`
   the host passes and to `World::due_continuations()` at the start of the
   call on the staged state's `World`. It never reads or drains the staged
   world's event queue; `ScriptEvent::from_sim` is the one bridge from
   `SimEvent`, and a check runs only when a running slice enters its node.
   Nothing is polled.
2. **Events before resumes.** The scheduling loop drains the event FIFO —
   initial events then every committed quest change — before resuming due
   holders (ascending `EntityId`). A holder created or made due during the
   call is not resumed in it.
3. **A faulted resume ends its holder.** A fault drops the staged
   `StagedState` and the held events, and a resumed slice that faults
   despawns its holder on the live staged state, so it is not retried each
   tick. A due holder whose graph is not a page here, or whose node is not a
   `wait`, is despawned as `StaleContinuation`.
4. **Pages are atomic since their last `wait`.** One staged `StagedState`
   per slice, assigned back whole at completion or `wait`, dropped on a
   fault.

### Known traps

- **`Limits` only lowers.** `Limits::lowered` returns `None` for `0` or any
  value above its `DEFAULT`; never raise a budget or add a runtime knob
  without a recorded policy (D17).
- **`quest.set` and `quest.is` are reserved.** They are the built-ins
  `PageVocabulary::new` always installs, so binding either again is
  `DuplicateAction` at `/actions/<id>`, and `crpg-data`'s `validate` judges
  their calls (`invalid_action_call`). Only those two ids are the engine's;
  every other id is a trusted host extra.
- **The page slice stages `StagedState` (T190).** The page slice runs on
  `StagedState` (world and campaign halves), not the legacy `World` or
  `HistoryWorld`; `advance` is the transitional `&mut World` adapter kept for
  `crpg-server`'s page pass until F0f, nothing new may call it, and F0c-2b2
  deletes it with its `adapter_` tests. No code here calls a `World` quest
  accessor (F0c-2d removes them). Saving means saving both staged halves
  between calls and rebuilding an identical `Interpreter` at startup.
  (2026-12-02: `crpg-server`'s `run_script` is the journaled path's one door,
  and this crate still never names `HistoryWorld`.)
- **Page/quest data is compiled once, not persisted.** The interpreter keeps
  no state between calls and reads no clock, thread, environment or I/O; it
  uses no `HashMap`/`HashSet` or float, and mints entities only via
  `spawn_continuation` (B-11).
- **The executable set is pinned** (T187b). `tests/executable_set.rs` (S12)
  holds the interpreter's accepted triggers and node kinds, and its built-in
  action/check ids, equal to `crpg_data::EXECUTABLE_SET`; its `classify` and
  `classify_node` matches are wildcard-free. Changing what the interpreter
  accepts fails `executable_set.rs` until `crpg-data`'s set changes in its own
  task. `PAGES_CALL_OPERATIONS` is `false`; `crpg-game`'s `compile` reads it
  (`crates/crpg-game/src/compile.rs:114`).

## Campaign pages (T168c)

Contract: [T168](../../tasks/T168.md); the T168c section is normative.

### Invariants

1. **Pages are the graphs of `crpg.triggers/1` documents only** (Reading 15).
   `crpg.graph/1` contributes nothing: those graphs are call targets for the
   later graph compiler, and including them would refuse a campaign over
   graphs no trigger fires. Quests are every `crpg.quest/2` document. Both are
   collected in `LoadedCampaign.documents` key order, then authored order;
   `campaign.index` is never read.
2. **Facts cover every placement in the campaign** (Reading 16), not just the
   open encounter's, because a page may name any placement. Tags are
   `Placement::effective_tags` of the prefab's own, the prefab being the first
   `crpg.creature/1`, `crpg.item/2` or `crpg.prop/1` document in key order
   with that id; no such document gives `[]`. Repeated placement ids are kept
   here and refused by `SubjectIndex::new` as `DuplicatePlacement` before any
   page is checked. The builder does not validate prefabs: `crpg_data::validate`
   reports dangling ones and Play runs it first.
3. **The builder takes the vocabulary; it fixes none** (Reading 17).
   `crpg-godot` passes `PageVocabulary::builtin()` and `Limits::DEFAULT`; a
   trusted extra needs the later host, never a second builder API.
4. **Fail closed, never silently drop.** Every `Interpreter::new` problem is
   returned unchanged and in its order as `Pages(v)`; a page `validate`
   accepts but T053b refuses (an `area_enter` trigger, a `condition` node)
   stops the build, and Play refuses the open. No I/O, no validation of its
   own, no panic on any input.

### Known traps

- `CampaignPagesError::Pages`'s `source()` is `None`; only `DuplicatePlacement`
  exposes its inner error. Do not wrap or re-sort the problem vector: its order
  is `Interpreter::new`'s.
- **The trigger-only rule is a decision, not a filter.** `crpg.graph/1`
  documents hold perfectly valid page graphs on purpose; they stay out until
  T073's graph compiler gives them a caller. Never widen the intake to
  "everything the interpreter accepts".

## Agent log

- 2026-10-04 (UTC) · claude-code + T029b · Wrote the crate's first working contract with its first code: the pinned startup/dispatch order, the read-only context guarantee and the D21 dependency ceiling, so later Lua/interpreter work extends rather than reinterprets the synchronous slice.
- 2026-12-02 (UTC) · opencode-go/deepseek-v4-pro + T053b · Recorded the interpreter's invariants (no queue reads, events before resumes, a faulted resume ends its holder, per-slice atomicity) and traps (`Limits` only lowers, `quest.set`/`quest.is` are reserved, legacy `World` only, compiled-once determinism), so later work on pages extends rather than reinterprets the slice.
- 2026-12-02 (UTC) · opencode-go/deepseek-v4.1-flash + T168c · Recorded the campaign builder's surface and its four invariants (trigger-only pages, every-placement facts with prefab tags, caller-supplied vocabulary, fail-closed problems) and dated the `Legacy World only` trap with T168b as the journaled path.
- 2026-12-22 (UTC) · opencode/deepseek-v4.1-flash-free + T187b · Added `PAGES_CALL_OPERATIONS` to the pages surface and named the executable-set pin test and its cross-crate trap, so a change to what the interpreter accepts cannot quietly drift from `crpg-data`'s set.
- 2026-12-25 (UTC) · opencode-go/deepseek-v4.1-flash + T190a · Recorded `PageContext::quest_state` and `Interpreter::advance_staged`, named `advance` as the transitional adapter F0c-2b2 deletes, and moved the page-slice invariants and trap onto `StagedState`, so later quest-move work keeps no `World` quest calls here.
