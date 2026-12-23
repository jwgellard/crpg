# CRPG engine — agent rules

Rust workspace. Simulation core has NO game-engine dependency.

## Non-negotiable
- Platform invariant ([ADR-0012](docs/adr/0012-windows-primary-platform.md)):
  `x86_64-pc-windows-msvc` is primary for development, product, release gates,
  and behavioural baselines (client, editor, embedded single-player server,
  dedicated server, CLI). `x86_64-unknown-linux-gnu` is fully supported for
  dedicated server, headless CLI/tooling, server-side extensibility, and tests;
  platform-specific failures are defects, not best effort. Linux GUI builds
  are not promised; Linux headless support must not depend on Godot.
- One platform-neutral authoritative server implementation serves Windows
  embedded single-player and Windows/Linux dedicated hosts. In-memory
  transport preserves the authority boundary: clients cannot mutate
  authoritative state directly.
- Keep OS-specific process, filesystem, service, and presentation logic above
  `crpg-core`, `crpg-rules`, and `crpg-sim`; no OS-specific branches in those
  crates. This architectural rule grants no platform dependency permission.
- Replay determinism is exact-build, not cross-platform lockstep. Windows and
  Linux must compare their own independently generated target-scoped goldens
  with the pinned toolchain, normal test profile, and default features, never
  each other's hashes. Select gates at compile time, never by runtime OS;
  no tolerance or missing-baseline skips. Re-baselines require review.
- Only `crpg-godot` may depend on `godot`. Only `crpg-godot` may use `unsafe`;
  every other crate root carries `#![forbid(unsafe_code)]` and `deps.py` fails
  if one does not. Every crate root counts, `src/bin/*.rs` included.
- Dependency direction: core <- data <- rules <- sim <- {net, ai, script} <- server.
  Never import upward. Never create a cycle. That line is the spine, not the
  whole rule — the complete, enforced edge list is the `ALLOWED` table in
  `tools/lint/deps.py`, and a crate missing from it is itself a failure.
  Everything counts as an import: `[dependencies]`, `[dev-dependencies]`,
  `[build-dependencies]`, and the same three under any `[target.*]` block. A
  renamed dependency (`x = { package = "godot" }`) is the crate it names, not
  the key it is filed under.
- `crpg-testkit` is an integration consumer, not a dependency of the layers it
  tests. It may depend down through `crpg-sim`; `crpg-core`, `crpg-data`,
  `crpg-rules`, and `crpg-sim` must not depend on it, including for tests.
  Their cross-layer integration tests live in `crpg-testkit`. A higher crate
  may dev-depend on testkit only when every normal dependency testkit brings is
  already a legal dependency of that crate and testkit does not depend back on
  it. `tools/lint/deps.py`'s explicit `ALLOWED` table remains authoritative.
- No `HashMap`/`HashSet` in `crpg-core`, `crpg-rules`, `crpg-sim`, `crpg-ai`
  or `crpg-game` — use `IndexMap`/`BTreeMap`.
- No `f32`/`f64` in `crpg-core`, `crpg-rules` or `crpg-ai` — use integers or
  `Fx16_16`. `crpg-sim` and `crpg-game` may use `f32` for spatial positions
  only (spec §2.4), never in a rules path. `f64` is banned in `crpg-sim` and
  `crpg-game` as well (E006-A, ADR-0039 A3.2); the determinism lint enforces
  it as `no-f64`.
- The two bans above apply to doctests as well as to `tests/` and `#[cfg(test)]`
  modules. A doctest is compiled and run; `determinism.py` scans inside doc
  fences for exactly that reason.
- Do not add dependencies without being asked.
- Do not modify `crpg-contracts` or `rust-toolchain.toml`.
- Do not weaken or delete an existing test to make a build pass. Stop and say so.

## Working rules
- One task = one crate. If a task needs two crates, stop and say so.
- Finish only when the task file's stated command passes.
- The first task that puts real code in a crate also writes
  `docs/architecture/<crate>.md` and the crate's `AGENTS.md`. Spec §15.6: a
  crate with no architecture doc is not ready for agent work. Later tasks in
  that crate extend both rather than starting new ones. See
  `docs/architecture/README.md` for what belongs in which file — an ADR is
  *why*, an architecture doc is *what*, an `AGENTS.md` is *how to work on it*,
  and copying between them is how they come to disagree.
- Before finishing, run every gate CI runs — `--all-targets` matters, because
  CI lints test code and a bare `-p <crate>` does not:

```
cargo fmt --all
cargo clippy -p <crate> --all-targets -- -D warnings
cargo test -p <crate>
python tools/lint/deps.py
python tools/lint/determinism.py
python -m unittest discover -s tools/lint -p "test_*.py"
```

- The lint self-tests are in that list on purpose. The lints are what enforce
  the non-negotiables above, so a change that defangs one has to fail
  somewhere, and this is where.
- Every agent edit to documentation signs itself in the same file and commit:
  `YYYY-MM-DD (UTC) · <harness/model> + <task or reason> · 1–2 sentence why`.
  Appends carry their own entry; an append without one fails the rule. Never
  rewrite or delete a prior entry; supersede by appending. Human edits need no
  entry; never forge a human entry.

## Note
- "Godot4" is available in PATH CLI
- Project status (what is merged, what is next) lives in
  `docs/PROJECT_STATE.md` (handover at the top) and `tasks/BACKLOG.md`.
  Delegation follows `docs/AGENT_TEAM_PLAN.md` (D28). The merged-task log
  that used to be here moved to `docs/PROJECT_STATE.md` on 2026-10-16.

## Agent log

- 2026-09-05 · opencode/big-pickle · Established the documentation attribution rule: all agent edits to .md files must carry date/agent/reason signature to keep history auditable and prevent silent doc drift.
- 2026-09-06 (UTC) · opencode/muse-spark + E006-A · Banned `f64` in `crpg-sim` (`f32`-spatial only); the determinism lint enforces it as `no-f64`.
- 2026-09-06 (UTC) · opencode/gpt-5.6-sol + E005 decision · Ratified testkit as a one-way integration consumer: lower simulation layers keep self-contained tests, while their cross-layer tests live in testkit.
- 2026-09-07 (UTC) · opencode/gpt-6-astra + T009c documentation alignment · Added ADR-0012's platform, authority, portability, and replay invariants without granting dependencies or OS-specific substrate logic. These are policy requirements, not a claim that T009c gates have been verified.
- 2026-09-07 (UTC) · opencode/gpt-6-astra + T009c verification status · Recorded the reported passing native gates and linked the completion record without changing platform invariants. Both tasks remain uncommitted, T009c retains priority before T009b, and review/merge and final audit remain outstanding.
- 2026-09-07 (UTC) · opencode/gpt-6-astra + T009c final audit · Recorded the reported final audit completion and completed working-tree implementation/verification without changing platform invariants. Both tasks remain uncommitted, review/merge is outstanding, and T009c remains the priority before T009b.
- 2026-09-07 (UTC) · opencode/big-pickle + T009a/T009c merged · Updated the note to the merged state: both tasks landed on `master` in `bb9a702` with native gates and final audit complete; T009b is next.
- 2026-09-07 (UTC) · opencode/big-pickle + T009b merged · Updated the note to the merged state: `crpgc replay` landed on `master` with both native gates green; T010 campaign data is next.
- 2026-09-18 (UTC) · opencode/muse-spark + T012a/doc-status catch-up · Updated the note past the stale T010-next pointer to the merged T010/T011a/T011b/T012a state with T012b next.
- 2026-09-18 (UTC) · opencode/muse-spark + T012b/T013a doc-status catch-up · Updated the note past the stale T012b-next pointer to the merged T012b/S001 state with T013a on branch verified and T013 next.
- 2026-09-18 (UTC) · opencode/muse-spark + T013a landed · Updated the note to the merged T013a data-owned introspection prerequisite (PR #7, `e84b13e`) with T013 CLI next.
- 2026-09-26 (UTC) · opencode/muse-spark + T013 landed · Updated the note to the merged T013 scaffolding/introspection CLI (PR #9, `9a6304f`) with T014 rules kernel next.
- 2026-09-26 (UTC) · opencode/muse-spark + T014 landed · Updated the note to the merged T014 stat/modifier kernel (PR #11, `18145d4`) with T015 dice/resolution next.
- 2026-09-27 (UTC) · opencode/muse-spark + T016/T017 landed · Updated the note to the merged T016 headless combat and T017 second-ruleset abstraction proof (PR #14, `4686a73`) with T018 `crpg-net` protocol next.
- 2026-09-28 (UTC) · opencode/muse-spark + T018 landed · Updated the note to the merged T018 lane-0 protocol + simulated transport + conformance (PR #16, `bc54896`) with T019 implemented and verified in the working tree, unmerged, and T020 next.
- 2026-09-30 (UTC) · opencode/muse-spark + T019 landed · Updated the note to the merged T019 same-pool affordability repair (PR #17, merge `f3d1560`, 2026-09-29) with T020 history next.
- 2026-09-30 (UTC) · claude-code + T020/T021 landed bookkeeping · Updated the note to the PR #18 merge of T020/T021, replacing the stale "T020 next" pointer and deferring open review items to the backlog rather than restating them.
- 2026-09-30 (UTC) · claude-code + PR #20 landed · Updated the note to the PR #20 merge of the six post-T018 tasks, deferring open items to the backlog.
- 2026-10-01 (UTC) · claude-code + PR #21 landed · Updated the note to the PR #21 merge and linked the implementation plan, deferring task status to the backlog.
- 2026-10-16 (UTC) · claude-code + D28f · Moved the merged-task status log from the Note to `docs/PROJECT_STATE.md`, leaving a pointer that also names the adopted delegation plan, because this file loads into every agent session and rewriting it at each merge restarted every agent's prompt cache.
- 2026-11-15 (UTC) · opencode-go/deepseek-v4.1-flash + T152 · Put `crpg-ai` under the determinism lint's full float ban and every `both` rule, and named it in both root bans, because AI decisions feed the authoritative simulation and need exactly the rules `crpg-nav` has (ADR-0036 V1).
- 2026-12-23 (UTC) · claude-code/sonnet-5.5 (implementer) + T193a · Added `crpg-game` to the `HashMap`/`HashSet` ban and the `f32`-spatial, no-`f64` rule, because the determinism lint now scans it (ADR-0039 A3.2).
