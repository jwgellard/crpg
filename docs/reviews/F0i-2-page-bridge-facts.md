# F0i-2 page bridge facts (ADR-0039 row F0i-2, script step)

## 1. Header
- Base commit: `8c9e0899c9414b96723169a36bd03d020c221898` (`git rev-parse HEAD`); the sim side read from branch `task/T191a` (commit `9c393d622d919dae15febc31e8748ca2fb88ac6d`, `git show task/T191a:<path>`).
- Date: 2026-12-26.
- `wc -l` of every file under `crates/crpg-script/src/` at base:
  - `bindings.rs` 451
  - `campaign.rs` 141
  - `interpreter.rs` 1330
  - `lib.rs` 36
  - `pages.rs` 270
  - total 2228
- Test files under `crates/crpg-script/tests/`: `action_bindings.rs` 1707, `audit_gaps.rs` 761, `campaign_pages.rs` 398, `campaign_pages_contract.rs` 799, `executable_set.rs` 164, `interpreter.rs` 2394, `interpreter_contract.rs` 2292, `staged_entry.rs` 614, `staged_entry_contract.rs` 726, `support/mod.rs` 489.

## 2. What the ADR asks
`docs/adr/0039-crpg-range-and-scope.md`.

Row F0i-2 (`:1807`):
> 1807: | F0i-2 | **Page bridge, script step** (A1.7): `PageEffect::Operation`; a page's operations run steps 1–6 on the page's staged state and commit once; `PAGES_CALL_OPERATIONS` set to `true` (A3.8). AT5b (script half) | C | `crpg-script` | 1.8, 2.2; X3 | F0i-1, F0c-2b |

A1.3 steps 1–6 (`:614-625`, and refusal rule `:627-630`):
> 614: A1.3 **One place.** The host validates and applies every operation in one
> 615: function: a player intent, an AI decision, a page action (A1.7) and an X3
> 616: call alike. The checks run in this order:
> 617: 1. the id is known;
> 618: 2. the arguments match the signature;
> 619: 3. authority: the peer controls the actor, or the caller is the server's own
> 620:    page pass or AI;
> 621: 4. the handler's precondition;
> 622: 5. the handler runs on a staged clone, under a unit budget;
> 623: 6. the declared-change check (A1.4);
> 624: 7. commit, with the journal;
> 625: 8. publication.
> 627: A failure at steps 1–7 returns one typed refusal that names the first step
> 628: that failed, and the authority hash (A2.5) is unchanged. Publication (step 8)
> 629: runs after commit; a publication fault is a host fault under the existing
> 630: host fault policy, not a refusal.

A1.7 (`:699-720`):
> 699: A1.7 **Pages and scripts call operations.** A page action may invoke an
> 700: operation (`PageEffect::Operation` in `crpg-script`). It enters A1.3 with
> 701: server authority, so a page and a player using the same id run the same
> 702: handler and the same checks. Page atomicity (`docs/architecture/crpg-script.md`
> 703: "Page atomicity") is kept:
> 704: - a page's operations run A1.3 steps 1–6 against the page's staged state
> 705:   (the staged area `World` and the staged campaign state, A2.3), in page
> 706:   order, each seeing the previous one's staged result;
> 707: - the page commits once, steps 7 and 8, at slice end; a refusal at any step
> 708:   of any of its operations drops the whole staged slice, as a page fault
> 709:   does today;
> 710: - the page's commit guard is the union of script state and the declared
> 711:   change sets (A1.4) of the operations the page called. A staged change
> 712:   outside that union is `NotAllowedChange`.
> 714: Lua handlers (X1, T055) and X3 code register operations in the same
> 715: registry. `quest.set` and `quest.is` keep working unchanged. Test (AT5): a
> 716: page `rest.take` and a player `rest.take` from the same state give the same
> 717: authority hash. Test (AT5b): a page whose second operation is refused
> 718: applies neither its first nor its second; a page-called operation that
> 719: stages a change outside its declared set is `NotAllowedChange` and nothing
> 720: commits.

A3.8 (`PAGES_CALL_OPERATIONS` part, `:1231-1248`):
> 1231: A3.8 **Validation is the same compile** (F-03; R3 F3, F4). The command is
> 1232: `crpgc validate` (`crpg-cli/src/main.rs:265`); there is no `crpgc check`,
> 1233: and none is added.
> 1234: - **The executable set is data.** `crpg-data` declares, beside
> 1235:   `page_actions` (`crpg-data/src/ir.rs:279`), which triggers and node kinds
> 1236:   execute (today `Death`, `QuestStateChange`; `Action`, `Check`, `Wait`) and
> 1237:   the declared action and check ids. A `crpg-script` test pins the set
> 1238:   against what the interpreter accepts, so it cannot drift.
> 1239: - **Operation ids in pages are `compile`'s.** `crpg-data` cannot know the
> 1240:   built-in operations (they are `crpg-sim`'s). So `crpg_data::validate`
> 1241:   reports `unknown_action` only for an id that is neither a declared page
> 1242:   action or check, nor in an engine namespace (A1.2's `crpg-data`
> 1243:   constant), nor in a namespace a `crpg.actions/1` document declares (F13;
> 1244:   none before it). Ids in those namespaces are left to `compile`, which
> 1245:   (F0j-2) checks them against the operation table, and accepts a page call
> 1246:   to an operation only when the `crpg-script` constant
> 1247:   `PAGES_CALL_OPERATIONS` is `true`. It is `false` until F0i sets it in its
> 1248:   own crate, so no step edits two crates.

AT5b (`:1942`):
> 1942: | AT5b | A page whose second operation is refused applies neither; a page-called operation outside its declared set is `NotAllowedChange` | A1.7 | F0i (script), F0f (host) |

Also relevant later notes: `:2147` (`PAGES_CALL_OPERATIONS`: F0q adds it `false`, F0i sets it `true`), `:2236` (F0i split into F0i-1 `crpg-sim` and F0i-2 `crpg-script`), `:2249` (F0i-2 starts from T190's manager edits).

## 3. The sim entry T191a built
All sim line numbers are on branch `task/T191a`; `crates/crpg-sim/src/operation/mod.rs` is unchanged by T191a (branch stat lists 9 files, none under `src/operation/`).

Signature (`task/T191a:crates/crpg-sim/src/campaign.rs:563-567`):
```rust
pub fn apply_operation(
    &mut self,
    registry: &OperationRegistry,
    operation: &Operation,
) -> Result<Applied, OperationRefusal>
```
- Body (`:568-576`): first sets the batch mark if `self.record` is `Some` (`:568-570`), calls `stage_operation` (`:571`), and on `Err` sets `record.refused = true` (`:572-574`).
- `stage_operation` (`:579-609`): `registry.check(operation)` (`:584`, steps 1–2; `OperationRegistry::check` is `pub(crate)` at base `crates/crpg-sim/src/operation/registry.rs:198-225`, while `admit` is public `:192-194`); a plain state (`record: None`) returns `Precondition(HandlerRefusal::Rule("campaign.no_batch"))` (`:585-589`, constant at `:25`); then clones self's world, drains its pending page events as `before`, calls `stage_entry(&before, Some(&self.campaign), entry, call, operation)` (`:590-592`); on success appends `Recorded::Page` for those drained payloads, then `Recorded::Run` for `staged.events` (`:593-599`), unions `staged.declared` into `record.declared` in `Store::ALL` order (`:600-603`), replaces `self.world` (`:604`) and `self.campaign` when `staged.state` is `Some` (`:605-607`), returns `staged.applied` (`:608`).
- `stage_entry` (`task/T191a:crates/crpg-sim/src/history/apply.rs:45-54`) is steps 4–6 shared with `apply_checked` (`:199-214`): combat arm calls `stage_combat` (`:55-76`), `Entry::Travel` returns `Precondition(HandlerRefusal::Rule(AREA_NO_CAMPAIGN))` (`:78-82`), handler precondition/run/budget + declared check + `Operation` event (`:84-128`). `StagedEntry` fields `world`, `state: Option<CampaignState>`, `events: Vec<HistoryEvent>`, `applied`, `declared: StoreSet` (`:36-43`). `Recorded::{Page(SimEvent), Run(HistoryEvent)}` (`:26-34`). `StagedState::apply_operation` does not commit (no `commit` call in `:563-609`; `OperationRefusal::Commit` never arises there per `tasks/T191a.md:870`).
- Error type `OperationRefusal` (base `crates/crpg-sim/src/operation/mod.rs:120-146`), every variant:
  - `BadOperationId` (step 1)
  - `UnknownOperation` (step 1)
  - `Arguments(SignatureError)` (step 2)
  - `CallTooLarge` (step 2)
  - `Target` (step 2)
  - `Precondition(HandlerRefusal)` (step 4)
  - `Run(HandlerRefusal)` (step 5)
  - `Budget` (step 5)
  - `NotAllowedChange { store: Store }` (step 6)
  - `Commit(HistoryError)` (step 7)
  - `step()` mapping `:150-158`; `Display` `:178-182`.
  - `HandlerRefusal::{Combat(CombatError), Rule(&'static str), Budget}` (`:88-97`). `Applied::{Combat(Option<ActionOutcome>), Done}` (`:80-86`). `Store` has 16 variants (`crates/crpg-sim/src/operation/context.rs:17-50`); `StoreSet` (`:106-125`).
- Batch / latch rule (`tasks/T191a.md:116-204`, code at branch campaign.rs):
  - `Campaign::run_script` (`task/T191a:crates/crpg-sim/src/campaign.rs:308-351`) builds a *batch state* with `record: Some(OperationRecord{ mark, events: vec![], declared: EMPTY, refused: false })` (`:314-324`); `StagedState::new` builds a plain state with `record: None` (`:494-500`). `Clone` clones the record; `BatchMark(Arc<AtomicBool>)` equals only itself (`Arc::ptr_eq`, `:457-476`). `OperationRecord` fields `mark`, `events: Vec<Recorded>`, `declared: StoreSet`, `refused: bool` (`:478-489`).
  - After the closure, `run_script` destructures the left state and returns `Some(Err(HistoryError::NotScriptChange))` (`:340`) for: plain state while the mark is set, batch state with another batch's mark, or latched (`refused: true`) (`:331-341`). A state made plain before any call (`mark` clear) gets T185's verdict (`:333`).
  - Any `Err` from `apply_operation` sets `refused`; later calls still run (`tasks/T191a.md:188-204`, branch campaign.rs:568-575). The mark is set by every call on a batch state at any step, before step 1 (`:568-570`).
  - Union guard: `World::script_only_change(staged, declared)` (`task/T191a:crates/crpg-sim/src/world.rs`, cited at `tasks/T191a.md:238-262`); campaign half in `run_script` `:342-345` (`CampaignState::script_only_change` or every differing store declared).
  - Commit tail `commit_page_batch(staged, recorded, declared, campaign_ok)` (`task/T191a:crates/crpg-sim/src/history/world.rs:345-402`): refuses `Recorded::Page` payloads other than `Spawned`/`Despawned` (`:363-368`), refuses `Spawned`/`Despawned` id sets not equal to live-id differences (`:380-393`), then `script_only_change` (`:394-396`), then `campaign_ok` (`:397-399`), then commits records in order then drained events at the staged tick (`:400-401`). `HistoryWorld::run_script` source unchanged (`:317-325`, `tasks/T191a.md:292-295`).
  - What it records: accepted calls' journal events (`Recorded::Run`, including `HistoryEvent::Operation` for handlers and no `Operation` envelope for combat built-ins, `tasks/T191a.md:96-102`, `task/T191a:.../apply.rs:55-76`) and the union of their declared `StoreSet`s; page events pending before each accepted call as `Recorded::Page` (`tasks/T191a.md:205-225`).
- `tasks/T191a.md`'s items a script caller must obey (`tasks/T191a.md:962-973`, "T191b's contract (F0i-2) must say five things"):
  - `:963-964`: the page effect calls `StagedState::apply_operation` and maps its `Err` to a fault that drops the slice (AT5b script half).
  - `:965-966`: operation tests run inside `Campaign::run_script`, because a plain `StagedState` refuses `campaign.no_batch`.
  - `:967-968`: through T190's adapter every page operation ends as that refusal, a fault, satisfying T190 Reading 8.
  - `:969-972`: a slice clone is assigned back whole or dropped, never rebuilt through `StagedState::new` (or T185's `restage`) after a page operation: `Campaign::run_script` then refuses the whole batch (O-11); reading through `camp` on a clone is harmless.
  - `:973`: it adds no parameter to `advance_staged`.
- Other T191a constraints on a script caller: `area.travel` refused from a page (`area.no_campaign`) until F11 (`tasks/T191a.md:978-983`, branch apply.rs:78-82); `campaign.no_batch` on plain states (`tasks/T191a.md:122-128`); named gap: a page may not mint and remove one entity in one commit (`tasks/T191a.md:1002-1004`, branch history/world.rs:380-393); tests use `Campaign::run_script` and the five-second rules `tasks/T191a.md:642-710`; F0c-2d later revises `campaign_ok` because today a page changing quests and a declared variable together would be refused (`tasks/T191a.md:984-986`); a rolling check declares `Store::Rng` and definitions reach handlers via registry/context served by `stage_entry` (`tasks/T191a.md:987-989`).

## 4. `PageEffect` today
- Definition (`crates/crpg-script/src/pages.rs:34-44`):
```rust
/// A world change a handler proposes; only the interpreter applies it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageEffect {
    /// Move `quest` to `state` (R4(b)); the interpreter judges the move.
    SetQuestState {
        /// The quest to move.
        quest: Ulid,
        /// The state it enters.
        state: Ulid,
    },
}
```
- Every variant: only `SetQuestState { quest: Ulid, state: Ulid }` (`pages.rs:36-44`).
- Type uses: `EffectHandler = for<'a> fn(&PageContext<'a>, &ActionCall) -> Result<Vec<PageEffect>, HandlerError>` (`pages.rs:72-75`); re-exported at `lib.rs:34-35`; `MAX_PAGE_EFFECTS = 32` (`pages.rs:28`).
- Every match on `PageEffect` in the workspace: one, `Interpreter::apply_effect` (`crates/crpg-script/src/interpreter.rs:1154-1194`), `match effect { PageEffect::SetQuestState { quest, state } => { ... } }` (`:1160-1193`), exhaustive with no wildcard; it calls `staged.set_quest_state(quest, state)` (`:1190`) and returns `Some(ScriptEvent::QuestEntered { quest, state })` (`:1191`) or one of three `Fault::QuestMoveRefused` (`:1164-1189`). Search: `grep -rn "match .*effect\|PageEffect" --include=*.rs crates/` found no other match on `PageEffect`.
- Every constructor:
  - `pages.rs:184` (`set_quest`, the built-in `quest.set` handler, `:180-188`).
  - Tests: `tests/interpreter.rs:131` (`many` handler), `:146` (`no_param` style handler), `:202` and `:206` (two different `SetQuestState`, `:196-210`); `tests/interpreter_contract.rs:1373` (`many_handler`), `:1394` (`raw_handler`).
  - No constructor in `tests/staged_entry.rs` (`:407` returns empty `Vec<PageEffect>`) or `tests/staged_entry_contract.rs` (`:480`), or in `crates/crpg-game/tests/interpreter_build.rs:44` (`no_effects` returns `Ok(Vec::new())`).
- `PageEffect` requires `Copy` in its derive (`pages.rs:35`); `apply_effect` takes `effect: PageEffect` by value (`interpreter.rs:1157`).

## 5. `PAGES_CALL_OPERATIONS`
- Definition (`crates/crpg-script/src/pages.rs:30-32`):
```rust
/// Whether a page action may call an operation (ADR-0039 A3.8). `false`
/// until F0i; `crpg-game`'s compile reads it (F0j-2).
pub const PAGES_CALL_OPERATIONS: bool = false;
```
- Re-export: `crates/crpg-script/src/lib.rs:34-35`.
- Readers in code:
  - `crates/crpg-game/src/compile.rs:12` imports it; `:114` passes it to `page_findings(&loaded, &operations, PAGES_CALL_OPERATIONS)`.
  - `crates/crpg-game/src/operations.rs:116-120,135` takes `pages_call_operations: bool`; `judge_call` (`:240-262`) returns `CallFault::NotAllowed` when the id is in the operation table and the flag is false (`:249-252`), `CallFault::CheckStep` when true and step is `Check` (`:253-255`), accepts at `Action` step when true (`:256`).
  - No other code reader: `grep -rn "PAGES_CALL_OPERATIONS" crates/ docs/ tasks/` lists only `pages.rs:32`, `lib.rs:35`, `compile.rs:12,114`, tests, AGENTS/architecture docs, ADR.
- Tests that pin/read it:
  - `crates/crpg-script/tests/executable_set.rs:3` (doc says it is `false`), `:12` import, `:163` `assert!(!std::hint::black_box(PAGES_CALL_OPERATIONS));`.
  - `crates/crpg-game/tests/operations.rs:18` import; `:452` (O3 `page_calls_to_operations_wait_for_the_page_bridge`) reads the flag: while false expects two `NotAllowed` findings (`:455-479`), while true expects no "pages cannot call operations" message (`:480-492`); `:791` (O10) reads it and asserts the `rest.take` finding only while false (`:791-805`).
  - `crates/crpg-game/AGENTS.md:87` records the constant is read once and that test O3 reads it "so F0i's flip breaks no test here".
- Docs that state its current value/reader: `crates/crpg-script/AGENTS.md:21,152`, `crates/crpg-game/AGENTS.md:87`, `docs/architecture/crpg-script.md:180`, `docs/architecture/crpg-game.md:178`, ADR `:1234-1248`, `:2147`.

## 6. The page runner
- `Interpreter::advance_staged(&self, staged: &mut StagedState, events: &[ScriptEvent], limits: Limits) -> AdvanceReport` (`crates/crpg-script/src/interpreter.rs:763-845`, signature `:768-773`). It reacts only to `events` and `staged.world().due_continuations()` (`:782-789`, invariant `crates/crpg-script/AGENTS.md:108-113`), never drains or reads the staged queue (`interpreter.rs:6-13`).
- `PageContext<'a>` (`crates/crpg-script/src/pages.rs:46-70`): private field `staged: &'a StagedState` (`:50`), `world(&self) -> &'a World` (`:55-57`), `quest_state(&self, quest) -> Option<Ulid>` (`:60-62`), crate-visible `new(staged)` (`:67-69`). Constructed only by the interpreter at `interpreter.rs:1033` (check handler) and `:1059` (action handler).
- How a page's effects reach `StagedState`:
  - `execute` (`interpreter.rs:992-1150`) runs on a slice clone supplied by `run_fresh_slice` (`:882-910`, clone `:889`) or `run_resume` (`:913-988`, clone `:952`).
  - `NodeBody::Action` calls the `EffectHandler` with `PageContext::new(&*staged)` (`:1057-1061`), refuses `effects.len() > MAX_PAGE_EFFECTS` as `Fault::EffectLimit` (`:1075-1082`), charges one unit per effect (`:1083-1095`), then `self.apply_effect(staged, effect, node_id)` (`:1096-1107`).
  - `apply_effect` mutates the slice's `StagedState` through `staged.set_quest_state(quest, state)` (`:1190`; method at `task/T191a:crates/crpg-sim/src/campaign.rs:524-526` on branch, base `StagedState` delegates) and returns `ScriptEvent::QuestEntered` into `held` (`:1191`, pushed `:1097`).
  - The slice is assigned back whole on completion or `wait` (`run_fresh_slice:893-905`, `run_resume:947-975`) and dropped on a fault (`:906-908`, `:977-985`); this is per-slice atomicity. `advance_staged` itself never calls a commit.
- Where it commits once:
  - `Campaign::run_script` (`task/T191a:crates/crpg-sim/src/campaign.rs:308-351`): the closure runs once on the batch state (`:325`), then one `held.commit_page_batch(world, events, declared, campaign_ok)` (`:346`), then `self.state = campaign` (`:349`), `Some(Ok(result))` (`:350`); every refusal returns before commit (`:340`, `:347`). So a page's multiple slices/ops inside the closure become one commit at the end of `run_script`.
  - Today's host page pass instead calls `HistoryWorld::run_script(|world| bound.interpreter.advance(world, &events, bound.limits))` (`crates/crpg-server/src/host/pages.rs:98-100`); `HistoryWorld::run_script` is unchanged by T191a and ends in `commit_script_batch`/`commit_page_batch` empty (`task/T191a:crates/crpg-sim/src/history/world.rs:317-336`). A refused pass becomes `HostError::Invariant("page pass refused by the history")` (`host/pages.rs:115`).
  - `crpg-script` itself never names `Campaign` or calls `run_script`; its tests stage via `support::stage` = `StagedState::new` (`tests/support/mod.rs:248-249`), and no `crpg-script` test calls `Campaign::run_script` (`grep -rn "Campaign::\|run_script" crates/crpg-script/tests/*.rs` returned nothing).
- The `advance` adapter (`crates/crpg-script/src/interpreter.rs:847-861`): doc says transitional, kept for `crpg-server`'s page pass until F0f, deleted by F0c-2b2 (`:847-850`); body builds `StagedState::new(world.clone(), CampaignState::new())` (`:857`), calls `advance_staged` (`:858`), writes `*world = staged.into_parts().0` (`:859`). `tasks/T190.md:127-130` names the deletion row F0c-2b2 (`crpg-script`, after F0f); `tasks/BACKLOG.md:513` lists row `T213` as that F0c-2b2 task (delete the `advance` adapter).
- Callers of `advance`: `crates/crpg-server/src/host/pages.rs:100`; `crates/crpg-script/tests/staged_entry.rs:388,448,454`; `crates/crpg-script/tests/staged_entry_contract.rs:290,452,513,527`. (Other `.advance(` hits are `Host::advance`/`Hosting::advance`, not the interpreter; `grep -rn "\.advance(" crates/crpg-script crates/crpg-server crates/crpg-game crates/crpg-testkit`.)

## 7. Page vocabulary and `not_executed`
- How a page names an action/check (data side, `crpg-data`):
  - `ActionCall { action_id: String, args: BTreeMap<String, DataValue> }` (`crates/crpg-data/src/ir.rs:229-236`); `ActionSignature { action_id, parameters }` (`:238-246`).
  - Engine page actions/checks: `QUEST_SET = "quest.set"`, `QUEST_IS = "quest.is"` (`ir.rs:260-263`), `page_actions()` returns exactly `quest.set` with `quest` then `state: ObjectRef` (`:277-281`), `page_checks()` returns exactly `quest.is` (`:283-287`).
  - `ExecutableSet { triggers, nodes, actions, checks }` (`ir.rs:289-301`); `EXECUTABLE_SET = { triggers: ["death","quest_state_change"], nodes: ["action","check","wait"], actions: [QUEST_SET], checks: [QUEST_IS] }` (`:303-309`). `ENGINE_NAMESPACES` = `area, check, combat, create, dialogue, item, level, party, quest, rest, var` (`:311-315`).
  - A page names a call only through `NodeBody::Action { call }` / `NodeBody::Check { call }`; there is no operation effect today (§4).
- The executable set pin (T187b): `crates/crpg-script/tests/executable_set.rs:1-4` doc; `classify` and `classify_node` are wildcard-free matches over every `Trigger`/`NodeBody` (`:15-46`); `executable_set_matches_the_interpreter` (`:59-164`) checks every trigger/node word against `EXECUTABLE_SET.triggers`/`.nodes` (`:92`, `:136`), the builtin vocabulary ids against `EXECUTABLE_SET.actions`/`.checks` (`:149-161`), and `!PAGES_CALL_OPERATIONS` (`:163`). `crates/crpg-script/AGENTS.md:146-153` records that changing what the interpreter accepts fails this test until `crpg-data` changes in its own task.
- Refusals a page gets for an unknown or non-executable id:
  - Data `validate`: `crates/crpg-data/src/runnable.rs:490-590` (page container walk): unknown trigger `UnsupportedTrigger` (`:498-509`); unsupported node kind `UnsupportedNode` (`:546-558`); action/check id known only if a `crpg.actions/1` package declares it, or it is in `EXECUTABLE_SET.actions/checks`, or (when no package) `id_namespace(id)` is an engine namespace (`:559-574`); otherwise `DiagnosticCode::UnknownAction` at `/graphs/{g}/nodes/{j}/body/call/action_id` with message "which no engine namespace or declared package provides" (`:575-589`). `validate` judges only `quest.set`/`quest.is` calls for signature validity (`crates/crpg-data/src/validation.rs:2466-2492`). `NOT_EXECUTED` (`runnable.rs:74-...`) has no row about operation calls (`grep -n "operation\|call\|action\|node"` over `runnable.rs:74-310` found only quest `on_enter` at line 282 relative region; no operation/call row).
  - `compile` (`crpg-game`): `page_findings` (`crates/crpg-game/src/operations.rs:115-221`) calls `judge_call` (`:239-262`): `quest.set`/`quest.is` pass (`:246-248`); id in `OperationTable` with `PAGES_CALL_OPERATIONS == false` → `CallFault::NotAllowed` (`:249-252`) → `DiagnosticCode::UnknownAction` at `/graphs/{g}/nodes/{j}/body/call/action_id`, message "pages cannot call operations in this engine build" (`:145-151`, `:160-167`); flag true and a `Check` step → `CallFault::CheckStep` (`:253-255`, message `:152-158`); in an engine namespace but absent from the table → `CallFault::Unknown` (`:258-260`, message `:138-144`); any other id is left to data validation (`:261`).
  - Data `validate` passes an engine-namespace id like `rest.take` as known (`runnable.rs:571-573`), leaving it to `compile` (ADR `:1239-1248`).
  - Interpreter startup (`Interpreter::new`, `interpreter.rs:665-761`): `check_page` → `check_node` (`:591-612`): condition/branch/sequence/call-script/call-graph → `ProblemCode::UnsupportedNode` (`:599-607`); `Action`/`Check` → `check_call` (`:608-609`) which runs `store.validate_call(store.identity(), call)` against the vocabulary's action/check store (`:622`); failure becomes `ProblemCode::Call(SignatureError)` at pointer `/nodes/{j}/body/call{error.pointer}` (`:623-627`). Since `PageVocabulary::builtin`/`new` installs only `quest.set`/`quest.is` plus trusted extras (`pages.rs:201-243`), any other id is a `SignatureErrorCode::UnknownAction` (`crates/crpg-data/src/action_signatures.rs:111-112,144`) displayed `unknown_action at /nodes/{j}/body/call/action_id` (`interpreter.rs:352-380,364`). `ProblemCode` variants `interpreter.rs:316-349`.

## 8. Tests and goldens under `crates/crpg-script/`
- Exhaustive matches on the type/related public enums:
  - `PageEffect`: only `Interpreter::apply_effect` (`src/interpreter.rs:1160-1193`), no wildcard (§4). Tests never match on `PageEffect`; they only construct it (§4) or return `Vec<PageEffect>` (`tests/staged_entry.rs:407`, `tests/staged_entry_contract.rs:480`).
  - `ProblemCode`: `problem_code_str` (`src/interpreter.rs:353-369`) and `Error::source` (`:387-390`, wildcard); tests compare codes with `assert_eq!` (`tests/interpreter.rs:630` etc., `tests/executable_set.rs:142-145`).
  - `Fault`: exhaustive `Display` name match (`src/interpreter.rs:515-521`) and `Error::source` (`:528-533`, wildcard); `BudgetLimit::Display` (`:505-507`).
  - `NodeBody` matches: `src/interpreter.rs:598-611`, `:1030-1148` (wildcard `_ => unreachable!` at `:1147`), plus wildcard-free `classify_node` in `tests/executable_set.rs:35-46`.
- Debug/Display pins:
  - `tests/interpreter.rs:1993-2026` `displays_and_sources`: pins `Fault::{Budget, Handler, EffectLimit, QuestMoveRefused, StaleContinuation}` strings `"<Variant> at script/page"` and `source()`; pins `BudgetLimit` strings (`:2028-2035`); pins `VocabularyError` Display/source (`:2037-2047`).
  - `ProblemCode`/`PageProblem` display lists pinned in `tests/interpreter.rs:467,1710,1757,2103,2138` and `tests/interpreter_contract.rs:561,614,798`; `VocabularyError` in `tests/interpreter_contract.rs:2105-2114`.
  - Handler/binding Display pins: `tests/action_bindings.rs:1644-1700`; `tests/campaign_pages.rs:315,340`; `tests/campaign_pages_contract.rs:623,670,689-771`.
  - `Debug` pins: `tests/action_bindings.rs:1704` comments that `PageVocabulary` Debug never prints function addresses; search `grep -n 'format!("{:?}"' crates/crpg-script/tests/*.rs` found none formatting `PageEffect`/`Fault` Debug.
- Snapshot / golden files: none under `crates/crpg-script/` (`find crates/crpg-script -type d` = `src`, `tests`, `tests/support`; every non-source file is `AGENTS.md`/`Cargo.toml`). In-memory snapshots (serialized `World` + `state_hash`) are computed in `tests/interpreter.rs:33`, `tests/staged_entry.rs:31`, `tests/staged_entry_contract.rs:36`, `tests/action_bindings.rs:297`, `tests/audit_gaps.rs:268`; they compare computed values, no stored golden.
- Conformance (two-keys) and pin suites: `tests/interpreter_contract.rs` (T053b two-keys, header `:1-9`), `tests/staged_entry_contract.rs` (T190a two-keys, header `:1-7`, adapter rows V1/V2 keep `adapter_` prefix for F0c-2b2 deletion), `tests/campaign_pages_contract.rs` (T168c two-keys, header `:1-5`), `tests/executable_set.rs` (T187b pin, `:1-4`). Other tests: `tests/action_bindings.rs`, `tests/audit_gaps.rs`, `tests/campaign_pages.rs`, `tests/interpreter.rs`, `tests/staged_entry.rs`; shared support `tests/support/mod.rs`.
- External tests that construct `PageEffect` handlers: `crates/crpg-game/tests/interpreter_build.rs:11,44` (returns empty vec), and `crates/crpg-game/tests/operations.rs:452,791` (reads `PAGES_CALL_OPERATIONS`).

## 9. Guards
- Source-walk tests: none in `crpg-script` (`grep -rn "include_str\|fs::read\|CARGO_MANIFEST_DIR\|read_to_string\|read_dir" crates/crpg-script/tests crates/crpg-script/src` returned nothing); `grep -rn "source_walk\|crpg-script/src" --include=*.rs crates/` returned nothing outside unrelated include paths. The executable-set pin (`tests/executable_set.rs`) is the crate's startup/behaviour pin.
- `tools/lint/deps.py`:
  - `ALLOWED["crpg-script"] = ({"crpg-core", "crpg-data", "crpg-rules", "crpg-sim"}, set())` (`tools/lint/deps.py:53`); `crpg-game` may depend on `crpg-script` (`:55`).
  - `IO_FREE_CRATES` includes `crpg-script` (`:87-90`); `IO_CRATES` forbidden transitive/normal names (`:91`).
  - `FORBID_UNSAFE = "#![forbid(unsafe_code)]"` (`:96`), checked on every crate root `src/lib.rs`/`src/main.rs`/`src/bin/*.rs` (`:285-301`); `crates/crpg-script/src/lib.rs:1` carries it.
  - Lint self-tests pin the crate's row: `tools/lint/test_deps.py:509,545,556`.
  - Manifest today: normal `crpg-core`, `crpg-data`, `crpg-sim`; dev `serde_json` (`crates/crpg-script/Cargo.toml:10-16`).
- Determinism lint (`tools/lint/determinism.py`): `CRATES = ["crpg-core", "crpg-rules", "crpg-sim", "crpg-nav", "crpg-ai", "crpg-game"]` (`:69`); `NO_FLOAT_CRATES = ("crpg-core","crpg-rules","crpg-nav","crpg-ai")` (`:71`), `NO_F64_CRATES = ("crpg-sim","crpg-game")` (`:73`). `crpg-script` is in none of these, so no `determinism.py` rule scans it (`determinism.py:1-30,69-90,275-280`). The crate's own contract still says "no `HashMap`/`HashSet`, no floats" (`crates/crpg-script/AGENTS.md:72-73`) and "uses no `HashMap`/`HashSet` or float" (`:145`).
- Root `AGENTS.md` (`../crpg-slots/slot-3/AGENTS.md`): bans `HashMap`/`HashSet` in core/rules/sim/ai/game and floats in core/rules/ai (not `crpg-script`); crate-root `#![forbid(unsafe_code)]` is required on `src/bin/*.rs` too.

## 10. Risks
- `PageEffect` derives `Copy` (`crates/crpg-script/src/pages.rs:35`) while `Operation` has `String` and `BTreeMap` (`crates/crpg-sim/src/operation/mod.rs:58-67`); an `Operation` variant drops `Copy`, affecting `EffectHandler` (`pages.rs:74-75`) and by-value `apply_effect` (`interpreter.rs:1154-1158`).
- `Interpreter` has no `OperationRegistry`/`Operation` field (`crates/crpg-script/src/interpreter.rs:285-290`), `Interpreter::new` takes only pages/quests/subjects/vocabulary (`:675-680`), `PageVocabulary` has only action/check stores and handlers (`pages.rs:121-125`), and `advance_staged` takes no registry (`interpreter.rs:768-773`), while `tasks/T191a.md:973` forbids adding a parameter to `advance_staged`.
- `ActionCall` carries only `action_id` and `args` (`crates/crpg-data/src/ir.rs:231-236`), `PageContext` exposes only `world`/`quest_state` (`pages.rs:48-69`), yet `Operation` requires `actor: EntityId` and `target: Option<EntityId>` (`crates/crpg-sim/src/operation/mod.rs:58-67`); no actor/target source exists on the page path today.
- `advance` builds a plain `StagedState::new` (`interpreter.rs:857`); any page operation through it returns `Precondition(Rule("campaign.no_batch"))` (`task/T191a:crates/crpg-sim/src/campaign.rs:585-589`, `tasks/T191a.md:967-968`), and the host page pass still uses it inside `HistoryWorld::run_script` (`crates/crpg-server/src/host/pages.rs:98-100`), not `Campaign::run_script`.
- T191a is unmerged: base `8c9e0899` `crates/crpg-sim/src/campaign.rs` has no `apply_operation`/`OperationRecord`/`BatchMark` (`grep -n "apply_operation\|OperationRecord\|CAMPAIGN_NO_BATCH" crates/crpg-sim/src/campaign.rs` at base returns nothing); `crates/crpg-script` cannot compile a call to `StagedState::apply_operation` until `task/T191a` lands.
- A slice rebuilt through `StagedState::new` or `restage` after a page operation makes `Campaign::run_script` refuse the whole batch (`tasks/T191a.md:969-972`; branch `campaign.rs:331-341`); the interpreter's slice handling must keep assigning the clone back whole or dropping it (`interpreter.rs:889-908,947-985`).
- A refused page operation latches the batch (`task/T191a:crates/crpg-sim/src/campaign.rs:568-575`, `tasks/T191a.md:188-204`); if the script crate keeps a faulted slice instead of dropping it, every page in the batch commits nothing and the host maps it to `HostError::Invariant` (`crates/crpg-server/src/host/pages.rs:115`).
- Flipping `PAGES_CALL_OPERATIONS` to `true` (`pages.rs:32`) makes `executable_set.rs:163` fail unless updated, and lets `crpg-game` `compile` accept operation calls from action steps (`crpg-game/src/operations.rs:249-256`) that the interpreter's vocabulary may still refuse as `ProblemCode::Call(UnknownAction)` (`interpreter.rs:622-627`) until F0f/F0j-2 thread a registry (`tasks/T191a.md:974-977`, ADR `:1810,1816`).
- `area.travel` is refused from a staged page as `area.no_campaign` (`task/T191a:crates/crpg-sim/src/history/apply.rs:78-82`, `tasks/T191a.md:978-983`); F11 owns travel as a page action.
- A page that mints and removes one entity in one commit is refused (`task/T191a:crates/crpg-sim/src/history/world.rs:380-393`, `tasks/T191a.md:1002-1004`), a named gap vs live calls.
- Any new `Fault` variant needs an arm in the exhaustive `Display` match (`crates/crpg-script/src/interpreter.rs:515-521`) and will fail the pinned strings in `tests/interpreter.rs:1993-2026`.
- F0c-2d will change `Campaign::run_script`'s `campaign_ok` expression because today a page changing quests and a declared variable together would be refused (`tasks/T191a.md:984-986`; branch `campaign.rs:342-345`).

## Agent log
- 2026-12-26 (UTC) · opencode/deepseek-v4.1-flash-free + T191b-facts · Wrote the F0i-2 fact pack from ADR-0039 F0i-2/A1.3/A1.7/A3.8/AT5b, branch `task/T191a`, and the `crpg-script`/`crpg-data`/`crpg-game` source at base `8c9e0899`.

- 2026-12-31 (UTC) · Codex/GPT-6 + privacy review · Removed workstation-specific details from the setup or evidence record.
