# ADR-0017: Opt-in authoritative history and full-wrapper hashing

Date: 2026-09-29 (UTC)
Status: Selected under recorded D08 delegation for specification. Golden artifacts
require independent native generation/review; implementation gates remain open.

## Context

Unconditional richer SimEvent emissions would alter legacy queue bytes and
combat replay hashes. Host capture needs bounded durable history, but legacy
World exposes mutable queues/stores/RNG and cannot enforce capture on all callers.
ADRs 0008/0011 keep payload fields core-closed; ADR-0012 requires native goldens.

## Decision

Adopt [T020's specification revision](../../tasks/T020.md#specification-revision--2026-09-29)
as the exact API, serialization, errors, emission and acceptance contract.
Add HistoryWorld owning a private World and a bounded, single-consumer journal.
It offers typed transactional methods and immutable World queries only. Reuse
existing controllers on staged state; consume legacy events once through drain.
Private transition facts identify logical turn starts even when the actor or
saturating round number repeats. Keep the persisted combat round as u32 with
its existing saturation semantics; convert to u64 only for history payloads.
Keep SimEvent and all legacy APIs/bytes intact.

HistoryEvent is a separate six-variant sim-owned, core-closed vocabulary. No
net identities or rules values enter it. T022's server capture/checkpoint layer
is the named real consumer; acknowledgement follows host capture, not slow-peer
delivery. Full wrapper hash includes every serialized authoritative field,
including pending history, acknowledgements and sequence state. Consumer ack
schedule is therefore part of the deterministic input.

## Compatibility and new goldens

No legacy hash exclusion, format change or rebaseline. New native sim-local
history_v1 fixtures have explicit permission to be authored under T020, each
on its own ADR-0012 target with the pinned toolchain/default features and normal
test profile. Authoring is distinct from reviewed acceptance; comparisons never
regenerate or skip a missing file. Testkit/CLI integration is separate work.

## Consequences

Full cloning is an acceptable first implementation of rollback, not a performance
claim. Importing arbitrary legacy mid-encounter state and general mutable World
callbacks are intentionally unavailable. This mode's queue is bounded; the World
itself is not made a bounded network payload. Persistence parsing limits are a
mandatory host concern: T022 must cap checkpoint input bytes before JSON parsing,
including reader-based input and separate compressed/decompressed limits when
applicable. Sim's visitors bound retained journal storage and collection growth,
not parser scratch allocation; escaped strings may allocate parser scratch
before a string visitor runs. Generic Deserialize alone therefore carries no
parser-wide memory-bound guarantee. Adjacent-tag history payloads require `type`
before `value` on input and reject the reverse order before decoding the value,
avoiding whole-payload buffering. Explicit release does not manufacture natural
EncounterEnded.

## Agent log

- 2026-09-29 (UTC) · opencode/gpt-6-astra + T020/D08 specification · Filed the selected opt-in history and full-hash decision with explicit native golden scope. Preserved historical ADRs and distinguished delegated design authority from unperformed artifact review and implementation verification.
- 2026-09-29 (UTC) · opencode/gpt-6-astra + ADR-0017 review corrections · Clarified retained-history versus parser-memory bounds and the mandatory host pre-parse limit, adopting streaming type-before-value payload decoding. Made the event-only round conversion explicit so the legacy persisted counter and saturation semantics remain unchanged.

## Status update — 2026-09-30 (UTC)

**Accepted** — approved by the user on 2026-09-30 ("Approved.", decision D19). Merged in PR #18 with its suites and independently generated `history_v1` goldens green on Windows/MSVC and Linux/GNU CI; the golden review found the Windows and Linux files identical and the equal hashes at steps 14→15 and 16→17 to be the two inert `read_after` steps, as designed. See [tasks/DECISIONS-2026-09-30.md](../../tasks/DECISIONS-2026-09-30.md).

- 2026-09-30 (UTC) · claude-code + D19 status update · Appended the user-approved status change as a dated section instead of editing the original status line, per the E007 append-only policy.

## Note — 2026-12-02 (UTC): checked script batches (T168)

Decision 3 of T168, approved by the user on 2026-12-02, widens this ADR's invariant that the wrapper's only mutations are typed methods. `HistoryWorld::run_script` runs a caller's closure on a staged clone of the owned world and commits it as one journaled operation only when the change is script state: quest progress, continuation records, and the spawn or despawn of continuation holders, journaling exactly their drained `Spawned`/`Despawned` in drain order (T168 B-1a). Anything else is `HistoryError::NotScriptChange`, nothing commits, and a commit refusal commits nothing. B-2a is the check: the staged and owned worlds must agree on every field but `quests`, the continuations of ids live in both and the event queue, and every id live in one world only must hold a continuation there. The sim names no script type and there is no into-inner escape: the closure sees only a clone. Nothing else changes: `HISTORY_VERSION`, the persisted shape, every golden and every other method are untouched. T054 widens B-2a when dialogue changes need to run in a batch. The rule is in `crates/crpg-sim/AGENTS.md` (invariant 11) and `docs/architecture/crpg-sim.md` (Script batches).

- 2026-12-02 (UTC) · claude-code/sonnet-5.5 (implementer) + T168a · Appended the dated note for the checked script batch (T168 Decision 3, B-1a, B-2a), without changing any earlier ADR text, so the widened invariant 11 is recorded where it began.
