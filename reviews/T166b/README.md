# T166b mutant run

Branch `task/T166b-i1` (HEAD 1744cf5), contract `tasks/T166.md` (T166b: B-1 to B-8, AR1 to AR8; AR6's control on a two-unit pool by the 2026-11-29 erratum).
Mutants are exact-text edits of the new/changed non-test lines of `crates/crpg-server/src/host.rs` (`git diff b1fa9d4 HEAD`); no test file is mutated.
Driver: `run_mutants.py` (copy of T165a's, plus scoped anchors). Results: `results.jsonl`; log: `run.log`.
Fast command: `cargo test -p crpg-server --locked -j 2 --no-fail-fast --lib --test host_approach_rt`; a fast survivor is re-run on the full command (`... --no-fail-fast`). `CARGO_INCREMENTAL=0`, 900 s per mutant. Baseline (unmutated): fast and full both pass.

**Result: 23 killed, 17 survived, of 40.** Of the 17: 3 equivalent (M05, M32, M39), 1 probably equivalent (M06), 13 real test gaps. No compile errors, no anchor errors.

Note on M05: its first run was recorded as killed, but only by `quic_admitted_schedule_matches_in_memory` (T147 flake) on the full command and again on its re-run. It was run once more alone with a log dump and survived; the `run.log` carries both lines, `results.jsonl` the last.

## Table

| id | B item | edit | killed by (first 3) |
|---|---|---|---|
| M01 | B-1 | approach_orders: v4 gate dropped | ar1_approach_orders_list_far_opponents |
| M02 | B-1 | approach_orders: mesh gate dropped | ar1_approach_orders_list_far_opponents |
| M03 | B-1 | approach_orders: real-time mode gate dropped | SURVIVED |
| M04 | B-1 | approach_orders: clock cap `>=` -> `>` | SURVIVED |
| M05 | B-1 | approach_orders: fight_is_live gate dropped | SURVIVED |
| M06 | B-1 | approach_orders: grant `present` test dropped | SURVIVED |
| M07 | B-1 | approach_orders: grant `action_actor` test dropped | SURVIVED |
| M08 | B-1 / B-2 | approach_orders: approachable() candidate test dropped | ar1_approach_orders_list_far_opponents |
| M09 | B-1 | approach_orders: bound check `==` -> `>` | SURVIVED |
| M10 | B-2 | approachable: only-OutOfRange test weakened to any validate error | ar1_approach_orders_list_far_opponents |
| M11 | B-2 | approachable: opposed() test dropped | ar1_approach_orders_list_far_opponents, ar2_a_far_declare_is_an_approach |
| M12 | B-2 | approachable: target mover test dropped | SURVIVED |
| M13 | B-3 | admit: approach class no longer requires v4 | ar2_a_far_declare_is_an_approach |
| M14 | B-3 | admit: approach class no longer requires real-time mode | SURVIVED |
| M15 | B-3 | admit: approach window clock `<` -> `<=` | SURVIVED |
| M16 | B-3 | admit: approach class no longer requires a mesh | ar2_a_far_declare_is_an_approach |
| M17 | B-3 / B-2 | admit: approach class no longer calls approachable() | ar2_a_far_declare_is_an_approach |
| M18 | B-3 | admit: approach never clears a standing order (Stop skipped) | ar6_a_new_approach_replaces_the_order |
| M19 | B-3 | admit: approach entry stored as already ordered | ar3_the_hero_walks_into_reach_and_strikes, ar4_a_repeating_order_follows_the_target, ar5e_a_dead_target_ends_it ... |
| M20 | B-3 | admit: approach entry never inserted | ar7_paused, ar5e_a_dead_target_ends_it, ar2_a_far_declare_is_an_approach ... |
| M21 | B-4 (a) | B-4(a): same-entry test drops the target | SURVIVED |
| M22 | B-4 (a) | B-4(a): same-entry test drops the ability | SURVIVED |
| M23 | B-4 (a) | B-4(a): another accepted action no longer removes the entry | ar5c_an_in_reach_order_ends_it |
| M24 | B-4 (a) | B-4(a): the entry's own re-click removes it instead of marking ordered | ar6_a_new_approach_replaces_the_order |
| M25 | B-4 (a) | B-4(a): the entry's own re-click never marks ordered | SURVIVED |
| M26 | B-4 (b) | B-4(b): an accepted lane-1 move no longer removes the entry | ar5a_a_lane1_move_to_ends_it |
| M27 | B-4 (b) | B-4(b): an accepted lane-1 halt no longer removes the entry | ar5b_a_lane1_halt_ends_it |
| M28 | B-5 | advance: approach_step call removed | ar4_a_repeating_order_follows_the_target, ar5h_losing_control_ends_it, ar3_the_hero_walks_into_reach_and_strikes ... |
| M29 | B-5 | advance: approach_step moved after the pause check (only unpaused) | ar7_paused |
| M30 | B-5 | advance: approach_step runs before the lane-1 window | SURVIVED |
| M31 | B-5 S1 | step S1(i): real-time mode test dropped | SURVIVED |
| M32 | B-5 S1 | step S1(ii): fight_is_live test dropped | SURVIVED |
| M33 | B-5 S1 | step S1(iii): dead-actor test dropped | ar5f_a_dead_actor_ends_it |
| M34 | B-5 S1 | step S1(iii): dead-target test dropped | ar5e_a_dead_target_ends_it |
| M35 | B-5 S1 | step S1(iv): control test dropped | ar5i_unbinding_ends_it, ar5h_losing_control_ends_it |
| M36 | B-5 S1 | step S1(v): an unordered entry is checked against the standing order too | ar7_paused, ar4_a_repeating_order_follows_the_target, ar3_the_hero_walks_into_reach_and_strikes ... |
| M37 | B-5 S2 | step S2: any other validate error drops the entry | ar4_a_repeating_order_follows_the_target |
| M38 | B-5 S2 | step S2: routed mover is no longer halted in reach | SURVIVED |
| M39 | B-5 S2 | step S2: order re-given every step once in reach | SURVIVED |
| M40 | B-5 S2 | step S2: entry never marked ordered after the order | ar3_the_hero_walks_into_reach_and_strikes |

## Survivors (exact edit, B item, class)

- **M03** (B-1; real gap): `if combat.mode != EncounterMode::RealTime || clock.elapsed >= crpg_sim::RT_CLOCK_MAX` -> `if clock.elapsed >= crpg_sim::RT_CLOCK_MAX`. no test puts a clocked encounter in turn-based mode (after an RT->TB switch) and calls approach_orders; AR1(f) uses a clockless TB fixture, which the clock gate alone rejects.
- **M04** (B-1; real gap (boundary)): `|| clock.elapsed >= crpg_sim::RT_CLOCK_MAX` -> `|| clock.elapsed > crpg_sim::RT_CLOCK_MAX`. no fixture with elapsed == RT_CLOCK_MAX; `>=` is untested.
- **M05** (B-1; equivalent): `|| !crpg_sim::fight_is_live(world) {` -> `{`. validate_action's terminal gate (sim combat.rs, Stop/UseAbility RT arm: live_sides < 2) fires before the range stage, so approachable() is already false when the fight is over. AR1(h) therefore cannot prove B-1's fight_is_live gate, as the contract claims. First run: killed twice only by the T147 flake; re-run with MUTANT_DUMP survived.
- **M06** (B-1; probably equivalent): `.is_some_and(|grant| grant.present && grant.action_actor);` -> `.is_some_and(|grant| grant.action_actor);`. net_of(entity) is None for a non-present entity in the v4 view; unproved for a grant narrowed after the view was minted.
- **M07** (B-1; real gap): `.is_some_and(|grant| grant.present && grant.action_actor);` -> `.is_some_and(|grant| grant.present);`. no test gives the actor a grant with action_actor false.
- **M09** (B-1; real gap): `if orders.len() == crpg_sim::MAX_LEGAL_ACTIONS {` -> `if orders.len() > crpg_sim::MAX_LEGAL_ACTIONS {`. the "approach options exceed their bound" Invariant error (4096 entries) has no test at all.
- **M12** (B-2; real gap): `&& world.movers().contains(target)` -> `&& true`. every fixture combatant has a mover; a target without one is never listed or declared.
- **M14** (B-3; real gap): `combat.mode == EncounterMode::RealTime && combat .clock .is_some_and(` -> `combat .clock .is_some_and(`. same as M03 for admit: no far declare in a clocked turn-based encounter (the active actor would be wrongly admitted as an approach).
- **M15** (B-3; real gap (boundary)): `clock.elapsed < crpg_sim::RT_CLOCK_MAX)` -> `clock.elapsed <= crpg_sim::RT_CLOCK_MAX)`. no fixture with elapsed == RT_CLOCK_MAX at admission.
- **M21** (B-4 (a); real gap, masked): `if entry.ability == ability && entry.target == target)` -> `if entry.ability == ability)`. declare same ability, other target in reach: approach() should be None at once (B-4 (a)); the mutant marks it ordered and only the next advance's S1(v) drops it. AR5c reads approach() only after that advance.
- **M22** (B-4 (a); real gap, masked): `if entry.ability == ability && entry.target == target)` -> `if entry.target == target)`. same as M21 for same target, other ability; no test at all for it.
- **M25** (B-4 (a); real gap): `entry.ordered = true;` -> `entry.ordered = false;`. AR6's re-click control ends right after approach() == Some; it never advances, so ordered=true vs false (a non-repeating strike would be re-ordered forever) is unseen.
- **M30** (B-5; real gap): `self.decide_move_window(); // B-5 (T166b): the approach step runs after the window (so a floor // click decided in it wins) and before the timer` -> `self.approach_step(); self.decide_move_window();`. no test decides a lane-1 MoveTo/Halt in the same advance in which the hero is already in reach: with the step first, it orders the strike and the move then leaves a standing order with the entry removed.
- **M31** (B-5 S1; real gap, masked): `combat.mode == EncounterMode::RealTime && combat .clock .is_some_and(|clock| clo` -> `combat .clock .is_some_and(|clock| clock.elapsed < crpg_sim::RT_CLOCK_MAX) && cr`. AR5g's entry is already ordered with its order cleared at the TB switch, so S1(v) drops it; an unordered entry in a clocked TB encounter would survive.
- **M32** (B-5 S1; equivalent): `&& crpg_sim::fight_is_live(world) });` -> `});`. S1(iii) holds both parties alive and admission required opposed(actor,target), so two sides are alive and fight_is_live is implied.
- **M38** (B-5 S2; real gap): `if routed {` -> `if false {`. S2 Ok: halting a still-routed mover is never reached; in AR3/AR4 the route has ended by the time the hero is in reach.
- **M39** (B-5 S2; equivalent): `if !entry.ordered && self.host_action(&action).is_ok() {` -> `if self.host_action(&action).is_ok() {`. host_action in RT stores the same StandingOrder when the order already stands (sim perform_action_tracked), no events; re-ordering is idempotent.

## Contract items no test or mutant reaches

- B-1 "approach options exceed their bound" (`Err(Invariant)`): no test (M09).
- B-6 `approach(actor) == None` once closed: no test; AR1 (g) only checks `approach_orders` after `shutdown()`. (The `self.closed` arm of `approach()` was not mutated; any mutant of it would survive.)
- B-3 step 1 (`accepted_room` / `Step::Blocked` for an approach with no room) and step 2's refusal arm of `Stop`: not exercised (the latter is unreachable by contract).
- B-1 v2/v3 and no-nav arms are tested (M01, M02 killed); the clock-missing gate (`combat.clock` None) was not mutated.

## Assertions that do not match the contract

- AR1 (h) is described as proving B-1's `fight_is_live` gate. It cannot: with the gate removed (M05) the list is still empty, because `validate_action`'s terminal gate runs before the range stage and `approachable` is already false. The contract's "Mutants killed: ... after the fight" for that row is not achievable; the gate is redundant (equivalent mutant).
- AR5 is one test in the contract and ten tests (`ar5a` to `ar5j`) in the file; every listed case is present. Not a defect.
- AR6's control runs on `ar_pool2()` per the erratum, and asserts only `approach(a()) == Some` right after the re-click (M25 shows it needs a following advance to see `ordered`).

## Verdict

fix (tests only; source is consistent with the contract wherever a mutant was observable). The 13 real gaps, grouped by the test that would close each:
1. A clocked turn-based encounter (an RT fight after its switch to TB) for `approach_orders` and a far declare (M03, M14); an `elapsed == RT_CLOCK_MAX` fixture (M04, M15).
2. Grants with `action_actor` false (M07); a target without a mover (M12); the 4096 bound (M09).
3. B-4 (a) read through `approach()` immediately after an in-reach declare of the same ability/other target and other ability/same target (M21, M22); AR6's control advanced until the order ends (M25).
4. B-5: a lane-1 move decided in the advance where the hero is already in reach (M30); an unordered entry after the TB switch (M31); a still-routed mover that comes into reach (M38).

## Agent log
- 2026-11-29 (UTC) · claude-code/sonnet-5.5 + T166b mutant run · Ran 40 mutants over T166b's new host.rs lines against the crate tests (23 killed, 17 survived) and recorded the survivors with their B items and classes; no source or test file was changed.
