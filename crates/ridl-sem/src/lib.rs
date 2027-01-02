//! The RIDL family per-profile semantic passes: the package resolver and the
//! package checker (ADR-0007 decision 4). Carved
//! verbatim out of `ridl-core`, which kept them only until this crate existed
//! (ADR-0006 decision 2).

pub mod check;
/// The doc lints (ADR-0026) — checks over the doc comments of a file.
pub mod doc_lint;
pub mod docs;
pub mod expr;
/// Total evaluation of the guaranteed subset over the exact domains
/// (expr-core §7) — the engine behind `ridl test`'s property runs.
pub mod expr_eval;
pub mod init;
/// The ridl lint pass — advisory codes over the interaction layer.
pub mod lint;
/// The lint on the old spelling of the pattern constraint keyword.
mod old_match;
/// Recognition of the typl I-Regexp pattern language.
pub mod pattern;
pub mod resolve;
/// The rsdl checker: one workspace-level query over every `.rsdl` file (rsdl
/// reference v0.2).
pub mod rsdl;
pub mod scalar;
pub mod timing;
// The proptest range generators. Behind the default-on `testgen`
// feature so the wasm32-unknown-unknown check can drop proptest, whose
// `getrandom` dependency does not build for that target (ADR-0007 decision 5).
#[cfg(feature = "testgen")]
pub mod testgen;
pub mod ucum;
pub mod workspace;

pub use check::{
    CheckedPackage, ConstValue, UnitNumbering, check_package, const_value, unit_numbering,
};
pub use resolve::{
    LinkError, LinkTarget, Resolution, Symbol, SymbolKind, declared_symbols, doc_link_members,
    resolve_doc_link, resolve_package,
};
pub use rsdl::{
    CheckedSystem, InstanceNumbering, check_system, instance_lock_diagnostics, lower_system,
    number_instances, unclaimed_backend_keys,
};
pub use workspace::{CheckedWorkspace, check_workspace};
