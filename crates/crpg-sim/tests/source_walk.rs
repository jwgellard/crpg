//! T175: the shared module-walk source helper, exercised on synthetic trees
//! plus one real-tree guard check.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[path = "support/source_walk.rs"]
#[allow(dead_code)]
mod source_walk;

use source_walk::{banned_hits, module_files, TestFiles};

/// `CARGO_TARGET_TMPDIR/crpg-sim/source_walk/<case>`, emptied first.
fn scratch(case: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("crpg-sim")
        .join("source_walk")
        .join(case);
    match fs::remove_dir_all(&dir) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => panic!("cannot clear {}: {error}", dir.display()),
    }
    fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn write(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create parent dir");
    }
    fs::write(&path, text).expect("write scratch file");
}

fn paths(files: &[source_walk::SourceFile]) -> Vec<&str> {
    files.iter().map(|file| file.path.as_str()).collect()
}

#[test]
fn module_files_finds_file_and_children_sorted() {
    let root = scratch("module_files_finds_file_and_children_sorted");
    write(&root, "m.rs", "m root");
    write(&root, "m/a.rs", "m child a");
    write(&root, "m/z/b.rs", "m grandchild b");
    write(&root, "m/notes.txt", "not rust");
    write(&root, "m2/c.rs", "sibling directory");
    write(&root, "m_x.rs", "sibling file");
    let files = module_files(&root, "m", TestFiles::Include);
    assert_eq!(paths(&files), ["m.rs", "m/a.rs", "m/z/b.rs"]);
    assert_eq!(files[0].text, "m root");
    assert_eq!(files[1].text, "m child a");
    assert_eq!(files[2].text, "m grandchild b");
}

#[test]
fn module_files_accepts_the_mod_rs_form() {
    let root = scratch("module_files_accepts_the_mod_rs_form");
    write(&root, "n/mod.rs", "n root");
    write(&root, "n/x.rs", "n child");
    let files = module_files(&root, "n", TestFiles::Include);
    assert_eq!(paths(&files), ["n/mod.rs", "n/x.rs"]);
    assert_eq!(files[0].text, "n root");
    assert_eq!(files[1].text, "n child");
}

#[test]
fn tests_files_are_dropped_only_when_asked() {
    let root = scratch("tests_files_are_dropped_only_when_asked");
    write(&root, "p.rs", "");
    write(&root, "p/tests.rs", "");
    write(&root, "p/tests/t.rs", "");
    write(&root, "p/q/tests.rs", "");
    write(&root, "p/q/tests/u.rs", "");
    write(&root, "p/q/r/tests/v.rs", "");
    write(&root, "p/testsuite.rs", "");
    let included = module_files(&root, "p", TestFiles::Include);
    assert_eq!(
        paths(&included),
        [
            "p.rs",
            "p/q/r/tests/v.rs",
            "p/q/tests.rs",
            "p/q/tests/u.rs",
            "p/tests.rs",
            "p/tests/t.rs",
            "p/testsuite.rs",
        ]
    );
    let excluded = module_files(&root, "p", TestFiles::Exclude);
    assert_eq!(paths(&excluded), ["p.rs", "p/testsuite.rs"]);
}

#[test]
#[should_panic(expected = "no source for module")]
fn a_missing_module_panics() {
    let root = scratch("a_missing_module_panics");
    let _ = module_files(&root, "absent", TestFiles::Include);
}

#[test]
fn banned_hits_names_the_child_file() {
    let root = scratch("banned_hits_names_the_child_file");
    write(&root, "combat.rs", "fn a() {}");
    write(&root, "combat/child.rs", "// strike might");
    write(&root, "combat/z.rs", "// might");
    let files = module_files(&root, "combat", TestFiles::Include);
    let hits = banned_hits(&files, &["strike", "might"]);
    assert_eq!(
        hits,
        [
            ("combat/child.rs", "strike"),
            ("combat/child.rs", "might"),
            ("combat/z.rs", "might"),
        ]
    );
}

#[test]
fn the_real_tree_keeps_the_guards_honest() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let included = module_files(&root, "history", TestFiles::Include);
    let tests_file = included
        .iter()
        .find(|file| file.path == "history/tests.rs")
        .expect("history/tests.rs is walked");
    assert!(tests_file.text.contains("serde_json::to_"));
    let excluded = module_files(&root, "history", TestFiles::Exclude);
    assert!(!excluded.iter().any(|file| file.path == "history/tests.rs"));
    assert!(included.len() > excluded.len());
    for name in ["combat", "world", "event", "lib"] {
        let files = module_files(&root, name, TestFiles::Include);
        assert!(!files.is_empty(), "walk for {name} is empty");
    }
}
