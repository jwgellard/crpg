# T199-draft-b — F0n `crpgc validate` and `play` on the definition: blind contract draft b

Status: **blind draft** (T199-draft-b, base `78f7d214`), written for the Claude
architect's two-draft comparison. Not a contract until adjudicated. Written
from the fact pack `docs/reviews/F0n-cli-definition-facts.md` (its base
`19d65704` has a `crates/` and `tools/` tree byte-identical to `78f7d214`
(`git diff --stat 19d65704 78f7d214 -- crates/ tools/` is empty), and every
line below was re-checked at `78f7d214`). Row F0n
(`docs/adr/0039-crpg-range-and-scope.md:1814`); AT12b (`:1951`), AT22 (`:1962`);
A3.8 (`:1231–1285`), A2.2 (`:801–823`), A3.3 (`:1059–1100`); the dependency ask
(`:1656–1658`); `play` stays a sim demo (`:1225`); specs carry overrides and
relations (`:949–957`). No cargo was run (doc slot); every "would be refused"
verdict below is a reading of the cited rules, not an execution.

Notation. "Plain line" is `Diagnostic`'s `Display`
(`crates/crpg-data/src/validation.rs:262–283`): `{file or <campaign>}{pointer}:
{severity}[{code}]: {message}` with `; suggested fix: {fix}` when set;
severity words are `error`/`warning` (`validation.rs:245–251`). "Canonical
array" is `crpg_data::canonical_json` of the diagnostics vector
(`crates/crpg-data/src/canonical.rs:80`): `[` + two-space-indented objects with
alphabetically-keyed fields `code, file, message, pointer, severity,
suggested_fix`, one LF at the end, exactly as the checked-in
`crates/crpg-data/tests/snapshots/broken_references.diagnostics.json` shows.

## Task

All in `crpg-cli`, with one companion test-pin part in `crpg-data` (T199c):

1. `crpgc validate` also runs `crpg_game::compile`
   (`crates/crpg-game/src/compile.rs:85–188`): the same compile the host runs
   (A3.8), including `validate_runnable` and compile's own stage-4 checks,
   with `crpg_script::PAGES_CALL_OPERATIONS` as the gate
   (`crates/crpg-game/src/compile.rs:114`; the constant is `false` at
   `crates/crpg-script/src/pages.rs:32`).
2. The shared walker of `crpg-persist` (`crates/crpg-persist/src/walk.rs:396–426`)
   with `CAMPAIGN_LIMITS` (`crates/crpg-data/src/loader.rs:22–27`) replaces the
   CLI's private collector; the private walker (`crates/crpg-cli/src/main.rs:
   965–1311`) is deleted (AT22).
3. The `CombatAdapter` spec copy (`crates/crpg-cli/src/combat_apply.rs:211–324`,
   the `EncounterSpec` assembly at `:233–285`) is deleted; `demo`, `play` and
   `replay --campaign` build their specs from the compiled `GameDefinition`
   (`crates/crpg-game/src/definition.rs:194–196`, `:187–200` in
   `crates/crpg-game/src/placed.rs`). No golden and no `.replay` byte changes.
4. `play` is documented as a sim demo (`docs/adr/0039-crpg-range-and-scope.md:1225`).

## Parts

| Part | Crate | Scope | Proves | Two keys |
|---|---|---|---|---|
| T199a | `crpg-cli` | manifest edges `crpg-cli`→`crpg-persist`; `walk_error_to_diagnostic`; `walk_limits`; the seven walk-using commands switch; the CLI walker and its `FakeFs` seam deleted and their pins rehomed; the two test-only collectors switch | AT22 (CLI half: no walker remains); A3.3 limits in every command | no: its rehomed pins are its key |
| T199b | `crpg-cli` | `run_validate` calls `crpg_game::compile` (edge `crpg-cli`→`crpg-game`); `compile_diagnostics` mapping; load-once; `validate.rs` pin moves; new AT12b tests | AT12b; A3.8; A2.2 use-refusal at `crpgc validate` | yes: `tests/validate_compile.rs` |
| T199c | `crpg-data` | test fixtures only: `tests/fixtures/expected.json` two rows, the `validation.rs:197–205` literal, two new snapshot files | the gate-8 manifest keeps meaning "what the binary prints" | no |
| T199d | `crpg-cli` | `combat_apply.rs` loses `apply_init`'s spec assembly; `demo`/`play`/`replay --campaign` compile once and take specs from the definition; `audit_gaps.rs` and `migrate.rs` replay pins move 14→21 | the goldens stay byte-identical (D-8) | yes: `tests/spec_source_contract.rs` |
| T199e | `crpg-cli` (+ prose) | `play` documented as a sim demo; `docs/architecture/crpg-cli.md` and `crates/crpg-cli/AGENTS.md` amended for the walker/validate/adapter changes | ADR `:1225` | no |

Order: T199a, T199b, T199c, T199d, T199e, one commit each, one batch. T199b
and T199c are a companion pair: after T199b alone gate 8 fails on the stale
manifest, after T199c alone the data literal fails; land them back to back and
run the gates once after T199c. No part breaks another crate's build: T199b's
new edges are workspace crates (`tools/lint/deps.py:73` grants `crpg-cli`
everything but `crpg-godot`, and ADR `:1656–1658` records exactly these two
edges). `Cargo.lock` **does** change: adding two workspace path dependencies
to `crates/crpg-cli/Cargo.toml` rewrites that package's dep list in the lock
(no third-party crate is added, no version moves). CI runs `--locked`, so the
lock change ships in T199a's commit (`crpg-persist`) and T199b's (`crpg-game`).

## Readings

Decisions this draft makes; each is open to the architect's reversal at the
place named.

1. **What F0n owns.** Row F0n (`:1814`): `validate` also runs `compile`; the
   shared walker with A3.1's limits replaces the CLI's; the CLI's walker and
   the `CombatAdapter` spec copy are deleted; `play` documented as a sim demo.
   Not owned: the walker's public items (F0k approves them; this contract only
   *consumes* `crpg-persist`'s surface as found at `walk.rs:16–426`), the
   Godot walker (`crates/crpg-godot/src/core/authority.rs:191–211`, F0m-1),
   the operation table and `page_findings` (F0j-2, already landed:
   `crates/crpg-game/src/operations.rs:116–221`), host `attach` behaviour
   (F0l), and `PAGES_CALL_OPERATIONS`'s flip (F0i). This draft edits no
   `tasks/`, no ADR, no `crpg-contracts`, no `rust-toolchain.toml`.
2. **`validate` becomes exactly one layer: `compile`.** `run_validate`
   (`crates/crpg-cli/src/main.rs:1639–1659`) currently calls
   `validate_with_engine_version` → `crpg_data::validate_files`
   (`main.rs:1558–1564`; `crates/crpg-data/src/validation.rs:326–334`), which
   loads once (`loader.rs:363–369`) and returns `validate`'s findings. After
   this contract `run_validate` calls `crpg_game::compile(&files, engine_text)`
   and prints **its** findings. `compile` already runs `validate` then
   `validate_runnable` as stage 3 (`compile.rs:100–101`) and appends stage 4's
   checks in stage order (`compile.rs:112–117`); nothing is sorted or dropped
   (`crates/crpg-game/AGENTS.md`, "Compile reports all findings in stage
   order"). The CLI must therefore *not* also call `validate_files`: that
   would duplicate every `validate` finding. There is one load (compile's
   stage 2, `compile.rs:97`) and one report. Finding order is compile's
   contract: `validate`'s sorted findings, then `validate_runnable`'s sorted
   findings (`crates/crpg-data/src/runnable.rs:657`), then, only when stage 3
   has no `Severity::Error` (`compile.rs:102–107`), stage 4's `entry_findings`,
   `override_findings`, `page_findings` (`compile.rs:112–117`). Duplicates
   cannot occur (single source), so no de-duplication rule is added.
3. **`CompileError` becomes output (see the Errors table).** `EngineVersion`
   keeps today's fixed bytes `crpgc validate: internal engine version failure\n`
   (`main.rs:102`, `:1643–1649`) — `compile`'s `EngineVersion { text }`
   (`compile.rs:36–39`) is the same seam. `Load(DataError)` becomes exactly
   today's load-error output: `vec![crpg_data::diagnostic_for_data_error(&e)]`
   (`crates/crpg-data/src/validation.rs:290–319`, `:331–333`) through the same
   plain/`--json` renderers, so the six structural black-box pins
   (`crates/crpg-cli/tests/validate.rs:287–437`) are byte-identical. `Invalid(v)`
   is rendered as the diagnostics vector `v`. `Pages(CampaignPagesError)`
   becomes **one** `Diagnostic` (`file: None`, `pointer: ""`, `severity: Error`,
   `code: DiagnosticCode::Malformed`, `message: error.to_string()`,
   `suggested_fix: None`) — the `Display` is
   `event pages refused: <object> <problem>; …` (`crates/crpg-script/src/campaign.rs:114–131`)
   and `PageProblem` carries an object id and pointer but no file
   (`crates/crpg-script/src/interpreter.rs:307–313`). Alternatives in Q1. The
   `--json` shape is unchanged in every branch: it is always the canonical
   array of `crpg_data::Diagnostic` (`main.rs:1619–1632`).
4. **Warnings and exit codes are policy-unchanged, output-widened.** `exit_for`
   stays "1 iff any `Severity::Error`, else 0" (`main.rs:1589–1598`); warnings
   print and exit 0; usage stays 2 (`main.rs:203–209`). What changes is which
   findings exist: `validate_runnable`'s warnings now appear. `implicit_seat_plan`
   "fires on every shipped campaign" (`crates/crpg-data/AGENTS.md`, T186 trap),
   so **no checked-in campaign prints `[]\n` any more**; a warning-only run is
   exit 0 with a non-empty canonical array. This is the mandated consequence
   of "validate also runs compile", not a choice; the pins move (below).
5. **The two `clean` fixtures are refused; the expectations move, the fixture
   bytes never move.** Reading `crates/crpg-data/src/runnable.rs:381–397`,
   `:450–658` and `:74–310` against the fixture bytes at `78f7d214`:
   - `one_area_one_creature` (and every unmutated copy of it) reports exactly
     two errors and nothing else — `variables: []` (`variables/campaign_state.json`),
     `ambience: null`, `neighbours: []` (`areas/start/area.json`), default
     transform and `overrides: {}` (`areas/start/placements.json`), empty
     inventory, one locale, no ruleset/quest/dialogue/encounter documents, so
     no `not_executed` row matches. Both errors are `validate_runnable`'s:
     `unsupported_trigger` (its `area_enter` trigger,
     `areas/start/triggers.json:7`) and `missing_seat_plan` (no `players`, no
     encounter).
   - `migration_v1/campaign` reports the same two errors **plus** one warning:
     `quests/migrated.json` state `…1P` has `terminal: true`, matching
     `NOT_EXECUTED`'s `/states/*/terminal` row (`runnable.rs:285–291`).
     (`rulesets/migrated.json` has no `preview` key — `Ruleset.preview` is
     `skip_serializing_if` (`crates/crpg-data/src/combat.rs:418–419`) — and
     only `int` stats and an `on_turn_start` pool, so its three rows do not
     match.)
   - `broken_references` reports its 14 `validate` errors unchanged, then
     `validate_runnable` appends 7 findings (2 errors, 5 warnings). Exact
     bytes in "What must not change".
   Every derivation is cited there; the routes compared are in Q3.
6. **Walker parity, with two real changes.** The shared walker's walk is the
   CLI's: same sorted depth-first pre-order, same first-failure-wins, same
   `cannot {op} {logical}: {kind}` spellings, same `<campaign-root>` and
   `non_unicode_component` handling (fact-pack table §6.3, re-checked at
   `walk.rs:179–213`, `:241–314`, `:334–392` vs `main.rs:1022–1031`,
   `:1070–1298`). So the black-box walker pins
   (`crates/crpg-cli/tests/validate.rs:472–692`) stay **byte-identical**. The
   two real changes: (a) four limits now apply to every walk-using command
   (`validate`, `migrate`, `explain`, `fmt`, `replay --campaign`, `demo`,
   `play` — `main.rs:1640`, `:1684`, `:1936`, `:1986`, `:2626`,
   `crates/crpg-cli/src/demo.rs:50`, `crates/crpg-cli/src/play.rs:54`), where
   today `RealFs::read_file` reads unbounded (`main.rs:1128–1130`); (b) the
   walker's `WalkError` has no `file` field (`walk.rs:179–203`), so the CLI's
   mapping restores the `file`-setting rule of `io_diagnostic`
   (`main.rs:1015–1031`: `Some` only when the logical path truthfully
   identifies a file entry). The mapping in "Shared interface" reproduces
   today's `Diagnostic` byte for byte in every case the tests pin.
7. **Limits map to `content_limit`, I/O to `io`, classifier errors keep
   `invalid_path`.** `DataError::Limit` already maps to `content_limit`
   (`crates/crpg-data/src/validation.rs:309`) naming "the limit, its max and
   the crossing path"; a `WalkError::Limit` is the same refusal class, so it
   becomes one `Error` `Diagnostic` with `code: ContentLimit` and the walker's
   own message `{limit} limit exceeded at {logical}` (`walk.rs:210`), e.g.
   `campaign.json: error[content_limit]: file_bytes limit exceeded at campaign.json`.
   `file` is `Some(logical)` for `FileBytes`/`TotalBytes` (the offending entry
   is a classified read target) and `None` for `Entries`/`Depth` (the logical
   path is a directory) — the existing shape rule. `WalkError::Io` maps through
   `io_diagnostic` with the kind spellings of `WalkIoKind` (`walk.rs:140–151`),
   which equal `IoKind`'s (`main.rs:986–1002`): `Read` → `Some(logical)`;
   `Classify` with `SymlinkAtDocumentPath`/`NotAFile` → `Some(logical)` (only
   classified paths reach those arms, `walk.rs:334–363`); `Classify` with any
   other kind (a metadata fault before classification) and `OpenRoot`/`List`
   → `None`. `WalkError::Classify` maps back through
   `crpg_data::diagnostic_for_data_error`, preserving the data-owned
   `invalid_path` diagnostic exactly (`main.rs:1272–1274` today).
8. **What replaces the `CombatAdapter` spec copy.** The decode/bind/perform
   glue stays (payload grammar is caller-owned, `crpg-cli/AGENTS.md`
   invariant 4; `Applied` is `demo`'s observation, `combat_apply.rs:42–63`);
   the **spec assembly** (`apply_init`'s document scans,
   `combat_apply.rs:233–285`) is deleted and replaced by
   `definition.spec_tables().encounter(id)` (`crates/crpg-game/src/placed.rs:187–200`),
   which applies placement overrides and carries `Relations::hostility()`.
   `GameDefinition` owns the `LoadedCampaign` (`definition.rs:79–92`,
   accessor `:134–136`), so the adapter owns a `GameDefinition` instead of a
   `LoadedCampaign`, and `Show::from_loaded(definition.campaign(), …)`
   (`crates/crpg-cli/src/demo.rs:251`) is unchanged.
9. **Every checked-in golden stays byte-identical.** The five golden families
   and why:
   - `crates/crpg-testkit/goldens/combat_basic_rust-1.98.0_*_test-default.golden`
     and `srd_lite_rust-1.98.0_*_test-default.golden` (two targets each; run
     through `replay --campaign` via `crates/crpg-cli/tests/combat_replay.rs`
     and `srd_replay.rs`, and through testkit): their campaigns
     (`campaigns/fixtures/combat_basic`, `combat_srd`) have `overrides: {}` on
     every placement (`…/areas/start/placements.json:7`, `:31`) and
     `"faction": null` on every creature (`…/creatures/hero.json:2`,
     `goblin.json:2`), no faction documents and no `players`. So the
     definition's effective creatures equal the raw prefabs, its placement
     copies differ only in the `prefab` field (`PlacedCreature::keyed`,
     `crates/crpg-game/src/placed.rs:40`), and that field is only a lookup key
     (`crates/crpg-sim/src/combat/start.rs:244`) — no hashed state records it
     (the combatant key is the placement id, `combat/definition.rs:1044`).
     `Relations::hostility()` is an empty table, and `start_encounter` does
     `spec.hostility.cloned().unwrap_or_default()` (`start.rs:741`), so
     `hostility: None` (today, `combat_apply.rs:284`) and
     `Some(&empty)` are indistinguishable downstream — including the
     serialization guard `hostility.is_empty()` (`combat/definition.rs:660`,
     `:790–791`). Identical spec inputs → identical worlds → identical hashes.
   - `replay_basic_rust-*.golden` and `crates/crpg-testkit/fixtures/replay_basic.replay`:
     the no-campaign reference apply (`apply::reference_intents()`,
     `main.rs:2674–2681`); untouched by every part.
   - `crates/crpg-cli/tests/demo.rs`'s pinned outputs (`:419–789`) and its
     native golden helper (`:852–872`): `Show` and the sim calls are unchanged,
     and its spec source change is inert per the two points above.
   - `crates/crpg-cli/tests/play.rs` outputs (`:456–782`): same reasoning;
     the direct-sim oracle (`:220–260`, `:333–344`) keeps building a raw
     `hostility: None` spec, so `summary_health_matches_the_direct_sim_run`
     (`:750`) also proves D-8 on every run.
   - `crates/crpg-cli/tests/combat_replay.rs`/`srd_replay.rs` `.replay`
     fixtures: never written by the CLI (verify-only, `crpg-cli/AGENTS.md`
     invariant 2).
   For a campaign that *does* carry overrides or faction relations the
   definition's spec differs from the old raw copy (that is F0n's point,
   ADR `:949–957`); no golden or test in the tree exercises one through
   `demo`/`play`/`replay --campaign`, so nothing moves (Q5).
10. **`demo`, `play` and `replay --campaign` compile once and keep the strict
    `validate` gate.** New flow: collect (shared walker) →
    `crpg_game::compile(&files, engine_text)` → on `Err`, render exactly as
    `validate` does except `EngineVersion` uses each command's own fixed bytes
    (`play.rs:29`, `demo.rs:35`, `REPLAY_ENGINE_FAILURE` `main.rs`), and
    `Invalid`/`Pages` render through `combat_findings_outcome`
    (`main.rs:2600–2610`, one `Display` line per finding, exit 1) — for
    `broken_references` that is now 21 lines, not 14; on `Ok(compiled)`, run
    `crpg_data::validate(compiled.definition.campaign())` and refuse on any
    finding as today (warnings included). This preserves the `crpg-data` trap
    verbatim ("the Godot bridge, `crpgc play`, `demo` and `combat replay` …
    refuse on any `validate` finding, warnings included", `crates/crpg-data/AGENTS.md`
    T186) while tolerating `validate_runnable`'s warnings (needed: every
    shipped campaign has `implicit_seat_plan`), and it loads exactly once
    (compile's stage 2). `play`'s other texts are unchanged
    (`play.rs:285–292`, `:69`, `:75`, `:85–98`, `:107–126`).
11. **`play` is documented as a sim demo.** ADR `:1225` ("`crpgc play` stays a
    sim demo, and its docs say so (R1 F9)"): T199e amends
    `crates/crpg-cli/AGENTS.md` invariants 8–9 wording and
    `docs/architecture/crpg-cli.md:438–472` to say `play` is a demo of the sim
    over authored content — no rules path, no host authority — and to drop
    "private `combat_apply` adapter" where the spec copy is gone.

## Shared interface

No public item outside `crpg-cli` is added, removed or re-typed. The crate
gains two manifest edges (both workspace crates, both recorded as F0n's H-dep
ask at `docs/adr/0039-crpg-range-and-scope.md:1656–1658`):

```toml
# crates/crpg-cli/Cargo.toml [dependencies]  (T199a adds crpg-persist; T199b adds crpg-game)
crpg-persist = { path = "../crpg-persist" }
crpg-game = { path = "../crpg-game" }
```

```rust
// crates/crpg-cli/src/main.rs  (T199a)
/// The walker's limits, copied field by field from `crpg_data::CAMPAIGN_LIMITS`
/// (`loader.rs:22–27`); there is no unbounded form (`walk.rs:82–93`).
fn walk_limits() -> crpg_persist::WalkLimits {
    let limits = crpg_data::CAMPAIGN_LIMITS;
    crpg_persist::WalkLimits {
        file_bytes: limits.file_bytes,
        entries: limits.entries,
        depth: limits.depth,
        total_bytes: limits.total_bytes,
    }
}

/// Maps the shared walker's refusal onto the CLI's one diagnostic shape
/// (`io_diagnostic`, `main.rs:1022–1031`): `io` for filesystem faults,
/// `content_limit` for a walk limit, and the classifier's own `invalid_path`
/// diagnostic unchanged.
fn walk_error_to_diagnostic(error: crpg_persist::WalkError<crpg_data::DataError>) -> Diagnostic {
    use crpg_persist::{WalkError, WalkIoKind, WalkLimit, WalkOp};
    match error {
        WalkError::Classify { error, .. } => crpg_data::diagnostic_for_data_error(&error),
        WalkError::Limit { limit, logical } => Diagnostic {
            file: matches!(limit, WalkLimit::FileBytes | WalkLimit::TotalBytes)
                .then(|| SourcePath::try_from(logical.as_str()).expect("walk logical paths validate")),
            pointer: String::new(),
            severity: Severity::Error,
            code: DiagnosticCode::ContentLimit,
            message: format!("{limit} limit exceeded at {logical}"),
            suggested_fix: None,
        },
        WalkError::Io { op, logical, kind } => {
            let file = match (op, kind) {
                (WalkOp::Read, _) | (WalkOp::Classify, WalkIoKind::SymlinkAtDocumentPath)
                | (WalkOp::Classify, WalkIoKind::NotAFile) => Some(
                    SourcePath::try_from(logical.as_str())
                        .expect("walk logical paths validate")),
                _ => None,
            };
            io_diagnostic(op.to_string().as_str(), file, &logical, match kind {
                WalkIoKind::NotFound => IoKind::NotFound,
                WalkIoKind::PermissionDenied => IoKind::PermissionDenied,
                WalkIoKind::NotADirectory => IoKind::NotADirectory,
                WalkIoKind::SymlinkAtDocumentPath => IoKind::SymlinkAtDocumentPath,
                WalkIoKind::NonUnicodeComponent => IoKind::NonUnicodeComponent,
                WalkIoKind::NotAFile | WalkIoKind::Other => IoKind::IoError,
            })
        }
    }
}
```

`collect_campaign_files` (`main.rs:1137–1139`) becomes
`crpg_persist::walk_campaign(&RealFs, root, &walk_limits(), crpg_data::campaign_document_path).map_err(walk_error_to_diagnostic)`;
`collect_campaign_files_and_paths_with` becomes `walk_campaign_with_paths`
likewise. `crpg_persist::RealFs` replaces `crates/crpg-cli/src/main.rs:1110–1131`.
`IoKind` and `io_diagnostic` **stay** (migrate's prewrite diagnostics use
`SourceChanged`, `NotAFile`, `AlreadyExists`, `main.rs:965–984`).

```rust
// crates/crpg-cli/src/main.rs  (T199b)
/// One compile, mapped to validate's diagnostic vector. `Err(())` is only the
/// unparsable-engine-text seam (fixed bytes); every content refusal is a
/// vector entry, so `--json` is always the canonical array.
fn validate_with_engine_version(
    files: &BTreeMap<SourcePath, Vec<u8>>,
    engine_text: &str,
) -> Result<Vec<Diagnostic>, ()> {
    match crpg_game::compile(files, engine_text) {
        Ok(compiled) => Ok(compiled.findings),
        Err(crpg_game::CompileError::EngineVersion { .. }) => Err(()),
        Err(crpg_game::CompileError::Load(error)) => {
            Ok(vec![crpg_data::diagnostic_for_data_error(&error)])
        }
        Err(crpg_game::CompileError::Invalid(findings)) => Ok(findings),
        Err(crpg_game::CompileError::Pages(error)) => Ok(vec![pages_diagnostic(&error)]),
    }
}

/// A page-interpreter refusal: one error diagnostic carrying `CampaignPagesError`'s
/// own `Display` (`crpg-script/src/campaign.rs:114–131`); `PageProblem` names an
/// object and pointer but no file (`crpg-script/src/interpreter.rs:307–313`).
fn pages_diagnostic(error: &crpg_script::CampaignPagesError) -> Diagnostic { /* Q1 */ }
```

The signature is today's (`main.rs:1558–1564`), so `run_validate`
(`:1639–1659`), `plain_outcome`, `json_outcome` and `exit_for` are unedited.

```rust
// crates/crpg-cli/src/main.rs and src/combat_apply.rs  (T199d)
/// compile once for a combat command; the caller keeps the strict
/// `crpg_data::validate` gate over `definition.campaign()`.
fn compile_for_command(
    files: &BTreeMap<SourcePath, Vec<u8>>,
    engine_text: &str,
    engine_failure: &str,
) -> Result<crpg_game::GameDefinition, Outcome>;

/// The decode/bind glue over a compiled definition; every existing `String`
/// and every `Applied` byte is preserved (D-8).
pub(crate) fn combat_intents(definition: crpg_game::GameDefinition) -> crpg_testkit::ApplyInput;

pub(crate) struct CombatAdapter {
    definition: crpg_game::GameDefinition,   // was `loaded: LoadedCampaign`
    entities: BTreeMap<Ulid, EntityId>,
    initialized: bool,
}
```

## T199a — the shared walker replaces the CLI's collector (`crpg-cli`)

### Interface
The Shared interface's `walk_limits` and `walk_error_to_diagnostic`; the two
collector wrappers re-bodied as shown; `crates/crpg-cli/src/main.rs:965–1311`
loses `EntryKind` (`:1036–1056`), `WalkFs` (`:1062–1066`),
`check_walk_root_ancestors` (`:1070–1106`), `RealFs` (`:1110–1131`),
`collect_into` (`:1207–1251`) and `collect_file_entry` (`:1261–1298`), keeping
`IoKind`, `io_kind`, `io_diagnostic` and `disk_path` (`:1305–1311`, still used
by writers). `crates/crpg-cli/Cargo.toml` gains `crpg-persist`; `Cargo.lock`
updates; `tools/lint/deps.py` needs no edit (`ALLOWED` `crpg-cli` row,
`deps.py:73`).

### Behaviour
- **A-1 Walk parity.** For every input the black-box tests pin
  (`crates/crpg-cli/tests/validate.rs:472–692`), the output bytes are
  unchanged: root/ancestor checks (`walk.rs:241–269` vs `main.rs:1070–1105`),
  sorted pre-order (`walk.rs:282–332`), ignored non-documents (`:343–351`),
  symlink and non-file refusals (`:355–361`), non-Unicode component
  (`walk.rs:308–314`), read faults (`:366–375`), duplicate-key
  overwrite (`:390`) and paths-before-classify (`:340–342`).
- **A-2 Limits.** Every walk passes `walk_limits()`. A per-file read past
  `file_bytes`, an entry count past `entries`, a descent past `depth` and a
  running total past `total_bytes` are each one `content_limit` diagnostic
  (D-7) and, like every other failure, the first in walk order wins. Reads go
  through `take(cap + 1)` (`walk.rs:370–375`): a file's size comes from what
  is read, never from metadata.
- **A-3 Mapping.** `walk_error_to_diagnostic` is total and pure; it reproduces
  today's `Diagnostic` for every pinned case (D-6/D-7) and never invents a
  second message source: the message is `WalkError`'s `Display` (`walk.rs:205–213`).
- **A-4 Commands.** All seven walk-using commands (`main.rs:1640`, `:1684`,
  `:1936`, `:1986`, `:2626`, `demo.rs:50`, `play.rs:54`) call the two wrappers;
  none reaches `crpg-persist` directly, so the mapping has one site per
  result shape. `migrate`/`fmt` keep `walk_campaign_with_paths` for their
  hard-link alias checks (`main.rs:1156–1200` today).
- **A-5 Test-only collectors.** `crates/crpg-cli/tests/play.rs:220–251` and
  `crates/crpg-cli/tests/demo.rs:138–169` switch to `crpg_persist::walk_campaign`
  with `walk_limits` copied from `CAMPAIGN_LIMITS` in the test; their
  collected bytes are unchanged. AT22: no walker remains anywhere under
  `crates/crpg-cli` (`grep -rn "read_dir\|symlink_metadata" crates/crpg-cli`
  finds none outside `crpg-persist` usage).

### Tests
- **A1 `walk_error_to_diagnostic_reproduces_every_pinned_shape`** (A-3, unit).
  For each of the fourteen cases of `main.rs:3409–3855` that assert a
  `Diagnostic`, the mapping applied to the equivalent `WalkError` equals the
  test's existing expected `Diagnostic` field for field (the expectations are
  copied verbatim into the new file). Cases: root not-found/file/symlink/
  non-Unicode; list fault; classify metadata fault; classified symlink;
  classified other; read fault; classifier `invalid_path`; non-Unicode
  component.
- **A2 `walk_error_limits_name_the_limit_and_path`** (A-2, unit). Four inputs
  `WalkError::Limit` with `FileBytes`/`Entries`/`Depth`/`TotalBytes` and
  logical `campaign.json`, `encounters`, `a/b/c`, `rulesets/x.json`: messages
  `file_bytes limit exceeded at campaign.json`, `entries limit exceeded at
  encounters`, `depth limit exceeded at a/b/c`, `total_bytes limit exceeded at
  rulesets/x.json`, `code == ContentLimit`, `severity == Error`, `file ==
  Some("campaign.json")` and `Some("rulesets/x.json")` for the first and last,
  `None` for the middle two.
- **A3 `validate_file_one_byte_over_the_cap_is_content_limit`** (black box;
  input: a copy of `one_area_one_creature` with `creatures/creature.json`
  padded to `CAMPAIGN_LIMITS.file_bytes + 1` bytes). Expected: exit 1, stdout
  empty, stderr exactly `creatures/creature.json: error[content_limit]: file_bytes limit exceeded at creatures/creature.json\n`;
  with `--json`, the one-entry canonical array and empty stderr.
- **A4 `validate_entry_count_over_the_cap_is_content_limit`** (input: a copy
  with `CAMPAIGN_LIMITS.entries` extra ignored files in one directory).
  Expected: exit 1 and `error[content_limit]: entries limit exceeded at <dir>\n`.
- **A5 `validate_depth_over_the_cap_is_content_limit`** (input: a
  129-directory chain as AT22's). Expected: exit 1 and
  `depth limit exceeded at <the 129th logical path>`.
- **A6 `validate_total_bytes_over_the_cap_is_content_limit`** (input: two files
  that together pass `file_bytes` but cross `total_bytes`). Expected: exit 1,
  `total_bytes limit exceeded at <the crossing file>` — and the per-file case
  is reported first when both cross (walk order).
- **A7 (ported) collector seam suite.** Each test of `main.rs:3527–3855`
  (`collector_walks_sorted_depth_first_pre_order`, `collector_ignores_non_documents_without_reading`,
  `collector_first_failure_in_walk_order_wins`,
  `collector_directory_failure_beats_later_file_failure`,
  `collector_unreadable_directory_fails_despite_ignored_children`,
  `collector_symlink_at_document_path_is_io`,
  `collector_symlink_at_ignored_path_is_ignored`,
  `collector_other_kind_at_document_path_is_io`,
  `collector_missing_root_is_open_root_not_found`,
  `collector_symlinked_root_is_refused_without_following`,
  `collector_symlinked_root_ancestor_is_refused_without_listing`,
  `collector_file_as_root_is_not_a_directory`,
  `collector_non_unicode_component_is_list_io` ×2,
  `collector_non_unicode_root_is_open_root_io` ×2,
  `collector_preserves_classifier_invalid_path`,
  `collector_missing_real_root_is_not_found`,
  `collector_real_file_as_root_is_not_a_directory`) is ported unchanged in
  name and expectation to a `FakeFs: crpg_persist::WalkFs` seam in
  `tests/walk_mapping.rs`, driven through `walk_campaign` +
  `walk_error_to_diagnostic`; the expectations are byte-identical (A-1). The
  four `IoKind`/`io_diagnostic` unit tests (`main.rs:3274–3318`) are unedited.
  `crates/crpg-persist/tests/walk.rs` (`:236–1030`) already owns the walker's
  own refusals (AT22's persist half) and is not edited.

### Owns
- crates/crpg-cli/Cargo.toml, Cargo.lock
- crates/crpg-cli/src/main.rs
- crates/crpg-cli/src/demo.rs (one call site)
- crates/crpg-cli/src/play.rs (one call site)
- crates/crpg-cli/tests/walk_mapping.rs (new)
- crates/crpg-cli/tests/play.rs (collector only), crates/crpg-cli/tests/demo.rs (collector only)
- crates/crpg-cli/AGENTS.md (T199e signs)

## T199b — `crpgc validate` also runs `compile` (`crpg-cli`)

### Interface
The Shared interface's `validate_with_engine_version` and `pages_diagnostic`.
`run_validate` (`main.rs:1639–1659`) is unedited: it already treats the seam
as the whole semantics ("Zero validation semantics live here",
`main.rs:1634–1638`).

### Behaviour
- **B-1 One compile, one load.** As Reading 2. `crpg_data::validate_files`
  leaves `run_validate`; it stays public and tested in `crpg-data`.
- **B-2 Output.** `Ok(compiled)` prints `compiled.findings` (warnings only,
  exit 0); `Invalid(v)` prints `v` (exit 1, since every `Invalid` carries at
  least one `Error`: `compile.rs:102–118`); `Load(e)` prints the one
  data-owned diagnostic (exit 1); `Pages(e)` prints the one `malformed`
  diagnostic (exit 1); `EngineVersion` prints the fixed bytes (exit 1).
  Plain: stderr lines in returned order; `--json`: the canonical array on
  stdout; both exactly as `plain_outcome`/`json_outcome` render today
  (`main.rs:1602–1632`).
- **B-3 Ordering and duplicates.** Reading 2's stage order; no CLI-side sort,
  no de-duplication, no re-merge with `validate_files`.
- **B-4 AT12b.** A page call to an id in an engine namespace absent from the
  operation table is `UnknownAction` at
  `/graphs/{g}/nodes/{j}/body/call/action_id`; a page argument naming a
  `World`/`Graph` variable is `UnsupportedVariableScope` at
  `/graphs/{g}/nodes/{j}/body/call/args/{escape_segment(key)}`
  (`crates/crpg-game/src/operations.rs:160–167`, `:194–210`), each with
  `file` = the triggers document path. Both render as plain lines and
  canonical entries with their positions (AT12b, A2.2 `:811–813`).

### Tests
Files `crates/crpg-cli/tests/validate.rs` (edited pins below) and
`tests/validate_compile.rs` (new, two keys: all of B1–B7).
- **B1 `validate_refuses_the_unrunnable_fixture_plain`** (B-2). Input
  `crates/crpg-data/tests/fixtures/one_area_one_creature`. Expected: exit 1,
  stdout empty, stderr exactly the two lines (old pin
  `validate_valid_plain_is_silent_exit_0`, `validate.rs:197–206`, expected
  silence):
  ```
  areas/start/triggers.json/graphs/0/entry/kind: error[unsupported_trigger]: page 00000000000000000000000006 has a area_enter trigger; this engine runs only death and quest_state_change pages; suggested fix: set the trigger to death or quest_state_change, or remove the page
  campaign.json/players: error[missing_seat_plan]: no players, and entry area 00000000000000000000000003 has no encounter to take the party from; suggested fix: set players: the slots and the creature placements each controls
  ```
  (messages built at `crates/crpg-data/src/runnable.rs:498–508`, `:464–474`;
  the ULID text is `Ulid`'s uppercase `Display` of the ids in
  `one_area_one_creature/campaign.json` and `areas/start/triggers.json`.)
- **B2 `validate_refuses_the_unrunnable_fixture_json`** (B-2; old pins
  `validate_valid_json_flag_after_root_is_empty_array` `:209–225` and
  `…_before_root…` `:226–239`, expected `[]\n` + exit 0). Expected: exit 1,
  stderr empty, stdout the canonical two-entry array of exactly the two
  findings above (`code,file,message,pointer,severity,suggested_fix`), one LF.
- **B3 `broken_plain_prints_twenty_one_data_owned_display_lines`** (B-3; old
  `broken_plain_prints_fourteen_data_owned_display_lines`, `validate.rs:243–266`).
  Expected: exit 1, stdout empty, stderr = the 14 lines of
  `crates/crpg-data/tests/snapshots/broken_references.diagnostics.json` in
  order, then the 7 lines of the new CLI snapshot's tail (W-3 list), each line
  one `Display` + LF. The assertion `diagnostics.len() == 14` becomes `21`.
- **B4 `broken_json_byte_equals_checked_in_snapshot`** (old `:269–284`,
  byte-equal `crates/crpg-data/tests/snapshots/broken_references.diagnostics.json`,
  14 entries). Expected: byte-equal the **new** CLI-owned
  `crates/crpg-cli/tests/snapshots/broken_references.validate.json` (21
  entries: the data snapshot's 14 verbatim and in their order, then the 7 of
  W-3), `assert_canonical_array` kept. The data snapshot stays byte-identical
  and its data-side pin (`crates/crpg-data/tests/validation.rs:79–189`) stays
  green unedited.
- **B5 `validate_findings_are_stage_order_with_no_duplicates`** (B-3; input: a
  copy of `one_area_one_creature` with one added `validate` error, e.g. a
  dangling `entry.spawn`). Expected: the `validate` finding first, the two
  `validate_runnable` findings after it, exactly 3 lines, and no line twice.
- **B6 `validate_refuses_an_unknown_operation_id_at_its_position`** and
  **`validate_refuses_a_graph_variable_use_at_its_position`** (B-4, AT12b;
  input: temp campaigns in the shape of T194c's O6
  (`tasks/T194.md:919–921`): a `crpg.triggers/1` page whose action call names
  an engine-namespace id absent from the operation table / whose `Text`
  argument names a `Graph`-scoped declaration). Expected: exit 1 and exactly
  one `error[unknown_action]` at `/graphs/0/nodes/0/body/call/action_id` /
  one `error[unsupported_variable_scope]` at `/graphs/0/nodes/0/body/call/args/<key>`,
  `file` = the triggers document path, in the canonical array too.
- **B7 `validate_pages_refusal_is_one_malformed_diagnostic`** (B-2; input: a
  page set `compile` accepts through stage 4 but `Interpreter::new` refuses —
  T193's reachable-`Pages` shape). Expected: exit 1 and one line
  `<campaign>: error[malformed]: event pages refused: …` (Q1).
- **B8 `validate_engine_text_failure_is_exact`** (unit, replacing nothing —
  `engine_version_seam_rejects_bogus_and_accepts_package` `main.rs:3393`
  keeps passing unedited because the signature is unchanged).

### Owns
- crates/crpg-cli/Cargo.toml, Cargo.lock
- crates/crpg-cli/src/main.rs
- crates/crpg-cli/tests/validate.rs
- crates/crpg-cli/tests/validate_compile.rs (new)
- crates/crpg-cli/tests/snapshots/broken_references.validate.json (new)
- crates/crpg-cli/AGENTS.md, docs/architecture/crpg-cli.md (T199e signs)

## T199c — the gate-8 manifest follows the binary (`crpg-data`, test files only)

### Interface
None. No production file changes.

### Behaviour
- **C-1 `expected.json` rows move.** `crates/crpg-data/tests/fixtures/expected.json`
  (today `:1–17`) becomes, in the same sorted order and the same
  `expect`/`root`/`snapshot` shape:
  ```json
  [
    {
      "expect": "diagnostics",
      "root": "broken_references",
      "snapshot": "tests/snapshots/broken_references.diagnostics.json"
    },
    {
      "expect": "diagnostics",
      "root": "migration_v1/campaign",
      "snapshot": "tests/snapshots/migration_v1_campaign.diagnostics.json"
    },
    {
      "expect": "diagnostics",
      "root": "one_area_one_creature",
      "snapshot": "tests/snapshots/one_area_one_creature.diagnostics.json"
    }
  ]
  ```
  Gate 8's code (`crates/crpg-cli/tests/validate.rs:732–842`) is **unedited**:
  it reads the manifest, resolves `snapshot` under `crates/crpg-data`
  (`:831`), and asserts exit 1 + snapshot bytes for `diagnostics`.
- **C-2 Two new snapshots** under `crates/crpg-data/tests/snapshots/`, each the
  canonical array of the derived findings (W-1 and W-2 lists), authored from
  this contract's derivations, never blessed from a run.
- **C-3 The data literal.** `crates/crpg-data/tests/validation.rs:197–205`'s
  `json!` literal becomes the content above (same order, same keys).

### Tests
No new test; the pins that change are listed in "What must not change" (W-1,
W-2, W-4). The data test asserting the manifest literal keeps its name and
strength (`broken_fixture_loads_and_matches_checked_in_snapshot`,
`crates/crpg-data/tests/validation.rs:79–206`).

### Owns
- crates/crpg-data/tests/fixtures/expected.json
- crates/crpg-data/tests/snapshots/one_area_one_creature.diagnostics.json (new)
- crates/crpg-data/tests/snapshots/migration_v1_campaign.diagnostics.json (new)
- crates/crpg-data/tests/validation.rs (one literal)

## T199d — the definition is the spec source (`crpg-cli`)

### Interface
The Shared interface's `compile_for_command` and the reshaped
`CombatAdapter`/`combat_intents`. `Applied`, `Show`, `prompt`, `npc_action`,
`option_text`, `print_applied`, `decode_ulid`, `require_end_outcome`, `step`,
`perform`, `apply_attack`, `apply_end` and every `String` literal in
`crates/crpg-cli/src/combat_apply.rs:103–404` are unedited.

### Behaviour
- **D-1 Load once.** `demo::run` (`demo.rs:44–103`), `play::run`
  (`play.rs:47–133`) and `run_combat_replay_with` (`main.rs:2619–2643`) replace
  `collect_campaign_files` + `load_for_command` + `crpg_data::validate` with
  `collect_campaign_files` + `compile_for_command` + the strict
  `crpg_data::validate(definition.campaign())` gate (Reading 10). Error
  precedence is unchanged: collection → engine/load/content → findings →
  replay read → application → golden.
- **D-2 Spec source.** `apply_init` (`combat_apply.rs:211–324`) becomes:
  reject a second init (`duplicate combat init`, unchanged); resolve the
  encounter id in `definition.campaign()` (`unknown encounter {id}`,
  unchanged) and its ruleset (`init failed: missing ruleset {id}`, unchanged);
  `definition.spec_tables().encounter(id)` and `crpg_sim::start_encounter`;
  then today's binding assertions verbatim (`:287–321`: placement binding
  mismatch texts, `init failed: missing encounter state`,
  `init failed: ruleset lists no ability`,
  `init failed: ability binding mismatch …`). The `missing ability {listed}`
  guard (`:239–243`) is kept as a check over `definition.campaign()`
  documents with its exact text — it checks, it does not assemble (Q5).
- **D-3 Overrides and relations are now real.** The spec carries effective
  creatures (`/stats/<k>` and `/faction` overrides applied,
  `crates/crpg-game/src/placed.rs:46–108`) and `hostility: Some(relations)`
  (`placed.rs:187–200`). For the two fixture campaigns this is inert (D-8 of
  Reading 9); for a relation-carrying campaign the sim now sees the authored
  hostility table, which is the row's intent (ADR `:949–957`).
- **D-4 `replay --campaign` error rendering.** `combat_findings_outcome`
  (`main.rs:2600–2610`) keeps its shape and now receives `Invalid`'s full
  vector (validate + validate_runnable + stage 4): `broken_references`
  through `replay --campaign` prints 21 lines where it printed 14
  (`crates/crpg-cli/tests/audit_gaps.rs:152–212`).
- **D-5 `play` is untouched as a chooser.** `legal_actions`/`perform_action`
  (`play.rs:110–128`), the prompt, `Quit.`, the 0/1/2 buckets and every
  message are unchanged (`crpg-cli/AGENTS.md` invariant 9).

### Tests
File `crates/crpg-cli/tests/spec_source_contract.rs` (new; two keys: D1–D3),
plus edited pins:
- **D1 `definition_spec_matches_the_old_raw_spec_for_both_fixture_campaigns`**
  (D-3, proves Reading 9). Input: `campaigns/fixtures/combat_basic` and
  `campaigns/fixtures/combat_srd`. Build both specs (raw, `hostility: None`,
  as `crates/crpg-cli/tests/play.rs:333–344` does; and
  `compile(...).definition.spec_tables().encounter(...)`). Expected: two
  `World::new(0)` + `start_encounter` runs hash equal (serialised worlds byte
  equal), for both fixtures and both encounters if present.
- **D2 `replay_campaign_goldens_stay_byte_identical`**: the existing
  `crates/crpg-cli/tests/combat_replay.rs` (`:302–1241`) and `srd_replay.rs`
  (`:287–751`) suites pass unedited against the four checked-in
  `combat_basic_*`/`srd_lite_*` goldens — that *is* the golden assertion; this
  contract forbids touching `crates/crpg-testkit/goldens/**`.
- **D3 `audit_gaps_pins_twenty_one_findings_in_order`** (D-4; old
  `crates/crpg-cli/tests/audit_gaps.rs:184–212`, 14 lines verbatim). Expected:
  the same 14 lines in the same order, then the 7 of W-3, through
  `replay --campaign`, each line exact.
- **D4 `migrate_replay_and_validate_contracts_are_preserved`** (old
  `crates/crpg-cli/tests/migrate.rs:690–712`): expectations move with D3 and
  B3/B4 in their respective halves (validate half at T199b, replay half here).
- **D5 `demo_and_play_outputs_are_unchanged`**: the existing suites
  (`crates/crpg-cli/tests/demo.rs:419–872`, `tests/play.rs:456–782`) pass
  unedited.
- **D6 combat_apply unit suite** (`crates/crpg-cli/src/combat_apply.rs:406–956`):
  constructors take a `GameDefinition` built by `crpg_game::compile` over the
  same two fixtures (`load_combat_basic` `:413`, `load_combat_srd` `:430`);
  every asserted string and world byte is unchanged (D-2 preserves the
  strings; D-1 of Reading 9 preserves the bytes). Any pin found to move is a
  stop-and-report unless listed here.

### Owns
- crates/crpg-cli/src/combat_apply.rs
- crates/crpg-cli/src/demo.rs, crates/crpg-cli/src/play.rs
- crates/crpg-cli/src/main.rs (`run_combat_replay_with`, `compile_for_command`)
- crates/crpg-cli/tests/spec_source_contract.rs (new)
- crates/crpg-cli/tests/audit_gaps.rs, crates/crpg-cli/tests/migrate.rs (replay half)

## T199e — documentation (`crpg-cli` prose, signed)

### Interface
None.

### Behaviour
- **E-1 `play` documented as a sim demo** (ADR `:1225`): `docs/architecture/crpg-cli.md:438–472`
  states `crpgc play` demos the simulation over authored content — it is not
  a rules path, not a host, and grants nothing; `crates/crpg-cli/AGENTS.md`
  invariants 8–9 say the same in one clause each.
- **E-2 The validate contract** (`docs/architecture/crpg-cli.md:501–592`) is
  rewritten for Reading 2–4 (compile's stage order, the load-once rule, the
  warning/exit policy, the `content_limit` refusals) and the migrate/explain/
  fmt notes for the shared walker (D-6).
- **E-3** Every edit is signed per the root documentation rule.

### Tests
None (prose); `docs/architecture/crpg-cli.md`'s invariants are prose guards.

### Owns
- docs/architecture/crpg-cli.md
- crates/crpg-cli/AGENTS.md

## Errors
| Value | Text (verbatim) | Notes |
|---|---|---|
| `CompileError::EngineVersion` | `crpgc validate: internal engine version failure\n` (validate; `main.rs:102`) / `crpgc play: internal engine version failure\n` (`play.rs:29`) / `crpgc demo: internal engine version failure\n` (`demo.rs:35`) / `REPLAY_ENGINE_FAILURE` | fixed bytes, exit 1, stdout empty; unchanged pins |
| `CompileError::Load(e)` | `crpg_data::diagnostic_for_data_error(&e).to_string()` + LF | exit 1; `--json`: one-entry canonical array |
| `CompileError::Invalid(v)` | each `Diagnostic`'s `Display` + LF, in `v`'s order | exit 1 (every `Invalid` holds an Error) |
| `CompileError::Pages(e)` | `event pages refused: <object> <problem>; …` inside `error[malformed]` at `<campaign>` | one diagnostic (Q1); exit 1 |
| `WalkError::Io` | `cannot {op} {logical}: {kind}` (`walk.rs:208`) inside `error[io]` | byte-identical to today's collector diagnostics |
| `WalkError::Classify` | the `DataError`'s own text inside `error[invalid_path]` | data-owned, unchanged |
| `WalkError::Limit` | `{limit} limit exceeded at {logical}` (`walk.rs:210`) inside `error[content_limit]` | new refusals (D-7) |
| `combat_findings_outcome` (demo/play/replay) | each finding's `Display` + LF, exit 1 | shape unchanged; now carries validate_runnable and stage-4 findings |
| everything else | unchanged | every usage text, `crpgc play: {message}`, `Quit.`, `replay`'s `CliError::Replay`, `SERIALIZATION_FAILURE`, `data_outcome`, `io_outcome` bytes |

## What must not change

- **W-0 Every golden and replay byte**, after every part:
  `crates/crpg-testkit/goldens/**` (all five families, both targets each) and
  `crates/crpg-testkit/fixtures/*.replay`, byte for byte. Argument: Reading 9.
  Gate line: `git diff --exit-code <base> -- crates/crpg-testkit/goldens crates/crpg-testkit/fixtures`.
- **W-1 `crates/crpg-data/tests/snapshots/broken_references.diagnostics.json`**
  (14 entries) and every data-side pin of it
  (`crates/crpg-data/tests/validation.rs:79–189`, `:1192–1198` in
  `tests/seat_plan_keys.rs`): byte-identical, unedited. The CLI's widened
  output lives in a *new* file (B-4), so the old bytes survive as a strict
  prefix of the new ones — more pinned, none lost.
- **W-2 New snapshot bytes (T199c/B-4).** `one_area_one_creature.diagnostics.json`
  is the canonical array of exactly:
  1. `{"code":"unsupported_trigger","file":"areas/start/triggers.json","message":"page 00000000000000000000000006 has a area_enter trigger; this engine runs only death and quest_state_change pages","pointer":"/graphs/0/entry/kind","severity":"error","suggested_fix":"set the trigger to death or quest_state_change, or remove the page"}`
  2. `{"code":"missing_seat_plan","file":"campaign.json","message":"no players, and entry area 00000000000000000000000003 has no encounter to take the party from","pointer":"/players","severity":"error","suggested_fix":"set players: the slots and the creature placements each controls"}`

  `migration_v1_campaign.diagnostics.json` is those two (entry area
  `00000000000000000000000003`, page `00000000000000000000000006` — the two
  fixtures share those ids) plus:
  3. `{"code":"not_executed","file":"quests/migrated.json","message":"no run time reads terminal; only validation does; owner: T057","pointer":"/states/1/terminal","severity":"warning","suggested_fix":"keep it for a later engine version, or remove it"}`
- **W-3 `broken_references.validate.json`'s tail (7 entries, appended after the
  data snapshot's 14 in their order):**
  1. `{"code":"not_executed","file":"areas/start/area.json","message":"no client plays ambience; owner: none","pointer":"/ambience","severity":"warning","suggested_fix":"keep it for a later engine version, or remove it"}`
  2. `{"code":"not_executed","file":"areas/start/area.json","message":"no run time travels to a neighbour; owner: F11","pointer":"/neighbours","severity":"warning","suggested_fix":"keep it for a later engine version, or remove it"}`
  3. `{"code":"unsupported_trigger","file":"areas/start/triggers.json","message":"page 00000000000000000000000006 has a area_enter trigger; this engine runs only death and quest_state_change pages","pointer":"/graphs/0/entry/kind","severity":"error","suggested_fix":"set the trigger to death or quest_state_change, or remove the page"}`
  4. `{"code":"missing_seat_plan","file":"campaign.json","message":"no players, and entry area 000000000000000000000000W4 has no encounter to take the party from","pointer":"/players","severity":"error","suggested_fix":"set players: the slots and the creature placements each controls"}`
  5. `{"code":"not_executed","file":"creatures/creature.json","message":"no run time reads a creature's inventory; owner: F3","pointer":"/inventory","severity":"warning","suggested_fix":"keep it for a later engine version, or remove it"}`
  6. `{"code":"not_executed","file":"dialogue/broken.json","message":"no engine plays dialogue; owner: F8","pointer":"","severity":"warning","suggested_fix":"keep it for a later engine version, or remove it"}`
  7. `{"code":"not_executed","file":"variables/campaign_state.json","message":"campaign variables are not read or written until var.set; owner: F4","pointer":"/variables/0/scope","severity":"warning","suggested_fix":"keep it for a later engine version, or remove it"}`

  Derived from `runnable.rs:450–658` and `:74–310` over the fixture bytes at
  `78f7d214` (each row's condition evaluated per `runnable.rs:770–799`);
  ordering is `runnable.rs:662–681`'s sort. If an implementer's run disagrees
  with any one entry, that is a stop-and-report against this draft, not a
  licence to bless new bytes.
- **W-4 Every pin that must move, old → new, and why it is not a weakening:**
  | Pin | Old | New | Why not weaker |
  |---|---|---|---|
  | `validate.rs:197–206` (`validate_valid_plain_is_silent_exit_0`) | exit 0, silent | renamed `validate_refuses_the_unrunnable_fixture_plain`; exit 1 + the two W-2 lines | silence → two exact lines, exit asserted exactly |
  | `validate.rs:209–239` (two `[]\n` JSON pins) | exit 0 + `[]\n` | renamed; exit 1 + canonical two-entry array byte-asserted | empty → two exact entries |
  | `validate.rs:243–266` (`…fourteen…`) | 14 lines built from the data snapshot | 21 lines built from the new CLI snapshot; `len()` 14→21 | the old 14 stay pinned verbatim; 7 added |
  | `validate.rs:269–284` (`broken_json_byte_equals_checked_in_snapshot`) | == data snapshot (14) | == new CLI snapshot (21) | strict-prefix argument (W-1); data snapshot unchanged |
  | `crates/crpg-data/tests/fixtures/expected.json:7–16` + `crates/crpg-data/tests/validation.rs:197–205` | two rows `clean`/`null` | two rows `diagnostics` + snapshot names (T199c) | the manifest now pins the binary's real verdict, byte-exact per root |
  | `fmt.rs:448–455` (`fmt_validate_before_save_is_read_only`) | `validate --json` `[]\n` exit 0 on a one_area copy | exit 1 + the W-2 two-entry array, still asserted read-only before/after | the read-only half is untouched; the validity half pins exact bytes |
  | `migrate.rs:437–446` ("validates clean") | exit 0 | "validate output is byte-identical before and after the migrate" + exit 1 + W-2 bytes | before/after equality is a stronger untouched-proof than emptiness |
  | `migrate.rs:690–712` (`replay_and_validate_contracts_are_preserved`) | `[]\n` and/or 14 lines | W-2 bytes (validate half, T199b) and 21 lines (replay half, T199d) | same prefix argument |
  | `migrate.rs:907–932` | `[]\n` exit 0 | exit 1 + W-2 bytes | as above |
  | `scaffolding.rs:318–322`, `:372–386`, `:654–668` | `[]\n` exit 0 | exit 1 + W-2 bytes | exact bytes replace emptiness |
  | `stems_and_props.rs:563–575` | `[]\n` exit 0 | exit 1 + W-2 bytes | as above |
  | `audit_gaps.rs:184–212` | 14 lines | 21 lines (W-3 appended) | the 14 stay verbatim and ordered |
  | `main.rs:3409–3855` collector unit tests | private `FakeFs` seam | ported to `crpg_persist::WalkFs` fakes (A7), expectations byte-identical | same assertions on the mandated walker |
  | `main.rs:3393` engine seam, `:3274–3318` outcome shapes | as today | unedited (signature preserved) | no change |
  Any other failing or edited existing test is a stop-and-report.
- `crpg-data`, `crpg-rules`, `crpg-core`, `crpg-sim`, `crpg-contracts`,
  `rust-toolchain.toml`, every schema, `campaigns/`, `rulesets/` production
  bytes: untouched. No dependency but the two workspace edges; no
  `HashMap`/`HashSet`; no floats in any edited file; `#![forbid(unsafe_code)]`
  and `#![warn(missing_docs)]` stay (`crates/crpg-cli/src/main.rs:1–2`).

## Definition of done

After each part (gates that must stay green):
```
cargo fmt --all
cargo clippy -p crpg-cli --all-targets --locked -- -D warnings
cargo test -p crpg-cli --locked
python tools/lint/deps.py
python tools/lint/determinism.py
python -m unittest discover -s tools/lint -p "test_*.py"
git diff --exit-code <base> -- crates/crpg-testkit/goldens crates/crpg-testkit/fixtures
```
T199a additionally: `cargo test -p crpg-persist --locked` and the ported
walk_mapping suite. T199b/T199c: run the pair's gates once after T199c;
`cargo test -p crpg-data --locked` (the manifest literal) and `cargo test -p
crpg-cli --test validate --locked`. T199d: `cargo test --workspace --locked`
with the golden diff line. Final gate after T199e:
```
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
python tools/lint/deps.py
python tools/lint/determinism.py
python -m unittest discover -s tools/lint -p "test_*.py"
git diff --check
git diff --exit-code <base> -- crates/crpg-testkit/goldens crates/crpg-testkit/fixtures
```
After the last part, `git diff --name-only <base>` lists only the Owns files
above. Documentation (signed): T199a appends the walker rule to
`crates/crpg-cli/AGENTS.md`'s trap list; T199b/T199d extend
`docs/architecture/crpg-cli.md` §Validate invariants and §Combat replay
invariants; T199e owns the `play` wording (E-1).

## Out of scope
- The walker's public surface changes (F0k owns approval; this draft consumes
  `walk.rs:16–426` as found), `crpg-godot`'s private walker (F0m-1/AT22's
  godot half), testkit's AT22 real-classifier refusal tests (not found at
  base, F0k/F0m-1's).
- `PAGES_CALL_OPERATIONS`'s flip (F0i), the host's `attach`, `declared_signatures`
  registry build (F0l), `crpg.actions/1` (F13): `compile` is used as landed.
- New `DiagnosticCode`s, `crpg-data` production edits, ADR edits, `tasks/`
  edits, any `crpg-sim`/`crpg-server` change.
- Changing any golden or `.replay` byte (needs the user's approval first).
- Making `play` a host or giving it authority (ADR `:1225`).

## Open questions for the architect

1. **`CompileError::Pages` → output.** Options: (a) one `error[malformed]`
   diagnostic at `<campaign>` carrying `CampaignPagesError`'s Display (my
   pick; `PageProblem` has no file, so per-problem positioning would invent
   one); (b) one diagnostic per `PageProblem` with `file: None` and its
   pointer, code `malformed`; (c) a fixed `crpgc validate: internal pages
   failure\n` — rejected: `--json` must stay a diagnostic array and this is
   content, not an internal fault. T193 says `Pages` is reachable, so this
   mapping is load-bearing.
2. **Walk-limit code.** `content_limit` (my pick, same refusal class as
   `DataError::Limit`, `validation.rs:309`) vs `io` (keeps "collection failure
   = `io`" literal, but `io` is documented as filesystem-only).
3. **The gate-8 manifest's home.** (a) `expected.json`'s two rows move and
   `crpg-data/tests/validation.rs:197–205`'s literal with them — my pick,
   one manifest, gate-8 code untouched, but F0n then edits `crpg-data` test
   files (T199c); (b) a CLI-owned second manifest + snapshots, keeping
   `crpg-data` pristine at the cost of two manifests that must agree. The
   row's crate cell is `crpg-cli`, which is why (b) exists at all.
4. **Where the fixture-refusal expectations live.** My pick: expectations
   move (W-4), fixture bytes never do. The alternative — editing
   `one_area_one_creature`/`migration_v1` to compile clean — is rejected
   because `migration_v1` is the migration golden root and its bytes feed
   `crates/crpg-data/tests/migrations` oracles; touching it is a re-baseline.
5. **Adapter guard strings.** My pick (D-2): keep `init failed: missing
   ability {listed}` etc. as checks over `definition.campaign()` documents.
   Alternative: drop the two guards and let `start_encounter`'s own error text
   stand (`init failed: …`), moving the unit pins; smaller code, no checks
   that duplicate the sim's.
6. **Scope of "no walker remains in `crpg-cli`" (AT22).** My pick: it covers
   the test-only collectors (`tests/play.rs:220–251`, `tests/demo.rs:138–169`)
   and they switch (A-5). Alternative: read AT22 as production-only and leave
   the two test collectors as independent byte oracles.
7. **`CAMPAIGN_LIMITS` source.** My pick: `crpg_data::CAMPAIGN_LIMITS` (the
   edge exists, `crates/crpg-cli/Cargo.toml:17`); T193's manager edit says
   "hosts copy `CAMPAIGN_LIMITS` into `WalkLimits`" via `crpg-game`'s
   re-export (`tasks/T193.md:1024–1026`) — same constant, and `crpg-cli`
   already depends on `crpg-data`, but if the architect wants one spelling
   across hosts, take the re-export.
8. **Warning display for demo/play/replay successes.** My pick: silent — the
   strict `validate` gate refuses warnings and `validate_runnable` warnings
   (e.g. `implicit_seat_plan`) are tolerated without printing, so `demo`'s
   and `play`'s stdout stay byte-identical. Alternative: print
   `validate_runnable` warnings to stderr on success (no stdout change, but a
   new stderr stream and new pins).
9. **ULID rendering in the new messages.** The W-2/W-3 texts assume `Ulid`'s
   `Display` prints the uppercase 26-char form of the fixture ids
   (`000000000000000000000000W4`); verified by reading, not by running. If the
   implementer's run shows different text, the derivation is right and the
   text must follow `Ulid`'s real `Display` — flag it, do not bless.
10. **`validate_with_engine_version` name.** It now compiles; my pick keeps
    the name and signature (keeps `engine_version_seam_rejects_bogus_and_accepts_package`
    and `run_validate`'s doc honest after a one-line doc edit). Alternative:
    rename to `compile_findings` and move the seam pin.

## Agent log
- 2026-12-25 (UTC) · opencode-go/mimo-v2.6-pro + T199-draft-b · Blind F0n contract draft: `validate` becomes one `compile` (stage order kept, load kept once), the shared walker with `CAMPAIGN_LIMITS` replaces the CLI's collector with a byte-parity mapping plus `content_limit` refusals, the `CombatAdapter` spec copy becomes `GameDefinition::spec_tables` with every golden held byte-identical by the fixtures' empty overrides and null factions, and the three fixture roots' exact new bytes are derived and listed rather than blessed.
