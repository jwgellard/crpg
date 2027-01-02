# crpg-server — agent contract

Read the root rules, [POST-T018-RULES](../../tasks/POST-T018-RULES.md), and
the normative "Specification revision — 2026-09-29" appendix of
[T022](../../tasks/T022.md) (exact API, §3 admission precedence, §2 ledger
caps, §7 checkpoint) before editing. Reasoning:
[ADR-0022](../../docs/adr/0022-host-session-capture-retirement.md).
Architecture: [crpg-server](../../docs/architecture/crpg-server.md). This
document describes the T022 in-memory host slice, the T039 save adapter
and the T023b QUIC adapter; for `save`, [T039](../../tasks/T039.md) §2–§4
is the exact contract, and for `quic`, [T023b](../../tasks/T023b.md) B§1–B§18
as amended by A§0–A§7, with the reasoning in
[ADR-0026](../../docs/adr/0026-quic-host-adapter.md).

## Public surface

The library exposes eight modules, `host`, `capture`, `checkpoint`, `save`,
`quic`, `run`, `runner`, `serve`, with no glob re-export; changing any public type, field,
variant, signature, cap or `Display` text needs an ADR. Inventory: T022 §1,
T039 §2, T023b B§3, T024h S§5 and T154a's `run.rs` block. `quic` re-exports
nothing from `crpg_net_quic` or `crpg_net`; callers name
`crpg_net_quic::{QuicServer, Credential, ...}`
themselves. Beyond
those lists the as-built crate adds only `Copy` on `ProtocolSelection`
(required by `as_u8(self)`). The binary (`src/main.rs`) is a wiring shell: no host
policy lives there.

T040b's binary surface (no item of `main.rs` is public; `tasks/T040.md`
"Interface" is the exact contract, T196g amends it): `crpg-server --config
<path>`, `--help`, `--version`, arguments read left to right (`--help` wins
over `--version`, which wins over a run); one JSON configuration (`listen`,
`certificate`, `private_key`, `invitations`, `save`, `campaign`, a required
`mode` of `"start"` or `"load"`, and optional `seed` (`start` only), `ai`
(`bool`, default `false`: T196d's driver), `log_file`, and T155d's `movement`:
with it `true` the endpoint is `bind_movement_resumable`, every invitation
entry carries `rights` and goes through `register_v4_invitation`, and the
start line ends ` movement=on`); an invitations file whose entries are
`{credential, slot, rights?}` naming a seat-plan slot (the slot's seat grant
supplies control, disclosure and facts); the `<save>.incarnation` sidecar; the
log lines `crpg-server: start ...` (no `pages` token: `nav=bound ai=on|off
invitations=K[ movement=on]`), `reject t=...`, `save has no content digest;
the next save stamps it`, `stop reason=quit|signal saved=...` and `error
{stage}: ...`; the exit codes 0 (clean), 2 (usage) and 1 (everything else).
The removed `--unbound-pages` flag is an unknown argument (exit 2), and the
removed config keys `campaign_id`, `campaign_version`, `area` and a string
`ai`, the removed invitation keys `control`, `grants` and `facts`, and the AI
file are refused. T176's `pages` stage and stopgap guard are gone (F0l):
every served host is attached with the definition's pages, so quest progress
is kept and run. Changing a key, a line's text or a code is a contract change
for T041's smokes and every operator.

T024h's additive `host` items (ADR-0031): `DeliveryKind`,
`DeliveryEntry`, `GrantUpdate::SnapshotStaged`, `TransferDisposition`,
`TransferRefusal`, `TransferState`, `Host::bind_snapshot_peer`,
`Host::take_delivery_entries`, `Host::ingest_transfer` and
`Host::transfer_state`. The same ADR gives `acknowledge_delivery` an
ordinal meaning and makes `take_delivery` carry transfer frames in a
snapshot session; their signatures do not change.

T024h2's `quic` items (the ADR-0026 addendum): `HostCall::BindSnapshotPeer`
and `HostCall::IngestTransfer`, and `GrantChange::SnapshotStaged`.
`HostCall::Ingest`'s `frame` counts every channel, `TakeDelivery`'s result
is an entry count, and `AcknowledgeDelivery`'s `through` is a delivery
ordinal. On `/1` every traced and reported value is T023b's.

T047a's `host` read API (ADR-0033 §7): `LegalIntent`, `Host::legal_intents`
and `Host::replica_id`. They read the session map and grants only, and their
options confer no authorization.

T141b's additive `host` items: `HostSettings`, `AdvanceReport`,
`SINGLE_PLAYER_AUTO_PAUSE_BITS`, `HostError::InvalidSettings`, and
`Host::{settings, set_settings, paused, pause, unpause, advance,
turn_timer_remaining_ms}`. Signatures of existing items do not change.

T200b's additive `checkpoint` item: `CHECKPOINT_VERSION_CAMPAIGN` (3), the version written while
campaign state is not empty; no existing signature changes.

T037a's additive `host` items: `NavBinding`, `HOST_ROUTE_TAG`,
`HostError::{NavBake, NoNavMesh, NoPath, Move}` and
`Host::{bind_nav_mesh, bind_area_bounds, nav_revision, place, move_to, halt,
host_move}`. The bound `HostNav` and `plan_route` are private in `src/nav.rs`.

T037b's additive `host` items: `HostError::NotV4Peer` and
`Host::{bind_v4_peer, set_position_withheld}`. `V4State`, `position_rows` and
the two outbox bounds are private in `src/host_v4.rs`.

T037c's additive `host` items: `POLICY_SAMPLE_REFRESH_TICKS` and
`Host::take_samples`. The sample queue, the lane-1 egress it counts toward
and the two projection helpers are private in `src/host/frames.rs`,
`src/host/lane1.rs` (`project_tick_samples`) and `src/host_v4.rs`.

T037d's additive `host` items: `MoveAdmission` and
`Host::{ingest_move, take_move_receipts}`. The lane-1 state (`MoveLane`,
`MoveSlot`, `MoveCacheEntry`, `MAX_MOVE_RECEIPT_BYTES`) is private in
`src/host_v4.rs`; the window, release and duplicate helpers are private in
`src/host/lane1.rs`.

T154a's `run` items: `TICK_PERIOD_MS`, `MAX_RETIRED_RECORDS`, the `Hosting`
trait, `CycleReport`, `StepReport`, `LoopError`, `HostLoop`, `AiHook`,
`LinkStats` (`#[non_exhaustive]`), `LocalError`, `LinkError`, `LocalHost` and
`LocalClient` (its `crpg_net::transport::Transport` impl). The link table is
private, and `run.rs` names no `crpg_ai` type. T154c adds one `LinkStats`
field, `held_moves` (lane-1 frames held for retry, B-11); this does not
change a signature here.

T154d's `run` and `quic` items: `QuicHosting` (`new`, `set_ai`, `quic`,
`quic_mut`, `into_quic`; its `Hosting` impl has `Error = QuicHostError`) and
`QuicAiHook`, and `QuicHost::{flush, drive_ai, pause, unpause}`. `flush` is
`pump`'s phases 4–7 alone and `pump` runs phases 1–3 then the same body;
`drive_ai`, `pause` and `unpause` are untraced trusted pass-throughs.

T040a's additive `quic` and `run` items: `Rejection` (six variants, with a
B-2 `Display`), `QuicPumpReport::rejections`, `IntakeObserver` and
`QuicHosting::set_intake_observer`. `QuicHosting` gains one private `observer`
field; `Hosting::intake` calls it once per successful pump, with `now_ms` and
the report, before the AI stage.

T155c's additive `quic` item: `Rejection::Move { conn, peer, frame, len, seq,
code }`, appended last (so `Rejection` has seven variants); `rejections()`
merges the `lane1` traces into `calls` by position. No `HostCall`, `Lane1Call`
or report-field change. A resumable adapter accepts a `/3` resume opening and
builds the resumed binding as a movement binding.

T154b's `runner` items: `Clock`, `SystemClock` (`new`, `starting_at`,
`default`), `spawn`, `RunnerHandle` (`submit`, `call`, `stop`,
`is_finished`, `join`), `RunnerExit`, `RunnerGone` and `RunnerPanicked`.
`runner.rs` alone reads `Instant` (through `SystemClock`), spawns the one
loop thread and waits on its control channel; `run.rs` never blocks.

T025b's additive `host` items (reconnect grace, host side only):
`POLICY_RECONNECT_GRACE_MS`, `ResumeAnswer` (with `result`),
`HostError::{NotResumable, SessionFenced}` and
`Host::{issue_resume_ticket, begin_grace, grace_deadline, resume_peer,
check_frame}`. The per-session fence and proof and the `graces` map are
private in `src/host.rs`.

T025b-q's additive `quic` items (the resumable adapter): `QuicHost::
{start_resumable, is_resumable}`, `ResumeReport`, `ResumeOutcome`,
`QuicPumpReport::resumes`, `HostCall::{IssueResumeTicket, CheckFrame,
BeginGrace, ResumePeer}` and `FenceCause::Resumed`. The `resumable` flag,
`InvitationRecord::graced`, `Bound::fence` and `resume_proof` are private in
`src/quic.rs`; the keyed-BLAKE3 proof derivation adds the `blake3` workspace
edge (D68 Question 1 (b)), and a refused resume closes at once with code 5
or 7 (Question 2 (b)).

T150c's additive `quic` items (the `/3` movement route): `V4Invitation`,
`Lane1Call` (with its four variants), `Lane1Trace`,
`QuicHost::{register_v4_invitation, advance}`, `QuicPumpReport`'s `lane1`,
`lane1_sent`, `datagrams_sent`, `lane1_refused`, `lane1_discarded` and
`lane1_held`, and `QuicHostShutdown::undelivered_receipts`.

T153's additive `host` items (D65f): `AiBudget`, `AiReport`, `AiStep`,
`MVP_AI_BUDGET` and `Host::drive_ai`. `drive_ai` runs `crpg_ai::decide` for
the caller's AI-controlled `actors` and maps each decision through the host's
own operations (`host_action`, `host_move`, `move_to`, `halt`); `AiTurn` (the
turn counter) is private in `src/host/ai.rs`, and `crpg_ai`/`crpg_sim` types
are named by path, never re-exported.

T165a's additive `host` items (S-1..S-5): `HostSettings.fight_mode` (the
fourth setting, an `EncounterMode`, `TurnBased` in `single_player()`,
`multiplayer()` and `Default`) and `Host::{engaged, ai_due, legal_orders}`.
The `engaged` latch is private in `src/host.rs`; `legal_orders` is a second
read beside `legal_intents`, and `ai_due` a second read beside
`awaiting_orders`.

T166b's additive `host` items (B-1..B-8): `ApproachIntent` and
`Host::{approach_orders, approach}`. The `Approach` entries stay in
`src/host.rs`; the private `approachable` is in `src/host/resolve.rs`,
`approach_step` in `src/host/approach.rs` and the real-time admission in
`admit` in `src/host/admission.rs`. `approach_orders` is a third read beside
`legal_intents` and `legal_orders`; `approach` reads the never-saved map.

T166e's additive `host` item (E-1, E-3): `Host::approach_intents`. The private
`turn_approach` is in `src/host/approach.rs` and the turn-based admission with
its follow-through strike in `src/host/admission.rs`; `approach_intents` is a
fourth read beside `legal_intents`, `legal_orders` and `approach_orders`, and
its options confer no authorization.

T168b's additive `host` items: `MAX_PAGE_RUNS`, `PageTrigger`, `PageRun` and
`Host::{bind_event_pages, event_pages_bound, take_page_runs, quest_state}`.
The bound interpreter and limits (`BoundPages`) and the `page_runs` queue are
private in `src/host.rs` and `src/host/pages.rs`; `crpg_script` types are named
by path and re-exported nowhere.

T176 adds `Host::quest_count` beside `quest_state`: the length of the world's
quest list on any host. Its only binary reader, the `pages` stopgap guard, is
removed by T196g; the method stays.

T196b's additive `host` items: `Bootstrap`, `BootstrapError` and
`Host::{attach, is_attached, definition_digest}`. `Bootstrap` carries the
hosting's `HostSettings` and its trusted `HandlerBinding`s; `attach` checks
read-only in B-1's order and then installs navigation, pages, settings, the
registry and the attachment digest. `Attachment` and `HOST_OPERATION_BUNDLE`
are private in `src/host/bootstrap.rs`; `BootstrapError`'s `Display` delegates
for `Host` and `Registry` and renders every other variant as
`<Variant> at host/bootstrap`, with no `source`.

T196c's additive `host` items: `SeatGrant` and
`Host::{start, seat_grants, placements, area}`. `start` runs `attach`'s
read-only steps 5–9 against `entry.area`, creates the entry-area world,
applies the opening rule, registers each seat-plan member not already live as
a creature record, acknowledges the journal and installs through `attach`'s
install. Both `start` and `attach` derive `SeatGrant`s per seat-plan slot
(controlled placements, all-flag disclosure, the opening encounter's ruleset
abilities and id, pools-only fact grants). `placements()` lists every
combatant and creature record ascending by entity; `area()` is
`world.area()`; `seat_grants()` is empty before attachment. `SeatGrant` lives
in `src/host/bootstrap.rs` and is re-exported from `host`.

T196d's additive `host` and `run` items: `Host::{ai_actors, ai_sides}` and
`AI_STEP_DELAY_MS`, `AiDriver` (`new`, `with_delay`, `step`, `step_quic`,
`into_hook`, `into_quic_hook`, `Default`). `Attachment` gains a private
`seated` set filled at install from the union of every seat plan slot's
`controls`. `ai_actors()` is empty before attachment, else every combatant
whose placement is not in `seated`, ascending; `ai_sides()` is
`crpg_ai::Sides::of_encounter(world)`. `run.rs` still names no `crpg_ai`
type.

T196e's additive items: in `save`, `HOST_SAVE_DIGEST_VERSION` (2),
`HOST_SAVE_DIGEST_BYTES` (32), `MAX_HOST_SAVE_DIGEST_HEADER_BYTES` (182) and
`encode_host_save_digest(identity, &Digest, checkpoint)`; in `host`,
`HostError::NotAttached` (`NotAttached at host/admission`) and
`BootstrapError::DigestMismatch`'s first raise. `HOST_SAVE_VERSION` stays 1
(the digest-free form) with its value, `HOST_SAVE_FIXED_BYTES` and
`MAX_HOST_SAVE_HEADER_BYTES` unchanged. `Host::definition_digest()` is the
attached digest, else the saved one. Private: `Host::saved_digest`, its
`pub(crate)` setter (called only by `decode_host_save`) and
`Host::require_attached`.

T196f's additive `serve` items: `load_definition`, `LoadDefinitionError`, `Log`
(`new`, `attach`, `line`), `Failure` (`stage`, `detail`), `Started` (`handle`,
`save`, `identity`, `start_line`) and `serve`. `LoadDefinitionError::{Walk,
Compile}` carry the walk or compile failure unchanged and delegate `Display`.
`serve` is `main.rs`'s stages 1 to 14 and the start-line text moved verbatim,
returning `Started` before the signal stage; `main.rs` keeps argument parsing,
`STOP`, `Reason`, `Running`/`Shared`, `finish`, `die`, the console, installs
the signal handler and writes `Started::start_line`, so the process behaves
byte-identically.

## Invariants

1. **The host is the only mutator.** The host holds one `Campaign`
   (T200a; ADR-0039 A2.3) where it held one `HistoryWorld`, and both stay
   private: no public accessor returns `&Campaign`, `&HistoryWorld`, `&World`
   or `&mut` anything. Gameplay
   after the wrap enters only through `ingest` → `pump`; `tick()`,
   `host_action()` and `request_mode()` are the trusted extra ops (T141a), and
   `advance()` is the pause-aware driver over `tick()` (T141b).
   Host operations journal and are recorded as
   `HostRecord`s (T141s); they are never peer commands.
2. **Determine, reserve, then commit.** Every pump step decides the outcome
   class (gameplay through `crpg_sim::validate_action`, never a host copy of
   legality), checks worst-case room without mutating, and only then
   commits. A failed reservation leaves the head staged and changes nothing
   (no sequence, cache, budget, delivery or capture). Do not add a step that
   mutates before the reservation.
3. **Capture before anything else moves.** An accepted command's record
   (returned outcome, exact history range plus cloned envelopes, per-peer
   views) is built before the sim journal is acknowledged and before the
   next staged command runs, and so is every host operation's events, before
   the sim acknowledgement. Never re-infer an outcome from later state;
   never store `roll`, `margin` or `target_died`.
4. **Disclosure is per entity, per field, deny by default.** Unknown
   entities and flags are denied; any missing field omits the whole event
   (net's `project_events` does the omission from host-built candidates).
   Event suppression never suppresses an independently permitted state op.
   Retry caches hold canonical intent bytes plus fixed-size metadata only.
5. **Identity never repeats.** Handles start at 1 per host and never reuse;
   epochs embed the strictly increasing incarnation; `NetId`s are minted
   monotonically per session and retire on revocation.
6. **Every ledger is bounded in entries and bytes** (T022 §2). New state
   needs a cap, an accounting unit and a retirement path, or it does not go
   in. The T025b grace map holds at most `MAX_PEERS` sessions (counted with
   live bindings) with injected-time expiry as its retirement path; proofs
   and fences never enter a checkpoint. Campaign state is sim state, bounded
   by the checkpoint cap (`MAX_CHECKPOINT_BYTES`) and the file ceiling, not
   by a host limit of its own (T200b).
7. **Time is injected; I/O is fenced.** `now_ms` only; no clock, thread,
   sleep or socket in `crpg-server` source, except `runner.rs`, which alone
   reads `Instant` (through `SystemClock`), spawns the one loop thread and
   waits on its control channel. Filesystem I/O exists **only**
   in `save.rs`, only through `crpg_persist::save_file`/`load_file`; network
   I/O exists **only** in `quic.rs`, only through `crpg-net-quic`'s API,
   which owns the socket, runtime and thread. `host`, `capture` and
   `checkpoint` stay I/O-free apart from T022's generic checkpoint reader.
   No `HashMap`/`HashSet`. The binary (`src/main.rs`) and the library module
   `src/serve.rs` (T196f) are the OS adapters (T040b, ADR-0012): they may use
   `std::fs`, `std::io`, `std::sync`, and `src/main.rs` alone uses
   `std::process::exit` and the `ctrlc` handler; neither names any of the
   tokens `run_source_rules.rs` fences (`Instant`, `SystemTime`, `thread::`,
   `sleep`, `recv_timeout`, `UdpSocket`, `TcpListener`), so neither reads a
   clock or spawns a thread.
8. `#![forbid(unsafe_code)]` and `#![warn(missing_docs)]` on both crate
   roots (`src/lib.rs`, `src/main.rs`).

## Allowed dependencies

Normal: `crpg-core`, `crpg-sim`, `crpg-net` (path) and workspace `serde`,
`serde_json` — approved by D20 with the audit in T022's completion record —
plus `crpg-persist` (path, no features), approved for T039 (H-dep, T039 §8
and its Decisions); its `zstd` tree was already locked through T038.
No dev-dependencies. In particular there is no `crpg-data` edge, so tests
build authorities from the checked-in `HistoryWorld` fixture (below), and no
`crpg-rules` edge, so the captured outcome text is taken from T020's own
`ActionResolved` envelope for the same operation, cross-checked field by
field against the returned `ActionOutcome`. T023b adds the
`crpg-net-quic` path edge (ADR-0024, T023 R12) and nothing else: there is no
direct quinn, quinn-proto, rustls or tokio edge, because `crpg-net-quic`
exposes none of their types. T037a adds the `crpg-nav` path edge (ADR-0036
H1–H5, the user's approval at T037 Question 1 (a)) for the mesh, its bake,
queries and paths; the crate names no other navigation type. T153 adds the
`crpg-ai` path edge (D65f) for the MVP decision; its own edges (`crpg-core`,
`crpg-sim`, `crpg-nav`) are already dependencies above. T040b adds two
crates.io edges, both approved by the user on 2026-11-19 and used by
`src/main.rs` alone: `ctrlc` (`=3.5.2`, feature `termination`; D70a (b)) and
`rustls-pki-types` (`1.15.1`, caret; D70b). T168b adds the `crpg-script` path
edge (approved by the user on 2026-12-01; T053 Reading 15 and T168 Reading
14) for the built page interpreter and its report types. T196b adds the
`crpg-game` path edge (ADR-0039 F0l, Decision 5) for the compiled definition
`attach` binds to; the crate still has no `crpg-data` edge (it uses
`crpg-game`'s re-exports) and no dev-dependency. Anything else
needs its own approval; never widen `deny.toml`.

## Definition of done for any change

```
cargo fmt --all
cargo clippy -p crpg-server --all-targets --locked -- -D warnings
cargo test -p crpg-server --test host_capture --locked
cargo test -p crpg-server --test host_save --locked
cargo test -p crpg-server --test host_save_digest --locked
cargo test -p crpg-server --test host_quic --locked
cargo test -p crpg-server --test host_quic_move --locked
cargo test -p crpg-server --test server_binary --locked
cargo test -p crpg-server --locked
cargo build --release --locked -p crpg-server --bin crpg-server
python tools/lint/deps.py
python tools/lint/determinism.py
python -m unittest discover -s tools/lint -p "test_*.py"
cargo deny check
git diff --check
```

## Known traps

- **The fixture is generated, not hand-written.**
  `tests/fixtures/three_combatants.json` is a `HistoryWorld` serialized after
  `start_encounter` of a three-participant encounter (seed 7; A/B/C health
  10/10/3; strike/smite/whiff abilities with single-band tables) with its
  four start envelopes unacknowledged. It loads through sim's validated
  `Deserialize`, so a sim persistence change surfaces as a load failure, not
  silent drift. To regenerate, author the same documents in a throwaway test
  inside a crate that may depend on `crpg-data` (never commit that test
  outside its own task), and review the diff like a golden.
- **Shared test fixtures live in `tests/support/mod.rs` (T179).** Integration
  test files import them by name (`use support::{a, b, eid};`), never
  `use support::*;`; change a value there only if every user should see it,
  and remember the quic rig (`tests/support/quic_host_rig.rs`) keeps its own
  copies and does not use the module.
- **`views` are not a replica.** They prove the first command's permitted
  post-state survived later mutations; replica convergence is proved through
  delivery bytes against the independent oracle.
- **Cache hits reserve nothing.** A retry of an acknowledged receipt stages
  a fresh copy only if egress has room (and, for rejections, failure budget);
  otherwise the next identical retry recovers it. Do not make cache hits
  block the queue.
- **Retry-cache eviction is the retirement path**, so the cache never
  blocks admission; an evicted retry is `StaleSeq`, never re-executed.
- **Narrowing grants return `QueueFull` when the fresh state has no room**,
  with the new grants installed and the reset pending; the next
  `take_delivery` stages it. Treat that error as `RebindRequired` in
  adapters.
- **Commands staged by a binding that is later fenced** (`unbind_peer`,
  `SeqConflict`) stay queued and are refused as `SessionExpired` by the next
  pump; `shutdown` refuses all staged work immediately.
- **`executions()` counts this host lifetime.** It is not checkpointed;
  after `load_checkpoint` it restarts at 0 while captures and authority
  continue.
- **Counter exhaustion is unreachable by counting.** `u64::MAX` sentinels for
  handles, capture sequences, replica ids and delivery sequences are refused
  without test hooks; the pinned dispatch order is the reviewed evidence.
- **No replay-format, hash-exclusion or golden change.** `authority_hash` is
  `campaign_hash`, which equals `history_hash` while campaign state is empty; the host's acknowledgement schedule is part of the
  deterministic input.
- **Never write version 2 when no host record is retained, and never version
  3 while campaign state is empty.** The writer emits `"version":1` and
  today's exact bytes unless at least one `HostRecord` is in the journal
  (then 2) or the campaign state is not empty (then 3, T200b:
  `CHECKPOINT_VERSION_CAMPAIGN`, with `"campaign"` after `"history"` and
  `"host_records"` always present); the loader reads all three. A turn-based
  host, and any host whose host records are all acknowledged, must keep
  writing version 1 (T141s). A version 3 text with empty campaign state is
  `Malformed`, a bad `campaign` section is `AuthorityInvalid`, and the save
  headers carry any checkpoint version unchanged.
- **Never route a host operation through `commit_accepted`.** A tick (and
  later a host action or the turn timer) has no originating peer, intent
  sequence or receipt, never moves `executions()`, and ends in
  `finish_host_op`: record, append, then the sim acknowledgement, which
  always runs. A record that cannot be built is `Invariant` after the
  acknowledgement, with nothing appended (the next checkpoint then refuses
  to load, visibly).
- **`MAX_NEW_EVENTS_PER_COMMAND` is the turn-based worst case (3); bound
  checks use `MAX_NEW_EVENTS_PER_COMMAND_RT` (4).** A killing command that
  ends the last turn of a round with a pending switch to real time journals
  `ActionResolved`, `Died`, `ModeChanged`, `RoundStarted`.
- **Which combatants are AI-controlled is the caller's fact (T141a).**
  `awaiting_orders()` lists every combatant the AI must decide for (turn-based
  head; real-time due, alive, unordered); the host holds no AI policy and no
  controller list, and `host_action` executes whatever the caller decides
  after `validate_action`. The AI driver decides for the caller's `actors`;
  the host still keeps no controller list. A host action is never a peer
  command: no
  sequence, receipt, `executions()` move or `last_combat_error`, and a
  refused one (`Combat(_)`, `CaptureFull`) changes nothing. `request_mode`
  journals nothing and records nothing.
- **One turn-based step per call (T153).** `drive_ai` decides for the turn-based
  head at most once: the embedding calls again for the next step, and the
  server never paces. The turn cap counts `decide` calls across calls and, at
  the count, ends the head's turn instead of deciding; never loop until the
  turn ends inside one call.
- **`ai_turn` is host state: a restore restarts the count (T153).** The AI
  driver's `(round, head, decisions)` counter lives in the never-saved `ai_turn`
  field, so `load_checkpoint` restarts it mid-turn. Do not derive it from the
  journal, the captures or anything persisted.
- **`decide` gets the host's own mesh or `None` (T153).** The driver passes
  `Some(&self.nav.mesh)` exactly when a `HostNav` is bound, else `None` (a
  restored host has no mesh until rebound). Never let a caller pass a different
  mesh, or the AI's routes would diverge from the host's.
- **Only `Closed` is an `Err`; refusals are steps (T153).** A host operation
  that refuses (`CaptureFull` the reachable one) and a `decide` error become
  `AiStep::Refused`/`AiStep::Undecided`, changing nothing and never retried;
  `drive_ai` returns `Err` only for a shut-down host, and `HostError` gains no
  variant.
- **`tick` ignores pause; `advance` is the cadence (T141b).** `tick()` is the
  operator's primitive and runs on a paused host, so a `Restore`-paused host
  still ticks through it (gate 10). A driver that honours pause, the turn timer
  and auto-pause calls `advance(now_ms)`; it ticks at most once and ends at
  most one turn per call.
- **Engagement belongs to `advance`, after its own tick (T157d).** Only a
  successful `self.tick()?` in `advance` may follow with
  `crpg_sim::engagement_due` → `request_mode`'s body (`EncounterMode::TurnBased`).
  Never engage from the bare `tick()`, never while paused, and never copy the
  request: reuse the one history call plus `HostOp::Action` tail so the
  journal, capture and auto-pause cannot drift.
- **Pause and settings are never persisted (T141b).** A restored host is
  `Restore`-paused with `HostSettings::multiplayer()`; the operator calls
  `unpause` and `set_settings` again. Pause, settings and the timer are never
  in `World`, the journal, a capture or the checkpoint, and `save_checkpoint`
  bytes do not change with them.
- **The timer runs on the caller's `now_ms` only (T141b).** No clock exists in
  the crate: the deadline is the last accepted `now_ms` plus the length, so a
  caller that never passes time never expires a turn. Auto-pause and timer
  observation are step 1 of every post-commit tail (`commit_accepted` and
  `complete_host_op`): never move them behind a fallible step.
- **v3 sessions read `World` each call and stage through an outbox (T141c).**
  `bind_v3_peer` sessions keep no map: ids come from the `InterestView`, facts
  from the `FactView`, both rebuilt from `World` per staging. Staging plans on
  clones and commits only whole; its frames wait in a per-session outbox (not
  egress) that `pace_session` drains in order under the egress caps, so a bind
  never returns `QueueFull`. A delta takes its `event_seq` when built, not when
  logged. v3 sessions are skipped by `accepted_room`.
- **v3 publication (T141d): split a page only with `frame_spans`.** One page per
  v3 session per operation is `[receipt?] ++ enters ++ events ++ rest ++ [Clock?]
  ++ [HostFacts?]`, built on clones of the views after auto-pause and the timer,
  and cut by `codec_v3::frame_spans`, never `ops.chunks`. v3 sessions never block
  admission: an overflowing page restages a snapshot, a rejected v3 intent never
  returns `Blocked` (its receipt is logged if it fits, else dropped and recovered
  by the retry), and a page or restage that cannot be built fences that one
  session, never the operation. Decide every session's plan (read-only) before any
  ledger moves; a fenced originator skips the cache and sequence update.
- **v3 timing (T141e): a throttled session loses notices and receipts, never
  state.** While a v3 session's transfer is in flight, a publication is logged only
  every `POLICY_V3_THROTTLE_TICKS` ticks within the 128-frame, 2 MiB budget, and an
  allowed page has no event ops or receipt; a held publication changes no view, so
  the next allowed page folds every change. Gate every delta frame to such a session
  through `Throttle` (pages, rejected receipts, cache-hit receipts) and record what
  is logged. The `Clock` heartbeat belongs to a running host's tick only. A test that
  publishes to a v3 session without `Published` first is throttled: send `Published`
  right after the first drain.
- **`AdmissionResult` carries v1 codes; read exact v3 codes with
  `cached_status_v3`.** The retry cache stores the v3 status for every session;
  `AdmissionResult` and `cached_status` report 21..=29 as `IllegalAction` and 30
  as `NotAuthorized`. v1/v2 sessions never get a code above 20.
- **Save identity never goes into the checkpoint JSON** without a
  `CHECKPOINT_VERSION` bump (which reopens T022). It lives in the `save`
  header in front of the verbatim checkpoint.
- **The header narrows the file-save checkpoint ceiling.** The header (22
  bytes plus both version texts, at most 150) shares `crpg-persist`'s
  16 MiB payload cap, so a file save accepts at most
  `MAX_PAYLOAD_BYTES − header_len` checkpoint bytes and refuses more as
  `TooLarge` before touching the filesystem. A version 2 header (T196e) is 32
  bytes longer (at most 182) under the same cap.
- **Never compare save bytes, digests or hashes across targets.** Saves are
  deterministic per build and per target (ADR-0012); gate 10 compares runs
  inside one process and adds no golden.
- **`Persist(Io { op: SyncDir, .. })` means the save landed.** The rename
  already replaced the file; only the directory entry's durability is
  unconfirmed (Unix only). Treat it as written-but-unconfirmed, not as a
  failed save.
- **The incarnation on load is a caller fact.** The header records none; a
  product must pass one greater than every incarnation ever used for that
  authority, not only the saved one, or an older save would reuse epochs.

- **QUIC adapter (T023b): acknowledge on hand-off.** A delivery frame is
  acknowledged to the host once `try_send` accepts it, and `acked` must
  stay equal to the host's watermark. Never acknowledge frames the
  transport refused.
- **Narrowing fences `/1` bindings; `/2` bindings are snapshot sessions and
  narrow by transfer (T024h2).** A narrowing `set_invitation_grants` on a
  `/1` connection closes it with `SessionFenced`, so no resync generation
  ever reaches `take_delivery`. `bind_peer` sessions keep the T022 reset.
- **Never reset `event_seq` or ordinals in a snapshot session.** Narrowing
  and `Resync` clear the unacknowledged log, cancel in-flight, and stage
  `Begin`/`Chunk` above the current cursor; `next_event_seq`,
  `next_transfer` and the epoch never go back.
- **Acknowledge by ordinal, never by count.** `acknowledge_delivery`'s
  `through` is a delivery ordinal; a cleared entry counts as retired, so
  `acked + n` falls short. In a lane-0 session the ordinal equals the
  entry's `event_seq`. Live delivery, a departed peer and the shutdown
  flush alike acknowledge the last entry taken or accepted, never a count
  (T024h2).
- **Never pick a channel from frame bytes.** Use `DeliveryKind` from
  `take_delivery_entries`; reading the first byte is the adapter's job to
  avoid, not to do.
- **Never call the legacy `try_send`/`try_recv` on a connection that may be
  `/2`.** Every adapter read and write uses `try_send_channel`/
  `try_recv_channel`: the legacy send tags a transfer entry `Lane0`, and a
  `Transfer` frame at the head of a retired connection reads as `Ok(None)`
  for ever, leaking the record (T024h2).
- **`QuicHost::start` takes a server from `bind` or `bind_dual`, never
  `bind_resumable` or `bind_movement_resumable`.** The `start` route still
  polls only `poll_event`,
  which stops for good at a resume notice (T024h2's precondition stands).
  `QuicHost::start_resumable` is the resume route: it accepts a server from
  any `bind*` (`bind_resumable` and `bind_movement_resumable` included),
  polls `poll_notice`, and only on
  that adapter do the ticket-after-`/2`-welcome, fence-tag, resume-answer
  and grace paths run; `start` keeps every byte and call it has today, and
  `is_resumable()` reports which route built the adapter (T025b-q).
- **Staging is atomic, never pending.** Narrowing and an honoured `Resync`
  determine, check room against the cleared log, then commit in the same
  call, or change nothing. No stage point exists in `pump` or
  `take_delivery`.
- **Never read a held connection further.** After an `ingest` `QueueFull`,
  the one held frame is retried first and nothing behind it is taken, or
  per-connection order breaks.
- **Held frames delay `Closed`.** An undrained connection's reader stays
  parked, so its `Closed` event is held back. A closed peer is detected
  through `try_send` → `Closed` instead, and its delivery is discarded and
  acknowledged so it cannot block admission for the rest.
- **"Nothing is lost" under backpressure is not true in general.** A held
  frame's retry spends a rate token on every pump: at a cadence under
  25 ms while a frame is held, the bucket drains and the held frame is
  dropped as `RateLimited`. A backlog behind a hold that is larger than the
  remaining 80-frame burst is partly dropped on resume. Recovery is a
  client retry by seq. Revisit with T040 if its cadence makes this likely
  (T023b Amendment decisions, answer 6).
- **A 1-frame transport outbound queue fences peers that are reading.**
  Phase 5 clears `stalled_since` only when a whole log was accepted. Keep
  `ServerLimits.outbound` at the T022 per-peer log cap (128 frames) unless
  a slow-consumer fence is wanted.
- **Captures cap admission at 4,096 unacknowledged records.** Long runs
  need the trusted consumer to call `acknowledge_captures`, or admission
  stops with `backpressured: 1`.
- **Out-of-pump calls are not in the trace.** `disconnect`,
  `revoke_invitation`, `set_invitation_grants`, `set_invitation_control`,
  `tick` and `acknowledge_captures` make host calls that no
  `QuicPumpReport.calls` records. A replay must mirror them itself.
- **The pump cadence must beat `decision_timeout_ms` (5 s).** Hellos are
  decided only inside `pump`. A slower cadence closes them with
  `AuthTimeout`. Pump at most every 50 ms, or after `wait` returns.
- **Never print a credential.** `Invitation`'s `Debug` relies on
  `Credential`'s redaction; `QuicHost`'s `Debug` is hand-written. No error
  variant or report carries credential bytes.
- **Never route without `plan_route` (T037a).** `move_to`, `host_move` and
  every later lane-0/lane-1 route request go through `nav::plan_route`: a
  bound mesh, the actor, then S3's snap, `nearest_on_mesh` and `find_path`.
  Build no route by hand and never place an off-mesh mover implicitly.
- **The mesh is not saved: a restored host must bind it again (T037a).**
  Sim saves the revision, not the mesh, so `nav_revision()` is `None` after
  `load_checkpoint` and every route request is `NoNavMesh` until the
  embedding calls `bind_nav_mesh`; binding the same mesh then clears nothing.
- **`HOST_ROUTE_TAG` is 0; peer routes carry their `seq` (T037a).** The tag
  is hashed with the route, so it is a constant, never a counter a restore
  would lose; lane sequences start at 1 and never collide with it.
- **A zero-event movement op publishes nothing (T037a).** `bind_nav_mesh`,
  `bind_area_bounds`, `place`, `move_to` and `halt` log no frame for any
  session and append no capture entry; only `host_move` records (one
  `HostOp::Action` host record holding its `Moved` envelope).
- **A v4 session is a v3 session with `v4: Some(V4State)` (T037b).** Every
  `session.v3.is_some()` path (binding, staging, pacing, throttle, pages,
  receipts, the cache, `cached_status_v3`) must keep serving it; only code
  that produces or reads bytes branches on `v4`. The v4 branch points are
  `decode`/`canonical`, `logged_frame`/`receipt_template_len`,
  `plan_stage`/`plan_page` and `commit_v3_stage`'s `deltas`.
- **The v4 page's `Position` ops are its tail, and one `event_seq` per
  frame.** Cut v4 pages and staging anchors by `codec_v4::frame_spans` on the
  whole op vector, never `ops.chunks`; the staging plan must fit
  `outbox_fits_v4` (94 entries, 2,880,916 bytes) or the session is fenced with
  `Invariant("v4 plan exceeds the outbox bound")`, and its throttle starts
  with every staged delta frame counted.
- **`Moved` follows the position grant in the same page (T037b/HM-8).** Its
  entity is the post-page id (no v3 `after.or(before)` fallback) and its
  `disclose` is a granted `PositionRow` for that entity in that page;
  `set_position_withheld` publishes the withdrawal or fresh anchor to that
  session alone, and an unchanged list sends no frame. A v3 session's `Moved`
  arm stays `None`.
- **A refused v4 admission must not consume lane-0 state.** A v4 `DeclareMove`
  is a move request whose refusals each consume exactly one lane-0 sequence
  and log one receipt; only its step-1 turn refusal touches
  `last_combat_error`. The v4 codec refuses every other version byte with
  `UnsupportedVersion`, and `bind_v4_peer` keeps `bind_v3_peer`'s precedence
  (`Closed`, `TimeRegression`, `InvalidGrants`, `ServerBusy`,
  `CounterExhausted`).
- **The turn check precedes navigation (T037c).** A `DeclareMove` runs
  `validate_action(EndTurn { actor })`, then `plan_route(.., RouteTag(seq))`,
  then `validate_move`; reordering lets an out-of-turn player spend a query
  and changes which error a client sees. Steps 2 and 3 leave
  `last_combat_error` unchanged; step 1 sets it.
- **Samples replace, never append (T037c).** Each committed tick's
  `project_samples` result becomes the session's whole sample queue: free the
  old queue's egress, then queue the new datagrams only if all of them fit
  `room_for`'s room, else none. Do not append, do not keep a per-tick history,
  and do not change the 20-tick refresh (`POLICY_SAMPLE_REFRESH_TICKS`). The
  sample step runs after the tick's publication tail, so an `Invariant` there
  still samples.
- **Samples never enter a delivery log (T037c).** A sample is a lane-1
  datagram: no `event_seq`, no ordinal, no reliable retry, and none of the
  v3/v4 paging rules apply to it. It counts toward the session's lane-1 egress
  (`V4State::lane1_egress`, beside the delivery log in `room_for` and pacing)
  and the host's `egress_bytes`, and `take_samples` frees that room. A v1–v3
  session counts zero.
- **Lane 1 keeps its own state (T037d, HM-10).** A v4 session's `MoveLane`
  (`next_seq`, slots, cache, move bucket, receipts, `processed_seq`) is
  separate from lane 0's sequence, cache, log and bucket; only the shared
  intent and failure buckets are common. Never answer a lane-1 duplicate from
  the lane-0 cache, and never read lane 1's sequence in a lane-0 path.
- **Decisions happen only in `advance` (T037d, Reading 12).** `ingest_move`
  decides nothing: it admits (and resolves the actor) synchronously, and the
  next `advance` decides every pending slot after recording `now_ms` and before
  the timer, paused or running. `tick` never decides, and a decision makes no
  capture record and publishes no lane-0 frame.
- **Lane 1 and `set_route` share the head predicate (T157d).** A combatant is
  held by the turn only when the encounter is turn-based **and** has an active
  head (`combat.active.is_some()`); a finished turn-based fight holds no one,
  so its survivors may walk. Do not gate lane 1 on the mode alone, and do not
  gate the "fight still on?" checks on a living count: `awaiting_orders` and
  `drive_ai` ask `crpg_sim::fight_is_live` (sides, not bodies).
- **Steps 1–8 never consume a sequence (T037d).** A `Refused` lane-1 frame
  leaves `next_seq`, the slots and the receipt queue as they were; only the
  buckets it spent stay spent. A `SeqConflict` fences the session. Step 9's
  `Rejected(NotAuthorized)` does consume the sequence — and every consumed
  sequence gets exactly one receipt.
- **A lane-1 receipt is never dropped (T037d, Reading 15).** A slot's
  one-frame/60-byte egress reservation is taken at admission, so the release
  always has room; a `Rejected` receipt spends the shared failure buckets and
  is queued anyway, unlike a lane-0 rejection. Only the egress caps bound the
  queue (128 frames), and a resend that does not fit is `resent: false`.
- **A grace is not a binding (T025b).** A graced handle answers every
  per-peer call as an unbound handle (`ingest` is `Unauthenticated`,
  `ingest_transfer` is `Unbound`, the rest `UnknownPeer`); only `unbind_peer`
  (drops it), `grace_deadline` and `resume_peer` see it. It holds a
  `MAX_PEERS` seat and no egress, gets no publication, receipt or capture
  post-state, and its staged commands were purged at `begin_grace`.
- **Never build `Accept` without the proof (T025b).** `resume_peer` checks
  the stored proof in constant time before the fence and plans the snapshot
  reading-only before `resolve` moves the fence, so a refusal (`Denied`,
  `Busy`) moves neither the fence nor a deadline and the ticket bytes never
  reach `Debug`, an error, a report or a checkpoint.
- **A grace or a resume un-admits a v4 session's unanswered lane-1 intents
  (T155a).** `begin_grace` and the `resume_peer` commit call `reset_lane1`
  (slots, untaken receipts and samples dropped, egress freed, `next_seq` back
  to `processed_seq + 1`); the client resends. Never decide a graced
  session's slots (it holds no egress), never skip the reset on a live
  resume, and never reset in a refused resume.

- **The loop never reads pause (T154a, Reading 4).** `HostLoop` and
  `LocalHost` never call `paused()`: intake, the AI hook and deliver run on
  a paused host, and only `Host::advance` declines to tick (a `Restore`-
  paused load must still deliver and take its unpause). Do not add a paused
  guard to `run_cycle` or to intake/deliver.
- **`run.rs` never blocks (T154a, Reading 9).** It reads no clock, starts
  no thread, sleeps nowhere and uses only `try_send`/`try_recv`; the one
  thread and the `Instant` reads are T154b's `runner.rs`. A blocking call
  in `run.rs` would put the frame loop behind a peer's socket or queue.
- **A lane-1 call is traced in `lane1` with its `at`, never in `calls` (T150c).**
- **Receipts are taken only when the transport's lane-1 queue is empty (T150c).**
- **Never hold or retry a sample (T150c).**
- **`quic.rs` reaches lane 1 only through `crpg-net-quic`'s lane-1 API (T150c).**

- **`rejections()` is the only place a rejection is defined (T040a).** A
  consumer logs `report.rejections()`, never its own reading of `calls`,
  `hellos` or `resumes`. `ingest` never decodes, so an undecodable frame is
  `Staged` and an `Admission` rejection, not an `Ingest` one; a `QueueFull`
  `Ingest` is held, not rejected; and `IntakeObserver` must not change host
  or adapter state.

- **The binary never reads a clock: the loop starts at `START_MS` (T040b).**
  Load, start and loop use `now_ms = 0` and the clock is
  `SystemClock::starting_at(START_MS)`, so the clock origin equals the loop
  start. Do not read the wall clock in `main.rs` (`SystemTime` and `Instant`
  are fenced there); the host's time is per process and nothing compares it
  across processes. A rejection line's `t` is the loop's `now_ms`, not a
  multiple of the 50 ms period.
- **The sidecar is written before the load (T040b).** `<save>.incarnation` is
  spent (`last + 1`, absent is 1) before `load_host_file`, so a crash after
  clients bound never reuses it, and a refused load still spends one. Never
  move the write after the load or ask the operator for a value, and never
  spend one before the cheap checks (config, log, certificate, campaign,
  invitations, mode) have passed.
- **`finish` exits while holding the lock; never release it first (T040b).**
  The console `quit` and the signal handler both run `finish`, which takes the
  runner handle out of the shared slot and calls `std::process::exit` with the
  guard held, so the other caller blocks until the process ends. Releasing the
  guard before the exit lets the second caller find an empty slot and exit
  early, with the save unfinished. The end-of-input wait calls the loop with
  the guard held once per cycle, so a pending signal never waits longer than
  one cycle.
- **Closing the Windows console window does not guarantee a save (T040b).**
  Windows ends a process soon after its handler returns for a console close,
  log-off or shutdown event, and `ctrlc`'s handler returns at once. Ctrl-C,
  Ctrl-Break and a wrapper that sends Ctrl-C do save; a native service needs
  such a wrapper; a forced kill never saves. The save file stays whole either
  way (atomic replace).
- **PEM is told apart by its header, then decoded from the header (T040b).**
  A certificate or key file is PEM when its bytes after leading ASCII
  whitespace start `-----BEGIN`; the decoder needs the header at the start of a
  line, so the binary passes it the block with that whitespace dropped, never
  the whole file. Any other file is DER, passed through unchecked for `bind` to
  validate, and a PKCS#1 or SEC1 PEM key is "no items found".
- **`engaged` is host state: never saved; only `advance` under real-time
  `fight_mode` sets it (T165a).** The latch is set after `advance`'s own
  successful `tick()` when `crpg_sim::engagement_due` holds and
  `settings.fight_mode` is `RealTime`; a `TurnBased` host requests the switch
  instead and never latches. Do not latch in `tick`, while paused, or from a
  restore (a restored host starts `false`), and never clear it: it is not in
  `World`, the journal, a capture or the checkpoint, and one encounter per
  host lifetime.
- **`legal_orders` is not `legal_intents`: never change `legal_intents` for
  real time, because the peer NPC gates on it (T165a).** `legal_intents`
  stays the turn-head list; a real-time host's options come only from
  `legal_orders`, which lists every eligible controlled combatant in replica
  ids and maps `Stop` to nothing. Widening `legal_intents` would wake the peer
  NPC in every real-time session and change `host_v3_session.rs`'s pin.
- **Approaches are host state: never saved; `advance` runs the step before
  the pause check, `tick` never does (T166b).** `approaches` is empty in
  `assemble` (so after every constructor and `load_checkpoint`), is never in
  `World`, the journal, a capture or the checkpoint, and `authority_hash`
  does not see it. `approach_step` runs right after `decide_move_window` so a
  floor click decided in the same window wins, and it runs while paused
  (W5 starts the route on unpause, and an order may be stored, ADR-0029 P2).
  Do not add a pause guard and do not run it from `tick`.
- **Twins are not options: never put an out-of-range action in
  `legal_intents` or `legal_orders` (T166b).** They come only from
  `approach_orders`, and the same `approachable` predicate gates listing and
  the real-time admission, so an offered twin is accepted while state is
  unchanged and an unlisted one is refused. Widening either option list wakes
  the peer NPC and changes `host_v3_session.rs`'s pins.
- **A lane-1 move or halt ends an approach only for a move received after the
  approach (`moves_from`); keep B-4 (b) in `decide_move_outcome` (T166b,
  D82c (a)).** An accepted `MoveTo` or `Halt` removes the actor's entry there
  when the slot's admission order is at or after the entry's `moves_from`, so
  the hero goes where the player clicked and does not turn back; an earlier
  floor click decided after the admission leaves the walk in place, and the
  later click wins. A rejected lane-1 intent changes nothing. An accepted
  lane-0 `UseAbility` whose ability and target are the entry's marks it
  `ordered` instead of removing it (Reading 10), and only a *different*
  accepted action ends it.
- **A turn-based approach is a `DeclareMove` plus a host-action strike; never
  put both in one command record (the event bound) (T166e).** The admission
  rewrites the resolved action to `Intent::Move(turn_approach's point)`, so
  the existing C-2 turn/route/move checks run unchanged and the command record
  keeps exactly one `Moved`; after `commit_accepted`, and only when the
  original strike then validates, it runs `host_action` for the strike, whose
  events form their own `HostRecord`. `turn_approach` is the one predicate for
  `approach_intents` and admission, so an offered twin is accepted and an
  unlisted one keeps today's `OutOfRange` refusal.
- **Page passes ride in the two operation tails and nowhere else (T168b).**
  `complete_host_op` runs the pass over the operation's own range before its
  record, and `commit_accepted` reads the page events before its
  acknowledgement and runs the `PeerCommand` pass after its tail; only a pass
  that journaled gets its own `HostOp::Action` record. A new commit path must
  reach one of those two tails (or the pages never see the deaths it commits)
  and must not run a second pass. The binding, limits and run queue are never
  saved: rebind after every load, and an unbound host runs no pass. The
  256-slice cap is per pass, not per tick. Only a bound host needs the extra
  reservations: `tick` reserves a record and `accepted_room` room for two. A
  pass calls `HistoryWorld::run_script`, never hands the interpreter a
  `&mut World` directly, and its faults are reports, never retried.

- **Accepted evidence is `Accepted`, never a synthetic `Stop` (T195a).**
  `commit_accepted` and `capture_accepted` take `&Accepted` (`Combat { actor,
  target, outcome }` or `Control { actor }`), built by `Accepted::from_combat`
  for a combat action and as `Control` for `Pause`, `Unpause`, `RequestMode`
  and a lane-0 `DeclareMove`. `involved_entities` and the captured outcome read
  it; do not stand a `CombatAction::Stop` in for a control again, and give a
  new kind of accepted command its own `Accepted` variant.

- **One operation entry; the host never calls the sim directly (T195b).** The
  host reaches the sim for any combat action or operation only through
  `Host::enter_operation` (A1.3 steps 1–7; `g21`'s B8 pins that no production
  file calls `.perform_action(` and only `operation.rs` calls
  `.apply_operation(`). The entry runs no reservation and no tail: a new caller
  reserves first, then runs one of the two tails (`commit_accepted` or
  `complete_host_op`), so it adds no third. v1–v4 checks (decode, epoch, seq,
  freshness, resolution, classification, reservation) stay before the entry and
  every refusal maps back through `as_performed` to the `HistoryError` the
  caller already matched. Controls (`Pause`, `Unpause`, `RequestMode`, lane-0
  `DeclareMove`) never enter. Evidence is `Accepted` (no synthetic `Stop`);
  `Intent` gets no sixth variant (ADR-0039 A0 (b)). The registry is built in
  `assemble`, installed once by the first `attach`, never changed after; never
  saved.

- **`Intent` is four controls and one operation; `combat` is the mapped
  action (T195c, AT20 host half).** `Intent` is exactly `Operation(Operation)`,
  `Pause`, `Unpause`, `Mode` and `Move`; do not add a sixth variant, and no
  `match` on `Intent` has a wildcard arm (a new variant must fail to compile
  at every reader). A resolver builds a v1–v4 combat verb only through
  `Resolved::combat(actor, action)` (it sets the operation and `combat:
  Some(action)` from the one action, so they cannot disagree) and a control
  only through `Resolved::control`. `admit` classifies and keeps the approach
  bookkeeping from `resolved.combat`; the turn-based approach rewrite sets
  `intent = Intent::Move(..)` and `combat = None`. `Intent` and `Resolved` are
  `Clone`, not `Copy`; `Frame` stays `Copy`. The host cannot rebuild a
  `CombatAction` from an `Operation`, which is why `combat` exists.

- **`attach` acts once per host (T196b).** The first successful `attach`
  installs the baked mesh, the page interpreter (`Limits::DEFAULT`), the
  bootstrap settings at `now_ms`, the registry (bundle id `u(0)`, the
  definition's declared signatures and the bootstrap's handlers) and the
  attachment digest; a second call is `AlreadyAttached`. Every check is
  read-only and ordered (closed, attached, time regression, saved-digest
  mismatch, zero timer, registry, interpreter, bounds, bake), so a refused
  `attach` changes nothing.
  The registry with no declared operation equals `OperationRegistry::builtins()`.
  The attachment and the registry are host state: never saved. `Digest` and
  the rest of the definition types come through `crpg-game`'s re-exports; do
  not add a `crpg-data` edge.

- **A version 2 load is gated until it is attached (T196e).** A host restored
  from a save that carries a digest refuses `bind_peer`, `bind_snapshot_peer`,
  `bind_v3_peer`, `bind_v4_peer`, `host_action`, `host_move`, `move_to`,
  `halt`, `place`, `request_mode`, `tick`, `advance`, `drive_ai` and `unpause`
  with `NotAttached`, each right after its own `Closed` check and before any
  other check or change. A new entry that operates a host belongs in that list
  with one `require_attached()?` line. Version 1 loads, bare checkpoint
  restores, `Host::new` and `from_history` are never gated (Reading 7, until
  row F0f); a restore that skips `attach` runs with no pages bound.
- **The save header is version 1 unless the host carries a digest (T196e).**
  `save_host_file` writes version 2 only when `definition_digest()` is `Some`
  (attached, or loaded from a version 2 save); any other host writes today's
  version 1 bytes. Never move a version 1 byte. The digest is host state
  copied into the header, not part of the checkpoint JSON, and a version 1
  load attaches and is stamped, so its next save is version 2.
- **`start` is the one world bootstrap (T196c).** `opening(definition)` reads
  `entry_encounters()` only (first `engage`-absent in `settings.initial_mode`,
  else first nonempty `engage` in `RealTime`, else none) and is recomputed by
  the shared install for seat grants; no opening is stored. Seat members come
  only from placements through the seat plan (no `EntityId` argument, no
  file), each in `entry.area` not already live is a creature record at its
  authored transform (nothing moved to `entry.spawn`), and the record ruleset
  is the opening's or the sole ruleset. A second `start`-side rule belongs in
  the shared `prepare`/`install`, not beside one caller.

- **The AI driver keeps no session; its pacer is never saved (T196d).**
  `AiDriver` acts for `Host::ai_actors()` (attached combatants no seat
  placement names, ascending) with `Host::ai_sides()`, gated by `Host::ai_due`,
  waiting `AI_STEP_DELAY_MS` (600 ms by default; `with_delay` overrides it)
  before each act. A closed host is `Err(Closed)` first with the driver
  unchanged; not the AI's turn disarms; disarmed arms at
  `now_ms.saturating_add(delay_ms)`; armed at or past due disarms and calls
  `drive_ai` once with `MVP_AI_BUDGET`, discarding the report. `step_quic` is
  the same over `quic.host()` and `quic.drive_ai` with no closed arm;
  `into_hook`/`into_quic_hook` box it for the existing AI stage of the
  unchanged cycle order. It stores only the delay and due time, never a
  session or RNG, and a restore starts disarmed. A seat with no client is never
  AI-driven (Decision 4). `run.rs` must not name `crpg_ai`.

### Where the host's code lives (F0d-1)

The full per-file map of `src/host.rs` and `src/host/` is in
[`docs/architecture/crpg-server.md`](../../docs/architecture/crpg-server.md#file-map);
it is the only copy. A new `Host` method goes in the child module of its area as
the map assigns it, widens only to `pub(super)` (never `pub(crate)`), and every
production child file imports by name from the defining module (no glob).

- `src/host/frames.rs`: frame encoding, staging commits and egress pacing helpers.
- `src/host/grants.rs`: grant normalization, narrowing tests, lookup and entity mapping.
- `src/host/peer_view.rs`: `PeerView` projection and widening ops over one peer's grants.
- `src/host/receipts.rs`: receipt codes, throttle accounting and retry-cache helpers.
- `src/host/records.rs`: host record and captured outcome builders.
- `src/host/resolve.rs`: intent resolution, authority checks and lane-1 reset helpers.
- Unit tests live in `src/host/tests/` as one group file per test group; shared
  helpers are `pub(super)` and imported in `tests/mod.rs`.
- Every new child file begins with `//! …`; production files under `src/host/`
  import by name from the defining module, test modules may glob
  (`use super::*;`), and `host_production_children_import_explicitly` in
  `tests/run_source_rules.rs` rejects a glob in any production child's `use`
  statement. Moved items widen only to `pub(super)`, never `pub(crate)` (except
  the four `grants` helpers that `quic.rs` imports through `host.rs`'s
  `pub(crate) use`).
- `#[cfg(test)] mod tests;` must stay the last item of `host.rs`: the source
  fence cuts the file at that declaration, so declaring it earlier would drop
  the rest of `host.rs` from the scan.

- **One loaded area (T200).** The host's `campaign` holds exactly one area
  until F11. Reach it only through `held`, `with_area` or
  `area_mut(area_key)`; never `insert_area`, and never a second copy of the
  area key (it is derived from `held()`). `held_area(&self.campaign)` is the
  form where a borrow must stay on the one field. With empty campaign state
  `authority_hash` is `history_hash` of that area, so every save and hash is
  byte-identical to the one-`HistoryWorld` host.

### Protocol v5 sessions (T204r2)

- `bind_v5_peer` is `bind_v4_peer` with `V3Session.v5` set: test a v5 session
  with `v3.v5` or `v5::is_v5`, and check it before `v3.v4`, because a v5
  session has v4 state too (`session_wire` is 5). Any new lane-0 delta a v4
  session receives must be encoded through `v5::encode_page` or
  `v5::encode_delta`, or a v5 session gets a v4 frame it cannot decode.
- An `OperationFrame` never reaches `resolve_v3` or `resolve_action`, and
  `host/v5.rs::resolve` keeps the order (a) id, (b) target in the view, (c)
  `admit`, (d) actor in view and control. Do not add a check that answers a
  hidden, a never-issued or an uncontrolled creature differently from the
  others, and do not put world text or a count in a status: a refusal is a
  code and at most a well-formed rule id.
- A v5 operation's one reply is an `OperationResult` (`reject`'s `answer`, or
  the accepted page's lead with `IntentHeader::header_answers`); a frame-level
  refusal stays a `Receipt`. `CacheEntry.answer` is what a resend re-sends.
- The three combat ids go through `Resolved::combat`, so the approach path is
  v4's; `tests/host_approach_v5.rs` compares it with a v4 session step by step.

## Agent log

- 2026-10-04 (UTC) · claude-code + T022 · Opened the crate contract with the host invariants, the D20 dependency boundary, the gate list and the traps found while implementing T022, so later transport and persistence tasks start from the as-built rules.
- 2026-10-05 (UTC) · claude-code + T039 · Added the `save` module to the surface, fenced filesystem I/O to `save.rs` through `crpg-persist` (invariant 7 amended, not weakened), recorded the approved `crpg-persist` edge and the `host_save` gate, and listed the save-adapter traps.
- 2026-10-06 (UTC) · claude-code + T023b · Added the `quic` module to the surface, amended invariant 7 to fence network I/O to `quic.rs` through `crpg-net-quic`, replaced the QUIC-crates sentence with the path edge, added the `host_quic` gate, and listed the adapter traps, including the approved correction that a hold can lose frames to the rate budget.
- 2026-10-30 (UTC) · opencode/deepseek-v4.1-flash-free + T024h1 · Added the snapshot-session public surface and host traps (opt-in kind, ordinal acks, `DeliveryKind`, atomic staging) and replaced the old "narrowing fences" trap with the per-kind rule, so the crate contract matches ADR-0031.
- 2026-11-01 (UTC) · opencode-go/deepseek-v4.1-flash + T024h2 · Added the adapter surface and traps for the `/2` path (ordinal acks live/departed/shutdown, no legacy `try_send`/`try_recv`, `bind`/`bind_dual` only), so the crate contract matches the as-built QUIC adapter and the ADR-0026 addendum.
- 2026-11-02 (UTC) · opencode-go/deepseek-v4.1-flash + T047a · Recorded `LegalIntent`, `Host::legal_intents` and `Host::replica_id` in the surface, so the bridge read API is known to be trusted, read-only and non-authorizing rather than a client capability.
- 2026-11-14 (UTC) · claude-code/claude-sonnet-5-5 + T141s · Amended invariants 1 and 3 (host operations journal as `HostRecord`s and are captured before the sim acknowledgement) and added the version-1-unless-a-host-record, no-`commit_accepted`-for-host-operations and four-event-bound traps, so the contract matches checkpoint version 2.
- 2026-11-14 (UTC) · claude-code/claude-sonnet-5-5 + T141a · Added `host_action`, `request_mode` and `awaiting_orders` to invariant 1's trusted ops and a trap that AI control is the caller's fact and a host action is never a peer command.
- 2026-11-14 (UTC) · claude-code/claude-sonnet-5-5 + T141b · Added the traps for `tick` versus `advance`, unpersisted pause and settings, and the caller-time timer, and amended invariant 1 to name the T141b pause calls, so the contract matches the pause and timer code.
- 2026-11-14 (UTC) · claude-code/claude-sonnet-5-5 + T141c · Added the v3-session trap (no stored map, atomic staging into a paced outbox, interim v3 guards) and named the `bind_v3_peer` family in the surface, so the contract matches the v3 session code.
- 2026-11-14 (UTC) · claude-code/claude-sonnet-5-5 + T141d · Replaced the interim v3 trap with the publication traps (frame_spans only, never-blocking v3 sessions with per-session fences, exact v3 codes behind `cached_status_v3`), so the contract matches the v3 pipeline.
- 2026-11-14 (UTC) · claude-code/claude-sonnet-5-5 + T141e · Added the v3 timing trap (throttled sessions lose notices and receipts, never state; gate every delta frame through `Throttle`; heartbeat only on a running tick) so the contract matches the throttle and heartbeat code.
- 2026-11-15 (UTC) · opencode-go/deepseek-v4.1-flash + T037a · Recorded the navigation surface (`NavBinding`, `HOST_ROUTE_TAG`, the four error variants, the seven `Host` calls), the approved `crpg-nav` edge and the four movement traps (one `plan_route`, an unpersisted mesh, tag 0, zero-event ops publish nothing), so the crate contract matches the host's navigation state.
- 2026-11-15 (UTC) · opencode-go/deepseek-v4.1-flash + T037b · Recorded the v4 session surface (`bind_v4_peer`, `set_position_withheld`, `NotV4Peer`) and its traps (v4 as a v3 session plus state, `frame_spans` with one `event_seq` per frame and the v4 outbox bound, `Moved` under the page's position grant, and a refused `DeclareMove` consuming no lane-0 state), so the crate contract matches the v4 wire the host now speaks.
- 2026-11-15 (UTC) · opencode-go/deepseek-v4.1-flash + T037c · Recorded `POLICY_SAMPLE_REFRESH_TICKS` and `Host::take_samples` in the surface, amended the interim `DeclareMove` trap, and added the three movement traps (the turn check precedes navigation; samples replace, never append; samples never enter a delivery log and count toward lane-1 egress), so the crate contract matches the turn-based move and the samples the host now produces.
- 2026-11-16 (UTC) · opencode-go/deepseek-v4.1-flash + T037d · Recorded the lane-1 surface (`MoveAdmission`, `Host::ingest_move`, `Host::take_move_receipts`) and its four traps (lane 1 keeps its own state, decisions happen only in `advance`, steps 1–8 never consume a sequence, a lane-1 receipt is never dropped), and corrected the T037c egress trap to `V4State::lane1_egress`, so the crate contract matches the lane the host now admits and decides.
- 2026-11-17 (UTC) · opencode-go/muse-spark-1.3-contributor + T037b · Recorded fix round 3b's six `host.rs` unit tests for the surviving mutants (s11, b07, w09, p12, p22, p24) and the b03/p06 equivalence reports, so the contract knows the suite pins the multi-frame staging count, the handle sentinel, per-session withheld publication, 256-op chunking, empty-page capture and the page `event_seq` sentinel.
- 2026-11-17 (UTC) · opencode/deepseek-v4.1-flash-free + T154a · Added the sixth module `run` to the surface (the loop, `Hosting`, the local link types and the errors) and the pause and no-blocking traps, so later parts extend an accurate contract instead of rediscovering that the loop never reads pause and must never block.
- 2026-11-17 (UTC) · opencode-go/muse-spark-1.3-contributor + T025b-i · Recorded the host-side reconnect grace surface (ticket, grace, resume, fence), the grace-map bound in invariant 6 and the two T025b traps (a grace is not a binding; never build Accept without the proof), so the crate contract matches the reconnect code.
- 2026-11-18 (UTC) · opencode-go/deepseek-v4-pro + T025b-q · Recorded the resumable-adapter surface (`start_resumable`, `is_resumable`, `ResumeReport`/`ResumeOutcome`, `resumes`, the four `HostCall` variants, `FenceCause::Resumed`) and rewrote the `start`-precondition trap into the `start`/`start_resumable` split, so the crate contract matches the QUIC resume route the crate now speaks.
- 2026-11-19 (UTC) · opencode-go/muse-spark-1.3-contributor + T154b · Added the seventh module `runner` to the surface (the `Clock`, `SystemClock`, `spawn` and `RunnerHandle` items) and amended invariant 7 with R-6's fenced exception, so the contract names the one thread and clock the crate now owns.
- 2026-11-19 (UTC) · opencode-go/muse-spark-1.3-contributor + T154c · Named `LinkStats::held_moves` in the surface, so the contract records the lane-1 hold counter the local link now reports.
- 2026-11-19 (UTC) · opencode-go/deepseek-v4-pro + T153 · Added the AI-driver surface (`AiBudget`, `AiReport`, `AiStep`, `MVP_AI_BUDGET`, `Host::drive_ai`), the approved `crpg-ai` edge, the caller's-actors note on the T141a trap, and the four T153 traps (one turn-based step per call; `ai_turn` is host state that a restore restarts; `decide` gets the host's own mesh or `None`; only `Closed` is an `Err`, refusals are steps), so the crate contract matches the AI driver the host now runs.
- 2026-11-19 (UTC) · opencode-go/deepseek-v4.1-flash + T150c · Recorded the `/3` movement route's `quic` surface (`V4Invitation`, `Lane1Call`, `Lane1Trace`, `register_v4_invitation`, `advance`, the five lane-1 report counts, `undelivered_receipts`), added its gate and the four lane-1 traps, so the crate contract matches the route the adapter now serves beside `/1` and `/2`.
- 2026-11-20 (UTC) · opencode-go/deepseek-v4.1-flash + T154d · Recorded the dedicated hosting's surface (`QuicHosting`, `QuicAiHook`, and `QuicHost::{flush, drive_ai, pause, unpause}`, with `flush` as `pump`'s phases 4–7), so the crate contract names the stages the dedicated loop now runs.
- 2026-11-21 (UTC) · claude-code/claude-sonnet-5-5 + T040a · Recorded the rejection and intake-observer surface and the trap that `rejections()` is the only definition of a rejected client message, so the dedicated binary logs the library's reading rather than its own.
- 2026-11-21 (UTC) · claude-code/claude-sonnet-5-5 + T040b · Recorded the dedicated binary's surface, amended invariant 7 for the OS adapter with its fence kept, noted the `ctrlc` and `rustls-pki-types` edges and the `server_binary` gate, and added the traps (no clock in the binary, the sidecar before the load, `finish` exits holding the lock, the Windows console-close limit, and PEM decoded from its header), so the crate contract matches the program the crate now ships.
- 2026-11-21 (UTC) · claude-code/sonnet-5.5 (implementer) + T155a · Added the trap that a grace or a resume un-admits a v4 session's unanswered lane-1 intents, so no one decides a graced session's slots or skips the reset.
- 2026-11-21 (UTC) · claude-code/sonnet-5.5 (implementer) + T155c · Recorded `Rejection::Move` and the `/3` resume route in the surface, and named `bind_movement_resumable` in the `start` trap, so the crate contract matches the adapter.
- 2026-11-21 (UTC) · claude-code/sonnet-5.5 (implementer) + T155d · Recorded the `movement` key, the v4 invitation keys and the start-line suffix in the binary's surface, so a change to them is known to be a contract change for T155e's smoke and every operator.
- 2026-11-22 (UTC) · opencode/deepseek-v4.1-flash-free + T157d · Added the traps that engagement belongs to `advance` after its own tick and that lane 1 and `set_route` share the turn-head predicate, so nobody engages from `tick`/while paused or holds a finished fight's survivors.
- 2026-11-29 (UTC) · opencode/deepseek-v4.1-flash-free + T165a · Recorded the fight-mode surface (`HostSettings.fight_mode`, `Host::{engaged, ai_due, legal_orders}`) and the two traps (`engaged` is host state only `advance` sets; `legal_orders` is not `legal_intents`), so the crate contract names the real-time fight without widening the turn-head read.
- 2026-11-29 (UTC) · opencode-go/deepseek-v4.1-flash + T166b · Recorded the approach surface (`ApproachIntent`, `Host::{approach_orders, approach}`) and the three traps (approaches are host state the step owns in `advance`; twins are not options; a lane-1 move or halt ends one), so the crate contract names the real-time walk-into-reach the host now carries out.
- 2026-11-29 (UTC) · opencode-go/deepseek-v4.1-flash + T166b · Signed the surface and trap entries on the commit date and confirmed AR6's control fixture (`ar()` with A's pool at max 2), so the contract's docs carry the entry its own task owes.
- 2026-11-29 (UTC) · opencode-go/deepseek-v4.1-flash + T166b fix A · Narrowed the lane-1 trap with B-4 (b)'s `moves_from` comparison, so a later task does not un-admit an earlier floor click decided after the admission.
- 2026-11-29 (UTC) · opencode-go/deepseek-v4.1-flash + T166e · Recorded the turn-based approach surface (`Host::approach_intents`) and the trap that it is one `DeclareMove` plus a host-action strike, never both in one command record, so the crate contract names the turn-based walk-up path without widening `legal_intents`.
- 2026-12-03 (UTC) · opencode/deepseek-v4.1-flash-free + T168b · Recorded the event-page surface (`MAX_PAGE_RUNS`, `PageTrigger`, `PageRun`, the four `Host` calls), the approved `crpg-script` edge, and the trap that passes ride in the two operation tails, rebinding follows every load, and the cap is per pass, so later commit paths cannot strand a death or a due holder.
- 2026-12-22 (UTC) · opencode/deepseek-v4.1-flash-free + T176 · Added the `--unbound-pages` flag, the `pages` stage, the `pages=unbound` start-line token and the quest-only stopgap warning to the binary surface, and named `Host::quest_count` in the T168b items, so later tasks and F0l know what the guard does and what it removes.
- 2026-12-22 (UTC) · opencode-go/deepseek-v4.1-flash + T177 · Documented the host split's six child files and `host/tests/` layout, the `use super::*;` convention, the `pub(super)`-only widening rule and the last-item fence trap, so later F0d splits and test moves follow the same structure.
- 2026-12-22 (UTC) · opencode-go/deepseek-v4.1-flash + T207 · Replaced the six production `host/` children's globs with explicit imports, trimmed the 17 names from `host.rs`, restored the tests' five missing imports and documented the `host_production_children_import_explicitly` guard, so production child imports no longer depend on the parent's import block and a glob cannot return.
- 2026-12-22 (UTC) · opencode-go/deepseek-v4.1-flash + T178 · Pointed the host-code section at the architecture file map, stated the new-method placement, `pub(super)`-only and explicit-import rules, and re-pointed the moved items to their new child files, so the crate contract matches the completed host split.
- 2026-12-22 (UTC) · claude-code/opus-5.5 (manager) + T178 review fix · Named `src/host/lane1.rs` beside the other homes of the sample projection helpers, because the review found `project_tick_samples` had moved there and the sentence still omitted it.
- 2026-12-23 (UTC) · opencode/deepseek-v4.1-flash-free + T179 step 1 · Added the shared-test-fixtures trap naming `tests/support/mod.rs`, named imports, and the quic rig's separate copies, so later fixture edits and tests go to the one module and do not assume the rig shares it.
- 2026-12-24 (UTC) · claude-code/sonnet-5.5 (implementer) + T195a · Added the "Accepted evidence" trap (the accepted tail records one `Accepted` value; no synthetic `Stop` for a control), so a later commit path adds a variant instead of faking a combat action.
- 2026-12-24 (UTC) · claude-code/sonnet-5.5 (implementer) + T195b · Added the "One operation entry" trap (the host reaches the sim only through `enter_operation`, which runs no reservation and no tail; v1–v4 checks stay first and refusals map back through `as_performed`; controls never enter; no sixth `Intent`; the registry is never replaced), so a new commit path reuses the entry and one of the two tails.
- 2026-12-24 (UTC) · claude-code/sonnet-5.5 (implementer) + T195c · Added the "`Intent` vocabulary" trap (`Intent` is exactly the four controls and `Operation`; `Resolved.combat` is set only by `Resolved::combat`; classification and the approach bookkeeping read it, the turn-based rewrite clears it; no wildcard `match` on `Intent`), so a new resolver or control cannot add a sixth variant or let the operation and the mapped action disagree.
- 2026-12-26 (UTC) · opencode-go/deepseek-v4.1-flash + T196b · Added `Bootstrap`, `BootstrapError` and `Host::{attach, is_attached, definition_digest}` to the surface, the `crpg-game` edge to allowed dependencies, the registry-installed-once wording and the `attach`-once trap, so the contract matches the attach binding F0l part b lands.
- 2026-12-26 (UTC) · opencode-go/deepseek-v4.1-flash + T196b fix · Noted that tests pin the registry install, the `AlreadyAttached` precedence and the `now_ms` that `attach` records, with the registry call-site comment updated to match, so the attach mutants are caught.
- 2026-12-26 (UTC) · opencode-go/deepseek-v4.1-flash + T196c · Added `SeatGrant` and `Host::{start, seat_grants, placements, area}` to the surface and the `start`-bootstrap trap (opening rule, seat members and grants derived by the shared install), so the crate contract matches the `start` half of F0l part c.
- 2026-12-26 (UTC) · opencode-go/deepseek-v4.1-flash + T196d · Added `Host::{ai_actors, ai_sides}` and `AI_STEP_DELAY_MS`/`AiDriver` to the surface and the AI-driver trap (no session, never-saved pacer, closed-first, both hostings' hooks), so the crate contract matches the one driver F0l part d lands.
- 2026-12-27 (UTC) · claude-code/sonnet-5.5 (implementer) + T196e · Added the digest save header items to the surface, the v2 header and `NotAttached` gate traps, and widened the header-narrows-ceiling and attach-once traps, so the crate contract matches the digest header F0l part e lands.
- 2026-12-28 (UTC) · opencode-go/deepseek-v4.1-flash + T196f · Added the eighth module `serve` and its items to the surface and named `src/serve.rs` beside `src/main.rs` in invariant 7 with the same fence, so the crate contract matches the lifted start-up stages and `load_definition`.
- 2026-12-28 (UTC) · opencode-go/deepseek-v4.1-flash + T196g · Rewrote the T040b binary-surface paragraph for the campaign-directory configuration, `mode`/`seed`, slot invitations, the `ai` flag and the removed keys and F0x guard, and updated the T176 and sidecar notes, so the crate contract matches the binary on a campaign directory.
- 2027-01-02 (UTC) · claude-code/sonnet-5.5 (implementer) + T200a · Made invariant 1 name the `Campaign` and added the one-loaded-area trap, so the contract matches a host that holds a `Campaign` with one area.
- 2027-01-02 (UTC) · claude-code/sonnet-5.5 (implementer) + T200b · Named `CHECKPOINT_VERSION_CAMPAIGN`, widened the write-version trap to version 3 and the bound rule to campaign state, so the contract matches a host that saves campaign state.
- 2027-01-02 (UTC) · claude-code/sonnet-5.5 (implementer) + T204r2 · Added "Protocol v5 sessions (T204r2)" to the traps: the `v5` flag, the wrapping helpers, the resolution order that keeps hidden, missing and uncontrolled alike, and the one-answer rule, so the contract matches a host that serves v5 operations.
