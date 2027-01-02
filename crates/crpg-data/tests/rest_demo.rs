#![forbid(unsafe_code)]
//! T204r5: the rest demo campaign loads, validates clean, and declares its
//! pools and rest refresh (crpg-data only).
use crpg_core::Ulid;
use crpg_data::{
    load_campaign, validate, Diagnostic, Document, LoadedCampaign, RefreshWire, RestId,
};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn repo(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join(relative)
}

fn read_tree(root: &Path) -> BTreeMap<crpg_data::SourcePath, Vec<u8>> {
    fn walk(dir: &Path, root: &Path, out: &mut BTreeMap<crpg_data::SourcePath, Vec<u8>>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            let kind = entry.file_type().unwrap();
            if kind.is_dir() {
                walk(&path, root, out);
            } else if kind.is_file() {
                if path.file_name().unwrap() == ".gitattributes" {
                    continue;
                }
                let relative = path
                    .strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                out.insert(relative.parse().unwrap(), std::fs::read(&path).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}

fn id(text: &str) -> Ulid {
    text.parse().unwrap()
}

/// D1/D2: the rest demo loads, validates clean, and its ruleset declares
/// pools P, R, V in order with V refreshing on rest W.
#[test]
fn rest_demo_loads_and_validates() {
    let root = repo("campaigns/demo/rest");
    let files = read_tree(&root);
    let engine: semver::Version = "0.1.0".parse().unwrap();
    let loaded: LoadedCampaign = load_campaign(&files, &engine).expect("rest demo loads");
    assert_eq!(validate(&loaded), Vec::<Diagnostic>::new());

    let ruleset = match loaded
        .documents
        .get(&"rulesets/minimal-d6.json".parse().unwrap())
        .expect("ruleset document")
    {
        Document::Ruleset(ruleset) => ruleset,
        other => panic!("expected a ruleset, got {other:?}"),
    };

    let pool_ids: Vec<Ulid> = ruleset.pools.iter().map(|pool| pool.id).collect();
    assert_eq!(
        pool_ids,
        vec![
            id("0000000000000000000000000P"),
            id("0000000000000000000000000R"),
            id("0000000000000000000000000V"),
        ]
    );
    let v = &ruleset.pools[2];
    assert_eq!(
        v.refresh,
        RefreshWire::OnRest(RestId(id("0000000000000000000000000W")))
    );
}
