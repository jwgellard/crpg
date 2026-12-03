# Decision D84: a private test for T168a's "script-only change" check

Status: **draft** (not yet asked). Not blocking: T168a can merge without it.

## Q1 — may one test live inside `crpg-sim`'s own source?

**What it is.** T168a lets an event page (a script) change the saved game in
one undoable step, but only when the script changed "script state" (quest
progress, continuations). A check called `script_only_change` compares twelve
parts of the world before and after the script runs, and refuses the change if
any of them differs.

**The gap.** Tests in `crates/crpg-sim/tests/` can only use the crate's public
calls. Five of the twelve parts (`combatants`, `combat`, `interners`,
`creatures`, `movers`) cannot be changed *on their own* through public calls:
they only change together with other parts that are already checked. So if a
later edit accidentally dropped one of those five from the comparison, no test
would notice.

**Options.**
- **(a) Recommended:** allow one `#[cfg(test)]` unit test inside
  `crates/crpg-sim/src/world.rs` that changes each of the twelve parts alone and
  checks the comparison refuses it. A small follow-up task (T168a2) in the same
  crate; no public API change, no new dependency.
- (b) Leave it: the reviewer checks the twelve-field list by reading, as the
  contract says now. Cheaper, but a dropped field is caught only by review.

**What changes.** (a) adds one in-crate test module and a task row; (b) changes
nothing.

## Agent log
- 2026-12-03 (UTC) · claude-code/opus-5.5 (manager) + session 124 · Drafted the T168a follow-up question from the session-123 handover so it reaches the next decision batch.
