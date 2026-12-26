# T214-draft-b — draft contract: create, address and plan `crpg.actions/1`, and let `on` use it (`crpg-edit`, then `crpg-cli`; F1-04, F1-05)

Status: **draft B, blind, not approved.** A Claude architect merges this with draft A into
`tasks/T214.md`. Every claim about current code carries `file:line` re-read at this run's base
`8d4eb078` ("Merge task/T214-facts"; for every file I re-read — `pages.rs`, `recipes.rs`,
`refs.rs`, `schema.rs`, `hints.rs`, `actions.rs`, `ir.rs`, the pinned tests — the fact pack's
`8c9e0899` lines matched). Cites marked **(fp)** come from
`docs/reviews/T214-actions-authoring-facts.md` and were not independently re-read. Where
something is absent I say "not found" and name the search; where I am unsure I say so and repeat
it under "Open questions for the architect", where **(user)** marks what only the user can
decide. Paths without a crate prefix are under `crates/crpg-edit/`.

Notation: `id(n)` is `Ulid::from_u128(n)`; `open()` is the `one_area_one_creature` fixture (id(1)
campaign, id(3) area `start`, id(5) placement `spawn`); `sp(p)` a `SourcePath`, `r(t)` a parsed
`Ref`; `json_bytes(t)` canonicalizes JSON text; the `made`/`create`/`applied`/`refused`/
`commands`/`compiled`/`document`/`compile` helpers are `tests/intent_recipes.rs:44-106`, the
`on`/`trigger`/`death_of`/`fails`/`assert_error`/`node` helpers `tests/intent_pages.rs`
(`tasks/T215.md:11-12`).

## Task
`crpg.actions/1` exists as a data family but has no create recipe, handle/ref kind or plan
support, and an `on` page reads only the built-in vocabulary (F1-04 `docs/reviews/F1-m6-
contract-audit.md:170`, F1-05 `:171`, quoted in fact pack §2; `tasks/BACKLOG.md:514`). An author
must hand-write the package document and cannot write a page that calls a game's own declared
action, check or operation, or that fires on a declared custom trigger. Make `crpg-edit` create
the document, address it from later operations and plans, and read its declarations when
compiling `on`; then let `crpg-cli`'s plan schema accept what the editor now accepts.
`crpg-data` (T189, `tasks/T189.md`) is the authority for the document's shape and validity and
is **not** edited here (F13a is done; ADR-0039 A3.8 `docs/adr/0039-crpg-range-and-scope.md:1231-
1286` (fp) fixes what each layer judges).

## Parts
| Part | Crate | Scope |
|---|---|---|
| T214a | `crpg-edit` | `create actions`, the `actions:<stem>` addressing form, `set`/`add`/`remove` on it, `on` reading declared actions/checks/operations and custom triggers, tests, docs |
| T214b | `crpg-cli` | `schemas/plan.schema.json` widening `op_on.when.trigger`, the pinned rebuild, tests |

Order: T214a then T214b, one commit each. **Build after T215 and T216**: T215 rewrites
`compile_on`'s area branch (`tasks/T215.md:19-28`) and T216 `compile_ruleset`
(`tasks/T216.md:98-106`), both files this row also edits; T215 → T216 → T214 keeps the shared
`crates/crpg-edit/AGENTS.md` and `docs/architecture/crpg-edit.md` appends conflict-free
(`tasks/T215.md:35-39`, `tasks/T216.md:30-33`).

## Readings
1. **Addressing: a new reference form in `crpg-edit`, no data change** (the row's open point).
   The document has no `ObjectKind`, id, slug or name (`crates/crpg-data/src/actions.rs:23-38`;
   `tasks/T189.md:37-44`), so `refs::resolve_ref`'s `(Ulid, ObjectKind)` (`src/intent/refs.rs:42-
   46`) cannot return it. Options: (a) a fixed path, (b) a new addressing form, (c) a
   `crpg-data` change (an id or `ObjectKind`) — (c) is another crate and revisits T189 Reading 1
   ("adding an `ObjectKind` would change the index, introspection and `crpg-edit`'s kind tables
   for no gain"), so it is **not** proposed. Pick **(b)**: `actions:<stem>`, which `Ref::parse`
   already parses as `Ref::Slug { kind: "actions", slug }` (`intent/mod.rs:32-72` (fp); the
   plan schema's `$defs/ref` pattern already accepts it, `crates/crpg-cli/schemas/
   plan.schema.json:496-500`) and which is refused today as `unknown reference kind actions`
   (`refs.rs:93-100`) — no currently *accepted* input changes meaning. It resolves by document
   path `actions/<stem>.json`, never through the index. Alternatives' costs: open question 1.
2. **The stem is the initial namespace.** `create actions` writes `namespace = <stem>`; the
   stem must satisfy `is_short_name` (`recipes.rs:85-94`) **and** `crpg_data::is_id_part`
   (`crates/crpg-data/src/ir.rs:368-379`: 1-32 bytes, first `a-z`, then `a-z`/`0-9`/`_`), so
   the accepted set is 1-32 bytes of `[a-z0-9]` (`my-game` is not a namespace; `my_game` is not
   a short name). A later `set actions:<stem> {"/namespace": …}` may diverge it, and T189 B-1
   then governs every declared id (`actions.rs:145-156` refuses an id outside the namespace at
   read time, so staging refuses the write — Reading 6). No new `CreateOp` member, no plan-codec
   or `op_create` change. See open question 2.
3. **`create actions` draws no id.** Every current recipe draws at least one (`recipes.rs:160-
   181` `draw`); `ActionsDocument` has no id (`actions.rs:23-38`), so the recipe draws none and
   `ids_exhausted` is unreachable for it. `as` is refused with the other unknown members (B7):
   a handle binds a `Ulid` (`recipes.rs:686-698`) and there is none to bind.
4. **"Wrong campaign" is read as "the namespace is already declared".** The brief's phrase
   "already exists, wrong campaign" has no cross-campaign addressing in this crate (a plan runs
   against one staged `CampaignDocument`). I read it as: refuse when another `Document::Actions`
   in the same campaign already declares the namespace, because the result would be
   `duplicate_namespace` (`crates/crpg-data/src/validation.rs:1737-1757` (fp), message
   `namespace {ns} is also declared by {first_path}`). See open question 8.
5. **`on` merges built-ins and declarations per list, first declaration wins.** `if` calls look
   up `page_checks()` plus every declared `checks` signature; `do` calls `page_actions()` plus
   declared `actions` plus declared `operations` (called through `action_signature()`,
   `actions.rs:71-79`; T189 A5 leaves an operation id's kind to `compile`,
   `tasks/T189.md:287-301`). Documents are read in key order and the first declaring an id
   supplies its signature, exactly `validate_runnable`'s rule (`runnable.rs:479-487,560-590`
   (fp); `crpg-data/AGENTS.md` trap "reads only the first document, in key order, of a
   namespace; do not merge"). **A clash with the built-ins is impossible by construction**:
   declared ids are `<namespace>.<name>` in the document's namespace (`actions.rs:145-155`),
   that namespace is not an engine namespace (`actions.rs:105-109`), and `quest.set`/`quest.is`
   live in engine namespace `quest` (`ir.rs:261-263,312-315`). Two documents declaring one id
   share a namespace and are `duplicate_namespace` at `validate`; `on` compiles against the
   first and the receipt carries the finding (invariant 7, `crpg-edit/AGENTS.md`).
6. **Custom triggers.** A declared trigger id compiles to `Trigger::Custom { id }`
   (`crates/crpg-data/src/ir.rs:116-119`); the `when` object takes `trigger` and nothing else (a
   custom trigger has no payload, `tasks/T189.md:66-71` Reading 6). A callable id is not a
   trigger and a trigger id is not callable (`actions.rs:81-92` `declares` covers the three
   signature lists only). **The page will not run yet**: `validate_runnable` keeps reporting
   `unsupported_trigger` while `custom` is outside `EXECUTABLE_SET.triggers`
   (`runnable.rs:495-504` (fp); `ir.rs:304-309`), owner F14/F15 (`tasks/T189.md:80-83`).
   `crpg-data` is unchanged here, so the finding stays; the receipt carries it and nothing
   blocks.
7. **What `crpg-game` compile stage 5 keeps refusing.** It judges pages with
   `PageVocabulary::builtin()` (`crates/crpg-game/src/compile.rs:122` (fp); T194d note
   `tasks/BACKLOG.md:525`), so a page calling a declared id does not compile until F13 lifts it,
   and a call to an operation needs `PAGES_CALL_OPERATIONS` true (A3.8
   `docs/adr/0039-crpg-range-and-scope.md:1237-1243` (fp), false until F0i). `crpg-edit` cannot
   pre-check this: it may not depend on `crpg-game` (`tools/lint/deps.py:64` (fp),
   `docs/adr/0039-crpg-range-and-scope.md:1276-1278` (fp)) and `validate` already accepts
   declared ids (`runnable.rs:560-590` (fp)). This row writes such pages anyway (the row's ask)
   and documents the boundary; open question 4.
8. **Arguments.** `object_ref` resolves a `Ref`, `bool`/`integer`/`unsigned`/`fixed`/`text` go
   through `scalar`, and `list`/`map` stay refused with today's texts
   (`src/intent/pages.rs:280-317`, refusals `:313-314`; F1-12 `docs/reviews/F1-m6-contract-
   audit.md:178`). A declared signature may declare a `list`/`map` parameter; a page still
   cannot supply one, and the refusal is the existing `bad_value` (no text change).
9. **Editing the document.** `set`, `add` and `remove` gain a document-target path beside the
   object path: `EditCommand::SetValue`/`InsertValue`/`RemoveValue` with
   `EditTarget::Document(<actions path>)` already exist as command shapes (T215's tests use
   `SetValue { target: EditTarget::Document(sp("campaign.json")), … }`, `tasks/T215.md:201-203`),
   and the value typing is the same schema walk (`src/intent/schema.rs:327-430` `walk_field`,
   `:513-625` `convert_value`) against `actions.schema.json` (`schema.rs:60`). **Uncertain:**
   `src/intent/fields.rs` and `AddOp`/`RemoveOp`'s member semantics are outside this draft's
   inputs (BRIEF names `recipes.rs`, `refs.rs`, `pages.rs`, `schema.rs`, `hints.rs`); the wire
   members of `add` are `op, what, field, value` with optional `index`
   (`crates/crpg-cli/schemas/plan.schema.json:35-63`) and `remove` is defined at
   `plan.schema.json:380-404`. The Behaviour below is fixed; the implementer maps it onto those
   members. Open question 9.
10. **Staging refuses an invalid document.** `Stager::push` runs `apply_batch` on the copy
    (`recipes.rs:405-415`) and the writer runs the layout/local/index/lock checks
    (`crpg-data/AGENTS.md`, "Writer shares layout/local/index/lock checks"), which include
    `validate_actions_local` (`actions.rs:97-183`, called from `validate_local`,
    `document.rs:643` (fp)). So an edit that would leave the document Malformed (T189 B-1) is
    refused with `OpCode::Edit` and the `Malformed` text, the shape of T216's clashing-id
    refusal (`tasks/T216.md:183-193`). The implementer confirms this on first run.

## Interface
T214a, `src/intent/recipes.rs`: `KINDS` is `[&str; 19]` with `"actions"` appended after
`"variable"` (`:28-47`); `KIND_HINT` (`:50`) becomes
`"create with kind one of: ability, actions, area, creature, dialogue, dialogue-choice, dialogue-end, dialogue-line, effect, encounter, faction, item, outcome-table, prop, quest, quest-state, ruleset, variable, world"`
(alphabetical, as today); `takes` (`:532-549`) gains `"actions" => &["slug", "set"]`; the
dispatch (`:611-626`) gains `"actions" => compile_actions(ctx, create)`. New private
`compile_actions`. `src/intent/refs.rs`: new `pub(crate)` resolver returning `SourcePath` for
`Ref::Slug { kind: "actions", … }`; `resolve_ref` keeps its behaviour for every other input.
`src/intent/fields.rs` (or the op compilers above it): the document-target branch of Reading 9.
`src/intent/pages.rs`: `trigger()` (`:154-252`) gains the declared-custom arm; `compile_on`
(`:439-589`) builds its two signature lists merged (Reading 5); `TRIGGER_HINT` (`:36`) becomes a
function of the declared trigger ids. No new `Op`, `OpCode`, `EditError`, `CreateOp` field,
plan member or public item (the `actions:<stem>` form is existing `Ref::Slug` syntax).

T214b, `crates/crpg-cli/schemas/plan.schema.json`: `op_on.when.trigger` (`:313-317`, enum
`["death","quest_state_change"]`) becomes `{"type": "string"}` — a declared id is open-ended
and the schema cannot know it (`parse_when` already accepts any trigger string,
`plan.rs:765-853` (fp)). `crates/crpg-cli/tests/stems_and_props.rs` `when_trigger()` (`:207-218`)
rebuilds the same. Nothing else: `op_create.kind` is already any string
(`plan.schema.json:97-99` (fp)), `$defs/ref` already accepts `actions:<stem>` (`:496-500`), and
there is no `crpgc` subcommand change (**not found**: no `crpgc edit`, `plan`, `apply` or
`help` exists — search `grep -n '"edit"\|"plan"\|"apply"\|"help"' crates/crpg-cli/src/main.rs`,
fact pack §6).

## Behaviour
"The package document" is `Document::Actions` at `actions/<stem>.json`; "declared" means listed
in an `actions/<stem>.json` document, first document in key order winning per id (Reading 5).

- **B1 Addressing.** In `set`, `add` and `remove`, `what: actions:<stem>` names
  `actions/<stem>.json` when the staged campaign holds `Document::Actions` there; the member
  pointer is document-root-relative (e.g. `/_note`, `/actions`, `/namespace`). The commands are
  the existing ones with `EditTarget::Document(sp("actions/<stem>.json"))`: `set` → `SetValue`,
  `add` → `InsertValue`, `remove` → `RemoveValue` at the pointer. No operation draws an id or
  writes a locale key for this document.
- **B2 Addressing refusals.** `actions:<stem>` with no `Document::Actions` at that path:
  `unknown_ref` at `/ops/<i>/what`, message `no actions document with short name <stem>`, hint
  `create the actions document first, or use a short name that exists`. Every position that
  needs an object identity — `rename`/`delete`/`text`/`place`/`move`/`start`/`connect` `what`,
  `on`'s `area`/`subject`/`quest`/`state`, `create`'s `parent`/`rules`/`from`/`with`/`speaker`/
  `after`/`next`, every call argument of type `object_ref` — keeps today's refusal for
  `actions:<stem>` (`unknown reference kind actions`, `refs.rs:93-100`, or the `bad_reference`
  text `pages.rs:254-261`); only `set`/`add`/`remove` gain the new meaning.
- **B3 Staged validity.** Any `set`/`add`/`remove` (or `create` `set` entry) whose staged result
  violates T189 B-1 (`actions.rs:97-183`) is refused `edit` at `/ops/<i>` with the `Malformed`
  message and `edit: Some(EditError::Rejected { … })` (`recipes.rs:112-123` `edit_error`); the
  document is unchanged. (Reading 10.)
- **B4 `create actions` output.** `create kind actions` with `slug = "mygame"` stages exactly
  one command, `CreateDocument { path: sp("actions/mygame.json"), document:
  Document::Actions(ActionsDocument { note: None, namespace: "mygame", actions: vec![], checks:
  vec![], operations: vec![], triggers: vec![] }) }`, whose canonical bytes are `json_bytes` of
  ```json
  {"actions": [], "checks": [], "namespace": "mygame", "operations": [], "schema": "crpg.actions/1", "triggers": []}
  ```
  (keys sorted; `json_bytes` canonicalizes). No id is drawn (`fresh.next()` is still the
  caller's first id), no locale write happens, `receipt.changes == [PathChange { path:
  actions/mygame.json, kind: Created }]`, `diagnostics == []`, `handles` empty.
- **B5 Slug rule.** `slug` is required. Refused `bad_value` at `/ops/<i>/slug` (a) when it is
  not a short name: message `slug is not a short name: lowercase letters, digits and single
  hyphens`, hint `a slug of lowercase letters, digits and single hyphens` (the standard texts,
  `recipes.rs:648-654`); (b) when it is a short name but not `is_id_part` (contains `-`, or is
  over 32 bytes): message `slug is not a namespace: 1-32 bytes of a-z, 0-9 and _ starting with
  a-z`, hint `create with a slug usable as a package namespace`. Check order: (a), (b).
- **B6 Create refusals and their order.** After B5: (c) `actions/<slug>.json` already in the
  stage: `bad_value` at `/ops/<i>/slug`, message `an actions document with short name <slug>
  already exists`, hint `create with a short name no other actions document uses` (path test as
  `pages.rs:98-103` does it); (d) another `Document::Actions` already declares `namespace =
  <slug>`: `bad_value` at `/ops/<i>/slug`, message `namespace <slug> is already declared by
  <first path in key order>`, hint `create with a short name no other package uses`. Order:
  (a), (b), (c), (d). A refusal draws nothing and leaves the stage unchanged.
- **B7 Members.** `create actions` takes `kind`, `slug`, `set` and nothing else: `as`, `name`,
  `parent`, `rules`, `from`, `with`, `speaker`, `text`, `after`, `next`, `style`, `terminal`,
  `type`, `value` are each `unknown_field` at `/ops/<i>/<member>`, message `create has no member
  <member>`, hint `create with one of its members: kind, slug or set` (`recipes.rs:595-609`).
- **B8 `set` entries, receipt, undo.** `set` entries run after the document is staged, against
  it, failures at `/ops/<i>/set/<escaped key>` plus the path inside the value
  (`recipes.rs:458-478,513-515`); `set {"/_note": "my game"}` writes `_note` as the first key of
  the canonical bytes; `set {"/nope": 1}` is `unknown_field` at `/ops/0/set/~1nope` (message and
  hint are the unchanged schema-walk ones for a `set`, `schema.rs:560-580`). One `apply_ops` is
  one undo entry (`crpg-edit/AGENTS.md` invariant 11); `undo`/`redo` restore the exact bytes.
- **B9 `on` call vocabulary.** `if` accepts `quest.is` and every declared check; `do` accepts
  `quest.set`, every declared action and every declared operation. The call's `call` string is
  matched against those lists in order (built-ins, then documents in key order, lists in
  authored order); the first declaration of an id supplies its `ActionSignature`. Unknown ids
  keep today's refusals and pointers (`pages.rs:330-351`), with hints that enumerate the merged
  list in that order — e.g. with D (below) an unknown `do` call gives `on with a do call of:
  quest.set, mygame.open_door or mygame.pick_lock, or a wait`.
- **B10 Cross-list and clash rules.** An id from another list is refused as unknown: a declared
  check in `do` is `unknown action <id>`, a declared action or operation in `if` is `unknown
  check <id>` (same code, pointer and hint shape as B9). A declared id can never equal a
  built-in (Reading 5); where two documents declare one id, the first in key order wins here and
  `validate` reports `duplicate_namespace` (unchanged, `validation.rs:1737-1757` (fp)). The
  `quest.set`/`quest.is` special cases (`pages.rs:383-425`) run only for those two ids.
- **B11 Arguments.** For a declared signature the argument rules are exactly today's: unknown
  argument `unknown_field` at `<base>/<key>` (`pages.rs:358-372`), missing required argument
  `bad_value` `on needs <name>` (`:373-382`), `object_ref` resolved through `refs::resolve_ref`
  (`:391-426`), scalars through `scalar` (`:280-317`). A `list` or `map` parameter keeps being
  refused with `a page argument cannot be a list` / `… a map` (`:313-314`).
- **B12 Custom triggers.** `when.trigger` accepts `death`, `quest_state_change`, or a declared
  trigger id (Reading 5's document order). A declared trigger builds `Trigger::Custom { id: <the
  declared id> }`; the `when` object then takes `trigger` only — `subject`, `tag`, `any`,
  `quest`, `state` are each `unknown_field` at `/ops/<i>/when/<member>`, message `on has no
  member <member>`, hint `on with one of its members: trigger` (`pages.rs:76-85`
  `foreign_member`). A callable id used as a trigger, an undeclared id, and a trigger id used as
  a call are refused exactly as an unknown trigger/call is (`pages.rs:243-250`, `:330-351`): the
  three lists are separate.
- **B13 Trigger hint.** The unknown-trigger hint lists `death`, `quest_state_change` and the
  declared trigger ids with `join_words` (`hints.rs:9-22`): with no actions document it is
  exactly today's `on with trigger death or quest_state_change` (`pages.rs:36`); with D it is
  `on with trigger death, quest_state_change or mygame.lever_pulled`.
- **B14 Plan round-trip.** A plan holding `create kind actions`, `set what actions:mygame`, and
  an `on` with `when.trigger = "mygame.lever_pulled"` parses and writes unchanged
  (`parse_plan`/`write_plan` need no edit: `create` members are the existing ones and
  `parse_when` accepts any trigger string, `plan.rs:568-653,765-853` (fp)).
- **B15 (T214b) Plan schema.** `crpgc schema plan` prints `schemas/plan.schema.json`
  (`crates/crpg-cli/src/main.rs:1733,1742-1765` (fp)) whose `op_on.when.trigger` is now
  `{"type": "string"}`; the file's line endings stay LF (`crpg-cli/AGENTS.md` trap).

Fixture **D** (`actions/mygame.json`) used by the tests (values, not bytes):
`ActionsDocument { note: None, namespace: "mygame", actions: [ActionSignature {
action_id: "mygame.open_door", parameters: [ActionParameter { name: "door", value_type:
ObjectRef, required: true }] }], checks: [ActionSignature { action_id: "mygame.is_open",
parameters: [] }, ActionSignature { action_id: "mygame.has_all", parameters: [ActionParameter {
name: "items", value_type: List, required: true }] }], operations: [OperationSignature {
action_id: "mygame.pick_lock", target: Optional, parameters: [] }], triggers: [
TriggerDeclaration { trigger_id: "mygame.lever_pulled" }] }`.

## Tests
### Existing tests and fixtures whose expectations change
Nothing is weakened; each old assertion is replaced by the stronger one. Searches run for other
sites: `grep -rn "create with kind one of\|unknown kind\|unknown reference kind" crates/crpg-edit`
(only the rows below pin the changed strings), `grep -rn "actions" crates/crpg-edit/tests` (no
test touches the family), `grep -rn "death\|quest_state_change" crates/crpg-cli/tests/
stems_and_props.rs` (one site).

| Test | File:line | Old expectation | New expectation |
|---|---|---|---|
| `creature` (the "An unknown kind" block) | `crates/crpg-edit/tests/intent_recipes.rs:362-370` | hint `create with kind one of: ability, area, creature, …, variable, world` (18 kinds) | same assertion with the 19-kind string from the Interface (`… ability, actions, area, creature, … variable, world`); message `unknown kind dragon`, code and pointer unchanged |
| `when_trigger` (used by `plan_schema_is_exact`, `:253`) | `crates/crpg-cli/tests/stems_and_props.rs:207-218` | `"trigger": {"enum": ["death", "quest_state_change"], "type": "string"}` | `"trigger": {"type": "string"}` (the helper rebuilds `plan.schema.json` `op_on.when.trigger`, `:313-317`, which changes in the same commit) |

Unchanged and expected green: `page_refusals`'s unknown-trigger block
(`crates/crpg-edit/tests/intent_pages.rs:870-878`) — no actions document in the fixture, so B13's
hint is today's string; every other `intent_pages.rs`, `intent_recipes.rs`, `plan_codec.rs` and
`intent_fields.rs` test (incl. `intent_fields.rs:479` `unknown reference kind dragon`);
`stems_and_props.rs` `every_generated_stem_and_plan` (`:121`, still 25 schemas),
`plan_schema_line_endings` (`:515`), `new_prop` (`:533`); all `crpg-data` tests and every
fixture, golden and snapshot (no `crpg.actions` document ships — fact pack §7: the
`grep -rln "crpg.actions" campaigns rulesets crates/crpg-testkit/goldens` search is empty).

### New tests
Named functions with input and expected result; each Behaviour has one that fails if the code is
wrong. `pkg()` is a new helper in both intent test files: `open()` plus
`doc.apply(EditCommand::CreateDocument { path: sp("actions/mygame.json"), document:
Document::Actions(D) })`; `call(id, args)` builds a `PageCall`.

`tests/intent_recipes.rs`:
- **`create_actions_writes_the_empty_package`** (B4). Input: `open()`, op `made("actions",
  None, Some("mygame"))`, `fresh(100)`. Expected: `commands` is exactly `[CreateDocument { path:
  sp("actions/mygame.json"), document: Document::Actions(ActionsDocument { note: None,
  namespace: "mygame", actions: [], checks: [], operations: [], triggers: [] }) }]`; after
  `applied`, the created paths are exactly `["actions/mygame.json"]`, the file bytes equal
  `json_bytes(<B4 text>)`, `diagnostics == []`, `handles` empty, and with
  `compile(&open(), &ops, &mut fresh)` the iterator still yields `Some(id(100))`.
- **`create_actions_slug_rules`** (B5). slug `my-game` → `refused`, `BadValue`, `/ops/0/slug`,
  `slug is not a short name: lowercase letters, digits and single hyphens`; slug `my_game` and
  slug 33×`a` → `BadValue`, `/ops/0/slug`, `slug is not a namespace: 1-32 bytes of a-z, 0-9 and _
  starting with a-z` with hint `create with a slug usable as a package namespace`; slug
  `mygame` compiles.
- **`create_actions_refusals`** (B6, B7). (a) after one applied create of `mygame`, a second is
  `BadValue`, `/ops/0/slug`, `an actions document with short name mygame already exists`; (b) on
  a document holding `actions/other.json` = D, `create actions slug mygame` is `BadValue`,
  `/ops/0/slug`, `namespace mygame is already declared by actions/other.json`; (c) no slug is
  `BadValue`, `/ops/0/slug`, `create needs slug` (`recipes.rs:933-940`); (d)
  `made("actions", Some("a"), Some("mygame"))` is `UnknownField`, `/ops/0/as`, `create has no
  member as`, hint `create with one of its members: kind, slug or set`; (e) `name` given is
  `UnknownField`, `/ops/0/name`. In (a)-(c) the snapshot is unchanged and no id is drawn.
- **`create_actions_set_entries`** (B8). `made("actions", None, Some("mygame"))` with `set
  {"/_note": Text("my game")}`: the file equals `json_bytes` of the B4 text with
  `"_note": "my game"` as its first key. With `set {"/nope": Integer(1)}`: `refused`,
  `UnknownField`, `/ops/0/set/~1nope`. On a clone: `undo_depth() == 1`, `undo()` gives
  `canonical_files() == &before`, `redo()` gives `== &after`.
- **`actions_are_addressable_by_stem`** (B1). Input: `pkg()`, op `Op::Set(SetOp { what:
  r("actions:mygame"), field: "/_note", value: Text("x") })`. Expected: `commands` is exactly
  `[SetValue { target: EditTarget::Document(sp("actions/mygame.json")), pointer: "/_note",
  value: quoted("x") }]`; after apply the document has `_note == "x"`. Then `add` (`op_add`
  members, `plan.schema.json:35-63`) with `field: "/actions"` and the `mygame.open_door`
  signature value appends one entry, and `remove` at the same pointer takes it out again,
  leaving the canonical bytes exactly as before (add/remove member spelling follows
  `AddOp`/`RemoveOp`; open question 9).
- **`actions_editing_refusals`** (B2, B3). (a) `set` on `r("actions:nope")` is `UnknownRef`,
  `/ops/0/what`, `no actions document with short name nope`, hint `create the actions document
  first, or use a short name that exists`; (b) `Op::Rename { what: r("actions:mygame"), … }` is
  refused as today (no message change); (c) `set` on `actions:mygame` with `field:
  "/actions/0/action_id"` and value `Text("other.x")` on a document whose `/namespace` is
  `mygame` (after the `add` above) is `OpCode::Edit` with `edit: Some(EditError::Rejected { … })`
  naming the T189 B-1 message `declared id "other.x" is not in namespace "mygame"`
  (`actions.rs:151-155`), and the document is unchanged.

`tests/intent_pages.rs` (all on `pkg()` unless said; `fresh(100)`):
- **`on_if_calls_a_declared_check`** (B9). `on(death_of("placement:spawn"),
  [call("mygame.is_open", {})], [PageStep::Wait(1)])`: compiles; the page's first node is
  `Node { id: id(101), body: NodeBody::Check { call: ActionCall { action_id: "mygame.is_open",
  args: {} } } }`.
- **`on_do_calls_a_declared_action_and_operation`** (B9). `do: [call("mygame.open_door", {door:
  "placement:spawn"}), call("mygame.pick_lock", {})]`: compiles; the two action nodes hold
  `ActionCall { action_id: "mygame.open_door", args: {door: DataValue::ObjectRef(id(5))} }` and
  `ActionCall { action_id: "mygame.pick_lock", args: {} }` (the operation is accepted — open
  question 4).
- **`on_call_lists_are_separate`** (B10). `do: [call("mygame.is_open", {})]` is `UnknownKind`,
  `/ops/0/do/0/call`, `unknown action mygame.is_open`, hint `on with a do call of: quest.set,
  mygame.open_door or mygame.pick_lock, or a wait`; `if: [call("mygame.open_door", …)]` is
  `UnknownKind`, `/ops/0/if/0/call`, `unknown check mygame.open_door`, hint `on with an if call
  of: quest.is, mygame.is_open or mygame.has_all`. On `open()` without `pkg()` the same hints
  name the built-ins only.
- **`on_declared_arguments`** (B11). `if: [call("mygame.has_all", {items: <list>})]` is
  `BadValue`, `/ops/0/if/0/items`, `a page argument cannot be a list`; `do:
  [call("mygame.open_door", {})]` is `BadValue`, `/ops/0/do/0/door`, `on needs door`, hint `on
  with door, a reference such as @name, <kind>:<slug> or an id`.
- **`on_with_a_declared_custom_trigger`** (B12). `on(trigger("mygame.lever_pulled"), [],
  [wait])`: compiles; the page entry is `Trigger::Custom { id: "mygame.lever_pulled".to_owned()
  }`; with `subject` or `quest` given in `when`, the refusal is `UnknownField`,
  `/ops/0/when/subject` (resp. `/quest`), `on has no member subject`, hint `on with one of its
  members: trigger`.
- **`on_trigger_refusals_and_hint`** (B12, B13). Trigger `mygame.open_door` (a declared action)
  and `mygame.lever` (undeclared) are each `UnknownKind`, `/ops/0/when/trigger`, `unknown
  trigger <id>`, hint `on with trigger death, quest_state_change or mygame.lever_pulled`; on
  `open()` the same call gives the unchanged hint `on with trigger death or quest_state_change`
  (the assertion `page_refusals:870-878` already holds).
- **`the_first_actions_document_wins_for_an_id`** (B10). `pkg()` plus `actions/a.json` = D and
  `actions/b.json` = D with `mygame.is_open` given one parameter `x`: a call
  `call("mygame.is_open", {x: Integer(1)})` is refused `UnknownField`, `/ops/0/if/0/x` (a.json's
  signature wins), and `crpg_data::validate` on the applied document contains
  `duplicate_namespace` at `actions/b.json` `/namespace` (unchanged code).

`tests/plan_codec.rs`:
- **`the_actions_create_and_refs_round_trip`** (B14). A plan of `[Create(made("actions", None,
  Some("mygame"))), Set(SetOp { what: r("actions:mygame"), field: "/_note", value: Text("x") }),
  On(on(trigger("mygame.lever_pulled"), [], [wait]))]`: `write_plan` → `parse_plan` → equal
  ops, and `write_plan` of the reparsed plan equals the first bytes.

`crates/crpg-cli/tests/stems_and_props.rs`:
- **`plan_schema_is_exact`** (B15, changed above): with `when_trigger()` rebuilt, the exact
  comparison still passes against the edited `plan.schema.json`; `crpgc schema plan` exit 0 and
  printed bytes equal the file (existing assertions unchanged).

## Owns
```
T214a: crates/crpg-edit/src/intent/recipes.rs
       crates/crpg-edit/src/intent/refs.rs
       crates/crpg-edit/src/intent/pages.rs
       crates/crpg-edit/src/intent/fields.rs      (only if Reading 9's branch lands there)
       crates/crpg-edit/tests/intent_recipes.rs
       crates/crpg-edit/tests/intent_pages.rs
       crates/crpg-edit/tests/plan_codec.rs
       crates/crpg-edit/AGENTS.md
       docs/architecture/crpg-edit.md
T214b: crates/crpg-cli/schemas/plan.schema.json
       crates/crpg-cli/tests/stems_and_props.rs
       crates/crpg-cli/AGENTS.md
       docs/architecture/crpg-cli.md
```
Docs this task updates (signed per the root rule, same commit):
- `docs/architecture/crpg-edit.md`: the `create` kind table gains `actions` (one document, no id, no locale write); the `on` vocabulary paragraph gains the declared lists and the custom trigger; the addressing paragraph gains `actions:<stem>`.
- `crates/crpg-edit/AGENTS.md`: the `create` recipe trap (`:140-148`) gains "the actions recipe draws no id and binds no handle"; the `on` trap (`:150-154`) gains "calls come from `page_actions()`/`page_checks()` and the campaign's `crpg.actions/1` declarations; custom trigger ids compile to `Trigger::Custom` and do not run until F14/F15"; one log line.
- `crpg-cli/AGENTS.md` and `docs/architecture/crpg-cli.md`: one sentence that `op_on.when.trigger` is an open string because a declared trigger id is open-ended; one log line.

## Errors
No new `OpCode` or `EditError`; every row reuses the closed set (`intent/mod.rs:390-421` (fp)).

| Condition | Code | Pointer | Message | Hint |
|---|---|---|---|---|
| `create actions` without `slug` | `bad_value` | `/ops/<i>/slug` | `create needs slug` | `create with slug, the package's short name` |
| slug not a short name | `bad_value` | `/ops/<i>/slug` | `slug is not a short name: lowercase letters, digits and single hyphens` | `a slug of lowercase letters, digits and single hyphens` |
| slug not `is_id_part` | `bad_value` | `/ops/<i>/slug` | `slug is not a namespace: 1-32 bytes of a-z, 0-9 and _ starting with a-z` | `create with a slug usable as a package namespace` |
| `actions/<slug>.json` exists | `bad_value` | `/ops/<i>/slug` | `an actions document with short name <slug> already exists` | `create with a short name no other actions document uses` |
| namespace already declared | `bad_value` | `/ops/<i>/slug` | `namespace <slug> is already declared by <path>` | `create with a short name no other package uses` |
| `as`/`name`/other member on `create actions` | `unknown_field` | `/ops/<i>/<member>` | `create has no member <member>` | `create with one of its members: kind, slug or set` |
| `set`/`add`/`remove` on an unknown stem | `unknown_ref` | `/ops/<i>/what` | `no actions document with short name <stem>` | `create the actions document first, or use a short name that exists` |
| staged document violates T189 B-1 | `edit` | `/ops/<i>` | the `Malformed` text of `actions.rs:97-183` | `set the field the message names to a value of its type, or remove it` |
| `set` entry names no field | `unknown_field` | `/ops/<i>/set/<escaped key>` | schema-walk text (unchanged) | schema-walk hint (unchanged) |
| unknown call, custom trigger, cross-list use | `unknown_kind` | `/ops/<i>/if\|do/<j>/call`, `/ops/<i>/when/trigger` | `unknown check <id>` / `unknown action <id>` / `unknown trigger <id>` | the merged lists (B9, B13) |
| `when` member beside a custom trigger | `unknown_field` | `/ops/<i>/when/<member>` | `on has no member <member>` | `on with one of its members: trigger` |

## What must not change
- `crpg-data` in every respect: `ActionsDocument` and T189 B-1's rules and messages, layout
  family `actions/`, the registry, `schemas/actions.schema.json`, `validate_runnable`'s
  `unknown_action` and `unsupported_trigger`, `EXECUTABLE_SET`, `page_actions`/`page_checks`
  (`ir.rs:277-287`), `PAGES_CALL_OPERATIONS`. Likewise `crpg-game` (stage 5 keeps
  `PageVocabulary::builtin()`), `crpg-script`, `crpg-contracts`, `rust-toolchain.toml`.
- The thirteen `OP_NAMES`, `Op`, `OnOp`, `PageTrigger`, `OpCode`, `EditError`, `Ref::parse` and
  every plan member; `op_create` and every other plan-schema node; the 25-schema and 25-stem
  counts; every fixture, golden and snapshot byte.
- Every other `create` recipe, `compile_on`'s node/edge/id shapes (`pages.rs:484-530`), the
  `quest.set`/`quest.is` special cases (`:383-425`), the `scalar` texts incl. the list/map
  refusals, and every refusal row above that says "unchanged".
- No dependency, `Cargo.lock`, lint or CI edit; no `HashMap`/`HashSet`, floats, I/O, clock or
  entropy in `crpg-edit`; caller-supplied ids only. No test is weakened: the two changed
  assertions are named with their replacements.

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
`git diff --name-only <base>` lists only the Owns paths. If any value in this contract
disagrees with the code, stop and report rather than adjust the test.

## Out of scope
- Any `crpg-data` edit (an id, `ObjectKind` or index entry for the document — open question 1
  option (c)); migration; forms and explorer groups (T060/T061, F1-04's "group/form").
- F13's host build writing the document, F14/F15 running custom triggers and checking a
  trigger's id is declared, F0j-2/F0i lifting compile stage 5 and `PAGES_CALL_OPERATIONS`
  (Reading 7 names what stays refused).
- `crpgc new actions` (open question 6), `crpgc apply`/`help` (T059d/e), templates (T103g).
- `list`/`map` page arguments (F1-12), `delete`/`rename`/`text` on actions documents (B2), any
  new `OpCode`.

## Manager edits this contract implies (not made here)
- `tasks/T103.md:853-857` (the `create` kind list and B-E1/B-E2 `:947-965`): add `actions` and the declared-vocabulary rules; its test text (`:1542-1549` style) gains the new recipe.
- `tasks/T059.md:429-431` (plan `on` schema) and `:583-597` (plan kinds): the trigger is an open string; `create` accepts `actions`. `tasks/BACKLOG.md:514` status when merged.
- ADR-0039 X5 (`:360-367` (fp)): a dated note that the editor now writes and reads `crpg.actions/1`; F1-04/F1-05 in `docs/reviews/F1-m6-contract-audit.md:170-171` are review records and need no edit.

## Open questions for the architect
1. **(user) The addressing form.** (a) `actions:<stem>` as `Ref::Slug` syntax (my pick; no wire
   change, refused today so no accepted input changes); (b) a fixed path spelled
   `path:actions/<stem>.json` (a new `Ref` variant — public type change and `$defs/ref` work);
   (c) a `crpg-data` change giving the document an id or `ObjectKind` (a separate part in
   another crate; T189 Reading 1 decided against it). Author-facing syntax: confirm (a).
2. **(user) Where the namespace comes from.** (a) The stem is the initial namespace, `set
   /namespace` to diverge (my pick; zero wire change); (b) a new optional `namespace` member on
   `create` — costs a `CreateOp` public field, `parse_plan`/`write_plan` arms and an `op_create`
   property plus its pin; (c) translate `-` to `_` (rejected: `actions/my-game.json` declaring
   `my_game` surprises at every id). (a) and (b) are both defensible.
3. **`on`'s call lists.** Per-list lookup (my pick, B10) versus "any declared id in either slot",
   which mirrors `validate_runnable`'s leniency (T189 A5 leaves the kind to `compile`) but lets
   an action id sit in `if` at authoring time. I pick per-list because the lists are known here.
4. **(user) Operation ids in `do` now.** Accept them (my pick, F1-05's "actions, checks and
   operations") and let compile stage 5 refuse until F13/F0i (Reading 7), or refuse them in the
   editor until then. Accepting means an authored page may sit uncompilable for a while.
5. **(user) Custom triggers in `on` now.** Accept declared trigger ids and write
   `Trigger::Custom` (my pick) although `validate_runnable` reports `unsupported_trigger` until
   F14/F15, or defer trigger support to F14's row so no authored page carries a finding. F1-05
   asks for it; the finding is a real authoring cost.
6. **(user) `crpgc new actions`.** Nothing in this row (my pick): `crpgc new` requires `--id`
   (`crates/crpg-cli/src/main.rs:49,541-545` (fp)) and the document has none; T217 owns `new`.
   Alternatively a `--namespace`-style flag here.
7. **The unknown-trigger hint.** Dynamic, listing declared ids (my pick, B13 — keeps
   `intent_pages.rs:870-878` byte-for-byte), or a constant `on with trigger death,
   quest_state_change or a declared custom trigger id`, which changes that test's hint line.
8. **The brief's "wrong campaign".** I read it as Reading 4's namespace-already-declared refusal.
   If it means something else, say so — I found no cross-campaign notion in `crpg-edit` (search:
   `grep -rn "campaign" crates/crpg-edit/src/intent` shows only the staged campaign).
9. **Not established here (implementer confirms, or the architect re-scopes).**
   `src/intent/fields.rs` and `intent/mod.rs` `AddOp`/`RemoveOp` semantics were outside this
   draft's inputs; B1/B8 fix the behaviour and the tests fix the outcomes, but the mapping onto
   `fields::compile_op`, the exact `add`/`remove` member usage, whether the `set` document-target
   branch lives in `fields.rs` or in the op compilers, and Reading 10's writer-check assumption
   are handed over, not verified.

## Agent log
- 2026-12-26 (UTC) · opencode-go/mimo-v2.6-pro + T214-draft-b · Wrote blind draft B of the T214 contract from the fact pack, the F1-04/F1-05 audit rows and the T215/T216 form: a new `actions:<stem>` addressing form (no data change), a stem-is-namespace `create actions` that draws no id, `on` merging built-ins with declared actions/checks/operations and custom triggers, the compile-stage-5/`unsupported_trigger` boundary spelled out, and every pinned expectation named with its replacement.
