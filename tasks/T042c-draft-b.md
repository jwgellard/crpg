# T042c — hostile-server suite (`crpg-net-quic`, `crpg-godot`): contract for approval (revision 0, blind draft B)

**Status: contract for approval (revision 0). Not yet approved by the user. No `cargo` was run (doc slot); every expected verdict below is derived from reading the code at the cited lines.**

Written from the fact sheet (`tasks/T042c-facts.md`, not evidence), the T042b contract shape (`tasks/T042b.md`, Decision / Interface / Behaviour / Tests / Definition of done / Out of scope / What must not change / Routing and size budget), ADR-0025 (`docs/adr/0025-lane0-quic-mapping-and-pinned-trust.md`), ADR-0033 (`docs/adr/0033-godot-bridge.md`, fatal table §11, BR-8, BR-13), and the code in `crates/crpg-net-quic/` and `crates/crpg-godot/src/core/`. Every `path:line` below was checked against the working tree. Another model writes draft A independently; the architect compares both.

Citation convention (T042b's): a bare `:N` is a line of the file cited earlier in the same item. All `crpg-net-quic` paths are under `crates/crpg-net-quic/`; all bridge paths under `crates/crpg-godot/src/core/`. No wire, protocol, golden, sim, core or server change is required or allowed (ADR-0024, ADR-0025, ADR-0033, ADR-0035 stay as written).

Notation: `W` = a 17-byte welcome body (`crates/crpg-net-quic/src/handshake.rs:51`, `WELCOME_BYTES = 1 + 16`); `H4` = a 4-byte big-endian length header; `++` is concatenation; `Q` = `QuicClient`, `R` = `RawServer`. Verdicts: `InvalidWelcome` (`src/client.rs:63`), `Refused{code}` (`src/client.rs:59`), `Lost(reason)` (`src/client.rs:62`), `Local(code)` / `Peer{code}` (`src/close.rs:88`); bridge codes `52`/`53`/`54` (`core/errors.rs:46`–`:54`).

## Decision

Give T042b's hostile server a client-side twin for exactly what T042b left out (`tasks/T042b.md:1375`): (1) the QUIC client's `Welcome` decode and close behaviour, (2) the Godot bridge's fault mapping and replica refusals. Every hostile byte gets a clean refusal with the documented code — never a panic, never a partial state change.

Two parts, one crate each (`AGENTS.md:57`, one task = one crate). Both test-only; neither touches the S-set (`docs/IMPLEMENTATION_PLAN.md:86`–`:98`: no `crpg-contracts`, wire, `World`/tick, schema, GDExtension `shell.rs`, manifest, workflow or `deny.toml` change).

| Part | Scope | Owns (new files) | Size | S-set | Depends on |
|---|---|---|---|---|---|
| T042c1 | `crpg-net-quic`: welcome decode + client close against a hostile server | `tests/hostile_welcome.rs` | ~550 | no | none (merged T042b not needed) |
| T042c2 | `crpg-godot` core: fault mapping + replica refusals (52/53/54, BR-8, BR-13) | `core/tests/hostile_server.rs` (unit, `#[cfg(test)]`) | ~500 | no | none; parallel with T042c1 |

Landing order: either; T042c1 first is recommended (smaller, faster, pins the refusal vocabulary the bridge mirrors). If the manager wants the cheapest useful subset first, T042c1 alone covers the network boundary; T042c2 covers the engine boundary.

Split options considered (an ADR choice is pinned wherever one exists):

- **(a) Two parts by crate (recommended).** Follows one-task-one-crate; each part's harness, refusal type and mutant table stay in its crate; reviews stay small. Consequence: two branches, two runs of the same gates.
- **(b) One part covering both crates.** Rejected: it violates `AGENTS.md:57`; a task that needs two crates stops. It would also mix the tokio/quinn harness with the Godot-free core harness and force one reviewer to hold both.
- **(c) Three parts (welcome decode / client close / bridge).** Rejected: the welcome decode and the close share one harness (`R` + `Q::connect`) and one verdict family (`ConnectError`); splitting them doubles setup for no isolation gain. T042b already showed the right grain is one file per decoder family, not one file per check.

## Interface

**Production code: none.** No public item, signature, variant, constant, cap, ALPN, close code or `Display` text changes in either crate. Everything below is test-local. Private helper names inside the new test files may not be renamed by the implementer without review (T042b rule, `tasks/T042b.md:197`).

T042c1 may use only public items: `QuicClient::connect*`, `try_recv*`, `close`, `Welcome::decode/encode`, `ConnectError`, `CloseCode::from_u64`, `CloseReason` (`crates/crpg-net-quic/src/client.rs:43`, `src/close.rs:10`,`src/close.rs:88`). T042c2 may use only the Godot-free core: `BridgeCore::{open,poll,view,submit_option,close,last_error}`, `BridgeCode`, `LocalLink` (`core/link.rs:22`, `core/mod.rs:525`); no `shell.rs`, no Godot API, no new `pub` item in `src/`.

## Behaviour

Normative. Each item names its tests. Precedence rules (each decoder checks as it reads; first failure wins):

- **Welcome path:** 4-byte header length `!= 17` → `invalid_welcome` (`src/client.rs:1069`); body `Welcome::decode_for` failure → `invalid_welcome` (`src/client.rs:1075`); version `!=` hello's → `invalid_welcome` (`src/client.rs:1077`); any of these closes with `ProtocolViolation` (2) (`src/client.rs:1168`). `Welcome::decode_for`: length `!= 17` → `Malformed` (`src/handshake.rs:349`), then unknown version → `UnsupportedWireVersion` (`src/handshake.rs:352`); `/1`+`/2` accept 1–2, `/3` accepts 4 (`src/handshake.rs:375`).
- **Resume answer path:** byte 0 `!= 0x91` or length outside 1..=65,536 → `InvalidWelcome` + close 2 (`src/client.rs:1115`–`:1122`, `parse_answer_len` at `src/client.rs:1149`).
- **Lane reader:** zero length / unknown channel → `ProtocolViolation`; over-cap length → `FrameTooLarge`, no body read (`src/queue.rs:946`); FIN mid-frame or reset → `ProtocolViolation` (`src/queue.rs:988`); other read errors → `Lost`. Empty datagram → 2, over-`MAX_DATAGRAM_BYTES` → 3 (`src/queue.rs:1151`–`:1161`).
- **Unknown peer close codes:** `CloseCode::from_u64` is `None` outside 0..=9 (`src/close.rs:41`); the reason stays raw `Peer{code}` (`src/close.rs:88`), surfaced as `Refused{code}` pre-welcome (`src/client.rs:1174`). Keeping it raw is deliberate and is pinned.
- **Bridge:** codec failure → 52 (`core/client.rs:471`, `core/client_v4.rs:152`, `transfer_fault` Codec arm at `core/client_v4.rs:629`); replica failure → 53 (`core/client.rs:475`, `core/client_v4.rs:353`,`core/client_v4.rs:360`); `Transfer` entry → 54 (`core/authority.rs:64`); fatal fences, later `poll`/`submit_option` repeat the same code and text until `close` (`core/tests.rs:825`).

### T042c1 — `crpg-net-quic`: welcome decode and client close (`tests/hostile_welcome.rs`)

Harness choice: **(a) real `QuicClient` against raw quinn `R` (recommended)** — copies `tests/channel.rs:423` (`raw_server`), `:449` (`accept_lane`), `:462`–`:480` (`write`/`finish`/`close`/`closed_code`) and `:2515` (`raw_v2_connect`, valid-welcome control at `:2530`). **(b) Direct `Welcome::decode` unit rows** — copies `tests/quic.rs:72` (`frame_and_handshake_bytes_are_exact`, 16/17/trailing/version rows at `:153`–`:164`). **(c) Hand-built stream into `read_lane_frame`** — rejected: it is `pub(crate)` (`src/queue.rs:956`), unreachable from a test file. Recommendation: (a) for every live-client row, (b) for the pure-decode rows; the file does both, like T042b's fixture-plus-row form.

| # | Hostile input | Expected refusal → state after | Valid control (must pass) |
|---|---|---|---|
| Q1 | welcome header length 0..16, 18, 65,536 (`H4 != 17` before the body) | `InvalidWelcome`; peer sees close 2 (`src/client.rs:1069`) | header `[0,0,0,17]` + valid body connects |
| Q2 | 16-byte / 18-byte / empty body under a good `H4 = 17` | `InvalidWelcome`, close 2 (`src/handshake.rs:349` via `src/client.rs:1075`) | exact 17 bytes connects |
| Q3 | 17-byte body, version 3 (on `/1`), 0, 99 | `HandshakeError::UnsupportedWireVersion` → `InvalidWelcome`, close 2 (`src/handshake.rs:352`) | version 1 (or 2 on `/2`) connects |
| Q4 | 17-byte body, version legal but `!=` hello's (hello 1, welcome 2) | `InvalidWelcome`, close 2 (`src/client.rs:1077`) | equal versions connect |
| Q5 | garbled epoch (every `with_byte` of the 16 epoch bytes × `0x00,0x7F,0x80,0xFF`) | still connects (epoch is opaque, `src/handshake.rs:353`); verdict `Accepted` | n/a (pins opaqueness; guards a future check) |
| Q6 | wrong pin (`pin_b` against `identity_a` cert; `tests/support/quic_rig.rs:39`) | `PinMismatch`, no welcome read (`src/client.rs:1184`) | `pin_a` connects |
| Q7 | server closes pre-welcome with unknown code 10 / 99 / `u32::MAX` | `Refused{code}` with the raw code, peer code preserved (`src/close.rs:41`, `src/client.rs:1174`) | close 0 → `Refused{0}` |
| Q8 | close mid-welcome-body (2 bytes then FIN) | `InvalidWelcome`, close 2 (`src/client.rs:1164`) | full body connects |
| Q9 | resume answer: byte 0 `0x81`/`0x05`, zero length, `0x010001`, truncation+FIN (the six `tests/channel.rs:2654` vectors) | `InvalidWelcome`, close 2 (`src/client.rs:1115`) | `[0x91,len=2]+"xy"` answers (`tests/channel.rs:2689` control) |
| Q10 | post-handshake: zero-length header / unknown channel byte / wrong-direction `0x91` upstream | `Local(ProtocolViolation)`, peer sees 2 (`src/queue.rs:946`, `:977`) | lane-0/delta frames drain first (`tests/channel.rs:2545`) |
| Q11 | post-handshake: over-cap length on each channel | `Local(FrameTooLarge)`, peer sees 3, no body read (`src/queue.rs:946`) | cap-exact frame drains (`tests/channel.rs:2611` control) |
| Q12 | post-handshake: short body + FIN (truncated frame) | `Local(ProtocolViolation)`, peer sees 2 (`src/queue.rs:988`, `tests/channel.rs:2587`) | full body drains |
| Q13 | negotiated ALPN `!=` offered (under `/2`) | local close 2, `Handshake` (`src/client.rs:1037`) | matching ALPN connects |
| Q14 | datagram: empty / over `MAX_DATAGRAM_BYTES` (movement only) | close 2 / 3 respectively (`src/queue.rs:1151`) | sized datagram drains |

Drain rule pinned by every Q10–Q12 row: frames QUIC already received stay drainable after the close before `try_recv*` returns `Err(reason)` (`src/client.rs:542`, `:563`, `:601`, `:615`).

### T042c2 — `crpg-godot` core: fault mapping and replica refusals (`core/tests/hostile_server.rs`)

Harness choice: **(a) `LocalLink` + `BridgeCore::poll` (recommended)** — copies `core/tests.rs:100` (`open_fixture`), `:108` (`open_and_poll`), `:825` (`corrupt_frame_fences_and_close_resets`: `[0xff]` → 52, fenced, revision kept, repeat-until-`close`). Unit-level fault rows copy `core/client/tests.rs:496` (`bad_frames_are_fatal_and_never_skipped`: `[0xff]` → 52, `event_seq` gap → 53 with `Rc` view unchanged, control accepted at next seq) and `core/client_v4/tests.rs:607` (`bad_frames_are_fatal`). **(b) Direct `Client::step`/`ClientV4::step` rows** for the 53-subtable (receipt order, duplicate-bytes, outbox) — copies `core/client_v4/tests.rs:399` and `:1349`. **(c) Headless Godot run** — rejected: needs the engine; T042c stays Godot-free (item 5). Recommendation: (a) for fence/repeat rows, (b) for the 53 matrix.

| # | Hostile input (downstream on the link) | Expected refusal → state after | Valid control |
|---|---|---|---|
| G1 | `[0xff]` / short `0xA1` frame (v2 and v4 sessions) | 52 `FRAME_UNDECODABLE`, fenced, revision unchanged (`core/client.rs:471`, `core/client_v4.rs:152`) | next-seq well-formed delta accepted |
| G2 | `event_seq` gap (seq 2 with nothing at 1) | 53 `REPLICA_REJECTED`, view `Rc` unchanged (`core/client.rs:475`) | seq 1 accepted |
| G3 | retired id re-enters (leave then return) | 53, view keeps revision (`core/client/tests.rs:662`) | live id accepted |
| G4 | receipt for seq 2 before seq 1 (v4 outbox) | 53 `Unexpected at movement/outbox` (`core/client_v4/tests.rs:399`) | in-order receipts accepted |
| G5 | two buffered deltas, one seq, different bytes (v4) | 53; identical bytes twice harmless (`core/client_v4/tests.rs:1349`) | single delta accepted |
| G6 | `Position` op before its row (v4) / v2 delta on v4 session | 53 / 52 respectively (`core/client_v4/tests.rs:607`) | `enter` then `pos` accepted |
| G7 | `Transfer` entry in a v2 hand-off (BR-8) | 54 `UNEXPECTED_TRANSFER`, fenced (`core/authority.rs:64`) | delta entries hand off |
| G8 | corrupt frame then `poll` ×3, `submit_option`, `last_error` (BR-13) | 52 every time, same `FRAME_UNDECODABLE` text, host closed; `close` keeps text, next `open` clears (`core/tests.rs:825`) | pre-corruption revision drains |
| G9 | full link (depth 1) + valid delta | hand-off stops, no fence (backpressure, retried next `poll`) — negative control for G7 (`core/tests.rs:371`) | room → drains in order, once |
| G10 | 80 malformed upstream intents via `submit` path | `IntentRefused` (30), not a fence; pending cleared (`core/tests.rs:1213`) | valid submit sends (queued = 1) |
| G11 | `host_fault` split: `Closed` vs other | 50 vs 51 (`core/errors.rs:106`); every code's number/name/fatality pinned (`core/errors/tests.rs:11`) | n/a (table test) |
| G12 | every later `poll` repeats the fence (52/53/54 each) | same code until `close` (BR-13 for 52; `fail_fault` fence for 53/54, `core/mod.rs:774`) | `close` → `NotOpen`, reopen → `Ok` |

## Tests

Plain `cargo test`, no Godot, no clock, no sleep, no `#[should_panic]` (a panic anywhere is a failure). Every assertion names the case id and both byte strings (`{:02X?}`), T042b style (`tasks/T042b.md:1204`).

- **T042c1** (`tests/hostile_welcome.rs`): **HQ1 `welcome_headers`** (Q1 rows) · **HQ2 `welcome_bodies`** (Q2–Q4 + `Welcome::decode` precedence rows mirroring `tests/quic.rs:153`) · **HQ3 `epoch_is_opaque`** (Q5) · **HQ4 `pin_and_unknown_close`** (Q6–Q7) · **HQ5 `welcome_truncation`** (Q8) · **HQ6 `resume_answers`** (Q9) · **HQ7 `reader_close_codes`** (Q10–Q11 + drain-before-error) · **HQ8 `fin_mid_frame`** (Q12) · **HQ9 `alpn_and_datagrams`** (Q13–Q14). Controls as tabled; first three PRNG-free; no seeded-noise pass (the space is headers, not payloads).
- **T042c2** (`core/tests/hostile_server.rs`): **HG1 `fatal_codes_are_pinned`** (G11 + `is_fatal` is exactly 50..=55, `core/errors.rs:88`) · **HG2 `codec_faults_are_52`** (G1) · **HG3 `replica_faults_are_53`** (G2–G6) · **HG4 `transfer_is_54`** (G7/BR-8) · **HG5 `fence_repeats_until_close`** (G8/G12, all three codes) · **HG6 `backpressure_is_not_a_fence`** (G9) · **HG7 `upstream_refusals_stay_30`** (G10). Controls as tabled; view-revision and `Rc`-unchanged assertions on every 52/53 row.

## Definition of done

For each part, on its branch, all green (test-only subset of the crate DoDs; no engine job):

```
cargo fmt --all -- --check
cargo clippy -p crpg-net-quic --all-targets --locked -- -D warnings   # T042c1
cargo test -p crpg-net-quic --test hostile_welcome --locked           # T042c1
cargo clippy -p crpg-godot --all-targets --locked -- -D warnings      # T042c2
cargo test -p crpg-godot --lib --locked                               # T042c2
python tools/lint/deps.py
python tools/lint/determinism.py
python -m unittest discover -s tools/lint -p "test_*.py"
git diff --check
git diff --exit-code <base> -- Cargo.toml Cargo.lock crates/crpg-net-quic/Cargo.toml crates/crpg-net-quic/src crates/crpg-godot/Cargo.toml crates/crpg-godot/src
```

`git diff --name-only <base>` lists only that part's owned files; every Behaviour item has its named test. `<base>` is `master` at branch time (T042c1) or T042c1's merge (either order works; the files are disjoint).

**Mutant tables** (reviewer plants each in a scratch copy, runs the part's file, expects the named test to fail; a surviving mutant is a finding).

T042c1 (`--test hostile_welcome`):

| # | Mutant | Killed by |
|---|---|---|
| QA1 | welcome header check `!= 17` removed (`src/client.rs:1069`) | HQ1 |
| QA2 | `Welcome::decode_for` length check `!= 17` → `!= 18` (`src/handshake.rs:349`) | HQ2 |
| QA3 | version-equality check removed (`src/client.rs:1077`) | HQ2 (Q4 row) |
| QA4 | `invalid_welcome` closes with `FrameTooLarge` not 2 (`src/client.rs:1168`) | HQ1/HQ2 peer-code assertion |
| QA5 | `parse_answer_len` accepts 0 (`src/client.rs:1149`) | HQ6 |
| QA6 | resume byte-0 check `0x91` → accept `0x81` (`src/client.rs:1116`) | HQ6 |
| QA7 | `from_u64` maps 10 → `ProtocolViolation` (`src/close.rs:41`) | HQ4 (raw-code assertion) |
| QA8 | over-cap maps to 2 not 3 (`src/queue.rs:946`) | HQ7 |
| QA9 | `read_fail` maps FIN-mid-frame to `Lost` (`src/queue.rs:988`) | HQ8 |
| QA10 | `/2` upstream `0x91` check removed (`src/queue.rs:977`) | HQ7 |

T042c2 (`-p crpg-godot --lib hostile_server`):

| # | Mutant | Killed by |
|---|---|---|
| QB1 | v2 decode fault maps to 53 (`core/client.rs:471`) | HG2 |
| QB2 | v2 replica fault maps to 52 (`core/client.rs:475`) | HG3 |
| QB3 | `transfer_fault` maps Codec → 53 (`core/client_v4.rs:629`) | HG2 |
| QB4 | `Transfer` entry silently skipped (`core/authority.rs:64`) | HG4 |
| QB5 | fence removed: 52 returns without closing host | HG5 (repeat-`poll` row) |
| QB6 | `is_fatal` is `50..=54` (`core/errors.rs:88`) | HG1 |
| QB7 | `host_fault` maps `Closed` → 51 (`core/errors.rs:106`) | HG1 |
| QB8 | out-of-order receipt accepted (`core/client_v4/tests.rs:399` path) | HG3 |
| QB9 | duplicate-different-bytes accepted as harmless (`core/client_v4/tests.rs:1349` path) | HG3 |
| QB10 | retired-id re-entry accepted (`core/client/tests.rs:662` path) | HG3 |

## Out of scope

- The server's decoders (T042a) and every `crpg-net` decoder (T042b); receivers (pools, replicas, `MoveOutbox`) beyond the bridge's mapping.
- Host-level cases, log lines (T041/T040b), credentials/pins policy, certificate rotation (ADR-0025 item 5: rotation is a new invitation).
- Any decoder, close-code, cap, ALPN or version fix (S-1 analogue: the implementer adjusts no expectation to make a test pass; a defect becomes a question, not a fix).
- Movement lane-1/d resumed-session hostile payloads beyond Q9/Q14's framing rows; `/3` ALPN additions (need a new ALPN per ADR-0025).
- The Godot engine, `shell.rs`, GDScript, `apps/client`, smoke runs (BR-22 stays its own gate).

## What must not change

- Every file under `crates/crpg-net-quic/src/` and `crates/crpg-godot/src/`, byte for byte; every public item and `Display` text (`<VariantName> at quic/<area>`, `FRAME_UNDECODABLE`, …).
- Every existing test file and support module, byte for byte, passing.
- `Cargo.toml`, `Cargo.lock`, any crate manifest, `deny.toml`, workflows; every golden (none added or moved); every doc file except this contract and the manager's index edits below.
- No new dependency in any section (`AGENTS.md:52`; `crates/crpg-net-quic` keeps zero dev-dependencies; T042c2 uses only existing edges — `crpg-godot`'s row already allows every workspace edge, `tools/lint/deps.py:71`).

## Routing and size budget

- **T042c1** (~550 lines): one implementer run, within 80 turns. First (recommended) but not required.
- **T042c2** (~500 lines): one implementer run, in parallel with or after T042c1.
- Not S-set, so no two-keys writer. Review per part: a free first-pass review, then one reviewer runs the part's mutant table on a scratch copy; one fix round.
- Fits the idle-filler slot; no deadline: the trigger is player-hosted games (D65b, `tasks/BACKLOG.md:419`).

## Open questions for the user

1. **Split into T042c1 + T042c2 as above?** Recommendation: yes — one task = one crate, both test-only, no S-set, parallelisable.
2. **Harness: live-client-against-`RawServer` for T042c1, `LocalLink`+`poll` for T042c2, no engine run?** Recommendation: yes — copies `tests/channel.rs:2515` and `core/tests.rs:825`; keeps everything in plain `cargo test` on both targets with no CI change.
3. **Pin the deliberate behaviours (epoch opaqueness Q5, raw unknown close codes Q7, backpressure-is-not-a-fence G9) as rows a change must review?** Recommendation: yes — T042b's "Decoder observations" pattern; a change to any of them re-baselines by review, never silently.
4. **File the manager index edits (BACKLOG T042c → T042c1/T042c2; architecture-doc traps) as manager edits after merge, not in the parts?** Recommendation: yes — T042b's "Manager edits this contract implies" pattern; the parts stay test-only.

## Manager edits this contract implies (not made here)

- `docs/architecture/crpg-net-quic.md`: a "Hostile-server suite (T042c1)" section naming `tests/hostile_welcome.rs`, the `InvalidWelcome`/close-code-2 rule and the drain-before-error rule.
- `docs/architecture/crpg-godot.md`: a "Hostile-server suite (T042c2)" section naming `core/tests/hostile_server.rs`, the 52/53/54 split and the repeat-until-`close` rule; plus a dated trap in `crates/crpg-godot/AGENTS.md` ("a new client-side refusal is a new row here; never relax the fence").
- `tasks/BACKLOG.md`: the T042c row becomes two rows (T042c1, T042c2).
- `tasks/T042c-facts.md` and the two blind drafts stay off `master` unless the manager wants them.

## Agent log

- 2026-11-30 (UTC) · opencode-go/muse-spark-1.3-contributor + T042c draft · Blind draft B: split the hostile-server twin by crate (QUIC welcome/close, bridge 52/53/54), pinned live-client and LocalLink harnesses with the files each copies, tabled every required hostile case with its control, and added per-part mutant tables, all test-only with no S-set or CI change.
