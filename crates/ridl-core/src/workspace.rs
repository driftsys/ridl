//! Filesystem discovery: from an entry path to a loaded [`Workspace`]
//! (ADR-0002 §1, §4–5).
//!
//! This is the only module in the crate that touches the filesystem, and it
//! sits behind the default-on `fs` feature (ADR-0007 decision 5) so the crate
//! still builds for `wasm32-unknown-unknown` with `--no-default-features`.
//!
//! [`load_workspace`] walks from an entry path — a source file, a package
//! directory, or a workspace root — reads the `ridl.toml` manifests, loads
//! every source file (`.typl`, `.ridl` and `.rsdl` alike — a package may mix
//! them) into [`InputFile`] inputs, and enforces the package↔directory law
//! (typl reference §3.1): every file in a package directory must declare that
//! directory's package name (TYPL-002), and more than one `package`
//! declaration in a file is TYPL-001. A `.rxdl` or `.rmdl` file in a package
//! directory is not loaded: those profiles have no implementation, so each
//! such file draws the warning RIDL-417 on the file itself. A bare `.typl`,
//! `.ridl` or `.rsdl` file with no manifest anywhere up the tree loads in
//! **single-file mode**: one synthetic package named from the file's
//! declared package, exempt from TYPL-002. A bare `.rxdl` or `.rmdl` file is
//! an [`io::ErrorKind::InvalidInput`] error that names the extension, because
//! nothing in it can be compiled. An entry file with any other extension, or
//! with none, is the same error with or without a manifest, except a
//! `ridl.toml`, which names its workspace ([`entry_refusal`]). A unit's manifest directory is read for an
//! `interfaces.lock`, which rides on every [`Package`] of the unit as its
//! [`PackageLock`]; the bare file's directory is read the same way. A lock in
//! any other directory is not read (RIDL-416), and a malformed one is
//! RIDL-410 on the file's own line (lock design §2, §8).
//!
//! Problems in loaded content — manifest diagnostics, the law violations, a
//! nested workspace (MANI-004), a broken member (MANI-008), a file that is
//! not valid UTF-8 — are accumulated [`Diagnostic`]s, never an error return
//! (ADR-0004 §5). `std::io::Error` is reserved for real filesystem failures
//! and for an entry the loader cannot compile at all: the bare `.rxdl` or
//! `.rmdl` file, and a file [`entry_refusal`] refuses.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use ridl_ir::codegen::{header_control_character, normalise_header};
use ridl_syntax::ast::{AstNode as _, SourceFile};
use rowan::{TextRange, TextSize};

#[cfg(feature = "fetch")]
use crate::cache::Cache;
use crate::db::{InputFile, RidlDatabase, parse_file};
use crate::diag::{DiagCode, Diagnostic, FileId, Severity, SourceMap, Span};
#[cfg(feature = "fetch")]
use crate::fetch::{Frozen, detached, materialize_imports};
use crate::instance_lock;
use crate::interface_lock;
use crate::lint::{LintLevels, LintScopes};
#[cfg(feature = "fetch")]
use crate::lock::{read_lockfile, write_lockfile};
use crate::manifest::{
    BackendTable, Limits, Manifest, ManifestKind, TimingDefaults, parse_manifest,
};
use crate::package::{
    InstanceLockFile, Package, PackageLock, PackageOrigin, Workspace, package_declarations,
};
use crate::release::{
    Release, ReleasePin, check_release_pin, is_release_refusal, parse_release_pin, pin_value,
};

/// One unit's `[limits]` table and the manifest it was read from. A unit with
/// no `[limits]` table has no [`UnitLimits`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitLimits {
    /// The unit's `ridl.toml`, which the byte ranges in `limits` point into.
    pub manifest: FileId,
    pub limits: Limits,
}

/// The result of [`load_workspace`]: the salsa [`Workspace`] input, the
/// diagnostics the load accumulated, the interned path+text table the
/// diagnostics' [`Span`]s point into (what the caller hands to
/// [`render`](crate::diag::render())), and the effective lint levels by
/// directory (ADR-0024 decision 10): one scope for the workspace root,
/// one per member, one for a standalone package, none in single-file mode.
/// The scope keys are the directories in the same path form as the file
/// paths in `sources`, so [`LintScopes::for_path`] resolves a recorded path.
pub struct LoadedWorkspace {
    pub workspace: Workspace,
    pub diagnostics: Vec<Diagnostic>,
    pub sources: SourceMap,
    pub lints: LintScopes,
    /// The text of the file named by the root manifest's `[codegen]
    /// header-file`, normalised by [`ridl_ir::codegen::normalise_header`];
    /// `None` when no file is named, when the file holds no text, and in
    /// single-file mode.
    pub codegen_header: Option<String>,
    /// The root manifest's `[backend.<name>]` tables, keyed by backend name;
    /// empty when the root names none and in single-file mode. A workspace
    /// member's manifest cannot carry one (MANI-016).
    pub backends: BTreeMap<String, BackendTable>,
    /// Each unit's `[limits]` table, keyed by the `[package]` name of the
    /// unit's manifest, for each loaded local and remote unit. A table
    /// applies to its own unit only: a workspace root's `[limits]` is not
    /// carried to its members, and a unit with no table has no entry. Empty
    /// in single-file mode.
    pub unit_limits: BTreeMap<String, UnitLimits>,
    /// The member directory the entry lies in, when the entry is inside a
    /// member of the loaded workspace ([`find_root`] walked from the member to
    /// its workspace, or the entry named a path below a member); `None` for
    /// an entry at the workspace root, a standalone package, or single-file
    /// mode. The whole workspace is loaded and checked either way; a command
    /// that reports diagnostics reports only those under this directory
    /// (ADR-0024 decision 9). The path is in the same form as the file paths
    /// in `sources`.
    pub report_scope: Option<PathBuf>,
    /// The loaded units: each `[package]` manifest's `name` mapped to its
    /// directory, in the path form of the file paths in `sources`. A
    /// workspace root is not a unit; its members are. In single-file mode the
    /// one unit is the file's package, mapped to the file's directory.
    pub units: BTreeMap<String, PathBuf>,
    /// The dotted `name` of the root manifest's `[package]`, read from the
    /// manifest this load already parsed. `None` when the root is a
    /// `[workspace]` manifest, which names no package, when the manifest did
    /// not parse, and in single-file mode. A caller that needs it must not
    /// find the root and parse the manifest again (driftsys/ridl#760).
    pub root_package: Option<String>,
    /// The union of the consumer's `[imports]` (ADR-0002 §5): the root
    /// manifest's and every member's, whether or not the member's tree
    /// loaded. Empty in single-file mode.
    pub imports: ImportUnion,
    /// The remote units loaded, keyed by unit name (the `[package] name` of
    /// the unit's manifest, which equals the `[imports]` key). Empty when the
    /// load took no [`RemoteAccess`], in single-file mode, and for a consumer
    /// with no `[imports]`. A unit whose tree was not loaded is not here: one
    /// with no `[package]` manifest at the top, or whose top-level manifest
    /// does not parse, or whose name no key names
    /// (MANI-105), or that claims a source package another unit declares
    /// (MANI-014). A unit named by one key and by a second key that is not
    /// its name is here under its name; the second key draws MANI-105 and
    /// binds nothing.
    pub remote_units: BTreeMap<String, MaterializedUnit>,
    /// The `instances.lock` beside the root manifest, or beside the bare
    /// source file in single-file mode (rsdl §7). `None` when the file is
    /// absent, and when it is malformed, which is RSDL-315 in `diagnostics`.
    pub instance_lock: Option<InstanceLockFile>,
    /// The directory `instance_lock` is read from, and `ridl lock` is given:
    /// the root manifest's directory, or the bare file's directory. Empty for
    /// a source text with no directory.
    pub instance_lock_dir: PathBuf,
}

/// The union of a consumer's `[imports]` (ADR-0002 §5): every URL, mapped to
/// the keys that name it across the root manifest and every member. Keyed by
/// URL so that one key pinned to two URLs by two members keeps both URLs, and
/// two keys naming one URL fetch it once.
pub type ImportUnion = BTreeMap<String, BTreeSet<String>>;

/// The name of the directory at the manifest root that holds the remote
/// units `ridl vendor` writes, one under `vendor/<key>/` per `[imports]`
/// key (ADR-0002 §7). The workspace walk never loads it as a source tree:
/// in workspace mode a `members` entry that names it, or a path under it,
/// is MANI-017; in standalone mode a source file under it that is not inside
/// a key-named directory is MANI-018. A remote unit's own `vendor/`, at the
/// top of its tree, is skipped without a diagnostic when the unit is loaded.
/// A directory named `vendor` deeper in a unit's tree is an ordinary source
/// package.
pub const VENDOR_DIR: &str = "vendor";

/// One remote unit the read path found: its URL, the directory that holds its
/// tree, and the `tree` hash the directory was verified against.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaterializedUnit {
    pub url: String,
    pub dir: PathBuf,
    pub tree: String,
}

/// Whether a load reads `<manifest root>/vendor/<key>/` before the cache
/// ([`VENDOR_DIR`]).
#[cfg(feature = "fetch")]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum VendorRead {
    Read,
    Skip,
}

/// How a load reaches remote units: whether `vendor/` is read first, the
/// cache to read them from, and whether a unit neither holds may be fetched.
#[cfg(feature = "fetch")]
#[derive(Clone, Copy)]
pub struct RemoteAccess<'a> {
    /// [`Frozen::Yes`] never fetches and never writes `ridl.lock`.
    pub frozen: Frozen,
    pub cache: &'a Cache,
    pub vendor: VendorRead,
}

#[cfg(feature = "fetch")]
impl<'a> RemoteAccess<'a> {
    /// The ordinary access: `vendor/`, then the cache, then (not frozen) a
    /// fetch.
    pub fn new(frozen: Frozen, cache: &'a Cache) -> Self {
        RemoteAccess {
            frozen,
            cache,
            vendor: VendorRead::Read,
        }
    }

    /// The access of `ridl vendor`: the cache, then a fetch. `vendor/` is
    /// what that command writes, not what it reads.
    pub fn refresh(cache: &'a Cache) -> Self {
        RemoteAccess {
            frozen: Frozen::No,
            cache,
            vendor: VendorRead::Skip,
        }
    }
}

/// Unsaved source text for a file in a loaded package directory.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Overlay {
    pub path: PathBuf,
    pub text: String,
}

/// A filesystem failure or an overlay that cannot belong to the workspace.
///
/// `Io` also carries the refusal of an entry file that is not a source file,
/// and of a lone `.rxdl` or `.rmdl` entry in single-file mode: an
/// [`io::ErrorKind::InvalidInput`] error that names the extension (see
/// [`load_workspace`]).
#[derive(Debug)]
pub enum LoadError {
    Io(io::Error),
    OverlayNotSource(PathBuf),
    OverlayOutsideWorkspace {
        path: PathBuf,
        missing_directory: bool,
    },
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(e) => write!(f, "{e}"),
            Self::OverlayNotSource(p) => write!(
                f,
                "overlay `{}` is not a `.typl`, `.ridl`, `.rsdl`, `.rxdl` or `.rmdl` file",
                p.display()
            ),
            Self::OverlayOutsideWorkspace {
                path,
                missing_directory: true,
            } => write!(
                f,
                "overlay `{}` is in a directory that does not exist; create the directory first",
                path.display()
            ),
            Self::OverlayOutsideWorkspace {
                path,
                missing_directory: false,
            } => write!(
                f,
                "overlay `{}` is not in a package directory of the workspace loaded from this path",
                path.display()
            ),
        }
    }
}

impl std::error::Error for LoadError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(e) => Some(e),
            _ => None,
        }
    }
}

impl From<io::Error> for LoadError {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

/// The extension of a file the loader recognises but does not compile,
/// `rxdl` or `rmdl`: those profiles have no implementation. `None` for any
/// other path.
fn unsupported_extension(path: &Path) -> Option<&str> {
    path.extension()
        .and_then(|ext| ext.to_str())
        .filter(|ext| *ext == "rxdl" || *ext == "rmdl")
}

/// Why a file that a caller names is not read as a source file, or `None` when
/// its extension is `typl`, `ridl` or `rsdl` in any letter case. The check is
/// on the path as named: the file is not opened, and a symbolic link is not
/// followed.
///
/// The loader applies it, through [`entry_refusal`], to an entry that is a
/// file. A directory walk does not use it: a walk ignores a file with another
/// extension.
pub fn source_extension_refusal(path: &Path) -> Option<String> {
    let extension = path.extension().and_then(|extension| extension.to_str());
    if extension.is_some_and(|extension| {
        ["typl", "ridl", "rsdl"]
            .iter()
            .any(|known| extension.eq_ignore_ascii_case(known))
    }) {
        return None;
    }
    if let Some(extension) = unsupported_extension(path) {
        return Some(format!(
            "`{}` is not compiled: `.{extension}` is not a supported source file extension (the {extension} profile has no implementation); the source file extensions are `.typl`, `.ridl` and `.rsdl`",
            path.display()
        ));
    }
    let cause = match path.extension() {
        Some(extension) => format!("`.{}` is not a RIDL extension", extension.to_string_lossy()),
        None => "it has no extension".to_string(),
    };
    Some(format!(
        "`{}` is not a source file: {cause}; the source file extensions are `.typl`, `.ridl` and `.rsdl`",
        path.display()
    ))
}

/// [`source_extension_refusal`] for the path a command takes as its entry.
/// `None` for a path that is not a file, for a `ridl.toml` (in any letter case,
/// for a file system that ignores case), which names its
/// workspace and is not read as a source file, and for a `.rxdl` or `.rmdl`
/// file, which the loader handles itself: it refuses a bare one and reports
/// RIDL-417 for one in a package directory.
pub fn entry_refusal(path: &Path) -> Option<String> {
    if !path.is_file()
        || path
            .file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case("ridl.toml"))
        || unsupported_extension(path).is_some()
    {
        return None;
    }
    source_extension_refusal(path)
}

/// The comparison key for a path: its parent directory canonicalised, joined
/// with its file name. `None` when the parent directory does not exist.
fn overlay_key(path: &Path) -> Option<PathBuf> {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir().ok()?.join(path)
    };
    Some(
        absolute
            .parent()?
            .canonicalize()
            .ok()?
            .join(absolute.file_name()?),
    )
}

/// Loads the workspace reachable from `entry` into `db`.
///
/// `entry` may be:
///
/// - a `.typl`, `.ridl` or `.rsdl` file — [`find_root`] from the file's
///   directory is the root; with no manifest anywhere up the tree the file
///   loads in single-file mode. A `.rxdl` or `.rmdl` entry in single-file
///   mode is an [`io::ErrorKind::InvalidInput`] error that names the
///   extension; inside a package directory it draws RIDL-417, as every
///   such file in the directory does. A file with any other extension, or
///   with none, is an [`io::ErrorKind::InvalidInput`] error that names it
///   ([`entry_refusal`]); a `ridl.toml` is accepted and names its workspace;
/// - a package directory or workspace root — [`find_root`] from the
///   directory is the root; a `[package]` manifest loads that package's
///   directory tree, a `[workspace]` manifest loads every member.
///
/// An entry inside a workspace member loads the whole workspace, so the
/// root's `[lints]`, `[defaults]` and `[imports]` apply to the member
/// and its imports of sibling members resolve;
/// [`LoadedWorkspace::report_scope`] records the member.
///
/// `[imports]` maps stay scoped per ADR-0002 §5: each [`Package`] carries the
/// `[imports]` of the manifest governing its directory tree (step 2), and
/// [`Workspace::imports`] holds only the workspace root's `[imports]` (step
/// 3, the shared default). Nothing is merged — a member's pin never leaks to
/// a sibling member; the resolver in `ridl-sem` walks the order itself. In a
/// standalone package load the manifest's `[imports]` ride on its packages and
/// [`Workspace::imports`] is empty.
pub fn load_workspace(
    db: &mut RidlDatabase,
    entry: &Path,
    running: Release,
) -> io::Result<LoadedWorkspace> {
    load_workspace_with(db, entry, &[], running).map_err(|error| match error {
        LoadError::Io(e) => e,
        _ => unreachable!("no overlay error is possible without overlays"),
    })
}

/// Loads a workspace with unsaved source text substituted before parsing.
/// Loads no remote unit: [`LoadedWorkspace::imports`] is filled and
/// [`LoadedWorkspace::remote_units`] stays empty.
pub fn load_workspace_with(
    db: &mut RidlDatabase,
    entry: &Path,
    overlays: &[Overlay],
    running: Release,
) -> Result<LoadedWorkspace, LoadError> {
    #[cfg(feature = "fetch")]
    {
        load_inner(db, entry, overlays, None, running)
    }
    #[cfg(not(feature = "fetch"))]
    {
        load_inner(db, entry, overlays, running)
    }
}

/// [`load_workspace_with`], then every remote unit of the consumer's
/// `[imports]` (ADR-0002 §5, §7): the union of the root's and every member's
/// pins is materialized through [`materialize_imports`] — a vendored tree
/// under `<manifest root>/vendor/<key>/` whose `tree` `ridl.lock` pins, else
/// a cache hit against `ridl.lock`, else a fetch under [`Frozen::No`]
/// (`vendor/` is read only under [`VendorRead::Read`]) — and each unit's
/// tree is loaded as packages of origin [`PackageOrigin::Remote`]. Under
/// [`Frozen::No`] and with no materialization error, `ridl.lock` at the
/// manifest root is rewritten with both hashes; under [`Frozen::Yes`] nothing
/// is fetched and the lockfile is never written. A remote unit's Warnings and
/// Infos are dropped here; its Errors are kept, with the unit named in the
/// message of each one that points into a file of the unit. Single-file mode
/// has no manifest and loads no remote unit.
#[cfg(feature = "fetch")]
pub fn load_workspace_with_remotes(
    db: &mut RidlDatabase,
    entry: &Path,
    overlays: &[Overlay],
    access: RemoteAccess<'_>,
    running: Release,
) -> Result<LoadedWorkspace, LoadError> {
    load_inner(db, entry, overlays, Some(access), running)
}

/// The root's manifest and pin, read independently of members and compiler release.
pub struct RootRelease {
    pub manifest: Option<PathBuf>,
    pub text: Option<String>,
    pub pin: Option<ReleasePin>,
    pub diagnostics: Vec<Diagnostic>,
    pub sources: SourceMap,
}

/// Resolves an existing entry through on-disk root discovery and reads only its manifest.
/// An optional overlay substitutes the root text; it never changes root discovery.
pub fn read_root_release(
    entry: &Path,
    manifest_overlay: Option<&Overlay>,
) -> io::Result<RootRelease> {
    read_release_manifest(root_manifest(entry)?, manifest_overlay)
}

fn root_manifest(entry: &Path) -> io::Result<Option<PathBuf>> {
    let metadata = fs::metadata(entry).map_err(|e| cannot_read(entry, e))?;
    let dir = if metadata.is_dir() {
        entry
    } else {
        entry.parent().unwrap_or(entry)
    };
    Ok(find_root(dir).map(|root| root.join("ridl.toml")))
}

fn read_release_manifest(
    manifest: Option<PathBuf>,
    manifest_overlay: Option<&Overlay>,
) -> io::Result<RootRelease> {
    let mut result = RootRelease {
        manifest: None,
        text: None,
        pin: None,
        diagnostics: Vec::new(),
        sources: SourceMap::new(),
    };
    let Some(manifest) = manifest else {
        return Ok(result);
    };
    let text = match manifest_overlay {
        Some(overlay) if overlay_key(&overlay.path) == overlay_key(&manifest) => {
            overlay.text.clone()
        }
        _ => fs::read_to_string(&manifest).map_err(|e| cannot_read(&manifest, e))?,
    };
    let file = result.sources.file_id(&path_string(&manifest), &text);
    if toml::from_str::<toml::Table>(&text).is_err() {
        result.diagnostics = parse_manifest(file, &text).1;
    } else {
        match parse_release_pin(file, &text) {
            Ok(pin) => result.pin = pin,
            Err(diagnostic) => result.diagnostics.push(diagnostic),
        }
    }
    result.manifest = Some(manifest);
    result.text = Some(text);
    Ok(result)
}

/// The load behind [`load_workspace_with`] and
/// [`load_workspace_with_remotes`]: `access` is `Some` only for the latter.
fn load_inner(
    db: &mut RidlDatabase,
    entry: &Path,
    overlays: &[Overlay],
    #[cfg(feature = "fetch")] access: Option<RemoteAccess<'_>>,
    running: Release,
) -> Result<LoadedWorkspace, LoadError> {
    if fs::metadata(entry).is_ok_and(|metadata| !metadata.is_file() && !metadata.is_dir()) {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("`{}` does not exist", entry.display()),
        )
        .into());
    }
    let manifest = root_manifest(entry).map_err(|error| {
        if matches!(
            error.kind(),
            io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
        ) && fs::metadata(entry).is_err()
        {
            io::Error::new(
                io::ErrorKind::NotFound,
                format!("`{}` does not exist", entry.display()),
            )
        } else {
            error
        }
    })?;
    let manifest_key = manifest.as_deref().and_then(overlay_key);
    let manifest_overlays: Vec<_> = overlays
        .iter()
        .filter(|overlay| manifest_key.is_some() && overlay_key(&overlay.path) == manifest_key)
        .collect();
    let root_release = read_release_manifest(manifest, manifest_overlays.first().copied())?;
    let mut loader = Loader::default();
    if let (Some(manifest), Some(text)) = (&root_release.manifest, &root_release.text) {
        let file = loader.sources.file_id(&path_string(manifest), text);
        if let Some(diagnostic) = check_release_pin(file, text, running) {
            return Ok(LoadedWorkspace {
                workspace: Workspace::new(&*db, Vec::new(), BTreeMap::new()),
                diagnostics: vec![diagnostic],
                sources: loader.sources,
                lints: LintScopes::default(),
                codegen_header: None,
                backends: BTreeMap::new(),
                unit_limits: BTreeMap::new(),
                report_scope: None,
                units: BTreeMap::new(),
                root_package: None,
                imports: BTreeMap::new(),
                remote_units: BTreeMap::new(),
                instance_lock: None,
                instance_lock_dir: PathBuf::new(),
            });
        }
    }
    if manifest_overlays.len() > 1 {
        return Err(LoadError::OverlayNotSource(
            manifest_overlays[1].path.clone(),
        ));
    }
    for overlay in overlays {
        if manifest_overlays
            .first()
            .is_some_and(|root| std::ptr::eq(*root, overlay))
        {
            continue;
        }
        // A `.rxdl` or `.rmdl` overlay is accepted so that the loader reports
        // it as RIDL-417, as it reports such a file on disk; it is not compiled.
        if unsupported_extension(&overlay.path).is_none()
            && !overlay
                .path
                .extension()
                .is_some_and(|ext| ext == "typl" || ext == "ridl" || ext == "rsdl")
        {
            return Err(LoadError::OverlayNotSource(overlay.path.clone()));
        }
        let key = overlay_key(&overlay.path).ok_or_else(|| LoadError::OverlayOutsideWorkspace {
            path: overlay.path.clone(),
            missing_directory: true,
        })?;
        loader.overlays.push((key, overlay.clone(), false));
    }

    if let Some(reason) = entry_refusal(entry) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, reason).into());
    }

    let root = root_release
        .manifest
        .as_ref()
        .and_then(|manifest| manifest.parent())
        .map(Path::to_path_buf);
    if root.is_none() {
        if fs::metadata(entry)
            .map_err(|e| cannot_read(entry, e))?
            .is_file()
        {
            loader.load_single_file(db, entry)?;
        } else {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("no `ridl.toml` found at or above `{}`", entry.display()),
            )
            .into());
        }
    }
    if let Some(root) = &root {
        loader.load_root(
            db,
            root,
            root_release.text.as_deref().expect("root text was read"),
        )?;
        #[cfg(feature = "fetch")]
        if let Some(access) = access {
            loader.load_remotes(db, root, access)?;
        }
    }

    if let Some((_, overlay, _)) = loader.overlays.iter().find(|(_, _, consumed)| !consumed) {
        return Err(LoadError::OverlayOutsideWorkspace {
            path: overlay.path.clone(),
            missing_directory: false,
        });
    }
    let report_scope = absolute(entry).and_then(|entry| {
        loader
            .member_dirs
            .iter()
            .find(|member| absolute(member).is_some_and(|member| entry.starts_with(member)))
            .cloned()
    });
    // The system is one per workspace, so its instance numbers live in one
    // file: beside the root manifest, or beside the bare source file.
    let instance_lock_dir = match &root {
        Some(root) => root.clone(),
        None => entry.parent().map(Path::to_path_buf).unwrap_or_default(),
    };
    let instance_lock = loader.read_instance_lock(&instance_lock_dir)?;
    let workspace = Workspace::new(&*db, loader.packages, loader.workspace_imports);
    let loaded_remotes = loader
        .remote_units
        .values()
        .map(|unit| unit.url.clone())
        .collect();
    salsa::Setter::to(workspace.set_loaded_remotes(db), loaded_remotes);
    Ok(LoadedWorkspace {
        workspace,
        diagnostics: loader.diagnostics,
        sources: loader.sources,
        lints: loader.lints,
        codegen_header: loader.codegen_header,
        backends: loader.backends,
        unit_limits: loader.unit_limits,
        report_scope,
        units: loader.units,
        root_package: loader.root_package,
        imports: loader.imports,
        remote_units: loader.remote_units,
        instance_lock,
        instance_lock_dir,
    })
}

/// Whether the MANI-013 walk enters the directory entry `entry`: it is a real
/// directory, not a symbolic link (following one could revisit the tree in a
/// cycle), and its name does not start with a dot. The loader's tree walk and
/// [`find_nested_manifest`] both decide with this function.
fn walk_enters(entry: &fs::DirEntry) -> io::Result<bool> {
    // `DirEntry::file_type` does not follow a link, so a symbolic link to a
    // directory is not `is_dir` here.
    Ok(entry.file_type()?.is_dir() && !entry.file_name().to_string_lossy().starts_with('.'))
}

/// Whether a directory entry name is one that macOS adds to a tar: an
/// AppleDouble file (`._x.typl`) or the `__MACOSX` directory. The tree walk
/// of a remote unit skips such an entry; a local tree is walked as it is.
fn is_appledouble(name: &str) -> bool {
    name.starts_with("._") || name == "__MACOSX"
}

/// The manifest that MANI-013 reports for the directory `subdirectory` of a
/// unit's tree: `subdirectory/ridl.toml`, when that is a file. The loader's
/// tree walk and [`find_nested_manifest`] both decide with this function.
fn nested_manifest_of(subdirectory: &Path) -> io::Result<Option<PathBuf>> {
    let manifest = subdirectory.join("ridl.toml");
    Ok(crate::fs_probe::is_file(&manifest)?.then_some(manifest))
}

/// The first `ridl.toml` found in a subdirectory of `dir`, searched the way
/// the loader searches a unit's tree for MANI-013, with the same
/// [`walk_enters`] and [`nested_manifest_of`] rules: a symbolic link and a
/// directory whose name starts with a dot are not entered, and the search
/// does not enter a directory that holds a manifest. The manifest in `dir`
/// itself is not looked at. Used by `ridl init` to refuse a package directory
/// that already holds a nested manifest.
pub fn find_nested_manifest(dir: &Path) -> io::Result<Option<PathBuf>> {
    let mut pending = vec![dir.to_path_buf()];
    while let Some(next) = pending.pop() {
        for entry in fs::read_dir(&next)? {
            let entry = entry?;
            if !walk_enters(&entry)? {
                continue;
            }
            let path = entry.path();
            if let Some(manifest) = nested_manifest_of(&path)? {
                return Ok(Some(manifest));
            }
            pending.push(path);
        }
    }
    Ok(None)
}

/// The directory [`load_workspace`] loads from for an entry at or below
/// `dir` (ADR-0002 §4). It starts at the nearest directory at or above `dir`
/// that contains a `ridl.toml`, as [`holds_manifest`] decides, so a manifest
/// that is present but cannot be inspected is the root and the load reports
/// why. When that manifest is a `[package]`, the walk continues upward:
///
/// - at the first `[workspace]` manifest it stops; that workspace is the root
///   when its `members` names the package directory, and the package is the
///   root otherwise;
/// - a `[package]` manifest above does not stop the walk;
/// - a manifest that cannot be read or parsed stops the walk and is the root,
///   so the loader reports why it failed;
/// - a directory that holds `.git` stops the walk after its own `ridl.toml`
///   is checked, and so does the filesystem root; the package is then the
///   root.
///
/// A relative `dir` gives a root in the same relative form, built with `..`
/// when the root is above the current directory. `None` means there is no
/// `ridl.toml` at or above `dir`, or that `dir` is relative and the current
/// directory cannot be read. The command line, the language server and the
/// MCP server all call this, so every entry point loads the same root.
pub fn find_root(dir: &Path) -> Option<PathBuf> {
    let package = nearest_manifest_dir(dir)?;
    if !matches!(
        read_manifest_kind(&package),
        Some(ManifestKind::Package { .. })
    ) {
        return Some(package);
    }
    let Some(absolute_package) = absolute(&package) else {
        return Some(package);
    };
    for (levels, parent) in absolute_package.ancestors().skip(1).enumerate() {
        if holds_manifest(parent) {
            match read_manifest_kind(parent) {
                None => return Some(up(&package, levels + 1)),
                Some(ManifestKind::Workspace { members }) => {
                    let listed = members
                        .iter()
                        .any(|member| normalize(&parent.join(member)) == absolute_package);
                    return Some(if listed {
                        up(&package, levels + 1)
                    } else {
                        package
                    });
                }
                Some(ManifestKind::Package { .. }) => {}
            }
        }
        if parent.join(".git").exists() {
            break;
        }
    }
    Some(package)
}

/// The nearest directory at or above `dir` that contains a `ridl.toml`, in
/// the path form [`search_ancestors`] gives.
fn nearest_manifest_dir(dir: &Path) -> Option<PathBuf> {
    search_ancestors(dir, |candidate| holds_manifest(candidate).then_some(()))
        .map(|((), found)| found)
}

/// Whether `dir` holds a `ridl.toml`. A `NotFound` error means it does not; a
/// manifest that is present but cannot be inspected — a symbolic link loop,
/// an unsearchable directory — gives any other error, and counts as present,
/// so that the walk stops there and the load reports why reading it failed
/// instead of passing the directory by (driftsys/ridl#845, driftsys/ridl#847).
/// An entry named `ridl.toml` that is not a file counts as absent, as it did
/// when this test was `is_file`.
fn holds_manifest(dir: &Path) -> bool {
    match fs::metadata(dir.join("ridl.toml")) {
        Ok(metadata) => metadata.is_file(),
        Err(error) => error.kind() != io::ErrorKind::NotFound,
    }
}

/// The first directory at or above `dir` for which `probe` gives a value,
/// with that value. `dir` is normalised lexically first, whether it is
/// absolute or relative, so `pkg/../other` is searched from `other` and
/// never probes `pkg` (driftsys/ridl#846). An absolute `dir` is searched
/// through the ancestors of that normalised path, and the directory returned
/// is absolute. A relative `dir` is searched through its absolute ancestors,
/// so the search passes the current directory, and the directory returned
/// keeps the relative form, with `.` for the current directory and `..`
/// above it. The empty path stands for the current directory. `None` means
/// no directory gives a value, or that `dir` is relative and the current
/// directory cannot be read.
fn search_ancestors<T>(
    dir: &Path,
    mut probe: impl FnMut(&Path) -> Option<T>,
) -> Option<(T, PathBuf)> {
    if dir.is_absolute() {
        return normalize(dir)
            .ancestors()
            .find_map(|candidate| Some((probe(candidate)?, candidate.to_path_buf())));
    }
    let relative = match normalize(dir) {
        path if path.as_os_str().is_empty() => PathBuf::from("."),
        path => path,
    };
    let absolute_dir = absolute(&relative)?;
    absolute_dir
        .ancestors()
        .enumerate()
        .find_map(|(levels, candidate)| Some((probe(candidate)?, up(&relative, levels))))
}

/// `error` with the path that failed added to its message.
fn cannot_read(path: &Path, error: io::Error) -> io::Error {
    io::Error::new(
        error.kind(),
        format!("cannot read `{}`: {error}", path.display()),
    )
}

/// The manifest kind of `dir/ridl.toml`, or `None` when the file cannot be
/// read as UTF-8 or does not parse as a manifest.
fn read_manifest_kind(dir: &Path) -> Option<ManifestKind> {
    let text = fs::read_to_string(dir.join("ridl.toml")).ok()?;
    parse_manifest(FileId::DETACHED, &text)
        .0
        .map(|manifest| manifest.kind)
}

/// `path` made absolute against the current directory and normalised
/// lexically; `None` when the current directory cannot be read.
fn absolute(path: &Path) -> Option<PathBuf> {
    if path.is_absolute() {
        Some(normalize(path))
    } else {
        Some(normalize(&std::env::current_dir().ok()?.join(path)))
    }
}

/// `path` with every `.` removed and every `..` applied to the component
/// before it, without reading the filesystem. A trailing `/` is dropped.
fn normalize(path: &Path) -> PathBuf {
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if matches!(
                    normalized.components().next_back(),
                    Some(Component::Normal(_))
                ) {
                    normalized.pop();
                } else if !normalized.has_root() {
                    normalized.push("..");
                }
            }
            other => normalized.push(other),
        }
    }
    normalized
}

/// The directory `levels` levels above `path`, in the path form of `path`:
/// a trailing name is removed, and `..` is added once no name is left to
/// remove. Removing the last name of a relative path yields `.`, not the
/// empty path [`Path::ancestors`] yields: the empty path joins like the
/// current directory, but `read_dir`, `is_dir` and `exists` fail on it, so
/// a caller that walks the root's files would read nothing.
fn up(path: &Path, levels: usize) -> PathBuf {
    let mut result = path.to_path_buf();
    for _ in 0..levels {
        match result.components().next_back() {
            Some(Component::Normal(_)) => {
                result.pop();
                if result.as_os_str().is_empty() {
                    result = PathBuf::from(".");
                }
            }
            Some(Component::RootDir | Component::Prefix(_)) => {}
            Some(Component::CurDir) | None => result = PathBuf::from(".."),
            Some(Component::ParentDir) => result.push(".."),
        }
    }
    result
}

/// One loaded file plus its `package` declarations (dotted name, source
/// range), as [`Loader::load_file`] returns them.
type LoadedFile = (InputFile, Vec<(String, TextRange)>);

/// The scope of one unit that every package in its directory tree shares.
#[derive(Clone, Copy)]
struct TreeScope<'a> {
    /// The directory that holds the unit's manifest.
    unit_dir: &'a Path,
    /// The manifest's `name`.
    unit: &'a str,
    /// The governing manifest's `[imports]`.
    imports: &'a BTreeMap<String, String>,
    /// The timing defaults that apply to the unit's packages.
    defaults: &'a TimingDefaults,
    /// The unit's `interfaces.lock`, read from the manifest directory.
    lock: &'a Option<PackageLock>,
    /// Where the unit's packages come from: a workspace member, or the URL
    /// of a remote unit.
    origin: &'a PackageOrigin,
}

/// The accumulating state of one [`load_workspace`] run.
#[derive(Default)]
struct Loader {
    /// The manifest root [`Loader::load_root`] was given, in the path form
    /// the files under it are recorded in. `<root>/vendor/` is the directory
    /// the walk reserves ([`VENDOR_DIR`]). Empty in single-file mode.
    root: PathBuf,
    /// The root manifest's `[package]` name, for `LoadedWorkspace::root_package`.
    root_package: Option<String>,
    /// Source package name to the unit that claimed it and that unit's
    /// manifest directory.
    claims: BTreeMap<String, (String, PathBuf)>,
    /// Source package name to the directory whose files were loaded as that
    /// package. A second directory of the same unit that gives the same name
    /// (`a.b/` and `a/b/`) is MANI-023 and is not loaded.
    package_dirs: BTreeMap<String, PathBuf>,
    overlays: Vec<(PathBuf, Overlay, bool)>,
    sources: SourceMap,
    diagnostics: Vec<Diagnostic>,
    packages: Vec<Package>,
    /// The workspace root's own `[imports]` (ADR-0002 §5 step 3). Stays empty
    /// in a standalone package load and in single-file mode.
    workspace_imports: BTreeMap<String, String>,
    /// The workspace root's `[defaults]` (ridl §9.1). A member's own
    /// `[defaults]` shadows it per key; a key the member leaves unset rides on
    /// the member's packages. Stays empty in a standalone package load and in
    /// single-file mode.
    workspace_defaults: TimingDefaults,
    /// The workspace root's effective lint levels: the registry defaults
    /// overlaid with the root `[lints]` (ADR-0002 §4).
    /// Each member's own table is overlaid on a clone. Stays at the defaults
    /// in a standalone package load and in single-file mode.
    workspace_lints: LintLevels,
    /// The effective lint levels by directory: one scope for the root, one per
    /// member directory, one for a standalone package, none in single-file mode
    /// (ADR-0024 decision 10). Each key is the directory in the path form the
    /// loader records for the files under it.
    lints: LintScopes,
    /// The workspace root's (or standalone package's) normalised header text.
    codegen_header: Option<String>,
    /// The workspace root's (or standalone package's) `[backend.<name>]` tables.
    backends: BTreeMap<String, BackendTable>,
    /// Unit name to its `[limits]` table, for [`LoadedWorkspace::unit_limits`].
    unit_limits: BTreeMap<String, UnitLimits>,
    /// Every member directory of a loaded workspace, in the path form of the
    /// files recorded under it. Empty outside workspace mode.
    member_dirs: Vec<PathBuf>,
    /// Unit name to manifest directory, for [`LoadedWorkspace::units`].
    units: BTreeMap<String, PathBuf>,
    /// Unit name to its manifest's file id and the range of the manifest's
    /// quoted `[package] name`, where a MANI-014 against the unit points.
    unit_name_spans: BTreeMap<String, (FileId, TextRange)>,
    /// The union of every `[package]` manifest's `[imports]` and the
    /// workspace root's, for [`LoadedWorkspace::imports`].
    imports: ImportUnion,
    /// The remote units whose tree was loaded, for
    /// [`LoadedWorkspace::remote_units`].
    remote_units: BTreeMap<String, MaterializedUnit>,
}

impl Loader {
    /// Loads from a directory known to contain a `ridl.toml`, in whichever
    /// mode its manifest declares.
    fn load_root(&mut self, db: &mut RidlDatabase, root: &Path, text: &str) -> io::Result<()> {
        self.root = root.to_path_buf();
        let manifest_path = root.join("ridl.toml");
        let file_id = self.sources.file_id(&path_string(&manifest_path), text);
        let (manifest, diags) = parse_manifest(file_id, text);
        self.diagnostics.extend(diags);
        let Some(Manifest {
            kind,
            imports,
            defaults,
            lints,
            limits,
            codegen_header_file,
            backends,
            backend_span: _,
        }) = manifest
        else {
            return Ok(());
        };
        self.backends = backends;
        if let Some((relative, range)) = codegen_header_file {
            let path = root.join(&relative);
            match fs::read_to_string(&path) {
                Ok(header) => match header_control_character(&header) {
                    None => self.codegen_header = normalise_header(&header),
                    Some(c) => self.diagnostics.push(error(
                        DiagCode::MANI_011,
                        file_id,
                        byte_range(range.start, range.end),
                        format!(
                            "`[codegen] header-file` contains a control character \
                             (U+{:04X}): `{}`",
                            u32::from(c),
                            path.display()
                        ),
                    )),
                },
                Err(e) => self.diagnostics.push(error(
                    DiagCode::MANI_011,
                    file_id,
                    byte_range(range.start, range.end),
                    format!(
                        "`[codegen] header-file` cannot be read: `{}`: {e}",
                        path.display()
                    ),
                )),
            }
        }
        // The root directory's scope: the registry defaults overlaid with the
        // root `[lints]`. In workspace mode it is also the base every member
        // overlays its own table on (ADR-0002 §4).
        let mut root_lints = LintLevels::default();
        root_lints.overlay(&lints);
        self.lints.insert(root.to_path_buf(), root_lints.clone());
        match kind {
            ManifestKind::Package {
                name, name_span, ..
            } => {
                // A standalone package: the manifest's `[imports]` and
                // `[defaults]` ride on its packages; the workspace maps
                // stay empty.
                self.root_package = Some(name.clone());
                self.units.insert(name.clone(), root.to_path_buf());
                if !limits.is_empty() {
                    self.unit_limits.insert(
                        name.clone(),
                        UnitLimits {
                            manifest: file_id,
                            limits,
                        },
                    );
                }
                self.unit_name_spans.insert(
                    name.clone(),
                    (file_id, byte_range(name_span.start, name_span.end)),
                );
                self.record_imports(&imports);
                let lock = self.read_lock(root)?;
                let scope = TreeScope {
                    unit_dir: root,
                    unit: &name,
                    imports: &imports,
                    defaults: &defaults,
                    lock: &lock,
                    origin: &PackageOrigin::WorkspaceMember,
                };
                self.load_package_tree(db, root, &name, &scope)?;
            }
            ManifestKind::Workspace { members } => {
                // ADR-0002 §5 step 3: the workspace root's `[imports]` and
                // `[defaults]` are the shared defaults. Member maps are
                // never merged into them.
                self.record_imports(&imports);
                self.workspace_imports = imports;
                self.workspace_defaults = defaults;
                self.workspace_lints = root_lints;
                let vendor = normalize(&root.join(VENDOR_DIR));
                for member in &members {
                    // A member listed twice in `[workspace] members` is
                    // loaded once: its later listings are skipped before
                    // its manifest is read, with no diagnostic. Two
                    // spellings of one directory (`a`, `b/../a`) are one
                    // listing: the paths are compared lexically normalized.
                    let member_dir = root.join(member);
                    let normalized = normalize(&member_dir);
                    if self
                        .member_dirs
                        .iter()
                        .any(|dir| normalize(dir) == normalized)
                    {
                        continue;
                    }
                    // `vendor/` at the workspace root is reserved for the
                    // remote units `ridl vendor` writes: a member there, or
                    // under it, is MANI-017 on its entry and is not loaded.
                    if normalized.starts_with(&vendor) {
                        self.diagnostics.push(error(
                            DiagCode::MANI_017,
                            file_id,
                            member_entry_range(text, member),
                            format!(
                                "workspace member `{member}` is `vendor` or a path under it; `vendor/` at the manifest root holds the remote units `ridl vendor` writes and is never a member"
                            ),
                        ));
                        continue;
                    }
                    self.member_dirs.push(member_dir);
                    self.load_member(db, root, member, file_id, text)?;
                }
            }
        }
        Ok(())
    }

    /// Loads one workspace member directory: its manifest, then its package
    /// tree. A member manifest that declares `[workspace]` is a nested
    /// workspace — MANI-004 — and loads nothing.
    fn load_member(
        &mut self,
        db: &mut RidlDatabase,
        workspace_root: &Path,
        member: &str,
        workspace_file: FileId,
        workspace_text: &str,
    ) -> io::Result<()> {
        let manifest_path = workspace_root.join(member).join("ridl.toml");
        let is_file = match fs::metadata(&manifest_path) {
            Ok(metadata) => metadata.is_file(),
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
                ) =>
            {
                false
            }
            Err(error) => return Err(cannot_read(&manifest_path, error)),
        };
        if !is_file {
            // A missing or non-file member manifest produces MANI-008.
            self.diagnostics.push(error(
                DiagCode::MANI_008,
                workspace_file,
                member_entry_range(workspace_text, member),
                format!("workspace member `{member}` has no `ridl.toml`"),
            ));
            return Ok(());
        }
        let text =
            fs::read_to_string(&manifest_path).map_err(|e| cannot_read(&manifest_path, e))?;
        let file_id = self.sources.file_id(&path_string(&manifest_path), &text);
        let (manifest, diags) = parse_manifest(file_id, &text);
        self.diagnostics
            .extend(diags.into_iter().filter(|d| !is_release_refusal(d)));
        if let Some(pin) = pin_value(&text) {
            self.diagnostics.push(crate::release::pin_diagnostic(DiagCode::MANI_027, file_id, pin.span,
                "`ridl-version` in a member manifest is ignored; only the workspace root pins the release".to_string()));
        }
        let Some(Manifest {
            kind,
            imports,
            defaults,
            lints,
            limits,
            codegen_header_file,
            backends: _,
            backend_span,
        }) = manifest
        else {
            return Ok(());
        };
        if let Some(range) = backend_span {
            self.diagnostics.push(error(
                DiagCode::MANI_016,
                file_id,
                byte_range(range.start, range.end),
                format!(
                    "a `backend` key or `[backend.<name>]` table is set in workspace member `{member}`; set it in the workspace root's `ridl.toml`"
                ),
            ));
        }
        if let Some((_, range)) = codegen_header_file {
            self.diagnostics.push(error(
                DiagCode::MANI_012,
                file_id,
                byte_range(range.start, range.end),
                format!(
                    "`[codegen] header-file` is set in workspace member `{member}`; set it in the workspace root's `ridl.toml`"
                ),
            ));
        }
        // The member directory's scope: the root levels overlaid with the
        // member's own `[lints]` (ADR-0002 §4). The key
        // is the member directory in the same path form as the file paths
        // recorded under it, so `for_path` finds them by prefix.
        let mut member_lints = self.workspace_lints.clone();
        member_lints.overlay(&lints);
        self.lints.insert(workspace_root.join(member), member_lints);
        match kind {
            ManifestKind::Workspace { .. } => {
                self.diagnostics.push(error(
                    DiagCode::MANI_004,
                    file_id,
                    workspace_section_range(&text),
                    format!(
                        "workspace member `{member}` declares `[workspace]`; nested workspaces are forbidden"
                    ),
                ));
            }
            ManifestKind::Package {
                name, name_span, ..
            } => {
                // ADR-0002 §5 step 2: the member's `[imports]` ride on the
                // member's packages only — never merged into the workspace
                // map, never visible to a sibling member. Its
                // `[defaults]` shadow the workspace defaults per key (ridl §9.1);
                // a key the member leaves unset takes the workspace value.
                let member_defaults = defaults.or(&self.workspace_defaults);
                let member_dir = workspace_root.join(member);
                // Two members with one `[package] name` are two units that
                // claim the same source package: MANI-014 on the second
                // manifest in load order, whose tree is not loaded, so the
                // first unit keeps its directory in `units`. A member listed
                // twice never reaches this point twice: the `members` loop
                // skips its later listings, so `first_dir` is always another
                // directory.
                let name_range = byte_range(name_span.start, name_span.end);
                // The member's pins join the union whether or not its tree
                // loads below: the union is a property of the manifests.
                self.record_imports(&imports);
                if let Some(first_dir) = self.units.get(&name) {
                    let first_dir = first_dir.clone();
                    self.diagnostics.push(error(
                        DiagCode::MANI_014,
                        file_id,
                        name_range,
                        format!(
                            "source package `{name}` is already declared by the unit in `{}`; the unit in `{}` declares it too. A source package belongs to one unit",
                            first_dir.display(),
                            member_dir.display()
                        ),
                    ));
                    return Ok(());
                }
                self.units.insert(name.clone(), member_dir.clone());
                if !limits.is_empty() {
                    self.unit_limits.insert(
                        name.clone(),
                        UnitLimits {
                            manifest: file_id,
                            limits,
                        },
                    );
                }
                self.unit_name_spans
                    .insert(name.clone(), (file_id, name_range));
                let lock = self.read_lock(&member_dir)?;
                let scope = TreeScope {
                    unit_dir: &member_dir,
                    unit: &name,
                    imports: &imports,
                    defaults: &member_defaults,
                    lock: &lock,
                    origin: &PackageOrigin::WorkspaceMember,
                };
                self.load_package_tree(db, &member_dir, &name, &scope)?;
            }
        }
        Ok(())
    }

    /// Loads the package rooted at `dir` under the package name `name` and the
    /// unit name `unit` (the manifest's `name`, whose directory is
    /// `unit_dir`), then every subdirectory as its own package named by its
    /// path — the package↔directory law's "the name mirrors the directory
    /// path relative to the manifest root" (ADR-0002 §1). `unit`, `unit_dir`,
    /// `imports`, `defaults`, `lock` and `origin` come from `scope`, which is
    /// the same for every package of the tree. Every package in the tree
    /// carries `imports`, the governing manifest's `[imports]`.
    /// Directories are visited in name order; hidden directories and
    /// symlinked directories (following them could revisit the tree in a
    /// cycle) are skipped, and a directory with its own `ridl.toml` is
    /// MANI-013 and is not entered. A source package that another unit's
    /// directory already claims is MANI-014 and is not loaded. Every package
    /// of the tree carries `lock`, the unit's `interfaces.lock` read from the
    /// manifest directory; a lock in any other directory is not read and is
    /// RIDL-416. A `.rxdl` or `.rmdl` file, on disk or as an overlay, is not
    /// compiled and is RIDL-417, once per file, in path order. A member
    /// listed twice in `[workspace] members` reaches this function once: the
    /// `members` loop skips its later listings. Two
    /// directories of one unit that give one package name (`a.b/` and
    /// `a/b/`) are not MANI-014: they are MANI-023, and the directory reached
    /// second in walk order is not loaded.
    fn load_package_tree(
        &mut self,
        db: &mut RidlDatabase,
        dir: &Path,
        name: &str,
        scope: &TreeScope<'_>,
    ) -> io::Result<()> {
        let TreeScope {
            unit_dir,
            unit,
            imports,
            defaults,
            lock,
            origin,
        } = *scope;
        let mut source_files = Vec::new();
        let mut unsupported_files = Vec::new();
        let mut subdirs = Vec::new();
        let named = |e: io::Error| {
            io::Error::new(e.kind(), format!("cannot read `{}`: {e}", dir.display()))
        };
        for entry in fs::read_dir(dir).map_err(named)? {
            let entry = entry.map_err(named)?;
            let path = entry.path();
            if matches!(origin, PackageOrigin::Remote { .. })
                && is_appledouble(&entry.file_name().to_string_lossy())
            {
                continue;
            }
            if crate::fs_probe::is_dir(&path).map_err(|e| cannot_read(&path, e))? {
                if walk_enters(&entry).map_err(named)? {
                    subdirs.push(path);
                }
            } else if path
                .extension()
                .is_some_and(|ext| ext == "typl" || ext == "ridl" || ext == "rsdl")
            {
                source_files.push(path);
            } else if unsupported_extension(&path).is_some() {
                unsupported_files.push(path);
            }
        }
        if !self.overlays.is_empty() {
            let directory_key = dir.canonicalize()?;
            for (key, _, _) in &self.overlays {
                let files = if unsupported_extension(key).is_some() {
                    &mut unsupported_files
                } else {
                    &mut source_files
                };
                if key.parent() == Some(directory_key.as_path())
                    && !files.iter().any(|p| overlay_key(p).as_ref() == Some(key))
                {
                    let added = dir.join(key.file_name().expect("overlay keys have a file name"));
                    if !files.contains(&added) {
                        files.push(added);
                    }
                }
            }
        }
        source_files.sort();
        unsupported_files.sort();
        for path in &unsupported_files {
            self.report_unsupported_file(path);
        }
        subdirs.sort();

        let mut claimed_elsewhere = false;
        if !source_files.is_empty() {
            match self.claims.get(name) {
                // The directory comparison keeps a same-unit collision out of
                // MANI-014: two directories of one unit that give one package
                // name (`a.b/` and `a/b/`) are MANI-023, below.
                Some((first, first_dir)) if normalize(first_dir) != normalize(unit_dir) => {
                    claimed_elsewhere = true;
                    // Every unit whose tree is loaded has its entry,
                    // inserted beside its entry in `units`.
                    let (file, name_range) = self.unit_name_spans[unit];
                    self.diagnostics.push(error(
                        DiagCode::MANI_014,
                        file,
                        name_range,
                        format!(
                            "source package `{name}` is already declared by unit `{first}` (`{}`); unit `{unit}` declares it too, in `{}`. A source package belongs to one unit",
                            first_dir.display(),
                            unit_dir.display()
                        ),
                    ));
                }
                _ => {
                    self.claims
                        .insert(name.to_string(), (unit.to_string(), unit_dir.to_path_buf()));
                    if let Some(first_dir) = self.package_dirs.get(name) {
                        claimed_elsewhere = true;
                        let (file, name_range) = self.unit_name_spans[unit];
                        self.diagnostics.push(error(
                            DiagCode::MANI_023,
                            file,
                            name_range,
                            format!(
                                "the directories `{}` and `{}` of unit `{unit}` both give the package name `{name}`; the second is not loaded. Rename one of the directories",
                                first_dir.display(),
                                dir.display()
                            ),
                        ));
                    } else {
                        self.package_dirs
                            .insert(name.to_string(), dir.to_path_buf());
                    }
                }
            }
        }
        if !source_files.is_empty() && !claimed_elsewhere {
            let mut files = Vec::new();
            for path in &source_files {
                if let Some((input, _)) = self.load_file(db, path, Some(name))? {
                    files.push(input);
                }
            }
            self.packages.push(Package::new(
                &*db,
                name.to_string(),
                unit.to_string(),
                files,
                origin.clone(),
                imports.clone(),
                defaults.clone(),
                lock.clone(),
            ));
        }

        for subdir in subdirs {
            let Some(dir_name) = subdir.file_name().map(|n| n.to_string_lossy().into_owned())
            else {
                continue;
            };
            // `<root>/vendor/` is reserved for the remote units `ridl vendor`
            // writes and is never a source tree of this unit. The walk
            // reaches it only in standalone mode: a workspace walks its
            // members, never its root.
            if normalize(&subdir) == normalize(&self.root.join(VENDOR_DIR)) {
                self.report_vendor_sources(&subdir, unit)?;
                continue;
            }
            // A remote unit's own `<unit root>/vendor/` holds the copies it
            // vendored for its own build. The consumer supplies every
            // dependency itself (flat, explicit imports), so those copies
            // are not loaded and draw no diagnostic.
            if matches!(origin, PackageOrigin::Remote { .. })
                && normalize(&subdir) == normalize(&unit_dir.join(VENDOR_DIR))
            {
                continue;
            }
            if let Some(nested_manifest) = nested_manifest_of(&subdir)
                .map_err(|e| cannot_read(&subdir.join("ridl.toml"), e))?
            {
                let nested_text = fs::read_to_string(&nested_manifest)
                    .map_err(|e| cannot_read(&nested_manifest, e))?;
                let nested_id = self
                    .sources
                    .file_id(&path_string(&nested_manifest), &nested_text);
                self.diagnostics.push(error(
                    DiagCode::MANI_013,
                    nested_id,
                    byte_range(0, 0),
                    format!(
                        "`{}` is a `ridl.toml` inside the tree of unit `{unit}`; a unit holds one manifest. Move the directory beside the unit, or delete the manifest",
                        nested_manifest.display()
                    ),
                ));
                continue;
            }
            let ignored = subdir.join(interface_lock::FILE_NAME);
            if ignored.is_file() {
                let ignored_text = fs::read_to_string(&ignored).unwrap_or_default();
                let ignored_id = self.sources.file_id(&path_string(&ignored), &ignored_text);
                self.diagnostics.push(warning(
                    DiagCode::RIDL_416,
                    ignored_id,
                    byte_range(0, 0),
                    format!(
                        "`{}` is an `interfaces.lock` inside the tree of unit `{unit}`; only the `interfaces.lock` beside the unit's `ridl.toml` is read, so this file is ignored",
                        ignored.display()
                    ),
                ));
            }
            self.load_package_tree(db, &subdir, &format!("{name}.{dir_name}"), scope)?;
        }
        Ok(())
    }

    /// Reports MANI-018 on every `.typl`, `.ridl` and `.rsdl` file under the
    /// root's `vendor/` that the walk does not load, in path order. A
    /// directory `vendor/<key>/` named by a key of the consumer's `[imports]`
    /// union holds a remote unit: it is not entered, so nothing in it is
    /// reported or interned here. Hidden directories and symbolic links are
    /// not entered, as in [`Loader::load_package_tree`]. The span is the
    /// empty range of the file, interned with no text, as RIDL-417 is.
    fn report_vendor_sources(&mut self, vendor: &Path, unit: &str) -> io::Result<()> {
        let keys: BTreeSet<&str> = self
            .imports
            .values()
            .flatten()
            .map(String::as_str)
            .collect();
        let mut pending = Vec::new();
        for entry in fs::read_dir(vendor).map_err(|e| cannot_read(vendor, e))? {
            let entry = entry.map_err(|e| cannot_read(vendor, e))?;
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if path.is_dir() && keys.contains(name.as_str()) {
                continue;
            }
            pending.push((entry, path));
        }
        let mut files = Vec::new();
        while let Some((entry, path)) = pending.pop() {
            let is_symlink = entry
                .file_type()
                .map_err(|e| cannot_read(&path, e))?
                .is_symlink();
            if path.is_dir() {
                let hidden = entry.file_name().to_string_lossy().starts_with('.');
                if is_symlink || hidden {
                    continue;
                }
                for child in fs::read_dir(&path).map_err(|e| cannot_read(&path, e))? {
                    let child = child.map_err(|e| cannot_read(&path, e))?;
                    let child_path = child.path();
                    pending.push((child, child_path));
                }
            } else if path
                .extension()
                .is_some_and(|ext| ext == "typl" || ext == "ridl" || ext == "rsdl")
            {
                files.push(path);
            }
        }
        files.sort();
        for path in files {
            let file_id = self.sources.file_id(&path_string(&path), "");
            self.diagnostics.push(warning(
                DiagCode::MANI_018,
                file_id,
                byte_range(0, 0),
                format!(
                    "`{}` is under the manifest root's `vendor/`, which holds the remote units `ridl vendor` writes; it is not loaded as a source of unit `{unit}`",
                    path.display()
                ),
            ));
        }
        Ok(())
    }

    /// Adds `imports` to the union: each URL gains the key that names it.
    fn record_imports(&mut self, imports: &BTreeMap<String, String>) {
        for (key, url) in imports {
            self.imports
                .entry(url.clone())
                .or_default()
                .insert(key.clone());
        }
    }

    /// Materializes every URL of the union through [`materialize_imports`]
    /// against `ridl.lock` at `root`, rewrites the lockfile when the run is
    /// not frozen and drew no error, and loads each unit found. A union with
    /// no URL reads and writes nothing.
    #[cfg(feature = "fetch")]
    fn load_remotes(
        &mut self,
        db: &mut RidlDatabase,
        root: &Path,
        access: RemoteAccess<'_>,
    ) -> io::Result<()> {
        if self.imports.is_empty() {
            return Ok(());
        }
        let lock_path = root.join("ridl.lock");
        let (lock, diagnostics) = read_lockfile(&lock_path);
        self.diagnostics.extend(diagnostics);
        let vendor = match access.vendor {
            VendorRead::Read => Some(root.join(VENDOR_DIR)),
            VendorRead::Skip => None,
        };
        let (units, regenerated, diagnostics) = materialize_imports(
            &self.imports,
            lock.as_ref(),
            access.cache,
            access.frozen,
            vendor.as_deref(),
        );
        let had_error = diagnostics.iter().any(|d| d.severity == Severity::Error);
        self.diagnostics.extend(diagnostics);
        // A frozen run never regenerates the lockfile (ADR-0002 §7); a failed
        // run must not overwrite the pins it could not verify.
        if access.frozen == Frozen::No
            && !had_error
            && let Err(err) = write_lockfile(&lock_path, &regenerated)
        {
            self.diagnostics.push(Diagnostic {
                severity: Severity::Warning,
                ..detached(
                    DiagCode::NONE,
                    format!("cannot write `{}`: {err}", lock_path.display()),
                )
            });
        }
        let union = self.imports.clone();
        for unit in units {
            self.load_remote_unit(db, &unit, &union)?;
        }
        Ok(())
    }

    /// Loads one materialized remote unit: its tree is read as
    /// [`Self::read_remote_unit`] says, then every Warning and Info the read
    /// drew is dropped — a remote unit is a read-only dependency, so its
    /// Warnings are not the consumer's to fix — and every Error that points
    /// into a file of the unit is
    /// prefixed with the unit name, so a reader sees which unit the file
    /// path belongs to. A detached Error already names the URL and is kept
    /// as it is. Before the unit's name is known, the first key that names
    /// its URL stands for it.
    #[cfg(feature = "fetch")]
    fn load_remote_unit(
        &mut self,
        db: &mut RidlDatabase,
        unit: &MaterializedUnit,
        union: &ImportUnion,
    ) -> io::Result<()> {
        let keys = &union[&unit.url];
        let start = self.diagnostics.len();
        let name = self.read_remote_unit(db, unit, keys, union)?;
        let label = name
            .as_deref()
            .or_else(|| keys.first().map(String::as_str))
            .unwrap_or_default();
        let tail: Vec<Diagnostic> = self.diagnostics.drain(start..).collect();
        self.diagnostics.extend(
            tail.into_iter()
                .filter(|d| d.severity == Severity::Error)
                .map(|mut d| {
                    if d.primary.file != FileId::DETACHED {
                        d.message = format!("remote unit `{label}`: {}", d.message);
                    }
                    d
                }),
        );
        Ok(())
    }

    /// Reads one materialized remote unit: its top-level `ridl.toml` must be
    /// a `[package]` manifest whose `name` is one of the `keys` that name its
    /// URL (MANI-105, detached), every key of its `[imports]` must be a key
    /// of the consumer's union (MANI-106, detached), and its tree then loads
    /// as [`Self::load_package_tree`] loads a member's, with the consumer's
    /// URL for each key it imports (the consumer lists every remote unit the
    /// build needs, so the consumer's pin wins), its own `[defaults]`, and
    /// its own
    /// `interfaces.lock`. The ordinary rules apply unchanged: MANI-014 when
    /// a consumer unit or an earlier remote unit already claims a package,
    /// and the tree is then not loaded. The unit's `[limits]` table is stored
    /// in `unit_limits`, so the consumer records the owner's limits. No lint
    /// scope is recorded for the unit's directory. Returns the unit's name once the manifest gave one.
    #[cfg(feature = "fetch")]
    fn read_remote_unit(
        &mut self,
        db: &mut RidlDatabase,
        unit: &MaterializedUnit,
        keys: &BTreeSet<String>,
        union: &ImportUnion,
    ) -> io::Result<Option<String>> {
        let manifest_path = unit.dir.join("ridl.toml");
        if !crate::fs_probe::is_file(&manifest_path).map_err(|e| cannot_read(&manifest_path, e))? {
            self.diagnostics.push(detached(
                DiagCode::MANI_105,
                format!(
                    "the remote unit at `{}` has no `ridl.toml` at the top level of its tree (`{}`)",
                    unit.url,
                    unit.dir.display()
                ),
            ));
            return Ok(None);
        }
        let text =
            fs::read_to_string(&manifest_path).map_err(|e| cannot_read(&manifest_path, e))?;
        let file_id = self.sources.file_id(&path_string(&manifest_path), &text);
        let (manifest, diags) = parse_manifest(file_id, &text);
        self.diagnostics
            .extend(diags.into_iter().filter(|d| !is_release_refusal(d)));
        let Some(manifest) = manifest else {
            return Ok(None);
        };
        let (name, name_span) = match manifest.kind {
            ManifestKind::Workspace { .. } => {
                self.diagnostics.push(detached(
                    DiagCode::MANI_105,
                    format!(
                        "the remote unit at `{}` is a `[workspace]` manifest (`{}`); a remote unit is one `[package]` manifest and its tree",
                        unit.url,
                        manifest_path.display()
                    ),
                ));
                return Ok(None);
            }
            ManifestKind::Package {
                name, name_span, ..
            } => (name, name_span),
        };
        // Every key that names the URL but is not the unit's name binds
        // nothing; the unit still loads under its own name when some key
        // equals it.
        for key in keys {
            if *key != name {
                self.diagnostics.push(detached(
                    DiagCode::MANI_105,
                    format!(
                        "the `[imports]` key `{key}` names `{}`, whose `[package] name` is `{name}` (`{}`); the key must equal the name",
                        unit.url,
                        manifest_path.display()
                    ),
                ));
            }
        }
        if !keys.contains(&name) {
            return Ok(Some(name));
        }
        let covered: BTreeSet<&String> = union.values().flatten().collect();
        for (key, remote_url) in &manifest.imports {
            if !covered.contains(key) {
                self.diagnostics.push(detached(
                    DiagCode::MANI_106,
                    format!(
                        "remote unit `{name}` imports `{key}` (`{remote_url}`), which the consumer's `[imports]` does not name; add `{key}` to the consumer's `[imports]`"
                    ),
                ));
            }
        }
        // The consumer's URL for each key the unit imports. A key the
        // consumer does not name was MANI-106 above and resolves nowhere.
        let imports: BTreeMap<String, String> = manifest
            .imports
            .keys()
            .filter_map(|key| {
                union
                    .iter()
                    .find(|(_, keys)| keys.contains(key))
                    .map(|(url, _)| (key.clone(), url.clone()))
            })
            .collect();
        let name_range = byte_range(name_span.start, name_span.end);
        let first_dir = self
            .units
            .get(&name)
            .cloned()
            .or_else(|| self.remote_units.get(&name).map(|unit| unit.dir.clone()));
        if let Some(first_dir) = first_dir {
            self.diagnostics.push(error(
                DiagCode::MANI_014,
                file_id,
                name_range,
                format!(
                    "source package `{name}` is already declared by the unit in `{}`; the remote unit at `{}` declares it too. A source package belongs to one unit",
                    first_dir.display(),
                    unit.url
                ),
            ));
            return Ok(Some(name));
        }
        self.unit_name_spans
            .insert(name.clone(), (file_id, name_range));
        let lock = self.read_lock(&unit.dir)?;
        let origin = PackageOrigin::Remote {
            url: unit.url.clone(),
        };
        let scope = TreeScope {
            unit_dir: &unit.dir,
            unit: &name,
            imports: &imports,
            defaults: &manifest.defaults,
            lock: &lock,
            origin: &origin,
        };
        self.load_package_tree(db, &unit.dir, &name, &scope)?;
        if !manifest.limits.is_empty() {
            self.unit_limits.insert(
                name.clone(),
                UnitLimits {
                    manifest: file_id,
                    limits: manifest.limits.clone(),
                },
            );
        }
        self.remote_units.insert(name.clone(), unit.clone());
        Ok(Some(name))
    }

    /// Loads one bare source file as a synthetic package named from its
    /// declared package — single-file mode, exempt from TYPL-002 (TYPL-001
    /// still applies). With no usable declaration the file stem names the
    /// package; the parser's FORM-104 for the missing declaration lives on
    /// `parse_file(..).errors()`, like every parse error — loader diagnostics
    /// carry only the manifest and law findings. A bare `.rxdl` or `.rmdl`
    /// file is an [`io::ErrorKind::InvalidInput`] error that names the
    /// extension, whether or not an overlay replaces its text: nothing in it
    /// can be compiled, and a warning would let a command report success over
    /// an empty build.
    fn load_single_file(&mut self, db: &mut RidlDatabase, path: &Path) -> io::Result<()> {
        if let Some(extension) = unsupported_extension(path) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!(
                    "`{}` is not compiled: `.{extension}` is not a supported source file extension (the {extension} profile has no implementation)",
                    path.display()
                ),
            ));
        }
        let Some((input, decls)) = self.load_file(db, path, None)? else {
            // A non-UTF8 file: the diagnostic is recorded, nothing loads.
            return Ok(());
        };
        // A manifest checks its package name (MANI-006); a bare file has no
        // manifest, and its `package` is deliberately not held to the shape
        // rule. Only the device-name clause is checked, because the catalog
        // file name starts with the package name and Windows opens a device
        // for `con.anything`. Windows ignores case, so the segment is
        // lowercased first.
        if let Some((declared, range)) = decls.first()
            && !declared.is_empty()
            && ridl_ir::artifact::is_reserved_device_name(
                &declared
                    .split('.')
                    .next()
                    .unwrap_or(declared)
                    .to_ascii_lowercase(),
            )
        {
            let file_id = self.sources.file_id(input.path(&*db), "");
            self.diagnostics.push(error(
                DiagCode::MANI_006,
                file_id,
                *range,
                format!(
                    "invalid package name `{declared}`; the first segment is a Windows device name (`con`, `prn`, `aux`, `nul`, `com1` to `com9`, `lpt1` to `lpt9`), which would make the catalog file name reserved on Windows"
                ),
            ));
        }
        let name = decls
            .first()
            .map(|(name, _)| name.clone())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| {
                path.file_stem()
                    .map(|stem| stem.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "package".to_string())
            });
        // The file's directory is the package directory, so the lock is read
        // there too (plan decision PD-8).
        let lock = match path.parent() {
            Some(dir) => self.read_lock(dir)?,
            None => None,
        };
        self.packages.push(Package::new(
            &*db,
            name.clone(),
            name.clone(),
            vec![input],
            PackageOrigin::WorkspaceMember,
            BTreeMap::new(),
            TimingDefaults::default(),
            lock,
        ));
        if let Some(dir) = path.parent() {
            self.units.insert(name, dir.to_path_buf());
        }
        Ok(())
    }

    /// Reports the `.rxdl` or `.rmdl` file at `path` as RIDL-417 on the file
    /// itself, at the empty range 0..0, consuming any overlay keyed to it.
    /// The file is not compiled. The span is interned with the overlay's text
    /// when an overlay replaces the file, and with no text otherwise: an
    /// empty range needs none, so the file on disk is not read.
    fn report_unsupported_file(&mut self, path: &Path) {
        let text = self.take_overlay(path).unwrap_or_default();
        let file_id = self.sources.file_id(&path_string(path), &text);
        let extension = unsupported_extension(path).expect("only unsupported files are reported");
        self.diagnostics.push(warning(
            DiagCode::RIDL_417,
            file_id,
            byte_range(0, 0),
            format!(
                "`{}` is a `.{extension}` file; the {extension} profile is not supported yet, so this file is not compiled",
                path.display()
            ),
        ));
    }

    /// Reads `dir/interfaces.lock` for the unit whose manifest directory is
    /// `dir`, or for the directory of a bare source file (lock design §2). An
    /// absent file is `None`. A malformed file — one that is
    /// not valid UTF-8 included — is RIDL-410 on the offending line of the
    /// lock file itself, through this loader's source map, at the empty range
    /// 0..0 when there is no line to point at (plan decision PD-3); the
    /// package then carries no lock. Any other I/O failure is the error.
    fn read_lock(&mut self, dir: &Path) -> io::Result<Option<PackageLock>> {
        let path = path_string(&dir.join(interface_lock::FILE_NAME));
        let text = match interface_lock::read(dir) {
            Ok(Some(text)) => text,
            Ok(None) => return Ok(None),
            Err(err) if err.kind() == io::ErrorKind::InvalidData => {
                let file_id = self.sources.file_id(&path, "");
                self.diagnostics.push(error(
                    DiagCode::RIDL_410,
                    file_id,
                    byte_range(0, 0),
                    malformed_lock_message(
                        interface_lock::FILE_NAME,
                        "the file is not valid UTF-8",
                    ),
                ));
                return Ok(None);
            }
            Err(err) => return Err(err),
        };
        match interface_lock::parse(&text) {
            Ok(lock) => Ok(Some(PackageLock { path, text, lock })),
            Err(malformed) => {
                let file_id = self.sources.file_id(&path, &text);
                self.diagnostics.push(error(
                    DiagCode::RIDL_410,
                    file_id,
                    malformed.range,
                    malformed_lock_message(interface_lock::FILE_NAME, &malformed.message),
                ));
                Ok(None)
            }
        }
    }

    /// Reads `dir/instances.lock`, the system's instance numbers (rsdl §7). An
    /// absent file is `None`. A malformed file — one that is not valid UTF-8
    /// included — is RSDL-315 on the offending line of the lock file itself,
    /// at the empty range 0..0 when there is no line to point at, and the
    /// system is then numbered as if there were no file. Any other I/O
    /// failure is the error.
    fn read_instance_lock(&mut self, dir: &Path) -> io::Result<Option<InstanceLockFile>> {
        let path = path_string(&dir.join(instance_lock::FILE_NAME));
        let text = match instance_lock::read(dir) {
            Ok(Some(text)) => text,
            Ok(None) => return Ok(None),
            Err(err) if err.kind() == io::ErrorKind::InvalidData => {
                let file_id = self.sources.file_id(&path, "");
                self.diagnostics.push(error(
                    DiagCode::RSDL_315,
                    file_id,
                    byte_range(0, 0),
                    malformed_lock_message(instance_lock::FILE_NAME, "the file is not valid UTF-8"),
                ));
                return Ok(None);
            }
            Err(err) => return Err(err),
        };
        match instance_lock::parse(&text) {
            Ok(lock) => Ok(Some(InstanceLockFile { path, text, lock })),
            Err(malformed) => {
                let file_id = self.sources.file_id(&path, &text);
                self.diagnostics.push(error(
                    DiagCode::RSDL_315,
                    file_id,
                    malformed.range,
                    malformed_lock_message(instance_lock::FILE_NAME, &malformed.message),
                ));
                Ok(None)
            }
        }
    }

    /// The text of the last overlay keyed to `path`, marking every overlay
    /// keyed to it consumed; `None` when no overlay is.
    fn take_overlay(&mut self, path: &Path) -> Option<String> {
        let path_key = overlay_key(path)?;
        self.overlays
            .iter_mut()
            .filter(|(key, _, _)| *key == path_key)
            .map(|(_, overlay, consumed)| {
                *consumed = true;
                overlay.text.clone()
            })
            .last()
    }

    /// Reads one source file into an [`InputFile`], parses it through the
    /// salsa query, and enforces the package↔directory law: every `package`
    /// declaration after the first is TYPL-001; when `expected` is given and
    /// the first declared name differs, TYPL-002 with the declaration line as
    /// the primary span. Returns the input plus the file's declarations, or
    /// `None` for a file that is not valid UTF-8 — recorded as a diagnostic
    /// and skipped, never an abort of the whole load (ADR-0004 §5).
    fn load_file(
        &mut self,
        db: &mut RidlDatabase,
        path: &Path,
        expected: Option<&str>,
    ) -> io::Result<Option<LoadedFile>> {
        let path_str = path_string(path);
        let replacement = self.take_overlay(path);
        let text = match replacement
            .map(Ok)
            .unwrap_or_else(|| fs::read_to_string(path).map_err(|e| cannot_read(path, e)))
        {
            Ok(text) => text,
            Err(err) if err.kind() == io::ErrorKind::InvalidData => {
                // No text means no spans; the diagnostic points at the start
                // of the interned (empty) file. No code is cataloged for a
                // broken source encoding, so it carries the `NONE` sentinel.
                let file_id = self.sources.file_id(&path_str, "");
                self.diagnostics.push(error(
                    DiagCode::NONE,
                    file_id,
                    byte_range(0, 0),
                    format!("`{path_str}` is not valid UTF-8; the file is skipped"),
                ));
                return Ok(None);
            }
            Err(err) => return Err(err),
        };
        let file_id = self.sources.file_id(&path_str, &text);
        let input = InputFile::new(&*db, path_str, text);

        let parse = parse_file(&*db, input);
        let source =
            SourceFile::cast(parse.syntax()).expect("parser roots every tree in a SourceFile");
        let decls = package_declarations(&source);

        for (_, range) in decls.iter().skip(1) {
            self.diagnostics.push(error(
                DiagCode::TYPL_001,
                file_id,
                *range,
                "more than one `package` declaration in this file".to_string(),
            ));
        }
        if let Some((declared, range)) = decls.first()
            && crate::std_lib::is_reserved_package_name(declared)
        {
            // Reported on the declaration rather than on the manifest or the
            // directory, because that is the one place both paths meet: a
            // workspace member and single-file mode both arrive here, and the
            // issue this closes (driftsys/ridl#203) names both.
            //
            // The message states only the unreachability, which always holds.
            // The artifact overwrite that issue reports is a consequence in
            // package and workspace mode, where the output base is the package
            // name; in single-file mode the base is the file stem, so it
            // collides only when that stem is itself `ridl.std`, whatever the
            // extension. That distinction belongs in the catalogue entry, not
            // in a message that would then be false for some of the inputs it
            // greets.
            self.diagnostics.push(error(
                DiagCode::TYPL_010,
                file_id,
                *range,
                format!(
                    "`{declared}` is provided by the compiler, so a package cannot declare it; every package already imports all of `{declared}` implicitly (typl §3.2), which leaves these declarations unreachable under their own name. Rename the package"
                ),
            ));
        }
        if let (Some(expected), Some((declared, range))) = (expected, decls.first())
            && !declared.is_empty()
            && declared != expected
        {
            self.diagnostics.push(error(
                DiagCode::TYPL_002,
                file_id,
                *range,
                format!(
                    "package name `{declared}` does not mirror the directory path; every file in this directory must declare `package {expected}`"
                ),
            ));
        }
        Ok(Some((input, decls)))
    }
}

/// The interned string form of a filesystem path.
fn path_string(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// The RIDL-410 and RSDL-315 message: what is wrong with the lock file named
/// `file`, then the fix the lock design §8 names.
fn malformed_lock_message(file: &str, reason: &str) -> String {
    format!(
        "`{file}` is malformed: {reason} — resolve the conflict or restore the file from version \
         control, then run `ridl lock`"
    )
}

/// The byte range of the quoted `member` entry inside a workspace manifest's
/// text, or the whole file when it cannot be found (T7 does not retain member
/// spans).
fn member_entry_range(text: &str, member: &str) -> TextRange {
    let quoted = format!("\"{member}\"");
    match text.find(&quoted) {
        Some(start) => byte_range(start, start + quoted.len()),
        None => byte_range(0, text.len()),
    }
}

/// The byte range of the `[workspace]` section header inside a manifest's
/// text, or the whole file as a fallback.
fn workspace_section_range(text: &str) -> TextRange {
    const HEADER: &str = "[workspace]";
    match text.find(HEADER) {
        Some(start) => byte_range(start, start + HEADER.len()),
        None => byte_range(0, text.len()),
    }
}

/// A `rowan::TextRange` over byte offsets.
fn byte_range(start: usize, end: usize) -> TextRange {
    TextRange::new(TextSize::from(start as u32), TextSize::from(end as u32))
}

/// Builds an error [`Diagnostic`]; loader diagnostics carry no secondary
/// labels or fix-its.
fn error(code: DiagCode, file: FileId, range: TextRange, message: String) -> Diagnostic {
    Diagnostic {
        code,
        severity: Severity::Error,
        message,
        primary: Span { file, range },
        labels: Vec::new(),
        fixits: Vec::new(),
    }
}

fn warning(code: DiagCode, file: FileId, range: TextRange, message: String) -> Diagnostic {
    Diagnostic {
        severity: Severity::Warning,
        ..error(code, file, range, message)
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use salsa::Setter;
    use salsa::plumbing::AsId;

    use super::*;
    const TEST_RELEASE: Release = Release {
        major: 0,
        minor: 23,
        patch: 2,
    };

    use crate::lint::{LintLevel, apply_lint_levels, lint_by_name};

    /// A unique directory under the system temp dir, removed on drop.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new(label: &str) -> Self {
            static COUNTER: AtomicUsize = AtomicUsize::new(0);
            let mut path = std::env::temp_dir();
            path.push(format!(
                "ridl-core-workspace-{label}-{}-{}",
                std::process::id(),
                COUNTER.fetch_add(1, Ordering::SeqCst),
            ));
            fs::create_dir_all(&path).expect("create the temp dir");
            Self(path)
        }

        fn path(&self) -> &Path {
            &self.0
        }

        /// Writes `text` at `relative`, creating parent directories.
        fn write(&self, relative: &str, text: &str) -> PathBuf {
            let path = self.0.join(relative);
            fs::create_dir_all(path.parent().expect("relative paths have a parent"))
                .expect("create parent directories");
            fs::write(&path, text).expect("write the fixture file");
            path
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn codes(diags: &[Diagnostic]) -> Vec<&str> {
        diags.iter().map(|d| d.code.as_str()).collect()
    }

    #[test]
    fn release_refusal_precedes_members_overlays_and_remotes() {
        let dir = TempDir::new("release-refusal");
        dir.write("ridl.toml", "[workspace]\nmembers = [\"p\", \"missing\"]\nridl-version = \"0.23.0\"\nunknown = true\n[codegen]\nheader-file = \"absent\"\n[imports]\nremote = \"https://invalid.example/unit.tar\"\n");
        dir.write(
            "p/ridl.toml",
            "[package]\nname = \"p\"\nversion = \"1.0.0\"\n",
        );
        dir.write("p/a.typl", "broken source");
        dir.write("instances.lock", "not valid [ TOML");
        let outside = TempDir::new("outside");
        fn snapshot(path: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
            let mut result = BTreeMap::new();
            for e in fs::read_dir(path).unwrap() {
                let p = e.unwrap().path();
                result.insert(
                    p.clone(),
                    if p.is_file() {
                        fs::read(&p).unwrap()
                    } else {
                        Vec::new()
                    },
                );
                if p.is_dir() {
                    result.extend(snapshot(&p));
                }
            }
            result
        }
        let before = snapshot(dir.path());
        for entry in [dir.path().to_path_buf(), dir.path().join("p")] {
            let mut db = RidlDatabase::default();
            let loaded = load_workspace(
                &mut db,
                &entry,
                crate::release::Release {
                    major: 0,
                    minor: 24,
                    patch: 0,
                },
            )
            .unwrap();
            assert_eq!(codes(&loaded.diagnostics), ["MANI-026"]);
            assert!(loaded.workspace.packages(&db).is_empty());
            assert_eq!(loaded.sources.iter_files().count(), 1);
            assert!(loaded.report_scope.is_none());
            assert!(loaded.instance_lock.is_none());
            assert!(
                loaded.backends.is_empty() && loaded.units.is_empty() && loaded.imports.is_empty()
            );
            #[cfg(feature = "fetch")]
            {
                let cache = Cache {
                    root: dir.path().join("cache"),
                };
                let loaded = load_workspace_with_remotes(
                    &mut db,
                    &entry,
                    &[overlay(outside.path().join("a.typl"), "broken")],
                    RemoteAccess::new(Frozen::No, &cache),
                    Release {
                        major: 0,
                        minor: 24,
                        patch: 0,
                    },
                )
                .unwrap();
                assert_eq!(codes(&loaded.diagnostics), ["MANI-026"]);
                assert!(loaded.workspace.packages(&db).is_empty());
                assert_eq!(loaded.sources.iter_files().count(), 1);
            }
            let loaded = load_workspace_with(
                &mut db,
                &entry,
                &[overlay(outside.path().join("a.typl"), "broken")],
                crate::release::Release {
                    major: 0,
                    minor: 24,
                    patch: 0,
                },
            )
            .unwrap();
            assert_eq!(codes(&loaded.diagnostics), ["MANI-026"]);
        }
        assert_eq!(snapshot(dir.path()), before);
    }

    #[test]
    fn member_pin_is_warning_even_when_its_value_is_invalid() {
        for value in ["42", "\"bad\"", "\"0.22.0\"", "\"9.0.0\""] {
            let dir = TempDir::new("member-release");
            dir.write("ridl.toml", "[workspace]\nmembers = [\"p\"]\n");
            let text =
                format!("[package]\nname = \"p\"\nversion = \"1.0.0\"\nridl-version = {value}\n");
            dir.write("p/ridl.toml", &text);
            let loaded =
                load_workspace(&mut RidlDatabase::default(), dir.path(), TEST_RELEASE).unwrap();
            assert_eq!(codes(&loaded.diagnostics), ["MANI-027"]);
            assert_eq!(loaded.diagnostics[0].severity, Severity::Warning);
            let range = loaded.diagnostics[0].primary.range;
            assert_eq!(
                &text[usize::from(range.start())..usize::from(range.end())],
                value
            );
        }
    }

    #[test]
    fn invalid_toml_keeps_mani_001() {
        let dir = TempDir::new("invalid-toml-release");
        dir.write("ridl.toml", "[package]\nridl-version = [");
        let loaded =
            load_workspace(&mut RidlDatabase::default(), dir.path(), TEST_RELEASE).unwrap();
        assert_eq!(codes(&loaded.diagnostics), ["MANI-001"]);
    }

    #[test]
    fn release_root_reader_and_root_manifest_overlay() {
        let dir = TempDir::new("root-reader");
        let manifest = dir.write(
            "ridl.toml",
            "[workspace]\nmembers = [\"p\"]\nridl-version = \"0.24.0\"\n",
        );
        let member = dir.write(
            "p/ridl.toml",
            "[package]\nname = \"p\"\nversion = \"1.0.0\"\n",
        );
        dir.write("p/a.typl", "package p\ntype A: integer [0..1]\n");
        let root = read_root_release(&member, None).unwrap();
        assert_eq!(root.manifest, Some(manifest.clone()));
        assert_eq!(root.pin.unwrap().release.minor, 24);
        assert_eq!(root.sources.iter_files().count(), 1);
        let overlay = overlay(
            manifest,
            "[workspace]\nmembers = [\"p\"]\nridl-version = \"0.23.0\"\n",
        );
        let mut db = RidlDatabase::default();
        let running = Release {
            major: 0,
            minor: 23,
            patch: 2,
        };
        let loaded = load_workspace_with(&mut db, &member, &[overlay], running).unwrap();
        assert!(loaded.diagnostics.is_empty(), "{:?}", loaded.diagnostics);
        assert_eq!(loaded.workspace.packages(&db).len(), 1);
        let outside = TempDir::new("reader-no-root");
        assert!(
            read_root_release(outside.path(), None)
                .unwrap()
                .manifest
                .is_none()
        );
        assert!(read_root_release(&outside.path().join("absent"), None).is_err());
        dir.write("ridl.toml", "[workspace]\nridl-version = [");
        let root = read_root_release(&member, None).unwrap();
        assert_eq!(codes(&root.diagnostics), ["MANI-001"]);
        assert!(
            root.sources
                .path(root.diagnostics[0].primary.file)
                .unwrap()
                .ends_with("ridl.toml")
        );
    }

    #[cfg(feature = "fetch")]
    #[test]
    fn release_remote_pins_do_not_constrain_the_consumer() {
        for value in ["42", "\"bad\"", "\"0.22.0\"", "\"9.0.0\""] {
            let dir = TempDir::new("remote-release");
            dir.write(
                "ridl.toml",
                &format!("[package]\nname = \"p\"\nversion = \"1.0.0\"\nridl-version = {value}\n"),
            );
            dir.write("a.typl", "package p\ntype A: integer [0..1]\n");
            let mut loader = Loader::default();
            let mut db = RidlDatabase::default();
            let unit = MaterializedUnit {
                url: "https://invalid.example/unit".to_string(),
                dir: dir.path().to_path_buf(),
                tree: "unused".to_string(),
            };
            let name = loader
                .read_remote_unit(
                    &mut db,
                    &unit,
                    &BTreeSet::from(["p".to_string()]),
                    &BTreeMap::new(),
                )
                .unwrap();
            assert_eq!(name.as_deref(), Some("p"));
            assert!(loader.diagnostics.is_empty(), "{:?}", loader.diagnostics);
        }
    }

    #[test]
    fn release_root_overlay_replaces_non_utf8_disk_manifest() {
        let dir = TempDir::new("root-overlay-bytes");
        let manifest = dir.write("ridl.toml", "");
        fs::write(&manifest, [0xff]).unwrap();
        let root_overlay = overlay(
            manifest,
            "[package]\nname = \"p\"\nversion = \"1.0.0\"\nridl-version = \"0.23.0\"\n",
        );
        let result = load_workspace_with(
            &mut RidlDatabase::default(),
            dir.path(),
            &[root_overlay],
            TEST_RELEASE,
        );
        assert!(
            result.is_ok(),
            "the root overlay must replace disk bytes before reading: {:?}",
            result.err()
        );
    }

    fn overlay_fixture() -> (TempDir, PathBuf) {
        let dir = TempDir::new("overlay");
        dir.write(
            "p/ridl.toml",
            "[package]\nname = \"p\"\nversion = \"1.0.0\"\n",
        );
        let path = dir.write("p/a.typl", "package p\ntype A: integer [0..1]\n");
        (dir, path)
    }

    fn overlay(path: PathBuf, text: &str) -> Overlay {
        Overlay {
            path,
            text: text.to_string(),
        }
    }

    #[test]
    fn overlay_replaces_the_text_of_a_file_on_disk() {
        let (dir, path) = overlay_fixture();
        let text = "package p\n\ntype Other: integer [0..1]\n";
        let mut db = RidlDatabase::default();
        let loaded = load_workspace_with(
            &mut db,
            &dir.path().join("p"),
            &[overlay(path.clone(), text)],
            TEST_RELEASE,
        )
        .unwrap();
        let files = loaded.workspace.packages(&db)[0].files(&db);
        assert_eq!(files.len(), 1);
        let file = files[0];
        assert_eq!(file.text(&db), text);
        let entries: Vec<_> = loaded.sources.iter_files().collect();
        assert!(entries.contains(&(path_string(&path).as_str(), text)));
    }

    #[test]
    fn an_added_file_sorts_with_the_disk_files() {
        let (dir, _) = overlay_fixture();
        let mut db = RidlDatabase::default();
        let loaded = load_workspace_with(
            &mut db,
            &dir.path().join("p"),
            &[overlay(dir.path().join("p/0.typl"), "package p\n")],
            TEST_RELEASE,
        )
        .unwrap();
        let files = loaded.workspace.packages(&db)[0].files(&db);
        assert_eq!(files.len(), 2);
        assert!(files[0].path(&db).ends_with("0.typl"));
        assert!(files[1].path(&db).ends_with("a.typl"));
    }
    #[test]
    fn an_overlay_replaces_rather_than_adds() {
        let (dir, path) = overlay_fixture();
        let mut db = RidlDatabase::default();
        let loaded = load_workspace_with(
            &mut db,
            &dir.path().join("p"),
            &[overlay(
                path,
                "package p\ntype Replacement: integer [0..1]\n",
            )],
            TEST_RELEASE,
        )
        .unwrap();
        assert_eq!(loaded.workspace.packages(&db)[0].files(&db).len(), 1);
    }

    #[test]
    fn overlay_adds_a_file_to_the_package_of_its_directory() {
        let (dir, _) = overlay_fixture();
        let mut db = RidlDatabase::default();
        let loaded = load_workspace_with(
            &mut db,
            &dir.path().join("p"),
            &[overlay(dir.path().join("p/b.typl"), "package p\n")],
            TEST_RELEASE,
        )
        .unwrap();
        let files = loaded.workspace.packages(&db)[0].files(&db);
        assert_eq!(files.len(), 2);
        assert!(files[0].path(&db).ends_with("a.typl"));
        assert!(files[1].path(&db).ends_with("b.typl"));
    }

    #[test]
    fn overlay_in_an_existing_subdirectory_joins_its_package() {
        let (dir, _) = overlay_fixture();
        dir.write("p/sub/c.typl", "package p.sub\n");
        let mut db = RidlDatabase::default();
        let loaded = load_workspace_with(
            &mut db,
            &dir.path().join("p"),
            &[overlay(dir.path().join("p/sub/d.typl"), "package p.sub\n")],
            TEST_RELEASE,
        )
        .unwrap();
        let package = loaded
            .workspace
            .packages(&db)
            .iter()
            .find(|p| p.name(&db) == "p.sub")
            .unwrap();
        let files = package.files(&db);
        assert_eq!(files.len(), 2);
        assert!(files[0].path(&db).ends_with("c.typl"));
        assert!(files[1].path(&db).ends_with("d.typl"));
    }

    #[test]
    fn an_added_file_with_the_wrong_package_name_draws_typl_002() {
        let (dir, _) = overlay_fixture();
        let mut db = RidlDatabase::default();
        let loaded = load_workspace_with(
            &mut db,
            &dir.path().join("p"),
            &[overlay(dir.path().join("p/b.typl"), "package q\n")],
            TEST_RELEASE,
        )
        .unwrap();
        let diag = loaded
            .diagnostics
            .iter()
            .find(|d| d.code == DiagCode::TYPL_002)
            .unwrap();
        assert!(
            loaded
                .sources
                .path(diag.primary.file)
                .unwrap()
                .ends_with("b.typl")
        );
    }

    #[test]
    fn an_overlay_in_a_missing_directory_is_refused() {
        let (dir, _) = overlay_fixture();
        let result = load_workspace_with(
            &mut RidlDatabase::default(),
            &dir.path().join("p"),
            &[overlay(
                dir.path().join("p/nope/e.typl"),
                "package p.nope\n",
            )],
            TEST_RELEASE,
        );
        assert!(matches!(
            result,
            Err(LoadError::OverlayOutsideWorkspace {
                missing_directory: true,
                ..
            })
        ));
    }

    #[test]
    fn an_overlay_outside_the_workspace_is_refused() {
        let (dir, _) = overlay_fixture();
        let path = dir.write("sibling/a.typl", "package sibling\n");
        let result = load_workspace_with(
            &mut RidlDatabase::default(),
            &dir.path().join("p"),
            &[overlay(path, "package sibling\n")],
            TEST_RELEASE,
        );
        assert!(matches!(
            result,
            Err(LoadError::OverlayOutsideWorkspace {
                missing_directory: false,
                ..
            })
        ));
    }

    #[test]
    fn an_overlay_under_a_hidden_directory_is_refused() {
        let (dir, _) = overlay_fixture();
        fs::create_dir(dir.path().join("p/.hidden")).unwrap();
        let result = load_workspace_with(
            &mut RidlDatabase::default(),
            &dir.path().join("p"),
            &[overlay(
                dir.path().join("p/.hidden/f.typl"),
                "package p.hidden\n",
            )],
            TEST_RELEASE,
        );
        assert!(matches!(
            result,
            Err(LoadError::OverlayOutsideWorkspace {
                missing_directory: false,
                ..
            })
        ));
    }

    #[test]
    fn a_non_source_overlay_is_refused() {
        let (dir, _) = overlay_fixture();
        let result = load_workspace_with(
            &mut RidlDatabase::default(),
            &dir.path().join("p"),
            &[overlay(dir.path().join("p/other.txt"), "")],
            TEST_RELEASE,
        );
        assert!(matches!(result, Err(LoadError::OverlayNotSource(_))));
    }

    #[test]
    fn a_member_manifest_overlay_is_refused() {
        let (dir, _) = overlay_fixture();
        dir.write("ridl.toml", "[workspace]\nmembers = [\"p\"]\n");
        let member_manifest = dir.path().join("p/ridl.toml");
        let result = load_workspace_with(
            &mut RidlDatabase::default(),
            &dir.path().join("p"),
            &[overlay(
                member_manifest.clone(),
                "[package]\nname = \"p\"\n",
            )],
            TEST_RELEASE,
        );
        assert!(
            matches!(result, Err(LoadError::OverlayNotSource(path)) if path == member_manifest)
        );
    }

    #[test]
    fn single_file_mode_takes_an_overlay_for_the_entry() {
        let dir = TempDir::new("overlay-single");
        let path = dir.write("x.typl", "package x\n");
        let text = "package x\ntype Other: integer [0..1]\n";
        let mut db = RidlDatabase::default();
        let loaded =
            load_workspace_with(&mut db, &path, &[overlay(path.clone(), text)], TEST_RELEASE)
                .unwrap();
        assert_eq!(
            loaded.workspace.packages(&db)[0].files(&db)[0].text(&db),
            text
        );
        let result = load_workspace_with(
            &mut db,
            &path,
            &[overlay(dir.path().join("y.typl"), "package y\n")],
            TEST_RELEASE,
        );
        assert!(matches!(
            result,
            Err(LoadError::OverlayOutsideWorkspace {
                missing_directory: false,
                ..
            })
        ));
    }

    #[cfg(unix)]
    #[test]
    fn overlay_matches_a_file_named_by_a_relative_entry() {
        let (dir, path) = overlay_fixture();
        let cwd = std::env::current_dir().unwrap();
        let mut relative = PathBuf::new();
        for part in cwd.components() {
            if matches!(part, std::path::Component::Normal(_)) {
                relative.push("..");
            }
        }
        relative.push(path.strip_prefix("/").unwrap());
        for (entry, overlay_path) in [(&relative, &path), (&path, &relative)] {
            let mut db = RidlDatabase::default();
            let text = "package p\ntype Other: integer [0..1]\n";
            let loaded = load_workspace_with(
                &mut db,
                entry,
                &[overlay(overlay_path.clone(), text)],
                TEST_RELEASE,
            )
            .unwrap();
            assert_eq!(
                loaded.workspace.packages(&db)[0].files(&db)[0].text(&db),
                text
            );
        }
        drop(dir);
    }

    #[test]
    fn load_workspace_without_overlays_is_unchanged() {
        let (dir, _) = overlay_fixture();
        let mut db = RidlDatabase::default();
        let first = load_workspace_with(&mut db, &dir.path().join("p"), &[], TEST_RELEASE).unwrap();
        let describe = |db: &RidlDatabase, loaded: &LoadedWorkspace| {
            loaded
                .workspace
                .packages(db)
                .iter()
                .map(|p| {
                    (
                        p.name(db).clone(),
                        p.files(db)
                            .iter()
                            .map(|f| f.path(db).clone())
                            .collect::<Vec<_>>(),
                    )
                })
                .collect::<Vec<_>>()
        };
        let expected = describe(&db, &first);
        let mut other = RidlDatabase::default();
        let second = load_workspace(&mut other, &dir.path().join("p"), TEST_RELEASE).unwrap();
        assert_eq!(expected, describe(&other, &second));
    }

    const PACKAGE_MANIFEST: &str = "[package]\nname = \"veh.common\"\nversion = \"1.0.0\"\n";

    /// TYPL-010: a workspace member cannot declare a name the compiler
    /// provides (driftsys/ridl#203). Before this check the member compiled
    /// clean, its declarations were unreachable because every package already
    /// imports all of `ridl.std` implicitly, and its generated artifact was
    /// overwritten by the standard package's own.
    #[test]
    fn a_package_declaring_a_reserved_name_is_refused() {
        const SOURCE: &str = "package ridl.std\ntype MyOwnType: m\n";
        let dir = TempDir::new("reserved-name");
        dir.write(
            "ridl.toml",
            "[package]\nname = \"ridl.std\"\nversion = \"1.0.0\"\n",
        );
        dir.write("own.typl", SOURCE);

        let mut db = RidlDatabase::default();
        let loaded = load_workspace(&mut db, dir.path(), TEST_RELEASE).expect("the package loads");
        assert_eq!(
            codes(&loaded.diagnostics),
            vec!["TYPL-010"],
            "got: {:?}",
            loaded.diagnostics
        );
        let diagnostic = &loaded.diagnostics[0];
        assert!(
            diagnostic.message.contains("ridl.std"),
            "the message names the package: {}",
            diagnostic.message
        );
        // The message states only what holds for every input that draws it.
        // The artifact collision does not: in single-file mode the output base
        // is the file stem. Asserting the absence keeps that clause from
        // returning to the message without the test noticing.
        assert!(
            diagnostic.message.contains("unreachable"),
            "the message states the consequence that always holds: {}",
            diagnostic.message
        );
        for conditional in ["artifact", "overwrit"] {
            assert!(
                !diagnostic.message.contains(conditional),
                "`{conditional}` is true only where the output base is the package name, \
                 so it belongs in the catalogue entry, not the message: {}",
                diagnostic.message
            );
        }
        // The declaration is what is pointed at, not the manifest or the
        // directory: it is the one place a workspace member and single-file
        // mode both pass through. Both ends are asserted, against the source
        // itself, so an over-wide span covering the whole file cannot pass.
        let declaration = SOURCE
            .lines()
            .next()
            .expect("the declaration is the first line");
        assert_eq!(
            (
                usize::from(diagnostic.primary.range.start()),
                usize::from(diagnostic.primary.range.end()),
            ),
            (0, declaration.len()),
            "reported on `{declaration}` exactly"
        );
    }

    /// The same refusal in single-file mode — `ridlc build ridl_std.typl`,
    /// the second form driftsys/ridl#203 names. Single-file mode is exempt
    /// from TYPL-002, so nothing else would have caught it.
    #[test]
    fn a_single_file_declaring_a_reserved_name_is_refused() {
        let dir = TempDir::new("reserved-name-single");
        let file = dir.write("ridl_std.typl", "package ridl.std\ntype MyOwnType: m\n");

        let mut db = RidlDatabase::default();
        let loaded = load_workspace(&mut db, &file, TEST_RELEASE).expect("single-file mode loads");
        assert_eq!(
            codes(&loaded.diagnostics),
            vec!["TYPL-010"],
            "got: {:?}",
            loaded.diagnostics
        );
    }

    /// MANI-006 in single-file mode: only the device-name clause applies, it
    /// ignores case, and it points at the `package` declaration.
    #[test]
    fn a_single_file_device_name_package_is_refused_case_blind() {
        for (declared, refused) in [
            ("con.x", true),
            ("CON.x", true),
            ("Con", true),
            ("x.con", false),
            ("X.Con", false),
        ] {
            let dir = TempDir::new("device-single");
            let source = format!("package {declared}\n");
            let file = dir.write("sample.ridl", &source);
            let mut db = RidlDatabase::default();
            let loaded =
                load_workspace(&mut db, &file, TEST_RELEASE).expect("single-file mode loads");
            let found: Vec<_> = loaded
                .diagnostics
                .iter()
                .filter(|d| d.code.as_str() == "MANI-006")
                .collect();
            if !refused {
                assert!(found.is_empty(), "{declared}: {:?}", loaded.diagnostics);
                continue;
            }
            assert_eq!(found.len(), 1, "{declared}: {:?}", loaded.diagnostics);
            assert!(
                found[0].message.contains(&format!(
                    "invalid package name `{declared}`; the first segment is a Windows device name"
                )) && found[0].message.contains("the catalog file name"),
                "{}",
                found[0].message
            );
            let declaration = source.lines().next().unwrap();
            assert_eq!(
                (
                    usize::from(found[0].primary.range.start()),
                    usize::from(found[0].primary.range.end()),
                ),
                (0, declaration.len()),
                "{declared}: reported on the declaration"
            );
        }
    }

    /// A name that merely starts with `ridl.` is not reserved: the reservation
    /// is the set of packages the compiler provides, not a namespace policy.
    #[test]
    fn only_a_compiler_provided_name_is_reserved() {
        let dir = TempDir::new("near-reserved");
        dir.write(
            "ridl.toml",
            "[package]\nname = \"ridl.stdlib\"\nversion = \"1.0.0\"\n",
        );
        dir.write("own.typl", "package ridl.stdlib\ntype MyOwnType: m\n");

        let mut db = RidlDatabase::default();
        let loaded = load_workspace(&mut db, dir.path(), TEST_RELEASE).expect("the package loads");
        assert_eq!(
            loaded.diagnostics,
            Vec::new(),
            "`ridl.stdlib` is not a package the compiler provides"
        );
    }

    /// (a) A two-file package loads, both files parse, and editing one
    /// re-parses only it — asserted by the re-executed query's `database_key`
    /// (issue #102).
    #[test]
    fn two_file_package_loads_and_edit_reparses_only_the_edited_file() {
        let dir = TempDir::new("two-file");
        dir.write("ridl.toml", PACKAGE_MANIFEST);
        dir.write("a.typl", "package veh.common\ntype A: m\n");
        dir.write("b.typl", "package veh.common\ntype B: s\n");

        let mut db = RidlDatabase::default();
        let loaded = load_workspace(&mut db, dir.path(), TEST_RELEASE).expect("the package loads");
        assert_eq!(
            loaded.diagnostics,
            Vec::new(),
            "a clean package, no diagnostics"
        );

        let packages = loaded.workspace.packages(&db).clone();
        assert_eq!(packages.len(), 1, "one package directory, one package");
        assert_eq!(packages[0].name(&db).as_str(), "veh.common");
        assert_eq!(*packages[0].origin(&db), PackageOrigin::WorkspaceMember);
        assert_eq!(
            packages[0].imports(&db),
            &BTreeMap::new(),
            "a manifest without `[imports]` yields an empty package map",
        );
        assert_eq!(
            loaded.workspace.imports(&db),
            &BTreeMap::new(),
            "a standalone load leaves the workspace map empty",
        );

        let files = packages[0].files(&db).clone();
        assert_eq!(files.len(), 2, "both .typl files load");
        for file in &files {
            assert_eq!(
                parse_file(&db, *file).errors(),
                &[],
                "both files parse clean"
            );
        }
        let a = files
            .iter()
            .copied()
            .find(|f| f.path(&db).ends_with("a.typl"))
            .expect("a.typl is loaded");
        let b = files
            .iter()
            .copied()
            .find(|f| f.path(&db).ends_with("b.typl"))
            .expect("b.typl is loaded");

        // Drain the executions the load itself ran; unchanged inputs are then
        // pure memo hits.
        db.take_executed_queries();
        let _ = parse_file(&db, a);
        let _ = parse_file(&db, b);
        assert_eq!(
            db.take_executed_queries(),
            Vec::new(),
            "re-querying unchanged inputs must run no executions",
        );

        // Edit A's text only: exactly one re-execution, and it is A's parse.
        a.set_text(&mut db)
            .to("package veh.common\ntype A: kg\n".to_string());
        let _ = parse_file(&db, a);
        let _ = parse_file(&db, b);
        let executed = db.take_executed_queries();
        assert_eq!(
            executed.len(),
            1,
            "editing one file re-parses exactly one file"
        );
        assert_eq!(
            salsa::attach(&db, || format!("{:?}", executed[0])),
            format!("parse_file({:?})", a.as_id()),
            "the re-executed query is the parse of the edited file",
        );
    }

    /// (b) A file that declares a different package than its directory
    /// requires is TYPL-002, primary span on the `package` line.
    #[test]
    fn typl_002_on_a_mismatching_file() {
        let dir = TempDir::new("mismatch");
        dir.write("ridl.toml", PACKAGE_MANIFEST);
        let bad_text = "package veh.wrong\ntype B: s\n";
        let bad_path = dir.write("bad.typl", bad_text);

        let mut db = RidlDatabase::default();
        let mut loaded =
            load_workspace(&mut db, dir.path(), TEST_RELEASE).expect("the package loads");
        assert_eq!(codes(&loaded.diagnostics), vec!["TYPL-002"]);

        let diag = &loaded.diagnostics[0];
        assert_eq!(diag.severity, Severity::Error);
        assert_eq!(
            diag.primary.range,
            byte_range(0, "package veh.wrong".len()),
            "the primary span is the mismatching `package` line",
        );
        assert_eq!(
            diag.primary.file,
            loaded.sources.file_id(&path_string(&bad_path), bad_text),
            "the span points into the mismatching file",
        );

        // The law is a diagnostic, not an exclusion: the file stays loaded.
        let packages = loaded.workspace.packages(&db).clone();
        assert_eq!(packages.len(), 1);
        assert_eq!(packages[0].files(&db).len(), 1);
    }

    /// (c) More than one `package` declaration in a file is TYPL-001 on each
    /// declaration after the first.
    #[test]
    fn typl_001_on_a_double_package_declaration() {
        let dir = TempDir::new("double-decl");
        dir.write("ridl.toml", PACKAGE_MANIFEST);
        dir.write(
            "dup.typl",
            "package veh.common\npackage veh.extra\ntype A: m\n",
        );

        let mut db = RidlDatabase::default();
        let loaded = load_workspace(&mut db, dir.path(), TEST_RELEASE).expect("the package loads");
        assert_eq!(codes(&loaded.diagnostics), vec!["TYPL-001"]);
        assert_eq!(
            loaded.diagnostics[0].primary.range,
            byte_range(19, 36),
            "the primary span is the second `package` declaration",
        );
    }

    /// (d) Workspace mode loads every member and keeps `[imports]` scoped per
    /// ADR-0002 §5: each member package carries only its own manifest's map
    /// (step 2 — a member's pin never leaks to a sibling), and the workspace
    /// map holds only the root's `[imports]` (step 3), never a merge.
    #[test]
    fn workspace_mode_scopes_imports_per_package() {
        let dir = TempDir::new("workspace");
        dir.write(
            "ridl.toml",
            "[workspace]\nmembers = [\"m-one\", \"m-two\"]\n\n[imports]\n\"third.dep\" = \"https://registry.example.com/third/dep@v1.0.0\"\n\"shared.util\" = \"https://registry.example.com/shared/util@v1.0.0\"\n",
        );
        dir.write(
            "m-one/ridl.toml",
            "[package]\nname = \"veh.one\"\nversion = \"1.0.0\"\n\n[imports]\n\"third.dep\" = \"https://mirror.example.com/third/dep@v2.0.0\"\n\"member.only\" = \"https://registry.example.com/member/only@v1.0.0\"\n",
        );
        dir.write("m-one/one.typl", "package veh.one\ntype A: m\n");
        dir.write(
            "m-two/ridl.toml",
            "[package]\nname = \"veh.two\"\nversion = \"1.0.0\"\n\n[imports]\n\"two.only\" = \"https://registry.example.com/two/only@v1.0.0\"\n",
        );
        dir.write("m-two/two.typl", "package veh.two\ntype B: s\n");

        let mut db = RidlDatabase::default();
        let loaded =
            load_workspace(&mut db, dir.path(), TEST_RELEASE).expect("the workspace loads");
        assert_eq!(loaded.diagnostics, Vec::new(), "a clean workspace");

        let packages = loaded.workspace.packages(&db).clone();
        let names: Vec<String> = packages.iter().map(|p| p.name(&db).clone()).collect();
        assert_eq!(
            names,
            vec!["veh.one", "veh.two"],
            "both members load, in member order"
        );

        // Step 3: the workspace map is the root's `[imports]`, un-merged —
        // the member pin for `third.dep` must NOT overwrite the root's.
        let workspace_imports = loaded.workspace.imports(&db).clone();
        assert_eq!(
            workspace_imports.get("third.dep").map(String::as_str),
            Some("https://registry.example.com/third/dep@v1.0.0"),
            "the workspace map keeps the root pin, not the member pin",
        );
        assert_eq!(
            workspace_imports.get("shared.util").map(String::as_str),
            Some("https://registry.example.com/shared/util@v1.0.0"),
        );
        assert_eq!(workspace_imports.len(), 2, "no member entry leaks upward");

        // Step 2: each member package carries its own manifest's map only.
        let one_imports = packages[0].imports(&db).clone();
        assert_eq!(
            one_imports.get("third.dep").map(String::as_str),
            Some("https://mirror.example.com/third/dep@v2.0.0"),
            "the member's own pin shadows the workspace default for it alone",
        );
        assert_eq!(
            one_imports.get("member.only").map(String::as_str),
            Some("https://registry.example.com/member/only@v1.0.0"),
        );
        assert!(
            !one_imports.contains_key("two.only"),
            "a sibling's pin never leaks into another member",
        );
        assert_eq!(one_imports.len(), 2, "no workspace entry is merged in");

        let two_imports = packages[1].imports(&db).clone();
        assert_eq!(
            two_imports.get("two.only").map(String::as_str),
            Some("https://registry.example.com/two/only@v1.0.0"),
        );
        assert!(
            !two_imports.contains_key("member.only"),
            "the sibling's pin never leaks into this member",
        );
        assert!(
            !two_imports.contains_key("third.dep"),
            "neither the root default nor the sibling's pin is merged in",
        );
        assert_eq!(two_imports.len(), 1);
    }

    /// `[defaults].timing` follows the ADR-0002 §5 precedence merged at load:
    /// a member's own `[defaults]` shadows the workspace `[defaults]`; a member
    /// without one inherits the workspace default (ridl §9.1).
    #[test]
    fn defaults_timing_precedence_package_shadows_workspace() {
        let dir = TempDir::new("defaults-timing");
        dir.write(
            "ridl.toml",
            "[workspace]\nmembers = [\"m-own\", \"m-inherit\"]\n\n[defaults]\ntiming = \"[100ms..1000ms]\"\n",
        );
        // m-own configures its own default — it shadows the workspace default.
        dir.write(
            "m-own/ridl.toml",
            "[package]\nname = \"veh.own\"\nversion = \"1.0.0\"\n\n[defaults]\ntiming = \"[50ms..2s]\"\n",
        );
        dir.write("m-own/own.typl", "package veh.own\ntype A: m\n");
        // m-inherit configures none — it inherits the workspace default.
        dir.write(
            "m-inherit/ridl.toml",
            "[package]\nname = \"veh.inherit\"\nversion = \"1.0.0\"\n",
        );
        dir.write("m-inherit/inherit.typl", "package veh.inherit\ntype B: s\n");

        let mut db = RidlDatabase::default();
        let loaded =
            load_workspace(&mut db, dir.path(), TEST_RELEASE).expect("the workspace loads");
        assert_eq!(loaded.diagnostics, Vec::new(), "a clean workspace");

        let packages = loaded.workspace.packages(&db).clone();
        let own = packages
            .iter()
            .find(|p| p.name(&db) == "veh.own")
            .expect("m-own loads");
        assert_eq!(
            own.defaults(&db).timing.as_deref(),
            Some("[50ms..2s]"),
            "the member's own `[defaults]` shadows the workspace default",
        );
        let inherit = packages
            .iter()
            .find(|p| p.name(&db) == "veh.inherit")
            .expect("m-inherit loads");
        assert_eq!(
            inherit.defaults(&db).timing.as_deref(),
            Some("[100ms..1000ms]"),
            "a member without `[defaults]` inherits the workspace default",
        );
    }

    /// Each `[defaults]` key resolves on its own: a member's value shadows the
    /// workspace's for that key only.
    #[test]
    fn defaults_precedence_is_per_key() {
        let dir = TempDir::new("defaults-per-key");
        dir.write(
            "ridl.toml",
            "[workspace]\nmembers = [\"m\"]\n\n[defaults]\ncommand_timing = \"[..2s]\"\nquery_timing = \"[..4s]\"\n",
        );
        dir.write(
            "m/ridl.toml",
            "[package]\nname = \"veh.m\"\nversion = \"1.0.0\"\n\n[defaults]\nquery_timing = \"[..5s]\"\n",
        );
        dir.write("m/m.typl", "package veh.m\ntype A: m\n");

        let mut db = RidlDatabase::default();
        let loaded =
            load_workspace(&mut db, dir.path(), TEST_RELEASE).expect("the workspace loads");
        assert_eq!(loaded.diagnostics, Vec::new(), "a clean workspace");
        let packages = loaded.workspace.packages(&db).clone();
        let member = packages
            .iter()
            .find(|p| p.name(&db) == "veh.m")
            .expect("the member loads");
        let defaults = member.defaults(&db);
        assert_eq!(defaults.command_timing.as_deref(), Some("[..2s]"));
        assert_eq!(defaults.query_timing.as_deref(), Some("[..5s]"));
        assert_eq!(defaults.timing, None);
    }

    /// Per-key precedence in the other direction: a member's `command_timing`
    /// is not overridden by the workspace's, and a member that leaves
    /// `query_timing` unset inherits the workspace's.
    #[test]
    fn defaults_precedence_is_per_key_in_both_directions() {
        let dir = TempDir::new("defaults-per-key-reverse");
        dir.write(
            "ridl.toml",
            "[workspace]\nmembers = [\"m\"]\n\n[defaults]\ncommand_timing = \"[..2s]\"\nquery_timing = \"[..4s]\"\n",
        );
        dir.write(
            "m/ridl.toml",
            "[package]\nname = \"veh.m\"\nversion = \"1.0.0\"\n\n[defaults]\ncommand_timing = \"[..7s]\"\n",
        );
        dir.write("m/m.typl", "package veh.m\ntype A: m\n");

        let mut db = RidlDatabase::default();
        let loaded =
            load_workspace(&mut db, dir.path(), TEST_RELEASE).expect("the workspace loads");
        assert_eq!(loaded.diagnostics, Vec::new(), "a clean workspace");
        let packages = loaded.workspace.packages(&db).clone();
        let member = packages
            .iter()
            .find(|p| p.name(&db) == "veh.m")
            .expect("the member loads");
        let defaults = member.defaults(&db);
        assert_eq!(
            defaults.command_timing.as_deref(),
            Some("[..7s]"),
            "the member's own `command_timing` wins over the workspace's",
        );
        assert_eq!(
            defaults.query_timing.as_deref(),
            Some("[..4s]"),
            "a member without `query_timing` inherits the workspace's",
        );
        assert_eq!(defaults.timing, None);
    }

    /// A standalone package's `command_timing` and `query_timing` ride on the
    /// root package and on a nested package directory alike (ridl §9.3).
    #[test]
    fn standalone_rpc_defaults_ride_on_the_tree() {
        let dir = TempDir::new("standalone-rpc-defaults");
        dir.write(
            "ridl.toml",
            "[package]\nname = \"veh.common\"\nversion = \"1.0.0\"\n\n[defaults]\ncommand_timing = \"[..2s]\"\nquery_timing = \"[5ms..4s]\"\n",
        );
        dir.write("a.typl", "package veh.common\ntype A: m\n");
        dir.write("sub/s.typl", "package veh.common.sub\ntype S: s\n");

        let mut db = RidlDatabase::default();
        let loaded =
            load_workspace(&mut db, dir.path(), TEST_RELEASE).expect("the package tree loads");
        assert_eq!(loaded.diagnostics, Vec::new());
        let packages = loaded.workspace.packages(&db).clone();
        let names: Vec<_> = packages.iter().map(|p| p.name(&db).clone()).collect();
        assert!(
            names.iter().any(|name| name == "veh.common")
                && names.iter().any(|name| name == "veh.common.sub"),
            "the root and the nested package both load: {names:?}",
        );
        for package in &packages {
            let defaults = package.defaults(&db);
            assert_eq!(
                defaults.command_timing.as_deref(),
                Some("[..2s]"),
                "{}",
                package.name(&db),
            );
            assert_eq!(
                defaults.query_timing.as_deref(),
                Some("[5ms..4s]"),
                "{}",
                package.name(&db),
            );
        }
    }

    /// A standalone package's `[defaults].timing` rides on every package in its
    /// directory tree, and single-file mode carries none (ridl §9.1).
    #[test]
    fn standalone_defaults_timing_rides_on_the_tree() {
        let dir = TempDir::new("standalone-defaults");
        dir.write(
            "ridl.toml",
            "[package]\nname = \"veh.common\"\nversion = \"1.0.0\"\n\n[defaults]\ntiming = \"[20ms..200ms]\"\n",
        );
        dir.write("a.typl", "package veh.common\ntype A: m\n");
        dir.write("sub/s.typl", "package veh.common.sub\ntype S: s\n");

        let mut db = RidlDatabase::default();
        let loaded =
            load_workspace(&mut db, dir.path(), TEST_RELEASE).expect("the package tree loads");
        assert_eq!(loaded.diagnostics, Vec::new());
        for package in loaded.workspace.packages(&db) {
            assert_eq!(
                package.defaults(&db).timing.as_deref(),
                Some("[20ms..200ms]"),
                "every package in the tree carries the manifest default",
            );
        }

        // Single-file mode: a bare file with no manifest anywhere up the tree.
        let bare = TempDir::new("standalone-defaults-bare");
        let single = bare.write("iface.ridl", "package solo\ntype A: m\n");
        let mut single_db = RidlDatabase::default();
        let single_loaded =
            load_workspace(&mut single_db, &single, TEST_RELEASE).expect("single-file mode loads");
        assert_eq!(
            single_loaded.workspace.packages(&single_db)[0].defaults(&single_db),
            &TimingDefaults::default(),
            "single-file mode carries no configured default",
        );
    }

    /// The lint scopes the loader builds in workspace mode: the root
    /// directory gets the defaults overlaid with the root `[lints]`, and
    /// each member directory gets the root levels overlaid with the member's
    /// own table (ADR-0002 §4, ADR-0024 decision 10). The scope keys share the
    /// path form of the file paths the loader records, so the path recorded
    /// for a member file resolves to the member's scope.
    #[test]
    fn lint_scopes_follow_root_then_member() {
        let dir = TempDir::new("lint-scopes");
        dir.write(
            "ridl.toml",
            "[workspace]\nmembers = [\"a\", \"b\"]\n\n[lints]\nmissing-timing = \"deny\"\nshared-error-type = \"allow\"\n",
        );
        dir.write(
            "a/ridl.toml",
            "[package]\nname = \"a\"\nversion = \"1.0.0\"\n\n[lints]\nmissing-timing = \"warn\"\n",
        );
        let a_file = dir.write("a/a.typl", "package a\ntype A: m\n");
        dir.write(
            "b/ridl.toml",
            "[package]\nname = \"b\"\nversion = \"1.0.0\"\n",
        );
        let b_file = dir.write("b/b.typl", "package b\ntype B: s\n");

        let mut db = RidlDatabase::default();
        let loaded =
            load_workspace(&mut db, dir.path(), TEST_RELEASE).expect("the workspace loads");
        assert_eq!(loaded.diagnostics, Vec::new(), "a clean workspace");

        let missing_timing = lint_by_name("missing-timing").expect("missing-timing is a lint");
        let shared_error_type =
            lint_by_name("shared-error-type").expect("shared-error-type is a lint");
        let levels = |path: &Path| {
            loaded
                .lints
                .for_path(path)
                .unwrap_or_else(|| panic!("`{}` is in a scope", path.display()))
        };

        let in_a = levels(&a_file);
        assert_eq!(in_a.level(missing_timing), Some(LintLevel::Warn));
        assert_eq!(in_a.level(shared_error_type), Some(LintLevel::Allow));
        assert_eq!(levels(&b_file).level(missing_timing), Some(LintLevel::Deny));
        let root = levels(&dir.path().join("ridl.toml"));
        assert_eq!(root.level(missing_timing), Some(LintLevel::Deny));
        assert_eq!(root.level(shared_error_type), Some(LintLevel::Allow));
        assert_eq!(
            levels(&dir.path().join("a/ridl.toml")).level(missing_timing),
            Some(LintLevel::Warn),
        );

        // The path the loader recorded for the member file, not one built by
        // hand, is in the member's scope.
        let packages = loaded.workspace.packages(&db).clone();
        let a = packages
            .iter()
            .find(|p| p.name(&db) == "a")
            .expect("member a loads");
        let recorded = a.files(&db)[0].path(&db).clone();
        assert_eq!(
            levels(Path::new(&recorded)).level(missing_timing),
            Some(LintLevel::Warn),
            "the recorded path `{recorded}` resolves to the member's scope",
        );
    }

    /// A manifest diagnostic's file path resolves to the scope of the
    /// manifest's own directory, so a member's `[lints]` table sets the level
    /// of the MANI-010 it causes (ADR-0024 decision 11).
    #[test]
    fn a_member_manifest_diagnostic_is_in_the_member_scope() {
        let dir = TempDir::new("lint-scope-manifest");
        dir.write(
            "ridl.toml",
            "[workspace]\nmembers = [\"a\"]\n\n[lints]\nunknown-lint = \"deny\"\n",
        );
        dir.write(
            "a/ridl.toml",
            "[package]\nname = \"a\"\nversion = \"1.0.0\"\n\n[lints]\nunknown-lint = \"allow\"\nnope = \"warn\"\n",
        );
        dir.write("a/a.typl", "package a\ntype A: m\n");

        let mut db = RidlDatabase::default();
        let loaded =
            load_workspace(&mut db, dir.path(), TEST_RELEASE).expect("the workspace loads");
        assert_eq!(codes(&loaded.diagnostics), vec!["MANI-010"]);
        let unknown_lint = lint_by_name("unknown-lint").expect("unknown-lint is a lint");
        let path = loaded
            .sources
            .path(loaded.diagnostics[0].primary.file)
            .expect("the manifest has a path");
        assert_eq!(
            loaded
                .lints
                .for_path(Path::new(path))
                .expect("the member manifest is in a scope")
                .level(unknown_lint),
            Some(LintLevel::Allow),
            "the recorded manifest path `{path}` resolves to the member's scope",
        );

        let mut diagnostics = loaded.diagnostics.clone();
        apply_lint_levels(&mut diagnostics, &loaded.sources, &loaded.lints);
        assert_eq!(
            diagnostics,
            Vec::new(),
            "`unknown-lint = \"allow\"` silences the MANI-010"
        );
    }

    /// A standalone package gets one scope for its directory, which covers
    /// every package in its tree; single-file mode gets none.
    #[test]
    fn standalone_lint_scope_covers_the_tree_and_single_file_has_none() {
        let dir = TempDir::new("lint-scope-standalone");
        dir.write(
            "ridl.toml",
            "[package]\nname = \"veh.common\"\nversion = \"1.0.0\"\n\n[lints]\nmissing-timing = \"deny\"\n",
        );
        let top = dir.write("a.typl", "package veh.common\ntype A: m\n");
        let nested = dir.write("sub/s.typl", "package veh.common.sub\ntype S: s\n");

        let mut db = RidlDatabase::default();
        let loaded =
            load_workspace(&mut db, dir.path(), TEST_RELEASE).expect("the package tree loads");
        assert_eq!(loaded.diagnostics, Vec::new());
        let missing_timing = lint_by_name("missing-timing").expect("missing-timing is a lint");
        for path in [&top, &nested] {
            assert_eq!(
                loaded
                    .lints
                    .for_path(path)
                    .unwrap_or_else(|| panic!("`{}` is in a scope", path.display()))
                    .level(missing_timing),
                Some(LintLevel::Deny),
            );
        }

        let bare = TempDir::new("lint-scope-bare");
        let single = bare.write("iface.ridl", "package solo\ntype A: m\n");
        let mut single_db = RidlDatabase::default();
        let single_loaded =
            load_workspace(&mut single_db, &single, TEST_RELEASE).expect("single-file mode loads");
        assert!(
            single_loaded.lints.for_path(&single).is_none(),
            "single-file mode has no lint scope",
        );
    }

    /// (e) A member manifest that declares `[workspace]` is a nested
    /// workspace: MANI-004, and the member loads nothing.
    #[test]
    fn mani_004_on_a_nested_workspace_member() {
        let dir = TempDir::new("nested");
        dir.write(
            "ridl.toml",
            "[workspace]\nmembers = [\"m-bad\", \"m-good\"]\n",
        );
        let bad_text = "[workspace]\nmembers = []\n";
        let bad_path = dir.write("m-bad/ridl.toml", bad_text);
        dir.write(
            "m-good/ridl.toml",
            "[package]\nname = \"veh.good\"\nversion = \"1.0.0\"\n",
        );
        dir.write("m-good/good.typl", "package veh.good\ntype A: m\n");

        let mut db = RidlDatabase::default();
        let mut loaded =
            load_workspace(&mut db, dir.path(), TEST_RELEASE).expect("the workspace loads");
        assert_eq!(codes(&loaded.diagnostics), vec!["MANI-004"]);

        let diag = &loaded.diagnostics[0];
        assert_eq!(diag.severity, Severity::Error);
        assert_eq!(
            diag.primary.file,
            loaded.sources.file_id(&path_string(&bad_path), bad_text),
            "the span points into the member's own manifest",
        );
        assert_eq!(
            diag.primary.range,
            byte_range(0, "[workspace]".len()),
            "the span is the `[workspace]` section header",
        );

        let packages = loaded.workspace.packages(&db).clone();
        let names: Vec<String> = packages.iter().map(|p| p.name(&db).clone()).collect();
        assert_eq!(names, vec!["veh.good"], "the nested member loads nothing");
    }

    /// A workspace member path with no manifest is MANI-008 and skipped; the
    /// rest of the workspace still loads.
    #[test]
    fn mani_008_on_a_missing_member_directory() {
        let dir = TempDir::new("missing-member");
        dir.write(
            "ridl.toml",
            "[workspace]\nmembers = [\"m-gone\", \"m-good\"]\n",
        );
        dir.write(
            "m-good/ridl.toml",
            "[package]\nname = \"veh.good\"\nversion = \"1.0.0\"\n",
        );
        dir.write("m-good/good.typl", "package veh.good\ntype A: m\n");

        let mut db = RidlDatabase::default();
        let loaded =
            load_workspace(&mut db, dir.path(), TEST_RELEASE).expect("the workspace loads");
        assert_eq!(codes(&loaded.diagnostics), vec!["MANI-008"]);
        assert_eq!(loaded.diagnostics[0].severity, Severity::Error);
        assert!(loaded.diagnostics[0].message.contains("m-gone"));

        let packages = loaded.workspace.packages(&db).clone();
        assert_eq!(packages.len(), 1);
        assert_eq!(packages[0].name(&db).as_str(), "veh.good");
    }

    #[test]
    fn mani_008_on_a_regular_file_member() {
        let dir = TempDir::new("file-member");
        dir.write("ridl.toml", "[workspace]\nmembers = [\"m\", \"good\"]\n");
        dir.write("m", "a regular file\n");
        dir.write(
            "good/ridl.toml",
            "[package]\nname = \"veh.good\"\nversion = \"1.0.0\"\n",
        );
        dir.write("good/good.typl", "package veh.good\ntype A: m\n");

        let mut db = RidlDatabase::default();
        let result = load_workspace(&mut db, dir.path(), TEST_RELEASE);
        assert!(
            result.is_ok(),
            "the workspace must load: {:?}",
            result.as_ref().err(),
        );
        let loaded = result.unwrap();
        assert_eq!(codes(&loaded.diagnostics), vec!["MANI-008"]);
        assert_eq!(loaded.diagnostics[0].severity, Severity::Error);
        assert_eq!(
            loaded.diagnostics[0].message,
            "workspace member `m` has no `ridl.toml`",
        );

        let packages = loaded.workspace.packages(&db);
        assert_eq!(packages.len(), 1);
        assert_eq!(packages[0].name(&db).as_str(), "veh.good");
    }

    /// A subdirectory of a package root is its own package, named by its
    /// directory path relative to the manifest root (ADR-0002 §1); every
    /// package in the tree carries the governing manifest's `[imports]`.
    #[test]
    fn a_subdirectory_is_its_own_package_named_by_its_path() {
        let dir = TempDir::new("subdir");
        dir.write(
            "ridl.toml",
            "[package]\nname = \"veh.common\"\nversion = \"1.0.0\"\n\n[imports]\n\"some.dep\" = \"https://registry.example.com/some/dep@v1.0.0\"\n",
        );
        dir.write("a.typl", "package veh.common\ntype A: m\n");
        dir.write("types/t.typl", "package veh.common.types\ntype T: s\n");

        let mut db = RidlDatabase::default();
        let loaded =
            load_workspace(&mut db, dir.path(), TEST_RELEASE).expect("the package tree loads");
        assert_eq!(loaded.diagnostics, Vec::new());

        let packages = loaded.workspace.packages(&db).clone();
        let names: Vec<String> = packages.iter().map(|p| p.name(&db).clone()).collect();
        assert_eq!(names, vec!["veh.common", "veh.common.types"]);
        for package in &packages {
            assert_eq!(
                package.imports(&db).get("some.dep").map(String::as_str),
                Some("https://registry.example.com/some/dep@v1.0.0"),
                "every package in the manifest's tree carries its `[imports]`",
            );
        }
        assert_eq!(
            loaded.workspace.imports(&db),
            &BTreeMap::new(),
            "a standalone load leaves the workspace map empty",
        );
    }

    /// A package directory may mix `.typl` and `.ridl`
    /// files — `.ridl` is accepted everywhere `.typl` is, under the same
    /// package↔directory law.
    #[test]
    fn a_package_directory_mixes_typl_and_ridl_files() {
        let dir = TempDir::new("mixed");
        dir.write("ridl.toml", PACKAGE_MANIFEST);
        dir.write("a.typl", "package veh.common\ntype A: m\n");
        dir.write("b.ridl", "package veh.common\ntype B: s\n");

        let mut db = RidlDatabase::default();
        let loaded = load_workspace(&mut db, dir.path(), TEST_RELEASE).expect("the package loads");
        assert_eq!(loaded.diagnostics, Vec::new(), "a clean mixed package");

        let packages = loaded.workspace.packages(&db).clone();
        assert_eq!(packages.len(), 1, "one package directory, one package");
        let files = packages[0].files(&db).clone();
        assert_eq!(files.len(), 2, "both the .typl and the .ridl file load");
        for file in &files {
            assert_eq!(
                parse_file(&db, *file).errors(),
                &[],
                "both files parse clean"
            );
        }
        assert!(files.iter().any(|f| f.path(&db).ends_with("a.typl")));
        assert!(files.iter().any(|f| f.path(&db).ends_with("b.ridl")));
    }

    /// A package directory loads its `.rsdl` files beside its `.typl` and
    /// `.ridl` files (rsdl reference §2: a package may hold all three), each
    /// parsed under the profile its extension selects.
    #[test]
    fn a_package_directory_loads_its_rsdl_files() {
        let dir = TempDir::new("rsdl");
        dir.write("ridl.toml", PACKAGE_MANIFEST);
        dir.write("a.typl", "package veh.common\ntype A: m\n");
        dir.write("b.ridl", "package veh.common\ntype B: s\n");
        dir.write("c.rsdl", "package veh.common\n");

        let mut db = RidlDatabase::default();
        let loaded = load_workspace(&mut db, dir.path(), TEST_RELEASE).expect("the package loads");
        assert_eq!(loaded.diagnostics, Vec::new(), "a clean mixed package");

        let packages = loaded.workspace.packages(&db).clone();
        assert_eq!(packages.len(), 1, "one package directory, one package");
        let files = packages[0].files(&db).clone();
        let paths: Vec<&str> = files.iter().map(|f| f.path(&db).as_str()).collect();
        assert_eq!(files.len(), 3, "the .rsdl file loads too: {paths:?}");
        let rsdl = files
            .iter()
            .find(|f| f.path(&db).ends_with("c.rsdl"))
            .expect("the .rsdl file is a package file");
        assert_eq!(
            crate::db::profile_of_path(rsdl.path(&db)),
            ridl_syntax::Profile::Rsdl
        );
        assert_eq!(
            parse_file(&db, *rsdl).errors(),
            &[],
            "the .rsdl file parses clean"
        );
    }

    /// Single-file mode accepts a bare `.ridl` entry, like a bare `.typl`.
    #[test]
    fn single_file_mode_accepts_a_bare_ridl_entry() {
        let dir = TempDir::new("single-ridl");
        let path = dir.write("iface.ridl", "package veh.iface\ntype A: m\n");

        let mut db = RidlDatabase::default();
        let loaded = load_workspace(&mut db, &path, TEST_RELEASE).expect("single-file mode loads");
        assert_eq!(loaded.diagnostics, Vec::new(), "exempt from TYPL-002");

        let packages = loaded.workspace.packages(&db).clone();
        assert_eq!(packages.len(), 1, "one synthetic package");
        assert_eq!(
            packages[0].name(&db).as_str(),
            "veh.iface",
            "named from the file's declared package",
        );
    }

    #[test]
    fn every_package_of_a_tree_carries_the_manifest_name_as_its_unit() {
        let dir = TempDir::new("unit-tree");
        dir.write(
            "ridl.toml",
            "[package]\nname = \"veh.hmi\"\nversion = \"1.0.0\"\n",
        );
        dir.write("hmi.ridl", "package veh.hmi\ntype A: m\n");
        dir.write("cluster/speed.ridl", "package veh.hmi.cluster\ntype S: m\n");

        let mut db = RidlDatabase::default();
        let loaded =
            load_workspace(&mut db, dir.path(), TEST_RELEASE).expect("the package tree loads");
        assert_eq!(loaded.diagnostics, Vec::new());

        let packages = loaded.workspace.packages(&db).clone();
        assert_eq!(packages.len(), 2);
        for package in &packages {
            assert_eq!(package.unit(&db).as_str(), "veh.hmi");
        }
        assert_eq!(
            loaded.units,
            BTreeMap::from([("veh.hmi".to_string(), dir.path().to_path_buf())]),
        );
    }

    #[test]
    fn a_workspace_member_is_a_unit_and_the_root_is_not() {
        let dir = TempDir::new("unit-members");
        dir.write("ridl.toml", "[workspace]\nmembers = [\"a\", \"b\"]\n");
        dir.write(
            "a/ridl.toml",
            "[package]\nname = \"x.a\"\nversion = \"1.0.0\"\n",
        );
        dir.write("a/a.ridl", "package x.a\ntype A: m\n");
        dir.write(
            "b/ridl.toml",
            "[package]\nname = \"x.b\"\nversion = \"1.0.0\"\n",
        );
        dir.write("b/b.ridl", "package x.b\ntype B: m\n");

        let mut db = RidlDatabase::default();
        let loaded =
            load_workspace(&mut db, dir.path(), TEST_RELEASE).expect("the workspace loads");
        assert_eq!(loaded.diagnostics, Vec::new());

        assert_eq!(
            loaded.units,
            BTreeMap::from([
                ("x.a".to_string(), dir.path().join("a")),
                ("x.b".to_string(), dir.path().join("b")),
            ]),
        );
        let units: Vec<String> = loaded
            .workspace
            .packages(&db)
            .iter()
            .map(|p| p.unit(&db).clone())
            .collect();
        assert_eq!(units, vec!["x.a", "x.b"]);
    }

    #[test]
    fn a_single_file_is_its_own_unit() {
        let dir = TempDir::new("unit-single");
        let path = dir.write("p.ridl", "package p\ntype A: m\n");

        let mut db = RidlDatabase::default();
        let loaded = load_workspace(&mut db, &path, TEST_RELEASE).expect("single-file mode loads");
        assert_eq!(loaded.diagnostics, Vec::new());

        let packages = loaded.workspace.packages(&db).clone();
        assert_eq!(packages.len(), 1);
        assert_eq!(packages[0].unit(&db).as_str(), "p");
        assert_eq!(
            loaded.units,
            BTreeMap::from([("p".to_string(), dir.path().to_path_buf())]),
        );
    }

    /// A symlinked directory is not followed by the tree walk — following it
    /// could revisit the tree in a cycle and duplicate packages endlessly.
    #[cfg(unix)]
    #[test]
    fn a_symlinked_directory_is_not_followed() {
        let dir = TempDir::new("symlink");
        dir.write("ridl.toml", PACKAGE_MANIFEST);
        dir.write("a.typl", "package veh.common\ntype A: m\n");
        // A symlink pointing back at the package root: a cycle.
        std::os::unix::fs::symlink(dir.path(), dir.path().join("loop"))
            .expect("create the directory symlink");

        let mut db = RidlDatabase::default();
        let loaded = load_workspace(&mut db, dir.path(), TEST_RELEASE).expect("the package loads");
        assert_eq!(loaded.diagnostics, Vec::new());

        let packages = loaded.workspace.packages(&db).clone();
        assert_eq!(packages.len(), 1, "the symlink cycle adds no packages");
        assert_eq!(packages[0].name(&db).as_str(), "veh.common");
    }

    /// Control for the remote-unit skip: a local package keeps reading an
    /// AppleDouble-named file, so `._x.typl` with invalid UTF-8 is reported.
    #[test]
    fn a_local_appledouble_named_file_is_still_read() {
        let dir = TempDir::new("local-appledouble");
        dir.write("ridl.toml", PACKAGE_MANIFEST);
        dir.write("a.typl", "package veh.common\ntype A: m\n");
        fs::write(dir.path().join("._x.typl"), [0xFF, 0xFE, 0x00, 0x9F])
            .expect("write the non-UTF8 fixture");

        let mut db = RidlDatabase::default();
        let loaded = load_workspace(&mut db, dir.path(), TEST_RELEASE).expect("the load continues");
        assert_eq!(loaded.diagnostics.len(), 1, "{:?}", loaded.diagnostics);
        assert!(loaded.diagnostics[0].message.contains("not valid UTF-8"));
        assert!(loaded.diagnostics[0].message.contains("._x.typl"));
    }

    /// A `.typl` file that is not valid UTF-8 becomes a diagnostic and is
    /// skipped; the rest of the package still loads (ADR-0004 §5 — never a
    /// hard error for content problems).
    #[test]
    fn a_non_utf8_file_is_reported_and_skipped() {
        let dir = TempDir::new("non-utf8");
        dir.write("ridl.toml", PACKAGE_MANIFEST);
        dir.write("a.typl", "package veh.common\ntype A: m\n");
        fs::write(dir.path().join("bad.typl"), [0xFF, 0xFE, 0x00, 0x9F])
            .expect("write the non-UTF8 fixture");

        let mut db = RidlDatabase::default();
        let loaded = load_workspace(&mut db, dir.path(), TEST_RELEASE).expect("the load continues");
        assert_eq!(loaded.diagnostics.len(), 1);
        assert!(
            loaded.diagnostics[0].message.contains("UTF-8"),
            "the diagnostic names the encoding problem",
        );

        let packages = loaded.workspace.packages(&db).clone();
        assert_eq!(packages.len(), 1);
        let files = packages[0].files(&db).clone();
        assert_eq!(files.len(), 1, "only the valid file loads");
        assert!(files[0].path(&db).ends_with("a.typl"));
    }

    /// (g) Single-file mode: a bare `.typl` file with no manifest up the tree
    /// loads as one synthetic package named from its declared package, exempt
    /// from TYPL-002. The walking-skeleton fixture is the contract input.
    #[test]
    fn single_file_mode_loads_the_e0_fixture() {
        let fixture = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../ridl-syntax/fixtures/walking_skeleton.typl",
        );
        let text = fs::read_to_string(fixture).expect("the walking-skeleton fixture exists");
        assert!(
            text.contains("package fixtures"),
            "the fixture declares `package fixtures`",
        );

        // Copied into an empty temp dir so no manifest exists up the tree —
        // and the directory name never matches the declared package, which
        // proves the TYPL-002 exemption.
        let dir = TempDir::new("single-file");
        let path = dir.write("walking_skeleton.typl", &text);

        let mut db = RidlDatabase::default();
        let loaded = load_workspace(&mut db, &path, TEST_RELEASE).expect("single-file mode loads");
        assert_eq!(loaded.diagnostics, Vec::new(), "exempt from TYPL-002");

        let packages = loaded.workspace.packages(&db).clone();
        assert_eq!(packages.len(), 1, "one synthetic package");
        assert_eq!(
            packages[0].name(&db).as_str(),
            "fixtures",
            "named from the file's declared package",
        );
        assert_eq!(*packages[0].origin(&db), PackageOrigin::WorkspaceMember);

        let files = packages[0].files(&db).clone();
        assert_eq!(files.len(), 1);
        assert_eq!(
            parse_file(&db, files[0]).errors(),
            &[],
            "the fixture parses clean"
        );
    }

    // --- the interface lock (lock design §2, §8) --------------------------

    const LOCK_TEXT: &str = "\
# interfaces.lock — written by ridl lock; do not edit by hand.
next 3
Cabin 1
service:veh.common.Climate 2
";

    /// A well-formed `interfaces.lock` beside the sources rides on the
    /// package: its path, its text and the parsed table (the text and path
    /// travel so a later checker diagnostic can point into the file).
    #[test]
    fn a_lock_beside_the_sources_rides_on_the_package() {
        let dir = TempDir::new("lock");
        dir.write("ridl.toml", PACKAGE_MANIFEST);
        dir.write("a.ridl", "package veh.common\ntype A: m\n");
        let lock_path = dir.write("interfaces.lock", LOCK_TEXT);

        let mut db = RidlDatabase::default();
        let loaded = load_workspace(&mut db, dir.path(), TEST_RELEASE).expect("the package loads");
        assert_eq!(
            loaded.diagnostics,
            Vec::new(),
            "a well-formed lock draws nothing"
        );

        let packages = loaded.workspace.packages(&db).clone();
        let lock = packages[0]
            .lock(&db)
            .as_ref()
            .expect("the lock rides on the package");
        assert_eq!(lock.path, path_string(&lock_path));
        assert_eq!(lock.text, LOCK_TEXT);
        assert_eq!(lock.lock.next, 3);
        assert_eq!(lock.lock.entries.len(), 2);
        assert_eq!(
            lock.lock.entries[1].key,
            crate::interface_lock::LockKey::Service("veh.common.Climate".to_string())
        );
    }

    #[test]
    fn a_package_with_no_lock_has_none() {
        let dir = TempDir::new("no-lock");
        dir.write("ridl.toml", PACKAGE_MANIFEST);
        dir.write("a.ridl", "package veh.common\ntype A: m\n");

        let mut db = RidlDatabase::default();
        let loaded = load_workspace(&mut db, dir.path(), TEST_RELEASE).expect("the package loads");
        assert_eq!(loaded.diagnostics, Vec::new());
        let packages = loaded.workspace.packages(&db).clone();
        assert_eq!(*packages[0].lock(&db), None);
    }

    /// RIDL-410 is reported on the offending line of the lock file itself,
    /// through the loader's source map (PD-3), and the package then carries
    /// no lock.
    #[test]
    fn a_malformed_lock_is_ridl_410_on_its_own_line() {
        let dir = TempDir::new("bad-lock");
        dir.write("ridl.toml", PACKAGE_MANIFEST);
        dir.write("a.ridl", "package veh.common\ntype A: m\n");
        let text = "# interfaces.lock — written by ridl lock; do not edit by hand.\n\
                    next 2\n\
                    Cabin 1\n\
                    Door 1\n";
        let lock_path = dir.write("interfaces.lock", text);

        let mut db = RidlDatabase::default();
        let loaded = load_workspace(&mut db, dir.path(), TEST_RELEASE).expect("the package loads");
        assert_eq!(codes(&loaded.diagnostics), ["RIDL-410"]);
        let diagnostic = &loaded.diagnostics[0];
        assert_eq!(diagnostic.severity, Severity::Error);
        assert_eq!(
            loaded.sources.path(diagnostic.primary.file),
            Some(path_string(&lock_path).as_str()),
            "the span is in the lock file"
        );
        assert_eq!(loaded.sources.text(diagnostic.primary.file), Some(text));
        let line_start = text
            .find("Door 1")
            .expect("the offending line is in the text");
        assert_eq!(
            diagnostic.primary.range,
            byte_range(line_start, line_start + "Door 1".len()),
            "the span is the offending line"
        );
        assert_eq!(
            diagnostic.message,
            "`interfaces.lock` is malformed: number 1 is on two entries: `Cabin` and `Door` — \
             resolve the conflict or restore the file from version control, then run `ridl lock`"
        );

        let packages = loaded.workspace.packages(&db).clone();
        assert_eq!(
            *packages[0].lock(&db),
            None,
            "a malformed lock does not ride on the package"
        );
    }

    /// The `instances.lock` beside the root manifest is read once for the
    /// workspace: its path, its text and the parsed table, and the directory
    /// `ridl lock` names.
    #[test]
    fn an_instance_lock_beside_the_root_manifest_is_loaded() {
        let dir = TempDir::new("instance-lock");
        dir.write("ridl.toml", PACKAGE_MANIFEST);
        dir.write("a.ridl", "package veh.common\ntype A: m\n");
        let text = "# instances.lock — written by ridl lock; do not edit by hand.\n\
                    next 3\n\
                    veh.Cruise/primary 1\n\
                    veh.Cruise/backup 2\n";
        let lock_path = dir.write("instances.lock", text);

        let mut db = RidlDatabase::default();
        let loaded = load_workspace(&mut db, dir.path(), TEST_RELEASE).expect("the package loads");
        assert_eq!(loaded.diagnostics, Vec::new());
        let lock = loaded.instance_lock.expect("the instance lock is loaded");
        assert_eq!(lock.path, path_string(&lock_path));
        assert_eq!(lock.text, text);
        assert_eq!(lock.lock.next, 3);
        assert_eq!(lock.lock.entries.len(), 2);
        assert_eq!(loaded.instance_lock_dir, dir.path());
    }

    /// A malformed `instances.lock` is RSDL-315 on its own offending line, and
    /// the workspace then has no instance lock.
    #[test]
    fn a_malformed_instance_lock_is_rsdl_315() {
        let dir = TempDir::new("bad-instance-lock");
        dir.write("ridl.toml", PACKAGE_MANIFEST);
        dir.write("a.ridl", "package veh.common\ntype A: m\n");
        let lock_path = dir.write("instances.lock", "next x\n");

        let mut db = RidlDatabase::default();
        let loaded = load_workspace(&mut db, dir.path(), TEST_RELEASE).expect("the package loads");
        assert_eq!(codes(&loaded.diagnostics), ["RSDL-315"]);
        let diagnostic = &loaded.diagnostics[0];
        assert_eq!(diagnostic.severity, Severity::Error);
        assert_eq!(
            loaded.sources.path(diagnostic.primary.file),
            Some(path_string(&lock_path).as_str()),
            "the span is in the lock file"
        );
        assert!(
            diagnostic
                .message
                .starts_with("`instances.lock` is malformed: "),
            "{}",
            diagnostic.message
        );
        assert!(loaded.instance_lock.is_none());
    }

    /// PD-3: an empty lock file, which has no `next` line, is reported at
    /// 0..0 of the file.
    #[test]
    fn an_empty_lock_is_ridl_410_at_the_start_of_the_file() {
        let dir = TempDir::new("empty-lock");
        dir.write("ridl.toml", PACKAGE_MANIFEST);
        dir.write("a.ridl", "package veh.common\ntype A: m\n");
        dir.write("interfaces.lock", "");

        let mut db = RidlDatabase::default();
        let loaded = load_workspace(&mut db, dir.path(), TEST_RELEASE).expect("the package loads");
        assert_eq!(codes(&loaded.diagnostics), ["RIDL-410"]);
        assert_eq!(loaded.diagnostics[0].primary.range, byte_range(0, 0));
        assert!(
            loaded.diagnostics[0].message.contains("no `next` line"),
            "got: {}",
            loaded.diagnostics[0].message
        );
    }

    /// A lock file that is not valid UTF-8 is RIDL-410 at 0..0 too — the
    /// treatment the loader gives a source file that is not valid UTF-8.
    #[test]
    fn a_lock_that_is_not_utf8_is_ridl_410() {
        let dir = TempDir::new("binary-lock");
        dir.write("ridl.toml", PACKAGE_MANIFEST);
        dir.write("a.ridl", "package veh.common\ntype A: m\n");
        fs::write(dir.path().join("interfaces.lock"), [0xff, 0xfe, b'\n'])
            .expect("write the bytes");

        let mut db = RidlDatabase::default();
        let loaded = load_workspace(&mut db, dir.path(), TEST_RELEASE).expect("the package loads");
        assert_eq!(codes(&loaded.diagnostics), ["RIDL-410"]);
        assert!(
            loaded.diagnostics[0].message.contains("not valid UTF-8"),
            "got: {}",
            loaded.diagnostics[0].message
        );
        assert_eq!(loaded.diagnostics[0].primary.range, byte_range(0, 0));
        let packages = loaded.workspace.packages(&db).clone();
        assert_eq!(*packages[0].lock(&db), None);
    }

    /// PD-8: a bare `.ridl` file with no manifest reads `interfaces.lock`
    /// from the file's directory.
    #[test]
    fn single_file_mode_reads_the_lock_beside_the_file() {
        let dir = TempDir::new("single-lock");
        let path = dir.write("iface.ridl", "package veh.iface\ntype A: m\n");
        dir.write("interfaces.lock", LOCK_TEXT);

        let mut db = RidlDatabase::default();
        let loaded = load_workspace(&mut db, &path, TEST_RELEASE).expect("single-file mode loads");
        assert_eq!(loaded.diagnostics, Vec::new());
        let packages = loaded.workspace.packages(&db).clone();
        let lock = packages[0]
            .lock(&db)
            .as_ref()
            .expect("the lock rides on the synthetic package");
        assert_eq!(lock.lock.next, 3);
    }

    /// The file is per unit: every package of the unit carries the lock of the
    /// manifest directory.
    #[test]
    fn every_package_of_a_unit_carries_the_lock_of_the_manifest_directory() {
        let dir = TempDir::new("unit-lock");
        dir.write(
            "ridl.toml",
            "[package]\nname = \"veh.hmi\"\nversion = \"1.0.0\"\n",
        );
        dir.write("hmi.ridl", "package veh.hmi\ntype A: m\n");
        let lock_path = dir.write("interfaces.lock", "next 1\n");
        dir.write("cluster/speed.ridl", "package veh.hmi.cluster\ntype B: m\n");

        let mut db = RidlDatabase::default();
        let loaded = load_workspace(&mut db, dir.path(), TEST_RELEASE).expect("the tree loads");
        assert_eq!(loaded.diagnostics, Vec::new());
        let packages = loaded.workspace.packages(&db).clone();
        assert_eq!(packages.len(), 2);
        for package in &packages {
            let lock = package
                .lock(&db)
                .as_ref()
                .unwrap_or_else(|| panic!("`{}` has the unit's lock", package.name(&db)));
            assert_eq!(lock.path, path_string(&lock_path));
        }
    }

    /// Only the lock beside the manifest is read: a lock in a subdirectory is
    /// ignored, even a malformed one, and reported as a warning.
    #[test]
    fn a_lock_in_a_subdirectory_is_not_read() {
        let dir = TempDir::new("subdir-lock-ignored");
        dir.write(
            "ridl.toml",
            "[package]\nname = \"veh.hmi\"\nversion = \"1.0.0\"\n",
        );
        dir.write("hmi.ridl", "package veh.hmi\ntype A: m\n");
        dir.write("cluster/speed.ridl", "package veh.hmi.cluster\ntype B: m\n");
        let ignored = dir.write("cluster/interfaces.lock", "x");

        let mut db = RidlDatabase::default();
        let loaded = load_workspace(&mut db, dir.path(), TEST_RELEASE).expect("the tree loads");
        assert_eq!(codes(&loaded.diagnostics), vec!["RIDL-416"]);
        let diag = &loaded.diagnostics[0];
        assert_eq!(diag.severity, Severity::Warning);
        assert_eq!(
            loaded.sources.path(diag.primary.file),
            Some(path_string(&ignored).as_str())
        );
        assert_eq!(diag.primary.range, byte_range(0, 0));
        assert!(diag.message.contains("unit `veh.hmi`"), "{}", diag.message);
        let packages = loaded.workspace.packages(&db).clone();
        assert_eq!(packages.len(), 2);
        for package in &packages {
            assert_eq!(*package.lock(&db), None);
        }
    }

    /// The paths of the files the loaded packages compile, as strings.
    fn compiled_paths(db: &RidlDatabase, loaded: &LoadedWorkspace) -> Vec<String> {
        loaded
            .workspace
            .packages(db)
            .iter()
            .flat_map(|package| package.files(db).iter().map(|file| file.path(db).clone()))
            .collect()
    }

    /// A `.rxdl` file in a package directory draws one RIDL-417 warning per
    /// file, anchored on the file, and is not compiled.
    #[test]
    fn a_rxdl_file_is_reported_and_not_compiled() {
        let dir = TempDir::new("rxdl-on-disk");
        dir.write(
            "ridl.toml",
            "[package]\nname = \"veh.hmi\"\nversion = \"1.0.0\"\n",
        );
        dir.write("hmi.ridl", "package veh.hmi\ntype A: m\n");
        let top = dir.write("hmi.rxdl", "package veh.hmi\ntype B: m\n");
        let beside = dir.write("menu.rxdl", "package veh.hmi\ntype C: m\n");
        let nested = dir.write("cluster/speed.rxdl", "package veh.hmi.cluster\n");

        let mut db = RidlDatabase::default();
        let loaded = load_workspace(&mut db, dir.path(), TEST_RELEASE).expect("the tree loads");
        assert_eq!(
            codes(&loaded.diagnostics),
            vec!["RIDL-417", "RIDL-417", "RIDL-417"]
        );
        let mut anchored: Vec<_> = loaded
            .diagnostics
            .iter()
            .map(|diag| {
                assert_eq!(diag.severity, Severity::Warning);
                assert_eq!(diag.primary.range, byte_range(0, 0));
                loaded.sources.path(diag.primary.file).map(str::to_string)
            })
            .collect();
        anchored.sort();
        let mut expected = vec![
            Some(path_string(&nested)),
            Some(path_string(&top)),
            Some(path_string(&beside)),
        ];
        expected.sort();
        assert_eq!(anchored, expected);
        assert_eq!(
            compiled_paths(&db, &loaded),
            vec![path_string(&dir.path().join("hmi.ridl"))]
        );
    }

    /// An overlay keyed to a `.rxdl` path draws the same warning, once for
    /// the file whether or not the file is on disk, and is not compiled.
    #[test]
    fn a_rxdl_overlay_is_reported_and_not_compiled() {
        let (dir, typl) = overlay_fixture();
        let on_disk = dir.write("p/b.rxdl", "package p\n");
        let added = dir.path().join("p/c.rxdl");
        let mut db = RidlDatabase::default();
        let result = load_workspace_with(
            &mut db,
            &dir.path().join("p"),
            &[
                overlay(on_disk.clone(), "package p\n"),
                overlay(added.clone(), "package p\n"),
            ],
            TEST_RELEASE,
        );
        assert!(
            result.is_ok(),
            "a `.rxdl` overlay is accepted: {:?}",
            result.err()
        );
        let loaded = result.unwrap();
        assert_eq!(codes(&loaded.diagnostics), vec!["RIDL-417", "RIDL-417"]);
        let anchored: Vec<_> = loaded
            .diagnostics
            .iter()
            .map(|diag| loaded.sources.path(diag.primary.file).map(str::to_string))
            .collect();
        assert_eq!(
            anchored,
            vec![Some(path_string(&on_disk)), Some(path_string(&added))]
        );
        assert_eq!(compiled_paths(&db, &loaded), vec![path_string(&typl)]);
    }

    /// A `.rmdl` file in a package directory, on disk or as an overlay, draws
    /// RIDL-417 on the file, as a `.rxdl` file does, and is not compiled.
    #[test]
    fn a_rmdl_file_is_reported_and_not_compiled() {
        let (dir, typl) = overlay_fixture();
        let on_disk = dir.write("p/b.rmdl", "package p\n");
        let added = dir.path().join("p/c.rmdl");
        let mut db = RidlDatabase::default();
        let loaded = load_workspace_with(
            &mut db,
            &dir.path().join("p"),
            &[overlay(added.clone(), "package p\n")],
            TEST_RELEASE,
        )
        .expect("a `.rmdl` overlay is accepted");
        assert_eq!(codes(&loaded.diagnostics), vec!["RIDL-417", "RIDL-417"]);
        let anchored: Vec<_> = loaded
            .diagnostics
            .iter()
            .map(|diag| {
                assert_eq!(diag.severity, Severity::Warning);
                assert!(
                    diag.message.contains("is a `.rmdl` file; the rmdl profile"),
                    "{}",
                    diag.message
                );
                loaded.sources.path(diag.primary.file).map(str::to_string)
            })
            .collect();
        assert_eq!(
            anchored,
            vec![Some(path_string(&on_disk)), Some(path_string(&added))]
        );
        assert_eq!(compiled_paths(&db, &loaded), vec![path_string(&typl)]);
    }

    /// The RIDL-417 span of a `.rxdl` overlay points into the overlay text,
    /// not into the text on disk.
    #[test]
    fn a_rxdl_overlay_interns_the_overlay_text() {
        let (dir, _) = overlay_fixture();
        let on_disk = dir.write("p/b.rxdl", "package p\n");
        let text = "package p\n// unsaved\n";
        let mut db = RidlDatabase::default();
        let loaded = load_workspace_with(
            &mut db,
            &dir.path().join("p"),
            &[overlay(on_disk.clone(), text)],
            TEST_RELEASE,
        )
        .expect("the overlay is accepted");
        assert_eq!(codes(&loaded.diagnostics), vec!["RIDL-417"]);
        assert_eq!(
            loaded.sources.text(loaded.diagnostics[0].primary.file),
            Some(text)
        );
    }

    /// Without an overlay the RIDL-417 span is interned with no text: the
    /// span is empty, so the file on disk is not read.
    #[test]
    fn a_rxdl_file_on_disk_interns_no_text() {
        let (dir, _) = overlay_fixture();
        dir.write("p/b.rxdl", "package p\n");
        let mut db = RidlDatabase::default();
        let loaded =
            load_workspace(&mut db, &dir.path().join("p"), TEST_RELEASE).expect("the tree loads");
        assert_eq!(codes(&loaded.diagnostics), vec!["RIDL-417"]);
        assert_eq!(
            loaded.sources.text(loaded.diagnostics[0].primary.file),
            Some("")
        );
    }

    /// A `.rxdl` or `.rmdl` file given as the entry inside a package
    /// directory is not a load error: the package loads, and the file draws
    /// RIDL-417 as the other files of the directory do.
    #[test]
    fn a_rxdl_or_rmdl_entry_in_a_package_directory_is_a_warning() {
        for extension in ["rxdl", "rmdl"] {
            let (dir, typl) = overlay_fixture();
            let entry = dir.write(&format!("p/b.{extension}"), "package p\n");
            let mut db = RidlDatabase::default();
            let loaded = load_workspace(&mut db, &entry, TEST_RELEASE).expect("the package loads");
            assert_eq!(codes(&loaded.diagnostics), vec!["RIDL-417"]);
            assert_eq!(
                loaded.sources.path(loaded.diagnostics[0].primary.file),
                Some(path_string(&entry).as_str())
            );
            assert_eq!(compiled_paths(&db, &loaded), vec![path_string(&typl)]);
        }
    }

    /// RIDL-417 is reported in path order for the files of one directory,
    /// whatever order the files are found in. The new files come from
    /// overlays given in reverse name order, which the loader appends in the
    /// order given, so the found order does not depend on the filesystem.
    #[test]
    fn ridl_417_is_reported_in_path_order() {
        let (dir, _) = overlay_fixture();
        let z = dir.write("p/z.rxdl", "package p\n");
        let y = dir.write("p/y.rmdl", "package p\n");
        let c = dir.path().join("p/c.rxdl");
        let b = dir.path().join("p/b.rmdl");
        let a = dir.path().join("p/a.rxdl");
        let mut db = RidlDatabase::default();
        let loaded = load_workspace_with(
            &mut db,
            &dir.path().join("p"),
            &[
                overlay(c.clone(), "package p\n"),
                overlay(b.clone(), "package p\n"),
                overlay(a.clone(), "package p\n"),
            ],
            TEST_RELEASE,
        )
        .expect("the overlays are accepted");
        let anchored: Vec<_> = loaded
            .diagnostics
            .iter()
            .map(|diag| loaded.sources.path(diag.primary.file).map(str::to_string))
            .collect();
        assert_eq!(
            anchored,
            [&a, &b, &c, &y, &z]
                .map(|path| Some(path_string(path)))
                .to_vec()
        );
    }

    /// A lone `.rxdl` or `.rmdl` entry in single-file mode is a load error
    /// that names the extension: the profile has no implementation, so there
    /// is nothing to compile, and a warning would let a command report
    /// success over an empty build.
    #[test]
    fn a_single_rxdl_or_rmdl_file_is_a_load_error() {
        for extension in ["rxdl", "rmdl"] {
            let dir = TempDir::new("unsupported-single");
            let path = dir.write(&format!("hmi.{extension}"), "package veh.hmi\n");

            let mut db = RidlDatabase::default();
            let error = load_workspace(&mut db, &path, TEST_RELEASE)
                .err()
                .unwrap_or_else(|| panic!("a lone `.{extension}` entry is a load error"));
            assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
            let message = error.to_string();
            assert!(
                message.contains(&format!("`.{extension}` is not a supported")),
                "{message}"
            );
        }
    }

    /// An overlay of a lone `.rxdl` or `.rmdl` entry does not change that:
    /// the entry is still a load error.
    #[test]
    fn a_single_rxdl_or_rmdl_overlay_is_a_load_error() {
        for extension in ["rxdl", "rmdl"] {
            let dir = TempDir::new("unsupported-single-overlay");
            let path = dir.write(&format!("hmi.{extension}"), "package veh.hmi\n");

            let mut db = RidlDatabase::default();
            let result = load_workspace_with(
                &mut db,
                &path,
                &[overlay(path.clone(), "package veh.hmi\ntype B: m\n")],
                TEST_RELEASE,
            );
            let Err(LoadError::Io(error)) = result else {
                panic!("a lone `.{extension}` entry with an overlay is a load error");
            };
            assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
            assert!(
                error
                    .to_string()
                    .contains(&format!("`.{extension}` is not a supported")),
                "{error}"
            );
        }
    }

    // Root discovery from a member (ADR-0002 §4, issue #529).

    const PACKAGE_A: &str = "[package]\nname = \"a\"\nversion = \"1.0.0\"\n";
    const PACKAGE_B: &str = "[package]\nname = \"b\"\nversion = \"1.0.0\"\n";

    #[test]
    fn find_root_walks_from_a_member_to_its_workspace() {
        let dir = TempDir::new("find-root-member");
        dir.write("ridl.toml", "[workspace]\nmembers = [\"a\", \"b\"]\n");
        dir.write("a/ridl.toml", PACKAGE_A);
        dir.write("a/src/a.typl", "package a.src\n");
        dir.write("b/ridl.toml", PACKAGE_B);

        assert_eq!(
            find_root(&dir.path().join("a/src")),
            Some(dir.path().to_path_buf())
        );
        assert_eq!(
            find_root(&dir.path().join("a")),
            Some(dir.path().to_path_buf())
        );
    }

    /// A member listed as `./a/` still names the package directory `a`.
    #[test]
    fn find_root_normalises_the_member_path() {
        let dir = TempDir::new("find-root-normalise");
        dir.write("ridl.toml", "[workspace]\nmembers = [\"./a/\"]\n");
        dir.write("a/ridl.toml", PACKAGE_A);

        assert_eq!(
            find_root(&dir.path().join("a")),
            Some(dir.path().to_path_buf())
        );
    }

    #[test]
    fn find_root_keeps_an_unlisted_package_standalone() {
        let dir = TempDir::new("find-root-unlisted");
        dir.write("ridl.toml", "[workspace]\nmembers = [\"b\"]\n");
        dir.write("a/ridl.toml", PACKAGE_A);
        dir.write("b/ridl.toml", PACKAGE_B);

        assert_eq!(find_root(&dir.path().join("a")), Some(dir.path().join("a")));
    }

    #[test]
    fn find_root_stops_at_the_first_workspace() {
        let dir = TempDir::new("find-root-first-workspace");
        dir.write("ridl.toml", "[workspace]\nmembers = [\"inner/a\"]\n");
        dir.write("inner/ridl.toml", "[workspace]\nmembers = [\"b\"]\n");
        dir.write("inner/a/ridl.toml", PACKAGE_A);

        assert_eq!(
            find_root(&dir.path().join("inner/a")),
            Some(dir.path().join("inner/a"))
        );
    }

    #[test]
    fn find_root_stops_at_a_git_directory() {
        let dir = TempDir::new("find-root-git");
        dir.write("ridl.toml", "[workspace]\nmembers = [\"repo/a\"]\n");
        fs::create_dir_all(dir.path().join("repo/.git")).expect("create .git");
        dir.write("repo/a/ridl.toml", PACKAGE_A);

        assert_eq!(
            find_root(&dir.path().join("repo/a")),
            Some(dir.path().join("repo/a"))
        );
    }

    /// The directory that holds `.git` is still checked for its own
    /// `ridl.toml` before the walk stops.
    #[test]
    fn find_root_checks_the_manifest_beside_a_git_directory() {
        let dir = TempDir::new("find-root-git-root");
        dir.write("ridl.toml", "[workspace]\nmembers = [\"a\"]\n");
        fs::create_dir_all(dir.path().join(".git")).expect("create .git");
        dir.write("a/ridl.toml", PACKAGE_A);

        assert_eq!(
            find_root(&dir.path().join("a")),
            Some(dir.path().to_path_buf())
        );
    }

    /// A manifest above the package that cannot be read stops the walk and is
    /// returned, so the loader reports why.
    #[test]
    fn find_root_returns_an_unreadable_manifest_above_the_package() {
        let dir = TempDir::new("find-root-unreadable");
        fs::write(dir.path().join("ridl.toml"), [0xff, 0xfe]).expect("write the manifest");
        dir.write("a/ridl.toml", PACKAGE_A);

        assert_eq!(
            find_root(&dir.path().join("a")),
            Some(dir.path().to_path_buf())
        );
    }

    #[test]
    fn a_member_manifest_directory_reports_mani_008() {
        let dir = TempDir::new("member-manifest-directory");
        dir.write("ridl.toml", "[workspace]\nmembers = [\"a\"]\n");
        fs::create_dir_all(dir.path().join("a/ridl.toml")).unwrap();
        let result = load_workspace(&mut RidlDatabase::default(), dir.path(), TEST_RELEASE);
        assert!(result.is_ok(), "a non-file manifest produces a diagnostic");
        let loaded = result.unwrap();
        assert_eq!(codes(&loaded.diagnostics), vec!["MANI-008"]);
    }

    #[test]
    fn a_missing_entry_reports_that_it_does_not_exist() {
        let dir = TempDir::new("missing-entry");
        let entry = dir.path().join("missing");
        let result = load_workspace(&mut RidlDatabase::default(), &entry, TEST_RELEASE);
        assert!(result.is_err(), "a missing entry does not load");
        let error = result.err().unwrap();
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
        assert_eq!(
            error.to_string(),
            format!("`{}` does not exist", entry.display())
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_fifo_entry_reports_that_it_does_not_exist() {
        let dir = TempDir::new("fifo-entry");
        let entry = dir.path().join("entry");
        assert!(
            std::process::Command::new("mkfifo")
                .arg(&entry)
                .status()
                .unwrap()
                .success()
        );
        let result = load_workspace(&mut RidlDatabase::default(), &entry, TEST_RELEASE);
        assert!(result.is_err(), "a FIFO entry does not load");
        let error = result.err().unwrap();
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
        assert_eq!(
            error.to_string(),
            format!("`{}` does not exist", entry.display())
        );
    }

    /// An entry below a regular file gives NotADirectory, which is reported as
    /// a missing entry.
    #[cfg(unix)]
    #[test]
    fn an_entry_below_a_regular_file_reports_that_it_does_not_exist() {
        let dir = TempDir::new("entry-below-file");
        let file = dir.write("file", "text");
        let entry = file.join("below");
        let result = load_workspace(&mut RidlDatabase::default(), &entry, TEST_RELEASE);
        assert!(result.is_err(), "an entry below a file does not load");
        let error = result.err().unwrap();
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
        assert_eq!(
            error.to_string(),
            format!("`{}` does not exist", entry.display())
        );
    }

    #[cfg(unix)]
    fn skip_as_root() -> bool {
        let output = std::process::Command::new("id").arg("-u").output().unwrap();
        assert!(output.status.success(), "id -u must succeed");
        let root = String::from_utf8_lossy(&output.stdout).trim() == "0";
        if root {
            eprintln!("skipped: chmod 000 does not restrict root");
        }
        root
    }

    /// Restores permissions before the temporary directory is removed, even on panic.
    #[cfg(unix)]
    struct RestrictedPermissions {
        path: PathBuf,
        permissions: fs::Permissions,
    }

    #[cfg(unix)]
    impl RestrictedPermissions {
        fn new(path: &Path) -> Self {
            use std::os::unix::fs::PermissionsExt;
            let permissions = fs::metadata(path).unwrap().permissions();
            fs::set_permissions(path, fs::Permissions::from_mode(0o000)).unwrap();
            Self {
                path: path.to_path_buf(),
                permissions,
            }
        }
    }

    #[cfg(unix)]
    impl Drop for RestrictedPermissions {
        fn drop(&mut self) {
            fs::set_permissions(&self.path, self.permissions.clone()).expect("restore permissions");
        }
    }

    #[cfg(unix)]
    #[test]
    fn an_unreadable_entry_ancestor_reports_the_path_and_cause() {
        if skip_as_root() {
            return;
        }
        let dir = TempDir::new("unreadable-entry-ancestor");
        let entry = dir
            .write("ancestor/package/ridl.toml", PACKAGE_A)
            .parent()
            .unwrap()
            .to_path_buf();
        let _permissions = RestrictedPermissions::new(&dir.path().join("ancestor"));
        let result = load_workspace(&mut RidlDatabase::default(), &entry, TEST_RELEASE);
        assert!(result.is_err(), "an inaccessible entry does not load");
        let error = result.err().unwrap();
        assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
        let message = error.to_string();
        assert!(message.contains(&entry.display().to_string()), "{message}");
        assert!(message.contains("Permission denied"), "{message}");
        assert!(!message.contains("does not exist"), "{message}");
    }

    #[cfg(unix)]
    #[test]
    fn an_unreadable_member_manifest_reports_the_path_and_cause() {
        if skip_as_root() {
            return;
        }
        let dir = TempDir::new("unreadable-member-manifest");
        dir.write("ridl.toml", "[workspace]\nmembers = [\"a\"]\n");
        let manifest = dir.write("a/ridl.toml", PACKAGE_A);
        let _permissions = RestrictedPermissions::new(&manifest);
        let result = load_workspace(&mut RidlDatabase::default(), dir.path(), TEST_RELEASE);
        assert!(
            result.is_err(),
            "an unreadable member manifest does not load"
        );
        let error = result.err().unwrap();
        assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
        let message = error.to_string();
        assert!(
            message.contains(&manifest.display().to_string()),
            "{message}"
        );
        assert!(message.contains("Permission denied"), "{message}");
        assert!(!message.contains("does not exist"), "{message}");
    }

    /// A member directory that cannot be searched makes the metadata of its
    /// manifest fail with a permission error, which is reported with the path.
    #[cfg(unix)]
    #[test]
    fn an_unsearchable_member_directory_reports_the_path_and_cause() {
        if skip_as_root() {
            return;
        }
        let dir = TempDir::new("unsearchable-member-directory");
        dir.write("ridl.toml", "[workspace]\nmembers = [\"a\"]\n");
        let manifest = dir.write("a/ridl.toml", PACKAGE_A);
        let _permissions = RestrictedPermissions::new(&dir.path().join("a"));
        let result = load_workspace(&mut RidlDatabase::default(), dir.path(), TEST_RELEASE);
        assert!(result.is_err(), "an unsearchable member does not load");
        let error = result.err().unwrap();
        assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
        let message = error.to_string();
        assert!(
            message.contains(&manifest.display().to_string()),
            "{message}"
        );
        assert!(message.contains("Permission denied"), "{message}");
        assert!(!message.contains("does not exist"), "{message}");
    }

    /// A `ridl.toml` that cannot be inspected inside a unit's tree (a symbolic
    /// link loop) is reported with its path and the cause, not skipped as if
    /// the subdirectory held no manifest (driftsys/ridl#1320).
    #[cfg(unix)]
    #[test]
    fn a_nested_manifest_that_cannot_be_inspected_is_reported() {
        let dir = TempDir::new("nested-manifest-loop");
        dir.write("ridl.toml", PACKAGE_A);
        dir.write("a.ridl", "package a\n");
        let sub = dir.path().join("sub");
        fs::create_dir(&sub).unwrap();
        std::os::unix::fs::symlink("ridl.toml", sub.join("ridl.toml")).unwrap();
        let nested = nested_manifest_of(&sub);
        assert!(nested.is_err(), "{nested:?}");
        let result = load_workspace(&mut RidlDatabase::default(), dir.path(), TEST_RELEASE);
        assert!(result.is_err(), "the load reports the manifest");
        let message = result.err().unwrap().to_string();
        assert!(
            message.contains(&format!(
                "cannot read `{}`",
                sub.join("ridl.toml").display()
            )),
            "{message}"
        );
    }

    /// A subdirectory that can be listed but not searched holds entries whose
    /// type cannot be read; the load reports one instead of skipping it.
    #[cfg(unix)]
    #[test]
    fn an_unsearchable_source_subdirectory_is_reported() {
        use std::os::unix::fs::PermissionsExt;
        if skip_as_root() {
            return;
        }
        let dir = TempDir::new("unsearchable-source-subdirectory");
        dir.write("ridl.toml", PACKAGE_A);
        dir.write("a.ridl", "package a\n");
        dir.write("sub/deep/b.ridl", "package a\n");
        let sub = dir.path().join("sub");
        fs::set_permissions(&sub, fs::Permissions::from_mode(0o444)).unwrap();
        let result = load_workspace(&mut RidlDatabase::default(), dir.path(), TEST_RELEASE);
        fs::set_permissions(&sub, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(result.is_err(), "the load reports the subdirectory");
        let message = result.err().unwrap().to_string();
        assert!(message.contains("Permission denied"), "{message}");
        assert!(message.contains(&sub.display().to_string()), "{message}");
    }

    /// An absolute entry is normalised lexically before its ancestors are
    /// searched, as a relative entry is, so `pkg/../other` does not find the
    /// manifest of `pkg` (driftsys/ridl#846).
    #[test]
    fn find_root_normalises_an_absolute_entry_before_the_search() {
        let dir = TempDir::new("find-root-absolute-dotdot");
        dir.write("pkg/ridl.toml", PACKAGE_A);
        dir.write("other/b.ridl", "package other\n");

        assert_eq!(find_root(&dir.path().join("pkg/../other")), None);

        let mut db = RidlDatabase::default();
        let error = load_workspace(&mut db, &dir.path().join("pkg/../other"), TEST_RELEASE)
            .err()
            .expect("an entry outside every package does not load");
        assert!(
            error
                .to_string()
                .contains("no `ridl.toml` found at or above"),
            "{error}"
        );
    }

    /// An absolute entry with `..` that lands inside a package gives the
    /// package directory in its normalised form.
    #[test]
    fn find_root_gives_the_normalised_root_of_an_absolute_entry() {
        let dir = TempDir::new("find-root-absolute-normalised");
        dir.write("pkg/ridl.toml", PACKAGE_A);
        dir.write("pkg/src/a.ridl", "package a.src\n");
        fs::create_dir_all(dir.path().join("pkg/other")).expect("create pkg/other");

        assert_eq!(
            find_root(&dir.path().join("pkg/other/../src")),
            Some(dir.path().join("pkg"))
        );
    }

    /// `up` removes a trailing name per level, gives `.` once the last name
    /// of a relative path is removed, adds `..` once no name is left, and
    /// removes a name from an absolute path the same way.
    #[test]
    fn up_keeps_the_relative_form_of_the_entry() {
        assert_eq!(up(Path::new("members/a"), 2), PathBuf::from("."));
        assert_eq!(up(Path::new("a"), 1), PathBuf::from("."));
        assert_eq!(up(Path::new("a"), 2), PathBuf::from(".."));
        assert_eq!(up(Path::new("."), 2), PathBuf::from("../.."));
        assert_eq!(up(Path::new(""), 1), PathBuf::from(".."));
        assert_eq!(up(Path::new("a/.."), 1), PathBuf::from("a/../.."));
        assert_eq!(up(Path::new("/w/a"), 1), PathBuf::from("/w"));
    }

    #[test]
    fn member_entry_sets_report_scope() {
        let dir = TempDir::new("report-scope");
        dir.write("ridl.toml", "[workspace]\nmembers = [\"a\", \"b\"]\n");
        dir.write("a/ridl.toml", PACKAGE_A);
        dir.write("a/a.typl", "package a\ntype A: integer [0..1]\n");
        dir.write("b/ridl.toml", PACKAGE_B);
        let b_file = dir.write("b/b.typl", "package b\ntype B: integer [0..1]\n");

        let mut db = RidlDatabase::default();
        let loaded = load_workspace(&mut db, &dir.path().join("a"), TEST_RELEASE)
            .expect("the workspace loads");
        assert_eq!(loaded.report_scope, Some(dir.path().join("a")));
        let mut names: Vec<_> = loaded
            .workspace
            .packages(&db)
            .iter()
            .map(|p| p.name(&db).clone())
            .collect();
        names.sort();
        assert_eq!(names, vec!["a", "b"], "both members compile");

        let mut db = RidlDatabase::default();
        let loaded = load_workspace(&mut db, &b_file, TEST_RELEASE).expect("the workspace loads");
        assert_eq!(loaded.report_scope, Some(dir.path().join("b")));

        let mut db = RidlDatabase::default();
        let loaded =
            load_workspace(&mut db, dir.path(), TEST_RELEASE).expect("the workspace loads");
        assert_eq!(loaded.report_scope, None, "the root reports on everything");
    }

    #[test]
    fn codegen_header_is_read_and_normalised() {
        let dir = TempDir::new("codegen-header");
        dir.write(
            "ridl.toml",
            &format!("{PACKAGE_A}\n[codegen]\nheader-file = \"H.txt\"\n"),
        );
        dir.write("a.typl", "package a\ntype A: integer [0..1]\n");
        dir.write("H.txt", "SPDX-License-Identifier: MIT\r\n");
        let mut db = RidlDatabase::default();
        let loaded = load_workspace(&mut db, dir.path(), TEST_RELEASE).expect("the package loads");
        assert!(loaded.diagnostics.is_empty(), "{:?}", loaded.diagnostics);
        assert_eq!(
            loaded.codegen_header.as_deref(),
            Some("SPDX-License-Identifier: MIT")
        );
    }

    #[test]
    fn root_backend_tables_are_carried_out_of_the_load() {
        let dir = TempDir::new("backend-tables");
        dir.write(
            "ridl.toml",
            &format!("{PACKAGE_A}\n[backend.rust]\nencodings = [\"flatbuffers\", \"proto3\"]\n"),
        );
        dir.write("a.typl", "package a\ntype A: integer [0..1]\n");
        let mut db = RidlDatabase::default();
        let loaded = load_workspace(&mut db, dir.path(), TEST_RELEASE).expect("the package loads");
        assert!(loaded.diagnostics.is_empty(), "{:?}", loaded.diagnostics);
        let names: Vec<&str> = loaded.backends["rust"]
            .encodings
            .iter()
            .map(|(name, _)| name.as_str())
            .collect();
        assert_eq!(names, ["flatbuffers", "proto3"]);
    }

    #[test]
    fn a_package_limits_table_is_loaded() {
        let dir = TempDir::new("limits-package");
        dir.write(
            "ridl.toml",
            &format!("{PACKAGE_A}\n[limits]\ndefault = 1024\n"),
        );
        dir.write("a.typl", "package a\ntype A: integer [0..1]\n");
        let mut db = RidlDatabase::default();
        let loaded = load_workspace(&mut db, dir.path(), TEST_RELEASE).expect("the package loads");
        assert!(loaded.diagnostics.is_empty(), "{:?}", loaded.diagnostics);
        let unit = &loaded.unit_limits["a"];
        assert_eq!(
            unit.limits.default.as_ref().map(|d| *d.as_ref()),
            Some(1024)
        );
        assert_eq!(
            loaded.sources.path(unit.manifest),
            Some(path_string(&dir.path().join("ridl.toml")).as_str())
        );
    }

    #[test]
    fn a_member_limits_table_belongs_to_the_member_only() {
        let dir = TempDir::new("limits-member");
        dir.write(
            "ridl.toml",
            "[workspace]\nmembers = [\"m-one\", \"m-two\"]\n\n[limits]\ndefault = 100\n",
        );
        dir.write(
            "m-one/ridl.toml",
            "[package]\nname = \"one\"\nversion = \"1.0.0\"\n\n[limits]\ndefault = 200\n",
        );
        dir.write("m-one/one.typl", "package one\ntype A: integer [0..1]\n");
        dir.write(
            "m-two/ridl.toml",
            "[package]\nname = \"two\"\nversion = \"1.0.0\"\n",
        );
        dir.write("m-two/two.typl", "package two\ntype B: integer [0..1]\n");
        let mut db = RidlDatabase::default();
        let loaded =
            load_workspace(&mut db, dir.path(), TEST_RELEASE).expect("the workspace loads");
        assert!(loaded.diagnostics.is_empty(), "{:?}", loaded.diagnostics);
        let names: Vec<&str> = loaded.unit_limits.keys().map(String::as_str).collect();
        assert_eq!(names, ["one"], "the root's table reaches no member");
        assert_eq!(
            loaded.unit_limits["one"]
                .limits
                .default
                .as_ref()
                .map(|d| *d.as_ref()),
            Some(200)
        );
        assert_eq!(
            loaded.sources.path(loaded.unit_limits["one"].manifest),
            Some(path_string(&dir.path().join("m-one/ridl.toml")).as_str())
        );
    }

    #[test]
    fn no_limits_table_no_entry() {
        let dir = TempDir::new("limits-none");
        dir.write("ridl.toml", PACKAGE_A);
        dir.write("a.typl", "package a\ntype A: integer [0..1]\n");
        let mut db = RidlDatabase::default();
        let loaded = load_workspace(&mut db, dir.path(), TEST_RELEASE).expect("the package loads");
        assert!(loaded.unit_limits.is_empty());
    }

    #[test]
    fn codegen_header_file_missing_is_mani_011() {
        let dir = TempDir::new("codegen-header-missing");
        let manifest = format!("{PACKAGE_A}\n[codegen]\nheader-file = \"nope.txt\"\n");
        dir.write("ridl.toml", &manifest);
        dir.write("a.typl", "package a\ntype A: integer [0..1]\n");
        let mut db = RidlDatabase::default();
        let loaded = load_workspace(&mut db, dir.path(), TEST_RELEASE).expect("the package loads");
        assert_eq!(codes(&loaded.diagnostics), vec!["MANI-011"]);
        let diag = &loaded.diagnostics[0];
        let start = usize::from(diag.primary.range.start());
        let end = usize::from(diag.primary.range.end());
        assert_eq!(&manifest[start..end], "\"nope.txt\"");
        let resolved = dir.path().join("nope.txt");
        assert!(
            diag.message.contains(&resolved.display().to_string()),
            "{}",
            diag.message
        );
        assert_eq!(loaded.codegen_header, None);
    }

    #[test]
    fn codegen_header_file_that_is_not_utf8_is_mani_011() {
        let dir = TempDir::new("codegen-header-not-utf8");
        dir.write(
            "ridl.toml",
            &format!("{PACKAGE_A}\n[codegen]\nheader-file = \"H.txt\"\n"),
        );
        dir.write("a.typl", "package a\ntype A: integer [0..1]\n");
        fs::write(dir.path().join("H.txt"), [0xffu8, 0xfe]).expect("write the header");
        let mut db = RidlDatabase::default();
        let loaded = load_workspace(&mut db, dir.path(), TEST_RELEASE).expect("the package loads");
        assert_eq!(codes(&loaded.diagnostics), vec!["MANI-011"]);
        assert!(
            loaded.diagnostics[0].message.contains("H.txt"),
            "{}",
            loaded.diagnostics[0].message
        );
        assert_eq!(loaded.codegen_header, None);
    }

    #[test]
    fn codegen_header_file_with_a_control_character_is_mani_011() {
        let dir = TempDir::new("codegen-header-control");
        dir.write(
            "ridl.toml",
            &format!("{PACKAGE_A}\n[codegen]\nheader-file = \"H.txt\"\n"),
        );
        dir.write("a.typl", "package a\ntype A: integer [0..1]\n");
        dir.write("H.txt", "A\u{2028}B\u{0}\n");
        let mut db = RidlDatabase::default();
        let loaded = load_workspace(&mut db, dir.path(), TEST_RELEASE).expect("the package loads");
        assert_eq!(codes(&loaded.diagnostics), vec!["MANI-011"]);
        let diag = &loaded.diagnostics[0];
        let manifest = fs::read_to_string(dir.path().join("ridl.toml")).unwrap();
        let start = usize::from(diag.primary.range.start());
        let end = usize::from(diag.primary.range.end());
        assert_eq!(&manifest[start..end], "\"H.txt\"");
        let message = &diag.message;
        assert!(message.contains("control character"), "{message}");
        assert!(message.contains("U+2028"), "{message}");
        assert!(
            message.contains(&dir.path().join("H.txt").display().to_string()),
            "{message}"
        );
        assert_eq!(loaded.codegen_header, None);
    }

    #[test]
    fn codegen_header_file_in_a_member_is_mani_012() {
        let dir = TempDir::new("codegen-header-member");
        dir.write(
            "ridl.toml",
            "[workspace]\nmembers = [\"a\"]\n\n[codegen]\nheader-file = \"H.txt\"\n",
        );
        dir.write("H.txt", "root header\n");
        let member = format!("{PACKAGE_A}\n[codegen]\nheader-file = \"M.txt\"\n");
        dir.write("a/ridl.toml", &member);
        dir.write("a/a.typl", "package a\ntype A: integer [0..1]\n");
        let mut db = RidlDatabase::default();
        let loaded =
            load_workspace(&mut db, dir.path(), TEST_RELEASE).expect("the workspace loads");
        assert_eq!(codes(&loaded.diagnostics), vec!["MANI-012"]);
        let diag = &loaded.diagnostics[0];
        let start = usize::from(diag.primary.range.start());
        let end = usize::from(diag.primary.range.end());
        assert_eq!(&member[start..end], "\"M.txt\"");
        assert_eq!(loaded.codegen_header.as_deref(), Some("root header"));
    }

    #[test]
    fn backend_table_in_member_is_mani_016() {
        let dir = TempDir::new("backend-member");
        dir.write("ridl.toml", "[workspace]\nmembers = [\"a\"]\n");
        let member = format!("{PACKAGE_A}\n[backend.rust]\nencodings = [\"flatbuffers\"]\n");
        dir.write("a/ridl.toml", &member);
        dir.write("a/a.typl", "package a\ntype A: integer [0..1]\n");
        let mut db = RidlDatabase::default();
        let loaded =
            load_workspace(&mut db, dir.path(), TEST_RELEASE).expect("the workspace loads");
        assert_eq!(codes(&loaded.diagnostics), vec!["MANI-016"]);
        let diag = &loaded.diagnostics[0];
        let start = usize::from(diag.primary.range.start());
        let end = usize::from(diag.primary.range.end());
        // The span is the `backend` key of the `[backend.rust]` header.
        assert_eq!(&member[start..end], "backend", "{member}");
    }

    /// A `backend` key of the wrong shape in a member is MANI-015 for the
    /// shape and MANI-016 for the place: the key is not allowed in a member
    /// whatever its value.
    #[test]
    fn backend_of_the_wrong_shape_in_member_is_also_mani_016() {
        let dir = TempDir::new("backend-member-wrong-shape");
        dir.write("ridl.toml", "[workspace]\nmembers = [\"a\"]\n");
        let member = format!("backend = 1\n\n{PACKAGE_A}");
        dir.write("a/ridl.toml", &member);
        dir.write("a/a.typl", "package a\ntype A: integer [0..1]\n");
        let mut db = RidlDatabase::default();
        let loaded =
            load_workspace(&mut db, dir.path(), TEST_RELEASE).expect("the workspace loads");
        assert_eq!(codes(&loaded.diagnostics), vec!["MANI-015", "MANI-016"]);
        let diag = &loaded.diagnostics[1];
        let start = usize::from(diag.primary.range.start());
        let end = usize::from(diag.primary.range.end());
        assert_eq!(&member[start..end], "1", "{member}");
    }

    #[test]
    fn backend_table_at_root_is_not_mani_016() {
        let dir = TempDir::new("backend-root");
        dir.write(
            "ridl.toml",
            "[workspace]\nmembers = [\"a\"]\n\n[backend.rust]\nencodings = [\"flatbuffers\"]\n",
        );
        dir.write("a/ridl.toml", PACKAGE_A);
        dir.write("a/a.typl", "package a\ntype A: integer [0..1]\n");
        let mut db = RidlDatabase::default();
        let loaded =
            load_workspace(&mut db, dir.path(), TEST_RELEASE).expect("the workspace loads");
        assert_eq!(codes(&loaded.diagnostics), Vec::<&str>::new());
    }

    #[test]
    fn a_manifest_below_a_unit_is_mani_013_and_its_tree_is_not_loaded() {
        let dir = TempDir::new("nested-manifest");
        dir.write(
            "ridl.toml",
            "[package]\nname = \"veh.hmi\"\nversion = \"1.0.0\"\n",
        );
        dir.write("hmi.ridl", "package veh.hmi\n");
        let nested = dir.write(
            "cluster/ridl.toml",
            "[package]\nname = \"veh.hmi.cluster\"\nversion = \"1.0.0\"\n",
        );
        dir.write("cluster/x.ridl", "package veh.hmi.cluster\n");
        let mut db = RidlDatabase::default();
        let loaded = load_workspace(&mut db, dir.path(), TEST_RELEASE).expect("the unit loads");
        assert_eq!(codes(&loaded.diagnostics), vec!["MANI-013"]);
        let diag = &loaded.diagnostics[0];
        assert_eq!(
            loaded.sources.path(diag.primary.file),
            Some(path_string(&nested).as_str())
        );
        assert_eq!(diag.primary.range, byte_range(0, 0));
        assert!(diag.message.contains("unit `veh.hmi`"), "{}", diag.message);
        let packages = loaded.workspace.packages(&db);
        assert_eq!(packages.len(), 1);
        assert_eq!(packages[0].name(&db), "veh.hmi");
    }

    /// The loader and `find_nested_manifest` decide with the same rules, so
    /// each tree gets the same answer from both: the manifest that the loader
    /// reports as MANI-013 is the one that `ridl init` finds, and neither
    /// reports one for a tree that holds none.
    #[test]
    fn the_loader_and_find_nested_manifest_agree_on_every_tree() {
        let package = "[package]\nname = \"veh.hmi\"\nversion = \"1.0.0\"\n";
        let nested = "[package]\nname = \"veh.hmi.x\"\nversion = \"1.0.0\"\n";
        // (label, relative path of the one manifest that is expected, if any)
        let trees: &[(&str, Option<&str>)] = &[
            ("plain", None),
            ("below", Some("cluster/ridl.toml")),
            ("deep", Some("a/b/ridl.toml")),
            ("manifest-above-a-manifest", Some("cluster/ridl.toml")),
            ("hidden", None),
            ("dot-inside-the-name", Some("a.b/ridl.toml")),
            ("manifest-is-a-directory", None),
            #[cfg(unix)]
            ("symlinked-directory", None),
        ];
        // A unit outside the tree under test, reached only through a link.
        let outside = TempDir::new("agree-outside");
        outside.write("ridl.toml", nested);
        for (label, expected) in trees {
            let dir = TempDir::new(&format!("agree-{label}"));
            dir.write("ridl.toml", package);
            dir.write("hmi.ridl", "package veh.hmi\n");
            match *label {
                "plain" => {
                    dir.write("sub/x.ridl", "package veh.hmi.sub\n");
                }
                "below" => {
                    dir.write("cluster/ridl.toml", nested);
                }
                "deep" => {
                    dir.write("a/x.ridl", "package veh.hmi.a\n");
                    dir.write("a/b/ridl.toml", nested);
                }
                "manifest-above-a-manifest" => {
                    // Neither walk enters `cluster/`, so only its own
                    // manifest is reported.
                    dir.write("cluster/ridl.toml", nested);
                    dir.write("cluster/inner/ridl.toml", nested);
                }
                "hidden" => {
                    dir.write(".cache/ridl.toml", nested);
                }
                "dot-inside-the-name" => {
                    dir.write("a.b/ridl.toml", nested);
                }
                "manifest-is-a-directory" => {
                    dir.write("sub/ridl.toml/x.txt", "");
                }
                #[cfg(unix)]
                "symlinked-directory" => {
                    std::os::unix::fs::symlink(outside.path(), dir.path().join("link"))
                        .expect("create the symbolic link");
                }
                other => unreachable!("{other}"),
            }
            let found = find_nested_manifest(dir.path()).expect("the tree is readable");
            let mut db = RidlDatabase::default();
            let loaded = load_workspace(&mut db, dir.path(), TEST_RELEASE).expect("the unit loads");
            let reported: Vec<&str> = loaded
                .diagnostics
                .iter()
                .filter(|d| d.code.as_str() == "MANI-013")
                .filter_map(|d| loaded.sources.path(d.primary.file))
                .collect();
            let expected = expected.map(|relative| path_string(&dir.path().join(relative)));
            assert_eq!(
                found.as_deref().map(path_string),
                expected,
                "find_nested_manifest, {label}"
            );
            assert_eq!(
                reported,
                expected.iter().map(String::as_str).collect::<Vec<_>>(),
                "the loader, {label}"
            );
        }
    }

    #[test]
    fn a_member_whose_tree_holds_another_member_is_mani_013() {
        let dir = TempDir::new("nested-member");
        dir.write("ridl.toml", "[workspace]\nmembers = [\"a\", \"a/b\"]\n");
        dir.write(
            "a/ridl.toml",
            "[package]\nname = \"a\"\nversion = \"1.0.0\"\n",
        );
        dir.write("a/a.typl", "package a\n");
        dir.write(
            "a/b/ridl.toml",
            "[package]\nname = \"b\"\nversion = \"1.0.0\"\n",
        );
        dir.write("a/b/b.typl", "package b\n");
        let mut db = RidlDatabase::default();
        let loaded =
            load_workspace(&mut db, dir.path(), TEST_RELEASE).expect("the workspace loads");
        let count = codes(&loaded.diagnostics)
            .iter()
            .filter(|c| **c == "MANI-013")
            .count();
        assert_eq!(count, 1, "{:?}", codes(&loaded.diagnostics));
    }

    /// Whether `sources` already holds `path`. `file_id` interns on first
    /// sight, so a probe text that comes back means the path was absent.
    fn is_interned(sources: &mut SourceMap, path: &Path) -> bool {
        let id = sources.file_id(&path_string(path), "\u{0}probe");
        sources.text(id) != Some("\u{0}probe")
    }

    /// In standalone mode the walk skips `<root>/vendor/`. A source file in
    /// it that is not under a directory named by an `[imports]` key is
    /// MANI-018 on the file, one per file in path order, and no manifest
    /// under `vendor/` is MANI-013.
    #[test]
    fn a_source_under_the_roots_vendor_is_mani_018_and_not_loaded() {
        let fixture = TempDir::new("vendor-018");
        fixture.write(
            "app/ridl.toml",
            "[package]\nname = \"app\"\nversion = \"1.0.0\"\n",
        );
        fixture.write("app/app.typl", "package app\n");
        let stray = fixture.write("app/vendor/stray.typl", "package stray\n");
        fixture.write(
            "app/vendor/other/ridl.toml",
            "[package]\nname = \"other\"\nversion = \"1.0.0\"\n",
        );
        let nested = fixture.write("app/vendor/other/sub/s.ridl", "package other.sub\n");
        fixture.write("app/vendor/other/notes.md", "not a source\n");
        let mut db = RidlDatabase::default();
        let loaded = load_workspace(&mut db, &fixture.path().join("app"), TEST_RELEASE)
            .expect("the unit loads");
        assert_eq!(
            codes(&loaded.diagnostics),
            vec!["MANI-018", "MANI-018"],
            "one per file, no MANI-013: {:?}",
            loaded.diagnostics
        );
        assert!(
            loaded
                .diagnostics
                .iter()
                .all(|d| d.severity == Severity::Warning)
        );
        let reported: Vec<&str> = loaded
            .diagnostics
            .iter()
            .map(|d| {
                loaded
                    .sources
                    .path(d.primary.file)
                    .expect("the file is interned")
            })
            .collect();
        assert_eq!(reported, vec![path_string(&nested), path_string(&stray)]);
        assert!(
            loaded
                .diagnostics
                .iter()
                .all(|d| d.primary.range == byte_range(0, 0))
        );
        assert!(loaded.diagnostics[0].message.contains("vendor/"));
        let packages = loaded.workspace.packages(&db);
        assert_eq!(packages.len(), 1);
        assert_eq!(packages[0].name(&db), "app");
    }

    /// A directory under `<root>/vendor/` named by a key of the consumer's
    /// `[imports]` holds a remote unit: nothing in it is reported, and
    /// nothing in it is interned by this walk.
    #[test]
    fn a_key_named_vendor_directory_draws_nothing() {
        let fixture = TempDir::new("vendor-key");
        fixture.write(
            "app/ridl.toml",
            "[package]\nname = \"app\"\nversion = \"1.0.0\"\n\n[imports]\n\"veh.common\" = \"https://example.com/veh-common.tar\"\n",
        );
        fixture.write("app/app.typl", "package app\n");
        fixture.write(
            "app/vendor/veh.common/ridl.toml",
            "[package]\nname = \"veh.common\"\nversion = \"1.0.0\"\n",
        );
        let common = fixture.write("app/vendor/veh.common/common.typl", "package veh.common\n");
        let sub = fixture.write(
            "app/vendor/veh.common/sub/s.ridl",
            "package veh.common.sub\n",
        );
        let mut db = RidlDatabase::default();
        let mut loaded = load_workspace(&mut db, &fixture.path().join("app"), TEST_RELEASE)
            .expect("the unit loads");
        assert!(loaded.diagnostics.is_empty(), "{:?}", loaded.diagnostics);
        let packages = loaded.workspace.packages(&db);
        assert_eq!(packages.len(), 1);
        assert_eq!(packages[0].name(&db), "app");
        assert!(!is_interned(&mut loaded.sources, &common));
        assert!(!is_interned(&mut loaded.sources, &sub));
    }

    /// A directory named `vendor` deeper in the tree is an ordinary package.
    #[test]
    fn a_deeper_vendor_directory_is_a_package() {
        let fixture = TempDir::new("vendor-deep");
        fixture.write(
            "app/ridl.toml",
            "[package]\nname = \"app\"\nversion = \"1.0.0\"\n",
        );
        fixture.write("app/parts/vendor/v.typl", "package app.parts.vendor\n");
        let mut db = RidlDatabase::default();
        let loaded = load_workspace(&mut db, &fixture.path().join("app"), TEST_RELEASE)
            .expect("the unit loads");
        assert!(loaded.diagnostics.is_empty(), "{:?}", loaded.diagnostics);
        let names: Vec<String> = loaded
            .workspace
            .packages(&db)
            .iter()
            .map(|p| p.name(&db).clone())
            .collect();
        assert_eq!(names, ["app.parts.vendor"]);
    }

    /// A `vendor/` directory at the top of a workspace member's tree is an
    /// ordinary source package of the member: only the workspace root's
    /// `vendor/` is reserved, and only a remote unit's own `vendor/` is
    /// skipped.
    #[test]
    fn a_members_vendor_directory_is_a_package() {
        let fixture = TempDir::new("vendor-member-sub");
        fixture.write("ridl.toml", "[workspace]\nmembers = [\"app\"]\n");
        fixture.write(
            "app/ridl.toml",
            "[package]\nname = \"app\"\nversion = \"1.0.0\"\n",
        );
        fixture.write("app/app.typl", "package app\n");
        fixture.write("app/vendor/v.typl", "package app.vendor\n");
        let mut db = RidlDatabase::default();
        let loaded =
            load_workspace(&mut db, fixture.path(), TEST_RELEASE).expect("the workspace loads");
        assert!(loaded.diagnostics.is_empty(), "{:?}", loaded.diagnostics);
        let names: Vec<String> = loaded
            .workspace
            .packages(&db)
            .iter()
            .map(|p| p.name(&db).clone())
            .collect();
        assert_eq!(names, ["app", "app.vendor"]);
    }

    /// In workspace mode a `members` entry of `vendor`, or of a path under
    /// it, is MANI-017 on the entry and the member is not loaded; the other
    /// members load as usual.
    #[test]
    fn a_vendor_member_is_mani_017() {
        let fixture = TempDir::new("vendor-017");
        let manifest = "[workspace]\nmembers = [\"app\", \"vendor\", \"vendor/x\"]\n";
        fixture.write("ws/ridl.toml", manifest);
        fixture.write(
            "ws/app/ridl.toml",
            "[package]\nname = \"app\"\nversion = \"1.0.0\"\n",
        );
        fixture.write(
            "ws/vendor/ridl.toml",
            "[package]\nname = \"vendor\"\nversion = \"1.0.0\"\n",
        );
        fixture.write(
            "ws/vendor/x/ridl.toml",
            "[package]\nname = \"x\"\nversion = \"1.0.0\"\n",
        );
        fixture.write("ws/vendor/x/x.typl", "package x\n");
        let mut db = RidlDatabase::default();
        let loaded = load_workspace(&mut db, &fixture.path().join("ws"), TEST_RELEASE)
            .expect("the workspace loads");
        assert_eq!(codes(&loaded.diagnostics), vec!["MANI-017", "MANI-017"]);
        assert!(
            loaded
                .diagnostics
                .iter()
                .all(|d| d.severity == Severity::Error)
        );
        assert_eq!(
            loaded.diagnostics[0].primary.range,
            member_entry_range(manifest, "vendor")
        );
        assert_eq!(
            loaded.diagnostics[1].primary.range,
            member_entry_range(manifest, "vendor/x")
        );
        assert!(
            loaded.workspace.packages(&db).is_empty(),
            "no package of a vendor member loads"
        );
        assert_eq!(loaded.units.keys().collect::<Vec<_>>(), ["app"]);
    }

    #[test]
    fn a_root_package_already_claimed_by_a_sibling_tree_is_mani_014() {
        let dir = TempDir::new("claimed-twice");
        dir.write("ridl.toml", "[workspace]\nmembers = [\"base\", \"hmi\"]\n");
        dir.write(
            "base/ridl.toml",
            "[package]\nname = \"com.example\"\nversion = \"1.0.0\"\n",
        );
        dir.write("base/hmi/x.ridl", "package com.example.hmi\n");
        let second = "[package]\nname = \"com.example.hmi\"\nversion = \"1.0.0\"\n";
        let second_path = dir.write("hmi/ridl.toml", second);
        dir.write("hmi/y.ridl", "package com.example.hmi\n");
        let mut db = RidlDatabase::default();
        let loaded =
            load_workspace(&mut db, dir.path(), TEST_RELEASE).expect("the workspace loads");
        assert_eq!(codes(&loaded.diagnostics), vec!["MANI-014"]);
        let diag = &loaded.diagnostics[0];
        assert_eq!(
            loaded.sources.path(diag.primary.file),
            Some(path_string(&second_path).as_str())
        );
        let start = usize::from(diag.primary.range.start());
        let end = usize::from(diag.primary.range.end());
        assert_eq!(&second[start..end], "\"com.example.hmi\"");
        let order = format!(
            "already declared by unit `com.example` (`{}`); unit `com.example.hmi` declares it too, in `{}`",
            dir.path().join("base").display(),
            dir.path().join("hmi").display()
        );
        assert!(diag.message.contains(&order), "{}", diag.message);
        let packages = loaded.workspace.packages(&db);
        let claimed: Vec<_> = packages
            .iter()
            .filter(|p| p.name(&db) == "com.example.hmi")
            .collect();
        assert_eq!(claimed.len(), 1);
        assert_eq!(claimed[0].unit(&db), "com.example");
    }

    /// Two members whose manifests carry one `[package] name`, in the member
    /// order `members`: MANI-014 on the manifest of `second`, whose tree is
    /// not loaded, while `first` keeps its directory in `units` and its
    /// interface in the package.
    fn two_members_with_one_name(members: &str, first: &str, second: &str) {
        let dir = TempDir::new("one-name-twice");
        dir.write("ridl.toml", &format!("[workspace]\nmembers = {members}\n"));
        let manifest = "[package]\nname = \"x\"\nversion = \"1.0.0\"\n";
        dir.write(&format!("{first}/ridl.toml"), manifest);
        dir.write(
            &format!("{first}/x.ridl"),
            &format!("package x\n\ninterface {}A {{}}\n", first.to_uppercase()),
        );
        let second_path = dir.write(&format!("{second}/ridl.toml"), manifest);
        dir.write(
            &format!("{second}/x.ridl"),
            &format!("package x\n\ninterface {}A {{}}\n", second.to_uppercase()),
        );
        let mut db = RidlDatabase::default();
        let loaded =
            load_workspace(&mut db, dir.path(), TEST_RELEASE).expect("the workspace loads");
        assert_eq!(codes(&loaded.diagnostics), vec!["MANI-014"]);
        let diag = &loaded.diagnostics[0];
        assert_eq!(
            loaded.sources.path(diag.primary.file),
            Some(path_string(&second_path).as_str())
        );
        let start = usize::from(diag.primary.range.start());
        let end = usize::from(diag.primary.range.end());
        assert_eq!(&manifest[start..end], "\"x\"");
        let order = format!(
            "source package `x` is already declared by the unit in `{}`; the unit in `{}` declares it too",
            dir.path().join(first).display(),
            dir.path().join(second).display()
        );
        assert!(diag.message.contains(&order), "{}", diag.message);
        assert_eq!(loaded.units.get("x"), Some(&dir.path().join(first)));
        let packages = loaded.workspace.packages(&db);
        assert_eq!(packages.len(), 1);
        let files = packages[0].files(&db);
        assert_eq!(files.len(), 1);
        assert!(
            files[0]
                .text(&db)
                .contains(&format!("{}A", first.to_uppercase())),
            "the package holds `{first}`'s file"
        );
    }

    #[test]
    fn two_members_with_one_name_are_mani_014_on_the_second() {
        two_members_with_one_name("[\"a\", \"b\"]", "a", "b");
    }

    #[test]
    fn two_members_with_one_name_are_mani_014_on_the_second_in_reverse_order() {
        two_members_with_one_name("[\"b\", \"a\"]", "b", "a");
    }

    /// Two directories of one unit, `a.b/` and `a/b/`, both give the package
    /// name `x.a.b`. The claim is the unit's own, so it is not MANI-014: it is
    /// MANI-023, once, and the second directory in walk order is not loaded,
    /// so the unit holds one package `x.a.b`, the one of `a/b/`.
    #[test]
    fn two_directories_of_one_unit_naming_one_package_are_mani_023() {
        let dir = TempDir::new("one-unit-one-name");
        dir.write("ridl.toml", "[workspace]\nmembers = [\"x\"]\n");
        dir.write(
            "x/ridl.toml",
            "[package]\nname = \"x\"\nversion = \"1.0.0\"\n",
        );
        dir.write("x/a.b/p.ridl", "package x.a.b\n\ninterface P {}\n");
        dir.write("x/a/b/q.ridl", "package x.a.b\n\ninterface Q {}\n");
        let mut db = RidlDatabase::default();
        let loaded =
            load_workspace(&mut db, dir.path(), TEST_RELEASE).expect("the workspace loads");
        let codes = codes(&loaded.diagnostics);
        assert!(!codes.contains(&"MANI-014"), "{codes:?}");
        assert_eq!(
            codes.iter().filter(|c| **c == "MANI-023").count(),
            1,
            "{codes:?}"
        );
        let diag = loaded
            .diagnostics
            .iter()
            .find(|d| d.code == DiagCode::MANI_023)
            .expect("MANI-023 is reported");
        let manifest = loaded.sources.path(diag.primary.file).unwrap();
        assert!(manifest.ends_with("x/ridl.toml"), "{manifest}");
        let text = loaded.sources.text(diag.primary.file).unwrap();
        let range = diag.primary.range;
        assert_eq!(
            text[usize::from(range.start())..usize::from(range.end())].trim_matches('"'),
            "x",
            "reported on the unit's `[package] name`"
        );
        let sep = std::path::MAIN_SEPARATOR;
        for directory in [format!("x{sep}a.b"), format!("x{sep}a{sep}b")] {
            assert!(
                diag.message.contains(&directory),
                "`{directory}` in {}",
                diag.message
            );
        }
        let named: Vec<_> = loaded
            .workspace
            .packages(&db)
            .iter()
            .filter(|p| p.name(&db) == "x.a.b")
            .collect();
        assert_eq!(named.len(), 1);
        let file = named[0].files(&db)[0];
        assert!(file.path(&db).ends_with("a/b/q.ridl"), "{}", file.path(&db));
    }

    #[test]
    fn a_member_listed_twice_is_loaded_once() {
        member_listed_twice_is_loaded_once("[\"a\", \"a\"]");
    }

    /// The second listing spells the same directory through `..`; the two
    /// paths are equal once lexically normalized.
    #[test]
    fn a_member_listed_twice_through_a_parent_step_is_loaded_once() {
        member_listed_twice_is_loaded_once("[\"a\", \"b/../a\"]");
    }

    /// Loads a workspace whose `members` is `members`, every listing of which
    /// names the directory `a` (the directory `b` exists so that `b/../a`
    /// resolves on the filesystem). The member is one unit: no MANI-014, its
    /// own MANI-005 raised once, no diagnostic twice, one package `x`. The
    /// repeated listing raises no diagnostic of its own: the code list equals
    /// the list of the same fixture with `a` listed once.
    fn member_listed_twice_is_loaded_once(members: &str) {
        let (codes, named_x) = load_member_a(members);
        assert!(!codes.contains(&"MANI-014".to_string()), "{codes:?}");
        let mani_005 = codes.iter().filter(|c| *c == "MANI-005").count();
        assert_eq!(mani_005, 1, "{codes:?}");
        assert_eq!(named_x, 1);
        let (listed_once, _) = load_member_a("[\"a\"]");
        assert_eq!(codes, listed_once);
    }

    /// The fixture of [`member_listed_twice_is_loaded_once`] with `members`
    /// as the `[workspace] members` list: the diagnostic codes, in order, and
    /// the number of packages named `x`. Asserts that no diagnostic appears
    /// twice.
    fn load_member_a(members: &str) -> (Vec<String>, usize) {
        let dir = TempDir::new("member-twice");
        std::fs::create_dir_all(dir.path().join("b")).expect("create `b`");
        dir.write("ridl.toml", &format!("[workspace]\nmembers = {members}\n"));
        dir.write(
            "a/ridl.toml",
            "[package]\nname = \"x\"\nversion = \"1.0.0\"\nunknown = 1\n",
        );
        dir.write("a/x.ridl", "package x\n\ninterface A {}\n");
        let mut db = RidlDatabase::default();
        let loaded =
            load_workspace(&mut db, dir.path(), TEST_RELEASE).expect("the workspace loads");
        for (i, diag) in loaded.diagnostics.iter().enumerate() {
            assert!(
                !loaded.diagnostics[..i].contains(diag),
                "{} appears twice",
                diag.code.as_str()
            );
        }
        let packages = loaded.workspace.packages(&db);
        let named_x = packages.iter().filter(|p| p.name(&db) == "x").count();
        let codes = codes(&loaded.diagnostics)
            .into_iter()
            .map(str::to_string)
            .collect();
        (codes, named_x)
    }

    #[test]
    fn two_units_with_a_shared_prefix_and_no_overlap_both_load() {
        let dir = TempDir::new("shared-prefix");
        dir.write("ridl.toml", "[workspace]\nmembers = [\"base\", \"hmi\"]\n");
        dir.write(
            "base/ridl.toml",
            "[package]\nname = \"com.example\"\nversion = \"1.0.0\"\n",
        );
        dir.write("base/ids.typl", "package com.example\n");
        dir.write(
            "hmi/ridl.toml",
            "[package]\nname = \"com.example.hmi\"\nversion = \"1.0.0\"\n",
        );
        dir.write("hmi/y.ridl", "package com.example.hmi\n");
        let mut db = RidlDatabase::default();
        let loaded =
            load_workspace(&mut db, dir.path(), TEST_RELEASE).expect("the workspace loads");
        assert!(
            loaded.diagnostics.is_empty(),
            "{:?}",
            codes(&loaded.diagnostics)
        );
        let units: std::collections::BTreeSet<String> = loaded
            .workspace
            .packages(&db)
            .iter()
            .map(|p| p.unit(&db).to_string())
            .collect();
        assert_eq!(
            units,
            ["com.example", "com.example.hmi"].map(String::from).into()
        );
    }

    /// The remote read path: a consumer whose `[imports]` names a unit that
    /// the cache already holds, pinned in `ridl.lock`, so a frozen load reads
    /// it with no network.
    #[cfg(feature = "fetch")]
    mod remote {
        use std::collections::BTreeSet;

        use super::*;
        use crate::cache::Cache;
        use crate::fetch::Frozen;
        use crate::lock::{LockEntry, Lockfile, read_lockfile, write_lockfile};
        use crate::tree_hash::tree_hash;

        /// An uncompressed tar holding `files` at the paths given, the
        /// provisional fetch artifact (ADR-0007 decision 12). `tar` is a
        /// dependency of the `fetch` feature, so no dev-dependency is needed.
        fn unit_tar(files: &[(&str, &str)]) -> Vec<u8> {
            let mut builder = tar::Builder::new(Vec::new());
            for (name, contents) in files {
                let mut header = tar::Header::new_gnu();
                header.set_size(contents.len() as u64);
                header.set_mode(0o644);
                header.set_cksum();
                builder
                    .append_data(&mut header, name, contents.as_bytes())
                    .expect("append the file to the tar");
            }
            builder.into_inner().expect("finish the tar")
        }

        /// Stores `files` as the unit at `url` in `cache` and returns the
        /// lock entry that pins both hashes.
        fn store(cache: &Cache, url: &str, files: &[(&str, &str)]) -> LockEntry {
            let (sha256, dir) = cache
                .store(url, &unit_tar(files))
                .expect("store the unit in the cache");
            LockEntry {
                sha256,
                tree: Some(tree_hash(&dir).expect("hash the unpacked tree")),
            }
        }

        /// Stores `files` as the unit at `url` in `cache` and writes a
        /// `ridl.lock` at `root` that pins both hashes.
        fn seed(cache: &Cache, root: &Path, url: &str, files: &[(&str, &str)]) {
            let mut lock = Lockfile::default();
            lock.entries
                .insert(url.to_string(), store(cache, url, files));
            write_lockfile(&root.join("ridl.lock"), &lock).expect("write ridl.lock");
        }

        const URL: &str = "https://registry.example.com/veh/common@v1.0.0";

        const COMMON_MANIFEST: &str = "[package]\nname = \"veh.common\"\nversion = \"1.0.0\"\n";

        /// A standalone consumer package `app` that pins `veh.common` to
        /// `URL`.
        fn consumer(fixture: &TempDir) -> PathBuf {
            fixture.write(
                "app/ridl.toml",
                &format!(
                    "[package]\nname = \"app\"\nversion = \"1.0.0\"\n\n[imports]\n\"veh.common\" = \"{URL}\"\n"
                ),
            );
            fixture.write("app/app.ridl", "package app\nimport veh.common.Speed\n");
            fixture.path().join("app")
        }

        fn cache(fixture: &TempDir) -> Cache {
            Cache {
                root: fixture.path().join("cache"),
            }
        }

        fn load_frozen(fixture: &TempDir, root: &Path) -> (RidlDatabase, LoadedWorkspace) {
            load_with(fixture, root, Frozen::Yes)
        }

        fn load_with(
            fixture: &TempDir,
            root: &Path,
            frozen: Frozen,
        ) -> (RidlDatabase, LoadedWorkspace) {
            let cache = cache(fixture);
            let mut db = RidlDatabase::default();
            let loaded = load_workspace_with_remotes(
                &mut db,
                root,
                &[],
                RemoteAccess::new(frozen, &cache),
                TEST_RELEASE,
            )
            .expect("the workspace loads");
            (db, loaded)
        }

        fn package_names(db: &RidlDatabase, loaded: &LoadedWorkspace) -> Vec<String> {
            loaded
                .workspace
                .packages(db)
                .iter()
                .map(|p| p.name(db).clone())
                .collect()
        }

        /// A cached unit loads as packages whose origin names the URL, under
        /// the unit's name, with the unit recorded in `remote_units` and not
        /// in `units`.
        #[test]
        fn a_remote_unit_loads_from_the_cache() {
            let fixture = TempDir::new("remote-load");
            let root = consumer(&fixture);
            seed(
                &cache(&fixture),
                &root,
                URL,
                &[
                    ("ridl.toml", COMMON_MANIFEST),
                    ("common.typl", "package veh.common\ntype Speed: km/h\n"),
                    (
                        "types/types.typl",
                        "package veh.common.types\ntype Temp: degC\n",
                    ),
                ],
            );
            let (db, loaded) = load_frozen(&fixture, &root);
            assert_eq!(codes(&loaded.diagnostics), Vec::<&str>::new());
            assert_eq!(
                package_names(&db, &loaded),
                ["app", "veh.common", "veh.common.types"]
            );
            for remote in &loaded.workspace.packages(&db)[1..] {
                assert_eq!(
                    *remote.origin(&db),
                    PackageOrigin::Remote {
                        url: URL.to_string()
                    }
                );
                assert_eq!(remote.unit(&db), "veh.common");
            }
            let unit = &loaded.remote_units["veh.common"];
            assert_eq!(unit.url, URL);
            assert!(unit.dir.join("common.typl").is_file());
            assert_eq!(loaded.units.keys().collect::<Vec<_>>(), ["app"]);
            assert_eq!(
                loaded.imports,
                BTreeMap::from([(URL.to_string(), BTreeSet::from(["veh.common".to_string()]))])
            );
        }

        /// The `[limits]` table of a remote unit is loaded under the unit's
        /// name, with the unit's own `ridl.toml` as its manifest.
        #[test]
        fn a_remote_units_limits_table_is_loaded() {
            let fixture = TempDir::new("remote-limits");
            let root = consumer(&fixture);
            let manifest = format!("{COMMON_MANIFEST}\n[limits]\ndefault = 64\n");
            seed(
                &cache(&fixture),
                &root,
                URL,
                &[
                    ("ridl.toml", manifest.as_str()),
                    ("common.typl", "package veh.common\ntype Speed: km/h\n"),
                ],
            );
            let (_db, loaded) = load_frozen(&fixture, &root);
            assert_eq!(codes(&loaded.diagnostics), Vec::<&str>::new());
            let entry = loaded
                .unit_limits
                .get("veh.common")
                .expect("the remote unit has a limits entry");
            assert_eq!(entry.limits.default.as_ref().map(|d| *d.as_ref()), Some(64));
            assert_eq!(
                loaded.sources.path(entry.manifest),
                Some(
                    path_string(&loaded.remote_units["veh.common"].dir.join("ridl.toml")).as_str()
                )
            );
        }

        /// A remote unit with no `[limits]` table has no entry.
        #[test]
        fn a_remote_unit_with_no_limits_table_has_no_entry() {
            let fixture = TempDir::new("remote-no-limits");
            let root = consumer(&fixture);
            seed(
                &cache(&fixture),
                &root,
                URL,
                &[
                    ("ridl.toml", COMMON_MANIFEST),
                    ("common.typl", "package veh.common\ntype Speed: km/h\n"),
                ],
            );
            let (_db, loaded) = load_frozen(&fixture, &root);
            assert!(!loaded.unit_limits.contains_key("veh.common"));
        }

        /// A tree with no top-level `ridl.toml` is a detached MANI-105 that
        /// names the URL and the directory, and loads nothing.
        #[test]
        fn a_tree_without_a_manifest_is_mani_105() {
            let fixture = TempDir::new("remote-105-none");
            let root = consumer(&fixture);
            seed(
                &cache(&fixture),
                &root,
                URL,
                &[("common.typl", "package veh.common\n")],
            );
            let (db, loaded) = load_frozen(&fixture, &root);
            assert_eq!(codes(&loaded.diagnostics), ["MANI-105"]);
            let diagnostic = &loaded.diagnostics[0];
            assert_eq!(diagnostic.primary.file, FileId::DETACHED);
            assert!(loaded.remote_units.is_empty());
            assert!(
                diagnostic.message.contains(URL)
                    && diagnostic.message.contains("ridl.toml")
                    && diagnostic
                        .message
                        .contains(&fixture.path().join("cache").to_string_lossy().into_owned()),
                "{}",
                diagnostic.message
            );
            assert_eq!(loaded.workspace.packages(&db).len(), 1);
        }

        /// A `[workspace]` manifest at the top is a detached MANI-105.
        #[test]
        fn a_workspace_manifest_is_mani_105() {
            let fixture = TempDir::new("remote-105-ws");
            let root = consumer(&fixture);
            seed(
                &cache(&fixture),
                &root,
                URL,
                &[("ridl.toml", "[workspace]\nmembers = []\n")],
            );
            let (db, loaded) = load_frozen(&fixture, &root);
            assert_eq!(codes(&loaded.diagnostics), ["MANI-105"]);
            assert_eq!(loaded.diagnostics[0].primary.file, FileId::DETACHED);
            assert!(loaded.diagnostics[0].message.contains(URL));
            assert_eq!(loaded.workspace.packages(&db).len(), 1);
            assert!(loaded.remote_units.is_empty());
        }

        /// A name that is not the key is a detached MANI-105 whose message
        /// names the key, the name and the URL; the unit is not loaded.
        #[test]
        fn a_name_that_is_not_the_key_is_mani_105() {
            let fixture = TempDir::new("remote-105-name");
            let root = consumer(&fixture);
            seed(
                &cache(&fixture),
                &root,
                URL,
                &[
                    (
                        "ridl.toml",
                        "[package]\nname = \"veh.other\"\nversion = \"1.0.0\"\n",
                    ),
                    ("other.typl", "package veh.other\n"),
                ],
            );
            let (db, loaded) = load_frozen(&fixture, &root);
            assert_eq!(codes(&loaded.diagnostics), ["MANI-105"]);
            let diagnostic = &loaded.diagnostics[0];
            assert_eq!(diagnostic.primary.file, FileId::DETACHED);
            let message = &diagnostic.message;
            assert!(
                message.contains("veh.other")
                    && message.contains("veh.common")
                    && message.contains(URL),
                "{message}"
            );
            assert_eq!(package_names(&db, &loaded), ["app"]);
            assert!(loaded.remote_units.is_empty());
        }

        /// Two keys for one URL: the unit loads once under its own name; the
        /// other key is MANI-105.
        #[test]
        fn two_keys_for_one_url_load_the_unit_once_and_flag_the_other_key() {
            let fixture = TempDir::new("remote-two-keys");
            fixture.write(
                "app/ridl.toml",
                &format!(
                    "[package]\nname = \"app\"\nversion = \"1.0.0\"\n\n[imports]\n\"veh.common\" = \"{URL}\"\n\"veh.alias\" = \"{URL}\"\n"
                ),
            );
            fixture.write("app/app.ridl", "package app\n");
            let root = fixture.path().join("app");
            seed(
                &cache(&fixture),
                &root,
                URL,
                &[
                    ("ridl.toml", COMMON_MANIFEST),
                    ("common.typl", "package veh.common\n"),
                ],
            );
            let (db, loaded) = load_frozen(&fixture, &root);
            assert_eq!(codes(&loaded.diagnostics), ["MANI-105"]);
            assert!(loaded.diagnostics[0].message.contains("veh.alias"));
            assert_eq!(package_names(&db, &loaded), ["app", "veh.common"]);
            assert_eq!(loaded.remote_units.len(), 1);
        }

        /// A key of the remote unit's `[imports]` the consumer does not name
        /// is a detached MANI-106 naming the key and the URL the remote unit
        /// gave; the unit still loads.
        #[test]
        fn an_uncovered_import_is_mani_106() {
            let fixture = TempDir::new("remote-106");
            let root = consumer(&fixture);
            seed(
                &cache(&fixture),
                &root,
                URL,
                &[
                    (
                        "ridl.toml",
                        "[package]\nname = \"veh.common\"\nversion = \"1.0.0\"\n\n[imports]\n\"veh.units\" = \"https://registry.example.com/veh/units@v2\"\n",
                    ),
                    ("common.typl", "package veh.common\n"),
                ],
            );
            let (db, loaded) = load_frozen(&fixture, &root);
            assert_eq!(codes(&loaded.diagnostics), ["MANI-106"]);
            let diagnostic = &loaded.diagnostics[0];
            assert_eq!(diagnostic.primary.file, FileId::DETACHED);
            let message = &diagnostic.message;
            assert!(
                message.contains("veh.units") && message.contains("veh/units@v2"),
                "{message}"
            );
            assert_eq!(package_names(&db, &loaded), ["app", "veh.common"]);
            // The key the consumer does not name rides on no package.
            assert!(loaded.workspace.packages(&db)[1].imports(&db).is_empty());
        }

        /// A remote unit's own `[imports]` key is read with the consumer's
        /// URL for that key, on every package of the unit.
        #[test]
        fn a_remote_unit_reads_its_imports_through_the_consumers_urls() {
            let fixture = TempDir::new("remote-v1");
            const UNITS_CONSUMER: &str = "https://registry.example.com/veh/units@v1";
            const UNITS_REMOTE: &str = "https://registry.example.com/veh/units@v2";
            fixture.write(
                "app/ridl.toml",
                &format!(
                    "[package]\nname = \"app\"\nversion = \"1.0.0\"\n\n[imports]\n\"veh.common\" = \"{URL}\"\n\"veh.units\" = \"{UNITS_CONSUMER}\"\n"
                ),
            );
            fixture.write("app/app.ridl", "package app\n");
            let root = fixture.path().join("app");
            let cache = cache(&fixture);
            let mut lock = Lockfile::default();
            lock.entries.insert(
                URL.into(),
                store(
                    &cache,
                    URL,
                    &[
                        (
                            "ridl.toml",
                            &format!(
                                "[package]\nname = \"veh.common\"\nversion = \"1.0.0\"\n\n[imports]\n\"veh.units\" = \"{UNITS_REMOTE}\"\n"
                            ),
                        ),
                        ("common.typl", "package veh.common\n"),
                        ("sub/sub.typl", "package veh.common.sub\n"),
                    ],
                ),
            );
            lock.entries.insert(
                UNITS_CONSUMER.into(),
                store(
                    &cache,
                    UNITS_CONSUMER,
                    &[
                        (
                            "ridl.toml",
                            "[package]\nname = \"veh.units\"\nversion = \"1.0.0\"\n",
                        ),
                        ("units.typl", "package veh.units\n"),
                    ],
                ),
            );
            write_lockfile(&root.join("ridl.lock"), &lock).expect("write ridl.lock");

            let (db, loaded) = load_frozen(&fixture, &root);
            assert_eq!(codes(&loaded.diagnostics), Vec::<&str>::new());
            assert_eq!(
                package_names(&db, &loaded),
                ["app", "veh.common", "veh.common.sub", "veh.units"]
            );
            for common in &loaded.workspace.packages(&db)[1..3] {
                assert_eq!(
                    common.imports(&db),
                    &BTreeMap::from([("veh.units".to_string(), UNITS_CONSUMER.to_string())])
                );
            }
            assert_eq!(loaded.remote_units.len(), 2);
        }

        /// A remote tree's Warnings are dropped and its Errors are kept with
        /// the unit named in the message.
        #[test]
        fn a_remote_tree_keeps_errors_and_drops_warnings() {
            let fixture = TempDir::new("remote-severities");
            let root = consumer(&fixture);
            seed(
                &cache(&fixture),
                &root,
                URL,
                &[
                    (
                        "ridl.toml",
                        "[package]\nname = \"veh.common\"\nversion = \"1.0.0\"\nbogus = 1\n",
                    ),
                    ("common.typl", "package veh.wrong\n"),
                    ("sketch.rmdl", "package veh.common\n"),
                ],
            );
            let (db, loaded) = load_frozen(&fixture, &root);
            // MANI-005 (warning) and RIDL-417 (warning) are dropped; TYPL-002
            // (error) is kept, with its span.
            assert_eq!(codes(&loaded.diagnostics), ["TYPL-002"]);
            let diagnostic = &loaded.diagnostics[0];
            assert!(
                diagnostic.message.starts_with("remote unit `veh.common`: "),
                "{}",
                diagnostic.message
            );
            assert_ne!(diagnostic.primary.file, FileId::DETACHED);
            assert_eq!(package_names(&db, &loaded), ["app", "veh.common"]);
        }

        /// A remote unit's own `<unit root>/vendor/` is skipped when the unit
        /// is loaded, from the cache or from the consumer's `vendor/<key>/`:
        /// the consumer supplies every dependency itself, so the copies a
        /// unit vendored for its own build are not loaded and draw no
        /// diagnostic. A deeper `vendor` directory is a source package.
        #[test]
        fn a_remote_units_own_vendor_directory_is_skipped() {
            let fixture = TempDir::new("remote-own-vendor");
            let root = consumer(&fixture);
            let files = [
                ("ridl.toml", COMMON_MANIFEST),
                ("common.typl", "package veh.common\ntype Speed : km/h\n"),
                // Would be an Error if loaded: the package does not match
                // its directory.
                ("vendor/other.dep/d.typl", "package other.dep\n"),
                ("parts/vendor/p.typl", "package veh.common.parts.vendor\n"),
            ];
            seed(&cache(&fixture), &root, URL, &files);
            let (db, loaded) = load_frozen(&fixture, &root);
            assert!(loaded.diagnostics.is_empty(), "{:?}", loaded.diagnostics);
            assert_eq!(
                package_names(&db, &loaded),
                ["app", "veh.common", "veh.common.parts.vendor"]
            );
            let mut loaded = loaded;
            let cached = &loaded.remote_units["veh.common"].dir.clone();
            assert!(!is_interned(
                &mut loaded.sources,
                &cached.join("vendor/other.dep/d.typl")
            ));
            // The same unit vendored at the consumer's root, with the cache
            // gone: `vendor/veh.common/vendor/` is skipped the same way.
            for (name, text) in &files {
                fixture.write(&format!("app/vendor/veh.common/{name}"), text);
            }
            std::fs::remove_dir_all(cache(&fixture).root).unwrap();
            let (db, mut loaded) = load_frozen(&fixture, &root);
            assert!(loaded.diagnostics.is_empty(), "{:?}", loaded.diagnostics);
            assert_eq!(
                package_names(&db, &loaded),
                ["app", "veh.common", "veh.common.parts.vendor"]
            );
            let vendored = root.join("vendor").join("veh.common");
            assert_eq!(loaded.remote_units["veh.common"].dir, vendored);
            assert!(!is_interned(
                &mut loaded.sources,
                &vendored.join("vendor/other.dep/d.typl")
            ));
        }

        /// A tar made on macOS holds AppleDouble entries (`._x.typl`, whose
        /// bytes are not UTF-8) and a `__MACOSX/` directory. A remote unit
        /// skips them without a diagnostic and loads the rest.
        #[test]
        fn a_remote_unit_skips_appledouble_entries() {
            let fixture = TempDir::new("remote-appledouble");
            let root = consumer(&fixture);
            let mut builder = tar::Builder::new(Vec::new());
            let entries: [(&str, &[u8]); 5] = [
                ("ridl.toml", COMMON_MANIFEST.as_bytes()),
                ("common.typl", b"package veh.common\ntype Speed : km/h\n"),
                ("._common.typl", &[0x00, 0x05, 0x16, 0x07, 0xff, 0xfe]),
                ("parts/._p.typl", &[0xff, 0xfe, 0x00]),
                ("__MACOSX/parts/._p.typl", &[0xff, 0xfe, 0x00]),
            ];
            for (name, contents) in entries {
                let mut header = tar::Header::new_gnu();
                header.set_size(contents.len() as u64);
                header.set_mode(0o644);
                header.set_cksum();
                builder
                    .append_data(&mut header, name, contents)
                    .expect("append the entry to the tar");
            }
            let bytes = builder.into_inner().expect("finish the tar");
            let cache = cache(&fixture);
            let (sha256, dir) = cache.store(URL, &bytes).expect("store the unit");
            let mut lock = Lockfile::default();
            lock.entries.insert(
                URL.to_string(),
                LockEntry {
                    sha256,
                    tree: Some(tree_hash(&dir).expect("hash the unpacked tree")),
                },
            );
            write_lockfile(&root.join("ridl.lock"), &lock).expect("write ridl.lock");
            let (db, loaded) = load_frozen(&fixture, &root);
            assert!(loaded.diagnostics.is_empty(), "{:?}", loaded.diagnostics);
            assert_eq!(package_names(&db, &loaded), ["app", "veh.common"]);
        }

        /// A remote unit that declares a consumer's source package is
        /// MANI-014, as a second member would be, and its tree is not loaded.
        #[test]
        fn a_remote_unit_claiming_a_consumer_package_is_mani_014() {
            let fixture = TempDir::new("remote-014");
            fixture.write(
                "app/ridl.toml",
                &format!(
                    "[package]\nname = \"veh.common\"\nversion = \"1.0.0\"\n\n[imports]\n\"veh.common\" = \"{URL}\"\n"
                ),
            );
            fixture.write("app/c.typl", "package veh.common\n");
            let root = fixture.path().join("app");
            seed(
                &cache(&fixture),
                &root,
                URL,
                &[
                    ("ridl.toml", COMMON_MANIFEST),
                    ("common.typl", "package veh.common\n"),
                ],
            );
            let (db, loaded) = load_frozen(&fixture, &root);
            assert_eq!(codes(&loaded.diagnostics), ["MANI-014"]);
            assert!(loaded.diagnostics[0].message.contains(URL));
            assert_eq!(package_names(&db, &loaded), ["veh.common"]);
            assert_eq!(
                *loaded.workspace.packages(&db)[0].origin(&db),
                PackageOrigin::WorkspaceMember
            );
            assert!(loaded.remote_units.is_empty());
        }

        /// One key pinned to two URLs by two members: both URLs are
        /// materialized, the first unit (URL order) loads, and the second is
        /// MANI-014 because two units claim one source package.
        #[test]
        fn one_key_pinned_to_two_urls_loads_the_first_and_flags_the_second() {
            let fixture = TempDir::new("remote-two-urls");
            const URL_V2: &str = "https://registry.example.com/veh/common@v2.0.0";
            fixture.write("ridl.toml", "[workspace]\nmembers = [\"a\", \"b\"]\n");
            fixture.write(
                "a/ridl.toml",
                &format!(
                    "[package]\nname = \"a\"\nversion = \"1.0.0\"\n\n[imports]\n\"veh.common\" = \"{URL}\"\n"
                ),
            );
            fixture.write("a/a.ridl", "package a\n");
            fixture.write(
                "b/ridl.toml",
                &format!(
                    "[package]\nname = \"b\"\nversion = \"1.0.0\"\n\n[imports]\n\"veh.common\" = \"{URL_V2}\"\n"
                ),
            );
            fixture.write("b/b.ridl", "package b\n");
            let root = fixture.path().to_path_buf();
            let cache = cache(&fixture);
            let mut lock = Lockfile::default();
            for url in [URL, URL_V2] {
                lock.entries.insert(
                    url.into(),
                    store(
                        &cache,
                        url,
                        &[
                            ("ridl.toml", COMMON_MANIFEST),
                            ("common.typl", "package veh.common\n"),
                        ],
                    ),
                );
            }
            write_lockfile(&root.join("ridl.lock"), &lock).expect("write ridl.lock");

            let (db, loaded) = load_frozen(&fixture, &root);
            assert_eq!(codes(&loaded.diagnostics), ["MANI-014"]);
            assert!(loaded.diagnostics[0].message.contains(URL_V2));
            assert_eq!(
                loaded.imports,
                BTreeMap::from([
                    (URL.to_string(), BTreeSet::from(["veh.common".to_string()])),
                    (
                        URL_V2.to_string(),
                        BTreeSet::from(["veh.common".to_string()])
                    ),
                ])
            );
            assert_eq!(package_names(&db, &loaded), ["a", "b", "veh.common"]);
            assert_eq!(
                *loaded.workspace.packages(&db)[2].origin(&db),
                PackageOrigin::Remote {
                    url: URL.to_string()
                }
            );
            assert_eq!(loaded.remote_units["veh.common"].url, URL);
        }

        /// A frozen load with no lock entry is MANI-103 and loads no remote
        /// unit; `ridl.lock` is not written.
        #[test]
        fn a_frozen_load_without_a_lock_entry_is_mani_103() {
            let fixture = TempDir::new("remote-103");
            let root = consumer(&fixture);
            let (db, loaded) = load_frozen(&fixture, &root);
            assert_eq!(codes(&loaded.diagnostics), ["MANI-103"]);
            assert!(!root.join("ridl.lock").exists());
            assert_eq!(package_names(&db, &loaded), ["app"]);
            assert!(loaded.remote_units.is_empty());
        }

        /// A load that is not frozen rewrites `ridl.lock` with the hashes it
        /// resolved: an entry with no `tree` gains one from the cached tree,
        /// with no fetch.
        #[test]
        fn a_load_that_is_not_frozen_rewrites_the_lockfile() {
            let fixture = TempDir::new("remote-rewrite");
            let root = consumer(&fixture);
            let cache = cache(&fixture);
            let entry = store(
                &cache,
                URL,
                &[
                    ("ridl.toml", COMMON_MANIFEST),
                    ("common.typl", "package veh.common\n"),
                ],
            );
            let mut lock = Lockfile::default();
            lock.entries.insert(
                URL.into(),
                LockEntry {
                    sha256: entry.sha256.clone(),
                    tree: None,
                },
            );
            write_lockfile(&root.join("ridl.lock"), &lock).expect("write ridl.lock");

            let (db, loaded) = load_with(&fixture, &root, Frozen::No);
            assert_eq!(codes(&loaded.diagnostics), Vec::<&str>::new());
            assert_eq!(package_names(&db, &loaded), ["app", "veh.common"]);
            let (rewritten, diagnostics) = read_lockfile(&root.join("ridl.lock"));
            assert!(diagnostics.is_empty());
            assert_eq!(
                rewritten.expect("the lockfile is present").entries[URL],
                entry
            );
        }

        /// The plain loader leaves the remote units alone: `load_workspace`
        /// fills `imports` and nothing else.
        #[test]
        fn load_workspace_takes_no_remote_unit() {
            let fixture = TempDir::new("remote-plain");
            let root = consumer(&fixture);
            let mut db = RidlDatabase::default();
            let loaded = load_workspace(&mut db, &root, TEST_RELEASE).expect("the workspace loads");
            assert!(loaded.remote_units.is_empty());
            assert_eq!(loaded.imports.len(), 1);
            assert_eq!(loaded.workspace.packages(&db).len(), 1);
        }

        /// An error-free frozen load never writes `ridl.lock`: a lockfile
        /// whose bytes differ from what a rewrite would produce (a comment
        /// line) is left byte for byte as it was.
        #[test]
        fn a_frozen_load_leaves_the_lockfile_unchanged() {
            let fixture = TempDir::new("remote-frozen-unchanged");
            let root = consumer(&fixture);
            let cache = cache(&fixture);
            let entry = store(
                &cache,
                URL,
                &[
                    ("ridl.toml", COMMON_MANIFEST),
                    ("common.typl", "package veh.common\n"),
                ],
            );
            let lock_path = root.join("ridl.lock");
            let text = format!(
                "# kept as written\n[entries.\"{URL}\"]\nsha256 = \"{}\"\ntree = \"{}\"\n",
                entry.sha256,
                entry.tree.as_deref().expect("the entry has a tree")
            );
            fs::write(&lock_path, &text).expect("write ridl.lock");
            let mut regenerated = Lockfile::default();
            regenerated.entries.insert(URL.into(), entry);
            write_lockfile(&fixture.path().join("rewritten.lock"), &regenerated)
                .expect("write the comparison lockfile");
            assert_ne!(
                fs::read_to_string(fixture.path().join("rewritten.lock")).expect("read"),
                text,
                "a rewrite would change the bytes"
            );

            let (db, loaded) = load_frozen(&fixture, &root);
            assert_eq!(codes(&loaded.diagnostics), Vec::<&str>::new());
            assert_eq!(package_names(&db, &loaded), ["app", "veh.common"]);
            assert_eq!(
                fs::read_to_string(&lock_path).expect("read ridl.lock"),
                text
            );
        }

        /// A load that is not frozen but draws a materialization error
        /// (MANI-107, a cached tree that does not hash to the pinned `tree`)
        /// leaves `ridl.lock` byte for byte as it was, and loads no remote
        /// unit.
        #[test]
        fn a_load_with_a_materialization_error_leaves_the_lockfile_unchanged() {
            let fixture = TempDir::new("remote-error-unchanged");
            let root = consumer(&fixture);
            let cache = cache(&fixture);
            let entry = store(
                &cache,
                URL,
                &[
                    ("ridl.toml", COMMON_MANIFEST),
                    ("common.typl", "package veh.common\n"),
                ],
            );
            let mut lock = Lockfile::default();
            lock.entries.insert(
                URL.into(),
                LockEntry {
                    sha256: entry.sha256,
                    tree: Some("0".repeat(64)),
                },
            );
            let lock_path = root.join("ridl.lock");
            write_lockfile(&lock_path, &lock).expect("write ridl.lock");
            let text = fs::read_to_string(&lock_path).expect("read ridl.lock");

            let (db, loaded) = load_with(&fixture, &root, Frozen::No);
            assert_eq!(codes(&loaded.diagnostics), ["MANI-107"]);
            assert_eq!(package_names(&db, &loaded), ["app"]);
            assert!(loaded.remote_units.is_empty());
            assert_eq!(
                fs::read_to_string(&lock_path).expect("read ridl.lock"),
                text
            );
        }

        /// The workspace root's own `[imports]` join the union: a member with
        /// no `[imports]` of its own still gets the unit the root pins.
        #[test]
        fn the_workspace_roots_imports_join_the_union() {
            let fixture = TempDir::new("remote-root-imports");
            fixture.write(
                "ridl.toml",
                &format!(
                    "[workspace]\nmembers = [\"app\"]\n\n[imports]\n\"veh.common\" = \"{URL}\"\n"
                ),
            );
            fixture.write(
                "app/ridl.toml",
                "[package]\nname = \"app\"\nversion = \"1.0.0\"\n",
            );
            fixture.write("app/app.ridl", "package app\n");
            let root = fixture.path().to_path_buf();
            seed(
                &cache(&fixture),
                &root,
                URL,
                &[
                    ("ridl.toml", COMMON_MANIFEST),
                    ("common.typl", "package veh.common\n"),
                ],
            );
            let (db, loaded) = load_frozen(&fixture, &root);
            assert_eq!(codes(&loaded.diagnostics), Vec::<&str>::new());
            assert_eq!(
                loaded.imports,
                BTreeMap::from([(URL.to_string(), BTreeSet::from(["veh.common".to_string()]))])
            );
            assert_eq!(package_names(&db, &loaded), ["app", "veh.common"]);
            assert_eq!(loaded.remote_units["veh.common"].url, URL);
        }

        /// A workspace with no `[imports]` anywhere reads and writes no
        /// `ridl.lock` on a load that is not frozen.
        #[test]
        fn a_workspace_with_no_imports_writes_no_lockfile() {
            let fixture = TempDir::new("remote-no-imports");
            fixture.write("ridl.toml", "[workspace]\nmembers = [\"app\"]\n");
            fixture.write(
                "app/ridl.toml",
                "[package]\nname = \"app\"\nversion = \"1.0.0\"\n",
            );
            fixture.write("app/app.ridl", "package app\n");
            let root = fixture.path().to_path_buf();
            let (_, loaded) = load_with(&fixture, &root, Frozen::No);
            assert_eq!(codes(&loaded.diagnostics), Vec::<&str>::new());
            assert!(loaded.imports.is_empty());
            assert!(
                !root.join("ridl.lock").exists(),
                "no `ridl.lock` is written for a workspace with no `[imports]`"
            );
        }

        /// A detached Error of a remote unit's read keeps its message as it
        /// is: the unit-name prefix is for an Error that points into a file
        /// of the unit, and a detached one already names the URL.
        #[test]
        fn a_detached_remote_error_is_not_prefixed() {
            let fixture = TempDir::new("remote-detached-message");
            let root = consumer(&fixture);
            let cache = cache(&fixture);
            let entry = store(&cache, URL, &[("common.typl", "package veh.common\n")]);
            let dir = cache
                .lookup(URL, &entry.sha256)
                .expect("the unit is cached");
            let mut lock = Lockfile::default();
            lock.entries.insert(URL.to_string(), entry);
            write_lockfile(&root.join("ridl.lock"), &lock).expect("write ridl.lock");
            let (_, loaded) = load_frozen(&fixture, &root);
            assert_eq!(codes(&loaded.diagnostics), ["MANI-105"]);
            assert_eq!(
                loaded.diagnostics[0].message,
                format!(
                    "the remote unit at `{URL}` has no `ridl.toml` at the top level of its tree (`{}`)",
                    dir.display()
                )
            );
        }

        /// A member whose tree does not load (a second unit claiming a
        /// source package, MANI-014) still adds its pins to the union: the
        /// union is a property of the manifests, not of what loaded.
        #[test]
        fn a_duplicate_members_pins_join_the_union() {
            let fixture = TempDir::new("remote-duplicate-member-pins");
            fixture.write("ridl.toml", "[workspace]\nmembers = [\"a\", \"b\"]\n");
            fixture.write(
                "a/ridl.toml",
                "[package]\nname = \"app\"\nversion = \"1.0.0\"\n",
            );
            fixture.write("a/a.ridl", "package app\n");
            fixture.write(
                "b/ridl.toml",
                &format!(
                    "[package]\nname = \"app\"\nversion = \"1.0.0\"\n\n[imports]\n\"veh.common\" = \"{URL}\"\n"
                ),
            );
            fixture.write("b/b.ridl", "package app\n");
            let root = fixture.path().to_path_buf();
            let (_, loaded) = load_frozen(&fixture, &root);
            assert_eq!(codes(&loaded.diagnostics), ["MANI-014", "MANI-103"]);
            assert_eq!(
                loaded.imports,
                BTreeMap::from([(URL.to_string(), BTreeSet::from(["veh.common".to_string()]))])
            );
        }

        /// Single-file mode has no manifest and loads no remote unit.
        #[test]
        fn single_file_mode_loads_no_remote_unit() {
            let fixture = TempDir::new("remote-single");
            let file = fixture.write("lone.typl", "package lone\n");
            let (db, loaded) = load_frozen(&fixture, &file);
            assert_eq!(codes(&loaded.diagnostics), Vec::<&str>::new());
            assert!(loaded.imports.is_empty());
            assert!(loaded.remote_units.is_empty());
            assert_eq!(loaded.workspace.packages(&db).len(), 1);
        }
    }
}
