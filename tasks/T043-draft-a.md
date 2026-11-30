# T043 — intent rate/queue policy and rejection codes (`crpg-server`): blind contract draft (a)

**Status: draft for comparison, not approval.** Written from `tasks/T043-facts.md`
re-checked against code; every current-code claim cites `path:line`.
No `cargo` was run (doc slot). Another lab drafts independently; a Claude
architect writes the final contract. Do not look for the other draft.

Citation convention: a bare `:N` is a line of the file cited earlier in the
same item. All paths are repo-relative. Checked on `task/T043-draft-a`
(slot 5 working tree, November 2026).

## Decision

Pin today's as-built admission policy as the contract, with no wire, golden,
sim or core change and no new close code. T043 is a policy-pinning and
test-adding task: the limits already exist in `crpg-net` policy constants and
the host already enforces them. What T043 adds is the normative statement
(which limiter fires first, what the client sees, what never closes a
connection), the honest-play reasoning for the numbers, and the flood/control
suite. Open tunables stay tightening-only operator construction, not a new
config schema (open question Q2).

## Interface

**Production code: none.** No new or changed `pub` item, signature, variant,
constant or `Display` text in `crpg-server` or `crpg-net`. The contract pins
the existing items below; the implementer changes no `src/` file. Test files
only.

| Item | Shape (pinned, unchanged) |
|---|---|
| `Host::ingest` | `crates/crpg-server/src/host.rs:1997` — `(&mut self, peer: PeerHandle, bytes: &[u8], now_ms: u64) -> Result<IngestDisposition, HostError>`; byte-level only, never decodes, never consumes lane sequence |
| `IngestDisposition` | `crates/crpg-server/src/host.rs:425` — `Staged` or `Refused { status: ReceiptStatus }` |
| `Host::pump` | `crates/crpg-server/src/host.rs:2047` — drains staged FIFO, head-of-line blocking; returns `PumpSummary` (`crates/crpg-server/src/host.rs:453`) |
| `Host::ingest_move` | `crates/crpg-server/src/host.rs:4134` — lane-1 admission entry point; returns `MoveAdmission` (`crates/crpg-server/src/host.rs:550`): `Admitted { seq }`, `Rejected { seq, code }`, `Duplicate { seq, resent }`, `Refused { seq, code }` |
| `RejectionCode::RateLimited` | numeric code **8** (`crates/crpg-net/src/protocol.rs:408`, `:449` maps `8 => RateLimited`) |
| `RejectionCode::QueueFull` | numeric code **2** (`crates/crpg-net/src/protocol.rs:396`, `:450` maps `2 => QueueFull`) |
| `CloseCode::SessionFenced` | numeric code **9** (`crates/crpg-net-quic/src/close.rs:30`, `:44` maps `9 => SessionFenced`) |
| `DeltaOp::Receipt` | `crates/crpg-net/src/protocol.rs:354` — `epoch: [u8;16], lane: u8, seq: u64, processed_tick: u64, status: ReceiptStatus` |
| `ReceiptStatus` | `crates/crpg-net/src/protocol.rs:378` — `Applied` or `Rejected(RejectionCode)` |
| `QueueCaps::v1`, `RateCaps::v1` | `crates/crpg-net/src/sim.rs:86`, `:135` — host-installed at `crates/crpg-server/src/host.rs:1056–1058` as `ingress_caps`, `egress_caps: QueueCaps::v1_egress()`, `rates` |

Pinned policy values (all `crates/crpg-net/src/protocol.rs` except lane 1):

| Constant | Value | Line |
|---|---|---|
| `POLICY_INTENT_FRAMES_PER_SEC` / `POLICY_INTENT_FRAME_BURST` | 40 / 80 | `:108`, `:110` |
| `POLICY_INTENT_BYTES_PER_SEC` / `POLICY_INTENT_BYTE_BURST` | 65,536 / 131,072 | `:112`, `:114` |
| `POLICY_INGRESS_FRAMES_PER_PEER` / `POLICY_INGRESS_BYTES_PER_PEER` | 128 / 262,144 | `:130`, `:132` |
| `POLICY_INGRESS_FRAMES_HOST` / `POLICY_INGRESS_BYTES_HOST` | 1,024 / 2,097,152 | `:134`, `:136` |
| `POLICY_MOVE_INTENTS_PER_SEC` / `POLICY_MOVE_INTENT_BURST` | 20 / 40 | `crates/crpg-net/src/movement_v4.rs:67`, `:69` |
| `POLICY_MOVE_IN_FLIGHT` | 8 | `crates/crpg-net/src/movement_v4.rs:71` |
| `POLICY_FAIL_FRAMES_PER_SEC` / burst | 10 / 10 | `crates/crpg-net/src/protocol.rs:121`, `:123` |
| `POLICY_OBSERVED_TICK_WINDOW` | 200 | `crates/crpg-net/src/protocol.rs:165` |

## Behaviour

Normative. Each item names its tests (see "Tests"). Item numbers are this
contract's 1–7, matching the brief's seven questions.

**B1. What is limited (per peer, per lane, per scope; time base).**
Lane 0, per peer, byte-level, before decode: (a) two token buckets from
`self.rates` — `intent_frames.consume(now_ms, 1)` and
`intent_bytes.consume(now_ms, len)` — both deduct per attempt including
retries and invalid attempts, and either failure refuses `RateLimited`
(`crates/crpg-server/src/host.rs:2016–2022`); (b) then the 4,096-byte frame
cap refuses `FrameTooLarge` (`crates/crpg-server/src/host.rs:2023`,
`crates/crpg-net/src/protocol.rs:58`); (c) then per-peer and host ingress
room refuses `QueueFull` (`crates/crpg-server/src/host.rs:2026–2033`). Lane-1
`ingest_move` repeats D-1 identically — shared intent buckets, the same
4,096 cap, the same ingress room — then adds its own move bucket
(`TokenBucket::new(POLICY_MOVE_INTENT_BURST=40, POLICY_MOVE_INTENTS_PER_SEC=20)`,
`crates/crpg-server/src/host_v4.rs:124–127`, consumed at
`crates/crpg-server/src/host.rs:4240`) and the in-flight window
`unreceipted + 1 > POLICY_MOVE_IN_FLIGHT (8)` plus one
`MAX_MOVE_RECEIPT_BYTES` egress reservation, both refusing `QueueFull`
(`crates/crpg-server/src/host.rs:4247–4259`). Scope is **per peer**
(session buckets at `crates/crpg-server/src/host.rs:770–737`…`770: intent_frames,
intent_bytes, fail_frames, fail_bytes, ingress_frames, ingress_bytes`) plus a
host-wide ceiling (8 peers × per-peer caps; the per-peer check always fires
first — defence in depth, `docs/architecture/crpg-server.md:143–150`).
Alternatives: per-actor limits (rejected — the host has no per-actor ledger
and T022 §2 requires a cap with an accounting unit and retirement path, so a
per-actor ledger would be new state); per-session tightening (already
possible by constructing `QueueCaps`/`RateCaps` field by field, `crates/crpg-net/src/sim.rs:83–147`).
Time base: the injected `now_ms` only — `check_time` refuses regression
(`crates/crpg-server/src/host.rs:2006`), buckets credit elapsed injected time
(`crates/crpg-net/src/sim.rs:188–199`). Wall clock is rejected: it is unread
in `host` (invariant 7, `crates/crpg-server/AGENTS.md:199–211`), would differ
between record and replay, and would make `last_now_ms`
(`crates/crpg-server/src/host.rs:976`) incomparable across processes.
*Tests:* T1–T6.

**B2. What happens on overflow (drop/hold/refuse/close; escalation; wire).**
Rate overflow: `IngestDisposition::Refused { Rejected(RateLimited) }`, no
sequence consumed, nothing staged (`crates/crpg-server/src/host.rs:2020–2022`);
the QUIC adapter drops such frames (only `QueueFull` is held:
`docs/adr/0026-quic-host-adapter.md:57–62`). Queue overflow: `Refused {
Rejected(QueueFull) }` with the same no-state-change rule
(`crates/crpg-server/src/host.rs:2027–2033`); the adapter holds that one frame
and reads nothing further until it stages (same ADR lines). Never "drop
newest/oldest silently": every overflow is an explicit refusal receipted to
the originator through the normal `Receipt` shape (`DeltaOp::Receipt`,
`crates/crpg-net/src/protocol.rs:354`). Lane-1 D-2 steps 1–8 consume no
sequence and queue no receipt; only step 9 (`NotAuthorized`) consumes the
sequence with one receipt (`crates/crpg-server/src/host.rs:4260–4289`), and a
lane-1 `SeqConflict` fences the session (same fence path as lane 0,
`crates/crpg-server/src/host.rs:4206–4214`). Connection close: **no new close
code and no close on rate/queue overflow.** The only overflow-adjacent close
is the existing `SessionFenced` (9) for `SeqConflict`, supersession,
revocation, narrowing and slow-consumer stall (`STALL_TIMEOUT_MS` 10,000 ms of
injected time, `docs/adr/0026-quic-host-adapter.md:63–72`), unchanged.
Alternatives: closing repeat rate offenders (rejected — a click-spam burst
pegs the bucket by design and must recover, not die; the `m5` precedent shows
recovery at 12 s, `tasks/T043-facts.md:239–241`); a new "escalation" warning
code (rejected — new code needs a version bump, `crates/crpg-net/src/protocol.rs:387–389`;
escalation is an operator log over `rejections()`, not a wire item). *Tests:*
T7–T12.

**B3. The numbers (where they live; why).** Defaults live as `POLICY_*`
constants in `crpg-net` (`crates/crpg-net/src/protocol.rs:107–165`,
`crates/crpg-net/src/movement_v4.rs:65–71`), installed at host assembly
(`crates/crpg-server/src/host.rs:1056–1058`); operators tighten by
field-by-field construction (comment at `crates/crpg-net/src/sim.rs:83–86`,
`:133–135`). Reasoning from the 20 Hz tick
(`docs/CRPG_ENGINE_SPEC.md:318`): lane 0 at 40 frames/s sustained, burst 80,
is 2 intents per tick sustained with a 4-second burst — an honest client
emits at most ~1 intent per interaction and click-spam (double/triple click
plus one retry) stays under ~10 in a second, so the burst never bites honest
play while a spin-loop attacker exhausts 80 tokens in under 2 s and then gets
`RateLimited`; 128 staged frames per peer is 6+ seconds of full-rate play,
so the queue never fills before the rate bucket bites. Lane 1 at 20/s,
burst 40, matches one intent per tick (ADR-0036 U7,
`docs/adr/0036-movement-and-navigation.md:117–131`) with the 8-in-flight
window (`POLICY_MOVE_IN_FLIGHT`, same table) bounding unreceipted movement
below the 256-entry retry cache
(`crates/crpg-net/src/movement_v4.rs:72` asserts it). The T166 walk-up
re-click rationale (a second floor click superseding the first) needs at most
a handful of lane-1 intents per second — inside 20/s with margin; the Godot
scene itself is not in this repo (only the bridge crate is present,
`tasks/T043-facts.md:305–306`), so the number rests on the tick arithmetic,
not on a measured click trace. Alternatives: lower lane-0 burst to 40
(rejected — halves honest click-spam headroom for no gain; tightening stays
an operator choice, not the default). *Tests:* T4 (honest-rate control),
T13.

**B4. Determinism and replay.** The limiter cannot change a replay: buckets
and ingress counters move only in `ingest`/`ingest_move` on the exact
`(peer, bytes, now_ms)` input sequence, before decode and before any sim
state (`crates/crpg-server/src/host.rs:1994–2042`,
`crates/crpg-server/src/host.rs:4134–4177`); `pump`/`advance` decide only
staged work. A replay that re-issues the same ingest calls at the same
`now_ms` gets the same `Staged`/`Refused` dispositions, hence the same
admitted history, hence the same `authority_hash` (which is `history_hash`;
`crates/crpg-server/AGENTS.md:293`). Transport timing beyond admission order
is already the recorded input order — the policy adds no new timing channel.
Wall clock stays banned (B1). *Tests:* T13–T14.

**B5. Interface.** No new or changed `pub` item (see "Interface" table). The
only codes a client can observe from this policy are the existing receipt
codes `RateLimited` (8) and `QueueFull` (2); the only close it can observe is
the existing `SessionFenced` (9) on the pre-existing fence paths. No S-set
impact: nothing touches `crpg-contracts`, `World`/tick order, schema
versions, the GDExtension boundary or the workspace manifest
(`docs/IMPLEMENTATION_PLAN.md:86–98`; T043 is not marked S,
`docs/IMPLEMENTATION_PLAN.md:194`).

**B6. Tests.** New file `crates/crpg-server/tests/rate_queue.rs` (in-memory
host) plus in-memory QUIC coverage through the existing `host_quic` /
`host_quic_move` harnesses; each flood case has a valid honest-rate control
at normal play rates; real-time and turn-based modes are both exercised; lane
0 and lane 1 are both exercised. No testkit part: the bridge mapping of a
refusal to non-fatal `IntentRefused` (30) is already pinned by
`crates/crpg-godot` (`crates/crpg-godot/src/core/errors.rs:40`) and needs no
new cross-crate case; say so explicitly rather than splitting. Mutant table
MA–MD below in the style of `tasks/T042b.md`.

| Case | Setup | Flood | Expected refusal | State after |
|---|---|---|---|---|
| T1 lane-0 rate, in-memory | 1 bound peer, `now_ms=0` | 100 minimal intents, same `now_ms` | first 80 `Staged`, next 20 `Refused(RateLimited)` (mirrors `m5`, `tasks/T043-facts.md:239–241`) | ingress holds 80; pump admits them; no seq consumed by the 20 |
| T2 lane-0 rate control | same | 5 intents at 1/s spacing | all `Staged`, all applied | honest play unaffected |
| T3 recovery | after T1 | advance `now_ms` by 12 s, send 5 | all `Staged` (bucket refilled 40/s) | host live, no fence |
| T4 burst arithmetic | same | 80 in one ms, then 1 more | 80 staged, 81st `RateLimited` | documents the default |
| T5 lane-0 queue, in-memory | 1 peer, pre-fill via tightened caps (`per_peer_frames: 2`) | 3 intents, same `now_ms` | first 2 `Staged`, 3rd `Refused(QueueFull)` | head-of-line blocking: pump drains, retry stages |
| T6 host-wide queue | 8 peers at per-peer cap | 1 more frame on peer 1 | `Refused(QueueFull)` | no peer starves another |
| T7 oversize precedence | 1 peer | 4,097-byte frame with full bucket | `Refused(FrameTooLarge)` | rate bucket spent, nothing staged |
| T8 rate-before-size | 1 peer, bucket drained | 4,097-byte frame | `Refused(RateLimited)` (rate checked first, `crates/crpg-server/src/host.rs:2018–2024`) | documents order |
| T9 lane-1 rate | v4 peer | 41 lane-1 intents, same `now_ms` | 40 admitted, 41st `Refused(RateLimited)`, no seq consumed | lane-1 bucket only |
| T10 lane-1 window | v4 peer | 9 sequential `MoveTo`, no `advance` | 9th `Refused(QueueFull)` (window 8) | `advance` releases, retry admits |
| T11 lane-1 step-9 | v4 peer, foreign actor | 1 `MoveTo` | `Rejected(NotAuthorized)`, seq consumed, one receipt | contrasts with steps 1–8 |
| T12 no-close | 1 peer | sustained flood 60 s (injected) | only `RateLimited`/`QueueFull` refusals; connection open; no `SessionFenced` | documents B2 |
| T13 determinism | 1 peer | same script twice, same `now_ms` seq | identical dispositions and identical `authority_hash` | replay unaffected |
| T14 turn-based parity | turn-based encounter | T1 flood | same 80/20 split as real-time | mode-independent |
| T15 QUIC hold | QUIC host, 1 bound connection | fill peer ingress, send 1 more | adapter holds exactly one frame; next pump stages it; `RateLimited` frames dropped, not held | `docs/adr/0026-quic-host-adapter.md:57–62` |
| T16 QUIC no-close | QUIC host | flood as T12 | no close code; `SessionFenced` only on induced `SeqConflict` (control) | close table unchanged |

Mutant table (style of `tasks/T042b.md` §MA–MD):

| Mutant | Killed by |
|---|---|
| MA rate check after size cap | T8 (order pinned) |
| MB queue counted in bytes only, frames unbounded | T5 with 1-byte frames past the frame cap |
| MC lane-1 window 8 → 16 | T10 (9th must refuse) |
| MD flood closes connection | T12/T16 (open after flood) |

**B7. Split.** One session, one crate (`crpg-server`), tests in the same
part. No split: the surface is one host path plus its adapter behaviour, and
the suite is one new test file plus harness cases. If the manager wants a
smaller first slice, T1–T4 + T13 (rate pinning) stands alone; queue (T5–T6,
T15) and lane 1 (T9–T11) follow.

## Definition of done

```
# doc slot: no cargo. Implementation DoD (for the later I package):
cargo fmt --all
cargo clippy -p crpg-server --all-targets --locked -- -D warnings
cargo test -p crpg-server --test rate_queue --locked
cargo test -p crpg-server --test host_quic --locked
cargo test -p crpg-server --test host_quic_move --locked
cargo test -p crpg-server --locked
python tools/lint/deps.py
python tools/lint/determinism.py
python -m unittest discover -s tools/lint -p "test_*.py"
git diff --check
```

## Out of scope

Credential content, invitation policy and auth model (E022 ledger item
"handshake/auth/session/rate-limit policy", `tasks/E022-server-editor-api-shapes.md:17`
— this contract consumes only the rate-limit half); resume/grace
(bandwidth during grace is T025b's); snapshot-transfer pacing (T024);
per-client disclosure filtering (the H-filter gate reads refusals but this
contract changes no filtering); client-side backoff UX; operator dashboards
over `rejections()` (T040a surface exists, policy unchanged); any new close
code or ALPN.

## What must not change

No wire byte, tag, cap (`MAX_*`), framing, ALPN, or close-code table
(`docs/adr/0025-lane0-quic-mapping-and-pinned-trust.md:70–84` stays 0–9); no
`RejectionCode` numeric value (`crates/crpg-net/src/protocol.rs:437–472`
frozen 1–20); no admission precedence inside `ingest` (open → time →
binding → rate → size → room, `crates/crpg-server/src/host.rs:2003–2033`);
no `SeqConflict`-fences semantics; no `World`, tick order, golden, sim or
core change; no new dependency; no `unsafe`; no OS-specific branch in
`crpg-server` (policy holds identically on in-memory and QUIC hosts by
ADR-0012 platform neutrality).

## Routing and size budget

One part, `crpg-server`, test-only: new `crates/crpg-server/tests/rate_queue.rs`
(~450 lines: 16 cases plus controls) and small additions to the existing
`host_quic` / `host_quic_move` suites for T15–T16. No `src/` change, no
golden, no S-set review. Follows T022 (prerequisite,
`docs/IMPLEMENTATION_PLAN.md:194`) and the T042b contract shape.

## Open questions for the user

1. **Keep the defaults exactly (40/80 lane 0, 20/40 + 8 in flight lane 1)?**
   *Recommendation: yes.* The tick arithmetic (B3) leaves honest play —
   including click-spam and the T166 walk-up re-click — far below the caps
   while a spin-loop attacker is stopped in under 2 s. Plain words: the
   current speed limits already let a fast-clicking honest player through
   and stop a cheating program flooding the server; changing them buys
   nothing now.
2. **Add an operator config knob (e.g. a `HostLimits` struct) instead of
   code-constructed caps?** *Recommendation: no, not in T043.* Tightening by
   constructing `QueueCaps`/`RateCaps` field by field already works and is
   documented; a config schema is a later operator task (T040 family). Plain
   words: the server owner can already lower the limits in code; a settings
   file for them can wait.
3. **Close or escalate against a peer that stays rate-limited for minutes?**
   *Recommendation: no close; log via `rejections()` and let the operator
   unbind.* Closing punishes buggy-but-legit clients (a stuck auto-clicker),
   and every needed signal already exists. Plain words: keep slowing the
   flood down rather than kicking the player out; kick only for forged
   messages (`SeqConflict`), as today.
4. **Measure the fastest honest play (click-spam trace) to confirm the
   headroom?** *Recommendation: accept the arithmetic and move on; measure
   only if play-testing feels throttled.* The Godot scene is not in this repo
   so no trace can be cited here; the 8× margin (10 honest vs 80 burst) is
   ample. Plain words: we did the maths from the 20-ticks-a-second heartbeat;
   a stopwatch test can come later if players ever feel lag.

## Agent log

- 2026-11-30 (UTC) · opencode-go/muse-spark-1.3-contributor + T043 draft · Blind contract draft (a): pinned the as-built rate/queue policy with no wire or close change and a 16-case suite, from re-checked facts.
