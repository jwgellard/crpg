# CRPG Atlas Phase 1d: baseline versus assisted (T223)

Date: 2026-12-26. Budget D103. Model: `opencode-go/deepseek-v4.1-flash`, role `implement`, slot 1, one run at a time.

## Method

Three finished tasks were re-run from their own base commits: T215 (`3929389d`, `crpg-edit`), T199a (`fc4ed418`, `crpg-cli`) and T185 (`b3bfa162`, `crpg-sim`). Each ran twice in two arms:

- **base**: the task's original brief (`.agents/briefs/T223/<ID>-base.md`);
- **atlas**: the same brief plus one "Read first" line telling the worker to ask the Atlas before grepping, with the command and a graph of that base commit (`.agents/briefs/T223/<ID>-atlas.md`, graphs `crpg-slots/t223/graph-<ID>.json`, all three FRESH).

Outcomes come from `oc.py`'s verify (the same 11 checks as every run). Tool use was counted by a script over each run's event log (`.agents/runs/<ID>/1-t223-*.jsonl`): tool events by kind, and tool inputs that name `atlas`.

## Results

| Task | Arm | Run | Verify | Steps | Input (k) | Cached (M) | Output (k) | Minutes | Atlas calls |
|---|---|---|---|---|---|---|---|---|---|
| T215 | base | 1 | PASS | 30 | 151 | 3.3 | 30 | 8.0 | — |
| T215 | base | 2 | PASS | 30 | 141 | 3.4 | 28 | 7.3 | — |
| T215 | atlas | 1 | PASS | 35 | 168 | 4.6 | 38 | 7.2 | 0 |
| T215 | atlas | 2 | PASS | 31 | 125 | 3.3 | 37 | 6.6 | 0 |
| T199a | base | 1 | PASS | 60 | 207 | 10.2 | 52 | 9.6 | — |
| T199a | base | 2 | PASS | 84 | 184 | 13.2 | 46 | 10.3 | — |
| T199a | atlas | 1 | PASS | 43 | 236 | 8.1 | 50 | 9.1 | 0 |
| T199a | atlas | 2 | PASS | 66 | 163 | 9.9 | 53 | 9.4 | 0 |
| T185 | base | 1 | FAIL docsig* | 67 | 211 | 9.6 | 43 | 16.0 | — |
| T185 | base | 2 | FAIL docsig* | 33 | 161 | 4.1 | 47 | 10.2 | — |
| T185 | atlas | 1 | FAIL docsig* | 29 | 154 | 3.9 | 44 | 14.0 | 0 |
| T185 | atlas | 2 | FAIL docsig* | 37 | 164 | 5.2 | 47 | 13.1 | 0 |

\* Every T185 run failed only `docsig`, and for a reason outside the worker: the copied historic brief says to date agent-log lines 2026-12-25, and verify requires the run's own UTC day. Scope, gates, lints, goldens and weakening passed in all four. Counted as a pass for the comparison.

Totals, atlas versus base: steps 241 vs 304 (−21%); cached input 35.0M vs 43.8M (−20%); uncached input 1,010k vs 1,055k (−4%); output 269k vs 246k (+9%); minutes 59.4 vs 61.4 (−3%); outcomes 6/6 vs 6/6. Go cost: `oc.py` reports $0.00 for Go runs; at November's ~$0.08 per Flash run the batch is about $1.

## Finding

**No assisted run used the Atlas.** Across the six assisted runs there are 473 tool events (read, grep, shell, edit, write) and none names `atlas.py` or a graph file. The workers read the "Read first" line and went straight to `read` and `grep`, as the baseline did.

So the differences above are between two briefs that differ by one unused line, and they are within run-to-run noise: the same brief varied by 2× in steps (T185 base: 67 and 33). **The measurement says nothing yet about whether the Atlas helps an agent.** What it does show is that a single advisory line in "Read first" does not make DeepSeek V4.1 Flash use a tool it has not been shown working.

## Next step (proposed, not decided)

To measure the Atlas itself, the assisted arm has to get its answers. Two ways:

1. **Pre-answered brief** (recommended): `brief.py` runs `atlas.py where|deps|tests` for the names the contract's Interface and Owns sections list and pastes the answers (at most ~40 lines) into the brief. No worker behaviour has to change; the cost is one script change and a second batch of 12 runs (about $1 of Go).
2. **Required first command**: the brief makes `atlas.py where <name>` the worker's first step. Cheaper to write, but it measures compliance as much as usefulness.

Either rerun should fix the T185 brief's date line first.

## Rerun with pre-answered briefs (T229, 2026-12-28)

The brief itself carried the Atlas facts (where each owned file's symbols are used, and its
tests), so no worker had to call the Atlas. The same three tasks, two repeats per arm, Go DeepSeek
V4.1 Flash, OpenCode 2.6.7. **All 12 runs passed the verifier at the first attempt**, so the
comparison is of effort, not of success.

| Task | Base: steps | Base: seconds | Atlas: steps | Atlas: seconds |
|---|---|---|---|---|
| T215 | 78, 41 | 572, 495 | 36, 58 | 466, 436 |
| T199a | 56, 61 | 542, 773 | 57, 50 | 580, 656 |
| T185 | 44, 69 | 597, 873 | 45, 63 | 606, 781 |
| **Total** | **349** | **3852** | **309 (-11%)** | **3525 (-8%)** |

Other totals, base to Atlas: search calls 57 to 41 (-28%), file reads 141 to 143, uncached input
1,310k to 1,132k tokens (-14%), output 281k to 264k (-6%). First edit after 118 s and 111 s on average.

**What this supports.** The pasted facts replace some searching and cost nothing visible. Each task's
total is a little lower with them, but two repeats of one arm differ by up to 37 steps, while the
arms differ by about 7 steps per run, so the size of the saving is not
established. Nothing here shows better results, because both arms always passed.

**Limits.** Repeat 2 ran with `CARGO_BUILD_JOBS=4` in both arms and repeat 1 without a cap: compare
arms within a repeat, not seconds across repeats. Two runs were discarded and redone before any
result was read: the first pair ran partly on OpenCode 2.2.5, and `T185 atlas 2` was killed when the
machine ran low on memory. OpenCode reported cost 0 for every run, so there is no dollar figure.

**Decision (manager).** The facts section stays in every brief. No further measurement is planned:
showing a saving of this size would need many more runs than it could pay back.

## Agent log
- 2026-12-26 (UTC) · claude-code/opus-5.5 (manager) + T223 · Recorded the 12-run baseline-versus-assisted comparison and its main finding (no assisted run called the Atlas), so the next measurement changes how the Atlas reaches the worker rather than repeating this one.
- 2026-12-28 (UTC) · claude-code/opus-5.6 (manager) + T229 · Added the rerun with pre-answered briefs, its limits and the decision to keep the facts section, so the question T223 left open is closed.
- 2026-12-31 (UTC) · Codex/GPT-6 + privacy review · Removed the account allowance while preserving the experimental design and results.
