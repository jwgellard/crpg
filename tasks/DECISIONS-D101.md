# Decision D101: the T215 and T216 contracts

Date: 2026-12-26. The user approved both contracts, after a second model's review with every finding fixed.

- **T215.** An `on` page created with no area goes into the entry area's triggers document. Existing `scripts/graphs/*.json` files are left untouched.
- **T216.** `create ruleset` without `from` writes a minimal ruleset with the five neutral values (option A of each): stats `health` and `attribute`; ability dice `1d1`; an ability that needs a target other than the actor, does 0 damage and ends the turn; one action point refilled each turn; version `0.1.0`.

T215 is built first, then T216; both are in `crpg-edit`.

## Agent log
- 2026-12-26 (UTC) · claude-code/opus-5.6 (manager) + D101 · Recorded the user's approval of session 151, so both can be built.
