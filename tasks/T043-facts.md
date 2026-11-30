# T043 facts: intent rate/queue policy and rejection codes (`crpg-server`)

Fact sheet for `T043`. Facts only: no recommendations, no proposed types, no
opinions. Each entry cites an existing `path:line`.

## 1. Requirements

- `spec intent rate limit` (`docs/CRPG_ENGINE_SPEC.md:807`): "Every intent is
  validated against `legal_actions` before execution, with an explicit rate
  limit and payload size cap."
- `spec client intents` (`docs/CRPG_ENGINE_SPEC.md:795`): client → server is a
  small closed set of intents, never state; no `SetPosition`, `ApplyDamage`, or
  `SetVariable`.
- `spec as built` (`docs/CRPG_ENGINE_SPEC.md:809`): live shapes are
  `crates/crpg-net/src/protocol.rs` (v1) and `protocol_v2.rs` (v2); command
  identity is per-lane sequence (`SEQ_FIRST`..`SEQ_LAST`) with observed tick
  advisory only; hard caps are wire constants (`MAX_INTENT_FRAME_BYTES` 4096,
  `MAX_DELTA_FRAME_BYTES` 65536, `MAX_DELTA_OPS` 256, `MAX_WIRE_STRING_BYTES`
  256); rate and queue limits are separate `POLICY_*` values that can be
  lowered without a wire change; rejection reasons are typed protocol errors.
- `spec tick rate` (`docs/CRPG_ENGINE_SPEC.md:318`): "Server tick: **20 Hz
  fixed** (50 ms). Configurable, but tested at 20."
- `spec anti-cheat` (`docs/CRPG_ENGINE_SPEC.md:816`): "rate and queue limits are
  separate `POLICY_*` values that can be lowered without a wire change."
- `spec data minimization` (`docs/CRPG_ENGINE_SPEC.md:1093`): clients receive a
  generated allowlisted subset; per-client filtering is the H-filter gate.
- `ADR-0012 platform` (`docs/adr/0012-windows-primary-platform.md:32`): embedded
  hosting is not a separate single-player simulation; one authoritative server.
- `ADR-0022 terminal rejections` (`docs/adr/0022-host-session-capture-retirement.md:47`):
  "Terminal rejections reserve before committing. Freshness, authorization, and
  gameplay rejections determine their reason, reserve cache plus receipt-delivery
  room, then commit sequence/cache/delivery."
- `ADR-0022 backpressure` (`docs/adr/0022-host-session-capture-retirement.md:50`):
  "Backpressure is retryable head-of-line blocking in every path."
- `ADR-0026 backpressure` (`docs/adr/0026-quic-host-adapter.md:57`): "When
  `ingest` refuses a frame as `QueueFull`, the adapter holds that one frame and
  reads nothing further from its connection until it stages."
- `ADR-0026 dropped refusals` (`docs/adr/0026-quic-host-adapter.md:61`): "Frames
  refused as `RateLimited`, `FrameTooLarge` or `Unauthenticated` are dropped."
- `ADR-0026 held retries` (`docs/adr/0026-quic-host-adapter.md:62`): "A held
  frame's retries, and any backlog behind it, still spend rate tokens."
- `ADR-0026 fencing` (`docs/adr/0026-quic-host-adapter.md:63`): unbind,
  revocation, narrowing grants, supersession, host-side `SeqConflict` fence and a
  slow consumer all close with `SessionFenced` (9) in `Discard` mode.
- `ADR-0026 slow consumer` (`docs/adr/0026-quic-host-adapter.md:68`):
  `STALL_TIMEOUT_MS` = 10,000 ms of injected time.
- `ADR-0033 fatal table` (`docs/adr/0033-godot-bridge.md:340`): `51`
  `HOST_FAILED` is any other `HostError`, or a rejected NPC intent; fatal.
- `ADR-0033 submit refusal` (`docs/adr/0033-godot-bridge.md:308`): a crafted
  intent naming an unknown `NetId` yields a receipt with code 17, `poll`
  returning 0, and the session live.
- `ADR-0036 rate limits in host` (`docs/adr/0036-movement-and-navigation.md:80`):
  "Pause, coalescing, rate limits and navigation queries stay in the host
  (ADR-0029 T16, P1)."
- `ADR-0036 POLICY_MOVE_IN_FLIGHT` (`docs/adr/0036-movement-and-navigation.md:129`):
  8 unreceipted intents per peer (net policy).
- `E022 ledger` (`tasks/E022-server-editor-api-shapes.md:17`): "Handshake/auth/
  session/rate-limit policy (accounts deferred per §22, so what *is* auth?)"
  is listed as an unspecified API shape.
- `IMPLEMENTATION_PLAN T043` (`docs/IMPLEMENTATION_PLAN.md:194`): T043 is
  `C → I`, `crpg-server`, prerequisite T022, "Intent rate/queue policy and
  rejection codes (E022 ledger). H-filter".
- `DECISIONS T043`: none found (no `DECISIONS-*.md` entry names T043).
- `ADR-0036 line ~80 rate limits`: ADR-0036 line 80 names "rate limits" staying
  in the host.

## 2. Admission today in `crates/crpg-server/src/host.rs`

- `Host::ingest` (`crates/crpg-server/src/host.rs:1997`): byte-level admission;
  signature `(&mut self, peer: PeerHandle, bytes: &[u8], now_ms: u64) ->
  Result<IngestDisposition, HostError>`.
- `closed check` (`crates/crpg-server/src/host.rs:2003`): returns
  `HostError::Closed` when shut down.
- `time check` (`crates/crpg-server/src/host.rs:2006`): `check_time(now_ms)?`,
  then `last_now_ms = now_ms`.
- `unbound peer` (`crates/crpg-server/src/host.rs:2013`): no session →
  `IngestDisposition::Refused { status: ReceiptStatus::Rejected(
  RejectionCode::Unauthenticated) }`.
- `rate budgets` (`crates/crpg-server/src/host.rs:2018`): both
  `session.intent_frames.consume(now_ms, 1)` and
  `session.intent_bytes.consume(now_ms, bytes.len() as u64)` deduct per attempt;
  if either fails → `RejectionCode::RateLimited`.
- `frame size cap` (`crates/crpg-server/src/host.rs:2023`): `bytes.len() >
  MAX_INTENT_FRAME_BYTES` → `RejectionCode::FrameTooLarge`.
- `queue caps` (`crates/crpg-server/src/host.rs:2026`): checks
  `session.ingress_frames + 1 > caps.per_peer_frames`,
  `session.ingress_bytes + bytes.len() > caps.per_peer_bytes`,
  `self.ingress.len() + 1 > caps.host_frames`,
  `self.ingress_bytes + bytes.len() > caps.host_bytes`; on failure →
  `RejectionCode::QueueFull`.
- `stage` (`crates/crpg-server/src/host.rs:2034`): increments
  `session.ingress_frames`, `session.ingress_bytes`, `self.ingress_bytes`,
  pushes `StagedCommand { peer, bytes }`, returns `IngestDisposition::Staged`.
- `IngestDisposition` (`crates/crpg-server/src/host.rs:425`): `Staged` or
  `Refused { status: ReceiptStatus }`.
- `Host::pump` (`crates/crpg-server/src/host.rs:2047`): drains staged commands
  FIFO; stops at first head whose reservation fails (stays staged); returns
  `PumpSummary`.
- `PumpSummary` (`crates/crpg-server/src/host.rs:453`): `admitted`, `applied`,
  `rejected`, `backpressured` (0 or 1), `dropped_replies`,
  `results: Vec<AdmissionResult>`.
- `AdmissionResult` (`crates/crpg-server/src/host.rs:438`): `peer`, `seq:
  Option<u64>`, `status: ReceiptStatus`, `cached: bool`,
  `retained_in_ingress: bool`.
- `Host::admit` (`crates/crpg-server/src/host.rs:2201`): §3 pipeline per staged
  command: decode → session epoch → per-peer seq/cache → freshness →
  mapping/ownership/disclosure → reservation → execution.
- `decode step` (`crates/crpg-server/src/host.rs:2213`): `self.decode(peer,
  &staged.bytes)`; on error → `map_codec(error)` rejection, no sequence
  consumed.
- `epoch step` (`crates/crpg-server/src/host.rs:2225`): missing session or
  `frame.epoch != session.epoch` → `RejectionCode::SessionExpired`.
- `cache-first` (`crates/crpg-server/src/host.rs:2245`): if `entry.seq ==
  frame.seq` and canonical matches → `cache_hit`; else →
  `RejectionCode::SeqConflict` and `self.fence(peer)`.
- `seq exhaustion` (`crates/crpg-server/src/host.rs:2258`): `next_new_seq >
  SEQ_LAST` → `RejectionCode::SeqExhausted`.
- `seq gap` (`crates/crpg-server/src/host.rs:2265`): `frame.seq >
  next_new_seq` → `RejectionCode::SeqGap`.
- `stale seq` (`crates/crpg-server/src/host.rs:2272`): `frame.seq <
  next_new_seq` → `RejectionCode::StaleSeq`.
- `freshness` (`crates/crpg-server/src/host.rs:2279`): `observed_tick >
  server_tick` → `FutureTick`; `observed_tick < server_tick - 200`
  (`POLICY_OBSERVED_TICK_WINDOW`) → `StaleTick`.
- `ingest_transfer` (`crates/crpg-server/src/host.rs:4638`): separate path; its
  refusals are `TransferRefusal` (`Unbound`, `NotSnapshotPeer`, `RateLimited`,
  `Malformed`, `WrongEpoch`, `UnknownTransfer`) at
  `crates/crpg-server/src/host.rs:363`.
- `TransferDisposition` (`crates/crpg-server/src/host.rs:350`): `Published`,
  `Resynced`, `Stale`, `Refused(TransferRefusal)`.
- `HostError` (`crates/crpg-server/src/host.rs:586`): trusted API failures
  including `Closed`, `TimeRegression`, `UnknownPeer`, `ServerBusy`,
  `QueueFull`, etc.; `Display` is `<VariantName> at host/admission`.
- `Session` rate fields (`crates/crpg-server/src/host.rs:770`):
  `intent_frames: TokenBucket`, `intent_bytes: TokenBucket`,
  `fail_frames: TokenBucket`, `fail_bytes: TokenBucket`,
  `ingress_frames: usize`, `ingress_bytes: usize`.
- `Session` egress/delivery fields (`crates/crpg-server/src/host.rs:776`):
  `log: VecDeque<LoggedFrame>`, `log_bytes: usize`, `next_event_seq: u64`,
  `delivered: u64`, `generation: u64`.
- `ingress caps` (`crates/crpg-server/src/host.rs:992`):
  `ingress_caps: QueueCaps`, `egress_caps: QueueCaps`, `rates: RateCaps`.
- `Host caps defaults` (`crates/crpg-server/src/host.rs:1056`):
  `ingress_caps: QueueCaps::v1()`, `egress_caps: QueueCaps::v1_egress()`,
  `rates: RateCaps::v1()`.
- `ingest_move` (`crates/crpg-server/src/host.rs:4134`): lane-1 admission
  entry point; returns `MoveAdmission`.
- `MoveAdmission` (`crates/crpg-server/src/host.rs:550`): `Admitted { seq }`,
  `Rejected { seq, code }`, `Duplicate { seq, resent }`, `Refused { seq, code }`.
- `decide_move_window` (`crates/crpg-server/src/host.rs:4394`): host-wide
  lane-1 admission order.
- `approach_step` (`crates/crpg-server/src/host.rs:5490`): real-time approach
  step, run in `advance` after `decide_move_window`.
- `next_move_order` (`crates/crpg-server/src/host.rs:1013`): host-wide
  lane-1 admission order counter, never repeats.

## 3. Existing bounds in `crates/crpg-net` and `crates/crpg-net-quic`

- `PROTOCOL_VERSION` (`crates/crpg-net/src/protocol.rs:25`): 1.
- `MAX_INTENT_FRAME_BYTES` (`crates/crpg-net/src/protocol.rs:58`): 4096.
- `MAX_DELTA_FRAME_BYTES` (`crates/crpg-net/src/protocol.rs:64`): 65536.
- `MAX_DELTA_OPS` (`crates/crpg-net/src/protocol.rs` search): 256 (spec line
  814).
- `MAX_WIRE_STRING_BYTES` (`crates/crpg-net/src/protocol.rs:80`): 256.
- `POLICY_INTENT_FRAMES_PER_SEC` (`crates/crpg-net/src/protocol.rs:108`): 40.
- `POLICY_INTENT_FRAME_BURST` (`crates/crpg-net/src/protocol.rs:110`): 80.
- `POLICY_INTENT_BYTES_PER_SEC` (`crates/crpg-net/src/protocol.rs:112`):
  64 * 1024.
- `POLICY_INTENT_BYTE_BURST` (`crates/crpg-net/src/protocol.rs:114`):
  128 * 1024.
- `POLICY_FAIL_FRAMES_PER_SEC` (`crates/crpg-net/src/protocol.rs:121`): 10.
- `POLICY_FAIL_FRAME_BURST` (`crates/crpg-net/src/protocol.rs:123`): 10.
- `POLICY_FAIL_BYTES_PER_SEC` (`crates/crpg-net/src/protocol.rs:125`): 4 * 1024.
- `POLICY_FAIL_BYTE_BURST` (`crates/crpg-net/src/protocol.rs:127`): 4 * 1024.
- `POLICY_INGRESS_FRAMES_PER_PEER` (`crates/crpg-net/src/protocol.rs:130`): 128.
- `POLICY_INGRESS_BYTES_PER_PEER` (`crates/crpg-net/src/protocol.rs:132`):
  256 * 1024.
- `POLICY_INGRESS_FRAMES_HOST` (`crates/crpg-net/src/protocol.rs:134`): 1024.
- `POLICY_INGRESS_BYTES_HOST` (`crates/crpg-net/src/protocol.rs:136`):
  2 * 1024 * 1024.
- `POLICY_EGRESS_FRAMES_PER_PEER` (`crates/crpg-net/src/protocol.rs:139`): 128.
- `POLICY_EGRESS_BYTES_PER_PEER` (`crates/crpg-net/src/protocol.rs:141`):
  2 * 1024 * 1024.
- `POLICY_EGRESS_BYTES_HOST` (`crates/crpg-net/src/protocol.rs:143`):
  16 * 1024 * 1024.
- `POLICY_RETRY_CACHE_PER_PEER_LANE` (`crates/crpg-net/src/protocol.rs:147`): 256.
- `POLICY_RETRY_CACHE_BYTES_PER_PEER_LANE`
  (`crates/crpg-net/src/protocol.rs:149`): 2 * 1024 * 1024.
- `POLICY_PROOF_PEERS` (`crates/crpg-net/src/protocol.rs:152`): 8.
- `POLICY_OBSERVED_TICK_WINDOW` (`crates/crpg-net/src/protocol.rs:165`): 200.
- `POLICY_SNAPSHOT_IN_FLIGHT_PER_PEER` (`crates/crpg-net/src/protocol.rs:155`): 1.
- `RejectionCode` (`crates/crpg-net/src/protocol.rs:391`): frozen v1 codes 1..=20
  (`FrameTooLarge`=1 .. `SnapshotExpired`=20).
- `RejectionCode::as_u8` (`crates/crpg-net/src/protocol.rs:437`): returns the
  frozen wire value.
- `RejectionCode::from_u8` (`crates/crpg-net/src/protocol.rs:443`): returns
  `None` for unassigned values (including 0).
- `ReceiptStatus` (`crates/crpg-net/src/protocol.rs:378`): `Applied` or
  `Rejected(RejectionCode)`.
- `DeltaOp::Receipt` (`crates/crpg-net/src/protocol.rs:354`): `epoch: [u8;16]`,
  `lane: u8`, `seq: u64`, `processed_tick: u64`, `status: ReceiptStatus`.
- `DeltaOp::Health` (`crates/crpg-net/src/protocol.rs:335`): `entity: NetId`,
  `health: u32`, `max_health: u32`, `dead: bool`.
- `crpg-net-quic CloseCode` (`crates/crpg-net-quic/src/close.rs:10`):
  `Normal` 0, `Shutdown` 1, `ProtocolViolation` 2, `FrameTooLarge` 3,
  `HelloTimeout` 4, `AuthRefused` 5, `VersionRefused` 6, `ServerBusy` 7,
  `AuthTimeout` 8, `SessionFenced` 9; `from_u64` returns `None` outside 0..=9.
- `frame_error_code` (`crates/crpg-net-quic/src/queue.rs:946`): zero length or
  unknown channel → `ProtocolViolation`; over-cap length → `FrameTooLarge` with
  no body read.
- `datagram_reader` (`crates/crpg-net-quic/src/queue.rs:1151`): empty datagram
  → `ProtocolViolation`; above `MAX_DATAGRAM_BYTES` → `FrameTooLarge`.
- `crpg-net-quic` rate/token buckets live in `crates/crpg-net/src/sim.rs`
  (`QueueCaps` 72, `RateCaps` 113, `TokenBucket` 157).

## 4. Malicious-client suites

`crates/crpg-net/tests/malicious_client.rs` (T042) test names:
- `fixtures_are_pinned` (651)
- `short_inputs_are_refused_exactly` (706)
- `oversize_is_refused_first` (764)
- `every_truncation_is_malformed` (814)
- `trailing_bytes_are_malformed` (841)
- `foreign_first_bytes_are_unsupported` (871)
- `foreign_lanes_are_wrong_direction` (915)
- `tag_matrix` (985)
- `zero_ids_and_field_order` (1014)
- `hostile_lengths_are_bounded` (1126)
- `downstream_frames_sent_up_are_refused` (1207)
- `single_byte_corruption_is_refused_or_exact` (1360)
- `seeded_noise_is_stable` (1459)
- `refusal_texts_are_fixed` (1578)

`crates/crpg-testkit/tests/host_malicious.rs` (T041c) test names:
- `m1_unowned_actor_is_not_authorized` (334)
- `m2_illegal_times_are_refused` (382)
- `m3_out_of_turn_is_illegal` (427)
- `m4_out_of_interest_targets_are_not_authorized` (490)
- `m5_flood_is_rate_limited_then_recovers` (561): sends 100 frames of `[0xFF]`
  in a loop; first 80 staged, next 20 `RateLimited`; pump yields 80
  `UnsupportedVersion`; recovers at 12 s.
- `m6_oversize_and_malformed_are_clean` (606)
- `m7_identical_replay_is_cached` (655)
- `m8_gaps_and_stale_seqs_are_refused` (689)
- `m9_conflicting_replay_fences` (792)
- `m10_non_canonical_retry_is_a_cache_hit` (840)

None of the malicious_client.rs cases send many intents quickly (decoder-only
byte tests). Only `m5_flood_is_rate_limited_then_recovers` sends many intents
quickly (100 in a loop at the host).

## 5. Tick and time facts

- `tick rate` (`docs/CRPG_ENGINE_SPEC.md:318`): 20 Hz fixed (50 ms).
- `RT_CLOCK_MAX` (`crates/crpg-sim/src/combat.rs:86`): `2_147_483_647`
  (`i32::MAX`).
- `POLICY_OBSERVED_TICK_WINDOW` (`crates/crpg-net/src/protocol.rs:165`): 200
  ticks (freshness window for `StaleTick`).
- `POLICY_SAMPLE_REFRESH_TICKS` (`crates/crpg-server/src/host.rs:131`): 20 (one
  second at 20 Hz).
- `POLICY_RECONNECT_GRACE_MS` (`crates/crpg-server/src/host.rs:135`): 30,000.
- `POLICY_V3_THROTTLE_TICKS` (`crates/crpg-server/src/host.rs:259`): 10.
- `Host::server_tick` (`crates/crpg-server/src/host.rs:1112`): returns
  `history.world().tick().get()`.
- `Host::check_time` (called in `ingest` at
  `crates/crpg-server/src/host.rs:2006`): `now_ms` must not regress; else
  `HostError::TimeRegression`.
- `last_now_ms` (`crates/crpg-server/src/host.rs:976`): last accepted `now_ms`.
- `admission order` (`crates/crpg-server/src/host.rs:2201`): `admit` runs decode
  → epoch → seq/cache → freshness → mapping/ownership/disclosure → reservation
  → execution.
- `advance` / `approach_step` (`crates/crpg-server/src/host.rs:5490`):
  real-time approach step runs after `decide_move_window` in `advance`.
- `lane-1 admission order` (`crates/crpg-server/src/host.rs:1011`):
  `next_move_order` never repeats.
- `POLICY_SAMPLE_REFRESH_TICKS` comment (`crates/crpg-server/src/host.rs:129`):
  "Ticks between full position refreshes in samples (ADR-0036 H4, Reading 20).
  One second at 20 Hz (spec §2.5)."

## 6. Health/Receipt/refusal messages and Godot client

- `DeltaOp::Health` (`crates/crpg-net/src/protocol.rs:335`): `entity: NetId`,
  `health: u32`, `max_health: u32`, `dead: bool`.
- `DeltaOp::Receipt` (`crates/crpg-net/src/protocol.rs:354`): `epoch`,
  `lane`, `seq`, `processed_tick`, `status: ReceiptStatus`.
- `ReceiptStatus` (`crates/crpg-net/src/protocol.rs:378`): `Applied` or
  `Rejected(RejectionCode)`.
- `BridgeCode` (`crates/crpg-godot/src/core/errors.rs:12`): closed ADR-0033 §11
  table; `is_fatal` is exactly 50..=55.
- `BridgeCode::IntentRefused` (`crates/crpg-godot/src/core/errors.rs:40`): 30,
  `INTENT_REFUSED`, non-fatal.
- `BridgeCode::FrameUndecodable` (`crates/crpg-godot/src/core/errors.rs:46`): 52.
- `client submit link full` (`crates/crpg-godot/src/core/client.rs:686`): a full
  link → `IntentRefused`, not fatal.
- `v4 outbox refusal` (`crates/crpg-godot/src/core/client_v4.rs:329`): code
  `BridgeCode::IntentRefused`.
- `authority v4 ingest refusal` (`crates/crpg-godot/src/core/authority/v4.rs:104`):
  `Ok(IngestDisposition::Refused { .. }) => {}`.
- `authority ingest refusal` (`crates/crpg-godot/src/core/authority.rs:515`):
  `Ok(IngestDisposition::Refused { status }) => { ... }`.
- `mod.rs refusal` (`crates/crpg-godot/src/core/mod.rs:1099`): `Some(detail) =>
  self.fail(BridgeCode::IntentRefused, Some(&detail))`.
- `mod.rs refusal 2` (`crates/crpg-godot/src/core/mod.rs:1188`):
  `self.fail(BridgeCode::IntentRefused, Some("player intent refused"))`.
- `apps/client`: not present in this repo (Godot project not in tree); only
  `crates/crpg-godot` bridge code is present.

## 7. S-set entries (IMPLEMENTATION_PLAN §1.4)

- `§1.4 serialized set` (`docs/IMPLEMENTATION_PLAN.md:86`): serialize anything
  touching `crpg-contracts`, the `World`/tick order, schema versions,
  the GDExtension boundary in `crpg-godot`, or the workspace manifest/
  `deny.toml`/workflows; packages marked **S** in §3 join it.
- `§1.4 superseded` (`docs/IMPLEMENTATION_PLAN.md:84`): §1.3–§1.4 are replaced
  by `docs/AGENT_TEAM_PLAN.md` §§4–6.
- `crpg-contracts` (`crates/crpg-contracts/src/lib.rs:1`): shared trait
  contracts only; human-owned, rarely changed.
- `crpg-contracts Cargo` (`crates/crpg-contracts/Cargo.toml`): (file exists;
  no dependencies listed beyond workspace).
- `wire version` (`crates/crpg-net/src/protocol.rs:25`): `PROTOCOL_VERSION = 1`.
- `tick order` (`docs/CRPG_ENGINE_SPEC.md:318`): server tick 20 Hz fixed.
- `schema versions` (`docs/IMPLEMENTATION_PLAN.md:94`): schema versions and
  migrations in `crpg-data` are in the serialized set.
- `GDExtension boundary` (`crates/crpg-godot/AGENTS.md:56`): one hand-written
  `unsafe` is `unsafe impl ExtensionLibrary for CrpgExtension` in `shell.rs`.
- `T043 row` (`docs/IMPLEMENTATION_PLAN.md:194`): T043 is NOT marked S; only
  prerequisite T022.

## Agent log

- 2026-11-30 (UTC) · opencode-go/beam-free + T043 facts · Gathering the requirements, existing admission and bounds, refusal paths, tick/time facts, wire shapes and S-set entries the T043 contract will be written from.
