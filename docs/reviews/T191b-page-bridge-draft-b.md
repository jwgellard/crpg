# T191b-draft-b — draft contract: `PageEffect::Operation`, the page bridge (`crpg-script`; ADR-0039 row F0i-2)

> **Status: DRAFT B, blind.** A Claude architect merges this with draft A into the real `tasks/T191b.md`. Every claim cites `file:line`; where something is absent the draft says "not found" and the search run. Sim code is read on branch `task/T191a`, cited `task/T191a:<path>:<line>`. Open seams are in the final section.

## Task
Give `crpg-script` row F0i-2 (`docs/adr/0039-crpg-range-and-scope.md:1807`):
`PageEffect::Operation`; a page's operations run A1.3 steps 1–6 (`:614-625`) on the
page's staged state through `StagedState::apply_operation` and record for the batch's
one commit; `PAGES_CALL_OPERATIONS` set to `true` (A3.8 `:1231-1248`); AT5b script
half (`:1942`). One crate: `crpg-script`; the sim half is `tasks/T191a.md` (D99).

## Parts
| Part | Crate | Scope | Proves | Two keys |
|---|---|---|---|---|
| T191b | `crpg-script` | `PageEffect::Operation` and its `apply_effect` arm; `PageContext::entity_of`; `PageVocabulary` carries the `OperationRegistry` and the operation bridge; one new `Fault` variant; `PAGES_CALL_OPERATIONS = true` | AT5b script half (B-2, B-4), one page one commit (B-3), the adapter case refused (B-5, T190 Reading 8), call parity with a player (B-6, AT5's sim shape), the vocabulary seam (B-7), the pin flip (B-8) | yes: `tests/page_operations_contract.rs` |

One part, one implementer run: one enum variant, one `Fault` variant, one accessor, one constructor plus one install loop, one `apply_effect` arm, three changed test expectations and two new test files. Nothing outside `crpg-script` is edited.

## Readings
Decisions this draft makes; each is approved with it unless the final section marks it.

1. **What T191b owns.** Not owned: the host page pass and its registry (F0f, `:1816`);
   `area.travel` as a page action (F11, `:1836`); the `ScriptContinuation` subject field
   (D69a, `crates/crpg-sim/AGENTS.md` T052 trap); AT5's host half (F0f). T191a's five
   obligations on this crate are kept verbatim (`tasks/T191a.md:962-973`): the effect
   calls `StagedState::apply_operation` and maps `Err` to a fault that drops the slice;
   operation tests run inside `Campaign::run_script`; through `advance` every page
   operation ends as `campaign.no_batch`, a fault; a slice clone is assigned back whole
   or dropped, never rebuilt through `StagedState::new`/`restage` after a page operation
   (the interpreter already does this — `crates/crpg-script/src/interpreter.rs:889-908`,
   `:947-985` — and T191b does not touch those points); `advance_staged` gains no
   parameter (`:973`).
2. **Where the registry reaches the interpreter: `PageVocabulary`.** The host builds one
   `OperationRegistry` (ADR `:591` A1.2; `crates/crpg-sim/src/operation/registry.rs:76-102`)
   and hands `PageVocabulary` to `Interpreter::new` (`crates/crpg-script/src/interpreter.rs:675-680`;
   `crates/crpg-game/src/compile.rs:122`). `PageVocabulary` is immutable after
   construction (`crates/crpg-script/src/pages.rs:115-125`) and already carries the
   per-id handler maps `apply_effect` reads (`pages.rs:256-268`), so the registry enters
   as its field: `new(actions, checks)` keeps its signature and installs
   `OperationRegistry::builtins()`; a new `with_operations(actions, checks, registry)` is
   the seam F0f plugs the host's registry into. No parameter on `advance_staged`
   (`interpreter.rs:768-773`), `advance` (`:851-861`) or `Interpreter::new`, as
   `tasks/T190.md:141-153` requires. Losing options: a parameter on `Interpreter::new`
   (breaks `crpg-game`'s `build_interpreter`, two crates); one on `advance_staged`
   (forbidden, `tasks/T191a.md:973`); a field on `StagedState` (a `crpg-sim` change; the
   registry is the host's, not staged state).
3. **Where actor and target come from: two reserved call arguments, resolved by
   placement.** `Operation` needs `actor: EntityId` and `target: Option<EntityId>`
   (`crates/crpg-sim/src/operation/mod.rs:58-67`) — runtime generational ids
   (`crates/crpg-core/src/entity.rs:60`), which no `DataValue` can carry
   (`crates/crpg-data/src/types.rs:163-186`) and `ActionCall` has only `action_id`
   and `args` (`crates/crpg-data/src/ir.rs:229-236`). Pages already speak placements
   (`Subject::Placement`, `interpreter.rs:568`; `ScriptEvent::Died { entity,
   placement }`, `:169-176`), and T190 named "the page's acting identity" as entering
   through construction or `StagedState` (`tasks/T190.md:142-144`). Settled
   convention for the bridge (Reading 4): `actor` (`DataValue::ObjectRef`, required:
   the placement of the acting entity) and `target` (`DataValue::ObjectRef`,
   optional: the placement of the target). Both resolve through the new
   `PageContext::entity_of(placement) -> Option<EntityId>`: the first entity in
   `World::ids()` order (ascending, `crates/crpg-sim/AGENTS.md` arena rule) whose
   `Combatant::placement()` or `CreatureState::placement()` equals the placement —
   the stores `ScriptEvent::from_sim` reads forward (`interpreter.rs:193-202`). Both
   arguments are **removed** from the args before the `Operation` is built, so
   `Operation::call()` (`crates/crpg-sim/src/operation/mod.rs:69-77`) and the
   journaled `call` text equal a player's call for the same operation and A1.3 step 2
   sees exactly the registry's signature. The `target` is passed `None`/`Some` and
   judged by step 2's target rule (`OperationRefusal::Target`, `mod.rs:131-132`);
   the bridge never reads the crate-private rule (`registry.rs:65-74`). A missing
   `actor` is refused at startup (`SignatureErrorCode::MissingArgument`,
   `crates/crpg-data/src/action_signatures.rs:114`); a placement with no live entity
   is `HandlerError::Refused` from the bridge, i.e. `Fault::Handler`
   (`interpreter.rs:1063-1072`). Losing options: page subject as actor (the event is
   dropped at `interpreter.rs:803-817`; a resumed slice has no subject until D69a; a
   `QuestStateChange` page has none at all); handlers scanning raw `World` state
   (insertion order, no determinism); widening `Operation` or `ActionCall`
   (crpg-sim / crpg-data, two crates).
4. **The bridge.** With `PAGES_CALL_OPERATIONS == true`, `PageVocabulary` installs,
   for every id of its registry (`registry.rs:181`), one effect binding whose handler
   is the single `op_bridge` (`pages.rs`) and whose declared signature is the
   registry's (`registry.rs:176`, e.g. `crates/crpg-sim/src/operation/builtins.rs:192-240`)
   with `actor` (required `ObjectRef`) and `target` (optional `ObjectRef`) appended
   after the declared parameters. `op_bridge` proposes exactly one
   `PageEffect::Operation`. Startup `check_call` (`interpreter.rs:614-663`) therefore
   validates the whole page call, reserved arguments included; the registry's steps
   1–2 see the stripped call. A registry parameter already named `actor`/`target` is
   refused at vocabulary build (`SignatureErrorCode::DuplicateParameter`,
   `action_signatures.rs:106`, as `VocabularyError::Actions`) — fail closed; a host
   extra named like a registry id is `duplicate_action` (the store refuses before any
   handler map insert, `pages.rs:216-235`). Check nodes never see operation ids: the
   check store keeps `quest.is` plus extras (`pages.rs:221-224`), so a check-step call
   stays `unknown_action` at startup (`interpreter.rs:622-627`), matching compile's
   `CallFault::CheckStep` (`crates/crpg-game/src/operations.rs:253-255`).
5. **`PageEffect` loses `Copy`.** `Operation` is `Debug, Clone, PartialEq, Eq` and
   holds `String` + `BTreeMap` (`crates/crpg-sim/src/operation/mod.rs:57-67`), so
   `PageEffect` derives `Debug, Clone, PartialEq, Eq` (was `… Copy …`,
   `crates/crpg-script/src/pages.rs:35`). Every use (search `grep -rn "PageEffect"
   --include=*.rs crates/`): the derive and variant (`pages.rs:35-44`);
   `EffectHandler`'s return type (`pages.rs:75` — `Result<Vec<PageEffect>, _>`,
   ownership only, no signature change); `apply_effect(effect: PageEffect)` by value
   (`interpreter.rs:1154-1159`) and its one exhaustive match (`:1160-1193`), which
   gains the new arm and moves the `Operation` out; constructors `pages.rs:184`,
   `tests/interpreter.rs:131,146,202,206`, `tests/interpreter_contract.rs:1373,1394`,
   and empty-vec returns `tests/staged_entry.rs:407`,
   `tests/staged_entry_contract.rs:480`, `crates/crpg-game/tests/interpreter_build.rs:44`.
   Each constructs a fresh value or moves it once (`interpreter.rs:1083` moves each
   effect into `apply_effect`); no site copies, so only the derive line changes. Not
   found: any other match on `PageEffect`, or any `Debug`/`Display` pin of it
   (`grep -rn 'format!("{:?}"'` over `crates/crpg-script/tests` shows only
   `tests/action_bindings.rs:1705` and `tests/interpreter_contract.rs:2046,2065`, none
   of them `PageEffect`).
6. **A refused page operation: slice, batch, other effects, exact fault.** The new
   `apply_effect` arm calls `staged.apply_operation(self.vocabulary.operations(),
   &operation)` and maps every `Err(refusal)` to `Fault::OperationRefused { node,
   refusal }`; `Ok(_)` returns `Ok(None)` — an operation raises no `ScriptEvent` (its
   journal events are recorded for the batch, `tasks/T191a.md:593-599`) and the
   `Applied` value has no page consumer yet (named gap).
   - **Slice.** `ExecutionEnd::Faulted` (`interpreter.rs:1099-1106`) drops the clone:
     `run_fresh_slice` `:906-908`, `run_resume` `:977-985` (also despawning the holder
     — crate invariant 3). Every earlier effect of the same slice, accepted operations
     included, goes with it; later nodes never run. AT5b's first sentence (ADR
     `:717-718`).
   - **Batch.** The refusal latched the *slice clone's* record
     (`task/T191a:crates/crpg-sim/src/campaign.rs:504-506`); the clone is dropped, so
     the parent is never latched — T191a's approved reading (`tasks/T191a.md:196-197`).
     The shared batch mark is set, and `Campaign::run_script` commits exactly what
     published slices recorded (`:331-345`); a caller that keeps a faulted state fails
     the whole batch closed (`:194-196`), which the interpreter never does.
   - **Exact fault.** `Fault::OperationRefused { node: Ulid, refusal:
     crpg_sim::OperationRefusal }` beside the five variants (`interpreter.rs:455-491`);
     `Display` gains one arm, name `OperationRefused`, keeping `"<Variant> at
     script/page"` (`:512-523`); `Error::source` returns the refusal (`:526-533`). No
     new `ProblemCode`: an id the vocabulary does not hold is today's
     `ProblemCode::Call(SignatureError{UnknownAction})` at
     `/nodes/{j}/body/call/action_id` (`interpreter.rs:622-627`,
     `action_signatures.rs:112`).
   - **`advance` (the adapter T213 deletes, `tasks/BACKLOG.md:513`).** It builds a
     plain `StagedState::new` (`interpreter.rs:857`), so any page operation ends as
     `OperationRefusal::Precondition(HandlerRefusal::Rule("campaign.no_batch"))`
     (T191a, `tasks/T191a.md:967-968`; `task/T191a:crates/crpg-sim/src/campaign.rs:585-589`),
     the same `Fault::OperationRefused`. The refusal stages nothing (that
     `stage_operation` returns before `stage_entry`), so nothing is ever partly
     committed through the adapter, and the slice drop removes the page's earlier
     effects — T190 Reading 8's duty (`tasks/T190.md:147-153`).
7. **One commit, at batch end.** T191b adds no commit. Steps 1–6 run on the slice's
   staged state (`tasks/T191a.md:60-64`); each accepted call's events and declared set
   are recorded and `Campaign::run_script` commits once through `commit_page_batch`
   (`task/T191a:crates/crpg-sim/src/campaign.rs:346`; `tasks/T191a.md:419-425,607-610`),
   in execution order (each call's pending page events then its own, one tick,
   consecutive sequences — T191a O-6). `OperationRefusal::Commit` never arises from the
   staged entry (`tasks/T191a.md:869`). ADR A1.7's "commits once … at slice end"
   (`:707`) is read as T191a reads it (D99, `:1010`): one commit per
   `Campaign::run_script` call; per page or per pass at F0f is Q-4.
8. **AT5b's second sentence.** "a page-called operation that stages a change outside
   its declared set is `NotAllowedChange` and nothing commits" (ADR `:718-720`): the
   call's own undeclared change is `OperationRefusal::NotAllowedChange { store }` at
   step 6 (T191a's split, `tasks/T191a.md:97-101,109-112`), turned into
   `Fault::OperationRefused`; "nothing commits" is the page's staged slice (Reading 6),
   whose earlier effects and later nodes die with it. The batch guard stays T191a's `HistoryError::NotScriptChange`; no `HistoryError` variant is added (`crates/crpg-sim/AGENTS.md:409`).
9. **`PAGES_CALL_OPERATIONS = true` and the window.** Definition `pages.rs:30-32`;
   re-export `lib.rs:35`. Readers (no code change outside `crpg-script`):
   `crpg-game/src/compile.rs:12,114` (passes it to `page_findings`),
   `crpg-game/src/operations.rs:116-120,240-262` — with `true`, an operation-table id
   at an action step is accepted (`:256`) and at a check step refused (`:253-255`).
   Tests that read it and branch: `crates/crpg-game/tests/operations.rs:18,452,791`
   (no edit; the O3 name `page_calls_to_operations_wait_for_the_page_bridge` goes
   stale — manager edit). **What compile accepts that the interpreter may still
   refuse:** (a) a `crpg.actions/1`-declared operation id
   (`crpg-game/src/operations.rs:66-95`) passes `judge_call`, but `compile` builds the
   interpreter with `PageVocabulary::builtin()` (`crpg-game/src/compile.rs:122`), whose
   registry is only `builtins()` until F0f threads the host's — the build fails
   `CompileError::Pages` with `unknown_action` at `/nodes/{j}/body/call/action_id`;
   (b) `area.travel` builds but is refused at runtime until F11 (`:1836`;
   `tasks/T191a.md:978-983`); (c) every operation through T190's `advance` adapter is
   refused at runtime (Reading 6) until F0f (`:1816`); (d) an id in a package-declared
   namespace with no binding (F15's Lua, `:1827`) stays `unknown_action` at startup.
   Compile and the interpreter agree on check-step calls and on engine-namespace ids
   absent from the table (`operations.rs:258-260` vs `interpreter.rs:622-627`).
10. **The base.** `crpg-script` calls `StagedState::apply_operation`, which exists only
    on `task/T191a` (`tasks/T191a.md:324-328`); at base `8c9e0899` the method is absent
    (`grep -n "apply_operation\|OperationRecord\|CAMPAIGN_NO_BATCH"
    crates/crpg-sim/src/campaign.rs` finds nothing — `docs/reviews/F0i-2-page-bridge-facts.md:230`).
    The implementer builds **on `task/T191a`** (branch head `9c393d62`, read with
    `git show task/T191a:<path>`) or on `master` after it merges; `<base>` in the
    Definition of done is at or after that merge. T191b edits no `crpg-sim` file, so it
    can be written unmerged but only compiled and tested on top of it.

## Shared interface
No new exported name; `PageEffect`, `PageContext`, `PageVocabulary` and `Fault` gain
members. `Interpreter::{new, advance_staged, advance}` keep their exact signatures.

```rust
// crates/crpg-script/src/pages.rs
pub const PAGES_CALL_OPERATIONS: bool = true; // was false (:32); ADR-0039 A3.8

#[derive(Debug, Clone, PartialEq, Eq)] // was Debug, Clone, Copy, PartialEq, Eq (:35)
pub enum PageEffect {
    SetQuestState { quest: Ulid, state: Ulid },
    /// A1.3 steps 1–6 via `StagedState::apply_operation`; the batch commits once.
    Operation(crpg_sim::Operation),
}

impl<'a> PageContext<'a> {
    /// The live entity whose combatant or creature record holds `placement`, the
    /// first in `World::ids()` order; `None` when none does (Reading 3).
    pub fn entity_of(&self, placement: Ulid) -> Option<EntityId>;
}

impl PageVocabulary {
    pub fn builtin() -> Self;                                   // unchanged; registry builtins()
    pub fn new(actions: Vec<EffectBinding>, checks: Vec<CheckBinding>)
        -> Result<Self, VocabularyError>;                       // unchanged; registry builtins()
    /// As `new`, over the host's registry: the operation bridge of Reading 4.
    pub fn with_operations(actions: Vec<EffectBinding>, checks: Vec<CheckBinding>,
        operations: crpg_sim::OperationRegistry) -> Result<Self, VocabularyError>;
    pub(crate) fn operations(&self) -> &crpg_sim::OperationRegistry;
}

// crates/crpg-script/src/interpreter.rs
pub enum Fault {
    /* today's five, unchanged (:455-491) */
    /// An operation the staged entry refused; the slice is dropped (F0i-2).
    OperationRefused { node: Ulid, refusal: crpg_sim::OperationRefusal },
}
```

## T191b — the page operation bridge (`crpg-script`)
### Interface
- `src/pages.rs`: Readings 3–5. `op_bridge(context, call) -> Result<Vec<PageEffect>,
  HandlerError>` (private): reads `actor`/`target` as `object_ref` (`pages.rs:172-177`),
  resolves both through `context.entity_of`, returns `HandlerError::Refused` on a
  missing/unresolvable `actor`, and proposes `PageEffect::Operation(Operation { id:
  call.action_id.clone(), actor, target, args: call.args minus actor/target })`.
  `PageVocabulary::new` delegates to `with_operations(.., OperationRegistry::builtins())`;
  the install loop adds, per registry id in ascending id order, the widened signature and
  `op_bridge` before the host's extras (a duplicate stays `duplicate_action`).
  `PageContext::entity_of` reads `self.staged.world()` only.
- `src/interpreter.rs`: `apply_effect` gains one arm: `PageEffect::Operation(operation)
  => match staged.apply_operation(self.vocabulary.operations(), &operation) { Ok(_) =>
  Ok(None), Err(refusal) => Err(Fault::OperationRefused { node, refusal }) }`. `Fault`
  gains the variant, `Fault`'s `Display` match (`:515-521`) gains
  `Self::OperationRefused { .. } => "OperationRefused"`, and `Fault::source`
  (`:528-533`) returns `Some(refusal)` for it. Nothing else changes; `advance_staged`
  (`:768-773`), `advance` (`:851-861`) and `Interpreter::new` (`:675-680`) are
  byte-identical, and `run_fresh_slice`/`run_resume`/`execute` are unedited (Reading 6).
- `src/lib.rs`: unchanged (no new export; `:34-35` already names `PageEffect`,
  `PageContext`, `PageVocabulary`, `Fault`). Imports by name: `crpg_sim::{Operation,
  OperationRegistry, OperationRefusal}`, `crpg_core::EntityId` where used.

### Behaviour
- **B-1 The staged run.** A page action proposing `PageEffect::Operation(op)` runs
  A1.3 steps 1–6 on the slice's staged state through `StagedState::apply_operation`, in
  page order, each call seeing the previous one's staged result; it raises no
  `ScriptEvent`, and its events and declared set are recorded for the batch's one commit (Reading 7).
- **B-2 A refused operation drops the whole slice.** `Err` becomes
  `Fault::OperationRefused { node, refusal }` with the sim's refusal verbatim; the slice
  is dropped (earlier effects of the same slice included), later nodes never run, and a
  resumed fault despawns its holder (Reading 6). AT5b (a).
- **B-3 One commit, execution order.** The journal grows exactly the accepted calls'
  events and the page's `Spawned`/`Despawned` in execution order, one tick, consecutive
  sequences, one commit at batch end (Reading 7).
- **B-4 An undeclared change commits nothing of the page.** A call staging a store
  outside its declared set is `NotAllowedChange { store }` at step 6, which is B-2's
  fault; nothing of the page's slice commits (Reading 8). AT5b (b).
- **B-5 The adapter refuses every page operation.** Through `advance`, and through
  `advance_staged` on a plain `StagedState`, a page operation is `Precondition(Rule(
  "campaign.no_batch"))`, stages nothing, and its slice is dropped whole: the caller's
  `World` keeps earlier completed slices and nothing of the faulted one (Reading 6, T190 Reading 8).
- **B-6 Actor/target parity.** The bridge's `Operation` names the resolved entities and
  the stripped args; its `call()` and the journaled `call` text equal a player's call for
  the same operation from the same state (Reading 3; AT5's sim shape).
- **B-7 The vocabulary seam.** `PageVocabulary` holds the registry and installs the
  bridge per id when the flag is `true`; startup checks accept a page call to a registry
  id at an action step (reserved arguments included), refuse it at a check step as
  `unknown_action`, and refuse a missing `actor` as `MissingArgument` (Reading 4). No
  `Interpreter::{new, advance_staged, advance}` signature moves.
- **B-8 The flag and the pin.** `PAGES_CALL_OPERATIONS` is `true`; the executable-set pin
  keeps its trigger/node rows and pins the action store as `EXECUTABLE_SET.actions` plus
  exactly `OperationRegistry::builtins()`'s ids (Reading 4; the changed rows below).
- **B-9 `PageEffect` is `Clone`, not `Copy`.** `Clone`/`PartialEq` round-trip an
  `Operation` effect; a `compile_fail` doctest pins that copying one variable twice does
  not compile (Reading 5).

### Tests
Files `tests/page_operations.rs` (implementer) and `tests/page_operations_contract.rs`
(two keys, the same rows through the public API); each declares
`#[allow(dead_code)] mod support;` and copies T191a's private helpers (`fixture`,
`spent`, `reg`, `op`, `snap`, `page`, `out`, `read_after`; Notation,
`tasks/T191a.md:638-640`). Every operation test runs inside `Campaign::run_script`
(`tasks/T191a.md:965-966`); "the campaign is unchanged" means `snap(&c)` is its value
before. Each row names its Behaviour.

- **P1 `a_page_operation_runs_the_staged_steps_and_journals_once`** (B-1, B-3).
  Input: `fixture()` with placement P, quest Q, `c = Campaign::new(h.clone())`; registry
  `test.mark` (T191a's QS `mark` handler) via `reg`; vocabulary `with_operations`; page
  `died(P)` with `101 set(Q, S1)`, `102 action test.mark {actor: P}`. Expected:
  `Some(Ok(_))`, one `Completed` slice; the journal after `seq` is one `Operation { id:
  "test.mark", actor: e(P), target: None, call: write_call("test.mark", {}) }` at the
  final staged tick; `c.quest_state(Q) == Ok(Some(S1))`.
- **P2 `a_page_whose_second_operation_is_refused_applies_neither`** (B-2, AT5b a).
  Input: P1's page with `102 action test.mark {actor: P} →Next 103 action test.wide
  {actor: P}` (`test.wide` = QS declared, mint run). Expected: one
  `Faulted(OperationRefused { node: 103, refusal: NotAllowedChange { store:
  Store::Entities } })`; `c.quest_state(Q) == Ok(None)`; campaign unchanged;
  `Some(Ok(_))`. Control: without node 103 the page completes with `Ok(Some(S1))`.
- **P3 `an_operation_outside_its_declared_set_commits_nothing_of_the_page`** (B-4,
  AT5b b). Input: page `101 set(Q, S1) →Next 102 action test.wide {actor: P}` and its
  twin `Campaign::apply_operation`. Expected: the page side is P2's fault at node 102
  with `c.quest_state(Q) == Ok(None)` and the campaign unchanged; the twin is `Ok`
  (T191a's named gap, `tasks/T191a.md:1002-1004`).
- **P4 `an_operation_through_the_advance_adapter_faults_and_stages_nothing`** (B-5).
  Input: P2's page run through `advance(&mut w, &[died(P)], Limits::DEFAULT)`.
  Expected: one `Faulted(OperationRefused { node: 102, refusal: Precondition(Rule(
  "campaign.no_batch")) })`, `snapshot(&w) == before` (node 101's quest set included),
  `raised == []`; the same run on a plain `StagedState` gives the same refusal.
  Control: through `Campaign::run_script` the page completes.
- **P5 `an_operation_call_names_its_actor_and_target_by_placement`** (B-6). Input: a
  world with records `e1` at P1, `e2` at P2 (the `spent` fixture extended); page
  `101 action rest.take {rest: R, actor: P1, target: P2}` against
  `OperationRegistry::builtins()`; the twin player operation `Operation { id:
  REST_TAKE, actor: e1, target: Some(e2), args: {rest: R} }`. Expected: equal area
  bytes, `history_hash`, `campaign_hash`, `last_sequence` and `version` (AT5's sim
  shape, T191a O-5's method); the journal's `call` text equals the player's. With
  `actor: P_unknown` the slice is `Faulted(Handler { node: 101, error: Refused })`;
  with `actor` absent, `Interpreter::new` returns `ProblemCode::Call` `MissingArgument`
  at `/nodes/0/body/call/args/actor`.
- **P6 `the_staged_entry_refusal_reaches_the_page_verbatim`** (B-2). Input: a page
  whose node calls `test.none` (absent from the registry) and one calling
  `area.travel {to: A, actor: P}`. Expected: `Fault::OperationRefused` with
  `UnknownOperation` (step 1) and, on a batch state, `Precondition(Rule(
  "area.no_campaign"))` respectively; each campaign unchanged; on a plain state
  `area.travel` gives `campaign.no_batch` (step order, T191a O-2).
- **P7 `the_vocabulary_declares_the_registrys_operations`** (B-7). Input:
  `with_operations(vec![], vec![], reg)` with `test.op`; a page calling `test.op
  {actor: P}` builds; the same call in a `Check` node is `ProblemCode::Call`
  `UnknownAction` at `/nodes/{j}/body/call/action_id`; a registry whose signature names
  `actor` builds no vocabulary (`VocabularyError::Actions(DuplicateParameter)`);
  `PageVocabulary::builtin()` holds `OperationRegistry::builtins()`'s ids.
- **P8 `page_effect_operation_is_clone_and_compares`** (B-9). Input: one
  `PageEffect::Operation` value cloned and compared; a `compile_fail` doctest on
  `PageEffect` (`let b = a; let c = a;` fails E0382). Expected: the clone is `==`; the
  doctest fails to compile for the stated reason.
- **Keepers, unedited:** `tests/executable_set.rs`'s trigger and node rows,
  `tests/action_bindings.rs`, `tests/audit_gaps.rs`, `tests/staged_entry*.rs`,
  `tests/campaign_pages*.rs`, and every row of `tests/interpreter.rs` and
  `tests/interpreter_contract.rs` except the three named below.

### Owns
- crates/crpg-script/src/pages.rs
- crates/crpg-script/src/interpreter.rs
- crates/crpg-script/tests/executable_set.rs
- crates/crpg-script/tests/interpreter.rs (P17 row and the `Fault` pin only)
- crates/crpg-script/tests/interpreter_contract.rs (the b17 row only)
- crates/crpg-script/tests/page_operations.rs (new)
- crates/crpg-script/tests/page_operations_contract.rs (new, two keys)
- crates/crpg-script/AGENTS.md
- docs/architecture/crpg-script.md

## Existing tests and pinned strings whose expectations change
Nothing is removed or relaxed; each row grows.

| File:line | Today | New expectation |
|---|---|---|
| `crates/crpg-script/tests/executable_set.rs:2-4` | doc: executes exactly `EXECUTABLE_SET`, flag `false` | doc: executes `EXECUTABLE_SET` plus the operation table when the flag is `true` |
| `crates/crpg-script/tests/executable_set.rs:155` | `actions == EXECUTABLE_SET.actions` | `actions` equals `EXECUTABLE_SET.actions` merged with `OperationRegistry::builtins().ids()`, ascending (the set is the registry's, never a hard-coded list) |
| `crates/crpg-script/tests/executable_set.rs:163` | `assert!(!black_box(PAGES_CALL_OPERATIONS))` | `assert!(black_box(PAGES_CALL_OPERATIONS))` |
| `crates/crpg-script/tests/interpreter.rs:1818-1828` (`vocabulary_and_index_startup`) | `builtin().actions()` equals `page_actions()` signatures | equals `page_actions()` plus each `builtins()` signature widened with `actor` (required) and `target` (optional) appended; `checks()` row unchanged |
| `crates/crpg-script/tests/interpreter_contract.rs:2089` (`b17_vocabulary_and_index_startup`) | `action_ids == ["quest.set"]` | `["area.travel", "combat.end_turn", "combat.stop", "combat.use_ability", "quest.set", "rest.take"]` (the two-keys oracle states the five literally and moves with a new sim built-in) |
| `crates/crpg-script/tests/interpreter.rs:1993-2026` (`displays_and_sources`) | five `Fault` strings pinned | gains `"OperationRefused at script/page"` and `source()` == the wrapped `OperationRefusal` |

Unchanged, read to check: `crates/crpg-game/tests/operations.rs:452,791` (branch on the
flag; only the O3 test name goes stale — manager edit);
`crates/crpg-game/tests/interpreter_build.rs:144-147` pins `Interpreter`'s `Debug`
(pages/quests only, `interpreter.rs:292-302`) and is unaffected;
`tests/interpreter_contract.rs:119-137` compares `builtin()` to `new([], [])` and moves
with both. Doc lines stating the flag's value or reader: `crates/crpg-script/AGENTS.md:21,152`,
`crates/crpg-game/AGENTS.md:87`, `docs/architecture/crpg-script.md:180`,
`docs/architecture/crpg-game.md:178` (the first two are T191b's own docs and move in
this commit; the crpg-game pair are manager edits).

## Errors
| Value | Text | Notes |
|---|---|---|
| `Fault::OperationRefused { node, refusal }` | `OperationRefused at script/page` | new; `source()` is the `OperationRefusal`, whose own `Display`/`step()` are unchanged (`crates/crpg-sim/src/operation/mod.rs:150-182`) |
| `Fault::Handler` for a missing/unresolvable `actor` | unchanged | the bridge refuses as `HandlerError::Refused` |
| `VocabularyError::Actions(SignatureError{DuplicateParameter, ..})` | unchanged text | a registry parameter named `actor`/`target` |
| `ProblemCode::Call(SignatureError{MissingArgument, ..})` | unchanged text | a page call with no `actor` |
| everything else | unchanged | no new `ProblemCode`, `HandlerError`, `VocabularyError`, `HistoryError`, event, store or panic; `OperationRefusal::Commit` never arises |

## What must not change
- The signatures of `Interpreter::new`, `advance_staged`, `advance` and
  `PageContext::world`/`quest_state`; `ScriptEvent::from_sim`; `EffectHandler`,
  `CheckHandler`, `EffectBinding`, `CheckBinding`, `Limits`, the `MAX_*` constants,
  `PageVocabulary::{builtin, new}`'s signatures and `actions`/`checks` accessors.
- Every existing test's name and every asserted value except the six rows above;
  `crates/crpg-game/tests/*`, `crates/crpg-server/tests/*` and `crates/crpg-godot`
  unedited (their `PageVocabulary::builtin()` calls keep compiling and their pages
  call no operation).
- Every golden and hash (`crates/crpg-sim/tests/goldens`, `crates/crpg-testkit/goldens`);
  `crpg-contracts`, `rust-toolchain.toml`, `tasks/`, `docs/adr/`, `crpg-data`, `crpg-sim`,
  `crpg-game`, `crpg-server`, `crpg-godot`.
- No dependency; no `HashMap`/`HashSet`; no `f32`/`f64`; no `unsafe`; no
  `#[deprecated]`; no `#[allow(..)]` except `#[allow(dead_code)]` on `mod support;`
  in the two new test files; no new file under `src/`.

## Dependency edges
None. `crpg-sim`'s `Operation`, `OperationRegistry`, `OperationRefusal` and `Applied`
are already exported crate-root names; `tools/lint/deps.py`'s `ALLOWED["crpg-script"]`
row (`tools/lint/deps.py:53`) already lists `crpg-sim`.

## Definition of done
`<base>` is the batch's base commit, at or after the `task/T191a` merge (Reading 10).
```
cargo fmt --all
cargo clippy -p crpg-script --all-targets --locked -- -D warnings
cargo test -p crpg-script --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo clippy -p crpg-godot --features engine --all-targets --locked -- -D warnings
git diff --exit-code <base> -- crates/crpg-sim/tests/goldens crates/crpg-testkit/goldens
python tools/lint/deps.py
python tools/lint/determinism.py
python -m unittest discover -s tools/lint -p "test_*.py"
git diff --check
```
`git diff --name-only <base>` lists only the Owns files. The report quotes
`git diff <base> -- crates/crpg-script/src/interpreter.rs` around the three public
signatures to show they are untouched. Documentation (signed, same commit):
`docs/architecture/crpg-script.md` gains a paragraph "**Page operations (F0i-2).**"
after "Page atomicity" (the bridge, the reserved arguments, the one batch commit, the
adapter's refusal) and updates the flag sentence at `:180`; `crates/crpg-script/AGENTS.md`
gains "T191b adds `PageEffect::Operation`, `PageContext::entity_of` and
`PageVocabulary::with_operations`; the vocabulary holds the host's `OperationRegistry` and
installs the operation bridge; a page operation runs steps 1–6 on the slice, the batch
commits once; through `advance` it is always `campaign.no_batch`." and rewrites the `:21`,
`:152` and executable-set trap (`:146-153`) lines to the new pin.

## Out of scope
- Any `crpg-data`, `crpg-sim`, `crpg-game`, `crpg-server` or `crpg-godot` change; any
  `tasks/` or ADR edit (the manager edits are below).
- The host page pass, its `Campaign::run_script` and registry threading (F0f);
  `area.travel` as a page action (F11); AT5 and AT5b's host halves; the
  `ScriptContinuation` subject field and a `PageContext::subject` accessor (D69a);
  surfacing an operation's `Applied` value to the page (named gap); Lua handlers and
  `crpg.actions/1` bindings (F13a/F15).

## Manager edits this contract implies (not made here)
- `tasks/BACKLOG.md`: row T191b, one part, C, S-set, two keys, on `task/T191a`.
- `crates/crpg-game/AGENTS.md:87` and `docs/architecture/crpg-game.md:178`: the flag
  is now `true`; `crates/crpg-game/tests/operations.rs` O3's name is stale (rename).
- T200's contract (F0f): the host builds the vocabulary as
  `PageVocabulary::with_operations(extras, checks, its_operation_registry)` at
  `crates/crpg-server/src/host/bootstrap.rs:148` and `crates/crpg-godot/src/core/mod.rs:934`,
  passes it through `build_interpreter`, and runs the page pass as `Campaign::run_script(
  area, |s| interpreter.advance_staged(s, &events, limits))`; Q-4 decides per page or
  per pass.
- ADR-0039: a dated note under the D99 notes: the reserved `actor`/`target`
  placement arguments and their stripping; the `PageVocabulary` registry seam; the
  refused-operation fault and the dropped slice; the window of Reading 9;
  `PageEffect` no longer `Copy`. F11's contract: `area.travel` keeps its staged
  refusal until travel is a designed page action. F15's contract: Lua operation
  bindings go through the same bridge signatures.

## Open questions for the architect
Each row: the options, this draft's pick, and whether **only the user** can settle it.

- **Q-1 Actor/target source.** (a) reserved `actor`/`target` placement arguments,
  stripped before the `Operation` [pick, Reading 3]; (b) the page's subject entity as
  actor (needs event threading and D69a; no actor on quest pages); (c) no convention
  — every handler builds its own `Operation`. The pick keeps the journal call
  identical to a player's and works on quest and resumed slices. **User-only: no.**
- **Q-2 Registry seam.** (a) `PageVocabulary` + `with_operations` [pick, Reading 2];
  (b) a parameter on `Interpreter::new` (edits `crpg-game`, two crates); (c) a
  `StagedState` field (edits `crpg-sim`). **User-only: no.**
- **Q-3 Scope of T191b.** (a) ship the bridge with T191b so built-in operation ids
  build and run end to end [pick, Reading 4]; (b) ship only `PageEffect::Operation` and
  defer the bridge to F0f/F15, in which case `executable_set.rs` flips only `:163` and
  compile accepts operation calls the interpreter still refuses at startup. (a) widens
  what `Interpreter::new` accepts, which the crate trap at
  `crates/crpg-script/AGENTS.md:146-153` frames as a pin failure; this draft reads A3.8
  ("operation ids in pages are `compile`'s", `:1239-1248`) as putting operation ids
  outside `EXECUTABLE_SET`, and the pin's new row as a strengthening. If that reading is
  rejected, (b) is the fallback. **User-only: yes** — it decides what ships here and when
  authored operation pages become runnable.
- **Q-4 Commit granularity at F0f.** (a) one `Campaign::run_script` per page pass, so
  the one commit is the pass's [pick, follows T191a's approved code]; (b) one
  `run_script` per page, matching A1.7's "commits once … at slice end" (`:707`)
  literally. Belongs to T200's contract. **User-only: no.**
- **Q-5 Fault shape.** (a) `Fault::OperationRefused { node, refusal }` with the
  refusal as `source` [pick, Reading 6]; (b) `Fault::Handler` carrying a synthetic
  `HandlerError` (loses the A1.3 step). **User-only: no.**
- **Q-6 The pin's status.** (a) the changed rows above are contract edits approved
  here [pick]; (b) `executable_set.rs` must stay failing until `crpg-data`'s set
  changes in its own task (then Q-3(b) is mandatory). The pick relies on the pin's own
  doc (`tests/executable_set.rs:2-4`) being T187b's specification, which this contract
  supersedes for the operation half. **User-only: yes** if (b) is a standing rule
  rather than a T187b-era trap.

## Agent log
- 2026-12-26 (UTC) · opencode-go/mimo-v2.6-pro + T191b-draft-b · Wrote the blind F0i-2 draft from the page-bridge fact pack, T191a (D99), T190 and the code at base `8c9e0899`/branch `task/T191a`: the registry seam through `PageVocabulary`, actor/target as stripped placement arguments resolved by `PageContext::entity_of`, a refused operation as `Fault::OperationRefused` dropping the slice while the batch commits the rest, the flag flip with the exact six expectation moves, and six open questions (two user-only).
