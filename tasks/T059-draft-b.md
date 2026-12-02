# T059-draft-b — `crpgc apply`, `help`, `schema` stems (`crpg-cli`, over T103)

**Status: blind draft B, 2026-12-02 (UTC). Not approved.** A Claude architect
writes the final contract; the user approves it. Nothing here is approved.
Another model is drafting the same contract blind; this draft read nothing
but the files its brief names. `tasks/T103.md` is itself a draft, so it is
cited by section, never by line. Open questions were decided inside the
Readings; only true escalations sit in §Open questions.

Notation: `<root>` is the campaign root argument. "The template" is
`templates/starter-d6/` as T103's §"T103g — templates and the story plan"
checks it in (one world, one area `start`, one `hero-start` placement that is
the entry spawn, one `minimal-d6` ruleset, clean `validate()`). A test always
copies the template to a private temp dir first; the checked-in template is
read-only. `fresh(n)` is `(n..).map(Ulid::from_u128)`, the fixed test id
source (`crates/crpg-core/src/ulid.rs:32`).

## Task

Give agents and scripts the write path for ADR-0038 §W: `crpgc apply` that
compiles a `crpg.plan/1` document through T103's `intent` layer and commits
the result as one all-or-nothing write of the save plan plus imported asset
copies (W3, A4), with host-entropy ids, `--dry-run`, exit codes 0/1/2 and a
canonical `--json` receipt (W4); `crpgc help` whose every operation example
is applied by a test (W5); and `crpgc schema` for every document stem plus
`plan` (W6). All of it lives in `crpg-cli`, over T103's
`compile`/`apply_ops`/plan codec, recording the new `crpg-cli → crpg-edit`
edge. T103's §"Manager edits" hands this task: the U-T103-5 plan file
(`u_t103_5.plan.json`) is applied here with `crpgc apply`, then `validate`
is clean and scripted `play` exits 0; the host fills `ImportOp.digest` from
source bytes; `--json` prints `OpError` with `edit`'s `Display` and each
diagnostic's `diagnostic_hint`; `crpgc schema plan` is hand-written from the
W1 table with decimals as integer, bare fraction or string; `help` examples
may use `1.5` unquoted and may reuse the `intent_parity` cases.

## Parts

Two parts, one crate (`crpg-cli`), serial in the listed order, one branch,
one PR (the T103 precedent: one package, one PR). **Neither part is S-set**:
`docs/IMPLEMENTATION_PLAN.md:86` puts schema versions and migrations in
`crpg-data` in the serialized set; this task changes no schema byte, no
version and no migration, it only reads `generated_schemas()`
(`crates/crpg-data/src/schema.rs:94`) and adds a hand-written `plan` stem.

| Part | Scope | S-set | Goldens |
|---|---|---|---|
| T059a | `apply`: parser, host ids, digests, in-memory compile/apply, staging commit, text/`--json` receipt, `apply`/`dry_run`/`failure` tests | no | none |
| T059b | `help` (all commands, all ops, examples), `schema` stems (6 missing + `plan`), `help`/`schema` tests | no | none |

Order: **T059a first, then T059b**. The W5 examples are applied by running
`crpgc apply` (U-T059-3), so `help` tests need a working `apply`; the
`schema plan` stem is validated by applying plans that use bare fractions.
Each part is green (its Definition of done) before the next starts.

### T059a owns

- `crates/crpg-cli/src/apply_plan.rs` (new): `ApplyArgs`, `PlanSource`,
  `parse_apply`, `EntropyFresh`, `hash_import_source`, `CommitFs`,
  `run_apply`.
- `crates/crpg-cli/src/main.rs`: `Command::Apply`, `APPLY_USAGE`, dispatch
  arm, `blake3` use only (no other edit beyond wiring).
- `crates/crpg-cli/Cargo.toml`: the one added line `blake3 = { workspace =
  true }` (`Cargo.toml:16` carries the version).
- `crates/crpg-cli/tests/apply.rs` (new).
- `docs/architecture/crpg-cli.md` (one section: apply flow, staging commit,
  receipt shapes), `crates/crpg-cli/AGENTS.md` (surface list gains `apply`).

### T059b owns

- `crates/crpg-cli/src/help.rs` (new): `OP_HELP`, `PLAN_SCHEMA_JSON`,
  `parse_help`, `run_help`, `all_stems`.
- `crates/crpg-cli/src/main.rs`: `Command::Help`, `HELP_USAGE`, dispatch arm,
  `is_schema_stem` gains six stems (`crates/crpg-cli/src/main.rs:558`).
- `crates/crpg-cli/tests/help.rs` (new; schema-stem cases live here).
- One paragraph each in the two docs T059a writes.

## Readings

Design decisions this draft makes; each needs approval with it.

1. **Two parts, not one and not thirteen.** The command (`apply`) and the
   introspection (`help`, `schema`) share only the parser convention, and the
   second tests through the first, so they land serially; one part per
   operation would re-review the driver thirteen times.
   *Rejected:* a single part (unreviewable: writer plus receipt plus thirteen
   help texts); per-operation parts (the driver dominates each).
2. **One crate.** Everything new lives in `crpg-cli`; `crpg-edit` and
   `crpg-data` are consumed through their public APIs unchanged, so the
   one-task-one-crate rule holds and no second task is needed.
   *Rejected:* a `crpg-plan` crate (a `deps.py` row and approval for a
   consumer no other crate would import).
3. **Module names.** `apply_plan` for the command because `src/apply.rs` is
   taken by the provisional reference intents (`crates/crpg-cli/src/main.rs:13`,
   `docs/architecture/crpg-cli.md:78`); `help` for the second part because no
   module of that name exists.
   *Rejected:* extending `src/apply.rs` (it is deleted, not extended, when
   real intents land); a library facade (the binary-as-black-box contract,
   `docs/architecture/crpg-cli.md:877`).
4. **Host entropy without a new RNG or OS branch.** `EntropyFresh` seeds a
   10-line integer mixer (splitmix64, no float, no table) from
   `SystemTime::now` nanos, `process::id` and an atomic counter, and yields
   `Ulid::from_u128` values. No new dependency, no `unsafe`, no
   `#[cfg]` branches to test twice on the two natives. Production ids differ
   run to run (U-T059-2 needs that); tests always inject `fresh(n)`.
   *Rejected:* a `getrandom`/`rand` edge (a dependency this draft is not
   authorized to add, against the T013 no-RNG line); OS-specific reads (two
   untested paths where ADR-0012 wants one implementation).
5. **Digests need the one new edge.** No public `crpg-data` API hashes
   arbitrary bytes (`assets_lock_digest`,
   `crates/crpg-data/src/package.rs:241`, hashes lock bytes only), and a
   `crpg-data` helper would be a second crate in this task, so `crpg-cli`
   gains `blake3 = { workspace = true }` and hashes each import source
   itself. A plan-carried `digest` that differs from the recomputed bytes is
   `bad_value` at `/ops/<i>/digest`; absent (`None`) the host fills it
   before compiling (T103's §Reading 19 hands the host this job).
   *Rejected:* vendoring a hash (a second implementation of a data-owned
   digest); trusting a plan-carried digest (it would bless unchecked bytes).
6. **Two-phase commit with backups, not migrate's bounded writes.** Stage:
   every new byte (save-plan writes and asset copies) lands as a sibling
   temp `<name>.crpg-part` under `<root>/.crpg-stage/` (same filesystem, so
   renames never cross devices), each `write_all` + `sync_all` (the T012b
   discipline, `docs/architecture/crpg-cli.md:552`). Commit, in lexical final
   path order: backup any existing target into the stage dir, rename temp
   over target; removals rename the target into the stage dir. Any failure
   before the last rename restores every backup in reverse, deletes the stage
   dir and exits 1 with the tree byte-identical. W3 demands all-or-nothing;
   migrate explicitly promises no rollback
   (`docs/architecture/crpg-cli.md:558`), so its writer cannot be reused.
   *Rejected:* direct writes (a failure between writes violates W3);
   temp-plus-rename without backups (a mid-commit failure still violates W3).
7. **U-T059-1 injects at both phases.** The `CommitFs` trait (production
   `RealFs`, test `FailAfter(n)`, after the `WalkFs` seam precedent,
   `crates/crpg-cli/src/main.rs:1042`) fails the nth filesystem step; the
   test fails every step of a mid-size run and asserts the file-to-byte map
   equals the pre-run map and exit is 1.
   *Rejected:* testing only the staging phase (the commit phase is where
   all-or-nothing is hardest to believe).
8. **Plan size cap.** Plans larger than 8_388_608 bytes are refused before
   parsing as exit-1 `cannot read <logical>: too_large` (the CLI-owned `io`
   shape, `crates/crpg-cli/src/main.rs:995`); `compile`'s own `too_large`
   still bounds the command count. Without a byte cap a hostile plan exhausts
   memory before the first check.
   *Rejected:* no cap (unbounded read); usage exit 2 (the bytes are content,
   not grammar).
9. **`--json` receipt, exact.** One canonical object (keys sorted by
   `canonical_json`, `crates/crpg-data/src/canonical.rs:74`):
   `{"changed","diagnostics","dry_run","error","handles","ok"}`. `changed`
   entries are `{"path","kind"}` with kind `created`/`modified`/`deleted`
   (lowercase words mapped from `ChangeKind`,
   `crates/crpg-edit/src/document.rs:52`, never its serde spelling).
   `diagnostics` are each data `Diagnostic`'s canonical object plus one
   member `"hint"` (string or null, from `diagnostic_hint`). `error` is null
   on success, else `{"op","code","pointer","message","hint","edit"}` where
   `edit` is the `EditError` `Display` or null. Text form: stdout gets one
   `<kind> <path>` line per change then one `Display` line per diagnostic
   (` (hint: <hint>)` appended when present); on refusal stdout is empty and
   stderr gets one `crpgc apply: <OpError Display>` line (or the data-owned
   line for io). `--json` writes the receipt to stdout with stderr empty even
   on refusal, but never promises JSON for an unparsable command line (the
   validate rule, `docs/architecture/crpg-cli.md:480`).
   *Rejected:* serde of `ChangeKind`/`OpError` direct (spellings owned by
   other crates); diagnostics without hints (W4 demands `hint` in each).
10. **Parser convention inherited.** `parse_apply`/`parse_help` are private
    hand-rolled `args_os` parsers (the T013 decision stands crate-wide);
    flags occur at most once before or after positionals as separate tokens,
    never `--key=value`; duplicates, unknown flags, extra positionals and a
    missing root are usage exit 2 with exactly `crpgc: usage: <syntax>\n`
    (`crates/crpg-cli/src/main.rs:43`).
    *Rejected:* a parser crate (T013 refused it for this crate already).
11. **Examples are pinned plans, some multi-op.** Each `help op` example is a
    complete `{"schema":"crpg.plan/1","ops":[...]}` document that applies
    clean to a fresh template copy; ops needing context (delete, move,
    connect) use two or three ops. Sources may reuse the `intent_parity`
    cases (T103's §"Manager edits" allows it) and bare `1.5` is allowed
    (T103's Reading 11: bare and quoted fractions are equal).
    *Rejected:* one-op-only examples (half the ops cannot demonstrate
    alone); invented fixture ids (they would rot with the template).
12. **The 24 stems.** `schema` keeps its seventeen
    (`crates/crpg-cli/src/main.rs:558`) and gains the six it lacks —
    `ability`, `effect`, `encounter`, `outcome-table`, `ruleset`, `ui` (the
    `generated_schemas()` files, `crates/crpg-data/src/schema.rs:94, against
    the 23 files in `schemas/`) — plus `plan`, whose bytes are the
    hand-written `PLAN_SCHEMA_JSON` const (no generated source exists;
    T103's §"Manager edits" orders this): an object requiring `schema`
    const `crpg.plan/1` and an `ops` array, where a decimal is
    integer, number or string.
    *Rejected:* deriving `plan` from schemars (no Rust shape exists to
    reflect); leaving the six (W6 says all 23).
13. **Import sources resolve under the root.** An `import` `file` is read
    relative to `<root>` (hermetic tests, no cwd dependence); missing or
    unreadable source is exit-1 io, never usage. Class-to-dir follows T103's
    §Reading 19 (`models`, `textures`, `portraits`, `audio`, `fonts`).
    *Rejected:* cwd-relative (breaks the black-box temp-copy convention).
14. **M3/M4 stay procedures, not cargo tests.** U-T059-4 is the M1
    candidate run (`authorbench.py run --design intent-v1`, tools per
    `docs/adr/0038-authoring-ux.md:568`) with the M3 pass rule
    (`docs/adr/0038-authoring-ux.md:580`) and the M4 held-out brief
    (`docs/adr/0038-authoring-ux.md:593`), after the M2 scorer erratum. No
    cargo test can assert them; Behaviour B-16 pins the thresholds and the
    evidence is the run logs.
    *Rejected:* a placeholder test asserting nothing (verify-only bans it).

## Interface

Every public item documented; `#![forbid(unsafe_code)]` holds;
`crates/crpg-cli/AGENTS.md:71` allows the `blake3` addition with this
contract as justification. `Outcome` is the existing process-result shape
(`crates/crpg-cli/src/main.rs:1839`).

```rust
/// `crpgc apply` (T059a; `crates/crpg-cli/src/apply_plan.rs`).
pub(crate) struct ApplyArgs {
    pub campaign_root: std::path::PathBuf,
    pub plan: PlanSource,
    pub dry_run: bool,
    pub json: bool,
}
pub(crate) enum PlanSource {
    /// Read `<plan-path>` bytes (bounded by B-3).
    File(std::path::PathBuf),
    /// Read stdin to end (the `-` form; same bound).
    Stdin,
}
pub(crate) fn parse_apply(args: &[OsString]) -> Result<ApplyArgs, CliError>;
/// Host-entropy fresh ids (Reading 4); tests use `fresh(n)` instead.
pub(crate) struct EntropyFresh { /* seed, counter */ }
impl Iterator for EntropyFresh { type Item = crpg_core::Ulid; /* ... */ }
/// BLAKE3 of an import source's bytes (`crates/crpg-data/src/types.rs:71`).
pub(crate) fn hash_import_source(bytes: &[u8]) -> crpg_data::Digest;
/// Filesystem seam for the staging commit (Reading 7).
pub(crate) trait CommitFs { /* create_dir, write, sync, rename, remove, read */ }
pub(crate) struct RealFs;
pub(crate) fn run_apply(args: &ApplyArgs, fs: &impl CommitFs) -> Outcome;
```

```rust
/// `crpgc help` / `schema plan` (T059b; `crates/crpg-cli/src/help.rs`).
/// One row per C3 operation (`docs/adr/0038-authoring-ux.md:240`): its word,
/// its 3–4 sentence description, and its example plan (Reading 11).
pub(crate) const OP_HELP: [(&str, &str, &str); 13];
/// Hand-written `crpg.plan/1` JSON Schema (Reading 12).
pub(crate) const PLAN_SCHEMA_JSON: &[u8];
/// All 24 `schema` stems, sorted (Reading 12).
pub(crate) fn all_stems() -> [&'static str; 24];
pub(crate) fn parse_help(args: &[OsString]) -> Result<HelpArgs, CliError>;
pub(crate) fn run_help(args: &HelpArgs) -> Outcome;
```

Command surface (usage strings):

```text
crpgc apply <campaign-root> <plan-path|-> [--dry-run] [--json]
crpgc help [<command> | op <op>]
crpgc schema <stem>   (24 stems; behaviour as today plus the new ones)
```

## Behaviour

Normative. "The tree" is every regular file under `<root>`. Order of
operations: parse whole command (before any I/O) → collect → load → read
plan → hash import sources → compile with host digests and entropy fresh →
`apply_ops` in memory → `save_plan` → stage → commit → report.

- **B-1. Grammar.** `crpgc apply <campaign-root> <plan-path|-> [--dry-run]
  [--json]`; `<plan-path>` `-` reads stdin. Flags at most once each, before
  or after positionals, separate tokens (Reading 10). Anything else is usage
  exit 2 with exactly `crpgc: usage: crpgc apply
  <campaign-root> <plan-path|-> [--dry-run] [--json]\n`.
- **B-2. Collection and loading.** The existing T011b collector (root-ancestor
  and entry symlink rejection, `/`-joined logical paths) and
  `load_for_command` run unchanged; failures are the existing exit-1 lines.
  The CLI owns no traversal change.
- **B-3. Plan intake.** Plan bytes come from the file or stdin, at most
  8_388_608 bytes, else exit-1 `cannot read <logical>: too_large`. Bytes go
  to T103's `parse_plan`; a `bad_plan` refusal exits 1 with nothing written.
  `file` members of `import` ops resolve under `<root>` (Reading 13).
- **B-4. Host inputs.** Each `import` source is read and `hash_import_source`
  fills a missing `digest`; a carried digest that differs is `bad_value` at
  `/ops/<i>/digest`. New ids come from `EntropyFresh` in C2's pinned order.
  `compile` then one in-memory `apply_ops`; any `OpError` exits 1 with the
  tree untouched (even `parse_plan`'s equals-`Op` guarantee for `1.5`/`"1.5"`
  holds here).
- **B-5. Commit.** `save_plan`'s writes plus the asset copies stage and
  commit per Reading 6, in lexical final-path order, with `Remove` entries
  applied last in the same order. Success deletes the stage dir. No backup,
  temp or part file remains on any path.
- **B-6. Failure atomicity.** Any refusal or filesystem failure at any step
  before success leaves the tree's file-to-byte map identical and exits 1
  (U-T059-1; proven by T-3). A failure that itself prevents restore is exit
  1 `crpgc apply: internal commit failure`.
- **B-7. Dry run.** `--dry-run` compiles and applies in memory and reports,
  but creates no file, changes no byte and creates no stage dir (U-T059-2;
  proven by T-4). Exit 0 even with diagnostics.
- **B-8. Exits.** 0: committed, or dry-run succeeded, even with diagnostics.
  1: refused (`OpError`, io, oversize, internal) — nothing written. 2: usage
  (`crates/crpg-cli/AGENTS.md:20`). Diagnostics never flip 0 to 1.
- **B-9. `--json` receipt.** Stdout is the canonical receipt object
  (Reading 9) plus one LF; stderr empty; on refusal `ok` is false and
  `error` is the projection. `handles` maps every bound name to its
  uppercase ULID text (`crates/crpg-core/src/ulid.rs:8` encodes uppercase).
  `changed` is the save plan's paths in lexical order (asset copies
  included), `diagnostics` carry each finding's `hint` (`diagnostic_hint`,
  null when none).
- **B-10. Text form.** Exit 0: stdout one `<kind> <path>` line per change in
  receipt order, then one data `Display` line per diagnostic with
  ` (hint: <hint>)` appended when the hint exists; stderr empty; a clean
  no-change run prints nothing. Exit 1: stdout empty; stderr one line
  (`crpgc apply: <OpError Display>`; the data-owned line for io).
- **B-11. Help root.** `crpgc help` (no args) lists the thirteen commands
  (`replay validate migrate new schema explain fmt lock run demo play apply
  help`) with one summary line each, exit 0. Unknown command, `help op`
  without a word, or extra positionals are usage exit 2.
- **B-12. Help per command and per op.** `crpgc help <command>` prints that
  command's usage plus a short description. `crpgc help op <op>` prints the
  `OP_HELP` description (3–4 sentences) and its example plan in a fenced
  json block. Every example applies clean to a fresh template copy
  (W5, U-T059-3; proven by T-9).
- **B-13. Schema stems.** `crpgc schema <stem>` accepts all 24 stems
  (Reading 12); the 23 document stems write `generated_schemas()` bytes
  unchanged, `plan` writes `PLAN_SCHEMA_JSON` unchanged; anything else is
  usage exit 2. A plan using a bare `1.5` validates against the `plan`
  stem's decimal rule (integer, number or string).
- **B-14. Asset copies (A4).** Each passing `import` copies its source bytes
  to `assets/<class-dir>/<as>.<ext>` inside the same commit as the documents
  (`docs/adr/0038-authoring-ux.md:435`); undoing the record leaves the file
  unrecorded (Problems reports it unused — the editor's read, not this
  task). Removing an asset is `delete` with C8's rule via `RecordAsset`.
- **B-15. U-T103-5 plays here.** T103's `u_t103_5.plan.json` applies to a
  template copy with `crpgc apply` (exit 0), `crpgc validate` is clean, and
  `crpgc play` with scripted answers exits 0 (T103's §"Manager edits").
- **B-16. Measurement (U-T059-4).** The M1 candidate run and the M3/M4 gates
  run as procedures with these pins: valid and playable ≥ 48/50 overall and
  ≥ 9/10 per brief; ≤ 1 timeout; per-brief mean steps ≤ 70% of baseline
  (small ≤ 50.2, medium ≤ 66.8, large ≤ 71.6, ruleset-small ≤ 44.9,
  extend ≤ 17.4); mean failed calls ≤ 50% of the re-scored baseline; no
  final state with a named diagnostic
  (`docs/adr/0038-authoring-ux.md:580`,
  `docs/adr/0038-authoring-ux.md:593`). Evidence is the run logs, kept with
  the M2 re-score.
- **B-17. Platform.** Every check above runs on Windows and Linux headless
  with no Godot (`docs/adr/0038-authoring-ux.md:845`); no GUI behaviour is
  specified here. The CLI stays a thin consumer
  (`docs/architecture/crpg-cli.md:64`): no intent, validation, digest or
  hash semantics beyond the byte hash of Reading 5.
- **B-18. T103 first.** No T059 code is written until T103a–g are merged;
  `apply` needs the full thirteen ops plus codec and `RecordAsset`, the
  tests need the templates. The new campaign/templates task may run beside
  T059 (it consumes T103g, not T059).

## Errors

`<i>` is the operation index. T103's closed code set is carried unchanged
(T103's §Errors table); `--json` projects it per Reading 9. CLI-added rows:

| Condition | Exit | Line (text form) |
|---|---|---|
| usage (B-1, B-11, bad stem) | 2 | `crpgc: usage: <syntax>\n` for the recognized command |
| plan > 8_388_608 bytes | 1 | `cannot read <logical>: too_large` (`Display` of the `io` diagnostic) |
| carried `digest` ≠ source bytes | 1 | `OpError` `bad_value` at `/ops/<i>/digest`, hint `import with the digest of the file bytes` |
| `OpError` from compile/apply | 1 | `crpgc apply: <OpError Display>`; `--json` carries the projection |
| import source missing/unreadable | 1 | `cannot read assets/<dir>/<as>.<ext>: <kind>` is wrong; the true line names the plan-relative source: `cannot read <file>: <kind>` |
| stage dir already exists | 1 | `cannot stage <root>: exists` |
| any step fails incl. restore | 1 | the failing step's line; restore failure `crpgc apply: internal commit failure` |
| unparsable engine version | 1 | the existing `crpgc apply: internal engine version failure` (as T011b) |
| canonical serialization failure | 1 | the existing fixed internal line (as T011b) |

## Tests

Black-box first (`env!("CARGO_BIN_EXE_crpgc")` over private temp template
copies), seams second (`main.rs` parser matrix, `CommitFs`-injected I/O).
Each case names its control and what makes it fail ("fails if"). Every
failing case also asserts the tree's file-to-byte map is unchanged.

- **T-1 grammar.** `apply` with `--dry-run --dry-run`, `--json=x`, an extra
  positional, or no root → exit 2 with exactly the B-1 usage line. Control:
  the minimal `{"schema":"crpg.plan/1","ops":[]}` plan on a template copy →
  exit 0, stdout empty in text form, `{"changed":[],"diagnostics":[],"dry_run":false,"error":null,"handles":{},"ok":true}\n`
  in `--json` (keys sorted). Fails if any usage byte differs or the empty
  plan writes.
- **T-2 ids from the host.** A one-`create` plan run twice (real, `--json`)
  gives different handle ULIDs, both 26-char uppercase; masking
  `[0-9A-Z]{26}` makes the receipts byte-equal. Control: the same plan with
  injected `fresh(100)` through `run_apply` gives handle `id(100)` text
  `00000000000000000000000004`. Fails if two runs share an id or any id is
  lowercase.
- **T-3 all-or-nothing (U-T059-1).** A 4-write plan (create creature, place,
  text, import with a 3-byte source) run with `FailAfter(n)` for every n
  from 0 through the step count: each run exits 1 and the file-to-byte map
  (documents and `assets/`) equals the pre-run map; the run with no failure
  exits 0 with 4 `changed` entries (3 documents + `assets/models/goblin.glb`
  `created`). Fails if any injected failure leaves a byte changed or a
  stage/temp file behind.
- **T-4 dry run (U-T059-2).** `--dry-run --json` then real `--json` of the
  T-3 plan: maps equal after masking ULIDs, `dry_run` true then false, and
  the dry run changed no file (byte-map equal, no `.crpg-stage`). Fails if a
  byte differs or the receipts differ outside ids and `dry_run`.
- **T-5 refusal writes nothing.** A plan whose third op is `set
  creature:nosuch /tags []` → exit 1, stderr `crpgc apply: op 2:
  unknown_ref at /ops/2/what: no creature with short name nosuch`, tree
  unchanged. Control: the first two ops alone → exit 0. Fails if the two
  good ops persist.
- **T-6 receipt shape.** A run with one change and one diagnostic: `--json`
  parses to exactly the six keys in order `changed diagnostics dry_run
  error handles ok`; `changed` is `[{"kind":"modified","path":"locale/en.json"}]`
  for a text op; the diagnostic object is data's members plus `"hint"`
  (a string beginning with an operation word). Fails if a key is missing,
  misordered, or a hint is absent.
- **T-7 text shape.** The T-6 run in text form: stdout is `modified
  locale/en.json\n` plus one diagnostic line ending ` (hint: …)\n`; stderr
  empty. The T-5 run: stdout empty, stderr exactly the one error line.
  Fails if a stream carries the other's bytes.
- **T-8 digest mismatch.** An `import` whose carried `digest` is 64 `0`s
  with a 3-byte source → exit 1 `bad_value` at `/ops/0/digest`, nothing
  written. Control: same op without `digest` → exit 0 and
  `assets/models/goblin.glb` holds the 3 bytes. Fails if the mismatch
  commits or the filled digest differs from `blake3` of the source.
- **T-9 every example applies (U-T059-3).** For each of the 13 ops:
  `crpgc help op <op>` stdout's fenced json block parses; applied to a
  fresh template copy it exits 0 with empty stderr (text form). The `place`
  example creates then places; the `delete` example creates then deletes;
  the `connect` example builds quest, state and move. Fails if any example
  exits non-zero.
- **T-10 help lists.** `crpgc help` stdout names all thirteen commands;
  `crpgc help apply` prints the B-1 usage; `crpgc help op place` prints a
  3–4 sentence description and a fenced plan; `crpgc help frobnicate` and
  `crpgc help op teleport` are exit 2. Fails if a command is unlisted or an
  unknown word exits 0.
- **T-11 stems.** Each of the 24 stems exits 0 with bytes equal to
  `generated_schemas()` (23) or starting `{"$schema":` (plan); `crpgc
  schema dragon` is exit 2. A plan with `"value":1.5` validates against the
  `plan` stem's decimal rule. Fails if a stem is missing or `plan` rejects a
  bare fraction.
- **T-12 stdin.** The empty plan piped via `-` behaves exactly as T-1's file
  control; a missing file is exit-1 io, not usage. Fails if `-` reads the
  terminal or a missing path exits 2.
- **T-13 story plan (U-T103-5 plays half).** T103's `u_t103_5.plan.json`
  applies to a template copy (exit 0), `crpgc validate` on the result is
  exit 0 silent, and scripted `crpgc play` exits 0. Fails if any step needs
  a hand edit.
- **T-14 oversize.** A 8_388_609-byte plan (valid prefix, padded inside a
  string) → exit 1 `cannot read <plan>: too_large`, tree unchanged.
  Control: the same plan at exactly the cap parses. Fails if the cap is
  off by one.
- **T-15 measurement procedure (U-T059-4).** Not a cargo test: the M1 run,
  M3 comparison and M4 held-out run execute with the B-16 pins; this case
  records their log paths. Fails if a gate is skipped or a threshold
  relaxed without the user.

## What must not change

- `src/apply.rs` (provisional reference intents), `src/combat_apply.rs`,
  every existing subcommand's grammar, exit bytes and stream discipline, and
  the `0/1/2` buckets (`crates/crpg-cli/AGENTS.md:20`).
- `is_schema_stem`'s seventeen existing arms stay byte-identical; T059b only
  appends (`crates/crpg-cli/src/main.rs:558`).
- No `crpg-edit`, `crpg-data`, `crpg-core` or testkit source, test, doc or
  fixture edit; no `schemas/` change; no manifest change beyond the one
  `blake3` line; no lint, workflow, toolchain or contract edit.
- Existing suites pass unchanged; no test weakened, no golden added or
  re-baselined, no runtime skip.

## Dependency edges

`crates/crpg-cli/Cargo.toml` gains `crpg-edit = { path = "../crpg-edit" }`
and `blake3 = { workspace = true }`, each with the T011b-style comment
naming the direction and the justification (Reading 5; T103's driver and
codec). `tools/lint/deps.py:70` already allows `crpg-cli` everything except
`crpg-godot`, so the lint needs no edit; T059 records the edge
(`docs/adr/0038-authoring-ux.md:842`). `crpg-server` stays excluded from
`crpg-edit` (`tools/lint/deps.py:69`); nothing here touches the server.

## Out of scope

- T103's own contract (ops, codec, `RecordAsset`, templates, U-T103-1..5
  except the U-T103-5 play half T103 hands over, B-15).
- The GUI and editor (I8 Apply plan…, undo presentation), the bridge, Play
  from here, sidecars (never C operations).
- `crpgc new campaign`, templates data, K1/K2/U-K (the templates task owns
  them over T103g).
- A2 byte checks, thumbnails, asset use/remove UI (the asset task's).
- M1–M4 execution itself (procedures with logs, B-16/T-15), the M2 scorer
  fix, `tools-intent.txt`.
- Manager edits to other contracts (T061's picker, T110's origin field).

## Open questions

1. **Should `--dry-run` print ids at all, or mask them?** U-T059-2 says the
   receipt is the same except ids, which concedes real (random) ids in the
   dry-run output. Recommendation: print them (simpler; agents diff with
   masking as T-4 does).
2. **Should the stage dir be fixed-name or pid-suffixed?** A fixed
   `<root>/.crpg-stage/` collides noisily (good: second apply refuses) but a
   crashed run blocks the next until cleaned. Recommendation: fixed name
   plus the `exists` refusal (B-6 row); no hidden resume.

## Agent log

- 2026-12-02 (UTC) · opencode-go/muse-spark-1.3-contributor + T059-draft-b · Drafted the blind T059 contract (two serial crpg-cli parts, entropy/design readings, staging-commit discipline, exact receipt shapes, per-behaviour tests) from the fact sheet, ADR-0038, the CLI surface and T103's handoff, because the final contract needs a complete blind starting point.
