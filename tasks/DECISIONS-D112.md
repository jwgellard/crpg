# D112 — T171b3 approved: creation and levelling at run time, and items that award XP

Date: 2026-12-29. Decided by the user.

The contract `tasks/T171b3.md` is approved with these answers.

1. **Before creation is done:** (a) levelling up, option grants and XP awards are all refused. A higher
   starting level stays possible: author the starting XP on the creature, then level up after creation.
2. **A pre-made with another movement speed:** (a) refused for now. Rebuilding the speed is backlogged
   as **T171b7**.
3. **XP:** the user refused the first wording, because an item with charges that gives XP must be
   possible. Agreed instead:
   - Using an item or ability can award XP for good (example: a tome with 3 charges of 100 XP). This is
     **T171b8**. It adds to the ability format (S-set, the user reviews the schema) and amends T171a2
     Reading 9, where `level.award` is the only path that moves XP.
   - A validation **warning** (never an error) when nothing limits such an award: no cost at all, or
     only costs that come back by themselves, such as charges a rest refills.
   - Stored XP decides levels. A boost from a worn item or another effect does not count.

T171b3 stays as written. T171b8 needs its own contract after T171b3.

## Agent log
- 2026-12-29 (UTC) · claude-code/opus-5.6 (manager) + user decision · Recorded the approval, the three answers and the two follow-ons.
