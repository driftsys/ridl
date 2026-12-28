//! Loads a diff side without filesystem writes or remote-import fetches.
use crate::Emit;
use crate::baseline_context::{ContextArtifactError, RemoteContext, capture_context, read_context};
use ridl_core::{Diagnostic, Overlay, RidlDatabase, SourceMap};
use std::io;
use std::path::{Path, PathBuf};

/// Resolved packages and the lowered system carried by a diff side.
#[derive(Debug)]
pub struct DiffSide {
    /// The packages the side compares: the workspace's own, for a source
    /// side; every snapshot, for a snapshot side.
    pub packages: Vec<ridl_ir::v2::Package>,
    pub system: Option<ridl_ir::v2::System>,
    /// Side-specific verified remote evidence. `None` denotes legacy or
    /// standalone snapshots; source sides carry complete evidence.
    pub remote_context: Option<RemoteContext>,
}

/// The resolution context of one side: `ridl.std` and only its own remotes.
/// Historical snapshots never borrow evidence from the other side.
#[must_use]
pub fn diff_side_context(side: &DiffSide) -> Vec<ridl_ir::v2::Package> {
    std::iter::once(crate::std_ir())
        .chain(
            side.remote_context
                .iter()
                .flat_map(|context| context.packages.iter().cloned()),
        )
        .collect()
}

/// A refusal to load or compile one side of a diff.
pub enum DiffSideError {
    Context(ContextArtifactError),
    InterruptedPublication(crate::baseline_context::InterruptedPublication),
    NonJsonIr(PathBuf),
    ArtifactDirectory {
        path: PathBuf,
        witness: PathBuf,
    },
    NestedDirectory {
        path: PathBuf,
        nested: PathBuf,
    },
    SnapshotDirectory {
        path: PathBuf,
        error: io::Error,
    },
    SnapshotMetadata {
        path: PathBuf,
        error: io::Error,
    },
    NestedRead {
        path: PathBuf,
        error: io::Error,
    },
    SnapshotRead {
        path: PathBuf,
        error: io::Error,
    },
    SnapshotParse {
        path: PathBuf,
        error: String,
    },
    SourceIo {
        path: PathBuf,
        error: io::Error,
    },
    OverlayOnSnapshot(PathBuf),
    Load(ridl_core::LoadError),
    Compile {
        diagnostics: Vec<Diagnostic>,
        sources: SourceMap,
        /// Whether the command may hand a release refusal to another release.
        /// Only a source input hands off: a refusal found while an input that
        /// may be a snapshot could not be read does not.
        hand_off: bool,
    },
}

impl std::fmt::Display for DiffSideError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Context(error) => write!(f, "{error}"),
            Self::InterruptedPublication(error) => write!(f, "{error}"),
            Self::NonJsonIr(entry) => write!(
                f,
                "{}: `ridl diff` compares `.ir.json` snapshots only (ADR-0014 decision 5); \
             emit the package with `--emit ir-json` to compare it",
                entry.display()
            ),
            Self::ArtifactDirectory { path: dir, witness } => {
                let expectation = "`ridl diff` compares `.ir.json` snapshots only (ADR-0014 decision 5); emit \
                     the packages with `--emit ir-json` to compare them";
                write!(
                    f,
                    "{}: the directory holds IR artifacts (`{}`) but no `.ir.json` snapshot; \
         {expectation}",
                    dir.display(),
                    witness
                        .file_name()
                        .unwrap_or(witness.as_os_str())
                        .to_string_lossy()
                )
            }
            Self::NestedDirectory { path: dir, nested } => {
                let remedy = format!("compare `{}` instead", nested.display());
                write!(
                    f,
                    "{}: no `.ir.json` snapshot directly inside, but the subdirectory `{}` holds one; \
         snapshots are read from one directory, never from the directories below it; {remedy}",
                    dir.display(),
                    nested
                        .file_name()
                        .unwrap_or(nested.as_os_str())
                        .to_string_lossy()
                )
            }
            Self::SnapshotDirectory { path, error } => write!(
                f,
                "cannot read the snapshot directory {}: {error}",
                path.display()
            ),
            Self::SnapshotMetadata { path, error } => {
                write!(f, "cannot read the snapshot {}: {error}", path.display())
            }
            Self::NestedRead { path, error } => {
                write!(f, "cannot read {}: {error}", path.display())
            }
            Self::SnapshotRead { path, error } => write!(
                f,
                "{}: {}",
                path.display(),
                ridl_ir::v2::LoadError::Io(io::Error::new(error.kind(), error.to_string()))
            ),
            Self::SnapshotParse { path, error } => write!(
                f,
                "{}: {}",
                path.display(),
                ridl_ir::v2::LoadError::Parse(error.clone())
            ),
            Self::SourceIo { path, error } => write!(f, "{}: {error}", path.display()),
            Self::OverlayOnSnapshot(path) => write!(
                f,
                "overlays cannot be applied to snapshot side `{}`; pass a source path instead",
                path.display()
            ),
            Self::Load(error) => write!(f, "{error}"),
            Self::Compile { .. } => write!(f, "the source side does not compile"),
        }
    }
}

fn source_release_preflight(entry: &Path, overlays: &[Overlay]) -> Result<(), DiffSideError> {
    let manifest = ridl_core::find_root(entry).map(|root| root.join("ridl.toml"));
    let overlay = manifest.as_ref().and_then(|manifest| {
        overlays.iter().find(|overlay| {
            overlay
                .path
                .canonicalize()
                .ok()
                .is_some_and(|path| Some(path) == manifest.canonicalize().ok())
        })
    });
    let root =
        ridl_core::read_root_release(entry, overlay).map_err(|error| DiffSideError::SourceIo {
            path: entry.to_path_buf(),
            error,
        })?;
    if let (Some(manifest), Some(text)) = (&root.manifest, &root.text) {
        let file = root
            .sources
            .id_of(&manifest.to_string_lossy())
            .expect("root source");
        if let Some(diagnostic) =
            ridl_core::release::check_release_pin(file, text, crate::running_release())
        {
            return Err(DiffSideError::Compile {
                diagnostics: vec![diagnostic],
                sources: root.sources,
                hand_off: true,
            });
        }
    }
    Ok(())
}
impl std::error::Error for DiffSideError {}

/// Loads a source path or a flat JSON snapshot set. Overlays apply only to source.
/// A directory comparison validates the catalog histories of the units in
/// the snapshots. Their hashes do not enter the comparison.
///
/// A source release refusal precedes publication/context validation. For snapshot
/// inputs, an active or interrupted publication marker precedes other directory refusals.
///
/// The source predicate also accepts `.rsdl` files; the restored historical
/// note below lists the earlier `.typl` and `.ridl` source extensions.
///
/// Only IR artifacts are recognised by name — the suffix table (issue #218
/// item 4). Three inputs are refused rather than parsed as source: a file in
/// a non-JSON IR encoding; a directory that holds IR artifacts but neither an
/// `.ir.json` snapshot nor source — no `ridl.toml` and no `.typl`/`.ridl`
/// file directly inside it; and a directory with no source whose `.ir.json`
/// snapshots sit one level below it rather than inside it, which is a path
/// aimed one level too high (issue #230). A fourth is refused before any of
/// those three is considered: a directory — source tree or not — holding an
/// entry named like a snapshot whose metadata cannot be read, which
/// [`snapshot_files`] reports rather than skips (driftsys/ridl#339 case 3).
/// Everything else goes to the compiler as source. The loader refuses a file
/// there whose extension is not a source extension
/// ([`ridl_core::entry_refusal`]), which includes a renamed artifact whose name
/// lost the `.ir.` infix (issue #218); it accepts a `ridl.toml` path, which
/// designates its workspace.
pub fn load_diff_side(
    db: &mut RidlDatabase,
    entry: &Path,
    overlays: &[Overlay],
) -> Result<DiffSide, DiffSideError> {
    load_side(db, entry, overlays, true)
}

/// Loads snapshots and context for a catalog build. The build reads the
/// histories itself, only for units that still need a catalog.
pub fn load_build_baseline(db: &mut RidlDatabase, entry: &Path) -> Result<DiffSide, DiffSideError> {
    load_side(db, entry, &[], false)
}

fn load_side(
    db: &mut RidlDatabase,
    entry: &Path,
    overlays: &[Overlay],
    check_histories: bool,
) -> Result<DiffSide, DiffSideError> {
    if is_ir_json(entry) {
        refuse_snapshot_overlay(entry, overlays)?;
        return Ok(DiffSide {
            packages: load_snapshots(&[entry.to_path_buf()])?,
            system: None,
            remote_context: None,
        });
    }
    if is_non_json_ir(entry) {
        return Err(DiffSideError::NonJsonIr(entry.to_path_buf()));
    }
    if entry.is_dir() {
        let direct_source = is_source_dir(entry);
        let snapshots =
            snapshot_files(entry).map_err(|error| refusal_before_io(entry, overlays, error))?;
        if snapshots.is_empty() {
            if direct_source {
                source_release_preflight(entry, overlays)?;
            } else {
                let context_path = entry.join(crate::baseline_context::CONTEXT_FILE);
                if !ridl_core::fs_probe::exists(&context_path).map_err(|error| {
                    DiffSideError::SourceIo {
                        path: context_path,
                        error,
                    }
                })? && first_non_json_ir_in(entry).is_none()
                    && first_nested_snapshot_dir(entry)
                        .map_err(|error| refusal_before_io(entry, overlays, error))?
                        .is_none()
                {
                    source_release_preflight(entry, overlays)?;
                }
            }
        }
        crate::baseline_context::refuse_interrupted_publication(entry)
            .map_err(DiffSideError::InterruptedPublication)?;
        if !snapshots.is_empty() {
            refuse_snapshot_overlay(entry, overlays)?;
            let packages = load_snapshots(&snapshots)
                .map_err(|error| refusal_before_io(entry, overlays, error))?;
            let context = read_context(entry, &packages).map_err(DiffSideError::Context)?;
            if check_histories {
                validate_histories(entry, &packages)?;
            }
            let remote_context = context.map(|context| context.remote_context());
            return Ok(DiffSide {
                packages,
                system: None,
                remote_context,
            });
        }
        if !direct_source {
            if let Some(context) = read_context(entry, &[]).map_err(DiffSideError::Context)? {
                let remote_context = context.remote_context();
                return Ok(DiffSide {
                    packages: Vec::new(),
                    system: None,
                    remote_context: Some(remote_context),
                });
            }
            if let Some(witness) = first_non_json_ir_in(entry) {
                return Err(DiffSideError::ArtifactDirectory {
                    path: entry.to_path_buf(),
                    witness,
                });
            }
            if let Some(nested) = first_nested_snapshot_dir(entry)
                .map_err(|error| refusal_before_io(entry, overlays, error))?
            {
                return Err(DiffSideError::NestedDirectory {
                    path: entry.to_path_buf(),
                    nested,
                });
            }
        }
    }
    let output =
        crate::compile_workspace_with(db, entry, overlays).map_err(|error| match error {
            ridl_core::LoadError::Io(error) => DiffSideError::SourceIo {
                path: entry.to_path_buf(),
                error,
            },
            error => DiffSideError::Load(error),
        })?;
    if output
        .diagnostics
        .iter()
        .any(|d| d.severity == ridl_core::Severity::Error)
    {
        // `ridl diff` applies no `[lints]` levels (ADR-0024 decision 8), so a
        // lint that is `allow` by default is left out here.
        let mut diagnostics = output.diagnostics;
        ridl_core::lint::drop_allowed_by_default(&mut diagnostics);
        return Err(DiffSideError::Compile {
            diagnostics,
            sources: output.sources,
            hand_off: true,
        });
    }
    // Remote packages resolve local references and remain separate from the
    // local packages the side compares.
    let (remotes, packages): (Vec<_>, Vec<_>) = output
        .checked
        .into_iter()
        .map(|c| c.ir)
        .partition(|ir| crate::is_remote(ir, &output.remote_units));
    let context = capture_context(
        &packages.iter().collect::<Vec<_>>(),
        &remotes.iter().collect::<Vec<_>>(),
        &output.remote_units,
    )
    .map_err(DiffSideError::Context)?;
    let remote_context = context.remote_context();
    Ok(DiffSide {
        packages,
        system: output.system,
        remote_context: Some(remote_context),
    })
}

/// Gives a root release refusal precedence over an input I/O error: for an error
/// from listing or reading the entries of a snapshot directory, returns the
/// refusal of [`source_release_preflight`] when there is one, else `error`. The
/// refusal does not hand off: the input may be a snapshot, which no release
/// selection applies to.
fn refusal_before_io(entry: &Path, overlays: &[Overlay], error: DiffSideError) -> DiffSideError {
    match error {
        DiffSideError::SnapshotDirectory { .. }
        | DiffSideError::SnapshotMetadata { .. }
        | DiffSideError::SnapshotRead { .. }
        | DiffSideError::NestedRead { .. } => match source_release_preflight(entry, overlays) {
            Err(DiffSideError::Compile {
                diagnostics,
                sources,
                ..
            }) => DiffSideError::Compile {
                diagnostics,
                sources,
                hand_off: false,
            },
            _ => error,
        },
        error => error,
    }
}

fn refuse_snapshot_overlay(path: &Path, overlays: &[Overlay]) -> Result<(), DiffSideError> {
    if overlays.is_empty() {
        Ok(())
    } else {
        Err(DiffSideError::OverlayOnSnapshot(path.to_path_buf()))
    }
}
impl std::fmt::Debug for DiffSideError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self, f)
    }
}
/// The one snapshot suffix this surface accepts — baselines and diffs stay
/// `.ir.json` (ADR-0014 decision 5). Drawn from the emit table in `ridlc`
/// rather than spelled here, so the recognition cannot drift from the name
/// the artifact writer uses (issue #218 item 4).
const IR_JSON_SUFFIX: &str = match Emit::IrJson.ir_dump_suffix() {
    Some(suffix) => suffix,
    None => panic!("`ir-json` is an IR dump"),
};

/// Whether `path` is an `.ir.json` snapshot (a file whose name ends
/// [`IR_JSON_SUFFIX`]) rather than a source input.
///
/// `Path::is_file` is `false` on any metadata error as well as on a
/// directory, so an entry named like a snapshot that cannot be read — a
/// symlink whose target is gone — is not a snapshot to this test. That is
/// acceptable for a single named input, which then falls through to the
/// compiler and is reported there, but not for a directory listing, where a
/// skipped entry would read as an absent snapshot: [`snapshot_files`] tells
/// the two apart and reports the entry it cannot read (driftsys/ridl#339).
pub fn is_ir_json(path: &Path) -> bool {
    path.is_file() && has_ir_json_name(path)
}

/// Whether `path`'s file name ends [`IR_JSON_SUFFIX`], whatever the entry
/// behind it is.
pub fn has_ir_json_name(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.ends_with(IR_JSON_SUFFIX))
}

/// Whether `path` is an IR artifact in an encoding the snapshot surface must
/// refuse: every suffix the emit table names except `.ir.json` — prototext
/// (`.ir.txtpb`) and binary (`.ir.binpb`) today. Baselines and diffs stay
/// `.ir.json` (ADR-0014 decision 5) — a committed baseline must be
/// reviewable in a pull request. The suffixes are iterated from the table
/// rather than spelled here, so an encoding added to `ridlc` is refused by
/// name with no edit on this side (issue #218 item 4).
pub fn is_non_json_ir(path: &Path) -> bool {
    path.is_file()
        && path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| {
                Emit::ir_dump_suffixes()
                    .any(|(emit, suffix)| emit != Emit::IrJson && name.ends_with(suffix))
            })
}

/// Whether `path` is a source file by the rule the workspace loader collects
/// with: a file whose extension is `typl`, `ridl` or `rsdl`. Used only to tell
/// a source tree from a snapshot directory ([`is_source_dir`]) — a diff
/// *argument* is never gated on this, because a source file's own name is
/// unconstrained ([`load_diff_side`]).
pub fn is_source_file(path: &Path) -> bool {
    path.is_file()
        && path.extension().is_some_and(|extension| {
            extension == "typl" || extension == "ridl" || extension == "rsdl"
        })
}

/// Whether `dir` is a source tree by its direct contents: it holds a
/// `ridl.toml` or at least one `.typl`, `.ridl` or `.rsdl` file. A snapshot
/// directory — `.ridl/baseline/`, or a build `--out-dir` — holds neither.
pub fn is_source_dir(dir: &Path) -> bool {
    dir.join("ridl.toml").is_file()
        || files_matching(dir, is_source_file).is_ok_and(|files| !files.is_empty())
}

/// The files directly inside `dir` that satisfy `keep`, in file-name order. A
/// directory entry that cannot be read is skipped.
pub fn files_matching(dir: &Path, keep: fn(&Path) -> bool) -> std::io::Result<Vec<PathBuf>> {
    Ok(keep_readable(entry_paths(dir)?, keep))
}

/// [`files_matching`], except that a directory entry that cannot be read is an
/// error instead of a skipped file.
pub fn files_matching_strict(dir: &Path, keep: fn(&Path) -> bool) -> std::io::Result<Vec<PathBuf>> {
    keep_all_or_report(entry_paths(dir)?, keep)
}

/// The path of each entry directly inside `dir`, or the error that kept an
/// entry from being read.
fn entry_paths(dir: &Path) -> std::io::Result<impl Iterator<Item = std::io::Result<PathBuf>>> {
    Ok(std::fs::read_dir(dir)?.map(|entry| entry.map(|entry| entry.path())))
}

/// The paths of `entries` that satisfy `keep`, sorted. An entry that is an
/// error is skipped.
fn keep_readable(
    entries: impl Iterator<Item = std::io::Result<PathBuf>>,
    keep: fn(&Path) -> bool,
) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = entries.flatten().filter(|path| keep(path)).collect();
    files.sort();
    files
}

/// The paths of `entries` that satisfy `keep`, sorted, or the first entry
/// that is an error.
fn keep_all_or_report(
    entries: impl Iterator<Item = std::io::Result<PathBuf>>,
    keep: fn(&Path) -> bool,
) -> std::io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in entries {
        let path = entry?;
        if keep(&path) {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}

/// The `.ir.json` snapshots directly inside `dir`, in file-name order.
pub fn ir_json_files(dir: &Path) -> std::io::Result<Vec<PathBuf>> {
    files_matching(dir, is_ir_json)
}

/// The first non-JSON IR artifact directly inside `dir`, in file-name order —
/// the witness a directory refusal names. A read failure yields `None`: every
/// caller has just listed the same directory through [`snapshot_files`], so
/// its own fallback reports the cause.
pub fn first_non_json_ir_in(dir: &Path) -> Option<PathBuf> {
    files_matching(dir, is_non_json_ir)
        .unwrap_or_default()
        .into_iter()
        .next()
}

/// The first immediate subdirectory of `dir` that itself holds an `.ir.json`
/// snapshot, in name order — the witness a nesting refusal names.
///
/// One level down, and no further. `ridl baseline` publishes one flat
/// directory of snapshots and stages into a *sibling* of it, so snapshots
/// below a snapshot directory are never a layout the toolchain writes: they
/// are the signature of a path aimed one level too high (`.ridl` where
/// `.ridl/baseline` was meant), which is the mistake worth telling apart from
/// an unpublished baseline. Searching deeper would mean walking an arbitrary
/// tree — `--baseline .` at a repository root — to answer a question about
/// the one directory the author named, so a path aimed two or more levels
/// high yields no snapshot from this scan (issue #230). What that empty
/// result means is the caller's decision: `load_baseline` in the `ridl` binary
/// refuses it for an explicit `--baseline` (driftsys/ridl#235) and reads it as
/// an unpublished baseline under auto-discovery, and `load_diff_side` (the
/// `ridl diff` and `ridl_diff` reader) refuses a snapshot directory side whose
/// snapshots sit one level too deep.
///
/// A subdirectory that cannot be listed is exit 2, not a silent `None`. This
/// is the one scan in this file that reads a level *no caller has listed* —
/// [`first_non_json_ir_in`] and [`snapshot_files`] both read only `dir`
/// itself, which the caller has already been through — so the rule
/// [`snapshot_files`] states has to be restated here rather than inherited:
/// a directory that cannot be read must not quietly become a directory that
/// holds nothing. Swallowing the error would let an unreadable
/// `.ridl/baseline/` read as an unpublished baseline and skip the desk check
/// in silence, which is the failure this whole refusal exists to close.
pub fn first_nested_snapshot_dir(dir: &Path) -> Result<Option<PathBuf>, DiffSideError> {
    let unreadable = |path: &Path, error: io::Error| DiffSideError::NestedRead {
        path: path.to_path_buf(),
        error,
    };
    let mut subdirectories: Vec<PathBuf> = Vec::new();
    for entry in std::fs::read_dir(dir)
        .map_err(|e| unreadable(dir, e))?
        .flatten()
    {
        let path = entry.path();
        if ridl_core::fs_probe::is_dir(&path).map_err(|e| unreadable(&path, e))? {
            subdirectories.push(path);
        }
    }
    subdirectories.sort();
    for subdirectory in subdirectories {
        if !ir_json_files(&subdirectory)
            .map_err(|e| unreadable(&subdirectory, e))?
            .is_empty()
        {
            return Ok(Some(subdirectory));
        }
    }
    Ok(None)
}
/// The `.ir.json` snapshots directly inside `dir`, in file-name order, with
/// two failures turned into exit 2 — a comparison against a directory that
/// cannot be listed must not quietly become a comparison against nothing:
///
/// - the directory itself cannot be listed;
/// - an entry named like a snapshot whose metadata cannot be read — a
///   symlink whose target is gone. [`is_ir_json`] is `false` on such an
///   entry, so [`ir_json_files`] would skip it and the directory would read
///   as one snapshot short, which is an absent baseline to every caller:
///   `ridl baseline` would publish over it as a first publication, and
///   `ridl check` under auto-discovery would skip the desk check
///   (driftsys/ridl#339 case 3). The message names the entry, not the
///   directory, because the directory was listed.
///
/// A snapshot-named entry whose metadata reads fine but which is not a file
/// — a directory — is skipped, as [`ir_json_files`] skips it. Entries are
/// stat'ed in file-name order, so the entry a run reports is the same each
/// time. The metadata read follows symlinks, so a link to a readable file
/// is the file it names.
pub fn snapshot_files(dir: &Path) -> Result<Vec<PathBuf>, DiffSideError> {
    let named = files_matching(dir, has_ir_json_name).map_err(|error| {
        DiffSideError::SnapshotDirectory {
            path: dir.to_path_buf(),
            error,
        }
    })?;
    let mut files = Vec::new();
    for path in named {
        let metadata =
            std::fs::metadata(&path).map_err(|error| DiffSideError::SnapshotMetadata {
                path: path.clone(),
                error,
            })?;
        if metadata.is_file() {
            files.push(path);
        }
    }
    Ok(files)
}
/// Match directory entries against the local units. A unit in a foreign
/// snapshot is an arbitrary string and must never be used as a path.
fn validate_histories(dir: &Path, packages: &[ridl_ir::v2::Package]) -> Result<(), DiffSideError> {
    use ridl_core::catalog_history::{FILE_SUFFIX, parse};
    let units: std::collections::BTreeSet<_> = packages.iter().map(ridl_ir::v2::unit_of).collect();
    let paths =
        files_matching_strict(dir, |_| true).map_err(|error| DiffSideError::SnapshotDirectory {
            path: dir.to_owned(),
            error,
        })?;
    for path in paths {
        let unit = path
            .file_name()
            .and_then(|name| name.to_str())
            .and_then(|name| name.strip_suffix(FILE_SUFFIX));
        if unit.is_some_and(|unit| units.contains(unit)) {
            std::fs::read_to_string(&path)
                .and_then(|text| {
                    parse(&text).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
                })
                .map_err(|error| DiffSideError::SourceIo { path, error })?;
        }
    }
    Ok(())
}

fn load_snapshots(files: &[PathBuf]) -> Result<Vec<ridl_ir::v2::Package>, DiffSideError> {
    files
        .iter()
        .map(|file| {
            ridl_ir::v2::load_ir_json(file).map_err(|error| match error {
                ridl_ir::v2::LoadError::Io(error) => DiffSideError::SnapshotRead {
                    path: file.clone(),
                    error,
                },
                ridl_ir::v2::LoadError::Parse(error) => DiffSideError::SnapshotParse {
                    path: file.clone(),
                    error,
                },
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ridl_core::{Overlay, RidlDatabase, Severity};
    use std::fs;

    #[test]
    fn side_context_reads_only_its_own_remote_evidence() {
        let mut side = DiffSide {
            packages: Vec::new(),
            system: None,
            remote_context: None,
        };
        side.remote_context = Some(RemoteContext {
            packages: vec![ridl_ir::v2::Package {
                name: "veh.common".into(),
                unit: "historical".into(),
                ..Default::default()
            }],
            pins: Default::default(),
        });
        let context = diff_side_context(&side);
        assert_eq!(
            context.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(),
            ["ridl.std", "veh.common"]
        );
        assert_eq!(context[1].unit, "historical");
        side.remote_context = None;
        assert_eq!(diff_side_context(&side).len(), 1);
    }

    fn is_txt(path: &Path) -> bool {
        path.extension().is_some_and(|extension| extension == "txt")
    }

    fn entries() -> Vec<std::io::Result<PathBuf>> {
        vec![
            Ok(PathBuf::from("b.txt")),
            Err(std::io::Error::other("unreadable entry")),
            Ok(PathBuf::from("c.md")),
            Ok(PathBuf::from("a.txt")),
        ]
    }

    #[test]
    fn an_unreadable_entry_is_skipped_by_the_lenient_listing() {
        assert_eq!(
            keep_readable(entries().into_iter(), is_txt),
            vec![PathBuf::from("a.txt"), PathBuf::from("b.txt")]
        );
    }

    #[test]
    fn an_unreadable_entry_is_reported_by_the_strict_listing() {
        let error = keep_all_or_report(entries().into_iter(), is_txt).unwrap_err();
        assert_eq!(error.to_string(), "unreadable entry");
    }

    #[test]
    fn the_strict_listing_keeps_and_sorts_when_every_entry_reads() {
        let readable = entries().into_iter().filter(Result::is_ok);
        assert_eq!(
            keep_all_or_report(readable, is_txt).unwrap(),
            vec![PathBuf::from("a.txt"), PathBuf::from("b.txt")]
        );
    }

    fn source() -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("ridl.toml"),
            "[package]\nname = \"p\"\nversion = \"1.0.0\"\n",
        )
        .unwrap();
        let path = dir.path().join("p.typl");
        fs::write(&path, "package p\ntype A: integer [0..1]\n").unwrap();
        (dir, path)
    }
    fn snapshot(dir: &Path) -> PathBuf {
        let (source, _) = source();
        let output = crate::compile_workspace(&mut RidlDatabase::default(), source.path()).unwrap();
        let path = dir.join("p.ir.json");
        fs::write(
            &path,
            ridl_ir::v2::to_json_pretty(&output.checked[0].ir).unwrap(),
        )
        .unwrap();
        path
    }
    fn load(path: &Path, overlays: &[Overlay]) -> Result<DiffSide, DiffSideError> {
        load_diff_side(&mut RidlDatabase::default(), path, overlays)
    }
    #[test]
    fn a_snapshot_file_loads() {
        let dir = tempfile::tempdir().unwrap();
        let result = load(&snapshot(dir.path()), &[]).unwrap();
        assert_eq!(result.packages.len(), 1);
        assert_eq!(result.packages[0].name, "p");
    }
    #[test]
    fn a_source_workspace_ignores_an_unrelated_context_file() {
        let (dir, _) = source();
        fs::write(dir.path().join("context.json"), r#"{"theme":"dark"}"#).unwrap();
        let side = load(dir.path(), &[]);
        assert!(side.is_ok(), "source workspace must compile: {side:?}");
        assert_eq!(side.unwrap().packages[0].name, "p");
    }
    #[test]
    fn a_source_side_with_an_error_is_compile() {
        let (dir, path) = source();
        fs::write(path, "package p\nstruct A {\n  x: Missing\n}\n").unwrap();
        let error = load(dir.path(), &[]).err().unwrap();
        assert_eq!(error.to_string(), "the source side does not compile");
        let DiffSideError::Compile { diagnostics, .. } = error else {
            panic!("expected compile error")
        };
        assert_eq!(
            diagnostics
                .iter()
                .filter(|d| d.severity == Severity::Error)
                .count(),
            1
        );
    }
    #[test]
    fn an_overlay_on_a_snapshot_side_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let path = snapshot(dir.path());
        let error = load(
            &path,
            &[Overlay {
                path: path.clone(),
                text: String::new(),
            }],
        )
        .err()
        .unwrap();
        assert!(matches!(error, DiffSideError::OverlayOnSnapshot(_)));
    }
    #[test]
    fn an_overlay_on_a_snapshot_directory_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        snapshot(dir.path());
        let error = load(
            dir.path(),
            &[Overlay {
                path: dir.path().join("p.typl"),
                text: "package p\ntype A: integer [0..2]\n".into(),
            }],
        )
        .err()
        .unwrap();
        let DiffSideError::OverlayOnSnapshot(path) = error else {
            panic!("expected snapshot overlay refusal")
        };
        assert_eq!(path, dir.path());
    }
    #[test]
    fn an_overlay_reaches_a_source_side() {
        let (dir, path) = source();
        let side = load(
            dir.path(),
            &[Overlay {
                path,
                text: "package p\ntype A: integer [0..1]\ntype B: integer [0..1]\n".into(),
            }],
        )
        .unwrap();
        assert_eq!(
            side.packages[0]
                .decls
                .iter()
                .map(|d| d.name.as_str())
                .collect::<Vec<_>>(),
            ["A", "B"]
        );
    }
    #[test]
    fn a_non_json_ir_file_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("x.ir.txtpb");
        fs::write(&path, "").unwrap();
        let error = load(&path, &[]).err().unwrap();
        assert!(matches!(error, DiffSideError::NonJsonIr(_)));
        assert_eq!(
            error.to_string(),
            format!(
                "{}: `ridl diff` compares `.ir.json` snapshots only (ADR-0014 decision 5); emit the package with `--emit ir-json` to compare it",
                path.display()
            )
        );
    }
    #[test]
    fn an_artifact_directory_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("x.ir.txtpb"), "").unwrap();
        let error = load(dir.path(), &[]).err().unwrap();
        assert!(matches!(error, DiffSideError::ArtifactDirectory { .. }));
        assert_eq!(
            error.to_string(),
            format!(
                "{}: the directory holds IR artifacts (`x.ir.txtpb`) but no `.ir.json` snapshot; `ridl diff` compares `.ir.json` snapshots only (ADR-0014 decision 5); emit the packages with `--emit ir-json` to compare them",
                dir.path().display()
            )
        );
    }
    #[test]
    fn a_nested_snapshot_directory_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let nested = dir.path().join("nested");
        fs::create_dir(&nested).unwrap();
        snapshot(&nested);
        let error = load(dir.path(), &[]).err().unwrap();
        assert!(matches!(error, DiffSideError::NestedDirectory { .. }));
        assert_eq!(
            error.to_string(),
            format!(
                "{}: no `.ir.json` snapshot directly inside, but the subdirectory `nested` holds one; snapshots are read from one directory, never from the directories below it; compare `{}` instead",
                dir.path().display(),
                nested.display()
            )
        );
    }
    #[test]
    fn an_invalid_snapshot_is_a_parse_error() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("x.ir.json");
        fs::write(&path, "{").unwrap();
        let error = load(&path, &[]).err().unwrap();
        assert!(matches!(error, DiffSideError::SnapshotParse { .. }));
        let parse = ridl_ir::v2::load_ir_json(&path).err().unwrap();
        assert_eq!(error.to_string(), format!("{}: {parse}", path.display()));
    }
    #[test]
    fn a_refused_overlay_on_a_source_side_is_load() {
        let (dir, _) = source();
        let error = load(
            dir.path(),
            &[Overlay {
                path: dir.path().join("x.toml"),
                text: String::new(),
            }],
        )
        .err()
        .unwrap();
        assert!(matches!(
            error,
            DiffSideError::Load(ridl_core::LoadError::OverlayNotSource(_))
        ));
    }
    #[test]
    fn a_missing_path_is_an_error_whose_text_is_the_cli_text() {
        let path = Path::new("nope");
        assert!(!path.exists());
        let error = load(path, &[]).err().unwrap();
        assert!(matches!(error, DiffSideError::SourceIo { .. }));
        assert_eq!(error.to_string(), "nope: `nope` does not exist");
    }
    #[cfg(unix)]
    #[test]
    fn an_unreadable_snapshot_directory_is_an_error() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let original = fs::metadata(dir.path()).unwrap().permissions();
        fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o000)).unwrap();
        let result = load(dir.path(), &[]);
        let io = fs::read_dir(dir.path()).err().unwrap();
        fs::set_permissions(dir.path(), original).unwrap();
        let error = result.err().unwrap();
        assert!(matches!(error, DiffSideError::SnapshotDirectory { .. }));
        assert_eq!(
            error.to_string(),
            format!(
                "cannot read the snapshot directory {}: {io}",
                dir.path().display()
            )
        );
    }
    #[cfg(unix)]
    #[test]
    fn an_unreadable_snapshot_file_is_an_error() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let private = dir.path().join("private");
        fs::create_dir(&private).unwrap();
        let target = snapshot(&private);
        let link = dir.path().join("p.ir.json");
        std::os::unix::fs::symlink(target, &link).unwrap();
        let original = fs::metadata(&private).unwrap().permissions();
        fs::set_permissions(&private, fs::Permissions::from_mode(0o000)).unwrap();
        let result = load(dir.path(), &[]);
        let io = fs::metadata(&link).err().unwrap();
        fs::set_permissions(private, original).unwrap();
        let error = result.err().unwrap();
        assert!(matches!(error, DiffSideError::SnapshotMetadata { .. }));
        assert_eq!(
            error.to_string(),
            format!("cannot read the snapshot {}: {io}", link.display())
        );
    }
    #[cfg(unix)]
    #[test]
    fn an_unreadable_ir_json_file_is_a_read_error() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let path = snapshot(dir.path());
        let original = fs::metadata(&path).unwrap().permissions();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
        let result = load(&path, &[]);
        let io = fs::read_to_string(&path).err().unwrap();
        fs::set_permissions(&path, original).unwrap();
        let error = result.err().unwrap();
        assert!(matches!(error, DiffSideError::SnapshotRead { .. }));
        assert_eq!(
            error.to_string(),
            format!("{}: cannot read the IR snapshot: {io}", path.display())
        );
    }
    #[cfg(unix)]
    #[test]
    fn an_unreadable_nested_directory_is_an_error() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let nested = dir.path().join("nested");
        fs::create_dir(&nested).unwrap();
        let original = fs::metadata(&nested).unwrap().permissions();
        fs::set_permissions(&nested, fs::Permissions::from_mode(0o000)).unwrap();
        let result = load(dir.path(), &[]);
        let io = fs::read_dir(&nested).err().unwrap();
        fs::set_permissions(&nested, original).unwrap();
        let error = result.err().unwrap();
        assert!(matches!(error, DiffSideError::NestedRead { .. }));
        assert_eq!(
            error.to_string(),
            format!("cannot read {}: {io}", nested.display())
        );
    }

    /// A root release refusal found while a snapshot input could not be read
    /// replaces the input error and never hands off, for the metadata, read
    /// and nested-read errors.
    #[cfg(unix)]
    #[test]
    fn a_root_refusal_found_beside_an_unreadable_snapshot_input_does_not_hand_off() {
        use std::os::unix::fs::PermissionsExt;
        for case in ["metadata", "read", "nested"] {
            let ws = tempfile::tempdir().unwrap();
            fs::write(
                ws.path().join("ridl.toml"),
                "[package]\nname = \"p\"\nversion = \"1.0.0\"\nridl-version = \"99.0.0\"\n",
            )
            .unwrap();
            let snap = ws.path().join("snap");
            fs::create_dir(&snap).unwrap();
            let locked = match case {
                "metadata" => {
                    let private = snap.join("private");
                    fs::create_dir(&private).unwrap();
                    let target = snapshot(&private);
                    std::os::unix::fs::symlink(target, snap.join("p.ir.json")).unwrap();
                    private
                }
                "read" => snapshot(&snap),
                _ => {
                    let nested = snap.join("nested");
                    fs::create_dir(&nested).unwrap();
                    nested
                }
            };
            let original = fs::metadata(&locked).unwrap().permissions();
            fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
            let readable = if locked.is_dir() {
                fs::read_dir(&locked).is_ok()
            } else {
                fs::read(&locked).is_ok()
            };
            let result = load(&snap, &[]);
            fs::set_permissions(&locked, original).unwrap();
            if readable {
                eprintln!("skipped: the process is not bound by permissions");
                return;
            }
            let Err(DiffSideError::Compile {
                diagnostics,
                hand_off,
                ..
            }) = result
            else {
                panic!("{case}: expected the root refusal, got {result:?}")
            };
            assert_eq!(diagnostics[0].code, ridl_core::DiagCode::MANI_026, "{case}");
            assert!(!hand_off, "{case}");
        }
    }

    /// A directory that can be searched but not listed holds a manifest whose
    /// pin is refused; the refusal replaces the listing error.
    #[cfg(unix)]
    #[test]
    fn a_root_refusal_replaces_a_snapshot_directory_listing_error() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("ridl.toml"),
            "[package]\nname = \"p\"\nversion = \"1.0.0\"\nridl-version = \"99.0.0\"\n",
        )
        .unwrap();
        let original = fs::metadata(dir.path()).unwrap().permissions();
        fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o111)).unwrap();
        let listable = fs::read_dir(dir.path()).is_ok();
        let result = load(dir.path(), &[]);
        fs::set_permissions(dir.path(), original).unwrap();
        if listable {
            eprintln!("skipped: the process is not bound by directory permissions");
            return;
        }
        let Err(DiffSideError::Compile {
            diagnostics,
            hand_off,
            ..
        }) = result
        else {
            panic!("expected the root refusal, got {result:?}")
        };
        assert_eq!(diagnostics[0].code, ridl_core::DiagCode::MANI_026);
        assert!(!hand_off);
    }

    /// A source input's root refusal may hand off.
    #[test]
    fn a_root_refusal_of_a_source_input_hands_off() {
        let (dir, _) = source();
        fs::write(
            dir.path().join("ridl.toml"),
            "[package]\nname = \"p\"\nversion = \"1.0.0\"\nridl-version = \"99.0.0\"\n",
        )
        .unwrap();
        let Err(DiffSideError::Compile { hand_off, .. }) = load(dir.path(), &[]) else {
            panic!("expected the root refusal")
        };
        assert!(hand_off);
    }

    /// A directory that can be listed but not searched holds entries whose
    /// type cannot be read; the scan for nested snapshots reports one.
    #[cfg(unix)]
    #[test]
    fn the_nested_snapshot_scan_reports_an_entry_whose_type_cannot_be_read() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("sub")).unwrap();
        fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o444)).unwrap();
        let listable = fs::read_dir(dir.path()).is_ok();
        let searchable = fs::metadata(dir.path().join("sub")).is_ok();
        let result = first_nested_snapshot_dir(dir.path());
        fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o755)).unwrap();
        if searchable || !listable {
            eprintln!("skipped: the process is not bound by directory permissions");
            return;
        }
        assert!(
            matches!(&result, Err(DiffSideError::NestedRead { .. })),
            "{result:?}"
        );
    }
}
