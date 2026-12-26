# T217 — `crpgc new` offers every document family with a `create` recipe, plus `new campaign` (draft A)

Status: **draft** (blind draft A; for the architect to merge with draft B). Kind C.
Base: `mgr/session-155-batch`; fact pack `docs/reviews/T217-crpgc-new-facts.md` (base `8fe5a627bdd525f5f867d34761dde78f66db2b75`, 2026-12-26). Doc slot: no cargo run. Values marked *derived* are read from code and must be confirmed on the first run; if one differs, stop and report rather than adjust a test. Notation: `id(n)` = `Ulid::from_u128(n)`; `open()` is the `one_area_one_creature` fixture; `fresh(100)` is `(100_u128..).map(id)`.

## Task

D100 item 5 (`tasks/DECISIONS-D100.md:9`) and F1-23 (`docs/reviews/F1-m6-contract-audit.md:189`): `crpgc new` scaffolds only `creature`, `item`, `prop`, `dialogue`, `quest` (`crates/crpg-cli/src/main.rs:168-174,179-188,1656-1728`), while `crpg-edit` has nineteen `create` kinds (`crates/crpg-edit/src/intent/recipes.rs:29-50`), fifteen of which are document families (`crates/crpg-data/src/document.rs:529-599`) and four are sub-document node/state recipes. This contract makes `crpgc new` offer every document family with a create recipe, keeps the five existing kinds byte-for-byte, and records `new campaign` (ADR-0038 K1, `docs/adr/0038-authoring-ux.md:353-359`) as its own blocked part.

## Parts

| Part | Crate | Scope |
|---|---|---|
| T217a | `crpg-edit` | public `create_kinds()` returning the one `KINDS` list; test and crate docs |
| T217b | `crpg-cli` | new `crpg-cli -> crpg-edit` edge (Q1), fifteen `NewKind`s, per-kind scaffold arms, flags, tests, authorbench baseline line |
| T217c | `crpg-cli` | K1 `crpgc new campaign <dir> --template <name> --slug <s> --name <text>` (blocked on T103g templates; see Q2) |

One commit each, order T217a then T217b. T217c is recommended to split to its own row/part after T103g (Q2); B9/B10 and its tests stay here as the specification if kept. No fixture, schema, plan codec, `crpg-data`, `crpg-rules`, `crpg-sim` or `crpg-contracts` edit.

## Readings

1. **One kind source (Q1).** `crpg-edit` owns `KINDS` (`crates/crpg-edit/src/intent/recipes.rs:29-50`). `crpg-cli` has its own `NewKind` (`crates/crpg-cli/src/main.rs:168-188`) and no `crpg-edit` dependency (`crates/crpg-cli/Cargo.toml:7-27`; search `crpg_edit|crpg-edit` in `crates/crpg-cli` found none). `tools/lint/deps.py:73` permits everything except `crpg-godot`, so the edge is legal but is still a user decision (Q1). Recommended A: T217a exports `create_kinds() -> &'static [&'static str]` (root re-export per `crates/crpg-edit/AGENTS.md:11-17`); T217b adds the edge and a drift test. B (no edge) duplicates `KINDS` in the CLI and scrapes `recipes.rs` source text in a drift test; rejected as a second source coupled to formatting.
2. **Offered families.** Of `KINDS` nineteen entries, four are sub-document recipes producing no `Document` variant: `dialogue-line`, `dialogue-choice`, `dialogue-end`, `quest-state` (`recipes.rs:37-41,1065,1352`; `document.rs:529-599`). The fifteen document families offered are `world, area, creature, item, prop, faction, dialogue, quest, encounter, ability, outcome-table, effect, ruleset, variable, actions` (`recipes.rs:30-48`; fact pack `:180-207`). `campaign` has no create recipe; it is K1's `new campaign` (`docs/adr/0038-authoring-ux.md:353-359`).
3. **Output form stays stdout.** `run_new` builds one typed `Document` and prints `crpg_data::write_document` to stdout with no file write (`main.rs:1656-1727`). Recipes compile against an open `CampaignDocument` stage, draw ids from `fresh`, bind `as` handles and write locale entries (`recipes.rs:1-9,584-635,692-701`; no `crpgc apply` exists, `main.rs:13-16`). Reusing recipes for stdout would need a campaign stage and an id stream the `--id` grammar lacks, and would change existing bytes (creature placeholder stats `recipes.rs:731-736` versus `new`'s empty stats `main.rs:1662`; `free_key` names `recipes.rs:299-308` versus `<kind>.<slug>.name` `main.rs:1658-1719`). So `new` keeps building single-document scaffolds from `crpg_data` types; the edge is only for the kind list. Differences from recipes are only where a recipe needs campaign state or companions, and each is pinned here.
4. **Five existing kinds unchanged.** `creature`, `item`, `prop`, `dialogue`, `quest` keep their exact arguments and bytes (`main.rs:1656-1719`; `scaffolding.rs:101-116,229-286`; `stems_and_props.rs:533-547`); `--entry-id` stays required for dialogue/quest and forbidden for creature/item/prop (`main.rs:541-552`).
5. **New flags and `actions`/`variable` identities.** `actions` has no id, slug, name or `ObjectKind`: its slug is the namespace and file name (`recipes.rs:1941-1970`; `tasks/T214.md:433-440`), so `new actions` takes `--slug` only and forbids `--id`/`--entry-id`. `variable` writes `VariablesDocument` with required `campaign` ULID and one declaration needing name/type/default (`recipes.rs:2021-2102`; `document.rs:506-519`), so `new variable` uses `--id` as the campaign id and adds `--type`/`--value`. `effect` draws two ids effect and modifier (`recipes.rs:737,801-819`), so adds `--modifier-id`. `ruleset` without `from` needs explicit pool and ability ids (`recipes.rs:1842-1879`; `tasks/T216.md:107-121`), so adds `--pool-id` and `--ability-id`. `ability` needs an outcome-table id (`tasks/T216.md:127-145`), so adds `--outcome-table`. `encounter` requires a ruleset and at least one placement (`recipes.rs:1411-1431`), so adds `--rules` and repeatable `--with`. Reference ids are syntax-checked ULIDs only: `new` opens no campaign, so a scaffold may fail `validate` until the target is installed.
6. **Kind spelling.** Exact `KINDS` spelling: singular `variable`, plural `actions`, hyphenated `outcome-table`; no `_` normalization (that is `compile_create`, `recipes.rs:589`). Schema stems are a different list (`variables`, `actions`; `stems_and_props.rs:86-118`) and are unchanged.
7. **Multi-document recipes.** `area` writes area and placements documents and edits the parent world (`recipes.rs:896-941`); from-less `ruleset` writes ruleset, ability and outcome table plus three locale keys (`recipes.rs:1754-1840`). `new` prints one document: `new area` prints `Document::Area`, `new ruleset` prints `Document::Ruleset`; companions and parent/locale edits remain with `apply create` (Q4 option A). No multi-document stdout format is invented.
8. **`new campaign` is K1 and not buildable at this base.** K1 requires one world, one area `start`, a hero creature placed as player start, a copy of the template's rules, locale, variables and both lock files, all with fresh ids (`docs/adr/0038-authoring-ux.md:353-359`); the loader requires `campaign.json`, `campaign.lock`, `assets/assets.lock` (`crates/crpg-data/src/loader.rs:194`). `templates/` is absent and no `starter-d6`/`starter-srd` or template code exists (fact pack `:252-265`; T103g plans `templates/starter-d6/` and `templates/starter-srd/`, `tasks/T103.md:62,1025-1037`). K1 is a host operation outside `crpg-edit` (`docs/adr/0038-authoring-ux.md:358-359`). Recommended split (Q2): T217 covers the fifteen document families now.
9. **Authorbench baseline is stale and pinned.** `tools/agents/authorbench/tools-baseline.txt:5-6` says `<type>` is creature, item, dialogue or quest (already omits `prop`); `tools/tests/test_authorbench.py:109` pins `TOOLS_TEXT` verbatim and `:608` uses it. Pick A: update line 6 and the pinned literal in the same commit (Q5).

## Interface

No `crpg-data` type, schema, plan field, `Op`, `OpCode`, `EditError` or `plan.schema.json` change.

**T217a `crpg-edit`** (`crates/crpg-edit/src/intent/recipes.rs`, re-exported at root as `crpg_edit::create_kinds`):

```rust
/// The kinds `create` accepts, in `KINDS` order.
pub fn create_kinds() -> &'static [&'static str] {
    &KINDS
}
```

**T217b `crpg-cli`**:

- `crates/crpg-cli/Cargo.toml` adds `crpg-edit = { path = "../crpg-edit" }` under `[dependencies]` (Q1 A); `Cargo.lock` follows cargo; no `tools/lint/deps.py` edit because the `crpg-cli` row already permits it (`:73`).
- `NewKind` becomes `World, Area, Creature, Item, Prop, Faction, Dialogue, Quest, Encounter, Ability, OutcomeTable, Effect, Ruleset, Variable, Actions`. `NewKind::parse` maps the exact fifteen words above (Reading 2).
- `NEW_USAGE` stays exactly `"crpgc new <type> --slug <s> --id <id> [--entry-id <id>]"` (`main.rs:49`) so every pinned usage test and doc stays green (Q5).
- `parse_new` keeps the existing flags and adds per kind only: `--rules <ulid>`, `--with <ulid>` (repeatable), `--outcome-table <ulid>`, `--modifier-id <ulid>`, `--pool-id <ulid>`, `--ability-id <ulid>`, `--type <word>`, `--value <text>`, using `take_option_value`/`option_text` (`main.rs:438-459`).
- `run_new` gains ten scaffold arms; `Command::New` gains the optional parsed values. No new module, writer or filesystem call.

Per-kind arguments (`--slug` required for all; anything not listed for the kind is usage):

| kind | `--id` | `--entry-id` | extra required | extra forbidden |
|---|---|---|---|---|
| `world`, `area`, `faction`, `outcome-table` | once | forbidden | — | — |
| `creature`, `item`, `prop` | once | forbidden | — | — |
| `dialogue`, `quest` | once | once, distinct | — | — |
| `encounter` | once | forbidden | `--rules`, `--with` (>=1) | — |
| `ability` | once | forbidden | `--outcome-table` | — |
| `effect` | once | forbidden | `--modifier-id` | — |
| `ruleset` | once | forbidden | `--pool-id`, `--ability-id` | — |
| `variable` | once (campaign id) | forbidden | `--type`, `--value` | — |
| `actions` | forbidden | forbidden | — | `--id`, `--entry-id` |

Every `--id`/`--entry-id`/reference flag value parses as `Ulid` (`main.rs:536-540`); `--with` values are distinct ULIDs. `--type` is one of `bool, fixed, integer, object_ref, text, unsigned` (`recipes.rs:55`). `--value` converts per `variable_default` (`recipes.rs:2105+`). Slug: `actions` uses `crpg_data::is_id_part` and rejects `is_engine_namespace` (`recipes.rs:1948-1970`); all other kinds use `is_valid_slug` (`main.rs:464-480`).

## Behaviour

Names use `<word>.<slug>.name` (`recipes.rs:723,739`; `outcome-table` → `outcome_table`); `actions` and `variable` have no name key. Every success prints one canonical `Document` to stdout with one LF, empty stderr, exit 0; every failure is one `crpgc: usage: <NEW_USAGE>` stderr line, empty stdout, exit 2. No filesystem, clock, RNG or registry lookup; repeated equal operands give equal bytes (`main.rs:1650-1655,1720-1727`).

- **B1 One kind source (T217a).** `crpg_edit::create_kinds()` returns the nineteen strings of `recipes.rs:29-50` in that order, the only create-kind list; `compile_create` keeps matching `KINDS`.
- **B2 Offered kinds.** `crpgc new` accepts exactly the fifteen document kinds listed in Reading 2; `dialogue-line`, `dialogue-choice`, `dialogue-end`, `quest-state` and every other word are usage exit 2 with `NEW_USAGE`. A drift test ties the set to `create_kinds()`.
- **B3 Existing five unchanged.** `creature`, `item`, `prop`, `dialogue`, `quest` keep their exact arguments and bytes (`main.rs:1656-1719`; `scaffolding.rs:101-116`; `stems_and_props.rs:533`).
- **B4 Grammar and flags.** `parse_new` enforces the Interface table: `--slug` required; `--id` once except forbidden for `actions`; `--entry-id` once and distinct for `dialogue`/`quest`, forbidden for the other thirteen; `--with` repeatable only for `encounter`, at least once, distinct; every extra flag only for its kind; duplicate non-repeatable flags, missing/flag-shaped values, unknown flags, non-Unicode text and malformed ULIDs are usage. `actions` slug is `is_id_part` and not an engine namespace; other slugs use `is_valid_slug`. `--value` parses per `--type` (`bool`: `true|false`; `fixed`: decimal text; `integer`: decimal i64; `unsigned`: decimal u64; `object_ref`: ULID text; `text`: literal string); malformed is usage.
- **B5 New single-document scaffolds.** With `id` = `--id`, `slug` = `--slug`, the ten added kinds produce:

| kind | document (canonical bytes through `write_document`) |
|---|---|
| `world` | `Document::World(World { id, slug, name: "world.<slug>.name", note: None, areas: [], variables: [] })` (`document.rs:88-106`) |
| `area` | `Document::Area(Area { id, slug, name: "area.<slug>.name", note: None, bounds: Bounds { min: [0,0,0], max: [1048576, 262144, 1048576] }, neighbours: [], ambience: None })` — recipe's 0–16 m/0–4 m/0–16 m bounds (`recipes.rs:894,904-907`); no placements file, no world edit |
| `faction` | `Document::Faction(Faction { id, slug, name: "faction.<slug>.name", note: None, relations: [] })` (`recipes.rs:777-783`) |
| `encounter` | `Document::Encounter(Encounter { id, slug, name: "encounter.<slug>.name", note: None, ruleset: <--rules>, participants: [{placement: <each --with in order>, initiative: 0}], respawns: None, engage: None })` (`recipes.rs:1432-1447`) |
| `ability` | `Document::Ability` equal to T216 B4 (`tasks/T216.md:127-145`) with `id`, `slug`, `name: "ability.<slug>.name"`, `outcome_table: <--outcome-table>`, `attribute: "attribute"`, `dice: "1d1"`, `cost: 1`, `damage: [{"amount":0,"outcome":{"type":"success"}}]`, `defense: {"type":"actor_attribute"}`, `ends_turn: true`, `requires_target: true`, `allow_self_target: false`, `extra_costs: []`; optional fields absent |
| `outcome-table` | `Document::OutcomeTable(OutcomeTable { id, slug, name: "outcome_table.<slug>.name", note: None, bands: [{min_margin: i64::MIN, outcome: Success}, {min_margin: 1, outcome: Failure}], natural_rules: [] })` (`recipes.rs:784-800`) |
| `effect` | `Document::Effect(Effect { id, slug, name: "effect.<slug>.name", note: None, aim: Slf, mod_type: slug, policy: StackAll, modifiers: [{id: <--modifier-id>, target: Roll, op: Add, value: 0, priority: 0, name: None}], duration_rounds: 1, grants: None })` (`recipes.rs:801-819`) |
| `ruleset` | `Document::Ruleset` equal to T216 B3 (`tasks/T216.md:107-121`) with `id`, `slug`, `name: "ruleset.<slug>.name"`, `package: <slug>` as `PackageId`, `version: 0.1.0`, stats `health` and `attribute` `int`, `health_stat: "health"`, `attributes: ["attribute"]`, pool `{id: <--pool-id>, max: 1, refresh: {type:"on_turn_start"}}`, `abilities: [<--ability-id>]`; optional fields absent; no companion ability/table and no locale write |
| `variable` | `Document::Variables(VariablesDocument { campaign: <--id>, variables: [VarDecl { name: slug, value_type: <--type>, default: <--value converted>, scope: Campaign, replicated: None }], note: None })` (`document.rs:506-519`; `recipes.rs:2076-2096`) |
| `actions` | `Document::Actions(ActionsDocument { note: None, namespace: slug, actions: [], checks: [], operations: [], triggers: [] })` (`recipes.rs:2002-2009`); `--id` forbidden |

  Every value above is *derived* from the cited recipe/contract lines; a difference stops implementation.
- **B6 References not looked up.** `--rules`, `--with`, `--outcome-table`, `--pool-id`, `--ability-id` and `variable`'s `--id` are ULID syntax checks only. No campaign opens and no reference resolves; `validate` reports dangling references later, not `new`.
- **B7 No side effects.** `run_new` stays pure: no file/dir/locale/environment/clock access, no `read_document`, no stage or `apply_ops`; returns today's `Outcome` shape (`main.rs:215-245`).
- **B8 Error surface unchanged.** Every refusal uses the single `NEW_USAGE` line and exit 2 (`main.rs:421-429,482-559`); no new code, pointer, hint or `OpError`. `crpgc new` has no help command (`main.rs:259-280`), so no help text is added.
- **B9 K1 `new campaign` (T217c, if kept).** `crpgc new campaign <dir> --template <name> --slug <s> --name <text>` is a host operation outside `crpg-edit` (`docs/adr/0038-authoring-ux.md:353-359`). Success: exit 0, empty stdout; creates or uses `<dir>` and writes a complete playable campaign: `campaign.json` whose `entry` names the world, single area `start` and hero placement; world and area documents (area directory from its path); hero creature; its placement as player start; copied template rules, locale, variables and both locks (`campaign.lock`, `assets/assets.lock`); every object with fresh ids (`loader.rs:194`; K1 `:353-359`). `--template` is `starter-d6` or `starter-srd` (K2 `:360-362`), files from `templates/<name>/` (T103g `tasks/T103.md:1025-1037`).
- **B10 K1 refusals.** Missing/unknown `--template`, missing/duplicate/flag-shaped option values or bad slug are exit 2 with `NEW_CAMPAIGN_USAGE` (`crpgc new campaign <dir> --template <name> --slug <s> --name <text>`) and create nothing. A destination that exists and is not an empty directory (any entry), is a file, or has missing template files is a domain failure exit 1 on stderr leaving the destination unchanged. An existing empty directory is accepted; an absent one is created; success leaves no partial destination.
- **B11 What `new` does not do.** No multiple documents, plan, locale entry, world/parent edit (`area`) or companion ability/table (`ruleset`); those stay with `apply create` (`recipes.rs:1-9`; `tasks/T214.md:416`; `tasks/T216.md:25-26`). No `crpgc apply`/`help` is added.

## Tests

All new are plain `#[test]`s; values are *derived* from the Behaviour table and confirmed on first run.

### Existing tests/baselines that change (nothing weakened)

| Where | Old | New |
|---|---|---|
| `tools/agents/authorbench/tools-baseline.txt:6` | `<type> is creature, item, dialogue or quest.` | `<type> is world, area, creature, item, prop, faction, dialogue, quest, encounter, ability, outcome-table, effect, ruleset, variable or actions.` |
| `tools/tests/test_authorbench.py:109` (`TOOLS_TEXT`) and `:608` (pinned comparison) | literal with old line 6 | identical new line 6; still compares the whole file verbatim (fact pack `:325-336`) |

Nothing else changes: `crates/crpg-cli/tests/scaffolding.rs:89,101-116,119-213,216-414,612`; `crates/crpg-cli/tests/stems_and_props.rs:82,121-172,256,517,533,536-602` (so `props` is still refused at `:590-595`); `crates/crpg-cli/src/main.rs:4952,4988,5113,5148,5184,5236-5240,5719`; `crates/crpg-edit/tests/intent_recipes.rs:370,442,872,1626,2046,2142`. The five kinds keep bytes/arguments (B3) and `NEW_USAGE` is unchanged (B8/Q5); `tools/lint/deps.py` needs no edit (`:73`).

### New tests: T217a (`crates/crpg-edit/tests/intent_recipes.rs`)

- **`create_kinds_lists_the_nineteen_recipes`** (B1). Input: none. Expected: `crpg_edit::create_kinds()` equals exactly `["world","area","creature","item","prop","faction","dialogue","dialogue-line","dialogue-choice","dialogue-end","quest","quest-state","encounter","ability","outcome-table","effect","ruleset","variable","actions"]` (19, `KINDS` order). Fails on reorder/drop/duplicate.

### New tests: T217b (`crates/crpg-cli/src/main.rs`, `mod tests`)

- **`new_offers_every_document_recipe_kind`** (B1, B2). Input: `crpg_edit::create_kinds()`. Expected: its set equals the 15 offered words plus exactly `dialogue-line`, `dialogue-choice`, `dialogue-end`, `quest-state`; `NewKind::parse` returns `Some` for all 15 and `None` for those four, `campaign`, `variables`, `props`, `dialogue-node`, `ui`, `graph`, `triggers`, `locale`. Fails on any drift.
- **`new_parser_accepts_new_kinds_in_either_order`** (B2, B4). For each new kind, argv with its minimal options before and after the positional parses to equal `Command::New` fields. Fails if order-dependent.
- **`new_kind_refusals_are_single_usage_line`** (B4, B8). Table over new kinds: missing/duplicate/unknown flag, `--id` on `actions`, `--entry-id` on a new kind, missing extra flag, duplicate `--with`, invalid ULID, `--type bogus`, wrong `--value`. Expected: exit 2, empty stdout, stderr exactly `crpgc: usage: {NEW_USAGE}\n`.
- **`new_scaffolds_have_no_side_effects`** (B7). Input: `run_new` for each new kind in a fresh temp cwd. Expected: exit 0, empty stderr, stdout decodes via `read_document`, temp dir empty before and after. Fails on any write/read/clock/RNG.

### New tests: T217b (`crates/crpg-cli/tests/scaffolding.rs`, black box)

Use 26-char distinct ULIDs: `WORLD_ID ...21`, `AREA_ID ...22`, `FACTION_ID ...23`, `ENCOUNTER_ID ...24`, `RULES_ID ...25`, `PLACEMENT_A ...26`, `PLACEMENT_B ...27`, `ABILITY_ID ...28`, `TABLE_ID ...29`, `EFFECT_ID ...30`, `MODIFIER_ID ...31`, `POOL_ID ...32`, `ABILITY_REF ...33`, `CAMPAIGN_ID ...01` (exact prefixes in test). Each asserts exit 0, empty stderr, stdout decodes/bytes as stated.

- **`new_world_scaffold_matches_expected_bytes`** (B2, B5): `new world --slug vale --id WORLD_ID` → `World { id: WORLD_ID, slug: "vale", name: "world.vale.name", note: None, areas: [], variables: [] }`; repeat call equal bytes.
- **`new_area_scaffold_matches_expected_bytes`** (B5, B11): `new area --slug cave --id AREA_ID` → `Area` `name: "area.cave.name"`, `neighbours: []`, `ambience: None`, bounds `[0,0,0]..[1048576,262144,1048576]`; one document, no placements file.
- **`new_faction_scaffold_matches_expected_bytes`** (B5): `new faction --slug wolves --id FACTION_ID` → `Faction` `name: "faction.wolves.name"`, `relations: []`.
- **`new_encounter_scaffold_matches_expected_bytes`** (B4, B5, B6): `new encounter --slug ambush --id ENCOUNTER_ID --rules RULES_ID --with PLACEMENT_A --with PLACEMENT_B` (refs absent from fixtures) → `Encounter` `name: "encounter.ambush.name"`, `ruleset: RULES_ID`, participants in order with `initiative: 0`, `respawns: None`, `engage: None`. Fails if refs resolve or order changes.
- **`new_ability_scaffold_matches_expected_bytes`** (B5): `new ability --slug strike --id ABILITY_ID --outcome-table TABLE_ID` → B5 minimal `Ability` with `name: "ability.strike.name"`, `outcome_table: TABLE_ID`, `dice: "1d1"`, `cost: 1`, `attribute: "attribute"`, damage `{amount:0, outcome:success}`, `defense: actor_attribute`, `ends_turn: true`, `requires_target: true`, `allow_self_target: false`, `extra_costs: []`.
- **`new_outcome_table_scaffold_matches_expected_bytes`** (B5): `new outcome-table --slug odds --id TABLE_ID` → `OutcomeTable` `name: "outcome_table.odds.name"`, bands `i64::MIN -> success`, `1 -> failure`, `natural_rules: []`.
- **`new_effect_scaffold_matches_expected_bytes`** (B4, B5): `new effect --slug bless --id EFFECT_ID --modifier-id MODIFIER_ID` → B5 `Effect` `mod_type: "bless"`, one modifier with `MODIFIER_ID`, `target: Roll`, `op: Add`, `value: 0`, `priority: 0`, `name: None`, `aim: Slf`, `policy: StackAll`, `duration_rounds: 1`, `grants: None`.
- **`new_ruleset_scaffold_matches_expected_bytes`** (B5, B6, B11): `new ruleset --slug mygame --id RULES_ID --pool-id POOL_ID --ability-id ABILITY_REF` → T216 B3 `Ruleset` `slug: "mygame"`, `name: "ruleset.mygame.name"`, `package: "mygame"`, `version: "0.1.0"`, stats health/attribute int, `health_stat: "health"`, `attributes: ["attribute"]`, pool id `POOL_ID` max 1 on_turn_start, `abilities: [ABILITY_REF]`; no companion docs/locale.
- **`new_variable_scaffold_matches_expected_bytes`** (B4, B5): `new variable --slug gold --id CAMPAIGN_ID --type integer --value 7` → `Variables { campaign: CAMPAIGN_ID, variables: [{name: "gold", value_type: Integer, default: Integer(7), scope: Campaign, replicated: None}], note: None }`. Fails if `--id` is an object id or wrong type.
- **`new_actions_scaffold_matches_expected_bytes`** (B2, B4, B5): `new actions --slug mygame` (and `my_game`) → `Actions { note: None, namespace: slug, actions: [], checks: [], operations: [], triggers: [] }`; `--slug quest` (engine namespace) and adding `--id` fail with `NEW_USAGE`.
- **`new_kind_usage_matrix_reports_one_line_with_exit_2`** (B2, B4, B8): for each new kind missing `--slug`, missing `--id` where required, duplicate option, unknown option, `--entry-id`, invalid slug (`Bad`, `-x`, `a--b`), wrong `--value` for type; unknown kinds `variables`, `props`, `dialogue-line`, `graph`, `campaign`. All exit 2, empty stdout, stderr exactly `NEW_USAGE`.
- **`new_document_scaffolds_validate_in_private_campaigns`** (B5, B6): install self-contained outputs (`world`, `area`, `faction`, `outcome-table`, `effect`, `actions`, `variable` with fixture campaign id `id(1)`) into copies of `one_area_one_creature` with matching locale keys; `crpgc validate <dir> --json` → exit 0, `[]\n`. Referenced scaffolds (`encounter`, `ability`, `ruleset`) are asserted structurally by `read_document`, since dangling refs are reported by `validate` until installed.

### New tests: T217c (`crates/crpg-cli/tests/scaffolding.rs`, only if Q2 keeps it)

Blocked on T103g templates (`templates/` absent); if templates are absent, T217c is not done, do not weaken tests.

- **`new_campaign_refuses_non_empty_directory`** (B10): temp dir with one sentinel file, then `new campaign <dir> --template starter-d6 --slug game --name "Game"` → exit 1, single stderr line naming the directory, empty stdout, sentinel and entries unchanged.
- **`new_campaign_refuses_bad_arguments_with_own_usage`** (B10): bad `--template`, missing `--slug`/`--name`, duplicate option, flag-shaped value → exit 2, stderr exactly `NEW_CAMPAIGN_USAGE`, destination absent/unchanged.
- **`new_campaign_allows_empty_directory_and_creates_a_valid_campaign`** (B9): absent dir and existing empty dir; `--template starter-d6 --slug game --name "New Game"` → exit 0, empty stdout/stderr; directory has `campaign.json`, `campaign.lock`, `assets/assets.lock`, one world, area `start` with placements, hero placement matching `campaign.json /entry`, copied rules/locale/variables, distinct fresh ids; `validate --json` gives `[]\n`. Fails on missing file, reused id or invalid entry.

## Owns

```
T217a: crates/crpg-edit/src/intent/recipes.rs
       crates/crpg-edit/src/intent/mod.rs
       crates/crpg-edit/src/lib.rs
       crates/crpg-edit/tests/intent_recipes.rs
       crates/crpg-edit/AGENTS.md
       docs/architecture/crpg-edit.md
T217b: crates/crpg-cli/Cargo.toml
       Cargo.lock
       crates/crpg-cli/src/main.rs
       crates/crpg-cli/tests/scaffolding.rs
       crates/crpg-cli/AGENTS.md
       docs/architecture/crpg-cli.md
       tools/agents/authorbench/tools-baseline.txt
       tools/tests/test_authorbench.py
T217c: crates/crpg-cli/src/main.rs
       crates/crpg-cli/tests/scaffolding.rs
       (templates/ are T103g's, not owned here)
```

No `tasks/`, ADR, review, fixture, schema or `crpg-contracts` edit.

## Docs this task updates

Signed per the root rule in the same commit; append one log line to each AGENTS.md.
- `crates/crpg-edit/AGENTS.md` Public surface (`:11-36`): name `crpg_edit::create_kinds` as the one kind list; append log.
- `docs/architecture/crpg-edit.md` recipe section (`:190-202`): `create_kinds()` is the one exported list, `KINDS` its only source.
- `crates/crpg-cli/AGENTS.md` Allowed dependencies (`:82-93`) and schema/new trap (`:149-158`): add `crpg-edit` under Q1 A and state `new_offers_every_document_recipe_kind` ties kinds to `create_kinds()`; append log.
- `docs/architecture/crpg-cli.md` T013/`new` invariants (usage lines at `:723,750` stay): fifteen kinds, per-kind flags, no file writes, K1 `new campaign` if kept.
- `tools/agents/authorbench/tools-baseline.txt:6` and `tools/tests/test_authorbench.py:109,608`: new `<type>` list.

## Errors

No new `OpCode`, `EditError`, `DiagnosticCode` or error struct. `new` keeps one usage error: exit 2, empty stdout, stderr `format!("crpgc: usage: {NEW_USAGE}\n")` (`main.rs:421-429,488-559`).

| Condition (T217b) | Exit | Stream |
|---|---|---|
| unknown/forbidden `<type>` (the four sub-kinds, `campaign`, `variables`, `props`) | 2 | `NEW_USAGE` |
| missing `--slug`; missing/duplicate `--id` (not `actions`); `--id` on `actions`; wrong `--entry-id`; equal `--id`/`--entry-id` | 2 | `NEW_USAGE` |
| missing/duplicate/unknown extra flag; missing, flag-shaped or non-Unicode value; invalid `Ulid`; duplicate/zero `--with` | 2 | `NEW_USAGE` |
| invalid slug; `actions` not `is_id_part` or in `ENGINE_NAMESPACES`; unknown `--type`; malformed `--value` | 2 | `NEW_USAGE` |
| T217c bad/missing args or unknown `--template` | 2 | `crpgc: usage: {NEW_CAMPAIGN_USAGE}\n`, create nothing |
| T217c destination exists non-empty or is not a dir; template missing | 1 | one stderr line, destination unchanged |

## What must not change

- Bytes and arguments of `creature`, `item`, `prop`, `dialogue`, `quest` (`main.rs:1656-1719`; `scaffolding.rs:101-116`; `stems_and_props.rs:533`) and `NEW_USAGE` (`main.rs:49`).
- `KINDS` membership/order and `KIND_HINT` (`recipes.rs:29-52`; `intent_recipes.rs:370`); every existing recipe output, `Op`, `OpCode`, `EditError`, plan codec and `crates/crpg-cli/schemas/plan.schema.json`.
- All 25 generated schema stems and `is_schema_stem` (`main.rs:567-597`; `stems_and_props.rs:121-172`), every fixture, snapshot and golden byte.
- `crpg-data`, `crpg-core`, `crpg-rules`, `crpg-sim`, `crpg-contracts`, `rust-toolchain.toml`, root lint tables. No `HashMap`/`HashSet`, floats (rules paths), file I/O, clock or RNG in `crpg-edit`; `new` stays pure. No test weakened or deleted; dependencies only the Q1 edge, no external crate.

## Definition of done

```
cargo fmt --all
cargo clippy -p crpg-edit --all-targets -- -D warnings
cargo test -p crpg-edit
cargo clippy -p crpg-cli --all-targets -- -D warnings
cargo test -p crpg-cli
python tools/lint/deps.py
python tools/lint/determinism.py
python -m unittest discover -s tools/lint -p "test_*.py"
git diff --check
```

T217a runs the `crpg-edit` lines; T217b all; T217c also needs T103g templates. `git diff --name-only <base>` lists only the part's Owns paths. If any derived value disagrees with code, stop and report rather than edit a test.

## Out of scope

- Any implementation/commit from this doc-only drafting slot; `tasks/`, ADR or review edits.
- New `NewKind` for families without a `create` recipe (`graph`, `triggers`, `ui`, `locale`, `placements`, `campaign-lock`, `assets-lock`; F1-23 lists them, D100 limits T217 to families with a create recipe).
- T103g templates and K1 template files; `crpgc apply`, `crpgc help`, `help.rs`; forms/explorer groups (T060/T061); F2 families; moving graph/triggers/ui/locale creation into recipes; changing `crpg-data` shapes.

## Open questions for the architect

Options and pick for each; `[user]` marks a decision only the user can make (edges and row scope/text). Nothing is silently assumed.

1. **`crpg-cli -> crpg-edit` edge `[user]`.** Today no edge (`crates/crpg-cli/Cargo.toml:7-27`, `tools/lint/deps.py:73`), and `crpg-edit` has no consumers (fact pack `:268-289`). **A (pick):** add the edge and export `crpg_edit::create_kinds()`; one source, one test, small compile cost. **B:** no edge; duplicate the list in the CLI and scrape `recipes.rs` in a drift test; two sources, formatting-coupled. Root AGENTS requires user approval for a dependency; pick A, user confirms.
2. **Where K1 `new campaign` lives `[user]`.** Templates do not exist (`templates/` absent; T103g unbuilt, fact pack `:252-265`) and fresh ids have no source in `crpg-cli` (`main.rs:1650-1655` takes explicit ids). **A (pick):** split `new campaign` to its own row/part after T103g; T217 covers the fifteen document families. **B:** keep T217c in this row, blocked until T103g. **C:** pull minimal templates into T217 (out of scope, duplicates T103g). Pick A; user decides row split.
3. **Fresh-id source for `new campaign` `[user]` (only if Q2 B).** **A (pick):** K1/T103g host copy supplies fresh ids; **B:** CLI generates random ULIDs (new entropy policy, absent today); **C:** caller supplies ids via flags (K1 grammar `docs/adr/0038-authoring-ux.md:353` does not list them). Pick A/defer.
4. **Multi-document recipes in `new` `[architect]`.** `area` writes area+placements+world insert (`recipes.rs:896-941`); from-less `ruleset` writes three documents plus locale (`recipes.rs:1754-1840`). **A (pick):** `new` prints the primary document and leaves companions/parent/locale to `create`; one-document stdout, no campaign root. **B:** invent a multi-document stdout bundle (new wire shape). **C:** add a campaign root and call `apply create` (needs `crpgc apply`, T059d; changes `new`'s contract). Pick A.
5. **Usage text and authorbench baseline `[user]`.** `NEW_USAGE` is pinned in `main.rs:49`, `scaffolding.rs:89`, `stems_and_props.rs:82`, docs `crpg-cli.md:723,750`; authorbench line 6 is pinned by `test_authorbench.py:109,608`. **A (pick):** keep `NEW_USAGE` unchanged; update authorbench line 6 and its literal (agent-facing manual currently omits `prop`). **B:** leave both stale (no test churn). **C:** extend `NEW_USAGE` with new flags and update all pinned copies. Pick A; wording is the user's.
6. **Per-kind flags for reference-taking scaffolds `[architect]`.** **A (pick):** Interface flags (`--rules`, `--with`, `--outcome-table`, `--pool-id`, `--ability-id`, `--modifier-id`, `--type`, `--value`) with syntax-only ULID checks; every family offered now. **B:** offer only self-contained families until `crpgc apply` (drops five families, contrary to D100). **C:** one generic `--set` JSON blob (second grammar, no gain). Pick A.
7. **`actions`/`variable` identities `[architect]`.** **A (pick):** `actions` forbids `--id` (no id in `crpg.actions/1`; T214 Decision 1 `tasks/T214.md:433-440`); `variable` uses `--id` as the campaign id (`document.rs:509-519`) plus `--type`/`--value`. **B:** add `--campaign-id` for variable (clearer, one more flag). **C:** keep `--id` for actions and ignore it (bad, unused required operand). Pick A.

## Agent log
- 2026-12-26 (UTC) · opencode-go/deepseek-v4.1-flash + T217-draft-a · Wrote blind draft A of the T217 contract so the architect can merge two independent readings of `crpgc new` and K1.
