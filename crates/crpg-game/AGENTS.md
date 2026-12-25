# crpg-game — agent contract

Read the root rules and [T193](../../tasks/T193.md) (the part you were given),
then [ADR-0039](../../docs/adr/0039-crpg-range-and-scope.md) A3.1–A3.8.
Architecture: [crpg-game](../../docs/architecture/crpg-game.md). This file
holds only how-to-work rules.

## Definition of done for any change

```
cargo fmt --all
cargo clippy -p crpg-game --all-targets -- -D warnings
cargo test -p crpg-game
python tools/lint/deps.py
python tools/lint/determinism.py
python -m unittest discover -s tools/lint -p "test_*.py"
```

## Rules and traps

- **No I/O.** No `std::fs`, `std::net` or `std::process` (nor `std::io`,
  `File::`, `TcpStream`, `env::var`); `tests/source_guard.rs` fails on them in
  `src/`. The walker is `crpg-persist`'s: callers pass bytes in.
- **No `HashMap`/`HashSet`** (use `BTreeMap`/`BTreeSet`) and **no `f64`**;
  `f32` is for spatial values only. The determinism lint scans the crate and
  fails if it is missing.
- **No dev edge on `crpg-testkit`.** `tools/lint/deps.py` already allows
  `crpg-server -> crpg-game` (F0l adds that edge), and testkit depends on
  `crpg-server`, so a dev edge here would close a cycle; cross-layer tests
  live in `crpg-testkit`. Own tests use the crate's own fixtures.
- **No new dependency**, and never beyond the row in `tools/lint/deps.py`.
  The manifest edges are `crpg-core`, `crpg-data`, `crpg-sim`, `crpg-script`.
- **Never re-implement a `crpg-data` validation rule: call it.** `compile`
  refuses what `crpg_data::validate` and `validate_runnable` refuse; a copy
  of a rule here will drift from the original.
- **The definition has no mutator.** It is built once by `compile` and is
  immutable: no `&mut self` method, no public field that can be reassigned
  after construction.
- **The digest framing is durable once F0l saves it.** Changing what the
  authoritative-content digest covers or how it is framed invalidates saves;
  it needs a version bump and a reviewed re-baseline.
- **Re-exports are the callers' contract.** Removing or renaming one in
  `src/lib.rs` breaks every caller without a `crpg-data` edge;
  `tests/reexports.rs` names only `campaign_document_path`, `CampaignLimits`,
  `CAMPAIGN_LIMITS`, `DataError` and `ENGINE_VERSION`, so it does not catch
  every removal.
- **`in_content_digest` is exhaustive.** Its `match` names all 23 `Document`
  variants with no `_` arm; `Locale`, `AssetsLock`, `Ui` and `CampaignLock`
  are the excluded four (Reading 6). A new variant must be decided there and
  in the `src/digest.rs` unit test.
- **Compile reports all findings in stage order and never sorts or drops
  them.** `Compiled.findings` is `validate` then `validate_runnable`; stage
  4's findings append after them when they refuse (B-4). Compile's own
  refusals reuse existing `crpg-data` diagnostic codes (Reading 4), except
  `unsupported_variable_scope`, the one code compile owns (T194), and must
  not re-implement a `crpg-data` rule; entry consistency is the check
  `crpg-data` does not make (Reading 5).
- **`src/` tests read fixtures with `include_bytes!`.** `tests/source_guard.rs`
  scans `src/` including `#[cfg(test)]` modules, so unit tests never use
  `std::fs`/`std::io`/`File::`; integration fixtures are read from disk only by
  `tests/support/mod.rs` (C13, G2). The two fixtures directories are byte
  copies of the originals, `.gitattributes` included (Reading 18).
- **`GameDefinition` and `PageSet` are built only by `compile`** through
  crate-private constructors; keep their fields private and add no mutator.
- **A spec keys creatures by placement id, never by prefab.** `SpecTables`
  keys each creature placement's effective creature by the placement's own
  id and gives the spec a placement copy whose `prefab` is that id, because
  two placements of one prefab with different overrides must not share one
  `EncounterSpec.creatures` entry. — 2026-12-23 (UTC) · opencode-go/deepseek-v4.1-flash + T193c.
- **Overrides are replace-only.** Compile applies `/stats/<k>` (an existing
  key) and `/faction`; a stat the prefab lacks or a value a declaring ruleset
  cannot use is refused in stage 4, never silently ignored or added. — 2026-12-23 (UTC) · opencode-go/deepseek-v4.1-flash + T193c.
- **Relations are first-wins.** The relation table keeps the first relation
  from A to B in document key, authored order; `crpg-data` now refuses
  duplicate relations as `duplicate_relation`, so `compile` accepts only clean
  inputs while `Relations` remains first-wins. — 2026-12-23 (UTC) · opencode-go/deepseek-v4.1-flash + T193c; 2026-12-24 (UTC) · opencode-go/deepseek-v4.1-flash + T211d.
- **`Relations` wraps the sim's `Hostility` and specs carry it (T183f).** The
  faction disposition table is `crpg_sim::Hostility`;
  `crpg_game::HOSTILE_BELOW` is a re-export of `crpg_sim::HOSTILE_BELOW`,
  `Relations` delegates every query to the sim, and `SpecTables` hands
  `Relations::hostility()` to every `EncounterSpec.hostility`; add no second
  threshold or predicate rule. — 2026-12-24 (UTC) · opencode-go/deepseek-v4.1-flash + T183f.
- **Never take sides from display text.** Sides come from effective factions
  and `Relations`; `Presentation` names and sides are display only and must
  not drive grants, hostility or simulation rules. — 2026-12-23 (UTC) · opencode-go/deepseek-v4.1-flash + T193c.
- **Built-ins are read from the sim.** `OperationTable` takes its built-in rows from `crpg_sim::OperationRegistry::builtins()`, and tests compare against that registry, never a hard-coded list; a new sim built-in enters the table with no edit here. — 2026-12-25 (UTC) · opencode-go/deepseek-v4.1-flash + T194c.
- **`PAGES_CALL_OPERATIONS` is read once.** `compile` passes `crpg_script::PAGES_CALL_OPERATIONS` as a `bool` into `page_findings`; nothing else reads it, and there is no `cfg` or environment switch. Test O3 reads the constant too, so F0i's flip breaks no test here. — 2026-12-25 (UTC) · opencode-go/deepseek-v4.1-flash + T194c.
- **Stage 4 judges engine ids and table operations only.** Stage 4 never repeats `validate_runnable`'s `unknown_action`: only an engine-namespace id missing from the table and a table operation (gated or from a check step) are compile's; package-namespace ids and declared page actions/checks are left to stage 5. — 2026-12-25 (UTC) · opencode-go/deepseek-v4.1-flash + T194c.
- **A page names a variable only by a `Text` argument.** No expression reaches compile, so `page_findings` scans `DataValue::Text` argument values for `World`/`Graph` variable names; a row that runs expressions or adds a store must extend `page_findings`, and standalone graphs are neither walked nor counted. — 2026-12-25 (UTC) · opencode-go/deepseek-v4.1-flash + T194c.
- **Entry encounters and rulesets are pure `crpg-data` reads.** `entry_encounters()` maps `crpg_data::entry_area_encounters` field for field in document key order to `EntryEncounter { id, ruleset, engage }` (`engage` is the authored trigger count; `Some(0)` is "never"), and `rulesets()` lists every `Document::Ruleset` id in document key order, duplicates as they occur. Do not re-filter encounters by area here; adding a rule to either getter drifts from `crpg-data` (T196a A-1–A-3). — 2026-12-25 (UTC) · opencode-go/deepseek-v4.1-flash + T196a.
- **The host build parses and validates nothing.** `build_interpreter` only calls `Interpreter::new` over the compiled `PageSet` and the host's `PageVocabulary`; a host calls it at every `attach` because `Interpreter` is not `Clone` and `Host::restore` leaves pages unbound (ADR-0039 A3.4, T194d). — 2026-12-25 (UTC) · opencode-go/deepseek-v4.1-flash + T194d.

## Agent log

- 2026-12-23 (UTC) · claude-code/sonnet-5.5 (implementer) + T193a · Opened the file with the gate list and the no-I/O, determinism, no-testkit-edge, no-new-dependency, call-don't-copy, immutable-definition and durable-digest rules for the crate.
- 2026-12-23 (UTC) · claude-code/opus-5.5 (manager) + T193a review fix · Corrected the testkit-rule reason (the server edge is allowed, not yet present) and narrowed what `tests/reexports.rs` pins, as the Claude reviewer found.
- 2026-12-23 (UTC) · opencode-go/deepseek-v4.1-flash + T193b · Added the T193b traps: exhaustive digest kinds, finding order and reuse of diagnostic codes, `include_bytes!` in `src/` tests, and crate-private constructors for the immutable definition.
- 2026-12-23 (UTC) · opencode-go/deepseek-v4.1-flash + T193c · Added the four T193c traps (specs keyed by placement id, replace-only overrides, first-wins relations, never taking sides from display text) so later host and sim work keeps the definition's authority.
- 2026-12-24 (UTC) · opencode-go/deepseek-v4.1-flash + T183f · Added the trap that `Relations` wraps `crpg_sim::Hostility` with one re-exported threshold and `SpecTables` carries that table into every encounter spec.
- 2026-12-24 (UTC) · opencode-go/deepseek-v4.1-flash + T211d · Superseded the stale first-wins duplicate-relations wait clause: `crpg-data` now refuses duplicate relations as `duplicate_relation` while `Relations` remains first-wins, and the two old first-wins test blocks now pin the exact refusal.
- 2026-12-25 (UTC) · opencode-go/deepseek-v4.1-flash + T194c · Added the four traps (sim-read built-ins, single read of `PAGES_CALL_OPERATIONS`, stage 4's engine-id-only scope, `Text`-only variable use) and narrowed the code-reuse bullet for `unsupported_variable_scope`.
- 2026-12-25 (UTC) · opencode-go/deepseek-v4.1-flash + T194d · Added the host-interpreter trap that `build_interpreter` parses and validates nothing and hosts rebuild it at every `attach` because `Interpreter` is not `Clone` and `Host::restore` leaves pages unbound.
- 2026-12-25 (UTC) · opencode-go/deepseek-v4.1-flash + T196a · Added the entry-encounters ruleset trap so `entry_encounters` keeps delegating to `crpg_data::entry_area_encounters` and `rulesets` keeps document key order with duplicates.
