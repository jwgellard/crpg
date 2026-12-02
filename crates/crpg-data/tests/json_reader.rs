#![forbid(unsafe_code)]
//! T103a: the public strict JSON reader and the `ObjectKind` report words.

use crpg_data::*;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The message of a pathless malformed document, whose `Display` is pinned too.
fn malformed_message(bytes: &[u8]) -> String {
    let error = match parse_json(bytes) {
        Err(error) => error,
        Ok(value) => panic!("{bytes:?} was read as {value:?}"),
    };
    match &error {
        DataError::Malformed {
            path: None,
            message,
        } => {
            assert_eq!(error.to_string(), format!("malformed document: {message}"));
            message.clone()
        }
        other => panic!("{bytes:?} did not fail as a pathless Malformed: {other:?}"),
    }
}

fn fixture_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/one_area_one_creature")
}

fn read_tree(root: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(dir: &Path, root: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            let kind = entry.file_type().unwrap();
            if kind.is_dir() {
                walk(&path, root, out);
            } else if kind.is_file() {
                let relative = path
                    .strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                out.insert(relative, std::fs::read(&path).unwrap());
            }
        }
    }
    let mut files = BTreeMap::new();
    walk(root, root, &mut files);
    files
}

#[test]
fn reads_every_kind() {
    let bytes = br#"{"a":[null,true,-1,9223372036854775807,9223372036854775808,"x"],"b":{}}"#;
    let value = parse_json(bytes).unwrap();
    let expected = JsonValue::Map(BTreeMap::from([
        (
            "a".to_string(),
            JsonValue::List(vec![
                JsonValue::Null,
                JsonValue::Bool(true),
                JsonValue::Integer(-1),
                JsonValue::Integer(i64::MAX),
                JsonValue::Unsigned(9_223_372_036_854_775_808),
                JsonValue::Text("x".to_string()),
            ]),
        ),
        ("b".to_string(), JsonValue::Map(BTreeMap::new())),
    ]));
    assert_eq!(value, expected);
    assert_eq!(
        canonical_json(&value).unwrap(),
        b"{\n  \"a\": [\n    null,\n    true,\n    -1,\n    9223372036854775807,\n    9223372036854775808,\n    \"x\"\n  ],\n  \"b\": {}\n}\n"
    );
}

#[test]
fn reads_fractions_as_text() {
    assert_eq!(
        parse_json(br#"[1.5,-0.25,10.0,0.0,"1.5",3]"#).unwrap(),
        JsonValue::List(vec![
            JsonValue::Decimal("1.5".to_string()),
            JsonValue::Decimal("-0.25".to_string()),
            JsonValue::Decimal("10.0".to_string()),
            JsonValue::Decimal("0.0".to_string()),
            JsonValue::Text("1.5".to_string()),
            JsonValue::Integer(3),
        ])
    );
    assert_eq!(
        parse_json(br#"{"at":[1.5,0,0]}"#).unwrap(),
        JsonValue::Map(BTreeMap::from([(
            "at".to_string(),
            JsonValue::List(vec![
                JsonValue::Decimal("1.5".to_string()),
                JsonValue::Integer(0),
                JsonValue::Integer(0),
            ]),
        )]))
    );
    let long = b"0.1234567890123456789012345678901234567890";
    assert_eq!(
        parse_json(long).unwrap(),
        JsonValue::Decimal("0.1234567890123456789012345678901234567890".to_string())
    );
    assert_eq!(
        canonical_json(&JsonValue::Decimal("1.5".to_string())).unwrap(),
        b"\"1.5\"\n"
    );
}

#[test]
fn refuses_what_documents_refuse() {
    let cases: &[(&[u8], &str)] = &[
        (b"[1e3]", "number with an exponent at byte 1"),
        (b"[1E3]", "number with an exponent at byte 1"),
        (b"[1.5e2]", "number with an exponent at byte 1"),
        (b"[-0]", "negative zero at byte 1"),
        (b"[-0.0]", "negative zero at byte 1"),
        (b"[-0.000]", "negative zero at byte 1"),
        (b"[01]", "invalid number at byte 1"),
        (b"[1.]", "invalid number at byte 1"),
        (b"[-]", "invalid number at byte 1"),
        (b"[1.e2]", "invalid number at byte 1"),
        (b"[.5]", "expected a value at byte 1"),
        (b"[+1]", "expected a value at byte 1"),
        (b"[18446744073709551616]", "integer out of range at byte 1"),
        (b"[-9223372036854775809]", "integer out of range at byte 1"),
        (br#"{"a":1,"a":2}"#, "duplicate key \"a\" at byte 7"),
        (b"[1] x", "trailing characters at byte 4"),
        (b"", "unexpected end of input at byte 0"),
        (b"[1,]", "expected a value at byte 3"),
        (b"[1 2]", "expected , or ] at byte 3"),
        (br#"{"a" 1}"#, "expected : at byte 5"),
        (br#"{"a":1,}"#, "expected a string key at byte 7"),
        (br#"{1:2}"#, "expected a string key at byte 1"),
        (br#""\ud800""#, "lone surrogate at byte 1"),
        (br#""\x""#, "invalid string escape at byte 1"),
        (b"\"a\n\"", "control character in string at byte 2"),
    ];
    for &(bytes, message) in cases {
        assert_eq!(malformed_message(bytes), message, "{bytes:?}");
    }
    let deep = vec![b'['; 128];
    assert_eq!(
        malformed_message(&deep),
        "nesting deeper than 127 at byte 127"
    );
    assert_eq!(
        malformed_message(&[0xff]),
        "invalid utf-8 sequence of 1 bytes from index 0"
    );

    assert_eq!(parse_json(b"[]").unwrap(), JsonValue::List(Vec::new()));
    let mut nested = vec![b'['; 127];
    nested.extend(std::iter::repeat_n(b']', 127));
    assert!(parse_json(&nested).is_ok(), "127 brackets are accepted");
    assert_eq!(
        parse_json(b"[0,-1,-9223372036854775808]").unwrap(),
        JsonValue::List(vec![
            JsonValue::Integer(0),
            JsonValue::Integer(-1),
            JsonValue::Integer(i64::MIN),
        ])
    );
}

#[test]
fn agrees_with_the_document_reader() {
    let agreeing: &[&[u8]] = &[
        b" \t\r\n[ 1 , 2 ]\n",
        "\"é😀\\n\\t\\/\"".as_bytes(),
        b"[[[[{\"a\":[1,2,{}]}]]]]",
        b"-1",
        b"0",
        b"9223372036854775808",
        br#"{"b":1,"a":2}"#,
    ];
    for bytes in agreeing {
        let document =
            canonical_json(&serde_json::from_slice::<serde_json::Value>(bytes).unwrap()).unwrap();
        let scanned = canonical_json(&parse_json(bytes).unwrap()).unwrap();
        assert_eq!(scanned, document, "{bytes:?}");
    }

    let refusing: &[&[u8]] = &[
        b"[1,]",
        br#"{"a":1,}"#,
        br#""\ud800""#,
        br#""\x""#,
        b"\"a\n\"",
        b"[1 2]",
        b"tru",
        b"nul",
        b"{",
        b"",
    ];
    for bytes in refusing {
        assert!(
            serde_json::from_slice::<serde_json::Value>(bytes).is_err(),
            "{bytes:?}"
        );
        assert!(parse_json(bytes).is_err(), "{bytes:?}");
    }
    let mut deep_open = vec![b'['; 128];
    deep_open.extend(std::iter::repeat_n(b']', 128));
    assert!(serde_json::from_slice::<serde_json::Value>(&deep_open).is_err());
    assert!(parse_json(&deep_open).is_err());

    let mut nested = vec![b'['; 127];
    nested.extend(std::iter::repeat_n(b']', 127));
    let document =
        canonical_json(&serde_json::from_slice::<serde_json::Value>(&nested).unwrap()).unwrap();
    let scanned = canonical_json(&parse_json(&nested).unwrap()).unwrap();
    assert_eq!(scanned, document);
}

#[test]
fn documents_still_refuse_fractions() {
    let value = serde_json::from_str::<serde_json::Value>("1.5").unwrap();
    assert!(matches!(
        canonical_json(&value),
        Err(DataError::Malformed { path: None, .. })
    ));
    assert_eq!(
        parse_json(b"1.5").unwrap(),
        JsonValue::Decimal("1.5".to_string())
    );
}

#[test]
fn fixture_round_trips() {
    let files = read_tree(&fixture_root());
    assert_eq!(files.len(), 10, "the valid fixture has ten files");
    for (path, bytes) in &files {
        let value = parse_json(bytes).unwrap_or_else(|error| panic!("{path}: {error}"));
        assert_eq!(
            &canonical_json(&value).unwrap(),
            bytes,
            "{path} does not round-trip"
        );
    }
}

#[test]
fn kind_words() {
    let words = [
        "campaign",
        "world",
        "area",
        "creature",
        "item",
        "dialogue",
        "quest",
        "faction",
        "placement",
        "graph",
        "node",
        "dialogue_node",
        "quest_state",
        "ruleset",
        "ability",
        "outcome_table",
        "encounter",
        "effect",
        "prop",
    ];
    assert_eq!(ObjectKind::OutcomeTable.word(), "outcome_table");
    assert_eq!(ObjectKind::DialogueNode.word(), "dialogue_node");
    assert_eq!(ObjectKind::Prop.word(), "prop");
    for (kind, word) in [
        ObjectKind::Campaign,
        ObjectKind::World,
        ObjectKind::Area,
        ObjectKind::Creature,
        ObjectKind::Item,
        ObjectKind::Dialogue,
        ObjectKind::Quest,
        ObjectKind::Faction,
        ObjectKind::Placement,
        ObjectKind::Graph,
        ObjectKind::Node,
        ObjectKind::DialogueNode,
        ObjectKind::QuestState,
        ObjectKind::Ruleset,
        ObjectKind::Ability,
        ObjectKind::OutcomeTable,
        ObjectKind::Encounter,
        ObjectKind::Effect,
        ObjectKind::Prop,
    ]
    .into_iter()
    .zip(words)
    {
        assert_eq!(kind.word(), word);
        assert_eq!(ObjectKind::from_word(word), Some(kind));
    }
    assert_eq!(ObjectKind::from_word("outcome-table"), None);
    assert_eq!(ObjectKind::from_word("Creature"), None);
}
