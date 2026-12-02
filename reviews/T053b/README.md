# T053b mutant run

Scope: `crates/crpg-script/src/interpreter.rs` (36 rows) and `src/pages.rs` (4 rows) at `c33a1e3`
(T053b `b89b68d` + two-keys tests). Driver `run_mutants.py` (exact-text replacement, CRLF-aware, original
bytes restored in `finally`), results `results.jsonl`, log `run.log`. Fast command:
`cargo test -p crpg-script --locked -j 2 --no-fail-fast --test interpreter --test interpreter_contract`;
a fast survivor is re-run on the full `cargo test -p crpg-script` before it is called a survivor
(all 14 survived both). Baseline: both commands pass on the unmutated tree. `CARGO_INCREMENTAL=0`.
No row hit a compile error or an anchor error. `git status --short crates` and `git diff -- crates` are empty.
The driver defined 73 candidate rows; 40 were kept (`KEEP` in the driver) to stay inside the brief's 30-40;
ids keep their original numbers, so the table has gaps.

## Result: 26 killed, 14 survived, 40 rows

| id | B item | edit | result |
|---|---|---|---|
| M01 | B-1 | PageVocabulary::new: the action store's error reported as Checks | killed (vocabulary_and_index_startup, b1_reserved_ids_are_duplicate_action) |
| M02 | B-1 | quest.is: compares the quest's state with `!=` | killed (a_fault_touches_only_its_slice, checks_and_authored_order, ...) |
| M03 | B-1 | quest.is: ignores the state argument (true for any set state) | killed (b10_e1_pages_run_checks_then_actions_in_order) |
| M05 | D17/B-6 | MAX_PAGE_EFFECTS 32 -> 33 | killed (handler_errors_and_the_effect_limit, b1_builtin_binds_exactly_quest_set_and_quest_is, ...) |
| M06 | D17 | Limits::lowered: units == 0 accepted | SURVIVED (real gap) |
| M07 | D17 | Limits::lowered: slices == 0 accepted | SURVIVED (real gap) |
| M10 | B-2 | new: duplicate-graph pages still checked and compiled (`continue` removed) | SURVIVED (real gap) |
| M11 | B-2 | new: duplicated quests stay in the quest rules | killed (startup_problems_are_collected_with_pointers, b2_duplicate_quests_are_left_out_of_the_rules) |
| M13 | B-2 | new: problems sorted by pointer first, then object | killed (startup_problems_are_collected_with_pointers, b2_duplicate_quests_are_left_out_of_the_rules, ...) |
| M14 | B-2.1 | check_page: duplicate-node check dropped | killed (startup_problems_are_collected_with_pointers, b2_startup_problems_are_collected_with_pointers) |
| M16 | B-2.3/4 | check_page: trigger judged after the nodes, not before | killed (startup_problems_are_collected_with_pointers, b2_startup_problems_are_collected_with_pointers) |
| M17 | B-2.3 | check_trigger: state checked before quest (QuestStateChange{None,None}) | killed (startup_problems_are_collected_with_pointers, b2_startup_problems_are_collected_with_pointers) |
| M19 | B-2.4 | check_call: QuestMoveNeverAllowed also judges `quest.is` | SURVIVED (real gap) |
| M20 | B-2.4 | check_call: never-allowed needs only one of the two tests (`&&` -> `//`) | killed (save_and_load_mid_wait_is_identical, a_faulted_resume_ends_its_continuation, ...) |
| M21 | B-2.5 | check_page: dangling edge judged on its source only | killed (startup_problems_are_collected_with_pointers, b2_startup_problems_are_collected_with_pointers) |
| M23 | B-2.5 | port_allowed: a check takes the `next` port too | SURVIVED (real gap) |
| M25 | B-3 | matches: Tag compared case-insensitively | SURVIVED (real gap) |
| M26 | B-3 | matches: an unindexed placement matches every Prefab page | killed (subjects_match_placement_prefab_and_tag, b3_subjects_match_placement_prefab_and_tag) |
| M28 | B-3 | matches: quest event needs the quest or the state (`&&` -> `//`) | killed (a_runaway_quest_chain_stops_at_the_cap, b5_a_runaway_quest_chain_stops_at_the_cap) |
| M30 | B-3 | matches: quest event compares the state only | SURVIVED (real gap) |
| M31 | B-3 | new: compiled pages not sorted by id (matching and resume lookup) | killed (subjects_match_placement_prefab_and_tag, b3_subjects_match_placement_prefab_and_tag) |
| M34 | B-4 | from_sim: creature record read before the combatant | SURVIVED (equivalent-by-reachability (not proven)) |
| M36 | B-4 | advance: drains the world's event queue | killed (from_sim_reads_stores_never_the_queue, b4_from_sim_reads_stores_never_the_queue) |
| M37 | B-5 | advance: resumes run before the event FIFO | killed (events_before_resumes_and_the_cap, b5_events_before_resumes_and_the_cap) |
| M40 | B-5 | advance: a resumed slice's raised events are not queued | SURVIVED (real gap) |
| M42 | B-5 | advance: skip count ignores the events still queued | SURVIVED (real gap) |
| M43 | B-5 | advance: cap tested with `>` on a firing (one slice too many) | killed (faulted_and_stale_slices_count_against_the_cap, events_before_resumes_and_the_cap, ...) |
| M45 | B-5 | advance: due holders resumed in descending EntityId order | killed (faulted_and_stale_slices_count_against_the_cap, events_before_resumes_and_the_cap, ...) |
| M46 | B-5 | advance: due list refreshed per resume (a holder made due in the call is resumed) | killed (events_before_resumes_and_the_cap, faulted_and_stale_slices_count_against_the_cap, ...) |
| M51 | B-6 | execute: effect limit tested with `>=` | killed (handler_errors_and_the_effect_limit, b6_handler_errors_and_the_effect_limit) |
| M53 | B-6 | execute: a failing check handler selects `false` instead of faulting | killed (handler_errors_and_the_effect_limit, b6_handler_errors_and_the_effect_limit) |
| M55 | B-6 | execute: effects applied in reverse order | SURVIVED (real gap) |
| M58 | B-7 | apply_effect: no-op rule (from == to) removed | killed (handler_errors_and_the_effect_limit, events_before_resumes_and_the_cap, ...) |
| M60 | B-7 | apply_effect: allows_move refusal removed | killed (a_faulted_resume_ends_its_continuation, a_refused_move_discards_the_whole_slice, ...) |
| M61 | B-7 | apply_effect: refusal from allows_move reports `from: None` | SURVIVED (real gap) |
| M63 | B-7 | apply_effect: world write removed (event raised, state unchanged) | killed (mvp_page_completes_the_quest_on_death, a_runaway_quest_chain_stops_at_the_cap, ...) |
| M66 | B-8 | run_resume: a faulted slice keeps its held events | SURVIVED (real gap) |
| M69 | B-8 | run_resume: a wait with no next edge leaves its holder alive | SURVIVED (real gap) |
| M72 | B-8 | run_resume: a stale holder is reported but not removed | killed (stale_continuations_are_removed_and_reported, faulted_and_stale_slices_count_against_the_cap, ...) |
| M73 | B-8 | run_resume: staleness tests the graph only, not that the node is a wait | killed (stale_continuations_are_removed_and_reported, b8_stale_continuations_are_removed_and_reported) |
## Survivors (exact edits are in `results.jsonl`)

All are real test gaps except M34. Each is a contract sentence no test pins.

| id | exact edit | B item | verdict |
|---|---|---|---|
| M06 | `lowered`: `units == 0 \|\| units > MAX_EXECUTION_UNITS` -> `units > MAX_EXECUTION_UNITS` | D17 / Reading 10 | real: only `(0,1,1)` (dispatches) is tested, `units == 0` is not |
| M07 | `lowered`: `slices == 0 \|\| ...` -> `slices > MAX_SLICES_PER_ADVANCE` | D17 | real: `slices == 0` is not tested; a zero cap would run nothing |
| M10 | remove the `continue` after `duplicate_graphs.contains(&graph.id)` | B-2 ("not checked further") | real: no duplicated page is also broken, so the extra problem never shows |
| M19 | `if call.action_id == QUEST_SET {` -> `if true {` before the never-allowed test | B-2.4 | real: no `quest.is(Q, S3)` page (S3 has no move into it) |
| M23 | `port_allowed`: check takes `Port::Next` too | B-2.5 | real: no `check -next->` edge (PortMismatch is tested for an action's `true` only) |
| M25 | Tag match -> `eq_ignore_ascii_case` | B-3 ("exact, case-sensitive") | real: no `"Boss"` vs `"boss"` case |
| M30 | quest trigger `quest == q && state == s` -> `state == s` | B-3 | real: no event with the same state of another quest (P15 only varies the state) |
| M34 | `from_sim` reads `creatures()` before `combatants()` | B-4 | probably equivalent: one placement cannot have both a record and a combatant (T139 duplicate refusal), so the two stores agree; a hand-built world with one entity in both stores would show it. Not proven |
| M40 | a resumed slice's committed events are raised but not queued | B-5/B-8 | real: no page fires on a quest event raised by a resumed slice |
| M42 | skip count ignores the events still queued at the cap | B-5 ("each remaining (event, matching page) pair") | real: needs three or more events at the cap with matches in the later ones |
| M55 | effects applied in reverse order | B-6 ("in order") | real: the only multi-effect handler repeats one effect (`test.many`) |
| M61 | refusal by `allows_move` reports `from: None` | B-7 | real: every tested refusal from `allows_move` has `from == None`; no refused move out of a set state |
| M66 | a faulted resumed slice returns `held` instead of an empty list | B-8 ("held events dropped") | real: the faulted-resume test has no committed move before the fault |
| M69 | `wait` with no `next` edge: resumed holder not despawned | B-8 / B-6 | real: no page ends in a `wait`; the holder would leak |

## Tests that kill nothing

Against these 40 rows only (a different row set could change this):
- `interpreter_contract.rs`: `b17_vocabulary_and_index_startup` and `fixtures_match_the_contract_block` killed nothing.
  The first covers `SubjectIndex` duplicates and the `Checks` error; no row targeted `SubjectIndex::new` (the
  `facts.sort_by_key` row was not kept), so it is unproven rather than weak. The second is a fixture self-check.
- `interpreter.rs` (implementer): `displays_and_sources` killed nothing (no row touched a `Display` or `source`).
- Every other test killed at least one row. Only M03 (`quest.is` ignoring its state) is killed by the contract
  suite alone (`b10_...`): the implementer's P4 only has the "quest unset" control, never "quest set to another state".
  The contract's P4 has the same missing control.

## Contract items not reached by a row or test

`lowered` zero for units and slices (M06, M07); `Check` with a `next` edge (M23); case sensitivity of tags (M25);
the order of from_sim stores (M34); resumed-slice follow-on events (M40); queued-event skip count (M42);
multi-effect order (M55); `from` in an `allows_move` refusal (M61); resumed-fault held events (M66); a final `wait`
(M69). Not covered by any row (not in the kept 40): `SubjectIndex::new` duplicate scan, the `Display` and `source`
texts, B-9 timing, B-11 determinism beyond what the tests already pin.

## Verdict

fix: 13 real survivors (M34 aside) are test gaps; no source defect was shown. Each wants a test, not a source change.
I did not read every test assertion against the contract line by line; none of the 26 kills pointed at a value that
disagrees with the contract, and the pinned numbers (P1-P8, P14, P15) were exercised by the kills above.

## Agent log
- 2026-12-02 (UTC) · claude-code/sonnet-5.5 + T053b mutant run · Ran 40 single-edit mutants over `interpreter.rs` and `pages.rs`, recorded 26 kills and 14 survivors (13 real test gaps, 1 probably equivalent) and which tests killed nothing.
- 2026-12-02 (UTC) · opencode-go/deepseek-v4-pro + T053b fix A · Closed the 13 real survivor gaps with one test each in `tests/interpreter.rs` (plus a `test.order` two-effect handler), re-ran the driver and got every row killed; M34 stays open as likely equivalent.

## Fix A

Added 13 tests to `crates/crpg-script/tests/interpreter.rs` (and one `test.order`
effect handler, `vocab_order()`), one per surviving mutant, with expected values
written from `tasks/T053.md` (B-2..B-8 and the D17 budget rule), never read from
the running code. `src/` is unchanged. Re-run
(`run_mutants.py M06 M07 M10 M19 M23 M25 M30 M40 M42 M55 M61 M66 M69`,
`CARGO_INCREMENTAL=0`, `-j 2`):

| id | B item | killing test | result |
|---|---|---|---|
| M06 | D17 | limits_lowering_refuses_zero_units | killed |
| M07 | D17 | limits_lowering_refuses_zero_slices | killed |
| M10 | B-2 | a_duplicated_page_is_not_checked_further | killed |
| M19 | B-2.4 | quest_is_is_not_judged_as_a_move | killed |
| M23 | B-2.5 | a_check_node_with_a_next_edge_is_refused | killed |
| M25 | B-3 | tag_match_is_exact_and_case_sensitive | killed |
| M30 | B-3 | a_quest_trigger_needs_the_same_quest_and_state | killed |
| M40 | B-5/B-8 | a_resumed_slices_events_fire_pages_in_the_same_advance | killed |
| M42 | B-5 | the_skip_count_includes_events_still_queued_at_the_cap | killed |
| M55 | B-6 | a_handlers_effects_apply_in_order | killed |
| M61 | B-7 | a_refused_move_out_of_a_state_reports_that_state | killed |
| M66 | B-8 | a_faulted_resume_drops_the_events_it_committed_before_the_fault | killed |
| M69 | B-8 | a_resumed_wait_with_no_next_edge_completes_and_ends_its_holder | killed |

M34 (`from_sim` store order) is left as-is: it is likely equivalent (a placement
cannot hold both a combatant and a creature record under T139's duplicate
refusal), so no test can reach it through the public surface. The four new
startup/matching tests (M10, M19, M23, M25, M30) assert via `Interpreter::new`
return values and `Display` strings; the five scheduling/slice tests (M40, M42,
M55, M61, M66, M69) assert full `SliceReport`/`raised` values.
