# Decision D94: the T211 contract (duplicate faction relations and `not_executed` follow-ups)

Status: **answered 2026-12-24** (session 141).

T211 (`crpg-data` with `crpg-edit` and `crpg-game` companion parts): T211a
refuses a faction document naming the same target twice
(`DiagnosticCode::DuplicateRelation`); T211b moves the `/relations` owner to
F0l, deletes the placement `/faction` row and narrows the `/stats/*` row to
item placements; T211c (`crpg-edit` hint arm) and T211d (`crpg-game` tests and
trap note). Go DeepSeek Flash first draft; Claude Sonnet contract pass
(`d805d55a`); Claude reviewer `ready-for-user` with 4 lows, 3 manager-fixed
(`bf0ef0ba`: T211 starts after T183f; R2 in both runnable test files), 1
accepted (unreachable B-6 arms untested).

## Answers (2026-12-24)
- Q1: **Option A**, the companion parts stay in this task, one batch.
- Q2: **Option A**, the error points at `/relations/{i}/faction`.
- Q3: **Option A**, the `not_executed` row work stays as T211b.
- Q4: **Option A**, the stats row's status text is unchanged.
- Contract: **approved** for implementation, after T183f is merged into the batch.

## Agent log
- 2026-12-24 (UTC) · claude-code/opus-5.5 (manager) + D94 · Recorded the user's approval of the T211 contract and all four answers, each as recommended.
