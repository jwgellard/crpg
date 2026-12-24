# crpg-testkit — agent contract

Scope note: this file describes the T008b harness, the T009a replay, and the
T009c target policy (merged 2026-09-07; native gates passed on Windows/MSVC
and genuine WSL Ubuntu 24.04 Linux/GNU). See the
[T009c completion record](../../tasks/T009c.md).
Fixture campaigns, contract conformance suites and any further helpers arrive
with the tasks that need them; they extend this file, following the module
docs that already name their owners.

## Purpose

Design doc: [`docs/architecture/crpg-testkit.md`](../../docs/architecture/crpg-testkit.md)
— what the crate is and how its pieces fit. This file is the working contract:
what you may do and what will break. The dependency direction is ratified by
E005; the determinism scope it operates under is ADR-0009; the mismatch shape
is ADR-0010. ADR-0012/T009c supersedes only ADR-0009 Decision 3's Linux-only
selection, not its exact-build scope or hash-exclusion governance.

Shared test machinery, built once so it cannot fork across crates: the
hash-sequence harness and golden-file convention that T009's replay, T016's
combat and every golden file after them consume, plus the replay itself —
versioned `.replay` record/parse/validate/playback with opaque input
payloads and an exact-tick divergence report. This crate serves tests and
harnesses: its tests-only adapters never ship in a binary, while the
harness/replay library surface (`play_and_verify` and friends) is the shared
implementation `crpgc` consumes at runtime (since T009b).

## Public API  (changing this requires an ADR)

`run_hash_sequence`, `ScriptStep`, `write_golden`, `verify_golden`,
`Mismatch`, `HarnessError`, and the replay surface: `Replay`,
`ReplayInput`, `ApplyInput`, `ReplayDivergence`, `ReplayError`,
`REPLAY_FORMAT_VERSION`, `MAX_REPLAY_TICKS`, `MAX_REPLAY_INPUTS`,
`Replay::new`, `validate_replay`, `play_replay`, `write_replay`,
`read_replay`, `play_and_verify`.

- `run_hash_sequence(seed, ticks, script) -> Vec<[u8; 32]>`: script step,
  then `tick`, then `state_hash`, every tick, from `World::new(seed)`.
- `ScriptStep = Box<dyn FnMut(&mut World)>`: public sim API only — a script
  needing a private seam proves the sim API is missing something.
- `write_golden(path, hashes)`: lowercase hex, one per line, `#` scope
  headers, trailing newline, parents created.
- `verify_golden(path, hashes) -> Result<(), HarnessError>`: `Ok` on full
  match; `Mismatch` enum on divergence — `Diverged`, `GoldenShort`,
  `RunShort`, `Malformed`, `InvalidUtf8` (ADR-0010, only present sides);
  `Io` on filesystem failure. Headers never compare.
- `Replay { format_version, seed, campaign_id, campaign_version,
  engine_version, total_ticks, inputs }`: the recorded run. Identity is
  recorded, never enforced — playback does not compare versions against the
  running build. `Replay::new` validates; deserialized replays are
  validated by every consuming entry point.
- `ReplayInput { tick, payload }`: one scheduled input. `tick` is the
  zero-based tick index the payload applies before; the payload is an opaque
  `serde_json::Value` testkit never interprets.
- `ApplyInput = Box<dyn FnMut(&mut World, &Value) -> Result<(), String>>`:
  caller-owned payload meaning over public `World` APIs only. `Err(reason)`
  aborts with `ApplyFailed` at that tick and index.
- `play_replay(replay, apply) -> Result<Vec<[u8; 32]>, ReplayError>`:
  validate, then `World::new(seed)`, then per tick — every input for that
  tick in file order, `tick`, `state_hash`.
- `read_replay` / `write_replay`: pretty JSON plus trailing newline,
  parents created, byte-stable round trip. Missing file is `Io(NotFound)`;
  non-UTF-8 or bad JSON is `Malformed`.
- `play_and_verify(replay_path, golden_path, apply)`: read, validate, play,
  compare with `verify_golden` semantics. `Divergence` (boxed) carries
  replay identity plus the `Mismatch`; either file missing stays `Io`.
- `ReplayError`: `Io`, `Malformed`, `UnsupportedVersion { found }`,
  `UnorderedSchedule { index, tick, prev_tick }`,
  `OutOfRange { index, tick, total_ticks }`, `TooLarge { what, value }`,
  `ApplyFailed { tick, index, reason }`, `Divergence(Box<ReplayDivergence>)`
  — distinguishable without string matching, single-pathed `Display`.

## Invariants

1. **The interleaving is fixed.** Script → tick → hash, in that order, for
   every consumer. It is what makes sequences comparable across tasks.
   Consumers do not reorder it. Replay playback is the same interleaving
   with scheduled inputs in place of the script step: every input for tick
   `t` in file order, then `tick`, then `state_hash` — so a replay hash at
   index *n* means what a harness hash at index *n* means.
2. **No tolerant comparison, ever.** No fuzzy hashes, no per-platform
   goldens chosen at runtime, no header-aware forgiveness beyond skipping
   `#` lines. Under ADR-0012/T009c, real `play_and_verify` comparisons select
   independent baselines at compile time with
   `cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc", debug_assertions))`
   and
   `cfg(all(target_os = "linux", target_arch = "x86_64", target_env = "gnu", debug_assertions))`.
   Everywhere else runs portable parse/play repeatability and shape checks
   without reading either scoped golden. Never use runtime platform detection
   or assert cross-platform hash equality. A supported-target mismatch fails
   that target; an absent baseline fails with `Io(NotFound)`, never a skip.
3. **Golden format is append-only in compatibility.** New header lines must
   start with `#`; hash lines stay exactly 64 lowercase hex chars. Old files
   verify under new code or the format change is a migration with its own
   task. The replay schema is versioned the same way: `REPLAY_FORMAT_VERSION`
   is 1, unknown fields are ignored on read, and any other version fails as
   `UnsupportedVersion` — never a silent reinterpretation.
4. **Hex and errors stay hand-rolled; serialization goes through the
   workspace `serde`/`serde_json` only.** No `hex` crate, no `thiserror`, no
   `tempfile` — none of them is worth a node in the dependency graph for
   what a dozen lines do. `serde` + `serde_json` are the one exception, and
   only via the existing workspace dependencies: both were already in the
   graph (sim serializes through them), so replay adds no new package or
   version. Anything beyond that needs approval.
5. **Tests-only adapters never ship.** Nothing in `tests/` may grow a
   runtime caller; the harness/replay library surface is shared with
   `crpgc` at runtime instead — anything else a binary needs is a
   different crate's API. `crpgc replay` is T009b's thin consumer of
   `play_and_verify` (and T016d's combat adapter owns its own decode/bind
   glue over the same call) — no replay semantics live in `crpg-cli`.
6. `#![forbid(unsafe_code)]`, `#![warn(missing_docs)]`. Every public item
   has a doc comment (spec §15.6).
7. No clock, no threads, no randomness of its own. File I/O is confined to
   the golden functions and `read_replay`/`write_replay`; everything else
   is pure. (This crate is outside
   the determinism lint's crate list, which makes the discipline
   self-imposed — hold it anyway; the day testkit output feeds a golden,
   sloppiness here becomes flakiness everywhere.)
8. **Payloads are opaque; validation runs before playback.** Testkit never
   interprets a payload — no combat, networking, or campaign command enum
   enters this crate until a task with real intents owns it. Every entry
   point that consumes a replay validates first, in fixed check order
   (version, metadata, counts, schedule scan), so one malformed replay
   always reports one typed error. A hash-only golden yields no
   world-state diff: `ReplayDivergence` carries identity, exact tick, and
   the `Mismatch` — fabricating expected state is forbidden.

## Allowed dependencies

`crpg-sim` (path, normal), `serde` + `serde_json` (workspace, normal —
T009a replay format; both already in the graph, no new package or version),
`crpg-core` (path, dev-only for tests), `crpg-data` + `crpg-rules` (path,
dev-only for the T016c combat adapter in `tests/` — production content
loading and the typed trace oracle; approved in-session 2026-09-26, see
[tasks/T016c.md](../../tasks/T016c.md); both already workspace members, so
the lock grows by edge entries only), `crpg-server` + `crpg-net` + `crpg-nav`
(path, dev-only for the T037e authored-movement suite in `tests/` — the host,
its v4 client and the mesh the area bounds bake; approved at T037 Question 1
(a), 2026-11-15, see [tasks/T037.md](../../tasks/T037.md); all three are
workspace members, so the lock grows by edge entries only). The three host
edges reach `crpg-net-quic`'s tokio and quinn through `crpg-server` in
testkit's test build only, which is not I/O-restricted; and `crpg-ai` + `crpg-nav` (path, dev-only
for the T056b MVP AI behaviour suite in `tests/ai_mvp.rs` — the decision
under test and the mesh the host routes on; approved in D62 (Question 2),
see [tasks/T056.md](../../tasks/T056.md); both already workspace members, so
the lock grows by edge entries only), and `crpg-game` + `crpg-persist` (path,
dev-only for the T193d cross-layer tests in `tests/game_definition.rs` — the
compile under test over the shipped campaigns and the walker that reads them;
approved at D91, see [tasks/T193.md](../../tasks/T193.md); both already
workspace members, so the lock grows by edge entries only).
No workspace crate beyond those — later helpers add their edges with their
tasks, each justified in the task file. No external crate beyond what the
workspace already holds; anything else needs approval.

## Combat replay (T016c, tests-only)

The cross-layer combat proof owns no `src/` change and no public export:
`tests/support/combat.rs` (caller-owned adapter, content loader, trace
oracle helpers) included directly from the reserved `tests/combat_replay.rs`
suite via `#[path = "support/combat.rs"] mod combat;` so existing replay
suites and `tests/support/mod.rs` stay unchanged. The adapter loads
repo-root `campaigns/fixtures/combat_basic/` through production
`load_campaign` (engine `0.1.0`) from `CARGO_MANIFEST_DIR`-relative I/O,
binds authored placement ULIDs to runtime entities by walking
`world.combatants()` against `encounter.participants` in authored order,
and decodes the versioned `{"combat": 1, "op": "init" | "attack"}` grammar
with strict unknown-field rejection and the T016c §Payload check order.
Gameplay goes only through `start_encounter` / `perform_action`; trace and
terminal facts are collected with shared `&World` reads plus read-only
`serde_json::to_vec(&world)` snapshots and detached `World` clones (the
`EventQueue` has no read iterator, and draining the authoritative queue
would mutate hashed state). The portable input is
`fixtures/combat_basic.replay`; the scoped baselines are
`goldens/combat_basic_rust-1.98.0_x86_64-pc-windows-msvc_test-default.golden`
and `goldens/combat_basic_rust-1.98.0_x86_64-unknown-linux-gnu_test-default.golden`,
each generated independently on its genuine native target through
`read_replay` → `play_replay` → `write_golden` with a temporary
deleted-before-finish helper. T016d owns the CLI adapter; this adapter
never ships.

## Second-ruleset replay (T017e, specified before source)

Same tests-only shape for `combat_srd`: `tests/support/srd.rs` (srd-only
adapter, content loader, trace oracle helpers) included directly from the
reserved `tests/srd_replay.rs` suite via `#[path = "support/srd.rs"] mod
srd;` so `support/combat.rs`, `tests/combat_replay.rs`, and every
`combat_basic` artifact stay unchanged. The adapter loads repo-root
`campaigns/fixtures/combat_srd/` through production `load_campaign`
(engine `0.1.0`) and decodes the versioned `{"combat": 1}` grammar extended
with the `end` op (`{"combat": 1, "op": "end", "actor": <ULID>}`) under the
same strict unknown-field rejection. Accepted inputs only (`init`,
`attack`, `end`); rejections are covered by direct-adapter rollback tests,
never replay inputs. The portable input is
`fixtures/combat_srd.replay` (pinned ascending-probe seed, `K <= 12`
actions plus `T = 4` trailing ticks); the scoped baselines are
`goldens/srd_lite_rust-1.98.0_x86_64-pc-windows-msvc_test-default.golden`
and
`goldens/srd_lite_rust-1.98.0_x86_64-unknown-linux-gnu_test-default.golden`,
each generated independently on its genuine native target through
`read_replay` → `play_replay` → `write_golden` with a temporary
deleted-before-finish helper. B5 owns the CLI proof (including the CLI-side
`end` decode); this adapter never ships.

As-built: seed 285, `K = 9`, `TOTAL_TICKS = 14` (terminal prefix at tick 9
with the hero dead and the goblin surviving at 1; alternate seed 286 with a
different tick-1 focus face); 13-test `srd_replay` suite green on both
natives with per-target goldens byte-stable; `combat_basic` replay,
goldens, and suites pass unmodified.

## Authored movement through the host (T037e, tests-only)

`tests/host_movement.rs` proves T037a–d's movement surface end to end on
`campaigns/fixtures/combat_basic`, included through the T016c support loader
(`#[path = "support/combat.rs"] mod combat;`, with `#[allow(dead_code)]` so
the unused adapter surface does not warn). No source, fixture, support file
or golden changes: the loaded ruleset gets T148's `movement` block in memory
(speed and step 65,536 raw, one primary-pool unit per step, `round_ticks: 4`
only in the real-time case), `first-blood` starts through `crpg-sim`, and a
`HistoryWorld` wraps in `Host::from_history`. K1 (`authored_area_binds`)
binds the loaded `Area.bounds` and pins nav's bake revision and empty
`cleared`/`placed`; K2 (`authored_turn_based_move`) moves the goblin — the
contract erratum of session 74, because initiative 9 acts first — by
`DeclareMove` and pins the page's receipt, `Moved` and 1→0 primary pool, then
the second refusal and the next tick's sample; K3
(`authored_real_time_walk`) sends a lane-1 `MoveTo` through `MoveOutbox` and
pins the accepted receipt and each tick's sample at the authored speed into
`ReplicaWorldV4`; K4 (`authored_checkpoint`) saves the history-version-3
`Moved`, loads it at incarnation 2 and re-binds the same bounds, which clear
nothing. The oracle is a clone of the started `HistoryWorld` driven by the
same sim calls, with routes from `crpg_nav` directly, and every hash is
checked after each mutation.

## Headless clients and the desync suite (T041, tests-only)

`tests/headless_harness.rs` (T041a), and the later `tests/desync.rs`
(T041b) and `tests/host_malicious.rs` (T041c), each include the shared rig
with `#[path = "support/headless.rs"] mod headless;` and `use headless::*;`
(the T016c loader shape, `crates/crpg-testkit/AGENTS.md`). `headless.rs`
holds the `combat_basic` start and `moved_ruleset` (copied from
`host_movement.rs`), the two `Grants` profiles, the QUIC-shaped simulated
`Channel`s, the v4 `HeadlessClient`, the `Script`s, the `Arena` over
`HostLoop<LocalHost>`, the independent `Mirror`, and `canon`/`world_view`.
It lives entirely in `tests/`, so no production client type ships from here:
a real client belongs to the Godot bridge (T046/T047). No manifest, source,
fixture or golden changes.

Two traps (contract T041 §"Definition of done"):
- **The network sits on the client side of the link: never ack on behalf of
  the client.** `LocalHost` acknowledges a delivery when its link queue
  accepts it (`crpg-server/src/run.rs`), so the simulated network plays the
  transport on the client side only. Never call the host's acknowledgement
  from a client, or the loss/jitter proof quietly stops measuring the link.
- **Compare `canon` only after `settle()`; ticks and event seqs differ per
  session by design.** Positions change only through anchors and samples,
  the host refreshes them every 20 ticks, and `canon` already leaves out
  `server_tick`, `next_event_seq` and each position's `tick`. Comparing two
  replicas mid-run, or comparing those fields, is the desync test failing to
  converge — not a defect it should report.

Definition of done (each part on its branch, all green, on Windows/MSVC and
Linux/GNU): the crate's usual gates, plus
`cargo check --workspace --all-targets --locked` and `git diff --check`;
T041a also runs `cargo test -p crpg-testkit --locked --test headless_harness`
and reports its time (T041b runs `--test desync` with D1's time; T041c runs
`--test host_malicious`).

As built (T041b, `tests/desync.rs`): D1 runs L1 as five blocks of 1,000
`Faults::SPEC` steps with a settle/checkpoint after each — as built, A 135
and B 136 applied `DeclareMove`s, 19 `NotAuthorized` intrusions, 83 reliable
losses, 46 lost and 19 duplicated datagrams, about 2.6 s in the debug test
profile. D2 repeats 1,000 steps on `NET_SEED` (hashes, `sent`, receipt
cycles) and requires `NET_SEED + 1` to change A's receipt cycles; D3 drops
one down-0 frame and requires A to split from its twin while B, O and the
authority stay converged; D4 walks both lane-1 clients to exactly `1..=k`
accepted receipts with `k >= 20`; D5 is the gate-13 embedded fight. The
extra `walk_waits_while_moving` pins B-11's `!p.moving` gate: a clean
receipt clears in the same step, so `outbox.pending()` cannot see an early
leg and the case pins the receipt sequence instead.

As built (T041c, `tests/host_malicious.rs`): the host-level malicious table
runs `Host` directly (Reading 12) so an ingress refusal or a decode failure,
which sends no receipt, is visible as the exact `IngestDisposition` or
`AdmissionResult`. The rig is B-21's: `start(TurnBased, None)`, then `A`
(hero, `Full`), `B` (goblin, `Full`) and `P` (goblin; the hero present with
health only) through `bind_v4_peer`, each published by T037e's
`bind_client` steps. Every case builds a fresh rig, asserts the exact value,
that `state` (authority hash and `executions`) did not move, that the
session is still bound (M9 aside), and flips one input as its applied
control. The index: M1 unowned actor (`NotAuthorized`); M2 illegal times
(`FutureTick` at `tick + 1`, `StaleTick` at `tick − 201`, fresh at
`tick − 200` after `idle(210)`); M3 out of turn (`IllegalAction`, the
`OutOfTurn` combat error); M4 out-of-interest targets (`NotAuthorized` for
`n(99)` and for `P`'s ungranted `action_target`); M5 the 100-frame flood
(80 staged, 20 `RateLimited`, the pump's 80 `UnsupportedVersion`, recovered
at 12 s); M6 oversize then truncated (`FrameTooLarge`, nothing staged;
`Malformed`; seq 1 applied); M7 identical replay (cached `Applied`);
M8 a seq gap (`SeqGap`; seq 1 still applied) and 257 `FutureTick` seqs that
evict seq 1 (`StaleSeq`) while seq 2 stays cached; M9 a conflicting seq 1
(`SeqConflict`, epoch fenced to `UnknownPeer`); M10 the non-canonical retry
(non-minimal seq varint, lowercase `k`, `O`/`0` alias: identical frames,
cache hits). The `crpg-net.md` T042 index's "Host level" cells name the
M-case that proves each spec class.

## Game definition (T193d, tests-only)

`tests/game_definition.rs` compiles the four shipped campaigns
(`campaigns/demo/adventure`, `campaigns/demo/walk`,
`campaigns/fixtures/combat_basic`, `campaigns/fixtures/combat_srd`) through
`crpg-game::compile` after walking each with `crpg-persist`'s bounded `RealFs`
walker under `CAMPAIGN_LIMITS` copied into `WalkLimits`. D1 checks each walks
and compiles cleanly, identity equals the manifest id and combat_basic has a
14-key map; D2 checks repeated compiles are equal and the four digests are
pairwise distinct; D3 truncates a temp copy's `locale/en.json` and pins
`Load(DataError::Malformed)`; D4 copies `crpg-godot`'s `SpecParts::load` into
the test and proves each shipped encounter's `spec_tables()` spec starts to
the same result, `state_hash` and `World` JSON as today's assembly (Reading
10); D5 copies the bridge's `combatant` side rule (`authority.rs:432–449`)
and proves each shipped implicit `"player"` seat controls the participants
whose side text equals the first participant's. The two dev-only edges
(`crpg-game`, `crpg-persist`) are approved at D91; no source, fixture or golden
changes.

## Definition of done for any change

```
cargo fmt --all
cargo clippy -p crpg-testkit --all-targets -- -D warnings
cargo test -p crpg-testkit
python tools/lint/deps.py
python tools/lint/determinism.py
python -m unittest discover -s tools/lint -p "test_*.py"
```

Any `proptest-regressions/` file a failure produces is **committed**, not
ignored: it is the shrunk counterexample, and losing it loses the regression.

## Known traps

- **The harness does not reach around the sim API.** Missing capability is
  a filed gap against the owning sim task, never a `pub(crate)` favour or a
  second quasi-API. The T008b commit asserts an empty sim diff; keep that
  true.
- **The fixed interleaving is not a suggestion.** A consumer hashing before
  ticking, or ticking twice per script step, produces sequences no other
  task can compare against. The failure mode is silent: everything verifies
  against itself and cross-task comparison quietly means nothing.
- **Missing golden ≠ wrong golden ≠ unreadable text.** `Io(NotFound)` and
  `Mismatch` are different variants on purpose. Do not merge them into "no
  approved baseline" — the first means "write one," the second means
  "behaviour changed," and confusing them wastes exactly the investigation
  the harness exists to shorten. Non-UTF-8 files are `Mismatch::InvalidUtf8`,
  not `Io`.
- **Never fabricate a hash side.** Length and malformed paths carry `None`
  or their own variant (ADR-0010). Zeroed `[0; 32]` sentinels made
  `expected != actual` unreliable and hid the approved hash.
- **Scope discipline belongs to CI.** The portable input is
  `fixtures/replay_basic.replay`. The scoped files under `goldens/` are
  `replay_basic_rust-1.98.0_x86_64-pc-windows-msvc_test-default.golden` and
  `replay_basic_rust-1.98.0_x86_64-unknown-linux-gnu_test-default.golden`.
  Rust 1.98.0, the complete target triple, normal test profile, and default
  features define each scope. The pinned toolchain and reviewed filenames
  enforce the non-cfg scope elements, not runtime selection. Windows owns the
  primary behavioural baseline; Linux owns a supported server regression
  baseline. Neither is compared to the other (ADR-0012/T009c).
- **E005 is a one-way ownership rule.** This crate reaches `sim`; `core`,
  `data`, `rules`, and `sim` never reach back, including through
  dev-dependencies. Cross-layer tests for those crates belong here. Cargo can
  compile some dev-only cycles, but that does not make the upward architecture
  edge acceptable.
- **The tests' payload shapes are not crate vocabulary.** `spawn_at`,
  `timeline`, `draw`, `despawn` in `tests/support/mod.rs` are one caller-side
  example of `ApplyInput`. Quoting them in a new feature as if testkit
  understood them is how a speculative command enum sneaks in — the day real
  intents exist, their owning task defines them.
- **Validation order is load-bearing.** Version, metadata, counts, then the
  schedule scan: reordering the checks changes which single error a malformed
  replay reports, and tests pin that precedence. Same-tick inputs are valid
  (file order kept); `tick == total_ticks` is out of range, not an empty
  trailing tick.
- **Missing golden ≠ wrong golden, at both layers.** `Io(NotFound)` means
  "write one," `Divergence` means "behaviour changed" — for the replay file
  and the golden file independently. Non-UTF-8 goldens are `Divergence`
  carrying `InvalidUtf8` (content divergence, ADR-0010), while non-UTF-8
  replays are `Malformed` (rejected input, never played).
- **There is no rebless command.** Golden replacement or any scope change is
  a reviewed re-baseline event. Generate each baseline independently on its
  genuine native target through `read_replay` -> `play_replay` ->
  `write_golden`; never copy one target's sequence to bless the other.
  T009a's genuine Linux provenance may support a scope-filename rename, not a
  regeneration claim. T009c native Windows/MSVC and genuine WSL Ubuntu
  Linux/GNU required gates passed; provenance and results belong to the
  [T009c completion record](../../tasks/T009c.md).

## Agent log

- 2026-09-06 (UTC) · opencode/muse-spark + T008b · Wrote the crate contract for the harness: API list, seven invariants, and traps for the interleaving, tolerant comparison, missing-vs-wrong goldens, scope discipline and the unratified E005 direction.
- 2026-09-06 (UTC) · opencode/muse-spark + testkit mismatch hardening · Replaced the Mismatch struct with the ADR-0010 enum (truthful sides, UTF-8 as content divergence) and recorded the no-sentinel trap.
- 2026-09-06 (UTC) · opencode/gpt-5.6-sol + E005 decision · Replaced the provisional cycle warning with the ratified one-way ownership rule and corrected its Cargo rationale.
- 2026-09-06 (UTC) · opencode/muse-spark + T009a · Extended the contract for the replay: opaque-payload API and validation invariants, the input→tick→hash ordering, boxed typed divergence reusing the ADR-0010 mismatch, the compile-time canonical-Linux gate, and traps for test-vocabulary drift, validation order, and rebless-by-command.
- 2026-09-07 (UTC) · opencode/gpt-6-astra + T009c · Replaced the active Linux-only contract with independent compile-time Windows/MSVC and Linux/GNU golden requirements. Preserved exact comparison and reviewed provenance rules without claiming pending native verification passed.
- 2026-09-07 (UTC) · opencode/gpt-6-astra + T009c verification alignment · Recorded the reported native gate passes and linked the completion record while retaining uncommitted/unmerged status. Corrected the private support-module path without changing policy or code.
- 2026-09-07 (UTC) · opencode/big-pickle + T009a/T009c merged · Updated the scope note and pending-merge wording to the merged state; T009b is next.
- 2026-09-26 (UTC) · opencode/muse-spark + T016c crate opening · Extended the contract for the tests-only combat adapter (production content loading, strict payload grammar, snapshot-based observation, independent native goldens) with the approved crpg-data/crpg-rules dev-edges before source implementation.
- 2026-09-27 (UTC) · opencode/muse-spark + A0 status reconciliation · Reconciled the never-ships wording with the as-built split (tests-only adapters never ship; the harness/replay library is shared with `crpgc` at runtime since T009b); no code, dependency, or ownership move.
- 2026-09-27 (UTC) · opencode/muse-spark + T017e crate opening · Extended the contract with the tests-only second-ruleset replay shape (srd-only adapter, accepted-only inputs with the new end op, pinned probe seed, per-target goldens) under tasks/T017e.md before source implementation.
- 2026-09-27 (UTC) · opencode/muse-spark + T017e implementation · Aligned the contract with the as-built replay (seed 285, K = 9, 13-test srd_replay suite, per-target goldens, combat_basic untouched); no commit/push/PR.
- 2026-11-01 (UTC) · opencode-go/deepseek-v4.1-flash + T139g · Re-baselined the four `combat_basic`/`srd_lite` goldens under T139 D5 and the D40c (b) approval, each target regenerated natively by the temporary `t139g_regenerate.rs` (deleted before commit) with the pinned Rust 1.98.0 on Windows/MSVC and genuine WSL Ubuntu 24.04 Linux/GNU. Only hash lines moved; the tag carriage changed no outcome, draw or event, and the unedited oracle tests still pass.
- 2026-11-19 (UTC) · opencode-go/deepseek-v4.1-flash + T037e · Recorded the authored-movement suite (`K1`–`K4` over `combat_basic`), its in-memory ruleset edit and the three tests-only host edges, so later suites extend the real-data host proof instead of re-inventing it; no source, fixture or golden changed.
- 2026-11-15 (UTC) · opencode-go/deepseek-v4.1-flash + T056b · Recorded the two approved dev-only edges (`crpg-ai`, `crpg-nav`) for the MVP AI behaviour suite, so a later suite can reuse the fixture without re-justifying the dependency direction.
- 2026-11-15 (UTC) · opencode-go/deepseek-v4.1-flash + T056b fix round 1 · Extended the MVP AI suite contract with G23-G34: control-paired cases for the approach-target ordering, real-time precedence, standoff/step arithmetic, off-mesh goal, summed reserve, moverless distance and one-raw walk, and the fixture helpers they add; no dependency, source or golden change.
- 2026-11-19 (UTC) · opencode-go/deepseek-v4-pro + T041a · Added the tests-only headless-client contract section: the shared `tests/support/headless.rs` rig (simulated network, v4 client, scripts, arena, twin-session and mirror oracles, `canon`/`world_view`) and the H1–H8 suite, with the two traps (never ack on the client's behalf; compare `canon` only after `settle()`) and the T041 definition of done; no dependency, source or golden change.
- 2026-11-20 (UTC) · opencode-go/deepseek-v4.1-flash + T041b · Extended the section with the as-built D1 counts, the D2–D5 shape and `walk_waits_while_moving`, which pins B-11's moving gate where `outbox.pending()` cannot; no dependency, source or golden change.
- 2026-11-20 (UTC) · opencode-go/deepseek-v4.1-flash + T041c · Extended the section with the host-level malicious table (`tests/host_malicious.rs`, M1–M10), its B-21 rig and the index of exact dispositions, so later suites extend the M-table instead of re-deriving it; no dependency, source or golden change.
- 2026-12-24 (UTC) · opencode-go/deepseek-v4.1-flash + T193d · Recorded the tests-only `crpg-game` and `crpg-persist` dev edges and the `tests/game_definition.rs` D1–D5 cross-layer proof over the four shipped campaigns, so later host work relies on the pinned definition/walker parity rather than re-deriving it; no source, fixture or golden change.
