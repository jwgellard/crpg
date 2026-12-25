# Decision D96: PR #121, the T185 contract and two ADR-0039 row changes

Decided by the user on 2026-12-25 (session 147).

1. **PR #121 approved and merged** (`19d65704`), with the S-set review of T184b, T184c and T184d.
2. **T185 contract approved** (`tasks/T185.md`, ADR-0039 F0c-2a). The user first asked for the best long-term decision. The manager's answer: approve it and finish all five steps of the quest move, because the calls added now survive the storage move, and stopping halfway would leave two ways to read quests. The user then said yes.
3. **Row F0i split** into F0i-1 (`crpg-sim`, S; T191a) and F0i-2 (`crpg-script`; T191b).
4. **Row F11 depends on F0c-2d** (T202): full travel between areas waits for the last quest-move step.

## Agent log

- 2026-12-25 (UTC) · claude-code/opus-5.6 (manager) + D96 · Recorded the user's approvals of session 147, so later contracts can cite them.
