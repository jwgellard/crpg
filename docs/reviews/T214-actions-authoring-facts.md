# T214-facts — fact pack for authoring `crpg.actions/1` and using it from `on` pages

## 1. Header

- **Base commit:** `8c9e0899c9414b96723169a36bd03d020c221898`.
- **Date:** 2026-12-26 (UTC).
- **`wc -l crates/crpg-edit/src/**`:**

| File | Lines |
|---|---:|
| `crates/crpg-edit/src/command.rs` | 91 |
| `crates/crpg-edit/src/document.rs` | 944 |
| `crates/crpg-edit/src/error.rs` | 187 |
| `crates/crpg-edit/src/history.rs` | 92 |
| `crates/crpg-edit/src/intent/fields.rs` | 703 |
| `crates/crpg-edit/src/intent/hints.rs` | 183 |
| `crates/crpg-edit/src/intent/mod.rs` | 675 |
| `crates/crpg-edit/src/intent/objects.rs` | 670 |
| `crates/crpg-edit/src/intent/pages.rs` | 740 |
| `crates/crpg-edit/src/intent/recipes.rs` | 1823 |
| `crates/crpg-edit/src/intent/refs.rs` | 189 |
| `crates/crpg-edit/src/intent/schema.rs` | 655 |
| `crates/crpg-edit/src/intent/units.rs` | 229 |
| `crates/crpg-edit/src/intent/world.rs` | 386 |
| `crates/crpg-edit/src/lib.rs` | 28 |
| `crates/crpg-edit/src/plan.rs` | 1264 |
| **Total** | **8859** |

## 2. What is asked

**F1-04** (`docs/reviews/F1-m6-contract-audit.md:170`), verbatim:

> | F1-04 | T103 kind list `tasks/T103.md:853-857`; `recipes.rs:28-48`; T059 plan kinds `tasks/T059.md:583-597`; `crpg-data` `Document::Actions` `crates/crpg-data/src/document.rs:596-598`, `crates/crpg-data/src/actions.rs:23-37` | `crpg.actions/1` exists as a data family but has no create recipe, handle/ref kind, plan support, new kind, explorer group or form | X5 `docs/adr/0039-crpg-range-and-scope.md:355-367`; SP9 C5/I2 `:536-539`; F13a/F13 `:1804,1838` | Declare a game's own action/check/operation signatures and custom trigger ids in the editor or a plan; must hand-write the actions document | New small row extending T103 (create/edit actions, handle it) and T059 plan/help/schema; T060/T061 group/form | New row (after F13a, before F13/F15) | high |

**F1-05** (`docs/reviews/F1-m6-contract-audit.md:171`), verbatim:

> | F1-05 | T103 B-E1/B-E2 `tasks/T103.md:947-965`; code `crates/crpg-edit/src/intent/pages.rs:36,154-250,456-478`; built-ins only `crates/crpg-data/src/ir.rs:277-286`; T059 plan schema `tasks/T059.md:429-431` | `on` accepts only `death`/`quest_state_change` and only `quest.is`/`quest.set`; it never reads `crpg.actions/1` declared ids or custom triggers | X5 `docs/adr/0039-crpg-range-and-scope.md:355-367`; D87 note 7 `:2194-2198`; F13/F14/F15 `:1838,1826-1827`; GC3 step 9 `:397-399` | Author a page that calls a game's own X3/X1 declared action or check, or that uses a declared custom trigger id, without hand-writing JSON | Make T103 `on` read `crpg.actions/1` declarations (actions/checks/operations/custom triggers) and extend T059's plan schema/help and compile checks | New row (crpg-edit after F13a; runtime owner F5/F14/F15) | high |

**ADR-0039 F13a** (`docs/adr/0039-crpg-range-and-scope.md:1804`), verbatim:

> | F13a | **The `crpg.actions/1` package document** (X5; split from F13 by the revision-3 re-review so Lua is not ordered behind T171's later data rows): action, check and operation signatures and custom trigger ids, as a declared package namespace (A3.8) | C | `crpg-data` | F13, F15 | F0q (crate order) |

**ADR-0039 A3.8** (`docs/adr/0039-crpg-range-and-scope.md:1231-1286`), verbatim head and
the two parts that name `crpg.actions/1`:

> A3.8 **Validation is the same compile** (F-03; R3 F3, F4). The command is
> `crpgc validate` (`crpg-cli/src/main.rs:265`); there is no `crpgc check`,
> and none is added.
> - **The executable set is data.** `crpg-data` declares, beside
>   `page_actions` (`crpg-data/src/ir.rs:279`), which triggers and node kinds
>   execute (today `Death`, `QuestStateChange`; `Action`, `Check`, `Wait`) and
>   the declared action and check ids. A `crpg-script` test pins the set
>   against what the interpreter accepts, so it cannot drift.
> - **Operation ids in pages are `compile`'s.** `crpg-data` cannot know the
>   built-in operations (they are `crpg-sim`'s). So `crpg_data::validate`
>   reports `unknown_action` only for an id that is neither a declared page
>   action or check, nor in an engine namespace (A1.2's `crpg-data`
>   constant), nor in a namespace a `crpg.actions/1` document declares (F13;
>   none before it). Ids in those namespaces are left to `compile`, which
>   (F0j-2) checks them against the operation table, and accepts a page call
>   to an operation only when the `crpg-script` constant
>   `PAGES_CALL_OPERATIONS` is `true`. It is `false` until F0i sets it in its
>   own crate, so no step edits two crates.

(`docs/adr/0039-crpg-range-and-scope.md:1231-1243`; the bullet `crpg_data::validate reads it`
is :1244-1250, the warning table :1251-1264, `compile` adds :1269-1274, editor :1276-1280,
tests :1282-1286.)

Also quoted by F1-04/F1-05: X5 (`docs/adr/0039-crpg-range-and-scope.md:355-372`), whose key
lines are :360-367 ("F13 adds one document family, `crpg.actions/1`, in the package, carrying
action, check and operation signatures and custom trigger ids. An X3 host build writes it, so
`crpgc validate` and the editor read X3's surface without linking the game creator's crate.
Until F13, `Trigger::Custom` is refused at validation (F0q).").

## 3. The document today (`crpg-data`, T189)

**Contract:** `tasks/T189.md` (approved 2026-12-18, `tasks/T189.md:3`; it is the F13a
implementation contract).

### Types (`crates/crpg-data/src/actions.rs`)
- `ActionsDocument` (`actions.rs:23-38`): `note: Option<String>` (`:26`), `namespace: String`
  (`:28`), `actions: Vec<ActionSignature>` (`:30`), `checks: Vec<ActionSignature>` (`:32`),
  `operations: Vec<OperationSignature>` (`:34`), `triggers: Vec<TriggerDeclaration>` (`:36`);
  `#[serde(deny_unknown_fields)]` (`actions.rs:24`).
- `OperationSignature` (`actions.rs:42-49`): `action_id: String` (`:44`),
  `target: OperationTarget` (`:46`), `parameters: Vec<ActionParameter>` (`:48`).
- `OperationTarget` (`actions.rs:54-62`): `None`, `Optional`, `Required`, snake_case
  (`actions.rs:52`).
- `TriggerDeclaration` (`actions.rs:66-70`): `trigger_id: String` (`:68`).
- `OperationSignature::action_signature` (`actions.rs:73-78`); `ActionsDocument::declares`
  (`actions.rs:83-90`) checks `actions`, `checks`, `operations` only (not triggers).

### Schema id, document variant, registry
- Schema tag `"crpg.actions/1"` on `Document::Actions(crate::ActionsDocument)`
  (`crates/crpg-data/src/document.rs:596-598`); the module and its types are in
  `crates/crpg-data/src/actions.rs:1-90`.
- Registry: `"crpg.actions" => 1, edges: &[];` (`crates/crpg-data/src/migrations/mod.rs:81`);
  count test `VERSIONS.len() == 23`, `REGISTRY.len() == 23` (`migrations/mod.rs:354-355`);
  doc comment "twenty-three" (`migrations/mod.rs:107`).
- Generated schema: `document_schema!(ActionsDocument, "crpg.actions/1", "actions.schema.json")`
  (`crates/crpg-data/src/schema.rs:145`); count doc "exactly 25" (`schema.rs:90`);
  checked-in file `schemas/actions.schema.json` (listed in `tasks/T189.md:417`; present in
  `schemas/`); drift test `actions` in `crates/crpg-data/tests/schema_drift.rs:13`, title
  `ActionsDocument` at `:273`.

### Loader entry, layout, campaign path
- Family predicate `family(p, "actions/")` in the layout check
  (`crates/crpg-data/src/loader.rs:246`; `family` at `loader.rs:202-205`), so the file lives
  at `actions/<stem>.json` (`tasks/T189.md:14,185-186`).
- Path classifier `family(value, "actions/")` (`crates/crpg-data/src/validation.rs:364`);
  `campaign_document_path` (`validation.rs:344-370`).
- No `actions` document exists in any shipped campaign, ruleset or golden: search
  `grep -rln "crpg.actions" campaigns rulesets crates/crpg-testkit/goldens` returns no file.

### Read-time validation errors (`crates/crpg-data/src/actions.rs`)
`validate_actions_local` (`actions.rs:97-183`), called from `validate_local`
(`crates/crpg-data/src/document.rs:643`); all are `Malformed` (`actions.rs:98`), first failure
wins:
1. namespace not `is_id_part` (`actions.rs:100-104`);
2. namespace is an engine namespace (`actions.rs:105-109`);
3. a list longer than `MAX_ACTION_SIGNATURES` (`actions.rs:111-125`);
4. an id not `is_operation_id` (`actions.rs:145-150`), or whose namespace differs from the
   document's (`actions.rs:151-155`);
5. a callable id repeated or a trigger id repeated (`actions.rs:158-165`);
6. `ActionSignatureStore::new` fails per list (`actions.rs:167-182`).
The exact messages are `tasks/T189.md:205-211`; the rules are T189 B-1 (`tasks/T189.md:175-184`).

### Cross-document validation errors
- `DiagnosticCode::DuplicateNamespace` (`crates/crpg-data/src/validation.rs:151-152`; wire word
  `duplicate_namespace` at `validation.rs:220`); emitted by `walk_namespaces`
  (`validation.rs:1737-1757`) at `/namespace` for every actions document after the first with
  the same namespace, naming the first in key order (`validation.rs:1740-1755`).
- Editor hint for `DuplicateNamespace` (`crates/crpg-edit/src/intent/hints.rs:173-175`).
- `walk_*` other checks skip `Document::Actions` (`validation.rs:2190`; `inventory.rs:1351`).
- `validate_runnable` (`crates/crpg-data/src/runnable.rs`): builds `packages` per namespace
  from the first actions document in key order (`runnable.rs:479-487`); a page `Action`/`Check`
  id in a declared namespace is known iff `package.declares(id)` (`runnable.rs:560-574`),
  else `unknown_action` (`runnable.rs:575-589`). Custom triggers stay
  `unsupported_trigger` (`runnable.rs:495-504`; `EXECUTABLE_SET.triggers` has only `death`,
  `quest_state_change`, `crates/crpg-data/src/ir.rs:303-309`).
- `crpg-game`: `Document::Actions` is authoritative for the digest
  (`crates/crpg-game/src/digest.rs:37`); `OperationTable::from_loaded` reads
  `Document::Actions(actions)` `operations` (`crates/crpg-game/src/operations.rs:54-105`).

### T189 editor/CLI steps already in this tree
- `schema_file_for` arm `Document::Actions(_) => "actions.schema.json"`
  (`crates/crpg-edit/src/intent/schema.rs:36-62`, arm at `:60`).
- `diagnostic_hint` `DuplicateNamespace` (`crates/crpg-edit/src/intent/hints.rs:65,173-175`).
- `is_schema_stem` includes `"actions"` (`crates/crpg-cli/src/main.rs:567-597`, at `:587`);
  `crpgc schema actions` prints the generated bytes (`main.rs:1742-1765`); test
  `NEW_STEMS` includes `"actions"` (`crates/crpg-cli/tests/stems_and_props.rs:109-118`).

## 4. `crpg-edit` recipes

### Operations, addresses, plan/apply
- Closed operation words: `OP_NAMES` has 13 words `create, delete, rename, set, add, remove,
  text, place, move, start, connect, on, import` (`crates/crpg-edit/src/intent/mod.rs:84-87`);
  `Op` enum (`intent/mod.rs:91-117`).
- Addresses `Ref` (`intent/mod.rs:32-48`): `@name` handle, `<kind>:<slug>` slug, 26-char ULID;
  parse rules `intent/mod.rs:51-72`. Resolution `resolve_ref` (`intent/refs.rs:37-...`), slug
  kinds restricted to `ObjectKind::from_word` and `has_slug` (`refs.rs:17-24,100-112`).
  `ObjectKind` has 19 indexed kinds (`crates/crpg-data/src/loader.rs:102-158`, `word`
  `:146`, `from_word` `:151`). A `crpg.actions/1` document has no `ObjectKind`, no `id`,
  `slug` or `name` (`tasks/T189.md:37-44`; `crates/crpg-data/src/actions.rs:23-38`), so no
  `Ref` kind currently addresses it (search: `crates/crpg-edit/src/intent/refs.rs` has no
  `Actions` arm).
- `compile` (`intent/mod.rs:578-634`) stages each op on a clone; `apply_ops`
  (`intent/mod.rs:637-670`) applies one batch, one undo step. `create` goes to
  `recipes::compile_op` (`intent/mod.rs:601`); `on` to `pages::compile_op` (`:605`).
- Plan codec: `PLAN_SCHEMA = "crpg.plan/1"` (`crates/crpg-edit/src/plan.rs:17`), `parse_plan`
  (`plan.rs:206`), `write_plan` (`plan.rs:1005`); `create` members parsed at `plan.rs:568-653`;
  the plan schema's `op_create.kind` is any string (`crates/crpg-cli/schemas/plan.schema.json:97-99`).
- `create` steps: `compile_create` normalizes `_` to `-`, checks `KINDS`
  (`recipes.rs:585-594`), checks the per-kind `takes` member list (`recipes.rs:532-550,595-609`),
  checks `as` (`recipes.rs:610`, `check_handle` `recipes.rs:136-158`), dispatches
  (`recipes.rs:611-626`). `pick_slug` (`recipes.rs:632-680`) validates a short name and
  appends `-2`, `-3` for omitted slugs; `draw` pulls caller ids (`recipes.rs:160-180`);
  `handles_of` binds `as` (`recipes.rs:686-698`); `Stager::create_document` stages a
  `CreateDocument` (`recipes.rs:418`).

### Families with recipes today
`KINDS` (`crates/crpg-edit/src/intent/recipes.rs:28-47`), 18 entries: `world`, `area`,
`creature`, `item`, `prop`, `faction`, `dialogue`, `dialogue-line`, `dialogue-choice`,
`dialogue-end`, `quest`, `quest-state`, `encounter`, `ability`, `outcome-table`, `effect`,
`ruleset`, `variable`. `KIND_HINT` is the exact `unknown_kind` hint string
(`recipes.rs:49-50`), pinned in `crates/crpg-edit/tests/intent_recipes.rs:369`.
Member lists per kind `recipes.rs:532-550`; dispatch `recipes.rs:611-626`.
`ruleset` requires `from` at this base (`recipes.rs:1510-1512`).

**Not found:** no `create actions` / `crpg.actions` recipe (`recipes.rs:28-47`; search
`grep -n "actions" crates/crpg-edit/src/intent/recipes.rs` returns only generic words);
audit confirms the actions family has no recipe, handle/ref kind, plan support, new kind
(`docs/reviews/F1-m6-contract-audit.md:170,226`).

### What T215 adds (`tasks/T215.md`, approved 2026-12-26, `tasks/T215.md:3`)
- An `on` with `area: None` compiles into the entry area's `triggers.json` instead of
  `scripts/graphs/<slug>.json` (`tasks/T215.md:19-28,98-107`): `InsertValue` at `/graphs/-`
  if present, else `CreateDocument` of `TriggersDocument` with `area` = entry area
  (`tasks/T215.md:98-107`); entry area is `Campaign.entry.area`
  (`crates/crpg-data/src/document.rs:40,78` as cited in `tasks/T215.md:46`).
- Two refusals: missing entry area `UnknownRef` at `/ops/<i>/area`; wrong kind
  `WrongRefKind` at `/ops/<i>/area` (`tasks/T215.md:108-117,282-286`); no new `OpCode`
  (`tasks/T215.md:61-63,280-281`).
- Removes the standalone path-collision arm of `pick_slug` (`tasks/T215.md:67-72`;
  currently `crates/crpg-edit/src/intent/pages.rs:95-108`); explicit `area: Some(_)` path is
  unchanged (`tasks/T215.md:292`).
- At this base the no-area branch still writes `scripts/graphs/<slug>.json`
  (`crates/crpg-edit/src/intent/pages.rs:533-538`).

### What T216 adds (`tasks/T216.md`, approved 2026-12-26, `tasks/T216.md:3`)
- `create ruleset` without `from` succeeds (`tasks/T216.md:98-101`); the refusal
  `create needs from` at `crates/crpg-edit/src/intent/recipes.rs:1510-1512` is deleted
  (`tasks/T216.md:98-99,309-314`).
- Without `from` it stages three documents: `rulesets/<S>.json`, `abilities/<S>-ability.json`,
  `outcome_tables/<S>-outcome-table.json`, then locale writes, then `set`
  (`tasks/T216.md:102-106`); exact JSON shapes `tasks/T216.md:107-160`; names/slugs
  `:161-169`; id draw order `[ruleset, pool, ability, table]` `:170-173`; `set` last
  `:174-175`; validity `:176-179`; clashing id refusal `:183-193`; one undo entry `:194-196`.
- `from` copy path unchanged (`tasks/T216.md:99-101,316-318`); `KINDS` unchanged
  (`tasks/T216.md:318`).

## 5. `on` pages and vocabulary

### How `on` names actions, checks and operations today (`crates/crpg-edit/src/intent/pages.rs`)
- `compile_on` (`pages.rs:439-591`): `check_handle` (`:444`), `pick_slug` (`:445`), optional
  `area` resolved as `ObjectKind::Area` (`:446-454`), `trigger` (`:455`), checks from
  `page_checks()` (`:456-462`), steps from `page_actions()` (`:471-482`), ids drawn
  (`:485`), nodes/edges built (`:486-530`), stored into `scripts/graphs/<slug>.json` or the
  area's `triggers.json` (`:533-573`), locale text write (`:574-579`).
- `trigger` (`pages.rs:154-252`) matches only `"death"` (`:156`) and `"quest_state_change"`
  (`:199`); any other gives `UnknownKind` with hint `on with trigger death or
  quest_state_change` (`pages.rs:36`, `:245-251`). `Subject` kinds are placement, creature,
  item, prop (`pages.rs:28-33`).
- `compile_call` (`pages.rs:321-436`) looks the call id up in the passed signature list;
  unknown id is `UnknownKind` with a hint enumerating the available ids (`pages.rs:330-351`);
  unknown argument `UnknownField` (`:352-372`); missing required argument (`:373-382`);
  argument values: `object_ref` resolves a `Ref` with quest/state special cases
  (`:392-433`); scalars `scalar` (`:280-315`) reject `ValueType::List` and `ValueType::Map`
  as bad values (`pages.rs:308-309`, matching F1-12 `docs/reviews/F1-m6-contract-audit.md:178`).
- Plan representation: `PageTrigger` (`intent/mod.rs:324-339`), `PageCall`
  (`:341-348`), `PageStep` (`:350-357`); plan `parse_when` accepts any trigger string and
  the six members `trigger, subject, tag, any, quest, state` (`plan.rs:712,765-853`);
  plan schema `op_on.area` is optional (`crates/crpg-cli/schemas/plan.schema.json:264-280`;
  T215 says the same `tasks/T215.md:290-291`).

### Where the built-in vocabulary is fixed
- `page_actions()` returns exactly `quest.set` and `page_checks()` exactly `quest.is`,
  both with parameters `quest`, `state` of `ValueType::ObjectRef`, required
  (`crates/crpg-data/src/ir.rs:279-287`); `EXECUTABLE_SET` has `triggers: ["death",
  "quest_state_change"]`, `nodes: ["action", "check", "wait"]`, `actions: [quest.set]`,
  `checks: [quest.is]` (`ir.rs:303-309`); `ENGINE_NAMESPACES` (`ir.rs:312-315`).
- **T194d note** (`tasks/BACKLOG.md:525` and `docs/PROJECT_STATE.md:14`): compile's stage
  5 judges pages with `PageVocabulary::builtin()` (`crates/crpg-game/src/compile.rs:122`),
  so no page that calls a host extra compiles yet; F13 must lift that and add the mutant-
  killing test for `build_interpreter`'s `vocabulary` parameter; the `vocabulary` to
  `builtin()` mutant is equivalent until then.
- `build_interpreter` takes a `PageVocabulary` (`crates/crpg-game/src/definition.rs:254-264`);
  `PageVocabulary::builtin()` is `quest.set`/`quest.is` only
  (`crates/crpg-script/src/pages.rs:197-205`; doc `:6-8`); `Interpreter::new` validates every
  call against the vocabulary's stores (`crates/crpg-script/src/interpreter.rs:596-609`;
  `interpreter.rs:679-753`).
- `PAGES_CALL_OPERATIONS` is `false` per A3.8 (`docs/adr/0039-crpg-range-and-scope.md:1237-1243`);
  `crpg-game` stage-4 page checks live in `crates/crpg-game/src/operations.rs:116` (`page_findings`).
- `crpg-data::validate_runnable` already reads `crpg.actions/1` declarations for
  `unknown_action` (`crates/crpg-data/src/runnable.rs:479-487,560-590`).

### What would have to read a campaign's `crpg.actions/1` instead (facts only)
- `crpg-edit`'s `on`: `pages.rs:14` imports `page_actions`/`page_checks` from `crpg-data`;
  calls at `pages.rs:456` and `pages.rs:471`; `compile_call` signature list lookup at
  `pages.rs:330-332`; trigger match `pages.rs:154-252`; `TRIGGER_HINT` `pages.rs:36`.
  Search `grep -n "Actions\|actions" crates/crpg-edit/src/intent/pages.rs` finds only
  `page_actions` and the variable name (`pages.rs:14,471,478`) — no `crpg.actions/1` read.
- `crpg-game` stage 5 passes `PageVocabulary::builtin()` (`crates/crpg-game/src/compile.rs:122`);
  `build_interpreter` already accepts a `PageVocabulary` (`definition.rs:254-264`); the
  operation table already reads declared `operations` (`operations.rs:54-105`).
- `crpg-script`'s built-in vocabulary is fixed at `crates/crpg-script/src/pages.rs:198-205`.
- `crpg-data`'s declared vocabulary for triggers/nodes/actions/checks is `ir.rs:279-309`.
- `on` pages' plan schema constrains the trigger to `death`/`quest_state_change` in the
  checked-in schema only through T059's `op_on` when-member table
  (`crates/crpg-cli/tests/stems_and_props.rs:207-218` `when_trigger` enum), while
  `parse_when` accepts any trigger string (`plan.rs:765-853`).

## 6. `crpg-cli` surface

- `Command` enum has 11 variants: `Replay`, `Validate`, `Migrate`, `New`, `Schema`,
  `Explain`, `Fmt`, `Lock`, `Run`, `Demo`, `Play` (`crates/crpg-cli/src/main.rs:112-162`);
  `parse_args` dispatches these 11 subcommands (`main.rs:263-279`). **Not found:** no
  `crpgc edit`, `crpgc plan`, `crpgc apply` or `crpgc help` subcommand (search
  `grep -n '"edit"\|"plan"\|"apply"\|"help"' crates/crpg-cli/src/main.rs` returns only the
  `plan` schema stem `:595,1743` and a test `include_str!("apply.rs")` `:3979`); audit
  records T059d–e (`apply`, `help`) unimplemented (`docs/reviews/F1-m6-contract-audit.md:28-32`).
- `crpgc new`: `NEW_USAGE` = `crpgc new <type> --slug <s> --id <id> [--entry-id <id>]`
  (`main.rs:49`); `NewKind` has five variants `Creature`, `Item`, `Prop`, `Dialogue`, `Quest`
  (`main.rs:168-174`), parsed at `main.rs:176-188`; `parse_new` (`main.rs:488-558`) requires
  `--slug`/`--id`, `--entry-id` only for dialogue/quest (`:541-543`), rejects extra
  entry-id for creature/item/prop (`:543-545`); `run_new` builds the document and writes
  canonical bytes (`main.rs:1656-1730`). **Not found:** `crpgc new actions` (audit
  `docs/reviews/F1-m6-contract-audit.md:135-143`; search `NewKind::parse` `main.rs:179-187`).
- `crpgc schema`: `SCHEMA_USAGE` = `crpgc schema <type>` (`main.rs:50`); `is_schema_stem`
  (`main.rs:567-597`) includes `"actions"` (`:587`) and `"plan"` (`:595`); `run_schema`
  prints generated bytes or `PLAN_SCHEMA_JSON` (`main.rs:1733,1742-1765`).
- Plan schema file: `crates/crpg-cli/schemas/plan.schema.json` (embedded at `main.rs:1733`);
  `op_create` members at `:66-166` with `kind` any string at `:97-99`; `op_on` at `:264-330+`
  with optional `area` `:267-269`.
- Help text today is the usage constants `main.rs:34-62` and the `new_usage` formatter
  `main.rs:427-429`; no help subcommand (source above).
- Tests: `crates/crpg-cli/tests/stems_and_props.rs` (599 lines) pins `NEW_STEMS` (`:109-118`),
  generated schema count 25 (`:138`), every schema stem's bytes (`:121-158`), the exact plan
  schema (`:253` onward), and `new_prop` (`:533-598`); `crates/crpg-cli/tests/scaffolding.rs`
  (669 lines) pins `crpgc new` usage and templates (`:89`, `:119-229+`).

## 7. Tests, snapshots and goldens a new family would touch

- `crpg-edit` tests (lines): `command_sequences.rs` 310, `commands.rs` 1346, `history.rs` 329,
  `intent_fields.rs` 1351, `intent_objects.rs` 699, `intent_pages.rs` 1422,
  `intent_parity.rs` 373, `intent_recipes.rs` 1580, `intent_world.rs` 681,
  `mvp_authoring.rs` 279, `plan_codec.rs` 1177, `record_asset.rs` 186, `save.rs` 215.
  - `intent_recipes.rs:369` pins the exact `KIND_HINT` string (18 kinds); tests exercise
    `create` recipes (`intent_recipes.rs:1-...`).
  - `intent_pages.rs` exercises `on` (1422 lines); `plan_codec.rs` exercises plan parse/write
    (`plan_codec.rs:1-...`); `intent_fields.rs` tests field/schema arms including T189b.
  - `crates/crpg-edit/src/intent/schema.rs:36-62` and `hints.rs:65-183` are exhaustive
    matches on `Document`/`DiagnosticCode`; T189 notes a new `Document` variant breaks the
    build until these arms exist (`tasks/T189.md:30-34`).
- `crpg-cli` tests: `stems_and_props.rs` (599 lines) pins the stem list (`:86-118`), schema
  count (`:138`), exact plan schema (`:253`), and new-template bytes (`:533`); `scaffolding.rs`
  (669 lines) pins `new` usage (`:89`) and templates (`:229+`).
- `crpg-data` tests: `crates/crpg-data/tests/actions_document.rs` (629 lines) and
  `actions_document_contract.rs` (986 lines) cover T189 A1–A8; schema drift
  `tests/schema_drift.rs:13,273`; migration/version count tests listed in `tasks/T189.md:329-354`;
  snapshots dir `crates/crpg-data/tests/snapshots/` holds only
  `broken_references.diagnostics.json`.
- Goldens: `crates/crpg-testkit/goldens/` has six files (three targets × two OS); no
  `crpg.actions` string in `campaigns/`, `rulesets/` or those goldens (search
  `grep -rln "crpg.actions" campaigns rulesets crates/crpg-testkit/goldens` empty).
  T189's "What must not change" lists campaigns, rulesets, fixtures and snapshots
  (`tasks/T189.md:323-354`).

## 8. Guards

- `tools/lint/deps.py` `ALLOWED` rows: `"crpg-edit": ({"crpg-core", "crpg-data",
  "crpg-rules"}, set())` (`tools/lint/deps.py:64`); `"crpg-cli": (None, {"crpg-godot"})`
  (`:73`); a crate absent from `ALLOWED` fails (`:191-203`); `#![forbid(unsafe_code)]`
  checked at crate roots (`:96,275-302`); lints dev/target dependency tables too
  (`:109-151`). Native lint self-tests: `tools/lint/test_deps.py`.
- `tools/lint/determinism.py`: `CRATES = ["crpg-core", "crpg-rules", "crpg-sim", "crpg-nav",
  "crpg-ai", "crpg-game"]` (`tools/lint/determinism.py:66-67`); `crpg-edit` and `crpg-cli`
  are not scanned by it. Self-tests `tools/lint/test_determinism.py` (scan crate fixtures).
- Source-walk tests: `crates/crpg-cli/src/main.rs:3975-4002`
  (`no_private_walker_remains_in_cli_source`) includes `main.rs`, `apply.rs`,
  `combat_apply.rs`, `commit.rs`, `demo.rs`, `play.rs` source text and forbids
  `read_dir`/walker symbols in non-test code. `crates/crpg-godot/tests/source_rules.rs`,
  `source_rules_smooth.rs`, `source_rules_v4.rs` read Godot source files. **Not found:** no
  test in `crates/crpg-edit/tests` reads crate `src/*.rs` (search
  `grep -rn "include_str!\|src/" crates/crpg-edit/tests` returns no source-file read).
- `crpg-script` pin test `crates/crpg-script/tests/executable_set.rs` pins `EXECUTABLE_SET`,
  built-in vocabulary ids and `PAGES_CALL_OPERATIONS` false (cited in
  `docs/reviews/F0c-2b-F0i-script-facts.md:381`; file exists in
  `crates/crpg-script/tests/`).

## 9. Risks

- `Document::Actions` has no `ObjectKind`, `id`, `slug` or `name`
  (`crates/crpg-data/src/actions.rs:23-38`; `tasks/T189.md:37-44`), so `Ref`/handle/slug
  addressing (`crates/crpg-edit/src/intent/refs.rs:17-24,37-108`) cannot reach it today.
- `create`'s closed 18-kind list and exact `KIND_HINT` string are pinned by a test
  (`crates/crpg-edit/src/intent/recipes.rs:28-50`; `crates/crpg-edit/tests/intent_recipes.rs:369`).
- `schema_file_for` and `diagnostic_hint` are exhaustive matches; a new `Document` variant
  breaks compilation until arms are added (`crates/crpg-edit/src/intent/schema.rs:36-62`;
  `crates/crpg-edit/src/intent/hints.rs:65-183`; `tasks/T189.md:30-34`).
- `on`'s trigger match and hint are closed to `death`/`quest_state_change`
  (`crates/crpg-edit/src/intent/pages.rs:36,154-252`).
- `on` reads only built-in `page_actions()`/`page_checks()`
  (`crates/crpg-edit/src/intent/pages.rs:456,471`; `crates/crpg-data/src/ir.rs:279-287`) and
  rejects `ValueType::List`/`Map` arguments (`pages.rs:308-309`).
- Compile stage 5 judges with `PageVocabulary::builtin()` (`crates/crpg-game/src/compile.rs:122`),
  so a page calling a host extra does not compile until F13 lifts it (`tasks/BACKLOG.md:525`).
- `crpg-edit` cannot depend on `crpg-game` (`tools/lint/deps.py:64`;
  `docs/adr/0039-crpg-range-and-scope.md:1276-1278`), so compile-side page checks are not
  readable from `crpg-edit` (`crates/crpg-game/src/operations.rs:116` `page_findings`).
- No `crpgc edit`/`plan`/`apply`/`help` subcommand exists (`crates/crpg-cli/src/main.rs:112-162,263-279`;
  `docs/reviews/F1-m6-contract-audit.md:28-32`).
- At this base an `on` page with no `area` is still written to `scripts/graphs/<slug>.json`
  and warned as standalone (`crates/crpg-edit/src/intent/pages.rs:533-538`;
  `tasks/T215.md:19-28,82-84`).
- T215 and T216 both edit `crates/crpg-edit/AGENTS.md` and
  `docs/architecture/crpg-edit.md` and are ordered T215 then T216
  (`tasks/T215.md:35-39`; `tasks/T216.md:30-33`).

## Agent log
- 2026-12-26 (UTC) · opencode-go/deepseek-v4.1-flash + T214-facts · Gathered the cited facts for authoring `crpg.actions/1` and reading it from `on` pages at base `8c9e0899`, with file:line for every claim.
