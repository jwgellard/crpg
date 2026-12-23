# crpg-game — agent contract

Read the root rules and [T193](../../tasks/T193.md) (the part you were given),
then [ADR-0039](../../docs/adr/0039-crpg-range-and-scope.md) A3.1–A3.8.
Architecture: [crpg-game](../../docs/architecture/crpg-game.md). This file
holds only how-to-work rules.

## Definition of done for any change

```
cargo fmt --all
cargo clippy -p crpg-game --all-targets -- -D warnings
cargo test -p crpg-game
python tools/lint/deps.py
python tools/lint/determinism.py
python -m unittest discover -s tools/lint -p "test_*.py"
```

## Rules and traps

- **No I/O.** No `std::fs`, `std::net` or `std::process` (nor `std::io`,
  `File::`, `TcpStream`, `env::var`); `tests/source_guard.rs` fails on them in
  `src/`. The walker is `crpg-persist`'s: callers pass bytes in.
- **No `HashMap`/`HashSet`** (use `BTreeMap`/`BTreeSet`) and **no `f64`**;
  `f32` is for spatial values only. The determinism lint scans the crate and
  fails if it is missing.
- **No dev edge on `crpg-testkit`.** `crpg-testkit` depends on `crpg-server`,
  which depends on this crate; cross-layer tests live in `crpg-testkit`. Own
  tests use the crate's own fixtures.
- **No new dependency**, and never beyond the row in `tools/lint/deps.py`.
  The manifest edges are `crpg-core`, `crpg-data`, `crpg-sim`, `crpg-script`.
- **Never re-implement a `crpg-data` validation rule: call it.** `compile`
  refuses what `crpg_data::validate` and `validate_runnable` refuse; a copy
  of a rule here will drift from the original.
- **The definition has no mutator.** It is built once by `compile` and is
  immutable: no `&mut self` method, no public field that can be reassigned
  after construction.
- **The digest framing is durable once F0l saves it.** Changing what the
  authoritative-content digest covers or how it is framed invalidates saves;
  it needs a version bump and a reviewed re-baseline.
- **Re-exports are the callers' contract.** Removing or renaming one in
  `src/lib.rs` breaks `tests/reexports.rs` and every caller without a
  `crpg-data` edge.

## Agent log

- 2026-12-23 (UTC) · claude-code/sonnet-5.5 (implementer) + T193a · Opened the file with the gate list and the no-I/O, determinism, no-testkit-edge, no-new-dependency, call-don't-copy, immutable-definition and durable-digest rules for the crate.
