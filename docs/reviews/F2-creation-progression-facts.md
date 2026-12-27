# F2 creation and progression facts (T171a1)

## 1. Header

- Base commit: `c88399bcf45152ecb5f7f452a1a107bd76dc7f86` (`git rev-parse HEAD`, 2026-12-27).
- Date: 2026-12-27 (UTC).
- `wc -l crates/crpg-data/src/*.rs` (total **13101**):
  `action_signatures.rs` 801, `actions.rs` 183, `canonical.rs` 420, `combat.rs` 1861,
  `document.rs` 806, `error.rs` 176, `introspection.rs` 237, `inventory.rs` 1386,
  `ir.rs` 681, `lib.rs` 44, `loader.rs` 429, `package.rs` 296, `pointer_edit.rs` 256,
  `runnable.rs` 849, `schema.rs` 155, `types.rs` 299, `ui.rs` 1456,
  `validation.rs` 2766.
- Schema count: 25 files in `schemas/` (`crpg-data/src/schema.rs:90` says 25; `schemas/actions.schema.json` is the newest).

## 2. What is asked

Quoted from `docs/adr/0039-crpg-range-and-scope.md` and the two decisions.

**Follow-on rows** (`docs/adr/0039-crpg-range-and-scope.md`):
- F2 (`:1824`): "**T171a**: data families: creation (steps, budgets, packages, pre-mades); progression (tables, XP stats, grants, choices, prerequisites, several at once); ... the operation signatures for creation commit, level-up, equip and rest (A1.1); GD1, GD3, GD5, GD7, GD9, GD12; each family shaped for F6's two rulesets (D86 Q8). ... | `crpg-data` | 1.2–1.8, 2.1–2.6, 2.8, 6.2, 6.5, 7.2, 8.1, 8.2, 8.7, A.2, A.4, A.5 | F1, F0b, F0q, F0s (crate order) |".
- F3 (`:1825`): "**T171b**: run time for F2: stats, derived stats and effects outside fights on creature records; item instances, inventory and equipment state; creation commit, level-up and equip as operations (A1, L4); rest kinds on `rest.take` and the campaign clock (A1.6, A2.1, GD10, GD12); ... | `crpg-sim` | A.1, A.2, A.4, A.5, and the Sim cells of F2's rows | F2, F0a, F0b, F0c-1 |".
- F6 (`:1830`): "**T171f**: exercise every F2 family with two rulesets of different shape (D86 Q8): `srd-lite` with levels, classes, spell slots per rest and reactions ([plan T078] pulled forward); T109 as a classless ruleset with percentile skills, action points, point-buy and perks | G | `rulesets/` | L5, GC3; SP2 | F3, F5 |".

**D86** (`tasks/DECISIONS-D86.md`):
- Q8 (`:21`): "| 8 | Which rulesets exercise T171's families? | (b) Two: `srd-lite` extended (levels, classes, spell slots per rest, reactions) and T109 as a classless percentile/action-point/point-buy/perk ruleset. |".
- North-star slice item 1 (`:45–46`): "**Create a character** with a ruleset's creation steps: ancestry or background, a class or point-buy, starting equipment." Item 4 (`:50`): "**Gain XP and level up**, choosing from data-defined options."

**D106** (`tasks/DECISIONS-D106.md:5`): F2 and F3 "may be written, approved and implemented before the remaining F0 contracts are approved"; "each F2 and F3 contract lists what it assumes of the unwritten F0 contracts."

**ADR G items**:
- G3 (`:189–197`): tier-1 requirement when an FP row names a tier-1 game (`1`), tier-1 kin (`1†`), or an accepted ADR/MVP/Greenhollow/D85 list names it (`1A`); "FP Reading R7 says that a missing tier-1 flag is not evidence that no tier-1 game uses a design."
- G7(a) (`:216–222`): "**Dialogue skills are ruleset stats.** ... Its 'three archetypes allocate skills differently' (S6) are creation packages (1.3, 1.4; F2)."

**ADR GD items F2 names that concern creation or progression**:
- GD1 (`:435–440`): "**Creation steps are additive** (T171 data). The step kinds are a closed vocabulary that grows at the current tag (D32c). `roll` (a server-drawn value) and `choose` with grants are reserved names. Test: an unknown step kind fails at read time with a positioned error naming the kind. Unblocks FP 1 rolled stats and lifepath."
- GD3 (`:447–451`): "**Progression is optional and event-driven** (T171). With no progression data there is no progression, which is today's behaviour. A grant can be applied by an action as well as by a level threshold. Unblocks FP 2 skill-by-use, trainers, and no-XP games."
- GD12 (`:487–493`, named by F2 and relevant to grants/costs): clock, encounter timeline/action economy stay separate; "The contract names which of the three it changes".

**ADR A items** bearing on these families:
- A1.1 (`:573–582`): operations are namespaced ids with typed arguments checked against the declared `ActionSignature`; engine namespaces include `create` and `level` (`:600–601`).
- A1.2 (`:591–604`): one registry; faults include duplicate id, handler without signature, signature without handler, game registration in an engine namespace.
- A1.6 (`:679–694`): `rest.take` with a `RestId`, refreshes `OnRest` pools; "Rest kinds, recovery and clock cost stay with F2 and F3 (GD10)."
- A1.8 (`:722–730`): one rules view for outside an encounter: base and derived stats, modifiers from every source, tags; checks outside an encounter use `check.roll`.
- A1.10 (`:766–771`): item instances, inventory and equipment (GD9; F2, F3) add protocol version v6 with F5.
- A2.1 (`:785–799`): four scopes; Campaign owns the party roster, the campaign clock and kept one-shot outcomes; Area owns creature records.
- A2.7 (`:922–927`): "Entity state stays stats, tags and item-instance stats (GD9)"; custom state is typed `VarDecl`s.
- A3.8 (`:1255–1268`): `not_executed` warning table for valid data no run time reads (list includes non-`Int` stat kinds, `Effect.grants`, `Creature.inventory`, `Item.stats`); "When the task that wires a surface merges, the manager schedules the one-line `crpg-data` change that deletes its row".
- A3.8 (`:1269–1273`): `compile` refuses an unknown operation id and uses declared signatures.

**Range-table rows 1.x (FP 1 Character creation, `:1358–1370`)**:
```
1.1 (:1362) Rolled stats | 2 | S | G | G | — | G | G | — | Akalabeth (S2), Wizardry. Dice exist; no creation family ([ui] U8). Not blocked: GD1
1.2 (:1363) Point-buy budget | 1 | S | G | G | — | G | G | — | Fallout (S17), BG3. The budget is an expression over allocated stats; server-validated (L4)
1.3 (:1364) Race, class, background packages | 1 | S | G | G | — | G | G | — | Pillars (S10), NWN (S15). Packages grant stats, tags, abilities, effects through existing primitives
1.4 (:1365) Origin / pre-made characters | 1 | — | G | G | — | G | G | — | DOS2 (S23), Dragon Age†; Disco†'s three archetypes allocate skills differently (S6). Pre-mades are authored creatures; offering them is creation data
1.5 (:1366) Lifepath questionnaire | 2 | S | G | G | — | G | G | — | Ultima IV (S27; R3 game), Mount & Blade (edge). Choice steps with grants. Not blocked: GD1
1.6 (:1367) Classless start | 1† | S | G | G | — | G | G | — | Underrail† (S31). Class is an option set, never an engine concept; no class options must validate
1.7 (:1368) Aptitude as a second build axis | 1† | S | S | G | — | G | S | — | Arcanum† (S29). A derived `Int` stat [surf]; evaluated only inside fights [t137] (A.1)
1.8 (:1369) Party member created for a fee | 1 | — | G | G | G | G | G | — | Pillars (S10). Creation callable mid-game by an action; the fee is a page action on an item or variable
1.9 (:1370) Face and body from parts | 3 | — | — | — | — | H | — | H | Kingdom Come (S13). X4 composes parts from chosen ids; spec §22 #4
```
**Range-table rows 2.x (FP 2 Progression, `:1372–1383`)**:
```
2.1 (:1376) XP and levels | 1 | S | G | G | G | G | G | — | Fallout (S17), BG3 (S24). Spec §3.4's `(level, grants[])` table is absent; `level_up` reserved ([ui] U8); no award action [pages]
2.2 (:1377) Quest-only XP | 1 | — | G | G | G | — | G | — | Pillars (S10). XP sources are authored awards; kill XP is a ruleset option, not built in
2.3 (:1378) Skill-by-use | 2 | S | G | G | H | — | G | H | Morrowind (S22). `HookMutation::SetBaseStat` exists; needs AfterRoll dispatch [hooks]. Not blocked: GD3, F14
2.4 (:1379) No XP and no levels | 2 | — | S | S | — | S | S | — | Dungeon Master (S28). Today's behaviour. Not blocked: GD3 keeps progression optional
2.5 (:1380) Perks and passive-skill trees | 1 | S | G | G | — | G | G | — | Fallout (S17), DOS2. Needs permanent effects [eff] and choices with prerequisites
2.6 (:1381) Multiclassing | 1 | S | G | G | — | G | G | — | BG3 (S24), Kingmaker (S11). Progression per option set, several at once
2.7 (:1382) Trainers and faction gates | 2 | — | G | G | G | G | G | — | Morrowind (S22). An action grants; the gate is a check. Not blocked
2.8 (:1383) Separate discovery XP | 1† | — | G | G | G | — | G | — | Underrail† (table only). A second XP stat awarded by action, as 2.2
```
**Related range-table A rows** (`:1568–1572`): A.1 stats and derived stats outside fights (`:1568`); A.2 rests and per-rest pools (`:1569`); A.4 conditions that read tags (`:1571`); A.5 permanent and while-equipped effects (`:1572`).

## 3. Range of designs

From `docs/research/T169/README.md` (R19b primary; R19a only where V12 confirmed) and `R19b-deep.md`:
- Creation inputs vary by axis: rolled dice with rerolls (Akalabeth, S2; `README.md:158`), bonus-point allocation (Wizardry; `R19b-deep.md:85`), point-buy caps (Fallout's seven statistics sum to 40, S17; `README.md:159`), standard array/point-buy (BG3; `R19b-deep.md:86`).
- Race + class + background packages: Pillars asks "race, background, stats, and class" (S10); NWN offers "race, class and appearance" (S15) (`README.md:160`).
- Origin/pre-made: DOS2 ships "Six pre-made characters" (S23) or a custom one; Disco's three archetypes allocate skills differently (S6) (`README.md:161`); Dragon Age origins are table-only.
- Lifepath questionnaire: Mount & Blade past/sex multiple-choice (S16); Ultima IV moral questions pick a class (S27) (`README.md:162`).
- Classless starts: Battle Brothers has no classes (S9); Underrail "is a classless system with multiple levels of customization" (S31); Kenshi starts with no skills (S14); Kingdom Come is classless (S13) (`README.md:163`; `R19b-deep.md:89`).
- Party creation for a fee: Pillars makes "player-created characters ... at inns, for a fee based on the level" (S10) (`README.md:165`); appearance/portrait setup appears in PoE and Morrowind (`R19a-deep.md:66`).
- Progression: XP and levels (Fallout perks and level-ups, S17; BG3 class levels, S24) (`README.md:171`); quest-only XP with no kill XP (Pillars, S10; `README.md:172`).
- Skill-by-use (Morrowind S22; Kenshi S14; Kingdom Come S13; `README.md:173`); no XP/levels at all (Dungeon Master S28; `README.md:174`).
- Perks/passive-skill trees (Battle Brothers S9; Fallout S17; DOS2 lets players "choose skills from as many as ten different families"; `README.md:175`); multiclassing (BG3 S24; Kingmaker archetypes S11; `README.md:176`).
- Separate "oddity" discovery XP (Underrail, table only; `README.md:178`).
- Tier-1 games named by the pack for these rows (`README.md:158–176`): creation — Fallout, BG3, Pillars, NWN, DOS2, Underrail, Dragon Age: Origins†; progression — Fallout, BG3, Pillars, DOS2, Pathfinder: Kingmaker.

## 4. Data today

### Schemas
`schemas/` holds 25 files, 23 of them `Document` variants (`crates/crpg-data/src/document.rs:529–599`); the two non-kind schemas are `placement.schema.json` and `action-signature.schema.json` (`crates/crpg-data/src/schema.rs:146–153`). No schema has a creation, progression, XP, level, class, race, prerequisite, perk or budget object (search below).

| Schema | Rust type | Fields touching these families |
|---|---|---|
| `schemas/ruleset.schema.json` | `Ruleset` `combat.rs:370–420` | `stats: Vec<StatDecl>` `:388`; `health_stat` `:390`; `attributes: Vec<String>` `:392`; `pools: Vec<ActionPoolTemplate>` `:394`; `abilities: Vec<Ulid>` `:398`; `round_ticks` `:401`; `initiative` `:404`; `creature_persistence` `:407`; `late_join` `:410`; `effects_on_exit` `:413`; `movement` `:416`; `preview` `:419` |
| (same) | `StatDecl` `combat.rs:82–90` | `name`, `kind: StatKindWire`, optional `derived: Option<ExprWire>`; `StatKindWire` `:59–80` has `Int, Fixed, Bool, Enum{enum_id,variants}, Tags, Dice`; `StatValueWire` `:100–125`; `ExprWire` `:128–175` supports literal/stat/add/subtract/multiply/divide/min/max (`schemas/ruleset.schema.json` `$defs.ExprWire`) |
| (same) | `ActionPoolTemplate` `combat.rs:220–230`; `RefreshWire` `:190–205`; `RestId` `:208–213` | `id: Ulid`, `max: u32`, `refresh: RefreshWire`; `OnRest(RestId)` `:196`; `OnTick(TickPeriod)` `:198`; `Never` `:200`; `OnTurnStart` `:192`; `OnRoundStart` `:194` |
| `schemas/creature.schema.json` | `Creature` `document.rs:139–170` | `stats: BTreeMap<String, Fx16_16>` `:154`; `tags: Vec<String>` `:156`; `faction: Option<Ulid>` `:161`; `inventory: Vec<Ulid>` `:165`; `model` `:169` |
| `schemas/item.schema.json` | `Item` `document.rs:175–197` | `stats` `:190`; `tags` `:192`; `model` `:196` |
| `schemas/effect.schema.json` | `Effect` `combat.rs:340–365` | `aim: EffectAimWire` `:353`; `mod_type: String` `:355`; `policy: PolicyWire` `:357`; `modifiers: Vec<EffectModifierWire>` `:359`; `duration_rounds: u32` (>=1, rounds only) `:361`; `grants: Option<Vec<String>>` `:364` |
| (same) | `EffectModifierWire` `combat.rs:319–338`; `EffectTargetWire` `:282–295`; `EffectOpWire` `:297–305`; `PolicyWire` `:307–317` | `id, target (Roll/Dc/Stat{stat}), op (Add/Set), value, priority, name`; policies `StackAll`, `HighestBonusWorstPenalty`, `HighestPriorityPerName` |
| `schemas/ability.schema.json` | `Ability` `combat.rs:649–705` | `dice`, `attribute`, `outcome_table`, `damage`, `cost: u32` `:672`, `extra_costs: Vec<AbilityCost>` `:674`, `ends_turn`, `effect: Option<Ulid>` `:681`, `defense`, `natural_die` `:686`, `requires_target`, `allow_self_target`, `recovery_ticks` `:693`, `repeats_in_real_time` `:696`, `bonus_stats: Option<Vec<String>>` `:699`, `range` `:704` |
| (same) | `AbilityCost` `combat.rs:260–266` | `pool: Ulid`, `amount: u32` |
| `schemas/campaign.schema.json` | `Campaign` `document.rs:17–47`; `PlayerSlot` `:50–67`; `EntryPoint` `:70–85` | `entry: EntryPoint` `:41`; optional `players: Option<Vec<PlayerSlot>>` `:44`; slot `slot`/`controls` |
| `schemas/placement.schema.json`, `placements.schema.json` | `Placement` `document.rs:424–448`; `PlacementsDocument` `:462–474` | `prefab: Ulid` `:439`; `overrides: BTreeMap<String, OverrideValue>` `:443`; `tags` `:446`; `OverrideValue` `types.rs:191–208`; override fields limited to `stats`, `faction`, `inventory`, `model` `inventory.rs:456–459` |
| `schemas/variables.schema.json` | `VarDecl` `types.rs:247–269`; `VariableScope` `:233–245` | `name`, `value_type`, `default: DataValue` (`types.rs:163`), `scope`, optional `replicated` |
| `schemas/ui.schema.json` | `UiDocument` etc. `ui.rs` | reserved creation/progression shells only: `UI_SCREEN_KINDS` includes `"level_up"`, `"character_creation"` `ui.rs:38–46`; `UI_SECTION_TYPES` includes `"choice_steps"` `:48–57`; `UiScreenKind::LevelUp` `:440`; `CharacterCreation` `:444`; `UiSection::ChoiceSteps` `:341` (doc comments "Reserved until the ... data families exist" `:340`, `:439`, `:443`); `validate` reports them as `reserved_kind` `validation.rs:1222–1230`, `:1386–1388`, `:1679–1682` |
| `schemas/actions.schema.json` | `ActionsDocument` `actions.rs:23–38`; `OperationSignature` `:42–50`; `OperationTarget` `:54–60`; `TriggerDeclaration` `:66–70` | declarations of page actions/checks, operation signatures (`action_id`, `target`, `parameters`) and custom trigger ids; no creation/level-up/equip/rest operation is declared anywhere in the repo today (this family is the place F2's "operation signatures for creation commit, level-up, equip and rest" would go per `docs/adr/0039-crpg-range-and-scope.md:1824`, `:1234–1248`) |
| `schemas/graph.schema.json`/`triggers.schema.json` | `EventGraph`, `Trigger`, `NodeBody` `ir.rs` | `EXECUTABLE_SET` pages today: triggers `death`, `quest_state_change`; nodes `action`, `check`, `wait`; actions `[quest.set]`, checks `[quest.is]` (`ir.rs:304–310`, `:277–290`). `ENGINE_NAMESPACES` already lists `create` and `level` (`ir.rs:312–315`) |

### What is absent
- **Search:** `grep -rniE "\b(xp|experience|level_?up|level|progression|creation|premade|pre-made|prerequisite|perk|multiclass|point.?buy|budget|while.equipped|permanent)\b" crates/crpg-data/src schemas`.
  Hits only: `ui.rs:37,43,340,439–440,443,552,1391` and `schemas/ui.schema.json:571,573,699` (reserved UI kinds above); `validation.rs:1679–1681` (reserving them); `ir.rs:312` (engine namespaces `create`, `level`); `action_signatures.rs:434` ("node budget", unrelated); `"preserved"` comments (`actions.rs:24`, `combat.rs:349,379,658,750,783`, `action_signatures.rs:550–551`).
- **Not found:** any creation-step type/vocabulary, point-buy or stat budget, creation package/race/class/background, pre-made/origin list, progression table, XP stat, level field, grant/choice/prerequisite/multiclass list, perk tree, permanent-effect or while-equipped flag, or creation/level-up/equip/rest operation signature in `crates/crpg-data/src/` or `schemas/`.
- **Grants today** exist only as `Effect.grants` on an attached effect (`combat.rs:364`), not as progression/creation grants; `Effect.duration_rounds` is rounds-only (`combat.rs:361`).
- **Classes/options:** no option-set or class concept in any schema; `ruleset.schema.json` has `stats`, `attributes`, `abilities` only (`combat.rs:388–398`).

## 5. `not_executed` rows

Table `NOT_EXECUTED` at `crates/crpg-data/src/runnable.rs:74–352`. Search for rows naming these families:
`grep -rniE "creation|progression|level_up|point_buy|prerequisite|premade|pre-made|xpe|experience" crates/crpg-data/src/runnable.rs` returned no matches (not found). Every row with owner `F3`:

| Family | Value path (`pattern`, condition) | Status text | Owner | Lines |
|---|---|---|---|---|
| `crpg.placements` | `/placements/*/overrides/~1inventory` (Present) | `no run time reads a placement's inventory override` | `F3` | `runnable.rs:82–88` (status `:86`, owner `:87`) |
| `crpg.placements` | `/placements/*/prefab` (RefersTo `ObjectKind::Item`) | `a placed item creates no entity` | `F3` | `runnable.rs:96–102` (`:100`, `:101`) |
| `crpg.ruleset` | `/stats/*/kind` (NotIn `["int"]`) | `no rule reads a stat that is not int` | `F3` | `runnable.rs:194–200` (`:198`, `:199`) |
| `crpg.effect` | `/grants` (Present) | `no rule reads the tags an effect grants` | `F3` | `runnable.rs:215–221` (`:219`, `:220`) |
| `crpg.creature` | `/inventory` (NonEmpty) | `no run time reads a creature's inventory` | `F3` | `runnable.rs:222–228` (`:226`, `:227`) |
| `crpg.item` | `/stats` (NonEmpty) | `no run time reads an item's stats` | `F3` | `runnable.rs:229–235` (`:233`, `:234`) |

Adjacent row owned by another row (rest, named by F2/F3): `crpg.ruleset` `/pools/*/refresh/type` In `["on_rest"]` — `no rest refreshes this pool yet`, owner `F0i`, `runnable.rs:201–207` (`:205`, `:206`). Its predicate is `not_executed_findings` (`runnable.rs:400`) called by `validate_runnable` (`runnable.rs:656`).

## 6. What F3 will read

**`crpg-rules`** (`crates/crpg-rules/src/`):
- Stats: `StatValue` `stats.rs:51`; `StatKind` `stats.rs:69`; `Expr` `stats.rs:96`; `StatDefinition { id, kind, derived }` `stats.rs:117`; `StatBlock` `stats.rs:202`; bounds `lib.rs:42–74` (1024 stats, 1024 tags, 4096 modifiers, 4096 nodes, depth 32/128, etc.).
- Derived stats: graph validation at `ModifierPipeline::new` `modifier.rs:336`; `eval_expr` `derived.rs:164`; `find_cycle` `derived.rs:230`; `over_depth_stat` `derived.rs:293`.
- Modifiers/conditions: `ModifierTarget` `modifier.rs:55`; `ModOp` `modifier.rs:73`; `ConditionExpr` `modifier.rs:97`; `Modifier` `modifier.rs:110`; `StackingPolicy` `modifier.rs:131`; `ModifierPipeline` `modifier.rs:235`; `query` `modifier.rs:543`; `query_numeric` `modifier.rs:590`.
- Pools and rests: `ResourcePoolId` `resource.rs:24`; `RestId` `resource.rs:31`; `RefreshTrigger` (including `OnRest(RestId)` `:46`, `Never` `:50`) `resource.rs:40–51`; `RefreshEvent` (`Rest(RestId)` `:69`) `resource.rs:63–72`; `ResourcePool` `resource.rs:80`; `refresh` `resource.rs:206`; `set_max` `resource.rs:238`; `resolve` `resolution.rs:480`.
- Effects today map to `Modifier`/`ModifierTarget::Stat`/`Roll`/`Dc` (`modifier.rs:55–60`); `ConditionExpr` (`modifier.rs:97–108`) is the existing tag condition shape named by ADR-0039 A.4 (`docs/adr/0039-crpg-range-and-scope.md:1571`).

**`crpg-sim`** (`crates/crpg-sim/src/`):
- Creature records: `CreatureState` `creature.rs:49–66` (`placement`, `ruleset`, `attributes: Vec<(String,i32)>`, `fixed: Vec<(String,Fx16_16)>`, `health`, `max_health`, `pools: Vec<ResourcePool>`, `suspended: Vec<SuspendedEffect>`, `tags`, `faction`); `SuspendedEffect` `creature.rs:28–36`; `register_creature` `creature.rs:156`.
- Combat definition converted from authored ruleset/ability/effect: `CombatDefinition` `combat/definition.rs:516–568` (health_stat, attribute_names, derived, pools, abilities, effects); `DerivedStat` `:144`; `EffectDefinition` `:430–446` (`duration_rounds` `:442`, `grants` `:445`); `PoolTemplate` `:450–459`; `AbilityDefinition` `:461–514`; `Lifecycle` `:957`; `CombatState` `:973`.
- Authored-to-sim conversion: `convert_refresh` `combat/convert.rs:33`; `read_creature_stats` `combat/convert.rs:65`; `int_stats` `combat/convert.rs:150`; `convert_formula` `combat/convert.rs:187`.
- Rules view outside encounters (A1.8): `RulesView` `combat/rules_view.rs:22`; `record_view` `combat/rules_view.rs:72`; `RecordCheck` `combat/rules_view.rs:181`; `roll_check` `combat/rules_view.rs:220`.
- Operations: `Operation` `operation/mod.rs:58–69` (`id`, `actor`, `target`, `args: BTreeMap<String, DataValue>`); `OperationRefusal` `operation/mod.rs:122–145`; constants `AREA_TRAVEL` `:41`, `COMBAT_USE_ABILITY` `:44`, `COMBAT_END_TURN` `:46`, `COMBAT_STOP` `:48`, `REST_TAKE = "rest.take"` `:51`; `MAX_OPERATION_UNITS` `:54`.
- Registry: `TargetRule` `operation/registry.rs:21`; `OperationHandler` `:33`; `HandlerBinding` `:46`; `OperationRegistry` `:78`; `new` `:98`; `builtins` `:165`; `admit` `:192`; `RegistryError` `:240`.
- Handler context: `Store` (16 stores incl. `Creatures`, `Quest`/campaign) `operation/context.rs:17–55`; `Scope` `:97`; `StoreSet` `:108`; `OperationContext` `:134`; `read` `:193`; `stage` `:202`; `read_campaign` `:211`; `stage_campaign` `:226`; `refresh_record_pools` `:243`.
- `rest.take`: precondition `rest_precondition` `operation/builtins.rs:141`; run `rest_run` calls `refresh_record_pools(actor, RefreshEvent::Rest(RestId(*rest)))` `:152–164`; table row `:225`. Campaign-level operations: `CampaignState` `campaign.rs:31`; `Campaign` `campaign.rs:147`; `apply_operation` `campaign.rs:333`.

## 7. How a family is added

What T189 (`crpg.actions/1`) actually touched (`git show --stat 9acb3123`, `2c9927cc`, `fd6cc349`):

**Schema and document envelope**
- New module `crates/crpg-data/src/actions.rs` (183 lines): `ActionsDocument` (`:23–38`), `OperationSignature` (`:42–50`), `OperationTarget` (`:54–60`), `TriggerDeclaration` (`:66–70`), `declares` (`:81–93`), `validate_actions_local` (`:97–183`). Exported at `lib.rs:9`, `lib.rs:29`.
- `Document::Actions` variant `document.rs:596–598`; `validate_local` arm `document.rs:643`.
- Schema file `schemas/actions.schema.json` (218 lines) generated by `schema.rs:145`; generator count comment 25 at `schema.rs:90`.
- Migration registry entry `"crpg.actions" => 1, edges: &[];` `migrations/mod.rs:81` (sorted after `crpg.ability`); count comment at `migrations/mod.rs:76–78`.

**Loader, layout and classifier**
- Layout arm `Document::Actions(_) => family(p, "actions/")` `loader.rs:246`; predicate `family` `loader.rs:202–205`; shared classifier `validation.rs:364` (`campaign_document_path`, `campaign_document_path` predicate `:350–366`). Load order unchanged: `load_campaign` limits → paths → read/migrate → layout → engine → index → locks (`loader.rs:371–396`).

**Index and inventory**
- No `ObjectKind` or `Ulid` identity (actions documents have no `id`/`slug`/`name`, `actions.rs:23–38`), so `build_index` adds nothing; the explicit match arms are `inventory.rs:1351` (`Document::Actions(_) => {}`, no typed references) and validation's reference walker `validation.rs:2189–2190` ("No identity or reference: `walk_namespaces` is its only rule").
- `crpg-game` content digest lists `Document::Actions(_) => true` `crates/crpg-game/src/digest.rs:39`; compiler reads actions for operation signatures `crates/crpg-game/src/operations.rs:61`.

**Validation**
- `DiagnosticCode::DuplicateNamespace` `validation.rs:151–152`, word `"duplicate_namespace"` `validation.rs:220`.
- Cross-document `walk_namespaces` `validation.rs:1736–1761`, wired into `validate`.
- Runnable check `validate_runnable`: first actions document per namespace `runnable.rs:479–490`; per-id `declares` lookup `runnable.rs:564–574`.
- Read-time diagnostics and limits in `actions.rs:97–183` (namespace grammar `:100`, engine namespace `:105`, list length 1024 `:111–121`, id grammar/namespace `:135–156`, duplicate id `:164`, signature store `:172–180`).

**Locks and limits**
- No lock schema, lock edge or lock validator changed: T189 diff has no `package.rs`, `campaign.lock` or `assets.lock` change; `migrations/mod.rs:81` has `edges: &[]`; `check_locks` `loader.rs:329–357` untouched.
- Document cap is the campaign-wide 16 MiB `loader.rs:20–26`; list cap `MAX_ACTION_SIGNATURES = 1024` `action_signatures.rs:35` reused at `actions.rs:117`; id/parameter caps `action_signatures.rs:37–49`.

**Editor (`crpg-edit`)**
- T189b only: `schema_file_for` arm `Document::Actions(_) => "actions.schema.json"` `crates/crpg-edit/src/intent/schema.rs:60`; `diagnostic_hint` arm for `DuplicateNamespace` `crates/crpg-edit/src/intent/hints.rs:173–175`; test row `crates/crpg-edit/tests/intent_fields.rs`.
- T189 added no create/edit recipe (explicitly out of scope in `tasks/T189.md:437–438`); later T214a recipes now exist: kind list `crates/crpg-edit/src/intent/recipes.rs:48`, hints `:52`, fields/set ops `:551`, create dispatch `:629`, `compile_actions` `:1939–2012`; document fields `crates/crpg-edit/src/intent/fields.rs:150–360`; reference resolution `crates/crpg-edit/src/intent/refs.rs:92`, `:154–156`; page vocabulary `crates/crpg-edit/src/intent/pages.rs:37–70`; tests `crates/crpg-edit/tests/intent_actions.rs`.

**CLI (`crpg-cli`)**
- `is_schema_stem` adds `"actions"` `crates/crpg-cli/src/main.rs:567–598` (`:587`); pinned stems `crates/crpg-cli/tests/stems_and_props.rs:121–137` (`NEW_STEMS` length 8, `"actions"` `:125`); `crpgc schema actions` test at `:139–170`.

**Fixtures, tests and goldens**
- New suites: `crates/crpg-data/tests/actions_document.rs` (629 lines; fixture text inline at `:68–83`, existing campaigns unchanged `:592–615`) and `actions_document_contract.rs` (two-keys, `D_TEXT` at `:19`).
- Updated pins: `schema_drift.rs:10–13` (`NAMES` 25), `:273`; `schema_annotations.rs:58–62`, `:715`; `support/migration_gate.rs:514–521`; `validation.rs:1525–1526`; `loader.rs:371`; count pins listed in `tasks/T189.md:330–352` (ten `versions.len()` 22→23, nine `schemas.len()` 24→25 files incl. `combat_content`, `kernel_surface`, `kernel_surface_contract`, `lifecycle_fields`, `lifecycle_fields_contract`, `migration_coverage`, `props`, `srd_content`, `ui`, `ui_contract`, `preview_fields`, `rt_fields`).
- No fixture file was added under `tests/fixtures/` or `campaigns/`; no golden under `crates/*/goldens` or `tests/goldens` changed (`git show --stat 9acb3123` lists none; `actions_document.rs:592–615` asserts the four shipped campaigns and fixture A unchanged).
- Docs updated: `docs/architecture/crpg-data.md:907–965`, `crates/crpg-data/AGENTS.md:623–645`, `crates/crpg-cli/AGENTS.md:210`, `docs/architecture/crpg-cli.md:1101`.

## 8. Compatibility

**Current-tag optional additive fields (D32c, T186).**
- Rule: `crates/crpg-data/AGENTS.md:45–60` — reject unknown fields except the listed optional-missing fields; "A field may join a family at its current version, with no tag change and no migration edge, when (i) it is optional-missing, (ii) absence means exactly the behaviour before the field existed, and (iii) every existing document decodes to the same value with an unchanged canonical encoding (T136a). An additive enum variant is the same rule: no existing document can hold it, so it joins at the current tag (T136b, D32c)."
- D32c answer (`tasks/DECISIONS-D32-DRAFT.md:25–33`): dropped three version bumps and extended the no-bump rule to additive enum variants.
- T186 application (`tasks/T186.md:50–68`): `players` and `replicated` are `Option<...>` with `skip_serializing_if = "Option::is_none"`; "every existing document decodes to `players: None` / `replicated: None` and re-encodes byte-identically ... no migration edge"; `Option<bool>` is used so an authored `false` round-trips and a `set` then `remove` works (citing `Ability.repeats_in_real_time` `combat.rs:696`). T189 repeated this for future handler fields at `crpg.actions/1` (`tasks/T189.md:66–70`; `crates/crpg-data/AGENTS.md:639–645`).
- The optional-missing list is explicit in `crates/crpg-data/AGENTS.md:45–53`; any new F2 optional field must be added there (and to any hand-written decoders, as `actions.rs` does for its tagged enums).
- New family tag: `crpg.actions/1` was added at version 1 with no existing document affected (`migrations/mod.rs:81`; T189 B-5 `tasks/T189.md:194–195`; test `crates/crpg-data/tests/actions_document.rs:592–615`).

**Goldens, fixtures and snapshots that pin the documents F2 touches** (ruleset, creature, item, effect, ability, ui, campaign; actions schema has no fixture/golden):
- Authored trees: `rulesets/minimal-d6/` (`ruleset.json`, `roll_under.json`, `strike.json`), `rulesets/srd-lite/` (`ruleset.json`, `focus.json`, `heavy.json`, `focusing.json`, outcome tables), `campaigns/fixtures/combat_basic/`, `campaigns/fixtures/combat_srd/` (creatures, abilities, effects, outcome_tables, rulesets, locales), `campaigns/demo/adventure/`, `campaigns/demo/walk/` (creatures, rulesets, encounters, abilities). Loaded/pinned by `crates/crpg-data/tests/combat_content.rs:18–26,95`, `srd_content.rs:94,164`, `kernel_surface.rs:27–35,933`, `ability_range.rs:23,92`, `lifecycle_fields.rs:28`, `actions_document.rs:596–603`.
- Data fixtures and snapshots: `crates/crpg-data/tests/fixtures/` (`one_area_one_creature`, `broken_references`, `migration_v1/campaign/{creatures,items,rulesets,abilities,outcome_tables,...}`, `expected.json`, `compile_expected.json`, `migrations.json`) and `crates/crpg-data/tests/snapshots/` (`broken_references.compile.json`, `broken_references.diagnostics.json`, `migration_v1_campaign.compile.json`, `one_area_one_creature.compile.json`), read through tests `migration_coverage.rs`, `migration.rs`, `validation.rs`, `loader.rs`, `props.rs`.
- Schema pins: `crates/crpg-data/tests/schema_drift.rs:10–13` (`NAMES` 25 with `"actions"`), `:273`; `schema_annotations.rs:58–62`, `:715`; count pins `versions.len() == 23` / `schemas.len() == 25` in `lifecycle_fields.rs:431`, `preview_fields.rs:414`, `rt_fields.rs:374`, `props.rs:257,264`, `kernel_surface.rs:1371`, `kernel_surface_contract.rs:1632`, `lifecycle_fields_contract.rs:631`, `migration_coverage.rs:18–22`, `srd_content.rs:1046,1061`, `ui.rs:1548,1560`, `ui_contract.rs:2941,2949`, `schema_annotations.rs:715` (`tasks/T189.md:330–352`).
- Replay/combat goldens: `crates/crpg-testkit/goldens/{combat_basic,replay_basic,srd_lite}_rust-1.98.0_{x86_64-pc-windows-msvc,x86_64-unknown-linux-gnu}_test-default.golden` (verified by `crates/crpg-testkit/tests/replay_golden.rs:25–35`; fixtures `campaigns/fixtures/combat_basic` and `combat_srd` loaded in `crates/crpg-testkit/tests/game_definition.rs:22–23`).
- Sim goldens: `crates/crpg-sim/tests/goldens/{history_v1,history_v2,history_v3,movement_v1,surface_v1}.{x86_64-pc-windows-msvc,x86_64-unknown-linux-gnu}.txt`, verified by `crates/crpg-sim/tests/history_golden.rs:1–16`, `history_v2_golden.rs:1–13`, `history_v3_golden.rs:1–13`, `surface_golden.rs:1–14`, `movement_golden.rs:1–11`; operation-path equivalence `operation_golden.rs:1–9`.
- Fixture text for actions is inline (`crates/crpg-data/tests/actions_document.rs:68–83`); `grep -rn "actions" crates/crpg-data/tests/fixtures crates/crpg-testkit/goldens crates/crpg-sim/tests/goldens` returned no matches (not found).

## 9. Risks and open questions

- D106 allows F2/F3 early, but each contract must list what it assumes of unwritten F0 contracts (`tasks/DECISIONS-D106.md:5`); F2 depends on F1, F0b, F0q, F0s and F3 on F2, F0a, F0b, F0c-1 (`docs/adr/0039-crpg-range-and-scope.md:1824–1825`).
- Creation steps must be a closed additive vocabulary at the current tag; `roll` and `choose` are reserved names, and an unknown kind must fail at read time with a positioned error naming the kind (`docs/adr/0039-crpg-range-and-scope.md:435–440`); current read-time failures are `DataError::Malformed` (`crates/crpg-data/src/error.rs:26–31`; `actions.rs:97–183`).
- Progression must be optional and event-driven, with grants usable by an action as well as a level threshold (`docs/adr/0039-crpg-range-and-scope.md:447–451`).
- F6 requires two rulesets of different shape — `srd-lite` with levels/classes/spell slots per rest/reactions and T109 classless percentile/AP/point-buy/perks (`docs/adr/0039-crpg-range-and-scope.md:1830`; `tasks/DECISIONS-D86.md:21`); today only `rulesets/minimal-d6/ruleset.json` and `rulesets/srd-lite/ruleset.json` exist and `Ruleset` has no level/class/XP field (`combat.rs:370–420`).
- Spec §3.4's `(level, grants[])` table is absent; `level_up` is reserved (`docs/adr/0039-crpg-range-and-scope.md:1376`), and `character_creation` / `level_up` screen kinds plus `choice_steps` are refused by `validate` as `reserved_kind` today (`ui.rs:37–46`, `:439–444`, `:340–341`; `validation.rs:1386–1388`, `:1679–1682`).
- Operation signatures for creation commit, level-up, equip and rest are in F2's row (`docs/adr/0039-crpg-range-and-scope.md:1824`); the declaration family `crpg.actions/1` exists (`actions.rs:42–50`), but `create` and `level` are already engine namespaces (`ir.rs:312–315`) and the sim registry holds only combat/rest/travel built-ins (`operation/mod.rs:41–51`, `operation/registry.rs:165`).
- `Effect.duration_rounds` is rounds-only and at least one (`combat.rs:361`); permanent and while-equipped effects, and GD9 item-instance stats, are absent (`docs/adr/0039-crpg-range-and-scope.md:474–477`, `:1572`; creature/item carry prefab stats only `document.rs:154`, `:190`).
- `validate_runnable` still warns on surfaces F2 touches: placement inventory override, placed item entity, non-`Int` stat kinds, effect grants, creature inventory, item stats (`runnable.rs:82–102`, `:194–235`); the ADR says the manager schedules deleting each row when wired (`docs/adr/0039-crpg-range-and-scope.md:1255–1268`).
- Any new document family changes the 23-family / 25-schema counts pinned across ~20 test files (`tasks/T189.md:304–352`; `crates/crpg-data/tests/schema_drift.rs:10–13`) and must be classified in the exhaustive content-digest match (`crates/crpg-game/src/digest.rs:17–45`).
- Existing campaigns' validate/validate_runnable output and all fixture trees/goldens are frozen for T189 and by the replay rules (`tasks/T189.md:194–195`, `:322–325`, `:375`; `crates/crpg-data/tests/actions_document.rs:592–615`; `crates/crpg-testkit/tests/replay_golden.rs:1–9`).
- Classless start: "Class is an option set, never an engine concept; no class options must validate" (`docs/adr/0039-crpg-range-and-scope.md:1367`); no option-set type exists today (search section 4).
- L4 requires creation/level-up commands to be server-validated and refused with a typed error changing nothing (`docs/adr/0039-crpg-range-and-scope.md:285–290`); the handler context already offers `read`/`stage` and budgeted units (`operation/context.rs:193–204`).
- `RestId` and `OnRest` exist (`combat.rs:190–208`; `crates/crpg-rules/src/resource.rs:40–51`) but the `on_rest` pool row is owned by F0i (`runnable.rs:201–207`), and rest kinds/recovery/clock cost are left to F2/F3 (`docs/adr/0039-crpg-range-and-scope.md:694`).
- New optional fields must join the explicit optional-missing list (`crates/crpg-data/AGENTS.md:45–53`); a new `Document` variant also needs a representative in `crates/crpg-data/tests/support/migration_gate.rs:514–521` (T189 precedent).
- F2 is data only, and F6 runs after F3 and F5 (`docs/adr/0039-crpg-range-and-scope.md:1824`, `:1830`); no creation/progression runtime or page action exists today (`EXECUTABLE_SET` `ir.rs:304–310`).

## Agent log
- 2026-12-27 (UTC) · opencode-go/deepseek-v4.1-flash + T171a1-facts · Recorded the T171a1 fact pack: the creation/progression requirements, prototype range, existing combat-stat substrate, F3 read surfaces, the `crpg.actions/1` family-addition precedent and compatibility pins.
