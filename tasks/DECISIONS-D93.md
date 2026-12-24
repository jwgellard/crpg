# Decision D93: the T183 contract (F0r, the hostility predicate)

Status: **answered 2026-12-24** (session 139).

T183 (ADR-0039 F0r, AT14; Claude Opus architect from two Go blind drafts,
DeepSeek Flash and MiMo-V2.6-Pro): T183a (`crpg-sim` `Hostility`, saved in
`CombatDefinition`; S-set) with six one-line companion parts for the 65
`EncounterSpec` literals, T183b (`crpg-sim` fight liveness; S-set), T183c
(`crpg-ai` `Sides`), T183f (`crpg-game` fills the spec), T183d (`crpg-testkit`
test). No new dependency. Review: Claude reviewer `fix` (1 high: stale literal
count after T193d; 3 medium test gaps; 1 low), fixed by the architect
(`7e9258d`); re-review `ready-for-user` with 1 low, manager-fixed (`cdc5c0d`).

## Answers (2026-12-24)
- Q1: **Option A**, T183b: a fight lasts only while two living fighters are opposed.
- Q2: **Option A**, T183f: the game definition passes its relations into every spec.
- Contract: **approved** for implementation.

## Agent log
- 2026-12-24 (UTC) · claude-code/opus-5.5 (manager) + D93 · Recorded the user's approval of the T183 contract and both answers, each as recommended.
