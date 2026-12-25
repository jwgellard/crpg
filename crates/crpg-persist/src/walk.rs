//! Bounded, payload-neutral campaign-directory walker (T192, ADR-0039 A3.3).
//!
//! [`walk_campaign`] walks a campaign root in sorted depth-first pre-order,
//! passing every non-directory logical path to the caller's classifier and
//! reading the classified regular files it selects. Every walk is bounded by a
//! [`WalkLimits`] value and never follows a link.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fmt;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

/// The logical path the root and non-listable failures name.
pub const ROOT_LOGICAL: &str = "<campaign-root>";

/// Observed entry shape. The walker never follows links.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    /// Ordinary directory.
    Directory,
    /// Ordinary regular file.
    File,
    /// Symbolic link, never followed.
    Symlink,
    /// Anything else (socket, device, FIFO and the like).
    Other,
}

/// The file-system seam. Links are never followed.
pub trait WalkFs {
    /// Reader type for a regular file.
    type Reader: std::io::Read;

    /// The kind at `path`, without following a link.
    fn metadata(&self, path: &Path) -> io::Result<EntryKind>;

    /// At most `max_names` names of directory `path`, in any order.
    fn read_dir_names(&self, path: &Path, max_names: usize) -> io::Result<Vec<OsString>>;

    /// A reader over the regular file at `path`.
    fn open(&self, path: &Path) -> io::Result<Self::Reader>;
}

/// `std::fs`: `symlink_metadata`, the first `max_names` of `read_dir`, `File::open`.
pub struct RealFs;

impl WalkFs for RealFs {
    type Reader = fs::File;

    fn metadata(&self, path: &Path) -> io::Result<EntryKind> {
        path.symlink_metadata()
            .map(|meta| entry_kind(&meta.file_type()))
    }

    fn read_dir_names(&self, path: &Path, max_names: usize) -> io::Result<Vec<OsString>> {
        let mut names = Vec::new();
        for entry in fs::read_dir(path)?.take(max_names) {
            names.push(entry?.file_name());
        }
        Ok(names)
    }

    fn open(&self, path: &Path) -> io::Result<Self::Reader> {
        fs::File::open(path)
    }
}

fn entry_kind(file_type: &fs::FileType) -> EntryKind {
    if file_type.is_symlink() {
        EntryKind::Symlink
    } else if file_type.is_dir() {
        EntryKind::Directory
    } else if file_type.is_file() {
        EntryKind::File
    } else {
        EntryKind::Other
    }
}

/// All four limits are required; there is no default and no unbounded form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WalkLimits {
    /// Maximum bytes read from one document.
    pub file_bytes: u64,
    /// Maximum entry names listed, all kinds included.
    pub entries: usize,
    /// Maximum directory depth below the root (the root is depth 0).
    pub depth: usize,
    /// Maximum bytes read across all documents.
    pub total_bytes: u64,
}

/// The walk step that failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WalkOp {
    /// Opening the root and checking its ancestors.
    OpenRoot,
    /// Listing a directory.
    List,
    /// Observing or classifying an entry.
    Classify,
    /// Opening or reading a classified regular file.
    Read,
}

impl fmt::Display for WalkOp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::OpenRoot => "open root",
            Self::List => "list",
            Self::Classify => "classify",
            Self::Read => "read",
        })
    }
}

/// The pinned error kind of a walk I/O failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WalkIoKind {
    /// The target was missing.
    NotFound,
    /// Permission was denied.
    PermissionDenied,
    /// An ancestor or the root is not a directory.
    NotADirectory,
    /// A symbolic link occupies a root or recognized document path.
    SymlinkAtDocumentPath,
    /// A root or entry name is not valid Unicode.
    NonUnicodeComponent,
    /// A recognized document path has a non-file, non-link kind.
    ///
    /// Spelled `io_error` in `Display`, like `Other`.
    NotAFile,
    /// Any other I/O failure.
    Other,
}

impl fmt::Display for WalkIoKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotFound => "not_found",
            Self::PermissionDenied => "permission_denied",
            Self::NotADirectory => "not_a_directory",
            Self::SymlinkAtDocumentPath => "symlink_at_document_path",
            Self::NonUnicodeComponent => "non_unicode_component",
            Self::NotAFile | Self::Other => "io_error",
        })
    }
}

/// The walk limit that was exceeded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WalkLimit {
    /// One document exceeded `WalkLimits::file_bytes`.
    FileBytes,
    /// A directory listing exceeded the remaining entry budget.
    Entries,
    /// Entering a directory exceeded `WalkLimits::depth`.
    Depth,
    /// The running total of read bytes exceeded `WalkLimits::total_bytes`.
    TotalBytes,
}

impl fmt::Display for WalkLimit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::FileBytes => "file_bytes",
            Self::Entries => "entries",
            Self::Depth => "depth",
            Self::TotalBytes => "total_bytes",
        })
    }
}

/// Every campaign-walk failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WalkError<E> {
    /// A file-system operation failed.
    Io {
        /// The step that failed.
        op: WalkOp,
        /// The `/`-joined logical path, or `ROOT_LOGICAL`.
        logical: String,
        /// The pinned error kind.
        kind: WalkIoKind,
    },
    /// The caller's classifier rejected a non-directory logical path.
    Classify {
        /// The logical path passed to the classifier.
        logical: String,
        /// The classifier's error.
        error: E,
    },
    /// A walk limit was exceeded.
    Limit {
        /// The limit exceeded.
        limit: WalkLimit,
        /// The logical path the limit names.
        logical: String,
    },
}

impl<E: fmt::Display> fmt::Display for WalkError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { op, logical, kind } => write!(f, "cannot {op} {logical}: {kind}"),
            Self::Classify { logical, error } => write!(f, "cannot classify {logical}: {error}"),
            Self::Limit { limit, logical } => write!(f, "{limit} limit exceeded at {logical}"),
        }
    }
}

impl<E: fmt::Debug + fmt::Display> std::error::Error for WalkError<E> {}

fn io_kind(error: &io::Error) -> WalkIoKind {
    match error.kind() {
        io::ErrorKind::NotFound => WalkIoKind::NotFound,
        io::ErrorKind::PermissionDenied => WalkIoKind::PermissionDenied,
        _ => WalkIoKind::Other,
    }
}

fn io_error<E>(op: WalkOp, logical: &str, kind: WalkIoKind) -> WalkError<E> {
    WalkError::Io {
        op,
        logical: logical.to_owned(),
        kind,
    }
}

fn dir_logical(logical_dir: &str) -> &str {
    if logical_dir.is_empty() {
        ROOT_LOGICAL
    } else {
        logical_dir
    }
}

fn check_root_path<F: WalkFs>(fs: &F, path: &Path) -> Result<(), WalkIoKind> {
    match fs.metadata(path) {
        Ok(EntryKind::Directory) => Ok(()),
        Ok(EntryKind::Symlink) => Err(WalkIoKind::SymlinkAtDocumentPath),
        Ok(EntryKind::File) | Ok(EntryKind::Other) => Err(WalkIoKind::NotADirectory),
        Err(error) => Err(io_kind(&error)),
    }
}

fn check_root<F: WalkFs, E>(fs: &F, root: &Path) -> Result<(), WalkError<E>> {
    if root.to_str().is_none() {
        return Err(io_error(
            WalkOp::OpenRoot,
            ROOT_LOGICAL,
            WalkIoKind::NonUnicodeComponent,
        ));
    }
    let mut ancestors: Vec<&Path> = root.ancestors().skip(1).collect();
    ancestors.reverse();
    for ancestor in ancestors {
        if ancestor.as_os_str().is_empty() {
            continue;
        }
        check_root_path(fs, ancestor)
            .map_err(|kind| io_error(WalkOp::OpenRoot, ROOT_LOGICAL, kind))?;
    }
    check_root_path(fs, root).map_err(|kind| io_error(WalkOp::OpenRoot, ROOT_LOGICAL, kind))?;
    Ok(())
}

struct Walker<'a, F: WalkFs, K: Ord, E, C: FnMut(&str) -> Result<Option<K>, E>> {
    fs: &'a F,
    limits: &'a WalkLimits,
    classify: C,
    files: BTreeMap<K, Vec<u8>>,
    paths: Vec<PathBuf>,
    remaining: usize,
    total_bytes: u64,
}

impl<F: WalkFs, K: Ord, E, C: FnMut(&str) -> Result<Option<K>, E>> Walker<'_, F, K, E, C> {
    fn walk_dir(
        &mut self,
        disk_dir: &Path,
        logical_dir: &str,
        depth: usize,
    ) -> Result<(), WalkError<E>> {
        if depth > self.limits.depth {
            return Err(WalkError::Limit {
                limit: WalkLimit::Depth,
                logical: dir_logical(logical_dir).to_owned(),
            });
        }
        let max_names = self.remaining.saturating_add(1);
        let mut names = self
            .fs
            .read_dir_names(disk_dir, max_names)
            .map_err(|error| io_error(WalkOp::List, dir_logical(logical_dir), io_kind(&error)))?;
        if names.len() > self.remaining {
            return Err(WalkError::Limit {
                limit: WalkLimit::Entries,
                logical: dir_logical(logical_dir).to_owned(),
            });
        }
        self.remaining -= names.len();
        names.sort_by(|a, b| a.as_encoded_bytes().cmp(b.as_encoded_bytes()));
        for name in names {
            let Some(name_text) = name.to_str() else {
                return Err(io_error(
                    WalkOp::List,
                    ROOT_LOGICAL,
                    WalkIoKind::NonUnicodeComponent,
                ));
            };
            let logical = if logical_dir.is_empty() {
                name_text.to_owned()
            } else {
                format!("{logical_dir}/{name_text}")
            };
            let disk_child = disk_dir.join(&name);
            let kind = self
                .fs
                .metadata(&disk_child)
                .map_err(|error| io_error(WalkOp::Classify, &logical, io_kind(&error)))?;
            if kind == EntryKind::Directory {
                self.walk_dir(&disk_child, &logical, depth + 1)?;
            } else {
                self.walk_file_entry(&disk_child, &logical, kind)?;
            }
        }
        Ok(())
    }

    fn walk_file_entry(
        &mut self,
        disk_path: &Path,
        logical: &str,
        kind: EntryKind,
    ) -> Result<(), WalkError<E>> {
        if kind == EntryKind::File {
            self.paths.push(disk_path.to_path_buf());
        }
        let key = match (self.classify)(logical) {
            Err(error) => {
                return Err(WalkError::Classify {
                    logical: logical.to_owned(),
                    error,
                })
            }
            Ok(None) => return Ok(()),
            Ok(Some(key)) => key,
        };
        match kind {
            EntryKind::File => self.read_file(disk_path, logical, key),
            EntryKind::Symlink => Err(io_error(
                WalkOp::Classify,
                logical,
                WalkIoKind::SymlinkAtDocumentPath,
            )),
            EntryKind::Other => Err(io_error(WalkOp::Classify, logical, WalkIoKind::NotAFile)),
            EntryKind::Directory => Ok(()),
        }
    }

    fn read_file(&mut self, disk_path: &Path, logical: &str, key: K) -> Result<(), WalkError<E>> {
        let reader = self
            .fs
            .open(disk_path)
            .map_err(|error| io_error(WalkOp::Read, logical, io_kind(&error)))?;
        let cap = self.limits.file_bytes.saturating_add(1);
        let mut bytes = Vec::new();
        reader
            .take(cap)
            .read_to_end(&mut bytes)
            .map_err(|error| io_error(WalkOp::Read, logical, io_kind(&error)))?;
        if bytes.len() as u64 > self.limits.file_bytes {
            return Err(WalkError::Limit {
                limit: WalkLimit::FileBytes,
                logical: logical.to_owned(),
            });
        }
        let total = self.total_bytes.saturating_add(bytes.len() as u64);
        if total > self.limits.total_bytes {
            return Err(WalkError::Limit {
                limit: WalkLimit::TotalBytes,
                logical: logical.to_owned(),
            });
        }
        self.total_bytes = total;
        self.files.insert(key, bytes);
        Ok(())
    }
}

/// Sorted depth-first walk of `root`; a classified regular file is read.
pub fn walk_campaign<F: WalkFs, K: Ord, E>(
    fs: &F,
    root: &Path,
    limits: &WalkLimits,
    classify: impl FnMut(&str) -> Result<Option<K>, E>,
) -> Result<BTreeMap<K, Vec<u8>>, WalkError<E>> {
    walk_campaign_with_paths(fs, root, limits, classify).map(|(files, _)| files)
}

/// The same walk; also every regular file observed (ignored ones included),
/// as `root`-joined disk paths in walk order.
#[allow(clippy::type_complexity)]
pub fn walk_campaign_with_paths<F: WalkFs, K: Ord, E>(
    fs: &F,
    root: &Path,
    limits: &WalkLimits,
    classify: impl FnMut(&str) -> Result<Option<K>, E>,
) -> Result<(BTreeMap<K, Vec<u8>>, Vec<PathBuf>), WalkError<E>> {
    check_root(fs, root)?;
    let mut walker = Walker {
        fs,
        limits,
        classify,
        files: BTreeMap::new(),
        paths: Vec::new(),
        remaining: limits.entries,
        total_bytes: 0,
    };
    walker.walk_dir(root, "", 0)?;
    Ok((walker.files, walker.paths))
}
