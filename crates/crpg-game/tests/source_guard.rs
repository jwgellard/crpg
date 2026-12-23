//! T193a G2: the crate does no I/O (ADR-0039 A3.2). A source guard, because
//! the dependency lint cannot see `std`.

use std::fs;
use std::path::Path;

const FORBIDDEN: [&str; 7] = [
    "std::fs",
    "std::net",
    "std::process",
    "std::io",
    "File::",
    "TcpStream",
    "env::var",
];

fn rust_files(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in fs::read_dir(dir).expect("read src directory") {
        let path = entry.expect("directory entry").path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn no_io_in_the_crate() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    rust_files(&src, &mut files);
    assert!(!files.is_empty(), "no source files found under src/");
    for file in files {
        let text = fs::read_to_string(&file).expect("read source file");
        for needle in FORBIDDEN {
            assert!(
                !text.contains(needle),
                "{} contains `{needle}`",
                file.display()
            );
        }
    }
}
