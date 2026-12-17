# T172 — M6 contract audit against ADR-0039

Audited at base `fbd6ddf`: `tasks/T103.md`, `tasks/T059.md`, `tasks/T168.md`, the
T061 and T110 rows in `tasks/BACKLOG.md:219–220`, and the M6 plan rows in
`docs/IMPLEMENTATION_PLAN.md:324–334,362`, questions F1 in
`docs/adr/0039-crpg-range-and-scope.md:1818`. T061 and T110 have no contract
file; only their rows are audited. Code was read only to confirm `crpgc new`
and schema/stem claims (`crates/crpg-cli/src/main.rs:168–188,566–594,1793`).
Date: 2026-12-17.

## Answers

### 1. Are recipes, explorer groups and forms ready for the new families?

**Partial for recipes; no for explorer groups and forms.**

- Recipes already cover the M6 kinds `world`, `area`, `creature`, `item`,
  `prop`, `faction`, `encounter`, `ability`, `outcome-table`, `effect`,
  `dialogue*`, `quest*`, `ruleset` (with `from` only) and `variable`
  (`tasks/T103.md:853–924`), but the closed kind list and the `unknown_kind`
  hint contain no T171/F2 family recipe: creation steps/budgets/packages/
  pre-mades, progression tables and grants, equipment slots and item tags,
  rest kinds, reaction triggers, damage routing, permanent effects, target
  stats in a roll, or conditions (`docs/adr/0039-crpg-range-and-scope.md:1819`;
  `tasks/T103.md:854–856,902–909,1074`). SP9 says C5 gains recipes for them
  (`docs/adr/0039-crpg-range-and-scope.md:536–539`).
- Explorer groups: no contract exists for T060 beyond the plan row "read-only
  campaign explorer, problems panel" (`docs/IMPLEMENTATION_PLAN.md:326`); that
  row and ADR-0038 I2's group list do not add the new families (SP9 I2,
  `docs/adr/0039-crpg-range-and-scope.md:537`; `docs/adr/0038-authoring-ux.md:180–186`).
- Forms: T061 is an open row only ("schema-generated property forms",
  `docs/IMPLEMENTATION_PLAN.md:327`; `tasks/BACKLOG.md:219`), and T103
  explicitly exposes no form API (`tasks/T103.md:1671–1673,1715`). There is
  no X5/UA4 parameter-schema form requirement (see finding 11).

### 2. Do the generic forms handle expressions and tables?

**No — the forms contract does not say so; the row is limited to D1 keywords
and two pickers.** T061's plan and BACKLOG rows name only the four T167a/D1
keywords, the `["pool"]` picker and the `on` tag picker
(`docs/IMPLEMENTATION_PLAN.md:327`; `tasks/BACKLOG.md:219`). F2 introduces
expressions (creation budgets, item stats in expressions) and progression
tables (`docs/adr/0039-crpg-range-and-scope.md:1819`, and range row 1.2 at
`:1359`); no contract requires an expression editor/validator or a
table/grid row form, and T061 has no contract file. T103's schema walk is
generic over JSON types (`tasks/T103.md:729–739`, B-S1), so the data side can
type such shapes, but no form API or expression/table UI requirement exists.
F1 must require T061's contract to pin them (ADR-0039 says "F1 checks that
T061's forms take the new shapes", `docs/adr/0039-crpg-range-and-scope.md:1764`).

### 3. Does T110's template copy cover the families?

**No.** T110's row only names K3's origin field and copying rules from
outside the campaign (`tasks/BACKLOG.md:220`; its plan row says "create a
ruleset from a template as well as override one per campaign",
`docs/IMPLEMENTATION_PLAN.md:362`). K3 names the ruleset, abilities, roll
tables and effects only (`docs/adr/0038-authoring-ux.md:365–371`), and T103
B-K9 copies only the ruleset document, abilities, outcome tables and effects,
keeping unindexed ids such as pool templates, modifiers and rests scoped to
their document (`tasks/T103.md:910–918`). SP9 says K3's template copy covers
the new families (`docs/adr/0039-crpg-range-and-scope.md:539`), but no
contract names the F2 family documents/sections, their fresh ids or the
remapping of their internal references into a copied ruleset.

### 4. Does T168 feed the new events?

**No.** T168's host event bridge turns only `HistoryEvent::Died` into a
`ScriptEvent` and drops every other payload (`tasks/T168.md:508–514`, B-2).
The new page triggers F14 (OnMove, OnApplyEffect, OnRemoveEffect,
OnActionDeclared, AfterRoll; `docs/adr/0039-crpg-range-and-scope.md:1821`),
the operation journal event A1.6 (`HistoryEvent::Operation`,
`docs/adr/0039-crpg-range-and-scope.md:686–694`) and other new events have
no path into a page pass. T168 also builds pages only from
`Document::Triggers` and excludes `Document::Graph` (`tasks/T168.md:292–299,
592–598`), and its campaign builder passes `PageVocabulary::builtin`
(`tasks/T168.md:308–313,639–651`); there is no feed or vocabulary for X5
declared triggers/operations (see findings 3, 4, 16).

### 5. Do T062, T063 and T068 draw areas from data?

**No contract exists to say so, and their plan rows do not state it.**
T062 is placement tools, T063 terrain heightfield data/sculpt, and T068 Play
from the editor (`docs/IMPLEMENTATION_PLAN.md:328–329,334`); none mentions
areas or terrain drawn from `World`/data, run-time generated areas, or
`area.travel`. GD2 binds T172 over T062, T063 and T068 and forbids assuming
every area the World holds exists in the package
(`docs/adr/0039-crpg-range-and-scope.md:441–445`). T103's `create area`
recipe hardcodes `bounds` `[0,0,0]..[16,4,16]` and requires a parent world
document (`tasks/T103.md:868–872`), which is the package-only area model.
New contracts for these rows must state the data-drawn area rule.

### 6. Which `create` recipes and `crpgc new` kinds are missing?

Confirmed against T103 B-K (`tasks/T103.md:853–924`) and the code
(`crates/crpg-cli/src/main.rs:168–188,1793`): the detailed list is under
**Missing pieces** below. In summary, `create` lacks all F2 family recipes,
a ruleset without `from`, `ui`, `graph`, `campaign`, `triggers` and the
`crpg.actions/1` package document; `crpgc new` supports only `creature`,
`item`, `prop`, `dialogue` and `quest` and lacks every other root document
kind named in F1 plus `outcome-table` and `variable`.

### 7. Do M6 forms show the `not_executed` warnings (dialogue above all; R3 F6)?

**No/partial.** No T061 contract exists and neither its plan row nor its
BACKLOG row mentions warnings (`docs/IMPLEMENTATION_PLAN.md:327`;
`tasks/BACKLOG.md:219`); T103 exposes no form API. The CLI path partially
surfaces warnings because T059's receipt includes `doc.validate()`
diagnostics and their hints (`tasks/T059.md:704–715,724–730`), but T103's
tests assert `diagnostics: []` for recipes and the story plan
(`tasks/T103.md:1574–1593`), and T059's examples/tests assert `diagnostics:
[]` and a silent `validate` (`tasks/T059.md:749–758`). A3.8/F0q adds the
`not_executed` warning class, including dialogue until F8, placed items and
props, `Item.stats`, `Effect.grants`, `World`/`Graph` declarations and asset
keys (`docs/adr/0039-crpg-range-and-scope.md:1249–1265,1798`; test AT12a at
`:1946`). Those pinned empty-diagnostic expectations conflict with F0q and
must be revised; the editor's forms must show the warnings (finding 13).

## Findings

| # | Contract / row | Item (file:line or §) | Narrow assumption | ADR-0039 item it conflicts with | Severity (high = blocks a tier-1 family; medium = needs a contract change before that contract's next part; low = wording) | Proposed fix (one or two sentences) |
|---|---|---|---|---|---|---|
| 1 | T103 | B-K/`create` kinds and B-ID, `tasks/T103.md:853–924,696–704,1074` | `create` has a closed list of old-world kinds and no recipe for any T171/F2 family (creation steps/budgets/packages/pre-mades, progression tables/grants, equipment slots/tags, rest kinds, reactions, damage routing, permanent effects, target stats, conditions) | SP9 C5 (`docs/adr/0039-crpg-range-and-scope.md:536–539`), F2 (`:1819`), GC2–GC3 (`:360–380`) | high | Add each F2 family's recipe to C5's table and B-ID/kind hints as F2 lands; derive the accepted kind/recipe set from data-owned schema/inventory rather than a hardcoded list. |
| 2 | T103 | B-K10 `variable`, `tasks/T103.md:919–924` | Variables are always campaign-scope and only `bool/integer/unsigned/fixed/text/object_ref`; no area scope and no `List`/`Map` values | A2.1–A2.2 (`docs/adr/0039-crpg-range-and-scope.md:783–822`), A2.7 (`:920–934`) | high | Accept `scope: campaign|area` (and handle `World`/`Graph` declarations with the F0q warning), add `list`/`map` value types within the existing bounds, and update `plan.schema.json`'s type enum (`crates/crpg-cli/schemas/plan.schema.json:142–149`). |
| 3 | T103 / T168 | T103 B-E3 `tasks/T103.md:966–974`; T168 Reading 15 and C-2 `tasks/T168.md:292–299,592–598` | A campaign-wide `on` page (no `area`) is written as `Document::Graph` under `scripts/graphs/`, but T168 runs pages only from `crpg.triggers/1` documents and ignores `Document::Graph`; the T103 story-plan page is therefore never run | A3.8 warning for standalone Graph (`docs/adr/0039-crpg-range-and-scope.md:1249–1255`), ADR-0038 E1/E5 (`docs/adr/0038-authoring-ux.md:380–411`), F1 (`:1818`) | high | Make `on` without `area` produce a page document T168 reads (or make T168 read the same Graph document), update B-G2/story plan, T059 B-H4 and the A3.8 `not_executed` row together. |
| 4 | T168 | B-2 `tasks/T168.md:508–514`; B-3–B-7 `:516–559` | Only `HistoryEvent::Died` reaches pages; every other journal event is ignored, so F14 kernel-hook triggers, A1.6 operation events and later area/event families cannot fire a page | F14 (`docs/adr/0039-crpg-range-and-scope.md:1821`), A1.6 (`:677–696`), GD3 (`:446–450`) | high | Define the event bridge from kernel hooks/operations (and future area/travel events) into `ScriptEvent` and the page pass, with trigger kinds in the executable set; amend T168 or name the carrier contract (F14 touches no `crpg-server` row). |
| 5 | T168 | B-1a/B-2a `tasks/T168.md:472–500`; B-12 `:578–580`; Reading 9–10 `:245–258` | Quests are assumed to be area `World` state (`World.quests`, `script_only_change`, `host.quest_state`); the script-only guard allows only quest/continuation/holder changes in the area world | A2.3 campaign scope (`docs/adr/0039-crpg-range-and-scope.md:823–848`), A2.5 quest move (`:870–914`), A1.7 staged page state (`:697–719`) | high | Route page quest changes through the `Campaign` staged-state API and campaign save section (F0f/F0c-2), and define the page guard over campaign state; update B-1a/B-2a/B-12 and Readings 9–10. |
| 6 | T103 | B-E1–B-E2, `tasks/T103.md:947–965,286–296` | Page triggers are only `death`/`quest_state_change`, calls only `page_checks()`/`page_actions()` built-ins, and `list`/`map` arguments are refused; no `crpg.actions/1` declared signatures or custom trigger ids | X5 (`docs/adr/0039-crpg-range-and-scope.md:355–380`), A3.8 (`:1227–1282`), F13a (`:1800`), F14 (`:1821`), A2.7 (`:920–934`) | medium | Read the executable set and declared action/check/operation signatures and custom trigger ids from the data-owned declaration (F0q/F13a), accept list/map argument values within bounds, and build `on`'s calls/triggers from those signatures. |
| 7 | T103 / T110 | T103 B-K9 `tasks/T103.md:910–918,254–266`; T110 row `tasks/BACKLOG.md:220`; plan row `docs/IMPLEMENTATION_PLAN.md:362` | Ruleset copy requires an in-campaign `from` and copies only the ruleset, abilities, outcome tables and effects; T110's row names only origin and copying from outside, not the F2 families | SP9 K3 (`docs/adr/0039-crpg-range-and-scope.md:539`), ADR-0038 K3 (`docs/adr/0038-authoring-ux.md:365–371`), F2 (`:1819`) | medium | Have T110's contract and T103 B-K9 enumerate every F2 family's ruleset-owned data, copy it with fresh ids, remap all internal references and record origin; add a ruleset recipe without `from` for blank/new rulesets. |
| 8 | T103 | B-K8 `ability`, `tasks/T103.md:902–905` | `create ability` copies the ruleset's first existing ability document and returns `bad_value` when the ruleset has none | SP9 C5 (`docs/adr/0039-crpg-range-and-scope.md:538`), F2/F6 new rulesets (`:1819,1825`), GC2–GC3 (`:360–380`) | medium | Give the ability recipe a fresh minimum ability document when the ruleset has none (and include it in B-ID), so a minimal/new ruleset can gain its first ability. |
| 9 | T103 / T059 | T103 C5 `tasks/T103.md:853–856,708–712`; T059 B-S1/B-S2 `tasks/T059.md:607–618,517`; code `crates/crpg-cli/src/main.rs:168–188,566–594,1793` | No `create` recipe for `ui`, `graph`, `campaign`, `triggers`, `crpg.actions/1` or ruleset without `from`; `crpgc new` supports only the five kinds `creature/item/prop/dialogue/quest`; `ui` is not addressed by C4's kind/slug set | F22 (`docs/adr/0039-crpg-range-and-scope.md:1829`), X5 (`:355–380`), SP9 C5 (`:538`), GC2–GC3 (`:360–380`), R3 F5 (`:112`) | medium | Add the missing recipes and `crpgc new` kinds, give `ui` its addressing rule (`ui:<ruleset>`), and add the `crpg.actions/1` package document/stem to the plan schema, help and schema lists. |
| 10 | T103 / M6 rows | T103 B-K2 `tasks/T103.md:868–872`; plan rows T062/T063/T068 `docs/IMPLEMENTATION_PLAN.md:328–329,334` | `create area` hardcodes a 16×4×16 metre bounds and a package world parent; T062/T063/T068 rows never require areas/terrain to come from data or allow run-time generated areas | GD2 (`docs/adr/0039-crpg-range-and-scope.md:441–445`), A3.1 area bounds from the definition (`:960–963`), F11 (`:1831`) | medium | Make the area recipe take authored bounds/terrain data (or a minimum default) and require the T062/T063/T068 contracts to read area/terrain from the definition/World, not only package documents. |
| 11 | T060 / T061 / T110 rows | plan rows `docs/IMPLEMENTATION_PLAN.md:326–327,362`; BACKLOG rows `tasks/BACKLOG.md:219–220` | No contract exists for T060/T061/T110 rows, which cover only the old explorer groups and engine schema keywords; no groups/forms for F2 families, X5 declared components or UA4 parameter schemas | SP9 I2/C5 (`docs/adr/0039-crpg-range-and-scope.md:536–539`), X5 (`:355–380`), UA4 (`:426–430`), ADR-0038 I2/I4 (`docs/adr/0038-authoring-ux.md:180–194`) | medium | Write the T060/T061/T110 contracts with explorer groups and schema-driven forms for every F2 family and for X5 components' declared parameter schemas (including UA1 `custom`); T103's no-form-API boundary stays. |
| 12 | T061 / T103 / T059 | T061 rows `docs/IMPLEMENTATION_PLAN.md:327`, `tasks/BACKLOG.md:219`; T103 B-S1 `tasks/T103.md:729–739`; T059 B-H3 `tasks/T059.md:749–754` | Generic forms are specified only as D1-field widgets plus pool/tag pickers; nothing handles expression grammar/validation or table/grid row editing | F2 expressions and tables (`docs/adr/0039-crpg-range-and-scope.md:1819`, range row 1.2 `:1359`) | medium | Pin in T061's contract a generic form for list/map/table structures and an expression/table editor bound to the new data shapes; T103 generically types those JSON shapes (B-S1), so provide the form side. |
| 13 | T061 / T103 / T059 | T061 rows `docs/IMPLEMENTATION_PLAN.md:327`, `tasks/BACKLOG.md:219`; T103 tests `tasks/T103.md:1574–1604`; T059 B-H3/B-H4 `tasks/T059.md:749–758` | M6 forms are not required to show `not_executed` warnings; T103/T059 tests and examples pin `diagnostics: []` for recipes, the story plan and help examples that will carry F0q warnings (dialogue until F8, placed props/items, etc.) | A3.8/F0q warning class (`docs/adr/0039-crpg-range-and-scope.md:1249–1265,1798`), R3 F6 (`:1818`), AT12a (`:1946`) | medium | Require T061 forms/problems to show `not_executed` warnings (dialogue above all); relax T103/T059 empty-diagnostic assertions to allow the documented warnings (or exclude warnings from "no new diagnostic") and update U-T103-2/B-H3/B-H4. |
| 14 | T059 | B-2 `tasks/T059.md:630–640`; B-8 `:704–715`; B-3 `:648–656` | `crpgc apply` loads with the CLI walker/`load_campaign` and returns only `doc.validate()` diagnostics; it never runs A3.8's `compile` or the shared walker/limits, so a successful apply can leave a campaign `crpgc validate` refuses | A3.1 content limits (`docs/adr/0039-crpg-range-and-scope.md:970–990`), A3.3 walker (`:1057–1099`), A3.8 (`:1227–1282`), F0n (`:1810`) | medium | Route `apply` through the F0n/F0j shared walker/limits and run `crpg_game::compile` (with built-in + declared signatures) before commit, surfacing its diagnostics in the receipt. |
| 15 | T103 | B-H2 `tasks/T103.md:981–987` | `diagnostic_hint` is pinned as an exhaustive match over 45 codes; F0q adds the five positioned errors and the `not_executed` warning class, so the list and hints are incomplete | A3.8 (`docs/adr/0039-crpg-range-and-scope.md:1227–1282`), F0q (`:1798`) | medium | Extend B-H2/Manager edits to cover F0q's codes and warning (with operation-named hints where applicable), updating the 45-code count before T103c merges on F0q. |
| 16 | T168 | C-2 `tasks/T168.md:592–598`; Reading 15 `:292–299`; Reading 17/D-1 `:308–313,639–645` | `campaign_interpreter` builds only from `Document::Triggers`/`Document::Quest` and built-in vocabulary; no `crpg.actions/1` custom triggers/signatures and no declared package namespace | X5 (`docs/adr/0039-crpg-range-and-scope.md:355–380`), F13a (`:1800`), F14 (`:1821`) | medium | Let the compiled page set and interpreter take the X5 declared trigger ids and action/check/operation signatures from `crpg.actions/1` (and host X3 extras), so custom triggers and operations validate and run without a host edit. |
| 17 | T168 | C-1/C-2 `tasks/T168.md:582–598,300–307` | Placement facts and the subject index read only `campaign.documents`, assuming every page subject/tag comes from an authored package placement | GD2 (`docs/adr/0039-crpg-range-and-scope.md:441–445`), A2.4 (`:849–869`), F11 (`:1831`) | medium | Index run-time/World placement facts (or resolve subjects from the authoritative World) so pages can name placements in generated/travelled areas; state how campaign-wide subject ids map to EntityId. |
| 18 | T168 | T168d Reading 18/D-2 `tasks/T168.md:314–320,646–651` | Pages are built and bound only in `open_guarded`/`open_v4_guarded`; contract asserts there is no save/load path and no rebind site | A3.4 `attach` required after restore (`docs/adr/0039-crpg-range-and-scope.md:1100–1144`), F0m-2 (`:1808`), F0l (`:1807`) | medium | Move/point the build and bind to the definition's `start`/`attach` in F0l/F0m-2 (with digest check) and update T168d's readings so restore attaches pages before the first operation. |
| 19 | T168 / T103 | T168 B-8 `tasks/T168.md:557–559`; T103 B-K8 effect `tasks/T103.md:907–909` | T168's `wait n` timing is expressed only in host tick numbers and does not name which timing domain it belongs to; T103's effect recipe hardcodes `duration_rounds: 1` (encounter timeline) and has no permanent/clock form | GD12 (`docs/adr/0039-crpg-range-and-scope.md:487–498`), GD10 (`:477–482`), F2 permanent effects/rests (`:1819`) | low | State explicitly in T168 B-8 that page waits are host-pass scheduling (or which of the three domains they read), and make the effect recipe's duration/timing data explicit for round, permanent and clock-based effects. |
| 20 | T059 | help/plan schema `tasks/T059.md:517,212–219`; `crates/crpg-cli/schemas/plan.schema.json:142–149` | Pinned help text lists only the old create kinds and the hand-written plan schema's `type` enum only the old six variable types | SP9 C5 (`docs/adr/0039-crpg-range-and-scope.md:538`), A2.7 List/Map (`:920–934`) | low | When recipes and variable types grow, update the pinned help text and hand-written `plan.schema.json` in the same change (they are byte-pinned by T059 tests). |

## Missing pieces

Confirmed against T103 B-K (`tasks/T103.md:853–924`) and the code
(`crates/crpg-cli/src/main.rs:168–188,566–594,1793`):

- **`create` recipes missing** (T103): `ruleset` without `from` (B-K9 requires
  `from`, `tasks/T103.md:910`), `ui`, `graph`, `campaign`, `triggers`, the
  `crpg.actions/1` package document (X5/F13a), all F2 family kinds
  (creation step/budget/package/pre-made, progression table/XP/grants/choices/
  prerequisites, equipment slot/item tag/while-equipped effect, rest kind,
  reaction trigger, damage routing, permanent effect, target stat in a roll,
  condition; `docs/adr/0039-crpg-range-and-scope.md:1819`).
- **`create` recipes present** (so not missing): `world`, `area`, `creature`,
  `item`, `prop`, `faction`, `dialogue`, `dialogue-line`, `dialogue-choice`,
  `dialogue-end`, `quest`, `quest-state`, `encounter`, `ability`,
  `outcome-table`, `effect`, `ruleset` (with `from`), `variable`
  (`tasks/T103.md:852–924`); `ability` still has the empty-ruleset gap
  (finding 8).
- **`crpgc new` missing** (code supports only `creature`, `item`, `prop`,
  `dialogue`, `quest`: `crates/crpg-cli/src/main.rs:168–188,1793`):
  `ruleset` (including without `from`), `ability`, `effect`, `encounter`,
  `faction`, `world`, `area`, `ui`, `graph`, `campaign`, `triggers`, and also
  `outcome-table` and `variable` (F1 names the former list; the last two have
  schemas/create recipes but no `new` kind).
- **Schemas/stems already present** for `campaign`, `world`, `area`,
  `creature`, `item`, `dialogue`, `quest`, `faction`, `graph`, `triggers`,
  `variables`, `ability`, `effect`, `encounter`, `outcome-table`, `prop`,
  `ruleset`, `ui`, `placements`, `placement`, `action-signature`, `locale`,
  `campaign-lock`, `assets-lock`, `plan` (`crates/crpg-cli/src/main.rs:566–594`);
  no `crpg.actions/1` stem yet.

## Not findings

- T103's existing recipes for `world`, `area`, `creature`, `item`, `prop`,
  `faction`, `encounter`, `ability`, `outcome-table`, `effect`, `dialogue*`,
  `quest*`, `ruleset` (with `from`) and `variable` are implemented as
  recipes, not missing (`tasks/T103.md:853–924`).
- T103's authoring operations only create/edit documents and packages; none
  adds a `CombatAction` variant, protocol intent tag, host `Intent` variant or
  area `World` field (A0(b), `docs/adr/0039-crpg-range-and-scope.md:561–572`).
- T103's `create variable` campaign scope matches campaign variables
  (A2.1/A2.2); only its exclusivity/list-map omission is a finding.
- T103's page triggers `death` and `quest_state_change` match today's
  executable set (`docs/adr/0039-crpg-range-and-scope.md:1227–1282`); the
  finding is the closed vocabulary for future X5/F14 triggers.
- T168 runs pages in the authoritative host through `HistoryWorld::run_script`
  and host operation tails, not on the client (L4, `docs/adr/0039-crpg-range-and-scope.md:285–290`; `tasks/T168.md:516–559`).
- T168's `campaign_interpreter` already takes a `PageVocabulary` and `Limits`
  parameter, so an X3-extras seam exists (`tasks/T168.md:308–313,591–598`);
  D-1 simply passes `PageVocabulary::builtin()` today.
- T168's exclusion of standalone `Document::Graph` from runnable pages is
  consistent with A3.8's `not_executed` warning for standalone `crpg.graph/1`
  (`tasks/T168.md:292–299`; `docs/adr/0039-crpg-range-and-scope.md:1249–1255`);
  finding 3 is T103 writing campaign-wide pages as `Document::Graph`.
- T059's receipt carries `validate()` diagnostics plus `diagnostic_hint`
  (`tasks/T059.md:704–715,724–730`), so warnings it receives are surfaced on
  the CLI path; only pinned empty-diagnostic expectations and the missing
  compile step are findings.
- T103's transforms/placement use 3-D `position`/`rotation`/`scale` and no
  camera assumption (GD11, `docs/adr/0039-crpg-range-and-scope.md:483–486`;
  `tasks/T103.md:927–934`); the M6 rows T062/T063/T068 name no overhead view.
- T110's per-campaign override K4 is a separate mechanism from K3's template
  copy (`docs/adr/0038-authoring-ux.md:373–377`) and is not narrowed by
  ADR-0039; only its copy scope/origin row is incomplete.
- T103's `import` asset classes (`model/texture/portrait/audio/font`) and
  `RecordAsset` are unaffected by ADR-0039 (`tasks/T103.md:845–851`).
- T103/T059's `crpgc schema` stems for `ability`, `effect`, `encounter`,
  `outcome-table`, `prop`, `ruleset`, `ui`, `plan` already exist and are tied
  to schema generation (`tasks/T059.md:607–613`; code
  `crates/crpg-cli/src/main.rs:566–594`); the gap is `crpgc new`/`create`.
- T061 and T110 have no contract file, so no contract text beyond their
  BACKLOG/plan rows was available to check; their rows are cited above.

## Agent log

- 2026-12-17 (UTC) · opencode-go/deepseek-v4.1-flash + T172 · Audited the M6 contracts and plan rows against ADR-0039 F1 and recorded the narrow-scope findings and proposed fixes.
