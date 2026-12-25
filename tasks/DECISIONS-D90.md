# Decision D90: two contracts (T209, T182)

Status: **answered 2026-12-23** (session 135).

- **T209** (ADR-0039 row S2, added by the manager before F0b as the ADR
  allows; `crpg-sim`; Claude Opus architect). A move-only split of
  `crates/crpg-sim/src/history.rs` (2,490 lines) into `history/event.rs`,
  `journal.rs`, `world.rs` and `de.rs`, in four steps, like the host split
  T178. Nothing changes behaviour; no golden moves. Review: Go DeepSeek V4
  Pro `ready`, no findings.
- **T182** (ADR-0039 F0b, the operation path in the sim; `crpg-sim`, S-set,
  first of its kind; Claude Opus architect; fact pack
  `docs/reviews/F0b-operation-path-facts.md`). Seven parts: T182a the
  operation history event (with two one-line companions, T182s in
  `crpg-server` and T182n in `crpg-net` tests, landing as one unit), T182b
  operations and the registry, T182c staged apply with declared changes and
  the unit budget, T182d combat as operations (every golden unchanged),
  T182e `rest.take`. Review: Claude reviewer `fix` (2 high, 4 medium,
  3 low, all in tests and gates; the code facts and the save-version
  handling were confirmed); all nine fixed by the architect; re-review
  `ready` (two low wording points, fixed by the manager). Go DeepSeek V4 Pro said `ready` with no findings and missed all
  nine.

Order: T209 (four steps) → T182a+s+n → T182b → T182c → T182d → T182e.
Route: T209 on OpenCode (DeepSeek Flash, as T178); T182 parts on the Claude
Sonnet implementer (S-set), two-keys tests by another model, Claude review,
and your review of each S-set diff.

## Q1. Approve the two contracts?
Recommendation: **yes**.

## Q2. (T182) Does the first operation raise the save version to 4?
Plainly: every save records the newest kind of history event it may hold,
so an older build refuses a save it cannot read. **A**: a save that holds
an operation event becomes version 4 (as version 2 and 3 were added); eleven
existing test lines change their number but keep their meaning. **B**: call
the operation event part of version 3; no test changes, but "version 3"
then means two different things depending on the build, and an older build
fails on the unknown event deep in the load instead of refusing the version
up front. Recommendation: **A**.

## Q3. (T182) How large may one operation's arguments be in the journal?
Plainly: the arguments are stored as text in the history. The data layer
allows a call of up to 64 KiB, but the server keeps each command's capture
record under 16 KiB, so a 64 KiB call could be applied and then fail to be
recorded. **A**: 4 KiB per call; any realistic list of ids and numbers fits,
and a larger call is refused before anything runs. **B**: 64 KiB; the host
task (F0e) must then raise its record limit or refuse such calls itself.
Recommendation: **A, 4 KiB** (raising it later is one constant and a test).

## Minor questions (manager takes the recommendation unless you object)
- T182 Q3: the two places outside the sim that list every history event
  with no catch-all (the server's per-player filter, one network test) get
  one-line companion edits (T182s, T182n) rather than a catch-all, so the
  compiler keeps forcing a decision for each new event → companions.
- T209 Q1: keep `history_hash`, the six event translators and the encoding
  counter in `history.rs` (nothing widens, no test file changes) → keep.
- T209 Q2: the split adds one guard test (no `use super::*;` in the new
  files, the twin of T208's combat guard) → add it.
- ADR notes the manager will add, dated, without changing any decision:
  A1.1's `combat.rs:1069` citation is stale (now
  `combat/definition.rs:923`); A2.1 names no scope for the RNG, interners,
  tick, nav revision, area id and timeline, and T182 assigns them (its
  Reading 7); A3.8 names F0b as the owner of the `on_rest` `not_executed`
  row, but that row is in `crpg-data` and only fires once pages run on rest,
  so its owner becomes **F0i** (the page bridge).

## Answers (2026-12-23)
- Q1: **approved**, both contracts.
- Q2: **A**, a save holding an operation event is version 4.
- Q3: **A**, 4 KiB per call.
- Minor questions and ADR notes: recommendations taken (no objection).

## Agent log
- 2026-12-23 (UTC) · claude-code/opus-5.5 (manager) + S135 · Drafted the approval questions for the T209 and T182 contracts, with the writers' open questions explained plainly and the minor ones and ADR notes bundled with recommendations.
- 2026-12-23 (UTC) · claude-code/opus-5.5 (manager) + D90 · Recorded the user's answers: both contracts approved, Q2 and Q3 as recommended.
