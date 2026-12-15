# Decision D86: ADR-0039's open questions, and a north-star slice

Status: **all decided by the user (2026-12-15)**. These are the answers to
ADR-0039 §"Open questions for the user" (revision 2, `task/T170` at
`87f7781`). They were put to the user plainly, one question at a time, with
the effect of each option. Every answer is the ADR's recommendation except Q2.
ADR acceptance (H-accept) follows once revision 3 has folded these answers and
the 2026-12-15 re-review.

## Answers

| Q | Question | Answer |
|---|---|---|
| 1 | Where do the four uncertain "kin" games go? | (a) Fallout: New Vegas goes to tier 3 (edge). Wasteland, Geneforge and The Age of Decadence stay in tier 1. |
| 2 | Six games Q4 does not mention, and Disco Elysium | **(b) Disco Elysium moves to tier 1.** Its dialogue-skill system (skills used in dialogue, one-shot "red" checks) becomes first-wave data. The other six stay in tier 2. |
| 3 | Which tier-1 designs are data and which are hooks? | (a) Both lists accepted as proposed. |
| 4 | Custom player UI | (b) UA1–UA5: engine screens stay data, and a game may add a `custom` screen or panel from its installed client package, with a fallback. |
| 5 | Rust route for game creators | (a) A documented host-builder API in `crpg-server` (F13); the game's crate lives outside this workspace. |
| 6 | When does Lua (T055) arrive? | (b) Right after T171's run-time parts and F14. **The user allows `mlua` earlier than M8** (amends D27e's timing). |
| 7 | Dice-pool rulesets (T134) | (b) Implemented with T171, with a small dice-pool test ruleset as its first consumer. |
| 8 | Which rulesets exercise T171's families? | (b) Two: `srd-lite` extended (levels, classes, spell slots per rest, reactions) and T109 as a classless percentile/action-point/point-buy/perk ruleset. |
| 9 | T171 or the editor first? | (a) After T172's audit, the M6 GUI contracts (T060–T068) run in parallel with F0 and T171. |
| 10 | A game-creator usability gate | (a) Add H-creator after F5 and F9, plus a north-star slice defined now (below). |
| 11(i) | Where campaign-wide state lives | (a) A `Campaign` object in `crpg-sim` (A2.3). |
| 11(ii) | Where the game bootstrap lives | (a) A new IO-free `crpg-game` crate below `crpg-server` (A3.2). The lint and `AGENTS.md` rule changes in F0j-1 are approved in principle. The manifest edges still go to H-dep when F0j-1's contract names them. |
| 11(iii) | Content digest | (a) Reuse `crpg-data`'s `asset_digest`; no `blake3` edge. |
| A defaults | A3.6 hostility default, A3.4 legacy-save stamping, F0x interim guard | Accepted as written. |

Q2's consequence for revision 3: the range table's dialogue rows (12.x) gain a
tier-1 mark from Disco Elysium. Row 12.3 (dialogue checks) already covers most
of the shape. Revision 3 must state which parts are new first-wave data:
dialogue skills as ruleset stats, one-shot checks that cannot be retried, and
passive checks, if the fact pack supports each. It must also state which stay
hooks.

## The north-star slice

The user agreed (2026-12-15) to a north-star slice: one small tier-1 game
that every session measures its progress against. It is the GC3 slice that
the H-creator gate later builds by hand. The engine reaches the goal's first
milestone when a game creator can build this slice without writing engine
code, and it runs the same way in single-player and on a dedicated server.

The slice is "one character, two areas, one quest":
1. **Create a character** with a ruleset's creation steps: ancestry or
   background, a class or point-buy, starting equipment.
2. **Talk** to an NPC. The dialogue shows a skill check with its odds, and
   one check is a one-shot that cannot be retried (Q2).
3. **Fight** an encounter; the server AI runs the enemies (already works).
4. **Gain XP and level up**, choosing from data-defined options.
5. **Equip** a found item whose while-equipped effect changes a stat.
6. **Rest** and recover a resource.
7. **Travel** to a second area. Quest state and a campaign variable survive
   the move and a save/load.
8. **Same game, both hosts**: the same campaign and inputs give the same
   state hash in single-player and on the dedicated server.
9. **Authored without engine code**, through `crpgc` (the editor once M6 lands).
   One part, a small custom hook, uses the X3 route or Lua.

How to apply: each handover's Next line names the slice steps the session
moved, and `docs/PROJECT_STATE.md` keeps a one-line scorecard (steps 1–9:
works / partial / missing). Today (2026-12-15) step 3 works and step 8 is
broken (the dedicated server runs no event pages). Steps 1, 2 (odds and
one-shot), 4, 5, 6, 7 and 9 are missing or partial.

## Agent log

- 2026-12-15 (UTC) · claude-code (Opus 5.5, manager) + user answers to ADR-0039's open questions · Recorded the user's thirteen answers and the north-star slice, so revision 3 and the F0 contracts have one source and each session can be measured against the goal.
