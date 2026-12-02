# Implementation plan to project completion

Status: **plan of record for delegation, 2026-10-01 (UTC).** It orders the
work from the current frontier (Phase 4, after PR #21) to the end of spec
§18 Phase 12. It does not approve any contract, dependency, ADR or golden.
Every work package still needs its own exact task file and the human gates
named below.

Authority and inputs: `docs/CRPG_ENGINE_SPEC.md` §§17–19 (MVP, roadmap,
milestone backlog), `docs/AGENTIC_WORKFLOW_PLAN.md` (roles, pipeline,
parallelism, never-delegated list), `tasks/POST-T018.md` (ordered contracts),
decisions D01–D18 (`tasks/POST-T018-DECISIONS.md`) and D19–D26
(`tasks/DECISIONS-2026-09-30.md`), the E022 API-shape ledger in
`tasks/BACKLOG.md`, and `tools/lint/deps.py` `ALLOWED`. Where this plan and
one of those disagree, those win and this plan is corrected by an appended
note.

---

## 1. How work is delegated

### 1.1 Work-package kinds

Every row in §3 is one of these. Kinds map to the four roles of the workflow
plan (§3 there).

| Kind | Who | Produces | Stops when |
|---|---|---|---|
| **A** — architecture | Architect agent (no code) | ADR draft in `docs/adr/`, status *Proposed* | Draft written; human accepts or returns it |
| **C** — contract | Spec agent (no code) | Exact one-crate contract appended to `tasks/TNNN.md`: Interface (exact signatures), Behaviour, Constraints, Test (exact command), Out of scope, dependency audit if any | Contract written; human approves it |
| **I** — implementation | Implementer agent | Branch + PR, one crate, completion record in the task file | The task file's Test command and every CI gate pass locally |
| **G** — grunt | Low-cost agent | Content/data/docs/bookkeeping | `crpgc validate` (data) or the doc rule (docs) passes |
| **H** — human gate | The user | A recorded decision, approval, review or sign-off | — |

A package moves `contract-needed → contract-review (H) → ready → in progress →
on branch → done`. Only `ready` packages are handed to an implementer. A
package whose Interface cannot be written yet goes back to an A package, not
forward to an implementer (workflow plan §7 Stage 2).

### 1.2 Standing rules every agent receives

These are restated from `AGENTS.md`, not new:

- One task, one crate. Two crates means split the task.
- Branch `task/TNNN-<slug>` in its own git worktree. Never share a checkout.
- Run `bash tools/preflight.sh --crate <crate>` (or `tools/preflight.ps1`) before declaring done. CI
  runs Windows/MSVC and Linux/GNU; both must be green.
- **Stop and report, do not work around**, on any of:
  - an ambiguous contract;
  - a second crate;
  - a new dependency not already approved in a decision record;
  - a golden hash that changes;
  - `unsafe` outside `crpg-godot`;
  - an edit to `crpg-contracts` or `rust-toolchain.toml`;
  - a test that has to be weakened.
- The first task with real code in a crate writes
  `docs/architecture/<crate>.md` and `crates/<crate>/AGENTS.md`, and updates
  the index row in `docs/architecture/README.md`.
- Doc edits carry an agent-log entry. No model identifiers in repository
  artifacts.

### 1.3 Implementer prompt (template)

```text
Read AGENTS.md, crates/<crate>/AGENTS.md (if it exists), tasks/POST-T018-RULES.md
and tasks/<TNNN>.md. Implement exactly that task in <crate> only, on branch
task/<TNNN>-<slug> in a fresh worktree from master. Stop when
`<task Test command>` and `bash tools/preflight.sh --crate <crate>` pass. Write the
completion record in tasks/<TNNN>.md. Open a PR; do not merge it. If the task
is ambiguous, needs a second crate or an unapproved dependency, would change a
golden, or would weaken a test: stop and report why.
```

The contract (C) and architecture (A) prompts are the same shape. They say
"write, do not implement", and they give the decision records and ADRs to cite.

*Update 2026-10-16:* [docs/AGENT_TEAM_PLAN.md](AGENT_TEAM_PLAN.md) proposes a
manager-and-workers team that replaces this prompt with generated briefs
(its §6) and §1.4's concurrency with slot limits (its §5.3), routing each
package by its §4. It is pending the user's D28 answers; until they adopt it,
§§1.3–1.4 stand. §1.5 and the D27 answers are unchanged either way.

*Update 2026-10-16:* adopted by D28a ([tasks/DECISIONS-2026-10-16.md](../tasks/DECISIONS-2026-10-16.md)).
§§1.3–1.4 are replaced by `docs/AGENT_TEAM_PLAN.md` §§4–6; the rest of §1 stands.

### 1.4 Concurrency

Following workflow plan §9, up to **two implementers and one spec/architect
agent** run at once. Serialize anything that touches these, one at a time and
human-reviewed:

- `crpg-contracts`;
- the `World` struct or tick order in `crpg-sim`;
- schema versions and migrations in `crpg-data`;
- the GDExtension boundary in `crpg-godot`;
- the workspace `Cargo.toml`, `deny.toml` or `.github/workflows/`.

Packages marked **S** in §3 are in this serialized set.

### 1.5 Human gates that stay human

These come from the workflow plan §12 and spec §17. An agent may draft any of
them. Only the user decides.

| Gate | When |
|---|---|
| H-contract | Approve each C/A output before its I package starts |
| H-dep | Approve each new third-party dependency (batch requests; see §2) |
| H-golden | Accept any new or changed golden, with native provenance |
| H-unsafe | Read every `unsafe` block in `crpg-godot` |
| H-sandbox | Read every line of the Lua deny-list and budget enforcement |
| H-filter | Read client intent validation and per-client filtering changes |
| H-merge | Decide a PR is finished. Proposed delegation in §1.6 |
| H-play | Phase 5: play `combat_basic` end to end at 60 fps on Windows |
| H-author | Phase 6: someone who has never seen the JSON builds the MVP campaign in the editor |
| H-legal | Phase 11: ORC licence review **before** any PF2e content |
| H-release | Publish any public build |

### 1.6 Merge delegation (proposed, needs the user's decision)

The workflow plan keeps "the decision that a task is finished" human.

*Proposal:* an orchestrating agent may merge a PR on its own only when **all**
of these hold:

- both OS checks are green on the head commit;
- the PR touches one crate plus its own docs and task file;
- no golden, `Cargo.lock`, `deny.toml`, workflow, `crpg-contracts`,
  `crpg-sim` `World` or tick-order change;
- no existing test assertion modified or removed;
- no `unsafe`;
- the task's contract was H-approved.

Everything else waits for the user. Until the user approves this in a decision
record, every merge is H-merge.

---

## 2. Decisions to batch ahead of the waves

Agents stall on missing decisions, not missing code. Ask for these as one
batch (proposed **D27**) before the wave that needs them. Each is an H gate.

| # | Decision | Needed by | Recommendation to put to the user |
|---|---|---|---|
| a | §1.6 merge delegation policy | Wave 1 | Adopt, with the listed exclusions |
| b | `crpg-persist` compression dependency (`zstd` or none) | T038 | `zstd` with input-size and decompressed-size caps (S001); or uncompressed v1 if the dependency is refused |
| c | Navigation approach: in-house grid/navmesh vs a Recast binding | T035 | In-house pure-Rust navmesh/grid first (no C build, deterministic); revisit Recast only on measured need |
| d | `godot` (gdext) crate and Godot engine version pin | T047 | Pin the versions ADR-0003's spike used, or the current stable 4.x, exact pins, `crpg-godot` only |
| e | `mlua` with vendored Lua 5.4 | T055 | Adopt per ADR-0005; `crpg-script` only; Lua not needed for the MVP (it uses an IR hook) |
| f | MVP scope confirmations: IR quest hook instead of Lua; minimal AI in `crpg-ai` | T052–T056 | Confirm as written in spec §17.3 |

*Update 2026-10-04:* D27 decided by the user and recorded in
[tasks/DECISIONS-2026-10-04.md](../tasks/DECISIONS-2026-10-04.md). In short:
- **a — declined.** Agents open PRs and never merge; §1.6 does not apply.
- **b — `zstd`,** with both S001 caps.
- **c — custom, deterministic navigation in `crpg-nav`.** `pathfinding` may be proposed for search; a separate repository is a later option.
- **d — current versions:** the `godot` crate at its latest stable and the installed Godot 4.
- **e — `mlua`** with vendored Lua 5.4 approved for M8.
- **f — confirmed.**

---

## 3. Milestones and work packages

New task ids start at **T034**. A row is a place in the order, not a design.
Each I row needs its C row approved first unless it says **ready**.

### M4 — Authoritative server and networking (spec Phase 4)

**Exit criteria** (spec §18 Phase 4, ADR-0012). All must hold:

1. Two headless scripted clients connect over real QUIC to a dedicated server,
   move, fight, and end with identical visible state.
2. A 5,000-tick desync test with loss and jitter passes.
3. The malicious-client suite passes.
4. Reconnection within the 30-second grace works.
5. Save/load equivalence holds (gate 10).
6. Windows and Linux dedicated-server artifacts build (gate 12).
7. Smoke tests pass for Windows embedded, Windows dedicated and Linux
   dedicated (gate 13).

**4A — host and transport (critical chain)**

| Id | Kind | Crate | Prerequisites | Notes |
|---|---|---|---|---|
| T022 | I **ready** | crpg-server | — | Host capture/checkpoint slice (ADR-0022, D20). Opens the crate: writes the architecture doc and `AGENTS.md`, plus the dependency audit |
| T023 | C → I, S | crpg-net | T022 API on branch | Endpoint, stream framing, backpressure and close; D03 pinned certificate plus invitation handshake; D23 pins; ADR-0023 skip in `deny.toml` |
| T023b | C → I | crpg-server | T022, T023 | QUIC host adapter: bind, start, pump, shutdown, errors |
| T024 | C → I | crpg-net | T021, T023b | D11 versioned bounded snapshot transfer |
| T025a | C → I | crpg-net | T024 | D12 resume/resync wire mechanisms |
| T025b-i | C → I | crpg-server | T022, T023b, T025a | `host.rs`: fence, grace, resume, expiry (contract approved D68, user, 2026-11-17); about 280 code + 750 test lines, with a two-keys writer from another lab on cases G3, G4, G6, G7 |
| T025b-q | C → I | crpg-server | T025b-i | `quic.rs`: the network side, the `blake3` edge (D68a); about 240 code + 600 test lines |
| T043 | C → I | crpg-server | T022 | Intent rate/queue policy and rejection codes (E022 ledger). H-filter |

**4B — interest management**

| Id | Kind | Crate | Prerequisites | Notes |
|---|---|---|---|---|
| T027b | C → I | crpg-net | T027a, T021, T024 | D14 whole-area baseline plus private-field grants; leak test. H-filter |
| T027c | C → I | crpg-server | T022, T027b | Authenticated viewer context |

**4C — movement (D24: specified after T024)**

| Id | Kind | Crate | Prerequisites | Notes |
|---|---|---|---|---|
| T108 | A | `architect` (Opus 5.5) | T099's pause-and-mode report | Kernel range and time model (D28l). (1) Test the seven rules primitives against CRPG system families (d20, dice pool, percentile, action points, classless skill-based) and state what is supported, what is a gap and what is out of scope. (2) Real-time-with-pause and turn-based in one game: the real-time `Timeline` policy, pause, switching modes per encounter or area, split parties, per-session pause authority and auto-pause for multiplayer, and what snapshots and the protocol carry. (3) How a ruleset describes its player UI (character sheet, action bar, spellbook, inventory, level-up, combat HUD) so that any ruleset displays correctly, with T104. H-accept |
| T109 | G | `rulesets/` | T108, T136, T137 | A third throwaway ruleset from a family unlike d6/d20 (for example action points with percentile skills), in data only, after T136 and T137 (ADR-0029 Q2). Lua waits for T055. A kernel change it needs is an abstraction failure and becomes a `crpg-rules` change (ADR-0029 K1, K7) |
| T134 | C | `crpg-rules` | Accepted; implement with its first consumer (T137) | K3(a) success-count and face-count `DiceExpr` modes; implementation waits for T137 (ADR-0029 follow-on 1) |
| T135 | C, S | `crpg-rules` | Accepted | K3(b) pool refill amount and validated maximum setter (ADR-0029 follow-on 2) |
| T136 | C, S | `crpg-data` | Accepted; T134 and T135 if exposed | Surface schema generalization: stats, resolution, damage, effects, tags, RT fields, migrations (ADR-0029 follow-on 3) |
| T137 | C, S | `crpg-sim` | T136 | Sim adapter generalization on the T136 surface; goldens unchanged (ADR-0029 follow-on 4) |
| T138 | C, S | `crpg-sim` | T136 (RT fields) | Encounter mode and RT policy T1–T16 with history v2 (ADR-0029 follow-on 5) |
| T139 | C, S | `crpg-sim` | T137, T138 | Persistent creature state outside encounters; join and leave (ADR-0029 follow-on 6) |
| T140 | C | `crpg-net` | T024, T027b, T138 | Next protocol version with mode, clock, order and event facts (ADR-0029 follow-on 7) |
| T141 | C | `crpg-server` | T138, T140 (in-process pause can come first) | Host pause, mode requests, projection and heartbeat (ADR-0029 follow-on 8) |
| T142 | C, S | `crpg-data` | Accepted; T104 report as input | `crpg.ui/1` schema, validation and generated defaults (ADR-0029 follow-on 9) |
| T143 | C | `crpg-sim` | T137 | Read-only action preview with bounded integer distributions (ADR-0029 follow-on 10) |
| T034 | A | — | T024 merged, T108 accepted | Movement and navigation ADR, in both time modes: D13 path format, movement rules, numeric limits, and how sim consumes caller-supplied nav results (sim may not import nav). Done 2026-11-08: ADR-0036 Accepted. |
| T035v | C | tools (determinism lint) | D47 | Determinism lint covers `crpg-nav` and fails on a missing linted crate; before T035 |
| T035 | C → I | crpg-nav | T034, D27c | Navigation v1 (spec §19.1 #21). Opens the crate |
| T148 | C | `crpg-data` | ADR-0036 | Ruleset `movement` block (speed, measure, turn-based cost data); not S-set under D47 |
| T036 | C → I, S | crpg-sim | T034, T148 | Authoritative movement; `World`/tick-order touch; new goldens (H-golden) |
| T149 | C | `crpg-data`, `crpg-sim` | T036c, T149a | Range checks X1–X3 under D46d, after T036 |
| T026p | C → I, S | crpg-net | T023, T036, T140 | Lane-1 movement and acknowledgments. Vendors the T030 dedup patch (D23); re-runs the impairment probe on native Windows |
| T037 | C → I | crpg-server | T026p, T035, T036c | Movement host adapter. Split into T037a–e, serial (D60); T037e is the `crpg-testkit` part (tests only); T037a done on the session 60 batch (PR open), T037b next |
| T150 | C → I | crpg-net-quic, then crpg-server | T037d | Lane-1 movement stream and datagram transport, plus the `crpg-server` `quic.rs` v4 route. Fact sheet `tasks/T150-facts.md`; blind drafts `tasks/T150-draft-a.md` and `tasks/T150-draft-b.md`; next an Opus architect contract |
| T151 | C → I | crpg-godot | T037d | Protocol v4 movement bridge. Fact sheet `tasks/T151-facts.md`; blind drafts `tasks/T151-draft-a.md` and `tasks/T151-draft-b.md`; next an Opus architect contract |
| T154a | C → I | crpg-server | — | Run loop part 1 (contract approved D66, user, 2026-11-17, revision 4): `run.rs` (`Hosting`, `HostLoop` and its cycle order, `LocalHost`, `LocalClient`); S-set: the cycle order. Done on the batch mgr/session-62-batch, approved by the user (session 70); PR pending |
| T154b | C → I | crpg-server | T154a | Run loop part 2: `runner.rs` (`Clock`, `SystemClock`, `spawn`, `RunnerHandle`); blocked on the T154a merge |
| T154c | C → I | crpg-server | T154b | Run loop part 3: `LocalHost` lane 1; blocked on the previous part |
| T154d | C → I | crpg-server | T154c | Run loop part 4: `QuicHosting` and the save-into-dedicated proof; blocked on the previous part |

**4D — persistence**

| Id | Kind | Crate | Prerequisites | Notes |
|---|---|---|---|---|
| T038 | C → I | crpg-persist | D27b | Versioned save envelope with input and decompressed caps (S001). Opens the crate |
| T039 | C → I | crpg-server | T022, T038 | Checkpoint/save adapter plus gate 10 native save/load equivalence |

**4E — products and acceptance**

| Id | Kind | Crate | Prerequisites | Notes |
|---|---|---|---|---|
| T040 | C → I, S | crpg-server | T153, T150c, T154d | Dedicated binary (Windows plus Godot-free Linux); CI artifact jobs for gate 12; parts T040a–c (tasks/T040.md) |
| T041 | C → I | crpg-testkit (T041a–c), crpg-server tests (T041d) | T037, T154c, T040b (T041d only) | Scripted headless clients; 5,000-tick loss/jitter desync; two-client identical visible state; gate 13 dedicated smoke; parts T041a–d, T041e (dedicated movement, after the /3 endpoint) |
| T042 | C → I | crpg-net | T024 | Wire-level malicious-client suite (spec §19.2 #21); host-level cases live in T041 |
| T044 | C → I | per subsystem, then crpg-cli | — (parallel filler) | D06 workload APIs, then a thin `crpgc bench`. Thresholds only after baselines |

### M5 — Client (spec Phase 5, Windows primary)

**Exit:** H-play. A human plays `combat_basic` end to end at 60 fps on
Windows/MSVC, through the embedded server.

| Id | Kind | Crate | Prerequisites | Notes |
|---|---|---|---|---|
| T045 | A | — | M4 4A done | Bridge ADR: §11.3 FFI surface, threading, embedded host via `crpg-server`, error mapping, `net_id`↔`EntityId` view, `apps/client/` project layout (E012/E022) |
| T046 | C → I | crpg-net | T024, T027b | Replica storage, delta application, engine-neutral read queries |
| T047 | C → I, S | crpg-godot | T045, T046, D27d, T047a | Bridge skeleton: gdext extension, `apps/client/` project, embedded host, proxy spawn from a bulk snapshot (§19.1 #22), Windows client build (gate 12). Opens the crate. H-unsafe |
| T047a | C → I | crpg-server | T045 | Host::legal_intents and Host::replica_id (ADR-0033) |
| T047c | C → I, S | .github/workflows | T047 | Client CI job (ADR-0033); lands in T047's batch |
| T048 | C → I | crpg-godot | T047 | Scene sync and proxy lifecycle (§19.2 #12) |
| T049 | C → I | crpg-godot | T047 | Interpolation buffer (§19.1 #23). Re-cut 2026-11-21 (T026c, `tasks/T049.md`): T049a now; T049b (turn-based `Moved` animation) with a turn-based v4 scene |
| T049a | C → I | crpg-godot | T050a | Smoothing in the core behind `render_positions()`; parallel with T050b |
| T026 | C → I | crpg-godot | T026p, T037, T049, a remote Godot session | Own-movement prediction and reconciliation. Deferred 2026-11-21 (D77e): nothing to hide in-process; prerequisites in `tasks/T026.md`'s revision |
| T050 | C → I | crpg-godot | T048, T104 | Camera, click-to-move, selection. Re-cut 2026-11-21 (T026c, `tasks/T050.md`, D77): T050a then T050b; camera control and path preview are a later T050c |
| T050a | C → I | crpg-godot | T151 | Real-time v4 open, `controlled()`, unsmoothed `render_positions()`, the `campaigns/demo/walk` campaign |
| T050b | C → I, S | crpg-godot (shell) + `apps/client` | T050a | Three `CrpgSession` members, `Walk.tscn`: pick, select, move, halt; `tests/walk.gd`. H-review |
| T051 | C → I | crpg-godot | T048, T104, T108 | HUD, combat log, `SimEvent`-driven VFX/audio hooks. Cut-down demo version has no T104/T108 prerequisite (ADR-0033). |
| T156 | C → I | crpg-godot + `apps/client` | T050b, T153 | Combat demo v1 (`tasks/T156.md`, D78): the server AI plays the enemy in the embedded host, click an enemy to attack, health bars, damage numbers and a hit flash. T156a ∥ T156c, then T156b |
| T156a | C → I | crpg-godot | T151, T153 | `open_v4_ai`: a turn-based v4 session whose non-player side `Host::drive_ai` plays, paced; the `crpg-godot → crpg-ai` edge (D78a) |
| T156b | C → I, S | crpg-godot (shell) + `apps/client` | T156a | `CrpgSession.open_v4_ai`; `Main.gd` opens the AI session; `tests/enemy_ai.gd`. H-review |
| T156c | C → I | `apps/client` | T048, T051 | `Pick.gd` (click to attack) and `Feedback.gd` (bars, numbers, flash) as two `Main.tscn` nodes; `tests/combat.gd`; parallel with T156a and T156b |

**Player experience and art (added 2026-10-16 with D28j's method).** H-play
above checks only that the game runs; these check that it reads well and has
something to show. Neither needs a build slot.

| Id | Kind | Owner | Prerequisites | Notes |
|---|---|---|---|---|
| T104 | R, then prototype | OpenCode researcher, then OpenCode or `implementer` | — (before the T050/T051 contracts) | Player UX for turn-based CRPG combat, from genre conventions (Baldur's Gate 3, Solasta, Pathfinder, Pillars of Eternity): camera, selection, action choice, combat readability, roll transparency, and ruleset-driven screens (character sheet, action bar, spellbook, inventory, level-up), with T108. Then a clickable combat-HUD prototype. **H-proto:** you walk through it; findings become T050/T051 acceptance criteria |
| T105 | Scout, then H | OpenCode scout | — (before T047) | Asset sourcing per spec risk 15: compare licence-compatible glTF packs (CC0 or paid) for one humanoid rig standard, animations and props. **H-buy:** you choose and approve any purchase |

### M5′ — MVP gameplay (parallel with M5; needed by spec §17.2)

| Id | Kind | Crate | Prerequisites | Notes |
|---|---|---|---|---|
| T029b | I **ready** | crpg-script | — | Synchronous trusted bindings (D17, D21). Opens the crate |
| T052 | C → I, S | crpg-sim | D27f | Persisted continuation state for dialogue, quests and waits; `World` touch |
| T053a | C → I, S | crpg-data | T167a–d (starts once T167's PR, a–g, is merged) | Trigger subjects (`Subject` with `Any`), the two trigger fields, typed `Check`, the page vocabulary (`quest.set`, `quest.is`), `quest_move_not_allowed` and `invalid_action_call`; builds on T167's `prop`, `ALLOWED_PREFAB`, keywords, `Quest::allows_move` and `Placement::effective_tags` |
| T053b | C → I | crpg-script | T053a | Event-page interpreter with serializable `Wait` continuations (§19.2 #19) and D17 budgets; the MVP quest page runs end to end in its tests |
| T168 | C → I | crpg-server | T053b | Host task (Reading 15, decided by the user 2026-12-01): builds the `Interpreter` on campaign load, feeds it each tick's events, records its changes in the history; adds the approved edge `crpg-server → crpg-script`; before T068 |
| T054 | C → I | crpg-script | T053 | Dialogue engine and quest state machine over the existing `crpg-data` dialogue/quest documents |
| T056 | C → I | crpg-ai | T028, T036 | MVP AI: move to nearest hostile and attack, consuming `legal_actions` only. Opens the crate. Contract written (`tasks/T056.md`; D62 answered: the caller passes `Sides` and the two test-only edges are approved); split T056a (`crpg-ai`) → T056b (`crpg-testkit`), serial, neither S-set; next a Sonnet contract review |
| T057 | C → I | crpg-godot | T051, T054 | Dialogue UI and quest journal |

### M6-R — Authoring UX research (D28j; runs now, in parallel with M4)

**Why.** Both agents and humans must find campaign authoring easy. Until
2026-10-16 the only usability check was the H-author gate at the end of M6
and T079, and spec risk 18's talks with module authors had not happened.
**Exit:** the T101 ADR is accepted and you have walked through the T102
prototype. No M6 contract is approved before then. None of these packages
needs a build slot.

| Id | Kind | Owner | Prerequisites | Notes |
|---|---|---|---|---|
| T099 | R | OpenCode researchers, citation-checked by another lab | — | Eight angles, one report each: module-editor prior art (NWN/NWN2 toolsets, Solasta Dungeon Maker, the Divinity: Original Sin 2 editor, Creation Kit, RPG Maker, Foundry); narrative tools (articy:draft, Ink, Yarn Spinner, Twine, Arcweave); agent-facing authoring (intent versus patch commands, errors with suggested fixes, dry runs, tool design); usability methods for a small team; event and trigger authoring for non-programmers (NWN scripts, Osiris, Papyrus, Blueprints, Godot's removed VisualScript), which T053's event IR and M8's graph editor inherit; ruleset authoring (Foundry VTT game systems, Fantasy Grounds rulesets, NWN's 2DA tables, RPG Maker's database, Owlcat's Pathfinder modding); pause, auto-pause and switching between real-time-with-pause and turn-based, in single and multiplayer (Baldur's Gate and Icewind Dale, NWN, Pathfinder: Kingmaker and Wrath of the Righteous, Deadfire, BG3, Solasta, Divinity: Original Sin 2), which T108 needs; custom content from module authors (NWN haks, Creation Kit, Solasta and BG3 modding, Godot's glTF import): bringing in models, portraits, audio and VFX, checking them against a rig standard, and packaging them |
| T100 | I | OpenCode O1, from a manager contract | — | Agent authoring benchmark under `tools/`: campaign briefs of rising size given to several models with only `crpgc` and the schemas; scores validity, playability (`crpgc play`, scripted) with `crpgc run` kept as a health check, steps and errors. Baseline on today's tools first; re-run on each candidate command design. Includes a "define a small rule system" brief beside the campaign briefs; parts T100a, T100b |
| T101 | A | `architect` (Opus 5.5) | T099, T100 baseline | Authoring UX ADR: personas (module authors first, agents equal: D28l), task flows for each spec §17.2 editor item and for creating a ruleset from a template, information architecture, an intent-level command layer above T058's `EditCommand` shared by the GUI and `crpgc apply`, the asset-import flow for custom content, and usability acceptance criteria for each M6 package. Set against a blind design from another lab (T101b, an expensive Go model) and compared by the `reviewer`. H-accept |
| T102 | I | OpenCode or `implementer` | T101 draft | Clickable HTML prototype of the main window and the MVP flows. **H-proto:** you walk through it first, then module authors; findings return to T101 |
| T103 | C → I | crpg-data (T103a) and crpg-edit | T101 accepted | The intent-level command layer, if T101 keeps it; T059's JSON format follows it |

### M6 — Editor v1 (spec Phase 6; headless command API first, per D18)

Every M6 contract carries the usability criteria T101 sets for it. H-author
gains two earlier checkpoints: the T102 walkthrough and a session after T062.

**Exit:** H-author. The MVP campaign (spec §17.2) is built entirely in the
editor by someone who has never seen the JSON.

| Id | Kind | Crate | Prerequisites | Notes |
|---|---|---|---|---|
| T058 | C → I | crpg-edit | — (data APIs exist) | `EditCommand`, document, undo, validation, receipts; random-command-sequence property test (§19.2 #15). Opens the crate. **Can start in Wave 2** |
| T059 | C → I | crpg-cli | T058, T101 (and T103 if kept) | `crpgc apply` over the command API; its JSON format follows the T101 ADR |
| T060 | C → I | crpg-godot | T047, T058 | `editor/` shell: read-only campaign explorer (§19.1 #24), problems panel (#26) |
| T061 | C → I | crpg-godot | T060 | Schema-generated property forms (#25) |
| T062 | C → I | crpg-godot | T061 | Placement tools: select, move, rotate, snap, duplicate, delete (§19.2 #16) |
| T063 | C → I, S | crpg-data, then crpg-godot | T062 | Terrain heightfield data (schema version, H review), then sculpt/paint (§19.2 #17). Two tasks |
| T064 | C → I | crpg-godot | T035, T062 | Navmesh bake in the editor with a walkable overlay (§19.2 #18) |
| T065 | C → I | crpg-godot | T061 | Creature editor |
| T066 | C → I | crpg-godot | T061 | Dialogue editor with text round-trip |
| T067 | C → I | crpg-godot | T061 | Quest editor |
| T068 | C → I | crpg-godot | T047, T060 | Play: in-process server plus client from the editor (§17.2 #6) |

### M7 — MVP integration and hardening (spec Phase 7)

**Exit:** all twelve spec §17.2 items demonstrated, with gates 10, 12 and 13
green on their targets. Then H sign-off.

| Id | Kind | Crate | Prerequisites | Notes |
|---|---|---|---|---|
| T069 | G | `campaigns/mvp` | M6 | MVP campaign content, `crpgc validate` loop |
| T070 | C → I, S | crpg-testkit (+ CI) | T069, T041 | Automated §17.2 acceptance (headless where possible); smoke on Windows embedded, Windows dedicated and Linux dedicated with two clients; campaign-wide save/load breadth (spec §8 "every fixture campaign", gate 10; M4 exit Q2) |
| T071 | G | docs | M6 | Authoring guide (`docs/guides/`), a ruleset authoring guide, and `docs/contracts/` |
| T111 | A | `architect` (Opus 5.5) | Before MVP sign-off | Module updates and player saves (D28m): what a save keeps when an author renames, moves or removes content in a new module version, and what the publishing tools (T093, T094) must offer authors. Format migration already exists; content change does not. H-accept |
| T072 | C → I | crpg-data, then host/client | D03 | Client presentation-manifest export/import and strip leak test (E022 ledger, Phase 7) |
| T07x | — | as found | — | Integration fixes, filed as they appear (Phase 7 exists for this) |

### M8 — Event graphs, dialogue depth, quests; Greenhollow (spec Phase 8, §17.4)

| Id | Kind | Crate | Prerequisites | Notes |
|---|---|---|---|---|
| T055 | C → I | crpg-script | D27e, T053 | `mlua` sandbox: deny-list and budget enforcement (§19.1 #18). H-sandbox |
| T073 | C → I | crpg-script | T053 | Graph compiler: graph documents to IR |
| T074 | C → I | crpg-godot | T073, T060 | Visual graph editor |
| T075 | C → I | crpg-data | — | Quest reachability analysis |
| T076 | C → I, S | crpg-data → crpg-sim | T052 | Triggers, doors/keys, containers, traps. Split per crate at contract time |
| T077 | C → I, S | crpg-data → crpg-sim | T076 | Shops and loot tables |
| T078 | G | rulesets/srd-lite | — | Levels 1–2 |
| T079 | G + I | campaigns, crpg-testkit | T076–T078 | Greenhollow, plus two-player acceptance. Its first H-author session is the honest editor usability test |
| T110 | C → I | crpg-edit, then crpg-godot | T101, T108, M6 | Rules editor (D28l; was "do not build" in spec Phase 6): create a ruleset from a template as well as override one per campaign. Design from T101; split per crate at contract time |

### M9 — AI (spec Phase 9)

| Id | Kind | Crate | Notes |
|---|---|---|---|
| T080 | C → I | crpg-ai | Utility scorer with data-driven weights (§19.2 #20) |
| T081 | C → I, S | crpg-data | AI profiles as data (schema change) |
| T082 | C → I | crpg-ai | Behaviour trees for schedules |
| T083 | C → I | crpg-ai | Party AI |
| T084 | C → I | crpg-ai, then crpg-cli | Encounter dry-run simulator (§19.2 #23) and its CLI wrapper |
| T112 | C → I | crpg-testkit, then crpg-cli | Automated module playtester (D28m): an agent or bot plays a module headlessly to its end and reports soft-locks, unreachable quests and unwinnable fights, building on T075 and T084 |

### M10 — Multiplayer hardening (spec Phase 10)

| Id | Kind | Crate | Notes |
|---|---|---|---|
| T085 | A, then C → I | crpg-net, then crpg-server | Privileged GM/admin control protocol (D03, separate fail-closed protocol), live-edit conflicts |
| T086 | C → I | crpg-server | Party management |
| T087 | C → I | crpg-godot / tools | Multi-client test launcher with network-condition simulation (§19.2 #24) |
| T088 | C → I | crpg-server / crpg-cli | Admin tooling |
| T089 | C → I, S | CI | Public Windows/MSVC and Linux/GNU dedicated-server release builds. H-release |
| T090 | G | docs | Operator port-forwarding guide (D05). UPnP/IGD only by later decision |
| T106 | R | OpenCode researcher | Before M10's contracts | Hosting friction for co-op players: relays, NAT traversal, Steam networking and their cost and dependencies, since the spec requires port forwarding at first. Feeds a decision, not code |
| — | H | — | Record "no multiplayer host migration" (D18) as an ADR |

### M11 — PF2e (spec Phase 11; its own sub-roadmap)

| Id | Kind | Notes |
|---|---|---|
| — | H-legal | ORC compliance review first. Nothing below starts without it |
| T091 | A | PF2e sub-roadmap ADR: action economy, conditions, levels 1–5 and four classes, expressed without kernel changes. A required kernel change is an abstraction-test failure and goes back to the Architect |
| T092+ | G, batched | Class/feat/spell content in `rulesets/pf2e/` through the `crpgc validate` loop, with rules-suite cases per batch |

### M12 — Modding, packaging, distribution (spec Phase 12)

| Id | Kind | Notes |
|---|---|---|
| — | H | Decide E023 (native loading, ABI, signing trust root) or keep deferring it |
| T107 | R | Where module authors share work today (Nexus, mod.io, Steam Workshop, community hubs) and what each requires of a package, and how several mods that change the same content combine (load order, conflicts, patches); feeds T093's format and signing design and T094's resolution rules. Before T093's contract |
| T093 | C → I | `.crpg` packaging with hashing and signing (§19.2 #22), `crpgc pack`, malicious-archive tests |
| T094 | C → I | Campaign publishing and dependency resolution |
| T095 | A | Third-party server extension story (WASM only if needed) |

### M13 — Polish, performance, platforms (ongoing)

- Turn D06 baselines into gates per target.
- Bridge LOD.
- Platform polish.
- Filed as measured needs, not up front.

---

## 4. Waves (what can run at once)

A wave starts when its prerequisites merge, not on a date. "Spec" is the one
spec/architect slot; "Impl" is the two implementer slots.

| Wave | Impl slots | Spec slot | H gates in the wave |
|---|---|---|---|
| **1 (now)** | T022, T029b | T038 contract; then T058 contract | D27 batch; approve the T038 and T058 contracts |
| **2** | T023 (after its contract), T038 or T058 | T023 contract (after the T022 API is on branch), T043, T052 | Approve the T023 contract (S); T029b/T022 merge review |
| **3** | T023b, T039, T058/T059, T052 | T024, T027b | Golden review for T052 if hashes move |
| **4** | T024, T043, T053 | T025a, T034 (movement ADR); M6-R (T099–T102) alongside, needing no build slot | Accept the movement ADR; accept the T101 authoring UX ADR; H-proto |
| **5** | T025a, T027b, T035, T054 | T036, T026p, T042, T040 | Approve the nav dependency (D27c) |
| **6** | T036 (S), T025b, T027c, T042 | T037, T041, T045 (bridge ADR) | H-golden for movement |
| **7** | T026p (S), T037, T040 (S), T056 | T046, T047 | Accept the bridge ADR; godot pin (D27d) |
| **8** | T041 (M4 exit), T046, T047 (S) | M5/M6 contracts | **M4 exit review**; H-unsafe |
| **9+** | M5, M5′ and M6 packages as their contracts clear | ahead by one wave | H-play, H-author |
| Demo-first (user, 2026-11-01) | T027b, T046, T045, T047, T048, cut-down T051 | — | ahead of movement, nav and the rest of M4 |
| later | M7 → M13 in milestone order | — | MVP sign-off, H-legal, H-release |

Filler for an idle implementer slot: T044 workloads, T042, T075, and per-crate
documentation catch-up.

---

## 5. Cross-cutting tracks

| Track | Kind | Owner | Notes |
|---|---|---|---|
| Bookkeeping after each merge | G | docs | BACKLOG row, `docs/PROJECT_STATE.md`, `AGENTS.md` note, throughput line |
| Merge queue | H | repo settings | Workflow plan §7 Stage 4. Catches pass-alone/fail-together branches once two implementers run |
| Windows self-hosted runner | H | infrastructure | Slow layer (goldens, perf, product builds, smoke). S001 rule: never `pull_request`-triggered |
| Data loader caps / D0 filesystem proposal | H then C → I | crpg-data | Independent. The proposal is not approved by this plan |
| Throughput and cost | G | `tasks/BACKLOG.md` | Workflow plan §13 |

---

## 6. Completion

The project is complete for this plan when M12's packages are merged with both
native gates green. Phase 13 is open-ended and has no completion line.

The MVP sign-off at the end of M7 is the milestone to measure progress
against. Spec §0.3's honest-timeline warning applies: M5, M6 and M11 are where
estimates slip.

---

## Agent log

- 2026-10-01 (UTC) · claude-code + implementation plan · Laid out the delegated path from the post-PR #21 frontier to Phase 12, with work-package kinds, waves, concurrency limits and the human gates the workflow plan keeps human; merge delegation is a proposal pending the user's decision, not an approval.
- 2026-10-04 (UTC) · claude-code + D27 recorded · Appended the user's D27 answers under §2 so delegated agents see that merge delegation was declined and which dependencies are pre-approved.
- 2026-10-16 (UTC) · claude-code + agent-team plan · Appended a §1.3 pointer to the proposed `docs/AGENT_TEAM_PLAN.md`, so delegated agents see which sections it would replace and that nothing changes until the user answers D28.
- 2026-10-16 (UTC) · claude-code + D28 adopted · Appended the adoption under §1.3 so delegated agents follow the agent-team plan's routing and dispatch instead of §§1.3–1.4.
- 2026-10-16 (UTC) · claude-code + D28j · Added M6-R, an authoring UX research stage (T099–T103) that runs alongside M4 and must close before any M6 contract, because agent and human usability of the editor had no check before the end of M6. T059 now waits on its ADR.
- 2026-10-16 (UTC) · claude-code + D28k · Added the other human-facing stages the user approved: an event-authoring angle in T099 with T053 waiting on the T101 draft, player UX (T104) and asset sourcing (T105) before their M5 contracts, and hosting (T106) and distribution (T107) research placeholders.
- 2026-10-16 (UTC) · claude-code + D28l · Made rule-defining an authoring task and both time modes a design input: T099 gains ruleset and pause/mode angles, T108 (kernel range and time model) gates T034, T109 is a third ruleset family, and T110 places the rules editor after M6.
- 2026-10-16 (UTC) · claude-code + D28m · Added the four further gaps the user approved: a custom-content angle in T099 and T101, ruleset-driven player UI in T104 and T108 (gating T051), module updates versus player saves (T111), mod combination in T107, and an automated module playtester (T112).
- 2026-10-21 (UTC) · opencode-go/muse-spark-1.3-contributor + S12-docs · Re-scoped T109 to data-only after T136/T137 and listed the ten ADR-0029 follow-on contract packages (T134–T143); no contract approved.
- 2026-11-01 (UTC) · opencode-go/muse-spark-1.3-contributor + S28-bookkeeping · Added the user-ordered demo-first row above the later row (T027b, T046, T045, T047, T048, cut-down T051 ahead of movement, nav and the rest of M4).
- 2026-11-01 (UTC) · opencode-go/muse-spark-1.3-contributor + S29-bookkeeping · Pointed T045/T047 at `apps/client`, split T047a/T047c out of T047, and noted the cut-down T051 has no T104/T108 prerequisite.
- 2026-11-08 (UTC) · claude-code/haiku-5.5 (bookkeeper) + S44-bookkeeping · Marked T034 done with ADR-0036 Accepted, added T035v, T148 and T149 to §3 4C, and added T148 to T036's and T140 to T026p's prerequisites, so the plan matches the session 44 contracts.
- 2026-11-09 (UTC) · opencode-go/deepseek-v4.1-flash + S46-bookkeeping · Added the T036c → T149b and T149a → T149b prerequisites on the T149 row and T036c → T037 on the T037 row, so the plan carries the session 46 contract split.
- 2026-11-15 (UTC) · claude-code/claude-haiku-5-5 (bookkeeper) + S59-bookkeeping · Noted on the T037 row that D60 splits it into T037a–e and that T037e exists as the `crpg-testkit` part, so the plan matches the approved contract.
- 2026-11-15 (UTC) · opencode-go/deepseek-v4.1-flash + S60-bookkeeping · Added T150 and T151 beside T037, recorded T037a done on the session 60 batch with T037b next and the T056 contract with its D62 answers and split, so the plan matches the session's filed work.
- 2026-11-17 (UTC) · opencode-go/muse-spark-1.3-contributor + S71-bookkeeping · Split T025b into T025b-i and T025b-q (quic side depends on the host side) with the D68a `blake3` edge, and added the T154a–d run-loop rows beside T150/T151, so the plan matches the approved contracts and the batch state.
- 2026-11-19 (UTC) · opencode-go/muse-spark-1.3-contributor + S80-t040-edits · Changed the T040 row's prerequisites to T153, T150c and T154d and appended the T040a–c parts note, so the plan records the D70 approval.
- 2026-11-19 (UTC) · opencode-go/muse-spark-1.3-contributor + S81-d71-d72-record · Recorded the D71/D72 approvals on the T041 and T100 rows (T041a–e parts and T041d prerequisites; scripted `crpgc play` with `run` kept as a health check, parts T100a/b).
- 2026-11-21 (UTC) · claude-code/opus-5.5 (architect) + T026c · Re-cut the M5 movement rows into T050a, T050b (S) and T049a for the walk demo and marked T026 deferred, so the plan matches the new contracts and D77.
- 2026-11-22 (UTC) · claude-code/opus-5.5 (architect) + T156c · Added the T156 combat-demo rows (T156a core AI open, T156b S-set shell and default scene, T156c click and feedback in GDScript), so the plan carries the new contract and its D78 questions.
- 2026-11-30 (UTC) · claude-code/opus-5.5 (manager) + M4 exit Q2 · Gave T070 the campaign-wide save/load breadth that gate 10 never built, as the user chose at the M4 exit.
- 2026-12-02 (UTC) · opencode-go/muse-spark-1.3-contributor + S120-books · Split the T053 row into T053a (`crpg-data`, S) → T053b (`crpg-script`) ordered after T167, added the T168 host row before T068, and pointed the T103 row at `crpg-data` (T103a) and `crpg-edit`, per the three contracts.
