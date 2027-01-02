# Decision D121: T204r2 signed off, and an unwatched area freezes

Date: 2027-01-02. The user's answers, both the recommended option.

1. **T204r2 is signed off** (S-set, `ccbeb64c`): host v5 sessions. The user was told that a commit error after admission has no test, and that a player can still send `combat.release` until T204r4. It is merged on the batch; r2 and r3 reach `master` only with T204r4.
2. **In a split party, the area the player is not looking at freezes** until they switch back; a fight there waits on its turn. In co-op an area runs while any player is looking at it. Applied to ADR-0039 A2.4, row F11 and AT9d from the draft in `docs/reviews/F11r-split-party-check.md`.

## Agent log
- 2027-01-02 (UTC) · claude-code/opus-5.6 (manager) + D121 · Recorded the user's two answers, because T204r4 and the F11 design wait on them.
