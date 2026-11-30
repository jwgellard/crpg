# T042c1 mutant run

Base commit `a7e18c1` (tip of `task/T042c1-fa`). Date 2026-11-30 (UTC).
Contract: `tasks/T042c.md`, T042c1 Behaviour HW1–HW8 and its mutant table
MW1–MW14. Driver: `run_mutants.py`. Raw output: `run.log`, `results.jsonl`.

Commands per mutant (one at a time, `CARGO_INCREMENTAL=0`, 900 s timeout):

```
fast: cargo test -p crpg-net-quic --locked -j 2 --no-fail-fast --test hostile_welcome
full: cargo test -p crpg-net-quic --locked -j 2 --no-fail-fast
```

Baseline of the unmutated tree: fast pass (1 result line), full pass (9
result lines). Every row was applied by exact-text replacement; `--check`
reported `anchor-ok` for all 14 before any cargo run. Original bytes were
restored in `finally`; `git status --short crates` and `git diff -- crates`
are empty after the run.

## Results

`old` is the exact anchored text, `new` its replacement. Each edit is made
once in the named file.

| # | Exact edit (old → new) | Result | Failed test | Named killer? |
|---|---|---|---|---|
| MW1 | `client.rs`: `if usize::try_from(u32::from_be_bytes(header)).ok() != Some(WELCOME_BYTES) {` → `if false {` | killed | `welcome_header_must_be_17` (HW2) | yes |
| MW2 | `client.rs`: `if welcome.wire_version != wire_version {` → `if false {` | killed | `welcome_body_refusals` (HW3) | yes |
| MW3 | `handshake.rs`: `check_wire_version(movement, bytes[0])?;` → `let _ = movement;` | killed | `public_welcome_decode_is_the_non_movement_rule` (HW1) | **no**, see below |
| MW4 | `handshake.rs`: `version == MOVEMENT_WIRE_VERSION` → `version == MOVEMENT_WIRE_VERSION \|\| version == protocol::PROTOCOL_VERSION \|\| version == protocol_v2::PROTOCOL_VERSION` | killed | `m3_movement_hello_and_welcome`, `r3_endpoint_kinds_and_early_refusals` (full suite) | **no**, and it survived the fast suite |
| MW5 | `client.rs`, in `invalid_welcome`: `CloseCode::ProtocolViolation` → `CloseCode::Normal` | killed | `welcome_body_refusals`, `welcome_header_must_be_17`, `movement_welcome_needs_version_4` | yes (HW2/HW3; HW4 extra) |
| MW6 | `client.rs`: `Err(_) => Err(invalid_welcome(connection)),` → `Err(_) => Err(ConnectError::Lost(CloseReason::Reset)),` | killed | `welcome_body_refusals` (HW3) | yes |
| MW7 | `client.rs`, `lost_error`: `ApplicationClosed(close) => Refused { code }` → `ApplicationClosed(close) if code <= 9 => Refused { code }`, `ApplicationClosed(_) => Lost(Transport)` | killed | `unknown_close_codes_stay_raw` (HW5) | yes |
| MW8 | `queue.rs`, `reason_from`: `ApplicationClosed(close) => Peer { code }` → `ApplicationClosed(close) if code <= 9 => Peer { code }`, `ApplicationClosed(_) => Transport` | killed | `unknown_close_codes_stay_raw` (HW5) | yes |
| MW9 | `tls.rs`: `if intermediates.is_empty() && pinned {` → `if pinned {` | killed | `certificate_chain_is_refused` (HW6) | yes |
| MW10 | `queue.rs`: `FinishedEarly(_) \| ReadError::Reset(_)` → `FinishedEarly(_)` (Reset then falls to `ReadError(_) => Lost`) | killed | `reset_mid_frame_is_a_violation` (HW7) | yes |
| MW11 | `queue.rs`: remove `if datagram.is_empty() { local_close(..., ProtocolViolation); break; }` | killed | `datagram_envelope_refusals` (HW8) | yes |
| MW12 | `queue.rs`: `if datagram.len() > MAX_DATAGRAM_BYTES {` → `>=` | killed | `datagram_envelope_refusals` (HW8) | yes |
| MW13 | `queue.rs`, oversize arm: `CloseCode::FrameTooLarge` → `CloseCode::ProtocolViolation` | killed | `datagram_envelope_refusals` (HW8) | yes |
| MW14 | `handshake.rs`: public `Welcome::decode`: `decode_for(bytes, false)` → `decode_for(bytes, true)` | killed | `public_welcome_decode_is_the_non_movement_rule` (HW1) | yes |

Kills: 14/14. No compile-error rows, no timeouts, no T147-flake reruns.

## Survivors and findings

No row survived the full protocol. Two rows contradict the table's named
killer, and one of them was a survivor of the part's own suite:

- **MW4 survived `cargo test --test hostile_welcome`.** HW4's M1/M2 rows still
  see `InvalidWelcome` because the client's separate `welcome.wire_version !=
  wire_version` check rejects 1 and 2 against the hello's 4; the permissive
  `wire_version_ok` movement branch is therefore invisible to HW4. The full
  suite kills it in the movement tests, where a raw `/3` hello naming 1 or 2
  is accepted instead of refused (close 6), so the mutant is not equivalent —
  T042c1's own test command simply cannot see it. The table's "Killed by HW4
  (M1, M2)" is not true as written.
- **MW3 is killed by HW1, not by the named HW3/HW4.** W3/W4 are still refused
  by the same version-equality check; D1 (`Welcome::decode([4] ++ E1)`) is the
  only test that observes the missing `check_wire_version`.

Neither is an equivalent mutant: MW4 changes `/3` server-side version
acceptance and MW3 changes the public decode of version 4. Both are
test-coverage/table findings for the manager, not source defects.

## Verdict

**fix** — all 14 rows are killed, but MW4 survives the contract's T042c1 test
command and the table names HW4 as its killer; HW4 must gain a row that
observes the movement version rule directly (or the table must name a test in
`hostile_welcome.rs` that does), and MW3's named killer should be HW1.

## Agent log

- 2026-11-30 (UTC) · opencode-go/deepseek-v4.1-flash + T042c1 mutant run · Ran the fixed MW1–MW14 table mechanically at `a7e18c1`, recorded every exact edit and failing test, and flagged MW4 as surviving the part's own suite because HW4 cannot observe it behind the version-equality check.
