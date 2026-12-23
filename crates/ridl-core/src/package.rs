//! The salsa package model (ADR-0002 §1).
//!
//! A **package is a directory** (ADR-0002 §1): a named set of [`InputFile`]s
//! loaded as one unit, carrying its own manifest's `[imports]`. A
//! [`Workspace`] holds every loaded [`Package`] plus the workspace root's
//! `[imports]`, kept separate so the ADR-0002 §5 resolution order stays
//! expressible per member. Both are salsa inputs — the filesystem loader
//! ([`load_workspace`](crate::workspace::load_workspace), behind the `fs`
//! feature) builds them; queries downstream read them through the database,
//! so an edit to one file invalidates only that file's parse.
//!
//! This module touches no filesystem: it defines the inputs, the
//! [`package_of`] lookup query, and the pure package-declaration reader the
//! loader's law checks build on.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use ridl_syntax::ast::{AstNode as _, PathType, ServiceDef, SourceFile};
use ridl_syntax::{SyntaxKind, SyntaxNode};
use rowan::TextRange;

use crate::db::InputFile;
use crate::instance_lock::InstanceLock;
use crate::interface_lock::InterfaceLock;
use crate::manifest::TimingDefaults;

/// Where a package's sources come from.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum PackageOrigin {
    /// Loaded from the local filesystem: a workspace member, a standalone
    /// package, or a single-file synthetic package.
    WorkspaceMember,
    /// Fetched from a remote URL, or read from the vendored directory or
    /// the cache entry for it.
    Remote { url: String },
    /// The embedded `ridl.std` (ADR-0007 decision 15).
    Std,
}

/// The unit's `interfaces.lock` as the loader read it (lock design §2): the
/// file's path and text, kept so a checker diagnostic can point into the file
/// (RIDL-409 is reported on an entry's line), and the parsed table.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PackageLock {
    /// The file's path, in the loader's path form; its parent directory is
    /// the manifest directory `ridl lock` names.
    pub path: String,
    /// The file's text, byte for byte.
    pub text: String,
    /// The parsed table.
    pub lock: InterfaceLock,
}

/// The root `instances.lock` as the loader read it (rsdl §7): the file's path
/// and text, kept so a diagnostic can point into the file (RSDL-314 is
/// reported on an entry's line), and the parsed table.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct InstanceLockFile {
    /// The file's path, in the loader's path form; its parent directory is
    /// the directory `ridl lock` names.
    pub path: String,
    /// The file's text, byte for byte.
    pub text: String,
    /// The parsed table.
    pub lock: InstanceLock,
}

/// One loaded package: its dotted name (e.g. `veh.common`), its files, where
/// it came from, its own manifest's `[imports]` map, and its interface lock.
///
/// `imports` is ADR-0002 §5 step 2: the `[imports]` of the manifest governing
/// this package's directory tree. It shadows the workspace `[imports]` for
/// this package only — a member's pin is never visible to a sibling member.
/// Every package loaded from one manifest's tree (the root and its
/// subdirectory packages) carries that manifest's map; a single-file package
/// and `ridl.std` carry an empty map.
#[salsa::input(debug)]
pub struct Package {
    pub name: String,
    /// The unit this package belongs to: the `name` of the `[package]`
    /// manifest whose directory tree holds it. Every package of one tree
    /// shares it. A single-file package and the overlay package of the
    /// language server carry their own name; `ridl.std` carries `ridl.std`.
    #[returns(ref)]
    pub unit: String,
    #[returns(ref)]
    pub files: Vec<InputFile>,
    pub origin: PackageOrigin,
    #[returns(ref)]
    pub imports: BTreeMap<String, String>,
    /// The raw `[defaults]` timing strings that govern this package: `timing`,
    /// `command_timing` and `query_timing` (ridl §9.1 precedence: package
    /// `[defaults]` shadows workspace `[defaults]`, merged per key at load;
    /// ADR-0002 §4 applies the workspace root's `[defaults]` to a member).
    /// A key no manifest sets is `None`; the checker then applies the built-in
    /// default (ridl §9.1). Stored unparsed: `ridl-core` cannot depend on
    /// `ridl-sem`.
    #[returns(ref)]
    pub defaults: TimingDefaults,
    /// The unit's `interfaces.lock`, read by the loader from the manifest
    /// directory (lock design §2) and shared by every package of the unit,
    /// or `None` when the directory has no such
    /// file, when the file is malformed (the loader reports RIDL-410 and
    /// drops it), or when the package was not loaded from a directory (a
    /// source string, `ridl.std`). The checker reads it to give every
    /// interface its number; without it every number is provisional.
    #[returns(ref)]
    pub lock: Option<PackageLock>,
}

/// Every loaded package plus the workspace root's own `[imports]` map.
///
/// `imports` is ADR-0002 §5 step 3 only — the shared default for every
/// member. It is **not** merged with member maps: the resolver in `ridl-sem`
/// walks the order itself — workspace member ([`package_of`]) → the referencing
/// package's own [`Package::imports`] → this map → error. In a standalone
/// package load the manifest's `[imports]` ride on the packages and this map is
/// empty.
#[salsa::input(debug)]
pub struct Workspace {
    #[returns(ref)]
    pub packages: Vec<Package>,
    #[returns(ref)]
    pub imports: BTreeMap<String, String>,
    /// The URL of every remote unit the loader loaded, a unit with no package
    /// included. Empty in a workspace the loader did not build.
    #[default]
    #[returns(ref)]
    pub loaded_remotes: BTreeSet<String>,
}

/// The package named `name` in `ws`, or `None` when no loaded package carries
/// that name. The embedded `ridl.std` is not part of `ws` — the resolver
/// reaches it through [`std_package`](crate::std_lib::std_package).
#[salsa::tracked(returns(clone))]
pub fn package_of(db: &dyn salsa::Database, ws: Workspace, name: String) -> Option<Package> {
    ws.packages(db)
        .iter()
        .copied()
        .find(|package| package.name(db) == &name)
}

/// Every `package` declaration in a parsed file, in source order, as the
/// dotted name plus the declaration's source range. The loader's law checks
/// read this: the first entry names the file's package, every later entry is a
/// TYPL-001, and a first entry that does not match the directory's expected
/// name is a TYPL-002.
///
/// The only caller outside the tests is the `fs`-gated loader, so the
/// `--no-default-features` build allows the helper to be unused.
#[cfg_attr(not(feature = "fs"), allow(dead_code))]
pub(crate) fn package_declarations(file: &SourceFile) -> Vec<(String, TextRange)> {
    file.syntax()
        .children()
        .filter_map(ridl_syntax::ast::PackageDecl::cast)
        .map(|decl| {
            let name = decl
                .qualified_name()
                .map(|name| dotted_name(&name))
                .unwrap_or_default();
            (name, decl.syntax().text_range())
        })
        .collect()
}

/// The dotted text of a qualified name, with any trivia between its tokens
/// dropped (`veh . common` reads as `veh.common`).
#[cfg_attr(not(feature = "fs"), allow(dead_code))]
fn dotted_name(name: &ridl_syntax::ast::QualifiedName) -> String {
    name.syntax()
        .children_with_tokens()
        .filter_map(|element| element.into_token())
        .filter(|token| !token.kind().is_trivia())
        .map(|token| token.text().to_string())
        .collect()
}

// ==========================================================================
// The service catalog (ridl reference §14.5)
// ==========================================================================

/// One entry of the [`ServiceCatalog`]: the package that declared a service
/// and the interfaces it names.
///
/// `interface_refs` holds the canonical interface references of the shape
/// list, in slot order (ADR-0015 decision 12) — each a bare `Name` for a
/// same-package or unresolved shape, a fully qualified `pkg.Name` when the
/// name resolves through the declaring package's imports. Service-level
/// `reserved` tombstones hold a slot but name no interface, so they do not
/// appear here; a service with an inline shape carries an empty list
/// (ridl §14.5). `inline` tells the inline shape from a list that names no
/// interface, one holding only tombstones: rsdl's `requires` accepts the first
/// and not the second (rsdl reference §3.2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogEntry {
    pub package: String,
    pub interface_refs: Vec<String>,
    pub inline: bool,
}

/// The system-wide service catalog: every `service` declaration across the
/// workspace keyed by its global name, the declaring package followed by the
/// declared name (ridl §14.5).
///
/// A service is a symbol of its package (ADR-0034), so its global name is
/// unique unless two packages share a name, which the loader refuses (MANI-014
/// for two units, MANI-023 for two directories of one unit), and a second
/// declaration of one name in a package is TYPL-009. The catalog
/// therefore reports nothing. A service written in the dotted or lowercase
/// form has no declared name (RIDL-142) and is not in the catalog, and neither
/// is a service that an earlier declaration of its package names (a typl
/// definition, an interface or a service, in file then source order): it is
/// the TYPL-009 loser.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ServiceCatalog {
    pub entries: BTreeMap<String, CatalogEntry>,
}

/// Builds the workspace-wide [`ServiceCatalog`] (ridl §14.5).
///
/// The `std` package is threaded in for signature parity with the
/// package-scoped passes (`resolve_package`, `check_package`); `ridl.std`
/// declares no services, so it contributes nothing here.
#[salsa::tracked(returns(clone))]
pub fn service_catalog(db: &dyn salsa::Database, ws: Workspace, std: Package) -> ServiceCatalog {
    // `ridl.std` carries no services; the parameter keeps the signature
    // uniform with the package-scoped passes the callers already drive.
    let _ = std;

    let mut entries: BTreeMap<String, CatalogEntry> = BTreeMap::new();

    for package in ws.packages(db) {
        let package_name = package.name(db).clone();
        // The package-wide binding view the resolver builds: local
        // declarations and imports are collected across every file of the
        // package, and a local declaration shadows an import.
        let names = package_names(db, package);
        // The names already declared in the package, in the resolver's order:
        // file order, then source order. A service whose name an earlier
        // declaration of any vocabulary kind holds is TYPL-009 and is not in
        // the catalog, as it is not in the IR.
        let mut declared_before: HashSet<String> = HashSet::new();
        for file in package.files(db) {
            let source = service_source(db, *file);
            for node in source.syntax().children() {
                if let Some(service) = ServiceDef::cast(node.clone()) {
                    let Some(declared) = service.declared_name() else {
                        continue;
                    };
                    if !declared_before.insert(declared.text().to_string()) {
                        continue;
                    }
                    entries.insert(
                        format!("{package_name}.{}", declared.text()),
                        CatalogEntry {
                            package: package_name.clone(),
                            interface_refs: canonical_interface_refs(&names, &service),
                            inline: service.colon_token().is_none(),
                        },
                    );
                } else if is_vocabulary_declaration(&node)
                    && let Some(name) = declaration_name(&node)
                {
                    declared_before.insert(name);
                }
            }
        }
    }

    ServiceCatalog { entries }
}

/// The parsed [`SourceFile`] of one input, through the memoized parse query.
fn service_source(db: &dyn salsa::Database, file: InputFile) -> SourceFile {
    let parse = crate::parse_file(db, file);
    SourceFile::cast(parse.syntax()).expect("the parser roots every tree in a SourceFile")
}

/// The canonical interface references a service's list names, in source
/// order, or the empty list for an inline shape (ADR-0015 decision 12). The
/// `:` token discriminates the two forms.
///
/// A multi-segment reference is already package-qualified and is kept as
/// written. A single-segment reference resolves against the **package-wide**
/// binding view ([`package_names`]), in the resolver's precedence: a local
/// declaration anywhere in the package shadows an import, and an import bound
/// in any file of the package canonicalizes the name to its full `pkg.Name`
/// path. An unresolved name stays bare. This is the same bare/qualified split
/// the checker's IR lowering produces, so the catalog and the IR always agree.
fn canonical_interface_refs(names: &PackageNames, service: &ServiceDef) -> Vec<String> {
    if service.colon_token().is_none() {
        return Vec::new();
    }
    service
        .shapes()
        .map(|path| canonical_ref(names, &path))
        .collect()
}

/// One canonical reference — see [`canonical_interface_refs`] for the rule.
fn canonical_ref(names: &PackageNames, path: &PathType) -> String {
    let written = significant_node_text(path.syntax());
    if written.is_empty() || written.contains('.') {
        return written;
    }
    // A local declaration shadows an import (ridl-sem `apply_imports`), so a
    // name declared anywhere in this package stays bare.
    if names.locals.contains(&written) {
        return written;
    }
    if let Some(full) = names.imports.get(&written) {
        return full.clone();
    }
    written
}

/// The package-wide names a reference can bind to, mirroring the resolver's
/// precedence: local declarations (any file) shadow imports (any file).
struct PackageNames {
    locals: HashSet<String>,
    imports: HashMap<String, String>,
}

fn package_names(db: &dyn salsa::Database, package: &Package) -> PackageNames {
    let mut locals = HashSet::new();
    let mut imports: HashMap<String, String> = HashMap::new();
    for file in package.files(db) {
        let source = service_source(db, *file);
        for definition in source.definitions() {
            if let Some(name) = declaration_name(definition.syntax()) {
                locals.insert(name);
            }
        }
        for interface in source.interfaces() {
            if let Some(name) = declaration_name(interface.syntax()) {
                locals.insert(name);
            }
        }
        for service in source.services() {
            if let Some(declared) = service.declared_name() {
                locals.insert(declared.text().to_string());
            }
        }
        for import in source.imports() {
            let Some(qualified) = import.qualified_name() else {
                continue;
            };
            let full = significant_node_text(qualified.syntax());
            let base = full.rsplit('.').next().unwrap_or(full.as_str()).to_string();
            let local = import
                .alias()
                .and_then(|alias| alias.ident_token())
                .map(|token| token.text().to_string())
                .unwrap_or(base);
            // Among colliding imports the first wins, as in `apply_imports`.
            imports.entry(local).or_insert(full);
        }
    }
    PackageNames { locals, imports }
}

/// Whether `node` is a typl definition or an `interface`: a declaration the
/// resolver binds beside a service.
fn is_vocabulary_declaration(node: &SyntaxNode) -> bool {
    ridl_syntax::ast::Definition::cast(node.clone()).is_some()
        || ridl_syntax::ast::InterfaceDef::cast(node.clone()).is_some()
}

/// The identifier of a declaration's `Name` child.
fn declaration_name(node: &SyntaxNode) -> Option<String> {
    node.children()
        .find(|child| child.kind() == SyntaxKind::Name)?
        .children_with_tokens()
        .filter_map(|element| element.into_token())
        .find(|token| token.kind() == SyntaxKind::Ident)
        .map(|token| token.text().to_string())
}

/// The concatenation of every non-trivia token in `node`'s subtree — the
/// node's text with whitespace and comments removed (`veh . adas . cruise`
/// reads as `veh.adas.cruise`).
fn significant_node_text(node: &SyntaxNode) -> String {
    node.descendants_with_tokens()
        .filter_map(|element| element.into_token())
        .filter(|token| !token.kind().is_trivia())
        .map(|token| token.text().to_string())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::RidlDatabase;

    fn file(db: &RidlDatabase, path: &str, text: &str) -> InputFile {
        InputFile::new(db, path.to_string(), text.to_string())
    }

    #[test]
    fn package_of_finds_a_package_by_name() {
        let db = RidlDatabase::default();
        let common = Package::new(
            &db,
            "veh.common".to_string(),
            "veh.common".to_string(),
            vec![file(&db, "veh-common/a.typl", "package veh.common")],
            PackageOrigin::WorkspaceMember,
            BTreeMap::new(),
            TimingDefaults::default(),
            None,
        );
        let cluster = Package::new(
            &db,
            "veh.cluster".to_string(),
            "veh.cluster".to_string(),
            vec![file(&db, "veh-cluster/b.typl", "package veh.cluster")],
            PackageOrigin::WorkspaceMember,
            BTreeMap::new(),
            TimingDefaults::default(),
            None,
        );
        let ws = Workspace::new(&db, vec![common, cluster], BTreeMap::new());

        assert_eq!(
            package_of(&db, ws, "veh.cluster".to_string()),
            Some(cluster)
        );
        assert_eq!(package_of(&db, ws, "veh.common".to_string()), Some(common));
        assert_eq!(package_of(&db, ws, "veh.absent".to_string()), None);
    }

    #[test]
    fn package_declarations_reads_names_and_ranges() {
        let parse = ridl_syntax::parse(
            "package veh.common\npackage veh.extra\ntype A: m\n",
            ridl_syntax::Profile::Typl,
        );
        let source = SourceFile::cast(parse.syntax()).expect("root is a SourceFile");
        let decls = package_declarations(&source);
        assert_eq!(decls.len(), 2, "both declarations are read");
        assert_eq!(decls[0].0, "veh.common");
        assert_eq!(decls[0].1, TextRange::new(0.into(), 18.into()));
        assert_eq!(decls[1].0, "veh.extra");
        assert_eq!(decls[1].1, TextRange::new(19.into(), 36.into()));
    }

    // --- the service catalog (ridl reference §14.5) ---------------

    fn ridl_package(db: &RidlDatabase, name: &str, text: &str) -> Package {
        Package::new(
            db,
            name.to_string(),
            name.to_string(),
            vec![file(db, &format!("{}.ridl", name.replace('.', "/")), text)],
            PackageOrigin::WorkspaceMember,
            BTreeMap::new(),
            TimingDefaults::default(),
            None,
        )
    }

    #[test]
    fn service_catalog_keys_each_service_under_its_package() {
        use crate::std_lib::std_package;
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let a = ridl_package(&db, "a", "package a\nservice S : Foo\n");
        let b = ridl_package(&db, "b", "package b\nservice S : Bar\n");
        let ws = Workspace::new(&db, vec![a, b], BTreeMap::new());

        let catalog = service_catalog(&db, ws, std);

        assert_eq!(
            catalog.entries.keys().collect::<Vec<_>>(),
            ["a.S", "b.S"],
            "one declared name in two packages is two global names"
        );
        assert_eq!(catalog.entries["a.S"].package, "a");
        assert_eq!(catalog.entries["b.S"].package, "b");
    }

    #[test]
    fn service_catalog_skips_a_service_without_a_declared_name() {
        use crate::std_lib::std_package;
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let old = ridl_package(
            &db,
            "veh.adas",
            "package veh.adas\nservice veh.adas.cruise : Foo\nservice cruise : Foo\n",
        );
        let ws = Workspace::new(&db, vec![old], BTreeMap::new());

        assert!(service_catalog(&db, ws, std).entries.is_empty());
    }

    /// The resolver binds the first declaration of a name in the package; a
    /// second `service` of that name is TYPL-009 and does not enter the
    /// catalog, so the entry is the first one's.
    #[test]
    fn service_catalog_keeps_the_first_service_of_a_name() {
        use crate::std_lib::std_package;
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let pkg = ridl_package(&db, "a", "package a\nservice S : Foo\nservice S : Bar\n");
        let ws = Workspace::new(&db, vec![pkg], BTreeMap::new());

        assert_eq!(
            service_catalog(&db, ws, std).entries["a.S"].interface_refs,
            ["Foo"]
        );
    }

    /// A service that loses TYPL-009 to an earlier interface of the same name
    /// is not in the catalog.
    #[test]
    fn service_catalog_skips_a_service_that_an_earlier_interface_names() {
        use crate::std_lib::std_package;
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let pkg = ridl_package(&db, "a", "package a\ninterface S {}\nservice S : Foo\n");
        let ws = Workspace::new(&db, vec![pkg], BTreeMap::new());

        assert!(service_catalog(&db, ws, std).entries.is_empty());
    }

    /// A service that loses TYPL-009 to an earlier typl definition of the same
    /// name is not in the catalog.
    #[test]
    fn service_catalog_skips_a_service_that_an_earlier_definition_names() {
        use crate::std_lib::std_package;
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let pkg = ridl_package(&db, "a", "package a\ntype S: u8\nservice S : Foo\n");
        let ws = Workspace::new(&db, vec![pkg], BTreeMap::new());

        assert!(service_catalog(&db, ws, std).entries.is_empty());
    }

    /// The first service of a name wins across the files of one package, in
    /// file order, not only within one file.
    #[test]
    fn service_catalog_keeps_the_first_service_of_a_name_across_files() {
        use crate::std_lib::std_package;
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let pkg = Package::new(
            &db,
            "a".to_string(),
            "a".to_string(),
            vec![
                file(&db, "a/one.ridl", "package a\nservice S : Foo\n"),
                file(&db, "a/two.ridl", "package a\nservice S : Bar\n"),
            ],
            PackageOrigin::WorkspaceMember,
            BTreeMap::new(),
            TimingDefaults::default(),
            None,
        );
        let ws = Workspace::new(&db, vec![pkg], BTreeMap::new());

        assert_eq!(
            service_catalog(&db, ws, std).entries["a.S"].interface_refs,
            ["Foo"]
        );
    }

    /// A declared service name is a local of its package, so it shadows an
    /// import of the same name and a shape reference to it stays bare.
    #[test]
    fn service_catalog_reads_a_local_service_name_before_an_import() {
        use crate::std_lib::std_package;
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let other = ridl_package(&db, "b", "package b\ninterface S {}\n");
        let pkg = ridl_package(&db, "a", "package a\nimport b.S\nservice S : S\n");
        let ws = Workspace::new(&db, vec![other, pkg], BTreeMap::new());

        assert_eq!(
            service_catalog(&db, ws, std).entries["a.S"].interface_refs,
            ["S"]
        );
    }

    #[test]
    fn service_catalog_resolves_a_cross_package_interface_ref_through_imports() {
        use crate::std_lib::std_package;
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let common = ridl_package(
            &db,
            "veh.common",
            "package veh.common\ninterface CruiseControl {\n  signal engaged : boolean\n}\n",
        );
        let adas = ridl_package(
            &db,
            "veh.adas",
            "package veh.adas\nimport veh.common.CruiseControl\nservice Cruise : CruiseControl\n",
        );
        let ws = Workspace::new(&db, vec![common, adas], BTreeMap::new());

        let catalog = service_catalog(&db, ws, std);

        let entry = &catalog.entries["veh.adas.Cruise"];
        assert_eq!(entry.package, "veh.adas");
        // The bare `CruiseControl` reference canonicalizes to its full
        // `pkg.Name` path through the declaring file's import.
        assert_eq!(entry.interface_refs, ["veh.common.CruiseControl"]);
    }

    /// A shape list (ADR-0015 decision 12) records every named reference in
    /// source order, each canonicalized on its own.
    #[test]
    fn service_catalog_records_every_shape_of_a_composed_service() {
        use crate::std_lib::std_package;
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let common = ridl_package(
            &db,
            "veh.common",
            "package veh.common\ninterface DiagBlock {\n  query readFault(code: boolean): boolean\n}\n",
        );
        let body = ridl_package(
            &db,
            "veh.body",
            "package veh.body\nimport veh.common.DiagBlock\n\
             interface DoorControl {\n  signal locked : boolean\n}\n\
             service Doors : DoorControl, DiagBlock\n",
        );
        let ws = Workspace::new(&db, vec![common, body], BTreeMap::new());

        let catalog = service_catalog(&db, ws, std);

        let entry = &catalog.entries["veh.body.Doors"];
        assert_eq!(
            entry.interface_refs,
            ["DoorControl", "veh.common.DiagBlock"],
            "source order, local bare, import canonicalized",
        );
        assert!(!entry.inline);
    }

    #[test]
    fn service_catalog_records_an_inline_shape_with_an_empty_ref() {
        use crate::std_lib::std_package;
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let hvac = ridl_package(
            &db,
            "veh.hvac",
            "package veh.hvac\nservice Cabin {\n  signal temperature : boolean\n}\n",
        );
        let ws = Workspace::new(&db, vec![hvac], BTreeMap::new());

        let catalog = service_catalog(&db, ws, std);

        let entry = &catalog.entries["veh.hvac.Cabin"];
        assert_eq!(entry.package, "veh.hvac");
        assert_eq!(entry.interface_refs, Vec::<String>::new());
        assert!(entry.inline);
    }

    /// A list holding only a tombstone names no interface, as an inline shape
    /// does; `inline` tells the two forms apart.
    #[test]
    fn service_catalog_tells_a_tombstone_only_list_from_an_inline_shape() {
        use crate::std_lib::std_package;
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let body = ridl_package(
            &db,
            "veh.body",
            "package veh.body\nservice Legacy : reserved LegacyDoorDiag\n",
        );
        let ws = Workspace::new(&db, vec![body], BTreeMap::new());

        let catalog = service_catalog(&db, ws, std);

        let entry = &catalog.entries["veh.body.Legacy"];
        assert_eq!(entry.interface_refs, Vec::<String>::new());
        assert!(!entry.inline);
    }
}
