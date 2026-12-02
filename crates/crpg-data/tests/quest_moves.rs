//! T167c: `crpg.quest/2` (transitions are `{target, _note?}`), its `1 -> 2`
//! migration and `Quest::allows_move` (ADR-0038 D5).
#![forbid(unsafe_code)]

use crpg_core::Ulid;
use crpg_data::*;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

fn id(n: u128) -> Ulid {
    Ulid::from_u128(n)
}

fn text(n: u128) -> String {
    id(n).to_string()
}

fn quest_value(schema: &str, first: Value, second: Value) -> Value {
    json!({
        "schema": schema,
        "id": text(52),
        "slug": "q",
        "name": "fixture.creature",
        "entry": text(53),
        "states": [
            {"id": text(53), "name": "fixture.creature", "terminal": false, "on_enter": [],
             "transitions": [first]},
            {"id": text(54), "name": "fixture.creature", "terminal": true, "on_enter": [],
             "transitions": [second]}
        ]
    })
}

/// The contract's `/1` input: a text condition and an empty one.
fn v1_input() -> Value {
    quest_value(
        "crpg.quest/1",
        json!({"condition": "player_has_key", "target": text(54)}),
        json!({"condition": "", "target": text(53)}),
    )
}

/// The contract's `/2` output for `v1_input`.
fn v2_output() -> Value {
    quest_value(
        "crpg.quest/2",
        json!({"_note": "condition (removed in crpg.quest/2): player_has_key", "target": text(54)}),
        json!({"target": text(53)}),
    )
}

fn bytes(value: &Value) -> Vec<u8> {
    canonical_json(value).unwrap()
}

fn migration_failed(result: Result<(), DataError>) {
    match result {
        Err(DataError::Malformed { message, .. }) => assert_eq!(message, "migration step failed"),
        other => panic!("expected Malformed migration step failed, got {other:?}"),
    }
}

#[test]
fn condition_text_becomes_a_note() {
    let mut value = v1_input();
    migrate_document(&mut value).unwrap();
    assert_eq!(bytes(&value), bytes(&v2_output()));

    // The migrated value decodes as the current tag and writes back identically.
    let canonical = bytes(&value);
    let document = read_document(&canonical).unwrap();
    let Document::Quest(quest) = &document else {
        panic!("quest")
    };
    assert_eq!(
        quest.states[0].transitions[0].note.as_deref(),
        Some("condition (removed in crpg.quest/2): player_has_key")
    );
    assert_eq!(quest.states[1].transitions[0].note, None);
    assert_eq!(write_document(&document).unwrap(), canonical);

    // Reading the old bytes directly takes the same path.
    let Document::Quest(from_old) = read_document(&bytes(&v1_input())).unwrap() else {
        panic!("quest")
    };
    assert_eq!(&from_old, quest);

    // Control: a transition with no `condition` at all keeps every other
    // member and gains no note.
    let mut bare = quest_value(
        "crpg.quest/1",
        json!({"target": text(54)}),
        json!({"condition": "", "target": text(53)}),
    );
    migrate_document(&mut bare).unwrap();
    assert_eq!(
        bytes(&bare),
        bytes(&quest_value(
            "crpg.quest/2",
            json!({"target": text(54)}),
            json!({"target": text(53)})
        ))
    );
}

#[test]
fn quest_migration_refusals_and_idempotence() {
    // The output migrates to itself.
    let mut value = v1_input();
    migrate_document(&mut value).unwrap();
    let once = value.clone();
    migrate_document(&mut value).unwrap();
    assert_eq!(value, once);

    // A future tag is unsupported, never a step failure.
    let mut future = quest_value(
        "crpg.quest/3",
        json!({"target": text(54)}),
        json!({"target": text(53)}),
    );
    assert!(matches!(
        migrate_document(&mut future),
        Err(DataError::UnsupportedSchema { .. })
    ));

    // A condition that is not text fails the step, and the caller's value is untouched.
    let mut not_text = quest_value(
        "crpg.quest/1",
        json!({"condition": 5, "target": text(54)}),
        json!({"condition": "", "target": text(53)}),
    );
    let before = not_text.clone();
    migration_failed(migrate_document(&mut not_text));
    assert_eq!(not_text, before);

    // A `/1` transition never validly had a `_note`; the step refuses it.
    let mut noted = quest_value(
        "crpg.quest/1",
        json!({"_note": "mine", "condition": "x", "target": text(54)}),
        json!({"condition": "", "target": text(53)}),
    );
    let before = noted.clone();
    migration_failed(migrate_document(&mut noted));
    assert_eq!(noted, before);

    // A `/2` document with `condition` is `Malformed` (no step runs).
    let with_condition = quest_value(
        "crpg.quest/2",
        json!({"condition": "x", "target": text(54)}),
        json!({"target": text(53)}),
    );
    assert!(matches!(
        read_document(&bytes(&with_condition)),
        Err(DataError::Malformed { .. })
    ));

    // Control: a `/2` document with only `_note` and `target` reads and round-trips.
    let canonical = bytes(&v2_output());
    let document = read_document(&canonical).unwrap();
    assert_eq!(write_document(&document).unwrap(), canonical);
}

fn transition(target: Ulid) -> QuestTransition {
    QuestTransition { target, note: None }
}

fn state(n: u128, transitions: Vec<QuestTransition>) -> QuestState {
    QuestState {
        id: id(n),
        name: "fixture.creature".into(),
        terminal: false,
        on_enter: Vec::new(),
        transitions,
    }
}

#[test]
fn allowed_moves() {
    let (a, b) = (id(21), id(22));
    let quest = Quest {
        id: id(20),
        slug: "q".into(),
        name: "fixture.creature".into(),
        note: None,
        entry: a,
        states: vec![
            state(21, vec![transition(b)]),
            state(22, vec![transition(a), transition(id(99))]),
        ],
    };
    for (from, to) in [(None, a), (Some(a), b), (Some(b), a)] {
        assert!(quest.allows_move(from, to), "{from:?} -> {to:?}");
    }
    for (from, to) in [
        (None, b),
        (Some(a), a),
        // A transition targeting an id that is not one of the states.
        (Some(b), id(99)),
        // A source that is not one of the states.
        (Some(id(99)), a),
    ] {
        assert!(!quest.allows_move(from, to), "{from:?} -> {to:?}");
    }

    // An entry that is not one of the states is never enterable.
    let dangling = Quest {
        entry: id(99),
        ..quest.clone()
    };
    assert!(!dangling.allows_move(None, id(99)));
}

#[test]
fn migration_v1_quest_golden() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/migration_v1");
    let source: Value =
        serde_json::from_slice(&fs::read(root.join("campaign/quests/migrated.json")).unwrap())
            .unwrap();
    // The checked-in source is the contract's input at `/1` with ids 52-54.
    let mut expected_source = v1_input();
    expected_source["slug"] = json!("migrated-quest");
    assert_eq!(source, expected_source);

    let golden: BTreeMap<String, String> =
        serde_json::from_slice(&fs::read(root.join("expected.json")).unwrap()).unwrap();
    let mut expected_output = v2_output();
    expected_output["slug"] = json!("migrated-quest");
    assert_eq!(
        golden["quests/migrated.json"].as_bytes(),
        bytes(&expected_output).as_slice()
    );

    // The whole root, with the quest, still validates clean (gate 8).
    let files: BTreeMap<SourcePath, Vec<u8>> = [
        "campaign.json",
        "campaign.lock",
        "worlds/world.json",
        "areas/start/area.json",
        "areas/start/placements.json",
        "areas/start/triggers.json",
        "creatures/creature.json",
        "items/item.json",
        "rulesets/migrated.json",
        "abilities/migrated.json",
        "outcome_tables/migrated.json",
        "quests/migrated.json",
        "variables/campaign_state.json",
        "assets/assets.lock",
        "locale/en.json",
    ]
    .into_iter()
    .map(|name| {
        (
            name.parse().unwrap(),
            fs::read(root.join("campaign").join(name)).unwrap(),
        )
    })
    .collect();
    let campaign = load_campaign(&files, &"0.1.0".parse().unwrap()).unwrap();
    assert_eq!(validate(&campaign), Vec::new());
}
