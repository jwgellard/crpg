# T166e mutant run

Branch `task/T166e-i1` at `0d70b5b`, attempt 1. Mutated: the new and changed non-test source lines of
`git diff a9d2541 HEAD -- crates/crpg-server/src` (`host.rs`: `approach_intents`, `turn_approach`, the E-3 class
and follow-through in `admit`). Contract: `tasks/T166.md` (Reading 8, E-1 to E-4, Errors, AT1 to AT5).
T166b's real-time code is not mutated.

Files: `run_mutants.py` (driver, exact-text replacement, CRLF-aware, restores bytes in `finally`),
`results.jsonl` (one record per mutant: edit, fast/full status, failing tests), `run.log`.

Commands, `CARGO_INCREMENTAL=0`, 900 s timeout:
- fast: `cargo test -p crpg-server --locked -j 2 --no-fail-fast --lib --test host_approach_tb`
- full: `cargo test -p crpg-server --locked -j 2 --no-fail-fast`

Baseline: both pass on the unmutated tree (`run.log`, top). Every fast survivor was re-run on the full command.
No `compile-error` or `anchor-error` rows. M04's full run hit the `host_quic` flake once and was re-run; M25
is the only row the fast command did not kill. M26's first run printed `killed []` (a non-zero cargo exit with
no failing test name, not reproduced); it was re-run once with the full log kept and survived, and that
record is the one in `results.jsonl`. The run log shows both lines.

**Result: 22 killed / 34.** 12 survivors: 4 equivalent (M04, M05, M26, M31) and 8 test gaps on contract items
(M08, M09, M10, M11, M12, M18, M19, M34), none a source defect. M25 is killed only by T166b's
tests, so T166e's own file does not reach it.

## Table

| id | item | edit | result | killed by |
|---|---|---|---|---|
| M01 | E-1 | `approach_intents`: `Closed` check removed | killed | at1 |
| M02 | E-1 | unknown peer reports `Closed` | killed | at1 |
| M03 | E-1 | v4 gate dropped | killed | at1 |
| M04 | E-1 | nav gate dropped | **survived** (equivalent) | |
| M05 | E-1 | turn-based mode gate removed | **survived** (equivalent) | |
| M06 | E-1 | control gate removed | killed | at1, at2, at4 |
| M07 | E-1 | replica id from the v1/v2 map, not the v3 view | killed | at1 |
| M08 | E-1 | grant `present` test dropped | **survived** (gap) | |
| M09 | E-1 | grant `action_actor` test dropped | **survived** (gap) | |
| M10 | E-1 | ability list not sorted | **survived** (gap) | |
| M11 | E-1 | ability list not deduplicated | **survived** (gap) | |
| M12 | E-1 | target list not sorted | **survived** (gap, probably equivalent) | |
| M13 | E-1 | abilities walked descending | killed | at1 |
| M14 | E-1 | targets walked descending | killed | at1 |
| M15 | E-1 | loops transposed (target outer) | killed | at1 |
| M16 | E-1/2 | `turn_approach` test flipped | killed | at1, at3 |
| M17 | E-1/2 | `turn_approach` test removed | killed | at1, at3 |
| M18 | E-1 | `legal_body` miss `continue` to `break` | **survived** (gap) | |
| M19 | E-1 | bound `==` to `>` | **survived** (gap, cannot be reached cheaply) | |
| M20 | E-2 | `approachable` test removed | killed | at1, at4 |
| M21 | E-2 | mesh passed as `None` | killed | at1-at3, at5 |
| M22 | E-2 | destination replaced by the origin | killed | at2, at3, at5 |
| M23 | E-2 | actor and target swapped in `approach_destination` | killed | at1-at3, at5 |
| M24 | E-3 | class ignores v4 | killed | at4 |
| M25 | E-3 | class ignores the mode | killed by `host_approach_rt` (`ar*`) only; fast command: survived | ar2, ar3, ar4.. (T166b file) |
| M26 | E-3 | class ignores the mesh test | **survived** (equivalent) | |
| M27 | E-3 | `turn_based` reads RealTime | killed | at2, at3, at5 |
| M28 | E-3 | intent not rewritten to the move | killed | at2, at3, at5 |
| M29 | E-3 | intent rewritten to a move to the origin | killed | at2, at3, at5 |
| M30 | E-3 | follow-through strike never recorded | killed | at2, at5 |
| M31 | E-3 | follow-through legality test dropped | **survived** (equivalent) | |
| M32 | E-3 | follow-through legality test flipped | killed | at2, at5 |
| M33 | E-3 | follow-through `host_action` call removed | killed | at2, at5 |
| M34 | E-3 | follow-through `approaches.remove` removed | **survived** (gap) | |

Test names are `host_approach_tb`'s `atN_*`; the full lists are in `results.jsonl`.

## Survivors

- **M04, M26** (E-1, E-3; equivalent). The edit drops the `self.nav.is_none()` test. `turn_approach` passes the mesh
  to `crpg_ai::approach_destination`, which returns `None` for no mesh (`mvp.rs:224`), so the same refusal follows.
  The explicit tests are redundant in effect.
- **M05** (E-1; equivalent). `if combat.mode != EncounterMode::TurnBased` becomes `if false`. A real-time
  encounter has `active == None` (`combat.rs:2563`), so the next gate returns `Ok(vec![])`.
- **M31** (E-3; equivalent in effect). `if validate_action(..).is_ok()` becomes `if true`.
  `host_action` validates first and refuses with nothing recorded (`host.rs:4915`), which AT3 shows. The
  guard is redundant.
- **M08, M09** (E-1; gap). Dropping `grant.present` or `grant.action_actor` from the head's grant test. No AT1 case
  gives the head a grant that lacks either flag. Contract E-1 names the gate; AT1 does not list it.
- **M10, M11** (E-1; gap). The "ascending ULID, deduplicated" abilities. `at()`'s definition lists `jv, jw, jx`
  already ascending and without duplicates, so AT1 (a) cannot see a missing sort or dedup.
- **M12** (E-1; gap, probably equivalent). `targets.sort_unstable()` removed. `at()` already yields B before C and
  `combatants()` is a component store, probably in id order. The "ascending `EntityId`" clause has no test that
  could fail.
- **M18** (E-1; gap). `legal_body` returning `None` (target grant absent or not `action_target`) ends the target
  loop instead of skipping one. AT1 (a) to (h) never withhold a target's grant.
- **M19** (E-1; gap, cannot be reached cheaply). `==` to `>` lets the list reach `MAX_LEGAL_ACTIONS + 1` before
  the `Invariant("approach options exceed their bound")` error. No test builds 4096 options.
- **M34** (E-3; gap). The entry removal that follows the strike. Contract E-3 says it is explicit because the
  rewritten intent is a `Move` and B-4 (a) does not touch it. No test seeds a real-time approach entry, then
  switches to turn-based and declares. AT2 to AT5 never have an entry at that point, so the removal is unobserved.

## Contract items no test or mutant reaches

- E-1 `Invariant` bound error (M19 and its message).
- E-3 entry removal (M34).
- E-1 grant gates, ability sort and dedup, `legal_body` filtering (M08 to M12, M18).
- E-3 C-2 refusal codes (an `EndTurn`, `plan_route` or `validate_move` failure after `Some`): the contract
  calls these unreachable, so no mutant row targets them.
- E-3 "class ignores the mode" (M25) is a T166e contract item whose only test is T166b's `ar*` file. AT4 has no
  real-time declare case.

## Assertions against the contract

AT1 (a) to (h), AT2, AT3, AT4 (i) to (vi) and AT5 assert the contract's literal values: the six ability-major
entries, the three `n(3)` entries, `Applied` receipts, `executions() == 1`, one `Moved` with `[m(1,1), D]`, one
host record whose first event is A's `ActionResolved` on C, `moved(1, ..)` in P's delivery, `OutOfRange` and
`OutOfTurn` with an unchanged state. AT3 adds `awaiting_orders() == [A]`, which is not in the contract and does
not contradict it. No assertion disagrees with the contract.

## Verdict

**fix** (tests only). No source defect found and 12 of 34 survive. 4 are equivalent. The other 8 are
unreached contract items; M25 is also reached only by T166b's file. Added test cases wanted:

1. AT1: a head grant without `present`, then one without `action_actor` (M08, M09).
2. AT1: an ability list that is out of ULID order with a duplicate (M10, M11), if the fixture allows one.
3. AT1: a target whose `action_target` grant is withheld, between two kept targets (M18).
4. AT4: a real-time declare that is out of reach must not take the turn-based class (M25).
5. A test for entry removal (M34).
6. M12 and M19 are acceptable to leave: M12 is probably equivalent and M19 needs 4096 options.

## Agent log
- 2026-11-30 (UTC) · claude-code/sonnet-5.5 + T166e mutant run · Recorded the 34-row mutant table, survivors and verdict for T166e's turn-based host code so the manager can decide on test additions before the PR.
