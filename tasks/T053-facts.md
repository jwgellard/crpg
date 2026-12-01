# T053 facts — event IR interpreter (`crpg-script`)

## Requirements

- `Wait` node in event IR (`docs/CRPG_ENGINE_SPEC.md:617`) — `Wait(ticks: u64) -> next` (relative simulation ticks; suspends, persists).
- Serializable mid-execution (`docs/CRPG_ENGINE_SPEC.md:624`) — a `Wait` node inside a running graph must survive save/load and server restart; model running graphs as entities with a `ScriptContinuation` component; continuations are world-owned serializable IR state added by a separate sim task before the interpreter; a live Lua stack or coroutine is never saved.
- Tick-based waits (`docs/CRPG_ENGINE_SPEC.md:625`) — `Wait` stores a relative count of simulation ticks.
- Budgeted graph (`docs/CRPG_ENGINE_SPEC.md:630`) — maximum node count and instruction/bytecode budget per trigger invocation; 1024 node dispatches and 100,000 execution units per resumed trigger slice, nested call depth ≤ 32; node charged once on entry; nested graphs share counters; each Lua instruction run by `CallScript` consumes one shared execution unit with per-call Lua ceiling 100,000 never granting extra shared budget; first exceeded limit aborts, propagates to trigger and discards staged effects since last committed boundary; `Wait` commits the slice and resume gets a fresh slice budget; aggregate triggers per tick scheduled and capped separately by the interpreter task.
- Lua instruction-count hook and memory ceiling (`docs/CRPG_ENGINE_SPEC.md:686`) — abort after N instructions, memory ceiling 2 MiB per script context; no wall-clock abort.
- No coroutine yields across tick boundaries (`docs/CRPG_ENGINE_SPEC.md:687`) — long waits use IR `Wait`, not a suspended Lua coroutine.
- Tick stage 6 (`docs/CRPG_ENGINE_SPEC.md:952`) — run event graphs and script continuations.
- Event graph node types and compilation (`docs/CRPG_ENGINE_SPEC.md:501`) — `graphs/*.json` visual event graphs compile to the same IR.
- Authoring levels (`docs/CRPG_ENGINE_SPEC.md:600`) — level 0 property checkboxes on trigger/door/container produce IR; level 1 visual event graph produces IR.
- Event graph node calls script (`docs/CRPG_ENGINE_SPEC.md:605`) — an event graph node `Call Script(...)` is how levels meet.
- Event IR graph types in crpg-data (`docs/CRPG_ENGINE_SPEC.md:2017`) — event-IR graph types (`Trigger`/`Node`/action signatures), including tick-count `Wait`, per ADR-0008.
- §19.2 item 19 (`docs/CRPG_ENGINE_SPEC.md:1701`) — The event IR interpreter with serializable `Wait` continuations.
- ADR-0008 event ownership (`docs/adr/0008-event-ownership.md:38`) — Event-IR graph types (`Trigger` / `Node` / action signatures) live in `crpg-data` as campaign content.
- ADR-0038 E1 (`docs/adr/0038-authoring-ux.md:380`) — pages before graphs: event page is one trigger with subject, zero or more conditions, ordered actions; `on` operation and GUI Events editor write one page as one `EventGraph` whose nodes are conditions then actions in sequence.
- ADR-0038 E2 (`docs/adr/0038-authoring-ux.md:387`) — requirements on T053's IR and interpreter: (a) page is valid `EventGraph` and runs; (b) trigger names its subject; (c) conditions and actions are calls against declared signatures; (d) evaluation order is authored order; (e) no polling; (f) bad call is diagnostic with pointer.
- ADR-0038 E4 (`docs/adr/0038-authoring-ux.md:405`) — MVP quest completes by page "When <enemy> dies → set quest to Completed".
- ADR-0038 E5 (`docs/adr/0038-authoring-ux.md:409`) — visual graph editor stays M8; a page is a valid graph.
- ADR-0038 R4 (`docs/adr/0038-authoring-ux.md:724`) — events drive quests: quest is states plus allowed moves, move carries no condition; only actions change quest state; checks are "if" conditions on event pages/dialogue choices, never watchers; trigger "quest <q> enters <state>" exists; event coverage rule.
- ADR-0038 R6 (`docs/adr/0038-authoring-ux.md:773`) — hook subjects: placement, any of a kind, or tag; IR triggers gain subject; `Trigger::Death` carries none today (`crates/crpg-data/src/ir.rs:64–65`).
- ADR-0038 R8 (`docs/adr/0038-authoring-ux.md:796`) — hooks shown where they act: object/quest tabs list event pages and dialogue actions naming the object.
- ADR-0038 R9 (`docs/adr/0038-authoring-ux.md:803`) — Play from here: test setup through authoritative server path.
- T053 row (`docs/IMPLEMENTATION_PLAN.md:290`) — `crpg-script`, prerequisites T029b, T052, T101 draft: event IR interpreter with serializable `Wait` continuations (§19.2 #19) and D17 budgets; IR must be authorable by people through M8's graph editor and by agents; contract waits on T101 draft's event-authoring section.
- D17 (`tasks/POST-T018-DECISIONS.md:371`) — T029b immutable trusted binding store and synchronous dispatch slice; no Lua, Wait, native loading or resumed coroutine in that task; later graph/interpreter tasks use world-owned serializable IR continuations in a separate earlier sim task; never store live Lua stack/coroutine in a save; E010 policy selected: 1024 node dispatches and 100,000 execution units per resumed trigger slice; max nested call depth 32; charge node once on entry; each Lua instruction consumes one shared execution unit and per-call Lua counter; per-call ceiling 100,000 never grants extra shared budget; nested graphs share counters; abort first exceeded limit, propagate to trigger, discard staged effects since last committed yield/trigger boundary; Wait commits valid slice and serializes continuation; resume gets new slice budget; bounds a slice not aggregate triggers per server tick; Lua per-state ceiling 2 MiB; instruction hooks check at each instruction; no wall-clock abort; carry ADR-0005 restricted libraries and stripping.
- D21 (`tasks/DECISIONS-2026-09-30.md:51`) — `crpg-script` may take normal path dependencies on `crpg-core`, `crpg-data` and `crpg-sim`, and dev-only workspace `serde_json`; no third-party runtime, no Lua.
- DECISIONS-D83 (`tasks/DECISIONS-D83.md:27`) — events drive quests: conditions useful? checks on hooks, "enters state" hook, event for every authorable change.
- T052 facts reference (`tasks/T052-facts.md:38`) — T053 row in implementation plan.
- ADR-0005 / E010 (`docs/CRPG_ENGINE_SPEC.md:686`) — carried for future Lua work.

## crpg-script today

Public surface (from `crates/crpg-script/src/lib.rs`):
- `bindings` module (`crates/crpg-script/src/lib.rs:13`) — the only module, re-exported at root.
- Re-exports (`crates/crpg-script/src/lib.rs:15–18`): `ActionBinding`, `ActionBindings`, `ActionHandler`, `BindingError`, `HandlerError`, `InvocationContext`, `MAX_BINDING_PROPOSALS`.

Public items in `crates/crpg-script/src/bindings.rs`:
- `MAX_BINDING_PROPOSALS` (`crates/crpg-script/src/bindings.rs:40`) — `pub const usize = 32`, maximum combat proposals one handler invocation may return.
- `ActionHandler` (`crates/crpg-script/src/bindings.rs:48`) — `pub type` function pointer `for<'a> fn(&InvocationContext<'a>, &ActionCall) -> Result<Vec<CombatAction>, HandlerError>`.
- `InvocationContext<'a>` (`crates/crpg-script/src/bindings.rs:116`) — read-only view; fields `world: &'a World`, `actor: EntityId` (private).
  - `world(&self) -> &'a World` (`crates/crpg-script/src/bindings.rs:123`).
  - `actor(&self) -> EntityId` (`crates/crpg-script/src/bindings.rs:128`).
- `ActionBinding` (`crates/crpg-script/src/bindings.rs:137`) — `signature: ActionSignature`, `handler: ActionHandler`.
- `ActionBindings` (`crates/crpg-script/src/bindings.rs:157`) — immutable validated table; fields `declarations: ActionSignatureStore`, `handlers: BTreeMap<String, ActionHandler>` (private).
  - `new(declarations, identity, bindings) -> Result<Self, BindingError>` (`crates/crpg-script/src/bindings.rs:323`).
  - `declarations(&self) -> &ActionSignatureStore` (`crates/crpg-script/src/bindings.rs:383`).
  - `contains(&self, action_id) -> bool` (`crates/crpg-script/src/bindings.rs:388`).
  - `dispatch(&self, world, actor, identity, call) -> Result<Vec<Option<ActionOutcome>>, BindingError>` (`crates/crpg-script/src/bindings.rs:409`).
- `HandlerError` (`crates/crpg-script/src/bindings.rs:176`) — `Refused`, `UnsupportedWait`.
- `BindingError` (`crates/crpg-script/src/bindings.rs:203`) — `BundleMismatch`, `TooManyBindings`, `DuplicateBinding { action_id }`, `UnknownBinding { action_id }`, `MissingBinding { action_id }`, `SignatureMismatch { action_id }`, `Call(SignatureError)`, `Actor(CombatError)`, `Handler(HandlerError)`, `ProposalLimit`, `ForeignActor { index }`, `Apply { index, error }`.

Crate metadata (`crates/crpg-script/Cargo.toml:1–16`): normal deps `crpg-core`, `crpg-data`, `crpg-sim`; dev dep `serde_json`. No unsafe, no build script, no floats, no `HashMap`/`HashSet` (uses `BTreeMap` at `crates/crpg-script/src/bindings.rs:29`).

Crate docs: `crates/crpg-script/src/lib.rs:1–11` describes trusted action bindings today; no Lua runtime, graph interpreter, wait/yield, continuation, native loading or host integration.

AGENTS (`crates/crpg-script/AGENTS.md`): describes T029b synchronous trusted-binding slice only; public surface list at `crates/crpg-script/AGENTS.md:9–16`; invariants at `:18–44`; allowed dependencies at `:45–51`; known traps at `:64–76`.

Architecture (`docs/architecture/crpg-script.md`): scope at `:5–18` (three eventual jobs: Lua 5.4 sandbox, event IR interpreter, serializable `Wait` continuations; today only synchronous slice); where it sits at `:20–30`; module flow at `:32–57`; governing decisions at `:59–70`; what consumers inherit at `:71–80`.

Tests in crate:
- `tests/action_bindings.rs` (18 `#[test]` functions):
  - `exact_startup_succeeds_and_registration_order_changes_nothing` (`crates/crpg-script/tests/action_bindings.rs:644`)
  - `empty_declarations_with_empty_bindings_are_valid` (`:690`)
  - `identity_mismatch_is_checked_first` (`:725`)
  - `binding_count_is_bounded_before_duplicates` (`:763`)
  - `duplicate_unknown_missing_precedence_is_lexical_in_every_order` (`:785`)
  - `signature_mismatch_covers_order_name_type_and_requirement` (`:869`)
  - `every_call_validation_failure_precedes_the_handler` (`:953`)
  - `actor_errors_precede_the_handler_with_a_valid_control` (`:1110`)
  - `accepted_attack_failed_attack_and_end_turn_match_the_controller` (`:1192`)
  - `thirty_two_proposals_apply_thirty_three_are_refused_and_empty_succeeds` (`:1253`)
  - `a_rejected_second_proposal_rolls_back_the_whole_invocation` (`:1311`)
  - `actor_substitution_is_rejected_before_staging` (`:1393`)
  - `waiting_and_refusal_are_errors_never_success` (`:1409`)
  - `retry_after_rejection_equals_a_fresh_invocation` (`:1428`)
  - `worlds_loaded_from_the_same_bytes_dispatch_identically` (`:1478`)
  - `saving_the_world_between_invocations_resumes_identically` (`:1505`)
  - `forged_authored_ids_cannot_install_handlers` (`:1562`)
  - `errors_display_and_expose_sources_as_pinned` (`:1633`)
- `tests/audit_gaps.rs` (6 `#[test]` functions):
  - `proposal_limit_precedes_foreign_actor` (`crates/crpg-script/tests/audit_gaps.rs:545`)
  - `call_precedes_every_actor_error_kind` (`:579`)
  - `apply_rejection_handler_runs_once` (`:652`)
  - `retry_rejections_each_leave_world_unchanged` (`:684`)
  - `empty_proposals_handler_ran` (`:712`)
  - `binding_count_precedes_unknown` (`:727`)

## Event IR in crpg-data

Types in `crates/crpg-data/src/ir.rs`:
- `EventGraph` (`crates/crpg-data/src/ir.rs:13`) — standalone or aggregate-owned authored event graph; fields `id: Ulid`, `slug: String`, `name: String`, `note: Option<String>`, `entry: Trigger`, `start: Ulid`, `nodes: Vec<Node>`, `edges: Vec<Edge>`, `locals: Vec<VarDecl>`.
- `Trigger` (`crates/crpg-data/src/ir.rs:44`) — enum `AreaEnter`, `AreaExit`, `Interact`, `DialogueNode`, `QuestStateChange`, `Timer { ticks: u64 }`, `CombatStart`, `CombatEnd`, `Death`, `ItemAcquired`, `Custom { id: String }`.
- `Node` (`crates/crpg-data/src/ir.rs:78`) — `id: Ulid`, `body: NodeBody`.
- `NodeBody` (`crates/crpg-data/src/ir.rs:92`) — enum `Condition { expr: String }`, `Action { call: ActionCall }`, `Branch { expr: String, cases: Vec<DataValue> }`, `Sequence { nodes: Vec<Ulid> }`, `Wait { ticks: u64 }`, `CallScript { script_id: String, args: BTreeMap<String, DataValue> }`, `CallGraph { graph_id: Ulid, args: BTreeMap<String, DataValue> }`.
- `Port` (`crates/crpg-data/src/ir.rs:144`) — enum `Next`, `True`, `False`, `Case { index: u32 }`.
- `Edge` (`crates/crpg-data/src/ir.rs:161`) — `from: Ulid`, `port: Port`, `to: Ulid`.
- `ActionCall` (`crates/crpg-data/src/ir.rs:175`) — `action_id: String`, `args: BTreeMap<String, DataValue>`.
- `ActionSignature` (`crates/crpg-data/src/ir.rs:185`) — `action_id: String`, `parameters: Vec<ActionParameter>`.
- `ActionParameter` (`crates/crpg-data/src/ir.rs:195`) — `name: String`, `value_type: ValueType`, `required: bool`.

Action signatures and validation (`crates/crpg-data/src/action_signatures.rs`):
- `ActionSignatureStore` (module `action_signatures`, per `crates/crpg-data/AGENTS.md:13`) — `new`, `identity`, `len`, `is_empty`, `get`, `iter`, `validate_call`, `read_call`, `write_call`.
- `ActionBundleIdentity` (`crates/crpg-data/AGENTS.md:13`).
- `read_action_signatures` / `write_action_signatures` (`crates/crpg-data/AGENTS.md:13`).
- `SignatureError` (`crates/crpg-data/src/action_signatures.rs:158`) — `code: SignatureErrorCode`, `pointer: String`.
- `SignatureErrorCode` (`crates/crpg-data/src/action_signatures.rs:95`) — variants `Malformed`, `UnsupportedVersion`, `InvalidIdentifier`, `DuplicateAction`, `DuplicateParameter`, `RevisionMismatch`, `BundleMismatch`, `UnknownAction`, `MissingArgument`, `ExtraArgument`, `TypeMismatch { expected, actual }`, `LimitExceeded { kind, limit }`.
- `SignatureLimit` (`crates/crpg-data/src/action_signatures.rs:72`) — `ActionCount`, `ParameterCount`, `IdentifierBytes`, `ValueDepth`, `ValueNodes`, `ValueStringBytes`.
- `validate_call` (`crates/crpg-data/src/action_signatures.rs:605`) — validates identity and call; first failure order per AGENTS: identity, action id, argument names, argument count, value budgets, canonical size, unknown action, extra arguments, then parameters in declaration order.
- Constants (`crates/crpg-data/src/action_signatures.rs:35–49`): `MAX_ACTION_SIGNATURES = 1024`, `MAX_ACTION_PARAMETERS = 32`, `MAX_ACTION_ID_BYTES = 128`, `MAX_ACTION_CALL_BYTES = 65_536`, `MAX_ACTION_BUNDLE_BYTES = 33_554_432`, `MAX_ACTION_VALUE_DEPTH = 32`, `MAX_ACTION_VALUE_NODES = 4096`, `MAX_ACTION_VALUE_STRING_BYTES = 4096`, `ACTION_BUNDLE_VERSION`.

Where event graphs are stored in a campaign:
- Standalone documents: `Document::Graph(EventGraph)` with schema tag `crpg.graph/1` (`crates/crpg-data/src/document.rs:429–430`), path family `scripts/graphs/` (`crates/crpg-data/src/loader.rs:125`).
- Embedded per area: `TriggersDocument.graphs: Vec<EventGraph>` (`crates/crpg-data/src/document.rs:358–359`), path family `area_file(p, "triggers.json")` (`crates/crpg-data/src/loader.rs:128`).

## Events the sim raises

- `SimEvent` (`crates/crpg-sim/src/event.rs:23`) — the sim's only event vocabulary, three variants, all core-closed (`EntityId` only).
  - `Spawned { entity: EntityId }` (`crates/crpg-sim/src/event.rs:25`) — produced by `World::spawn` (`crates/crpg-sim/src/world.rs:1048`) and `World::spawn_continuation` (`crates/crpg-sim/src/world.rs:1323`), which calls `spawn`.
  - `Despawned { entity: EntityId }` (`crates/crpg-sim/src/event.rs:29`) — produced by `World::despawn_tracked` (`crates/crpg-sim/src/world.rs:1093`).
  - `Died { entity: EntityId }` (`crates/crpg-sim/src/event.rs:42`) — produced once on the positive-health-to-zero transition in `perform_action` (`crates/crpg-sim/src/combat.rs:4192`).
- No `SimEvent` variants for area enter/exit, interaction, combat start/end, item acquired, dialogue or quest change — none found (`crates/crpg-sim/src/event.rs:23-46`).
- `MovementFact` (`crates/crpg-sim/src/movement.rs:155`) — `Arrived { entity, tag }` / `Cancelled { entity, tag, reason: Dead }`; returned by `tick_with_movement` (`crates/crpg-sim/src/tick.rs:32`) and `movement_system` (`crates/crpg-sim/src/movement.rs:981`); not a history event.
- `TickEvent` (`crates/crpg-sim/src/combat.rs:1406`) — crate-private `Resolved(ActionOutcome)` / `OrderEnded { actor }`, collected into `TickFacts` (`crates/crpg-sim/src/combat.rs:1417`).
- `TransitionFacts` (`crates/crpg-sim/src/combat.rs:1396`) — crate-private turn/terminal/mode/round observations.
- Observation today:
  - `World::events()` (`crates/crpg-sim/src/world.rs:1216`) returns `&EventQueue<SimEvent>`; `events_mut()` (`crates/crpg-sim/src/world.rs:1221`) returns `&mut`.
  - `EventQueue<P>` (`crates/crpg-core/src/event.rs:54`) — FIFO with `(tick, seq)` ordering; `push` (`:115`), `drain` (`:125`) yields ascending and clears.
  - History wrapper drains and translates via `translate_legacy` (`crates/crpg-sim/src/history.rs:1258`) into `HistoryEvent::{Spawned, Despawned, Died}`.
  - crpg-net driver clones `world.events()` and drains the clone with per-peer cursors (`crates/crpg-net/tests/support/driver.rs:728`).
- Tick order (stage list) with `path:line`:
  - `tick` (`crates/crpg-sim/src/tick.rs:23`) → `tick_with_movement` (`:32`) → `tick_tracked` (`:41`) → `world.advance_tick()` (`:42`) → `run_systems` (`:44`).
  - `run_systems` (`crates/crpg-sim/src/tick.rs:64`):
    - stage 2 encounter clock: `encounter_clock_system` (`:66`) → `combat::clock_stage` (`:80`).
    - stage 2 script waits: `crate::continuation::wait_system` (`:68`, `crates/crpg-sim/src/continuation.rs:99`).
    - stage 3 timeline: `timeline_system` (`:70`, `:91`) → `combat::execution_stage`.
    - stage 4 movement: `movement_system` (`crates/crpg-sim/src/tick.rs:72`, `crates/crpg-sim/src/movement.rs:981`).
  - Stage 6 (event graphs and script continuations, spec §10) is not present in `run_systems` — none found.

## Continuations and saves

- `ScriptContinuation` (`crates/crpg-sim/src/continuation.rs:24`) — `graph: Ulid`, `node: Ulid`, `remaining: u64`; `#[serde(deny_unknown_fields)]`.
- `OpenDialogue` (`crates/crpg-sim/src/continuation.rs:36`) — `dialogue: Ulid`, `node: Ulid`.
- `QuestProgress` (`crates/crpg-sim/src/continuation.rs:46`) — `quest: Ulid`, `state: Ulid`.
- `ContinuationError` (`crates/crpg-sim/src/continuation.rs:57`) — `NotContinuation`, `NotLive`, `DialogueOpen`, `NoDialogue`.
- `wait_system` (`crates/crpg-sim/src/continuation.rs:99`) — stage-2 countdown, saturating subtract 1 on every positive `remaining`.
- World fields (`crates/crpg-sim/src/world.rs:119-125`) — `continuations: ComponentStore<ScriptContinuation>`, `dialogues: ComponentStore<OpenDialogue>`, `quests: Vec<QuestProgress>`; `WorldRepr` mirrors them (`crates/crpg-sim/src/world.rs:160-164`); defaults at construction (`crates/crpg-sim/src/world.rs:999-1000`).
- World operations: `spawn_continuation` (`crates/crpg-sim/src/world.rs:1323`), `set_continuation` (`:1330`), `open_dialogue` (`:1344`), `set_dialogue_node` (`:1365`), `close_dialogue` (`:1380`), `set_quest_state` (`:1393`), `remove_quest` (`:1407`), `due_continuations` (`:1310`).
- History wrappers (`crates/crpg-sim/src/history.rs:649-735`) — `spawn_continuation` journals one `Spawned`; the other six commit zero events; refusals surface as `HistoryError::Script` (`crates/crpg-sim/src/history.rs:312`).
- `AreaError::ScriptState { entity }` (`crates/crpg-sim/src/area.rs:72`) — transfer refusal for a holder, checked in preflight (`crates/crpg-sim/src/area.rs:156`).
- T033 is documentation-only (`tasks/T033.md:1`); no continuation state existed in `crpg-sim` before T052.
- T052 save state type: the `World` itself, serialized with absence-skip on the three fields (`crates/crpg-sim/src/world.rs:119-125`); no separate save-state type in `crpg-sim`. `state_hash` (`crates/crpg-sim/src/hash.rs:37`) covers all World bytes with no exclusions; `history_hash` (`crates/crpg-sim/src/history.rs:1243`) covers the wrapper. Host save uses `HOST_SAVE_VERSION` (`crates/crpg-server/src/save.rs:43`) = 1.

## Quest, dialogue and variable state at run time

- Quest state lives in `World::quests` (`crates/crpg-sim/src/world.rs:125`) as `Vec<QuestProgress>` (`crates/crpg-sim/src/continuation.rs:46`), ascending by quest; read via `World::quests` (`crates/crpg-sim/src/world.rs:1296`) / `World::quest_state` (`:1301`); written via `World::set_quest_state` (`:1393`) / `World::remove_quest` (`:1407`).
- Dialogue state lives in `World::dialogues` (`crates/crpg-sim/src/world.rs:122`) as `ComponentStore<OpenDialogue>` (`crates/crpg-sim/src/continuation.rs:36`); read via `World::dialogues` (`crates/crpg-sim/src/world.rs:1291`); written via `World::open_dialogue` (`:1344`), `World::set_dialogue_node` (`:1365`), `World::close_dialogue` (`:1380`).
- History wrappers for both: `HistoryWorld::set_quest_state` / `remove_quest` / `open_dialogue` / `set_dialogue_node` / `close_dialogue` (`crates/crpg-sim/src/history.rs:719-735`, `:680-715`).
- Campaign variables (`variables/campaign_state.json`) are authored declarations only: `Document::Variables(VariablesDocument)` (`crates/crpg-data/src/document.rs:457`), `VariablesDocument` (`crates/crpg-data/src/document.rs:384`), path family `variables/campaign_state.json` (`crates/crpg-data/src/loader.rs:129`); data `World.variables: Vec<VarDecl>` (`crates/crpg-data/src/document.rs:75`).
- No runtime store for campaign variables in `crpg-sim` or `crpg-server` — none found (grep `variables` in `crates/crpg-sim/src/` and `crates/crpg-server/src/` returned no matches).

## Budgets and bindings

- D17 budgets (1024 node dispatches, 100,000 execution units per resumed slice, nested depth ≤ 32, 2 MiB Lua memory) are requirements only; no implementation constants or counters found in `crpg-script` — none found.
- `MAX_BINDING_PROPOSALS` (`crates/crpg-script/src/bindings.rs:40`) = 32.
- `ActionBindings` (`crates/crpg-script/src/bindings.rs:157`) — immutable validated table; `new` (`:323`), `declarations` (`:383`), `contains` (`:388`), `dispatch` (`:409`).
- `ActionHandler` (`crates/crpg-script/src/bindings.rs:48`), `InvocationContext` (`:116`) with `world()` (`:123`) and `actor()` (`:128`).
- `HandlerError` (`crates/crpg-script/src/bindings.rs:176`) — `Refused`, `UnsupportedWait`.
- `BindingError` (`crates/crpg-script/src/bindings.rs:203`) — 12 variants.
- `ActionSignatureStore` constants (`crates/crpg-data/src/action_signatures.rs:35-49`) — `MAX_ACTION_SIGNATURES = 1024`, `MAX_ACTION_PARAMETERS = 32`, etc.
- `validate_call` (`crates/crpg-data/src/action_signatures.rs:605`).
- Instruction or step counter: none found (no counter type in `crates/crpg-script/src/`).

## Rules that bind it

- `crpg-script` ALLOWED row (`tools/lint/deps.py:52`): normal deps `{crpg-core, crpg-data, crpg-rules, crpg-sim}`, excluded set empty.
- No crate declares a dependency on `crpg-script` — none found (`grep crates/*/Cargo.toml` returned only `crates/crpg-script/Cargo.toml`).
- Determinism lint: `crates/crpg-script` is not in `CRATES` (`tools/lint/determinism.py:67`) and not in `NO_FLOAT_CRATES` (`:69`); not scanned by this lint.
- §1.4 S-set (`docs/IMPLEMENTATION_PLAN.md:93`): `World` struct or tick order in `crpg-sim` is serialized. T053 row (`docs/IMPLEMENTATION_PLAN.md:290`) is not marked S; it depends on T052 (`docs/IMPLEMENTATION_PLAN.md:289`), which is S and touches `World`. Spec §10 stage 6 (`docs/CRPG_ENGINE_SPEC.md:952`) names event graphs/continuations; `run_systems` (`crates/crpg-sim/src/tick.rs:64`) has no stage 6 today.
- T054 row (`docs/IMPLEMENTATION_PLAN.md:291`) — dialogue engine and quest state machine over existing `crpg-data` dialogue/quest documents, depends on T053.
- T055 row (`docs/IMPLEMENTATION_PLAN.md:352`) — `mlua` sandbox, depends on D27e and T053.
- T073 row (`docs/IMPLEMENTATION_PLAN.md:353`) — graph compiler: graph documents to IR, depends on T053.
- D27f (`docs/IMPLEMENTATION_PLAN.md:150`) — IR quest hook instead of Lua confirmed.

## Agent log

- 2026-12-01 (UTC) · opencode-go/beam-free + T053 facts · Filled the remaining fact-sheet sections (sim events, continuations/saves, quest/dialogue/variable state, budgets/bindings, binding rules) with path:line citations for the later T053 contract.