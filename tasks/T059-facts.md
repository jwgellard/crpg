# T059-facts — fact sheet for `crpgc apply` (`crpg-cli`)

Doc-only. Facts with `path:line` citations; no designs.

## 1. Requirements

- ADR-0038 §W title: "The `crpg.plan/1` wire format and `crpgc apply` (T059)" (`docs/adr/0038-authoring-ux.md:309`).
- W1: a plan is one JSON document `{"schema":"crpg.plan/1","ops":[…]}`; each op object's `op` member names a C3 operation and the other members are that operation's named fields (`docs/adr/0038-authoring-ux.md:311`); example shape at `docs/adr/0038-authoring-ux.md:316-324`.
- W2: codec lives in `crpg-edit` beside `intent` and reads JSON only through `crpg-data`'s reader; if no suitable public reader exists T103 stops and a `crpg-data` task adds it; number literals in fixed-point fields are handed to C6 as text (`docs/adr/0038-authoring-ux.md:327-331`).
- W3: `crpgc apply <campaign-root> <plan-path|-> [--dry-run] [--json]`; ids from host entropy; run is all-or-nothing (save plan + imported assets); `--dry-run` compiles and applies in memory and writes nothing; exit 0 committed (or dry-run succeeded) even with diagnostics, 1 refused nothing written, 2 usage (`docs/adr/0038-authoring-ux.md:332-338`).
- W4: `--json` output is one canonical object `{"ok","dry_run","handles":{name:ulid},"changed":[{"path","kind"}],"diagnostics":[…each with "hint"…],"error":OpError|null}`, bounded to changed paths and diagnostics; without `--json`, one line per change and per problem (`docs/adr/0038-authoring-ux.md:339-342`).
- W5: `crpgc help [<command>|op <op>]` prints each command's usage and each operation's 3–4 sentence description with one example; every example is applied by a test against a template campaign and must succeed (`docs/adr/0038-authoring-ux.md:344-346`).
- W6: `crpgc schema` accepts every document kind's stem (all 23 files, plus `plan`) (`docs/adr/0038-authoring-ux.md:348-349`).
- U-T059-1: W3 all-or-nothing, proven by a failure injected between writes (`docs/adr/0038-authoring-ux.md:636`).
- U-T059-2: `--dry-run` writes nothing and prints the same receipt as the real run except ids (`docs/adr/0038-authoring-ux.md:637`).
- U-T059-3: every `help` example applies (W5) (`docs/adr/0038-authoring-ux.md:638`).
- U-T059-4: M3 and M4 pass (`docs/adr/0038-authoring-ux.md:639`).
- M3 pass rule for T103 + T059 (all must hold: no `worse` cell, valid/playable ≥ 48/50 and ≥ 9/10 per brief, ≤ 1 timeout, step means ≤ 70% baseline, failed calls ≤ 50%, no final state with named diagnostics) (`docs/adr/0038-authoring-ux.md:580-591`).
- M4 held-out brief `campaign-story` run on both designs (`docs/adr/0038-authoring-ux.md:593-597`).
- M1 candidate design run uses `--tools tools-intent.txt` listing `new campaign`, `apply`, `help`, `validate`, `explain`, `schema`, `play` (`docs/adr/0038-authoring-ux.md:568-572`).
- Authoritative contracts: T103 owns C/W1–W2/A6; T059 owns W3–W6 (`docs/adr/0038-authoring-ux.md:823`).
- Consequences: `crpg-cli` → `crpg-edit` is a new edge for T059; `ALLOWED` gives `crpg-cli` no row limit (`tools/lint/deps.py:70`); T059 records it (`docs/adr/0038-authoring-ux.md:842-843`).
- `crpg-edit` architecture lists T059 as planned: JSON form of `EditCommand`, ID generation from host entropy, open preflight, file writes (`docs/architecture/crpg-edit.md:119-121`).
- Implementation plan T059 row: crate `crpg-cli`, prerequisites T058, T101 (and T103 if kept), "`crpgc apply` over the command API; its JSON format follows the T011 ADR" (`docs/IMPLEMENTATION_PLAN.md:323`).
- Consequences table: T059 `crpgc apply`, `help`, `schema` stems — crate `crpg-cli`, must pin W3–W6 and U-T059, depends on T103 (`docs/adr/0038-authoring-ux.md:900`).
- Consequences table: T103 intent layer (may split ops/codec) — crate `crpg-edit`, must pin C1–C10, W1–W2, A6, U-T103, depends on D1 (`docs/adr/0038-authoring-ux.md:899`).
- Owning crates for authoring UX: `crpg-edit` (intent, codec, `RecordAsset`), `crpg-cli` (`apply`, `new campaign`, `help`, `schema` stems) (`docs/adr/0038-authoring-ux.md:827-828`).
- Platform: every C, W, K, A2 check runs on Windows and Linux headless without Godot; GUI is Windows (`docs/adr/0038-authoring-ux.md:845-846`).
- M2 scorer erratum must land before M3 comparison; baseline re-scored from stored logs (`docs/adr/0038-authoring-ux.md:574-578`).
- A4: host copies the imported source into `assets/<class-dir>/<as>.<ext>` as part of the same all-or-nothing write as the documents (W3) (`docs/adr/0038-authoring-ux.md:435-438`).
- C9: `OpError` is `{ op, code, pointer, message, hint }` with the closed code set; `edit` carries a T058 `EditError` with the failing command's index; diagnostic hints come from a code-to-hint table in `intent` (`docs/adr/0038-authoring-ux.md:296-304`).
- C6: fixed-point field values are decimal author units parsed with `Fx16_16::from_str`; receipt reports stored values in the same units (`docs/adr/0038-authoring-ux.md:280-284`).
- C7: field is an object-relative JSON Pointer; unknown field is `unknown_field` with closest schema field names as hint (`docs/adr/0038-authoring-ux.md:286-288`).
- C4: references may use `@name`, `<kind>:<slug>`, or a 26-char ULID; stored data always holds the ULID (`docs/adr/0038-authoring-ux.md:259-264`).
- C1: `intent` module in `crpg-edit` compiles an ordered op list into `EditCommand`s and applies with one `apply_batch`; `EditCommand`/receipts/undo unchanged except `RecordAsset` (A6) (`docs/adr/0038-authoring-ux.md:225-228`).
- C2: `compile` reads only `doc` and `ops`, pulls new ids from `fresh` in pinned order; `apply_ops` is compile plus `apply_batch` (`docs/adr/0038-authoring-ux.md:230-238`).
- C8: delete blocked while used (`referenced`) unless `detach: true`; required single reference cannot be detached (`docs/adr/0038-authoring-ux.md:290-294`).
- C5: recipes scaffold (never blank) for kinds including `world`, `area`, `creature`, `item`, `dialogue`, `quest`, `encounter`, `ruleset` (`docs/adr/0038-authoring-ux.md:266-278`).
- A6: `RecordAsset { path, record: Option<AssetRecord> }` (`None` forgets) added by T103 because lock documents are protected (`docs/adr/0038-authoring-ux.md:443-447`).
- I8: editor "Apply plan…" loads a `crpg.plan/1` file (W1), shows dry-run receipt, applies as one undo step (`docs/adr/0038-authoring-ux.md:208-211`).
- P4 equality rule: every authoring capability exists first as a command-layer operation (C) and a `crpgc` form (W); GUI emits the same operations an agent writes (`docs/adr/0038-authoring-ux.md:138-142`).
- R1 (D83): GUI is one client of the operation layer and read side; no authoring capability exists only in the GUI (`docs/adr/0038-authoring-ux.md:694-700`).
- §R (R1–R10, `docs/adr/0038-authoring-ux.md:687-820`) contains no reference to T059 or W; none of R1–R10 revises the plan format, exit codes, JSON output, or dry-run.

## 2. `crpg-cli` today

- Subcommand dispatch in `parse_args` handles `replay`, `validate`, `migrate`, `new`, `schema`, `explain`, `fmt`, `lock`, `run`, `demo`, `play` — eleven, none named `apply` (`crates/crpg-cli/src/main.rs:255-276`); ADR states the same (`docs/adr/0038-authoring-ux.md:38-39`).
- Modules: `mod apply; mod combat_apply; mod demo; mod play;` (`crates/crpg-cli/src/main.rs:13-16`).
- `src/apply.rs` is the provisional reference-intents module for `crpgc replay` (`spawn_at`/`timeline`/`draw`/`despawn`), not a command; `reference_intents()` returns `ApplyInput` (`crates/crpg-cli/src/apply.rs:1,22`).
- `combat_apply` is the private combat-intent adapter (`docs/architecture/crpg-cli.md:87-97`).
- Exit codes: `0` success, `1` domain failure, `2` usage (`crates/crpg-cli/AGENTS.md:20-23`; `crates/crpg-cli/src/main.rs:193-206` `CliError::exit_code`).
- Usage errors print exactly `crpgc: usage: <syntax>\n` for recognized commands (`crates/crpg-cli/src/main.rs:43-46`).
- `validate` plain mode prints `Display` lines to stderr, stdout empty; `--json` writes the canonical diagnostic array to stdout (`[]\n` when clean), stderr empty (`docs/architecture/crpg-cli.md:443-446`); exit 0 no Error, 1 I/O/structural/semantic Error, 2 usage (`docs/architecture/crpg-cli.md:413-415`).
- `--json` may appear once either side of the root; duplicate/extra/unknown/missing are usage exit 2 (`docs/architecture/crpg-cli.md:418-421`).
- Architecture "Today versus planned" table lists shipped subcommands and notes remaining `pack`/`diff` planned; no `apply`/`help` row (`docs/architecture/crpg-cli.md:391-403`).
- `apply` module documented as provisional reference intents, caller-owns-payload (`docs/architecture/crpg-cli.md:78-86`).
- crpg-cli AGENTS.md invariants 3 (exit codes) and 4 (reference apply) (`crates/crpg-cli/AGENTS.md:20-35`).
- Dependencies (Cargo.toml): `crpg-core`, `crpg-data`, `crpg-sim`, `crpg-testkit`, `serde_json` (workspace), `same-file` (`crates/crpg-cli/Cargo.toml:7-24`).
- CLI-owned `io` diagnostic shape: `Error` severity, empty pointer, no fix, `cannot <op> <logical>: <kind>` (`crates/crpg-cli/src/main.rs:995-1011`).
- `canonical_json` is `crpg-data`'s serializer used for `--json` output (`docs/architecture/crpg-cli.md:445`).
- Plain mode: one data-owned `Display` line per diagnostic to stderr in returned order; stdout empty; clean run silent (`docs/architecture/crpg-cli.md:443-444`).
- JSON mode: complete vector through `crpg_data::canonical_json` to stdout (`[]\n` when clean); stderr empty (`docs/architecture/crpg-cli.md:444-446`).
- Collection `io` failures are the single CLI-owned diagnostic shape (`docs/architecture/crpg-cli.md:446-449`).
- Exit 0: campaign loads and has no `Severity::Error`; exit 1: I/O, structural load, or semantic Error; exit 2: usage (`docs/architecture/crpg-cli.md:413-415`).
- `--json` never promises JSON for an unparsable command line (`docs/architecture/crpg-cli.md:479-481`).
- `crpg-cli` AGENTS.md allowed deps note: `crpg-testkit`, `crpg-sim`, `crpg-core`, `serde_json`, plus `crpg-data` and `same-file`; ALLOWED grants everything except `crpg-godot` (`crates/crpg-cli/AGENTS.md:71-82`).
- Architecture "Today versus planned" table: no `apply`/`help` row; remaining `pack`/`diff` planned (`docs/architecture/crpg-cli.md:391-403`).

## 3. `crpg-edit` surface `crpgc` would call

- `EditCommand` closed nine-variant enum (`CreateDocument`, `DeleteDocument`, `RenameDocument`, `SetValue`, `InsertValue`, `RemoveValue`, `DeleteObject`, `PlaceInstance`, `MovePlacement`) and `EditTarget` (`Document(path)`, `Object(id)`) (`crates/crpg-edit/src/command.rs:4-82`).
- `CampaignDocument::open(campaign: LoadedCampaign)`, `canonical_files()`, `apply()`, `apply_batch(commands: Vec<EditCommand>)`, `undo`, `redo`, `validate`, `save_plan`, `mark_saved` (`crates/crpg-edit/src/document.rs:229,251-254,261-267,311-327,344-347,349-377`).
- `apply_batch` returns `CommandReceipt { revision, changes: Vec<PathChange>, diagnostics: Vec<Diagnostic> }` (`crates/crpg-edit/src/document.rs:72-83,266-309`); `PathChange { path, kind: Created/Modified/Deleted }` (`crates/crpg-edit/src/document.rs:52-70`).
- `SavePlan { revision, write: BTreeMap<SourcePath,Vec<u8>>, remove: BTreeSet<SourcePath> }` (`crates/crpg-edit/src/document.rs:85-94,349-368`).
- `EditError` 16 variants (`Invalid`, `BatchSize`, `InputTooLarge`, `MissingPath`, `PathExists`, `UnknownObject`, `WrongKind`, `Protected`, `Pointer`, `IdentityChanged`, `Rejected`, `HistoryTooLarge`, `NothingToUndo`, `NothingToRedo`, `StaleSavePlan`, `HistoryCorrupt`) (`crates/crpg-edit/src/error.rs:28-124`).
- crpg-edit AGENTS.md invariants: no parser, no I/O, no clock, no id generator; caller-supplied ids; semantic findings never block; lock documents and manifest `package`/`engine`/`requires` read-only; opening needs a `LoadedCampaign` (`crates/crpg-edit/AGENTS.md:32,52-68`; ADR `docs/adr/0038-authoring-ux.md:31-37`).
- No migration: `crpg-edit` never calls a migration API; `read_document` only on bytes it wrote itself (`docs/architecture/crpg-edit.md:97-106`).
- Spec §11.2 deviation: `save_plan()` + `mark_saved()` instead of `save()`; writing, ordering, atomic replacement belong to T059/T060 (`docs/architecture/crpg-edit.md:108-115`).
- Bounds: `MAX_BATCH_COMMANDS` 1024, `MAX_POINTER_BYTES` 4096, `MAX_VALUE_BYTES` 1 MiB, `MAX_DOCUMENT_BYTES` 4 MiB, `MAX_UNDO_ENTRIES` 256, `MAX_HISTORY_BYTES` 32 MiB (`crates/crpg-edit/src/document.rs:22-33`).
- `LoadedCampaign` fields `documents: BTreeMap<SourcePath,Document>` and `index: BTreeMap<Ulid,IndexEntry>` (`crates/crpg-edit/src/document.rs:96-101`).
- No `intent` module, `apply_ops`, `OpReceipt`, `OpError`, or codec exists in `crates/crpg-edit/src/` (`crates/crpg-edit/src/lib.rs:8-10` declares only `command`, `document`, `error`, `history`); planned by T103, not built (ADR `docs/adr/0038-authoring-ux.md:225-238,296-304,443-447`).
- T103-pinned shapes (planned, not built): `compile(doc, ops, fresh) -> Result<Compiled, OpError>`; `apply_ops(doc, ops, fresh) -> Result<OpReceipt, OpError>`; `OpReceipt { receipt: CommandReceipt, handles: BTreeMap<String,Ulid> }`; `OpError { op, code, pointer, message, hint }` (`docs/adr/0038-authoring-ux.md:230-238,296-304`).
- A6 (planned, not built): `RecordAsset { path: SourcePath, record: Option<AssetRecord> }` added to `EditCommand` by T103 (`docs/adr/0038-authoring-ux.md:443-447`).
- ADR C3 lists thirteen operations (`create`, `delete`, `rename`, `set`, `add`, `remove`, `text`, `place`, `move`, `start`, `connect`, `on`, `import`) and their `EditCommand` compilations (`docs/adr/0038-authoring-ux.md:240-258`).
- Reference resolution: `@name`, `<kind>:<slug>`, or 26-char ULID; handles bound once per list (`handle_reused`); receipt returns every handle's ULID (`docs/adr/0038-authoring-ux.md:259-264`).

## 4. Existing tests and fixtures

- `crates/crpg-cli/tests/` contains: `audit_gaps.rs`, `combat_replay.rs`, `demo.rs`, `explain.rs`, `fmt.rs`, `lock.rs`, `migrate.rs`, `play.rs`, `replay.rs`, `run.rs`, `scaffolding.rs`, `srd_replay.rs`, `validate.rs` (`crates/crpg-cli/tests/validate.rs:1`); no `apply.rs` or `help.rs` (absence verified against `crates/crpg-cli/tests/validate.rs:1`).
- All integration tests drive the built binary via `env!("CARGO_BIN_EXE_crpgc")` as a black box, asserting exit codes and exact stream bytes (`crates/crpg-cli/tests/validate.rs:19-21`).
- `tests/replay.rs` (T009b) black-box replay gate; `combat_replay.rs` (T016d) combat replay; `srd_replay.rs` combat_srd; `demo.rs` (T145); `play.rs` (T146) (`crates/crpg-cli/tests/validate.rs:1`).
- `tests/migrate.rs` (T012b) explicit-save wrapper; `scaffolding.rs` (T013 `new`/`schema`); `explain.rs`, `fmt.rs`, `lock.rs`, `run.rs` (T013) (`crates/crpg-cli/tests/validate.rs:1`).
- `tests/validate.rs` (T011b) read-only traversal + data validation; `audit_gaps.rs` (T127) crate-audit targets (`crates/crpg-cli/tests/validate.rs:1`).
- Tests are black-box first, seams second: `main.rs` unit tests cover parser matrices and injected I/O (`docs/architecture/crpg-cli.md:877-883`).
- No test generates a golden or mutates the source tree; checked-in inputs are read-only (`docs/architecture/crpg-cli.md:880-883`).
- `crpgc` binary name and path: `[[bin]] name = "crpgc", path = "src/main.rs"` (`crates/crpg-cli/Cargo.toml:26-28`).
- `tests/inputs/llm-trials/` and `tests/inputs/llm-trials-r2/` hold preserved accepted LLM bytes (`crates/crpg-cli/tests/inputs/llm-trials/creature.json:1`).
- Target-scoped goldens live in `crates/crpg-testkit/goldens/` (`combat_basic_*`, `replay_basic_*`, `srd_lite_*`); no crpg-cli apply golden exists (`crates/crpg-testkit/goldens/replay_basic_rust-1.98.0_x86_64-pc-windows-msvc_test-default.golden:1`).
- `crates/crpg-data/tests/fixtures/expected.json` and `migration_v1/expected.json` are consumed as test data (`crates/crpg-data/tests/fixtures/expected.json:1`).
- `crpgc schema` currently accepts 17 stems (`campaign`, `world`, `area`, `creature`, `item`, `dialogue`, `quest`, `faction`, `graph`, `placements`, `triggers`, `locale`, `variables`, `campaign-lock`, `assets-lock`, `placement`, `action-signature`) (`crates/crpg-cli/src/main.rs:558-579`).

## 5. Dependency edges

- `crpg-cli` Cargo.toml normal deps: `crpg-core`, `crpg-data`, `crpg-sim`, `crpg-testkit`, `serde_json` (workspace), `same-file` (`crates/crpg-cli/Cargo.toml:7-24`); `crpg-edit` is NOT listed.
- `ALLOWED` row `crpg-cli`: `(None, {"crpg-godot"})` — open allow-list except godot (`tools/lint/deps.py:70`).
- `ALLOWED` row `crpg-edit`: `({"crpg-core","crpg-data","crpg-rules"}, set())` (`tools/lint/deps.py:61`).
- `ALLOWED` row `crpg-server`: `(None, {"crpg-godot","crpg-edit"})` — server excluded from crpg-edit (`tools/lint/deps.py:69`).
- ADR: no new crate and no new external dependency decided; `crpg-cli` → `crpg-edit` is the new edge for T059 (`docs/adr/0038-authoring-ux.md:841-843`).
- `crpg-cli` AGENTS.md: ALLOWED table grants this crate everything except `crpg-godot`, so additions beyond listed deps are legal but need task-file justification (`crates/crpg-cli/AGENTS.md:77-82`).
- `crpg-server` row excludes `crpg-godot` and `crpg-edit` (`tools/lint/deps.py:69`).
- `crpg-edit` row allows only `crpg-core`, `crpg-data`, `crpg-rules` (`tools/lint/deps.py:61`); its AGENTS.md says ALLOWED is a ceiling, not approval (`crates/crpg-edit/AGENTS.md:73-78`).

## 6. Gaps and contradictions

- No `apply` subcommand exists in `crpg-cli` (`parse_args`, `crates/crpg-cli/src/main.rs:255-276`) though ADR W3 defines `crpgc apply` (`docs/adr/0038-authoring-ux.md:332`).
- No `help` subcommand exists (`parse_args`, `crates/crpg-cli/src/main.rs:255-276`) though W5 requires `crpgc help` (`docs/adr/0038-authoring-ux.md:344`).
- `crpgc schema` accepts 17 stems (`crates/crpg-cli/src/main.rs:558-579`) vs W6's all 23 plus `plan` (`docs/adr/0038-authoring-ux.md:348-349`); ADR notes 17 of 23 (`docs/adr/0038-authoring-ux.md:40-41`).
- `crpg-edit` has no `intent` module, `apply_ops`, `OpReceipt`, `OpError`, or codec (`crates/crpg-edit/src/` listing); all are "planned by T103, not built" (`docs/adr/0038-authoring-ux.md:225-238,296-304`).
- `crpg-edit` has no id generator and forbids entropy/clock (`crates/crpg-edit/AGENTS.md` invariants 8,10); W3's "ids from host entropy" must be supplied by the CLI host.
- `EditCommand` has 9 variants today (`crates/crpg-edit/src/command.rs:13-82`); ADR A6 adds `RecordAsset` (10th) via T103 (`docs/adr/0038-authoring-ux.md:443-447`).
- W2's codec reads JSON "only through `crpg-data`'s reader"; `crpg-edit` currently uses `read_document`/`write_document` (`crates/crpg-edit/src/document.rs:14-17`); availability of a suitable public reader is a T103 precondition that may stop T103 (`docs/adr/0038-authoring-ux.md:327-331`).
- W3 all-or-nothing (save plan + imported assets) vs migrate's explicitly bounded partial-write with no atomicity/rollback promise (`docs/architecture/crpg-cli.md:558-565`); T059 must implement its own transactional write discipline.
- W4's canonical JSON object shape (`ok`, `dry_run`, `handles`, `changed`, `diagnostics` with `hint`, `error`) is new; existing `--json` (validate) emits a bare diagnostic array (`docs/architecture/crpg-cli.md:444-446`).
- `crpg-cli` does not depend on `crpg-edit` yet (`crates/crpg-cli/Cargo.toml:7-24`), though ADR declares the edge for T059 (`docs/adr/0038-authoring-ux.md:842-843`).
- ADR W3 cites `docs/architecture/crpg-edit.md:119` for "ids from host entropy", but that line is the planned T059 item, not a spec (`docs/architecture/crpg-edit.md:119-121`).
- crpg-edit `save_plan`/`mark_saved` are pure; all file I/O and ordering belong to T059 (`docs/architecture/crpg-edit.md:108-115`).
- U-T059-2 requires dry-run receipt identical to real run "except ids"; implies compilation aside from entropy is deterministic.
- `crpg-edit` `apply_batch` is atomic on a working copy and returns `CommandReceipt` with diagnostics; T059 must map `EditError` (16 variants) to `OpError`/exit codes (`crates/crpg-edit/src/document.rs:266-309`; `crates/crpg-edit/src/error.rs:28-124`).
- `crpg-edit` `save_plan`/`mark_saved` are pure; T059 owns all file writes, ordering, and any atomic replacement (`docs/architecture/crpg-edit.md:108-115`).
- Host entropy for ids is not available in `crpg-edit` (no clock/entropy) (`crates/crpg-edit/AGENTS.md:65-68`).
- `crpgc` has no `help` subcommand today; W5 requires it (`crates/crpg-cli/src/main.rs:255-276`).
- `crpg-edit` has no `RecordAsset` variant yet; A6 is T103's addition (`crates/crpg-edit/src/command.rs:13-82`).
- Plan `schema` member must be exactly `"crpg.plan/1"` (W1) but no validation of it exists yet (`docs/adr/0038-authoring-ux.md:311`).
- W3's stdin form `<plan-path|->` requires reading the plan from stdin when `-`; no stdin-reading subcommand exists in `crpg-cli` today (`crates/crpg-cli/src/main.rs:255-276`).
- W4's `changed` entries are `{path, kind}` where `kind` is a `ChangeKind` (`Created`/`Modified`/`Deleted`) from `crpg-edit` (`crates/crpg-edit/src/document.rs:52-70`).
- W4's `handles` map is `BTreeMap<String,Ulid>` from `OpReceipt` (planned, T103) (`docs/adr/0038-authoring-ux.md:235-237`).
- `crpg-edit` `CommandReceipt.diagnostics` is `crpg_data::validate` over the result (`crates/crpg-edit/src/document.rs:81-82`).
- `crpg-edit` validates structurally at apply; semantic findings never block (`crates/crpg-edit/AGENTS.md:57-59`).
- `crpg-cli` is a thin consumer: no replay/edit semantics may live here; behavioural authority stays in lower crates (`docs/architecture/crpg-cli.md:64-68`).

## Agent log

- 2026-12-01 (UTC) · opencode-go/beam-free + T059-facts · Wrote the T059 fact sheet covering ADR-0038 §W/U-T059/M3 requirements, current crpg-cli surface, crpg-edit API, tests/fixtures, dependency edges, and gaps/contradictions.