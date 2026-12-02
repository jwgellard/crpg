# T168-facts — running event pages in the server host

Fact sheet for T168 (`crpg-server` runs `crpg-script`'s event-page interpreter
in its tick loop). Facts only: every entry cites `path:line` that exists today.

## Requirements

- `Task` (`tasks/T053.md:29`) — "Make an authored event page run"; T053b's interpreter runs the pages matching events the host hands it (`tasks/T053.md:41`).
- `T053b interpreter` (`tasks/T053.md:41`) — adds the interpreter, runs matching pages inside D17's slice budgets, commits each slice atomically, suspends at `wait` into T052's `ScriptContinuation` and resumes it when due.
- `Server task` (`tasks/T053.md:47`) — "running it in the server's tick loop is a later host task (Reading 15)".
- `Parts, S-set` (`tasks/T053.md:52`) — T053a is S-set (schema bytes); T053b is not ("no: no `World`, tick-order or schema change", `tasks/T053.md:53`).
- `Reading 7` (`tasks/T053.md:139`) — events arrive as an explicit list; the sim's `EventQueue` is the host's, the host drains once and passes `&[ScriptEvent]`; `ScriptEvent::from_sim` is the one bridge (claim about the as-built code, checked in section 2).
- `Reading 8` (`tasks/T053.md:146`) — each committed quest change raises `QuestEntered` handled before `advance` returns; only continuations, which the `World` saves, cross a tick.
- `Reading 11` (`tasks/T053.md:167`) — aggregate cap 256 slices per `advance`; events run first, resumes after; at the cap the remaining firings are skipped and counted (`AdvanceReport::skipped_firings`).
- `Reading 12` (`tasks/T053.md:176`) — a page is atomic since its last `wait`; "legacy `World` only"; "the journaled path is Reading 15's follow-on task" (`tasks/T053.md:181`).
- `Reading 15` (`tasks/T053.md:205`) — "Pages run in Play through a new server task right after T053"; builds the `Interpreter` when a campaign loads (`:208`), passes it each tick's events and records what it changed in the history (undo, replay, saves) (`:209`).
- `Reading 15, the edge` (`tasks/T053.md:211`) — needs the new edge `crpg-server → crpg-script` (one line in `crates/crpg-server/Cargo.toml`), approved by the user 2026-12-01 (`:212`); `tools/lint/deps.py:69` already permits it, so no lint change (`:213`); the journaled `HistoryWorld` path is that task's (`:216`).
- `Reading 16` (`tasks/T053.md:217`) — past 256 page runs in one tick, skip and report in `AdvanceReport::skipped_firings`, no save format changes.
- `Out of scope` (`tasks/T053.md:1114`) — "Server wiring, `HistoryWorld`, Play from here (R9)" belong to the follow-on server task of Reading 15 with the approved edge.
- `Manager edits` (`tasks/T053.md:1140`) — a new `crpg-server` task straight after T053 (before T068) that builds the `Interpreter` on campaign load, feeds it each tick's events, records its changes in the history, adding the approved edge.
- `T168 plan row` (`docs/IMPLEMENTATION_PLAN.md:292`) — "C → I | crpg-server | T053b | Host task (Reading 15 ...): builds the `Interpreter` on campaign load, feeds it each tick's events, records its changes in the history; adds the approved edge `crpg-server → crpg-script`; before T068".
- `T168 backlog row` (`tasks/BACKLOG.md:138`) — "open, no contract yet"; same scope, "after T053b, before T068; T068 then starts from a game where pages already run".
- `E1` (`docs/adr/0038-authoring-ux.md:380`) — a page is one trigger with its subject, zero or more conditions and an ordered list of actions, written as one `EventGraph`.
- `E2` (`docs/adr/0038-authoring-ux.md:387`) — requirements on T053's IR and interpreter: a page runs (a), a trigger names its subject (b), conditions/actions are calls against declared signatures (c), authored order (d), no polling (e), a bad call is a diagnostic (f).
- `E4` (`docs/adr/0038-authoring-ux.md:405`) — the MVP quest completes by a page "When <enemy> dies → set quest to Completed", not a hardcoded hook.
- `E5` (`docs/adr/0038-authoring-ux.md:409`) — the visual graph editor stays M8; a page is a valid graph.
- `R9 Play from here` (`docs/adr/0038-authoring-ux.md:803`) — ▶ Play's second form: an editor-only test setup applied by the host through "a debug-only host request on the same authoritative path the game uses" (`:807`), never a client-side write; a dedicated server refuses unless enabled (`:810`); T068 owns this or splits it out (`:812`).
- `ADR-0008 decision 2` (`docs/adr/0008-event-ownership.md:36`) — the concrete `SimEvent` enum and the live queue live in `crpg-sim` as `World.events: EventQueue<SimEvent>`.
- `ADR-0008 decision 1` (`docs/adr/0008-event-ownership.md:28`) — core holds only a generic `(Tick, seq)` ascending-drain event substrate.
- `D17` (`tasks/POST-T018-DECISIONS.md:371`) — the interpreter budgets: 1024 node dispatches and 100,000 execution units per resumed trigger slice, depth 32 (`:383`), abort at the first exceeded limit (`:388`), await commits a slice and serializes a continuation (`:389`), and the interpreter task separately schedules and caps aggregate triggers per server tick (`:391`).
- `D21` (`tasks/DECISIONS-2026-09-30.md:51`) — `crpg-script` may take normal path dependencies on `crpg-core`, `crpg-data` and `crpg-sim`, and dev-only workspace `serde_json`; no third-party runtime, no Lua.

## The interpreter's public surface

- `MAX_NODE_DISPATCHES` (`crates/crpg-script/src/interpreter.rs:29`) — `pub const u32 = 1024`, the per-slice node-dispatch bound (D17).
- `MAX_EXECUTION_UNITS` (`crates/crpg-script/src/interpreter.rs:31`) — `pub const u32 = 100_000`, the per-slice execution-unit bound (D17).
- `MAX_SLICES_PER_ADVANCE` (`crates/crpg-script/src/interpreter.rs:33`) — `pub const u32 = 256`, the per-`advance` slice cap (Reading 11).
- `MAX_PAGE_EFFECTS` (`crates/crpg-script/src/pages.rs:28`) — `pub const usize = 32`, the most effects one action handler may return.
- `Limits` (`crates/crpg-script/src/interpreter.rs:40`) — `pub struct` with three private `u32` budgets; `Limits::DEFAULT` (`:48`) is the three constants, `Limits::lowered(dispatches, units, slices) -> Option<Limits>` (`:56`) returns `None` for `0` or any value above the default, and `dispatches()`/`units()`/`slices()` (`:74`, `:79`, `:84`) are the accessors.
- `PlacementFacts` (`crates/crpg-script/src/interpreter.rs:92`) — `pub struct { placement: Ulid, prefab: Ulid, tags: Vec<String> }`, "the host builds them from the campaign".
- `SubjectIndex` (`crates/crpg-script/src/interpreter.rs:104`) — `pub struct` with a private `BTreeMap`; `SubjectIndex::new(Vec<PlacementFacts>) -> Result<Self, DuplicatePlacement>` (`:127`) sorts by placement, refuses a repeat, and sorts/distincts tags.
- `DuplicatePlacement` (`crates/crpg-script/src/interpreter.rs:110`) — `pub struct { placement: Ulid }`; `Display` renders `DuplicatePlacement at script/subjects` (`:118`).
- `ScriptEvent` (`crates/crpg-script/src/interpreter.rs:169`) — `pub enum` with `Died { entity: EntityId, placement: Ulid }` (`:171`) and `QuestEntered { quest: Ulid, state: Ulid }` (`:178`).
- `ScriptEvent::from_sim` (`crates/crpg-script/src/interpreter.rs:190`) — `pub fn(&SimEvent, &World) -> Option<ScriptEvent>`: `Died` maps to `ScriptEvent::Died` with the placement read from `world.combatants()` then `world.creatures()` (`:193`–`:202`), and a death with no placement, `Spawned` and `Despawned` map to `None` (`:208`).
- `Interpreter` (`crates/crpg-script/src/interpreter.rs:285`) — `pub struct` with private `pages`, `quests`, `subjects`, `vocabulary`; constructed only by `new`, no mutator (`:284`); its `Debug` shows page and quest ids only (`:292`).
- `Interpreter::new` (`crates/crpg-script/src/interpreter.rs:675`) — `pub fn(pages: Vec<EventGraph>, quests: &[Quest], subjects: SubjectIndex, vocabulary: PageVocabulary) -> Result<Interpreter, Vec<PageProblem>>`; compiles and freezes the pages, returning every problem ascending by object then pointer.
- `Interpreter::advance` (`crates/crpg-script/src/interpreter.rs:765`) — `pub fn(&self, world: &mut World, events: &[ScriptEvent], limits: Limits) -> AdvanceReport`; drains the event FIFO and then the due holders up to `limits.slices()`.
- `Interpreter::tick` — none found; the only entry point is `advance`.
- `AdvanceReport` (`crates/crpg-script/src/interpreter.rs:396`) — `pub struct { slices: Vec<SliceReport>, raised: Vec<ScriptEvent>, skipped_firings: usize, deferred_resumes: usize }`.
- `SliceReport` (`crates/crpg-script/src/interpreter.rs:409`) — `pub struct { graph: Ulid, cause: SliceCause, outcome: SliceOutcome, dispatches: u32, units: u32 }`.
- `SliceCause` (`crates/crpg-script/src/interpreter.rs:424`) — `pub enum { Event { index: usize }, Resume { holder: EntityId } }`.
- `SliceOutcome` (`crates/crpg-script/src/interpreter.rs:439`) — `pub enum { Completed, Suspended { holder: EntityId, remaining: u64 }, Faulted(Fault) }`.
- `Fault` (`crates/crpg-script/src/interpreter.rs:455`) — `pub enum { Budget { node, limit }, Handler { node, error: HandlerError }, EffectLimit { node }, QuestMoveRefused { node, quest, from, to }, StaleContinuation { holder } }`; `Display` renders `<VariantName> at script/page` (`:513`).
- `BudgetLimit` (`crates/crpg-script/src/interpreter.rs:495`) — `pub enum { NodeDispatches, ExecutionUnits }`.
- `PageProblem` (`crates/crpg-script/src/interpreter.rs:307`) — `pub struct { object: Ulid, pointer: String, code: ProblemCode }`; `Display` renders `<code> at <pointer>`, root as `/` (`:374`).
- `ProblemCode` (`crates/crpg-script/src/interpreter.rs:318`) — `pub enum` with fifteen variants (`DuplicateGraph` … `DuplicatePort`), including `Call(SignatureError)` (`:340`) and `QuestMoveNeverAllowed` (`:342`).
- `PageContext` (`crates/crpg-script/src/pages.rs:45`) — `pub struct` holding one private `&World`; `world()` (`:51`) is the read-only accessor and `PageContext::new` is `pub(crate)` (`:58`), so the interpreter is the only constructor.
- `PageEffect` (`crates/crpg-script/src/pages.rs:32`) — `pub enum { SetQuestState { quest: Ulid, state: Ulid } }`, the one effect a handler may propose.
- `EffectHandler` (`crates/crpg-script/src/pages.rs:65`) — `pub type = for<'a> fn(&PageContext<'a>, &ActionCall) -> Result<Vec<PageEffect>, HandlerError>`; `CheckHandler` (`:70`) is the same shape returning `Result<bool, HandlerError>`.
- `EffectBinding`/`CheckBinding` (`crates/crpg-script/src/pages.rs:73`, `:90`) — `pub struct { signature: ActionSignature, handler: … }`.
- `PageVocabulary` (`crates/crpg-script/src/pages.rs:111`) — immutable `pub struct`; `builtin()` (`:190`) installs `quest.set`/`quest.is` only, `new(actions, checks)` (`:203`) validates and freezes the built-ins followed by extras, `actions()`/`checks()` (`:237`, `:242`) read the stores.
- `VocabularyError` (`crates/crpg-script/src/pages.rs:136`) — `pub enum { Actions(SignatureError), Checks(SignatureError) }`.
- `Re-exports` (`crates/crpg-script/src/lib.rs:24`) — the root re-exports the interpreter types (`:24`–`:28`) and the pages types (`:29`–`:31`); the crate doc says both slices run "over the legacy `World`" (`crates/crpg-script/src/lib.rs:5`).

What it reads from `World`:
- `World::due_continuations` (`crates/crpg-script/src/interpreter.rs:785`; `crates/crpg-sim/src/world.rs:1310`) — the holders due at the start of the call.
- `World::continuations` (`crates/crpg-script/src/interpreter.rs:900`; `crates/crpg-sim/src/world.rs:1279`) — the holder record's `graph`/`node`.
- `World::quest_state` (`crates/crpg-script/src/interpreter.rs:1143`; `crates/crpg-sim/src/world.rs:1301`) — the `from` of a `quest.set` and the answer of `quest.is` (`crates/crpg-script/src/pages.rs:185`).
- `World::combatants`/`World::creatures` (`crates/crpg-script/src/interpreter.rs:194`, `:199`) — only in `from_sim`, to find a dead entity's placement.
- Staged reads — every check/action handler sees `PageContext::world()` on a clone of the live world (`crates/crpg-script/src/interpreter.rs:870`, `:1014`, `:1040`).

What it writes to `World` (only through a staged clone that replaces the live world on success):
- `World::set_quest_state` (`crates/crpg-script/src/interpreter.rs:1171`; `crates/crpg-sim/src/world.rs:1393`).
- `World::spawn_continuation` (`crates/crpg-script/src/interpreter.rs:1112`; `crates/crpg-sim/src/world.rs:1323`) and `World::set_continuation` (`crates/crpg-script/src/interpreter.rs:1101`; `crates/crpg-sim/src/world.rs:1331`).
- `World::despawn` (`crates/crpg-script/src/interpreter.rs:901`, `:916`, `:929`, `:938`, `:959`) — stale or finished holders.
- `*world = staged` (`crates/crpg-script/src/interpreter.rs:875`, `:879`, `:930`, `:939`, `:946`) — the commit of a slice's staged clone.

Which `SimEvent`s it consumes:
- `SimEvent::Died` only, and only when the entity still has a placement (`crates/crpg-script/src/interpreter.rs:192`–`:206`); `SimEvent::Spawned`/`SimEvent::Despawned` map to `None` (`:208`). Nothing here reads `World::events()`.

Continuation types:
- `ScriptContinuation` (`crates/crpg-sim/src/continuation.rs:24`) — `pub struct { graph: Ulid, node: Ulid, remaining: u64 }`; `0` is due (`:29`).
- `wait_system` (`crates/crpg-sim/src/continuation.rs:99`) — the one writer of `remaining`, decremented by one each tick in `run_systems` stage 2 (`crates/crpg-sim/src/tick.rs:68`); records at `0` stay `0` (`crates/crpg-sim/src/continuation.rs:97`).
- `World::due_continuations` (`crates/crpg-sim/src/world.rs:1310`) — holders with `remaining == 0`, ascending `EntityId`.

## The host today

Where a campaign is loaded and the `World` built:
- `Host::new` (`crates/crpg-server/src/host.rs:1019`) — an empty authority; it wraps `HistoryWorld::new(seed)` (`:1020`).
- `Host::from_history` (`crates/crpg-server/src/host.rs:1026`) — the embedding-choreographed authority; it refuses a non-empty sim journal as `PendingHistory` (`:1031`).
- `Host::assemble` (`crates/crpg-server/src/host.rs:1037`) — the single constructor body; every field's start value is here.
- `Host::restore` (`crates/crpg-server/src/host.rs:1072`) — rebuilds a host from validated checkpoint parts and starts it `Restore`-paused (`:1081`).
- `load_host_file` (`crates/crpg-server/src/main.rs:731`) — the binary's one load path: the host comes from the save file behind a campaign identity (`:727`), then `unpause(START_MS)` (`:743`).
- Campaign assets, `start_encounter` and any `crpg-data` load — none found in `crates/crpg-server/src`; the only `start_encounter` mention is a comment (`crates/crpg-server/src/host.rs:497`).

The tick loop, in order:
- `HostLoop::run_cycle` (`crates/crpg-server/src/run.rs:186`) — the one cycle order: `intake` (`:187`), `drive_ai` (`:188`), `advance` (`:189`), `deliver` (`:190`), `retire_captures` (`:191`), stopping at the first failure.
- `Host::advance` (`crates/crpg-server/src/host.rs:5441`) — `Closed` (`:5442`), `check_time` (`:5445`), record `now_ms` (`:5446`), `decide_move_window` (`:5449`), `approach_step` (`:5452`), `expire_timer` when running (`:5454`), a paused early return (`:5458`), `tick()` (`:5465`), then `engagement_due` → `request_mode_op` or the `engaged` latch (`:5469`–`:5473`).
- `Host::tick` (`crates/crpg-server/src/host.rs:4896`) — `Closed` (`:4897`), `reserve_host_record` when the encounter is real time (`:4901`), `history.tick()` (`:4905`), `complete_host_op(HostOp::Tick, before)` (`:4909`), then `project_tick_samples` (`:4910`).
- `HistoryWorld::tick` (`crates/crpg-sim/src/history.rs:819`) — delegates to `tick_with_movement` (`:820`), which stages a clone (`:828`), runs `tick_tracked` (`:829`), drains the legacy queue (`:830`) and `commit`s (`:866`).
- `run_systems` (`crates/crpg-sim/src/tick.rs:64`) — the four stages in order: encounter clock (`:66`), `wait_system` (`:68`), timeline (`:70`), movement (`:72`).
- `Host::complete_host_op` (`crates/crpg-server/src/host.rs:5266`) — `after_commit(before, after)` (`:5270`), a zero-event publish and return (`:5274`), `read_host_record` (`:5277`), `finish_host_op` (`:5278`).
- `Host::after_commit` (`crates/crpg-server/src/host.rs:5631`) — `auto_pause` (`:5632`) then `observe_timer` (`:5633`), infallible.
- `Host::finish_host_op` (`crates/crpg-server/src/host.rs:5331`) — `publish_v3_with` (`:5339`), append `CaptureEntry::Host` (`:5348`), then `history.acknowledge(after)` (`:5352`).

Where `SimEvent`s are produced, drained or forwarded each tick:
- Produced by the sim: `World`'s private queue field `events: EventQueue<SimEvent>` (`crates/crpg-sim/src/world.rs:75`), read by `World::events` (`:1216`) and drained by `World::events_mut` (`:1221`); ADR-0008 decision 2 puts it there (`docs/adr/0008-event-ownership.md:36`).
- Drained inside each `HistoryWorld` operation on its staged clone (`crates/crpg-sim/src/history.rs:830` for `tick_with_movement`; `:572` for `perform_move`), then translated one-for-one by `translate_legacy` (`crates/crpg-sim/src/history.rs:1258`).
- Forwarded to the host as journal envelopes only: `Host::read_events` (`crates/crpg-server/src/host.rs:5282`) pages them with `history.read_after` (`:5292`), and `capture_accepted` reads a command's range the same way (`crates/crpg-server/src/host.rs:2832`).
- The host never touches `World.events` — `events_mut` — none found in `crates/crpg-server/src`.

Where AI (`drive_ai`) is hooked in:
- `HostLoop::run_cycle` calls `hosting.drive_ai(now_ms)` as cycle stage 2, between intake and advance (`crates/crpg-server/src/run.rs:188`).
- `LocalHost::drive_ai` (`crates/crpg-server/src/run.rs:659`) — calls the stored `AiHook`, or nothing (`:661`).
- `Host::drive_ai` (`crates/crpg-server/src/host/ai.rs:85`) — `Closed` first (`:92`); turn-based one head step, real-time the due candidates (`:173`–`:176`).
- `QuicHosting::drive_ai` (`crates/crpg-server/src/run.rs:935`) — the QUIC hosting's AI stage.
- The binary installs the hook (`crates/crpg-server/src/main.rs:779`) calling `quic.drive_ai(&sides, &controlled, MVP_AI_BUDGET)` (`:780`).

Where host records / history entries are written:
- A host operation: `finish_host_op` builds one `HostRecord` and pushes `CaptureEntry::Host` (`crates/crpg-server/src/host.rs:5340`–`:5349`), then acknowledges (`:5350`).
- A peer command: `commit_accepted` (`crates/crpg-server/src/host.rs:2788`) → `capture_accepted` (`:2814`) → `CaptureEntry::Command` (`:2962`), then acknowledge (`:2801`–`:2804`).
- The journal itself is sim-side: `HistoryWorld::commit` is its only writer (`crates/crpg-sim/AGENTS.md` invariant 14; `crates/crpg-sim/src/history.rs:589` reads `version`).

## History, replay and saves

`HistoryWorld` and the journaled path:
- `HistoryWorld` (`crates/crpg-sim/src/history.rs:454`) — `pub struct { version, world, acknowledged, next_seq, pending }`: a privately owned `World` (`:458`), the ack watermark (`:460`), the next sequence (`:462`) and the retained suffix `(acknowledged, next_seq)` (`:464`).
- `HistoryWorld::new` (`crates/crpg-sim/src/history.rs:470`) — tick 0, journal empty, `acknowledged = 0`, `next_seq = 1`.
- `HistoryWorld::commit` (`crates/crpg-sim/src/history.rs:1160`) — the journal's only writer; it assigns `seq` (`:1192`–`:1198`), enforces `MAX_HISTORY_EVENTS`/`MAX_HISTORY_BYTES` and upgrades the wrapper version only for a v2 or v3 event (`:1211`).
- `HISTORY_VERSION` (`crates/crpg-sim/src/history.rs:72`) — `3`; versions 1 and 2 are still read.
- `read_after` (`crates/crpg-sim/src/history.rs:1095`), `acknowledge` (`:1135`), `last_sequence` (`:1069`), `pending_len` (`:1075`) — the page read, the monotonic ack, and the two counters the host uses.
- The host's journaled path is exactly this wrapper: `Host` owns one `HistoryWorld` (`crates/crpg-server/src/host.rs:974`) and every mutation goes through a typed `HistoryWorld` call (`:4904`, `:4944`, `:4970`, `:2832`).

What a history record holds:
- `HistoryEnvelope` (`crates/crpg-sim/src/history.rs:200`) — `{ tick: Tick, seq: u64, payload: HistoryEvent }`; serialization order tick, seq, payload (`:194`).
- `HistoryEvent` (`crates/crpg-sim/src/history.rs:90`) — thirteen variants: `Spawned`, `Despawned`, `Died`, `ActionResolved`, `TurnStarted`, `EncounterEnded`, `RoundStarted`, `ModeChanged`, `OrderEnded`, `Joined`, `Left`, `Moved` (`:92`–`:172`).
- `CapturedRecord` (`crates/crpg-server/src/capture.rs:137`) — a peer command's evidence: capture seq, epoch, lane, seq, `(history_start, history_end]`, outcome, `processed_tick`, `events: Vec<HistoryEnvelope>` (`:157`), `views`.
- `HostRecord` (`crates/crpg-server/src/capture.rs:178`) — a host operation's evidence: `capture_seq`, `op: HostOp`, the range, `processed_tick`, `events` (`:191`); `HostOp` is `Tick`/`Action`/`TurnTimer` (`:166`).

How replay re-applies a tick:
- A function that re-applies journaled envelopes to a `World` — none found in `crates/crpg-sim`, `crates/crpg-server` or `crates/crpg-cli`.
- `play_replay` (`crates/crpg-testkit/src/replay.rs:371`) — the one replay: build `World::new(seed)` (`:373`), per tick apply that tick's inputs (`:384`), `tick(&mut world)` (`:393`), record `state_hash` (`:394`).
- `play_and_verify` (`crates/crpg-testkit/src/replay.rs:442`) — the same playback compared against a per-tick hash golden; `crpgc replay` is its CLI consumer (`crates/crpg-cli/src/main.rs:35`).
- The host's own replay is a trace replay: a `QuicPumpReport` records every host call (`docs/architecture/crpg-server.md:134`), and the tests re-issue them on a fresh in-memory host (`crates/crpg-server/tests/host_quic.rs:701`).
- A restored host does not replay events: `load_checkpoint` (`crates/crpg-server/src/checkpoint.rs:176`) rebuilds the authority from the serialized `HistoryWorld`.

What a save contains:
- T039's save is a `crpg-persist` envelope of kind `HOSTCKPT` whose payload is a fixed header followed by the checkpoint verbatim (`crates/crpg-server/src/save.rs:3`–`:15`); `HOST_SAVE_VERSION` is `1` (`:43`), the header is at most 150 bytes (`:51`), and `encode_host_save` writes it (`:165`).
- T022's checkpoint (T038's payload): `CheckpointOut` version 1 (`crates/crpg-server/src/checkpoint.rs:107`) and `CheckpointOutHostRecords` version 2 (`:119`), each holding `incarnation`, `protocol`, `server_tick`, the whole `history` (`:112`, `:124`), the retained `captured` records and `capture_acknowledged`; `CHECKPOINT_VERSION` is `1` (`:54`) and the host-records version `2` (`:56`).
- T052's script state rides inside `history` because it is `World` state: `WorldRepr.continuations` (`crates/crpg-sim/src/world.rs:160`), `.dialogues` (`:162`) and `.quests` (`:164`), each defaulted when absent.
- `ScriptContinuation` (`crates/crpg-sim/src/continuation.rs:24`) — `{ graph, node, remaining }`, persisted with the world; `crates/crpg-server/tests/host_script_state.rs:175` pins that a save/load mid-wait keeps it byte-for-byte and that a save at step 599 ends at the same hash (`:250`–`:259`).

How it is hashed:
- `state_hash` (`crates/crpg-sim/src/hash.rs:37`) — BLAKE3 over the canonical JSON of the whole `World` (`:46`–`:48`), so continuations, dialogues and quests are included; non-finite floats panic first (`:40`).
- `history_hash` (`crates/crpg-sim/src/history.rs:1243`) — BLAKE3 over the canonical wrapper (world, version, acknowledged, next_seq, pending) with no exclusions (`:1236`).
- `Host::authority_hash` (`crates/crpg-server/src/host.rs:1124`) — is `history_hash` of the owned wrapper (`:1125`).

S-set per `docs/IMPLEMENTATION_PLAN.md` §1.4:
- The `World` struct or tick order in `crpg-sim` (`docs/IMPLEMENTATION_PLAN.md:93`) — `HistoryWorld` wraps `World` (`crates/crpg-sim/src/history.rs:458`), and `run_systems` is the tick order (`crates/crpg-sim/src/tick.rs:64`).
- Schema versions and migrations in `crpg-data` (`docs/IMPLEMENTATION_PLAN.md:94`).
- T053b is recorded as **not** S-set ("no: no `World`, tick-order or schema change", `tasks/T053.md:53`); T168's plan row (`docs/IMPLEMENTATION_PLAN.md:292`) names no S-set.

## Quest state at run time

Where quest state lives:
- `World.quests` (`crates/crpg-sim/src/world.rs:125`) — `Vec<QuestProgress>`, "strictly ascending by quest", defaulted and skipped when empty (`:123`–`:124`); quests are not entities.
- `QuestProgress` (`crates/crpg-sim/src/continuation.rs:44`) — `{ quest: Ulid, state: Ulid }`.
- `World::quest_state` (`crates/crpg-sim/src/world.rs:1301`) — binary-search read of one quest's state; `World::quests` (`:1296`) reads all.
- Persisted as part of the world: `WorldRepr.quests` (`crates/crpg-sim/src/world.rs:164`), so a checkpoint carries it (section 4).

Who writes it:
- `World::set_quest_state` (`crates/crpg-sim/src/world.rs:1393`) — the only setter on `World`; keeps the ascending order and returns the previous state.
- `World::remove_quest` (`crates/crpg-sim/src/world.rs:1407`) — the only remover.
- `HistoryWorld::set_quest_state` (`crates/crpg-sim/src/history.rs:719`) and `HistoryWorld::remove_quest` (`crates/crpg-sim/src/history.rs:731`) — the journaled wrappers; both commit zero events (`crates/crpg-sim/AGENTS.md`, Script-state invariant: "the other six commit zero events and never change `version()`").
- Callers today: the interpreter (`crates/crpg-script/src/interpreter.rs:1171`, via `PageEffect::SetQuestState`). In `crates/crpg-server` the only caller is a test setup (`crates/crpg-server/tests/host_script_state.rs:86`); no host code writes quest state — none found.

How a client sees a change:
- `SimEvent` — no quest variant; the enum is `Spawned`, `Despawned`, `Died` only (`crates/crpg-sim/src/event.rs:23`–`:46`).
- `HistoryEvent` — no quest variant; the thirteen variants are the section-4 list (`crates/crpg-sim/src/history.rs:90`–`:173`), and `set_quest_state` commits no envelope.
- Wire ops — no quest op: `DeltaOp` (`crates/crpg-net/src/protocol_v3.rs:753`) has entity, combat, `Position` and fact ops and no quest variant, and no `RequestMode`-style intent reads or writes one (`crates/crpg-net/src/protocol_v4.rs:112` is the mode request).
- Host views — `FactView` holds the epoch, encounter, timeline and per-entity fact sets (`crates/crpg-net/src/facts_v3.rs:161`); it carries no quest.
- Server-side reads only: `Host` exposes no quest accessor; the authority is reachable through `save_checkpoint`'s `history` (the test reads it that way, `crates/crpg-server/tests/host_script_state.rs:112`) or `HistoryWorld::world().quest_state`.
- A quest change therefore reaches no client today — none found.

## Dependency and lint rules

- `crpg-server` row of `ALLOWED` (`tools/lint/deps.py:69`) — `("crpg-server": (None, {"crpg-godot", "crpg-edit"}))`: any workspace crate but those two, so `crpg-script` is already permitted and no lint change is needed (also recorded at `tasks/T053.md:213`).
- `crpg-script` row of `ALLOWED` (`tools/lint/deps.py:52`) — `( {"crpg-core", "crpg-data", "crpg-rules", "crpg-sim"}, set() )`; the as-built manifest uses three of the four (next entry).
- `ALLOWED` table itself (`tools/lint/deps.py:46`) — the enforced edge list; a crate missing from it is itself a failure (root `AGENTS.md`).
- `crpg-server` dependencies (`crates/crpg-server/Cargo.toml:16`) — normal edges `crpg-ai` (`:23`), `crpg-core` (`:24`), `crpg-nav` (`:27`), `crpg-net` (`:28`), `crpg-net-quic` (`:31`), `crpg-persist` (`:34`), `crpg-sim` (`:35`), workspace `serde` (`:36`), `serde_json` (`:37`), `blake3` (`:42`), `ctrlc` (`:48`), `rustls-pki-types` (`:52`); no `[dev-dependencies]` table and no `crpg-script` or `crpg-data` edge.
- `crpg-script` dependencies (`crates/crpg-script/Cargo.toml:9`) — `crpg-core` (`:10`), `crpg-data` (`:11`), `crpg-sim` (`:12`); dev-only workspace `serde_json` (`:16`).
- Crates the new edge `crpg-server → crpg-script` brings — one direct edge (`crpg-script`) and, through it, a named dependency on `crpg-data` (`crates/crpg-script/Cargo.toml:11`); `crpg-core` (`crates/crpg-server/Cargo.toml:24`) and `crpg-sim` (`:35`) are already direct server edges, and `crpg-data` is already in the server's dependency graph transitively through `crpg-net` and `crpg-persist` (`crates/crpg-server/Cargo.toml:28`, `:31`). No new workspace or third-party package.
- `Cargo.lock` — `crpg-script` is already a locked package (`Cargo.lock:252`–`:260`), and the server's own package entry lists its dependencies (`Cargo.lock:262`–`:278`) with no `crpg-script` line; the edge adds one dependency line there, as `crpg-ai`'s edge appears (`Cargo.lock:267`).
- Determinism lint — `crpg-server` and `crpg-script` are not in the scanned crate list (`tools/lint/determinism.py:67`), so neither enters the float/HashMap bans (`:69`).

## Tests that pin the host

Tick order and the loop:
- `cycle_order` (`crates/crpg-server/tests/run_loop.rs:424`) — one cycle logs `intake`, `ai`, `advance`, `deliver`, `retire` in that order (`FIRST_CYCLE`, `:284`) and returns the exact `StepReport`.
- `first_error_stops_the_cycle` (`crates/crpg-server/tests/run_loop.rs:448`) — the first failing stage ends the cycle, no later stage runs, and the next cycle runs all five.
- `pause_runs_every_stage_and_the_ai_hook` (`crates/crpg-server/tests/run_loop.rs:493`) — every stage including the AI hook runs on a paused host, while `advance` reports `paused: Some(Operator)` and the tick does not run.
- `cadence_on_the_grid` (`crates/crpg-server/tests/run_loop.rs:292`) — pins `TICK_PERIOD_MS` 50, a step before the due time runs no cycle, and a due step advances the next due by one period.
- `cycle_order_and_report` (`crates/crpg-server/tests/run_loop_contract.rs:333`) — the same five-stage order and cycle report from the contract text.
- `pause_runs_every_stage_and_ai_hook` (`crates/crpg-server/tests/run_loop_contract.rs:379`) — the contract's paused cycle; the AI hook may act and the tick still does not run.
- `round_trip_equals_direct_calls` (`crates/crpg-server/tests/run_loop.rs:574`) — one loop cycle equals the hand-driven cycle order and ends at the same `authority_hash()` (`:595`).
- `loop_state_is_not_saved` (`crates/crpg-server/tests/run_loop.rs:1051`) — a host driven through `HostLoop` saves a checkpoint byte-identical to a twin driven by direct `pump`/`advance`/`acknowledge_*` calls (`:1079`).
- `run_rs_source_rule` (`crates/crpg-server/tests/run_loop.rs:1085`) — `src/run.rs` names no `Instant`, `SystemTime`, `thread::`, `sleep`, socket, `crpg_ai`, `HashMap` or `HashSet` token.

History and the journal:
- `rt_tick_is_recorded` (`crates/crpg-server/tests/host_records.rs:441`) — a real-time `Host::tick()` that resolves a standing order journals its envelopes as one `HostRecord`, matching a mirror `HistoryWorld`.
- `turn_based_hosts_write_v1` (`crates/crpg-server/tests/host_records.rs:632`) — three turn-based ticks record nothing and save `"version":1`; a real-time tick with no order journals nothing.
- `history_ranges_contiguous` (`crates/crpg-server/tests/host_records.rs:1040`) — consecutive records' `(history_start, history_end)` abut; an overlap or gap refuses to load as `Malformed` (`:1072`, `:1080`).
- `journal_entry_count_bound` (`crates/crpg-server/tests/host_records.rs:1177`) — a 4,096-entry journal (commands plus one host record) saves, loads, and keeps `authority_hash()`; one more entry refuses.
- `s1_rt_tick_is_recorded` (`crates/crpg-server/tests/host_records_contract.rs:555`) — the contract's real-time tick record case.
- `s5_history_ranges_contiguous` (`crates/crpg-server/tests/host_records_contract.rs:1445`) — the contract's contiguous-range and refusal case.
- `four_event_command` (`crates/crpg-server/tests/host_records.rs:672`) — pins `MAX_NEW_EVENTS_PER_COMMAND` 3 and 4 (real time) and the four-event command journal.

Replay:
- `replay` (`crates/crpg-server/tests/host_quic.rs:701`) — re-issues every traced `HostCall` against a fresh host built from the same fixture, recovering each ingest's bytes from the client log by ordinal; `Err` names the first divergence.
- `quic_admitted_schedule_matches_in_memory` (`crates/crpg-server/tests/host_quic.rs:980`; run under both versions at `:1109`) — the trace replays exactly, a flipped byte or dropped ingest diverges, and impaired, in-memory and clean-relay runs agree on hash, captures and bytes.
- `q4_trace_replays` (`crates/crpg-server/tests/host_quic_move.rs:1321`) — a twin host replays the pump reports through `replay_reports` (`:1164`) and matches the live host.

Save and load:
- `file_save_load_equivalence` (`crates/crpg-server/tests/host_save.rs:709`) — 1,000 steps with a file save/load at 500 ends at the uninterrupted run's `authority_hash()` (`assert_final`, `:594`).
- `repeated_restarts_match_uninterrupted_run` (`crates/crpg-server/tests/host_save.rs:727`) — restarts at 250, 500 and 750 still match the uninterrupted run.
- `older_save_resumes_from_its_own_point` (`crates/crpg-server/tests/host_save.rs:751`) — an older save resumes at its own hash, and skipping 250..500 diverges (`assert_ne!`, `:789`).
- `resave_after_load_differs_only_in_incarnation` (`crates/crpg-server/tests/host_save.rs:876`) — a resave differs from the saved bytes only in the incarnation field.
- `payload_layout_matches_hand_built_bytes` (`crates/crpg-server/tests/host_save.rs:805`) — pins the save header layout and that the checkpoint follows verbatim; the `quiescent` helper (`:677`) saves after 20 steps.
- `checkpoint_continuation_equivalence` (`crates/crpg-server/tests/host_capture.rs:1970`; both versions at `:2105`) — a save/load between a command prefix and suffix keeps `authority_hash()`, journal, captures, watermarks and delivery bytes equal to an uninterrupted run.
- `checkpoint_rejects_history_gap_between_capture_records` (`crates/crpg-server/tests/host_capture.rs:2744`) — the loader refuses a gap between two capture records' history ranges.
- `restart_keeps_script_state` (`crates/crpg-server/tests/host_script_state.rs:175`) — a save/load at step 500 keeps the continuation, dialogue and quest state, the countdown continues, the final `authority_hash()` equals the uninterrupted host's (`:226`), and a save at 599 gives the same final hash (`:255`).
- `serves_logs_and_saves_on_quit` (`crates/crpg-server/tests/server_binary.rs:627`) — the binary writes a save on `quit` and the next run loads it at a spent incarnation.

Determinism hashes and goldens:
- Stored hashes or replay artifacts under `crates/crpg-server` — none found: no `.replay` or `.golden` file, no `goldens` reference and no hex hash literal in the crate; every hash pin compares in-process runs (`crates/crpg-server/tests/host_save.rs:594`–`:599`) or a run against a test-owned mirror `HistoryWorld` (`history_hash(&mirror.0)`, `crates/crpg-server/tests/host_save.rs:599`).
- `history_v1.<target>.txt` (`crates/crpg-sim/tests/history_golden.rs:12`) — the target-scoped sim history golden; generated and read only by `crates/crpg-sim`, never by a `crpg-server` test (as are the v2/v3, movement and surface goldens, `crates/crpg-sim/tests/history_golden.rs:12`).
- `combat_basic.replay` (`crates/crpg-testkit/tests/support/combat.rs:52`) — the testkit replay fixture, read by `crates/crpg-testkit` only (`crates/crpg-testkit/tests/combat_replay.rs:7`), as is `replay_basic.replay` (`crates/crpg-testkit/tests/support/mod.rs:23`).

## Agent log

- 2026-12-02 (UTC) · opencode-go/deepseek-v4.1-flash + T168 facts · Finished the fact sheet's section 7, naming the server tests that pin the loop order, the journal, replay and save/load hashes, so T168's contract is written against today's pins.
