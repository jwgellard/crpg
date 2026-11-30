# T043-draft-b — intent rate/queue policy and rejection codes (`crpg-server`): blind contract draft

**Status: blind draft for the architect (not evidence, not the final contract).**
Route: implement (doc-only design draft) · Slot 3 · Branch `task/T043-draft-b`.
This is one of two independent drafts; the architect compares them and writes
the final contract. No `cargo` was run (doc slot). Every `path:line` below was
re-checked against this branch; the fact sheet `tasks/T043-facts.md` was used
only as a reading list. Paths are under `crates/` unless they start `docs/`,
`tasks/` or `crates/`.

## 0. What is already true (read this first)

T043 is the E022-ledger close-out for "handshake/auth/session/rate-limit
policy" (`tasks/E022-server-editor-api-shapes.md:17`). The rate/queue policy
and its rejection codes were **already built** — lane 0 in T022's host slice,
lane 1 in T037d — and the codes are frozen v1. This draft's honest finding is
that T043 is a **ratification task**: the exact contract below pins the numbers,
time base, overflow and determinism that already exist, adds the few tests that
are missing, and changes **no production code** unless the user answers
Question 1 or 2 with "change it". The one-line goal in the brief ("today a
client can send as fast as the transport carries them") is not the current
state: the bounds below are live and enforced today.

| What exists | Where (enforced) | Value |
|---|---|---|
| Lane-0 intent rate (frames) | `ingest` → `session.intent_frames.consume` (`host.rs:2018`) | 40/s, burst 80 |
| Lane-0 intent rate (bytes) | `ingest` → `session.intent_bytes.consume` (`host.rs:2019`) | 64 KiB/s, burst 128 KiB |
| Lane-0 frame cap | `ingest` (`host.rs:2023`) | 4 096 B (`MAX_INTENT_FRAME_BYTES`) |
| Lane-0 queue (per peer) | `ingest` (`host.rs:2027–2028`) | 128 frames / 256 KiB |
| Lane-0 queue (host) | `ingest` (`host.rs:2029–2030`) | 1 024 frames / 2 MiB |
| Lane-1 move rate | `ingest_move` → `lane.bucket.consume` (`host.rs:4240`) | 20/s, burst 40 |
| Lane-1 in-flight window | `ingest_move` (`host.rs:4251`) | 8 (`POLICY_MOVE_IN_FLIGHT`) |
| Rejection codes | `RejectionCode` (`crpg-net/src/protocol.rs:393–435`) | frozen `1..=20`; `RateLimited`=8, `QueueFull`=2, `FrameTooLarge`=1 |

The values come from `POLICY_*` constants in `crpg-net/src/protocol.rs:107–143`
(lane 0) and `crpg-net/src/movement_v4.rs:67–71` (lane 1: `POLICY_MOVE_INTENTS_PER_SEC`
= 20, `POLICY_MOVE_INTENT_BURST` = 40, `POLICY_MOVE_IN_FLIGHT` = 8), baked into the
host as `QueueCaps::v1()`, `QueueCaps::v1_egress()`, `RateCaps::v1()`
(`host.rs:1056–1058`) and `TokenBucket::new(POLICY_MOVE_INTENT_BURST,
POLICY_MOVE_INTENTS_PER_SEC)` (`host_v4.rs:124–127`). `HostConfig`
(`host.rs:175–181`) has **no** rate/queue field: the caps are compile-time
constants, not per-host configuration.

## 1. Decision

### D1. What is limited, and on which time base

**Decided shape (recommendation — keep as built).** The limit is **per peer**
(= per session: one `PeerHandle` is one `Session`, `host.rs:185`, `host.rs:752`),
never per actor. A client that controls several actors is one peer; the abuse
is per connection, so a per-actor limit would both miss the connection flood
and penalize a legitimate multi-actor controller. The two lanes are limited
separately, as today:

- **Lane 0 (combat).** Stop-and-wait already caps in-flight at 1
  (`next_new_seq` advances only on a terminal receipt; `SEQ_FIRST`..`SEQ_LAST`,
  `protocol.rs:41–48`). On top of that: a `now_ms` token bucket (40 frames/s,
  burst 80, plus a bytes bucket 64 KiB/s, burst 128 KiB) and the staged queue
  depth (128 frames / 256 KiB per peer, 1 024 / 2 MiB host).
- **Lane 1 (movement).** In-flight window 8 unreceipted intents, a separate
  `now_ms` move bucket (20/s, burst 40), the shared lane-0 intent buckets
  (`host.rs:4153–4154`), and the per-`advance` decision window (ADR-0036 H2: at
  most one nav query per actor per window; earlier intents for that actor are
  `Superseded`).

**Time base — three options.**

- **A. `now_ms` (injected wall time) — what is built; recommended.** The host
  never reads a clock (invariant 7; `host.rs:976` `last_now_ms` is the only
  time state, and `check_time` only enforces monotonicity). `now_ms` is injected
  by the adapter (QUIC pump time, or the in-memory caller). Consequences: it is
  the **only** monotonic time that spans all modes (pause, turn-based,
  real-time, out of combat), so a rate limit that ages during pause and in both
  modes needs it. It is "suspect for determinism" only in the narrow sense that
  *which frames get refused* depends on the injection schedule — but that is
  admission-edge-only and never recorded (D4). Rejected.
  - **B. Server tick (`server_tick`).** More replay-pure, but wrong here: the
    tick is 20 Hz and only advances on `tick()`/`advance()`; it does not age
    while paused, so a paused host would offer an unlimited burst, and an honest
    lane-0 client already sends ≤ 1 intent/tick (stop-and-wait), so a per-tick
    bucket would offer no burst headroom for the honest walk-up re-click (T166)
    that needs a burst of a few clicks in one tick. Rejected.
  - **C. `RT_CLOCK` (`crpg-sim`, `i32::MAX`).** Exists only inside a live
    real-time encounter (`combat.rs:86`); absent in turn-based combat and out of
    combat, so it cannot be the general time base. Rejected.

### D2. Overflow behaviour and rejection codes

**Recommendation — keep the built "refuse, never stage, never drop-older".**
On overflow the frame is refused before it is staged; nothing is staged, no
sequence is consumed, and the reply is empty (no `Receipt` is minted at the
`ingest`/`ingest_move` level — a receipt would itself be a DoS vector and would
spend the failure budget). The disposition is `IngestDisposition::Refused {
status }` (`host.rs:427–436`) for lane 0 and `MoveAdmission::Refused { seq:
None, code }` (`host.rs:4146–4149`) for lane 1. The QUIC adapter then:

- drops `RateLimited`, `FrameTooLarge`, `Unauthenticated` frames (`ADR-0026`
  item 6, `docs/adr/0026-quic-host-adapter.md:61`), and
- holds one `QueueFull` frame and reads nothing further from that connection
  until it stages (head-of-line backpressure, `docs/adr/0026-quic-host-adapter.md:57–58`);
  a held frame's retries still spend rate tokens (`:62`).

So **what the client receives**: a rate-limited frame gets **nothing** (silent
drop; the seq is not consumed, so the client retries the same seq after the
injected clock advances, `ADR-0026` item 5 at `:52–56`); a queue-full frame is
held and later processed (QUIC) or refused-and-retried (in-memory `LocalClient`).
Recovery is always the ordinary retry-by-seq path.

- **Codes.** No new wire code. `RateLimited`=8 and `QueueFull`=2 already exist
  and are frozen (`protocol.rs:397`, `:409`). No S-set entry is touched: T043 is
  not marked S (`docs/IMPLEMENTATION_PLAN.md:194`), and the `POLICY_*` values
  are "tightening-only, never wire" (`protocol.rs:98–105`).
- **Connection close / escalation.** Three options.
  - **A (recommended).** No rate-abuse close in v1. Keep the only existing
    close-for-abuse path: the slow-consumer fence (`STALL_TIMEOUT_MS` = 10 000 ms
    injected → `SessionFenced`=9, `ADR-0026` item 8 at `:68–69`). A rate
    overrun self-heals by silent drop; fencing it would add new per-peer state
    (a strike counter) with a cap and a retirement path (invariant 6) for a
    problem the silent drop already contains.
  - **B.** Add a repeat-offender fence: after `N` consecutive `RateLimited`
    drops in one injected window, close with `SessionFenced` (9). Consequences:
    new bounded host state, a new test surface, and a change to what a
    persistently misbehaving peer sees; deterministic but not needed for
    correctness. Only if the user wants a hard cutoff.
  - **C.** Drop-oldest (evict a staged frame to admit the new one). Rejected:
    it breaks the FIFO/seq gapless guarantee (`pump` stops at a blocked head,
    `host.rs:2069–2083`) and would let a flood evict an honest peer's staged
    work.

### D3. The numbers and where they live

Keep every current value. Reasoning from the tick rate and the fastest honest
play:

- **Lane 0.** 20 Hz tick = 50 ms; stop-and-wait means ≤ 1 intent/tick, i.e. at
  most 20 intents/s. `40 frames/s` is 2× headroom; burst `80` ≈ 4 s of honest
  play. Bytes: `MAX_INTENT_FRAME_BYTES` = 4 096, so 64 KiB/s ≈ 16 max-size
  frames/s, consistent with the frame rate. Queue `128`/`256 KiB` per peer and
  `1 024`/`2 MiB` host = 8 × the per-peer cap at the 8-peer proof population
  (`POLICY_PROOF_PEERS` = 8, `protocol.rs:152`), so the per-peer cap always
  refuses first (`docs/architecture/crpg-server.md:143–150`).
- **Lane 1.** `20/s`, burst `40` is ADR-0036 U7's reviewed value
  (`docs/adr/0036-movement-and-navigation.md:128–129`); the fastest honest play
  is click-spam in `AdventureRt.tscn` and the T166 walk-up re-click, which is a
  handful of clicks a second, not tens. Window `8` is the same ADR's
  `POLICY_MOVE_IN_FLIGHT`.

Where they live: as `POLICY_*` `pub const`s in `crpg-net`
(`protocol.rs:107–165`, `movement_v4.rs:67–71`), consumed by the host through
`RateCaps::v1()`/`QueueCaps::v1()` (`sim.rs:86–146`) and the named lane-1
constants (`host_v4.rs:124–127`). **Not** host config (T040b's JSON has no rate
keys, and adding them is an operator-facing decision out of scope), **not**
campaign data (the host has no `crpg-data` edge, `crpg-server/AGENTS.md`
"Allowed dependencies").

### D4. Determinism and replay

The limit must not make recorded history depend on transport timing beyond what
admission order already does. It does not:

- The policy gates **admission** (which frames become commands and their FIFO
  order). Admission order is already transport-dependent by design — the host
  records admitted commands in arrival order (`ingest` stages FIFO,
  `host.rs:2037`; `pump` pops FIFO, `host.rs:2055`). A replay of an admitted
  history replays the admitted set and the host operations, never the transport.
- Once a command is staged and admitted, its outcome is a pure function of
  (canonical bytes, sim state, host state) — `admit` (`host.rs:2201`) reads no
  clock; the only time in the pipeline is the deterministic `server_tick`.
- `authority_hash` is `history_hash` (`crpg-server/AGENTS.md` "No replay-format…
  change"); refusals, rate-token spends and queue-full drops never enter the
  journal, a capture, the checkpoint or a golden.

Why `now_ms` is "suspect" and why it is still safe: a `now_ms` bucket decides
*refusal vs. staging* from the injected schedule, so two different injection
schedules can refuse different frames. That is exactly as far as admission
order already varies, and it is invisible to a replay of the admitted history.
A tick-based bucket would be purer but is wrong for the pause/burst reasons in
D1-B. **Tests pin this** by driving a fixed injected `now_ms` schedule and
asserting the admitted outcome (not the refusal edge) equals an independently
built oracle (T1.4 below).

### D5. Split

One crate (`crpg-server`), one session, one landing. Nothing touches
`crpg-net`'s `src/` (its constants already exist), so there is no second crate
and no landing order to state. If the user later answers Q1 or Q2 with a change,
each is still a `crpg-server`-only change.

## 2. Interface

**Production code: none.** No new or changed `pub` item in `crpg-server`. The
policy is enforced inside the existing `Host::ingest`
(`pub fn ingest(&mut self, peer: PeerHandle, bytes: &[u8], now_ms: u64) ->
Result<IngestDisposition, HostError>`, `host.rs:1997`) and `Host::ingest_move`
(`host.rs:4134`) using the existing `IngestDisposition`/`MoveAdmission` and the
frozen `RejectionCode` values `1..=20`. The lane-1 `POLICY_MOVE_*` constants
already exist and are already `pub` in `crpg-net::movement_v4` (`movement_v4.rs:67–71`).
No error variant, numeric code, signature or `Display` text changes. If Q1 is
answered "add an escalation", that is the one additive item, specified then.

## 3. Behaviour

| Overflow | Lane 0 | Lane 1 | Client receives |
|---|---|---|---|
| Rate bucket spent | `Refused { Rejected(RateLimited=8) }`, nothing staged, no seq (`host.rs:2018–2022`) | `Refused { seq: None, RateLimited }` (`host.rs:4240–4244`) | nothing; retry by seq later |
| Frame too large | `Refused { Rejected(FrameTooLarge=1) }` (`host.rs:2023–2025`) | `Refused { FrameTooLarge }` (`host.rs:4161–4165`) | nothing (QUIC drops it) |
| Queue full | `Refused { Rejected(QueueFull=2) }` (`host.rs:2026–2033`) | `Refused { QueueFull }` (`host.rs:4167–4176`) | held + retried (QUIC); retried (in-memory) |
| Lane-1 window 8 exceeded | — | `Refused { RateLimited }` via `POLICY_MOVE_IN_FLIGHT` (`host.rs:4251`) | nothing; retry |

Order of checks (already pinned, keep exactly): closed → time → bound peer →
rate buckets → frame cap → queue room → (lane 1: v4? decode, move bucket,
in-flight window). Both rate buckets deduct **per attempt, retries included**
(`host.rs:2016–2019` comment; `ADR-0026` `:62`), so a held frame's retry spends
a token on every pump.

## 4. Tests

Where they live: `crates/crpg-server/tests/` (integration) plus the existing
`host.rs` unit tests and the existing `crpg-testkit/tests/host_malicious.rs`
`m5_flood_is_rate_limited_then_recovers` (which already sends 100 `[0xFF]`
frames, stages 80, rate-limits 20, and recovers at 12 s). The host has no
`crpg-data`/`testkit` dev-dependency, so integration tests build authorities
from the checked-in `HistoryWorld` fixture and assert against the host's own
returned dispositions — no part needs `crpg-testkit` (it is a different crate
and is not a dependency of `crpg-server`; keep it that way).

Each case has a control (an honest-rate run that passes) beside the flood.

- **T1.1** Lane-0 rate flood, in-memory. Send `80` distinct-`seq` valid intents
  at one injected instant → first `80` `Staged` (burst), the `81`st `Refused {
  RateLimited }`, nothing staged past 80; pump yields the admitted set; advance
  `now_ms` by 1 s → the bucket refills and the next intent stages. *Control:*
  one intent per 50 ms tick for 4 s (80 intents) never refuses. *Existing pin:*
  `m5` (`host_malicious.rs:561`).
- **T1.2** Lane-0 queue flood, in-memory. Fill per-peer ingress to 128 → the
  129th is `Refused { QueueFull }`; assert the 128 staged frames survive
  unchanged and the head-of-line stop leaves the blocked head staged
  (`pump` `backpressured: 1`). *Control:* 127 frames all stage.
- **T1.3** Lane-1 flood, in-memory. `8` distinct-`seq` `MoveTo` intents admit
  (`Admitted`/`Rejected`), the `9`th is `Refused { RateLimited }` (window 8);
  the move bucket refuses a `20`/s overrun; `advance` decides only the last slot
  per actor (`Superseded`). *Control:* a steady 1-click-per-tick walk admits
  without a refusal.
- **T1.4** Determinism / replay (the item-4 pin). Drive one fixed injected
  `now_ms` schedule with an interleaved honest + flood peer; record the admitted
  history; replay it against a fresh host by re-`ingest`/`pump` of the admitted
  bytes only (no refusals) and assert `authority_hash` equals the original.
  *Control:* the same admitted bytes replayed twice give the same hash.
- **T1.5** QUIC-host flood (in `host_quic`/`host_quic_move`). A movement
  connection that rate-overruns is dropped (`lane1_refused`/`Rejection::Move`
  counts) and does not fence; a queue-full lane-0 frame is held and the reader
  stops (no further frame is taken). *Control:* the honest cadence reaches
  `applied` with no `Rejection::Move`.
- **T1.6** Turn-based vs real-time. A turn-based host and a real-time host both
  enforce the same lane-0 bucket (rate limits are mode-independent); a paused
  host still refuses a flood (rate limits age on `now_ms`, not ticks). *Control:*
  an honest TB player's one action per turn never refuses.

**Mutant table** (a surviving mutant = a missing case; each row names the test
that kills it):

| Mutant | Killed by |
|---|---|
| MA: lane-0 bucket refill dropped or `consume` no longer per-attempt | T1.1, T1.5 |
| MB: queue cap raised to 129+ or host cap checked before per-peer cap | T1.2 |
| MC: lane-1 window 8 loosened, or move bucket `(40,20)` → `(20,40)` | T1.3, T1.5 |
| MD: `RateLimited`/`QueueFull` numeric values remapped, or a new code added | T1.1–T1.3 (codes are frozen `protocol.rs:393`) |
| ME: a rate refusal mints a `Receipt` or consumes a sequence | T1.1–T1.3 (disposition shape `host.rs:427`) |
| MF: a refusal is recorded in the journal/capture/checkpoint | T1.4 (hash unchanged) |
| MG: a tick-based bucket replaces `now_ms` (paused host stops aging) | T1.6 |

## 5. Definition of done

- This contract is compared with the sibling draft and the architect writes the
  final T043 contract; the implementer then runs (no code here unless Q1/Q2):
  `cargo fmt --all`, `cargo clippy -p crpg-server --all-targets -- -D warnings`,
  `cargo test -p crpg-server --locked`, the `host_quic`/`host_quic_move` gates,
  `python tools/lint/deps.py`, `python tools/lint/determinism.py`,
  `python -m unittest discover -s tools/lint -p "test_*.py"`.
- Every numbered T1.x has a passing control; the mutant table's kills hold.

## 6. Out of scope

Operator configuration of the caps (a future `HostConfig`/JSON key); account
auth policy (E022 defers it); per-actor limits; a rate-abuse connection close
(unless Q1); any `crpg-net` `src/` change (none needed).

## 7. What must not change

No wire byte, no `RejectionCode` value, no golden, no `World`/tick order, no
schema version, no checkpoint shape, no `crpg-contracts`, no new dependency, no
new `crpg-server` `pub` item. The `POLICY_*` values may only be tightened.

## 8. Routing and size budget

Single crate, single file set: the contract doc plus, at implementation time,
`crates/crpg-server/tests/host_rate_policy.rs` (~350 lines incl. controls).
No S-set, no `crpg-testkit` dependency.

## Open questions for the user

1. **Escalation for repeat rate offenders.** Today a peer that keeps flooding
   is silently dropped (each frame refused, never staged) and self-heals the
   moment it slows down; the only close-for-abuse is the existing slow-consumer
   fence (`SessionFenced`, 9). **Recommendation (plain words): keep it this
   way.** A flood already can't do anything but waste the offender's own
   bandwidth; adding a "kick after N floods" needs new per-player bookkeeping
   (and a decision on what N is and when it resets) for no correctness gain.
2. **Time base.** The limits use the host's injected clock (`now_ms`), which is
   the only clock that ticks during pause and in both turn-based and real-time
   play. This means "which messages get refused" can differ between two runs of
   the same fight, but "what the accepted messages do" is always identical —
   and that second part is all a replay or save ever records. **Recommendation:
   keep `now_ms`.** A tick-based limit would be "more replay-pure" but would
   freeze during pause and leave no burst room for the honest click-spam the
   limits are sized to permit.

## Agent log

- 2026-11-30 (UTC) · opencode-go/deepseek-v4-pro + T043 draft · Drafted the blind contract for the intent rate/queue policy: the bounds already exist (T022 lane 0, T037d lane 1) with frozen codes, so the draft pins the per-peer/lane split, the `now_ms` time base with the determinism argument, the refuse-never-stage overflow with no new code or escalation, and the missing flood/replay tests.
