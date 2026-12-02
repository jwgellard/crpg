# T059 — `crpgc apply`, `help`, `schema` stems (`crpg-cli`, with one `crpg-data` digest part; ADR-0038 §W W3–W6, A4, U-T059-1..4)

**Status: draft, 2026-12-02 (UTC). Not approved.** Written blind against
ADR-0038 (accepted, D83) and the draft T103 contract; no other T059 draft was
read. T103 is not approved either, so every T103 citation is by section name,
not line. The Claude architect writes the final contract; the user approves it.
Nothing here is approved.

Notation: `id(n)` is `Ulid::from_u128(n)`; its text is the 26-character
Crockford form. "The template" is `templates/starter-d6/` as T103g leaves it
(the combat_basic campaign minus the goblin creature, its placement and the
encounter; `hero-spawn` re-slugged `hero-start`). "The story plan" is
`crates/crpg-edit/tests/plans/u_t103_5.plan.json` (T103 B-G2). A bare `:N` is a
line of the file cited last in the same item.

## Task
Give agents and scripts the write half of the authoring surface: `crpgc apply
<campaign-root> <plan-path|-> [--dry-run] [--json]` reads one `crpg.plan/1`
document, supplies host-entropy ids, compiles and applies it in memory over
T103's `compile`/`apply_ops`, and commits the save plan and every imported asset
copy all-or-nothing (W3, A4), with W4's canonical JSON receipt or one text line
per change and problem. Add `crpgc help [<command>|op <op>]`, whose operation
examples are themselves applied by a test (W5), and extend `crpgc schema` to
every document stem plus `plan` (W6). The one missing lower primitive, hashing
import-source bytes into a `crpg-data::Digest`, is a one-crate `crpg-data` part.

## Parts
| Part | Crate | Scope | S-set | Goldens |
|---|---|---|---|---|
| T059a | `crpg-data` | public `digest_bytes` over the crate's existing BLAKE3 | no | none |
| T059b | `crpg-cli` | `apply` parser, plan read, host ids, in-memory apply, W4 receipt (text + JSON), refusals | no | none |
| T059c | `crpg-cli` | the on-disk transaction: stage, backup, install, rollback, `--dry-run`, import copies, U-T059-1 failpoint | no | none |
| T059d | `crpg-cli` | `help` command and operation reference, its examples | no | none |
| T059e | `crpg-cli` | six missing schema stems plus `plan`; the U-T103-5 play half | no | none |

Order: **a → b → c → d → e**, one branch and one PR, each part green before the
next. T059a starts now (it needs only today's `Digest`). T059b starts once
T103c is merged and T059a is green; T059c once T103d is merged and b is green;
T059d once T103f is merged and b is green; T059e once T103g is merged and d is
green. No part is S-set: no schema byte, version or migration changes, and no
workspace `Cargo.toml`, `deny.toml`, workflow or `crpg-contracts` edit
(`docs/IMPLEMENTATION_PLAN.md:86-98`). The crate manifest
`crates/crpg-cli/Cargo.toml` gains one path edge, which §1.4 does not serialize.

### T059a owns
- `crates/crpg-data/src/package.rs` (`pub fn digest_bytes`, beside
  `assets_lock_digest`; no schema or wire change), `crates/crpg-data/tests/asset_digest.rs` (new).
- `docs/architecture/crpg-data.md` (section "Source asset digest (T059a)"), `crates/crpg-data/AGENTS.md` (surface line and one trap).
- `goldens:` none.

### T059b owns
- `crates/crpg-cli/src/main.rs` (`Command::Apply`, `PlanPath`, `parse_apply`, dispatch, `mod plan_apply;`), `crates/crpg-cli/src/plan_apply.rs` (new: request, `HostIds`, receipt, in-memory apply, renderers), `crates/crpg-cli/Cargo.toml` (the `crpg-edit` path edge).
- `crates/crpg-cli/tests/apply.rs` (new).
- `docs/architecture/crpg-cli.md` (section "CLI contract (T059 `apply`)"), `crates/crpg-cli/AGENTS.md` (invariant 10 and the dependency note).
- `goldens:` none.

### T059c owns
- `crates/crpg-cli/src/plan_apply.rs` (commit half: `CommitFs`, transaction, asset copies, failpoint), `crates/crpg-cli/tests/apply_commit.rs` (new).
- `docs/architecture/crpg-cli.md` (section "Apply commit discipline (T059c)"), `crates/crpg-cli/AGENTS.md` (invariant 10 extended, one trap).
- `goldens:` none.

### T059d owns
- `crates/crpg-cli/src/help.rs` (new), `crates/crpg-cli/src/main.rs` (`Command::Help`, `HelpTopic`, `parse_help`, dispatch), `crates/crpg-cli/tests/help.rs` (new).
- `docs/architecture/crpg-cli.md` (section "CLI contract (T059 `help`)"), `crates/crpg-cli/AGENTS.md` (invariant 11).
- `goldens:` none.

### T059e owns
- `crates/crpg-cli/src/plan_schema.rs` (new), `crates/crpg-cli/schemas/plan.schema.json` (new source data), `crates/crpg-cli/src/main.rs` (the stem list and the `plan` branch), `crates/crpg-cli/tests/schema_stems.rs` (new), `crates/crpg-cli/tests/u_t103_5.rs` (new).
- `docs/architecture/crpg-cli.md` (section "Schema stems (T059e)"), `crates/crpg-cli/AGENTS.md` (the schema list line).
- `goldens:` none (`schemas/plan.schema.json` is new source data reviewed as content, not a golden).

## Readings
1. **Five parts, one crate each.** The digest primitive is `crpg-data`'s
   because `Digest` and BLAKE3 already live there; the rest are four tested
   slices of `crpg-cli`. *Rejected:* one large CLI part (a failure in the
   transaction would block the help/schema work); a separate task for the
   digest (an approval round for ten lines only this task uses).
2. **Hashing is a `crpg-data` function, not a new CLI dependency.** T103's
   §Reading 19 hands T059 the source digest; `Digest` is data's and BLAKE3 is
   already data's. *Rejected:* adding `blake3` to `crpg-cli` (a new external
   edge the ADR did not decide); requiring every plan to carry `digest`
   (contradicts T103 §Reading 19 and its Manager edits).
3. **The command module is `plan_apply`, not `apply`.** `src/apply.rs` is the
   provisional reference-intent vocabulary for `replay`
   (`crates/crpg-cli/src/apply.rs:1`). *Rejected:* renaming that module (it is
   frozen while the T009a fixture lives, `crates/crpg-cli/AGENTS.md:25-35`).
4. **All-or-nothing is stage → back up every target → install every target →
   clean up, with rollback on any failure.** It promises process-level
   all-or-nothing for a single commit failure, not crash recovery. *Rejected:*
   migrate's direct bounded rewrite (`docs/architecture/crpg-cli.md:558-565`);
   rename-only without backups (a failure after the first rename could not
   restore the old bytes).
5. **The transaction directory is inside the campaign root,
   `.crpgc-txn-<26-char-id>`.** Rename stays on one filesystem and the
   collector ignores the path (it is not a document family,
   `crates/crpg-data/src/validation.rs:288`). It is removed on success and on
   rollback. *Rejected:* the system temp directory (cross-device rename is not
   atomic and fails with `EXDEV`); a temp sibling per target (many names, no
   single cleanup).
6. **U-T059-1 injects through a debug-only environment variable,
   `CRPGC_TEST_FAIL_APPLY_AFTER`, counting completed installs.** The same
   algorithm also has a private `CommitFs` seam for unit tests. *Rejected:* a
   read-only target (not portable on Windows); a test-only Cargo feature
   (feature unification changes the build); a unit fake alone (does not prove
   real renames).
7. **W4's object is W4's six members; each diagnostic is `Diagnostic`'s six
   fields plus `"hint"`; `error` is an `OpError` object.** `edit` is
   `null` or `{"kind": <variant>, "message": <Display>}` so the variant is not
   lost. *Rejected:* `edit` as a bare Display string (T103 §Reading 9 keeps the
   variant for exactly this); putting host failures in `error` (W4 says
   `OpError|null`, so host failures are `io` diagnostics).
8. **Text output is a receipt on stdout: `created|modified|deleted <path>`,
   then each problem as the data `Display` plus `; hint: <hint>`.** A dry run
   starts with `dry-run: nothing written`. A refusal prints
   `refused: <OpError Display>`. *Rejected:* silent success (the author needs
   the change list); problems on stderr (splits one receipt across streams).
9. **Ids come from `crpg-cli` host entropy: wall-clock milliseconds, process
   id and a per-process counter, through `Ulid::from_parts`.** Core deliberately
   has no generator (`crates/crpg-core/src/ulid.rs:11-49`). *Rejected:* a fixed
   or NIL id (collides); a new random-number crate (H-dep); a clock in
   `crpg-edit` (forbidden, `crates/crpg-edit/AGENTS.md:65-68`).
10. **An imported asset is paired with its `ImportOp` by order.** A preflight
    `compile` with a scratch id source emits exactly one `RecordAsset { record:
    Some(..) }` per `import`, in operation order; T059 zips the two and copies
    `op.file` to the command's `path`. *Rejected:* a second class-to-directory
    table in the CLI (drift from T103 B-I1); deriving the path from the plan
    text (same table).
11. **`changed` is the save-plan changes plus asset copies that actually wrote
    or replaced a target.** Deleting an asset record never deletes the file
    (A4). *Rejected:* `changed = CommandReceipt.changes` (hides the copied
    file); listing every import (a byte-identical copy changed nothing).
12. **Help examples are single-line canonical plans rendered from a static
    table; the test parses the printed output and applies it.** *Rejected:*
    examples in prose (not machine-checkable); a separate examples file (a
    second source that can drift from the help text).
13. **`schema plan` is a checked-in hand-written
    `crates/crpg-cli/schemas/plan.schema.json`.** No Rust type in `crpg-edit`
    carries a schema derive, and T103's Manager edits assign the hand-written
    file to T059. *Rejected:* generating it from `Op` (would add serde/schemars
    to `crpg-edit`); a `const &str` in source (harder to review and diff).
14. **Help prose is not byte-pinned; structure, usage lines, sentence count and
    examples are.** *Rejected:* pinning every sentence (churn with no
    behavioural value; M4 forbids writing help from the held-out brief).
15. **U-T059-4 is an external measurement gate, not a `cargo test`.** M3/M4
    are `authorbench.py` runs (ADR-0038:580-597); no deterministic in-repo test
    can produce them. The contract pins the pass rule and the manager records
    it. *Rejected:* a fake test that asserts a stored JSON (would pass without
    a model run).
16. **Apply reads the whole campaign with the existing collector and
    `load_campaign`; it does not read only the documents the plan touches.**
    Compile needs the index and validation context. *Rejected:* a targeted
    read (would miss references and produce a different `OpReceipt`).
17. **`import.file` is resolved against the process working directory.** All
    CLI paths are CWD-relative; the plan has no base notion and may come from
    stdin. *Rejected:* campaign-relative (source assets normally live outside
    the campaign); plan-relative (undefined for stdin).

## Interface
Every public item is documented; `crpg-cli` and `crpg-data` keep
`#![forbid(unsafe_code)]` and `#![warn(missing_docs)]`.

### T059a — `crates/crpg-data/src/package.rs`
```rust
/// BLAKE3 digest of arbitrary bytes, for a host recording an imported source.
pub fn digest_bytes(bytes: &[u8]) -> Digest;
```
It is the same `blake3::hash` call `assets_lock_digest` already uses
(`crates/crpg-data/src/package.rs:241-243`); it adds no dependency and no wire
form.

### T059b–c — `crates/crpg-cli/src/main.rs` and `plan_apply.rs`
```rust
enum Command {
    // existing variants unchanged …
    Apply { root: PathBuf, plan: PlanPath, dry_run: bool, json: bool },
    Help { topic: HelpTopic },
}
pub(crate) enum PlanPath { Stdin, File(PathBuf) }
pub(crate) enum HelpTopic { All, Command(&'static str), Op(&'static str) }

// plan_apply.rs
pub(crate) struct ApplyRequest<'a> {
    pub(crate) root: &'a Path,
    pub(crate) plan: PlanPath,          // owned; `-` already became Stdin
    pub(crate) dry_run: bool,
    pub(crate) json: bool,
}
pub(crate) struct Receipt {
    pub(crate) ok: bool,
    pub(crate) dry_run: bool,
    pub(crate) handles: BTreeMap<String, Ulid>,
    pub(crate) changed: Vec<crpg_edit::PathChange>,
    pub(crate) diagnostics: Vec<crpg_data::Diagnostic>,
    pub(crate) error: Option<crpg_edit::OpError>,
}
pub(crate) fn run_apply(request: ApplyRequest<'_>) -> Outcome;
pub(crate) fn run_apply_with<F: CommitFs>(
    fs: &F,
    ids: &mut dyn Iterator<Item = Ulid>,
    request: ApplyRequest<'_>,
) -> Outcome;
pub(crate) fn render_json(receipt: &Receipt) -> Result<Vec<u8>, crpg_data::DataError>;
pub(crate) fn render_text(receipt: &Receipt) -> Vec<u8>;

/// Host entropy: millisecond timestamp, process id, per-process counter.
pub(crate) struct HostIds { last_ms: u64, counter: u128 }
impl HostIds { pub(crate) fn new() -> Self; }
impl Iterator for HostIds {
    type Item = Ulid;
    /* from_parts(max(now,last), ((pid as u128) << 64) | counter) */
}

/// What `CommitFs::metadata` reports for one path.
pub(crate) struct FileMeta { pub(crate) is_file: bool, pub(crate) is_symlink: bool }

/// The commit seam; production uses `std::fs`, unit tests inject failures.
pub(crate) struct RealCommitFs;   // `impl CommitFs` over `std::fs`
pub(crate) trait CommitFs {
    fn create_dir_all(&self, path: &Path) -> std::io::Result<()>;
    fn write_new(&self, path: &Path, bytes: &[u8]) -> std::io::Result<()>;
    fn sync_file(&self, path: &Path) -> std::io::Result<()>;
    fn rename(&self, from: &Path, to: &Path) -> std::io::Result<()>;
    fn remove_file(&self, path: &Path) -> std::io::Result<()>;
    fn remove_dir_all(&self, path: &Path) -> std::io::Result<()>;
    fn metadata(&self, path: &Path) -> std::io::Result<Option<FileMeta>>;
}
```

`run_apply` builds one `HostIds`, `RealCommitFs` and calls `run_apply_with`. The
failpoint wraps the production seam:
`CRPGC_TEST_FAIL_APPLY_AFTER=<n>` is read once, only under
`cfg!(debug_assertions)`; after the nth successful install it returns
`io::ErrorKind::Other` for the next install (or for the final cleanup when
there is no next target). A release build never reads it.

### T059d — `crates/crpg-cli/src/help.rs`
```rust
pub(crate) struct HelpCommand { pub(crate) name: &'static str, pub(crate) usage: &'static str, pub(crate) description: &'static str }
pub(crate) struct HelpOp { pub(crate) name: &'static str, pub(crate) description: &'static str, pub(crate) example: &'static str }
pub(crate) const HELP_COMMANDS: &[HelpCommand];
pub(crate) const HELP_OPS: &[HelpOp];   // 13 entries, C3's order
pub(crate) fn render(topic: HelpTopic) -> String;
```
`HELP_COMMANDS` lists every shipped subcommand: `replay`, `validate`,
`migrate`, `new`, `schema`, `explain`, `fmt`, `lock`, `run`, `demo`, `play`,
`apply`, `help`. Each `usage` is the exact `*_USAGE` constant or the new apply
line. Each operation `description` is 3–4 sentences naming the operation, its
required members and one common failure with its fix. Each `example` is one
line: a complete `{"schema":"crpg.plan/1","ops":[…]}` plan whose ops include
the operation and which applies cleanly to a fresh template.

### T059e — `crates/crpg-cli/src/plan_schema.rs`, `schemas/plan.schema.json`
```rust
pub(crate) const PLAN_SCHEMA_JSON: &str = include_str!("../schemas/plan.schema.json");
```
The file is canonical JSON (two spaces, sorted keys, one LF). It describes the
T103 §Interface W1 table: root object with exactly `schema` (const
`"crpg.plan/1"`) and `ops` (array of objects with `op` and the operation's
members); `additionalProperties: false` at root and op level; every decimal
member is `oneOf` integer, number-with-fraction or string; `digest` is 64
lowercase hex. It is not generated.

## Behaviour
Normative. "Stage" is T103's private compile copy; "the document" is
`crpg_edit::CampaignDocument::open(load_campaign(..))`.

- **B-1. Grammar.** `crpgc apply <campaign-root> <plan-path|-> [--dry-run]
  [--json]`: exactly two positionals in that order; `--dry-run` and `--json`
  each at most once, before or after the positionals; `-` is the second
  positional only. Any other token starting with `-` (including `--`,
  `--dry-run=…`, a third flag) is usage exit 2 with exactly
  `crpgc: usage: crpgc apply <campaign-root> <plan-path|-> [--dry-run] [--json]\n`
  on stderr and empty stdout. Text arguments must be Unicode; path arguments
  stay `OsString` and fail later as exit-1 `io`.
- **B-2. Precedence.** Parse → collect the campaign with the existing
  read-only collector (`crates/crpg-cli/src/main.rs:1117-1180`) →
  `load_campaign` once with the compile-time engine version
  (`crates/crpg-cli/src/main.rs:1869-1880`) → `CampaignDocument::open` → read
  the plan (file or stdin to EOF) → `parse_plan` → fill/verify import digests
  → read every import source → `compile` with a scratch id source (its
  `Compiled.commands` give the asset-copy source/target pairs) → `apply_ops`
  with `HostIds` (one compile + one batch, in memory) → `doc.save_plan()` →
  preflight the save plan and copies → commit. First failure wins. A usage
  error beats every I/O failure; a campaign collection/load failure beats a
  plan error (the campaign is read first, as W3's root precedes the plan).
- **B-3. Ids.** Every new id comes from `HostIds` in T103's pinned pull order;
  `HostIds` never returns `Ulid::NIL`, and two ids in one process differ.
  `crpg-edit` still generates none.
- **B-4. Plan input.** A file path is read as bytes; `-` reads stdin to EOF.
  The plan is parsed by `crpg_edit::plan::parse_plan` only; T059 adds no JSON
  parser. A plan read failure is exit 1 with
  `crpgc apply: cannot read <plan>: <kind>\n`, where `<plan>` is the path text,
  `<stdin>` for `-`, or the literal `<plan-path>` when the path is not
  Unicode; a non-Unicode path is `non_unicode_component`.
- **B-5. Import sources.** For every `ImportOp` with `digest: None`, T059
  reads `file`, computes `crpg_data::digest_bytes(bytes)` and stores it in the
  op before compiling. With `Some(d)`, it re-reads the source and requires
  `digest_bytes(bytes) == d`; a mismatch is exit 1 with
  `crpgc apply: <file> does not match its digest\n`. A missing/unreadable
  source is exit 1 with `cannot read <file>: <kind>`. `--dry-run` does both
  reads and hashes.
- **B-6. In-memory apply.** `apply_ops` runs once; its `OpReceipt.receipt`
  supplies `changes` and `diagnostics`, `OpReceipt.handles` supplies
  `handles`, and `doc.save_plan()` supplies the write/remove sets. Exit 0
  even with `Severity::Warning`/`Error` diagnostics; the receipt carries them.
- **B-7. `--dry-run`.** It performs B-2 through B-6 and every preflight check,
  then writes nothing: no document, no asset copy, no transaction directory,
  no lock, no temp file. Its receipt equals the real run's except every id and
  `dry_run` itself.
- **B-8. Stage.** Before touching a target, create
  `<root>/.crpgc-txn-<id>/stage/` and `…/backup/`. `<id>` is the next `HostIds`
  value drawn after `apply_ops`, so it never perturbs the authored id order
  and is distinct from every handle. Write every `SavePlan.write` path's bytes
  to `stage/<logical>` (creating parent directories) and `sync_file` each.
  Copy every imported source to `stage/<asset path>` (creating parent
  directories) and `sync_file` it. Every failure here is before any campaign
  target changes; roll back by removing the transaction directory.
- **B-9. Backup and install.** In lexical `SourcePath` order, rename every
  existing target (each `SavePlan.write` path, each `SavePlan.remove` path and
  every asset-copy target) to `backup/<logical>`. Then in lexical order,
  rename each staged write and each staged asset copy to its target;
  `SavePlan.remove` paths stay in `backup` (that is the deletion). New targets
  have no backup. Create each missing target parent under the campaign root
  before its install rename; every target is absent before that rename, so it
  never overwrites (Windows-safe). Every rename is checked for a non-symlink
  regular source and an existing parent.
- **B-10. Rollback.** On any failure after B-9 starts, remove every target
  already installed (a created file is removed; a replaced file is first
  removed), then rename every backup back in reverse lexical order, then
  remove the transaction directory and any target parent directory this run
  created that is now empty. The document map and every asset byte are then
  exactly the pre-run map. If a rollback step itself fails, continue
  restoring the rest, exit 1 with
  `crpgc apply: rollback incomplete: <logical>: <kind>\n`, and make no
  all-or-nothing claim for that run.
- **B-11. Success.** After every install, remove the transaction directory and
  exit 0. No transaction directory remains after success or a complete
  rollback.
- **B-12. Failpoint (U-T059-1).** Under `cfg!(debug_assertions)`, after the
  nth successful install, `CRPGC_TEST_FAIL_APPLY_AFTER=n` injects an
  `io::ErrorKind::Other` before the next install; with no next install it
  injects before cleanup. It never changes release behaviour.
- **B-13. `changed`.** Sorted by logical path and deduplicated: every
  `CommandReceipt.changes` entry, plus each asset copy whose target was absent
  or whose bytes differ from the source. An asset record deletion
  (`RecordAsset { None }`) never lists or removes the file. `kind` is
  `created`, `modified` or `deleted`.
- **B-14. JSON receipt.** Exactly W4's object, written by
  `crpg_data::canonical_json` (`crates/crpg-data/src/canonical.rs:74-80`):
  `{"ok","dry_run","handles":{name: ulid},"changed":[{"path","kind"}],
  "diagnostics":[…],"error":OpError|null}`. `ok` is true iff exit 0. Each
  diagnostic is `Diagnostic`'s six fields (`crates/crpg-data/src/validation.rs:172-188`)
  plus `"hint"`: `crpg_edit::diagnostic_hint(code)` or null. `error` is null or
  `{"op","code","pointer","message","hint","edit"}`; `edit` is null or
  `{"kind": <EditError variant>, "message": <its Display>}` with the 16
  lowercase kinds `invalid`, `batch_size`, `input_too_large`, `missing_path`,
  `path_exists`, `unknown_object`, `wrong_kind`, `protected`, `pointer`,
  `identity_changed`, `rejected`, `history_too_large`, `nothing_to_undo`,
  `nothing_to_redo`, `stale_save_plan`, `history_corrupt`.
- **B-15. Host failures in JSON.** With `--json`, a failure that is not an
  `OpError` (plan read, campaign load, digest mismatch, commit) still prints
  one receipt: `ok:false`, `dry_run` as given, empty `handles` and `changed`,
  `error:null`, and one diagnostic: the collector's `Diagnostic` for a
  campaign failure, else an `io`/`invalid_digest` whose `message` is the text
  B-4/B-5/B-10 pins (or the Errors table's pinned text). Exit 1; stderr empty.
  Usage (exit 2) never promises JSON.
- **B-16. Text receipt.** Without `--json`, on exit 0: each change as
  `<kind> <path>\n` in `changed` order, then each diagnostic as its data
  `Display` line, suffixed `; hint: <hint>` when the hint is `Some`. A dry run
  prints `dry-run: nothing written\n` first. On an `OpError`, print
  `refused: <OpError Display>\n` and no change lines. On a B-15 host failure,
  print `crpgc apply: <failure text>\n` to stderr and nothing to stdout, where
  `<failure text>` is the diagnostic `Display` for a campaign failure and the
  pinned text otherwise. Success with no changes and no diagnostics prints
  nothing (or just the dry-run line). Output is UTF-8 with LF.
- **B-17. Refusal writes nothing.** Any `OpError`, plan error, digest
  mismatch or preflight failure leaves every campaign byte, every lock and
  every asset unchanged and creates no transaction directory; a commit failure
  restores the same state through B-10.
- **B-18. Help commands.** `crpgc help` prints every command's exact usage
  line and every operation's block, exit 0. `crpgc help <command>` prints that
  usage line, a blank line and its description. `crpgc help op <op>` prints
  `op <name>\n`, the description, a blank line and `example: <plan>\n`.
  Unknown command/op, `help op` with no op, an extra positional, or any flag is
  usage exit 2 with exactly
  `crpgc: usage: crpgc help [<command>|op <op>]\n`.
- **B-19. Help examples (W5, U-T059-3).** There is exactly one `example: `
  line per operation, 13 in all; each is a complete canonical plan; each
  example's ops include its own operation; each applies to a fresh template
  with exit 0 and `ok:true`. The `import` example reads `art/goblin.glb`; the
  test creates that empty file in its CWD. No example uses `campaign-story`
  (M4's held-out brief).
- **B-20. Schema stems (W6).** `crpgc schema <stem>` accepts exactly 24 stems:
  the 23 files `crpg_data::generated_schemas()` returns
  (`crates/crpg-data/src/schema.rs:90-94`) plus `plan`. The 23 print the
  generated bytes unchanged; `plan` prints `PLAN_SCHEMA_JSON` unchanged. Any
  other stem is usage exit 2 with the existing line
  `crpgc: usage: crpgc schema <type>\n`. The usage line keeps `<type>` so
  existing pinned bytes do not move.
- **B-21. U-T103-5's play half.** On a fresh template copy, `crpgc apply` of
  the story plan exits 0 with no diagnostic, `crpgc validate --json` prints
  `[]\n`, and `crpgc play --campaign <copy> --seed 0` with scripted answers
  exits 0 with `demo`'s summary and no `Quit.`.
- **B-22. U-T059-4.** M3 and M4 are run after merge with M1's command; the
  pass rule is ADR-0038:580-597 verbatim. No part of this task changes it.

## Errors
Usage is one `crpgc: usage: <line>\n` on stderr, exit 2. Host failures are one
line, exit 1; `<kind>` is the existing stable spelling
(`crates/crpg-cli/src/main.rs:956-993`).

| Condition | Line (stderr unless stated) |
|---|---|
| plan file unreadable | `crpgc apply: cannot read <plan>: <kind>` (`<plan-path>` if non-Unicode) |
| plan stdin unreadable | `crpgc apply: cannot read <stdin>: <kind>` |
| campaign collection/load | `crpgc apply: <data Diagnostic Display>` |
| engine version unparsable | `crpgc apply: internal engine version failure` |
| import source unreadable | `crpgc apply: cannot read <file>: <kind>` |
| plan digest mismatch | `crpgc apply: <file> does not match its digest` |
| import command count mismatch | `crpgc apply: internal import command mismatch` |
| stage/backup/install failure | `crpgc apply: cannot <stage\|backup\|install\|finish commit> <logical>: <kind>` |
| rollback step failure | `crpgc apply: rollback incomplete: <logical>: <kind>` |
| failpoint value not decimal (debug only) | `crpgc apply: invalid CRPGC_TEST_FAIL_APPLY_AFTER` |

`OpError` and `Diagnostic` text is T103's/`crpg-data`'s, unchanged. JSON
`diagnostic.message` is the text after `crpgc apply: `; `file` is `Some` only
for a classified campaign path. No raw OS text, native separator or absolute
path appears.

## Tests
Every integration case drives `env!("CARGO_BIN_EXE_crpgc")`; the one unit case
is marked. Every case that can fail asserts the full pre-run file-to-byte map
is unchanged (a "map" below). Temp
copies use the existing std-only convention (`crates/crpg-cli/tests/validate.rs:77-114`).
`P1` is
`{"schema":"crpg.plan/1","ops":[{"op":"create","kind":"creature","as":"goblin","slug":"goblin","name":"Goblin","set":{"/stats/health":6}}]}`.
`P3` is P1 plus `{"op":"create","kind":"item","as":"b","slug":"b","name":"B"}`
and `{"op":"text","what":"@goblin","value":"Alpha"}`.

- `apply_creates_and_reports_text` (B-16). Control: a template copy, `P1` as
  a file. Expect exit 0, stdout exactly
  `created creatures/goblin.json\nmodified locale/en.json\n`, stderr empty;
  `creatures/goblin.json` exists and `locale/en.json` holds
  `"creature.goblin": "Goblin"`. Fails if a line, order or path differs.
- `preexisting_diagnostics_do_not_fail` (B-6). Control: a template copy with
  one locale key removed (a `missing_locale_key` finding) then `P1`. Expect
  exit 0, `diagnostics` contains that `missing_locale_key`, the text receipt
  prints its `Display`, and the file was written. Fails if a finding makes
  exit 1.
- `json_receipt_is_canonical_and_complete` (B-14). Control: same run with
  `--json`. Expect exit 0; stdout is canonical (equal to
  `canonical_json(&parse(stdout))`), `changed` exactly
  `[{"kind":"created","path":"creatures/goblin.json"},{"kind":"modified","path":"locale/en.json"}]`,
  `handles` has exactly the key `goblin` and a 26-character non-NIL value,
  `diagnostics` `[]`, `error` null, `ok` true, `dry_run` false. Fails if a key,
  kind, order or value is wrong.
- `refusal_writes_nothing` (B-17). Control: `{"op":"set","what":"creature:nosuch","field":"/tags","value":[]}`
  with `--json`. Expect exit 1, `ok:false`, `changed:[]`, `handles:{}`,
  `error.op:0`, `error.code:"unknown_ref"`, `error.pointer:"/ops/0/what"`,
  `error.hint:"create the creature first, or rename one to nosuch"`,
  `diagnostics:[]`; map equal; no `.crpgc-txn-*`. Text control: exactly
  `refused: op 0: unknown_ref at /ops/0/what: no creature with short name nosuch\n`.
  Fails if any byte changed.
- `dry_run_writes_nothing_and_matches` (U-T059-2, B-7). Control: `P1`
  `--dry-run --json` on a template copy. Expect map equal, no transaction
  directory, `dry_run:true`, the same `changed` as the real run. Then run the
  real `--json` on the same copy; normalize every 26-character ULID to `<id>`
  and assert `ok`, `changed`, `diagnostics`, `error` are equal and `dry_run`
  is the only other difference. Fails if the dry run writes, or the receipts
  differ beyond ids and `dry_run`.
- `all_or_nothing_after_each_install` (U-T059-1, B-10/B-12). Control: `P3` on
  a template copy, no failpoint: exit 0 and the map changes at
  `creatures/goblin.json`, `items/b.json`, `locale/en.json`. For n = 1, 2, 3 on
  fresh copies with `CRPGC_TEST_FAIL_APPLY_AFTER=n`: exit 1, stderr exactly
  `crpgc apply: cannot install items/b.json: io_error\n` (n=1),
  `crpgc apply: cannot install locale/en.json: io_error\n` (n=2), or
  `crpgc apply: cannot finish commit: io_error\n` (n=3); map equal; no
  `.crpgc-txn-*`. Fails if any file or lock differs, a directory remains, or
  the exit is 0.
- `stdin_plan_equals_file` (B-4). Control: `P1` on stdin with the second
  positional `-`. Expect exit 0 and, after id normalization, the same receipt
  as the file run. Fails if `-` is opened as a file or stdin is not read.
- `usage_matrix` (B-1). Control: `apply` with no argument, one argument, three
  positionals, `--bogus`, two `--json`, two `--dry-run`, `--dry-run=1`, `--`
  each exit 2 with stdout empty and stderr exactly
  `crpgc: usage: crpgc apply <campaign-root> <plan-path|-> [--dry-run] [--json]\n`.
  Control for the other side: a supplied-but-missing root exits 1, never 2.
  Fails if any case prints another line or the wrong code.
- `campaign_failure_beats_plan_failure` (B-2). Control: a missing root and a
  missing plan: exit 1, stderr carries `cannot open root <campaign-root>:
  not_found`, not `cannot read`; a valid root with the same missing plan gives
  `cannot read`. Fails if the plan is read first.
- `host_ids_are_non_nil_and_distinct` (B-3; unit, `plan_apply.rs`). Control:
  1000 `HostIds` values are all non-NIL and pairwise distinct; a plan creating
  two objects yields two different 26-character handles. Fails on a repeat or
  NIL.
- `non_unicode_paths_are_domain_failures` (B-4). Control: a non-Unicode plan
  path parses and exits 1 with
  `crpgc apply: cannot read <plan-path>: non_unicode_component\n`; a
  non-Unicode root exits 1 through the collector. Fails if either is exit 2 or
  a panic.
- `import_copies_and_records` (B-5, B-13, A4). Control: a temp CWD with
  `art/goblin.glb` empty; template copy; plan
  `{"op":"import","file":"art/goblin.glb","as":"goblin","class":"model"}`.
  Expect exit 0; `changed` exactly
  `[{"kind":"modified","path":"assets/assets.lock"},{"kind":"created","path":"assets/models/goblin.glb"},{"kind":"modified","path":"campaign.lock"}]`;
  the copy is empty; the lock entry's `hash` is
  `af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262`
  (BLAKE3 of empty input); `campaign.lock`'s `assets_lock` equals
  `assets_lock_digest` of the new lock. Dry-run control: same receipt, no
  copy. Fails if the digest or copy is wrong.
- `import_digest_mismatch_refuses` (B-5). Control: the same plan with
  `"digest":"0000000000000000000000000000000000000000000000000000000000000000"`.
  Expect exit 1, stderr
  `crpgc apply: art/goblin.glb does not match its digest\n`, map equal. Control:
  omitting the digest exits 0. Fails if a wrong digest is recorded.
- `host_failure_json_receipt` (B-15). Control: the digest-mismatch plan with
  `--json`. Expect exit 1, stderr empty, `ok:false`, `dry_run:false`,
  `handles:{}`, `changed:[]`, `error:null`, one `diagnostics` entry with
  `code:"invalid_digest"` and `message:"art/goblin.glb does not match its
  digest"`; map equal. Fails if JSON is absent or stderr is non-empty.
- `delete_asset_leaves_file` (B-13, A4). Control: after the import,
  `{"op":"delete","asset":"assets/models/goblin.glb"}`. Expect exit 0,
  `changed` has the two locks only, and `assets/models/goblin.glb` still
  exists empty. Control: an absent asset key exits 1 `unknown_ref`. Fails if
  the file is removed or listed deleted.
- `asset_copy_rolls_back` (B-9/B-10). Control: a plan with the import and P1,
  failpoint n=1. Expect exit 1, map equal including `assets/assets.lock`,
  `campaign.lock` and no `assets/models/goblin.glb`. Fails if the copy or a
  lock survives.
- `help_lists_commands_and_usage` (B-18). Control: `crpgc help` exit 0;
  stdout contains each of the 13 usage lines exactly once and `op <name>` for
  all 13, stderr empty, final LF. `help apply` starts with exactly
  `crpgc apply <campaign-root> <plan-path|-> [--dry-run] [--json]\n`;
  `help op create` starts `op create\n`. `help op nope`, `help op` and
  `help apply extra` exit 2 with
  `crpgc: usage: crpgc help [<command>|op <op>]\n`. Fails if a command or
  operation is missing or an unknown topic exits 0.
- `help_examples_apply` (U-T059-3, B-19). Control: parse every line of
  `crpgc help` beginning `example: ` (exactly 13); for each, a fresh template
  copy and `crpgc apply <copy> - --json` with the example on stdin. Expect
  exit 0, `ok:true`, `error:null`, `diagnostics:[]`; the union of `op` names
  across examples is exactly the 13 C3 words; each block's own word appears in
  its example. Fails if any example exits nonzero or an operation has none.
- `schema_accepts_all_stems` (W6, B-20). Control: for each of the 23 stems
  (each `generated_schemas()` filename minus `.schema.json`), `crpgc schema
  <stem>` exits 0 and stdout equals the generated bytes; `crpgc schema plan`
  exits 0 and stdout equals
  `include_bytes!("../schemas/plan.schema.json")`; its JSON has
  `properties.schema.const == "crpg.plan/1"`, `properties.ops.type == "array"`,
  `required == ["ops","schema"]`, and an `op` enum containing all 13 words.
  `crpgc schema plan2` exits 2 with
  `crpgc: usage: crpgc schema <type>\n`. Fails if a stem is missing or `plan`
  is not the checked-in bytes.
- `u_t103_5_play_half` (B-21). Control: a fresh template copy has no
  encounter, so `crpgc play --campaign <copy>` exits 1. Apply the story plan
  with `--json`: exit 0, `diagnostics:[]`; `validate --json` prints `[]\n` and
  exits 0; `play --campaign <copy> --seed 0` with 64 lines of `1\n` exits 0,
  stdout contains `== Summary ==\n` and `Winner: ` and not `Quit.`. Fails if
  apply leaves a problem, validation fails, or the play quits.
- `u_t059_4_m3_m4` (U-T059-4, B-22; **external, not a cargo test**). Control:
  the re-scored baseline logs. Run M1's command with the T059 build. Pass iff
  (a) no `worse` cell; (b) valid/playable ≥ 48/50 and ≥ 9/10 per brief;
  (c) ≤ 1 timeout in 50; (d) the five step means at most 50.2, 66.8, 71.6,
  44.9 and 17.4; (e) failed calls ≤ 50% of baseline per brief; (f) no final
  state with `dangling_reference`, `missing_locale_key`, `layout`,
  `invalid_lock`, `assets_lock_mismatch` or `malformed`; and M4's candidate
  valid/complete counts ≥ baseline's. The manager records the result in the
  completion record. Fails if any clause is false; a stored-JSON stand-in is
  not evidence.
- `existing_suites_unchanged`. Every existing `crpg-cli`, `crpg-data` and
  `crpg-edit` test passes byte for byte. Fails if one is edited to fit.

## What must not change
- Every existing subcommand's grammar, bytes and exit codes: `replay`,
  `validate`, `migrate`, `new`, `schema` (its `<type>` usage line), `explain`,
  `fmt`, `lock`, `run`, `demo`, `play` (`crates/crpg-cli/src/main.rs:32-61`,
  `:255-277`). The provisional `apply` module and the reference-intent
  vocabulary are untouched.
- The collector, loader, `io` shape, `CliError`/`Outcome`, and the
  `env!("CARGO_BIN_EXE_crpgc")` black-box rule
  (`crates/crpg-cli/AGENTS.md:102-106`).
- `crpg-edit`: its public API as T103 lands it (the ten pre-T103 `EditCommand`
  variants plus `RecordAsset`), `EditError`, caps, history, save plan and
  no-I/O/no-clock rules (`crates/crpg-edit/AGENTS.md:60-68`). T059 consumes
  `compile`, `apply_ops`, `parse_plan`, `OpReceipt`, `OpError` and
  `diagnostic_hint` as T103 lands them.
- `crpg-data` except `digest_bytes`: every schema byte, version, migration,
  fixture, snapshot and existing public item.
- `campaigns/**`, `rulesets/**`, `templates/**`, `schemas/**`, `tools/`,
  workspace `Cargo.toml`/`Cargo.lock` (the path edge is the only addition),
  `deny.toml`, workflows, `rust-toolchain.toml`, `crpg-contracts`.
- No new external dependency, no parser/walker/tempfile crate, no
  `HashMap`/`HashSet` or float in `crpg-data`/`crpg-edit`, no GUI.

## Dependency edges
- New normal edge `crpg-cli → crpg-edit` (path), exactly the edge ADR-0038
  records for T059 (`docs/adr/0038-authoring-ux.md:842`). `ALLOWED`'s
  `crpg-cli` row already permits everything but `crpg-godot`
  (`tools/lint/deps.py:70`), so no lint table edit; the crate manifest and
  docs record it (`crates/crpg-cli/Cargo.toml:7-24`).
- No other edge. `crpg-cli → crpg-data` already exists; `digest_bytes` uses
  `crpg-data`'s existing BLAKE3 (`crates/crpg-data/src/package.rs:241-243`).
  `crpg-edit` never imports `crpg-cli`; no cycle.
- T059a adds no dependency to `crpg-data`.

## Out of scope
- The GUI and the Godot bridge (T060–T068), I8's "Apply plan…" view, and every
  GUI-side receipt.
- T103's own contract and code: the intent layer, codec, `RecordAsset`, the
  recipes, the templates, and U-T103-1..5's `crpg-edit` halves.
- A2's byte checks and thumbnails (T105), `crpgc new campaign`/templates (K1),
  `pack`/`diff`, M1/M3/M4 execution (the manager's run), `campaign-story`,
  terrain, live edits, `.editor/` sidecars, locale garbage collection, and
  copying rules not already in the campaign (T110).

## Open questions
1. **Import source base.** Recommendation: CWD (Reading 17), documented in
   `help op import`; a plan that wants a stable base should pass an absolute
   path or run from that directory.
2. **Are asset copies in `changed`?** Recommendation: yes when they write or
   replace a target, not when byte-identical (Reading 11); A4's copy is a
   visible effect of the plan.
3. **Is help prose byte-pinned?** Recommendation: no; pin structure, usage
   lines, 3–4 sentence count and examples (Reading 14). The architect may pin
   prose later without changing behaviour.
4. **Where does `plan.schema.json` live?** Recommendation:
   `crates/crpg-cli/schemas/plan.schema.json` as checked-in source data
   (Reading 13), so review diffs it and `schema plan` is byte-stable.
5. **Does `--dry-run`'s receipt differ by `dry_run` as well as ids?**
   Recommendation: yes; W4 requires the field, so U-T059-2's "except ids" is
   read as "except ids and `dry_run`".
6. **May the failpoint exist in release?** Recommendation: no; it is read only
   under `cfg!(debug_assertions)` and ignored in release (Reading 6).
7. **How does T059 learn asset-copy targets?** Recommendation: the scratch-id
   preflight `compile` (Reading 10), because `apply_ops` returns no commands;
   if T103 later exposes them, use that instead.

## Agent log
- 2026-12-02 (UTC) · opencode/deepseek-v4.1-flash-free + T059-draft-a · Drafted the blind T059 contract as five one-crate parts (a `crpg-data` digest primitive, apply core, commit transaction, help, schema/play proof), pinning the staging/backup/install/rollback discipline, the debug-only U-T059-1 failpoint, W4's JSON and text receipts, the 24 stems and the 13 testable help examples, because the ADR fixes the surface but leaves the write protocol, receipt encoding and example format to this contract.
