VERDICT: ready-for-pr
[]

Scope: 0807c56..ff06ab8 (T167c) and 36805be (T167b review-1 fix), read from the commits only. No cargo, no working-tree reads.

36805be: `prop_name_is_a_checked_locale_key` closes the gap in T167b-review-1. A prop whose `name` is absent from the locale file must give exactly one `MissingLocaleKey` at `/name` in `props/barrel.json`. The control with the valid key must be clean. Deleting the `locale_refs.push` in the `Document::Prop` arm (validation.rs:1796) would remove the finding, so the test would fail.

T167c checked and found correct:
- Interface: `QuestTransition` is `{target, _note?}` with the verbatim doc comments and `x-ref-kinds` kept on `target`. `Quest::allows_move` has the contract signature. `Document::Quest` is `crpg.quest/2`. The registry row is `"crpg.quest" => 2` with one `1->2` edge. `document_schema!` is at `/2`.
- `v1_to_v2` follows Q2: the tag check message, `condition` removed, a non-empty text becomes the prefixed `_note`, an empty one adds nothing, a non-string gives the contract message, an existing `_note` gives the contract message, and `schema` is set last.
- `allows_move` follows Q3. `to` must be a state in both branches, `from` must be a state, and there are no self-moves. Each mutation I tried (dropping the `to`-is-a-state check, dropping the `from`-is-a-state check, loosening the entry check) is caught by a case in `allowed_moves` or by the extra dangling-entry control.
- Tests in `quest_moves.rs` and the `quest_step_messages` unit test match the §Tests rows. `migration_failed` asserts the exact message `migration step failed`. Atomicity of the caller's value is asserted. `condition_text_becomes_a_note` compares canonical bytes, so a changed prefix or an extra note on the empty condition would fail it.
- Fixture: ids `1M`/`1N`/`1P` are 52/53/54. The slug is `migrated-quest`. The golden entry is checked against `canonical_json` of the Q1 output in `migration_v1_quest_golden` and against `serialize_campaign` in `migrations.rs`, so it is not an unchecked hand-made file.
- Every "Existing-test edits, c" item is present: the four `validation.rs` literals, `introspection.rs`, `round_trip.rs` with `note: Some(text.clone())`, `loader.rs`, `schema_drift.rs`, `src/migrations/mod.rs`, the `migration_coverage.rs` manifest row and version loop, and the `schema_annotations.rs` row removal. In `migrations.rs`: name list, 14 to 15, three `expected_entries`, the counts 11 to 14, 11 to 14 and 12 to 15, 15 to 16, the new quest arm and the comment. No assertion was removed.
- The `quest.schema.json` diff is limited to the description, `_note`, the removed `condition` and the `/2` const.
- `docs/architecture/crpg-data.md` has the "Quest moves (T167c)" section and the `crates/crpg-data/AGENTS.md` version line is updated. Both carry signed log entries.

No readings reported: all six manager-accepted readings and the `oracles.len()` 4 to 5 change were left alone.
