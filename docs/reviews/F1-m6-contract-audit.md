# F1 — audit of the M6 editor contracts against ADR-0039

## Header

- **Base commit:** `9163dc37` (`9163dc376a0a552f074f28da19a48566b21e27c0`).
- **Date:** 2026-12-25 (UTC).
- **Audited:** `tasks/T103.md` (T103a–g), `tasks/T059.md` (T059a–e), `tasks/T168.md`
  (T168a–d); T061 and T110 via their rows `tasks/BACKLOG.md:219-220`; the M6
  rows in `docs/IMPLEMENTATION_PLAN.md:326-334,362`; and the implemented code:
  `crates/crpg-edit/src/intent/*`, `crates/crpg-cli/src/main.rs` (`new`,
  schemas), `crates/crpg-data/src` document families, and the T168 code in
  `crates/crpg-script`, `crates/crpg-server` and `crates/crpg-godot`.
- **Against:** ADR-0039 SP9 (`docs/adr/0039-crpg-range-and-scope.md:536-539`),
  GD2 (`:441-445`), GD11 (`:483-485`), GD12 (`:487-493`), L4 (`:285-290`), X5
  (`:355-367`), UA4 (`:426-428`), A0–A3 (`:561-1332`), and the dated notes
  (`:2152-2249`), especially D87's notes 5 and 7 and Q3 (`:2200-2202`).
- **Implemented or not (evidence):**
  - **T103a–f:** implemented. `crates/crpg-data/src/canonical.rs:94,122`
    (`JsonValue`, `parse_json`), `crates/crpg-data/src/loader.rs:146-156`
    (`word`, `from_word`), `crates/crpg-edit/src/intent/{mod,recipes,pages,world,objects,fields,schema,units,hints,refs}.rs`,
    `crates/crpg-edit/src/plan.rs:206,1005`; `intent_*.rs` and `plan_codec.rs`
    tests exist. **T103g is not implemented:** `git ls-files templates` is empty
    and there is no `crates/crpg-edit/tests/intent_templates.rs`,
    `intent_codes.rs` or `plans/u_t103_5.plan.json`; `tasks/BACKLOG.md:210`
    records only T103b as done on its batch.
  - **T059a–c:** implemented. `crates/crpg-data/src/package.rs:242`
    (`asset_digest`), `crates/crpg-cli/src/commit.rs`, `NewKind::Prop`
    (`crates/crpg-cli/src/main.rs:168-186`), `PLAN_SCHEMA_JSON`
    (`main.rs:1872`). **T059d–e are not implemented:** there is no
    `crates/crpg-cli/src/plan_apply.rs` or `help.rs`, `Command` (`main.rs:112-145`)
    has no `Apply`/`Help`, and no `apply.rs`/`help.rs`/`story_plan.rs` test
    exists; `tasks/BACKLOG.md:218` records only T059b–c.
  - **T168a–d:** merged (`tasks/BACKLOG.md:138`): `crates/crpg-script/src/campaign.rs:38,84`,
    `crates/crpg-server/src/host/pages.rs:47-117`,
    `crates/crpg-server/src/host.rs:1227-1250`, and
    `crates/crpg-godot/src/core/mod.rs:930-940`. Two low test gaps stay open
    (`tasks/BACKLOG.md:469-470`).
  - **T060, T061, T062, T063, T064, T065, T066, T067, T068, T110:** no task
    files and no code; only `docs/IMPLEMENTATION_PLAN.md` rows and the open
    T061/T110 backlog rows. `apps/` contains only `client/`; there is no
    `apps/editor` or `crates/crpg-godot` editor module. The generic forms are
    therefore **not found** (search: `git grep -n "explorer\|property form" --
    crates apps` returns no code).

## The F1 questions

### 1. Are recipes, explorer groups and forms ready for the new families?

**Partly.** Recipes exist for the 18 pre-F2 kinds only
(`tasks/T103.md:853-857`; `crates/crpg-edit/src/intent/recipes.rs:28-48`), and
none exists for F2's new families — creation, progression, equipment, rests,
reactions, damage routing, permanent effects, target stats in rolls or
conditions (`docs/adr/0039-crpg-range-and-scope.md:1824`). Explorer groups and
forms are neither contracted nor implemented: T060 and T061 are open rows only
(`docs/IMPLEMENTATION_PLAN.md:326-327`; `tasks/BACKLOG.md:219-220`), and
ADR-0038 I2's group list (`docs/adr/0038-authoring-ux.md:180-188`) predates F2
and X5. SP9 explicitly requires I2's explorer groups and C5's recipes to gain
the new families (`docs/adr/0039-crpg-range-and-scope.md:536-539`).
**Fix:** F2 plus a new editor-contract row must add the document kinds,
`ObjectKind`/reference kinds, recipes, explorer groups and schema-driven forms
for every new family; T060/T061 must stop being un-contracted. See F1-07,
F1-10.

### 2. Do the generic forms handle expressions and tables?

**No / not established.** T061's only row names the four T167a keywords, a
pool picker and the `on` tag picker (`tasks/BACKLOG.md:219`;
`docs/IMPLEMENTATION_PLAN.md:327`); no expression grammar, table row editor or
condition editor is required, and there is no form code at all. T103's generic
schema walk handles `oneOf`, `anyOf`, lists and maps at the operation layer
(`tasks/T103.md:729-767`), but its `on` path explicitly refuses `List` and
`Map` page arguments (`tasks/T103.md:960-963`;
`crates/crpg-edit/src/intent/pages.rs:280-314`) even though `ValueType` has
both (`crates/crpg-data/src/types.rs:224-227`). ADR-0039's F1 question asks for
this check (`docs/adr/0039-crpg-range-and-scope.md:1823`); F2 adds the data
shapes and expressions (`:1824`), and ADR-0038 I4 says every schema-described
field gets a generated form (`docs/adr/0038-authoring-ux.md:190-196`).
**Fix:** pin generic list/map/table rows and an expression/condition editor in
T061's contract; allow recursive List/Map page arguments in T103/F5 (F1-11,
F1-12).

### 3. Does T110's template copy cover the families?

**No.** T103 B-K9 copies only the ruleset, its abilities, outcome tables and
effects, and keeps non-indexed ids (`tasks/T103.md:910-918`); T103 Reading 16
limits the source to a ruleset already in the campaign (`:254-266`). T110's
only row is "K3's origin field and copying rules from outside the campaign"
(`tasks/BACKLOG.md:220`; `docs/IMPLEMENTATION_PLAN.md:362`). Neither names
F2's ruleset-owned families (creation steps/packages, progression tables,
equipment slots, rest kinds, reactions, conditions, damage routing, permanent
effects), although SP9 requires K3's template copy to cover them
(`docs/adr/0039-crpg-range-and-scope.md:536-539,1824`). **Fix:** enumerate and
remap every ruleset-owned F2 family in T110's contract and T103 B-K9; also add
a ruleset recipe without `from` (F1-01, F1-02).

### 4. Does T168 feed the new events?

**Partly — only deaths, plus quest entries raised inside the same page pass.**
T168 B-2 maps only `HistoryEvent::Died` to `ScriptEvent::Died`
(`tasks/T168.md:508-515`); `crates/crpg-server/src/host/pages.rs:47-63` keeps
only that payload, and `ScriptEvent` has only `Died` and `QuestEntered`
(`crates/crpg-script/src/interpreter.rs:169-184,190-210`). No host history or
operation event feeds dialogue choices, variable writes, item/rest/level-up
operations, travel, movement or kernel-hook triggers that F4/F5/F8/F14 add
(`docs/adr/0039-crpg-range-and-scope.md:1826-1832`). **Fix:** extend
`ScriptEvent` and the host bridge in F5/F14 so every committed event and hook
reaches pages; keep T168's one-pass-per-operation guarantee. See F1-19.

### 5. Do T062, T063 and T068 draw areas from data?

**Not established; no.** T062, T063 and T068 are one-line plan rows only
(`docs/IMPLEMENTATION_PLAN.md:328-329,334`), with no contracts, and no editor
code exists. T063 puts a heightfield in `crpg-data` package data; T068 says
"Play: in-process server plus client from the editor"; none names the data
source of area geometry/placements/triggers, `Campaign.entry`, or run-time
areas. ADR row A.9 scores areas drawn from data as a gap with those rows and
F11 as owners (`docs/adr/0039-crpg-range-and-scope.md:1576`), A3.4 requires
`start` at `Campaign.entry` (`:1102-1121`), GD2 says no contract may assume
every World area exists in the package (`:441-445`), and GD11 forbids an
overhead-camera assumption in sim/protocol facts (`:483-485`). Current
`crpg-godot` still opens `first_encounter` (`crates/crpg-godot/src/core/mod.rs:943`)
and only reads `Area.bounds` (`crates/crpg-godot/src/core/authority/v4.rs:23-51`).
**Fix:** each M6 contract must name `CampaignDocument`/definition as the area
source, carry GD2's authored-vs-runtime split and T068's A3.4 start/L4
authority/GD11 guard (F1-15, F1-16).

### 6. Which `create` recipes and `crpgc new` kinds are missing?

**`create` recipes present:** world, area, creature, item, prop, faction,
dialogue, dialogue-line, dialogue-choice, dialogue-end, quest, quest-state,
encounter, ability, outcome-table, effect, ruleset (only with `from`), variable
(`tasks/T103.md:853-857`; `crates/crpg-edit/src/intent/recipes.rs:28-48`).
**Missing `create` recipes:** ruleset without `from`; `ui`; `graph`; `triggers`;
`campaign`; `actions` (`crpg.actions/1`); and every F2 family (F1-01, F1-03,
F1-04, F1-07, F1-21). **`crpgc new` kinds present:** creature, item, prop,
dialogue, quest only (`crates/crpg-cli/src/main.rs:168-186,1795-1870`;
T059 only added `prop`, `tasks/T059.md:253-255`). **Missing `crpgc new`
kinds:** campaign, world, area, ruleset, ability, outcome-table, effect,
encounter, faction, variable, dialogue-line, dialogue-choice, dialogue-end,
quest-state, graph, triggers, ui, actions. `crpgc new campaign` is K1's and
was explicitly left to the templates task (`tasks/T059.md:1163,1204`;
`docs/adr/0038-authoring-ux.md:353-360,909`). See the per-family table below
and F1-08, F1-23.

### 7. Do M6 forms show the `not_executed` warnings?

**No.** ADR-0038 I6 says Problems renders `validate()` only
(`docs/adr/0038-authoring-ux.md:199-204`), which is what `crpg-edit`'s receipt
calls (`crates/crpg-edit/src/document.rs:367,439`). F0q puts `not_executed`
warnings — dialogue, placed props/items, `QuestState.terminal`, models, etc. —
in the separate `validate_runnable` pass (`crates/crpg-data/src/runnable.rs:123-127,292-298,450`;
`docs/adr/0039-crpg-range-and-scope.md:1255-1268`;
`docs/adr/0039-crpg-range-and-scope.md:2159-2166`). Neither T060/T061's rows (`docs/IMPLEMENTATION_PLAN.md:326-327`)
nor T103/T059's tests/examples mention warnings: T103's recipe tests pin
`diagnostics: []` for dialogue/quest/area/creature (`tasks/T103.md:1477,1492,1501-1503,1513`)
and T059 B-H3/B-H4 pin `diagnostics: []` and clean story-plan output for
examples that create props, dialogues and terminal quest states
(`tasks/T059.md:749-758,540`). ADR-0039 row F1 asks this explicitly
"dialogue above all" (`docs/adr/0039-crpg-range-and-scope.md:1823`). **Fix:**
T060/T061 (and T059d's receipt) show `validate_runnable` warnings; relax
empty-diagnostic assertions to allow documented warnings (F1-13).

## Findings table

| id | Contract and item (file:line) | Narrow assumption | ADR item (file:line) | What a game creator could not do | Smallest fix | Owner row | Severity |
|---|---|---|---|---|---|---|---|
| F1-01 | T103 B-K9, Reading 16 `tasks/T103.md:910-918,254-266`; code `crates/crpg-edit/src/intent/recipes.rs:45` (`ruleset` recipe requires `from`) | A new ruleset is only a copy of one already in the campaign; there is no blank/new ruleset recipe | F1 row `docs/adr/0039-crpg-range-and-scope.md:1823`; SP9 `:536-539`; GC3 `:382-384` (ruleset neither PF2e nor minimal-d6) | Author a ruleset from scratch for a new game; must start by cloning an existing ruleset or hand-write JSON | Add `create ruleset` without `from` (minimal valid defaults) to T103/T059 plan/help and tests | New row (F2/T103 recipe, T110 GUI) | high |
| F1-02 | T103 B-K9 `tasks/T103.md:910-918`; T110 row `tasks/BACKLOG.md:220`; plan row `docs/IMPLEMENTATION_PLAN.md:362` | K3's copy covers only the ruleset, abilities, outcome tables and effects; it keeps non-indexed ids and does not enumerate F2's ruleset-owned data | SP9 `docs/adr/0039-crpg-range-and-scope.md:536-539`; F2 `:1824`; ADR-0038 K3 `docs/adr/0038-authoring-ux.md:365-371` | Copy a template ruleset without losing creation steps/packages, progression tables, equipment slots, rest kinds, reactions, conditions, damage routing, permanent effects or target-stat-roll rules | Enumerate every F2 ruleset-owned family in T110's contract and T103 B-K9; copy with fresh ids and remap every reference | T110 + T103/F2 | high |
| F1-03 | T103 kind list `tasks/T103.md:853-857`; code `recipes.rs:28-48`; T103 C4 slug kinds `:709-713`; F22 row `docs/adr/0039-crpg-range-and-scope.md:1834` | No create/address/plan path for `crpg.ui/1`; the editor cannot reach a UI document (no id, not an indexed kind) | Context `docs/adr/0039-crpg-range-and-scope.md:111-113`; A.8 row `:1575`; F22 `:1834`; UA4 `:426-428` | Create or edit a ruleset UI document or a custom UI component through `create`, a plan or a form | F22 adds a UI addressing rule, `create ui` recipe in `crpg-edit`, `crpgc new ui`, and T061 forms from parameter schemas | F22 (existing) + T061 | high |
| F1-04 | T103 kind list `tasks/T103.md:853-857`; `recipes.rs:28-48`; T059 plan kinds `tasks/T059.md:583-597`; `crpg-data` `Document::Actions` `crates/crpg-data/src/document.rs:596-598`, `crates/crpg-data/src/actions.rs:23-37` | `crpg.actions/1` exists as a data family but has no create recipe, handle/ref kind, plan support, new kind, explorer group or form | X5 `docs/adr/0039-crpg-range-and-scope.md:355-367`; SP9 C5/I2 `:536-539`; F13a/F13 `:1804,1838` | Declare a game's own action/check/operation signatures and custom trigger ids in the editor or a plan; must hand-write the actions document | New small row extending T103 (create/edit actions, handle it) and T059 plan/help/schema; T060/T061 group/form | New row (after F13a, before F13/F15) | high |
| F1-05 | T103 B-E1/B-E2 `tasks/T103.md:947-965`; code `crates/crpg-edit/src/intent/pages.rs:36,154-250,456-478`; built-ins only `crates/crpg-data/src/ir.rs:277-286`; T059 plan schema `tasks/T059.md:429-431` | `on` accepts only `death`/`quest_state_change` and only `quest.is`/`quest.set`; it never reads `crpg.actions/1` declared ids or custom triggers | X5 `docs/adr/0039-crpg-range-and-scope.md:355-367`; D87 note 7 `:2194-2198`; F13/F14/F15 `:1838,1826-1827`; GC3 step 9 `:397-399` | Author a page that calls a game's own X3/X1 declared action or check, or that uses a declared custom trigger id, without hand-writing JSON | Make T103 `on` read `crpg.actions/1` declarations (actions/checks/operations/custom triggers) and extend T059's plan schema/help and compile checks | New row (crpg-edit after F13a; runtime owner F5/F14/F15) | high |
| F1-06 | T103 B-E3 `tasks/T103.md:966-974`; code `pages.rs:96-101,536`; T059 `on` example `tasks/T059.md:540` | A no-area `on` page is written to `scripts/graphs/<slug>.json`; T168 runs only graphs inside `crpg.triggers/1`, so that page never runs | D87 Q3 `docs/adr/0039-crpg-range-and-scope.md:2200-2202`; F1 row `:1823`; L1 `:261-267`; T168 Reading 15 `tasks/T168.md:292-299`; `crates/crpg-data/src/runnable.rs:292-298` | Author a page without choosing an area and have it fire; it is stored as a standalone graph and only warned about | Follow D87 Q3: resolve the entry area and insert the page into its `triggers.json`; update T103 B-E3, T059 example and tests | New row (per D87 "a later crpg-edit row") | high |
| F1-07 | T103 `KINDS` `tasks/T103.md:853-857`; code `recipes.rs:28-48`; `ObjectKind` `crates/crpg-data/src/loader.rs:102-158`; no F2 document variants `crates/crpg-data/src/document.rs:529-598` | Closed 18-kind recipe and 19-kind index cover only today's data; F2's family shapes have no recipe, ref kind, explorer group or form | F2 `docs/adr/0039-crpg-range-and-scope.md:1824`; SP9 I2/C5 `:536-539`; L5 `:292-299`; GC4 `:408-409` | Create/edit creation steps/packages, progression tables/grants, equipment slots, rest kinds, reactions, conditions, damage routing, permanent effects or target-stat rules through the editor/plan | F2 defines each family; a paired editor row/contract adds recipes, ObjectKind/refs, plan/help, T060 groups and T061 forms for them | F2 + new editor row (T060/T061) | high |
| F1-08 | T103 Reading 4 `tasks/T103.md:149-159`, T103g owns `:104-107`; T059 out of scope `tasks/T059.md:1163,1204`; `NewKind` `crates/crpg-cli/src/main.rs:168-186`; no `templates/` files (`git ls-files templates` empty); no templates row in `docs/IMPLEMENTATION_PLAN.md:326-334` | Starting a new campaign is left to a templates task that is neither in the plan nor implemented; T103g templates are absent; `crpgc new campaign` is out of T059 | ADR-0038 K1 `docs/adr/0038-authoring-ux.md:353-360`, table `:909`; GC3/GC4 `docs/adr/0039-crpg-range-and-scope.md:397-399,408-409`; U-K `docs/adr/0038-authoring-ux.md:648-650` | Start a new campaign from `crpgc`/the editor without copying and editing files by hand | File the K1/templates task, land T103g's `starter-d6`/`starter-srd`, and implement `crpgc new campaign`; add the missing plan row | New row (K1 + T103g) | high |
| F1-09 | T103 B-K10 `tasks/T103.md:919-924`; code `recipes.rs:52-53,1684-1745` (`scope: Campaign`, `replicated: None`, six scalar types) | A created variable is campaign-scope, scalar and non-replicated; it cannot declare area scope, `List`/`Map` values or replication, and has no object handle to edit/remove | A2.2 `docs/adr/0039-crpg-range-and-scope.md:801-814`; A2.7 `:922-927`; A1.10 `:751-753`; F4 `:1828` | Declare area variables, replicated declared facts, or `List`/`Map` custom-state variables; edit or delete a declaration through operations | Extend `create variable` with scope (campaign/area), `replicated`, List/Map types; give variables an addressable handle/operation or a document edit path; update T059 plan schema | F4 + T103 (new small row) | medium |
| F1-10 | Plan rows T060/T061 `docs/IMPLEMENTATION_PLAN.md:326-327`; backlog rows `tasks/BACKLOG.md:219-220`; no task files, no `apps/editor`, no editor code (search `explorer`, `property form` in `crates apps` returns none) | Explorer groups, problems panel and schema-generated forms are un-contracted and unimplemented, and I2's group list predates F2 and X5 | SP9 I2 `docs/adr/0039-crpg-range-and-scope.md:536-539`; F1 row `:1823`; ADR-0038 I2/I4 `docs/adr/0038-authoring-ux.md:180-196`; U-T060/U-T061 `:652-660` | Browse, select or edit the new families and X5/UA components in the editor without writing JSON | Write T060/T061 contracts now with explorer groups and forms derived from `ObjectKind`/schema families, including F2, `crpg.actions/1` and UA1 custom components | T060/T061 (new contracts) | medium |
| F1-11 | T061 row `tasks/BACKLOG.md:219`; plan row `docs/IMPLEMENTATION_PLAN.md:327`; ADR-0038 I4 `docs/adr/0038-authoring-ux.md:190-196`; U-T061 `:657-660` | Generic forms are specified only as four D1 keywords plus pool/tag pickers; no nested table, expression or condition editor exists in the contract | F1 row `docs/adr/0039-crpg-range-and-scope.md:1823`; F2 `:1824`; row 1.2 `:1363`; row 9.2 `:1475`; F8 `:1832` | Edit point-buy budgets/expressions, progression/outcome tables, price modifiers or dialogue conditions through forms | Pin generic list/map/table rows and a schema-bound expression/condition editor in T061's contract; T103's schema walk already supplies the JSON typing | T061 | medium |
| F1-12 | T103 B-E2 `tasks/T103.md:960-963`; code `pages.rs:280-314` (`ValueType::List`/`Map` return `bad_value`); `crates/crpg-data/src/types.rs:224-227` | Page call arguments are limited to scalars and object refs even though the typed-value vocabulary has List and Map | A1.1 `docs/adr/0039-crpg-range-and-scope.md:580-582`; A2.7 `:923-926`; F5 `:1829`; X5 `:355-367` | Author a page action/check whose declared signature has a List or Map parameter (for example F5 party/item grants or structured checks) | Convert List/Map arguments recursively against the declared `ActionParameter` type in T103 B-E2/pages.rs | New row / F5 | medium |
| F1-13 | T060/T061 rows `docs/IMPLEMENTATION_PLAN.md:326-327`; ADR-0038 I6 `docs/adr/0038-authoring-ux.md:199-204`; `crpg-edit` `crates/crpg-edit/src/document.rs:367,439`; T103 tests `tasks/T103.md:1477,1492,1501-1503,1513`; T059 B-H3/B-H4 `tasks/T059.md:749-758` | Problems/forms/receipts use `validate()` only; `not_executed` warnings live in `validate_runnable`, so dialogue/placed props/terminal quests look clean; tests pin `diagnostics: []` | A3.8 `docs/adr/0039-crpg-range-and-scope.md:1255-1268`; D87 note 1 `:2159-2166`; F1 row `:1823`; `crates/crpg-data/src/runnable.rs:123-127,292-298,450` | See in the editor, forms or `crpgc apply` receipt that dialogue, placed items/props, models, `OnRest`, etc. are valid but never executed | T060/T061 render `validate_runnable` (and compile findings); T059d receipt includes them; relax T103/T059 empty-diagnostic assertions to allow documented warnings | T060/T061 + T059d/T103g | medium |
| F1-14 | T062 row `docs/IMPLEMENTATION_PLAN.md:328`; U-T062-1 `docs/adr/0038-authoring-ux.md:661-663`; T103 thirteen ops `tasks/T103.md:431-434`, `PlaceOp` `:480-486`, B-O4 `:806-817` | T062 requires a duplicate gesture emitting one operation; T103 has no duplicate operation and `place` cannot copy a placement's overrides | GC2 `docs/adr/0039-crpg-range-and-scope.md:377-380`; L1 `:261-267`; ADR-0038 C3 `docs/adr/0038-authoring-ux.md:230-257` | Duplicate an existing placement with its overrides in one undoable operation | Add a `duplicate` operation (or a copy-from member on `place`) to T103/T059 plan/help/tests, or amend U-T062-1 | T062 contract + T103/T059 new op | medium |
| F1-15 | Plan rows T062/T063/T068 `docs/IMPLEMENTATION_PLAN.md:328-329,334`; T103 B-K2 area recipe `tasks/T103.md:868-872`; area shape `crates/crpg-data/src/document.rs:111-134` | M6 placement/terrain/Play rows design only for authored package files and never carry a run-time-area guard | GD2 `docs/adr/0039-crpg-range-and-scope.md:441-445`; F1 row `:1823`; F11 `:1836` | Use procedural/run-time areas (tier 2) in placement tools, terrain sculpting or Play; generated areas have no package terrain/placements/triggers | Each contract names the authored-package vs World run-time split: package edits stay authored, generated areas are read from World/definition, never required to exist as files | T062/T063/T068 contracts (+ F11) | medium |
| F1-16 | T068 row `docs/IMPLEMENTATION_PLAN.md:334`; code `crates/crpg-godot/src/core/mod.rs:943` opens `first_encounter`; bounds only `crates/crpg-godot/src/core/authority/v4.rs:23-51` | T068's one-line row names no start entry, no data-drawn area source, no overhead-camera guard and no server-authority boundary | A.9 row `docs/adr/0039-crpg-range-and-scope.md:1576`; A3.4 `:1102-1121`; GD11 `:483-485`; L4 `:285-290`; F11 `:1836` | Play a campaign from `Campaign.entry` with areas drawn from data, no overhead-camera assumption and all rules on the server | T068's contract must require `start`/`attach` at `Campaign.entry` via F0l, client presentation from replicated facts/data, and name no sim/protocol overhead camera | T068 + F11/F0l | medium |
| F1-17 | T168 Reading 18 `tasks/T168.md:314-320`, D-1/D-2 `:639-651`, Out of scope `:1084-1085`; code `crates/crpg-godot/src/core/mod.rs:930-940` builds/binds pages | T168 builds and binds pages in `crpg-godot` only; the dedicated host never binds them | L1 `docs/adr/0039-crpg-range-and-scope.md:270-271` (both hostings); A3.4 `:1102-1121` (`attach` builds a fresh interpreter); F0l/F0j-2/F0m-1 `:1812,1810,1813` | Run event pages on a dedicated server; the same game gives different behavior in single-player and dedicated | F0l/F0m-1 move the build to `crpg-game`/`attach` in `crpg-server`, update T168 D-1/D-2/Reading 18 and host tests | F0l/F0m-1 (existing rows) | medium |
| F1-18 | T168 B-9/Reading 11 `tasks/T168.md:245-248,259-267`, B-12 `:578-580`; code `crates/crpg-server/src/host.rs:1254-1256` reads `history.world().quest_state` | T168 assumes quests live in the area `World` and are read directly from it | A2.1 `docs/adr/0039-crpg-range-and-scope.md:790`; A2.3 `:832`; A2.5 `:879-907` (quest move to campaign scope) | Keep quest state across travel/save/load and across two loaded areas through the campaign API | Change T168 B-9/B-12 and tests to read through the `Campaign` quest API as F0f/F0c-2c/F0c-2d move storage | F0f/F0c-2c/F0c-2d (existing rows) | medium |
| F1-19 | T168 B-2 `tasks/T168.md:508-515`, B-7 `:548-555`; code `crates/crpg-server/src/host/pages.rs:47-63`; `crates/crpg-script/src/interpreter.rs:169-184,190-210` | The host bridge feeds pages only committed `Died` events; no operation, dialogue, variable, item, rest, travel, movement or hook event reaches pages | F4 `docs/adr/0039-crpg-range-and-scope.md:1828`; F5 `:1829`; F8 `:1832`; F14 `:1826`; F1 row `:1823` | Make pages react to dialogue choices, variable changes, item/rest/level-up, travel and kernel-hook triggers | Extend `ScriptEvent` and the host event filter in F5/F14 to feed every committed event/hook; keep one pass per operation | F5/F14 (existing rows) | medium |
| F1-20 | T168 C-1/Reading 16 `tasks/T168.md:583-589,300-307`; code `crates/crpg-script/src/campaign.rs:38-58` iterates only `LoadedCampaign` placements | Subject facts cover every authored package placement only; a run-time-generated area's placements/tags are absent, so Placement/Tag pages cannot match them | GD2 `docs/adr/0039-crpg-range-and-scope.md:441-445`; F11 `:1836`; F1 row `:1823` | Put a page on a placement or tag in a procedurally generated area (only `any` works) | In F11/T168 extension, merge runtime `World` placements and prefab tags into the subject index (or define a runtime subject source) | F11 / new row | medium |
| F1-21 | T103 `KINDS` `tasks/T103.md:853-857`; code `recipes.rs:28-48`; T103 B-E3 `:966-974` (only `on` creates a graph/triggers) | No `create graph` or `create triggers` recipe; graphs can only be event pages via `on`, and triggers only via `on` with an area | F1 row `docs/adr/0039-crpg-range-and-scope.md:1823` (graph, triggers); SP9 C5 `:536-539`; T073/T074 `docs/IMPLEMENTATION_PLAN.md:355-356` | Create a standalone `crpg.graph/1` or `crpg.triggers/1` document through the editor/plan | Add `create graph` and `create triggers` recipes (and T059 plan/help/schema) with structured defaults; distinguish pages from call graphs | New row (T103/T059) | medium |
| F1-22 | T168 B-8 `tasks/T168.md:557-559`, B-7 `:548-555`; GD12 `docs/adr/0039-crpg-range-and-scope.md:487-493` | A page `wait n` adds a timing rule counted in host ticks, but T168 does not name which of campaign clock, encounter timeline or action economy it changes | GD12 `docs/adr/0039-crpg-range-and-scope.md:487-493`; GD10 `:478-481`; F1 row `:1823` | Reason about (or build) a page wait versus the campaign clock in a non-combat or real-time game; risk of conflating the three timelines later | Add one sentence to T168/F3/F5: page waits count the host/encounter tick advance policy, not the campaign clock; campaign-time costs use GD10 clock via F3 | T168/F3/F5 note | low |
| F1-23 | T059 Reading 17 `tasks/T059.md:253-255`; `NewKind` `crates/crpg-cli/src/main.rs:168-186,1795-1870`; F1 row `docs/adr/0039-crpg-range-and-scope.md:1823` | `crpgc new` scaffolds only creature, item, prop, dialogue and quest | F1 row `docs/adr/0039-crpg-range-and-scope.md:1823`; GC2 `:377-380`; SP9 C5 `:536-539` | Scaffold a world, area, ruleset, ability, outcome-table, effect, encounter, faction, variable, dialogue-node, quest-state, graph, triggers, ui, actions or campaign document via `crpgc new` (must use `apply create`) | Add the missing `NewKind` variants (or a generic `crpgc new <kind>` from the create recipes) and document which use `apply` | New row / T059 follow-up | low |

## Missing recipes and `crpgc new` kinds

Families are the `Document` variants in `crates/crpg-data/src/document.rs:529-598`,
with their schemas in `crates/crpg-data/src/schema.rs:94-145`. `not found`
searches: recipes `crates/crpg-edit/src/intent/recipes.rs:28-48` (`KINDS`);
new kinds `crates/crpg-cli/src/main.rs:168-186,1795-1870` (`NewKind`, `run_new`);
explorer/form `crates apps` (`explorer`, `property form` — no code; T060/T061
open, so any explorer group is only ADR-0038 I2's planned group,
`docs/adr/0038-authoring-ux.md:180-188`). No generic form code exists; T061 is
the only planned owner (`tasks/BACKLOG.md:219`).

| Family (`crpg-data` document) | `create` recipe? | `crpgc new` kind? | Explorer group? | Form? |
|---|---|---|---|---|
| campaign (`crpg.campaign/1`) | not found (`KINDS` `recipes.rs:28-48`); K1 `new campaign` separate | not found (`NewKind` `main.rs:168-186`); K1 row missing | none in I2 (`adr-0038:180-188`; no code) | not found (T061 open) |
| world (`crpg.world/1`) | yes — `tasks/T103.md:866`; `recipes.rs:29,534` | not found | planned Worlds ▸ areas (I2) | not found (T061 open) |
| area (`crpg.area/1`) | yes — `tasks/T103.md:868-872`; `recipes.rs:30` | not found | planned Worlds ▸ areas (I2) | not found (T061 open) |
| creature (`crpg.creature/1`) | yes — `tasks/T103.md:873-875`; `recipes.rs:31` | yes — `main.rs:169,1797` | planned Creatures (I2) | not found (T061 open) |
| item (`crpg.item/2`) | yes — `tasks/T103.md:866`; `recipes.rs:32` | yes — `main.rs:170,1808` | planned Items (I2) | not found (T061 open) |
| prop (`crpg.prop/1`) | yes — `tasks/T103.md:867`; `recipes.rs:33` | yes — `main.rs:171,1817` | planned Props (I2) | not found (T061 open) |
| dialogue (`crpg.dialogue/1`) | yes — `tasks/T103.md:876-879`; `recipes.rs:35` | yes — `main.rs:172,1825` | planned Dialogue (I2) | not found (T061 open) |
| quest (`crpg.quest/2`) | yes — `tasks/T103.md:889-895`; `recipes.rs:39` | yes — `main.rs:173,1841` | planned Quests (I2) | not found (T061 open) |
| faction (`crpg.faction/1`) | yes — `tasks/T103.md:867`; `recipes.rs:34` | not found | planned Factions (I2) | not found (T061 open) |
| graph (`crpg.graph/1`) | not found; `on` alone writes one (`tasks/T103.md:970-974`) | not found | planned Events (I2; `on` pages only) | not found (T061 open) |
| ruleset (`crpg.ruleset/2`) | yes, `from` required only — `tasks/T103.md:910-918`; `recipes.rs:45` | not found | planned Rules ▸ rules (I2) | not found (T061 open) |
| ability (`crpg.ability/2`) | yes — `tasks/T103.md:902-905`; `recipes.rs:42` | not found | planned Rules ▸ abilities (I2) | not found (T061 open) |
| outcome-table (`crpg.outcome-table/1`) | yes — `tasks/T103.md:905-907`; `recipes.rs:43` | not found | planned Rules ▸ roll tables (I2) | not found (T061 open) |
| encounter (`crpg.encounter/1`) | yes — `tasks/T103.md:899-901`; `recipes.rs:41` | not found | planned Fights (I2) | not found (T061 open) |
| effect (`crpg.effect/1`) | yes — `tasks/T103.md:907-909`; `recipes.rs:44` | not found | planned Rules ▸ effects (I2) | not found (T061 open) |
| placements (`crpg.placements/2`) | not found as a document; `place` appends a placement (`tasks/T103.md:927-932`) | not found | area tab / Worlds ▸ areas (I3) | not found (T061 open) |
| triggers (`crpg.triggers/1`) | not found; `on` with `area` creates/appends one (`tasks/T103.md:970-974`) | not found | planned Events (I2) | not found (T061 open) |
| locale (`crpg.locale/1`) | not found; `text` creates one (`tasks/T103.md:783-791`) | not found | planned Text (I2) | not found (T061 open) |
| variables (`crpg.variables/1`) | yes — `tasks/T103.md:919-924`; `recipes.rs:46` | not found | planned Variables (I2) | not found (T061 open) |
| campaign-lock (`crpg.campaign-lock/1`) | not found (locks written by `crpgc lock`/`RecordAsset`; `tasks/T103.md:649-656`) | not found | none in I2 | not found (T061 open) |
| assets-lock (`crpg.assets-lock/1`) | not found (entries only via `RecordAsset`, `tasks/T103.md:649-656`) | not found | planned Assets (I2) | not found (T061 open) |
| ui (`crpg.ui/1`) | not found (`KINDS` `recipes.rs:28-48`); F22 plans one (`adr-0039:1834`) | not found | none in I2 | not found (T061 open; UA4) |
| actions (`crpg.actions/1`) | not found (`KINDS` `recipes.rs:28-48`; `actions.rs:23-37`) | not found | none in I2 | not found (T061 open; X5) |

## No conflict found

- **A0(a)/(b):** T103 and T059 are offline authoring over `CampaignDocument`; T168 adds no `CombatAction`, protocol intent tag, host `Intent` variant or area-`World` field, and its host fields (`pages`, `page_runs`) are session scope (A2.1).
- **A1.1/A1.2:** T103's thirteen `OP_NAMES` (`tasks/T103.md:431-434`) are authoring ops, not game operations; T168 pages use the existing `PageVocabulary`; F0b/F13 own the runtime registry.
- **A1.3/A1.4:** T103's `compile` is pure and stages on a private copy (`tasks/T103.md:663-685`; `crates/crpg-edit/src/intent/mod.rs:579,637`); T103/T059 add no game-rule handler; F0i/F0f own extending page guards.
- **A1.6/A1.10:** T168's pass lives inside the operation's record and journals no new event type (`tasks/T168.md:524-539`); `Host::quest_state` is host-only, not wire; clients see nothing new (`:259-267`); v5 facts/preview are F0g/F0h/F4.
- **A2.1/A2.2:** T168's `BoundPages`/`PageRun` are unsaved host state and fit Session scope (`docs/adr/0039-crpg-range-and-scope.md:793`; `crates/crpg-server/src/host/pages.rs:19-39`); T103 does not refuse existing `World`/`Graph` declarations (its missing area scope is F1-09).
- **A2.6/A2.7:** neither T103, T059 nor T168 adds a custom store; T168 uses existing World script state/quest storage; there is no untyped map.
- **A3.1/A3.2:** T103/T059 read and write campaign documents; `crpg-game::compile` (`crates/crpg-game/src/compile.rs:85-180`) owns the definition/digest; no editor dependency on `crpg-game` is introduced.
- **A3.5/A3.6:** `Campaign.players` and `Faction.relations` are plain schema fields T103 `set` can address (`crates/crpg-data/src/document.rs:43-57,382-412`); no M6 contract adds a seat or hostility rule.
- **A3.8:** T168's fail-closed interpreter check (`crates/crpg-godot/src/core/mod.rs:930-940`) complements F0q's `EXECUTABLE_SET` (`crates/crpg-data/src/ir.rs:303-309`) and does not contradict `validate_runnable`; warnings visibility is F1-13.
- **GD1, GD3, GD5, GD7, GD8, GD9, GD10:** no approved M6 contract adds a creation step kind, progression, reaction trigger, damage route, save policy, item instance or campaign clock rule; these remain T171/F2/F10/GD10 work.
- **GD12 (other than F1-22):** T103 and T059 add no cost or timing rule; T168's only timing addition is the page `wait` noted in F1-22.
- **L4:** T103 and T059 are authoring tools, not game-rule execution; T168's page pass runs on the authoritative host; no M6 contract lets a client validate or mutate authoritative state (T068's missing statement is F1-16).
- **X1/X3/X4:** no M6 contract restricts Lua, trusted host bindings or installed client presentation packages; the X5 declared-surface gaps are F1-04/F1-05.
- **UA1–UA3, UA5:** no M6 contract changes `crpg.ui/1`'s closed kinds, fallback or `crpg.ui` wire rule; UA4's editor placement/forms gap is F1-03/F1-10.
- **T103/T058 invariants:** `crpg-edit` stays I/O-free, clock-free, entropy-free and float-free; `HostIds` stays in `crpg-cli`; one operation list is one undo step (`tasks/T103.md:1055-1064`; `tasks/T059.md:734-736`).
- **T168 absence compatibility:** host save version, checkpoint version, history version and authority hash do not move when unbound (`tasks/T168.md:561-576`); no stored golden changes (the World-quest move is the separate planned F0c-2d change, F1-18).
- **A0(b) in T062/T063/T068 plan rows:** none proposes a new sim/protocol fact; their missing guards are F1-15/F1-16, not a contradiction.

## Open questions

1. **Should `crpg.actions/1` be authorable through `crpgc` and the editor now, or stay intentionally hand-written JSON until F13/F15?** Options: (a) add a small `crpg-edit`/`crpg-data` row after F13a so plans/editor can create and address actions documents, with T061 forms from their declarations; (b) leave it hand-written JSON until the X3 host API lands. **Pick: (a)**, because GC4 forbids hand-writing JSON for layer 1 and X5 already says the editor builds forms from the declaration.
2. **Should T110/T103's ruleset copy and blank-ruleset recipe be designed against F2's full family list now, or extended family by family later?** Options: (a) write the enumerated copy list and blank `create ruleset` into T110/T103's contracts now, marking each family as pending until F2 defines it; (b) keep K3 as written and amend it per family later. **Pick: (a)**, because copying rules and applying per-campaign overrides are the tier-1 "any ruleset" path and a late change to the copy/remap contract risks a schema/API break.
3. **Should `not_executed` warnings appear in `crpgc apply` receipts and plans' `diagnostics`, or only in `crpgc validate` and the editor?** Options: (a) include `validate_runnable` warnings in apply receipts and relax the pinned `diagnostics: []` assertions (T103g, T059 B-H3/B-H4) to allow documented warnings; (b) keep apply receipts to `validate()` only and rely on `crpgc validate`/editor for warnings. **Pick: (a)**, because a creator applying a story plan should see that dialogue or a placed prop does not run yet.
4. **How much of run-time generated areas should the M6 editor contracts cover before F11?** Options: (a) carry GD2's authored-vs-runtime split in T062/T063/T068 now: authored areas are editable, generated areas are read-only views from World/definition until F11 adds editing; (b) leave generated areas entirely to F11 and let M6 assume package areas only. **Pick: (a)**, because GD2 says no contract may assume every World area exists in the package and the guard is cheapest to state before the contracts are written.
5. **Should `crpgc new` scaffold every document family, or only the common ones while `crpgc apply create` covers the rest?** Options: (a) all families that have a create recipe (plus `new campaign` from K1); (b) only creature/item/prop/dialogue/quest, with a documented pointer to `apply`. **Pick: (a)**, because `crpgc new` is discoverable tooling for agents and the F1 row explicitly asks which new kinds are missing.

## Check of the findings (session 149)
Go MiMo and Go DeepSeek Flash checked the eight "high" findings (F1-01 to
F1-08) and the open questions. The lower findings are unchecked.

- **All eight stated facts are true. None stays high.** Every gap is closed by
  adding a recipe, a kind or a row, so no approved M6 contract or schema has
  to change now. All eight are now medium.
- **Already planned:** F1-02 (SP9 puts it in T110's contract), F1-03 (row F22),
  F1-06 (D87 Q3), F1-08 (ADR-0038 K1 and K2, T103g).
- **New rows:** T214 (F1-04, F1-05), T215 (F1-06), T216 (F1-01). F1-07 goes
  with each F2 family: its contract names the recipe, reference kind, explorer
  group and form it needs.
- **Questions 1 to 4 are answered by accepted text, each with the audit's pick
  (a):** Q1 by GC2, L3 and X5; Q2 by SP9; Q3 by T186's manager edits
  (`tasks/T186.md:514-517`); Q4 by GD2 and SP4.
- **Question 5** (which kinds `crpgc new` offers): the user chose (a), every
  family with a create recipe (D100, 2026-12-26). Row T217.

## Agent log
- 2026-12-25 (UTC) · opencode-go/deepseek-v4.1-flash + T172 · Audit M6 contracts against ADR-0039 and record findings for the next M6 contracts.
- 2026-12-25 (UTC) · claude-code/opus-5.6 (manager) + T172 check · Recorded the outcome of checking the high findings and open questions, because the audit was one model's unchecked work and new M6 contracts wait on it.
- 2026-12-26 (UTC) · claude-code/opus-5.6 (manager) + D100 · Recorded the answer to question 5.
