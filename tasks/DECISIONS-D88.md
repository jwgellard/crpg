# Decision D88: the T177 and T180 split contracts

Status: **open, for the user** (drafted 2026-12-18, session 130). Ask after
the contracts' first-pass reviews are fixed.

T177 (ADR-0039 F0d-1) moves `crpg-server`'s `host.rs` tests and free
functions into `host/` child files; T180 (S1) splits `crpg-sim`'s
`combat.rs` into `combat/` children. Both move code only; nothing behaves
differently. Contracts: `tasks/T177.md`, `tasks/T180.md` (Claude Sonnet,
`9f605c5`), written from the fact packs `docs/reviews/F0d-1-host-facts.md`
and `docs/reviews/S1-combat-facts.md`.

## Q1. Approve the two contracts?
Recommendation: **yes**, once their reviews are fixed.

## Q2. May the new files start with `use super::*;`?
Plainly: each new file needs the names its moved code uses. Either it
imports everything its parent file sees (one line, `use super::*;`), or it
lists each name by hand, as the existing `host/ai.rs` and `host/pages.rs`
do. The one-line form leaves the parents' import lists untouched and avoids
38 hand-built lists that a worker could get wrong; the hand-built form makes
each file's needs visible at the top. Recommendation: **the one-line form**
for these two splits.

## Agent log
- 2026-12-18 (UTC) · claude-code/opus-5.5 (manager) + S130 · Drafted the approval questions for the T177 and T180 split contracts, with the contract writer's one open question explained plainly.
