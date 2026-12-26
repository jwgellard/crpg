# T214 contract draft A — author and use `crpg.actions/1` from `crpg-edit`

Status: **DRAFT (blind, draft A)** for the architect to merge with draft B.
Base: `8c9e0899c9414b96723169a36bd03d020c221898` (fact pack header,
`docs/reviews/T214-actions-authoring-facts.md:5`). Sources: that fact pack,
`docs/reviews/F1-m6-contract-audit.md:170-171`, `docs/adr/0039-crpg-range-and-scope.md:355-372,1231-1286,1804`,
`tasks/T189.md`, `crates/crpg-data/src/actions.rs`, `crates/crpg-edit/src/intent/{recipes,refs,pages,schema,hints,mod}.rs`,
`tasks/T215.md`, `tasks/T216.md`. Nothing in this file is code or an edit to `tasks/` or an ADR.

## 1. Goal and parts

Make the `crpg.actions/1` document that T189 added to `crpg-data` reachable from the
operation layer: an author can create it, address it, and edit it in a plan (F1-04,
`docs/reviews/F1-m6-contract-audit.md:170`); and an `on` page can call the actions, checks,
operations and custom trigger ids that a campaign's actions documents declare alongside the
built-in vocabulary (F1-05, `:171`). One crate per part, in this order:

| Part | Crate | Scope | S-set |
|---|---|---|---|
| T214a | `crpg-edit` | `create actions` recipe, `actions:<namespace>` addressing, `set`/`add`/`remove` on the document, `on` vocabulary from loaded actions documents, plan `namespace` member, tests, `crates/crpg-edit/AGENTS.md`, `docs/architecture/crpg-edit.md` | no (no schema file, no public wire tag) |
| T214b | `crpg-cli` | `crates/crpg-cli/schemas/plan.schema.json` `op_create.namespace`, `crates/crpg-cli/tests/stems_and_props.rs` exact plan-schema table; no new subcommand | no |

Order against T215 and T216 (both `crpg-edit`): T215 edits `pages.rs`/`intent_pages.rs` and
T216 edits `recipes.rs`/`intent_recipes.rs`; T214a touches both, and all three append to
`crates/crpg-edit/AGENTS.md` and `docs/architecture/crpg-edit.md` (T215 order note
`tasks/T215.md:35-39`; T216 `tasks/T216.md:30-33`). Build T215, then T216, then T214a, then T214b.
Out of scope: any `crpg-data` change (T189 is the authority for the shape and validation,
`tasks/T189.md:1-28`); `crpg-game` stage 5 (F13/F0i); F1-12 `List`/`Map` argument conversion
(`docs/reviews/F1-m6-contract-audit.md:178`); `crpgc new actions` (T217, `tasks/T216.md:26`);
`crpgc apply`/`help` (T059d/e); T060/T061 explorer/form; migration of existing files.

## 2. Readings (decisions this draft makes)

1. **Addressing is a new reference spelling in `crpg-edit`: `actions:<namespace>`.**
   An actions document has no `ObjectKind`, `id`, `slug` or `name` (`tasks/T189.md:37-44`;
   `crates/crpg-data/src/actions.rs:23-38`), so `Ref::Id`/`Ref::Handle`/`ObjectKind::Slug`
   cannot reach it (`crates/crpg-edit/src/intent/refs.rs:42-143`; `ObjectKind` has the 19
   identified kinds only, `crates/crpg-data/src/loader.rs:102-141`). `Ref::parse` already
   splits any `text` containing `:` into `Ref::Slug { kind, slug }`
   (`crates/crpg-edit/src/intent/mod.rs:54-63`), so `actions:mygame` needs **no `Ref` change
   and no plan parse change**; `refs.rs` recognizes the reserved kind word `actions` before
   `ObjectKind::from_word` (`:91-110`), resolves it against the campaign's `Document::Actions`
   documents by their `namespace` field, and returns an internal target (an enum with an
   object arm `(Ulid, ObjectKind)` and an actions arm `SourcePath`). `resolve_ref` is
   `pub(crate)` (`refs.rs:42-46`); no public type changes except `CreateOp.namespace`
   (Reading 2). Precedence for an id/slug ref is unchanged. A data change (`ObjectKind::Actions`
   with `id`/`slug`) would be another crate and is rejected: T189 Reading 1 chose no
   `ObjectKind` on purpose (`tasks/T189.md:37-44`). A fixed path form (`path:actions/x.json`)
   is rejected because the path stem is arbitrary (`tasks/T189.md` layout only requires
   `actions/<stem>.json`, fact pack §3) while the namespace is the document's identity and is
   unique per campaign (`duplicate_namespace`, `tasks/T189.md:187-189`).
2. **`create actions` takes a new `namespace` member and writes an empty document at
   `actions/<namespace>.json`.** `ActionsDocument.namespace` is a required field
   (`crates/crpg-data/src/actions.rs:28`) with the A1.1 grammar `1..=32` bytes of
   `a-z0-9_` starting with `a-z`, not an engine namespace (`actions.rs:100-109`;
   `crates/crpg-data/src/ir.rs:368-379`); a short-name slug cannot carry `_`
   (`recipes.rs:83-94`) and no existing `CreateOp` member holds a namespace
   (`crates/crpg-edit/src/intent/mod.rs:143-178`), so `CreateOp.namespace: Option<String>`
   is added, with plan member `namespace`. `<namespace>` is DNS-safe (`a-z0-9_`), so
   `actions/<namespace>.json` is a valid `SourcePath` (`crates/crpg-data/src/types.rs:51-68`).
   The document is created with all four lists empty and `_note` absent, which passes T189's
   read-time rules (`actions.rs:97-183`); `set` entries fill it, as for every recipe
   (`recipes.rs:458-493`). No id is drawn (the document has none), no locale text is written
   (no locale key: `actions.rs:23-38`), and no handle is bound (`Compiled.handles` is
   `BTreeMap<String, Ulid>`, `intent/mod.rs:374-377`, and there is no ULID). `as` is not a
   member of the kind (`takes`, `recipes.rs:531-550`) and is refused `unknown_field`.
3. **`on` reads declarations from the campaign's loaded actions documents, first document
   per namespace in key order.** `compile_on` already has the staged campaign
   (`ctx.stage.campaign()`, `pages.rs:439-482`); no new dependency is needed. The merge rule
   matches T189 B-4 and `validate_runnable`: iterate `campaign.documents` (a `BTreeMap` by
   path) and keep the first `Document::Actions` per `namespace`
   (`crates/crpg-data/src/runnable.rs:479-487`; `tasks/T189.md:190-193,287-301`). Vocabulary
   order, first match wins (`pages.rs:330-332`): built-ins first (`page_actions()` /
   `page_checks()`, `crates/crpg-data/src/ir.rs:279-287`), then each retained document in key
   order. `if` gets `page_checks()` + each document's `checks`; `do` gets `page_actions()` +
   each document's `actions` + each document's `operations` (via
   `OperationSignature::action_signature`, `actions.rs:71-79`). Built-in ids are in engine
   namespaces (`ir.rs:312-315`) and declared ids must be in the document's non-engine
   namespace (`actions.rs:105-109,151-155`), so a built-in and a declared id cannot collide.
   An id declared in the wrong list (a check id in `do`, an action/operation id in `if`, a
   trigger id as a call) is not in the passed signature list and is refused as today. The
   operation target rule (`OperationTarget`, `actions.rs:51-61`) is not used by pages (a page
   call has no target header, `crates/crpg-data/src/ir.rs:230-236`).
4. **Custom triggers come from each retained document's `triggers` list.** `when.trigger`
   equal to a declared `trigger_id` builds `Trigger::Custom { id }`
   (`crates/crpg-data/src/ir.rs:116`), and takes no other `when` member (`foreign_member`
   with known list `["trigger"]`, `pages.rs:76-85`). `crpg-data`'s `validate` does not reject
   `Trigger::Custom` (`validation.rs:2357-2464` checks page calls and ports only);
   `validate_runnable` still reports `unsupported_trigger` (`runnable.rs:495-504`; T189
   Reading 8 `tasks/T189.md:80-83`) until F14/F15, which is expected and tested.
5. **Argument types are unchanged: `List`/`Map` stay refused.** `scalar` refuses
   `ValueType::List`/`Map` with `bad_value` (`pages.rs:277-316`, matching F1-12
   `docs/reviews/F1-m6-contract-audit.md:178`). A declared signature with a `List`/`Map`
   parameter is accepted in the actions document (T189 stores any `ValueType`,
   `crates/crpg-data/src/ir.rs:249-258`) and in `on`'s vocabulary; supplying a value for that
   parameter is refused with the existing message, and omitting a required one with the
   existing `on needs <name>` and `describe` hint (`pages.rs:263-275,373-381`). F1-12 owns
   conversion.
6. **Compile stage 5 is out of reach and stays as it is.** `crpg-edit` may not depend on
   `crpg-game` (`tools/lint/deps.py:64`; ADR-0039 `:1276-1278`), so `on` cannot call
   `crpg-game::compile`; `crpg-game` stage 5 passes `PageVocabulary::builtin()`
   (`crates/crpg-game/src/compile.rs:122`) and `PAGES_CALL_OPERATIONS` is `false`
   (ADR-0039 `:1237-1243`; fact pack §5). So a page written here that calls a declared
   action/check/operation or uses a custom trigger passes `crpg-edit::compile`,
   `crpg_data::validate` and `validate_runnable`'s `unknown_action` (it reads declarations,
   `runnable.rs:560-589`) but is still refused by `crpg-game` stage 5 and warned
   `unsupported_trigger` for a custom trigger until F13/F0i/F14/F15. No `crpg-game` or
   `crpg-data` edit is in this row; the stage-5 lift is F13's (Manager edits).
7. **`crpg-cli` exposes no new command in this row.** The CLI's 11 subcommands have no
   `edit`/`plan`/`apply`/`help` (fact pack §6, `crates/crpg-cli/src/main.rs:112-162,263-279`);
   `crpgc schema actions` already exists from T189c (`main.rs:587`; `stems_and_props.rs:109-118`);
   `crpgc validate` already reads actions documents (T189). The only CLI change is the
   checked-in `plan.schema.json` for the new `create.namespace` member (T214b) and its exact
   test. `crpgc new actions` and other `new` kinds are T217 (`tasks/T216.md:26`).

## 3. Interface

### T214a — `crpg-edit`
- `src/intent/mod.rs`: `CreateOp` gains `pub namespace: Option<String>` (after `name`, documented
  "The actions document's namespace (plan `namespace`).").
- `src/plan.rs`: `parse_create` `KNOWN` gains `"namespace"`; `string_member(op, map, "namespace",
  false, "create")?`; `write_op` `Op::Create` writes `put_text(&mut map, "namespace",
  &create.namespace)` (after `name`, before `parent`; key order is sorted by the canonical
  writer anyway).
- `src/intent/recipes.rs`: `KINDS: [&str; 19]` with `"actions"` added; `KIND_HINT` updated
  (`:49-50`); `takes("actions") => &["namespace", "set"]`; `present` notes `namespace`;
  `compile_create` dispatches `"actions" => compile_actions(ctx, create)`. `compile_actions`
  validates `namespace` (B2/B3), builds the empty `ActionsDocument`, calls
  `Stager::create_document` at `actions/<namespace>.json`, then runs each `set` entry as a
  synthetic `SetOp` whose `what` is `actions:<namespace>` against the staged copy and rewrites
  its failure pointer with `set_pointer` (`recipes.rs:516-527`) to
  `/ops/<i>/set/<escape(key)>…`. No locale write, no `draw`, no handles.
- `src/intent/refs.rs`: private `enum Target { Object(Ulid, ObjectKind), Actions(SourcePath) }`
  returned by `resolve_ref`; `Ref::Slug { kind, slug }` with normalized kind `"actions"`
  resolves to `Target::Actions` of the first `Document::Actions` in key order whose
  `namespace == slug` (B1); other kinds unchanged. `resolve_ref_leaf` and `resolve_kind`
  treat `Target::Actions` as kind word `"actions"` for `wrong_ref_kind` (an actions ref is
  never a valid `x-ref-kinds` leaf or object kind).
- `src/intent/fields.rs`: `set`, `add`, `remove` accept `Target::Actions(path)`: the schema is
  `schema_file_for(&Document::Actions)` = `"actions.schema.json"` (`src/intent/schema.rs:60`),
  the field pointer is document-root (no index prefix), and the command targets
  `EditTarget::Document(path)` with `SetValue`/`InsertValue`/`RemoveValue`. Error messages use
  kind word `actions document`. `text` and object-only callers (`objects.rs`, `world.rs`,
  `pages.rs`) refuse `Target::Actions` with `WrongRefKind` at their existing `what`/reference
  pointer, message `<ref> is of kind actions; expected <kinds>` (for `text`/`rename`/`delete`:
  `<ref> is of kind actions; expected an object with a name`), hint `<op> with a reference to
  <kinds>`.
- `src/intent/pages.rs`: private vocabulary built once in `compile_on` from
  `ctx.stage.campaign().documents` (Reading 3): `triggers: Vec<String>`, `checks:
  Vec<ActionSignature>`, `actions: Vec<ActionSignature>`. `trigger` accepts a declared
  trigger id as `Trigger::Custom { id }`; unknown-trigger hint is `format!("on with trigger
  {}", join_words(&["death", "quest_state_change", …declared triggers]))`, which equals the
  current constant when none are declared (`pages.rs:36`). `compile_call` unchanged; hints
  already enumerate the passed signatures (`pages.rs:334-349`). `scalar`, id draw order,
  node/edge shape and the T215 destination logic are unchanged.
- Docs: `crates/crpg-edit/AGENTS.md` (`create` recipe trap `:140-149` and `on` trap
  `:150-156`), `docs/architecture/crpg-edit.md` (addressing, `create actions`, `on`
  vocabulary), each with a signed agent-log entry.

### T214b — `crpg-cli`
- `schemas/plan.schema.json`: `op_create.properties` gains `"namespace": {"type": "string"}`
  (sorted between `"name"` and `"next"`, currently `:100-105`); `required` stays `["op","kind"]`.
- `tests/stems_and_props.rs`: `op_create` member table (`:318-338`) gains
  `("namespace", "str")` after `("name", "str")`. `plan_schema_is_exact` and
  `crpgc schema plan` bytes test follow. No new stem, no `NEW_STEMS` change.

## 4. Behaviour

Numbering is this draft's; tests are in §7.

- **B1 Addressing.** A reference `actions:<namespace>` resolves to the first
  `Document::Actions` in campaign key order whose `namespace` is `<namespace>` (the same
  first-wins rule as `validate_runnable`, `runnable.rs:479-487`), and only `set`, `add` and
  `remove` accept it, acting on the document root (`EditTarget::Document`). A namespace no
  loaded actions document declares is `unknown_ref` at the caller's pointer (Reading 1).
  Object-only operations (`text`, `rename`, `delete`, `place`, `move`, `start`, `connect`,
  `on` area/subject/quest/state/args, `create` refs) refuse it as `wrong_ref_kind` at their
  existing pointer. A second document with the same namespace does not make the ref
  ambiguous; the first in key order is addressed and the later one is unchanged.
- **B2 `create actions` content.** `create` kind `actions` with `namespace` (normalized `_`
  to `-` as today, `recipes.rs:585`, which leaves `actions` unchanged) stages exactly one
  `EditCommand::CreateDocument { path: actions/<namespace>.json, document:
  Document::Actions(ActionsDocument { note: None, namespace, actions: vec![], checks: vec![],
  operations: vec![], triggers: vec![] }) }`, then each `namespace`-free `set` entry compiled
  as a `set` on `actions:<namespace>` against the staged copy, each as its own batch
  (`Stager::push`, `recipes.rs:405-415`), with the existing set pointer rewrite
  (`recipes.rs:516-527`). No id is drawn (a short `fresh` iterator does not exhaust), no
  locale text is written, `handles` is empty, one `apply_ops` is one undo entry
  (invariant 11, `crates/crpg-edit/AGENTS.md:77-80`), and the receipt's
  `diagnostics` is `validate`'s (empty for a valid empty document).
- **B3 `create actions` refusals, in this order** (first failure wins after the shared
  `KINDS`/`takes`/`check_handle` checks, `recipes.rs:585-626`): (1) `namespace` absent;
  (2) not `is_id_part` (`ir.rs:368-379`); (3) an engine namespace (`ir.rs:312-315,364-366`);
  (4) a loaded `Document::Actions` already has this `namespace`; (5) a document already exists
  at path `actions/<namespace>.json`; (6) a member other than `namespace` or `set` (`as`,
  `slug`, `name`, `from`, …) is `unknown_field` with hint `create with one of its members:
  kind, namespace or set`. Refusals change nothing on the document.
- **B4 `on` reads declarations.** `if` and `do` calls resolve first against built-ins, then
  against retained actions documents in key order: `if` = `page_checks()` + each `checks`;
  `do` = `page_actions()` + each `actions` + each `operations` (as `action_signature()`).
  Declared signatures go through the existing `compile_call` checks: unknown argument,
  missing required argument, `object_ref` resolution, scalar conversion; `List`/`Map`
  arguments remain refused (Reading 5). Hints for unknown calls enumerate built-ins then
  declared ids in that order (unchanged when no actions document exists). An id in the wrong
  list (check id in `do`, action/operation id in `if`, trigger id as a call) is unknown. Two
  documents with the same namespace: only the first in key order contributes (its lists and
  triggers); the later one contributes nothing (B1/Reading 3).
- **B5 Custom triggers.** `when.trigger` equal to a declared `trigger_id` of a retained
  document compiles to `Trigger::Custom { id }` with no other `when` member; any other
  `when` member is `unknown_field` with hint `on with one of its members: trigger`. An
  unknown trigger (including a declared trigger id from a non-retained duplicate document)
  is `unknown_kind` at `/ops/<i>/when/trigger` with the dynamic hint above; with no declared
  triggers the hint is byte-identical to today's (`pages.rs:36`; `tests/intent_pages.rs:878`).
  Custom triggers still get `unsupported_trigger` from `crpg_data::validate_runnable`
  (`runnable.rs:495-504`); `crpg_data::validate` stays as today.
- **B6 Argument types unchanged.** For a declared parameter of type `list` or `map`, a
  supplied value is `bad_value` at `/ops/<i>/(if|do)/<k>/<param>` with the existing message
  (`a page argument cannot be a list` / `... a map`) and hint (`on with a value that is not a
  list` / `... map`, `pages.rs:313-314`); a missing required one is `bad_value`
  `on needs <param>` with the existing `describe` hint (`pages.rs:272-273,373-381`). F1-12
  remains the change that converts them.
- **B7 Stage-5 boundary.** `crpg-edit` writes the page and `crpg_data::validate_runnable`
  accepts declared call ids (no `unknown_action`); `crpg-edit` adds no `crpg-game` edge and
  rejects nothing because of `EXECUTABLE_SET`. The page calling a declared id or a custom
  trigger still fails `crpg-game` stage 5 / warns `unsupported_trigger` until F13/F0i/F14/F15
  (Reading 6). No `crpg-game` code or test is in this row.
- **B8 CLI plan schema.** `op_create` accepts optional string `namespace`; a plan with
  `{"op":"create","kind":"actions","namespace":"mygame"}` parses and writes with `namespace`;
  one without `namespace` is unchanged; `crpgc schema plan` prints the updated bytes; no other
  CLI surface changes.

## 5. Errors

| Case | Code | Pointer | Message | Hint |
|---|---|---|---|---|
| B1 unknown namespace | `unknown_ref` | caller's pointer | `no actions document with namespace <ns>` | `<op> with an actions document that exists, or give its namespace` |
| B1 object-only op on actions ref | `wrong_ref_kind` | caller's pointer | `<ref> is of kind actions; expected <kinds>` | `<op> with a reference to <kinds>` |
| B3 missing namespace | `bad_value` | `/ops/<i>/namespace` | `create needs namespace` | `create with namespace, the document's namespace` |
| B3 bad grammar | `bad_value` | `/ops/<i>/namespace` | `namespace "<ns>" must be 1-32 bytes of a-z, 0-9 and _ starting with a-z` | `create with a namespace of 1 to 32 bytes of a-z, 0-9 and _, starting with a-z` |
| B3 engine namespace | `bad_value` | `/ops/<i>/namespace` | `namespace "<ns>" is an engine namespace` | `create with a namespace that is not an engine namespace` |
| B3 namespace taken | `bad_value` | `/ops/<i>/namespace` | `an actions document for namespace <ns> already exists` | `create with a namespace no other actions document declares` |
| B3 path taken | `bad_value` | `/ops/<i>/namespace` | `a document already exists at actions/<ns>.json` | `create with a namespace whose path is free` |
| B3 foreign member (`as`, `slug`, …) | `unknown_field` | `/ops/<i>/<member>` | `create has no member <member>` | `create with one of its members: kind, namespace or set` |
| B4 unknown call | `unknown_kind` | `/ops/<i>/(if|do)/<k>/call` | `unknown action <id>` / `unknown check <id>` (existing) | existing `on with a do call of: …` / `on with an if call of: …` (now includes declared ids) |
| B5 unknown trigger | `unknown_kind` | `/ops/<i>/when/trigger` | `unknown trigger <t>` (existing) | `on with trigger death, quest_state_change or <declared ids>`; without declarations `on with trigger death or quest_state_change` |
| B5 foreign `when` member on custom trigger | `unknown_field` | `/ops/<i>/when/<member>` | `on has no member <member>` | `on with one of its members: trigger` |

No new `OpCode`, `EditError`, `DiagnosticCode` or `EditCommand` variant. `set`/`add`/`remove`
on an actions document use the existing `unknown_field`/`bad_value` shapes with kind word
`actions document` (e.g. `actions document has no field <field>`).

## 6. Existing tests and fixtures whose expectation changes

Nothing is weakened; each row is a literal update required by a new member or the new kind.

| File:line | Old expectation | New expectation |
|---|---|---|
| `crates/crpg-edit/tests/intent_recipes.rs:369` | `KIND_HINT` = `create with kind one of: ability, area, …` (18 kinds) | insert `actions` after `ability`: `create with kind one of: ability, actions, area, creature, dialogue, dialogue-choice, dialogue-end, dialogue-line, effect, encounter, faction, item, outcome-table, prop, quest, quest-state, ruleset, variable, world` |
| `crates/crpg-edit/tests/intent_recipes.rs:44-62` (`create` helper) | `CreateOp { kind, handle, …, value }` literal | add `namespace: None,` (same field in helper at `:45-62`) |
| `crates/crpg-edit/tests/intent_pages.rs:76-94` (`create` helper) | `CreateOp` literal | add `namespace: None,` |
| `crates/crpg-edit/tests/intent_parity.rs:147-165` (`create` helper) | `CreateOp` literal | add `namespace: None,` |
| `crates/crpg-edit/tests/intent_world.rs:66-84` (`create` helper) | `CreateOp` literal | add `namespace: None,` |
| `crates/crpg-edit/tests/plan_codec.rs:516-534` (`create` helper) | `CreateOp` literal | add `namespace: None,` |
| `crates/crpg-cli/schemas/plan.schema.json:85-163` (`op_create`) | properties without `namespace` | add `"namespace": {"type": "string"}` between `"name"` and `"next"` |
| `crates/crpg-cli/tests/stems_and_props.rs:318-338` (`op_create` member list) | `("name","str")` then `("parent","ref")` | add `("namespace","str")` between them; test name `plan_schema_is_exact` at `:253` |

Unchanged and expected green (checked because they pin the touched text):
`crates/crpg-edit/tests/intent_pages.rs:878` (`on with trigger death or quest_state_change`
with the fixture, which has no actions document), `:1102`, `:1118` (call hints with built-ins
only), `intent_recipes.rs:406` (creature member hint; `takes("creature")` unchanged),
`crates/crpg-cli/tests/stems_and_props.rs:86-172` (stem set and count 25 unchanged),
`crates/crpg-data/tests/actions_document*.rs` (no `crpg-data` change), all fixtures,
campaigns, rulesets and goldens (no `actions` document exists in them, fact pack §3/§7).
`crates/crpg-edit/src/intent/schema.rs` and `hints.rs` exhaustive matches need no arm (no new
`Document` variant or `DiagnosticCode`); `refs.rs` gains the reserved `actions` word before
`ObjectKind::from_word`. `plan_codec.rs` round-trips of existing `create` ops are unchanged
because `namespace` is `None` (omitted by `write_op`).

## 7. Tests

New `crates/crpg-edit/tests/intent_actions.rs` (helpers `open()` from
`tests/support/mod.rs`, a loaded actions fixture `D` = `actions/mygame.json` with
`actions:[mygame.open_door(door: object_ref required)]`, `checks:[mygame.is_open()]`,
`operations:[mygame.pick_lock(target: required)]`, `triggers:[mygame.lever_pulled]`, as in
`tasks/T189.md:222-228`; `compile`, `apply_ops`, `refused`, `document`). Existing page tests
go in `intent_pages.rs`; CLI in `stems_and_props.rs`.

- `actions_ref_set_add_remove_edit_the_document` (B1). On `open()` plus `D`: `set what
  actions:mygame field /_note value "x"` writes `actions/mygame.json` with `_note` `"x"` and
  all lists unchanged; `add what actions:mygame field /triggers value {"trigger_id":
  "mygame.other"}` appends at `/triggers/-`; `remove what actions:mygame field /triggers`
  `value {"trigger_id":"mygame.other"}` removes it. All compile to `EditTarget::Document`,
  receipt diagnostics empty. Fails if the actions target resolves to an object or the pointer
  is prefixed.
- `actions_ref_uses_first_document_in_key_order` (B1). `D` at `actions/a.json` and a second
  `actions/b.json` with the same namespace and `_note` absent: `set actions:mygame /_note "y"`
  modifies only `a.json`; `b.json` bytes identical before and after.
- `actions_ref_unknown_namespace_is_refused` (B1). `set actions:nope /_note "x"` on `open()`
  gives `unknown_ref` at `/ops/0/what`, message `no actions document with namespace nope`,
  hint `set with an actions document that exists, or give its namespace`, document unchanged.
  Fails if it says `unknown reference kind actions`.
- `object_only_ops_refuse_an_actions_ref` (B1). `rename`, `text`, `delete` with `what
  actions:mygame` each give `wrong_ref_kind` at `/ops/0/what`, message
  `actions:mygame is of kind actions; expected …`, no change.
- `actions_ref_plan_round_trip` (B1, B8). A plan `{"op":"set","what":"actions:mygame",
  "field":"/_note","value":"x"}` parses to `Op::Set` with `Ref::Slug{kind:"actions",
  slug:"mygame"}` and `write_plan` gives the same JSON; no plan parse change needed.
- `create_actions_writes_empty_document` (B2). `open()`, a held `fresh(100)`: `create actions
  namespace mygame` compiles to exactly `[CreateDocument { path actions/mygame.json,
  document ActionsDocument{note None, namespace "mygame", actions [], checks [], operations
  [], triggers []} }]`; `handles` empty; `fresh.next() == Some(id(100))`; after `apply_ops`,
  `receipt.changes == [Created actions/mygame.json]`, `receipt.diagnostics == []`, undo
  restores exact bytes, redo restores after. Fails if an id is drawn, a locale text is
  written, or the path is not `actions/<namespace>.json`.
- `create_actions_set_populates_document` (B2). `create actions namespace mygame set
  {"/actions": [<the open_door signature>], "/_note": "pkg"}` writes canonical bytes equal
  to the same document built with that list and note; `set {"/nope": 1}` refuses
  `unknown_field` at `/ops/0/set/~1nope`; `fresh` exhausted (`std::iter::empty()`) still
  succeeds.
- `create_actions_namespace_refusals` (B3). In order: absent namespace -> `bad_value`
  `/ops/0/namespace` `create needs namespace` hint `create with namespace, the document's
  namespace`; names `""`, `"MyGame"`, `"1game"`, 33×`a` -> `bad_value` grammar message/hint;
  `"quest"` and each of the 11 engine namespaces (`ir.rs:312-315`) -> engine message/hint;
  with `D` loaded, `namespace mygame` -> `an actions document for namespace mygame already
  exists`; with a `Document::Actions` whose namespace is `other` at `actions/mygame.json`
  (or a document at that path), `namespace mygame` -> `a document already exists at
  actions/mygame.json`; `namespace my_game` succeeds at `actions/my_game.json`. Every refusal
  leaves the document unchanged.
- `create_actions_member_refusals` (B3). `create actions namespace mygame as a` ->
  `unknown_field` at `/ops/0/as`, message `create has no member as`, hint `create with one of
  its members: kind, namespace or set`; `slug mygame` -> same at `/ops/0/slug`; `from
  ruleset:x` -> same at `/ops/0/from`. Fails if `as` binds or `takes` admits an old member.
- `create_kind_hint_lists_actions` (B3). Existing `intent_recipes.rs:369` updated; plus
  `create kind dragon` still gives `unknown_kind` at `/ops/0/kind` with the 19-kind hint.
- `on_calls_declared_action_check_and_operation` (B4, B7). `open()` plus `D`, op `On` with
  `when death any`, `if` call `mygame.is_open {}` (no args), `do` calls `mygame.open_door
  {door: "placement:spawn"}`, `mygame.pick_lock {}`, `PageStep::Wait(1)`: the page nodes are
  `Check{mygame.is_open}`, `Action{mygame.open_door}` with `door` = spawn placement ULID,
  `Action{mygame.pick_lock}`, `Wait{1}`; ids drawn page, check, three steps in that order;
  `validate_runnable` has no `unknown_action` for the document; the actions document itself
  still validates clean.
- `on_declared_call_signatures_are_checked` (B4, B6). From `D`: `open_door` without `door`
  -> `bad_value` `/ops/0/do/0/door` `on needs door` hint `on with door, a reference such as
  @name, <kind>:<slug> or an id`; extra arg `door2` -> `unknown_field` `/ops/0/do/0/door2`
  `on has no member door2` hint `on with one of its members: call or door`; a non-reference
  value -> `bad_value` at `/ops/0/do/0/door`; with a declared action having a `list`
  parameter, a supplied `[]` is `bad_value` `a page argument cannot be a list` hint `on with
  a value that is not a list` and an omitted required one is `on needs <name>` with hint `on
  with a value that is not a list`. Fails if declared signatures bypass `compile_call` or
  `List`/`Map` are converted here.
- `on_declared_call_hints_include_declared_ids` (B4). With `D`: `do` call `mygame.nope` ->
  `unknown_kind` `/ops/0/do/0/call` `unknown action mygame.nope` hint `on with a do call of:
  quest.set, mygame.open_door, mygame.pick_lock, or a wait`; `if` call `mygame.is_open` in
  `do` -> `unknown action` hint `on with a do call of: quest.set, mygame.open_door,
  mygame.pick_lock, or a wait`; `open_door` in `if` -> `unknown check` hint `on with an if
  call of: quest.is, mygame.is_open`; trigger id `mygame.lever_pulled` as a call -> unknown.
- `on_duplicate_namespace_uses_first_document` (B4). `actions/a.json` declaring
  `mygame.alpha` and `actions/b.json` with namespace `mygame` declaring `mygame.beta`: page
  calling `mygame.alpha` compiles; `mygame.beta` is `unknown_kind`; applying the second page
  fails compile; the unapplied compile is unaffected; receipt diagnostics for a clean page
  carry `duplicate_namespace` on `actions/b.json` (T189 B-3).
- `on_custom_trigger_compiles_from_declarations` (B5). With `D`: `when.trigger
  "mygame.lever_pulled"` and no other member compiles the page entry `Trigger::Custom { id:
  "mygame.lever_pulled" }`; after `apply_ops`, `crpg_data::validate_runnable` contains
  `UnsupportedTrigger` for the page and `crpg_data::validate` has no new error for it.
- `on_unknown_trigger_hint_lists_declared` (B5). With `D`, trigger `mygame.other` ->
  `unknown_kind` `/ops/0/when/trigger` `unknown trigger mygame.other` hint `on with trigger
  death, quest_state_change or mygame.lever_pulled`; on `open()` alone trigger `explode`
  keeps hint `on with trigger death or quest_state_change` (`intent_pages.rs:878`).
- `on_custom_trigger_allows_no_other_when_member` (B5). With `D`, custom trigger plus each
  of `subject`, `tag`, `any`, `quest`, `state` in turn -> `unknown_field` at
  `/ops/0/when/<member>`, message `on has no member <member>`, hint `on with one of its
  members: trigger`.
- `on_declared_vocabulary_needs_a_loaded_actions_document` (B4, B5). On `open()` with no
  actions document, `mygame.open_door` in `do` and `mygame.lever_pulled` as trigger are both
  refused exactly as today (existing `intent_pages.rs:1090-1120,870-879` expectations stay
  green); an actions document created earlier in the same operation list is visible to a
  later `on` in that list (staged copy), and a duplicate refused create leaves the vocabulary
  unchanged.
- `create_actions_round_trips_in_a_plan` (B8). `plan_codec.rs`: a `CreateOp` with
  `kind:"actions", namespace:Some("mygame")` writes JSON containing `"namespace":"mygame"` and
  parses back equal; `namespace: None` writes no `namespace` member.
- `plan_schema_is_exact` (B8, updated). `crates/crpg-cli/tests/stems_and_props.rs:253` table
  gains `("namespace","str")`; `crpgc schema plan` (`:152-159`) prints the new checked-in
  bytes; `every_generated_stem_and_plan` (`:120-172`) stays green (stem set unchanged).

## 8. Open questions for the architect

1. **Addressing spelling.** A: `actions:<namespace>` as a reserved `Ref::Slug` kind in
   `crpg-edit` (my pick; no data change, no public `Ref` change, unique because namespaces are
   unique). B: fixed path form `actions-path:actions/x.json`. C: data change — add
   `ObjectKind::Actions` plus an `id` to `crpg-data` (separate crate/part; contradicts T189
   Reading 1's no-`ObjectKind` choice). *Not user-only.*
2. **Handle for the document (`as`).** A: no handle in this row; address by
   `actions:<namespace>` (my pick; `Compiled.handles` and `OpReceipt.handles` are
   `BTreeMap<String, Ulid>` and the document has no ULID). B: change the public handle map to
   carry a target enum (breaking public surface, many tests). C: add an `id` to the data
   document (another crate). *B/C need a user-visible public-surface decision; A does not.*
3. **Are declared `operations` callable from a page's `do` now?** A: yes, `do` accepts
   `actions` + `operations`; compile stage 5 still refuses until F0i/F13 sets
   `PAGES_CALL_OPERATIONS` (my pick; F1-05 names operations and T189 says declared ids are
   left to compile, `tasks/T189.md:72-79`). B: `do` accepts `actions` only and operations wait
   for F5/F13. *Not user-only.*
4. **Duplicate namespace in `on`.** A: first document in key order wins, later ignored
   (my pick; matches T189 B-4/runnable.rs:479-487 and receipt still reports
   `duplicate_namespace`). B: refuse `on` compilation with `ambiguous_ref` when two documents
   declare one namespace. *Not user-only.*
5. **"Wrong campaign" refusal.** I found no campaign-package/namespace matching rule in T189
   or `crpg-data` (search: `grep -n "package" crates/crpg-data/src/actions.rs` returns no
   match; `actions.rs:97-183` has only namespace grammar/engine/dup rules). I therefore
   treated "already exists" as namespace taken or `actions/<ns>.json` path taken, and there
   is no other wrong-campaign case for a single loaded `CampaignDocument`. If the architect
   means `namespace` must equal the campaign's `package` or that an actions document is
   refused in a campaign without a package, that is a rule change: *user decision*, and
   probably a `crpg-data` edit (separate part).
6. **Operations on an actions document beyond `set`/`add`/`remove`.** `rename`/`text`/
   `delete` have no meaning without `slug`/`name`/`id`; deleting the whole document would
   need a new `Op` path or `DeleteDocument` intent. A: out of scope here, only `set`/`add`/
   `remove`, object-only ops refused (my pick). B: allow `delete actions:<ns>` to emit
   `EditCommand::DeleteDocument`. *Not user-only.*
7. **`crpgc new actions`.** A: T217 (my pick, matching T216's `crpgc new ruleset` split,
   `tasks/T216.md:26`). B: include in T214b now. *Not user-only.*
8. **`text`/`rename` refusal wording for an actions ref.** My table invents
   `expected an object with a name`; if the architect prefers reusing the `wrong_ref_kind`
   allowed-kind list uniformly for all object-only ops, pick that wording. *Not user-only.*

## Agent log
- 2026-12-26 (UTC) · opencode-go/deepseek-v4.1-flash + T214-draft-a · Drafted the T214 contract from the fact pack and current sources: new `actions:<namespace>` addressing, `create actions` with a `namespace` member, `on` reading declared actions/checks/operations/custom triggers with unchanged List/Map and stage-5 boundaries, and the CLI plan-schema part.
