# T191b — the page operation bridge, script half (`crpg-script`; ADR-0039 row F0i-2)

Status: **draft** (blind draft for architect adjudication; not approved).

## Task

Give `crpg-script` the script half of ADR-0039 row F0i-2 (A1.7): add `PageEffect::Operation(Operation)` so a page action can propose an operation; `apply_effect` calls `StagedState::apply_operation` on the slice's staged state and maps any `OperationRefusal` to a page `Fault`; set `PAGES_CALL_OPERATIONS = true` (A3.8). The sim half is the approved T191a contract (`tasks/T191a.md`), whose code is on the unmerged branch `task/T191a` (head `11275850`, tests over `9c393d62`). One crate: `crpg-script`, plus that crate's `AGENTS.md` and architecture section. Nothing else changes.

## Parts

| Part | Crate | Scope | Proves | S-set / two keys |
|---|---|---|---|---|
| T191b | `crpg-script` | `PageEffect::Operation(Operation)`; registry in `PageVocabulary`; `Fault::OperationRefused`; `apply_effect` arm and slice-drop mapping; `PAGES_CALL_OPERATIONS = true`; tests and crate docs | AT5b script half (a refused operation drops its slice; neither effect applies); adapter/plain-state refusal; registry delivery without an `advance_staged` parameter; the flip | No (row F0i-2 is C; no save, hash, golden or schema moves) |

Base: branch from `task/T191a` (`11275850`), or `master` once T191a merges; this crate cannot compile against `master` today because `StagedState::apply_operation` is absent there (Reading 1).

## Readings

1. **Base must contain T191a.** At `HEAD` (`de702b50`) `Campaign::apply_operation` exists (`crates/crpg-sim/src/campaign.rs:333`), but `StagedState::apply_operation` and the batch record do not; `grep -n "apply_operation|OperationRecord|no_batch"` in `src/campaign.rs` finds no `StagedState` entry or batch mark. They exist only on `task/T191a` (`task/T191a:crates/crpg-sim/src/campaign.rs:563-567`, `:579-609`). No task may edit `crpg-sim` here.
2. **The effect carries the whole `Operation`, supplied by the handler.** `ActionCall` has only `action_id` and `args` (`crates/crpg-data/src/ir.rs:229-236`); `DataValue` has no entity id (`crates/crpg-data/src/types.rs:163-186`), and `EntityId` has private fields/constructor (`crates/crpg-core/src/entity.rs:60-105`). A page event may have no subject entity (a quest-state trigger), and `PageContext` exposes only the staged `World` and `quest_state` (`crates/crpg-script/src/pages.rs:53-69`). So no correct implicit actor exists: the trusted handler builds `Operation { id, actor, target, args }` (`crates/crpg-sim/src/operation/mod.rs:58-67`) and returns `PageEffect::Operation(operation)`. `PageContext` is unchanged. `quest.set`/`quest.is` keep their effects; a host extra building an operation may read `context.world()` and names the actor/target itself. The interpreter never defaults or rewrites either.
3. **The registry rides `PageVocabulary`, not a new `advance_staged` or `Interpreter::new` parameter.** `Interpreter` already owns its `PageVocabulary` (`interpreter.rs:749-754`), `advance_staged` takes only `(&mut StagedState, &[ScriptEvent], Limits)` (`:768-773`), and T191a forbids a new parameter (`tasks/T191a.md:973`). `crpg-game` calls `Interpreter::new`/`PageVocabulary::new` (`crates/crpg-game/src/compile.rs:122`; `crates/crpg-game/tests/interpreter_build.rs:108`) and `campaign_interpreter` (`src/campaign.rs:84-102`), so changing either signature would edit a second crate. `PageVocabulary` gains a private `operations: OperationRegistry` field (`pages.rs:120-125`), defaulting to `OperationRegistry::builtins()` (`crates/crpg-sim/src/operation/registry.rs:165-169`) in both `builtin()` and `new(...)`; a consuming additive `with_operations(self, OperationRegistry) -> Self` replaces it before `Interpreter::new`, and `operations(&self) -> &OperationRegistry` reads it. The vocabulary stays immutable after construction (no `&mut` mutator or late registration; `pages.rs:115-120`). `apply_effect` uses `self.vocabulary.operations()`; `AdvanceReport`, scheduling and budgets are unchanged.
4. **`PageEffect` loses `Copy`; nothing else about its handlers moves.** `#[derive(Debug, Clone, Copy, PartialEq, Eq)]` (`pages.rs:35`) becomes `#[derive(Debug, Clone, PartialEq, Eq)]`, because `Operation` contains `String` and `BTreeMap` (`crates/crpg-sim/src/operation/mod.rs:58-67`). `EffectHandler` (`pages.rs:74-75`) keeps its exact signature: it returns `Vec<PageEffect>` by value and never required `Copy`. `apply_effect` keeps `effect: PageEffect` by value (`interpreter.rs:1154-1158`), and `execute` consumes each effect in order (`interpreter.rs:1083`), so no clone is added. The only exhaustive `match` on `PageEffect` is `apply_effect` (`interpreter.rs:1160-1193`); it gains the `Operation` arm. Every `PageEffect::SetQuestState` constructor stays as it is: `pages.rs:184`, `tests/interpreter.rs:131,146,202,206`, `tests/interpreter_contract.rs:1373,1394`; `crates/crpg-game/tests/interpreter_build.rs:44` only returns an empty `Vec`. Compile all targets to catch any accidental reuse after move; no such site is expected.
5. **The new fault is `Fault::OperationRefused { node: Ulid, refusal: OperationRefusal }`.** `Fault` is `interpreter.rs:453-491`; its exhaustive `Display` match (`:512-524`) gains `Self::OperationRefused { .. } => "OperationRefused"`, rendering `OperationRefused at script/page`, and `Error::source` (`:526-534`) returns `Some(refusal)` (the wrapped `OperationRefusal` is an `Error`, `operation/mod.rs:185-193`). All existing `Fault` strings and sources are unchanged; the pin test `tests/interpreter.rs:1993-2026` gains assertions, none replaced.
6. **What a refused operation does.** In `apply_effect`, `staged.apply_operation(self.vocabulary.operations(), &operation)` returns `Ok(Applied::Done | Applied::Combat(_))` or `Err(OperationRefusal)` (`operation/mod.rs:80-97`; branch `campaign.rs:563-567`):
   - `Ok(_)` returns `Ok(None)`: no `ScriptEvent` is held (unlike `SetQuestState`'s `QuestEntered`, `interpreter.rs:1191`); the call's journal events, declared-store union and pending page events are recorded by T191a on the batch record (`task/T191a:crates/crpg-sim/src/campaign.rs:593-603`). Later effects, operations and slices see the updated staged state.
   - `Err(refusal)` returns `Err(Fault::OperationRefused { node, refusal })`. `execute` returns `ExecutionEnd::Faulted` immediately (`interpreter.rs:1099-1105`), so remaining effects from the same handler and later nodes never run. `run_fresh_slice` (`:906-908`) drops the slice clone and its `held` events; `run_resume` (`:977-985`) drops the clone and its `held` events and despawns its holder on the parent (T190 invariant 3). Everything the slice staged — earlier `SetQuestState` effects, earlier accepted operations, spawned entities, drained page events and the refused call's latch — is discarded with the clone; the parent staged state is otherwise unchanged. `run_script` judges the state left by the closure: the refused call ran on a dropped clone, so the parent record is not latched and `Campaign::run_script` does not return `NotScriptChange` for the drop itself (branch `campaign.rs:331-341`; `tasks/T191a.md:188-204,624-630`). `advance_staged` continues with later slices (`interpreter.rs:791-842`); those may still commit at `run_script`'s one commit. AT5b's page applies neither operation, and no partial commit occurs.
7. **The `advance` adapter and plain staged states.** `advance` is unchanged (`interpreter.rs:851-861`): it constructs `StagedState::new(world.clone(), CampaignState::new())` (`:857`), runs `advance_staged`, and writes only the world half back (`:859`). A plain `StagedState` has no batch record, so `apply_operation` performs registry steps 1–2 and then returns `Precondition(HandlerRefusal::Rule("campaign.no_batch"))` (branch `campaign.rs:584-589`). Through `advance`, every registered operation effect therefore ends as `Fault::OperationRefused` with that refusal; an unknown id, bad arguments or target-rule error ends as the corresponding step 1–2 refusal. The slice clone is dropped, so the caller's `World` is unchanged for that slice and nothing is committed; `advance` still returns the report with the `Faulted` slice. This keeps T190 Reading 8's promise (`tasks/T190.md:147-153`). The same applies to `advance_staged` on any state not built by `Campaign::run_script` (e.g. `support::stage`, `tests/support/mod.rs:248-249`).
8. **Flipping `PAGES_CALL_OPERATIONS` to `true` (A3.8).** Define `pub const PAGES_CALL_OPERATIONS: bool = true;` at `pages.rs:32` and update its doc (`pages.rs:30-31`). Readers/tests whose expectations move:
   - `tests/executable_set.rs:3` module doc (`false` -> `true`, set by T191b F0i-2); `:163` becomes `assert!(std::hint::black_box(PAGES_CALL_OPERATIONS));`. Its action/check list (`:149-161`), wildcard-free `classify`/`classify_node` (`:15-46`) and `EXECUTABLE_SET` comparisons (`:92`,`:136`) do not change; `crpg-data::EXECUTABLE_SET` is not edited (A3.8 keeps operation ids out of it).
   - No edit to `crates/crpg-game`: `compile.rs:12,114` passes the flag into `page_findings`; `operations.rs:116-120,240-262` branches on it. `crates/crpg-game/tests/operations.rs:452` (O3) and `:791` (O10) read the flag dynamically, so both keep passing and are not edited.
   - Crate docs in this commit: `crates/crpg-script/AGENTS.md:21` and `:152` (surface and pin trap) and `docs/architecture/crpg-script.md:174-182` (`false` -> `true`, plus the new `PageEffect`/registry/fault surface), each with a signed agent-log entry. `crates/crpg-game/AGENTS.md:87` stays true and needs no edit.
   - What compile accepts that the interpreter may still refuse: with the flag `true`, `crpg-game`'s `compile` accepts an action-node call whose id is in its operation table (`crates/crpg-game/src/operations.rs:249-256`; a check-step call is still `CheckStep`). The interpreter validates every `Action` call against `PageVocabulary`'s action store (`interpreter.rs:608,622-627`), which contains only `quest.set` plus host `EffectBinding`s (`pages.rs:216-235`). A bare operation id such as `rest.take` with no `EffectBinding` is therefore still refused at `Interpreter::new` as `ProblemCode::Call(SignatureError{UnknownAction})` until the host declares an action binding whose handler returns `PageEffect::Operation`, or F0f/F0j-2 threads the registry/validator. Do not widen vocabulary validation here.
9. **Tests live in one new file plus two small edits.** Add `crates/crpg-script/tests/page_operations.rs` (with `#[allow(dead_code)] mod support;` and local campaign/operation helpers) so the large suites do not grow. Operation tests run inside `Campaign::run_script` (`task/T191a:crates/crpg-sim/src/campaign.rs:308-351`): build `HistoryWorld::new(1)` (area `None`), spawn the actor entity `x` on it, wrap in `Campaign::new`, and call `c.run_script(None, |s| interp.advance_staged(s, &[died(P)], Limits::DEFAULT))`. At least one test calls `Interpreter::advance` and one calls `advance_staged` on a plain `stage(...)`, to pin Reading 7. In `tests/interpreter.rs` extend `displays_and_sources` (`:1993-2026`); in `tests/executable_set.rs` change only `:3` and `:163`. All existing assertions stay unchanged. No golden/schema/save is touched, and `crates/crpg-script` gains no dependency (`crates/crpg-script/Cargo.toml:10-16` already has `crpg-sim`).

## Shared interface

```rust
// crates/crpg-script/src/pages.rs
use crpg_sim::{Operation, OperationRegistry};

/// Whether a page action may call an operation (ADR-0039 A3.8). Set true by
/// F0i-2 (T191b); `crpg-game`'s compile reads it (F0j-2).
pub const PAGES_CALL_OPERATIONS: bool = true;

/// A world change a handler proposes; only the interpreter applies it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageEffect {
    /// Move `quest` to `state` (R4(b)); the interpreter judges the move.
    SetQuestState { quest: Ulid, state: Ulid },
    /// Invoke `operation` (A1.7); actor and target are the handler's choice.
    Operation(Operation),
}

pub struct PageVocabulary {
    actions: ActionSignatureStore,
    checks: ActionSignatureStore,
    effect_handlers: BTreeMap<String, EffectHandler>,
    check_handlers: BTreeMap<String, CheckHandler>,
    operations: OperationRegistry,
}

impl PageVocabulary {
    pub fn builtin() -> Self; // unchanged; operations = OperationRegistry::builtins()
    pub fn new(actions: Vec<EffectBinding>, checks: Vec<CheckBinding>)
        -> Result<Self, VocabularyError>; // unchanged signature; default registry
    /// Consuming builder: install `operations` before `Interpreter::new`.
    pub fn with_operations(self, operations: OperationRegistry) -> Self;
    /// The operation registry a `PageEffect::Operation` is judged by.
    pub fn operations(&self) -> &OperationRegistry;
}

// crates/crpg-script/src/interpreter.rs — Fault gains one variant
pub enum Fault {
    // existing variants unchanged ...
    /// A page action's operation was refused (A1.7).
    OperationRefused {
        /// The action node that proposed it.
        node: Ulid,
        /// The step refusal from `StagedState::apply_operation`.
        refusal: OperationRefusal,
    },
}

// apply_effect's new exhaustive arm (interpreter.rs:1160-1193)
PageEffect::Operation(operation) => {
    match staged.apply_operation(self.vocabulary.operations(), &operation) {
        Ok(_) => Ok(None),
        Err(refusal) => Err(Fault::OperationRefused { node, refusal }),
    }
}
```

Unchanged signatures: `EffectHandler`, `CheckHandler`, `PageContext`,
`Interpreter::new`, `Interpreter::advance_staged`, `Interpreter::advance`,
`campaign_interpreter`, `PageVocabulary::{builtin, new}`, `Limits`.
`crpg-script/src/lib.rs:23-36` re-exports are unchanged (`Operation` and
`OperationRefusal` are reachable from `crpg_sim`, `crates/crpg-sim/src/lib.rs:73-77`);
see Q7.

## T191b — the page operation bridge (`crpg-script`)

### Interface

- `src/pages.rs`: imports `Operation`/`OperationRegistry` from `crpg_sim`;
  `PAGES_CALL_OPERATIONS` -> `true` (`:30-32`); `PageEffect` as Shared
  interface (`:34-44`); `PageVocabulary` field (`:120-125`), `builtin`/`new`
  default (`:199-243`) and `with_operations`/`operations`; `Debug` keeps its
  current fields (`:127-141`); `SetQuestState`/`quest.set`/`quest.is`
  unchanged (`:171-195`). Add a `compile_fail,E0382` doctest on `PageEffect`
  showing it is not `Copy`.
- `src/interpreter.rs`: import `OperationRefusal` from `crpg_sim`;
  `Fault::OperationRefused` (`:453-491`), its `Display` arm (`:512-524`) and
  `Error::source` arm (`:526-534`); `apply_effect`'s new arm (`:1152-1194`).
  No other function changes.
- `src/campaign.rs`, `src/lib.rs`, `src/bindings.rs`: no code change.
- Docs: `crates/crpg-script/AGENTS.md` (surface `:19-27`, pin/trap `:146-153`,
  add the registry/fault note and one signed log entry) and
  `docs/architecture/crpg-script.md:174-182` (value `true`, page effect,
  registry and fault; signed log entry). Never rewrite an old log entry.

### Behaviour

- **B1** `PageEffect::Operation(Operation)` is a variant beside
  `SetQuestState`; `PageEffect` derives `Debug, Clone, PartialEq, Eq` and is
  **not** `Copy`; `EffectHandler` is unchanged.
- **B2** The handler supplies `Operation.id`, `actor`, `target` and `args`;
  the effect is applied with those values verbatim and the interpreter never
  invents or defaults an actor/target. Registry target/signature checks judge
  the supplied target and args.
- **B3** `PageVocabulary::builtin()` and `new(...)` install
  `OperationRegistry::builtins()`; `with_operations` replaces it for that
  value and `operations()` returns it. All existing constructor/entry
  signatures (`Interpreter::new`, `PageVocabulary::new`,
  `campaign_interpreter`, `advance_staged`) are unchanged and the vocabulary
  has no post-construction mutator.
- **B4** In an action node's returned effects, an `Operation` at position `i`
  runs `StagedState::apply_operation(registry, &operation)` at that position,
  after the same `MAX_PAGE_EFFECTS`, unit-budget and `Fault::EffectLimit`
  checks as any effect; `Ok(Applied::Done | Applied::Combat(_))` returns
  `Ok(None)` (no held `ScriptEvent`), effects after it and later operations
  see its staged state, and the page still commits once at
  `Campaign::run_script`'s end.
- **B5** Any `Err(OperationRefusal)` becomes `Fault::OperationRefused { node, refusal }` and a `Faulted` slice: the whole slice clone (earlier effects/operations, remaining effects of the same handler result, held events) is dropped, parent state is untouched except that a faulted resume despawns its holder (T190, `interpreter.rs:977-985`), the refused call's latch stays on the dropped clone, and `advance_staged` goes on to later slices. Nothing is partly committed (AT5b script half).
- **B6** Through `advance` (plain `StagedState::new`) or any plain
  `StagedState`, a registered operation that passes steps 1–2 is refused at
  step 4 as `Precondition(HandlerRefusal::Rule("campaign.no_batch"))`; an
  earlier step 1–2 refusal maps to its own `OperationRefusal`; all become
  `Fault::OperationRefused` and drop the slice; the adapter's caller `World`
  is unchanged for that slice and nothing is committed.
- **B7** `PAGES_CALL_OPERATIONS` is `true`; the executable-set pin asserts
  `true`; `compile` accepts operation-table ids at action nodes; the
  interpreter still requires a vocabulary `EffectBinding` for that call id
  (otherwise startup gives `ProblemCode::Call(UnknownAction)`), as documented
  for F0f/F0j-2.
- **B8** `Fault::OperationRefused` renders
  `OperationRefused at script/page`, exposes its inner `OperationRefusal` as
  `Error::source`, and keeps every other `Fault` Display/source unchanged.

### Tests

New file `crates/crpg-script/tests/page_operations.rs`; helpers mirror
T191a's `reg`, `op` and a `mark` handler (declares `Store::Quests`, stages
the quest change), a `wide` handler (changes an undeclared store, e.g.
entities), and a `fail` handler (`Run(Rule("test.no"))`). A fixture builds
`HistoryWorld::new(1)`, spawns `x`, builds `Campaign::new`, and each test
asserts the `run_script` result, the `AdvanceReport`, and the campaign/area
bytes around the call.

- **B1** `page_effect_is_not_copy` (doctest in `pages.rs`, expected
  `E0382` on a second use) and `page_operation_effect_runs_on_the_slice`:
  a handler returns `PageEffect::Operation(Operation { id: "test.mark",
  actor: x, target: None, args: {} })`; compare `clone()` equal and run it.
  Expected: `run_script` is `Some(Ok(report))`, one slice `Completed`,
  `dispatches == 1`, `units == 2`, quest `Q` is `S1`, and one
  `HistoryEvent::Operation` envelope with that id/actor/no target is the
  last journal event.
- **B2** `page_operation_keeps_actor_target_and_args`: handler returns
  `Operation { id: "test.mark", actor: y, target: Some(x), args: {"k":
  Unsigned(7)} }` on an optional-target handler; expected journal envelope
  carries `actor: y`, `target: Some(x)` and the canonical call for `k = 7`.
  Subcase: the same target `Some(x)` on a handler with `TargetRule::Forbidden`
  gives `OperationRefused { refusal: Target }`, the handler never runs and
  nothing commits.
- **B3** `vocabulary_operations_default_and_with_operations`: (i)
  `PageVocabulary::builtin().operations().ids()` equals
  `OperationRegistry::builtins().ids()`, and likewise `PageVocabulary::new(vec![], vec![])`;
  (ii) a vocabulary `new(vec![test.mark binding], vec![])` defaults to
  builtins, so a page call producing `test.mark` faults with
  `refusal: UnknownOperation`; (iii) the same vocabulary
  `.with_operations(reg(&[test.mark]))` accepts it and commits the change.
  Compilation pins the unchanged signatures.
- **B4** `page_operations_see_previous_effects_in_order`: page nodes: action
  handler returns `[SetQuestState(Q,S1), Operation test.need]`, where
  `test.need`'s precondition requires `quest_state(Q) == S1`; expected
  `Completed`, both effects applied, quest final state as the operation
  stages it; `report.raised` has only the `ScriptEvent::QuestEntered` for
  `SetQuestState`. Also `operation_effects_share_the_effect_and_unit_limits`:
  (i) handler returns 33 `Operation` effects -> `Fault::EffectLimit`, none
  applied; (ii) with `Limits::lowered(4, 1, 4)`, one `Operation` effect ->
  `Fault::Budget { limit: ExecutionUnits }` before `apply_operation` runs,
  nothing applied.
- **B5** `a_refused_second_operation_applies_neither` (AT5b): (i) handler
  returns `[Operation test.mark, Operation test.wide]`; expected slice
  `Faulted(OperationRefused { node, refusal: NotAllowedChange { store:
  Entities } })`, `run_script` is `Some(Ok(report))` (the dropped clone is
  not latched), and area/campaign bytes, journal sequence and quest are
  unchanged; (ii) `[Operation test.wide, SetQuestState(Q,S1)]` gives the same
  fault and quest stays unset (later effect skipped); (iii) a first node
  `SetQuestState(Q,S1)` then a second node refusing gives the fault at the
  second node's id and quest stays unset (whole slice dropped). Separate test
  `a_faulted_slice_does_not_stop_a_later_slice`: two pages match one death;
  the lower-id page faults, the second sets `Q`; report slices are
  `[Faulted(OperationRefused{..}), Completed]` and only the second's change
  commits.
- **B6** `adapter_refuses_page_operations_with_no_batch`: page nodes
  `[SetQuestState(Q,S1), Operation test.mark]` through `Interpreter::advance`
  with `with_operations(reg(&[test.mark]))`; expected report one slice
  `Faulted(OperationRefused { refusal: Precondition(HandlerRefusal::Rule("campaign.no_batch")) })`,
  `dispatches == 1`, `units == 3`, `World` snapshot byte-identical before and
  after, quest unset. Subcases: unregistered id gives `UnknownOperation`;
  bad args give `Arguments(_)`; each is the same fault shape and leaves the
  world unchanged. `a_plain_staged_state_refuses_page_operations` repeats
  the registered case with `advance_staged` on `support::stage(World::new(1))`.
- **B7** `executable_set_matches_the_interpreter` (`tests/executable_set.rs`)
  with `:3` doc and `assert!(...PAGES_CALL_OPERATIONS)` at `:163`, plus
  `an_unbound_operation_call_needs_an_effect_binding`: a page with action
  call `test.mark` and `PageVocabulary::builtin()` gives
  `Interpreter::new` error at pointer `/nodes/0/body/call/action_id` with
  `ProblemCode::Call(SignatureError { code: UnknownAction, pointer:
  "/action_id" })`; adding the `test.mark` `EffectBinding` makes it `Ok`.
  `pages_call_operations_is_true` asserts the constant directly.
- **B8** `displays_and_sources` (`tests/interpreter.rs:1993-2026`) gains:
  `Fault::OperationRefused { node: uid(101), refusal:
  OperationRefusal::UnknownOperation }` displays
  `"OperationRefused at script/page"` and its `source()` displays
  `"UnknownOperation at operation/1"`; a `NotAllowedChange { store:
  Store::Entities }` refusal displays `"NotAllowedChange at operation/6"`.
  Every existing assertion in that test is untouched.

### Owns

- `crates/crpg-script/src/pages.rs`
- `crates/crpg-script/src/interpreter.rs`
- `crates/crpg-script/tests/page_operations.rs` (new)
- `crates/crpg-script/tests/executable_set.rs` (lines 3, 163 only)
- `crates/crpg-script/tests/interpreter.rs` (`displays_and_sources` additions only)
- `crates/crpg-script/AGENTS.md`, `docs/architecture/crpg-script.md` (signed entries)

## Errors

- New only: `Fault::OperationRefused { node: Ulid, refusal: OperationRefusal }`
  (`interpreter.rs:453-491`); Display `"OperationRefused at script/page"`
  (`name` spelling per `Fault` conventions, `:512-524`), `source()` =
  `Some(refusal)` (`:526-534`). `OperationRefusal` itself is unchanged and
  renders `<Variant> at operation/<step>` (`operation/mod.rs:178-182`).
  `OperationRefusal::Commit` is unreachable from `StagedState::apply_operation`
  (`tasks/T191a.md:870`) but is still carried if ever produced.
- Mapping: every `Err` from `StagedState::apply_operation` maps to that one
  variant, including steps 1–2 (`BadOperationId`, `UnknownOperation`,
  `Arguments`, `CallTooLarge`, `Target`), step 4 (`Precondition`, including
  `campaign.no_batch` / `area.no_campaign`), step 5 (`Run`, `Budget`), and
  step 6 (`NotAllowedChange`). No `HandlerError` variant and no
  `VocabularyError` variant is added; `with_operations` is infallible because
  `OperationRegistry` is already validated.
- Order: handler `Err` -> `Fault::Handler`; >32 effects ->
  `Fault::EffectLimit`; per-effect unit budget exceeded before applying ->
  `Fault::Budget { limit: ExecutionUnits }`; then the operation's own refusal
  -> `Fault::OperationRefused`. A page's operation `Budget` is
  `OperationRefusal::Budget` inside that fault, not `Fault::Budget`.
- A refusal drops its slice and never leaves a partial staged state or
  commits; `Campaign::run_script`'s own union guard (T191a) remains the
  batch-level `HistoryError::NotScriptChange` path for changes outside
  declared sets, not this fault.

## What must not change

- `PageEffect::SetQuestState`, `quest.set`, `quest.is`, `PageContext`,
  `EffectHandler`, `CheckHandler` signatures and behaviour; `MAX_PAGE_EFFECTS`
  (32) and per-effect unit accounting.
- `Interpreter::new`, `PageVocabulary::new`, `PageVocabulary::builtin`,
  `campaign_interpreter`, `Interpreter::advance_staged` and `Interpreter::advance`
  signatures; `advance_staged` takes no registry parameter; `advance` is not
  edited and is not removed (F0c-2b2/T213 owns that).
- Existing `Fault` variants, their Display/source, existing `ProblemCode`s,
  existing tests' expectations, and the executable-set action/check lists.
- Immutability of `PageVocabulary` after construction (no `&mut` mutator, no
  late registration, no deserialization path).
- One crate only: no edits to `crpg-sim`, `crpg-game`, `crpg-server`,
  `crpg-data`, `crpg-godot`, `crpg-testkit`, `crpg-contracts`, `tasks/`,
  `docs/adr/`; no dependencies added; no `unsafe`, `HashMap`/`HashSet` or
  float in `crpg-script`; no save/schema/golden change.

## Dependency edges

`crpg-script` already depends on `crpg-sim` (`crates/crpg-script/Cargo.toml:10-16`, allowed by
`tools/lint/deps.py:53`); `Operation`, `OperationRefusal`, `OperationRegistry`,
`Applied` and `HandlerRefusal` are public re-exports
(`crates/crpg-sim/src/lib.rs:73-77`; branch has them). No new dependency,
no upward edge, no cycle. Tests use existing `crpg-sim`, `crpg-data`,
`crpg-core` and dev `serde_json`.

## Definition of done

From a base containing `task/T191a`, in `crpg-script` only:

```text
cargo fmt --all
cargo clippy -p crpg-script --all-targets --locked -- -D warnings
cargo test -p crpg-script --locked
cargo test -p crpg-game --test operations --locked   # verification only; do not edit it
python tools/lint/deps.py
python tools/lint/determinism.py
python -m unittest discover -s tools/lint -p "test_*.py"
```

The `crpg-game` operations test must pass with the flag `true` (O3/O10 take
their true branches; no edit permitted). `cargo fmt --all` may reformat only
owned files. Both native gates apply per root `AGENTS.md`. Docs edited in the
same commit carry one fresh signed entry each; no past entry is rewritten.

## Out of scope

- `crpg-game` compile/operation-table or test edits (F0j-2 follow-up), and
  everything in `crpg-server`, `crpg-godot`, `crpg-testkit`.
- Any `crpg-sim` change (T191a owns `StagedState::apply_operation`, the batch
  record and commit); `area.travel` from a page (F11); rolling checks (F8);
  quest storage move (F0c-2d); deleting `advance` (F0c-2b2/T213); the host
  page pass (F0f/T200); auto-binding registry ids as page actions; any golden,
  schema, save or authored content.

## Manager edits this contract implies (not made here)

- `tasks/BACKLOG.md`: row T191b — one part, `crpg-script`, Kind C, not
  S-set, base `task/T191a` (or merged master after T191a), owns the files
  listed above.
- `tasks/T191b.md` from this adjudicated draft; add a dated ADR-0039 note
  under D99: `PageEffect::Operation(Operation)` carries the handler-chosen
  actor/target/args, the registry rides `PageVocabulary` (default builtins,
  additive `with_operations`), refusal is
  `Fault::OperationRefused { node, refusal }`, the slice is dropped so the
  parent batch is not latched, the adapter/plain state gives
  `campaign.no_batch` fault, `PAGES_CALL_OPERATIONS = true`, and compile
  accepts table operation calls while the interpreter still needs an
  `EffectBinding` until F0j-2/F0f.
- `crates/crpg-game/AGENTS.md:87` remains true and needs no edit; its O3/O10
  flag branches now run true with no edit.
- `docs/PROJECT_STATE.md` merged-task update when landed.

## Decisions for the user

None beyond the row already approved. Q2's opt-in alternative would be a
product authority choice and is flagged there.

## Open questions for the architect

1. **Actor/target source.** (a) Handler builds the whole `Operation` in
   `PageEffect::Operation(Operation)` (pick; trusted Rust can read
   `context.world()`; `ActionCall` has no entity id and `EntityId` is
   arena-minted). (b) Add a slice-level actor to `PageContext`/effect and let
   the interpreter fill it — no sound source exists for quest-state triggers
   and it would change `PageContext`/effect shape; later only if a task gives
   pages an acting identity. User-only: no.
2. **Registry default.** (a) `PageVocabulary::builtin()`/`new` default to
   `OperationRegistry::builtins()`, with consuming `with_operations` and
   `operations()` (pick; keeps both constructor signatures and needs no
   `advance_staged` change; `OperationRegistry` has no public empty
   constructor except this default). (b) Default to no operations/opt-in
   (would make every page operation `UnknownOperation` unless opted in; a
   product authority decision if preferred). User-only: yes only for (b).
3. **Fault shape.** (a) `Fault::OperationRefused { node, refusal:
   OperationRefusal }`, Display `"OperationRefused at script/page"`,
   `source()` returning `Some(refusal)` (pick; one variant preserves the
   step/refusal type). (b) Name it `Fault::Operation` or add per-step fault
   variants; (c) `source()` = `None`. User-only: no.
4. **Compile/interpreter gap.** (a) Document and test that `compile` accepts
   table operation calls while `Interpreter::new` still refuses an
   `EffectBinding`-less action call as `UnknownAction`; the host must bind the
   id until F0j-2/F0f threads the registry to validation (pick). (b) Make
   `PageVocabulary` validation accept any operation id found in its registry
   without an `EffectBinding` (needs a handler to propose the effect and
   changes startup/compile coupling; not in row F0i-2). User-only: no.
5. **Adapter handling.** (a) Do nothing special in `advance`; let
   `apply_operation` refuse on the plain `StagedState` as
   `campaign.no_batch`/earlier step 1–2 refusal and map to
   `Fault::OperationRefused` (pick; no adapter edit and matches T191a O-1).
   (b) Short-circuit in this crate before calling `apply_operation` (duplicates
   registry ordering and breaks "one place" for steps 1–2). User-only: no.
6. **Script-side `Applied::Combat` arm coverage.** (a) Accept `Ok(_)` with the
   Done path tested in `crpg-script` and combat journaling covered by T191a
   O-5(iv); `crpg-script`'s support has no `HistoryWorld` encounter fixture
   (`tests/support/mod.rs:344-470` only starts encounters on a `World`) (pick). (b) Build a `HistoryWorld` encounter setup in the new test file so
   the page path also runs `combat.end_turn`; costs fixture work without a
   second code arm. User-only: no.
7. **Re-exports.** (a) Leave `lib.rs:23-36` untouched; callers reach
   `Operation`/`OperationRefusal` via `crpg_sim` (pick; crpg-sim is already a
   public dependency and no crate outside `crpg-script` matches `Fault`
   exhaustively; `crpg-server/tests/host_pages.rs:825,877` only construct
   `Fault::QuestMoveRefused`). (b) Re-export `Operation` and `OperationRefusal`
   from `crpg_script` as additive convenience. User-only: no.

## Agent log

- 2026-12-26 (UTC) · opencode/deepseek-v4.1-flash-free + T191b-draft-a · Drafted the T191b contract from ADR-0039 F0i-2/A1.7/A3.8/AT5b, the T191a branch interface, and the `crpg-script`/`crpg-game` sources, settling the page actor/target source, registry delivery, `Copy` loss, refusal slice drop, adapter refusal, and the constant flip.
