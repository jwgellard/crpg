# Decision D119: T204r3 and T204r1 may merge into the session batch

Date: 2027-01-02. The user approved both after review ("Yes"), each once its CI run is green.

T204r3 (`1f934d44`) adds the server-only `combat.release`, which closes an ended fight. T204r1 (`c0b284aa`) adds the client's v5 pool and replica. The approval is for the session batch. T204r2 and T204r3 reach `master` only with T204r4, which refuses `combat.release` from a player.

## Agent log
- 2027-01-02 (UTC) · claude-code/opus-5.6 (manager) + D119 · Recorded the user's S-set sign-off and its limit, so the later parts can build on both.
