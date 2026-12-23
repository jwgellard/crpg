//! Shared fixture and edit helpers for `crpg-game`'s integration tests.
//!
//! This is the only file in the crate's tests that touches `std::fs`: the
//! fixtures are read once here and then edited in memory (Reading 18, G2).

#![allow(dead_code)]

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::str::FromStr;

use crpg_core::{Fx16_16, Ulid};
use crpg_data::{Bounds, Document, LoadedCampaign, SourcePath, Transform};
use crpg_game::{campaign_document_path, compile, Compiled, ENGINE_VERSION};

/// The notation's `u(n)`: `Ulid::from_u128(n)`.
pub fn u(n: u128) -> Ulid {
    Ulid::from_u128(n)
}

/// Reads one fixture directory below `tests/fixtures/`, keeping every regular
/// file whose relative path [`campaign_document_path`] classifies as a
/// document (other files, such as `.gitattributes`, are skipped).
pub fn fixture(name: &str) -> BTreeMap<SourcePath, Vec<u8>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name);
    let mut files = BTreeMap::new();
    collect(&root, &root, &mut files);
    assert!(!files.is_empty(), "fixture {name} has no documents");
    files
}

fn collect(root: &Path, dir: &Path, files: &mut BTreeMap<SourcePath, Vec<u8>>) {
    for entry in fs::read_dir(dir).expect("read fixture directory") {
        let path = entry.expect("directory entry").path();
        if path.is_dir() {
            collect(root, &path, files);
            continue;
        }
        let relative = path.strip_prefix(root).expect("relative fixture path");
        let relative_text = relative.to_string_lossy().replace('\\', "/");
        match campaign_document_path(&relative_text) {
            Ok(Some(source_path)) => {
                files.insert(source_path, fs::read(&path).expect("read fixture file"));
            }
            Ok(None) => {}
            Err(error) => panic!("fixture path {relative_text:?}: {error}"),
        }
    }
}

/// `loaded(f)`: the fixture loaded with this build's engine version.
pub fn loaded(files: &BTreeMap<SourcePath, Vec<u8>>) -> LoadedCampaign {
    crpg_data::load_campaign(
        files,
        &ENGINE_VERSION.parse().expect("engine version parses"),
    )
    .expect("fixture loads")
}

/// `ok(f)`: compile at this build's engine version, expecting success.
pub fn ok(files: &BTreeMap<SourcePath, Vec<u8>>) -> Compiled {
    compile(files, ENGINE_VERSION).expect("fixture compiles")
}

/// `put(f, path, d)`: inserts `write_document(&d)` at `path`.
pub fn put(files: &mut BTreeMap<SourcePath, Vec<u8>>, path: &str, document: &Document) {
    let key = SourcePath::from_str(path).expect("fixture source path");
    let bytes = crpg_data::write_document(document).expect("inserted document writes");
    files.insert(key, bytes);
}

/// `edit(f, path, |d| …)`: rewrites one fixture document in place.
pub fn edit(
    files: &mut BTreeMap<SourcePath, Vec<u8>>,
    path: &str,
    apply: impl FnOnce(&mut Document),
) {
    let key = SourcePath::from_str(path).expect("fixture source path");
    let mut document =
        crpg_data::read_document(files.get(&key).expect("fixture file")).expect("fixture reads");
    apply(&mut document);
    let bytes = crpg_data::write_document(&document).expect("edited document writes");
    files.insert(key, bytes);
}

/// `bytes_edit(f, path, from, to)`: replaces the single occurrence of `from`
/// in the raw bytes of `path` with `to`.
pub fn bytes_edit(files: &mut BTreeMap<SourcePath, Vec<u8>>, path: &str, from: &str, to: &str) {
    let key = SourcePath::from_str(path).expect("fixture source path");
    let bytes = files.get_mut(&key).expect("fixture file");
    let text = std::str::from_utf8(bytes).expect("fixture file is UTF-8");
    let occurrences = text.matches(from).count();
    assert_eq!(
        occurrences, 1,
        "expected one occurrence of {from:?} in {path}, found {occurrences}"
    );
    *bytes = text.replacen(from, to, 1).into_bytes();
}

/// The authored transform of the fixture placements E and F.
pub fn authored_transform() -> Transform {
    Transform {
        position: [Fx16_16::ZERO; 3],
        rotation: [Fx16_16::ZERO; 3],
        scale: [Fx16_16::ONE; 3],
    }
}

/// The authored bounds of the fixture area D.
pub fn start_bounds() -> Bounds {
    Bounds {
        min: [Fx16_16::ZERO; 3],
        max: [Fx16_16::from_raw(65_536); 3],
    }
}
