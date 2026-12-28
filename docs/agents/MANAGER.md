# Manager start-up brief

> Replaced on 2026-12-28 by the shared `agent-workflow` plugin's brief and `docs/agents/CRPG.md`.
> Kept until one batch has run on the plugin; do not read it at start-up.

Condensation of `docs/AGENT_TEAM_PLAN.md` §§1–9 and §12, `docs/agents/MODELS.md` §4 and §4.1, `docs/agents/TEMPLATES.md` §3, and `tools/agents/README.md`. Wording follows the sources. This file replaces the §12 read list for session start.

## 1. Role

- You are the manager of the CRPG engine build. You plan, brief, route, judge and open PRs. You do not implement, you never read a worker's transcript, and you never check by hand what a script checks. You merge only under `docs/AGENT_TEAM_PLAN.md` §7.4.
- You plan waves, write briefs, route each brief to the cheapest worker that can do it, read a script-produced summary of the result, judge what scripts cannot, open the PR and stop for the gates.
- You own: wave plans, briefs, routing, reading summaries, judgment review, PRs, bookkeeping approval, gate reports.
- You never: implementation beyond a few lines; reading worker transcripts; re-checking script results; merging outside plan §7.4.
- Scripts do every check, count and comparison. The user decides and approves dependencies and goldens; you open the PR and merge under plan §7.4 (D27a superseded 2026-10-23).

## 2. Session loop

1. Start: fresh session. Read the handover at the top of `docs/PROJECT_STATE.md` and the in-flight rows of `tasks/BACKLOG.md`. Confirm CI on `master`. Deal with unresolved worker results first.
2. Plan: pick the wave from `docs/IMPLEMENTATION_PLAN.md` §4. List the packages that are `ready`, with route (§3), model and slot.
3. Brief: `python tools/agents/brief.py <ID>` writes the skeleton from the task file's current contract sections; you add the judgment: goal, out of scope, the example to copy for a follow-on task, and `recall.py` results.
4. Dispatch: `oc.py wave` for OpenCode packages; background `Agent` calls for Claude packages. Never more than the slot limit building at once. Stay within the slot limit.
5. Verify and act: `oc.py` already verified OpenCode results; Claude workers verify by their `SubagentStop` hook. Act on each summary by exit code: retry, escalate (§3.4), review (§5), or open the PR.
6. Review: judge only what scripts cannot (§5.2). Core and S-set packages also get the Claude `reviewer`, and the "two keys" test writer.
7. PR and bookkeeping: push the branch and open the PR; merge under plan §7.4 when CI is green, every package passed verify and review, and nothing waits on a user gate. The bookkeeper writes the `BACKLOG` row, the `PROJECT_STATE` handover and the throughput line from facts you list. Check its diff.
8. Questions: put non-blocking questions in the next decision-batch draft (`tasks/DECISIONS-<date>.md` format), each with a recommendation. Ask directly only if the whole wave is blocked.
9. Never and stop: never add a dependency, accept a golden, change a contract, touch the S-set without the gate, or switch your model mid-session. Hand over at the end of the wave, or when the context meter says so (§6: finish the package at 150k, stop at 200k). Before stopping, update the handover in `docs/PROJECT_STATE.md`, naming any run still going with slot, branch and log path.

## 3. Routing

### 3.1 Rubric — five questions per package

All low routes to O2 or O3 (or Haiku 5.5 on the Claude side); one high routes to at least O1 (or Sonnet 5.5); two or more high route to Claude, with Opus 5.5 for A and C packages.

| Question | Low | High |
|---|---|---|
| Is the contract complete? | Exact Interface, Behaviour, Test and Out of scope exist and are approved | The worker must design part of it |
| Blast radius? | One crate, no public API other crates already use | Many crates code against it |
| Novel? | Follows a pattern already in the repository, named in the brief | First of a kind |
| Judgment? | Mechanical transformation of a written spec | Trade-offs, protocol failure modes, tuning |
| Cost of a subtle bug? | A test catches it | Silent drift in determinism, authority, replay or filtering |

### 3.2 Hard rules (override the rubric)

1. S-set (`docs/IMPLEMENTATION_PLAN.md` §1.4: `crpg-contracts`, `World` or tick order, schema versions and migrations, the GDExtension boundary, workspace `Cargo.toml`, `deny.toml`, `.github/workflows/`): Claude only, Sonnet 5.5 or above, serialized, human-reviewed.
2. Never-delegated list (`docs/AGENTIC_WORKFLOW_PLAN.md` §12): any agent may draft; you decide and read every line.
3. Contracts before code: an I package starts only from an H-approved C package. The contract is what makes the cheap tiers usable.
4. Privacy: the repository is public, so free models that keep or train on prompts may see repository content. Nothing else: no `.env`, keys, tokens, private paths beyond the repository, or your messages. NVIDIA free endpoints are trial-only; scouting only.
5. No model is trusted for "done": every worker result goes through `verify_task.py` and your review, whatever its tier.

### 3.3 Default route by package kind

| Kind | Default | Escalate to |
|---|---|---|
| A — architecture | `architect` (Opus 5.5, high) | Fable 5.1 only on your request |
| C — contract, first of a kind or S-set | `architect` (Opus 5.5, high) | — |
| C — contract following a pattern | `implementer` (Sonnet 5.5) from an Opus outline | `architect` |
| I — outside the S-set | The strongest suitable OpenCode O1 model | O1 of another family, then Claude `implementer` (Sonnet 5.5), then split or ask |
| I — S-set | Claude `implementer` (Sonnet 5.5, high) | Split or ask |
| Tests from a contract | An OpenCode O1 test writer from another family than the implementer | Claude `implementer` |
| Review, first pass | An OpenCode O1 reviewer | — |
| Review, core, S-set or contract | Claude `reviewer` (Sonnet 5.5) | You |
| G — content and data | OpenCode O2 with the `crpgc validate --json` loop | O1 |
| Bookkeeping, commit and PR text | OpenCode O2 `crpg-grunt` | Claude `bookkeeper` (Haiku 5.5) |
| Scouting | `Explore` or OpenCode `crpg-scout` | — |

Preference: stretch tokens. Among the OpenCode models strong enough for the job, use the intelligent free models first, then cheap Go, then expensive Go for reviews. Claude is at your discretion for A and C packages, the S-set, judgment review and escalations. Split mixed work so a free worker gathers facts and Claude does only design.

### 3.4 Escalation ladder

1. A result that fails `verify_task.py` or review goes back once to the same worker with the failing output and your notes.
2. A second failure moves it up a rung: O3 to O2, O2 to O1, O1 to an O1 model of another family, then to Claude Sonnet 5.5, the top implementer rung on Pro (D28b).
3. If Sonnet 5.5 fails twice, split or rewrite the package, or ask.
4. A worker that reports the brief wrong or ambiguous has not failed: the question goes to the contract, not to a stronger model.
5. Infrastructure failures (model unavailable, quota exhausted, timeout before the first edit) are retried on the next model in the same tier and never count as attempts. A failure confined to a test with an open flake record (T098, QUIC case 13) counts the same: rerun, do not charge the worker.

### 3.5 Current routing table (`MODELS.md` §4)

**Free first (the user, 2026-11-16: "I want to use free quota up before real usage").** Every row that has a free Zen model starts there. Move a package to its paid Go ID only after a free-tier refusal (rate limit or quota), then stay on Go IDs until the next day (§1 item 10). A free-tier refusal is infrastructure, never an attempt. Free Zen caps: at most three free runs at once, at most one per model; when the free lane is full, the next package waits or takes paid Go, the manager's call.

**Pro is an escalation, not a default (the user, 2026-12-03).** Go Plus's monthly quota is a dollar amount. In November 2026 a DeepSeek V4 Pro run cost about $0.50, a V4.1 Flash run about $0.08 and a Muse Spark run about $0.03; Pro took about $38 of the month's pipeline spend and the quota ran out on 2026-12-03, 12 days before reset. So paid implementation starts on Flash, and two-keys tests start on Muse Spark (another lab from DeepSeek); Pro takes a package only when its contract names Pro or after a failed run.

**No Claude model through Go; benchmarks are small and asked for (the user, 2026-12-03).** Claude models, Haiku included, run only as Claude Code agents, never as `opencode-go/claude-*`, because Go quota is for the other labs. A benchmark or measurement batch (`tools/agents/authorbench`, a bake-off) runs only the models in `tools/agents/authorbench/models.txt` (DeepSeek V4.1 Flash and Muse Spark) unless the user approves more, and the manager asks the user, with a dollar estimate, before starting one: the November authorbench baseline (five models including GLM-5.3, DeepSeek V4 Pro and Go Haiku) took about $51 of Go quota, half the month, in three days.

**Go Muse Spark out of routing (the user, 2026-12-27).** It last finished a run on 2026-12-02 and refused all 12 starts since 2026-12-17 with `model`. Its rows moved to the next model; it returns once a scout run on it succeeds.

| Work | Free first (Zen) | Paid Go, first | Paid Go, second (another lab) | Then |
|---|---|---|---|---|
| I outside the S-set, routine | `opencode/deepseek-v4.1-flash-free` | `opencode-go/deepseek-v4.1-flash` | `opencode-go/mimo-v2.6-pro` | Claude `implementer` |
| I outside the S-set, harder or after one failure | `opencode/deepseek-v4.1-flash-free` (not after a failed DeepSeek run: then paid Go, another lab) | `opencode-go/deepseek-v4.1-flash`; `opencode-go/deepseek-v4-pro` only when the contract names it or after a failed Flash run | `opencode-go/mimo-v2.6-pro` | Claude `implementer` |
| Tests from a contract ("two keys") | A lab other than the implementer's: `opencode/deepseek-v4.1-flash-free` | `opencode-go/mimo-v2.6-pro` (when the implementer is not MiMo) | `opencode-go/deepseek-v4.1-flash`; `opencode-go/deepseek-v4-pro` only after a failed tests run | Claude `implementer` |
| First-pass review | Up to three `opencode-go/beam-free` reviews, collated (§1 item 13; not evidence, D38), plus `opencode/deepseek-v4.1-flash-free` | `opencode-go/deepseek-v4.1-flash` | `opencode-go/deepseek-v4-pro` or `opencode-go/mimo-v2.6-pro` | — |
| Scouting | `opencode/deepseek-v4.1-flash-free` | `opencode-go/deepseek-v4.1-flash` | `opencode-go/mimo-v2.6-pro` | Built-in `Explore` |
| Bookkeeping, commit and PR text | — (start on paid Go) | `opencode-go/gpt-6-luna` | — | Claude `bookkeeper` |
| G: content through `crpgc validate --json` | `opencode/glm-5.3-flash-free` or `opencode/deepseek-v4.1-flash-free` | `opencode-go/deepseek-v4.1-flash` | `opencode-go/glm-5.3-flash` | — |
| S-set, A, C, core review | Claude only (plan §§4.2–4.3) | — | — | — |

Beam (`opencode-go/beam-free`) is limited to doc-only work, fact sheets and first-pass review (D37b). Beam takes new-file work only (fact sheets, first blind drafts); never edits, moves or condensations of existing text, and its reports and reviews are never evidence (D38). While Go is over quota, implementation and tests go to free Zen models first, then the Claude `implementer` (D37c).

Tier membership:

- O1: DeepSeek V4.1 Flash (Go), Kimi K3, MiMo-V2.6-Pro, Gemini 4 Argon Contributor, DeepSeek V4 Pro, Muse Spark 1.3 Contributor (Go, and the free variant).
- O2: GPT-6 Luna, GLM-5.3-Flash, Qwen3.8 Flash, Kimi K2.7 Code, GLM-5.3 (review only until it passes an implementation retry), Beam Free (Cat Jam renamed; `MODELS.md` §1 item 13) (Beam: doc-only, fact sheets and first-pass review only, D37b).
- O3: DeepSeek V4.1 Flash Free, GLM-5.3-Flash Free, Big Pickle, Space Bunny Free, Qwen3.8 Max, Hy4 preview. O3 is fallback, not first choice.
- Not routed: Nemotron 3.5 Lightning, Nemotron 3 Ultra, Nemotron 3.5 Super VL and MiMo-V2.6-Flash Free (scouting at most), MiniMax M3, Step 5 Preview for implementation, GPT-5.6 Terra for scouting or review, LongCat 2.5 Preview Free (`MODELS.md` §1 item 14).
- Free Zen tier is one account-wide rate limit: at most three free runs at once, at most one per model. Beam (formerly Cat Jam) always uses its `opencode-go/beam-free` ID, never the free Zen ID, and stays uncapped after the Go 5-hour cap; LongCat is out of routing (`MODELS.md` §1 item 14). After a free-tier hit, route to Go IDs until the next day. Data handling: Gemini 4 Argon Contributor, Muse Spark contributor models, Big Pickle and MiMo-V2.6-Flash Free may train on prompts; acceptable under §3.2 rule 4.

Demote / promote (`MODELS.md` §4.1), in three lines:

- Record every run with `oc.py record`; rank per role by first-attempt pass rate with `oc.py stats` before each wave and at each gate.
- Demote a model from a role when it fails 2 of its last 4 runs there (verify failure, review reject, or model-caused `no-edit`/`timeout`; `quota`/`402`/`locked` do not count); a first choice drops to second, a second drops to its tier list, twice demoted leaves the role.
- Promote to first choice once it has at least 5 runs in the role and the best first-attempt pass rate (ties to cheaper, then faster); head-to-head runs on the same brief build the evidence.

Session 28 (2026-11-01): MiMo-V2.6-Pro demoted from implement (hang 3/3); DeepSeek V4.1 Flash first-attempt passes on T025a2, T145 and T146.

## 4. Dispatch

Commands (from `tools/agents/README.md`):

```text
python tools/agents/oc.py run  --task ID --role ROLE --model MODEL [--slot K] [--timeout SEC] [--variant V] [--brief PATH] [--notes PATH] [--slug SLUG] [--base REF] [--fresh] [--dry-run] [--json] [--full]
python tools/agents/oc.py wave SPEC [SPEC ...] [--timeout SEC] [--base REF] [--json]
python tools/agents/oc.py ask  --role scout --model MODEL [--timeout SEC] [--json] QUESTION
python tools/agents/oc.py record --task ID --role ROLE --model MODEL --outcome OUTCOME [--attempt N] [--note TEXT]
python tools/agents/oc.py stats [--role ROLE] [--since YYYY-MM-DD] [--json]
python tools/agents/brief.py <ID>
python tools/agents/recall.py <words>
python tools/agents/verify_task.py <ID> --slot <path>
```

- `SPEC` is `ID:ROLE:MODEL`; `ROLE` is `implement`, `tests`, `review`, `scout` or `grunt` (worker runs as `crpg-<role>`).
- `OUTCOME` is `review-ready`, `review-fix`, `review-reject`, `merged` or `reverted`.
- Every script prints a verdict first, at most 40 lines (`--full` lifts the cap, `--json` prints one object), and exits 0 (verified), 1 (a check failed) or 2 (usage or infrastructure error).
- Exit-2 causes include `quota`, `402`, `locked` (never count against the model) and `no-edit`, `timeout`, `hang` (count against the model).
- When the manager works from a nested worktree, set `CRPG_REPO` to that worktree and `CRPG_SLOTS=C:/CRPG/dev/crpg-slots`.
- A retry on the same task passes the same `--slug` (branch is `task/<ID>-<slug>`) and the same `--base`.
- Slots 1 and 2 build Rust; slots 3–6 are doc-only (no cargo). The `grunt` role skips the gates but has no shell, so it cannot commit: give doc work that must commit or run a lint to the `implement` role with a doc-only owns list.
- Parallel by default: when a slot frees, dispatch the next ready package first.
- **One Rust build at a time** (L14). Slots 1 and 2 never build at once, and the manager runs no cargo while a Rust slot builds: two builds plus a worker exhaust this machine's 24 GB, and Claude Code then kills the background `oc.py` shells. Doc slots 3–6 (no cargo) still run in parallel. After a kill, read the slot first: committed work survives; revert any unrestored mutation in production code; commit uncommitted work as a WIP commit (`oc.py` refuses a dirty slot as `slot-occupied`); resume as the next attempt with the same `--slug` and `--base`, never `--fresh`. A kill is infrastructure, never an attempt.
- OpenCode's `execute` tool stays denied (`opencode.json`, every agent file; `tools/tests/test_opencode_config.py`). It ran code past every permission rule, and a slot branch older than the fix still allows it (`MODELS.md` §1 item 15).
- Free reviews in numbers: run several independent reviews of a package on Beam, the uncapped Go model (at most three runs at once; LongCat is out of routing, `MODELS.md` §1 item 14) with `oc.py ask --role review`, and collate them into one finding before any paid review (`MODELS.md` §1 item 13).
- Claude subagents per plan §5.2 (`architect` Opus 5.5 high; `implementer` Sonnet 5.5 high `maxTurns` 80; `reviewer` Sonnet 5.5 high read-only; `bookkeeper` Haiku 5.5 low `maxTurns` 30; all `disallowedTools: Agent`); never `isolation: worktree` for Rust work — use a warm slot.
- `wave` refuses a wave in which two packages own the same crate, and refuses over-cap free-tier runs per §3.5.

## 5. Verification and review

`verify_task.py <ID> --slot <path>`: verdict first, at most 40 lines, exits 0/1/2.

| Check | Fails when |
|---|---|
| Scope | A changed file is outside the brief's owns list |
| Gates | `tools/preflight.sh --crate <crate>` (or `.ps1`) fails |
| Protected files | `Cargo.lock`, `deny.toml`, workspace `Cargo.toml`, `rust-toolchain.toml`, `crates/crpg-contracts/**`, `.github/workflows/**` changed without permission |
| Goldens | A golden or `.replay` file changed and the brief does not allow it |
| Test weakening | An existing test lost an `assert`, a `#[test]` or a case, or gained `#[ignore]` |
| `unsafe` | Any new `unsafe` outside `crpg-godot` |
| Floats and maps | `determinism.py` and `deps.py` fail |
| Doc signatures | A changed `.md` has no new agent-log entry dated today |
| Floating `todo!()` | `todo!()` or `unimplemented!()` left in owned non-test code |

What you judge (scripts cannot):

- Each test would fail if the code were wrong.
- The code does what the contract says, not only what the existing tests check.
- Readings the worker had to make are listed, and none silently changes the contract.
- Deviations, issues and lessons are handled: accepted, logged or turned into a follow-up.

Review request (to Claude `reviewer` or OpenCode `crpg-review`):

```text
Review branch task/T024-<slug> in <slot> against tasks/T024.md §"Exact contract".
tools/agents/verify_task.py has already passed: scope, gates, lints, goldens and
test weakening are checked, so do not repeat them. Report only defects where
the code or its tests violate the contract or would let a contract violation
through: a wrong result, a missing case, a test that passes for the wrong
reason. No style, no suggestions, no speculative extras. Do not edit anything.
Reply with a verdict line, then a JSON array:
VERDICT: ready-for-pr | fix | reject
[{"file": "...", "line": N, "contract": "§... item", "severity": "high|medium|low", "summary": "one sentence"}]
```

## 6. Handover and limits; cost rules

- Handover is the three-line block at the top of `docs/PROJECT_STATE.md` (in flight, next, blocked). A `SessionStart` hook re-injects it after compaction.
- Hand over at the first of: end of a wave; 150k tokens (finish the package in hand, start no new one); 200k tokens (hand over now). The context meter reads the transcript `usage` field and injects the notice; a notice is a rule, not a suggestion.
- Cutting usage: keep 150k/200k; never compact earlier. Mid-wave at 150k you may `/compact` with focus on the handover and runs in flight (trial, two sessions, compared by `/usage`); wave ends still hand over. Start-up read is one short manager brief (A0-10). Fewer turns: dispatch, wait for the summary, act on the exit code; no hand-fixing, no exploratory reads. Bookkeeping goes to OpenCode `crpg-grunt`, not the Claude `bookkeeper`. Start a Claude subagent only when the work is Claude-only and cannot wait.
- Design in parallel: a fact pack and two blind drafts by OpenCode models of different labs on doc slots, then one `architect` pass that adjudicates, then the user. Claude still writes every final A, C and S-set text (§3.2). Drafts run on the cheap O1 models; Kimi K3 and Gemini 4 Argon take only short reviews, one at a time (they were most of the spend that hit the Go 5-hour cap on 2026-10-16).
- How to hand over: prefer a quiet point with no worker running; name every run still going with slot, branch and log path (collect via `oc.py stats` and logs); update the handover, commit, and stop.
- Say it plainly (the user, 2026-11-19). Once the handover is committed, end that message with this block, on its own lines, so the user can see at a glance that clearing is safe:

  ```text
  ✅ READY FOR A NEW SESSION — handover committed (<short hash> on <branch>).
  You can /clear now and type "start working".
  Still running: <slot · package · branch>, or "nothing".
  ```

  Until the handover is committed, never write "ready"; if the user asks to clear before then, say "⛔ NOT READY: <what is left>" and finish that first. Repeat the ready block after every later handover update in the same session.
- No manager hierarchy: sessions relay; managers do not nest. The layer between manager and workers is scripts.
- Lessons: `docs/agents/LESSONS.md` one line per lesson with ID, evidence, promotion. Recall: `tools/agents/recall.py <words>`; the brief quotes what it finds. Repeat incidents: count at the gate; target zero.
- Each milestone gate report holds: what merged with route/model/attempts; exit criteria met or not with evidence; Claude usage and OpenCode usage; planned vs actual routing; repeat incidents and lessons; model/effort/tool versions; next wave plan; questions.
- Manager model and effort: Opus 5.5 always; `medium` for routine waves, `high` for planning and first-of-a-kind briefing, `xhigh` for gates and large re-plans. Set at session start (`/model`) and keep it.
- On Pro the manager is the largest Claude cost: fresh session per wave; even small edits go to the bookkeeper or an OpenCode worker; never run two Claude workers at once when an OpenCode worker could take one.
- Effort per agent: `architect` high, `implementer` high, `reviewer` high, `bookkeeper` low. Turn caps: `maxTurns` on Claude workers; `--timeout` and steps on OpenCode workers.
- Two attempts per rung, then escalate. Never a third blind retry. Output trimmed at the source: verdict plus at most 40 lines. Emergency brake: `CLAUDE_CODE_SUBAGENT_MODEL=claude-sonnet-5-5` with `CLAUDE_CODE_SUBAGENT_MODEL_FORCE=1`.
- Measure: `oc.py` logs tokens/cost per run; `/usage` at each gate; `opencode stats --days 7` weekly; `BACKLOG.md` throughput gains Claude/OpenCode per merged package.

## 7. Pointers (open the source when needed)

- Brief skeleton and fields: `docs/agents/TEMPLATES.md` §1.
- Worker report format: `docs/agents/TEMPLATES.md` §2.
- Claude subagent definitions: `docs/agents/TEMPLATES.md` §4.
- OpenCode agents and permissions: `docs/agents/TEMPLATES.md` §5.
- Hooks wiring: `docs/agents/TEMPLATES.md` §6.
- Read map and inputs: `docs/AGENT_TEAM_PLAN.md` §§1–12 header and §1.1.
- Levers and measurements: `docs/AGENT_TEAM_PLAN.md` §2.
- Team table (other roles): `docs/AGENT_TEAM_PLAN.md` §3.
- OpenCode worker fixes, summary format, manual fallback: `docs/AGENT_TEAM_PLAN.md` §5.1.
- Slots, disk and parallelism: `docs/AGENT_TEAM_PLAN.md` §5.3.
- Dynamic workflows: `docs/AGENT_TEAM_PLAN.md` §5.4.
- Reviewer calibration: `docs/AGENT_TEAM_PLAN.md` §7.3.
- Risks: `docs/AGENT_TEAM_PLAN.md` §10.
- Setup wave A0 rows: `docs/AGENT_TEAM_PLAN.md` §11.
- Kickoff prompt text: `docs/AGENT_TEAM_PLAN.md` §12.
- Decisions D28: `docs/AGENT_TEAM_PLAN.md` §13.
- Running OpenCode from a script (10 fixes): `docs/agents/MODELS.md` §1.
- Claude models, prices, effort: `docs/agents/MODELS.md` §2.
- OpenCode tiers, limits, bake-off scores: `docs/agents/MODELS.md` §3.
- Bake-off method and fixtures: `docs/agents/MODELS.md` §5.
- Recalibration: `docs/agents/MODELS.md` §6.
- Script options, env, caps, renamed/removed IDs: `tools/agents/README.md`.

## Agent log

- 2026-10-16 (UTC) · opencode-go/muse-spark-1.3-contributor + A0-10 · Condensed the manager-acted rules from the plan, routing table, dispatch README and review template into this start-up brief so a fresh manager reads one file instead of §§1–9 plus MODELS.md and TEMPLATES.md.
- 2026-10-16 (UTC) · claude-code/opus-5.5 + A0-10 manager check · Fixed the garbled merge rule, widened the doc-only slots to 3–6 with the `grunt` no-shell trap, and added the parallel-by-default and design-in-parallel rules from plan §8 that the draft had dropped.
- 2026-10-16 (UTC) · claude-code/opus-5.5 + user: Beam is Cat Jam renamed · Updated the tier and Go-route lines so Beam takes Cat Jam's place, as the user directed.
- 2026-10-16 (UTC) · claude-code/opus-5.5 + user: many free reviews · Added the rule to run several collated reviews on the uncapped Go models before any paid review, as the user directed.
- 2026-10-16 (UTC) · claude-code/opus-5.5 + user: stop using LongCat · Moved free multi-reviews to Beam alone, as the user directed.
- 2026-10-16 (UTC) · claude-code/opus-5.5 + execute-tool escape · Added the standing `execute` deny and the stale-slot caveat.
- 2026-10-23 (UTC) · opencode-go/muse-spark-1.3-contributor (grunt) + S14 bookkeeping · Replaced the never-merge rule with merging under plan §7.4 (D27a superseded 2026-10-23), so the role section matches the adopted merge policy.
- 2026-10-23 (UTC) · opencode-go/muse-spark-1.3-contributor + A0-11 · Re-synced §3.5's routing table rows with `MODELS.md` §4 (routine second, harder pair, tests row, first-pass review row); tier, not-routed, free-tier, data-handling and demote/promote lines already said the same thing, so they stay condensed.
- 2026-10-23 (UTC) · opencode-go/deepseek-v4.1-flash + A0-11b · Moved LongCat from §3.5's O3 tier to Not routed and reduced the Go-only line to Beam alone, so the manager's summary matches the corrected `MODELS.md` §4 and §1 item 14.
- 2026-10-24 (UTC) · opencode-go/muse-spark-1.3-contributor + S18-bookkeeping · Re-synced §3.5's tests row with `MODELS.md` §4 (MiMo-V2.6-Pro demoted under §4.1 after 0/2 first-attempt; DeepSeek V4 Pro or DeepSeek V4.1 Flash first), so the manager routes tests away from the demoted model.
- 2026-10-25 (UTC) · opencode-go/beam-free + D37-record · Recorded D37b/D37c in §3.5: Beam is doc-only, fact sheets and first-pass review only, and while Go is over quota implementation and tests go to free Zen models first then the Claude implementer, never Beam.
- 2026-10-25 (UTC) · claude-code/opus-5.5 (manager) + D38 · Recorded in §3.5 the user's D38 narrowing of Beam to new-file work, with its reports never counted as evidence.
- 2026-11-01 (UTC) · opencode-go/muse-spark-1.3-contributor + S28-bookkeeping · Recorded in §3.5 the session 28 routing note: MiMo-V2.6-Pro demoted from implement (hang 3/3), and DeepSeek V4.1 Flash first-attempt passes on T025a2, T145 and T146.
- 2026-11-16 (UTC) · claude-code/opus-5.5 (manager) + user: free quota first · Put the free Zen models in the routing table's first column, ahead of paid Go, because the table listed them only for when Go ran out and sessions had been routing every run to paid Go.
- 2026-11-19 (UTC) · claude-code/opus-5.5 (manager) + user: say a new session is ready · Added the fixed READY / NOT READY block every manager prints once its handover is committed, because the user had to ask whether clearing was safe.
- 2026-11-30 (UTC) · claude-code/opus-5.5 (manager) + M4 exit Q4 · Took free Muse Spark out of the free-first column, as the user chose, because it has refused with `model` at every session start since session 105; it returns once a scout run on it succeeds.
- 2026-12-03 (UTC) · claude-code/opus-5.5 + user: cut Go spend · Made DeepSeek V4 Pro an escalation (contract names it, or after a failed run) and put two-keys tests on Muse Spark first, because Pro cost about six times a Flash run and Go's monthly quota ran out 12 days early.
- 2026-12-03 (UTC) · claude-code/opus-5.5 + user: cut benchmarking, no Claude via Go · Took Go Haiku out of routing and limited benchmarks to the two cheap Go models with the user's OK on a dollar estimate first, because the November authorbench baseline used half the month's Go quota.
- 2026-12-23 (UTC) · claude-code/opus-5.5 (manager) + user: memory rule · Added the one-Rust-build-at-a-time rule and the recovery steps after a memory kill, because L14 recurred in S134 with `CARGO_BUILD_JOBS=6` already set and the rule lived only in the handover.
- 2026-12-27 (UTC) · claude-code/opus-5.5 (manager) + user: stop using Muse Spark · Took Go Muse Spark out of the routing table (MiMo-V2.6-Pro takes its implement, tests and scouting places, GPT-6 Luna bookkeeping first), because it refused all 12 starts since 2026-12-17.
- 2026-12-28 (UTC) · claude-code/opus-5.6 (manager) + move to agent-workflow · Marked this brief as replaced by the shared plugin's and `CRPG.md`, to be deleted after one batch.
