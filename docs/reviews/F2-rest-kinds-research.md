# F2 rest kinds: short research pass

Date: 2026-12-27 (UTC). T169 has no evidence on rest kinds or per-rest resources (`F2-equipment-rests-facts.md` §3), so this fills that one hole before the T171a drafts.

**How far to trust it.** These are web-search summaries, not pages opened and quoted, so this is weaker evidence than T169's quoted sources. "Agreed" means several results said the same. Use it for the *range* a data shape must hold, never as a rule text to copy.

| Design | Kinds of rest | Cost and limits | What comes back | Where | Strength |
|---|---|---|---|---|---|
| Baldur's Gate 3 (S-a) | short, long, and a partial long rest without enough supplies | long: 40 camp supplies (food items); short: free, two until the next long rest | short: part of HP and some class pools; long: HP, spell slots, limited abilities, and the short-rest count | camp | agreed (partial rest: one wiki) |
| 5e SRD family (S-b) | short (at least 1 hour), long (at least 8 hours) | time | long: "some" spent Hit Dice, besides more; one derived page says a long rest includes a short one | a safe place, in one derived page | durations agreed; exact Hit Dice amount and the 24-hour limit not confirmed |
| Pillars of Eternity (S-c) | camp, inn, stronghold | camping supplies, 1 per rest, with a carry cap by difficulty; inn rooms cost money | per-rest abilities; a **temporary bonus** chosen by Survival or room, lasting until the next rest | outdoors versus inn | agreed |
| Pillars II (S-c) | rest with food | food items; hardtack or water gives no bonus | one rest bonus at a time, lasting a number of rests | anywhere or inn | guide level |
| Pathfinder: Kingmaker (S-d) | camp | rations or hunting; player activities (watch, cook) | not found | dungeons need rations | forum level |
| Fallout 1 and 2 (S-e) | rest for a chosen time, or until healed | time only | HP equal to the Healing Rate stat every 6 hours | not found | wiki and guide level |
| Neverwinter Nights (S-f) | one | time; refused near enemies and in no-rest areas; interruptible, with partial benefit | HP, spell slots; clears lingering effects | area flag | wiki level |
| Pathfinder 2e (S-g) | 8 hours plus daily preparations; a 10-minute refocus | once per 24 hours | focus points on refocus | not found | forum level |

Not established: Divinity: Original Sin 2 (bedroll), Wrath of the Righteous (corruption), Baldur's Gate 1 healing amounts, Underrail.

## What a data shape has to be able to say

1. **Several kinds per ruleset**, none built in; a ruleset with no kinds is today's behaviour.
2. **Time**: a fixed length, or per unit of a chosen length (Fallout). The chosen length is a guard only: do not design it, but do not shut it out.
3. **Recovery**: a pool (through `OnRest`), and health or another stat, each full, a fixed amount, or an amount read from a stat (Healing Rate).
4. **One kind including another** (a long rest also gives what a short one does).
5. **A count limit that another kind resets** (two short rests per long rest). An ordinary pool with an `OnRest` refresh already says this, if a rest kind can cost a pool.
6. **An item cost**, possibly by tag (any food), and what happens without it (refused, or a poorer kind).
7. **A place or state condition** (camp, inn, no-rest area, enemies near).
8. **An effect given by the rest** that ends at the next rest, and effects a rest removes.
9. Interruption, watches, camp activities and random encounters are run-time or script matters, not F2 data.

## Sources
- S-a: [PC Gamer](https://pcgamer.com/baldurs-gate-3-camp), [VideoGamer](https://www.videogamer.com/guides/baldurs-gate-3-how-to-rest), [Fextralife](https://baldursgate3.wiki.fextralife.com/Camp)
- S-b: [Roll20 5e resting](https://roll20.net/compendium/dnd5e/Resting), [kvarak SRD-based page](https://kvarak.github.io/dnd/RulesExtra/adventuring.html); the SRD page itself, [5thsrd.org](https://5thsrd.org/adventuring/resting/), was found and not read
- S-c: [Pillars wiki, Camping Supplies](https://pillarsofeternity.fandom.com/wiki/Camping_Supplies), [Gamepressure, Pillars II resting](https://gamepressure.com/pillars-of-eternity-2/how-and-where-can-i-rest/z0adc8)
- S-d: [Steam discussions](https://steamcommunity.com/app/640820/discussions/0/1849197902669849497), [Camping guide](https://gameplay.tips/guides/9846-pathfinder-kingmaker.html)
- S-e: [GameBanshee, Healing Rate](https://gamebanshee.com/fallout/derivedstatistics/healingrate.php)
- S-f: [NWN wiki, Rest](https://nwn.fandom.com/wiki/Rest)
- S-g: [Paizo forum](https://paizo.com/threads/rzs43uay), [Roll20 PF2](https://roll20.net/compendium/pf2/Rest%20and%20Daily%20Preparations)

## Agent log
- 2026-12-27 (UTC) · claude-code/opus-5.6 (manager) + T171a rests research · Recorded the range of rest designs with the strength of each claim, because T169 has none and the rests draft needs a range to test its shape against.
