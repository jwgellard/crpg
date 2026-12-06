# R5: is the code shaped for change?

Pass R5 of the [architecture review programme](README.md). It feeds the split
tasks of [finding 3.7](00-external-review-evaluation.md) and the F0 rows of
ADR-0039 section A (read from `task/T170:docs/adr/0039-crpg-range-and-scope.md`;
line numbers cited as "ADR:n" are lines of that file). Checked against the
working tree of branch `mgr/session-126-batch` at `d19d1a0`. Nothing was edited
except this file. R1 and R2 are not repeated; where they cover a point it is
cited and left.

Size estimates use 4 bytes per token. They are estimates, not measurements.

## Verdict

The crate graph is sound and the lints that guard it are strong. The shape
inside four crates is not. Six source files are between 2,400 and 13,300
lines, three of them carry 40-57 % inline tests, and the file that every
remaining F0 row in `crpg-server` must edit (`host.rs`) is one `impl` block of
5,340 lines on a 30-field struct. A cheap model cannot read it whole and a
page-by-page read costs about 134k tokens, so each task that touches it pays
a large fixed price and has a high chance of editing the wrong copy of a
duplicated rule.

Splitting is lower risk than the size suggests, for one reason: Rust lets a
child module see its parent's private items. Keep the structs in the parent
and move `impl` blocks and functions into child files, and no field becomes
`pub(crate)`. The real risks are different and are listed in finding F3: the
repository has hard-coded "read this source file" tests, and a split that
adds files without touching those tests silently narrows what they check.

No finding is critical. Two are high (F1, F3) because they sit on the critical
path of the F0 rows; F2 is high for the same reason in `crpg-sim`.

| # | Severity | Finding |
|---|---|---|
| F1 | high | `host.rs` is 13,256 lines; one `impl Host` is 5,340; F0d is the right fix and needs a better recipe |
| F2 | high | `crpg-sim/src/combat.rs` is 5,612 lines with a 946-line function; no F0 row splits it, and F0a, F0b and F0c all edit it |
| F3 | high | Source-reading tests and a hard-coded file list will silently narrow or break under any split |
| F4 | medium | `crpg-cli/src/main.rs`: 6,288 lines, 57 % tests; F0k and F0n edit it |
| F5 | medium | `crpg-sim/src/history.rs`: 1,060 lines of hand-written visitors; F0b adds a variant |
| F6 | medium | `crpg-server/src/quic.rs`: 4,105 lines; F0h adds a session version here |
| F7 | medium | `crpg-data/src/validation.rs`: 2,616 lines; F2 and R3's follow-ups edit it |
| F8 | medium | The host holds rules decisions: the "real-time fight is running" test exists seven times in the host, once more in sim |
| F9 | medium | Other duplicated logic across crates (nine items beyond R1's) |
| F10 | medium | `crpg-server` tests copy the same fixtures into 24-34 files each |
| F11 | medium | `crpg-server` does three jobs and the Godot library links the QUIC stack; `ALLOWED` rows are looser than the manifests |
| F12 | medium | Per-crate docs are task logs, not maps; one is stale |
| F13 | low | Smaller items: `crpg-cli` links the test harness, protocol-generation file sprawl, real-clock tests |

## 1. Size and responsibility

### 1.1 Every source file over 1,500 lines

Production and test files in `crates/`, from `find crates -name '*.rs' | xargs wc -l`.
Of 475 `.rs` files, 67 are 1,500 lines or more; 9 of those are under `src/`:

| File | Lines | Of which inline tests | Note |
|---|---|---|---|
| `crpg-server/src/host.rs` | 13,256 | 5,802 (`:7454`) | F1 |
| `crpg-cli/src/main.rs` | 6,288 | 3,554 (`:2734`) | F4 |
| `crpg-sim/src/combat.rs` | 5,612 | 775 (`:4837`) | F2 |
| `crpg-server/src/quic.rs` | 4,105 | 1,156 (`:2949`) | F6 |
| `crpg-data/src/validation.rs` | 2,616 | none inline | F7 |
| `crpg-sim/src/history.rs` | 2,490 | none (tests are `history/tests.rs`, 1,080) | F5 |
| `crpg-data/src/combat.rs` | 1,861 | none | wire types for the above |
| `crpg-edit/src/intent/recipes.rs` | 1,822 | none | not examined |
| `crpg-godot/src/core/client_v4/tests.rs` | 1,814 | all | test file |

Another 17 production files are 1,000-1,500 lines (largest: `crpg-net-quic/src/server.rs:1495`,
`queue.rs:1488`, `crpg-sim/src/world.rs:1489`, `crpg-data/src/ui.rs:1456`,
`crpg-godot/src/core/mod.rs:1414`). None is urgent. `crpg-sim/src/world.rs`
will be touched by F0c (campaign scope) and is the next to watch.

58 of the 67 files over 1,500 lines are integration test files. The largest
are `crpg-net/tests/snapshot_transfer.rs` (4,865), `crpg-data/tests/ui_contract.rs`
(4,299), `crpg-net/tests/snapshot_transfer_contract.rs` (3,695),
`crpg-server/tests/host_lane1.rs` (3,592). They are read in parts and are not a
shape problem; they are a fixture-sharing problem (F10).

### 1.2 `crates/crpg-server/src/host.rs` (13,256 lines, about 535 KB)

Map by line range (functions named are the section's anchors):

| Lines | KB | Responsibility |
|---|---|---|
| 1-113 | | module doc, 100 lines of `use` |
| 114-1047 | 31 | constants, public types (`HostConfig`, grants, `HostError` `:613`, `HostSettings`, `AdvanceReport`, `PageRun`), private session types (`Session` `:780`, `Frame` `:869`, `Intent` `:904`), the `Host` struct (`:998`, 30 fields) |
| 1048-1210 | | construction (`new`, `from_history`, `restore`), accessors, `bind_event_pages`, `quest_state` |
| 1212-1540 | 18 | read API: `legal_intents`, `legal_orders`, `approach_orders`, `approach_intents`, `turn_approach` |
| 1565-2060 | 18 | bindings: `bind_peer`, `bind_v3_peer`, `bind_v4_peer`, fact grants, pause rights, `set_grants`, `set_control`, `fence` |
| 2060-3210 | 46 | ingress and admission: `ingest`, `pump`, `decode`, `admit` (`:2269-2637`, 368 lines), `reject`, `cache_hit`, `commit_accepted`, `capture_accepted` (`:2906`, 184 lines), room checks |
| 3210-4092 | 34 | replication: `stage_snapshot`, `plan_stage`/`plan_v3_stage`/`plan_v4_stage`, `plan_page`/`plan_v3_page`/`plan_v4_page`, `decide_v3`, `commit_v3`, `publish_v3` |
| 4093-4210 | | delivery: `take_delivery`, `acknowledge_delivery`, `take_samples` |
| 4211-4735 | 25 | lane 1: `ingest_move` (`:4233`, 178 lines), move windows, slots, receipts, `project_tick_samples` |
| 4737-4900 | | transfer protocol: `ingest_transfer`, cached status |
| 4894-4985 | | capture read and acknowledge |
| 4985-5155 | 20 | trusted operations: `tick`, `host_action`, `request_mode`, `awaiting_orders`, `ai_due` |
| 5155-5345 | | navigation and trusted movement: `bind_nav_mesh`, `place`, `move_to`, `halt`, `host_move` |
| 5345-5483 | | host-record tail: `reserve_host_record`, `complete_host_op`, `finish_host_op` |
| 5479-5887 | 15 | pause, settings, `advance`, `approach_step` (`:5612`), timer, `auto_pause` |
| 5856-5895 | | `save_checkpoint`, `shutdown` |
| 5887-6388 | 19 | reconnect grace and resume: `begin_grace`, `resume_peer` (`:6010-6220`, 210 lines), `plan_resume_snapshot` |
| 6388-7205 | 38 | 45 free functions: frame encoding, `commit_v3_stage`, `pace_session`, grant normalisers, `resolve_action`, `resolve_v3`, code maps, `approachable`, `legal_body`, `involved_entities`, `build_host_record`, `capture_outcome` |
| 7206-7454 | | `PeerView`, `widening_ops` |
| 7454-13256 | 226 | `mod tests`: 102 tests in 19 groups, named by the task that added them (`:7508`, `:7732`, `:7789`, `:8178`, `:8461`, `:9088`, `:9300`, `:9778`, `:10078`, `:10165`, `:10698`, `:11012`, `:11104`, `:11429`, `:11792`, `:12067`, `:12197`, `:12502`, `:13056`) |

`impl Host` runs from `:1048` to `:6388`: 155 methods (76 `pub`, 7 `pub(crate)`,
72 private). The section comments already inside the impl (`:1573`, `:2060`,
`:3593`, `:4093`, `:4211`, `:4894`, `:4985`, `:5155`, `:5479`, `:5887`) are the
author's own seams. There are already two child modules, `host/ai.rs` (495
lines, `impl Host`, `pub(super)` items) and `host/pages.rs` (118), so the
pattern needed is in the crate.

Why it is expensive: the whole file is 134k tokens; the production half is 72k
(289 KB); the test half is 56k. An agent that must edit `admit` (F0e) reads
the 100-line import block, 31 KB of types and then pages through 46 KB to find
the function. After the split below the same task reads about 12k (types) plus
12k (`admission.rs`), a saving of roughly 70 %. Four F0 rows serialise on this
file (F0e, F0f, F0h, F0l; ADR:1137-1144) and each is likely to take two or
three worker sessions, so the plausible saving is 0.5-0.8M tokens across the
programme, before counting avoided mis-edits.

#### Proposed split (behaviour-preserving, ADR row F0d)

Keep in `host.rs`: header, constants, public types, private session types, the
`Host` struct, `new`/`assemble`/`restore` and the accessors (about 1,200
lines). Add child modules, each `impl Host { ... }` or free functions, so
private fields stay private to the crate and visible to children:

| New file | Takes (current lines) | Notes |
|---|---|---|
| `host/read.rs` | 1212-1540 minus approach (legal_intents, legal_orders) | read API, T047a |
| `host/approach.rs` | 1322-1540, `approach_step` 5612-5700, `approachable` 7080 | T166b walking-into-reach in one place; see F8 |
| `host/bindings.rs` | 1565-2060, 6681-6800 (normalisers) | |
| `host/admission.rs` | 2060-2905, 6829-6960 (`resolve_*`) | `admit` stays one function in this task |
| `host/accept.rs` | 2856-3210, 4894-4985, 7142-7206 | commit, capture, room, host records |
| `host/replication.rs` | 3210-4092, 6438-6680 | stage, page, publish v3/v4 |
| `host/delivery.rs` | 4093-4210 | |
| `host/lane1.rs` | 4211-4735 | |
| `host/transfer.rs` | 4737-4900 | |
| `host/ops.rs` | 4985-5155, 5345-5483 | |
| `host/movement.rs` | 5155-5345 | existing `nav.rs` stays |
| `host/pacing.rs` | 5479-5612, 5702-5887 | pause, settings, timer, `advance` |
| `host/reconnect.rs` | 5887-6388 | |
| `host/peer_view.rs` | 7206-7454 | |
| `host/tests/*.rs` | 7454-13256 | one file per existing group (about 19 sections, 5-15 KB each) |

Largest resulting production module: `replication.rs` at about 38 KB (9.5k
tokens). Largest test file: the v3 group at about 50 KB; split by the existing
group comments if smaller is wanted.

What makes it risky, and the mitigation:

- **Private access.** Child modules see the parent's private fields and types,
  so no field changes visibility. A private method called from a sibling
  module must become `pub(super)`; about 70 methods are private, and the
  compiler lists the ones that need it. This is the only edit to moved code.
- **Inline tests read private seams.** The tests build `Session`, call
  private `plan_v4_stage`, `pace_session`, `cache_insert` (for example
  `session_evidence` `:7588`, `outbox_bound_is_exact` `:8717`). They cannot
  move to `tests/`. They move to `host/tests.rs` (or `host/tests/<group>.rs`)
  as child modules with `use super::*;`, which keeps private access and needs
  no body edit. Test names change path (`host::tests::x` becomes
  `host::tests::group::x`); compare by leaf name.
- **`include_str!` paths.** `host.rs:7550` and `:7795` read
  `../tests/fixtures/three_combatants.json` relative to `src/host.rs`; a test
  moved to `src/host/tests/v3.rs` needs `../../../tests/...`. A compile error,
  not a silent one. `host/ai.rs:303` shows the shape.
- **Hard-coded source lists.** See F3.
- **Public surface.** `crpg-server/AGENTS.md:15-30` says changing any public
  type, field, signature or `Display` text needs an ADR. Moving types out of
  `host.rs` is allowed only with `pub use` in `host.rs`; the plan above moves
  no public type. `HostError`'s `Display` ends in the literal "at
  host/admission" (`:714`) and `crpg-godot` tests assert it
  (`crpg-godot/src/core/authority/v4/tests.rs:856`, `:1011`, `:1193`);
  naming a module `admission` is therefore fine and a coincidence, but the
  string must not be edited.
- **Goldens.** None depends on module paths. The only golden families are the
  sim history/movement/surface goldens (`crpg-sim/tests/goldens/*`, one file
  per target) and the testkit replay goldens
  (`crpg-testkit/goldens/*`, named by rustc version and target). They hash
  world state and replay bytes; `type_name`, `module_path!` and `file!` appear
  in no hashing code (grep over `crates/`, `crpg-godot` excluded). A
  move-only split cannot change a golden, and the task should state "no file
  under a `goldens` directory in the diff".

How to keep it one task in one crate, reviewable, with no golden change:
cut it in two tasks, both `crpg-server` only.

1. **F0d-1 (tests and types out):** move `mod tests` to `host/tests/` as child
   modules, and move `PeerView` and the free functions. This is 5,800 lines of
   pure move with no `pub(super)` edits except for free functions, and removes
   44 % of the file. Reviewer check: leaf-name list of tests (`cargo test -p
   crpg-server -- --list`) equal before and after; `git diff --color-moved`
   shows no un-moved line apart from `use` and `mod`.
2. **F0d-2 (impl blocks by area):** move the `impl Host` sections into the
   child files above. Reviewer check as above plus: every changed line outside
   `use`/`mod`/`pub(super)` is a moved line (a 20-line script that compares the
   sorted multiset of non-blank lines before and after is enough, and needs no
   dependency); `cargo check --workspace --all-targets` passes with zero edits
   outside `crates/crpg-server/` and the docs.

### 1.3 `crates/crpg-sim/src/combat.rs` (5,612 lines, 217 KB production)

| Lines | Responsibility |
|---|---|
| 1-120 | doc, imports, `EncounterMode`, `EncounterClock`, `StandingOrder` |
| 121-365 | `IntFormula`, `DerivedStat`, `Combatant` (`:207`, private fields), `Side`, `side_of`, `opposed`, `fight_is_live` |
| 366-935 | definitions: `AbilityDefinition`, `EffectDefinition`, `CombatDefinition`, `EngageRule`, and hand-written `Serialize`/`Deserialize` that keep legacy shapes byte-identical (`:641-935`) |
| 977-1380 | `CombatState`, `EncounterSpec`, `CombatAction` (`:1069`), `ActionOutcome`, `CombatError` (`:1119`) and its `Display` |
| 1438-1583 | wire-to-runtime conversion (`map_outcome`, `convert_refresh`, `read_creature_stats`, `map_policy`) |
| 1583-2597 | `start_encounter*`: the function `start_encounter_with_members_tracked` runs from `:1654` to `:2597`, **943 lines in one function** |
| 2600-3018 | join and leave (`enter_combatant`, `exit_record`, `join_encounter`, `leave_encounter`) |
| 3019-3396 | ability and pool helpers, formula conversion, modifier folds and `view_modifiers` (`:3276`) |
| 3396-3970 | `action_plan` (`:3396`, 220 lines), `validate_action`, `admit` (`:3635`, 182 lines), `legal_actions` |
| 3967-4308 | `perform_action`, `resolve_use`, damage, costs, effects |
| 4308-4837 | round and turn rollover, mode switch, `clock_stage`, `execution_stage`, `end_encounter` |
| 4837-5612 | four inline test modules (775 lines) and a `#[path]` include of `tests/support/mod.rs` |

Proposed layout: `combat/mod.rs` keeps the types with private fields
(`Combatant`, `CombatState`, `EncounterSpec`) and `pub use` of everything now
public; children `definition.rs`, `error.rs`, `convert.rs`, `start.rs`,
`entry.rs` (join/leave), `view.rs`, `plan.rs` (plan, admit, legal actions),
`resolve.rs`, `rounds.rs`, `tests.rs`. External paths do not change: no crate
names `crpg_sim::combat::...` (grep), everything goes through the re-exports in
`lib.rs:38`; 34 `pub(crate)` items stay. A second task, after the file split,
breaks the 943-line function into named stages (spawn/enter, check, build
block, schedule, publish); that is not a pure move and the replay goldens are
its guard. The `#[path = "../tests/support/mod.rs"]` include (`:4838`) and the
comment at `lib.rs:17` change to `../../tests/support/mod.rs`.

This matters for the F0 rows: F0a extracts the rules view from the combat
plan (`:3396`, `:3276`), F0b adds the operation path and its combat adapter
beside `perform_action`, and F0c moves quest progress. All three read the same
5,600-line file. ADR-0039 has no row for this; add one (see section 6).

### 1.4 `crates/crpg-cli/src/main.rs` (6,288 lines)

| Lines | Responsibility |
|---|---|
| 1-110 | imports, usage strings, error texts |
| 112-970 | `Command`, 13 `parse_*` functions (argument parsing, about 860 lines) |
| 972-1395 | file system layer: `WalkFs` (`:1060`), `RealFs`, `collect_campaign_files*` (`:1135`), `RewriteFs`, `RewriteHandle` |
| 1395-2540 | command bodies: `execute_rewrites`, `run_validate`, `run_migrate_with`, `run_new`, `run_schema`, `run_explain_with`, `run_fmt_with`, `run_lock_with` (path-safety checks `:2080-2410`) |
| 2540-2734 | `run_run`, replay, dispatch `run`, `main` (`:2724`) |
| 2734-6288 | inline tests, 3,554 lines |

Production is 2,734 lines; the inline tests are 57 % of the file. Proposed:
`cli/args.rs` (parsing), `cli/fs.rs` (walk and rewrite traits), one file per
command family (`validate.rs`, `migrate.rs`, `scaffold.rs` for new/schema,
`fmt.rs`, `lock.rs`), `main.rs` as dispatch only, tests beside their code. The
crate already has `apply.rs`, `combat_apply.rs`, `commit.rs`, `demo.rs`,
`play.rs`, so a module-per-command layout is its own direction. Binary crate:
`deps.py` checks `src/main.rs` for `forbid(unsafe_code)` (`deps.py:282`), still
present after the split. F0k (walker to `crpg-persist`) and F0n (`check`/`play`
on the definition) both delete or rewrite large parts of this file (R1 F8 and
`:1135`, `:1068-1303`); doing the split first turns that into deleting one
file.

### 1.5 `crates/crpg-server/src/quic.rs` (4,105 lines)

| Lines | Responsibility |
|---|---|
| 78-830 | public report, trace, decision and error types (`QuicPumpReport` `:126`, `Rejection` `:306`, `HostCall` `:472`, `Lane1Call`, `ResumeOutcome`, `QuicHostError`) |
| 835-956 | private connection records, `poisons`, `resume_proof`, `QuicHost` |
| 957-2936 | one `impl QuicHost` of 1,980 lines: start (`:968`), pump phases (`:1033-1233`), `on_resume` (`:1259`, 150 lines), `on_hello` (`:1417`, 260 lines), `drain_bound` and `drain_lane1` (`:1694-1958`), `deliver` and `deliver_lane1` (`:2082-2346`), fencing, invitation management (`:2485-2700`), pass-through wrappers (`tick`, `advance`, `drive_ai`, `pause`, `:2709-2776`), `shutdown` (`:2836`) |
| 2949-4105 | inline tests, 1,156 lines (these use `Instant` and threads) |

Split: `quic/types.rs` (reports and traces), `quic/hello.rs` (hello, resume,
credential), `quic/drain.rs`, `quic/deliver.rs`, `quic/invitations.rs`,
`quic/tests.rs`. Same method as host. F0h adds v5 session binding here and
F13 adds registration; both want `hello.rs` separate. Hazard: the fence test
(F3) names `quic.rs` and relies on its test module being cut.

### 1.6 `crates/crpg-sim/src/history.rs` (2,490 lines)

| Lines | Responsibility |
|---|---|
| 90-360 | `HistoryEvent` (`:90`), `HistoryEnvelope`, `HistoryError` |
| 359-470 | `Journal` |
| 471-1280 | `impl HistoryWorld`, 810 lines |
| 1297-1427 | `history_hash`, translators, outcome text |
| 1427-2490 | **1,060 lines of hand-written `Deserialize` visitors**: one `*Fields` plus one `*Visitor` per event (`ActionResolvedFields` `:1497`, `TurnStartedFields` `:1675`, `EncounterEndedFields`, `RoundStartedFields`, `ModeChangedFields`, `OrderEndedFields`, `MovedFields` `:2023`), the payload visitor (`:2100`), the `HistoryWorld` wrapper visitor (`:2228-2490`) |

Each new event variant costs one more field struct and visitor (about 60
lines each). F0b adds `HistoryEvent::Operation` (ADR:1134). Split into
`history/event.rs`, `history/journal.rs`, `history/world.rs`, `history/de.rs`
(everything from `:1427`), keeping `Journal` and `HistoryWorld` with private
fields in the parent. `history/tests.rs` (1,080 lines) already exists as a child
file. Hazard: the T8 guard in `history/tests.rs:1046` reads `../history.rs` and
asserts exactly three `serde_json::to_` sites in `envelope_len`,
`history_hash` and `visit_seq`; `visit_seq` would move to `de.rs` (F3).

### 1.7 `crates/crpg-data/src/validation.rs` (2,616 lines)

| Lines | Responsibility |
|---|---|
| 28-330 | `Severity`, `DiagnosticCode` (about 90 variants, `:38-131`), `Diagnostic`, `validate_files` (`:282`) |
| 334-560 | name helpers, `Tables`, `check_ref` |
| 564-1049 | var, override and combat walkers (`walk_combat` `:681`, 370 lines) |
| 1049-1706 | ruleset UI walk (`UiWalk` `:1159`, about 510 lines) |
| 1706-2207 | `validate()`, **501 lines in one function** |
| 2207-2616 | event graph, quest and dialogue walkers |

No inline tests; the tests are in `crpg-data/tests/` against the public API, so
the split is the lowest risk of the six: `validation/{diagnostic,combat,ui,
events,campaign}.rs`. `DiagnosticCode` is the shared hot spot (every new check
adds a variant); R3's recommended `override_not_applied` warning and F2's
families will all edit it.

## 2. Ownership and seams

Cross-checked against R1 (host builds the game three ways, AI decided in the
client crate, spec glue duplicated) and R2 (`Intent` evidence is
`&CombatAction`, closed verbs). Not repeated. New points:

**2.1 The host re-implements "is a real-time fight running" and "who is due".**
The test `combat.mode == RealTime && clock.elapsed < RT_CLOCK_MAX && fight_is_live`
(or its negation) appears at `host.rs:1273`, `:1342`, `:2385`, `:5102`, `:5137`,
`:5627` and `host/ai.rs:145`, seven copies. The sim has the same predicate once,
private: `combat.rs:4630` `rt_running`. The "due" filter is written twice with
different arithmetic: sim `execution_stage` uses
`u64::try_from(key.0).map_or(true, |k| k <= elapsed)` (`combat.rs:4704`), the
host uses `i64::from(key.0) <= clock.elapsed as i64` (`host.rs:5108`, `:5144`).
They agree today; they are separate code that must be kept equal by hand, and
F0b will touch both ends. Recommendation: one pub function in `crpg-sim`
(`rt_fight_running(world)`, `due_actors(world)`), with a test that it matches
`execution_stage`'s behaviour; the host calls it. Severity medium.

**2.2 Approach policy (T166b) lives in the host.** "An out-of-range strike
becomes a walk, then the strike" is decided by `approachable` (`host.rs:7080`),
`turn_approach` (`:1489`), `approach_orders` and `approach_intents`
(`:1322-1489`), the branch inside `admit` (`:2370-2450`) and `approach_step`
(`:5612-5700`, which also encodes the drop rules: fight over, actor dead,
peer lost, order replaced). About 600 lines. The destination comes from
`crpg_ai::approach_destination`, so the AI crate already owns half; the host
owns the state machine. This is rules policy in the orchestration crate. It
should be a pure planning function in `crpg-ai` or `crpg-sim` returning "drop,
halt-and-order, or walk to X", with the host doing only `halt`, `move_to` and
`host_action`. Severity medium; do after F0d (the code is then one file,
`host/approach.rs`).

**2.3 Fight-mode choice.** `advance` picks turn-based or real-time on
`engagement_due` from `HostSettings` (`:5585-5593`) and holds an `engaged`
latch that is neither saved nor hashed (`:1030-1033`). That is a host policy
by ADR-0029, so it is not a defect; recorded because A2 wants every
authoritative field scoped (A2.6) and this latch changes AI behaviour
(`ai_due` `:5137` reads it) after a restore. Note for F0f; severity low.

**2.4 `involved_entities` (`:7118`).** Disclosure is decided from the action
shape, not from the journaled range; this is R2 F7 and F0e's job.

**2.5 `crpg-godot`.** Content compilation and AI construction in the client
crate are R1 F1-F4 and F8; F0l and F0m cover them. Nothing new found.

## 3. Crate graph

### 3.1 Shape against ADR-0039

The graph in `tools/lint/deps.py:ALLOWED` (`:46-70`) fits the direction:
- `crpg-game` (A3.2) may depend on core, data, rules, sim, script. All of
  those exist and all are IO-free (script has no I/O dependency; its
  Cargo.toml lists core, data, sim). No cycle: script depends on sim, sim
  on rules and data.
- The operation registry in `crpg-sim` (A1.1) is reachable by `crpg-script`
  (row allows sim), `crpg-net` (row allows sim; the manifest uses only core,
  sim is a dev-dependency), `crpg-server` and `crpg-ai`. The `crpg-edit` row
  allows only core, data and rules, so the editor cannot read the registry
  (R2 F10); the ADR's answer is declared signatures as data, which is
  consistent.
- `crpg-persist` is the right home for the walker (F0k): its row allows core,
  data and sim, its manifest has only `blake3` and `zstd`.

### 3.2 Findings

- **The `ALLOWED` rows for the four largest crates are open.** `crpg-server`,
  `crpg-cli`, `crpg-godot`, `crpg-testkit` have `None` (anything except the
  listed exclusions; `deps.py:62-71`). The lint therefore cannot catch
  `crpg-server -> crpg-cli`-shaped edges or a new server edge to
  `crpg-persist`-like crates beyond the two exclusions. The crate that will
  take most of F0 should have an explicit row.
- **Rows are looser than manifests.** `crpg-ai` row lists rules, the manifest
  uses core, sim, nav only. `crpg-persist` row lists data and sim, manifest
  uses neither. `crpg-net` row lists data and sim, the manifest's normal
  dependency is core alone (data and sim are dev-dependencies). A loose row
  is a permission nobody uses; tightening them to the real set keeps the lint
  a description of the graph. Low, doc-and-lint task (belongs to R7's area).
- **`crpg-server` does three jobs.** (1) The host: `host.rs`, `host_v3`,
  `host_v4`, `nav`, `capture`, `checkpoint`, `save` (about 15,000 lines).
  (2) The QUIC adapter and dedicated run loop: `quic.rs`, `run.rs`
  (1,222), `runner.rs` (242) (about 5,500 lines; `run.rs:27` imports `quic`).
  (3) The dedicated binary `main.rs` (907). Nothing in job (1) imports job (2)
  (grep: `host*`, `checkpoint`, `capture`, `save` have no `quic` or `run`
  import); the dependency is one-way, so the split is possible.
  `crpg-godot` depends on `crpg-server` (`crates/crpg-godot/Cargo.toml`), and
  `crpg-server` depends on `crpg-net-quic` unconditionally, so the Godot
  library links tokio, quinn and rustls although the embedded host only uses
  `host`, `run` and `runner` (grep of `crpg_server::` in `crpg-godot/src`).
  Two ways to cut it, neither urgent: a Cargo feature `quic` on the existing
  crate (no new dependency, `crpg-godot` takes `default-features = false`);
  or a `crpg-host` crate holding job (1), with `crpg-server` keeping (2) and
  (3). The feature is cheaper; the crate is cleaner and gives
  "one task = one crate" its natural boundary, since F0e, F0f and F0h would
  edit only `crpg-host`. Decide after F0l (ADR:1144), which lifts `serve`
  into the library and changes what the binary owns. Medium.
- **`crpg-cli` has a normal dependency on `crpg-testkit`**
  (`crates/crpg-cli/Cargo.toml`, `[dependencies]`; used by `main.rs:2560`,
  `demo.rs:62`, `apply.rs:14`). `crpgc replay`, `run` and `demo` call the
  test harness. Permitted by the `ALLOWED` table and by the AGENTS.md rule, but
  the product binary links the harness. Low.

### 3.3 Duplicated logic across crates (beyond R1's walker and spec assembly)

Found by listing top-level function names that occur in two or more crates and
reading the pairs.

| Item | Copies | Risk |
|---|---|---|
| `ceil_sqrt`, `seg_len` (integer distance, ADR-0036 U4) | `crpg-nav/src/geom.rs:6`, `:15`; `crpg-sim/src/movement.rs:301`, `:310` (operand order differs; same result through `unsigned_abs`) | A movement-budget rule held twice; the two crates cannot share (`crpg-sim` does not depend on `crpg-nav`) except through `crpg-core`. `crpg-ai/AGENTS.md` says "never a local distance formula", and it is two crates that hold one. Medium |
| `measure_of` (the encounter's distance measure) | `crpg-ai/src/route.rs:63`, `crpg-server/src/nav.rs:84` | Byte-identical logic over `World`; belongs on `World` or in `crpg-sim` |
| `valid_outcome` (outcome-text grammar `custom:N`) | `crpg-net/src/codec_v2.rs:178`, `crpg-server/src/capture.rs:238` | One wire grammar (four fixed words, or `custom:N` with N up to 255 and no leading zero) written twice, by the codec and by the host; the two bodies are shaped differently and must be kept equal by hand |
| `pool_balance` | `crpg-sim/src/combat.rs:3038`, `crpg-ai/src/mvp.rs:320` | AI re-reads sim state through accessors; low |
| `port_allowed` | `crpg-data/src/validation.rs:412`, `crpg-script/src/interpreter.rs:552` | Check-time and run-time rules for which port a node may leave by differ (data allows `Condition`/`Branch` ports, script allows `Check`/`Action`/`Wait`); that is legitimate for now and will diverge when F0n lands "unexecutable nodes refused at check time" |
| `escape_segment` (JSON pointer escape) | `crpg-data/src/inventory.rs:120`, `crpg-edit/src/document.rs:202`, `crpg-rules/src/modifier.rs:29` | Three copies of a two-line function; low |
| `ruleset_abilities` | `crpg-edit/src/intent/recipes.rs:1430`, `crpg-godot/src/core/authority.rs:678` | Different return types; low |
| `first_encounter` | `crpg-cli/src/play.rs`, `crpg-godot/src/core/authority.rs:690` | Part of R1 F8; goes with F0j |
| `main`-level `parse_args` | `crpg-cli`, `crpg-server/src/main.rs` | Two hand-written argument parsers; low |

Not duplicated, checked: the fence/transfer/resume protocol logic is in
`crpg-net` once; hashing is `blake3` in three crates but through one call
shape each.

## 4. Tests

- **Layout.** Inline `#[cfg(test)]` carries 133 tests in `crpg-server` (102 in
  `host.rs`), 167 in `crpg-godot`, 142 in `crpg-cli`, 48 in `crpg-sim`. The rest
  of the workspace puts tests under `tests/` (about 4,000 `#[test]` there).
  Test lines outnumber production lines in every crate except `crpg-godot`,
  `crpg-core` and `crpg-ai`: `crpg-net` 68k test lines to 14.8k; `crpg-data` 32k to 13k;
  `crpg-sim` 51k to 14.5k; `crpg-server` 65.6k to 23k. Most files exist in
  pairs, `foo.rs` and `foo_contract.rs` (the two-keys policy). That is a
  deliberate cost; it doubles the fixture code (F10).
- **Inline tests that must stay inline** (host, quic, combat): they call
  private functions and build private structs. The host's inline tests are
  named by mutation round (`T141c fix round: review survivors (private-field
  cases)` `:9088`, `T037b fix round 3b` `:11104`), so they exist because a
  mutant survived a public-API test; moving them to `tests/` would drop them.
  They move to child test modules instead (section 1.2).
- **Goldens.** Sim: five families, one file per target
  (`crpg-sim/tests/goldens/{history_v1,history_v2,history_v3,movement_v1,surface_v1}.*.txt`,
  Windows and Linux). Testkit: three, named by rustc version and target
  (`crpg-testkit/goldens/*_rust-1.98.0_*`). The generators are
  `crpg-sim/examples/generate_*_golden.rs`. They hash behaviour. They block no
  refactor that does not change behaviour; they are the guard for the
  non-mechanical ones (the 943-line function, F8). The per-target rule means a
  Windows-only run cannot confirm the Linux file; CI runs both
  (`.github/workflows/ci.yml:105`), so a split task must wait for the Linux job.
- **Slow or flaky.** I did not run the suite and have no timings. Static
  indicators only: 17 `thread::sleep` calls in tests, mostly 1-20 ms polls
  (`crpg-server/tests/dedicated_smoke.rs:220`, `run_dedicated.rs:476`,
  `server_binary.rs:269`) and some fixed waits (`server_binary.rs:736`, 300
  ms; `crpg-net-quic/tests/movement.rs:1721`, 200 ms; `:2014`, 300 ms). The
  QUIC tests use real loopback UDP and real clocks (`crpg-net-quic/tests/*`,
  `crpg-server/tests/host_quic*.rs`). No `#[ignore]`. Each of `crpg-server`'s
  44 and `crpg-sim`'s 57 integration test files links as its own binary;
  `crpg-server` links the whole host plus the QUIC stack 44 times, which is the
  likely cause of any slow test cycle. A feature or crate split (3.2) would
  reduce it. Not measured.
- **What blocks a safe split.** Nothing is blocking once F3 is handled first.
  The golden hashes, the public-API paths and the existing test names are all
  stable under a move.

### F3. Source-reading tests and a hard-coded file list (high)

A split that adds source files must update these in the same task, and
"do not weaken or delete an existing test" means the task contract has to
authorise the edit explicitly.

- `crpg-server/tests/run_source_rules.rs:14-24` lists eleven files by name via
  `include_str!`. The fence forbids `Instant`, `SystemTime`, `thread::`,
  `sleep`, `recv_timeout`, `UdpSocket`, `TcpListener` outside `runner.rs`. A new
  `host/replication.rs` is **not in the list and is not scanned**; so splitting
  `host.rs` without editing the test removes the fence from most of the host
  without any failure. Today `host/ai.rs` (495 lines) is already outside the
  list (a grep finds no fenced token in it, so there is no live violation, only
  an unguarded file); `host/pages.rs` has its own single-file test
  (`host_pages.rs:1371`, `host_pages_contract.rs:1969`). `run_loop.rs:1086`
  reads `run.rs` alone. Fix: replace the list with a directory walk, as
  `crpg-godot/tests/source_rules.rs:11-24` already does (`source_files`,
  recursive), and keep the controls (runner owns its tokens).
- `crpg-sim/tests/combat.rs:1544` and `combat_multi.rs:1261` read
  `src/combat.rs`, `world.rs`, `event.rs`, `lib.rs` by path and assert no
  ruleset-content word (`might`, `strike`, `2d6`, `ward`, `focus`, `heavy`, ...)
  appears. If `combat.rs` becomes `combat/mod.rs` the `read_to_string(...)
  .expect(...)` fails loudly; if the parent file is kept and children are
  added, the test passes while the children are unscanned. Fix: scan
  `src/combat/**` too.
- `crpg-sim/src/history/tests.rs:1046` (T8) reads `../history.rs` and asserts
  exactly three `serde_json::to_` sites in named functions. A `de.rs` split
  moves `visit_seq`; the test must read the directory and keep the count.
- Doc comments in nine test files say "unit test in `src/host.rs`"
  (for example `crpg-server/tests/host_ops.rs:5`, `host_pause.rs:5`,
  `host_records.rs:3`, `host_v3_publish.rs:2`); they go stale. The F0d-2 task
  should list them.

Prerequisite tasks (one crate each, tests only, before the splits):
**S0a** `crpg-server` (directory-walking fence, `host/ai.rs` and
`host/pages.rs` included, plus a control that proves the walk finds more than
N files); **S0b** `crpg-sim` (directory-walking ruleset-content scan and T8
guard). Each is small and also closes an existing gap.

## 5. Agent ergonomics

- Every crate except `crpg-contracts` has both `crates/<crate>/AGENTS.md` and
  `docs/architecture/<crate>.md`; the readiness gate of spec 15.6 is met.
- **They are task logs, not maps.** `crpg-server`: AGENTS.md 55 KB (740 lines,
  about 14k tokens) and architecture doc 116 KB (1,679 lines, about 29k
  tokens). `crpg-sim`: 72 KB and 73 KB. `crpg-net`: 25 KB and 94 KB;
  `crpg-cli` architecture doc 66 KB; `crpg-godot` 58 KB. The server doc's
  headings are task ids (`Pause, settings and the tick driver (T141b)`, `Lane 1
  (T037d)`), so an agent must already know which task introduced the thing it
  needs. AGENTS.md instructs the agent to read the root rules, POST-T018-RULES
  and the T022 appendix first. For a worker on a `crpg-server` task the fixed
  reading before it opens `host.rs` is roughly 43k tokens.
- **No file map exists for any big file.** `crpg-server/AGENTS.md` says "private
  in `src/host.rs`" seven times and gives no line ranges or section list; the
  `docs/architecture/crpg-server.md` "Module flow" (`:66-150`) lists `host`,
  `capture`, `checkpoint`, `save`, `quic` and omits `host_v3`, `host_v4`,
  `nav`, `host/ai`, `host/pages` and `run`, `runner` (those have later
  sections). `crpg-sim/AGENTS.md` mentions `combat.rs` seven times with no map.
- **Stale.** `crates/crpg-ai/AGENTS.md:24` says "`tools/lint/determinism.py`
  does not scan this crate yet"; the lint's `CRATES` list includes `crpg-ai`
  (`determinism.py:67`) and the root AGENTS.md log of 2026-11-15 says so. The
  same file says "never a local distance formula", while two copies of
  `seg_len` exist (3.3).
- **Will go stale at the split.** Every "private in `src/host.rs`" sentence
  in `crpg-server/AGENTS.md` (`:76`, `:82`, `:121`, `:148`, `:155`, `:160`,
  `:167`) and the nine test doc comments (section F3).

Recommendation: each split task's definition of done includes a 20-30 line
"File map" section at the top of the crate's architecture doc (file, one line of
responsibility, public items, the tests that cover it) and a one-line pointer
in AGENTS.md. Do not rewrite the logs; R6 (docs) is the right pass for
trimming. Expected saving: an agent can skip 70-90 % of the 29k-token
architecture doc.

## 6. Prioritised refactor plan

Each row is one crate and one task. "Before" is the ADR-0039 row that must not
start first. None changes a golden.

| Order | Task | Crate | Before | Notes |
|---|---|---|---|---|
| S0a | Fence test walks `src/**` (F3) | `crpg-server` tests | F0d | tests only; closes the `host/ai.rs` gap |
| S0b | Ruleset-content scan and T8 guard walk directories (F3) | `crpg-sim` tests | S1 sim, S2 | tests only |
| **F0d-1** | Host: move inline tests to `host/tests/`, move free functions and `PeerView` out (about 6,900 lines moved) | `crpg-server` | F0e, F0f, F0h, F0l | the architect's F0d, first half |
| **F0d-2** | Host: `impl Host` by area (table 1.2), file map in `docs/architecture/crpg-server.md` | `crpg-server` | F0e | second half; list the nine stale doc comments |
| S1 | Sim: `combat/` split (1.3) and file map | `crpg-sim` | F0a | **new row**; F0a, F0b, F0c all edit this file |
| S1b | Sim: break `start_encounter_with_members_tracked` (943 lines) into stages | `crpg-sim` | F0c | not a pure move; replay goldens are the guard |
| S2 | Sim: `history/` split with `de.rs` (1.6) | `crpg-sim` | F0b | new row |
| F0d-3a | Sim: `rt_fight_running`, `due_actors` as pub functions with equivalence tests (2.1) | `crpg-sim` | F0d-3b, F0e | |
| F0d-3b | Server: host and `host/ai.rs` call the sim functions (7 copies go) | `crpg-server` | F0e | after F0d-2 |
| F0d-4 | Server tests: shared `tests/support` (`eid`, `full_grants`, history builders, the tb3/rt3 value fixtures) (F10) | `crpg-server` tests | F0e | do before F0e so its edits to fixtures land once |
| S3 | CLI: split `main.rs` into args, fs, per-command files and tests (1.4) | `crpg-cli` | F0n (not F0k) | new row; F0k does not need it |
| S4 | Data: `validation/` split (1.7) | `crpg-data` | F2, R3's warning task | new row |
| S5 | Server: `quic/` split (1.5) | `crpg-server` | F0h | new row; after F0d-2 |
| S6 | Approach policy to a pure planner in `crpg-ai` or `crpg-sim` (2.2) | `crpg-ai`, then `crpg-server` | F0e if it touches `admit`, else later | two tasks |
| S7 | `measure_of`, `ceil_sqrt`/`seg_len`, `valid_outcome` single owner (3.3) | one task per crate pair; `crpg-core` for the integer helpers | none | low urgency |
| S8 | Decide `quic` feature or `crpg-host` crate (3.2) | decision, then `crpg-server` | after F0l | measure clean-build and link time first |
| S9 | `ALLOWED` rows tightened to the manifests, explicit `crpg-server` row | `tools/lint` | F0j (which adds a row anyway) | pair with the F0j lint edit |

Ordering against ADR-0039: S0a, S0b and F0d-1 can start now (all are
"Acceptance" dependencies or none) and run in parallel; they touch different
crates. F0j and F0k (new crate, walker) do not need any split and can run
beside them. F0d-2 then unblocks F0e. S1 and S2 unblock F0a and F0b; without
them the first `crpg-sim` F0 task reads 217 KB of `combat.rs` plus 97 KB of
`history.rs`. The architect's row F0d (ADR:1136) is right as an item and too
big as one task (13k lines); the plan above cuts it in two and adds S1, S2,
S3, S4, S5 as rows of the same kind. "Do not make a mechanic change inside a
split task" belongs in each contract.

Expected savings (estimates):
- Host task, per worker session: from about 72k tokens of production source to
  about 20k (types plus the one or two modules touched). Test edits: from 56k
  to 10-13k.
- Sim F0 tasks: `combat.rs` 54k to 8-12k per module touched; `history.rs`
  24k to 6k.
- CLI F0n: production 26k to about 8k; tests 36k to the one command's tests.
- Over F0e, F0f, F0h, F0l, F0a-F0c, F0n, F2 and F11, with two or three worker
  sessions each, 1M tokens is a plausible order of magnitude, plus fewer
  mis-edits of duplicated rules (2.1 and 3.3).

### Move-only review recipe (put in each split contract)

1. The diff touches only the named crate and `docs/`; `git diff --stat -- '*goldens*'`
   is empty.
2. `cargo test -p <crate> -- --list`, compared by leaf name, is identical
   before and after.
3. A script (no dependency; the repo has `tools/`) compares the sorted
   non-blank lines of the old file and the new files with `use`, `mod`,
   `pub(super)` and `pub use` lines removed; the difference must be empty.
4. `cargo check --workspace --all-targets` passes untouched in other crates
   (proves the public paths are unchanged).
5. All gates of AGENTS.md pass on both targets; the Linux job is waited for.
6. The guard tests of F3 are edited in the same task and the contract names
   them, so the "no test weakening" check has an explicit exception to judge.

## 7. Risks

- **Silent narrowing of a fence** (F3) is the main one; handled by S0a and S0b
  first.
- **Method visibility churn**: about 70 private host methods may need
  `pub(super)`. Use `pub(super)`, never `pub(crate)`, so the surface stays
  module-local. Clippy with `-D warnings` surfaces missing imports per new
  file; budget a clippy cycle.
- **Merge conflicts**: F0d-2 touches nearly every line of an active file.
  Run it with the other `crpg-server` work paused, which the ADR already
  implies (F0 `crpg-server` rows are serial).
- **Review fatigue**: a 13k-line diff is unreviewable by reading. Rely on the
  recipe's mechanical checks; do not ask for line-by-line review.
- **Non-mechanical items (S1b, S6, F0d-3b)** can change behaviour. Keep them
  out of the pure-move tasks and require the replay and host goldens plus the
  existing mutation-derived tests to pass unchanged.
- **Test names**: completion records and ADRs cite tests by path
  (`host::tests::...`). A split changes the path, not the leaf. State the
  mapping in the task's completion record.
- **Hostile reading of "one task = one crate"**: S6 and F0d-3 each need a task
  per crate; sequence them, do not combine.

## 8. What I did not check

- No build, no test run, no timing of compile, link or test; slow and flaky
  claims are static (sleep and socket counts) and nothing was executed.
- No function-by-function census of long functions across the workspace: the
  943-, 501-, 368-, 260-, 210-line functions were found while mapping the six
  named files. Other crates (`crpg-edit/src/intent/recipes.rs`, `crpg-godot`,
  `crpg-net` codecs) were sized but not read.
- The duplication list in 3.3 comes from matching top-level function names
  across crates; copies with different names were not searched for. Method
  names, trait impls and test helpers were excluded.
- `apps/client` GDScript and the `crpg-godot` internals beyond what R1 covers.
- Whether `crpg-edit` and `crpg-script` have structural problems (both under
  2,400 lines per file; not read).
- `docs/architecture/*.md` and `AGENTS.md` content was sampled, not read in
  full; the stale line in `crpg-ai/AGENTS.md` and the missing file maps are
  verified, a complete list of stale statements is R6's.
- Any approval status of ADR-0039 (it is "Proposed"); line numbers for the ADR
  are those of the `task/T170` copy and will move.
- Windows-versus-Linux behaviour of the proposed splits: none is expected, as
  the code has no OS branches, but I did not check `cfg(target_os)` use in the
  big files.

## Agent log

- 2026-12-06 (UTC) · claude-code (reviewer) + architecture review R5 · Mapped the six largest files, their risks and the split order against ADR-0039's F0 rows so the host, combat and history splits can be tasked as move-only changes with their guard tests fixed first.
