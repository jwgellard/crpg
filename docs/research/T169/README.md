# T169 research record: the range of CRPGs (fact pack for T170)

This folder is the repository copy of T169's two research passes and their citation check. It is the input the T170 architect starts from. It holds facts and sources only; it makes no engine-design recommendation (T170 decides). The two reports are folded in unchanged, except for inline `[check: ...]` markers. Each marker sits after a citation that the citation check did not confirm. (The R19a copy also has trailing spaces stripped, so that `git diff --check` passes; they were markdown hard line breaks.) The check file lives outside the repository, under `crpg-slots/research/V12/V12.jsonl`; the reports' own source lists are `crpg-slots/research/R19a/R19a-sources.jsonl` and `crpg-slots/research/R19b/R19b-sources.jsonl`.

R19b is the primary source. R19a is a weak source: most of its quotes are one-to-four-word fragments that do not support the claims they are attached to. Part 2 below therefore carries R19b, and carries an R19a claim only where R19b states it too or V12 confirmed R19a's own quote and the quote supports the claim.

| File | Research model | Checker file | Confirmed / total | Paraphrase | Not found | Unavailable | Wrong number |
|---|---|---|---|---|---|---|---|
| [R19b-deep.md](R19b-deep.md) | `opencode/deepseek-v4.1-flash-free` (primary) | V12/V12.jsonl (Claude Sonnet) | 163 / 168 | 1 | 2 | 1 | 1 |
| [R19a-deep.md](R19a-deep.md) | Big Pickle (weak) | V12/V12.jsonl (Claude Sonnet) | 124 / 185 | 42 | 19 | 0 | 0 |

Counts are computed by script from `V12.jsonl` (353 rows). R19b is the primary source; R19a is the weak source.

## What "not found" means

A `not-found` verdict means the checker could not locate the cited claim at the source. It does not mean the claim is wrong. `unavailable` marks a source that could not be fetched (the Smith et al. quest-patterns paper failed a TLS certificate check). `wrong-number` means the page has the passage but a number in the quote differs (the CRPG Book covers 1975 to 2015, not 2019; 2019 is the print edition year). `paraphrase` rows are left unmarked: the checker found the claim's substance in the source, but not the wording. Three markers sit in R19b, the primary source, and are worth a separate note:

- Battle Brothers "negative character traits" (R19b, mercenary squads): `not-found` on the character-stats page.
- BG3 "four players" (R19b, co-op): `not-found` on the Baldur's Gate 3 Wikipedia page.
- Smith et al., "the primary mechanism for narrative progression" (R19b, quests): `unavailable`.

Reading guide for the rest of this file: `S17` means source key S17 in `R19b-deep.md`'s source list (every key below is R19b's). `(uncited)` means the report states the point without a quote. `(table only)` means it appears only in the report's Part 1 table. `[V12: ...]` repeats a check verdict next to the claim it affects.

## Definitions used in this pack

Class words (three different sets, do not mix them):

- **core / edge / outside, as the reports use them.** R19b: *core* = "a CRPG on any reasonable definition"; *edge* = "arguably a CRPG, reason given"; *outside* = "commonly called an RPG but a different genre". R19a uses the same three words (C/E/O). The reports disagree on a few games (see Readings, R4).
- **in / edge / outside, as D85 Q4 uses them.** *In* means T170 tests the engine against the family's systems. *Edge* means T170 shows only that the extension route could carry it. *Outside* is not a goal. Q4, not the reports, decides the class in the game list.
- **Tier 1 / 2 / 3, as D85 Q5 uses them.** Tier 1: CRPGs in the Neverwinter Nights / Baldur's Gate tradition with any ruleset, supported as editable data first. Tier 2: the other Q4 "in" families, checked only so that no tier-1 choice blocks them. Tier 3: Q4's edge families, through the extension route only. Outside games have no tier ("—").

Game and system terms, as the reports use them. Neither report defines most of these formally; where there is no definition, the usage is stated.

- **RTwP** (real-time with pause): real-time combat the player can pause to give orders. S20: Baldur's Gate's "pausable real-time mode"; S10: Pillars of Eternity's "party-based real-time-with-pause tactical gameplay" with "options for auto-pausing".
- **Turn-based / AP**: combat in turns; AP are action points that movement and skills cost. S17: Fallout's combat "is turn based and uses an action-point system".
- **Mode switching**: one game changes time model during play. S18: Jagged Alliance 2's "game proceeds in real-time until a member of one force spots an enemy. The game then switches to turn-based play".
- **VATS**: Fallout: New Vegas's targeting that "pauses the game and allows them to target specific body parts" (S12).
- **Blobber**: used by both reports for first-person grid party dungeon crawlers (Wizardry, The Bard's Tale, Might and Magic, Eye of the Beholder, Dungeon Master, Legend of Grimrock). R19b labels some "real-time blobber" and "grid blobber". Neither report defines the word.
- **Step grid / first-person grid**: movement in whole-tile steps seen first-person (S19: Wizardry's "20x20 dungeon maze").
- **Gold Box**: SSI's AD&D tactical games; both reports list Pool of Radiance. No report defines it (R19a's quote for it was `not-found`).
- **Roguelike**: S35, the Berlin Interpretation: "'Roguelike' refers to a genre, not merely 'like-Rogue'", canon "ADOM, Angband, Crawl, Nethack, and Rogue", "Missing some points does not mean the game is not a roguelike". S36: "The exact definition of a roguelike game remains a point of debate."
- **Action RPG**: R19b uses Barton's test (S2): "a pure CRPG requires only trivial physical ability on the part of the player", and "As soon as these things begin to matter, we've crossed over into action RPGs".
- **JRPG**: S3 (Wada): Japanese CRPGs became "games with the concept of experience points and with set scenarios", diverging into JRPGs that "sought after a different type of 'fun'" than Western CRPGs.
- **MMO / MORPG**: S1 (Zagal and Deterding) treats MMORPGs as a separate "form", not a CRPG.
- **Procedural**: maps, dungeons or history generated per run (Akalabeth, Battle Brothers combat maps, Caves of Qud; R19a, V12 confirmed: ADOM "Most dungeons are procedurally generated").
- **Hex + ZoC**: hex grid with zone of control, where leaving an enemy's reach gives a free attack (S7, Battle Brothers).

### What "CRPG" means (R19b, with the checks that apply)

- **Tabletop-derived** (Zagal and Deterding, S1): "tabletop RPGs that are played alone on a computer: one player controls all player characters and the computer enacts the referee"; excludes MMOs.
- **Mechanics-first** (Barton and Stacks, S2): "what primarily distinguishes CRPGs from other genres is their statistical-based role-playing systems"; excludes Diablo, Skyrim and Dark Souls on the physical-skill test.
- **Combat taxonomy** (Stenström and Björk, S4): 40+ games clustered into 37 subgenres and six groups: "Western RPGs", "Japanese RPGs", "Action RPGs", "Tactical RPGs", "MMORPGs", "Shooter RPGs".
- **Japanese** (Wada, S3): the same words name different genres in Japan and the West.
- **Press / canon** (The CRPG Book, S5): breadth by enumeration. R19b gives "over 400 games from 1975 to 2019" `[V12: wrong-number, the book covers 1975 to 2015; 2019 is the print year]`.
- **Roguelike canon** (Berlin Interpretation, S35): a graded checklist, not a boundary.
- **R19a additions, V12 confirmed:** the CRPG Book project's stated aim to "compile the history of Computer Role-Playing Games" (archive.org); Wikipedia's overview notes that "action role-playing games" and "Japanese role-playing games" blur the boundary; the Wikipedia history page frames "Western role-playing video games" as a lineage.
- **Where R19b says the definitions disagree:** stats versus role-play (Barton against Zagal and Deterding); physical skill (Barton's test against Stenström and Björk listing "Action RPGs" as a CRPG field); single-player versus multiplayer (Zagal and Deterding's "alone" against NWN's "a multiplayer mode"); combat versus dialogue (Stenström and Björk's "if not the core gameplay" against Disco Elysium's "dialogue is the gameplay loop"); genre stability; authoring versus rules (Hitchens and Drachen, S32); whether RPGs are games at all (Juul, S33). Wikipedia pages are practitioner reports; S1 to S4 and S32 to S34 are academic.

## Game list

78 distinct games across the two reports: 40 named by both, 28 by R19b only, 10 by R19a only. Class and tier come from D85 Q4 and Q5, not from the reports. Grouped by tier (tier 1 first), then by year. The basis column says how Q4 and Q5 reached the game:

- **named**: the game is named in Q5 (tier 1) or in Q4 (class).
- **family**: Q4 names the game's family but not the game. For tier 1, **†** means the game is placed there by the reading "and kin" (Readings, R1), not by name.
- **report**: Q4 is silent on the game or its family; the report's own core call is used for "in", and the game is placed in tier 2 (Readings, R3).

Games the two reports spell differently are merged (Divinity: Original Sin II and 2; Might and Magic and Might & Magic; Ultima VII: The Black Gate). Gothic and Gothic II, and Diablo and Diablo II, are different games and stay separate rows. Year follows R19b unless noted.

| Game | Year | Family | Q4 class | Q5 tier | Basis | Source | Reports' own call |
|---|---|---|---|---|---|---|---|
| Fallout | 1997 | Fallout-like | in | 1 | named | both | R19b core; R19a core |
| Baldur's Gate | 1998 | Party RTwP/turn-based (isometric, 3D) | in | 1 | named | both | R19b core; R19a core |
| Fallout 2 | 1998 | Fallout-like | in | 1 | named | both | R19b core; R19a core |
| Baldur's Gate II | 2000 | Party RTwP/turn-based (isometric, 3D) | in | 1 | named | R19b | R19b core |
| Neverwinter Nights | 2002 | Party RTwP/turn-based (isometric, 3D) | in | 1 | named | both | R19b core; R19a core |
| Temple of Elemental Evil | 2003 | Party RTwP/turn-based (isometric, 3D) | in | 1 | named | both | R19b core; R19a core |
| Pillars of Eternity | 2015 | Party RTwP/turn-based (isometric, 3D) | in | 1 | named | both | R19b core; R19a core |
| Divinity: Original Sin 2 | 2017 | Party RTwP/turn-based (isometric, 3D) | in | 1 | named | both | R19b core; R19a core |
| Pathfinder: Kingmaker | 2018 | Party RTwP/turn-based (isometric, 3D) | in | 1 | named | both | R19b core; R19a core |
| Pathfinder: WotR | 2021 | Party RTwP/turn-based (isometric, 3D) | in | 1 | named | R19b | R19b core |
| Baldur's Gate 3 | 2023 | Party RTwP/turn-based (isometric, 3D) | in | 1 | named | both | R19b core; R19a core |
| Wasteland | 1988 | Fallout-like | in | 1† | family | both | R19b core; R19a core |
| Planescape: Torment | 1999 | Party RTwP/turn-based (isometric, 3D) | in | 1† | family | both | R19b core; R19a core |
| Arcanum | 2001 | Party RTwP/turn-based (isometric, 3D) | in | 1† | family | both | R19b core; R19a core |
| Geneforge | 2001 | Party RTwP/turn-based (isometric, 3D) | in | 1† | family | R19b | R19b core |
| KOTOR | 2003 | Party RTwP/turn-based (isometric, 3D) | in | 1† | family | both | R19b core; R19a core |
| Dragon Age: Origins | 2009 | Party RTwP/turn-based (isometric, 3D) | in | 1† | family | both | R19b core; R19a core |
| Fallout: New Vegas | 2010 | Fallout-like | in | 1† | family | both | R19b core; R19a core |
| Divinity: Original Sin | 2014 | Party RTwP/turn-based (isometric, 3D) | in | 1† | family | R19a | R19a core |
| Shadowrun: Dragonfall | 2014 | Party RTwP/turn-based (isometric, 3D) | in | 1† | family | R19b | R19b core |
| Wasteland 2 | 2014 | Fallout-like | in | 1† | family | both | R19b core; R19a core |
| The Age of Decadence | 2015 | Fallout-like | in | 1† | family | R19b | R19b core |
| Underrail | 2015 | Fallout-like | in | 1† | family | both | R19b core; R19a core |
| Tyranny | 2016 | Party RTwP/turn-based (isometric, 3D) | in | 1† | family | R19b | R19b core |
| Torment: Tides of Numenera | 2017 | Party RTwP/turn-based (isometric, 3D) | in | 1† | family | R19b | R19b core |
| ATOM RPG | 2018 | Fallout-like | in | 1† | family | R19b | R19b core |
| Pillars II: Deadfire | 2018 | Party RTwP/turn-based (isometric, 3D) | in | 1† | family | R19b | R19b core |
| Wasteland 3 | 2020 | Fallout-like | in | 1† | family | R19b | R19b core |
| Solasta | 2021 | Party RTwP/turn-based (isometric, 3D) | in | 1† | family | R19b | R19b core |
| Akalabeth | 1979 (R19b); 1980 (R19a) | Early first-person dungeon crawl | in | 2 | report | both | R19b core; R19a core |
| Wizardry I | 1981 | Blobber | in | 2 | named | both | R19b core; R19a core |
| The Bard's Tale | 1985 | Blobber | in | 2 | named | both | R19b core; R19a core |
| Ultima IV | 1985 | Open-world / historical sim | in | 2 | report | both | R19b core; R19a core |
| Might & Magic I | 1986 | Blobber | in | 2 | named | R19a | R19a core |
| Dungeon Master | 1987 | Blobber | in | 2 | named | R19b | R19b core |
| NetHack | 1987 | Roguelike | in | 2 | named | both | R19b core; R19a edge |
| Pool of Radiance | 1988 | Gold Box | in | 2 | named | both | R19b core; R19a core |
| Eye of the Beholder | 1991 | Blobber | in | 2 | named | both | R19b core; R19a core |
| Darklands | 1992 | Open-world / historical sim | in | 2 | report | both | R19b core; R19a core |
| Realms of Arkania | 1992 | First-person/overland party (simulationist) | in | 2 | report | R19b | R19b core |
| Ultima Underworld | 1992 | First-person, stat-driven | in | 2 | named | R19b | R19b core |
| Ultima VII | 1992 | Open-world / historical sim | in | 2 | report | both | R19b core; R19a core |
| Betrayal at Krondor | 1993 | First-person narrative party | in | 2 | report | R19b | R19b core |
| ADOM | 1994 | Roguelike | in | 2 | named | both | R19b core; R19a edge |
| World of Xeen | 1994 | Blobber | in | 2 | named | R19b | R19b core |
| Might & Magic VI | 1998 | Blobber | in | 2 | named | both | R19b core; R19a core |
| Jagged Alliance 2 | 1999 | Turn-based squad/roster | in | 2 | named | both | R19b core; R19a edge |
| Wizardry 8 | 2001 | Blobber | in | 2 | named | both | R19b core; R19a core |
| Arx Fatalis | 2002 | First-person, stat-driven | in | 2 | named | both | R19b core; R19a core |
| Morrowind | 2002 | First-person, stat-driven | in | 2 | named | both | R19b core; R19a core |
| Dungeon Crawl Stone Soup | 2006 | Roguelike | in | 2 | named | R19b | R19b core |
| Tales of Maj'Eyal | 2010 | Roguelike | in | 2 | named | R19b | R19b core |
| Legend of Grimrock | 2012 | Blobber | in | 2 | named | both | R19b core; R19a core |
| Sorcery! | 2013 | Gamebook | in | 2 | named | R19b | R19b edge |
| Caves of Qud | 2015 (R19b); 2015+ (R19a) | Roguelike | in | 2 | named | both | R19b core; R19a edge |
| Darkest Dungeon | 2016 | Turn-based squad/roster | in | 2 | named | R19a | R19a edge |
| Battle Brothers | 2017 | Turn-based squad/roster | in | 2 | named | R19b | R19b core |
| Disco Elysium | 2019 | Narrative/dialogue-led | in | 2 | family | both | R19b core; R19a core |
| Wildermyth | 2021 | Turn-based squad/roster | in | 2 | named | R19b | R19b core |
| System Shock 2 | 1999 | First-person/real-time, aim-driven | edge | 3 | named | R19a | R19a edge |
| Deus Ex | 2000 | First-person/real-time, aim-driven | edge | 3 | named | both | R19b edge; R19a edge |
| Gothic | 2001 | First-person/real-time, aim-driven | edge | 3 | named | R19a | R19a edge |
| Gothic II | 2002 | First-person/real-time, aim-driven | edge | 3 | named | R19b | R19b core |
| Vampire: Bloodlines | 2004 | First-person/real-time, aim-driven | edge | 3 | named | both | R19b core; R19a edge |
| The Witcher | 2007 | First-person/real-time, aim-driven | edge | 3 | named | R19a | R19a edge |
| Mount & Blade | 2008 | Real-time sandbox | edge | 3 | named | both | R19b edge; R19a edge |
| Skyrim | 2011 | First-person/real-time, aim-driven | edge | 3 | named | R19b | R19b edge |
| Kenshi | 2018 | Real-time sandbox | edge | 3 | named | R19b | R19b edge |
| Kingdom Come: Deliverance | 2018 | First-person/real-time, aim-driven | edge | 3 | named | R19b | R19b edge |
| Diablo | 1996 | Action RPG | outside | — | named | R19b | R19b edge |
| Final Fantasy VII | 1997 | JRPG | outside | — | named | both | R19b outside; R19a outside |
| Diablo II | 2000 | Action RPG | outside | — | named | R19a | R19a outside |
| Dragon Quest VIII | 2004 | JRPG | outside | — | named | R19a | R19a outside |
| World of Warcraft | 2004 | MMO | outside | — | named | R19b | R19b outside |
| Demon's Souls | 2009 | Souls-like | outside | — | named | R19a | R19a outside |
| Dark Souls | 2011 | Souls-like | outside | — | named | both | R19b outside; R19a outside |
| Dark Souls II | 2014 | Souls-like | outside | — | named | R19a | R19a outside |
| Undertale | 2015 | Undertale | outside | — | named | R19b | R19b edge |

Counts by script: tier 1 = 29 (11 named in Q5, 18 placed by reading R1); tier 2 = 30; tier 3 = 10; outside = 9. By Q4 class: in = 59, edge = 10, outside = 9.

## Part 2: the range of designs, by system

R19b is the primary source for every line. `T1:` lists the tier-1 games among the examples the report gives for that design (a trailing † marks a game placed in tier 1 by reading R1). `T1: none named` means the report names no tier-1 game for the design; it does not mean no tier-1 game uses it. Carried R19a claims say `R19a, V12 confirmed`. The reports cover the 15 systems of the R19 brief; the numbers below are the brief's.

### 1. Character creation

- **Rolled stats** (dice at creation): Akalabeth "rolls some virtual dice to compute hit points, strength, dexterity, stamina, wisdom, and gold" (S2); Wizardry's bonus-point allocation (uncited). T1: none named.
- **Point-buy budget:** Fallout's "seven primary statistics" whose "sum does not exceed 40" (S17); BG3 standard array / point-buy (uncited). T1: Fallout, BG3.
- **Race + class + background packages:** Pillars of Eternity asks for "race, background, stats, and class" and these gate dialogue (S10); NWN offers "race, class and appearance" (S15). T1: Pillars of Eternity, NWN.
- **Origin / pre-made characters:** Divinity: Original Sin II ships "Six pre-made characters" (S23); R19a, V12 confirmed: "Six pre-made characters ... or ... create a custom character". Disco Elysium's three archetypes allocate skills differently (S6). Dragon Age: Origins "origin stories" (table only). T1: DOS2, Dragon Age: Origins†.
- **Lifepath questionnaire:** Mount & Blade asks "multiple-choice questions about the character's past and sex" to set starting attributes (S16); Ultima IV asks "various ethical dilemmas by a gypsy fortune-teller" and the highest-ranked virtue decides the class (S27). T1: none named.
- **Classless start:** "we won't have character classes in Battle Brothers" (S9); Kenshi starts with "no skills" (S14); Kingdom Come uses a "classless role-playing system" (S13); Underrail "is a classless system with multiple levels of customization" (S31). T1: Underrail†.
- **Aptitude as a second build axis:** Arcanum's "meter" shows "how biased towards magic or technology the player is" (S29). T1: Arcanum†.
- **Party created for a fee:** Pillars lets you make "player-created characters ... at inns, for a fee based on the level" (S10). T1: Pillars of Eternity.
- **Face and body assembly from parts:** Kingdom Come builds "character bodies and faces ... through the combination of multiple, individual pieces" (S13). T1: none named.
- Rare but real (R19b): paying gold to create a level-N character (Pillars); seeded rolls that regenerate the whole dungeon (Akalabeth).

### 2. Progression

- **XP and levels:** Fallout's level-ups and perks (S17); BG3's class levels (S24). T1: Fallout, BG3.
- **Quest-only XP (no kill XP):** in Pillars "battling enemies does not reward experience", so non-violent routes pay (S10). T1: Pillars of Eternity.
- **Skill-by-use:** Morrowind skills are "increased through practice, training, and study" (S22); Kenshi "Skills are leveled up through doing actions" (S14); Kingdom Come stats "grow depending on what the player does and says" (S13); R19a, V12 confirmed: Morrowind "proficiency with a skill is increased through practice". T1: none named.
- **No XP and no levels:** Dungeon Master "eschewed" both, and "the characters' skills were improved directly via using them" (S28). T1: none named.
- **Perks and passive-skill trees:** Battle Brothers characters "level up and learn a wide variety of passive skills" (S9); Fallout perks (S17). R19a, V12 confirmed: DOS2 lets the player "choose skills from as many as ten different families". T1: Fallout, DOS2.
- **Multiclassing:** BG3 supports "multiclassing" (S24); Kingmaker's archetypes (S11). T1: BG3, Pathfinder: Kingmaker.
- **Trainers and faction gates:** Morrowind's "training" (S22); Gothic II faction-gated trainers (uncited). T1: none named.
- Rare but real (R19b): separate "oddity" discovery XP (Underrail; table only).

### 3. Party

- **Solo:** Morrowind (S22), Kingdom Come (S13). T1: none named. (Table only: Disco Elysium "solo + partner"; Geneforge "solo + creations".)
- **Created fixed party:** Wizardry's "party of up to six characters" (S19); Pool of Radiance's six (uncited). R19b's table gives party sizes of 3 (Betrayal at Krondor, KOTOR), 4 (Dungeon Master, Eye of the Beholder, Might & Magic VI, Legend of Grimrock, Tyranny, Wasteland 3), 5 (Temple of Elemental Evil, Pillars II: Deadfire) and 6 (Wizardry I, The Bard's Tale, Baldur's Gate, Baldur's Gate II, Pillars of Eternity, both Pathfinder games). T1 (table sizes): Temple of Elemental Evil, Baldur's Gate 1 and 2, Pillars of Eternity, both Pathfinder games, KOTOR†, Tyranny†, Wasteland 3†, Pillars II†.
- **Recruited companions with personal arcs:** BG1 allows "up to five companions" (S20); Pillars has eight companions for a six-slot party (S10). R19a, V12 confirmed: Pillars lets the player "create a party of up to six characters". T1: Baldur's Gate, Pillars of Eternity.
- **AI-only companions (no direct control):** in Fallout "companions ... cannot be directly controlled" (S17); New Vegas companions can permanently die in Hardcore (S12). T1: Fallout, New Vegas†.
- **Mercenary squad:** Battle Brothers: "you can hire more throughout the game"; "Some recruits even have negative character traits" `[V12: not-found]` (S9). Jagged Alliance 2 "merc squad" (table only). T1: none named.
- **Army command:** Mount & Blade caps troops because "the number of soldiers each party can hold is limited by the 'leadership' skill and the renown of the leader" (S16). T1: none named.
- **Split control in co-op** (R19a, V12 confirmed): DOS2 co-op has "group of two to four players dividing the playable characters". T1: DOS2.
- Rare but real (R19b): companions who leave over faction standing (New Vegas, S12); party slots bought with gold (Pillars, S10). Table only: legacy heroes carried between campaigns (Wildermyth).

### 4. Time and combat mode

- **Turn-based with action points:** Fallout "is turn based and uses an action-point system" (S17); DOS2 likewise (S23). R19a, V12 confirmed: DOS2 "action-point system". T1: Fallout, DOS2.
- **Real-time with pause:** Baldur's Gate's "pausable real-time mode" (S20); Pillars' "party-based real-time-with-pause tactical gameplay" (S10). T1: Baldur's Gate, Pillars of Eternity.
- **Pure real-time:** Kingdom Come, Mount & Blade (S13, S16); Diablo (table only). T1: none named.
- **Mode switching during play:** JA2 switches from real-time to turn-based when an enemy is spotted (S18); Kingmaker allows "combat either in pausable real-time or turn-based" (S11). T1: Pathfinder: Kingmaker.
- **Individual initiative:** Battle Brothers sorts combatants "by their initiative and act in descending order" (S7); BG3 (uncited). T1: BG3.
- **Paused precision aiming:** New Vegas VATS "pauses the game and allows them to target specific body parts" (S12). T1: New Vegas†.
- **Auto-pause rules:** Pillars exposes "options for auto-pausing" (S10). T1: Pillars of Eternity.
- Rare but real (R19b): the same game shipping both RTwP and turn-based (Kingmaker, Deadfire); "PSEUDO REAL-TIME (in which battles alternate between being real-time based and turn-based)" (S4). Table only: continuous turn order (Wizardry 8), RTwP with action queue (KOTOR), turn/real-time toggle (Arcanum), active-time (Final Fantasy VII, outside), combat-less dialogue play (Disco Elysium).

### 5. Space

- **Square grid:** Temple of Elemental Evil, Shadowrun (uncited). T1: Temple of Elemental Evil, Shadowrun: Dragonfall†.
- **Hex grid:** Fallout (S17); Battle Brothers' "Hexes" and "Zone of Control" (S7). T1: Fallout.
- **Free movement in 3D / isometric free movement:** Morrowind (S22), BG3, Pillars (S10). T1: BG3, Pillars of Eternity.
- **First-person step grid:** Wizardry's "20x20 dungeon maze" (S19); Legend of Grimrock (uncited). R19a, V12 confirmed: Grimrock "tile-based movement". T1: none named.
- **Abstract zones:** Disco Elysium's scenes; Sorcery!'s numbered sections (uncited). T1: none named.
- **World map with travel:** Mount & Blade by "pointing and clicking the desired destination" (S16); Fallout's overland map (S17). R19a, V12 confirmed: JA2 "strategic map". T1: Fallout.
- **Elevation layers:** Battle Brothers gives high ground "additional range for ranged weapons" and a melee bonus (S7). T1: none named. (Table only: Solasta "verticality + light".)
- Rare but real (R19b): hex + elevation + fog of war + zone of control in one tactical layer (Battle Brothers, S7).
- R19a, V12 confirmed (presentation of space): Fallout is "isometric".

### 6. Resolution and action economy

- **Single-die checks:** BG3 resolves by "rolling a twenty-sided die" (S24). T1: BG3.
- **Percentile / chance-to-hit skills:** Morrowind, Fallout (S22, S17). T1: Fallout.
- **Action points:** Fallout (S17); Battle Brothers spends "Action Points ... with movement and different skills having different costs" (S9). R19a, V12 confirmed: Fallout "action points". T1: Fallout.
- **Initiative order:** Battle Brothers (S7); BG3 (uncited). T1: BG3.
- **Reactions and interrupts:** BG3's "actions, bonus actions, and movement" (S24); Battle Brothers' zone attack "basically an Attack of Opportunity" (S7). T1: BG3.
- **Counters:** Battle Brothers' "Riposte" will "automatically perform a counter-attack" (S7). T1: none named.
- **Morale checks:** "a morale check is performed (by rolling dice)" (S7). T1: none named.
- **Hit locations:** "two hitzones that each attack can hit: body and head" (S7). T1: none named.
- **Rune-sequence casting:** Dungeon Master spells come from "learning sequences of runes which represented the form and function of a spell's effect" (S28). T1: none named. (Table only: Arx Fatalis gesture magic.)
- **Faithful tabletop ruleset adaptation** (table only): Temple of Elemental Evil "faithful 3.5e rules"; Baldur's Gate "2e rules"; BG3 "5e"; Pool of Radiance "AD&D tactical combat"; Realms of Arkania "TDE rules"; KOTOR "d20 under cinematic dialogue". R19a's quotes for the ToEE and BG3 rules were `paraphrase` in V12. T1: Temple of Elemental Evil, Baldur's Gate, BG3, KOTOR†.
- Rare but real (R19b): morale as a full resolution subsystem with contagion (S7); zone control without facing (S7). Table only: elemental surfaces (DOS2), spellcrafting (Tyranny).

### 7. Health, injury and death

- **Single HP pool:** Fallout (S17), Baldur's Gate (S20). T1: both.
- **Split endurance / health:** in Pillars, 0 endurance knocks out and 0 health kills permanently (S10). T1: Pillars of Eternity.
- **Per-limb health:** Kenshi gives "each part of the body ... an individual health bar" and "limbs can be severed" for prosthetic replacement (S14). T1: none named.
- **Crippled limbs:** New Vegas: "crippled limbs can only be healed by doctors" (S12). T1: New Vegas†.
- **Permadeath:** Battle Brothers: "permanently dead with no chance of reviving him" (S8); Wizardry's "total party kill" means "play cannot be resumed" (S19); R19a, V12 confirmed: ADOM "Death of player characters is meant to be permanent". T1: none named.
- **Resurrection or respawn:** Planescape's protagonist is "immortal" (S21); JA2: "If a character dies, they cannot be resurrected" (S18). T1: Planescape: Torment†.
- **Armor as a separate buffer:** Battle Brothers has "two pools of armor points (for body and head)" (S7). T1: none named.
- **Corruption as a slow doom clock** (R19a, V12 confirmed): ADOM's "forces of Chaos ... corrupt ... the player's character". T1: none named.
- Rare but real (R19b): limb loss and prosthetics (Kenshi); the endurance/health split (Pillars).

### 8. Inventory and equipment

- **Slot lists:** Kingdom Come has "16 item slots" with layering (S13). T1: none named.
- **Weight and encumbrance:** BG1 encumbrance is "determined by their Strength" (S20); New Vegas: "Ammunition has weight" (S12). T1: Baldur's Gate, New Vegas†.
- **Durability and repair:** Kingdom Come: "Equipment and clothing also degrade and require repair" (S13). T1: none named.
- **Containers and shared stash:** Pillars' Mechanics skill covers "unlocking containers" (S10); Wizardry's shared party inventory (table only). T1: Pillars of Eternity.
- **Per-hit-zone armor pools** (Battle Brothers, S7) and **layered clothing** where each layer protects differently (Kingdom Come, S13). T1: none named.
- **Gap stated by R19b:** grid / Tetris inventories "exist (Diablo, Deus Ex) but our sources do not document them in detail". R19a's inventory claims (slots, weight, grid, durability) have no supporting quote.

### 9. Items, economy, crafting and trade

- **Fixed shops with skill gates:** New Vegas needs "50 points in the Barter skill to ask a shopkeeper for a discount" (S12). T1: New Vegas†.
- **Reputation-driven prices:** Pillars tracks "how traders will treat them when buying items" (S10; R19a, V12 confirmed); Kingdom Come's crime "will affect economics" (S13). T1: Pillars of Eternity.
- **Crafting:** New Vegas adds "item-crafting" (S12); Kingdom Come's minigames cover "distilling alcohol, or creating medicines" (S13); R19a, V12 confirmed: DOS2 "skill crafting system". T1: New Vegas†, DOS2.
- **Repair as an economy sink:** Kingdom Come (S13). T1: none named.
- **Generated items:** Diablo's loot, Caves of Qud (table only). T1: none named.
- **Contracts and mercenary payroll:** Jagged Alliance 2 "sector conquest + contracts" (table only). T1: none named.
- Rare but real (R19b): a dialogue skill check that changes shop prices (New Vegas, S12).

### 10. World structure

- **Linear chapters:** Baldur's Gate and Planescape (S20, S21). T1: Baldur's Gate, Planescape: Torment†.
- **Hubs:** Sigil in Planescape (S21); "the impoverished district of Martinaise" in Disco Elysium (S25). T1: Planescape: Torment†.
- **Overland map:** Fallout (S17); Mount & Blade (S16); Battle Brothers' world map (S8). R19a, V12 confirmed: JA2 "strategic map". T1: Fallout.
- **Open world:** Morrowind (S22); Kenshi's "870 square kilometres" (S14); New Vegas (S12). T1: New Vegas†.
- **Procedural maps:** Akalabeth's "infinite" dungeons (S2); Battle Brothers' "randomly generated" combat maps (S8); R19a, V12 confirmed: ADOM "Most dungeons are procedurally generated". T1: none named.
- **Procedural history:** each Caves of Qud run "generates a set of historical events and group relationships" (S30). T1: none named.
- **Fixed dungeons:** Wizardry's "20x20" maze (S19). T1: none named.
- **Time of day and schedules:** "every non-player character (NPC) has a daily routine" in Kingdom Come (S13). Table only: Ultima VII "NPC schedules + object physics". T1: none named.
- **World states reacting to named deaths:** Kenshi's "world states system which creates reactions to deaths of notable people" (S14). T1: none named.
- **Persistent world state** (R19a, V12 confirmed): Wasteland "persistent world ... stored and kept". T1: Wasteland†.
- Rare but real (R19b): named-death world simulation (Kenshi).

### 11. Exploration and survival

- **Food, water, sleep:** New Vegas Hardcore makes you "routinely eat, drink, and sleep" (S12); Kingdom Come's "needs system ... requires the player to sleep and eat" (S13); Akalabeth's manual: "be sure to buy enough food so as not to starve to death" (S2). T1: New Vegas†.
- **Fatigue:** Battle Brothers: "Fatigue is gained by performing any kind of action" (S9). T1: none named.
- **Encumbrance:** BG1 (S20); New Vegas ammo weight (S12). T1: Baldur's Gate, New Vegas†.
- **Vision and light:** Battle Brothers' fog of war and helmet-limited view range (S7). Table only: Solasta "verticality + light". T1: Solasta† (table only).
- **Traps and secrets:** Pillars lets you "spot hidden items and traps", then disarm them (S10). T1: Pillars of Eternity.
- **Travel time:** Mount & Blade and Battle Brothers' world maps (S16, S8). Table only: Realms of Arkania "travel disease". T1: none named.
- **Environmental interaction** (R19a, V12 confirmed): DOS2 "environmental elements such as water, ice, oil and fire". T1: DOS2.
- Rare but real (R19b): survival as an opt-in mode that "can be enabled or disabled at any point" (New Vegas, S12).

### 12. Narrative

- **Branching dialogue:** Disco Elysium names its structures "whirl", "river" and "detour" (S6). T1: none named.
- **Quests as a data layer:** quests are "the primary mechanism for narrative progression in most role-playing games", and a pattern library of 33 quest plus 57 level patterns describes them (S34) `[V12: unavailable]`. T1: none named.
- **Skill checks in dialogue:** New Vegas' Barter 50 check (S12); Disco's "red checks, which are these non-repeatable checks" (S6). R19a, V12 confirmed: Disco has "24 skills". T1: New Vegas†.
- **Reputation and factions:** New Vegas tracks "reputation among the in-game factions" and four endings (S12); Pillars tracks faction reputation (S10; R19a, V12 confirmed: "reputation with various factions"). T1: Pillars of Eternity, New Vegas†.
- **Reputation that varies by region:** Darklands "reputation may vary across geographic boundaries" (S26). T1: none named.
- **Companion approval and reactions:** New Vegas companions "will leave the player if a specific faction dislikes the player" (S12); R19a, V12 confirmed: DOS2 companions "react to the player character's actions and choices". T1: New Vegas†, DOS2.
- **Journals and quest logs:** New Vegas' Pip-Boy shows "active quests" and the map (S12). T1: New Vegas†.
- **Endings and epilogues:** Pillars' choices "affect the epilogue" (S10). T1: Pillars of Eternity.
- **Micro-reactivity:** Disco generates "narrative ripples on an almost industrial scale" (S6). T1: none named.
- Rare but real (R19b): "radical asymmetry" (different builds see different scenes) and non-repeatable high-stakes checks (Disco, S6). Table only: virtue/avatar tracking (Ultima IV), karma + reputation (Fallout 2), Tide/legacy (Torment: Tides of Numenera), build-gated consequences (The Age of Decadence), mercy/spare (Undertale, outside).

### 13. Non-combat systems

- **Stealth:** Pillars' "scouting mode" (S10); Kingdom Come's stealth skills (S13). T1: Pillars of Eternity.
- **Lockpicking and pickpocketing:** Kingdom Come's "picking locks or pockets" minigames (S13). T1: none named.
- **Crime and law:** "NPCs will report crimes to authorities" in Kingdom Come (S13). T1: none named.
- **Stronghold:** Pillars lets you "take over a stronghold" and improve it (S10; R19a, V12 confirmed). T1: Pillars of Eternity.
- **Kingdom management:** Kingmaker's "realm-building", with Advisors assigned "to handle kingdom events" (S11). T1: Pathfinder: Kingmaker.
- **Alchemy and crafting minigames:** Kingdom Come (S13). T1: none named.
- **Hacking:** Shadowrun's Matrix (table only). T1: Shadowrun: Dragonfall† (table only).
- Rare but real (R19b): a full kingdom turn with advisors, projects, events and crisis points (Kingmaker, S11).

### 14. Presentation and UI

- **Isometric party view:** Pillars, Baldur's Gate (S10, S20); R19a, V12 confirmed: Pillars "isometric viewpoint". T1: Pillars of Eternity, Baldur's Gate.
- **First-person view:** Morrowind, Kingdom Come (S22, S13). T1: none named.
- **Party portraits and character sheet:** Wizardry, Baldur's Gate (S19, S20). T1: Baldur's Gate.
- **Journal, map and stats in one device:** New Vegas' Pip-Boy (S12). T1: New Vegas†.
- **Text-first presentation:** "dialogue is the gameplay loop in Disco Elysium" (S6); Sorcery! (table only); R19a, V12 confirmed: Wasteland's "printed collection of paragraphs". T1: Wasteland† (R19a only).
- **Dual tile / ASCII display** (R19a, V12 confirmed): ADOM's "ASCII graphics ... tile-based graphics". T1: none named.
- **Accessibility and pacing options:** Pillars' auto-pause settings (S10); New Vegas' toggleable Hardcore mode (S12). T1: Pillars of Eternity, New Vegas†.
- Rare but real (R19b): dialogue structures treated as the primary aesthetic object (Disco, S6).

### 15. Multiplayer and modding

- **Co-op campaign:** BG3 and DOS2 support "four players" (S24, S23) `[V12: not-found on the BG3 page]`; R19a, V12 confirmed: DOS2 "single-player or cooperative multiplayer", BG3 "multiplayer". T1: BG3, DOS2.
- **Three-mode structure:** NWN ships "a default campaign, a multiplayer mode, and custom contents" (S15). T1: NWN.
- **DM-run sessions** (R19a, V12 confirmed): NWN "Dungeon Master Client". R19b names "DM play" in its table (no quote). T1: NWN.
- **Module toolsets:** NWN's "Aurora Toolset" and "sets of software development tools which allow the players to create custom campaigns which they can then share" (S15; V12: paraphrase for the "create custom campaigns ... and share" quote); Morrowind ships the "Construction Set" (S22). T1: NWN.
- **What authors can change:** NWN reviews praise "the breadth of level, story, environment, and module creation options" (S15). T1: NWN.
- **Modding ecosystems:** Mount & Blade's "large modding community" (S16). R19a, V12 confirmed: Morrowind "modifications", NWN "custom content". T1: NWN.
- Rare but real (R19b): the editor is a shipped game mode, not an afterthought (NWN, S15).

## Not carried

Dropped from this pack, and why. Nothing here was checked against the web again.

**R19a citations whose V12 verdict is `not-found` (19, all marked in `R19a-deep.md`).** Not carried as support for anything. The claim they were attached to is carried only where R19b states it too.

- Table, 9 rows (each "Distinctive engine need" quote): Akalabeth, Wizardry I, Ultima IV, The Bard's Tale, Might and Magic I, Pool of Radiance, Darklands, Baldur's Gate, Wizardry 8.
- Part 2, 10 citations: rolled/assigned stats (Wizardry), the Ultima IV virtue-question origin (in the portrait line), XP and levels (Wizardry "gained levels of experience"), skill-use improvement (Darklands "improve through repeated use"), created party (Wizardry/EOB), fixed squad (BG3 "party of up to four characters"), Fallout "aimed shots", Morrowind weight "inventory", Darklands "party of four characters", Kenshi "no level-scaling".
- Three of these claims are also stated by R19b with its own citation and are carried from R19b: Wizardry's six-character party (S19), the Ultima IV moral questionnaire (S27), the Akalabeth statistics (S2).

**R19a citations that V12 marked `confirmed` or `paraphrase` but whose quote is a bare fragment that does not support the claim.** Examples: "role-playing video game", "turn-based", "inventory", "health", "open world", "single-player", "puzzles", "action role-playing games", attached to design claims. This is most of R19a's Part 1 "Distinctive engine need" column and its inventory, health, time-of-day and survival lines. Their claims are dropped unless R19b states them.

**R19a claims whose V12 verdict is `paraphrase`** (42 rows) and that R19b does not state: Disco Elysium "no conventional combat" and "plays a detective who wakes up", Kenshi "control multiple characters", Fallout "recruit companions", Might and Magic VI "real-time and turn-based modes" (R19b gives MM6 only as "real-time blobber"). Where R19b states the design, it is carried from R19b.

**R19a Part 1 classes that differ from Q4:** not carried; Q4 decides (Readings, R4).

**Both reports' recommendation sections** (R19b: eight ranked engine recommendations; R19a: ten). This pack carries no engine-design recommendation; T170 decides. The facts they cite are in Part 2.

**R19b statements without a quote** are carried with `(uncited)` or `(table only)`, not dropped, because they are R19b's own statements; V12 had no quote to check. They are weaker than the quoted ones.

## Readings

Places where this pack had to interpret Q4/Q5 or the reports. T170 may overrule any of them.

- **R1. "and kin" in Q5 tier 1.** Q5 names NWN, Baldur's Gate 1 to 3, Pillars of Eternity, Temple of Elemental Evil, Divinity: Original Sin 2, Pathfinder, Fallout 1 to 2 "and kin". Q4's core list names the families "party/isometric RTwP and turn-based games" and "Fallout-likes". This pack places in tier 1, marked †, every game in those two families that the reports list and Q5 does not name: ATOM RPG, Arcanum, Divinity: Original Sin, Dragon Age: Origins, Fallout: New Vegas, Geneforge, KOTOR, Pillars II: Deadfire, Planescape: Torment, Shadowrun: Dragonfall, Solasta, The Age of Decadence, Torment: Tides of Numenera, Tyranny, Underrail, Wasteland, Wasteland 2, Wasteland 3. Least certain: Fallout: New Vegas (first-person, real-time, but a Fallout game), Wasteland (1988, top-down party), Geneforge and The Age of Decadence (solo, turn-based). "Pathfinder" is read as Kingmaker and Wrath of the Righteous (both are in the reports). Moving any of these to tier 2 changes only the tier column.
- **R2. Families named in Q4 but not by game.** Disco Elysium is on Q4's core list but is solo and dialogue-led, so it is tier 2, not tier 1. "Blobbers" is read as every game the reports label blobber or first-person grid party crawler. "Fallout-likes" is not extended to the first-person real-time games Q4 puts in edge.
- **R3. Q4 is silent on 6 games:** Akalabeth, Ultima IV, Darklands, Ultima VII, Realms of Arkania, Betrayal at Krondor. The reports call them core, so the class is "in" and the tier is 2, basis "report". Q4's "Both passes agree on the core list" supports this for the games both reports call core; the others are core in R19b only.
- **R4. Reports against Q4.** Differences resolved by Q4: NetHack, ADOM and Caves of Qud (R19a edge, R19b core; Q4 in); Jagged Alliance 2 and Darkest Dungeon (R19a edge; Q4 in); Sorcery! (R19b edge; Q4 in); Diablo and Undertale (R19b edge; Q4 outside); Gothic II (R19b core; Q4 edge); Vampire: Bloodlines (R19b core, R19a edge; Q4 edge). Gothic (R19a, 2001) and Gothic II (R19b, 2002) are separate rows, as are Diablo (R19b, 1996) and Diablo II (R19a, 2000).
- **R5. Years.** Akalabeth is 1979 in R19b and 1980 in R19a; Caves of Qud is "2015" in R19b and "2015+" in R19a. No other year differs between the two reports.
- **R6. Names.** "Pathfinder: WotR" is Wrath of the Righteous. "Wasteland" without a number is the 1988 game (both reports date it 1988). "Divinity: Original Sin" (R19a, 2014) is a different game from Divinity: Original Sin 2.
- **R7. Tier-1 flags in Part 2** list only games the report names for that design and that the game list places in tier 1. Their absence means the reports do not name one, not that none exists.
- **R8. Carrying R19a.** "V12 confirmed R19a's own citation" was read as verdict `confirmed` (not `paraphrase`) with a quote that actually says what the claim says.
- **R9. Marker placement.** In R19b the BG3 "four players" marker sits after `[S24]`, because V12's row checks the BG3 page only; no V12 row covers the DOS2 "four players" (S23). In R19a each marker sits after the `not-found` quote's own citation.

## Agent log

- 2026-12-06 (UTC) · claude-code/sonnet-5.5 + T169 fold · Folded R19a, R19b and the V12 check into one fact pack for T170: counts by script, the game list classed by D85 Q4 and tiered by Q5, the per-system design range (R19b primary, R19a only where confirmed), what was not carried, and the readings made.
