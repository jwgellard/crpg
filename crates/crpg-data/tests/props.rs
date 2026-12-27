//! T167b: the `prop` prefab kind (`crpg.prop/1`) and the optional `model` asset
//! on creature, item and prop (ADR-0038 D2, D3).
#![forbid(unsafe_code)]
mod support;

use crpg_core::Ulid;
use crpg_data::*;
use serde_json::{json, Value};
use std::collections::BTreeMap;

type Files = BTreeMap<SourcePath, Vec<u8>>;

fn engine() -> semver::Version {
    "0.1.0".parse().unwrap()
}
fn path(s: &str) -> SourcePath {
    s.parse().unwrap()
}
fn id(n: u128) -> Ulid {
    Ulid::from_u128(n)
}

const PROP_BYTES: &[u8] = b"{\n  \"id\": \"0000000000000000000000000M\",\n  \"name\": \"fixture.creature\",\n  \"schema\": \"crpg.prop/1\",\n  \"slug\": \"barrel\",\n  \"tags\": []\n}\n";
const PROP_WITH_MODEL: &[u8] = b"{\n  \"id\": \"0000000000000000000000000M\",\n  \"model\": \"assets/models/barrel.glb\",\n  \"name\": \"fixture.creature\",\n  \"schema\": \"crpg.prop/1\",\n  \"slug\": \"barrel\",\n  \"tags\": []\n}\n";

fn prop(n: u128, slug: &str, model: Option<&str>) -> Document {
    Document::Prop(Prop {
        id: id(n),
        slug: slug.into(),
        name: "fixture.creature".into(),
        note: None,
        tags: Vec::new(),
        model: model.map(str::to_owned),
    })
}

fn with_documents(extra: &[(&str, Document)]) -> Files {
    let mut files = support::fixture_files();
    for (name, document) in extra {
        files.insert(path(name), write_document(document).unwrap());
    }
    files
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
fn prop_round_trip() {
    let Document::Prop(plain) = read_document(PROP_BYTES).unwrap() else {
        panic!("prop")
    };
    assert_eq!(plain.id, id(20));
    assert_eq!(plain.model, None);
    assert_eq!(
        write_document(&Document::Prop(plain)).unwrap(),
        PROP_BYTES.to_vec()
    );

    let Document::Prop(modelled) = read_document(PROP_WITH_MODEL).unwrap() else {
        panic!("prop")
    };
    assert_eq!(modelled.model.as_deref(), Some("assets/models/barrel.glb"));
    assert_eq!(
        write_document(&Document::Prop(modelled)).unwrap(),
        PROP_WITH_MODEL.to_vec()
    );

    // `tags` is required.
    let mut value: Value = serde_json::from_slice(PROP_BYTES).unwrap();
    value.as_object_mut().unwrap().remove("tags");
    assert!(matches!(
        read_document(&canonical_json(&value).unwrap()),
        Err(DataError::Malformed { .. })
    ));

    // An unknown field is refused.
    let mut value: Value = serde_json::from_slice(PROP_BYTES).unwrap();
    value["weight"] = json!(1);
    assert!(matches!(
        read_document(&canonical_json(&value).unwrap()),
        Err(DataError::Malformed { .. })
    ));

    // An explicit null model reads as absent and is never written back.
    let mut value: Value = serde_json::from_slice(PROP_BYTES).unwrap();
    value["model"] = Value::Null;
    let Document::Prop(nulled) = read_document(&canonical_json(&value).unwrap()).unwrap() else {
        panic!("prop")
    };
    assert_eq!(nulled.model, None);
    assert_eq!(
        write_document(&Document::Prop(nulled)).unwrap(),
        PROP_BYTES.to_vec()
    );
}

#[test]
fn prop_layout() {
    let files = with_documents(&[("props/barrel.json", prop(20, "barrel", None))]);
    let loaded = load_campaign(&files, &engine()).unwrap();
    assert_eq!(validate(&loaded), Vec::new());
    assert_eq!(serialize_campaign(&loaded).unwrap(), files);

    let misplaced = with_documents(&[("creatures/barrel.json", prop(20, "barrel", None))]);
    assert!(matches!(
        load_campaign(&misplaced, &engine()),
        Err(DataError::Layout { .. })
    ));

    assert!(matches!(
        campaign_document_path("props/barrel.json"),
        Ok(Some(_))
    ));
    // Control: another directory is not the props family.
    assert!(matches!(
        campaign_document_path("propz/barrel.json"),
        Ok(None)
    ));
}

#[test]
fn prop_is_a_prefab() {
    let mut files = with_documents(&[("props/barrel.json", prop(20, "barrel", None))]);
    edit_json(&mut files, "areas/start/placements.json", |value| {
        value["placements"][0]["prefab"] = json!(id(20).to_string());
    });
    let loaded = load_campaign(&files, &engine()).unwrap();
    assert_eq!(validate(&loaded), Vec::new());
    let report: Value =
        serde_json::from_slice(&explain_object(&loaded, id(20)).unwrap().unwrap()).unwrap();
    assert_eq!(report["kind"], json!("prop"));
    let inbound = report["inbound"].as_array().unwrap();
    assert_eq!(inbound.len(), 1);
    assert_eq!(inbound[0]["pointer"], json!("/placements/0/prefab"));

    // Control: a world is not a prefab.
    let mut wrong = with_documents(&[("props/barrel.json", prop(20, "barrel", None))]);
    edit_json(&mut wrong, "areas/start/placements.json", |value| {
        value["placements"][0]["prefab"] = json!(id(2).to_string());
    });
    let found = findings(&wrong);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].code, DiagnosticCode::WrongReferenceKind);
    assert_eq!(found[0].pointer, "/placements/0/prefab");
    assert_eq!(
        found[0].message,
        "wrong kind for placement prefab reference to 00000000000000000000000002: found world, expected creature or item or prop"
    );
}

#[test]
fn model_must_be_a_locked_asset() {
    let key = "assets/models/goblin.glb";
    let creature = {
        let mut value: Value =
            serde_json::from_slice(&support::fixture_files()[&path("creatures/creature.json")])
                .unwrap();
        value["model"] = json!(key);
        canonical_json(&value).unwrap()
    };
    let item = write_document(&Document::Item(Item {
        id: id(21),
        slug: "item".into(),
        name: "fixture.creature".into(),
        note: None,
        stats: BTreeMap::new(),
        tags: Vec::new(),
        model: Some(key.into()),
        equip: None,
    }))
    .unwrap();
    let barrel = write_document(&prop(20, "barrel", Some(key))).unwrap();
    for (file, bytes) in [
        ("creatures/creature.json", creature),
        ("items/item.json", item),
        ("props/barrel.json", barrel),
    ] {
        let mut files = support::fixture_files();
        files.insert(path(file), bytes);
        let found = findings(&files);
        assert_eq!(found.len(), 1, "{file}: {found:?}");
        assert_eq!(found[0].code, DiagnosticCode::MissingAsset, "{file}");
        assert_eq!(found[0].file.as_ref().map(SourcePath::as_str), Some(file));
        assert_eq!(found[0].pointer, "/model", "{file}");
        assert_eq!(
            found[0].message,
            "asset key \"assets/models/goblin.glb\" is not in assets.lock"
        );

        // Control: the same files with the key locked are clean.
        lock_asset(&mut files, key);
        assert_eq!(findings(&files), Vec::new(), "{file}");
    }
}

#[test]
fn prop_slugs_are_per_kind() {
    let files = with_documents(&[
        ("props/a.json", prop(20, "barrel", None)),
        ("props/b.json", prop(21, "barrel", None)),
    ]);
    let found = findings(&files);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].code, DiagnosticCode::DuplicateSlug);
    assert_eq!(
        found[0].file.as_ref().map(SourcePath::as_str),
        Some("props/b.json")
    );
    assert_eq!(found[0].pointer, "/slug");

    // Control: a prop and a creature may share a slug (the fixture creature is `creature`).
    let files = with_documents(&[("props/a.json", prop(20, "creature", None))]);
    assert_eq!(findings(&files), Vec::new());
}

#[test]
fn counts_and_prop_schema() {
    let versions = schema_versions();
    assert_eq!(versions.len(), 23);
    assert!(versions.contains(&SchemaVersion {
        schema_type: "crpg.prop",
        current: 1,
    }));

    let schemas = generated_schemas().unwrap();
    assert_eq!(schemas.len(), 25);
    let parse = |name: &str| -> Value { serde_json::from_slice(&schemas[name]).unwrap() };
    let prop_schema = parse("prop.schema.json");
    assert_eq!(
        prop_schema.pointer("/oneOf/0/required"),
        Some(&json!(["schema", "id", "slug", "name", "tags"]))
    );
    assert_eq!(
        prop_schema.pointer("/oneOf/0/properties/model/x-asset"),
        Some(&json!(true))
    );
    assert_eq!(
        parse("placement.schema.json").pointer("/properties/prefab/x-ref-kinds"),
        Some(&json!(["creature", "item", "prop"]))
    );
    for file in ["creature.schema.json", "item.schema.json"] {
        assert_eq!(
            parse(file).pointer("/oneOf/0/properties/model/x-asset"),
            Some(&json!(true)),
            "{file}"
        );
    }
}

#[test]
fn prop_name_is_a_checked_locale_key() {
    // Control: the valid fixture key is clean.
    let files = with_documents(&[("props/barrel.json", prop(20, "barrel", None))]);
    assert_eq!(findings(&files), Vec::new());

    // A name absent from the locale file is one `missing_locale_key` at `/name`.
    let missing = write_document(&Document::Prop(Prop {
        id: id(20),
        slug: "barrel".into(),
        name: "fixture.no-such-key".into(),
        note: None,
        tags: Vec::new(),
        model: None,
    }))
    .unwrap();
    let mut files = support::fixture_files();
    files.insert(path("props/barrel.json"), missing);
    let found = findings(&files);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].code, DiagnosticCode::MissingLocaleKey);
    assert_eq!(
        found[0].file.as_ref().map(SourcePath::as_str),
        Some("props/barrel.json")
    );
    assert_eq!(found[0].pointer, "/name");
}
