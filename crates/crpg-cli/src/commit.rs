//! All-or-nothing apply commit (`T059b`, ADR-0038 W5, U-T059-1).
//!
//! One plan changes a set of campaign files. [`check`] proves the set can be
//! applied without mutating anything; [`commit`] stages every new byte under
//! [`STAGE_DIR`] inside the campaign root (so every rename stays on one
//! filesystem), moves each replaced file aside into the stage's `backup/`,
//! then installs only by renaming onto a path `check` proved absent. A
//! failure before the last install undoes the journal in reverse, so the
//! campaign is byte-identical to what it was. A power loss mid-commit leaves
//! the stage directory, whose `backup/` holds every replaced file; that is
//! the crash behaviour the contract promises (ADR-0038 Reading 20).

use std::collections::BTreeSet;
use std::io::Write;
use std::path::{Path, PathBuf};

use crpg_data::{Diagnostic, Severity, SourcePath};

use crate::{disk_path, entry_kind, io_diagnostic, io_kind, EntryKind, IoKind};

/// The directory, in the campaign root, that holds one commit's files.
pub(crate) const STAGE_DIR: &str = ".crpgc-apply";

/// One file a commit changes.
pub(crate) struct CommitFile {
    /// Campaign-relative logical path.
    pub(crate) path: SourcePath,
    /// `Some`: write exactly these bytes; `None`: remove the file.
    pub(crate) bytes: Option<Vec<u8>>,
    /// What the target must hold when the commit starts: `Some(bytes)`, or
    /// `None` for absent.
    pub(crate) expected: Option<Vec<u8>>,
}

/// The filesystem calls a commit makes. Production is [`RealCommitFs`].
pub(crate) trait CommitFs {
    /// No-follow kind of `path` (`symlink_metadata`); `NotFound` when absent.
    fn metadata(&self, path: &Path) -> std::io::Result<EntryKind>;
    /// Reads one whole file.
    fn read_file(&self, path: &Path) -> std::io::Result<Vec<u8>>;
    /// Creates one directory; fails if it exists.
    fn create_dir(&self, path: &Path) -> std::io::Result<()>;
    /// Creates a new file (fails if it exists), writes every byte, syncs.
    fn write_new(&self, path: &Path, bytes: &[u8]) -> std::io::Result<()>;
    /// Renames `from` onto `to`; `to` is absent by contract.
    fn rename(&self, from: &Path, to: &Path) -> std::io::Result<()>;
    /// Removes one regular file.
    fn remove_file(&self, path: &Path) -> std::io::Result<()>;
    /// Removes one empty directory.
    fn remove_dir(&self, path: &Path) -> std::io::Result<()>;
    /// Removes a directory and everything under it.
    fn remove_dir_all(&self, path: &Path) -> std::io::Result<()>;
}

/// `std::fs`; `metadata` uses `symlink_metadata` and `entry_kind`.
pub(crate) struct RealCommitFs;

impl CommitFs for RealCommitFs {
    fn metadata(&self, path: &Path) -> std::io::Result<EntryKind> {
        std::fs::symlink_metadata(path).map(|meta| entry_kind(&meta.file_type()))
    }

    fn read_file(&self, path: &Path) -> std::io::Result<Vec<u8>> {
        std::fs::read(path)
    }

    fn create_dir(&self, path: &Path) -> std::io::Result<()> {
        std::fs::create_dir(path)
    }

    fn write_new(&self, path: &Path, bytes: &[u8]) -> std::io::Result<()> {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)?;
        file.write_all(bytes)?;
        file.sync_all()
    }

    fn rename(&self, from: &Path, to: &Path) -> std::io::Result<()> {
        std::fs::rename(from, to)
    }

    fn remove_file(&self, path: &Path) -> std::io::Result<()> {
        std::fs::remove_file(path)
    }

    fn remove_dir(&self, path: &Path) -> std::io::Result<()> {
        std::fs::remove_dir(path)
    }

    fn remove_dir_all(&self, path: &Path) -> std::io::Result<()> {
        std::fs::remove_dir_all(path)
    }
}

/// A finished commit.
pub(crate) struct Committed {
    /// `Some` when every file was installed but `STAGE_DIR` could not be
    /// removed (B-C6).
    pub(crate) cleanup: Option<Diagnostic>,
}

/// One completed mutating call the rollback journal can undo, newest last.
enum Undo {
    /// An install of `target`; undone by removing it again.
    Install {
        /// The installed file's disk path.
        target: PathBuf,
        /// Its logical path, for the failure diagnostic.
        path: SourcePath,
    },
    /// A backup; undone by renaming the file back.
    Backup {
        /// The file's place under `S/backup`.
        backup: PathBuf,
        /// The target the file was moved away from.
        target: PathBuf,
        /// Its logical path, for the failure diagnostic.
        path: SourcePath,
    },
    /// A directory created under the root for an install.
    Parent {
        /// The created directory.
        dir: PathBuf,
        /// Its `/`-joined path under the root.
        logical: String,
    },
}

/// The stage directory's disk path for `root`.
fn stage_root(root: &Path) -> PathBuf {
    root.join(STAGE_DIR)
}

/// Every ancestor logical path of `logical` strictly below the root, shallow
/// first: `"e/f/g.json"` gives `["e", "e/f"]`.
fn ancestor_logicals(logical: &str) -> Vec<String> {
    let parts: Vec<&str> = logical.split('/').collect();
    (1..parts.len())
        .map(|count| parts[..count].join("/"))
        .collect()
}

/// Creates `dir` if the caller has not created it yet this commit.
fn ensure_created(
    fs: &impl CommitFs,
    dir: &Path,
    known: &mut BTreeSet<PathBuf>,
) -> std::io::Result<()> {
    if !known.contains(dir) {
        fs.create_dir(dir)?;
        known.insert(dir.to_path_buf());
    }
    Ok(())
}

/// Read-only checks (B-C2); `files` is in lexical path order, no repeats.
pub(crate) fn check(
    fs: &impl CommitFs,
    root: &Path,
    files: &[CommitFile],
) -> Result<(), Diagnostic> {
    let stage = stage_root(root);
    match fs.metadata(&stage) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Ok(_) => {
            return Err(io_diagnostic(
                "stage",
                None,
                STAGE_DIR,
                IoKind::AlreadyExists,
            ))
        }
        Err(error) => return Err(io_diagnostic("stage", None, STAGE_DIR, io_kind(&error))),
    }
    for file in files {
        check_file(fs, root, file)?;
    }
    Ok(())
}

/// Checks one commit file's ancestors and target (B-C2 step 2).
fn check_file(fs: &impl CommitFs, root: &Path, file: &CommitFile) -> Result<(), Diagnostic> {
    let logical = file.path.as_str();
    let failed = |kind| io_diagnostic("check", Some(file.path.clone()), logical, kind);
    for ancestor in ancestor_logicals(logical) {
        match fs.metadata(&disk_path(root, &ancestor)) {
            Ok(EntryKind::Directory) => {}
            Ok(EntryKind::Symlink) => return Err(failed(IoKind::SymlinkAtDocumentPath)),
            Ok(_) => return Err(failed(IoKind::NotADirectory)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => break,
            Err(error) => return Err(failed(io_kind(&error))),
        }
    }
    let target = disk_path(root, logical);
    match fs.metadata(&target) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            if file.expected.is_some() {
                Err(failed(IoKind::SourceChanged))
            } else {
                Ok(())
            }
        }
        Err(error) => Err(failed(io_kind(&error))),
        Ok(EntryKind::File) => match &file.expected {
            None => Err(failed(IoKind::SourceChanged)),
            Some(expected) => match fs.read_file(&target) {
                Ok(bytes) if bytes == *expected => Ok(()),
                Ok(_) => Err(failed(IoKind::SourceChanged)),
                Err(error) => Err(failed(io_kind(&error))),
            },
        },
        Ok(EntryKind::Symlink) => Err(failed(IoKind::SymlinkAtDocumentPath)),
        Ok(_) => Err(failed(IoKind::NotAFile)),
    }
}

/// `check`, then stage, back up, install and clean up (B-C3–B-C6).
pub(crate) fn commit(
    fs: &impl CommitFs,
    root: &Path,
    files: &[CommitFile],
) -> Result<Committed, Diagnostic> {
    check(fs, root, files)?;
    let mut journal = Vec::new();
    match install_all(fs, root, files, &mut journal) {
        Ok(()) => Ok(Committed {
            cleanup: cleanup(fs, root),
        }),
        Err(failure) => Err(rollback(fs, root, &journal, failure)),
    }
}

/// Stages, backs up and installs every file (B-C3–B-C5), journaling each
/// completed mutating call.
fn install_all(
    fs: &impl CommitFs,
    root: &Path,
    files: &[CommitFile],
    journal: &mut Vec<Undo>,
) -> Result<(), Diagnostic> {
    let stage_dir = stage_root(root);
    let stage = stage_dir.join("stage");
    let backup = stage_dir.join("backup");
    let stage_failure =
        |error: &std::io::Error| io_diagnostic("stage", None, STAGE_DIR, io_kind(error));

    // B-C3: stage.
    fs.create_dir(&stage_dir).map_err(|e| stage_failure(&e))?;
    fs.create_dir(&stage).map_err(|e| stage_failure(&e))?;
    let mut staged_dirs = BTreeSet::from([stage.clone()]);
    for file in files {
        let Some(bytes) = &file.bytes else {
            continue;
        };
        let logical = file.path.as_str();
        let failed = |error: &std::io::Error| {
            io_diagnostic("stage", Some(file.path.clone()), logical, io_kind(error))
        };
        for ancestor in ancestor_logicals(logical) {
            ensure_created(fs, &disk_path(&stage, &ancestor), &mut staged_dirs)
                .map_err(|e| failed(&e))?;
        }
        fs.write_new(&disk_path(&stage, logical), bytes)
            .map_err(|e| failed(&e))?;
    }

    // B-C4: back up.
    fs.create_dir(&backup).map_err(|e| stage_failure(&e))?;
    let mut backup_dirs = BTreeSet::from([backup.clone()]);
    for file in files {
        if file.expected.is_none() {
            continue;
        }
        let logical = file.path.as_str();
        let failed = |error: &std::io::Error| {
            io_diagnostic("back up", Some(file.path.clone()), logical, io_kind(error))
        };
        for ancestor in ancestor_logicals(logical) {
            ensure_created(fs, &disk_path(&backup, &ancestor), &mut backup_dirs)
                .map_err(|e| failed(&e))?;
        }
        let from = disk_path(root, logical);
        let to = disk_path(&backup, logical);
        fs.rename(&from, &to).map_err(|e| failed(&e))?;
        journal.push(Undo::Backup {
            backup: to,
            target: from,
            path: file.path.clone(),
        });
    }

    // B-C5: install.
    let mut created = BTreeSet::new();
    for file in files {
        if file.bytes.is_none() {
            continue;
        }
        let logical = file.path.as_str();
        let failed = |error: &std::io::Error| {
            io_diagnostic("install", Some(file.path.clone()), logical, io_kind(error))
        };
        ensure_root_parents(fs, root, logical, &mut created, journal).map_err(|e| failed(&e))?;
        let target = disk_path(root, logical);
        fs.rename(&disk_path(&stage, logical), &target)
            .map_err(|e| failed(&e))?;
        journal.push(Undo::Install {
            target,
            path: file.path.clone(),
        });
    }
    Ok(())
}

/// Creates each missing parent of `logical` under `root`, recording every
/// created directory so a rollback can remove it again.
fn ensure_root_parents(
    fs: &impl CommitFs,
    root: &Path,
    logical: &str,
    created: &mut BTreeSet<PathBuf>,
    journal: &mut Vec<Undo>,
) -> std::io::Result<()> {
    for ancestor in ancestor_logicals(logical) {
        let dir = disk_path(root, &ancestor);
        if created.contains(&dir) {
            continue;
        }
        match fs.metadata(&dir) {
            Ok(EntryKind::Directory) => {}
            Ok(_) => fs.create_dir(&dir)?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                fs.create_dir(&dir)?;
                created.insert(dir.clone());
                journal.push(Undo::Parent {
                    dir,
                    logical: ancestor,
                });
            }
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

/// Removes the stage directory; its failure is a warning and never undoes
/// the commit (B-C6).
fn cleanup(fs: &impl CommitFs, root: &Path) -> Option<Diagnostic> {
    match fs.remove_dir_all(&stage_root(root)) {
        Ok(()) => None,
        Err(error) => {
            let mut diagnostic = io_diagnostic("remove", None, STAGE_DIR, io_kind(&error));
            diagnostic.severity = Severity::Warning;
            Some(diagnostic)
        }
    }
}

/// Undoes every journal entry in reverse (B-C7); `failure` is returned when
/// the campaign is fully restored, otherwise the first failed undo step is.
fn rollback(fs: &impl CommitFs, root: &Path, journal: &[Undo], failure: Diagnostic) -> Diagnostic {
    let mut first_failure: Option<Diagnostic> = None;
    for undo in journal.iter().rev() {
        let step: Result<(), (String, Option<SourcePath>, std::io::Error)> = match undo {
            Undo::Install { target, path } => fs
                .remove_file(target)
                .map_err(|error| (path.as_str().to_owned(), Some(path.clone()), error)),
            Undo::Backup {
                backup,
                target,
                path,
            } => fs
                .rename(backup, target)
                .map_err(|error| (path.as_str().to_owned(), Some(path.clone()), error)),
            Undo::Parent { dir, logical } => fs
                .remove_dir(dir)
                .map_err(|error| (logical.clone(), None, error)),
        };
        if let Err((logical, file, error)) = step {
            if first_failure.is_none() {
                first_failure = Some(io_diagnostic("roll back", file, &logical, io_kind(&error)));
            }
        }
    }
    match first_failure {
        Some(diagnostic) => diagnostic,
        None => {
            // The campaign is restored; a leftover stage tree only wastes
            // space, so its removal failure is ignored here.
            let _ = fs.remove_dir_all(&stage_root(root));
            failure
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crpg_data::DiagnosticCode;
    use std::cell::{Cell, RefCell};
    use std::collections::BTreeMap;
    use std::fs;

    /// A fresh unique temp directory for one case; stale leftovers are
    /// removed first so a crashed run cannot fake a result.
    fn temp_root(name: &str) -> PathBuf {
        let mut path = std::env::temp_dir();
        path.push(format!("crpg-commit-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("temp root must create");
        path
    }

    /// The contract's scene: `b/c.json` = old-c, `d.json` = old-d,
    /// `x.txt` = keep.
    fn scene(name: &str) -> PathBuf {
        let root = temp_root(name);
        fs::create_dir_all(root.join("b")).expect("scene b");
        fs::write(root.join("b/c.json"), b"old-c").expect("scene b/c.json");
        fs::write(root.join("d.json"), b"old-d").expect("scene d.json");
        fs::write(root.join("x.txt"), b"keep").expect("scene x.txt");
        root
    }

    fn logical(text: &str) -> SourcePath {
        text.parse().expect("valid logical path")
    }

    /// The contract's four-file commit set `F`.
    fn files() -> Vec<CommitFile> {
        vec![
            CommitFile {
                path: logical("a.json"),
                bytes: Some(b"new-a".to_vec()),
                expected: None,
            },
            CommitFile {
                path: logical("b/c.json"),
                bytes: Some(b"new-c".to_vec()),
                expected: Some(b"old-c".to_vec()),
            },
            CommitFile {
                path: logical("d.json"),
                bytes: None,
                expected: Some(b"old-d".to_vec()),
            },
            CommitFile {
                path: logical("e/f/g.json"),
                bytes: Some(b"new-g".to_vec()),
                expected: None,
            },
        ]
    }

    /// Every regular file under `root` (relative `/` path to bytes) plus
    /// every directory under it: the contract's `tree(d)`.
    fn tree(root: &Path) -> (BTreeMap<String, Vec<u8>>, BTreeSet<String>) {
        fn walk(
            base: &Path,
            dir: &Path,
            files: &mut BTreeMap<String, Vec<u8>>,
            dirs: &mut BTreeSet<String>,
        ) {
            let mut entries: Vec<PathBuf> = fs::read_dir(dir)
                .expect("listing must succeed")
                .map(|entry| entry.expect("entry must list").path())
                .collect();
            entries.sort();
            for entry in entries {
                let relative = entry
                    .strip_prefix(base)
                    .expect("entry under base")
                    .components()
                    .map(|part| part.as_os_str().to_string_lossy().into_owned())
                    .collect::<Vec<String>>()
                    .join("/");
                if fs::symlink_metadata(&entry)
                    .expect("metadata must succeed")
                    .is_dir()
                {
                    dirs.insert(relative);
                    walk(base, &entry, files, dirs);
                } else {
                    files.insert(relative, fs::read(&entry).expect("read must succeed"));
                }
            }
        }
        let mut files = BTreeMap::new();
        let mut dirs = BTreeSet::new();
        walk(root, root, &mut files, &mut dirs);
        (files, dirs)
    }

    /// The tree `commit` must leave after `F` succeeds.
    fn committed_tree() -> (BTreeMap<String, Vec<u8>>, BTreeSet<String>) {
        let files = [
            ("a.json", &b"new-a"[..]),
            ("b/c.json", &b"new-c"[..]),
            ("e/f/g.json", &b"new-g"[..]),
            ("x.txt", &b"keep"[..]),
        ]
        .into_iter()
        .map(|(path, bytes)| (path.to_owned(), bytes.to_vec()))
        .collect();
        let dirs = ["b", "e", "e/f"].into_iter().map(str::to_owned).collect();
        (files, dirs)
    }

    /// The B-C3–B-C5 failure texts a `Nth` injection may produce.
    fn allowed_failure(message: &str) -> bool {
        if message == "cannot stage .crpgc-apply: io_error" {
            return true;
        }
        ["a.json", "b/c.json", "d.json", "e/f/g.json"]
            .iter()
            .any(|path| {
                message == format!("cannot stage {path}: io_error")
                    || message == format!("cannot back up {path}: io_error")
                    || message == format!("cannot install {path}: io_error")
            })
    }

    // -- The injection seam (B-C2, B-C7; U-T059-1) -----------------------

    /// One injected failure rule for [`FailAt`].
    enum Rule {
        /// Fail the nth `create_dir`/`write_new`/`rename` made before
        /// roll-back starts.
        Nth(usize),
        /// Fail the first call of the named method with exactly these paths
        /// relative to the root.
        Call(&'static str, Vec<&'static str>),
        /// Fail the kth `rename` made during roll-back.
        RollbackRename(usize),
    }

    /// Wraps [`RealCommitFs`] over a real temp directory and fails each call
    /// one of its rules matches, recording whether any fired.
    struct FailAt {
        root: PathBuf,
        inner: RealCommitFs,
        rules: Vec<Rule>,
        fired: Cell<bool>,
        matched: RefCell<BTreeSet<usize>>,
        counted: Cell<usize>,
        rollback_renames: Cell<usize>,
    }

    impl FailAt {
        fn new(root: &Path, rules: Vec<Rule>) -> Self {
            Self {
                root: root.to_path_buf(),
                inner: RealCommitFs,
                rules,
                fired: Cell::new(false),
                matched: RefCell::new(BTreeSet::new()),
                counted: Cell::new(0),
                rollback_renames: Cell::new(0),
            }
        }

        /// Whether any rule fired.
        fn fired(&self) -> bool {
            self.fired.get()
        }

        fn relative(&self, path: &Path) -> String {
            path.strip_prefix(&self.root)
                .unwrap_or(path)
                .components()
                .map(|part| part.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<String>>()
                .join("/")
        }

        /// Returns the injected error when a rule matches this call.
        fn hit(&self, method: &'static str, paths: &[&Path]) -> Option<std::io::Error> {
            let relative: Vec<String> = paths.iter().map(|path| self.relative(path)).collect();
            let mut fail = false;
            if self.fired.get() {
                if method == "rename" {
                    let count = self.rollback_renames.get() + 1;
                    self.rollback_renames.set(count);
                    for (index, rule) in self.rules.iter().enumerate() {
                        if let Rule::RollbackRename(k) = rule {
                            if *k == count && self.matched.borrow_mut().insert(index) {
                                fail = true;
                            }
                        }
                    }
                }
            } else {
                if matches!(method, "create_dir" | "write_new" | "rename") {
                    let count = self.counted.get() + 1;
                    self.counted.set(count);
                    for (index, rule) in self.rules.iter().enumerate() {
                        if let Rule::Nth(n) = rule {
                            if *n == count && self.matched.borrow_mut().insert(index) {
                                fail = true;
                            }
                        }
                    }
                }
                for (index, rule) in self.rules.iter().enumerate() {
                    if let Rule::Call(name, expected) = rule {
                        let matches = *name == method
                            && relative.len() == expected.len()
                            && relative
                                .iter()
                                .zip(expected)
                                .all(|(left, right)| left == right);
                        if matches && self.matched.borrow_mut().insert(index) {
                            fail = true;
                        }
                    }
                }
            }
            if fail {
                self.fired.set(true);
                Some(std::io::Error::other("injected commit failure"))
            } else {
                None
            }
        }
    }

    impl CommitFs for FailAt {
        fn metadata(&self, path: &Path) -> std::io::Result<EntryKind> {
            self.inner.metadata(path)
        }

        fn read_file(&self, path: &Path) -> std::io::Result<Vec<u8>> {
            self.inner.read_file(path)
        }

        fn create_dir(&self, path: &Path) -> std::io::Result<()> {
            if let Some(error) = self.hit("create_dir", &[path]) {
                return Err(error);
            }
            self.inner.create_dir(path)
        }

        fn write_new(&self, path: &Path, bytes: &[u8]) -> std::io::Result<()> {
            if let Some(error) = self.hit("write_new", &[path]) {
                return Err(error);
            }
            self.inner.write_new(path, bytes)
        }

        fn rename(&self, from: &Path, to: &Path) -> std::io::Result<()> {
            if let Some(error) = self.hit("rename", &[from, to]) {
                return Err(error);
            }
            self.inner.rename(from, to)
        }

        fn remove_file(&self, path: &Path) -> std::io::Result<()> {
            if let Some(error) = self.hit("remove_file", &[path]) {
                return Err(error);
            }
            self.inner.remove_file(path)
        }

        fn remove_dir(&self, path: &Path) -> std::io::Result<()> {
            if let Some(error) = self.hit("remove_dir", &[path]) {
                return Err(error);
            }
            self.inner.remove_dir(path)
        }

        fn remove_dir_all(&self, path: &Path) -> std::io::Result<()> {
            if let Some(error) = self.hit("remove_dir_all", &[path]) {
                return Err(error);
            }
            self.inner.remove_dir_all(path)
        }
    }

    /// Delegates to `inner` and counts every mutating call: `check` must make
    /// none.
    struct CountingFs<F> {
        inner: F,
        mutations: Cell<usize>,
    }

    impl<F: CommitFs> CountingFs<F> {
        fn new(inner: F) -> Self {
            Self {
                inner,
                mutations: Cell::new(0),
            }
        }

        fn mutated(&self) {
            self.mutations.set(self.mutations.get() + 1);
        }
    }

    impl<F: CommitFs> CommitFs for CountingFs<F> {
        fn metadata(&self, path: &Path) -> std::io::Result<EntryKind> {
            self.inner.metadata(path)
        }

        fn read_file(&self, path: &Path) -> std::io::Result<Vec<u8>> {
            self.inner.read_file(path)
        }

        fn create_dir(&self, path: &Path) -> std::io::Result<()> {
            self.mutated();
            self.inner.create_dir(path)
        }

        fn write_new(&self, path: &Path, bytes: &[u8]) -> std::io::Result<()> {
            self.mutated();
            self.inner.write_new(path, bytes)
        }

        fn rename(&self, from: &Path, to: &Path) -> std::io::Result<()> {
            self.mutated();
            self.inner.rename(from, to)
        }

        fn remove_file(&self, path: &Path) -> std::io::Result<()> {
            self.mutated();
            self.inner.remove_file(path)
        }

        fn remove_dir(&self, path: &Path) -> std::io::Result<()> {
            self.mutated();
            self.inner.remove_dir(path)
        }

        fn remove_dir_all(&self, path: &Path) -> std::io::Result<()> {
            self.mutated();
            self.inner.remove_dir_all(path)
        }
    }

    /// Delegates to [`RealCommitFs`] but reports `Symlink` for the named
    /// paths, which the tests cannot create portably.
    struct SymlinkAt {
        inner: RealCommitFs,
        links: Vec<PathBuf>,
    }

    impl CommitFs for SymlinkAt {
        fn metadata(&self, path: &Path) -> std::io::Result<EntryKind> {
            if self.links.iter().any(|link| link == path) {
                Ok(EntryKind::Symlink)
            } else {
                self.inner.metadata(path)
            }
        }

        fn read_file(&self, path: &Path) -> std::io::Result<Vec<u8>> {
            self.inner.read_file(path)
        }

        fn create_dir(&self, path: &Path) -> std::io::Result<()> {
            self.inner.create_dir(path)
        }

        fn write_new(&self, path: &Path, bytes: &[u8]) -> std::io::Result<()> {
            self.inner.write_new(path, bytes)
        }

        fn rename(&self, from: &Path, to: &Path) -> std::io::Result<()> {
            self.inner.rename(from, to)
        }

        fn remove_file(&self, path: &Path) -> std::io::Result<()> {
            self.inner.remove_file(path)
        }

        fn remove_dir(&self, path: &Path) -> std::io::Result<()> {
            self.inner.remove_dir(path)
        }

        fn remove_dir_all(&self, path: &Path) -> std::io::Result<()> {
            self.inner.remove_dir_all(path)
        }
    }

    // -- The cases -------------------------------------------------------

    #[test]
    fn commits_every_file() {
        let root = scene("commits-every-file");
        let committed = commit(&RealCommitFs, &root, &files()).expect("commit must succeed");
        assert!(committed.cleanup.is_none());
        let (actual_files, actual_dirs) = tree(&root);
        let (expected_files, expected_dirs) = committed_tree();
        assert_eq!(actual_files, expected_files);
        assert_eq!(actual_dirs, expected_dirs);
        assert!(!root.join("d.json").exists());
        assert!(!root.join(STAGE_DIR).exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn every_injected_failure_restores() {
        let (expected_files, expected_dirs) = committed_tree();
        let mut fired = 0;
        for n in 1..64 {
            let root = scene(&format!("failure-{n}"));
            let before = tree(&root);
            let failing = FailAt::new(&root, vec![Rule::Nth(n)]);
            let result = commit(&failing, &root, &files());
            if !failing.fired() {
                // The nth call does not exist: this run is the control.
                let committed = result.expect("the control run succeeds");
                assert!(committed.cleanup.is_none());
                let (actual_files, actual_dirs) = tree(&root);
                assert_eq!(actual_files, expected_files);
                assert_eq!(actual_dirs, expected_dirs);
                let _ = fs::remove_dir_all(&root);
                break;
            }
            fired += 1;
            let diagnostic = match result {
                Err(diagnostic) => diagnostic,
                Ok(_) => panic!("run {n} fired but the commit succeeded"),
            };
            assert_eq!(diagnostic.code, DiagnosticCode::Io);
            assert_eq!(diagnostic.severity, Severity::Error);
            assert!(
                allowed_failure(&diagnostic.message),
                "run {n} reported an unexpected message: {}",
                diagnostic.message
            );
            assert_eq!(
                tree(&root),
                before,
                "run {n} left a byte, file or directory different"
            );
            let _ = fs::remove_dir_all(&root);
        }
        assert!(fired >= 9, "only {fired} injected failures fired");
    }

    #[test]
    fn rollback_failure_keeps_the_backup() {
        let root = scene("rollback-failure");
        let failing = FailAt::new(
            &root,
            vec![
                Rule::Call("rename", vec![".crpgc-apply/stage/a.json", "a.json"]),
                Rule::RollbackRename(1),
            ],
        );
        let result = commit(&failing, &root, &files());
        let diagnostic = match result {
            Err(diagnostic) => diagnostic,
            Ok(_) => panic!("the failing install and roll-back must refuse"),
        };
        assert_eq!(diagnostic.code, DiagnosticCode::Io);
        assert_eq!(diagnostic.message, "cannot roll back d.json: io_error");
        assert_eq!(diagnostic.file, Some(logical("d.json")));
        assert_eq!(
            fs::read(root.join(STAGE_DIR).join("backup").join("d.json")).expect("kept backup"),
            b"old-d"
        );
        assert_eq!(
            fs::read(root.join("b").join("c.json")).expect("restored file"),
            b"old-c"
        );
        assert!(!root.join("a.json").exists());
        assert!(!root.join("e").exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn cleanup_failure_still_commits() {
        let root = scene("cleanup-failure");
        let failing = FailAt::new(
            &root,
            vec![Rule::Call("remove_dir_all", vec![".crpgc-apply"])],
        );
        let committed = match commit(&failing, &root, &files()) {
            Ok(committed) => committed,
            Err(diagnostic) => panic!("cleanup failure must not fail: {}", diagnostic.message),
        };
        let cleanup = committed.cleanup.expect("the cleanup failure is reported");
        assert_eq!(cleanup.severity, Severity::Warning);
        assert_eq!(cleanup.message, "cannot remove .crpgc-apply: io_error");
        let (actual_files, actual_dirs) = tree(&root);
        let campaign_files: BTreeMap<String, Vec<u8>> = actual_files
            .into_iter()
            .filter(|(path, _)| !path.starts_with(STAGE_DIR))
            .collect();
        let (expected_files, _) = committed_tree();
        assert_eq!(campaign_files, expected_files);
        assert!(actual_dirs.contains(STAGE_DIR));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn check_refusals() {
        // (1) An empty stage directory is already there.
        let root = scene("check-stage");
        fs::create_dir(root.join(STAGE_DIR)).expect("plant stage");
        let counting = CountingFs::new(RealCommitFs);
        let diagnostic = check(&counting, &root, &files()).expect_err("stage present");
        assert_eq!(
            diagnostic.message,
            "cannot stage .crpgc-apply: already_exists"
        );
        assert!(diagnostic.file.is_none());
        assert_eq!(counting.mutations.get(), 0);
        let _ = fs::remove_dir_all(&root);

        // (2) A replaced target holds other bytes.
        let root = scene("check-changed");
        fs::write(root.join("b/c.json"), b"other").expect("change b/c.json");
        let counting = CountingFs::new(RealCommitFs);
        let diagnostic = check(&counting, &root, &files()).expect_err("b/c.json changed");
        assert_eq!(diagnostic.message, "cannot check b/c.json: source_changed");
        assert_eq!(diagnostic.file, Some(logical("b/c.json")));
        assert_eq!(counting.mutations.get(), 0);
        let _ = fs::remove_dir_all(&root);

        // (3) A target that must be absent is present.
        let root = scene("check-present");
        fs::write(root.join("a.json"), b"present").expect("plant a.json");
        let counting = CountingFs::new(RealCommitFs);
        let diagnostic = check(&counting, &root, &files()).expect_err("a.json present");
        assert_eq!(diagnostic.message, "cannot check a.json: source_changed");
        assert_eq!(diagnostic.file, Some(logical("a.json")));
        assert_eq!(counting.mutations.get(), 0);
        let _ = fs::remove_dir_all(&root);

        // (4) A target is a directory.
        let root = scene("check-directory");
        fs::create_dir(root.join("a.json")).expect("plant directory target");
        let counting = CountingFs::new(RealCommitFs);
        let diagnostic = check(&counting, &root, &files()).expect_err("a.json is a directory");
        assert_eq!(diagnostic.message, "cannot check a.json: not_a_file");
        assert_eq!(diagnostic.file, Some(logical("a.json")));
        assert_eq!(counting.mutations.get(), 0);
        let _ = fs::remove_dir_all(&root);

        // (5) An ancestor is a file.
        let root = scene("check-ancestor-file");
        fs::write(root.join("e"), b"file").expect("plant e as a file");
        let counting = CountingFs::new(RealCommitFs);
        let diagnostic = check(&counting, &root, &files()).expect_err("e is a file");
        assert_eq!(
            diagnostic.message,
            "cannot check e/f/g.json: not_a_directory"
        );
        assert_eq!(diagnostic.file, Some(logical("e/f/g.json")));
        assert_eq!(counting.mutations.get(), 0);
        let _ = fs::remove_dir_all(&root);

        // (6) A target, then an ancestor, is a symlink.
        let root = scene("check-symlink-target");
        let counting = CountingFs::new(SymlinkAt {
            inner: RealCommitFs,
            links: vec![root.join("b").join("c.json")],
        });
        let diagnostic = check(&counting, &root, &files()).expect_err("b/c.json is a symlink");
        assert_eq!(
            diagnostic.message,
            "cannot check b/c.json: symlink_at_document_path"
        );
        assert_eq!(diagnostic.file, Some(logical("b/c.json")));
        assert_eq!(counting.mutations.get(), 0);
        let _ = fs::remove_dir_all(&root);

        let root = scene("check-symlink-ancestor");
        let counting = CountingFs::new(SymlinkAt {
            inner: RealCommitFs,
            links: vec![root.join("e")],
        });
        let diagnostic = check(&counting, &root, &files()).expect_err("e is a symlink");
        assert_eq!(
            diagnostic.message,
            "cannot check e/f/g.json: symlink_at_document_path"
        );
        assert_eq!(diagnostic.file, Some(logical("e/f/g.json")));
        assert_eq!(counting.mutations.get(), 0);
        let _ = fs::remove_dir_all(&root);
    }
}
