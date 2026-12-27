//! T167d: typed placement overrides, placement tags and `crpg.placements/2`
//! (ADR-0038 D6, D7). Every case runs in memory on the valid fixture.
#![forbid(unsafe_code)]
mod support;

use crpg_core::Ulid;
use crpg_data::*;
use serde_json::{json, Value};
use std::collections::BTreeMap;

type Files = BTreeMap<SourcePath, Vec<u8>>;

/// The `/placements/0/overrides/` prefix every override finding sits under.
const P: &str = "/placements/0/overrides/";
const PLACEMENTS: &str = "areas/start/placements.json";
const CREATURE: &str = "00000000000000000000000004";

fn engine() -> semver::Version {
    "0.1.0".parse().unwrap()
}
fn path(s: &str) -> SourcePath {
    s.parse().unwrap()
}
fn id(n: u128) -> Ulid {
    Ulid::from_u128(n)
}
fn esc(key: &str) -> String {
    key.replace('~', "~0").replace('/', "~1")
}

fn edit_json(files: &mut Files, name: &str, change: impl FnOnce(&mut Value)) {
    let key = path(name);
    let mut value: Value = serde_json::from_slice(&files[&key]).unwrap();
    change(&mut value);
    files.insert(key, canonical_json(&value).unwrap());
}

fn findings(files: &Files) -> Vec<Diagnostic> {
    validate(&load_campaign(files, &engine()).unwrap())
}

/// The valid fixture whose only placement carries `overrides`.
fn with_overrides(overrides: Value) -> Files {
    let mut files = support::fixture_files();
    edit_json(&mut files, PLACEMENTS, |value| {
        value["placements"][0]["overrides"] = overrides;
    });
    files
}

/// Findings of the fixture whose placement overrides exactly one `key: value`.
fn one(key: &str, value: Value) -> Vec<Diagnostic> {
    findings(&with_overrides(json!({ key: value })))
}

fn only(found: Vec<Diagnostic>, code: DiagnosticCode, pointer: &str, message: &str) {
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].code, code, "{found:?}");
    assert_eq!(
        found[0].file.as_ref().map(SourcePath::as_str),
        Some(PLACEMENTS)
    );
    assert_eq!(found[0].pointer, pointer, "{found:?}");
    assert_eq!(found[0].message, message, "{found:?}");
}

fn migrate(mut value: Value) -> Result<Value, DataError> {
    migrate_document(&mut value)?;
    Ok(value)
}

fn placements_v1(overrides: Value) -> Value {
    json!({
        "schema": "crpg.placements/1",
        "area": id(3).to_string(),
        "placements": [{
            "id": id(5).to_string(),
            "slug": "spawn",
            "name": "fixture.spawn",
            "prefab": id(4).to_string(),
            "transform": {
                "position": [0, 0, 0],
                "rotation": [0, 0, 0],
                "scale": [65536, 65536, 65536]
            },
            "overrides": overrides
        }]
    })
}

fn overrides_of(value: &Value) -> Value {
    value["placements"][0]["overrides"].clone()
}

fn item_doc(n: u128) -> Document {
    Document::Item(Item {
        id: id(n),
        slug: "item".into(),
        name: "fixture.creature".into(),
        note: None,
        stats: BTreeMap::new(),
        tags: Vec::new(),
        model: None,
        equip: None,
    })
}

fn prop_doc(n: u128) -> Document {
    Document::Prop(Prop {
        id: id(n),
        slug: "barrel".into(),
        name: "fixture.creature".into(),
        note: None,
        tags: Vec::new(),
        model: None,
    })
}

/// Adds `key` to `assets/assets.lock` and repairs the digest in `campaign.lock`.
fn lock_asset(files: &mut Files, key: &str) {
    let lock_path = path("assets/assets.lock");
    let Document::AssetsLock(mut lock) = read_document(&files[&lock_path]).unwrap() else {
        panic!("assets lock")
    };
    lock.assets.insert(
        path(key),
        AssetRecord {
            hash: Digest::from_bytes([7; 32]),
            import: BTreeMap::new(),
        },
    );
    let digest = assets_lock_digest(&lock).unwrap();
    files.insert(
        lock_path,
        write_document(&Document::AssetsLock(lock)).unwrap(),
    );
    let campaign_lock = path("campaign.lock");
    let Document::CampaignLock(mut campaign) = read_document(&files[&campaign_lock]).unwrap()
    else {
        panic!("campaign lock")
    };
    campaign.assets_lock = digest;
    files.insert(
        campaign_lock,
        write_document(&Document::CampaignLock(campaign)).unwrap(),
    );
}

#[test]
fn override_round_trip() {
    // O1: typed overrides and tags survive byte for byte.
    let bytes = canonical_json(&json!({
        "schema": "crpg.placements/2",
        "area": id(3).to_string(),
        "placements": [{
            "id": id(5).to_string(),
            "slug": "spawn",
            "name": "fixture.spawn",
            "prefab": id(4).to_string(),
            "tags": ["guard"],
            "transform": {
                "position": [0, 0, 0],
                "rotation": [0, 0, 0],
                "scale": [65536, 65536, 65536]
            },
            "overrides": {"/faction": null, "/stats/health": 1310720}
        }]
    }))
    .unwrap();
    let document = read_document(&bytes).unwrap();
    let Document::Placements(placements) = &document else {
        panic!("placements")
    };
    assert_eq!(placements.placements[0].tags, vec!["guard".to_string()]);
    assert_eq!(
        placements.placements[0].overrides,
        BTreeMap::from([
            ("/faction".to_string(), OverrideValue::Null),
            ("/stats/health".to_string(), OverrideValue::Integer(1310720)),
        ])
    );
    assert_eq!(write_document(&document).unwrap(), bytes);

    // Every other JSON shape an override may hold round-trips too.
    let shapes = canonical_json(&json!({
        "schema": "crpg.placements/2",
        "area": id(3).to_string(),
        "placements": [{
            "id": id(5).to_string(),
            "slug": "spawn",
            "name": "fixture.spawn",
            "prefab": id(4).to_string(),
            "transform": {
                "position": [0, 0, 0],
                "rotation": [0, 0, 0],
                "scale": [65536, 65536, 65536]
            },
            "overrides": {"/a": {"k": [true, "x", null, -5]}, "/b": false}
        }]
    }))
    .unwrap();
    assert_eq!(
        write_document(&read_document(&shapes).unwrap()).unwrap(),
        shapes
    );

    // `{}` with no tags keeps its bytes and writes no `tags`.
    let fixture = support::fixture_files()[&path(PLACEMENTS)].clone();
    let document = read_document(&fixture).unwrap();
    let Document::Placements(placements) = &document else {
        panic!("placements")
    };
    assert!(placements.placements[0].overrides.is_empty());
    assert!(placements.placements[0].tags.is_empty());
    let written = write_document(&document).unwrap();
    assert_eq!(written, fixture);
    let value: Value = serde_json::from_slice(&written).unwrap();
    assert!(value["placements"][0].get("tags").is_none());

    // Control: an explicit empty `tags` is read as none and not written back.
    let mut with_empty: Value = serde_json::from_slice(&fixture).unwrap();
    with_empty["placements"][0]["tags"] = json!([]);
    let read = read_document(&canonical_json(&with_empty).unwrap()).unwrap();
    assert_eq!(write_document(&read).unwrap(), fixture);
}

#[test]
fn placements_migration() {
    let old = placements_v1(json!({
        "health": {"type": "fixed", "value": 1310720},
        "a/b~c": {"type": "object_ref", "value": id(9).to_string()},
        "letter": {"type": "object_ref", "value": id(10).to_string()},
        "deep": {"type": "list", "value": [
            {"type": "text", "value": "x"},
            {"type": "map", "value": {"k": {"type": "bool", "value": true}}}
        ]}
    }));
    let migrated = migrate(old.clone()).unwrap();
    assert_eq!(migrated["schema"], json!("crpg.placements/2"));
    assert_eq!(
        overrides_of(&migrated),
        json!({
            "/a~1b~0c": id(9).to_string(),
            "/deep": ["x", {"k": true}],
            "/health": 1310720,
            "/letter": id(10).to_string()
        })
    );
    // The id keeps its uppercase letter (`...0A`, not `...0a`).
    assert_eq!(
        migrated["placements"][0]["overrides"]["/letter"],
        json!("0000000000000000000000000A")
    );
    assert!(migrated["placements"][0].get("tags").is_none());
    // Everything but `schema` and `overrides` is untouched.
    let mut rest = migrated.clone();
    rest["placements"][0]["overrides"] = old["placements"][0]["overrides"].clone();
    rest["schema"] = json!("crpg.placements/1");
    assert_eq!(rest, old);

    // Lossless integers: Unsigned above i64::MAX, Integer at both i64 limits.
    let bounds = migrate(placements_v1(json!({
        "big": {"type": "unsigned", "value": 18446744073709551615u64},
        "max": {"type": "unsigned", "value": 9223372036854775807u64},
        "min": {"type": "integer", "value": -9223372036854775808i64}
    })))
    .unwrap();
    assert_eq!(
        overrides_of(&bounds),
        json!({
            "/big": 18446744073709551615u64,
            "/max": 9223372036854775807u64,
            "/min": -9223372036854775808i64
        })
    );
    let bytes = canonical_json(&bounds).unwrap();
    let document = read_document(&bytes).unwrap();
    let Document::Placements(placements) = &document else {
        panic!("placements")
    };
    assert_eq!(
        placements.placements[0].overrides,
        BTreeMap::from([
            ("/big".to_string(), OverrideValue::Unsigned(u64::MAX)),
            ("/max".to_string(), OverrideValue::Integer(i64::MAX)),
            ("/min".to_string(), OverrideValue::Integer(i64::MIN)),
        ])
    );
    assert_eq!(write_document(&document).unwrap(), bytes);

    // Every placement migrates, not only the first.
    let mut two = placements_v1(json!({"health": {"type": "fixed", "value": 1}}));
    let mut second = two["placements"][0].clone();
    second["id"] = json!(id(6).to_string());
    second["slug"] = json!("second");
    second["overrides"] = json!({"a/b": {"type": "text", "value": "y"}});
    two["placements"].as_array_mut().unwrap().push(second);
    let two = migrate(two).unwrap();
    assert_eq!(two["placements"][0]["overrides"], json!({"/health": 1}));
    assert_eq!(two["placements"][1]["overrides"], json!({"/a~1b": "y"}));
    assert_eq!(two["placements"][1]["slug"], json!("second"));

    // Control: `{}` is unchanged and gains no `tags`.
    let empty = migrate(placements_v1(json!({}))).unwrap();
    assert_eq!(overrides_of(&empty), json!({}));
    assert!(empty["placements"][0].get("tags").is_none());

    // A value that is not a tagged `DataValue` fails the step; callers see the
    // dispatcher's message (T167 Reading 16).
    for bad in [json!(5), json!({"type": "fixed"})] {
        match migrate(placements_v1(json!({"health": bad}))) {
            Err(DataError::Malformed { message, .. }) => {
                assert_eq!(message, "migration step failed")
            }
            other => panic!("expected Malformed, got {other:?}"),
        }
    }

    // The /2 output migrates to itself; /3 is not supported.
    assert_eq!(migrate(migrated.clone()).unwrap(), migrated);
    let mut future = migrated;
    future["schema"] = json!("crpg.placements/3");
    assert!(matches!(
        migrate(future),
        Err(DataError::UnsupportedSchema { .. })
    ));
}

#[test]
fn unknown_fields() {
    for key in [
        "/stats",
        "/stats/a/b",
        "/name",
        "/tags",
        "/id",
        "/slug",
        "/_note",
        "stats/health",
        "/inventory/0",
    ] {
        let found = one(key, json!(1));
        only(
            found,
            DiagnosticCode::UnknownOverrideField,
            &format!("{P}{}", esc(key)),
            &format!("unknown override field {key} for creature {CREATURE}"),
        );
    }
    // The pointer for `/name` is the contract's example, spelled out.
    let found = one("/name", json!(1));
    assert_eq!(found[0].pointer, "/placements/0/overrides/~1name");
    assert_eq!(
        found[0].suggested_fix.as_deref(),
        Some("override one of /stats/<key>, /faction, /inventory, /model; change name, tags or identity on the placement itself")
    );

    // Controls: a stat the creature has, and one it lacks, are both fine.
    assert_eq!(one("/stats/health", json!(1310720)), Vec::new());
    assert_eq!(one("/stats/might", json!(65536)), Vec::new());
}

#[test]
fn unknown_fields_name_their_prefab_kind() {
    // Item and prop prefabs list their own fields in the suggested fix.
    for (document, file, kind, fix) in [
        (
            item_doc(21),
            "items/item.json",
            "item",
            "override one of /stats/<key>, /model; change name, tags or identity on the placement itself",
        ),
        (
            prop_doc(20),
            "props/barrel.json",
            "prop",
            "override /model; change name, tags or identity on the placement itself",
        ),
    ] {
        let prefab = match &document {
            Document::Item(v) => v.id,
            Document::Prop(v) => v.id,
            _ => unreachable!(),
        };
        let mut files = with_overrides(json!({"/faction": null}));
        files.insert(path(file), write_document(&document).unwrap());
        edit_json(&mut files, PLACEMENTS, |value| {
            value["placements"][0]["prefab"] = json!(prefab.to_string());
        });
        let found = findings(&files);
        only(
            found.clone(),
            DiagnosticCode::UnknownOverrideField,
            "/placements/0/overrides/~1faction",
            &format!("unknown override field /faction for {kind} {prefab}"),
        );
        assert_eq!(found[0].suggested_fix.as_deref(), Some(fix));

        // `/inventory` belongs to creatures alone.
        edit_json(&mut files, PLACEMENTS, |value| {
            value["placements"][0]["overrides"] = json!({"/inventory": []});
        });
        only(
            findings(&files),
            DiagnosticCode::UnknownOverrideField,
            "/placements/0/overrides/~1inventory",
            &format!("unknown override field /inventory for {kind} {prefab}"),
        );

        // Control: `/model` is accepted by every prefab kind (and judged as a
        // missing asset here, not an unknown field).
        edit_json(&mut files, PLACEMENTS, |value| {
            value["placements"][0]["overrides"] = json!({"/model": "assets/x.glb"});
        });
        let found = findings(&files);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].code, DiagnosticCode::MissingAsset);
    }

    // An item accepts `/stats/<key>`; a prop does not.
    let mut files = with_overrides(json!({"/stats/health": 65536}));
    files.insert(
        path("items/item.json"),
        write_document(&item_doc(21)).unwrap(),
    );
    edit_json(&mut files, PLACEMENTS, |value| {
        value["placements"][0]["prefab"] = json!(id(21).to_string());
    });
    assert_eq!(findings(&files), Vec::new());
    files.insert(
        path("props/barrel.json"),
        write_document(&prop_doc(20)).unwrap(),
    );
    edit_json(&mut files, PLACEMENTS, |value| {
        value["placements"][0]["prefab"] = json!(id(20).to_string());
    });
    let found = findings(&files);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].code, DiagnosticCode::UnknownOverrideField);
}

#[test]
fn override_key_escaping() {
    // `/stats/a~0b` is a valid pointer to the stat `a~b`.
    only(
        one("/stats/a~0b", json!("x")),
        DiagnosticCode::OverrideTypeMismatch,
        "/placements/0/overrides/~1stats~1a~00b",
        &format!("override /stats/a~0b for creature {CREATURE} expects fixed, found text"),
    );
    // `/stats/a~1b` is a valid pointer to the stat `a/b`.
    only(
        one("/stats/a~1b", json!("x")),
        DiagnosticCode::OverrideTypeMismatch,
        "/placements/0/overrides/~1stats~1a~01b",
        &format!("override /stats/a~1b for creature {CREATURE} expects fixed, found text"),
    );
    // `~` not followed by 0 or 1 is not a valid pointer at all.
    only(
        one("/stats/a~b", json!(1)),
        DiagnosticCode::UnknownOverrideField,
        "/placements/0/overrides/~1stats~1a~0b",
        &format!("unknown override field /stats/a~b for creature {CREATURE}"),
    );
    // Control: the valid escaped pointer with a fitting value is clean.
    assert_eq!(one("/stats/a~0b", json!(65536)), Vec::new());
}

#[test]
fn type_mismatches() {
    let mismatch = |key: &str, value: Value, expected: &str, found: &str| {
        only(
            one(key, value),
            DiagnosticCode::OverrideTypeMismatch,
            &format!("{P}{}", esc(key)),
            &format!("override {key} for creature {CREATURE} expects {expected}, found {found}"),
        );
    };
    mismatch("/stats/health", json!("ten"), "fixed", "text");
    mismatch("/stats/health", json!(null), "fixed", "null");
    mismatch("/stats/health", json!(true), "fixed", "bool");
    mismatch("/stats/health", json!([1]), "fixed", "list");
    mismatch("/stats/health", json!({"a": 1}), "fixed", "map");
    mismatch(
        "/stats/health",
        json!(2147483648u64),
        "fixed",
        "integer out of range",
    );
    mismatch(
        "/stats/health",
        json!(-2147483649i64),
        "fixed",
        "integer out of range",
    );
    mismatch(
        "/stats/health",
        json!(18446744073709551615u64),
        "fixed",
        "integer out of range",
    );
    mismatch("/faction", json!(5), "object id or null", "integer");
    mismatch(
        "/faction",
        json!("x"),
        "object id or null",
        "text that is not an object id",
    );
    mismatch(
        "/inventory",
        json!(["x"]),
        "list of object ids",
        "list with an item that is not an object id",
    );
    mismatch("/inventory", json!(null), "list of object ids", "null");
    mismatch("/model", json!(5), "asset key", "integer");
    // A null model is no asset key either.
    mismatch("/model", json!(null), "asset key", "null");
    // `Unsigned` (above i64::MAX) is worded `integer` on every non-Fixed field.
    mismatch("/faction", json!(u64::MAX), "object id or null", "integer");
    mismatch("/model", json!(u64::MAX), "asset key", "integer");
    mismatch(
        "/inventory",
        json!([u64::MAX]),
        "list of object ids",
        "list with an item that is not an object id",
    );

    // The suggested fix is the contract's text (Errors table).
    let found = one("/stats/health", json!("ten"));
    assert_eq!(
        found[0].suggested_fix.as_deref(),
        Some("write the value in the field's own shape")
    );

    // Controls: the extremes of `i32`, a null faction and an empty list fit.
    assert_eq!(one("/stats/health", json!(2147483647)), Vec::new());
    assert_eq!(one("/stats/health", json!(-2147483648i64)), Vec::new());
    assert_eq!(one("/faction", json!(null)), Vec::new());
    assert_eq!(one("/inventory", json!([])), Vec::new());
}

#[test]
fn override_references() {
    only(
        one("/faction", json!(id(9000).to_string())),
        DiagnosticCode::DanglingReference,
        "/placements/0/overrides/~1faction",
        &format!("dangling placement override reference to {}", id(9000)),
    );
    only(
        one("/faction", json!(id(2).to_string())),
        DiagnosticCode::WrongReferenceKind,
        "/placements/0/overrides/~1faction",
        &format!(
            "wrong kind for placement override reference to {}: found world, expected faction",
            id(2)
        ),
    );
    only(
        one("/inventory", json!([id(4).to_string()])),
        DiagnosticCode::WrongReferenceKind,
        "/placements/0/overrides/~1inventory/0",
        &format!(
            "wrong kind for placement override reference to {}: found creature, expected item",
            id(4)
        ),
    );
    // Control: a null faction is no reference.
    assert_eq!(one("/faction", json!(null)), Vec::new());

    // Each list item is checked at its own index: a good item at 0, a bad one at 1.
    let mut files = with_overrides(json!({"/inventory": [id(21).to_string(), id(4).to_string()]}));
    files.insert(
        path("items/item.json"),
        write_document(&item_doc(21)).unwrap(),
    );
    edit_json(&mut files, PLACEMENTS, |value| {
        // The creature prefab accepts `/inventory`; keep it as the prefab.
        value["placements"][0]["prefab"] = json!(id(4).to_string());
    });
    only(
        findings(&files),
        DiagnosticCode::WrongReferenceKind,
        "/placements/0/overrides/~1inventory/1",
        &format!(
            "wrong kind for placement override reference to {}: found creature, expected item",
            id(4)
        ),
    );

    // A value that does not fit is one mismatch and contributes no reference.
    let found = one("/inventory", json!([id(9000).to_string(), 5]));
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].code, DiagnosticCode::OverrideTypeMismatch);
}

#[test]
fn override_model() {
    only(
        one("/model", json!("assets/x.glb")),
        DiagnosticCode::MissingAsset,
        "/placements/0/overrides/~1model",
        "asset key \"assets/x.glb\" is not in assets.lock",
    );

    // Control: the same override with the key locked is clean.
    let mut files = with_overrides(json!({"/model": "assets/x.glb"}));
    lock_asset(&mut files, "assets/x.glb");
    assert_eq!(findings(&files), Vec::new());
}

#[test]
fn unresolved_prefab_suppresses() {
    let mut files = with_overrides(json!({"/nonsense": 1}));
    edit_json(&mut files, PLACEMENTS, |value| {
        value["placements"][0]["prefab"] = json!(id(9000).to_string());
    });
    let found = findings(&files);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].code, DiagnosticCode::DanglingReference);
    assert_eq!(found[0].pointer, "/placements/0/prefab");

    // A prefab of a non-prefab kind (a world) suppresses the same way, and
    // contributes no override occurrence either.
    let mut files = with_overrides(json!({"/nonsense": 1, "/faction": id(9000).to_string()}));
    edit_json(&mut files, PLACEMENTS, |value| {
        value["placements"][0]["prefab"] = json!(id(2).to_string());
    });
    let found = findings(&files);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].code, DiagnosticCode::WrongReferenceKind);
    assert_eq!(found[0].pointer, "/placements/0/prefab");
    let loaded = load_campaign(&files, &engine()).unwrap();
    let report: Value =
        serde_json::from_slice(&explain_object(&loaded, id(5)).unwrap().unwrap()).unwrap();
    assert!(!report["outbound"]
        .as_array()
        .unwrap()
        .iter()
        .any(|edge| edge["target"] == json!(id(9000).to_string())));
}

#[test]
fn override_edges() {
    let faction = write_document(&Document::Faction(Faction {
        id: id(30),
        slug: "wolves".into(),
        name: "fixture.creature".into(),
        note: None,
        relations: Vec::new(),
    }))
    .unwrap();
    let outbound = |files: &Files| -> Vec<Value> {
        let loaded = load_campaign(files, &engine()).unwrap();
        let report: Value =
            serde_json::from_slice(&explain_object(&loaded, id(5)).unwrap().unwrap()).unwrap();
        report["outbound"].as_array().unwrap().clone()
    };

    let mut files = with_overrides(json!({"/faction": id(30).to_string()}));
    files.insert(path("factions/wolves.json"), faction.clone());
    assert_eq!(findings(&files), Vec::new());
    let edges = outbound(&files);
    let edge = edges
        .iter()
        .find(|edge| edge["pointer"] == json!("/placements/0/overrides/~1faction"))
        .expect("override edge");
    assert_eq!(edge["target"], json!(id(30).to_string()));
    assert_eq!(edge["source"], json!(id(5).to_string()));

    // Control: a fixed-point override is no edge; only the prefab edge remains.
    let mut files = with_overrides(json!({"/stats/health": 1310720}));
    files.insert(path("factions/wolves.json"), faction);
    let edges = outbound(&files);
    assert_eq!(edges.len(), 1, "{edges:?}");
    assert_eq!(edges[0]["pointer"], json!("/placements/0/prefab"));
}

/// Prefab properties no placement may override, each refused on purpose
/// (T171a1 Reading 15): a different equip block is a different prefab.
const PREFAB_ONLY: [(&str, &str); 1] = [("item.schema.json", "equip")];

/// Reading 9's coverage rule: every prefab property is the placement's own or
/// reachable by an accepted override pointer, and none is both; a property in
/// the closed `prefab_only` list must be neither, and must exist in the schema.
fn check_coverage(
    prefab_props: &[String],
    placement_props: &[String],
    prefab_only: &[&str],
    accepted: &dyn Fn(&str) -> bool,
) -> Result<(), String> {
    for listed in prefab_only {
        if !prefab_props.iter().any(|p| p == listed) {
            return Err(format!(
                "{listed}: listed as prefab-only but not a property"
            ));
        }
    }
    for property in prefab_props.iter().filter(|p| p.as_str() != "schema") {
        let own = placement_props.contains(property);
        let overridable = accepted(property);
        if prefab_only.contains(&property.as_str()) {
            if own || overridable {
                return Err(format!(
                    "{property}: own={own} overridable={overridable}, expected a refused prefab-only property"
                ));
            }
            continue;
        }
        if own == overridable {
            return Err(format!(
                "{property}: own={own} overridable={overridable}, expected exactly one"
            ));
        }
    }
    Ok(())
}

fn schema_properties(schema: &str, root: &str) -> Vec<String> {
    let schemas = generated_schemas().unwrap();
    let value: Value = serde_json::from_slice(&schemas[schema]).unwrap();
    value
        .pointer(root)
        .unwrap()
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect()
}

/// Whether some override pointer starting at `property` is accepted for a prefab.
fn accepts(prefab: &Document, property: &str) -> bool {
    let (file, id_n) = match prefab {
        Document::Creature(_) => ("creatures/creature.json", 4),
        Document::Item(_) => ("items/item.json", 21),
        _ => ("props/barrel.json", 20),
    };
    // `stats` is overridden per entry, so probe one key below it too.
    [format!("/{property}"), format!("/{property}/probe")]
        .into_iter()
        .any(|pointer| {
            let mut files = with_overrides(json!({ pointer: null }));
            if !matches!(prefab, Document::Creature(_)) {
                files.insert(path(file), write_document(prefab).unwrap());
            }
            edit_json(&mut files, PLACEMENTS, |value| {
                value["placements"][0]["prefab"] = json!(id(id_n).to_string());
            });
            !findings(&files)
                .iter()
                .any(|d| d.code == DiagnosticCode::UnknownOverrideField)
        })
}

#[test]
fn override_table_covers_prefab_fields() {
    let placement_props = schema_properties("placement.schema.json", "/properties");
    assert_eq!(
        {
            let mut own = placement_props.clone();
            own.retain(|p| ["id", "slug", "name", "_note", "tags"].contains(&p.as_str()));
            own.sort();
            own
        },
        ["_note", "id", "name", "slug", "tags"]
    );
    let creature = Document::Creature(
        match read_document(&support::fixture_files()[&path("creatures/creature.json")]).unwrap() {
            Document::Creature(v) => v,
            _ => panic!("creature"),
        },
    );
    for (schema, prefab) in [
        ("creature.schema.json", creature),
        ("item.schema.json", item_doc(21)),
        ("prop.schema.json", prop_doc(20)),
    ] {
        let props = schema_properties(schema, "/oneOf/0/properties");
        let prefab_only: Vec<&str> = PREFAB_ONLY
            .iter()
            .filter(|(file, _)| *file == schema)
            .map(|(_, property)| *property)
            .collect();
        check_coverage(&props, &placement_props, &prefab_only, &|p| {
            accepts(&prefab, p)
        })
        .unwrap_or_else(|why| panic!("{schema}: {why}"));
        for listed in &prefab_only {
            assert!(!accepts(&prefab, listed), "{schema} {listed} is refused");
        }
        // A stale entry fails, and so does a listed property that is overridable.
        let stale = [prefab_only.as_slice(), &["nope"]].concat();
        assert!(
            check_coverage(&props, &placement_props, &stale, &|p| accepts(&prefab, p)).is_err(),
            "{schema}"
        );
        assert!(
            check_coverage(&props, &placement_props, &["model"], &|p| accepts(
                &prefab, p
            ))
            .is_err(),
            "{schema}"
        );

        // Control: a property that is neither the placement's own nor
        // overridable fails the coverage rule.
        let mut extended = props.clone();
        extended.push("zz".into());
        assert!(
            check_coverage(&extended, &placement_props, &prefab_only, &|p| {
                accepts(&prefab, p)
            })
            .is_err(),
            "{schema}"
        );
    }
}

#[test]
fn effective_tags() {
    let mut files = support::fixture_files();
    edit_json(&mut files, PLACEMENTS, |value| {
        value["placements"][0]["tags"] = json!(["wolfpack", "guard"]);
    });
    let loaded = load_campaign(&files, &engine()).unwrap();
    let Document::Placements(placements) = &loaded.documents[&path(PLACEMENTS)] else {
        panic!("placements")
    };
    let placement = &placements.placements[0];
    let prefab = vec!["fixture".to_string(), "guard".to_string()];
    assert_eq!(
        placement.effective_tags(&prefab),
        vec![
            "fixture".to_string(),
            "guard".to_string(),
            "wolfpack".to_string()
        ]
    );

    // Control: both empty gives nothing.
    let bare = support::fixture_files();
    let loaded = load_campaign(&bare, &engine()).unwrap();
    let Document::Placements(placements) = &loaded.documents[&path(PLACEMENTS)] else {
        panic!("placements")
    };
    assert_eq!(
        placements.placements[0].effective_tags(&[]),
        Vec::<String>::new()
    );
}
