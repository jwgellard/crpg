# crpg-godot — architecture

The Godot presentation bridge (spec §9, ADR-0033). It is the only crate allowed
to depend on `godot` or to carry `unsafe`. The design splits in two: a
Godot-free core that builds and tests headless on Windows and Linux, and a thin
gdext shell that converts values and calls the core.

**State after T047b (2026-11-02):** the Godot-free core is complete and the
thin gdext shell (`src/shell.rs`, behind the off-by-default `engine` feature)
and the `apps/client` load test exist. T047-2 completed the core:
`core/errors.rs` (the closed code table and host-fault mapping), `core/link.rs`
(the bounded in-process two-ended link), `core/client.rs` (replica
application, immutable view revisions, rows, turn, options, receipts and
intent submission), `core/authority.rs` (the campaign walk, the embedded
`Host`, the NPC driver, the delivery hand-off and the presentation tables) and
`core/mod.rs` (`BridgeCore`, `open`/`poll`/`submit_option`/`close`, the panic
guard and the fatal fence) exist.

## Position

`crpg-godot` sits above `crpg-server`, `crpg-net`, `crpg-sim` and `crpg-core`.
It owns presentation only: no rule, wire format, host policy, campaign loader
or engine type may move into it. The authority runs in-process behind
`LocalLink`; the client cannot mutate it.

## Modules

- `core/mod.rs` — `#![forbid(unsafe_code)]`; private module declarations and
  public re-exports (`BridgeCode`, `SessionView`, `ViewEvent`, `ViewReceipt`,
  `ViewValue`, `BridgeCore`). Never write a bare `core::` path: the module
  shadows the `core` crate. `BridgeCore` holds one `State` (`Closed`,
  `Open(Box<Live>)`, `Fenced(code)`), the current `Rc<SessionView>` and the
  `last_error` text. Every `open`/`poll`/`submit_option`/`close` runs its
  `Live` work inside `catch_unwind(AssertUnwindSafe(..))`; `open_on` takes a
  caller link so tests can inspect both queues.
- `core/errors.rs` — `BridgeCode` (20 stable numbers from ADR-0033 §11,
  `name()` upper-case, `is_fatal()` exactly 50–55), `Fault` (code + detail)
  and `host_fault` (`Closed` → 50, every other `HostError` → 51).
- `core/link.rs` — `LocalLink` owns two independent FIFOs of whole frames, each
  capped at `cap` (default `LINK_FRAMES`, the host's per-peer egress depth,
  128). `authority_end()` sends down and receives up; `client_end()` sends up
  and receives down. A full queue returns `LinkFull` and changes nothing;
  `recv` is FIFO or `None`.
- `core/client.rs` — `Client` owns one `ReplicaWorld`, the current
  `Rc<SessionView>`, the offered options, the pending sequence and the next
  sequence. `step` drains the down queue, decodes (`52` on failure), applies
  (`53` on refusal), collects events/receipts and rebuilds the view at most
  once per call. `submit` validates the client-owned prefix of B14 and sends
  at most one encoded intent.
- `core/authority.rs` — `WalkFs`/`RealFs`/`collect_campaign` (a private copy
  of the CLI walker: no link following, sorted encoded-byte DFS, non-UTF-8
  names refused, classifier errors `21`, filesystem errors `20`);
  `check_binding` (`25`); `Presentation` (D8's name/side/ability resolution);
  `Authority` (the `Host`, both peer handles, the NPC side map, the pacer, the
  in-flight sequence and the recorded `(EntityId, placement)` order);
  `hand_off`, `npc_results`, `choose_npc` and `NpcPacer`; and the open helpers
  `SpecParts`, `grants`, `ruleset_abilities`, `first_encounter` and
  `presentation_tables`.

- `shell.rs` — private, compiled only with `--features engine`. One
  `unsafe impl ExtensionLibrary for CrpgExtension` (the crate's only
  hand-written `unsafe`), `CrpgSession` (a `RefCounted` holding a `BridgeCore`
  and the `Instant` taken when `open` returns 0) and `CrpgView` (a `RefCounted`
  wrapping one `Rc<SessionView>`; `no_init`). Each `CrpgSession` function
  converts its arguments and makes exactly one core call; `poll` passes
  `u64::try_from(elapsed().as_millis()).unwrap_or(u64::MAX)` as the single time
  source and `Host::tick` is never called. `view()` returns a new `CrpgView`
  per call. `CrpgView` getters return `i64`, `bool`, `PackedInt64Array`,
  `PackedByteArray`, `PackedStringArray` or `Array<VarDictionary>` (built from
  `entries()`, so a new field is added in one place).

## Flow in this half

1. `BridgeCore::open` checks the arguments (`3`) and the state (`2`), then
   walks the campaign (`20`/`21`), parses the compile-time engine version,
   loads and validates (`21`), selects the encounter (`22`/`23`), assembles
   the `EncounterSpec`, starts a `HistoryWorld`, checks the placement binding
   (`25`), picks or validates the player side (`24`), acknowledges the start
   journal, wraps the host, binds both peers with full disclosure (player as a
   snapshot peer, NPC as a plain peer), builds both presentation tables and
   creates the client. On success the view is empty revision 0 and
   `last_error` is cleared; nothing is retained on failure.
2. `BridgeCore::poll` runs the authority step, then the client step, then
   publishes the client's view. `0` is a clean poll, `30` means an upstream
   frame was refused or a failure-budget reply was dropped, and `50`–`55`
   fences.
3. The authority step drains the player's frames into `ingest`, drives the NPC
   (`legal_intents` → pacer → `choose_npc` → one encoded intent), pumps,
   folds the pump's NPC results, hands the player's delivery to the link,
   acknowledges the NPC's delivery unread, watermarks captures and finally
   reads the player's next options.
4. The client step decodes and applies every queued frame; a bad frame is
   fatal and is never skipped.
5. The view is rebuilt from `replica.entities()` and `turn()`: rows ascending
   by `NetId`, health-known flags, live active filter, host-ordered labels.
   The revision becomes `previous + 1` when this step collected any event or
   receipt, or when rows/active/round/ended/options differ. Otherwise the
   previous `Rc`, with its own events and receipts, is kept unchanged.
   On a v4 session `poll` then withdraws the options when the replica names a
   head and an option's actor is not that head (T166i): the options read is
   asynchronous and can predate the delta that moved the head, so the view
   shows no options until a reply taken for the new head lands.
6. `submit_option` checks negative arguments (`3`), the fence (`c`), `Closed`
   (`1`), stale revision (`4`), index (`6`) and pending (`5`), encodes, then
   sends. A full link is `30`; only success advances `seq` and sets pending.

## View contract

Every slice has `net_ids().len()` entries. Missing presentation rows produce
`""`, never a panic. Unknown health is `(0, 0, known 0, dead 0)`; a `Died`
notice never sets `dead`. `encounter_ended` latches `ended`. `entries()` keys
start with `"kind"` for events and are `seq, applied, code` for receipts.

## Errors, fence and panic policy

Every non-zero result sets `last_error` to `NAME` or `NAME: detail`; only a
successful `open` clears it. A fatal fault (`50`–`55`) records its code and
text, replaces the state with `Fenced(code)` and shuts the host down and drops
the `Live` inside one ignored `catch_unwind`, so a panic during teardown
cannot change the fault. The view keeps its last revision. `close` is
idempotent, always ends `Closed` with the empty revision-0 view, keeps the
last error text, and turns a teardown panic into `PANICKED: …` without
fencing. A panic caught in `open`/`poll`/`submit_option` fences as `55` with
`PANICKED: <payload>`; `Drop for BridgeCore` runs `close`, so no panic
escapes. `#[cfg(test)] Probe` injects a panic at each boundary and at
`Live::drop`; it is compiled out of the library.

## FFI, pins and build (T047b)

- **Pins.** `godot = "=0.5.5"` with `features = ["api-4-7"]`, optional, behind
  `engine = ["dep:godot"]` (off by default, so `cargo test` and the headless
  server build never compile or link Godot). `api-4-7` reads the vendored
  `gdextension-api` 0.5.1 JSON (4.7.0 stable, single precision) and needs no
  Godot binary at build time. The engine used to load it is
  `4.7.2.stable.official.ed1daf0bf` (ADR-0001 pin). The lock gains exactly 13
  packages: `godot`, `godot-core`, `godot-ffi`, `godot-bindings`,
  `godot-codegen`, `godot-macros`, `godot-cell`, `gdextension-api`, `glam`,
  `heck`, `nanoserde`, `nanoserde-derive`, `venial`.
- **`[lib]`** is `crate-type = ["cdylib", "rlib"]`: the `cdylib` is the DLL the
  engine loads, the `rlib` is what tests and other crates link.
- **Build.** `cargo build -p crpg-godot --features engine --locked -j 2`
  writes `target/<profile>/crpg_godot.dll`. `apps/client/crpg.gdextension`
  points at it with `res://../../target/{debug,release}/crpg_godot.dll`,
  entry symbol `gdext_rust_init`, `compatibility_minimum = 4.7`,
  `reloadable = false`.
- **Load proof.** `apps/client/tests/load.gd` (E1) is a `SceneTree` script:
  `Godot4 --headless --path apps/client --import`, then
  `Godot4 --headless --path apps/client -s res://tests/load.gd` must exit 0.
  It exits 2 when `ClassDB.class_exists("CrpgSession")` is false (the `--import`
  exit code proves nothing about the DLL) and 3 on the first failed check;
  `CRPG_CAMPAIGN` pointing at a missing directory is its control (exit 3).
  The measured ladder step, build time and memory, the working `.gdextension`
  keys and the thread observation are in `tasks/T047b-completion.md`.

## The one `unsafe` (H-unsafe)

`#[gdextension]` requires `unsafe impl ExtensionLibrary` to confirm the opt-in
to godot-rust's safety model. The comment block above it in `shell.rs` states
why the opt-in is upheld: Godot loads the library once; only `CrpgSession` and
`CrpgView` are registered and they use gdext's checked conversions with no raw
pointer; `experimental-threads` is off, so gdext asserts main-thread access;
and this is the only hand-written `unsafe`. Macro expansion adds
`#[unsafe(no_mangle)] unsafe extern "C" fn gdext_rust_init` and similar, which
is why the crate root keeps `#![allow(unsafe_code)]`; `core/mod.rs` begins with
`#![forbid(unsafe_code)]`. `tests/source_rules.rs` K32 counts `unsafe` tokens in
`lib.rs` and `shell.rs` (comments stripped): exactly one, on that impl, under a
`SAFETY:` comment block. Any other `unsafe` needs an ADR-0033 amendment.

## Client (T047d)

`apps/client` is the terminal-free slice: `Godot4 --path apps/client` opens
`scenes/Main.tscn`, whose root `Main.gd` owns one `CrpgSession` and drives the
whole view. All of it is presentation; the options and ids come from the
bridge, and the scene decides no rule (ADR-0033 §14).

- **`scripts/Main.gd`** (`Node3D`) exposes `session`, `seen`, `view`, and
  `choose(i)` → `session.submit_option(seen, i)`. `_ready` instantiates
  `CrpgSession` and calls `open_v4_ai` (fixture, default side, seed 1); `_process`
  makes exactly one `poll()` and, when the revision changes, updates `seen` and
  calls `Proxies.sync(view)` and `Hud.sync(view)`. A 30 (intent refused) is a
  notice shown in the log and processing continues; any other non-zero code
  sets `stop_code`, shows `last_error()` and stops polling, since only `close`
  leaves a fence. `_exit_tree` calls `close()`. `open_code`/`stop_code` are
  read by the smoke test so a failed open is not mistaken for a slow turn.
- **`scripts/SceneSync.gd`** keeps no revision state: `sync(view)` reconciles
  the view's rows against the live `proxy_<id>` map whatever the revision, so
  `Main.gd` stays the only gate. `plan(ids)` is a pure diff into three disjoint
  ascending lists: despawn (live ids absent), spawn (ids with no proxy) and
  refresh (ids that keep theirs). `sync` frees every despawn with
  `remove_child` then `queue_free` (a same-frame re-spawn keeps its name),
  spawns the rest, then rewrites each row's position, mesh, name and dead tint
  and moves it to child `i`. A proxy holds exactly a `Mesh` `MeshInstance3D`
  and a billboarded `Label` `Label3D` at `y = 1.2`. The first side ever seen is
  a capsule and every other side a box, with `x = 3 × side index`,
  `z = 1.5 × rank within that side`, `y = 0`; the side order is
  first-appearance order and changes only through `clear()`, which frees
  everything for a session boundary. T048b lifts only each proxy's `Mesh`
  child by half its height (`mesh.position.y = height / 2`: capsule `0.6`, box
  `0.5`) while the proxy node keeps `y = 0`, so the mesh's lower extent rests
  on the ground and the label's local `y = 1.2` is unchanged. Each side's mesh
  also carries a `StandardMaterial3D` surface-0 override from a four-entry
  `SIDE_COLORS` palette — `Color(0.20, 0.60, 1.00)`, `(1.00, 0.35, 0.20)`,
  `(0.25, 0.85, 0.45)`, `(0.75, 0.45, 0.95)` (alpha 1) — indexed by the side
  index with a mod-4 wrap. A dead row stays in place, greyed: its
  `material_override` is a `StandardMaterial3D` with `albedo_color` 35 % and
  the label `modulate` is the same, and that override wins over the surface
  colour while dead and is cleared to reveal it again. `proxy_count()` counts
  the `proxy_` children. The wire has no position, so this layout is
  client-only.
- **`scripts/CombatHud.gd`** (`CanvasLayer`) renders the view and decides no
  rule. It builds a fixed, named tree in `_init`, not `_ready`, because `_ready`
  does not run inside `SceneTree._initialize` and the cases drive the HUD there:
  `Panel > Margin > Column`, whose children are `Round`, `Turn`, `Health`,
  `Options`, `Waiting`, `Log` (`RichTextLabel`), `Status` and `End`. `_ready`
  only sets `main = get_parent()`. `sync(view)` writes `Round <round + 1>`;
  `Turn: <name>` (name looked up in `net_ids()`, `-` when the id is no row);
  one health `Label` per row (`<name>: ?` when `health_known` is 0, otherwise
  `<h>/<max>`, plus ` (dead)`); one never-disabled `Button` per option label,
  whose press calls `main.choose(i)` (0, 4 and 5 are silent, 30 is a log
  notice, anything else `show_error`; `NOT_OPEN` when `main.session` is null);
  and `Waiting for <name>...` (`Waiting...` for `-`), visible exactly when the
  encounter has not ended and there are no options; its opt-in
  `waiting_needs_turn` (default false) additionally requires `active() != 0`,
  so `Adventure.tscn`, which sets it in `_ready`, shows no Waiting line while
  the party walks. The log is a private
  200-line buffer written to `Log.text` (never `append_text`, which parses
  BBCode). Each new revision appends its `events()` then its rejected
  `receipts()`, once: `<actor> | <ability> -> <target>: <verdict>, <n> damage`
  (verdicts as the CLI), `Turn: <name> (round <r + 1>)`, `<name> dies.`,
  `Encounter ended (round <r + 1>)`, other kinds unchanged, and
  `Rejected: <not allowed|no longer legal|refused by the server> (code <n>)`
  for codes 17, 18 and the rest. When `ended()`, `End` shows the three lines
  `Encounter ended`, `Rounds played: <round + 1>` and `Winner: <side|draw>`;
  the winner is the one side with a row whose `dead` is 0. `show_error` sets `Status` red and logs
  `ERROR: ...`, `show_notice` logs the text, `clear()` returns the HUD to its
  built state for a session boundary (nothing calls it yet). It reads only the
  14 view members listed in the T051 contract, never `placements()` or
  `option_targets()` (T050).
- **`tests/smoke.gd`** (E2) is a `SceneTree` script that instantiates
  `Main.tscn` under the root under the same `--import`/`-s` rule as E1. It runs
  the scene-sync cases first and exits 6 if one fails, then the HUD cases and
  exits 7 if one fails. Then it
  chooses option 0 whenever options exist for a revision it has not chosen,
  retries 4/5, exits 3 on another failure (including a failed open), 2 when the
  class is missing, 4 after 120 s, and 0 only when `ended()` and
  `$Proxies.proxy_count() == net_ids().size() == 2`; a mismatch is 5. At that
  ended view H20 (`_hud_end_problem`) also checks the real HUD: `End` visible
  with the survivor's side, the loser's `<name> dies.` line and a `Goblin |
  Strike -> Hero: ` line; a problem exits 7. The
  goblin's initiative means the first polls have no player options, so the
  script waits rather than treating that as a failure.
- **`tests/scene_sync_cases.gd`** holds S1–S13 and S15–S18 for the reconcile
  against an inner `FakeView`; `run(host)` returns `"PASS"` or `"S<n>: detail"`
  and records the freed and kept nodes S14 checks. S15–S18 prove T048b's lift
  and palette: S15 the mesh-only lift, S16 the palette and mod-4 wrap, S17 the
  dead override winning then restoring the side colour, S18 the unchanged label
  contract. **`tests/scene_sync.gd`** runs those
  cases and exits 6 on a failure, 7 when a freed proxy is still valid after
  two frames or a kept one is not, and 3 when a script fails to load.
- **`tests/hud_cases.gd`** holds H1-H21 against an inner `FakeView` with
  exactly the 14 getters the HUD may read, a `FakeSession` and a `FakeMain`;
  every case returns the token `"ok"` (or a detail) and `run(root)` returns
  `"PASS"` or `"H<n>: detail"`, so a crash (`""` from a `-> String` function)
  fails. **`tests/hud.gd`** runs them and exits 6 on a failure, 3 when the case
  file fails to load.
- **The walk scene (T050b).** `scenes/Walk.tscn` is the click-to-move demo
  (`Godot4 --path apps/client res://scenes/Walk.tscn`); `Adventure.tscn` is the
  default scene (`project.godot`'s `run/main_scene`) and `Main.tscn` stays the
  combat demo, both still working when named explicitly. `scripts/Walk.gd` opens a real-time v4
  session over `campaigns/demo/walk`, polls it once per frame, feeds
  `SceneSync.gd` and `CombatHud.gd` unchanged, and draws every proxy itself
  after `sync` from `render_positions()` (`SceneSync.gd` may call only
  `view.net_ids/names/sides/dead`, S13, so a position never goes through it).
  The camera is fixed, aimed at the floor's centre. A left click on the ground
  within 0.6 m of a controlled proxy selects it, otherwise sends `move_to` for
  the selected actor to the click, raw (`round(m * 65536)`) on the plane
  `y = 0`; a right click sends `halt`. One press is one call. The client
  decides no rule: the host snaps, clamps and refuses, and a refusal shows as a
  HUD notice. No path preview (it needs a client mesh); pan and zoom are later.
  `tests/walk.gd` is the local engine gate for WK1-WK10 and exits 3 when the
  open fails.
- **`scripts/Pick.gd`** (T156c, `Node`, a child of `Main`) is click-to-attack
  and decides no rule. A left press (only a pressed `InputEventMouseButton`;
  `input_calls` counts the handled ones) casts the camera ray through the click
  and `pick_proxy` takes the `proxy_<id>` whose centre (`global_position` plus
  `0.6` m up) lies nearest the ray, within `0.7` m and in front of the camera
  (the smaller id on a tie, 0 for none; other children are ignored). `attack(id)`
  submits the first option whose `option_targets()` entry is that id through
  `main.choose` (End turn's target 0 never matches, and sides are not checked:
  the host's option list is the rule). With no such option it writes the HUD
  notice `No option targets <name>` and sends nothing (-1); a refused submit
  follows the HUD button rule (0, 4 and 5 silent, 30 a notice, anything else
  `show_error`). It does not mark the event handled, and it matches options by
  target only, which is exact while one actor holds all options (turn-based).
  `Main.gd` is unchanged: `Pick` finds `Main` as its parent.
- **`scripts/Feedback.gd`** (T156c, `Node3D`, a child of `Main` after `Pick`)
  draws bars, damage numbers and the hit flash from the session's events and
  health columns, reads only the view and sends nothing. Godot processes a
  parent before its children, so its `_process` reads `main.view` after `Main`
  polled and synced it in the same frame; `sync(view)` runs `show_view` once per
  revision. A `ProgressBar` `bar_<id>` (under a `CanvasLayer` `Overlay`, layer 0,
  below the HUD) exists for each row whose health is known with a positive
  maximum, and is visible while the row is alive. Each `action_resolved` event
  spawns a `Label` `num_<n>`: `-<damage>` (plus `!` on a critical success) in
  red, `miss` for a failure or critical failure and `0` otherwise in grey; it
  rises 48 px and fades over one second. A hit (damage above 0) also shows a
  half-transparent white unshaded sphere `flash_<target>` for 250 ms, one per
  target, its age reset by a second hit. `place` positions bars and numbers each
  frame with `unproject_position` over the proxy's current node position, so
  they follow whoever draws the proxy (`SceneSync` here, `Walk.gd`'s `draw_rows`
  in the walk scene). The flash is a separate node because `SceneSync` owns the
  proxy's materials. All timing is presentation. `tests/combat.gd` is the local
  engine gate: P1-P6 (pick, attack, input, source scan), F1-F8 (bars, numbers,
  flash, revision gate, placement) against fakes, then L1-L4 against the real
  `Main.tscn` session; exit 3 when the open fails.
- **The adventure scene (T157g).** `scenes/Adventure.tscn`
  (`Godot4 --path apps/client res://scenes/Adventure.tscn`) is `Walk.tscn` plus
  `Pick`, `Feedback` and a `MoveHud` label; `scripts/Adventure.gd` extends
  `Walk.gd` and opens `open_v4_walk` over `campaigns/demo/adventure`. Walking, a
  left click on a hero selects it, on the floor moves it and on anyone else calls
  `request_mode(0)` (the host switches at the next round, and also by itself when a
  hero comes near the Goblin); a right click halts. In a fight (`active() != 0`) a
  left click on your own hero only selects it, on anyone else submits the first
  option against it through `Pick.attack`, and on the floor declares a move
  (`declare_move`); a right click does nothing. `selected` follows the turn head and
  `MoveLabel` shows `Movement: <now> / <max>` from `movement()` and
  `movement_max()`, hidden outside a fight. A second label in `MoveHud`,
  `ModeLabel`, shows `Fight` while `active() != 0` and `Exploring` otherwise
  (`mode_text()`), drawn each frame after the readout and hidden with empty
  text when there is no live view. `Hud.waiting_needs_turn` is set in `_ready`
  before the open, so the walking frames show no `Waiting` line while the
  combat demo keeps it. Pick's own handler is switched off in
  `_ready` and the scene routes clicks itself. The client checks no side, reach,
  distance or allowance; the host refuses and the refusal reaches the HUD log as a
  receipt. `tests/adventure.gd` is the local engine gate (AD1-AD10 plus the
  AD11 mode-line and default-scene checks) and exits 3
  when the open fails; `Adventure.tscn` is the default scene.
- **The real-time adventure scene (T165d).** `scenes/AdventureRt.tscn`
  (`Godot4 --path apps/client res://scenes/AdventureRt.tscn`, not the default) is
  `Adventure.tscn`'s node tree with `scripts/AdventureRt.gd` at the root; that
  script extends `Adventure.gd` and changes only the open and the clicks:
  `open_v4_walk_rt` in `_ready`, `mode_text` reading `"Real time"` until
  `ended()` and `"Exploring"` after, and `walk_click` sending a strike order
  instead of a mode request. A click on your own hero still selects it and a
  click on the floor still moves it; a click on anyone else calls `order(target)`,
  which submits the first option whose `option_actors()` entry is the selected
  hero and whose `option_targets()` entry is that row (so a second hero out of
  reach is refused with `No option targets <name>`, not sent), following
  `Pick.attack`'s result handling. `_process`, `_unhandled_input`, `in_fight`,
  `move_text` and `_campaign_dir` are Adventure's unchanged, and `active()` stays
  0, so the mode line never reads `Fight`. The client chooses no mode; the host's
  `fight_mode` keeps the fight in real time. `tests/adventure_rt.gd` is the local
  engine gate (ART1-ART8) and exits 3 on its missing-campaign control.
- **The real-time approach gate (T166d).** `tests/adventure_rt_approach.gd`
  (RA1-RA7) plays `AdventureRt.tscn` over the same demo campaign and proves
  the far-goblin click end to end with no scene or script change: hero 1 is
  offered the walk-up strike, the click is applied with no "No option targets
  Goblin" notice, the hero walks in and strikes with `active()` never set and
  `ModeLabel` still reading `"Real time"`, Strike repeats with no further
  press, and a floor click ends the walk where it lands with the hero staying
  there for 60 frames. Its control sets `CRPG_CAMPAIGN` to a missing
  directory: RA1 passes and RA2 exits 3 on `open_code` 20.
- **The turn-based approach gate (T166g).** `tests/adventure_approach.gd`
  (AA1-AA5) plays `Adventure.tscn` over the same demo campaign and proves the
  far-goblin click in the fight's turn-based mode with no scene or script
  change: the engage click starts the fight, on hero 1's turn the options are
  exactly `["End turn", "Strike -> Goblin"]` with hero 1 out of reach, a second
  click on the far goblin is one applied move whose `Moved` comes at or before
  the follow-through strike's `ActionResolved`, hero 1's walk ends in reach
  with `movement()[0] < 6`, and the log never gains "No option targets
  Goblin". Its control sets `CRPG_CAMPAIGN` to a missing directory: AA1 passes
  and AA2 exits 3 on `open_code` 20.

## Protocol v4 sessions (T151)

T151 adds a protocol v4 session beside the frozen v2 one, so a Godot
client can see positions and `Moved`, move a combatant in turn-based
play (`DeclareMove`, lane 0) and send real-time moves (`MoveTo`/`Halt`,
lane 1) with their receipts, all through the embedded authority.
T151a is the engine-neutral v4 client half below; T151b wires the v4
session and `BridgeCore` onto T154's run loop; T151c is the
GDExtension surface. v2 keeps every byte and behaviour.

- **v2 is frozen.** `open` and the v2 `Client` are untouched; a v2 view
  fills the position columns with zeros and `move_receipts` empty. All
  v4 work goes in `core/client_v4.rs` and `core/authority/v4.rs`.
- **First-byte routing.** One FIFO per direction carries all three
  lane families: `0x82` frames go to the `ReassemblyPoolV4`'s transfer
  offer, `0xA1` to the lane-1 down decoder, anything else (an empty
  frame included) to the pool's delta offer. `link.rs` is unchanged.
- **The v4 client half (`core/client_v4.rs`).** `ClientV4` holds the
  pool (one receiver, `AwaitSnapshot`; `Live` under `live_for_test`),
  the `ReplicaWorldV4`, the lane-0 intent state (`pending`,
  `next_seq` from `SEQ_FIRST`) and the lane-1 `MoveOutbox`. It answers
  each `Published` transfer with a `Published` up reply, applies every
  pooled update in FIFO order, and rebuilds the view at most once per
  step exactly as the v2 client does, plus the columns below. A bad
  frame is fatal (`52`/`53`) and never skipped. `declare_move` takes
  the current options' actor and the destination; `move_to`/`halt`
  mint one outbox intent and restore the outbox when the link is full.
- **View columns.** `positions()` (three raw `Fx16_16` integers per
  row, `0, 0, 0` where undisclosed), `position_known()`, `moving()`
  (from the replica's disclosed position: set by an anchor, removed
  by a `None` position, replaced only by a strictly newer sample) and
  `move_receipts()` (one row per admitted lane-1 receipt, oldest
  first). `Moved` is an event of kind `moved`, only for a live row.
- **The v4 session on the run loop (`core/authority/v4.rs`,
  `core/mod.rs`).** T151b wires the client half onto T154's loop: a v4
  session's server runs on `crpg_server::run` over `LocalHost`, driven
  by `crpg_server::runner` on its own thread; the bridge never ticks,
  pumps or drives lane 1. `open_v4` binds the mesh from the encounter's
  area (`encounter_bounds`), binds the player with `bind_v4_peer` (the
  NPC stays a v2 `bind_peer`), wraps the host in `LocalHost`, installs
  today's NPC driver as the loop's AI hook (`NpcHook`, Reading 20), and
  spawns the runner. `poll` steps `ClientV4` over the `LocalClient` and
  reads the player's legal options between cycles (`read_options`
  through `RunnerHandle::submit`) without ever blocking the frame; the
  bridge holds the client half, the runner owns the host. `declare_move`,
  `move_to` and `halt` are the move entry points.
- **The shell surface (T151c).** `CrpgSession` gains `open_v4` (as `open`,
  including setting `opened_at`), `declare_move(revision, x, y, z)`,
  `move_to(actor, x, y, z)` and `halt(actor)`; `CrpgView` gains
  `positions`, `position_known`, `moving` and `move_receipts` (through
  `dictionary`). Each `#[func]` makes one core call and does no
  arithmetic on its arguments; coordinates are raw `Fx16_16` integers
  (metres x 65,536), `actor` is a `NetId`, and a v2 session answers a
  move call `3`. `apps/client/tests/movement.gd` (M1-M5, a local engine
  gate like `scene_sync.gd`, not in CI) builds the MOVE ruleset at test
  time in `user://t151_move/` because no checked-in ruleset may declare
  `movement`; it exits 0 pass, 2 class missing, 3 unexpected code, 4
  timeout (20 s), 5 MOVE edit failed, 6 value check failed. A view keeps
  its receipts until the next revision, so the script waits for a later
  revision before reading a second receipt.

### Real-time sessions, `controlled()` and `render_positions()` (T050a)

- **`open_v4_rt`.** `open_v4_rt(_with)` is `open_v4(_with)` with one
  difference: `open_prefix` starts the encounter with
  `HistoryWorld::start_encounter_in_mode(spec, mode)`, `RealTime` for
  `open_v4_rt*` and `TurnBased` for `open` and `open_v4*` (so no
  turn-based byte changes). In real time lane 1 walks combatants; nobody
  has combat options, because `legal_intents` is empty without an active
  turn. A ruleset with no `round_ticks` refuses the real-time start:
  `25` `START_FAILED: ModeUnsupported at combat/mode`, closed, no runner.
- **`controlled()`.** The player's control grant is fixed at open, so the
  list lives in `LiveV4`, not in the view: after `presentation_tables`
  each granted entity is mapped with `Host::replica_id` and the ids are
  stored ascending. It is empty in `Closed`, `Open` (v2) and `Fenced`.
  Dead or departed rows stay in it; the caller intersects with
  `net_ids()` and the host still decides every move.
- **`render_positions()`.** Three raw `Fx16_16` integers per row of
  `view()`, in `net_ids()` order. In T050a it is the view's positions;
  T049a replaces the v4 body with smoothed positions, with no shell or
  GDScript change.
- **The walk campaign.** `campaigns/demo/walk` is a copy of `combat_basic`
  with `movement` (2 m/s at 20 Hz), `round_ticks` 100, a 16 x 12 m floor
  and a second Hero placement (`...0Q`). It lives outside
  `campaigns/fixtures` because no fixture may declare `movement`. Rows
  are `n(1)` Hero (3, 0, 5), `n(2)` Hero (3, 0, 7), `n(3)` Goblin
  (12, 0, 6). The tests are `authority/v4/tests/rt.rs` (module
  `authority::v4::rt_tests`, under a `tests` directory so K31's core
  scan skips it); its `ManualClock`, `walk_root` and `settle` are
  `pub(crate)` for T049a.

### Server AI sessions (T156a)

- **`open_v4_ai`.** `open_v4_ai(_with)` is `open_v4(_with)` (turn-based)
  with the non-player side played by the server's own AI, `Host::drive_ai`,
  the call the dedicated binary makes. A v2 session cannot show host
  operations (`host_action` sends no frame to a v1/v2 session) and
  `open_v4`'s tests pin its peer NPC, so the AI session is a new open.
  `open`, `open_v4` and `open_v4_rt` keep the peer NPC byte for byte. A
  private `NpcDriver { Peer, ServerAi }` beside `EncounterMode` is a final
  parameter of `open_v4_mode` and `open_v4_guarded`; the real-time wrappers
  and `open_v4_with` pass `Peer`, so no clone, `ai_sides` call or hook
  differs for them.
- **`ServerAiHook`.** One AI stage, in order: a shut-down host answers
  `Closed` (a deliberate shutdown is `50`); the NPC peer's delivery is
  drained unread (the peer stays bound because `presentation_tables` needs
  its replica ids); "the AI's turn" is read as "the NPC peer has legal
  options" (`Host` has no public active-head read, and `legal_intents` is
  empty unless the active head is one of the peer's actors); when `AiPacer`
  fires, `host.drive_ai(&sides, &actors, MVP_AI_BUDGET)` runs once and its
  report is discarded. It calls nothing else on the host: no `ingest`, no
  `encode_intent`, no NPC sequence.
- **Pacing.** `AiPacer::step(now, ai_turn)` disarms when it is not the AI's
  turn, arms `AI_STEP_DELAY_MS` (600 ms, D78b) ahead when unarmed, and
  fires and disarms when armed and due, so the AI acts one delay after it
  first sees its turn and again one delay after each act while the turn is
  still its. `drive_ai` makes one decision per call. In the `combat_basic`
  ruleset a Strike ends the turn (`ends_turn`), so the Goblin's whole turn
  is one step: its attack and the Hero's `TurnStarted` arrive in the same
  cycle.
- **Who the AI controls, and the sides.** Every combatant not on the
  player's side: the NPC peer's existing grant (`prefix.npc_actors`, cloned
  before `bind_peer` moves it, only under `ServerAi`). `ai_sides` numbers
  the distinct side strings `Presentation::combatant` gives (faction text,
  else creature name) in ascending order from `SideId(0)` and builds
  `crpg_ai::Sides`, so "hostile" means "a different side string", the
  peer NPC's `choose_npc` rule. A `SidesError` (an entity listed twice) is
  `25` `START_FAILED`; the open never meets it because bound entities are
  distinct.
- **What the player sees.** The AI's actions reach the player as
  host-operation deltas in the same cycle (`host_action` publishes to
  v3/v4 sessions), so events, health, round and end equal a peer-NPC
  session's for the same choices. `host_action` is never a peer command, so
  `Host::executions()` counts only the player's commands: the tests use
  that to tell the AI from the peer NPC.
- **Edge.** `crpg-godot` depends on `crpg-ai` (D78a) because the hook holds
  a `crpg_ai::Sides`, which `crpg-server` does not re-export. The edge is
  already in `deps.py`'s table and adds no third-party code.
- **Turn-based only.** The gate is the NPC peer's legal options, which real
  time never has; a real-time AI open needs its own gate as another
  `NpcDriver` variant. The tests are `authority/v4/tests/ai.rs` (module
  `authority::v4::ai_tests`, under a `tests` directory so K31's core scan
  skips it).

### Walk-then-fight sessions (T157e)

- **The walk open (K-1).** `open_v4_walk(_with)` in
  `crates/crpg-godot/src/core/mod.rs` is `open_v4_rt(_with)` with T156a's
  `ServerAi` driver: the player is bound with `WALK_RIGHTS`
  (`pause`/`unpause`) and one pools-only `EntityFactGrant` (`pools: true`,
  the rest false) per player actor in ascending `EntityId` order, while
  every other open passes `PauseRights::default()` and
  `FactGrants::default()`. Argument, `AlreadyOpen`, campaign, side and
  start failures are `open_v4_rt`'s, in its order and with its texts; the
  encounter opens in real time so the party walks, and the server AI only
  ever sees turn-based turns through the reused `ServerAiHook` gate
  (Reading 5).
- **The movement pool (K-2).** Every v4 open sets `table.movement_pool` from
  the encounter ruleset's `movement.turn.pool` right after
  `presentation_tables`, `None` when the ruleset declares no movement; the
  v2 client keeps `None` and fills both columns with `-1`.
- **The mode request (K-3, K-4).** `BridgeCore::request_mode(mode)` maps 0
  to turn-based and 1 to real time (anything else is 3 `bad mode`), takes
  the first of `controlled()` as the actor, and sends one lane-0
  `RequestMode` through `ClientV4::request_mode` in
  `crates/crpg-godot/src/core/client_v4.rs`, which refuses 5 while an
  intent is outstanding and 30 on a full link with the sequence unmoved.
  Both the player's click and the host's engagement rule end in this one
  host operation; the sim never chooses a mode.
- **The readout (K-5, Reading 8).** `ClientV4::rebuild` builds per-entity-row
  `movement`/`movement_max` from the disclosed `PoolFact` whose pool is
  `table.movement_pool`, `-1` for both when the pools are withheld, the
  pool is absent, or `movement_pool` is `None`; both columns join the
  revision-unchanged check. `SessionView` in
  `crates/crpg-godot/src/core/client.rs` exposes them as
  `movement()`/`movement_max()`; the client converts nothing (in the demo
  one point is one metre), and a metres readout with a reach ring is a
  follow-up.
- **Why this shape (Readings 5–7).** Walking is the encounter's real-time
  mode and an enemy that fights in real time is forbidden, so the walk open
  deliberately reuses the turn-based `ServerAiHook` gate (Reading 5); the
  AI's sides stay the bridge's presentation strings until the server derives
  them from the sim (Reading 6); and only this open grants pause rights and
  pool facts, because the single player both walks the party and reads its
  allowance (Reading 7).

- **The shell (T157f).** `CrpgSession` gains `open_v4_walk` (arguments and
  `opened_at` exactly as `open_v4_rt`) and `request_mode`, and `CrpgView`
  gains `movement` and `movement_max`, each making one core or view call
  and nothing else: the core owns every rule, the shell converts values.
  `adventure_session.gd` proves them against `campaigns/demo/adventure`
  (the five open codes 20, 3, 24, 25 and 0 then 2; the readout `[6, 6, -1]`;
  the mode request through the AI's turn to the hero's; closed is 1) with
  the plain `open_v4_rt` open as its control (readout `-1`, the request
  refused 17).

### Real-time fight sessions (T165b)

- **The walk-rt open (K-1).** `open_v4_walk_rt(_with)` in
  `crates/crpg-godot/src/core/mod.rs` is `open_v4_walk`'s open with the new
  `NpcDriver::ServerAiAnyMode`: real time, `WALK_RIGHTS` and the same
  pools-only grants, the NPC actors granted to the server AI as under
  `ServerAi`, and — right after `bind_area_bounds`, inside
  `open_v4_guarded` — `host.set_settings(HostSettings { fight_mode:
  EncounterMode::RealTime, ..host.settings() }, 0)`, whose `Err` is `25`
  `START_FAILED` with the error text. The argument checks, their order and
  codes are `open_v4_walk`'s, so `combat_basic` (no `round_ticks`) is `25`.
  `LiveV4.orders` is true exactly for this driver.
- **The any-mode hook (K-2, Reading 4).** `ServerAiHook` gains a private
  `AiGate { TurnOnly, AnyMode }`: `new` keeps `TurnOnly` — the NPC peer's
  legal options, byte for byte — and `any_mode` uses
  `Host::ai_due(&self.actors)`. A due combatant is woken with or without a
  standing order, because an order held out of reach under ADR-0036 X3
  still needs the AI to close in; `awaiting_orders`, which asks who has
  nothing to do, is never the gate. The pacer, the budget and the discarded
  report are unchanged.
- **Pacing (Reading 5).** Both gates share `AiPacer` and
  `AI_STEP_DELAY_MS` (600 ms, D78b), so the goblin reconsiders at most once
  per delay plus one cycle; its strikes come from its standing order at the
  ability's recovery (one second with D81e (a)). Pacing sets how fast the
  embedded AI reacts, not what it decides. The dedicated host stays
  unpaced.
- **Options (K-3, Reading 6).** In `poll` step (5) a session with `orders`
  submits `read_orders` and every other session `read_options`;
  `read_orders` is `read_options`' reply with the player's
  `legal_orders(player)` appended as offered options in host order.
  `legal_intents` stays the turn-head list, unchanged: changing it for real
  time would wake the peer NPC (`NpcHook` gates on it) and change
  `host_v3_session.rs`'s pin. Only the walk-rt session merges the two
  reads, so remote clients and every other open see today's list.
- **The column (K-4, Reading 7).** `SessionView.option_actors` holds the
  acting replica id of each offered option, parallel to `option_labels`;
  `ClientV4::rebuild` builds it from the options' actors, compares it in
  `unchanged` and passes it to `assemble`, and the v2 literal fills it the
  same way. Labels and targets do not change. With both heroes in reach
  `"Strike -> Goblin"` can appear twice, and this column says whose each is,
  so a scene picks the selected hero's option rather than the first match.
- **The data (K-5, D81e (a)).**
  `campaigns/demo/adventure/abilities/strike.json` gains
  `"recovery_ticks": 20` and `"repeats_in_real_time": true`, in key order:
  one click keeps striking once a second in real time. Turn-based fights are
  unchanged, because both fields apply in real time only.
- **The shell (T165c).** `CrpgSession.open_v4_walk_rt` is `open_v4_walk`'s body calling
  `core.open_v4_walk_rt` (the same four failing codes 20, 3, 24 and 25, then 0 and a repeat
  2), and `CrpgView.option_actors` is `movement`'s pattern over the column; each makes one core
  call. `adventure_rt_session.gd` proves them against `campaigns/demo/adventure`: the goblin
  stays at spawn for three seconds, hero 1 is moved to `(9,0,6)`, its strike on the goblin is
  offered and submitted, and an `action_resolved` follows, with `active() == 0` in every frame;
  the turn-based `open_v4_walk` is its control (a goblin turn, then hero 1's options, all with
  actor 1).
- **The walk-up twins (T166c, Reading 12, C-1).** `read_orders` in
  `crates/crpg-godot/src/core/authority/v4.rs` is `read_options`' reply, then
  the player's `legal_orders` appended, then its `approach_orders` appended,
  each as an offered option in host order. The host lists a twin only for an
  out-of-reach strike on an opponent, while a navmesh is bound and the
  real-time fight is live, so the far goblin is clickable; every other open
  still reads `read_options` unchanged. A click on the twin is the ordinary
  declare the host admits as an approach (T166b), so the selected hero walks
  in and strikes, and a floor click ends the walk.

- **The walk-up twins (T166f, F-1 to F-4).** `LiveV4.walk` in
  `crates/crpg-godot/src/core/mod.rs` is set from `open_v4_guarded`'s
  `own_pools`, so it is true exactly for `open_v4_walk*` and
  `open_v4_walk_rt*`. In `poll` step (5) a session with `orders` submits
  `read_orders`, one with `walk` submits `read_walk`, and every other session
  `read_options`; `read_walk` in `core/authority/v4.rs` is `read_options`'
  reply with the player's `approach_intents(player)` appended as offered
  options in host order, and `read_orders` now starts from `read_walk`'s reply
  so the walk-rt merge is the turn-head options and the walk-up twins, then
  `legal_orders`, then `approach_orders`. On the hero's turn a click on the
  far goblin is one move plus a strike (T166e), so `Adventure.tscn`'s selected
  hero walks in and strikes; every other open reads `read_options` unchanged.
  The tests are `authority/v4/tests/walk_approach_tb.rs` (WT1–WT4).

## Smoothing (T049a)

`core/smooth.rs` interpolates disclosed positions for drawing only. It is
Godot-free integer arithmetic (`i128` for time), fed from the replica and
writing nothing back: the replica, the outbox, the view and every frame are
unchanged (Readings 1, 4; ADR-0036 G1, U5, U7).

- **The constants.** `TICK_MS = 50` (equal to the server's
  `TICK_PERIOD_MS`), `RENDER_DELAY_MS = 100` (two ticks behind the estimated
  server time) and `SAMPLES_PER_ENTITY = 8` (350 ms of motion at one sample
  per tick, more than the delay plus a tick of jitter).
- **The clock (Reading 2).** The smoother keeps the minimum over every sample
  of `arrival_ms − server_tick × TICK_MS`, so the least-delayed arrival wins
  and a late or old sample never moves it back. It renders at
  `now_ms − offset − RENDER_DELAY_MS`. Without a clock it holds the newest
  point. One process (embedded) has no clock drift; a remote client's drift
  policy belongs to the join-a-server task.
- **The buffers (Reading 4).** After each received frame the client compares
  every disclosed position with its buffer: a newer tick appends (the oldest
  is dropped beyond eight); the same tick replaces the newest only when the
  value differs; a lower tick restarts the buffer (a revoke and re-anchor
  inside one frame); an id with no disclosed position is dropped at once
  (G1's revocation rule). The replica already stores a sample only for an
  anchored entity and only when strictly newer, so the buffer never holds
  what the replica refused.
- **The render (Readings 3, 5).** At or after the newest sample the newest
  point is held and never extrapolated; at or before the oldest the oldest is
  drawn; between the unique adjacent pair the point is interpolated per
  component, with a truncating division. When the earlier sample is at rest,
  the motion starts at `newest_tick − TICK_MS`, so a rest followed by a move
  does not creep across the whole refresh gap; between two moving samples the
  whole gap is used, which also covers a dropped sample. All time and the
  `(b − a) × elapsed` product are `i128`, so the coordinate and tick limits do
  not overflow.
- **The feed points (B-S4).** `ClientV4::step` observes the clock in the
  `MoveDown::Sample` arm right after `apply_sample`, and observes the replica's
  positions at the end of each frame's loop body, after its update drain. A
  fault returns at once: the frames completed before it stay observed, and the
  faulting frame observes nothing.
- **The bridge (B-S5).** `BridgeCore::poll` records `last_poll_ms` as its first
  statement in every state. `render_positions()` draws a live v4 session's rows
  smoothed at that time and keeps the view's positions in every other state,
  including `Fenced`, where the view is the last revision before the fault. No
  shell or GDScript change: the walk scene already draws it every frame.

## Event pages in Play (T168d)

Every Play open builds the campaign's event pages and binds them to the host
it starts, so a page such as "When the goblin dies, set the quest to
Completed" runs in a hosted single-player session. The crate gains one
dependency, `crpg-script` (the user's approval of 2026-12-02, T168 Decision 1);
the server still reads no campaign, and `crpg-godot` is the one embedding that
builds the pages.

- **Build (D-1).** `open_prefix` calls `crpg_script::campaign_interpreter`
  with `PageVocabulary::builtin()` right after `validate` and before the
  encounter is chosen, and keeps the interpreter in `OpenPrefix.pages`. Both
  protocols share `open_prefix`, so there is one build site. The builder
  returns every `Interpreter::new` problem unchanged; a refusal is
  `CAMPAIGN_INVALID` (21), `last_error` is `CAMPAIGN_INVALID: event pages
  refused: <object> <problem>; ...`, and no session opens. This includes pages
  `validate` accepts but the interpreter does not run (an `area_enter` trigger,
  a `condition` node), and it is judged before an unknown encounter id.
- **Bind (D-2).** `open_guarded` and `open_v4_guarded` call
  `Host::bind_event_pages(prefix.pages, Limits::DEFAULT)` as the first thing
  after `Host::from_history` returns, so no host operation runs unbound; every
  V2 and v4 open reaches one of the two. A refused bind is `START_FAILED`,
  unreachable on a new host.
- **Nothing else (D-3).** No `BridgeCode`, class, `#[func]`, GDScript, view,
  disclosure, link or runner change. `take_page_runs` is never called: the
  host keeps the newest 64 runs.
- **No pages (D-4).** A campaign with no trigger or quest document binds an
  interpreter with no pages and plays as before.
- **Fixture (F-1).** `tests/fixtures/combat_pages/` is `combat_basic` byte for
  byte plus `quests/main.json`, `quests/any.json`, `areas/start/triggers.json`
  and a locale table with seven more keys. It is in this crate, not under
  `campaigns/fixtures/`, because `crpg-data`'s campaign-index test loads every
  directory there and counts five roots. A twin open of `combat_basic` is every
  test's control.
- **No save or load here.** `crpg-godot` has no save or load path, so there is
  no rebind site. A restored host is unbound; a future path must bind pages
  before the host's first operation.

## Decisions and traps

Governed by ADR-0033 and ADR-0012. The core holds no float,
`HashMap`/`HashSet`, clock or thread. Only `shell.rs` carries `unsafe`; this
crate root allows it for macro expansion, `core` forbids it.
Errors never carry control flow: tests assert codes and stable integers, not
diagnostic prose.

- **Acknowledge only what the link accepted.** `hand_off` stops at the first
  `LinkFull` and returns the last ordinal actually queued; acknowledging a
  refused frame makes the host drop it silently.
- **The NPC is a peer, not a second rule path.** It reads `legal_intents` and
  encodes the same `IntentFrame` a player would; a retained `QueueFull` is a
  hold, not a rejection.
- **Every poll watermarks captures.** Without it admission eventually stops
  with `backpressured: 1`.
- **`CARGO_TARGET_DIR` and `GDRUST_MAIN_EXTENSION` break E1.** The
  `.gdextension` path assumes `target/` at the workspace root, so a relocated
  target directory means the DLL is not found and `load.gd` exits 2.
  `GDRUST_MAIN_EXTENSION`, if set when `godot-macros` compiles, suppresses the
  `gdext_rust_init` entry point (`gdextension.rs:89-95`) and the class never
  loads. Unset both.
- **`Godot4` is a windowed program.** Under PowerShell it neither blocks nor
  reports an exit code; run `Godot4 ... -s` from Git Bash. `Godotconsole.exe`
  does not work on this machine.
- **Run `--import` once before any `-s` run** so `.godot/` exists; it also
  writes `*.uid` files, which are not committed.
- **The default opening actor is the goblin**, so with `player_side = ""` the
  first poll has no options; `load.gd` polls until the Hero's turn arrives.
- **The walker is a copy, not a reuse.** `crpg-cli` is bin-only; importing it
  would drag testkit and `same-file` into the DLL. Keep the two walkers'
  refusal shapes aligned by the K34 cases.

## Windows client build in CI

The `client` job (`.github/workflows/ci.yml`, Windows only, no Linux job
compiles the engine) runs in this order: scope, cache, clippy, build with
`--features engine`, the notice check, the Godot fetch (SHA-256 and SHA-512
checked before unpacking), G1 `--import`, G2 `load.gd`, G3 its control, G4
`smoke.gd`, G5 its control, then the artifact. G3 and G5 must exit 3, which
also proves the `_console.exe` passes exit codes through. The artifact
`crpg-client-slice-windows-x86_64` holds `target/debug/crpg_godot.dll`, the
tracked files of `apps/client` (with `THIRD_PARTY_NOTICES`), the 14 fixture
campaign files and both licence files, laid out as in the repository. BR-21
(no godot package in the default graph, plus an engine-feature control) is a
step of `check`. The pins and exact steps are in `tasks/T047c.md`.

Agent log:

- 2026-11-02 (UTC) · opencode-go/deepseek-v4.1-flash + T047-1 · Opened the crate document for the first real code: the Godot-free errors, link and client modules, their flow and view contract, with the authority and shell parts marked as later T047 packages.
- 2026-11-02 (UTC) · opencode-go/deepseek-v4.1-flash + T047-2 · Completed the core document with the authority half, `BridgeCore`, the campaign walk, the NPC driver, the exact open/poll flow, the fence and panic policy, and the traps found while implementing them; the shell remains T047b.
- 2026-11-02 (UTC) · claude-code/sonnet-5.5 + T047b · Documented the gdext shell, pins, build, the load proof and the one `unsafe` impl, plus the environment traps found while building it.
- 2026-11-02 (UTC) · opencode-go/deepseek-v4.1-flash + T047d · Added the Client section: the four GDScript files' contracts, the client-only proxy layout, the HUD text rules and E2's exit codes, so T048/T050 extend a stated baseline rather than re-deriving one.
- 2026-11-02 (UTC) · claude-code/sonnet-5.5 + T047c · Added the CI section: the `client` job's order, the artifact layout and where BR-21 sits, pointing at the contract for the pins.
- 2026-11-03 (UTC) · opencode-go/deepseek-v4.1-flash + T048 · Replaced the spawn-once SceneSync bullet with the revision-free reconcile (`plan`/`sync`/`clear`), documented the deferred-free idiom, the stable side order, the greyed-in-place dead visual and the two new test files, and gave `smoke.gd` its exit 6.
- 2026-11-07 (UTC) · opencode-go/deepseek-v4-pro + T048-fix · Documented that the scene-sync cases report success with an explicit `"PASS"` token, since a runtime error in a `-> String` GDScript function returns `""` rather than `null` and must not read as a pass.
- 2026-11-07 (UTC) · claude-code/sonnet-5.5 + T051 · Replaced the CombatHud bullet with the `_init`-built named tree, the HUD texts, the 200-line log buffer and gate and the end block, and added `hud_cases.gd`, `hud.gd` and smoke's exit 7 and H20.
- 2026-11-07 (UTC) · opencode-go/deepseek-v4-pro + T048b · Amended the SceneSync bullet for the mesh-only lift (D44b) and per-side surface palette, and extended the scene-sync cases bullet to S15–S18, so the client-side layout matches the approved T048b contract.
- 2026-11-19 (UTC) · opencode-go/muse-spark-1.3-contributor + T151a · Added the Protocol v4 sessions section for the v4 client half: the frozen v2, first-byte routing, `ClientV4`'s pool/replica/outbox shape, the position columns and their later parts, so T151b wires a documented baseline rather than re-deriving it.
- 2026-11-19 (UTC) · opencode-go/deepseek-v4-pro + T151b · Replaced the "Later parts" bullet with the v4-session-on-the-run-loop description: `encounter_bounds`, the NPC driver as `NpcHook` on the loop's AI stage, legal options read between cycles through `RunnerHandle::submit`, and the three move entry points, leaving only the shell (T151c) as later.
- 2026-11-21 (UTC) · claude-code/sonnet-5.5 + T151c · Replaced the "Later parts" bullet with the shell surface (`open_v4`, `declare_move`, `move_to`, `halt`, four view getters) and the `movement.gd` gate: how MOVE is built at test time, its exit codes and the receipt-revision trap.
- 2026-11-22 (UTC) · claude-code/sonnet-5.5 + T050a · Added the "Real-time sessions, `controlled()` and `render_positions()`" subsection: the real-time open, the session-held controlled list, the unsmoothed render hook and the walk campaign.
- 2026-11-22 (UTC) · claude-code/sonnet-5.5 + T050b · Replaced the "No input." bullet with the walk scene's input and drawing rules, now that picking and click-to-move exist.
- 2026-11-22 (UTC) · opencode/deepseek-v4.1-flash-free + T049a · Added the "Smoothing (T049a)" section: the constants, the sample clock offset, the replica-following buffers, the rest-then-move render rule and the two feed points, so the walk's smooth draw has a stated contract rather than a second derivation.
- 2026-11-22 (UTC) · claude-code/sonnet-5.5 + T156c · Added the `Pick.gd` and `Feedback.gd` bullets to the Client section (click-to-attack by ray, and event-driven bars, numbers and flash) and named the `combat.gd` gate, as the approved T156c contract requires.
- 2026-11-22 (UTC) · claude-code/claude-sonnet-5-5 + T156a · Added the "Server AI sessions (T156a)" subsection: the opt-in `open_v4_ai` open, its `ServerAiHook` stage, pacing, side numbering and the `crpg-ai` edge, including that a Strike ends the fixture turn so the AI's whole turn is one step.
- 2026-11-22 (UTC) · claude-code/claude-sonnet-5-5 + T156b · Changed the `Main.gd` bullet from `open` to `open_v4_ai` (the shell's new thin wrapper), so the default scene's enemy is the server's AI, as the approved T156b contract requires.
- 2026-11-28 (UTC) · claude-code/claude-sonnet-5-5 + T157f · Added the shell paragraph under a "Walk-then-fight sessions (T157e)" heading, which T157e's commit did not write, so the four new `#[func]`s and their engine gate are described; the rest of that subsection is still T157e's to add.
- 2026-11-28 (UTC) · opencode-go/muse-spark-1.3-contributor + T157e docs · Wrote the missing T157e subsection text (the walk open, the movement pool, the mode request, the readout, Readings 5–8) under the heading T157f created, leaving T157f's shell paragraph byte for byte.
- 2026-11-28 (UTC) · claude-code/claude-sonnet-5-5 + T157g · Added the adventure-scene bullet to the Client section: the walk and fight click routing, the movement readout, `Pick`'s handler switched off in `_ready`, and the `adventure.gd` gate.
- 2026-11-28 (UTC) · opencode-go/deepseek-v4.1-flash + T163 · Recorded the demo polish: `Adventure.tscn` is the default scene, `MoveHud/ModeLabel` shows `Fight`/`Exploring` from `mode_text()`, and `CombatHud.waiting_needs_turn` keeps the Waiting line off while the party walks.
- 2026-11-29 (UTC) · opencode-go/deepseek-v4.1-flash + T165b · Added "Real-time fight sessions (T165b)": the walk-rt open and its `fight_mode` step, the `ai_due`-gated hook, their shared pacing, the merged orders read and the `option_actors` column, so the bridge's real-time fight path is stated as a whole and Strike's two keys are tied to D81e (a).
- 2026-11-29 (UTC) · claude-code/sonnet-5.5 + T165c · Appended the shell paragraph to "Real-time fight sessions (T165b)": the two new `#[func]`s and the `adventure_rt_session.gd` gate with its turn-based control, so the real-time path is documented through the GDScript boundary.
- 2026-11-29 (UTC) · opencode-go/deepseek-v4.1-flash + T165d · Added the "real-time adventure scene" bullet to the Client section: a scene that extends Adventure.gd, its order-by-actor rule, its mode line and the adventure_rt.gd gate, so the fourth part of T165 is documented where the earlier scene bullets are.
- 2026-11-29 (UTC) · opencode-go/deepseek-v4.1-flash + T166c · Appended the walk-up-twins paragraph to "Real-time fight sessions (T165b)", so the bridge's merged orders read is stated with the player's appended `approach_orders` and the far-goblin click it enables.
- 2026-11-30 (UTC) · opencode-go/deepseek-v4.1-flash + T166d · Added the "real-time approach gate" bullet to the Client section: the RA1-RA7 checks that a far-goblin click walks hero 1 in and strikes with no turns and that a floor click stops it, plus the missing-campaign control, so the gate is documented beside the scene it drives.
- 2026-11-30 (UTC) · opencode-go/deepseek-v4.1-flash + T166f · Appended the "walk-up twins (T166f)" paragraph to "Walk-then-fight sessions (T157e)", so the turn-based twin of T166c is stated where the walk open lives: `LiveV4.walk`, `read_walk`, the `read_orders` merge and the far-goblin click that walks the hero in and strikes.
- 2026-11-30 (UTC) · opencode-go/deepseek-v4.1-flash + T166g · Added the "turn-based approach gate" bullet to the Client section: the AA1-AA5 checks that the fight's hero turn offers the walk-up strike, one click moves and strikes in that turn with the `Moved` first, and the walk spends movement, plus the missing-campaign control, so the gate is documented beside the scene it drives.
- 2026-11-30 (UTC) · claude-code/sonnet-5.5 + T166i · Added the head-change withdrawal sentence to step 5 of the poll flow, because a stale options read made the view offer the previous head's End turn (a refused code 18) for one revision.
- 2026-12-06 (UTC) · claude-code/sonnet-5.5 + T168d · Added "Event pages in Play (T168d)": the one build site in `open_prefix`, the bind at both host starts, the fail-closed refusal, the `combat_pages` fixture and why it lives here, and the missing rebind site.
