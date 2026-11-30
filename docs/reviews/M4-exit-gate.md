# M4 exit gate report

Facts for the M4 exit review, with every `path:line` opened; the last three
sections are the manager's judgment. Sources:
`docs/IMPLEMENTATION_PLAN.md:169` (the seven criteria, lines 173–181), the
current `tasks/BACKLOG.md` and `docs/PROJECT_STATE.md`. The evidence sheet
`docs/reviews/M4-exit-facts.md` (2026-11-22) was the starting point; its two
stale places are re-checked below (criterion 3 and criterion 5).

## 1. Exit criteria

**1. Two headless scripted clients connect over real QUIC to a dedicated
server, move, fight, and end with identical visible state. — met.**
Strongest tests: `dedicated_server_two_clients_fight_to_identical_state`
(`crates/crpg-server/tests/dedicated_smoke.rs:598`) and
`dedicated_server_two_clients_move_to_identical_positions`
(`crates/crpg-server/tests/dedicated_smoke.rs:1238`), both over the dedicated
binary with real QUIC clients. CI: `check` job
(`.github/workflows/ci.yml:102`), step `cargo test --workspace --locked`
(`.github/workflows/ci.yml:184`), matrix `ubuntu-latest` and `windows-latest`
(`.github/workflows/ci.yml:105`). Gap: none found.

**2. A 5,000-tick desync test with loss and jitter passes. — met.**
Test: `d1_five_thousand_ticks_under_loss_and_jitter`
(`crates/crpg-testkit/tests/desync.rs:263`) runs five 1,000-cycle blocks under
`Faults::SPEC`, checkpointed after each. CI: `check` job
(`.github/workflows/ci.yml:102`), step `cargo test --workspace --locked`
(`.github/workflows/ci.yml:184`), both OSes (`.github/workflows/ci.yml:105`).
Gap: none found. That the channel is the simulated transport is stated at
`docs/PROJECT_STATE.md:10`.

**3. The malicious-client suite passes. — met with noted gap.**
Tests, beyond the older `crates/crpg-net/tests/malicious_client.rs` and
`crates/crpg-testkit/tests/host_malicious.rs` cases: T042c1
`welcome_body_refusals` (`crates/crpg-net-quic/tests/hostile_welcome.rs:441`),
T042c2 `replica_refusal_fences_like_br13`
(`crates/crpg-godot/src/core/tests/hostile.rs:44`), and T043a
`lane0_frames_refill_at_40_per_second`
(`crates/crpg-server/tests/host_rate_policy.rs:131`). CI: `check` job
(`.github/workflows/ci.yml:102`), step `cargo test --workspace --locked`
(`.github/workflows/ci.yml:184`), both OSes (`.github/workflows/ci.yml:105`);
`crpg-godot`'s `core` module, including `hostile.rs`, is compiled without the
`engine` feature (`crates/crpg-godot/src/lib.rs:12`,
`crates/crpg-godot/src/core/tests.rs:1297`). The evidence sheet cited
`tasks/BACKLOG.md:372`; that line no longer holds a T042c row, which is now
`tasks/BACKLOG.md:419` and records T042c1 done and mutant reviews next; T043a
is recorded at `tasks/BACKLOG.md:420`. Gap (closed at session 112): T042c1 and T043a merged with PR #110
(`c2f95b1`); T042c2's suite and both closing mutant runs are on PR #111
(`mgr/session-112-batch`). The BACKLOG row still says T042c2 next
(`tasks/BACKLOG.md:419`); session 112's bookkeeping updates it.

**4. Reconnection within the 30-second grace works. — met.**
Strongest tests: `the_boundary_is_exact`
(`crates/crpg-server/tests/host_reconnect.rs:820`, denied at 30,098 ms,
accepted at 30,099 ms, denied at 30,100 ms) and
`a_resumed_binding_graces_again_on_silent_loss`
(`crates/crpg-server/tests/host_quic_resume.rs:1233`). CI: `check` job
(`.github/workflows/ci.yml:102`), step `cargo test --workspace --locked`
(`.github/workflows/ci.yml:184`), both OSes (`.github/workflows/ci.yml:105`).
Gap: none found.

**5. Save/load equivalence holds (gate 10). — met with noted gap.**
Tests: `file_save_load_equivalence`
(`crates/crpg-server/tests/host_save.rs:725`, the `both_versions!` expansion
over the function at `:709`) and
`repeated_restarts_match_uninterrupted_run`
(`crates/crpg-server/tests/host_save.rs:749`, function at `:727`). CI:
`check` job (`.github/workflows/ci.yml:102`), step
`cargo test --workspace --locked` (`.github/workflows/ci.yml:184`), both OSes
(`.github/workflows/ci.yml:105`). The evidence sheet cited
`tasks/BACKLOG.md:536` for this gap; the gate-10 row now sits at
`tasks/BACKLOG.md:585`, and it still says
campaign-wide breadth (spec §8 "every fixture campaign") "comes with
T040/T041", and no `tasks/BACKLOG.md` or `docs/PROJECT_STATE.md` line records
it done. Gap: campaign-wide breadth is still open, and the gate row records
per-target, in-process equivalence with no golden (`tasks/BACKLOG.md:585`).

**6. Windows and Linux dedicated-server artifacts build (gate 12). — met.**
Tests: `help_and_version` (`crates/crpg-server/tests/server_binary.rs:344`)
and `serves_logs_and_saves_on_quit`
(`crates/crpg-server/tests/server_binary.rs:627`). CI: `server-artifacts` job
(`.github/workflows/ci.yml:480`), matrix `windows-latest` / `ubuntu-latest`
(`.github/workflows/ci.yml:484`–`:489`), step
`cargo build --release --locked -p crpg-server --bin crpg-server`
(`.github/workflows/ci.yml:531`), then "The built binary runs"
(`.github/workflows/ci.yml:533`). Both matrix legs run both steps. Gap: none
found.

**7. Smoke tests pass for Windows embedded, Windows dedicated and Linux
dedicated (gate 13). — met.**
Tests: `smoke.gd` (`apps/client/tests/smoke.gd:1`, a headless playthrough of
`Main.tscn`) for Windows embedded; the two `dedicated_smoke.rs` cases above
(`crates/crpg-server/tests/dedicated_smoke.rs:598`, `:1238`) for the dedicated
legs. CI: `client` job (`.github/workflows/ci.yml:192`) on `windows-latest`
(`.github/workflows/ci.yml:193`), step `BR-22 smoke`
(`.github/workflows/ci.yml:313`); `check` job
(`.github/workflows/ci.yml:102`), step `cargo test --workspace --locked`
(`.github/workflows/ci.yml:184`), both OSes (`.github/workflows/ci.yml:105`).
Gap: none found.

## 2. What merged in M4

Every task id in the M4 tables of `docs/IMPLEMENTATION_PLAN.md` (4A at
`:183`–`:194`, 4B at `:196`–`:201`, 4C at `:203`–`:232`, 4D at `:234`–`:239`,
4E at `:241`–`:248`). Status text is the BACKLOG row's; route, model and
attempts are recorded only where those rows or `docs/PROJECT_STATE.md` state
them. Deferred by the user on 2026-11-30: T027c to M10, T044 to M13, T134 and
T109 to M11 (`docs/PROJECT_STATE.md:10`).

| Task | Status (BACKLOG, or as noted) | Route / model / attempts | Source |
|---|---|---|---|
| T022 | done | not recorded | `tasks/BACKLOG.md:103` |
| T023 | done | not recorded | `tasks/BACKLOG.md:105` |
| T023b | done | not recorded | `tasks/BACKLOG.md:109` |
| T024 | merged PR #72 | two-keys tests: Sonnet 5.5 attempt 7 | `tasks/BACKLOG.md:110` |
| T025a | T025a1 merged PR #74; T025a2 in session 28 batch | T025a2: DeepSeek V4.1 Flash, one review fix | `tasks/BACKLOG.md:116` |
| T025b-i | done on batch, PR pending | implementation Go Muse Spark; two-keys Go DeepSeek V4 Pro; mutant fixes free DeepSeek V4.1 Flash | `tasks/BACKLOG.md:117` |
| T025b-q | done on batch, PR pending | implementation Go DeepSeek V4 Pro, two runs; fix round free DeepSeek V4.1 Flash | `tasks/BACKLOG.md:118` |
| T043 | open: contract approved, T043a done, mutant review next | T043a Go DeepSeek V4.1 Flash attempt 1 | `tasks/BACKLOG.md:420` |
| T027b | merged PR #76 | not recorded | `tasks/BACKLOG.md:126` |
| T027c | deferred to M10 | not recorded | `tasks/BACKLOG.md:127` |
| T108 | in PR #61; needs the user's H-accept — the row says in PR #61, `docs/PROJECT_STATE.md:794` records PRs #61–#63 merged | not recorded | `tasks/BACKLOG.md:242` |
| T109 | deferred to M11 | not recorded | `docs/PROJECT_STATE.md:10` (no BACKLOG row) |
| T134 | deferred to M11 | not recorded | `tasks/BACKLOG.md:353` |
| T135 | implemented and reviewed; in session 14 batch, S-set review awaited | Claude implementer Sonnet 5.5; MiMo-V2.6-Pro two-keys; verify PASS | `tasks/BACKLOG.md:354`, `:268` |
| T136 | T136a merged PR #64; T136b/T136c merged PR #70 | contract architect Opus 5.5; implementation route not recorded | `tasks/BACKLOG.md:355` |
| T137 | T137a–c merged PR #71; T137b-tests merged PR #93 | T137b-tests Claude implementer (model not recorded) | `tasks/BACKLOG.md:356`, `:292` |
| T138 | T138a–e merged PR #70 | contract architect Claude (model not recorded) | `tasks/BACKLOG.md:357` |
| T139 | two-keys suites done; T139b/c-tests merged PR #86, other parts in earlier batches | Claude Sonnet 5.5 blind writer; DeepSeek V4.1 Flash Free attempt 3 fix | `tasks/BACKLOG.md:358` |
| T140 | contract approved D52; T140a–e merged PRs #90/#91; T140r1/r2 merged PR #92 | T140a Claude implementer (Sonnet), Claude reviewer, two-keys from another lab; others not recorded | `tasks/BACKLOG.md:359`, `:363`–`:370` |
| T141 | complete, merged PR #93 | not recorded | `tasks/BACKLOG.md:360` |
| T142 | merged PR #86 | T142a/b Claude implementer Sonnet 5.5; two-keys DeepSeek V4.1 Flash Free | `tasks/BACKLOG.md:361` |
| T143 | complete, merged PR #93 | not recorded | `tasks/BACKLOG.md:362` |
| T034 | done, ADR-0036 accepted | Opus architect; fact sheet Beam | `tasks/BACKLOG.md:335` |
| T035v | implemented, verify PASS 11/11 | Sonnet 5.5 | `tasks/BACKLOG.md:336` |
| T035 | split a/b/c; a, b and c done | T035a Sonnet 5.5; T035b/c Claude Sonnet | `tasks/BACKLOG.md:338`–`:340` |
| T148 | implemented, verify PASS 11/11 | Sonnet 5.5 | `tasks/BACKLOG.md:341` |
| T036 | row says split, a/b reviewed, c next; T036c row says done (D51) — sources disagree | Claude Sonnet | `tasks/BACKLOG.md:342`, `:345` |
| T149 | done (T149a and T149b) | T149b Claude Sonnet attempt 1; fact sheet DeepSeek V4.1 Flash | `tasks/BACKLOG.md:346` |
| T026p | complete on session 58 batch, PR pending | not recorded | `tasks/BACKLOG.md:123` |
| T037 | contract approved; a–e all done, T037a merged PR #97 | T037a DeepSeek V4.1 Flash attempt 1; T037d fix free DeepSeek V4.1 Flash | `tasks/BACKLOG.md:407`–`:412` |
| T150 | T150a/b done PR #98; T150c done session-77 batch | T150c Go DeepSeek V4.1 Flash | `tasks/BACKLOG.md:380` |
| T151 | a, b, c complete; T151c awaits the user's H-review | Go Muse Spark, Go DeepSeek V4.1 Flash, Go DeepSeek V4 Pro; T151c Claude Sonnet 5.5 | `tasks/BACKLOG.md:382`–`:385` |
| T154a | done, approved; PR pending | not recorded | `tasks/BACKLOG.md:387` |
| T154b | done, PR #98 | Go Muse Spark attempt 1; fix rounds Go Muse Spark plus a manager one-line fix | `tasks/BACKLOG.md:388` |
| T154c | done, PR #98 | Go Muse Spark attempt 1; fix rounds Go Muse Spark | `tasks/BACKLOG.md:389` |
| T154d | done on session-77 batch | Go DeepSeek V4.1 Flash attempt 1; fix A Go DeepSeek V4.1 Flash | `tasks/BACKLOG.md:390` |
| T038 | done | not recorded | `tasks/BACKLOG.md:131` |
| T039 | done | not recorded | `tasks/BACKLOG.md:132` |
| T040 | T040a merged PR #100; T040b/T040c done on batch; user's S-set review and PR #101 pending | T040b Claude Sonnet implementer attempt 1; T040c Claude implementer attempt 1 | `tasks/BACKLOG.md:137` |
| T041 | parts a–d done on batches; T041e (= T155e) done; Linux five-run leg done | T041a Go DeepSeek V4 Pro attempt 1; T041b/c Go DeepSeek V4.1 Flash attempt 1; T041d Claude Sonnet 5.5 attempt 1 | `tasks/BACKLOG.md:143`, `:144` |
| T042 | open as a parent: no T042 row in the current BACKLOG; T042a and T042b1–b4 are done, PR pending | T042a Go DeepSeek V4.1 Flash attempt 2; T042b1 Go DeepSeek V4 Pro attempt 1; T042b2/b4 Go DeepSeek V4.1 Flash attempt 1; T042b3 free DeepSeek V4.1 Flash attempt 1 | `tasks/BACKLOG.md:414`–`:418` |
| T044 | deferred to M13 | not recorded | `docs/PROJECT_STATE.md:10` (no BACKLOG row) |

T042c and T043a are not ids in the plan's M4 tables; they are the closing
M4 work and are listed here for completeness: T042c contract approved, T042c1
done on the session-110 batch (Go DeepSeek V4 Pro attempt 1), T042c2 next
(`tasks/BACKLOG.md:419`); T043a done there (Go DeepSeek V4.1 Flash attempt 1)
(`tasks/BACKLOG.md:420`). Session 112: T042c2 done on PR #111 (Go DeepSeek
V4.1 Flash attempt 1, after free DeepSeek V4.1 Flash refused on `quota`); its
mutant run and T043a's on Go DeepSeek V4.1 Flash, each attempt 1.

## 3. Mutant results for the closing tasks

| Task | Result | Record |
|---|---|---|
| T042c1 | 14/14; MW4 is killed only by the full suite, not by `hostile_welcome` alone | `reviews/T042c1/README.md:42`, row at `:30`, finding at `:49` |
| T043a | 7/7; no survivors | `reviews/T043a/README.md:52`, survivor section at `:47` |
| T042c2 | 7/7; each killed by its named test (HG1–HG3), no other killer | `reviews/T042c2/README.md` |

## 4. Repeat incidents and lessons

- Free-tier refusals at start (`quota` or `model`) recurred: session 105
  (`docs/PROJECT_STATE.md:15`), 106 (`:14`), 107 (`:13`), 109 (`:11`) and 110
  (`:10`).
- A slot left holding a finished or merged branch was refused as
  `slot-occupied`: sessions 105 (`docs/PROJECT_STATE.md:15`), 106 (`:14`) and
  109 (`:11`); the general slot rule is lesson L2 (`docs/agents/LESSONS.md:8`).
- Runs ended with work uncommitted (120-step cap, or a shell denial), and the
  manager committed the leftover: session 106 (`docs/PROJECT_STATE.md:14`),
  session 110 (`:10`); the same class of leftover was recorded after earlier
  PASSes (`docs/PROJECT_STATE.md:34`, session 84).
- `verify_task.py` scope/base mistakes recurred: session 108
  (`docs/PROJECT_STATE.md:12`) and 109 (`:11`).
- A local-time date was written where UTC was required: session 108
  (`docs/PROJECT_STATE.md:12`).
- Claude Code's memory reaper stopped idle runs after the worker had
  committed: session 109 (`docs/PROJECT_STATE.md:11`).
- A batch was missing a task-branch commit and failed with `CAMPAIGN_IO: open
  root`: session 104 (`docs/PROJECT_STATE.md:16`), which also records the
  `git cherry` check that would have caught it.
- The intermittent CI `CAMPAIGN_IO: open root` failure on some runners
  recurred in session 111 (`docs/PROJECT_STATE.md:9`); the same line records
  PR #110's Windows `check` failing `hostile_welcome.rs` H2 on a close/write
  race.
- Godot `--import` left untracked `*.uid` files that failed verify's scope
  check: session 105 (`docs/PROJECT_STATE.md:15`).
- A mutant's named killer can be wrong, and a part's own suite can miss a
  non-equivalent mutant: T042c1 MW4 and MW3
  (`reviews/T042c1/README.md:49`, `:57`); the standing rule that every test
  needs a mutation proof is L3 (`docs/agents/LESSONS.md:9`).

## 5. Open follow-ups after M4

Rows in `tasks/BACKLOG.md` created by M4 work that are still open:

- T025b-i follow-up P7 (Cancel bytes at the resume cap boundary),
  `tasks/BACKLOG.md:119`.
- T025b-q follow-up R6 (a `Busy` resume closing with `ServerBusy`),
  `tasks/BACKLOG.md:120`.
- `crpgc` generation of dedicated invitation, AI and area files,
  `tasks/BACKLOG.md:139`.
- Native Windows service control that saves on an SCM stop,
  `tasks/BACKLOG.md:140`.
- Bump `ctrlc` and `nix` through review, `tasks/BACKLOG.md:141`.
- Require both `server-artifacts` contexts in the master ruleset,
  `tasks/BACKLOG.md:142`.
- T155b mutant M22 (`open_bi` failure maps to `Handshake`),
  `tasks/BACKLOG.md:199`.
- Lane-1 mirror for T041 D4 (exactly-once moves in real time),
  `tasks/BACKLOG.md:200`.
- T150c mutant survivors T02/T03, D02 and D25,
  `tasks/BACKLOG.md:381`.
- T154c mutant survivors c04 and h06, `tasks/BACKLOG.md:391`.
- T141 follow-ups: bind-time host-facts order (`tasks/BACKLOG.md:392`), v3
  join/leave (`:393`), real-time proposals (`:394`), QUIC `/3` route (`:395`).
- T143 consumers (preview protocol, host handler, HUD),
  `tasks/BACKLOG.md:397`.
- T142 warning follow-up, `tasks/BACKLOG.md:398`.
- `PreviewWire` sequence-form decision, `tasks/BACKLOG.md:399`.
- T037e follow-up (authored values that separate speed, step and cost),
  `tasks/BACKLOG.md:413`.
- F-move-rate-hold: online holds a rate-limited movement order instead of
  dropping it, `tasks/BACKLOG.md:421`.
- Announce the nav revision to clients, `tasks/BACKLOG.md:424`.
- Call `place` after area transfers and spawns, `tasks/BACKLOG.md:426`.

## Usage

- **Claude.** Not aggregated across M4. Per-session subagent figures are in
  the session facts of `docs/PROJECT_STATE.md` (for example sessions 92–96 and
  100, when the free and Go tiers were out and every run went to Claude
  implementers and reviewers at 29k–460k subagent tokens each). Sessions
  110–112 started no Claude subagent apart from session 110's T043 architect.
  The user's `/usage` is the figure of record for the gate.
- **OpenCode.** `opencode stats --days 30` (all projects): 521 sessions,
  24.9k steps, 2.8b tokens, 97.4% tool success over 20 active days. `oc.py`
  records $0.00 per run because Go is a flat subscription (Go Plus since
  2026-11-15); the Go quota left is shown only on the dashboard.

## Planned vs actual routing

- **Plan** (`docs/agents/MANAGER.md` §3.5): free Zen models first, then paid
  Go, Claude for S-set, contracts and escalations.
- **Actual:** the free tier almost never ran. Free DeepSeek V4.1 Flash
  refused on `quota` and free Muse Spark on `model` at the start of nearly
  every session from 105 to 112 (§4 above), so Go took the runs. `oc.py stats
  --since 2026-11-25`, role `implement`: Go DeepSeek V4.1 Flash 81% first-pass
  (13/16, 28 runs), Go Muse Spark 100% (7/7, flagged `PROMOTE?`), Go DeepSeek
  V4 Pro 100% (2/2), free DeepSeek V4.1 Flash 33% (1/3, 5 `quota`), free Muse
  Spark 0/2 (3 `model`).
- **Claude:** used as planned for contracts (Opus architect for T041, T043,
  T042c and the T155/T156/T165/T166 contracts) and, out of plan, as the main
  implementer in sessions 92–96 and 100 when every OpenCode tier was out.
- Every M4-closing package of sessions 110–112 (T043a, T042c1, T042c1 fix A,
  T042c2, three mutant runs) passed verify on its first Go attempt.

## Verdict and questions for the user

**Manager's verdict: M4 exit criteria are met once PR #111 merges with CI
green.** Criteria 1, 2, 4, 6 and 7 are met as the facts above show.
Criterion 3 is met: the client-side, host-side, hostile-server (QUIC and
bridge) and rate/queue suites all run in the `check` job, and the three
closing parts' mutant tables were killed in full (14/14, 7/7, 7/7).
Criterion 5 is met at the scope gate 10 records (per-target file save/load
equivalence, V1 and V2, both OSes); the spec §8 "every fixture campaign"
breadth was never built. T041's approved contract already says T041 adds
no breadth and to re-point it to T070 or a new row (`tasks/T041.md:1153`),
but the gate-10 row was not updated (`tasks/BACKLOG.md:585`).

Not gate defects, but owed: many M4 rows in `tasks/BACKLOG.md` still say
"PR pending" or "on batch" for work that has merged (§2: T025b-i, T025b-q,
T026p, T108, T135, T036, T040, T042, T154a). A bookkeeping sweep will update
them; no decision needed.

Questions, each with a recommendation:

1. **Accept the M4 exit once PR #111 is green?** Recommended: yes.
2. **Campaign-wide save/load breadth** (load every fixture campaign, run 500
   ticks, save, load, run 500 more, compare with an uninterrupted run): move
   it to T070 (automated acceptance) as T041 said, or open its own row now?
   Recommended: to T070, so it does not hold up M4 or M6.
3. **The intermittent CI `CAMPAIGN_IO: open root` failure** (some runners
   refuse every Godot campaign open; a re-run passes): it does not block the
   exit, but needs the diagnostic step in `.github/workflows/ci.yml`, a
   protected file only the user edits. Recommended: run
   `python C:/crpg/dev/crpg-slots/manager/ci_diag.py .github/workflows/ci.yml`
   and commit it to the next batch.
4. **Free Muse Spark in the routing table:** it has refused with `model` at
   every start since session 105, and infrastructure refusals never demote a
   model. Recommended: drop it from the free-first column until a scout run
   succeeds, so sessions stop spending a dispatch on it.

## User answers (2026-11-30, session 113)

1. Accepted: M4 exits once PR #111 merges with CI green.
2. Campaign-wide save/load breadth moves to T070 (automated acceptance), as
   T041 said; the gate-10 row and T070's plan row now point there.
3. Open: the CI diagnostic still waits on the user running `ci_diag.py`.
4. Free Muse Spark leaves the free-first column (`MODELS.md` §4,
   `MANAGER.md` §3.5) until a scout run on it succeeds; paid Go Muse Spark
   stays.

## Agent log

- 2026-11-30 (UTC) · opencode-go/deepseek-v4.1-flash + M4 exit gate draft · Wrote the fact-only first draft from the 2026-11-22 evidence sheet, re-checking the criterion-3 hostile-server suites and the criterion-5 gate row where that sheet was stale.
- 2026-11-30 (UTC) · claude-code/opus-5.5 (manager) + M4 exit gate · Wrote the usage, routing and verdict sections and the four questions, and updated the closing-task facts for PR #110's merge and T042c2's 7/7 mutant run.
- 2026-11-30 (UTC) · claude-code/opus-5.5 (manager) + M4 exit answers · Recorded the user's answers to Q1, Q2 and Q4; Q3 stays open until the diagnostic runs.
