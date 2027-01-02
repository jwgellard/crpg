# F3 combat fact pack (T171b-facts-b)

- Base commit: `88bbc747f4d816636b8c202de4d9f4fd697df2c5` (2026-12-28 15:18:17 +0800, `T171b-facts-a: fact pack`)
- Date: 2026-12-28
- `wc -l` of every file under `crates/crpg-rules/src/`:
  - 346 derived.rs
  - 494 dice.rs
  - 116 error.rs
  - 142 hooks.rs
  - 74 lib.rs
  - 1357 modifier.rs
  - 720 resolution.rs
  - 508 resource.rs
  - 585 stats.rs
  - 4342 total
- `wc -l` of the combat and timeline files in `crates/crpg-sim/src/`:
  - combat: 349 combat/convert.rs, 1110 combat/definition.rs, 319 combat/entry.rs, 308 combat/error.rs, 171 combat/mod.rs, 547 combat/plan.rs, 372 combat/resolve.rs, 597 combat/rounds.rs, 268 combat/rules_view.rs, 1186 combat/start.rs, 791 combat/tests.rs, 260 combat/view.rs; 6278 total
  - preview: 464 preview/count.rs, 775 preview/dist.rs, 471 preview/mod.rs; 1710 total
  - timeline/tick: 131 timeline.rs, 96 tick.rs, 243 creature.rs, 1015 movement.rs; 1485 total
  - history/operation/campaign/state files also read: 267 history.rs, 241 history/event.rs, 904 history/world.rs, 266 history/apply.rs, 195 operation/mod.rs, 240 operation/builtins.rs, 296 operation/registry.rs, 274 operation/context.rs, 689 campaign.rs, 1648 world.rs, 49 hash.rs; 5069 total
- Searches: direct `grep`/`sed` over the files cited; `python tools/crpg-atlas/atlas.py` was not needed for every claim (no content taken from the atlas). Absence searches are stated where used.

## What is asked

Row F3 (`docs/adr/0039-crpg-range-and-scope.md:1825`), verbatim:

```
| F3 | **T171b**: run time for F2: stats, derived stats and effects outside fights on creature records; item instances, inventory and equipment state; creation commit, level-up and equip as operations (A1, L4); rest kinds on `rest.take` and the campaign clock (A1.6, A2.1, GD10, GD12); the reaction window in both modes; damage routing; tag conditions read through the rules view (A1.8) | C, S | `crpg-sim` | A.1, A.2, A.4, A.5, and the Sim cells of F2's rows | F2, F0a, F0b, F0c-1 |
```

GD5 (`docs/adr/0039-crpg-range-and-scope.md:456–458`), verbatim:

```
GD5. **Reaction triggers are additive** (T171). The first kinds are leaving
reach and being targeted. "After being attacked" is reserved. Unblocks FP 6
counters.
```

GD7 (`docs/adr/0039-crpg-range-and-scope.md:464–467`), verbatim:

```
GD7. **Damage routing** (T171). An outcome's damage names its target pool or
stat, in an ordered list, with health as the default. Per-zone armour,
armour before health, and endurance before health are then data. Unblocks
FP 6 hit locations and FP 7 armour buffers.
```

GD12 (`docs/adr/0039-crpg-range-and-scope.md:487–493`), verbatim:

```
GD12. **Clock, scheduler and action economy stay separate** (T171, and every
contract that adds a cost or a timing rule; R0 3.2). The contract names
which of the three it changes: the campaign clock (A2.1, GD10), the
encounter timeline and its advance policy (ADR-0029), or the action economy
(pools and costs). A rule that reads two of them says so. Unblocks FP 4
action-point and simultaneous-turn games. Proof: review (T172 and each
contract review).
```

ADR-0029 K3 (`docs/adr/0029-kernel-range-and-time-model.md:84–98`), verbatim:

```
K3. **Kernel gaps (the complete list).**
(a) *Success counting*: a dice total is always a kept sum plus offset
(`dice.rs`); dice pools need "count kept dice with face ≥ n" (and, for
botches, "count faces ≤ m"). Smallest change: an evaluation mode on
`DiceExpr` (sum by default, so every existing expression and notation is
unchanged), still one group, one named stream, one trace.
(b) *Pool refill amount and maximum change*: refresh refills to maximum only,
and maximum is fixed at construction. Action-point systems with carry-over
(+n per turn up to a cap) and mid-fight maximum changes need an optional
refill amount and a validated maximum setter that clamps `current`.
(c) *Hook vocabulary*: the four spec hooks above are missing. They are added
with the first dispatcher that consumes them (T053/T055), never ahead of a
consumer (`crpg-sim/AGENTS.md` known trap: vocabulary needs a consumer).
Exploding dice and glitch rules are kernel gaps too, but deferred: no planned
ruleset needs them (Open question 3).
```

ADR-0029 K5 (`docs/adr/0029-kernel-range-and-time-model.md:107–110`), verbatim:

```
K5. **Out of scope** (spec §3.4 and §22): class, level and progression
models, character generation, encumbrance, economy; reaction and interrupt
windows (they need hook dispatch and an off-turn action design; revisit with
T053); skill-dependent fumble ranges; CoC-style bonus tens dice; balance.
```

ADR-0029 K6 (`docs/adr/0029-kernel-range-and-time-model.md:112–171`), verbatim:

```
K6. **Primitive coverage per family.** S = supported end to end today;
KG = kernel gap (K3); SG = surface gap; OOS = out of scope.

**d20 (5e, PF2e, SRD)**

| Mechanic | Primitives | Verdict |
|---|---|---|
| d20 + bonus vs AC or DC | Resolution, Modifier, Stat | SG: kernel folds a stat-derived roll modifier; the adapter adds no attribute in the target-stat case |
| Degrees of success, natural 20/1 shift | Resolution | S (outcome-table bands + `NaturalRule::Shift`) |
| Advantage/disadvantage | Resolution (dice) | S (`2d20kh1` / `kl1` notation) |
| Typed bonus stacking | Modifier | S (three policies, per-effect policy) |
| Ability modifier, AC formula | Stat (derived) | SG: `Expr` exists; data has no derived stats |
| Conditions (frightened 2), stat buffs | Effect, Tag, Modifier | SG: no combatant tags; effects touch roll/DC only |
| Damage dice, crit doubling | Resolution (dice) | SG: damage is a flat integer per outcome |
| Action, bonus action, reaction pools | Resource | S for turn pools; reactions OOS (K5) |
| Spell slots per rest | Resource (`OnRest`) | SG: pools live only inside an encounter; no rest |
| Rolled initiative | Resolution | SG: initiative is authored |
| Levels, classes | — | OOS |

**Dice pool (World of Darkness, Shadowrun)**

| Mechanic | Primitives | Verdict |
|---|---|---|
| Pool = attribute + skill + modifiers | Stat, Modifier | SG |
| Count successes ≥ target number | Resolution (dice) | KG K3(a) |
| Opposed pools, net successes | Resolution (`Against::Opposed`) | SG after K3(a) |
| Exploding dice, botch/glitch | Resolution (dice) | KG, deferred |
| Edge/willpower pools | Resource | S as pools; spend-at-roll choice SG |

**Percentile (Call of Cthulhu, BRP, Fallout-like)**

| Mechanic | Primitives | Verdict |
|---|---|---|
| d100 roll-under skill | Resolution | S (`1d100`, actor-attribute defence, as `minimal-d6` does with 2d6) |
| 01 critical / 00 fumble | Resolution | S (`NaturalRule::Override`) |
| Skill minus target defence | Resolution, Modifier | SG: roll-under ignores target stats |
| Graded success (half, fifth) | Resolution | SG (K4 composition) |
| Separate critical-chance roll | Resolution | SG: chained resolutions on one stream |

**Action points (Fallout, Jagged Alliance, PF2e, DOS2)**

| Mechanic | Primitives | Verdict |
|---|---|---|
| AP per turn, costs, several actions per turn | Resource | S (pools, costs, `ends_turn: false`) |
| AP maximum from a stat | Resource, Stat | SG at encounter start; KG K3(b) mid-fight |
| AP carry-over (+n up to cap) | Resource | KG K3(b) |
| Movement costs AP | Resource | T034/T036 (spend from a pool; no kernel change) |
| RT cooldowns (`OnTick`) | Resource | SG: closed by T3 below |
| Overwatch, interrupts | Event/Hook | OOS (K5) |

**Classless skill-based (GURPS, RuneQuest, Elder Scrolls-like)**

| Mechanic | Primitives | Verdict |
|---|---|---|
| Skills defaulting from attributes | Stat (derived) | SG |
| Roll-under skill, margin of success | Resolution | S |
| Quick contests | Resolution (opposed) | SG |
| Advantages and perks | Modifier, Tag | SG |
| Fatigue and mana with rest | Resource (`OnRest`) | SG |
| Improvement by use or XP | Event/Hook (`HookMutation::SetBaseStat`) | OOS until hook dispatch |
```

ADR-0029 dated amendments (`docs/adr/0029-kernel-range-and-time-model.md:538`, `:540`, `:542`), verbatim:

```
538: 2026-12-06 (UTC): ADR-0039 (Proposed, H-accept pending; `docs/adr/0039-crpg-range-and-scope.md`) would amend this ADR once accepted. Its SP8 brings K5's class, level, progression, character generation, encumbrance and reaction items into scope as surface families (T171), with the economy still out and the kernel unchanged beyond K3; the K6 rows marked OOS for levels and reactions follow. Its UA1–UA5 would amend U2, U4 and U10 (a `custom` kind naming an installed client-package component, if its open question 4 is answered (b)) and fulfil U8. Nothing above changes until then.
540: 2026-12-17 (UTC): ADR-0039 is accepted. Its SP8 now amends K5 and the K6 rows marked OOS for levels and reactions, and its UA1–UA5 (D86 Q4) amend U2, U4 and U10 and fulfil U8, exactly as the 2026-12-06 note above describes.
542: 2026-12-27 (UTC): K6's percentile row "Skill minus target defence ... SG: roll-under ignores target stats" is narrower today. A target stat already runs as a defence: `DefenseWire::TargetStat` (`crates/crpg-data/src/combat.rs:237–240`) is read from the target (`crates/crpg-sim/src/combat/plan.rs:156–166`). What roll-under lacks is a target stat on the roll side, beside an actor-stat defence. `tasks/T171a3.md` (proposed) adds `Ability.target_bonus_stats` for that, as data that F3 runs with no kernel change. The row above is kept as written.
```

Acceptance rows naming F3 or reactions: not found. `grep -n '^| AT' docs/adr/0039-crpg-range-and-scope.md | grep -i 'reaction\|F3'` returns no line; the AT table is `docs/adr/0039-crpg-range-and-scope.md:1936–1978` (37 rows, AT1–AT37). `grep -ni reaction` over the ADR lists only non-AT lines 82, 287, 297, 456, 532, 534, 1435, 1593, 1824–1830, 2116.

`tasks/T171a3.md` "Seam for F3" (`:684–724`), verbatim with the file's line numbers:

```
684: ## Seam for F3
685: F3 (`crpg-sim`, with the server parts its own contract names) must **store**: the open reaction
686: window in encounter state (A2 scope): the trigger, the counterpart, the pending action, the
687: candidates left and, for `ask`, the seat asked. It moves the authority hash and the goldens of
688: any fight that opens one (F3's reviewed re-baseline). Damage routes store nothing new
689: (Reading 7). F3 must **execute**:
690: 1. **Target stats.** `action_plan` (`plan.rs:192–205`) queries each `target_bonus_stats` name on
691:    the target view and appends roll modifiers to the actor's, after `bonus_stats`; the start
692:    preflight treats the list as `bonus_stats` (`start.rs:438`, `:480–502`). Preview reads the same
693:    plan (`crates/crpg-sim/src/preview/mod.rs:342`). No new draw.
694: 2. **The damage walk.** The total is computed as today (`resolve.rs:244`), then the costs are spent
695:    (`:246`); then the entry's route (absent: health) is walked by Reading 4 on the target's
696:    pool balances, base int stats and health, each saturating at 0; then Reading 5's death rule.
697:    Draw order unchanged.
698: 3. **Triggers.** `leaves_reach`: a move of an opposed creature from within `reach` (horizontal,
699:    as `range`) of a live reactor to beyond it; the answer resolves with the mover at its last
700:    position within reach. `targeted`: an admitted use by an opposed creature whose target is the
701:    reactor, before its roll. Self-targets and allies trigger nothing.
702: 4. **The window.** Candidates are the live combatants that can use a matching ability and whose
703:    `requires` holds (T171a1 Run-time meaning 1) and whose costs are payable; at most one answer
704:    per reactor per trigger; per reactor, the first `auto` candidate in ruleset `abilities` order
705:    is taken unasked, else its `ask` candidates are offered together. Reactors are taken in one
706:    deterministic order F3 fixes (recommended: timeline order, ties by entity id). Silence takes
707:    the first offered candidate, in ruleset `abilities` order, whose `unanswered` is `use`; with none
708:    (absent is pass), the reactor passes. The answer targets the counterpart and runs as an ordinary use
709:    (admission, roll, damage, effect, costs), never ending a turn. Afterwards the pending action
710:    re-runs admission; F3 says what a refused one costs.
711: 5. **The choice operation** (L4, A1.1): proposed `combat.react`, actor the reactor, target
712:    `None`, parameter `ability` `ObjectRef` optional. Refused unless a window is asking that
713:    actor; with `ability` present, also unless that window offers it; with it absent, the actor passes. How the window waits in TB and in RT (ADR-0029 T7's due
714:    list is snapshotted, `rounds.rs:467–472`) is F3's declared timeline change (GD12).
715: 6. The user's three answers (D109, below) bind items 4 and 5: an ability with a `reaction` block is
716:    never listed as, or accepted as, an ordinary turn action, for a player or the AI; a ruleset whose
717:    abilities have no `reaction` block opens no window and plays exactly as today.
718: 7. **Nested reactions stay possible (D109).** The first version allows one level, but only one named
719:    limit may say so. F3 stores the open windows as an ordered list (at most one entry for now), never
720:    as a single optional slot; an answer runs through the ordinary use path, whose trigger check asks
721:    that limit before it opens a window; a window records its own pending action and counterpart, so an
722:    inner one could close and return to the outer. Raising the limit later must need no change to the
723:    shapes here, to `combat.react` or to the saved form of a window. F3's contract carries a test that an
724:    answer which matches another reaction's trigger opens no window, and that the limit alone is why.
```

D109 (`tasks/DECISIONS-D109.md:6–9`), verbatim:

```
1. **An unanswered reaction prompt:** each reaction's data says what happens, and it is skipped when the data says nothing.
2. **A reaction as an ordinary turn action:** no. Rulesets that use reactions write a separate ability (a sword attack and an opportunity attack are two).
3. **A reaction that sets off another reaction:** not yet, but the implementation must not block it. `tasks/T171a3.md`, "Seam for F3" item 7, says what that binds.
4. **The contract is approved** with these answers. Its schema parts still get the user's schema review.
```

The user decision on nested reactions is D109 answer 3 (`tasks/DECISIONS-D109.md:8`) with Seam item 7 (`tasks/T171a3.md:718–724`): the first version allows one level, and the shapes must not block a later raise of the limit.

Base status of the data half: T171a1 is merged (`crates/crpg-data/src/{equipment,condition,rest}.rs` exist); T171a2 and T171a3 are approved contracts (`tasks/T171a2.md:3`, `tasks/T171a3.md:3`) and are not in this base: `crates/crpg-data/src/damage.rs` and `reaction.rs` are absent (`ls crates/crpg-data/src` listing has no such files), and `crates/crpg-data/src/runnable.rs` has 43 rows with no N10–N17 (`grep -n "no run time offers or takes a reaction\|no run time routes damage\|no rule adds a target's stat\|no run time reads a damage entry" crates/crpg-data/src/runnable.rs` returns no line). The data half is `docs/reviews/F2-combat-extras-facts.md`; the other half of F3 is `docs/reviews/F3-records-facts.md`.

## One attack from intent to committed event, both modes

The one `CombatAction` vocabulary has three variants only: `UseAbility { actor, ability, target }`, `EndTurn`, `Stop` (`crates/crpg-sim/src/combat/definition.rs:1066–1088`). A combat action enters the history path as one of three built-in operations (`combat.use_ability`, `combat.end_turn`, `combat.stop`) through `CombatAction::to_operation` (`crates/crpg-sim/src/operation/builtins.rs:104–136`; ids `crates/crpg-sim/src/operation/mod.rs:43–48`; table `builtins.rs:193–240`).

1. **Intent / entry.** Host-side AI or host operation: `Host::host_action` → `run_host_action` reserves a host record, calls `enter_operation(OperationAuthority::Server, &action.to_operation())` and finishes through `complete_host_op` (`crates/crpg-server/src/host/ops.rs:63–95`; `crates/crpg-server/src/host/operation.rs:57–90`). A peer intent is resolved/validated in `crates/crpg-server/src/host/admission.rs:351–377` and reaches `enter_operation(OperationAuthority::Peer(..))` at `admission.rs:500–503`. `enter_operation` runs registry steps 1–2 (`registry.admit`, `registry.rs:196–202`), step 3 authority, then `HistoryWorld::apply_operation` (`operation.rs:57–90`; `crates/crpg-sim/src/operation/registry.rs:205–232`).
   - *Reaction point:* before entry, nothing is committed. A `targeted` trigger (Seam item 3, `tasks/T171a3.md:700–701`) would be observed here or at admission; today no trigger type exists (`grep -rnEi "reaction|opportunity|interrupt|riposte|overwatch" crates/crpg-sim/src crates/crpg-rules/src crates/crpg-ai/src` returns no line).
2. **Staged apply and validation.** `HistoryWorld::apply_operation` calls `apply_checked` (`crates/crpg-sim/src/history/apply.rs:186–214`), which calls `stage_entry`; the `Entry::Combat` arm calls `stage_combat` (`apply.rs:48–76`, `:138–158`). `stage_combat` runs `validate_action(world, action)` on the live world (`apply.rs:142`; `crates/crpg-sim/src/combat/plan.rs:252–254`), then (`apply.rs:143–144`) `perform_action_tracked` on one staged clone, which runs `validate_action` again (`crates/crpg-sim/src/combat/resolve.rs:59`). Admission is one function, `admit` (`plan.rs:270–445`), in pinned order: `NoEncounter` (`:280`), participant/live/dead checks (`:283–366`), turn/mode stage (`:367–384`), `UnknownAbility` (`:385–387`), `SelfTarget` (`:388–390`), per-pool affordability (`:391–437`), the derived-stat/stat-evaluation stage (`:441–443`), then the range stage (`:444`, `:452–473`). `validate_action` mutates nothing (`plan.rs:240–241`).
   - *Reaction point:* admission is read-only in both the live and staged clone; `stage_combat` has committed nothing to the live wrapper until step 7 (`apply.rs:157`, `:260–263`).
3. **Costs (checked, then spent after the roll).** `AbilityDefinition.costs: Vec<(ResourcePoolId, u32)>` (`definition.rs:474–475`). Affordability sums same-pool entries in template order with checked `u32` addition and first-failure order (`plan.rs:391–437`); the balance read is `pool_balance` (`crates/crpg-sim/src/combat/view.rs:42–51`). Spending happens in `resolve_use` after `crpg_rules::resolve` and `damage_for` returned: `spend_costs(world, actor, &entry.costs)` (`resolve.rs:246`, `:314–337`). It finds the primary pool or matching extra pool (`mod.rs:68–71`; `view.rs:56–66`).
   - *Reaction point:* at line 246 the roll and damage dice are already drawn; the pool balances are changed immediately in the staged clone (or live `World` in the free path) before damage lands. A reaction that stops or redirects the attack after this point would have to reverse or redo a spend (`resolve.rs:246`, `:315–337`).
4. **Target check and target view.** Admission checks target participant/liveness/deadness (`plan.rs:343–366`), non-self unless allowed (`plan.rs:388–390`), and range last (`plan.rs:444`, `:452–473`; a missing mover on either side is `OutOfRange` at `:465–467`; horizontal distance via `within_range`, `plan.rs:468`). `action_plan` builds `actor_view` and (unless self-targeted) `target_view` with tags and modifiers from `entity_view`/`ViewSource::combatant` (`plan.rs:92–121`; `view.rs:100–147`, `:178–211`). Defense is selected at `plan.rs:146–191` (`TargetStat` queries the target view at `:156–166` and becomes `Against::Stat { entity: target, .. }`; `Opposed` becomes a target roll at `:183–191`). `bonus_stats` are queried on the actor (`plan.rs:192–197`); `Opposed`'s `bonus_stats` are queried on the target (`plan.rs:198–203`); synthetic roll modifiers append to actor/target modifier lists (`plan.rs:204–213`). `resolve_use` interns a `TargetStat` defense stat into `world.interners_mut()` before planning (`resolve.rs:174–176`) and builds the plan on a scratch interner (`resolve.rs:177–180`).
   - *Reaction point:* the target's stats and modifiers are fully available in `action_plan` before any roll (`plan.rs:106–145`, `:156–166`, `:192–213`). Target-side stats on the actor's roll (`target_bonus_stats`) are not in this base: `AbilityDefinition` has only `bonus_stats` on the actor (`definition.rs:494–497`; T171a3 Reading 1/Seam item 1, `tasks/T171a3.md:690–693`). The `TargetStat` intern at `resolve.rs:174–176` is a world write before the roll in the direct path.
5. **The roll.** `resolve_use` builds `ResolutionRequest` (`resolve.rs:191–203`): `RollRequest { actor, RollSpec::Dice(entry.dice), bonus_target: roll_tag, natural_die: entry.natural_die, stream: "combat.roll", tags: {} }` (`definition.rs:27` `COMBAT_ROLL_STREAM`), `target: Some(target)`, `against`, and the table id; self-target uses one `QueryContext` (`resolve.rs:204–219`), otherwise actor and target contexts (`:220–242`). `crpg_rules::resolve` (`crates/crpg-rules/src/resolution.rs:480–720`) validates table/entities/shapes (`:485–519`), validates each unique participant context once in ascending entity order (`:520–541`), builds tag unions (`:546–560`), preflights `Dc`/`Stat` defences before any draw (`:563–611`), clones the RNG (`:614`), draws actor dice (`:616–630`), folds actor roll modifiers (`:637–645`), draws and folds opposing dice (`:647–692`), computes `margin = actor_total − against_value` (`:703`), selects the outcome via `OutcomeTable::evaluate` (`:704`, `:197–222`), and commits the staged RNG only when at least one roll happened (`:705–707`).
   - *Reaction point:* before line 218/241 nothing is drawn or committed except the `TargetStat` intern; `resolve` itself mutates only the RNG stream at `:705–707`. The `targeted` "before its roll" point is here (`resolve.rs:191–218`), with no hook emission (`resolution.rs:12–14`).
6. **Damage number.** `damage_for` (`resolve.rs:293–312`) takes the first flat entry for the outcome (`:298–303`), then the first matching damage-dice expression, evaluates it on `COMBAT_ROLL_STREAM` (`:304–309`), adds flat + rolled in `i64` and clamps once into `0..=u32::MAX` (`:310–311`). No damage type, resistance, route, pool or stat selection exists (`definition.rs:472–473`, `:498–501`).
   - *Reaction point:* after `resolve` returned and before/at `damage_for` (`resolve.rs:243–244`): the combat RNG stream has advanced (`resolution.rs:705–707`) and will advance again if damage dice exist (`resolve.rs:307–309`); no cost, health, effect or event has changed yet.
7. **Damage lands on health only.** `resolve.rs:247–261`: when `damage > 0`, `target_state.health = target_state.health.saturating_sub(damage)` (`:252`); if it reaches `0`, `dead = true` (`:253–255`). Target pools and attributes are untouched (`Combatant` fields `mod.rs:61–94`).
   - *Reaction point:* after line 246 the costs are already spent; after line 252 health is changed; at `:253–255` `dead` is set; at `:262–267` `Died` is pushed. No route walk exists between `:246` and `:247` (Seam item 2, `tasks/T171a3.md:694–697`).
8. **Defeat and turn advance.** `SimEvent::Died { entity }` is pushed exactly once on the positive-to-zero transition (`resolve.rs:262–267`; `SimEvent` has only `Spawned`, `Despawned`, `Died`, `crates/crpg-sim/src/event.rs:23–49`). `resolve_use` returns `ActionOutcome { actor, target, ability, roll, margin, outcome, damage, target_died }` (`resolve.rs:278–290`; type `definition.rs:1092–1110`). `perform_action_tracked` removes dead combatants from the timeline (`resolve.rs:114–122`), asks `opposition_stands` (`:123`; `definition.rs:333–347`), and branches: no opposition → pop actor if present, `set_terminal`, record `encounter_ended` (`:126–132`; `rounds.rs:249–256`); actor died → `advance_tracked` (`:133–134`); `ends_turn` → `end_turn` + `advance_tracked` (`:135–138`); otherwise keep the same active head (`:139–147`). `advance_tracked` (`rounds.rs:144–242`) flushes `pending_joins`, then either advances time/round (`tb_round_start`, `rounds.rs:72–125`; T139/RT switch at `:164–193`) or picks the next timeline head with a `TurnStart` refresh (`rounds.rs:204–231`; refresh at `:212–221`).
   - *Reaction point:* at this step costs, health, dead, the `Died` event and (on a turn-advancing action) the turn refresh are all already applied; the only transaction boundary left is the staged clone commit (`apply.rs:206–208`; `world.rs:819–896`).
9. **Effect.** On `Success`/`CriticalSuccess` (`resolve.rs:268–276`) the optional `entry.effect` is attached by `attach_effect` (`resolve.rs:340–372`): holder is actor for `Slf`, target for `Target` (`:351–354`); `expires_round = round + duration_rounds` (`:355`); an existing attachment is refreshed, otherwise pushed and sorted by effect id (`:359–370`). Effect definitions carry `duration_rounds` and `grants` (`definition.rs:430–446`); attached effects expire at round starts (`rounds.rs:86–88`, `:338–340`) and are suspended/stripped on exit by `EffectsOnExit` (`entry.rs:86–103`; `definition.rs:943–951`).
   - *Reaction point:* at `resolve.rs:268–276` roll, cost, damage and death are done; the effect is attached in the staged world; no journal entry yet.
10. **Events and history record.** In `stage_combat`, the staged world's drained legacy events are translated and prefixed by `ActionResolved` (`apply.rs:148–156`): `HistoryEvent::ActionResolved { actor, target, ability, outcome, damage }` (`crates/crpg-sim/src/history/event.rs:43–57`), built by `resolved_event` (`crates/crpg-sim/src/history.rs:152–160`) with every drained `SimEvent` translated one-for-one (`history.rs:143–149`), then `push_transition` appends `ModeChanged`, `RoundStarted`, `TurnStarted` or `EncounterEnded` (`apply.rs:156`; `history.rs:164–198`). `commit` (`crates/crpg-sim/src/history/world.rs:819–896`) validates strings (`:825–844`), sequence/event/byte bounds (`:845–874`), upgrades the wrapper version (`:875–891`) and appends envelopes assigning tick and sequence (`:860–874`, `:892–895`). `HistoryEvent` is the closed vocabulary (`event.rs:26–122`); `ActionResolved.damage` is `outcome.damage`, the clamped flat-plus-dice total (`history.rs:158`; `resolve.rs:288`, `:293–312`); the field doc calls it "reported flat damage" (`event.rs:54–56`). `HistoryWorld` wraps `version, world, acknowledged, next_seq, pending` (`history.rs:103–116`); `history_hash` is BLAKE3 over the whole wrapper JSON (`history.rs:128–140`).
    - *Reaction point:* the journal entry is created at `commit`; before `apply_checked` reaches `commit` (`apply.rs:206–208`) the live wrapper is untouched. Once `commit` returns, the attack is in the journal and therefore in `history_hash` and in pages' event range.
11. **Real-time mode, step by step.** Validation is the same `validate_action` (`plan.rs:270–445`) except the turn stage: in RT `UseAbility` and `Stop` use the terminal gate (`opposition_stands`; `plan.rs:296–309`, `:376–383`), `EndTurn` is `WrongMode` (`:324–328`). An accepted RT `UseAbility` only stores `StandingOrder { ability, target, repeat }` on the combatant and returns `Ok(None)` (`resolve.rs:89–106`; type `definition.rs:66–74`); it spends nothing and draws nothing (`resolve.rs:91–92`). `tick` runs, in order, `encounter_clock_system` (stage 2), `wait_system`, `timeline_system` (stage 3) and `movement_system` (stage 4) (`crates/crpg-sim/src/tick.rs:64–73`). `clock_stage` advances `elapsed`, delivers `OnTick` refreshes and at `round_ticks` boundaries applies a pending mode or runs `rt_round_start` (`rounds.rs:410–444`; `:320–347`). `execution_stage` snapshots every due timeline entity at or below `elapsed` in ascending `(key, EntityId)` order *before acting* (`rounds.rs:467–472`), validates each order (`:491–505`; a failed non-range order is cleared with `TickEvent::OrderEnded`, `:496–503`; an `OutOfRange` order stays due, `:495`), resolves through the same `resolve_use` (`:513`), pushes `TickEvent::Resolved` (`:514`), removes dead / clears dead orders (`:515–528`), and re-keys a surviving actor at `elapsed + recovery` (clearing a non-repeat order, `:529–546`). `HistoryWorld::tick` stages a clone and journals `ModeChanged`/`RoundStarted`/`TurnStarted`, then each `ActionResolved` with its `Died` in order, `OrderEnded`, and `EncounterEnded` (`history/world.rs:493–535`). Stage 4 `movement_system` advances `Mover.route` by speed in ascending entity id and emits `MovementFact::Arrived`/`Cancelled` only, never a history event (`movement.rs:152–174`, `:981–1009`; `history/world.rs:489–493`).
    - *Reaction point:* the RT due list is snapshotted at `rounds.rs:467–472`; a window opened inside `resolve_use` at `:513` cannot insert an answer into that pass. There is no pause/interrupt point inside `resolve_use`; the only waiting state is the stored order (`Combatant.order`, `mod.rs:75–77`) and a due `OutOfRange` order (`rounds.rs:495`). Seam item 5 names this snapshot explicitly (`tasks/T171a3.md:713–714`).
12. **Pages.** A bound host runs a page pass for a committed operation's journal range: host action/tick tail `complete_host_op` runs `run_page_pass_range` before its host record (`crates/crpg-server/src/host/ops.rs:224–256`); a peer command's `commit_accepted` reads page events before acknowledgement and runs the pass after its tail (`crates/crpg-server/src/host/accept.rs:36–76`). The pass converts only `HistoryEvent::Died` payloads to `ScriptEvent` (`crates/crpg-server/src/host/pages.rs:47–62`); `HistoryWorld::run_script` runs the interpreter on a staged clone and commits script state only (`pages.rs:85–117`; `crates/crpg-sim/src/campaign.rs:308–350`). An attack can therefore run death pages, not a targeted/reaction page (`pages.rs:56–61`).
    - *Reaction point:* `HistoryEvent::ActionResolved` is not a page event; only `Died` (and a tick's due continuations, `pages.rs:93–95`) reach pages today.

## Can the simulation stop half-way?

**Where an action is applied atomically.**

- The authoritative mutation path is one staged clone plus one commit. `HistoryWorld::apply_operation` runs registry steps 1–2, then `apply_checked` stages and commits (`crates/crpg-sim/src/history/apply.rs:186–214`); `apply_checked` never publishes the staged world or campaign state before `commit` succeeds (`apply.rs:205–213`). `commit` validates and is the only writer of the wrapper: version, world, pending, next_seq (`crates/crpg-sim/src/history/world.rs:819–896`). A refusal leaves the wrapper byte-identical (`apply.rs:183–185`).
- `stage_entry` clones the world and campaign, runs a handler through `OperationContext`, refuses on exhausted unit budget, checks undeclared stores in `Store::ALL` order, then builds the `Operation` event plus drained legacy events (`apply.rs:48–129`). `stage_combat` is the combat arm: step 4 `validate_action` on the live world, step 5 `perform_action_tracked` on one clone, step 6 `undeclared_change` against `COMBAT_CHANGES`, events `ActionResolved` + drained legacy + transition (`apply.rs:138–158`).
- `HistoryWorld::perform_action` is `apply_combat`, which stages, commits, and journals no `Operation` envelope (`apply.rs:248–265`; `world.rs:668–682`). The free `perform_action` → `perform_action_tracked` validates first and mutates directly, with no clone rollback after line 59 (`crates/crpg-sim/src/combat/resolve.rs:41–59`).
- `Campaign::apply_operation` runs the area's `apply_checked` with campaign state staged, published only after the area commit (`crates/crpg-sim/src/campaign.rs:371–392`; `apply.rs:205–213`). `area.travel` preflights read-only, commits `Operation` to a clone of the source and transfers on clones, publishing both only if both succeed (`apply.rs:221–246`; `campaign.rs:396–425`).
- Page batches: `StagedState::apply_operation` performs steps 1–2 and 4–6 per call and records events/declared stores; a refusal latches the batch; `Campaign::run_script` commits once through `commit_page_batch` or leaves everything unchanged (`campaign.rs:308–350`, `:444–451`, `:563–611`; `world.rs:345–380`).
- `HistoryWorld::tick` stages a clone and commits the tick's events (`world.rs:493–535`); `HistoryWorld::perform_move` stages and commits `Moved` (`world.rs:129–152`); `HistoryWorld::start_encounter*`, `join_encounter`, `leave_encounter`, `despawn`, `end_encounter`, `request_mode` each stage a clone and commit (`world.rs:541–606`, `:613–630`, `:639–656`, `:460–473`, `:688–703`, `:710–725`). The free `perform_move` validates first then spends, sets position, clears route and rewrites the mirror (`crates/crpg-sim/src/movement.rs:893–935`). `start_encounter_with_members_tracked` runs every check before publication (`crates/crpg-sim/src/combat/start.rs:152–230` doc; publication is the first draw at `:870–945`) and `join_encounter` validates J1–J11 before its one draw, which is its first mutation (`crates/crpg-sim/src/combat/entry.rs:124–229`).
- `resolve_use` itself is one synchronous function: plan, resolve, damage, spend, damage application, `Died`, effect (`resolve.rs:162–291`); there is no interrupt/callback between roll, cost and damage (`resolve.rs:241–276`).

**Staged or pending state that survives a tick today.**

- `Combatant.order: Option<StandingOrder>` (RT only, skipped when absent): `crates/crpg-sim/src/combat/mod.rs:75–77`; type `definition.rs:66–74`; set on an accepted RT `UseAbility` (`resolve.rs:89–106`); cleared by `Stop` (`resolve.rs:61–68`), by `switch_to_turn_based` (`rounds.rs:373–383`), by a dead/cleared order (`rounds.rs:515–528`), by a non-repeat execution (`rounds.rs:539–545`); executed in `execution_stage` (`rounds.rs:483–546`); load rules L5 pin it (`crates/crpg-sim/tests/rt_persistence.rs:242–315`; `world.rs:897–926`).
- `CombatState.pending_mode: Option<EncounterMode>`: field `definition.rs:986–988`; `request_mode` sets/replaces/clears it and never switches immediately (`rounds.rs:279–289`); applied at a TB rollover (`rounds.rs:185–192`) or RT round boundary (`rounds.rs:431–443`); load rejects it without a clock or equal to the current mode (`world.rs:832–836`, `:865–868`).
- `CombatState.pending_joins: Vec<EntityId>`: field `definition.rs:992–995`; pushed when a TB round-0 joiner has `join_after_active` and sorts after the head (`entry.rs:253–260`); flushed at the start of `advance_tracked` (`rounds.rs:148–162`); cleared by `set_terminal` (`rounds.rs:249–256`); load rules Q1–Q5 at `world.rs:784–819`.
- `CombatState.clock: Option<EncounterClock>` (`elapsed`/`round_ticks`): type `definition.rs:57–63`, field `:983–985`; advanced by `clock_stage` (`rounds.rs:410–426`), by a TB rollover of an RT-capable encounter (`rounds.rs:173–185`); the clock freezes at `RT_CLOCK_MAX` (`rounds.rs:394–403`); load rules L1–L3 at `world.rs:820–864`.
- `Combatant.attached: Vec<AttachedEffect>` (`effect` + `expires_round`): field `mod.rs:72–74`; type `definition.rs:161–168`; kept only while `expires_round > round` at TB and RT round starts (`rounds.rs:86–88`, `:338–340`), view excludes expired attachments (`view.rs:121–127`), exit suspend/strip (`entry.rs:86–103`).
- `Mover.route: Option<ActiveRoute>`: `crates/crpg-sim/src/movement.rs:106–123`, `:177–181`; survives across ticks and is walked one tick of speed per stage-4 tick (`movement.rs:940–993`, `:981–1009`); only stage 4 writes a mover's `Transform` mirror (`movement.rs:981–1009`).
- `World.continuations` (`ScriptContinuation { graph, node, remaining }`, `crates/crpg-sim/src/continuation.rs:21–30`): tick stage 2 counts wait remaining down (`tick.rs:67–68`), state persists across ticks and in saves.
- The staged states (`StagedState`, `StagedEntry`, `OperationContext`, `HistoryWorld` staging clones) live only inside one call/closure and do not survive a tick (`campaign.rs:444–451`, `apply.rs:37–43`, `context.rs:133–141`); host `Approach`, lane move state, `AiTurn`, `engaged`, `pages`/`page_runs` are host state, never saved (`crates/crpg-server/src/host.rs:1063–1120`, comments `:1104–1119`).

**How pause works in real-time mode, and what does not.**

- The simulation has no pause state: `EncounterMode` is only `TurnBased`/`RealTime` (`definition.rs:41–50`), `rt_running` checks mode, clock below `RT_CLOCK_MAX` and `opposition_stands` only (`rounds.rs:392–403`). Calling `tick` advances the RT clock and due orders (`rounds.rs:410–553`; `tick.rs:64–73`).
- Pause is host state on `Host.paused: Option<PauseReason>` (`crates/crpg-server/src/host.rs:1098–1100`). `Host::pause` sets `PauseReason::Operator` and freezes the armed turn timer (`crates/crpg-server/src/host/pacing.rs:58–71`, `:159–183`); `Host::unpause` clears and resumes the timer (`pacing.rs:73–87`); the pause/timer/settings fields are host fields and are absent from the saved `HistoryWorld` wrapper (`host.rs:1098–1101`; `crates/crpg-sim/src/history.rs:103–116`). `Host::advance(now_ms)` runs the move window and approach step, skips timer expiry and skips `self.tick()` while paused, returning `AdvanceReport { ticked: false, paused, .. }` (`pacing.rs:99–139`). `Host::tick()` itself ignores pause and ticks anyway (`crates/crpg-server/src/host/ops.rs:33–49`); the loop's one cycle calls intake, AI, advance, deliver and retire with no pause read (`crates/crpg-server/src/run.rs:280–289`).

**How a pending decision would be saved, replayed and hashed (facts only; no such state exists today).**

- No pending-decision/reaction type exists: `grep -rnEi "reaction|opportunity|interrupt|riposte|overwatch" crates/crpg-sim/src crates/crpg-rules/src crates/crpg-ai/src` returns no line; `CombatState` holds only `definition, round, active, mode, clock, pending_mode, lifecycle, pending_joins` (`definition.rs:973–996`); `Combatant` holds only `placement, initiative, attributes, health, max_health, dead, action_pool, extra_pools, attached, order, tags, fixed, entered, faction` (`mod.rs:61–94`).
- If such state sits in `World`/`CombatState`/`Combatant`, it is serialized and hashed automatically: `state_hash` is BLAKE3 over `serde_json::to_vec(world)` with no exclusions (`crates/crpg-sim/src/hash.rs:37–48`; World fields `world.rs:72–127`); `HistoryWorld` serializes `version, world, acknowledged, next_seq, pending` in order (`history.rs:103–116`) and `history_hash` hashes the whole wrapper JSON (`history.rs:128–140`); `campaign_hash` hashes the state frame and each area wrapper JSON (`campaign.rs:662–686`). `World` load validates coherence including the combat block (`world.rs:169–980`, especially pending joins/mode/orders at `:784–926`); the history wrapper decoder enforces exact keys, accepts versions 1–4 and refuses unknown versions (`history/de.rs:1048–1180`); `CombatState` uses field-level serde defaults/skips for later fields (`definition.rs:981–995`). T171a3's Seam states the authority hash and goldens of any fight that opens a window move (`tasks/T171a3.md:685–688`).
- Replay: testkit `Replay` is `seed, total_ticks, inputs { tick, payload }` (`crates/crpg-testkit/src/replay.rs:86–123`); `play_replay` builds `World::new(seed)`, applies inputs before the named tick in file order, calls `tick`, and pushes `state_hash` after every tick (`replay.rs:374–396`). The history journal replays an operation by re-running its handler from `HistoryEvent::Operation` fields, never from stored output (`crates/crpg-sim/src/history/event.rs:109–121`); combat built-ins journal no `Operation` envelope (`apply.rs:248–255`), and `HistoryEvent` has no reaction/window variant (`event.rs:26–122`). A pending decision that changes between ticks without an input or journaled event would therefore not be reconstructible from today's replay inputs unless its answer is itself scheduled as an input or deterministically derived from hashed state, and any new state changes every subsequent `state_hash` in a replay/golden (`replay.rs:394`; `crates/crpg-testkit/tests/combat_replay.rs:1015`).
- `HistoryEvent` additions need a version decision: `HISTORY_VERSION` is 4 (`history.rs:67`), `commit` upgrades on `is_v4`/`is_v3`/clock or `is_v2` (`world.rs:875–891`), predicates `event.rs:124–146`, decoder arm table `history/de.rs:917–1044`, version floors `de.rs:1139–1180`; ten tests pin `HISTORY_VERSION == 4` and seven pin the unknown-version refusal (list in Compatibility).

## The reaction pool and refresh

**Pool shapes, authored and runtime.**

- Authored data at base: `RefreshWire` (`crates/crpg-data/src/combat.rs:190–201`), `ActionPoolTemplate` (`:220–228`), `AbilityCost` (`:260–267`), `Ruleset.pools` (`:399`, `:423`), `Ability.extra_costs` (`:687`, `:712`), `Ability.cost` (`combat.rs:710`). Converted to runtime `RefreshTrigger` (`crates/crpg-rules/src/resource.rs:38–51`) and `PoolTemplate { id, max, refresh }` (`crates/crpg-sim/src/combat/definition.rs:448–457`) at `crates/crpg-sim/src/combat/convert.rs:33–47`; `Ruleset` pools validate nonempty in data. There is no reaction-named pool, trigger, cost or field at base: `grep -rnEi "reaction" crates/crpg-data/src/combat.rs` returns no line, and `Ability` has only `cost` and `extra_costs` (`crates/crpg-data/src/combat.rs:687–745`). T171a3 Reading 9 (`tasks/T171a3.md:112–117`) uses ordinary pools: "one reaction per round" is a pool with `max 1, on_round_start` spent by `extra_costs`; Example (i) declares pool `U70` max 1 on_round_start (`tasks/T171a3.md:359–361`) and both abilities list it in `extra_costs` (`:370`, `:377`).
- Runtime pool instance: `ResourcePool { id, max, current, refresh, refill }` (`crates/crpg-rules/src/resource.rs:79–87`); `new`/`with_refill` (`:96–140`), `spend` refuses overdraw without mutation (`:184–193`), `refresh` (`:206–229`), `set_max` clamps current and never raises it (`:238–245`). Serialized as `{id,max,current,refresh[,refill]}` (`:248–266`) and validated on decode (`:269–301`). `set_max` has no caller in `crpg-sim` or `crpg-rules` beyond its definition and tests (`grep -rn "set_max" crates/crpg-sim/src crates/crpg-rules/src` returns only `resource.rs:238`).
- Per-combatant: `Combatant.action_pool` (primary) and `extra_pools` in template order (`crates/crpg-sim/src/combat/mod.rs:68–71`); `pool_balance` and `spend_pool` check primary by id then extras (`view.rs:42–66`). `AbilityDefinition.costs` is built primary first, then `extra_costs` sorted by template index, each amount `1..=max` (`start.rs:396–420`).

**Initialisation, earning and spending.**

- Creature records: `register_creature` builds every template pool at `current = max` (`crates/crpg-sim/src/creature.rs:208–221`) and stores them in `CreatureState.pools` (`creature.rs:55–57`); pools are refreshed only on `rest.take` (`operation/context.rs:243–259`).
- Combat start: spawned participants get pools at `max` from templates (`combat/start.rs:965–990`); entrant members/records keep their record pool balances (`combat/entry.rs:45–70`); on exit `exit_record` writes the pools back to the record (`entry.rs:107–121`). This is the "pools live between fights" fact T171a3 Reading 7 cites (`tasks/T171a3.md:98–108`).
- Acceptance of a TB `UseAbility` requires every pool's summed cost ≤ balance, in template order, checked `u32` (`plan.rs:391–437`); spending occurs after resolution/damage dice and before damage lands (`resolve.rs:244–246`, `:314–337`); a failed outcome still spends because resolution happens for every accepted use (`resolve.rs:107`, `:244–246`). RT `UseAbility` admission checks the same affordability (`plan.rs:391–437` via `validate_action` at `rounds.rs:491`) and spends only when the due order executes (`rounds.rs:513` -> `resolve_use`).
- TB movement spends the movement pool via `spend_pool` (`movement.rs:893–935`); RT movement stage 4 touches no pool, timeline, order, RNG or event (`movement.rs:975–1009`).

**Refresh events and who delivers them.**

- `RefreshTrigger` is `OnTurnStart`, `OnRoundStart`, `OnRest(RestId)`, `OnTick(period)`, `Never` (`resource.rs:38–51`); `RefreshEvent` is `TurnStart`, `RoundStart`, `Rest(RestId)`, `Tick(Tick)` (`resource.rs:61–72`); matching is exact for turn/round/rest, tick matches `count > 0 && count % period == 0`, `Never` matches nothing (`resource.rs:206–216`); a full-refill pool resets to `max`, a refill-amount pool adds `n` capped at `max` (`:220–228`).
- TB start: only the initial head receives `TurnStart` on primary and extra pools (`start.rs:1029–1043`); RT start refreshes no pool (`start.rs:1033–1043` runs only when `active` is `Some`, and RT `active` is `None`, `:1029–1032`).
- TB rollover `tb_round_start`: every alive combatant gets `RoundStart` on all pools (`rounds.rs:78–84`), expired attachments drop (`:86–88`), all alive re-enter the timeline (`:89–97`), the head gets `TurnStart` on all pools (`:104–113`).
- TB next head in `advance_tracked`: the new head gets `TurnStart` on primary and extra pools (`rounds.rs:212–221`).
- RT round start `rt_round_start`: every alive combatant in ascending `EntityId` gets `RoundStart` then `TurnStart` on all pools (`rounds.rs:320–337`); attachments expire (`:338–340`).
- RT tick refresh: `clock_stage` advances the clock and calls `deliver_clock_advance(old, new)` (`rounds.rs:410–427`), which walks alive ids ascending, primary then extras, and for each `OnTick(period)` pool with `period != 0` and `new/period > old/period` delivers `RefreshEvent::Tick(Tick::new(new - new % period))` once (`rounds.rs:291–313`). A TB rollover of an RT-capable encounter also advances the clock by `round_ticks` and delivers the same crossing (`rounds.rs:166–186`).
- Rest: `rest.take` precondition refuses inside any encounter and with no record (`builtins.rs:141–149`), then runs `OperationContext::refresh_record_pools(actor, RefreshEvent::Rest(RestId))` (`builtins.rs:151–161`), one unit, every record pool in order, one `pool.refresh(event)` each, counting changed balances (`context.rs:237–259`). At base `rest.take` does nothing else: no recovery, no clock, no effect removal (builtins.rs:151–161; T171a1's rest kinds are data only, `crates/crpg-data/src/rest.rs:1–6`; `grep -rn "RecoveryWire\|recovers" crates/crpg-sim/src` returns no line). T171a3's new `not_executed` rows N14–N17 are not in this base (`runnable.rs` has 43 rows, see section 9).
- The adjacent `not_executed` row `/pools/*/refresh/type` for `on_rest` has owner `F0i`, not F3 (`crates/crpg-data/src/runnable.rs:201–207`).

## Damage today

**From the damage number to the stat it lands on.**

- `damage_for` (`crates/crpg-sim/src/combat/resolve.rs:293–312`): first flat `(outcome, amount)` entry for the outcome, or 0 (`:298–303`); then the first `(outcome, DiceExpr)` in `entry.damage_dice` (`:304`), evaluated on `COMBAT_ROLL_STREAM` (`:307–309`); sum in `i64` and clamp once into `0..=u32::MAX` (`:310–311`). `AbilityDefinition.damage` (`definition.rs:472–473`) and `damage_dice` (`:498–501`) are built from authored entries at start (`start.rs:611–617`, `:436–467`, `:638`). There is no damage type, resistance, route, layer, or per-pool/per-stat target in the runtime shape.
- `resolve_use` (`resolve.rs:162–291`): `resolve` (`:218` or `:241`), `damage_for` (`:244`), `spend_costs` (`:246`), then if `damage > 0`: `target_state.health = target_state.health.saturating_sub(damage)` (`:252`); if health becomes `0`, `dead = true` (`:253–255`). No other pool or stat receives damage.
- `Combatant` stores `health: u32`, `max_health: u32`, `dead: bool` (`crates/crpg-sim/src/combat/mod.rs:65–67`); getters `health`, `max_health`, `dead` (`mod.rs:111–124`). `CreatureState` stores `health`, `max_health`, pools and `dead()` as `health == 0` (`crates/crpg-sim/src/creature.rs:55–57`, `:89–102`).
- Writes: `resolve.rs:252` (damage); `start.rs:803` (`member.health = record.health` for a record entrant); struct construction copies prefab/record health into `Combatant.health`/`max_health` and `CreatureState.health`/`max_health` (`start.rs:855`, `:989–990`; `entry.rs:33–70`, `:110–121`; `creature.rs:230–231`). Search `grep -rn "\.health\s*=" crates/crpg-sim/src` returns `resolve.rs:252` and `start.rs:803` only.

**Defeat and death.**

- `SimEvent::Died { entity }` is pushed exactly once when a positive health reaches zero (`resolve.rs:247–267`; `crates/crpg-sim/src/event.rs:23–45`); translation to `HistoryEvent::Died` is one-for-one (`history.rs:143–149`). The entity stays live; only scheduling is removed: dead combatants are removed from the timeline after resolution (`resolve.rs:114–122`), skipped in round refreshes/re-adds (`rounds.rs:79–80`, `:89–94`), skipped in RT execution (`rounds.rs:480–482`, `:515–528`), and `opposition_stands` counts only living combatants' sides (`definition.rs:333–347`).
- `perform_action_tracked` then chooses the branch (`resolve.rs:123–147`): no opposition → pop actor if still scheduled, `set_terminal` clears `active` and `pending_joins`, records `encounter_ended` (`:126–132`; `rounds.rs:249–256`); actor died → `advance_tracked` (`:133–134`); `ends_turn` → `end_turn` + `advance_tracked` (`:135–138`); else active stays the actor (`:139–147`). In RT, `execution_stage` ends the pass with `EncounterEnded` when `opposition_stands` turns false (`rounds.rs:548–552`); dead actors clear orders (`rounds.rs:515–528`).
- Dead records/logic: a dead record is `health == 0` (`creature.rs:99–102`); start treats a dead record as `Source::Skip`, and all-Skip with no members is `NoEntrants` (`start.rs:794–800`, `:860–861`); join refuses a dead record at J7 (`entry.rs:170–172`); leave refuses a dead combatant at V4 (`entry.rs:308–310`); actions refuse a dead actor/target (`plan.rs:361–366`). Release writes every entering combatant (dead included) to records (`end_encounter` `rounds.rs:582–594`; `exit_record` `entry.rs:76–122`); `ParticipantResult` keeps `health` and `dead` (`definition.rs:1042–1051`). Pages receive only `HistoryEvent::Died` (`crates/crpg-server/src/host/pages.rs:47–62`).

**Every reader of the health stat.**

- Prefab/record reading: `read_creature_stats` reads the declared `health_stat` as a positive `u32` into `CreatureStats.health` and excludes it from attributes (`convert.rs:65–127`, health at `:100–111`); `registration` writes it into `CreatureState.health/max_health` (`creature.rs:180–185`, `:230–231`).
- Combat views: `base_block` inserts the current health as the health stat's `Int` base (`convert.rs:310–333`); `int_definitions` interns the health stat as the first plain `Int` definition (`convert.rs:275–308`); `entity_view` uses `ViewSource.health` (`view.rs:178–211`); `ViewSource::combatant` copies `combatant.health` (`view.rs:115–135`); `ViewSource::record` copies `record.health` (`view.rs:139–146`). `action_plan` builds both views and can query the health stat through `query_int` (`plan.rs:70–121`, `:146–203`; `convert.rs:337–349`). `rules_view.rs` builds the record view with `record.health` (`rules_view.rs:93–121`), declares the health stat readable (`:118–120`) and `RulesView::int` returns it (`:37–56`).
- Start/entry: `start.rs` reads prefab health into `Pending` (`:233–258`), into the `Combatant` (`:989–990`), and reads record health for entrants and members (`:803`, `:855`, `:873–889`, `:918–919`, `:1121–1122`); `derived_failure` / `check_stats_and_tags` evaluate derived stats on a block built from record health (`:1077–1130`, `:1171–1186`). `join_encounter` reads `record.health` for the initiative bonus block (`entry.rs:195–228`). `enter_combatant`/`exit_record` copy health and max_health (`entry.rs:33–70`, `:107–121`).
- Reports/replication: `EncounterSummary` participants report `combatant.health()`/`dead()` (`rounds.rs:565–581`); server replication reads `combatant.health()` and `max_health()` (`crates/crpg-server/src/host/peer_view.rs:146–151`, `:225–226`; `crates/crpg-server/src/host_v3.rs:403–407`); `crpg-game` compile validates the health stat positive (`crates/crpg-game/src/compile.rs:352`).

**Healing.**

- No healing exists in `crpg-sim` or `crpg-rules`: `grep -rnE "\bheal\b|\bHeal\b|recover|Recovery" crates/crpg-sim/src crates/crpg-rules/src --include=*.rs` finds no health-raising function (the only `\bhealth =` assignment is the damage line `resolve.rs:252`; `recovery_ticks` is an RT order cooldown field, `definition.rs:486–489`). `rest.take` only refreshes pools (`builtins.rs:151–161`; `context.rs:243–259`). T171a1's `RestKindWire.recovers` data shape exists (`crates/crpg-data/src/rest.rs:41–44`, `RecoveryWire` `:58–70`, `RecoveryTargetWire::{Pool, Stat}` `:71–81`, `RecoveryAmountWire::{Fixed, Stat}` `:83–93`) but no sim code reads it (`grep -rn "recover" crates/crpg-sim/src` returns no line).

## The roll today

**The one function that rolls and compares.**

- `crpg_rules::resolve(request: &ResolutionRequest, context: &ResolutionContext<'_>, rng: &mut DeterministicRng) -> Result<ResolutionResult, RulesError>` at `crates/crpg-rules/src/resolution.rs:480–720`. Inputs: `ResolutionRequest { roll: RollRequest, target: Option<EntityId>, against: Against, outcome_table: OutcomeTableId }` (`resolution.rs:327–338`); `RollRequest { actor, roll: RollSpec::{None, Dice(DiceExpr)}, bonus_target: RollTag, natural_die: Option<u32>, stream: String, tags: TagSet }` (`:279–299`); `Against::{Dc{value,owner,modifier_target}, Stat{entity,stat,modifier_target}, Opposed(RollRequest)}` (`:301–324`); `ResolutionContext { pipeline: &ModifierPipeline, entities: &BTreeMap<EntityId, QueryContext>, outcome_table: &OutcomeTable }` (`:340–350`); `QueryContext { entity, stats: &StatBlock, tags: &TagSet, modifiers: &[Modifier] }` (`crates/crpg-rules/src/modifier.rs:145–158`). Output `ResolutionResult { actor: ResolvedRoll, against: AgainstBreakdown, against_value, margin, decision }` (`resolution.rs:352–395`).
- Evaluation order: table identity (`:485–490`); actor, optional target and defender existence (`:491–515`); roll shapes (`:516–519`); each unique participant context validated once in ascending entity order (`:520–541`); tag unions (`:546–560`); `Dc`/`Stat` preflight with traces reused (`:563–611`); clone RNG (`:614`); actor dice draw (`:616–630`); actor roll fold (`:637–645`); opposed dice draw and fold (`:647–692`); `margin = actor_total − against_value` in `i64` (`:703`); `OutcomeTable::evaluate(margin, natural)` (`:704`; table select `:189–222`); commit the staged RNG only if a roll happened (`:705–707`). `resolve` emits no hooks and mutates nothing but the RNG (`resolution.rs:12–14`; `crates/crpg-rules/src/hooks.rs:11–12`).

**Where target stats are, and are not, available.**

- In an encounter `action_plan` builds `actor_view` and `target_view` from `entity_view`/`ViewSource::combatant` and passes each as its own `QueryContext` (`crates/crpg-sim/src/combat/plan.rs:92–145`; `view.rs:100–147`, `:178–211`). Target statistics are queried for `AbilityDefense::TargetStat` (`plan.rs:156–166`, becoming `Against::Stat { entity: target, .. }`), `Opposed` bonus stats (`:80–83`, `:198–203`), `Dc` owner modifiers (`:147–154`, `:167–171`), and `Opposed` draws its own target roll (`:183–191`). The actor's `bonus_stats` are queried on the actor only (`:192–197`) and become synthetic `Roll` `Add` modifiers on the actor view (`:204–205`; `view.rs:231–260`).
- Inside `resolve`, target stats exist only through the borrowed `entities` map: `Against::Stat` queries `entity`'s stat and DC fold (`resolution.rs:579–609`), `Against::Dc` folds the owner's DC modifiers (`:563–578`), `Opposed` queries the opponent's roll (`:647–692`); the actor's roll fold reads only the actor view (`:631–645`). `resolve` has no world access and no target-on-roll input.
- Target stats on the actor's roll side are absent at base: `AbilityDefinition` has `bonus_stats: Vec<String>` only (`definition.rs:494–497`); `grep -rn "target_bonus_stats" crates/crpg-sim/src` returns no line. T171a3's approved `Ability.target_bonus_stats` (`tasks/T171a3.md:165–169`, `:402–427`) is run by F3 per Seam item 1 (`tasks/T171a3.md:690–693`).
- Outside an encounter `roll_check(world, ruleset, entity, &RecordCheck)` (`crates/crpg-sim/src/combat/rules_view.rs:220–268`) has one record view and no target parameter: `target: None`, `against: Against::Dc { value: check.dc, owner: entity, modifier_target: roll_tag }` (`:235–251`); `RecordCheck.bonus_stats` are the record's own stats (`:180–194`). `record_view` refuses a combatant and targets none (`:72–129`). `check.roll` is a separate stream (`CHECK_ROLL_STREAM`, `:175–176`).

**The RNG stream and what fixes the draw order.**

- Combat uses the one named stream `COMBAT_ROLL_STREAM = "combat.roll"` (`definition.rs:26–27`), carried on each `RollRequest.stream` (`resolution.rs:293–295`) and passed to `DiceExpr::evaluate(&mut rng, stream)` (`:619–621`, `:656–657`). Checks use `CHECK_ROLL_STREAM = "check.roll"` (`rules_view.rs:175–176`), never `combat.roll` (`rules_view.rs:241`); a check draws on the caller's world RNG through `resolve` (`rules_view.rs:267`).
- Ordering facts: admission runs before any RNG stream creation/mutation (`plan.rs:240–241`); `resolve` draws actor dice then opposing dice on a staged clone and commits only after success (`resolution.rs:612–630`, `:647–665`, `:705–707`); `resolve_use` draws damage dice after resolution and before cost spend (`resolve.rs:244–246`, `:304–311`); damage-dice evaluation uses the same `combat.roll` stream (`resolve.rs:307–309`); cost spending draws nothing (`resolve.rs:315–337`). Initiative is rolled once at start after every check, participants in authored order then members in slice order (`start.rs:870–945`); a joiner's initiative draw is its first mutation (`entry.rs:193–229`). RT uses the same `resolve_use` (`rounds.rs:513`), so the same draw order. Preview draws nothing (`preview/mod.rs:8–13`, `:305–311`).
- Tests pinning draw order: `crates/crpg-sim/tests/surface_draws.rs:37–56` (actor then target), `:318–342` (damage after resolution), `:415–436` (no dice draws nothing), `:459–483` (initiative per participant), `:497–515` (rollover draws nothing), `:584–600` (rejected start draws nothing); contract twin `surface_draws_contract.rs`; preview G1–G7 at `crates/crpg-sim/tests/preview.rs:1776`, `:1796`, `:1816`, `:1836`, `:1856`, `:1899`, `:1919`; golden `surface_golden.rs:76`.

**The odds preview's use of the same code.**

- `preview_action(world: &World, actor, ability, target, &PreviewRules)` is read-only and draws nothing from the world RNG (`crates/crpg-sim/src/preview/mod.rs:1–13`, `:288–311`, `:305–471`). It first runs the same admission `admit` with `Admission::Execute` or `Admission::Plan` (`:312–325`; `PreviewScope` `:37–44`), checks its cost limit (`:339–340`, `check_limit` `:205–261`), then builds the same `action_plan` execution uses from a clone of the world's interners (`:342–354`), using the same `QueryContext`s (`:355–375`).
- For non-opposed defences it calls the same `crpg_rules::resolve` with `RollSpec::None` and a fresh `DeterministicRng::from_seed(0)` only to obtain the defence `against_value` (`preview/mod.rs:389–417`); for `Opposed` it builds the target-roll distribution and folds it through `pipeline.query_numeric(target, ModifierTarget::Roll(roll_tag), raw, &target_view)` (`:379–388`). It then enumerates the actor dice distribution (`:423`), folds each raw total through `pipeline.query_numeric(actor, Roll(roll_tag), raw, &actor_view)` (`:424–429`), computes `margin = folded − defence` (`:431`) and calls the same `table.evaluate(margin, tag)` (`:433`), pairing counts (`:440–445`). Damage rows use `flat_damage_of` + damage `distribution` with the same `i64` clamp (`:185–201`, `:264–286`). G1–G7 assert preview equals `perform_action` draw for draw (`crates/crpg-sim/tests/preview.rs:1599–1774`, `:1776–1949`), and the no-RNG/no-write test is `:1482–1537`.

## AI

- **`crpg-ai` picks, read-only.** `decide(world, actor, sides, nav) -> Result<Decision, LegalActionsError>` (`crates/crpg-ai/src/mvp.rs:34–45`); `Decision` is `Act(CombatAction)`, `Move { target, destination }`, `Halt`, `Hold` (`mvp.rs:13–32`). The module contract says it never mutates the world and calls no host operation (`crates/crpg-ai/src/lib.rs:3–24`). Decision order M-1..M-9: `legal_actions(world, actor)` first and its error returned unchanged (`mvp.rs:46–50`); live hostile non-self combatants sorted ascending `EntityId` via `Sides::hostile` (`:69–78`); no hostile → EndTurn/Stop/Halt/Hold (`:80–91`); least attack by `(distance, target, ability)` among listed `UseAbility` options (`:93–130`); otherwise the nearest hostile, the first listed ability that returns `OutOfRange`, and `walk` for a destination (`:132–164`, `:185–264`). `Sides` holds sim `Side` values and `Sides::hostile` is `Hostility::opposed` (`crates/crpg-ai/src/sides.rs:27–31`; `crates/crpg-server/src/host/ai.rs:103–105`).
- **The host submits.** `Host::drive_ai(sides, actors, budget)` (`crates/crpg-server/src/host/ai.rs:108–201`): if no encounter → empty report (`:131–139`); TB drives only an active head contained in `actors` (`:141–158`, `drive_turn_based` `:203–252`), counting `decisions` per `(round, head)` and at `decisions_per_turn` submitting `EndTurn` instead of deciding (`:211–231`); RT drives live controlled candidates, only when the fight is live, clock below `RT_CLOCK_MAX`, and an engage-gated fight has started (`:160–193`, `drive_real_time` `:254–287`). `apply` maps `Decision::Act` to `host_action`, `Move` to `host_move` (TB) or `move_to` (RT), `Halt` to `halt`, `Hold` to no operation (`:289–312`). `host_action` → `run_host_action` → `enter_operation(OperationAuthority::Server, &action.to_operation())` → `HistoryWorld::apply_operation` (`crates/crpg-server/src/host/ops.rs:63–95`; `crates/crpg-server/src/host/operation.rs:57–90`). The AI's controlled set is the caller's fact: `Host::ai_actors` is every combatant whose placement is not in `attachment.seated`, ascending (`ai.rs:83–100`; `crates/crpg-server/src/host/bootstrap.rs:112–118`, `:425–445`); the host keeps no controller list (ops.rs:53–56 comment; `host.rs:1063–1120`).
- **AI pacing.** `AiDriver` stores only `delay_ms` and `due: Option<u64>` (`crates/crpg-server/src/run.rs:37–60`), defaults to `AI_STEP_DELAY_MS = 600` (`:37`, `:49–53`); `step` disarms when `host.ai_due(&actors)` is false (`:66–76`), arms at `now_ms + delay` and on the due call discards the `drive_ai` report (`:77–88`); `Host::ai_due` reads TB active head or RT due live timeline entities (`crates/crpg-server/src/host/ops.rs:161–192`); `MVP_AI_BUDGET` is 16 decisions/turn, 8 actors/call (`ai.rs:27–31`). `ai_turn`, the `AiDriver` due timer, `engaged`, `attached`/`seated` and `approaches` are host state and are absent from the saved `HistoryWorld` wrapper (`crates/crpg-server/src/host.rs:1063–1120`; `run.rs:41–46`; `crates/crpg-sim/src/history.rs:103–116`).
- **What a pending decision for an AI creature would need (facts).**
  - A representation in authoritative state of an offered decision and who is asked (T171a3 Seam lines 685–689, 711–714): `World` has no seat/controller map (`crates/crpg-sim/src/world.rs:72–127`), `CombatState` and `Combatant` have no such field (`definition.rs:973–996`; `combat/mod.rs:61–94`); "AI-controlled" is only the host's `attachment.seated` complement (`ai.rs:83–100`; `bootstrap.rs:112–118`), and attachment is host state never saved (`host.rs:1070–1074`).
  - A way for the AI to choose and submit an answer: `crpg-ai`'s `Decision` wraps only `CombatAction`/move/hold (`mvp.rs:17–32`); `CombatAction` has three variants (`definition.rs:1066–1088`); `legal_actions` lists only `UseAbility favorites × combatants` plus `EndTurn`/`Stop` (`plan.rs:496–547`); `host_action` accepts only `CombatAction` (`ops.rs:63–78`) while `enter_operation` already accepts any `Operation` (`operation.rs:57–90`). The proposed `combat.react` operation id is not registered at base (`operation/builtins.rs:193–240`; `operation/mod.rs:39–51`; `tasks/T171a3.md:711–714`).
  - Because a pending window is encounter state (Seam `:685–688`), it would serialize in `HistoryWorld`/`World` and hash through `state_hash`/`history_hash`/`campaign_hash` (`hash.rs:37–48`; `history.rs:103–140`; `campaign.rs:662–686`) and replay must reproduce the AI's choice deterministically from inputs or from hashed state, since `AiDriver`/`ai_turn` are not saved (`run.rs:41–46`; `host.rs:1105–1108`).
  - D109 answer 2 (`tasks/DECISIONS-D109.md:7`) and Seam item 6 (`tasks/T171a3.md:715–717`) require a `reaction`-marked ability never to be listed as or accepted as an ordinary turn action for player or AI; that exclusion is not in base code because no reaction data exists (`grep -rnEi "reaction" crates/crpg-data/src/combat.rs crates/crpg-sim/src crates/crpg-ai/src` returns no line).

## `not_executed` rows

Base table: `crates/crpg-data/src/runnable.rs:74–377`, 43 rows (`NOT_EXECUTED.len() == 43` pinned at `crates/crpg-data/tests/runnable.rs:1331` and `crates/crpg-data/tests/runnable_contract.rs:1056`; exact table equality at `runnable.rs:1330–1332` and `runnable_contract.rs:1055–1057`; `without_row4.len() == 42` at `runnable.rs:1358`). Owner-F3 rows that concern the combat half (reaction window, damage routing, target stats, roll/tag/stat reading):

| Row (`crates/crpg-data/src/runnable.rs`) | family / pattern | status | pinning test |
|---|---|---|---|
| `:194–200` | `crpg.ruleset` `/stats/*/kind`, `Condition::NotIn(&["\"int\""])` | `no rule reads a stat that is not int` | `crates/crpg-data/tests/runnable.rs:987` `not_executed_conditions` (assertion message at `:1030`); contract twin `runnable_contract.rs:716` (`:759`); table pins `runnable.rs:1300`, `:1331`; `runnable_contract.rs:1025`, `:1056` |
| `:215–221` | `crpg.effect` `/grants`, `Condition::Present` | `no rule reads the tags an effect grants` | table pins only: `crates/crpg-data/tests/runnable.rs:1303`, `:1331` and `runnable_contract.rs:1028`, `:1056`. No dedicated firing test found: `grep -rn "no rule reads the tags an effect grants" crates/crpg-data/tests` returns only those two `EXPECTED_NOT_EXECUTED` lines |
| `:320–326` | `crpg.effect` `/modifiers/*/condition`, `Condition::Present` | `no rule reads a modifier's condition` | `crates/crpg-data/tests/conditions_lifetime.rs:318–351` `rows_n1_n2` (message at `:342`); table pins `runnable.rs:1318`, `:1331`; `runnable_contract.rs:1043`, `:1056` |

Adjacent owner `F0i`, not F3: `crates/crpg-data/src/runnable.rs:201–207` (`crpg.ruleset` `/pools/*/refresh/type` `on_rest`, `no rest refreshes this pool yet`; pinned in `crates/crpg-data/tests/rests.rs:573–675` per the contract's table, and in the table pins `runnable.rs:1301`, `runnable_contract.rs:1026`).

Not in this base — approved T171a3 rows (`tasks/T171a3.md:341–352`, `Condition::Present`, owner `F3`, appended after T171a2's N13 once that lands; `grep -n "no run time offers or takes a reaction\|no run time routes damage\|no rule adds a target's stat\|no run time reads a damage entry" crates/crpg-data/src/runnable.rs` returns no line):

| Contract row (`tasks/T171a3.md`) | family / pattern | status | contract test |
|---|---|---|---|
| `:346` N14 | `crpg.ability` `/target_bonus_stats` | `no rule adds a target's stat to a roll` | `:467–470` `row_n14_and_schema` |
| `:347` N15 | `crpg.ruleset` `/damage_routes` | `no run time routes damage through a declared route` | `:500–505` `rows_n15_n16_and_schemas` |
| `:348` N16 | `crpg.ability` `/damage/*/route` | `no run time reads a damage entry's route` | `:500–505` `rows_n15_n16_and_schemas` |
| `:349` N17 | `crpg.ability` `/reaction` | `no run time offers or takes a reaction` | `:531–537` `reaction_absence_row_schema` |

The other owner-F3 base rows are the sister half (`items, inventory, equipment, lifetimes, rests`: `crates/crpg-data/src/runnable.rs:82–88`, `:96–102`, `:222–228`, `:229–235`, `:313–319`, `:327–333`, `:334–340`, `:341–347`, `:348–354`, `:355–361`, `:362–368`, `:369–375`; listed in `docs/reviews/F3-records-facts.md`, section `not_executed` rows).

## Compatibility

**Goldens and replays (a new pending state or a changed draw order moves their hashes).**

- `crates/crpg-sim/tests/goldens/` (10 target-scoped files, 250 lines total with the testkit set): `history_v1`, `history_v2`, `history_v3`, `movement_v1`, `surface_v1`, each `.x86_64-pc-windows-msvc.txt` and `.x86_64-unknown-linux-gnu.txt`; tests `crates/crpg-sim/tests/history_golden.rs:184`, `history_v2_golden.rs:186`, `history_v3_golden.rs:170`, `movement_golden.rs:164`, `surface_golden.rs:76`; `operation_golden.rs:51` re-runs the same schedules through operations. `crates/crpg-sim/tests/campaign_at10.rs:46–60` and `campaign_contract.rs:192–206` pin that `campaign_hash` equals `history_hash` for a no-state one-area campaign and match the three history golden last hashes. The surface schedule uses `bonus_stats`, damage dice and the T137 shapes (`crates/crpg-sim/tests/support/surface_schedule.rs:126–212`, schedule at `:342–469`); any draw-order or damage/cost-order change moves `surface_v1` and the `surface_golden` oracle (`surface_golden.rs:42–76`).
- `crates/crpg-testkit/goldens/` (6 files): `combat_basic`, `replay_basic`, `srd_lite`, each `rust-1.98.0_{x86_64-pc-windows-msvc,x86_64-unknown-linux-gnu}_test-default.golden`; tests `crates/crpg-testkit/tests/combat_replay.rs:1015`, `replay_golden.rs:28`, `srd_replay.rs:1123`; negative tests `combat_replay.rs:860`, `srd_replay.rs:1060`. Testkit replay `play_replay` pushes `state_hash` after every tick (`crates/crpg-testkit/src/replay.rs:374–396`), so a pending window field present in a fight changes every hash from the tick it opens; `combat_replay.rs` also pins the replay artifact (`combat_replay.rs:7`, `:751`).
- `state_hash` is BLAKE3 over `serde_json::to_vec(world)` with no exclusions (`crates/crpg-sim/src/hash.rs:37–48`); `history_hash` hashes the whole wrapper JSON (`crates/crpg-sim/src/history.rs:128–140`); `campaign_hash` hashes the state frame and every area wrapper (`crates/crpg-sim/src/campaign.rs:662–686`). Any field added to `World`, `CombatState` or `Combatant` hashes when present; T171a3's Seam requires the goldens of any fight that opens a window to be re-baselined (`tasks/T171a3.md:685–688`). Absence-skip keeps worlds without the field byte-identical (patterns: `CombatState` fields `definition.rs:981–995`; `Combatant` fields `mod.rs:69–93`; `World` fields `world.rs:79–126`; `HistoryWorld` `history.rs:103–116`).
- Draw-order pins: `crates/crpg-sim/tests/surface_draws.rs` (`opposed_draws_actor_then_target_and_the_margin_is_the_difference` `:37–56`; effect/target DC `:65–105`; natural rule not on opposing `:118–150`; self-target bonus concatenation `:172–184`; start-error order `:249–...`; damage `:318–342`; clamp `:349–...`; no-dice draws nothing `:415–436`; rolled initiative `:448–483`; RT start keeps rolls `:518–...`; rejected start draws nothing `:584–...`) and contract twin `surface_draws_contract.rs`; preview G1–G7 compare `preview_action` with `perform_action` draw for draw (`crates/crpg-sim/tests/preview.rs:1599–1949`, functions `:1776`, `:1796`, `:1816`, `:1836`, `:1856`, `:1899`, `:1919`), and preview does not touch RNG (`preview.rs:1482–1537`).

**History version, event and wrapper shape pins (a new event kind trips these).**

- `HISTORY_VERSION = 4` at `crates/crpg-sim/src/history.rs:67`; `commit` upgrades by `is_v4` (`HISTORY_VERSION`), `is_v3`, clock/`is_v2`, else v1 (`history/world.rs:875–891`); predicates `is_v2`/`is_v3`/`is_v4` at `history/event.rs:124–146`; payload arms in `history/de.rs:917–1044`; wrapper version floors/unknown version at `history/de.rs:1139–1181`. A new `HistoryEvent` variant needs an arm, a predicate/version decision, a bounded decoder, a commit check and all pins below; `HistoryEvent` is a closed enum serialized adjacent `type`/`value` (`event.rs:24–26`, `:26–122`), its envelope has fields `tick, seq, payload` (`event.rs:153–161`), and the T8 guard counts `serde_json::to_` sites under `src/history/` (`src/history/tests.rs:1266`, `:1036–1045`).
- Ten tests assert `HISTORY_VERSION == 4`: `crates/crpg-sim/tests/history_join.rs:822`; `history_v2.rs:623`; `history_v2_contract.rs:468`; `history_v3_golden.rs:112`; `movement_turn.rs:1138`; `movement_turn_contract.rs:647`; `operation_apply_contract.rs:425`, `:774`; `operation_event.rs:292`; `operation_event_contract.rs:263`. Seven pins assert an unknown-version refusal: `history.rs:837`; `history_v2.rs:769`; `history_v2_contract.rs:528`; `movement_turn.rs:799`; `movement_turn_contract.rs:744`; `operation_event.rs:286`; `operation_event_contract.rs:254`. `src/history/tests.rs` also pins version upgrades (`:845`, `:914`, `:934`), event encoding counts (`:971`, `:1036`, `:1082`) and commit checks (`:710`, `:795`, `:1219`).
- Wrapper/world shape pins: `crates/crpg-sim/tests/continuation_contract.rs:90–93` (`keys`) and `:154–186` (`b1_absent_state_is_not_serialized`: empty world top-level keys exactly `entities, transforms, timeline, events, rng, tick`, later keys absent when empty); `campaign.rs:217–257` (`wire_shape_round_trips`) and `campaign_contract.rs:298–341` (`wire_shape_round_trips_contract`), decode refusals `campaign.rs:253+`, `campaign_contract.rs:336+`; `campaign_state.rs:7–75` (`Store::ALL.len() == 16` at `:10`, scopes/bits `:29–56`); `scope_guard.rs:176` (`World` declares 16 fields); `combat_persistence.rs:29–77` (mid-combat save/load bytes equal), `:139–187` (differently ordered interner same meaning), `:200+` corrupt-save refusals; `rt_persistence.rs:31–77` (exact RT `CombatState` and ordered-combatant bytes), `:135–315` (load rules L1–L5), and `rt_contract.rs` b1–b35 (`b33_load_coherence_rejects_incoherent_rt_saves` `:1144`, `b14_due_snapshot_acts_at_most_once_per_tick` `:525`, `b23_b24_request_mode_matrix_and_boundary_only` `:938`, `b25_rt_to_tb_switch_clears_orders_and_restores_initiative` `:987`).
- World loader coherence checks include pending joins, pending mode, clock and standing orders at `crates/crpg-sim/src/world.rs:784–926`; a new combat state field needs its own correctness/coherence decision here and in `rt_contract.rs`. History record decode accepts only versions 1–4 and exact keys (`history/de.rs:1048–1181`), and `World` deserialization validates before building (`world.rs:168–980`).

**Operation/registry shape pins (a new `combat.react` built-in or new pending state touches these).**

- Built-in table `crates/crpg-sim/src/operation/builtins.rs:193–240`; ascending ids and exact five list pinned at `crates/crpg-sim/src/operation/tests.rs:64–79`; `operation_combat_contract.rs:471–531` (`builtins.ids().count() == 5`, exact id list, `builtins.identity()` oracle) and `:793–821` (`fit = MAX_ACTION_SIGNATURES - 5`); `operation_rest_contract.rs:725–760` (`ids.len() == 5`, `rest.take` last, `MAX_ACTION_SIGNATURES - 5`); `operation_rest.rs:325–330`; `operation_combat.rs:207+`; `operation_registry_contract.rs:576–607` (ordered ids/store lists); `crates/crpg-game/src/operations.rs:71–73`, `:394–401` (builtins read from sim); `crpg-game` test names `rest.take` as an engine operation (`crates/crpg-game/src/operations.rs:143`, `:349`). A sixth built-in moves all of these plus every registry `identity()`.
- `Store`/`StoreSet` shape pins (`operation/context.rs:17–71`, `:106–125`): `Store::ALL.len() == 16` and bit per store are pinned in `campaign_state.rs:7–75`; the `Store` enum scope table is pinned by `campaign_state.rs:32–56`. `COMBAT_CHANGES` (`builtins.rs:49–56`) must cover every `World` store an action writes; a new state write outside it is `NotAllowedChange` (`apply.rs:98–110`).

**Data-side snapshots/schema pins (not changed by sim-only edits).**

- The sim-only runtime does not edit documents or schemas; the data-half contract's "What must not change" lists fixtures and snapshots (`tasks/T171a3.md:549–583`), and the sister pack covers those (`docs/reviews/F3-records-facts.md`, Compatibility). T171a3's only authorised data edits and new schema fields are listed at `tasks/T171a3.md:554–583`.

## Crate boundary

F3's row names one crate: `C, S | crpg-sim | A.1, A.2, A.4, A.5, and the Sim cells of F2's rows` (`docs/adr/0039-crpg-range-and-scope.md:1825`). T171a3's Seam repeats "F3 (`crpg-sim`, with the server parts its own contract names)" (`tasks/T171a3.md:685`). Data-half types, schemas and the T171a3 part-h test-literal edits are `crpg-data`/`crpg-cli`/`crpg-edit`/`crpg-net` work (`tasks/T171a3.md:36–46`, `:134–150`, `:672–682`); none is in this base.

**Everything that lives in `crates/crpg-rules/src/` (4,342 lines):**

- `lib.rs` (74): module list `derived, dice, error, hooks, modifier, resolution, resource, stats` and re-exports (`crates/crpg-rules/src/lib.rs:13–40`), kernel limits (`:42–74`).
- `stats.rs` (585): `StatValue` (`:51`), `StatKind` (`:69`), `Expr` (`:96`), `StatDefinition` (`:117`), `StatBlock` (`:202` with `insert/get/remove/iter/to_serializable/from_serializable` `:221–348`), serializable stat DTOs (`:469–497`). No world, entity liveness or persistence.
- `modifier.rs` (1357): `ModTypeId` (`:35`), `SourceRef` (`:41`), `ModifierTarget` (`:55`), `RollTag` (`:69`), `ModOp` (`:73`), tag-only `ConditionExpr` (`:97–107`), `Modifier` (`:110`), `StackingPolicy` (`:131`), `QueryContext` (`:147`), breakdown types (`:160–235`), `ModifierPipeline` (`:235`) with `new` (`:336`), `query` (`:543`), `query_numeric` (`:590`), `check_context` (`:630+`). It queries one entity per `QueryContext`.
- `derived.rs` (346): derived-stat dependency graph and expression evaluation for the pipeline (header and `int_add`/`int_subtract`/`int_multiply`/`int_divide`/`int_scale` at `:1–67`).
- `dice.rs` (494): `DiceSelection` (`:30`), `DiceExpr` (`:52`, `new` `:65`, `evaluate` `:142`), `DieResult`/`DiceRoll` (`:478`, `:487`); randomness only through explicit named streams on the caller's RNG.
- `resolution.rs` (720): `Outcome` (`:37`), `OutcomeTableId` (`:53`), `OutcomeBand`/`NaturalEffect`/`NaturalRule` (`:61–92`), `OutcomeTable` (`:96`, `new` `:115`, `evaluate` `:197`), `RollSpec`/`RollRequest`/`Against`/`ResolutionRequest`/`ResolutionContext` (`:272–350`), `ResolutionResult`/`AgainstBreakdown` (`:354–395`), `resolve` (`:480–720`). No hooks; mutates only the RNG.
- `resource.rs` (508): `ResourcePoolId` (`:24`), `RestId` (`:31`), `RefreshTrigger` (`:40`), `RefreshEvent` (`:63`), `ResourcePool` (`:80`) with `new`/`with_refill` (`:96`, `:114`), `spend` (`:184`), `refresh` (`:206`), `set_max` (`:238`), and its serde/wire codecs (`:248–508`).
- `hooks.rs` (142): `KernelHook` (`OnDeath, OnTurnStart, OnTurnEnd, OnRoundStart, OnEncounterStart, BeforeRoll, AfterRoll, BeforeDamage, AfterDamage`; `:26–114`), `HookMutation` (`:117`), `HookHandler` (`:134`), explicitly no registry or dispatcher (`:10–12`).
- `error.rs` (116): `RulesErrorCode` (`:19`), `RulesError` (`:80`).

**Everything that lives in `crates/crpg-sim/src/` for this half (and adjacent authoritative state):**

- `combat/`: `mod.rs` (171: `Combatant` fields `:61–94`, getters `:95–165`, `Folds` `:166–171`, module wiring `:32–54`); `definition.rs` (1110: `EncounterMode`/`EncounterClock`/`StandingOrder` `:41–74`, `IntFormula`/`DerivedStat`/`InitiativeRule` `:84–159`, `AttachedEffect`/`Side`/`Hostility` `:161–310`, `AbilityDefense` `:349–374`, `EffectDefinition` `:430–446`, `PoolTemplate` `:450–457`, `AbilityDefinition` `:461–505`, `CombatDefinition` `:516–565`, `CombatState` `:973–996`, `EncounterSpec` `:1015–1033`, `CombatAction` `:1066–1088`, `ActionOutcome` `:1092–1110`, serde/legacy forms `:627–930`); `convert.rs` (349: wire refresh/formula conversion, `read_creature_stats` `:65–127`, stat layout `:137–180`, `int_definitions` `:275–308`, `base_block` `:310–333`, `query_int` `:335–349`); `view.rs` (260: `ability_entry`, `effect_entry`, `pool_balance`, `spend_pool`, `rebuild_modifier`, `ViewSource`, `source_tags`, `entity_view`, `bonus_modifiers`); `start.rs` (1186: `start_encounter*` `:44–152`, all checks `:152–780`, resolution loop/publication `:780–1060`, entry checks `:1077–1186`); `entry.rs` (319: `enter_combatant`, `exit_record`, `join_encounter`, `leave_encounter`); `plan.rs` (547: `ActionPlan` `:27–41`, `action_plan` `:47–225`, `validate_action`/`admit` `:252–447`, `range_stage` `:452–473`, `legal_actions` `:496–547`); `resolve.rs` (372: `perform_action*` `:41–152`, `resolve_use` `:162–291`, `damage_for` `:293–312`, `spend_costs` `:314–337`, `attach_effect` `:339–372`); `rounds.rs` (597: rollover/advance/terminal `:20–256`, mode request/OnTick/RT round `:270–390`, clock stage `:405–444`, execution stage `:446–553`, release `:555–597`); `rules_view.rs` (268: `RulesView` `:20–65`, `record_view` `:67–129`, `CHECK_ROLL_STREAM` `:175–176`, `RecordCheck` `:180–194`, `CheckError` `:197–214`, `roll_check` `:220–268`); `error.rs` (308: `CombatError` `:13+`, `LegalActionsError`); `tests.rs` (791, unit tests).
- `preview/mod.rs` (471: `PreviewScope`/`PreviewRules` `:37–73`, `ActionPreview`/`OutcomeOdds` `:75–101`, `PreviewError` `:119–133`, `row_outcomes` `:164–183`, `check_limit` `:203–261`, `row_damage` `:263–286`, `preview_action` `:288–471`), `preview/count.rs` (464), `preview/dist.rs` (775).
- `timeline.rs` (131: `InitiativeKey` `:22–25`, `Timeline` `:41–131`), `tick.rs` (96: `tick`/`tick_with_movement`/`tick_tracked` `:17–46`, `end_turn` `:55–58`, ordered `run_systems` `:60–73`, stage wrappers `:75–96`), `movement.rs` (1015: routes/movers `:67–181`, `validate_route`/`set_route`, `route_cost` `:845`, `validate_move` `:859–891`, `perform_move` `:893–935`, `Mover::walk` `:940–971`, `movement_system`/`stop` `:974–1015`), `creature.rs` (243: `SuspendedEffect`, `Entrant`, `CreatureState` `:45–66`, `register_creature` `:156–243`), `campaign.rs` (689: `CampaignState` `:30–113`, `Campaign` `:151–659`, `StagedState` `:444–611`, `campaign_hash` `:662–686`), `world.rs` (1648: `World` fields `:72–127`, deserializer/coherence `:168–980`, store comparisons/transfer `:1466–1620`), `area.rs` (259), `continuation.rs` (103), `store.rs` (113), `transform.rs` (31), `event.rs` (46), `hash.rs` (49), `lib.rs` (86).
- `history.rs` (267: `Journal` `:86–92`, `HistoryWorld` `:102–116`, `history_hash` `:128–140`, `translate_legacy` `:143–149`, `resolved_event` `:152–160`, `push_lead`/`push_transition` `:164–198`, `HISTORY_VERSION` `:67`); `history/event.rs` (241: `HistoryEvent` `:26–122`, predicates `:124–146`, `HistoryEnvelope` `:153–161`, `HistoryError` `:168–210`); `history/apply.rs` (266: `stage_entry` `:48–129`, `stage_combat` `:138–158`, `apply_operation`/`apply_checked`/`apply_travel` `:186–246`, `apply_combat` `:256–265`); `history/world.rs` (904: typed operations `:41–742`, `commit` `:819–896`); `history/de.rs` (1318: hand-written envelope/payload/wrapper decoders); `history/journal.rs` (92).
- `operation/mod.rs` (195: ids `:39–51`, `Operation` `:57–67`, `Applied` `:79–86`, `HandlerRefusal` `:89–118`, `OperationRefusal` `:120–195`), `operation/builtins.rs` (240: `COMBAT_CHANGES` `:49–56`, `CombatVerb`/adapter `:58–136`, `rest_precondition`/`rest_run` `:138–161`, `builtin_table` `:193–240`), `operation/registry.rs` (296: `OperationHandler` `:32–42`, `Entry` `:54–63`, `OperationRegistry` `:76–81`, `new` `:84–162`, `admits/check` `:164–232`, errors `:238–286`), `operation/context.rs` (274: `Store` `:17–71`, `StoreSet` `:106–125`, `OperationContext` `:127–274`).

**Outside `crpg-sim` (cited for facts only; not in F3's crate column):** the host operation entry, authority step and AI/pages/pause live in `crates/crpg-server/src/host/operation.rs:57–90`, `host/ops.rs:63–95`, `:224–256`, `host/ai.rs:108–312`, `host/pages.rs:47–117`, `host/pacing.rs:53–197`, `run.rs:37–125`; the AI decision lives in `crates/crpg-ai/src/mvp.rs:34–305`. T171a3 assumes F0h offers `combat.react` to the seat that controls a reactor and that F0b/F0j-2 take it as a built-in when F3 adds it (`tasks/T171a3.md:731–736`).

## Risks and open questions

- No reaction, trigger or pending-window type exists in this base: the source search `grep -rnEi "reaction|opportunity|interrupt|riposte|overwatch" crates/crpg-sim/src crates/crpg-rules/src crates/crpg-ai/src` returns no line, and `CombatState`/`Combatant` have no such field (`crates/crpg-sim/src/combat/definition.rs:973–996`; `crates/crpg-sim/src/combat/mod.rs:61–94`).
- `resolve_use` is one synchronous roll→damage→cost→death→effect function with no callback after the roll (`crates/crpg-sim/src/combat/resolve.rs:191–276`), and `crpg_rules::resolve` emits no hooks (`crates/crpg-rules/src/resolution.rs:12–14`; `crates/crpg-rules/src/hooks.rs:11–12`).
- Admission has no off-turn action path: TB `UseAbility` requires `active == actor` (`crates/crpg-sim/src/combat/plan.rs:367–375`), RT requires only live opposition (`:376–383`), and `EndTurn` is `WrongMode` in RT (`:324–328`); the proposed `combat.react` is not in the built-in table (`crates/crpg-sim/src/operation/builtins.rs:193–240`).
- RT execution snapshots due entities before acting (`crates/crpg-sim/src/combat/rounds.rs:467–472`), so a window opened by a resolution at `:513` cannot append an answer to that pass and no pause/interrupt point exists inside the pass (`:456–553`).
- Movement produces no leave-reach trigger: TB `perform_move` only spends/teleports and the history wrapper journals `Moved` (`crates/crpg-sim/src/movement.rs:893–935`; `crates/crpg-sim/src/history/world.rs:128–152`), while RT stage 4 advances routes and emits only `MovementFact::Arrived`/`Cancelled`, never a history event (`crates/crpg-sim/src/movement.rs:152–174`, `:981–1009`).
- `Combatant.health` is the only damage receiver (`crates/crpg-sim/src/combat/resolve.rs:247–261`); `AbilityDefinition.damage`/`damage_dice` carry no route, type or resistance (`crates/crpg-sim/src/combat/definition.rs:472–473`, `:498–501`), and T171a3's `route`/`damage_routes` are approved data not in this base (`tasks/T171a3.md:171–194`, `:190–191`).
- Target stats are available as defence/opposition only: `TargetStat` is an `Against::Stat` on the target (`crates/crpg-sim/src/combat/plan.rs:156–166`), while `bonus_stats` modify the actor's roll only (`:192–205`) and `target_bonus_stats` is absent (`tasks/T171a3.md:64–69`, `:165–169`).
- Costs are spent at `resolve.rs:246` after the roll and damage dice and before damage lands (`resolve.rs:244–261`), so any reaction that stops or alters an attack after this point meets changed pool balances; a `TargetStat` defense also writes a stat into the world interner before the roll (`resolve.rs:174–176`), and the transaction boundary is only the history staging clone (`crates/crpg-sim/src/history/apply.rs:143–157`).
- Pause is host-only and never saved: `Host.paused`/`timer`/`settings` live on the host (`crates/crpg-server/src/host.rs:1098–1101`), `Host::advance` skips `tick` while paused (`crates/crpg-server/src/host/pacing.rs:112–124`), `Host::tick` ignores pause (`crates/crpg-server/src/host/ops.rs:33–49`), and the sim has no pause mode (`crates/crpg-sim/src/combat/definition.rs:41–50`).
- `crpg-ai::decide` sees only `legal_actions` results (`crates/crpg-ai/src/mvp.rs:40–50`; `crates/crpg-sim/src/combat/plan.rs:496–547`) and `Decision` wraps only `CombatAction`/move/hold (`crates/crpg-ai/src/mvp.rs:13–32`); which combatants the AI controls is host-only `attachment.seated` (`crates/crpg-server/src/host/ai.rs:83–100`; `crates/crpg-server/src/host/bootstrap.rs:112–118`, `:425–445`), and the sim has no seat/controller map (`crates/crpg-sim/src/world.rs:72–127`).
- Any pending window in `World`/`CombatState`/`Combatant` enters `state_hash`, `history_hash` and `campaign_hash` (`crates/crpg-sim/src/hash.rs:37–48`; `crates/crpg-sim/src/history.rs:128–140`; `crates/crpg-sim/src/campaign.rs:662–686`), requiring re-baselines of the goldens whose fights open one (`tasks/T171a3.md:685–688`) and load coherence rules (`crates/crpg-sim/src/world.rs:784–926`).
- A new `HistoryEvent` kind interacts with `HISTORY_VERSION = 4` (`crates/crpg-sim/src/history.rs:67`), ten pinned version assertions and seven unknown-version assertions (list in Compatibility), the closed enum (`crates/crpg-sim/src/history/event.rs:26–122`), the decoder arms (`crates/crpg-sim/src/history/de.rs:917–1044`) and commit upgrade (`crates/crpg-sim/src/history/world.rs:875–891`).
- `HistoryEvent::ActionResolved.damage` stores `ActionOutcome.damage`, the flat-plus-dice clamped total (`crates/crpg-sim/src/history.rs:152–159`; `crates/crpg-sim/src/combat/resolve.rs:288`, `:293–312`), while its doc comment says "reported flat damage applied" (`crates/crpg-sim/src/history/event.rs:54–56`); a damaged-routing change must keep or change this reporting deliberately.
- Effect conditions are never read in the sim: `rebuild_modifier` sets `condition: None` (`crates/crpg-sim/src/combat/view.rs:95`, `:254`), `grep -rn "condition" crates/crpg-sim/src` finds only `condition: None` and precondition identifiers, and `ConditionExpr` is tag-only (`crates/crpg-rules/src/modifier.rs:97–107`); the owner-F3 `not_executed` row still says no rule reads a modifier's condition (`crates/crpg-data/src/runnable.rs:320–326`).
- No healing path exists: only damage writes health at `resolve.rs:252`; `rest.take` refreshes pools only (`crates/crpg-sim/src/operation/builtins.rs:151–161`), and `RestKindWire.recovers`/`RecoveryWire` are data only (`crates/crpg-data/src/rest.rs:41–44`, `:58–95`; `grep -rn "recover" crates/crpg-sim/src` returns no line).
- T171a3's new `not_executed` rows N14–N17 are not in the base `NOT_EXECUTED` table (`crates/crpg-data/src/runnable.rs:74–377`, 43 rows pinned at `crates/crpg-data/tests/runnable.rs:1331`); they arrive with the approved data contract (`tasks/T171a3.md:341–352`).
- Base `EffectDefinition` has no lifetime or condition field (`crates/crpg-sim/src/combat/definition.rs:430–446`), and `EffectModifier` has no condition (`:413–426`); T171a1's data `ConditionWire`/`Effect.lifetime` are merged on the data side (`crates/crpg-data/src/condition.rs`, `combat.rs`) but nothing in the sim reads them (`crates/crpg-data/src/runnable.rs:313–326`).

## Agent log

- 2026-12-28 (UTC) · opencode-go/deepseek-v4.1-flash + T171b-facts-b · Wrote the combat fact pack for F3 from the base commit: exact contract quotes, both-mode attack path, atomic/pending state and pause, pools and refresh, damage/health, roll and preview, AI, F3 `not_executed` rows, compatibility pins, crate boundary and risks, all with file:line citations; no code or schema changed.
