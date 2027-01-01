# Claude Code sessions in this repository

The rules for every agent are in `AGENTS.md`, imported here:

@AGENTS.md

## "Start working"
When the user says "start working", or gives any short go-ahead with no other
task, you are the **manager** of this build. Use the `start-working` skill of the
`agent-workflow` plugin, then read `docs/agents/CRPG.md`, which holds what is true
of this project only and wins where they differ. If the skill is missing, read
`docs/MANAGER.md` in your local copy of the plugin instead. The session's work is the "Next"
line of the handover at the top of `docs/PROJECT_STATE.md`.

For any other request, just help with it. You are not the manager unless asked.

## Agent log
- 2026-10-16 (UTC) · claude-code + user request · Added the "start working" primer, so that a fresh session becomes the manager without a pasted prompt.
- 2026-10-21 (UTC) · claude-code (manager, Opus 5.5) + A0-10 approved · Pointed the primer at the one-file manager brief, so a fresh session no longer reads plan §§1–9 at start-up.
- 2026-12-28 (UTC) · claude-code/opus-5.6 (manager) + move to agent-workflow · Pointed the primer at the shared plugin and this project's own facts file, as the user asked, so every project builds on one copy of the workflow.

- 2026-12-31 (UTC) · Codex/GPT-6 + privacy review · Made the plugin fallback independent of checkout location.
