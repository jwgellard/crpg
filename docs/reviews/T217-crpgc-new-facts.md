# T217 facts: `crpgc new` and the create recipes

## 1. Header

- Base commit: `8fe5a627bdd525f5f867d34761dde78f66db2b75` (2026-12-26 19:43:01 +0800,
  `T203: A9 names the 4,096-byte fixture's frame-cap exception (H-filter review)`).
- Date: 2026-12-26 (UTC).
- `wc -l crates/crpg-cli/src/*.rs`:
  `apply.rs` 92, `combat_apply.rs` 956, `commit.rs` 985, `demo.rs` 560,
  `main.rs` 6457, `play.rs` 292 (total 9342).
- `wc -l crates/crpg-edit/src/*.rs`:
  `command.rs` 91, `document.rs` 944, `error.rs` 187, `history.rs` 92,
  `lib.rs` 28, `plan.rs` 1264 (total 2606).
- Subdirectories (not matched by the glob): `crates/crpg-edit/src/intent/*.rs`
  total 6831 (`fields.rs` 824, `hints.rs` 183, `mod.rs` 675, `objects.rs` 670,
  `pages.rs` 820, `recipes.rs` 2159, `refs.rs` 230, `schema.rs` 655,
  `units.rs` 229, `world.rs` 386).

## 2. What is asked

**D100 item 5** (`tasks/DECISIONS-D100.md:9`):

> 5. **`crpgc new` (T172 question 5, a).** It offers every document family that has a create recipe, plus `new campaign` from K1. Row T217.

**F1-23** (`docs/reviews/F1-m6-contract-audit.md:189`):

> | F1-23 | T059 Reading 17 `tasks/T059.md:253-255`; `NewKind` `crates/crpg-cli/src/main.rs:168-186,1795-1870`; F1 row `docs/adr/0039-crpg-range-and-scope.md:1823` | `crpgc new` scaffolds only creature, item, prop, dialogue and quest | F1 row `docs/adr/0039-crpg-range-and-scope.md:1823`; GC2 `:377-380`; SP9 C5 `:536-539` | Scaffold a world, area, ruleset, ability, outcome-table, effect, encounter, faction, variable, dialogue-node, quest-state, graph, triggers, ui, actions or campaign document via `crpgc new` (must use `apply create`) | Add the missing `NewKind` variants (or a generic `crpgc new <kind>` from the create recipes) and document which use `apply` | New row / T059 follow-up | low |

Note: the line citations inside that row (`main.rs:168-186,1795-1870`) predate
T214/T216 and the current file line numbers (see sections 3 and 7).

**T059 Reading 17** (`tasks/T059.md:253-255`):

> 253: 17. **`crpgc new prop`** follows `new`'s pattern
> 254:     (`crates/crpg-cli/src/main.rs:1775–1840`): `--slug`, `--id`, no
> 255:     `--entry-id`, name key `prop.<slug>.name`, `tags: []`, no `model`.

**ADR-0039 F1 row** (`docs/adr/0039-crpg-range-and-scope.md:1823`), the
row's own question about `crpgc new` (verbatim excerpt of that row):

> which `create` recipes and `crpgc new` kinds are missing (ruleset without `from`, ability, effect, encounter, faction, world, area, ui, graph, campaign, triggers; R3 O4, F7)?

**GC2** (`docs/adr/0039-crpg-range-and-scope.md:377-380`):

> 377: GC2. **Equality.** No decision favours P1 or P2 over P3, or the reverse.
> 378: ADR-0038 P4 and R1 cover P3's capabilities: every capability is a C operation
> 379: and a `crpgc` form first. That includes creating the new families and placing
> 380: X5 components.

**SP9 C5** (`docs/adr/0039-crpg-range-and-scope.md:536-539`):

> 536: SP9. **ADR-0038 P3** is replaced by GC1–GC4.
> 537: - I2 gains explorer groups for the new families.
> 538: - C5 gains recipes for them.
> 539: - K3's template copy covers them.

Supporting sources named by the brief: `tasks/T214.md` (T214a added
`create actions`; `tasks/T214.md:34`, `:121-123`), and `tasks/T216.md`
(`create ruleset` without `from`; `tasks/T216.md:18-26`, which explicitly
says `crpgc new ruleset` is T217, out of scope there, and "can reuse this
recipe once this merges" `:25-26`).

## 3. `crpgc new` today

**Definition** (`crates/crpg-cli/src/main.rs`):

- `NEW_USAGE` = `"crpgc new <type> --slug <s> --id <id> [--entry-id <id>]"`,
  `main.rs:49`.
- `NewKind` has five variants: `Creature`, `Item`, `Prop`, `Dialogue`, `Quest`
  (`main.rs:168-174`); `NewKind::parse` accepts exactly the strings `creature`,
  `item`, `prop`, `dialogue`, `quest` and returns `None` for anything else
  (`main.rs:179-188`).
- `parse_new` (`main.rs:488-555`): positional `<type>`, options `--slug`,
  `--id`, `--entry-id`; `--slug` and `--id` are required
  (`main.rs:529-531`); `NewKind::parse` else the shared usage error
  (`main.rs:532`); slug checked by `is_valid_slug` (`main.rs:533-535`); ids
  must parse as `Ulid` (`main.rs:536-540`); `dialogue` and `quest` require
  `--entry-id`, `creature`/`item`/`prop` forbid it (`main.rs:541-546`);
  `--entry-id` must differ from `--id` (`main.rs:549-553`). Dispatch:
  `parse_args` maps `"new"` to `parse_new` (`main.rs:267`); `run` maps
  `Command::New` to `run_new` (`main.rs:2563`).
- `run_new` (`main.rs:1656-1728`): builds one `crpg_data::Document` and prints
  it with `crpg_data::write_document(&document)` to **stdout**
  (`main.rs:1720-1727`); it writes no file and takes no campaign root. Every
  scaffold has `note: None`, explicit identities only, no clock/RNG/registry/
  filesystem lookup (`main.rs:1645-1655`).

**Each kind scaffolds** (`main.rs:1656-1728`):

| Kind | Document and fields | File written | Template/bytes |
|---|---|---|---|
| `creature` | `Document::Creature`: `id`, `slug`, `name: "creature.<slug>.name"`, `note: None`, `stats: {}`, `tags: []`, `faction: None`, `inventory: []`, `model: None` (`main.rs:1658-1668`) | none; canonical bytes on stdout | `crpg.creature/1` |
| `item` | `Document::Item`: `id`, `slug`, `name: "item.<slug>.name"`, `note: None`, `stats: {}`, `tags: []`, `model: None` (`main.rs:1669-1677`) | none; stdout | `crpg.item/2` |
| `prop` | `Document::Prop`: `id`, `slug`, `name: "prop.<slug>.name"`, `note: None`, `tags: []`, `model: None` (`main.rs:1678-1685`) | none; stdout | `crpg.prop/1` |
| `dialogue` | `Document::Dialogue`: `id`, `slug`, `name: "dialogue.<slug>.name"`, `note: None`, `entry: --entry-id`, `nodes: [{id: entry, body: End}]` (`main.rs:1686-1701`) | none; stdout | `crpg.dialogue/1` |
| `quest` | `Document::Quest`: `id`, `slug`, `name: "quest.<slug>.name"`, `note: None`, `entry: --entry-id`, `states: [{id: entry, name: "quest.<slug>.state.done", terminal: true, on_enter: [], transitions: []}]` (`main.rs:1702-1719`) | none; stdout | `crpg.quest/2` |

**Help text**: there is no `crpgc help` subcommand; `parse_args`
(`main.rs:259-277`) recognizes only `replay`, `validate`, `migrate`, `new`,
`schema`, `explain`, `fmt`, `lock`, `run`, `demo`, `play`. `crpgc new`'s only
human-facing text is `NEW_USAGE` (`main.rs:49`) and its stdout document.
ADR-0038 K2 (`docs/adr/0038-authoring-ux.md:360-362`) plans `crpgc help new`,
and T059's hand-over says the K1 task adds its row to `help.rs`'s `COMMANDS`
(`tasks/T059.md:1204-1206`), but no `help.rs` or `COMMANDS` exists in
`crates/crpg-cli/src` (not found: `ls crates/crpg-cli/src` lists only
`apply.rs`, `combat_apply.rs`, `commit.rs`, `demo.rs`, `main.rs`, `play.rs`).
The authorbench baseline help text (`tools/agents/authorbench/tools-baseline.txt:5-6`)
says: "`crpgc new <type> --slug <s> --id <id> [--entry-id <id>]` / Prints one
minimal valid document of that type to standard output. `<type>` is creature,
item, dialogue or quest." (it omits `prop` but is pinned, see section 7).

**Tests of `crpgc new`**:

- `crates/crpg-cli/tests/scaffolding.rs`:
  `new_usage_matrix_reports_one_line_with_exit_2` (`:119`),
  `new_rejects_dash_paths_without_relative_prefix` (`:216`),
  `new_creature_scaffold_matches_independently_specified_bytes` (`:229`),
  `new_item_scaffold_matches_independently_specified_bytes` (`:244`),
  `new_dialogue_scaffold_matches_independently_specified_bytes` (`:255`),
  `new_quest_scaffold_matches_independently_specified_bytes` (`:272`),
  `new_creature_validates_in_a_private_campaign` (`:329`),
  `new_item_validates_in_a_private_campaign` (`:339`),
  `new_dialogue_validates_in_a_private_campaign` (`:349`),
  `new_quest_validates_in_a_private_campaign` (`:359`),
  `dialogue_install_path_is_classified_and_exercised` (`:375`),
  `new_identities_are_valid_and_distinct` (`:396`),
  `llm_trial_responses_validate_in_private_campaigns` (`:612`).
  It pins exact bytes for creature/item/dialogue/quest
  (`scaffolding.rs:101-116`) and `NEW_USAGE` (`:89`).
- `crates/crpg-cli/tests/stems_and_props.rs`: `new_prop` (`:536`) pins
  `EXPECTED_PROP` (`:533`) and validates `prop` in a private campaign; it also
  rejects `--entry-id` and unknown type `props` with `NEW_USAGE` (`:590-602`);
  `every_generated_stem_and_plan` (`:121`) and `plan_schema_is_exact` (`:256`)
  pin the schema stems/plan schema.
- Unit tests in `crates/crpg-cli/src/main.rs` (`mod tests` at `:2609`):
  `assert_new_usage` helper `:4935`, `new_parser_accepts_all_types_in_either_order`
  `:4952` (lists creature/item/dialogue/quest), `new_parser_rejects_bad_grammar_as_single_usage_line`
  `:4988`, `new_non_unicode_text_is_usage` `:5113` (`#[cfg(unix)]`) and `:5148`
  (`#[cfg(windows)]`), `new_templates_carry_exact_identities_and_tags` `:5184`,
  `new_and_run_flag_shaped_option_values_are_usage` `:5719`, plus flag/usage
  cases at `:5029`, `:5278`, `:5376`, `:5440`, `:5449`, `:5464`, `:5531`,
  `:5633`, `:5687`, `:5701`, `:5740`, `:5744`, `:6334`.
- Goldens/snapshots touched by `new`: not found. Searched `golden`/`snapshot`
  in `crates/crpg-cli/tests` and `tools/agents/authorbench`; the CLI tests pin
  literal expected bytes inline (`scaffolding.rs:101-116`,
  `stems_and_props.rs:533`) rather than snapshot files. `crpgc new` participates
  in no replay golden.

## 4. Create recipes in `crpg-edit`

**Registration.** `crates/crpg-edit/src/intent/recipes.rs`:

- `KINDS: [&str; 19]` (`:29-50`): `world`, `area`, `creature`, `item`, `prop`,
  `faction`, `dialogue`, `dialogue-line`, `dialogue-choice`, `dialogue-end`,
  `quest`, `quest-state`, `encounter`, `ability`, `outcome-table`, `effect`,
  `ruleset`, `variable`, `actions`.
- `KIND_HINT` (`:52`) is the sorted hint string pinned by
  `crates/crpg-edit/tests/intent_recipes.rs:370`.
- `compile_op` routes `Op::Create` to `compile_create` (`recipes.rs:61-68`);
  `compile_create` normalizes `_` to `-`, checks `KINDS` (`:584-599`), checks
  present members against `takes(&kind)` (`:601-616`, `takes` at `:535-554`),
  then matches the kind to a compile function (`:619-635`); `_` reaches
  `compile_variable`.
- Plan decoding: `plan.rs:252` dispatches `"create"` to `parse_create`
  (`plan.rs:568-635`), whose allowed fields include `kind` as a plain string
  (`plan.rs:574`, `plan.schema.json` `op_create` `:85-165`, `kind` is
  `{"type": "string"}` at `plan.schema.json:103-105`, required `op`/`kind`).
  The kind names themselves are not enumerated in `plan.schema.json`.

**Table: family · recipe (file:line) · offered by `crpgc new` today**

`Document` families are the variants in `crates/crpg-data/src/document.rs:529-598`
(23 variants). "Recipe" points to the compile function (and `KINDS` entry) in
`crates/crpg-edit/src/intent/recipes.rs`; arguments are the members in `takes`
(`recipes.rs:537-552`), plus `kind` always. Every recipe writes its document(s)
at the current tag with `_note` absent, inserts into the parent document, and
writes locale text entries through its `Stager` (`recipes.rs:1-9`,
`crates/crpg-edit/AGENTS.md:140-149`).

| Family (`Document` variant, `document.rs:529-598`) | Recipe (file:line) | Arguments (`takes`, `recipes.rs`) | Offered by `crpgc new` today |
|---|---|---|---|
| Campaign (`crpg.campaign/1`) | none (not in `KINDS`, `:29-50`); K1 separate (section 5) | — | no |
| World (`crpg.world/1`) | `create world`: `compile_plain` `:713` (`KINDS` `:30`) | `as`, `slug`, `name`, `set` `:538`; writes `worlds/<slug>.json` (`:728-730,822`, name key `world.<slug>`) | no |
| Area (`crpg.area/1`) | `create area`: `compile_area` `:877` (`KINDS` `:31`) | `as`, `slug`, `name`, `parent`, `set` `:540`; writes `areas/<slug>/area.json` and `areas/<slug>/placements.json`, appends id to parent world `/areas/-` (`:896-941`) | no |
| Creature (`crpg.creature/1`) | `create creature`: `compile_plain` `:713` (`KINDS` `:32`) | `as`, `slug`, `name`, `rules`, `set` `:541`; writes `creatures/<slug>.json`, placeholder stats via `creature_stats` (`:732-736,840`) | **yes** (`NewKind::Creature`, `main.rs:169,181`) |
| Item (`crpg.item/2`) | `create item`: `compile_plain` `:713` (`KINDS` `:33`) | `as`, `slug`, `name`, `set` `:538`; writes `items/<slug>.json` | **yes** (`main.rs:170,182`) |
| Prop (`crpg.prop/1`) | `create prop`: `compile_plain` `:713` (`KINDS` `:34`) | `as`, `slug`, `name`, `set` `:538`; writes `props/<slug>.json` | **yes** (`main.rs:171,183`) |
| Dialogue (`crpg.dialogue/1`) | `create dialogue`: `compile_dialogue` `:960` (`KINDS` `:36`) | `as`, `slug`, `name`, `speaker`, `text`, `set` `:542`; requires `speaker` (creature or placement) (`:973-980`); writes `dialogue/<slug>.json` with an `NpcLine` and an end (`:986-1010`) | **yes** (`main.rs:172,184`) |
| Dialogue node: line (`dialogue-line`) | `create dialogue-line`: `compile_node` `:1065` (`KINDS` `:37`) | `as`, `parent`, `speaker`, `text`, `after`, `next`, `set` `:543`; inserts node into parent dialogue (`:1120+`) | no |
| Dialogue node: choice (`dialogue-choice`) | `create dialogue-choice`: `compile_node` `:1065` (`KINDS` `:38`) | `as`, `parent`, `text`, `after`, `next`, `set` `:544`; choice needs an end target (`:1128-1145`) | no |
| Dialogue node: end (`dialogue-end`) | `create dialogue-end`: `compile_node` `:1065` (`KINDS` `:39`) | `as`, `parent`, `after`, `set` `:545` | no |
| Quest (`crpg.quest/2`) | `create quest`: `compile_quest` `:1268` (`KINDS` `:40`) | `as`, `slug`, `name`, `style` (`simple` or `offered`), `set` `:546`; writes `quests/<slug>.json` with states from `SIMPLE`/`OFFERED` (`:1281-1293`) | **yes** (`main.rs:173,185`) |
| Quest state (`quest-state`) | `create quest-state`: `compile_quest_state` `:1352` (`KINDS` `:41`) | `as`, `name`, `parent`, `terminal`, `set` `:547`; inserts into parent quest `/states/-` (`:1374`) | no |
| Encounter (`crpg.encounter/1`) | `create encounter`: `compile_encounter` `:1398` (`KINDS` `:42`) | `as`, `slug`, `name`, `rules`, `with`, `set` `:548`; requires `with` placements (`:1412-1426`); writes `encounters/<slug>.json` | no |
| Ability (`crpg.ability/2`) | `create ability`: `compile_ability` `:1480` (`KINDS` `:43`) | `as`, `slug`, `name`, `rules`, `set` `:549`; copies ruleset's first listed ability, writes `abilities/<slug>.json`, appends id to ruleset `/abilities/-` (`:1494-1522`) | no |
| Outcome table (`crpg.outcome-table/1`) | `create outcome-table`: `compile_plain` `:713` (`KINDS` `:44`) | `as`, `slug`, `name`, `set` `:538`; writes `outcome_tables/<slug>.json` with default bands (`:784-800`) | no |
| Effect (`crpg.effect/1`) | `create effect`: `compile_plain` `:713` (`KINDS` `:45`) | `as`, `slug`, `name`, `set` `:538`; draws two ids, writes `effects/<slug>.json` (`:737,801-822`) | no |
| Ruleset (`crpg.ruleset/2`) | `create ruleset`: `compile_ruleset` `:1539` (`KINDS` `:46`) | `as`, `slug`, `name`, `from`, `set` `:550`; `from` optional: absent routes to `compile_blank_ruleset` `:1754` writing `rulesets/<slug>.json`, `abilities/<slug>-ability.json`, `outcome_tables/<slug>-outcome-table.json` (`:1788-1810`; T216, `tasks/T216.md:92-98,102+`); with `from` copies a ruleset | no |
| Placements (`crpg.placements/2`) | none in `create`; `place` appends a placement (`tasks/T103.md:927-932`; `docs/reviews/F1-m6-contract-audit.md:219`) | — | no |
| Triggers (`crpg.triggers/1`) | none in `create`; `on` with `area` creates/appends (`tasks/T103.md:970-974`; `docs/reviews/F1-m6-contract-audit.md:220`) | — | no |
| Graph (`crpg.graph/1`) | none in `create`; `on` writes pages (`tasks/T103.md:970-974`; F1-21 `docs/reviews/F1-m6-contract-audit.md:187`) | — | no |
| Locale (`crpg.locale/1`) | none in `create`; `text` writes entries (`tasks/T103.md:783-791`; F1 table `docs/reviews/F1-m6-contract-audit.md:221`) | — | no |
| Variables (`crpg.variables/1`) | `create variable`: `compile_variable` `:2021` (`KINDS` `:47`) | `slug`, `type` (one of `bool`, `fixed`, `integer`, `object_ref`, `text`, `unsigned`), `value` `:552`; writes or appends `variables/campaign_state.json` (`:2021-2105`) | no |
| Campaign lock (`crpg.campaign-lock/1`) | none in `create` (`tasks/T103.md:649-656`; F1 table `docs/reviews/F1-m6-contract-audit.md:223`) | — | no |
| Assets lock (`crpg.assets-lock/1`) | none in `create` (`tasks/T103.md:649-656`; F1 table `:224`) | — | no |
| UI (`crpg.ui/1`) | none in `create`; F22 plans `create ui` then `crpgc new ui` (`docs/adr/0039-crpg-range-and-scope.md:1834`) | — | no |
| Actions (`crpg.actions/1`) | `create actions`: `compile_actions` `:1944` (`KINDS` `:49`) | `slug` (1-32 bytes `[a-z][a-z0-9_]*`, not an engine namespace), `set` `:551`; draws no id, writes `actions/<slug>.json` with empty actions/checks/operations/triggers (`:1944-2017`; T214 `tasks/T214.md:53-59,136-150`) | no |

**Families with no create recipe**: Campaign, Graph, Triggers, Placements,
Locale, CampaignLock, AssetsLock, Ui (plus the node/state pseudo-families are
only `create` sub-kinds, not `Document` variants). Sources: `KINDS`
`recipes.rs:29-50` and the F1 "Missing recipes and `crpgc new` kinds" table
`docs/reviews/F1-m6-contract-audit.md:197-225`.

**Name/id differences to note for a CLI wrapper**: create recipes draw ids
from the caller-supplied `fresh` iterator (`recipes.rs:162`, `draw` calls in
every compile function) and use `as` handles, not `--id`; omitted slugs are
picked/made free by `pick_slug` (`recipes.rs:637-684`); display/name keys use
`free_key` = `<word>.<slug>` (`recipes.rs:299-308`) and locale text writes,
whereas `crpgc new` writes `name: "<kind>.<slug>.name"` and no locale
(`main.rs:1658-1719`). `kind` normalization accepts `_` as `-`
(`recipes.rs:589`).

## 5. `new campaign` / K1

**What K1 is**: ADR-0038 `docs/adr/0038-authoring-ux.md:353-360`:

> K1. **No campaign starts blank.** `crpgc new campaign <dir> --template <name> --slug <s> --name <text>` (and Campaign ▸ New…) writes a complete, valid, playable campaign: one world, one area `start`, a hero creature placed as the player start, a copy of the template's rules, locale, variables and both lock files, all with fresh ids. This is a host operation outside `crpg-edit` (C1 cannot open nothing).
>
> K2. Templates ship with the engine and are listed by `crpgc help new`: `starter-d6` (rules `minimal-d6`) and `starter-srd` (rules `srd-lite`), built from `rulesets/` and checked by a test that each validates and plays under `crpgc play` with scripted answers.

T059 puts `crpgc new campaign`, `crpgc help new` and U-K out of scope as "the
templates task, K1" (`tasks/T059.md:1163`), and its hand-over says the K1
task's `crpgc new campaign` adds a row to `help.rs`'s `COMMANDS` and replaces
T059's `new` help line (`tasks/T059.md:1204-1206`). D100 item 5 adds
`new campaign` from K1 to T217 (`tasks/DECISIONS-D100.md:9`). F1-08 records the
templates task as not in the plan and T103g templates absent
(`docs/reviews/F1-m6-contract-audit.md:174`), and the audit's family table
lists campaign as "K1 `new campaign` separate" (`:204`).

**What a new campaign needs written**: K1 lists one world, one area `start`, a
hero creature placed as the player start, a copy of the template's rules,
locale, variables and both lock files, all with fresh ids
(`docs/adr/0038-authoring-ux.md:353-359`). The loader requires `campaign.json`,
`campaign.lock`, `assets/assets.lock` (`crates/crpg-data/src/loader.rs:194`).
The campaign document carries `id`, `slug`, `name`, `_note`, `package`,
`version`, `engine`, `requires`, `entry: EntryPoint { world, area, spawn }`,
and optional `players` (`crates/crpg-data/src/document.rs:17-45`, `EntryPoint`
`:70-83`). T103g (unbuilt) plans `templates/starter-d6/` and
`templates/starter-srd/` (`tasks/T103.md:62,1025-1037`).

**Whether any code already creates one**: not found.
- `templates/` directory absent: `ls templates` fails, `git ls-files templates`
  is empty.
- No `starter-d6`/`starter-srd` or `new campaign`/`create campaign` in
  `crates`, `rulesets` or `campaigns` (search
  `grep -rn "starter-d6\|starter-srd\|new campaign\|create campaign" crates rulesets campaigns tools`
  returned only authorbench prompt/test fixture strings).
- `crpg-edit` has no campaign recipe (`KINDS` `recipes.rs:29-50`) and
  `crpgc new` has no campaign `NewKind` (`main.rs:168-174`).
- ADR-0038 K1 itself says it is "a host operation outside `crpg-edit` (C1
  cannot open nothing)" (`docs/adr/0038-authoring-ux.md:358-359`).
- The fixtures under `campaigns/fixtures/` are checked-in campaigns, not
  generated by code (e.g. `campaigns/fixtures/combat_basic` referenced at
  `tools/tests/test_authorbench.py:183`).

## 6. How `crpg-cli` calls `crpg-edit` today

**Not found**: `crpg-cli` does not depend on or call `crpg-edit` today.
Searches run:
- `grep -rn "crpg_edit\|crpg-edit" crates/crpg-cli crates/crpg-testkit crates/crpg-server crates/crpg-godot` returned none.
- `grep -rn "crpg-edit" --include=Cargo.toml .` returned only
  `crates/crpg-edit/Cargo.toml:2`.
- `crates/crpg-cli/Cargo.toml` dependencies are `crpg-core`, `crpg-data`,
  `crpg-persist`, `crpg-sim`, `crpg-testkit`, `serde_json`, `same-file`
  (`crates/crpg-cli/Cargo.toml:8-25`); `crates/crpg-cli/AGENTS.md:82-93`
  lists the same allowed dependencies and says the ALLOWED table grants the
  crate anything except `crpg-godot`.
- There is no `crpgc apply` subcommand yet: `parse_args` (`main.rs:259-277`)
  lists no `apply`; `crates/crpg-cli/src/commit.rs` is compiled with
  `#[allow(dead_code)]` and "nothing calls the commit yet" (`main.rs:13-14`).

**`tools/lint/deps.py` ALLOWED row**:
`"crpg-cli": (None, {"crpg-godot"}),` (`tools/lint/deps.py:73`); the only row
naming `crpg-edit` is `"crpg-server": (None, {"crpg-godot", "crpg-edit"}),`
(`tools/lint/deps.py:72`), whose crate does not currently import it either
(same grep above). `crpg-edit`'s own row is
`"crpg-edit": ({"crpg-core", "crpg-data", "crpg-rules"}, set()),`
(`tools/lint/deps.py:64`).

**The pattern a new `crpgc new` would copy** (lower-crate calls from the CLI):
`crpg-cli` calls lower crates directly from its command runners, e.g.
`run_new` calls `crpg_data::write_document` (`main.rs:1720`), `run_explain_with`
calls `collect_campaign_files_with`, `crpg_data::load_campaign` and
`crpg_data::explain_object` (`main.rs:1796-1810`), and `run` calls
`crpg_testkit::play_and_verify` (`main.rs:2511`). The CLI owns argument
parsing, streams and exit code buckets (`crpg-cli/AGENTS.md:20-23`), while the
lower crate owns semantics (`crates/crpg-cli/AGENTS.md:11-15`).

## 7. Tests, snapshots and goldens a change to `crpgc new` would touch

- **CLI `new` tests**: `crates/crpg-cli/tests/scaffolding.rs` (list and line
  numbers in section 3; exact expected bytes `:101-116`, `NEW_USAGE` `:89`,
  usage matrix `:119`, per-kind validate-in-private-campaign tests `:329-359`).
- **CLI `prop` and schema stems**: `crates/crpg-cli/tests/stems_and_props.rs`
  (`new_prop` `:536`, `every_generated_stem_and_plan` `:121`,
  `plan_schema_is_exact` `:256`, `plan_schema_line_endings` `:517`). Adding a
  document kind with a new no-recipe family does not add a schema stem, but
  `every_generated_stem_and_plan` pins the 25 stems
  (`crates/crpg-cli/AGENTS.md:149`; `stems_and_props.rs:109-118`
  `NEW_STEMS`).
- **CLI unit tests**: `crates/crpg-cli/src/main.rs:4952`
  (`new_parser_accepts_all_types_in_either_order`, enumerates the accepted
  types), `:4988` (bad grammar pinned to `NEW_USAGE`), `:5113`/`:5148`
  (non-Unicode usage), `:5184` (template identities/tags),
  `:5719` (flag-shaped values), plus the `NEW_USAGE` assertion helper at
  `:4935`.
- **CLI help snapshots**: not found. There is no `crpgc help` command or help
  snapshot; the usage lines are pinned as `NEW_USAGE` constants
  (`main.rs:49`, `scaffolding.rs:89`, `stems_and_props.rs:82`) and in
  `docs/architecture/crpg-cli.md:723,750`. T059's K1 hand-over says `crpgc
  new campaign` adds its row to `help.rs`'s `COMMANDS` (its test pins the
  list) and replaces T059's `new` line (`tasks/T059.md:1204-1206`); `help.rs`
  does not exist yet (`ls crates/crpg-cli/src`).
- **Authorbench baseline tools file**: `tools/agents/authorbench/tools-baseline.txt:5-6`
  describes `crpgc new` as creature/item/dialogue/quest only. It is loaded as
  the default tools file (`tools/agents/authorbench/authorbench.py:180-181`)
  and pinned verbatim by `tools/tests/test_authorbench.py:109` (`TOOLS_TEXT`)
  and `:608`. The `campaign-*` briefs build a campaign "from nothing"
  (`tools/agents/authorbench/briefs/campaign-small/prompt.txt:7`,
  `campaign-story/prompt.txt:7`) via the tool text; none of the briefs or
  `tools/tests/test_authorbench.py` calls `crpgc new` directly (search
  `crpgc new` in `tools/agents/authorbench/briefs` returned none; the scorer
  recognizes any `crpgc <subcommand>` invocation,
  `tools/agents/authorbench/authorbench_scoring.py:34`, and smoke-tests
  `validate`/`play`, `:404,445,487`).
- **`crpg-edit` recipe tests a shared-kind change touches**:
  `crates/crpg-edit/tests/intent_recipes.rs`:
  `plain_kinds` `:442`, `rules_recipes` `:872`, hint pin `:370`,
  `variable_creates_the_document_and_converts_each_type` `:1147`,
  `ruleset_without_from_writes_the_minimal_set` `:1626`,
  `ruleset_arguments_and_refusals` `:2046`, `a_blank_ruleset_is_one_undo_entry`
  `:2142`, and the T214 actions tests in `intent_actions.rs`. `KIND_HINT`
  (`recipes.rs:52`) is pinned at `intent_recipes.rs:370`.
- **Plan schema**: `crates/crpg-cli/schemas/plan.schema.json` is pinned byte
  exact by `plan_schema_is_exact` (`stems_and_props.rs:256`) and its create
  definition is `:85-165`; its `kind` is a plain string (`:103-105`), so new
  kind names do not change it, but new create members or type enums would
  (T214 `tasks/T214.md:102,121`; T216 `tasks/T216.md:89-90`).

## 8. Risks

- `crpgc new` only prints one document to stdout with no campaign root and no
  file writes (`main.rs:1720-1727`), while `create` recipes stage edits
  against an open `CampaignDocument` with caller-supplied ids and require an
  apply/commit path (`recipes.rs:584-635`; `main.rs:13-14` no `crpgc apply`).
- `crpg-cli` has no `crpg-edit` dependency (`crates/crpg-cli/Cargo.toml:8-25`,
  `tools/lint/deps.py:73`); adding it is a new edge, even though ALLOWED
  permits everything except `crpg-godot` (`crates/crpg-cli/AGENTS.md:82-93`),
  and `crpg-edit` currently has zero consumers (grep in section 6).
- Ids differ: `new` requires explicit `--id` and `--entry-id` with distinctness
  enforced (`main.rs:529-553`), while recipes draw ids from the caller's
  `fresh` iterator (`recipes.rs:162`, e.g. `:739`, `:896`) and bind `as`
  handles (`recipes.rs:692`, `handles_of`).
- Names and locale differ: `new` emits `name: "<kind>.<slug>.name"` and no
  locale entry (`main.rs:1658-1719`), while recipes use `free_key`
  `<word>.<slug>` (`recipes.rs:299-308`) and write locale text through
  `stager.finish` (e.g. `:929-941`, `:1298-1348`).
- Slugs differ: `new` uses the caller's slug verbatim after
  `is_valid_slug` (`main.rs:533-535`), while recipes validate a short name
  and make omitted slugs unique (`pick_slug` `recipes.rs:637-684`, short-name
  rule `:652-659`; actions uses a separate namespace rule `:1944-2017`).
- Kind spelling differs: `NewKind::parse` uses 5 words (`main.rs:179-188`);
  `KINDS` has 19 spellings including singular `variable`, `actions`,
  hyphenated `outcome-table`/`dialogue-line`/`dialogue-choice`/`dialogue-end`
  (`recipes.rs:29-50`), while schema stems/document names use `variables`
  (`crates/crpg-cli/tests/stems_and_props.rs:109-118`).
- Error surface differs: `new` reports every bad input as one usage line with
  exit 2 (`main.rs:427-433`, `:539-550`; pinned by `scaffolding.rs:89,119`
  and `stems_and_props.rs:82,590-602`), while a recipe failure is an `OpError`
  with code, pointer, message and hint (`recipes.rs:584-616`; e.g. kind hint
  `:52`, pinned at `intent_recipes.rs:370`).
- `create creature` draws placeholder stats (`recipes.rs:732-736,840`), while
  `crpgc new creature` emits empty stats (`main.rs:1662`); tests pin the new
  bytes (`scaffolding.rs:101`) and recipe output (`intent_recipes.rs:442`).
- The authorbench baseline text is stale for `new` (omits `prop`,
  `tools-baseline.txt:5-6`) but is pinned verbatim
  (`tools/tests/test_authorbench.py:109,608`); changing it fails the lint
  self-tests, and wording `new` as "every kind" while it stays pinned would
  contradict the frozen text.
- `new` has no `help` subcommand or help snapshot (`main.rs:259-277`); K1's
  `crpgc help new` and `COMMANDS` do not exist (`tasks/T059.md:1204-1206`),
  so "document which use `apply`" (F1-23, `F1-m6-contract-audit.md:189`) has
  no existing help text to extend.
- `create` recipes can append to a parent document and emit locale writes
  (`recipes.rs:1-9`), whereas `new` is side-effect free and deterministic from
  explicit operands (`main.rs:1645-1655`); tests pin repeated-call byte
  equality (`main.rs:5236-5243`).

## Agent log
- 2026-12-26 (UTC) · deepseek-v4.1-flash + T217-facts · Wrote the fact pack for `crpgc new` and the `crpg-edit` create recipes so the T217 contract can decide the new kind set and the K1 campaign path with cited facts.
