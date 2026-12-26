# crpg-edit architecture

## Scope

`crpg-edit` is the headless editor document model. Spec §11.2 puts the
document, undo and validation in Rust so that the GUI editor, `crpgc apply`
and AI agents all go through one implementation and cannot bypass the
invariants it enforces. D18 orders it before any editor UI. The E022 ledger
row "`EditCommand`, receipts, diagnostics, undo (headless first)" names this
crate as owner.

What exists today is the first slice, specified by [T058](../../tasks/T058.md)
(contract, decisions and completion record):

- **`CampaignDocument`**: an open campaign that is always structurally valid,
  with its canonical bytes per path, a revision counter and a saved baseline.
- **`EditCommand`**: a closed set of ten mutations. Six are generic
  (`CreateDocument`, `DeleteDocument`, `RenameDocument`, `SetValue`,
  `InsertValue`, `RemoveValue`). Three are identity-level or typed
  conveniences (`DeleteObject`, `PlaceInstance`, `MovePlacement`). The tenth,
  `RecordAsset`, writes the two lock documents (below). `EditTarget` addresses
  a pointer edit either by document path or by object ULID.
- **Atomic `apply` / `apply_batch`** returning a `CommandReceipt` (the new
  revision, the changed paths, and `crpg_data::validate` over the result).
  A batch is one undo entry.
- **Bounded undo and redo** that restore canonical bytes exactly.
- **A pure `SavePlan`** with `mark_saved`.

There is no command wire format, ID generator, subscription API, filesystem
function or live-session editing. Each is planned work (below), not a
placeholder.

## Where it sits

Above `crpg-data`, below the CLI and the Godot bridge. Normal dependencies are
`crpg-core` (the `Ulid` in the public API), `crpg-data` (the document model,
writer, structural index and validation) and `crpg-rules`. The `crpg-rules`
edge was approved and taken with T058 (T058 Decisions, answer 3), ahead of
need. No T058 code uses it yet. The only dev-dependency is workspace
`proptest`. There are no external normal dependencies.
`tools/lint/deps.py`'s `ALLOWED` row is exactly those three crates, and the
`crpg-server` row excludes `crpg-edit`, so the authoritative server never
links the editor.

Consumers: T059 (`crpgc apply`, which owns the command wire format, ID
generation, the open preflight and file writes) and T060 onward (editor views
through the bridge, which add `campaign()` for `explain_object` and the
read-only explorer).

## Module flow

Five public modules and one private one. Every public item is re-exported at
the crate root by name.

- **`command`**: `EditTarget` and `EditCommand`, plain data with no behaviour.
- **`error`**: `EditLimit` and `EditError`, with pinned lowercase `Display`
  text and no error source.
- **`document`**: the six bounds, `CampaignDocument`, `ChangeKind`,
  `PathChange`, `CommandReceipt` and `SavePlan`. This module holds the T058
  §5.3 algorithm. It clones the state into a working copy. For each command
  in order, it then checks input caps, resolves paths and ids against the
  working copy, checks protection, and mutates. It re-writes every touched
  document against the document cap, re-derives the index with
  `crpg_data::campaign_index` and checks identity. After the last command it
  diffs canonical bytes, builds the history entry, and commits or reports a
  no-op.
- **`intent`**: the operation layer above `EditCommand` (see below).
- **`plan`**: the `crpg.plan/1` codec beside it.
- **`history`** (private): undo entries oldest first and redo entries
  newest-undone last. Each entry is a list of `(path, before, after)`
  canonical bytes, and its size is the byte sum (§6.3).

All JSON work is `crpg-data`'s. Pointer edits go through
`crpg_data::edit_document`. The protection check reads the first token
through `crpg_data::pointer_tokens`. The index and the writer's structural
checks come from `crpg_data::campaign_index`, canonical bytes from
`write_document`, and undo re-reads stored bytes with `read_document`. The
crate has no parser, pointer decoder, index builder or validator of its own
([T058a](../../tasks/T058a.md) added the public primitives for exactly this).

## Structural failures block; semantic findings are reported

A command whose result fails the writer's structural acceptance is refused as
`Rejected`. That covers layout, required files, duplicate ids, lock coverage
and the assets digest, through `campaign_index` with `crpg-data`'s
precedence. Typed shape and local invariants are refused as `Pointer`, through
`edit_document`. Semantic findings never block apply, undo, redo or save.
Dangling references, missing locale keys, unreachable nodes and duplicate
slugs appear in every receipt's `diagnostics` (T058 Decisions, answers 5 and
10; spec §11.4 Problems panel). So every reachable state is loadable by
`crpg_data::load_campaign`, and every intermediate authoring state can be
represented.

Identity is the editor's own rule on top of that. Object ids are
caller-supplied and never change after creation (spec §4.3, T058 Decisions,
answers 2 and 11). Lock documents and the manifest's `package`, `engine` and
`requires` members are read-only to commands (answer 9).

## No migration

`crpg-edit` never migrates. `CreateDocument` takes a typed, current-version
`Document`, and `edit_document` re-decodes at the current tag only. A
document that the caller's `load_campaign` migrated in memory is therefore
written at its current tag only when a command changes it. The saved baseline
is the canonical form at `open`, so an untouched migrated file never appears
in a save plan. Callers refuse to open a campaign that needs `crpgc fmt` or a
migration first (T058 Decisions, answer 8). `crpg-edit` does not enforce
that.

## RecordAsset (T103b)

`EditCommand::RecordAsset { path, record }` is the one command that writes a
lock (ADR-0038 A3, A6; [T103](../../tasks/T103.md)). `Some(record)` sets the
canonical text of the record at `/assets/<escaped path>` in
`assets/assets.lock`, recomputes `assets_lock_digest` over the edited lock,
and sets that digest text at `/assets_lock` in `campaign.lock`; `None`
removes the entry and refreshes the digest the same way. The pointer token is
RFC 6901-escaped, so `assets/models/goblin.glb` is the one member
`assets~1models~1goblin.glb`. Forgetting an absent entry mutates nothing and
returns the usual no-op receipt.

The record's canonical text is capped at `MAX_VALUE_BYTES`, in step 1 like
every other input. Because both writes happen in one command they also share
one undo entry, which restores both locks byte for byte. The protection check
exempts `RecordAsset` from the lock-path refusal for exactly those two paths;
every other command keeps it. A key the assets lock itself refuses (not under
`assets/`, or `assets/assets.lock`) is a `Pointer` failure at
`assets/assets.lock`, raised by `edit_document`'s local invariants, not by
`crpg-edit`.

## Intent layer (T103)

Above `EditCommand` sits the `intent` module (ADR-0038 §C): one operation
layer that compiles an ordered list of author operations into `EditCommand`s
and applies them with a single `apply_batch` ([T103](../../tasks/T103.md),
contract approved 2026-12-02). T103c ships the core and four operations;
`rename`, `delete`, `import` (d), `create`, `place`, `move`, `start`,
`connect` (e) and `on` (f) joined the `Op` enum in later parts on the same
branch.

- **`Ref`** (C4) resolves an object three ways: `@name` (a handle bound
  earlier in the list by `as`), `<kind>:<slug>` (the one object of that kind
  with that short name), or a 26-character ULID. Resolution runs against the
  private stage and the handles bound so far, so a field of an object created
  two operations earlier can be set.
- **`compile` / `apply_ops`** (C2) are the driver. `compile` reads only `doc`,
  `ops`, `fresh` and the generated schemas, stages each operation's commands
  on a private copy as it goes (later operations see earlier ones), draws new
  ids from `fresh`, and returns the whole command list. `apply_ops` then
  applies it once, so one list is one undo entry and a compile failure changes
  nothing.
- **Schema-derived typing** (Reading 7). Field facts, fixed-point decimals
  (`x-fixed-point`), reference leaves (`x-ref-kinds`) and text fields
  (`x-locale-key`) are walked out of `crpg_data::generated_schemas()` through
  `parse_json` (`intent/schema.rs`). There is no field table: a field is
  addressed by an object-relative RFC 6901 pointer, and a placement's
  non-own field is routed to its prefab's `overrides` by the schema, not a
  hand list.
- **Author-unit decimals** (C6, `intent/units.rs`) convert through
  `Fx16_16::from_str` only — never a float. A value within range but not
  exact in 16 fractional bits is `bad_unit`, with a hint naming its two
  neighbours as `Fx16_16` `Display`, computed in integers.
- **The closed `OpCode` / `OpError` set** (C9), fifteen codes with a hint on
  every error; `OpError` carries the `EditError` unchanged (Reading 9), so
  the `edit` code keeps its variant. `diagnostic_hint` (`intent/hints.rs`) is
  an exhaustive match over `DiagnosticCode` (B-H2).

Beside it, the `plan` module is the `crpg.plan/1` codec (W1, W2):
`parse_plan` reads a plan document only through `crpg_data::parse_json`, and
`write_plan` writes the canonical text of `{"schema": "crpg.plan/1", "ops":
[...]}`. A bare fraction (`1.5`) and the quoted `"1.5"` are the same value:
the strict reader keeps the literal's text as `JsonValue::Decimal`, the codec
replaces every `Decimal(t)` with `Text(t)`, and `write_plan` always writes
the quoted form (B-P2, B-P3).

T103d adds `rename`, `delete` and `import` (`intent/objects.rs`). `rename`
changes the short name in place (`SetValue` of `/slug`, then `RenameDocument`
for a root document stored under its old slug, or an area's three files) and
writes the display text through the same locale path as `text`, so the key
never changes. `delete` computes the object's delete set (its index subtree,
plus an area's `placements.json` and `triggers.json`) and its users from
`explain_object`'s inbound references, so there is no second reference walker;
an asset's users are the `missing_asset` findings that forgetting it would add,
found by validating a private copy. Users block the delete unless `detach` is
given, which removes list members, map entries and optional members and nulls
required nullable ones (read from the schema walk); a required non-null use
cannot be detached. `import` records one asset with the digest the host
supplies, since the crate does no I/O.

T103e adds `create` (`intent/recipes.rs`) and `place`, `move`, `start`,
`connect` (`intent/world.rs`). `create` has one recipe per kind (every C5
kind, K3's ruleset copy, R4(f)'s dialogue and quest children, R10's campaign
variables): it draws its ids in B-ID's order, builds typed documents at their
current tag, and stages the documents, parent edits, locale writes and `set`
entries on a private copy so each later step reads the one before, then hands
the commands and the handles it binds (`@main.started`, `@d.line`) to the
driver, which binds them once the batch stages. Short names and locale keys
are generated free (`-2`, `-3`), a creature's placeholder stats follow the
encounter completeness rule, and a ruleset is copied when `from` is given,
otherwise it is a minimal ruleset with one ability and one outcome table
(T216). `create actions` (T214a) writes an empty `crpg.actions/1`
package at `actions/<slug>.json`: the slug is both the namespace and the file
name, and the recipe draws no id, writes no text and binds no handle. `place`
builds a placement and its text; `move`
replaces only the parts given; `start` is one `SetValue` of `/entry`; `connect`
sets a dialogue node's continuation or appends a quest transition.

Contract readings T103e made that the contract does not spell out:
- `create` takes a fixed set of members per kind: `variable` takes only
  `slug`, `type` and `value`; `dialogue-line` takes no `name`; any other
  member is `unknown_field` at `/ops/<i>/<member>`.
- A from-less `create ruleset` (T216) writes the minimal ruleset, ability and
  outcome table; ids are drawn in first-use order `[ruleset, pool, ability,
  table]`, and the neutral defaults are stats `health` and `attribute`, dice
  `1d1`, the ability ends the turn, is defended by the actor's own attribute,
  needs a non-actor target and does 0 damage on a success, one action point
  refilled every turn (`on_turn_start`), and version `0.1.0`.
- `move` with none of `at`, `rotation`, `scale` is `bad_value` at `/ops/<i>`,
  message "move needs at, rotation or scale".
- A `dialogue-choice` with no `text` writes the text `...`, as a line does.
- `create ability` on a ruleset that lists no ability document is `bad_value`
  at `/ops/<i>/rules`.
- The copy-ruleset locale dedupe appends `-x` to a key that two copied
  documents would share; the slug prefix makes this unreachable today.
- `compile` builds `Built { commands, handles }` per operation and binds the
  handles per B-C1: the first part to need a handle binds it.

T103f adds `on` (`intent/pages.rs`): one event page in T053's B-10 shape, a
`Graph` document whose entry is a `Death` (subject a placement, a prefab, a tag
or the explicit `Any`) or a `QuestStateChange`, with the `if` calls as `Check`
nodes and the `do` steps as `Action`/`Wait` nodes. Calls and triggers come
from `crpg_data::page_checks()` and `page_actions()` plus the first
`Document::Actions` of each namespace in document key order: `if` takes
`page_checks()` then the kept documents' `checks`; `do` takes
`page_actions()` then, per kept document in key order, its `actions` then its
`operations`; `when.trigger` accepts the two built-in words and each kept
document's `trigger_id` (`Trigger::Custom`). Never a table here, so a new
declared action needs no change in `crpg-edit`. `on` runs its
checks in W1's member order (`as`, `slug`, `area`, `when`, `if`, `do`), draws
its ids (the page, then one per `if` call, then one per `do` step), and builds
`Ci -true-> Ci+1`, `Ck -true-> A1` and `Ai -next-> Ai+1` with no `false` edge.
A page with `area` is inserted into that area's `triggers.json`, which is
created when absent; with no `area` the page goes into the campaign entry
area's `triggers.json` the same way (created when absent).

Contract readings T103f made that the contract does not spell out:
- `when.trigger` that is neither word is `unknown_kind` at
  `/ops/<i>/when/trigger`, message `unknown trigger <word>`.
- The exactly-one hint is `on with exactly one of subject, tag or any`.
- A `tag` that is the empty string counts as not given, as `any: false` does.
- A `when` member the trigger does not take is refused before the
  exactly-one rule and before a missing `quest` or `state`; presence is
  `is_some`, and `any` counts when true. The hint lists the members that
  trigger does take.
- A missing `quest` or `state` is `bad_value` `on needs <member>` at
  `/ops/<i>/when/<member>`, hints `on with quest, a reference to a quest` and
  `on with state, a reference to a state of the quest`.
- A state of another quest is `bad_value` `<ref> is a state of another
  quest` (hint `on with state, a state of the same quest`) in `when` and in a
  `quest.set`/`quest.is` `state` argument; a `state` that is no quest state at
  all is `wrong_ref_kind` (B-F2), since B-E2's `bad_value` names only "one of
  its states".
- Call pointers are `/ops/<i>/if/<j>/…` and `/ops/<i>/do/<j>/…` (the step
  index counts waits): the unknown call is at `…/call`, an argument at
  `…/<param>`. The messages are `unknown check <id>`, `unknown action <id>`,
  `on has no member <m>` and `on needs <param>`.
- Arguments are checked in the order B-E2 lists: members that are no
  parameter, then missing required parameters (declaration order), then values
  in declaration order. The unknown-member hint lists `call` and the
  parameters.
- An empty `do` is `bad_value` `on needs do` at `/ops/<i>/do`, so the typed
  empty list and a plan with no `do` read alike.
- An omitted slug is `as`, else `graph`, made free with `-2`, `-3`.
- With no `area`, the entry area is resolved from `Campaign.entry.area` after
  `slug` and before `when`: a missing entry area is `unknown_ref` at
  `/ops/<i>/area` (`the campaign entry area <ULID> does not exist`, hint `on
  with an entry area that exists, or give area on the page`), and one of
  another kind is `wrong_ref_kind` there (`<ULID> is of kind <kind>; expected
  area`, hint `on with a reference to area`).
- `value_type` conversion for `fixed`, `integer`, `unsigned`, `bool`, `text`
  and the refused `list`/`map` has no caller among today's declared actions
  (all take object references), so it is covered by unit tests in `pages.rs`.
- In a plan a step with a `call` member is a call (a `wait` member is then an
  argument); a step with only `wait` is a wait. `write_plan` refuses an
  argument named `call` with a `Malformed` error, since it could not be read
  back. The nested pointers (`/ops/<i>/when/<m>`, `/ops/<i>/do/<j>/wait`) are
  the contract's "at it".
- `intent/mod.rs` carries one added line of module documentation naming
  `pages.rs`.

Contract readings T214a made that the contract does not spell out:

- **File-name addressing (Reading 1).** `crpg.actions/1` has no id or slug, so
  `actions:<name>` names `actions/<name>.json` by file name, not by namespace:
  `refs::resolve_package` intercepts exactly `Ref::Slug { kind: "actions" }` for
  `set`, `add` and `remove`, and those take the package path with `""` prefix
  and `EditTarget::Document`; every other operation reaches `resolve_ref`,
  whose `Slug` arm first refuses kind `actions` as `wrong_ref_kind` whether or
  not the file exists. A missing (or invalid) `actions:<name>` file is
  `unknown_ref` at `/ops/<i>/what`, message `no actions document at
  actions/<name>.json` (B6).
- **The `create actions` recipe (B1–B4).** The slug is checked in order:
  absent, then `crpg_data::is_id_part`, then engine namespace, then an existing
  document at `actions/<slug>.json`, then an existing document declaring that
  namespace; every refusal is `bad_value` at `/ops/<i>/slug` and draws no id.
  Its `set` entries compile as synthetic `set` operations on `actions:<slug>`
  against the staged copy, re-pointed by `set_pointer`, and the writer
  (`edit_document`) judges validity, so a broken package edit is `edit` at
  `/ops/<i>` with the `EditError::Pointer` carried unchanged (B7).
- **Declared vocabulary (B8–B12).** `pages.rs` builds one `Vocabulary` at the
  top of `compile_on` from the staged campaign: the first actions document per
  namespace in document key order, preserving each document's authored order;
  a later document with the same namespace adds nothing. A check in `do`, an
  action or operation in `if`, and a trigger as a call are unknown because the
  lists stay separate; declared signatures reach `compile_call`'s `scalar`
  path for text, integer and other scalar types, while `list`/`map` are still
  refused. A declared trigger builds `Trigger::Custom { id }` and then accepts
  only `trigger` in `when`; the unknown-trigger hint appends the kept trigger
  ids to `death` and `quest_state_change`.
- **End-to-end boundary (Reading 12).** `crpg-edit` and `crpgc validate` write
  a declared check/action/operation or custom-trigger page cleanly and report
  no `validate` finding; `validate_runnable` reports a custom trigger as
  `unsupported_trigger`; the host `compile` still refuses at stage 5 (declared
  check/action), stage 4 (operation in `do`, "pages cannot call operations")
  and stage 3 (custom trigger), lifted by F13, F0i-2 and F14/F15. Receipts
  carry `crpg_data::validate` only (B14).

## Spec §11.2 deviation: a pure save plan

Spec §11.2 sketches `save(&self) -> Result<Vec<PathBuf>>`. T058 replaces it
with `save_plan()` (paths to write with exact bytes, and paths to remove,
relative to the saved baseline) and `mark_saved(&plan)`. That keeps the
library I/O-free like `crpg-data`. Writing, ordering and atomic replacement
belong to T059 and T060 (T058 Decisions, answer 7). The spec text is
unchanged.

## Planned

- **T059** `crpgc apply`: the JSON form of `EditCommand` (T058 Decisions,
  answer 4), ID generation from host entropy, the open preflight, and file
  writes.
- **T060–T068** editor views through the bridge. Typed dialogue, quest and
  graph commands are added only when their editors (T066, T067, T074) show
  the generic form is not enough (answer 12).
- **D03 / T085** privileged live edits of a running session. These are out of
  scope here; `crpg-edit` edits authored data only.
- Measured optimisation of the per-command clone and re-index, with a
  D06-style workload (answer 14), never with a second validator.

## Agent log

- 2026-10-04 (UTC) · claude-code + T058 · Wrote the crate's architecture doc with its first code: its position above `crpg-data`, what exists versus what is planned, the structural-blocks/semantic-reports split, the no-migration rule and the spec §11.2 save deviation, so T059 and T060 build on the document rather than reinterpret it.
- 2026-12-02 (UTC) · opencode-go/deepseek-v4.1-flash + T103b · Added the `RecordAsset` section and moved the command count to ten, so the two-lock write, its single undo entry and its narrow protection exemption are described where the other command semantics live.
- 2026-12-02 (UTC) · opencode-go/deepseek-v4-pro + T103c · Added the "Intent layer (T103)" section and counted the two new public modules, so the operation layer's single-batch compile, schema-derived typing, integer-only decimals and the `crpg.plan/1` codec are described next to the document model they extend.
- 2026-12-03 (UTC) · claude-code/sonnet-5.5 + T103d · Added a paragraph on `rename`, `delete` and `import`, so the delete set, the users' source and the detach rule are described next to the rest of the intent layer.
- 2026-12-06 (UTC) · claude-code/sonnet-5.5 + T103e · Added a paragraph on `create` and the world operations, so the recipe staging, the handle binding and the free short-name and key rule are described next to the rest of the intent layer.
- 2026-12-06 (UTC) · claude-code/sonnet-5.5 + T103e fix A · Recorded the contract readings the first attempt made silently (create member table, move with no part, choice default text, ability with no ability, locale dedupe, handle binding), so a later reader finds them here and not in the code.
- 2026-12-06 (UTC) · claude-code/sonnet-5.5 + T103f · Added a paragraph on `on` and listed the contract readings the part made, so the page shape, the check order and the choices the contract leaves open are described next to the rest of the intent layer.
- 2026-12-26 (UTC) · opencode-go/deepseek-v4.1-flash + T215 · Made the `on` page with no `area` land in the campaign entry area's `triggers.json` (created when absent) and recorded its two entry refusals and the removed free-standing slug path arm, so the architecture matches the one storage path `on` now has.
- 2026-12-26 (UTC) · opencode-go/deepseek-v4.1-flash + T216 · Recorded the from-less `create ruleset`: a minimal ruleset, ability and outcome table with id order `[ruleset, pool, ability, table]` and the neutral defaults, so the blank starting ruleset is described beside the copy path it falls back from.
- 2026-12-26 (UTC) · opencode-go/deepseek-v4.1-flash + T214a · Recorded `create actions`, file-name `actions:<name>` addressing limited to `set`/`add`/`remove`, the declared vocabulary and custom triggers in `on`, and Reading 12's end-to-end refusals, so later package and page work keeps the same file-name path and first-document rule.
