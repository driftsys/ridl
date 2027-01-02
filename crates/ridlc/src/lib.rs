//! The `ridlc` compile pipeline as a library.
//!
//! [`compile`] runs the pipeline end to end over a single source file: it wraps
//! the source in a single-file synthetic package, resolves it
//! ([`resolve_package`]), checks and lowers it to IR v2 ([`check_package`]),
//! runs the semantic workspace passes ([`check_workspace`]) and design lints
//! ([`check_design_lints`]), and generates Rust source. The function is total:
//! it never panics. Every parser,
//! resolver, and checker diagnostic is a coded [`Diagnostic`]
//! collected into [`CompileOutput::diagnostics`]; if the Rust backend fails,
//! its error joins that list and [`CompileOutput::rust_source`] is left
//! empty. The caller (the CLI or a test) renders the diagnostics against
//! [`CompileOutput::sources`] and decides what a non-empty diagnostic list
//! means.
//!
//! [`check_source`] is [`compile`]'s check-only sibling over the same
//! single-file front end — every check, no Rust generation — returned as a
//! [`CliRun`] rather than a [`CompileOutput`]. It is the single-file oracle
//! behind `ridl mcp`'s `ridl_check` tool. `ridl check --format json` does not
//! call it: it goes through [`run_check`], which loads a workspace from disk,
//! with its `interfaces.lock` and `ridl.lock` files. Once the workspace is
//! loaded, the two faces run the same passes, and they render the result with
//! the same `ridl_core::diag::to_json`.
//!
//! [`compile_workspace`] is the same pipeline over the loaded package model —
//! a `.typl` file, a package directory, or a workspace root ([`ridl_core::load_workspace`])
//! — returning the per-package IR and the merged, render-ready diagnostics
//! (load + parse + resolve + check). It is the library face the language server
//! drives; it reads the remote units of the manifest's `[imports]` from
//! `vendor/`, then the cache, and never fetches or writes `ridl.lock`.
//!
//! [`run_check`] and [`run_build`] are the stable command drivers shared by the
//! `ridlc` plumbing binary and the `ridl` porcelain facade (concept note §8.1):
//! they load the same workspace with the caller's [`Frozen`] mode — a fetch
//! and the `ridl.lock` round trip under [`Frozen::No`] — and, for `build`,
//! write the selected [`Emit`] artifacts. [`run_build_with`]
//! is `run_build` plus the codegen plugins of `--plugin`, run through the
//! process host in [`plugin`] (ADR-0020 decision 10); every code emit but
//! [`Emit::Catalog`], and every plugin, is reached through one contract,
//! [`codegen::Backend`], over the request [`codegen_request`] builds
//! (ADR-0020 decision 9). [`Emit::Catalog`] writes its file directly, with
//! the bytes `ridl_descriptor::lower` returns, and a lowering failure stops
//! the build with exit code 2.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

mod attach_lint;
pub mod deps;
mod design_lints;
mod link_encodings;
pub use design_lints::{check_design_lints, cohesion_groups};
pub mod baseline_context;
pub mod diff_side;
pub use diff_side::{DiffSide, DiffSideError, diff_side_context, load_diff_side};
pub mod plugin;

/// Serializes the write of a file this test binary then executes against
/// every child it spawns (driftsys/ridl#729).
///
/// `execve` fails with `ETXTBSY` when the file is open for writing in any
/// process. A plugin test writes a shell script and then runs it, and the
/// descriptor of that write lives for the length of the write. A child
/// forked in that instant by another test inherits the descriptor — the
/// descriptor is close-on-exec, but it is closed at the child's `exec`, not
/// at its `fork` — and holds it until then, so the plugin test's own `exec`
/// can land in that gap and fail.
///
/// The write side is taken while the script is written; the read side is
/// taken across every other `Command` this binary spawns. So a script write
/// excludes every fork, while forks do not exclude each other and a `rustc`
/// proof still runs beside another.
///
/// All three spawn sites in `src/` take the read side: the two `rustc`
/// proofs here, and the plugin host itself, which takes it at its own spawn
/// under `cfg(test)` rather than at each call site, so a test that runs a
/// plugin is covered however it is written. A test under `tests/` is a
/// separate process and inherits nothing.
///
/// This cannot be exercised on macOS, which does not raise `ETXTBSY` for a
/// file open for writing — not even one the exec'ing process holds itself —
/// so no test pins it and the window is removed by construction instead.
#[cfg(test)]
pub(crate) static SPAWNS: std::sync::RwLock<()> = std::sync::RwLock::new(());

/// The read side of [`SPAWNS`], held across a `Command` spawn.
#[cfg(test)]
pub(crate) fn spawning() -> std::sync::RwLockReadGuard<'static, ()> {
    SPAWNS
        .read()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

use ridl_core::TimingDefaults;
use ridl_core::db::InputFile;
use ridl_core::diag::{
    DiagCode, Diagnostic, FileId, Severity, SourceMap, Span, house_style_message, remap_diagnostics,
};
use ridl_core::lint::{
    LintScopes, apply_lint_levels, drop_allowed_by_default, report_lint_directives,
};
use ridl_core::package::{InstanceLockFile, Package, PackageOrigin, Workspace};
use ridl_core::{
    Cache, Frozen, LoadedWorkspace, MaterializedUnit, RemoteAccess, RidlDatabase,
    load_workspace_with_remotes, parse_file, std_package,
};
mod release;
pub use release::running_release;
use ridl_ir::catalog_hash::CompatibleHashes;
use ridl_ir::codegen::{self, v1};
use ridl_sem::{
    CheckedPackage, CheckedSystem, CheckedWorkspace, InstanceNumbering, Resolution, check_package,
    check_workspace, instance_lock_diagnostics, lower_system, number_instances, resolve_package,
    unclaimed_backend_keys,
};
use ridl_syntax::ast::{AstNode as _, SourceFile};
use rowan::TextRange;

/// The result of [`compile`]: the generated Rust source, the lowered IR v2
/// package, every coded diagnostic, and the source map the diagnostics point
/// into (for rendering).
pub struct CompileOutput {
    pub rust_source: String,
    pub package: ridl_ir::v2::Package,
    pub diagnostics: Vec<Diagnostic>,
    pub sources: SourceMap,
}

/// The checked front end of one source text: parser, resolver, and checker
/// diagnostics, the source map they are remapped onto, and the IR the checker
/// produced.
struct FrontEnd {
    diagnostics: Vec<Diagnostic>,
    sources: SourceMap,
    /// The one file the source was interned as — the backend's error arm
    /// points its diagnostic at it.
    file: FileId,
    ir: ridl_ir::v2::Package,
}

/// Parses, resolves, and checks `text` (registered under `path`) as a
/// single-file synthetic package named from its `package` declaration, falling
/// back to the path's file stem — the loader's single-file rule. The
/// profile follows `path`'s extension. The package is the one member of a
/// synthetic workspace, and [`check_loaded`] runs over it the passes
/// `ridl check` runs after its load: parser → resolver → checker, then the
/// workspace-wide passes, with the spans remapped onto this function's own
/// [`SourceMap`]. What `ridl check` reads from disk is not here: the package
/// has no `interfaces.lock`, so RIDL-409 and RIDL-410 do not arise, no import
/// is materialized against `ridl.lock`, and no `.ridl/baseline/` snapshot is
/// compared.
fn front_end(path: &str, text: &str) -> FrontEnd {
    let mut db = RidlDatabase::default();
    let std = std_package(&mut db);
    let input = InputFile::new(&db, path.to_string(), text.to_string());

    let mut sources = SourceMap::new();
    let file = sources.file_id(path, text);

    let ast = SourceFile::cast(parse_file(&db, input).syntax())
        .expect("parser roots every tree in a SourceFile");
    let package_name = declared_package_name(&ast).unwrap_or_else(|| module_name_from_path(path));
    let pkg = Package::new(
        &db,
        package_name.clone(),
        package_name,
        vec![input],
        PackageOrigin::WorkspaceMember,
        BTreeMap::new(),
        TimingDefaults::default(),
        None,
    );
    let workspace = Workspace::new(&db, vec![pkg], BTreeMap::new());

    let mut compiled = check_loaded(
        &db,
        std,
        LoadedWorkspace {
            workspace,
            diagnostics: Vec::new(),
            sources,
            // No manifest: the registry defaults apply (ADR-0024
            // decision 10).
            lints: LintScopes::default(),
            // No manifest: no header file.
            codegen_header: None,
            backends: BTreeMap::new(),
            // No manifest: no `[limits]` table.
            unit_limits: BTreeMap::new(),
            report_scope: None,
            // A source text has no directory, so no unit is recorded.
            units: BTreeMap::new(),
            // No manifest: no root package name.
            root_package: None,
            // No manifest: no `[imports]` and no remote unit.
            imports: BTreeMap::new(),
            remote_units: BTreeMap::new(),
            // A source text has no directory, so no `instances.lock`.
            instance_lock: None,
            instance_lock_dir: PathBuf::new(),
        },
    );
    // The callers, `check_source` and `compile`, report their diagnostics, so
    // the levels apply here, with the empty scopes: every lint gets its
    // registry default (ADR-0024 decision 6).
    report_lint_directives(
        &mut compiled.diagnostics,
        &compiled.sources,
        NOT_RAISED_BY_COMPILE,
    );
    apply_lint_levels(
        &mut compiled.diagnostics,
        &compiled.sources,
        &compiled.lints,
    );
    let ir = compiled
        .checked
        .into_iter()
        .next()
        .expect("the synthetic workspace has one package")
        .ir;
    FrontEnd {
        diagnostics: compiled.diagnostics,
        sources: compiled.sources,
        file,
        ir,
    }
}

/// Checks `text` (registered under `path`) without running any backend: the
/// single-file oracle behind `ridl mcp`'s `ridl_check` tool. `ridl check
/// --format json` calls [`run_check`] instead, which loads a workspace from
/// disk; once it is loaded, the two run the same passes, through one private
/// driver. The source has no `interfaces.lock` and no `ridl.lock`, so the
/// checks of those two files do not run here.
pub fn check_source(path: &str, text: &str) -> CliRun {
    let front = front_end(path, text);
    CliRun {
        diagnostics: front.diagnostics,
        sources: front.sources,
        lints: LintScopes::default(),
        usage_error: false,
    }
}

/// Compiles `text` (registered under `path`) end to end.
///
/// The pipeline is `parse_file` (through the salsa database) →
/// `resolve_package` → `check_package` → `check_workspace` →
/// `check_design_lints` → `generate`.
/// Diagnostics are concatenated in that order: parser errors first, then
/// resolver, then checker, then semantic workspace passes, RSDL-804 and design
/// lints, then any Rust backend error. The source becomes a single-file synthetic package
/// named from its `package` declaration, falling back to the path's file stem
/// — the loader's single-file rule.
///
/// The package-scoped passes stamp their spans with a [`FileId`] indexing the
/// package's files in order; [`remap_diagnostics`] rewrites them onto the
/// [`SourceMap`] `front_end` created, before they are merged.
pub fn compile(path: &str, text: &str) -> CompileOutput {
    let FrontEnd {
        mut diagnostics,
        sources,
        file,
        ir,
    } = front_end(path, text);

    let rust_source = match ridl_backend_rust::generate(&ir) {
        // The Rust backend returns Rust plus a C header; this pre-CLI plumbing
        // path keeps only the Rust source. Task 20 wires the C header emit.
        Ok(generated) => generated.rust_source,
        Err(err) => {
            // The backend does not carry source ranges yet, so its diagnostic
            // has no code and points at the file start.
            diagnostics.push(error_diagnostic(
                "",
                err.message,
                file,
                TextRange::default(),
            ));
            String::new()
        }
    };

    CompileOutput {
        rust_source,
        package: ir,
        diagnostics,
        sources,
    }
}

/// The dotted name of the file's `package` declaration, with trivia between
/// its tokens dropped; `None` when no declaration parses (the parser already
/// reported FORM-104).
fn declared_package_name(ast: &SourceFile) -> Option<String> {
    let name = ast.package_decl()?.qualified_name()?;
    let text: String = name
        .syntax()
        .descendants_with_tokens()
        .filter_map(|element| element.into_token())
        .filter(|token| !token.kind().is_trivia())
        .map(|token| token.text().to_string())
        .collect();
    (!text.is_empty()).then_some(text)
}

/// Builds an error-severity [`Diagnostic`] from a pass's `code`, `message`,
/// and source `range`.
fn error_diagnostic(
    code: &'static str,
    message: String,
    file: FileId,
    range: TextRange,
) -> Diagnostic {
    Diagnostic {
        code: DiagCode(code),
        severity: Severity::Error,
        message,
        primary: Span { file, range },
        labels: Vec::new(),
        fixits: Vec::new(),
    }
}

/// Derives a module name from the input path's file stem, e.g.
/// `walking_skeleton.typl` becomes `walking_skeleton`; falls back to `module`.
pub fn module_name_from_path(path: &str) -> String {
    std::path::Path::new(path)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("module")
        .to_string()
}

// ==========================================================================
// Workspace compile — the library face for the CLIs and the LSP.
// ==========================================================================

/// The result of [`compile_workspace`]: the checked, lowered IR for every
/// package in the loaded workspace, the merged render-ready diagnostics, and the
/// source map the diagnostics point into.
///
/// `diagnostics` gathers every diagnostic the workspace produced — the loader's
/// (manifest and package↔directory law), the parser's, the resolver's, and the
/// checker's — each already remapped onto `sources`, so a caller renders them
/// with [`render`](ridl_core::diag::render()) and keys the exit code on the
/// presence of an [`Error`](Severity::Error). `checked` carries the per-package
/// IR so the language server can serve it.
///
/// `resolutions` and `std_ir` exist so a consumer can resolve a name the way the
/// checker did rather than the way one package's `decls` happen to spell it
/// (ADR-0008 decision 15). A lowered IR reference is canonical — bare for a
/// same-package declaration, `package.Name` across packages — so `checked` plus
/// `std_ir` is the complete set of packages a canonical reference can name, and
/// `resolutions` is the only place the **written** name of an import (its alias)
/// is mapped back onto the declaration it stands for.
pub struct WorkspaceOutput {
    pub checked: Vec<CheckedPackage>,
    /// Each checked package's resolved local name view, in `checked` order and
    /// one per entry — the two are filled in the same loop, so index `i` of one
    /// always describes index `i` of the other.
    ///
    /// Positional rather than keyed by package name **because a package name is
    /// not a key**: two workspace members may declare the same `[package] name`,
    /// which the toolchain currently accepts with no diagnostic at all, and a
    /// name-keyed map would then silently hand one member the other's view.
    ///
    /// Each entry is what the resolver built (the package's own declarations,
    /// `ridl.std`, and the alias-aware imports, ADR-0002 §5). Its keys are
    /// **local** spellings, so `import fleet.legacy.DoorFault as LegacyFault` is
    /// keyed `LegacyFault` while the [`Symbol`](ridl_sem::Symbol) it maps to
    /// still names `fleet.legacy.DoorFault`. Resolving a written name any other
    /// way — by scanning packages for a matching declared name, say — mis-binds
    /// under an alias and under a cross-package name collision.
    pub resolutions: Vec<Resolution>,
    /// Manifest import maps, in the same order as `checked`.
    pub imports: Vec<BTreeMap<String, String>>,
    /// The lowered IR of the built-in `ridl.std` package (typl Appendix A).
    ///
    /// `ridl.std` is deliberately absent from
    /// [`Workspace::packages`](ridl_core::package::Workspace::packages) and is
    /// threaded through the passes as a parameter, so it never appears in
    /// `checked`. A canonical reference can still name it — every package
    /// implicitly imports all of it (typl §3.2) — and without its IR a consumer
    /// resolving `ridl.std.Duration` or `ridl.std.Timestamp` finds nothing.
    ///
    /// Its own diagnostics are not merged into `diagnostics`: the source is
    /// compiled into the binary and version-locked to it, so a finding there is
    /// a compiler defect and not a statement about the user's workspace. It is
    /// covered by `ridl-core`'s own asset tests.
    pub std_ir: ridl_ir::v2::Package,
    /// The lowered rsdl system (rsdl reference §13), or `None` when the
    /// workspace declares no `system` or an error in its closure blocks the
    /// lowering. A deployment an RSDL-7xx error blocks is absent from it.
    pub system: Option<ridl_ir::v2::System>,
    /// The name of every `deployment` the source declares, in declaration
    /// order — including one an RSDL-7xx error blocked, which `system` leaves
    /// out. [`select_deployment`] counts these, not the lowered system's, to
    /// decide whether the workspace has exactly one deployment.
    pub declared_deployments: Vec<String>,
    /// The diagnostics with the severities the emit sites chose. The lint
    /// levels of `lints` are not applied here (ADR-0024 decision 8): a
    /// consumer that reports to a person or an agent applies them itself.
    pub diagnostics: Vec<Diagnostic>,
    pub sources: SourceMap,
    /// The lint scopes the loader resolved from every `[lints]` table, for a
    /// consumer that reports `diagnostics` (ADR-0024 decision 6).
    pub lints: LintScopes,
    /// The member directory the entry lies in
    /// ([`LoadedWorkspace::report_scope`]). `diagnostics` covers the whole
    /// workspace; a consumer that reports them passes this to
    /// [`retain_in_report_scope`].
    pub report_scope: Option<PathBuf>,
    /// The remote units the load took (ADR-0002 §5), keyed by unit name;
    /// `checked` holds their packages beside the consumer's. A consumer that
    /// publishes, locks, tests or diffs the workspace's own packages tells
    /// them apart with [`is_remote`].
    pub remote_units: BTreeMap<String, MaterializedUnit>,
    /// The number of every instance of the system (rsdl §7), from the root
    /// `instances.lock`. Empty when the workspace declares no `system`.
    pub instances: InstanceNumbering,
    /// The directory the `instances.lock` is read from and `ridl lock` is
    /// given ([`LoadedWorkspace::instance_lock_dir`]).
    pub instance_lock_dir: PathBuf,
}

/// The lowered IR of the built-in `ridl.std` package (typl Appendix A), checked
/// on its own, the same pass [`compile_workspace`] runs for
/// [`WorkspaceOutput::std_ir`]. A consumer that holds IR snapshots and no
/// compiled workspace uses it to resolve a `ridl.std` reference: `ridl diff`
/// passes it with each side's own remote packages ([`diff_side_context`]) to
/// `ridl_diff::diff_workspaces_with_contexts`, since no snapshot carries
/// `ridl.std` (driftsys/ridl#598).
pub fn std_ir() -> ridl_ir::v2::Package {
    let mut db = RidlDatabase::default();
    let std = std_package(&mut db);
    let workspace = Workspace::new(&db, Vec::new(), BTreeMap::new());
    check_package(&db, workspace, std, std).ir
}

/// Loads the workspace reachable from `entry`, then resolves and checks every
/// package in it.
///
/// `entry` is a `.typl` file (single-file mode), a package directory, or a
/// workspace root — whatever [`ridl_core::load_workspace`] accepts. The
/// remote units of the manifest's `[imports]` are read from `vendor/`, then
/// the cache, under [`Frozen::Yes`]: nothing is fetched and `ridl.lock` is
/// never written, so the language server can drive this on every edit
/// without touching the filesystem beyond the load. A pin neither holds is
/// MANI-104; the command drivers ([`run_check`], [`run_build`]) are the ones
/// that fetch.
///
/// `Err` is reserved for a filesystem failure while loading (the entry does not
/// exist, or a file cannot be read); every content problem is a [`Diagnostic`].
pub fn compile_workspace(db: &mut RidlDatabase, entry: &Path) -> std::io::Result<WorkspaceOutput> {
    compile_workspace_with(db, entry, &[]).map_err(load_io_error)
}

fn load_io_error(error: ridl_core::LoadError) -> std::io::Error {
    match error {
        ridl_core::LoadError::Io(e) => e,
        _ => unreachable!("no overlay error is possible without overlays"),
    }
}

/// Compiles a workspace with unsaved source overlays, without writes or
/// fetches: the remote units are read under [`Frozen::Yes`], as
/// [`compile_workspace`] reads them.
pub fn compile_workspace_with(
    db: &mut RidlDatabase,
    entry: &Path,
    overlays: &[ridl_core::Overlay],
) -> Result<WorkspaceOutput, ridl_core::LoadError> {
    compile_workspace_with_access(
        db,
        entry,
        overlays,
        RemoteAccess::new(Frozen::Yes, &Cache::user_default()),
    )
}

/// [`compile_workspace_with`] with the remote access the caller chooses:
/// `ridl vendor` passes [`RemoteAccess::refresh`], which reads the cache,
/// fetches what it does not hold, and rewrites `ridl.lock`.
pub fn compile_workspace_with_access(
    db: &mut RidlDatabase,
    entry: &Path,
    overlays: &[ridl_core::Overlay],
    access: RemoteAccess<'_>,
) -> Result<WorkspaceOutput, ridl_core::LoadError> {
    let Compiled {
        workspace,
        std,
        checked,
        resolutions,
        imports,
        system,
        diagnostics,
        sources,
        lints,
        report_scope,
        remote_units,
        instances,
        instance_lock_dir,
        ..
    } = load_and_check(db, entry, overlays, access)?;
    // System lowering resolves references into the standard package.
    let std_ir = check_package(&*db, workspace, std, std).ir;
    let packages: Vec<&ridl_ir::v2::Package> = checked.iter().map(|package| &package.ir).collect();
    let declared_deployments = declared_deployments(&system);
    let system = lower_workspace_system(&system, &packages, &std_ir, &instances);
    Ok(WorkspaceOutput {
        checked,
        resolutions,
        imports,
        std_ir,
        system,
        declared_deployments,
        diagnostics,
        sources,
        lints,
        report_scope,
        remote_units,
        instances,
        instance_lock_dir,
    })
}

/// Keeps the diagnostics a command reports for an entry inside a workspace
/// member: those whose primary span is in a file under `scope`, the member
/// directory ([`LoadedWorkspace::report_scope`]), and those on the workspace
/// root's `ridl.toml` and `instances.lock` — those of a directory above
/// `scope` — because
/// the root's `[imports]`, `[lints]` and `members` govern the member, so a
/// problem there (MANI-007, for one) is the member's to see. A diagnostic
/// with no file path is kept, and so is one in a file under any of
/// `remote_dirs`, the directories a remote unit is read from
/// ([`remote_dirs`]): a remote unit's error is every member's to see,
/// whatever the scope. With `scope` `None` every diagnostic is kept. The
/// whole workspace is still loaded and checked; this only narrows what is
/// reported (ADR-0024 decision 9, as ADR-0026 amends it).
pub fn retain_in_report_scope(
    diagnostics: &mut Vec<Diagnostic>,
    sources: &SourceMap,
    scope: Option<&Path>,
    remote_dirs: &[PathBuf],
) {
    diagnostics.retain(|diagnostic| in_report_scope(diagnostic, sources, scope, remote_dirs));
}

/// Whether [`retain_in_report_scope`] keeps `diagnostic`.
pub fn in_report_scope(
    diagnostic: &Diagnostic,
    sources: &SourceMap,
    scope: Option<&Path>,
    remote_dirs: &[PathBuf],
) -> bool {
    let Some(scope) = scope else {
        return true;
    };
    match sources.path(diagnostic.primary.file) {
        Some(path) => {
            let path = Path::new(path);
            path.starts_with(scope)
                || is_manifest_above(path, scope)
                || remote_dirs.iter().any(|dir| path.starts_with(dir))
        }
        None => true,
    }
}

/// The directories a remote unit is read from, for
/// [`retain_in_report_scope`]: the directory of each loaded remote unit, the
/// `vendor/` directory of the manifest root governing `entry`
/// ([`ridl_core::VENDOR_DIR`]; none in single-file mode), and the root of
/// `cache`. The last two hold the tree of a unit that was materialized but
/// not loaded — one whose manifest drew MANI-014, spanned at that manifest,
/// is in no entry of `remote_units`.
pub fn remote_dirs(
    remote_units: &BTreeMap<String, MaterializedUnit>,
    cache: &Cache,
    entry: &Path,
) -> Vec<PathBuf> {
    remote_units
        .values()
        .map(|unit| unit.dir.clone())
        .chain(manifest_root_of(entry).map(|root| root.join(ridl_core::VENDOR_DIR)))
        .chain(std::iter::once(cache.root.clone()))
        .collect()
}

/// Whether `package` belongs to a loaded remote unit.
pub fn is_remote(
    package: &ridl_ir::v2::Package,
    remote_units: &BTreeMap<String, MaterializedUnit>,
) -> bool {
    remote_units.contains_key(ridl_ir::v2::unit_of(package))
}

/// Whether `path` is the `ridl.toml` or the `instances.lock` of a directory at
/// or above `scope`: the workspace root's manifest or instance lock, for a
/// member scope. The instance lock numbers the whole workspace's system, so a
/// finding on it (RSDL-314, RSDL-315) is every member's to see. A sibling
/// member's manifest is not, because its directory is beside `scope`, not above
/// it.
fn is_manifest_above(path: &Path, scope: &Path) -> bool {
    path.file_name()
        .is_some_and(|name| name == "ridl.toml" || name == ridl_core::instance_lock::FILE_NAME)
        && path.parent().is_some_and(|dir| scope.starts_with(dir))
}

/// A build artifact `ridlc build --emit` can write for each package.
#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum Emit {
    /// Idiomatic Rust source, written to `<base>.rs`.
    ///
    /// In package and workspace mode a build also writes `lib.rs` and
    /// `Cargo.toml` into the output directory, once per build rather than once
    /// per package: generated code names a cross-package reference as
    /// `crate::veh::…`, so the flat per-package files only resolve from inside
    /// one crate. `lib.rs` is the module tree that makes them reachable at
    /// those paths and `Cargo.toml` is what makes the directory a crate at
    /// all. Single-file mode writes neither — it writes only `<stem>.rs`,
    /// the same asymmetry documented on [`Emit::TypeScript`].
    ///
    /// Two cases write neither file, and each is a build that writes nothing
    /// at all rather than a partial crate: a build that draws an
    /// error-severity diagnostic, from the compile or from a backend
    /// ([`write_crate_files`]), and a build whose output directory already
    /// holds a `lib.rs` or a `Cargo.toml` that ridlc did not write
    /// ([`crate_file_refusals`]).
    ///
    /// A package `veh.common` alongside a type named `common` in package
    /// `veh` is one legal naming case that needs a special path: the child
    /// package's module hides the type at `veh::common`, so generated code
    /// names the type as `crate::veh::__ridl_package::common`, and a consumer
    /// can write the same path (driftsys/ridl#416).
    Rust,
    /// The lowered IR v2 as exact-decimal JSON, written to `<base>.ir.json`,
    /// and the lowered system to `<pkg.Name>.system.json`.
    IrJson,
    /// The lowered IR v2 as prototext, written to `<base>.ir.txtpb`, and the
    /// lowered system to `<pkg.Name>.system.txtpb`.
    ///
    /// The inspection encoding (ADR-0014 decisions 4 and 9): emittable, but
    /// not a recommended interchange form.
    IrText,
    /// The lowered IR v2 as protobuf binary, written to `<base>.ir.binpb`,
    /// and the lowered system to `<pkg.Name>.system.binpb`.
    ///
    /// A derived encoding (ADR-0014 decisions 4 and 9, the latter amended
    /// 2026-09-22): the compact form, whose reader stops 100 message levels
    /// below the root where the canonical JSON has no such bound.
    IrBinary,
    /// Idiomatic TypeScript source, written to `<base>.ts`, and the codec
    /// module `<base>.codec.ts` with `[backend.typescript] codec = true`.
    /// Also writes `__ridl_instances.ts` when the workspace declares a system.
    ///
    /// The flag value is spelled `typescript` rather than the derived
    /// `type-script`: the language emits are named after the language, as
    /// `rust` is.
    ///
    /// The `.ts` extension is forced rather than chosen **in package and
    /// workspace mode**, where `base` is the package name: one generated module
    /// imports another as `./<package-name>`, which resolves only against a
    /// file named `<package-name>.ts`. Single-file mode names artifacts after
    /// the input file stem instead ([`run_build`]), so `ridlc build
    /// common.typl` writes `common.ts` for `package veh.common`, and a sibling
    /// module importing `./veh.common` would not resolve against it. The Rust
    /// emit carries the same asymmetry, and both keep it.
    #[value(name = "typescript")]
    TypeScript,
    /// The proto3 schema, written to `<base>.proto`.
    ///
    /// A wire backend: the typl surface plus the interaction identity table,
    /// and nothing above them (ADR-0013 decision 2).
    Proto,
    /// The FlatBuffers schema, written to `<base>.fbs`.
    ///
    /// A wire backend: the typl surface plus the interaction identity table,
    /// and nothing above them (ADR-0013 decision 2).
    Flatbuffers,
    /// The podbuf C header, written to `<base>.h`.
    ///
    /// A wire backend: the header a C consumer reads a verified podbuf buffer
    /// through, with no library.
    Podbuf,
    /// The lowered codegen model (`ridl.codegen.v1`) as canonical protobuf
    /// JSON, written to `<base>.codegen.json`.
    ///
    /// It is the payload a codegen request carries (ADR-0020 decisions 8 and
    /// 9), the same JSON value as the request's `model`, so a plugin's
    /// fixture is a file `ridlc` wrote. It is classified with the code emits
    /// rather than the IR dumps: the model is lowered over the same scope a
    /// code emit reads, `ridl.std` included, and `ridl baseline` publishes
    /// only `.ir.json` artifacts.
    CodegenModel,
    /// The whole codegen request a build hands a backend, as canonical
    /// protobuf JSON, written to `<base>.codegen-request.json`.
    ///
    /// The artifact a plugin author debugs against: the request their plugin
    /// would receive for this package, without running the plugin. Its
    /// `model` field is the value [`Emit::CodegenModel`] writes, so the two
    /// emits state one fact.
    ///
    /// Its options come from `[backend.codegen-request]`, and unlike the
    /// model backend it accepts them rather than refusing them: `options` is
    /// a field of the request, and an emit that refused options could never
    /// write a request with any. It is classified with the code emits for
    /// the same reason [`Emit::CodegenModel`] is.
    CodegenRequest,
    /// The catalog descriptor an engine reads, written to
    /// `<unit>.catalog.binfb` for every unit that declares an interface or a
    /// service with an inline body: a FlatBuffers file of the unit's
    /// interfaces, their members and their catalog hash.
    Catalog,
    /// The deployment descriptor an engine reads, written to
    /// `<package>.<name>.deployment.binfb` in lowercase, or to
    /// `<file>.deployment.binfb` when the deployment sets `file`, for every
    /// deployment the lowered system holds: a FlatBuffers file of the
    /// deployment's instances, links, routes and machines, with the catalog
    /// descriptor of every region embedded byte for byte.
    ///
    /// Single-file mode, a workspace with no `system` and a deployment an
    /// RSDL-7xx error blocked write no file. It is classified with the code
    /// emits for the reason [`Emit::Catalog`] is.
    Deployment,
}

impl Emit {
    /// Whether this artifact is a direct dump of the lowered IR, as opposed to
    /// code a backend generated from it.
    ///
    /// The distinction decides whether [`run_build`] writes the artifact for
    /// `ridl.std`. `ridl.std` is version-locked to the compiler binary
    /// (ADR-0007 decision 15), so it is not part of a workspace's contract
    /// snapshot — a baseline holds the packages the workspace *declares*.
    /// `ridl baseline` is `run_build` with `--emit ir-json`, and `ridl diff`
    /// compiles the other side without `ridl.std`, so writing
    /// `ridl.std.ir.json` would make every diff of an unedited workspace
    /// against its own baseline report `ridl.std` as a removed package. Issue
    /// #190 is about generated *code* failing to compile, and an IR dump is
    /// not code — prototext and binary are dumps by the identical argument
    /// (ADR-0014 decision 10).
    ///
    /// The classification itself is the `match` in [`Emit::ir_dump_suffix`]:
    /// an IR dump is exactly an emit that names an artifact suffix there, so
    /// this predicate and the suffix table cannot disagree.
    pub fn is_ir_dump(self) -> bool {
        self.ir_dump_suffix().is_some()
    }

    /// The artifact suffix of a direct IR dump — `Some(".ir.json")` for
    /// [`Emit::IrJson`] — or `None` for a code emit.
    ///
    /// This `match` is the one table mapping each IR encoding to its artifact
    /// suffix (ADR-0014 decision 4). [`write_emits`] names every IR artifact
    /// through it, and the snapshot surface in `ridl` recognises IR artifacts
    /// by iterating it ([`Emit::ir_dump_suffixes`]), so the writer and the
    /// recognition read one list rather than two that can drift apart (issue
    /// #218 item 4).
    ///
    /// ADR-0014 decision 10 requires the IR-dump classification to be
    /// exhaustive over [`Emit`] with no wildcard arm, so a new encoding left
    /// unclassified is a compile error rather than a spurious `ridl.std`
    /// artifact on every build — or, now that the suffix rides on the same
    /// `match`, an artifact the snapshot surface does not recognise. The two
    /// lints below reject the wildcard rustc's own `help:` text proposes for
    /// that error — the first when it covers several variants, the second
    /// when it covers exactly one, which is the case one unclassified new
    /// variant creates.
    #[deny(
        clippy::wildcard_enum_match_arm,
        clippy::match_wildcard_for_single_variants
    )]
    pub const fn ir_dump_suffix(self) -> Option<&'static str> {
        match self {
            Emit::Rust
            | Emit::TypeScript
            | Emit::Proto
            | Emit::Flatbuffers
            | Emit::Podbuf
            | Emit::CodegenModel
            | Emit::CodegenRequest
            // `Catalog` is classed as a code emit although it goes through no
            // backend: a code emit keeps `ridl.std` in the `others` that
            // `run_build` passes, so the descriptor's catalog hash covers a
            // `ridl.std` type a payload names, as the hash the Rust face
            // carries does. `Deployment` is classed the same way, for the
            // catalogs it embeds.
            | Emit::Catalog
            | Emit::Deployment => None,
            Emit::IrJson => Some(".ir.json"),
            Emit::IrText => Some(".ir.txtpb"),
            Emit::IrBinary => Some(".ir.binpb"),
        }
    }

    /// The suffix the lowered rsdl system is written under for this emit, or
    /// `None` for an emit that writes no system (rsdl reference §13, ADR-0014
    /// decision 4).
    ///
    /// A second table beside [`Emit::ir_dump_suffix`] rather than a widening
    /// of it: `ridl`'s snapshot surface reads every `.ir.json` file as a
    /// package and `ridl baseline` publishes only those, so the `.system.`
    /// infix is what keeps a system out of a baseline. The same wildcard-free
    /// `match` and the same two lints apply, for the same reason.
    #[deny(
        clippy::wildcard_enum_match_arm,
        clippy::match_wildcard_for_single_variants
    )]
    pub const fn system_dump_suffix(self) -> Option<&'static str> {
        match self {
            Emit::Rust
            | Emit::TypeScript
            | Emit::Proto
            | Emit::Flatbuffers
            | Emit::Podbuf
            | Emit::CodegenModel
            | Emit::CodegenRequest
            | Emit::Catalog
            | Emit::Deployment => None,
            Emit::IrJson => Some(".system.json"),
            Emit::IrText => Some(".system.txtpb"),
            Emit::IrBinary => Some(".system.binpb"),
        }
    }

    /// Every IR dump emit paired with its artifact suffix, in declaration
    /// order. The variant list comes from `clap`'s derive rather than a
    /// hand-kept array, so an encoding classified in [`Emit::ir_dump_suffix`]
    /// joins this iteration with no further wiring.
    pub fn ir_dump_suffixes() -> impl Iterator<Item = (Emit, &'static str)> {
        <Emit as clap::ValueEnum>::value_variants()
            .iter()
            .filter_map(|emit| emit.ir_dump_suffix().map(|suffix| (*emit, suffix)))
    }

    /// The name of the `[backend.<name>]` table this emit reads, or `None`
    /// for an emit that is not a backend: an IR dump, or the catalog
    /// descriptor, which takes no option. An in-tree backend's table is named
    /// after its language; the codegen model's is named `codegen-model`,
    /// after its `--emit` value, although the backend itself reports the
    /// language `model`. The codegen request's table is named
    /// `codegen-request` under the same rule, and its backend reports the
    /// language `request`.
    pub(crate) fn backend_table(self) -> Option<&'static str> {
        // The same discipline as `ir_dump_suffix`: a new emit must be
        // classified here, or this crate's test targets do not build.
        #[deny(
            clippy::wildcard_enum_match_arm,
            clippy::match_wildcard_for_single_variants
        )]
        match self {
            Emit::Rust => Some("rust"),
            Emit::TypeScript => Some("typescript"),
            Emit::Proto => Some("proto"),
            Emit::Flatbuffers => Some("flatbuffers"),
            Emit::Podbuf => Some("podbuf"),
            Emit::CodegenModel => Some("codegen-model"),
            Emit::CodegenRequest => Some("codegen-request"),
            Emit::Catalog | Emit::Deployment | Emit::IrJson | Emit::IrText | Emit::IrBinary => None,
        }
    }

    /// Whether this emit's backend can carry a payload codec, which is what
    /// RSDL-807 compares a deployment's links against. Only the Rust backend
    /// reads an `encodings` list today: a schema emit (`proto`,
    /// `flatbuffers`) is independent of the codecs a package carries, the
    /// TypeScript and codegen-model backends refuse the option, and the
    /// codegen-request backend writes its options into the request rather
    /// than emitting a codec from them, so a warning naming their table
    /// would ask for a key the table cannot act on. The TypeScript backend
    /// writes a codec module under `codec = true`, but that module converts
    /// FlatBuffers only and the backend takes no `encodings` option, so the
    /// TypeScript emit stays in the false arm.
    pub(crate) fn carries_codec(self) -> bool {
        #[deny(
            clippy::wildcard_enum_match_arm,
            clippy::match_wildcard_for_single_variants
        )]
        match self {
            Emit::Rust => true,
            Emit::TypeScript
            | Emit::Proto
            | Emit::Flatbuffers
            | Emit::Podbuf
            | Emit::CodegenModel
            | Emit::CodegenRequest
            | Emit::Catalog
            | Emit::Deployment
            | Emit::IrJson
            | Emit::IrText
            | Emit::IrBinary => false,
        }
    }
}

/// The render-ready result of a [`run_check`] or [`run_build`] command, or of
/// [`check_source`] (not a command): the merged diagnostics and the source
/// map they point into.
pub struct CliRun {
    pub diagnostics: Vec<Diagnostic>,
    pub sources: SourceMap,
    /// The lint scopes the loader resolved: empty for [`check_source`], and
    /// the loaded scopes for [`run_check`] and [`run_build_with`]. A caller
    /// that adds a lint diagnostic after the run returns applies them once
    /// more over the whole list (ADR-0024 decision 6).
    pub lints: LintScopes,
    /// Whether the run failed on a bad flag value rather than on anything in
    /// the sources: exit code 2 (ADR-0010 decision 1). The reason is the last
    /// diagnostic of `diagnostics`, so a caller renders the list as usual and
    /// reads this only for the exit code. `run_check` and [`check_source`]
    /// never set it.
    pub usage_error: bool,
}

/// Whether [`run_build_with`] applies the lint levels of the loaded `[lints]`
/// tables to its diagnostics before the emit gate (ADR-0024 decisions 6
/// and 8). `ridl build` and `ridlc build`, which report to a person, pass
/// [`Yes`](ApplyLints::Yes); `ridl baseline`, which publishes a snapshot,
/// passes [`No`](ApplyLints::No), so a lint at `deny` does not block the
/// publication.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApplyLints {
    Yes,
    No,
}

impl CliRun {
    /// Whether any diagnostic is an [`Error`](Severity::Error) — the condition
    /// that drives exit code 1.
    pub fn has_error(&self) -> bool {
        self.diagnostics
            .iter()
            .any(|diagnostic| diagnostic.severity == Severity::Error)
    }
}

/// Runs `check`: loads the workspace at `entry` with the remote units of its
/// `[imports]` — materialized against `ridl.lock`, which a clean non-frozen
/// run regenerates — then resolves and checks every package, reports the lint
/// directives, and applies the lint levels of every `[lints]` table
/// (ADR-0024 decisions 6 and 19). Returns the diagnostics and the source map
/// for rendering; for an entry inside a workspace member, the compile
/// diagnostics are those of the member's files and of the remote units
/// ([`retain_in_report_scope`]).
pub fn run_check(entry: &Path, frozen: Frozen) -> std::io::Result<CliRun> {
    let (mut run, ir) = run_check_unlevelled(entry, frozen)?;
    report_directives(&mut run, &ir, NOT_RAISED_BY_COMPILE);
    apply_lint_levels(&mut run.diagnostics, &run.sources, &run.lints);
    Ok(run)
}

/// The lint codes the compile entry points never raise: RIDL-407 is the
/// baseline desk check and RIDL-156 is the podbuf padding check, both run by
/// `ridl check` only, RSDL-807 is the link-encoding check, run by a build
/// that selects a deployment only, and RSDL-808 is the attach-table check, run
/// by a build that emits Rust with encodings for a workspace with a system. A
/// directive that names one of them is not unused there.
pub const NOT_RAISED_BY_COMPILE: &[DiagCode] = &[
    DiagCode::RIDL_407,
    DiagCode::RIDL_156,
    DiagCode::RSDL_807,
    DiagCode::RSDL_808,
];

/// [`NOT_RAISED_BY_COMPILE`] without the codes a build raised: RSDL-807 when
/// it compared at least one backend's encodings against the links, and
/// RSDL-808 when it checked the attach tables of a Rust crate.
fn not_raised_by_build(link_check_ran: bool, attach_check_ran: bool) -> Vec<DiagCode> {
    NOT_RAISED_BY_COMPILE
        .iter()
        .copied()
        .filter(|code| {
            !(link_check_ran && *code == DiagCode::RSDL_807)
                && !(attach_check_ran && *code == DiagCode::RSDL_808)
        })
        .collect()
}

/// Reports the lint directives of `run` ([`report_lint_directives`]) over the
/// diagnostics of the whole workspace, so that a directive in a file outside
/// the report scope is checked against that file's own diagnostics, then
/// keeps in the run only what [`retain_in_report_scope`] keeps. `run` is the
/// result of [`run_check_unlevelled`] for `ir`, possibly with more
/// diagnostics added.
pub fn report_directives(run: &mut CliRun, ir: &CheckedIr, not_raised: &[DiagCode]) {
    if run.diagnostics.iter().any(ridl_core::is_release_refusal) {
        return;
    }
    let mut all = std::mem::take(&mut run.diagnostics);
    all.extend(
        ir.diagnostics
            .iter()
            .filter(|diagnostic| {
                !in_report_scope(
                    diagnostic,
                    &run.sources,
                    ir.report_scope.as_deref(),
                    &ir.remote_dirs,
                )
            })
            .cloned(),
    );
    report_lint_directives(&mut all, &run.sources, not_raised);
    // A remote unit is a read-only dependency: no directive report is made
    // for one of its files, as no other Warning or Info is.
    drop_remote_non_errors(&mut all, &run.sources, &ir.remote_units);
    retain_in_report_scope(
        &mut all,
        &run.sources,
        ir.report_scope.as_deref(),
        &ir.remote_dirs,
    );
    run.diagnostics = all;
}

/// What [`run_check_unlevelled`] returns beside the run: the checked workspace
/// a caller reads after the run, so that it does not compile the workspace a
/// second time. `ridl check` reads it for the desk check against the
/// baseline and for the podbuf padding lint.
pub struct CheckedIr {
    /// Every checked package of the workspace, the remote units' included,
    /// in the loader's order.
    pub checked: Vec<CheckedPackage>,
    /// The remote units the load took; their packages are in `checked`.
    pub remote_units: BTreeMap<String, MaterializedUnit>,
    /// The member directory the entry lies in, when the entry is inside a
    /// workspace member ([`retain_in_report_scope`]).
    pub report_scope: Option<PathBuf>,
    /// The directories a remote unit is read from ([`remote_dirs`]).
    pub remote_dirs: Vec<PathBuf>,
    /// The diagnostics of the whole workspace with the severities the emit
    /// sites chose, before the report scope and the lint levels are applied
    /// to the run's own list: the gate a whole-workspace pass reads.
    pub diagnostics: Vec<Diagnostic>,
}

/// [`run_check`] without the directive report and without the levels: the raw
/// list, after [`retain_in_report_scope`], and the checked workspace
/// ([`CheckedIr`]). A caller that raises more diagnostics itself calls
/// [`report_directives`] and `apply_lint_levels` once, after the last one.
pub fn run_check_unlevelled(entry: &Path, frozen: Frozen) -> std::io::Result<(CliRun, CheckedIr)> {
    let mut db = RidlDatabase::default();
    let cache = Cache::user_default();
    let Compiled {
        diagnostics: unfiltered,
        sources,
        lints,
        report_scope,
        remote_units,
        checked,
        ..
    } = load_and_check(&mut db, entry, &[], RemoteAccess::new(frozen, &cache))
        .map_err(load_io_error)?;
    // An entry inside a member reports on the member only (ADR-0024 decision
    // 9, as ADR-0026 amends it).
    let remote_dirs = remote_dirs(&remote_units, &cache, entry);
    let mut diagnostics = unfiltered.clone();
    retain_in_report_scope(
        &mut diagnostics,
        &sources,
        report_scope.as_deref(),
        &remote_dirs,
    );
    Ok((
        CliRun {
            diagnostics,
            sources,
            lints,
            usage_error: false,
        },
        CheckedIr {
            checked,
            remote_units,
            report_scope,
            remote_dirs,
            diagnostics: unfiltered,
        },
    ))
}

/// Runs `build`: everything [`run_check`] does, plus it writes the selected
/// `emits` for every checked package into `out_dir` — but only when the whole
/// run produced no error-severity diagnostic, whether from the compile or from
/// the load of a remote unit (a manifest, lockfile, or fetch error, MANI-1xx).
/// An error-bearing build renders its diagnostics and exits non-zero without
/// writing any artifact (C1). A Rust build whose output directory already
/// holds a `lib.rs` or a `Cargo.toml` that ridlc did not write is refused on
/// the same terms, before the per-package write loop runs, so it writes no
/// artifact either ([`crate_file_refusals`]).
///
/// The one exception is an RSDL-7xx error, which blocks only its own deployment
/// (rsdl reference §13): the build writes every artifact, leaves that
/// deployment out of the system, and still exits non-zero.
///
/// When the workspace declares a `system`, each IR dump emit also writes the
/// lowered system beside the package IR, named after the system's qualified
/// name ([`Emit::system_dump_suffix`]).
///
/// The artifact base name is the file stem in single-file mode (preserving the
/// `<input-stem>.rs` contract) and the full dotted package name otherwise, so
/// a workspace build writing several packages into one directory never has two
/// packages collide on a file name. Each package is generated on its own; a
/// cross-package derivable `Default` therefore needs the referenced package's
/// generated code compiled alongside it (documented, not linked here).
pub fn run_build(
    entry: &Path,
    out_dir: &Path,
    emits: &[Emit],
    frozen: Frozen,
) -> std::io::Result<CliRun> {
    run_build_with(
        entry,
        out_dir,
        emits,
        &[],
        Duration::from_secs(plugin::DEFAULT_TIMEOUT_SECONDS),
        frozen,
        ApplyLints::Yes,
        None,
        &BTreeMap::new(),
    )
}

/// [`run_build`] with codegen plugins: each `--plugin` value is resolved to
/// an executable before the build ([`plugin::resolve`]) — a plugin that
/// cannot be found is an error diagnostic that, like a compile error,
/// suppresses every artifact — and then run once per package the code emits
/// are written for, `ridl.std` included, through the process host
/// ([`plugin::run`]) with `plugin_timeout` as its limit. A plugin's files
/// are written under `out_dir` exactly as an in-tree backend's are
/// ([`write_response`]).
///
/// With [`ApplyLints::Yes`], the lint levels of every `[lints]` table are
/// applied before the emit gate, so a lint at `deny` is an error that
/// suppresses every artifact; with [`ApplyLints::No`], the diagnostics keep
/// the severities the emit sites chose (ADR-0024 decision 8).
///
/// `deployment` names the deployment of the workspace's system that every
/// codegen request carries ([`select_deployment`] holds the rule). A name the
/// system does not declare is a bad flag value: the returned run carries the
/// reason as its last diagnostic and sets [`CliRun::usage_error`], which the
/// command reports with exit code 2 (ADR-0010 decision 1). When the build has
/// already drawn an error of its own, that error takes precedence: the run
/// carries it, writes nothing, and exits 1.
///
/// `compatible` is, per unit name, the hashes of the earlier catalogs a
/// consumer built against still works with: each unit's list is written as
/// given into its catalog descriptor ([`write_catalogs`]) and into the
/// `catalog.compatible` of its codegen request ([`codegen_request`]), and a
/// unit absent from the map gets an empty list. The list never feeds the
/// catalog hash. This function reads no baseline and computes no list: the
/// `ridl` facade reads the published chain and passes the result here, so
/// that `ridlc` stays a function of the sources alone (ADR-0008 decisions 9
/// and 14); `ridlc build` passes an empty map. [`run_build_computing`] is the
/// variant that computes the list from the build's own compile.
#[expect(
    clippy::too_many_arguments,
    reason = "the build's options, passed once from each command"
)]
pub fn run_build_with(
    entry: &Path,
    out_dir: &Path,
    emits: &[Emit],
    plugins: &[plugin::PluginSpec],
    plugin_timeout: Duration,
    frozen: Frozen,
    apply_lints: ApplyLints,
    deployment: Option<&str>,
    compatible: &BTreeMap<String, Vec<[u8; 32]>>,
) -> std::io::Result<CliRun> {
    run_build_inner::<std::io::Error>(
        entry,
        out_dir,
        emits,
        plugins,
        plugin_timeout,
        frozen,
        apply_lints,
        deployment,
        &of_catalogs(compatible),
        None,
        None,
    )
}

/// The lists of a caller that knows the earlier catalog hashes only.
fn of_catalogs(compatible: &BTreeMap<String, Vec<[u8; 32]>>) -> BTreeMap<String, CompatibleHashes> {
    compatible
        .iter()
        .map(|(unit, catalogs)| (unit.clone(), CompatibleHashes::of_catalogs(catalogs)))
        .collect()
}

/// What a build gives the function that computes the earlier catalogs each
/// unit is compatible with: every checked package of the workspace's own
/// units, the `ridl.std` package, whether the workspace names any
/// `[imports]`, and the checked packages of the remote units the compile
/// resolved. The packages of a remote unit are not among the first list: the
/// function compares the workspace's own units only, and reads the remote
/// packages to resolve the types those units reach.
///
/// `E` is the error the function reports, chosen by the caller; it defaults to
/// [`std::io::Error`].
pub type CompatibleCatalogsFn<'a, E = std::io::Error> = dyn FnMut(
        &[&ridl_ir::v2::Package],
        &ridl_ir::v2::Package,
        bool,
        &[&ridl_ir::v2::Package],
    ) -> Result<BTreeMap<String, Vec<[u8; 32]>>, E>
    + 'a;

/// [`CompatibleCatalogsFn`], giving for each unit the earlier hashes of its
/// interfaces beside those of its catalog.
pub type CompatibleHashesFn<'a, E = std::io::Error> = dyn FnMut(
        &[&ridl_ir::v2::Package],
        &ridl_ir::v2::Package,
        bool,
        &[&ridl_ir::v2::Package],
    ) -> Result<BTreeMap<String, CompatibleHashes>, E>
    + 'a;

/// A build callback with complete context captured from the same checked compile.
/// The final argument binds local snapshots to the verified remote packages and
/// pins in the preceding argument; neither requires another compile or lock read.
pub type CompatibleCatalogsWithContextFn<'a, E = std::io::Error> = dyn FnMut(
        &[&ridl_ir::v2::Package],
        &ridl_ir::v2::Package,
        bool,
        &baseline_context::RemoteContext,
        &baseline_context::BaselineContext,
    ) -> Result<BTreeMap<String, Vec<[u8; 32]>>, E>
    + 'a;

/// [`run_build_computing`] with verified side-specific context from its compile.
#[expect(
    clippy::too_many_arguments,
    reason = "the build's options, passed once from each command"
)]
pub fn run_build_computing_with_context<E: From<std::io::Error>>(
    entry: &Path,
    out_dir: &Path,
    emits: &[Emit],
    plugins: &[plugin::PluginSpec],
    plugin_timeout: Duration,
    frozen: Frozen,
    apply_lints: ApplyLints,
    deployment: Option<&str>,
    compute: Option<&mut CompatibleCatalogsWithContextFn<'_, E>>,
) -> Result<CliRun, E> {
    run_build_inner(
        entry,
        out_dir,
        emits,
        plugins,
        plugin_timeout,
        frozen,
        apply_lints,
        deployment,
        &BTreeMap::new(),
        None,
        compute,
    )
}

/// [`run_build_with`], with the list computed from the build's own compile
/// instead of given. `compute` is called once, right after the compile — the
/// load, which materializes the manifest's imports, and the check — and
/// before a plugin is resolved or any lint level is applied, with the
/// checked packages of the workspace's own units, the `ridl.std` package,
/// whether the workspace names `[imports]`, and the checked packages of the
/// remote units. It is not called when the
/// compile has an error diagnostic, a remote unit's or a MANI-1xx one
/// included, whatever the build later writes. Its
/// result is used as `run_build_with` uses its `compatible` argument, and an
/// error it returns is returned as the error of the build, unchanged. An
/// input or output error of the build itself is converted with `E::from`.
/// With `None`, no unit has a list, and the caller names `E` explicitly
/// (`run_build_computing::<std::io::Error>`), as `E` cannot be inferred.
/// This is how the `ridl` facade reuses the build's compile instead of
/// compiling the workspace a second time.
#[expect(
    clippy::too_many_arguments,
    reason = "the build's options, passed once from each command"
)]
pub fn run_build_computing<E: From<std::io::Error>>(
    entry: &Path,
    out_dir: &Path,
    emits: &[Emit],
    plugins: &[plugin::PluginSpec],
    plugin_timeout: Duration,
    frozen: Frozen,
    apply_lints: ApplyLints,
    deployment: Option<&str>,
    compute: Option<&mut CompatibleCatalogsFn<'_, E>>,
) -> Result<CliRun, E> {
    let mut compute = compute.map(|compute| {
        move |packages: &[&ridl_ir::v2::Package],
              std: &ridl_ir::v2::Package,
              names_imports: bool,
              remotes: &[&ridl_ir::v2::Package]| {
            compute(packages, std, names_imports, remotes).map(|catalogs| of_catalogs(&catalogs))
        }
    });
    run_build_computing_hashes(
        entry,
        out_dir,
        emits,
        plugins,
        plugin_timeout,
        frozen,
        apply_lints,
        deployment,
        compute
            .as_mut()
            .map(|compute| compute as &mut CompatibleHashesFn<'_, E>),
    )
}

/// [`run_build_computing`], with a function that also gives the earlier hashes
/// of each interface. They are written into `Interface.compatible` of the
/// catalog descriptor and of the codegen model.
#[expect(
    clippy::too_many_arguments,
    reason = "the build's options, passed once from each command"
)]
pub fn run_build_computing_hashes<E: From<std::io::Error>>(
    entry: &Path,
    out_dir: &Path,
    emits: &[Emit],
    plugins: &[plugin::PluginSpec],
    plugin_timeout: Duration,
    frozen: Frozen,
    apply_lints: ApplyLints,
    deployment: Option<&str>,
    compute: Option<&mut CompatibleHashesFn<'_, E>>,
) -> Result<CliRun, E> {
    run_build_inner(
        entry,
        out_dir,
        emits,
        plugins,
        plugin_timeout,
        frozen,
        apply_lints,
        deployment,
        &BTreeMap::new(),
        compute,
        None,
    )
}

#[expect(
    clippy::too_many_arguments,
    reason = "the build's options, passed once from each command"
)]
fn run_build_inner<E: From<std::io::Error>>(
    entry: &Path,
    out_dir: &Path,
    emits: &[Emit],
    plugins: &[plugin::PluginSpec],
    plugin_timeout: Duration,
    frozen: Frozen,
    apply_lints: ApplyLints,
    deployment: Option<&str>,
    given: &BTreeMap<String, CompatibleHashes>,
    compute: Option<&mut CompatibleHashesFn<'_, E>>,
    compute_with_context: Option<&mut CompatibleCatalogsWithContextFn<'_, E>>,
) -> Result<CliRun, E> {
    let mut db = RidlDatabase::default();
    let cache = Cache::user_default();
    let Compiled {
        workspace,
        std,
        checked,
        resolutions,
        system,
        mut diagnostics,
        mut sources,
        lints,
        codegen_header,
        backends,
        report_scope,
        root_package,
        remote_units,
        instances,
        ..
    } = load_and_check(&mut db, entry, &[], RemoteAccess::new(frozen, &cache))
        .map_err(|err| E::from(load_io_error(err)))?;
    if diagnostics.iter().any(ridl_core::is_release_refusal) {
        return Ok(CliRun {
            diagnostics,
            sources,
            lints,
            usage_error: false,
        });
    }
    // The backends whose table sets `wasm = true`; only the Rust backend acts
    // on it, and a backend that takes no such option refuses it.
    let mut wasm_backends: BTreeSet<String> = backends
        .iter()
        .filter(|(_, table)| table.wasm == Some(true))
        .map(|(language, _)| language.clone())
        .collect();
    // The backends whose table sets `codec = true`.
    let codec_backends: BTreeSet<String> = backends
        .iter()
        .filter(|(_, table)| table.codec)
        .map(|(language, _)| language.clone())
        .collect();
    // The backends whose table sets `transcode = true`; only the Rust backend
    // acts on it, and a backend that takes no such option refuses it.
    let transcode_backends: BTreeSet<String> = backends
        .iter()
        .filter(|(_, table)| table.transcode)
        .map(|(language, _)| language.clone())
        .collect();
    // The backends whose table sets `nested-members = true`: a codegen plugin
    // of such a table is sent the nested members of a unit. The key is read
    // here only; it is not an option of the backend, and an in-tree emit
    // ignores it.
    let nested_backends: BTreeSet<String> = backends
        .iter()
        .filter(|(_, table)| table.nested_members)
        .map(|(language, _)| language.clone())
        .collect();
    // `codec = true` turns the `wasm` module on when the `rust` table writes no
    // `wasm` key; a written `wasm = false` or a missing `rust` table is
    // MANI-019 from the manifest parser.
    let implied_wasm = !codec_backends.is_empty()
        && backends
            .get("rust")
            .is_some_and(|table| table.wasm.is_none());
    if implied_wasm {
        wasm_backends.insert("rust".to_string());
    }
    // The backends read names only; the spans served the loader's diagnostics.
    let backends: BTreeMap<String, Vec<String>> = backends
        .into_iter()
        .map(|(language, table)| {
            (
                language,
                table.encodings.into_iter().map(|(name, _)| name).collect(),
            )
        })
        .collect();

    // The earlier catalogs per unit, computed from this compile before
    // anything else can fail, so a history that cannot be read is reported
    // first. A compile with an error diagnostic gets no list from `compute`.
    // The list covers the workspace's own units: a remote unit's catalog is
    // its owner's to publish, so its packages are given apart, for the types
    // the workspace's units reach in them.
    let computed = if (compute.is_some() || compute_with_context.is_some())
        && !diagnostics
            .iter()
            .any(|diagnostic| diagnostic.severity == Severity::Error)
    {
        let (remotes, packages): (Vec<&ridl_ir::v2::Package>, Vec<&ridl_ir::v2::Package>) = checked
            .iter()
            .map(|package| &package.ir)
            .partition(|ir| is_remote(ir, &remote_units));
        let std_for_catalogs = check_package(&db, workspace, std, std).ir;
        let names_imports = !workspace.imports(&db).is_empty()
            || workspace
                .packages(&db)
                .iter()
                .any(|package| !package.imports(&db).is_empty());
        if let Some(compute) = compute_with_context {
            let context = baseline_context::capture_context(&packages, &remotes, &remote_units)
                .map_err(|err| E::from(std::io::Error::other(err)))?;
            Some(of_catalogs(&compute(
                &packages,
                &std_for_catalogs,
                names_imports,
                &context.remote_context(),
                &context,
            )?))
        } else if let Some(compute) = compute {
            Some(compute(
                &packages,
                &std_for_catalogs,
                names_imports,
                &remotes,
            )?)
        } else {
            None
        }
    } else {
        None
    };
    let compatible = computed.as_ref().unwrap_or(given);

    // An entry inside a member reports on the member only (ADR-0024 decision
    // 9, as ADR-0026 amends it). The diagnostics of the other members are
    // kept aside: an error there still blocks every artifact below, because
    // the build writes the whole workspace.
    let remote_dirs = remote_dirs(&remote_units, &cache, entry);
    let mut outside_scope: Vec<Diagnostic> = diagnostics
        .iter()
        .filter(|diagnostic| {
            !in_report_scope(diagnostic, &sources, report_scope.as_deref(), &remote_dirs)
        })
        .cloned()
        .collect();
    retain_in_report_scope(
        &mut diagnostics,
        &sources,
        report_scope.as_deref(),
        &remote_dirs,
    );

    // The load materialized the remote imports and round-tripped the
    // lockfile, so any error that raised (a manifest, lockfile, or fetch
    // problem, MANI-1xx — for example a frozen build with no `ridl.lock`) is
    // already among the compile diagnostics, and suppresses code generation
    // below exactly like a compile error does.

    // A plugin that cannot be found is known before anything is generated,
    // and is reported the way a manifest error is: an error that joins the
    // compile diagnostics and suppresses every artifact, so a build with a
    // misspelled `--plugin` writes nothing rather than every artifact but
    // one.
    let mut resolved_plugins = Vec::with_capacity(plugins.len());
    for spec in plugins {
        match plugin::resolve(spec) {
            Ok(resolved) => resolved_plugins.push(resolved),
            Err(err) => diagnostics.push(error_diagnostic(
                "",
                err.to_string(),
                FileId::DETACHED,
                TextRange::default(),
            )),
        }
    }

    // RSDL-807: a link of the selected deployment carries an encoding the
    // emitted backend's `encodings` list does not name, once per backend the
    // build emits that can carry a codec — the Rust emit (`carries_codec`)
    // and each plugin. A schema emit's table cannot name an encoding, so it
    // is not compared. A backend named by both an emit and a plugin is
    // compared once, so its links draw one diagnostic rather than two
    // (driftsys/ridl#859). A manifest that declares `[backend.<name>]` with
    // an empty `encodings` list says that the backend emits no codec, and
    // that backend is not compared either; a backend with no table at all is
    // compared, so a build that never declared its encodings is still
    // reported (driftsys/ridl#853). Raised here, before the levels are
    // applied, so that `deny` makes it an error the emit gate below reads.
    // The deployment is the one `select_deployment` selects below; a name no
    // source declares draws nothing here and is reported there. A link is
    // placed per deployment, so the check also runs over the other declared
    // deployments: what it raises there is not reported, but it counts as
    // raised for a directive that names `link-encoding-not-emitted`, which
    // sits on the consumer's `requires` line, shared by every deployment.
    let declared = declared_deployments(&system);
    let mut raised_elsewhere: Vec<Diagnostic> = Vec::new();
    let mut link_check_ran = false;
    if let Some(selected) = requested_or_only(&declared, deployment) {
        let mut compared: BTreeSet<&str> = BTreeSet::new();
        let tables = emits
            .iter()
            .filter(|emit| emit.carries_codec())
            .filter_map(|emit| emit.backend_table())
            .chain(
                resolved_plugins
                    .iter()
                    .map(|plugin| plugin.language.as_str()),
            );
        for table in tables {
            if !compared.insert(table) {
                continue;
            }
            // `None` is a backend with no table: every link is compared, so a
            // build that declared no encodings is reported. `Some` with an
            // empty list is the declaration that the backend emits no codec.
            // A table written with no `encodings` key at all is the same
            // declaration: the manifest records the two forms alike
            // (`BackendTable::encodings`).
            let encodings = match backends.get(table) {
                None => &[][..],
                Some(encodings) if encodings.is_empty() => continue,
                Some(encodings) => encodings.as_slice(),
            };
            link_check_ran = true;
            for name in &declared {
                let raised = link_encodings::link_encoding_not_emitted(
                    &db,
                    &system,
                    name,
                    table,
                    encodings,
                    &mut sources,
                );
                if name == selected {
                    diagnostics.extend(raised);
                } else {
                    raised_elsewhere.extend(raised);
                }
            }
        }
    }

    // RSDL-808: a component uses an interface that has no generated Rust
    // type, so the crate gets no attach table for it. Raised here, on the path
    // of RSDL-807, so that a level at `deny` is an error before the emit gate
    // and the other members' levels apply. The set depends on the system, the
    // packages and the Rust encodings only. A compile error stops the build
    // anyway, and the packages are not lowered over error-bearing IR.
    let mut attach_check_ran = false;
    // What the check computed, for the `instances` module to reuse: the system
    // lowered without its catalog hashes, and the typed interfaces. Both stay
    // `None` in a build where the check does not run.
    let mut attach_system: Option<ridl_ir::v2::System> = None;
    let mut attach_typed: Option<ridl_backend_rust::TypedInterfaces> = None;
    let writes_crate = !(entry.is_file() && manifest_root_of(entry).is_none());
    if writes_crate
        && emits.contains(&Emit::Rust)
        && !diagnostics
            .iter()
            .chain(&outside_scope)
            .any(blocks_every_artifact)
    {
        let encodings: Vec<ridl_backend_rust::WireEncoding> = backends
            .get("rust")
            .map_or(&[][..], Vec::as_slice)
            .iter()
            .filter_map(|name| ridl_backend_rust::WireEncoding::parse(name))
            .collect();
        let packages: Vec<&ridl_ir::v2::Package> =
            checked.iter().map(|package| &package.ir).collect();
        if !encodings.is_empty()
            && let Some(lowered) = lower_system(&system, &packages, &instances)
        {
            attach_check_ran = true;
            let std_ir =
                references_std(&packages).then(|| check_package(&db, workspace, std, std).ir);
            let others = catalog_scope(&packages, std_ir.as_ref());
            let typed = ridl_backend_rust::TypedInterfaces::new(&others, &encodings);
            let unattachable = ridl_backend_rust::unattachable_components(&lowered, &typed);
            for report in
                attach_lint::component_not_attachable(&db, &system, &unattachable, &mut sources)
            {
                if in_report_scope(&report, &sources, report_scope.as_deref(), &remote_dirs) {
                    diagnostics.push(report);
                } else {
                    outside_scope.push(report);
                }
            }
            attach_system = Some(lowered);
            attach_typed = Some(typed);
        }
    }

    // The levels are applied before the emit gate below, so a lint at `deny`
    // is an error by the time the gate reads the list and no artifact is
    // written for it. `ridl.lock` is already written by the load; the
    // lockfile is not an artifact (Task 4 of
    // docs/archive/2026-10-03-lint-foundation-plan.md).
    if apply_lints == ApplyLints::Yes {
        // Both lists are the report's: the directives of a file outside the
        // scope are checked against the diagnostics of that file.
        // The reports go to the list their file belongs to; every other
        // diagnostic stays in the list it was in.
        // RSDL-807 counts as raised only when the link-encoding check
        // compared a backend's encodings; what it raised for the other
        // deployments counts, and is then removed from the list. RSDL-808
        // counts as raised only when the attach check ran: the build emits
        // Rust, names an encoding and has a system.
        let (in_len, out_len) = (diagnostics.len(), outside_scope.len());
        let elsewhere_len = raised_elsewhere.len();
        diagnostics.append(&mut outside_scope);
        diagnostics.append(&mut raised_elsewhere);
        let not_raised = not_raised_by_build(link_check_ran, attach_check_ran);
        report_lint_directives(&mut diagnostics, &sources, &not_raised);
        let mut reports = diagnostics.split_off(in_len + out_len + elsewhere_len);
        diagnostics.truncate(in_len + out_len);
        // No report is made for a remote unit's file, as for `run_check`.
        drop_remote_non_errors(&mut reports, &sources, &remote_units);
        outside_scope = diagnostics.split_off(in_len);
        for report in reports {
            if in_report_scope(&report, &sources, report_scope.as_deref(), &remote_dirs) {
                diagnostics.push(report);
            } else {
                outside_scope.push(report);
            }
        }
        apply_lint_levels(&mut diagnostics, &sources, &lints);
        apply_lint_levels(&mut outside_scope, &sources, &lints);
    } else {
        drop_allowed_by_default(&mut diagnostics);
    }

    // A build must not emit artifacts for a workspace that failed: code
    // generation over error-bearing IR produces invalid or misleading output,
    // and a malformed IR could even crash a backend (C1). `check` never runs
    // codegen; `build` matches that by skipping every emit — code and IR
    // dumps alike — when any error-severity diagnostic is present, from the
    // compile or from materialization. Warnings and info do not gate.
    //
    // rsdl reference §13 narrows this for one class of error: an RSDL-7xx error
    // blocks the lowering of its own deployment only. Every package and the
    // system's other deployments are sound, so they are written, and the
    // error still makes the build exit 1.
    //
    // For an entry inside a member, the other members' diagnostics are not
    // reported, but they gate the same way. Any error among them makes the
    // build exit 1 with one detached error that says so: either nothing was
    // written, or (an RSDL-7xx error) a deployment was left out of the system.
    let succeeded = !diagnostics.iter().any(blocks_every_artifact)
        && !outside_scope.iter().any(blocks_every_artifact);
    if outside_scope
        .iter()
        .any(|diagnostic| diagnostic.severity == Severity::Error)
    {
        diagnostics.push(error_diagnostic(
            "",
            "another member of the workspace has an error, so this build wrote nothing or left \
             out what that error blocks; run `ridl check` on the workspace root to see it"
                .to_string(),
            FileId::DETACHED,
            TextRange::default(),
        ));
    }
    if succeeded {
        // `ridl.std` is deliberately absent from `checked` (it is not a
        // workspace member), so no loop over `checked` ever reaches it. A
        // consumer's generated code still references it, so the build
        // writes it whenever the workspace names something from it —
        // otherwise the raw output does not compile (issue #190). Computed
        // once, ahead of the per-package loop below, because the proto
        // backend needs it too (next paragraph) and this is the one
        // `check_package` call either use pays for.
        let packages: Vec<&ridl_ir::v2::Package> =
            checked.iter().map(|package| &package.ir).collect();
        // The workspace's own packages: a remote unit's are generated below
        // but get no catalog, which is its owner's to publish.
        let own: Vec<&ridl_ir::v2::Package> = packages
            .iter()
            .copied()
            .filter(|ir| !is_remote(ir, &remote_units))
            .collect();
        let references_std = references_std(&packages);
        // Every emit kind except the direct IR dumps. The reasoning, and the
        // exhaustive classification ADR-0014 decision 10 requires, live on
        // `Emit::is_ir_dump`.
        let code_emits: Vec<Emit> = emits
            .iter()
            .copied()
            .filter(|emit| !emit.is_ir_dump())
            .collect();
        // A plugin is a code emit by the same argument: what it generates
        // names `ridl.std`'s types by package path, so it is given the
        // standard package whenever the in-tree code emits are.
        let generates_code = !code_emits.is_empty() || !resolved_plugins.is_empty();
        // Every in-tree emit accepts a nested interface member (ADR-0037
        // decision 7). A build of a unit that holds one is refused before any
        // backend, plugin or file sees it when it runs a codegen plugin whose
        // `[backend.<language>]` table does not set `nested-members = true`,
        // even beside an emit. The first such plugin, in command-line order,
        // is named.
        let refused = resolved_plugins
            .iter()
            .find(|plugin| !nested_backends.contains(&plugin.language))
            .map(|plugin| design_lints::Refused {
                name: plugin.name(),
                language: plugin.language.clone(),
            });
        if let Some(refused) = refused
            && design_lints::has_nested_member(&packages)
        {
            let sites = design_lints::SiteIndex::new(
                &db,
                workspace.packages(&db),
                &resolutions,
                &mut sources,
            );
            diagnostics.extend(design_lints::nested_refusals(&packages, &sites, &refused));
            return Ok(CliRun {
                diagnostics,
                sources,
                lints,
                usage_error: false,
            });
        }
        let std_ir =
            (references_std && generates_code).then(|| check_package(&db, workspace, std, std).ir);

        // Every other package a package's cross-package reference might
        // name: every sibling in the workspace, plus `ridl.std` when
        // present. The proto3, FlatBuffers and Rust
        // backends each resolve a foreign reference themselves rather than
        // leaving it to the target language's own import statement, so each
        // reads this (`write_emits`'s doc comment). `Emit::Catalog` is a code
        // emit, so for the catalog descriptor `ridl.std` is here exactly when
        // `references_std` holds, the set `embed_catalog_hashes` hashes each
        // region over.
        let others = catalog_scope(&packages, std_ir.as_ref());

        // RIDL-168: the Rust face of a nested member is absent when the Rust
        // emitter skips the nested interface, and the TypeScript codec module
        // of a package cannot import the codec module of another package that
        // gets none. Raised here, after RIDL-167 found nothing to refuse, over
        // the whole scope, because the nested interface may be declared by
        // another package of the unit, which the backend's request for one
        // package does not show.
        let for_rust = emits.contains(&Emit::Rust);
        let for_typescript = emits.contains(&Emit::TypeScript);
        if (for_rust || for_typescript) && design_lints::has_nested_member(&packages) {
            let sites = design_lints::SiteIndex::new(
                &db,
                workspace.packages(&db),
                &resolutions,
                &mut sources,
            );
            let mut refusals = Vec::new();
            if for_rust {
                let encodings: Vec<ridl_backend_rust::WireEncoding> = backends
                    .get("rust")
                    .map_or(&[][..], Vec::as_slice)
                    .iter()
                    .filter_map(|name| ridl_backend_rust::WireEncoding::parse(name))
                    .collect();
                let skipped = ridl_backend_rust::skipped_interfaces(&others, &encodings);
                refusals.extend(design_lints::nested_skip_refusals(
                    &packages, &skipped, &sites,
                ));
            }
            if for_typescript && codec_backends.contains("typescript") {
                // The module of a package that nests an interface of another
                // package imports that package's codec module, so the other
                // package needs one.
                let lacks_codec_module = |target: &ridl_ir::v2::Package| {
                    let model = codegen::lower(target, &others);
                    !ridl_backend_ts::has_codec_module(&model, target).unwrap_or(true)
                };
                refusals.extend(design_lints::nested_package_refusals(
                    &packages,
                    &sites,
                    &lacks_codec_module,
                ));
            }
            if !refusals.is_empty() {
                diagnostics.extend(refusals);
                return Ok(CliRun {
                    diagnostics,
                    sources,
                    lints,
                    usage_error: false,
                });
            }
        }

        // The lowered system, with the catalog hashes its regions carry. The
        // region hashes must equal the hashes a `--emit catalog` build
        // writes, so `ridl.std` is in their scope whenever a package
        // references it: the `std_ir` above when a code emit computed it,
        // otherwise checked here. Lowered once, for the deployment every
        // request carries and for the system dump emits below. An error in
        // the closure has already stopped the build above, so the lowering is
        // `None` here only when the workspace declares no `system`.
        let wants_system = generates_code
            || deployment.is_some()
            || emits.iter().any(|emit| emit.system_dump_suffix().is_some());
        let checked_std;
        let hash_std = match &std_ir {
            Some(std_ir) => Some(std_ir),
            None if references_std && wants_system => {
                checked_std = check_package(&db, workspace, std, std).ir;
                Some(&checked_std)
            }
            None => None,
        };
        let lowered_system = if wants_system {
            // The attach check lowered the system already when it ran. It
            // reads only the interfaces the components use, which the catalog
            // hashes do not change, so the hashes are embedded in that same
            // lowering here.
            attach_system
                .take()
                .or_else(|| lower_system(&system, &packages, &instances))
                .map(|mut lowered| {
                    embed_catalog_hashes(
                        &mut lowered,
                        &packages,
                        &catalog_scope(&packages, hash_std),
                    );
                    lowered
                })
        } else {
            None
        };
        let selected = match select_deployment(
            lowered_system.as_ref(),
            &declared_deployments(&system),
            deployment,
            &catalog_scope(&packages, hash_std),
        ) {
            Ok(selected) => selected,
            // A deployment an RSDL-7xx error dropped from the system is
            // declared in the source, so its name is not unknown: the build
            // reports that error and writes nothing (rsdl reference §13).
            Err(_) if diagnostics.iter().any(|d| d.severity == Severity::Error) => {
                return Ok(CliRun {
                    diagnostics,
                    sources,
                    lints,
                    usage_error: false,
                });
            }
            // A name no source declares is a bad flag value (ADR-0010
            // decision 1): exit 2, before the output directory is created.
            // The diagnostics the compile already drew are kept and rendered
            // with it, as they are on every other failure of this function:
            // the flag value is wrong, which is no reason to hide a finding
            // about the sources.
            Err(err) => {
                diagnostics.push(error_diagnostic(
                    "",
                    err.to_string(),
                    FileId::DETACHED,
                    TextRange::default(),
                ));
                return Ok(CliRun {
                    diagnostics,
                    sources,
                    lints,
                    usage_error: true,
                });
            }
        };

        // The podbuf headers of one build are written for a C file that
        // includes any of them together, so their C names are checked
        // against each other once per build, over every package a header is
        // written for. A clash is one detached error per name, naming one
        // claimant per entity, and no header is written for the build; the
        // per-package files of the other emits are still written, and the
        // crate's `lib.rs` and `Cargo.toml` are not, as on any error
        // (`write_emits`'s doc comment). With the podbuf emit dropped, a
        // package's own podbuf refusal is not reported in this run; it is
        // reported once the clash is repaired. The check runs after the
        // deployment is selected, so a name no source declares stays a usage
        // error (ADR-0010 decision 1).
        let podbuf_names_clash = emits.contains(&Emit::Podbuf)
            && match ridl_backend_podbuf::check_c_names(&others) {
                Ok(()) => false,
                Err(clashes) => {
                    diagnostics.extend(clashes.into_iter().map(|clash| {
                        error_diagnostic("", clash.message, FileId::DETACHED, TextRange::default())
                    }));
                    true
                }
            };
        let emits: Vec<Emit> = emits
            .iter()
            .copied()
            .filter(|emit| !(podbuf_names_clash && *emit == Emit::Podbuf))
            .collect();
        let code_emits: Vec<Emit> = code_emits
            .into_iter()
            .filter(|emit| !(podbuf_names_clash && *emit == Emit::Podbuf))
            .collect();

        std::fs::create_dir_all(out_dir).map_err(E::from)?;
        let single_file = entry.is_file() && manifest_root_of(entry).is_none();
        let file_stem = module_name_from_path(&entry.to_string_lossy());

        // Whether this build owes the output directory a crate root and a
        // manifest: generated Rust names a cross-package reference as
        // `crate::veh::…` (`ridl_backend_rust::type_path`), so every package
        // it emits must land inside one crate. Single-file mode keeps writing
        // only `<stem>.rs`, matching the documented single-file asymmetry on
        // `Emit::TypeScript`.
        let writes_crate_files =
            !single_file && emits.iter().any(|emit| matches!(emit, Emit::Rust));

        // The overwrite gate runs before any write, not after the per-package
        // loop: a refusal is a build that produced nothing, and a loop that
        // had already written every `<package>.rs` into a hand-written crate
        // would contradict that. `lib.rs` and `Cargo.toml` are not
        // package-scoped names and `--out-dir` is any directory the caller
        // names, so this is the check that keeps a build from truncating
        // sources a person wrote.
        let mut refusals = if writes_crate_files {
            crate_file_refusals(
                out_dir,
                wasm_backends.contains("rust"),
                lowered_system.is_some(),
            )?
        } else {
            Vec::new()
        };
        if emits.contains(&Emit::TypeScript) && single_file && file_stem == "__ridl_instances" {
            refusals.push(error_diagnostic(
                "",
                "the standalone file stem `__ridl_instances` is reserved for the generated \
                 instance constants when TypeScript emission is requested. This build wrote \
                 nothing at all. Rename the input file"
                    .to_string(),
                FileId::DETACHED,
                TextRange::default(),
            ));
        }
        if emits.contains(&Emit::TypeScript)
            && lowered_system.is_some()
            && let Some(diagnostic) =
                refuse_overwrite(&out_dir.join(TS_INSTANCES_FILE), "//", None)?
        {
            refusals.push(diagnostic);
        }
        if !refusals.is_empty() {
            diagnostics.extend(refusals);
            return Ok(CliRun {
                diagnostics,
                sources,
                lints,
                usage_error: false,
            });
        }

        let no_history = CompatibleHashes::default();
        for package in &checked {
            let base = if single_file {
                file_stem.clone()
            } else {
                package.ir.name.clone()
            };
            let unit_compatible = compatible
                .get(ridl_ir::v2::unit_of(&package.ir))
                .unwrap_or(&no_history);
            // A remote package is generated like a member's but is not part
            // of the consumer's contract snapshot: no IR dump is written for
            // it.
            let package_emits: Vec<Emit> = if is_remote(&package.ir, &remote_units) {
                emits
                    .iter()
                    .copied()
                    .filter(|emit| !emit.is_ir_dump())
                    .collect()
            } else {
                emits.to_vec()
            };
            write_emits(
                out_dir,
                &base,
                &package.ir,
                &others,
                unit_compatible,
                &package_emits,
                &resolved_plugins,
                plugin_timeout,
                selected.as_ref(),
                codegen_header.as_deref(),
                &backends,
                &wasm_backends,
                implied_wasm,
                &codec_backends,
                &transcode_backends,
                &mut diagnostics,
            )?;
        }

        let writes_deployments = emits.contains(&Emit::Deployment) && !single_file;
        // The catalogs a generated crate embeds in the attach tables of its
        // components: the catalogs the components use, which only a build with
        // a codec can give a generated interface type.
        let rust_encodings: &[String] = backends.get("rust").map_or(&[], Vec::as_slice);
        let attach_units: BTreeSet<&str> = match &lowered_system {
            Some(lowered) if writes_crate_files && !rust_encodings.is_empty() => {
                attach_catalog_units(lowered)
            }
            _ => BTreeSet::new(),
        };
        let mut catalogs: BTreeMap<String, Vec<u8>> = BTreeMap::new();
        if emits.contains(&Emit::Catalog) || writes_deployments || !attach_units.is_empty() {
            // The catalog bytes of each unit are lowered once and shared by
            // the catalog files, the catalogs a deployment embeds and the
            // catalogs the attach tables embed. A deployment's regions can name
            // a unit the build does not own (a dependency), so those units are
            // lowered here too.
            let own_units = catalog_units(&own);
            let mut units: BTreeSet<&str> = BTreeSet::new();
            if emits.contains(&Emit::Catalog) || writes_deployments {
                units.extend(own_units.iter().copied());
            }
            if writes_deployments && let Some(lowered) = &lowered_system {
                units.extend(lowered.regions.iter().map(|region| region.catalog.as_str()));
            }
            units.extend(attach_units);
            catalogs = lower_catalogs(&units, &others, compatible)?;
            if emits.contains(&Emit::Catalog) {
                write_catalogs(out_dir, &own_units, &catalogs)?;
            }
            if writes_deployments && let Some(lowered) = &lowered_system {
                write_deployments(out_dir, lowered, &others, &catalogs)?;
            }
        }

        if let Some(std_ir) = &std_ir {
            // `ridl.std.codec.ts` is written only when a member's codec
            // module imports it, for a payload type that is a `ridl.std`
            // scalar: `flatc` is run on `ridl.std.fbs` for that import and
            // for nothing else, so a file nothing imports could not be
            // type-checked.
            let std_codec = codec_backends.contains("typescript")
                && code_emits.contains(&Emit::TypeScript)
                && checked.iter().any(|package| {
                    let model = codegen::lower(&package.ir, &others);
                    ridl_backend_ts::codec_imports(&model)
                        .is_ok_and(|imports| imports.contains("ridl.std"))
                });
            let std_codec_backends: BTreeSet<String> = codec_backends
                .iter()
                .filter(|language| std_codec || language.as_str() != "typescript")
                .cloned()
                .collect();
            write_emits(
                out_dir,
                "ridl.std",
                std_ir,
                &others,
                &no_history,
                &code_emits,
                &resolved_plugins,
                plugin_timeout,
                selected.as_ref(),
                codegen_header.as_deref(),
                &backends,
                &wasm_backends,
                implied_wasm,
                &std_codec_backends,
                &transcode_backends,
                &mut diagnostics,
            )?;
        }

        // `<out_dir>/lib.rs` builds the module tree over the flat per-package
        // files and `<out_dir>/Cargo.toml` is the manifest that makes the
        // directory a crate at all. `ridl.std` joins the module tree whenever
        // the build wrote `ridl.std.rs` above (issue #190), because generated
        // code names those types as `crate::ridl::std::…` too.
        if writes_crate_files {
            let mut package_names: Vec<String> = checked
                .iter()
                .map(|package| package.ir.name.clone())
                .collect();
            if std_ir.is_some() {
                package_names.push("ridl.std".to_string());
            }

            // The Rust backend's own table: the manifest enables one `ridl-rt`
            // feature per encoding the backend was asked to emit a codec for,
            // and none when it was asked for none. `rust_encodings` holds them.
            // The `wasm` module is one per crate, over every package the crate
            // holds, so it is generated here rather than per package.
            let wasm_source = if wasm_backends.contains("rust") {
                let mut members: Vec<&ridl_ir::v2::Package> = packages.clone();
                members.extend(std_ir.as_ref());
                wasm_module_source(
                    &members,
                    &own,
                    &others,
                    compatible,
                    root_package.as_deref(),
                    &mut diagnostics,
                )
            } else {
                None
            };
            // The `instances` module is one per crate, over the system of the
            // root workspace.
            let instances_source = lowered_system.as_ref().and_then(|lowered| {
                // The attach check built the typed interfaces over the same
                // packages and encodings when it ran.
                let typed = attach_typed.take().unwrap_or_else(|| {
                    let encodings: Vec<ridl_backend_rust::WireEncoding> = rust_encodings
                        .iter()
                        .filter_map(|name| ridl_backend_rust::WireEncoding::parse(name))
                        .collect();
                    ridl_backend_rust::TypedInterfaces::new(&others, &encodings)
                });
                let attach = ridl_backend_rust::AttachInputs {
                    typed: &typed,
                    catalogs: &catalogs,
                };
                let module =
                    instances_module_source(lowered, &package_names, &attach, &mut diagnostics)?;
                Some(module.generated.rust_source)
            });
            write_crate_files(
                out_dir,
                &crate_name_for(root_package.as_deref()),
                root_package.as_deref(),
                &package_names,
                codegen_header.as_deref(),
                rust_encodings,
                wasm_source.as_deref(),
                instances_source.as_deref(),
                &diagnostics,
            )?;
        }

        if emits.contains(&Emit::TypeScript) {
            write_typescript_instances(
                out_dir,
                lowered_system.as_ref(),
                root_package.as_deref(),
                codegen_header.as_deref(),
                &mut diagnostics,
            )?;
        }

        // The lowered system, beside the package IR, for each IR dump emit
        // (rsdl reference §13).
        if emits.iter().any(|emit| emit.system_dump_suffix().is_some())
            && let Some(lowered) = &lowered_system
        {
            write_system_emits(out_dir, lowered, &emits, &mut diagnostics)?;
        }
    }

    Ok(CliRun {
        diagnostics,
        sources,
        lints,
        usage_error: false,
    })
}

/// The crate name for the generated `Cargo.toml`: the root manifest's
/// `[package]` name with every `.` replaced by `_`, since a dotted ridl
/// package name (`veh.common`) is not a legal Cargo package name. A
/// `[workspace]` manifest names no package, so it falls back to
/// `ridl_generated`; single-file mode never reaches this function (`run_build`
/// gates the call on `!single_file`).
///
/// The name comes from [`Compiled::root_package`], which the loader read from
/// the manifest it parsed, so the build does not find the root and parse the
/// manifest again (driftsys/ridl#760).
fn crate_name_for(root_package: Option<&str>) -> String {
    root_package
        .map(|name| name.replace('.', "_"))
        .unwrap_or_else(|| "ridl_generated".to_string())
}

/// The first line of a `Cargo.toml` that an earlier release generated. A build
/// still overwrites a file that begins with it ([`crate_file_refusals`]).
const OLD_CARGO_TOML_MARKER: &str = "# Generated by ridlc. Do not edit.";

/// The first line of a `lib.rs` that an earlier release generated, the
/// crate-root counterpart of [`OLD_CARGO_TOML_MARKER`].
const OLD_LIB_RS_MARKER: &str = "// Generated by ridlc. Do not edit.";

/// Writes `<out_dir>/lib.rs` and `<out_dir>/Cargo.toml` for a Rust emit, or
/// writes neither. With `wasm`, the source of the `wasm` module
/// (`[backend.rust] wasm = true`, or `codec = true` on another backend
/// table, which implies it), it also writes that module to
/// [`WASM_FILE`], and the crate root and the manifest name it. Without
/// `wasm`, it removes a [`WASM_FILE`] that starts with the generated marker,
/// which an earlier build with the option on wrote, and leaves any other file
/// of that name as it is.
///
/// The crate files are decided together and refused together, because a
/// crate root without a manifest and a manifest without a crate root are each
/// worse than neither. Two conditions stop every write:
///
/// - **An error-severity diagnostic is present.** [`run_build`] computes its
///   emit gate before the per-package write loop, so that gate cannot see a
///   package whose Rust generation failed inside the loop: `write_emits`
///   records the failure as a diagnostic and skips that package's `.rs`. The
///   module tree is built from every checked package, so it would name a file
///   that was never written and the crate would not compile. Re-checking here,
///   after the loop, is what sees it.
/// - **An existing destination is not a generated file.** That check is
///   [`crate_file_refusals`], which [`run_build`] runs before it writes
///   anything at all — including the per-package sources — so a refusal is a
///   build that produced nothing.
///
/// The writes themselves are not atomic and are not made so: an I/O failure on
/// either one is returned as `Err`, which aborts the build with exit code 2,
/// and a failure on the manifest therefore leaves the crate root written.
/// Making the pair atomic would need a temporary directory and a rename, which
/// buys nothing a re-run does not: the next successful build overwrites every
/// crate file, because each carries the marker that permits it.
#[expect(
    clippy::too_many_arguments,
    reason = "the crate's facts, passed once from `run_build_inner`"
)]
fn write_crate_files(
    out_dir: &Path,
    crate_name: &str,
    manifest_package: Option<&str>,
    package_names: &[String],
    header: Option<&str>,
    encodings: &[String],
    wasm: Option<&str>,
    instances: Option<&str>,
    diagnostics: &[Diagnostic],
) -> std::io::Result<()> {
    if diagnostics
        .iter()
        .any(|diagnostic| diagnostic.severity == Severity::Error)
    {
        return Ok(());
    }

    let marker = codegen::generated_marker(manifest_package);
    let header = header.unwrap_or_default();
    std::fs::write(
        out_dir.join("lib.rs"),
        render_lib_rs(
            package_names,
            &codegen::comment_preamble(&marker, header, "//"),
            wasm.is_some(),
            instances.is_some(),
        ),
    )?;
    std::fs::write(
        out_dir.join("Cargo.toml"),
        render_cargo_toml(
            crate_name,
            &codegen::comment_preamble(&marker, header, "#"),
            encodings,
            wasm.is_some(),
        ),
    )?;
    // A `wasm` module an earlier build wrote, with the option on, is removed
    // when the option is off: the crate root no longer names it. A file that
    // does not start with the generated marker is not one ridlc wrote, and is
    // left as it is.
    let wasm_path = out_dir.join(WASM_FILE);
    if wasm.is_none() && ridl_core::fs_probe::is_file(&wasm_path)? {
        let prefix = format!("// {}", codegen::GENERATED_MARKER_PREFIX);
        if std::fs::read_to_string(&wasm_path)?.starts_with(&prefix) {
            std::fs::remove_file(&wasm_path)?;
        }
    }
    if let Some(source) = wasm {
        std::fs::write(
            out_dir.join(WASM_FILE),
            format!(
                "{}{source}",
                codegen::comment_preamble(&marker, header, "//")
            ),
        )?;
    }
    // The same rule for the `instances` module: a build without a system
    // removes the file an earlier build with one wrote.
    let instances_path = out_dir.join(INSTANCES_FILE);
    if instances.is_none() && ridl_core::fs_probe::is_file(&instances_path)? {
        let prefix = format!("// {}", codegen::GENERATED_MARKER_PREFIX);
        if std::fs::read_to_string(&instances_path)?.starts_with(&prefix) {
            std::fs::remove_file(&instances_path)?;
        }
    }
    if let Some(source) = instances {
        std::fs::write(
            instances_path,
            format!(
                "{}{source}",
                codegen::comment_preamble(&marker, header, "//")
            ),
        )?;
    }
    Ok(())
}

/// The overwrite gate for the crate files: `lib.rs`, `Cargo.toml`, and
/// [`WASM_FILE`] when `wasm` is on, and [`INSTANCES_FILE`] when `instances` is
/// on. One error diagnostic per destination that
/// exists and was not written by a previous build, and an empty vector when
/// every one is safe to write.
///
/// `lib.rs` and `Cargo.toml` are not package-scoped names and `--out-dir` is
/// any directory the caller names, including the root of a hand-written crate.
/// `std::fs::write` truncates, so a build pointed at such a directory would
/// destroy sources the user wrote. A file that begins with neither the current
/// marker (`@generated by ridl`, behind the file's comment token) nor the
/// marker an earlier release wrote is treated as hand-written and is left
/// exactly as it is.
///
/// Every destination is checked even once the first has refused, so a build
/// into a hand-written crate reports every file it declined rather than one at
/// a time.
fn crate_file_refusals(
    out_dir: &Path,
    wasm: bool,
    instances: bool,
) -> std::io::Result<Vec<Diagnostic>> {
    let mut refusals = Vec::new();
    let mut files = vec![
        (out_dir.join("lib.rs"), "//", Some(OLD_LIB_RS_MARKER)),
        (out_dir.join("Cargo.toml"), "#", Some(OLD_CARGO_TOML_MARKER)),
    ];
    // The `wasm` module's file, when this build writes it. No earlier release
    // wrote it under another marker, so it has no old marker.
    if wasm {
        files.push((out_dir.join(WASM_FILE), "//", None));
    }
    // The `instances` module's file, when the workspace declares a system.
    if instances {
        files.push((out_dir.join(INSTANCES_FILE), "//", None));
    }
    for (path, comment, old_marker) in files {
        if let Some(diagnostic) = refuse_overwrite(&path, comment, old_marker)? {
            refusals.push(diagnostic);
        }
    }
    Ok(refusals)
}

/// An error diagnostic when `path` exists and was not written by a previous
/// build, or `None` when the file is absent or begins with the current marker
/// (`comment` and [`codegen::GENERATED_MARKER_PREFIX`]) or with `old_marker`,
/// when there is one.
///
/// A file this cannot read is neither written nor refused: the read error is
/// returned as the [`std::io::Error`] it is, so [`run_build`] returns `Err`
/// and the command exits 2 (ADR-0010's exit code for an I/O failure). Turning
/// it into a diagnostic would exit 1 and would assert something about the
/// file's first line that was never established — an unreadable file's
/// contents are unknown, not known to be hand-written.
fn refuse_overwrite(
    path: &Path,
    comment: &str,
    old_marker: Option<&str>,
) -> std::io::Result<Option<Diagnostic>> {
    if !ridl_core::fs_probe::exists(path)? {
        return Ok(None);
    }
    let marker = format!("{comment} {}", codegen::GENERATED_MARKER_PREFIX);
    let text = std::fs::read_to_string(path)?;
    if text.starts_with(&marker) || old_marker.is_some_and(|old| text.starts_with(old)) {
        return Ok(None);
    }
    let expected = match old_marker {
        Some(old) => format!("`{marker}` or with `{old}`"),
        None => format!("`{marker}`"),
    };
    Ok(Some(error_diagnostic(
        "",
        format!(
            "`{}` exists and does not start with {expected}, so ridlc did not write it: a file \
             that does not start with the generated marker was not generated by ridlc and could \
             be a hand-written one. This build wrote nothing at all — no crate root, no \
             generated manifest, and no package sources — and the existing file is unchanged. \
             Remove it, or build into a different --out-dir",
            path.display()
        ),
        FileId::DETACHED,
        TextRange::default(),
    )))
}

/// The generated `Cargo.toml` body: a plain `format!`, not a template — see
/// Task 7's rationale for why no templating engine is warranted for two short
/// strings. `ridl-rt` is not optional: it is `no_std` with `std` off, has no
/// dependency of its own in any feature combination, and every generated named
/// scalar's constructor names `::ridl_rt::payload::Violation` from it.
///
/// The `ridl-rt` dependency enables one feature per entry of `encodings`, in
/// order — the manifest's `[backend.rust] encodings` list, whose names are
/// `ridl-rt`'s feature names — because the codec the Rust backend emits for
/// an encoding names the reading and writing helpers that feature gates. An
/// empty list, which is a types-only build, enables none. **A feature makes
/// the generated manifest unbuildable outside this repository until a
/// `ridl-rt` release carries the feature's contents**, which is the release
/// coupling design note D-12 records and the generated manifest settles;
/// nothing here can test it, because a `rustc` proof links `ridl-rt`'s
/// source rather than a release.
///
/// The `std` feature, on by default, forwards to `ridl-rt/std`: the generated
/// face's `blocking` module is under it and is `block_on` over the async
/// face, and `block_on` is what `ridl-rt`'s `std`
/// feature gates. A build with default features off has no `blocking` module,
/// links `ridl-rt` as `no_std`, and is itself `no_std` (the crate root
/// [`render_lib_rs`] writes declares it). `validate-pattern` does not turn
/// `std` on, so it adds no `blocking` module and leaves `ridl-rt` `no_std`;
/// the crate root links the standard library while it is on, because the
/// pattern check holds its `Regex` in a `std::sync::LazyLock`.
///
/// The `regex = "1.13"` requirement is the major and minor version of the
/// `regex` crate the checker compiles every `matches` pattern with (TYPL-220).
/// An older `regex` could refuse a pattern the checker accepted, and the
/// generated `Regex::new(..).expect(..)` would then panic. A guard test in
/// `crates/ridlc/tests/` keeps its major and minor numbers equal to those of
/// the `regex` version the workspace's `Cargo.lock` resolves, which is the
/// version the checker links.
///
/// The manifest declares edition 2021 and `rust-version = "1.88"`, the
/// edition and the minimum Rust version ADR-0029 decision 5 promises the
/// generated crate compiles with. The `rust-version` lets a resolver that
/// reads it select dependency releases that Rust 1.88 builds. The
/// compatibility gate builds with every feature on and with default features
/// off. The backend's compile proofs build the emitted
/// source as edition 2024 as well.
///
/// With `wasm`, which `[backend.rust] wasm = true` sets, or `codec = true`
/// on another backend table, which implies it, `[features]` also
/// declares `wasm-exports = ["std"]`, the feature that compiles the exports of
/// the `wasm` module. The manifest declares no crate type and no profile: the
/// module is built with
/// `cargo rustc --release --target wasm32-unknown-unknown --crate-type cdylib --features wasm-exports`,
/// so a Rust consumer that depends on the crate links an `rlib` with no
/// exported symbol, and the size settings come from the caller's environment.
/// Without it the manifest is the one written before the option existed.
///
/// The `ridl-rt = "0.27"` requirement is a literal, not read from
/// `crates/ridl-rt/Cargo.toml`, because `ridlc` is an installed binary with no
/// access to this repository's sources at run time; a guard test
/// (`crates/ridlc/tests/`) keeps the two from drifting apart silently.
///
/// The comment of `validate-pattern` spells the pattern keyword `match`, the
/// earlier spelling of `matches` (typl §17.7); the manifest text keeps it.
fn render_cargo_toml(crate_name: &str, preamble: &str, encodings: &[String], wasm: bool) -> String {
    const RIDL_RT_REQUIREMENT: &str = "0.27";
    let ridl_rt = if encodings.is_empty() {
        format!(r#"ridl-rt = {{ version = "{RIDL_RT_REQUIREMENT}" }}"#)
    } else {
        let features = encodings
            .iter()
            .map(|name| format!("\"{name}\""))
            .collect::<Vec<_>>()
            .join(", ");
        format!(r#"ridl-rt = {{ version = "{RIDL_RT_REQUIREMENT}", features = [{features}] }}"#)
    };
    // `[backend.rust] wasm = true`, or `codec = true` on another backend
    // table, which implies it: the feature that compiles the exports.
    // Without the option the manifest is unchanged.
    let wasm_feature = if wasm {
        "# Export the `wasm` module's functions from a wasm32 cdylib.\n\
         wasm-exports = [\"std\"]\n"
    } else {
        ""
    };
    format!(
        r#"{preamble}[package]
name = "{crate_name}"
version = "0.0.0"
edition = "2021"
rust-version = "1.88"

[features]
default = ["validate-pattern", "std"]
# Enforce `match` patterns in generated constructors. The crate links the
# standard library while it is on. Disable on a target that cannot carry the
# regex dependency; range and length checks are unaffected.
validate-pattern = ["dep:regex"]
std = ["ridl-rt/std"]
debug = ["ridl-rt/debug"]
{wasm_feature}
[dependencies]
{ridl_rt}
regex = {{ version = "1.13", optional = true }}

[lib]
path = "lib.rs"
"#
    )
}

/// The `cfg` predicate under which the generated crate is `no_std`: neither
/// of the two features that need the standard library is on.
const NO_STD: &str = r#"not(any(feature = "std", feature = "validate-pattern"))"#;

/// Builds the module tree that makes the flat emitted files reachable at the
/// `crate::…` paths generated code already uses.
///
/// `veh.common` and `veh.adas` produce one `veh` module containing two leaves,
/// each pointing at its flat file. The output is deterministic because the
/// tree is a `BTreeMap` keyed per segment, so the order `package_names`
/// arrives in cannot change a byte of it.
///
/// Each segment is spelled through
/// [`module_segment`](ridl_backend_rust::module_segment), which is the same
/// spelling `ridl_backend_rust::type_path` gives a segment of a cross-package
/// reference: a package segment that is a Rust keyword (`veh.mod` is a legal
/// typl package name) must be escaped identically on both surfaces, or the
/// crate either does not parse or does not resolve.
fn render_lib_rs(package_names: &[String], preamble: &str, wasm: bool, instances: bool) -> String {
    #[derive(Default)]
    struct Node {
        children: std::collections::BTreeMap<String, Node>,
        file: Option<String>,
    }

    let mut root = Node::default();
    for name in package_names {
        let mut node = &mut root;
        for segment in name.split('.') {
            node = node
                .children
                .entry(ridl_backend_rust::module_segment(segment))
                .or_default();
        }
        node.file = Some(format!("{name}.rs"));
    }

    fn render(node: &Node, depth: usize, out: &mut String) {
        let pad = "    ".repeat(depth);
        for (segment, child) in &node.children {
            // A lint on the name of a module reads the level at the `mod`
            // item, so the allow also covers the contents of the module.
            let allow_name = if ridl_backend_rust::non_snake_case(segment) {
                format!("{pad}#[allow(non_snake_case)]\n")
            } else {
                String::new()
            };
            match &child.file {
                Some(file) if child.children.is_empty() => {
                    // Every module loaded from a generated file is skipped by
                    // rustfmt: the file is formatted by prettyplease, whose
                    // layout `cargo fmt --check` would otherwise reject.
                    out.push_str(&format!("{pad}#[rustfmt::skip]\n"));
                    out.push_str(&format!("{pad}#[path = \"{file}\"]\n"));
                    out.push_str(&allow_name);
                    out.push_str(&format!("{pad}pub mod {segment};\n"));
                }
                _ => {
                    // An inline (non-leaf) module's own children would
                    // otherwise search a subdirectory named after every
                    // enclosing module (rustc's default module-path
                    // resolution for a module with no `#[path]`); anchoring
                    // this module at `.` keeps its children's own `#[path]`
                    // attributes resolving against the flat output directory.
                    out.push_str(&format!("{pad}#[path = \".\"]\n"));
                    out.push_str(&allow_name);
                    out.push_str(&format!("{pad}pub mod {segment} {{\n"));
                    if let Some(file) = &child.file {
                        // `segment` is itself a package as well as a
                        // namespace for its children (`veh` alongside
                        // `veh.common`) — the `_` arm above would otherwise
                        // drop `segment`'s own file. It cannot simply be
                        // nested under its own name: generated code names a
                        // type in package `veh` as `crate::veh::Speed`, not
                        // `crate::veh::veh::Speed`, so the file is loaded as
                        // a module and re-exported, which puts its items at
                        // the path the references use.
                        //
                        // The re-export loses one name: a package `veh`
                        // declaring a type called `common` alongside a
                        // package `veh.common` has that type hidden by the
                        // explicit `pub mod common` below, because Rust has
                        // one type namespace per module (driftsys/ridl#416).
                        // `ridl_backend_rust::type_path` writes a reference
                        // to such a type as `crate::veh::__ridl_package::common`,
                        // so the module is `pub` for a consumer to write the
                        // same path, and `#[doc(hidden)]` because it is a
                        // second path to every item of `veh` and not one to
                        // use otherwise.
                        //
                        // No ridl name reaches `__ridl_package`. MANI-006
                        // holds only a manifest's own `[package] name` to
                        // `[a-z][a-z0-9]*`; a segment that comes from a
                        // subdirectory is not checked by it. But every file
                        // of a package declares that package's full name
                        // (TYPL-002), and the lexer reads each segment of a
                        // `package` declaration as an identifier, which
                        // starts with a letter, so a directory named
                        // `__ridl_package` never becomes a package. A
                        // declaration name is lexed the same way, and the
                        // keyword escape only appends `_`, so neither a type
                        // of `veh` nor a child package spells this module.
                        out.push_str(&format!("{pad}    #[rustfmt::skip]\n"));
                        out.push_str(&format!("{pad}    #[path = \"{file}\"]\n"));
                        out.push_str(&format!("{pad}    #[doc(hidden)]\n"));
                        out.push_str(&format!("{pad}    pub mod __ridl_package;\n"));
                        // A package whose own file emits no public item
                        // leaves this glob with nothing to import, which
                        // rustc reports as an unused import.
                        out.push_str(&format!("{pad}    #[allow(unused_imports)]\n"));
                        out.push_str(&format!("{pad}    pub use __ridl_package::*;\n"));
                    }
                    render(child, depth + 1, out);
                    out.push_str(&format!("{pad}}}\n"));
                }
            }
        }
    }

    // The crate is `no_std` when neither feature that needs the standard
    // library is on: `std`, for the `blocking` module, and `validate-pattern`,
    // for the pattern check's `::std::sync::LazyLock`. Without the first line
    // the crate links the standard library whatever its features are, and
    // fails to build for a target that has none.
    //
    // The generated package files name `::std::string::String` and
    // `::std::vec::Vec`, and call `<[u8]>::to_vec`, all of which `alloc`
    // provides. In a `no_std` build, `alloc` is linked under the name `std`,
    // so those paths resolve to the same types in `alloc`, and the package
    // files stay the same in both modes and in single-file mode. The alias
    // exists so that a single-file consumer with the standard library keeps
    // compiling without an `extern crate alloc;` of its own, which
    // `::alloc::` paths in the package files would require of it.
    let mut out = format!(
        "{preamble}#![cfg_attr({NO_STD}, no_std)]\n\n\
         #[cfg({NO_STD})]\n\
         extern crate alloc as std;\n\n"
    );
    render(&root, 0, &mut out);
    if wasm {
        // The module `[backend.rust] wasm = true`, or `codec = true` on
        // another backend table, which implies it, adds
        // (`wasm_module_source`). A package whose first segment is `wasm`
        // would claim the same
        // module name, and `wasm_module_source` refuses that build.
        out.push_str(&format!(
            "#[rustfmt::skip]\n#[path = \"{WASM_FILE}\"]\npub mod wasm;\n"
        ));
    }
    if instances {
        // The numbers of the instances of the system (`instances_module_source`).
        // A package whose first segment is `instances` would claim the same
        // module name, and `instances_module_source` refuses that build.
        out.push_str(&format!(
            "/// The number of every instance of the system, from `instances.lock`.\n\
             #[rustfmt::skip]\n#[path = \"{INSTANCES_FILE}\"]\npub mod instances;\n"
        ));
    }
    out
}

/// The file the `instances` module of the generated crate is written to. No
/// package writes it: a package file is `<package name>.rs`, and a package
/// name starts with a letter.
const INSTANCES_FILE: &str = "__ridl_instances.rs";

/// The system-wide TypeScript instances object, beside the package modules.
const TS_INSTANCES_FILE: &str = "__ridl_instances.ts";

/// Writes the system's instance constants for a TypeScript emit, or removes
/// a generated file from an earlier build when there is no system.
fn write_typescript_instances(
    out_dir: &Path,
    system: Option<&ridl_ir::v2::System>,
    root_package: Option<&str>,
    header: Option<&str>,
    diagnostics: &mut Vec<Diagnostic>,
) -> std::io::Result<()> {
    if diagnostics.iter().any(|d| d.severity == Severity::Error) {
        return Ok(());
    }
    let path = out_dir.join(TS_INSTANCES_FILE);
    if let Some(system) = system {
        match ridl_backend_ts::generate_instances_module(system) {
            Ok(source) => {
                let marker = codegen::generated_marker(root_package);
                let preamble = codegen::comment_preamble(&marker, header.unwrap_or_default(), "//");
                std::fs::write(path, format!("{preamble}{source}"))?;
            }
            Err(ridl_backend_ts::GenerateError::Unrepresentable(message)) => {
                diagnostics.push(error_diagnostic(
                    "",
                    message,
                    FileId::DETACHED,
                    TextRange::default(),
                ));
            }
        }
    } else if ridl_core::fs_probe::is_file(&path)? {
        let marker = format!("// {}", codegen::GENERATED_MARKER_PREFIX);
        if std::fs::read_to_string(&path)?.starts_with(&marker) {
            std::fs::remove_file(path)?;
        }
    }
    Ok(())
}

/// The `instances` module for the lowered `system`, with the components that
/// got no attach table, or `None` with an error diagnostic pushed when the
/// build cannot have one: a package whose first segment is `instances` already
/// uses the module name, or `generate_instances_module_with` refuses the system
/// (its documentation lists the causes).
fn instances_module_source(
    system: &ridl_ir::v2::System,
    package_names: &[String],
    attach: &ridl_backend_rust::AttachInputs<'_>,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<ridl_backend_rust::InstancesModule> {
    let mut refuse = |message: String| {
        diagnostics.push(error_diagnostic(
            "",
            message,
            FileId::DETACHED,
            TextRange::default(),
        ));
        None
    };
    if let Some(name) = package_names
        .iter()
        .find(|name| name.split('.').next() == Some("instances"))
    {
        return refuse(format!(
            "a workspace that declares a system adds a module `instances` to the generated \
             crate, and package `{name}` already uses that module name"
        ));
    }
    match ridl_backend_rust::generate_instances_module_with(system, attach) {
        Ok(module) => Some(module),
        Err(err) => refuse(err.message),
    }
}

/// The catalogs the attach tables of the components of `system` can embed: the
/// catalog of every interface a component provides or requires.
fn attach_catalog_units(system: &ridl_ir::v2::System) -> BTreeSet<&str> {
    let used: BTreeSet<String> = ridl_ir::codegen::component_interfaces(system)
        .into_iter()
        .flat_map(|set| set.interfaces)
        .map(|used| used.key.catalog)
        .collect();
    system
        .regions
        .iter()
        .map(|region| region.catalog.as_str())
        .filter(|catalog| used.contains(*catalog))
        .collect()
}

/// The file the `wasm` module of the generated crate is written to. No package
/// writes it: a package file is `<package name>.rs`, and a package name starts
/// with a letter.
const WASM_FILE: &str = "__ridl_wasm.rs";

/// The source of the `wasm` module (`[backend.rust] wasm = true`, or
/// `codec = true` on another backend table, which implies it) for a crate
/// that holds `members`, or `None` with an error diagnostic pushed when the
/// build cannot have one.
///
/// The payload types are those of every package of the crate, `ridl.std` and
/// remote units included. The catalog hash is that of one unit of the
/// workspace's own packages, `own`: the root package's unit when the manifest
/// names a package, otherwise the one unit the packages share. Each package is
/// lowered as the per-package Rust emit lowers it, over `others` with the
/// earlier catalogs of its unit, so the hash is the one every
/// `Interface::CATALOG` of the unit carries.
fn wasm_module_source(
    members: &[&ridl_ir::v2::Package],
    own: &[&ridl_ir::v2::Package],
    others: &[&ridl_ir::v2::Package],
    compatible: &BTreeMap<String, CompatibleHashes>,
    root_package: Option<&str>,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<String> {
    let mut refuse = |message: String| {
        diagnostics.push(error_diagnostic(
            "",
            message,
            FileId::DETACHED,
            TextRange::default(),
        ));
        None
    };
    if let Some(package) = members
        .iter()
        .find(|package| package.name.split('.').next() == Some("wasm"))
    {
        return refuse(format!(
            "`[backend.rust] wasm = true`, or `codec = true` on another backend table, which \
             implies it, adds a module `wasm` to the generated crate, and package `{}` already \
             uses that module name",
            package.name
        ));
    }
    let root_unit = root_package
        .and_then(|name| own.iter().find(|package| package.name == name))
        .map(|package| ridl_ir::v2::unit_of(package));
    let units: BTreeSet<&str> = own
        .iter()
        .map(|package| ridl_ir::v2::unit_of(package))
        .collect();
    let unit = match wasm_unit(root_unit, &units) {
        Ok(unit) => unit,
        Err(message) => return refuse(message),
    };
    let no_history = CompatibleHashes::default();
    let lower = |package: &ridl_ir::v2::Package| {
        let earlier = compatible
            .get(ridl_ir::v2::unit_of(package))
            .unwrap_or(&no_history);
        codegen::lower_with_history(package, others, earlier)
    };
    let hash = own
        .iter()
        .find(|package| ridl_ir::v2::unit_of(package) == unit)
        .map(|package| lower(package))
        .and_then(|model| model.catalog)
        .map(|catalog| catalog.hash)
        .unwrap_or_default();
    let models: Vec<v1::Model> = members.iter().map(|package| lower(package)).collect();
    let models: Vec<&v1::Model> = models.iter().collect();
    match ridl_backend_rust::generate_wasm_module(&hash, &models) {
        Ok(generated) => Some(generated.rust_source),
        Err(err) => refuse(err.message),
    }
}

/// The unit whose catalog hash the `wasm` module writes: the root package's
/// unit when the manifest names a package, otherwise the one unit of `units`,
/// the units of the workspace's own packages. A remote unit is not in `units`.
/// Any other build is refused, because the module carries one hash.
fn wasm_unit<'a>(root_unit: Option<&'a str>, units: &BTreeSet<&'a str>) -> Result<&'a str, String> {
    match (root_unit, units.len()) {
        (Some(unit), _) => Ok(unit),
        (None, 1) => Ok(units.iter().next().copied().expect("one unit")),
        (None, count) => Err(format!(
            "`[backend.rust] wasm = true`, or `codec = true` on another backend table, which \
             implies it, writes the catalog hash of one unit; this build has {count} units and \
             no root package. Build one package whose manifest is its own root, or set \
             `wasm = true` in the build of one member"
        )),
    }
}

/// Lowers the workspace's system (rsdl reference §13) and embeds in each region
/// the catalog hash of its catalog. The hash is an input to the rsdl lowering,
/// which leaves it empty, so the driver fills it in.
///
/// The hash is `ridl_ir::catalog_hash::catalog_hash` over the region's package
/// and [`catalog_scope`], the same packages [`run_build`] gives
/// `ridl_descriptor::lower` for `--emit catalog`, so each region carries the
/// hash the catalog's descriptor carries (driftsys/ridl#367).
///
/// `packages` is every checked package of the workspace and `std_ir` the
/// lowered `ridl.std`. `numbering` is the instance numbering of the workspace
/// ([`WorkspaceOutput::instances`]). `None` when [`lower_system`] is.
pub fn lower_workspace_system(
    system: &CheckedSystem,
    packages: &[&ridl_ir::v2::Package],
    std_ir: &ridl_ir::v2::Package,
    numbering: &InstanceNumbering,
) -> Option<ridl_ir::v2::System> {
    let mut lowered = lower_system(system, packages, numbering)?;
    let others = catalog_scope(packages, Some(std_ir));
    embed_catalog_hashes(&mut lowered, packages, &others);
    Some(lowered)
}

/// The name of every `deployment` the checked model holds, in declaration
/// order.
///
/// This is the count the source states. [`lower_system`] leaves out a
/// deployment an RSDL-7xx error blocked (rsdl reference §13), so the lowered
/// system's list is shorter than this one on such a build, and counting it
/// would make a workspace that declares two deployments look like a workspace
/// that declares one.
fn declared_deployments(system: &CheckedSystem) -> Vec<String> {
    system
        .deployments
        .iter()
        .map(|deployment| deployment.name.name.clone())
        .collect()
}

/// Sets each region's hash of `lowered` to the catalog hash of its unit
/// (a region's catalog is the unit's name), computed over `others`, which
/// [`catalog_scope`] builds and which holds every package of the unit.
fn embed_catalog_hashes(
    lowered: &mut ridl_ir::v2::System,
    packages: &[&ridl_ir::v2::Package],
    others: &[&ridl_ir::v2::Package],
) {
    for region in &mut lowered.regions {
        assert!(
            ridl_ir::v2::members_of_unit(&region.catalog, packages)
                .next()
                .is_some(),
            "a region's catalog is a unit of the workspace"
        );
        region.hash = ridl_ir::catalog_hash::catalog_hash(&region.catalog, others).to_vec();
    }
}

/// Whether any package of the workspace names a declaration of `ridl.std`.
/// When it does, `ridl.std` is part of the build's [`catalog_scope`].
fn references_std(packages: &[&ridl_ir::v2::Package]) -> bool {
    packages
        .iter()
        .any(|package| ridl_ir::v2::referenced_packages(package).contains("ridl.std"))
}

/// The packages a package of the build is resolved against when the build
/// writes it: every checked package of the workspace in `packages`, then
/// `std_ir` (the lowered `ridl.std`) when it is given and a package of
/// `packages` names a declaration of `ridl.std`. A backend, the codegen model
/// and the catalog descriptor read it as `others`, and the catalog hash is
/// computed over it. The descriptor's hash and a region's hash are computed
/// over the same set of packages. The order of the list does not change the
/// hash, which keys every declaration by its qualified name.
///
/// [`run_build`] calls it, and the corpus harness calls it so that its
/// codegen snapshots are lowered over the same scope as a build.
pub fn catalog_scope<'a>(
    packages: &[&'a ridl_ir::v2::Package],
    std_ir: Option<&'a ridl_ir::v2::Package>,
) -> Vec<&'a ridl_ir::v2::Package> {
    let std_ir = std_ir.filter(|_| references_std(packages));
    packages.iter().copied().chain(std_ir).collect()
}

/// Whether `diagnostic` stops [`run_build`] writing any artifact: every error
/// except an RSDL-7xx one, which blocks only the lowering of its own
/// deployment (rsdl reference §13).
fn blocks_every_artifact(diagnostic: &Diagnostic) -> bool {
    diagnostic.severity == Severity::Error && !diagnostic.code.as_str().starts_with("RSDL-7")
}

/// Maps a parser [`SyntaxError`](ridl_syntax::SyntaxError) to a coded
/// [`Diagnostic`] against `file`. The `ridl fmt` facade uses it to render the
/// parse errors of a file it refuses to reformat.
pub fn syntax_error_diagnostic(error: &ridl_syntax::SyntaxError, file: FileId) -> Diagnostic {
    error_diagnostic(
        error.code,
        house_style_message(&error.message),
        file,
        error.range,
    )
}

/// The loaded-and-checked workspace shared by [`compile_workspace`] and the
/// command drivers: the salsa [`Workspace`] and `ridl.std` handles, the
/// per-package checked IR and resolved name views, the merged diagnostics
/// remapped onto `sources`, and that source map.
struct Compiled {
    workspace: Workspace,
    std: Package,
    checked: Vec<CheckedPackage>,
    resolutions: Vec<Resolution>,
    imports: Vec<BTreeMap<String, String>>,
    /// The checked rsdl model; its diagnostics are already in `diagnostics`.
    system: CheckedSystem,
    /// The diagnostics with the severities the emit sites chose; `lints` is
    /// not applied here (ADR-0024 decision 8).
    diagnostics: Vec<Diagnostic>,
    sources: SourceMap,
    /// The lint scopes the loader resolved, carried out unapplied for the
    /// entry points that report diagnostics (ADR-0024 decision 6).
    lints: LintScopes,
    /// The normalised `[codegen] header-file` text
    /// ([`LoadedWorkspace::codegen_header`]).
    codegen_header: Option<String>,
    /// The `[backend.<name>]` tables ([`LoadedWorkspace::backends`]).
    backends: BTreeMap<String, ridl_core::BackendTable>,
    /// Each unit's `[limits]` table ([`LoadedWorkspace::unit_limits`]).
    limits: BTreeMap<String, ridl_core::UnitLimits>,
    /// The member directory the entry lies in
    /// ([`LoadedWorkspace::report_scope`]).
    report_scope: Option<PathBuf>,
    /// The root manifest's `[package]` name
    /// ([`LoadedWorkspace::root_package`]), read from the manifest the load
    /// already parsed rather than by finding the root and parsing it again
    /// (driftsys/ridl#760).
    root_package: Option<String>,
    /// The remote units the load took
    /// ([`LoadedWorkspace::remote_units`]); their packages are in `checked`.
    remote_units: BTreeMap<String, MaterializedUnit>,
    /// The number of every instance of the system
    /// ([`number_workspace_instances`]); its diagnostics are already in
    /// `diagnostics`.
    instances: InstanceNumbering,
    /// The directory the root `instances.lock` is read from
    /// ([`LoadedWorkspace::instance_lock_dir`]).
    instance_lock_dir: PathBuf,
}

/// Loads the workspace at `entry`, with the remote units of its `[imports]`
/// reached through `access`, and runs parse, resolve, and check over every
/// package, merging all diagnostics onto one [`SourceMap`].
fn load_and_check(
    db: &mut RidlDatabase,
    entry: &Path,
    overlays: &[ridl_core::Overlay],
    access: RemoteAccess<'_>,
) -> Result<Compiled, ridl_core::LoadError> {
    let std = std_package(db);
    let loaded =
        load_workspace_with_remotes(db, entry, overlays, access, crate::running_release())?;
    Ok(check_loaded(db, std, loaded))
}

/// Runs parse, resolve, and check over every package of `loaded`, then the
/// workspace-wide passes, merging all diagnostics after the loader's onto the
/// loader's [`SourceMap`]. [`load_and_check`] calls it on a workspace read from
/// disk, and [`front_end`] on a one-file workspace built from a source text, so
/// once the workspace is loaded, `ridl check` and the `ridl_check` MCP tool run
/// the same passes.
fn check_loaded(db: &RidlDatabase, std: Package, loaded: LoadedWorkspace) -> Compiled {
    let LoadedWorkspace {
        workspace,
        mut diagnostics,
        mut sources,
        lints,
        codegen_header,
        backends,
        unit_limits,
        report_scope,
        units: _,
        root_package,
        imports: _,
        remote_units,
        instance_lock,
        instance_lock_dir,
    } = loaded;

    if diagnostics.iter().any(ridl_core::is_release_refusal) {
        return Compiled {
            workspace,
            std,
            checked: Vec::new(),
            resolutions: Vec::new(),
            imports: Vec::new(),
            system: CheckedSystem::default(),
            diagnostics,
            sources,
            lints,
            codegen_header,
            backends,
            limits: unit_limits,
            report_scope,
            root_package,
            remote_units,
            instances: InstanceNumbering::default(),
            instance_lock_dir,
        };
    }
    let packages = workspace.packages(db).clone();
    let mut checked = Vec::with_capacity(packages.len());
    let mut resolutions: Vec<Resolution> = Vec::with_capacity(packages.len());
    let mut imports = Vec::with_capacity(packages.len());
    for pkg in &packages {
        // Intern this package's files into the render source map; their ids are
        // the render targets the package-relative pass diagnostics remap onto.
        let files = pkg.files(db).clone();
        let mut render_ids: Vec<FileId> = files
            .iter()
            .map(|file| sources.file_id(file.path(db), file.text(db)))
            .collect();
        // The checker stamps a lock diagnostic (RIDL-409) with the index after
        // the package's files, so the lock's own id goes last (plan decision
        // PD-12).
        if let Some(lock) = pkg.lock(db) {
            render_ids.push(sources.file_id(&lock.path, &lock.text));
        }

        // The loader keeps only manifest and law findings; the parser errors on
        // each file are collected here, like the single-file `compile` does.
        for (file, file_id) in files.iter().zip(&render_ids) {
            for error in parse_file(db, *file).errors() {
                diagnostics.push(error_diagnostic(
                    error.code,
                    house_style_message(&error.message),
                    *file_id,
                    error.range,
                ));
            }
        }

        let mut resolution = resolve_package(db, workspace, *pkg, std);
        diagnostics.extend(remap_diagnostics(
            std::mem::take(&mut resolution.diagnostics),
            &render_ids,
        ));
        resolutions.push(resolution);
        imports.push(pkg.imports(db).clone());

        let checked_pkg = check_package(db, workspace, *pkg, std);
        diagnostics.extend(remap_diagnostics(
            checked_pkg.diagnostics.clone(),
            &render_ids,
        ));
        checked.push(checked_pkg);
    }

    // The workspace-wide passes carry FileIds indexing every source file in
    // package-then-file order. Rebuild that order onto the render source map
    // and remap, mirroring the per-package remap above.
    let CheckedWorkspace {
        diagnostics: workspace_diagnostics,
        system,
    } = check_workspace(db, workspace, std);
    if !workspace_diagnostics.is_empty() {
        let mut workspace_render_ids = Vec::new();
        for pkg in &packages {
            for file in pkg.files(db) {
                workspace_render_ids.push(sources.file_id(file.path(db), file.text(db)));
            }
        }
        diagnostics.extend(remap_diagnostics(
            workspace_diagnostics,
            &workspace_render_ids,
        ));
    }
    let (instances, instance_diagnostics) =
        number_workspace_instances(&system, instance_lock.as_ref(), &mut sources);
    diagnostics.extend(instance_diagnostics);
    // RSDL-804 is raised here, not in the query, because only a driver knows
    // which backends are configured. No backend declares the namespaces it
    // consumes until the codegen plugin contract exists (ADR-0020), so the
    // command drivers claim none and every backend key draws the warning.
    diagnostics.extend(unclaimed_backend_keys(
        db,
        &system,
        &BTreeSet::new(),
        &mut sources,
    ));

    diagnostics.extend(check_design_lints(
        db,
        &packages,
        &checked,
        &resolutions,
        &mut sources,
    ));
    // RIDL-153 to RIDL-155 read types, not interactions, so they
    // run for a workspace with no interface, whenever a backend table enables
    // podbuf.
    // They lower each package to the codegen model, so they skip a package
    // that has an error, or that depends on one, and still examine the clean
    // packages of the workspace. The errors that count are the ones that stop
    // `ridl build` writing any artifact (`blocks_every_artifact`). The
    // encodings are those of every `[backend.<name>]` table.
    let encodings = enabled_encodings(&backends);
    if encodings.iter().any(|name| name == "podbuf") {
        let std_ir = check_package(db, workspace, std, std).ir;
        let blocked = size_checks_blocked(db, &packages, &checked, &diagnostics, &sources, false);
        diagnostics.extend(design_lints::check_podbuf(
            db,
            &packages,
            &checked,
            &resolutions,
            &blocked,
            &std_ir,
            &encodings,
            &mut sources,
        ));
    }
    drop_remote_non_errors(&mut diagnostics, &sources, &remote_units);
    // The size pass raises errors only, so it runs after the remote units'
    // non-errors are dropped. A podbuf error above blocks its package here.
    let sized = check_payload_sizes(
        db,
        workspace,
        std,
        &packages,
        &checked,
        &resolutions,
        &diagnostics,
        &backends,
        &unit_limits,
        &mut sources,
    );
    diagnostics.extend(sized);

    let mut compiled = Compiled {
        workspace,
        std,
        checked,
        resolutions,
        imports,
        system,
        diagnostics,
        sources,
        lints,
        codegen_header,
        backends,
        limits: unit_limits,
        report_scope,
        root_package,
        remote_units,
        instances,
        instance_lock_dir,
    };
    // After the checks, which read the IR without a limit, the limit is
    // recorded on the interactions for every consumer of the checked IR.
    design_lints::annotate_payload_limits(db, &packages, &mut compiled.checked, &compiled.limits);
    compiled
}

/// Numbers every instance of `system`'s closure against `lock`, the root
/// `instances.lock` (rsdl §7), and returns the numbering with the RSDL-314 and
/// RSDL-315 diagnostics of the lock. The lock file is interned into `sources`,
/// so the diagnostics point into it. `check_loaded` and the language server
/// both call it, so `ridl check` and the editor report the same findings.
pub fn number_workspace_instances(
    system: &CheckedSystem,
    lock: Option<&InstanceLockFile>,
    sources: &mut SourceMap,
) -> (InstanceNumbering, Vec<Diagnostic>) {
    let numbering = number_instances(system, lock.map(|file| &file.lock));
    let Some(file) = lock else {
        return (numbering, Vec::new());
    };
    let lock_file = sources.file_id(&file.path, &file.text);
    let lock_dir = match Path::new(&file.path).parent() {
        Some(dir) if !dir.as_os_str().is_empty() => dir.to_string_lossy().into_owned(),
        _ => ".".to_string(),
    };
    let diagnostics = instance_lock_diagnostics(&numbering, lock_file, &lock_dir);
    (numbering, diagnostics)
}

/// The encoding names that every `[backend.<name>]` table enables, as one
/// sorted set. The `ridl` facade's `root_manifest_encodings` computes the same
/// list from the root manifest; a change to one is made to the other.
fn enabled_encodings(backends: &BTreeMap<String, ridl_core::BackendTable>) -> Vec<String> {
    let mut encodings: Vec<String> = backends
        .values()
        .flat_map(|table| table.encodings.iter().map(|(name, _)| name.clone()))
        .collect();
    encodings.sort();
    encodings.dedup();
    encodings
}

/// The size pass over a checked workspace (ADR-0030 decisions 12, 14 and 17):
/// RIDL-151 (a payload above the limit that a `[limits]` entry gives its
/// interaction), RIDL-152 (a `[limits.interaction]` key that names no
/// interaction of its unit) and RIDL-157 (a payload above the default ceiling
/// of its kind where no entry applies). Every code is an error, so lint levels do not apply, and a
/// remote unit's packages are read as targets and never examined.
///
/// `packages`, `checked` and `resolutions` describe the same packages in the
/// same order, as [`check_design_lints`] takes them; `workspace` and `std`
/// are the handles they were checked against. `diagnostics` are the
/// diagnostics raised so far: a package with an error that stops `ridl build`
/// writing any artifact, and a package that depends on one, is skipped, and an
/// error in a manifest skips the packages beneath that manifest only.
/// `backends` are the `[backend.<name>]` tables, whose `encodings` are sized
/// as one set (FlatBuffers when none is named), and `limits` the `[limits]`
/// table of each unit by unit name. The spans of the returned diagnostics
/// point into `sources`. `ridl check`, `ridl build` and the language server
/// run the pass through this function, so they cannot diverge.
#[allow(clippy::too_many_arguments)]
pub fn check_payload_sizes(
    db: &RidlDatabase,
    workspace: Workspace,
    std: Package,
    packages: &[Package],
    checked: &[CheckedPackage],
    resolutions: &[Resolution],
    diagnostics: &[Diagnostic],
    backends: &BTreeMap<String, ridl_core::BackendTable>,
    limits: &BTreeMap<String, ridl_core::UnitLimits>,
    sources: &mut SourceMap,
) -> Vec<Diagnostic> {
    // With no interaction to size and no entry to match, the pass has
    // nothing to report, so the site index and the std IR are not built.
    let nothing_to_size = checked
        .iter()
        .all(|package| package.ir.shapes().next().is_none())
        && limits
            .values()
            .all(|table| table.limits.interactions.is_empty());
    if nothing_to_size {
        return Vec::new();
    }
    let blocked = size_checks_blocked(db, packages, checked, diagnostics, sources, true);
    let encodings = enabled_encodings(backends);
    let std_ir = check_package(db, workspace, std, std).ir;
    design_lints::check_payload_sizes(
        db,
        packages,
        checked,
        resolutions,
        &blocked,
        &std_ir,
        &encodings,
        limits,
        sources,
    )
}

/// Per entry of `packages`, whether the size pass and the podbuf checks skip
/// it: the package has an error that blocks every artifact, or depends on a
/// package that does. An error that no package's source file carries blocks
/// every package, except that with `by_manifest` an error in a file whose
/// directory holds the files of some packages blocks only those packages: a
/// manifest error of one unit does not stop the checks of another unit.
fn size_checks_blocked(
    db: &RidlDatabase,
    packages: &[Package],
    checked: &[CheckedPackage],
    diagnostics: &[Diagnostic],
    sources: &SourceMap,
    by_manifest: bool,
) -> Vec<bool> {
    let paths: Vec<BTreeSet<String>> = packages
        .iter()
        .map(|package| {
            package
                .files(db)
                .iter()
                .map(|file| file.path(db).to_string())
                .collect()
        })
        .collect();
    let mut blocked = vec![false; packages.len()];
    let mut everywhere = false;
    for diagnostic in diagnostics.iter().filter(|d| blocks_every_artifact(d)) {
        let owner = sources
            .path(diagnostic.primary.file)
            .and_then(|path| paths.iter().position(|set| set.contains(path)));
        match owner {
            Some(index) => blocked[index] = true,
            None => {
                let beneath: Vec<usize> = if by_manifest {
                    sources
                        .path(diagnostic.primary.file)
                        .and_then(|path| Path::new(path).parent())
                        .map(|dir| {
                            (0..paths.len())
                                .filter(|index| {
                                    paths[*index]
                                        .iter()
                                        .any(|file| Path::new(file).starts_with(dir))
                                })
                                .collect()
                        })
                        .unwrap_or_default()
                } else {
                    Vec::new()
                };
                if beneath.is_empty() {
                    everywhere = true;
                }
                for index in beneath {
                    blocked[index] = true;
                }
            }
        }
    }
    if everywhere {
        return vec![true; packages.len()];
    }
    // A dependent of a blocked package is blocked, transitively.
    loop {
        let mut changed = false;
        for index in 0..checked.len() {
            if blocked[index] {
                continue;
            }
            let referenced = ridl_ir::v2::referenced_packages(&checked[index].ir);
            let depends = checked.iter().zip(&blocked).any(|(other, other_blocked)| {
                *other_blocked && referenced.contains(&other.ir.name)
            });
            if depends {
                blocked[index] = true;
                changed = true;
            }
        }
        if !changed {
            return blocked;
        }
    }
}

/// A remote unit is a read-only dependency (ADR-0002 §5): every Warning and
/// Info whose primary span is in a file of a remote unit is dropped, before
/// any lint level is applied — so the consumer's `[lints]` never reach the
/// unit, wherever the cache lies — and every Error there is prefixed with the
/// unit name when the loader has not done so already. The loader applies the
/// same rule to its own findings; this applies it to the parser's, the
/// resolver's, the checker's and the workspace passes'.
pub fn drop_remote_non_errors(
    diagnostics: &mut Vec<Diagnostic>,
    sources: &SourceMap,
    remote_units: &BTreeMap<String, MaterializedUnit>,
) {
    diagnostics.retain_mut(|diagnostic| {
        let Some(path) = sources.path(diagnostic.primary.file) else {
            return true;
        };
        let path = Path::new(path);
        let Some((unit, _)) = remote_units
            .iter()
            .find(|(_, unit)| path.starts_with(&unit.dir))
        else {
            return true;
        };
        if diagnostic.severity != Severity::Error {
            return false;
        }
        let prefix = format!("remote unit `{unit}`: ");
        if !diagnostic.message.starts_with(&prefix) {
            diagnostic.message.insert_str(0, &prefix);
        }
        true
    });
}

/// The codegen request for one package (ADR-0020 decision 9; the IR
/// specification §7): the schema name and this toolchain's version first,
/// the model lowered over `others` — the same scope every code emit reads,
/// so the request's `model` is the same JSON value as the
/// `--emit codegen-model` artifact, one indentation level deeper — the
/// backend `options`, the artifact base `ridlc` names this package's files
/// after, and the selected `deployment` section. [`write_emits`] builds it once
/// per package and hands each in-tree backend and each plugin a copy whose
/// `options` are those of that backend's own `[backend.<name>]` table; a test
/// that wants the bytes a plugin sees builds it here.
pub fn codegen_request(
    base: &str,
    package: &ridl_ir::v2::Package,
    others: &[&ridl_ir::v2::Package],
    compatible: &[[u8; 32]],
    options: Vec<v1::BackendOption>,
    deployment: Option<v1::Deployment>,
    header: Option<&str>,
) -> v1::CodegenRequest {
    codegen_request_with_history(
        base,
        package,
        others,
        &CompatibleHashes::of_catalogs(compatible),
        options,
        deployment,
        header,
    )
}

/// [`codegen_request`], with the earlier hashes of each interface too.
fn codegen_request_with_history(
    base: &str,
    package: &ridl_ir::v2::Package,
    others: &[&ridl_ir::v2::Package],
    compatible: &CompatibleHashes,
    options: Vec<v1::BackendOption>,
    deployment: Option<v1::Deployment>,
    header: Option<&str>,
) -> v1::CodegenRequest {
    v1::CodegenRequest {
        schema: codegen::SCHEMA.to_string(),
        toolchain: env!("CARGO_PKG_VERSION").to_string(),
        model: Some(codegen::lower_with_history(package, others, compatible)),
        options,
        artifact_base: base.to_string(),
        deployment,
        generated_marker: codegen::generated_marker(Some(&package.name)),
        header: header.unwrap_or_default().to_string(),
    }
}

/// A `--deployment` name that no deployment of the system carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownDeployment {
    /// The name the caller gave.
    pub requested: String,
    /// The names of the deployments the workspace declares, sorted.
    pub known: Vec<String>,
    /// Whether the workspace has a `system` at all. With `known` empty, this
    /// is what separates the two reasons no deployment can be named: no
    /// `system` to carry one, or a `system` with no `deployment` block. Both
    /// are reachable, and naming the wrong one sends a reader to the wrong
    /// file.
    pub has_system: bool,
}

impl std::fmt::Display for UnknownDeployment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match (self.known.is_empty(), self.has_system) {
            (true, false) => write!(
                f,
                "no deployment named `{}`; the workspace declares no system, so no deployment can be named",
                self.requested
            ),
            (true, true) => write!(
                f,
                "no deployment named `{}`; the system declares no deployment, so no deployment can be named",
                self.requested
            ),
            (false, _) => write!(
                f,
                "no deployment named `{}`; the system declares: {}",
                self.requested,
                self.known.join(", ")
            ),
        }
    }
}

impl std::error::Error for UnknownDeployment {}

/// The deployment section every codegen request of one build carries.
///
/// `declared` is the name of every `deployment` the source declares, in any
/// order ([`WorkspaceOutput::declared_deployments`]). It decides how many
/// deployments the workspace has, and `system` — the lowered system, which
/// leaves out a deployment an RSDL-7xx error blocked (rsdl reference §13) —
/// supplies the facts of the one selected. Counting the lowered system's
/// deployments instead would carry one deployment silently when the source
/// declares two and an error dropped one.
///
/// With a `name`: the deployment of that name, or [`UnknownDeployment`] when
/// the lowered system has none of that name. A name the source declares but
/// the lowering dropped is such an error; the caller resolves that case by
/// reporting the error it already holds, which takes precedence over the
/// unknown name. The error reads `has_system` off `system`, which is also
/// `None` when an error in the closure blocked the lowering (rsdl reference
/// §13) — that case is an error, so the caller's precedence rule reports it
/// and the message is never rendered. Without a `name`: the deployment when
/// the source declares
/// exactly one, and `None` for several declarations or none, so that a request
/// for such a workspace has no deployment section at all. `None` as well when
/// the source declares exactly one and the lowering dropped it, which is an
/// RSDL-7xx error the caller already holds and reports.
///
/// `packages` holds every package of the workspace, `ridl.std` included.
pub fn select_deployment(
    system: Option<&ridl_ir::v2::System>,
    declared: &[String],
    name: Option<&str>,
    packages: &[&ridl_ir::v2::Package],
) -> Result<Option<v1::Deployment>, UnknownDeployment> {
    let lowered = |wanted: &str| {
        system.and_then(|system| codegen::lower_deployment(system, wanted, packages))
    };
    match name {
        Some(requested) => lowered(requested).map(Some).ok_or_else(|| {
            let mut known = declared.to_vec();
            known.sort();
            UnknownDeployment {
                requested: requested.to_string(),
                known,
                has_system: system.is_some(),
            }
        }),
        None => Ok(requested_or_only(declared, None).and_then(lowered)),
    }
}

/// The name of the deployment a build selects, before the lowering says
/// whether it exists: the requested `name`, or, with none, the one deployment
/// the source declares, and `None` for several declarations or none
/// ([`select_deployment`] holds the rule in full). RSDL-807 reads this to
/// know which deployment's links to compare, before the levels are applied.
fn requested_or_only<'a>(declared: &'a [String], name: Option<&'a str>) -> Option<&'a str> {
    match (name, declared) {
        (Some(requested), _) => Some(requested),
        (None, [only]) => Some(only.as_str()),
        (None, _) => None,
    }
}

/// Where a response came from, for the diagnostics and the refusals it
/// draws: an in-tree backend's message is reported as it is, because the
/// backend is part of `ridlc` and its messages are pinned by the corpus
/// snapshots; a plugin's is prefixed with the plugin's name, because the
/// plugin is not.
#[derive(Clone, Copy)]
enum Origin<'a> {
    InTree { language: &'a str },
    Plugin { name: &'a str },
}

impl Origin<'_> {
    fn describe(self) -> String {
        match self {
            Origin::InTree { language } => format!("the {language} backend"),
            Origin::Plugin { name } => format!("plugin `{name}`"),
        }
    }
}

/// Writes the files of one response under `out_dir`, or none of them.
///
/// The response's diagnostics are recorded first, each at its own severity,
/// an unset or unknown severity counting as an error (`plugin.proto`). Then,
/// if any is an error, no file is written — a backend that failed produced
/// no artifact, as before the contract. Otherwise every path is checked
/// against [`codegen::check_path`] before any file is written, so a
/// response with one path that would escape `out_dir` writes nothing at
/// all, and the refusal names its origin and the path. A path with
/// directories in it has them created.
fn write_response(
    out_dir: &Path,
    origin: Origin<'_>,
    response: &v1::CodegenResponse,
    diagnostics: &mut Vec<Diagnostic>,
) -> std::io::Result<()> {
    for diagnostic in &response.diagnostics {
        let severity = match v1::DiagnosticSeverity::try_from(diagnostic.severity) {
            Ok(v1::DiagnosticSeverity::Warning) => Severity::Warning,
            Ok(v1::DiagnosticSeverity::Info) => Severity::Info,
            Ok(v1::DiagnosticSeverity::Error | v1::DiagnosticSeverity::Unspecified) | Err(_) => {
                Severity::Error
            }
        };
        let message = match origin {
            Origin::InTree { .. } => diagnostic.message.clone(),
            Origin::Plugin { name } => format!("plugin `{name}`: {}", diagnostic.message),
        };
        diagnostics.push(Diagnostic {
            severity,
            ..error_diagnostic("", message, FileId::DETACHED, TextRange::default())
        });
    }
    if codegen::has_error(response) {
        return Ok(());
    }

    let mut refused = false;
    for file in &response.files {
        if let Err(reason) = codegen::check_path(&file.path) {
            refused = true;
            diagnostics.push(error_diagnostic(
                "",
                format!(
                    "{} returned a file path `{}` that ridlc will not write: {reason}",
                    origin.describe(),
                    file.path
                ),
                FileId::DETACHED,
                TextRange::default(),
            ));
        }
    }
    if refused {
        return Ok(());
    }

    for file in &response.files {
        let path = out_dir.join(&file.path);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        match &file.content {
            Some(v1::generated_file::Content::Text(text)) => std::fs::write(&path, text)?,
            Some(v1::generated_file::Content::Binary(bytes)) => std::fs::write(&path, bytes)?,
            None => std::fs::write(&path, b"")?,
        }
    }
    Ok(())
}

/// Writes the catalog descriptor of each of `own_units` (the units of the
/// build with at least one interface shape, [`catalog_units`]) to
/// `<unit>.catalog.binfb` in `out_dir`, in unit name order. `catalogs` holds
/// the bytes [`lower_catalogs`] produced for them.
fn write_catalogs(
    out_dir: &Path,
    own_units: &BTreeSet<&str>,
    catalogs: &BTreeMap<String, Vec<u8>>,
) -> std::io::Result<()> {
    for unit in own_units {
        std::fs::write(
            out_dir.join(format!("{unit}{}", ridl_descriptor::FILE_SUFFIX)),
            &catalogs[*unit],
        )?;
    }
    Ok(())
}

/// The units of `packages` that get a catalog descriptor: those that declare
/// an interface or a service with an inline body.
fn catalog_units<'a>(packages: &[&'a ridl_ir::v2::Package]) -> BTreeSet<&'a str> {
    packages
        .iter()
        .filter(|package| package.shapes().next().is_some())
        .map(|package| ridl_ir::v2::unit_of(package))
        .collect()
}

/// The catalog descriptor bytes of each of `units`, lowered over `others`
/// with the earlier hashes `compatible` lists for the unit (none for
/// a unit absent from it). A lowering failure is an I/O error, as for
/// [`write_catalogs`].
fn lower_catalogs(
    units: &BTreeSet<&str>,
    others: &[&ridl_ir::v2::Package],
    compatible: &BTreeMap<String, CompatibleHashes>,
) -> std::io::Result<BTreeMap<String, Vec<u8>>> {
    let no_history = CompatibleHashes::default();
    let mut catalogs = BTreeMap::new();
    for unit in units {
        let earlier = compatible.get(*unit).unwrap_or(&no_history);
        let bytes = ridl_descriptor::lower_with_history(unit, others, earlier)
            .map_err(|err| std::io::Error::other(err.to_string()))?;
        catalogs.insert((*unit).to_owned(), bytes);
    }
    Ok(catalogs)
}

/// Writes `<stem>.deployment.binfb` for each deployment of the lowered
/// `system`, with the catalog descriptors in `catalogs` embedded. The stem is
/// the deployment's `file` attribute, or `<package>.<name>` in lowercase
/// ([`ridl_ir::artifact::deployment_file_stem`], rsdl reference §3.4). A
/// lowering failure is an I/O error, which the command reports with exit
/// code 2.
fn write_deployments(
    out_dir: &Path,
    system: &ridl_ir::v2::System,
    packages: &[&ridl_ir::v2::Package],
    catalogs: &BTreeMap<String, Vec<u8>>,
) -> std::io::Result<()> {
    for deployment in &system.deployments {
        let bytes =
            ridl_descriptor::deployment::lower(system, &deployment.name, packages, catalogs)
                .map_err(|err| std::io::Error::other(err.to_string()))?;
        let stem = ridl_ir::artifact::deployment_file_stem(
            &deployment.package,
            &deployment.name,
            deployment.file.as_deref(),
        );
        std::fs::write(
            out_dir.join(format!(
                "{stem}{}",
                ridl_descriptor::deployment::FILE_SUFFIX
            )),
            bytes,
        )?;
    }
    Ok(())
}

/// Writes the selected `emits`, then the `plugins`, for one package's IR
/// into `out_dir`.
///
/// Every code emit but [`Emit::Catalog`] goes through the backend contract
/// ([`codegen::Backend`], ADR-0020 decision 9): one [`codegen_request`] is
/// built for the package — the model lowered once — and each in-tree
/// backend is called, as a plugin would be, over a copy of it whose `options`
/// are those of the backend's own `[backend.<name>]` table, the response
/// written by [`write_response`]. The Rust backend is
/// [`ridl_backend_rust::Backend`] over
/// [`generate_pipeline`](ridl_backend_rust::generate_pipeline), which emits
/// the interaction face and the descriptors beside the domain types and the
/// codec when the package's `[backend.rust] encodings` names a codec, and
/// the domain types only otherwise; TypeScript, proto3 and FlatBuffers are
/// their own crates' `Backend`; `codegen-model` is [`codegen::ModelBackend`],
/// the model written back, and `codegen-request` is
/// [`codegen::RequestBackend`], the request itself written back. The Rust backend reads the request and never the raw IR, as
/// `codegen-model` does and as a plugin must; the other three still read the
/// raw IR, so each is constructed with a [`codegen::RawIr`] — the package and
/// `others`, the caller's full package list ([`run_build`]), which proto3 and
/// FlatBuffers read to resolve a cross-package reference themselves — and reads
/// that in place of the request's model. A backend that cannot render this
/// package answers with an error diagnostic and no file, and only its own
/// artifact is skipped.
///
/// The podbuf headers are also checked against each other once per build,
/// before this function runs for any package: a C file includes any of them
/// together, so a C name two packages derive for two different entities
/// (`ridl_backend_podbuf::check_c_names`, over `others`) is a detached error
/// per name, naming one claimant per entity; [`Emit::Podbuf`] is dropped from
/// the build's emits so that no header is written, and the per-package files
/// of every other emit are still written (the crate's `lib.rs` and
/// `Cargo.toml` are not, as on any error of a build); the build exits 1. In
/// that run the podbuf backend is not called, so a package's own podbuf
/// refusal is reported only once the clash is repaired.
///
/// [`Emit::Catalog`] calls no backend and writes nothing here: the catalogs
/// are per unit, not per package, and [`write_catalogs`] writes them once
/// after every package.
///
/// The `ir-json`, `ir-text` and `ir-binary` emits are direct IR dumps, not
/// backends: they need no request. When the package cannot be rendered in
/// that encoding (ADR-0014 decisions 12 and 14) the failure is a diagnostic
/// and no artifact is written; `ir-binary` has no failure path (decision 7).
///
/// Each plugin runs after the emits, over a copy of the same request with the
/// `options` of its own `[backend.<name>]` table, through the process host
/// ([`plugin::run`]); a host failure is an error diagnostic naming the plugin,
/// and a response is written as an in-tree backend's is.
///
/// `compatible` holds the earlier hashes of the package's unit, carried into
/// the request's `catalog.compatible` and `interfaces[].compatible` as given.
#[expect(
    clippy::too_many_arguments,
    reason = "the build's per-package facts, passed once from `run_build_with`"
)]
fn write_emits(
    out_dir: &Path,
    base: &str,
    ir: &ridl_ir::v2::Package,
    others: &[&ridl_ir::v2::Package],
    compatible: &CompatibleHashes,
    emits: &[Emit],
    plugins: &[plugin::Plugin],
    plugin_timeout: Duration,
    deployment: Option<&v1::Deployment>,
    header: Option<&str>,
    backends: &BTreeMap<String, Vec<String>>,
    wasm_backends: &BTreeSet<String>,
    implied_wasm: bool,
    codec_backends: &BTreeSet<String>,
    transcode_backends: &BTreeSet<String>,
    diagnostics: &mut Vec<Diagnostic>,
) -> std::io::Result<()> {
    // One request per package, built only when something reads it: an IR
    // dump alone lowers nothing.
    let needs_request = !plugins.is_empty() || emits.iter().any(|emit| !emit.is_ir_dump());
    let request = needs_request.then(|| {
        codegen_request_with_history(
            base,
            ir,
            others,
            compatible,
            Vec::new(),
            deployment.cloned(),
            header,
        )
    });
    // Each backend is handed the request with its own `[backend.<name>]`
    // options; a table for another backend is not visible to it.
    let request_for = |language: &str| {
        request.as_ref().map(|request| v1::CodegenRequest {
            options: backend_options(
                backends,
                wasm_backends,
                implied_wasm,
                codec_backends,
                transcode_backends,
                language,
            ),
            ..request.clone()
        })
    };
    let raw = codegen::RawIr {
        package: ir,
        others,
    };

    for emit in emits {
        // The wildcard-free discipline of `Emit::ir_dump_suffix` applies here
        // too: without it, a new emit could be classified in the table and
        // wildcarded out of the writer, which no test catches before this
        // crate's test targets build. Same lint pair, same reason.
        #[deny(
            clippy::wildcard_enum_match_arm,
            clippy::match_wildcard_for_single_variants
        )]
        let backend: Box<dyn codegen::Backend + '_> = match emit {
            Emit::Rust => Box::new(ridl_backend_rust::Backend),
            Emit::TypeScript => Box::new(ridl_backend_ts::Backend::new(raw)),
            Emit::Proto => Box::new(ridl_backend_proto::Backend::new(raw)),
            Emit::Flatbuffers => Box::new(ridl_backend_flatbuffers::Backend::new(raw)),
            Emit::Podbuf => Box::new(ridl_backend_podbuf::Backend::new(raw)),
            Emit::CodegenModel => Box::new(codegen::ModelBackend),
            Emit::CodegenRequest => Box::new(codegen::RequestBackend),
            // Written once per build by `write_catalogs`, not per package.
            Emit::Catalog | Emit::Deployment => continue,
            Emit::IrJson => match ridl_ir::v2::to_json_pretty(ir) {
                Ok(json) => {
                    std::fs::write(ir_dump_path(out_dir, base, *emit), json)?;
                    continue;
                }
                // The pbjson-generated writer has no nesting limit (ADR-0014
                // decision 14); its one remaining failure is an enum field
                // holding a discriminant outside the schema — a tool-level
                // failure with no source span, reported the way a backend's
                // refusal is, with no artifact written.
                Err(err) => {
                    diagnostics.push(error_diagnostic(
                        "",
                        err.to_string(),
                        FileId::DETACHED,
                        TextRange::default(),
                    ));
                    continue;
                }
            },
            // Prototext still transcodes through the descriptor pool and
            // keeps the recursion-limit failure mode JSON lost (ADR-0014
            // decisions 12 and 14): the failure is a diagnostic and no
            // artifact is written.
            Emit::IrText => match ridl_ir::v2::to_text_format(ir) {
                Ok(text) => {
                    std::fs::write(ir_dump_path(out_dir, base, *emit), text)?;
                    continue;
                }
                Err(err) => {
                    diagnostics.push(error_diagnostic(
                        "",
                        err.to_string(),
                        FileId::DETACHED,
                        TextRange::default(),
                    ));
                    continue;
                }
            },
            // Binary needs no descriptors and no transcode, so it has no
            // recursion-limit failure path (ADR-0014 decision 7). The
            // interaction class is checked here, because `to_binary` cannot
            // fail and the strict reader refuses an invalid combination.
            Emit::IrBinary => {
                if let Err(err) = ridl_ir::class::check_package(ir) {
                    diagnostics.push(error_diagnostic(
                        "",
                        err.to_string(),
                        FileId::DETACHED,
                        TextRange::default(),
                    ));
                    continue;
                }
                std::fs::write(
                    ir_dump_path(out_dir, base, *emit),
                    ridl_ir::v2::to_binary(ir),
                )?;
                continue;
            }
        };
        let table = emit
            .backend_table()
            .expect("a code emit reads a backend table");
        let request = request_for(table).expect("a code emit builds the request");
        let response = backend.generate(&request);
        write_response(
            out_dir,
            Origin::InTree {
                language: backend.language(),
            },
            &response,
            diagnostics,
        )?;
    }

    for plugin in plugins {
        let request = request_for(&plugin.language).expect("a plugin builds the request");
        let name = plugin.name();
        match plugin::run(plugin, &request, plugin_timeout) {
            Ok(response) => {
                write_response(
                    out_dir,
                    Origin::Plugin { name: &name },
                    &response,
                    diagnostics,
                )?;
            }
            Err(err) => diagnostics.push(error_diagnostic(
                "",
                err.to_string(),
                FileId::DETACHED,
                TextRange::default(),
            )),
        }
    }
    Ok(())
}

/// The options a backend receives for its `[backend.<name>]` table, sorted by
/// key as the codegen protocol states: a `codec` option with the value `true`
/// when `codec_backends` holds `language`, an `encodings` option whose value
/// joins the names with `,` in manifest order when the table names an
/// encoding, a `wasm` option with the value `implied` for `rust` when
/// `implied_wasm`, or `true` when `wasm_backends` holds `language`, and a
/// `transcode` option with the value `true` when `transcode_backends` holds
/// `language`, and no other option.
fn backend_options(
    backends: &BTreeMap<String, Vec<String>>,
    wasm_backends: &BTreeSet<String>,
    implied_wasm: bool,
    codec_backends: &BTreeSet<String>,
    transcode_backends: &BTreeSet<String>,
    language: &str,
) -> Vec<v1::BackendOption> {
    let mut options = Vec::new();
    if let Some(names) = backends.get(language).filter(|names| !names.is_empty()) {
        options.push(v1::BackendOption {
            key: ridl_core::manifest::ENCODINGS_KEY.to_string(),
            value: names.join(","),
        });
    }
    let wasm = if implied_wasm && language == "rust" {
        Some("implied")
    } else if wasm_backends.contains(language) {
        Some("true")
    } else {
        None
    };
    if let Some(value) = wasm {
        options.push(v1::BackendOption {
            key: ridl_core::manifest::WASM_KEY.to_string(),
            value: value.to_string(),
        });
    }
    if codec_backends.contains(language) {
        options.push(v1::BackendOption {
            key: ridl_core::manifest::CODEC_KEY.to_string(),
            value: "true".to_string(),
        });
    }
    if transcode_backends.contains(language) {
        options.push(v1::BackendOption {
            key: ridl_core::manifest::TRANSCODE_KEY.to_string(),
            value: "true".to_string(),
        });
    }
    options.sort_by(|a, b| a.key.cmp(&b.key));
    options
}

/// Writes the lowered system (rsdl reference §13) once for each IR dump in
/// `emits`, to `<out_dir>/<pkg.Name><suffix>` with the suffix
/// [`Emit::system_dump_suffix`] names. A system that cannot be rendered in an
/// encoding is recorded as a detached error diagnostic and no artifact is
/// written, as [`write_emits`] does for a package.
fn write_system_emits(
    out_dir: &Path,
    system: &ridl_ir::v2::System,
    emits: &[Emit],
    diagnostics: &mut Vec<Diagnostic>,
) -> std::io::Result<()> {
    for emit in emits {
        #[deny(
            clippy::wildcard_enum_match_arm,
            clippy::match_wildcard_for_single_variants
        )]
        let rendered = match emit {
            Emit::Rust
            | Emit::TypeScript
            | Emit::Proto
            | Emit::Flatbuffers
            | Emit::Podbuf
            | Emit::CodegenModel
            | Emit::CodegenRequest
            | Emit::Catalog
            | Emit::Deployment => continue,
            Emit::IrJson => ridl_ir::v2::system_to_json_pretty(system).map(String::into_bytes),
            Emit::IrText => ridl_ir::v2::system_to_text_format(system).map(String::into_bytes),
            Emit::IrBinary => Ok(ridl_ir::v2::system_to_binary(system)),
        };
        let suffix = emit
            .system_dump_suffix()
            .expect("only IR dump emits write the system");
        match rendered {
            Ok(bytes) => std::fs::write(
                out_dir.join(format!("{}{suffix}", system.qualified_name())),
                bytes,
            )?,
            Err(err) => diagnostics.push(error_diagnostic(
                "",
                err.to_string(),
                FileId::DETACHED,
                TextRange::default(),
            )),
        }
    }
    Ok(())
}

/// The artifact path of one IR dump: `<out_dir>/<base><suffix>`, with the
/// suffix drawn from [`Emit::ir_dump_suffix`] so the writer never spells an
/// extension the snapshot surface does not recognise (issue #218 item 4).
fn ir_dump_path(out_dir: &Path, base: &str, emit: Emit) -> PathBuf {
    let suffix = emit
        .ir_dump_suffix()
        .expect("only IR dump emits name an IR artifact");
    out_dir.join(format!("{base}{suffix}"))
}

/// The manifest root governing `entry` — the root the loader loads from
/// ([`ridl_core::find_root`]), where `ridl.lock` lives. `None` means
/// single-file mode: a `.typl` file with no manifest anywhere up the tree.
fn manifest_root_of(entry: &Path) -> Option<PathBuf> {
    if entry.is_file() {
        entry.parent().and_then(ridl_core::find_root)
    } else if entry.is_dir() {
        ridl_core::find_root(entry)
    } else {
        None
    }
}

#[cfg(test)]
mod render_lib_rs_tests {
    use super::render_lib_rs;

    /// Every module whose code is in a generated file carries
    /// `#[rustfmt::skip]`, so that `cargo fmt` over a crate that contains the
    /// generated crate leaves the generated files as they are. The inline
    /// modules anchored at `.` hold no generated code and carry none.
    #[test]
    fn every_module_loaded_from_a_generated_file_is_skipped_by_rustfmt() {
        let names = [
            "veh".to_string(),
            "veh.common".to_string(),
            "ridl.std".to_string(),
        ];
        let lib = render_lib_rs(&names, "", true, false);
        let lines: Vec<&str> = lib.lines().map(str::trim).collect();

        let mut files = 0;
        for (index, line) in lines.iter().enumerate() {
            if !line.starts_with("#[path = ") {
                continue;
            }
            let skipped = index > 0 && lines[index - 1] == "#[rustfmt::skip]";
            if *line == "#[path = \".\"]" {
                assert!(!skipped, "an inline module is skipped, lib.rs was:\n{lib}");
            } else {
                files += 1;
                assert!(
                    skipped,
                    "{line} has no #[rustfmt::skip], lib.rs was:\n{lib}"
                );
            }
        }
        // `veh.rs` under `__ridl_package`, `veh.common.rs`, `ridl.std.rs` and
        // the `wasm` module's file.
        assert_eq!(files, 4, "lib.rs was:\n{lib}");
    }

    /// A package name that is a strict prefix of another (`veh` alongside
    /// `veh.common`) lands in `render_lib_rs`'s non-leaf arm, which — without
    /// the fix — emits an inline `pub mod veh { … }` for the dotted sibling
    /// and drops `veh`'s own file entirely. Both files must stay reachable,
    /// and `veh`'s items must sit at `crate::veh`, which is where generated
    /// code names them. Nesting the file under its own name keeps it
    /// reachable at `crate::veh::veh` and still fails every reference: this
    /// test compiles one to say so.
    #[test]
    fn a_package_name_that_is_a_prefix_of_another_keeps_both_files_reachable() {
        let names = ["veh".to_string(), "veh.common".to_string()];
        let lib = render_lib_rs(&names, "", false, false);

        assert!(
            lib.contains("#[path = \"veh.rs\"]"),
            "veh's own file must stay reachable, lib.rs was:\n{lib}"
        );
        assert!(
            lib.contains("#[path = \"veh.common.rs\"]"),
            "veh.common's file must stay reachable, lib.rs was:\n{lib}"
        );

        // The proof. `veh.common` names a type from `veh` the way the Rust
        // backend does, as `crate::veh::…`.
        let dir = tempfile::tempdir().expect("a temp dir is created");
        std::fs::write(dir.path().join("veh.rs"), "pub struct Speed(pub f64);\n")
            .expect("the prefix package is written");
        std::fs::write(
            dir.path().join("veh.common.rs"),
            "pub struct Reading(pub crate::veh::Speed);\n",
        )
        .expect("the dotted package is written");
        std::fs::write(dir.path().join("lib.rs"), &lib).expect("the crate root is written");

        // Held across the spawn: a fork here must not land inside another
        // test's write of a script it then executes (`SPAWNS`).
        let spawning = crate::spawning();
        let status = std::process::Command::new("rustc")
            .args([
                "--edition",
                "2024",
                "--crate-type",
                "lib",
                "--emit",
                "metadata",
            ])
            .arg("-o")
            .arg(dir.path().join("prefix.rmeta"))
            .arg(dir.path().join("lib.rs"))
            .status()
            .expect("rustc must be installed and runnable for this test to be meaningful");
        drop(spawning);
        assert!(
            status.success(),
            "a reference to the prefix package must resolve at crate::veh, lib.rs was:\n{lib}"
        );
    }

    /// Compiles `lib.rs` as a crate root over one package file, with `cfgs`
    /// passed to `rustc` and for `target` when one is given, and returns
    /// whether it compiled.
    ///
    /// The package file names the `String` and `Vec` paths and the `to_vec`
    /// call the backend emits, and, under `validate-pattern`, the
    /// `::std::sync::LazyLock` the pattern check holds its `Regex` in. It
    /// names no `ridl_rt` item, so no `ridl-rt` rlib is needed for any target.
    fn compiles_with(lib: &str, cfgs: &[&str], target: Option<&str>) -> bool {
        let dir = tempfile::tempdir().expect("a temp dir is created");
        std::fs::write(
            dir.path().join("veh.rs"),
            "pub struct Label(pub ::std::string::String, pub ::std::vec::Vec<u8>);\n\
             pub fn label() -> Label {\n\
                 Label(::std::string::String::from(\"a\"), b\"a\".to_vec())\n\
             }\n\
             #[cfg(feature = \"validate-pattern\")]\n\
             pub static PATTERN: ::std::sync::LazyLock<u8> = ::std::sync::LazyLock::new(|| 0);\n",
        )
        .expect("the package is written");
        std::fs::write(dir.path().join("lib.rs"), lib).expect("the crate root is written");
        let mut command = std::process::Command::new("rustc");
        command.args([
            "--edition",
            "2024",
            "--crate-type",
            "lib",
            "--emit",
            "metadata",
        ]);
        if let Some(target) = target {
            command.args(["--target", target]);
        }
        for cfg in cfgs {
            command.args(["--cfg", cfg]);
        }
        // Held across the spawn, as above.
        let spawning = crate::spawning();
        let compiled = command
            .arg("-o")
            .arg(dir.path().join("root.rmeta"))
            .arg(dir.path().join("lib.rs"))
            .status()
            .expect("rustc must be installed and runnable for this test to be meaningful")
            .success();
        drop(spawning);
        compiled
    }

    /// The crate root is `no_std` exactly when neither `std` nor
    /// `validate-pattern` is on, and links `alloc` as `std` under the same
    /// condition.
    ///
    /// - With no feature, it compiles for `thumbv7em-none-eabihf`, which has
    ///   no standard library (rust-toolchain.toml installs it): a root that
    ///   is not `no_std` there fails on the missing `std`, and a `no_std`
    ///   root without the alias fails on the `String` and `Vec` paths.
    /// - With `validate-pattern` on, it compiles with the `LazyLock` item:
    ///   a root that is `no_std` there, or that links `alloc` as `std` there,
    ///   resolves `::std::sync` in `alloc`, which has no `LazyLock`. So the
    ///   alias must share `no_std`'s condition: when it is wider, a
    ///   std-only path no longer reaches the standard library.
    /// - With `std` on, it compiles as an ordinary crate.
    ///
    /// The lines themselves, and their order, are pinned as literals.
    #[test]
    fn the_crate_root_is_no_std_exactly_without_std_and_validate_pattern() {
        let lib = render_lib_rs(&["veh".to_string()], "", false, false);
        assert!(
            compiles_with(&lib, &[], Some("thumbv7em-none-eabihf")),
            "no feature on, for a target with no standard library: lib.rs was:\n{lib}"
        );
        assert!(
            compiles_with(&lib, &[r#"feature="validate-pattern""#], None),
            "`validate-pattern` on: lib.rs was:\n{lib}"
        );
        assert!(
            compiles_with(&lib, &[r#"feature="std""#], None),
            "`std` on: lib.rs was:\n{lib}"
        );
        assert!(
            lib.starts_with(
                "#![cfg_attr(not(any(feature = \"std\", feature = \"validate-pattern\")), no_std)]\n\
                 \n\
                 #[cfg(not(any(feature = \"std\", feature = \"validate-pattern\")))]\n\
                 extern crate alloc as std;\n"
            ),
            "lib.rs was:\n{lib}"
        );
    }
}

#[cfg(test)]
mod emit_table_tests {
    use super::Emit;

    /// Each code emit reads the table named after its language, the codegen
    /// model reads `codegen-model`, and an emit that is not a backend reads
    /// none. The names are what a manifest's `[backend.<name>]` key spells.
    #[test]
    fn each_emit_reads_its_own_backend_table() {
        assert_eq!(Emit::Rust.backend_table(), Some("rust"));
        assert_eq!(Emit::TypeScript.backend_table(), Some("typescript"));
        assert_eq!(Emit::Proto.backend_table(), Some("proto"));
        assert_eq!(Emit::Flatbuffers.backend_table(), Some("flatbuffers"));
        assert_eq!(Emit::Podbuf.backend_table(), Some("podbuf"));
        assert_eq!(Emit::CodegenModel.backend_table(), Some("codegen-model"));
        assert_eq!(
            Emit::CodegenRequest.backend_table(),
            Some("codegen-request")
        );
        for emit in [
            Emit::Catalog,
            Emit::Deployment,
            Emit::IrJson,
            Emit::IrText,
            Emit::IrBinary,
        ] {
            assert_eq!(emit.backend_table(), None, "{emit:?}");
        }
    }

    /// Only the Rust emit carries a codec, so RSDL-807 compares only its
    /// table among the in-tree emits.
    #[test]
    fn only_the_rust_emit_carries_a_codec() {
        assert!(Emit::Rust.carries_codec());
        for emit in [
            Emit::TypeScript,
            Emit::Proto,
            Emit::Flatbuffers,
            Emit::Podbuf,
            Emit::CodegenModel,
            Emit::CodegenRequest,
            Emit::Catalog,
            Emit::Deployment,
            Emit::IrJson,
            Emit::IrText,
            Emit::IrBinary,
        ] {
            assert!(!emit.carries_codec(), "{emit:?}");
        }
    }
}

#[cfg(test)]
mod wasm_unit_tests {
    use std::collections::BTreeSet;

    use super::wasm_unit;

    #[test]
    fn the_root_unit_is_chosen_over_the_others() {
        let units = BTreeSet::from(["a", "b"]);
        assert_eq!(wasm_unit(Some("b"), &units), Ok("b"));
    }

    #[test]
    fn without_a_root_the_one_unit_is_chosen() {
        assert_eq!(wasm_unit(None, &BTreeSet::from(["a"])), Ok("a"));
    }

    #[test]
    fn without_a_root_several_units_or_none_are_refused() {
        for (units, count) in [(BTreeSet::from(["a", "b"]), 2), (BTreeSet::new(), 0)] {
            assert_eq!(
                wasm_unit(None, &units),
                Err(format!(
                    "`[backend.rust] wasm = true`, or `codec = true` on another backend table, \
                     which implies it, writes the catalog hash of one unit; this build has \
                     {count} units and no root package. Build one package whose manifest is \
                     its own root, or set `wasm = true` in the build of one member"
                ))
            );
        }
    }
}

#[cfg(test)]
mod backend_options_tests {
    use std::collections::{BTreeMap, BTreeSet};

    use super::backend_options;

    fn tables() -> BTreeMap<String, Vec<String>> {
        BTreeMap::from([
            (
                "rust".to_string(),
                vec!["flatbuffers".to_string(), "proto3".to_string()],
            ),
            ("kotlin".to_string(), vec!["flatbuffers".to_string()]),
            ("proto".to_string(), Vec::new()),
        ])
    }

    fn encodings(language: &str) -> Vec<(String, String)> {
        backend_options(
            &tables(),
            &BTreeSet::new(),
            false,
            &BTreeSet::new(),
            &BTreeSet::new(),
            language,
        )
        .into_iter()
        .map(|option| (option.key, option.value))
        .collect()
    }

    /// `codec = true` sends a `codec` option to its own table only, and an
    /// implied `wasm` reaches the `rust` request as `implied`, a written one as
    /// `true`, and neither adds a `wasm` option on its own.
    #[test]
    fn backend_options_carries_codec_and_the_implied_wasm() {
        let options = |wasm: &BTreeSet<String>,
                       implied: bool,
                       codec: &BTreeSet<String>,
                       language: &str|
         -> Vec<(String, String)> {
            backend_options(&tables(), wasm, implied, codec, &BTreeSet::new(), language)
                .into_iter()
                .map(|option| (option.key, option.value))
                .collect()
        };
        let pair = |key: &str, value: &str| (key.to_string(), value.to_string());
        let rust_encodings = pair("encodings", "flatbuffers,proto3");
        let codec = BTreeSet::from(["typescript".to_string()]);
        let none = BTreeSet::new();
        assert_eq!(
            options(&none, true, &codec, "rust"),
            vec![rust_encodings.clone(), pair("wasm", "implied")]
        );
        assert_eq!(
            options(&none, true, &codec, "typescript"),
            vec![pair("codec", "true")]
        );
        let rust = BTreeSet::from(["rust".to_string()]);
        assert_eq!(
            options(&rust, false, &codec, "rust"),
            vec![rust_encodings.clone(), pair("wasm", "true")]
        );
        assert_eq!(
            options(&none, false, &none, "rust"),
            vec![rust_encodings.clone()]
        );
        assert!(options(&none, false, &none, "typescript").is_empty());
        // One table with every option: sorted by key, `codec` first.
        let rust_codec = BTreeSet::from(["rust".to_string()]);
        assert_eq!(
            options(&none, true, &rust_codec, "rust"),
            vec![
                pair("codec", "true"),
                rust_encodings,
                pair("wasm", "implied")
            ]
        );
    }

    #[test]
    fn the_rust_request_carries_the_rust_encodings_only() {
        let pair = |value: &str| {
            vec![(
                ridl_core::manifest::ENCODINGS_KEY.to_string(),
                value.to_string(),
            )]
        };
        assert_eq!(encodings("rust"), pair("flatbuffers,proto3"));
        assert_eq!(encodings("kotlin"), pair("flatbuffers"));
        assert!(encodings("typescript").is_empty());
        assert!(
            encodings("proto").is_empty(),
            "a table that names no encoding sends no option"
        );
    }

    /// `wasm = true` adds a `wasm` option to that table's request only, after
    /// its encodings, and is sent even when the table names no encoding.
    #[test]
    fn a_wasm_table_adds_the_wasm_option() {
        let wasm = BTreeSet::from(["rust".to_string(), "proto".to_string()]);
        let options = |language: &str| -> Vec<(String, String)> {
            backend_options(
                &tables(),
                &wasm,
                false,
                &BTreeSet::new(),
                &BTreeSet::new(),
                language,
            )
            .into_iter()
            .map(|option| (option.key, option.value))
            .collect()
        };
        let wasm_option = (
            ridl_core::manifest::WASM_KEY.to_string(),
            "true".to_string(),
        );
        assert_eq!(
            options("rust"),
            vec![
                (
                    ridl_core::manifest::ENCODINGS_KEY.to_string(),
                    "flatbuffers,proto3".to_string()
                ),
                wasm_option.clone(),
            ]
        );
        assert_eq!(options("proto"), vec![wasm_option]);
        assert_eq!(options("kotlin").len(), 1);
    }

    /// `transcode = true` adds a `transcode` option to that table's request
    /// only, and no table sends one otherwise.
    #[test]
    fn a_transcode_table_adds_the_transcode_option() {
        let transcode = BTreeSet::from(["rust".to_string()]);
        let options = |transcode: &BTreeSet<String>, language: &str| -> Vec<(String, String)> {
            backend_options(
                &tables(),
                &BTreeSet::new(),
                false,
                &BTreeSet::new(),
                transcode,
                language,
            )
            .into_iter()
            .map(|option| (option.key, option.value))
            .collect()
        };
        let option = (
            ridl_core::manifest::TRANSCODE_KEY.to_string(),
            "true".to_string(),
        );
        assert_eq!(
            options(&transcode, "rust"),
            vec![
                (
                    ridl_core::manifest::ENCODINGS_KEY.to_string(),
                    "flatbuffers,proto3".to_string()
                ),
                option,
            ]
        );
        assert_eq!(options(&transcode, "kotlin").len(), 1);
        assert!(
            !options(&BTreeSet::new(), "rust")
                .iter()
                .any(|(key, _)| key == "transcode")
        );
    }
}

/// Probes of generated files report a failure instead of treating the file as
/// absent (driftsys/ridl#1320). A symbolic link loop makes the metadata of a
/// path fail without any permission change, so these tests also run as root.
#[cfg(all(test, unix))]
mod unreadable_probe_tests {
    use super::*;

    /// A directory holding a symbolic link `name` that points at itself.
    fn directory_with_loop(name: &str) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(name, dir.path().join(name)).unwrap();
        dir
    }

    #[test]
    fn the_overwrite_gate_reports_a_file_whose_type_cannot_be_read() {
        let dir = directory_with_loop("lib.rs");
        let result = refuse_overwrite(&dir.path().join("lib.rs"), "//", None);
        assert!(result.is_err(), "{result:?}");
    }

    #[test]
    fn a_stale_wasm_module_that_cannot_be_inspected_is_reported() {
        let dir = directory_with_loop(WASM_FILE);
        let result = write_crate_files(dir.path(), "c", None, &[], None, &[], None, None, &[]);
        assert!(result.is_err(), "{result:?}");
    }

    #[test]
    fn a_stale_instances_module_that_cannot_be_inspected_is_reported() {
        let dir = directory_with_loop(INSTANCES_FILE);
        let result = write_crate_files(dir.path(), "c", None, &[], None, &[], None, None, &[]);
        assert!(result.is_err(), "{result:?}");
    }

    #[test]
    fn a_stale_typescript_instances_file_that_cannot_be_inspected_is_reported() {
        let dir = directory_with_loop(TS_INSTANCES_FILE);
        let mut diagnostics = Vec::new();
        let result = write_typescript_instances(dir.path(), None, None, None, &mut diagnostics);
        assert!(result.is_err(), "{result:?}");
    }
}
