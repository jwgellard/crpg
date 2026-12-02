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

## The host today

## History, replay and saves

## Quest state at run time

## Dependency and lint rules

## Tests that pin the host

## Agent log
