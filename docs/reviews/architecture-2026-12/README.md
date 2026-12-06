# Architecture review programme, December 2026

Purpose: check that the architecture meets the product goal, not only that
each task meets its contract. The goal is D85 as ADR-0039 states it: an
engine on which a game creator can build any CRPG in an "in" family, tier 1
(Neverwinter Nights / Baldur's Gate tradition, any ruleset) first, through
three layers: editable data, a small extension route, and no promise of
everything without code. The standing rules are AGENTS.md (platform,
authority, dependency direction, determinism) and the user's rule that
single-player is the same server running in the background.

Each pass answers goal questions with file-and-line evidence, gives every
finding a severity (critical / high / medium / low) and a concrete
recommendation (an ADR item, a task in one crate, or a test), and says what
it did not check. A pass writes one report here and edits nothing else.

| Pass | Question | Scope | Feeds | Status |
|---|---|---|---|---|
| R0 | Is the external report right? | the report vs code | ADR-0039 A1–A3 | done: [00](00-external-review-evaluation.md) |
| R1 | Is single-player the same server as multiplayer? Does any server duty live in the client, and do both hosts build the same game? | `crpg-server`, `crpg-godot`, `apps/client`, `crpg-cli` play | A3 | done: [R1](R1-host-parity.md) |
| R2 | What engine code must change to add a new mechanic? Change-impact trace of four tier-1 mechanics | data → sim → script → net → server → client → editor | A1, A2 | done: [R2](R2-extension-trace.md) |
| R3 | Does every `crpg-data` family pass ADR-0039 L1 (data, server run time, client, editor)? | all families | ADR-0039 RT | done: [R3](R3-data-family-coverage.md) |
| R4 | Are the trust boundaries bounded? Content ingestion, saves, admission, script limits, path handling | `crpg-data` loaders, `crpg-persist`, `crpg-net*`, `crpg-server`, `crpg-script` | hardening | done: [R4](R4-trust-boundaries.md) |
| R5 | Is the code shaped for change? Module size, ownership, crate graph, test layout | workspace | 3.7 split tasks | done: [R5](R5-code-structure.md) |
| R6 | Do the docs agree with the code and with D85? Spec, ADRs, architecture docs, `AGENTS.md` files | `docs/`, crate `AGENTS.md` | doc fixes | queued |
| R7 | Do the determinism and platform rules hold in practice? Lint coverage, replay goldens, float use | lints, `crpg-sim`, CI | invariants | queued |

Order: R1 and R2 first, because the decisions A1–A3 depend on them and
T171's contracts depend on those. R3 next, then R5, R4, R6, R7.

## User decisions (2026-12-06)
- **Foundations first.** A1 (one operation path), A2 (state scopes) and A3
  (one game bootstrap) go into ADR-0039 as normative items, and their
  contracts come before any T171 contract.
- **Where the bootstrap lives.** The user asked whether separation is the
  best long-term answer. The manager recommends a new IO-free crate *below*
  `crpg-server` (working name `crpg-game`). The architect drafts it in
  ADR-0039 A3, and the user confirms at ADR acceptance.
- **Reviews.** Run R3–R7 now on Claude, two workers at a time.

## Agent log
- 2026-12-06 (UTC) · claude-code (Opus 5.5) + user request (full architecture reviews against goals) · Set out the review passes and their order so each review answers a goal question and feeds a named decision.
- 2026-12-06 (UTC) · claude-code (Opus 5.5) + user decisions on R1/R2 · Recorded the user's foundations-first, bootstrap-placement and review-pacing answers next to the passes they steer.
- 2026-12-06 (UTC) · claude-code (Opus 5.5, manager) + architecture review R4 · Marked R4 done and linked its report, so the table shows which passes remain.
