# T043a mutant run (`crpg-server` rate/queue policy, MR1–MR7)

Run of the fixed mutant table in `tasks/T043.md` §"Mutant table" against
`9611e59` (T043a-i1 tip). The driver is `run_mutants.py`, a copy of
`reviews/T166e/run_mutants.py`: exact-text replacement (CRLF-aware,
`anchor-error` unless the anchor occurs exactly once), original bytes restored
in a `finally`, one JSON line per row in `results.jsonl`, `[--check] [ids...]`,
fast/full split with the full re-run reserved for survivors.

## Commands and baseline

- Fast: `cargo test -p crpg-server --locked -j 2 --no-fail-fast --test host_rate_policy --test host_quic_move`
- Full: `cargo test -p crpg-server --locked -j 2 --no-fail-fast`
- `CARGO_INCREMENTAL=0`, 900 s timeout per cargo run, one cargo command at a time.
- `--check`: all seven anchors `anchor-ok` before any run.
- Baseline on the unmutated tree: **fast pass** (2 result lines) and **full
  pass** (45 result lines). Both green, so the runs below start from a healthy
  tree.

Every mutant was killed by the fast command, so no row reached the full
command and no survivor re-run or T147 flake re-run was needed.

## Results

| # | Mutant (exact edit) | Named killer | Result | Tests that failed |
|---|---|---|---|---|
| MR1 | `host.rs` `intent_frames: TokenBucket::new(..)`: second argument `u64::from(self.rates.frames_per_sec)` → `u64::from(self.rates.burst_frames)` | RP1 `lane0_frames_refill_at_40_per_second` | **killed** | `lane0_frames_refill_at_40_per_second` (named) |
| MR2 | `host.rs` `intent_bytes: TokenBucket::new(..)`: second argument `u64::from(self.rates.bytes_per_sec)` → `u64::from(self.rates.burst_bytes)` | RP2 `lane0_bytes_refill_at_64_kib_per_second` | **killed** | `lane0_bytes_refill_at_64_kib_per_second` (named) |
| MR3 | `host.rs` `ingest` room clause: delete `\|\| session.ingress_bytes + bytes.len() > caps.per_peer_bytes` | RP3 `lane0_byte_room_refuses_before_frame_room` | **killed** | `lane0_byte_room_refuses_before_frame_room` (named) |
| MR4 | `host.rs` same clause: `>` → `>=` in `session.ingress_bytes + bytes.len() > caps.per_peer_bytes` | RP3 `lane0_byte_room_refuses_before_frame_room` | **killed** | `lane0_byte_room_refuses_before_frame_room` (named) |
| MR5 | `host.rs` `ingest`: move the `bytes.len() > MAX_INTENT_FRAME_BYTES` block after the `let caps = self.ingress_caps;` room block | RP4 `lane0_size_cap_precedes_queue_room` | **killed** | `lane0_size_cap_precedes_queue_room` (named) |
| MR6 | `quic.rs` lane-1 disposition: add `\| MoveAdmission::Refused { code: CodeV3::RateLimited, .. }` to the `Disposition::Hold` arm beside `QueueFull` | `q12_rate_limited_moves_are_dropped_not_held` | **killed** | `q12_rate_limited_moves_are_dropped_not_held` (named) |
| MR7 | `quic.rs` lane-1 generic `MoveAdmission::Refused { .. }` arm: `Disposition::Continue` → `self.fence(conn, FenceCause::EpochClosed, Some(report)); Disposition::Stop` | `q12_rate_limited_moves_are_dropped_not_held` | **killed** | `q12_rate_limited_moves_are_dropped_not_held` (named), plus `q6_refusals_dropped_or_fenced`, `q6_stale_then_valid_same_pump`, `q6_seq_conflict_then_unauthenticated`, `q5_drain_bound_is_per_connection` |

### Kill notes

- MR1–MR6: killed only by the table's named test, on the first (fast) run.
- MR7: the named test fails and so do four other `host_quic_move` tests. That
  is expected collateral, not a different killer: the row's edit rewrites the
  generic `Refused` arm, which every terminal lane-1 refusal reaches, so the Q6
  and Q5 cases that pin "dropped, not fenced" fail with it. The named test is
  among the failures, so the row is killed as specified.
- No `compile-error` row; each mutant compiled on the first attempt.

## Survivors

None. All seven rows were killed, so there is no survivor to classify as
equivalent or not.

## Verdict

**All 7 of 7 mutants killed by their named tests; no survivors.** The gap
tests RP1–RP4 and `q12` are load-bearing for the five behaviours the contract
names (L2, L4, L10 lane 0, P1's size-before-room, P9). `git status --short
crates` and `git diff -- crates` are empty after the run: the tree is
byte-identical to `9611e59`. Ready for PR.

## Agent log

- 2026-11-30 (UTC) · opencode-go/deepseek-v4.1-flash + T043a mutant run · Ran the contract's fixed MR1–MR7 table mechanically against `9611e59`; all seven mutants were killed by their named tests and the source tree was restored byte-identical, so the record shows the T043a gap tests are load-bearing with no survivors to escalate.
