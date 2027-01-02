# What a manager of this project needs beyond the shared brief

The way of working is the shared `agent-workflow` plugin's `docs/MANAGER.md`
(the `start-working` skill opens it). This
file holds only what is true of this project. Where the two differ, this file wins;
`AGENTS.md` wins over both. The project's settings are in `agent-workflow.toml`.

## Until the move is finished
- One batch runs on the plugin first. Until then `tools/agents/` keeps the old copies
  and `.claude/settings.json` the old hooks, so each hook message appears twice.
  **Use the plugin's scripts**, `python <plugin-root>/scripts/<name>.py`, from the main checkout.
- `docs/agents/MANAGER.md` is the old brief. Do not read it at start-up.
- `tools/agents/bakeoff` and `authorbench` import `oc.py` from `tools/agents`: the
  change that deletes the copies must point them at the plugin or retire them.
- Start Claude workers as `architect`, `implementer`, `reviewer` and `bookkeeper` (this
  project's `.claude/agents/`), not the plugin's agents of the same names: ours name the
  S-set rules, and the reviewer's notes are in `.claude/agent-memory/reviewer/`.

## Gates only the user passes
- The S-set (`docs/IMPLEMENTATION_PLAN.md` §1.4): Claude only (Sonnet 5.5 or above), one at a
  time, and the user reviews it. The never-delegated list is `docs/AGENTIC_WORKFLOW_PLAN.md` §12.
- An I package starts only from a contract the user approved.
- Merging follows `docs/AGENT_TEAM_PLAN.md` §7.4. Questions go to
  `tasks/DECISIONS-<date>.md`, each with a recommendation; answers are the D-numbers.
- The repository is public, so free models may see its content (nothing outside it).

## Building
- One Rust build at a time (L14): the manager runs no cargo while a Rust slot builds.
  `max_builds = 1` holds OpenCode workers to it, not Claude workers or the manager.
- Slot 1 is the warm Rust slot; slots 3 to 6 never build.
- Whole-workspace gate: `python .agents/gate.py . <log dir>`, with 45 GB free (L17).
- Briefs: `brief.py` lists every path the contract names under "Files you own", and leaves
  `{unit}` in the gate commands when a contract names several crates. For one part of a
  contract, cut the list to that part's files, one bare path per line, and write the crate in.
- Give a silent workspace-wide gate a longer `--idle` (L16).

## Every handover
- Update the north-star scorecard line in `docs/PROJECT_STATE.md` and name the steps it moved.
- Every changed `.md` gets its agent-log entry (`AGENTS.md`); the verifier checks it.
- A lesson about this game goes in `docs/agents/LESSONS.md`; one about managing, briefing,
  checking or a model goes to the shared repository (its `docs/MANAGER.md` §9).

## Agent log
- 2026-12-28 (UTC) · claude-code/opus-5.6 (manager) + move to agent-workflow · Collected the facts the shared manager brief does not have, so the old brief and script copies can be deleted after one batch.

- 2026-12-31 (UTC) · Codex/GPT-6 + privacy review · Use the installed plugin path in place of a local checkout.
