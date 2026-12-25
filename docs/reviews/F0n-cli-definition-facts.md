# F0n — `crpgc validate` and `play` on the definition: fact pack

## 1. Header

- Base commit: `git rev-parse HEAD` = `19d65704d7262c0c5b0d2f66051964bc8eeccda9`; date: 2026-12-25 (UTC). `git status --short` was empty at the start.
- `wc -l` of every file under `crates/crpg-cli/src/` and `crates/crpg-cli/tests/` (recursive; `find … -type f`, run at the base commit):

```text
     92 crates/crpg-cli/src/apply.rs
    956 crates/crpg-cli/src/combat_apply.rs
    985 crates/crpg-cli/src/commit.rs
    560 crates/crpg-cli/src/demo.rs
   6290 crates/crpg-cli/src/main.rs
    292 crates/crpg-cli/src/play.rs
    212 crates/crpg-cli/tests/audit_gaps.rs
   1262 crates/crpg-cli/tests/combat_replay.rs
    872 crates/crpg-cli/tests/demo.rs
    519 crates/crpg-cli/tests/explain.rs
    488 crates/crpg-cli/tests/fmt.rs
      1 crates/crpg-cli/tests/inputs/.gitattributes
      0 crates/crpg-cli/tests/inputs/llm-trials-r2/creature.json
     14 crates/crpg-cli/tests/inputs/llm-trials-r2/dialogue.json
      0 crates/crpg-cli/tests/inputs/llm-trials-r2/item.json
      0 crates/crpg-cli/tests/inputs/llm-trials-r2/quest.json
      0 crates/crpg-cli/tests/inputs/llm-trials/creature.json
      0 crates/crpg-cli/tests/inputs/llm-trials/dialogue.json
      0 crates/crpg-cli/tests/inputs/llm-trials/item.json
      0 crates/crpg-cli/tests/inputs/llm-trials/quest.json
    777 crates/crpg-cli/tests/lock.rs
    995 crates/crpg-cli/tests/migrate.rs
    807 crates/crpg-cli/tests/play.rs
    389 crates/crpg-cli/tests/replay.rs
    219 crates/crpg-cli/tests/run.rs
    669 crates/crpg-cli/tests/scaffolding.rs
    778 crates/crpg-cli/tests/srd_replay.rs
    599 crates/crpg-cli/tests/stems_and_props.rs
    842 crates/crpg-cli/tests/validate.rs
```

## 2. What the ADR asks

All quotes below are verbatim from `docs/adr/0039-crpg-range-and-scope.md`; each line is prefixed with its line number.

**Row F0n** (`docs/adr/0039-crpg-range-and-scope.md:1814`):

```text
1814: | F0n | **`crpgc validate` and `play` on the definition** (A3.8, A2.2): `validate` also runs `compile`; the shared walker with A3.1's limits replaces the CLI's; the CLI's walker and `CombatAdapter` spec copy are deleted; `play` documented as a sim demo. AT12b, AT22 (no private walker) | C | `crpg-cli` | 15.4 | F0j-2, F0k |
```

**Acceptance rows** (`docs/adr/0039-crpg-range-and-scope.md:1951`, `:1962`):

```text
1951: | AT12b | `crpgc validate` refuses an unknown operation id and a page that sets a `Graph` variable, at their positions | A3.8, A2.2 | F0n |
1962: | AT22 | The walker's refusal cases pass in `crpg-persist` (test classifier) and in `crpg-testkit` (real classifier); no walker remains in `crpg-godot` or `crpg-cli`; a file of cap + 1 bytes (read no further), cap + 1 entries and a 129-directory chain are each `WalkError::Limit` naming the path | A3.3 | F0k, F0m-1, F0n |
```

**A3.8** (`docs/adr/0039-crpg-range-and-scope.md:1231–1285`):

```text
1231: A3.8 **Validation is the same compile** (F-03; R3 F3, F4). The command is
1232: `crpgc validate` (`crpg-cli/src/main.rs:265`); there is no `crpgc check`,
1233: and none is added.
1234: - **The executable set is data.** `crpg-data` declares, beside
1235:   `page_actions` (`crpg-data/src/ir.rs:279`), which triggers and node kinds
1236:   execute (today `Death`, `QuestStateChange`; `Action`, `Check`, `Wait`) and
1237:   the declared action and check ids. A `crpg-script` test pins the set
1238:   against what the interpreter accepts, so it cannot drift.
1239: - **Operation ids in pages are `compile`'s.** `crpg-data` cannot know the
1240:   built-in operations (they are `crpg-sim`'s). So `crpg_data::validate`
1241:   reports `unknown_action` only for an id that is neither a declared page
1242:   action or check, nor in an engine namespace (A1.2's `crpg-data`
1243:   constant), nor in a namespace a `crpg.actions/1` document declares (F13;
1244:   none before it). Ids in those namespaces are left to `compile`, which
1245:   (F0j-2) checks them against the operation table, and accepts a page call
1246:   to an operation only when the `crpg-script` constant
1247:   `PAGES_CALL_OPERATIONS` is `true`. It is `false` until F0i sets it in its
1248:   own crate, so no step edits two crates.
1249: - **`crpg_data::validate` reads it.** It reports `unsupported_trigger`,
1250:   `unsupported_node`, `unknown_action`, `missing_subject` (a death page with
1251:   no subject) and `mixed_area_encounter` (participants in two areas, which
1252:   the sim refuses at start, `combat.rs:1179`) as positioned errors. These
1253:   are campaigns the host already refuses at open, so no runnable content is
1254:   invalidated.
1255: - **What runs but is ignored is a warning.** One table in `crpg-data`, of
1256:   `(pointer pattern, status, owner row)`, drives a `not_executed` warning
1257:   class for surfaces that are valid and that no run time reads: placement
1258:   overrides other than `/stats/<k>` and `/faction`, dialogue (until F8),
1259:   `World` and `Graph` variable declarations, non-`Int` stat kinds,
1260:   `OnRest` pools (until F0b), `Effect.grants` and tags as rule input,
1261:   `Creature.inventory`, `Item.stats`, placed items and props,
1262:   `Area.neighbours`, `ambience`, `Placement.rotation` and `scale`, asset
1263:   keys, standalone `crpg.graph/1`, `QuestState.on_enter` and `terminal`,
1264:   more than one locale, and `Ruleset.preview` (until F0h). Warnings never
1265:   fail the exit code, so existing campaigns keep passing. When the task
1266:   that wires a surface merges, the manager schedules the one-line
1267:   `crpg-data` change that deletes its row; the wiring task, in another
1268:   crate, never makes it.
1269: - **`compile` adds what needs the whole definition.** `crpgc validate` runs
1270:   A3.1's compile (F0n) with the declared signatures the host uses (built-ins
1271:   and, from F13, `crpg.actions/1`). It refuses an unknown operation id, a
1272:   use of a `World` or `Graph` variable (A2.2), a seat plan that names a
1273:   non-creature placement, and an override `compile` cannot apply.
1274: - The host adds only handler binding, which fails closed (A1.2).
1275: - **The editor** reads the data-side diagnostics directly: they are in
1276:   `crpg_data::validate`, which `crpg-edit` already links. The
1277:   compile-side ones reach it through `crpgc validate` (ADR-0038 W), because
1278:   `crpg-edit` cannot link `crpg-game` (its row is core, data and rules).
1279: 
1280: Tests: AT12a (`crpg_data::validate` refuses each of the five data-side
1281: cases at its position, warns `not_executed` for a placement `/model`
1282: override and a `Graph` declaration, and the `crpg-script` pin test passes);
1283: AT12b (`crpgc validate` refuses an unknown operation id and a page that sets
1284: a `Graph` variable at their positions); AT12c (host start refuses the
1285: AT12a and AT12b campaigns with the same codes).
```

**A2.2** (`docs/adr/0039-crpg-range-and-scope.md:801–823`):

```text
801: A2.2 **Variables by declared scope.** In `VariableScope`
802: (`crpg-data/src/types.rs:233–242`), `Campaign` is campaign scope and `Area`
803: is area scope. `World` and `Graph` declarations stay valid content: they are
804: accepted today (`crpg-data/src/validation.rs:2224`; tests
805: `crpg-data/tests/validation.rs:680`, `introspection.rs:508,525`,
806: `round_trip.rs:87–89`), and refusing them would break released content
807: (spec risk 13; D32c). They have no run-time store and this ADR gives them no
808: meaning beyond their declarations' own documentation. So:
809: - a *declaration* with scope `World` or `Graph` is a `not_executed` warning
810:   (F0q);
811: - a *use* of such a variable (a `var.set` or `var.is` call, a page
812:   reference or an operation argument naming it) is an error at
813:   `crpgc validate` and at `compile` (A3.8);
814: - a contract that gives `World` or `Graph` a store amends this item.
815: 
816: The declared type is checked where the `VarDecl` table is (A3.1, and at run
817: time by `var.set`'s precondition, A1.3 step 4, F4), not by the sim's store,
818: which never resolves authored ids (`crpg-sim/src/continuation.rs:11–12`),
819: and not by the handler body at step 5 (NEW-5). Test (AT12b):
820: `crpgc validate` refuses a page that sets a `Graph` or `World` variable, at
821: its position, and accepts the bare declaration with a warning. Test (AT21):
822: a `var.set` that writes an `Int` to a `Bool` variable is refused at step 4
823: and commits nothing.
```

**A3.3** (`docs/adr/0039-crpg-range-and-scope.md:1059–1100`):

```text
1059: A3.3 **One walker, payload-neutral** (F-04). One campaign-directory walker in
1060: `crpg-persist` reads a directory into the document set, and keeps that
1061: crate's first invariant ("payload-neutral ... no workspace path dependency",
1062: `crates/crpg-persist/AGENTS.md`): it adds **no** `crpg-persist -> crpg-data`
1063: edge.
1064: - Shape: the walker is generic over a classifier the caller passes,
1065:   `FnMut(&str) -> Result<Option<K>, E>` from a logical relative path to a
1066:   key (or "not a document"), and returns `BTreeMap<K, Vec<u8>>` or
1067:   `WalkError<E>`, its own error type: `Io { op, logical }` for file-system
1068:   refusals, `Classify(E)` for the classifier's.
1069: - It keeps today's walk: sorted depth-first pre-order by encoded bytes; the
1070:   first failure in that order wins, file-system and classifier faults
1071:   alike; a link at an unclassified path is ignored
1072:   (`crpg-godot/src/core/authority.rs:272`, `crpg-cli/src/main.rs:1135`).
1073: - Callers pass `crpg-game`'s re-export of `crpg_data::campaign_document_path`
1074:   as the classifier, so `crpg-server` gets no `crpg-data` edge either. Each
1075:   embedding maps `WalkError` to its own codes (the bridge's `CampaignIo` and
1076:   `CampaignInvalid`).
1077: - The fake file system and the shared-refusal test
1078:   (`crpg-godot/src/core/authority/tests.rs:389`) move to `crpg-persist` with a
1079:   test classifier; `crpg-testkit` runs the same cases with the real
1080:   classifier. Both private walkers are deleted (F0m-1, F0n).
1081: - **Limits** (R4 F1). The walker takes a `WalkLimits` value (per-file
1082:   bytes, entries, depth, total bytes) with no unbounded form. Callers pass
1083:   A3.1's `CAMPAIGN_LIMITS` through `crpg-game`'s re-export, as they pass its
1084:   classifier. The walker counts every entry it visits, classified or not,
1085:   checks depth before it descends, and reads each file through `take(cap +
1086:   1)` as `read_capped` does (`crpg-persist/src/file.rs:148`), so a file's
1087:   size comes from what is read, never from metadata. A file past the
1088:   per-file cap, an entry past the count, a directory past the depth and a
1089:   file that takes the running total past the total cap are each one
1090:   `WalkError::Limit { limit, logical }`, naming the limit and the path, in
1091:   walk order like any other failure.
1092: - F0k is the contract that approves the new public items, as the crate's
1093:   `AGENTS.md` requires, and extends `docs/architecture/crpg-persist.md`.
1094: 
1095: Test (AT22): every case of the moved refusal test passes in `crpg-persist`
1096: and in `crpg-testkit`; no walker remains in `crpg-godot` or `crpg-cli`; and
1097: in `crpg-persist` a file of the per-file cap + 1 byte, a tree of the entry
1098: cap + 1 files and a 129-directory chain are each refused with
1099: `WalkError::Limit` naming the path, and the oversize file is read no
1100: further than cap + 1 bytes (a counting reader proves it).
```

**Other ADR lines the row names or depends on:**

```text
949: - the encounter specs and creature records built from placements (today
950:   `SpecParts` in `crpg-godot` and `CombatAdapter` in `crpg-cli`; ADR-0033's
951:   unnumbered hoist), **with placement overrides applied** (R3 F1): a
952:   creature placement's `/stats/<k>` and `/faction` overrides change that
953:   placement's stats and faction wherever the definition turns the placement
954:   into a combatant or a record. `/inventory`, `/model` and item and prop
955:   overrides have no run-time reader yet; they stay valid content and are
956:   `not_executed` warnings (F0q) until F2/F3 and the client's model loading
957:   read them;
1225: - `crpgc play` stays a sim demo, and its docs say so (R1 F9).
1656:   - `crpg-cli` -> `crpg-game` and `crpg-cli` -> `crpg-persist` (F0n);
1657:     `crpg-cli` needs no `crpg-script` edge, because the compile is
1658:     `crpg-game`'s;
```

**Manager edits.** `tasks/T194.md:919–921` (the only `F0n` bullet in the three
manager-edit sections):

```text
919: - **F0n's contract**: AT12b's "page that sets a `Graph` variable" can use
920:   O6's shape; once F4 lands, `var.set` gives the use finding and no unknown
921:   finding.
```

Also `tasks/T194.md:902–904`:

```text
902: - ADR-0039 dated notes: A2.2's "use" is Reading 11's definition until an
903:   expression row extends it; under Decision 1 A, row F0j-2's crate cell
904:   gains "`crpg-data`, `crpg-edit` (the code and its hint)".
```

`tasks/T193.md` manager edits (`tasks/T193.md:1004–1028`) contain no `F0n`
line (search: `grep -n "F0n" tasks/T193.md` returns lines 36, 75, 79, 316, 924,
934, 999, 1000; none is in 1004–1028). Its adjacent `CAMPAIGN_LIMITS` line is
`tasks/T193.md:1024–1026`:

```text
1024: - F0l's contract: `attach` compares digests only and takes presentation from
1025:   the attaching definition (Reading 14); hosts copy `CAMPAIGN_LIMITS` into
1026:   `WalkLimits` (Reading 17); records take a ruleset (Reading 11).
```

`tasks/T183.md`: not found — `grep -n "F0n" tasks/T183.md` returned no lines;
its manager-edit section is `tasks/T183.md:1031–1071`.

## 3. `validate` today

At the base commit `crpgc validate` does **not** call `crpg_game::compile`:
`grep -rn "crpg_game\|crpg-game" crates/crpg-cli/src crates/crpg-cli/tests crates/crpg-cli/Cargo.toml` returns no matches, and
`run_validate` calls `crpg_data::validate_files` (`crates/crpg-cli/src/main.rs:1639–1659`).

**Arguments and parsing.** `parse_args` dispatches `validate` to
`parse_validate` (`crates/crpg-cli/src/main.rs:259–281`, `:265`, `:356–387`).
`parse_validate`:

- accepts exactly one positional `<campaign-root>` and at most one `--json`,
  in either order (`:356–380`); `flag_text` treats a valid-Unicode argument
  starting with `-` as a flag (`:251–254`);
- rejects with `CliError::Usage` (exit 2, stderr `crpgc: <message>\n`, stdout
  empty; `:203–209`, `:234–244`):
  - duplicate `--json`: `--json given more than once` (`:361–365`);
  - any other flag: `unknown flag '{other}'` (`:367–369`);
  - a second positional: `unexpected argument '{arg}'` (`:370–376`);
  - missing root: `crpgc validate <campaign-root> [--json]: missing
    <campaign-root>` (`VALIDATE_USAGE` at `:39`, error at `:381–382`);
- accepts a non-Unicode root as a positional; it is not a usage error and
  reaches the collector as exit-1 `io` (`:351–355`, `:370–379`; tests
  `crates/crpg-cli/src/main.rs:3251–3263`).

**Execution path, step by step** (`run_validate`,
`crates/crpg-cli/src/main.rs:1639–1659`):

1. `collect_campaign_files(root)` (`:1640`; `:1137–1139`) uses the CLI's
   private walker (`collect_campaign_files_with` `:1145–1150` →
   `collect_campaign_files_and_paths_with` `:1156–1200` → `collect_into`
   `:1207–1251` → `collect_file_entry` `:1261–1298` over `RealFs`
   `:1110–1131`). It is read-only and returns a `BTreeMap<SourcePath,
   Vec<u8>>` or one `Diagnostic` (`:1133–1136`, `:1156–1200`). A collection
   failure becomes a one-element diagnostic vector (`:1651`).
2. `validate_with_engine_version(&files, env!("CARGO_PKG_VERSION"))`
   (`:1641`; `:1558–1564`) parses the compile-time package version (`0.1.0`,
   `crates/crpg-cli/Cargo.toml:3`) into the version type inferred by
   `validate_files`; an unparsable version returns exit 1 with
   `crpgc validate: internal engine version failure\n` (`ENGINE_VERSION_FAILURE`
   at `:102`, returned at `:1643–1649`). It calls
   `crpg_data::validate_files(files, &engine)` (`:1563`).
3. `crpg_data::validate_files` (`crates/crpg-data/src/validation.rs:326–334`)
   calls `crpg_data::load_campaign` once (`:330`; `crates/crpg-data/src/loader.rs:363–369`,
   which applies `CAMPAIGN_LIMITS` `crates/crpg-data/src/loader.rs:21–27`):
   - a load error becomes `vec![diagnostic_for_data_error(&error)]`
     (`crates/crpg-data/src/validation.rs:331–333`; conversion table
     `:290–319`, including `DataError::Limit` → `content_limit` at `:309`);
   - success yields `validate(&loaded)` (`:331`), whose findings are sorted by
     `(file, pointer, code, severity, message, suggested_fix)` at
     `crates/crpg-data/src/validation.rs:2328–2350`.
   `validate_files` does **not** call `validate_runnable`
   (`crates/crpg-data/src/validation.rs:326–334`; `validate_runnable` is
   documented separately at `crates/crpg-data/src/runnable.rs:444–452`).
4. Rendering (`crates/crpg-cli/src/main.rs:1653–1658`):
   - **plain**: `plain_outcome` (`:1602–1613`) prints each diagnostic's
     data-owned `Display` plus `\n` on stderr in returned order; stdout empty;
     a clean run prints nothing (`:1600–1601`, test
     `crates/crpg-cli/tests/validate.rs:197–206`). `Diagnostic::Display`
     (`crates/crpg-data/src/validation.rs:262–283`) is
     `{file or <campaign>}{pointer}: {severity}[{code}]: {message}` with
     `; suggested fix: {fix}` when `suggested_fix` is `Some`.
   - **`--json`**: `crpg_data::canonical_json(&diagnostics)`
     (`:1654`; `crates/crpg-data/src/canonical.rs:80`) → `json_outcome`
     (`:1619–1632`): the canonical diagnostic array on stdout, stderr empty;
     clean is exactly `[]\n` (tests
     `crates/crpg-cli/tests/validate.rs:209–240`). A serialization failure is
     exit 1 with `crpgc validate: internal serialization failure\n`
     (`SERIALIZATION_FAILURE` `:106`; pinned at
     `crates/crpg-cli/src/main.rs:3385–3391`). The JSON field shape is
     `crates/crpg-data/src/validation.rs:228–243`: `file`, `pointer`,
     `severity`, `code`, `message`, `suggested_fix`, `deny_unknown_fields`,
     snake_case wire spellings (`:25–158`).
5. **Exit codes**: `exit_for` (`crates/crpg-cli/src/main.rs:1589–1598`)
   returns `1` iff any diagnostic has `Severity::Error`, else `0`; warnings
   print/include and exit 0 (`:1588`, tests `:3376–3383`, plain-warning tests
   `:3346–3374`). Usage is 2 (`:203–209`). Collection I/O, structural load,
   semantic errors, and both internal fixed-text failures are 1
   (`:1643–1652`, `:1626–1630`, `:1573–1585` via `data_outcome`
   `:1765–1772`). Ordering is the collector order (one diagnostic), then the
   load diagnostic (one), then `validate`'s sorted order; the CLI never
   re-sorts (`:1634–1638`; doc invariants `docs/architecture/crpg-cli.md:554–577`).

**Tests and goldens that pin `validate` output:**

- `crates/crpg-cli/tests/validate.rs` (black box, `env!("CARGO_BIN_EXE_crpgc")`
  `:19–29`):
  - usage: `validate_missing_root_is_usage_exit_2` `:162`,
    `validate_duplicate_json_is_usage_exit_2` `:168`,
    `validate_extra_positional_is_usage_exit_2` `:176`,
    `validate_unknown_flag_is_usage_exit_2` `:183`,
    `replay_first_position_flag_is_usage_exit_2` `:191`;
  - clean output: `validate_valid_plain_is_silent_exit_0` `:197`,
    `validate_valid_json_flag_after_root_is_empty_array` `:209`,
    `validate_valid_json_flag_before_root_is_empty_array` `:226`;
  - data-owned output: `broken_plain_prints_fourteen_data_owned_display_lines`
    `:243` (14 lines built from the snapshot) and
    `broken_json_byte_equals_checked_in_snapshot` `:269` (stdout byte-equals
    `crates/crpg-data/tests/snapshots/broken_references.diagnostics.json`,
    helper `:70–75`);
  - structural single-diagnostic cases: `malformed_document…` `:287`,
    `unsupported_schema…` `:313`, `missing_required_file…` `:354`,
    `impossible_engine…` `:381`, `garbage_lock…` `:413`,
    `accepted_family_bad_name_is_invalid_path_not_io` `:438`;
  - I/O and walker output: `missing_root_is_exit_1_not_found` `:472` (exact
    `<campaign>: error[io]: cannot open root <campaign-root>: not_found\n`),
    `file_as_root_is_exit_1_not_a_directory` `:504`,
    `ignored_files_are_never_read` `:520`,
    `symlink_at_document_path_is_exit_1` `:561` (exact
    `cannot classify campaign.json: symlink_at_document_path`),
    `symlink_at_ignored_path_is_ignored` `:595`,
    `non_unicode_root_is_exit_1_io` `:623`,
    `non_unicode_component_is_exit_1_io` `:644` (exact
    `cannot list <campaign-root>: non_unicode_component`),
    `ascii_case_collision_reaches_data_as_layout` `:670`;
  - gate 8: `gate_8_manifest_drives_every_fixture_campaign` `:732–842` reads
    `crates/crpg-data/tests/fixtures/expected.json` (three roots:
    `broken_references`, `migration_v1/campaign`, `one_area_one_creature`;
    `crates/crpg-data/tests/fixtures/expected.json:1–17`), discovers every
    `campaign.json` under `crates/crpg-data/tests/fixtures` (`:698–724`),
    requires exact equality (`:794–797`), and invokes the binary per root
    (`:799–840`) requiring exit 0 + `[]\n` for `clean` and exit 1 + snapshot
    bytes for `diagnostics`.
- `crates/crpg-cli/src/main.rs` unit tests:
  - parser: `validate_root_only_parses` `:3188`,
    `validate_json_flag_before_and_after_root` `:3199`,
    `validate_parser_rejects_bad_syntax_as_usage` `:3215`,
    `validate_missing_root_names_usage` `:3240`,
    `validate_non_unicode_root_parses_for_io` `:3251`/`:3263`;
  - diagnostics/outcomes: `io_kind_maps_distinguished_errors` `:3274`,
    `io_kind_spellings_are_stable` `:3284`,
    `io_diagnostic_shape_is_portable` `:3299`,
    `io_diagnostic_without_logical_uses_campaign_root` `:3318`,
    `exit_for_keeps_warnings_non_fatal` `:3328`,
    `plain_outcome_prints_warnings_in_order_with_exit_0` `:3336`,
    `plain_outcome_mixed_error_and_warning_exits_1_unsorted` `:3358`,
    `json_outcome_keeps_warnings_with_exit_0` `:3376`,
    `json_outcome_serialization_fallback_is_exact` `:3385`,
    `engine_version_seam_rejects_bogus_and_accepts_package` `:3393`;
  - private walker seam `FakeFs`: `:3409–3480`; collector tests
    `collector_walks_sorted_depth_first_pre_order` `:3527`,
    `collector_ignores_non_documents_without_reading` `:3568`,
    `collector_first_failure_in_walk_order_wins` `:3593`,
    `collector_directory_failure_beats_later_file_failure` `:3611`,
    `collector_unreadable_directory_fails_despite_ignored_children` `:3626`,
    `collector_symlink_at_document_path_is_io` `:3642`,
    `collector_symlink_at_ignored_path_is_ignored` `:3662`,
    `collector_other_kind_at_document_path_is_io` `:3673`,
    `collector_missing_root_is_open_root_not_found` `:3685`,
    `collector_symlinked_root_is_refused_without_following` `:3694`,
    `collector_symlinked_root_ancestor_is_refused_without_listing` `:3712`,
    `collector_file_as_root_is_not_a_directory` `:3732`,
    `collector_non_unicode_component_is_list_io` `:3745`/`:3769`,
    `collector_non_unicode_root_is_open_root_io` `:3793`/`:3806`,
    `collector_preserves_classifier_invalid_path` `:3818`,
    `collector_missing_real_root_is_not_found` `:3831`,
    `collector_real_file_as_root_is_not_a_directory` `:3842`.
- Other CLI suites invoke `validate` on temp or checked-in copies and pin
  exact output/exit: `crates/crpg-cli/tests/fmt.rs:420–456`
  (`fmt_broken_fixture_saves_structurally_and_keeps_its_snapshot`,
  `fmt_validate_before_save_is_read_only`), `crates/crpg-cli/tests/migrate.rs:437`,
  `:690–712`, `:907–932` (`replay_and_validate_contracts_are_preserved`),
  `crates/crpg-cli/tests/scaffolding.rs:318–322`, `:372–386`, `:654–668`,
  `crates/crpg-cli/tests/stems_and_props.rs:563–575`.
- `crates/crpg-cli/tests/audit_gaps.rs:152–212` pins the 14
  `broken_references` findings in returned order through `replay --campaign`
  (not through `validate`).
- Data-side pins: `crates/crpg-data/tests/validation.rs:79–95`
  (`broken_fixture_loads_and_matches_checked_in_snapshot`, 14 findings; the
  exact expected tuple list follows), `:184–203` (snapshot and
  `expected.json` exact equality), `crates/crpg-data/tests/seat_plan_keys.rs:1192–1198`
  (`validate_files` byte-equals the snapshot). Golden files:
  `crates/crpg-data/tests/snapshots/broken_references.diagnostics.json` and
  `crates/crpg-data/tests/fixtures/expected.json`.

## 4. `play` today

**Arguments** (`parse_play`, `crates/crpg-cli/src/main.rs:876–963`, dispatched
at `:274`). Grammar `PLAY_USAGE` (`:62–63`): required `--campaign <root>`;
optional `--encounter <ulid>`, `--side <name>`, `--seed N` (default 0), each
at most once, separate-token values, no positionals (`:876–963`). Usage errors
(exit 2 via `CliError::Usage`, `:203–209`) include missing/duplicate/flagless
or flag-shaped values (`:884–955`), malformed `--encounter` ULID
(`--encounter needs a ULID`, `:905–911`), malformed `--seed`
(`--seed needs a number`, `:936–942`), missing campaign
(`missing --campaign; try '{PLAY_USAGE}'`, `:955–956`), unknown flag
(`:944–946`), positional (`:947–952`). Parser tests:
`crates/crpg-cli/src/main.rs:2770–2823`.

**Execution** (`play::run`, `crates/crpg-cli/src/play.rs:47–133`; dispatched
from `crates/crpg-cli/src/main.rs:2711–2722` with
`env!("CARGO_PKG_VERSION")`):

1. Collect the campaign with the CLI walker: `collect_campaign_files`
   (`play.rs:54–57`); error → `io_outcome` (exit 1, one stderr line).
2. Load with `load_for_command(&files, engine_text, ENGINE_FAILURE)`
   (`play.rs:58–61`; `ENGINE_FAILURE` exact bytes `play.rs:29`,
   `crates/crpg-cli/src/main.rs:1912–1923`); load/data errors are exit 1.
3. Require `crpg_data::validate(&loaded)` empty (`play.rs:62–65`); any finding
   (warnings included) renders through `combat_findings_outcome`
   (`crates/crpg-cli/src/main.rs:2600–2610`) in returned order, stderr, exit
   1.
4. Encounter selection (`play.rs:66–77`): `--encounter` must exist as an
   encounter document (`has_encounter` `play.rs:273–278`) else
   `usage("unknown encounter {id}")` exit 2 (`:69`); absent `--encounter`
   picks `first_encounter` in `LoadedCampaign.documents` source-path order
   (`:73`, `:262–270`); none → `failure("campaign has no encounter")` exit 1
   (`:75`).
5. Build presentation `Show::from_loaded(&loaded, Duration::ZERO)`
   (`play.rs:78`; `Show` `crates/crpg-cli/src/demo.rs:251`), wrap the loaded
   campaign in `CombatAdapter::new(loaded)` (`play.rs:79`), create
   `World::new(seed)` (`:80`), and `adapter.start(&mut world, encounter_id)`
   (`:81–83`); a start error is `failure(&message)` (exit 1, stderr
   `crpgc play: {message}\n`, `:285–292`).
6. Choose the player's side (`play.rs:84–99`): `--side` must equal some
   combatant's `show.side(...)`, else `usage("unknown side '{name}'")` exit 2
   (`:85–93`); default is the first combatant's side (`:95–98`); no
   combatants → `failure("encounter has no combatant")` exit 1.
7. Print the header and first observation (`play.rs:100–101`), then loop
   (`:102–132`): if no active combatant, print `show.summary()` and exit 0
   (`:103–106`); missing placement → exit 1 `active combatant is missing`
   (`:107–109`); options come only from `crpg_sim::legal_actions(&world,
   active)` (`:110–113`, error exit 1). On the player side `prompt`
   (`:142–183`) prints round/turn, every combatant's hp, numbered options from
   `legal_actions` in returned order by ability and target name
   (`:143–160`, `:186–203`), and `  q. quit`; reads stdin line by line: `q`,
   EOF or read error → `Prompt::Quit` (`:162–182`), which prints `Quit.\n`
   and exits 0 (`:117–120`); invalid input prints
   `Enter a number from 1 to {n}, or q to quit.\n` and reads again without
   changing the world (`:178–181`). On every other side `npc_action`
   (`:210–228`) returns the first listed `UseAbility` targeting a living
   combatant whose side differs from the actor's, else the first option; none
   → exit 1 `no legal action` (`:123–126`). Each action goes through
   `adapter.perform(&mut world, &chosen)` (`:128`) and `print_applied`
   (`:231–251`) prints `demo`'s blocks; a perform error is exit 1
   (`:130`, `crpg-cli/src/combat_apply.rs:103–134`).

**`CombatAdapter` public surface and data copied into the spec**
(`crates/crpg-cli/src/combat_apply.rs`):

- Free function `pub(crate) fn combat_intents(loaded: LoadedCampaign) ->
  crpg_testkit::ApplyInput` (`:32–35`) wraps a `CombatAdapter` and boxes
  `|world, payload| adapter.apply(world, payload)`.
- `pub(crate) enum Applied { Init, Attack { actor: Ulid, ability: Ulid,
  target: Ulid, target_entity: EntityId, outcome: Option<ActionOutcome> },
  End { actor: Ulid } }` (`:42–63`).
- `pub(crate) struct CombatAdapter` fields (`:66–73`): `loaded:
  LoadedCampaign`, `entities: BTreeMap<Ulid, EntityId>`, `initialized: bool`.
- Methods: `pub(crate) fn new(loaded)` `:77–83`; `pub(crate) fn start(&mut
  self, world: &mut World, encounter: Ulid) -> Result<(), String>` `:91–93`;
  `pub(crate) fn perform(&mut self, world: &mut World, action:
  &crpg_sim::CombatAction) -> Result<Applied, String>` `:103–134`;
  `pub(crate) fn step(&mut self, world: &mut World, payload:
  &serde_json::Value) -> Result<Applied, String>` `:155–208`; private `apply`
  `:145–147`, `placement_of` `:137–142`, `apply_init` `:211–324`,
  `apply_attack` `:328–358`, `apply_end` `:363–375`; free
  `require_end_outcome` `:386–391`, `decode_ulid` `:394–404`.
- Spec construction is in `apply_init` (`:211–324`). It copies from
  `loaded.documents`, all in document (`BTreeMap`) key order where iterated:
  - the encounter whose `id == encounter_id` (`:215–223`);
  - the ruleset whose `id == encounter.ruleset` (`:224–232`);
  - every `Document::Ability` into `abilities: BTreeMap<Ulid, &Ability>`
    (`:233–238`) and requires every `ruleset.abilities` entry present
    (`:239–243`);
  - every `Document::OutcomeTable` into `outcome_tables`
    (`:244–249`);
  - every `Document::Placements` entry into `placements: BTreeMap<Ulid,
    PlacementAndArea<'_>>`, keyed by `placement.id`, with `area: value.area`
    (`:250–263`) — the raw `Placement`; no placement override is applied here
    (`/stats/<k>`, `/faction`, `/inventory`, `/model` are not read; contrast
    `docs/adr/0039-crpg-range-and-scope.md:949–957`);
  - every `Document::Creature` into `creatures` (`:264–269`);
  - every `Document::Effect` into `effects` (`:270–275`);
  - `EncounterSpec { encounter, ruleset, abilities, outcome_tables, placements,
    creatures, effects, hostility: None }` (`:276–285`).
  It calls `crpg_sim::start_encounter(world, &spec)` (`:286`), then binds
  every world combatant to `encounter.participants` positionally, requiring
  equal count and identical placement order (`:287–307`), and requires the
  encounter definition's ability to equal `ruleset.abilities.first()`
  (`:308–321`). It reads no campaign entry, seat plan, faction relation,
  locale, or `Document::Campaign` field.
- Every user of `CombatAdapter`: `crates/crpg-cli/src/combat_apply.rs`
  itself (`combat_intents` `:32–35`, unit tests `:406–956`);
  `crates/crpg-cli/src/demo.rs:30` (import), `:71` (`new`), `:73` (`step`);
  `crates/crpg-cli/src/play.rs:23` (import), `:79` (`new`), `:81` (`start`),
  `:128` (`perform`); and `combat_intents` is called by
  `run_combat_replay_with` at `crates/crpg-cli/src/main.rs:2638`.

**Tests and goldens that pin `play` output:**

- `crates/crpg-cli/tests/play.rs` runs over both checked-in fixtures
  `FIXTURES = ["combat_basic", "combat_srd"]` (`:20–22`, roots from
  `campaigns/fixtures/<slug>` `:38–41`):
  `header_is_the_demo_header` `:456` (play's header block equals `crpgc demo`'s
  output on the same replay, `:457–474`), `prompt_lists_round_health_and_legal_actions_by_name`
  `:479`, `invalid_input_prints_the_range_line_and_changes_nothing` `:531`,
  `last_option_on_every_turn_performs_to_the_end` `:567`,
  `computer_takes_the_first_attack_on_a_living_opponent` `:591`,
  `repeated_first_option_plays_to_the_end` `:616`,
  `q_and_end_of_stdin_quit_cleanly` `:640`,
  `round_and_turn_lines_print_only_on_change` `:669`,
  `same_inputs_are_byte_identical_and_a_seed_can_differ` `:728`,
  `summary_health_matches_the_direct_sim_run` `:750`,
  `usage_errors_exit_2` `:782`.
- Header comparison uses `crates/crpg-testkit/fixtures/combat_basic.replay`
  and `combat_srd.replay` (`crates/crpg-cli/tests/play.rs:43–50`); the direct
  sim route in `tests/play.rs` has its own test-only collector
  (`:220–251`) and `load` (`:253–260`) asserting `validate` empty.
- No stored golden file pins `play` output: `grep -rn "golden"
  crates/crpg-cli/tests/play.rs crates/crpg-cli/src/play.rs` returns no
  matches.
- Parser tests: `crates/crpg-cli/src/main.rs:2770–2823`
  (`play_parser_defaults_and_usage`).
- Indirect pins of the same shared blocks: `crates/crpg-cli/tests/demo.rs`
  uses `Show` and `CombatAdapter` (`:30`, `:71`, `:73`) and pins demo output
  (`:419–789`; native golden `native_combat_golden` `:852–872`); the replay
  goldens for the same fixture content are
  `crates/crpg-testkit/goldens/combat_basic_*.golden` and
  `srd_lite_*.golden`, pinned through `crates/crpg-cli/tests/combat_replay.rs`
  and `srd_replay.rs`.
- `CombatAdapter` unit tests pin its error strings and precedence:
  `crates/crpg-cli/src/combat_apply.rs:406–956` (e.g.
  `decode_precedence_names_first_failure` `:524`,
  `state_and_identity_precedence_with_rollback` `:623`,
  `sim_rejections_preserve_full_state` `:695`,
  `multifault_rows_pin_decode_bind_sim_order` `:727`,
  `end_decode_precedence_names_first_failure` `:785`,
  `end_guards_identity_and_sim_rejections_preserve_full_state` `:859`,
  `accepted_end_advances_without_rng_draw` `:902`,
  `srd_end_decodes_against_srd_content` `:930`).
- Documented play contract (prose, not a test):
  `docs/architecture/crpg-cli.md:438–472`.

## 5. Every other `crpgc` command

`parse_args` (`crates/crpg-cli/src/main.rs:259–281`) recognises eleven
subcommands (`Command` enum `:112–162`; dispatch `:2667–2724`):
`replay`, `validate`, `migrate`, `new`, `schema`, `explain`, `fmt`, `lock`,
`run`, `demo`, `play`. There is no `apply` or `check` subcommand (`:263–280`;
`Command` `:112–162`).

Commands that walk a campaign directory:

- **`validate`**: `parse_validate` `crates/crpg-cli/src/main.rs:356–387` →
  `run_validate` `:1639–1659` → `collect_campaign_files` `:1640` (private
  walker, see §6).
- **`migrate`**: `parse_migrate` `:396–419` → `run_migrate` `:1758–1761` →
  `run_migrate_with` `:1678–1730` → `collect_campaign_files_and_paths_with`
  `:1684` (private walker; returns files plus regular paths for hard-link
  alias checks). No combat spec built.
- **`explain`**: `parse_explain` `:629–663` (root defaults to `.` at
  `:658`) → `run_explain` `:1961–1963` → `run_explain_with` `:1935–1957` →
  `collect_campaign_files_with` `:1936` (private walker). No combat spec.
- **`fmt`**: `parse_fmt` `:666–696` (root defaults to `.` at `:689`) →
  `run_fmt` `:2068–2071` → `run_fmt_with` `:1979–2031` →
  `collect_campaign_files_and_paths_with` `:1986` (private walker; rewrite
  alias check `:2024`). No combat spec.
- **`replay --campaign`**: `parse_replay` `:292–349` → dispatch `:2673–2682`
  → `run_combat_replay` `:2647–2655` → `run_combat_replay_with`
  `:2619–2643` → `collect_campaign_files_with` `:2626` (private walker),
  `crpg_data::validate` `:2634`, then `combat_apply::combat_intents(loaded)`
  `:2638`, which wraps `CombatAdapter` (`crates/crpg-cli/src/combat_apply.rs:32–35`)
  and builds the spec in `apply_init` (`:211–286`).
- **`demo`**: `parse_demo` `:805–874` → `demo::run`
  (`crates/crpg-cli/src/demo.rs:44–103`) → `collect_campaign_files`
  `demo.rs:50` (private walker), `crpg_data::validate` `demo.rs:62`, then
  `CombatAdapter::new(loaded)` `demo.rs:71` and `.step(world, payload)`
  `demo.rs:73` (spec built in `combat_apply.rs:211–286`).
- **`play`**: `parse_play` `:876–963` → `play::run`
  (`crates/crpg-cli/src/play.rs:47–133`) → `collect_campaign_files`
  `play.rs:54`, `CombatAdapter::new` `play.rs:79`, `.start` `play.rs:81`,
  `.perform` `play.rs:128` (spec in `combat_apply.rs:211–286`).

Commands that neither walk a campaign directory nor build a combat spec:

- **`lock`**: `parse_lock` `:698–735` (root defaults to `.` at `:724`) →
  `run_lock` `:2536–2538` → `run_lock_with` `:2412–2535`. It checks the root
  (`check_lock_root` `:2142`) and reads only `campaign.json`,
  `assets/assets.lock`, and the `--catalog` file (`:2397–2412`; comment
  "`load_campaign` is never called" `:2407–2409`); no directory walk, no
  spec.
- **`new`**: `parse_new` `:488–565` → `run_new` `:1795–1879` (fixed scaffold
  bytes).
- **`schema`**: `parse_schema` `:601–627` → `run_schema` `:1881–1905`
  (embedded schema bytes).
- **`run`**: `parse_run` `:748–803` → `run_run` `:2561–2575` (hash-sequence
  harness, no campaign).
- **`replay` without `--campaign`**: `campaign_root: None` dispatch
  `:2673–2679` uses `apply::reference_intents()` (`crates/crpg-cli/src/apply.rs`),
  not a walker or combat spec.

Production combat-spec construction exists only in
`crates/crpg-cli/src/combat_apply.rs:276–285` (`EncounterSpec`; `grep -rn
"EncounterSpec" crates/crpg-cli/src` returns only `combat_apply.rs:24` and
`:276`). Test-only campaign collectors (not production commands) also exist
in `crates/crpg-cli/tests/play.rs:220–251` and
`crates/crpg-cli/tests/demo.rs:138–169`.

## 6. The CLI's private walker and the shared walker

### 6.1 The CLI's private walker (`crates/crpg-cli/src/main.rs`)

Functions and types:

- `enum IoKind` (`:974–984`) with `Display` (`:986–1002`); `io_kind` maps
  `NotFound`/`PermissionDenied`/other to `NotFound`/`PermissionDenied`/
  `IoError` (`:1007–1013`); `io_diagnostic(op, file, logical, kind) -> Diagnostic`
  builds `Diagnostic { file, pointer: "", severity: Error, code: Io, message:
  "cannot {op} {logical}: {kind}", suggested_fix: None }` (`:1022–1031`).
- `enum EntryKind { Directory, File, Symlink, Other }` (`:1037–1042`);
  `entry_kind(&fs::FileType)` checks symlink first (`:1046–1056`).
- `trait WalkFs { fn metadata(&self, path: &Path) -> io::Result<EntryKind>;
  fn read_dir_names(&self, path: &Path) -> io::Result<Vec<OsString>>; fn
  read_file(&self, path: &Path) -> io::Result<Vec<u8>>; }` (`:1062–1066`).
- `check_walk_root_ancestors(&impl WalkFs, root) -> Result<(), Diagnostic>`
  (`:1070–1106`): every lexical ancestor (reversed, empty skipped) must be a
  directory; metadata errors → `io open root <campaign-root> <kind>`; symlink
  → `symlink_at_document_path`; file/other → `not_a_directory`.
- `struct RealFs` (`:1110`); `type CollectedCampaign = (BTreeMap<SourcePath,
  Vec<u8>>, Vec<PathBuf>)` (`:1112`); `impl WalkFs for RealFs` (`:1114–1131`):
  `symlink_metadata`, `fs::read_dir` collecting every name, `fs::read`
  (no size cap).
- `collect_campaign_files(root) -> Result<BTreeMap<SourcePath, Vec<u8>>,
  Diagnostic>` (`:1137–1139`); `collect_campaign_files_with(fs, root)`
  (`:1145–1150`); `collect_campaign_files_and_paths_with(fs, root) ->
  Result<CollectedCampaign, Diagnostic>` (`:1156–1200`): rejects non-Unicode
  root (`:1160–1167`), checks ancestors (`:1168`), checks root metadata
  (`:1169–1195`: error → `open root <kind>`, symlink →
  `symlink_at_document_path`, non-directory → `not_a_directory`), then
  `collect_into(fs, root, "", &mut files, &mut regular_paths)` (`:1198`).
- `collect_into(fs, disk_dir, logical_dir, files, regular_paths) ->
  Result<(), Diagnostic>` (`:1207–1251`): lists names (`:1214–1221`; error →
  `io list <logical or <campaign-root>> <kind>`), sorts by
  `as_encoded_bytes()` (`:1222`), non-Unicode name → `io list
  <campaign-root> non_unicode_component` (`:1224–1231`), forms logical
  `a/b` with `/` (`:1232–1236`), metadata error → `io classify <logical>
  <kind>` (`:1238–1240`), recurses into directories unconditionally without
  classifying them (`:1241–1245`), else `collect_file_entry` (`:1247`).
  No depth, entry-count, per-file, or total-byte limit exists anywhere in
  this walker (`:1207–1251`; `RealFs::read_file` `:1128–1130`).
- `collect_file_entry(fs, disk_path, logical, kind, files, regular_paths) ->
  Result<(), Diagnostic>` (`:1261–1298`): if `File`, pushes `disk_path` to
  `regular_paths` before classification (`:1269–1271`); classifies with
  `crpg_data::campaign_document_path(logical)` (`:1272`), mapping classifier
  errors via `crpg_data::diagnostic_for_data_error` (`:1273`); `Ok(None)`
  returns `Ok(())` (`:1274`); for `File` reads whole file through
  `fs.read_file` and inserts (`:1278–1283`, read error → `io read
  file=Some(path) logical kind`); `Symlink` → `io classify file=Some(path)
  symlink_at_document_path` (`:1285–1289`); `Directory | Other` → `io
  classify file=Some(path) io_error` (`:1291–1296`, Directory unreachable).
  `disk_path(root, logical)` joins `/` components for writers (`:1305–1311`).
- No other walker function exists in `crates/crpg-cli/src` (`grep -n "read_dir\|
  symlink_metadata\|campaign_document_path" crates/crpg-cli/src/*.rs` lists
  only lines in `main.rs` above).

Callers of the private walker: `run_validate` (`:1640`), `run_migrate_with`
(`:1684`), `run_explain_with` (`:1936`), `run_fmt_with` (`:1986`),
`run_combat_replay_with` (`:2626`), `demo::run` (`crates/crpg-cli/src/demo.rs:50`),
`play::run` (`crates/crpg-cli/src/play.rs:54`), and the unit tests
`crates/crpg-cli/src/main.rs:3409–3855` plus `combat_apply.rs` test loaders
`:420`, `:437`.

Black-box tests pinning the private walker: all collector tests listed in §3
(`crates/crpg-cli/src/main.rs:3527–3845`); black-box tests in
`crates/crpg-cli/tests/validate.rs:472–692` and
`crates/crpg-cli/tests/combat_replay.rs:1211`, `:1241`.

### 6.2 The shared walker in `crates/crpg-persist`

Public items (all re-exported at `crates/crpg-persist/src/lib.rs:21–24`),
from `crates/crpg-persist/src/walk.rs`:

- `pub const ROOT_LOGICAL: &str = "<campaign-root>"` (`:16`).
- `pub enum EntryKind { Directory, File, Symlink, Other }` (`:19–29`).
- `pub trait WalkFs { type Reader: std::io::Read; fn metadata(&self,
  path: &Path) -> io::Result<EntryKind>; fn read_dir_names(&self, path:
  &Path, max_names: usize) -> io::Result<Vec<OsString>>; fn open(&self,
  path: &Path) -> io::Result<Self::Reader>; }` (`:32–44`).
- `pub struct RealFs` (`:47`), `impl WalkFs for RealFs` (`:49–68`):
  `symlink_metadata`; `fs::read_dir(path)?.take(max_names)`; `File::open`.
- `pub struct WalkLimits { pub file_bytes: u64, pub entries: usize, pub
  depth: usize, pub total_bytes: u64 }` (`:82–93`); no default/unbounded
  form.
- `pub enum WalkOp { OpenRoot, List, Classify, Read }` (`:97–106`), Display
  `open root`/`list`/`classify`/`read` (`:108–117`).
- `pub enum WalkIoKind { NotFound, PermissionDenied, NotADirectory,
  SymlinkAtDocumentPath, NonUnicodeComponent, NotAFile, Other }` (`:121–138`);
  Display `not_found`/`permission_denied`/`not_a_directory`/
  `symlink_at_document_path`/`non_unicode_component`/`io_error` (NotAFile
  and Other both `io_error`) (`:140–151`).
- `pub enum WalkLimit { FileBytes, Entries, Depth, TotalBytes }` (`:155–164`),
  Display `file_bytes`/`entries`/`depth`/`total_bytes` (`:166–175`).
- `pub enum WalkError<E> { Io { op: WalkOp, logical: String, kind:
  WalkIoKind }, Classify { logical: String, error: E }, Limit { limit:
  WalkLimit, logical: String } }` (`:179–203`).
  `impl<E: Display> Display for WalkError<E>` (`:205–213`):
  `cannot {op} {logical}: {kind}` / `cannot classify {logical}: {error}` /
  `{limit} limit exceeded at {logical}`; `impl std::error::Error` (`:215`).
- Private helpers: `io_kind` (`:217–223`), `io_error` (`:225–231`),
  `dir_logical` (`:233–239`), `check_root_path` (`:241–248`), `check_root`
  (`:250–269`: root Unicode check, ancestors, root), `struct Walker` fields
  (`:271–279`), `Walker::walk_dir` (`:282–332`),
  `Walker::walk_file_entry` (`:334–363`), `Walker::read_file` (`:365–392`).
- `pub fn walk_campaign<F: WalkFs, K: Ord, E>(fs: &F, root: &Path, limits:
  &WalkLimits, classify: impl FnMut(&str) -> Result<Option<K>, E>) ->
  Result<BTreeMap<K, Vec<u8>>, WalkError<E>>` (`:396–403`) and
  `pub fn walk_campaign_with_paths<…>(…) -> Result<(BTreeMap<K, Vec<u8>>,
  Vec<PathBuf>), WalkError<E>>` (`:408–426`).

### 6.3 Behaviour differences (CLI vs shared, with both sides)

| Behaviour | CLI (`crates/crpg-cli/src/main.rs`) | Shared (`crates/crpg-persist/src/walk.rs`) |
|---|---|---|
| Ordering | Names sorted by `as_encoded_bytes()` (`:1222`), depth-first pre-order, directory recursed in place (`:1241–1245`); first failure in walk order wins (`:1135`). | Names sorted by `as_encoded_bytes()` (`:306`), depth-first pre-order (`:325–326`), first failure in walk order (`:287`). Same order. |
| Hidden files | Not filtered: `read_dir_names` returns every name (`:1120–1126`), classifier returns `Ok(None)` for ignored names (`crpg-data/src/validation.rs:344–373`); test `crates/crpg-cli/tests/validate.rs:520–553`. | Not filtered: `read_dir` all names up to `max_names` (`:57–63`), classifier decides (`:343–351`); ignored regular files still recorded in paths (`:340–342`, test `crates/crpg-persist/tests/walk.rs:630`). |
| Symlinks | Never followed (`symlink_metadata` `:1115–1118`); root/ancestor symlink refused (`:1087–1093`, `:1179–1186`); symlink at an ignored path `Ok(None)` → ignored (`:1272–1274`); at a classified path → `Diagnostic` code `Io`, kind `symlink_at_document_path`, `file: Some(path)` (`:1285–1289`). | Never followed (`:52–55`); root/ancestor symlink → `Io { op: OpenRoot, logical: ROOT_LOGICAL, kind: SymlinkAtDocumentPath }` (`:241–268`); ignored path ignored (`:343–351`); classified path → `Io { op: Classify, logical, kind: SymlinkAtDocumentPath }` (`:355–359`) with no `file`/key field. |
| Limits | None: no per-file/entry/depth/total cap; `fs::read` reads the whole file (`:1128–1130`). | Four required `WalkLimits` (`:82–93`): depth checked before listing a directory, names logical = directory path (`:288–293`, root depth 0 `:424`); each directory listed with `remaining + 1` names (`:294–298`), `names.len() > remaining` → `Limit { Entries, logical: directory }` (`:299–304`), budget decremented for every listed name (`:305`); file read via `take(file_bytes + 1)` (`:370–375`), over cap → `Limit { FileBytes, logical: file }` (`:376–381`); running total check after file cap → `Limit { TotalBytes, logical: file }` (`:382–388`). Tests `crates/crpg-persist/tests/walk.rs:662–868`. |
| Error type / text | Returns `crpg_data::Diagnostic` (file optional, pointer empty, severity Error, code `Io` or classifier `invalid_path`), message `cannot <op> <logical>: <kind>` (`:1022–1031`); Display adds file/severity/code brackets (`crpg-data/src/validation.rs:262–283`). Classifier error converted via `diagnostic_for_data_error` (`:1272–1274`). | Returns `WalkError<E>` (`:179–203`); Display is `cannot {op} {logical}: {kind}`, `cannot classify {logical}: {error}`, `{limit} limit exceeded at {logical}` (`:205–213`); caller maps `WalkError` to its own diagnostics/codes (ADR `:1074–1076`; `crates/crpg-persist/AGENTS.md` public surface). No `file` field on `Io` or `Limit`; `logical` carries the path. |
| Classifier | Fixed `crpg_data::campaign_document_path`, error type `DataError` (`:1272–1274`). | Generic `FnMut(&str) -> Result<Option<K>, E>`; error carried as `WalkError::Classify { logical, error: E }` (`:189–195`, `:343–349`). `crpg-testkit/tests/game_definition.rs:41` passes `campaign_document_path`; testkit refusal cases with the real classifier not found (search below). |
| Root / ancestor checks | Non-Unicode root → `open root <campaign-root> non_unicode_component` (`:1160–1167`); ancestors checked `:1070–1105`; root checked `:1169–1195`. | Same checks and kind spellings in `check_root`/`check_root_path` (`:241–269`); tests `crates/crpg-persist/tests/walk.rs:310`. |
| Non-Unicode entry | Always `io list <campaign-root> non_unicode_component` even inside a subdirectory (`:1224–1231`). | Same: always `Io { op: List, logical: ROOT_LOGICAL, kind: NonUnicodeComponent }` (`:308–314`); test `crates/crpg-persist/tests/walk.rs:382`. |
| Other / non-file kind at classified path | `Directory | Other` → `Diagnostic` `Io` kind `io_error`, `file: Some(path)` (`:1291–1296`). | `Other` → `Io { op: Classify, logical, kind: NotAFile }`, Display `io_error` (`:360`, `:148`); `Directory` arm `Ok(())` unreachable (`:361`). |
| Duplicate keys / regular paths | BTreeMap insert later read overwrites earlier (`:1282`); regular file paths pushed before classify (`:1269–1271`); tuple returned by `collect_campaign_files_and_paths_with` (`:1156–1200`). | Same overwrite (`:390`, test `walk.rs:599`); paths pushed before classify (`:340–342`); `walk_campaign_with_paths` returns tuple (`:408–426`), `walk_campaign` drops paths (`:396–403`). |
| Read errors | `io read file=Some(path) logical <kind>` (`:1279–1281`). | `Io { op: Read, logical: file, kind }` (`:366–375`); test `walk.rs:473`, `:1030`. |

Refusal-test status at base: `crates/crpg-persist/tests/walk.rs` covers the
persist half (file cap + 1 `:662`, entries cap + 1 `:686`, depth cap + 1
`:747`, total cap `:788`, display `:870`, real fs `:918`, no-follow `:981`).
AT22's crpg-testkit half with the real classifier was **not found**:
`grep -rn "WalkError\|WalkLimit\|walker" crates/crpg-testkit/tests` returns
only `crates/crpg-testkit/tests/game_definition.rs:3`, `:16`, `:41`, `:132`
(walk/compile, no limit or WalkError assertions). A private Godot walker is
still present at base: `crates/crpg-godot/src/core/authority.rs:191–211`,
`:232`, `:273`, `:308`, `:346`.

## 7. `crpg_game::compile`

**Signature and inputs** (`crates/crpg-game/src/compile.rs:84–88`):

```rust
pub fn compile(
    files: &BTreeMap<SourcePath, Vec<u8>>,
    engine_version: &str,
) -> Result<Compiled, CompileError>
```

Pure, deterministic, no I/O (`crates/crpg-game/src/compile.rs:1`, `:84`;
crate no-I/O rule `crates/crpg-game/AGENTS.md` "No I/O"; `docs/adr/0039-crpg-range-and-scope.md:997–998`).
Stages (`compile.rs:89–188`): 1 parse `engine_version` (`:89–94`); 2
`crpg_data::load_campaign` (`:97`); 3 `crpg_data::validate` then
`crpg_data::validate_runnable` (`:99–107`), returning `Invalid` on any
`Severity::Error`; 4 compile checks: `entry_findings`, `override_findings`,
`page_findings` (`:109–118`), returning `Invalid` when non-empty; 5 build
`campaign_interpreter` with `PageVocabulary::builtin()` (`:120–123`); 6 build
`GameDefinition` and `Compiled { definition, findings }` (`:125–188`).

**Types** (`crates/crpg-game/src/compile.rs:23–82`):

- `pub struct Compiled { pub definition: GameDefinition, pub findings:
  Vec<Diagnostic> }` (`:23–30`); `findings` is "`validate`'s findings, then
  `validate_runnable`'s, each in its own order" (`:28`).
- `pub enum CompileError` (`:32–46`): `EngineVersion { text: String }`,
  `Load(DataError)`, `Invalid(Vec<Diagnostic>)`, `Pages(CampaignPagesError)`.
  `Display` (`:48–72`) prints `engine version {text:?} does not parse`, the
  `DataError` text, `campaign refused: {count} error(s); first: {first error}`
  for `Invalid`, or the `CampaignPagesError` text; `Error::source` (`:74–82`).
- Re-exports from `crpg-data`/`crpg-script` at `crates/crpg-game/src/lib.rs:17–23`:
  `compile, CompileError, Compiled`; `campaign_document_path, CampaignLimits,
  DataError, Diagnostic, DiagnosticCode, Digest, Severity, SourcePath,
  CAMPAIGN_LIMITS`; `CampaignPagesError`. `pub const ENGINE_VERSION:
  &str = env!("CARGO_PKG_VERSION")` (`lib.rs:32`).
- Diagnostics are `crpg_data::Diagnostic` (`crates/crpg-data/src/validation.rs:227–243`):
  `file: Option<SourcePath>`, `pointer: String` (RFC 6901, empty = document
  root), `severity: Severity` (`Error`/`Warning`, `:25–33`), `code:
  DiagnosticCode` (`:35–158`), `message: String`, `suggested_fix:
  Option<String>`; wire names snake_case (`:26–37`, `:162–223`); `Display`
  (`:262–283`).

**How a compile diagnostic is positioned:**

- Stage 3 diagnostics are data-owned and positioned by `crpg-data`
  (`validate` pointers e.g. snapshot `crates/crpg-data/tests/snapshots/broken_references.diagnostics.json:3–8`;
  `validate_runnable` pointers `crates/crpg-data/src/runnable.rs:456–473`,
  `:502`, `:513–531`, `:549`, `:579`, `:614`, `:643`).
- Stage 4 `entry_findings` (`compile.rs:204–254`): `file = manifest path`,
  pointers `/entry/area` (`:218`) and `/entry/spawn` (`:243`), code
  `ForeignReference`, `Severity::Error` (`:216–228`, `:241–251`).
- Stage 4 `override_findings` (`compile.rs:271–378`): `file = placements
  document path`; pointer `/placements/{i}/overrides/{escape_segment(key)}`
  (`:299`, `:356–359`; `escape_segment` escapes `~`→`~0`, `/`→`~1` at
  `:257–267`). P-2 absent stat → `UnknownOverrideField` (`:297–310`); P-3
  unusable value → `InvalidStatValue` (`:354–370`), first ruleset in document
  key order that declares the stat and cannot use the value (`:340–372`).
- Stage 4 `page_findings` (`crates/crpg-game/src/operations.rs:116–221`):
  `file = triggers document path`; call faults at
  `/graphs/{g}/nodes/{j}/body/call/action_id` (`:160–167`), code
  `UnknownAction` for all three `CallFault`s (`:138–167`, judgement
  `:240–262`: `quest.set`/`quest.is` exempt; table id with
  `PAGES_CALL_OPERATIONS == false` → `NotAllowed`; table id in a check step →
  `CheckStep`; id in an engine namespace absent from the table → `Unknown`;
  other ids leave to stage 5); variable-use faults at
  `/graphs/{g}/nodes/{j}/body/call/args/{escape_segment(key)}` (`:194–210`),
  code `UnsupportedVariableScope` (`VARIABLE_USE_CODE` `:224`), scanning
  nested `DataValue::Text` values for names whose first `World`/`Graph`
  declaration exists (`:169–216`, `:265–293`). At base
  `PAGES_CALL_OPERATIONS: bool = false` (`crates/crpg-script/src/pages.rs:32`).

**Ordering:** stage 3 `validate` is sorted by `(file, pointer, code,
severity, message, suggested_fix)` (`crates/crpg-data/src/validation.rs:2328–2350`);
`validate_runnable` sorts the same way (`crates/crpg-data/src/runnable.rs:662–687`,
called at `:442` and `:657`); `compile` appends runnable findings after
validate's (`compile.rs:100–101`) and returns `Invalid(findings)` as is
(`:106`). Stage 4 appends `entry_findings`, then `override_findings` (P-2 all
in document/placement order, then P-3), then `page_findings` (document key
order, graph index, node index, call check first then arguments in `BTreeMap`
order) to those findings (`compile.rs:112–117`; `operations.rs:123–218`);
compile never sorts or drops them (`crates/crpg-game/AGENTS.md` bullet
"Compile reports all findings in stage order and never sorts or drops them").
On success `findings` holds only warnings because stage 3 returns on any error
and all stage 4 findings are `Severity::Error` (`compile.rs:102–118`;
`compile.rs:219`, `:244`, `:300`, `:360`; `operations.rs:163`, `:200`).

**Overlap with diagnostics `validate` already reports itself.** At base,
`crpgc validate` calls `validate_files` → `load_campaign` + `validate` only
(`crates/crpg-cli/src/main.rs:1558–1564`; `crates/crpg-data/src/validation.rs:326–334`)
and does not call `validate_runnable`. Because `compile` stage 3 runs both
`validate` and `validate_runnable` (`compile.rs:100–101`):

- Every `validate` finding is already a `validate` diagnostic (it is literally
  the same call). Codes `validate` emits itself include `ForeignReference`
  (`crates/crpg-data/src/validation.rs:584`, `:1498`, `:1630`),
  `UnknownOverrideField` (`:660`), `InvalidStatValue` (`:1028`, `:1042`,
  `:1056`, `:1070`), `SeatNotCreature` (`:1831`), and the five A3.8 data
  codes (`UnsupportedTrigger` etc. are emitted by `validate_runnable`, not
  `validate`: `crates/crpg-data/src/validation.rs:136–148` are the enum
  variants; emission is `crates/crpg-data/src/runnable.rs:499–589`).
- Not reported by `validate` today, added by stage 3's `validate_runnable`
  (`crates/crpg-data/src/runnable.rs:450–662`): `implicit_seat_plan`
  (Warning, `:454–463`), `missing_seat_plan` (Error, `:464–474`),
  `unsupported_trigger` (Error, `:498–508`), `missing_subject` (Error,
  `:511–537`), `unsupported_node` (Error, `:547–556`), `unknown_action`
  (Error, `:575–588`), `mixed_area_encounter` (Error, `:610–622`),
  `several_start_encounters` (Warning, `:641–648`), and `not_executed`
  warnings from `NOT_EXECUTED` (`:74–310`, applied `:655–657`).
- Not reported by `validate` today, added by stage 4 only after stage 3 is
  clean: entry `ForeignReference` at `/entry/area` and `/entry/spawn`
  (`compile.rs:204–254`); `UnknownOverrideField` for a `/stats/<k>` naming a
  stat absent from the prefab (`compile.rs:280–313`) and `InvalidStatValue`
  for an unusable value (`compile.rs:317–376`); page `UnknownAction` for
  engine-namespace/operation-table call faults (`operations.rs:134–168`); and
  `UnsupportedVariableScope` for a `World`/`Graph` variable named in a page
  call argument (`operations.rs:169–224`). `validate` does not emit
  `UnsupportedVariableScope` (only its enum/as_str entry exists at
  `crates/crpg-data/src/validation.rs:155–157`, `:222`; no push in
  `validation.rs`) and does not emit `UnknownAction` (no push in
  `validation.rs`; emission is runnable `:576–588` and compile
  `operations.rs:160–167`).
- Stage 4 is reached only when stage 3 has no Error (`compile.rs:102–107`), so
  a campaign with any stage 3 error never receives stage 4 diagnostics; a
  clean stage 3 with stage 4 errors returns validate+runnable warnings plus
  stage 4 checks (all Error) in `findings` (`compile.rs:112–118`).
- At base, `crpg-game` tests assert compile's `findings` equal
  `validate` + `validate_runnable` on the `basic` fixture and include
  `implicit_seat_plan` (`crates/crpg-game/tests/compile.rs:122–136`).

## 8. Dependencies

- `crates/crpg-cli/Cargo.toml:7–24` normal dependencies: `crpg-core`
  (`:12`), `crpg-data` (`:17`), `crpg-sim` (`:18`), `crpg-testkit` (`:19`),
  `serde_json` (`:20`), `same-file` (`:24`). It lists **neither**
  `crpg-game` nor `crpg-persist` (`grep -rn "crpg-game\|crpg-persist"
  crates/crpg-cli/Cargo.toml` returns nothing; `grep -rn "crpg_game\|crpg_persist"
  crates/crpg-cli/src crates/crpg-cli/tests` returns nothing). No
  `[dev-dependencies]` or `[build-dependencies]` block exists
  (`crates/crpg-cli/Cargo.toml:1–28`).
- `tools/lint/deps.py:47–75` `ALLOWED` row for `crpg-cli` is
  `"crpg-cli": (None, {"crpg-godot"})` (`tools/lint/deps.py:73`): `None`
  allows every workspace crate except the excluded `crpg-godot`, so both
  `crpg-cli -> crpg-game` and `crpg-cli -> crpg-persist` are already legal
  under the lint (`tools/lint/deps.py:44–46`, `:66–74`). The ADR records the
  two manifest edges as F0n's H-dep ask (`docs/adr/0039-crpg-range-and-scope.md:1655–1658`).
- `crpg-cli` is not in `IO_FREE_CRATES` (`tools/lint/deps.py:86–89`:
  `crpg-core`, `crpg-data`, `crpg-rules`, `crpg-sim`, `crpg-net`,
  `crpg-script`, `crpg-game`) and not in `tools/lint/determinism.py`'s
  `CRATES` (`:69`) or float/f64 tuples (`:71–73`); `crpg-game` is in both
  (`deps.py:86–89`, `determinism.py:69`, `:73`).
- `crates/crpg-cli/AGENTS.md:82–93` documents the allowed dependencies and
  that the ALLOWED table grants everything except `crpg-godot`.

## 9. Content in the tree

No cargo run was made (doc slot); verdicts below come from reading
`compile`'s stages (`crates/crpg-game/src/compile.rs:89–118`), which run
`validate` then `validate_runnable` in stage 3 and refuse on any
`Severity::Error` (`:100–107`).

**Checked-in campaign roots on which the `crpgc validate` command runs in
tests:**

| Campaign directory | Where `crpgc validate` runs on it | What `compile` would do by reading |
|---|---|---|
| `crates/crpg-data/tests/fixtures/one_area_one_creature` | Directly: `crates/crpg-cli/tests/validate.rs:197–240`, `:472–517`, `:623–638`, `crates/crpg-cli/tests/migrate.rs:907–932`; via gate 8 `validate.rs:732–841` (manifest `crates/crpg-data/tests/fixtures/expected.json:12–16` expects `clean`, `[]\n`). | **Refuses** in stage 3: `validate` is empty (`crates/crpg-data/tests/validation.rs:69–74`), but `validate_runnable` reports `unsupported_trigger` (Error) for the `area_enter` trigger (`crates/crpg-data/tests/fixtures/one_area_one_creature/areas/start/triggers.json:7`; check `crates/crpg-data/src/runnable.rs:497–508`) and `missing_seat_plan` (Error) because the campaign has no `players` field (`crates/crpg-data/tests/fixtures/one_area_one_creature/campaign.json:1–16`) and no encounter document exists under the fixture (`find crates/crpg-data/tests/fixtures/one_area_one_creature -name '*encounter*' -o -path '*encounters*'` returned no files); finding `crates/crpg-data/src/runnable.rs:464–474`, seat rule `:381–397`. |
| `crates/crpg-data/tests/fixtures/broken_references` | Directly: `validate.rs:243–284`, gate 8 (`expected.json:2–6`, snapshot); copies in `fmt.rs:426`, `migrate.rs:690–712`. | **Refuses** in stage 3 on `validate`'s 14 Errors (`crates/crpg-data/tests/validation.rs:79–95`; snapshot `crates/crpg-data/tests/snapshots/broken_references.diagnostics.json`); stage 4 is never reached (`compile.rs:102–107`). |
| `crates/crpg-data/tests/fixtures/migration_v1/campaign` | Via gate 8 only (`validate.rs:732–841`; manifest `expected.json:7–11` expects `clean`, `[]\n`). | **Refuses** in stage 3: same `area_enter` trigger (`crates/crpg-data/tests/fixtures/migration_v1/campaign/areas/start/triggers.json:7`) → `unsupported_trigger` (`runnable.rs:497–508`) and no encounter document (`find crates/crpg-data/tests/fixtures/migration_v1/campaign -name '*encounter*' -o -path '*encounters*'` returned no files) / no `players` (`campaign.json:1–16`) → `missing_seat_plan` (`runnable.rs:464–474`). |

**Temp copies and generated roots on which `crpgc validate` runs in tests**
(all copied from the two data fixtures above; read-only originals are never
mutated):

- Copies of `one_area_one_creature`: `crates/crpg-cli/tests/validate.rs:108–112`
  (`copy_fixture`) used at `:288`, `:314`, `:355`, `:382`, `:414`, `:439`,
  `:521`, `:671`; `:647` direct copy; `crates/crpg-cli/tests/fmt.rs:426`,
  `:448`; `crates/crpg-cli/tests/migrate.rs:126–136`, `:799`, `:862`;
  `crates/crpg-cli/tests/scaffolding.rs:293`, `:378`, `:631` (then
  `validate --json` at `:318–322`, `:382–386`, `:662–666`);
  `crates/crpg-cli/tests/stems_and_props.rs:548` (then validate at
  `:565–575`). By reading each copy keeps `areas/start/triggers.json` with
  `area_enter` and has no `encounters/` directory, so `compile` would refuse
  them with the same two stage-3 Errors (`unsupported_trigger`,
  `missing_seat_plan`) unless the test itself replaced/removed triggers or
  added `players`; no such mutation was found in the listed lines.
- Copies of `broken_references`: `crates/crpg-cli/tests/fmt.rs:426`,
  `crates/crpg-cli/tests/migrate.rs:135`, `:690` → `compile` refuses on the
  same 14 stage-3 errors.
- `crates/crpg-data/tests/fixtures/expected.json` is the only checked-in
  manifest of `crpgc validate` roots (`validate.rs:732–841`).

**Checked-in campaigns not passed to `crpgc validate` in tests or CI:**

- `campaigns/fixtures/combat_basic`, `campaigns/fixtures/combat_srd`,
  `campaigns/demo/adventure`, `campaigns/demo/walk`: `crpg-cli` tests load
  and `crpg_data::validate` them directly (`crates/crpg-cli/tests/play.rs:253–260`,
  `crates/crpg-cli/tests/demo.rs:171–181`, `crates/crpg-testkit/tests/combat_replay.rs:233`,
  `crates/crpg-testkit/tests/srd_replay.rs:457`; support loaders
  `crates/crpg-testkit/tests/support/combat.rs:298`, `srd.rs:261`) rather
  than through the `validate` command. `crpg-testkit/tests/game_definition.rs:14–24`,
  `:58–83` walks all four with the shared walker (`:35–42`, `CAMPAIGN_LIMITS`)
  and asserts `compile` succeeds with no Error findings; a `compile` of
  `basic` is asserted to carry warnings including `implicit_seat_plan`
  (`crates/crpg-game/tests/compile.rs:122–136`).
- `crates/crpg-game/tests/fixtures/basic` and `.../pages`: `compile` succeeds
  in crate tests (e.g. `crates/crpg-game/tests/compile.rs:93–136`,
  `:501–559`; `pages` used across `crates/crpg-game/tests/*`; not invoked by
  `crpgc validate`).
- `crates/crpg-godot/tests/fixtures/combat_pages`: `grep -rln "combat_pages"
  crates/crpg-game crates/crpg-testkit crates/crpg-cli` returned no files,
  and no `crpgc validate` test names it; its compile verdict was not
  established.
- `crates/crpg-cli/tests/inputs/llm-trials/*.json` are 0–14-line partial
  documents, not campaign roots (`wc` in §1); never passed to `validate`.
- `tools/agents/authorbench/authorbench_scoring.py:445` runs
  `crpgc validate <campaign_dir> --json` on generated campaign directories;
  the `campaign-extend` starter is `campaigns/fixtures/combat_basic`
  (`tools/agents/authorbench/briefs/campaign-extend/brief.json:4`), which
  compiles clean per `game_definition.rs:58–83`; generated directories are
  not checked in and their compile verdict was not established.
- `.github/workflows/ci.yml` contains no literal `validate`/`crpgc` call
  (`grep -n "validate\|crpgc" .github/workflows/ci.yml` → not found); CI
  runs these tests through `cargo test --workspace --locked`
  (`.github/workflows/ci.yml:184`). It stages `campaigns/fixtures/combat_basic`
  and `campaigns/demo/adventure` for the client artifact
  (`.github/workflows/ci.yml:479–489`), not through `validate`.

## 10. Guards and goldens

Tests and fixtures a change here would trip:

- `crates/crpg-cli/tests/validate.rs`: every test listed in §3; especially
  exact exit/bytes at `:162–240`, `:243–284` (snapshot byte equality),
  `:472–517` (exact I/O lines), `:561–616` (symlinks),
  `:623–663` (non-Unicode), and gate 8 `:732–842` (manifest roots must equal
  discovered roots; `clean` must be exit 0 + `[]\n`; `diagnostics` must equal
  the snapshot). Fixture manifest/golden:
  `crates/crpg-data/tests/fixtures/expected.json:1–17` and
  `crates/crpg-data/tests/snapshots/broken_references.diagnostics.json`.
- `crates/crpg-cli/tests/audit_gaps.rs:152–212`: the 14
  `broken_references` lines pinned verbatim through `replay --campaign`
  (`:184–212`).
- `crates/crpg-cli/tests/fmt.rs:420–456`; `crates/crpg-cli/tests/migrate.rs:437`,
  `:690–712`, `:907–932`; `crates/crpg-cli/tests/scaffolding.rs:300–322`,
  `:372–386`, `:654–668`; `crates/crpg-cli/tests/stems_and_props.rs:548–575`
  (all require `validate --json` to exit 0 with `[]\n` on fixture copies).
- `crates/crpg-cli/src/main.rs` unit tests: parser `:3188–3272`,
  diagnostics/outcomes `:3274–3400`, `FakeFs` and collector seam
  `:3409–3480` and `:3527–3855`, play parser `:2770–2823`.
- `crates/crpg-cli/tests/play.rs`: fixtures `:20–22`; tests `:456`, `:479`,
  `:531`, `:567`, `:591`, `:616`, `:640`, `:669`, `:728`, `:750`, `:782`.
  `crates/crpg-cli/tests/demo.rs`: tests `:419`, `:463`, `:546`, `:577`,
  `:650`, `:705`, `:715`, `:754`, `:789`; native golden helper `:852–872`.
- Replay goldens and tests: `crates/crpg-cli/tests/combat_replay.rs` tests
  `:302`, `:331`, `:367`, `:413`, `:547`, `:600`, `:639`, `:665`, `:691`,
  `:724`, `:755`, `:872`, `:904`, `:1054`, `:1125`, `:1211`, `:1241` (golden
  path helpers `:89–174`); `crates/crpg-cli/tests/srd_replay.rs` tests
  `:287`, `:316`, `:352`, `:398`, `:461`, `:517`, `:549`, `:593`, `:618`,
  `:751` (golden helpers `:91–176`); checked-in goldens
  `crates/crpg-testkit/goldens/combat_basic_rust-1.98.0_x86_64-pc-windows-msvc_test-default.golden`,
  `combat_basic_rust-1.98.0_x86_64-unknown-linux-gnu_test-default.golden`,
  `srd_lite_rust-1.98.0_x86_64-pc-windows-msvc_test-default.golden`,
  `srd_lite_rust-1.98.0_x86_64-unknown-linux-gnu_test-default.golden`,
  `replay_basic_rust-*.golden`; replay fixtures
  `crates/crpg-testkit/fixtures/combat_basic.replay`,
  `combat_srd.replay`, `replay_basic.replay`.
- `crates/crpg-cli/src/combat_apply.rs:406–956`: unit tests pinning adapter
  error strings and precedence (including `srd_end_decodes_against_srd_content`
  `:930`).
- `crates/crpg-data/tests/validation.rs:69–95`, `:184–203`;
  `crates/crpg-data/tests/seat_plan_keys.rs:1188–1198`.
- `crates/crpg-persist/tests/walk.rs`: `:236` regular tree, `:265` order,
  `:310` root refusals, `:382` non-Unicode, `:422` document path kinds,
  `:473` read/list failures, `:538` classifier error, `:559` first failure,
  `:599` duplicate keys, `:630` observed paths, `:662` file cap+1,
  `:686` entry cap+1, `:747` depth cap+1, `:788` total cap, `:834` per-file
  before total, `:847` limit walk order, `:870` pinned Display,
  `:918` real fs, `:981` real fs no-follow, `:1030` mid-file read error.
- `crates/crpg-testkit/tests/game_definition.rs:58–83` (four shipped
  campaigns walk and compile), `:86–106` (compile stability/distinct digests),
  `:132–141` (walker/compile refuse alike);
  `crates/crpg-game/tests/compile.rs:93–136` (`basic_compiles`, findings
  equality and warnings), `:148–383` (digest, engine text, load errors,
  validation errors, entry), `:501–559` (pages), `:636–674` (variables);
  `crates/crpg-game/tests/compile_contract.rs:172–225`, `:369–481`,
  `:482–590`, `:633–709`, `:878–943`; `crates/crpg-game/tests/operations.rs`
  (operation/page/variable cases); `crates/crpg-game/tests/reexports.rs`
  (re-export contract).
- Lints and CI: `tools/lint/deps.py:47–75` (`ALLOWED` row for `crpg-cli`
  `:73`), `:81–89` (`IO_FREE_CRATES`); `tools/lint/test_deps.py:539–569`
  (`TestGameRow` pins `ALLOWED["crpg-game"]` and its exclusions, and checks
  a crate missing from `ALLOWED` fails); `tools/lint/determinism.py:69`,
  `:71–73` (`crpg-cli` not scanned); `.github/workflows/ci.yml:84–86`
  (trusted-lint gate), `:176` (`cargo fmt --all -- --check`), `:181`
  (`cargo clippy --workspace --all-targets --locked -- -D warnings`), `:184`
  (`cargo test --workspace --locked`), `:599` (`deps.py`), `:609`
  (`determinism.py`), `:624` (lint self-tests).
- Crate-root attributes: `crates/crpg-cli/src/main.rs:1` `#![forbid(unsafe_code)]`,
  `:2` `#![warn(missing_docs)]`; `tools/lint/deps.py` enforces the forbid
  attribute on every non-Godot crate root (`crates/crpg-cli/AGENTS.md:36`).
- Prose contracts (guards for documentation changes, not tests):
  `crates/crpg-cli/AGENTS.md:11–23` (thin consumer, exit codes),
  `:47–66` (`demo` viewer, `play` chooser), `:82–93` allowed dependencies,
  `:111–140` traps; `docs/architecture/crpg-cli.md:438–472` (`play` contract),
  `:501–592` (`validate` contract and invariants);
  `crates/crpg-persist/AGENTS.md` public surface and invariant 10
  ("The walker is bounded and follows no links (T192)");
  `docs/architecture/crpg-persist.md:87–124`, `:170–172`.

## 11. Risks

- Compile refuses the two `clean` data fixture roots, so gate 8's `clean`
  expectation and validate's silent/`[]\n` tests would move: fixture
  `area_enter` `crates/crpg-data/tests/fixtures/one_area_one_creature/areas/start/triggers.json:7`,
  `crates/crpg-data/tests/fixtures/migration_v1/campaign/areas/start/triggers.json:7`,
  `crates/crpg-data/src/runnable.rs:464–508`, gate `crates/crpg-cli/tests/validate.rs:732–842`,
  manifest `crates/crpg-data/tests/fixtures/expected.json:7–16`.
- Merging compile findings into `validate` changes the exact
  `broken_references` snapshot bytes because compile adds validate_runnable
  findings after validate's: `crates/crpg-cli/tests/validate.rs:269–284`,
  `crates/crpg-game/src/compile.rs:100–107`, snapshot
  `crates/crpg-data/tests/snapshots/broken_references.diagnostics.json`.
- `validate`'s warnings-only exit policy meets compile's warning findings
  (e.g. `implicit_seat_plan`, `not_executed`), so clean output is no longer
  empty/`[]\n`: `crates/crpg-cli/src/main.rs:1589–1598`,
  `crates/crpg-data/src/runnable.rs:454–474`, `:655–657`,
  `crates/crpg-game/tests/compile.rs:122–136`.
- Fixture-copy tests that expect validate exit 0/clone `one_area_one_creature`
  would refuse under compile because the copy keeps the `area_enter` trigger
  and no encounter: `crates/crpg-cli/tests/scaffolding.rs:318–322`,
  `:382–386`, `:662–666`; `crates/crpg-cli/tests/stems_and_props.rs:565–575`;
  `crates/crpg-cli/tests/fmt.rs:448–455`; `crates/crpg-cli/tests/migrate.rs:911–915`.
- Replacing the walker changes diagnostic construction (`file: Some(path)`
  and `Diagnostic` code/severity/Display for classified symlink/read/other
  vs `WalkError::Io` with `logical` only and a different `Classify` Display):
  `crates/crpg-cli/src/main.rs:1022–1031`, `:1285–1296` vs
  `crates/crpg-persist/src/walk.rs:179–213`, `:355–360`; exact messages pinned
  at `crates/crpg-cli/tests/validate.rs:584–586`, `:633–636`, `:658–660`.
- The shared walker enforces four limits the CLI never had, so large or deep
  inputs previously accepted now fail `WalkError::Limit` before parsing:
  `crates/crpg-persist/src/walk.rs:82–93`, `:288–304`, `:370–388` vs
  `crates/crpg-cli/src/main.rs:1128–1130`; limits constants
  `crates/crpg-data/src/loader.rs:21–27`.
- Deleting `CombatAdapter` touches `demo`, `play` and `replay --campaign`
  (all three call sites, not just `validate`): `crates/crpg-cli/src/demo.rs:30`,
  `:71–73`; `crates/crpg-cli/src/play.rs:79–128`;
  `crates/crpg-cli/src/main.rs:2638`; unit tests pin its strings
  `crates/crpg-cli/src/combat_apply.rs:406–956`.
- The current adapter builds specs from raw placements with `hostility: None`
  and no overrides, while the definition applies overrides and carries
  relations; replay/demo/srd goldens compare against the adapter's specs:
  `crates/crpg-cli/src/combat_apply.rs:250–285`;
  `docs/adr/0039-crpg-range-and-scope.md:949–964`; goldens/tests
  `crates/crpg-cli/tests/combat_replay.rs:302`, `:331`;
  `crates/crpg-cli/tests/srd_replay.rs:287`, `:316`;
  `crates/crpg-cli/tests/demo.rs:789–872`.
- `compile` has error variants with no direct `Diagnostic`
  (`EngineVersion { text }`, `Pages(CampaignPagesError)`, `Load(DataError)`)
  while validate pins fixed engine/serialization failure text and
  data-converted diagnostics: `crates/crpg-game/src/compile.rs:32–46` vs
  `crates/crpg-cli/src/main.rs:102`, `:106`, `:1643–1649`, `:3385–3391`.
- `validate_files` calls `load_campaign` (`crates/crpg-data/src/validation.rs:326–334`)
  and `compile` calls `load_campaign` again in stage 2
  (`crates/crpg-game/src/compile.rs:97`), so a path that calls both loads the
  set twice; `compile` returns a definition and `CompileError`, not a
  diagnostic vector (`compile.rs:32–46`).
- AT22's `crpg-testkit` refusal tests with the real classifier are not found
  at base; only persist's tests cover the limit refusals and testkit has
  `walker_and_compile_refuse_alike`: `crates/crpg-persist/tests/walk.rs:662–868`,
  `crates/crpg-testkit/tests/game_definition.rs:132–141`,
  `docs/adr/0039-crpg-range-and-scope.md:1962`.
- A private walker also remains in `crpg-godot` at base, which AT22 names
  alongside `crpg-cli`: `crates/crpg-godot/src/core/authority.rs:191–211`,
  `:232–263`, `:273–363`; `docs/adr/0039-crpg-range-and-scope.md:1812`,
  `:1962`.
- `crpgc validate`'s documented flow says it calls `validate_files` and owns
  traversal, and `play`'s doc says it uses the private adapter, so the
  existing prose contracts conflict with the F0n row's new definitions until
  amended: `docs/architecture/crpg-cli.md:438–472`, `:501–592`;
  `crates/crpg-cli/AGENTS.md:47–66`; `docs/adr/0039-crpg-range-and-scope.md:1814`.

## Agent log
- 2026-12-25 (UTC) · opencode-go/deepseek-v4.1-flash + T199-facts · Recorded the F0n CLI/definition facts at base `19d65704` for the F0n contract.
