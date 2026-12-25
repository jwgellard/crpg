# Decision D91: the T193 contract (F0j-1, the `crpg-game` crate)

Status: **answered 2026-12-23** (session 135).

T193 (ADR-0039 F0j-1; Claude Opus architect; fact pack
`docs/reviews/F0j-1-game-crate-facts.md`): parts T193l (lint rows only, its
own PR to `master` first, because CI's guard runs the merge-base lint),
T193a (crate, lints, root `AGENTS.md`, docs; Claude Sonnet), T193b (compile,
identity, digest), T193c (overrides, specs), T193d (testkit cross-layer
tests) (DeepSeek Flash). Review: Claude reviewer `fix` (4 medium, 3 low),
all fixed by the architect; re-review `ready` (two low wording points, fixed
by the manager).

## Answers (2026-12-23)
- Q1: **approved**, the contract and its dependencies (H-dep): new crate
  `crates/crpg-game` with path edges `crpg-core`, `crpg-data`, `crpg-sim`,
  `crpg-script`; the `ALLOWED` row (with `crpg-rules`, as the ADR row lists);
  `crpg-testkit` dev-edges `crpg-game`, `crpg-persist`; no external package;
  root `Cargo.toml` unchanged.
- Q2: **same template = one side** for a factionless first fighter (contract option B).
- Q3: **first entry counts**; a later `crpg-data` task refuses duplicates.

## Agent log
- 2026-12-23 (UTC) · claude-code/opus-5.5 (manager) + D91 · Recorded the user's approval of the T193 contract and its dependencies, and the answers to its two open questions.
