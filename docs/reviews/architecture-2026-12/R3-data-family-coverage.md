# R3: does every `crpg-data` family pass ADR-0039 L1?

Branch `mgr/session-126-batch` (code); ADR-0039 read with
`git show task/T170:docs/adr/0039-crpg-range-and-scope.md` (cited as `ADR:<line>`
of that file). Paths are under `crates/` unless they start with `apps/`,
`docs/` or `tasks/`. R1 and R2 are not redone; they are cited as `R1 F<n>`,
`R2 S<n>`.

## Verdict

**No.** Of the 22 document kinds in `Document` (`crpg-data/src/document.rs:505-572`),
none passes L1 in full. Counted leniently (embedded host only, editor reached
through `crpg-edit` operations, client draws something from replicated facts or
a local copy):

| Result | Kinds | Count |
|---|---|---|
| Supported with caveats (server runs it on the embedded host; client partial; editor ops only) | creature, quest, ruleset, ability, outcome-table, encounter, effect | 7 |
| Tooling-only, correct as such | campaign-lock | 1 |
| **Gap** (a layer is missing for part of the family) | campaign, area, prop, faction, placements, triggers, locale, assets-lock | 8 |
| **Dead** (declared, validated, read by no run-time layer) | world, item, dialogue, graph, variables, ui | 6 |

Counted strictly, as ADR-0039 L1 words it ("the authoritative server executes
it"), the Server column is already a Gap for all 22: the dedicated binary
loads no campaign data at all (R1 F1, F2; `crpg-server/Cargo.toml` has no
`crpg-data` edge). Every Server cell below means "the embedded host
(`crpg-godot` bridge)". The editor column is op-level only: `crpgc` has no
apply or form command, and `crpg-cli` does not depend on `crpg-edit`.

There are three findings the evaluation (R0) and ADR-0039 do not carry:

1. **Placement overrides are never applied** (F1 below, high). The editor,
   schema and validator treat `/stats/<k>`, `/faction`, `/inventory` and `/model`
   overrides as first-class; the sim reads the prefab only.
2. **`Campaign.entry` is never read** (F2, high). The editor's `start` op
   writes it and `validate` checks it; the game opens on "the first encounter".
3. **The ruleset UI document cannot be reached by any editor operation**
   (F5, medium). ADR-0039 row A.8 scores Ed `S`.

R0's count of node kinds is also off: `NodeBody` has **8** variants
(`ir.rs:139-190`, `Check` is the eighth), so 5 of 8, not 5 of 7, are
unexecutable (`crpg-script/src/interpreter.rs:599-605`).

## Conventions

- **Server**: who reads it at run time, `file:line`, or "nobody". Searched with
  `Document::<Kind>` and field-name greps over `crpg-sim`, `crpg-script`,
  `crpg-server`, `crpg-ai`, `crpg-nav`, `crpg-net`, `crpg-persist`,
  `crpg-godot`, `crpg-cli` (non-test code).
- **Client**: `replicated` = a fact the wire carries and the Godot surface
  exposes; `local copy` = the client crate re-reads the campaign
  (`crpg-godot/src/core/authority.rs:372-460`, R1 F7); `no` = neither.
- **Editor**: `ops` = reachable by `crpg-edit` intent operations; `crpgc` =
  a `crpgc` command exists for it. `crpgc` has `new` for five kinds only
  (`crpg-cli/src/main.rs:164-190`: creature, item, prop, dialogue, quest),
  plus `validate`, `fmt`, `explain`, `schema`, `lock` (`:112-160`). The
  commit machinery exists but `mod commit; // T059b: nothing calls the commit
  yet; T059d removes this.` (`:16`). The command is `crpgc validate`
  (`:39`); there is no `crpgc check`.
- **Validation**: refused at `crpgc validate` (`crpg_data::validate`,
  `validation.rs:1706`) if unusable.
- Verdicts: **Supported**, **Gap** (layer named), **Dead**.

## 1. Document kinds

| # | Kind (tag) | Data | Server (emb = embedded host) | Client | Editor | Validation | Verdict |
|---|---|---|---|---|---|---|---|
| 1 | Campaign `crpg.campaign/1` | `document.rs:17-41` | `package`, `engine`, `requires` checked at load (`loader.rs` `load_campaign`). **`entry` (world, area, spawn): nobody.** The host opens `first_encounter` (`crpg-godot/src/core/mod.rs:941-943`, `authority.rs:691`) | no | no create recipe (`recipes.rs:28-47`); `start` op writes `/entry` (`intent/world.rs:239-291`); no `crpgc` form | `entry` refs checked for dangling only | **Gap (Server)** for `entry`; manifest fields Supported (tooling) |
| 2 | World `crpg.world/1` | `:64-82` (`areas`, `variables`) | nobody | no | `create world` (`recipes.rs:612`) | refs | **Dead** |
| 3 | Area `crpg.area/1` | `:87-110` | `bounds`: the Godot bridge only, to bind the nav box (`authority/v4.rs:45-51`); dedicated takes operator JSON (R1 step 8). `neighbours`, `ambience`: nobody (`neighbours` greps hit only `crpg-nav`) | no area change in the client (ADR `[cli]`) | `create area` (`recipes.rs:615`) | refs; **no geometry check** (`types.rs:276` "without geometry validation") | **Gap (Server, Client)** |
| 4 | Creature `crpg.creature/1` | `:115-146` | `stats`, `tags`, `faction` read (`crpg-sim/src/combat.rs:1484-1535`, `creature.rs:131-190`). `inventory`, `model`: nobody | names and sides from the local copy (`authority.rs:405-410`, `:442-447`); health replicated | `create creature` (`recipes.rs:612`), `crpgc new creature` | missing and fractional stats (`validation.rs:925-1000`) | **Supported** (stats, tags, faction); **Dead** (`inventory`, `model`) |
| 5 | Item `crpg.item/2` | `:151-173` | `stats`, `model`: nobody. `tags`: script reads them only to match event subjects (`crpg-script/src/campaign.rs:66`) | no | `create item`, `crpgc new item` | refs | **Dead** |
| 6 | Prop `crpg.prop/1` | `:178-196` | `tags` for event subjects only (`campaign.rs:67`); no run-time entity is created for a placed prop or item | no | `create prop`, `crpgc new prop` | refs | **Gap (Server, Client)** |
| 7 | Dialogue `crpg.dialogue/1` | `:201-289` | nobody. The sim has an `OpenDialogue` store (`crpg-sim/src/world.rs:122`, `continuation.rs:36`) that nothing opens outside tests; `conditions` are opaque strings (`document.rs:250`, `:265`) | no | `create dialogue`, `dialogue-line`, `-choice`, `-end` (`recipes.rs:35-38`), `connect` op | reachability only (`validation.rs:2515`); `conditions`, `on_enter`, `on_select` are not judged (`walk_page_calls` covers graph nodes only, `:2318-2342`) | **Dead** (T054 open) |
| 8 | Quest `crpg.quest/2` | `:294-343` | `transitions` and `allows_move`: script `check_call` (`interpreter.rs:615-650`); state kept in the sim World (`continuation.rs` `QuestProgress`). `QuestState.on_enter` and `terminal`: nobody | **no**: no quest fact in `FactSet` (`crpg-net/src/protocol_v3.rs:387-393`); `host.quest_state` is a test and host read (`host.rs:1190`) | `create quest`, `quest-state`, `connect` | moves, completion path (`validation.rs:2392`, `:2574`) | **Supported (emb)**; **Gap (Client)**; `on_enter` **Dead** |
| 9 | Faction `crpg.faction/1` | `:369-395` | `id` becomes `Side::Faction` (`combat.rs:323-325`). `relations` / `disposition`: nobody; every faction opposes every other | side label from the local copy; hostility from display text (`authority.rs:442-447`, `mod.rs:1022-1030`, R1 F4) | `create faction`, generic `add` | relation refs | **Gap (Server)** |
| 10 | Graph `crpg.graph/1` (standalone) | `ir.rs:13-37` | nobody: the interpreter loads only `Document::Triggers` graphs (`campaign.rs:93-97`); `CallGraph` is refused | no | **no recipe** (`recipes.rs:28-47`) | ports, reachability | **Dead** |
| 11 | Ruleset `crpg.ruleset/2` | `combat.rs:370-420` | see section 2 | see section 2 | `create ruleset` needs `from` (`recipes.rs:1510-1511`): copy only | see section 2 | **Supported** with the sub-gaps in section 2 |
| 12 | Ability `crpg.ability/2` | `:649-705` | all fields (section 2) | option labels from the local copy; `ActionResolved` outcome and damage replicated (`protocol_v3.rs` `DeltaOp`) | `create ability` | stat, pool, defence, range checks (`validation.rs:681-925`) | **Supported (emb)** |
| 13 | OutcomeTable `crpg.outcome-table/1` | `:741-757` | bands, natural rules (`combat.rs:1916-1920`) | outcome string only | `create outcome-table` (plain) | refs | **Supported (emb)** |
| 14 | Encounter `crpg.encounter/1` | `:774-799` | participants, `respawns`, `engage` (`combat.rs:2248-2281`; host `engaged` `host.rs:1031-1033`) | views | `create encounter` | stats, creatures (`validation.rs:927-1000`); **not** "all participants in one area" (the sim refuses `MixedArea`, `combat.rs:1179`) | **Supported (emb)** |
| 15 | Effect `crpg.effect/1` | `:340-365` | modifiers, aim, policy, duration; `grants` carried and projected | `EffectFact` is replicated (`protocol_v3.rs:347`) but the Godot surface exposes no effects (`shell.rs`) | `create effect` | modifier stat names | **Supported (emb)**; `grants` **Dead** at rule level (B7) |
| 16 | Placements `crpg.placements/2` | `document.rs:400-448` | `id`, `prefab`, `transform.position` (`movement.rs:666`). **`overrides`, `rotation`, `scale`, `tags`: not read by the sim** | names from the local copy | `place`, `move`, `start`; `set`/`remove` write overrides | override shape (`validation.rs:591-680`) | **Gap (Server)** (F1) |
| 17 | Triggers `crpg.triggers/1` | `:453-463` | 2 of 11 triggers, 3 of 8 nodes (section 3) | no | **`on` is not compiled on this branch** (`intent/mod.rs:600-607` falls to `fields.rs:26-33` `unknown_op`); T103f is on an unmerged branch | quest calls only (`:2318`) | **Gap (Server, Editor, Validation)** |
| 18 | Locale `crpg.locale/1` | `:468-480` | n/a (server never reads) | local copy; **all locale files are merged in path order, last wins** (`authority.rs:392-396`): no locale choice | `text` op (`fields.rs:334-339`, `:358-469`) | missing keys (`MissingLocaleKey`) | **Gap (Client)** |
| 19 | Variables `crpg.variables/1` | `:485-495`, `types.rs:233-256` | **no store anywhere** (ADR:72-73, A.6) | no | `create variable` (`recipes.rs:1685`) | default type only (`validation.rs:564`) | **Dead** |
| 20 | CampaignLock `crpg.campaign-lock/1` | `package.rs` | tooling only | no | `crpgc lock` | `InvalidLock`, coverage | Supported (tooling) |
| 21 | AssetsLock `crpg.assets-lock/1` | `package.rs` | nobody at run time; only `crpgc` reads it (`crpg-cli/src/main.rs`) | the client draws primitive proxies (`apps/client/scripts/SceneSync.gd:1-12`) and loads no model | `import`, `delete asset` ops | `MissingAsset`, digest | **Gap (Client)** |
| 22 | Ui `crpg.ui/1` | `ui.rs:91-117` | none by design (U1) | **no consumer**: `effective_ui` and `generated_ui` have no caller outside `crpg-data` | **none**: no `id`, not an indexed kind (`inventory.rs:16-36`, `schema.rs:59` only maps the schema file), no recipe, no `crpgc new ui`; reachable only by raw `EditTarget::Document(path)` (`command.rs`) | strong: unknown and reserved kinds, bindings, formats (`validation.rs:1667`) | **Dead** (F5) |

## 2. Field families inside the documents

### 2.1 Ruleset, ability, effect, encounter (all in `combat.rs`)

| Family | Data | Server | Client | Editor | Validation | Verdict |
|---|---|---|---|---|---|---|
| `Int` stats, derived `Int` stats, health, attributes | `:59-90`, `:370-392` | executed (`combat.rs:1490-1535`; `crpg-sim.md:189-196`) | health replicated and shown; stats replicated (`StatFact`, `protocol_v3.rs:376`) but **not exposed** to GDScript | generic `set`/`add` on the ruleset | unknown and bad stats | Supported (emb); stats Gap (Client) |
| Stat kinds `Fixed` (non-derived), `Bool`, `Enum`, `Tags`, `Dice`; derived of those kinds | `:59-77`, `:128-175` | **not read** ("not read at all", `crpg-sim.md:193-196`) | no | generic | accepted, no warning | **Dead** |
| Pools `OnTurnStart`, `OnRoundStart`, `OnTick`, `Never` | `:190-228` | executed (`combat.rs:2572`, `4316`, `4545`) | movement pool only (`client_v4.rs:515-540`); the primary pool is not shown | generic | cost vs max | Supported (emb); Gap (Client) |
| Pool `OnRest(RestId)` | `:196`, `:208` | **never refilled**: no `RefreshEvent::Rest` is sent anywhere (`combat.rs:1452-1459` converts, nothing delivers) | no | generic | **accepted** (`combat.rs:1661` checks only a zero tick period) | **Dead** (ADR knows, ADR:66) |
| `round_ticks`, `initiative`, `creature_persistence`, `late_join`, `effects_on_exit`, `movement`, `measure` | `:399-419`, `:557-615` | executed (`combat.rs:2280-2290`, `movement.rs`) | RT scene and move receipts only | generic | partial (real-time fields, range) | Supported (emb) |
| `Ruleset.preview` and `UiAbility.show_odds` | `:419`, `:544`; `ui.rs:204-206` | `crpg-sim/src/preview/mod.rs:305` exists; **server: nobody** (no `preview` in `crpg-server/src` or `crpg-net/src`); `tasks/BACKLOG.md:408` lists the consumers as "proposed" | none (no match in `apps/client/scripts`) | generic | accepted | **Gap (Server, Net, Client)**; ADR-0039 omits it |
| Ability core (dice, attribute, outcome table, damage, costs, `ends_turn`, effect, defence, natural die, targets, `recovery_ticks`, `repeats_in_real_time`, `bonus_stats`, `range`) | `:649-705` | executed (`combat.rs:1930-2175`) | labels via local copy; events | `create ability` | strong | Supported (emb) |
| Effect modifiers, duration (whole rounds), policy, aim | `:317-365` | executed (`combat.rs:2043-2209`) | `EffectFact` not exposed to GDScript | generic | partial | Supported (emb); Gap (Client) |
| `Effect.grants` and `Creature.tags` as rule input | `:364`, `document.rs:132` | projected and replicated as `FactSet.tags` (`protocol_v3.rs:387-393`); **no rule reads a tag** (`crpg-sim.md:252-255`); **no data shape carries a condition**: `EffectModifierWire` (`combat.rs:317-335`) has none, while `crpg-rules` has `ConditionExpr` (`crpg-rules/src/lib.rs:26`) | no | generic | accepted | **Dead** at rule level; ADR row A.4 scores D as `S` (see 4.1) |
| `Encounter.engage`, `respawns` | `:793-817` | executed | no options screen | generic | partial | Supported (emb) |

### 2.2 Placement fields and the override table (the largest silent gap)

`inventory::override_field` (`inventory.rs:452-464`) makes these overrides legal:
creature `/stats/<key>`, `/faction`, `/inventory`, `/model`; item `/stats/<key>`,
`/model`; prop `/model`. `crpg-data.md:593-612` describes them as "Revert is
removing the key" (ADR-0038 D6, R5). The sim assembles an encounter from the
prefab `Creature` (`combat.rs:1779`, `creature.rs:174-190`) and reads only
`placement.id`, `placement.prefab` and `placement.transform.position`
(`movement.rs:660-666`). A repository-wide search of non-test code finds no
read of `.overrides`. So a placed Grak with `/stats/health` overridden fights
with the prefab's health, and the editor shows the override as live.

### 2.3 Event IR (`ir.rs`)

Triggers (`ir.rs:76-120`, 11):

| Trigger | Executes | Where |
|---|---|---|
| `Death` | yes (emb) | matcher `interpreter.rs:561-579` |
| `QuestStateChange` | yes (emb) | `interpreter.rs:574`, event `QuestEntered` |
| `AreaEnter`, `AreaExit`, `Interact`, `DialogueNode`, `Timer`, `CombatStart`, `CombatEnd`, `ItemAcquired`, `Custom` | **no** | fall to `_ => UnsupportedTrigger` at `interpreter.rs:1305-1310`, which refuses the whole campaign at open (`mod.rs:930-940`) |

Nodes (`ir.rs:139-190`, 8): `Action`, `Check`, `Wait` execute
(`interpreter.rs:606-610`, `:1097`). `Condition`, `Branch`, `Sequence`,
`CallScript`, `CallGraph` are `UnsupportedNode` (`:599-605`). A `Death` page
with no subject is refused at open, not by `validate` (`ir.rs:108-112` says so).
`crpgc validate` has no `unsupported_*` code: a grep of `crpg-cli/src`,
`crpg-data/src` and `crpg-edit/src` finds none. `crpg-cli` does not depend on
`crpg-script`, so it cannot learn the supported set.

| Family | Data | Server | Client | Editor | Validation | Verdict |
|---|---|---|---|---|---|---|
| Page actions (`quest.set`) and checks (`quest.is`) | `ir.rs:260-287` | executed; a handler's whole effect vocabulary is `PageEffect::SetQuestState` (`pages.rs:32-40`) | no | `on` not compiled (above) | `InvalidActionCall` for these two ids only; **other ids are skipped** (`validation.rs:2325-2327`) | Supported (emb), closed |
| Trusted extras (`PageVocabulary::new`, `pages.rs:203`) | `ActionSignature` (`ir.rs:238-258`) | can add checks and actions, but every action can only return quest moves | no | no | not judged | Gap (ADR X3 overstates, see 4.1) |
| `Trigger::Custom { id }` | `ir.rs:115-119` | refused | no | no | no declared vocabulary for triggers (only `page_actions`, `page_checks`, `ir.rs:279-287`) | **Dead**; X5 has no trigger surface |
| `ActionCall` in `DialogueBody.on_enter/on_select` and `QuestState.on_enter` | `document.rs:252`, `:267`, `:327` | nobody (no `on_enter` read in `crpg-script`, `crpg-sim`, `crpg-server`) | no | generic | not judged | **Dead** |
| `Condition.expr`, `Branch.expr`, dialogue `conditions` | opaque strings (`ir.rs:143`, `:153`) | refused or unread | no | generic | not parsed | **Dead** |
| Action-signature bundle file format (`read_action_signatures`, `action_signatures.rs:740`) | `action_signatures.rs` | no caller outside tests; **no campaign path for it** (`validation.rs:300-328`, `loader.rs:131-157`) | no | no | no | **Dead** (X5 "declares in its package" has no slot) |

### 2.4 Variables and scopes

`VariableScope { Campaign, World, Area, Graph }` (`types.rs:233-242`),
`VarDecl` (`:247`), `World.variables` (`document.rs:81`), `VariablesDocument`
(`:491`) and `EventGraph.locals` (`ir.rs:36`) are four declaration sites and
four scopes. No run-time store exists for any of them (ADR:72-73). The editor
creates them (`recipes.rs:1685`). R2 S2 owns the scope decision.

### 2.5 The UI document, by sub-family

All of `UiDocument` (`ui.rs:91-117`) is Dead on the client. Sub-families:
`stats` with formats (`:122`, `:290`), `pools` (`:159`), `abilities` (`:182`),
`effects` (`:212`), `outcomes` (`:232`), screens and sections (`:243`,
`:325`, `:430`). Some of them describe things the client cannot yet draw even
with a consumer: `Timeline`, `Log`, `EffectList` need facts the Godot surface
does not expose (`shell.rs:132-409`: names, sides, health, positions,
movement, options, events; no timeline, pools other than movement, effects,
stats or tags). `ItemList` and `Inventory` presuppose an item model that does
not exist. **Validation does it right**: `level_up`, `character_creation` and
`choice_steps` are refused as `ReservedKind` (`validation.rs`, `ui.rs:38-57`),
which is the model for recommendation (b) below.

## 3. Authorable but not executable: the full list

The evaluation found 9 of 11 triggers and 5 of 8 nodes. The others, each
accepted by `crpgc validate` (or by the editor) with no diagnostic:

| # | Surface | Why it does nothing | Severity |
|---|---|---|---|
| 1 | Placement overrides (section 2.2) | sim reads the prefab only | high |
| 2 | `Campaign.entry` and the editor `start` op | host opens the first encounter (`mod.rs:941-943`) | high |
| 3 | 9 of 11 triggers; 5 of 8 nodes; `Trigger::Custom` | fail-closed at open, clean at `validate` | high |
| 4 | Unknown action and check ids in pages | `validate` skips them (`validation.rs:2325`); open refuses via `check_call` (`interpreter.rs:615`) | high (same class as 3) |
| 5 | Dialogue: nodes, `conditions`, `on_enter`, `on_select`, `create dialogue*`, `connect` | no engine; the editor offers a full recipe set | high |
| 6 | Variables and `EventGraph.locals` | no store | medium |
| 7 | `Faction.relations` | unread; sides are faction ids | medium |
| 8 | Stat kinds other than `Int`; derived of those kinds | not read | medium |
| 9 | `OnRest` pools | never refilled | medium |
| 10 | `Effect.grants`, `Creature.tags`, `Item.tags` as rule input | no condition shape; only event subject matching reads tags (`campaign.rs:42-70`) | medium |
| 11 | `Creature.inventory`, `Item.stats`, `Item` placement | no item model; a placed item or prop creates no entity | medium |
| 12 | `Ruleset.preview`, `UiAbility.show_odds` | sim function exists, no host, wire or HUD consumer | medium |
| 13 | `Area.neighbours`, `ambience`, `World.areas`; `Placement.rotation`, `scale` | nobody | low |
| 14 | `model`, `icon`, `ambience` asset keys | client draws primitives | low |
| 15 | Standalone `crpg.graph/1`; `CallGraph`, `CallScript` | nobody loads it | low |
| 16 | `QuestState.on_enter`, `terminal` (beyond validation) | not read by the interpreter | low |
| 17 | The whole UI document | no consumer | medium (known: ADR:83) |
| 18 | Multiple locales in one campaign | all merged, last wins (`authority.rs:392-396`) | low |
| 19 | Encounter participants in two areas | `validate` clean, sim `MixedArea` at start (`combat.rs:1179`) | low |

## 4. Comparison with ADR-0039

### 4.1 Places where the ADR states something the code contradicts

| # | ADR statement | What the code shows | Severity |
|---|---|---|---|
| C1 | RT row A.4 "Conditions that read tags": **D = S** (`ADR:616`); row 6.10 relies on it | No `crpg-data` shape carries a condition: `EffectModifierWire` has no such field (`combat.rs:317-335`), and `crpg-data` has no condition type at all (grep: none in `combat.rs`). The kernel has `ConditionExpr`; the data layer does not. D is G | medium |
| C2 | Row A.8 "Ruleset player UI in the client": **Ed = S** (`ADR:620`) and RT2 "Ed S means the generic layer reaches it" (`ADR:374-376`) | No operation can address a UI document: it has no `id` (`ui.rs:91-117`), `ObjectKind` and `ALL_KINDS` omit it (`inventory.rs:16-36`), `create` has no `ui` recipe (`recipes.rs:28-47`), `crpgc new` has none. Ed is G | medium |
| C3 | Rows 5.5, 10.4, 10.7: **Sim = S** for "areas with bounds and neighbours (`document.rs:87-110`)" (`ADR:467`, `:533`, `:536`) | `neighbours` is read by nobody; `bounds` only by the Godot bridge (`authority/v4.rs:45-51`). The only sim area facility is `transfer_entity` (`crpg-sim/src/area.rs:176`), which row 10.2 already cites. Sim is G for 5.5 and 10.4 | medium |
| C4 | Row 4.5 "Individual initiative": **Cli = S** "timeline facts (T140)" (`ADR:453`); row 4.1 Cli = S vs row 6.3 Cli = G (`ADR:449`, `:478`) | The timeline is on the wire but the GDScript surface has no timeline accessor (`shell.rs:132-409`); only the movement pool is exposed (`client_v4.rs:515-540`). 4.1 and 6.3 contradict each other; code agrees with 6.3 | low |
| C5 | "Closed since ADR-0029: … sides from factions (Amendment 1)" (`ADR:56-57`) | The sim makes a faction id a side (`combat.rs:323-325`), but `Faction.relations` is unread, and the embedded bridge decides hostility from display text (`authority.rs:442-447`, `mod.rs:1022-1030`; R1 F4). Half true | medium |
| C6 | "Event pages with quest moves running on the host" listed as closed (`ADR:57-58`) | True for the embedded host only. The dedicated server never binds pages (R1 F1). "Still narrow" (`ADR:76-78`) names two built-ins but not that 9 of 11 triggers and 5 of 8 nodes refuse the campaign at open | high |
| C7 | X3: trusted host bindings "exist today as the `PageVocabulary` extras" (`ADR:184-189`); "every other action is a trusted Rust extra the host binds" (`ADR:76-77`) | Extras exist (`pages.rs:203`), but an `EffectHandler` returns `Vec<PageEffect>` and `PageEffect` has one variant, `SetQuestState` (`pages.rs:32-40`). A game creator's Rust action cannot change anything but a quest state. X3 is a seam, not yet a route | medium |
| C8 | RT2 definition of Ed `S` vs L1's fourth bullet "operations (C) **and `crpgc` forms (W)**" (`ADR:141-142`, `:374-376`) | Two different tests. Under L1 no Ed cell can be S: `crpgc` has no apply or form command (`main.rs:16`, `:112-160`). Under RT2 the `on` operation is scored S in rows that use pages (e.g. 12.6, 12.8) although it is not compiled on this branch (`intent/mod.rs:600-607`) | medium |
| C9 | `Creature.inventory … that no sim, server, net or client code reads; Item is stats, tags and a model` (`ADR:69-71`) | True, but incomplete: `crpg-script` reads item and prop tags (`campaign.rs:66-67`), and overrides can target `/inventory` and `/stats/<k>` (`inventory.rs:452-464`). See omission O1 | low |
| C10 | F14 and row 11.7 name hooks `OnMove`, `OnApplyEffect`, `OnRemoveEffect`, `OnActionDeclared` (`ADR:727`, `:551`) | `KernelHook` has nine variants and none of those four (`crpg-rules/src/hooks.rs:26-90`: `OnDeath`, `OnTurnStart`, `OnTurnEnd`, `OnRoundStart`, `OnEncounterStart`, `BeforeRoll`, `AfterRoll`, `BeforeDamage`, `AfterDamage`). The ADR's "nine variants, nothing dispatches them" (`ADR:79-80`) is right; F14 adds vocabulary, as it says | low |
| C11 | R0's "5 of 7 node kinds" (carried into the ADR work) | 5 of 8 (`ir.rs:139-190`) | low |

Confirmed as stated: no `crpg.ui/1` consumer outside `crpg-data` (`ADR:83`);
four fixed scenes (`apps/client/scenes/`: Adventure, AdventureRt, Main, Walk);
`OnRest` never refilled (`ADR:66`); effects last whole rounds (`combat.rs:360-361`);
variables have no run-time store (`ADR:72-73`); dialogue conditions opaque
(`ADR:74-75`); `KernelHook` undispatched; line references `document.rs:81`,
`:141`, `:151-173`, `:250`, `:265`, `:491`, `combat.rs:360-361` all match.

### 4.2 Gaps the ADR omits

| # | Omission | Evidence | Severity |
|---|---|---|---|
| O1 | Placement overrides are authorable, validated and never applied | section 2.2 | high |
| O2 | `Campaign.entry` is unread; the game opens on an encounter. Rows 15.2, 10.1, A.9 do not say so | `mod.rs:941-943`; `intent/world.rs:239-291` | high |
| O3 | `crpgc validate` accepts what the host refuses at open (triggers, nodes, unknown action ids, a death page with no subject) | section 2.3 | high |
| O4 | The editor has no `crpgc` apply or form path; `on` is not compiled; `create ruleset` requires `from`; `create` has no recipe for `ui`, `graph`, `campaign`, `triggers` | `main.rs:16`; `intent/mod.rs:600-607`; `recipes.rs:1510`, `:28-47` | medium |
| O5 | Odds preview (ADR-0029 U9, T143) has a sim function and no host, wire or HUD; no RT row for it | `crpg-sim/src/preview/mod.rs:305`; `tasks/BACKLOG.md:408` | medium |
| O6 | X5 has no package slot for a signature bundle, and no declaration for custom triggers | `validation.rs:300-328`; `ir.rs:115-119`, `:279-287` | medium |
| O7 | Standalone `crpg.graph/1`, `CallScript` and `CallGraph` are authorable, never run, and not mentioned | `campaign.rs:93-97` | low |
| O8 | Variables have four declared scopes plus graph locals; X2 and F4 say "campaign variables" and "World state" | `types.rs:233-256`, `ir.rs:36` | medium (R2 S2) |
| O9 | The client merges all locale files and has no locale selection | `authority.rs:392-396` | low |
| O10 | Assets and models: nothing in the client loads a model, icon or ambience; `x-asset` fields are validated and unused | `SceneSync.gd`; only `crpg-cli` reads the lock | low |
| O11 | Non-`Int` stat kinds are accepted and unread; the ADR states "only `Int` stats execute" (`ADR:60-61`) but no row asks `validate` to refuse them | `crpg-sim.md:189-196` | low |
| O12 | The Godot GDScript surface (not just the HUD scene) exposes no pools, stats, effects, tags or timeline although the wire carries them; this is what limits F9, not the missing UI consumer alone | `shell.rs:132-409` | medium |
| O13 | `validate` does not catch participants in two areas | `combat.rs:1179` | low |

## 5. Findings and recommendations

Recommendations: (a) wire it, (b) refuse or warn at check time until wired,
(c) remove or deprecate. One crate per task. "Needs" lists a task another
review already proposes.

| ID | Finding | Sev | Rec | Task (crate) |
|---|---|---|---|---|
| F1 | Placement overrides never applied (2.2, O1) | high | (b) now: a `crpgc validate` warning `override_not_applied` for every legal override pointer. (a) later: apply `/stats/<k>`, `/faction` and `/tags` when the spec is assembled, after R1's B2 hoists `SpecParts` into the sim | (b) `crpg-data`; (a) `crpg-sim` (needs R1 B2). `/inventory` and `/model` stay warned until F2 and F3 of ADR-0039 |
| F2 | `Campaign.entry` unread; `start` op writes it (O2) | high | (a) `GameDefinition::start` reads `entry` (R1 B3); until then (b) a warning on `start` | `crpg-server` (needs R1 B3) |
| F3 | Authoring accepted by `validate`, refused at open (section 3 rows 3-4, O3) | high | (b) declare the executable set in `crpg-data` next to `page_actions` (`ir.rs:279`): the two triggers, the three node kinds, the declared action and check ids. Emit `unsupported_trigger`, `unsupported_node`, `unknown_action`, `missing_subject` from `validate`. Pin the set against the interpreter's real behaviour in a `crpg-script` test, so it cannot drift. This also gives the editor's forms their list (ADR-0038 E1) | two tasks: `crpg-data` (diagnostics, set); `crpg-script` (pin test) |
| F4 | A systematic "not executed" mechanism is missing | high | (b) one table in `crpg-data`, `(pointer pattern, status, owner task)`, and a `not_executed` warning class driven by it. Rows for section 3 items 5-19 go in once; each task that wires a family deletes its row. This replaces ad hoc checks and is the L1 test as code. Warnings never fail the exit code (`main.rs:108-112` comment on `Outcome`), so existing campaigns keep passing | `crpg-data` |
| F5 | UI document unreachable by the editor and unconsumed by the client (C2) | medium | (a) editor: an addressing rule (for example `ui:<ruleset>`), a `create ui` recipe and a `crpgc new ui`; client: F9 after the remote-client contract (R1 B9), reading `effective_ui` (`ui.rs:1284`) from replicated facts, not a local copy | `crpg-edit`; then `crpg-godot` |
| F6 | Dialogue authorable end to end, never run (rows 7, 3-5) | high | (b) now: a warning that no engine plays dialogue (covered by F4's table); (a) T054 re-scoped (ADR F8). Do not let M6 dialogue forms ship without the warning | `crpg-data` (b); `crpg-script` (a) |
| F7 | `crpgc` forms do not exist (O4, C8) | medium | (a) T059d (`crpgc apply`) and T103f (`on`) are already planned; add `new` for `ruleset`, `ability`, `effect`, `encounter`, `faction`, `world`, `area`. State in ADR-0039 that L1's fourth bullet is not met until then | `crpg-cli` |
| F8 | Variables without a store (O8) | medium | (a) F4 of ADR-0039 after R2 S2 picks the scopes; meanwhile (b) F4's table. Decide whether `World.variables`, `Area` and `Graph` scopes survive (c) | `crpg-sim` (a) |
| F9 | `Faction.relations` unread; hostility from display text (C5) | medium | (a) side hostility from relations at spec assembly; the bridge's display-text rule is removed by R1 B6 | `crpg-sim` (needs R1 B2) |
| F10 | No condition shape in `crpg-data`; tags unread (C1) | medium | (a) T171a adds the shape; correct row A.4 to D = G now | `crpg-data` |
| F11 | `OnRest`, non-`Int` stat kinds, `Effect.grants`, `Item.stats`, `Creature.inventory` accepted and unread | medium | (b) F4's table; (a) T171a-b; do not (c): the shapes are the base of T171 | `crpg-data` |
| F12 | Odds preview has no host, wire or HUD (O5) | medium | (a) three tasks in order: `crpg-net` message, `crpg-server` handler, `crpg-godot` HUD; the BACKLOG line `:408` is the seed | `crpg-net`, `crpg-server`, `crpg-godot` |
| F13 | Godot surface exposes no pools, stats, effects, tags, timeline (O12) | medium | (a) fold into R1 B9's remote-client contract; one gdext task adds the accessors from the replicated facts | `crpg-godot` |
| F14 | X5 has no package slot for signatures and no trigger declaration (O6, C7) | medium | (a) in ADR F13 (host extension API): add a `crpg.actions/1` document family and a trigger declaration, or record that X5 is Rust-side only for tier 1 | `crpg-data` |
| F15 | `Area.neighbours`, `ambience`, `rotation`, `scale`, asset keys unread; Locale merge | low | (b) F4's table; (a) with F11 and F17 of ADR-0039; locale selection is one `crpg-godot` task | `crpg-data` (b); `crpg-godot` (locale) |
| F16 | `crpg.graph/1`, `CallGraph`, `CallScript` | low | (c) deprecate standalone graphs until T055, or (b) refuse via F3's set | `crpg-data` |
| F17 | Participants in two areas pass `validate` | low | (b) add the check | `crpg-data` |
| F18 | ADR-0039 rows contradicted by code (4.1 C1-C4, C6-C8) | medium | amend the table before T172: A.4 D, A.8 Ed, 5.5 and 10.4 Sim, 4.5 Cli, and the S/G definitions of RT2 vs L1 | docs |
| F19 | Dedicated server executes none of this data | critical | R1 F1, F2; it makes every Server cell conditional | see R1 |

## 6. What I did not check

- No test, build or lint was run; every claim is from reading code and `rg`
  searches of non-test source. "Nobody reads X" means a search for the type
  and field names in the crates listed under Conventions found no read; a
  reflection or serde-driven reader (for example the JSON schema walk in
  `crpg-edit`) would not show up.
- `crpg-ai`, `crpg-nav` and `crpg-persist` import no `crpg_data` (grep). I did
  not check what an AI profile or a nav bake would need as a family.
- `task/T103f` (the `on` operation) and `task/T170` were read only through
  `git show` and `PROJECT_STATE.md`; I did not build or inspect T103f.
- Migrations (`crates/crpg-data/src/migrations/`), schema drift tests,
  canonical JSON, package resolution and `crpg-contracts` were not reviewed.
- `apps/client/scripts/*.gd` were skimmed for the four named behaviours
  (health, options, log, positions). The scenes and the Godot editor were
  not opened. I did not check whether `crpg-edit` forms exist in the GUI
  (M6 is queued; the editor GUI is not in this tree).
- The counts in ADR-0039 RT5 (108 S, 228 G, ...) were not recomputed; I
  checked the cells named in 4.1 only. Rows that depend on families that do
  not exist yet (T171) were not judged.
- I did not check `crates/crpg-script/src/bindings.rs` (T029b `ActionBindings`,
  the `Vec<CombatAction>` path R0 named) beyond its signature types.
- Trust-boundary questions (budgets, hostile content) are R4's.
- I wrote one scratch copy of the ADR to the OS temp directory to read it
  (`git show` output); no repository file other than this report was changed.

## Agent log

- 2026-12-06 (UTC) · claude-code (reviewer) + architecture review R3 · Enumerated all 22 `crpg-data` document kinds and their field families against the server, client, editor and validation layers to test ADR-0039 L1, and recorded the placement-override, `Campaign.entry`, UI-editor and check-time gaps the ADR and R0 do not carry.
