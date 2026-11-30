# T042c — the hostile-server suite (`crpg-net-quic`, `crpg-godot`): blind draft (a)

**Status: draft for the architect. Not a contract, not approved.**
Route: opencode-go/deepseek-v4.1-flash · Slot 4 · `task/T042c-draft-a`.
Inputs: this brief, `tasks/BACKLOG.md:419`, `tasks/T042b.md:1374–1381` (the
follow-up it files), the ADRs named below, and the code. The fact sheet
(`tasks/T042c-facts.md`) is not evidence; every `path:line` below was re-read
in the working tree. Its line numbers have drifted in several files, so item
names are the fallback if a later edit moves a line.

Citation convention: a bare `:N` is a line of the path cited earlier in that
sentence; `:N–M` is a range of that path. Paths under `crates/` unless named.

## Task

T042a/T042b proved the `crpg-net` decoders refuse hostile bytes. T042c proves
the two client-side layers they left out: (1) `crpg-net-quic`'s `Welcome`
decode and the client's close; (2) the Godot bridge's fault mapping and replica
refusals. Each hostile input must give a clean, documented refusal, never a
panic, and never a visible partial state change.

The spec's hostile-input mandate names the server only (`docs/CRPG_ENGINE_SPEC.md:1488`);
the deliverable names the malicious-client suite (`:1586–1587`). No spec
sentence requires a client-side twin; T042b's out-of-scope bullet and
`tasks/BACKLOG.md:419` are the authority for this task. ADR-0024 places the
transport in its own crate (`docs/adr/0024-separate-crpg-net-quic-crate.md:58`);
ADR-0025 fixes the welcome and close wire
(`docs/adr/0025-lane0-quic-mapping-and-pinned-trust.md:43`, `:50`, `:56`,
`:70–85`); ADR-0033 fixes the fatal table and BR-8/BR-13
(`docs/adr/0033-godot-bridge.md:341–344`, `:641`, `:646`); ADR-0035 keeps
codec faults 52 and replica faults 53 (`docs/adr/0035-client-replica.md:13`).

## Decision

### 1. Split and landing

| Part | Crate | Scope | New files | S-set? | Order |
|---|---|---|---|---|---|
| T042c1 | `crpg-net-quic` | `Welcome` decode; live welcome/close; reader envelope; datagrams | `tests/hostile_welcome.rs`, `tests/support/hostile_server.rs` | no | first |
| T042c2 | `crpg-godot` | fault mapping 50–55; replica refusals; BR-8; BR-13 | `src/core/tests/hostile.rs`; one `mod hostile;` line in `src/core/tests.rs` | no | second |

Options considered: **(A)** two parts, one per crate, both test-only
(recommended). **(B)** one part in `crpg-net-quic` now, Godot later: leaves
half the contract unimplemented and makes the backlog row lie. **(C)** one
part touching both crates: violates `AGENTS.md:57` (“One task = one crate”)
and cannot be reviewed as one change. Consequences of A: two review runs and
two mutant runs; neither part depends on the other, so they may run in
parallel after approval. Recommendation: **A**, T042c1 then T042c2 for
bookkeeping, both from the same approved base.

Neither part is S-set: no `crpg-contracts`, `World`/tick order, schema,
GDExtension boundary (`shell.rs` is the boundary, `crates/crpg-godot/AGENTS.md:56`),
workspace manifest, `deny.toml` or workflow is touched
(`docs/IMPLEMENTATION_PLAN.md:86–98`; `docs/AGENT_TEAM_PLAN.md:131–134`).
T042c2 only appends a `#[cfg(test)]`-only child module declaration to a test
file; that is not production code.

### 2. Harness per part

**T042c1.** Options: (i) call `Welcome::decode` only: cannot see the client's
header, version-equality or close behaviour; (ii) a fake endpoint: `QuicClient`
has no injectable transport, and adding one is production code; (iii) a raw
`quinn` server in-process (**recommended**), plus direct `Welcome::decode`
for the pure length/version table; (iv) the real `QuicServer`: it cannot be
made to send a malformed welcome through its public API. Copy the shape of
`crates/crpg-net-quic/tests/channel.rs`'s `RawServer` (`:423–492`),
`accept_raw_hello` (`:495–508`), `raw_v2_connect` (`:2515–2534`) and
`channel_frame` (`:2536–2542`); build on `RawRuntime`/`RawClient`
(`tests/support/quic_rig.rs:212–240`, `:310–346`) and, for `/3`, on
`raw_movement`/`raw_accepted` (`tests/support/movement_rig.rs:146–194`,
`:204–240`). The new `tests/support/hostile_server.rs` adds `write_raw`,
`write_header`, `finish`, `reset`, `close_with_reason` and `send_datagram`;
it is test-only, uses the normal `quinn`/`rustls`/`tokio` edges, and adds no
dev-dependency. Example file to copy: `tests/channel.rs`.

**T042c2.** Options: (i) a `tests/` integration test: cannot reach
`pub(crate)` `Client`, `ClientV4`, `Fault`, `hand_off` or `BridgeCore` state;
(ii) a Godot GDScript case: needs the engine, and the task prefers none;
(iii) a new child module of the existing `src/core/tests.rs` module
(**recommended**): `src/core/tests/hostile.rs` with `mod hostile;` appended
to `src/core/tests.rs`, so `use super::*;` reuses `open_and_poll*`,
`open_fixture`, `fixture_root`, `is_fenced`, `live`, `crafted` and `id`
(`src/core/tests.rs:24–131`); (iv) a production test seam: forbidden because
the seams themselves are compiled out (`crates/crpg-godot/AGENTS.md` “Known
traps”). Copy the frame builders from
`src/core/client_v4/tests.rs:28–107` and the v4 open/settle shape from
`src/core/authority/v4/tests.rs:30`, `:231–239`, `:252–309`. Example file to
copy: `src/core/tests.rs`.

### 3. Case tables

The exact tables are in **Behaviour**. Options: prose bounds (rejected: not
pinned, and T042b already showed why exact rows are needed) versus byte-exact
rows with a named control (recommended, T042b's form, `tasks/T042b.md:317–506`).
Every row states input, code/text and state after; every row has a valid
control on the same path.

### 4. Mutants

Options: prose “try breaking it” (not reproducible) versus a named mutant
table per part (recommended), run in a scratch copy as in `tasks/T042b.md:1294–1358`.
The tables are under **Mutant tables**.

### 5. Plain `cargo test` versus Godot, and CI

Both parts run in plain `cargo test`, on both native targets, with no Godot
and no engine feature. T042c1 needs loopback sockets; the existing
`channel`/`movement` suites already do that under `cargo test`. T042c2 is
`core` only, which ADR-0033 §13 already tests without Godot
(`docs/adr/0033-godot-bridge.md:400–404`). CI must **not** change: no new
job, no engine graph, no S-set. Recommendation: no CI edit.

## Interface

**Production code: none.** No public item, signature, variant, constant,
`Display` text or wire byte changes in either crate.

T042c1: two new test files, exact names above. The test-local helper names
`HostileServer::{accept, read_opening, write_welcome, write_raw, finish,
reset, close_with_reason, closed_code, closed_reason, send_datagram}` are
private to the test binary and may be cited by the review. No `src/` edit.

T042c2: one new file `src/core/tests/hostile.rs` and exactly one appended
line, `mod hostile;`, at the end of `src/core/tests.rs`. `hostile.rs` uses
`super::*` and may cite the private `BridgeCore::fail_fault` and `State`
because it is a descendant of `core`; it adds no crate-level seam, no
`pub`, and no `#[cfg(test)]` accessor in production code. The `Probe` seam
already exists (`src/core/mod.rs:119`; `Probe::Poll` is used by
`src/core/tests.rs:928–966`).

## Behaviour

### T042c1 — `Welcome`, close and the client reader

Notation: `E` is `[01, …, 10]`; `W(v)` is the 17-byte welcome `[v] ++ E`;
`H(v)` is the 4-byte length prefix `00 00 00 11` followed by `W(v)`; `hello(v)`
is the credential-built hello. `peer` means the raw server's
`closed_code()`/`closed_reason()` observation.

**B1 — `Welcome::decode` is exact (table WG).** `Welcome::decode` is public
(`crates/crpg-net-quic/src/handshake.rs:343–345`); length is checked before
version (`:349–352`); the epoch is opaque (`:353–358`). This is the pure part
of the wire; the live part is B2.

| # | Input to `Welcome::decode` | Expected | State after | Control |
|---|---|---|---|---|
| WG1 | `W(1)` | `Ok` version 1, epoch `E` | none | C-WG1 |
| WG2 | `[]` | `Malformed` | none | C-WG1 |
| WG3 | `W(1)[..16]` (16 bytes) | `Malformed` | none | C-WG1 |
| WG4 | `W(1) ++ [00]` (18 bytes) | `Malformed` | none | C-WG1 |
| WG5 | `W(0)`, `W(3)`, `W(255)` | `UnsupportedWireVersion` | none | C-WG1 |
| WG6 | `W(2)` | `Ok` version 2 | none | C-WG1 |
| WG7 | `W(4)` | `UnsupportedWireVersion` (public decode is the non-movement rule, `:375–381`) | none | C-WG8 |
| WG8 | `W(1)` with a different 16-byte epoch | `Ok`, epoch copied byte for byte | none | C-WG1 |

Controls: **C-WG1** `W(1)` decodes; **C-WG8** a live `/3` connection accepts
`W(4)` (B2, WL13), proving WG7 is the non-movement rule, not a defect. The
epoch is opaque: a 17-byte body with a valid version and any 16 epoch bytes
is accepted (WG8, WL12), so “garbled” here means a bad length or version,
never epoch bytes.

**B2 — the live welcome path refuses exactly (table WL).** On a hello
opening the client reads the 4-byte header, requires exactly `WELCOME_BYTES`
(`crates/crpg-net-quic/src/client.rs:1067–1071`), reads 17 bytes
(`:1072–1073`), decodes with the connection's ALPN rule (`:1074–1075`), then
requires the welcome's version to equal the hello's (`:1076–1078`). Any
failure calls `invalid_welcome` (`:1168–1171`), which closes with
`ProtocolViolation` (2) and returns `ConnectError::InvalidWelcome`
(`:64–69`). The raw server sees code 2 and reason `ProtocolViolation`
(`crates/crpg-net-quic/src/queue.rs:127–130`).

| # | Hello / framing | Server writes | Expected | State after | Control |
|---|---|---|---|---|---|
| WL1 | v1 / `/1` | header 0 | `InvalidWelcome`; peer 2 `ProtocolViolation` | no client, no frame | C-WL1 |
| WL2 | v1 / `/1` | header 17 + 16 body bytes, then FIN | `InvalidWelcome`; peer 2 | no client | C-WL1 |
| WL3 | v1 / `/1` | header 18 + 18 bytes | `InvalidWelcome`; peer 2 (header check, body unread) | no client | C-WL1 |
| WL4 | v1 / `/1` | `H(0)` | `InvalidWelcome`; peer 2 | no client | C-WL1 |
| WL5 | v1 / `/1` | `H(3)` or `H(255)` (garbled version) | `InvalidWelcome`; peer 2 | no client | C-WL1 |
| WL6 | v1 / `/1` | `H(2)` | `InvalidWelcome`; peer 2 (version mismatch) | no client | C-WL1 |
| WL7 | v2 / `/2` | `H(1)` | `InvalidWelcome`; peer 2 | no client | C-WL2 |
| WL8 | v2 / `/2` | a header of 65,536 | `InvalidWelcome`; peer 2; no 65 KiB body allocation | no client | C-WL2 |
| WL9 | v4 / `/3` | `H(1)` or `H(2)` | `InvalidWelcome`; peer 2 | no client | C-WL3 |
| WL10 | v1 / `/1` | wrong pin (`pin_b`, `tests/support/quic_rig.rs:47`) | `ConnectError::PinMismatch`; TLS fails before the welcome | no `HelloReceived` | C-WL1 |
| WL11 | v1 / `/1` | certificate chain `[A, B]` with A's key | `PinMismatch` (the verifier requires no intermediates, `crates/crpg-net-quic/src/tls.rs:251–256`) | no `HelloReceived` | C-WL1 |
| WL12 | v1 / `/1` | valid `H(1)` | `Ok`; `welcome().wire_version == 1` | live client, framing V1 | C-WL1 |
| WL13 | v4 / `/3` | valid `H(4)` | `Ok`; `movement()` true, framing V2 | live client | C-WL3 |
| WL14 | v2 / `/2` | valid `H(2)` | `Ok`; framing V2 | live client | C-WL2 |

Controls: **C-WL1** the raw `/1` server writes `H(1)` and the client connects
(the existing `accept_raw_hello` shape, `tests/channel.rs:495–508`); **C-WL2**
`H(2)` on `/2`; **C-WL3** `H(4)` on `/3` (the raw server reads the opening
without `Hello::decode`, which is the non-movement rule). For WL1, WL3 and
WL8 the client refuses on the header before the body; the raw helper writes
the header, then tolerates a closed body write, and the test asserts the
client error and peer code, never the server-side write result.

**B3 — a bad welcome is the client's close (table WL, columns 4–5).** The
client sends `ProtocolViolation` (2) with its name as reason; it does not
send a lane frame, does not bind a `QuicClient`, and leaves no queue. The
control is the same framing with a valid welcome: `close_reason()` is `None`,
the client is returned, and a valid lane frame is accepted.

**B4 — peer close codes are kept raw (table WC).** ADR-0025 keeps a peer code
outside 0..=9 raw (`docs/adr/0025-lane0-quic-mapping-and-pinned-trust.md:70–71`);
`CloseReason::Peer { code }` carries the raw varint
(`crates/crpg-net-quic/src/close.rs:88–104`), and `CloseCode::from_u64`
returns `None` outside 0..=9 (`:40–55`).

| # | Server close code | Expected `try_recv_channel` | State after | Control |
|---|---|---|---|---|
| WC1 | 0, 9 | `Err(Peer { code })` exactly | queued frames drain first; no local code | C-WC1 |
| WC2 | 10 | `Err(Peer { code: 10 })`; `CloseCode::from_u64(10) == None` | no panic, no local close sent | C-WC1 |
| WC3 | `quinn::VarInt::MAX` (2^62 − 1) | `Err(Peer { code })` raw | no panic | C-WC1 |
| WC4 | 0 after one valid lane frame | frame, then `Err(Peer { code: 0 })` | the frame survives the close (drained-then-error, `client.rs:542–558`, `:563–573`) | C-WC1 |

Control **C-WC1**: one valid lane frame, then the peer closes with 0; the
frame drains and the error is `Peer { code: 0 }`. A valid frame with no close
is `Ok(Some(..))` and `close_reason()` is `None`. It is the pass side of
every WC row. This table deliberately does not call 10 a refusal: the
documented rule is “kept raw”, not “mapped to a local code”.

**B5 — the client reader refuses bad envelopes (table WR).** `/1` headers are
a 4-byte length (`crates/crpg-net-quic/src/queue.rs:968–975`); `/2` headers
are `[channel][24-bit length]` (`:976–985`). `frame_error_code` maps zero
length/unknown channel to `ProtocolViolation` and over-cap to
`FrameTooLarge` (`:946–951`); `read_fail` maps FIN mid-frame and
`RESET_STREAM` to `ProtocolViolation` (`:988–996`). The body is allocated only
after the cap (`:972`, `:983`).

| # | Framing / bytes after a valid welcome | Expected | State after | Control |
|---|---|---|---|---|
| WR1 | `/2` `00 00 00 00` | `Err(Local(ProtocolViolation))`; peer 2 | no frame | C-WR1 |
| WR2 | `/2` `05 00 00 01` (unknown channel) | `Local(ProtocolViolation)`; peer 2 | no frame | C-WR1 |
| WR3 | `/2` `81 00 00 00` or `91 00 00 00` | `Local(ProtocolViolation)`; peer 2 | no frame | C-WR1 |
| WR4 | `/2` `00 01 00 01` (65,537), also `81`/`91` | `Local(FrameTooLarge)`; peer 3; no body read | no frame | C-WR2 |
| WR5 | `/1` `00 00 00 00` | `Local(ProtocolViolation)`; peer 2 | no frame | C-WR3 |
| WR6 | `/1` `00 01 00 01` (65,537) | `Local(FrameTooLarge)`; peer 3; no body read | no frame | C-WR3 |
| WR7 | header length 5, 2 body bytes, then FIN | `Local(ProtocolViolation)`; peer 2 | no partial frame | C-WR4 |
| WR8 | header length 5, 2 body bytes, then `RESET_STREAM` | `Local(ProtocolViolation)`; peer 2 | no partial frame | C-WR4 |
| WR9 | one valid frame, then header length 5, 2 body bytes, then `CONNECTION_CLOSE` 0 | frame, then `Err(Peer { code: 0 })` eventually; no partial frame | earlier complete frames drain | C-WR4 |
| WR10 | exact-cap 65,536 payload on `00`/`81`/`91` | `Ok(Some((channel, 65,536 bytes)))` | all three drain | C-WR2 |

Controls: **C-WR1** valid `00 00 00 02 61 62`, `81 … xyz`, `91 … t`; **C-WR2**
65,536 bytes is accepted, 65,537 is refused; **C-WR3** the `/1` reader accepts
a valid 2-byte frame; **C-WR4** a complete frame then FIN is accepted, and a
complete frame then close 0 drains.

**B6 — datagrams are envelope, not payload (table WD).** On `/3` the reader
closes `ProtocolViolation` for an empty datagram and `FrameTooLarge` above
`MAX_DATAGRAM_BYTES = 1_024` (`crates/crpg-net-quic/src/queue.rs:1147–1171`;
`crates/crpg-net-quic/src/handshake.rs:27`). A raw server can send both (the
crate's own server refuses to queue them, `tests/movement.rs:851–862`, but
`send_datagram` accepts an empty datagram locally, `tests/movement.rs:988–994`).

| # | Raw `/3` datagram | Expected | State after | Control |
|---|---|---|---|---|
| WD1 | empty | `try_recv_datagram` eventually `Err(Local(ProtocolViolation))`; peer 2 | no datagram queued | C-WD1 |
| WD2 | 1,025 bytes | `Err(Local(FrameTooLarge))`; peer 3 | no datagram queued | C-WD1 |
| WD3 | 1 byte or 1,024 bytes | `Ok(Some(bytes))` | queued once | C-WD1 |

Control **C-WD1**: a valid datagram arrives, then a valid lane-0 frame still
arrives, proving the reader is not closed by the good datagram.

**B7 — nothing partial is visible.** In WR4/WR6 the body is never read; in
WR7/WR8 no partial body is delivered; in WC4 and WR10 complete frames before
the bad event are drained (`queue.rs:1022–1048`, `client.rs:542–558`). The
assertion is on `try_recv_channel`/`try_recv_datagram` results and
`close_reason`, not on a byte count.

**B8 — Stop rule S-1.** If any row fails against unchanged `src/`, the
implementer stops and reports the input bytes and actual result. No close
code, cap, welcome byte or `Display` text is changed (see “What must not
change”).

### T042c2 — the bridge's fault mapping and replica refusals

Source facts: the closed table is `crates/crpg-godot/src/core/errors.rs:12–53`;
`is_fatal` is exactly 50..=55 (`:88–90`); v2 decode→52 and replica→53
(`crates/crpg-godot/src/core/client.rs:462–478`); v4 lane split and maps
(`crates/crpg-godot/src/core/client_v4.rs:117–184`, `:344–370`, `:629–640`);
a transfer entry→54 (`crates/crpg-godot/src/core/authority.rs:55–77`);
fatal fences and repeats (`crates/crpg-godot/src/core/mod.rs:1065–1104`,
`:1274–1317`); BR-8/BR-13 (`docs/adr/0033-godot-bridge.md:641`, `:646`).

**B1 — mapping table (MF).** Each row names the production path and the
expected code; the text is the source error's `Display` (already pinned for
codec errors by T042a, `crates/crpg-net/tests/malicious_client.rs:1579`).

| # | Input / source | Expected | State after | Control |
|---|---|---|---|---|
| MF1 | v2 `Client::step` receives `[0xff]` | 52 `FRAME_UNDECODABLE`; detail `decode_delta([0xff]).to_string()` | view `Rc` and revision unchanged | C-MF1 |
| MF2 | v2 `Client::step` fresh client, `event_seq` 2 | 53 `REPLICA_REJECTED`; detail the `ReplicaWorld` error | view `Rc` and revision unchanged | C-MF1 |
| MF3 | v2 enter 1, enter 2; leave 1; leave 2; then enter 1 | 53; detail the replica error (retired id) | view revision kept at 3; `Rc` unchanged | C-MF1 |
| MF4 | v4 `ClientV4::step` receives `[0xA1, 0xFF]` | 52; detail `decode_down` display | view unchanged | C-MF2 |
| MF5 | v4 receives a v2 delta frame | 52 | view unchanged | C-MF2 |
| MF6 | v4 `Position` before its row | 53; detail the replica error | view unchanged | C-MF2 |
| MF7 | v4 receipt for seq 2 before seq 1 | 53; detail exactly `Unexpected at movement/outbox` (`client_v4/tests.rs:478–484`) | outbox and view unchanged | C-MF2 |
| MF8 | v4 two buffered deltas, same seq, different bytes | 53; detail the pool error | view unchanged | C-MF3 |
| MF9 | v4 `0x82` short/garbled transfer | 52 (`TransferError::Codec`, `client_v4.rs:629–640`) | view unchanged | C-MF3 |
| MF10 | v2 `hand_off` entry kind `Transfer` | 54 `UNEXPECTED_TRANSFER`; detail `transfer entry 2` | earlier deltas sent, transfer and later entries not sent | C-MF4 |
| MF11 | `host_fault(HostError::Closed)` | 50 `HOST_CLOSED` | mapping only | C-MF5 |
| MF12 | `host_fault(any other HostError)` | 51 `HOST_FAILED` | mapping only | C-MF5 |
| MF13 | `Probe::Poll` panic | 55 `PANICKED`; detail starts `PANICKED: ` | fenced, core gone | C-MF5 |

Controls: **C-MF1** v2 `event_seq` 1 with the same ops is accepted and the
view advances; **C-MF2** v4 `enter(1)` then `pos(1)` is accepted; **C-MF3**
the same transfer bytes twice are a harmless duplicate or a valid frame;
**C-MF4** all-`Delta` entries succeed; **C-MF5** the same path with a
non-fatal `Fault` returns the code without a fence.

**B2 — replica refusals apply nothing visible (MF2, MF3, MF6–MF8).** `step`
returns before `rebuild`, so the view's `Rc` and revision are unchanged; the
replica may have consumed earlier frames, but no later view is published.
The test asserts `Rc::ptr_eq(before, after)` and the revision, not the
internal replica. This is the bridge's “whole decoded values only” rule
(`docs/adr/0035-client-replica.md:13`).

**B3 — BR-8 (MF10).** `hand_off` stops at a `Transfer` entry: the previous
deltas are queued, the transfer and every later entry are not, and the fault
is 54. The bridge path then fences through `fail_fault` (B4), which is the
same path `poll` uses.

**B4 — every fatal code fences and every later poll repeats it (table FF).**
`poll_guarded` returns the fenced code before any work
(`crates/crpg-godot/src/core/mod.rs:1070–1077`); `fail_fault` fences a fatal
code and keeps the first text (`:1274–1287`); `fence` shuts the authority
down and drops it (`:1289–1310`). After `close`, state is `Closed` and the
view is the default (`:547–573`); the next `poll` is 1 `NOT_OPEN`; a
successful `open` clears the text (`:684`).

| # | Code | How induced | First result / text | Repeat | View |
|---|---|---|---|---|---|
| FF1 | 50 | `host_fault(Closed)` then `fail_fault` | 50 `HOST_CLOSED: …` | every later poll 50 | revision kept |
| FF2 | 51 | `host_fault(other)` then `fail_fault` | 51 `HOST_FAILED: …` | every later poll 51 | revision kept |
| FF3 | 52 | v2 `[0xff]` through `poll(10)` (BR-13) | 52 `FRAME_UNDECODABLE: …` | every later poll 52 | revision kept |
| FF4 | 53 | v2 `event_seq` gap through `poll` | 53 `REPLICA_REJECTED: …` | every later poll 53 | revision kept |
| FF5 | 54 | `hand_off` transfer fault then `fail_fault` | 54 `UNEXPECTED_TRANSFER: transfer entry 2` | every later poll 54 | revision kept |
| FF6 | 55 | `Probe::Poll` | 55 `PANICKED: …` | every later poll 55 | fenced, core gone |

Every FF row also asserts: `last_error()` after the second poll equals the
first text; `submit_option(-1, 0)` is 3 (`BAD_ARGUMENT`) on the fenced
session, and `submit_option(revision, 0)` is the fenced code; `close()`
gives `NOT_OPEN` on a later poll, resets the view to revision 0 and keeps
the text; a subsequent successful `open` clears `last_error`. Control
**C-FF**: a non-fatal `Fault` with code 30 sets `INTENT_REFUSED:` text and
does not fence; a later poll is `Ok`.

**B5 — BR-13 exactly.** A corrupt frame on the v2 link gives 52, the host is
closed, and every later `poll` repeats 52. The suite runs `[0xff]`, `[0x00]`
and a truncated 2-byte frame, each in a fresh session; each must be 52 (or
the second a decoder refusal with 52), never 0. Control: the same session
with a valid v2 frame is `Ok` and the view advances. This is the explicit
ADR-0033 BR-13 row (`docs/adr/0033-godot-bridge.md:646`).

**B6 — non-fatal refusals do not fence (C-FF).** A full v2 link on submit is
30 `INTENT_REFUSED` (`crates/crpg-godot/src/core/client.rs:685–686`); the
session stays open and the pending seq is unchanged. A v4 refused player
frame is 30 and stays open (`crates/crpg-godot/src/core/mod.rs:1186–1191`).
These are controls, not fatal rows.

**B7 — no panic.** Every hostile input runs under the ordinary test harness;
a panic is a failure. The bridge's own `catch_unwind` guard is exercised by
FF6 and by the existing boundary test (`src/core/tests.rs:928–966`); no new
`#[should_panic]` is allowed.

**B8 — Stop rule S-1.** If a row fails against unchanged `src/`, stop and
report it; do not change a code, a name, a `Display` text, a map or a fence.

## Tests

### T042c1 (`tests/hostile_welcome.rs`)

| Test | Behaviour |
|---|---|
| `HW1 welcome_bytes_are_exact` | B1 (WG1–WG8) |
| `HW2 live_welcome_refusals` | B2 (WL1–WL9, WL12–WL14) |
| `HW3 bad_welcome_closes_with_protocol_violation` | B3 (peer code/reason on WL1–WL9) |
| `HW4 peer_close_codes_are_kept_raw` | B4 (WC1–WC4) |
| `HW5 frame_envelope_refusals` | B5 (WR1–WR6, WR10) |
| `HW6 truncated_and_reset_frames_are_violations` | B5 (WR7–WR9) |
| `HW7 datagram_refusals` | B6 (WD1–WD3) |
| `HW8 frames_before_a_close_drain` | B7 (WR10, WC4) |
| `HW9 welcome_controls_connect` | B2 controls (C-WL1–C-WL3) |

Every test names the case id, framing and input bytes in its assertion
message (`{:02X?}`). Waits use the rig's 30 s failure guard, never an oracle
(`tests/support/quic_rig.rs:32–33`). No sleep, no `#[should_panic]`.

### T042c2 (`src/core/tests/hostile.rs`)

| Test | Behaviour |
|---|---|
| `HG1 decode_faults_are_frame_undecodable` | B1 (MF1, MF4, MF5, MF9) |
| `HG2 replica_refusals_are_replica_rejected` | B1/B2 (MF2, MF3, MF6–MF8) |
| `HG3 transfer_entry_is_unexpected_transfer` | B3 (MF10) |
| `HG4 every_fatal_code_fences_and_repeats` | B4 (FF1–FF6) |
| `HG5 non_fatal_refusals_do_not_fence` | B6 (C-FF, full link) |
| `HG6 br13_corrupt_frame_fences_and_close_resets` | B5 (52 repeat, close/open) |
| `HG7 host_and_panic_codes_map` | B1 (MF11–MF13) |

The module uses `LocalLink` (`src/core/link.rs:22–84`), `Client::new` /
`Client::step` (`src/core/client.rs:439`, `:462`) and
`ClientV4::live_for_test` / `ClientV4::step`
(`src/core/client_v4.rs:594`, `:117`). No Godot, no wall clock, no
`Instant`/`SystemTime` in the new file (`crates/crpg-godot/AGENTS.md:37`).

## Mutant tables

The reviewer plants each mutant in a scratch copy and runs the named test
target; a survivor is a finding. T042c1 runs
`cargo test -p crpg-net-quic --test hostile_welcome`; T042c2 runs
`cargo test -p crpg-godot --lib`.

T042c1:

| # | Mutant | Killed by |
|---|---|---|
| MW1 | `WELCOME_BYTES` 17 → 16 (`handshake.rs:51`) | HW1 (all) |
| MW2 | `decode_for` length `!=` → `>` and the copy panics on 16 bytes (`:349–354`) | HW1 (WG3) |
| MW3 | `check_wire_version` removed from `decode_for` (`:352`) | HW1 (WG5), HW2 (WL4/WL5) |
| MW4 | client header check `Some(WELCOME_BYTES)` removed (`client.rs:1069`) | HW2 (WL1–WL3/WL8) |
| MW5 | welcome/hello equality check removed (`client.rs:1076`) | HW2 (WL6/WL7) |
| MW6 | `invalid_welcome` closes `Normal` instead of `ProtocolViolation` (`client.rs:1168–1171`) | HW3 (WL1–WL9) |
| MW7 | `read_fail` FIN → `Lost` (`queue.rs:991`) | HW6 (WR7) |
| MW8 | `read_fail` reset → `Lost` (`queue.rs:991`) | HW6 (WR8) |
| MW9 | `frame_error_code` `TooLarge` → `ProtocolViolation` (`queue.rs:946–951`) | HW5 (WR4/WR6) |
| MW10 | `/1` reader passes `usize::MAX` as the cap (`queue.rs:969`) | HW5 (WR6) |
| MW11 | `reason_from` maps peer codes through `CloseCode::from_u64` and drops unknown (`queue.rs:110–114`) | HW4 (WC2/WC3) |
| MW12 | datagram empty check removed (`queue.rs:1156–1159`) | HW7 (WD1) |
| MW13 | datagram cap `>` → `>=` (`queue.rs:1160`) | HW7 (WD2) |
| MW14 | `try_recv_channel` checks `published` before draining (`client.rs:563–573`) | HW4 (WC4), HW8 |
| MW15 | pinned verifier accepts intermediates (`tls.rs:251`) | HW2/WL11 |

T042c2:

| # | Mutant | Killed by |
|---|---|---|
| MG1 | v2 decode map 52 → 53 (`client.rs:471–474`) | HG1 (MF1) |
| MG2 | v2 replica map 53 → 52 (`client.rs:475–478`) | HG2 (MF2) |
| MG3 | v4 `decode_down` map 52 → 53 (`client_v4.rs:152–155`) | HG1 (MF4) |
| MG4 | v4 `apply_delta` map 53 → 52 (`client_v4.rs:359–363`) | HG2 (MF6) |
| MG5 | `transfer_fault` `Codec` → 53 (`client_v4.rs:631–634`) | HG1 (MF9) |
| MG6 | `transfer_fault` non-codec → 52 (`:635–638`) | HG2 (MF8) |
| MG7 | outbox `receive` error ignored (`:158–161`) | HG2 (MF7) |
| MG8 | `hand_off` treats a `Transfer` entry as a `Delta` (`authority.rs:62–67`) | HG3 (MF10) |
| MG9 | `fail_fault` treats a fatal code as non-fatal (`mod.rs:1276`) | HG4 (FF1–FF6) |
| MG10 | `fail_fault` fences a non-fatal code (`mod.rs:1283–1285`) | HG5 (C-FF) |
| MG11 | `poll_guarded` `Fenced` arm returns `NotOpen` (`mod.rs:1070–1077`) | HG4 (all FF) |
| MG12 | `poll_guarded` `Fenced` arm re-runs the session | HG4/HG6 (repeat rows) |
| MG13 | `fence` leaves `State::Open` (does not replace it) (`mod.rs:1291–1292`) | HG4 (all FF) |
| MG14 | `close` keeps the old view (`mod.rs:568–569`) | HG6 (close resets) |
| MG15 | public `submit_option` removes its negative check (`mod.rs:535–538`) | HG4 (precedence) |
| MG16 | v4 `0x82` transfer treated as 54 (`client_v4.rs:128–150`) | HG1 (MF9) |

## Definition of done

T042c1, on its branch, all green:

```
cargo fmt --all
cargo clippy -p crpg-net-quic --all-targets --locked -- -D warnings
cargo test -p crpg-net-quic --test hostile_welcome --locked
cargo test -p crpg-net-quic --locked
python tools/lint/deps.py
python tools/lint/determinism.py
python -m unittest discover -s tools/lint -p "test_*.py"
git diff --check
git diff --exit-code <base> -- crates/crpg-net-quic/src Cargo.toml Cargo.lock crates/crpg-net-quic/Cargo.toml
```

T042c2, on its branch, all green:

```
cargo fmt --all
cargo clippy -p crpg-godot --all-targets --locked -j 2 -- -D warnings
cargo test -p crpg-godot --locked -j 2
python tools/lint/deps.py
python tools/lint/determinism.py
python -m unittest discover -s tools/lint -p "test_*.py"
git diff --check
git diff --exit-code <base> -- Cargo.toml Cargo.lock crates/crpg-godot/src/core/mod.rs crates/crpg-godot/src/core/client.rs crates/crpg-godot/src/core/client_v4.rs crates/crpg-godot/src/core/authority.rs crates/crpg-godot/src/core/errors.rs
```

For T042c2, `git diff --name-only <base>` lists only
`src/core/tests/hostile.rs` and `src/core/tests.rs` (the one `mod hostile;`
line). For T042c1, it lists only the two new test files. `<base>` is the
approved commit the part is cut from. Every behaviour item has its named
test; every mutant table row is run once by the reviewer.

## Out of scope

- Any production fix in either crate; S-1 applies, and a failing row is an
  open question, not a patch.
- The `crpg-net` decoder surface (T042a/T042b) and every receiver/pool that
  is not named here.
- The real `QuicServer`'s welcome/close behaviour; only the client side is
  in T042c1.
- Godot, GDScript, `apps/client`, the engine feature and the shell; T042c2
  is `src/core` only.
- v4 transfer entries becoming 54: ADR-0033's amendment says 54 stays
  v2-only (`docs/adr/0033-godot-bridge.md:674`); a v4 `0x82` frame is a
  normal transfer and its refusal is 52/53 (MF9).
- Any new dependency, `proptest`, fuzzer, golden, schema, wire, cap, close
  code or CI job.

## What must not change

- Every existing file under `crates/crpg-net-quic/src/` and
  `crates/crpg-godot/src/` except the one `mod hostile;` line in
  `src/core/tests.rs`; every public item, constant and `Display` text. The new
  `src/core/tests/hostile.rs` is additive test code.
- Every existing test file and support rig, byte for byte, passing; the new
  files are additive.
- `Cargo.toml`, `Cargo.lock`, `deny.toml`, `.github/workflows/`, every golden,
  `crpg-contracts`, `rust-toolchain.toml` and every doc file other than this
  draft's future index entries.
- `crpg-testkit` is not imported (it has no QUIC or hostile-server helper;
  its `crpg-net` edge is `crates/crpg-testkit/Cargo.toml:33`, and
  `tools/lint/deps.py:68` forbids a `crpg-godot` edge).

## Routing and size budget

- **T042c1** ~600 rustfmt'd lines (support ~140, tables/fixtures ~160, tests
  ~300): one OpenCode implementer run, under 80 turns; one free first-pass
  review, one Claude mutant run, one fix round.
- **T042c2** ~500 lines (new test module ~380, helpers ~80, the one-line
  declaration): one OpenCode implementer run; same review shape.
- Both fit the idle-filler slot and are not S-set, so no two-keys writer and
  no CI edit. The trigger remains D65b (player-hosted games) as T042b says.

## Open questions for the user

1. **Split.** Two parts, one per crate, versus one part touching both
   (violates `AGENTS.md:57`) or one part now and Godot later. *Recommend:
   two parts, T042c1 then T042c2, parallel implementation allowed.*
2. **T042c2 placement.** Append `mod hostile;` to the existing
   `src/core/tests.rs` (test-only edit) versus add a `#[cfg(test)]` module to
   production `src/core/mod.rs`. *Recommend: the test-file append; it keeps
   production files byte-identical and the module is still `#[cfg(test)]`.*
3. **54 at bridge level.** Prove BR-8 with `hand_off` + `fail_fault`
   (unit of the exact path) versus building a synthetic v2 authority delivery
   that can carry a `Transfer` entry (more test-only seam, more risk).
   *Recommend: `hand_off` + `fail_fault`; the existing
   `src/core/authority/tests.rs:127–156` is the source of the entry shape.*
4. **Certificate chain.** Is a live chain row (WL11) required, or is the
   existing wrong-pin row (`tests/quic.rs:673–690`) plus the verifier's
   structural check enough? *Recommend: include WL11; if `rustls` refuses to
   build the two-cert server config, drop the row to an open note rather than
   changing production code.*
5. **Datagrams.** Include WD1–WD3 (empty/oversize) in T042c1, or leave lane 1
   to T150? *Recommend: include; they are client-side envelope refusals and
   the code path is already there (`queue.rs:1151–1172`).*
6. **Clean FIN at a frame boundary.** Current behaviour is `Ok(None)` with no
   close reason (`queue.rs:965`); a clean EOF is not hostile. *Recommend:
   document it as a non-hostile control, do not require a close code.*
7. **Overlap with existing tests.** The exact tables repeat some existing
   rows (wrong pin, 52, 54). *Recommend: keep the overlap so each suite is
   self-contained; do not delete the existing tests.*

## Agent log

- 2026-11-30 (UTC) · opencode-go/deepseek-v4.1-flash + T042c draft · Drafted the two-part, test-only client-side twin of T042a/T042b from the re-checked code: exact welcome/close/reader/datagram tables for `crpg-net-quic`, fault and replica tables for the Godot core, with controls and mutant tables.
