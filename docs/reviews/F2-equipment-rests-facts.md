# T171a2-facts: equipment and rests fact pack (ADR-0039 F2, docs only)

## 1. Header

- Base commit: `c88399bcf45152ecb5f7f452a1a107bd76dc7f86` (`git rev-parse HEAD`; working tree clean before this file).
- Date: 2026-12-27 (UTC) (`date -u +%F`).
- `wc -l crates/crpg-data/src/*.rs` (total 13101):

```
   801 crates/crpg-data/src/action_signatures.rs
   183 crates/crpg-data/src/actions.rs
   420 crates/crpg-data/src/canonical.rs
  1861 crates/crpg-data/src/combat.rs
   806 crates/crpg-data/src/document.rs
   176 crates/crpg-data/src/error.rs
   237 crates/crpg-data/src/introspection.rs
  1386 crates/crpg-data/src/inventory.rs
   681 crates/crpg-data/src/ir.rs
    44 crates/crpg-data/src/lib.rs
   429 crates/crpg-data/src/loader.rs
   296 crates/crpg-data/src/package.rs
   256 crates/crpg-data/src/pointer_edit.rs
   849 crates/crpg-data/src/runnable.rs
   155 crates/crpg-data/src/schema.rs
   299 crates/crpg-data/src/types.rs
  1456 crates/crpg-data/src/ui.rs
  2766 crates/crpg-data/src/validation.rs
```

## 2. What is asked

ADR-0039 (`docs/adr/0039-crpg-range-and-scope.md`), follow-on contracts:

- F2 row, line 1824: "**T171a**: data families: creation (steps, budgets, packages, pre-mades); progression (tables, XP stats, grants, choices, prerequisites, several at once); equipment (ruleset slots, item slot tags, while-equipped effects, item-granted abilities, item as ability cost, item stats in expressions); rests (kinds, refresh, recovery, clock cost); reactions (triggers, reaction pool); damage routing; permanent effects; target stats in a roll; conditions (a data shape for tag and stat conditions, read through the rules view; R3 C1, F10); the operation signatures for creation commit, level-up, equip and rest (A1.1); GD1, GD3, GD5, GD7, GD9, GD12; each family shaped for F6's two rulesets (D86 Q8). May split per family". Crate `crpg-data`; depends on F1, F0b, F0q, F0s (line 1824).
- F3 row, line 1825: "**T171b**: run time for F2: stats, derived stats and effects outside fights on creature records; item instances, inventory and equipment state; creation commit, level-up and equip as operations (A1, L4); rest kinds on `rest.take` and the campaign clock (A1.6, A2.1, GD10, GD12); the reaction window in both modes; damage routing; tag conditions read through the rules view (A1.8)". Crate `crpg-sim`; depends on F2, F0a, F0b, F0c-1 (line 1825).
- F6 row, line 1830: "**T171f**: exercise every F2 family with two rulesets of different shape (D86 Q8): `srd-lite` with levels, classes, spell slots per rest and reactions ([plan T078] pulled forward); T109 as a classless ruleset with percentile skills, action points, point-buy and perks"; crate `rulesets/`; depends on F3, F5 (line 1830).
- L5, lines 292–299: families are "the smallest data shape two different rulesets need"; test is the two rulesets of D86 Q8 (line 295–299).

D86 (`tasks/DECISIONS-D86.md`):

- Q8 answer, line 21: "**(b) Two: `srd-lite` extended (levels, classes, spell slots per rest, reactions) and T109 as a classless percentile/action-point/point-buy/perk ruleset.**"
- North-star slice steps, lines 44–52: "5. **Equip** a found item whose while-equipped effect changes a stat. 6. **Rest** and recover a resource." Also step 1 "starting equipment" (line 46) and line 63 "Steps 1, 2 (odds and one-shot), 4, 5, 6, 7 and 9 are missing or partial."
- D106 (`tasks/DECISIONS-D106.md:5`): F2 and F3 may start early; "each F2 and F3 contract lists what it assumes of the unwritten F0 contracts."

ADR G items bearing on these families:

- G3, lines 194–202 (tier-1 requirement rule; `1A` covers D85's T171 list, line 200).
- G4, lines 204–207 (tier-2 guard carried by the owning contract).
- G7 (c), lines 228–233: one-shot checks; AT37, lines 255–257: "a while-equipped effect that raises the skill raises the odds."
- GC3, lines 388–394: steps "5. equip a found item whose while-equipped effect changes a stat; 6. rest and recover a resource".

ADR GD items F2/F3 name (concern items, rests or the clock):

- GD1, lines 435–439 (creation steps additive; not equipment/rest but F2 names it at 1824).
- GD3, lines 447–450 (progression optional/event-driven; F2 names it).
- GD5, lines 456–458 (reaction triggers; F2 names it).
- GD7, lines 464–467 (damage routing; F2 names it).
- GD9, lines 474–476: "**Item instances carry their own stats** (T171) beside the prefab's. An instance with no changes stores nothing extra."
- GD10, lines 478–481: "**A campaign clock** (T171 rest; F17 travel). Rest and travel advance a campaign-scope counter in game-time units: the campaign clock (A2.1)."
- GD12, lines 487–493: "**Clock, scheduler and action economy stay separate** (T171, and every contract that adds a cost or a timing rule) ... the campaign clock (A2.1, GD10), the encounter timeline and its advance policy (ADR-0029), or the action economy (pools and costs)."

ADR A items and foundation text:

- A.1, line 1568 (stats/derived stats outside fights; Rows 1.7, 7.8, 12.3).
- A.2, line 1569: "**Rests and per-rest pools** | 1A | ... ADR-0029 K6 d20 "spell slots per rest"; row 6.10. [rest]".
- A.3, line 1570 (abilities and checks outside fights).
- A.4, line 1571 (conditions that read tags; "no `crpg-data` shape carries a condition (`combat.rs:317–335`)").
- A.5, line 1572: "**Permanent and while-equipped effects** | 1A | ... Rows 2.5, 8.1; spec §3.2 durations. [eff]".
- A1.6, lines 679–697: `rest.take` with a `RestId` argument refreshes the actor's `OnRest` pools through `RefreshEvent::Rest`; refused during an encounter; "Rest kinds, recovery and clock cost stay with F2 and F3 (GD10)."
- A1.10, lines 766–771: "One is expected: item instances, inventory and equipment (GD9; F2, F3), which add one version (v6) with F5."
- A2.1, lines 788–793: campaign scope owns "the campaign clock (GD10)".
- A3.1, lines 951–957: placement overrides `/stats/<k>`, `/faction`, `/inventory`, `/model`; "`/inventory`, `/model` and item and prop overrides have no run-time reader yet; they stay valid content and are `not_executed` warnings (F0q) until F2/F3 and the client's model loading read them".
- L4, lines 285–290: rules run on the server, "This covers character creation, level-up, equip, rest and reaction choice."

Range table rows 8.x (lines 1459–1468):

- 8.1 Equipment slots, line 1461: tier `1A`, K S, D G, Sim G, Scr G, Cli G, Ed G; "D85 T171 list; spec §17.3 "equipping one weapon" ... [inv]".
- 8.2 Weight and encumbrance, line 1462: tier `1`; "BG (S20); New Vegas' ammo weight is tier 3. A derived stat over carried items' stats: expressions cannot read items".
- 8.3 Durability and repair, line 1463: tier `3`, D —, Sim H, Scr H, Cli H, Ed —, X H; "GD9 instance stats plus hooks".
- 8.4 Containers and shared stash, line 1464: tier `1`; "Containers are [plan T076] (M8); the stash is a roster-level container".
- 8.5 Per-zone armour, layered clothing, line 1465: tier `2`; "Not blocked: GD7, slots that take several items by layer".
- 8.6 Grid inventory, line 1466: tier `3`, X H; "Item size stats, X4 grid, X1/X3 fit check".
- 8.7 Items that grant abilities (weapons), line 1467: tier `1A`; "Spec §17.2 item 3 and §17.3: the attack comes from the one weapon".
- 8.8 Item use, consume, combine, line 1468: tier `2`; "Use and consume are data (item as ability cost, T171); combining is a hook."

Range table rows A.x (lines 1568–1577): A.1 line 1568; A.2 line 1569; A.3 line 1570; A.4 line 1571; A.5 line 1572; A.6 line 1573 (campaign variables at run time); A.7 line 1574 (party roster); A.8 line 1575 (ruleset UI); A.9 line 1576 (areas drawn from data); A.10 line 1577 (odds preview).

Other rows named by F2/F3 that touch items, rests or the clock: 7.2 line 1449 (split endurance and health, GD7); 9.5 line 1478 (generated items, GD9); 10.8 line 1492 (time of day and schedules, GD10); 11.1 line 1500 (food, water, sleep, "Pools or stats plus the clock. Not blocked: GD10"); 11.6 line 1505 (travel time, GD10); 6.11 line 1441 (dice-pool rulesets; F20, K3(a)).

## 3. Range of designs

From `docs/research/T169/README.md` (the only design evidence; R19b is its source):

- Slots: "Kingdom Come has "16 item slots" with layering (S13). T1: none named." (README:242). R19a's slot line is only "Slots/paper doll: EOB/Morrowind" (`R19a-deep.md:114`), and README:247 says R19a's inventory claims (slots, weight, grid, durability) have no supporting quote.
- Weight/encumbrance: BG1 "determined by their Strength" (S20); New Vegas "Ammunition has weight" (S12); T1: Baldur's Gate, New Vegas† (README:243, 277).
- Durability/repair: Kingdom Come "Equipment and clothing also degrade and require repair" (S13); T1: none named (README:244).
- Containers/stash: Pillars' Mechanics unlocks containers (S10); Wizardry shared party inventory (table only); T1: Pillars (README:245).
- Per-zone armour and layered clothing: Battle Brothers "two pools of armor points (for body and head)" (S7); Kingdom Come layers (S13); T1: none named (README:236, 246).
- Grid/ASCII inventories: "exist (Diablo, Deus Ex) but our sources do not document them in detail" (README:247).
- Items granting abilities / item use: README:224 (rune-sequence casting, Dungeon Master) and 226; item use/combine appears only under Q4 roguelikes' "item interactions" (ADR:1468; README has no separate row).
- Items, economy, crafting, generated items: fixed shops/skill gates, reputation prices, crafting, repair as sink, Diablo/Caves of Qud loot, contracts (README:249–257).
- Rest/sleep: no rest or per-rest pool design is documented in `docs/research/T169/`; the nearest is "Food, water, sleep": New Vegas Hardcore "routinely eat, drink, and sleep" (S12), Kingdom Come "needs system ... requires the player to sleep and eat" (S13), Akalabeth food (README:275); fatigue (Battle Brothers, README:276); time of day/schedules (Kingdom Come daily routine, README:268). Search: `grep -n -i -E "rest|sleep|recover|heal|spell slot|equip|slot|item" docs/research/T169/*.md` found no spell-slot or rest-refresh design; "rest" matches were prose only.
- Absent from T169: any documented rest mechanic, spell-slot-per-rest rule, or while-equipped stat effect. T1 tier evidence for equipment slots is "none named"; Battle Royale-style tier-1 evidence is not given.

## 4. Data today

Schemas (`schemas/`, 25 files; `ls schemas/`): the relevant ones are `item.schema.json`, `creature.schema.json`, `effect.schema.json`, `ruleset.schema.json`, `placement.schema.json`, `placements.schema.json`, `ui.schema.json`. No schema file for equipment, slots, rests or clock exists (`ls schemas/` output listed above).

- Item (`schemas/item.schema.json:10–76`; `crates/crpg-data/src/document.rs:175–197`): `id`, `slug`, `name`, `_note`, `stats: BTreeMap<String, Fx16_16>` (`document.rs:190`; schema:47–57), `tags: Vec<String>` (`document.rs:192`; schema:58–64), optional `model` (`document.rs:196`; schema:26–33). No slot/equip/ability/effect fields.
- Creature (`schemas/creature.schema.json`; `document.rs:139–170`): `stats` (:154), `tags` (:156), `faction` (:161), `inventory: Vec<Ulid>` "Item identities in authored order" (:163–165; schema:40–49), optional `model` (:169). No equipped/slots field.
- Placement (`document.rs:424–446`; `schemas/placement.schema.json:125–163`): `prefab` (:439), `overrides: BTreeMap<String, OverrideValue>` (:443), `tags` (:446), `effective_tags` (:451–455). `inventory::override_field` (`inventory.rs:452–460`) allows creature `/stats/<k>` (item too, :456), creature `/faction` (:457), creature `/inventory` (:458), `/model` on creature/item/prop (:459).
- Effect (`document.rs:340–365`; `schemas/effect.schema.json:237–296`): `aim`, `mod_type`, `policy`, `modifiers: Vec<EffectModifierWire>` (:359), `duration_rounds: u32` "always at least one" (:361), optional `grants: Option<Vec<String>>` (:364; schema:244). No permanent/while-equipped duration or source kind.
- Ruleset (`document.rs` no; `combat.rs:370–420`; `schemas/ruleset.schema.json`): `stats: Vec<StatDecl>` (:388), `health_stat` (:390), `attributes` (:392), `pools: Vec<ActionPoolTemplate>` (:394), `abilities: Vec<Ulid>` (:398), optional `round_ticks` (:401), `initiative` (:404), `creature_persistence` (:407), `late_join` (:410), `effects_on_exit` (:413), `movement` (:416), `preview` (:419). No equipment slot list, no rest kind list, no clock field.
- StatDecl (`combat.rs:82–90`): `name`, `kind: StatKindWire` (`Int`/`Fixed`/`Bool`/`Enum`/`Tags`/`Dice`, :59–77), optional `derived: Option<ExprWire>` (:89). ExprWire (`combat.rs:128–175`) has `Literal`, `Stat(String)` (:132), Add/Subtract/Multiply/Divide/Min/Max — no item reference or item-stat read.
- ActionPoolTemplate (`combat.rs:220–228`): `id`, `max`, `refresh: RefreshWire`. RefreshWire (`combat.rs:190–201`): `OnTurnStart`, `OnRoundStart`, `OnRest(RestId)` (:196), `OnTick(TickPeriod)` (:198), `Never` (:200). `RestId` (`combat.rs:208`) is an opaque ULID newtype with no document kind or resolving table; `combat.rs:928–963` hand-decodes the adjacent shape; `combat.rs:1661` rejects a zero `OnTick` period. `grep -rn -E "RestId|RefreshWire|OnRest" crates/crpg-data/src/validation.rs crates/crpg-data/src/inventory.rs crates/crpg-game/src/*.rs` gave no hits: no rest id is validated or resolved against content, and `crpg-game` does not read refresh.
- Ability (`combat.rs:649–705`; schema `ability.schema.json`): `dice`, `attribute`, `outcome_table`, `damage`, `cost` primary-pool amount (:672), `extra_costs: Vec<AbilityCost>` (:674; `AbilityCost` is `{pool, amount}` only, :260–267), `ends_turn`, optional `effect` (:681), `defense`, optional `natural_die`, `requires_target`, `allow_self_target`, optional `recovery_ticks`, `repeats_in_real_time`, `bonus_stats`, `range` (:704). No granted-by-item field and no item-as-cost entry.
- UI item selectors (`crates/crpg-data/src/ui.rs:334–335` `UiSection::ItemList`, `:421–424` `UiItemSelect` All/Tag; schema `ui.schema.json:343–347`).

Absent, with searches run:

- Equipment/slots/while-equipped/rest kinds/campaign clock in `crpg-data`: `grep -rn -i -E "equip|equipment|slot_tag|slot tag|while.equipped|rest_kind|RestKind|clock" crates/crpg-data/src crates/crpg-rules/src crates/crpg-sim/src crates/crpg-game/src schemas` → only `resource.rs` "caller-clocked" (`crates/crpg-rules/src/resource.rs:1,74`), `area.rs:223` journal-clock prose, and encounter-clock hits in `crpg-sim/src/combat/` (`definition.rs:52–61`, `rounds.rs`, `start.rs:195`). Nothing in `crpg-data` or `schemas`.
- Item-granted abilities / item as cost / item stats in expressions: `grep -rn -E "granted_abilit|grant.*abilit|item.*cost|cost.*item|item stats|item.*stat" crates/crpg-data/src schemas` → only `crates/crpg-data/src/runnable.rs:233` ("no run time reads an item's stats").
- No document kind for rest or clock: `migrations/mod.rs:79–103` lists 23 families (no rest/clock/equipment).
- Not found by `python tools/crpg-atlas/atlas.py --graph ./.atlas/graph.json where Equipment` (atlas graph is 32 commits stale; result `NOT FOUND Equipment`).

## 5. `not_executed` rows

`crates/crpg-data/src/runnable.rs:74–313`, the rows naming items, rests, effect grants, or owner `F3`:

| Lines | family | pattern | condition | status | owner |
|---|---|---|---|---|---|
| 75–81 | `crpg.placements` | `/placements/*/overrides/~1stats~1*` | `PlacementPrefabIn(&[ObjectKind::Item])` | `no run time applies a placement's stat override` | `F0j-1` |
| 82–88 | `crpg.placements` | `/placements/*/overrides/~1inventory` | `Present` | `no run time reads a placement's inventory override` | `F3` |
| 96–102 | `crpg.placements` | `/placements/*/prefab` | `RefersTo(&[ObjectKind::Item])` | `a placed item creates no entity` | `F3` |
| 194–200 | `crpg.ruleset` | `/stats/*/kind` | `NotIn(&["\"int\""])` | `no rule reads a stat that is not int` | `F3` |
| 201–207 | `crpg.ruleset` | `/pools/*/refresh/type` | `In(&["\"on_rest\""])` | `no rest refreshes this pool yet` | `F0i` |
| 215–221 | `crpg.effect` | `/grants` | `Present` | `no rule reads the tags an effect grants` | `F3` |
| 222–228 | `crpg.creature` | `/inventory` | `NonEmpty` | `no run time reads a creature's inventory` | `F3` |
| 229–235 | `crpg.item` | `/stats` | `NonEmpty` | `no run time reads an item's stats` | `F3` |

Item-family presentation rows: 89–95 (`/placements/*/overrides/~1model`, owner `none`), 243–249 (`crpg.item` `/model`, owner `none`), plus 236–242 and 250–256 for creature/prop model. The count of rows is stated as 34 in `crates/crpg-data/AGENTS.md:598`.

## 6. What F3 will read

`crpg-rules` (`crates/crpg-rules/src/`):

- Stats/derived (`stats.rs`): `StatValue` :51, `StatKind` :69, `Expr` :96, `StatDefinition` :117, `StatBlock` :202, `SerializableStatBlock` :469, `SerializableStatEntry` :477, `SerializableStatValue` :497 (re-exported at `lib.rs:37–38`). Derived arithmetic lives in `crates/crpg-rules/src/derived.rs:19–109` (`int_add` :19, `int_subtract` :24, `int_multiply` :29, `int_divide` :34, `int_scale` :53, `apply_binary` :109); no public derived-stat type there.
- Modifiers (`modifier.rs`): `ModTypeId` :35, `SourceRef` :41, `ModifierTarget` :55, `RollTag` :69, `ModOp` :73, `ConditionExpr` :97, `Modifier` :110, `StackingPolicy` :131, `QueryContext` :147, `ContributionStatus` :160, `Contribution` :181, `StatTrace` :190, `ModifierBreakdown` :204, `NumericModifierBreakdown` :219, `ModifierPipeline` :235 (`new` :336, `query` :543, `query_numeric` :590).
- Effects/hooks vocabulary (`hooks.rs`): `KernelHook` :26 (nine variants per ADR:107), `HookMutation` :117; nothing dispatches them (ADR:107).
- Resolution (`resolution.rs`): `Outcome` :37, `OutcomeTableId` :53, `OutcomeTable` :96, `RollSpec` :272, `Against` :303, `ResolutionRequest` :328, `ResolutionContext` :342, `ResolutionResult` :384, `resolve` :480.
- Pools/rest (`resource.rs`): `ResourcePoolId` :24, `RestId` :31, `RefreshTrigger` :40 (`OnRest(RestId)` :46, `OnTick(u64)` :48), `RefreshEvent` :63 (`Rest(RestId)` :69), `ResourcePool` :80 (`with_refill` :114, `spend` :184, `refresh` :206, `set_max` :238); refill is optional (`None` = full, `Some(n)` = add n; `resource.rs:85–86, 197–205`).

`crpg-sim` (`crates/crpg-sim/src/`):

- Creature records (`creature.rs`): `SuspendedEffect` :28 (`effect`, `remaining_rounds`), `CreatureState` :49 (fields `placement`, `ruleset`, `attributes`, `fixed`, `health`, `max_health`, `pools: Vec<ResourcePool>`, `suspended`, `tags`, `faction`; :50–64), `CreatureSpec` :127, `register_creature` :156.
- Campaign (`campaign.rs`): `CampaignState` :31 holds only `variables: BTreeMap<String, DataValue>` (:38) — no clock field; `CampaignState::is_empty` :48, `store_differs` :75, `script_only_change` :101; `Campaign` :147 (`new` :203, `restore` :214, `state` :242, `apply_operation` :333, `campaign_hash` :521); `StagedState` :406.
- Operations (`operation/`): constants in `mod.rs`: `AREA_TRAVEL` :41, `COMBAT_USE_ABILITY` :44, `COMBAT_END_TURN` :46, `COMBAT_STOP` :48, `REST_TAKE` :51, `MAX_OPERATION_UNITS` :54; `Operation` :58, `Applied` :81, `HandlerRefusal` :90, `OperationRefusal` :122. Registry (`registry.rs`): `TargetRule` :21, `OperationHandler` :33 (fields :39–41), `HandlerBinding` :46, `OperationRegistry` :78 (`new` :98, `builtins` :165, `identity` :171, `signature` :176, `admit` :192), `RegistryError` :240. Context (`context.rs`): `Store` :17, `Store::ALL` :54, `scope` :76, `Scope` :97, `StoreSet` :108, `OperationContext` :134 (`read` :193, `stage` :202, `read_campaign` :211, `stage_campaign` :226), `refresh_record_pools` :243.
- `rest.take` built-in (`operation/builtins.rs`): `REST` arg name :37, `rest_precondition` :141 (`rest.in_encounter` :143, `rest.no_record` :146), `rest_run` :152 (`RefreshEvent::Rest(RestId(*rest))` :159), `builtin_table` :193 (rest entry :223–238: target `Forbidden`, changes `Creatures` only).
- Combat definition (`combat/definition.rs`): `DerivedStat` :144, `EffectModifier` :413, `EffectDefinition` :430 (`grants` :445), `AbilityDefinition` :461, `CombatDefinition` :516 (`effects` :552, `derived` :554); `combat/view.rs`: `entity_view` :178, tag projection with grants :160–169; `combat/rules_view.rs`: `RulesView` :22 (`entity` :33, `int` :39, `has_tag` :60), `record_view` :72, `RulesViewError` :133, `CHECK_ROLL_STREAM` :176, `RecordCheck` :181, `roll_check` :220. Notes from `crates/crpg-sim/AGENTS.md`: only `Int` stats execute (search `Only \`Int\` stats execute` in that file), records hold base values, no active effects on a record (`record_view` ignores suspended effects, see AGENTS "The record view takes the caller's ruleset").
- `crpg-game` reads: `OperationTable` (`crates/crpg-game/src/operations.rs:50`), `OperationSource` (:17), `GameDefinition` (`definition.rs:90`, `operations()` :249). `grep -n -E "slot|equip|inventory|item" crates/crpg-game/src/compile.rs crates/crpg-game/src/placed.rs crates/crpg-game/src/definition.rs` → no hits (it does not read item/inventory/equipment yet).

## 7. How a family is added

Last family added: `crpg.actions/1` (T189; `tasks/T189.md`; commits `9acb3123` T189a, `2c9927cc` T189b, `fd6cc349` T189c). Measured from `git show 9acb3123 --stat` and the current lines:

- New module and exports: `crates/crpg-data/src/actions.rs:1–183` (types `ActionsDocument` :23, `OperationSignature` :42, `OperationTarget` :54, `TriggerDeclaration` :66, `declares` :83, `validate_actions_local` :97); `crates/crpg-data/src/lib.rs:9` (`pub mod actions;`) and `:29` (`pub use actions::*;`).
- Schema: `crates/crpg-data/src/schema.rs:90` doc count 25, `:145` `document_schema!(ActionsDocument, "crpg.actions/1", "actions.schema.json")`; generated file `schemas/actions.schema.json` (218 lines). Existing schema files unchanged (T189:323, :356–358).
- Document tag and read-time dispatch: `crates/crpg-data/src/document.rs:597–598` variant, `:643` `validate_local` arm.
- Registry/migrations: `crates/crpg-data/src/migrations/mod.rs:76` count comment, `:81` `"crpg.actions" => 1, edges: &[];`, `:107` doc comment, `:353–354` test counts 23.
- Layout/loader: `crates/crpg-data/src/loader.rs:246` `Document::Actions(_) => family(p, "actions/")`; `validation.rs:357` `campaign_document_path` `family(value, "actions/")`; tests `loader.rs:371`, `validation.rs:1525–1526`.
- Index/inventory: `crates/crpg-data/src/inventory.rs:1351` `Document::Actions(_) => {}` in `reference_occurrences` (declarations hold no typed reference). No `ObjectKind`, no identity/slug: `actions.rs:23–37` has no `id`/`slug`; T189:37–45 (Reading 1). `introspection`/`pointer_edit`/`package.rs` have no `actions` arm: `grep -rn -E "Actions|actions/" crates/crpg-data/src/package.rs crates/crpg-data/src/pointer_edit.rs crates/crpg-data/src/introspection.rs` → no hits.
- Validation: `crates/crpg-data/src/validation.rs:152` `DuplicateNamespace`, `:220` `"duplicate_namespace"`, `:1736–1759` `walk_namespaces`, `:2189–2190` empty arm in `validate`, `:2267` call.
- Runnable (`unknown_action` extension): `crates/crpg-data/src/runnable.rs:13` import, `:480–488` first actions document per namespace, `:564–574` `known` match using `package.declares(id)`.
- Locks: no lock file changed by T189 (`git show 9acb3123 --stat` has no `package.rs`/lock path; `grep -rn -E "actions|Actions" crates/crpg-data/src/package.rs` no hits). No lock schema/list gained the family.
- Limits: no limit code changed by T189; `crates/crpg-data/src/loader.rs:22–23` `CAMPAIGN_LIMITS` (`file_bytes: 16_777_216`) bounds every campaign document, cited in T189:84–88 (Reading 9).
- Edit (`crpg-edit`): T189b `crates/crpg-edit/src/intent/schema.rs:60` `Document::Actions(_) => "actions.schema.json"`, `hints.rs:173` `DiagnosticCode::DuplicateNamespace` hint, `tests/intent_fields.rs` row. Edit recipes came later with T214a: `crates/crpg-edit/src/intent/recipes.rs:48` kind list, `:52` hint, `:551` fields, `:629` dispatch, `:1939–2012` `compile_actions`, `tests/intent_actions.rs`.
- CLI (`crpg-cli`): T189c `crates/crpg-cli/src/main.rs:567` `is_schema_stem` (list includes `"actions"` at :587), `:618` use; `tests/stems_and_props.rs:125` `NEW_STEMS` gains `"actions"`.
- Fixtures/tests: new `crates/crpg-data/tests/actions_document.rs` (629 lines, tests round_trip :113, read_time_rules :222, precedence :308, layout :362, duplicate_namespace :384, unknown_action_with_packages :493, custom_trigger_still_unsupported :527, counts_and_schema :551, existing_campaigns_unchanged :593); `actions_document_contract.rs` (986 lines); `tests/support/migration_gate.rs:514–518` representative; count/list pins updated in `combat_content.rs:754`, `lifecycle_fields.rs:431`, `lifecycle_fields_contract.rs:631`, `migration_coverage.rs:18,20,22`, `preview_fields.rs:414`, `props.rs:257,264`, `rt_fields.rs:374`, `srd_content.rs:1046,1061`, `ui.rs:1548,1560`, `ui_contract.rs:2941,2949`, `kernel_surface.rs:1371`, `kernel_surface_contract.rs:1632`, `schema_drift.rs:13,273`, `schema_annotations.rs:58–62,715`, `loader.rs:371`, `validation.rs:1525–1526` (T189:329–354; `git show 9acb3123 --stat`).
- Goldens: none moved; T189 B-5 says every existing campaign unchanged (T189:194–195) and `actions_document.rs:593` asserts A/B/shipped campaigns equal T188-era values; `git show 9acb3123 --stat` lists no file under any `goldens/` directory. `campaigns/`, `rulesets/`, `tests/fixtures/` bytes unchanged (T189:323–325).
- Docs: `crates/crpg-data/AGENTS.md:623–645` (Package actions document), `docs/architecture/crpg-data.md` (T189 section; `:946` optional-missing trap), `crates/crpg-cli/AGENTS.md` stem.

## 8. Compatibility

- Optional additive fields at the current tag (D32c): `crates/crpg-data/AGENTS.md:55–60`: "A field may join a family at its current version, with no tag change and no migration edge, when (i) it is optional-missing, (ii) absence means exactly the behaviour before the field existed, and (iii) every existing document decodes to the same value with an unchanged canonical encoding (T136a). An additive enum variant is the same rule: no existing document can hold it, so it joins at the current tag (T136b, D32c)." `crates/crpg-data/AGENTS.md:45–52` lists the current optional-missing fields (includes `effect`, `derived`, `bonus_stats`, `range`, `grants`, `creature_persistence`, `late_join`, `effects_on_exit`, `movement`, `measure`, encounter `respawns`/`engage`, prefab `model`, placement `tags`, `players`, `replicated`).
- T186 precedent: `docs/architecture/crpg-data.md:738–773` (T186 section: `Campaign.players`, `VarDecl.replicated` are optional-missing at current tags, no migration edge, existing documents re-encode byte for byte); `crates/crpg-data/AGENTS.md:556–590` (same; also "Trap: never put a runnable finding in `validate`").
- Current tags for affected documents (`migrations/mod.rs:79–103`): `crpg.item` 2 (`:92`), `crpg.creature` 1 (`:86`), `crpg.effect` 1 (`:88`), `crpg.ruleset` 2 (`:98`), `crpg.placement(s)` embedded in `crpg.placements` 2 (`:95`).
- Fixtures/goldens pinning the affected documents:
  - Campaign creatures/rulesets/effects: `campaigns/demo/adventure/creatures/{goblin,hero}.json`, `campaigns/demo/adventure/rulesets/minimal-d6.json`, `campaigns/demo/walk/...`; `campaigns/fixtures/combat_basic/` and `combat_srd/` (`creatures/`, `effects/focusing.json`, `rulesets/srd-lite.json`); `rulesets/srd-lite/{ruleset.json,focusing.json}`, `rulesets/minimal-d6/`.
  - Data fixtures: `crates/crpg-data/tests/fixtures/migration_v1/campaign/items/item.json` (v1 item, `:5`), `migration_v1/campaign/creatures/creature.json`, `migration_v1/expected.json:9–14` (item at v2 and ruleset at v2 canonical bytes), `migrations.json`; `broken_references/creatures/{creature,z-duplicate}.json` (inventory), `one_area_one_creature/creatures/creature.json`.
  - Schema/migration pins: `crates/crpg-data/tests/schema_drift.rs:13,273` (`actions`), `schema_annotations.rs:58–62,715`, `support/migration_gate.rs:514–518`, count pins in the T189 list (sec. 7).
  - Goldens: `crates/crpg-testkit/goldens/{combat_basic,replay_basic,srd_lite}_rust-1.98.0_x86_64-pc-windows-msvc_test-default.golden` and the linux-gnu counterparts; `crates/crpg-sim/tests/goldens/{history_v1,history_v2,history_v3,movement_v1,surface_v1}.{x86_64-pc-windows-msvc,x86_64-unknown-linux-gnu}.txt`. Per ADR-0012 each target compares only its own baseline (ADR:1643–1649).
  - Existing-campaign equality pin: `crates/crpg-data/tests/actions_document.rs:593`.

## 9. Risks and open questions

- Equipment slots, item slot tags and while-equipped effects have no data shape today (`document.rs:175–197`, `schemas/item.schema.json`); F2 row names all four plus item-granted abilities and item-as-ability-cost (`ADR:1824`).
- `Effect.duration_rounds >= 1` and effects last whole rounds only (`combat.rs:360–361`; ADR Context lines 77–78: "there is no permanent or while-equipped effect"); A.5 asks for permanent and while-equipped effects (`ADR:1572`).
- `Effect.grants` exists in data but no run time reads tags (`runnable.rs:215–221`; ADR:76); A.4 notes no `crpg-data` condition shape (`ADR:1571`; `combat.rs` condition cite in ADR is stale vs current `crpg-data` — `grep -n "Condition" crates/crpg-data/src/combat.rs` finds no condition type).
- `Item.stats` exists and no run time reads it (`runnable.rs:229–235`); expressions can only name stats (`combat.rs:128–175`), so row 8.2's derived stat over carried items' stats is a gap (`ADR:1462`).
- `Creature.inventory` is a `Vec<Ulid>` with no equipped/slot state (`document.rs:163–165`; `runnable.rs:222–228`); placement `/inventory` override is unread by F3 owner (`runnable.rs:82–88`); placed items create no entity (`runnable.rs:96–102`).
- `RestId` is an opaque ULID with no document kind or content resolution (`combat.rs:208`; no validation hits from the rest-id search in sec. 4); `rest.take` takes only an `ObjectRef` `rest` and refreshes `OnRest` pools (`builtins.rs:36–37, 152–160`); rest kinds, recovery and clock cost are explicitly left to F2/F3 (`docs/architecture/crpg-sim.md:152`; `crates/crpg-sim/AGENTS.md:404`).
- No campaign clock exists: `CampaignState` holds only variables (`campaign.rs:31–39`); GD10 requires a campaign-scope counter advanced by rest and travel (`ADR:478–481`); A2.1 lists it in campaign scope (`ADR:790`).
- `OnRest` pool row is owned by `F0i` (`runnable.rs:201–207`), while `rest.take` already refreshes `OnRest` pools (`builtins.rs:159`) — the warning stays until the manager schedules its deletion (`crates/crpg-data/AGENTS.md`: "a wiring task never deletes its `not_executed` row").
- Item instances need protocol v6 with F5 (`ADR:766–771`; `ADR:1829`), and F2/F3 assumptions on unwritten F0 contracts must be listed (D106:5).
- `srd-lite` has `pools` with `RefreshWire` (`rulesets/srd-lite/ruleset.json:31` schema tag; pool/refresh in `schemas/ruleset.schema.json:18–26,933`) and `rulesets/srd-lite/focusing.json`; any rest/equipment addition at the current tags must keep these existing documents byte-identical (D32c rule, `crates/crpg-data/AGENTS.md:55–60`).
- T169 has no rest/spell-slot design evidence (sec. 3 search); the only rest requirement evidence is ADR A.2/GC3/D86 Q8 (`ADR:1569,389–393`; `DECISIONS-D86.md:21,51–52`).
- Two rulesets of different shape are required (D86 Q8, `DECISIONS-D86.md:21`; ADR L5:295–299), and `srd-lite` currently has no levels/classes/spell slots and `rulesets/minimal-d6` is the only other ruleset (`ls rulesets` shows `minimal-d6`, `srd-lite`; T109 is not in `rulesets/`).

## Agent log
- 2026-12-27 (UTC) · deepseek-v4.1-flash + T171a2-facts · Wrote the equipment-and-rests fact pack with file:line facts for ADR-0039 rows F2/F3/F6, current data shapes, unread rows, F3 read surface, the T189 family-addition map, compatibility and risks.

- 2026-12-31 (UTC) · Codex/GPT-6 + privacy review · Removed workstation-specific details from the setup or evidence record.
