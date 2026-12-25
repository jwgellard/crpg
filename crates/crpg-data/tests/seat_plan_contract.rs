#![forbid(unsafe_code)]
//! T186 contract cases: the read-time seat-plan refusals with their precedence
//! (S3) and the generated schema shape (S8), written from the contract text.
use crpg_core::Ulid;
use crpg_data::{
    generated_schemas, load_campaign, read_document, write_document, Campaign, DataError, Document,
    PlayerSlot, SourcePath,
};
use serde_json::Value;
use std::path::{Path, PathBuf};

fn id(n: u128) -> Ulid {
    Ulid::from_u128(n)
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("campaigns/fixtures/combat_basic")
}

/// Fixture B's manifest.
fn manifest() -> Campaign {
    let bytes = std::fs::read(root().join("campaign.json")).unwrap();
    match read_document(&bytes).unwrap() {
        Document::Campaign(campaign) => campaign,
        _ => panic!("campaign"),
    }
}

fn slot(name: &str, controls: Vec<Ulid>) -> PlayerSlot {
    PlayerSlot {
        slot: name.into(),
        controls,
    }
}

/// `n` distinct placements that are never `u(14)`.
fn distinct(n: u128) -> Vec<Ulid> {
    (0..n).map(|i| id(1000 + i)).collect()
}

/// The write-side verdict: `Ok` or the `Malformed` message.
fn verdict(players: Vec<PlayerSlot>) -> Result<(), String> {
    let mut campaign = manifest();
    campaign.players = Some(players);
    match write_document(&Document::Campaign(campaign)) {
        Ok(_) => Ok(()),
        Err(DataError::Malformed { message, .. }) => Err(message),
        Err(other) => panic!("expected Malformed, got {other:?}"),
    }
}

const ZERO: &str = "campaign players must list at least one slot";
const MANY: &str = "campaign players lists more than 64 slots";
const GRAMMAR: &str = "must be 1-32 bytes of a-z and 0-9 joined by single hyphens";

fn grammar(name: &str) -> String {
    format!("player slot {name:?} {GRAMMAR}")
}
fn twice(name: &str) -> String {
    format!("player slot {name:?} appears twice")
}
fn too_many(name: &str) -> String {
    format!("player slot {name:?} controls more than 1024 placements")
}
fn shared(first: &str, second: &str) -> String {
    format!(
        "placement {} is controlled by player slots {first:?} and {second:?}",
        id(14)
    )
}

/// S3 (B-3): refusals, exact messages.
#[test]
fn players_read_time_refusals() {
    assert_eq!(verdict(vec![]), Err(ZERO.into()));
    let sixty_five: Vec<PlayerSlot> = (0..=64)
        .map(|i| slot(&format!("s{i}"), vec![id(1000 + i)]))
        .collect();
    assert_eq!(verdict(sixty_five), Err(MANY.into()));

    for bad in ["", "P1", "a--b", "-a", "a-", "a_b", &"a".repeat(33)] {
        assert_eq!(
            verdict(vec![slot(bad, vec![])]),
            Err(grammar(bad)),
            "{bad:?}"
        );
    }
    assert_eq!(
        verdict(vec![slot("p1", vec![]), slot("p1", vec![])]),
        Err(twice("p1"))
    );
    assert_eq!(
        verdict(vec![slot("p1", distinct(1025))]),
        Err(too_many("p1"))
    );
    assert_eq!(
        verdict(vec![slot("p1", vec![id(14)]), slot("p2", vec![id(14)])]),
        Err(shared("p1", "p2"))
    );
    assert_eq!(
        verdict(vec![slot("p1", vec![id(14), id(14)])]),
        Err(shared("p1", "p1"))
    );
}

/// S3 (B-3): accepted shapes, including empty `controls` (D87).
#[test]
fn players_read_time_accepts() {
    let sixty_four: Vec<PlayerSlot> = (0..64)
        .map(|i| slot(&format!("s{i}"), vec![id(1000 + i)]))
        .collect();
    assert_eq!(verdict(sixty_four), Ok(()));
    for ok in ["a", &"a".repeat(32), "a-1-b2"] {
        assert_eq!(verdict(vec![slot(ok, vec![id(14)])]), Ok(()), "{ok:?}");
    }
    assert_eq!(verdict(vec![slot("p1", distinct(1024))]), Ok(()));
    assert_eq!(verdict(vec![slot("p1", vec![])]), Ok(()));
    assert_eq!(
        verdict(vec![slot("p1", vec![]), slot("p2", vec![id(14)])]),
        Ok(())
    );
    // Empty controls survive a canonical round trip.
    let mut campaign = manifest();
    campaign.players = Some(vec![slot("gm", vec![])]);
    let document = Document::Campaign(campaign);
    let bytes = write_document(&document).unwrap();
    assert_eq!(read_document(&bytes).unwrap(), document);
}

/// S3 (B-3): precedence, one case per adjacent pair.
#[test]
fn players_read_time_precedence() {
    // (2) before (3): 65 slots whose first is "P1".
    let mut players: Vec<PlayerSlot> = (1..=64)
        .map(|i| slot(&format!("s{i}"), vec![id(1000 + i)]))
        .collect();
    players.insert(0, slot("P1", vec![]));
    assert_eq!(players.len(), 65);
    assert_eq!(verdict(players), Err(MANY.into()));
    // (1) is the only rule for an empty list, and runs first.
    assert_eq!(verdict(vec![]), Err(ZERO.into()));
    // (3) before (4).
    assert_eq!(
        verdict(vec![slot("P1", vec![]), slot("P1", vec![])]),
        Err(grammar("P1"))
    );
    // (3) before (6).
    assert_eq!(
        verdict(vec![slot("P1", distinct(1025))]),
        Err(grammar("P1"))
    );
    // (4) before (6).
    assert_eq!(
        verdict(vec![slot("p1", vec![id(14)]), slot("p1", distinct(1025))]),
        Err(twice("p1"))
    );
    // (4) before (7).
    assert_eq!(
        verdict(vec![slot("p1", vec![id(14)]), slot("p1", vec![id(14)])]),
        Err(twice("p1"))
    );
    // (6) before (7): 1025 controls whose last repeats the first.
    let mut repeats = distinct(1024);
    repeats.push(repeats[0]);
    assert_eq!(verdict(vec![slot("p1", repeats)]), Err(too_many("p1")));
    // Per slot in order, not rule by rule.
    assert_eq!(
        verdict(vec![slot("a", distinct(1025)), slot("B", vec![id(14)])]),
        Err(too_many("a"))
    );
}

/// The same refusals apply on the read path, not only on write.
#[test]
fn read_path_refuses_too() {
    let text = String::from_utf8(write_document(&Document::Campaign(manifest())).unwrap()).unwrap();
    let doc = text.replacen("\"requires\"", "\"players\": [],\n  \"requires\"", 1);
    assert!(doc.contains("\"players\": []"));
    match read_document(doc.as_bytes()) {
        Err(DataError::Malformed { message, .. }) => assert_eq!(message, ZERO),
        other => panic!("{other:?}"),
    }
    // And through the loader, so a bad plan never reaches `validate`.
    let mut files = std::collections::BTreeMap::new();
    fn walk(dir: &Path, base: &Path, out: &mut std::collections::BTreeMap<SourcePath, Vec<u8>>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let entry = entry.unwrap();
            let file = entry.path();
            if entry.file_type().unwrap().is_dir() {
                walk(&file, base, out);
            } else if file.file_name().unwrap() != ".gitattributes" {
                let relative = file
                    .strip_prefix(base)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                out.insert(relative.parse().unwrap(), std::fs::read(&file).unwrap());
            }
        }
    }
    walk(&root(), &root(), &mut files);
    files.insert("campaign.json".parse().unwrap(), doc.into_bytes());
    let engine = "0.1.0".parse().unwrap();
    assert!(matches!(
        load_campaign(&files, &engine),
        Err(DataError::Malformed { .. })
    ));
}

/// S8: the generated schemas carry both fields.
#[test]
fn schemas_carry_the_fields() {
    let schemas = generated_schemas().unwrap();
    let parse = |name: &str| -> Value { serde_json::from_slice(&schemas[name]).unwrap() };

    let campaign = parse("campaign.schema.json");
    let shape = &campaign["oneOf"][0];
    assert_eq!(
        shape["properties"]["players"]["items"]["$ref"],
        "#/$defs/PlayerSlot"
    );
    assert_eq!(
        shape["properties"]["players"]["type"],
        serde_json::json!(["array", "null"])
    );
    assert!(!shape["required"]
        .as_array()
        .unwrap()
        .contains(&Value::from("players")));
    let player = &campaign["$defs"]["PlayerSlot"];
    assert_eq!(player["additionalProperties"], false);
    assert_eq!(player["required"], serde_json::json!(["slot", "controls"]));
    assert_eq!(
        player["properties"]["controls"]["x-ref-kinds"],
        serde_json::json!(["placement"])
    );

    for name in [
        "world.schema.json",
        "graph.schema.json",
        "triggers.schema.json",
        "variables.schema.json",
    ] {
        let schema = parse(name);
        let decl = &schema["$defs"]["VarDecl"];
        assert_eq!(
            decl["properties"]["replicated"]["type"],
            serde_json::json!(["boolean", "null"]),
            "{name}"
        );
        assert!(
            !decl["required"]
                .as_array()
                .unwrap()
                .contains(&Value::from("replicated")),
            "{name}"
        );
    }
}
