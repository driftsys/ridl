//! Name resolution.
//!
//! [`resolve_package`] builds a package's local view of names (its own
//! declarations, the implicit `ridl.std` names, and the alias-aware imports)
//! and reports the module diagnostics ADR-0002 §2 and §5–6 define —
//! wildcard/relative imports (TYPL-003), cross-package cycles (TYPL-004),
//! conflicting imports (TYPL-006), unused imports (TYPL-007), needless
//! aliases (TYPL-008), and duplicate declarations (TYPL-009). It resolves
//! package references in the fixed order of ADR-0002 §5: workspace member →
//! the package's own `[imports]` → the workspace `[imports]` → error. A key of
//! an `[imports]` map binds to the remote unit the loader loaded for the key's
//! URL; that unit's packages are reached only through the key that pins them.
//!
//! [`resolve_doc_link`] resolves the target of a doc link or an `@see` tag
//! (typl §14, ADR-0026) against that view, for the checker and the language
//! server alike.
//!
//! The single-file resolver lived here until the checker moved onto the
//! package model; the package checker (`check`) is its replacement.
//!
//! Reads the `family.ungram`-generated typed AST (`ridl_syntax::ast`).

use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, HashMap, HashSet};

use ridl_core::db::InputFile;
use ridl_core::diag::{DiagCode, Diagnostic, FileId, Severity, SourceMap, Span};
use ridl_core::package::{Package, PackageOrigin, Workspace, package_of};
use ridl_core::parse_file;
use ridl_ir::v2;
use ridl_syntax::ast::{
    self, AstNode, Definition, HasModifiers, HasName, Import, InterfaceDef, QualifiedName,
    SourceFile,
};
use ridl_syntax::{SyntaxKind, SyntaxNode};
use rowan::TextRange;

use crate::docs::DocInfo;

/// The kind of a declared name — one variant per typl definition keyword,
/// plus the ridl `interface` declaration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SymbolKind {
    Type,
    Const,
    Struct,
    Enum,
    EnumSet,
    Union,
    Interface,
    /// A `service` declaration (ADR-0034): bound only for a service declared
    /// with one `CamelCase` name.
    Service,
}

// ==========================================================================
// The package resolver
// ==========================================================================

/// One name visible inside a package, resolved to its defining declaration.
///
/// `name` and `package` name the declaration at its **definition site** — for
/// an aliased import the map key is the local alias while `name`/`package`
/// still point at the original declaration, so an editor can jump to the real
/// source. `file`/`range` are that declaration's site. `internal` records the
/// `internal` modifier (TYPL-005 exposure is enforced by the checker);
/// `is_error` records the `error` modifier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Symbol {
    pub name: String,
    pub package: String,
    pub kind: SymbolKind,
    pub internal: bool,
    pub is_error: bool,
    pub file: InputFile,
    pub range: TextRange,
}

/// A package's resolved local view: every name it can reference by a bare
/// identifier (its own declarations, `ridl.std`, and imported names, first
/// wins) plus the module diagnostics resolution raised.
///
/// The diagnostics' spans carry a [`FileId`] indexing `pkg.files(db)` in order
/// (every resolver diagnostic points into one of the package's own files); a
/// renderer reconstructs the source map by interning `pkg.files(db)` in the
/// same order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Resolution {
    /// The package whose view this is. A qualified path resolved in this view
    /// may name this package's own `internal` declarations (typl §3.3).
    pub package: String,
    pub symbols: HashMap<String, Symbol>,
    pub diagnostics: Vec<Diagnostic>,
}

/// Resolves the names visible inside `pkg` (ADR-0002 §2, §5–6; typl §3.2–3.4).
///
/// `std` is the embedded `ridl.std` package. It is threaded in as a parameter
/// rather than reached through `ws` because `ridl.std` is deliberately absent
/// from [`Workspace::packages`] and its constructor
/// ([`std_package`](ridl_core::std_package)) needs `&mut RidlDatabase`, which a
/// tracked query cannot hold. Every package implicitly imports all of
/// `ridl.std` (typl §3.2).
#[salsa::tracked(returns(clone))]
pub fn resolve_package(
    db: &dyn salsa::Database,
    ws: Workspace,
    pkg: Package,
    std: Package,
) -> Resolution {
    let files = pkg.files(db);
    let package_name = pkg.name(db).clone();

    // Resolver diagnostics all point into the package's own files; their
    // FileId indexes pkg.files(db) in order.
    let mut sources = SourceMap::new();
    let file_ids: Vec<FileId> = files
        .iter()
        .map(|file| sources.file_id(file.path(db), file.text(db)))
        .collect();

    let mut diagnostics = Vec::new();
    let mut symbols: HashMap<String, Symbol> = HashMap::new();

    // 1. Local declarations, in source order across both declaration shapes
    //    (typl definitions and ridl interfaces). First declaration wins
    //    everywhere (ADR-0007 decision 6); a later duplicate is TYPL-009 at
    //    its own name.
    for (index, file) in files.iter().enumerate() {
        let source = source_file(db, *file);
        for declaration in declarations(&source) {
            let Some(name) = declaration.name() else {
                continue;
            };
            let range = declaration.name_range();
            match symbols.entry(name.clone()) {
                Entry::Vacant(entry) => {
                    entry.insert(declaration.symbol(name, &package_name, *file, range));
                }
                Entry::Occupied(_) => diagnostics.push(diagnostic(
                    DiagCode::TYPL_009,
                    Severity::Error,
                    file_ids[index],
                    range,
                    format!("duplicate declaration of `{name}`"),
                )),
            }
        }
    }
    // Local names win over imports, which win over the implicit `ridl.std`.
    let locals: HashSet<String> = symbols.keys().cloned().collect();

    let std_names: HashSet<String> = declared_symbols(db, std)
        .into_iter()
        .filter(|(_, symbol)| !symbol.internal)
        .map(|(name, _)| name)
        .collect();

    // 2. Imports: collect, then analyse collisions/usage/cycles.
    let records = collect_imports(db, ws, pkg, &file_ids, &mut diagnostics);
    let used = collect_used_names(db, files);
    apply_imports(
        &records,
        &locals,
        &std_names,
        &used,
        &mut symbols,
        &mut diagnostics,
    );
    detect_cycles(db, ws, pkg, &records, &mut diagnostics);

    // 3. Implicit `ridl.std` names, where nothing already binds.
    for (name, symbol) in declared_symbols(db, std) {
        if symbol.internal {
            continue;
        }
        symbols.entry(name).or_insert(symbol);
    }

    Resolution {
        package: package_name,
        symbols,
        diagnostics,
    }
}

/// One import as the resolver understands it, after shape detection and §5
/// package resolution.
struct ImportRecord {
    /// The name the import binds locally — the alias, or the last path segment.
    local_name: String,
    /// The last path segment (what the local name would be without an alias).
    base_name: String,
    aliased: bool,
    /// The package path (every segment except the last).
    package_path: String,
    file_id: FileId,
    range: TextRange,
    /// The resolved declaration, when the path names a loaded package that
    /// exposes the imported symbol.
    bound: Option<Symbol>,
    /// The loaded package the path resolves to, member or remote (for cycle
    /// detection).
    target: Option<Package>,
    /// Why the path names a loaded package and yet binds nothing
    /// ([`unbound_reason`]).
    unbound: Option<String>,
    /// The URL of the remote unit the path's key pins, when that unit is
    /// loaded and holds no package named by the path.
    missing_remote: Option<String>,
    /// The path resolves nowhere (ADR-0002 §5 step 4).
    unknown: bool,
}

/// Collects every import of `pkg`, emitting TYPL-003 for wildcard/relative
/// imports and resolving each named import's package path per ADR-0002 §5.
fn collect_imports(
    db: &dyn salsa::Database,
    ws: Workspace,
    pkg: Package,
    file_ids: &[FileId],
    diagnostics: &mut Vec<Diagnostic>,
) -> Vec<ImportRecord> {
    let mut records = Vec::new();
    for (index, file) in pkg.files(db).iter().enumerate() {
        let source = source_file(db, *file);
        for import in source.imports() {
            let range = import.syntax().text_range();
            let file_id = file_ids[index];
            match import_shape(&import) {
                ImportShape::Wildcard => diagnostics.push(diagnostic(
                    DiagCode::TYPL_003,
                    Severity::Error,
                    file_id,
                    range,
                    "wildcard imports are not permitted".to_string(),
                )),
                ImportShape::Relative => diagnostics.push(diagnostic(
                    DiagCode::TYPL_003,
                    Severity::Error,
                    file_id,
                    range,
                    "relative imports are not permitted".to_string(),
                )),
                ImportShape::Malformed => {}
                ImportShape::Named {
                    package_path,
                    symbol_name,
                } => {
                    let aliased = import.as_token().is_some();
                    let local_name = import
                        .alias()
                        .and_then(|alias| alias.ident_token())
                        .map(|token| token.text().to_string())
                        .unwrap_or_else(|| symbol_name.clone());
                    let (bound, target, missing_remote, unknown) =
                        match resolve_source(db, ws, pkg, &package_path) {
                            PackageSource::Member(member) => {
                                (exposed(db, member, &symbol_name), Some(member), None, false)
                            }
                            PackageSource::Remote {
                                package: Some(package),
                                ..
                            } => (
                                exposed(db, package, &symbol_name),
                                Some(package),
                                None,
                                false,
                            ),
                            PackageSource::Remote { url, package: None } => (
                                None,
                                None,
                                unit_is_loaded(db, ws, &url).then_some(url),
                                false,
                            ),
                            PackageSource::Unknown => (None, None, None, true),
                        };
                    let unbound = match (&bound, target) {
                        (None, Some(target)) => {
                            unbound_reason(db, pkg, target, &package_path, &symbol_name)
                        }
                        _ => None,
                    };
                    records.push(ImportRecord {
                        local_name,
                        base_name: symbol_name,
                        aliased,
                        package_path,
                        file_id,
                        range,
                        bound,
                        target,
                        unbound,
                        missing_remote,
                        unknown,
                    });
                }
            }
        }
    }
    records
}

/// The non-`internal` declaration `name` of `package`, if any.
fn exposed(db: &dyn salsa::Database, package: Package, name: &str) -> Option<Symbol> {
    declared_symbols(db, package)
        .get(name)
        .filter(|symbol| !symbol.internal)
        .cloned()
}

/// Why `package_path.name` binds nothing although `target`, the package of
/// `package_path`, is loaded: `target` has no declaration `name`, or the
/// declaration is `internal` to another package. `None` when `name` is a
/// declaration that `pkg` owns, or one of `.rsdl`, which is not a symbol of
/// this resolver.
fn unbound_reason(
    db: &dyn salsa::Database,
    pkg: Package,
    target: Package,
    package_path: &str,
    name: &str,
) -> Option<String> {
    match declared_symbols(db, target).get(name) {
        Some(symbol) if symbol.internal && target != pkg => {
            Some(format!("`{package_path}.{name}` is declared `internal`"))
        }
        Some(_) => None,
        None if declares_in_rsdl(db, target, name) => None,
        None => Some(format!(
            "package `{package_path}` has no declaration `{name}`"
        )),
    }
}

/// Whether `package` declares `name` as a system, a component, a
/// distribution or a deployment (rsdl §3).
fn declares_in_rsdl(db: &dyn salsa::Database, package: Package, name: &str) -> bool {
    package.files(db).iter().any(|file| {
        source_file(db, *file)
            .syntax()
            .children()
            .filter(|node| {
                matches!(
                    node.kind(),
                    SyntaxKind::SystemDef
                        | SyntaxKind::ComponentDef
                        | SyntaxKind::DistributionDef
                        | SyntaxKind::DeploymentDef
                )
            })
            .any(|node| {
                node.children()
                    .find_map(ast::Name::cast)
                    .and_then(|name| name.ident_token())
                    .is_some_and(|token| token.text() == name)
            })
    })
}

/// Analyses the collected imports: binds the winners, and raises the
/// collision (TYPL-006), needless-alias (TYPL-008), unused (TYPL-007),
/// missing-remote-package (a path the loaded remote unit does not hold), and
/// unresolved-package (§5 step 4) diagnostics.
fn apply_imports(
    records: &[ImportRecord],
    locals: &HashSet<String>,
    std_names: &HashSet<String>,
    used: &HashSet<String>,
    symbols: &mut HashMap<String, Symbol>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    // The distinct package paths each base name is imported from. An alias
    // resolves a collision only when the base name would name *something else*
    // without it, so this counts targets rather than import lines: importing
    // one symbol twice under one alias leaves the base name unambiguous and
    // the alias still needless (TYPL-008). Counting lines suppressed that
    // warning, which stayed invisible while the repeat was a TYPL-006 error.
    let mut base_name_sources: HashMap<&str, HashSet<&str>> = HashMap::new();
    for record in records {
        base_name_sources
            .entry(record.base_name.as_str())
            .or_default()
            .insert(record.package_path.as_str());
    }

    // The first import to claim each local name, and the target it binds it
    // to — `(package_path, base_name)`, the declaration the name resolves to.
    // A later import claiming the same local name for the *same* target is an
    // identical repeat: it binds precisely what is already bound, so nothing
    // conflicts. Only a later import naming a *different* target is TYPL-006.
    let mut first_target: HashMap<&str, (&str, &str)> = HashMap::new();
    for record in records {
        let target = (record.package_path.as_str(), record.base_name.as_str());
        let first_for_name = !first_target.contains_key(record.local_name.as_str());

        if let Some(url) = &record.missing_remote {
            diagnostics.push(diagnostic(
                DiagCode::NONE,
                Severity::Error,
                record.file_id,
                record.range,
                format!(
                    "unresolved import: {}",
                    not_a_package_of_the_unit(&record.package_path, url)
                ),
            ));
        }
        if record.unknown {
            diagnostics.push(diagnostic(
                DiagCode::NONE,
                Severity::Error,
                record.file_id,
                record.range,
                format!(
                    "unresolved import: {}",
                    not_a_member_and_not_pinned(&record.package_path)
                ),
            ));
        }

        // TYPL-006: two imports bind the same local name to *different*
        // declarations and neither is aliased to a distinct one. The first
        // keeps the name; each later one naming something else is flagged, and
        // aliasing one of them is the remedy the message gives.
        //
        // An identical repeat is deliberately silent. Imports bind at package
        // scope and files within a package are purely organisational
        // (ADR-0002 §1), so a package's imports are a set: repeating one adds
        // nothing to it and removes nothing from it. Flagging a repeat only
        // when the two lines share a file would make the file boundary
        // significant, which §1 denies; flagging it across files would report
        // the ordinary habit of writing each file's imports at its head.
        let colliding = first_target
            .get(record.local_name.as_str())
            .is_some_and(|first| *first != target);
        if colliding {
            diagnostics.push(diagnostic(
                DiagCode::TYPL_006,
                Severity::Error,
                record.file_id,
                record.range,
                format!(
                    "conflicting import of `{}`: alias one of the colliding imports",
                    record.local_name
                ),
            ));
        }

        // TYPL-008: an alias that resolves no collision — its base name is not
        // shared by another import and does not clash with a local declaration.
        if record.aliased {
            let base_shared = base_name_sources
                .get(record.base_name.as_str())
                .is_some_and(|sources| sources.len() >= 2);
            if !base_shared && !locals.contains(&record.base_name) {
                diagnostics.push(diagnostic(
                    DiagCode::TYPL_008,
                    Severity::Warning,
                    record.file_id,
                    record.range,
                    format!(
                        "import alias `{}` is not needed: `{}` does not collide",
                        record.local_name, record.base_name
                    ),
                ));
            }
        }

        // TYPL-007: an import that binds a real symbol but is never referenced.
        if record.bound.is_some() && !used.contains(record.local_name.as_str()) {
            diagnostics.push(diagnostic(
                DiagCode::TYPL_007,
                Severity::Warning,
                record.file_id,
                record.range,
                format!("unused import `{}`", record.local_name),
            ));
        }

        // TYPL-007: an import that binds nothing in a loaded package. When
        // the name is used and nothing else answers it, the import draws
        // nothing, and the error, if there is one, is at the use.
        if let Some(reason) = &record.unbound
            && (!used.contains(&record.local_name)
                || locals.contains(&record.local_name)
                || std_names.contains(&record.local_name))
        {
            diagnostics.push(diagnostic(
                DiagCode::TYPL_007,
                Severity::Warning,
                record.file_id,
                record.range,
                format!("unused import `{}`: {reason}", record.local_name),
            ));
        }

        // Bind the winner. A local declaration shadows an import; among
        // colliding imports the first wins.
        if let Some(symbol) = &record.bound
            && first_for_name
            && !locals.contains(&record.local_name)
        {
            symbols.insert(record.local_name.clone(), symbol.clone());
        }

        first_target
            .entry(record.local_name.as_str())
            .or_insert(target);
    }
}

/// Emits TYPL-004 for every import of `pkg` that closes a cross-package cycle
/// (ADR-0002 §6): the imported package can reach `pkg` again through import
/// edges. A remote unit's package is a node of this walk like a member, so
/// a cycle across the boundary between the consumer and a remote unit is
/// reported on both sides.
fn detect_cycles(
    db: &dyn salsa::Database,
    ws: Workspace,
    pkg: Package,
    records: &[ImportRecord],
    diagnostics: &mut Vec<Diagnostic>,
) {
    for record in records {
        let Some(target) = record.target else {
            continue;
        };
        // Importing the package's own name is not a cross-package cycle.
        if target == pkg {
            continue;
        }
        if reaches(db, ws, target, pkg, &mut HashSet::new()) {
            diagnostics.push(diagnostic(
                DiagCode::TYPL_004,
                Severity::Error,
                record.file_id,
                record.range,
                format!(
                    "circular package import: `{}` and `{}` import each other",
                    pkg.name(db),
                    record.package_path
                ),
            ));
        }
    }
}

/// Whether `from` can reach `target` by following import edges.
fn reaches(
    db: &dyn salsa::Database,
    ws: Workspace,
    from: Package,
    target: Package,
    visited: &mut HashSet<Package>,
) -> bool {
    if !visited.insert(from) {
        return false;
    }
    for edge in member_edges(db, ws, from) {
        if edge == target || reaches(db, ws, edge, target, visited) {
            return true;
        }
    }
    false
}

/// The loaded packages `package` imports (its import edges), each resolved
/// as the import resolves ([`visible_package`]): a member or a package of a
/// remote unit the import's key pins. An unresolved import is not an edge.
fn member_edges(db: &dyn salsa::Database, ws: Workspace, package: Package) -> Vec<Package> {
    let mut edges = Vec::new();
    for file in package.files(db) {
        let source = source_file(db, *file);
        for import in source.imports() {
            if let ImportShape::Named { package_path, .. } = import_shape(&import)
                && let Some(member) = visible_package(db, ws, package, &package_path)
                && member != package
            {
                edges.push(member);
            }
        }
    }
    edges
}

/// Where a package reference resolves, following ADR-0002 §5 in order.
enum PackageSource {
    /// A workspace member (step 1).
    Member(Package),
    /// A key of the package's own or the workspace's `[imports]` (steps 2
    /// and 3): the URL, and the package of the remote unit loaded for that
    /// URL whose name is the path, when the unit holds one.
    Remote {
        url: String,
        package: Option<Package>,
    },
    Unknown,
}

/// Resolves `package_path` per ADR-0002 §5: workspace member (step 1) → the
/// referencing package's own `[imports]` (step 2) → the workspace `[imports]`
/// (step 3, for a workspace member only) → error (step 4).
fn resolve_source(
    db: &dyn salsa::Database,
    ws: Workspace,
    pkg: Package,
    package_path: &str,
) -> PackageSource {
    // Step 1 sees the packages of the referencing package's own unit: the
    // workspace members from a member, the packages loaded for the same URL
    // from a remote package. A remote package is in `ws.packages` so that
    // the checker and the cycle walk find it by name, but a member's import
    // reaches it only through the key that pins it, so a sibling's pin never
    // leaks.
    if let Some(member) = package_of(db, ws, package_path.to_string())
        && same_unit(db, member, pkg)
    {
        return PackageSource::Member(member);
    }
    // Step 3 applies to a workspace member only: a package of a remote unit
    // resolves through step 1 and its own `[imports]` (step 2), so that a
    // remote unit never uses a remote unit its own manifest does not
    // declare.
    let url = longest_import_prefix(pkg.imports(db), package_path).or_else(|| {
        matches!(pkg.origin(db), PackageOrigin::WorkspaceMember)
            .then(|| longest_import_prefix(ws.imports(db), package_path))
            .flatten()
    });
    match url {
        Some(url) => {
            let package = ws.packages(db).iter().copied().find(|candidate| {
                candidate.name(db) == package_path
                    && *candidate.origin(db) == PackageOrigin::Remote { url: url.clone() }
            });
            PackageSource::Remote { url, package }
        }
        None => PackageSource::Unknown,
    }
}

/// Whether `candidate` belongs to the unit `pkg` is a package of: a package
/// of a remote unit belongs to the unit loaded for its URL, every other
/// package to the workspace.
fn same_unit(db: &dyn salsa::Database, candidate: Package, pkg: Package) -> bool {
    match candidate.origin(db) {
        PackageOrigin::Remote { .. } => candidate.origin(db) == pkg.origin(db),
        _ => true,
    }
}

/// The loaded package `package_path` names from `pkg`, with the visibility
/// of an `import` ([`resolve_source`]): a package of `pkg`'s own unit, or
/// the package of the remote unit that a key of `pkg`'s own `[imports]`, or
/// of the workspace `[imports]` for a member, pins. `None` when the path
/// resolves nowhere or the pinned unit holds no such package. A qualified
/// reference, a doc link and the cycle walk share this one rule with the
/// import resolver, so a sibling member's pin is not visible through them
/// either.
pub(crate) fn visible_package(
    db: &dyn salsa::Database,
    ws: Workspace,
    pkg: Package,
    package_path: &str,
) -> Option<Package> {
    match resolve_source(db, ws, pkg, package_path) {
        PackageSource::Member(package)
        | PackageSource::Remote {
            package: Some(package),
            ..
        } => Some(package),
        PackageSource::Remote { package: None, .. } | PackageSource::Unknown => None,
    }
}

/// Why a loaded package named `package_path` is not visible from `pkg`:
/// the reason an `import` of that path draws, in the same words. `None`
/// when no loaded package carries the name, or when it is visible.
pub(crate) fn hidden_package_reason(
    db: &dyn salsa::Database,
    ws: Workspace,
    pkg: Package,
    package_path: &str,
) -> Option<String> {
    package_of(db, ws, package_path.to_string())?;
    match resolve_source(db, ws, pkg, package_path) {
        PackageSource::Member(_)
        | PackageSource::Remote {
            package: Some(_), ..
        } => None,
        PackageSource::Remote { url, package: None } => {
            Some(not_a_package_of_the_unit(package_path, &url))
        }
        PackageSource::Unknown => Some(not_a_member_and_not_pinned(package_path)),
    }
}

/// Whether the loader loaded the remote unit at `url`. For a unit that is not
/// loaded, the loader has reported why, and nothing is known about its
/// packages.
fn unit_is_loaded(db: &dyn salsa::Database, ws: Workspace, url: &str) -> bool {
    ws.loaded_remotes(db).contains(url)
}

/// ADR-0002 §5 step 4: the path names no member and no key pins it.
fn not_a_member_and_not_pinned(package_path: &str) -> String {
    format!("`{package_path}` is not a workspace member and not declared in `[imports]`")
}

/// A key pins the path, but the unit loaded for the key's URL holds no
/// package of that name.
fn not_a_package_of_the_unit(package_path: &str, url: &str) -> String {
    format!("`{package_path}` is not a package of the remote unit at `{url}`")
}

/// The URL of the longest `[imports]` alias that equals `package_path` or is a
/// dot-separated prefix of it (ADR-0002 §5, "any longer prefix that matches").
fn longest_import_prefix(map: &BTreeMap<String, String>, package_path: &str) -> Option<String> {
    map.iter()
        .filter(|(key, _)| {
            package_path == key.as_str()
                || package_path
                    .strip_prefix(key.as_str())
                    .is_some_and(|rest| rest.starts_with('.'))
        })
        .max_by_key(|(key, _)| key.len())
        .map(|(_, url)| url.clone())
}

/// The shape of an import as parsed.
enum ImportShape {
    /// A trailing `.` or `.*` — a wildcard (TYPL-003).
    Wildcard,
    /// A leading `.` or `..` — a relative import (TYPL-003).
    Relative,
    /// A well-formed `package.Symbol` reference.
    Named {
        package_path: String,
        symbol_name: String,
    },
    /// Otherwise unusable; the parser already reported the syntax error.
    Malformed,
}

/// Classifies an import by its path shape. Resolution reads the path from the
/// node text (not `QualifiedName::ident_token`), so keyword path segments
/// (`veh.integer`) resolve correctly.
fn import_shape(import: &Import) -> ImportShape {
    match import.qualified_name() {
        Some(qualified) => {
            // A dangling trailing `.` is the signature of `a.b.*` and `a.b.`
            // (the `*` recovers as a sibling error node).
            if last_significant_is_dot(&qualified) {
                return ImportShape::Wildcard;
            }
            let mut segments = qualified_segments(&qualified);
            if segments.len() < 2 {
                return ImportShape::Malformed;
            }
            let symbol_name = segments.pop().expect("length checked to be >= 2");
            ImportShape::Named {
                package_path: segments.join("."),
                symbol_name,
            }
        }
        None if import_has_relative_prefix(import) => ImportShape::Relative,
        None => ImportShape::Malformed,
    }
}

/// The dot-separated segments of a qualified name, by node text — keyword
/// segments (`integer`, `float`) are kept verbatim.
pub(crate) fn qualified_segments(qualified: &QualifiedName) -> Vec<String> {
    let mut segments = Vec::new();
    let mut current = String::new();
    for element in qualified.syntax().children_with_tokens() {
        let Some(token) = element.into_token() else {
            continue;
        };
        if token.kind().is_trivia() {
            continue;
        }
        if token.kind() == SyntaxKind::Dot {
            segments.push(std::mem::take(&mut current));
        } else {
            current.push_str(token.text());
        }
    }
    segments.push(current);
    segments
}

/// Whether the last non-trivia token of a qualified name is a `.` (a dangling
/// path, the mark of a wildcard import).
fn last_significant_is_dot(qualified: &QualifiedName) -> bool {
    qualified
        .syntax()
        .children_with_tokens()
        .filter_map(|element| element.into_token())
        .filter(|token| !token.kind().is_trivia())
        .last()
        .is_some_and(|token| token.kind() == SyntaxKind::Dot)
}

/// Whether the import's path recovered as a leading-`.`/`..` error node — a
/// relative import the grammar does not admit.
fn import_has_relative_prefix(import: &Import) -> bool {
    let mut sibling = import.syntax().next_sibling_or_token();
    while let Some(element) = sibling {
        match element {
            rowan::NodeOrToken::Token(token) if token.kind().is_trivia() => {
                sibling = token.next_sibling_or_token();
            }
            rowan::NodeOrToken::Node(node) if node.kind() == SyntaxKind::ErrorNode => {
                return node
                    .children_with_tokens()
                    .filter_map(|element| element.into_token())
                    .find(|token| !token.kind().is_trivia())
                    .is_some_and(|token| {
                        matches!(token.kind(), SyntaxKind::Dot | SyntaxKind::DotDot)
                    });
            }
            _ => return false,
        }
    }
    false
}

/// Every name referenced by a bare identifier in the package's bodies — the
/// single-segment type references, named-constant references, and the bare
/// identifiers of a contract clause. Qualified references (`pkg.Type`) do not
/// consume a bare import, so they are excluded.
fn collect_used_names(db: &dyn salsa::Database, files: &[InputFile]) -> HashSet<String> {
    let mut used = HashSet::new();
    for file in files {
        let source = source_file(db, *file);
        for node in source.syntax().descendants() {
            match node.kind() {
                // A named constant used as a bound, an init value, an
                // attribute value, or a `matches` pattern is an `Ident` inside a
                // `Literal`.
                //
                // A bare identifier inside a contract clause (`require` /
                // `ensure`, ridl §13) is a `PathExpr`: a referenced constant
                // (`MAX_FAN`) or the enum type at the head of a member access
                // (`GearPosition.PARK`). The `.member` identifiers of a
                // `MemberExpr` are tokens of that node rather than of a nested
                // `PathExpr`, so an enum member name never counts as a use of
                // an import.
                //
                // Both arms are deliberately coarse: they collect every bare
                // `Ident` in the node rather than resolving it, so a parameter
                // name, `result`, or a local declaration that happens to share
                // an import's local name marks that import used. The `Literal`
                // arm has always behaved this way and the `PathExpr` arm
                // inherits it. The cost is a missed TYPL-007 warning; the
                // alternative — resolving each reference before counting it —
                // needs the symbol table this function runs ahead of.
                SyntaxKind::Literal | SyntaxKind::PathExpr => {
                    for token in node.children_with_tokens().filter_map(|e| e.into_token()) {
                        if token.kind() == SyntaxKind::Ident {
                            used.insert(token.text().to_string());
                        }
                    }
                }
                SyntaxKind::QualifiedName => {
                    if node
                        .ancestors()
                        .any(|a| matches!(a.kind(), SyntaxKind::PackageDecl | SyntaxKind::Import))
                    {
                        continue;
                    }
                    let qualified = QualifiedName::cast(node).expect("kind checked");
                    let mut segments = qualified_segments(&qualified);
                    if segments.len() == 1
                        && let Some(name) = segments.pop()
                    {
                        used.insert(name);
                    }
                }
                _ => {}
            }
        }
    }
    used
}

/// Every declaration in `package`, first wins, as bare-name symbols. Used for
/// `ridl.std` and for looking up an imported symbol in its defining package;
/// duplicate diagnostics for `package` are raised when `package` is resolved
/// in its own right, not here. Language server completion reads it to offer
/// the declarations that a qualified reference binds.
pub fn declared_symbols(db: &dyn salsa::Database, package: Package) -> HashMap<String, Symbol> {
    let package_name = package.name(db).clone();
    let mut symbols: HashMap<String, Symbol> = HashMap::new();
    for file in package.files(db) {
        let source = source_file(db, *file);
        for declaration in declarations(&source) {
            let Some(name) = declaration.name() else {
                continue;
            };
            let range = declaration.name_range();
            symbols
                .entry(name.clone())
                .or_insert_with(|| declaration.symbol(name, &package_name, *file, range));
        }
    }
    symbols
}

/// A named top-level declaration — a typl definition, a ridl interface, or a
/// ridl service with a declared name. [`declarations`] yields them in source
/// order, so the first-wins tiebreak (ADR-0007 decision 6) holds across the
/// shapes.
pub(crate) enum Declaration {
    Definition(Definition),
    Interface(InterfaceDef),
    Service(ast::ServiceDef),
}

/// The declarations of a source file, in source order.
pub(crate) fn declarations(source: &SourceFile) -> impl Iterator<Item = Declaration> + use<> {
    source.syntax().children().filter_map(|node| {
        if let Some(definition) = Definition::cast(node.clone()) {
            return Some(Declaration::Definition(definition));
        }
        if let Some(interface) = InterfaceDef::cast(node.clone()) {
            return Some(Declaration::Interface(interface));
        }
        // A service written in the dotted or lowercase form binds nothing
        // (RIDL-142).
        ast::ServiceDef::cast(node)
            .filter(|service| service.declared_name().is_some())
            .map(Declaration::Service)
    })
}

impl Declaration {
    fn name(&self) -> Option<String> {
        match self {
            Self::Definition(definition) => declared_name(definition),
            Self::Interface(interface) => declared_name(interface),
            Self::Service(service) => Some(service.declared_name()?.text().to_string()),
        }
    }

    fn name_range(&self) -> TextRange {
        match self {
            Self::Definition(definition) => name_range(definition),
            Self::Interface(interface) => name_range(interface),
            Self::Service(service) => service
                .declared_name()
                .map(|token| token.text_range())
                .unwrap_or_default(),
        }
    }

    /// The [`Symbol`] this declaration binds.
    fn symbol(
        &self,
        name: String,
        package_name: &str,
        file: InputFile,
        range: TextRange,
    ) -> Symbol {
        let (kind, internal, is_error) = match self {
            Self::Definition(definition) => (
                kind_of(definition),
                definition.is_internal(),
                definition.is_error(),
            ),
            Self::Interface(interface) => (
                SymbolKind::Interface,
                interface.is_internal(),
                interface.is_error(),
            ),
            Self::Service(_) => (SymbolKind::Service, false, false),
        };
        Symbol {
            name,
            package: package_name.to_string(),
            kind,
            internal,
            is_error,
            file,
            range,
        }
    }
}

/// The parsed [`SourceFile`] of one input, through the memoized parse query.
pub(crate) fn source_file(db: &dyn salsa::Database, file: InputFile) -> SourceFile {
    let parse = parse_file(db, file);
    SourceFile::cast(parse.syntax()).expect("the parser roots every tree in a SourceFile")
}

/// The [`SymbolKind`] of a definition.
fn kind_of(definition: &Definition) -> SymbolKind {
    match definition {
        Definition::Type(_) => SymbolKind::Type,
        Definition::Const(_) => SymbolKind::Const,
        Definition::Struct(_) => SymbolKind::Struct,
        Definition::Enum(_) => SymbolKind::Enum,
        Definition::EnumSet(_) => SymbolKind::EnumSet,
        Definition::Union(_) => SymbolKind::Union,
    }
}

/// Builds a resolver [`Diagnostic`]; resolver diagnostics carry no secondary
/// labels or fix-its.
fn diagnostic(
    code: DiagCode,
    severity: Severity,
    file: FileId,
    range: TextRange,
    message: String,
) -> Diagnostic {
    Diagnostic {
        code,
        severity,
        message,
        primary: Span { file, range },
        labels: Vec::new(),
        fixits: Vec::new(),
    }
}

// ==========================================================================
// Doc links (typl §14, ADR-0026)
// ==========================================================================

/// The target of a doc link or an `@see` tag (typl §14, ADR-0026): a
/// declaration, and the member of it the last segment names when there is
/// one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkTarget {
    pub symbol: Symbol,
    /// A field, enum value, enumset bit, union arm or interaction of
    /// `symbol`.
    pub member: Option<String>,
}

impl LinkTarget {
    /// The canonical qualified name the IR stores: `pkg.Name`, or
    /// `pkg.Name.member`. Always qualified, also for a same-package target.
    pub fn canonical(&self) -> String {
        match &self.member {
            Some(member) => format!("{}.{}.{}", self.symbol.package, self.symbol.name, member),
            None => format!("{}.{}", self.symbol.package, self.symbol.name),
        }
    }
}

/// Why a doc link did not resolve (TYPL-401).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkError {
    /// No declaration of that name is reachable from the package.
    Unresolved,
    /// The declaration is `internal` in a package other than the link's own.
    NotVisible,
    /// The declaration exists but has no member of the last segment's name.
    NoSuchMember,
}

impl LinkError {
    /// The TYPL-401 message for a `what` ("doc link" or "`@see` target")
    /// written as `written`.
    pub fn message(self, what: &str, written: &str) -> String {
        match self {
            Self::Unresolved => format!("{what} `{written}` does not resolve to a declaration"),
            Self::NotVisible => {
                format!("{what} `{written}` names an `internal` declaration of another package")
            }
            Self::NoSuchMember => {
                let (declaration, member) = written.rsplit_once('.').unwrap_or((written, ""));
                format!("{what} `{written}`: `{declaration}` has no member `{member}`")
            }
        }
    }
}

/// Resolves the dotted `segments` of a doc link or an `@see` tag written in
/// `pkg`, whose resolved view is `resolution` (typl §14, ADR-0026).
///
/// The segments are read as a type reference reads them first: a single
/// segment is a bare name in the package's view (local, then imported — an
/// alias is followed to its declaration — then `ridl.std`); more segments are
/// a package path and a declaration name, where the path may name the
/// package itself, `ridl.std` or any workspace member, imported or not. When
/// that reading fails, the last segment is read as a member — a field, enum
/// value, enumset bit, union arm or interaction — of the declaration the
/// segments before it name. A declaration that is `internal` in another
/// package is [`LinkError::NotVisible`].
///
/// The language server calls this for navigation, rename and completion; the
/// checker calls it for every link candidate and raises TYPL-401 for an
/// error. The parameters are those of [`resolve_package`], plus the
/// resolution it already holds.
pub fn resolve_doc_link(
    db: &dyn salsa::Database,
    ws: Workspace,
    std: Package,
    pkg: Package,
    resolution: &Resolution,
    segments: &[String],
) -> Result<LinkTarget, LinkError> {
    let (name, path) = segments.split_last().ok_or(LinkError::Unresolved)?;
    let whole = resolve_declaration(db, ws, std, pkg, resolution, path, name);
    if let Ok(symbol) = whole {
        return Ok(LinkTarget {
            symbol,
            member: None,
        });
    }
    let with_member =
        path.split_last()
            .ok_or(LinkError::Unresolved)
            .and_then(|(declaration, path)| {
                let symbol = resolve_declaration(db, ws, std, pkg, resolution, path, declaration)?;
                if doc_link_members(db, ws, std, pkg, &symbol).contains(name) {
                    Ok(LinkTarget {
                        symbol,
                        member: Some(name.clone()),
                    })
                } else {
                    Err(LinkError::NoSuchMember)
                }
            });
    match (whole, with_member) {
        (_, Ok(target)) => Ok(target),
        // A whole-path reading that found the declaration but could not
        // follow it is the more specific report.
        (Err(LinkError::NotVisible), _) => Err(LinkError::NotVisible),
        (_, Err(error)) => Err(error),
    }
}

/// A declaration named `name` in the package `path` names, or in `pkg`'s own
/// view when `path` is empty.
fn resolve_declaration(
    db: &dyn salsa::Database,
    ws: Workspace,
    std: Package,
    pkg: Package,
    resolution: &Resolution,
    path: &[String],
    name: &str,
) -> Result<Symbol, LinkError> {
    if path.is_empty() {
        // The package's view already leaves out the `internal` declarations
        // of other packages.
        return resolution
            .symbols
            .get(name)
            .cloned()
            .ok_or(LinkError::Unresolved);
    }
    let target = package_named(db, ws, std, pkg, &path.join(".")).ok_or(LinkError::Unresolved)?;
    let symbol = declared_symbols(db, target)
        .remove(name)
        .ok_or(LinkError::Unresolved)?;
    if symbol.internal && target != pkg {
        return Err(LinkError::NotVisible);
    }
    Ok(symbol)
}

/// The package `name` names from `pkg`: `pkg` itself, the embedded
/// `ridl.std`, or the loaded package visible from `pkg` under that name
/// ([`visible_package`]) — a workspace member (ADR-0002 §5 step 1) or a
/// package of the remote unit a key of `pkg`'s view pins. A qualified type
/// reference and a doc link both find a package through this.
pub(crate) fn package_named(
    db: &dyn salsa::Database,
    ws: Workspace,
    std: Package,
    pkg: Package,
    name: &str,
) -> Option<Package> {
    if name == pkg.name(db) {
        Some(pkg)
    } else if name == std.name(db) {
        Some(std)
    } else {
        visible_package(db, ws, pkg, name)
    }
}

/// The member names a doc link may name on `symbol`'s declaration (typl §14,
/// ADR-0026): a struct's fields, an enum's values, an enumset's bits — the
/// backing enum's values for a derived enumset — a union's arms, and an
/// interface's interactions. A `reserved` tombstone is not a member; a
/// `type` and a `const` have none. Read from the syntax tree, which the
/// checker has not finished lowering when it resolves a same-package link.
pub fn doc_link_members(
    db: &dyn salsa::Database,
    ws: Workspace,
    std: Package,
    pkg: Package,
    symbol: &Symbol,
) -> Vec<String> {
    let source = source_file(db, symbol.file);
    let Some(declaration) =
        declarations(&source).find(|declaration| declaration.name_range() == symbol.range)
    else {
        return Vec::new();
    };
    let names = |nodes: &mut dyn Iterator<Item = Option<String>>| nodes.flatten().collect();
    match declaration {
        Declaration::Interface(def) => names(&mut def.members().map(|member| match member {
            ast::InterfaceMember::Reserved(_) => None,
            _ => declared_name(&member),
        })),
        Declaration::Service(def) => service_members(db, ws, std, pkg, symbol, &def),
        Declaration::Definition(Definition::Struct(def)) => {
            names(&mut def.members().map(|member| match member {
                ast::StructMember::Field(field) => name_text(field.name()),
                ast::StructMember::Reserved(_) => None,
            }))
        }
        Declaration::Definition(Definition::Enum(def)) => {
            names(&mut def.values().map(|value| name_text(value.name())))
        }
        Declaration::Definition(Definition::Union(def)) => {
            names(&mut def.arms().map(|arm| name_text(arm.name())))
        }
        Declaration::Definition(Definition::EnumSet(def)) => match def.backing_ref() {
            None => names(&mut def.bits().map(|bit| name_text(bit.name()))),
            // The derived form (typl §9.2) copies the backing enum's values.
            // The reference is resolved in the declaring package's view.
            Some(backing) => backing_enum_values(db, ws, std, pkg, symbol, &backing),
        },
        Declaration::Definition(Definition::Type(_) | Definition::Const(_)) => Vec::new(),
    }
}

/// The member names of a service (ADR-0015 decision 16, flat addressing): the
/// interactions of its inline shape, or the interactions of every interface of
/// its list, each interface resolved in the declaring package's view. A
/// `reserved` tombstone is not a member.
fn service_members(
    db: &dyn salsa::Database,
    ws: Workspace,
    std: Package,
    pkg: Package,
    service: &Symbol,
    def: &ast::ServiceDef,
) -> Vec<String> {
    let inline: Vec<String> = def
        .inline_members()
        .filter_map(|member| match member {
            ast::InterfaceMember::Reserved(_) => None,
            _ => declared_name(&member),
        })
        .collect();
    if !inline.is_empty() {
        return inline;
    }
    let Some(declaring) = package_named(db, ws, std, pkg, &service.package) else {
        return Vec::new();
    };
    let resolution = resolve_package(db, ws, declaring, std);
    let mut members = Vec::new();
    for shape in def.shapes() {
        let Some(qualified) = shape.qualified_name() else {
            continue;
        };
        let segments = qualified_segments(&qualified);
        let Some((name, path)) = segments.split_last() else {
            continue;
        };
        if let Ok(symbol) = resolve_declaration(db, ws, std, declaring, &resolution, path, name)
            && symbol.kind == SymbolKind::Interface
        {
            members.extend(doc_link_members(db, ws, std, declaring, &symbol));
        }
    }
    members
}

/// The text of a member's `Name` node, or `None` on a malformed tree.
fn name_text(name: Option<ast::Name>) -> Option<String> {
    Some(name?.ident_token()?.text().to_string())
}

/// The values of the enum `backing` names from the package that declares
/// `enumset` (a derived enumset, typl §9.2), or none when the reference does
/// not resolve to an enum — that is the declaring package's own TYPL error.
fn backing_enum_values(
    db: &dyn salsa::Database,
    ws: Workspace,
    std: Package,
    pkg: Package,
    enumset: &Symbol,
    backing: &ast::PathType,
) -> Vec<String> {
    let Some(declaring) = package_named(db, ws, std, pkg, &enumset.package) else {
        return Vec::new();
    };
    let Some(qualified) = backing.qualified_name() else {
        return Vec::new();
    };
    let segments = qualified_segments(&qualified);
    let Some((name, path)) = segments.split_last() else {
        return Vec::new();
    };
    let resolution = resolve_package(db, ws, declaring, std);
    match resolve_declaration(db, ws, std, declaring, &resolution, path, name) {
        Ok(symbol) if symbol.kind == SymbolKind::Enum => {
            doc_link_members(db, ws, std, declaring, &symbol)
        }
        _ => Vec::new(),
    }
}

/// The IR doc links of one carrier, and the candidates that did not resolve.
pub(crate) struct DocLinks {
    /// The resolved link candidates of the body, in source order.
    pub links: Vec<v2::DocLink>,
    /// The resolved `@see` targets, in source order.
    pub see: Vec<v2::DocLink>,
    /// Each candidate that did not resolve, as the span of the whole
    /// construct and the TYPL-401 message, in source order.
    pub broken: Vec<(TextRange, String)>,
}

/// Resolves every link candidate and every `@see` target of `info`, read in
/// `pkg` (typl §14, ADR-0026): a resolved one becomes the IR `DocLink` with
/// its byte range in the doc, and each error is reported in `broken` for
/// the caller to raise as TYPL-401. A link that did not resolve is not
/// stored.
pub(crate) fn resolve_doc_info(
    db: &dyn salsa::Database,
    ws: Workspace,
    std: Package,
    pkg: Package,
    resolution: &Resolution,
    info: &DocInfo,
) -> DocLinks {
    let mut out = DocLinks {
        links: Vec::new(),
        see: Vec::new(),
        broken: Vec::new(),
    };
    for (candidates, what, stored) in [
        (&info.links, "doc link", &mut out.links),
        (&info.see, "`@see` target", &mut out.see),
    ] {
        for candidate in candidates {
            match resolve_doc_link(db, ws, std, pkg, resolution, &candidate.segments) {
                Ok(target) => stored.push(v2::DocLink {
                    text: candidate.text.clone(),
                    offset: candidate.doc_range.start as u32,
                    len: candidate.doc_range.len() as u32,
                    target: target.canonical(),
                }),
                Err(error) => out.broken.push((
                    candidate.source,
                    error.message(what, &candidate.segments.join(".")),
                )),
            }
        }
    }
    out
}

// --- shared AST helpers (also used by the package checker) ----------------

/// The declared name of a definition, or `None` on a malformed tree.
pub(crate) fn declared_name(definition: &impl HasName) -> Option<String> {
    Some(definition.name()?.ident_token()?.text().to_string())
}

/// The source range of a definition's declared name, or an empty range on a
/// malformed tree (unreachable for a definition whose [`declared_name`] is
/// present).
pub(crate) fn name_range(definition: &impl HasName) -> TextRange {
    definition
        .name()
        .map(|name| name.syntax().text_range())
        .unwrap_or_default()
}

/// The concatenation of every non-trivia token in `node`'s subtree — the
/// node's text with whitespace and comments removed.
pub(crate) fn significant_text(node: &SyntaxNode) -> String {
    node.descendants_with_tokens()
        .filter_map(|element| element.into_token())
        .filter(|token| !token.kind().is_trivia())
        .map(|token| token.text().to_string())
        .collect()
}

#[cfg(test)]
mod package_tests {
    use super::*;
    use ridl_core::TimingDefaults;
    use ridl_core::db::RidlDatabase;
    use ridl_core::std_lib::std_package;
    use salsa::Setter;

    /// Interns one source file.
    fn input(db: &RidlDatabase, path: &str, text: &str) -> InputFile {
        InputFile::new(db, path.to_string(), text.to_string())
    }

    /// A single-file workspace-member package with no `[imports]`.
    fn package(db: &RidlDatabase, name: &str, text: &str) -> Package {
        Package::new(
            db,
            name.to_string(),
            name.to_string(),
            vec![input(db, &format!("{name}.typl"), text)],
            PackageOrigin::WorkspaceMember,
            BTreeMap::new(),
            TimingDefaults::default(),
            None,
        )
    }

    /// A single-file package carrying its own `[imports]` map.
    fn package_with_imports(
        db: &RidlDatabase,
        name: &str,
        text: &str,
        imports: &[(&str, &str)],
    ) -> Package {
        Package::new(
            db,
            name.to_string(),
            name.to_string(),
            vec![input(db, &format!("{name}.typl"), text)],
            PackageOrigin::WorkspaceMember,
            imports
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            TimingDefaults::default(),
            None,
        )
    }

    fn imports_map(imports: &[(&str, &str)]) -> BTreeMap<String, String> {
        imports
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    /// Records `urls` as the remote units `ws` holds, as the loader does.
    fn set_loaded(db: &mut RidlDatabase, ws: Workspace, urls: &[&str]) {
        ws.set_loaded_remotes(db)
            .to(urls.iter().map(|url| url.to_string()).collect());
    }

    /// The diagnostic codes of a resolution, in order.
    fn codes(resolution: &Resolution) -> Vec<&str> {
        resolution
            .diagnostics
            .iter()
            .map(|diagnostic| diagnostic.code.as_str())
            .collect()
    }

    #[test]
    fn resolution_order_prefers_member_then_package_then_workspace_imports() {
        // ADR-0002 §5, mutation-checked: `app` imports `veh.common.Speed`, and
        // `veh.common` is simultaneously a workspace member, aliased in `app`'s
        // own `[imports]`, and aliased in the workspace `[imports]`.
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);

        let app = package_with_imports(
            &db,
            "app",
            "package app\nimport veh.common.Speed\nstruct S { p: Speed }\n",
            &[("veh.common", "https://registry.example.com/pkg@v1")],
        );
        let veh = package(&db, "veh.common", "package veh.common\ntype Speed: km/h\n");
        let ws = Workspace::new(
            &db,
            vec![app, veh],
            imports_map(&[("veh.common", "https://registry.example.com/ws@v1")]),
        );

        // Step 1: the workspace member wins — `Speed` binds to the real
        // declaration, and no remote unit is consulted.
        let member_first = resolve_package(&db, ws, app, std);
        assert!(
            codes(&member_first).is_empty(),
            "member resolution is clean, got: {:?}",
            member_first.diagnostics,
        );
        assert_eq!(
            member_first
                .symbols
                .get("Speed")
                .map(|s| s.package.as_str()),
            Some("veh.common"),
            "the member declaration is the binding",
        );

        // Step 2: drop the member — `app`'s own `[imports]` alias wins. Each
        // loaded unit holds no `veh.common`, so the import binds nothing and
        // the error names the URL the step resolved.
        let pinned = remote_package(
            &db,
            "veh.other",
            "https://registry.example.com/pkg@v1",
            "package veh.other\n",
        );
        let workspace_pinned = remote_package(
            &db,
            "veh.other",
            "https://registry.example.com/ws@v1",
            "package veh.other\n",
        );
        ws.set_packages(&mut db)
            .to(vec![app, pinned, workspace_pinned]);
        set_loaded(
            &mut db,
            ws,
            &[
                "https://registry.example.com/pkg@v1",
                "https://registry.example.com/ws@v1",
            ],
        );
        let package_import = resolve_package(&db, ws, app, std);
        assert!(
            !package_import.symbols.contains_key("Speed"),
            "the unit holds no such package",
        );
        assert!(
            package_import
                .diagnostics
                .iter()
                .any(|d| d.message.contains("registry.example.com/pkg@v1")),
            "the package `[imports]` URL is the resolved source, got: {:?}",
            package_import.diagnostics,
        );

        // Step 3: drop the package alias — the workspace `[imports]` wins.
        app.set_imports(&mut db).to(BTreeMap::new());
        let workspace_import = resolve_package(&db, ws, app, std);
        assert!(
            workspace_import
                .diagnostics
                .iter()
                .any(|d| d.message.contains("registry.example.com/ws@v1")),
            "the workspace `[imports]` URL is the resolved source, got: {:?}",
            workspace_import.diagnostics,
        );
    }

    #[test]
    fn duplicate_declaration_is_typl_009_on_the_later_and_the_first_wins() {
        // Task 13 asserts the lowered IR carries exactly the first declaration.
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let text = "package app\ntype Speed: km/h\ntype Speed: m/s\n";
        let app = package(&db, "app", text);
        let ws = Workspace::new(&db, vec![app], BTreeMap::new());

        let resolution = resolve_package(&db, ws, app, std);
        assert_eq!(codes(&resolution), vec!["TYPL-009"]);

        let first = text.find("Speed").expect("first Speed") as u32;
        let second =
            (first as usize + 1 + text[first as usize + 1..].find("Speed").unwrap()) as u32;
        assert_eq!(
            u32::from(resolution.symbols["Speed"].range.start()),
            first,
            "the first declaration wins the binding",
        );
        assert_eq!(
            u32::from(resolution.diagnostics[0].primary.range.start()),
            second,
            "the later declaration is the one flagged",
        );
    }

    #[test]
    fn wildcard_import_is_typl_003() {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let app = package(&db, "app", "package app\nimport veh.common.*\n");
        let ws = Workspace::new(&db, vec![app], BTreeMap::new());

        let resolution = resolve_package(&db, ws, app, std);
        assert_eq!(codes(&resolution), vec!["TYPL-003"]);
        assert_eq!(resolution.diagnostics[0].severity, Severity::Error);
    }

    #[test]
    fn relative_import_is_typl_003() {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let app = package(&db, "app", "package app\nimport .common.Speed\n");
        let ws = Workspace::new(&db, vec![app], BTreeMap::new());

        let resolution = resolve_package(&db, ws, app, std);
        assert_eq!(codes(&resolution), vec!["TYPL-003"]);
    }

    #[test]
    fn cross_package_cycle_is_typl_004() {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let a = package(&db, "a", "package a\nimport b.T\nstruct S { x: T }\n");
        let b = package(&db, "b", "package b\nimport a.S\nstruct T { y: S }\n");
        let ws = Workspace::new(&db, vec![a, b], BTreeMap::new());

        let resolution = resolve_package(&db, ws, a, std);
        assert_eq!(codes(&resolution), vec!["TYPL-004"]);
        assert!(
            resolution.diagnostics[0].message.contains('a')
                && resolution.diagnostics[0].message.contains('b'),
            "the message names both packages in the cycle",
        );
    }

    #[test]
    fn conflicting_imports_without_alias_is_typl_006() {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let a = package(
            &db,
            "a",
            "package a\nimport x.Speed\nimport y.Speed\nstruct S { p: Speed }\n",
        );
        let x = package(&db, "x", "package x\ntype Speed: km/h\n");
        let y = package(&db, "y", "package y\ntype Speed: m/s\n");
        let ws = Workspace::new(&db, vec![a, x, y], BTreeMap::new());

        let resolution = resolve_package(&db, ws, a, std);
        assert_eq!(codes(&resolution), vec!["TYPL-006"]);
        // The first import keeps the name.
        assert_eq!(
            resolution.symbols["Speed"].package.as_str(),
            "x",
            "first import wins the binding",
        );
    }

    #[test]
    fn unused_import_is_typl_007() {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let a = package(&db, "a", "package a\nimport x.Speed\n");
        let x = package(&db, "x", "package x\ntype Speed: km/h\n");
        let ws = Workspace::new(&db, vec![a, x], BTreeMap::new());

        let resolution = resolve_package(&db, ws, a, std);
        assert_eq!(codes(&resolution), vec!["TYPL-007"]);
        assert_eq!(resolution.diagnostics[0].severity, Severity::Warning);
    }

    /// Resolves `app`, holding `source`, beside a package `x` holding `x`.
    fn resolve_against(source: &str, x: &str) -> Resolution {
        resolve_against_file(source, "x.typl", x)
    }

    fn resolve_against_file(source: &str, path: &str, x: &str) -> Resolution {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let app = package(&db, "app", source);
        let x = Package::new(
            &db,
            "x".to_string(),
            "x".to_string(),
            vec![input(&db, path, x)],
            PackageOrigin::WorkspaceMember,
            BTreeMap::new(),
            TimingDefaults::default(),
            None,
        );
        let ws = Workspace::new(&db, vec![app, x], BTreeMap::new());
        resolve_package(&db, ws, app, std)
    }

    fn messages(resolution: &Resolution) -> Vec<(&str, &str)> {
        resolution
            .diagnostics
            .iter()
            .map(|d| (d.code.as_str(), d.message.as_str()))
            .collect()
    }

    #[test]
    fn an_unused_import_of_a_missing_declaration_is_typl_007() {
        let resolution = resolve_against("package app\nimport x.Nope\n", "package x\n");
        assert_eq!(
            messages(&resolution),
            vec![(
                "TYPL-007",
                "unused import `Nope`: package `x` has no declaration `Nope`"
            )]
        );
        assert_eq!(resolution.diagnostics[0].severity, Severity::Warning);
    }

    #[test]
    fn an_unused_import_of_an_internal_declaration_is_typl_007() {
        let resolution = resolve_against(
            "package app\nimport x.Speed\n",
            "package x\ninternal type Speed: km/h\n",
        );
        assert_eq!(
            messages(&resolution),
            vec![(
                "TYPL-007",
                "unused import `Speed`: `x.Speed` is declared `internal`"
            )]
        );
    }

    /// A used name draws TYPL-011 at its use, from the checker, and no
    /// second line at the import.
    #[test]
    fn a_used_import_of_a_missing_declaration_draws_nothing_at_the_import() {
        let resolution = resolve_against(
            "package app\nimport x.Nope\nstruct S { p: Nope }\n",
            "package x\n",
        );
        assert_eq!(messages(&resolution), vec![]);
    }

    /// The name is used, but a local declaration or `ridl.std` answers it, so
    /// the import is unused and no TYPL-011 follows.
    #[test]
    fn a_missing_import_whose_name_something_else_answers_is_typl_007() {
        for source in [
            "package app\nimport x.Nope\ntype Nope: m\nstruct S { p: Nope }\n",
            "package app\nimport x.Timestamp\nstruct S { p: Timestamp }\n",
        ] {
            let resolution = resolve_against(source, "package x\n");
            assert_eq!(
                resolution
                    .diagnostics
                    .iter()
                    .map(|d| d.code.as_str())
                    .collect::<Vec<_>>(),
                vec!["TYPL-007"],
                "{source}"
            );
        }
    }

    /// A package's own `internal` declaration is visible to it, and an
    /// `.rsdl` declaration is not a symbol of the resolver but is a
    /// declaration: neither is reported as missing.
    #[test]
    fn an_import_of_an_existing_declaration_is_not_reported_as_missing() {
        for (source, x) in [
            (
                "package app\nimport app.Hid\ninternal type Hid: m\nstruct S { p: Hid }\n",
                "package x\n",
            ),
            (
                "package app\nimport x.Unit\n",
                "package x\ncomponent Unit {}\n",
            ),
            ("package app\nimport x.Car\n", "package x\nsystem Car {}\n"),
            (
                "package app\nimport x.Zone\n",
                "package x\ndistribution Zone {}\n",
            ),
            (
                "package app\nimport x.Bench\n",
                "package x\ndeployment Bench for Car {}\n",
            ),
        ] {
            let resolution = resolve_against_file(source, "x.rsdl", x);
            assert_eq!(messages(&resolution), vec![], "{source}{x}");
        }
    }

    /// An `.rsdl` declaration answers its own name only.
    #[test]
    fn a_name_an_rsdl_package_does_not_declare_is_still_missing() {
        let resolution = resolve_against_file(
            "package app\nimport x.Nope\n",
            "x.rsdl",
            "package x\ncomponent Unit {}\n",
        );
        assert_eq!(
            messages(&resolution),
            vec![(
                "TYPL-007",
                "unused import `Nope`: package `x` has no declaration `Nope`"
            )]
        );
    }

    #[test]
    fn alias_without_collision_is_typl_008() {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let a = package(
            &db,
            "a",
            "package a\nimport x.Speed as VehSpeed\nstruct S { p: VehSpeed }\n",
        );
        let x = package(&db, "x", "package x\ntype Speed: km/h\n");
        let ws = Workspace::new(&db, vec![a, x], BTreeMap::new());

        let resolution = resolve_package(&db, ws, a, std);
        assert_eq!(codes(&resolution), vec!["TYPL-008"]);
        assert_eq!(resolution.diagnostics[0].severity, Severity::Warning);
    }

    #[test]
    fn needed_alias_resolves_a_collision_without_diagnostics() {
        // `x.Speed` unaliased plus `y.Speed as MarineSpeed` — the alias is
        // required, so neither TYPL-006 nor TYPL-008 fires.
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let a = package(
            &db,
            "a",
            "package a\nimport x.Speed\nimport y.Speed as MarineSpeed\nstruct S { p: Speed, q: MarineSpeed }\n",
        );
        let x = package(&db, "x", "package x\ntype Speed: km/h\n");
        let y = package(&db, "y", "package y\ntype Speed: m/s\n");
        let ws = Workspace::new(&db, vec![a, x, y], BTreeMap::new());

        let resolution = resolve_package(&db, ws, a, std);
        assert!(
            codes(&resolution).is_empty(),
            "the alias is needed, so no diagnostic, got: {:?}",
            resolution.diagnostics,
        );
    }

    #[test]
    fn qualified_reference_resolves_without_an_import() {
        // typl §3.2: a fully-qualified reference needs no import statement, so
        // the resolver raises nothing for it.
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let a = package(&db, "a", "package a\nstruct S { p: veh.common.Speed }\n");
        let veh = package(&db, "veh.common", "package veh.common\ntype Speed: km/h\n");
        let ws = Workspace::new(&db, vec![a, veh], BTreeMap::new());

        let resolution = resolve_package(&db, ws, a, std);
        assert!(
            resolution.diagnostics.is_empty(),
            "a qualified reference needs no import, got: {:?}",
            resolution.diagnostics,
        );
    }

    #[test]
    fn ridl_std_names_are_implicitly_available() {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let app = package(&db, "app", "package app\n");
        let ws = Workspace::new(&db, vec![app], BTreeMap::new());

        let resolution = resolve_package(&db, ws, app, std);
        let timestamp = resolution
            .symbols
            .get("Timestamp")
            .expect("ridl.std exposes `Timestamp`");
        assert_eq!(timestamp.kind, SymbolKind::Type);
        assert_eq!(timestamp.package.as_str(), "ridl.std");
        assert!(resolution.diagnostics.is_empty());
    }

    /// A single-file workspace-member package whose one file is `.ridl`.
    fn ridl_package(db: &RidlDatabase, name: &str, text: &str) -> Package {
        Package::new(
            db,
            name.to_string(),
            name.to_string(),
            vec![input(db, &format!("{name}.ridl"), text)],
            PackageOrigin::WorkspaceMember,
            BTreeMap::new(),
            TimingDefaults::default(),
            None,
        )
    }

    #[test]
    fn interface_names_enter_the_symbol_table() {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let app = ridl_package(&db, "app", "package app\ninterface Cruise { }\n");
        let ws = Workspace::new(&db, vec![app], BTreeMap::new());

        let resolution = resolve_package(&db, ws, app, std);
        let symbol = resolution.symbols.get("Cruise").expect("`Cruise` binds");
        assert_eq!(symbol.kind, SymbolKind::Interface);
        assert!(resolution.diagnostics.is_empty());
    }

    #[test]
    fn interface_duplicating_a_type_is_typl_009_and_the_type_wins() {
        // A duplicate against any declaration kind is TYPL-009, first wins
        // (ADR-0007 decision 6, unchanged for interactions).
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let app = ridl_package(
            &db,
            "app",
            "package app\ntype Cruise: m\ninterface Cruise { }\n",
        );
        let ws = Workspace::new(&db, vec![app], BTreeMap::new());

        let resolution = resolve_package(&db, ws, app, std);
        assert_eq!(codes(&resolution), vec!["TYPL-009"]);
        assert_eq!(
            resolution.symbols["Cruise"].kind,
            SymbolKind::Type,
            "the first declaration wins the binding",
        );
    }

    #[test]
    fn type_duplicating_an_interface_is_typl_009_and_the_interface_wins() {
        // The mirror order: first-wins must follow source order across the
        // two declaration shapes, not process one shape before the other.
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let app = ridl_package(
            &db,
            "app",
            "package app\ninterface Cruise { }\ntype Cruise: m\n",
        );
        let ws = Workspace::new(&db, vec![app], BTreeMap::new());

        let resolution = resolve_package(&db, ws, app, std);
        assert_eq!(codes(&resolution), vec!["TYPL-009"]);
        assert_eq!(
            resolution.symbols["Cruise"].kind,
            SymbolKind::Interface,
            "the first declaration wins the binding",
        );
    }

    #[test]
    fn a_local_declaration_shadows_a_ridl_std_name() {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        // `Timestamp` is a `ridl.std` type; a local `type Timestamp` shadows it.
        let app = package(&db, "app", "package app\ntype Timestamp: s\n");
        let ws = Workspace::new(&db, vec![app], BTreeMap::new());

        let resolution = resolve_package(&db, ws, app, std);
        assert_eq!(
            resolution.symbols["Timestamp"].package.as_str(),
            "app",
            "the local declaration wins over the implicit `ridl.std` name",
        );
    }

    /// A multi-file workspace-member package, files named `<name>0.typl`,
    /// `<name>1.typl`, … in the order given.
    fn multi_file_package(db: &RidlDatabase, name: &str, texts: &[&str]) -> Package {
        Package::new(
            db,
            name.to_string(),
            name.to_string(),
            texts
                .iter()
                .enumerate()
                .map(|(index, text)| input(db, &format!("{name}{index}.typl"), text))
                .collect(),
            PackageOrigin::WorkspaceMember,
            BTreeMap::new(),
            TimingDefaults::default(),
            None,
        )
    }

    #[test]
    fn an_identical_repeated_import_is_not_a_collision() {
        // TYPL-006 counted local-name collisions without comparing the target,
        // so two identical import lines collided with each other. Nothing
        // conflicts: both bind `x.Speed` to `Speed`, and the fix-it TYPL-006
        // carries ("alias one of the colliding imports") only trades the error
        // for TYPL-007 or forks one symbol into two local names.
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let a = package(
            &db,
            "a",
            "package a\nimport x.Speed\nimport x.Speed\nstruct S { p: Speed }\n",
        );
        let x = package(&db, "x", "package x\ntype Speed: km/h\n");
        let ws = Workspace::new(&db, vec![a, x], BTreeMap::new());

        let resolution = resolve_package(&db, ws, a, std);
        assert!(
            codes(&resolution).is_empty(),
            "an identical repeat binds what is already bound, got: {:?}",
            resolution.diagnostics,
        );
        assert_eq!(resolution.symbols["Speed"].package.as_str(), "x");
    }

    #[test]
    fn an_identical_import_repeated_across_files_of_a_package_is_not_a_collision() {
        // Imports bind at package scope and files within a package are purely
        // organisational (ADR-0002 §1), so writing each file's imports at its
        // own head is ordinary practice, not a conflict.
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let a = multi_file_package(
            &db,
            "a",
            &[
                "package a\nimport x.Speed\nstruct S { p: Speed }\n",
                "package a\nimport x.Speed\nstruct T { q: Speed }\n",
            ],
        );
        let x = package(&db, "x", "package x\ntype Speed: km/h\n");
        let ws = Workspace::new(&db, vec![a, x], BTreeMap::new());

        let resolution = resolve_package(&db, ws, a, std);
        assert!(
            codes(&resolution).is_empty(),
            "per-file imports of one package must not collide, got: {:?}",
            resolution.diagnostics,
        );
    }

    #[test]
    fn a_repeated_import_under_one_alias_is_not_a_collision() {
        // The same target reached under the same alias twice is still one
        // binding — the local name and the target both match — so no TYPL-006.
        //
        // TYPL-008 *does* fire, once per line: nothing else brings `Speed` in,
        // so the alias resolves no collision. Asserting the exact code list
        // rather than emptiness is the point. `base_name_counts` used to count
        // import lines, so the repeat made the base name look shared and
        // suppressed the warning; the suppression was invisible while the
        // repeat was still a TYPL-006 error, and asserting emptiness here
        // would have pinned it as correct.
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let a = package(
            &db,
            "a",
            "package a\nimport x.Speed as VehSpeed\nimport x.Speed as VehSpeed\nstruct S { p: VehSpeed }\n",
        );
        let x = package(&db, "x", "package x\ntype Speed: km/h\n");
        let ws = Workspace::new(&db, vec![a, x], BTreeMap::new());

        let resolution = resolve_package(&db, ws, a, std);
        assert_eq!(
            codes(&resolution),
            vec!["TYPL-008", "TYPL-008"],
            "no collision, but neither alias is needed; got: {:?}",
            resolution.diagnostics,
        );
    }

    #[test]
    fn a_repeated_aliased_import_still_draws_the_needless_alias_warning() {
        // The regression guard for the TYPL-008 half, stated on its own. One
        // `import x.Speed as VehSpeed` draws TYPL-008; repeating the identical
        // line must not make the alias look necessary. Before the fix the pair
        // produced literally no diagnostic at all — TYPL-006 correctly silent
        // and TYPL-008 wrongly suppressed.
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let x = package(&db, "x", "package x\ntype Speed: km/h\n");

        let once = package(
            &db,
            "a",
            "package a\nimport x.Speed as VehSpeed\nstruct S { p: VehSpeed }\n",
        );
        let ws_once = Workspace::new(&db, vec![once, x], BTreeMap::new());
        assert_eq!(
            codes(&resolve_package(&db, ws_once, once, std)),
            ["TYPL-008"]
        );

        let twice = package(
            &db,
            "b",
            "package b\nimport x.Speed as VehSpeed\nimport x.Speed as VehSpeed\nstruct S { p: VehSpeed }\n",
        );
        let ws_twice = Workspace::new(&db, vec![twice, x], BTreeMap::new());
        let repeated = resolve_package(&db, ws_twice, twice, std);
        assert!(
            codes(&repeated).contains(&"TYPL-008"),
            "repeating an import must not make its alias look needed, got: {:?}",
            repeated.diagnostics,
        );
    }

    #[test]
    fn an_alias_over_two_different_targets_is_still_needed() {
        // The other direction, which the target-counting must preserve: when a
        // second package genuinely exports the same base name, the alias does
        // resolve a collision and TYPL-008 must stay silent. This is what
        // stops the fix above from becoming an over-report.
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let a = package(
            &db,
            "a",
            "package a\nimport x.Speed\nimport y.Speed as MarineSpeed\nimport y.Speed as MarineSpeed\nstruct S { p: Speed, q: MarineSpeed }\n",
        );
        let x = package(&db, "x", "package x\ntype Speed: km/h\n");
        let y = package(&db, "y", "package y\ntype Speed: m/s\n");
        let ws = Workspace::new(&db, vec![a, x, y], BTreeMap::new());

        let resolution = resolve_package(&db, ws, a, std);
        assert!(
            codes(&resolution).is_empty(),
            "`Speed` comes from two packages, so the alias is needed even when \
             its line is repeated; got: {:?}",
            resolution.diagnostics,
        );
    }

    #[test]
    fn a_repeat_between_two_genuine_collisions_still_flags_only_the_conflict() {
        // Three imports of `Speed`: `x.Speed`, then `y.Speed`, then `x.Speed`
        // again. Only the middle one names something the winner does not, so
        // exactly one TYPL-006 fires, on that line.
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let text =
            "package a\nimport x.Speed\nimport y.Speed\nimport x.Speed\nstruct S { p: Speed }\n";
        let a = package(&db, "a", text);
        let x = package(&db, "x", "package x\ntype Speed: km/h\n");
        let y = package(&db, "y", "package y\ntype Speed: m/s\n");
        let ws = Workspace::new(&db, vec![a, x, y], BTreeMap::new());

        let resolution = resolve_package(&db, ws, a, std);
        assert_eq!(codes(&resolution), vec!["TYPL-006"]);
        assert_eq!(
            u32::from(resolution.diagnostics[0].primary.range.start()),
            text.find("import y.Speed").expect("the y import") as u32,
            "the conflicting import is the one flagged, not the repeat",
        );
        assert_eq!(
            resolution.symbols["Speed"].package.as_str(),
            "x",
            "the first import still wins the binding",
        );
    }

    #[test]
    fn an_import_used_only_in_a_contract_clause_is_not_unused() {
        // `collect_used_names` walked `Literal` and `QualifiedName` only, so a
        // name referenced from a `require`/`ensure` expression — a `PathExpr`
        // — was invisible and TYPL-007 fired on a live import. `MAX_FAN` is
        // reached only from `require`, `Gear` only from `ensure`.
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let app = ridl_package(
            &db,
            "app",
            "package app\nimport x.Level\nimport x.MAX_FAN\nimport x.Gear\n\
             interface Fan {\n  \
             command setFan(level : Level) [ require level <= MAX_FAN ]\n  \
             query currentGear() : Level [ ensure result >= 0 && Gear.PARK != Gear.DRIVE ]\n}\n",
        );
        let x = package(
            &db,
            "x",
            "package x\ntype Level: integer [0..7]\nconst MAX_FAN: Level = 7\n\
             enum Gear { PARK = 0, DRIVE = 1 }\n",
        );
        let ws = Workspace::new(&db, vec![app, x], BTreeMap::new());

        let resolution = resolve_package(&db, ws, app, std);
        assert!(
            codes(&resolution).is_empty(),
            "a contract clause is a use, got: {:?}",
            resolution.diagnostics,
        );
    }

    #[test]
    fn an_import_reached_only_as_an_enum_member_name_is_still_unused() {
        // The other direction. `import x.PARK` binds the local name `PARK`,
        // and `PARK` does occur in the contract — but only after a `.`, as the
        // member selected from the locally declared `Gear`. A `.member`
        // identifier is a token of the `MemberExpr` itself rather than of a
        // nested `PathExpr`, so it is not a reference to the import and
        // TYPL-007 must still fire. Counting `MemberExpr` tokens as uses would
        // silence TYPL-007 for every name that shares a spelling with an enum
        // member.
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let app = ridl_package(
            &db,
            "app",
            "package app\nimport x.Level\nimport x.PARK\n\
             enum Gear { PARK = 0, DRIVE = 1 }\n\
             interface Fan {\n  \
             query currentGear() : Gear [ ensure result == Gear.PARK ]\n  \
             signal level : Level @1s\n}\n",
        );
        let x = package(
            &db,
            "x",
            "package x\ntype Level: integer [0..7]\nconst PARK: Level = 0\n",
        );
        let ws = Workspace::new(&db, vec![app, x], BTreeMap::new());

        let resolution = resolve_package(&db, ws, app, std);
        assert_eq!(
            codes(&resolution),
            vec!["TYPL-007"],
            "got: {:?}",
            resolution.diagnostics,
        );
        assert!(
            resolution.diagnostics[0].message.contains("PARK"),
            "the genuinely unreferenced import is the one flagged, got: {:?}",
            resolution.diagnostics,
        );
    }

    // --- doc links (typl §14, ADR-0026) -----------------------------------

    /// The canonical target of the doc link `written`, read from `pkg`.
    fn link_target(
        db: &RidlDatabase,
        ws: Workspace,
        std: Package,
        pkg: Package,
        written: &str,
    ) -> Result<String, LinkError> {
        let resolution = resolve_package(db, ws, pkg, std);
        let segments: Vec<String> = written.split('.').map(str::to_string).collect();
        resolve_doc_link(db, ws, std, pkg, &resolution, &segments).map(|target| target.canonical())
    }

    /// `veh` declares an enum, a derived enumset, a struct, a union and an
    /// `internal` type; `app` imports `veh.Gear` under an alias and declares
    /// an `internal` struct of its own.
    fn link_workspace(db: &mut RidlDatabase) -> (Package, Package, Package, Workspace) {
        let std = std_package(db);
        let veh = package(
            db,
            "veh",
            "package veh\n\
             enum Gear { PARK = 1, DRIVE = 2 }\n\
             enumset GearSet : Gear\n\
             struct Pose { x: integer [0..10], y: integer [0..10] }\n\
             union Shape { pose: Pose }\n\
             internal type Raw : integer [0..1]\n",
        );
        let app = package(
            db,
            "app",
            "package app\nimport veh.Gear as G\ninternal struct Local { g: G }\n",
        );
        let ws = Workspace::new(db, vec![veh, app], BTreeMap::new());
        (std, veh, app, ws)
    }

    #[test]
    fn link_bare_local() {
        let mut db = RidlDatabase::default();
        let (std, veh, _, ws) = link_workspace(&mut db);
        assert_eq!(
            link_target(&db, ws, std, veh, "Pose"),
            Ok("veh.Pose".into())
        );
    }

    #[test]
    fn link_through_alias() {
        let mut db = RidlDatabase::default();
        let (std, _, app, ws) = link_workspace(&mut db);
        assert_eq!(link_target(&db, ws, std, app, "G"), Ok("veh.Gear".into()));
        assert_eq!(
            link_target(&db, ws, std, app, "G.PARK"),
            Ok("veh.Gear.PARK".into())
        );
    }

    #[test]
    fn link_qualified_without_import() {
        let mut db = RidlDatabase::default();
        let (std, _, app, ws) = link_workspace(&mut db);
        assert_eq!(
            link_target(&db, ws, std, app, "veh.Pose"),
            Ok("veh.Pose".into())
        );
        assert_eq!(
            link_target(&db, ws, std, app, "veh.Gear.DRIVE"),
            Ok("veh.Gear.DRIVE".into())
        );
    }

    #[test]
    fn link_to_member() {
        let mut db = RidlDatabase::default();
        let (std, veh, _, ws) = link_workspace(&mut db);
        for (written, canonical) in [
            ("Gear.PARK", "veh.Gear.PARK"),
            ("Pose.x", "veh.Pose.x"),
            ("Shape.pose", "veh.Shape.pose"),
            // A derived enumset's bits are the backing enum's values.
            ("GearSet.DRIVE", "veh.GearSet.DRIVE"),
        ] {
            assert_eq!(
                link_target(&db, ws, std, veh, written),
                Ok(canonical.into()),
                "{written}"
            );
        }
    }

    #[test]
    fn link_to_interaction() {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let cruise = ridl_package(
            &db,
            "cruise",
            "package cruise\ntype Lever : integer [0..3]\n\
             interface Cruise {\n  command setLever(cmd: Lever) @[..50ms]\n  reserved old\n}\n",
        );
        let ws = Workspace::new(&db, vec![cruise], BTreeMap::new());
        assert_eq!(
            link_target(&db, ws, std, cruise, "Cruise.setLever"),
            Ok("cruise.Cruise.setLever".into())
        );
        // A `reserved` tombstone is not a member.
        assert_eq!(
            link_target(&db, ws, std, cruise, "Cruise.old"),
            Err(LinkError::NoSuchMember)
        );
    }

    #[test]
    fn link_no_such_member() {
        let mut db = RidlDatabase::default();
        let (std, veh, _, ws) = link_workspace(&mut db);
        assert_eq!(
            link_target(&db, ws, std, veh, "Gear.NEUTRAL"),
            Err(LinkError::NoSuchMember)
        );
        // A `type` has no members.
        assert_eq!(
            link_target(&db, ws, std, veh, "Raw.x"),
            Err(LinkError::NoSuchMember)
        );
        assert_eq!(
            link_target(&db, ws, std, veh, "Nope.x"),
            Err(LinkError::Unresolved)
        );
        assert_eq!(
            link_target(&db, ws, std, veh, "Nope"),
            Err(LinkError::Unresolved)
        );
    }

    #[test]
    fn link_internal_other_package() {
        let mut db = RidlDatabase::default();
        let (std, _, app, ws) = link_workspace(&mut db);
        assert_eq!(
            link_target(&db, ws, std, app, "veh.Raw"),
            Err(LinkError::NotVisible)
        );
    }

    #[test]
    fn link_internal_same_package() {
        let mut db = RidlDatabase::default();
        let (std, veh, app, ws) = link_workspace(&mut db);
        assert_eq!(
            link_target(&db, ws, std, app, "Local"),
            Ok("app.Local".into())
        );
        assert_eq!(
            link_target(&db, ws, std, app, "app.Local"),
            Ok("app.Local".into())
        );
        assert_eq!(
            link_target(&db, ws, std, veh, "veh.Raw"),
            Ok("veh.Raw".into())
        );
    }

    #[test]
    fn link_to_std() {
        let mut db = RidlDatabase::default();
        let (std, _, app, ws) = link_workspace(&mut db);
        assert_eq!(
            link_target(&db, ws, std, app, "Timestamp"),
            Ok("ridl.std.Timestamp".into())
        );
        assert_eq!(
            link_target(&db, ws, std, app, "ridl.std.Timestamp"),
            Ok("ridl.std.Timestamp".into())
        );
    }

    #[test]
    fn link_error_messages_name_the_reason() {
        assert_eq!(
            LinkError::Unresolved.message("doc link", "Nope"),
            "doc link `Nope` does not resolve to a declaration"
        );
        assert_eq!(
            LinkError::NotVisible.message("`@see` target", "veh.Raw"),
            "`@see` target `veh.Raw` names an `internal` declaration of another package"
        );
        assert_eq!(
            LinkError::NoSuchMember.message("doc link", "veh.Gear.NEUTRAL"),
            "doc link `veh.Gear.NEUTRAL`: `veh.Gear` has no member `NEUTRAL`"
        );
    }

    // ----------------------------------------------------------------------
    // Remote imports: a key of `[imports]` binds to the unit loaded for its URL
    // ----------------------------------------------------------------------

    /// A single-file package of the remote unit loaded for `url`.
    fn remote_package(db: &RidlDatabase, name: &str, url: &str, text: &str) -> Package {
        Package::new(
            db,
            name.to_string(),
            name.split('.').take(2).collect::<Vec<_>>().join("."),
            vec![input(
                db,
                &format!("cache/{}.typl", name.replace('.', "/")),
                text,
            )],
            PackageOrigin::Remote {
                url: url.to_string(),
            },
            BTreeMap::new(),
            TimingDefaults::default(),
            None,
        )
    }

    /// A workspace member named `app` whose own `[imports]` is `imports`.
    fn app_package(db: &RidlDatabase, text: &str, imports: &[(&str, &str)]) -> Package {
        Package::new(
            db,
            "app".to_string(),
            "app".to_string(),
            vec![input(db, "app/app.ridl", text)],
            PackageOrigin::WorkspaceMember,
            imports_map(imports),
            TimingDefaults::default(),
            None,
        )
    }

    const URL: &str = "https://registry.example.com/veh/common@v1";

    /// `import veh.common.Speed` binds to the declaration of the remote
    /// package loaded for the key's URL (ADR-0002 §5 step 2); the remote
    /// unit's `internal` declarations stay out of the consumer's view, and
    /// no Info is raised.
    #[test]
    fn a_remote_import_binds_to_the_loaded_unit() {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let common = remote_package(
            &db,
            "veh.common",
            URL,
            "package veh.common\ntype Speed: km/h\ninternal type Raw: m\n",
        );
        let app = app_package(
            &db,
            "package app\nimport veh.common.Speed\nimport veh.common.Raw\nstruct Fast { v: Speed }\n",
            &[("veh.common", URL)],
        );
        let ws = Workspace::new(&db, vec![app, common], BTreeMap::new());
        let resolution = resolve_package(&db, ws, app, std);
        let speed = &resolution.symbols["Speed"];
        assert_eq!(speed.package, "veh.common");
        assert_eq!(speed.kind, SymbolKind::Type);
        assert!(
            !resolution.symbols.contains_key("Raw"),
            "internal is not visible"
        );
        assert!(
            resolution
                .diagnostics
                .iter()
                .all(|d| d.severity != Severity::Info),
            "the uncoded Info is gone: {:?}",
            resolution.diagnostics
        );
    }

    /// A key is found by the longest dot-separated prefix of the import
    /// path: with the keys `veh` and `veh.common` pinning two units that
    /// both hold a package `veh.common.types`, `import veh.common.types.Speed`
    /// finds the key `veh.common` and binds to that unit's declaration.
    #[test]
    fn a_key_is_found_by_the_longest_prefix_of_the_path() {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        const SHORT_URL: &str = "https://registry.example.com/veh@v1";
        let short_types = Package::new(
            &db,
            "veh.common.types".to_string(),
            "veh".to_string(),
            vec![input(
                &db,
                "cache/veh/common/types.typl",
                "package veh.common.types\ntype Speed: m/s\n",
            )],
            PackageOrigin::Remote {
                url: SHORT_URL.to_string(),
            },
            BTreeMap::new(),
            TimingDefaults::default(),
            None,
        );
        let common = remote_package(&db, "veh.common", URL, "package veh.common\n");
        let types = remote_package(
            &db,
            "veh.common.types",
            URL,
            "package veh.common.types\ntype Speed: km/h\n",
        );
        let app = app_package(
            &db,
            "package app\nimport veh.common.types.Speed\nstruct Fast { v: Speed }\n",
            &[("veh", SHORT_URL), ("veh.common", URL)],
        );
        let ws = Workspace::new(&db, vec![app, short_types, common, types], BTreeMap::new());
        let resolution = resolve_package(&db, ws, app, std);
        let speed = &resolution.symbols["Speed"];
        assert_eq!(speed.package, "veh.common.types");
        assert_eq!(
            speed.file,
            types.files(&db)[0],
            "the binding is the declaration of the unit the longer key pins"
        );
        assert!(
            codes(&resolution).is_empty(),
            "got: {:?}",
            resolution.diagnostics
        );
    }

    /// Inside a remote unit, one package imports a sibling package of the
    /// same unit as a workspace member (ADR-0002 §5 step 1 from the unit's
    /// own view), whatever the consumer pins.
    #[test]
    fn a_remote_unit_imports_its_own_sibling_package_as_a_member() {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let common = remote_package(
            &db,
            "veh.common",
            URL,
            "package veh.common\ntype Speed: km/h\n",
        );
        let types = remote_package(
            &db,
            "veh.common.types",
            URL,
            "package veh.common.types\nimport veh.common.Speed\nstruct Fast { v: Speed }\n",
        );
        let app = app_package(&db, "package app\n", &[("veh.common", URL)]);
        let ws = Workspace::new(&db, vec![app, common, types], BTreeMap::new());
        let resolution = resolve_package(&db, ws, types, std);
        assert_eq!(resolution.symbols["Speed"].package, "veh.common");
        assert!(
            codes(&resolution).is_empty(),
            "got: {:?}",
            resolution.diagnostics
        );
    }

    /// A package of one remote unit reaches a package of another remote
    /// unit only through a key of its own (rewritten) `[imports]`: with no
    /// key, the import is the step-4 error; with the key, it binds to the
    /// unit loaded for that key's URL.
    #[test]
    fn a_remote_unit_reaches_another_remote_unit_through_its_own_imports() {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        const URL_B: &str = "https://registry.example.com/lib/b@v1";
        let b = remote_package(&db, "lib.b", URL_B, "package lib.b\ntype T: km/h\n");
        let a = remote_package(
            &db,
            "lib.a",
            URL,
            "package lib.a\nimport lib.b.T\nstruct S { t: T }\n",
        );
        let app = app_package(&db, "package app\n", &[("lib.a", URL), ("lib.b", URL_B)]);
        let ws = Workspace::new(&db, vec![app, a, b], BTreeMap::new());

        let unresolved = resolve_package(&db, ws, a, std);
        assert!(!unresolved.symbols.contains_key("T"));
        assert!(
            unresolved.diagnostics.iter().any(|d| d
                .message
                .starts_with("unresolved import: `lib.b` is not a workspace member")),
            "got: {:?}",
            unresolved.diagnostics
        );

        a.set_imports(&mut db).to(imports_map(&[("lib.b", URL_B)]));
        let bound = resolve_package(&db, ws, a, std);
        assert_eq!(bound.symbols["T"].package, "lib.b");
        assert!(codes(&bound).is_empty(), "got: {:?}", bound.diagnostics);
    }

    /// The workspace `[imports]` (ADR-0002 §5 step 3) does not apply to a
    /// package of a remote unit: a key only the consumer's root pins does
    /// not resolve an import of the remote unit, so a remote unit never
    /// uses a remote unit its own manifest does not declare.
    #[test]
    fn the_workspace_imports_do_not_apply_to_a_remote_unit() {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        const URL_B: &str = "https://registry.example.com/lib/b@v1";
        let b = remote_package(&db, "lib.b", URL_B, "package lib.b\ntype T: km/h\n");
        let a = remote_package(
            &db,
            "lib.a",
            URL,
            "package lib.a\nimport lib.b.T\nstruct S { t: T }\n",
        );
        let app = app_package(&db, "package app\n", &[("lib.a", URL)]);
        let ws = Workspace::new(
            &db,
            vec![app, a, b],
            imports_map(&[("lib.a", URL), ("lib.b", URL_B)]),
        );
        let resolution = resolve_package(&db, ws, a, std);
        assert!(!resolution.symbols.contains_key("T"));
        assert!(
            resolution.diagnostics.iter().any(|d| d
                .message
                .starts_with("unresolved import: `lib.b` is not a workspace member")),
            "got: {:?}",
            resolution.diagnostics
        );
    }

    /// A key's URL in the package's own `[imports]` wins over the
    /// workspace's URL for the same key (ADR-0002 §5 steps 2 and 3): the
    /// import binds to the unit loaded for the package's URL, and the unit
    /// loaded for the workspace's URL is not consulted.
    #[test]
    fn the_packages_own_pin_shadows_the_workspace_pin() {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let mine = remote_package(
            &db,
            "veh.common",
            "https://r.example.com/a@v2",
            "package veh.common\ntype Speed: km/h\n",
        );
        let app = app_package(
            &db,
            "package app\nimport veh.common.Speed\nstruct Fast { v: Speed }\n",
            &[("veh.common", "https://r.example.com/a@v2")],
        );
        let other = remote_package(&db, "veh.other", URL, "package veh.other\n");
        let ws = Workspace::new(
            &db,
            vec![app, mine, other],
            imports_map(&[("veh.common", URL)]),
        );
        set_loaded(&mut db, ws, &[URL]);
        let resolution = resolve_package(&db, ws, app, std);
        assert_eq!(resolution.symbols["Speed"].package, "veh.common");
        assert!(
            codes(&resolution).is_empty(),
            "got: {:?}",
            resolution.diagnostics
        );

        // The workspace's URL alone does not reach the unit loaded for the
        // package's URL.
        app.set_imports(&mut db).to(BTreeMap::new());
        let resolution = resolve_package(&db, ws, app, std);
        assert!(!resolution.symbols.contains_key("Speed"));
        assert!(
            resolution.diagnostics.iter().any(|d| {
                d.severity == Severity::Error
                    && d.message.contains("veh.common")
                    && d.message.contains(URL)
            }),
            "got: {:?}",
            resolution.diagnostics
        );
    }

    /// A remote package loaded for a sibling's pin is not visible to a
    /// member that pins nothing (ADR-0002 §5 step 4 stays an error).
    #[test]
    fn a_siblings_pin_is_not_visible() {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let common = remote_package(
            &db,
            "veh.common",
            URL,
            "package veh.common\ntype Speed: km/h\n",
        );
        let app = app_package(&db, "package app\nimport veh.common.Speed\n", &[]);
        let ws = Workspace::new(&db, vec![app, common], BTreeMap::new());
        let resolution = resolve_package(&db, ws, app, std);
        assert!(!resolution.symbols.contains_key("Speed"));
        assert!(
            resolution.diagnostics.iter().any(|d| d
                .message
                .starts_with("unresolved import: `veh.common` is not a workspace member")),
            "got: {:?}",
            resolution.diagnostics
        );
    }

    /// A path under a pinned key that names no package of the unit is an
    /// error that names the path and the unit's URL.
    #[test]
    fn a_missing_package_of_a_remote_unit_is_an_error_naming_the_url() {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let common = remote_package(&db, "veh.common", URL, "package veh.common\n");
        let app = app_package(
            &db,
            "package app\nimport veh.common.nope.Speed\n",
            &[("veh.common", URL)],
        );
        let ws = Workspace::new(&db, vec![app, common], BTreeMap::new());
        set_loaded(&mut db, ws, &[URL]);
        let resolution = resolve_package(&db, ws, app, std);
        let error = resolution
            .diagnostics
            .iter()
            .find(|d| d.severity == Severity::Error)
            .expect("an error");
        assert_eq!(
            error.message,
            format!(
                "unresolved import: `veh.common.nope` is not a package of the remote unit at `{URL}`"
            )
        );
        assert_eq!(
            resolution.diagnostics.len(),
            1,
            "got: {:?}",
            resolution.diagnostics
        );
    }

    /// When no unit is loaded for the URL, the loader's own diagnostic says
    /// why, and the resolver cannot know which packages the unit holds.
    #[test]
    fn a_unit_that_is_not_loaded_draws_no_import_diagnostic() {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let app = app_package(
            &db,
            "package app\nimport veh.common.Speed\n",
            &[("veh.common", URL)],
        );
        let ws = Workspace::new(&db, vec![app], BTreeMap::new());
        let resolution = resolve_package(&db, ws, app, std);
        assert_eq!(messages(&resolution), vec![]);
    }

    /// A remote unit may import one of the consumer's members (ADR-0002 §5
    /// step 1), and a cycle across the boundary is TYPL-004 on both sides:
    /// on the remote unit's import, which fails the check, and on the
    /// consumer's.
    #[test]
    fn a_cycle_across_the_remote_boundary_is_typl_004() {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let common = remote_package(
            &db,
            "veh.common",
            URL,
            "package veh.common\nimport app.Id\ntype Speed: km/h\nstruct Tag { id: Id }\n",
        );
        let app = app_package(
            &db,
            "package app\nimport veh.common.Speed\ntype Id: integer[0..9]\nstruct Fast { v: Speed }\n",
            &[("veh.common", URL)],
        );
        let ws = Workspace::new(&db, vec![app, common], BTreeMap::new());
        let remote = resolve_package(&db, ws, common, std);
        assert_eq!(
            remote.symbols["Id"].package, "app",
            "the member binds in the remote unit"
        );
        assert_eq!(codes(&remote), vec!["TYPL-004"], "{:?}", remote.diagnostics);
        let consumer = resolve_package(&db, ws, app, std);
        assert_eq!(
            codes(&consumer),
            vec!["TYPL-004"],
            "{:?}",
            consumer.diagnostics
        );
    }

    /// A doc link applies the visibility of an `import` (ADR-0002 §5): a
    /// member that pins nothing does not reach a remote package loaded for
    /// a sibling's pin, so the link does not resolve.
    #[test]
    fn a_doc_link_does_not_reach_a_siblings_remote_package() {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let common = remote_package(
            &db,
            "veh.common",
            URL,
            "package veh.common\ntype Speed: km/h\n",
        );
        let app = app_package(&db, "package app\n", &[]);
        let ws = Workspace::new(&db, vec![app, common], BTreeMap::new());
        assert_eq!(
            link_target(&db, ws, std, app, "veh.common.Speed"),
            Err(LinkError::Unresolved)
        );
    }

    /// The same link resolves when the member's own `[imports]` pin the
    /// unit's URL, and when the workspace `[imports]` pin it.
    #[test]
    fn a_doc_link_binds_through_a_pin() {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let common = remote_package(
            &db,
            "veh.common",
            URL,
            "package veh.common\ntype Speed: km/h\n",
        );
        let app = app_package(&db, "package app\n", &[("veh.common", URL)]);
        let ws = Workspace::new(&db, vec![app, common], BTreeMap::new());
        assert_eq!(
            link_target(&db, ws, std, app, "veh.common.Speed"),
            Ok("veh.common.Speed".into())
        );

        let root_pinned = app_package(&db, "package app\n", &[]);
        let ws = Workspace::new(
            &db,
            vec![root_pinned, common],
            imports_map(&[("veh.common", URL)]),
        );
        assert_eq!(
            link_target(&db, ws, std, root_pinned, "veh.common.Speed"),
            Ok("veh.common.Speed".into())
        );
    }

    /// A doc link of one remote unit reaches a package of another remote
    /// unit only through a key of its own `[imports]`.
    #[test]
    fn a_remote_units_doc_link_does_not_reach_another_remote_unit() {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        const URL_B: &str = "https://registry.example.com/lib/b@v1";
        let b = remote_package(&db, "lib.b", URL_B, "package lib.b\ntype T: km/h\n");
        let a = remote_package(&db, "lib.a", URL, "package lib.a\n");
        let app = app_package(&db, "package app\n", &[("lib.a", URL), ("lib.b", URL_B)]);
        let ws = Workspace::new(&db, vec![app, a, b], BTreeMap::new());
        assert_eq!(
            link_target(&db, ws, std, a, "lib.b.T"),
            Err(LinkError::Unresolved)
        );

        a.set_imports(&mut db).to(imports_map(&[("lib.b", URL_B)]));
        assert_eq!(
            link_target(&db, ws, std, a, "lib.b.T"),
            Ok("lib.b.T".into())
        );
    }

    /// The cycle walk follows an import edge only where the import
    /// resolves: `veh.common` imports `app.Id` back, but `app` reaches
    /// `veh.common` through no pin, so neither side is a cycle.
    #[test]
    fn an_unpinned_import_is_not_an_edge_of_the_cycle_walk() {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let common = remote_package(
            &db,
            "veh.common",
            URL,
            "package veh.common\nimport app.Id\ntype Speed: km/h\nstruct Tag { id: Id }\n",
        );
        let app = app_package(
            &db,
            "package app\nimport veh.common.Speed\ntype Id: integer[0..9]\n",
            &[],
        );
        let ws = Workspace::new(&db, vec![app, common], BTreeMap::new());
        let remote = resolve_package(&db, ws, common, std);
        assert_eq!(
            codes(&remote),
            Vec::<&str>::new(),
            "{:?}",
            remote.diagnostics
        );
        let consumer = resolve_package(&db, ws, app, std);
        assert!(
            !codes(&consumer).contains(&"TYPL-004"),
            "{:?}",
            consumer.diagnostics
        );
    }
}
