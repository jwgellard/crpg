# CRPG Engine

A Rust engine for turn-based role-playing games and an experiment in how much
software engineering I can delegate to agents. I set the direction, approve
designs and decide which changes need human review. Claude manages the work.
Agents write most of the code.

You can play a fight in the terminal or use the Godot client. Two rulesets
exercise the same simulation. The campaign editor is in development and
there's no complete campaign to play. See the [current build notes](docs/PROJECT_STATE.md).

At `f93fd93b` the repository had 2,560 commits including merges. The
[Windows workspace run](#getting-started) passed 5,429 Rust tests.

## Play a fight

From the repository root, with [rustup](https://rustup.rs) and a native
build toolchain (on Windows, Visual Studio Build Tools with Desktop development
with C++ and the Windows SDK), run the following. Rustup selects the pinned
Rust 1.98.0. The terminal demo needs neither Godot nor a model account.

```sh
cargo run --locked -p crpg-cli -- play --campaign campaigns/fixtures/combat_basic
```

Look for **First Blood**, a hero and a goblin. Follow the prompts on the hero's turn.

<details>
<summary>See First Blood in the Godot client</summary>

![The hero choosing between a strike and ending the turn after the goblin missed](docs/first-blood.png)

The [combat scene](apps/client/scenes/Main.tscn) uses placeholder shapes.
The Rust host resolves attacks and the client shows the available actions,
health and combat log. The default adventure scene also supports exploration.

</details>

## How the work gets checked

```mermaid
flowchart LR
  H[Human direction and approvals] --> M[Claude manager]
  M --> T[Written task and acceptance criteria]
  T --> W[Implementation in a worktree]
  T --> I[Independent tests or review]
  W --> V[Automated verification]
  V -->|failure| W
  V -->|results| M
  I --> M
  M -->|sensitive decisions| H
```

The [team plan](docs/AGENT_TEAM_PLAN.md) sets the limits on delegation.
The [worker verifier](tools/agents/verify_task.py) defines 11 checks.
The task determines which checks run. A reviewer still has to decide
whether the work meets the brief.

- A worker reported 31 passes for 31 empty tests. [How we caught that failure
  mode](docs/agents/empty-tests.md) explains the new check and its limits.
- In a [12-run mapping experiment](docs/architecture-explorer/measurement.md),
  none of the six runs prompted to consult the map recorded a call to it.
  We couldn't measure the benefit of a tool the workers didn't use.

## Choosing models

In the [October 2026 comparison](docs/agents/bakeoff-2026-10-16/README.md),
19 of 26 models passed all three tasks. The scout had to identify the exact
dependency set, the implementation had to pass the gates and 21 hidden tests,
and the reviewer had to find five planted defects without false positives.
We also require clean exits and unchanged read-only fixtures in this summary.

Only 12 of the 19 had positive recorded implementation prices. The highest
was 81.7 times the lowest. These are notional prices. Zero entries tell us
nothing about actual spend. Three fixed tasks give limited evidence for
[routing](docs/agents/MODELS.md) on unfamiliar work.

Recalculate from the [saved scores](docs/agents/bakeoff-2026-10-16/results/)
with Python 3.11+ and no network access.

```sh
python tools/agents/summarise_bakeoff.py
```

Inspect the [original scorer](docs/agents/bakeoff-2026-10-16/harness/score.py),
[fixtures](docs/agents/bakeoff-2026-10-16/fixtures/), [current harness](tools/agents/bakeoff/bakeoff.py)
and [lessons log](docs/agents/LESSONS.md). Live evaluations can incur charges.


## Architecture

The whole project is a Rust workspace. The dependency direction is strictly
downward and enforced by CI — a cycle is a build failure, not a code-review
comment.

```
Presentation (Godot 4 projects)   apps/client, apps/editor
      │
      │ GDExtension (godot-rust), narrow FFI surface
      ▼
   crpg-godot    [cdylib] bridge, embedded-host adapter
   crpg-server   authoritative host library + dedicated binary
   crpg-net │ crpg-ai │ crpg-script │ crpg-persist
   crpg-sim      world store, systems, tick, encounters   (crpg-edit, crpg-nav beside it)
   crpg-rules    stats, modifiers, effects, resolution, actions
   crpg-data     campaign schema, serde, validation, migration
   crpg-core     ids, fixed-point math, RNG, time, event queue, errors
```

A crate may import only crates drawn below it (`A -> B` means A imports B).
The diagram is a summary; the complete enforced edge list is the `ALLOWED`
table in `tools/lint/deps.py` — for example `crpg-edit` imports only
core/data/rules and `crpg-nav` only core. "Core" alone means `crpg-core`; the
"simulation stack" is core, data, rules and sim together. (*Redrawn
2026-09-30, E013, T033:* the previous drawing put net above sim and AI/script/
persist below it, which read as sim importing them.)

*Note 2026-10-04 (T023s, ADR-0024):* `crpg-net-quic` imports `crpg-net` and sits between it and `crpg-server`; it is not drawn, and the `ALLOWED` table stays normative.

The planned shipped surface is three binaries plus a CLI:

| Binary | Contains | Renders? | Authoritative? |
|---|---|---|---|
| `crpg-server` | core, rules, sim, script, AI, net, persistence | No | **Yes** |
| `crpg-client` | Godot host + core in replica mode + net client | Yes | No |
| `crpg-editor` | Godot host + core in edit mode + privileged net client | Yes | No |
| `crpgc` | validate / migrate / pack / run / replay / diff | No | n/a |

Windows single-player embeds the same authoritative server implementation
in-process behind an in-memory client/server transport. Windows and Linux
dedicated processes wrap that implementation; the client never mutates
authoritative state directly. There is no separate "single-player code path."

## Platform support

Per [ADR-0012](docs/adr/0012-windows-primary-platform.md),
`x86_64-pc-windows-msvc` is the primary development, product, release-gating,
and behavioural-baseline target: client, editor, embedded single-player
server, dedicated server, and CLI. `x86_64-unknown-linux-gnu` is fully
supported for dedicated servers, headless CLI/tooling, server-side
extensibility, and CI/testing. A supported-target failure is a defect, not
best effort. Linux GUI client/editor builds are not promised, and Linux
headless support must not depend on Godot.

Replay gates must compare independently generated target-scoped goldens
under pinned Rust 1.98.0, the normal test profile, and default features.
Windows owns the primary behavioural baseline; Linux owns a supported server
regression baseline. Neither is compared to the other: exact-build replay
determinism is not cross-platform lockstep. All required T009c gates passed
on native Windows/MSVC and genuine Linux/GNU in WSL Ubuntu 24.04; the final
audit is complete and T009a/T009c/T009b are merged on `master`.

## Workspace layout

| Crate | Role |
|---|---|
| `crpg-core` | Core types: ids, fixed-point math, deterministic RNG, time, event queue, errors |
| `crpg-data` | Campaign schema, serde, validation, migration |
| `crpg-rules` | Rules kernel: stats, modifiers, effects, resolution, actions |
| `crpg-sim` | Simulation engine: world store, systems, tick, encounters, SimEvent stream |
| `crpg-game` | Compiles a game definition shared by hosts and tools |
| `crpg-ai` | AI logic |
| `crpg-nav` | Navigation / pathfinding |
| `crpg-net` | Networking, protocol, transport |
| `crpg-net-quic` | Real lane-0 QUIC transport (quinn/tokio/rustls) over `crpg-net`'s byte protocol |
| `crpg-script` | Scripting (Lua event handlers, event IR) |
| `crpg-server` | Headless authoritative server binary |
| `crpg-cli` | CLI binary (`crpgc`) |
| `crpg-godot` | Godot integration (the **only** crate allowed `godot` and `unsafe`) |
| `crpg-edit` | Editor document model / tooling |
| `crpg-persist` | Persistence / save-load backends |
| `crpg-contracts` | Shared contracts |
| `crpg-testkit` | Test utilities |

## Key design decisions

- **Godot is pinned, not forked** — consumed as an unmodified presentation host
  via GDExtension. Any necessary engine patches stay a small patch queue against
  a pinned tag. See [ADR-0001](docs/adr/0001-godot-pinned-not-forked.md).
- **Rust below the presentation layer** — everything that runs authoritatively
  (core, rules, sim, server) is Rust with no Godot dependency. GDScript is
  reserved for client/editor view code *only*, because the server has no Godot
  and any rule written in GDScript could not run authoritatively. See
  [ADR-0002](docs/adr/0002-rust-for-the-core.md).
- **Deterministic simulation** — same binary + same inputs ⇒ same result, so
  replays, saves, and testing are first-class. Scope is replay, not lockstep
  ([ADR-0009](docs/adr/0009-determinism-scope.md), with only Decision 3's
  canonical-Linux-only selection superseded by
  [ADR-0012](docs/adr/0012-windows-primary-platform.md)). Backed by lints that ban
  `HashMap` iteration and floating-point in the rules/sim paths.
- **Toolchain:** Rust 1.98.0 (see `rust-toolchain.toml`), edition 2021.

## Getting started

```sh
cargo build --workspace --locked
cargo test --workspace --locked
```

The count above comes from a Windows MSVC run with Rust 1.98.0. To repeat
that configuration in a fresh PowerShell session, use the following. It
reduces disk usage and limits both compilation and test concurrency.
Two QUIC handshake tests timed out in an earlier run and passed on the
four-thread run. Use the normal test profile for replay baseline checks.

```powershell
$env:CARGO_PROFILE_TEST_DEBUG = '0'
$env:CARGO_INCREMENTAL = '0'
cargo test --workspace --locked -j 4 --no-fail-fast -- --test-threads=4
```

Close that session to return to the default profile.

<details>
<summary>Run the combat scene on Windows with Godot 4.7.2</summary>

Use PowerShell from the repository root with `godot4` on PATH. As in
[CI](.github/workflows/ci.yml), register the extension before the first
import so Godot can find the session class. The extension list is a generated
file in the client's ignored cache. These steps assume a clean checkout.

```powershell
cargo build --locked -p crpg-godot --features engine
New-Item -ItemType Directory -Force apps/client/.godot | Out-Null
'res://crpg.gdextension' | Set-Content -Encoding ascii apps/client/.godot/extension_list.cfg
godot4 --headless --path apps/client --import | Out-Host
godot4 --headless --path apps/client -s res://tests/smoke.gd | Out-Host
godot4 --path apps/client res://scenes/Main.tscn
```

Expect `smoke.gd OK` before launching the interactive scene.

</details>

For a single crate, replace `<crate>` below with its package name.

```sh
cargo fmt --all -- --check
cargo clippy -p <crate> --all-targets -- -D warnings
cargo test -p <crate>
python tools/lint/deps.py
python tools/lint/determinism.py
python -m unittest discover -s tools/lint -p "test_*.py"
```

[CI](.github/workflows/ci.yml) runs `fmt`, `clippy` and tests across the
workspace on Linux and Windows, with `--locked` for Clippy and tests so the tested dependency
graph is the committed one. On Linux it also runs `cargo deny`, the
dependency-direction architecture lint (`tools/lint/deps.py`), the determinism
lint (`tools/lint/determinism.py`), and the self-tests for both lints:

```sh
python -m unittest discover -s tools/lint -p "test_*.py"
```

## Development rules

These are non-negotiable and loaded by agents every session ([AGENTS.md](AGENTS.md)):

- Only `crpg-godot` may depend on `godot`. Only `crpg-godot` may use `unsafe` —
  every other crate root carries `#![forbid(unsafe_code)]`, and the
  architecture lint fails if one does not.
- Dependency direction: `core <- data <- rules <- sim <- {net, ai, script} <- server`.
  Never import upward. Never create a cycle. Dev-, build- and target-specific
  dependencies all count, and a renamed dependency is still the crate it names.
  That sentence covers the spine; the complete, enforced edge list is the
  `ALLOWED` table in [`tools/lint/deps.py`](tools/lint/deps.py).
- See [AGENTS.md](AGENTS.md) for the per-crate collection and floating-point
  restrictions enforced by the determinism lint.
- Do not modify `crpg-contracts` or `rust-toolchain.toml`.
- Do not weaken or delete an existing test to make a build pass.
- One task = one crate.

## Documentation

- [docs/CRPG_ENGINE_SPEC.md](docs/CRPG_ENGINE_SPEC.md) — the technical specification and roadmap
- [docs/PROJECT_STATE.md](docs/PROJECT_STATE.md) — living status file
- [docs/HANDOFF.md](docs/HANDOFF.md) — how to continue work
- [docs/architecture/](docs/architecture/) — per-crate design docs (spec §15.6: a crate without one is not ready for agent work)
- [docs/adr/](docs/adr/) — architecture decision records

## License

`MIT OR Apache-2.0`, at your option — as declared in the workspace
`Cargo.toml` and enforced for dependencies by [`deny.toml`](deny.toml).
Full texts: [LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE).

<details>
<summary>Agent log</summary>


- 2026-09-05 (UTC) · opencode/muse-spark + E001/ADR-0008 · Core role now says event queue (generic substrate), sim role names the SimEvent stream; no other rows touched.
- 2026-09-06 (UTC) · opencode/muse-spark + E009 · ASCII layer diagram now says event queue in core, matching the role table; no other rows touched.
- 2026-09-06 (UTC) · opencode/gpt-5.6-sol + status accuracy · Updated the early-development summary now that `crpg-sim` and `crpg-testkit` contain the T007/T008 implementation rather than stubs.
- 2026-09-06 (UTC) · opencode/gpt-5.6-sol + E005/E020 decisions · Removed the resolved dependency/CI qualification from the next-task summary; T009a replay work is now unblocked.
- 2026-09-06 (UTC) · opencode/gpt-5.6-sol + T009c platform correction plan · Replaced the stale canonical-Linux/CLI-next status: T009c now records Windows as primary while retaining Linux headless support and must land before the replay CLI wrapper.
- 2026-09-06 (UTC) · opencode/muse-spark + T009a · Replay record/playback with its canonical-Linux golden gate is done in `crpg-testkit`; the `crpgc replay` wrapper is the next task.
- 2026-09-07 (UTC) · opencode/gpt-6-astra + T009c documentation alignment · Recorded Windows-primary and fully supported Linux headless surfaces with shared server authority and independent replay baselines. Supersedes the prior CLI-next status: T009a is uncommitted and T009c is in progress pending native verification.
- 2026-09-07 (UTC) · opencode/gpt-6-astra + T009c verification status · Updated active status from the reported passing Windows/MSVC and genuine WSL Ubuntu 24.04 Linux/GNU gates and linked the task completion record. T009c remains the priority awaiting review/merge, with T009a also uncommitted and final audit still running.
- 2026-09-07 (UTC) · opencode/gpt-6-astra + T009c final audit · Recorded the reported completed final audit and implementation/verification completion in the working tree. Review/merge remains outstanding, T009a is also uncommitted, and T009c stays ahead of T009b.
- 2026-09-07 (UTC) · opencode/big-pickle + T009a/T009c merged · Updated the status block to the merged replay harness and native golden gates; T009b's `crpgc replay` wrapper is next.
- 2026-09-07 (UTC) · opencode/big-pickle + T009b merged · Updated the status block to the merged `crpgc replay` wrapper; T010 campaign data is next.
- 2026-09-17 (UTC) · opencode/muse-spark + T010/T011a/T011b merged · Updated the status block to the merged campaign format, positioned validation, and `crpgc validate` wrapper with both gates live; T012 migration framework is next.
- 2026-09-18 (UTC) · opencode/muse-spark + T012a/doc-status catch-up · Fixed the stale Phase 1 header and the T009c review/merge residue and recorded the merged T012a data-half migration framework with T012b next.
- 2026-09-18 (UTC) · opencode/muse-spark + T012b/T013a doc-status catch-up · Updated the stale T012-next status block to the merged T012a data-half and `crpgc migrate` wrapper with T013a on branch verified and T013 next.
- 2026-09-18 (UTC) · opencode/muse-spark + T013a landed · Updated the status block to the merged T013a data-owned introspection prerequisite (PR #7) with T013 CLI next.
- 2026-09-26 (UTC) · opencode/muse-spark + T013 landed · Updated the status block to the merged T013 scaffolding/introspection CLI (PR #9) with T014 rules kernel next.
- 2026-09-26 (UTC) · opencode/muse-spark + T014 landed · Updated the status block to the merged T014 stat/modifier kernel (PR #11) with T015 dice/resolution next.
- 2026-09-27 (UTC) · opencode/muse-spark + A0 status reconciliation · Updated the status block past the stale Phase 2 pointer: T015 merged (PR #13), T016 in progress with T016a–e implemented and verified in the working tree, unmerged, and the lifecycle decision plus merge outstanding.
- 2026-09-27 (UTC) · opencode/muse-spark + T016/T017 landed · Updated the status block to the merged T016 headless combat and T017 second-ruleset abstraction proof (PR #14, `4686a73`) with T018 `crpg-net` protocol next.
- 2026-09-28 (UTC) · opencode/muse-spark + T018 landed · Updated the status block to the merged T018 lane-0 protocol + simulated transport + conformance (PR #16, `bc54896`) with T019 implemented and dual-native verified in the working tree, unmerged, and review/merge outstanding.
- 2026-09-30 (UTC) · opencode/muse-spark + T019 landed · Updated the status block to the merged T019 same-pool affordability repair (PR #17, merge `f3d1560`, 2026-09-29) with T020 history next.
- 2026-09-30 (UTC) · claude-code + T020/T021 landed bookkeeping · Updated the status block past the stale "T020 history is next" pointer to the PR #18 merge of T020/T021.
- 2026-09-30 (UTC) · claude-code + PR #20 landed · Added the six tasks merged in PR #20 to the status block.
- 2026-09-30 (UTC) · claude-code + T033 E013 · Redrew the architecture diagram to match the enforced `ALLOWED` edges and D02 placement, with the import-direction caption, closing the README half of E013.
- 2026-10-01 (UTC) · claude-code + PR #21 landed · Added the PR #21 merge and the implementation-plan link to the status block.
- 2026-10-04 (UTC) · claude-code + T023s · Added the `crpg-net-quic` layout row and a dated note on where it sits, matching the spec §2.2 note, so the crate split is visible without redrawing the diagram.
- 2026-10-06 (UTC) · opencode/muse-spark + status-docs housekeeping · Moved the status block past the stale Phase 3 pointer to the merged PR #23–#28 frontier (T023b/T023d) with per-record gate honesty; no code, dependency, or gate change.
- 2026-10-16 (UTC) · claude-code + PR #28 Windows result · Replaced "Windows run pending at the PR tip" with the green Windows/MSVC and Linux/GNU result, since the PR #28 Windows check passed (`quic` 30/30, `host_quic` 25/25).
- 2026-12-27 (UTC) · claude/opus-5.6 + user request · Rewrote the opening to explain the agent team, what went wrong and how to try the game, and replaced the stale task-by-task status block with a link to `docs/PROJECT_STATE.md`.

- 2026-12-31 (UTC) · Codex/GPT-6 + engineering review · Added a reproducible demo, evidence links and the limits of the model comparison. Aligned setup with CI.

- 2026-12-31 (UTC) · Codex/GPT-6 + README review · Linked the measured workspace count to its test configuration and added a capture from the Godot combat scene. Folded the attribution history for easier reading.

</details>
