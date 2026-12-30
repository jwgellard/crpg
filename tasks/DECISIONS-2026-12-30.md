# Decisions for the user, 2026-12-30

Answers become D-numbers. The recommendation is always (A).

## 1. The T171a3 file format (PR #133)
Two content formats gain optional fields; existing campaigns load as before.
- Ability files: `target_bonus_stats` (the target's own stats can change the roll), `reaction`
  (the ability can answer something, such as being attacked), and `route` on each damage entry
  (which pool the damage hits, for example a shield before health).
- Ruleset files: `damage_routes`, the list of routes the ruleset offers.
- (A) Approve: PR #133 merges (CI is green, the review found no code defect).
- (B) Change something first: cheapest now, before any content uses the fields.

## 2. T200: is a run of event pages saved as one step?
One event in the game (a death, say) can start several event pages, one after another. The engine
saves them together as one step. A page that fails changes nothing on its own. But the final check
refuses a run in which one page creates something and a later page removes it, and then every page
of that run is undone. No campaign can do this today; it becomes possible once pages can call
operations (T191b). ADR-0039 asked for one step per page.
- (A) One step per run, plus a small `crpg-sim` task, T191c (S-set, about 15 minutes), that lets
  something created and removed in the same step through and keeps every other check.
- (A') One step per run without T191c: such a run is refused whole, and the author docs say so.
- (B) One step per page, as the ADR says: a `crpg-script` task must first add a hook between
  pages, so parts c and d of T200 wait, and every page then writes its own history record.

## 3. T200: must a loaded save be joined to its campaign before it plays?
Old-format saves can still run without their campaign's rules attached. You were told in T196 that
this gap stays until T200. No program we ship is affected either way.
- (A) Close it now, last in T200 (parts e and f). The cost is tests only: about 19, by a scripted
  count that may be a few out. Some may need more than one added line; the part stops and reports
  any test that cannot keep what it proves.
- (B) Leave it for a later task; such saves keep running without their campaign until then.

## Agent log
- 2026-12-30 (UTC) · claude-code/opus-5.6 (manager) + S171 questions · Collected the T171a3 schema review and T200's two questions in plain words, because the contract review showed the first wording of question 2 was false.
