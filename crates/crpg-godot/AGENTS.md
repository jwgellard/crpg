# crpg-godot — agent contract

Design: [`docs/architecture/crpg-godot.md`](../../docs/architecture/crpg-godot.md)
— what the crate is and how its pieces fit. This file is the working contract.
Read ADR-0033 and [T047](../../tasks/T047.md) §"Exact contract" before editing.
T047-1 landed `core/errors.rs`, `core/link.rs` and `core/client.rs`; T047-2
landed `core/authority.rs`, `BridgeCore`, the campaign walk and the
integration tests; T047b landed `src/shell.rs` and `apps/client`.

## Invariants

1. **The core is Godot-free.** No `godot` import, no FFI, no `unsafe` below
   `shell.rs`; `src/core/mod.rs` begins with `#![forbid(unsafe_code)]`. The
   crate root keeps `#![allow(unsafe_code)]` only for the shell's macro
   expansion, plus `#![warn(missing_docs)]`.
2. **One authority per session, one in-memory link.** A v2 session's
   authority is today's bridge-driven `Authority`; a v4 session's is
   `crpg_server::run`'s `HostLoop` over `LocalHost`, driven by
   `crpg_server::runner`. The client half only reads bytes delivered by
   `LocalLink` (v2) or `LocalClient` (v4) and sends encoded intents back.
   It never touches a `World`, host state or another peer.
3. **`std::`, never `core::`.** The `core` module shadows the `core` crate at
   the crate root; a bare `core::` path is a bug.
4. **A bad frame is fatal, never skipped.** Decode failure is 52, replica
   refusal 53, an unexpected transfer 54. The view keeps its last revision;
   only `close` clears the fence.
5. **Acknowledge only what the link accepted.** Frames are whole and bounded;
   a full direction refuses without changing the queue. The client never
   acknowledges. `hand_off` returns the last ordinal actually queued and stops
   at the first `LinkFull`.
6. **The revision bumps at most once per poll.** Reuse the current
   `Rc<SessionView>` when rows, active, round, ended and options are unchanged
   and the step collected no event or receipt. The new view carries only that
   step's events and receipts, oldest first.
7. **`Died` is a notice.** It never sets the `dead` column; only a health fact
   does. `encounter_ended` latches `ended`.
8. **No float, `HashMap`/`HashSet`, `Instant` or `SystemTime` in the core**
   (the runner's `SystemClock` excepted). Time is an injected `u64`
   millisecond value. Maps are `BTreeMap`.
9. **Error codes are the closed ADR-0033 §11 table.** Fatal is exactly 50–55.
   Diagnostics go in `Fault::detail`; `last_error` prefixes the code name and
   is never control flow.
10. **Options are the host's.** `legal_intents`, `legal_orders`,
    `approach_intents` and `approach_orders` are the only sources; the client
    formats labels and sends the chosen body. It decides no rule.
11. **Every poll watermarks captures.** `acknowledge_captures(last_capture())`
    runs before the options are read, or admission eventually stops.
12. **The NPC is a peer.** It reads `legal_intents`, encodes the same
    `IntentFrame` a player would, and fires at most once per poll after 600 ms.
    A retained `QueueFull` is a hold, not a rejection (`npc_results`); every
    other NPC rejection is fatal 51.
13. **One guard per entry point.** `open`/`poll`/`submit_option`/`close` wrap
    their `Live` work in `catch_unwind(AssertUnwindSafe(..))`. A panic fences
    as 55 with `PANICKED: …`; a teardown panic during a fatal fence is ignored
    and the fault's code and text stand. `Drop` runs `close`, so no panic
    escapes.
14. **The shell has exactly one hand-written `unsafe`:** `unsafe impl
    ExtensionLibrary for CrpgExtension`, under a `SAFETY:` comment block
    (K32). The user reviews that line (H-unsafe). Any other `unsafe` needs an
    ADR-0033 amendment. `godot` stays optional behind `engine` (off by
    default) and is pinned `=0.5.5`; never turn `engine` on by default.
15. **Each `#[func]` makes exactly one core call.** The shell does no
    indexing, `unwrap`/`expect` or arithmetic on GDScript values; its only
    arithmetic is the saturating millisecond conversion. `shell.rs` imports
    `crate::core::{..}` items, never the bare name `core`.
16. **v2 is frozen: v4 work goes in `client_v4.rs` and `authority/v4.rs`.**
    The v2 session, its client and every existing test keep their bytes;
    the v4 client half (`ClientV4`, the position columns, `Moved` and
    move receipts) never shares a code path with them.
17. **The bridge never ticks, pumps or drives lane 1.** A v4 session's
    server is `crpg_server::run`'s `HostLoop` on `crpg_server::runner`;
    the bridge calls no `advance`, `pump`, `ingest*`, `take_*` or
    `acknowledge_*` on the v4 host. `authority/v4.rs` and `mod.rs` name no
    such call, no `thread::spawn`, `Instant` or `SystemTime` (B-B9).
18. **`poll` never waits on the loop thread; only `close` and a fence `call`
    it.** A v4 `poll` reads legal options between cycles by `submit`ting one
    `read_options` closure and adopting its reply on a later poll, so a
    frame never blocks on the loop thread (Reading 19).
19. **Smoothing is presentation only: `smooth.rs` reads replica positions and
    writes nothing back; its time arithmetic is `i128`.** A v4 session's
    `render_positions()` interpolates each disclosed row
    `RENDER_DELAY_MS` behind the estimated server time and holds the newest
    sample without extrapolating; every other state, and every row without a
    buffer, draws the view's positions. `BridgeCore::poll` records
    `last_poll_ms` before its guard, and `ClientV4::step` feeds the smoother
    once per received frame, so a fault keeps the frames completed before it.

20. **Two NPC drivers.** `open` and `open_v4*` play the non-player side with
    the peer NPC (invariant 12); `open_v4_ai*` plays it with the server's
    `Host::drive_ai` through `ServerAiHook`: drain the NPC delivery, gate on
    the NPC peer's legal options, pace by `AiPacer` (`AI_STEP_DELAY_MS`), call
    `drive_ai` with `MVP_AI_BUDGET`, discard the report. Its actions move no
    `executions()`.

21. **`open_v4_walk*` and `open_v4_walk_rt*` are the only opens with pause rights and pool grants; `open_v4_walk*`'s AI plays turn-based turns only.** `open_v4_walk_with` and `open_v4_walk_rt_with` in `core/mod.rs` pass `WALK_RIGHTS` and one pools-only fact grant per player actor while every other open passes defaults, and their options read appends the player's `approach_intents` (`read_walk`); the walk opens reuse the `ServerAi` driver whose gate only fires on turn-based turns (the walk-rt open uses the any-mode driver below).
22. **`open_v4_walk_rt*` is the only open with `ServerAiAnyMode`, a real-time `fight_mode` and merged orders; its hook gates on `Host::ai_due`.** `open_v4_walk_rt_with` sets `NpcDriver::ServerAiAnyMode`, calls `host.set_settings` with `fight_mode: RealTime` right after `bind_area_bounds`, builds `ServerAiHook::any_mode` and marks `LiveV4.orders`, so `poll` reads `read_orders` (`read_walk`'s reply: the turn-head options and the player's `approach_intents`; then its `legal_orders`; then its `approach_orders`) instead of `read_options`.
23. **Event pages are built once in `open_prefix` and bound first thing at both host starts (T168d D-1, D-2).** `open_prefix` calls `crpg_script::campaign_interpreter(&loaded, PageVocabulary::builtin())` right after `validate`; an `Err` is `CAMPAIGN_INVALID` with the problems' text, before the encounter is chosen. `open_guarded` and `open_v4_guarded` call `host.bind_event_pages(prefix.pages, Limits::DEFAULT)` as the first call after `Host::from_history` returns `Ok`. A new open path must do both.
24. **Pages add nothing to the bridge's surface (D-3, D-4).** No `BridgeCode`, class, `#[func]`, GDScript, view or link change; `take_page_runs` is not called (the host keeps the newest 64). A campaign without pages binds an interpreter with none and plays as before.
25. **The `crpg-godot -> crpg-script` edge is approved (user, 2026-12-02, T168 Decision 1).** It is for `campaign_interpreter`, `PageVocabulary` and `Limits` only; the server keeps no campaign reading and no `crpg-data` edge.

## Definition of done for any change

```
cargo fmt --all
cargo clippy -p crpg-godot --all-targets --locked -j 2 -- -D warnings
cargo test -p crpg-godot --locked -j 2
python tools/lint/deps.py
python tools/lint/determinism.py
python -m unittest discover -s tools/lint -p "test_*.py"
```

The engine gates never run under `cargo test`. On Windows, with `Godot4` from
Git Bash (not PowerShell):

```
cargo build -p crpg-godot --features engine -j 2
cargo clippy -p crpg-godot --features engine --all-targets --locked -j 2 -- -D warnings
cargo build -p crpg-godot --features engine --locked -j 2
Godot4 --headless --path apps/client --import
Godot4 --headless --path apps/client -s res://tests/load.gd      # exit 0
Godot4 --headless --path apps/client -s res://tests/scene_sync.gd   # exit 0
Godot4 --headless --path apps/client -s res://tests/hud.gd          # exit 0
Godot4 --headless --path apps/client -s res://tests/smoke.gd        # exit 0
Godot4 --headless --path apps/client -s res://tests/movement.gd     # exit 0 (T151c)
Godot4 --headless --path apps/client -s res://tests/walk.gd         # exit 0 (T050b)
CRPG_CAMPAIGN=/no/such/dir Godot4 --headless --path apps/client -s res://tests/walk.gd   # control: exit 3
CRPG_CAMPAIGN=/no/such/dir Godot4 --headless --path apps/client -s res://tests/load.gd   # control: exit 3
Godot4 --headless --path apps/client -s res://tests/combat.gd        # exit 0 (T156c)
CRPG_CAMPAIGN=/no/such/dir Godot4 --headless --path apps/client -s res://tests/combat.gd   # control: exit 3
Godot4 --headless --path apps/client -s res://tests/enemy_ai.gd      # exit 0 (T156b)
CRPG_CAMPAIGN=/no/such/dir Godot4 --headless --path apps/client -s res://tests/enemy_ai.gd   # control: exit 3
Godot4 --headless --path apps/client -s res://tests/adventure_session.gd   # exit 0 (T157f; its E4 is the in-script control)
Godot4 --headless --path apps/client -s res://tests/adventure.gd           # exit 0 (T157g)
CRPG_CAMPAIGN=/no/such/dir Godot4 --headless --path apps/client -s res://tests/adventure.gd   # control: exit 3
Godot4 --headless --path apps/client -s res://tests/adventure_rt_session.gd   # exit 0 (T165c; its G4 is the in-script control)
Godot4 --headless --path apps/client -s res://tests/adventure_rt.gd   # exit 0 (T165d)
CRPG_CAMPAIGN=/no/such/dir Godot4 --headless --path apps/client -s res://tests/adventure_rt.gd   # control: exit 3
Godot4 --headless --path apps/client -s res://tests/adventure_rt_approach.gd   # exit 0 (T166d)
CRPG_CAMPAIGN=/no/such/dir Godot4 --headless --path apps/client -s res://tests/adventure_rt_approach.gd   # control: exit 3
Godot4 --headless --path apps/client -s res://tests/adventure_approach.gd   # exit 0 (T166g)
CRPG_CAMPAIGN=/no/such/dir Godot4 --headless --path apps/client -s res://tests/adventure_approach.gd   # control: exit 3
```

The `client` CI job runs the whole block above (the engine build, import, every script and every missing-campaign control).

## Known traps

- **The test seams are compiled out of the library.** `Probe` and the
  `#[cfg(test)]` `Authority` accessors (`host`, `player`, `npc`, `bound`,
  `npc_submitted`) exist only for `src/core/tests.rs` and its children; do not
  add a crate-level accessor or widen them to `pub`.
- **`client.rs` and `link.rs` never name `crpg_server`, `crpg_sim`,
  `EntityId` or `authority` in code.** Keep the dependency direction and the
  K31 source rule intact.
- **`submit` is a client prefix, not the full B14 order.** `BridgeCore` must
  check negative arguments, `Fenced` and `Closed` first; otherwise `close`
  plus `submit_option(-1, 0)` could return 1 instead of 3.
- **`LocalLink` capacity is per direction.** Both ends share two `Rc` queues;
  do not clone a `LinkEnd` to get two senders, and add no loss or timing policy
  here.
- **`entries()` is the only engine-facing key list.** Adding a field means
  updating the shell getters in T047b and the K9/K10 expectations together.
- **The campaign walk is a copy of the CLI's.** `crpg-cli` is bin-only;
  reusing it would pull testkit and `same-file` into the DLL. Keep the
  refusal shapes and sorted-first failure aligned with K34.
- **The fixture's opening actor is the goblin.** Initiative keys are ascending
  and the goblin's 9 sorts before the hero's 10. The default player side is
  still the first combatant's (Hero), so the default view has no player
  options on the first poll; tests that need options open with `"Goblin"`.
- **`CARGO_TARGET_DIR` or `GDRUST_MAIN_EXTENSION` set makes E1 exit 2.** The
  first moves the DLL off the `.gdextension` path; the second, if set when
  `godot-macros` compiles, suppresses the `gdext_rust_init` entry point
  (`gdextension.rs:89-95`). Unset both before building.
- **`Godot4` is a windowed program.** PowerShell neither waits for it nor sees
  its exit code: run every `Godot4 ... -s` check from Git Bash.
  `Godotconsole.exe` does not work here.
- **Run `--import` before any `-s`** (it writes `.godot/`). Its exit code is
  not a load proof; `load.gd`'s `ClassDB.class_exists` check is.
- **Memory.** The full `godot` build peaks near 3.5 GB; never run two cargo
  builds at once and always pass `-j 2`.
- **Do not widen K31's clock ban back over `shell.rs`.** It covers
  `src/core/**` only; the shell owns the one wall-clock read.
- **A `godot` or `gdextension-api` version bump touches two more places.**
  Update `apps/client/THIRD_PARTY_NOTICES` (the `client` job's notice check
  fails otherwise) and the BR-21 control's `v0\.5\.5` in the `check` job.
- **Windows script exit codes need Godot's `_console.exe`.** The plain exe is
  a GUI program: PowerShell does not wait for it and sees no exit code. CI
  uses the official `Godot_v4.7.2-stable_win64_console.exe`, which finds its
  engine by file name, so keep both exes under their shipped names.
- **CI must not set `CARGO_TARGET_DIR`.** The `.gdextension` path and the
  artifact both expect the DLL at `target/debug`.
- **A proxy frees with `remove_child` then `queue_free`.** `queue_free` alone
  leaves the dying child in place until frame end: `proxy_count()` overcounts
  and Godot renames a same-frame re-spawn `@Node3D@…`.
- **`MeshInstance3D` has no `modulate`.** The dead tint is
  `material_override` on the mesh plus `modulate` on the `Label3D`; keep the
  override object when re-syncing so idempotence sees the same tint.
- **Side colour vs dead tint live in different overrides (T048b).** The
  per-side `StandardMaterial3D` is a surface-0 override
  (`set_surface_override_material(0, …)`), never `material_override`, which the
  dead grey owns and must keep so it wins while dead and restores the side
  colour when cleared. The lift is on the `Mesh` child only
  (`mesh.position.y = height / 2`), never the proxy node, so the label's local
  `y = 1.2` and every S1–S14 proxy-position assertion stay valid.
- **GDScript `"\."` is a parse error.** The source-rule case must use a raw
  string (`r"view\.…"`) for its regex.
- **A GDScript runtime error in a typed function returns that type's default,
  not `null`.** A runtime error inside a function declared `-> String` makes
  the call return `""`, so a crashed helper that reports success by `""` would
  read as a pass. Test functions therefore report success with an explicit
  `"PASS"` token and the runners fail on anything that is not the `String`
  `"PASS"`.
- **`_ready` does not run during `SceneTree._initialize`.** The root is not yet
  in the tree, so a node added there gets `_ready` only on the first frame. A
  node tree that the cases drive must be built in `_init` (`CombatHud.gd` is).
- **`find_child` on nodes built in code needs `owned = false`.** With the
  default `owned = true` it finds nothing, because code-built nodes have no
  owner: `find_child(name, true, false)`.
- **`RichTextLabel.append_text` parses BBCode and leaves `.text` empty**, even
  with `bbcode_enabled` false, so the log cannot be read back and `[b]` is
  mangled. Set `.text` from a line buffer instead.
- **A `-> String` function that hits a runtime error returns `""`.** Runners and
  cases therefore compare against an explicit sentinel (`"PASS"`, `"ok"`) and
  fail on anything else, including `""` and `null`; `hud.gd` exits 6 on that.
- **No ruleset under `campaigns/fixtures` may declare `movement`.** The
  `absent_movement_is_unchanged` suite pins that every fixture is movement-free;
  build the MOVE variant at test time by inserting the movement field into
  `minimal-d6.json` (as `authority/v4/tests.rs` does), never check it in.
- **`movement.gd` builds MOVE itself and polls until conditions.** It copies
  BASIC to `user://t151_move/` and inserts the movement line before the one
  `"name": "fixture.minimal-d6",` line (exit 5 if it is not found exactly
  once). A view keeps its receipts until the next revision, so a second
  receipt is awaited as "a later revision with receipts", never "receipts
  non-empty". `Godot4 --import` may segfault on this machine; the `-s` runs
  still work, and the `*.uid` files it writes are not committed.
- **A real-time open needs a ruleset with `round_ticks`; the walk campaign
  lives outside `campaigns/fixtures` because no fixture may declare
  `movement`.** `open_v4_rt*` on `combat_basic` answers `25`
  `ModeUnsupported`; use `campaigns/demo/walk`, and keep its ids the
  fixture's plus the one second-Hero placement.
- **`SceneSync.gd` may call only `view.net_ids/names/sides/dead` (S13): draw
  positions outside it.** `Walk.gd` writes each proxy's `position` after
  `sync` in the same `_process`; a `place(view, ..)` inside `SceneSync.gd`
  fails `scene_sync.gd`.
- **A `Control` drawn over the 3D view swallows clicks unless its
  `mouse_filter` is `MOUSE_FILTER_IGNORE`.** `Feedback.gd`'s bars and numbers
  are `Control`s on a `CanvasLayer` above the scene; the default filter would
  eat the left press before `Pick._unhandled_input` sees it. `combat.gd` F1/F3
  pin the filter.
- **`open_v4_ai` is turn-based only: the gate is the NPC peer's legal
  options, which real time never has.** A real-time AI open needs its own
  gate as a new `NpcDriver` variant; do not reuse `ServerAiHook`'s.
- **`mod.rs`'s hook match ends in `(_, _)` the peer NPC: a new driver needs
  its own arm before it.** `ServerAiAnyMode` would otherwise be driven by
  the peer NPC and the goblin would never act in real time.
- **A child's `_unhandled_input` runs before its parent's: switch it off in the
  parent's `_ready`.** `Adventure.tscn` keeps `Pick` as a child for `pick_proxy` and
  `attack`, but routes the click itself; `Adventure._ready` calls
  `$Pick.set_process_unhandled_input(false)` (a child's `_ready` runs first, so the
  parent's call is the last word), or `Pick` would also attack on every walking click.
- **A future save/load path must bind pages before the host's first
  operation.** `crpg-godot` has no save or load today, and a restored host is
  unbound (pages and runs are never saved); rebuild with
  `campaign_interpreter` and call `bind_event_pages` first thing, or a death
  the host commits first never reaches the pages. The fixture
  `tests/fixtures/combat_pages` stays out of `campaigns/fixtures/`, where
  `crpg-data`'s campaign-index test counts five roots.

Agent log:

- 2026-11-02 (UTC) · opencode-go/deepseek-v4.1-flash + T047-1 · Wrote the working contract for the first core modules: Godot-free/one-authority invariants, gate list, and the temporary dead-code allowance plus B14-prefix trap, so T047-2 extends rather than reopens them.
- 2026-11-02 (UTC) · opencode-go/deepseek-v4.1-flash + T047-2 · Completed the working contract: removed the temporary dead-code allowance, added the capture watermark, NPC-peer and panic-guard invariants, the campaign-walk copy and fixture-opening traps, so the finished core is not extended as if the authority half were still missing.
- 2026-11-02 (UTC) · claude-code/sonnet-5.5 + T047b · Added the shell invariants (the one `unsafe`, one core call per `#[func]`), the engine gates and the Windows/Godot traps found while building the load test.
- 2026-11-02 (UTC) · claude-code/sonnet-5.5 + T047c · Added three CI traps: the notice and BR-21 pin on a godot bump, the console exe for exit codes on Windows, and no `CARGO_TARGET_DIR` in CI.
- 2026-11-03 (UTC) · opencode-go/deepseek-v4.1-flash + T048 · Added the `scene_sync.gd` engine gate and the four GDScript traps the reconcile hit: the `remove_child`+`queue_free` free, `MeshInstance3D` having no `modulate`, raw-string regexes, and a runtime error returning `null` from the runner's `run`.
- 2026-11-07 (UTC) · opencode-go/deepseek-v4-pro + T048-fix · Corrected the runtime-error trap: a Godot 4.7.2 probe showed a `-> String` function that crashes returns `""`, not `null`, so the scene-sync cases now report success with an explicit `"PASS"` token and the runners fail on anything else.
- 2026-11-07 (UTC) · claude-code/sonnet-5.5 + T051 · Added the `hud.gd` engine gate and four GDScript traps (`_ready` vs `_initialize`, `find_child` ownership, `append_text`, the `""` sentinel) found while building the HUD cases.
- 2026-11-07 (UTC) · opencode-go/deepseek-v4-pro + T048b · Added the side-colour/dead-tint override trap and the mesh-only lift rule, so future work keeps the surface override out of `material_override` and the proxy node at `y = 0`.
- 2026-11-19 (UTC) · opencode-go/muse-spark-1.3-contributor + T151a · Froze v2 for the v4 work: new protocol v4 code goes in `client_v4.rs` and `authority/v4.rs`, so the v4 client half lands without touching the v2 session or its tests.
- 2026-11-19 (UTC) · opencode-go/deepseek-v4-pro + T151b · Added the run-loop invariants (the bridge never ticks, pumps or drives lane 1; `poll` never waits on the loop thread) and amended invariants 2 and 8 for the per-session authority and the runner's `SystemClock`, plus the MOVE fixture trap, so T151c extends the v4 session rather than re-deriving it.
- 2026-11-21 (UTC) · claude-code/sonnet-5.5 + T151c · Added the `movement.gd` and `smoke.gd` engine-gate lines and the trap that `movement.gd` builds MOVE at test time and waits for a later revision for the second receipt.
- 2026-11-22 (UTC) · claude-code/sonnet-5.5 + T050a · Added the trap that a real-time open needs `round_ticks` and that the walk campaign lives outside `campaigns/fixtures` because no fixture may declare `movement`.
- 2026-11-22 (UTC) · claude-code/sonnet-5.5 + T050b · Added the `walk.gd` engine gate and its control to the gate block, and the trap that positions are drawn outside `SceneSync.gd` (S13).
- 2026-11-22 (UTC) · opencode/deepseek-v4.1-flash-free + T049a · Added invariant 19: smoothing is presentation only, `smooth.rs` writes nothing back and its time arithmetic is `i128`, with the poll/step feed points that make a fault keep the frames before it.
- 2026-11-22 (UTC) · claude-code/sonnet-5.5 + T156c · Added the `combat.gd` engine gate and its control to the gate block, and the trap that a `Control` over the 3D view must ignore the mouse or it swallows the click `Pick.gd` needs.
- 2026-11-22 (UTC) · claude-code/claude-sonnet-5-5 + T156a · Added invariant 20 (two NPC drivers) and the turn-based-only trap for `open_v4_ai`, so the peer NPC and the server AI are not mixed up.
- 2026-11-22 (UTC) · claude-code/claude-sonnet-5-5 + T156b · Added the `enemy_ai.gd` engine gate and its control to the gate block, so the shell's `open_v4_ai` and the default scene's server-AI enemy have a local engine proof.
- 2026-11-28 (UTC) · claude-code/claude-sonnet-5-5 + T157f · Added the `adventure_session.gd` engine gate to the gate block: it proves the shell's `open_v4_walk`, `request_mode`, `movement` and `movement_max` and reads no environment, so its control is a case inside it, not a missing campaign.
- 2026-11-28 (UTC) · opencode-go/muse-spark-1.3-contributor + T157e docs · Appended invariant 21 pinning the walk open as the only pause-rights and pool-grant open with turn-based-only AI, enforced in `core/mod.rs`.
- 2026-11-28 (UTC) · claude-code/claude-sonnet-5-5 + T157g · Added the `adventure.gd` engine gate with its control to the gate block, and the trap that a child's `_unhandled_input` runs before its parent's, so `Adventure.tscn` switches `Pick`'s own handler off in its `_ready`.
- 2026-11-28 (UTC) · claude-code/claude-sonnet-5-5 + T164 · Dropped "local only" from the gate block and said the `client` CI job runs the whole block, because T164 moved every engine gate and control into that job.
- 2026-11-29 (UTC) · opencode-go/deepseek-v4.1-flash + T165b · Amended invariant 21 and added invariant 22 for the walk-rt open (real-time `fight_mode`, `ServerAiAnyMode`, `ai_due` gate, merged orders), plus the trap that the hook match's `(_, _)` arm silently plays the peer NPC, so a new driver gets its own arm first.
- 2026-11-29 (UTC) · claude-code/sonnet-5.5 + T165c · Added the `adventure_rt_session.gd` engine gate to the gate block: it proves `open_v4_walk_rt` and `option_actors` and reads no environment, so its control is a case inside it.
- 2026-11-29 (UTC) · opencode-go/deepseek-v4.1-flash + T165d · Added the `adventure_rt.gd` engine gate and its missing-campaign control to the gate block, so the real-time adventure scene has a local engine proof and a refusal proof beside the session gate.
- 2026-11-29 (UTC) · opencode-go/deepseek-v4.1-flash + T166c · Amended invariants 10 and 22 for the walk-up twins: the four host reads are the only option sources, and `read_orders` appends the player's `approach_orders` after `legal_orders`, so the far-goblin click is documented as the merged read it now is.
- 2026-11-30 (UTC) · opencode-go/deepseek-v4.1-flash + T166d · Added the `adventure_rt_approach.gd` engine gate and its missing-campaign control to the gate block, so the far-goblin click that walks hero 1 in and strikes has a local engine proof beside the existing real-time gates.
- 2026-11-30 (UTC) · opencode-go/deepseek-v4.1-flash + T166f · Amended invariants 21 and 22 for the turn-based walk-up twins: both walk opens' options read appends the player's `approach_intents` through `read_walk`, and the walk-rt merged read starts from it, so the far-goblin click is documented as one move plus a strike.
- 2026-11-30 (UTC) · opencode-go/deepseek-v4.1-flash + T166g · Added the `adventure_approach.gd` engine gate and its missing-campaign control to the gate block, so the turn-based far-goblin click — one move plus one strike in the hero's turn — has a local engine proof beside the real-time one.
- 2026-11-30 (UTC) · claude-code/sonnet-5.5 + T166i · Logged that `poll_v4_guarded` steps the client with `ClientV4::step_on_head`, which withdraws options whose actor is not the replica head in the same rebuild (an async options read can predate a head change); plain `step` still shows whatever options it is handed.
- 2026-12-06 (UTC) · claude-code/sonnet-5.5 + T168d · Added invariants 23-25 (pages built once in `open_prefix`, bound first at both host starts, no bridge surface change, the approved `crpg-script` edge) and the trap that a future save/load path must bind pages before the first host operation.
