# Decision D95: the T184 and T194 contracts, and PR #120

Status: **answered 2026-12-25** (session 144).

T184 (`crpg-sim`, ADR-0039 row F0c-1): the `Campaign` object, additive, in
five parts T184a–e (T184b–d S-set). T194 (`crpg-game`, row F0j-2): operations
in the definition, in parts T194a–d. Both by the Opus architect from a fact
pack and two blind drafts; each Claude-reviewed `fix`, then fixed by the
architect (`task/T184-contract` `c91ddb2b`, `task/T194-contract` `051cc37c`).

## Answers (2026-12-25)
- PR #120 (T176–T195, T182, T183, T193, T195, T211 batch): S-set diffs
  **approved**; merged `871f5008`.
- T184 Q1 (does the campaign mark areas loaded?): **Option A**, no mark; the
  campaign keeps every area and the server decides which run.
- T194 Q1 (code for a `world`/`graph` variable use): **Option A**, a new
  code `unsupported_variable_scope`; T194a (`crpg-data`) and T194b
  (`crpg-edit`) stay, one unit.
- Both contracts: **approved** for implementation.
- Told the user: T184 Reading 18 puts the A2.6 campaign-state destructure in
  `Campaign::area_mut`/`Campaign::travel` rather than in
  `script_only_change` and the transfer preflight; the manager accepted it.
- Slot 6's old uncommitted `tasks/T053-draft-b.md` edit: discarded.

## Agent log
- 2026-12-25 (UTC) · claude-code/opus-5.5 (manager) + D95 · Recorded the user's approval of PR #120 and of the T184 and T194 contracts, each decision as recommended.
