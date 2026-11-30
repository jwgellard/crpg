# T042c2 mutant run

Base `0955e7a` (`task/T042c2-i1` tip), attempt 1 (`reviews/T042c2/` only; no
source, test or doc change). Contract: `tasks/T042c.md`, "Mutant tables" →
"T042c2" (MG1–MG7), the rows behind B10–B12 and tests HG1–HG3 in
`crates/crpg-godot/src/core/tests/hostile.rs`. A surviving mutant would be a
finding for the manager; the run does not fix tests or source.

Files: `run_mutants.py` (driver copied from `reviews/T166e/run_mutants.py`:
exact-text replacement, one anchor match required, CRLF-aware, original bytes
restored in `finally`, one JSON line per mutant, `[--check] [--baseline] [ids...]`,
fast/full split and survivor re-run), `results.jsonl` (7 records: edit,
fast/full status, failing tests, named-killer flag), `run.log`.

Commands, `CARGO_INCREMENTAL=0`, 900 s timeout per mutant:
- fast: `cargo test -p crpg-godot --locked -j 2 --no-fail-fast --lib hostile`
- full: `cargo test -p crpg-godot --locked -j 2 --no-fail-fast`

Baseline on the unmutated tree: fast pass, full pass (`run.log`). All anchors
pass `--check`; no `anchor-error` row. Every row was killed by the fast
command, so no survivor needed the full-command re-run. No kill was by a test
other than the table's named killer.

**Result: 7 killed / 7.** No survivors, so no equivalence question.

## Table

| id | item | exact edit | result | killed by |
|---|---|---|---|---|
| MG1 | B10 | `core/client.rs`, in the `apply_delta` `map_err`: `code: BridgeCode::ReplicaRejected,` → `code: BridgeCode::FrameUndecodable,` | killed | HG1 (named) |
| MG2 | B10 | `core/mod.rs`, `fail_fault`: the `last_error` if/else → `self.last_error = fault.code.name().to_string();` | killed | HG1 (named) |
| MG3 | B10 | `core/errors.rs`, `is_fatal`: `(50..=55).contains(&self.as_i64())` → `(50..=52).contains(&self.as_i64()) \|\| (54..=55).contains(&self.as_i64())` | killed | HG1 (named) |
| MG4 | B11 | `core/client_v4.rs`, `step`: `bytes.first() == Some(&TRANSFER_VERSION_V3)` → `bytes.first() == Some(&0x00)` | killed | HG2 (named) |
| MG5 | B11 | `core/client_v4.rs`, `transfer_fault`'s `other` arm: `code: BridgeCode::ReplicaRejected,` → `code: BridgeCode::FrameUndecodable,` | killed | HG2 (named) |
| MG6 | B12 | `core/authority.rs`, `hand_off`: `format!("transfer entry {}", entry.ordinal)` → `format!("transfer entry {}", entry.ordinal + 1)` | killed | HG3 (named) |
| MG7 | B12 | `core/authority.rs`, `hand_off`'s `DeliveryKind::Transfer` arm: `let _ = link.send(&entry.bytes);` before the `return Err(Fault {` | killed | HG3 (named) |

## Runs and corrections

The driver's first MG6 anchor replaced `entry.ordinal}` with
`entry.ordinal + 1}`, which does not occur in the line: the replacement was a
no-op, so MG6 "survived" a mutant that was never applied. The first MG7 anchor
inserted the send after `return Err(Fault {`, inside the struct literal, so it
was a compile error. Both anchors were rewritten (MG7 now compiles and sends
before the return), the driver now refuses a no-op edit as `anchor-error`, and
both rows were re-run; the two stale lines are annotated in `run.log` and are
not results. `results.jsonl` holds the final records only.

## Agent log

- 2026-11-30 (UTC) · opencode-go/deepseek-v4.1-flash + T042c2 mutant run · Ran the contract's fixed MG1–MG7 table mechanically against the unmutated `0955e7a` tree; all 7 were killed by their named HG test, so the table yields no survivor finding.
