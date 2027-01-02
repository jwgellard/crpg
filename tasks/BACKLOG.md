# Task backlog

The index of every numbered task. Derived from `docs/CRPG_ENGINE_SPEC.md` §24
(the first eighteen tasks) and §19.1 (the small backlog). One line per task;
detail lives in `tasks/TNNN.md`. Task files distinguish specification readiness
from implementation readiness; a specified successor may still await source
prerequisites. See [the current specification index](SPECIFICATION-READINESS.md).

Status: `done` · `on branch` · `in progress` · `next` · `open` · `blocked` · `human` (needs a
person, not an agent).

`done` means merged to `master`. **`on branch` means the work is finished and
green but not merged** — the Merged column names the branch instead of a date.
Recording finished-but-unmerged work as `done` with a merge date is how the
backlog and `docs/PROJECT_STATE.md` came to disagree with git.

Numbering: spec §24 calls the spikes T1–T3 and the build tasks T4–T18. Task
files are zero-padded (`T004.md`). A letter suffix means the spec's single task
was split into independently reviewable pieces — the split is recorded in the
ADR that motivated it.

---

## Phase 0 — Feasibility spikes

| Task | Status | Merged | Summary |
|---|---|---|---|
| T001 | done | 2026-09-03 | GDExtension rendering spike — go, ADR-0003 |
| T002 | done | 2026-09-03 | QUIC movement spike — conditional go, ADR-0004 |
| T002b | done | 2026-09-04 | T2's NAT leg — confirmed failure, cause attributed |
| T003 | done | 2026-09-03 | Lua sandbox spike — go, ADR-0005 |

## Phase 1 — Core skeleton and test harness

| Task | Status | Merged | Summary |
|---|---|---|---|
| T004 | done | 2026-09-03 | Workspace, 15 stub crates, CI on Linux + Windows; retrospective record [T004](T004.md) (2026-09-30, T032) |
| T005 | done | 2026-09-03 | Dependency-direction lint |
| T005b | done | 2026-09-03 | Determinism lint |
| T005c | done | 2026-09-04 | `deny.toml` + `cargo deny` in CI; narrow CI to `push: master` |
| T006a | done | 2026-09-04 | `CoreError`, `EntityId`, `GenerationalArena<T>` |
| — | done | 2026-09-04 | Review 1 follow-up: arena guard hole, lint gaps, lint self-tests in CI |
| — | done | 2026-09-04 | Review 2 follow-up: arena exhaustion boundary, lint blind spots, CI `--locked`, licences |
| T006b | done | 2026-09-05 | `Fx16_16` fixed point: saturating integer arithmetic, floor division, exact decimal display/parse, raw-integer serde |
| T006c | done | 2026-09-05 | `DeterministicRng`, PCG32 with named sub-streams |
| T006d | done | 2026-09-05 | `Tick`, `RoundCount`, `Ulid` |
| T006e | done | 2026-09-05 | `Interner`, `StatId`, `TagId` |
| T007 | done | 2026-09-06 | `crpg-sim`: `World` (with `EventQueue<SimEvent>`), `ComponentStore<T>`, spawn/despawn/query, `Timeline` container; generic event substrate per ADR-0008 (scoped core exception, see ADR) |
| T008a | done | 2026-09-06 | `state_hash`, fixed-step tick loop, `Timeline` advance rules (`crpg-sim`; scope ADR-0009) |
| T008b | done | 2026-09-06 | Hash-sequence harness + golden convention (`crpg-testkit`; scope ADR-0009) |
| — | done | 2026-09-06 | Review 3 follow-up: sim/core/testkit invariant hardening (finite hash guard, validated Timeline/World/EventQueue loading, truthful Mismatch enum) + ADR-0010/0011 |
| T009a | done | 2026-09-07 | Replay format/playback + genuine original Linux verification preserved; corrected by T009c's target policy |
| T009c | done | 2026-09-07 | Windows-primary/Linux-supported policy + independent native replay goldens (`crpg-testkit`; ADR-0012 supersedes only ADR-0009 Decision 3's Linux-only selection); required native Windows/MSVC and genuine WSL Ubuntu Linux/GNU gates passed and final audit complete; see [completion record](T009c.md) |
| T009b | done | 2026-09-07 | Thin `crpgc replay` wrapper (`crpg-cli`): `play_and_verify` over the T9a API, exit codes 0/1/2, provisional caller-owned reference intents, verify-only; real native-golden verification on both ADR-0012 targets |

Reported T009c results on each native target: 19 testkit tests (6 harness +
12 portable replay + 1 golden), 135 workspace tests (134 unit/integration + 1 doctest),
and 65 lint self-tests. Full required-gate results and provenance belong to
the [T009c completion record](T009c.md); both tasks merged to `master` on
2026-09-07.

T006a–e are spec §24's single T6, split per ADR-0006. T006a established
`Cargo.toml`, the module layout and `crpg-core/AGENTS.md`; T006b-T006e are
merged. T006e finishes the planned core primitives.

## Security hardening

From the security review, not spec §24. Detail lives in `tasks/S001.md`.

| Task | Status | Merged | Summary |
|---|---|---|---|
| S001 | done | 2026-09-17 | Fork-PR guard over `tools/lint/` and workflows, `build.rs` ban, secret scan, self-hosted-runner rule, `yanked = "deny"` (PR #2, all 9 checks green; branch protection human-done; revert PR #3 closed unmerged) |

## Phase 2 — Campaign data format

| Task | Status | Merged | Summary |
|---|---|---|---|
| **T010** | **done** | 2026-09-17 | `crpg-data`: entity/aggregate schemas, package ids, canonical writer, resolver/lock APIs, loader/index, tick-wait event IR |
| **T011a** | **done** | 2026-09-17 | `crpg-data`: deterministic positioned validation, `Diagnostic` model, 15-diagnostic `broken_references` snapshot + `expected.json` manifest (E004 split half) |
| **T011b** | **done** | 2026-09-17 | Thin `crpgc validate` wrapper (`crpg-cli`): read-only traversal, 0/1/2 exits, gate-8 fixture gate over the data-owned manifest (E004 split half) |
| **T012a** | **done** | 2026-09-18 | `crpg-data`: per-type migration chains, in-memory old-campaign loading, Item `v1 → v2` dummy edge, `migration_v1` golden + non-vacuous coverage gate (E004 split half) |
| **T012b** | **done** | 2026-09-18 | Thin `crpgc migrate` wrapper (`crpg-cli`): explicit source-save over the data loader/writer (E004 split half; PR #5) |
| **T013a** | **done** | 2026-09-18 | `crpg-data`: data-owned `explain_object` introspection prerequisite — canonical report, shared reference enumeration, subtree/ordering rules (prerequisite to CLI-only T013; merged PR #7, `e84b13e`) |
| **T013** | **done** | 2026-09-26 | Scaffolding/introspection CLI in `crpg-cli`: `new`/`schema`/`explain`/`fmt`/`lock`/`run` thin wrappers over landed data/harness APIs, five binary suites plus literal LLM acceptance (merged PR #9, `9a6304f`) |

## Phase 3 — Rules kernel

| Task | Status | Merged | Summary |
|---|---|---|---|
| T014 | **done** | 2026-09-26 | `crpg-rules`: stat/modifier kernel — typed stats, data-selected stacking, breakdowns, derived validation, symbolic persistence, kernel hooks; 122-row table, 1024-case properties, boundary coverage (merged PR #11, `18145d4`) |
| T015 | **done** | 2026-09-26 | `crpg-rules`: dice, outcome tables, and resolution — dice-valued stats, `DiceExpr`, roll/DC modifier targets, `BeforeRoll`/`AfterRoll`/`BeforeDamage`/`AfterDamage` hooks (merged PR #13, `76a48da`) |
| T016 | **done** | 2026-09-27 | `rulesets/minimal-d6` + headless combat — authored combat vocabulary, sim adapter/controller with lifecycle/release (ADRs 0013/0014), invariant repair, cross-layer replay with independent native goldens, thin `crpgc replay --campaign` wrapper (merged PR #14, `4686a73`) |
| T017 | **done** | 2026-09-27 | `rulesets/srd-lite` — the abstraction gate: versioned multi-pool/cost/defense/turn/effect vocabulary with migration edges, generalized sim controller (ADR-0016), cross-layer `combat_srd` replay with independent native goldens, CLI `end`-op proof (merged PR #14, `4686a73`) |

## Phase 4 — Server and networking

| Task | Status | Merged | Summary |
|---|---|---|---|
| T018 | done | 2026-09-28 | `crpg-net` lane-0 combat protocol, bounded postcard codec, simulated transport and conformance (T018a/b/c; PR #16, implementation `2fc54b7`, merge `bc54896`; 75 net tests per native target). Phase 4 host/QUIC/movement/reconnect remains open; follow-on queue: POST-T018.md. |
| T019 | done | 2026-09-29 | `crpg-sim` same-pool affordability repair; 11-test public regression, unchanged replay/goldens, dual-native green (PR #17, implementation `56931eb`, merge `f3d1560`); see [T019](T019.md) |
| T020 | done | 2026-09-30 | `crpg-sim` opt-in authoritative history: `HistoryWorld`, bounded read/ack journal, full-wrapper `history_hash`, per-target `history_v1` goldens (ADR-0017; PR #18, implementation `ea681c6`, merge `a991fe9`); dual-native verified per its completion record. Golden review closed and ADR-0017 accepted (D19); see [T020](T020.md) |
| T021 | done | 2026-09-30 | `crpg-net` explicit v2 event protocol beside frozen v1 (`protocol_v2`/`codec_v2`/`projection_v2`, `events_v2` suite; ADR-0019; PR #18, implementation `e25d0fd`, merge `a991fe9`). Retrospective completion record added from PR #18 dual-OS CI; ADR-0019 accepted (D19); see [T021](T021.md) |
| T022 | done | 2026-10-04 | `crpg-server` host capture/checkpoint slice (ADR-0022, D20): 31-case `host_capture` suite; four contract readings flagged in the completion record (view health bound 3, oldest-first retry eviction, outcome text from the journaled event, no staged reply for unreserved rejections) (PR #23, merge `9157250`; CI green on Windows/MSVC and Linux/GNU); see [T022](T022.md) |
| T023s | done | 2026-10-04 | `crpg-net-quic` setup in two steps (S001 guard): ALLOWED row `{crpg-net}`, I/O-crate manifest ban with 81 lint self-tests and ADR-0024 (PR #25), then the empty stub crate (PR #26); see [T023s](T023s.md) |
| T023 | done | 2026-10-04 | `crpg-net-quic` lane-0 QUIC transport: pinned-certificate TLS 1.3, invitation hello, length-prefixed single-stream framing, bounded queues, ten close codes, v1 limits 64 connections / 60 s idle / 15 s keep-alive; D23 pins, ADR-0025, ADR-0023 addendum; 23 loopback cases incl. impaired relay (PR #26; CI green on Windows/MSVC and Linux/GNU after a Windows relay-timing rig fix); see [T023](T023.md) |
| T023c | done | 2026-10-05 | `crpg-net-quic` tightening-only QUIC flow-control window limits (six fields, v1 unchanged), cases 24–27; C§8.5 case-17 mitigation withdrawn after it failed on Windows (PR #27, merge `efbfdd8`); see [T023c](T023c.md) |
| T023v | done | 2026-10-05 | Vendored quinn-proto 0.11.19 + upstream fix `e556fde` (CONNECTION_CLOSE sent when congestion blocked) under `third_party/` (ADR-0027), CI advisories re-check, case 17 restored, regression case 28 (fails 10/10 unpatched); Windows close-code failure resolved (PR #27, merge `efbfdd8`; Windows green on the PR run and one re-run). Upstream provenance verified 2026-10-06: archive + `e556fde` reproduces the vendored tree byte for byte; see [T023v](T023v.md) |
| T023d | done | 2026-10-06 | `crpg-net-quic`: a refused or `Discard`-closed pending connection now delivers its close when `Closed` is polled at once (release-then-remove, L§3); cases 29–30; negative control 6/6 `TimedOut` (about 10.2 s) with the fix reverted; Linux/GNU gates green (`quic` 30/30 ×5, cases 29–30 20/20, workspace 1,139 passed); Windows/MSVC pending at the PR tip; one PR with T023b, T023d first; see [T023d](T023d.md) Merged in PR #28 (`16f58c8`), CI green on both OSes. |
| T023b | done | 2026-10-06 | `crpg-server` QUIC host adapter (`quic` module, `QuicHost`) over a `crpg-net-quic` path edge (no direct QUIC crates; lock +1 line); ADR-0026 Accepted; invitation credentials (32 bytes, constant-time), one-frame hold, `SessionFenced` fencing, slow-consumer fence, drain-then-unbind, D02 shutdown; 25-case `host_quic` suite incl. T023's five conformance cases and the trace-replay equivalence proof, every A§4 count reproduced; case-9 blocker fixed by T023d (no pump workaround); seven readings approved 2026-10-06; Linux/GNU gates green (`host_quic` 25/25 ×5, workspace 1,164 passed); Windows/MSVC pending at the PR tip; one PR with T023d, T023d first; see [T023b](T023b.md) Merged in PR #28 (`16f58c8`), CI green on both OSes. |
| T024 | implemented, verified, Claude core-reviewed; two-keys tests merged (46 tests, Sonnet 5.5 attempt 7); merged (PR #72, `953d66e`, 2026-10-25) | 2026-10-25 | `crpg-net` snapshot transfer: separate subprotocol (byte 0x81, lane 2), 8 × 4 KiB segments per chunk, byte-level assembly plus a bounded receiver pool with atomic publication and a delivery-cursor cutover gate; 31 test cases; approval D35 (2026-10-24); see [T024](T024.md) |
| T024-tests | merged (PR #72, `953d66e`, 2026-10-25) | 2026-10-25 | `crates/crpg-net/tests/snapshot_transfer_contract.rs`: 46 tests covering the six core-review gaps (notes-3 items 5–10); about 125 scratch mutations, every test killed by at least one; five surviving mutants, all equivalent; `verify_task.py` 10/10. |
| T024-docs | merged (PR #72, `953d66e`, 2026-10-25) | 2026-10-25 | `crpg-net` docs: S§6 decode precedence and S§10.7 cutover barrier in `crates/crpg-net/AGENTS.md` Invariants, the five S§13 traps, ADR-0028 "Host requirements (T024 S§11)" section; opencode-go/beam-free attempt 1, commit `71fcd21` |
| T025a-facts | merged (PR #72, `953d66e`, 2026-10-25) | 2026-10-25 | `tasks/T025a-facts.md`: 274-line fact sheet for the T025a contract; opencode-go/beam-free attempt 1, commit `0962f4e` |
| T024q | in session 28 batch (DeepSeek V4.1 Flash, review 1 test fixes) | — | `crpg-net-quic` transfer channel on the existing ordered stream with an explicit channel selector under ALPN `crpg-lane0/2` (T024 Q3 follow-on) |
| T024h | T024h1 merged (PR #74); T024h2 in session 28 batch (DeepSeek V4.1 Flash; 3 attempts: step limit, then review 1 test fixes) | — | `crpg-server` T024 S§11 sender/host requirements and seamless narrowing (T024 Q5 follow-on) |
| T025a | T025a1 merged (PR #74); T025a2 in session 28 batch (DeepSeek V4.1 Flash, one review fix); follow-up: S§11 decode rows test one fault at a time, add multi-fault rows (T025a1 review 1 finding 2) | — | `crpg-net` reconnect/resync mechanisms; T024 approved (D35), contract can start; D12; fact sheet `tasks/T025a-facts.md` ready |
| T025b-i | done, on the batch mgr/session-62-batch (implementation c317a69, Go Muse Spark; two-keys tests 3be3904, Go DeepSeek V4 Pro; mutant fixes becc82c, free DeepSeek V4.1 Flash: 33 of 40 survivors killed, 5 equivalent, R23 unreachable, P7 a follow-up); PR pending · merged to master (checked 2026-11-30) | — | `crpg-server` `host.rs`: fence, grace, resume, expiry (contract approved D68, user, 2026-11-17); about 280 code + 750 test lines, with a two-keys writer from another lab on cases G3, G4, G6, G7 |
| T025b-q | done, on the batch (implementation Go DeepSeek V4 Pro, two runs; verify PASS session 73; mutant review 67 planted, 25 survived, 11 dismissed; fix round free DeepSeek V4.1 Flash killed 12 of the 14 targeted, R6 unreachable, R14 equivalent); PR pending · merged to master (checked 2026-11-30) | — | `crpg-server` `quic.rs`: the network side, the `blake3` edge (D68a); about 240 code + 600 test lines |
| — | proposed | — | (crpg-server) T025b-i follow-up P7: a test for the Cancel bytes at the resume cap boundary (mutant P7 survived; low) |
| — | proposed | — | (crpg-server) T025b-q follow-up R6: a test that a resume refused as Busy closes with ServerBusy; needs a way to set the host's egress caps from outside host.rs (mutant R6 survived; low) |
| — | superseded by T155 (D76) | — | (crpg-server, crpg-net) resume for protocol v4 (movement) sessions: T155a/T155b/T155c; no resume version carrying lane-1 progress (D76a) |
| T046 | proposed; fold into T046's contract | — | maps the reconnect close codes 5 (new session) and 7 (busy, retry) to client behaviour (D68b) |
| T026p | complete (T026p1–T026p5), on the session 58 batch `mgr/session-58-batch`, PR pending. Commits on the batch: T026p1 (S-set, lane-0 v4): `7d5cdad`, review fix `e28031d`, two-keys suite `76cd27a`; T026p2 (S-set, lane-1 movement): `8b9bfce`, two-keys suite `fa8230a`; T026p3 (H-filter, position filter): `6f0af08`; T026p4 (v4 receiver gate, pool_v4): `1c27fc0`, `9eef13d`, `1d25e25`, review fix `6d05448`; T026p5 (v4 replica and MoveOutbox): `5fb2c2a`, review fix `33dc67f` · merged to master (checked 2026-11-30) | — | `crpg-net` N-LANES-policy/movement acknowledgments; authoritative movement + D13; movement spec scheduled after T024 (D24); first datagram lane applies the T030 patch (D23); waits on T140d (ADR-0036 acceptance note 5); defines protocol v4 (movement); T037 (host movement) and two new follow-ups now carry the rest: a `crpg-net-quic` lane-1 stream and datagram task, and a `crpg-godot` bridge task after T037 |
| T026 | blocked | — | `crpg-godot` external movement prediction; T026p + host movement adapter + E012 |
| T027a | done | 2026-09-30 | `crpg-sim` persisted single-area World identity (`new_in_area`/`area`/`area_of`), `AreaMismatch`, atomic noncombat `transfer_entity`/`transfer_history_entity` (ADR-0020); 11-test suite, legacy bytes/goldens unchanged (PR #20, merge `c1bc6ab`; CI green on Windows/MSVC and Linux/GNU); see [T027a](T027a.md) |
| T027b | merged (PR #76); `IdExhausted` precedence unit test follow-up in session 31 batch | — | `crpg-net` production interest projection; T027a/T021/T024 + D14 |
| T027c | blocked; deferred by the user 2026-11-30 to M10 | — | `crpg-server` authoritative viewer context; exact D03/D14 API + T027b |
| T028 | done | 2026-09-30 | `crpg-sim` shared `validate_action`/`legal_actions` (ADR-0018): single validation path, ULID×EntityId order, EndTurn last, whole-failure 4096 bound; 8-test suite, legacy goldens unchanged (PR #20, merge `c1bc6ab`; CI green on Windows/MSVC and Linux/GNU); see [T028](T028.md) |
| T029a | done | 2026-09-30 | `crpg-data` immutable `ActionSignatureStore` with content-derived `ActionBundleIdentity`, strict bundle reader/writer and bounded `validate_call`/`read_call`/`write_call`; 11-test suite (PR #20, merge `c1bc6ab`; CI green on Windows/MSVC and Linux/GNU); see [T029a](T029a.md) |
| T029b | done | 2026-10-04 | `crpg-script` synchronous trusted bindings (D17, D21): startup validation, staged all-or-nothing dispatch, 18 tests plus 4 doctests (PR #23, merge `9157250`; CI green on Windows/MSVC and Linux/GNU); see [T029b](T029b.md) |
| T038 | done | 2026-10-04 | `crpg-persist` versioned zstd save envelope with S001 input and decompressed caps, and atomic file store (D27b): 34 tests, both format vectors reproduced (PR #23, merge `9157250`; CI green on Windows/MSVC and Linux/GNU); see [T038](T038.md) |
| T039 | done | 2026-10-05 | `crpg-server` host checkpoint save adapter (`save` module over `crpg-persist`), gate 10 active on the T022 fixture authority (1,000-step file save/load continuation, both wire versions), 20 tests (PR #27, merge `efbfdd8`); see [T039](T039.md) |
| T052 | contract approved D69 (user, 2026-11-19); T052 done, on the batch mgr/session-77-batch (d73caac Claude Sonnet implementer attempt 1, 19 tests; 63302bf two-keys suite continuation_contract.rs, Go DeepSeek V4.1 Flash, 18 tests; b678934 Claude reviewer mutant run, 42/45 killed, M05 and M06 equivalent (wait_system's place in stage 2 is unobservable: only it touches the continuation store); 07dc448 fix round A, Go DeepSeek V4.1 Flash, M45 killed (B-9 precedence against PlacementInUse); S-set: user review on the batch PR) | — | T052 (crpg-sim) saved script, dialogue and quest state, with a test-only crpg-server restart part |
| T052b | done, on the batch mgr/session-77-batch (1ffcc46, Go DeepSeek V4.1 Flash attempt 1, 8m43s; test-only, not S-set) | — | T052b (crpg-server) test-only host restart suite crates/crpg-server/tests/host_script_state.rs (tasks/T052.md §"Parts") |
| T167 | contract approved by the user 2026-12-02 | — | `crpg-data` authoring prerequisites (ADR-0038 D1–D3, D5–D7): parts a–g, order a→d (S-set, Claude, serial) then e–g (OpenCode); T167a `5fd0c80` and T167b `0807c56` on branch `task/T167-authoring-data`; fixture campaigns `combat_basic` and `combat_srd` keep `placements/1` (T167d edits `combat_content.rs` and `srd_content.rs`); `dispatch` unchanged, hides step messages; follow-up: `dispatch` may carry the step's own message |
| T053a | done on the batch `mgr/session-121-batch`, awaiting PR | — | `crpg-data` (S-set) event-IR subjects: `Subject` with the explicit `any`, the two trigger subjects (R6, D7's IR half), typed `Check`, the page vocabulary (`quest.set`, `quest.is`), the R4(b) diagnostic `quest_move_not_allowed` and the page-call diagnostic `invalid_action_call` (a call-shape check, not a move judgement); all three move judgements use `Quest::allows_move`; hosts build placement tags with `Placement::effective_tags`; starts once T167's PR (a–g) is merged |
| T053b | contract approved by the user 2026-12-02 | — | `crpg-script` page interpreter: the start-up problem `QuestMoveNeverAllowed` and the run-time refusal, events-before-resumes, D17 slice budgets, waits into T052 continuations; the MVP quest page runs end to end; after T053a, then T168 |
| T168 | contract approved by the user 2026-12-02; T168a–d merged (PR #117, `944256c`) | — | `crpg-server` host task (decided by the user 2026-12-01, Reading 15): builds the `Interpreter` on campaign load, feeds it each tick's events, records its changes in the history; adds the approved edge `crpg-server → crpg-script`; after T053b, before T068; T068 then starts from a game where pages already run |
| T054 | open | — | `crpg-script` dialogue engine and quest state machine: dialogue `quest.set` actions get B-4a's `quest_move_not_allowed` rule (one definition, `Quest::allows_move`) and B-5a's `invalid_action_call` |
| — | proposed | — | (crpg-sim / crpg-server) save schema version and downgrade refusal (spec docs/CRPG_ENGINE_SPEC.md:851; D69a): an older build refuses a newer save, covering creature, movement, continuation, dialogue and quest state together |
| — | proposed | — | (crpg-sim) campaign-level quest store, moving quest progress out of the area's world before a second area is playable (D69b) |
| T040 | T040a merged (PR #100, `bd1e0fd`); T040b done on the batch `mgr/session-91-batch` (`96f421b`, Claude Sonnet implementer attempt 1; erratum T040-E2 for two contract readings, awaiting the user); Claude reviewer mutant run `reviews/T040b/` (`9698afc`, 45 mutants, 24 killed); fix round A (`b0464b0`, Claude implementer) killed 11 of 12 targets, M35 equivalent; accepted: M25 equivalent, M33/M39/M40 not observable from outside the process, M37/M41 unix-only (S10); T040c done (`0ad7494`, Claude implementer attempt 1, `server-artifacts` job); next: the user's S-set review of T040b, T040c and T040-E2 and the Windows Ctrl-C manual check on PR #101; then T041d. · merged to master (checked 2026-11-30) | — | T040 (crpg-server) campaign-built host (see tasks/T040-facts.md) |
| — | superseded by T155 (D76) | — | (crpg-net-quic / crpg-server) a dedicated movement (/3) endpoint: T155b (`bind_movement_resumable`) and T155d (`"movement": true`) |
| — | proposed | — | (crpg-cli) generate the dedicated server's invitation, AI and area files from campaign data with crpgc (T040) |
| — | proposed | — | (crpg-server) native Windows service control: an SCM stop saves without a Ctrl-C wrapper; before T089 (T040, D70a) |
| — | proposed | — | (workspace) bump ctrlc and nix to their newer releases through review (T040, D70a) |
| — | proposed | — | (repo settings) require both server-artifacts check contexts in the master ruleset once T040c has run green on master, as T047c's C7 did for client (T040) |
| T041 | contract approved D71 (user, 2026-11-19); parts T041a → T041b → T041c (crpg-testkit), T041d (crpg-server, after T040b); T041a done, on the batch mgr/session-77-batch (f35dafe, Go DeepSeek V4 Pro attempt 1; Claude mutant run 10f609e on task/T041a-i1, 113 mutants, kept off the batch; fix round A 34cf3a4, Go DeepSeek V4.1 Flash, 27/27 claimed kills confirmed; fix round B 909d309, free DeepSeek V4.1 Flash, hit its step cap, committed by the manager, 27/28; survivor P17 (Walk ignores the moving flag) carried to T041b); T041b done, on the batch (f9eefae, Go DeepSeek V4.1 Flash attempt 1, 11 min; mutant run 33b1bea on task/T041b-i1, 42 mutants: 16 killed by desync alone, 39/42 with headless_harness, S07/R04/R06 equivalent per T041a fix B, kept off the batch); T041c done, on the batch (282a636, Go DeepSeek V4.1 Flash attempt 1, 21 min; mutant run d143a20 on task/T041c-i1, 19/20 killed, R3 equivalent: HistoryWorld::perform_action validates in a cloned world and refuses with the same code and last_combat_error, kept off the batch); T041d done, on the batch mgr/session-92-batch (31beec0, Claude Sonnet 5.5 implementer attempt 1, verify PASS first time, free and Go tiers out of quota; erratum T041-E1: B-29's t is loop time, after T040-E2; mutant run 17b693b on task/T041d-i1, 10 rows, 9 killed, K6 (save skipped on quit) survived because setup's own save still loaded; erratum T041-E2 and manager fix round A 2838c76 kill K6, verify PASS); Linux five-run leg done in session 93: five consecutive green `dedicated_smoke` runs on WSL Ubuntu 24.04 / rustc 1.98.0 at `3bd3fa3`, none retried (test times 0.59, 0.56, 1.57, 11.29, 0.58 s) | — | T041 (crpg-testkit) scripted headless clients, 5,000-tick loss/jitter desync, two-client identical visible state, gate 13 dedicated smoke |
| T041e | = T155e (D76); done on `mgr/session-95-batch` (see T155) | — | (crpg-server tests) movement over the dedicated server: built as T155e after T155d |
| T155 | contract approved D76 (user, 2026-11-21); T155a and T155b merged (PR #102, `8d5e7bb`); T155c and T155d done on `mgr/session-95-batch` (Claude Sonnet, verify PASS first time, Claude mutant runs + fix rounds; T155d reviewed and approved by the user, session 96); T155e (= T041e) done on the same batch (`c2e1124`, Claude Sonnet implementer attempt 1, verify PASS first time; Claude reviewer ready-for-pr, its three plants all fail G2; erratum T155-E1; Linux five-run leg green on WSL Ubuntu 24.04 / rustc 1.98.0 at `a569915`, 0.56–0.59 s); all five parts done, PR #103 | — | T155 (crpg-server, crpg-net-quic) reconnect for movement sessions and the dedicated movement endpoint (tasks/T155.md) |
| T050 | contract approved D77 (user, 2026-11-22; all (a)); `tasks/T050.md`, Opus architect T026c attempts 1–2, Sonnet contract review (fix, 8 items, all fixed); split T050a → (T050b S-set ∥ T049a) | — | click-to-move in the Godot client: real-time v4 open, `controlled()`, `render_positions()`, `campaigns/demo/walk`, `Walk.tscn` |
| T050a | done on `mgr/session-97-batch`, PR #104 open: Claude Sonnet implementer `d5baaf8` (first attempt); Claude reviewer mutant run 22/28 (`reviews/T050a/`); test-only fix round A by free DeepSeek V4.1 Flash (first attempt) killed A06, A12 and A23; the other survivors are equivalent or unreachable | — | `crpg-godot` core: real-time v4 open, `controlled()`, unsmoothed `render_positions()`, walk campaign (brief `.agents/briefs/T050a.md`) |
| T050b | done on `mgr/session-97-batch`, PR #104 open, **waiting for the user's H-review (S-set)**: Claude Sonnet implementer (first attempt), manager fixed cp1252 middle dots; erratum T050-E1 (WK5 waits for the drawn position); engine gates and `walk.gd` exit 0, its control exit 3 | — | three `CrpgSession` functions, `Walk.tscn`, `Walk.gd`, `tests/walk.gd` WK1–WK10 |
| T049a | done on `mgr/session-97-batch`, PR #104 open: free DeepSeek V4.1 Flash draft cut by `quota` before commit, Claude Sonnet implementer checked it and changed nothing; Claude reviewer mutant run 28/32, 4 equivalent (`reviews/T049a/`) | — | `crpg-godot` core `smooth.rs`: 100 ms interpolation behind `render_positions()` (`tasks/T049.md`, D77c) |
| T156 | built 2026-11-22 on `mgr/session-99-batch` (T156a+b+c); contract `tasks/T156.md`; approved 2026-11-22 (D78 all (a), `tasks/DECISIONS-D78.md`) | — | combat demo v1 in the Godot client: the server AI plays the enemy, click to attack, bars, numbers, flash. Split: T156a ∥ T156c, then T156b (S-set) |
| T156a | done on the batch (Claude implementer after all OpenCode refused on quota; mutant run 23/35, fix A killed the 5 real survivors) | — | `crpg-godot` core: `open_v4_ai`, `ServerAiHook` over `Host::drive_ai`, `AiPacer`, `ai_sides`, tests A1–A9; the `crpg-godot → crpg-ai` edge (D78a). Route: O1 OpenCode, Claude mutant review |
| T156b | done on the batch (Claude implementer; S-set H-review: the user played it, 2026-11-22) | — | `crpg-godot` shell `open_v4_ai` + `Main.gd` opens the AI session + `tests/enemy_ai.gd` E1–E4. S-set: the user's H-review. Route: Claude Sonnet |
| T156c | done on the batch (Claude implementer) | — | `apps/client`: `Pick.gd`, `Feedback.gd`, two `Main.tscn` nodes, `tests/combat.gd` P1–P6, F1–F8, L1–L4. Route: Claude Sonnet |
| — | done by T164 (PR #107) | — | (.github/workflows) run `enemy_ai.gd` and `combat.gd` in the `client` CI job (T156; S-set) |
| — | proposed | — | (crpg-godot) retire the peer NPC driver (`NpcHook`, `choose_npc`) once every scene opens a server-AI session (T156) |
| T157 | built 2026-11-28 on `mgr/session-101-batch` (T157a–g); contract `tasks/T157.md` (revision 5, errata E1, E2); approved (D79, D80) | — | walk then fight: sides, engage by proximity or click, the turn-based switch, the movement readout, the `Adventure.tscn` demo. S-set parts a, b, c, f: the user's H-review, 2026-11-28 |
| T157a | done on the batch (Claude implementer; Claude mutant run, fix A killed M07; erratum E1) | — | `crpg-sim` sides: faction, `Side`, `side_of`, `opposed`, `fight_is_live`. S-set |
| T157b | done on the batch (Claude implementer) | — | encounter `engage`: tagged triggers, `proximity` only, schema pins. S-set |
| T157c | done on the batch (Claude implementer; Claude mutant run 30 rows, fix A on free DeepSeek killed M07, M08, M30) | — | engagement rules, `engagement_due`, `set_route` head predicate. S-set |
| T157d | done on the batch (OpenCode free DeepSeek) | — | `crpg-server` host gates on `fight_is_live`, engagement in advance, lane-1 head predicate |
| T157e | done on the batch (Claude implementer; Claude mutant run, fix A on Go DeepSeek; docs on Go Muse Spark) | — | `crpg-godot` core `open_v4_walk`, `request_mode`, movement columns; campaign `campaigns/demo/adventure` |
| T157f | done on the batch (Claude implementer) | — | `crpg-godot` shell funcs `open_v4_walk`, `request_mode`, `movement`, `movement_max`; `tests/adventure_session.gd`. S-set |
| T157g | done on the batch (Claude implementer; erratum E2) | — | `apps/client` `Adventure.tscn`, `Adventure.gd`, `tests/adventure.gd` AD1–AD9 |
| T158 | proposed | T157 | ruleset-default engage trigger; must keep `fight_is_live` in `engagement_due` and test it (T157c M21 is equivalent only while `proximity` is the one kind) |
| T159–T162 | proposed | T157 | further engage trigger kinds: sight, script, dialogue, ambush (`tasks/T157.md`) |
| T163 | done on mgr/session-105-batch, PR #107 open (Go DeepSeek V4.1 Flash attempt 1, verify PASS first time, 17m40s; free DeepSeek quota and free Muse Spark model refusals first; both hand mutants failed) | — | (apps/client) Adventure demo polish: "Exploring"/"Fight" mode line, no "Waiting..." while walking (CombatHud waiting_needs_turn), Adventure.tscn the default scene; H21, AD11 (tasks/T163.md) |
| T164 | done on mgr/session-105-batch, PR #107 open, **waiting for the user's H-review (S-set)** (Claude Sonnet implementer attempt 1, verify PASS first time, 43k subagent tokens, 10 min) | — | (.github/workflows) every client engine gate and its missing-campaign control in the client CI job; campaigns/demo/adventure in the slice artifact (tasks/T164.md) |
| T165a | merged in PR #108 (`d3b99ed`), merge `221b576` (Go DeepSeek V4.1 Flash; mutant run 27/40, fix A) | — | (crpg-server) host fight mode: `HostSettings.fight_mode`, `engaged`, `ai_due`, `legal_orders`; ADR-0029 Amendment 2 (tasks/T165.md) |
| T165b | merged in PR #108 (`d3b99ed`), merge `00598b0` (Go DeepSeek V4.1 Flash; attempt 1 hit the step cap before its docs; mutant run 20/30, fix A) | — | (crpg-godot) bridge core: `open_v4_walk_rt`, `NpcDriver::ServerAiAnyMode`, `ServerAiHook::any_mode`, merged orders, `option_actors` (tasks/T165.md) |
| T165c | merged in PR #108 (`d3b99ed`), merge `3cb151d`, S-set, H-reviewed by the user (Claude Sonnet implementer, 63k subagent tokens, 6 min) | — | (crpg-godot shell) `CrpgSession.open_v4_walk_rt`, `CrpgView.option_actors` (tasks/T165.md) |
| T165d | merged in PR #108 (`d3b99ed`), merge `3cb151d` (Go DeepSeek V4.1 Flash) | — | (apps/client) `AdventureRt.tscn`: the adventure with an enemy that fights in real time; F-rt-ai done (tasks/T165.md) |
| — | proposed | — | F-leave-fight: the player switches a live turn-based fight back to real time (T165) |
| — | proposed | — | F-rt-hud: project "the fight has started" to clients so a real-time fight's mode line reads "Fight"; HUD option rows name their hero (T165) |
| — | proposed | — | F-rt-pause: a pause key in AdventureRt.tscn (pause and give orders) (T165) |
| — | proposed | — | F-rt-first-strike: an order on an enemy from outside the trigger distance wakes its AI (T165) |
| — | covered by T166 (PR #109) | — | F-rt-approach: clicking an enemy out of reach walks the hero there, then strikes (T166, the user's request 2026-11-29) (T165) |
| — | proposed | — | F-rt-stop: a lane-0 Stop body, so the player can cancel an order (T165) |
| — | proposed | — | F-ai-hook-home: ServerAiHook and AiPacer move into crpg-server, so the dedicated and embedded hosts pace alike (T165) |
| — | proposed | — | F-rt-toggle: D81c (b), a key in Adventure.tscn that switches the fight mode (T165) |
| — | proposed | — | F-ci-gates-rt: adventure_rt_session.gd and adventure_rt.gd in the client CI job (S-set) (T165) |
| — | proposed | — | F-rt-remote-orders: an option list for remote clients in either mode (T165) |
| T166a | in PR #109, merge `b1fa9d4` (Go DeepSeek V4.1 Flash) | — | (crpg-ai) private `walk`, `approach_destination` (tasks/T166.md) |
| T166b | in PR #109, merges `a9d2541`, `405d6f0` (Go DeepSeek V4.1 Flash; attempt 1 hit the step cap; mutant run 23/40, fix A with the B-4 (b) amendment) | — | (crpg-server) real-time walk into reach: `ApproachIntent`, `approach_orders`, `approach`, the approach step in `advance` (tasks/T166.md) |
| T166c | in PR #109, merge `bedfd56` (Go DeepSeek V4.1 Flash) | — | (crpg-godot) `read_orders` appends `approach_orders` (tasks/T166.md) |
| T166d | in PR #109, merge `3e291d3` (Go DeepSeek V4.1 Flash) | — | (apps/client) engine gate `adventure_rt_approach.gd` (tasks/T166.md) |
| T166e | in PR #109, merge `1417913` (Go DeepSeek V4.1 Flash; mutant run 22/34, fix A, fix B: M08, M10, M11 equivalent) | — | (crpg-server) turn-based walk into reach: `approach_intents`, one paid move then the strike (tasks/T166.md) |
| T166f | in PR #109, merge `2042312` (Go DeepSeek V4.1 Flash) | — | (crpg-godot) `read_walk` appends `approach_intents`; `LiveV4.walk` (tasks/T166.md) |
| T166g | in PR #109, merge `6b2c7e3` (Go DeepSeek V4.1 Flash) | — | (apps/client) engine gate `adventure_approach.gd` (tasks/T166.md) |
| T166h | stopped, no code (premise wrong: the host obeys D82b (a); the refusal was AD7's second End turn against a one-revision stale options list; Claude implementer Sonnet 5.5) | — | (crpg-server) investigation of the AD7 refusal (tasks/T166.md) |
| T166i | done, merged PR #111 (`43dfe87`; `e18ef6d`, `8bda84b`; Claude implementer Sonnet 5.5, verify PASS) | — | (crpg-godot) `ClientV4::step_on_head` withdraws the old head's options in the same rebuild that moves the head |
| — | proposed | — | F-approach-carry: D82b (c), a turn-based walk-up intent kept across turns (T166) |
| — | proposed | — | F-approach-preview: the turn-based path and reach preview in the client (ADR-0036 G3's display hints) (T166) |
| — | proposed | — | F-approach-label: a distinct label or HUD mark for a walk-up option ("Walk to and strike") (T166) |
| — | proposed | — | F-approach-save: a real-time approach that survives a save and restore (T166) |
| — | proposed | — | F-approach-follow-in-reach: an order first given in reach also chases (T166) |
| — | proposed | — | F-ci-gates-approach: adventure_rt_approach.gd and adventure_approach.gd in the client CI job (S-set) (T166) |
| — | done by T164 (PR #107) | — | (.github/workflows) run `adventure_session.gd` and `adventure.gd` in the `client` CI job with the other engine gates (T157; S-set) |
| — | proposed | — | (crpg-server) the server derives AI sides from campaign data, so hosts (the Godot bridge included) pass no `crpg_ai::Sides`; then drop `ai_sides` from `crpg-godot` (D78a, the user's long-term choice) |
| T026 | deferred (D77e, user 2026-11-22) until the client joins a server over the network | — | own-movement prediction; `tasks/T026.md` revision lists what it still needs |
| — | proposed | — | (crpg-server) make `"movement": true` the dedicated server default once terminal play and the scripted test clients speak `/3` (D76c) |
| — | proposed | — | (crpg-net-quic) T155b mutant M22: an `open_bi` failure after the resume answer maps to `ConnectError::Handshake`, not `lost_error`; needs a server close between answer and stream-2 open (low, racy) |
| — | proposed | — | (crpg-testkit) lane-1 mirror for T041 D4: exactly-once moves against an independent authority in real time (low) |
| T100 | contract approved D72 (user, 2026-11-19); T100a done, on the batch mgr/session-77-batch (92bcb01, Go DeepSeek V4 Pro attempt 1; Claude Sonnet review; fix round c286923, Go DeepSeek V4 Pro); T100b done, on the batch mgr/session-77-batch (f42a6d6, Go run attempt 1; Claude Sonnet review; fix round A f2fd486, Go, accepted on the manager's read of items 1–8); baseline run (session 86–87) stopped at 33/50 runs by a low-memory reap (campaign-extend, -small, -medium done; campaign-large 3/10; ruleset-small 0/10); five campaign-extend rc=1 runs were infrastructure (four OpenCode "Failed to execute statement" at one moment under --par 3, one HTTP 500): re-run campaign-extend, campaign-large and ruleset-small, then score; the baseline unblocks T101; baseline 50 runs done and re-scored under T100-E1 (T100c); erratum T100-E2 (D73a (b): a run whose last log line is the service's own fault is excluded) implemented as T100d (free DeepSeek V4.1 Flash, attempt 1); re-score under T100-E2 gave identical bytes (0 runs excluded, because session 86's faulted runs had been re-run); erratum T100-E3 (D74 Q4 (a): held-out brief `campaign-story`) implemented as T100e (free DeepSeek V4.1 Flash, attempt 1); next: the 10 `campaign-story` baseline runs at `--par 2` with nothing else running; D75 answered (a): erratum T100-E4 (a Go quota error on any log line excludes the run), brief .agents/briefs/T100f.md on slot 4 branch task/T100f-i1, T100f done on the batch mgr/session-92-batch (`ba82b0f`, Claude Sonnet implementer attempt 1 after free Muse Spark `model`, free DeepSeek `quota` and Go DeepSeek `quota`; verify PASS first time); baseline re-scored under T100-E4 in session 93: only the two DeepSeek V4 Pro `campaign-story` runs changed (now excluded; old scores kept as `scores.pre-T100f.json`); next: the `campaign-story` re-runs after the Go reset | — | T100 (see tasks/T100-facts.md) |
| T101 | ADR-0038 *Proposed* and `tasks/T101.md` (Opus architect); D74 answered (all five as recommended); T102 prototype done (`docs/research/T102/`, Beam, attempt 1, 8 ambiguity findings in its README); next: the user's T102 walkthrough (H-proto), then ADR acceptance, then T103/T059 contracts | — | T101 (see tasks/T101-facts.md) |
| T103 | contract approved by the user 2026-12-02; T103b done on the batch `mgr/session-121-batch` | — | Authoring intent layer, crates `crpg-data` (T103a) and `crpg-edit`, none S-set: parts a–g, order b now, a after T167's PR, c after a, b and T053a, then d→g; recipes for `prop`; placement `set`/`remove` write overrides (Reading 9); `set` of `/name`, `/tags`, `/slug` or `/_note` on a placement edits the placement's own field; C4 and forms read `x-ref-kinds` (a `["pool"]` picker lists the owning ruleset's pool templates); the `on` tag picker offers only tags the campaign carries, and `any` as the explicit "anything dies" choice |

## Phase 6 — Editor

| Task | Status | Merged | Summary |
|---|---|---|---|
| T058a | done | 2026-10-04 | `crpg-data` public RFC 6901 pointer edit (`edit_document`, `pointer_tokens`) and in-memory structural index rebuild (`campaign_index`), 32 tests, fixture equivalence with the loader; §6 erratum approved by the user (PR #24; CI green on Windows/MSVC and Linux/GNU); see [T058a](T058a.md) |
| T058 | done | 2026-10-04 | `crpg-edit` headless document/command/undo/validation API: nine closed commands, atomic batches, byte-exact bounded undo/redo, `crpg-data`-only validation, pure save plan; 49 tests incl. 2×256-case property tests; rename-onto-lock erratum approved (PR #25; CI green on Windows/MSVC and Linux/GNU); see [T058](T058.md) |
| T059 | contract approved by the user 2026-12-02; T059b, T059c done on the batch `mgr/session-121-batch`; next T059a after T103a | — | `crpgc apply` over the command API: `prop` schema stem and `crpgc new prop`; the plan test applies `plans/u_t103_5.plan.json` to a copy of `templates/starter-d6/` (clean `validate`, scripted `play` exit 0); the host fills `ImportOp.digest` from the source bytes; `--json` prints `OpError` with `edit`'s `Display` and each diagnostic's `diagnostic_hint`; hand-written `schema plan` from the W1 table (a decimal may be an integer, a bare fraction or a string; `help` examples may use `1.5` unquoted); W5 examples may reuse `intent_parity.rs` cases |
| T061 | open | — | Schema-generated property forms: forms read the four T167a keywords; a `["pool"]` picker lists the owning ruleset's pool templates; the `on` form's tag picker offers only tags the campaign already carries, and `any` as the explicit "anything dies" choice (Reading 21); T103 exposes no form API and its `on` takes any non-empty tag and `any: true` |
| T110 | open | — | Rules editor: K3's origin field and copying rules from outside the campaign (decided by the user, 2026-12-02, Reading 16) |

## Independent preparation and tooling

| Task | Status | Merged | Summary |
|---|---|---|---|
| T030 | done | 2026-09-30 | quinn 0.11.12 / quinn-proto 0.11.19 investigation dossier in `docs/reviews/T030-quinn/` (PR #20, merge `c1bc6ab`): verified sources, 2049-packet dedup patch with independent-model reproduction, end-to-end symptom not reproduced. T023 stays blocked on its open decisions (windows-sys bans, dependency approval) and its Windows probe run; see [T030](T030.md) |
| T031 | done | 2026-09-30 | `tools/preflight.sh` / `tools/preflight.ps1` gate runners (PR #20, merge `c1bc6ab`). Native Windows run of `tools/tests` supplied by the D26 CI step: `lint-selftest (windows-latest)` green on PR #21 (merge `ac137ac`, 2026-10-01); see [T031](T031.md) |
| T032 | done | 2026-09-30 | Documentation reconciliation: E003/E007/E012/E021 resolved, E013 spec part done (README pending), retrospective `tasks/T004.md`, `docs/adr/0000-template.md` (PR #20, merge `c1bc6ab`); see [T032](T032.md) |
| T033 | done | 2026-10-01 | Documentation (PR #21, merge `ac137ac`, all nine checks green): remaining E-task wording (E010, E013 README, E017, E018, E019, E022) reconciled with D01–D18 and the as-built code; E023 deferred; see [T033](T033.md) |
| A0-8 | crpg-net approved by the user 2026-10-25 (session 23 batch); crpg-sim, crpg-data, crpg-testkit held off the batch for a tidy pass by an O1 model (D38): text preserved but moved blocks pasted as duplicate sections (sim: 8 repeated "Working contract" headings; data: 3 duplicated sections; testkit: a repeated heading and `## Agent log` renamed `## Agent log:`). Held work: `task/A0-8-sim-b1`, `task/A0-8-data-restore-b1`, `task/A0-8-testkit-restore-b1`; rerun `crpg-slots/manager/lost.py 20079d3 <head> <crate>` after the tidy | — | crate `AGENTS.md` trims: crpg-sim 42,956 → about 13.3 KB (attempt 2 deleted 23 prior agent-log entries, attempt 3 restored them); crpg-data 27,683 → about 7 KB (attempt 1 dropped two prior agent-log entries, attempt 2 restored them; manager text check found 6 removed blocks missing, restored by A0-8-data-restore); crpg-net 20,060 → about 5 KB (attempt 1 failed docsig, attempt 2 passed); crpg-testkit 18,803 → about 9 KB (manager removed a stray trailing `"`; text check found 14 removed blocks missing, restored by A0-8-testkit-restore); all four report 0 missing blocks after restores |
| A0-13 | done (session 24, `868256b`) | — | tools (`oc.py`): attempt lock for parallel `oc.py ask` runs (L5): parallel runs share an attempt number and write one `.jsonl`/report |
| A0-14 | done (session 24, `5521fed`, `01b4757`: `verify_task.py` asserts check) | 2026-10-30 | tools (`verify_task.py`): contract-named tests must exist and assert (L6): empty `fn tN() {}` stubs must not report as passing |
| A0-15 | done (session 24, `081a1c9`) | — | tools (verify_task.py): docsig fails when a dated agent-log line present on the base is deleted, moved or reordered, or a changed .md has a non-UTF-8 separator or a trailing heredoc remnant (L8) |
| A0-16 | done (session 24, `7c919f6`) | — | tools: promote crpg-slots/manager/lost.py into tools/agents as a doc-move check for trims (L8) |

The delegated path from here to spec Phase 12 — work-package kinds, waves,
concurrency limits and human gates — is [docs/IMPLEMENTATION_PLAN.md](../docs/IMPLEMENTATION_PLAN.md).
Its T034+ ids are reserved places in that order, not written contracts.

---

## Session 11 batch (PR #61)

| Task | Status | Merged | Summary |
|---|---|---|---|
| T130 | in PR #61 | — | `crpg-rules` (D29j): `RefreshTrigger` rejects a zero `OnTick` period on decode, with regression test |
| T131 | in PR #61 | — | `crpg-server` (D29h): checkpoint loading rejects history gaps between capture records, with regression test |
| T132 | in PR #61 | — | docs (D29g/h/i): `tasks/T022.md` (empty host answers `NotAuthorized`; contiguous history ranges) and `docs/architecture/crpg-server.md` (two unreachable v1 caps) |
| T133 | in PR #61 | — | `crpg-sim` (T097's two low review findings): 4095/4096-envelope `ENCODINGS` and journal-in-place tests; invariant 14's "before validation ends" qualifier |
| T098c | in PR #61 | — | measurement (`tasks/T098.md`): `lane0_codec_frames_decode_after_impaired_delivery` fails only at 8× contention; verdict test-side, fix is D30a |
| A0-3f | in PR #61 | — | tools: `verify_task.py` `todo` check limited to `crates/**`; `oc.py --base` accepts a local ref with a slash; `oc.py run` creates a missing task branch |
| A0-7a | in PR #61 | — | bake-off harness, attempt 4: `score.file` read from the fixture; DeepSeek V4 Pro re-review `ready-for-pr`; done |
| T108 | in PR #61 · merged to master (checked 2026-11-30) | — | ADR-0029 "Kernel range and time model" (Proposed), `docs/adr/0029-kernel-range-and-time-model.md`; needs the user's H-accept; nine open questions (D30c) |

## Session 12 batch (PR #62)

| Task | Status | Merged | Summary |
|---|---|---|---|
| S12-docs | in PR #62 | — | docs: ADR-0029's ten follow-on contracts numbered T134–T143 (ADR table, a new `tasks/BACKLOG.md` section, `docs/IMPLEMENTATION_PLAN.md` rows); T109 re-scoped to data only after T136 and T137 (ADR-0029 Q2); D29k applied to `crates/crpg-cli/AGENTS.md` invariant 4 |
| T098d | in PR #62 | — | `crpg-net-quic` tests (D30a): `UdpRelay` starts unimpaired; `set_impaired(true)` after the handshake in `ordered_exactly_once_through_impaired_relay` and `codec_frames_through`; 20/20 each alone, 16/16 at 8× |
| T144 | in PR #62 | — | measurement (`tasks/T144.md`): `peer_close_drains_then_unbinds` failed on Windows CI twice on 2026-10-21 (master after PR #60, and PR #61's first run); 0/420 locally; `UnbindPeer` can precede the `Closed` poll; verdict test-side |
| T144b | in session 13 batch | — | fix part (c) of `peer_close_drains_then_unbinds` (`crates/crpg-server/tests/host_quic.rs:2248-2257`) with part (b)'s pattern: accumulate across steps and wait until both the `(conn, IdleTimeout)` close and `UnbindPeer` have been seen, then keep the assertions |

## Session 13 batch (PR pending)

| Task | Status | Merged | Summary |
|---|---|---|---|
| T144b | in session 13 batch | — | `crpg-server` tests: parts (b) and (c) of `peer_close_drains_then_unbinds` accumulate the close and the `UnbindPeer` independently across steps and stop when both are seen; (c) also asserts the unbind; 20/20 runs (DeepSeek V4.1 Flash, attempt 1, $0.01) |
| A0-7b | in session 13 batch | — | bake-off fixtures: four review fixtures cut from real fixes, `review-t019` (`56931eb`, a 28-line excerpt), `review-t129` (`1cc34a6`), `review-t130` (`caad63f`), `review-t131` (`bdc6aec`), plus a load-and-setup test; T023d skipped (pre-fix code only inside the squashed root import `16f58c8`); `Source: fix commit` line removed from each spec; Muse Spark Contributor, attempt 1, $0.03; not yet run against models |
| T136-facts | in session 13 batch | — | scout fact sheet in `tasks/T136.md` (81 path:line citations, two spot-checked); DeepSeek V4.1 Flash; attempt 1 hit the grunt step limit and wrote nothing but `oc.py` printed PASS (an `oc.py` defect); attempt 2 wrote the file but did not commit (the manager committed); $0.06 total |
| T136 | T136a contract approved (D31); T136b frame only | — | `crpg-data` surface-schema contract (`architect`, Opus 5.5, about 159k tokens): proposed, awaits the user's approval; T136a (RT fields only) written exactly, T136b (rest of row 3) frame only |
| T135 | contract approved (D31) | — | `crpg-rules` pool refill/maximum contract (`architect`, same run): proposed, awaits the user's approval; `refill: Option<NonZeroU32>`, `with_refill`, clamping `set_max`; no golden or hash changes |

## Session 14 batch (PR #64)

| Task | Status | Merged | Summary |
|---|---|---|---|
| T136a | in session 14 batch | — | `crpg-data` S-set: Claude `implementer` (Sonnet 5.5), attempt 1, commit `5a07b94`; three optional RT fields, two read-time zero checks, regenerated `ruleset`/`ability` schemas, `tests/rt_fields.rs` (10 tests); Kimi K3 two-keys tests `tests/rt_fields_contract.rs` (11 tests, `c9e8db`), no defect; Claude `reviewer` ready-for-pr; manager reading on `tests/schema_drift.rs` optional-keys list |
| T135 | in session 14 batch | — | `crpg-rules` S by ADR-0029 row 2: Claude `implementer` (Sonnet 5.5), commit `27149ee`; `with_refill`, `refill()`, clamping `set_max`, skip-when-absent serde (H1); MiMo-V2.6-Pro two-keys tests `tests/resource_refill_contract.rs` (15 tests, `73e8932`), no defect; Claude `reviewer` fix in two rounds (`d0e98df`, `169532c`); `verify_task.py` PASS |
| A0-3g | in session 14 batch | — | `tools/agents/oc.py`: DeepSeek V4.1 Flash, attempt 1, $0.04, `1877bb1`; empty grunt run is `no-edit`, passing verify commits once as `<ID>: grunt edits (<model>)`, grunt steps 80; manager removed a signing override (`05cc089`); 282 tool tests and 81 lint tests pass |
| T136b-draft-b | in session 14 batch | — | Muse Spark 1.3 Contributor, $0.02, `1bbff41`, `tasks/T136b-draft-b.md` (450 lines, eight D-items, six open questions), proposed, not adjudicated; draft A (MiMo-V2.6-Pro, slot 4) ended `hang` with no file |

## Session 15 batch (PR #65)

| Task | Status | Merged | Summary |
|---|---|---|---|
| A0-4b | merged (PR #66, re-land of #65) | — | tools (`tools/agents/verify_task.py`, `oc.py`): DeepSeek V4.1 Flash, attempt 1 ran out of steps mid-edit, attempt 2 PASS (`9009375`), fix round (`2b6b66f`); owns-note first-token parsing, doc-only check skipping cargo, `--verify-timeout` (default 1800); 300+ tool tests and 81 lint tests pass |
| A0-11 | in session 16 batch | — | docs (`docs/agents/MANAGER.md` §3.5 + new `docs/agents/LESSONS.md`): Muse Spark 1.3 Contributor (Go), attempt 1 PASS (`d265834`), $0.01; re-synced the routing table with `docs/agents/MODELS.md` §4 and started `LESSONS.md` with lesson L1 (retarget a stacked PR to `master` once the lower PR merges); worker reading left as is for follow-up: `MODELS.md` §4 lists "LongCat Free" in its Preference paragraph but its Two-lanes paragraph says LongCat never uses the Zen route |
| A0-4c | in session 16 batch | — | tools (`tools/agents/oc.py`, `tools/tests/test_oc.py`, `tools/agents/README.md`): DeepSeek V4.1 Flash (Go), attempt 1 PASS (`559c0d6`), $0.04, six new tests (310 tool tests pass); adds `oc.py ask --diff REF [--base BASE]`, writing the diff beside the run log under `.agents/runs/ask/` and pointing the reviewer at it; `bad-ref`/`empty-diff` are non-fault exit-2 causes; closes session 15's tool gap (a) |
| T136b-draft-a | merged (PR #66, re-land of #65) | — | DeepSeek V4.1 Flash, $0.17, `1207fdb`, `tasks/T136b-draft-a.md` (483 lines, eight D-items); `oc.py` reported `verify-error` (900 s timeout), manual `verify_task.py --skip gates` passed 9/9 |
| T136b | merged (PR #66, re-land of #65) | — | exact contract `tasks/T136b.md` (679 lines, Claude `architect`, `1bf00fe`), adjudicated from drafts A and B; companion T136c named; seven open questions, now D32b–D32h |
| T138-facts | merged (PR #66, re-land of #65) | — | scout fact sheet `tasks/T138-facts.md` (408 lines, 175 citations; Muse Spark 1.3 Contributor, $0.02, `e9f5a6f`) |
| T138-draft-a | merged (PR #66, re-land of #65) | — | Muse Spark 1.3 Contributor, $0.02, `1cc568f`, `tasks/T138-draft-a.md` (504 lines) |
| T138-draft-b | merged (PR #66, re-land of #65) | — | MiMo-V2.6-Pro attempt ended `hang` after 15m with no file; rerun on DeepSeek V4.1 Flash, $0.19, wrote 500 lines and hit its step limit before committing; the manager committed it (`ffc10bf`) |
| T138 | merged (PR #66, re-land of #65) | — | exact contract `tasks/T138.md` (1012 lines, Claude `architect`, `be81018`), adjudicated from drafts A and B; split T138a/T138b plus companions T138c–e; open questions now D32i–D32p |

## Session 17 batch (PR #70)

| Task | Status | Merged | Summary |
|---|---|---|---|
| T136b | merged (PR #70) | 2026-10-24 | `crpg-data` surface schemas: two-keys tests merged after attempt 2 on DeepSeek V4 Pro |
| T136c | merged (PR #70) | 2026-10-24 | `crpg-sim` bridge: two-keys tests merged after attempt 2 on DeepSeek V4 Pro |
| T137 | T137a, T137b, T137c merged into session-20 batch (PR #71 merged 2026-10-25, b7fa63e) | 2026-10-24 | `crpg-sim` adapter generalization: T137a/T137b (+fix)/T137c merged into `mgr/session-20-batch`; `surface_v1` baselines approved (D36); T137b-tests continuing on master (Claude implementer, slot 1, branch task/T137b-tests-k2) |
| T138a | merged (PR #70) | 2026-10-24 | `crpg-sim` encounter mode and RT policy: merged into the batch with two-keys `rt_contract.rs` and review fixes |
| T138c | merged (PR #70) | 2026-10-24 | `crpg-script` `Stop` companion: merged into the batch with review fixes |
| A0-12 | merged (PR #70) | 2026-10-24 | tools (`tools/agents/oc.py` slot guard): refuses a slot that holds another task's work; merged into the batch |
| T136b-tests | merged (PR #70) | 2026-10-24 | `crpg-data`/`crpg-sim` two-keys contract tests for T136b/T136c (DeepSeek V4 Pro, attempt 2 after a review-fix round) |
| T138b | merged (PR #70) | 2026-10-24 | `crpg-sim` history v2 (ADR-0029 N5, H1–H6): `tick_tracked`, `HISTORY_VERSION = 2`, three new payloads, lazy version upgrade, v1 loader rejections; new per-target `history_v2` baselines approved by the user (D34). Claude `implementer` (Sonnet 5.5), one Claude review |
| T138b-tests | merged (PR #70) | 2026-10-24 | `crpg-sim` two-keys `history_v2_contract.rs` (DeepSeek V4 Pro, mutation proofs) |
| T138d | merged (PR #70) | 2026-10-24 | `crpg-server` `CombatAction::Stop` companion (OpenCode) |
| T138e | merged (PR #70) | 2026-10-24 | `crpg-net` tests companion for T138 (OpenCode) |
| T137-gaps | merged (PR #72, `953d66e`, 2026-10-25) | 2026-10-25 | `crpg-sim` tests: `crates/crpg-sim/tests/surface_draws_followup.rs`, 3 tests (self-targeted Opposed both-lists fold, its different-target control, reload after each of actions 1–3); opencode/deepseek-v4.1-flash-free attempt 1, commit `297cfc1`; the self-target fold is not publicly observable (both rolls fold the same lists); the crate-private plan test pins it |

## Session 28 batch (PR #75 merged 2026-11-01)

| Task | Status | Merged | Summary |
|---|---|---|---|
| T145 | merged (PR #75) | 2026-11-01 | `crpgc demo`: terminal combat viewer. Note: `tasks/T144.md` is an older measurement, unrelated |
| T146 | merged (PR #75) | 2026-11-01 | `crpgc play`: playable terminal combat. Follow-up: tidy the `Turn: -` line and repeated Round/Turn lines |
| T147 | parked: two runs timed out with no verdict (DeepSeek V4 Pro 40 min, DeepSeek V4.1 Flash 25 min); temporary logging on branch `task/T147-m1` (slot 1), must not merge; not on the demo path | — | `host_quic` measurement: `quic_admitted_schedule_matches_in_memory` deadline 7/30 on master, 4/30 on the batch; access violation 3 times under load, 0/60 quiet |

## Session 29 batch (PR open)

| Task | Status | Merged | Summary |
|---|---|---|---|
| T146b | in session 29 batch | — | `crpgc play` no longer prints `Turn: -` or repeated Round/Turn lines; DeepSeek V4.1 Flash attempt 1 |
| T045 | ADR-0033 Proposed | — | `docs/adr/0033-godot-bridge.md`; awaits D41d and D41c |
| T047a | implemented in session 31 batch (DeepSeek V4.1 Flash impl 1st attempt; Muse two-keys tests, 1 fix round; Claude review, 10/10 mutants killed after fix) | — | `crpg-server` `Host::legal_intents` and `Host::replica_id`; before T047 |
| T047 | PR #78 open (session 32): T047-1, T047-2, T047b, T047d, T047c; waits on user S-set + H-unsafe review | — | `crpg-godot` bridge skeleton (ADR-0033) |
| T047c | in PR #78; verify passed; Claude S-set review ready-for-pr (session 33); T047c-fix1 seeds `.godot/extension_list.cfg` (Godot 4.7.2 first-scan crash, user-approved); W14/W15 green (run 41465522306) | — | the client CI job; must land in T047's batch |
| T098e | in PR #78 | — | test-side fix in `crates/crpg-net-quic/tests/channel.rs` (`1e6a40f`, `51b4400`): each `before` snapshot in `v2_send_precedence_and_caps` waits for an empty outbound queue (`drained_queue_fields` via the file's `until` guard); before 11/20 alone and 6/8 at 8× contention, after 20/20 alone and 16/16 at 8× |
| — | open | — | (crpg-server) flaky: `quic_admitted_schedule_matches_in_memory::v2` (lib) failed once during the T040b mutant full-suite re-run and passed on re-run; one unidentified `cargo test -p crpg-server` failure during T040b verify did not recur (session 91); failed 4 more times (v1/v2) in the T155d mutant full-suite runs and passed on re-run (session 95) |
| T048 | merged (PR #79, a866bde, 2026-11-07) | 2026-11-07 | `SceneSync.gd` reconcile + S1–S14 + R1 (DeepSeek V4.1 Flash, 1st-attempt verify pass; Claude review 36 mutants 31 killed, fix round killed 5/5). Sentinel fix (T048-fix, `3c02250`): explicit `"PASS"` token in `scene_sync_cases.gd`, `scene_sync.gd` and `smoke.gd`, since a runtime error in a `-> String` GDScript function returns `""` (Godot 4.7.2); attempt 1 hung (DeepSeek V4.1 Flash), attempt 2 stopped on a brief error (`smoke.gd` out of scope; not charged), passed on DeepSeek V4 Pro with four planted-crash red checks. By-hand windowed play passed (user, 2026-11-07). |
| T047e | ready (follow-up) | — | drop the `client` job's extension-list seed step once Godot fixes the first-scan GDExtension shutdown crash; re-test a fresh `--import` without it on each Godot upgrade |
| T098f | in PR #79 | — | measurement only (`tasks/T098.md`): case 13 failure is product-side — a `Flush` close that spends `close_flush_timeout_ms` drops the I/O runtime before CONNECTION_CLOSE leaves; server sees `IdleTimeout` at 60 s |
| T098g | implemented, in PR (session 37) | — | `tasks/T098g.md` (`76e7db2`): R = min(200 ms, B/4) reserved from every `Flush` close budget (client close, `server.shutdown`, and single-connection `QuicServer::close(Flush)` per the user), plus one `yield_now` before `wait_idle` so connection drivers transmit CONNECTION_CLOSE; tests 1–5 in `teardown.rs` and new `tests/close_budget.rs`. Fact sheet Beam; blind drafts GPT-6 Luna (a; DeepSeek V4.1 Flash attempt hung) and Muse (b); adjudicated by the Claude architect. Implementation `e1ea6c8` (DeepSeek V4.1 Flash, attempt 1): `src/teardown.rs` (`close_deadlines`, `finish_endpoint_close`), `tests/close_budget.rs`; WSL Linux run by the worker. First verify failed on `quic` `ordering_preserved_under_concurrent_traffic` under machine load (34 s vs 6 s; 5/5 alone and 3/3 full-suite reruns pass; not charged); manual verify PASS 11/11. Claude reviewer (Sonnet 5.5): code matches the contract; mutants: removing the `yield_now` killed by test 2, reserve 0 killed by test 1; dropping the reserve in client stop, `QuicServer::close(Flush)` or `shutdown` survives tests 3/4/5 because the yield alone delivers the close. The contract leaves that wiring to test 1 plus review, so accepted; follow-up T098h. |
| T098h | done (D61, 2026-11-15; merged in the session 40 batch, `49ebfdc`, cherry-picked from `557544c`): private `FlushClose::flush_close` in `src/queue.rs` with H1–H5; all three Flush sites use it; DeepSeek V4 Pro (OpenCode) attempt 1; verify_task PASS 11/11; Claude reviewer (Sonnet 5.5) ready-for-pr, the four greps hold, mutants M1–M4 all killed; two low notes accepted: contract grep 1 says "exactly one" `FlushRequest {` match but the struct definition makes two (wording, not code), and the test module's `Fc` alias keeps grep 3 at three | session 40 batch | Pin the `Flush` reserve wiring with tests that fail when `flush_end` is the overall deadline in client `stop`, `QuicServer::close(Flush)` and `shutdown` (T098g review: mutants (c)(d)(e) survived); changes T098g's contract test list, so the user approves. |
| T051 | merged (PR #80, 8fe83c8, 2026-11-07) | 2026-11-07 | `dc54dff`: `CombatHud.gd` rewrite, `hud_cases.gd` H1–H19, `hud.gd`, `smoke.gd` H20 + exit 7. Attempt 1 DeepSeek V4 Pro hung (no edits); attempt 2 Claude implementer (Sonnet 5.5) passed verify first time, with its own ~30 mutants (one equivalent survivor) and planted-crash red checks. By-hand windowed play passed (user, 2026-11-07). Review: two Beam reviews collated into seven leads; fix round T051-fix (`ea215cd`, DeepSeek V4 Pro, attempt 1 verify PASS) found five real gaps and closed them (H6, H15, H17, H18 tightened; H20 added), each proven by a planted bug in `CombatHud.gd` (hud.gd exit 6); B12 and D17 judged already covered. By-hand windowed play passed (user, 2026-11-07). |
| T048b | merged into the session 41 batch (`7c27c2b`, squash of DeepSeek V4 Pro WIP `ceb1702`, finished and re-checked by the Claude implementer, Sonnet 5.5); verify_task PASS 11/11; mutation check bites; rendered frame shows the blue capsule and orange-red box resting on the ground | — | Client proxies sit at y = 0 with origin-centred meshes, so half of each is under the ground, and they share the ground's default grey; lift each proxy by half its height and give each side its own material (changes T048's `SceneSync.gd` contract). The Main.tscn lighting fix `e5b91ca` (sun yawed 45°, WorldEnvironment ambient 0.5) made the Goblin box visible; it rendered as a black sliver before. |
| T048c | merged (PR #86, 8946188, 2026-11-08) | — | Scale the proxy labels so they are legible (`Main.tscn`; T048b's rendered frame shows labels about 6 px tall): `c57e1ea` scaled the proxy Label3D (font_size 64, pixel_size 0.0075, outline_size 16; new case S19; DeepSeek V4.1 Flash Free, attempt 1). The manager's rendered frame showed the text overlapping the mesh, so round 2 (`cedcb3d`, DeepSeek V4.1 Flash Free) added `vertical_alignment = BOTTOM`. The 1280x720 frame by eye is legible (about 18 px) and clear of the meshes. Done in the batch |

## Session 44 batch (PR pending)

| Task | Status | Merged | Summary |
|---|---|---|---|
| T034 | done (ADR-0036 Accepted 2026-11-08) | — | Movement and navigation ADR-0036. Fact sheet `tasks/T034-facts.md` (`c058260`, Beam; its 120-step cap hit before commit, so the manager committed it; the architect fixed about 20 wrong citations, `a3ee007`). Drafted by the Opus architect (`d0d9774`); user answers D46a–f recorded (`a3ee007`); accepted by the user 2026-11-08 (`8295c70`). D46: free movement in metres, with grid or hex as a later ruleset layer through `Measure`/`snap`; turn cost picked by the ruleset; a separate walking speed; range checks X1–X3 right after T036; pass-through in v1; a deferred list. |
| T035v | implemented, verify PASS 11/11 first attempt (Sonnet 5.5) | — | tools: the determinism lint covers `crpg-nav` and fails on a missing linted crate (`70d48b8`). Lint self-tests 81 → 91; a mutation check failed 6 of them. Contract by the architect (`1eaab63`), approved as D47 (`06e2a32`). Go and free Zen were out of quota. |
| T035a | implemented, verify PASS 11/11 first attempt (`188051a`, Sonnet 5.5) | — | `crpg-nav` mesh, geometry and canonical bytes; opens the crate. Two-keys suite by a blind Sonnet writer `4c3511a` (164 tests), fix `fab4677` (168 tests). Claude reviewer mutant run: 110 mutants, 99 killed, 8 equivalent, 3 real survivors (a NotHorizontal check past vertex 3, and two path-limit constants); the fix round killed all 3. |
| T035 | split into a/b/c (architect contract `1eaab63`, approved D47 `06e2a32`) | — | Navigation v1 (spec §19.1 #21). a done (above) |
| T035b | done (session 45: `30f83da` + two-keys `af73f5d`, Claude Sonnet; Go out of quota) | — | `crpg-nav` bake and queries |
| T035c | done (session 45: `6c43c32` + two-keys `8c6748b`, mutant-review fix `2b44dfc`, Claude Sonnet) | — | `crpg-nav` `find_path` |
| T148 | implemented, verify PASS 11/11 after the D48 amendment (`c5649e3`, `cd42763`, Sonnet 5.5) | — | `crpg-data` ruleset `movement` block (speed, measure, turn-based cost data); not S-set under D47; prerequisite ADR-0036. Attempt 1 stopped on three contract defects, which became D48 (boxed `movement` field, two one-line schema-test additions, M-3 message substrings; user-approved `1bd7c99`); attempt 1 also failed `large_enum_variant` in `crpg-edit` under the workspace clippy run (L10). Two-keys suite by a blind Sonnet writer `abcc35c` (45 tests), fix `19f041a`. Claude reviewer mutant run: 66 mutants, 62 killed, 2 equivalent, 2 compile errors, 1 real survivor (O7, step-stat check ordered before the pool check); the fix killed O7. |
| T036 | split a/b/c; contract approved D49 (`bd458ed`, session 45); a and b implemented and reviewed (session 46); c next | — | `crpg-sim` authoritative movement; new goldens (H-golden) |
| T036a | implemented, verify PASS first attempt (Claude Sonnet, session 45) | — | `crpg-sim` movement state, routes, operations, load rules. Two-keys suite by a blind Claude Sonnet writer. Claude Opus mutant review (session 46): 114 mutants, 0 code defects, 5 test survivors closed by a DeepSeek V4.1 Flash fix round. |
| T036b | implemented, verify PASS first attempt (Claude Sonnet, session 46) | — | stage 4 movement in the tick, facts, W3 stops, `movement_v1` golden (16 lines, SHA-256 `1b75083d75625fbd7ca6363dce6ab956468dff696cd5095dc937b5763d11a6f6` on both targets; Linux generated by the manager on WSL). Two-keys suite DeepSeek V4.1 Flash (22 tests). Claude Opus mutant review: 66 mutants, 0 code defects, 1 survivor closed by a DeepSeek fix round. Awaits user golden approval (H-golden) and S-set review. |
| T036c | done (D51, 2026-11-10; S-set, Claude Sonnet; `1b0a6ef`, `df2c13e`, `f753c7b`; goldens `fcad111`, `54e3a36`; two-keys `1ed844c..db96a4b`; Opus contract + mutant review, fix round `05d1d8a`; D51 accepted the `history_v3` golden (both targets, SHA-256 `e65c21ae7a10b921…`) and the re-baselined `movement_v1` (`2e011c5cffd98d3a…`, cause T036 B-H4 alone), and approved the S-set review) | — | turn-based move, history v3, `history_v3` golden, with companions T036c-server and T036c-net in the same batch. |
| T149 | done: T149a (`crpg-data`, X1; `dd500ba` impl, `3b395e6` two-keys; ready-for-pr) and T149b (`crpg-sim`, X2–X3; S-set, Claude Sonnet, 1st attempt; `5cf0274`, two-keys `eef4f10`, fix round `10c6141`; D51 approved the S-set review) | — | Range checks X1–X3 under D46d, `crpg-data` then `crpg-sim`. Fact sheet DeepSeek V4.1 Flash; blind drafts DeepSeek V4.1 Flash (after a V4 Pro timeout) and Muse Spark (second attempt); Opus architect; Claude Sonnet contract review ready-for-user, two low findings fixed. |
| docs follow-up (ADR-0036 acceptance notes 2 and 3) | done (session 46, DeepSeek V4.1 Flash, first attempt) | — | A spec §2.4 note and an ADR-0029 correction entry pointing to ADR-0036's fixed-point positions; spec §6.3 and §20 row 10 notes pointing to D27c and ADR-0036 instead of Recast/Detour |

## ADR-0029 follow-on contracts

| Task | Crate | Status | S-set | Contract to write | Depends on |
|---|---|---|---|---|---|
| T134 | `crpg-rules` | contract to write; approved to start (ADR-0029 Q3); implement only with its first consumer, T137; deferred by the user 2026-11-30 to M11 | — | K3(a) success-count and face-count modes on `DiceExpr`; sum default, notation extension, unchanged trace | Accepted; implement with its first consumer (T137) |
| T135 | `crpg-rules` | implemented, reviewed; in session 14 batch (S-set: awaits the user's review) | Yes | K3(b) pool refill amount and validated maximum setter | Accepted |
| T136 | `crpg-data` | T136a implemented, reviewed; merged (PR #64); T136b exact contract approved (`tasks/T136b.md`, D32, every recommendation), ready; companion T136c (`crpg-sim`) named; T136b and T136c merged (PR #70) | Yes | Surface schemas: typed and derived stats, resolution shapes, damage dice, initiative, effects with tags, RT tick fields, migrations (RT fields may split off first) | Accepted; T134 and T135 if exposed |
| T137 | `crpg-sim` | T137a, T137b, T137c merged into session-20 batch (PR #71 merged 2026-10-25, b7fa63e); `surface_v1` baselines approved (D36); T137b-tests `c10e9dd`, `0685b49`, `436b5d9` (two-keys suite + review fix) merged in PR #93 (`2c85ec6`) | Yes | Adapter generalization consuming T136, existing goldens unchanged | T136 |
| T138 | `crpg-sim` | T138a–e merged (PR #70, 2026-10-24); history_v2 baselines approved (D34) | Yes | Encounter mode and RT policy (T1–T16); history v2 (N5) | T136 (RT fields) |
| T139 | All T139 two-keys suites are done. T139b-tests and T139c-tests are merged (PR #86, 8946188, 2026-11-08): T139c-tests `history_join_contract.rs` (`5908695`, Claude Sonnet 5.5 blind writer under the session 41 ruling; Claude mutant review ready-for-pr, 51/51 killed, one low gap noted: B37 TB start of an RT-capable ruleset); T139b-tests `entry_contract.rs` (`4c06032`, `8a9db47`, `e2774b4`; attempt 1 Sonnet 5.5 blind writer, mutant review 54/66 with 9 real gaps; fix round 1 (Sonnet) re-check 30/33, 1 equivalent, 2 gaps left (join key base-vs-drawn, Q1 mode arm); fix round 2 on DeepSeek V4.1 Flash Free (attempt 3), verify PASS, replant 2/2 killed, ready-for-pr). T139a-tests and T139d-tests merged into the session 41 batch (`0ea3792`, `a5c6a8c`; T139a R4 `ValueOverflow` is unreachable through the public API and is left untested); T139a1, T139a2, T139b1, T139b2, T139c, T139e, T139f and T139g done in earlier batches (history in `tasks/T139.md`) | contract to write; waits on T137, T138 | Yes | Persistent creature state outside encounters; join and leave (T13, T14) | T137, T138 |
| T140 | `crpg-net` | contract approved D52 (user, 2026-11-10): `tasks/T140.md` (`79c1852`, `d7af9a8`, `544b7b1`, `a6692c6`, `312def1`); split T140a → T140b → T140c → T140d → T140e, all `crpg-net`, plus T140r to write. Answers: rolls left out of v3; per-creature limits 16 pools / 16 effects / 32 stats / 8 tags / 32-character names, 1,024-row cap kept, so the v3 `0x82` snapshot cap is 4 MiB (128 chunks; v1/v2 stay 1 MiB); pause reason shown to every player, pauser never named; 20 s reconnect deadline, 32 MiB pool staging, held-delta budgets unchanged; waits on T024, T027b, T138 (H-filter; ADR-0029 Q8 roll transparency decided here) | — (H-filter) | Next protocol version: N1–N4 facts, events, intents, snapshot allowlist | T024, T027b, T138 |
| T141 | `crpg-server` | complete (s, a–e), merged in PR #93 (`2c85ec6`); D57: contract approved by the user 2026-11-14 (UTC), split T141s → T141a → T141b → T141c → T141d → T141e (`tasks/T141.md`); T141s `ee827df` + two-keys `6707dac`, `63217d4`; T141a `61ae785`, `2ba604f`; T141b `da517bb`, `438f374`; T141c `865ae78`, `8331875`; T141d `f9a46d3`, `c951a97`, `cca870d`, `4a205e9`; T141e `c04f763`, `eccc777`, fix `84bfd9b` | — | P1–P9; mode requests; projection of the new facts; heartbeat; pace `0x82` frames as egress queue room frees (T140 H-7; today's host refuses a plan that does not fit whole, `crates/crpg-server/src/host.rs:1690–1694`). D54 follow-ups: host tests drive v3 through `ReassemblyPoolV3`/`ReplicaWorldV3`; new rule H-8 throttles a peer's v3 deltas while its `0x82` transfer is in flight (`tasks/T140r.md` §Routing and size) | T138, T140c, T140d (in-process pause can come first) |
| T142 | `crpg-data` | merged (PR #86, 8946188, 2026-11-08); implemented and reviewed in the session 42 batch (`mgr/session-42-batch`): facts `dbe9532`, `f54666e`; drafts `2986e06`, `0880a89`; contract `tasks/T142.md` adjudicated `b57170b`, user approval `1671e99`, user ruling bounding B31 to in-cap inputs `dca88c7`; T142a `13486ce` and T142b `6d65923` (Claude implementer, Sonnet 5.5, each verify PASS first attempt); two-keys `ui_contract.rs` `e9a0f6f` (DeepSeek V4.1 Flash Free, 36 tests; alone 80/110), fix round `da894d9` (Claude implementer, 52 tests; alone 29/29 survivors killed, combined 15/15); Claude S-set mutant review 81/97 with no code defect and 15 test gaps; ready-for-pr | Yes | `crpg.ui/1` schema, validation and generated defaults (U1–U8, U10) | Accepted; T104 report as input |
| T143 | `crpg-sim` | complete, merged in PR #93 (`2c85ec6`); D58: contract approved by the user 2026-11-14 (UTC), split T143a, T143b, T143c (`tasks/T143.md`); T143a `4cabf5b`, `e2b496e`, `235a4d2`; T143b `a0eeef5`, `47ea6d2`; T143c `0c1bc58`, `efc9dfc`, `e978fd2` | — | Read-only action preview: exact integer outcome distribution, bounded (U9) | T137 |
| T140a | `crpg-net` | done — merged in PR #90 (merge `ec4669d`, 2026-11-10) | Yes | `protocol_v3`/`codec_v3` vocabulary; Claude implementer (Sonnet), Claude reviewer, two-keys from another lab | T140 contract (D52) |
| T140b | `crpg-net` | done — merged in PR #91 (merge `2c221ac`, 2026-11-13) | Yes | encounter, turn order, per-creature facts; same routing as T140a | T140a (merged) |
| T140c | `crpg-net` | done — merged in PR #91 (merge `2c221ac`, 2026-11-13) | — (H-filter) | `facts_v3` per-viewer filter; OpenCode O1 or Sonnet | T140b |
| T140d | `crpg-net` | done — merged in PR #91 (merge `2c221ac`, 2026-11-13) | Yes | `transfer_v3` `0x82` reconnect package with its own Begin/Chunk codec | T140c |
| T140e | `crpg-net` | done — merged in PR #91 (merge `2c221ac`, 2026-11-13) | — | `reassembly_v3` receiver sizing (`TransferAssemblyV3`, `TransferLimitsV3`) | T140d |
| T140r | `crpg-net` | contract approved D55 (user, 2026-11-13), P9 corrected D56 (architect check at the user's request): `tasks/T140r.md`; split T140r1 → T140r2 | — | client-side v3 receiver: `ReassemblyPool`/`ReplicaWorld` for v3, built on T140e's types | T140e |
| T140r1 | `crpg-net` | done — merged in PR #92 (merge `095ed20`, 2026-11-13) | — | `ReassemblyPoolV3` v3 receiver gate, transliterated from T024's pool | T140e |
| T140r2 | `crpg-net` | done — merged in PR #92 (merge `095ed20`, 2026-11-13) | — | `ReplicaWorldV3` v3 client replica | T140r1 |

Exploding dice and glitch rules are deferred until a ruleset asks for them (ADR-0029 Q3).

---

## Session 58 follow-ups (proposed)

| Task | Status | Merged | Summary |
|---|---|---|---|
| T150 | contract approved D64 (user, 2026-11-15); T150a and T150b done, on the batch mgr/session-74-batch, PR #98 (S-set, approved by the user 2026-11-19; T150a Claude S-set review ready-for-pr, Windows matrix 39/39; T150b mutant review closed over three fix rounds); T150c done, on the batch mgr/session-77-batch (1dbf89c..3642d97, five commits, Go DeepSeek V4.1 Flash; Claude mutant run f5fd307 on task/T150c-i1, kept off the batch; two fix rounds; four survivors filed as a follow-up row) | — | `crpg-net-quic` lane-1 movement stream and datagram transport, plus the `crpg-server` `quic.rs` v4 route; fact sheet `tasks/T150-facts.md` (DeepSeek V4.1 Flash) and blind drafts `tasks/T150-draft-a.md` (DeepSeek V4 Pro) and `tasks/T150-draft-b.md` (Muse Spark); depends on T037d (D60) |
| — | proposed | — | (crpg-server) T150c follow-up: mutant survivors after both fix rounds — T02/T03 (a held lane-1 frame or an undrained lane 1 does not block retirement), D02 (the drain bound + 1000), D25 (likely equivalent; confirm or kill); V01/V21/V28 judged not buildable deterministically (reviews/T150c on task/T150c-i1, f5fd307) |
| T151 | contract approved D66d; T151a and T151b done, on the batch mgr/session-77-batch; T151c done on the batch mgr/session-88-batch (8897cd2, 8b60f4e, f98758c, 2077713) and waits on the user's H-review (S-set); T151 (a, b, c) complete | — | `crpg-godot` protocol v4 movement bridge; fact sheet `tasks/T151-facts.md` (DeepSeek V4.1 Flash) and blind drafts `tasks/T151-draft-a.md` (DeepSeek V4 Pro) and `tasks/T151-draft-b.md` (Muse Spark); depends on T037d (D60) |
| T151a | done, on the batch mgr/session-77-batch (39a4e88, Go Muse Spark attempt 1; fix rounds a50a5d8 Go Muse Spark, 6bccf96 Go Muse Spark which lost its shell so the manager ran and committed the tests, 96688e1 Go DeepSeek V4.1 Flash; Claude mutant review: 69 planted and 42 survived, then a re-plant of 24 with 22 killed, then M47 and M48 killed) | — | T151a (crpg-godot) protocol v4 client half of the Godot bridge |
| T151b | done, on the batch mgr/session-77-batch (d395797, ce270ee, 051d5e3, Go DeepSeek V4 Pro attempts 1–3 with errata T151-E1 and T151-E2; mutant run e5cdb54 on task/T151b-i1 by a Go DeepSeek V4.1 Flash driver, 28/37 killed; B07, B16, B22 equivalent (manager); fix round A d11cc6d, Go DeepSeek V4.1 Flash attempt 2: B04, B14, B15, B24, B31 killed, B28 equivalent (join alone gives every observable close effect); erratum T151-E3 e111b2f (user-approved 2026-11-21: an asynchronous end is reported by a later poll, never by a blocking wait) after Linux CI failed server_side_endings_fence on a poll-count race; fix E3 062fde3, Go DeepSeek V4.1 Flash, test-only; mutant records kept off the batch) | — | T151b (crpg-godot) second part of the protocol v4 movement bridge (tasks/T151.md) |
| T151c | done on the batch mgr/session-88-batch (8897cd2 v4 shell `#[func]`s, Claude Sonnet 5.5 implementer attempt 1, ~8 min, 91k subagent tokens; 8b60f4e `movement.gd` M1–M5 and docs, same implementer and attempt, verify PASS 11/11; mutant run f98758c, Claude Sonnet 5.5 reviewer, ~6 min, 68k tokens, 20 mutants: 11 killed, 9 survivors; fix round A 2077713, Claude Sonnet 5.5 implementer attempt 1, ~4 min, 72k tokens, new cases M6 and M7, 6 survivors killed, 3 accepted gaps C02, C11, C17 with reasons in `reviews/T151c/README.md`, verify PASS 11/11); waits on the user's H-review (S-set) | — | T151c (crpg-godot) third part of the protocol v4 movement bridge (tasks/T151.md) |
| T154 | contract approved D66 (user, 2026-11-17), revision 4; split T154a → T154b → T154c → T154d, serial | — | `crpg-server` run loop (`tasks/T154.md`) |
| T154a | done, on the batch mgr/session-62-batch, approved by the user (session 70); PR pending · merged to master (checked 2026-11-30) | — | `run.rs`: `Hosting`, `HostLoop` and its cycle order, `LocalHost`, `LocalClient`; S-set: the cycle order |
| T154b | done, on the batch mgr/session-74-batch, PR #98 (6fd5e75, Go Muse Spark attempt 1; fix round 6cefd14, Go Muse Spark; 15b012e, manager one-line t14 race fix; mutant review 44 planted, 15 real gaps, all 15 killed on re-plant; readings U8 and U10 accepted as contract errata) | — | `runner.rs`: `Clock`, `SystemClock`, `spawn`, `RunnerHandle` |
| T154c | done, on the batch mgr/session-74-batch, PR #98 (81809ac, Go Muse Spark attempt 1; fix rounds 7e10fc1 and 2d2268f, Go Muse Spark, the second finished by the manager after the worker lost its shell; mutant review 44 planted, 25 survived, 18 of them killed on re-plant; r10, r11, c09, s02, s03 equivalent; c04 and h06 open: follow-up below) | — | `LocalHost` lane 1 |
| T154d | done, on the batch mgr/session-77-batch (1a53795, 674c347, Go DeepSeek V4.1 Flash attempt 1; Claude mutant run 970311b on task/T154d-i1, 20/45 killed, 15 real gaps; fix round A 815648b, Go DeepSeek V4.1 Flash, the manager drove the last four rows after a cut-off: 15/15 killed; mutant records kept off the batch) | — | `QuicHosting` and the save-into-dedicated proof |
| — | proposed | — | (crpg-server) T154c follow-up: tests for mutant survivors c04 (a receipt that meets a full queue goes back to the front, with two or more receipts in the backlog) and h06 (a retry that retires the link reports it) (low) |
| — | proposed | — | (crpg-server) T141: the bind-time host-facts delta reads the turn timer before `bind_v3_peer` records its `now_ms`; pin or change the order. |
| — | proposed | — | (crpg-server) T141: host join/leave for v3 sessions. |
| — | proposed | — | (crpg-script) T141: real-time proposals. |
| — | proposed | — | (crpg-net-quic) T141: QUIC `/3` route. |
| — | covered by T153 and T165 (no crpg-ai work) | — | (crpg-ai) T141: AI driver for real-time. |
| — | proposed | — | (crpg-net, crpg-server, crpg-godot) T143 consumers: preview protocol message, host handler using `from_wire`, HUD; and a line in T141 that its host answers no preview. |
| — | proposed | — | (crpg-data) T142 warning follow-up. |
| — | proposed | — | (crpg-sim) `PreviewWire` also accepts the sequence form (like every crate wire struct); decide whether to refuse it. |

---

## Session 59 batch (mgr/session-59-batch, PR pending)

| Task | Status | Merged | Summary |
|---|---|---|---|
| T037 | contract approved D60 (user, 2026-11-15; option a for the four dependency edges); split T037a → T037b → T037c → T037d → T037e, serial | — | `crpg-server` movement host adapter (`tasks/T037.md`; commits `5c9f1b8`, `fd86eb9`, review fixes `088bfa3`, `9ca5ec7`, cherry-picked onto the batch); fact sheet `tasks/T037-facts.md`; blind draft `tasks/T037-draft-a.md` |
| T037a | done (merged in PR #97, f39d178) | — | `crpg-server` nav binding, route computation, trusted ops |
| T037b | done (implemented, mutant-reviewed, three fix rounds; on the batch mgr/session-62-batch, PR not yet opened) | — | `crpg-server` v4 sessions, positions, pages, `Moved` |
| T037c | done, on the batch (mutant review 111 planted, 39 survived: 15 equivalent or unreachable, 24 real gaps; fix round 2 by free DeepSeek V4.1 Flash, 35f9a36, killed all 24); PR pending | — | `crpg-server` `DeclareMove`, samples, lane-1 egress accounting |
| T037d | done (fix 3 by free DeepSeek V4.1 Flash, verify PASS; re-plant 4/4 killed; on the batch mgr/session-62-batch, PR not yet opened) | — | `crpg-server` lane-1 admission, decisions, receipts |
| T037e | done, on the batch mgr/session-74-batch, PR #98 (809c19a, Go DeepSeek V4.1 Flash after a free-tier quota refusal; contract erratum: K2 moves the goblin, which acts first in first-blood; mutant review 29 planted, 20 killed, 8 equivalent by data, survivors not killable with the contract's literals: follow-up below) | — | `crpg-testkit` authored data through host and v4 client (tests only) |
| — | proposed | — | (crpg-testkit) T037e follow-up: K2/K3 authored values that tell speed, step, step_cost and pool apart (contract revision: step 131072 or step_cost 2, a second pool template, a route longer than one step, a third K3 tick), and K4's vacuous "clears nothing" (mutant survivors; low) |
| T042a | done, on the batch (67a1953; Go DeepSeek V4.1 Flash, attempt 2 after a free-tier quota refusal; Go first-pass review with no findings; mutant review 16 planted, 16 killed); PR pending · merged to master (checked 2026-11-30) | — | `crpg-net` hostile-client suite (`tests/malicious_client.rs`, cases X1–X14 over the eight decoders a client can reach; about 650 test lines), plus a `crpg-net` architecture-doc order correction; contract approved D67 (user, 2026-11-17) |
| T042b1 | done, on the batch mgr/session-77-batch (ea9fc98, Go DeepSeek V4 Pro attempt 1, 18 min; mutant run 8c3dfbc on task/T042b1-i1 by a Go DeepSeek V4.1 Flash driver, 12/12 killed, kept off the batch) · merged to master (checked 2026-11-30) | — | T042b1 (crpg-net tests) hostile-server support module and the four lane-0 delta decoders on the common ops (HA1–HA13) |
| T042b2 | done, on the batch mgr/session-77-batch (d2a89c0, Go DeepSeek V4.1 Flash attempt 1; mutant run 80a3ac8 on task/T042b2-i1 by a Go DeepSeek V4.1 Flash driver, MB 10/10 killed, kept off the batch) · merged to master (checked 2026-11-30) | — | T042b2 (crpg-net tests) the delta decoders on the v2 event, v3 fact and v4 movement ops (HB1–HB11) |
| T042b3 | done, on the batch mgr/session-77-batch (78d5aa0, free DeepSeek V4.1 Flash attempt 1, 13 min; mutant run 89cdac1 on task/T042b3-i1, 9/10 killed, MC2 equivalent because check_begin repeats the check, kept off the batch) · merged to master (checked 2026-11-30) | — | T042b3 (crpg-net tests) 0x81/0x82 downstream frames and the two snapshot bodies (HC1–HC13) |
| T042b4 | done, on the batch mgr/session-77-batch (b2a527f, Go DeepSeek V4.1 Flash attempt 1; mutant run c4f2781 on task/T042b4-i1 by a Go DeepSeek V4.1 Flash driver, MD 10/10 killed, kept off the batch); T042b docs c09e631. T042b is complete (four parts); the cases it leaves out are T042c · merged to master (checked 2026-11-30) | — | T042b4 (crpg-net tests) 0x91 resume and 0xA1 movement downstream (HD1–HD13) |
| T042c | done: T042c1 merged PR #110 (bb1d36c, Go DeepSeek V4 Pro attempt 1; fix A a7e18c1; mutant run 14/14); T042c2 on PR #111 (981cbce, Go DeepSeek V4.1 Flash attempt 1; mutant run dd534ee 7/7) | — | The hostile-server cases T042b leaves out (tasks/T042b.md §Out of scope, first bullet): the QUIC `Welcome` decode and the client's close (`crates/crpg-net-quic`), the Godot bridge's fault mapping and replica refusals (`crates/crpg-godot`); a follow-up hostile-server suite for `crpg-net-quic` and the bridge, for the manager to schedule with D65b |
| T043 | done: T043a merged PR #110 (9611e59, Go DeepSeek V4.1 Flash attempt 1); mutant run on PR #111 (21fd7dd, 7/7) | — | (crpg-server) intent rate/queue policy and rejection codes (E022 ledger), `docs/IMPLEMENTATION_PLAN.md` T043 row |
| — | proposed | — | F-move-rate-hold: online (QUIC) holds a rate-limited movement order like single-player instead of dropping it (T043 Q3; with D65b) |
| — | closed by T040b (tasks/T040.md, approved D70); closed by T040b, proved end to end by T041d G1 | — | (crpg-server) server log line for each rejected client message, with a small "where do server logs go" decision; belongs to T040 or T041 (D67a) |
| T056 | contract approved D63; T056a and T056b done, on the batch mgr/session-74-batch, PR #98 (mutant-reviewed and fixed sessions 62–63) | — | MVP AI in `crpg-ai`: move to nearest hostile and attack, consuming `legal_actions` only. Main open question: sim, rules and core have no hostility notion at runtime (faction is authored data only) |
| — | proposed | — | (crpg-net) announce the nav revision to clients (T037 Reading 4), before T026 |
| — | bind_area_bounds half closed by T040b (approved D70); the place half re-filed below | — | (crpg-server) T040: call `bind_area_bounds` at area load and `place` after transfers and spawns (T037 Reading 5) |
| — | proposed | — | (crpg-server) call `place` after area transfers and spawns (T037 Reading 5), in the first task that adds a server-side spawn or area transfer; re-filed from the T040 row (D70) |

---

## Session 60 batch (mgr/session-60-batch, PR open)

| Task | Status | Merged | Summary |
|---|---|---|---|
| T037a | done (merged in PR #97, f39d178) | `mgr/session-60-batch` | `crpg-server` nav binding, `plan_route`, trusted `move_to`, `halt`, `place`, `host_move`; `crpg-server` → `crpg-nav` edge. DeepSeek V4.1 Flash (OpenCode Go), attempt 1 verify PASS (`d30a600` on the task branch). Claude reviewer (Sonnet 5.5) mutant run: 54 mutants, no code defect, 11 real test gaps (verdict fix). Fix round on the same DeepSeek worker, attempt 2, tests only (`7a7302d`), verify PASS; manager replant of the 13 real-gap mutants: 13/13 killed. |
| T037b | done (implemented, mutant-reviewed, three fix rounds; on the batch mgr/session-62-batch, PR not yet opened) | — | `crpg-server` v4 sessions, positions, pages, `Moved` |
| T056 | contract approved D63; T056a and T056b done, on the batch mgr/session-74-batch, PR #98 (mutant-reviewed and fixed sessions 62–63) | — | MVP AI in `crpg-ai`: move to nearest hostile and attack, consuming `legal_actions` only. Parts: T056a (`crpg-ai`: `Sides`/`SideId`, `host_route`, `point_along`, `decide`; opens the crate, writes its architecture doc and `AGENTS.md`; ~300 + 200 lines), then T056b (`crpg-testkit`, tests only, G1–G19; ~300 fixture + 550 test lines); serial, neither S-set. D62 (user, 2026-11-15): Question 1 (a) — the caller passes a side map (`Sides`); Question 2 — the two test-only edges `crpg-testkit` → `crpg-ai` and → `crpg-nav` approved |
| T152 | done, on the batch mgr/session-74-batch, PR #98 (2c437d0, Go DeepSeek V4.1 Flash, session 61, landed session 76; fix 4f39c06 = ee5dce4, Go DeepSeek V4.1 Flash: a tuple field after ) or ] is not a float literal) | — | T152 (tools/lint) determinism lint covers crpg-ai (full float ban), the T056 contract's manager edit |
| T153 | ready (contract approved D66d; T056 on the batch); brief .agents/briefs/T153.md, Go DeepSeek V4 Pro, slot 1 | — | T153 (crpg-server) MVP AI host driver: drive_ai (tasks/T153.md) |
| T056-draft-b | landed (session 60) | — | `tasks/T056-draft-b.md` (DeepSeek V4 Pro, 570 lines) |
| — | proposed | — | Manager edit T056 implies: add `crpg-ai` to `tools/lint/determinism.py` with the float ban and name it in the root `AGENTS.md` bans |
| — | proposed | — | Manager edit T056 implies: file a `crpg-server` host-driver task (build `Sides`, call `decide`, cap calls per turn, assert `host_route` equals T037a's `plan_route`) |

Go is the main implementer tier again, and the Claude-only review relaxations (no two-keys writer
for non-S-set parts) lapse.

---

## Product scope: any CRPG (D85)

| Task | Status | Merged | Summary |
|---|---|---|---|
| T169 | done: fact pack folded into `docs/research/T169/` (session 126, Claude Sonnet, verify PASS; R19b primary, 78 games in tiers per D85 Q4/Q5; Readings R1–R9 open to T170 and the user) | — | (R) CRPG range research: Part 1 a core/edge/outside list of 40–70 CRPGs; Part 2 the range of designs per system (creation, progression, party, time, space, resolution, injury, inventory, economy, world, survival, narrative, non-combat, UI, multiplayer and modding). Then collate the two passes, citation-check on another lab (`manager/mkcheck.sh`), fold into `docs/research/T169/`, and the user sets the "any CRPG" boundary from the list (H gate) |
| T170 | done (accepted by the user 2026-12-17, session 129; revision 3 + re-review fixes merged into mgr/session-126-batch, PR pending) | — | (A) `architect` (Opus 5.5): product scope and full-stack range ADR (D85 Q1/Q2). States the any-CRPG goal and the whole-game editor scope; makes the game creator a persona equal to P1/P2 (amends ADR-0038 P3); revisits ADR-0029 U2/U4 (closed, data-only UI) and spec §22 (postponed versus blocked); tests every system in T169 Part 2 across kernel, data surface, sim, script, client, editor and extension routes (E023), each marked supported, gap or game-creator hook; lists follow-on contracts. H-accept |
| T171 | open; T171b1a merged on the S174 batch, b to k after the playable rest (D114); T171a (F2) in design, split into T171a1 (equipment, rests), T171a2 (creation, progression) and T171a3 (reactions, damage routing, target stats): a1 contract approved (D107, clock in seconds), built, reviewed and merged (PR #130); a2 contract approved (`tasks/T171a2.md`, D108), built (parts a to h), reviewed, schema approved by the user 2026-12-28 and merged into the session batch (`cb656a8b`); a3 contract approved (`tasks/T171a3.md`, D109), built (parts a to h), reviewed and merged into the session batch (`4b0bfcce`), schema approved by the user (D113); T171b (F3) after it (D106), split into T171b1 (records, items, rests; contract `tasks/T171b1.md` reviewed and approved, D110, after T171a3), T171b2 (reactions, damage routes, target stats; contract `tasks/T171b2.md` reviewed and approved, D110, after T171b1), T171b3 (creation, levelling; contract `tasks/T171b3.md` reviewed and approved, D112, after T171b1), T171b7 (a pre-made may have another movement speed: `create.commit` rebuilds the mover instead of refusing `create.premade_movement`; amends T171a2's store table; after T171b3; user, 2026-12-29), T171b8 (an item or ability use awards XP for good, with a warning when nothing limits it; D112; S-set schema; contract to write, after T171b3), T171b4 (item catalog in fights), T171b5 (`leaves_reach` reactions) and T171b6 (`crpgc` and `crpg-script` settle an open reaction window; before any campaign carries an `ask` reaction); T171c–e (F4, F5 onward) still after the F0 contracts (ADR-0039 A0) | — | (C) Data families T170 names, before M11: at least character creation, progression, inventory and equipment, rests, derived stats, damage dice, reactions; a non-PF2e ruleset (T109 reshaped) exercises them |
| T172 | high findings checked, none blocks (`docs/reviews/F1-m6-contract-audit.md`); question 5 answered (D100): every kind, row T217 (ADR-0039 row F1; accepted 2026-12-17) | — | Audit the approved M6 contracts (T103, T059, T061, T110, T168) and the M6 plan rows against T170; report each narrow assumption with a fix. D85 Q3 (a) holds new M6 contracts until then |
| T168b2 | open | — | (`crpg-server` tests) Two low test gaps from T168b's review: the TurnTimer pass trigger, and several commands in one pump |
| T168d-tests | open, deferred under the Claude-only review policy | — | (`crpg-godot` tests) Two-keys tests for T168d: `pages_contract.rs` is an empty module |
| T173 | open, needs a decision | — | (`tools/agents/authorbench`) `test_authorbench.py` expects 23 schemas, there are 24 since T167b (`prop`); not in CI; the frozen baseline text also says 23. Decide: update the count and the baseline text, or pin the baseline to its 23-schema set |

### ADR-0039 follow-on contracts (F0 and S rows; ids assigned session 129)

One row per ADR-0039 Follow-on row; a row naming two crates is one task per crate (suffix a, b). Order and dependencies: the ADR's Order rules and Depends-on column.

| Task | Status | Merged | Summary |
|---|---|---|---|
| T174 | done (PR #120, 871f5008) | — | ADR-0039 S0a: Server fence walks the source tree (`crpg-server` (tests); kind C; depends on Acceptance) |
| T175 | done (PR #120, 871f5008) | — | ADR-0039 S0b: Sim content scans walk directories (`crpg-sim` (tests); kind C; depends on Acceptance) |
| T176 | done (PR #120, 871f5008) | — | ADR-0039 F0x: Interim dedicated-server guard (`crpg-server`; kind C; depends on Acceptance) |
| T177 | done (PR #120, 871f5008) | — | ADR-0039 F0d-1: Host split, part 1 (`crpg-server`; kind C; depends on S0a) |
| T178 | done (PR #120, 871f5008) | — | ADR-0039 F0d-2: Host split, part 2 (`crpg-server`; kind C; depends on F0d-1 (T177) and T207) |
| T179 | done (PR #120, 871f5008) | — | ADR-0039 F0d-3: Shared server test support (`crpg-server` (tests); kind C; depends on F0d-1) |
| T180 | done (PR #120, 871f5008) | — | ADR-0039 S1: Sim combat split (`crpg-sim`; kind C; depends on S0b) |
| T181 | done (PR #120, 871f5008) | — | ADR-0039 F0a: Rules view of a record (`crpg-sim`; kind C; depends on S1) |
| T182 | done (PR #120, 871f5008) | — | ADR-0039 F0b: Operation path in the sim (`crpg-sim`; kind C, S; depends on F0a; F0q (data step: the engine namespace constant)) |
| T183a | done (PR #120, 871f5008) | — | ADR-0039 F0r part a: the predicate in the sim (crpg-sim; kind C, S; contract approved D93) |
| T183l | done (PR #120, 871f5008) | — | ADR-0039 F0r companion of T183a (crpg-cli; one unit with T183a, same worker and session; see tasks/T183.md) |
| T183g | done (PR #120, 871f5008) | — | ADR-0039 F0r companion of T183a (crpg-game; one unit with T183a, same worker and session; see tasks/T183.md) |
| T183o | done (PR #120, 871f5008) | — | ADR-0039 F0r companion of T183a (crpg-godot; one unit with T183a, same worker and session; see tasks/T183.md) |
| T183n | done (PR #120, 871f5008) | — | ADR-0039 F0r companion of T183a (crpg-net, tests; one unit with T183a, same worker and session; see tasks/T183.md) |
| T183p | done (PR #120, 871f5008) | — | ADR-0039 F0r companion of T183a (crpg-script, tests; one unit with T183a, same worker and session; see tasks/T183.md) |
| T183t | done (PR #120, 871f5008) | — | ADR-0039 F0r companion of T183a (crpg-testkit, tests; one unit with T183a, same worker and session; see tasks/T183.md) |
| T183b | done (PR #120, 871f5008) | — | ADR-0039 F0r part b: fight liveness follows the predicate (crpg-sim; kind C, S; D93 Q1 A) |
| T183c | done (PR #120, 871f5008) | — | ADR-0039 F0r part c: `Sides::hostile` reads the predicate (crpg-ai; kind C) |
| T183d | done (PR #120, 871f5008) | — | ADR-0039 F0r part d: the AI and the sim agree (crpg-testkit; kind C) |
| T183f | done (PR #120, 871f5008) | — | ADR-0039 F0r part f: the definition fills the spec (crpg-game; kind C; D93 Q2 A) |
| T184a | done (PR #121, 19d65704) | — | ADR-0039 F0c-1 part a: the store vocabulary and campaign state (crpg-sim; kind C; contract approved D95) |
| T184b | done (PR #121, 19d65704) | — | ADR-0039 F0c-1 part b: the Campaign container, its wire form and hash (crpg-sim; kind C, S; D95 Q1 A) |
| T184c | done (PR #121, 19d65704) | — | ADR-0039 F0c-1 part c: operations through the campaign (crpg-sim; kind C, S) |
| T184d | done (PR #121, 19d65704) | — | ADR-0039 F0c-1 part d: the area.travel built-in (crpg-sim; kind C, S) |
| T184e | done (PR #121, 19d65704) | — | ADR-0039 F0c-1 part e: no silent scope, AT11 (crpg-sim; kind C) |
| T184f | done (PR #121, 19d65704) | — | Review follow-up to T184d (`crpg-sim` tests; kind I): D2's fixture never advances area `a`'s tick, so a travel `Operation` journaled at tick 0 or at the destination's tick passes; add a D2 row with `a` ticked first (Claude reviewer low, S144) |
| T185 | done (on the S147 batch) | — | ADR-0039 F0c-2a: Quest move, step 1 (`crpg-sim`; kind C, not S; one part, two keys; depends on F0c-1) |
| T186 | done (PR #120, 871f5008) | — | ADR-0039 F0p: Section A data fields (`crpg-data`; kind C, S; depends on Acceptance) |
| T187a | done (PR #120, 871f5008) | — | ADR-0039 F0q: Executable set and `not_executed` (`crpg-data`; kind C; depends on Acceptance (script step: the data step)) |
| T187b | done (PR #120, 871f5008) | — | ADR-0039 F0q: Executable set and `not_executed` (`crpg-script`; kind C; depends on Acceptance (script step: the data step)) |
| T188 | done (PR #120, 871f5008) | — | ADR-0039 F0s: Content limits in the loader (`crpg-data`; kind C; depends on F0q (crate order)) |
| T189 | done (PR #120, 871f5008) | — | ADR-0039 F13a: The `crpg.actions/1` package document (`crpg-data`; kind C; depends on F0q (crate order)); verified, two-keys tests and Claude review done, waits on the user's schema review |
| T190a | done (batch `mgr/session-147-batch`, `9ccabadc`) | — | ADR-0039 F0c-2b: Quest move, step 2: `advance_staged` and `PageContext` over `StagedState` (`crpg-script`; kind C; depends on F0c-2a) |
| T190b | done (batch, `f9b075f4`) | — | ADR-0039 F0c-2b: the `crpg-game` caller of `advance` (`crpg-game`, tests only; depends on T190a) |
| T213 | open | — | ADR-0039 F0c-2b2: Quest move, step 2b: delete the `advance` adapter (`crpg-script`; kind C; depends on F0f; before F0c-2d) |
| T214 | done on the S152 batch, PR #124 (T214a `c8aab800` DeepSeek Flash Go attempt 1, MiMo review ready-for-pr; T214b `b0f65376` DeepSeek Flash Go attempt 1, manager-reviewed) | — | F1-04, F1-05: create, address and plan `crpg.actions/1`, and let an `on` page use its declared actions, checks and operations (`crpg-edit`, then `crpg-cli`; kind C; depends on F13a) |
| T215 | contract approved (D101), ready | — | F1-06, D87 Q3: an `on` page with no area goes into the entry area's triggers, so it runs (`crpg-edit`; kind C; depends on —) |
| T216 | done on the S152 batch, PR #124 (`72af79b4`, `796b16a0`; attempt 2 added the mutation-proved set-after-locale test) | — | F1-01: `create ruleset` without `from`, a minimal valid ruleset (`crpg-edit`; kind C; before T110's contract) |
| T217 | T217a done on the S157 batch (`tasks/T217.md`, B7 erratum); `new campaign` split to T228 | T214, T216 (done) | D100 item 5 (T172 question 5; F1-23): `crpgc new` offers every document family that has a create recipe (`crpg-cli`; kind C) |
| T218 | done on the S152 batch (`3083e0df`) | — | CRPG Atlas Phase 0: tool-evaluation spike, graph schema and sample graph (`docs/architecture-explorer/`, `tools/crpg-atlas/spike/`; no engine crate; Claude Sonnet implementer, 1 attempt plus a resume at the turn cap) |
| T219 | done on the S152 batch (`c29226a9`, `7e2b9f3b`) | — | CRPG Atlas Phase 1 step 1: renderer spike, React Flow + ELK and Cytoscape pages over `sample-graph.json` (`tools/crpg-atlas/spike/render/`, tool-evaluation §9; CDN-pinned, no npm; DeepSeek V4.1 Flash free, attempt 2 after a 404 CDN URL; manager checked both pages in headless Chrome) |
| T220 | done on the S152 batch, PR #124 (`02459442`; Go MiMo attempt 4 wrote it and quit mid-run, the manager committed and ran two byte-identical full runs, 13.5 and 15 min) | — | CRPG Atlas Phase 1a: whole-workspace graph extractor to gitignored `.atlas/graph.json` (`tools/crpg-atlas/analyzer/`; brief `.agents/briefs/T220.md`; Rust lane) |
| T221 | done on the S152 batch (`cf92b6f5`) | — | CRPG Atlas Phase 1b: agent query CLI `tools/crpg-atlas/atlas.py` (status, where, deps, tests, why, evidence) with freshness check; `docs/architecture-explorer/agent-interface.md` (DeepSeek V4.1 Flash Go, first attempt after a Muse Spark free infra refusal) |
| T222 | done on the S154 batch (`c2fa5ca0`; Go DeepSeek V4.1 Flash attempt 1, 23 min; manager-reviewed on the real graph) | T220 (done) | CRPG Atlas Phase 1c: offline browser (React Flow + ELK, esbuild bundle) under `tools/crpg-atlas/web/` and `tools/crpg-atlas/serve.py`; follow-up: labels too small at fit zoom |
| T223 | done on the S156 batch (`docs/architecture-explorer/measurement.md`): 12 Go DeepSeek Flash runs, outcomes equal (6/6 each arm; T185's four `docsig` failures came from its copied brief's date); **no assisted run called the Atlas**, so it measured an unused brief line; next measurement needs a pre-answered brief (user question) | T220, T221 (done) | CRPG Atlas Phase 1d: baseline-versus-assisted agent comparison on a few finished tasks |
| T224 | done on the S152 batch, PR #124 (`838f55d3`) | — | `oc.py`: standing foreground/timeout/commit prompt, `no-finish` model-fault cause for uncommitted runs, untracked `.atlas/` and `target/` ignored by slot occupancy (user request 2026-12-26) |
| T225 | done on the S154 batch (`57e7de0a`; manager) | T221 (done) | `brief.py`: every worker brief's "Read first" names the CRPG Atlas query CLI before grep |
| T226 | done on the S155 batch (Go DeepSeek V4.1 Flash attempt 1, 12 min) | T220 (done) | CRPG Atlas: orphan check resolves `#[path]` targets from the declaring file, treats a `mod.rs` target's directory as explained, lists each unexplained file once |
| T227 | done on the S155 batch (Go DeepSeek V4.1 Flash attempt 1, 11 min; headless Chrome check on the real graph) | T222 (done) | CRPG Atlas browser: larger node boxes and label fonts, tighter overview spacing, readable at fit zoom |
| T228 | open, after T103g and T059d | T103g, T059d | ADR-0038 K1, split from T217 by D104: `crpgc new campaign <dir> --template <name>` writes a starter campaign from an engine template; decide there whether the copy renews ids and rebuilds both locks (K1 vs T103g), and roll back on failure (`crpg-cli`; kind C) |
| T229 | brief section done (S157 batch); T229b done on the S159 batch: facts per owned file (outline, uses, used by, tests), free DeepSeek Flash attempt 1 PASS; the 12-run rerun is done (2026-12-28, `docs/architecture-explorer/measurement.md`): all 12 passed, the Atlas arm used 11% fewer steps, within the noise; the section stays in every brief | T223 (done), T225 (done) | CRPG Atlas Phase 1d rerun: `brief.py` pastes `atlas.py where|deps|tests` answers (at most ~40 lines) for the contract's Interface and Owns names into the brief (`tools/agents`, tests in `tools/agents/tests`), then T223's 12 runs again with the pre-answered arm, T185's brief date fixed; append the result to `docs/architecture-explorer/measurement.md` |
| T230 | done on the S164 batch (`7d79a268`): Go DeepSeek Flash attempt 1 | — | `Document::Ruleset` holds a `Box<Ruleset>` (`crpg-data` and its call sites; kind C; before T171a3 parts b to h) |
| T191a | done on the S159 batch (S-set approved, D107) | — | ADR-0039 F0i-1: Page bridge, sim step: a staged operation entry on `StagedState` and the wider guard of `Campaign::run_script` (`crpg-sim`; kind C, S; depends on F0b, F0c-2a; split approved by the user 2026-12-25) |
| T191b | contract approved (D102), ready (T191a on the S159 batch) | — | ADR-0039 F0i-2: Page bridge, script step (`crpg-script`; kind C; depends on F0i-1, F0c-2b) |
| T191c | open (D113); contract to write | — | T200 D1 (A): `commit_page_batch` lets an entity spawned and despawned in one batch through; every other refusal stays (`crpg-sim`; kind C, S; depends on T191a; before T200c) |
| T192 | done (PR #120, 871f5008) | — | ADR-0039 F0k: Campaign-directory walker (`crpg-persist`; kind C; depends on Acceptance) |
| T193 | done (PR #120, 871f5008) | — | ADR-0039 F0j-1: The `crpg-game` crate (`crpg-game` (new), `tools/lint`, root `AGENTS.md` (one new-crate task, as T152 was); kind A (H-dep), then C; depends on F0p, F0q (data step), F0s) |
| T194a | done (PR #121, 19d65704) | — | ADR-0039 F0j-2 part a: the unsupported_variable_scope code (crpg-data; kind C; one unit with T194b; D95 Q2 A) |
| T194b | done (PR #121, 19d65704) | — | ADR-0039 F0j-2 part b: its editor hint (crpg-edit; kind C; one unit with T194a) |
| T194c | done (PR #121, 19d65704) | — | ADR-0039 F0j-2 part c: operation table and compile's page-call and variable checks (crpg-game; kind C) |
| T194d | done (PR #121, 19d65704) | — | ADR-0039 F0j-2 part d: the per-host interpreter build (crpg-game; kind C). For F13's contract: compile's stage 5 judges pages with `PageVocabulary::builtin()` (`compile.rs:122`), so no page that calls a host extra compiles yet; F13 must lift that and add the test that kills the `vocabulary` to `builtin()` mutant in `build_interpreter`, equivalent until then |
| T195 | done (PR #120, 871f5008) | — | ADR-0039 F0e: Host: one operation entry (`crpg-server`; kind C, S; depends on F0b, F0d-2, F0d-3) |
| T195a | done (PR #120, 871f5008) | — | ADR-0039 F0e part a: Accepted evidence (crpg-server; kind C, S) |
| T195b | done (PR #120, 871f5008) | — | ADR-0039 F0e part b: the one operation entry (crpg-server; kind C, S) |
| T195c | done (PR #120, 871f5008) | — | ADR-0039 F0e part c: `Intent::Operation` and AT20 (crpg-server; kind C, S) |
| T211 | done (PR #120, 871f5008) | — | crpg-data follow-ups: duplicate faction relation refused (D91 Q2 A, T183 Reading 15); `/relations` not_executed owner F0r→F0l; `/faction` row deleted and `/stats/*` narrowed (T193c follow-up) (`crpg-data` + companions; kind C) |
| T212 | done (PR #121, 19d65704) | — | F0c-1 follow-up: the three campaign-variable `not_executed` rows say "not read or written until var.set" with owner F4, and the `on_rest` row's owner is F0i (T184 and T195 "Manager edits", D95/D92) (`crpg-data`; kind I) |
| T196a | done (batch, `a2be085d`) | — | ADR-0039 F0l part a: entry encounters and rulesets on `GameDefinition` (`crpg-game`; kind C; depends on —) |
| T196b | done (batch, `d6bcd2bd`) | — | ADR-0039 F0l part b: the `crpg-game` edge, `Bootstrap` and `Host::attach` (`crpg-server`; kind C; depends on —) |
| T196c | done (batch, `e98357b5`) | — | ADR-0039 F0l part c: `Host::start` and seat grants (`crpg-server`; kind C; depends on T196a, T196b) |
| T196d | done on the S156 batch: Go DeepSeek Flash attempt 1 PASS 10.9 min; Go MiMo review `fix` (code right, 4 test gaps); attempt 2 PASS 9.1 min added 3 tests and 1 assertion, each mutation-proved | — | ADR-0039 F0l part d: the one AI driver (`crpg-server`; kind C; depends on T196c) |
| T196e | done on the S159 batch (S-set approved, D107) | — | ADR-0039 F0l part e: save header v2 and the attach gate (`crpg-server`; kind C, S; depends on T196d) |
| T196f | done on the S164 batch (`0703b903`): Go DeepSeek Flash attempt 1, review clean | — | ADR-0039 F0l part f: `serve` in the library, and `load_definition` (`crpg-server`; kind C; depends on T196e) |
| T196g | done on the S164 batch: Go DeepSeek Flash twice, then a Go MiMo fix run; review clean after one manager edit | — | ADR-0039 F0l part g: the binary on a campaign directory (`crpg-server`; kind C; depends on T196f) |
| T196h | done, on `mgr/session-172-batch` (Go MiMo twice out of steps, finished by Go DeepSeek Flash) | — | ADR-0039 F0l part h: `game_parity`, server half (tests) (`crpg-server`; kind C; depends on T196g) |
| T196i | done, on `mgr/session-172-batch` (Go DeepSeek Flash, 2 runs) | — | ADR-0039 F0l part i: delete the `/relations` `not_executed` row (`crpg-data`; kind C; depends on T196g) |
| T197 | open | — | ADR-0039 F0m-1: Godot embedding on the definition (`crpg-godot`; kind C; depends on F0l, F0k) |
| T198 | open | — | ADR-0039 F0m-2: Godot single-player save and load through `attach` (`crpg-godot`; kind C; depends on F0m-1) |
| T199a | done (batch, `57f8dc1b`) | — | ADR-0039 F0n part a: the shared walker in the CLI (`crpg-cli`; kind C; H-dep approved D98; depends on —) |
| T199b | open | — | ADR-0039 F0n part b: the compile manifest and snapshots (`crpg-data`, test files only; kind C; depends on T199a) |
| T199c | done on the S156 batch: Go DeepSeek Flash attempt 1 PASS 11.5 min; keys Go MiMo PASS 10.6 min (8 tests agree; Muse Spark refused `model`); Go MiMo review `fix`, 5 low (plain-mode halves of V3/V5/V6/V8/V9) accepted: the keys file asserts both renderings | — | ADR-0039 F0n part c: `validate` is the compile, two keys (`crpg-cli`; kind C; H-dep approved D98; depends on T199a, T199b) |
| T199d | done on the S174 batch | — | ADR-0039 F0n part d: the combat commands on the definition (`crpg-cli`; kind C; depends on T199c) |
| T200 | contract approved (`tasks/T200.md`, D113); T200a built, reviewed and merged on the S175 batch (D116); T200b reviewed and merged on the S175 batch (D118); c to f after the playable step (D114) | — | ADR-0039 F0f: Host holds the `Campaign` (`crpg-server`; kind C, S; depends on F0l, F0c-2b, F0i-2) |
| T201 | open | — | ADR-0039 F0c-2c: Quest move, step 4 (`crpg-godot` (tests); kind C; depends on F0f) |
| T202 | open | — | ADR-0039 F0c-2d: Quest move, step 5 (`crpg-sim`; kind C, S; depends on F0c-2c, F0c-2b2) |
| T203a | done on the S159 batch: protocol v5 wire core, two keys, H-filter review gaps closed (S-set approved, D107) | — | ADR-0039 F0g part a: v5 wire core: version 5, intent frame, `Call`, `WireValue`, `OperationResult`, refusal codes (`crpg-net`; kind C, S, H-filter; depends on —) |
| T203b | ready (S, H-filter: Claude) | — | ADR-0039 F0g part b: `PreviewAnswer` (`crpg-net`; kind C, S, H-filter; depends on T203a) |
| T203c | open | — | ADR-0039 F0g part c: the four seat ops' wire (`crpg-net`; kind C, S; depends on T203b) |
| T203d | open | — | ADR-0039 F0g part d: the per-seat filter `seat_v5` (`crpg-net`; kind C, S, H-filter; depends on T203c) |
| T203e | open | — | ADR-0039 F0g part e: `pool_v5` and `replica_v5` (`crpg-net`; kind C, S; depends on T203d) |
| T204 | open | — | ADR-0039 F0h: Host v5 sessions (`crpg-server`; kind C, S, H-filter; depends on F0f, F0g) |
| T204r | contract approved (`tasks/T204r.md`, D116); r5, r3 and r1 merged on the S175 batch (D119); r2 signed off and merged on the batch (D121); r4 building | — | D114, D115: the first playable rest: v5 receiver slice (`crpg-net`), `encounter.release` (`crpg-sim`), v5 sessions and the release policy (`crpg-server`), rest demo data, bridge and Rest scene (`crpg-godot`, `apps/client`); kind C, S; r2 and r4 after T200a |
| T204s | open | — | D116 (3A): each ruleset says whether a dead creature may rest; today it may (T182e) (`crpg-data`, `crpg-sim`; kind C) |
| T231 | merged on the S175 batch | — | Flaky CI test `movement_silent_loss_then_resume` (`crpg-server`, test only): the last wait never pumps the host, so a second receipt stays queued when the first is still unwritten; pump while reading, same deadline |
| F11r | decisions answered (D120: A for all five); split-party check passed (`docs/reviews/F11r-split-party-check.md`); contract `tasks/F11r.md` ready, code after T204r4 | — | D114: the first playable travel: one active area at a time, Glade in the rest demo, a Travel button (`crpg-server`, data, `crpg-godot`, `apps/client`); kind C, S; after T200b and T204r |
| T205 | open | — | ADR-0039 F0m-3: Godot reads offers from its link (`crpg-godot`; kind C; depends on F0h; F0c-2c (crate order)) |
| T206 | open | — | ADR-0039 F0o: Bridge: generic verbs and columns (`crpg-godot`; kind C; depends on F0h, F0m-3) |
| T207 | done (PR #120, 871f5008) | — | D88 Q2: Narrow the `host/` production globs to explicit imports and trim `host.rs`'s import block (`crpg-server`; kind I; depends on F0d-1 (T177)) |
| T208 | done (PR #120, 871f5008) | — | D88 Q2: Narrow the `combat/` production globs to explicit imports and trim `combat/mod.rs`'s import block (`crpg-sim`; kind I; depends on S1 (T180)) |
| T209 | done (PR #120, 871f5008) | — | ADR-0039 S2: Sim history split, move-only (`crpg-sim`; kind C; depends on S1) |
| T210 | done (PR #120, 871f5008) | — | Tooling follow-up (`tools/tests`; kind I): `test_authorbench.py:173` pins 23 schema files but the tree has more since T167b; count them from the brief's source or update the pin and its brief text (line 125) |
| T188c | done (PR #120, 871f5008) | — | Review follow-up to T188 (`crpg-data` tests; kind I): two low test gaps from the Claude review: pin the entries-before-depth/file/total precedence, and put a malformed document before the over-limit one for Depth, FileBytes and TotalBytes so an interleaved check fails |
| T189d | done (PR #120, 871f5008) | — | Review follow-up to T189 (`crpg-data` tests; kind I): two low test gaps from the Claude review: a trigger id equal to an action, check or operation id is accepted (triggers are a separate list); pin the remaining list orders (operations before triggers, checks before operations, rule (6) across checks and operations); also fix `docs/architecture/crpg-cli.md:177`'s stale stem count |

Ready here means the contract may be written now.

## Carried decisions and blockers

- **quinn dedup window (quinn-rs/quinn#2710).** ADR-0004 flags it unresolved.
  It does not block T018, which uses the in-memory transport — it blocks the
  *quinn* transport that follows T018. Decide (carry a patch, or wait on
  upstream) before that task is written.
- **NAT traversal.** T002b confirmed a server behind an unmodified home router
  is unreachable, as spec §7.7 anticipated. Scoped future work: a UPnP/IGD
  client (`igd` crate) or documented manual port forwarding for operators.
  Not on the critical path until there is a real server to reach.
- **ADR-0006 Accepted** on 2026-09-04. Its four decisions (generational arena
  in `crpg-core`, `Fx16_16` saturating/floor, PCG32 sub-streams in a
  `BTreeMap`, interned ids runtime-only) govern T006a–e, T007, T008a/b and T014.
  No longer a blocker.
- **Deferred decision tasks (E-series).** Human-decision, doc-only; detail
  lives in `tasks/ENNN.md`. Status: `done` · `open` · `deferred` (a recorded decision to postpone, not pending).

| Task | Status | Blocks | Summary |
|---|---|---|---|
| E001 | done | — | Event ownership → A′ (ADR-0008) |
| E002 | done | — | Single `EntityId` in core (spec §2.4 fix) |
| E003 | done | — | Contracts are definitions only; `Transport` permanently net-local (D01, option B); spec reconciled 2026-09-30 by T032. E017 residuals stay open |
| E004 | done | — | One-task-one-crate → split (T008a sim / T008b testkit; later splits at Stage 2) |
| E005 | done | — | Testkit is a one-way integration consumer; lower-layer integration tests live there |
| E006 | done | — | `f64`-in-sim → banned (E006-A: `no-f64` lint for sim) |
| E007 | done | — | ADR policy: Decision never rewritten; supersede by new ADR or dated appended note; exact status vocabulary (T032, 2026-09-30; template `docs/adr/0000-template.md`). Architecture README pointer is a follow-up |
| E008 | done | — | Instruction (not wall-clock) event budget |
| E009 | done | — | ADR-0008 residue (sketch, diagrams, §24 text) |
| E010 | done | — | Budgets selected in D17 (1024 nodes, 100,000 units per slice, depth 32, 2 MiB Lua state, no wall clock); loader strip list corrected; spec reconciled by T033 (2026-09-30) |
| E011 | done | — | Determinism-scope ADR-0009 (replay, not lockstep) |
| E012 | done | — | Naming/placement: `crpg-server` host library + dedicated binary, client/editor Godot projects over `crpg-godot` (D02; spec reconciled by T032, 2026-09-30). E022 interfaces and capability-gated smoke obligations stay open |
| E013 | done | — | Spec (T032) and README (T033) diagrams match `ALLOWED`; "core" vs "simulation stack" defined (2026-09-30) |
| E014 | done | — | `World: Serialize` vs interned-handle caveat (skeleton-only serde) |
| E015 | done | — | Replica/prediction model + `Timeline` owner (buffer outside sim) |
| E016 | done | — | Entity/aggregate documents, lock authorities, package ids, tick waits |
| E017 | done | — | Direction decided in D01 and the T018/T021 as-built wire; spec §§5.2, 6.2, 7.2–7.6 reconciled by T033 (2026-09-30). The named evolution queue (T019–T029b) carries the residual work |
| E018 | done | — | Capability model selected in D03 (invitation credentials, pinned certificates, explicit grants, separate fail-closed control protocol, allowlisted client manifest); spec reconciled by T033 (2026-09-30). Implementation belongs to the owning tasks |
| E019 | done | — | D06: measure before enforcing ceilings; perf rows marked aspirations, 1000-entity/60 fps/no-LOD combination dropped; bench row added below (T033, 2026-09-30) |
| E020 | done | — | Gates 7–13 activate with capabilities; T009c supersedes its Linux-only T009a gate assignment |
| E021 | done | — | §15.1 example labelled illustrative-only; retrospective `tasks/T004.md` backfilled from git evidence (T032, 2026-09-30) |
| E022 | done | — | API-shape ledger added below (owner, prerequisite, phase per shape) with a spec §11.3 pointer (T033, 2026-09-30). The shapes themselves stay unspecified until their tasks |
| E023 | deferred | native extensions | Native loading/ABI and signing/packaging deferred by D07; portable data and sandboxed scripting are the extension path for current milestones |

## API-shape ledger (E022)

Owners, prerequisites and phases for the server/editor/bridge shapes named in
spec §§9–11. A row is a place in the queue, not a design; each shape is pinned
by its owning task's contract. Added 2026-09-30 by T033 from D01–D18.

| Shape | Owning crate(s) | Prerequisite | Phase |
|---|---|---|---|
| Host sessions, epochs, grants, capture/checkpoint | `crpg-server` | T022 (ADR-0022) | 4 |
| Network handshake: pinned certificate + invitation credential | `crpg-net-quic` (T023; ADR-0024), `crpg-server` (T023b) | T022, T023s, T030 evidence, D03 | 4 |
| Intent rate/queue policy and rejection codes | `crpg-net` (wire), `crpg-server` (policy) | T018 as built; T022 | 4 |
| Replica storage, delta application, engine-neutral read queries | `crpg-net` | T024, T027b | 5 |
| Engine-facing replica/presentation objects, `net_id`↔`EntityId` view | `crpg-godot` | replica queries above | 5 |
| Interpolation buffer and own-movement prediction | `crpg-godot` | T026p, movement spec (D24) | 5 |
| `EditCommand`, receipts, diagnostics, undo (headless first) | `crpg-edit` | data APIs (T010–T013, T029a) | 6 |
| Privileged control protocol (GM/admin), live-edit conflicts; must let an owner or GM use `level.award` and `level.grant` (D108) | `crpg-net` + `crpg-server` | T022, T023, D03 | 6 |
| Optional `crpgc apply` over the edit command API | `crpg-cli` | `EditCommand` above | 6 |
| FFI surface (§11.3) object types, errors, threading | `crpg-godot` | edit and replica APIs above | 5–6 |
| Client presentation-manifest export / import, strip leak test | `crpg-data` export, host distribution, client import | D03 | 7 |
| Native extension signing, trust root, loading | — | deferred (D07, E023) | later |

Measured performance work (E019/D06): subsystem-owned deterministic workload
APIs (minimal-d6 combat, srd-lite combat, eight-peer filtered replication,
snapshot assembly) first, then a thin `crpgc bench` wrapper in `crpg-cli`;
controlled-runner baselines per target/toolchain/profile/hardware before any
threshold becomes a gate.

## Not yet numbered

Small items from spec §19.1 that do not yet have a task file, roughly in the
order they become available: canonical JSON writer (§19.1 #11, part of T010),
`crpgc new` (#10, T013), `DiceExpr` (#15, T015), `OutcomeTable` (#16, T015),
`ResourcePool` (#17, T015), the Lua sandbox module (#18, `crpg-script`), codec
round-trip (#19, T018), simulated transport (#20, T018), Recast bake (#21),
Godot proxy spawning (#22), interpolation buffer (#23), editor tree (#24),
generated property form (#25), problems panel (#26).

Follow-up to review (user, 2026-10-05, T039 Q4): T039 loads a save only into the exact campaign version that produced it. Revisit whether saves should load into newer compatible campaign versions; that needs a save-migration rule, which is its own task.

Deferred input-hardening requirements (S001; land with the tasks that own
them, not here): T010 `crpg-data` loader caps — campaign JSON file size and
nesting-depth ceilings (`serde_json` recursion is a stack-overflow DoS); T018
`crpg-net` postcard decode caps — message size and `Vec`/`String` length
ceilings (a hostile length field is an OOM), complete for the implemented v1
vocabulary in PR #16 (`2fc54b7`: 4 KiB intent / 64 KiB delta frames, 256 delta
operations and 256-byte strings; string allocation is frame-bounded before its
field-length rejection; future vocabularies inherit separate
bound-before-allocation obligations); `SnapshotBackend`
(`crpg-persist`) decompression-bomb cap on `zstd` saves — input size *and*
decompressed-size ceiling.

Missing scaffolding from the workflow plan §15 checklist, none of it blocking:
`tools/preflight.ps1` (+ `.sh`) (on branch via T031), `docs/adr/0000-template.md`
(on branch via T032), per-crate
`AGENTS.md` beyond the five that exist (`crpg-core`, `crpg-sim`,
`crpg-testkit`, `crpg-cli`, `crpg-data`), and a self-hosted runner for the
slow CI layer.

`docs/architecture/` now exists, with its README and five docs
(`crpg-core.md`, `crpg-sim.md`, `crpg-testkit.md`, `crpg-cli.md`,
`crpg-data.md`). Spec
§15.6's rule — "if a crate has no architecture doc, it is not ready for agent
work" — is a readiness gate rather than a documentation quota, so the remaining
ten docs are **due with the first task that puts real code in each crate**,
not written up front against designs that have not been decided.
`docs/architecture/README.md` holds the index and the per-crate status.

**Every task that opens a crate carries this in its definition of done**,
alongside the crate's `AGENTS.md`:

```
- [ ] `docs/architecture/<crate>.md` written (or extended, if it exists),
      and its row in `docs/architecture/README.md` updated
- [ ] Agent log entry added (date · agent · 1–2 sentence why)
```

Spec §14 also lists `docs/contracts/` and `docs/guides/`, which still do not
exist. Unlike the architecture docs, no stated gate depends on them: contracts
are meaningful once `crpg-contracts` has traits in it, and authoring guides
once there is a campaign format to author against. They stay on the scaffolding
list above rather than being a rule the project is failing to keep.

| Task | Status | Merged | Summary |
|---|---|---|---|
| — | done | — | M4 exit gate: accepted by the user 2026-11-30 (Q1) once PR #111 was green (`43dfe87`); report `docs/reviews/M4-exit-gate.md` |
| — | flake, open | — | (crpg-net-quic) `tests/quic_gaps.rs:95` `outbound_host_wide_cap_filled_across_connections` (T120) failed once on ubuntu CI, run 46398056263 (2026-11-30); rerun, do not charge the worker |
| — | flake, open | — | (crpg-net-quic) QUIC case 13 (T098 record) failed again on windows CI, run 46393420996 (2026-11-30) |

## Integration gate activation

E020 rejects skipped green placeholders. The unavailable spec §15.4 gates
remain backlog obligations and become mandatory with these capabilities:

| Step | Activates with |
|---|---|
| 7 schema drift | T010 schema generation |
| 8 fixture/ruleset validation | T011's per-crate data + CLI split |
| 9 golden replay | T009a implementation corrected by T009c: independent Windows/MSVC and Linux/GNU comparisons in the existing workspace-test matrix |
| 10 save/load equivalence | T039 (on branch): `crates/crpg-server/tests/host_save.rs` file-backed host save/load continuation cases (`file_save_load_equivalence`, `repeated_restarts_match_uninterrupted_run`, `older_save_resumes_from_its_own_point`, each V1 and V2) in the existing `cargo test --workspace --locked` job on Windows/MSVC and Linux/GNU; per-target, in-process equivalence on the T022 fixture authority, no golden. Campaign-wide breadth (spec §8 "every fixture campaign") moved to T070 (user, M4 exit Q2, 2026-11-30; T041 built none) |
| 11 performance | E019 benchmark task |
| 12 product builds | Each real binary task: Windows client/editor/server and Linux headless server artifacts; no placeholder jobs |
| 13 integrated smoke | embedded: crpg-testkit desync D5; dedicated (Windows and Linux): crpg-server dedicated_smoke G1; in the existing workspace test job |

---

## Throughput

Workflow plan §13 asks for tasks merged per week and cost per merged task.
Record it here, one line per week.

| Week ending | Merged | Notes |
|---|---|---|
| 2026-09-06 | 16 | T001–T005c plus T006a–e, T007, T008a and T008b are merged. Two review follow-ups merged alongside T006a and are not counted, being fixes rather than numbered tasks. Cost per merged task not tracked yet. |
| 2026-09-07 | 19 | T009a (typed replay), T009c (Windows-primary/Linux-supported native goldens, ADR-0012) and T009b (thin `crpgc replay` wrapper) merged. Three review follow-ups merged alongside T006a and are not counted, being fixes rather than numbered tasks. Cost per merged task not tracked yet. T010 campaign data is next. |
| 2026-09-17 | 22 | T010 (campaign data format and schema gate), T011a (positioned validation in `crpg-data`) and T011b (thin `crpgc validate` wrapper) merged and pushed to `origin`. The T011a slug/graph coverage follow-up merged alongside T011a and is not counted, being a fix rather than a numbered task. Cost per merged task not tracked yet. T012 migration framework is next. |
| 2026-09-18 | 25 | T012a (data-half migration framework, with the T012/T012b Stage-2 specs), T012b (thin `crpgc migrate` wrapper, PR #5), and T013a (data-owned introspection prerequisite, PR #7) merged. The T012a review-fix follow-up merged alongside T012a and the T013a review fix alongside T013a, neither counted, being fixes rather than numbered tasks. Cost per merged task not tracked yet. T013 is next. |
| 2026-09-26 | 26 | T013 (scaffolding/introspection CLI: six thin wrappers, five binary suites, literal LLM acceptance, PR #9) merged. The trial-input line-ending follow-up merged alongside T013 and is not counted, being a fix rather than a numbered task. Cost per merged task not tracked yet. T014 rules kernel is next. |
| 2026-09-26 | 27 | T014 (stat/modifier kernel in `crpg-rules`: 122-row table, 1024-case properties, boundary coverage, PR #11) merged. The review follow-up closing the enum/tag-literal/capacity boundary and reversal-occurrence gaps merged alongside T014 and is not counted, being a fix rather than a numbered task. Cost per merged task not tracked yet. T015 dice/resolution is next. |
| 2026-09-26 | 28 | T015 (dice, outcome tables, and resolution in `crpg-rules`, PR #13, `76a48da`) merged. Cost per merged task not tracked yet. T016 headless combat is next; its T016a–d children plus the T016e invariant repair are implemented and verified in the working tree, unmerged, so none is counted here. |
| 2026-09-27 | 30 | T016 (headless combat with `rulesets/minimal-d6`: content, sim adapter/controller, lifecycle/release, replay goldens, CLI proof) and T017 (second-ruleset abstraction proof with `rulesets/srd-lite`: multi-pool/effect/defense/turn generalization, replay goldens, CLI proof) merged (PR #14, `4686a73`). Cost per merged task not tracked yet. T018 `crpg-net` protocol is next. |
| 2026-09-28 | 31 | T018 (`crpg-net` lane-0 combat protocol, bounded postcard codec, simulated transport and conformance: T018a/b/c, PR #16, `bc54896`) merged. Cost per merged task not tracked yet. T019 `crpg-sim` same-pool repair is implemented and dual-native verified in the working tree, unmerged, so it is not counted here. |
| 2026-09-29 | 32 | T019 (`crpg-sim` same-pool affordability repair, PR #17, `f3d1560`) merged. Cost per merged task not tracked yet. T020 history (specification review) is next. |
| 2026-09-30 | 34 | T020 (`crpg-sim` opt-in history) and T021 (`crpg-net` v2 event protocol) merged in PR #18 (`a991fe9`) together with the post-T018 specification frontier (ADRs 0018–0022, T022–T032 contracts). Cost per merged task not tracked yet. T022 host needs specification inputs; T027a, T028, T029a and T030–T032 are specified and implementable. |
| 2026-09-30 | 40 | T027a, T028, T029a (sim/data), T030 (quinn dossier), T031 (preflight runners) and T032 (documentation reconciliation) merged in PR #20 (`c1bc6ab`), CI green on Windows/MSVC and Linux/GNU. Cost per merged task not tracked yet. Next: T022 host and T029b bindings, both waiting on dependency approval. |
| 2026-10-01 | 41 | T033 (documentation: E-task wording reconciled) merged in PR #21 (`ac137ac`) with decisions D19–D26, ADR-0023 and the D26 preflight CI step; all nine checks green including the first native Windows preflight-test run. Cost per merged task not tracked yet. Next: T022 host and T029b bindings, both ready; plan of record in `docs/IMPLEMENTATION_PLAN.md`. |
| 2026-10-04 | 44 | T022 (`crpg-server` host), T029b (`crpg-script` bindings) and T038 (`crpg-persist` save envelope) merged in PR #23 (`9157250`), CI green on both OSes; D27 recorded; T058 contract approved, blocked on T058a. Cost per merged task not tracked yet. Next: T058a and T023 contracts (drafting). |
| 2026-10-04 | 48 | T058a (PR #24), T058 and T023s step 1 (PR #25), T023 and T023s step 2 (PR #26) merged, CI green on both OSes. Cost per merged task not tracked yet. Next: T023b host QUIC adapter and T039 checkpoint adapter contracts. |
| 2026-10-05 | 51 | T039 (gate 10), T023c (window limits) and T023v (vendored quinn-proto close fix) merged in PR #27 (`efbfdd8`); `master` Windows CI red since #26 is resolved by T023v. Cost per merged task not tracked yet. Next: amend and implement T023b. |
| 2026-10-06 | 53 | T023d (`crpg-net-quic` close delivery on an immediate `Closed` poll) and T023b (`crpg-server` QUIC host adapter, ADR-0026) merged in PR #28 (`16f58c8`), CI green on both OSes; T023v's four Windows runs complete. Cost per merged task not tracked yet. Next: T024 snapshot-transfer contract (drafted, awaiting approval). |
| 2026-10-23 | — | A0-11 docs package in session 16 batch (Muse Spark 1.3 Contributor, attempt 1 PASS, $0.01). |
| 2026-10-23 | — | A0-4c tools package in session 16 batch (DeepSeek V4.1 Flash, attempt 1 PASS, $0.04, 310 tool tests pass). |
| 2026-10-24 | — | PR #70 (sessions 17–19, merge `e680e3c`): T136b, T136b-tests, T136c, T137 contract, T138a–e with both two-keys files, A0-12. Session 19 Claude: manager, one Sonnet implementer (T138b, about 228k), one Sonnet reviewer (about 121k); Go about $0.27. |
| 2026-10-25 | — | PR #72 (`mgr/session-21-batch`, sessions 21–22, merge `953d66e`): T024, T024-fix, T024-docs, T024-tests, T137-gaps, T025a-facts, D37. Session 22 Claude: manager; reviewer Sonnet 5.5 (T024 core review, about 216k tokens); implementer Sonnet 5.5 (T024-tests, about 208k tokens). OpenCode: Beam only (free), $0.00. |
| 2026-10-25 | — | Session 23 batch (`mgr/session-23-batch`, PR pending): T025a blind draft 1, T024q/T024h fact sheets and blind drafts 1, A0-8 crate AGENTS.md trims; Claude: manager only; OpenCode: Beam only, $0.00. |
| 2026-11-01 | — | Session 28 batch (`mgr/session-28-batch`, PR open): T024q, T024h2, T025a2, T139a2, T139g, T145, T146. Claude: manager, one implementer, two reviewers. OpenCode: DeepSeek V4.1 Flash. |
| 2026-11-07 | — | T048-fix (OpenCode DeepSeek V4 Pro) in session 36 batch; four planted-crash red checks passed. |
| 2026-11-07 | — | T051 (Claude Sonnet 5.5 implementer) in session 36 batch; verify passed first time with about 30 mutants (one equivalent survivor) and planted-crash red checks. |
| 2026-11-07 | — | T051-fix (OpenCode DeepSeek V4 Pro) in session 37 batch; attempt 1 verify PASS; five real gaps fixed and each proven by a planted bug in `CombatHud.gd`. |
| 2026-11-07 | — | T098g (OpenCode DeepSeek V4.1 Flash, Claude reviewer Sonnet 5.5) in session 37 batch; manual verify PASS 11/11; review accepted with T098h follow-up for surviving reserve-wiring mutants. |
| 2026-11-07 | — | Session 38 batch (`mgr/session-38-batch`): T139b1, T048b and T098h contract drafts, D44. Claude: manager, one implementer (+1 fix round), one reviewer. OpenCode: DeepSeek V4 Pro (T098h draft, T139d-tests, T139a-tests), GPT-6 Luna (T048b draft, bookkeeping); DeepSeek V4.1 Flash timed out once. |
| 2026-11-07 | — | Session 39 batch (`mgr/session-39-batch`): T139b2, T098h and T048b contract revisions, D45. Claude: manager, one implementer (resumed once, two fix rounds), two reviewers (T139b2 core; T139a/T139d test strength), one bookkeeper. OpenCode: DeepSeek V4 Pro (T048b revision; T139a-tests, quota stop), DeepSeek V4.1 Flash Free (T139a-tests), GLM-5.3-Flash Free (T098h revision). Go and the free Zen tier both ran out of quota. |
| 2026-11-07 | — | Session 40 batch (`mgr/session-40-batch`): T098h, T139c, T139e, T139f. Claude: manager, one implementer (T139c), three reviewers (T098h; T139a/T139d test strength; T139c core), one bookkeeper. OpenCode: DeepSeek V4 Pro (T098h; T139d-tests and T139a-tests fix rounds; T048b, quota stop); Kimi K3, DeepSeek V4.1 Flash Free and GLM-5.3-Flash Free all stopped on quota. |
| 2026-11-07 | — | Session 41 batch (`mgr/session-41-batch`): T139a-tests, T139d-tests, T048b, T142 facts and drafts A/B. Claude: manager, three implementers (T048b finish, T139d-tests round 2, T142 draft B), one reviewer (T139a-tests mutants), one bookkeeper. OpenCode: Kimi K3 (T139a-tests round 2, quota stop after green), Beam (T142 facts, draft A), DeepSeek V4 Pro (T048b, quota stop). DeepSeek V4.1 Flash Free, GLM-5.3-Flash Free, Go DeepSeek V4.1 Flash and Go GLM-5.3-Flash all stopped on quota at 0–7 steps. |
| 2026-11-08 | — | Session 42/43 batch (`mgr/session-42-batch`): T139b-tests, T139c-tests, T142 contract/T142a/T142b/T142-tests, T048c. Claude: manager (two sessions), implementers (T139b-tests, T139c-tests, T142a, T142b, T142-tests fix), reviewers (T139c-tests, T139b-tests ×3, T142 ×3), one bookkeeper. OpenCode: DeepSeek V4.1 Flash Free (T142-tests, T139b-tests fix 2, T048c ×2). Go DeepSeek V4 Pro, DeepSeek V4.1 Flash Free (later) and GLM-5.3-Flash Free stopped on quota. |
| 2026-11-08 | — | Session 44 batch (`mgr/session-44-batch`): T034 (ADR-0036 and fact sheet), T035v, T035a, T148, and two two-keys suites (T035a-tests, T148-tests). Claude: Opus architect (×2 runs), Sonnet implementer (×3), Sonnet two-keys writer (×2), Sonnet reviewer (×2), one bookkeeper. OpenCode: Beam (×1, fact sheet). Go and the free tier were out of quota all session. |
| 2026-11-09 | — | Sessions 45–46 batch (`mgr/session-45-batch`): T035b, T035c, T036 contract (D49), T036a, T036b, T149 contract (D50), ADR-0036 notes 2–3. Claude: Opus architect ×2, Opus reviewer ×2, Sonnet implementer ×4, Sonnet two-keys writer ×3, Sonnet contract reviewer ×1. OpenCode: DeepSeek V4.1 Flash ×6, DeepSeek V4 Pro ×1 (timeout), Muse Spark ×2 (one timeout). Go returned on 2026-11-09. |
| 2026-11-10 | — | Sessions 47–49 batch (`mgr/session-47-batch`): T149a, T036c, T149b, T140 fact sheet, T140 contract (D51, D52). Claude: Opus architect ×3 (T140 contract, fix, limits revision), Opus reviewer ×2 (T036c, T149b), Sonnet implementer ×2 + two-keys ×3 + fix rounds ×2, Sonnet reviewer ×3 (T140). OpenCode: free DeepSeek (fact-sheet check, draft A), free GLM (draft B). |
| 2026-11-10 | — | Session 50 batch (`mgr/session-50-batch`): T140a (S-set). Claude: Sonnet implementer ×1 (verify passed after the manager added a missing agent-log entry), blind Sonnet two-keys ×1 + one fix round, Sonnet reviewer ×1 + one mutant re-check (63 mutants; code: no defect; 5 survived both suites, all killed after the fix round). OpenCode: none (Go and free Zen unavailable). |
| 2026-11-10 | — | Session 51 batch (mgr/session-51-batch, PR #91): D53, T140b (S-set), T140c, T140d (S-set). Claude: Sonnet implementer ×3, blind Sonnet two-keys ×3, fix rounds ×3 (one fresh Sonnet implementer for T140b, two resumed writers), Sonnet reviewer ×3 each with a mutant run and one re-check (T140b 140 mutants / 16 real survivors; T140c 149 / 6; T140d 138 / 2; all killed after the fix rounds; no code defect in any part). Haiku bookkeeper ×1. OpenCode: none (Go and free Zen unavailable). |
| 2026-11-10 | — | Session 52 (added to PR #91, mgr/session-51-batch): T140e. Claude: Sonnet implementer ×1 (verify passed first attempt), blind Sonnet two-keys ×1 + one fix round (resumed writer), Sonnet reviewer ×1 with a mutant run (244 mutants; 3 real survivors of both suites, one gap: the stored Begin's epoch/base_tick/cursor; killed after the fix, checked by the manager). No code defect. OpenCode: none (Go and free Zen unavailable). |
| 2026-11-13 | — | Sessions 53–54 (mgr/session-53-batch): T140r contract (D54, D55, D56), T140r1, T140r2. Claude: Opus architect ×2 (session 53 contract + fixes; P9 check), Sonnet reviewer ×3 (contract; T140r1 219 mutants / 22 real survivors; T140r2 147 / 3; no code defect in either part), Sonnet two-keys ×1 (T140r2) + one fix round, Sonnet implementer ×1 (T140r1 survivor kill after free quota ran out). OpenCode: free DeepSeek V4.1 Flash implement ×3 (T140r1 a1 found the P9 contract defect, P9 a2, T140r2 first pass), free GLM-5.3-Flash two-keys ×1 (T140r1; hit its step limit before the last commit, manager committed). Two Sonnet reviews stopped twice on a 403 login error and were resumed after /login. |
| 2026-11-14 | — | Sessions 55–57 (mgr/session-55-batch): T141/T143/T026p contracts (D57–D59); T141s, T141a–e, T143a–c, T137b-tests. Claude only (Go unavailable): Sonnet implementer for every part; Sonnet reviewer mutant run on every non-S-set part, each followed by one test-only fix round on the resumed implementer; T141s had a two-keys writer as well (S-set). Session 57 counts: T141c (finisher after a stalled first run + 1 fix round; review 105 mutants / 29 real survivors), T141d (1 run + turn-cap resume + 1 fix round; 117 / 21), T141e (1 run + 1 authorised two-line test edit + 1 fix round; 92 / 26). No production defect found in any part. |
| 2026-11-14 | — | Session 58 (mgr/session-58-batch): T026p1–T026p5. Claude only (Go unavailable): Sonnet implementer for every part; T026p1 and T026p2 (S-set) each had a blind Sonnet two-keys writer (11 and 55 tests, no suspected defect) and a Sonnet reviewer mutant run; T026p3–p5 had a reviewer mutant run only. Mutants: p1 98 (3 real survivors, 1 fix round), p2 98 (0 real), p3 80 (0 real), p4 34 narrowed plus V-1 normaliser clean (1 real, 1 fix round), p5 76 (3 real, 1 fix round). No production defect in any part. T026p3 and T026p4 ran in parallel; their branches conflicted only in `lib.rs` and appended doc sections (kept both). |
| 2026-11-15 | — | Session 59 (mgr/session-59-batch): T037 contract (D60) and its split T037a–e; T037 and T056 fact sheets; T037 and T056 blind drafts. Claude: Opus architect (contract plus two fix rounds), Sonnet reviewer (contract review, then a revision check: 7 test gaps, then 4 more, all closed; no Behaviour or citation defect), Haiku bookkeeper. OpenCode: DeepSeek V4.1 Flash free (T037 facts; hit its step limit, manager committed the last section), GLM-5.3-Flash free (T056 facts; a T037 draft stopped on quota, not landed), Beam (T037 draft, attempt 2 after the free-tier quota stop; T056 draft, first attempt). The free Zen tier hit quota on 2026-11-15 mid-run. |
| 2026-11-15 | — | Session 60 (mgr/session-60-batch): T037a (implemented, reviewed, fixed); T056 contract; T150 and T151 fact sheets and four blind drafts; T056 draft B. Claude: Opus manager, one Opus architect (T056; one restart after a Claude 5-hour limit stop), one Sonnet reviewer (T037a mutants). OpenCode Go: DeepSeek V4.1 Flash (T037a ×2, T150 facts, T151 facts; all first-attempt verify PASS), DeepSeek V4 Pro (T056 draft B, T150 draft A, T151 draft A), Muse Spark (T150 draft B, T151 draft B; T150 draft B left an uncommitted rewrite that the manager discarded, keeping the verified commit). |
| 2026-11-19 | — | Sessions 70–73 (mgr/session-62-batch): T037d fix 3, T042a, T025b-i, T025b-q, T037c fix round 2; mutant reviews of T042a, T025b-i, T025b-q and T037c by manager-written drivers. Claude: Opus manager only. OpenCode: free DeepSeek V4.1 Flash (T037d fix 3, T025b-i fix 2b, T025b-q fix 1, T037c fix 2; all first-attempt verify PASS), Go DeepSeek V4.1 Flash (T042a, attempt 2 after a free-tier refusal), Go Muse Spark (T025b-i), Go DeepSeek V4 Pro (T025b-i two-keys tests; T025b-q, two runs: a step limit, then an infrastructure error after the gates passed). |
| 2026-11-19 | — | Session 74 (mgr/session-74-batch, PR #98; PR #97 merged f39d178): T154b (implementation and one fix round), T037e; mutant reviews of T154b (44 planted) and T037e (29 planted). Claude: Opus manager. OpenCode: Go Muse Spark (T154b attempt 1, verify PASS on a hand rerun after a spurious gates FAIL; T154b fix round), Go DeepSeek V4.1 Flash (T037e, after a free-tier quota refusal at 03:45 UTC). |
| 2026-11-19 | — | Sessions 75–76 (mgr/session-74-batch, PR #98): T154c (implementation and two fix rounds), T152 and T152-fix, and the landing of T056a/b and T150a/b; mutant review of T154c (44 planted, re-plant of 25). Claude: Opus manager. OpenCode: Go Muse Spark (T154c attempt 1 and both fix rounds; the second lost its shell before gates), Go DeepSeek V4.1 Flash (T152-fix, after free DeepSeek refused on quota and free Muse Spark refused at start). |
| 2026-11-19 | — | Sessions 77–78 (mgr/session-77-batch, PR #98 merged d1a7c04): T151a (implementation and three fix rounds), T153 implementation and two-keys tests, T052 contract, fact sheets for T040, T052, T100 and T101 and seven blind drafts; Claude mutant review of T151a; manager mutant driver for T153 (28 planted, 19 killed). Claude: Opus manager, Opus architect (T052), Sonnet reviewer (T151a). OpenCode: Go Muse Spark (T151a attempt 1 and two fix rounds, the second lost its shell; T153 two-keys tests; drafts), Go DeepSeek V4.1 Flash (T151a fix C; fact sheets), Go DeepSeek V4 Pro (T153; drafts), Beam (T100 fact sheet). One cargo job beside one Go worker ran fine at about 15 GB free. |
| 2026-11-21 | — | Session 90 (mgr/session-88-batch, PR #100): T151c (implementation, Claude mutant run, fix round A) and T151 complete on the batch; D75 drafted; Beam's leaked model tokens stripped from `docs/research/T102/README.md` (c953a39). Claude only (Sonnet implementer and reviewer, about 20 minutes of agent time); the Go weekly limit stopped the campaign-story baseline mid-batch. Merged count unchanged: PR #100 is not merged. |

---

## Agent log

- 2026-12-24 (UTC) · opencode-go/gpt-6-luna + S138-backlog · Brought T182, T193, T209 and T210 statuses up to the batch.
- 2026-09-05 (UTC) · opencode/muse-spark + agent-attribution rule · Added the agent-log checkbox to the crate-opening Definition of Done so future crate tasks sign their own doc edits; no change to the readiness gate.
- 2026-09-05 (UTC) · opencode/muse-spark + E002/E008/hygiene batch · Marked not-yet-written task rows as intentional (Stage 2) so absence reads as design, not omission.
- 2026-09-05 (UTC) · opencode/muse-spark + E001/ADR-0008 · Assigned event pieces: substrate + SimEvent → T007 (scoped core exception, see ADR), IR types → T010, hooks → T014.
- 2026-09-06 (UTC) · opencode/muse-spark + spec-gap triage · Filed E009–E022 from the full-spec gap review and indexed all E-tasks in the blockers table; no spec, README, or source changes per file-only scope.
- 2026-09-06 (UTC) · opencode/muse-spark + E006-A/E009/E014/E015 + hygiene · Marked T006e merged (it landed in 8f2e38b; the "on branch" row was stale), corrected the throughput count to 13, locked the T007/T008 scope split (Timeline container vs advance rules), and recorded the four T007-unblocking decisions as done.
- 2026-09-06 (UTC) · opencode/muse-spark + T007 merged · Marked T007 done, T008 next, throughput at 14.
- 2026-09-06 (UTC) · opencode/muse-spark + E004 decided (Option A) · Split T008 into T008a (sim, next) and T008b (testkit); E011 now blocks T008a, E005 retargeted to T009, `crpgc run` wrapper transferred to T013. Later multi-crate tasks split at Stage 2.
- 2026-09-06 (UTC) · opencode/muse-spark + E011 filed · ADR-0009 accepted (replay-not-lockstep scope); T008a/T008b/T009 rows cite it, E011 done.
- 2026-09-06 (UTC) · opencode/muse-spark + T008a merged · Marked T008a done, T008b next, throughput at 15.
- 2026-09-06 (UTC) · opencode/muse-spark + T008b merged · Marked T008b done, T009 next (blocked: E005 + E020), throughput at 16.
- 2026-09-06 (UTC) · opencode/muse-spark + review 3 follow-up · Recorded the sim/core/testkit hardening and ADR-0010/0011 as done (fixes, not counted in throughput per the review 1/2 precedent); T009 still next, still blocked on E005 + E020.
- 2026-09-06 (UTC) · opencode/gpt-5.6-sol + E005/E016/E020 decisions · Marked all three decisions done, split T009 into testkit and CLI tasks, expanded T010/T013 ownership, and indexed capability-based activation for integration gates 7–13.
- 2026-09-06 (UTC) · opencode/muse-spark + T009a merged · Marked T009a done (replay format/playback, canonical-Linux golden generated and green on genuine Rust 1.98.0 Linux, CI step 9 live), T009b next, throughput at 17.
- 2026-09-06 (UTC) · opencode/gpt-5.6-sol + T009c platform correction plan · Corrected the prior unmerged-as-done record and made T009c the next priority: Windows/MSVC becomes primary while Linux/GNU retains an independently enforced server replay baseline; T009b waits for that policy correction.
- 2026-09-07 (UTC) · opencode/gpt-6-astra + T009c · Kept T009a unmerged, T009c next/in progress pending native verification, T009b blocked, and merged throughput unchanged. Indexed shared-host ownership and open E023 native-extension governance with capability-gated product checks.
- 2026-09-07 (UTC) · opencode/gpt-6-astra + T009c verification alignment · Recorded the reported native Windows and WSL Ubuntu gate passes and per-target counts, linking the completion record. T009a/T009c remain uncommitted and unmerged, T009c stays next for review/merge, T009b waits for landing, and throughput remains 16.
- 2026-09-07 (UTC) · opencode/gpt-6-astra + T009c count correction · Corrected the active workspace total to 135 (134 unit/integration + 1 doctest), matching the reported breakdown of core 91, sim 24, testkit 19, and core doctest 1. Verification status and merged throughput are unchanged.
- 2026-09-07 (UTC) · opencode/big-pickle + T009a/T009c merged · Marked T009a and T009c done (merged to `master` in `bb9a702`), T009b next, throughput at 18.
- 2026-09-07 (UTC) · opencode/big-pickle + T009b merged · Marked T009b done (merged to `master`), T010 next, throughput at 19.
- 2026-09-17 (UTC) · opencode/muse-spark + T010/T011a/T011b merged · Marked T010, T011a and T011b done (pushed to `origin` in `15ac9fb`, `2f801b5`/`ab7d208` and `d45f1b1`), T012 next, throughput at 22; the slug/graph coverage follow-up is a fix, not a counted task.
- 2026-09-18 (UTC) · opencode/muse-spark + T012a merged/doc-status catch-up · Marked T012a done (E004 data half; T012b next), split the single T012 row into the T012a/T012b pair, refreshed the scaffolding counts to the five live crate docs, and moved throughput to 23; the review-fix follow-up is a fix, not a counted task.
- 2026-09-17 (UTC) · opencode/muse-spark + S001 deferred input caps · Recorded the three deferred input-cap requirements with their owning tasks, so loader/postcard/snapshot hardening lands where the code lives.
- 2026-09-18 (UTC) · opencode/muse-spark + S001 merged · Marked S001 done (PR #2 merged 2026-09-17, all 9 checks green, branch protection human-done, revert PR #3 closed unmerged); S-series, so throughput unchanged per the fix-not-counted precedent.
- 2026-09-18 (UTC) · opencode/muse-spark + T012b merged/T013a on-branch catch-up · Marked T012b done (merged PR #5), added the T013a on-branch row for the implemented and dual-native verified data prerequisite (`8d2ea32`), clarified T013 consumes the landed API, and moved throughput to 24 with T013a landing next.
- 2026-09-18 (UTC) · opencode/muse-spark + T013a landed · Marked T013a done (merged PR #7, `e84b13e`), moved throughput to 25 with T013 next; the review-added stale-index test is a fix, not a counted task.
- 2026-09-26 (UTC) · opencode/muse-spark + T013 landed · Marked T013 done (merged PR #9, `9a6304f`), moved throughput to 26 with T014 next; the trial-input line-ending fix is a fix, not a counted task.
- 2026-09-26 (UTC) · opencode/muse-spark + T014 landed · Marked T014 done (merged PR #11, `18145d4`), moved throughput to 27 with T015 next; the review-added boundary/reversal tests are a fix, not a counted task.
- 2026-09-27 (UTC) · opencode/muse-spark + A0 status reconciliation · Marked T015 done (merged PR #13, `76a48da`, 2026-09-26), moved T016 to in progress with its T016a–e working-tree states and A2/merge outstanding, and moved throughput to 28; unmerged work is never counted.
- 2026-09-27 (UTC) · opencode/muse-spark + T017/B1 specification · Recorded the approved T017 milestone contract and the specified B1 data contract on the open T017 row; neither implementation nor merge is claimed.
- 2026-09-27 (UTC) · opencode/muse-spark + T016/T017 landed · Marked T016 and T017 done (merged PR #14, `4686a73`), moved throughput to 30 with T018 `crpg-net` protocol next.
- 2026-09-28 (UTC) · opencode/gpt-6-astra + T018 parent and child contracts · Split open T018 into lane-0 protocol/codec (T018a), simulated transport (T018b), and conformance (T018c), all single-crate `crpg-net` per E004, on approved E017 Appendix B with recommended defaults; no implementation, merge, or throughput change.
- 2026-09-28 (UTC) · opencode/muse-spark + T018 landed/post-T018 queue · Marked T018 done (merged PR #16, `bc54896`, 2026-09-28), added the T019–T029b follow-on rows from the POST-T018 maintainer drafts (T019 as `on branch`: implemented and dual-native verified in the working tree per its completion record, unmerged — a truthful deviation from the draft's `next`), retargeted E003/E017 blocker cells to post-T018 reconciliation, annotated the S001 postcard closure for the v1 vocabulary, and moved throughput to 31; review/merge of T019 and T020 specification remain outstanding.
- 2026-09-30 (UTC) · opencode/muse-spark + T019 landed · Marked T019 done (merged PR #17, `f3d1560`, 2026-09-29), noted the T019 dependency met on the T020 row, and moved throughput to 32 with T020 specification review next.
- 2026-09-29 (UTC) · opencode/gpt-6-astra + specification frontier · Indexed six exact implementation contracts and three independent preparation/tooling contracts, with four new decision records. Kept specification readiness distinct from unmet implementation/dependency gates and left merged status/throughput unchanged.
- 2026-09-30 (UTC) · opencode/muse-spark + review-fix pass · Corrected the T019 row's stale branch pointer (`task/T018-net-protocol` → `task/T019-same-pool`); implementation/merge status and throughput unchanged.
- 2026-09-30 (UTC) · claude-code + T020/T021 landed bookkeeping · Marked T020 and T021 done (merged in PR #18, `a991fe9`, after the T019 bookkeeping in PR #19 had already recorded them as blocked) and moved throughput to 34; kept the T020 golden-artifact review, the missing T021 completion record, and the still-"Selected" ADR-0017/0019 statuses visible as open items rather than implying approval.
- 2026-09-30 (UTC) · claude-code + T028 implementation · Moved T028 to `on branch` with Linux-only verification, so the unrun Windows/MSVC gate and review/merge stay explicit instead of reading as done.
- 2026-09-30 (UTC) · claude-code + T027a implementation · Moved T027a to `on branch` with Linux-only verification, keeping the Windows/MSVC gate and review/merge explicit.
- 2026-09-30 (UTC) · claude-code + T029a implementation · Moved T029a to `on branch` with Linux-only verification, keeping the Windows/MSVC gate and review/merge explicit.
- 2026-09-30 (UTC) · claude-code + T032 documentation reconciliation · Closed E003/E007/E012/E021 with scope notes and kept E013 open for its README diagram, so the backlog does not claim debt outside T032's allowed files is resolved.
- 2026-09-30 (UTC) · claude-code + T031 implementation · Moved T031 to `on branch` and annotated the scaffolding checklist for the preflight runners and ADR template, keeping the native Windows run open.
- 2026-09-30 (UTC) · claude-code + T030 dossier · Moved T030 to `on branch` with its evidence location and the three blockers that keep T023 blocked.
- 2026-09-30 (UTC) · claude-code + PR #20 landed · Marked T027a/T028/T029a/T030/T031/T032 done (merged `c1bc6ab`, dual-OS CI green) and moved throughput to 40, keeping T031's missing native Windows test run and T023's open decisions explicit.
- 2026-09-30 (UTC) · claude-code + D19–D24 · Opened T022 and T029b, narrowed T023 to its own contract, noted D24/D23 on T026p, and closed the T020/T021 review items per the user-approved decisions.
- 2026-09-30 (UTC) · claude-code + T033 E-task reconciliation · Closed E010/E013/E017/E018/E019/E022 against D01–D18 and the as-built code, marked E023 deferred (with a new `deferred` status meaning), added the E022 API-shape ledger and the D06 bench row, and added the T033 row.
- 2026-10-01 (UTC) · claude-code + PR #21 landed / implementation plan · Marked T033 done and T031's Windows test evidence supplied (PR #21, `ac137ac`), moved throughput to 41, and linked the new delegation plan without filing its reserved T034+ ids as tasks.
- 2026-10-04 (UTC) · claude-code + T038 contract · Added the T038 row as `open` with its contract draft awaiting approval, so the first Wave 1 spec output is indexed without implying readiness or approval.
- 2026-10-04 (UTC) · claude-code + T038 approval · Marked T038 ready after the user approved its contract and dependency request.
- 2026-10-04 (UTC) · claude-code + T058 contract · Added a Phase 6 — Editor table with the T058 row as `open`, its contract draft awaiting approval and blocked on the `crpg-data` prerequisite T058a, so the second Wave 1 spec output is indexed without implying readiness or approval.
- 2026-10-04 (UTC) · claude-code + T038 implementation · Moved T038 to `on branch` with Linux-only verification, keeping the Windows/MSVC gate and review/merge explicit.
- 2026-10-04 (UTC) · claude-code + T022/T029b implementation · Moved T022 and T029b to `on branch` with Linux-only verification, keeping the Windows/MSVC gate, T022's flagged contract readings and review/merge explicit.
- 2026-10-04 (UTC) · claude-code + T058 decisions · Recorded T058's contract approval while keeping it blocked on T058a.
- 2026-10-04 (UTC) · claude-code + PR #23 landed · Marked T022, T029b and T038 done (merge `9157250`, dual-OS CI green) and moved throughput to 44.
- 2026-10-04 (UTC) · claude-code + T058a contract · Added the T058a row above T058 in the Phase 6 — Editor table as `open`, its contract draft awaiting approval and blocking T058, so the prerequisite is indexed without implying approval.
- 2026-10-04 (UTC) · claude-code + T058a link · Pointed the T058 row's prerequisite note at the new T058a contract instead of the stale "no task file yet".
- 2026-10-04 (UTC) · claude-code + T058a approval · Marked T058a ready after the user approved its contract.
- 2026-10-04 (UTC) · claude-code + T023 contract · Noted on the T023 row that its exact contract is drafted and awaiting approval, and that its measured audit adds a `cargo deny` blocker, so the row no longer reads as waiting only on contract writing.
- 2026-10-04 (UTC) · claude-code + T058a implementation · Moved T058a to `on branch` with Linux-only verification, keeping the Windows/MSVC gate, the open §6 duplicate-id decision and review/merge explicit.
- 2026-10-04 (UTC) · claude-code + T058a erratum · Replaced the row's open-contradiction note with the user-approved erratum.
- 2026-10-04 (UTC) · claude-code + PR #24 landed · Marked T058a done (dual-OS CI green) and T058 ready now that its prerequisite is merged.
- 2026-10-04 (UTC) · claude-code + T023 re-contract · Added the T023s setup row and moved the T023 row to the new `crpg-net-quic` crate with its approved decisions and re-contract status. Also pointed the T023b row and the E022 handshake ledger row at that crate, so the index matches the Q12 split.
- 2026-10-04 (UTC) · claude-code + backlog tidy · Removed the stale `on branch` T022 row that duplicated its `done` row after the PR #23 bookkeeping.
- 2026-10-04 (UTC) · claude-code + T023/T023s approval · Marked T023s ready and recorded T023's approved re-contract, gated on T023s.
- 2026-10-04 (UTC) · claude-code + T058 implementation · Moved T058 to `on branch` with Linux-only verification, keeping the Windows/MSVC gate, the open rename-onto-lock decision and review/merge explicit.
- 2026-10-04 (UTC) · claude-code + T023s implementation · Moved T023s to `on branch` with Linux-only verification, keeping the Windows/MSVC gate, the H-review of the lint row and review/merge explicit.
- 2026-10-04 (UTC) · claude-code + T058 erratum · Noted the user-approved rename-onto-lock erratum; status unchanged.
- 2026-10-04 (UTC) · claude-code + T023s split · T023s lands in two PRs (lint/docs, then the stub crate) because the trusted-lint guard judges with the merge-base lint.
- 2026-10-04 (UTC) · claude-code + PR #25 landed · Marked T058 done and T023s step 1 merged (PR #25, dual-OS CI green), with the stub crate re-added on branch as step 2.
- 2026-10-04 (UTC) · claude-code + T023 implementation · Moved T023 to `on branch` with Linux-only verification, keeping the Windows/MSVC gate and review/merge explicit.
- 2026-10-04 (UTC) · claude-code + T023 integration · Restored the two-step T023s row that the T023 cherry-pick's older copy had overwritten.
- 2026-10-04 (UTC) · claude-code + PR #26 landed · Marked T023 and T023s done (PRs #25/#26, dual-OS CI green) and moved throughput to 48.
- 2026-10-05 (UTC) · claude-code + T039 contract · Added the T039 row as `open` with its contract draft awaiting approval, so the Wave 3 persistence adapter is indexed without implying readiness, approval or gate-10 activation.
- 2026-10-05 (UTC) · claude-code + T023b contract · Moved the T023b row to `open` with its exact contract drafted and awaiting approval, since T022 and T023 are done, so the index shows the remaining gate is contract approval, not a prerequisite.
- 2026-10-05 (UTC) · claude-code + T039 decisions · Marked T039 ready and recorded the user's review-later follow-up on cross-version save loading.
- 2026-10-05 (UTC) · claude-code + T039 implementation · Moved T039 to `on branch` with Linux-only verification and activated the gate-10 row on the T022 fixture authority, carrying campaign-wide breadth to T040/T041 as the user decided.
- 2026-10-05 (UTC) · claude-code + T023b decisions · Marked T023b ready after the user approved its contract.
- 2026-10-05 (UTC) · claude-code + T023c filed · Added T023c ahead of T023b per the user's choice and marked T023b blocked on it.
- 2026-10-05 (UTC) · claude-code + T023c contract · Moved the T023c row to contract draft awaiting approval, with its scope and question count, so the index shows the remaining gate before T023b can resume.
- 2026-10-05 (UTC) · claude-code + T023c decisions · Marked T023c ready after the user approved its contract.
- 2026-10-05 (UTC) · claude-code + T023c implementation · Moved T023c to `on branch` with Linux-only verification and noted on T023b which cases to amend once T023c lands, so the index shows the Windows gate and merge as the remaining steps before T023b resumes.
- 2026-10-05 (UTC) · claude-code + T023v filed · Filed T023v after T023c's case-17 mitigation failed on Windows, per the user's choice to patch quinn-proto.
- 2026-10-05 (UTC) · claude-code + T023v contract · Moved the T023v row to contract draft awaiting approval, with its two-part split, the upstream fix it recommends and its question count, so the index shows what must be approved before PR #27 can go green on Windows.
- 2026-10-05 (UTC) · claude-code + T023v decisions · Marked T023v ready after the user approved its contract and dependency change.
- 2026-10-05 (UTC) · claude-code + T023v-a · Moved T023v to "T023v-a on branch" with its Linux/GNU results and the open upstream provenance check, so the index shows H-review and T023v-b as the next steps.
- 2026-10-05 (UTC) · claude-code + T023v-b · Recorded T023v-b on branch with its Linux results and noted on T023c that C§8.5 is withdrawn, so the index shows the four Windows runs at the PR tip as the remaining gate for both.
- 2026-10-05 (UTC) · claude-code + PR #27 landed · Marked T039, T023c and T023v done (merge `efbfdd8`), kept T023v's upstream-provenance check open, and moved throughput to 51.
- 2026-10-06 (UTC) · claude-code + T023b amendment · Marked T023b "blocked → amendment drafted, awaiting approval", because its stall-case amendment on T023c windows now waits only for the user's approval.
- 2026-10-06 (UTC) · claude-code + T023b amendment decisions · Marked T023b ready after the user approved the stall-case amendment.
- 2026-10-06 (UTC) · claude-code + T023v provenance check · Closed T023v's open upstream-provenance item on its row after the byte-for-byte check passed.
- 2026-10-06 (UTC) · claude-code + T023d filed · Added T023d as a contract draft and marked T023b blocked on it, after T023b's implementer found the close lost on an immediate `Closed` poll and the user chose a separate `crpg-net-quic` task.
- 2026-10-06 (UTC) · claude-code + T023d decisions · Marked T023d ready after the user approved its contract.
- 2026-10-06 (UTC) · claude-code + T023d implementation · Moved T023d to on branch with its Linux/GNU results and negative control, so the index shows the Windows check at the PR tip and the merge with T023b as the remaining steps.
- 2026-10-06 (UTC) · claude-code + T023b · Moved T023b to on branch (done, unmerged) with its Linux/GNU results, ADR-0026 and T023d as the case-9 fix, so the index shows the Windows check at the PR tip and the merge with T023d as the remaining steps.
- 2026-10-06 (UTC) · claude-code + PR #28 Windows · PR #28 (T023d + T023b) is green on both OSes; Windows ran `quic` 30/30 and `host_quic` 25/25, the fourth Windows run for T023v.
- 2026-10-06 (UTC) · claude-code + T024 contract · Moved T024 from blocked to contract draft awaiting approval, with its design in one line and five open questions, since T021 and T023b are finished and the remaining gate is the user's approval.
- 2026-10-06 (UTC) · claude-code + PR #28 landed · Marked T023d and T023b done (merge `16f58c8`) and moved throughput to 53, so the index shows T024's contract as the next gate.
- 2026-10-21 (UTC) · opencode-go/muse-spark-1.3-contributor + S11 bookkeeping · Added the Sessions 10–11 batch table with T130/T131/T132/T133/T098c/A0-3f/A0-7a/T108 rows at "in PR #60", changing no other row.
- 2026-10-21 (UTC) · claude-code/opus-5.5 + session 11 PR number · Moved the session 11 rows to PR #61, because PR #60 merged before the batch was pushed.
- 2026-10-21 (UTC) · opencode-go/muse-spark-1.3-contributor + S12-docs · Indexed the ten ADR-0029 follow-on contracts (T134–T143) with crates, statuses, S-set flags and dependencies; no status decided beyond the brief's facts.
- 2026-10-21 (UTC) · opencode-go/muse-spark-1.3-contributor + S12 bookkeeping · Added the Session 12 batch table (S12-docs, T098d, T144 in PR #62; T144b next), changing no other row.
- 2026-10-22 (UTC) · opencode-go/muse-spark-1.3-contributor + S13 bookkeeping · Added the Session 13 batch table (PR pending) and moved T144b, T135 and T136 to their session 13 statuses, so the index shows the D31 gate without deciding it.
- 2026-10-23 (UTC) · claude-code + D31 answered · Moved T135 and T136a to approved and ready after the user's D31 answer.
- 2026-10-23 (UTC) · opencode-go/muse-spark-1.3-contributor (grunt) + S14 bookkeeping · Added the Session 14 batch table and moved the T135/T136 follow-on rows to their in-session-14 statuses, so the index shows the S-set review gate without deciding it.
- 2026-10-23 (UTC) · opencode-go/muse-spark-1.3-contributor (grunt) + S15 bookkeeping · Added the Session 15 batch table and moved the T136/T138 follow-on rows to their exact-contract-proposed statuses, so the index shows the D32 gate without deciding it.
- 2026-10-23 (UTC) · opencode-go/muse-spark-1.3-contributor (grunt) + S16 bookkeeping · Marked the session 15 batch merged through PR #66 (re-land of #65) and indexed the session 16 A0-11/A0-4c packages, so the index shows the D32 gate without deciding it.
- 2026-10-23 (UTC) · claude-code (manager, Opus 5.5) + D32 answered · Marked the T136b and T138 contracts approved and ready, since the user answered D32 with every recommendation.
- 2026-10-24 (UTC) · opencode-go/muse-spark-1.3-contributor + S18-bookkeeping · Added the Session 17 batch table (T136b/T136c two-keys tests in review-fix round on DeepSeek V4 Pro; T137 approved D33; T138a/T138c merged into the batch; A0-12 slot guard) and marked the T137 contract row approved, so the index matches the batch branch.
- 2026-10-24 (UTC) · opencode-go/muse-spark-1.3-contributor + S20-bookkeeping · Renamed the Session 17 batch to PR #70 with merged statuses, added the T136b-tests/T138b/T138b-tests/T138d/T138e rows, moved the T136/T137/T138 contract rows to merged, and appended the PR #70 throughput row, so the index records the merge.
- 2026-10-24 (UTC) · opencode-go/beam-free + S20-bookkeeping-2 · Recorded D35 T024 approval and T024q/T024h rows, T025a contract-start note, and T137 batch/D36/T137b-tests status.
- 2026-10-25 (UTC) · opencode-go/beam-free + S21-bookkeeping · Recorded PR #71 merged (b7fa63e), T024 implemented/verified/reviewed on mgr/session-21-batch, T137-gaps merged, A0-13/A0-14 tooling rows.
- 2026-10-25 (UTC) · opencode-go/beam-free + S22-bookkeeping · Updated T024 status for the Claude core review fix (six test gaps → two-keys notes-3), added T024-docs and T025a-facts rows, and noted the T025a fact sheet ready.
- 2026-10-25 (UTC) · opencode-go/beam-free + S22-bookkeeping-2 · Recorded T024 two-keys landing (46 tests, Sonnet 5.5 attempt 7) and handover before the batch PR.
- 2026-10-25 (UTC) · opencode-go/beam-free + S22-bookkeeping-3 · PR #72 merged; T024/T024-docs/T024-tests/T137-gaps/T025a-facts rows and throughput row updated.
- 2026-10-25 (UTC) · opencode-go/beam-free + S23-bookkeeping · Session 23 records: T025a/T024q/T024h contract statuses, A0-8/A0-15/A0-16 rows, throughput row.
- 2026-10-25 (UTC) · claude-code/opus-5.5 (manager) + A0-8 approval · Recorded the user's approval of the crpg-net trim and the hold of the other three crates for a tidy pass, with the branches that keep their work.
- 2026-10-30 (UTC) · claude-code/opus-5.5 (manager) + session 27 bookkeeping · Updated the T024q, T024h, T025a and T139 rows to the session-27 state (T024h1, T139d merged into the batch; T024q WIP; T139a1 in review), replacing stale draft-stage statuses.
- 2026-11-01 (UTC) · opencode-go/muse-spark-1.3-contributor + S28-bookkeeping · Updated the T024q, T024h, T025a and T139 rows to the session 28 batch state (T024h1, T025a1, T139d, T139a1 merged in PR #74), added the T145/T146/T147 rows and the session 28 throughput row.
- 2026-11-01 (UTC) · opencode-go/muse-spark-1.3-contributor + S29-bookkeeping · Marked the session 28 batch merged (PR #75), parked T147 after two timed-out runs, and indexed the session 29 batch rows without deciding any contract.
- 2026-11-02 (UTC) · claude-code/opus-5.5 (manager) + session 31 bookkeeping · Updated the T027b, T047a and T047c rows and added a T047 row for the session 31 batch, so the backlog matches the handover.
- 2026-11-02 (UTC) · claude-code/opus-5.5 (manager) + session 32 bookkeeping · Updated the T047 and T047c rows to the session 32 batch state.
- 2026-11-02 (UTC) · claude-code/opus-5.5 (manager) + session 32 final bookkeeping · Moved the T047 and T047c rows to PR #78.
- 2026-11-02 (UTC) · claude-code/opus-5.5 (manager) + session 33 bookkeeping · Updated the T047c row to its reviewed, CI-green state and added T098e (QUIC test under contention) and T047e (remove the Godot seed step) follow-ups.
- 2026-11-02 (UTC) · opencode-go/muse-spark-1.3-contributor + S34-bookkeeping · Moved T098e to in-PR #78 with its test-side fix and measurements and indexed the T048 contract row awaiting H; no other row changed.
- 2026-11-03 (UTC) · claude-code/opus-5.5 (manager) + session 35 bookkeeping · Added T098f, T098g and T051 rows and put T048 on hold for its runner-sentinel defect.
- 2026-11-07 (UTC) · opencode-go/gpt-6-luna + S36 bookkeeping · Updated the T048/T098g/T051 rows and session 36 throughput from the supplied facts.
- 2026-11-07 (UTC) · claude-code/opus-5.5 (manager) + session 36 · Marked the T048 and T051 by-hand windowed play as passed, as the user reported.
- 2026-11-07 (UTC) · opencode-go/gpt-6-luna + S37 bookkeeping · Recorded the supplied T051/T098g review outcomes, follow-ups and throughput in the backlog.
- 2026-11-07 (UTC) · opencode-go/gpt-6-luna + S38-bookkeeping · Recorded session 38's T139b split, contract drafts, D44 decisions and throughput facts in the backlog.
- 2026-11-07 (UTC) · claude-code/haiku-5.5 (bookkeeper) + S39-bookkeeping · Recorded session 39's T139b2 implementation and fix rounds, the two-keys review outcomes, the T098h and T048b contract revisions and the session 39 throughput.
- 2026-11-07 (UTC) · claude-code/haiku-5.5 (bookkeeper) + S40-bookkeeping · Recorded session 40's T098h implementation, the T048b WIP and resume route, the T139c, T139e and T139f status with the T139a/T139d round-2 state, and the session 40 throughput.

- 2026-11-07 (UTC) · claude-code/haiku-5.5 (bookkeeper) + S41-bookkeeping · Recorded session 41's T139a-tests and T139d-tests merges and the T048b merge with its T048c follow-up, kept T139 on T139b/T139c, moved T142 to its facts and drafts with the architect next, and added the session 41 throughput row.
- 2026-11-08 (UTC) · claude-code/haiku-5.5 (bookkeeper) + S42-43-bookkeeping · Updated the T139, T142 and T048c rows to the session 42 batch state with their review outcomes, dropped the stale next-step clauses, and added the session 42/43 throughput row.
- 2026-11-08 (UTC) · claude-code/haiku-5.5 (bookkeeper) + S44-bookkeeping · Added the session 44 batch rows (T034 done, T035v, T035a, T035b/c, T148, T036, T149 and the docs follow-up), recorded PR #86's merge on the T142, T139 and T048c rows, and added the session 44 throughput row.
- 2026-11-09 (UTC) · opencode-go/deepseek-v4.1-flash + S46-bookkeeping · Marked A0-13/A0-15/A0-16 and T035b/T035c done, recorded the T036 split with T036a–c and the T149 split, closed the ADR-0036 docs follow-up, and added the sessions 45–46 throughput row.
- 2026-11-10 (UTC) · claude-code/haiku-5.5 (bookkeeper) + S49-bookkeeping · Marked T036c and T149 done with the D51 approvals and the T149a/T149b hashes, added the T140a–T140e and T140r rows under D52, pointed T141 and T026p at the new parts, and added the sessions 47–49 throughput row.
- 2026-11-10 (UTC) · claude-code/haiku-5.5 (bookkeeper) + S50-bookkeeping · Set T140a to in review (S-set, PR open, waiting on the user) with batch commits 7b4e0d4, 6ce4988, 9be936e, 500b9ca and 544e789; T140b now waits on T140a's merge; added the session 50 throughput row.
- 2026-11-10 (UTC) · claude-code/haiku-5.5 (bookkeeper) + S51-bookkeeping · Marked T140a done (PR #90, `ec4669d`), set T140b to T140d in review on the session 51 PR #91 with their batch commits, made T140e the ready next package, and added the session 51 throughput row.
- 2026-11-10 (UTC) · claude-code/claude-haiku-5-5 (bookkeeper) + S52-bookkeeping · Set T140e to in review on the session 51 PR #91 with its four batch commits, moved T140r to contract-to-write next, and added the session 52 throughput row.
- 2026-11-13 (UTC) · claude-code/claude-haiku-5-5 (bookkeeper) + S54-bookkeeping · Marked T140r as contract-approved and split it into T140r1 and T140r2 in review on the session 53–54 PR, pointed T141 at the new receiver types, and added the sessions 53–54 throughput row.
- 2026-11-13 (UTC) · claude-code/claude-haiku-5-5 (bookkeeper) + S55-bookkeeping · Marked T140b–T140e merged in PR #91 and T140r1–T140r2 merged in PR #92, set T141, T143 and T026p to their contract slots, and updated the T137b-tests row to the k2 continuation on master.
- 2026-11-14 (UTC) · claude-code/claude-haiku-5-5 (bookkeeper) + S57-bookkeeping · Recorded T141 (complete, s and a–e) and T143 (complete, a–c) with D57 and D58, T026p with D59 and its T026p1 next step, the T137b-tests batch commits, and the session 57 throughput row, all on `mgr/session-55-batch` with the PR still pending.
- 2026-11-15 (UTC) · claude-code/claude-haiku-5-5 (bookkeeper) + S58-bookkeeping · Recorded PR #93 as merged (`2c85ec6`) on the T137b-tests, T141 and T143 rows, marked T026p complete on the session 58 batch with its commits, and added the session 58 follow-up rows and the session 58 throughput row.
- 2026-11-15 (UTC) · claude-code/claude-haiku-5-5 (bookkeeper) + S59-bookkeeping · Recorded the T037 contract as approved (D60) and split into T037a–e (serial, T037a ready), added the T056 facts and draft-A status, the T037 Reading 4 and Reading 5 proposed rows, the T037d dependency on the lane-1 and v4 bridge rows, and the session 59 throughput row.
- 2026-11-15 (UTC) · opencode-go/deepseek-v4.1-flash + S60-bookkeeping · Recorded the session 60 batch (T037a implemented, reviewed and fixed; T037b next), the T056 contract, its D62 answers and blind draft B, filed T150 and T151 in place of the two proposed rows, marked T098h done with D61, noted that service restoration returns Go as the main implementer tier, and added the session 60 throughput row.
- 2026-11-17 (UTC) · opencode-go/muse-spark-1.3-contributor + S71-bookkeeping · Recorded D67 (T042a implemented with a Go first-pass review and a mutant review next; T042b filed; the T040/T041 server-log-line row proposed), split T025b into T025b-i (in progress) and T025b-q (blocked on T025b-i) with the D68a blake3 edge and the v4-resume and T046 close-code follow-ups, and updated T037b/c/d plus the new T154/T154a–d rows to the batch mgr/session-62-batch state (PR not yet opened).
- 2026-11-19 (UTC) · opencode-go/muse-spark-1.3-contributor + S73-bookkeeping · Marked T025b-i, T025b-q, T037c and T042a done on the batch mgr/session-62-batch with their mutant-review outcomes, added the T025b-i P7 and T025b-q R6 proposed follow-ups, and added the sessions 70–73 throughput row.
- 2026-11-19 (UTC) · claude-code/opus-5.5 (manager) + S73-bookkeeping check · Corrected the T025b-i implementation hash the bookkeeping run mistyped (`c31769a` → `c317a69`).
- 2026-11-19 (UTC) · opencode-go/muse-spark-1.3-contributor + S75-bookkeeping · Recorded the session 74 batch state from the supplied facts (T154b and T037e done on PR #98, both T037a rows merged in PR #97, the T037e follow-up, and the session 74 throughput row).
- 2026-11-19 (UTC) · opencode-go/muse-spark-1.3-contributor + S76-bookkeeping · Recorded the sessions 75–76 batch state from the supplied facts (T154c, T152, T056a/b and T150a/b done on PR #98; T154c follow-up; T153 row; throughput 75–76).
- 2026-11-19 (UTC) · opencode-go/deepseek-v4.1-flash + S78-bookkeeping · Recorded the sessions 77–78 batch state from the supplied facts (T151a–c rows, T151 contract approved D66d, T052/T040/T100/T101 rows, the T040 bind-area-bounds row status and the 77–78 throughput row).
- 2026-11-19 (UTC) · opencode-go/deepseek-v4.1-flash + S79-d69-record · Recorded the user's D69 answers (T052 approved, next T052 then T052b; save-schema-version and campaign-quest-store rows), the T151b attempt-1 stop and T151-E1 erratum, the T041 row, and dropped the T040 "no row" note.
- 2026-11-19 (UTC) · opencode-go/muse-spark-1.3-contributor + S80-t040-edits · Recorded the D70 T040 approval (T040a–c, S-set, blocked on T150c/T154d), closed the two D67a/D70 sub-rows with the place half re-filed, and added the five T040 follow-up rows.
- 2026-11-19 (UTC) · opencode-go/muse-spark-1.3-contributor + S81-d71-d72-record · Recorded the D71/D72 approvals (T041 approved with T041a–e parts and the T041d G1 log-line proof; T100 approved with T100a/b parts), split T042b into T042b1–b4 with the T042c follow-up, and set the gate-13 proof text.
- 2026-11-20 (UTC) · opencode-go/muse-spark-1.3-contributor + S83-bookkeeping · Updated the T100, T150, T040, T154d, T041 and T042b rows plus the new T150c follow-up for the session-82 landings on mgr/session-77-batch.
- 2026-11-20 (UTC) · opencode-go/muse-spark-1.3-contributor + S85 bookkeeping · Brought the T042b2–b4, T041 and T100 rows up to the landed T042b, T041b and T100b work, so the backlog matches the batch branch.
- 2026-11-20 (UTC) · claude-code/opus-5.5 (manager) + S85 landing · Dropped the T041 row's stale "T041b in progress (session 83)" clause, which the bookkeeping append had kept beside the new done clause.
- 2026-11-20 (UTC) · opencode-go/muse-spark-1.3-contributor + S86 bookkeeping · Brought the T154d, T151b, T151c, T040, T041 and T052 rows up to the landed T154d, T151b and T041c work and the verified T052, so the backlog matches the batch branch.
- 2026-11-20 (UTC) · opencode-go/muse-spark-1.3-contributor + S87 bookkeeping · Marked T052 landed on the batch with its mutant run and fix round, added the now-ready T052b row, and recorded the partial T100 baseline, so the backlog matches the batch branch.
- 2026-11-21 (UTC) · opencode-go/muse-spark-1.3-contributor + S88 bookkeeping · Marked T052b landed on the batch and recorded erratum T151-E3 with its test fix on the T151b row, so the backlog matches the batch branch.
- 2026-11-21 (UTC) · opencode-go/muse-spark-1.3-contributor + S89-bookkeeping · Updated the T040, T100 and T101 rows to the S89 facts (T040a mutant run, T100d/T100e, T102 prototype), so the backlog matches the batch branch.
- 2026-11-21 (UTC) · claude-code/haiku-5.5 (bookkeeper) + S90 bookkeeping · Recorded T151c as done on the batch with its mutant run and fix round, marked T151 complete, and added the Claude-only session 90 throughput line, so the backlog matches the batch branch.
- 2026-11-21 (UTC) · opencode/deepseek-v4.1-flash-free + S91-bookkeeping (log line by claude-code/opus-5.5 manager after a quota stop) · Updated the T040 row to T040a merged and T040b/T040c done on the session-91 batch, and filed the crpg-server lib flake seen in the T040b mutant run.
- 2026-11-21 (UTC) · claude-code/opus-5.5 (manager) + S92 bookkeeping · Recorded T041d done on the session-92 batch with its mutant run and fix round, and T100-E4/T100f waiting for a model, because no OpenCode tier was available for bookkeeping.
- 2026-11-21 (UTC) · claude-code/opus-5.5 (manager) + S93 bookkeeping · Recorded T100f done with the baseline re-score, and T041d's Linux five-run leg done, because no OpenCode tier was available for bookkeeping.
- 2026-11-21 (UTC) · claude-code/opus-5.5 (manager) + session 94 · Added the T155 row and two follow-ups (D76c movement default, T155b M22), and marked the v4-resume, /3-endpoint and T041e rows as taken by T155.
- 2026-11-21 (UTC) · claude-code/opus-5.5 (manager) + S95 bookkeeping · Recorded T155c and T155d done on the session-95 batch and four more recurrences of the crpg-server lib flake, because no OpenCode tier was available for bookkeeping.
- 2026-11-21 (UTC) · claude-code/opus-5.5 (manager) + S96 bookkeeping · Recorded T155e done and T155 complete on PR #103, because no OpenCode tier was available for bookkeeping.
- 2026-11-22 (UTC) · claude-code/opus-5.5 (manager) + S97 bookkeeping · Added the T050/T050a/T050b/T049a rows and T026's deferral from D77, because the walk-demo wave was planned and its contracts approved this session.
- 2026-11-22 (UTC) · claude-code/opus-5.5 (manager) + S98 bookkeeping · Marked T050a, T050b and T049a done on the session 97 batch (PR #104), with T050b waiting for the user’s S-set review, because the walk-demo wave finished this session.
- 2026-11-22 (UTC) · claude-code/opus-5.5 (architect) + T156c · Added the T156, T156a–c rows and two proposed follow-ups (CI for the new client tests, retiring the peer NPC), so the backlog carries the combat-demo contract waiting for D78.
- 2026-11-22 (UTC) · claude-code/opus-5.5 (manager) + D78 answered · Moved T156/T156a/T156c to approved and ready, and added the server-derived AI sides follow-up the user chose as the long-term fix for D78a.
- 2026-11-22 (UTC) · claude-code/opus-5.5 (manager) + T156 built · Marked T156a–c done on the session batch with their routes and the user's T156b review.
- 2026-11-28 (UTC) · claude-code/opus-5.5 (manager) + T157 built · Added the T157 and T157a–g rows as done on the session batch with their routes and the user's S-set review, plus the T158–T162 and client-CI follow-ups.
- 2026-11-28 (UTC) · opencode-go/muse-spark-1.3-contributor + S105-bookkeeping · Added the T163 and T164 rows as done on mgr/session-105-batch (PR #107) and marked the two client-CI proposed rows done by T164.
- 2026-11-29 (UTC) · opencode-go/muse-spark-1.3-contributor + S107-bookkeeping · Added the T165a–d merged rows (PR #108) with the ten T165 follow-up rows, and marked the (crpg-ai) T141 row covered by T153 and T165 with no crpg-ai work.
- 2026-11-30 (UTC) · opencode-go/muse-spark-1.3-contributor + S109-bookkeeping · Added the T166a–g merged rows (PR #109) with the six T166 follow-up rows after F-rt-remote-orders, and marked F-rt-approach covered by T166.
- 2026-11-30 (UTC) · claude-code/opus-5.5 (architect) + T042c and T043 contracts · Marked T042c and the new T043 row (BACKLOG had none) as contract drafted, awaiting the user's approval, pointing at `tasks/T042c.md` and `tasks/T043.md`.
- 2026-11-30 (UTC) · opencode-go/muse-spark-1.3-contributor + S110-bookkeeping · Recorded the T043/T042c approvals and batch work, the T027c/T134 deferrals and the F-move-rate-hold follow-up row.
- 2026-11-30 (UTC) · opencode-go/muse-spark-1.3-contributor + S112-bookkeeping · Recorded the PR #110 merge on the T042c/T043 rows and marked the listed M4 rows merged to master with the PR #111 batch state.
- 2026-11-30 (UTC) · claude-code/opus-5.5 (manager) + M4 exit Q2 · Re-pointed the gate-10 row's campaign-wide save/load breadth to T070, as the user chose and T041's contract asked.
- 2026-11-30 (UTC) · claude-code/haiku-5.5 (bookkeeper) + S114-bookkeeping · Added the T166h and T166i rows after T166g, the M4 exit acceptance and the two open QUIC CI flakes under Not yet numbered, because the session-114 facts needed a backlog record.
- 2026-12-02 (UTC) · opencode-go/muse-spark-1.3-contributor + S120-books · Added the T167, T053a, T053b, T168, T054, T103, T059, T061 and T110 rows from the approved T167/T053 contracts and the draft T103 contract, recording parts, order, crates and ownership without inventing status.
- 2026-12-02 (UTC) · opencode-go/muse-spark-1.3-contributor + S121-bookkeeping · Recorded the T103/T059 approvals and the T103b/T059b/T059c/T053a batch landings on their rows, so the index matches the session 121 batch.
- 2026-12-06 (UTC) · claude-code/opus-5.5 + D85 · Added the T169–T172 rows for the any-CRPG scope decision, so the research run in flight and the ADR, data-family and M6-audit tasks it feeds are tracked.
- 2026-12-06 (UTC) · claude-code/opus-5.5 (manager) + S125 handover · Moved T169 from running to boundary-set and citation-checked, so its row says the next step is the fold into docs/research/T169/.
- 2026-12-06 (UTC) · claude-code/opus-5.5 (manager) + S126 bookkeeping · Marked T168 merged and T169 folded, and added the T168b2, T168d-tests and T173 follow-ups the session-125 handover listed, so they are tracked rather than carried in the handover.
- 2026-12-17 (UTC) · opencode-go/gpt-6-luna + T170-rows (ADR-0039 accepted) · Added T174–T206 for ADR-0039's F0, S and F13a rows and moved T170–T172 to their post-acceptance status, so each follow-on contract has an id before it is briefed.
- 2026-12-17 (UTC) · claude-code/opus-5.5 (manager) + T170-rows check · Corrected T176's and T186's depends-on cells to "Acceptance", because the worker had copied the ADR's Unblocks column for those two rows.
- 2026-12-18 (UTC) · claude-code/opus-5.5 (manager) + S130 · Moved T174, T186 and T192 to in progress (verified, awaiting review), T175 to on branch (merged into the session batch), and T177/T180 to next (draft contracts written).
- 2026-12-22 (UTC) · claude-code/opus-5.5 (manager) + D88 · Moved T177/T180 to ready (D88 approved), T186 to on branch (merged into the session batch), and added T207/T208, the import-narrowing follow-ups the user chose in D88 Q2.
- 2026-12-22 (UTC) · claude-code/opus-5.5 (manager) + S131 · Moved T176 and T180 to on branch (merged into the session batch) T177 to on branch (merged after review, with an erratum), and T187a to in progress (verified on its task branch, awaiting review), so the rows match the session 131 handover.
- 2026-12-22 (UTC) · claude-code/opus-5.5 (manager) + S132 · Moved T187a/T187b and T188 to on branch (reviewed, merged into the session batch), T189 to in progress (verified on branch), T178/T179/T181/T207/T208 to ready (D89 approved), and added T188c for T188's two low review gaps.
- 2026-12-22 (UTC) · claude-code/opus-5.5 (manager) + D89 · Added T207 to T178's dependencies, as T178's contract and D89 (T207 before T178) say.
- 2026-12-22 (UTC) · claude-code/opus-5.5 (manager) + S133 · Moved T181, T207 and T208 to on branch (merged into the session batch), T178 to in progress (step 1 of 4 running), T189 to human (waits on the user's schema review), and added T189d for T189's two low review gaps.
- 2026-12-22 (UTC) · claude-code/opus-5.5 (manager) + S134 · Moved T178 (four steps plus review fix), T189 (schema approved by the user), T188c and T189d to on branch (merged into the session batch), and marked T182's fact pack as running.
- 2026-12-22 (UTC) · claude-code/opus-5.5 (manager) + S134 handover update · Marked T182's fact pack as merged.
- 2026-12-23 (UTC) · claude-code/opus-5.5 (manager) + S136 · Moved T179 to on branch, added T209 (on branch), marked T182 and T193 ready with their parts (contracts approved D90/D91) and T195's fact pack as merged, catching up on session 135.
- 2026-12-23 (UTC) · claude-code/opus-5.5 (manager) + S136 handover · Moved T182 to in progress (T182a unit on branch) and T193 to in progress (T193l merged to `master`), and added T210 for the stale authorbench schema count.
- 2026-12-24 (UTC) · opencode-go/gpt-6-luna + S140-edits · Replaced the T183 rows and updated T182/T193/T195 statuses and T195 parts to reflect the T183/T195 contracts' manager edits.
- 2026-12-24 (UTC) · claude-code/opus-5.5 (manager) + S140 · Marked T195 and T195c done on the batch and added the T211 draft row for the crpg-data follow-ups the T183 and T193 contracts handed off.
- 2026-12-24 (UTC) · claude-code/opus-5.5 (manager) + D94 · Marked T211 approved, starting after T183f, as the user approved its contract.
- 2026-12-24 (UTC) · opencode-go/gpt-6-luna + S143-edits · Marked the eleven T183 parts and T211 done on the batch because T183 and T211 are done on the batch.
- 2026-12-25 (UTC) · opencode-go/gpt-6-luna + S144-edits · Recorded PR #120's merged task rows and split the D95-approved T184 and T194 contracts into their ordered parts for the next wave.
- 2026-12-25 (UTC) · claude-code/opus-5.5 (manager) + S144 handover · Marked T184a–d and T194a/b done on the batch and T184e in progress, and added T184f for the reviewer's low D2 tick gap, so the next session starts from the true state.
- 2026-12-25 (UTC) · claude-code/opus-5.5 (manager) + S144 handover update · Marked T184e's attempt 1 hang and WIP commit so the row shows where to resume.
- 2026-12-25 (UTC) · claude-code/opus-5.6 (manager) + S145 handover · Marked T184e and T194c done on the batch and T185 next with its fact pack, so the rows match the branch.
- 2026-12-25 (UTC) · claude-code/opus-5.6 (manager) + S146 wave start · Added T212 for the campaign-variable `not_executed` rows T184 handed off and marked T194d and T185 in progress, so the rows match the runs.
- 2026-12-25 (UTC) · claude-code/opus-5.6 (manager) + S146 handover · Marked T194d, T184f and T212 done on the batch, T185 ready for the architect, and noted what F13 must lift for host extras, so the rows match PR #121.
- 2026-12-25 (UTC) · claude-code/opus-5.6 (manager) + S147 wave start · Marked T184a–f, T194a–d and T212 done with PR #121 (the user approved T184b–d), so the rows match `master`; fact packs for T190/T191, T196, T199 and T200 are running.
- 2026-12-25 (UTC) · claude-code/opus-5.6 (manager) + user decision on T185's manager edits · Split T191 into T191a and T191b with ADR-0039's F0i row, and set T185 to reviewed and waiting on the user, so the rows match the decisions made.
- 2026-12-25 (UTC) · claude-code/opus-5.6 (manager) + S147 T185 merge · Marked T185 done on the batch after verify, the two-keys tests and a clean Claude review.
- 2026-12-25 (UTC) · claude-code/opus-5.6 (manager) + D97 · Split T190 and T196 into their approved parts and added T213 for the adapter's deletion, so each row is one crate and one run.
- 2026-12-25 (UTC) · claude-code/opus-5.6 (manager) + S148 handover · Set the status of T172, T190a, T190b, T191a, T196a and T199 to where session 148 left them.
- 2026-12-25 (UTC) · claude-code/opus-5.6 (manager) + D98 · Split T199 into its four approved parts, so each row is one crate and one run.
- 2026-12-25 (UTC) · claude-code/opus-5.6 (manager) + D99 · Set T191a to approved, so it can be dispatched when the Rust slot frees.
- 2026-12-25 (UTC) · claude-code/opus-5.6 (manager) + T172 check · Set T172 to checked and added T214 to T216 for the gaps no row covered.
- 2026-12-25 (UTC) · claude-code/opus-5.6 (manager) + S149 handover · Set T203 to where session 149 left it.
- 2026-12-26 (UTC) · claude-code/opus-5.6 (manager) + S150 handover · Set T196b to done on the batch, T203 to waiting for the user's decisions, and T215 and T216 to drafted.
- 2026-12-26 (UTC) · claude-code/opus-5.6 (manager) + D100 · Split T203 into its five approved parts and added T217 for the user's `crpgc new` answer.
- 2026-12-26 (UTC) · claude-code/opus-5.6 (manager) + D101 · Set T215 and T216 to approved, T199a to done on the batch and T191a to in progress.
- 2026-12-26 (UTC) · claude-code/opus-5.6 (manager) + S151 handover · Set T196c to done on the batch, T196d to ready and T191a to where session 151 left it.
- 2026-12-26 (UTC) · claude-code/opus-5.5 (manager) + D102 · Marked T214 and T191b contract-approved after the user's approval.
- 2026-12-26 (UTC) · claude-code/opus-5.5 (manager) + T218 landed · Added the T218 row for CRPG Atlas Phase 0, done on the session 152 batch.
- 2026-12-26 (UTC) · claude-code/opus-5.5 (manager) + T219 landed · Added the T219 row for the Atlas renderer spike, done on the session 152 batch.
- 2026-12-26 (UTC) · claude-code/opus-5.5 (manager) + Atlas Phase 1 · Added rows T220–T223 for the approved Phase 1 order.
- 2026-12-26 (UTC) · claude-code/opus-5.5 (manager) + S153 bookkeeping · Marked T214, T216, T220 and T224 done on the S152 batch, recorded T203a's two keys, and added the T224 row.
- 2026-12-26 (UTC) · claude-code/opus-5.5 (manager) + S154 bookkeeping · Marked T222 done on the session 154 batch and added the T225 row for the Atlas brief line.
- 2026-12-26 (UTC) · claude-code/opus-5.5 (manager) + S155 bookkeeping · Added T226 and T227 as done on the session 155 batch and moved T203a, T217 and T223 to where session 155 left them.
- 2026-12-26 (UTC) · claude-code/opus-5.5 (manager) + D104 · Marked T217's contract approved and added T228 for `crpgc new campaign`, as the user decided.
- 2026-12-26 (UTC) · claude-code/opus-5.5 (manager) + T223 · Marked T223 done with its main finding, that no assisted worker called the Atlas.
- 2026-12-26 (UTC) · claude-code/opus-5.5 (manager) + D105 · Added T229 for the pre-answered Atlas brief and its rerun, as the user chose.
- 2026-12-27 (UTC) · claude-code/opus-5.5 (manager) + S156 bookkeeping · Moved T196d to its fix run and T199c to done on the session 156 batch.
- 2026-12-27 (UTC) · claude-code/opus-5.5 (manager) + S156 handover update · Marked T196d done on the session 156 batch after its fix run.
- 2026-12-27 (UTC) · claude-code/opus-5.6 + D106 · Opened T171a and T171b for contract work beside the F0 rows.
- 2026-12-27 (UTC) · claude-code/opus-5.6 (manager) + S157 bookkeeping · Marked T217a done, T229 in progress and T171a split into three parts with its drafts landed.
- 2026-12-27 (UTC) · claude-code/opus-5.6 (manager) + S158 bookkeeping · Marked T196e done and waiting for the S-set review, T229 done with its rerun held, and T171a1 proposed.
- 2026-12-27 (UTC) · claude-code/opus-5.6 (manager) + S159 bookkeeping · Marked T191a, T196e and T203a done after the user's S-set approvals, T171a1 approved, T171a2 proposed, and T229b done, so the rows match D107 and the batch.
- 2026-12-27 (UTC) · claude-code/opus-5.6 (manager) + D108 · Marked T171a2 approved and gave the privileged protocol row the two award operations.
- 2026-12-27 (UTC) · claude-code/opus-5.6 (manager) + S160 bookkeeping · Updated the T171 row with the built parts of T171a1 and the two T171a3 drafts, so it matches the branches.
- 2026-12-27 (UTC) · claude-code/opus-5.6 (manager) + S161 bookkeeping · Marked T171a1 built and T171a3 proposed in the T171 row, so it matches the batch.
- 2026-12-28 (UTC) · claude-code/opus-5.6 (manager) + S163 bookkeeping · Marked T171a1 merged in the T171 row, because the user merged PR #130.
- 2026-12-28 (UTC) · claude-code/opus-5.6 (manager) + S164 bookkeeping · Marked T196f done, T196g ready and T171a2 a and b built, so the rows match the branches.
- 2026-12-28 (UTC) · claude-code/opus-5.6 (manager) + D109 · Marked T171a3 approved in the T171 row.
- 2026-12-28 (UTC) · claude-code/opus-5.6 (manager) + T171a2 c, d · Updated the T171 row: parts a to d are built and unreviewed.
- 2026-12-28 (UTC) · claude-code/opus-5.6 (manager) + S166 bookkeeping · Updated the T171 row: T171a2 is built and reviewed, and F3 is split into T171b1 to T171b4.
- 2026-12-28 (UTC) · claude-code/opus-5.6 (manager) + S167 bookkeeping · Updated the T171 row: T171a2 is merged into the batch after the user's schema approval, so T171a3 is ready.
- 2026-12-28 (UTC) · claude-code/opus-5.6 (manager) + D110 · Marked T171b1 and T171b2 approved in the T171 row and named the follow-ons T171b5 and T171b6.
- 2026-12-28 (UTC) · claude-code/opus-5.6 (manager) + T229 · Marked the T229 rerun done with its result.
- 2026-12-28 (UTC) · claude-code/opus-5.6 (manager) + S169 bookkeeping · Marked T196g done and updated the T171 row with T171a3's progress and the T171b3 contract, so the rows match the branches.
- 2026-12-29 (UTC) · claude-code/opus-5.6 (manager) + D111 · Opened T230 and pointed the T171 row at it.
- 2026-12-29 (UTC) · claude-code/opus-5.6 (manager) + user answer · Added T171b7 to the T171 row, because the user wants pre-made characters with different speeds later.
- 2026-12-29 (UTC) · claude-code/opus-5.6 (manager) + T230 merged · Marked T230 done and updated the T171 row.
- 2026-12-29 (UTC) · claude-code/opus-5.6 (manager) + D112 · Marked T171b3 approved and added T171b8 to the T171 row.
- 2026-12-30 (UTC) · claude-code/opus-5.6 (manager) + S170 bookkeeping · Updated the T171 row with T171a3 built and the T196h, T196i and T200 rows with their briefs and drafts.
- 2026-12-30 (UTC) · claude-code/opus-5.6 (manager) + S171 bookkeeping · Marked T196h and T196i done and T200 as waiting for the user's approval.
- 2026-12-31 (UTC) · Codex/GPT-6 + privacy review · Kept dispatch outcomes without publishing plan changes or reset dates.
- 2027-01-02 (UTC) · claude-code/opus-5.6 (manager) + D113 · Marked T200 approved and T171a3's schema approved, and added T191c.
- 2027-01-02 (UTC) · claude-code/opus-5.6 (manager) + S174 bookkeeping · Updated T171 and T199d and added T204r, so the rows match the batch.
- 2027-01-02 (UTC) · claude-code/opus-5.6 (manager) + T199d merged · Marked T199d done on the batch.
- 2027-01-02 (UTC) · claude-code/opus-5.6 (manager) + D116 · Marked T204r approved and T200a merged, and added T204s (from decision 3A) and T231 (a flaky test seen on PR #136's CI).
- 2027-01-02 (UTC) · claude-code/opus-5.6 (manager) + S175 bookkeeping · Updated T200 and T204r and added F11r, so the rows match the batch.
- 2027-01-02 (UTC) · claude-code/opus-5.6 (manager) + D118 · Marked T200b merged, so the row matches the batch.
- 2027-01-02 (UTC) · claude-code/opus-5.6 (manager) + D119 · Marked T204r3 and T204r1 merged and T204r2 building, so the row matches the batch.
- 2027-01-02 (UTC) · claude-code/opus-5.6 (manager) + D120 · Updated F11r with the user's answers and condition, and T204r with r2 built.
- 2027-01-02 (UTC) · claude-code/opus-5.6 (manager) + S177 bookkeeping · Updated T204r and F11r after the T204r2 review and the split-party check, so the rows match the batch.
- 2027-01-02 (UTC) · claude-code/opus-5.6 (manager) + D121 · Marked T204r2 and T231 merged on the batch and T204r4 building, so the rows match it.
