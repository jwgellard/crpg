# Decision D102: the T214 and T191b contracts

Date: 2026-12-26. The user approved both contracts, after a second model's review with every true finding fixed, choosing the recommended option of each question.

- **T214, naming (A).** `create actions slug <name>` writes `actions/<name>.json`; the slug is also the namespace. The plan format does not change.
- **T214, custom triggers (A).** `on` pages accept triggers the campaign declares now; the game refuses to start such a campaign until F14/F15, with an error that names the page. Part T214b (`crpg-cli`) stays.
- **T191b, authored operation calls (a).** T191b is built as written: Rust page handlers build the whole `Operation`, and `PAGES_CALL_OPERATIONS` becomes `true` as ADR-0039 row F0i-2 says. A later row, after F0f, designs how an authored page names an operation and its actor; until then an authored call gets `unknown_action`.

T214a (`crpg-edit`) is built after T216, then T214b (`crpg-cli`). T191b is built after T191a merges.

## Agent log
- 2026-12-26 (UTC) · claude-code/opus-5.5 (manager) + D102 · Recorded the user's approval of session 152, so T214 and T191b can be built.
