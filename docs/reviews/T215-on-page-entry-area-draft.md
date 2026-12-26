# T215 — an `on` page with no area goes into the entry area's triggers (`crpg-edit`, draft)

## Task

Row T215 (`tasks/BACKLOG.md:515`), from F1-06 (`docs/reviews/F1-m6-contract-audit.md:172`) and D87 Q3
(`docs/adr/0039-crpg-range-and-scope.md:2200-2202`): an `on` page authored without `area` must be stored
where T168 runs pages — an area's `triggers.json` — not as a standalone `scripts/graphs/<slug>.json`
(`docs/adr/0039-crpg-range-and-scope.md:261-267`; `tasks/T168.md:292-299`). The operation is already
implemented (`crates/crpg-edit/src/intent/pages.rs:439-589`); only its no-area storage branch and the
tests that pin it change. One crate, `crpg-edit`; `crpg-data` is unchanged (its row 30 at
`crates/crpg-data/src/runnable.rs:271-277`, owner F15 at `:276`, keeps warning on standalone graphs).

## Parts

| Part | Crate | Scope | Proves | Two keys |
|---|---|---|---|---|
| T215 | `crpg-edit` | `on` without `area` resolves `Campaign.entry.area` and appends/creates that area's `triggers.json`; drop the `scripts/graphs/<slug>.json` path-collision arm; update `intent_pages.rs` | B1–B8, every existing `on` test updated or retained | no (small change; no new public API) |

One implementer run. No public surface change: `Op`, `OnOp`, `OpCode`, `OpError`, `plan` and
`parse_plan`/`write_plan` are untouched (`crates/crpg-edit/AGENTS.md:29-36`).

## Readings

1. **Scope.** Code `crates/crpg-edit/src/intent/pages.rs`; tests `crates/crpg-edit/tests/intent_pages.rs`;
   crate docs `docs/architecture/crpg-edit.md` and `crates/crpg-edit/AGENTS.md` (root rule: later tasks in
   a crate extend both). Everything else (tasks, ADR, CLI) is a Manager edit below. No new dependency.
2. **Entry area.** Read the campaign manifest `Document::Campaign` (`campaign.json` is required at
   `crates/crpg-data/src/loader.rs:194,224-225`; `Campaign.entry` is `crates/crpg-data/src/document.rs:40`),
   then `EntryPoint.area` (`document.rs:70-83`, line 78) in the stage index (`doc_at` shape at
   `crates/crpg-edit/src/intent/recipes.rs:233-236`). It must index to `ObjectKind::Area`
   (`crates/crpg-data/src/loader.rs:102-158`; Area documents live only at `areas/<dir>/area.json`,
   `loader.rs:236`). Derive `areas/<dir>/triggers.json` (`loader.rs:238`) from the resolved Area
   document's path exactly as the explicit-area branch does (`pages.rs:540-548`).
3. **Absent vs present triggers.** Existing triggers document: append the page at `/graphs/-`
   (`pages.rs:549-560`). Absent: create `Document::Triggers(TriggersDocument { area: <entry area id>,
   graphs: [page], note: None })` (`pages.rs:561-571`; shape `crates/crpg-data/src/document.rs:477-487`).
   Choose **create**, matching the explicit-area branch; do not refuse.
4. **Entry refusals.** If `entry.area` does not index, refuse `unknown_ref`; if it indexes
   to another kind, refuse `wrong_ref_kind`. No fallback to a standalone graph. The check
   sits in the `area` slot of W1's member order (`pages.rs:6-8`, after `as` and `slug` at
   `pages.rs:444-445`, before `when` at `:455`), so an invalid slug still wins. No ids are
   drawn (drawing is at `pages.rs:485`).
5. **Slug and old standalone files.** Slugs still come from `pick_slug`
   (`pages.rs:95-131`): explicit slug must be a short name and free; omitted slug is `as`,
   else `graph`, with `-2`, `-3`, …; collision is the campaign-wide graph slug test
   `slug_taken(ctx.stage, ObjectKind::Graph, slug)` (`recipes.rs:250-257`), which reads all
   indexed graphs including those inside triggers documents. Keep that; **drop** the
   `scripts/graphs/<slug>.json` path-collision arm (`pages.rs:100-102`) because a no-area
   page no longer writes that path. An existing `scripts/graphs/<slug>.json` is **left
   alone** (no migration: `crates/crpg-edit/AGENTS.md:70-72`; nothing in this task deletes
   or moves documents). If its graph has the same slug it still blocks that slug through
   `slug_taken`; if its graph has a different slug the file does not block the page and is
   still reported by row 30 (`crates/crpg-data/src/runnable.rs:271-277`).
6. **Receipt, undo, addressing.** `apply_ops` compiles the commands and applies them as one batch
   (`crates/crpg-edit/AGENTS.md:77-80`), so one undo entry. The receipt (`CommandReceipt.changes`,
   `crates/crpg-edit/src/document.rs:79-87`; `PathChange`/`ChangeKind` at `document.rs:58-74`) contains
   `areas/<dir>/triggers.json` as `Created` (absent before) or `Modified` (appended to), plus
   `locale/<default>.json` as `Modified`/`Created` when the text write changes it; no `scripts/graphs/...`
   path. Undo restores exact prior canonical bytes and redo the after bytes (`document.rs:334-352`); there
   is no inverse operation, the inverse is `undo`. Afterwards the page is an indexed graph at
   `/graphs/<last>` of the triggers document, addressable by `graph:<slug>`
   (`crates/crpg-edit/src/intent/refs.rs:111-123`), by ULID (`refs.rs:81-90`), and in the same plan by
   `@<as>` (`refs.rs:50-80`); its display key is `graph.<slug>` through `free_key`
   (`recipes.rs:297-306`), written by `stager.text` (`pages.rs:574-579`).
7. **Unchanged.** Explicit `area: Some` keeps its branch (`pages.rs:446-454,533-572`); page shape
   (`EventGraph` id/slug/name/entry/nodes/edges/locals), node/edge construction, call compilation and
   id order (page, checks, steps; `pages.rs:484-530`) do not change.
8. **Citation note.** F1-06 (`docs/reviews/F1-m6-contract-audit.md:172`) and the brief cite
   `runnable.rs:292-298`; in this tree that row is `crates/crpg-data/src/runnable.rs:271-277` (292-298
   is the locale row). No code change there.

## Shared interface

No public item, command wire form, schema or error code is added. `OnOp.area: Option<Ref>` keeps its
meaning ("none" = entry area); `parse_plan`/`write_plan` and the plan fields (`tasks/T103.md:596`,
`tasks/T059.md:426-431`) are unchanged. Internally `compile_on` replaces the `None` arm at
`pages.rs:534-538` with the entry-area lookup, path derivation and insert/create logic shared with the
`Some` arm at `:539-572`.

## T215 — the `on` operation without `area` (`crpg-edit`)

### Behaviour

Normative. "Entry area" is the `Area` object resolved from `campaign.json` `/entry/area`
(`crates/crpg-data/src/document.rs:40,70-83`); "its triggers" is
`<the Area document's directory>/triggers.json` (`crates/crpg-data/src/loader.rs:236,238`).
"Page" is the `EventGraph` already built by `pages.rs:484-530`.

- **T215-B1. Destination.** `compile_on` with `area: None` resolves the entry area and
  targets its triggers document: when it exists (present in the current stage) the page is
  appended with `EditCommand::InsertValue { target: Document(<area dir>/triggers.json),
  pointer: "/graphs/-", value: canonical_json(&page) }`; when absent it is
  `EditCommand::CreateDocument { path: <area dir>/triggers.json,
  document: Document::Triggers(TriggersDocument { area: <entry area id>, graphs:
  vec![page], note: None }) }`. No `scripts/graphs/<slug>.json` document is created. With
  `area: Some(reference)` the existing explicit-area behavior is unchanged (`pages.rs:446-454,539-572`).
- **T215-B2. Entry resolution and order.** The entry area lookup occupies the `area` member
  slot of W1's order (`as`, `slug`, `area`, `when`, `if`, `do`; `pages.rs:6-8`): after
  `check_handle` (`pages.rs:444`) and `pick_slug` (`:445`) and before call/trigger
  compilation (`:455-482`). A valid explicit `area` bypasses the lookup entirely. A failed
  lookup returns `Err` before any id is drawn (`:485`), leaves the stage unchanged, and
  reports the op index (`ctx.op`).
- **T215-B3. Entry refusals.** If `entry.area` is not in the stage index, the error is
  `OpCode::UnknownRef` (`crates/crpg-edit/src/intent/mod.rs:398`) at `/ops/<i>/area` with
  message `the campaign entry area <ULID> does not exist` and hint `on with an entry area
  that exists, or give area on the page`. If it indexes to a kind other than
  `ObjectKind::Area`, the error is `OpCode::WrongRefKind` (`intent/mod.rs:402`) at
  `/ops/<i>/area` with message `<ULID> is of kind <kind>; expected area` and hint `on with
  a reference to area`. `error.edit` is `None`.
- **T215-B4. Area field, directory and order.** A newly created triggers document has
  `area` equal to the entry area id and `graphs` containing only the new page; its path is
  derived from the resolved Area document's path (not hardcoded to `areas/start/`), and an
  existing triggers document is inserted at the end (`/graphs/-`), preserving earlier
  graphs byte-for-byte. Several no-area pages in one plan append in operation order, the
  second seeing the first through the staged copy (`Stager`, `recipes.rs:377-415`).
- **T215-B5. Slugs.** Slug choice, short-name validation and the duplicate refusal are
  unchanged (`pages.rs:104-131`, `recipes.rs:250-257`): a slug used by any indexed graph
  (standalone or inside any triggers document) is `bad_value` at `/ops/<i>/slug`, message
  `a graph with short name <slug> already exists`, hint `on with a short name no other
  graph uses`. The `scripts/graphs/<slug>.json` path-collision condition (`pages.rs:100-102`)
  is removed: an existing standalone document at that path with a different graph slug
  neither refuses nor changes the chosen slug.
- **T215-B6. Existing standalone files.** A `scripts/graphs/<slug>.json` document already
  present is left byte-for-byte unchanged (not moved, renamed, deleted or rewritten) by any
  `on` operation; if its graph uses the requested slug, B5 refuses the slug as a duplicate;
  `validate_runnable` still reports its row-30 `not_executed` warning at its path
  (`crates/crpg-data/src/runnable.rs:271-277,722`; warning code
  `DiagnosticCode::NotExecuted`, `crates/crpg-data/src/validation.rs:146,217`).
- **T215-B7. Receipt, undo, redo and addressing.** The op compiles to its triggers
  insert/create command plus the unchanged text write (`pages.rs:574-579`), applied as one
  batch/one undo entry (`crates/crpg-edit/AGENTS.md:77-80`). `OpReceipt.receipt.changes`
  contains the triggers path as `ChangeKind::Created` or `Modified` and, when the text
  write changes it, the default locale path as `Modified`/`Created`, in lexical path order
  (`crates/crpg-edit/src/document.rs:58-87`); it never contains a new `scripts/graphs/...`
  path. `undo` restores the exact pre-op canonical files, and `redo` restores the exact
  post-op files (`document.rs:334-352`). Handles for `as` bind to the page id; later plans
  can address the page as `graph:<slug>` or by its ULID, and in the same plan as `@<as>`
  (`crates/crpg-edit/src/intent/refs.rs:50-123`); in the document it sits at
  `/graphs/<last>` of the triggers document.
- **T215-B8. Page content unchanged.** For identical inputs, the `EventGraph` value, id
  draw order (page, each check, each step; `pages.rs:484-505`), node bodies and edges
  (`:506-530`), trigger/call checks and errors (`:154-482`), and the text write (default
  locale key `graph.<slug>`, `free_key` suffix when taken, value `name` else slug;
  `pages.rs:574-579`, `recipes.rs:297-306`) are exactly as before; only the target
  document/command in B1 changes.

### Errors

No new `OpCode` or `EditError`; both entry refusals reuse the closed set
(`crates/crpg-edit/src/intent/mod.rs:390-421`).

| Condition | Code | Pointer | Message | Hint |
|---|---|---|---|---|
| `area` omitted and `Campaign.entry.area` is not in the stage index | `unknown_ref` | `/ops/<i>/area` | `the campaign entry area <ULID> does not exist` | `on with an entry area that exists, or give area on the page` |
| `area` omitted and `Campaign.entry.area` indexes to another kind | `wrong_ref_kind` | `/ops/<i>/area` | `<ULID> is of kind <kind>; expected area` | `on with a reference to area` |
| `area` given and is not an `Area` | `wrong_ref_kind` (existing) | `/ops/<i>/area` | `<ref> is of kind <kind>; expected area` | `on with a reference to area` (`crates/crpg-edit/tests/intent_pages.rs:1143-1155`) |

A malformed campaign (missing `campaign.json` or a manifest that is not `Document::Campaign`) cannot
reach `compile_on`: the loader requires `campaign.json` (`crates/crpg-data/src/loader.rs:194`) and
`check_layout` requires it to be `Document::Campaign` (`loader.rs:224-225,254-260`). Not found: any
existing `on`-specific campaign-manifest lookup in `crates/crpg-edit` (search `Document::Campaign` in
`crates/crpg-edit/src`: `document.rs:792`, `intent/fields.rs:52`, `intent/recipes.rs:327`,
`intent/schema.rs:38,57`; none reads `Campaign.entry`).

### Tests

Existing tests whose expectation changes, all in `crates/crpg-edit/tests/intent_pages.rs`
(the fixture is `crates/crpg-data/tests/fixtures/one_area_one_creature/`: campaign entry
area `id(3)` at `campaign.json:4-8`, area at `areas/start/area.json`, triggers at
`areas/start/triggers.json`; ids `id(1..=5)` at `tests/support/mod.rs:94-97`;
`fresh(100)` at `intent_pages.rs:19-22`):

| Test (lines) | Old expectation | New expectation |
|---|---|---|
| `death_page` `:245-279` | `:253-258` `CreateDocument { scripts/graphs/goblin-dies.json, Graph(goblin_dies) }` then locale set | `InsertValue { target: Document(areas/start/triggers.json), pointer: "/graphs/-", value: canonical_json(&goblin_dies()) }` then the same locale set; `:276-278` assert no `scripts/graphs/goblin-dies.json`, and triggers document `graphs[1] == goblin_dies()`; receipt `diagnostics: []`, next id `107`, handles unchanged |
| `death_any` `:398-465` | `:427-436` `CreateDocument { scripts/graphs/a.json, Graph(a) }` + locale set | `InsertValue` into `areas/start/triggers.json` `/graphs/-` with canonical `EventGraph { id: id(103), slug: "a", name: "graph.a", .. }` + same locale set; plan parse/write assertions unchanged |
| `death_subjects` `:467-532` | `:517-523` extracts `CreateDocument { document: Document::Graph(page) }` | extracts the page from `InsertValue { target: areas/start/triggers.json, pointer: "/graphs/-", value }` (decode `value` or compare its bytes); the six `Subject` expectations unchanged |
| `quest_state_change_page` `:534-576` | `:561-571` `CreateDocument { scripts/graphs/moved.json, Graph(expected) }` + locale set | `InsertValue` into `areas/start/triggers.json` `/graphs/-` with canonical `expected` + same locale set; names/diagnostics unchanged |
| `page_shapes` `:578-658` | `:600-606` and `:648-654` extract `CreateDocument { document: Document::Graph(page) }` | extract the page from the triggers `InsertValue`; all `id`/`start`/`nodes`/`edges`/`locals` expectations unchanged |
| `names_and_handles` `:660-735` | `:672-695` two `CreateDocument` at `scripts/graphs/graph.json`, `graph-2.json`; `:709-711` file `scripts/graphs/boom.json` exists | two `InsertValue` into `areas/start/triggers.json` with pages slug `graph` and `graph-2`, names `graph.graph`/`graph.graph-2`, same locale sets; `:709-711` triggers contains graph id `100` and `scripts/graphs/boom.json` absent; `:712-734` `@boom` rename and `spelled` locale index unchanged |
| `a_taken_key_gets_a_suffix` `:737-761` | `:752-760` extracts `CreateDocument { document: Document::Graph(graph) }` | extracts from triggers `InsertValue`; `name == "graph.x-2"` and locale set unchanged |
| `short_names_are_checked` `:763-861` | `:819-852`: standalone `scripts/graphs/foo.json` with graph slug `bar` blocks slug `foo` (`:838-846`), and default `foo` becomes `foo-2` at `scripts/graphs/foo-2.json` (`:848-852`) | no block: `page(Some("foo"), None)` compiles into `areas/start/triggers.json` as slug `foo`; `page(None, Some("foo"))` has page slug `foo` (not `foo-2`) and its command is the triggers `InsertValue`; `:853-860` explicit-area `in_area` still compiles; `:782-817` `on-enter`/duplicate/as cases unchanged |

Unchanged and expected to stay green: `intent_pages.rs` `death_page_in_an_area`
`:281-308`, `an_area_without_triggers_gets_a_document` `:310-396`, `page_refusals`
`:863-1156`, `argument_refusals` `:1158-1326`, `member_order` `:1328-1359`,
`ids_come_after_the_checks_and_are_counted` `:1361-1395`, `one_undo_step` `:1397-1406`
(now exercises a modified triggers file), `plan_and_typed_agree_on_refusals`
`:1407-1422`; `crates/crpg-edit/tests/intent_parity.rs:289-373` (no path literal);
`crates/crpg-edit/tests/plan_codec.rs:777-1150` (parse/write only); `crpg-data`'s row-30
tests (`crates/crpg-data/tests/runnable.rs:570-577`,
`crates/crpg-data/tests/runnable_contract.rs:451-464`) because standalone graphs still
warn. No test fixture bytes change.

New tests, each in `crates/crpg-edit/tests/intent_pages.rs` (a `page_from_insert` helper
may decode an `InsertValue`'s `value` with `crpg_data::parse_json`; no new file):

- **`no_area_page_inserts_into_existing_entry_triggers`** (B1, B8). Input: `open()`,
  `OnOp { slug: Some("goblin-dies"), area: None, when: death_of("placement:spawn"),
  checks: [], steps: [Wait(1)] }`. Expect two commands: `InsertValue` target
  `Document(sp("areas/start/triggers.json"))`, pointer `/graphs/-`, value canonical
  `EventGraph { id: id(100), slug: "goblin-dies", name: "graph.goblin-dies", start: id(101),
  nodes: [node(101, Wait{ticks:1})], edges: [], .. }`, then locale set
  `graph.goblin-dies = "goblin-dies"`; no `scripts/graphs/...` path exists after
  `apply_ops`. Fails if a standalone `CreateDocument` is produced or the pointer is wrong.
- **`no_area_page_creates_absent_entry_area_triggers`** (B1, B4). Input: `open()`, apply
  `EditCommand::DeleteDocument { path: sp("areas/start/triggers.json") }` (`command.rs:24`),
  then `apply_ops` with one no-area page slug `p` (wait 1). Expect first command
  `CreateDocument { path: sp("areas/start/triggers.json"), document: Document::Triggers(
  TriggersDocument { area: id(3), graphs: [EventGraph { id: id(100), slug: "p",
  name: "graph.p", nodes: [node(101, Wait{ticks:1})], .. }], note: None }) }`, then locale
  set; receipt changes `areas/start/triggers.json Created` and `locale/en.json Modified`,
  diagnostics `[]`; `undo` removes the triggers file again. Fails if it refuses, creates a
  graph file, or sets a different `area`.
- **`entry_area_directory_comes_from_area_document`** (B4). Input: `open()`, apply
  `create area as cave slug cave` (id `100`, at `areas/cave/area.json`), then
  `EditCommand::SetValue { target: Document(campaign.json), pointer: "/entry/area",
  value: canonical_json(JsonValue::Text(id(100).to_string())) }`, then a no-area page
  (slug `boom`, wait 1). Expect `CreateDocument` at `areas/cave/triggers.json` with
  `TriggersDocument { area: id(100), graphs: [page], .. }` and no change to
  `areas/start/triggers.json`. Fails if path is hardcoded to start or `area` is `id(3)`.
- **`entry_area_missing_is_refused`** (B2, B3). Input: `open()`, `SetValue` campaign
  `/entry/area` to `canonical_json(Text(id(999).to_string()))`, compile one no-area page
  with `fresh(100)` and valid slug `p`, death any, one wait. Expect `OpError { op: 0, code:
  OpCode::UnknownRef, pointer: "/ops/0/area", message: "the campaign entry area
  <ULID id(999)> does not exist", hint: Some("on with an entry area that exists, or give
  area on the page"), edit: None }`; document snapshot unchanged; `fresh.next() ==
  Some(id(100))` (no id drawn).
- **`entry_area_wrong_kind_is_refused`** (B3). Input: same but campaign `/entry/area` is
  `id(4)` (the fixture creature). Expect `OpCode::WrongRefKind` at `/ops/0/area`, message
  `<ULID id(4)> is of kind creature; expected area`, hint `on with a reference to area`,
  `edit: None`, snapshot unchanged, id `100` not drawn.
- **`entry_lookup_slot_order`** (B2). Input: document with missing entry area (`id(999)`).
  (a) page with `slug: Some("Bad Slug")` and bad trigger `explode` → error at
  `/ops/0/slug` (`BadValue`, existing slug message); (b) valid slug `p` and trigger
  `explode` → error at `/ops/0/area` (`UnknownRef`), before `/when/trigger`; (c) explicit
  `area: Some(area:start)` with the broken entry → compiles, first command is triggers
  `InsertValue` into `areas/start/triggers.json`. Fails if the lookup runs before slug or
  after `when`, or when `area` is explicit.
- **`no_area_pages_append_in_operation_order`** (B4). Input: `open()`, two ops with no
  area, slugs `p1`, `p2`, wait 1 each, `fresh(100)`. Expect two `InsertValue` commands at
  `/graphs/-` (ids `100` and `102`, with waits `101` and `103`), same locale writes;
  after apply, triggers `graphs` ends `[..., p1, p2]` in that order, both present in the
  validated campaign. Fails if the second replaces the first or writes another file.
- **`slug_rules_across_triggers_and_standalone`** (B5). Inputs: (a) `open()` page with
  slug `on-enter` (the fixture's graph slug in `areas/start/triggers.json`) → `BadValue`
  `/ops/0/slug`, message `a graph with short name on-enter already exists`, hint
  `on with a short name no other graph uses`; (b) document with a standalone graph slug
  `solo` at `scripts/graphs/solo.json` → page slug `solo` gives the same error; (c) two
  no-area pages slug `twice` in one list → second error `op: 1`, pointer `/ops/1/slug`,
  code `BadValue`; (d) two anonymous no-area pages → pages at `/graphs/-` with slugs
  `graph` and `graph-2` (names `graph.graph`, `graph.graph-2`). Fails if slugs stop being
  campaign-wide or path-based refusal remains.
- **`standalone_other_slug_path_does_not_block`** (B5, B6). Input: `open()` plus
  `CreateDocument` at `scripts/graphs/foo.json` holding `Document::Graph` id `60`, slug
  `bar` (as at `intent_pages.rs:822-837`). Apply a no-area page slug `foo` → succeeds as
  `InsertValue` into `areas/start/triggers.json` with page slug `foo`; on a fresh copy,
  compile a no-area page with `handle: Some("foo")`, `slug: None` → page slug `foo` (not
  `foo-2`) and the same triggers `InsertValue`; standalone bytes at `scripts/graphs/foo.json`
  are unchanged in both. Fails if the path arm still blocks or renames.
- **`standalone_graph_is_left_alone_and_still_warned`** (B6). Input: document with
  `scripts/graphs/foo.json` graph slug `bar`; snapshot its bytes; apply a no-area page slug
  `p`. Expect the bytes at `scripts/graphs/foo.json` are identical, the path still holds
  `Document::Graph`, and `crpg_data::validate_runnable(doc.campaign())` (`runnable.rs:450`)
  contains a diagnostic with `file: Some(sp("scripts/graphs/foo.json"))`, code
  `DiagnosticCode::NotExecuted` (`validation.rs:146,217`). Fails if the old graph is moved,
  deleted, rewritten, or its warning disappears.
- **`receipt_undo_redo_for_entry_triggers`** (B7). Input: `open()`, snapshot `before`,
  apply one no-area page slug `p` (wait 1) with `fresh(100)`. Expect `handles` empty,
  `receipt.revision == 1`, `receipt.diagnostics == []`, `receipt.changes ==
  [PathChange { path: areas/start/triggers.json, kind: Modified }, PathChange { path:
  locale/en.json, kind: Modified }]` (lexical order), canonical files contain no
  `scripts/graphs/p.json`; `undo()` → `canonical_files() == before.files` and undo depth
  `0`; `redo()` → canonical files equal the post-apply snapshot byte for byte. Fails if
  the receipt names another path or undo/redo is not exact.
- **`entry_page_is_addressable_afterwards`** (B7). Input: apply no-area page with
  `handle: Some("p")`, slug `p`, name `P`; assert handle `p -> id(100)`. Then on the same
  document `apply_ops` with `Rename { what: Ref::parse("graph:p"), slug: None, name:
  Some("Renamed") }` succeeds and updates locale key `graph.p` to `Renamed`; another
  `apply_ops` with `Rename { what: Ref::Id(id(100)), .. }` also succeeds. Separately, one
  plan `[On(handle "p", slug "p"), Rename(what "@p", name "Named")]` compiles with the
  page's locale key updated to `Named`. Fails if the page is not indexed as `Graph` at
  `/graphs/<last>` or handle binding breaks.
- **`no_area_page_matches_explicit_area_page`** (B8). Input: `open()`; compile twice with
  `fresh(100)`, identical `OnOp` except one has `area: None` and one `area:
  Some(area:start)`, with one `if` check and two steps. Expect the two `Compiled` values
  are equal (both first command is the same triggers `InsertValue` value, same node/edge
  ids, same locale set). Fails if the no-area branch changes page content, ids, or text.

`crpg-cli`: `crates/crpg-cli/src/main.rs:112` opens `enum Command` with only Replay, Validate, Migrate,
New, Schema, Explain, Fmt, Lock, Run, Demo and Play variants (grep `Command::` in `main.rs`); there is no
`apply`/`help` command or `on` text in `crates/crpg-cli/src` (search `apply|op on|campaign-wide` finds only
`PLAN_SCHEMA_JSON` at `main.rs:1872`). `crates/crpg-cli/schemas/plan.schema.json:285-333` describes `on`
members only (optional `area` and `when` unchanged), so `stems_and_props.rs:457-473,489-511` stays green
without edits. **`crpg-cli` tests stay green without any Manager edit in this base.** Future/parallel T059
text (`tasks/T059.md:539-540,1103`) is under Manager edits.

## What must not change

- **Owned files (implementer):** `crates/crpg-edit/src/intent/pages.rs`,
  `crates/crpg-edit/tests/intent_pages.rs`, `crates/crpg-edit/AGENTS.md`,
  `docs/architecture/crpg-edit.md`. No other source, test, fixture or contract file is
  edited in this task.
- No public API or wire change: `OnOp`, `Op`, `OpCode`, `OpError`, `OpReceipt`, `compile`,
  `apply_ops`, `parse_plan`, `write_plan` and the thirteen `OP_NAMES`
  (`crates/crpg-edit/src/intent/mod.rs:36-118,381-461`), no new dependency
  (`crates/crpg-edit/AGENTS.md:87-94`), no schema/version/tag/migration change.
- Explicit `area: Some` behavior, page shape/ids/edges/calls/text (`pages.rs:154-530,539-579`),
  all existing non-`on` operations, the closed `DiagnosticCode`/`Entry` surface and
  `crates/crpg-data`'s row 30 (`crates/crpg-data/src/runnable.rs:271-277`) stay unchanged;
  no fixture bytes change.
- Never weaken or delete a test to pass; a test whose expectation changes is named with its
  new expectation in the Tests table above. `crates/crpg-edit` stays free of `f32`/`f64`,
  `HashMap`/`HashSet`, I/O, clocks and entropy (`crates/crpg-edit/AGENTS.md:73-80`).

## Dependency edges

None. No manifest, `Cargo.lock`, `tools/lint/deps.py` or CI edit. `crpg-edit` still depends
only on `crpg-core`, `crpg-data`, `crpg-rules` and dev `proptest` (`crates/crpg-edit/AGENTS.md:87-94`).

## Definition of done

```text
cargo fmt --all
cargo clippy -p crpg-edit --all-targets -- -D warnings
cargo test -p crpg-edit
python tools/lint/deps.py
python tools/lint/determinism.py
python -m unittest discover -s tools/lint -p "test_*.py"
git diff --check
```

`cargo test -p crpg-cli` also stays green with no CLI edit. The implementer appends a signed agent-log
line to `crates/crpg-edit/AGENTS.md` and `docs/architecture/crpg-edit.md` in the same commit (root
`AGENTS.md`: every agent doc edit signs itself). This draft task runs no cargo (doc slot).

## Out of scope

- Moving, deleting, rewriting or auto-migrating any existing `scripts/graphs/<slug>.json`
  standalone graph (`crates/crpg-edit/AGENTS.md:70-72`); removing row 30
  (`crates/crpg-data/src/runnable.rs:271-277`, owner F15) or any `crpg-data` change.
- `on` reading declared `crpg.actions/1` signatures/custom triggers (F1-05/T103/F13a,
  `docs/reviews/F1-m6-contract-audit.md:171`), forms/UI (T061), `crpgc apply`/`help` implementation
  (T059d/T059e), templates (T103g), other F1 rows, task/ADR edits, new `OpCode`s, new tests in
  other crates, or plan schema changes.

## Manager edits this contract implies (not made here)

- `tasks/T103.md:966-974` (B-E3): replace the no-area `CreateDocument` sentence with
  T215-B1/B5 (resolve `Campaign.entry.area`, append/create its `triggers.json`, no area
  path collision); add the two entry-refusal rows (T215-B3) to its `on` error table and
  update its test expectations at `:1542-1549` (`death_page` now `InsertValue` into
  `areas/start/triggers.json`), `:1550-1555` (page ids unchanged, storage in triggers), and
  `:1597-1602` (story plan change list: no `scripts/graphs/goblin-dies.json`; the page is
  in the entry area's `triggers.json`, exact path per template). Keep W1 `tasks/T103.md:596`
  and the parity case `:1403` inputs unchanged.
- `tasks/T059.md:539-540` (`on` help `about` and example wording: without `area` the page
  goes into the campaign entry area's triggers, not campaign-wide as a standalone graph);
  `:1103` (B-H4 story-plan expected `changed` list: replace
  `scripts/graphs/goblin-dies.json (created)` with the entry triggers path as Modified).
  The plan table `:426-431` and `crates/crpg-cli/schemas/plan.schema.json:285-333` do not
  change (members/JSON kinds identical). In this tree there is no `apply`/`help` command
  in `crates/crpg-cli/src/main.rs:112-145`; when T059d/T059e land they must use this
  wording. No `crates/crpg-cli` test changes now (see Tests).
- `docs/architecture/crpg-data.md:824-826` (the "`on`-written page" note saying it is an
  open question and T103 is unchanged): record T215's rule and that row 30 still warns for
  pre-existing standalone graphs. `docs/architecture/crpg-edit.md:218-228,257-259` and
  `crates/crpg-edit/AGENTS.md:150-156,198` are implementer edits (owned files above).
- `tasks/BACKLOG.md:515` row status when merged; ADR-0039 needs no text change (D87 Q3
  `docs/adr/0039-crpg-range-and-scope.md:2200-2202` already records the direction). The
  F1 audit row `docs/reviews/F1-m6-contract-audit.md:172` is a review record, not edited.

## Open questions for the architect

1. **Implicit-entry failure shape (architect; not user-only).** Options: reuse `unknown_ref`/`wrong_ref_kind`
   at `/ops/<i>/area` with the Errors messages (pick); `bad_value` at `/ops/<i>`; or a new `OpCode` (would
   reopen T103's closed set). Pick the first: it reuses the existing `area` slot and hints.
2. **No triggers document yet (architect; not user-only).** Options: create the document
   (pick) or refuse and require the creator to author an `area` page/triggers first. Pick
   create: it matches the existing explicit-area branch (`pages.rs:561-571`) and D87 Q3's
   "goes into the entry area's triggers"; refusing would make a fresh campaign unable to
   take the common case.
3. **Existing standalone `scripts/graphs/<slug>.json` (partly user-only).** Leave untouched (pick;
   required by no-migration, `crates/crpg-edit/AGENTS.md:70-72`) or move it into the entry area's
   triggers (a user-approved migration exception and new row). **Only the user can decide to authorize
   moving existing files**; the draft assumes no move. Left alone, same slug blocks via `slug_taken`.
4. **Drop the standalone filename collision check (architect; not user-only).** Options:
   drop `pages.rs:100-102` (pick; a no-area page no longer writes that filename, and keeping
   it makes an unrelated `scripts/graphs/foo.json` block slug `foo`; updates
   `intent_pages.rs:819-852`) or keep it (then that test stays and some slugs stay
   unusable). Pick drop.
5. **Triggers document whose `area` field disagrees with the entry area (architect).**
   Options: append as today's explicit branch does (pick; the result is structurally valid
   and `validate` already reports `aggregate_owner_mismatch`,
   `crates/crpg-data/src/validation.rs:1919-1958`) or refuse the insert in `on`. Pick append
   so `on` never adds a second owner check; the receipt shows the semantic finding.

## Agent log

- 2026-12-26 (UTC) · opencode-go/deepseek-v4.1-flash + T215-draft · Drafted the T215 contract for `on` without `area` (entry-area resolution, triggers storage, refusals, receipts/undo/addressing, slug/standalone rules, owned files, test expectations and manager edits), so the architect can turn D87 Q3 / F1-06 into the implementable contract.
