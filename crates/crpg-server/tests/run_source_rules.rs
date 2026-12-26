//! T154b source-rule test (`tasks/T154.md` U8 under R-6, with the `run.rs`
//! rule of K16): with `//` comments stripped, the clock, thread and socket
//! tokens appear in `crpg-server` source only in `runner.rs`, and `run.rs`
//! also names no blocking call, AI type or hash collection.
//!
//! T174 (ADR-0039 row S0a): the scan walks every `.rs` file under `src/`
//! instead of the old eleven-file fixed list, so a file a later split adds
//! is fenced without editing this test. The control proves the walk is a
//! strict superset of the old list.
//!
//! Reading: "source" is the shipped code. The `#[cfg(test)] mod tests`
//! modules are stripped before the check: `quic.rs`'s own test module names
//! `Instant` and `std::thread::spawn`, and `quic.rs` must stay unchanged, so
//! a file-wide literal scan could never pass without editing a frozen file.
//! The fence (invariant 7) guards production I/O, not the tests' own rigs.

use std::fs;
use std::path::{Path, PathBuf};

/// One scanned file: its path relative to `src/` (`/`-separated) and its text.
struct Source {
    path: String,
    text: String,
}

/// The eleven names the old fixed list held, kept as the control's baseline
/// (T174 B-6).
const LEGACY_SOURCES: [&str; 11] = [
    "host.rs",
    "capture.rs",
    "checkpoint.rs",
    "save.rs",
    "quic.rs",
    "run.rs",
    "runner.rs",
    "host_v3.rs",
    "host_v4.rs",
    "nav.rs",
    "main.rs",
];

/// The tokens R-6 fences to `runner.rs`.
const FENCED: &[&str] = &[
    "Instant",
    "SystemTime",
    "thread::",
    "sleep",
    "recv_timeout",
    "UdpSocket",
    "TcpListener",
];

/// `run.rs`'s own extras (K16): no blocking call, AI type or hash collection.
const RUN_EXTRAS: &[&str] = &[".recv()", ".send(", "crpg_ai", "HashMap", "HashSet"];

/// Every `.rs` file under `dir`, recursively, sorted by `path`. A file that
/// cannot be read (including non-UTF-8 bytes) panics `cannot read {path}: {error}`.
fn walk_sources(dir: &Path) -> Vec<Source> {
    let mut paths = Vec::new();
    collect_rs(dir, "", &mut paths);
    paths.sort();
    paths
        .into_iter()
        .map(|path| {
            let text = fs::read_to_string(dir.join(&path))
                .unwrap_or_else(|error| panic!("cannot read {path}: {error}"));
            Source { path, text }
        })
        .collect()
}

/// Collects `prefix`-relative `/`-separated paths of every `.rs` file in
/// `dir`, descending into every directory.
fn collect_rs(dir: &Path, prefix: &str, out: &mut Vec<String>) {
    let entries =
        fs::read_dir(dir).unwrap_or_else(|error| panic!("cannot read {}: {error}", dir.display()));
    for entry in entries {
        let entry = entry.unwrap_or_else(|error| panic!("cannot read {}: {error}", dir.display()));
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = match prefix {
            "" => name,
            _ => format!("{prefix}/{name}"),
        };
        let full = entry.path();
        if full.is_dir() {
            collect_rs(&full, &path, out);
        } else if full.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// Shipped code of one file: `//` comments stripped (as K16 does) and the
/// `#[cfg(test)] mod tests` module, when present, cut away.
fn shipped(source: &str) -> String {
    let lines: Vec<&str> = source.lines().collect();
    let mut end = lines.len();
    for (index, line) in lines.iter().enumerate() {
        let next_is_tests = lines
            .get(index + 1)
            .is_some_and(|next| next.trim_start().starts_with("mod tests"));
        if line.trim() == "#[cfg(test)]" && next_is_tests {
            end = index;
            break;
        }
    }
    lines[..end]
        .iter()
        .map(|line| match line.find("//") {
            Some(index) => &line[..index],
            None => line,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// One message per fenced token a file names: `"{path} must not name {token}
/// outside its test module"`, in input order, `FENCED` order, then (for the
/// top-level `run.rs` only) the `run.rs` extras' order. `runner.rs` is exempt.
fn fence_violations(sources: &[Source]) -> Vec<String> {
    let mut violations = Vec::new();
    for source in sources {
        if source.path == "runner.rs" {
            continue;
        }
        let code = shipped(&source.text);
        let tokens = if source.path == "run.rs" {
            FENCED.iter().chain(RUN_EXTRAS).copied().collect::<Vec<_>>()
        } else {
            FENCED.to_vec()
        };
        for token in tokens {
            if code.contains(token) {
                violations.push(format!(
                    "{} must not name {token} outside its test module",
                    source.path
                ));
            }
        }
    }
    violations
}

fn src_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
}

/// U8 `source_rules` (R-6, T174 B-3/B-5): the clock, thread and socket tokens
/// live only in `runner.rs`; `run.rs` never blocks and names no AI type or
/// hash map.
#[test]
fn source_rules() {
    let sources = walk_sources(&src_root());
    assert_eq!(fence_violations(&sources), Vec::<String>::new());
    let paths: Vec<&str> = sources.iter().map(|s| s.path.as_str()).collect();
    assert!(paths.contains(&"run.rs"), "run.rs is in the walk");
    assert!(paths.contains(&"runner.rs"), "runner.rs is in the walk");

    // The fence's one exception: `runner.rs` alone reads `Instant` (through
    // `SystemClock`), spawns the one loop thread and waits on its control
    // channel — and it owns no other fenced token.
    let runner = sources
        .iter()
        .find(|s| s.path == "runner.rs")
        .expect("runner.rs found");
    let runner = shipped(&runner.text);
    for token in ["Instant", "thread::", "recv_timeout"] {
        assert!(
            runner.contains(token),
            "runner.rs must own the loop's {token}"
        );
    }
    for token in ["SystemTime", "sleep", "UdpSocket", "TcpListener"] {
        assert!(
            !runner.contains(token),
            "runner.rs must not name {token} outside its test module"
        );
    }
}

/// T174 B-6 (Reading 4): the walk is a strict superset of the old list, so a
/// non-recursive scan, an OS-separator path or a stale list cannot pass.
#[test]
fn source_scan_covers_the_tree() {
    let sources = walk_sources(&src_root());
    let paths: Vec<&str> = sources.iter().map(|s| s.path.as_str()).collect();
    for legacy in LEGACY_SOURCES {
        assert!(paths.contains(&legacy), "{legacy} missing from the walk");
    }
    for added in ["lib.rs", "host/ai.rs", "host/pages.rs"] {
        assert!(
            paths.contains(&added),
            "{added} must be scanned by the walk"
        );
    }
    assert!(
        sources.len() > LEGACY_SOURCES.len(),
        "the walk finds more than the old list"
    );

    let mut sorted = paths.clone();
    sorted.sort_unstable();
    assert_eq!(paths, sorted, "walk paths are sorted");
    let mut unique = sorted;
    unique.dedup();
    assert_eq!(unique.len(), sources.len(), "walk paths are unique");
}

/// T177 B-1, B-6: `host.rs` ends with its test-module declaration, so the
/// fence cuts only those two lines and never the rest of the file.
#[test]
fn host_rs_declares_its_tests_last() {
    let text = fs::read_to_string(src_root().join("host.rs")).expect("reads host.rs");
    let lines: Vec<&str> = text.lines().collect();
    let non_blank: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, line)| !line.trim().is_empty())
        .map(|(index, _)| index)
        .collect();
    let count = non_blank.len();
    assert!(count >= 2, "host.rs has its test declarations");
    assert_eq!(
        lines[non_blank[count - 2]].trim(),
        "#[cfg(test)]",
        "the second-to-last non-blank line is the test-module guard"
    );
    assert_eq!(
        lines[non_blank[count - 1]].trim(),
        "mod tests;",
        "the last non-blank line declares the test module"
    );
    let trailing_blanks = lines.len() - 1 - non_blank[count - 1];
    let cutoff = lines.len() - 2 - trailing_blanks;
    let shipped = shipped(&text);
    let cut = if shipped.is_empty() {
        0
    } else {
        shipped.split('\n').count()
    };
    assert_eq!(
        cut, cutoff,
        "shipped() cuts only the two test declarations at the end"
    );
}

/// T177 B-6: the recursive source walk reaches every file the host split
/// added, including the test group files two levels below `src/`.
#[test]
fn host_split_files_are_in_the_fence() {
    let sources = walk_sources(&src_root());
    let paths: Vec<&str> = sources.iter().map(|source| source.path.as_str()).collect();
    for required in [
        "host/accept.rs",
        "host/admission.rs",
        "host/approach.rs",
        "host/bindings.rs",
        "host/bootstrap.rs",
        "host/delivery.rs",
        "host/frames.rs",
        "host/grants.rs",
        "host/lane1.rs",
        "host/movement.rs",
        "host/ops.rs",
        "host/pacing.rs",
        "host/peer_view.rs",
        "host/read.rs",
        "host/receipts.rs",
        "host/records.rs",
        "host/reconnect.rs",
        "host/replication.rs",
        "host/resolve.rs",
        "host/transfer.rs",
        "host/tests/mod.rs",
    ] {
        assert!(paths.contains(&required), "{required} is in the walk");
    }
    let groups = paths
        .iter()
        .filter(|path| path.starts_with("host/tests/g"))
        .count();
    assert!(
        groups >= 20,
        "the walk reaches the 20 host test group files, found {groups}"
    );
}

/// T207 B-1: no shipped `use` statement in a production child of `host/`
/// contains a glob. `host/tests/` is skipped; the test modules keep theirs.
#[test]
fn host_production_children_import_explicitly() {
    let sources = walk_sources(&src_root());
    let paths: Vec<&str> = sources.iter().map(|source| source.path.as_str()).collect();
    for required in [
        "host/accept.rs",
        "host/admission.rs",
        "host/ai.rs",
        "host/approach.rs",
        "host/bindings.rs",
        "host/bootstrap.rs",
        "host/delivery.rs",
        "host/frames.rs",
        "host/grants.rs",
        "host/lane1.rs",
        "host/movement.rs",
        "host/ops.rs",
        "host/pacing.rs",
        "host/pages.rs",
        "host/peer_view.rs",
        "host/read.rs",
        "host/receipts.rs",
        "host/records.rs",
        "host/reconnect.rs",
        "host/replication.rs",
        "host/resolve.rs",
        "host/transfer.rs",
    ] {
        assert!(paths.contains(&required), "{required} is in the walk");
    }
    assert_eq!(host_glob_use_violations(&sources), Vec::<String>::new());
    let synthetic = [source("host/synthetic.rs", "use super::{*, Host};")];
    let reported = host_glob_use_violations(&synthetic);
    assert!(
        !reported.is_empty(),
        "the check reports a synthetic glob import"
    );
    assert!(
        reported[0].contains("host/synthetic.rs"),
        "the failure names the file: {reported:?}"
    );
}

/// Every `use` statement in `code`, from its `use` keyword through its `;`.
fn use_statements(code: &str) -> Vec<&str> {
    let bytes = code.as_bytes();
    let mut statements = Vec::new();
    let mut search = 0;
    while let Some(offset) = code[search..].find("use") {
        let start = search + offset;
        let after = start + 3;
        let before_ok = start == 0 || !is_ident_byte(bytes[start - 1]);
        let after_ok = after == bytes.len() || !is_ident_byte(bytes[after]);
        if before_ok && after_ok {
            if let Some(end) = code[start..].find(';') {
                statements.push(&code[start..start + end + 1]);
                search = start + end + 1;
                continue;
            }
        }
        search = start + 3;
    }
    statements
}

fn is_ident_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// One message per production `host/` `use` statement that contains `*`.
fn host_glob_use_violations(sources: &[Source]) -> Vec<String> {
    let mut violations = Vec::new();
    for source in sources {
        if !source.path.starts_with("host/") || source.path.starts_with("host/tests/") {
            continue;
        }
        let code = shipped(&source.text);
        for statement in use_statements(&code) {
            if statement.contains('*') {
                violations.push(format!(
                    "{}: use statement contains a glob: {statement}",
                    source.path
                ));
            }
        }
    }
    violations
}

/// T174 B-2: recursion, the `rs` extension filter and `/`-separated paths.
#[test]
fn walk_descends_into_nested_directories() {
    let dir = case_dir("nested");
    write(&dir, "a.rs", "fn a() {}");
    write(&dir, "d1/b.rs", "fn b() {}");
    write(&dir, "d1/d2/c.rs", "fn c() {}");
    write(&dir, "d1/notes.txt", "Instant");
    write(&dir, "d1/notes.mrs", "Instant");
    write(&dir, "d1/foors", "Instant");
    write(&dir, "d1/d2/data.rs.bak", "Instant");

    let paths: Vec<String> = walk_sources(&dir)
        .into_iter()
        .map(|source| source.path)
        .collect();
    assert_eq!(paths, ["a.rs", "d1/b.rs", "d1/d2/c.rs"]);
}

/// T174 B-4: the fence over arbitrary sources — nested paths, an exemption by
/// relative path, the test cut and the `run.rs` extras.
#[test]
fn fence_flags_a_violation_in_a_nested_file() {
    let sources = vec![
        source("a.rs", "fn f() { let _ = std::time::Instant::now(); }"),
        source("host/x.rs", "fn g() { std::thread::spawn(|| ()); }"),
        source("host/runner.rs", "fn h() { Instant::now(); }"),
        source("runner.rs", "Instant thread:: recv_timeout"),
        source(
            "t.rs",
            "fn p() {}\n#[cfg(test)]\nmod tests {\nuse std::time::Instant;\n}",
        ),
        source("c.rs", "// Instant\nfn q() {}"),
        source("host/run.rs", "fn r() { x.recv(); }"),
        source("run.rs", "fn r() { let m: HashMap<u8, u8>; x.recv(); }"),
    ];
    assert_eq!(
        fence_violations(&sources),
        [
            "a.rs must not name Instant outside its test module",
            "host/x.rs must not name thread:: outside its test module",
            "host/runner.rs must not name Instant outside its test module",
            "run.rs must not name .recv() outside its test module",
            "run.rs must not name HashMap outside its test module",
        ]
    );
}

/// T174 B-2: an unreadable file is never skipped; the panic names its path.
#[test]
#[should_panic(expected = "cannot read bad.rs")]
fn walk_panics_naming_an_unreadable_file() {
    let dir = case_dir("unreadable");
    write(&dir, "ok.rs", "fn ok() {}");
    fs::write(dir.join("bad.rs"), [0xFF, 0xFE]).expect("writes the invalid file");
    let _ = walk_sources(&dir);
}

fn source(path: &str, text: &str) -> Source {
    Source {
        path: path.to_owned(),
        text: text.to_owned(),
    }
}

/// `CARGO_TARGET_TMPDIR/crpg-server/run_source_rules/<case>`, emptied first.
fn case_dir(case: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("crpg-server")
        .join("run_source_rules")
        .join(case);
    match fs::remove_dir_all(&dir) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => panic!("cannot clear {}: {error}", dir.display()),
    }
    fs::create_dir_all(&dir).expect("creates the case directory");
    dir
}

/// Writes `relative` (created parents included) under `dir`.
fn write(dir: &Path, relative: &str, contents: &str) {
    let path = dir.join(relative);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("creates the parent directory");
    }
    fs::write(path, contents).expect("writes the source file");
}
