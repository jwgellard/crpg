//! Test-only helper: read a module's source as its file plus a directory
//! walk (T175), so the three sim source guards keep catching a split module.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

/// One source file with its path relative to `src/`, `/`-separated.
pub struct SourceFile {
    /// Path relative to the source root, `/`-separated.
    pub path: String,
    /// The file's text.
    pub text: String,
}

/// Whether test-only source files are kept in a module walk.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TestFiles {
    /// Keep every `.rs` file, including inline-test modules.
    Include,
    /// Drop a file named `tests.rs` and every file under a directory named
    /// `tests`, at any depth below the module.
    Exclude,
}

/// Files of module `name` under `src_root`, sorted by `path`.
///
/// Panics with `"no source for module {name}"` when neither
/// `src/<name>.rs` nor `src/<name>/` exists.
pub fn module_files(src_root: &Path, name: &str, tests: TestFiles) -> Vec<SourceFile> {
    let module_file = src_root.join(format!("{name}.rs"));
    let module_dir = src_root.join(name);
    if !module_file.is_file() && !module_dir.is_dir() {
        panic!("no source for module {name}");
    }
    let mut paths = BTreeSet::new();
    if module_file.is_file() {
        paths.insert(format!("{name}.rs"));
    }
    if module_dir.is_dir() {
        collect(&module_dir, name, tests, &mut paths);
    }
    paths
        .into_iter()
        .map(|path| {
            let text = fs::read_to_string(src_root.join(&path))
                .unwrap_or_else(|error| panic!("source reads {path}: {error}"));
            SourceFile { path, text }
        })
        .collect()
}

/// Every `(path, word)` where a file's text contains a banned word, in file
/// then word order.
pub fn banned_hits<'a>(files: &'a [SourceFile], banned: &'a [&'a str]) -> Vec<(&'a str, &'a str)> {
    let mut hits = Vec::new();
    for file in files {
        for word in banned {
            if file.text.contains(word) {
                hits.push((file.path.as_str(), *word));
            }
        }
    }
    hits
}

fn collect(dir: &Path, rel: &str, tests: TestFiles, paths: &mut BTreeSet<String>) {
    let entries =
        fs::read_dir(dir).unwrap_or_else(|error| panic!("source directory reads {rel}: {error}"));
    for entry in entries {
        let entry = entry.unwrap_or_else(|error| panic!("source entry reads {rel}: {error}"));
        let child = format!("{rel}/{}", entry.file_name().to_string_lossy());
        let kind = entry
            .file_type()
            .unwrap_or_else(|error| panic!("source entry type reads {child}: {error}"));
        if kind.is_dir() {
            collect(&entry.path(), &child, tests, paths);
        } else if kind.is_file()
            && entry.path().extension().and_then(|ext| ext.to_str()) == Some("rs")
        {
            if tests == TestFiles::Exclude && is_test_file(&child) {
                continue;
            }
            paths.insert(child);
        }
    }
}

/// A file is a test file when it is named `tests.rs` or sits under a
/// directory named `tests` below the module directory.
fn is_test_file(rel: &str) -> bool {
    let parts: Vec<&str> = rel.split('/').collect();
    let Some((last, rest)) = parts.split_last() else {
        return false;
    };
    *last == "tests.rs" || rest.iter().skip(1).any(|part| *part == "tests")
}
