# Decision D92: the T195 contract (F0e, the host's one operation entry)

Status: **answered 2026-12-24** (session 139).

T195 (ADR-0039 F0e; Claude Opus architect from two Go blind drafts, `ef5018a`):
parts T195a (`Accepted` evidence), T195b (`host/operation.rs` entry, steps
1–7), T195c (`Intent::Operation`, `Resolved.combat`), all `crpg-server`, S-set.
Review: Claude reviewer `fix` (3 medium, 0 high), all fixed by the manager
(`29b89e1`).

## Answers (2026-12-24)
- Q1: **Option A**, one private function does steps 1–7; callers finish
  through the two existing step-8 tails.
- Q2: **Option A**, capture size limits for the operation event move to F0h.
- Contract: **approved** for implementation.

## Agent log
- 2026-12-24 (UTC) · claude-code/opus-5.5 (manager) + D92 · Recorded the user's approval of the T195 contract and both answers, each as recommended.
