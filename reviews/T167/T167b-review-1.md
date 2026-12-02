# T167b review 1 (5fd0c80..0807c56, branch task/T167-authoring-data, slot-1)

VERDICT: fix

Checked against tasks/T167.md: Interface T167b, Behaviour P1-P5, Tests (T167b), Existing-test edits b, What must not change.
`cargo test -p crpg-data` passes in the slot.

Verified correct:
- Interface items match the contract: `Prop` fields and verbatim doc comments, `Document::Prop` after `Item`, `ObjectKind::Prop` last, `model` last on `Creature` and `Item`, `ALL_KINDS` at 19 with `Prop` last, `ALLOWED_PREFAB` rename, `kind_word` and `diagnostic_kind_name` both "prop", registry row between placements and quest, 24th schema root.
- Layout: `props/` in both `check_layout` and `campaign_document_path`.
- `check_model` emits one `missing_asset` at `/model` with the `Area.ambience` message, called for creature, item and prop.
- Prop slugs are keyed per kind.
- The prefab message reads "expected creature or item or prop".
- The schema files changed are exactly the Parts-row list (12 files: prop, creature, item and the nine DataValue/prefab files), each a generator-written diff of `model`, `prop` or the new file only.
- Every listed existing-test edit is present: `model: None` sites, 21 to 22, 23 to 24, representatives 22, `schema_drift` NAMES, optional list and title map, the `src/introspection.rs` row, the `introspection.rs` Prop case with id(109), the snapshot message, the `EXPECTED` rows and the pins. The extra `unannotated_files_have_no_keywords` pin of 24 is correct, because it asserts the total number of generated schemas, which is 24.

Defects:

```json
[
  {"file": "crates/crpg-data/tests/props.rs", "line": 1, "contract": "Behaviour P3 (a prop's `name` is a checked locale key)", "severity": "medium", "summary": "No test gives a prop a locale key absent from the locale file. Deleting the `locale_refs.push` in the `Document::Prop` arm (src/validation.rs:1789-1799) keeps every test green, and the existing missing-locale tests (combat_content.rs:761, srd_content.rs:1048) cover other kinds only."}
]
```

Detail: every prop in `props.rs` and in `tests/introspection.rs` (id 109) uses `fixture.creature`, which exists. P3 is a Behaviour item with no failing test behind it. The fix is a case in `prop_slugs_are_per_kind` or a new case with a prop whose `name` is not in the locale file. It should expect one `MissingLocaleKey` at `/name` in the prop's file, plus a control with the valid key.
