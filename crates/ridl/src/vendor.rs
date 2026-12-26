//! `ridl vendor` — copy every remote unit of the workspace's `[imports]`
//! into `vendor/` at the manifest root (ADR-0002 §7), so that a `--frozen`
//! build needs no network and no cache.
//!
//! The command loads the workspace from the manifest root with
//! [`RemoteAccess::refresh`]: each unit is read from the cache or fetched,
//! never from `vendor/`, which is what the command writes, and `ridl.lock`
//! is rewritten as a non-frozen `ridl check` rewrites it. When the load and
//! the check draw no error, [`write_vendor`] brings `vendor/` to exactly the
//! loaded units. One line per change goes to stdout, diagnostics go to
//! stderr (ADR-0010 decision 2). The exit codes follow ADR-0010 decision 1:
//! 0 when `vendor/` was written or there was nothing to change, 1 on any
//! ordinary diagnostic error, 2 on a release refusal that is not handed off to
//! another release, a missing path, a path with no manifest, a fetch failure
//! (MANI-101), or an I/O failure. Nothing in `vendor/` changes on
//! exit 1 or on a fetch failure.
//!
//! `ridl vendor --check` ([`run_check`]) compares `vendor/` with the
//! imports and `ridl.lock` instead, with no network access and no write.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use ridl_core::diag::{DiagCode, Severity, render};
use ridl_core::lint::drop_allowed_by_default;
use ridl_core::{
    Cache, RemoteAccess, RidlDatabase, VENDOR_DIR, check_vendor, find_root, load_workspace,
    read_lockfile, write_vendor,
};

/// Runs `ridl vendor` over the manifest root that governs `path`.
pub fn run(path: &Path) -> ExitCode {
    let root = match root_of(path) {
        Ok(root) => root,
        Err(code) => return code,
    };
    let cache = Cache::user_default();
    let mut db = RidlDatabase::default();
    let mut output = match ridlc::compile_workspace_with_access(
        &mut db,
        &root,
        &[],
        RemoteAccess::refresh(&cache),
    ) {
        Ok(output) => output,
        Err(err) => {
            errprintln!("error: {err}");
            return ExitCode::from(2);
        }
    };
    // `ridl vendor` applies no `[lints]` levels (ADR-0024 decision 8), so a
    // lint that is `allow` by default is left out of what it renders.
    drop_allowed_by_default(&mut output.diagnostics);
    let has_error = |code: Option<DiagCode>| {
        output.diagnostics.iter().any(|diagnostic| match code {
            Some(code) => diagnostic.code == code,
            None => diagnostic.severity == Severity::Error,
        })
    };
    if output.diagnostics.iter().any(ridl_core::is_release_refusal)
        && let Some(code) = crate::handoff::refusal(&output.diagnostics, &output.sources)
    {
        return code;
    }
    // A fetch failure means the command could not answer (exit 2); any other
    // error is a negative answer (exit 1). Nothing is written in either case.
    let refused = if output.diagnostics.iter().any(ridl_core::is_release_refusal)
        || has_error(Some(DiagCode::MANI_101))
    {
        Some(ExitCode::from(2))
    } else if has_error(None) {
        Some(ExitCode::FAILURE)
    } else {
        None
    };
    if let Some(code) = refused {
        errprint!("{}", render(&output.diagnostics, &output.sources));
        return code;
    }
    let report = match write_vendor(&root, &output.remote_units) {
        Ok(report) => report,
        Err(err) => {
            errprint!("{}", render(&output.diagnostics, &output.sources));
            errprintln!(
                "error: cannot write `{}`: {err}",
                root.join(VENDOR_DIR).display()
            );
            return ExitCode::from(2);
        }
    };
    // The load saw the directory of a unit no longer imported as a stray
    // source tree (MANI-018); the write has removed it, so that warning
    // describes nothing that is left.
    let removed: Vec<PathBuf> = report
        .removed
        .iter()
        .map(|name| root.join(VENDOR_DIR).join(name))
        .collect();
    output.diagnostics.retain(|diagnostic| {
        diagnostic.code != DiagCode::MANI_018
            || !output
                .sources
                .path(diagnostic.primary.file)
                .is_some_and(|path| removed.iter().any(|dir| Path::new(path).starts_with(dir)))
    });
    errprint!("{}", render(&output.diagnostics, &output.sources));
    for name in &report.written {
        if let Err(code) = crate::out::write(&format!("vendored {name}\n")) {
            return code;
        }
    }
    for name in &report.removed {
        if let Err(code) = crate::out::write(&format!("removed {name}\n")) {
            return code;
        }
    }
    if report.written.is_empty()
        && report.removed.is_empty()
        && let Err(code) =
            crate::out::write(&format!("{VENDOR_DIR}/ is up to date; nothing to change\n"))
    {
        return code;
    }
    ExitCode::SUCCESS
}

/// Runs `ridl vendor --check` over the manifest root that governs `path`
/// (ADR-0002 section 7: it compares and never writes). The workspace is
/// loaded without its remote units, so nothing is fetched and no cache is
/// read; `ridl.lock` is read and never rewritten. The load's own diagnostics (a manifest that does
/// not parse, for one) are rendered with those of [`check_vendor`], and
/// any ordinary Error among them is exit 1. A release refusal exits 2 before
/// reading locks or vendor state. A broken manifest gives no import set to
/// compare with, so it cannot be reported as a clean `vendor/`.
pub fn run_check(path: &Path) -> ExitCode {
    let root = match root_of(path) {
        Ok(root) => root,
        Err(code) => return code,
    };
    let mut db = RidlDatabase::default();
    let loaded = match load_workspace(&mut db, &root, ridlc::running_release()) {
        Ok(loaded) => loaded,
        Err(err) => {
            errprintln!("error: {err}");
            return ExitCode::from(2);
        }
    };
    if loaded.diagnostics.iter().any(ridl_core::is_release_refusal) {
        if let Some(code) = crate::handoff::refusal(&loaded.diagnostics, &loaded.sources) {
            return code;
        }
        errprint!("{}", render(&loaded.diagnostics, &loaded.sources));
        return ExitCode::from(2);
    }
    let mut diagnostics = loaded.diagnostics;
    let (lock, lock_diagnostics) = read_lockfile(&root.join("ridl.lock"));
    diagnostics.extend(lock_diagnostics);
    diagnostics.extend(check_vendor(&root, &loaded.imports, lock.as_ref()));
    errprint!("{}", render(&diagnostics, &loaded.sources));
    if diagnostics
        .iter()
        .any(|diagnostic| diagnostic.severity == Severity::Error)
    {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

/// The manifest root for `path`, or the exit code after the error is
/// printed: 2 for a missing path and for a path with no manifest at or
/// above it. A missing path is refused before root discovery, which would
/// otherwise walk up from it and act on the project around it.
fn root_of(path: &Path) -> Result<PathBuf, ExitCode> {
    match ridl_core::fs_probe::exists(path) {
        Ok(true) => {}
        Ok(false) => {
            errprintln!("error: `{}` does not exist", path.display());
            return Err(ExitCode::from(2));
        }
        Err(err) => {
            errprintln!("error: cannot read `{}`: {err}", path.display());
            return Err(ExitCode::from(2));
        }
    }
    if let Some(reason) = ridl_core::entry_refusal(path) {
        errprintln!("error: {reason}");
        return Err(ExitCode::from(2));
    }
    manifest_root(path).ok_or_else(|| {
        errprintln!(
            "error: no `ridl.toml` found at or above `{}`",
            path.display()
        );
        ExitCode::from(2)
    })
}

/// The manifest root that governs `path` (ADR-0002 §4 root discovery), or
/// `None` when no `ridl.toml` is at or above it.
fn manifest_root(path: &Path) -> Option<PathBuf> {
    if path.is_file() {
        path.parent().and_then(find_root)
    } else {
        find_root(path)
    }
}
