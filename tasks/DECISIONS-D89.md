# Decision D89: five contracts (T181, T178, T179, T207, T208)

Status: **answered 2026-12-22** (session 132).

All five are drafts, each with a first-pass review on Go DeepSeek V4 Pro
that came back `ready` (two low line-citation drifts on T181).

- **T181** (ADR-0039 F0a, `crpg-sim`; Claude Opus architect, `46b3d4f` on
  `task/T181-contract`): one function builds the rules view of a combatant
  (a pure refactor of combat's plan), the same view for a creature record
  outside any fight, and an out-of-fight check rolled on a `check.roll`
  stream that never touches `combat.roll`. Three parts: T181a refactor,
  T181b record view, T181c the check. Fact pack
  `docs/reviews/F0a-rules-view-facts.md`.
- **T178** (F0d-2, `crpg-server`), **T179** (F0d-3, `crpg-server` tests),
  **T207** and **T208** (D88 Q2 glob narrowing, `crpg-server` and
  `crpg-sim`; Claude Sonnet, `9087d4c` on `task/T178-contracts`). Fact packs
  `docs/reviews/F0d-2-host-facts.md`, `docs/reviews/F0d-3-server-test-facts.md`.
  Order: T207 → T178 → T179; T208 before T181.

## Q1. Approve the five contracts?
Recommendation: **yes**.

## Q2. (T181) Is the check part, T181c, S-set?
Plainly: the S-set is the short list of changes that only a Claude
implementer may make and that you review by hand (saved state, schemas,
tick order). The first check a game makes adds one new named entry,
`check.roll`, to the random-number map that is already saved and hashed. No
field, schema or tick order changes, and nothing that runs today makes a
check, so no golden changes. If S-set: T181c goes to a Claude implementer
and you review it; if not, it goes to the cheaper OpenCode route with a
Claude review. Recommendation: **not S-set**.

## Q3. (T181) May a creature that is in a fight make an out-of-fight check?
Plainly: during a fight the creature's view includes combat effects (buffs,
conditions). An out-of-fight check could either refuse it (a `Combatant`
error) or read the record without the combat effects. Recommendation:
**refuse for now**; F8 (typed dialogue checks) or F3 decides later which
combat effects should count.

## Q4. (T178) Thirteen host files or five?
Plainly: the ADR row says "by area" and names five areas (admission,
command handling, replication, capture, runner); the R5 review's table
splits the same code into thirteen smaller files. Thirteen gives files of
about 300–900 lines each, easier for workers to read whole; five gives
files of 1,000–2,000 lines. Recommendation: **thirteen** (R5's table).

## Minor questions (manager takes the recommendation unless you object)
- T178 Q2: run after T207 → yes. T178 Q3: `save_checkpoint` and `shutdown`
  in `ops.rs` → yes.
- T179 Q1: the QUIC test rig uses the new module too → no. Q2: also move
  `n` and `control` → no. Q3: one-line `full_grants` wrappers for the ten
  files with other ability lists → yes.
- T207 Q1: before T178, not folded in → before.
- T208 Q1: import from the neighbour file, not through `super::X` →
  neighbour. Q2: run before T181 → yes.

## Answers (2026-12-22)
- Q1: **approved**, all five contracts.
- Q2: the user asked what is best long term. Manager answer: **not S-set, with the stream name pinned.** The S-set guards the shape of saved and hashed state (fields, schemas, tick order), and T181c changes none of it: the RNG map already saves and hashes whatever keys it holds. The lasting risk is the name itself, because once saves and replays carry `check.roll`, renaming it breaks them. So T181c gains a test that `CHECK_ROLL_STREAM == "check.roll"`, and ADR-0039 A1.8 gains a dated note that stream names are durable ids. The user may overrule before T181c starts.
- Q3: **refuse for now** (`Combatant` error).
- Q4: **thirteen** files (R5's table).
- Minor questions: recommendations taken.

## Agent log
- 2026-12-22 (UTC) · claude-code/opus-5.5 (manager) + S132 · Drafted the approval questions for the T181, T178, T179, T207 and T208 contracts, with the writers' open questions explained plainly and the minor ones bundled with recommendations.
- 2026-12-22 (UTC) · claude-code/opus-5.5 (manager) + D89 · Recorded the user's answers: five contracts approved, Q3 and Q4 as recommended, and the manager's long-term answer to Q2 (not S-set, pin the stream name).
