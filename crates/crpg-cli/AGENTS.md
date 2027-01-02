# crpg-cli — agent contract

Design: [`docs/architecture/crpg-cli.md`](../../docs/architecture/crpg-cli.md)
— what the crate is and how its pieces fit. This file is the working contract:
what you may do and what will break. Contracts (command grammars, exit codes,
flows) live in the architecture doc; this file keeps the rules a change must
not break.

## Invariants

1. **Thin consumer.** No replay semantics live in `crpg-cli`:
   `read_replay`/validation/interleaving/comparison all live in testkit
   (`play_and_verify`). A change to replay semantics happens in testkit and
   the CLI picks it up unchanged. Replay logic that would have to live here
   proves testkit's API is incomplete — file it there, do not reach around.
2. **Verify-only.** There is no `--write`, rebless, or recording mode.
   Golden generation is a reviewed re-baseline event per native target in
   testkit (ADR-0012). This line exists so `crpgc replay --write` cannot
   become an accidental bless-by-command.
3. **Exit codes never mean different things.** `0` verified, `1` replay
   domain failure, `2` usage. They follow the established 0/1/2 convention
   (originally clap-compatible); T013 retained the hand-rolled per-command
   parsers with no library swap, so a new subcommand inherits the same
   three buckets.
4. **The reference apply is provisional and caller-owned.** Testkit owns no
   payload vocabulary (invariant 8), so the payloads mean what this crate
   says they mean — today, the miniature `spawn_at`/`timeline`/`draw`/
   `despawn` vocabulary the T009a fixture was generated against, applied
   through public `World` APIs only. It must stay byte-identical to
   `crpg-testkit/tests/support/mod.rs::test_apply` while the fixture is the
   reference: "byte-identical" covers apply semantics, so the binary and
   testkit verify the same fixture to the same result. The CLI's diagnostic
   wording is its own — it says `unknown intent payload` where testkit says
   `unknown test payload` (pinned by T016d). When T014/T016 define real intents, this apply is
   replaced by theirs; nothing outside this crate may import it.
5. `#![forbid(unsafe_code)]`. No OS-specific process/filesystem logic below
   the crate boundaries it sits on. No engine dependency — `crpg-godot` is
   the one crate this crate may not import, structurally (the deps
   ALLOWED-table exclusion), not by convention.
6. **Determinism discipline is self-imposed here.** The closure-style apply
   and reviewable goldens keep it honest.
7. **Target scope is ADR-0012 exact-build.** The CLI tests select the native
   golden at compile time with the same two cfg guards testkit uses; they
   never detect the platform at runtime and never skip the scoped check into
   a false green. Portable cases (divergence, malformed, missing, usage) run
   everywhere.
8. **`demo` is a viewer, not a second path (T145, T199d).** `crpgc demo <replay>
   --campaign <dir> [--delay-ms N]` reads and plays the replay through
   testkit and the private `combat_apply` adapter (`step` is the additive
   observation; `apply` still discards it, so `replay` is byte-identical),
   then prints header, per-intent blocks, round/turn/death lines, and a
   summary. The adapter takes its fight from `GameDefinition::spec_tables`
   through the compile-once `compile_for_command` path, with the strict
   `validate` gate kept. It adds no rules, RNG, replay ordering, sim state, or new
   dependency; every printed fact is a campaign document value or an
   existing public `crpg-sim` read. Its names resolve through the campaign
   locale table and its sides are faction-else-creature groupings; changing
   either is a contract reading, not a bug fix.
9. **`play` is a chooser, not a rules path (T146, T199d).** `crpgc play --campaign
   <dir> [--encounter <ulid>] [--side <name>] [--seed N]` offers exactly
   `crpg_sim::legal_actions` in returned order and performs the chosen one
   through `crpg_sim::perform_action`, by way of the private adapter's
   `perform`; the computer's rule also picks only from that list. Its fight
   comes from `GameDefinition::spec_tables` through `compile_for_command`
   with the strict `validate` gate kept. It adds no
   action, rule, RNG, or combat state. It reuses `demo`'s `Show` and the
   adapter's `start` (visibility moved, nothing copied), prints `Quit.` on
   `q` or end of stdin, and keeps the 0/1/2 buckets: a campaign failure or a
   campaign with no encounter is 1, an unknown `--side`/`--encounter` is 2.
   `crpgc play` is a terminal demo of the simulation over a compiled
   campaign, not a host: it keeps no save, has no authority, ignores the
   campaign's `players`, and no server or client runs through it.
10. **The apply commit is all or nothing (T059b).** `commit.rs` is the one
    writer a plan uses: it checks first without mutating, stages every new
    byte under the fixed `.crpgc-apply` (refusing while that directory
    exists), moves each replaced file into its `backup/`, installs only by
    renaming onto a path `check` proved absent, and undoes the journal in
    reverse on any failure, so an `Err` other than "cannot roll back" leaves
    the campaign's files and directories byte-identical. A failed clean-up is
    a `Warning` diagnostic on an otherwise successful commit. Do not add a
    second writer, a per-run stage name, or an automatic sweep of a leftover
    stage directory: its `backup/` may be the only copy of what it replaced
    (Reading 20).

Per-subcommand invariants (validate, migrate, T013, combat replay) moved to
`docs/architecture/crpg-cli.md` (§Validate invariants, §Migrate invariants,
§T013 invariants, §Combat replay invariants) — keep their wording there.

## Allowed dependencies

`crpg-testkit` (path), `crpg-sim` (path), `crpg-core` (path), `serde_json`
(workspace), plus `crpg-data` (path, T011b thin edge for `validate_files`,
the path classifier, error conversion, and the canonical writer),
`crpg-persist` (path, T199a: the A3.3 walker),
`crpg-game` (path, T199c: the compile `validate` and the combat commands run), and
`same-file` (T013 review hardening for cross-platform mutating-command file
identity). The ALLOWED
table grants this crate everything except `crpg-godot`, so additions beyond
these are legal but still need the usual task-file justification — especially
any parser crate, which T013 decided against by retaining hand-rolled
per-command parsers with no new dependency. Do not add a
dependency to work around a lower-crate API gap.

## Definition of done for any change

```
cargo fmt --all
cargo clippy -p crpg-cli --all-targets -- -D warnings
cargo test -p crpg-cli
cargo test --workspace
python tools/lint/deps.py
python tools/lint/determinism.py
python -m unittest discover -s tools/lint -p "test_*.py"
```

Success and default-golden tests are cfg-gated to the ADR-0012 supported
targets (Windows/MSVC and Linux/GNU) and must pass on both — a failure on
either is a defect, not a best-effort gap.

## Known traps

- **The binary AS a black box is the contract.** Integration tests drive
  `env!("CARGO_BIN_EXE_crpgc")` and assert exit codes plus single-pathed
  stderr diagnostics — never replay scene internals. Do not add a library
  facade for the binary so tests can "call it in-process"; the exit-code
  contract exists precisely to keep it a process.
- **Missing baseline and wrong baseline are different exit paths.**
  `Io(NotFound)` is exit 1 with an I/O diagnostic; divergence is exit 1 with
  a "diverged at tick N" diagnostic. A test asserting "exit 1" is the useful
  contract; a test string-matching the reverse is a trap.
- **The reference apply must not drift from the fixture's generator.**
  `as_f64() as f32` casts, slot indexing, replace-on-insert timeline
  semantics — the CLI apply and testkit's `test_apply` are two frozen copies
  of one semantics while the fixture lives; a "cleanup" that differs is a
  silent behavioural fork. The day real intents exist, drop this apply for
  theirs; do not half-migrate it.
- **Exit code 2 is usage, not file trouble.** Unknown subcommand, missing
  replay path, unknown flag, missing `--golden` value. Keep filesystem and
  content failures in 1 so scripts can distinguish "user error" from "CI
  failure". Validate inherits the same buckets: a missing campaign root
  argument is usage (2); a supplied-but-unreadable root is `io` (1).
- **No `--golden` defaulting into the fixture set.** The default golden is a
  sibling of the replay path, never a search through testkit's goldens. A
  CLI run must verify what it is told to verify.
- **A supplied root may not traverse a symlinked ancestor.** The collector
  checks lexical ancestors before touching the terminal root, matching the
  lock path discipline. This applies to validate, migrate, explain and fmt;
  accepting `alias/campaign` where `alias` is a symlink would make later
  read or rewrite guarantees meaningless.
- **One walker (T199a).** Every campaign walk is `crpg-persist`'s under
  `walk_limits()`; add no `read_dir` or classification here. Its refusals map
  through `walk_error_diagnostic`.

Command-specific traps (validate/migrate/T013/lock/LLM trials) moved to
`docs/architecture/crpg-cli.md` §Known traps (moved from AGENTS.md).

### Schema stems and `new prop` (T059c)

- A new generated schema is one change with its stem arm: `is_schema_stem`
  must accept it in the same commit that adds the file, because
  `tests/stems_and_props.rs::every_generated_stem_and_plan` reads
  `generated_schemas()` and pins the set at the 25 current stems. Never keep a
  second literal list of stems.
- The generated schemas are read-only bytes here. `plan` is the one exception:
  `crates/crpg-cli/schemas/plan.schema.json` is hand-written source data,
  edited as JSON and included with `include_bytes!`, never rebuilt as a
  `const &str` and never moved into the root `schemas/` (the generator owns
  that directory's file set). `plan_schema_is_exact` compares it against an
  independently rebuilt value.
- Never remove or narrow the root `.gitattributes` line
  `crates/crpg-cli/schemas/*.json text eol=lf`. Without it an
  `core.autocrlf=true` Windows checkout gives the plan schema CRLF, breaking
  both the exactness test and `crpgc schema plan`'s printed bytes.
- `new prop` behaves like creature/item: `--slug` and `--id` required,
  `--entry-id` forbidden (usage exit 2), and the output is the explicit
  `crpg.prop/1` document with `prop.<slug>.name`, empty tags, no note and no
  model. Do not add a clock, RNG, registry or file lookup to it.
- The `new` word list follows `crpg-edit`'s `KINDS` through
  `tests/new_kinds.rs::the_offered_kinds_track_create_recipes`, which reads
  `crates/crpg-edit/src/intent/recipes.rs` as text. Never add a `crpg-edit`
  dependency or a second hand list to satisfy it, and never edit the frozen
  authorbench `tools-baseline.txt` for a `new` change.

## Agent log

- 2026-09-26 (UTC) · opencode/muse-spark + T016d documentation · Extended the scope note and added the explicit two-mode combat replay contract (parser, loading, adapter ownership, precedence, and black-box-first test rules) before source changes, superseding the reference-only statements while retaining legacy semantics and the testkit boundary.

- 2026-09-07 (UTC) · opencode/big-pickle + T009b · Wrote the crate contract
  for the opening task: the exit-code contract, the thin-consumer invariant,
  the verify-only line, the frozen reference apply and its drift trap, and
  the ADR-0012 cfg-gated test gate.
- 2026-09-13 (UTC) · opencode/muse-spark + T011b implementation · Extended
  the contract with the validate parser, read-only traversal ownership,
  plain/canonical output rules, the live gate-8 fixture gate, the semver
  inference dependency note, and the black-box-first test rules while
  retaining every replay invariant.
- 2026-09-18 (UTC) · opencode/muse-spark + T012b implementation · Extended
  the contract with the migrate parser/process contract, the reused
  collector plus `load_campaign`/`serialize_campaign` calls, the
  `RewriteFs` writer/error seams with bounded partial-write limits, the
  black-box golden plus seam test rules, and the no-lower-crate-edit rule
  while retaining every replay/validate invariant.
- 2026-09-19 (UTC) · opencode/muse-spark + T013 implementation · Extended
  the contract with the six T013 command grammars, the retained hand-rolled
  per-command parser and exit rules, the exact data/harness API usage with
  ownership traps, the `create_new` lock seam, the five-suite plus
  literal-trial acceptance rules, and the dependency stop rule while
  retaining every replay/validate/migrate invariant.
- 2026-09-19 (UTC) · opencode/muse-spark + T013 review remediation (R7) · Aligned stale parser-swap/decision wording with the landed T013 choice: retained hand-rolled `args_os` per-command parsers, the established 0/1/2 convention with no future swap, and no parser-crate dependency.
- 2026-09-22 (UTC) · opencode/gpt-5.6-sol + T013 independent review hardening · Recorded root-ancestor rejection, normalized lock input/output alias protection, the stable-std hard-link limitation, and byte-pinned dual-set LLM reruns after adversarial review exposed those missing assumptions.
- 2026-09-22 (UTC) · opencode/gpt-5.6-sol + T013 hard-link authorization · Added the maintainer-authorized `same-file` exception so lock rejects hard-link aliases of every input cross-platform instead of accepting the stable-std limitation identified by review.
- 2026-09-22 (UTC) · opencode/gpt-5.6-sol + T013 fmt alias hardening · Extended the authorized filesystem-identity check to fmt's complete collected regular-file set, preventing a recognized rewrite target from mutating ignored hard-linked content.
- 2026-09-22 (UTC) · opencode/gpt-5.6-sol + T013 shared-writer alias hardening · Applied the same complete regular-file identity preflight to migrate, preserving its existing ignored-file guarantee through hard-link aliases as well as ordinary paths.
- 2026-09-27 (UTC) · opencode/muse-spark + T017f crate opening · Extended the contract with the CLI-only second-ruleset proof shape (single end-op decode with error-string parity, unchanged-command black-box suite over both campaigns) under tasks/T017f.md before source implementation.
- 2026-09-27 (UTC) · opencode/muse-spark + T017f implementation · Aligned the contract with the as-built proof (end decode with result-shape guard, 10-test srd_replay suite, B4 artifacts read-only); no commit/push/PR.
- 2026-10-16 (UTC) · opencode-go/beam-free + A0-8 · Trimmed AGENTS.md to how-to-work by moving detailed contracts/invariants/traps into the architecture doc, leaving crate-wide rules, gates, and cross-cutting traps here.
- 2026-10-21 (UTC) · opencode-go/muse-spark-1.3-contributor + S12-docs · Clarified invariant 4's byte-identical scope (apply semantics, not diagnostic wording) and pinned the CLI's own `unknown intent payload` wording per D29k; nothing else changed.
- 2026-11-01 (UTC) · opencode-go/deepseek-v4.1-flash + T145 · Added invariant 8 so the terminal demo stays a viewer over testkit playback and the private adapter, and recorded that its name/side/round readings are contract choices rather than free-form presentation.
- 2026-11-01 (UTC) · opencode-go/deepseek-v4.1-flash + T146 · Added invariant 9 so playable combat chooses only from `legal_actions`, performs only through `perform_action`, and shares demo's printer and the adapter's bind glue instead of growing a second rules or presentation path.
- 2026-12-02 (UTC) · opencode-go/deepseek-v4.1-flash + T059b · Added invariant 10 so a plan has exactly one writer: the check/stage/back-up/install commit whose reverse-journal rollback is the guarantee T059d's `apply` reports on, with no per-run stage name and no automatic sweep of a leftover `.crpgc-apply`.
- 2026-12-02 (UTC) · opencode-go/deepseek-v4.1-flash + T059c · Added the stem/`plan`/`new prop` working rules: a generated schema and its stem arm ship together, the plan schema is hand-written source data pinned byte-exact with its `.gitattributes` LF rule, and `new prop` keeps `new`'s explicit-identity grammar.
- 2026-12-22 (UTC) · claude-code/sonnet-5.6 (implementer) + T189 · Added the generated `actions` stem (`crpg.actions/1`) to `crpgc schema`, so the pinned stem count is now 25.
- 2026-12-26 (UTC) · opencode-go/deepseek-v4.1-flash + T199a · Recorded the `crpg-persist` dependency and the one-walker trap so every campaign walk uses the shared bounded walker and maps refusals through `walk_error_diagnostic`.
"""
- 2026-12-26 (UTC) · opencode-go/deepseek-v4.1-flash + T199c · Recorded the `crpg-game` edge so `validate` and the combat commands run the shared compile instead of a CLI-side check.
- 2026-12-27 (UTC) · opencode-go/deepseek-v4.1-flash + T217a · Recorded that the `new` word list follows `crpg-edit` `KINDS` through the text-reading drift test, with no dependency, no second hand list, and no edit to the frozen authorbench baseline.
- 2027-01-02 (UTC) · opencode-go/deepseek-v4.1-flash + T199d · Updated invariants 8 and 9 so `demo` and `play` take their fight from `GameDefinition::spec_tables` through the compile-once `compile_for_command` path with the strict `validate` gate, and recorded that `play` is a terminal sim demo rather than a host.