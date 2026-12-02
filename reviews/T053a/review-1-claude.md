# T053a review 1 (commit 1c8a35a, base 80f05ef)

VERDICT: fix

Code reads correct against B-1a to B-5a, the Errors rows and D1 to D8. Defects are test gaps that let a contract mutant through, plus one unrequired schema byte. No code was run (the volume was full, 69 MB free, so a mutant build was impossible); every survivor below is by reading.

## Findings
1. medium, tests/event_pages.rs:652 (and :785), B-4a / B-5a / Reading 2. Every page test sets a valid `start` (`set_graph`). Moving `walk_page_calls`/`walk_quest_moves` (validation.rs:2276-2277) below the `local(start).is_none()` early return passes all tests, yet B-5a "for each node of g" and B-4a item 1 must still fire on a graph whose start dangles. Needs one case: bad start plus a `quest.set(Q,X)` and a malformed `quest.set` call, expecting both findings.
2. medium, tests/event_pages.rs:785, B-5a last sentence ("a node may have one finding of each"). No case puts both findings on one node (e.g. `quest.set(Q,X)` plus extra arg `x`). A mutant that skips B-4a for nodes with an invalid call survives.
3. medium, tests/event_pages.rs:652, B-4a "first occurrence, owned by g" vs B-5a "each occurrence". No duplicate-node-id case, so Reading 1 is unpinned in both directions: judging every occurrence in B-4a, or only the first in B-5a, passes.
4. low, tests/event_pages.rs:652, B-4a item 2 "stop if visited already". No cyclic page. Deleting the `visited` guard (validation.rs:2450) is a hang only on a cycle, so it survives. "Follow port p takes the first edge in authored order" (validation.rs:2446) is also unpinned (last-edge mutant survives).
5. low, tests/event_pages.rs:347, B-2a "`body_name` gives check". D2 asserts only code and pointer of the `GraphPortMismatch`, not the message `edge port next is not allowed for check source node`. A wrong `body_name` arm survives. Possibly covered by the two-keys file; not in this commit.
6. low, tests/event_pages.rs:652, B-4a "move node ... `call.action_id == QUEST_SET`" and "a check whose call is `quest.is`". The D5 fixtures `noop`/`chk` carry no args, so dropping either action-id comparison in `move_args` (validation.rs:2345) or the `QUEST_IS` test in the Check arm passes. Needs a `test.noop` or `test.chk` with `quest`/`state` ObjectRef args.
7. low, schemas/graph.schema.json and triggers.schema.json (ir.rs:85), "no other schema byte moves". The variant doc comment was reworded (`Changing quest state.` to `Changing quest state; an absent field means "any".`), which moves an existing description line that neither B-2a nor the new fields require. The new `subject` and `quest`/`state` descriptions and the `x-ref-kinds` keywords are required.
8. low, tests/event_pages.rs:217, B-1a. Only absent and `null` are tested for optional fields. A present but malformed value (`"quest":"nope"`, `"subject":"any"`) must be a decode error; an `optional_field` mutant that maps errors to `None` (`.ok()`) survives.

## The five readings
1. B-4a first occurrence only, B-5a every occurrence: sound. B-5a's explicit "each occurrence" against B-4a's "looked up as its port check does" supports it. Contract unchanged. Untested (finding 3).
2. Calls placed before the early return: required, since B-5a and item 1 are per-node and independent of reachability, and item 2 stops at once on a non-local start. Contract unchanged. Untested (finding 1).
3. Unresolved quest or failing move clears `known`, no judgement: matches B-4a ("any other action, a move node with a finding from 1 included, clears"; a node whose q does not resolve is not a move node). Contract unchanged. Item-1-finding clearing is tested by `[is(Q,A), set(Q,X), set(Q,C)]`.
4. `00000000000000000000000028` for u(72): correct (72 = 2*32+8). The test compares against the real Display, so a wrong literal would fail. Contract unchanged.
5. Private `keys_with_optional` and `optional_field`, absent or null gives None: matches B-1a. Error text for unknown keys on `death` and `quest_state_change` now lists the optional keys, which is unavoidable and not a precedence change. Contract unchanged. Malformed-value arm untested (finding 8).

## Schema golden
Both files move identically (144 lines each): the `check` NodeBody variant, the `Subject` def, `quest` and `state` on `quest_state_change`, `subject` on `death`, and the x-ref-kinds keywords (`placement`; `creature,item,prop`; `quest`; `quest_state`; none on `tag` or `any`). Only the variant description in finding 7 is extra. The ten D6 `EXPECTED` rows are exactly the five sites per file, with correct `oneOf` indices. Round_trip edits are the two owned lines only.

2026-12-02 (UTC) · claude-code/sonnet-5.5 (reviewer) + T053a review 1 · Contract review of 1c8a35a; code correct, test gaps and one schema description byte reported.
