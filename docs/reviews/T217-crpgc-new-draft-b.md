# T217 draft B — `crpgc new` offers every family with a create recipe, plus `new campaign` (K1)

Status: **draft (blind, attempt B)** for the architect to merge with draft A. Written at
base `8fe5a627bdd525f5f867d34761dde78f66db2b75` (the fact pack's base,
`docs/reviews/T217-crpgc-new-facts.md` §1); every `file:line` was read at this base.
No cargo was run (doc slot): values marked *derived* were read from code and must be
confirmed on the first run; if one differs, stop and report, do not bend the test.
Paths without a crate prefix are under `crates/crpg-cli/`. Notation: `id(n)` is
`Ulid::from_u128(n)`; `NEW_USAGE` is `main.rs:49`;
`crpgc new <type> --slug <s> --id <id> [--entry-id <id>]`. All quoted tests are
black-box (`env!("CARGO_BIN_EXE_crpgc")`) unless named as unit tests in `main.rs`.

## Task
D100 item 5 (`tasks/DECISIONS-D100.md:9`): `crpgc new` "offers every document family
that has a create recipe, plus `new campaign` from K1" (row T217). F1-23
(`docs/reviews/F1-m6-contract-audit.md:189`) records the gap and asks for the missing
`NewKind` variants "or a generic `crpgc new <kind>` from the create recipes", and to
"document which use `apply`". Today `crpgc new` scaffolds exactly creature, item, prop,
dialogue, quest (`NewKind`, `main.rs:168-188`; `run_new`, `main.rs:1656-1728`) and
prints one canonical document to stdout with no file writes (`main.rs:1720-1727`).
This row adds the ten missing families, keeps the five byte-identical, adds `new
campaign` (K1, `docs/adr/0038-authoring-ux.md:353-358`), and pins how the offered list
stays in step with `crpg-edit`'s recipe list. One crate, `crpg-cli`, in two parts.

## Parts
| Part | Crate | Scope |
|---|---|---|
| T217a | `crpg-cli` | the fifteen family kinds (`KINDS` words minus the four node/state pseudo-kinds): parser slots, templates, drift test, tests, docs; the authorbench tools text and its pin |
| T217b | `crpg-cli` | `crpgc new campaign` (K1): grammar, tree writing, refusals, rollback, tests, docs; depends on the K2 template data (`starter-d6`, `starter-srd`) |

One commit each; **order T217a then T217b** on one batch (both edit `main.rs` and the
`crpg-cli` docs; T214's pattern, `tasks/T214.md:31-40`). Each part is one crate; the two
`tools/` files ride with T217a because the pinned baseline text names `new`'s kinds and
must change in the same commit as the kinds (they are not a crate). If the K2 template
data is not already landed (T103g, `tasks/T103.md:62,1025-1037`), T217b carries it as a
deliverable or waits for it — see open question 5.

## Readings
1. **The offered set (16 words).** D100's "every document family that has a create
   recipe" is the 15 `Document` families behind `KINDS` (`crates/crpg-edit/src/intent/recipes.rs:29-50`)
   plus `campaign`:

   | word | family (schema) | recipe (file:line) | today |
   |---|---|---|---|
   | `world` | `crpg.world/1` | `compile_plain` `recipes.rs:713,720` (`KINDS` `:30`) | no |
   | `area` | `crpg.area/1` | `compile_area` `recipes.rs:877` (`KINDS` `:31`) | no |
   | `creature` | `crpg.creature/1` | `compile_plain` `:713,721` (`:32`) | **yes** |
   | `item` | `crpg.item/2` | `compile_plain` `:713,722` (`:33`) | **yes** |
   | `prop` | `crpg.prop/1` | `compile_plain` `:713,723` (`:34`) | **yes** |
   | `faction` | `crpg.faction/1` | `compile_plain` `:713,724` (`:35`) | no |
   | `dialogue` | `crpg.dialogue/1` | `compile_dialogue` `:960` (`:36`) | **yes** |
   | `quest` | `crpg.quest/2` | `compile_quest` `:1268` (`:40`) | **yes** |
   | `encounter` | `crpg.encounter/1` | `compile_encounter` `:1398` (`:42`) | no |
   | `ability` | `crpg.ability/2` | `compile_ability` `:1480` (`:43`) | no |
   | `outcome-table` | `crpg.outcome-table/1` | `compile_plain` `:713,725` (`:44`) | no |
   | `effect` | `crpg.effect/1` | `compile_plain` `:713,726` (`:45`) | no |
   | `ruleset` | `crpg.ruleset/2` | `compile_ruleset` `:1539` (`:46`) | no |
   | `variable` | `crpg.variables/1` | `compile_variable` `:2021` (`:47`) | no |
   | `actions` | `crpg.actions/1` | `compile_actions` `:1944` (`:49`) | no |
   | `campaign` | `crpg.campaign/1` | none; K1 (`adr-0038:353-358`) | no |

   Correction to the fact pack: its §4 table has no `faction` row, but `faction` is in
   `KINDS` (`recipes.rs:35`) and `takes` (`:537`), so it is offered here. The words are
   exactly `KINDS`'s spellings plus `campaign`; no aliases (`props` is refused today,
   `tests/stems_and_props.rs:590-602`) and no `_`→`-` normalization (that is `create`'s,
   `recipes.rs:589`).
2. **Not offered, and why.** The four node/state pseudo-kinds (`dialogue-line`,
   `dialogue-choice`, `dialogue-end`, `quest-state`, `recipes.rs:37-39,41`) have recipes
   but are not `Document` families (`crates/crpg-data/src/document.rs:529-598` has no
   such variants; the fact pack §4 calls them "only `create` sub-kinds"); `new` prints
   one document, a node or state cannot stand alone, so D100's "document family" excludes
   them. `graph`, `triggers`, `placements`, `locale`, `campaign-lock`, `assets-lock` and
   `ui` have no create recipe (`recipes.rs:29-50`; audit family table
   `docs/reviews/F1-m6-contract-audit.md:197-225`) and are excluded by D100's wording;
   F22 plans `create ui` then `crpgc new ui` (`docs/adr/0039-crpg-range-and-scope.md:1834`)
   and F1-21 owns `graph`/`triggers` recipes (audit `:187`). F1-23's prose names
   `dialogue-node`, `quest-state`, `graph`, `triggers`, `ui`; the decision (D100) governs.
   All of these stay `crpgc apply` `create` operations — that is this row's answer to
   F1-23's "document which use `apply`" (see B9 and the docs item under Owns).
3. **The crate edge (plain words).** `crpg-cli` does not call `crpg-edit` today
   (fact pack §6: greps returned none; `crates/crpg-cli/Cargo.toml:8-25` lists core,
   data, persist, sim, testkit, serde_json, same-file). Three routes:
   **A — a new `crpg-cli -> crpg-edit` edge**, compiling `create` operations and printing
   what the recipes build. One source of truth, but: recipe output is *not* `new`'s
   product (ids drawn from `fresh` vs explicit `--id`, `free_key` `<word>.<slug>` names
   vs `name: "<kind>.<slug>.name"`, locale writes, creature placeholder stats
   `recipes.rs:732-736` vs empty stats `main.rs:1662`); recipes stage against an open
   `CampaignDocument`, several write companions or edit parents (`area` writes two
   documents and edits the world, `recipes.rs:896-928`; from-less `ruleset` writes three,
   `tasks/T216.md:102-105`; `variable` appends to a shared file), and no API returns
   "the one document" (and there is no `crpgc apply`, `main.rs:13-14`); `crpg-edit` has
   zero consumers today, so the CLI would couple its release to that surface.
   **B — no edge (my pick):** extend `run_new`'s hand-built `crpg_data` templates
   (`main.rs:1656-1728`) to the ten families, reusing the recipes' *minimal document
   shapes* (T216 B3–B5, T214 B1, `compile_plain`'s defaults `recipes.rs:740-819`) as the
   template definitions — this is how I read T216's "it can reuse this recipe once this
   merges" (`tasks/T216.md:25-26`) and T214's "reuses this recipe"
   (`tasks/T214.md:416`): the shapes, not the code. Two sources of *shape* remain, held
   together by the drift test (Reading 8) and by naming the recipe as the template's
   source in the docs. **C — move the template builders into `crpg-data`** for both
   callers: a second crate and a shared-module change, and it still cannot force one
   output shape (the five stay different). A dependency edge is the user's decision;
   my pick is **B** (open question 1).
4. **What `crpgc new <kind>` writes (family kinds).** Unchanged doctrine
   (`main.rs:1645-1655`): one minimal current typed document, canonical bytes on stdout
   through `crpg_data::write_document` (`main.rs:1720-1727`), explicit identities from
   the command line, `note` absent, `name: "<word>.<slug>.name"`, no locale, no file
   writes, no clock/RNG/registry/filesystem lookup, repeated calls identical
   (pinned at `main.rs:5236-5243`). "Minimal" is the smallest document `read_document`
   round-trips: where read-time demands content (nonempty lists, `entry` resolving
   inside the document) the template carries the create recipe's default values;
   semantic completeness (locale keys, parent lists, companion files) is the author's —
   "the author supplies locale entries and file placement" (`main.rs:1653-1655`).
   This is deliberately not recipe output (Reading 3).
5. **The five kinds offered today are untouched.** Same bytes (creature/item/prop
   `tests/scaffolding.rs:101-116` and `tests/stems_and_props.rs:533`; dialogue/quest
   `scaffolding.rs:101-116`), same grammar (`--slug`, `--id`; `--entry-id` required for
   dialogue/quest, forbidden for creature/item/prop; `main.rs:529-552`), same refusals
   (one `NEW_USAGE` line, exit 2). Nothing in D100 asks to change them, and changing
   them would churn pinned bytes and the authorbench baseline for no gain.
6. **Identity and reference slots (my pick: named flags).** A minimal document needs
   every ULID it contains spelled on the command line ("explicit identities only",
   `main.rs:1650-1652`). `--id` and `--entry-id` keep exactly today's meaning; each new
   slot gets its own named flag, named after the field it fills (mirroring `create`'s
   member names where they exist, `takes` `recipes.rs:535-554`). Every ULID on one
   command line must be distinct (extends `--entry-id != --id`, `main.rs:548-552`).
   Alternatives (a repeatable `--entry-id` filling slots in document order; placeholder
   ULIDs keeping one grammar) are open question 2.
7. **`new campaign` (K1).** Grammar verbatim K1 (`adr-0038:353-354`):
   `crpgc new campaign <dir> --template <name> --slug <s> --name <text>`. It writes a
   complete, valid, playable campaign into `<dir>` (a new directory): one world, one
   area `start`, a hero creature placed as the player start (the placement named by
   `Campaign.entry.spawn`, `document.rs:70-83`), a copy of the template's rules, locale
   and variables, and both lock files (`campaign.lock`, `assets/assets.lock` — required
   by the loader, `crates/crpg-data/src/loader.rs:194`), plus `campaign.json` itself
   (`document.rs:17-45`: fresh id, `--slug`, `--name`, `entry: {world, area, spawn}`,
   `players` absent), "all with fresh ids" (`adr-0038:355-357`). This is a host
   operation outside `crpg-edit` (`:357-358`) and the only `new` form that writes files.
   Refusals: `<dir>` exists (even empty) and any grammar fault (B7). It is **in this
   row as its own part** (T217b): it shares `parse_args` with T217a but nothing else,
   and it depends on template data that does not exist at this base (`templates/`
   absent: `ls templates` fails and `git ls-files templates` is empty, fact pack §5;
   T103g plans `templates/starter-d6/` and `templates/starter-srd/`,
   `tasks/T103.md:62,1025-1037`; K2 lists `starter-d6` (rules `minimal-d6`) and
   `starter-srd` (rules `srd-lite`), `adr-0038:360-363`). K2's "each validates and plays
   under `crpgc play` with scripted answers" test belongs to that template deliverable.
8. **The offered list stays in step with `crpg-edit` by test.** One source of authority:
   `KINDS` in `recipes.rs:29-50`. `crates/crpg-cli/tests/new_kinds.rs` reads that file
   through `include_str!`, extracts the 19 strings between the `KINDS` brackets, and
   asserts, black-box, that `crpgc new <word>` with minimal flags exits 0 for each of
   the 15 family words, exits 2 with `NEW_USAGE` for each of `dialogue-line`,
   `dialogue-choice`, `dialogue-end`, `quest-state` (named in the test once, with this
   reading's citation), and that `campaign` and a junk word behave as B1. The test
   fails the moment a recipe appears or disappears without `new` following. No cargo
   edge and no `crpg-edit` public item: its manifest and surface are closed
   (`crates/crpg-edit/AGENTS.md` "Dependencies", "Public surface").
9. **Fresh ids have no generator yet (not found).** Searched
   `grep -rn "Ulid::new|new_ulid|fn fresh_id|random\(\)|rand::" crates`: only test
   helpers `fresh_ids()` (`crates/crpg-edit/tests/*.rs`) exist. `crpg-core` holds an RNG
   (`crates/crpg-core/src/rng.rs:54`). T217b draws the fresh ULIDs in host-layer CLI
   code (the layer that may use entropy; the determinism bans cover core/data/rules/
   sim/ai/game, not here) over that RNG or a timestamp; do not add a dependency without
   the user (open question 7).
10. **K1's "all with fresh ids" and the locks (my pick).** Read literally, the created
    objects (campaign, world, area, hero, placement) get fresh ids, and the template's
    rules/locale/variables are copied byte for byte, so the copied `campaign.lock` and
    `assets/assets.lock` still match their digests. The other reading — remap every id
    inside the copied files and regenerate both locks (`make_campaign_lock`,
    `assets_lock_digest`, `crates/crpg-data/AGENTS.md` surface) — is open question 4.
11. **`help` is not in this row.** There is no `help.rs` or `COMMANDS` (`ls
    crates/crpg-cli/src` lists only `apply.rs`, `combat_apply.rs`, `commit.rs`, `demo.rs`,
    `main.rs`, `play.rs`; fact pack §3). T059's hand-over (`tasks/T059.md:1204-1206`)
    gives the `new campaign` help row to the K1 help text when T059e lands.
12. **`variable` prints the aggregate.** `create variable` creates a *declaration*
    (members `slug`, `type`, `value`, `recipes.rs:552,2021-2105`) inside
    `variables/campaign_state.json`; the family document is `VariablesDocument`
    (`crates/crpg-data/src/document.rs:509-519`): `campaign` (a required reference),
    `variables`, `_note` — no id, no slug, no name. `new variable` therefore prints the
    minimal aggregate with `variables: []` (*derived*: no nonempty rule for the list in
    the read-time list, `crates/crpg-data/AGENTS.md` "Wire and validation traps") and
    takes the campaign reference as its one slot. The declaration itself is an
    `apply create` operation (Reading 2's "which use `apply`").

## Interface
- `main.rs`: `NEW_USAGE` (`:49`) unchanged and still the one line every `new` grammar
  fault prints. New `const NEW_CAMPAIGN_USAGE: &str = "crpgc new campaign <dir>
  --template <name> --slug <s> --name <text>"` (K1 verbatim). `parse_args` (`:259-277`)
  routes `new campaign` to a new `parse_new_campaign(args) -> Command::NewCampaign`
  (exactly one positional `<dir>`; `--template`, `--slug`, `--name` each exactly once and
  required) and everything else under `new` to the extended `parse_new` (`:488-555`).
  `NewKind` (`:168-174`) gains `World`, `Area`, `Faction`, `Encounter`, `Ability`,
  `OutcomeTable`, `Effect`, `Ruleset`, `Variable`, `Actions`; `NewKind::parse` (`:179-188`)
  accepts the 15 words of Reading 1 minus `campaign`. `Command::New` carries the per-kind
  slots (its struct grows the optional slot ULIDs of the table below); `Command::NewCampaign
  { dir, template, slug, name }` is new. `run` (`:2563`) maps it to a new
  `run_new_campaign`. `run_new` (`:1656-1728`) gains ten arms built from `crpg_data`
  types exactly as the five are.
- Per-kind grammar (`--slug`/`--id` required whenever the document has one; every listed
  ULID distinct; every unlisted flag is `NEW_USAGE`, exit 2):

  | kind | flags | ULID slots in order |
  |---|---|---|
  | `creature` `item` `prop` | `--slug`, `--id` | `--id` (unchanged) |
  | `dialogue` `quest` | `--slug`, `--id`, `--entry-id` | `--id`, `--entry-id` (unchanged) |
  | `world` `faction` `outcome-table` | `--slug`, `--id` | `--id` |
  | `area` | `--slug`, `--id` | `--id` |
  | `effect` | `--slug`, `--id`, `--modifier-id` | `--id`, `--modifier-id` |
  | `ability` | `--slug`, `--id`, `--table` | `--id`, `--table` (ref) |
  | `encounter` | `--slug`, `--id`, `--rules`, `--with` | `--id`, `--rules` (ref), `--with` (ref) |
  | `ruleset` | `--slug`, `--id`, `--pool-id`, `--ability` | `--id`, `--pool-id`, `--ability` (ref) |
  | `variable` | `--campaign` | `--campaign` (ref) |
  | `actions` | `--slug` | none |
  | `campaign` | positional `<dir>`, `--template`, `--slug`, `--name` | generated (B7) |

  Slugs pass `is_valid_slug` (`main.rs:533-535`) as today, except `actions`, whose slug
  is the namespace and file name and must satisfy `is_id_part` (1..=32 bytes of
  `[a-z][a-z0-9_]` starting `[a-z]`) and must not be an engine namespace
  (`crates/crpg-data/src/ir.rs:368-379`; T214 B2, `tasks/T214.md:140-150`) — any failure
  is `NEW_USAGE`, exit 2 (the recipe's detailed messages stay `apply`'s).
- Templates (canonical JSON via `write_document`; values from the recipe defaults and
  T216/T214; wire spellings of the tagged enums are *derived*, the implementer pins the
  bytes from the typed builder as `tests/scaffolding.rs:101-116` does). `<W>` is the
  recipe's key word (`recipes.rs:719-727`, T216 B6): `world`, `area`, `creature`,
  `item`, `prop`, `faction`, `dialogue`, `quest`, `encounter`, `ability`,
  `outcome_table`, `effect`, `ruleset`. Every template: `id`, `slug`, `name =
  "<W>.<slug>.name"`, `_note` absent (fields in canonical key order).

  | kind | besides id/slug/name |
  |---|---|
  | `world` | `areas: []`, `variables: []` (`recipes.rs:741-748`) |
  | `area` | `bounds {min: [0,0,0], max: [1048576,262144,1048576]}` raw (0/16/4/16 m, `recipes.rs:894-907`), `neighbours: []`, `ambience: null` (required-nullable, `document.rs:129-133`) |
  | `faction` | `relations: []` (`recipes.rs:777-783`) |
  | `outcome-table` | `bands: [{min_margin: -9223372036854775808, outcome: success}, {min_margin: 1, outcome: failure}]`, `natural_rules: []` (`recipes.rs:784-799`) |
  | `effect` | `aim: self`, `mod_type: <slug>`, `policy: stack_all`, `modifiers: [{id: --modifier-id, target: roll, op: add, value: 0, priority: 0, name absent}]`, `duration_rounds: 1`, `grants` absent (`recipes.rs:801-819`) |
  | `ability` | as `tasks/T216.md` B4 with `outcome_table: --table`, `dice: "1d1"`, `attribute: "attribute"`, `damage: [{amount: 0, outcome: success}]`, `cost: 1`, `defense: actor_attribute`, `ends_turn: true`, `extra_costs: []`, `requires_target: true`, `allow_self_target: false`; `effect`, `natural_die`, `recovery_ticks`, `repeats_in_real_time`, `bonus_stats`, `range` absent |
  | `encounter` | `ruleset: --rules`, `participants: [{placement: --with, initiative: 0}]`, `respawns`/`engage` absent (`crates/crpg-data/src/combat.rs:774-799`) |
  | `ruleset` | as `tasks/T216.md` B3 with `pools: [{id: --pool-id, max: 1, refresh: {type: on_turn_start}}]`, `abilities: [--ability]`, `package: <slug>`, `stats: [{kind: int, name: health}, {kind: int, name: attribute}]`, `health_stat: "health"`, `attributes: ["attribute"]`, `version: "0.1.0"`; `round_ticks`/`initiative`/`creature_persistence`/`late_join`/`effects_on_exit`/`movement`/`preview` absent |
  | `variable` | `campaign: --campaign`, `variables: []` (`document.rs:509-519`) |
  | `actions` | `namespace: <slug>`, `actions: []`, `checks: []`, `operations: []`, `triggers: []` — exactly `tasks/T214.md:136-139` B1's bytes with this namespace |

- `run_new_campaign(dir, template, slug, name)` builds every file's bytes in memory from
  the embedded template data (T217b; `include_bytes!` in the `PLAN_SCHEMA_JSON` manner,
  `main.rs:1730-1733`), creates `<dir>` and writes the K1 tree (Reading 7); it prints
  nothing and exits 0 on success.

## Behaviour
- **B1 Offered words and refusals.** `crpgc new <word>` is accepted exactly for the 16
  words of Reading 1; every other word (including the four pseudo-kinds) is one
  `NEW_USAGE` line on stderr, exit 2 (`main.rs:427-433`). `crpgc new` with no type is
  `NEW_USAGE`; a `new campaign` grammar fault is `NEW_CAMPAIGN_USAGE` (B7).
- **B2 The five are byte- and grammar-identical.** For identical operands `creature`,
  `item`, `prop`, `dialogue`, `quest` produce the exact pinned bytes and refusals of
  today (`tests/scaffolding.rs:89,101-116,329-359`; `tests/stems_and_props.rs:533`);
  no existing assertion for them changes.
- **B3 Templates.** Each family kind prints the canonical bytes of its Interface table
  row on stdout, nothing on stderr, exit 0. Field values, keys and absent fields are
  exactly as tabulated; ids come only from flags; `name` is `"<W>.<slug>.name"`.
- **B4 Slots and refusals.** Each kind takes exactly the flags of the Interface table:
  missing, duplicated, unlisted or flag-shaped values are `NEW_USAGE`, exit 2 (as today,
  `main.rs:494-527,529-552`); a non-ULID slot value, an invalid slug (or an `actions`
  slug outside the namespace grammar or in `ENGINE_NAMESPACES`), or two equal ULIDs on
  one line are `NEW_USAGE`, exit 2. An `actions` kind takes no `--id` and no ULID flag;
  `variable` takes no `--slug` and no `--id`.
- **B5 Purity and determinism.** Every family kind is a pure function of its operands:
  no file write, no clock, RNG, registry or filesystem lookup (`main.rs:1645-1655`), and
  two identical invocations print identical bytes (`main.rs:5236-5243` extended to all
  15). `new campaign` is the only `new` form that touches the filesystem.
- **B6 Installs and validates.** A template installed in a private campaign round-trips
  `read_document`/`validate` with no finding beyond the ones its own flags create: kinds
  without references (`world`, `area`, `faction`, `outcome-table`, `effect`) validate
  clean like the five do (`tests/scaffolding.rs:329-359`); reference kinds validate clean
  when the referenced documents are scaffolded first (`ability` against its `--table`,
  `encounter` against `--rules` and a creature placement for `--with`, `ruleset` against
  `--ability`, `variable` against a campaign document) and report `dangling_reference`
  when they are not (existing code, `crates/crpg-data/src/validation.rs`; nothing new).
- **B7 `new campaign`.** On a path `<dir>` that does not exist and `--template` in
  {`starter-d6`, `starter-srd`}, the command writes the complete K1 tree of Reading 7
  with fresh, mutually distinct ids, both lock files, and `Campaign.entry` naming the new
  world, the area `start` and the hero placement; `crpgc validate <dir>` then reports no
  error. Refusals: `<dir>` exists (empty or not) is exit 1 with one stderr line
  `crpgc: campaign directory <dir> already exists` (*derived* text) and leaves the
  directory untouched; any grammar fault or unknown `--template` is one
  `NEW_CAMPAIGN_USAGE` line, exit 2; a write failure is exit 1 after the partially
  written tree has been removed (the directory did not exist before), and a failed
  clean-up is named in the stderr line.
- **B8 Drift.** As Reading 8: `crpgc new` accepts exactly the family words of
  `recipes.rs`'s `KINDS` and refuses exactly the four pseudo-kinds; the test fails when
  either side drifts.
- **B9 "Which use `apply`".** The CLI docs (Owns) state: `new` prints one document;
  node/state pseudo-kinds, parent inserts (area into world), companion documents beyond
  one family document, and shared-file appends (`variable`) are `crpgc apply` `create`
  operations over the recipes; `graph`, `triggers`, `ui` await their recipes (F1-21,
  F22). `new campaign` is the one `new` that writes files.

## Tests
All new integration tests in `crates/crpg-cli/tests/new_kinds.rs` and
`crates/crpg-cli/tests/new_campaign.rs` (new files), black-box, temp directories only.
Each B-item above has at least one test named below that fails when the code is wrong.

### Existing tests that change (nothing is weakened)
| Test | Where | Old expectation | New expectation |
|---|---|---|---|
| `new_parser_accepts_all_types_in_either_order` | `src/main.rs:4952` | lists creature/item/dialogue/quest | each of the 15 words parses with its Interface flags, in either flag order; the four pseudo-kinds and `campaign` (without its grammar) are `NEW_USAGE` |
| `new_usage_matrix_reports_one_line_with_exit_2` | `tests/scaffolding.rs:119` | the current matrix | every current case unchanged; add: `new ability` without `--table`, `new actions --id <id>`, `new variable --slug x`, `new effect` without `--modifier-id`, `new encounter` without `--with` — each one `NEW_USAGE` line, exit 2 |
| authorbench tools text | `tools/agents/authorbench/tools-baseline.txt:5-6`, pinned verbatim by `tools/tests/test_authorbench.py:109,608` | "…`<type>` is creature, item, dialogue or quest." | line 5 unchanged; line 6 becomes: `Prints one minimal valid document of that type to standard output. <type> is world, area, creature, item, prop, faction, dialogue, quest, encounter, ability, outcome-table, effect, ruleset, variable or actions. crpgc new campaign <dir> --template <name> --slug <s> --name <text> writes a complete starter campaign into a new directory.` (wording is open question 6; the pin follows the file in the same commit) |

Unchanged and green: the byte pins (`tests/scaffolding.rs:101-116,229-327,396-410`),
`tests/stems_and_props.rs` (`new_prop` `:536`, `:590-602`, `every_generated_stem_and_plan`
`:121` — the 25 stems do not change, `plan_schema_is_exact` `:256`),
`src/main.rs:5184,5719` and the other `new` unit tests, `crpg-edit` and `crpg-data`
suites, every fixture and golden.

### New tests (input → expected)
- **`the_offered_kinds_track_crpg_edit_recipes`** (B1, B8). Input: `include_str!` of
  `crates/crpg-edit/src/intent/recipes.rs`; extract the 19 `KINDS` strings. Expected:
  each family word + minimal flags exits 0; each of `dialogue-line`, `dialogue-choice`,
  `dialogue-end`, `quest-state` exits 2 with `NEW_USAGE`; `campaign` without its grammar
  exits 2. Fails when the recipe list drifts.
- **`new_world_area_faction_outcome_table_effect_match_independently_specified_bytes`**
  (B3). Input: `new world --slug g --id <id(1)>` (and the same for `area`, `faction`,
  `outcome-table`, `effect` with their slots). Expected: exit 0 and stdout exactly the
  canonical bytes of the Interface row, pinned as literal strings like
  `scaffolding.rs:101-116`.
- **`new_ability_encounter_ruleset_variable_actions_match_independently_specified_bytes`**
  (B3). Same shape for the five reference/aggregate kinds, with distinct slot ULIDs.
- **`new_slots_and_refusals_are_per_kind`** (B4). Input matrix: each kind with a missing,
  duplicated or unlisted flag; two equal ULIDs; a bad ULID; `--slug` `My Slug`; `actions`
  slugs `""`, `1game`, `my-game`, `quest` (engine namespace). Expected: one `NEW_USAGE`
  line, exit 2, nothing on stdout.
- **`the_five_templates_are_the_pinned_bytes`** (B2). Input: the existing operands of
  `tests/scaffolding.rs:229-327` and `tests/stems_and_props.rs:536`. Expected: the
  already-pinned strings, unchanged (this test exists; it is named here as B2's cover).
- **`new_family_templates_are_deterministic_and_write_nothing`** (B5). Input: each
  family kind run twice from an empty temp cwd. Expected: the two stdouts are equal and
  the cwd still holds no file.
- **`new_kinds_validate_in_private_campaigns`** (B6). Input: install each template in a
  private campaign as `tests/scaffolding.rs:329-359` does; for `ability`/`encounter`/
  `ruleset`/`variable` scaffold the referenced documents first. Expected: `crpgc
  validate` exits 0 with no error; deleting the referenced document makes it report
  `dangling_reference` at the template's reference pointer.
- **`new_campaign_writes_the_k1_tree`** (B7). Input: `new campaign <tmp>/c --template
  starter-d6 --slug my-game --name "My Game"` on a nonexistent path. Expected: exit 0,
  silent; `<tmp>/c` holds `campaign.json`, one world document, `areas/start/area.json`
  and its placements, a hero creature document, the template's rules/locale/variables
  files, `campaign.lock` and `assets/assets.lock`; `Campaign.entry` names the new world,
  the area and the hero placement; `crpgc validate <tmp>/c` exits 0; every id in the
  tree is a well-formed ULID and all are distinct; a second run into another directory
  shares no id with the first.
- **`new_campaign_refuses_an_existing_directory`** (B7). Input: the same on an existing
  (empty) directory. Expected: exit 1, one stderr line naming `<dir>`, directory
  unchanged (still empty).
- **`new_campaign_grammar_is_usage`** (B7). Input: missing `<dir>` or any of `--template`
  `--slug` `--name`, unknown `--template`, a second positional. Expected: one
  `NEW_CAMPAIGN_USAGE` line, exit 2.
- **`new_campaign_leaves_no_residue_on_write_failure`** (B7). Input: a write failure
  after `<dir>` creation (fault seam or an uncreatable nested path — *derived*, the
  implementer picks a black-box-safe seam). Expected: exit 1, one stderr line, and no
  `<dir>` on disk.
- **`starter_templates_validate_and_play`** (K2; the template deliverable, not the CLI
  code): each of `starter-d6`, `starter-srd` built from `rulesets/` validates and plays
  under `crpgc play` with scripted answers (`docs/adr/0038-authoring-ux.md:360-363`).

## Owns
```
T217a: crates/crpg-cli/src/main.rs
       crates/crpg-cli/tests/new_kinds.rs        (new)
       crates/crpg-cli/tests/scaffolding.rs      (usage-matrix additions only)
       tools/agents/authorbench/tools-baseline.txt
       tools/tests/test_authorbench.py
       crates/crpg-cli/AGENTS.md
       docs/architecture/crpg-cli.md
T217b: crates/crpg-cli/src/main.rs
       crates/crpg-cli/tests/new_campaign.rs     (new)
       templates/                                (only if T217b carries the K2 data)
       crates/crpg-cli/AGENTS.md
       docs/architecture/crpg-cli.md
```
Docs each part updates (signed per the root rule, same commit): T217a —
`docs/architecture/crpg-cli.md`'s `new` section (`:723,750` keep `NEW_USAGE` verbatim;
the section gains the 16-kind table, the slot flags, the "one document; `apply` creates
the rest" paragraph of B9) and `crates/crpg-cli/AGENTS.md`'s `new prop` block
(generalized to the family kinds: explicit identities, no clock/RNG/registry/file
lookup, the drift test named as the guard); T217b — the `new campaign` section (K1
grammar, tree, refusals, exit codes, the fresh-id seam of Reading 9) and one AGENTS.md
invariant: `new campaign` is the only `new` that writes files and it removes its own
partial tree on failure.

## Errors
No new exit bucket: `0` success, `1` domain failure, `2` usage (`crates/crpg-cli/AGENTS.md`
invariant 3 and the "Exit code 2 is usage, not file trouble" trap).

| Condition | Stream | Text | Exit |
|---|---|---|---|
| any family-kind grammar fault (unknown kind or flag, missing/duplicate slot, bad ULID, bad slug, equal ULIDs) | stderr | `crpgc: usage: crpgc new <type> --slug <s> --id <id> [--entry-id <id>]` (exactly `NEW_USAGE`, `main.rs:427-433`) | 2 |
| `new campaign` grammar fault or unknown `--template` | stderr | `crpgc: usage: crpgc new campaign <dir> --template <name> --slug <s> --name <text>` | 2 |
| `<dir>` exists | stderr | `crpgc: campaign directory <dir> already exists` (*derived*) | 1 |
| write failure during `new campaign` | stderr | one line naming the failing path; mentions any unremoved residue | 1 |

## What must not change
- The five kinds' bytes, grammar, refusals and every test that pins them
  (`tests/scaffolding.rs`, `tests/stems_and_props.rs`, `src/main.rs:4952` cases for them).
- `NEW_USAGE`'s string (`main.rs:49`; `tests/scaffolding.rs:89`,
  `tests/stems_and_props.rs:82`, `docs/architecture/crpg-cli.md:723,750`).
- `crpg-edit`, `crpg-data`, `crpg-contracts`, `rust-toolchain.toml`; the plan codec,
  `schemas/plan.schema.json` and the 25 schema stems; `commit.rs` and the absent
  `crpgc apply`; every fixture and golden byte.
- No new dependency (the fresh-id seam must not grow one without the user);
  `crates/crpg-cli/AGENTS.md`'s dependency list is extended only by a justified task
  edit if open question 7 changes.
- No test is weakened or deleted to pass; the changed expectations are named above.

## Definition of done
```
cargo fmt --all
cargo clippy -p crpg-cli --all-targets -- -D warnings
cargo test -p crpg-cli
cargo test --workspace
python tools/lint/deps.py
python tools/lint/determinism.py
python -m unittest discover -s tools/lint -p "test_*.py"
git diff --check
```
T217a runs these; T217b runs them again after its commit. `git diff --name-only <base>`
lists only the part's Owns paths. If any value in this contract disagrees with the code,
stop and report rather than adjust the test.

## Out of scope
- `crpgc apply`, `crpgc help` and `help.rs`/`COMMANDS` (T059d/T059e; Reading 11);
  any `crpg-edit` or `crpg-data` edit, any new dependency.
- `new dialogue-line|dialogue-choice|dialogue-end|quest-state|graph|triggers|ui`
  (Reading 2; F1-21, F22 own the missing recipes); F2's future families.
- Changing the five kinds' output, `--id` semantics or the stdout-one-document contract;
  editor forms/explorer groups (T060/T061); migration.
- Making `new campaign`'s output playable beyond K1's definition (Play/seat work is
  elsewhere).

## Manager edits this contract implies (not made here)
- `tasks/BACKLOG.md` T217 row (status and the T217a/T217b split) and any T103g ordering
  note; `tasks/T059.md:1204-1206` gains "and `crpgc new`'s kind list" to the help text
  when T059e lands.
- `docs/reviews/F1-m6-contract-audit.md:189` (F1-23) is a review record; no edit.
  `docs/adr/0039-crpg-range-and-scope.md:1823` already records the direction; no edit.
- `tasks/DECISIONS-D100.md` needs no edit; if open question 3 goes against D100's
  wording, the decision file is the place, not this contract.

## Open questions for the architect
Each has the options and my pick; **[user]** marks the ones only the user can decide.

1. **[user] The crate edge.** A: new `crpg-cli -> crpg-edit` dependency (one source of
   shape; recipe output is not `new`'s output, so the five change or two shapes remain;
   no API returns one document; `crpg-edit` gains its first consumer). B: no edge, hand
   built templates with the drift test (my pick, Reading 3). C: shared builders moved
   into `crpg-data` (two-crate change; shapes still diverge). The edge is the user's
   call; `tools/lint/deps.py:73` already permits it (no lint change either way).
2. **[user] How the new ULID slots are passed.** A: named flags per field (`--table`,
   `--rules`, `--with`, `--pool-id`, `--ability`, `--modifier-id`, `--campaign`) — my
   pick, self-documenting and it mirrors `create` members. B: one repeatable
   `--entry-id` consumed in a per-kind order (keeps one grammar; the name lies for
   refs). C: fixed placeholder ULIDs in the templates (keeps today's grammar exactly;
   authors must edit mystery ids).
3. **Whether the four node/state pseudo-kinds are offered.** D100 says "document
   family", which excludes them (my pick, Reading 2); F1-23's prose names
   `dialogue-node` and `quest-state`. If the architect reads F1-23 as binding, those two
   need a product (standalone node/state templates print no document family) — I could
   not establish one that fits "one minimal document".
4. **[user] K1's fresh ids and the two lock files.** A: created objects get fresh ids,
   template files (and their locks) are copied byte for byte — my pick (Reading 10).
   B: every id inside the copied files is remapped and both locks are regenerated
   (`make_campaign_lock`, `assets_lock_digest`).
5. **[user] Where the K2 template data lands.** A: T103g lands `templates/starter-d6`
   and `templates/starter-srd` first and T217b consumes them (my pick). B: T217b carries
   the template deliverable (built from `rulesets/`, with K2's validate-and-play test).
   C: `new campaign` leaves this row entirely and joins the K1/templates row (F1-08's
   "New row (K1 + T103g)").
6. **[user] The authorbench baseline wording** for `new` (Tests table): the proposed
   sentence is mine; the file is pinned verbatim (`tools/tests/test_authorbench.py:109`),
   so any rewording is a user-taste choice made once, here.
7. **[user, only if a dependency is wanted] The fresh-id seam.** A: host-layer draw in
   `crpg-cli` over `crpg-core`'s RNG (`crates/crpg-core/src/rng.rs:54`) or a timestamp —
   my pick, no new dependency. B: a ULID/clock crate dependency (needs the user's
   approval; `crates/crpg-cli/AGENTS.md` forbids working around lower-crate gaps with
   dependencies).
8. **The usage surface for `new`.** A: one `NEW_USAGE` line for every family-kind
   grammar fault, `NEW_CAMPAIGN_USAGE` for campaign (my pick; keeps `main.rs:427-433`
   and every pinned line). B: per-kind usage lines naming each kind's flags (more help
   now, more pinned text later, when `crpgc help new` (K2) exists anyway).

## Agent log
- 2026-12-26 (UTC) · opencode-go/mimo-v2.6-pro + T217-draft-b · Wrote blind draft B of
  the T217 contract: settled the 16-word offered set (with the fact pack's missing
  faction row corrected), kept the five kinds byte-identical, specified per-kind
  templates and ULID slots from the recipe defaults, split `new campaign` into its own
  part with its K1 refusals, and marked the crate edge, flag model and K1 id/lock
  readings as the user's decisions.
