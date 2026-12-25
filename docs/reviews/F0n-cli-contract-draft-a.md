# T199 (F0n) contract — blind draft A

Draft status: **not a contract**. Base `78f7d2146da671e3cd247453f9267d888d7a6c50`
(`T199-facts` merge; the tree is the fact pack's base tree). Every line number
below is at this base. Paths under `crates/crpg-cli/` have no prefix unless
named. All production code changes are in `crpg-cli`; the only non-`crpg-cli`
test/product files touched are test pins named in "What must not change" and
the pin table.

## Parts

| Part | Crate | Scope | Proves | Size |
|---|---|---|---|---|
| T199a | `crpg-cli` (+ `Cargo.toml`, `Cargo.lock`) | add `crpg-game` and `crpg-persist` edges; replace the CLI private walker with thin `crpg_persist::walk_campaign*` wrappers over `crpg_game::CAMPAIGN_LIMITS` and `crpg_game::campaign_document_path`; map `WalkError` to the existing `Diagnostic` shape; delete the walker; adapt the seam fakes and add limit pins | AT22 (CLI half), dependency edges | medium |
| T199b | `crpg-cli` (+ test snapshots/manifest pins in `crpg-data/tests`) | `validate` calls `crpg_game::compile` once; map the four `CompileError` variants; render `Invalid`/`Compiled.findings` through the unchanged plain/`--json` renderers; update the fixture pins and add AT12b CLI tests | AT12b, A3.8, A2.2, loading once | large (mostly pin edits) |
| T199c | `crpg-cli` | replace `CombatAdapter` with a `GameDefinition`-backed `DefinitionAdapter`; `replay --campaign`, `demo` and `play` compile once and use `spec_tables().encounter`; delete the copied `EncounterSpec` construction; update adapter/replay pins; document `play` as a sim demo and update CLI docs | A3.1/A3.8 definition on the CLI, goldens unchanged, R1 F9 | medium |

Order: T199a, T199b, T199c, one commit each, one batch. Every part leaves the
full gate list of `crates/crpg-cli/AGENTS.md:95–105` green. T199b is one
commit because the suite pins it changes (`validate`, `fmt`, `migrate`,
`scaffolding`, `stems_and_props`, `expected.json`) fail immediately after the
`validate` code change; do not split code and pins.

## Readings

1. **What this row owns and the three-crate boundary.** Row F0n
   (`docs/adr/0039-crpg-range-and-scope.md:1814`) is `crpg-cli`: `validate`
   runs `compile`; the shared walker with `CAMPAIGN_LIMITS` replaces the CLI's;
   the CLI walker and `CombatAdapter`'s spec copy are deleted; `play` is a sim
   demo. `crpg-data`, `crpg-game`, `crpg-persist` and `crpg-script` production
   code do not change. The `crpg-data` changes are test-fixture pins only
   (Readings 8, 11).
2. **Two new manifest edges, no external dependency.** `crates/crpg-cli/Cargo.toml`
   gains `crpg-game = { path = "../crpg-game" }` and
   `crpg-persist = { path = "../crpg-persist" }` among `[dependencies]`
   (`:7–24`). `tools/lint/deps.py:73` already allows everything except
   `crpg-godot`; no lint table changes. `Cargo.lock` changes only
   `crpg-cli`'s `dependencies` list (`Cargo.lock:141–150`) to add
   `"crpg-game"` and `"crpg-persist"`; both packages already exist in the lock
   (`:191`, `:245`) and no external package is added.
3. **One walker, called, not reimplemented (A3.3).** Delete every traversal
   function from `main.rs`: `check_walk_root_ancestors` (`:1070–1106`), the
   CLI `WalkFs` trait (`:1062–1066`), local `EntryKind` (`:1037–1042`), local
   `RealFs`'s `WalkFs` impl (`:1110–1131`), `collect_into` (`:1207–1251`),
   `collect_file_entry` (`:1261–1298`). Keep the thin wrappers
   `collect_campaign_files`, `collect_campaign_files_with` and
   `collect_campaign_files_and_paths_with` with the same return types, but
   their body is one `crpg_persist::walk_campaign` /
   `walk_campaign_with_paths` call with:
   - `limits` copied field by field from `crpg_game::CAMPAIGN_LIMITS`
     (the re-export of `crpg_data::CAMPAIGN_LIMITS`, `loader.rs:21–27`), as
     T193 Reading 17 requires (`crpg-persist`'s `WalkLimits` and
     `crpg_data::CampaignLimits` are distinct types);
   - classifier `crpg_game::campaign_document_path` (the re-export the ADR
     names, `docs/adr/0039-crpg-range-and-scope.md:1073–1074`).
   All seven production callers use the wrappers: `validate` (`:1640`) if it
   still calls it, `migrate` (`:1684`), `explain` (`:1936`), `fmt` (`:1986`),
   `replay --campaign` (`:2626`), `demo` (`demo.rs:50`), `play`
   (`play.rs:54`). `migrate` and `fmt` keep the `_with_paths` variant for the
   rewrite hard-link check (`:1196–1199`). `EntryKind` in `RewriteFs`
   (`:1343–1358`) becomes `crpg_persist::EntryKind`; the CLI's non-walker
   `entry_kind` helper (`:1046–1056`) may remain returning it. Implement
   `RewriteFs` for `crpg_persist::RealFs` (the trait is local), so `migrate`
   and `fmt` pass one `&crpg_persist::RealFs` for both bounds.
4. **`WalkError` mapping preserves every existing CLI message and JSON field.**
   One private mapper, with no walker logic:
   - `WalkError::Io { op, logical, kind }`: `file = Some(SourcePath)` when
     `op` is `Read` or `Classify` and `logical.parse::<SourcePath>()` succeeds
     (the shared walker reaches both only after the classifier returned
     `Some`), else `None`; `message = format!("cannot {op} {logical}: {kind}")`
     with `op`/`kind`'s `Display`; code `DiagnosticCode::Io`; severity `Error`;
     pointer empty; no fix. Map `WalkIoKind::NotAFile` and `Other` to the
     CLI's `IoKind::IoError` so both show `io_error`, matching
     `crates/crpg-persist/src/walk.rs:148`.
   - `WalkError::Classify { error, .. }`: `crpg_data::diagnostic_for_data_error(&error)`
     (the CLI's current classifier mapping, `main.rs:1272–1274`), warning-free
     one diagnostic.
   - `WalkError::Limit { limit, logical }`: code `DiagnosticCode::ContentLimit`
     (`"content_limit"`), severity `Error`, pointer empty, no fix, message
     exactly `format!("{limit} limit exceeded at {logical}")`; `file` is
     `logical.parse::<SourcePath>().ok()` for `FileBytes`/`TotalBytes` and
     `None` for `Entries`/`Depth` (their `logical` is a directory or
     `<campaign-root>`). This is the only new text; no existing I/O text or
     `file` field changes, so the symlink/read/list/root pins
     (`tests/validate.rs:561–616`, `:623–663`, `:472–517`) stay byte-equal.
5. **`validate` is one compile, one load.** `run_validate` (`:1639–1659`)
   still collects files with the shared walker, but calls only
   `crpg_game::compile(&files, engine_version)`; it no longer calls
   `validate_files` (`:1558–1564`), so `load_campaign` runs once inside
   `compile` stage 2 (`crates/crpg-game/src/compile.rs:97`). The helper
   `validate_with_engine_version` keeps its `Result<Vec<Diagnostic>, ()>`
   signature to preserve the unit seam (`:3393–3407`):
   `Ok(compiled) => Ok(compiled.findings)`;
   `Err(CompileError::Invalid(d)) => Ok(d)`;
   `Err(CompileError::Load(e)) => Ok(vec![diagnostic_for_data_error(&e)])`;
   `Err(CompileError::Pages(e)) => Ok(vec![page_error_diagnostic(&e)])`;
   `Err(CompileError::EngineVersion { .. }) => Err(())`.
   `Err(())` keeps the exact `ENGINE_VERSION_FAILURE`
   (`crpgc validate: internal engine version failure\n`, `:102`) exit 1.
6. **How each `CompileError` becomes output.** A table, because each variant
   has one shape and the `--json` emit uses `crpg_data::canonical_json` on the
   same `Vec<Diagnostic>` (`main.rs:1653–1655`):
   - `EngineVersion { text }`: `crpgc validate: internal engine version failure\n`
     on stderr, stdout empty, exit 1 (in plain and `--json`; this is the
     existing release-bug fixed text, not a diagnostic).
   - `Load(error)`: exactly one diagnostic `crpg_data::diagnostic_for_data_error`
     (`validation.rs:290–319`), rendered like today; `Limit` is
     `ContentLimit`, `Malformed`/`Layout`/... unchanged.
   - `Invalid(findings)`: the `Vec<Diagnostic>` itself, in compile order.
     Every stage-3 error/ warning, every stage-4 error, and nothing dropped,
     merged, deduplicated or re-sorted. If any finding is `Severity::Error`
     exit 1, else 0 (in practice `Invalid` always contains an error).
   - `Pages(error)`: one synthetic diagnostic (no `crpg-script` edge is
     allowed, `docs/adr/0039-crpg-range-and-scope.md:1657–1658`, so the CLI
     cannot inspect `PageProblem`s): `file: None`, `pointer: ""`, `severity:
     Error`, `code: DiagnosticCode::UnknownAction`, `message:
     error.to_string()` (e.g. `event pages refused: 000…P000 unknown_action at
     /graphs/0/nodes/0/body/call/action_id`), `suggested_fix: None`. This keeps
     the six-field wire shape; see open question 1.
   - `Ok(compiled)`: `compiled.findings` (warnings only; `compile.rs:102–107`,
     `:115–118`). Warnings print and exit 0, exactly `exit_for`
     (`main.rs:1589–1598`); plain prints the lines in returned order, `--json`
     emits the canonical array (`[]\n` only when there are zero findings),
     stderr stays empty in JSON mode.
   The renderers `plain_outcome`, `json_outcome`, `exit_for` and the
   `SERIALIZATION_FAILURE` fallback (`:104–106`, `:1619–1632`) do not change.
7. **Finding order and duplicates when both layers report.** `compile` stage 3
   returns `crpg_data::validate(&loaded)` (sorted by its key) concatenated with
   `crpg_data::validate_runnable(&loaded)` (sorted by the same key), then stage
   4 appends entry, override and page findings in compile order
   (`compile.rs:100–118`). `crpgc validate` prints that exact vector. Two
   findings with the same file/pointer/code or different severities are both
   kept; the CLI does not merge by pointer or sort globally. So the new
   `broken_references` bytes are the old 14 `validate` entries followed by the
   7 `validate_runnable` entries in runnable order, not a globally sorted
   array.
8. **Fixture route chosen: surface compile's full `Invalid` vector.** The
   alternative (call data validation first and skip compile on data errors, or
   print only `validate` findings when both run) was rejected: it would either
   load twice or hide runnable errors and break "validation is the same
   compile". The chosen route changes every pin that runs `crpgc validate` on
   `one_area_one_creature`, `migration_v1/campaign` or `broken_references`
   (or copies of them), listed with old/new expected output in "Pins that must
   change". Each change replaces a weaker old expectation with an exact new
   compile expectation and removes no assertion; no old snapshot is edited
   (the data-owned `broken_references.diagnostics.json` still pins
   `validate_files`' 14 findings). New snapshots live beside the old one, with
   names `broken_references.compile.diagnostics.json`,
   `one_area_one_creature.diagnostics.json`, `migration_v1.diagnostics.json`;
   `expected.json` entries for the two formerly-clean fixtures become
   `"diagnostics"` with those snapshot paths (open question 2).
9. **What replaces `CombatAdapter` in `demo`, `play`, `replay --campaign`.**
   `combat_apply.rs` keeps payload decode, identity binding, `Applied`, and
   `perform`/`step`/`require_end_outcome`/`decode_ulid`, but the field
   `loaded: LoadedCampaign` and the whole spec copy in `apply_init`
   (`combat_apply.rs:211–285`: finding encounter/ruleset/abilities/tables/
   placements/creatures/effects and constructing `EncounterSpec`) are deleted.
   A new `DefinitionAdapter` owns the `GameDefinition`, and `apply_init` calls
   `let tables = self.definition.spec_tables(); let spec =
   tables.encounter(encounter_id).ok_or_else(|| format!("unknown encounter
   {encounter_id}"))?;` then `crpg_sim::start_encounter(world, &spec)` and
   the existing binding assertions (participants order and ability match).
   Every error string and precedence pinned by `combat_apply.rs:406–956` is
   preserved; `"init failed: missing ruleset …"` and `"init failed: missing
   ability …"` are no longer reachable from a compiled definition (compile
   refuses those dangling references before a definition exists), so they are
   dropped with the copy and no test pinned them.
   `combat_intents(definition: GameDefinition) -> crpg_testkit::ApplyInput`
   wraps `DefinitionAdapter`. `run_combat_replay_with`, `demo::run` and
   `play::run` replace `load_for_command` + `crpg_data::validate` with
   `compile_for_command(&files, engine_text, <command failure line>)` and
   ignore `Compiled.findings` warnings on success, so success output is
   unchanged. `Show::from_loaded(definition.campaign(), …)` stays unchanged
   (presentation still from the loaded campaign; open question 6).
10. **Goldens stay byte-identical, and why.** No golden, `.replay` or fixture
    byte changes. `combat_basic` and `combat_srd` have no placement overrides
    and no factions/relations, so `SpecTables::encounter` builds the same
    encounter, abilities, tables, placement/creature tables and effects as the
    deleted code, except `hostility: Some(empty)`. T193d D4 proves for every
    shipped campaign and every encounter that a world started from
    `spec_tables().encounter(id)` has the same `start_encounter` result, the
    same `state_hash` and the same serialized `World` as today's `SpecParts`
    assembly; for override-free content `SpecTables` keys creatures by
    placement id but the effective creature equals the prefab and `start`
    never reads `creature.id` (T193 Reading 10), so `World` bytes are
    identical. `demo`/`play` printed blocks read only `Show` name
    tables and world reads, unchanged. Therefore `combat_basic_*.golden`,
    `srd_lite_*.golden`, `replay_basic_*.golden`, `combat_basic.replay`,
    `combat_srd.replay`, `replay_basic.replay`, demo's native golden test
    (`tests/demo.rs:852–872`) and all `combat_replay`/`srd_replay` tests keep
    their exact bytes. A campaign with an override or relation would now
    fight with it; that is proved by new adapter tests, not by moving a
    fixture.
11. **`play` is documented as a sim demo.** In `crates/crpg-cli/AGENTS.md`
    invariant 9 and `docs/architecture/crpg-cli.md` §Play, state that
    `crpgc play` is a terminal demo over `crpg-sim` on a compiled definition,
    not a host, has no save/persistence/authority role, and does not replace
    the future embedded/live host (ADR-0039 `:1225`, R1 F9). The existing
    contract facts (options from `legal_actions`, computer rule, `Quit.`,
    0/1/2 buckets, shared `Show`) stay. Update `AGENTS.md` "Allowed
    dependencies" (`:82–93`) with the two new edges and signed agent log
    entries; update `docs/architecture/crpg-cli.md` validate flow
    (`:501–592`), play contract (`:438–472`) and walker ownership with signed
    entries (root `AGENTS.md` doc attribution rule).
12. **AT12b shape.** A new black-box suite creates a temp copy of
    `crates/crpg-game/tests/fixtures/pages` (read-only source; `pages` compiles
    to warnings and exits 0) and edits `areas/start/triggers.json`:
    - unknown operation id: set graph 0 node 0's `call.action_id` to
      `"combat.no_such_operation"`; expected exit 1 and a JSON diagnostic at
      `areas/start/triggers.json` pointer
      `/graphs/0/nodes/0/body/call/action_id`, code `unknown_action`, severity
      `error`, message `page 0000000000000000000000P000 node
      0000000000000000000000P001 calls "combat.no_such_operation", which no
      engine operation or page action provides`, fix `call an engine operation
      such as rest.take, or a page action such as quest.set` (T194 O-4).
    - page setting a `Graph` variable (T194 manager edit `tasks/T194.md:919–921`;
      use O6's shape while F4 has not landed): add a world variable
      `{"name":"fixture.local","value_type":"text","default":{"type":"text",
      "value":""},"scope":"graph"}` in `worlds/world.json` and set graph 1
      node 0's body to `action` call `"var.no_such_operation"` with args
      `{"name":{"type":"text","value":"fixture.local"},
      "value":{"type":"bool","value":true}}`; expected exit 1 with the unknown
      call finding at `/graphs/1/nodes/0/body/call/action_id` and the use
      finding at `/graphs/1/nodes/0/body/call/args/name`, code
      `unsupported_variable_scope`, message `page
      0000000000000000000000P100 node 0000000000000000000000P101 argument name
      names graph variable "fixture.local", which has no store`, fix `declare
      the variable with campaign or area scope, or remove the argument that
      names it` (T194 O-6). The bare declaration alone compiles (exit 0 with
      its `not_executed` warning at `worlds/world.json` `/variables/0/scope`).
13. **No other command semantics change.** `migrate`, `explain`, `fmt`,
    `new`, `schema`, `lock`, `run`, legacy `replay` (no `--campaign`) keep
    their behaviour except that all directory walks now enforce
    `CAMPAIGN_LIMITS` through the shared walker and their I/O texts stay
    identical (Reading 4). `migrate`/`explain`/`fmt` still use
    `load_for_command` and never call `compile`.

## Shared interface

```rust
// crates/crpg-cli/Cargo.toml (T199a)
crpg-game = { path = "../crpg-game" }
crpg-persist = { path = "../crpg-persist" }

// crates/crpg-cli/src/main.rs (T199a)
use crpg_game::{campaign_document_path, compile, CampaignPagesError, CompileError,
                GameDefinition, CAMPAIGN_LIMITS};
use crpg_persist::{walk_campaign, walk_campaign_with_paths, EntryKind, RealFs,
                   WalkError, WalkFs, WalkIoKind, WalkLimit, WalkOp};

/// Copies the A3.1 campaign limits into the persist walker's four fields.
fn walk_limits() -> crpg_persist::WalkLimits;
/// Maps one shared-walker refusal to the CLI's diagnostic shape (Reading 4).
fn walk_error_diagnostic(error: WalkError<crpg_data::DataError>) -> Diagnostic;
fn walk_kind(kind: WalkIoKind) -> IoKind;
fn collect_campaign_files(root: &Path) -> Result<BTreeMap<SourcePath, Vec<u8>>, Diagnostic>;
fn collect_campaign_files_with<W: WalkFs + ?Sized>(
    fs: &W, root: &Path,
) -> Result<BTreeMap<SourcePath, Vec<u8>>, Diagnostic>;
fn collect_campaign_files_and_paths_with<W: WalkFs + ?Sized>(
    fs: &W, root: &Path,
) -> Result<CollectedCampaign, Diagnostic>;

// crates/crpg-cli/src/main.rs (T199b)
/// `compile`'s diagnostics, with `Err(())` only for an unparsable package version.
fn validate_with_engine_version(
    files: &BTreeMap<SourcePath, Vec<u8>>, engine_text: &str,
) -> Result<Vec<Diagnostic>, ()>;
/// One diagnostic for `CompileError::Pages` (Reading 6; open question 1).
fn page_error_diagnostic(error: &CampaignPagesError) -> Diagnostic;
/// Compiles for `replay --campaign`, `demo` and `play`; success warnings are ignored.
fn compile_for_command(
    files: &BTreeMap<SourcePath, Vec<u8>>, engine_text: &str, failure_line: &str,
) -> Result<GameDefinition, Outcome>;

// crates/crpg-cli/src/combat_apply.rs (T199c)
pub(crate) fn combat_intents(definition: GameDefinition) -> crpg_testkit::ApplyInput;
pub(crate) struct DefinitionAdapter {
    definition: GameDefinition,
    entities: BTreeMap<Ulid, EntityId>,
    initialized: bool,
}
impl DefinitionAdapter {
    pub(crate) fn new(definition: GameDefinition) -> Self;
    pub(crate) fn start(&mut self, world: &mut World, encounter: Ulid) -> Result<(), String>;
    pub(crate) fn perform(
        &mut self, world: &mut World, action: &crpg_sim::CombatAction,
    ) -> Result<Applied, String>;
    pub(crate) fn step(
        &mut self, world: &mut World, payload: &serde_json::Value,
    ) -> Result<Applied, String>;
}
```

`Applied` (`combat_apply.rs:42–63`), `Show` (`demo.rs:251`), all parsers,
`cli_error`, `Outcome`, `plain_outcome`, `json_outcome`, `exit_for`,
`combat_findings_outcome`, `io_outcome`, `data_outcome` keep their signatures.
No public library item is added; the binary stays the only interface.

## T199a — dependency edges, shared walker, limits

### Interface
`Cargo.toml` and `Cargo.lock` as Reading 2. `main.rs` gains the imports,
`walk_limits`, `walk_error_diagnostic`, `walk_kind` and the three wrapper bodies
of the Shared interface. Delete the local walker items listed in Reading 3.
`io_diagnostic` keeps its signature; callers pass `&op.to_string()` or a
`WalkOp` display string. Local `RealFs` becomes the `crpg_persist::RealFs`
re-export/import; `impl RewriteFs for RealFs` (`main.rs:1360–1393`) stays and
its `entry_kind` calls return `crpg_persist::EntryKind`. `FakeFs` in
`main.rs` unit tests (`:3409–3480`) changes from the deleted local `WalkFs`
to `impl crpg_persist::WalkFs`:
`type Reader = std::io::Cursor<Vec<u8>>`, `metadata` unchanged,
`read_dir_names(path, max_names)` returns at most `max_names` scripted names,
`open(path)` returns `Cursor::new(scripted bytes)`; scripted failure cases keep
returning `std::io::Error`. `FakeRewriteFs` and lock/commit fakes keep using
the imported `EntryKind`.

### Behaviour
- **W-1** `crpg-cli` depends on `crpg-game` and `crpg-persist` as workspace
  path crates only; `Cargo.lock`'s `crpg-cli` entry lists both; no external
  package entry is added; `deps.py` passes unchanged.
- **W-2** Each collect call invokes `crpg_persist::walk_campaign` or
  `walk_campaign_with_paths` exactly once with `WalkLimits { file_bytes:
  CAMPAIGN_LIMITS.file_bytes, entries: CAMPAIGN_LIMITS.entries, depth:
  CAMPAIGN_LIMITS.depth, total_bytes: CAMPAIGN_LIMITS.total_bytes }` and
  classifier `crpg_game::campaign_document_path`; the `_with_paths` wrapper
  returns the walker's paths unchanged (all observed regular files, ignored
  included).
- **W-3** `walk_error_diagnostic` produces the old bytes for every non-limit
  case: `Io { op: OpenRoot|List, .. }` has `file: None`; `Io { op: Classify|
  Read, logical, kind }` has `file: Some(SourcePath)` iff `logical` parses as
  a `SourcePath`, with `WalkIoKind::NotAFile` and `Other` rendered `io_error`;
  `Classify { logical, error }` is `diagnostic_for_data_error(&error)` (code
  `invalid_path`, file `None`); messages remain `cannot <op> <logical>:
  <kind>` / the data error's display. No CLI walker code remains: no
  `read_dir`, `symlink_metadata` or recursion over campaign entries outside
  `crpg-persist` (the non-walker rewrite/lock fs seams keep their direct
  reads/checks).
- **W-4** A limit refusal is one `Diagnostic`: `code: ContentLimit`,
  `severity: Error`, `pointer: ""`, `suggested_fix: None`, `message:
  "<limit> limit exceeded at <logical>"`; `file` is `Some(logical)` for
  `file_bytes`/`total_bytes` and `None` for `entries`/`depth`. Plain mode
  prints `<campaign>: error[content_limit]: entries limit exceeded at
  <campaign-root>` (or `<logical>: error[content_limit]: file_bytes limit
  exceeded at <logical>`), stdout empty, exit 1; `--json` emits the same
  canonical six-field object in an array on stdout, stderr empty, exit 1.
  It applies to every walking command, including `migrate`, `explain`, `fmt`
  and the combat commands, before any load/parse.

### Tests
`crates/crpg-cli/src/main.rs` unit tests:
- **WA1 `walker_limits_copy_campaign_limits_fields`** (W-2): `walk_limits()` is
  `WalkLimits { file_bytes: 16_777_216, entries: 65_536, depth: 128,
  total_bytes: 268_435_456 }`.
- **WA2 `walk_error_diagnostic_preserves_existing_io_and_classifier_bytes`**
  (W-3): for constructed `WalkError::Io` values of each `WalkOp`/`WalkIoKind`
  and `WalkError::Classify { logical: "creatures/a b.json", error:
  DataError::InvalidPath { .. } }`: assert `code`, `severity`, `pointer`,
  `file` (`Some` only for classifiable `Classify`/`Read`), exact message
  (`cannot open root <campaign-root>: not_found`, `cannot classify
  <campaign-root>: symlink_at_document_path`, `cannot list <campaign-root>:
  non_unicode_component`, `cannot classify campaign.json:
  symlink_at_document_path`, `cannot classify campaign.json: io_error`,
  `cannot read creatures/hero.json: permission_denied`, classifier
  `invalid_path` with `file: None`), and `to_string()` including the
  `<campaign>`/file prefix.
- **WA3 `walk_error_diagnostic_maps_all_limit_kinds`** (W-4): each of
  `FileBytes("creatures/hero.json")`, `TotalBytes("creatures/hero.json")`,
  `Entries("<campaign-root>")`, `Depth("areas/start/start/deep")` gives code
  `content_limit`, `file` `Some`/`None` as W-4 says, message `<limit> limit
  exceeded at <logical>`, and plain display
  `creatures/hero.json: error[content_limit]: file_bytes limit exceeded at
  creatures/hero.json` or `<campaign>: error[content_limit]: …`.
- **WA4 `no_private_walker_remains_in_cli_source`** (W-3): reads every
  `crates/crpg-cli/src/*.rs` file with `std::fs` and asserts none contains
  `fn collect_into`, `fn collect_file_entry`, `fn check_walk_root_ancestors`,
  `trait WalkFs`, or `impl WalkFs for RealFs`.
- The existing seam tests (`main.rs:3409–3855`) are migrated to the
  `crpg_persist::WalkFs` fake; their assertions stay byte-for-byte.
`crates/crpg-cli/tests/validate.rs` new black-box limit tests:
- **WA5 `validate_depth_limit_is_content_limit_exit_1`** (W-4): a temp copy of
  `one_area_one_creature` with a 129-directory empty chain
  `a/a/.../a` beneath the root (no files) → plain exit 1, stdout empty,
  stderr exactly `<campaign>: error[content_limit]: depth limit exceeded at
  <logical directory>`; `--json` exit 1, canonical single diagnostic with
  `"code":"content_limit"`, `"file":null`, `"severity":"error"`. Name the
  logical path deterministically from the created chain.
- **WA6 `validate_file_bytes_limit_is_content_limit_exit_1`** (W-4): through
  the mapper's unit test plus a real `campaigns/fixtures/combat_basic` temp
  copy whose `locale/en.json` is grown to `16_777_216 + 1` bytes by appending
  `' '` bytes → plain exit 1, stderr `locale/en.json:
  error[content_limit]: file_bytes limit exceeded at locale/en.json`; `--json`
  has `"file":"locale/en.json"` and that message. (The persist half of AT22 is
  already `crates/crpg-persist/tests/walk.rs:662–868`; this part proves the
  CLI mapping.)

### Owns
- crates/crpg-cli/Cargo.toml
- Cargo.lock
- crates/crpg-cli/src/main.rs
- crates/crpg-cli/tests/validate.rs (limit tests only)
- crates/crpg-cli/AGENTS.md (allowed dependencies + walker prose)
- docs/architecture/crpg-cli.md (walker/ownership prose)

## T199b — `validate` on the definition

### Interface
`main.rs`: `validate_with_engine_version`, `page_error_diagnostic`, and
`run_validate` (`:1639–1659`) as in the Shared interface and Readings 5–6.
Delete `validate_files` use; no other CLI command changes. No change to
`crpg_game::compile`, `CompileError` or its `Display`.

### Behaviour
- **V-1** `validate` loads the document set once: `collect_campaign_files`
  calls the shared walker; the only `load_campaign` is inside `crpg_game::compile`;
  `crpg_data::validate_files` is no longer called by the CLI. A structural load
  failure (`CompileError::Load`) is still exactly one `diagnostic_for_data_error`
  diagnostic with its existing text, file and code.
- **V-2** `CompileError::EngineVersion` is the existing fixed
  `crpgc validate: internal engine version failure\n`, stdout empty, exit 1;
  `CompileError::Invalid(d)` prints all elements of `d` (errors and warnings)
  in returned order and exits 1 if any is `Error` (always), 0 otherwise;
  `CompileError::Pages(e)` is one `Diagnostic` with `file: None`,
  `pointer: ""`, `severity: Error`, `code: UnknownAction`, `message:
  e.to_string()`, `suggested_fix: None`, exit 1.
- **V-3** Plain prints each diagnostic's `Display` plus LF on stderr in vector
  order, stdout empty; `--json` prints `crpg_data::canonical_json(diagnostics)`
  on stdout, stderr empty, exit `exit_for(diagnostics)`; warnings-only exits 0.
  The six-field `Diagnostic` JSON shape is unchanged and no diagnostic is
  duplicated, merged or re-sorted.
- **V-4** The checked-in fixture outcomes are exact: `one_area_one_creature` is
  two `Error`s (`unsupported_trigger`, `missing_seat_plan`), exit 1;
  `migration_v1/campaign` is the same two `Error`s plus one `not_executed`
  warning (`quests/migrated.json /states/1/terminal`), exit 1;
  `broken_references` is the 14 data `validate` findings followed by the 7
  `validate_runnable` findings named in "Pins that must change", exit 1.
- **V-5** AT12b: an unknown operation id in a page and a page argument naming
  a `Graph` variable are refused by `crpgc validate`, at the positions and
  with the codes/messages of T194 O-4/O-6 (Reading 12), before any gameplay;
  a bare `World`/`Graph` declaration stays accepted with its `not_executed`
  warning (exit 0 unless another compile finding is an error).

### Tests
`crates/crpg-cli/tests/validate.rs` (pins updated per the pin table, plus new):
- **V1 `validate_one_area_one_creature_plain_prints_two_compile_errors`**
  (V-2, V-3, V-4): from the old `validate_valid_plain_is_silent_exit_0`; exit
  1, stdout empty, stderr exactly the two lines of the new snapshot.
- **V2 `validate_one_area_one_creature_json_byte_equals_compile_snapshot`**
  (V-3, V-4): from the two old `validate_valid_json_flag_*` tests; exit 1,
  stdout byte-equals `one_area_one_creature.diagnostics.json`, stderr empty.
- **V3 `validate_migration_v1_json_byte_equals_compile_snapshot`** (V-4): exit
  1, stdout byte-equals `migration_v1.diagnostics.json` (3 findings).
- **V4 `validate_broken_references_prints_twenty_one_compile_findings`** (V-2,
  V-3, V-4): from the old broken plain/json tests; plain is 21 `Display` lines
  from the new snapshot, JSON byte-equals
  `broken_references.compile.diagnostics.json`; the 14 data entries keep their
  relative order before the 7 appended runnable entries (no global sort).
- **V5 `validate_warnings_only_exits_zero_and_prints`** (V-2, V-3): on
  `campaigns/fixtures/combat_basic`, plain exit 0, stdout empty, stderr is the
  one `implicit_seat_plan` warning line (`campaign.json/players:
  warning[implicit_seat_plan]: no players: one slot controls the side of
  encounter 0000000000000000000000000N's first participant; suggested fix:
  set players to choose what each player controls`); `--json` exit 0 with the
  canonical one-element array.
- **V6 `validate_pages_refusal_is_one_unknown_action_diagnostic`** (V-2): a
  temp copy of `crates/crpg-game/tests/fixtures/pages` with
  `actions/mygame.json` declaring page action `mygame.say` and graph 0 node 0
  calling `mygame.say` → exit 1, `--json` is one diagnostic with file null,
  code `unknown_action`, message `event pages refused:
  0000000000000000000000P000 unknown_action at
  /graphs/0/nodes/0/body/call/action_id`; plain is its `Display` line.
- **V7 `validate_unknown_operation_id_is_refused_at_its_position`** (V-5,
  AT12b): Reading 12's first edit; assert exit 1, whole JSON array contains the
  exact `unknown_action` diagnostic at the pointer and no unexpected error
  (base `implicit_seat_plan`/`not_executed` warnings may appear in order;
  compare whole vector to the compiled expected).
- **V8 `validate_graph_variable_use_is_refused_at_its_position`** (V-5,
  AT12b): Reading 12's second edit; assert exit 1 and the exact ordered vector
  (unknown call finding at `/graphs/1/nodes/0/body/call/action_id` then use
  finding at `/graphs/1/nodes/0/body/call/args/name`, code
  `unsupported_variable_scope`, message/fix verbatim); a second case with
  only the declaration asserts exit 0 and the single `not_executed` warning at
  `worlds/world.json /variables/0/scope`.
- **V9 `validate_compile_error_variants_keep_their_shapes`** (V-1, V-2): unit
  test of `validate_with_engine_version`: `"not-a-version"` → `Err(())`;
  empty map with `"0.1.0"` → one `Layout` diagnostic (from `Load`); a data
  `Limit` map → one `ContentLimit` diagnostic; `page_error_diagnostic` exact
  field values; `EngineVersion` maps to the fixed failure line through
  `run_validate`/the existing seam.
- All existing structural, I/O, symlink, non-Unicode and collision tests stay
  as they are (V-1: single `Load`/walker diagnostic); `ignored_files_are_never_read`
  becomes **V10 `ignored_files_are_never_read_and_base_errors_are_stable`**:
  same junk files on a `one_area` copy still produce only the two base compile
  errors (exit 1), proving junk neither parses nor adds findings.
- `gate_8_manifest_drives_every_fixture_campaign` stays with no code change and
  passes over the new manifest/snapshots (V-4).

Pin-only edits in other suites (no new test logic, exact expectations per
"Pins that must change"): `fmt.rs`, `migrate.rs`, `scaffolding.rs`,
`stems_and_props.rs`. `crates/crpg-data/tests/fixtures/expected.json` and the
manifest literal assertion in `crates/crpg-data/tests/validation.rs:190–203`
move to the three `diagnostics` entries/snapshots; the 14-finding data snapshot
`tests/snapshots/broken_references.diagnostics.json` is untouched and its
`validate_files` test still passes.

### Owns
- crates/crpg-cli/src/main.rs
- crates/crpg-cli/tests/validate.rs
- crates/crpg-cli/tests/fmt.rs
- crates/crpg-cli/tests/migrate.rs
- crates/crpg-cli/tests/scaffolding.rs
- crates/crpg-cli/tests/stems_and_props.rs
- crates/crpg-data/tests/fixtures/expected.json
- crates/crpg-data/tests/validation.rs (manifest literal only)
- crates/crpg-data/tests/snapshots/broken_references.compile.diagnostics.json
- crates/crpg-data/tests/snapshots/one_area_one_creature.diagnostics.json
- crates/crpg-data/tests/snapshots/migration_v1.diagnostics.json
- crates/crpg-cli/AGENTS.md (validate/compile prose; signed)
- docs/architecture/crpg-cli.md (validate contract; signed)

## T199c — definition adapter, combat commands, sim-demo documentation

### Interface
`combat_apply.rs`: replace `CombatAdapter` with `DefinitionAdapter` and change
`combat_intents` to take `GameDefinition`; delete `apply_init`'s document
scans and `EncounterSpec` construction (`:211–285`) and the
`LoadedCampaign`/`EncounterSpec`/`PlacementAndArea` imports they alone used.
`main.rs`: add `compile_for_command`; `run_combat_replay_with` (`:2619–2643`)
calls it instead of `load_for_command` + `crpg_data::validate` and passes the
definition to `combat_intents`. `demo.rs`: `run` (`:44–103`) calls
`compile_for_command`, keeps `Show::from_loaded(definition.campaign(), …)`,
and constructs `DefinitionAdapter::new(definition)`. `play.rs`: `run`
(`:47–133`) likewise, with `ENGINE_FAILURE`; encounter selection
(`has_encounter`/`first_encounter`) reads `definition.campaign()` before the
adapter takes ownership. Doc updates in `crates/crpg-cli/AGENTS.md` invariants
8/9 and `docs/architecture/crpg-cli.md` (§Play, §Combat replay, demo viewer
adapter wording), signed.

### Behaviour
- **C-1** `combat_apply.rs` constructs no `EncounterSpec`, `PlacementAndArea`,
  ability/outcome/placement/creature/effect table: the encounter spec comes
  only from `definition.spec_tables().encounter(encounter_id)`. `Applied`,
  payload decode precedence, ULID decoding, binding assertions and all error
  strings pinned by the unit tests stay identical; `unknown encounter <ulid>`
  is the `None` case.
- **C-2** `compile_for_command` maps `EngineVersion` to the caller's fixed
  `failure_line` (stderr, stdout empty, exit 1), `Load` via `data_outcome`,
  `Invalid(d)` via `combat_findings_outcome(&d)` (all findings in returned
  order, stderr, exit 1), `Pages(e)` via `io_outcome(&page_error_diagnostic(&e))`;
  on `Ok(compiled)` returns `compiled.definition` and ignores warnings (no
  stderr). `replay --campaign`, `demo` and `play` thus load once through
  compile, use the definition for the fight, and preserve their exit codes and
  error ordering (collection → engine/load → campaign findings → replay/usage/domain).
- **C-3** The definition's override/relation data reaches the fight: a
  creature placement's `/stats/<k>` and `/faction` overrides and faction
  relations in the compiled definition are present in the `EncounterSpec`
  started by `DefinitionAdapter` (the old adapter read raw placements with
  `hostility: None`). Unchanged fixtures have no overrides/relations, so their
  worlds, state hashes and bytes are unchanged (Reading 10).
- **C-4** Every existing golden and `.replay` file is byte-identical, all
  `combat_replay`/`srd_replay`/`demo`/`play` success tests pass unchanged, and
  new adapter tests prove override and relation effects.
- **C-5** `play`'s documentation states it is a terminal sim demo over the
  compiled definition, not a host/save path; `AGENTS.md` invariants 8/9 name
  `DefinitionAdapter`/definition-backed `Show` input and the new dependencies.

### Tests
`crates/crpg-cli/src/combat_apply.rs` unit tests:
- Existing tests (`init_publishes_binding_and_first_attack_succeeds` through
  `srd_end_decodes_against_srd_content`, `:504–956`) keep their names and
  assertions; only the test loader changes to
  `compile(files, "0.1.0").unwrap().definition` (helper renamed
  `definition_combat_basic`/`definition_combat_srd`), and
  `CombatAdapter::new` becomes `DefinitionAdapter::new`. All message/precedence
  pins stay byte-equal (C-1).
- **C1 `definition_adapter_applies_stat_override`** (C-3): mutate the
  `combat_basic` file map in memory (placement `…0E` override
  `/stats/health` = `Integer(983040)`, i.e. 15), compile, start the encounter
  through `DefinitionAdapter`; the hero combatant has
  `health() == max_health() == 15` (the old adapter would give 10).
- **C2 `definition_adapter_uses_definition_hostility`** (C-3): mutate the
  file map to add factions R `u(103)`/S `u(104)`, give them factions and a
  relation causing `Relations::opposed`, compile, start via
  `DefinitionAdapter`; assert the started world's combatant sides reflect the
  effective factions and the definition's `relations().opposed` result (use
  only public `crpg-sim` reads; if the sim API cannot expose the predicate,
  assert the observable legal-action/side result T193 O3 proves).
- **C3 `definition_adapter_source_has_no_spec_copy`** (C-1): read
  `src/combat_apply.rs` and assert it contains none of `EncounterSpec {`,
  `PlacementAndArea`, `Document::Ability`, `Document::Creature`,
  `Document::OutcomeTable`, `hostility: None`, `CombatAdapter`.
- **C4 `combat_intents_steps_a_definition_built_encounter`** (C-2): build
  `ApplyInput` via `combat_intents(definition)` and apply the `init`, one
  `attack`, one `end` payload of `combat_basic`; results match the old adapter
  steps.
`crates/crpg-cli/tests/combat_replay.rs`:
- **C5 `generic_campaign_without_encounter_is_unknown_encounter`** input moves
  to `combat_basic` with replay init naming an absent encounter ULID
  `00000000000000000000000099`; expects exit 1 and `unknown encounter
  00000000000000000000000099` (C-1, C-2). A new sibling
  **C6 `incomplete_compiled_campaign_reports_compile_findings`** runs
  `combat_basic` replay on `one_area_one_creature` and expects exit 1 with
  the two one-area compile diagnostics instead of `unknown encounter`.
- **C7 `semantically_invalid_campaign_reports_compile_findings`** (C-2): the
  old `semantically_invalid_campaign_reports_findings_first` keeps exit 1,
  stdout empty, no `unknown encounter`/`replay file`, and additionally
  stderr equals the 21-line compile rendering of `broken_references`.
- Existing golden tests in `combat_replay.rs`, `srd_replay.rs`, `demo.rs`
  (including `native_combat_golden`) and `play.rs` remain byte-for-byte
  (C-4). Add **C8 `golden_and_replay_bytes_are_unchanged`**: assert the
  checked-in golden/replay file bytes equal their expected SHA-256 constants
  (or a `git diff --exit-code` gate in Definition of done) so a silent
  re-baseline cannot pass.
`crates/crpg-cli/tests/audit_gaps.rs`:
- **C9 `combat_semantic_findings_render_in_returned_order`** (C-2): the
  expected string becomes the old 14 lines followed by the 7 runnable lines
  from the pin table, in that order; still exact bytes, exit 1.
Docs (C-5): no automated test; reviewed against Reading 11.

### Owns
- crates/crpg-cli/src/combat_apply.rs
- crates/crpg-cli/src/main.rs
- crates/crpg-cli/src/demo.rs
- crates/crpg-cli/src/play.rs
- crates/crpg-cli/tests/combat_replay.rs
- crates/crpg-cli/tests/audit_gaps.rs
- crates/crpg-cli/AGENTS.md (invariants 8/9, play sim-demo statement)
- docs/architecture/crpg-cli.md (§Play, §Combat replay, adapter prose)

## Pins that must change (T199b/T199c), old → new

Snapshots live in `crates/crpg-data/tests/snapshots/` (same directory as the
existing data snapshot; gate 8 resolves paths from `data_dir()`,
`validate.rs:831`).

**New snapshot `one_area_one_creature.diagnostics.json`** (2 diagnostics, in
this order, canonical two-space JSON + LF):
1. `areas/start/triggers.json` `/graphs/0/entry/kind`, `error`
   `unsupported_trigger`, message `page 00000000000000000000000006 has a
   area_enter trigger; this engine runs only death and quest_state_change
   pages`, fix `set the trigger to death or quest_state_change, or remove the
   page`.
2. `campaign.json` `/players`, `error` `missing_seat_plan`, message `no
   players, and entry area 00000000000000000000000003 has no encounter to take
   the party from`, fix `set players: the slots and the creature placements
   each controls`.

**New snapshot `migration_v1.diagnostics.json`** (3 diagnostics): the same two
entries as above (same file/pointer/message/fix; trigger and entry area ids
are the same) followed by `quests/migrated.json` `/states/1/terminal`,
`warning` `not_executed`, message `no run time reads terminal; only validation
does; owner: T057`, fix `keep it for a later engine version, or remove it`.

**New snapshot `broken_references.compile.diagnostics.json`** (21
diagnostics): bytes equal the current 14-entry
`broken_references.diagnostics.json` entries in their exact order, followed by
these 7 entries in this order (`not_executed` message is
`<status>; owner: <owner>`, fix always `keep it for a later engine version, or
remove it`):
1. `areas/start/area.json` `/ambience`, `warning` `not_executed`, message `no
   client plays ambience; owner: none`.
2. `areas/start/area.json` `/neighbours`, `warning` `not_executed`, message
   `no run time travels to a neighbour; owner: F11`.
3. `areas/start/triggers.json` `/graphs/0/entry/kind`, `error`
   `unsupported_trigger`, message `page 00000000000000000000000006 has a
   area_enter trigger; this engine runs only death and quest_state_change
   pages`, fix `set the trigger to death or quest_state_change, or remove the
   page`.
4. `campaign.json` `/players`, `error` `missing_seat_plan`, message `no
   players, and entry area 000000000000000000000000W4 has no encounter to take
   the party from`, fix `set players: the slots and the creature placements
   each controls`.
5. `creatures/creature.json` `/inventory`, `warning` `not_executed`, message
   `no run time reads a creature's inventory; owner: F3`.
6. `dialogue/broken.json` `""` (empty pointer), `warning` `not_executed`,
   message `no engine plays dialogue; owner: F8`.
7. `variables/campaign_state.json` `/variables/0/scope`, `warning`
   `not_executed`, message `campaign variables are not read or written until
   var.set; owner: F4`.

Old `broken_references.diagnostics.json` stays unchanged (data `validate_files`
test `crates/crpg-data/tests/validation.rs:79–95,184–203`). The plain lines of
each snapshot are each diagnostic's `Display` plus `\n` (format
`{file or <campaign>}{pointer}: {severity}[{code}]: {message}` plus
`; suggested fix: {fix}` when present), as `validate.rs:256–260` already
builds; so `one_area` plain stderr is those 2 lines, `broken` plain stderr is
21 lines.

| File / pin | Old expected | New expected | Why not a weakening |
|---|---|---|---|
| `crates/crpg-data/tests/fixtures/expected.json` | `broken_references` snapshot `tests/snapshots/broken_references.diagnostics.json`; `migration_v1/campaign` `clean`/null; `one_area_one_creature` `clean`/null | `broken_references` snapshot `tests/snapshots/broken_references.compile.diagnostics.json`; `migration_v1/campaign` `diagnostics` + `tests/snapshots/migration_v1.diagnostics.json`; `one_area_one_creature` `diagnostics` + `tests/snapshots/one_area_one_creature.diagnostics.json` | Manifest still enumerates every discovered root exactly; each formerly-clean root now pins exact compile bytes instead of vacuous `[]`; the old data snapshot remains pinned by `crpg-data` |
| `crates/crpg-data/tests/validation.rs` manifest literal (`:190–203`) | old 3-object JSON literal above | same 3 objects with the new `expect`/`snapshot` strings | Same exact-equality assertion, updated to the new manifest |
| `validate.rs` `validate_valid_plain_is_silent_exit_0` (`:197`) | exit 0, stdout `b""`, stderr `b""` | exit 1, stdout `b""`, stderr = 2 one_area `Display` lines + `\n` each | Replaced by an exact refusal pin (V1); a new temp campaign with `players` and no unsupported trigger supplies the silent-clean test (V5/warnings; add a zero-finding temp case) |
| `validate.rs` `validate_valid_json_flag_after_root_is_empty_array` (`:209`) and `..._before_...` (`:226`) | exit 0, stdout `b"[]\n"`, stderr empty | exit 1, stdout = `one_area_one_creature.diagnostics.json` bytes, stderr empty | Exact compile bytes replace a stale empty-array expectation |
| `validate.rs` `broken_plain_prints_fourteen_data_owned_display_lines` (`:243`) | exit 1, 14 `Display` lines from old data snapshot | exit 1, 21 `Display` lines from `broken_references.compile.diagnostics.json` | Exact 21-line pin; old 14 are a prefix |
| `validate.rs` `broken_json_byte_equals_checked_in_snapshot` (`:269`) | exit 1, stdout = old 14-entry snapshot bytes | exit 1, stdout = new 21-entry compile snapshot bytes | Exact byte pin, no field/predicate relaxed |
| `validate.rs` `ignored_files_are_never_read` (`:520`) | exit 0, stdout `b""`/`b"[]\n"`, stderr empty | exit 1, plain stderr = the 2 one_area lines, stdout empty; JSON stdout = one_area snapshot | Still proves junk adds no finding: output equals the base fixture's exact two errors |
| `validate.rs` `gate_8_manifest_drives_every_fixture_campaign` (`:732`) | expects `clean` exit 0 + `b"[]\n"` for 2 roots; broken snapshot path is old data snapshot | no code change; all 3 roots are `diagnostics` and read the 3 new snapshots | Handle still derives only from manifest and exact bytes; no skip/empty branch added |
| `fmt.rs` `broken_snapshot_path()` + `fmt_broken_fixture_saves_structurally_and_keeps_its_snapshot` (`:420`) + `fmt_validate_before_save_is_read_only` (`:445`) | broken validate byte-equals 14-entry snapshot; one_area copy validate exit 0 | broken byte-equals 21-entry compile snapshot; one_area copy validate exit 1 (stdout one_area snapshot, read-only still asserted) | Exact new bytes and the same no-write assertion |
| `migrate.rs` `broken_snapshot_path()`, `broken_fixture_migrates_structurally_and_keeps_validate_snapshot` (`:691`), `noncanonical_current_canonicalizes_only_on_explicit_migrate` (`:437`), `replay_and_validate_contracts_are_preserved` (`:907`) | broken = 14-entry snapshot; one_area copy validate exit 0 silent / `[]\n` | broken = 21-entry compile snapshot; one_area copy validate exit 1 with the exact 2 one_area lines / one_area snapshot; noncanonical read-only check keeps status assertion at 1 | Still byte-exact; migrate itself is still not blocked by semantic findings |
| `scaffolding.rs` `validate_scaffold` (`:290`, `:318–322`) four tests | exit 0, stdout `b"[]\n"`, stderr empty | exit 1, stdout canonical arrays: creature/item = one_area 2 entries; dialogue = one_area 2 + `dialogue/scaffold-parley.json` `""` `not_executed` (`no engine plays dialogue; owner: F8`); quest = one_area 2 + `quests/scaffold-courier.json` `/states/0/terminal` `not_executed` (`no run time reads terminal; only validation does; owner: T057`) | Exact arrays prove installed document classified and its warnings surfaced; base errors stay exact |
| `scaffolding.rs` `llm_trial_responses_validate_in_private_campaigns` (`:612`, `:662–666`) | exit 0, stdout `b"[]\n"`, stderr empty | exit 1, stdout canonical array = one_area 2 entries + 1 `not_executed` warning for dialogue trials (`dialogue/llm-trial-dialogue.json` `""`, and r2 `dialogue/llm-trial-r2-dialogue.json` `""`) or quest trials (`quests/llm-trial-quest.json` `/states/0/terminal`, and r2 `quests/llm-trial-r2-quest.json` `/states/0/terminal`), none for creature/item trials | Exact per-document arrays; trial bytes still asserted unchanged |
| `stems_and_props.rs` `new_prop` (`:564–571`) | exit 0, stdout `b"[]\n"`, stderr empty | exit 1, stdout = one_area snapshot bytes (prop adds no warning) | Exact base bytes; prop still classified and accepted by the loader/validator (no prop finding) |
| `combat_replay.rs` `generic_campaign_without_encounter_is_unknown_encounter` (`:725`) | one_area replay: exit 1, stderr contains `unknown encounter 000…N` | moved to `combat_basic` with replay init of absent `00000000000000000000000099`, exit 1 stderr contains `unknown encounter 00000000000000000000000099`; new sibling pins one_area compile findings | Still proves unknown encounter beats replay work, now from a compiled definition; plus new exact compile pin |
| `combat_replay.rs` `semantically_invalid_campaign_reports_findings_first` (`:755`) | exit 1, stderr non-empty no unknown/replay (labels only) | renamed `..._reports_compile_findings`, exit 1, stderr byte-equals the 21-line compile rendering | Strengthened from substring to exact bytes |
| `audit_gaps.rs` `broken_references_findings()` + `combat_semantic_findings_render_in_returned_order` (`:152–212`) | 14 exact lines | same 14 lines followed by the 7 runnable lines from the broken snapshot, in order | Exact bytes, strictly more findings; no line dropped/reordered |

`crates/crpg-cli/src/combat_apply.rs` unit-test loader change (not a byte pin)
is listed in T199c. Existing `demo`/`play`/golden/srd tests need no byte
change (C-4).

## Errors

| Producer | Value | Output | Text |
|---|---|---|---|
| CLI walker wrapper | `WalkError::Io { op, logical, kind }` | one `Diagnostic` `Io`, `Error`, file `Some(logical)` for `Classify`/`Read` when it parses as `SourcePath`, else `None` | `cannot {op} {logical}: {kind}` (unchanged spellings; `NotAFile`/`Other` → `io_error`) |
| CLI walker wrapper | `WalkError::Classify { logical, error }` | `crpg_data::diagnostic_for_data_error(&error)` | data-owned `invalid_path` text, `file: None` |
| CLI walker wrapper | `WalkError::Limit { limit, logical }` | one `Diagnostic` `ContentLimit`, `Error`, file `Some(logical)` for `FileBytes`/`TotalBytes` else `None` | `{limit} limit exceeded at {logical}` |
| `validate` | `CompileError::EngineVersion { .. }` | stderr `crpgc validate: internal engine version failure\n`, stdout empty, exit 1 | fixed |
| `validate` | `CompileError::Load(e)` | one `diagnostic_for_data_error(&e)` | data-owned |
| `validate` | `CompileError::Invalid(d)` | each `Diagnostic` in `d`, order preserved | each data/compile-owned `Display` |
| `validate` | `CompileError::Pages(e)` | one `Diagnostic` `UnknownAction`, file `None`, pointer `""`, severity `Error` | `e.to_string()` (e.g. `event pages refused: …`) |
| `validate` `--json` serialization | fallback | stderr `crpgc validate: internal serialization failure\n`, stdout empty, exit 1 | existing `SERIALIZATION_FAILURE` |
| combat commands (`replay --campaign`, `demo`, `play`) | `CompileError::EngineVersion` | caller's fixed line: `crpgc replay: internal engine version failure\n` / `crpgc demo: …` / `crpgc play: …`, exit 1 | existing constants |
| combat commands | `CompileError::Load(e)` | `data_outcome` single line stderr | existing |
| combat commands | `CompileError::Invalid(d)` | `combat_findings_outcome(&d)`: every finding's `Display` + `\n`, stderr, exit 1 | existing renderer, now including runnable/compile findings |
| combat commands | `CompileError::Pages(e)` | `io_outcome(&page_error_diagnostic(&e))` | same synthetic diagnostic as `validate` |
| `DefinitionAdapter` | spec missing | `String`, `play` prints `crpgc play: {message}\n`, replay payload error | `unknown encounter {id}`; all other decode/bind/sim strings unchanged |

## What must not change

- `crpg-game`, `crpg-persist`, `crpg-script`, `crpg-sim`, `crpg-godot`,
  `crpg-server`, `crpg-edit` production code; `tools/lint`; root `Cargo.toml`;
  `rust-toolchain.toml`; every schema, campaign fixture and replay fixture on
  disk; the old data snapshot `broken_references.diagnostics.json` and the
  `crpg-data` `validate`/`validate_files` tests other than the manifest
  literal line.
- Every golden byte under `crates/crpg-testkit/goldens/`, every `.replay`
  under `crates/crpg-testkit/fixtures/`, and every checked-in campaign file.
  No re-baseline is proposed.
- Exit-code buckets (0 success/clean/warnings, 1 domain/findings/io, 2 usage),
  the `--json` six-field diagnostic shape and `canonical_json` bytes, the
  `Diagnostic::Display` format, and every existing message text not listed in
  the pin table (Reading 4).
- Parse grammars, usage lines, `play` option ordering/computer
  rule/`Quit.`/prompt lines, `demo` printed blocks, and `replay` payload
  semantics/precedence.
- Any edit to `tasks/` or ADRs (the contract's manager-edit list is for the
  architect/manager, not this task). No `crpg-cli -> crpg-godot` edge;
  `crpg-cli` stays out of `IO_FREE_CRATES` (no I/O-free rule is added).
- Existing tests are not deleted; only the pins in the table change, each to
  an exact stronger expectation. Any other test failure after a part is a
  stop-and-report.

## Definition of done

Per part, from `crates/crpg-cli`'s rules (`crates/crpg-cli/AGENTS.md:95–105`):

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

T199a additionally runs `cargo build -p crpg-cli` once to write the two
`Cargo.lock` edge names, and `git diff --exit-code <base> -- crpg-testkit/goldens
crates/crpg-testkit/fixtures` (base = `78f7d214`). T199b additionally runs
`cargo test -p crpg-data` (its manifest literal and unchanged validation tests)
and checks the three new snapshots byte-equal the binary's `validate --json`
output. T199c additionally runs the golden/replay file diff check (C8). After
each part, `git diff --name-only <base>` lists only the part's Owns (plus
earlier parts'); every `.md` edit is signed per root `AGENTS.md` (append an
entry to the file's Agent log; never rewrite an earlier entry). All gates
must stay green after each part, on both Windows/MSVC and Linux/GNU for the
cfg-gated tests.

## Out of scope

- Changing `crpg-game::compile`, `CompileError`, `Compiled`, `GameDefinition`
  or adding a loaded-campaign compile entry point (no "loading once" API
  change; Reading 5).
- Changing `crpg-data` validation rules, `validate_runnable`, `NOT_EXECUTED`,
  diagnostic codes or `crpg-persist`'s walker/public surface (T192/F0k own
  them); adding a new `DiagnosticCode` for limits/pages.
- Deleting the `crpg-godot` private walker (F0m-1) or moving testkit's
  classifier refusal tests (AT22 testkit half, not in this row's CLI scope).
- `/inventory`, `/model`, item/prop overrides, faction relation run-time use
  in the sim/AI (F0r), `var.set`/F4, any handler binding or host, save digest
  (F0l), or changing `play` into a host.
- Re-baselining any golden or `.replay`; any `tasks/` or ADR edit.
- Refactoring `demo`'s `Show` names/sides onto `GameDefinition::presentation`
  (open question 6).

## Open questions for the architect

1. **`CompileError::Pages` output shape.** Without a `crpg-script` edge the CLI
   cannot read `PageProblem`s or map an object ULID to a file. Pick: (A, my
   pick) one synthetic diagnostic, code `UnknownAction`, file null, pointer
   `""`, message `error.to_string()`, preserving `--json` shape; (B) a fixed
   stderr line `crpgc validate: {e}\n` even in `--json` (matches engine-version
   failure, but makes a user-content error not a diagnostic and JSON mode
   non-JSON); (C) a new `crpg-data` code and `crpg-game` re-export of
   `PageProblem` (violates the one-crate/edge constraints). Option A's code is
   only exact for the common stage-5 fault (`Call(UnknownAction)`) and is a
   misnomer for duplicate placement/node/port faults; is B preferable or a
   dedicated error type F0k/F0n follow-up?
2. **Where the new compile snapshots live and touching `crpg-data` test pins.**
   My pick puts all three under `crpg-data/tests/snapshots/` (gate 8's existing
   `data_dir().join(snapshot)` resolution) and edits `expected.json` plus its
   literal assertion in `crpg-data/tests/validation.rs`, because gate 8's
   manifest cannot keep saying `clean` for roots compile now refuses.
   Alternative: keep snapshots under `crpg-cli/tests/snapshots/` and make gate
   8 resolve CLI-owned paths (still requires changing the `expected.json`
   literal pin in `crpg-data`). Is editing the `crpg-data` test manifest inside
   an `crpg-cli` contract acceptable, or should the manager split a small
   `crpg-data` pin task?
3. **`ContentLimit` for walker limits.** I pick `DiagnosticCode::ContentLimit`
   (existing, "document set crossed a content limit before parsing") with
   `file: Some(path)` for file/total limits and `None` for entries/depth, and
   the shared `WalkError` display text. Alternative: `Io` code, or `file: None`
   for all limits, or a new code (out of scope). Should the `file` field be
   `Some` for `FileBytes`/`TotalBytes`?
4. **Do `migrate`, `explain`, `fmt` now reject over-limit trees?** Reading 3
   and the row's "shared walker replaces the CLI's" say yes for all callers.
   This changes their behaviour on cap-exceeding trees from unbounded read to
   exit-1 `content_limit`. Confirm that no caller should keep an unbounded or
   higher-limit walk; the ADR gives no unbounded form (A3.3 `:1081–1084`).
5. **Warnings in combat commands on compile success.** I ignore
   `Compiled.findings` warnings in `replay --campaign`, `demo` and `play` so
   shipped campaigns keep empty stderr and identical stdout/goldens; only
   `validate` prints warnings. The old play/demo/replay refused any
   `crpg_data::validate` finding (warnings included), but that pass never
   produced the runnable warnings (`implicit_seat_plan`, `not_executed`) and
   `crpg_data::validate` on shipped campaigns is empty. Should combat commands
   print warnings to stderr, fail on them, or stay silent as picked?
6. **`Show` presentation source.** I keep `Show::from_loaded(definition.campaign(), …)`
   (fewest byte changes; fixtures unchanged) even though the definition carries
   `Presentation` and overrides could change display names/sides. Should F0n
   switch `Show` to `definition.presentation()` now (then `demo`/`play` name
   and side text for an overridden faction would match the effective faction,
   with no fixture change), or leave that to F0l/host work?
7. **Adapter name and old strings.** I rename `CombatAdapter` to
   `DefinitionAdapter` and drop the unreachable `"init failed: missing ruleset …"`
   / `"init failed: missing ability …"` strings with the spec copy (no test
   pins them). Alternative: keep the `CombatAdapter` name with a `GameDefinition`
   field. Is the rename wanted, and is deleting unreachable error arms fine?
8. **Pin strategy for copy-based fixture suites.** I chose to keep the
   `one_area_one_creature` copies and update their expected bytes to the exact
   compile refusal plus per-document warnings (every listed test now pins more
   findings), rather than silently patching the private test copies to add
   `players`/remove the trigger. The latter would keep `exit 0`/`[]` assertions
   and require fewer bytes changed but alters test inputs; which does the
   architect prefer?
9. **`validate_with_engine_version` returning `Err(())` for `Pages` vs
   `EngineVersion`.** I kept the unit seam's `Result<Vec<Diagnostic>, ()>`,
   mapping only `EngineVersion` to `Err(())` and `Pages` to one diagnostic, so
   `engine_version_seam_rejects_bogus_and_accepts_package` is unchanged. If
   option B in Q1 is chosen, `Pages` needs its own return shape/Outcome and
   that test's seam signature changes.
10. **Addition of a zero-finding clean validate test.** Because
    `one_area_one_creature` is no longer clean and `combat_basic` warns
    (`implicit_seat_plan`), the old silent/`[]\n` invariant needs a temp
    campaign with `players` and no unsupported trigger (or a new checked-in
    `crpg-cli` fixture). I propose a temp copy of `one_area_one_creature` with
    `campaign.json` gaining `"players":[{"slot":"player","controls":[
    "00000000000000000000000005"]}]` and `areas/start/triggers.json` removed,
    asserting plain silent exit 0 and JSON `[]\n`, replacing the old fixture
    pin in meaning. Is deleting `triggers.json` from a temp copy acceptable, or
    should `campaigns/fixtures/combat_basic` plus a `players` patch be used?

## Agent log
- 2026-12-25 (UTC) · opencode-go/deepseek-v4.1-flash + T199-draft-a · Wrote the blind F0n contract draft at base `78f7d214`: the shared-walker and dependency part, validate-on-compile and fixture pin plan, the definition-backed adapter with unchanged goldens, exact signatures/texts/pins, and ten open questions.
