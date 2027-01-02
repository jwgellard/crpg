# D113 — the T171a3 file format, T200 and its two choices approved

Date: 2027-01-02. Decided by the user; the questions are in `tasks/DECISIONS-2026-12-30.md`.

1. **T171a3 file format:** approved as built (S-set schema review). PR #133's content may merge.
2. **T200 D1, event pages:** (A) one saved step per run of pages, plus **T191c**: something created and
   removed in the same step is let through, and every other check stays.
3. **T200 D2, loaded saves:** (A) every loaded save must be joined to its campaign before it plays
   (parts T200e and T200f).
4. **`tasks/T200.md` is approved** with these answers.

## Agent log
- 2027-01-02 (UTC) · claude-code/opus-5.6 (manager) + user answers · Recorded the four approvals, so T191c and T200 can be built.
