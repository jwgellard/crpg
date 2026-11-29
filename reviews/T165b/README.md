# T165b mutant run

Branch `task/T165b-i1` at `3d15992`, attempt 1. Driver: `run_mutants.py` (copied from `reviews/T165a/run_mutants.py`, 6442382). Mutants touch only the non-test source lines of `git diff 221b576 3d15992 -- crates/crpg-godot/src`: `core/mod.rs`, `core/authority/v4.rs`, `core/client.rs`, `core/client_v4.rs`. Contract: `tasks/T165.md` Behaviour K-1..K-6, Tests WR1..WR7.

Commands (`CARGO_INCREMENTAL=0`, 900 s each): fast `cargo test -p crpg-godot --locked -j 2 --no-fail-fast --lib`; full `cargo test -p crpg-godot --locked -j 2 --no-fail-fast`. Baseline: both pass on the unmutated tree (`run.log`). Every fast survivor was re-run on the full command and survived there too. No row was `compile-error` or `anchor-error`. No `engine`-gated code is mutated, so there are no `not-reachable-by-cargo` rows.

**Result: 20/30 killed, 10 survived.**

## Table

| id | item | mutant (smallest edit) | result | killed by |
|---|---|---|---|---|
| M01 | K-1 | open_v4_walk_rt_with: opens in TurnBased instead of RealTime | killed | walk_rt_open, the_goblin_waits_until_a_hero_comes_near, walk_rt_open_precedence +2 |
| M02 | K-1 | open_v4_walk_rt_with: driver ServerAiAnyMode -> ServerAi | killed | walk_rt_open, the_goblin_fights_in_real_time, a_hero_strikes_and_the_party_wins_in_real_time |
| M03 | K-1 | open_v4_walk_rt_with: own_pools true -> false | killed | walk_rt_open |
| M04 | K-1 | open_v4_walk_rt_with: WALK_RIGHTS -> PauseRights::default() | survived | - |
| M05 | K-1 | open_v4_walk_rt (public) delegates to open_v4_walk_with | survived | - |
| M06 | K-1 settings step | open_v4_guarded: settings step skipped (`if driver == ServerAiAnyMode` -> `if false`) | killed | walk_rt_open, the_goblin_fights_in_real_time, a_hero_strikes_and_the_party_wins_in_real_time |
| M07 | K-1 settings step | open_v4_guarded: settings step sets fight_mode TurnBased | killed | walk_rt_open, the_goblin_fights_in_real_time, a_hero_strikes_and_the_party_wins_in_real_time |
| M08 | K-1 settings step | open_v4_guarded: settings step also runs for ServerAi (`driver != Peer`) | killed | walk_rt_open, the_host_engages_when_you_walk_near, the_goblin_fights_in_real_time |
| M09 | K-1 settings step | open_v4_guarded: settings step rest-of-settings from single_player() not host.settings() | killed | a_hero_strikes_and_the_party_wins_in_real_time |
| M10 | K-1 settings step error | open_v4_guarded: settings step error code StartFailed -> NotOpen | survived | - |
| M11 | K-1 npc_actors | open_v4_guarded: npc_actors None for ServerAiAnyMode | killed | the_goblin_fights_in_real_time, a_hero_strikes_and_the_party_wins_in_real_time |
| M12 | K-1 / K-2 hook | open_v4_guarded: any-mode arm builds ServerAiHook::new (TurnOnly) instead of any_mode | killed | the_goblin_fights_in_real_time, a_hero_strikes_and_the_party_wins_in_real_time |
| M13 | K-1 / K-6 hook arm | open_v4_guarded: any-mode arm only matches `Peer` (any-mode falls to the peer NpcHook `(_, _)`) | killed | the_goblin_fights_in_real_time, a_hero_strikes_and_the_party_wins_in_real_time |
| M14 | K-6 | open_v4_guarded: ServerAi arm builds any_mode hook | survived | - |
| M15 | K-1 orders / K-6 | LiveV4.orders: `driver != Peer` (also true for ServerAi) | survived | - |
| M16 | K-1 orders | LiveV4.orders: constant false | killed | a_hero_strikes_and_the_party_wins_in_real_time |
| M17 | K-3 | poll: orders branch swapped (`if !orders`) | killed | rt_open_publishes_the_walk_world, orders_only_in_walk_rt_sessions, a_hero_strikes_and_the_party_wins_in_real_time |
| M18 | K-2 | ServerAiHook::run: TurnOnly arm gated by ai_due | survived | - |
| M19 | K-2 | ServerAiHook::run: AnyMode arm gate negated | killed | the_goblin_fights_in_real_time, a_hero_strikes_and_the_party_wins_in_real_time |
| M20 | K-2 / K-6 | ServerAiHook::new: gate AnyMode instead of TurnOnly | survived | - |
| M21 | K-2 | ServerAiHook::any_mode: gate TurnOnly instead of AnyMode | killed | the_goblin_fights_in_real_time, a_hero_strikes_and_the_party_wins_in_real_time |
| M22 | K-3 | read_orders: the intents are dropped (only orders offered) | survived | - |
| M23 | K-3 | read_orders: orders appended in reverse host order | survived | - |
| M24 | K-4 | client_v4 rebuild: option_actors all 0 | killed | orders_only_in_walk_rt_sessions, a_hero_strikes_and_the_party_wins_in_real_time |
| M25 | K-4 unchanged | client_v4 unchanged: option_actors comparison removed | survived | - |
| M26 | K-4 unchanged | client_v4 unchanged: option_actors comparison flipped (`!=`) | killed | fa_3_npc_sides_table_chooses_a_cross_side_attack, event_alone_bumps_revision, non_codec_transfer_error_is_replica_rejected +4 |
| M27 | K-4 assemble | client_v4 rebuild: assemble receives an empty column | killed | orders_only_in_walk_rt_sessions, revision_bumps_when_only_option_labels_differ, revision_bumps_when_only_active_differs +1 |
| M28 | K-4 v2 literal | client v2 literal: option_actors all 0 | killed | orders_only_in_walk_rt_sessions |
| M29 | K-4 getter | SessionView::option_actors returns option_targets | killed | orders_only_in_walk_rt_sessions, revision_bumps_when_only_active_differs, revision_bumps_when_only_option_labels_differ +1 |
| M30 | K-4 assemble | SessionView::assemble stores targets and actors swapped | killed | orders_only_in_walk_rt_sessions, reach_is_one_and_a_half_metres, revision_bumps_when_only_option_labels_differ +4 |

## Survivors

Each is a finding for the manager. "Edit" is the exact change; the full old/new text is in `results.jsonl`.

| id | edit | Behaviour item | equivalent? |
|---|---|---|---|
| M04 | `open_v4_walk_rt_with` passes `PauseRights::default()` instead of `WALK_RIGHTS` (`mod.rs`, the `open_v4_mode` call) | K-1 ("`WALK_RIGHTS`"; "pause rights ... as `open_v4_walk`") | No. WR1 asserts no pause right; the walk-rt open's rights are pinned nowhere (`walk.rs:286-289` pins them only for `open_v4_walk`). |
| M05 | public `open_v4_walk_rt` calls `open_v4_walk_with(.., SystemClock::new())` instead of `open_v4_walk_rt_with` | K-1 (public wrapper) | No. Every WR test calls `open_v4_walk_rt_with`; nothing in `cargo test` calls the public wrapper. Only the T165c engine gate would. |
| M10 | the settings step's error code `BridgeCode::StartFailed` -> `BridgeCode::NotOpen` | K-1 ("An `Err` is `25 START_FAILED` with the error text") | Equivalent in practice: `Host::set_settings(.., 0)` on the freshly built host cannot fail (not closed, `check_time(0)` passes, `turn_timer_ms` is `None`). The branch is dead; no test can reach it without an injected fault. |
| M14 | the `ServerAi` arm builds `ServerAiHook::any_mode` instead of `::new` | K-6 (`open_v4_walk` keeps its hook) | Probably equivalent for every reachable session: a `ServerAi` session (walk, `open_v4_ai`) is turn-based whenever an NPC head exists, where `ai_due` and `!legal_intents().is_empty()` agree, and `ai_due` is false pre-engagement. Not proved. |
| M15 | `LiveV4.orders` is `driver != NpcDriver::Peer` (so `ServerAi` sessions merge orders) | K-1 orders / K-3 / K-6 | Probably equivalent for the demo: a `ServerAi` session is in real time only before engagement, when no order is in reach, and `legal_orders` is empty in turn-based mode. WR6(a) covers the Peer open only. Not proved. |
| M18 | `AiGate::TurnOnly` arm uses `host.ai_due(&self.actors)` | K-2 (`TurnOnly` keeps `legal_intents`) | Same class as M14. |
| M20 | `ServerAiHook::new` sets `gate: AiGate::AnyMode` | K-2 / K-6 | Same class as M14. |
| M22 | `read_orders` clears `reply.options` before extending (the intents are dropped; only orders are offered) | K-3 ("`read_options`' reply with `legal_orders` appended") | **No.** In real time `legal_intents` is empty, so only a walk-rt session in turn-based mode shows the merge. WR6(b) uses `Session::started_fight()`, which is `opened_walk()`, a `ServerAi` session with `orders == false`, so no test has a walk-rt session offer an intent. |
| M23 | `read_orders` appends `legal_orders(player)?.into_iter().rev()` | K-3 ("in host order") | **No.** WR5 only ever searches for one `(actor 1, target 3)` option; no test has two orders offered at once and asserts their order. |
| M25 | `ClientV4::rebuild`'s `unchanged` drops `&& option_actors == current.option_actors()` | K-4 ("It joins `unchanged`") | **No.** If only the acting replica of an option changes (same labels, same targets, e.g. hero 1's Strike on the goblin replaced by hero 2's, real time so `active` stays 0), the view is not republished and the scene keeps the stale actor. `client_v4::tests` has `revision_bumps_when_only_option_labels_differ`, `..._only_active_differs`, etc., but none for `option_actors`. |

## Contract items no mutant or test reaches

- K-1: the walk-rt open's pause rights (M04); the public `open_v4_walk_rt` (M05); the settings-step `START_FAILED` path (M10, dead).
- K-3: intents plus orders in one walk-rt reply (M22); host order of orders (M23).
- K-4: the `unchanged` clause for `option_actors` (M25).
- K-6: that `open_v4_walk` / `open_v4_ai` keep the `TurnOnly` hook and `orders == false` (M14, M15, M18, M20). The mechanism is not observable in the demo, so a test would need a real-time `ServerAi` session with a reachable target.
- K-5 (`strike.json` fields) is covered by WR7. "Nothing else in the campaign changes" has no test; no JSON mutant was in scope.

## Test assertions against the contract

- WR1-WR5, WR7 assert the contract's values (controlled `[1,2]`, names, movement, `fight_mode`, `engaged`, `t_m >= t_e + D`, no `TurnStarted`, `dead() == [0,0,1]`, option columns, receipts, Strike `(Some(true), Some(20), Some(98304))`).
- WR6(b) follows the contract text but its session is `opened_walk()` through `started_fight()`, not a walk-rt session, so it proves "other sessions" but not the merged read. The contract's own wording (M22) is the cause: a stronger WR6(b) opens `opened_walk_rt()`, calls `request_mode(0)`, and checks the intents appear beside the orders.
- WR1 does not assert pause rights, which K-1 requires (M04).

## Fix round A

Re-ran the five real survivors after adding one test per gap. Every one is now
killed; no source line changed (`git diff bc33dd3 -- crates/crpg-godot/src`
is test lines only). Command: `python reviews/T165b/run_mutants.py M04 M05 M22
M23 M25` (rows appended to `run.log`; `results.jsonl` rows replaced in place).

| id | item | new outcome | killed by |
|---|---|---|---|
| M04 | K-1 pause rights | killed | `walk_rt_tests::wr1b_walk_rt_open_keeps_the_walk_pause_rights` (and `wr6c`: a session without the pause right cannot request turn-based mode) |
| M05 | K-1 public wrapper | killed | `walk_rt_tests::wr1c_public_walk_rt_open_keeps_real_time` |
| M22 | K-3 intents dropped | killed | `walk_rt_tests::wr6c_orders_keep_the_turn_intents` |
| M23 | K-3 reversed order | killed | `walk_rt_tests::wr6d_orders_keep_the_host_order` |
| M25 | K-4 `unchanged` actor clause | killed | `client_v4::tests::revision_bumps_when_only_option_actors_differ` |

The new cases assert the contract's values, not the run's: WR1b pins the
walk-rt pause rights exactly as `walk.rs:286-289` pins the walk open's; WR1c
pins the public wrapper's real-time `fight_mode` against the public walk
open's turn-based control; WR6c opens walk-rt, `request_mode(0)`, and checks
the acting hero's turn intents survive the merged read (turn-based
`legal_orders` is empty per S-5); WR6d brings both heroes into the goblin's
reach so two orders are offered in one reply, then compares both columns with
the host's own `legal_orders`; and the client test changes only each option's
acting replica (same "End turn" labels, same target 0, `active` 0), so the
revision must bump, with the identical options as the no-bump control.

## Verdict

**fix.** 20/30 killed. Four survivors are real test gaps against K-1/K-3/K-4 (M04, M22, M23, M25) and one more is an uncalled public wrapper (M05). M10 is dead code, and M14, M15, M18, M20 are probably equivalent. No source or test was changed by this run; `git diff -- crates campaigns` is empty.

## Agent log

- 2026-11-29 (UTC) · claude-code/sonnet-5.5 + T165b mutant run · Ran a 30-row mutant table over T165b's changed bridge source (20 killed, 10 survived) and recorded the survivors and contract gaps for the manager to act on.
- 2026-11-29 (UTC) · opencode-go/deepseek-v4.1-flash + T165b fix A · Added one test per real survivor (M04, M05, M22, M23, M25) so the driver now kills all five, and appended the re-run to `results.jsonl` and `run.log` without changing source.
