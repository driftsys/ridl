//! The RIDL family compiler core: the salsa incremental database, the queries
//! built on the syntax layer (ADR-0004 §3), the
//! coded [`Diagnostic`] model every pass emits
//! (ADR-0004 §5), and the ns core — manifest, package model, and filesystem
//! discovery (ADR-0002). The resolver and checker moved to
//! `ridl-sem` (ADR-0007 decision 4).
//!
//! Filesystem discovery ([`workspace`]) and the lockfile ([`lock`]) sit behind
//! the default-on `fs` feature; remote fetch and the cache ([`fetch`](mod@fetch),
//! [`cache`]) sit behind the default-on `fetch` feature, which implies `fs`
//! (ADR-0007 decision 5). With `--no-default-features` the crate builds for
//! `wasm32-unknown-unknown`.

pub mod attributes;
#[cfg(feature = "fetch")]
pub mod cache;
pub mod catalog_history;
pub mod db;
pub mod diag;
#[cfg(feature = "fetch")]
pub mod fetch;
#[cfg(feature = "fs")]
pub mod fs_probe;
pub mod instance_lock;
pub mod interface_lock;
pub mod limits;
pub mod lint;
#[cfg(feature = "fs")]
pub mod lock;
pub mod manifest;
pub mod package;
pub mod release;
pub mod std_lib;
#[cfg(feature = "fetch")]
pub mod tree_hash;
#[cfg(feature = "fetch")]
pub mod vendor;
#[cfg(feature = "fs")]
pub mod workspace;

#[cfg(feature = "fetch")]
pub use cache::Cache;
pub use db::{InputFile, RidlDatabase, parse_file, profile_of_path};
pub use diag::{
    DiagCode, Diagnostic, FileId, FixIt, Label, Severity, SourceMap, Span, house_style_message,
    render,
};
#[cfg(feature = "fetch")]
pub use fetch::{FetchError, Frozen, fetch, materialize_imports};
#[cfg(feature = "fs")]
pub use lock::{LockEntry, Lockfile, read_lockfile, write_lockfile};
pub use manifest::{
    BackendTable, Manifest, ManifestKind, TimingDefaults, is_valid_package_name, parse_manifest,
};
pub use package::{
    CatalogEntry, Package, PackageOrigin, ServiceCatalog, Workspace, package_of, service_catalog,
};
pub use release::is_release_refusal;
pub use std_lib::std_package;
#[cfg(feature = "fetch")]
pub use tree_hash::{TreeHashError, tree_hash};
#[cfg(feature = "fetch")]
pub use vendor::{VendorWrite, check_vendor, write_vendor};
#[cfg(feature = "fs")]
pub use workspace::{
    ImportUnion, LoadError, LoadedWorkspace, MaterializedUnit, Overlay, RootRelease, UnitLimits,
    VENDOR_DIR, entry_refusal, find_root, load_workspace, load_workspace_with, read_root_release,
    source_extension_refusal,
};
#[cfg(feature = "fetch")]
pub use workspace::{RemoteAccess, VendorRead, load_workspace_with_remotes};
