# crpg-edit — agent contract

Read the root rules, [POST-T018-RULES](../../tasks/POST-T018-RULES.md) and
[T058](../../tasks/T058.md). T058 holds the exact public API, the §5.3
algorithm and precedence, the §6 history rules, the §7 save rules and the
user's Decisions, which are normative. Also read [T058a](../../tasks/T058a.md)
for the `crpg-data` primitives this crate is built on. Architecture:
[crpg-edit](../../docs/architecture/crpg-edit.md). This document describes
the T058 headless document, command, undo and validation API.

## Public surface

Modules `command`, `document`, `error`, `intent` and `plan`, plus the private
`history`. Every public item is re-exported at the root by name (no glob
re-export). T058 §3 is exhaustive. Adding a public item, trait, subscription
or callback API, filesystem function, ID generator, serde derive, command wire
format or merge/coalesce API needs a new approved contract.

- `command`: `EditTarget` (`Document(path)`, `Object(id)`) and the closed
  ten-variant `EditCommand`.
- `document`: `MAX_BATCH_COMMANDS` (1,024), `MAX_POINTER_BYTES` (4,096),
  `MAX_VALUE_BYTES` (1 MiB), `MAX_DOCUMENT_BYTES` (4 MiB), `MAX_UNDO_ENTRIES`
  (256), `MAX_HISTORY_BYTES` (32 MiB); `CampaignDocument` (`open`, `campaign`,
  `canonical_files`, `revision`, `apply`, `apply_batch`, `undo`, `redo`,
  `undo_depth`, `redo_depth`, `history_bytes`, `validate`, `save_plan`,
  `mark_saved`); `ChangeKind`, `PathChange`, `CommandReceipt`, `SavePlan`.
- `error`: `EditLimit` and the 16-variant `EditError`, with pinned lowercase
  `Display` text (T058 §3.3) and no error source.
- `intent`: the operation layer above `EditCommand` (ADR-0038 §C). The
  thirteen `Op` variants and their structs (T103c ships `Set`, `Add`, `Remove`,
  `Text`, T103d `Rename`, `Delete`, `Import`, T103e `Create`, `Place`, `Move`,
  `Start`, `Connect`, T103f `On`), `Ref`, `compile` and
  `apply_ops`, `Compiled`, `OpReceipt`, the closed `OpCode`/`OpError` set and
  `diagnostic_hint`.
- `plan`: the `crpg.plan/1` codec — `PLAN_SCHEMA`, `parse_plan`, `write_plan`
  (W1, W2; every operation).

## Invariants

1. **Atomic.** Every `Err` from `apply`, `apply_batch`, `undo`, `redo` and
   `mark_saved` leaves `canonical_files()`, `campaign()`, `revision()`, both
   stacks, `history_bytes()` and the saved baseline exactly as they were.
   All work happens on a working copy that is installed only at commit.
2. **Precedence is contract.** Per command: input caps, resolution,
   protection, mutation, document cap, structure (`campaign_index`),
   identity. First failure wins, and a batch reports the failing command's
   index. Do not reorder the steps.
3. **Exact undo bytes.** An entry stores the canonical bytes before and after
   every changed path. After `undo`, `canonical_files()` equals the map
   before the undone apply byte for byte. After `redo`, it equals the map
   after it.
4. **Redo invalidation.** Only a committed (non-no-op) apply clears redo. A
   failed or no-op apply, `undo`, `redo` and `mark_saved` never clear either
   stack. The revision counts commits, undos and redos only.
5. **Bounds.** After each commit, evict the oldest undo entry while
   `undo_depth() > MAX_UNDO_ENTRIES` or `history_bytes() > MAX_HISTORY_BYTES`.
   An entry larger than the history cap on its own is refused
   (`HistoryTooLarge`) before commit, so the newest entry always survives
   and every successful apply can be undone once.
6. **One implementation of everything structural.** JSON parsing, pointer
   decoding, typed decoding, the index, the writer's structural checks and
   semantic validation are `crpg-data`'s (`edit_document`, `pointer_tokens`,
   `campaign_index`, `write_document`, `read_document`, `validate`). This
   crate has no parser, pointer decoder, index builder or validator.
7. **Structural failures block; semantic findings report.** Receipts carry
   `crpg_data::validate` and nothing else. A dangling reference never
   refuses a command.
8. **Caller-supplied ids.** Every new object id comes from the caller. An
   existing object's id never changes (`IdentityChanged`).
9. **No migration.** No call to a migration API. `read_document` is used only
   on bytes this crate wrote itself (undo/redo). Every document written
   carries its current tag.
10. **No I/O, no clock, no entropy.** Ordered tree collections, `Vec` and
    `VecDeque` only. No unordered hash collections, clocks, threads,
    environment reads, randomness, floating-point types or OS branches.
    `CampaignDocument` is plain owned data, `Send + Sync` (tested).
11. **Operations are compiled, never applied piecemeal** (B-C1, B-C2).
    `compile` runs every operation's checks against a private stage copy (so
    later operations see earlier ones) and `apply_ops` applies the whole list
    with one `apply_batch` — one undo entry. Compile failures change nothing.
12. **Types come from the generated schemas** (Reading 7); no field table.
    Field typing, reference leaves (`x-ref-kinds`), fixed-point decimals
    (`x-fixed-point`) and text fields (`x-locale-key`) are read from
    `crpg_data::generated_schemas()` through `parse_json`.
13. **`RecordAsset` is the only lock writer** (B-R2).

## Dependencies

Exactly the approved T058 manifest (T058 §8 with Decisions answer 3):
normal path dependencies `crpg-core`, `crpg-data` and `crpg-rules`, and the
workspace `proptest` as the only dev-dependency. No external normal
dependency, and no JSON, version-range or error-derive crate. `ALLOWED` in
`tools/lint/deps.py` is a ceiling, not an approval. Any new edge, including a
dev edge or a feature, needs its own approved record.

## Known traps

- **Never trust the opened index.** `open` drops `LoadedCampaign::index` and
  derives its own with `campaign_index`. The index is re-derived after every
  command, never patched by hand.
- **Never add a typed command that bypasses `edit_document`.** Typed
  conveniences (`PlaceInstance`, `MovePlacement`) build a pointer edit and go
  through the same call. A new typed command needs an editor that shows the
  generic form is not enough (T058 Decisions, answer 12).
- **`RecordAsset` is the only lock writer.** It is exempt from the lock-path
  protection for exactly `assets/assets.lock` and `campaign.lock`, writes the
  entry and then the matching `assets_lock` digest, and both locks change in
  one undo entry. Every other command keeps its `Protected` refusal on them.
- **Never let semantic findings block** apply, undo, redo or save.
- **Never generate ids** or read a clock, even for convenience in tests.
- An object-relative pointer is decoded with `pointer_tokens` before the
  index pointer is prefixed, so `slug` is `InvalidPointer` and is never read
  as part of the prefix. A pointer the decoder refuses is "not protected".
  The same refusal then surfaces from the mutation step.
- Lock paths are required files, so resolution reports `PathExists` for a
  create or rename onto them before protection is reached (see the T058
  completion record).
- The no-op test compares canonical maps, not typed documents. A no-op
  returns `Ok` with empty `changes` and the unchanged revision.
- The property suites use a fixed proptest seed, so each run is reproducible.
  Retain any regression seed file a failure produces.
- Fixture bytes are embedded read-only with `include_bytes!` by explicit
  path. No test writes a file.
- **`diagnostic_hint` is an exhaustive `match` over `DiagnosticCode`.** A new
  code in `crpg-data` must land in the same PR as its `Some`/`None` arm here,
  or the build breaks (B-H2, T103).
- **A bare fraction never reaches `compile` from a plan.** `parse_plan`
  replaces every `JsonValue::Decimal(t)` with `Text(t)` (B-P2), and `write_plan`
  always writes the quoted form. `compile` still reads a typed `Decimal(t)` as
  `Text(t)` (B-S4), so a caller may hold either; the outcome is identical.
- **`delete` users come from `explain_object`, never a second walker.** The
  delete set is the object's index subtree plus an area's `placements.json` and
  `triggers.json`; a user is an inbound reference whose pointer lies outside
  it. `detach` reads each user's position from the schema walk (`schema.rs`):
  list member, map entry or non-required member is removed, a required
  nullable one is set to null, and a required non-null one blocks the delete.
  Detach commands run per file, last index first, so removals in one list do
  not shift each other. `rename` writes text through `fields::compile_op`'s
  `text` path; `import` only records, the host supplies the digest.
- **`create` recipes build typed documents and stage them as they go.**
  `intent/recipes.rs` builds each document at its current tag with `_note`
  absent, stages the object's documents and inserts, then parent edits, then
  locale writes (key order, through `fields::compile_op`'s `text` path on the
  staged copy), then the `set` entries, each as a synthetic `set` whose
  failure pointer is rewritten to `/ops/<i>/set/<escape(key)>` plus the path
  inside its value. Handles bind in the driver only after the operation's
  commands stage (`Built.handles`), so a recipe never sees its own handle. A
  new kind adds its member list to `takes`, its ids to B-ID's order and a
  test; it never writes a second key or slug generator. `actions` draws no id
  and binds no handle; its slug is the namespace and file name, and its `set`
  entries address `actions:<slug>`. The from-less `ruleset`
  is the one recipe that writes companion documents (ability and outcome
  table), and its child slugs are made free against their kind and directory
  with `-2`, `-3`, ….
- **`on` reads calls from `page_actions()`/`page_checks()` and package
  declarations.** `intent/pages.rs`
  builds the page (entry, `Check` then `Action`/`Wait` nodes, `true` edges
  from the checks, `next` edges between steps) from T053a's types and the
  declared signatures; calls and triggers come from the built-ins plus the
  first actions document per namespace (document key order), and only `set`,
  `add` and `remove` take `actions:<name>`. Do not add an action table or a
  second node shape here.
  Ids are drawn page, checks, steps and only after every check passes. A new
  declared parameter type needs a `scalar` arm and a test; declared signatures
  now reach `scalar`, tested in `tests/intent_actions.rs`, while `list`/`map`
  stay refused.
  A no-area page is stored in the entry area's triggers, never as a standalone
  graph.
- **Never hand-write a field table.** The schema walk in
  `intent/schema.rs` is the single source of field types; add a keyword to a
  schema (in `crpg-data`), not a field list here.
- The `OpError` `Err` variant is deliberately large (it carries `EditError`
  unchanged, Reading 9). Keep the `#![allow(clippy::result_large_err)]` on
  `intent/mod.rs` and `plan.rs`; do not box the error.
- The DoD `rg` in T058 §12 covers this whole directory, this file included.
  Keep the listed words out of prose here too.

## Verification

Pinned toolchain, default features and normal test profile, on Windows/MSVC
and genuine Linux/GNU:

```text
cargo test -p crpg-edit --test commands --locked
cargo test -p crpg-edit --test history --locked
cargo test -p crpg-edit --test save --locked
cargo test -p crpg-edit --test command_sequences --locked
cargo test -p crpg-edit --test mvp_authoring --locked
cargo clippy -p crpg-edit --all-targets --locked -- -D warnings
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
python tools/lint/deps.py
python tools/lint/determinism.py
python -m unittest discover -s tools/lint -p "test_*.py"
cargo deny check
git diff --check
cargo test -p crpg-edit --locked
```

Never weaken an existing test to make a build pass.

## Agent log

- 2026-10-04 (UTC) · claude-code + T058 · Wrote the crate's first working contract with its first code: the exact surface, the atomicity, precedence, history and no-migration invariants, the approved dependency set and the traps, so T059 and the editor views extend the document rather than route around it.
- 2026-12-02 (UTC) · opencode-go/deepseek-v4.1-flash + T103b · Recorded the tenth command, `RecordAsset`, as the one lock writer with its narrow protection exemption, so later commands cannot copy the exemption or split the two lock writes.
- 2026-12-02 (UTC) · opencode-go/deepseek-v4-pro + T103c · Recorded the `intent` and `plan` modules on the surface, added the three operation-layer invariants and the intent traps, so the layer's single-batch apply, schema-derived typing and lock-writer rule are documented where the other invariants live.
- 2026-12-03 (UTC) · claude-code/sonnet-5.5 + T103d · Added the `delete` users/detach trap and the `rename`/`import` notes, so later operations reuse the one inventory and the schema walk rather than adding a second reference walker.
- 2026-12-06 (UTC) · claude-code/sonnet-5.5 + T103e · Added the `create` recipe trap (staged build order, `set` pointer rewrite, handles bound by the driver) and moved the surface to every operation but `on`, so the next recipe or world operation extends the same path.
- 2026-12-06 (UTC) · claude-code/sonnet-5.5 + T103f · Moved the surface to every operation including `on` and added the `on` trap (signatures from `crpg-data`, id order, `scalar` coverage), so the next declared action or trigger extends the same path.
- 2026-12-26 (UTC) · opencode-go/deepseek-v4.1-flash + T215 · Extended the `on` trap to say a no-area page is stored in the entry area's triggers, never as a standalone graph, so later page work keeps the single insert-or-create path.
- 2026-12-26 (UTC) · opencode-go/deepseek-v4.1-flash + T216 · Noted that the from-less `ruleset` recipe is the one `create` that writes companion documents and that its child slugs are made free, so later recipes extend the same free-slug helper.
- 2026-12-26 (UTC) · opencode-go/deepseek-v4.1-flash + T214a · Recorded `create actions`, file-name `actions:<name>` addressing limited to `set`/`add`/`remove`, and `on`'s declared vocabulary and custom triggers, so later package work keeps the single filename path and first-document rule.
