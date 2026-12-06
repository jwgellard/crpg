# Decision D85: an engine for any CRPG, edited end to end

Status: **all decided by the user (2026-12-06)**: Q1, Q2, the principle, and
Q3 as recommended (a).

## Background

A question-and-answer session (2026-12-06) tested the project against games
outside the spec's examples and found a gap between the stated goal and the
plan:

- ADR-0029 tested only the **rules kernel's** range. It says itself that "the
  kernel is wider than the authoring surface": rulesets declare integer stats
  only, no derived stats, flat damage, effects that touch rolls only, no
  combatant tags, authored initiative, no rests.
- Character creation, class and level progression, inventory and equipment,
  and reactions are left to "the ruleset" (spec §3.4, ADR-0029 K5), but no
  data family or task defines them before PF2e (M11, T091). PF2e would set
  their shape, which is the trap spec §3.3 warns about.
- Spec §22 states postponements as exclusions (world maps, economy,
  procedural generation, streaming). There is no extension route for a game
  creator: native plugins are deferred (E023), script actions are Rust-only,
  campaigns cannot add a screen kind (ADR-0029 U2/U4), and the Godot client
  has no documented extension route.
- ADR-0038 ranks "the user's own game" (P3) after module authors and agents.

## Q1 — What is the product? (decided)

The user, 2026-12-06: "this is first and foremost supposed to be an engine to
deliver any CRPG. It is focused on easy campaign authoring, but the whole
point of having it open source, using a flexible rules layer and using an
open source godot client was so that anyone can make any CRPG."

"Any CRPG" is not narrowed in advance: research (T169) lists candidates and
the user sets the boundary from that list.

## Q2 — What does the editor edit? (decided)

The user, 2026-12-06: "the editor should be providing editing FOR custom game
components like UI etc, it should be defining the ruleset, the campaign, what
the player sees, everything."

So the editor's scope is the whole game: ruleset, campaign, player UI and
presentation, and custom game components. This is wider than ADR-0038's
personas and ADR-0029 U2/U4 (closed, data-only screen and section kinds).

## Principle (decided)

The user, 2026-12-06: "This project doesn't have to provide everything, but
should provide the tools to build anything."

T170 is judged against this, in three layers: common CRPG systems as
editable data; a small, well-defined extension route for anything else; and
never a promise that the editor does everything without code. This is the
guard against spec §3.1's universal-metamodel trap.

## Q3 — What happens to M6 meanwhile? (decided: (a), the user, 2026-12-06)

**Options.**
- **(a) Recommended:** keep closing M4 and keep building the parts of
  already-approved contracts (T103 parts, T059, T168), which are generic
  command-layer and server work. Approve **no new M6 contract** (T060, T061,
  T110 and the rest) until T170's ADR is accepted, and run T172's audit over
  the approved ones as soon as T170 lands.
- (b) Pause all M6 work, approved parts included, until T170.
- (c) Carry on as planned and fix M6 afterwards.

**What changes.** (a) delays new editor contracts by the length of T169–T170;
(b) also idles the T103 parts; (c) risks building the editor around today's
narrow data surface.

## Follow-on tasks (rows in `tasks/BACKLOG.md`)

- **T169** (R): CRPG range research, two labs, collated and citation-checked;
  the user sets the "any CRPG" boundary from its list (H gate).
- **T170** (A, `architect`): product scope and full-stack range ADR.
- **T171** (C): bring the missing data families forward, after T170.
- **T172** (audit): check the approved M6 contracts against T170.

## Q4 — The "any CRPG" boundary (decided: all as recommended, the user, 2026-12-06)

From T169's two research passes (R19a Big Pickle, R19b free DeepSeek; in
`crpg-slots/research/R19a`, `R19b`; citation check V12 by a Claude Sonnet
agent, results in `research/V12/V12.jsonl`). Both passes agree on the core
list (party/isometric RTwP and turn-based games, blobbers, Fallout-likes,
Gold Box, Disco Elysium, BG3 and kin). The user set the disputed families:

- **Roguelikes: in (core).** NetHack, ADOM, Caves of Qud, DCSS, ToME. T170
  must show procedural maps, permadeath and runs, and item interactions as
  data or a supported hook.
- **First-person and real-time: stat-driven in, aim-driven edge.**
  Morrowind, Arx Fatalis, Ultima Underworld and blobbers are in (dice and
  stats decide hits). Deus Ex, System Shock 2, Vampire: Bloodlines, Gothic,
  Skyrim, The Witcher and Kingdom Come are edge: buildable through hooks, no
  engine promise.
- **Sandbox and squad hybrids: turn-based in, real-time sandboxes edge.**
  Jagged Alliance 2, Battle Brothers, Darkest Dungeon and Wildermyth are in
  (strategic map, roster, base as data or hooks). Mount & Blade and Kenshi
  are edge.
- **Outliers: gamebooks in, the rest outside.** Sorcery!-style choice CRPGs
  are in. Diablo-style action RPGs, Undertale, JRPGs (Final Fantasy VII,
  Dragon Quest), Souls games and MMOs (World of Warcraft) are outside.

"In" means T170 tests the engine against the family's systems; "edge" means
T170 shows only that the extension route could carry it; "outside" is not a
goal. T169's H gate is passed; T170 may start once the citation check is
folded into `docs/research/T169/`.

## Q5 — What is the main target? (decided, the user, 2026-12-06)

The user, 2026-12-06: "It really needs to be focused on the original core,
like games like Neverwinter Nights, etc. Like that needs to be the main
thing." Flexibility to any ruleset is the project's founding requirement,
not a question.

So "any CRPG" (Q1, Q4) is the ceiling, not the target. T170 works in tiers:

1. **Primary target:** CRPGs in the Neverwinter Nights / Baldur's Gate
   tradition, with any ruleset (NWN, Baldur's Gate 1–3, Pillars of
   Eternity, Temple of Elemental Evil, Divinity: Original Sin 2,
   Pathfinder, Fallout 1–2 and kin). Full support as editable data in the
   editor, first; these set the order of the work.
2. **Supported later:** the other Q4 "in" families (roguelikes, blobbers,
   gamebooks, turn-based squad games). T170 checks only that no tier-1
   design choice blocks them; their data or hooks come after tier 1.
3. **Edge:** Q4's edge families, through the extension route only.

## Agent log

- 2026-12-06 (UTC) · claude-code/opus-5.5 + user Q&A on engine range · Recorded the user's two scope decisions (any CRPG; the editor edits the whole game) with their words, the gap that prompted them, and the open M6 question with a recommendation, so the follow-on tasks have one source.
- 2026-12-06 (UTC) · claude-code/opus-5.5 + user principle · Added the user's "tools to build anything" principle and its three layers, so T170 has the test it is judged against.
- 2026-12-06 (UTC) · claude-code/opus-5.5 + user answer · Marked Q3 decided as recommended (a): M4 and approved M6 parts continue, no new M6 contract until T170 is accepted.
- 2026-12-06 (UTC) · claude-code/opus-5.5 (manager) + T169 H gate · Recorded the user's four boundary answers (roguelikes in; stat-driven first-person in, aim-driven edge; turn-based squad/sandbox in, real-time sandboxes edge; gamebooks in, action RPGs, JRPGs and MMOs outside), so T170 has its list.
- 2026-12-06 (UTC) · claude-code/opus-5.5 (manager) + user: NWN-style core first · Recorded Q5 with the user's words: the NWN/Baldur's Gate tradition with any ruleset is the primary target and "any CRPG" is the ceiling, so T170 tiers its range test instead of weighting every family equally.
