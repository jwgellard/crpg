# T165a mutant run

Branch `task/T165a-i1` at `14d5bf5`, attempt 1. Mutated: the new and changed non-test source lines of
`git diff b636af1 14d5bf5 -- crates/crpg-server/src` (`host.rs`, `host/ai.rs`). Contract: `tasks/T165.md`
(S-1..S-5, RF1..RF7).

Files: `run_mutants.py` (driver, exact-text replacement, CRLF-aware, restores bytes in `finally`),
`results.jsonl` (one record per mutant: edit, fast/full status, failing tests), `run.log`.

Commands, `CARGO_INCREMENTAL=0`, 900 s timeout:
- fast: `cargo test -p crpg-server --locked -j 2 --no-fail-fast --test host_rt_fight --test host_engage --lib`
- full: `cargo test -p crpg-server --locked -j 2 --no-fail-fast`

Baseline: both pass on the unmutated tree (`run.log`, top). Every fast survivor was re-run on the full
command and survived there too; no row hit the `host_quic` flake, so no rerun was needed. No
`compile-error` or `anchor-error` rows. The table has 40 rows, not 20-30: the brief names each
`ai_due` condition and each `legal_orders` filter, which needs about 35.

**Result: 27 killed / 40.** 13 survivors: 8 are test gaps on contract items, 3 are equivalent or
probably so, and 2 are contract items no test can reach cheaply (M38, M39).

## Table

| id | S-n | edit | result | killed by |
|---|---|---|---|---|
| M01 | S-1 | `single_player()` `fight_mode` TurnBased to RealTime | killed | rf7 |
| M02 | S-1 | `multiplayer()` `fight_mode` TurnBased to RealTime | killed | rf1, rf7, sd1 |
| M03 | S-1/2 | `advance` TurnBased arm makes no request | killed | rf1, rf2, sd1 |
| M04 | S-1/2 | `advance` arms swapped | killed | rf1-rf4, sd1 |
| M05 | S-2 | RealTime arm no longer latches | killed | rf2, rf3, rf4 |
| M06 | S-2 | TurnBased arm also latches `engaged` | killed | rf1 |
| M07 | S-2 | RealTime arm also requests TurnBased | killed | rf2, rf3, rf4 |
| M08 | S-2 | latch also set whenever `fight_mode == RealTime` (not only when `engagement_due`) | killed | rf2, rf3, rf4 |
| M09 | S-2 | `tick()` latches when `engagement_due` | killed | rf3 |
| M10 | S-2 | paused branch of `advance` latches when `engagement_due` | **survived** | |
| M11 | S-2 | `engaged` starts `true` | killed | rf1-rf4 |
| M12 | S-2 | latch cleared when `engagement_due` is false (`else { self.engaged = false }`) | **survived** | |
| M13 | S-3 | `drive_ai` gate removed (`if false`) | killed | rf4 |
| M14 | S-3 | gate ignores "no trigger" (`is_empty` not negated) | killed | rf4 |
| M15 | S-3 | gate `!self.engaged` to `self.engaged` | killed | rf4 |
| M16 | S-4 | `ai_due` closed check removed | killed | rf5 |
| M17 | S-4 | turn-based `ai_due` ignores `actors` | killed | rf5 |
| M18 | S-4 | `ai_due` cap `>=` to `>` | **survived** | |
| M19 | S-4 | `ai_due` cap check removed | **survived** | |
| M20 | S-4 | `ai_due` `fight_is_live` removed | killed | rf5 |
| M21 | S-4 | `ai_due` engage/engaged gate removed | killed | rf4 |
| M22 | S-4 | `ai_due` gate is `!self.engaged` alone (ignores "no trigger") | killed | rf4, rf5 |
| M23 | S-4 | timeline key `<=` to `<` | killed | rf4, rf5 |
| M24 | S-4 | timeline key test removed | killed | rf5 |
| M25 | S-4 | `actors` filter removed | killed | rf5 |
| M26 | S-4 | dead-combatant filter in `ai_due` removed | **survived** | |
| M27 | S-5 | `legal_orders` closed check removed | killed | rf6 |
| M28 | S-5 | real-time mode check removed | killed | rf6 |
| M29 | S-5 | `legal_orders` cap `>=` to `>` | **survived** | |
| M30 | S-5 | `legal_orders` `fight_is_live` removed | **survived** | |
| M31 | S-5 | v1/v2 `net_of` yields `None` | killed | rf6 |
| M32 | S-5 | v3 session reads the v1/v2 map instead of `view.net_id` | **survived** | |
| M33 | S-5 | dead-combatant filter in `legal_orders` removed | **survived** | |
| M34 | S-5 | grant `present` test dropped | **survived** | |
| M35 | S-5 | grant `action_actor` test dropped | killed | rf6 |
| M36 | S-5 | ineligible actor `continue` to `break` | killed | rf6 |
| M37 | S-5 | actor without a replica id `continue` to `break` | **survived** | |
| M38 | S-5 | `LegalActionsError::Actor` returns `Ok(vec![])` instead of skipping | **survived** | |
| M39 | S-5 | `TooManyOptions` swallowed instead of `Err(Invariant)` | **survived** | |
| M40 | S-5 | control set walked in descending order | killed | rf6 |

The exact old/new text of every row is in `results.jsonl` (`edits`).

## Survivors

Each is re-run on the full command and survives there. "Gap" means a non-equivalent mutant: the
contract item is not tested.

- **M10 (S-2, gap).** In the paused branch of `advance`, before the `ticked: false` return:
  `if crpg_sim::engagement_due(world) && self.settings.fight_mode == RealTime { self.engaged = true; }`.
  S-2 says a paused `advance` "sets nothing". RF3(a) pauses after tick 1, when A is still 3 m from C,
  so `engagement_due` is false at the paused `advance` and the mutant is not reached. A test that
  makes the meeting happen with a bare `host.tick()` (as RF3(b) does), then `pause`, then `advance`,
  asserting `!engaged()`, kills it.
- **M12 (S-2, gap).** `else { self.engaged = false; }` after the `if engagement_due` block.
  "Nothing clears it" has no test. RF2 holds `engaged()` over ticks 3..12, but `engagement_due` stays
  true throughout, and in the control the `advance` that requests TurnBased reads the latch in the
  same call. Needed: a latched host, then a state where `engagement_due` is false (a side wiped out,
  so `fight_is_live` fails, or a pending mode switch), one more `advance`, and `engaged()` still true.
- **M18 and M19 (S-4, gap).** `ai_due` cap: `clock.elapsed > RT_CLOCK_MAX` (M18); the cap check
  removed (M19). S-4 names `elapsed < RT_CLOCK_MAX`; no test calls `ai_due` at `elapsed ==
  RT_CLOCK_MAX`. `host_ai_contract.rs` a06/a07 test the same boundary for `drive_ai` only (it
  builds the clock with `ai3rt_elapsed_value`).
- **M29 (S-5, gap).** The same `>=` to `>` in `legal_orders`; no test at the cap.
- **M32 (S-5, gap).** v3 sessions read `session.map` instead of `v3.view.net_id(key_of(..))`. Every
  RF6 peer comes from `bind_peer`, a v1/v2 session, so the `Some(v3)` arm is never executed by any
  test in the crate. S-5's "replica id mapping (`net_of`, as `legal_intents`)" is covered for the
  v1/v2 arm only.
- **M34 (S-5, gap, probably unobservable).** `grant.present` dropped from the eligibility test.
  RF6(c) varies only `action_actor`. A grant with `present: false` and `action_actor: true` is
  untested. It may be masked by the `net_of` guard (a not-present grant mints no replica id at bind),
  but nothing in the tests shows that.
- **M37 (S-5, gap).** `continue` to `break` when the entity has no replica id. No RF6 case puts a
  control entity with no replica id (for example no grant) ahead of one that has one.
- **M38 (S-5, gap).** `Err(LegalActionsError::Actor(_))` returns `Ok(vec![])` instead of skipping.
  The branch is unreached: the live filter runs first, and the only way to get `Actor` for a live
  combatant is a state RF6 never builds.
- **M39 (S-5, gap).** `TooManyOptions` swallowed instead of `Err(Invariant("legal options exceed
  their bound"))`. Reaching it needs more than `MAX_LEGAL_ACTIONS` (4096) options, so no test builds
  it. The bullet is untested. It could be tested through a small seam or accepted as unreachable.
- **M26 (S-4, probably equivalent).** `ai_due`'s dead-combatant filter. The sim removes a dying
  entity from the timeline (`combat.rs:4003, 4047, 4758, 4821`), so a dead entity with a key at or below
  `elapsed` is not a reachable state. RF5(d) kills C and gets `false`, but via `fight_is_live`, not
  this filter. Not proven; no test discriminates.
- **M30 (S-5, probably equivalent).** `legal_orders`' `fight_is_live` check. `validate_action`
  never calls `fight_is_live` (only `engagement_due` does), so RF6(f) returns `Ok(vec![])` anyway:
  with one side left there is no opposed living target, and `Stop` maps to nothing. The contract
  lists "listing after the fight" among the mutants RF6 kills. It does not kill this one. The
  check does no observable work on the faction fixture.
- **M33 (S-5, probably equivalent).** `legal_orders`' dead filter. A dead entity's `legal_actions`
  returns `Err(Actor(_))` (the closing `Stop` fails validation), and the `Actor` arm then skips it, so
  the two guards cover each other. M33 and M38 cannot be told apart by any current test.

## Contract items no test reaches

- S-2: "A paused `advance` ... sets nothing" for the case where `engagement_due` already holds
  (M10), and "Nothing clears it" (M12).
- S-4 and S-5: the `RT_CLOCK_MAX` boundary in `ai_due` and `legal_orders` (M18, M19, M29).
- S-5: the v3 replica-id arm (M32); the `present` half of the grant test (M34); a control entity
  without a replica id (M37); the `Actor` skip (M38); the `TooManyOptions` error (M39).

## Test assertions against the contract

Every assertion read and killed above matches the contract value. Two RF cases do not discriminate
what the contract says they do: RF3(a) (cannot see "latching while paused", M10) and RF6(f) (cannot
see "listing after the fight", M30; the result is correct but the guard is unobservable there).

## Fix round A

Branch `task/T165a-i1`, tests only: `rf3b`, `rf2b`, `rf5b`, `rf6b`–`rf6e` in
`crates/crpg-server/tests/host_rt_fight.rs`. `git diff -- crates/crpg-server/src`
is empty; no source line changed. The driver re-ran the eight named mutants on
the same fast and full commands (`results.jsonl`, `run.log`).

| id | new test | outcome |
|---|---|---|
| M10 | `rf3b_paused_advance_at_the_meeting_sets_nothing` | killed |
| M12 | `rf2b_engaged_latch_is_never_cleared` | killed |
| M18 | `rf5b_ai_due_stops_at_the_clock_cap` | killed |
| M19 | `rf5b_ai_due_stops_at_the_clock_cap` | killed |
| M29 | `rf6b_legal_orders_stops_at_the_clock_cap` | killed |
| M32 | `rf6c_v3_session_lists_its_own_replica_ids` | killed |
| M34 | `rf6d_present_grant_is_required` | **survived** (equivalent) |
| M37 | `rf6e_actor_without_replica_id_does_not_end_the_list` | killed |

**M34 is equivalent, not a test gap.** Both mint paths require `present`: the
v1/v2 `plan_map` skips a not-present grant, and the v3 `read_world`/`InterestView`
does the same, so a `present: false` grant never yields a replica id.
`legal_orders` reads `net_of` before the eligibility test, so dropping `present`
from that test cannot change a result: the entity is already skipped. The new
`rf6d` still pins the contract end to end (B is controlled and `action_actor`,
is not listed) and would catch a future mint path that gave a not-present entity
an id. The first driver run of M34's full command exited non-zero with no
failing test (a transient, no `FAILED` line); the re-run completed
`fast: survived, full: survived`, which is the outcome recorded.

## Verdict

**fix.** The source matches S-1..S-5 as far as the tests probe it; no mutant exposed a source defect.
The test file leaves S-2 (M10, M12), the S-4/S-5 cap boundary (M18, M19, M29) and the v3 `net_of` arm
(M32) unguarded. M37 and M34 should also be covered; M38 and M39 can be accepted as unreachable by the
manager's call. Fix round A covers every one of those but M34, which is equivalent (above).

## Agent log

- 2026-11-29 (UTC) · claude-code/sonnet-5.5 + T165a mutant run · Designed and ran 40 mutants over T165a's new host lines; 27 killed, 13 survivors recorded with their S-n items and equivalence calls.
- 2026-11-29 (UTC) · opencode-go/deepseek-v4.1-flash + T165a fix A · Added one test per survivor; the driver now kills M10, M12, M18, M19, M29, M32 and M37, and records M34 as equivalent because a not-present grant never mints a replica id.
