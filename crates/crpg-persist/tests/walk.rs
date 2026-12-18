//! T192 `tests/walk.rs`: the bounded campaign-directory walker.
use crpg_persist::{
    walk_campaign, walk_campaign_with_paths, EntryKind, RealFs, WalkError, WalkFs, WalkIoKind,
    WalkLimit, WalkLimits, WalkOp, ROOT_LOGICAL,
};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::io::{self, Cursor, Read};
use std::path::{Path, PathBuf};
use std::rc::Rc;
const BIG: WalkLimits = WalkLimits {
    file_bytes: 1 << 20,
    entries: 1000,
    depth: 64,
    total_bytes: 1 << 24,
};
fn classify(logical: &str) -> Result<Option<String>, String> {
    if !logical.ends_with(".json") {
        return Ok(None);
    }
    if logical.contains(' ') {
        return Err(format!("bad {logical}"));
    }
    Ok(Some(logical.to_owned()))
}
type WalkResult = Result<BTreeMap<String, Vec<u8>>, WalkError<String>>;
type PathWalkResult = Result<(BTreeMap<String, Vec<u8>>, Vec<PathBuf>), WalkError<String>>;
fn walk_with<F: WalkFs>(fs: &F, root: &Path, limits: &WalkLimits) -> WalkResult {
    walk_campaign(fs, root, limits, classify)
}
fn walk_fake(fs: &FakeFs, limits: &WalkLimits) -> WalkResult {
    walk_campaign(fs, Path::new("campaign"), limits, classify)
}
fn walk_fake_paths(fs: &FakeFs, limits: &WalkLimits) -> PathWalkResult {
    walk_campaign_with_paths(fs, Path::new("campaign"), limits, classify)
}
fn io_error(op: WalkOp, logical: &str, kind: WalkIoKind) -> WalkError<String> {
    WalkError::Io {
        op,
        logical: logical.to_owned(),
        kind,
    }
}
fn limit_error(limit: WalkLimit, logical: &str) -> WalkError<String> {
    WalkError::Limit {
        limit,
        logical: logical.to_owned(),
    }
}
#[derive(Default)]
struct FakeFs {
    kinds: BTreeMap<PathBuf, EntryKind>,
    dirs: BTreeMap<PathBuf, Vec<OsString>>,
    files: BTreeMap<PathBuf, Vec<u8>>,
    open_errors: BTreeMap<PathBuf, io::ErrorKind>,
    list_errors: BTreeMap<PathBuf, io::ErrorKind>,
    mid_errors: BTreeMap<PathBuf, io::ErrorKind>,
    infinite: BTreeMap<PathBuf, Rc<Cell<u64>>>,
    list_log: RefCell<Vec<(PathBuf, usize)>>,
    open_log: RefCell<Vec<PathBuf>>,
}
impl FakeFs {
    fn dir(&mut self, path: &str, names: &[&str]) {
        self.kinds.insert(PathBuf::from(path), EntryKind::Directory);
        self.listing(path, names);
    }
    fn dir_with_names(&mut self, path: &str, names: Vec<OsString>) {
        self.kinds.insert(PathBuf::from(path), EntryKind::Directory);
        self.dirs.insert(PathBuf::from(path), names);
    }
    fn listing(&mut self, path: &str, names: &[&str]) {
        self.dirs.insert(
            PathBuf::from(path),
            names.iter().map(OsString::from).collect(),
        );
    }
    fn file(&mut self, path: &str, bytes: &[u8]) {
        self.kinds.insert(PathBuf::from(path), EntryKind::File);
        self.files.insert(PathBuf::from(path), bytes.to_vec());
    }
    fn kind(&mut self, path: &str, kind: EntryKind) {
        self.kinds.insert(PathBuf::from(path), kind);
    }
    fn open_error(&mut self, path: &str, kind: io::ErrorKind) {
        self.kinds.insert(PathBuf::from(path), EntryKind::File);
        self.open_errors.insert(PathBuf::from(path), kind);
    }
    fn list_error(&mut self, path: &str, kind: io::ErrorKind) {
        self.kinds.insert(PathBuf::from(path), EntryKind::Directory);
        self.list_errors.insert(PathBuf::from(path), kind);
    }
    fn mid_error(&mut self, path: &str, kind: io::ErrorKind) {
        self.kinds.insert(PathBuf::from(path), EntryKind::File);
        self.mid_errors.insert(PathBuf::from(path), kind);
    }
    fn infinite(&mut self, path: &str) -> Rc<Cell<u64>> {
        self.kinds.insert(PathBuf::from(path), EntryKind::File);
        let counter = Rc::new(Cell::new(0));
        self.infinite
            .insert(PathBuf::from(path), Rc::clone(&counter));
        counter
    }
}
impl WalkFs for FakeFs {
    type Reader = Box<dyn Read>;
    fn metadata(&self, path: &Path) -> io::Result<EntryKind> {
        self.kinds
            .get(path)
            .copied()
            .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
    }
    fn read_dir_names(&self, path: &Path, max_names: usize) -> io::Result<Vec<OsString>> {
        self.list_log
            .borrow_mut()
            .push((path.to_path_buf(), max_names));
        if let Some(kind) = self.list_errors.get(path) {
            return Err(io::Error::from(*kind));
        }
        let names = self
            .dirs
            .get(path)
            .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
        Ok(names.iter().take(max_names).cloned().collect())
    }
    fn open(&self, path: &Path) -> io::Result<Self::Reader> {
        self.open_log.borrow_mut().push(path.to_path_buf());
        if let Some(kind) = self.open_errors.get(path) {
            return Err(io::Error::from(*kind));
        }
        if let Some(kind) = self.mid_errors.get(path) {
            return Ok(Box::new(MidErrorReader {
                bytes: b"abc".to_vec(),
                pos: 0,
                kind: *kind,
            }));
        }
        if let Some(counter) = self.infinite.get(path) {
            return Ok(Box::new(InfiniteReader {
                counter: Rc::clone(counter),
            }));
        }
        let bytes = self
            .files
            .get(path)
            .cloned()
            .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
        Ok(Box::new(Cursor::new(bytes)))
    }
}
struct InfiniteReader {
    counter: Rc<Cell<u64>>,
}
impl Read for InfiniteReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        buf.fill(b'x');
        self.counter.set(self.counter.get() + buf.len() as u64);
        Ok(buf.len())
    }
}
struct MidErrorReader {
    bytes: Vec<u8>,
    pos: usize,
    kind: io::ErrorKind,
}
impl Read for MidErrorReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.pos < self.bytes.len() {
            let n = (self.bytes.len() - self.pos).min(buf.len());
            buf[..n].copy_from_slice(&self.bytes[self.pos..self.pos + n]);
            self.pos += n;
            return Ok(n);
        }
        Err(io::Error::from(self.kind))
    }
}
#[cfg(unix)]
fn non_unicode_name() -> OsString {
    use std::os::unix::ffi::OsStringExt;
    OsString::from_vec(vec![0x66, 0x6f, 0x80, 0x6f])
}
#[cfg(windows)]
fn non_unicode_name() -> OsString {
    use std::os::windows::ffi::OsStringExt;
    OsString::from_wide(&[0x0066, 0xD800])
}
fn test_dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("crpg-persist")
        .join(name);
    match fs::remove_dir_all(&dir) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => panic!("cannot clear {}: {e}", dir.display()),
    }
    fs::create_dir_all(&dir).expect("create test dir");
    dir
}
/// Builds `campaign/d1/.../d{dir_count}` with `f.json` in the deepest directory.
fn chain_fs(dir_count: usize) -> (FakeFs, String, Vec<PathBuf>) {
    let mut fs = FakeFs::default();
    fs.kinds
        .insert(PathBuf::from("campaign"), EntryKind::Directory);
    fs.dirs
        .insert(PathBuf::from("campaign"), vec![OsString::from("d1")]);
    let mut logical = String::new();
    let mut disk = PathBuf::from("campaign");
    let mut disks = vec![disk.clone()];
    for i in 1..=dir_count {
        let name = format!("d{i}");
        if i == 1 {
            logical = name.clone();
        } else {
            logical = format!("{logical}/{name}");
        }
        disk = disk.join(&name);
        fs.kinds.insert(disk.clone(), EntryKind::Directory);
        let children = if i < dir_count {
            vec![OsString::from(format!("d{}", i + 1))]
        } else {
            vec![OsString::from("f.json")]
        };
        fs.dirs.insert(disk.clone(), children);
        disks.push(disk.clone());
    }
    let doc_disk = disk.join("f.json");
    fs.kinds.insert(doc_disk.clone(), EntryKind::File);
    fs.files.insert(doc_disk, b"x".to_vec());
    (fs, logical, disks)
}
#[test]
fn regular_tree_collects_classified_bytes() {
    let mut fs = FakeFs::default();
    fs.dir("campaign", &["creatures"]);
    fs.dir("campaign/creatures", &["a.json", "notes.txt"]);
    fs.file("campaign/creatures/a.json", b"a");
    fs.kind("campaign/creatures/notes.txt", EntryKind::Symlink);
    let mut seen = Vec::new();
    let result = walk_campaign(&fs, Path::new("campaign"), &BIG, |logical| {
        seen.push(logical.to_owned());
        classify(logical)
    })
    .expect("regular tree");
    assert_eq!(
        result,
        BTreeMap::from([("creatures/a.json".to_owned(), b"a".to_vec())])
    );
    assert_eq!(
        seen,
        vec![
            "creatures/a.json".to_owned(),
            "creatures/notes.txt".to_owned()
        ]
    );
    assert_eq!(
        fs.open_log.borrow().clone(),
        vec![PathBuf::from("campaign").join("creatures").join("a.json")]
    );
}
#[test]
fn walk_is_sorted_depth_first_pre_order() {
    let mut fs = FakeFs::default();
    fs.dir(
        "campaign",
        &["worlds", "campaign.json", "areas", "Zed.json"],
    );
    fs.dir("campaign/areas", &["start"]);
    fs.dir("campaign/areas/start", &["placements.json"]);
    fs.dir("campaign/worlds", &["b.json", "a.json"]);
    fs.file("campaign/Zed.json", b"z");
    fs.file("campaign/campaign.json", b"c");
    fs.file("campaign/areas/start/placements.json", b"p");
    fs.file("campaign/worlds/a.json", b"a");
    fs.file("campaign/worlds/b.json", b"b");
    let mut classified = Vec::new();
    let result = walk_campaign(&fs, Path::new("campaign"), &BIG, |logical| {
        classified.push(logical.to_owned());
        classify(logical)
    })
    .expect("sorted tree");
    let expected = vec![
        "Zed.json".to_owned(),
        "areas/start/placements.json".to_owned(),
        "campaign.json".to_owned(),
        "worlds/a.json".to_owned(),
        "worlds/b.json".to_owned(),
    ];
    assert_eq!(classified, expected);
    assert_eq!(result.len(), 5);
    let opened: Vec<PathBuf> = fs.open_log.borrow().clone();
    assert_eq!(
        opened,
        vec![
            Path::new("campaign").join("Zed.json"),
            Path::new("campaign")
                .join("areas")
                .join("start")
                .join("placements.json"),
            Path::new("campaign").join("campaign.json"),
            Path::new("campaign").join("worlds").join("a.json"),
            Path::new("campaign").join("worlds").join("b.json"),
        ]
    );
}
#[test]
fn root_refusals() {
    fn expect(fs: &FakeFs, root: &Path, kind: WalkIoKind) {
        assert_eq!(
            walk_with(fs, root, &BIG),
            Err(io_error(WalkOp::OpenRoot, ROOT_LOGICAL, kind))
        );
        assert!(fs.list_log.borrow().is_empty(), "nothing may be listed");
    }
    // Missing root.
    let fs = FakeFs::default();
    expect(&fs, Path::new("campaign"), WalkIoKind::NotFound);
    // Root is a link (with real children so only the guard refuses it).
    let mut fs = FakeFs::default();
    fs.kind("campaign", EntryKind::Symlink);
    fs.listing("campaign", &["a.json"]);
    fs.file("campaign/a.json", b"a");
    expect(
        &fs,
        Path::new("campaign"),
        WalkIoKind::SymlinkAtDocumentPath,
    );
    // A link ancestor.
    let mut fs = FakeFs::default();
    fs.kind("alias", EntryKind::Symlink);
    fs.dir("alias/campaign", &["a.json"]);
    fs.file("alias/campaign/a.json", b"a");
    expect(
        &fs,
        Path::new("alias/campaign"),
        WalkIoKind::SymlinkAtDocumentPath,
    );
    // A file ancestor.
    let mut fs = FakeFs::default();
    fs.kind("f", EntryKind::File);
    fs.dir("f/campaign", &["a.json"]);
    fs.file("f/campaign/a.json", b"a");
    expect(&fs, Path::new("f/campaign"), WalkIoKind::NotADirectory);
    // Root is a file.
    let mut fs = FakeFs::default();
    fs.kind("campaign", EntryKind::File);
    fs.listing("campaign", &["a.json"]);
    fs.file("campaign/a.json", b"a");
    expect(&fs, Path::new("campaign"), WalkIoKind::NotADirectory);
    // Missing ancestor.
    let fs = FakeFs::default();
    expect(&fs, Path::new("gone/campaign"), WalkIoKind::NotFound);
    // Non-Unicode root.
    let fs = FakeFs::default();
    let bad_root = PathBuf::from(non_unicode_name());
    expect(&fs, &bad_root, WalkIoKind::NonUnicodeComponent);
    // Two bad ancestors: the outermost is reported.
    let mut fs = FakeFs::default();
    fs.kind("alias", EntryKind::Symlink);
    fs.kind("alias/inner", EntryKind::File);
    fs.dir("alias/inner/campaign", &["a.json"]);
    fs.file("alias/inner/campaign/a.json", b"a");
    expect(
        &fs,
        Path::new("alias/inner/campaign"),
        WalkIoKind::SymlinkAtDocumentPath,
    );
    let mut fs = FakeFs::default();
    fs.kind("f", EntryKind::File);
    fs.dir("f/inner/campaign", &["a.json"]);
    fs.file("f/inner/campaign/a.json", b"a");
    expect(
        &fs,
        Path::new("f/inner/campaign"),
        WalkIoKind::NotADirectory,
    );
}
#[test]
fn non_unicode_name_is_a_list_error_naming_the_root() {
    // At the root, after the sorted-first document is read.
    let mut fs = FakeFs::default();
    fs.dir_with_names(
        "campaign",
        vec![non_unicode_name(), OsString::from("a.json")],
    );
    fs.file("campaign/a.json", b"a");
    let mut seen = Vec::new();
    let result = walk_campaign(&fs, Path::new("campaign"), &BIG, |logical| {
        seen.push(logical.to_owned());
        classify(logical)
    });
    assert_eq!(
        result,
        Err(io_error(
            WalkOp::List,
            ROOT_LOGICAL,
            WalkIoKind::NonUnicodeComponent
        ))
    );
    assert_eq!(seen, vec!["a.json".to_owned()]);
    assert_eq!(
        fs.open_log.borrow().clone(),
        vec![PathBuf::from("campaign").join("a.json")]
    );
    // The same name inside a subdirectory still names the root.
    let mut fs = FakeFs::default();
    fs.dir("campaign", &["creatures"]);
    fs.dir_with_names("campaign/creatures", vec![non_unicode_name()]);
    assert_eq!(
        walk_fake(&fs, &BIG),
        Err(io_error(
            WalkOp::List,
            ROOT_LOGICAL,
            WalkIoKind::NonUnicodeComponent
        ))
    );
}
#[test]
fn document_path_kinds() {
    // A link at a recognized document path.
    let mut fs = FakeFs::default();
    fs.dir("campaign", &["creatures"]);
    fs.dir("campaign/creatures", &["x.json"]);
    fs.file("campaign/creatures/x.json", b"x");
    fs.kind("campaign/creatures/x.json", EntryKind::Symlink);
    assert_eq!(
        walk_fake(&fs, &BIG),
        Err(io_error(
            WalkOp::Classify,
            "creatures/x.json",
            WalkIoKind::SymlinkAtDocumentPath
        ))
    );
    // An unusual entry at a recognized document path.
    let mut fs = FakeFs::default();
    fs.dir("campaign", &["creatures"]);
    fs.dir("campaign/creatures", &["x.json"]);
    fs.kind("campaign/creatures/x.json", EntryKind::Other);
    assert_eq!(
        walk_fake(&fs, &BIG),
        Err(io_error(
            WalkOp::Classify,
            "creatures/x.json",
            WalkIoKind::NotAFile
        ))
    );
    // An ignored path is ignored whatever its kind, and never opened.
    for kind in [EntryKind::Symlink, EntryKind::Other] {
        let mut fs = FakeFs::default();
        fs.dir("campaign", &["notes.txt"]);
        fs.kind("campaign/notes.txt", kind);
        assert_eq!(walk_fake(&fs, &BIG), Ok(BTreeMap::new()));
        assert!(fs.open_log.borrow().is_empty());
    }
    // A directory shaped like a document is recursed, not classified.
    let mut fs = FakeFs::default();
    fs.dir("campaign", &["x.json"]);
    fs.dir("campaign/x.json", &["y.txt"]);
    fs.kind("campaign/x.json/y.txt", EntryKind::File);
    let mut seen = Vec::new();
    let result = walk_campaign(&fs, Path::new("campaign"), &BIG, |logical| {
        seen.push(logical.to_owned());
        classify(logical)
    });
    assert_eq!(result, Ok(BTreeMap::new()));
    assert_eq!(seen, vec!["x.json/y.txt".to_owned()]);
    assert!(fs.open_log.borrow().is_empty());
}
#[test]
fn read_and_list_failures() {
    // A listed regular file with no bytes is NotFound on read.
    let mut fs = FakeFs::default();
    fs.dir("campaign", &["creatures"]);
    fs.dir("campaign/creatures", &["a.json"]);
    fs.kind("campaign/creatures/a.json", EntryKind::File);
    assert_eq!(
        walk_fake(&fs, &BIG),
        Err(io_error(
            WalkOp::Read,
            "creatures/a.json",
            WalkIoKind::NotFound
        ))
    );
    // Open errors map by kind.
    for (io_type, walk_kind) in [
        (
            io::ErrorKind::PermissionDenied,
            WalkIoKind::PermissionDenied,
        ),
        (io::ErrorKind::InvalidData, WalkIoKind::Other),
    ] {
        let mut fs = FakeFs::default();
        fs.dir("campaign", &["creatures"]);
        fs.dir("campaign/creatures", &["a.json"]);
        fs.open_error("campaign/creatures/a.json", io_type);
        assert_eq!(
            walk_fake(&fs, &BIG),
            Err(io_error(WalkOp::Read, "creatures/a.json", walk_kind))
        );
    }
    // An unlistable directory fails even though it holds no document.
    let mut fs = FakeFs::default();
    fs.dir("campaign", &["creatures"]);
    fs.kind("campaign/creatures", EntryKind::Directory);
    assert_eq!(
        walk_fake(&fs, &BIG),
        Err(io_error(WalkOp::List, "creatures", WalkIoKind::NotFound))
    );
    // A listed name with no metadata fails at classify.
    let mut fs = FakeFs::default();
    fs.dir("campaign", &["creatures"]);
    fs.dir("campaign/creatures", &["a.json"]);
    assert_eq!(
        walk_fake(&fs, &BIG),
        Err(io_error(
            WalkOp::Classify,
            "creatures/a.json",
            WalkIoKind::NotFound
        ))
    );
    // A root listing failure names the root.
    let mut fs = FakeFs::default();
    fs.dir("campaign", &["a.json"]);
    fs.list_error("campaign", io::ErrorKind::PermissionDenied);
    assert_eq!(
        walk_fake(&fs, &BIG),
        Err(io_error(
            WalkOp::List,
            ROOT_LOGICAL,
            WalkIoKind::PermissionDenied
        ))
    );
}
#[test]
fn classifier_error_carries_the_path() {
    let mut fs = FakeFs::default();
    fs.dir("campaign", &["creatures"]);
    fs.dir("campaign/creatures", &["bad name.json", "bad name.txt"]);
    fs.file("campaign/creatures/bad name.json", b"x");
    fs.file("campaign/creatures/bad name.txt", b"x");
    assert_eq!(
        walk_fake(&fs, &BIG),
        Err(WalkError::Classify {
            logical: "creatures/bad name.json".to_owned(),
            error: "bad creatures/bad name.json".to_owned(),
        })
    );
    // A name with a space that is not a document is ignored.
    let mut fs = FakeFs::default();
    fs.dir("campaign", &["creatures"]);
    fs.dir("campaign/creatures", &["bad name.txt"]);
    fs.file("campaign/creatures/bad name.txt", b"x");
    assert_eq!(walk_fake(&fs, &BIG), Ok(BTreeMap::new()));
}
#[test]
fn first_failure_in_walk_order_wins() {
    // Sorted first of two unreadable documents.
    let mut fs = FakeFs::default();
    fs.dir("campaign", &["creatures"]);
    fs.dir("campaign/creatures", &["b.json", "a.json"]);
    fs.kind("campaign/creatures/a.json", EntryKind::File);
    fs.kind("campaign/creatures/b.json", EntryKind::File);
    assert_eq!(
        walk_fake(&fs, &BIG),
        Err(io_error(
            WalkOp::Read,
            "creatures/a.json",
            WalkIoKind::NotFound
        ))
    );
    // A space sorts before a dot, so the classifier fault on a b.json wins
    // over the unreadable a.json.
    let mut fs = FakeFs::default();
    fs.dir("campaign", &["creatures"]);
    fs.dir("campaign/creatures", &["a.json", "a b.json"]);
    fs.kind("campaign/creatures/a.json", EntryKind::File);
    fs.file("campaign/creatures/a b.json", b"x");
    assert_eq!(
        walk_fake(&fs, &BIG),
        Err(WalkError::Classify {
            logical: "creatures/a b.json".to_owned(),
            error: "bad creatures/a b.json".to_owned(),
        })
    );
    // An unlistable directory ahead of an unreadable document.
    let mut fs = FakeFs::default();
    fs.dir("campaign", &["d", "z.json"]);
    fs.kind("campaign/d", EntryKind::Directory);
    fs.kind("campaign/z.json", EntryKind::File);
    assert_eq!(
        walk_fake(&fs, &BIG),
        Err(io_error(WalkOp::List, "d", WalkIoKind::NotFound))
    );
}
#[test]
fn duplicate_keys_keep_the_later_read() {
    fn duplicate(logical: &str) -> Result<Option<String>, String> {
        if logical.ends_with(".json") {
            Ok(Some("x".to_owned()))
        } else {
            Ok(None)
        }
    }
    let mut fs = FakeFs::default();
    fs.dir("campaign", &["a", "b"]);
    fs.dir("campaign/a", &["x.json"]);
    fs.dir("campaign/b", &["x.json"]);
    fs.file("campaign/a/x.json", b"A");
    fs.file("campaign/b/x.json", b"B");
    let result = walk_campaign(&fs, Path::new("campaign"), &BIG, duplicate).expect("duplicates");
    assert_eq!(result, BTreeMap::from([("x".to_owned(), b"B".to_vec())]));
    // Both reads count toward the running total.
    let mut limits = BIG;
    limits.total_bytes = 10;
    let mut fs = FakeFs::default();
    fs.dir("campaign", &["a", "b"]);
    fs.dir("campaign/a", &["x.json"]);
    fs.dir("campaign/b", &["x.json"]);
    fs.file("campaign/a/x.json", b"AAAAAA");
    fs.file("campaign/b/x.json", b"BBBBBB");
    assert_eq!(
        walk_campaign(&fs, Path::new("campaign"), &limits, duplicate),
        Err(limit_error(WalkLimit::TotalBytes, "b/x.json"))
    );
}
#[test]
fn observed_paths_include_ignored_regular_files() {
    let mut fs = FakeFs::default();
    fs.dir("campaign", &["a.json", "d", "link.txt", "notes.txt"]);
    fs.dir("campaign/d", &["b.json"]);
    fs.file("campaign/a.json", b"a");
    fs.file("campaign/d/b.json", b"b");
    fs.kind("campaign/link.txt", EntryKind::Symlink);
    fs.file("campaign/notes.txt", b"n");
    let (files, paths) = walk_fake_paths(&fs, &BIG).expect("paths");
    assert_eq!(
        paths,
        vec![
            Path::new("campaign").join("a.json"),
            Path::new("campaign").join("d").join("b.json"),
            Path::new("campaign").join("notes.txt"),
        ]
    );
    let expected = BTreeMap::from([
        ("a.json".to_owned(), b"a".to_vec()),
        ("d/b.json".to_owned(), b"b".to_vec()),
    ]);
    assert_eq!(files, expected);
    assert_eq!(
        fs.open_log.borrow().clone(),
        vec![
            Path::new("campaign").join("a.json"),
            Path::new("campaign").join("d").join("b.json"),
        ]
    );
    assert_eq!(walk_fake(&fs, &BIG).expect("map"), expected);
}
#[test]
fn file_one_byte_over_is_a_limit_and_read_no_further() {
    let mut limits = BIG;
    limits.file_bytes = 8;
    let mut fs = FakeFs::default();
    fs.dir("campaign", &["big.json"]);
    let counter = fs.infinite("campaign/big.json");
    assert_eq!(
        walk_fake(&fs, &limits),
        Err(limit_error(WalkLimit::FileBytes, "big.json"))
    );
    assert_eq!(counter.get(), 9);
    // Control: exactly the cap is returned whole.
    let mut fs = FakeFs::default();
    fs.dir("campaign", &["exact.json"]);
    fs.file("campaign/exact.json", b"12345678");
    assert_eq!(
        walk_fake(&fs, &limits),
        Ok(BTreeMap::from([(
            "exact.json".to_owned(),
            b"12345678".to_vec()
        )]))
    );
}
#[test]
fn entry_cap_plus_one_is_a_limit_naming_the_directory() {
    let mut limits = BIG;
    limits.entries = 4;
    // (a) Five names at the root: refused before any child is visited.
    let mut fs = FakeFs::default();
    fs.dir(
        "campaign",
        &["a.json", "b.json", "c.json", "d.json", "e.json"],
    );
    for name in ["a.json", "b.json", "c.json", "d.json", "e.json"] {
        fs.file(&format!("campaign/{name}"), b"x");
    }
    assert_eq!(
        walk_fake(&fs, &limits),
        Err(limit_error(WalkLimit::Entries, ROOT_LOGICAL))
    );
    assert_eq!(*fs.list_log.borrow(), vec![(PathBuf::from("campaign"), 5)]);
    assert!(fs.open_log.borrow().is_empty());
    // (b) Four names at the root pass, including an ignored file.
    let mut fs = FakeFs::default();
    fs.dir("campaign", &["a.json", "b.json", "c.json", "notes.txt"]);
    fs.file("campaign/a.json", b"a");
    fs.file("campaign/b.json", b"b");
    fs.file("campaign/c.json", b"c");
    fs.file("campaign/notes.txt", b"n");
    assert_eq!(
        walk_fake(&fs, &limits),
        Ok(BTreeMap::from([
            ("a.json".to_owned(), b"a".to_vec()),
            ("b.json".to_owned(), b"b".to_vec()),
            ("c.json".to_owned(), b"c".to_vec()),
        ]))
    );
    // (c) The budget is shared across directories.
    let mut fs = FakeFs::default();
    fs.dir("campaign", &["a", "b"]);
    fs.dir("campaign/a", &["x.json", "y.json"]);
    fs.dir("campaign/b", &["z.json"]);
    fs.file("campaign/a/x.json", b"x");
    fs.file("campaign/a/y.json", b"y");
    fs.file("campaign/b/z.json", b"z");
    assert_eq!(
        walk_fake(&fs, &limits),
        Err(limit_error(WalkLimit::Entries, "b"))
    );
    assert_eq!(
        fs.open_log.borrow().clone(),
        vec![
            Path::new("campaign").join("a").join("x.json"),
            Path::new("campaign").join("a").join("y.json"),
        ]
    );
    // (d) Ignored names count too.
    let mut fs = FakeFs::default();
    fs.dir("campaign", &["a.txt", "b.txt", "c.txt", "d.txt", "e.txt"]);
    assert_eq!(
        walk_fake(&fs, &limits),
        Err(limit_error(WalkLimit::Entries, ROOT_LOGICAL))
    );
}
#[test]
fn depth_cap_plus_one_is_a_limit() {
    let with_depth = |depth: usize| {
        let mut limits = BIG;
        limits.depth = depth;
        limits
    };
    // depth = 3: a document in d1/d2/d3 passes.
    let (fs, logical, _) = chain_fs(3);
    assert_eq!(
        walk_fake(&fs, &with_depth(3)),
        Ok(BTreeMap::from([(
            format!("{logical}/f.json"),
            b"x".to_vec()
        )]))
    );
    // A chain to d1/d2/d3/d4 fails naming d4, which is never listed.
    let (fs, logical, disks) = chain_fs(4);
    assert_eq!(
        walk_fake(&fs, &with_depth(3)),
        Err(limit_error(WalkLimit::Depth, &logical))
    );
    let deepest = disks.last().expect("deepest directory");
    assert!(!fs.list_log.borrow().iter().any(|(path, _)| path == deepest));
    // The ADR's depth 128: 128 directories pass; 129 fail at the 129th.
    let (fs, logical, _) = chain_fs(128);
    assert_eq!(
        walk_fake(&fs, &with_depth(128)),
        Ok(BTreeMap::from([(
            format!("{logical}/f.json"),
            b"x".to_vec()
        )]))
    );
    let (fs, logical, disks) = chain_fs(129);
    assert_eq!(
        walk_fake(&fs, &with_depth(128)),
        Err(limit_error(WalkLimit::Depth, &logical))
    );
    let deepest = disks.last().expect("deepest directory");
    assert!(!fs.list_log.borrow().iter().any(|(path, _)| path == deepest));
}
#[test]
fn total_cap_is_crossed_by_the_file_that_crosses_it() {
    let mut limits = BIG;
    limits.total_bytes = 10;
    // Two six-byte documents: the second crosses the total.
    let mut fs = FakeFs::default();
    fs.dir("campaign", &["a.json", "b.json"]);
    fs.file("campaign/a.json", b"AAAAAA");
    fs.file("campaign/b.json", b"BBBBBB");
    assert_eq!(
        walk_fake(&fs, &limits),
        Err(limit_error(WalkLimit::TotalBytes, "b.json"))
    );
    // Six and four bytes fit exactly.
    let mut fs = FakeFs::default();
    fs.dir("campaign", &["a.json", "b.json"]);
    fs.file("campaign/a.json", b"AAAAAA");
    fs.file("campaign/b.json", b"BBBB");
    assert_eq!(
        walk_fake(&fs, &limits),
        Ok(BTreeMap::from([
            ("a.json".to_owned(), b"AAAAAA".to_vec()),
            ("b.json".to_owned(), b"BBBB".to_vec()),
        ]))
    );
    // An unclassified large file is never opened and does not count.
    let mut fs = FakeFs::default();
    fs.dir("campaign", &["a.json", "b.json", "z.bin"]);
    fs.file("campaign/a.json", b"AAAAAA");
    fs.file("campaign/b.json", b"BBBB");
    fs.file("campaign/z.bin", &[b'z'; 1000]);
    assert_eq!(
        walk_fake(&fs, &limits),
        Ok(BTreeMap::from([
            ("a.json".to_owned(), b"AAAAAA".to_vec()),
            ("b.json".to_owned(), b"BBBB".to_vec()),
        ]))
    );
    assert_eq!(
        fs.open_log.borrow().clone(),
        vec![
            Path::new("campaign").join("a.json"),
            Path::new("campaign").join("b.json"),
        ]
    );
}
#[test]
fn per_file_cap_is_checked_before_the_total() {
    let mut limits = BIG;
    limits.file_bytes = 8;
    limits.total_bytes = 5;
    let mut fs = FakeFs::default();
    fs.dir("campaign", &["a.json"]);
    fs.file("campaign/a.json", b"123456789");
    assert_eq!(
        walk_fake(&fs, &limits),
        Err(limit_error(WalkLimit::FileBytes, "a.json"))
    );
}
#[test]
fn limit_failures_follow_walk_order() {
    let mut limits = BIG;
    limits.file_bytes = 8;
    // An unreadable earlier file wins over a later over-cap file.
    let mut fs = FakeFs::default();
    fs.dir("campaign", &["a.json", "b.json"]);
    fs.kind("campaign/a.json", EntryKind::File);
    fs.file("campaign/b.json", b"123456789");
    assert_eq!(
        walk_fake(&fs, &limits),
        Err(io_error(WalkOp::Read, "a.json", WalkIoKind::NotFound))
    );
    // An earlier over-cap file wins over a later unreadable file.
    let mut fs = FakeFs::default();
    fs.dir("campaign", &["a.json", "b.json"]);
    fs.file("campaign/a.json", b"123456789");
    fs.kind("campaign/b.json", EntryKind::File);
    assert_eq!(
        walk_fake(&fs, &limits),
        Err(limit_error(WalkLimit::FileBytes, "a.json"))
    );
}
#[test]
fn display_texts_are_pinned() {
    for (op, text) in [
        (WalkOp::OpenRoot, "open root"),
        (WalkOp::List, "list"),
        (WalkOp::Classify, "classify"),
        (WalkOp::Read, "read"),
    ] {
        assert_eq!(op.to_string(), text);
    }
    for (kind, text) in [
        (WalkIoKind::NotFound, "not_found"),
        (WalkIoKind::PermissionDenied, "permission_denied"),
        (WalkIoKind::NotADirectory, "not_a_directory"),
        (
            WalkIoKind::SymlinkAtDocumentPath,
            "symlink_at_document_path",
        ),
        (WalkIoKind::NonUnicodeComponent, "non_unicode_component"),
        (WalkIoKind::NotAFile, "io_error"),
        (WalkIoKind::Other, "io_error"),
    ] {
        assert_eq!(kind.to_string(), text);
    }
    for (limit, text) in [
        (WalkLimit::FileBytes, "file_bytes"),
        (WalkLimit::Entries, "entries"),
        (WalkLimit::Depth, "depth"),
        (WalkLimit::TotalBytes, "total_bytes"),
    ] {
        assert_eq!(limit.to_string(), text);
    }
    let io = io_error(WalkOp::Read, "creatures/a.json", WalkIoKind::NotFound);
    assert_eq!(io.to_string(), "cannot read creatures/a.json: not_found");
    let classify_error = WalkError::Classify {
        logical: "creatures/bad name.json".to_owned(),
        error: "bad creatures/bad name.json".to_owned(),
    };
    assert_eq!(
        classify_error.to_string(),
        "cannot classify creatures/bad name.json: bad creatures/bad name.json"
    );
    let limit = limit_error(WalkLimit::FileBytes, "big.json");
    assert_eq!(limit.to_string(), "file_bytes limit exceeded at big.json");
    fn assert_error<T: std::error::Error>() {}
    assert_error::<WalkError<String>>();
    let _: &dyn std::error::Error = &io;
}
#[test]
fn real_file_system_walk() {
    let root = test_dir("real_file_system_walk");
    fs::write(root.join("campaign.json"), b"c").expect("write campaign");
    fs::create_dir_all(root.join("creatures")).expect("create creatures");
    fs::write(root.join("creatures").join("a.json"), b"a").expect("write a");
    fs::write(root.join("creatures").join("notes.txt"), b"n").expect("write notes");
    fs::create_dir_all(root.join("empty")).expect("create empty");
    let expected = BTreeMap::from([
        ("campaign.json".to_owned(), b"c".to_vec()),
        ("creatures/a.json".to_owned(), b"a".to_vec()),
    ]);
    assert_eq!(
        walk_campaign(&RealFs, &root, &BIG, classify).expect("real walk"),
        expected
    );
    let missing = root.join("missing");
    assert_eq!(
        walk_campaign(&RealFs, &missing, &BIG, classify),
        Err(io_error(
            WalkOp::OpenRoot,
            ROOT_LOGICAL,
            WalkIoKind::NotFound
        ))
    );
    let file_root = root.join("campaign.json");
    assert_eq!(
        walk_campaign(&RealFs, &file_root, &BIG, classify),
        Err(io_error(
            WalkOp::OpenRoot,
            ROOT_LOGICAL,
            WalkIoKind::NotADirectory
        ))
    );
    let mut two = BIG;
    two.entries = 2;
    assert_eq!(
        walk_campaign(&RealFs, &root, &two, classify),
        Err(limit_error(WalkLimit::Entries, ROOT_LOGICAL))
    );
    // The name budget holds on RealFs itself.
    assert_eq!(RealFs.read_dir_names(&root, 2).expect("two names").len(), 2);
    assert_eq!(
        RealFs.read_dir_names(&root, 10).expect("all names").len(),
        3
    );
    assert!(RealFs
        .read_dir_names(&root, 0)
        .expect("no names")
        .is_empty());
    // The second entry point also reports every regular file, in walk order.
    let (files, paths) = walk_campaign_with_paths(&RealFs, &root, &BIG, classify).expect("paths");
    assert_eq!(files, expected);
    assert_eq!(
        paths,
        vec![
            root.join("campaign.json"),
            root.join("creatures").join("a.json"),
            root.join("creatures").join("notes.txt"),
        ]
    );
}
#[cfg(unix)]
#[test]
fn real_fs_never_follows_links() {
    use std::os::unix::fs::symlink;
    let root = test_dir("real_fs_never_follows_links");
    let target_dir = root.join("target_dir");
    fs::create_dir_all(&target_dir).expect("create target_dir");
    fs::write(target_dir.join("x.json"), b"x").expect("write x");
    let link_dir = root.join("link_dir");
    symlink(&target_dir, &link_dir).expect("create directory link");
    assert_eq!(
        RealFs.metadata(&link_dir).expect("metadata"),
        EntryKind::Symlink
    );
    assert_eq!(
        RealFs.metadata(&target_dir).expect("metadata"),
        EntryKind::Directory
    );
    let doc_link = root.join("doc.json");
    symlink(target_dir.join("x.json"), &doc_link).expect("create file link");
    assert_eq!(
        RealFs.metadata(&doc_link).expect("metadata"),
        EntryKind::Symlink
    );
    // With doc.json removed, the link directory is not followed.
    fs::remove_file(&doc_link).expect("remove doc link");
    assert_eq!(
        walk_campaign(&RealFs, &root, &BIG, classify).expect("walk tree"),
        BTreeMap::from([("target_dir/x.json".to_owned(), b"x".to_vec())])
    );
    // With doc.json present, the document link is refused.
    symlink(target_dir.join("x.json"), &doc_link).expect("create file link again");
    assert_eq!(
        walk_campaign(&RealFs, &root, &BIG, classify),
        Err(io_error(
            WalkOp::Classify,
            "doc.json",
            WalkIoKind::SymlinkAtDocumentPath
        ))
    );
    // A root that is a link is refused at open root.
    assert_eq!(
        walk_campaign(&RealFs, &link_dir, &BIG, classify),
        Err(io_error(
            WalkOp::OpenRoot,
            ROOT_LOGICAL,
            WalkIoKind::SymlinkAtDocumentPath
        ))
    );
}
#[test]
fn a_read_error_mid_file_is_a_read_failure() {
    for (io_type, walk_kind) in [
        (
            io::ErrorKind::PermissionDenied,
            WalkIoKind::PermissionDenied,
        ),
        (io::ErrorKind::ConnectionReset, WalkIoKind::Other),
    ] {
        let mut fs = FakeFs::default();
        fs.dir("campaign", &["a.json"]);
        fs.mid_error("campaign/a.json", io_type);
        assert_eq!(
            walk_fake(&fs, &BIG),
            Err(io_error(WalkOp::Read, "a.json", walk_kind))
        );
    }
}
