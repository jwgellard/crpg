# Decision D106: feature data and simulation contracts start beside the foundations

Date: 2026-12-27 (UTC). A project review found 21 of the 35 foundation rows (F0, S0, S1 and F13a) done, and every F2 and F3 prerequisite except F2 itself done, while north-star steps 1, 4 and 5 had not started. Only ADR-0039 A0 (a) held F2 and F3. The user agreed to both items.

1. **A0 (a) is narrowed.** The F2 (T171a, `crpg-data`) and F3 (T171b, `crpg-sim`) contracts may be written, approved and implemented before the remaining F0 contracts are approved. F4 and F5 still wait as A0 (a) says. Every other rule stands: the Depends-on column (F3 waits for F2), A0 (b), same-crate order, the S-set serialized, and the user's approval of each contract. Accepted risk: some rework if a later server, network or client contract changes an assumption, so each F2 and F3 contract lists what it assumes of the unwritten F0 contracts.
2. **The scorecard returns.** `docs/PROJECT_STATE.md` carries D86's nine-step north-star scorecard at the top of the handover. Each handover updates it and names the steps the session moved.

## Agent log
- 2026-12-27 (UTC) · claude-code/opus-5.6 + D106 · Recorded the user's go-ahead on starting F2 and F3 early and restoring the scorecard, so contracts and handovers have one source.
